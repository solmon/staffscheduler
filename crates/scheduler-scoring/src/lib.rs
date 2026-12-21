//! Scorecards (spec 04): metrics computed only from (snapshot, schedule) (FR-SCO-001), the
//! configurable 0–100 composite (FR-SCO-010/011), dominance flags (FR-SCO-021) and schedule
//! differences (FR-SCO-022). Same code runs natively and in WASM (FR-SCO-002).

use chrono::{Datelike, NaiveDate};
use scheduler_core::{Assignment, EmployeeId, JobId, PreferenceKind, Schedule, ShiftId};
use scheduler_rules::{check, index_schedule, CheckReport, Context, Hit, Severity, Sink, Slot};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub enum MetricCategory {
    Coverage,
    Workload,
    Rest,
    Fairness,
    Preferences,
    Skills,
    Stability,
    Cost,
    Validity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub enum Better {
    Higher,
    Lower,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Metric {
    pub id: String,
    pub category: MetricCategory,
    pub label: String,
    pub value: f64,
    pub unit: String,
    pub better: Better,
    /// 0–1 after the target/threshold mapping.
    pub sub: f64,
    pub weight: f64,
    /// Extra context, e.g. "min 4 · mean 9.5 · sd 2.1".
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct EmployeeStats {
    pub employee: EmployeeId,
    pub hours: f64,
    pub target_hours: f64,
    pub shifts: u32,
    pub weekends: u32,
    pub nights: u32,
    pub holidays: u32,
    /// Smallest rest gap in hours; `None` with fewer than two shifts.
    pub min_rest_hours: Option<f64>,
    pub longest_run: u32,
    pub requests: u32,
    pub requests_honored: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct CategoryScore {
    pub category: MetricCategory,
    /// 0–100, weighted mean of the category's sub-scores.
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Scorecard {
    pub metrics: Vec<Metric>,
    /// 0–100, or `None` (Invalid) when any hard rule is broken (FR-SCO-003).
    pub composite: Option<f64>,
    /// Composite ignoring validity, so invalid drafts can still be ranked while editing.
    pub raw_composite: f64,
    pub categories: Vec<CategoryScore>,
    pub employees: Vec<EmployeeStats>,
    pub check: CheckReport,
}

/// Per-metric override of the default mapping and weight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct MetricConfig {
    pub id: String,
    pub weight: Option<f64>,
    pub target: Option<f64>,
    pub threshold: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct ScoringConfig {
    pub metrics: Vec<MetricConfig>,
    /// Cost multiplier per employee type (default: FT/PT 1.0, PRN 1.15, CONTRACT 1.3, AGENCY 1.6).
    pub type_cost: Vec<(String, f64)>,
    /// Weekly straight-time hours before the overtime multiplier (default 40).
    pub overtime_after_hours: Option<f64>,
}

/// Jain's fairness index: 1.0 when even, 1/n when one person carries everything.
pub fn jain(xs: &[f64]) -> f64 {
    let n = xs.len() as f64;
    let sum: f64 = xs.iter().sum();
    let sq: f64 = xs.iter().map(|x| x * x).sum();
    if xs.len() <= 1 || sum <= 0.0 || sq <= 0.0 {
        1.0
    } else {
        (sum * sum) / (n * sq)
    }
}

/// Linear mapping: 1 at or better than `target`, 0 at or beyond `threshold`.
pub fn sub_score(value: f64, target: f64, threshold: f64, better: Better) -> f64 {
    if (target - threshold).abs() < f64::EPSILON {
        return match better {
            Better::Higher => (value >= target) as u8 as f64,
            Better::Lower => (value <= target) as u8 as f64,
        };
    }
    ((value - threshold) / (target - threshold)).clamp(0.0, 1.0)
}

struct NullSink;
impl Sink for NullSink {
    fn hit(&mut self, _: Hit, _: &dyn Fn() -> String) {}
}

fn type_cost(cfg: &ScoringConfig, t: &str) -> f64 {
    if let Some((_, c)) = cfg.type_cost.iter().find(|(k, _)| k == t) {
        return *c;
    }
    match t {
        "PRN" => 1.15,
        "CONTRACT" => 1.3,
        "AGENCY" => 1.6,
        _ => 1.0,
    }
}

fn stats(xs: &[f64]) -> (f64, f64, f64, f64) {
    if xs.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let sd = (xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
    let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (min, max, mean, sd)
}

/// Compute the scorecard for a schedule.
pub fn score(ctx: &Context, schedule: &Schedule, cfg: &ScoringConfig) -> Scorecard {
    let report = check(ctx, schedule);
    let (slots, fill) = index_schedule(ctx, schedule, &mut NullSink);
    let n_emp = ctx.data.employees.len();
    let ot_after = cfg.overtime_after_hours.unwrap_or(40.0);

    // --- Per-employee stats ------------------------------------------------------------------
    let mut employees = Vec::with_capacity(n_emp);
    let mut partial = 0u32;
    let mut short_rest = 0u32;
    let mut ot_hours = 0.0;
    let mut ot_people = 0u32;
    let mut cost = 0.0;
    let mut straight = 0.0;
    let mut pref_total = 0.0;
    let mut pref_ok = 0.0;
    for (i, e) in ctx.data.employees.iter().enumerate() {
        let ss: &[Slot] = &slots[i];
        let mut distinct: Vec<(u32, u32)> = Vec::new();
        let mut hours = 0.0;
        let mut week_hours: HashMap<i64, f64> = HashMap::new();
        for s in ss {
            let sh = &ctx.shifts[s.shift as usize];
            let h = sh.paid_minutes as f64 * s.effort as f64 / 6000.0;
            hours += h;
            *week_hours.entry(ctx.week_of(sh.date)).or_default() += h;
            match distinct.last_mut() {
                Some((id, eff)) if *id == s.shift => *eff += s.effort as u32,
                _ => distinct.push((s.shift, s.effort as u32)),
            }
        }
        partial += distinct.iter().filter(|(_, eff)| *eff < 100).count() as u32;
        let ot: f64 = week_hours.values().map(|h| (h - ot_after).max(0.0)).sum();
        ot_hours += ot;
        ot_people += (ot > 0.0) as u32;
        let tc = type_cost(cfg, &e.employee_type);
        cost += (hours - ot) * tc + ot * tc * 1.5;
        straight += hours;
        let shifts: Vec<_> = distinct
            .iter()
            .map(|(s, _)| &ctx.shifts[*s as usize])
            .collect();
        let min_rest = shifts
            .windows(2)
            .map(|w| (w[1].start - w[0].end) as f64 / 60.0)
            .filter(|g| *g >= 0.0)
            .fold(None, |m: Option<f64>, g| Some(m.map_or(g, |m| m.min(g))));
        short_rest += shifts
            .windows(2)
            .filter(|w| {
                let g = (w[1].start - w[0].end) as f64 / 60.0;
                (0.0..12.0).contains(&g)
            })
            .count() as u32;
        let mut dates: Vec<NaiveDate> = shifts.iter().map(|s| s.date).collect();
        dates.dedup();
        let mut longest = 0u32;
        let mut run = 0u32;
        let mut prev: Option<NaiveDate> = None;
        for d in &dates {
            run = if prev.is_some_and(|p| p.succ_opt() == Some(*d)) {
                run + 1
            } else {
                1
            };
            longest = longest.max(run);
            prev = Some(*d);
        }
        let mut wk: Vec<i64> = shifts
            .iter()
            .filter(|s| s.weekend)
            .map(|s| ctx.week_of(s.date))
            .collect();
        wk.dedup();
        let (mut requests, mut honored) = (0u32, 0u32);
        for p in &e.preferences {
            match &p.kind {
                PreferenceKind::DayOff { date }
                    if ctx.period.start <= *date && *date <= ctx.period.end =>
                {
                    requests += 1;
                    honored += (!dates.contains(date)) as u32;
                }
                PreferenceKind::AvoidShift { template } => {
                    for s in &shifts {
                        pref_total += p.weight as f64;
                        pref_ok += if &s.template != template {
                            p.weight as f64
                        } else {
                            0.0
                        };
                    }
                }
                PreferenceKind::PreferShift { template } => {
                    for s in &shifts {
                        pref_total += p.weight as f64;
                        pref_ok += if &s.template == template {
                            p.weight as f64
                        } else {
                            0.0
                        };
                    }
                }
                _ => {}
            }
        }
        let leave = ctx
            .period
            .days()
            .filter(|d| e.on_approved_leave(*d))
            .count() as f64;
        employees.push(EmployeeStats {
            employee: e.id,
            hours,
            target_hours: ctx.targets[i].fte_hours * (1.0 - leave / ctx.period.len_days() as f64),
            shifts: distinct.len() as u32,
            weekends: wk.len() as u32,
            nights: shifts.iter().filter(|s| s.has_tag("Night")).count() as u32,
            holidays: shifts.iter().filter(|s| s.holiday).count() as u32,
            min_rest_hours: min_rest,
            longest_run: longest,
            requests,
            requests_honored: honored,
        });
    }
    let active: Vec<usize> = (0..n_emp)
        .filter(|&i| ctx.data.employees[i].active)
        .collect();

    // --- Coverage ------------------------------------------------------------------------------
    let (mut req, mut got, mut tgt, mut unfilled_w, mut req_slots) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (d, f) in ctx.demand.iter().zip(&fill) {
        let eff = d.effort_pct as f64;
        req += d.min_slots as f64 * eff;
        tgt += d.target_slots as f64 * eff;
        got += (*f).min(d.target_slots) as f64 * eff;
        req_slots += d.min_slots as f64;
        let w = match d.priority {
            scheduler_core::Priority::Critical => 3.0,
            scheduler_core::Priority::Standard => 1.0,
            scheduler_core::Priority::Optional => 0.25,
        };
        unfilled_w += d.min_slots.saturating_sub(*f) as f64 * w;
    }
    let got_min: f64 = ctx
        .demand
        .iter()
        .zip(&fill)
        .map(|(d, f)| (*f).min(d.min_slots) as f64 * d.effort_pct as f64)
        .sum();
    let pct = |a: f64, b: f64| if b > 0.0 { 100.0 * a / b } else { 100.0 };

    // --- Workload ------------------------------------------------------------------------------
    let shifts_per_fte: Vec<f64> = active
        .iter()
        .map(|&i| employees[i].shifts as f64 / ctx.data.employees[i].fte.max(0.05) as f64)
        .collect();
    let shift_counts: Vec<f64> = active.iter().map(|&i| employees[i].shifts as f64).collect();
    let (smin, smax, smean, ssd) = stats(&shift_counts);
    let (_, _, fmean, fsd) = stats(&shifts_per_fte);
    let cv = if fmean > 0.0 { fsd / fmean } else { 0.0 };
    let dev: Vec<f64> = active
        .iter()
        .map(|&i| (employees[i].hours - employees[i].target_hours).abs())
        .collect();
    let (_, _, dev_mean, _) = stats(&dev);

    // --- Fairness (Jain per peer group incl. history, headcount-weighted) ----------------------
    let mut groups: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    for &i in &active {
        let e = &ctx.data.employees[i];
        groups
            .entry((e.primary_role.as_str(), e.employee_type.as_str()))
            .or_default()
            .push(i);
    }
    let fairness = |f: &dyn Fn(usize) -> f64| -> f64 {
        let (mut acc, mut n) = (0.0, 0.0);
        for members in groups.values() {
            let xs: Vec<f64> = members
                .iter()
                .map(|&i| f(i) / ctx.data.employees[i].fte.max(0.05) as f64)
                .collect();
            acc += jain(&xs) * xs.len() as f64;
            n += xs.len() as f64;
        }
        if n > 0.0 {
            acc / n
        } else {
            1.0
        }
    };
    let f_wk = fairness(&|i| employees[i].weekends as f64 + ctx.history[i].weekends as f64);
    let f_nt = fairness(&|i| employees[i].nights as f64 + ctx.history[i].nights as f64);
    let f_hol = fairness(&|i| employees[i].holidays as f64 + ctx.history[i].holidays as f64);
    let f_hrs = fairness(&|i| {
        let t = employees[i].target_hours.max(1.0);
        (employees[i].hours + ctx.history[i].hours as f64) / t
            * ctx.data.employees[i].fte.max(0.05) as f64
    });

    // --- Preferences / skills ------------------------------------------------------------------
    let req_total: u32 = employees.iter().map(|s| s.requests).sum();
    let req_ok: u32 = employees.iter().map(|s| s.requests_honored).sum();
    let (mut pref_slots, mut pref_met, mut overq) = (0u32, 0u32, 0.0);
    let overq_gap = ctx.rules.iter().find_map(|r| match r.kind {
        scheduler_rules::RuleKind::AvoidOverqualification { max_level_gap } if r.enabled => {
            Some(max_level_gap)
        }
        _ => None,
    });
    for (i, ss) in slots.iter().enumerate() {
        let e = &ctx.data.employees[i];
        for s in ss {
            let job = &ctx.data.jobs[s.job as usize];
            if !job.skills_preferred.is_empty() {
                pref_slots += 1;
                pref_met += job
                    .skills_preferred
                    .iter()
                    .any(|p| e.skill_level(&p.skill).is_some_and(|l| l >= p.level))
                    as u32;
            }
            if let Some(gap) = overq_gap {
                let g = job
                    .skills_all
                    .iter()
                    .filter_map(|r| e.skill_level(&r.skill).map(|l| l.saturating_sub(r.level)))
                    .max()
                    .unwrap_or(0);
                overq += g.saturating_sub(gap) as f64;
            }
        }
    }

    // --- Stability -----------------------------------------------------------------------------
    let stability = ctx.baseline.as_ref().map(|b| {
        let d = diff(b, schedule);
        let mut people: HashSet<EmployeeId> = HashSet::new();
        for a in d.added.iter().chain(&d.removed) {
            people.insert(a.employee);
        }
        for m in &d.moved {
            people.insert(m.from);
            people.insert(m.to);
        }
        (
            (d.added.len() + d.removed.len() + d.moved.len()) as f64,
            people.len() as f64,
            b.assignments.len() as f64,
        )
    });

    let soft_count = report
        .violations
        .iter()
        .filter(|v| {
            v.severity == Severity::Soft && v.code != "UNFILLED" && v.code != "BELOW_TARGET"
        })
        .count() as f64;
    let n_act = active.len().max(1) as f64;
    let employee_shifts: f64 = employees.iter().map(|s| s.shifts as f64).sum();
    let min_rest_all = employees
        .iter()
        .filter_map(|s| s.min_rest_hours)
        .fold(None, |m: Option<f64>, g| Some(m.map_or(g, |m| m.min(g))));
    let longest = employees.iter().map(|s| s.longest_run).max().unwrap_or(0) as f64;

    use Better::*;
    use MetricCategory as C;
    // (id, category, label, value, unit, better, target, threshold, weight, detail)
    type Row = (
        &'static str,
        C,
        &'static str,
        f64,
        &'static str,
        Better,
        f64,
        f64,
        f64,
        Option<String>,
    );
    let mut rows: Vec<Row> = vec![
        (
            "M-COV-1",
            C::Coverage,
            "Effort coverage",
            pct(got_min, req),
            "%",
            Higher,
            100.0,
            80.0,
            25.0,
            None,
        ),
        (
            "M-COV-2",
            C::Coverage,
            "Unfilled slots (weighted)",
            unfilled_w,
            "slots",
            Lower,
            0.0,
            (0.1 * req_slots).max(1.0),
            20.0,
            None,
        ),
        (
            "M-COV-3",
            C::Coverage,
            "Target attainment",
            pct(got, tgt),
            "%",
            Higher,
            100.0,
            80.0,
            5.0,
            None,
        ),
        (
            "M-COV-4",
            C::Coverage,
            "Partial utilization",
            partial as f64,
            "shifts",
            Lower,
            0.0,
            (0.2 * employee_shifts).max(1.0),
            2.0,
            None,
        ),
        (
            "M-WRK-1",
            C::Workload,
            "Max shifts per person",
            smax,
            "shifts",
            Lower,
            0.0,
            0.0,
            6.0,
            Some(format!(
                "min {smin:.0} · mean {smean:.1} · sd {ssd:.1} · CV per FTE {cv:.2}"
            )),
        ),
        (
            "M-WRK-2",
            C::Workload,
            "Target-hours deviation",
            dev_mean,
            "h",
            Lower,
            4.0,
            24.0,
            6.0,
            None,
        ),
        (
            "M-WRK-3",
            C::Workload,
            "Overtime",
            ot_hours,
            "h",
            Lower,
            0.0,
            2.0 * n_act,
            4.0,
            Some(format!("{ot_people} people with overtime")),
        ),
        (
            "M-RST-1",
            C::Rest,
            "Minimum gap between shifts",
            min_rest_all.unwrap_or(24.0),
            "h",
            Higher,
            12.0,
            8.0,
            4.0,
            None,
        ),
        (
            "M-RST-2",
            C::Rest,
            "Short-rest count (< 12 h)",
            short_rest as f64,
            "gaps",
            Lower,
            0.0,
            (0.1 * n_act).max(1.0),
            4.0,
            None,
        ),
        (
            "M-RST-3",
            C::Rest,
            "Longest consecutive run",
            longest,
            "days",
            Lower,
            3.0,
            7.0,
            4.0,
            None,
        ),
        (
            "M-FAI-1",
            C::Fairness,
            "Weekend fairness",
            f_wk,
            "J",
            Higher,
            0.95,
            0.6,
            5.0,
            None,
        ),
        (
            "M-FAI-2",
            C::Fairness,
            "Night fairness",
            f_nt,
            "J",
            Higher,
            0.95,
            0.6,
            5.0,
            None,
        ),
        (
            "M-FAI-3",
            C::Fairness,
            "Holiday fairness",
            f_hol,
            "J",
            Higher,
            0.95,
            0.6,
            2.0,
            None,
        ),
        (
            "M-FAI-4",
            C::Fairness,
            "Hours fairness",
            f_hrs,
            "J",
            Higher,
            0.95,
            0.6,
            4.0,
            None,
        ),
        (
            "M-PRF-1",
            C::Preferences,
            "Requests honored",
            pct(req_ok as f64, req_total as f64),
            "%",
            Higher,
            100.0,
            50.0,
            4.0,
            Some(format!("{req_ok} of {req_total}")),
        ),
        (
            "M-PRF-2",
            C::Preferences,
            "Preference score",
            pct(pref_ok, pref_total),
            "%",
            Higher,
            100.0,
            50.0,
            2.0,
            None,
        ),
        (
            "M-SKL-1",
            C::Skills,
            "Preferred-skill match",
            pct(pref_met as f64, pref_slots as f64),
            "%",
            Higher,
            100.0,
            50.0,
            2.0,
            None,
        ),
        (
            "M-SKL-2",
            C::Skills,
            "Over-qualification",
            overq,
            "levels",
            Lower,
            0.0,
            (0.1 * employee_shifts).max(1.0),
            1.0,
            None,
        ),
        (
            "M-CST-1",
            C::Cost,
            "Labor cost index",
            if straight > 0.0 { cost / straight } else { 1.0 },
            "×",
            Lower,
            1.0,
            1.3,
            4.0,
            None,
        ),
        (
            "M-VIO-1",
            C::Validity,
            "Hard breaches",
            report.hard_count as f64,
            "",
            Lower,
            0.0,
            1.0,
            0.0,
            None,
        ),
        (
            "M-VIO-2",
            C::Validity,
            "Soft breaches",
            soft_count,
            "",
            Lower,
            0.0,
            n_act,
            2.0,
            Some(format!("penalty {:.0}", report.soft_penalty)),
        ),
    ];
    // Max-shifts sub-score uses spread (CV per FTE), the value shown is the max.
    if let Some((changes, people, base)) = stability {
        rows.push((
            "M-STB-1",
            C::Stability,
            "Changes vs baseline",
            changes,
            "changes",
            Lower,
            0.0,
            (0.2 * base).max(1.0),
            6.0,
            None,
        ));
        rows.push((
            "M-STB-2",
            C::Stability,
            "People affected",
            people,
            "people",
            Lower,
            0.0,
            (0.5 * n_act).max(1.0),
            4.0,
            None,
        ));
    }

    let metrics: Vec<Metric> = rows
        .into_iter()
        .map(
            |(id, category, label, value, unit, better, target, threshold, weight, detail)| {
                let o = cfg.metrics.iter().find(|m| m.id == id);
                let target = o.and_then(|o| o.target).unwrap_or(target);
                let threshold = o.and_then(|o| o.threshold).unwrap_or(threshold);
                let sub = if id == "M-WRK-1"
                    && o.is_none_or(|o| o.target.is_none() && o.threshold.is_none())
                {
                    sub_score(cv, 0.1, 0.5, Lower)
                } else {
                    sub_score(value, target, threshold, better)
                };
                Metric {
                    id: id.into(),
                    category,
                    label: label.into(),
                    value,
                    unit: unit.into(),
                    better,
                    sub,
                    weight: o.and_then(|o| o.weight).unwrap_or(weight),
                    detail,
                }
            },
        )
        .collect();

    let wsum: f64 = metrics.iter().map(|m| m.weight).sum();
    let raw_composite = if wsum > 0.0 {
        100.0 * metrics.iter().map(|m| m.weight * m.sub).sum::<f64>() / wsum
    } else {
        0.0
    };
    let mut categories = Vec::new();
    for c in [
        C::Coverage,
        C::Workload,
        C::Rest,
        C::Fairness,
        C::Preferences,
        C::Skills,
        C::Stability,
        C::Cost,
        C::Validity,
    ] {
        // The Validity category answers "does this break a hard rule?" (M-VIO-1 only). Soft
        // breaches are already scored in their own categories; M-VIO-2 stays in the composite.
        let ms: Vec<&Metric> = metrics
            .iter()
            .filter(|m| m.category == c && (c != C::Validity || m.id == "M-VIO-1"))
            .collect();
        if ms.is_empty() {
            continue;
        }
        let w: f64 = ms.iter().map(|m| m.weight.max(1e-9)).sum();
        categories.push(CategoryScore {
            category: c,
            score: 100.0 * ms.iter().map(|m| m.weight.max(1e-9) * m.sub).sum::<f64>() / w,
        });
    }
    Scorecard {
        composite: report.is_valid().then_some(raw_composite),
        raw_composite,
        metrics,
        categories,
        employees,
        check: report,
    }
}

/// Flags candidates dominated by another (FR-SCO-021): no better on any metric, worse on one.
pub fn dominated(cards: &[Scorecard]) -> Vec<bool> {
    let better = |a: &Metric, b: &Metric| match a.better {
        Better::Higher => a.value > b.value + 1e-9,
        Better::Lower => a.value + 1e-9 < b.value,
    };
    (0..cards.len())
        .map(|i| {
            (0..cards.len()).any(|j| {
                if i == j {
                    return false;
                }
                let (mi, mj) = (&cards[i].metrics, &cards[j].metrics);
                let pairs: Vec<(&Metric, &Metric)> = mi
                    .iter()
                    .filter_map(|a| mj.iter().find(|b| b.id == a.id).map(|b| (a, b)))
                    .collect();
                pairs.iter().all(|(a, b)| !better(a, b)) && pairs.iter().any(|(a, b)| better(b, a))
            })
        })
        .collect()
}

/// Index of the best candidate per metric id (ties → first), for highlighting (FR-SCO-020).
pub fn best_per_metric(cards: &[Scorecard]) -> Vec<(String, usize)> {
    let Some(first) = cards.first() else {
        return Vec::new();
    };
    first
        .metrics
        .iter()
        .map(|m| {
            let mut best = 0;
            for (k, c) in cards.iter().enumerate().skip(1) {
                if let (Some(v), Some(b)) = (
                    c.metrics.iter().find(|x| x.id == m.id),
                    cards[best].metrics.iter().find(|x| x.id == m.id),
                ) {
                    let improves = match m.better {
                        Better::Higher => v.value > b.value + 1e-9,
                        Better::Lower => v.value + 1e-9 < b.value,
                    };
                    if improves {
                        best = k;
                    }
                }
            }
            (m.id.clone(), best)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Moved {
    pub shift: ShiftId,
    pub job: JobId,
    pub from: EmployeeId,
    pub to: EmployeeId,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct ScheduleDiff {
    pub added: Vec<Assignment>,
    pub removed: Vec<Assignment>,
    /// Same (shift, job), different person.
    pub moved: Vec<Moved>,
}

/// Difference from `a` to `b` (FR-SCO-022).
pub fn diff(a: &Schedule, b: &Schedule) -> ScheduleDiff {
    let key = |x: &Assignment| (x.shift, x.job, x.employee);
    let ka: HashSet<_> = a.assignments.iter().map(key).collect();
    let kb: HashSet<_> = b.assignments.iter().map(key).collect();
    let mut removed: Vec<Assignment> = a
        .assignments
        .iter()
        .filter(|x| !kb.contains(&key(x)))
        .cloned()
        .collect();
    let mut added: Vec<Assignment> = b
        .assignments
        .iter()
        .filter(|x| !ka.contains(&key(x)))
        .cloned()
        .collect();
    let mut moved = Vec::new();
    removed.retain(|r| {
        if let Some(pos) = added
            .iter()
            .position(|x| x.shift == r.shift && x.job == r.job)
        {
            let to = added.remove(pos).employee;
            moved.push(Moved {
                shift: r.shift,
                job: r.job,
                from: r.employee,
                to,
            });
            false
        } else {
            true
        }
    });
    ScheduleDiff {
        added,
        removed,
        moved,
    }
}

/// ISO week label helper for UI grouping.
pub fn iso_week(d: NaiveDate) -> u32 {
    d.iso_week().week()
}

#[cfg(test)]
mod tests {
    use super::*;
    use scheduler_core::Source;
    use scheduler_rules::sample::sample_snapshot;

    #[test]
    fn jain_bounds() {
        assert_eq!(jain(&[2.0, 2.0, 2.0]), 1.0);
        assert!((jain(&[4.0, 0.0, 0.0, 0.0]) - 0.25).abs() < 1e-12);
        assert_eq!(jain(&[]), 1.0);
        assert_eq!(jain(&[0.0, 0.0]), 1.0);
    }

    #[test]
    fn sub_score_is_linear_and_clamped() {
        assert_eq!(sub_score(100.0, 100.0, 80.0, Better::Higher), 1.0);
        assert_eq!(sub_score(90.0, 100.0, 80.0, Better::Higher), 0.5);
        assert_eq!(sub_score(70.0, 100.0, 80.0, Better::Higher), 0.0);
        assert_eq!(sub_score(5.0, 0.0, 10.0, Better::Lower), 0.5);
    }

    /// Verifies FR-SCO-001/003: empty schedule scores, low coverage, valid composite.
    #[test]
    fn empty_schedule_scorecard() {
        let ctx = Context::new(sample_snapshot()).unwrap();
        let card = score(&ctx, &Schedule::default(), &ScoringConfig::default());
        let cov = card.metrics.iter().find(|m| m.id == "M-COV-1").unwrap();
        assert_eq!(cov.value, 0.0);
        assert!(card.composite.is_some());
        assert!(card.composite.unwrap() < 70.0);
        assert_eq!(card.employees.len(), ctx.data.employees.len());
        assert!(card.metrics.iter().all(|m| (0.0..=1.0).contains(&m.sub)));
        let validity = |c: &Scorecard| {
            c.categories
                .iter()
                .find(|x| x.category == MetricCategory::Validity)
                .unwrap()
                .score
        };
        assert_eq!(validity(&card), 100.0, "no hard breaches → Validity 100");
    }

    /// Verifies FR-SCO-003: a hard breach makes the composite Invalid.
    #[test]
    fn hard_breach_is_invalid() {
        let ctx = Context::new(sample_snapshot()).unwrap();
        let a = Assignment {
            shift: ShiftId(0),
            job: JobId(0),
            employee: EmployeeId(999_999),
            effort_pct: 100,
            locked: false,
            source: Source::Manual,
        };
        let card = score(
            &ctx,
            &Schedule {
                assignments: vec![a],
            },
            &ScoringConfig::default(),
        );
        assert!(card.composite.is_none());
        let v = card
            .categories
            .iter()
            .find(|x| x.category == MetricCategory::Validity)
            .unwrap();
        assert_eq!(v.score, 0.0);
    }

    /// Verifies FR-SCO-021/022.
    #[test]
    fn dominance_and_diff() {
        let ctx = Context::new(sample_snapshot()).unwrap();
        let d = &ctx.demand[0];
        let emp = ctx.eligible[0][0];
        let one = Schedule {
            assignments: vec![Assignment {
                shift: d.shift,
                job: d.job,
                employee: ctx.data.employees[emp as usize].id,
                effort_pct: d.effort_pct,
                locked: false,
                source: Source::Solver,
            }],
        };
        let empty = Schedule::default();
        let cards = vec![
            score(&ctx, &one, &ScoringConfig::default()),
            score(&ctx, &one, &ScoringConfig::default()),
        ];
        assert_eq!(
            dominated(&cards),
            vec![false, false],
            "identical cards don't dominate each other"
        );
        let df = diff(&empty, &one);
        assert_eq!(
            (df.added.len(), df.removed.len(), df.moved.len()),
            (1, 0, 0)
        );
        let other = ctx.eligible[0][1];
        let mut two = one.clone();
        two.assignments[0].employee = ctx.data.employees[other as usize].id;
        let df = diff(&one, &two);
        assert_eq!(
            (df.added.len(), df.removed.len(), df.moved.len()),
            (0, 0, 1)
        );
    }
}
