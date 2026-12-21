//! Pure-Rust greedy constructor: quick draft, heuristic starting point and test oracle.
//! Runs on web (WASM) and desktop.

use crate::{Capabilities, Platform, SolveError, Solver};
use scheduler_core::{Assignment, Problem, Schedule};
use std::collections::{HashMap, HashSet};

/// Fills the most constrained shifts first (fewest eligible people), giving each slot to the
/// eligible person with the fewest assignments so far. Deterministic, fast, not optimal.
#[derive(Debug, Default, Clone, Copy)]
pub struct GreedySolver;

impl Solver for GreedySolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            id: "greedy".into(),
            name: "Quick draft (greedy)".into(),
            platforms: vec![Platform::Web, Platform::Desktop],
            proves_optimality: false,
            supports_repair: false,
            license: "MIT".into(),
        }
    }

    fn solve(&self, problem: &Problem) -> Result<Schedule, SolveError> {
        // Precompute eligibility once (the "problem index" in miniature).
        let eligible: HashMap<_, Vec<_>> = problem
            .shifts
            .iter()
            .map(|sh| {
                (
                    sh.id,
                    problem.staff.iter().filter(|p| p.can_work(sh)).collect(),
                )
            })
            .collect();
        let mut shifts: Vec<_> = problem.shifts.iter().collect();
        shifts.sort_by_key(|s| (eligible[&s.id].len(), s.date, s.start, s.id));

        let mut load: HashMap<_, u32> = HashMap::new();
        let mut busy_days = HashSet::new();
        let mut assignments = Vec::new();

        for shift in shifts {
            for _ in 0..shift.headcount {
                let pick = eligible[&shift.id]
                    .iter()
                    .filter(|p| !busy_days.contains(&(p.id, shift.date)))
                    .filter(|p| load.get(&p.id).copied().unwrap_or(0) < p.max_shifts)
                    .min_by_key(|p| (load.get(&p.id).copied().unwrap_or(0), p.id));
                let Some(person) = pick else { break };
                *load.entry(person.id).or_default() += 1;
                busy_days.insert((person.id, shift.date));
                assignments.push(Assignment {
                    shift_id: shift.id,
                    staff_id: person.id,
                });
            }
        }
        Ok(Schedule::from_assignments(problem, assignments))
    }
}
