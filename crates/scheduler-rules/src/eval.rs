//! Rule evaluation. Each rule is implemented once and reports into a [`Sink`]: the solver uses
//! [`TotalsSink`] (penalty sums, no allocation) and the checker collects detailed violations.
//!
//! Evaluation is decomposed so solvers can score incrementally:
//! - [`eval_employee`]: everything about one person's assignments (built-ins + effective rules),
//! - [`eval_shift`]: coverage rules over one shift's staff,
//! - [`eval_demand`]: filled vs. min/target slots for one (shift, job).

use crate::context::Context;
use crate::model::{Category, RuleKind, Severity, Window};
use chrono::NaiveDate;
use scheduler_core::{JobId, PreferenceKind, Priority, ShiftId, ShiftInstance};

/// One assignment of an employee, as indices into the context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot {
    pub shift: u32,
    pub job: u32,
    pub effort: u8,
}

/// One reported breach or penalty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub code: &'static str,
    /// Index into `Context::rules`; `None` for built-in constraints.
    pub rule: Option<u32>,
    pub severity: Severity,
    pub category: Category,
    /// Hard: magnitude (hours, days, slots…). Soft: weight × magnitude.
    pub penalty: f64,
    /// Employee index.
    pub employee: Option<u32>,
    pub shift: Option<ShiftId>,
    pub job: Option<JobId>,
}

pub trait Sink {
    /// `message` is only called by sinks that need text.
    fn hit(&mut self, hit: Hit, message: &dyn Fn() -> String);
}

/// Penalty totals by severity and category.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Totals {
    pub hard: f64,
    pub hard_count: u32,
    pub soft: [f64; 7],
}

impl Totals {
    pub fn soft_total(&self) -> f64 {
        self.soft.iter().sum()
    }

    /// Weighted objective: hard breaches dominate; soft categories scaled by profile multipliers.
    pub fn objective(&self, multipliers: &[f64; 7]) -> f64 {
        HARD_WEIGHT * self.hard
            + self
                .soft
                .iter()
                .zip(multipliers)
                .map(|(s, m)| s * m)
                .sum::<f64>()
    }

    pub fn add(&mut self, o: &Totals) {
        self.hard += o.hard;
        self.hard_count += o.hard_count;
        for (a, b) in self.soft.iter_mut().zip(o.soft) {
            *a += b;
        }
    }

    pub fn sub(&mut self, o: &Totals) {
        self.hard -= o.hard;
        self.hard_count -= o.hard_count;
        for (a, b) in self.soft.iter_mut().zip(o.soft) {
            *a -= b;
        }
    }
}

/// One unit of hard breach outweighs any realistic soft total.
pub const HARD_WEIGHT: f64 = 1.0e6;

#[derive(Debug, Default)]
pub struct TotalsSink {
    pub totals: Totals,
}

impl Sink for TotalsSink {
    fn hit(&mut self, hit: Hit, _message: &dyn Fn() -> String) {
        match hit.severity {
            Severity::Hard => {
                self.totals.hard += hit.penalty.max(1.0);
                self.totals.hard_count += 1;
            }
            Severity::Soft => self.totals.soft[hit.category.index()] += hit.penalty,
        }
    }
}

/// Penalty per missing minimum slot (spec 03 § Objective).
pub fn unfilled_weight(p: Priority) -> f64 {
    match p {
        Priority::Critical => 1000.0,
        Priority::Standard => 300.0,
        Priority::Optional => 50.0,
    }
}

/// Penalty per slot below target (above minimum).
pub const TARGET_SHORTFALL_WEIGHT: f64 = 20.0;

struct Reporter<'a, S: Sink> {
    ctx: &'a Context,
    sink: &'a mut S,
    emp: Option<u32>,
}

impl<S: Sink> Reporter<'_, S> {
    /// Report a rule hit. Hard penalty = magnitude, soft = weight × magnitude.
    fn rule(
        &mut self,
        ri: usize,
        magnitude: f64,
        shift: Option<ShiftId>,
        job: Option<JobId>,
        msg: &dyn Fn() -> String,
    ) {
        let r = &self.ctx.rules[ri];
        let penalty = match r.severity {
            Severity::Hard => magnitude,
            Severity::Soft => r.weight as f64 * magnitude,
        };
        if penalty <= 0.0 {
            return;
        }
        let hit = Hit {
            code: r.kind.type_id(),
            rule: Some(ri as u32),
            severity: r.severity,
            category: r.kind.category(),
            penalty,
            employee: self.emp,
            shift,
            job,
        };
        self.sink.hit(hit, &|| format!("{}: {}", r.id, msg()));
    }

    #[allow(clippy::too_many_arguments)]
    fn builtin(
        &mut self,
        code: &'static str,
        severity: Severity,
        category: Category,
        penalty: f64,
        shift: Option<ShiftId>,
        job: Option<JobId>,
        msg: &dyn Fn() -> String,
    ) {
        let hit = Hit {
            code,
            rule: None,
            severity,
            category,
            penalty,
            employee: self.emp,
            shift,
            job,
        };
        self.sink.hit(hit, msg);
    }
}

fn hours(s: &ShiftInstance, effort: u8) -> f64 {
    s.paid_minutes as f64 * effort as f64 / 100.0 / 60.0
}

/// Inclusive day-index windows `(lo, hi, nominal_days)` over the period.
fn windows(ctx: &Context, w: Window, full_only: bool) -> Vec<(usize, usize, f64)> {
    let n = ctx.period.len_days() as usize;
    match w {
        Window::Period => vec![(0, n - 1, n as f64)],
        Window::Week => {
            let mut out: Vec<(usize, usize, f64)> = Vec::new();
            for (i, d) in ctx.period.days().enumerate() {
                let wk = ctx.week_of(d);
                match out.last_mut() {
                    Some(last)
                        if ctx
                            .week_of(ctx.period.start + chrono::Duration::days(last.0 as i64))
                            == wk =>
                    {
                        last.1 = i
                    }
                    _ => out.push((i, i, 7.0)),
                }
            }
            out
        }
        Window::RollingDays(len) => {
            let len = len as usize;
            let first = if full_only { len.saturating_sub(1) } else { 0 };
            (first..n)
                .map(|hi| (hi.saturating_sub(len - 1), hi, len as f64))
                .collect()
        }
    }
}

/// Lengths of runs of consecutive dates (input sorted, unique) with their last date.
fn runs(dates: &[NaiveDate]) -> Vec<(u32, NaiveDate)> {
    let mut out: Vec<(u32, NaiveDate)> = Vec::new();
    for &d in dates {
        match out.last_mut() {
            Some((len, last)) if *last + chrono::Duration::days(1) == d => {
                *len += 1;
                *last = d;
            }
            _ => out.push((1, d)),
        }
    }
    out
}

/// Evaluate one employee's assignments. `slots` must be sorted (by shift, then job).
pub fn eval_employee<S: Sink>(ctx: &Context, emp: usize, slots: &[Slot], sink: &mut S) {
    let e = &ctx.data.employees[emp];
    let mut rep = Reporter {
        ctx,
        sink,
        emp: Some(emp as u32),
    };
    let who = || format!("{} ({})", e.name, e.number);

    // --- Built-ins: references, eligibility, overlap, effort and combinability ----------------
    for s in slots {
        let sid = ShiftId(s.shift);
        let jid = JobId(s.job);
        let Some(&di) = ctx.demand_index.get(&(sid, jid)) else {
            rep.builtin(
                "NO_DEMAND",
                Severity::Hard,
                Category::Coverage,
                1.0,
                Some(sid),
                Some(jid),
                &|| {
                    format!(
                        "{} is assigned to a job that doesn't run on this shift.",
                        who()
                    )
                },
            );
            continue;
        };
        if ctx.eligible[di].binary_search(&(emp as u32)).is_err() {
            let reason = ctx
                .ineligibility(di, emp)
                .err()
                .map(|r| r.code())
                .unwrap_or("UNKNOWN");
            rep.builtin(
                "INELIGIBLE",
                Severity::Hard,
                Category::Eligibility,
                1.0,
                Some(sid),
                Some(jid),
                &|| {
                    format!(
                        "{} isn't eligible for {} on {} ({reason}).",
                        who(),
                        ctx.data.jobs[s.job as usize].code,
                        ctx.shifts[s.shift as usize].date
                    )
                },
            );
        }
    }
    // Group by shift instance.
    let mut distinct: Vec<(u32, u32)> = Vec::new(); // (shift, total effort)
    let mut i = 0;
    while i < slots.len() {
        let sh = slots[i].shift;
        let mut j = i;
        let mut effort = 0u32;
        while j < slots.len() && slots[j].shift == sh {
            effort += slots[j].effort as u32;
            if j > i && slots[j].job == slots[j - 1].job {
                rep.builtin(
                    "DUPLICATE",
                    Severity::Hard,
                    Category::Coverage,
                    1.0,
                    Some(ShiftId(sh)),
                    Some(JobId(slots[j].job)),
                    &|| format!("{} holds the same job twice in one shift.", who()),
                );
            }
            j += 1;
        }
        if j - i > 1 {
            let group = &slots[i..j];
            if group
                .iter()
                .any(|s| !ctx.data.jobs[s.job as usize].combinable)
            {
                rep.builtin(
                    "NOT_COMBINABLE",
                    Severity::Hard,
                    Category::Coverage,
                    1.0,
                    Some(ShiftId(sh)),
                    None,
                    &|| {
                        format!(
                            "{} has a job that can't be shared with others in the same shift.",
                            who()
                        )
                    },
                );
            }
        }
        if effort > 100 {
            rep.builtin(
                "EFFORT_OVER",
                Severity::Hard,
                Category::Workload,
                (effort - 100) as f64 / 25.0,
                Some(ShiftId(sh)),
                None,
                &|| format!("{} is booked at {effort}% of one shift.", who()),
            );
        }
        distinct.push((sh, effort));
        i = j;
    }
    for w in 0..distinct.len() {
        let a = &ctx.shifts[distinct[w].0 as usize];
        for b in distinct[w + 1..].iter().map(|x| &ctx.shifts[x.0 as usize]) {
            if b.start >= a.end {
                break;
            }
            rep.builtin(
                "OVERLAP",
                Severity::Hard,
                Category::Rest,
                1.0,
                Some(b.id),
                None,
                &|| {
                    format!(
                        "{} has overlapping shifts on {} and {}.",
                        who(),
                        a.date,
                        b.date
                    )
                },
            );
        }
    }

    // --- Per-day aggregates ------------------------------------------------------------------
    let n_days = ctx.period.len_days() as usize;
    let day_idx = |d: NaiveDate| {
        (d - ctx.period.start)
            .num_days()
            .clamp(0, n_days as i64 - 1) as usize
    };
    let mut worked_dates: Vec<NaiveDate> = distinct
        .iter()
        .map(|(s, _)| ctx.shifts[*s as usize].date)
        .collect();
    worked_dates.dedup();
    let leave_days: Vec<bool> = ctx.period.days().map(|d| e.on_approved_leave(d)).collect();

    for &ri in &ctx.emp_rules[emp] {
        let rule = &ctx.rules[ri];
        let tag = rule.filter.tag.as_deref();
        let tagged = |s: &ShiftInstance| tag.is_none_or(|t| s.has_tag(t));
        match &rule.kind {
            RuleKind::EmployeeTypeRestriction {
                employee_type,
                forbidden_jobs,
                forbidden_tags,
            } => {
                if employee_type != &e.employee_type {
                    continue;
                }
                for s in slots {
                    let job = &ctx.data.jobs[s.job as usize];
                    let sh = &ctx.shifts[s.shift as usize];
                    if forbidden_jobs.contains(&job.code)
                        || forbidden_tags.iter().any(|t| sh.has_tag(t))
                    {
                        rep.rule(ri, 1.0, Some(sh.id), Some(JobId(s.job)), &|| {
                            format!(
                                "{} employees can't work {} on {}.",
                                employee_type, job.code, sh.template
                            )
                        });
                    }
                }
            }
            RuleKind::MaxHours {
                hours: limit,
                window,
            }
            | RuleKind::MinHours {
                hours: limit,
                window,
            } => {
                let is_max = matches!(rule.kind, RuleKind::MaxHours { .. });
                let mut per_day = vec![0.0f64; n_days];
                for s in slots {
                    let sh = &ctx.shifts[s.shift as usize];
                    if tagged(sh) {
                        per_day[day_idx(sh.date)] += hours(sh, s.effort);
                    }
                }
                for (lo, hi, nominal) in windows(ctx, *window, !is_max) {
                    let total: f64 = per_day[lo..=hi].iter().sum();
                    if is_max {
                        let over = total - *limit as f64;
                        if over > 1e-6 {
                            rep.rule(ri, over, None, None, &|| {
                                format!("{} works {total:.1} h, over the {limit} h limit.", who())
                            });
                        }
                    } else {
                        let avail = (lo..=hi).filter(|&d| !leave_days[d]).count() as f64;
                        let need = *limit as f64 * avail / nominal;
                        let short = need - total;
                        if short > 1e-6 {
                            rep.rule(ri, short, None, None, &|| {
                                format!(
                                    "{} works {total:.1} h, under the {need:.1} h minimum.",
                                    who()
                                )
                            });
                        }
                    }
                }
            }
            RuleKind::MaxShifts { count, window } | RuleKind::MinShifts { count, window } => {
                let is_max = matches!(rule.kind, RuleKind::MaxShifts { .. });
                let mut per_day = vec![0u32; n_days];
                for (s, _) in &distinct {
                    let sh = &ctx.shifts[*s as usize];
                    if tagged(sh) {
                        per_day[day_idx(sh.date)] += 1;
                    }
                }
                for (lo, hi, nominal) in windows(ctx, *window, !is_max) {
                    let total: u32 = per_day[lo..=hi].iter().sum();
                    if is_max {
                        if total > *count {
                            rep.rule(ri, (total - count) as f64, None, None, &|| {
                                format!("{} has {total} shifts, over the limit of {count}.", who())
                            });
                        }
                    } else {
                        let avail = (lo..=hi).filter(|&d| !leave_days[d]).count() as f64;
                        let need = (*count as f64 * avail / nominal).floor();
                        if (total as f64) < need {
                            rep.rule(ri, need - total as f64, None, None, &|| {
                                format!(
                                    "{} has {total} shifts, under the minimum of {need}.",
                                    who()
                                )
                            });
                        }
                    }
                }
            }
            RuleKind::TargetHours { tolerance_hours } => {
                let total: f64 = slots
                    .iter()
                    .map(|s| hours(&ctx.shifts[s.shift as usize], s.effort))
                    .sum();
                let target = ctx.targets[emp].fte_hours
                    * (n_days - leave_days.iter().filter(|l| **l).count()) as f64
                    / n_days as f64;
                let off = (total - target).abs() - *tolerance_hours as f64;
                if off > 1e-6 {
                    rep.rule(ri, off / 4.0, None, None, &|| {
                        format!(
                            "{} works {total:.1} h against an FTE target of {target:.1} h.",
                            who()
                        )
                    });
                }
            }
            RuleKind::OvertimeThreshold { hours_per_week } => {
                let mut per_day = vec![0.0f64; n_days];
                for s in slots {
                    let sh = &ctx.shifts[s.shift as usize];
                    per_day[day_idx(sh.date)] += hours(sh, s.effort);
                }
                for (lo, hi, _) in windows(ctx, Window::Week, false) {
                    let total: f64 = per_day[lo..=hi].iter().sum();
                    let over = total - *hours_per_week as f64;
                    if over > 1e-6 {
                        rep.rule(ri, over, None, None, &|| {
                            format!("{} has {over:.1} h of overtime in a week.", who())
                        });
                    }
                }
            }
            RuleKind::MinRest { hours: need } => {
                for w in distinct.windows(2) {
                    let (a, b) = (&ctx.shifts[w[0].0 as usize], &ctx.shifts[w[1].0 as usize]);
                    let gap = (b.start - a.end) as f64 / 60.0;
                    if gap >= 0.0 && gap < *need as f64 {
                        rep.rule(ri, *need as f64 - gap, Some(b.id), None, &|| {
                            format!(
                                "{} has {gap:.1} h rest before {} on {}, under {need} h.",
                                who(),
                                b.template,
                                b.date
                            )
                        });
                    }
                }
            }
            RuleKind::MaxConsecutiveDays { days } => {
                for (len, last) in runs(&worked_dates) {
                    if len > *days {
                        rep.rule(ri, (len - days) as f64, None, None, &|| {
                            format!(
                                "{} works {len} days in a row ending {last}, over {days}.",
                                who()
                            )
                        });
                    }
                }
            }
            RuleKind::MaxConsecutiveTag { tag: t, count } => {
                let mut dates: Vec<NaiveDate> = distinct
                    .iter()
                    .map(|(s, _)| &ctx.shifts[*s as usize])
                    .filter(|s| s.has_tag(t))
                    .map(|s| s.date)
                    .collect();
                dates.dedup();
                for (len, last) in runs(&dates) {
                    if len > *count {
                        rep.rule(ri, (len - count) as f64, None, None, &|| {
                            format!(
                                "{} works {len} {t} shifts in a row ending {last}, over {count}.",
                                who()
                            )
                        });
                    }
                }
            }
            RuleKind::ForbiddenSequence {
                from_tag,
                to_tag,
                within_hours,
            } => {
                let within = (*within_hours as f64 * 60.0) as i64;
                for (k, (a, _)) in distinct.iter().enumerate() {
                    let a = &ctx.shifts[*a as usize];
                    if !a.has_tag(from_tag) {
                        continue;
                    }
                    for b in distinct[k + 1..].iter().map(|x| &ctx.shifts[x.0 as usize]) {
                        if b.start - a.end >= within {
                            break;
                        }
                        if b.has_tag(to_tag) {
                            rep.rule(ri, 1.0, Some(b.id), None, &|| format!("{} goes from {from_tag} to {to_tag} on {} within {within_hours} h.", who(), b.date));
                        }
                    }
                }
            }
            RuleKind::DaysOffAfterNights {
                after_nights,
                days_off,
            } => {
                let nights: Vec<&ShiftInstance> = distinct
                    .iter()
                    .map(|(s, _)| &ctx.shifts[*s as usize])
                    .filter(|s| s.has_tag("Night"))
                    .collect();
                let mut dates: Vec<NaiveDate> = nights.iter().map(|s| s.date).collect();
                dates.dedup();
                for (len, last) in runs(&dates) {
                    if len < *after_nights {
                        continue;
                    }
                    let Some(end) = nights
                        .iter()
                        .filter(|s| s.date == last)
                        .map(|s| s.end)
                        .max()
                    else {
                        continue;
                    };
                    let free_until = end + *days_off as i64 * 24 * 60;
                    if let Some(b) = distinct
                        .iter()
                        .map(|(s, _)| &ctx.shifts[*s as usize])
                        .find(|b| b.start >= end && b.start < free_until)
                    {
                        rep.rule(ri, 1.0, Some(b.id), None, &|| format!("{} works {} on {} without {days_off} day(s) off after {len} nights.", who(), b.template, b.date));
                    }
                }
            }
            RuleKind::WeekendCap {
                max_weekends,
                per_weeks,
            } => {
                let mut weeks: Vec<i64> = distinct
                    .iter()
                    .map(|(s, _)| &ctx.shifts[*s as usize])
                    .filter(|s| s.weekend)
                    .map(|s| ctx.week_of(s.date))
                    .collect();
                weeks.dedup();
                let first = ctx.week_of(ctx.period.start);
                let last = ctx.week_of(ctx.period.end);
                let span = *per_weeks as i64;
                let mut start = first;
                loop {
                    let end = start + span - 1;
                    let n = weeks.iter().filter(|w| (start..=end).contains(w)).count() as u32;
                    if n > *max_weekends {
                        rep.rule(ri, (n - max_weekends) as f64, None, None, &|| format!("{} works {n} weekends within {per_weeks} weeks, over {max_weekends}.", who()));
                    }
                    if end >= last {
                        break;
                    }
                    start += 1;
                }
            }
            RuleKind::WeekendBalance
            | RuleKind::NightBalance
            | RuleKind::HolidayBalance
            | RuleKind::HoursBalance => {
                let t = &ctx.targets[emp];
                let h = &ctx.history[emp];
                let p = &ctx.history_peer_avg[emp];
                let (actual, target, label, deadband, unit) = match rule.kind {
                    RuleKind::WeekendBalance => {
                        let mut w: Vec<i64> = distinct
                            .iter()
                            .map(|(s, _)| &ctx.shifts[*s as usize])
                            .filter(|s| s.weekend)
                            .map(|s| ctx.week_of(s.date))
                            .collect();
                        w.dedup();
                        (
                            w.len() as f64 + h.weekends as f64,
                            t.weekends + p.weekends as f64,
                            "weekends",
                            0.5,
                            1.0,
                        )
                    }
                    RuleKind::NightBalance => {
                        let n = distinct
                            .iter()
                            .filter(|(s, _)| ctx.shifts[*s as usize].has_tag("Night"))
                            .count();
                        (
                            n as f64 + h.nights as f64,
                            t.nights + p.nights as f64,
                            "nights",
                            0.5,
                            1.0,
                        )
                    }
                    RuleKind::HolidayBalance => {
                        let n = distinct
                            .iter()
                            .filter(|(s, _)| ctx.shifts[*s as usize].holiday)
                            .count();
                        (
                            n as f64 + h.holidays as f64,
                            t.holidays + p.holidays as f64,
                            "holidays",
                            0.5,
                            1.0,
                        )
                    }
                    _ => {
                        let total: f64 = slots
                            .iter()
                            .map(|s| hours(&ctx.shifts[s.shift as usize], s.effort))
                            .sum();
                        (
                            total + h.hours as f64,
                            t.hours + p.hours as f64,
                            "hours",
                            4.0,
                            8.0,
                        )
                    }
                };
                let dev = ((actual - target).abs() - deadband).max(0.0) / unit;
                if dev > 0.0 {
                    rep.rule(ri, dev * dev, None, None, &|| {
                        format!(
                            "{} has {actual:.1} {label} against a fair share of {target:.1}.",
                            who()
                        )
                    });
                }
            }
            RuleKind::HonorDayOff => {
                for p in &e.preferences {
                    if let PreferenceKind::DayOff { date } = &p.kind {
                        if let Some((s, _)) = distinct
                            .iter()
                            .find(|(s, _)| ctx.shifts[*s as usize].date == *date)
                        {
                            rep.rule(ri, p.weight as f64 / 50.0, Some(ShiftId(*s)), None, &|| {
                                format!("{} asked for {date} off.", who())
                            });
                        }
                    }
                }
            }
            RuleKind::HonorShiftPreference => {
                let prefers: Vec<(&str, u8)> = e
                    .preferences
                    .iter()
                    .filter_map(|p| match &p.kind {
                        PreferenceKind::PreferShift { template } => {
                            Some((template.as_str(), p.weight))
                        }
                        _ => None,
                    })
                    .collect();
                for (s, _) in &distinct {
                    let sh = &ctx.shifts[*s as usize];
                    for p in &e.preferences {
                        if let PreferenceKind::AvoidShift { template } = &p.kind {
                            if template == &sh.template {
                                rep.rule(ri, p.weight as f64 / 50.0, Some(sh.id), None, &|| {
                                    format!("{} prefers not to work {template}.", who())
                                });
                            }
                        }
                    }
                    if !prefers.is_empty() && !prefers.iter().any(|(t, _)| *t == sh.template) {
                        let w = prefers.iter().map(|(_, w)| *w as f64).fold(0.0, f64::max);
                        rep.rule(ri, w / 200.0, Some(sh.id), None, &|| {
                            format!(
                                "{} prefers {} shifts.",
                                who(),
                                prefers
                                    .iter()
                                    .map(|(t, _)| *t)
                                    .collect::<Vec<_>>()
                                    .join("/")
                            )
                        });
                    }
                }
            }
            RuleKind::PendingLeave => {
                for (s, _) in &distinct {
                    let sh = &ctx.shifts[*s as usize];
                    if e.on_pending_leave(sh.date) {
                        rep.rule(ri, 1.0, Some(sh.id), None, &|| {
                            format!("{} has pending leave on {}.", who(), sh.date)
                        });
                    }
                }
            }
            RuleKind::PreferredSkills => {
                for s in slots {
                    let job = &ctx.data.jobs[s.job as usize];
                    let missing = job
                        .skills_preferred
                        .iter()
                        .filter(|p| e.skill_level(&p.skill).is_none_or(|l| l < p.level))
                        .count();
                    if missing > 0 {
                        rep.rule(
                            ri,
                            missing as f64 * 0.5,
                            Some(ShiftId(s.shift)),
                            Some(JobId(s.job)),
                            &|| {
                                format!(
                                    "{} lacks {missing} preferred skill(s) for {}.",
                                    who(),
                                    job.code
                                )
                            },
                        );
                    }
                }
            }
            RuleKind::AvoidOverqualification { max_level_gap } => {
                for s in slots {
                    let job = &ctx.data.jobs[s.job as usize];
                    let gap = job
                        .skills_all
                        .iter()
                        .filter_map(|req| {
                            e.skill_level(&req.skill)
                                .map(|l| l.saturating_sub(req.level))
                        })
                        .max()
                        .unwrap_or(0);
                    if gap > *max_level_gap {
                        rep.rule(
                            ri,
                            (gap - max_level_gap) as f64,
                            Some(ShiftId(s.shift)),
                            Some(JobId(s.job)),
                            &|| {
                                format!(
                                    "{} is over-qualified for {} by {gap} level(s).",
                                    who(),
                                    job.code
                                )
                            },
                        );
                    }
                }
            }
            RuleKind::SkillMix { .. } | RuleKind::LevelPresence { .. } => {}
        }
    }
}

/// Evaluate coverage rules for one shift. `staff` = (employee index, job index) for every
/// assignment on the shift.
pub fn eval_shift<S: Sink>(ctx: &Context, shift: u32, staff: &[(u32, u32)], sink: &mut S) {
    let sh = &ctx.shifts[shift as usize];
    let mut rep = Reporter {
        ctx,
        sink,
        emp: None,
    };
    let mut people: Vec<u32> = staff.iter().map(|(e, _)| *e).collect();
    people.sort_unstable();
    people.dedup();
    for &ri in &ctx.shift_rules {
        let rule = &ctx.rules[ri];
        if rule.filter.tag.as_deref().is_some_and(|t| !sh.has_tag(t)) {
            continue;
        }
        let in_role = |e: &u32| {
            rule.filter
                .role
                .as_ref()
                .is_none_or(|r| ctx.data.employees[*e as usize].has_role(r))
        };
        match &rule.kind {
            RuleKind::SkillMix {
                skill,
                min_level,
                min_count,
            } => {
                let have = people
                    .iter()
                    .filter(|e| in_role(e))
                    .filter(|e| {
                        ctx.data.employees[**e as usize]
                            .skill_level(skill)
                            .is_some_and(|l| l >= *min_level)
                    })
                    .count() as u32;
                if have < *min_count {
                    rep.rule(ri, (min_count - have) as f64, Some(sh.id), None, &|| {
                        format!(
                            "{} {} has {have} staff with {skill} ≥ {min_level}, needs {min_count}.",
                            sh.date, sh.template
                        )
                    });
                }
            }
            RuleKind::LevelPresence { level, min_count } => {
                let have = people
                    .iter()
                    .filter(|e| in_role(e))
                    .filter(|e| &ctx.data.employees[**e as usize].level == level)
                    .count() as u32;
                if have < *min_count {
                    rep.rule(ri, (min_count - have) as f64, Some(sh.id), None, &|| {
                        format!(
                            "{} {} has {have} {level} on shift, needs {min_count}.",
                            sh.date, sh.template
                        )
                    });
                }
            }
            _ => {}
        }
    }
}

/// Evaluate fill level for one demand slot.
pub fn eval_demand<S: Sink>(ctx: &Context, demand: usize, filled: u32, sink: &mut S) {
    let d = &ctx.demand[demand];
    let mut rep = Reporter {
        ctx,
        sink,
        emp: None,
    };
    let label = || {
        format!(
            "{} {} {}",
            ctx.shifts[d.shift.0 as usize].date,
            ctx.shifts[d.shift.0 as usize].template,
            ctx.data.jobs[d.job.0 as usize].code
        )
    };
    if filled < d.min_slots {
        let missing = d.min_slots - filled;
        rep.builtin(
            "UNFILLED",
            Severity::Soft,
            Category::Coverage,
            unfilled_weight(d.priority) * missing as f64,
            Some(d.shift),
            Some(d.job),
            &|| {
                format!(
                    "{}: {missing} of {} required slot(s) unfilled.",
                    label(),
                    d.min_slots
                )
            },
        );
    }
    let base = filled.max(d.min_slots);
    if base < d.target_slots {
        rep.builtin(
            "BELOW_TARGET",
            Severity::Soft,
            Category::Coverage,
            TARGET_SHORTFALL_WEIGHT * (d.target_slots - base) as f64,
            Some(d.shift),
            Some(d.job),
            &|| format!("{}: {filled} staffed, target {}.", label(), d.target_slots),
        );
    }
    if filled > d.target_slots {
        rep.builtin(
            "OVERSTAFFED",
            Severity::Hard,
            Category::Coverage,
            (filled - d.target_slots) as f64,
            Some(d.shift),
            Some(d.job),
            &|| {
                format!(
                    "{}: {filled} staffed, above the target of {}.",
                    label(),
                    d.target_slots
                )
            },
        );
    }
}
