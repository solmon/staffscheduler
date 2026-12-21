//! Late-acceptance hill climbing (LAHC) over assign / unassign / reassign / swap moves, started
//! from the greedy construction (ADR-0011 default web backend). Deterministic per seed.

use crate::greedy::construct;
use crate::rng::Rng;
use crate::state::State;
use crate::{
    Capabilities, Platform, Progress, SolveEnv, SolveError, SolveOutput, SolveRequest, Solver,
};
use scheduler_rules::Context;

#[derive(Debug, Clone)]
pub struct HeuristicSolver {
    /// Late-acceptance history length.
    pub history: usize,
}

impl Default for HeuristicSolver {
    fn default() -> Self {
        Self { history: 400 }
    }
}

enum Move {
    Add(usize, u32),
    Remove(usize, u32),
    Replace(usize, u32, u32),
    Swap(usize, u32, usize, u32),
}

fn eligible(ctx: &Context, d: usize, e: u32) -> bool {
    ctx.eligible[d].binary_search(&e).is_ok()
}

fn pick_assigned(st: &State, rng: &mut Rng, open: &[usize]) -> Option<(usize, u32)> {
    for _ in 0..16 {
        let d = open[rng.below(open.len())];
        let a = &st.assignees[d];
        if a.is_empty() {
            continue;
        }
        let e = a[rng.below(a.len())];
        if !st.locked.contains(&(d as u32, e)) {
            return Some((d, e));
        }
    }
    None
}

fn propose(st: &State, rng: &mut Rng, open: &[usize]) -> Option<Move> {
    let ctx = st.ctx;
    let r = rng.below(100);
    if r < 35 {
        for _ in 0..16 {
            let d = open[rng.below(open.len())];
            if st.filled(d) >= ctx.demand[d].target_slots || ctx.eligible[d].is_empty() {
                continue;
            }
            let e = ctx.eligible[d][rng.below(ctx.eligible[d].len())];
            if !st.has(d, e) {
                return Some(Move::Add(d, e));
            }
        }
        None
    } else if r < 50 {
        pick_assigned(st, rng, open).map(|(d, e)| Move::Remove(d, e))
    } else if r < 80 {
        let (d, a) = pick_assigned(st, rng, open)?;
        let el = &ctx.eligible[d];
        let b = el[rng.below(el.len())];
        (b != a && !st.has(d, b)).then_some(Move::Replace(d, a, b))
    } else {
        let (d1, a) = pick_assigned(st, rng, open)?;
        let (d2, b) = pick_assigned(st, rng, open)?;
        (d1 != d2
            && a != b
            && eligible(ctx, d2, a)
            && eligible(ctx, d1, b)
            && !st.has(d1, b)
            && !st.has(d2, a))
        .then_some(Move::Swap(d1, a, d2, b))
    }
}

fn apply(st: &mut State, m: &Move) {
    match *m {
        Move::Add(d, e) => st.add(d, e),
        Move::Remove(d, e) => st.remove(d, e),
        Move::Replace(d, a, b) => {
            st.remove(d, a);
            st.add(d, b);
        }
        Move::Swap(d1, a, d2, b) => {
            st.remove(d1, a);
            st.remove(d2, b);
            st.add(d1, b);
            st.add(d2, a);
        }
    }
}

fn undo(st: &mut State, m: &Move) {
    match *m {
        Move::Add(d, e) => st.remove(d, e),
        Move::Remove(d, e) => st.add(d, e),
        Move::Replace(d, a, b) => {
            st.remove(d, b);
            st.add(d, a);
        }
        Move::Swap(d1, a, d2, b) => {
            st.remove(d1, b);
            st.remove(d2, a);
            st.add(d1, a);
            st.add(d2, b);
        }
    }
}

/// Move the state to a saved assignment snapshot (diff-based).
fn restore(st: &mut State, snap: &[Vec<u32>]) {
    for (d, want) in snap.iter().enumerate() {
        let have = st.assignees[d].clone();
        for e in have.iter().filter(|e| !want.contains(e)) {
            st.remove(d, *e);
        }
        for e in want.iter().filter(|e| !have.contains(e)) {
            st.add(d, *e);
        }
    }
}

impl Solver for HeuristicSolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            id: "heuristic".into(),
            name: "Local search (LAHC)".into(),
            description: "Greedy start, then late-acceptance hill climbing over swaps and reassignments. Good quality in seconds; runs in the browser.".into(),
            platforms: vec![Platform::Web, Platform::Desktop],
            proves_optimality: false,
            supports_repair: true,
            license: "MIT".into(),
        }
    }

    fn solve(
        &self,
        ctx: &Context,
        req: &SolveRequest,
        env: &mut SolveEnv,
    ) -> Result<SolveOutput, SolveError> {
        let mut st = req.state(ctx);
        construct(&mut st);
        let open: Vec<usize> = (0..ctx.demand.len()).filter(|&d| st.is_open(d)).collect();
        let mut iterations = 0u64;
        if !open.is_empty() {
            let mut rng = Rng::new(req.seed);
            let mut cur = st.objective();
            let mut hist = vec![cur; self.history.max(1)];
            let mut best = cur;
            let mut best_snap = st.assignees.clone();
            let mut last_copy = 0u64;
            let started = env.clock.now_ms();
            while iterations < req.max_iterations {
                if iterations.is_multiple_of(512) {
                    if req
                        .time_limit_ms
                        .is_some_and(|t| env.clock.now_ms() - started >= t)
                    {
                        break;
                    }
                    if let Some(p) = env.progress.as_mut() {
                        if !p(&Progress {
                            iteration: iterations,
                            max_iterations: req.max_iterations,
                            best_objective: best,
                            hard: st.total.hard,
                        }) {
                            break;
                        }
                    }
                }
                iterations += 1;
                let Some(m) = propose(&st, &mut rng, &open) else {
                    continue;
                };
                apply(&mut st, &m);
                let new = st.objective();
                let v = (iterations as usize) % hist.len();
                if new <= cur || new <= hist[v] {
                    cur = new;
                    if cur < best - 1e-9 {
                        best = cur;
                        if iterations - last_copy >= 64 {
                            best_snap = st.assignees.clone();
                            last_copy = iterations;
                        }
                    }
                } else {
                    undo(&mut st, &m);
                }
                if cur < hist[v] {
                    hist[v] = cur;
                }
            }
            // Late acceptance may drift; keep whichever of current / best snapshot is better.
            let current = st.assignees.clone();
            restore(&mut st, &best_snap);
            if st.objective() > cur {
                restore(&mut st, &current);
            }
        }
        st.strip_hard();
        Ok(SolveOutput {
            objective: st.objective(),
            schedule: st.to_schedule(req.source),
            iterations,
        })
    }
}
