//! Workspace entities: organization, supply (employees), demand (shift templates, jobs).

use chrono::{Datelike, NaiveDate, NaiveTime, Weekday};

model! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct EmployeeId(pub u32);

    /// Index of a [`ShiftInstance`](crate::ShiftInstance) within a snapshot.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ShiftId(pub u32);

    /// Index of a [`Job`] within a snapshot.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct JobId(pub u32);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub enum Day { Mon, Tue, Wed, Thu, Fri, Sat, Sun }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Department {
        pub code: String,
        pub name: String,
        /// IANA time zone, e.g. `America/New_York`.
        pub time_zone: String,
        /// Days that count as weekend for fairness rules.
        pub weekend_days: Vec<Day>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct JobRole { pub code: String, pub name: String }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SkillDef {
        pub code: String,
        pub name: String,
        /// Highest proficiency level (default 4: Novice, Competent, Proficient, Expert).
        pub max_level: u8,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CredentialDef { pub code: String, pub name: String, pub expires: bool }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct JobTitle {
        pub code: String,
        pub name: String,
        pub default_role: String,
        pub default_skills: Vec<SkillLevel>,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub struct SkillLevel { pub skill: String, pub level: u8 }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CredentialHold {
        pub code: String,
        #[cfg_attr(feature = "wasm", tsify(type = "string"))]
        pub valid_from: NaiveDate,
        #[cfg_attr(feature = "wasm", tsify(type = "string | null"))]
        pub valid_to: Option<NaiveDate>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Leave {
        #[cfg_attr(feature = "wasm", tsify(type = "string"))]
        pub start: NaiveDate,
        /// Inclusive.
        #[cfg_attr(feature = "wasm", tsify(type = "string"))]
        pub end: NaiveDate,
        /// Category only (e.g. `PTO`, `Protected`, `Training`) — never a medical reason.
        pub category: String,
        /// Approved leave is a hard block; pending leave is soft (rule R-PREF-03).
        pub approved: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PreferenceKind {
        /// Prefer to work this shift template (soft).
        PreferShift { template: String },
        /// Prefer not to work this shift template (soft).
        AvoidShift { template: String },
        /// Requested day off (soft).
        DayOff {
            #[cfg_attr(feature = "wasm", tsify(type = "string"))]
            date: NaiveDate,
        },
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Preference {
        pub kind: PreferenceKind,
        /// 1–100.
        pub weight: u8,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Employee {
        pub id: EmployeeId,
        /// External key used in Excel and exchange files.
        pub number: String,
        pub name: String,
        pub home_department: String,
        pub job_title: Option<String>,
        pub primary_role: String,
        pub secondary_roles: Vec<String>,
        /// e.g. `FT`, `PT`, `PRN`, `CONTRACT`, `AGENCY`.
        pub employee_type: String,
        /// Full-time equivalent, 0.0–1.0.
        pub fte: f32,
        /// Hierarchy level, e.g. `Staff`, `Lead`, `Supervisor`.
        pub level: String,
        /// Individual skills. Title defaults are merged in by [`Dataset::resolve_titles`].
        pub skills: Vec<SkillLevel>,
        /// Title-default skills explicitly removed for this person.
        pub removed_skills: Vec<String>,
        pub credentials: Vec<CredentialHold>,
        pub leave: Vec<Leave>,
        /// Weekdays this person is never available (hard).
        pub unavailable_days: Vec<Day>,
        pub preferences: Vec<Preference>,
        /// Departments this person may float into.
        pub float_departments: Vec<String>,
        #[cfg_attr(feature = "wasm", tsify(type = "string | null"))]
        pub seniority_date: Option<NaiveDate>,
        pub active: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShiftTemplate {
        pub code: String,
        pub name: String,
        #[cfg_attr(feature = "wasm", tsify(type = "string"))]
        pub start: NaiveTime,
        /// Nominal length; crossing midnight is fine. Real length can differ across DST changes.
        pub duration_minutes: u32,
        /// Paid time (duration minus unpaid breaks) used by hours rules.
        pub paid_minutes: u32,
        pub days: Vec<Day>,
        /// e.g. `Day`, `Night`, `Evening`, `OnCall`.
        pub tags: Vec<String>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub enum Priority { Critical, Standard, Optional }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Job {
        pub code: String,
        pub name: String,
        /// Shift template codes this job applies to.
        pub templates: Vec<String>,
        /// Restrict to these days; empty means every day the template runs.
        pub days: Vec<Day>,
        pub allowed_roles: Vec<String>,
        /// Every entry must be held at or above its level.
        pub skills_all: Vec<SkillLevel>,
        /// Each group needs at least one entry met.
        pub skills_any: Vec<Vec<SkillLevel>>,
        /// Soft preference (R-PREF-04).
        pub skills_preferred: Vec<SkillLevel>,
        /// Credential codes that must be valid on the shift date.
        pub credentials: Vec<String>,
        /// 25, 50, 75 or 100: share of one person's shift per slot.
        pub effort_pct: u8,
        /// Slots below this count are unfilled (hard-ish; heavily penalized).
        pub min_slots: u32,
        /// Soft target (≥ `min_slots`).
        pub target_slots: u32,
        pub priority: Priority,
        /// May share a person's shift with other combinable jobs of the same role.
        pub combinable: bool,
    }

    /// Everything about one department needed to build schedules (one workspace may hold several).
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Dataset {
        pub department: Department,
        pub roles: Vec<JobRole>,
        pub titles: Vec<JobTitle>,
        pub skills: Vec<SkillDef>,
        pub credentials: Vec<CredentialDef>,
        pub employees: Vec<Employee>,
        pub templates: Vec<ShiftTemplate>,
        pub jobs: Vec<Job>,
        #[cfg_attr(feature = "wasm", tsify(type = "string[]"))]
        pub holidays: Vec<NaiveDate>,
    }

    /// Planning horizon, inclusive on both ends.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Period {
        #[cfg_attr(feature = "wasm", tsify(type = "string"))]
        pub start: NaiveDate,
        #[cfg_attr(feature = "wasm", tsify(type = "string"))]
        pub end: NaiveDate,
    }
}

impl Default for Department {
    fn default() -> Self {
        Self {
            code: "DEPT".into(),
            name: "Department".into(),
            time_zone: "UTC".into(),
            weekend_days: vec![Day::Sat, Day::Sun],
        }
    }
}

impl Day {
    pub const ALL: [Day; 7] = [
        Day::Mon,
        Day::Tue,
        Day::Wed,
        Day::Thu,
        Day::Fri,
        Day::Sat,
        Day::Sun,
    ];

    pub fn of(date: NaiveDate) -> Day {
        match date.weekday() {
            Weekday::Mon => Day::Mon,
            Weekday::Tue => Day::Tue,
            Weekday::Wed => Day::Wed,
            Weekday::Thu => Day::Thu,
            Weekday::Fri => Day::Fri,
            Weekday::Sat => Day::Sat,
            Weekday::Sun => Day::Sun,
        }
    }
}

impl Period {
    pub fn days(&self) -> impl Iterator<Item = NaiveDate> {
        let end = self.end;
        self.start.iter_days().take_while(move |d| *d <= end)
    }

    pub fn len_days(&self) -> i64 {
        (self.end - self.start).num_days() + 1
    }
}

impl CredentialHold {
    pub fn is_valid_on(&self, date: NaiveDate) -> bool {
        self.valid_from <= date && self.valid_to.is_none_or(|to| date <= to)
    }
}

impl Leave {
    pub fn covers(&self, date: NaiveDate) -> bool {
        self.start <= date && date <= self.end
    }
}

impl Employee {
    pub fn has_role(&self, role: &str) -> bool {
        self.primary_role == role || self.secondary_roles.iter().any(|r| r == role)
    }

    pub fn skill_level(&self, skill: &str) -> Option<u8> {
        self.skills
            .iter()
            .find(|s| s.skill == skill)
            .map(|s| s.level)
    }

    pub fn on_approved_leave(&self, date: NaiveDate) -> bool {
        self.leave.iter().any(|l| l.approved && l.covers(date))
    }

    pub fn on_pending_leave(&self, date: NaiveDate) -> bool {
        self.leave.iter().any(|l| !l.approved && l.covers(date))
    }
}

impl Dataset {
    /// Merge job-title default skills into each employee (FR-DOM-011): individual entries win,
    /// explicit removals apply, and a missing primary role is filled from the title.
    pub fn resolve_titles(&mut self) {
        for e in &mut self.employees {
            let Some(title) = e
                .job_title
                .as_ref()
                .and_then(|t| self.titles.iter().find(|x| &x.code == t))
            else {
                continue;
            };
            if e.primary_role.is_empty() {
                e.primary_role = title.default_role.clone();
            }
            for d in &title.default_skills {
                if !e.removed_skills.contains(&d.skill) && e.skill_level(&d.skill).is_none() {
                    e.skills.push(d.clone());
                }
            }
        }
    }

    pub fn employee(&self, id: EmployeeId) -> Option<&Employee> {
        self.employees.iter().find(|e| e.id == id)
    }
}
