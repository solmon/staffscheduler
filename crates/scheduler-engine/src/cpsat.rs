//! Google OR-Tools CP-SAT backend (feature `cpsat`, desktop only).
//!
//! Model: one boolean per (open demand, eligible employee), plus a boolean fixed to 1 for every
//! existing assignment the solver may not change (closed demands in a repair, locked cells), so
//! those still count toward coverage, effort and rest. Hard: fill ≤ target, effort per person per
//! shift ≤ 100%, non-combinable jobs alone, no overlapping or too-close shifts (MinRest from the
//! effective rules). Objective: priority-weighted coverage. The solution replaces the open demands'
//! assignees; it is then polished by the shared local search, which also enforces every other rule
//! through the evaluator, and finally re-checked like every backend. If the fixed assignments are
//! infeasible on their own, it falls back to local search from the request.

use crate::state::State;
use crate::{Capabilities, Platform, SolveEnv, SolveError, SolveOutput, SolveRequest, Solver};
use cp_sat::builder::{BoolVar, CpModelBuilder, LinearExpr};
use cp_sat::proto::CpSolverStatus;
use scheduler_rules::{unfilled_weight, Context, RuleKind};
use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct CpSatSolver;

impl Solver for CpSatSolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            id: "cpsat".into(),
            name: "OR-Tools CP-SAT".into(),
            description: "Exact coverage model solved by OR-Tools, then polished by local search. Desktop only.".into(),
            platforms: vec![Platform::Desktop],
            proves_optimality: true,
            supports_repair: true,
            license: "Apache-2.0".into(),
        }
    }

    fn solve(
        &self,
        ctx: &Context,
        req: &SolveRequest,
        env: &mut SolveEnv,
    ) -> Result<SolveOutput, SolveError> {
        let mut st: State = req.state(ctx);
        let is_open = |d: usize| req.open.as_ref().is_none_or(|o| o[d]);
        let fixed = |st: &State, d: usize, e: u32| {
            st.has(d, e) && (!is_open(d) || st.locked.contains(&(d as u32, e)))
        };
        let mut model = CpModelBuilder::default();
        let mut vars: Vec<(usize, u32, BoolVar)> = Vec::new();
        for (d, el) in ctx.eligible.iter().enumerate() {
            for &e in el {
                if !is_open(d) && !st.has(d, e) {
                    continue;
                }
                let v = model.new_bool_var();
                if fixed(&st, d, e) {
                    model.add_eq(LinearExpr::from(v), 1);
                }
                vars.push((d, e, v));
            }
        }
        let mut by_demand: HashMap<usize, Vec<BoolVar>> = HashMap::new();
        let mut by_emp_shift: HashMap<(u32, u32), Vec<(usize, BoolVar)>> = HashMap::new();
        for &(d, e, v) in &vars {
            by_demand.entry(d).or_default().push(v);
            by_emp_shift
                .entry((e, ctx.demand[d].shift.0))
                .or_default()
                .push((d, v));
        }
        for (d, vs) in &by_demand {
            // Fixed assignees without a variable (no longer eligible) still take a slot.
            let held = st.assignees[*d]
                .iter()
                .filter(|&&e| fixed(&st, *d, e) && ctx.eligible[*d].binary_search(&e).is_err())
                .count() as i64;
            model.add_le(
                vs.iter().map(|&v| (1, v)).collect::<LinearExpr>(),
                (ctx.demand[*d].target_slots as i64 - held).max(0),
            );
        }
        // Per person per shift: effort ≤ 100 and non-combinable jobs alone; `works` indicator.
        let mut works: HashMap<(u32, u32), BoolVar> = HashMap::new();
        for ((e, sh), vs) in &by_emp_shift {
            model.add_le(
                vs.iter()
                    .map(|(d, v)| (ctx.demand[*d].effort_pct as i64, *v))
                    .collect::<LinearExpr>(),
                100,
            );
            for (d, v) in vs {
                if !ctx.data.jobs[ctx.demand[*d].job.0 as usize].combinable {
                    let others: LinearExpr = vs
                        .iter()
                        .filter(|(d2, _)| d2 != d)
                        .map(|(_, v2)| (1, *v2))
                        .collect();
                    // v ⇒ no other job on this shift: others + n·v ≤ n
                    let n = vs.len() as i64;
                    model.add_le(others + LinearExpr::from((n, *v)), n);
                }
            }
            let w = model.new_bool_var();
            for (_, v) in vs {
                model.add_le(LinearExpr::from((1, *v)) - LinearExpr::from((1, w)), 0);
            }
            works.insert((*e, *sh), w);
        }
        // Rest / overlap between shift pairs per person.
        for (emp, rules) in ctx.emp_rules.iter().enumerate() {
            let rest_min = rules
                .iter()
                .filter_map(|&r| match ctx.rules[r].kind {
                    RuleKind::MinRest { hours }
                        if ctx.rules[r].severity == scheduler_rules::Severity::Hard =>
                    {
                        Some((hours * 60.0) as i64)
                    }
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            let mine: Vec<(u32, &BoolVar)> = works
                .iter()
                .filter(|((e, _), _)| *e as usize == emp)
                .map(|((_, s), w)| (*s, w))
                .collect();
            for (i, (sa, wa)) in mine.iter().enumerate() {
                for (sb, wb) in &mine[i + 1..] {
                    let (a, b) = (&ctx.shifts[*sa as usize], &ctx.shifts[*sb as usize]);
                    let (first, second) = if a.start <= b.start { (a, b) } else { (b, a) };
                    if second.start - first.end < rest_min || first.overlaps(second) {
                        model.add_at_most_one([**wa, **wb]);
                    }
                }
            }
        }
        let objective: LinearExpr = vars
            .iter()
            .map(|&(d, _, v)| ((unfilled_weight(ctx.demand[d].priority) * 10.0) as i64, v))
            .collect();
        model.maximize(objective);
        let response = model.solve();
        if !matches!(
            response.status(),
            CpSolverStatus::Optimal | CpSolverStatus::Feasible
        ) {
            return crate::HeuristicSolver::default().solve(ctx, req, env);
        }
        // The solution replaces the open demands' assignees (locked cells stay).
        for &(d, e, v) in &vars {
            if !is_open(d) {
                continue;
            }
            let chosen = v.solution_value(&response);
            if chosen && !st.has(d, e) {
                st.add(d, e);
            } else if !chosen && st.has(d, e) && !st.locked.contains(&(d as u32, e)) {
                st.remove(d, e);
            }
        }
        for d in (0..ctx.demand.len()).filter(|&d| is_open(d)) {
            let gone: Vec<u32> = st.assignees[d]
                .iter()
                .copied()
                .filter(|&e| {
                    ctx.eligible[d].binary_search(&e).is_err()
                        && !st.locked.contains(&(d as u32, e))
                })
                .collect();
            for e in gone {
                st.remove(d, e);
            }
        }
        st.strip_hard();
        let start = st.to_schedule(req.source);
        // Polish with the shared local search from the CP-SAT start.
        let polish = SolveRequest {
            start: Some(&start),
            avoid: req.avoid.clone(),
            keep: req.keep,
            open: req.open.clone(),
            ..*req
        };
        crate::HeuristicSolver::default().solve(ctx, &polish, env)
    }
}
