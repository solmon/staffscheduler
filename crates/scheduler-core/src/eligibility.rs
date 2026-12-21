//! The single eligibility check (FR-DOM-025/026). Every solver, checker and UI explanation must
//! call [`eligibility`] rather than re-implementing role/skill/credential matching.

use crate::calendar::ShiftInstance;
use crate::model::{Day, Employee, Job, SkillLevel};

model! {
    /// Why someone cannot take a job on a shift.
    #[derive(Debug, Clone, PartialEq, Eq)]
    #[serde(tag = "code")]
    pub enum Ineligible {
        Inactive,
        NotInDepartment,
        RoleNotAllowed,
        SkillMissing { skill: String },
        SkillLevelLow { skill: String, held: u8, required: u8 },
        SkillAnyUnmet { options: Vec<String> },
        CredentialMissing { credential: String },
        CredentialExpired { credential: String },
        OnLeave,
        UnavailableDay,
    }
}

fn meets(e: &Employee, req: &SkillLevel) -> Result<(), Ineligible> {
    match e.skill_level(&req.skill) {
        None => Err(Ineligible::SkillMissing {
            skill: req.skill.clone(),
        }),
        Some(held) if held < req.level => Err(Ineligible::SkillLevelLow {
            skill: req.skill.clone(),
            held,
            required: req.level,
        }),
        Some(_) => Ok(()),
    }
}

/// Is `e` allowed to do `job` on `shift` in department `dept`? Checks are ordered from the most
/// structural (role) to the most date-specific (leave), so explanations name the root cause.
pub fn eligibility(
    e: &Employee,
    job: &Job,
    shift: &ShiftInstance,
    dept: &str,
) -> Result<(), Ineligible> {
    if !e.active {
        return Err(Ineligible::Inactive);
    }
    if e.home_department != dept && !e.float_departments.iter().any(|d| d == dept) {
        return Err(Ineligible::NotInDepartment);
    }
    if !job.allowed_roles.iter().any(|r| e.has_role(r)) {
        return Err(Ineligible::RoleNotAllowed);
    }
    for req in &job.skills_all {
        meets(e, req)?;
    }
    for group in &job.skills_any {
        if !group.is_empty() && !group.iter().any(|r| meets(e, r).is_ok()) {
            return Err(Ineligible::SkillAnyUnmet {
                options: group
                    .iter()
                    .map(|r| format!("{}:{}", r.skill, r.level))
                    .collect(),
            });
        }
    }
    for code in &job.credentials {
        let held: Vec<_> = e.credentials.iter().filter(|c| &c.code == code).collect();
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
    if e.on_approved_leave(shift.date) {
        return Err(Ineligible::OnLeave);
    }
    if e.unavailable_days.contains(&Day::of(shift.date)) {
        return Err(Ineligible::UnavailableDay);
    }
    Ok(())
}

impl Ineligible {
    /// Stable reason code used in unfilled-slot explanations (FR-GEN-050).
    pub fn code(&self) -> &'static str {
        match self {
            Ineligible::Inactive => "INACTIVE",
            Ineligible::NotInDepartment => "NOT_IN_DEPARTMENT",
            Ineligible::RoleNotAllowed => "ROLE_NOT_ALLOWED",
            Ineligible::SkillMissing { .. } => "SKILL_MISSING",
            Ineligible::SkillLevelLow { .. } => "SKILL_LEVEL_LOW",
            Ineligible::SkillAnyUnmet { .. } => "SKILL_ANY_UNMET",
            Ineligible::CredentialMissing { .. } => "CREDENTIAL_MISSING",
            Ineligible::CredentialExpired { .. } => "CREDENTIAL_EXPIRED",
            Ineligible::OnLeave => "ON_LEAVE",
            Ineligible::UnavailableDay => "UNAVAILABLE_DAY",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::date;
    use crate::model::*;

    fn nurse(skills: &[(&str, u8)], acls_until: Option<chrono::NaiveDate>) -> Employee {
        Employee {
            id: EmployeeId(1),
            number: "E1".into(),
            name: "Avery Example".into(),
            home_department: "ICU".into(),
            job_title: None,
            primary_role: "NURSE".into(),
            secondary_roles: vec![],
            employee_type: "FT".into(),
            fte: 1.0,
            level: "Staff".into(),
            skills: skills
                .iter()
                .map(|(s, l)| SkillLevel {
                    skill: (*s).into(),
                    level: *l,
                })
                .collect(),
            removed_skills: vec![],
            credentials: vec![CredentialHold {
                code: "ACLS".into(),
                valid_from: date(2026, 1, 1),
                valid_to: acls_until,
            }],
            leave: vec![],
            unavailable_days: vec![],
            preferences: vec![],
            float_departments: vec![],
            seniority_date: None,
            active: true,
        }
    }

    fn icu_charge() -> Job {
        Job {
            code: "ICU-CHARGE".into(),
            name: "ICU Charge".into(),
            templates: vec!["D12".into()],
            days: vec![],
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
            skills_any: vec![],
            skills_preferred: vec![],
            credentials: vec!["ACLS".into()],
            effort_pct: 100,
            min_slots: 1,
            target_slots: 1,
            priority: Priority::Critical,
            combinable: false,
        }
    }

    fn shift(d: u32) -> ShiftInstance {
        ShiftInstance {
            id: ShiftId(0),
            template: "D12".into(),
            date: date(2027, 1, d),
            start: 0,
            end: 720,
            paid_minutes: 690,
            tags: vec![],
            weekend: false,
            holiday: false,
        }
    }

    /// Verifies FR-DOM-025/026 with the synthetic example table in spec 01.
    #[test]
    fn spec_example_table() {
        let job = icu_charge();
        assert_eq!(
            eligibility(
                &nurse(&[("ICU", 4), ("CHARGE", 3)], None),
                &job,
                &shift(5),
                "ICU"
            ),
            Ok(())
        );
        assert_eq!(
            eligibility(
                &nurse(&[("ICU", 3), ("CHARGE", 1)], None),
                &job,
                &shift(5),
                "ICU"
            ),
            Err(Ineligible::SkillLevelLow {
                skill: "CHARGE".into(),
                held: 1,
                required: 2
            })
        );
        let riley = nurse(&[("ICU", 4), ("CHARGE", 3)], Some(date(2027, 1, 10)));
        assert_eq!(eligibility(&riley, &job, &shift(10), "ICU"), Ok(()));
        assert_eq!(
            eligibility(&riley, &job, &shift(11), "ICU"),
            Err(Ineligible::CredentialExpired {
                credential: "ACLS".into()
            })
        );
        let mut aide = nurse(&[], None);
        aide.primary_role = "AIDE".into();
        assert_eq!(
            eligibility(&aide, &job, &shift(5), "ICU"),
            Err(Ineligible::RoleNotAllowed)
        );
    }

    #[test]
    fn any_groups_leave_department_and_days() {
        let mut job = icu_charge();
        job.skills_all.clear();
        job.skills_any = vec![vec![
            SkillLevel {
                skill: "TELE".into(),
                level: 2,
            },
            SkillLevel {
                skill: "CSD".into(),
                level: 2,
            },
        ]];
        let mut e = nurse(&[("CSD", 2)], None);
        assert_eq!(eligibility(&e, &job, &shift(5), "ICU"), Ok(()));
        assert_eq!(
            eligibility(&e, &job, &shift(5), "ED"),
            Err(Ineligible::NotInDepartment)
        );
        e.float_departments.push("ED".into());
        assert_eq!(eligibility(&e, &job, &shift(5), "ED"), Ok(()));
        e.leave.push(Leave {
            start: date(2027, 1, 5),
            end: date(2027, 1, 6),
            category: "PTO".into(),
            approved: true,
        });
        assert_eq!(
            eligibility(&e, &job, &shift(6), "ICU"),
            Err(Ineligible::OnLeave)
        );
        e.unavailable_days.push(Day::Mon); // 2027-01-04 is a Monday
        assert_eq!(
            eligibility(&e, &job, &shift(4), "ICU"),
            Err(Ineligible::UnavailableDay)
        );
        e.skills.clear();
        assert!(matches!(
            eligibility(&e, &job, &shift(7), "ICU"),
            Err(Ineligible::SkillAnyUnmet { .. })
        ));
    }
}
