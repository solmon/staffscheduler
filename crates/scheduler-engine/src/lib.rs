//! Scheduling engine (spec 03): pluggable solver backends behind one [`Solver`] trait with
//! capability descriptors (ADR-0011), profiles, diverse candidates, unfilled-slot reason codes,
//! call-out repair and explanations.
//!
//! Every backend works on the compiled [`Context`] from `scheduler-rules` and scores moves with the
//! shared evaluator, and every result is re-checked by the independent checker
//! ([`scheduler_rules::check`]) before it is returned (FR-GEN-075).
//!
//! wasm-safe without features. Time comes from a caller-supplied [`Clock`] because
//! `std::time::Instant` panics on `wasm32-unknown-unknown`.

use scheduler_core::{Schedule, Source};
use scheduler_rules::{Category, Context};
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

mod explain;
mod greedy;
mod heuristic;
mod repair;
mod rng;
mod run;
mod state;

pub use explain::{unfilled_reasons, why_not, Explanation, ReasonCount, UnfilledReason};
pub use greedy::GreedySolver;
pub use heuristic::HeuristicSolver;
pub use repair::{repair, Callout, RepairOptions};
pub use run::{generate, Candidate, RunOptions, RunResult};

#[cfg(feature = "cpsat")]
mod cpsat;
#[cfg(feature = "cpsat")]
pub use cpsat::CpSatSolver;

#[derive(Debug, thiserror::Error)]
pub enum SolveError {
    #[error("solver found no feasible schedule: {0}")]
    Infeasible(String),
    #[error("unknown solver backend: {0}")]
    UnknownBackend(String),
    #[error(transparent)]
    Context(#[from] scheduler_rules::ContextError),
    #[error("the run was cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Web,
    Desktop,
}

/// What a backend can do (ADR-0011 capability descriptor).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Capabilities {
    pub id: String,
    pub name: String,
    pub description: String,
    pub platforms: Vec<Platform>,
    pub proves_optimality: bool,
    pub supports_repair: bool,
    pub license: String,
}

/// Named multipliers over soft-rule categories (spec 03 § Profiles).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Indexed by [`Category::index`]: Coverage, Eligibility, Workload, Rest, Fairness, Preferences, Cost.
    pub multipliers: [f64; 7],
}

impl Profile {
    fn with(id: &str, name: &str, boosts: &[(Category, f64)]) -> Self {
        let mut multipliers = [1.0; 7];
        for (c, m) in boosts {
            multipliers[c.index()] = *m;
        }
        Profile {
            id: id.into(),
            name: name.into(),
            multipliers,
        }
    }

    /// The shipped profile set (FR-GEN-010). The first four are the default candidates.
    pub fn defaults() -> Vec<Profile> {
        use Category::*;
        vec![
            Profile::with("balanced", "Balanced", &[]),
            Profile::with(
                "coverage",
                "Coverage first",
                &[(Coverage, 3.0), (Preferences, 0.5), (Fairness, 0.7)],
            ),
            Profile::with(
                "fairness",
                "Fairness first",
                &[(Fairness, 4.0), (Workload, 1.5)],
            ),
            Profile::with("cost", "Cost saver", &[(Cost, 4.0), (Workload, 1.5)]),
            Profile::with("preferences", "Preferences first", &[(Preferences, 4.0)]),
        ]
    }

    pub fn by_id(id: &str) -> Option<Profile> {
        Self::defaults().into_iter().find(|p| p.id == id)
    }
}

/// Monotonic milliseconds supplied by the host.
pub trait Clock {
    fn now_ms(&self) -> f64;
}

/// Always 0: time limits never trigger; iteration budgets still apply.
pub struct NoClock;
impl Clock for NoClock {
    fn now_ms(&self) -> f64 {
        0.0
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct StdClock(std::time::Instant);
#[cfg(not(target_arch = "wasm32"))]
impl Default for StdClock {
    fn default() -> Self {
        StdClock(std::time::Instant::now())
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Clock for StdClock {
    fn now_ms(&self) -> f64 {
        self.0.elapsed().as_secs_f64() * 1000.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Progress {
    pub iteration: u64,
    pub max_iterations: u64,
    pub best_objective: f64,
    pub hard: f64,
}

/// Host services for one solve: a clock and an optional progress callback (return `false` to stop).
pub struct SolveEnv<'a> {
    pub clock: &'a dyn Clock,
    pub progress: Option<&'a mut dyn FnMut(&Progress) -> bool>,
}

impl SolveEnv<'_> {
    pub fn quiet() -> SolveEnv<'static> {
        SolveEnv {
            clock: &NoClock,
            progress: None,
        }
    }
}

/// One backend invocation.
pub struct SolveRequest<'a> {
    pub profile: &'a Profile,
    pub seed: u64,
    pub max_iterations: u64,
    pub time_limit_ms: Option<f64>,
    /// Earlier candidates to diverge from, with penalty per re-used assignment.
    pub avoid: Vec<&'a Schedule>,
    pub diversity_weight: f64,
    /// Starting assignments (repair).
    pub start: Option<&'a Schedule>,
    /// Baseline to stay close to, with penalty per dropped assignment.
    pub keep: Option<(&'a Schedule, f64)>,
    /// Demands the solver may change (`None` = all).
    pub open: Option<Vec<bool>>,
    pub source: Source,
}

impl SolveRequest<'_> {
    pub(crate) fn state<'c>(&self, ctx: &'c Context) -> state::State<'c> {
        let mut st = state::State::new(ctx, self.profile.multipliers);
        if let Some(s) = self.start {
            st.load(s);
        }
        if let Some((b, w)) = self.keep {
            st.set_keep(b, w);
        }
        st.set_avoid(&self.avoid, self.diversity_weight);
        st.open = self.open.clone();
        st
    }
}

#[derive(Debug, Clone)]
pub struct SolveOutput {
    pub schedule: Schedule,
    pub objective: f64,
    pub iterations: u64,
}

pub trait Solver: Send + Sync {
    fn capabilities(&self) -> Capabilities;
    fn solve(
        &self,
        ctx: &Context,
        req: &SolveRequest,
        env: &mut SolveEnv,
    ) -> Result<SolveOutput, SolveError>;
}

/// Backends compiled into this build, best first.
pub struct Registry {
    backends: Vec<Box<dyn Solver>>,
}

impl Default for Registry {
    fn default() -> Self {
        #[allow(unused_mut)]
        let mut backends: Vec<Box<dyn Solver>> =
            vec![Box::new(HeuristicSolver::default()), Box::new(GreedySolver)];
        #[cfg(feature = "cpsat")]
        backends.insert(0, Box::new(CpSatSolver));
        Self { backends }
    }
}

impl Registry {
    pub fn list(&self) -> Vec<Capabilities> {
        self.backends.iter().map(|b| b.capabilities()).collect()
    }

    /// `"auto"` picks the first (best) backend in this build; otherwise match by id.
    pub fn get(&self, id: &str) -> Result<&dyn Solver, SolveError> {
        let found = if id == "auto" {
            self.backends.first()
        } else {
            self.backends.iter().find(|b| b.capabilities().id == id)
        };
        found
            .map(|b| b.as_ref())
            .ok_or_else(|| SolveError::UnknownBackend(id.to_string()))
    }
}

#[cfg(test)]
mod tests;
