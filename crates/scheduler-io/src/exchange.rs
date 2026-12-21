//! Exchange files between workspaces (spec 05 § Exchange files): versioned JSON envelopes with a
//! SHA-256 over the canonical payload. Leave categories never travel (FR-XCH-003).

use crate::doc::DepartmentDoc;
use chrono::NaiveDate;
use scheduler_core::{CredentialHold, Leave, Schedule, SkillLevel};
use scheduler_rules::Rule;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[cfg(feature = "wasm")]
use tsify::Tsify;

pub const FORMAT_VERSION: u32 = 1;
pub const LEND: &str = "staffscheduler.lend";
pub const COMMIT: &str = "staffscheduler.commit";
pub const RULES: &str = "staffscheduler.rules";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Party {
    pub workspace_id: Option<String>,
    pub department: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Envelope {
    pub format: String,
    pub format_version: u32,
    /// Host-generated UUID.
    pub file_id: String,
    pub created_at: String,
    pub source: Party,
    pub target: Option<Party>,
    #[cfg_attr(feature = "wasm", tsify(type = "unknown"))]
    pub payload: Value,
    pub sha256: String,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ExchangeError {
    #[error("not a valid exchange file: {0}")]
    Malformed(String),
    #[error("expected a {expected} file, got {found}")]
    WrongFormat { expected: String, found: String },
    #[error("file format version {0} is not supported")]
    Version(u32),
    #[error("checksum mismatch: the file was changed or damaged")]
    Checksum,
    #[error("this file is for department {0}")]
    WrongTarget(String),
    #[error("this file was already applied")]
    AlreadyApplied,
}

/// Canonical JSON: object keys sorted recursively, no whitespace.
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let inner: Vec<String> = keys
                .iter()
                .map(|k| format!("{}:{}", Value::String((*k).clone()), canonical(&m[*k])))
                .collect();
            format!("{{{}}}", inner.join(","))
        }
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(canonical).collect::<Vec<_>>().join(",")
        ),
        other => other.to_string(),
    }
}

fn digest(v: &Value) -> String {
    Sha256::digest(canonical(v).as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn seal<T: Serialize>(
    format: &str,
    payload: &T,
    file_id: &str,
    created_at: &str,
    source: Party,
    target: Option<Party>,
) -> Envelope {
    let payload = serde_json::to_value(payload).expect("payload serializes");
    let sha256 = digest(&payload);
    Envelope {
        format: format.into(),
        format_version: FORMAT_VERSION,
        file_id: file_id.into(),
        created_at: created_at.into(),
        source,
        target,
        payload,
        sha256,
    }
}

/// Parse and verify an envelope (FR-XCH-001).
pub fn open<T: DeserializeOwned>(
    bytes: &[u8],
    expected: &str,
    local_department: &str,
    applied: &[String],
) -> Result<(Envelope, T), ExchangeError> {
    if bytes.len() > crate::MAX_FILE_BYTES {
        return Err(ExchangeError::Malformed("file too large".into()));
    }
    let env: Envelope =
        serde_json::from_slice(bytes).map_err(|e| ExchangeError::Malformed(e.to_string()))?;
    if env.format != expected {
        return Err(ExchangeError::WrongFormat {
            expected: expected.into(),
            found: env.format,
        });
    }
    if env.format_version != FORMAT_VERSION {
        return Err(ExchangeError::Version(env.format_version));
    }
    if digest(&env.payload) != env.sha256 {
        return Err(ExchangeError::Checksum);
    }
    if let Some(t) = &env.target {
        if t.department != local_department {
            return Err(ExchangeError::WrongTarget(t.department.clone()));
        }
    }
    if applied.contains(&env.file_id) {
        return Err(ExchangeError::AlreadyApplied);
    }
    let payload = serde_json::from_value(env.payload.clone())
        .map_err(|e| ExchangeError::Malformed(e.to_string()))?;
    Ok((env, payload))
}

/// A person lent to another department (data-minimized, FR-XCH-003).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct LendPayload {
    pub loan_id: String,
    pub employee_number: String,
    pub display_name: String,
    pub primary_role: String,
    pub secondary_roles: Vec<String>,
    pub employee_type: String,
    pub level: String,
    pub skills: Vec<SkillLevel>,
    pub credentials: Vec<CredentialHold>,
    #[cfg_attr(feature = "wasm", tsify(type = "string"))]
    pub window_start: NaiveDate,
    #[cfg_attr(feature = "wasm", tsify(type = "string"))]
    pub window_end: NaiveDate,
    pub max_hours: f32,
    pub allowed_tags: Vec<String>,
    /// Blocked days inside the window, without categories.
    #[cfg_attr(feature = "wasm", tsify(type = "string[]"))]
    pub unavailable: Vec<NaiveDate>,
    /// Home rules that travel with the person (e.g. max hours, rest), re-scoped to the employee.
    pub rules: Vec<Rule>,
}

pub fn lend_payload(
    doc: &DepartmentDoc,
    employee_number: &str,
    loan_id: &str,
    start: NaiveDate,
    end: NaiveDate,
    max_hours: f32,
    allowed_tags: Vec<String>,
) -> Option<LendPayload> {
    let d = &doc.dataset;
    let e = d.employees.iter().find(|e| e.number == employee_number)?;
    let mut resolved = d.clone();
    resolved.resolve_titles();
    let e_res = resolved
        .employees
        .iter()
        .find(|x| x.number == employee_number)?;
    let travelling: Vec<Rule> =
        scheduler_rules::effective_rules(&doc.rules, e_res, &resolved, start)
            .into_iter()
            .map(|i| doc.rules[i].clone())
            .filter(|r| {
                matches!(
                    r.kind.category(),
                    scheduler_rules::Category::Rest | scheduler_rules::Category::Workload
                ) && r.severity == scheduler_rules::Severity::Hard
            })
            .map(|mut r| {
                r.id = format!("LEND-{}-{}", employee_number, r.id);
                r.scope = scheduler_rules::Scope::Employee(employee_number.into());
                r.mandatory = false;
                r
            })
            .collect();
    let unavailable = start
        .iter_days()
        .take_while(|x| *x <= end)
        .filter(|x| e.leave.iter().any(|l| l.approved && l.covers(*x)))
        .collect();
    Some(LendPayload {
        loan_id: loan_id.into(),
        employee_number: e.number.clone(),
        display_name: e.name.clone(),
        primary_role: e_res.primary_role.clone(),
        secondary_roles: e.secondary_roles.clone(),
        employee_type: e.employee_type.clone(),
        level: e.level.clone(),
        skills: e_res.skills.clone(),
        credentials: e.credentials.clone(),
        window_start: start,
        window_end: end,
        max_hours,
        allowed_tags,
        unavailable,
        rules: travelling,
    })
}

/// Add or refresh a borrowed employee (FR-XCH-005: newer file for the same loan replaces).
pub fn apply_lend(doc: &mut DepartmentDoc, home_department: &str, p: &LendPayload) {
    let dept = doc.dataset.department.code.clone();
    let next_id = doc
        .dataset
        .employees
        .iter()
        .map(|e| e.id.0 + 1)
        .max()
        .unwrap_or(1);
    let leave: Vec<Leave> = {
        // Outside the window the person is unavailable; inside, only the blocked days.
        let mut v = vec![];
        if let Some(before) = p.window_start.pred_opt() {
            v.push(Leave {
                start: NaiveDate::MIN,
                end: before,
                category: "Unavailable".into(),
                approved: true,
            });
        }
        if let Some(after) = p.window_end.succ_opt() {
            v.push(Leave {
                start: after,
                end: NaiveDate::MAX,
                category: "Unavailable".into(),
                approved: true,
            });
        }
        v.extend(p.unavailable.iter().map(|d| Leave {
            start: *d,
            end: *d,
            category: "Unavailable".into(),
            approved: true,
        }));
        v
    };
    let idx = doc
        .dataset
        .employees
        .iter()
        .position(|e| e.number == p.employee_number);
    let id = idx
        .map(|i| doc.dataset.employees[i].id)
        .unwrap_or(scheduler_core::EmployeeId(next_id));
    let e = scheduler_core::Employee {
        id,
        number: p.employee_number.clone(),
        name: p.display_name.clone(),
        home_department: home_department.into(),
        job_title: None,
        primary_role: p.primary_role.clone(),
        secondary_roles: p.secondary_roles.clone(),
        employee_type: p.employee_type.clone(),
        fte: 0.0,
        level: p.level.clone(),
        skills: p.skills.clone(),
        removed_skills: vec![],
        credentials: p.credentials.clone(),
        leave,
        unavailable_days: vec![],
        preferences: vec![],
        float_departments: vec![dept],
        seniority_date: None,
        active: true,
    };
    match idx {
        Some(i) => doc.dataset.employees[i] = e,
        None => doc.dataset.employees.push(e),
    }
    doc.rules
        .retain(|r| !r.id.starts_with(&format!("LEND-{}-", p.employee_number)));
    doc.rules.extend(p.rules.iter().cloned());
    doc.rules.push(Rule {
        id: format!("LEND-{}-MAXHOURS", p.employee_number),
        kind: scheduler_rules::RuleKind::MaxHours {
            hours: p.max_hours,
            window: scheduler_rules::Window::Period,
        },
        scope: scheduler_rules::Scope::Employee(p.employee_number.clone()),
        filter: Default::default(),
        severity: scheduler_rules::Severity::Hard,
        weight: 100,
        mandatory: false,
        enabled: true,
        effective_from: None,
        effective_to: None,
    });
}

/// Published assignments for borrowed staff, sent back to the home department.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct CommitPayload {
    pub schedule_version: u32,
    pub shifts: Vec<CommittedShift>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct CommittedShift {
    pub employee_number: String,
    /// UTC minutes since epoch.
    pub start: i64,
    pub end: i64,
    pub hours: f64,
    pub label: String,
}

pub fn commit_payload(
    doc: &DepartmentDoc,
    period: &scheduler_core::Period,
    schedule: &Schedule,
    version: u32,
) -> Result<CommitPayload, crate::IoError> {
    let d = &doc.dataset;
    let shifts = scheduler_core::expand_shifts(d, period)?;
    let borrowed: std::collections::HashMap<_, _> = d
        .employees
        .iter()
        .filter(|e| e.home_department != d.department.code)
        .map(|e| (e.id, e))
        .collect();
    let out = schedule
        .assignments
        .iter()
        .filter_map(|a| {
            let e = borrowed.get(&a.employee)?;
            let s = shifts.get(a.shift.0 as usize)?;
            let j = d.jobs.get(a.job.0 as usize)?;
            Some(CommittedShift {
                employee_number: e.number.clone(),
                start: s.start,
                end: s.end,
                hours: s.paid_minutes as f64 * a.effort_pct as f64 / 6000.0,
                label: format!("{} {} {}", d.department.code, s.template, j.code),
            })
        })
        .collect();
    Ok(CommitPayload {
        schedule_version: version,
        shifts: out,
    })
}

/// Committed shifts that clash with the home schedule (FR-XCH-002). Never auto-resolved.
pub fn commit_conflicts(
    doc: &DepartmentDoc,
    period: &scheduler_core::Period,
    home: &Schedule,
    p: &CommitPayload,
) -> Result<Vec<String>, crate::IoError> {
    let d = &doc.dataset;
    let shifts = scheduler_core::expand_shifts(d, period)?;
    let mut out = Vec::new();
    for c in &p.shifts {
        let Some(e) = d.employees.iter().find(|e| e.number == c.employee_number) else {
            out.push(format!("{}: unknown employee", c.employee_number));
            continue;
        };
        for a in home.assignments.iter().filter(|a| a.employee == e.id) {
            if let Some(s) = shifts.get(a.shift.0 as usize) {
                if s.start < c.end && c.start < s.end {
                    out.push(format!(
                        "{} is also scheduled at home on {} ({}), overlapping {}.",
                        e.number, s.date, s.template, c.label
                    ));
                }
            }
        }
    }
    Ok(out)
}

/// Organization/facility rule pack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct RulePack {
    pub pack_id: String,
    pub version: u32,
    pub rules: Vec<Rule>,
}

/// Upsert pack rules by id. Returns (added, updated).
pub fn apply_rule_pack(doc: &mut DepartmentDoc, pack: &RulePack) -> (u32, u32) {
    let (mut a, mut u) = (0, 0);
    for r in &pack.rules {
        match doc.rules.iter().position(|x| x.id == r.id) {
            Some(i) => {
                doc.rules[i] = r.clone();
                u += 1;
            }
            None => {
                doc.rules.push(r.clone());
                a += 1;
            }
        }
    }
    (a, u)
}
