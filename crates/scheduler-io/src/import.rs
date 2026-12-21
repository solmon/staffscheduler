//! Excel/CSV import (spec 05 § Import process): parse → validate → preview → (caller commits).
//! All-or-nothing (FR-IMP-001): `result` is `None` whenever there is any error.

use crate::doc::DepartmentDoc;
use crate::sheets::{self, rule_from_row, SHEETS};
use crate::table::Table;
use crate::text::*;
use crate::{xlsx, IoError};
use chrono::{NaiveDate, NaiveTime};
use scheduler_core::*;
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct ImportOptions {
    /// Sheets where records missing from the file are deactivated (Employees) or disabled (Rules).
    pub deactivate_missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct ImportIssue {
    pub sheet: String,
    /// Spreadsheet row number (header = 1).
    pub row: Option<u32>,
    pub column: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub enum ChangeKind {
    Added,
    Updated,
    Deactivated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct RecordChange {
    pub key: String,
    pub kind: ChangeKind,
    /// Changed field names (updates only).
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct SheetSummary {
    pub sheet: String,
    pub added: u32,
    pub updated: u32,
    pub unchanged: u32,
    pub deactivated: u32,
    /// First 500 changes for the preview (FR-IMP-004).
    pub changes: Vec<RecordChange>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct ImportPreview {
    pub sheets: Vec<SheetSummary>,
    pub errors: Vec<ImportIssue>,
    pub warnings: Vec<ImportIssue>,
    /// Merged document, only when there are no errors.
    pub result: Option<DepartmentDoc>,
}

const MAX_CHANGES: usize = 500;

fn changed<T: Serialize>(a: &T, b: &T) -> Vec<String> {
    let (Ok(serde_json::Value::Object(x)), Ok(serde_json::Value::Object(y))) =
        (serde_json::to_value(a), serde_json::to_value(b))
    else {
        return vec![];
    };
    x.iter()
        .filter(|(k, v)| y.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .collect()
}

impl SheetSummary {
    fn record<T: Serialize>(&mut self, key: &str, before: Option<&T>, after: &T) {
        let change = match before {
            None => {
                self.added += 1;
                Some(RecordChange {
                    key: key.into(),
                    kind: ChangeKind::Added,
                    fields: vec![],
                })
            }
            Some(b) => {
                let fields = changed(b, after);
                if fields.is_empty() {
                    self.unchanged += 1;
                    None
                } else {
                    self.updated += 1;
                    Some(RecordChange {
                        key: key.into(),
                        kind: ChangeKind::Updated,
                        fields,
                    })
                }
            }
        };
        if let Some(c) = change {
            if self.changes.len() < MAX_CHANGES {
                self.changes.push(c);
            }
        }
    }
}

struct Ctx {
    errors: Vec<ImportIssue>,
    warnings: Vec<ImportIssue>,
}

impl Ctx {
    fn err(&mut self, sheet: &str, row: Option<usize>, column: Option<&str>, message: String) {
        self.errors.push(ImportIssue {
            sheet: sheet.into(),
            row: row.map(|r| r as u32 + 2),
            column: column.map(String::from),
            message,
        });
    }
}

/// Reads an optional column: `Some(text)` only when the column exists (partial updates keep
/// existing values for absent columns).
fn opt<'a>(t: &'a Table, row: &'a [String], col: &str) -> Option<&'a str> {
    t.col(col)
        .map(|c| row.get(c).map(|s| s.trim()).unwrap_or(""))
}

macro_rules! try_cell {
    ($cx:expr, $t:expr, $r:expr, $col:expr, $e:expr) => {
        match $e {
            Ok(v) => v,
            Err(m) => {
                $cx.err(&$t.name, Some($r), Some($col), m);
                continue;
            }
        }
    };
}

/// Import a workbook (`.xlsx`, `.xls`, `.ods`) into `base`.
pub fn import_workbook(
    bytes: &[u8],
    base: &DepartmentDoc,
    opts: &ImportOptions,
) -> Result<ImportPreview, IoError> {
    Ok(import_tables(&xlsx::read_workbook(bytes)?, base, opts))
}

/// Import parsed tables into `base` (CSV callers name the table after the target sheet).
pub fn import_tables(
    tables: &[Table],
    base: &DepartmentDoc,
    opts: &ImportOptions,
) -> ImportPreview {
    let mut cx = Ctx {
        errors: vec![],
        warnings: vec![],
    };
    let mut doc = base.clone();
    let mut sheets_out = Vec::new();
    let find = |name: &str| tables.iter().find(|t| t.name.eq_ignore_ascii_case(name));

    for t in tables {
        if t.name.eq_ignore_ascii_case("README") {
            continue;
        }
        let Some((_, cols)) = SHEETS.iter().find(|(n, _)| n.eq_ignore_ascii_case(&t.name)) else {
            cx.warnings.push(ImportIssue {
                sheet: t.name.clone(),
                row: None,
                column: None,
                message: "Unknown sheet; ignored.".into(),
            });
            continue;
        };
        if let Some((r, c)) = t.oversized_cell() {
            cx.err(
                &t.name,
                Some(r),
                t.headers.get(c).map(|s| s.as_str()),
                format!("Cell is longer than {} characters.", crate::MAX_CELL_CHARS),
            );
        }
        for h in &t.headers {
            if !h.trim().is_empty() && !cols.iter().any(|c| c.eq_ignore_ascii_case(h.trim())) {
                cx.warnings.push(ImportIssue {
                    sheet: t.name.clone(),
                    row: None,
                    column: Some(h.clone()),
                    message: "Unknown column; ignored.".into(),
                });
            }
        }
        let key = cols[0];
        if t.col(key).is_none() {
            cx.err(
                &t.name,
                None,
                Some(key),
                format!("Required key column `{key}` is missing."),
            );
        }
        let mut seen = std::collections::HashSet::new();
        let key_cols: &[&str] = match t.name.to_ascii_lowercase().as_str() {
            "employeeskills" => &["employee_number", "skill"],
            "employeecredentials" => &["employee_number", "credential"],
            "leave" => &["employee_number", "start"],
            "preferences" => &["employee_number", "kind", "target"],
            _ => &cols[..1],
        };
        for (r, row) in t.rows.iter().enumerate() {
            let k: Vec<&str> = key_cols.iter().map(|c| t.get(row, c)).collect();
            if k.iter().any(|x| x.is_empty()) {
                cx.err(&t.name, Some(r), Some(key_cols[0]), "Key is empty.".into());
            } else if !seen.insert(k.join("\u{1}").to_ascii_lowercase()) {
                cx.err(
                    &t.name,
                    Some(r),
                    Some(key_cols[0]),
                    format!("Duplicate key `{}`.", k.join(" / ")),
                );
            }
        }
    }

    // --- Department and reference data -------------------------------------------------------
    if let Some(t) = find("Department") {
        let mut s = SheetSummary {
            sheet: t.name.clone(),
            ..Default::default()
        };
        if let Some(row) = t.rows.first() {
            let before = doc.dataset.department.clone();
            let d = &mut doc.dataset.department;
            d.code = t.get(row, "code").to_string();
            if let Some(v) = opt(t, row, "name") {
                d.name = v.into();
            }
            if let Some(v) = opt(t, row, "time_zone").filter(|v| !v.is_empty()) {
                d.time_zone = v.into();
            }
            if let Some(v) = opt(t, row, "weekend_days").filter(|v| !v.is_empty()) {
                match days(v) {
                    Ok(x) => d.weekend_days = x,
                    Err(m) => cx.err(&t.name, Some(0), Some("weekend_days"), m),
                }
            }
            let after = d.clone();
            s.record(&after.code, Some(&before), &after);
        }
        if t.rows.len() > 1 {
            cx.err(
                &t.name,
                Some(1),
                None,
                "Only one department per workbook.".into(),
            );
        }
        sheets_out.push(s);
    }
    if let Some(t) = find("Holidays") {
        let mut s = SheetSummary {
            sheet: t.name.clone(),
            ..Default::default()
        };
        for (r, row) in t.rows.iter().enumerate() {
            let d = try_cell!(cx, t, r, "date", date(t.get(row, "date")));
            if doc.dataset.holidays.contains(&d) {
                s.unchanged += 1
            } else {
                doc.dataset.holidays.push(d);
                s.record(&d.to_string(), None::<&NaiveDate>, &d)
            }
        }
        doc.dataset.holidays.sort();
        sheets_out.push(s);
    }
    macro_rules! simple_sheet {
        ($name:literal, $list:expr, $ty:ty, |$t:ident, $row:ident, $r:ident, $existing:ident| $build:block) => {
            if let Some($t) = find($name) {
                let mut s = SheetSummary {
                    sheet: $t.name.clone(),
                    ..Default::default()
                };
                for ($r, $row) in $t.rows.iter().enumerate() {
                    let code = $t.get($row, "code").to_string();
                    if code.is_empty() {
                        continue;
                    }
                    let idx = $list.iter().position(|x: &$ty| x.code == code);
                    let prev: Option<$ty> = idx.map(|i| $list[i].clone());
                    let $existing: Option<$ty> = prev.clone();
                    let item: $ty = $build;
                    s.record(&code, prev.as_ref(), &item);
                    match idx {
                        Some(i) => $list[i] = item,
                        None => $list.push(item),
                    }
                }
                sheets_out.push(s);
            }
        };
    }
    simple_sheet!("JobRoles", doc.dataset.roles, JobRole, |t, row, _r, ex| {
        JobRole {
            code: t.get(row, "code").into(),
            name: opt(t, row, "name")
                .map(String::from)
                .or(ex.map(|e| e.name))
                .unwrap_or_default(),
        }
    });
    simple_sheet!("Skills", doc.dataset.skills, SkillDef, |t, row, r, ex| {
        let levels = match opt(t, row, "levels").filter(|v| !v.is_empty()) {
            Some(v) => try_cell!(
                cx,
                t,
                r,
                "levels",
                num::<u8>(v, "levels").and_then(|l| if (1..=10).contains(&l) {
                    Ok(l)
                } else {
                    Err("levels must be 1–10".into())
                })
            ),
            None => ex.as_ref().map(|e| e.max_level).unwrap_or(4),
        };
        SkillDef {
            code: t.get(row, "code").into(),
            name: opt(t, row, "name")
                .map(String::from)
                .or(ex.map(|e| e.name))
                .unwrap_or_default(),
            max_level: levels,
        }
    });
    simple_sheet!(
        "Credentials",
        doc.dataset.credentials,
        CredentialDef,
        |t, row, r, ex| {
            let expires = try_cell!(
                cx,
                t,
                r,
                "expires",
                boolean(
                    opt(t, row, "expires").unwrap_or(""),
                    ex.as_ref().map(|e| e.expires).unwrap_or(true)
                )
            );
            CredentialDef {
                code: t.get(row, "code").into(),
                name: opt(t, row, "name")
                    .map(String::from)
                    .or(ex.map(|e| e.name))
                    .unwrap_or_default(),
                expires,
            }
        }
    );
    simple_sheet!(
        "JobTitles",
        doc.dataset.titles,
        JobTitle,
        |t, row, r, ex| {
            let default_skills = match opt(t, row, "default_skills") {
                Some(v) => try_cell!(cx, t, r, "default_skills", skills(v)),
                None => ex
                    .as_ref()
                    .map(|e| e.default_skills.clone())
                    .unwrap_or_default(),
            };
            JobTitle {
                code: t.get(row, "code").into(),
                name: opt(t, row, "name")
                    .map(String::from)
                    .or(ex.as_ref().map(|e| e.name.clone()))
                    .unwrap_or_default(),
                default_role: opt(t, row, "default_role")
                    .map(String::from)
                    .or(ex.map(|e| e.default_role))
                    .unwrap_or_default(),
                default_skills,
            }
        }
    );
    simple_sheet!(
        "ShiftTemplates",
        doc.dataset.templates,
        ShiftTemplate,
        |t, row, r, ex| {
            let mut x = ex.clone().unwrap_or(ShiftTemplate {
                code: t.get(row, "code").into(),
                name: String::new(),
                start: NaiveTime::from_hms_opt(7, 0, 0).expect("valid"),
                duration_minutes: 480,
                paid_minutes: 480,
                days: Day::ALL.to_vec(),
                tags: vec![],
            });
            if let Some(v) = opt(t, row, "name") {
                x.name = v.into();
            }
            if let Some(v) = opt(t, row, "start_time") {
                x.start = try_cell!(cx, t, r, "start_time", time(v));
            }
            if let Some(v) = opt(t, row, "duration_hours") {
                let h: f64 = try_cell!(cx, t, r, "duration_hours", num(v, "duration_hours"));
                if !(0.25..=24.0).contains(&h) {
                    cx.err(
                        &t.name,
                        Some(r),
                        Some("duration_hours"),
                        "duration must be 0.25–24 h".into(),
                    );
                    continue;
                }
                x.duration_minutes = (h * 60.0).round() as u32;
            }
            match opt(t, row, "paid_hours") {
                Some(v) if !v.is_empty() => {
                    let h: f64 = try_cell!(cx, t, r, "paid_hours", num(v, "paid_hours"));
                    x.paid_minutes = (h * 60.0).round() as u32;
                }
                _ if ex.is_none() => x.paid_minutes = x.duration_minutes,
                _ => {}
            }
            if x.paid_minutes > x.duration_minutes {
                cx.err(
                    &t.name,
                    Some(r),
                    Some("paid_hours"),
                    "paid hours exceed duration".into(),
                );
            }
            if let Some(v) = opt(t, row, "days_of_week").filter(|v| !v.is_empty()) {
                x.days = try_cell!(cx, t, r, "days_of_week", days(v));
            }
            if let Some(v) = opt(t, row, "tags") {
                x.tags = list(v);
            }
            x
        }
    );
    simple_sheet!("Jobs", doc.dataset.jobs, Job, |t, row, r, ex| {
        let mut j = ex.clone().unwrap_or(Job {
            code: t.get(row, "code").into(),
            name: String::new(),
            templates: vec![],
            days: vec![],
            allowed_roles: vec![],
            skills_all: vec![],
            skills_any: vec![],
            skills_preferred: vec![],
            credentials: vec![],
            effort_pct: 100,
            min_slots: 1,
            target_slots: 1,
            priority: Priority::Standard,
            combinable: false,
        });
        if let Some(v) = opt(t, row, "name") {
            j.name = v.into();
        }
        if let Some(v) = opt(t, row, "shift_templates") {
            j.templates = list(v);
        }
        if let Some(v) = opt(t, row, "days_of_week") {
            j.days = if v.is_empty() {
                vec![]
            } else {
                try_cell!(cx, t, r, "days_of_week", days(v))
            };
        }
        if let Some(v) = opt(t, row, "allowed_roles") {
            j.allowed_roles = list(v);
        }
        if let Some(v) = opt(t, row, "skills_all") {
            j.skills_all = try_cell!(cx, t, r, "skills_all", skills(v));
        }
        if let Some(v) = opt(t, row, "skills_any") {
            j.skills_any = try_cell!(cx, t, r, "skills_any", any_groups(v));
        }
        if let Some(v) = opt(t, row, "skills_preferred") {
            j.skills_preferred = try_cell!(cx, t, r, "skills_preferred", skills(v));
        }
        if let Some(v) = opt(t, row, "credentials") {
            j.credentials = list(v);
        }
        if let Some(v) = opt(t, row, "effort_pct").filter(|v| !v.is_empty()) {
            j.effort_pct = try_cell!(
                cx,
                t,
                r,
                "effort_pct",
                num::<u8>(v, "effort_pct").and_then(|e| if [25, 50, 75, 100].contains(&e) {
                    Ok(e)
                } else {
                    Err("effort_pct must be 25, 50, 75 or 100".into())
                })
            );
        }
        if let Some(v) = opt(t, row, "min_slots").filter(|v| !v.is_empty()) {
            j.min_slots = try_cell!(cx, t, r, "min_slots", num(v, "min_slots"));
        }
        if let Some(v) = opt(t, row, "target_slots").filter(|v| !v.is_empty()) {
            j.target_slots = try_cell!(cx, t, r, "target_slots", num(v, "target_slots"));
        } else if ex.is_none() {
            j.target_slots = j.min_slots;
        }
        if j.target_slots < j.min_slots {
            cx.err(
                &t.name,
                Some(r),
                Some("target_slots"),
                "target_slots is below min_slots".into(),
            );
        }
        if let Some(v) = opt(t, row, "priority").filter(|v| !v.is_empty()) {
            j.priority = match v.to_ascii_lowercase().as_str() {
                "critical" => Priority::Critical,
                "standard" => Priority::Standard,
                "optional" => Priority::Optional,
                _ => {
                    cx.err(
                        &t.name,
                        Some(r),
                        Some("priority"),
                        format!("priority `{v}` should be Critical, Standard or Optional"),
                    );
                    continue;
                }
            };
        }
        if let Some(v) = opt(t, row, "combinable") {
            j.combinable = try_cell!(cx, t, r, "combinable", boolean(v, false));
        }
        j
    });

    // --- Employees ---------------------------------------------------------------------------
    if let Some(t) = find("Employees") {
        let mut s = SheetSummary {
            sheet: t.name.clone(),
            ..Default::default()
        };
        let mut next_id = doc
            .dataset
            .employees
            .iter()
            .map(|e| e.id.0 + 1)
            .max()
            .unwrap_or(1);
        let mut in_file = std::collections::HashSet::new();
        for (r, row) in t.rows.iter().enumerate() {
            let number = t.get(row, "employee_number").to_string();
            if number.is_empty() {
                continue;
            }
            in_file.insert(number.clone());
            let idx = doc
                .dataset
                .employees
                .iter()
                .position(|e| e.number == number);
            let before = idx.map(|i| doc.dataset.employees[i].clone());
            let mut e = before.clone().unwrap_or_else(|| {
                let id = EmployeeId(next_id);
                next_id += 1;
                Employee {
                    id,
                    number: number.clone(),
                    name: String::new(),
                    home_department: doc.dataset.department.code.clone(),
                    job_title: None,
                    primary_role: String::new(),
                    secondary_roles: vec![],
                    employee_type: "FT".into(),
                    fte: 1.0,
                    level: "Staff".into(),
                    skills: vec![],
                    removed_skills: vec![],
                    credentials: vec![],
                    leave: vec![],
                    unavailable_days: vec![],
                    preferences: vec![],
                    float_departments: vec![],
                    seniority_date: None,
                    active: true,
                }
            });
            if let Some(v) = opt(t, row, "display_name") {
                e.name = v.into();
            }
            if let Some(v) = opt(t, row, "home_department").filter(|v| !v.is_empty()) {
                e.home_department = v.into();
            }
            if let Some(v) = opt(t, row, "job_title") {
                e.job_title = (!v.is_empty()).then(|| v.to_string());
            }
            if let Some(v) = opt(t, row, "primary_role") {
                e.primary_role = v.into();
            }
            if let Some(v) = opt(t, row, "secondary_roles") {
                e.secondary_roles = list(v);
            }
            if let Some(v) = opt(t, row, "employee_type").filter(|v| !v.is_empty()) {
                e.employee_type = v.into();
            }
            if let Some(v) = opt(t, row, "fte").filter(|v| !v.is_empty()) {
                e.fte = try_cell!(
                    cx,
                    t,
                    r,
                    "fte",
                    num::<f32>(v, "fte").and_then(|f| if (0.0..=1.0).contains(&f) {
                        Ok(f)
                    } else {
                        Err("fte must be 0–1".into())
                    })
                );
            }
            if let Some(v) = opt(t, row, "level").filter(|v| !v.is_empty()) {
                e.level = v.into();
            }
            if let Some(v) = opt(t, row, "seniority_date") {
                e.seniority_date = try_cell!(cx, t, r, "seniority_date", opt_date(v));
            }
            if let Some(v) = opt(t, row, "float_departments") {
                e.float_departments = list(v);
            }
            if let Some(v) = opt(t, row, "unavailable_days") {
                e.unavailable_days = if v.is_empty() {
                    vec![]
                } else {
                    try_cell!(cx, t, r, "unavailable_days", days(v))
                };
            }
            if let Some(v) = opt(t, row, "active") {
                e.active = try_cell!(cx, t, r, "active", boolean(v, true));
            }
            if e.primary_role.is_empty() && e.job_title.is_none() {
                cx.err(
                    &t.name,
                    Some(r),
                    Some("primary_role"),
                    "primary_role or job_title is required".into(),
                );
            }
            s.record(&number, before.as_ref(), &e);
            match idx {
                Some(i) => doc.dataset.employees[i] = e,
                None => doc.dataset.employees.push(e),
            }
        }
        if opts
            .deactivate_missing
            .iter()
            .any(|x| x.eq_ignore_ascii_case("Employees"))
        {
            for e in doc
                .dataset
                .employees
                .iter_mut()
                .filter(|e| e.active && !in_file.contains(&e.number))
            {
                e.active = false;
                s.deactivated += 1;
                if s.changes.len() < MAX_CHANGES {
                    s.changes.push(RecordChange {
                        key: e.number.clone(),
                        kind: ChangeKind::Deactivated,
                        fields: vec!["active".into()],
                    });
                }
            }
        }
        sheets_out.push(s);
    }

    // --- Employee child sheets ---------------------------------------------------------------
    let emp_idx =
        |doc: &DepartmentDoc, n: &str| doc.dataset.employees.iter().position(|e| e.number == n);
    macro_rules! child_sheet {
        ($name:literal, |$t:ident, $row:ident, $r:ident, $e:ident, $s:ident| $body:block) => {
            if let Some($t) = find($name) {
                let mut $s = SheetSummary {
                    sheet: $t.name.clone(),
                    ..Default::default()
                };
                for ($r, $row) in $t.rows.iter().enumerate() {
                    let n = $t.get($row, "employee_number");
                    let Some(i) = emp_idx(&doc, n) else {
                        cx.err(
                            &$t.name,
                            Some($r),
                            Some("employee_number"),
                            format!("Unknown employee `{n}`."),
                        );
                        continue;
                    };
                    let $e = &mut doc.dataset.employees[i];
                    $body
                }
                sheets_out.push($s);
            }
        };
    }
    child_sheet!("EmployeeSkills", |t, row, r, e, s| {
        let code = t.get(row, "skill").to_string();
        let key = format!("{} / {code}", e.number);
        if try_cell!(cx, t, r, "remove", boolean(t.get(row, "remove"), false)) {
            let before = e.skills.len();
            e.skills.retain(|x| x.skill != code);
            if !e.removed_skills.contains(&code) {
                e.removed_skills.push(code.clone());
            }
            if before != e.skills.len() {
                s.updated += 1
            } else {
                s.unchanged += 1
            }
            continue;
        }
        let level: u8 = try_cell!(cx, t, r, "level", num(t.get(row, "level"), "level"));
        e.removed_skills.retain(|x| x != &code);
        let new = SkillLevel {
            skill: code.clone(),
            level,
        };
        match e.skills.iter().position(|x| x.skill == code) {
            Some(p) => {
                let old = e.skills[p].clone();
                s.record(&key, Some(&old), &new);
                e.skills[p] = new;
            }
            None => {
                s.record(&key, None, &new);
                e.skills.push(new);
            }
        }
    });
    child_sheet!("EmployeeCredentials", |t, row, r, e, s| {
        let code = t.get(row, "credential").to_string();
        let new = CredentialHold {
            code: code.clone(),
            valid_from: try_cell!(cx, t, r, "valid_from", date(t.get(row, "valid_from"))),
            valid_to: try_cell!(cx, t, r, "valid_to", opt_date(t.get(row, "valid_to"))),
        };
        let key = format!("{} / {code}", e.number);
        match e.credentials.iter().position(|x| x.code == code) {
            Some(p) => {
                let old = e.credentials[p].clone();
                s.record(&key, Some(&old), &new);
                e.credentials[p] = new;
            }
            None => {
                s.record(&key, None, &new);
                e.credentials.push(new);
            }
        }
    });
    child_sheet!("Leave", |t, row, r, e, s| {
        let start = try_cell!(cx, t, r, "start", date(t.get(row, "start")));
        let end = try_cell!(cx, t, r, "end", date(t.get(row, "end")));
        if end < start {
            cx.err(&t.name, Some(r), Some("end"), "end is before start".into());
            continue;
        }
        let approved = match t.get(row, "status").to_ascii_lowercase().as_str() {
            "" | "approved" => true,
            "pending" | "requested" => false,
            other => {
                cx.err(
                    &t.name,
                    Some(r),
                    Some("status"),
                    format!("status `{other}` should be Approved or Pending"),
                );
                continue;
            }
        };
        let new = Leave {
            start,
            end,
            category: if t.get(row, "category").is_empty() {
                "Leave".into()
            } else {
                t.get(row, "category").into()
            },
            approved,
        };
        let key = format!("{} / {start}", e.number);
        match e.leave.iter().position(|x| x.start == start) {
            Some(p) => {
                let old = e.leave[p].clone();
                s.record(&key, Some(&old), &new);
                e.leave[p] = new;
            }
            None => {
                s.record(&key, None, &new);
                e.leave.push(new);
            }
        }
    });
    child_sheet!("Preferences", |t, row, r, e, s| {
        let target = t.get(row, "target");
        let kind = match t.get(row, "kind").to_ascii_lowercase().as_str() {
            "prefershift" => PreferenceKind::PreferShift {
                template: target.into(),
            },
            "avoidshift" => PreferenceKind::AvoidShift {
                template: target.into(),
            },
            "dayoff" => PreferenceKind::DayOff {
                date: try_cell!(cx, t, r, "target", date(target)),
            },
            other => {
                cx.err(
                    &t.name,
                    Some(r),
                    Some("kind"),
                    format!("kind `{other}` should be PreferShift, AvoidShift or DayOff"),
                );
                continue;
            }
        };
        let weight: u8 = if t.get(row, "weight").is_empty() {
            50
        } else {
            try_cell!(cx, t, r, "weight", num(t.get(row, "weight"), "weight"))
        };
        let new = Preference {
            kind: kind.clone(),
            weight: weight.clamp(1, 100),
        };
        let key = format!("{} / {} / {target}", e.number, t.get(row, "kind"));
        match e.preferences.iter().position(|x| x.kind == kind) {
            Some(p) => {
                let old = e.preferences[p].clone();
                s.record(&key, Some(&old), &new);
                e.preferences[p] = new;
            }
            None => {
                s.record(&key, None, &new);
                e.preferences.push(new);
            }
        }
    });

    // --- Rules -------------------------------------------------------------------------------
    if let Some(t) = find("Rules") {
        let mut s = SheetSummary {
            sheet: t.name.clone(),
            ..Default::default()
        };
        let mut in_file = std::collections::HashSet::new();
        for (r, row) in t.rows.iter().enumerate() {
            let rule = try_cell!(cx, t, r, "params", rule_from_row(t, row));
            in_file.insert(rule.id.clone());
            if let Err(e) = rule.validate() {
                cx.err(
                    &t.name,
                    Some(r),
                    Some("params"),
                    format!("{}: {e}", rule.id),
                );
                continue;
            }
            let idx = doc.rules.iter().position(|x| x.id == rule.id);
            s.record(&rule.id, idx.map(|i| &doc.rules[i]), &rule);
            match idx {
                Some(i) => doc.rules[i] = rule,
                None => doc.rules.push(rule),
            }
        }
        if opts
            .deactivate_missing
            .iter()
            .any(|x| x.eq_ignore_ascii_case("Rules"))
        {
            for x in doc
                .rules
                .iter_mut()
                .filter(|x| x.enabled && !in_file.contains(&x.id))
            {
                x.enabled = false;
                s.deactivated += 1;
            }
        }
        sheets_out.push(s);
    }

    validate_references(&doc, &mut cx);
    let result = cx.errors.is_empty().then_some(doc);
    ImportPreview {
        sheets: sheets_out,
        errors: cx.errors,
        warnings: cx.warnings,
        result,
    }
}

/// Cross-sheet references and domain invariants (FR-IMP-002) on the merged document.
pub fn validate_references(doc: &DepartmentDoc, cx_out: &mut impl IssueSink) {
    let d = &doc.dataset;
    let role_ok = |r: &str| d.roles.is_empty() || d.roles.iter().any(|x| x.code == r);
    let skill_ok = |s: &SkillLevel| -> Result<(), String> {
        match d.skills.iter().find(|x| x.code == s.skill) {
            None if d.skills.is_empty() => Ok(()),
            None => Err(format!("unknown skill `{}`", s.skill)),
            Some(def) if s.level == 0 || s.level > def.max_level => Err(format!(
                "{} level {} is outside 1–{}",
                s.skill, s.level, def.max_level
            )),
            Some(_) => Ok(()),
        }
    };
    let cred_ok = |c: &str| d.credentials.is_empty() || d.credentials.iter().any(|x| x.code == c);
    for t in &d.titles {
        if !role_ok(&t.default_role) {
            cx_out.issue(
                "JobTitles",
                &t.code,
                format!("unknown role `{}`", t.default_role),
            );
        }
        for s in &t.default_skills {
            if let Err(m) = skill_ok(s) {
                cx_out.issue("JobTitles", &t.code, m);
            }
        }
    }
    for e in &d.employees {
        if !e.primary_role.is_empty() && !role_ok(&e.primary_role) {
            cx_out.issue(
                "Employees",
                &e.number,
                format!("unknown role `{}`", e.primary_role),
            );
        }
        for r in &e.secondary_roles {
            if !role_ok(r) {
                cx_out.issue("Employees", &e.number, format!("unknown role `{r}`"));
            }
        }
        if let Some(t) = &e.job_title {
            if !d.titles.iter().any(|x| &x.code == t) {
                cx_out.issue("Employees", &e.number, format!("unknown job title `{t}`"));
            }
        }
        for s in &e.skills {
            if let Err(m) = skill_ok(s) {
                cx_out.issue("EmployeeSkills", &e.number, m);
            }
        }
        for c in &e.credentials {
            if !cred_ok(&c.code) {
                cx_out.issue(
                    "EmployeeCredentials",
                    &e.number,
                    format!("unknown credential `{}`", c.code),
                );
            }
        }
    }
    for j in &d.jobs {
        for t in &j.templates {
            if !d.templates.iter().any(|x| &x.code == t) {
                cx_out.issue("Jobs", &j.code, format!("unknown shift template `{t}`"));
            }
        }
        if j.templates.is_empty() {
            cx_out.issue("Jobs", &j.code, "needs at least one shift template".into());
        }
        if j.allowed_roles.is_empty() {
            cx_out.issue("Jobs", &j.code, "needs at least one allowed role".into());
        }
        for r in &j.allowed_roles {
            if !role_ok(r) {
                cx_out.issue("Jobs", &j.code, format!("unknown role `{r}`"));
            }
        }
        for s in j
            .skills_all
            .iter()
            .chain(j.skills_preferred.iter())
            .chain(j.skills_any.iter().flatten())
        {
            if let Err(m) = skill_ok(s) {
                cx_out.issue("Jobs", &j.code, m);
            }
        }
        for c in &j.credentials {
            if !cred_ok(c) {
                cx_out.issue("Jobs", &j.code, format!("unknown credential `{c}`"));
            }
        }
    }
    let probe = Period {
        start: NaiveDate::from_ymd_opt(2027, 1, 4).expect("valid"),
        end: NaiveDate::from_ymd_opt(2027, 1, 4).expect("valid"),
    };
    if let Err(e) = expand_shifts(d, &probe) {
        cx_out.issue("Department", &d.department.code, e.to_string());
    }
    for i in scheduler_rules::validate_rules(&doc.rules, d, probe.start)
        .into_iter()
        .filter(|i| i.blocking)
    {
        cx_out.issue("Rules", &i.rule_ids.join(", "), i.message);
    }
}

/// Receiver for reference-validation issues (keyed by record, not row).
pub trait IssueSink {
    fn issue(&mut self, sheet: &str, key: &str, message: String);
}

impl IssueSink for Ctx {
    fn issue(&mut self, sheet: &str, key: &str, message: String) {
        self.errors.push(ImportIssue {
            sheet: sheet.into(),
            row: None,
            column: None,
            message: format!("{key}: {message}"),
        });
    }
}

impl IssueSink for Vec<ImportIssue> {
    fn issue(&mut self, sheet: &str, key: &str, message: String) {
        self.push(ImportIssue {
            sheet: sheet.into(),
            row: None,
            column: None,
            message: format!("{key}: {message}"),
        });
    }
}

/// Template workbook with README and synthetic example rows.
pub fn template_xlsx() -> Result<Vec<u8>, IoError> {
    xlsx::write_workbook(
        &sheets::doc_to_tables(&sheets::template_doc()),
        sheets::README,
    )
}

/// Full department export in the same template format (round-trips through import).
pub fn department_xlsx(doc: &DepartmentDoc) -> Result<Vec<u8>, IoError> {
    xlsx::write_workbook(&sheets::doc_to_tables(doc), sheets::README)
}
