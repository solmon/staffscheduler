//! Call-out repair (spec 03 § Repair): remove the absent person, then offer options at growing
//! repair radius while penalizing every change to the published schedule.

use crate::run::{finish, overlap, Candidate, RunResult};
use crate::{Profile, Registry, SolveEnv, SolveError, SolveRequest};
use chrono::NaiveDate;
use scheduler_core::{EmployeeId, Leave, Schedule, Source};
use scheduler_rules::{Context, Snapshot};
use scheduler_scoring::{score, ScoringConfig};
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Callout {
    pub employee: EmployeeId,
    #[cfg_attr(feature = "wasm", tsify(type = "string"))]
    pub start: NaiveDate,
    /// Inclusive.
    #[cfg_attr(feature = "wasm", tsify(type = "string"))]
    pub end: NaiveDate,
    /// Category only (e.g. `Sick`, `Family`), never a medical reason.
    pub category: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct RepairOptions {
    pub solver: String,
    /// 1 = fill only the vacated slots, 2 = may change the affected days ±1, 3 = may change
    /// anything from the call-out start onward.
    pub radius_levels: Vec<u8>,
    pub seed: u64,
    pub max_iterations: u64,
    pub time_limit_ms: Option<f64>,
    /// Penalty per published assignment changed.
    pub stability_weight: f64,
    pub scoring: ScoringConfig,
}

impl Default for RepairOptions {
    fn default() -> Self {
        RepairOptions {
            solver: "auto".into(),
            radius_levels: vec![1, 2, 3],
            seed: 1,
            max_iterations: 20_000,
            time_limit_ms: None,
            stability_weight: 200.0,
            scoring: ScoringConfig::default(),
        }
    }
}

/// Repair `published` after a call-out. Candidates are ordered by radius.
pub fn repair(
    mut snapshot: Snapshot,
    published: &Schedule,
    callout: &Callout,
    registry: &Registry,
    opts: &RepairOptions,
    env: &mut SolveEnv,
) -> Result<RunResult, SolveError> {
    if let Some(e) = snapshot
        .data
        .employees
        .iter_mut()
        .find(|e| e.id == callout.employee)
    {
        e.leave.push(Leave {
            start: callout.start,
            end: callout.end,
            category: callout.category.clone(),
            approved: true,
        });
    }
    snapshot.baseline = Some(published.clone());
    let ctx = Context::new(snapshot)?;
    let in_callout = |date: NaiveDate| callout.start <= date && date <= callout.end;
    let start = Schedule {
        assignments: published
            .assignments
            .iter()
            .filter(|a| {
                !(a.employee == callout.employee
                    && ctx
                        .shifts
                        .get(a.shift.0 as usize)
                        .is_some_and(|s| in_callout(s.date)))
            })
            .cloned()
            .collect(),
    };
    let vacated: Vec<usize> = published
        .assignments
        .iter()
        .filter(|a| !start.assignments.contains(a))
        .filter_map(|a| ctx.demand_index.get(&(a.shift, a.job)).copied())
        .collect();
    let solver = registry.get(&opts.solver)?;
    let solver_id = solver.capabilities().id;
    let balanced = Profile::by_id("balanced").expect("default profile");
    let mut candidates: Vec<Candidate> = Vec::new();
    for (i, &level) in opts.radius_levels.iter().enumerate() {
        let open: Vec<bool> = (0..ctx.demand.len())
            .map(|d| {
                let date = ctx.shifts[ctx.demand[d].shift.0 as usize].date;
                match level {
                    0 | 1 => vacated.contains(&d),
                    2 => {
                        date >= callout.start - chrono::Duration::days(1)
                            && date <= callout.end + chrono::Duration::days(1)
                    }
                    _ => date >= callout.start,
                }
            })
            .collect();
        let req = SolveRequest {
            profile: &balanced,
            seed: opts.seed.wrapping_add(i as u64 * 104_729),
            max_iterations: opts.max_iterations,
            time_limit_ms: opts.time_limit_ms,
            avoid: Vec::new(),
            diversity_weight: 0.0,
            start: Some(&start),
            keep: Some((&start, opts.stability_weight)),
            open: Some(open),
            source: Source::Repair,
        };
        let mut out = solver.solve(&ctx, &req, env)?;
        // Keep published provenance on unchanged assignments.
        for a in &mut out.schedule.assignments {
            if let Some(p) = start
                .assignments
                .iter()
                .find(|p| p.shift == a.shift && p.job == a.job && p.employee == a.employee)
            {
                a.source = p.source;
                a.locked = p.locked;
            }
        }
        let scorecard = score(&ctx, &out.schedule, &opts.scoring);
        let ov = overlap(&out.schedule, published);
        candidates.push(Candidate {
            index: i as u32,
            profile: format!("radius-{level}"),
            profile_name: format!("Repair radius {level}"),
            solver: solver_id.clone(),
            schedule: out.schedule,
            scorecard,
            objective: out.objective,
            iterations: out.iterations,
            overlap: ov,
            dominated: false,
        });
    }
    Ok(finish(&ctx, candidates))
}
