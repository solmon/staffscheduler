use super::*;
use scheduler_rules::sample::sample_snapshot;
use scheduler_rules::{check, Context};

fn quick() -> RunOptions {
    RunOptions {
        max_iterations: 8_000,
        ..RunOptions::default()
    }
}

fn solve_with(id: &str, iters: u64) -> (Context, SolveOutput) {
    let ctx = Context::new(sample_snapshot()).unwrap();
    let reg = Registry::default();
    let p = Profile::by_id("balanced").unwrap();
    let req = SolveRequest {
        profile: &p,
        seed: 7,
        max_iterations: iters,
        time_limit_ms: None,
        avoid: vec![],
        diversity_weight: 0.0,
        start: None,
        keep: None,
        open: None,
        source: Source::Solver,
    };
    let out = reg
        .get(id)
        .unwrap()
        .solve(&ctx, &req, &mut SolveEnv::quiet())
        .unwrap();
    (ctx, out)
}

/// Verifies FR-GEN-075: every compiled backend's output passes the independent checker.
#[test]
fn every_backend_passes_checker_on_demo() {
    let reg = Registry::default();
    for caps in reg.list() {
        let (ctx, out) = solve_with(&caps.id, 5_000);
        let r = check(&ctx, &out.schedule);
        assert_eq!(
            r.hard_count,
            0,
            "backend {}: {:?}",
            caps.id,
            r.violations
                .iter()
                .filter(|v| v.severity == scheduler_rules::Severity::Hard)
                .take(5)
                .collect::<Vec<_>>()
        );
        let need: u32 = ctx.demand.iter().map(|d| d.min_slots).sum();
        let missing: u32 = r.unfilled.iter().map(|u| u.missing).sum();
        assert!(
            missing * 4 < need,
            "backend {} leaves too much unfilled: {missing}/{need}",
            caps.id
        );
    }
}

/// The improvement phase never makes the greedy start worse.
#[test]
fn heuristic_improves_on_greedy() {
    let (_, g) = solve_with("greedy", 0);
    let (_, h) = solve_with("heuristic", 10_000);
    assert!(
        h.objective <= g.objective + 1e-6,
        "heuristic {} vs greedy {}",
        h.objective,
        g.objective
    );
    assert!(h.iterations > 0);
}

#[test]
fn deterministic_per_seed() {
    let (_, a) = solve_with("heuristic", 3_000);
    let (_, b) = solve_with("heuristic", 3_000);
    assert_eq!(a.schedule, b.schedule);
}

#[test]
fn auto_resolves_and_unknown_errors() {
    let registry = Registry::default();
    assert!(registry.get("auto").is_ok());
    assert!(matches!(
        registry.get("nope"),
        Err(SolveError::UnknownBackend(_))
    ));
}

/// Verifies FR-GEN-010/021/022: N valid, scored, diverse candidates with dominance flags.
#[test]
fn generate_produces_diverse_valid_candidates() {
    let res = generate(
        sample_snapshot(),
        &Registry::default(),
        &quick(),
        &mut SolveEnv::quiet(),
    )
    .unwrap();
    assert_eq!(res.candidates.len(), 4);
    for c in &res.candidates {
        assert!(c.scorecard.composite.is_some(), "{} invalid", c.profile);
        assert!(c.scorecard.check.is_valid());
    }
    for c in &res.candidates[1..] {
        assert!(
            c.overlap < 0.999,
            "{} identical to an earlier candidate",
            c.profile
        );
    }
    assert!(res.candidates.iter().any(|c| !c.dominated));
}

/// Verifies FR-GEN-050: unfilled slots carry reason codes.
#[test]
fn unfilled_slots_have_reasons() {
    let mut snap = sample_snapshot();
    snap.data.employees.retain(|e| e.primary_role != "AIDE");
    let res = generate(
        snap,
        &Registry::default(),
        &RunOptions {
            profiles: vec![Profile::by_id("balanced").unwrap()],
            max_iterations: 2_000,
            ..RunOptions::default()
        },
        &mut SolveEnv::quiet(),
    )
    .unwrap();
    let aide = res.candidates[0].schedule.assignments.len();
    assert!(aide > 0);
    let r = res
        .unfilled
        .iter()
        .find(|u| !u.reasons.is_empty())
        .expect("some unfilled slot with reasons");
    assert!(
        r.reasons.iter().any(|x| x.code == "ROLE_NOT_ALLOWED"),
        "{:?}",
        r.reasons
    );
}

/// Verifies FR-REP-001/002: call-out removes the person and radius 1 changes only vacated slots.
#[test]
fn callout_repair() {
    let snap = sample_snapshot();
    let res = generate(
        snap.clone(),
        &Registry::default(),
        &RunOptions {
            profiles: vec![Profile::by_id("balanced").unwrap()],
            max_iterations: 4_000,
            ..RunOptions::default()
        },
        &mut SolveEnv::quiet(),
    )
    .unwrap();
    let published = res.candidates[0].schedule.clone();
    let ctx = Context::new(snap.clone()).unwrap();
    let who = published.assignments[0].employee;
    let day = ctx.shifts[published.assignments[0].shift.0 as usize].date;
    let callout = Callout {
        employee: who,
        start: day,
        end: day + chrono::Duration::days(2),
        category: "Sick".into(),
    };
    let rep = repair(
        snap,
        &published,
        &callout,
        &Registry::default(),
        &RepairOptions {
            max_iterations: 3_000,
            ..RepairOptions::default()
        },
        &mut SolveEnv::quiet(),
    )
    .unwrap();
    assert_eq!(rep.candidates.len(), 3);
    for c in &rep.candidates {
        assert!(c.scorecard.check.is_valid(), "{}", c.profile);
        assert!(
            !c.schedule.assignments.iter().any(|a| a.employee == who && {
                let d = ctx.shifts[a.shift.0 as usize].date;
                d >= callout.start && d <= callout.end
            })
        );
        assert!(c.scorecard.metrics.iter().any(|m| m.id == "M-STB-1"));
    }
    let r1 = &rep.candidates[0].schedule;
    let kept: Vec<_> = published
        .assignments
        .iter()
        .filter(|a| {
            a.employee != who || {
                let d = ctx.shifts[a.shift.0 as usize].date;
                d < callout.start || d > callout.end
            }
        })
        .collect();
    for a in kept {
        assert!(
            r1.assignments
                .iter()
                .any(|b| b.shift == a.shift && b.job == a.job && b.employee == a.employee),
            "radius 1 must not move unaffected assignments"
        );
    }
}

#[test]
fn why_not_explains() {
    let (ctx, out) = solve_with("greedy", 0);
    let a = &out.schedule.assignments[0];
    let ex = why_not(&ctx, &out.schedule, a.shift, a.job, a.employee).unwrap();
    assert!(ex.reasons[0].contains("Already"));
    let d = ctx.demand_index[&(a.shift, a.job)];
    if let Some(e) = (0..ctx.data.employees.len()).find(|&e| ctx.ineligibility(d, e).is_err()) {
        let ex = why_not(
            &ctx,
            &out.schedule,
            a.shift,
            a.job,
            ctx.data.employees[e].id,
        )
        .unwrap();
        assert!(!ex.eligible && ex.hard);
    }
}

/// `cargo test -p scheduler-engine --release -- --ignored --nocapture scale_timing`
#[test]
#[ignore]
fn scale_timing() {
    use scheduler_rules::sample::sample_rules;
    for scale in [1u32, 5, 12] {
        let data = scheduler_core::sample::generate(scale);
        let rules = sample_rules(&data.department.code);
        let snap = scheduler_rules::Snapshot {
            data,
            period: scheduler_core::sample::sample_period(),
            rules,
            history: vec![],
            locked: vec![],
            baseline: None,
        };
        let clock = StdClock::default();
        let mut env = SolveEnv {
            clock: &clock,
            progress: None,
        };
        let t0 = clock.now_ms();
        let res = generate(
            snap,
            &Registry::default(),
            &RunOptions {
                profiles: vec![Profile::by_id("balanced").unwrap()],
                max_iterations: 50_000,
                ..RunOptions::default()
            },
            &mut env,
        )
        .unwrap();
        let c = &res.candidates[0];
        println!(
            "scale {scale}: {} employees, {:.0} ms, composite {:?}, unfilled {}",
            scale * 40,
            clock.now_ms() - t0,
            c.scorecard.composite.map(|x| x.round()),
            c.scorecard.check.unfilled.len()
        );
    }
}
