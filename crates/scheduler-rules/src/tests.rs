use crate::sample::{sample_rules, sample_snapshot};
use crate::*;
use scheduler_core::{Assignment, EmployeeId, JobId, Schedule, ShiftId, Source};

fn ctx() -> Context {
    Context::new(sample_snapshot()).expect("sample rules are valid")
}

fn shift(ctx: &Context, template: &str, day: i64) -> ShiftId {
    let date = ctx.period.start + chrono::Duration::days(day);
    ctx.shifts
        .iter()
        .find(|s| s.template == template && s.date == date)
        .expect("shift exists")
        .id
}

fn job(ctx: &Context, code: &str) -> JobId {
    JobId(
        ctx.data
            .jobs
            .iter()
            .position(|j| j.code == code)
            .expect("job exists") as u32,
    )
}

fn assign(ctx: &Context, s: ShiftId, j: JobId, emp: u32) -> Assignment {
    Assignment {
        shift: s,
        job: j,
        employee: ctx.data.employees[emp as usize].id,
        effort_pct: ctx.data.jobs[j.0 as usize].effort_pct,
        locked: false,
        source: Source::Manual,
    }
}

fn eligible(ctx: &Context, s: ShiftId, j: JobId) -> Vec<u32> {
    ctx.eligible[ctx.demand_index[&(s, j)]].clone()
}

fn codes(r: &CheckReport) -> Vec<&str> {
    r.violations.iter().map(|v| v.code.as_str()).collect()
}

/// Verifies FR-RUL-001: the most specific scope wins per override key.
#[test]
fn department_overrides_organization() {
    let c = ctx();
    let rest: Vec<&Rule> = c.emp_rules[0]
        .iter()
        .map(|&i| &c.rules[i])
        .filter(|r| matches!(r.kind, RuleKind::MinRest { .. }))
        .collect();
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].id, "DEPT-REST-11H");
    assert!(c.emp_rules[0]
        .iter()
        .all(|&i| !c.rules[i].kind.is_shift_level()));
    assert_eq!(c.shift_rules.len(), 1);
}

/// Verifies FR-RUL-002: overrides may tighten but never loosen a mandatory rule.
#[test]
fn loosening_a_mandatory_rule_blocks() {
    let mut snap = sample_snapshot();
    let dept = snap.data.department.code.clone();
    snap.rules.retain(|r| r.id != "DEPT-REST-11H");
    snap.rules.push(Rule::department(
        "DEPT-REST-8H",
        &dept,
        RuleKind::MinRest { hours: 8.0 },
        Severity::Hard,
        100,
    ));
    match Context::new(snap) {
        Err(ContextError::Rules(issues)) => assert!(issues
            .iter()
            .any(|i| i.rule_ids.contains(&"DEPT-REST-8H".to_string()) && i.blocking)),
        _ => panic!("expected blocking rule issue"),
    }
}

/// Verifies FR-RUL-004: hard Min > Max in the same window is a contradiction.
#[test]
fn contradictions_and_bad_params_are_reported() {
    let snap = sample_snapshot();
    let dept = snap.data.department.code.clone();
    let mut rules = sample_rules(&dept);
    rules.push(Rule::department(
        "MIN-70",
        &dept,
        RuleKind::MinHours {
            hours: 70.0,
            window: Window::Week,
        },
        Severity::Hard,
        100,
    ));
    rules.push(Rule::department(
        "BAD",
        &dept,
        RuleKind::HoursBalance,
        Severity::Hard,
        100,
    ));
    rules.push(Rule::department(
        "BAD",
        &dept,
        RuleKind::MinRest { hours: 99.0 },
        Severity::Hard,
        100,
    ));
    let issues = validate_rules(&rules, &snap.data, snap.period.start);
    assert!(issues
        .iter()
        .any(|i| i.rule_ids == ["MIN-70", "DEPT-MAX-60H-WK"]));
    assert!(issues.iter().any(|i| i.message.contains("Duplicate")));
    assert!(issues.iter().any(|i| i.message.contains("R-FAIR-05")));
    assert!(issues.iter().any(|i| i.message.contains("0–72")));
}

/// Verifies FR-RUN-010: an empty schedule has no hard breaches and every minimum is unfilled.
#[test]
fn empty_schedule_is_valid_but_unfilled() {
    let c = ctx();
    let r = check(&c, &Schedule::default());
    assert_eq!(
        r.hard_count,
        0,
        "{:?}",
        r.violations
            .iter()
            .filter(|v| v.severity == Severity::Hard)
            .collect::<Vec<_>>()
    );
    let need: u32 = c.demand.iter().map(|d| d.min_slots).sum();
    assert_eq!(r.unfilled.iter().map(|u| u.missing).sum::<u32>(), need);
    assert!(codes(&r).contains(&"UNFILLED"));
    assert_eq!(
        totals(&c, &Schedule::default()).soft_total(),
        r.soft_penalty
    );
}

/// Verifies R-SEQ-01 and R-SEQ-04: night followed by a day shift with no rest.
#[test]
fn night_then_day_breaks_rest_and_sequence() {
    let c = ctx();
    let (n0, d1) = (shift(&c, "N12", 0), shift(&c, "D12", 1));
    let (jn, jd) = (job(&c, "RN-NIGHT"), job(&c, "RN-DAY"));
    let emp = *eligible(&c, n0, jn)
        .iter()
        .find(|e| eligible(&c, d1, jd).contains(e))
        .expect("someone eligible for both");
    let r = check(
        &c,
        &Schedule {
            assignments: vec![assign(&c, n0, jn, emp), assign(&c, d1, jd, emp)],
        },
    );
    let cs = codes(&r);
    assert!(cs.contains(&"R-SEQ-01"), "{cs:?}");
    assert!(cs.contains(&"R-SEQ-04"), "{cs:?}");
    assert!(r.hard_count >= 2);
    let v = r.violations.iter().find(|v| v.code == "R-SEQ-01").unwrap();
    assert_eq!(v.rule_id.as_deref(), Some("DEPT-REST-11H"));
    assert_eq!(v.employee, Some(c.data.employees[emp as usize].id));
}

/// Verifies R-SEQ-03: more than four consecutive days.
#[test]
fn consecutive_days_cap() {
    let c = ctx();
    let jd = job(&c, "RN-DAY");
    let emp = (0..5)
        .map(|d| eligible(&c, shift(&c, "D12", d), jd))
        .reduce(|a, b| a.into_iter().filter(|e| b.contains(e)).collect())
        .unwrap()[0];
    let a: Vec<_> = (0..5)
        .map(|d| assign(&c, shift(&c, "D12", d), jd, emp))
        .collect();
    let r = check(&c, &Schedule { assignments: a });
    assert!(codes(&r).contains(&"R-SEQ-03"));
}

/// Verifies built-ins: ineligible person, non-combinable double booking, bad refs, overstaffing.
#[test]
fn builtins_are_enforced() {
    let c = ctx();
    let d0 = shift(&c, "D12", 0);
    let (charge, rn, aide) = (job(&c, "CHARGE"), job(&c, "RN-DAY"), job(&c, "AIDE"));
    let not_charge = (0..c.data.employees.len() as u32)
        .find(|e| !eligible(&c, d0, charge).contains(e))
        .unwrap();
    let nurse = eligible(&c, d0, rn)[0];
    let mut a = vec![
        assign(&c, d0, charge, not_charge),
        assign(&c, d0, rn, nurse),
        assign(&c, d0, aide, nurse),
    ];
    a.push(Assignment {
        employee: EmployeeId(99_999),
        ..a[1].clone()
    });
    let aides = eligible(&c, d0, aide);
    let target = c.demand[c.demand_index[&(d0, aide)]].target_slots as usize;
    a.extend(
        aides
            .iter()
            .take(target + 1)
            .map(|&e| assign(&c, d0, aide, e)),
    );
    let r = check(&c, &Schedule { assignments: a });
    let cs = codes(&r);
    for code in ["INELIGIBLE", "NOT_COMBINABLE", "INVALID_REF", "OVERSTAFFED"] {
        assert!(cs.contains(&code), "missing {code} in {cs:?}");
    }
    let inel = r
        .violations
        .iter()
        .find(|v| v.code == "INELIGIBLE")
        .unwrap();
    assert!(
        inel.message.contains("("),
        "reason code included: {}",
        inel.message
    );
}

/// Fractional jobs can share one shift up to 100% effort.
#[test]
fn fractional_jobs_share_a_shift() {
    let c = ctx();
    let d0 = shift(&c, "D12", 0);
    let (sit, tr) = (job(&c, "SITTER"), job(&c, "TRANSPORT"));
    let emp = *eligible(&c, d0, sit)
        .iter()
        .find(|e| eligible(&c, d0, tr).contains(e))
        .expect("someone eligible for both halves");
    let r = check(
        &c,
        &Schedule {
            assignments: vec![assign(&c, d0, sit, emp), assign(&c, d0, tr, emp)],
        },
    );
    assert_eq!(
        r.hard_count,
        0,
        "{:?}",
        r.violations
            .iter()
            .filter(|v| v.severity == Severity::Hard)
            .collect::<Vec<_>>()
    );
}

#[test]
fn context_targets_scale_with_fte() {
    let c = ctx();
    for (i, e) in c.data.employees.iter().enumerate() {
        assert!((c.targets[i].fte_hours - e.fte.max(0.05) as f64 * 160.0).abs() < 1e-3);
    }
    let total_nights: f64 = c.targets.iter().map(|t| t.nights).sum();
    assert!(total_nights > 0.0);
}
