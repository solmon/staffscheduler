//! Domain model for the staff scheduler.
//!
//! Compiled natively (engine, store, desktop) and to `wasm32-unknown-unknown` (browser engine
//! workers). Do not add dependencies that need threads, the filesystem, or native code.
//!
//! Types that cross into TypeScript derive `Tsify` under the `wasm` feature, so `apps/web` gets
//! generated definitions instead of hand-written copies.

use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

pub mod sample;

macro_rules! domain_type {
    ($(#[$meta:meta])* $vis:vis $kind:ident $name:ident $($body:tt)*) => {
        #[derive(Serialize, Deserialize)]
        #[cfg_attr(feature = "wasm", derive(Tsify))]
        $(#[$meta])*
        $vis $kind $name $($body)*
    };
}

domain_type! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct StaffId(pub u32);
}

domain_type! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ShiftId(pub u32);
}

domain_type! {
    /// A skill held at a proficiency level (default scale 1–4: Novice … Expert). See spec 01.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SkillLevel {
        pub skill: String,
        pub level: u8,
    }
}

domain_type! {
    /// A license/certification with a validity window. `valid_to = None` means no expiry.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Credential {
        pub code: String,
        pub valid_from: NaiveDate,
        pub valid_to: Option<NaiveDate>,
    }
}

domain_type! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Staff {
        pub id: StaffId,
        pub name: String,
        pub primary_role: String,
        pub secondary_roles: Vec<String>,
        pub skills: Vec<SkillLevel>,
        pub credentials: Vec<Credential>,
        /// Maximum number of shifts across the planning horizon.
        pub max_shifts: u32,
        /// Dates this person cannot work (approved leave / unavailability).
        pub unavailable: Vec<NaiveDate>,
    }
}

domain_type! {
    /// A shift instance with the job it needs filled. (The full model separates shift templates,
    /// instances and jobs with fractional effort — spec 01; this scaffold keeps one job per shift.)
    #[derive(Debug, Clone, PartialEq)]
    pub struct Shift {
        pub id: ShiftId,
        pub date: NaiveDate,
        pub start: NaiveTime,
        pub end: NaiveTime,
        /// Roles allowed to do the job (primary or secondary role counts).
        pub allowed_roles: Vec<String>,
        /// Every entry must be met at or above its level.
        pub skills_all: Vec<SkillLevel>,
        /// Credentials that must be valid on `date`.
        pub credentials: Vec<String>,
        pub headcount: u32,
    }
}

domain_type! {
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Problem {
        pub staff: Vec<Staff>,
        pub shifts: Vec<Shift>,
    }
}

domain_type! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Assignment {
        pub shift_id: ShiftId,
        pub staff_id: StaffId,
    }
}

domain_type! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Unfilled {
        pub shift_id: ShiftId,
        pub missing: u32,
    }
}

domain_type! {
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Schedule {
        pub assignments: Vec<Assignment>,
        pub unfilled: Vec<Unfilled>,
    }
}

domain_type! {
    /// Why someone is not eligible for a shift's job (spec 01, FR-DOM-026).
    #[derive(Debug, Clone, PartialEq, Eq)]
    #[serde(tag = "code")]
    pub enum Ineligible {
        RoleNotAllowed,
        SkillMissing { skill: String },
        SkillLevelLow { skill: String, held: u8, required: u8 },
        CredentialMissing { credential: String },
        CredentialExpired { credential: String },
        Unavailable,
    }
}

impl Credential {
    pub fn is_valid_on(&self, date: NaiveDate) -> bool {
        self.valid_from <= date && self.valid_to.is_none_or(|to| date <= to)
    }
}

impl Staff {
    pub fn has_role(&self, role: &str) -> bool {
        self.primary_role == role || self.secondary_roles.iter().any(|r| r == role)
    }

    pub fn skill_level(&self, skill: &str) -> Option<u8> {
        self.skills
            .iter()
            .find(|s| s.skill == skill)
            .map(|s| s.level)
    }

    /// The single eligibility check (FR-DOM-025). Every solver, checker and UI explanation must
    /// use this rather than re-implementing role/skill/credential matching.
    pub fn eligibility(&self, shift: &Shift) -> Result<(), Ineligible> {
        if !shift.allowed_roles.iter().any(|r| self.has_role(r)) {
            return Err(Ineligible::RoleNotAllowed);
        }
        for req in &shift.skills_all {
            match self.skill_level(&req.skill) {
                None => {
                    return Err(Ineligible::SkillMissing {
                        skill: req.skill.clone(),
                    })
                }
                Some(held) if held < req.level => {
                    return Err(Ineligible::SkillLevelLow {
                        skill: req.skill.clone(),
                        held,
                        required: req.level,
                    })
                }
                Some(_) => {}
            }
        }
        for code in &shift.credentials {
            let held: Vec<_> = self
                .credentials
                .iter()
                .filter(|c| &c.code == code)
                .collect();
            if held.is_empty() {
                return Err(Ineligible::CredentialMissing {
                    credential: code.clone(),
                });
            }
            if !held.iter().any(|c| c.is_valid_on(shift.date)) {
                return Err(Ineligible::CredentialExpired {
                    credential: code.clone(),
                });
            }
        }
        if self.unavailable.contains(&shift.date) {
            return Err(Ineligible::Unavailable);
        }
        Ok(())
    }

    pub fn can_work(&self, shift: &Shift) -> bool {
        self.eligibility(shift).is_ok()
    }
}

impl Schedule {
    /// Build a schedule from assignments, computing which shifts are short-staffed.
    pub fn from_assignments(problem: &Problem, assignments: Vec<Assignment>) -> Self {
        let unfilled = problem
            .shifts
            .iter()
            .filter_map(|shift| {
                let filled = assignments
                    .iter()
                    .filter(|a| a.shift_id == shift.id)
                    .count() as u32;
                (filled < shift.headcount).then(|| Unfilled {
                    shift_id: shift.id,
                    missing: shift.headcount - filled,
                })
            })
            .collect();
        Self {
            assignments,
            unfilled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, d).unwrap()
    }

    fn nurse(name: &str, skills: &[(&str, u8)], acls_until: Option<NaiveDate>) -> Staff {
        Staff {
            id: StaffId(1),
            name: name.into(),
            primary_role: "NURSE".into(),
            secondary_roles: vec![],
            skills: skills
                .iter()
                .map(|(s, l)| SkillLevel {
                    skill: (*s).into(),
                    level: *l,
                })
                .collect(),
            credentials: vec![Credential {
                code: "ACLS".into(),
                valid_from: date(1),
                valid_to: acls_until,
            }],
            max_shifts: 5,
            unavailable: vec![],
        }
    }

    fn icu_charge(d: u32) -> Shift {
        Shift {
            id: ShiftId(1),
            date: date(d),
            start: NaiveTime::from_hms_opt(7, 0, 0).unwrap(),
            end: NaiveTime::from_hms_opt(19, 0, 0).unwrap(),
            allowed_roles: vec!["NURSE".into()],
            skills_all: vec![
                SkillLevel {
                    skill: "ICU".into(),
                    level: 3,
                },
                SkillLevel {
                    skill: "CHARGE".into(),
                    level: 2,
                },
            ],
            credentials: vec!["ACLS".into()],
            headcount: 1,
        }
    }

    /// Verifies FR-DOM-025 / FR-DOM-026 with the synthetic example table from spec 01.
    #[test]
    fn eligibility_matches_spec_example() {
        assert_eq!(
            nurse("Avery Example", &[("ICU", 4), ("CHARGE", 3)], None).eligibility(&icu_charge(5)),
            Ok(())
        );
        assert_eq!(
            nurse("Jordan Sample", &[("ICU", 3), ("CHARGE", 1)], None).eligibility(&icu_charge(5)),
            Err(Ineligible::SkillLevelLow {
                skill: "CHARGE".into(),
                held: 1,
                required: 2
            })
        );
        let riley = nurse(
            "Riley Placeholder",
            &[("ICU", 4), ("CHARGE", 3)],
            Some(date(10)),
        );
        assert_eq!(riley.eligibility(&icu_charge(9)), Ok(()));
        assert_eq!(
            riley.eligibility(&icu_charge(11)),
            Err(Ineligible::CredentialExpired {
                credential: "ACLS".into()
            })
        );
        let mut aide = nurse("Casey Testcase", &[], None);
        aide.primary_role = "AIDE".into();
        assert_eq!(
            aide.eligibility(&icu_charge(5)),
            Err(Ineligible::RoleNotAllowed)
        );
    }
}
