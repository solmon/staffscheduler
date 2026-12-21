//! Independent checker (FR-RUN-010): full re-evaluation of a schedule, with detailed violations.

use crate::context::Context;
use crate::eval::{eval_demand, eval_employee, eval_shift, Hit, Sink, Slot, Totals, TotalsSink};
use crate::model::{Category, Severity};
use scheduler_core::{EmployeeId, JobId, Schedule, ShiftId, Unfilled};
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Violation {
    /// Catalog type id (`R-SEQ-01`) or built-in code (`OVERLAP`, `UNFILLED`, …).
    pub code: String,
    pub rule_id: Option<String>,
    pub severity: Severity,
    pub category: Category,
    pub employee: Option<EmployeeId>,
    pub shift: Option<ShiftId>,
    pub job: Option<JobId>,
    pub message: String,
    pub penalty: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct CheckReport {
    pub violations: Vec<Violation>,
    pub unfilled: Vec<Unfilled>,
    pub hard_count: u32,
    pub soft_penalty: f64,
    /// Soft penalty by [`Category`] index.
    pub soft_by_category: [f64; 7],
}

impl CheckReport {
    pub fn is_valid(&self) -> bool {
        self.hard_count == 0
    }
}

struct Collect<'a> {
    ctx: &'a Context,
    out: Vec<Violation>,
    totals: TotalsSink,
}

impl Sink for Collect<'_> {
    fn hit(&mut self, hit: Hit, message: &dyn Fn() -> String) {
        self.totals.hit(hit, message);
        self.out.push(Violation {
            code: hit.code.into(),
            rule_id: hit.rule.map(|r| self.ctx.rules[r as usize].id.clone()),
            severity: hit.severity,
            category: hit.category,
            employee: hit.employee.map(|e| self.ctx.data.employees[e as usize].id),
            shift: hit.shift,
            job: hit.job,
            message: message(),
            penalty: hit.penalty,
        });
    }
}

/// Map a schedule to per-employee slots and per-demand fill counts, reporting bad references,
/// effort mismatches and broken locks into `sink`.
pub fn index_schedule<S: Sink>(
    ctx: &Context,
    schedule: &Schedule,
    sink: &mut S,
) -> (Vec<Vec<Slot>>, Vec<u32>) {
    let by_id = ctx.employee_index();
    let mut slots = vec![Vec::new(); ctx.data.employees.len()];
    let mut fill = vec![0u32; ctx.demand.len()];
    let mut bad = |code: &'static str, a: &scheduler_core::Assignment, msg: String| {
        let hit = Hit {
            code,
            rule: None,
            severity: Severity::Hard,
            category: Category::Coverage,
            penalty: 1.0,
            employee: by_id.get(&a.employee).map(|i| *i as u32),
            shift: Some(a.shift),
            job: Some(a.job),
        };
        sink.hit(hit, &|| msg.clone());
    };
    for a in &schedule.assignments {
        let Some(&emp) = by_id.get(&a.employee) else {
            bad(
                "INVALID_REF",
                a,
                format!("Assignment refers to unknown employee id {}.", a.employee.0),
            );
            continue;
        };
        if a.shift.0 as usize >= ctx.shifts.len() || a.job.0 as usize >= ctx.data.jobs.len() {
            bad(
                "INVALID_REF",
                a,
                "Assignment refers to an unknown shift or job.".into(),
            );
            continue;
        }
        let job = &ctx.data.jobs[a.job.0 as usize];
        if a.effort_pct != job.effort_pct {
            bad(
                "EFFORT_MISMATCH",
                a,
                format!(
                    "Assignment effort {}% differs from job {} effort {}%.",
                    a.effort_pct, job.code, job.effort_pct
                ),
            );
        }
        if let Some(&d) = ctx.demand_index.get(&(a.shift, a.job)) {
            fill[d] += 1;
        }
        slots[emp].push(Slot {
            shift: a.shift.0,
            job: a.job.0,
            effort: a.effort_pct,
        });
    }
    for l in &ctx.locked {
        if !schedule
            .assignments
            .iter()
            .any(|a| a.shift == l.shift && a.job == l.job && a.employee == l.employee)
        {
            bad(
                "LOCK_BROKEN",
                l,
                "A locked assignment is missing from the schedule.".into(),
            );
        }
    }
    for s in &mut slots {
        s.sort_unstable();
    }
    (slots, fill)
}

/// Evaluate everything into any sink.
pub fn evaluate<S: Sink>(ctx: &Context, schedule: &Schedule, sink: &mut S) {
    let (slots, fill) = index_schedule(ctx, schedule, sink);
    let mut per_shift: Vec<Vec<(u32, u32)>> = vec![Vec::new(); ctx.shifts.len()];
    for (emp, ss) in slots.iter().enumerate() {
        eval_employee(ctx, emp, ss, sink);
        for s in ss {
            per_shift[s.shift as usize].push((emp as u32, s.job));
        }
    }
    for (sh, staff) in per_shift.iter().enumerate() {
        eval_shift(ctx, sh as u32, staff, sink);
    }
    for (d, f) in fill.iter().enumerate() {
        eval_demand(ctx, d, *f, sink);
    }
}

/// Penalty totals only (no messages).
pub fn totals(ctx: &Context, schedule: &Schedule) -> Totals {
    let mut sink = TotalsSink::default();
    evaluate(ctx, schedule, &mut sink);
    sink.totals
}

/// Full check with violations, sorted hard-first then by penalty.
pub fn check(ctx: &Context, schedule: &Schedule) -> CheckReport {
    let mut sink = Collect {
        ctx,
        out: Vec::new(),
        totals: TotalsSink::default(),
    };
    evaluate(ctx, schedule, &mut sink);
    let mut violations = sink.out;
    violations.sort_by(|a, b| {
        (a.severity != Severity::Hard)
            .cmp(&(b.severity != Severity::Hard))
            .then(b.penalty.total_cmp(&a.penalty))
    });
    let t = sink.totals.totals;
    CheckReport {
        violations,
        unfilled: schedule.unfilled(&ctx.demand),
        hard_count: t.hard_count,
        soft_penalty: t.soft_total(),
        soft_by_category: t.soft,
    }
}
