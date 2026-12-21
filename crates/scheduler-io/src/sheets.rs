//! Department document ⇄ template sheets (spec 05 § Workbook template).

use crate::doc::DepartmentDoc;
use crate::table::Table;
use crate::text::*;
use scheduler_core::PreferenceKind;
use scheduler_rules::{Filter, Rule, RuleKind, Scope, Window};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
#[cfg(feature = "wasm")]
use tsify::Tsify;

/// A rule type offered by editors: catalog id, category and suggested parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct RuleType {
    pub type_id: String,
    pub name: String,
    pub category: scheduler_rules::Category,
    /// Evaluated per shift (coverage) rather than per employee.
    pub shift_level: bool,
    pub kind: RuleKind,
    /// `key=value;…`, same format as the Rules sheet.
    pub params: String,
}

/// Every rule type with suggested parameters, in catalog order.
pub fn rule_catalog() -> Vec<RuleType> {
    RuleKind::catalog()
        .into_iter()
        .map(|kind| RuleType {
            type_id: kind.type_id().into(),
            name: kind_name(kind.type_id()).unwrap_or_default().into(),
            category: kind.category(),
            shift_level: kind.is_shift_level(),
            params: params_text(&kind),
            kind,
        })
        .collect()
}

pub const DEPARTMENT: &[&str] = &["code", "name", "time_zone", "weekend_days"];
pub const HOLIDAYS: &[&str] = &["date", "name"];
pub const ROLES: &[&str] = &["code", "name"];
pub const TITLES: &[&str] = &["code", "name", "default_role", "default_skills"];
pub const SKILLS: &[&str] = &["code", "name", "levels"];
pub const CREDENTIALS: &[&str] = &["code", "name", "expires"];
pub const EMPLOYEES: &[&str] = &[
    "employee_number",
    "display_name",
    "home_department",
    "job_title",
    "primary_role",
    "secondary_roles",
    "employee_type",
    "fte",
    "level",
    "seniority_date",
    "float_departments",
    "unavailable_days",
    "active",
];
pub const EMP_SKILLS: &[&str] = &["employee_number", "skill", "level", "remove"];
pub const EMP_CREDS: &[&str] = &["employee_number", "credential", "valid_from", "valid_to"];
pub const TEMPLATES: &[&str] = &[
    "code",
    "name",
    "start_time",
    "duration_hours",
    "paid_hours",
    "days_of_week",
    "tags",
];
pub const JOBS: &[&str] = &[
    "code",
    "name",
    "shift_templates",
    "days_of_week",
    "allowed_roles",
    "skills_all",
    "skills_any",
    "skills_preferred",
    "credentials",
    "effort_pct",
    "min_slots",
    "target_slots",
    "priority",
    "combinable",
];
pub const LEAVE: &[&str] = &["employee_number", "start", "end", "category", "status"];
pub const PREFERENCES: &[&str] = &["employee_number", "kind", "target", "weight"];
pub const RULES: &[&str] = &[
    "rule_id",
    "type",
    "scope",
    "scope_ref",
    "filter",
    "severity",
    "weight",
    "params",
    "mandatory",
    "effective_from",
    "effective_to",
    "enabled",
];

/// Sheet order for templates and exports.
pub const SHEETS: &[(&str, &[&str])] = &[
    ("Department", DEPARTMENT),
    ("Holidays", HOLIDAYS),
    ("JobRoles", ROLES),
    ("JobTitles", TITLES),
    ("Skills", SKILLS),
    ("Credentials", CREDENTIALS),
    ("Employees", EMPLOYEES),
    ("EmployeeSkills", EMP_SKILLS),
    ("EmployeeCredentials", EMP_CREDS),
    ("ShiftTemplates", TEMPLATES),
    ("Jobs", JOBS),
    ("Leave", LEAVE),
    ("Preferences", PREFERENCES),
    ("Rules", RULES),
];

pub const README: &[(&str, &str)] = &[
    ("About", "Staff Scheduler workbook. One sheet per entity; the first row holds column names. Partial workbooks are fine: only sheets present are imported (upsert by key)."),
    ("Lists", "Separate list items with semicolons, e.g. Mon;Tue;Wed or NURSE;AIDE."),
    ("Skills", "SKILL:level pairs, e.g. TELE:2;CHARGE:2. In Jobs.skills_any, alternatives are separated by | and groups by ; (TELE:2|ICU:2)."),
    ("Dates and times", "Dates as YYYY-MM-DD, times as HH:MM (24 h). Excel date cells also work."),
    ("Effort", "Jobs.effort_pct is 25, 50, 75 or 100: the share of one person's shift a slot takes."),
    ("Leave", "Leave.category is a category only (PTO, Training, Protected). Never enter medical reasons. status is Approved or Pending."),
    ("Rules", "type is a catalog id such as R-SEQ-01. params are key=value pairs separated by ; e.g. hours=11 or hours=60;window=Week. Windows: Week, Period, RollingDays:7."),
    ("Privacy", "This file contains personal data about staff. Share it only through your organization's approved channels."),
];

fn b(v: bool) -> String {
    if v {
        "TRUE".into()
    } else {
        "FALSE".into()
    }
}

fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn hhmm(minutes: u32) -> String {
    num(minutes as f64 / 60.0)
}

pub fn kind_name(type_id: &str) -> Option<&'static str> {
    Some(match type_id {
        "R-COV-02" => "SkillMix",
        "R-COV-03" => "LevelPresence",
        "R-ELG-01" => "EmployeeTypeRestriction",
        "R-HRS-01" => "MaxHours",
        "R-HRS-02" => "MinHours",
        "R-HRS-03" => "TargetHours",
        "R-HRS-04" => "MaxShifts",
        "R-HRS-05" => "MinShifts",
        "R-HRS-06" => "OvertimeThreshold",
        "R-SEQ-01" => "MinRest",
        "R-SEQ-03" => "MaxConsecutiveDays",
        "R-SEQ-04" => "ForbiddenSequence",
        "R-SEQ-05" => "DaysOffAfterNights",
        "R-SEQ-07" => "MaxConsecutiveTag",
        "R-FAIR-01" => "WeekendCap",
        "R-FAIR-02" => "WeekendBalance",
        "R-FAIR-03" => "NightBalance",
        "R-FAIR-04" => "HolidayBalance",
        "R-FAIR-05" => "HoursBalance",
        "R-PREF-01" => "HonorDayOff",
        "R-PREF-02" => "HonorShiftPreference",
        "R-PREF-03" => "PendingLeave",
        "R-PREF-04" => "PreferredSkills",
        "R-COST-02" => "AvoidOverqualification",
        _ => return None,
    })
}

pub fn params_text(kind: &RuleKind) -> String {
    let Ok(Value::Object(m)) = serde_json::to_value(kind) else {
        return String::new();
    };
    let mut parts = Vec::new();
    for (k, v) in m.iter().filter(|(k, _)| *k != "kind") {
        let text = match (k.as_str(), v) {
            ("window", Value::Object(w)) => {
                match (w.get("type").and_then(Value::as_str), w.get("days")) {
                    (Some(t), Some(d)) => format!("{t}:{d}"),
                    (Some(t), None) => t.to_string(),
                    _ => continue,
                }
            }
            (_, Value::Array(a)) => a
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(","),
            (_, Value::String(s)) => s.clone(),
            (_, other) => other.to_string(),
        };
        parts.push(format!("{k}={text}"));
    }
    parts.join(";")
}

pub fn parse_kind(type_id: &str, params: &str) -> Result<RuleKind, String> {
    let name = kind_name(type_id.trim()).ok_or_else(|| format!("unknown rule type `{type_id}`"))?;
    let mut m = Map::new();
    m.insert("kind".into(), Value::String(name.into()));
    for pair in list(params) {
        let (k, v) = pair
            .split_once('=')
            .ok_or_else(|| format!("param `{pair}` should be key=value"))?;
        let (k, v) = (k.trim(), v.trim());
        let value = match k {
            "window" => match v.split_once(':') {
                Some((t, d)) => {
                    serde_json::json!({ "type": t, "days": d.parse::<u16>().map_err(|_| format!("window days `{d}`"))? })
                }
                None => serde_json::json!({ "type": v }),
            },
            "forbidden_jobs" | "forbidden_tags" => Value::Array(
                v.split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .map(|x| Value::String(x.into()))
                    .collect(),
            ),
            "skill" | "level" | "tag" | "from_tag" | "to_tag" | "employee_type" => {
                Value::String(v.into())
            }
            _ => {
                if let Ok(i) = v.parse::<i64>() {
                    Value::from(i)
                } else if let Ok(f) = v.parse::<f64>() {
                    Value::from(f)
                } else {
                    Value::String(v.into())
                }
            }
        };
        m.insert(k.into(), value);
    }
    // Kinds whose list params may be omitted.
    if name == "EmployeeTypeRestriction" {
        m.entry("forbidden_jobs").or_insert(Value::Array(vec![]));
        m.entry("forbidden_tags").or_insert(Value::Array(vec![]));
    }
    serde_json::from_value(Value::Object(m)).map_err(|e| format!("{type_id} params: {e}"))
}

pub fn filter_text(f: &Filter) -> String {
    let mut p = Vec::new();
    if let Some(r) = &f.role {
        p.push(format!("role={r}"));
    }
    if let Some(s) = &f.skill {
        p.push(format!("skill={}:{}", s.skill, s.level));
    }
    if let Some(t) = &f.tag {
        p.push(format!("tag={t}"));
    }
    if let Some(l) = &f.level {
        p.push(format!("level={l}"));
    }
    p.join(";")
}

pub fn parse_filter(s: &str) -> Result<Filter, String> {
    let mut f = Filter::default();
    for pair in list(s) {
        let (k, v) = pair
            .split_once('=')
            .ok_or_else(|| format!("filter `{pair}` should be key=value"))?;
        match k.trim() {
            "role" => f.role = Some(v.trim().into()),
            "skill" => f.skill = Some(skill(v)?),
            "tag" => f.tag = Some(v.trim().into()),
            "level" => f.level = Some(v.trim().into()),
            other => return Err(format!("unknown filter key `{other}`")),
        }
    }
    Ok(f)
}

pub fn scope_parts(s: &Scope) -> (&'static str, String) {
    match s {
        Scope::Organization => ("Organization", String::new()),
        Scope::Facility(x) => ("Facility", x.clone()),
        Scope::Department(x) => ("Department", x.clone()),
        Scope::EmployeeType(x) => ("EmployeeType", x.clone()),
        Scope::Employee(x) => ("Employee", x.clone()),
    }
}

pub fn parse_scope(kind: &str, r: &str) -> Result<Scope, String> {
    let r = r.trim().to_string();
    let need = |r: String| {
        if r.is_empty() {
            Err(format!("scope {kind} needs scope_ref"))
        } else {
            Ok(r)
        }
    };
    Ok(match kind.trim().to_ascii_lowercase().as_str() {
        "organization" | "org" | "" => Scope::Organization,
        "facility" => Scope::Facility(need(r)?),
        "department" | "dept" => Scope::Department(need(r)?),
        "employeetype" | "employee_type" => Scope::EmployeeType(need(r)?),
        "employee" => Scope::Employee(need(r)?),
        other => return Err(format!("unknown scope `{other}`")),
    })
}

pub fn window_text(w: &Window) -> String {
    match w {
        Window::Week => "Week".into(),
        Window::Period => "Period".into(),
        Window::RollingDays(d) => format!("RollingDays:{d}"),
    }
}

/// Export a department document as template sheets.
pub fn doc_to_tables(doc: &DepartmentDoc) -> Vec<Table> {
    let d = &doc.dataset;
    let s = |x: &str| x.to_string();
    let mut out = Vec::new();
    let mut t = Table::new("Department", DEPARTMENT);
    t.push(vec![
        d.department.code.clone(),
        d.department.name.clone(),
        d.department.time_zone.clone(),
        days_text(&d.department.weekend_days),
    ]);
    out.push(t);
    let mut t = Table::new("Holidays", HOLIDAYS);
    for h in &d.holidays {
        t.push(vec![h.to_string(), String::new()]);
    }
    out.push(t);
    let mut t = Table::new("JobRoles", ROLES);
    for r in &d.roles {
        t.push(vec![r.code.clone(), r.name.clone()]);
    }
    out.push(t);
    let mut t = Table::new("JobTitles", TITLES);
    for x in &d.titles {
        t.push(vec![
            x.code.clone(),
            x.name.clone(),
            x.default_role.clone(),
            skills_text(&x.default_skills),
        ]);
    }
    out.push(t);
    let mut t = Table::new("Skills", SKILLS);
    for x in &d.skills {
        t.push(vec![
            x.code.clone(),
            x.name.clone(),
            x.max_level.to_string(),
        ]);
    }
    out.push(t);
    let mut t = Table::new("Credentials", CREDENTIALS);
    for x in &d.credentials {
        t.push(vec![x.code.clone(), x.name.clone(), b(x.expires)]);
    }
    out.push(t);
    let mut emp = Table::new("Employees", EMPLOYEES);
    let mut sk = Table::new("EmployeeSkills", EMP_SKILLS);
    let mut cr = Table::new("EmployeeCredentials", EMP_CREDS);
    let mut lv = Table::new("Leave", LEAVE);
    let mut pf = Table::new("Preferences", PREFERENCES);
    for e in &d.employees {
        emp.push(vec![
            e.number.clone(),
            e.name.clone(),
            e.home_department.clone(),
            e.job_title.clone().unwrap_or_default(),
            e.primary_role.clone(),
            join(&e.secondary_roles),
            e.employee_type.clone(),
            num(e.fte as f64),
            e.level.clone(),
            e.seniority_date.map(|x| x.to_string()).unwrap_or_default(),
            join(&e.float_departments),
            days_text(&e.unavailable_days),
            b(e.active),
        ]);
        for x in &e.skills {
            sk.push(vec![
                e.number.clone(),
                x.skill.clone(),
                x.level.to_string(),
                String::new(),
            ]);
        }
        for x in &e.removed_skills {
            sk.push(vec![e.number.clone(), x.clone(), String::new(), s("TRUE")]);
        }
        for x in &e.credentials {
            cr.push(vec![
                e.number.clone(),
                x.code.clone(),
                x.valid_from.to_string(),
                x.valid_to.map(|v| v.to_string()).unwrap_or_default(),
            ]);
        }
        for x in &e.leave {
            lv.push(vec![
                e.number.clone(),
                x.start.to_string(),
                x.end.to_string(),
                x.category.clone(),
                s(if x.approved { "Approved" } else { "Pending" }),
            ]);
        }
        for p in &e.preferences {
            let (k, target) = match &p.kind {
                PreferenceKind::PreferShift { template } => ("PreferShift", template.clone()),
                PreferenceKind::AvoidShift { template } => ("AvoidShift", template.clone()),
                PreferenceKind::DayOff { date } => ("DayOff", date.to_string()),
            };
            pf.push(vec![e.number.clone(), s(k), target, p.weight.to_string()]);
        }
    }
    out.push(emp);
    out.push(sk);
    out.push(cr);
    let mut t = Table::new("ShiftTemplates", TEMPLATES);
    for x in &d.templates {
        t.push(vec![
            x.code.clone(),
            x.name.clone(),
            x.start.format("%H:%M").to_string(),
            hhmm(x.duration_minutes),
            hhmm(x.paid_minutes),
            days_text(&x.days),
            join(&x.tags),
        ]);
    }
    out.push(t);
    let mut t = Table::new("Jobs", JOBS);
    for j in &d.jobs {
        t.push(vec![
            j.code.clone(),
            j.name.clone(),
            join(&j.templates),
            days_text(&j.days),
            join(&j.allowed_roles),
            skills_text(&j.skills_all),
            any_groups_text(&j.skills_any),
            skills_text(&j.skills_preferred),
            join(&j.credentials),
            j.effort_pct.to_string(),
            j.min_slots.to_string(),
            j.target_slots.to_string(),
            format!("{:?}", j.priority),
            b(j.combinable),
        ]);
    }
    out.push(t);
    out.push(lv);
    out.push(pf);
    let mut t = Table::new("Rules", RULES);
    for r in &doc.rules {
        let (scope, sref) = scope_parts(&r.scope);
        t.push(vec![
            r.id.clone(),
            r.kind.type_id().into(),
            scope.into(),
            sref,
            filter_text(&r.filter),
            format!("{:?}", r.severity),
            r.weight.to_string(),
            params_text(&r.kind),
            b(r.mandatory),
            r.effective_from.map(|x| x.to_string()).unwrap_or_default(),
            r.effective_to.map(|x| x.to_string()).unwrap_or_default(),
            b(r.enabled),
        ]);
    }
    out.push(t);
    out
}

/// Blank template: the sample department exported, so every column has a synthetic example.
pub fn template_doc() -> DepartmentDoc {
    let mut d = scheduler_core::sample::sample_dataset();
    d.employees.truncate(4);
    let rules = scheduler_rules::sample::sample_rules(&d.department.code)
        .into_iter()
        .take(6)
        .collect();
    DepartmentDoc {
        dataset: d,
        rules,
        history: Vec::new(),
    }
}

#[allow(dead_code)]
pub(crate) fn rule_from_row(t: &Table, row: &[String]) -> Result<Rule, String> {
    let kind = parse_kind(t.get(row, "type"), t.get(row, "params"))?;
    let severity = match t.get(row, "severity").to_ascii_lowercase().as_str() {
        "hard" => scheduler_rules::Severity::Hard,
        "soft" | "" => scheduler_rules::Severity::Soft,
        other => return Err(format!("severity `{other}` should be Hard or Soft")),
    };
    let weight = if t.get(row, "weight").is_empty() {
        if severity == scheduler_rules::Severity::Hard {
            100
        } else {
            50
        }
    } else {
        crate::text::num::<u8>(t.get(row, "weight"), "weight")?
    };
    Ok(Rule {
        id: t.get(row, "rule_id").to_string(),
        kind,
        scope: parse_scope(t.get(row, "scope"), t.get(row, "scope_ref"))?,
        filter: parse_filter(t.get(row, "filter"))?,
        severity,
        weight,
        mandatory: boolean(t.get(row, "mandatory"), false)?,
        enabled: boolean(t.get(row, "enabled"), true)?,
        effective_from: opt_date(t.get(row, "effective_from"))?,
        effective_to: opt_date(t.get(row, "effective_to"))?,
    })
}
