//! Synthetic rule set matching `scheduler_core::sample` (used by demos and tests).

use crate::context::Snapshot;
use crate::model::{Filter, Rule, RuleKind, Scope, Severity, Window};
use scheduler_core::sample::{sample_dataset, sample_period};

pub fn sample_rules(dept: &str) -> Vec<Rule> {
    use RuleKind::*;
    use Severity::*;
    let d =
        |id: &str, kind: RuleKind, sev: Severity, w: u8| Rule::department(id, dept, kind, sev, w);
    vec![
        Rule {
            id: "ORG-REST-10H".into(),
            kind: MinRest { hours: 10.0 },
            scope: Scope::Organization,
            filter: Filter::default(),
            severity: Hard,
            weight: 100,
            mandatory: true,
            enabled: true,
            effective_from: None,
            effective_to: None,
        },
        d("DEPT-REST-11H", MinRest { hours: 11.0 }, Hard, 100),
        d(
            "DEPT-MAX-60H-WK",
            MaxHours {
                hours: 60.0,
                window: Window::Week,
            },
            Hard,
            100,
        ),
        d("DEPT-MAX-4-DAYS", MaxConsecutiveDays { days: 4 }, Hard, 100),
        d(
            "DEPT-NIGHT-REST",
            DaysOffAfterNights {
                after_nights: 3,
                days_off: 2,
            },
            Soft,
            60,
        ),
        d(
            "DEPT-NO-N-TO-D",
            ForbiddenSequence {
                from_tag: "Night".into(),
                to_tag: "Day".into(),
                within_hours: 24.0,
            },
            Hard,
            100,
        ),
        d(
            "DEPT-WEEKEND-CAP",
            WeekendCap {
                max_weekends: 2,
                per_weeks: 4,
            },
            Soft,
            70,
        ),
        d(
            "DEPT-CHARGE-TELE",
            SkillMix {
                skill: "TELE".into(),
                min_level: 2,
                min_count: 1,
            },
            Soft,
            50,
        ),
        d(
            "DEPT-TARGET-HRS",
            TargetHours {
                tolerance_hours: 12.0,
            },
            Soft,
            40,
        ),
        d(
            "DEPT-OT-40",
            OvertimeThreshold {
                hours_per_week: 40.0,
            },
            Soft,
            20,
        ),
        d("DEPT-FAIR-WKND", WeekendBalance, Soft, 50),
        d("DEPT-FAIR-NIGHT", NightBalance, Soft, 50),
        d("DEPT-FAIR-HOL", HolidayBalance, Soft, 30),
        d("DEPT-FAIR-HRS", HoursBalance, Soft, 30),
        d("DEPT-PREF-OFF", HonorDayOff, Soft, 40),
        d("DEPT-PREF-SHIFT", HonorShiftPreference, Soft, 20),
        d("DEPT-PENDING", PendingLeave, Soft, 60),
        d("DEPT-PREF-SKILL", PreferredSkills, Soft, 15),
        d(
            "DEPT-OVERQUAL",
            AvoidOverqualification { max_level_gap: 2 },
            Soft,
            10,
        ),
        Rule {
            id: "PRN-NO-CHARGE".into(),
            kind: EmployeeTypeRestriction {
                employee_type: "PRN".into(),
                forbidden_jobs: vec!["CHARGE".into()],
                forbidden_tags: vec![],
            },
            scope: Scope::EmployeeType("PRN".into()),
            filter: Filter::default(),
            severity: Hard,
            weight: 100,
            mandatory: false,
            enabled: true,
            effective_from: None,
            effective_to: None,
        },
    ]
}

/// Sample snapshot: dataset, 4-week period and rules, no history or locks.
pub fn sample_snapshot() -> Snapshot {
    let data = sample_dataset();
    let rules = sample_rules(&data.department.code);
    Snapshot {
        data,
        period: sample_period(),
        rules,
        history: Vec::new(),
        locked: Vec::new(),
        baseline: None,
    }
}
