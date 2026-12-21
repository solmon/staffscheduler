//! Google OR-Tools CP-SAT backend (feature `cpsat`, desktop only). Not yet compiled against a
//! real OR-Tools install — treat as a sketch until CI builds it.
//!
//! Model: one boolean per eligible (staff, shift) pair; maximize total coverage subject to the
//! hard rules in the crate docs.

use crate::{Capabilities, Platform, SolveError, Solver};
use cp_sat::builder::{BoolVar, CpModelBuilder, LinearExpr};
use cp_sat::proto::CpSolverStatus;
use scheduler_core::{Assignment, Problem, Schedule};
use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct CpSatSolver;

impl Solver for CpSatSolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            id: "cpsat".into(),
            name: "OR-Tools CP-SAT".into(),
            platforms: vec![Platform::Desktop],
            proves_optimality: true,
            supports_repair: true,
            license: "Apache-2.0".into(),
        }
    }

    fn solve(&self, problem: &Problem) -> Result<Schedule, SolveError> {
        let mut model = CpModelBuilder::default();
        let mut vars: Vec<(Assignment, BoolVar)> = Vec::new();
        for shift in &problem.shifts {
            for person in problem.staff.iter().filter(|p| p.can_work(shift)) {
                let a = Assignment {
                    shift_id: shift.id,
                    staff_id: person.id,
                };
                vars.push((a, model.new_bool_var()));
            }
        }

        let sum = |vs: &[BoolVar]| vs.iter().map(|v| (1, v.clone())).collect::<LinearExpr>();

        let mut by_shift: HashMap<_, Vec<BoolVar>> = HashMap::new();
        let mut by_staff: HashMap<_, Vec<BoolVar>> = HashMap::new();
        let mut by_staff_day: HashMap<_, Vec<BoolVar>> = HashMap::new();
        let dates: HashMap<_, _> = problem.shifts.iter().map(|s| (s.id, s.date)).collect();
        for (a, v) in &vars {
            by_shift.entry(a.shift_id).or_default().push(v.clone());
            by_staff.entry(a.staff_id).or_default().push(v.clone());
            by_staff_day
                .entry((a.staff_id, dates[&a.shift_id]))
                .or_default()
                .push(v.clone());
        }

        for shift in &problem.shifts {
            if let Some(vs) = by_shift.get(&shift.id) {
                model.add_le(sum(vs), shift.headcount as i64);
            }
        }
        for person in &problem.staff {
            if let Some(vs) = by_staff.get(&person.id) {
                model.add_le(sum(vs), person.max_shifts as i64);
            }
        }
        for vs in by_staff_day.values() {
            model.add_at_most_one(vs.iter().cloned());
        }

        let all: Vec<_> = vars.iter().map(|(_, v)| v.clone()).collect();
        model.maximize(sum(&all));

        let response = model.solve();
        match response.status() {
            CpSolverStatus::Optimal | CpSolverStatus::Feasible => {
                let assignments = vars
                    .into_iter()
                    .filter(|(_, v)| v.solution_value(&response))
                    .map(|(a, _)| a)
                    .collect();
                Ok(Schedule::from_assignments(problem, assignments))
            }
            status => Err(SolveError::Infeasible(format!("{status:?}"))),
        }
    }
}
