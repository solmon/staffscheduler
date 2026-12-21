//! Candidate generation (spec 03 § Generation): one solve per profile, each diverging from the
//! earlier ones, all checked and scored, dominance flagged.

use crate::explain::{unfilled_reasons, UnfilledReason};
use crate::{Profile, Registry, SolveEnv, SolveError, SolveRequest};
use scheduler_core::{Schedule, Source};
use scheduler_rules::{Context, RuleIssue, Snapshot};
use scheduler_scoring::{dominated, score, Scorecard, ScoringConfig};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct RunOptions {
    /// Backend id or `"auto"`.
    pub solver: String,
    pub profiles: Vec<Profile>,
    pub seed: u64,
    pub max_iterations: u64,
    pub time_limit_ms: Option<f64>,
    /// Penalty per assignment shared with an earlier candidate (FR-GEN-021).
    pub diversity_weight: f64,
    pub scoring: ScoringConfig,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            solver: "auto".into(),
            profiles: Profile::defaults().into_iter().take(4).collect(),
            seed: 1,
            max_iterations: 60_000,
            time_limit_ms: None,
            diversity_weight: 15.0,
            scoring: ScoringConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Candidate {
    pub index: u32,
    pub profile: String,
    pub profile_name: String,
    pub solver: String,
    pub schedule: Schedule,
    pub scorecard: Scorecard,
    pub objective: f64,
    pub iterations: u64,
    /// Share of assignments also present in the most similar earlier candidate (0–1).
    pub overlap: f64,
    pub dominated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct RunResult {
    pub candidates: Vec<Candidate>,
    /// Reasons for slots still unfilled in the best candidate (FR-GEN-050).
    pub unfilled: Vec<UnfilledReason>,
    pub rule_issues: Vec<RuleIssue>,
}

pub(crate) fn overlap(a: &Schedule, b: &Schedule) -> f64 {
    let kb: HashSet<_> = b
        .assignments
        .iter()
        .map(|x| (x.shift, x.job, x.employee))
        .collect();
    let n = a.assignments.len().max(1);
    a.assignments
        .iter()
        .filter(|x| kb.contains(&(x.shift, x.job, x.employee)))
        .count() as f64
        / n as f64
}

pub(crate) fn finish(ctx: &Context, mut candidates: Vec<Candidate>) -> RunResult {
    let cards: Vec<Scorecard> = candidates.iter().map(|c| c.scorecard.clone()).collect();
    for (c, d) in candidates.iter_mut().zip(dominated(&cards)) {
        c.dominated = d;
    }
    let best = candidates.iter().max_by(|a, b| {
        a.scorecard
            .raw_composite
            .total_cmp(&b.scorecard.raw_composite)
    });
    let unfilled = best
        .map(|b| unfilled_reasons(ctx, &b.schedule))
        .unwrap_or_default();
    RunResult {
        candidates,
        unfilled,
        rule_issues: ctx.issues.clone(),
    }
}

/// Generate one candidate per profile.
pub fn generate(
    snapshot: Snapshot,
    registry: &Registry,
    opts: &RunOptions,
    env: &mut SolveEnv,
) -> Result<RunResult, SolveError> {
    let ctx = Context::new(snapshot)?;
    let solver = registry.get(&opts.solver)?;
    let solver_id = solver.capabilities().id;
    let mut candidates: Vec<Candidate> = Vec::new();
    for (i, profile) in opts.profiles.iter().enumerate() {
        let avoid: Vec<&Schedule> = candidates.iter().map(|c| &c.schedule).collect();
        let req = SolveRequest {
            profile,
            seed: opts.seed.wrapping_add(i as u64 * 7919),
            max_iterations: opts.max_iterations,
            time_limit_ms: opts.time_limit_ms,
            avoid,
            diversity_weight: opts.diversity_weight,
            start: None,
            keep: None,
            open: None,
            source: Source::Solver,
        };
        let out = solver.solve(&ctx, &req, env)?;
        let scorecard = score(&ctx, &out.schedule, &opts.scoring);
        let overlap = candidates
            .iter()
            .map(|c| overlap(&out.schedule, &c.schedule))
            .fold(0.0, f64::max);
        candidates.push(Candidate {
            index: i as u32,
            profile: profile.id.clone(),
            profile_name: profile.name.clone(),
            solver: solver_id.clone(),
            schedule: out.schedule,
            scorecard,
            objective: out.objective,
            iterations: out.iterations,
            overlap,
            dominated: false,
        });
    }
    Ok(finish(&ctx, candidates))
}
