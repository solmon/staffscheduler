//! Greedy constructor (spec 03 § Solver backends): fills the hardest slots first with the
//! cheapest eligible person. Starting point for the heuristic, *Quick draft*, and a test oracle.

use crate::state::State;
use crate::{Capabilities, Platform, SolveEnv, SolveError, SolveOutput, SolveRequest, Solver};
use scheduler_rules::Context;

/// Candidates evaluated per slot (the least-loaded eligible people), to bound cost on big units.
const SAMPLE: usize = 48;

#[derive(Debug, Default, Clone)]
pub struct GreedySolver;

/// Fill open demands in place: first to `min_slots`, then towards `target_slots` while it pays off.
pub(crate) fn construct(st: &mut State) {
    let ctx = st.ctx;
    let mut order: Vec<usize> = (0..ctx.demand.len()).filter(|&d| st.is_open(d)).collect();
    order.sort_by_key(|&d| (ctx.demand[d].priority, ctx.eligible[d].len(), d));
    for to_target in [false, true] {
        for &d in &order {
            let want = if to_target {
                ctx.demand[d].target_slots
            } else {
                ctx.demand[d].min_slots
            };
            while st.filled(d) < want {
                let mut cands: Vec<u32> = ctx.eligible[d]
                    .iter()
                    .copied()
                    .filter(|&e| !st.has(d, e))
                    .collect();
                if cands.is_empty() {
                    break;
                }
                if cands.len() > SAMPLE {
                    cands.sort_by_key(|&e| (st.slots[e as usize].len(), e));
                    cands.truncate(SAMPLE);
                }
                let (base, base_hard) = (st.objective(), st.total.hard);
                let mut best: Option<(u32, f64)> = None;
                for e in cands {
                    st.add(d, e);
                    let (obj, hard) = (st.objective(), st.total.hard);
                    st.remove(d, e);
                    if hard <= base_hard && obj < base && best.is_none_or(|(_, b)| obj < b) {
                        best = Some((e, obj));
                    }
                }
                match best {
                    Some((e, _)) => st.add(d, e),
                    None => break,
                }
            }
        }
    }
}

impl Solver for GreedySolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            id: "greedy".into(),
            name: "Greedy (quick draft)".into(),
            description: "Fills the hardest slots first with the cheapest eligible person. Fast, no improvement phase.".into(),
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
        _env: &mut SolveEnv,
    ) -> Result<SolveOutput, SolveError> {
        let mut st = req.state(ctx);
        construct(&mut st);
        st.strip_hard();
        Ok(SolveOutput {
            objective: st.objective(),
            schedule: st.to_schedule(req.source),
            iterations: 0,
        })
    }
}
