//! Solvers turn a [`Problem`] into a [`Schedule`] through pluggable backends (ADR-0011).
//!
//! Hard rules every backend must enforce:
//! - eligibility via [`scheduler_core::Staff::eligibility`] (role, skills at level, credentials, availability)
//! - at most one shift per person per calendar date
//! - no more than `Staff::max_shifts` shifts per person
//! - no more than `Shift::headcount` people per shift
//!
//! Shortfalls are reported in `Schedule::unfilled`, not as errors. Every backend's output must pass
//! [`check`] before being shown (FR-GEN-075).

use scheduler_core::{Problem, Schedule};
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

mod check;
mod greedy;
pub use check::{check, Violation};
pub use greedy::GreedySolver;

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Web,
    Desktop,
}

/// What a backend can do (ADR-0011 capability descriptor).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Capabilities {
    pub id: String,
    pub name: String,
    pub platforms: Vec<Platform>,
    pub proves_optimality: bool,
    pub supports_repair: bool,
    pub license: String,
}

pub trait Solver: Send + Sync {
    fn capabilities(&self) -> Capabilities;
    fn solve(&self, problem: &Problem) -> Result<Schedule, SolveError>;
}

/// Backends compiled into this build.
pub struct Registry {
    backends: Vec<Box<dyn Solver>>,
}

impl Default for Registry {
    fn default() -> Self {
        #[allow(unused_mut)]
        let mut backends: Vec<Box<dyn Solver>> = vec![Box::new(GreedySolver)];
        #[cfg(feature = "cpsat")]
        backends.insert(0, Box::new(CpSatSolver));
        Self { backends }
    }
}

impl Registry {
    pub fn list(&self) -> Vec<Capabilities> {
        self.backends.iter().map(|b| b.capabilities()).collect()
    }

    /// `"auto"` picks the first (best) backend in the build; otherwise match by id.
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
mod tests {
    use super::*;
    use scheduler_core::sample::demo_problem;

    /// Verifies FR-GEN-075: every compiled backend's output passes the independent checker.
    #[test]
    fn every_backend_passes_checker_on_demo() {
        let problem = demo_problem();
        let registry = Registry::default();
        for caps in registry.list() {
            let schedule = registry.get(&caps.id).unwrap().solve(&problem).unwrap();
            assert_eq!(check(&problem, &schedule), vec![], "backend {}", caps.id);
            assert!(!schedule.assignments.is_empty(), "backend {}", caps.id);
        }
    }

    #[test]
    fn auto_resolves_and_unknown_errors() {
        let registry = Registry::default();
        assert!(registry.get("auto").is_ok());
        assert!(matches!(
            registry.get("nope"),
            Err(SolveError::UnknownBackend(_))
        ));
    }
}
