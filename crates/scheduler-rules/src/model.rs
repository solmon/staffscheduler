//! Rule instances and the typed catalog (spec 02). Rules are data; each kind knows how to
//! validate its parameters and compare strictness (FR-RUL-002).

use chrono::NaiveDate;
use scheduler_core::SkillLevel;
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(tag = "level", content = "ref")]
pub enum Scope {
    Organization,
    Facility(String),
    Department(String),
    EmployeeType(String),
    /// Employee number.
    Employee(String),
}

impl Scope {
    /// Higher is more specific (FR-RUL-001).
    pub fn specificity(&self) -> u8 {
        match self {
            Scope::Organization => 0,
            Scope::Facility(_) => 1,
            Scope::Department(_) => 2,
            Scope::EmployeeType(_) => 3,
            Scope::Employee(_) => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub enum Severity {
    Hard,
    Soft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(tag = "type", content = "days")]
pub enum Window {
    /// Calendar weeks starting Monday, clipped to the period.
    Week,
    Period,
    RollingDays(u16),
}

/// Optional narrowing of who (or which shifts) a rule applies to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Filter {
    pub role: Option<String>,
    pub skill: Option<SkillLevel>,
    pub tag: Option<String>,
    pub level: Option<String>,
}

/// Categories used by profiles to scale soft penalties (spec 03 § Profiles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub enum Category {
    Coverage,
    Eligibility,
    Workload,
    Rest,
    Fairness,
    Preferences,
    Cost,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(tag = "kind")]
pub enum RuleKind {
    // Coverage (evaluated per shift)
    SkillMix {
        skill: String,
        min_level: u8,
        min_count: u32,
    },
    LevelPresence {
        level: String,
        min_count: u32,
    },
    // Eligibility
    EmployeeTypeRestriction {
        employee_type: String,
        forbidden_jobs: Vec<String>,
        forbidden_tags: Vec<String>,
    },
    // Hours and workload
    MaxHours {
        hours: f32,
        window: Window,
    },
    MinHours {
        hours: f32,
        window: Window,
    },
    TargetHours {
        tolerance_hours: f32,
    },
    MaxShifts {
        count: u32,
        window: Window,
    },
    MinShifts {
        count: u32,
        window: Window,
    },
    OvertimeThreshold {
        hours_per_week: f32,
    },
    // Sequencing and rest
    MinRest {
        hours: f32,
    },
    MaxConsecutiveDays {
        days: u32,
    },
    ForbiddenSequence {
        from_tag: String,
        to_tag: String,
        within_hours: f32,
    },
    DaysOffAfterNights {
        after_nights: u32,
        days_off: u32,
    },
    MaxConsecutiveTag {
        tag: String,
        count: u32,
    },
    // Fairness
    WeekendCap {
        max_weekends: u32,
        per_weeks: u32,
    },
    WeekendBalance,
    NightBalance,
    HolidayBalance,
    HoursBalance,
    // Preferences
    HonorDayOff,
    HonorShiftPreference,
    PendingLeave,
    PreferredSkills,
    // Cost
    AvoidOverqualification {
        max_level_gap: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Rule {
    /// Stable external key, e.g. `DEPT-MS-REST-10H`.
    pub id: String,
    pub kind: RuleKind,
    pub scope: Scope,
    pub filter: Filter,
    pub severity: Severity,
    /// 1–100, soft rules only.
    pub weight: u8,
    /// Organization/facility only: may be tightened, never loosened.
    pub mandatory: bool,
    pub enabled: bool,
    #[cfg_attr(feature = "wasm", tsify(type = "string | null"))]
    pub effective_from: Option<NaiveDate>,
    #[cfg_attr(feature = "wasm", tsify(type = "string | null"))]
    pub effective_to: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub enum ParamError {
    #[error("{field} must be {expected}")]
    OutOfRange { field: String, expected: String },
    #[error("{0} is not allowed as a hard rule")]
    SoftOnly(String),
}

fn range(ok: bool, field: &str, expected: &str) -> Result<(), ParamError> {
    if ok {
        Ok(())
    } else {
        Err(ParamError::OutOfRange {
            field: field.into(),
            expected: expected.into(),
        })
    }
}

fn window_ok(w: &Window) -> Result<(), ParamError> {
    match w {
        Window::RollingDays(d) => range((1..=366).contains(d), "window.days", "1–366"),
        _ => Ok(()),
    }
}

impl RuleKind {
    /// One instance of every rule type with typical parameters, in catalog order. Used by
    /// editors to offer "add rule" templates; values are suggestions, not policy.
    pub fn catalog() -> Vec<RuleKind> {
        use RuleKind::*;
        let s = String::from;
        vec![
            SkillMix {
                skill: s("SKILL"),
                min_level: 2,
                min_count: 1,
            },
            LevelPresence {
                level: s("SENIOR"),
                min_count: 1,
            },
            EmployeeTypeRestriction {
                employee_type: s("PRN"),
                forbidden_jobs: vec![],
                forbidden_tags: vec![s("Night")],
            },
            MaxHours {
                hours: 48.0,
                window: Window::Week,
            },
            MinHours {
                hours: 8.0,
                window: Window::Week,
            },
            TargetHours {
                tolerance_hours: 4.0,
            },
            MaxShifts {
                count: 5,
                window: Window::Week,
            },
            MinShifts {
                count: 1,
                window: Window::Week,
            },
            OvertimeThreshold {
                hours_per_week: 40.0,
            },
            MinRest { hours: 10.0 },
            MaxConsecutiveDays { days: 5 },
            ForbiddenSequence {
                from_tag: s("Night"),
                to_tag: s("Day"),
                within_hours: 24.0,
            },
            DaysOffAfterNights {
                after_nights: 2,
                days_off: 2,
            },
            MaxConsecutiveTag {
                tag: s("Night"),
                count: 3,
            },
            WeekendCap {
                max_weekends: 2,
                per_weeks: 4,
            },
            WeekendBalance,
            NightBalance,
            HolidayBalance,
            HoursBalance,
            HonorDayOff,
            HonorShiftPreference,
            PendingLeave,
            PreferredSkills,
            AvoidOverqualification { max_level_gap: 2 },
        ]
    }

    /// Catalog type id from spec 02.
    pub fn type_id(&self) -> &'static str {
        use RuleKind::*;
        match self {
            SkillMix { .. } => "R-COV-02",
            LevelPresence { .. } => "R-COV-03",
            EmployeeTypeRestriction { .. } => "R-ELG-01",
            MaxHours { .. } => "R-HRS-01",
            MinHours { .. } => "R-HRS-02",
            TargetHours { .. } => "R-HRS-03",
            MaxShifts { .. } => "R-HRS-04",
            MinShifts { .. } => "R-HRS-05",
            OvertimeThreshold { .. } => "R-HRS-06",
            MinRest { .. } => "R-SEQ-01",
            MaxConsecutiveDays { .. } => "R-SEQ-03",
            ForbiddenSequence { .. } => "R-SEQ-04",
            DaysOffAfterNights { .. } => "R-SEQ-05",
            MaxConsecutiveTag { .. } => "R-SEQ-07",
            WeekendCap { .. } => "R-FAIR-01",
            WeekendBalance => "R-FAIR-02",
            NightBalance => "R-FAIR-03",
            HolidayBalance => "R-FAIR-04",
            HoursBalance => "R-FAIR-05",
            HonorDayOff => "R-PREF-01",
            HonorShiftPreference => "R-PREF-02",
            PendingLeave => "R-PREF-03",
            PreferredSkills => "R-PREF-04",
            AvoidOverqualification { .. } => "R-COST-02",
        }
    }

    pub fn category(&self) -> Category {
        use RuleKind::*;
        match self {
            SkillMix { .. } | LevelPresence { .. } => Category::Coverage,
            EmployeeTypeRestriction { .. } => Category::Eligibility,
            MaxHours { .. }
            | MinHours { .. }
            | TargetHours { .. }
            | MaxShifts { .. }
            | MinShifts { .. } => Category::Workload,
            OvertimeThreshold { .. } | AvoidOverqualification { .. } => Category::Cost,
            MinRest { .. }
            | MaxConsecutiveDays { .. }
            | ForbiddenSequence { .. }
            | DaysOffAfterNights { .. }
            | MaxConsecutiveTag { .. } => Category::Rest,
            WeekendCap { .. } | WeekendBalance | NightBalance | HolidayBalance | HoursBalance => {
                Category::Fairness
            }
            HonorDayOff | HonorShiftPreference | PendingLeave | PreferredSkills => {
                Category::Preferences
            }
        }
    }

    /// Evaluated per shift (coverage) rather than per employee.
    pub fn is_shift_level(&self) -> bool {
        matches!(
            self,
            RuleKind::SkillMix { .. } | RuleKind::LevelPresence { .. }
        )
    }

    /// Some kinds only make sense as soft (spec 02 severity column).
    pub fn soft_only(&self) -> bool {
        use RuleKind::*;
        matches!(
            self,
            TargetHours { .. }
                | OvertimeThreshold { .. }
                | WeekendBalance
                | NightBalance
                | HolidayBalance
                | HoursBalance
                | HonorDayOff
                | HonorShiftPreference
                | PendingLeave
                | PreferredSkills
                | AvoidOverqualification { .. }
        )
    }

    pub fn validate(&self) -> Result<(), ParamError> {
        use RuleKind::*;
        match self {
            SkillMix {
                min_level,
                min_count,
                ..
            } => {
                range((1..=10).contains(min_level), "min_level", "1–10")?;
                range(*min_count >= 1, "min_count", "≥ 1")
            }
            LevelPresence { min_count, .. } => range(*min_count >= 1, "min_count", "≥ 1"),
            EmployeeTypeRestriction {
                forbidden_jobs,
                forbidden_tags,
                ..
            } => range(
                !(forbidden_jobs.is_empty() && forbidden_tags.is_empty()),
                "forbidden",
                "at least one job or tag",
            ),
            MaxHours { hours, window } | MinHours { hours, window } => {
                range(*hours >= 0.0 && *hours <= 2000.0, "hours", "0–2000")?;
                window_ok(window)
            }
            TargetHours { tolerance_hours } => {
                range(*tolerance_hours >= 0.0, "tolerance_hours", "≥ 0")
            }
            MaxShifts { window, .. } | MinShifts { window, .. } => window_ok(window),
            OvertimeThreshold { hours_per_week } => range(
                *hours_per_week > 0.0 && *hours_per_week <= 168.0,
                "hours_per_week",
                "1–168",
            ),
            MinRest { hours } => range(*hours >= 0.0 && *hours <= 72.0, "hours", "0–72"),
            MaxConsecutiveDays { days } => range((1..=31).contains(days), "days", "1–31"),
            ForbiddenSequence { within_hours, .. } => range(
                *within_hours > 0.0 && *within_hours <= 72.0,
                "within_hours",
                "1–72",
            ),
            DaysOffAfterNights {
                after_nights,
                days_off,
            } => {
                range(*after_nights >= 1, "after_nights", "≥ 1")?;
                range((1..=7).contains(days_off), "days_off", "1–7")
            }
            MaxConsecutiveTag { count, .. } => range(*count >= 1, "count", "≥ 1"),
            WeekendCap {
                per_weeks,
                max_weekends,
            } => {
                range((1..=13).contains(per_weeks), "per_weeks", "1–13")?;
                range(*max_weekends <= *per_weeks, "max_weekends", "≤ per_weeks")
            }
            AvoidOverqualification { max_level_gap } => {
                range(*max_level_gap <= 9, "max_level_gap", "0–9")
            }
            WeekendBalance | NightBalance | HolidayBalance | HoursBalance | HonorDayOff
            | HonorShiftPreference | PendingLeave | PreferredSkills => Ok(()),
        }
    }

    /// Is `self` at least as strict as `base` (same kind)? Used to enforce mandatory rules.
    /// Returns `None` when the kinds differ or aren't comparable.
    pub fn at_least_as_strict_as(&self, base: &RuleKind) -> Option<bool> {
        use RuleKind::*;
        Some(match (self, base) {
            (
                SkillMix {
                    min_count: a,
                    min_level: la,
                    skill: sa,
                },
                SkillMix {
                    min_count: b,
                    min_level: lb,
                    skill: sb,
                },
            ) if sa == sb => a >= b && la >= lb,
            (
                LevelPresence {
                    min_count: a,
                    level: x,
                },
                LevelPresence {
                    min_count: b,
                    level: y,
                },
            ) if x == y => a >= b,
            (
                MaxHours {
                    hours: a,
                    window: wa,
                },
                MaxHours {
                    hours: b,
                    window: wb,
                },
            ) if wa == wb => a <= b,
            (
                MinHours {
                    hours: a,
                    window: wa,
                },
                MinHours {
                    hours: b,
                    window: wb,
                },
            ) if wa == wb => a >= b,
            (TargetHours { tolerance_hours: a }, TargetHours { tolerance_hours: b }) => a <= b,
            (
                MaxShifts {
                    count: a,
                    window: wa,
                },
                MaxShifts {
                    count: b,
                    window: wb,
                },
            ) if wa == wb => a <= b,
            (
                MinShifts {
                    count: a,
                    window: wa,
                },
                MinShifts {
                    count: b,
                    window: wb,
                },
            ) if wa == wb => a >= b,
            (OvertimeThreshold { hours_per_week: a }, OvertimeThreshold { hours_per_week: b }) => {
                a <= b
            }
            (MinRest { hours: a }, MinRest { hours: b }) => a >= b,
            (MaxConsecutiveDays { days: a }, MaxConsecutiveDays { days: b }) => a <= b,
            (
                ForbiddenSequence {
                    from_tag: f1,
                    to_tag: t1,
                    within_hours: a,
                },
                ForbiddenSequence {
                    from_tag: f2,
                    to_tag: t2,
                    within_hours: b,
                },
            ) if f1 == f2 && t1 == t2 => a >= b,
            (
                DaysOffAfterNights {
                    after_nights: n1,
                    days_off: d1,
                },
                DaysOffAfterNights {
                    after_nights: n2,
                    days_off: d2,
                },
            ) => n1 <= n2 && d1 >= d2,
            (MaxConsecutiveTag { tag: x, count: a }, MaxConsecutiveTag { tag: y, count: b })
                if x == y =>
            {
                a <= b
            }
            (
                WeekendCap {
                    max_weekends: a,
                    per_weeks: p,
                },
                WeekendCap {
                    max_weekends: b,
                    per_weeks: q,
                },
            ) if p == q => a <= b,
            (
                AvoidOverqualification { max_level_gap: a },
                AvoidOverqualification { max_level_gap: b },
            ) => a <= b,
            (
                EmployeeTypeRestriction {
                    employee_type: x,
                    forbidden_jobs: j1,
                    forbidden_tags: t1,
                },
                EmployeeTypeRestriction {
                    employee_type: y,
                    forbidden_jobs: j2,
                    forbidden_tags: t2,
                },
            ) if x == y => j2.iter().all(|j| j1.contains(j)) && t2.iter().all(|t| t1.contains(t)),
            (a, b) if std::mem::discriminant(a) == std::mem::discriminant(b) => true,
            _ => return None,
        })
    }
}

impl Rule {
    /// Validate parameters and severity. Called on import, in the UI and before every run.
    pub fn validate(&self) -> Result<(), ParamError> {
        self.kind.validate()?;
        if self.severity == Severity::Hard && self.kind.soft_only() {
            return Err(ParamError::SoftOnly(self.kind.type_id().into()));
        }
        range(
            (1..=100).contains(&self.weight) || self.severity == Severity::Hard,
            "weight",
            "1–100",
        )
    }

    pub fn active_on(&self, date: NaiveDate) -> bool {
        self.enabled
            && self.effective_from.is_none_or(|f| f <= date)
            && self.effective_to.is_none_or(|t| date <= t)
    }

    /// Convenience constructor for department-scoped rules.
    pub fn department(
        id: &str,
        dept: &str,
        kind: RuleKind,
        severity: Severity,
        weight: u8,
    ) -> Self {
        Rule {
            id: id.into(),
            kind,
            scope: Scope::Department(dept.into()),
            filter: Filter::default(),
            severity,
            weight,
            mandatory: false,
            enabled: true,
            effective_from: None,
            effective_to: None,
        }
    }
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Coverage,
        Category::Eligibility,
        Category::Workload,
        Category::Rest,
        Category::Fairness,
        Category::Preferences,
        Category::Cost,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}
