//! Incremental search state shared by the pure-Rust backends. Every change re-evaluates only the
//! affected employee, shift and demand through the shared rule evaluator, so solver scores and
//! checker results can never disagree.

use scheduler_core::{Assignment, Schedule, Source};
use scheduler_rules::{eval_demand, eval_employee, eval_shift, Context, Slot, Totals, TotalsSink};
use std::collections::{HashMap, HashSet};

pub struct State<'a> {
    pub ctx: &'a Context,
    pub mult: [f64; 7],
    pub slots: Vec<Vec<Slot>>,
    /// Employee indices per demand.
    pub assignees: Vec<Vec<u32>>,
    /// (employee, job) per shift.
    staff: Vec<Vec<(u32, u32)>>,
    emp_t: Vec<Totals>,
    shift_t: Vec<Totals>,
    dem_t: Vec<Totals>,
    pub total: Totals,
    /// Diversity/stability penalties not modelled as rules.
    extra: f64,
    /// Penalty while (demand, employee) is present (diversity against earlier candidates).
    avoid: HashMap<(u32, u32), f64>,
    /// Penalty while (demand, employee) is absent (stability against a baseline).
    keep: HashMap<(u32, u32), f64>,
    pub locked: HashSet<(u32, u32)>,
    /// Demands the search may change (`None` = all).
    pub open: Option<Vec<bool>>,
    has_shift_rules: bool,
}

impl<'a> State<'a> {
    pub fn new(ctx: &'a Context, mult: [f64; 7]) -> Self {
        let n_emp = ctx.data.employees.len();
        let mut s = State {
            ctx,
            mult,
            slots: vec![Vec::new(); n_emp],
            assignees: vec![Vec::new(); ctx.demand.len()],
            staff: vec![Vec::new(); ctx.shifts.len()],
            emp_t: vec![Totals::default(); n_emp],
            shift_t: vec![Totals::default(); ctx.shifts.len()],
            dem_t: vec![Totals::default(); ctx.demand.len()],
            total: Totals::default(),
            extra: 0.0,
            avoid: HashMap::new(),
            keep: HashMap::new(),
            locked: HashSet::new(),
            open: None,
            has_shift_rules: !ctx.shift_rules.is_empty(),
        };
        for e in 0..n_emp {
            s.emp_t[e] = s.eval_emp(e);
        }
        for sh in 0..ctx.shifts.len() {
            s.shift_t[sh] = s.eval_sh(sh);
        }
        for d in 0..ctx.demand.len() {
            s.dem_t[d] = s.eval_dem(d);
        }
        s.recompute_total();
        let idx = ctx.employee_index();
        for l in &ctx.locked {
            if let (Some(&d), Some(&e)) = (
                ctx.demand_index.get(&(l.shift, l.job)),
                idx.get(&l.employee),
            ) {
                if !s.has(d, e as u32) {
                    s.add(d, e as u32);
                }
                s.locked.insert((d as u32, e as u32));
            }
        }
        s
    }

    fn recompute_total(&mut self) {
        let mut t = Totals::default();
        for x in self.emp_t.iter().chain(&self.shift_t).chain(&self.dem_t) {
            t.add(x);
        }
        self.total = t;
    }

    fn eval_emp(&self, e: usize) -> Totals {
        let mut sink = TotalsSink::default();
        eval_employee(self.ctx, e, &self.slots[e], &mut sink);
        sink.totals
    }

    fn eval_sh(&self, sh: usize) -> Totals {
        if !self.has_shift_rules {
            return Totals::default();
        }
        let mut sink = TotalsSink::default();
        eval_shift(self.ctx, sh as u32, &self.staff[sh], &mut sink);
        sink.totals
    }

    fn eval_dem(&self, d: usize) -> Totals {
        let mut sink = TotalsSink::default();
        eval_demand(self.ctx, d, self.assignees[d].len() as u32, &mut sink);
        sink.totals
    }

    pub fn objective(&self) -> f64 {
        self.total.objective(&self.mult) + self.extra
    }

    pub fn is_open(&self, d: usize) -> bool {
        self.open.as_ref().is_none_or(|o| o[d])
    }

    pub fn has(&self, d: usize, e: u32) -> bool {
        self.assignees[d].contains(&e)
    }

    pub fn filled(&self, d: usize) -> u32 {
        self.assignees[d].len() as u32
    }

    /// Diversity: penalize re-using assignments of earlier candidates.
    pub fn set_avoid(&mut self, earlier: &[&Schedule], weight: f64) {
        let idx = self.ctx.employee_index();
        for sch in earlier {
            for a in &sch.assignments {
                if let (Some(&d), Some(&e)) = (
                    self.ctx.demand_index.get(&(a.shift, a.job)),
                    idx.get(&a.employee),
                ) {
                    *self.avoid.entry((d as u32, e as u32)).or_default() += weight;
                    if self.has(d, e as u32) {
                        self.extra += weight;
                    }
                }
            }
        }
    }

    /// Stability: penalize dropping assignments of a baseline.
    pub fn set_keep(&mut self, baseline: &Schedule, weight: f64) {
        let idx = self.ctx.employee_index();
        for a in &baseline.assignments {
            if let (Some(&d), Some(&e)) = (
                self.ctx.demand_index.get(&(a.shift, a.job)),
                idx.get(&a.employee),
            ) {
                self.keep.insert((d as u32, e as u32), weight);
                if !self.has(d, e as u32) {
                    self.extra += weight;
                }
            }
        }
    }

    fn touch(&mut self, d: usize, e: usize) {
        let sh = self.ctx.demand[d].shift.0 as usize;
        let (oe, os, od) = (self.emp_t[e], self.shift_t[sh], self.dem_t[d]);
        self.emp_t[e] = self.eval_emp(e);
        self.shift_t[sh] = self.eval_sh(sh);
        self.dem_t[d] = self.eval_dem(d);
        self.total.sub(&oe);
        self.total.sub(&os);
        self.total.sub(&od);
        self.total.add(&self.emp_t[e]);
        self.total.add(&self.shift_t[sh]);
        self.total.add(&self.dem_t[d]);
    }

    pub fn add(&mut self, d: usize, e: u32) {
        let dm = &self.ctx.demand[d];
        let slot = Slot {
            shift: dm.shift.0,
            job: dm.job.0,
            effort: dm.effort_pct,
        };
        let v = &mut self.slots[e as usize];
        let pos = v.binary_search(&slot).unwrap_or_else(|p| p);
        v.insert(pos, slot);
        self.assignees[d].push(e);
        self.staff[dm.shift.0 as usize].push((e, dm.job.0));
        self.extra += self.avoid.get(&(d as u32, e)).copied().unwrap_or(0.0);
        self.extra -= self.keep.get(&(d as u32, e)).copied().unwrap_or(0.0);
        self.touch(d, e as usize);
    }

    pub fn remove(&mut self, d: usize, e: u32) {
        let dm = &self.ctx.demand[d];
        let slot = Slot {
            shift: dm.shift.0,
            job: dm.job.0,
            effort: dm.effort_pct,
        };
        let v = &mut self.slots[e as usize];
        if let Ok(pos) = v.binary_search(&slot) {
            v.remove(pos);
        }
        self.assignees[d].retain(|x| *x != e);
        let st = &mut self.staff[dm.shift.0 as usize];
        if let Some(p) = st.iter().position(|x| *x == (e, dm.job.0)) {
            st.swap_remove(p);
        }
        self.extra -= self.avoid.get(&(d as u32, e)).copied().unwrap_or(0.0);
        self.extra += self.keep.get(&(d as u32, e)).copied().unwrap_or(0.0);
        self.touch(d, e as usize);
    }

    /// Remove non-locked assignments until no employee-level hard breach remains (safety net so
    /// solver output passes the checker).
    pub fn strip_hard(&mut self) {
        for e in 0..self.slots.len() {
            while self.emp_t[e].hard > 0.0 {
                let before = self.emp_t[e].hard;
                let mut best: Option<(usize, f64)> = None;
                let ds: Vec<usize> = self.slots[e]
                    .iter()
                    .filter_map(|s| {
                        self.ctx
                            .demand_index
                            .get(&(
                                scheduler_core::ShiftId(s.shift),
                                scheduler_core::JobId(s.job),
                            ))
                            .copied()
                    })
                    .collect();
                for d in ds {
                    if self.locked.contains(&(d as u32, e as u32)) {
                        continue;
                    }
                    self.remove(d, e as u32);
                    let h = self.emp_t[e].hard;
                    self.add(d, e as u32);
                    if best.is_none_or(|(_, bh)| h < bh) {
                        best = Some((d, h));
                    }
                }
                match best {
                    Some((d, h)) if h < before => self.remove(d, e as u32),
                    _ => break,
                }
            }
        }
    }

    pub fn to_schedule(&self, source: Source) -> Schedule {
        let mut assignments = Vec::new();
        for (d, es) in self.assignees.iter().enumerate() {
            let dm = &self.ctx.demand[d];
            for &e in es {
                let locked = self.locked.contains(&(d as u32, e));
                assignments.push(Assignment {
                    shift: dm.shift,
                    job: dm.job,
                    employee: self.ctx.data.employees[e as usize].id,
                    effort_pct: dm.effort_pct,
                    locked,
                    source: if locked {
                        scheduler_core::Source::Manual
                    } else {
                        source
                    },
                });
            }
        }
        assignments.sort_by_key(|a| (a.shift, a.job, a.employee));
        Schedule { assignments }
    }

    pub fn load(&mut self, sch: &Schedule) {
        let idx = self.ctx.employee_index();
        for a in &sch.assignments {
            if let (Some(&d), Some(&e)) = (
                self.ctx.demand_index.get(&(a.shift, a.job)),
                idx.get(&a.employee),
            ) {
                if !self.has(d, e as u32) {
                    self.add(d, e as u32);
                }
            }
        }
    }
}
