//! Independent checker for the hard rules listed in the crate docs. Deliberately separate from
//! every backend so solver bugs surface as violations (FR-RUL-010, FR-GEN-075).

use scheduler_core::{Ineligible, Problem, Schedule, ShiftId, StaffId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Violation {
    Ineligible {
        staff_id: StaffId,
        shift_id: ShiftId,
        reason: Ineligible,
    },
    Overstaffed {
        shift_id: ShiftId,
    },
    OverMaxShifts {
        staff_id: StaffId,
    },
    DoubleBooked {
        staff_id: StaffId,
        date: chrono::NaiveDate,
    },
    UnknownReference,
}

pub fn check(problem: &Problem, schedule: &Schedule) -> Vec<Violation> {
    let staff: HashMap<_, _> = problem.staff.iter().map(|s| (s.id, s)).collect();
    let shifts: HashMap<_, _> = problem.shifts.iter().map(|s| (s.id, s)).collect();
    let mut violations = Vec::new();
    let mut per_shift: HashMap<ShiftId, u32> = HashMap::new();
    let mut per_staff: HashMap<StaffId, u32> = HashMap::new();
    let mut per_day: HashMap<(StaffId, chrono::NaiveDate), u32> = HashMap::new();

    for a in &schedule.assignments {
        let (Some(person), Some(shift)) = (staff.get(&a.staff_id), shifts.get(&a.shift_id)) else {
            violations.push(Violation::UnknownReference);
            continue;
        };
        if let Err(reason) = person.eligibility(shift) {
            violations.push(Violation::Ineligible {
                staff_id: a.staff_id,
                shift_id: a.shift_id,
                reason,
            });
        }
        *per_shift.entry(a.shift_id).or_default() += 1;
        *per_staff.entry(a.staff_id).or_default() += 1;
        *per_day.entry((a.staff_id, shift.date)).or_default() += 1;
    }
    for (id, n) in per_shift {
        if n > shifts[&id].headcount {
            violations.push(Violation::Overstaffed { shift_id: id });
        }
    }
    for (id, n) in per_staff {
        if n > staff[&id].max_shifts {
            violations.push(Violation::OverMaxShifts { staff_id: id });
        }
    }
    for ((staff_id, date), n) in per_day {
        if n > 1 {
            violations.push(Violation::DoubleBooked { staff_id, date });
        }
    }
    violations
}
