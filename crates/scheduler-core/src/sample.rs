//! Synthetic sample workspaces. All names are fictional — never put real staff data here.
//!
//! Deterministic (seeded LCG, no `rand` dependency) so tests and benchmarks are reproducible.

use crate::calendar::date;
use crate::model::*;
use chrono::{Duration, NaiveDate, NaiveTime};

const FIRST: [&str; 24] = [
    "Avery", "Jordan", "Riley", "Quinn", "Casey", "Morgan", "Taylor", "Rowan", "Skyler", "Emerson",
    "Hayden", "Parker", "Reese", "Sage", "Dakota", "Finley", "Harper", "Kendall", "Logan",
    "Marlow", "Noel", "Peyton", "Remy", "Shiloh",
];
const LAST: [&str; 16] = [
    "Example",
    "Sample",
    "Placeholder",
    "Mockdata",
    "Testcase",
    "Fixture",
    "Stub",
    "Dummy",
    "Synthetic",
    "Specimen",
    "Prototype",
    "Demo",
    "Pattern",
    "Template",
    "Draft",
    "Sketch",
];

/// Small deterministic PRNG (64-bit LCG).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

fn skill(s: &str, l: u8) -> SkillLevel {
    SkillLevel {
        skill: s.into(),
        level: l,
    }
}

pub const SAMPLE_START: (i32, u32, u32) = (2027, 1, 4);

/// The default sample planning period: four weeks from Monday 2027-01-04.
pub fn sample_period() -> Period {
    let start = date(SAMPLE_START.0, SAMPLE_START.1, SAMPLE_START.2);
    Period {
        start,
        end: start + Duration::days(27),
    }
}

/// The demo department (≈ 40 staff) used by "Open sample workspace".
pub fn sample_dataset() -> Dataset {
    generate(1)
}

/// A synthetic med-surg unit scaled by `scale` (1 ≈ 40 employees; demand scales with it).
pub fn generate(scale: u32) -> Dataset {
    let scale = scale.max(1);
    let mut rng = Lcg(0x5eed_0000 + scale as u64);
    let start = date(SAMPLE_START.0, SAMPLE_START.1, SAMPLE_START.2);
    let dept = "MS-4W";

    let department = Department {
        code: dept.into(),
        name: "Med-Surg 4 West".into(),
        time_zone: "America/New_York".into(),
        weekend_days: vec![Day::Sat, Day::Sun],
    };
    let roles = vec![
        JobRole {
            code: "NURSE".into(),
            name: "Nurse".into(),
        },
        JobRole {
            code: "AIDE".into(),
            name: "Nurse Aide".into(),
        },
    ];
    let skills = vec![
        SkillDef {
            code: "CHARGE".into(),
            name: "Charge".into(),
            max_level: 4,
        },
        SkillDef {
            code: "TELE".into(),
            name: "Telemetry".into(),
            max_level: 4,
        },
        SkillDef {
            code: "PEDS".into(),
            name: "Pediatrics".into(),
            max_level: 4,
        },
        SkillDef {
            code: "ORIENT-4W".into(),
            name: "Unit orientation: 4 West".into(),
            max_level: 1,
        },
    ];
    let credentials = vec![
        CredentialDef {
            code: "RN-LIC".into(),
            name: "RN license".into(),
            expires: true,
        },
        CredentialDef {
            code: "BLS".into(),
            name: "Basic Life Support".into(),
            expires: true,
        },
    ];
    let titles = vec![
        JobTitle {
            code: "RN1".into(),
            name: "RN I".into(),
            default_role: "NURSE".into(),
            default_skills: vec![skill("ORIENT-4W", 1)],
        },
        JobTitle {
            code: "RN2".into(),
            name: "RN II".into(),
            default_role: "NURSE".into(),
            default_skills: vec![skill("ORIENT-4W", 1), skill("TELE", 2)],
        },
        JobTitle {
            code: "RN3".into(),
            name: "RN III".into(),
            default_role: "NURSE".into(),
            default_skills: vec![skill("ORIENT-4W", 1), skill("TELE", 3), skill("CHARGE", 2)],
        },
        JobTitle {
            code: "NA".into(),
            name: "Nurse Aide".into(),
            default_role: "AIDE".into(),
            default_skills: vec![skill("ORIENT-4W", 1)],
        },
    ];

    let t = |h| NaiveTime::from_hms_opt(h, 0, 0).expect("valid time");
    let templates = vec![
        ShiftTemplate {
            code: "D12".into(),
            name: "Day 12h".into(),
            start: t(7),
            duration_minutes: 720,
            paid_minutes: 690,
            days: Day::ALL.to_vec(),
            tags: vec!["Day".into()],
        },
        ShiftTemplate {
            code: "N12".into(),
            name: "Night 12h".into(),
            start: t(19),
            duration_minutes: 720,
            paid_minutes: 690,
            days: Day::ALL.to_vec(),
            tags: vec!["Night".into()],
        },
    ];

    let job = |code: &str,
               name: &str,
               tpl: &[&str],
               role: &str,
               all: Vec<SkillLevel>,
               creds: &[&str],
               effort: u8,
               min: u32,
               target: u32,
               pr: Priority,
               comb: bool| Job {
        code: code.into(),
        name: name.into(),
        templates: tpl.iter().map(|s| (*s).into()).collect(),
        days: vec![],
        allowed_roles: vec![role.into()],
        skills_all: all,
        skills_any: vec![],
        skills_preferred: vec![],
        credentials: creds.iter().map(|s| (*s).into()).collect(),
        effort_pct: effort,
        min_slots: min,
        target_slots: target,
        priority: pr,
        combinable: comb,
    };
    let mut jobs = vec![
        job(
            "CHARGE",
            "Charge RN",
            &["D12", "N12"],
            "NURSE",
            vec![skill("CHARGE", 2), skill("ORIENT-4W", 1)],
            &["RN-LIC", "BLS"],
            100,
            1,
            1,
            Priority::Critical,
            false,
        ),
        job(
            "RN-TELE",
            "Telemetry RN",
            &["D12", "N12"],
            "NURSE",
            vec![skill("TELE", 2)],
            &["RN-LIC", "BLS"],
            100,
            scale,
            scale,
            Priority::Critical,
            false,
        ),
        job(
            "RN-DAY",
            "Staff RN (day)",
            &["D12"],
            "NURSE",
            vec![],
            &["RN-LIC", "BLS"],
            100,
            2 * scale,
            3 * scale,
            Priority::Standard,
            false,
        ),
        job(
            "RN-NIGHT",
            "Staff RN (night)",
            &["N12"],
            "NURSE",
            vec![],
            &["RN-LIC", "BLS"],
            100,
            scale,
            2 * scale,
            Priority::Standard,
            false,
        ),
        job(
            "AIDE",
            "Nurse Aide",
            &["D12", "N12"],
            "AIDE",
            vec![],
            &["BLS"],
            100,
            scale,
            2 * scale,
            Priority::Standard,
            false,
        ),
        // Fractional pair: one aide can cover both halves of a day shift (spec 01 § Fractional effort).
        job(
            "SITTER",
            "Patient Sitter",
            &["D12"],
            "AIDE",
            vec![],
            &["BLS"],
            50,
            scale,
            scale,
            Priority::Standard,
            true,
        ),
        job(
            "TRANSPORT",
            "Transport",
            &["D12"],
            "AIDE",
            vec![],
            &["BLS"],
            50,
            scale,
            scale,
            Priority::Optional,
            true,
        ),
    ];
    jobs[1].skills_preferred = vec![skill("TELE", 3)];

    let mut employees = Vec::new();
    let nurses = 26 * scale;
    let aides = 14 * scale;
    for i in 0..(nurses + aides) {
        let is_nurse = i < nurses;
        let name = format!(
            "{} {}{}",
            FIRST[(i as usize) % FIRST.len()],
            LAST[(i as usize / FIRST.len()) % LAST.len()],
            if i as usize >= FIRST.len() * LAST.len() {
                format!(" {}", i)
            } else {
                String::new()
            }
        );
        let title = if is_nurse {
            match rng.below(10) {
                0..=2 => "RN3",
                3..=6 => "RN2",
                _ => "RN1",
            }
        } else {
            "NA"
        };
        let (etype, fte) = match rng.below(10) {
            0..=5 => ("FT", 0.9),
            6..=7 => ("PT", 0.6),
            8 => ("PRN", 0.3),
            _ => ("AGENCY", 0.9),
        };
        let mut e = Employee {
            id: EmployeeId(i + 1),
            number: format!("S{:05}", i + 1),
            name,
            home_department: dept.into(),
            job_title: Some(title.into()),
            primary_role: String::new(),
            secondary_roles: vec![],
            employee_type: etype.into(),
            fte,
            level: if title == "RN3" {
                "Lead".into()
            } else {
                "Staff".into()
            },
            skills: vec![],
            removed_skills: vec![],
            credentials: vec![CredentialHold {
                code: "BLS".into(),
                valid_from: start - Duration::days(400),
                valid_to: Some(start + Duration::days(300)),
            }],
            leave: vec![],
            unavailable_days: vec![],
            preferences: vec![],
            float_departments: vec![],
            seniority_date: Some(start - Duration::days(200 + rng.below(4000) as i64)),
            active: true,
        };
        if is_nurse {
            e.credentials.push(CredentialHold {
                code: "RN-LIC".into(),
                valid_from: start - Duration::days(900),
                valid_to: None,
            });
            if rng.chance(15) {
                e.skills.push(skill("PEDS", 1 + rng.below(3) as u8));
            }
        }
        // Some credentials lapse mid-period; some staff have leave, fixed days off, preferences.
        if rng.chance(5) {
            e.credentials[0].valid_to = Some(start + Duration::days(7 + rng.below(14) as i64));
        }
        if rng.chance(20) {
            let s = start + Duration::days(rng.below(24) as i64);
            e.leave.push(Leave {
                start: s,
                end: s + Duration::days(1 + rng.below(4) as i64),
                category: "PTO".into(),
                approved: rng.chance(80),
            });
        }
        if rng.chance(15) {
            e.unavailable_days.push(Day::ALL[rng.below(7) as usize]);
        }
        if rng.chance(30) {
            let tpl = if rng.chance(50) { "D12" } else { "N12" };
            e.preferences.push(Preference {
                kind: PreferenceKind::PreferShift {
                    template: tpl.into(),
                },
                weight: 40,
            });
        }
        if rng.chance(25) {
            e.preferences.push(Preference {
                kind: PreferenceKind::DayOff {
                    date: start + Duration::days(rng.below(28) as i64),
                },
                weight: 60,
            });
        }
        employees.push(e);
    }

    let mut data = Dataset {
        department,
        roles,
        titles,
        skills,
        credentials,
        employees,
        templates,
        jobs,
        holidays: vec![date(2027, 1, 18)],
    };
    data.resolve_titles();
    data
}

/// A date inside the sample period, for tests.
pub fn sample_day(offset: i64) -> NaiveDate {
    sample_period().start + Duration::days(offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demand, expand_shifts};

    #[test]
    fn sample_is_deterministic_and_consistent() {
        let a = sample_dataset();
        assert_eq!(a, sample_dataset());
        assert_eq!(a.employees.len(), 40);
        assert!(a.employees.iter().all(|e| !e.primary_role.is_empty()));
        assert!(a
            .employees
            .iter()
            .any(|e| e.skill_level("CHARGE").is_some()));
        let shifts = expand_shifts(&a, &sample_period()).unwrap();
        assert_eq!(shifts.len(), 56);
        let d = demand(&a, &shifts);
        assert!(d.iter().any(|x| x.effort_pct == 50));
        assert_eq!(generate(5).employees.len(), 200);
    }
}
