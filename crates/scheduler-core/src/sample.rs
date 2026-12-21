//! Synthetic sample workspace data. All names are fictional — never put real staff data here.

use crate::{Credential, Problem, Shift, ShiftId, SkillLevel, Staff, StaffId};
use chrono::{Duration, NaiveDate, NaiveTime};

fn skill(skill: &str, level: u8) -> SkillLevel {
    SkillLevel {
        skill: skill.into(),
        level,
    }
}

/// One week, one unit: RN day/night shifts (one needing a charge-capable ICU nurse) plus aides.
pub fn demo_problem() -> Problem {
    let start = NaiveDate::from_ymd_opt(2027, 1, 4).expect("valid date");
    let bls = |until: Option<NaiveDate>| Credential {
        code: "BLS".into(),
        valid_from: start - Duration::days(365),
        valid_to: until,
    };

    let people = [
        (
            "Avery Example",
            "NURSE",
            vec![skill("ICU", 4), skill("CHARGE", 3)],
        ),
        (
            "Jordan Sample",
            "NURSE",
            vec![skill("ICU", 3), skill("CHARGE", 1)],
        ),
        (
            "Riley Placeholder",
            "NURSE",
            vec![skill("ICU", 3), skill("CHARGE", 2)],
        ),
        ("Quinn Mockdata", "NURSE", vec![skill("ICU", 2)]),
        ("Casey Testcase", "AIDE", vec![]),
        ("Morgan Fixture", "AIDE", vec![]),
        ("Taylor Stub", "AIDE", vec![]),
    ];
    let staff = people
        .into_iter()
        .enumerate()
        .map(|(i, (name, role, skills))| Staff {
            id: StaffId(i as u32 + 1),
            name: name.into(),
            primary_role: role.into(),
            secondary_roles: Vec::new(),
            skills,
            // Morgan's BLS lapses mid-week, to show credential expiry in the demo.
            credentials: vec![bls(
                (name == "Morgan Fixture").then(|| start + Duration::days(3))
            )],
            max_shifts: 5,
            unavailable: if name == "Jordan Sample" {
                vec![start + Duration::days(2)]
            } else {
                Vec::new()
            },
        })
        .collect();

    let t = |h| NaiveTime::from_hms_opt(h, 0, 0).expect("valid time");
    let mut shifts = Vec::new();
    for offset in 0..7 {
        let date = start + Duration::days(offset);
        for (st, en) in [(t(7), t(19)), (t(19), t(7))] {
            let jobs: [(&str, Vec<SkillLevel>, u32); 3] = [
                ("NURSE", vec![skill("ICU", 3), skill("CHARGE", 2)], 1),
                ("NURSE", vec![skill("ICU", 2)], 1),
                ("AIDE", vec![], 1),
            ];
            for (role, skills_all, headcount) in jobs {
                shifts.push(Shift {
                    id: ShiftId(shifts.len() as u32 + 1),
                    date,
                    start: st,
                    end: en,
                    allowed_roles: vec![role.into()],
                    skills_all,
                    credentials: vec!["BLS".into()],
                    headcount,
                });
            }
        }
    }

    Problem { staff, shifts }
}
