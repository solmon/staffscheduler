//! Assignments, demand slots and schedules.

use crate::calendar::ShiftInstance;
use crate::model::{Dataset, Day, EmployeeId, JobId, Priority, ShiftId};

model! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub enum Source { Solver, Manual, Repair, Lending }

    /// One employee doing one job in one shift instance, at the job's effort.
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub struct Assignment {
        pub shift: ShiftId,
        pub job: JobId,
        pub employee: EmployeeId,
        pub effort_pct: u8,
        pub locked: bool,
        pub source: Source,
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Schedule {
        pub assignments: Vec<Assignment>,
    }

    /// Demand for one job on one shift instance.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Demand {
        pub shift: ShiftId,
        pub job: JobId,
        pub min_slots: u32,
        pub target_slots: u32,
        pub effort_pct: u8,
        pub priority: Priority,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Unfilled {
        pub shift: ShiftId,
        pub job: JobId,
        /// Slots below `min_slots`.
        pub missing: u32,
    }
}

/// Every (shift, job) pair that needs staffing, in shift order.
pub fn demand(data: &Dataset, shifts: &[ShiftInstance]) -> Vec<Demand> {
    let mut out = Vec::new();
    for s in shifts {
        let day = Day::of(s.date);
        for (j, job) in data.jobs.iter().enumerate() {
            if job.templates.contains(&s.template)
                && (job.days.is_empty() || job.days.contains(&day))
            {
                out.push(Demand {
                    shift: s.id,
                    job: JobId(j as u32),
                    min_slots: job.min_slots,
                    target_slots: job.target_slots.max(job.min_slots),
                    effort_pct: job.effort_pct,
                    priority: job.priority,
                });
            }
        }
    }
    out
}

impl Schedule {
    pub fn filled(&self, shift: ShiftId, job: JobId) -> u32 {
        self.assignments
            .iter()
            .filter(|a| a.shift == shift && a.job == job)
            .count() as u32
    }

    /// Demand below `min_slots`.
    pub fn unfilled(&self, demand: &[Demand]) -> Vec<Unfilled> {
        let mut counts = std::collections::HashMap::new();
        for a in &self.assignments {
            *counts.entry((a.shift, a.job)).or_insert(0u32) += 1;
        }
        demand
            .iter()
            .filter_map(|d| {
                let have = counts.get(&(d.shift, d.job)).copied().unwrap_or(0);
                (have < d.min_slots).then(|| Unfilled {
                    shift: d.shift,
                    job: d.job,
                    missing: d.min_slots - have,
                })
            })
            .collect()
    }
}
