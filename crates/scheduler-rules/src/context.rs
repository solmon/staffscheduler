//! The run snapshot (spec 03 § Run inputs) and the compiled [`Context`] that solvers, checkers
//! and scoring all evaluate against.

use crate::model::Rule;
use crate::resolve::{effective_rules, shift_rules, validate_rules, RuleIssue};
use chrono::{Datelike, Duration, NaiveDate};
use scheduler_core::{
    demand, eligibility, expand_shifts, Assignment, CalendarError, Dataset, Demand, Ineligible,
    JobId, Period, Schedule, ShiftId, ShiftInstance,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[cfg(feature = "wasm")]
use tsify::Tsify;

/// Totals from closed periods within the fairness lookback (spec 02 § Fairness).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct HistoryEntry {
    pub employee_number: String,
    pub weekends: u32,
    pub nights: u32,
    pub holidays: u32,
    pub hours: f32,
}

/// Immutable input to a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Snapshot {
    pub data: Dataset,
    pub period: Period,
    pub rules: Vec<Rule>,
    pub history: Vec<HistoryEntry>,
    /// Assignments that must be kept (locked draft cells, past shifts during repair).
    pub locked: Vec<Assignment>,
    /// Published version used for stability metrics and repair.
    pub baseline: Option<Schedule>,
}

#[derive(Debug, thiserror::Error)]
pub enum ContextError {
    #[error(transparent)]
    Calendar(#[from] CalendarError),
    #[error("rule set has blocking issues: {}", .0.iter().map(|i| i.message.as_str()).collect::<Vec<_>>().join("; "))]
    Rules(Vec<RuleIssue>),
}

/// Per-employee fairness targets for the period (decomposable approximation of peer balance).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Targets {
    pub weekends: f64,
    pub nights: f64,
    pub holidays: f64,
    pub hours: f64,
    /// FTE × 40 h × weeks.
    pub fte_hours: f64,
}

/// Compiled snapshot: shifts expanded, demand indexed, rules resolved, eligibility precomputed.
pub struct Context {
    pub data: Dataset,
    pub period: Period,
    pub rules: Vec<Rule>,
    pub shifts: Vec<ShiftInstance>,
    pub demand: Vec<Demand>,
    pub demand_index: HashMap<(ShiftId, JobId), usize>,
    /// Effective (non-coverage) rule indices per employee index.
    pub emp_rules: Vec<Vec<usize>>,
    pub shift_rules: Vec<usize>,
    /// Eligible employee indices per demand index.
    pub eligible: Vec<Vec<u32>>,
    pub targets: Vec<Targets>,
    pub history: Vec<HistoryEntry>,
    /// Peer-average history per employee (same role + type), for balance terms.
    pub history_peer_avg: Vec<HistoryEntry>,
    pub locked: Vec<Assignment>,
    pub baseline: Option<Schedule>,
    pub week_anchor: NaiveDate,
    pub issues: Vec<RuleIssue>,
}

impl Context {
    pub fn new(snap: Snapshot) -> Result<Self, ContextError> {
        let Snapshot {
            mut data,
            period,
            rules,
            history,
            locked,
            baseline,
        } = snap;
        data.resolve_titles();
        let issues = validate_rules(&rules, &data, period.start);
        if issues.iter().any(|i| i.blocking) {
            return Err(ContextError::Rules(issues));
        }
        let shifts = expand_shifts(&data, &period)?;
        let demand = demand(&data, &shifts);
        let demand_index = demand
            .iter()
            .enumerate()
            .map(|(i, d)| ((d.shift, d.job), i))
            .collect();
        let emp_rules = data
            .employees
            .iter()
            .map(|e| effective_rules(&rules, e, &data, period.start))
            .collect();
        let shift_rules = shift_rules(&rules, &data, period.start);
        let dept = data.department.code.clone();
        let eligible = demand
            .iter()
            .map(|d| {
                let job = &data.jobs[d.job.0 as usize];
                let shift = &shifts[d.shift.0 as usize];
                data.employees
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| eligibility(e, job, shift, &dept).is_ok())
                    .map(|(i, _)| i as u32)
                    .collect()
            })
            .collect();
        let week_anchor =
            period.start - Duration::days(period.start.weekday().num_days_from_monday() as i64);
        let mut ctx = Context {
            data,
            period,
            rules,
            shifts,
            demand,
            demand_index,
            emp_rules,
            shift_rules,
            eligible,
            targets: Vec::new(),
            history: Vec::new(),
            history_peer_avg: Vec::new(),
            locked,
            baseline,
            week_anchor,
            issues,
        };
        ctx.compute_targets(&history);
        Ok(ctx)
    }

    /// Why each employee can't take a demand slot (for explanations).
    pub fn ineligibility(&self, demand_idx: usize, emp_idx: usize) -> Result<(), Ineligible> {
        let d = &self.demand[demand_idx];
        eligibility(
            &self.data.employees[emp_idx],
            &self.data.jobs[d.job.0 as usize],
            &self.shifts[d.shift.0 as usize],
            &self.data.department.code,
        )
    }

    pub fn week_of(&self, date: NaiveDate) -> i64 {
        (date - self.week_anchor).num_days().div_euclid(7)
    }

    pub fn weeks_in_period(&self) -> f64 {
        self.period.len_days() as f64 / 7.0
    }

    fn compute_targets(&mut self, history: &[HistoryEntry]) {
        // Demand-weighted share of weekend/night/holiday/hours work per role, split by FTE.
        let mut role_totals: HashMap<&str, (f64, f64, f64, f64)> = HashMap::new();
        for d in &self.demand {
            let job = &self.data.jobs[d.job.0 as usize];
            let s = &self.shifts[d.shift.0 as usize];
            let n = d.min_slots as f64;
            let eff = d.effort_pct as f64 / 100.0;
            let share = 1.0 / job.allowed_roles.len().max(1) as f64;
            for r in &job.allowed_roles {
                let t = role_totals.entry(r.as_str()).or_default();
                t.0 += if s.weekend { n * eff * share } else { 0.0 };
                t.1 += if s.has_tag("Night") {
                    n * eff * share
                } else {
                    0.0
                };
                t.2 += if s.holiday { n * eff * share } else { 0.0 };
                t.3 += n * eff * share * s.paid_minutes as f64 / 60.0;
            }
        }
        let mut role_fte: HashMap<&str, f64> = HashMap::new();
        for e in self.data.employees.iter().filter(|e| e.active) {
            *role_fte.entry(e.primary_role.as_str()).or_default() += e.fte.max(0.05) as f64;
        }
        let weeks = self.weeks_in_period();
        self.targets = self
            .data
            .employees
            .iter()
            .map(|e| {
                let fte = e.fte.max(0.05) as f64;
                let share = fte
                    / role_fte
                        .get(e.primary_role.as_str())
                        .copied()
                        .unwrap_or(fte);
                let t = role_totals
                    .get(e.primary_role.as_str())
                    .copied()
                    .unwrap_or_default();
                // Weekends are counted per weekend (two days), so halve the day-based demand.
                Targets {
                    weekends: t.0 * share / 2.0,
                    nights: t.1 * share,
                    holidays: t.2 * share,
                    hours: t.3 * share,
                    fte_hours: fte * 40.0 * weeks,
                }
            })
            .collect();
        let by_number: HashMap<&str, &HistoryEntry> = history
            .iter()
            .map(|h| (h.employee_number.as_str(), h))
            .collect();
        self.history = self
            .data
            .employees
            .iter()
            .map(|e| {
                by_number
                    .get(e.number.as_str())
                    .map(|h| (*h).clone())
                    .unwrap_or_else(|| HistoryEntry {
                        employee_number: e.number.clone(),
                        ..Default::default()
                    })
            })
            .collect();
        let mut groups: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
        for (i, e) in self.data.employees.iter().enumerate() {
            groups
                .entry((e.primary_role.as_str(), e.employee_type.as_str()))
                .or_default()
                .push(i);
        }
        self.history_peer_avg = vec![HistoryEntry::default(); self.data.employees.len()];
        for members in groups.values() {
            let n = members.len() as f32;
            let avg = HistoryEntry {
                employee_number: String::new(),
                weekends: (members
                    .iter()
                    .map(|&i| self.history[i].weekends)
                    .sum::<u32>() as f32
                    / n)
                    .round() as u32,
                nights: (members.iter().map(|&i| self.history[i].nights).sum::<u32>() as f32 / n)
                    .round() as u32,
                holidays: (members
                    .iter()
                    .map(|&i| self.history[i].holidays)
                    .sum::<u32>() as f32
                    / n)
                    .round() as u32,
                hours: members.iter().map(|&i| self.history[i].hours).sum::<f32>() / n,
            };
            for &i in members {
                self.history_peer_avg[i] = avg.clone();
            }
        }
    }

    pub fn employee_index(&self) -> HashMap<scheduler_core::EmployeeId, usize> {
        self.data
            .employees
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id, i))
            .collect()
    }
}
