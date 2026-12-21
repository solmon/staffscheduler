//! Published outputs (spec 05): roster workbook and CSV. Leave shows only as "Unavailable"
//! (FR-EXP-001); every output carries department, period, version and generation time (FR-EXP-002).

use crate::doc::DepartmentDoc;
use crate::table::Table;
use crate::{xlsx, IoError};
use scheduler_core::{demand, expand_shifts, Period, Schedule, ShiftInstance};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct PublishMeta {
    pub version: u32,
    /// `Draft` / `Published`.
    pub status: String,
    /// Host-supplied ISO timestamp.
    pub generated_at: String,
}

fn local_times(doc: &DepartmentDoc, s: &ShiftInstance) -> (String, String) {
    let t = doc.dataset.templates.iter().find(|t| t.code == s.template);
    match t {
        Some(t) => {
            let start = s.date.and_time(t.start);
            let end = start + chrono::Duration::minutes(t.duration_minutes as i64);
            (
                start.format("%Y-%m-%d %H:%M").to_string(),
                end.format("%Y-%m-%d %H:%M").to_string(),
            )
        }
        None => (s.date.to_string(), String::new()),
    }
}

fn long_table(doc: &DepartmentDoc, shifts: &[ShiftInstance], schedule: &Schedule) -> Table {
    let d = &doc.dataset;
    let by_id: HashMap<_, _> = d.employees.iter().map(|e| (e.id, e)).collect();
    let mut t = Table::new(
        "Assignments",
        &[
            "date",
            "start",
            "end",
            "shift",
            "job",
            "employee_number",
            "employee",
            "effort_pct",
            "paid_hours",
            "source",
        ],
    );
    for a in &schedule.assignments {
        let (Some(s), Some(j), Some(e)) = (
            shifts.get(a.shift.0 as usize),
            d.jobs.get(a.job.0 as usize),
            by_id.get(&a.employee),
        ) else {
            continue;
        };
        let (start, end) = local_times(doc, s);
        t.push(vec![
            s.date.to_string(),
            start,
            end,
            s.template.clone(),
            j.code.clone(),
            e.number.clone(),
            e.name.clone(),
            a.effort_pct.to_string(),
            format!(
                "{:.2}",
                s.paid_minutes as f64 * a.effort_pct as f64 / 6000.0
            ),
            format!("{:?}", a.source),
        ]);
    }
    t
}

/// Long-format CSV, one row per assignment (analytics export, FR-EXP-003 v1).
pub fn assignments_csv(
    doc: &DepartmentDoc,
    period: &Period,
    schedule: &Schedule,
) -> Result<String, IoError> {
    let shifts = expand_shifts(&doc.dataset, period)?;
    Ok(long_table(doc, &shifts, schedule).to_csv())
}

/// Roster workbook: grid (people × days), long format, and open slots.
pub fn roster_xlsx(
    doc: &DepartmentDoc,
    period: &Period,
    schedule: &Schedule,
    meta: &PublishMeta,
) -> Result<Vec<u8>, IoError> {
    let d = &doc.dataset;
    let shifts = expand_shifts(d, period)?;
    let days: Vec<_> = period.days().collect();
    let mut headers: Vec<String> = vec!["employee_number".into(), "employee".into(), "role".into()];
    headers.extend(days.iter().map(|x| x.format("%a %m-%d").to_string()));
    headers.push("hours".into());
    let mut cells: HashMap<(scheduler_core::EmployeeId, usize), Vec<String>> = HashMap::new();
    let mut hours: HashMap<scheduler_core::EmployeeId, f64> = HashMap::new();
    for a in &schedule.assignments {
        let (Some(s), Some(j)) = (shifts.get(a.shift.0 as usize), d.jobs.get(a.job.0 as usize))
        else {
            continue;
        };
        let di = (s.date - period.start).num_days() as usize;
        let label = if a.effort_pct < 100 {
            format!("{} {} {}%", s.template, j.code, a.effort_pct)
        } else {
            format!("{} {}", s.template, j.code)
        };
        cells.entry((a.employee, di)).or_default().push(label);
        *hours.entry(a.employee).or_default() +=
            s.paid_minutes as f64 * a.effort_pct as f64 / 6000.0;
    }
    let mut grid = Table {
        name: "Roster".into(),
        headers,
        rows: vec![],
    };
    for e in d
        .employees
        .iter()
        .filter(|e| e.active || hours.contains_key(&e.id))
    {
        let mut row = vec![e.number.clone(), e.name.clone(), e.primary_role.clone()];
        for (i, day) in days.iter().enumerate() {
            row.push(match cells.get(&(e.id, i)) {
                Some(v) => v.join(" + "),
                None if e.on_approved_leave(*day) => "Unavailable".into(),
                None => String::new(),
            });
        }
        row.push(format!("{:.1}", hours.get(&e.id).copied().unwrap_or(0.0)));
        grid.push(row);
    }
    let dem = demand(d, &shifts);
    let mut open = Table::new(
        "OpenSlots",
        &["date", "shift", "job", "missing", "priority"],
    );
    for u in schedule.unfilled(&dem) {
        let s = &shifts[u.shift.0 as usize];
        let j = &d.jobs[u.job.0 as usize];
        open.push(vec![
            s.date.to_string(),
            s.template.clone(),
            j.code.clone(),
            u.missing.to_string(),
            format!("{:?}", j.priority),
        ]);
    }
    let header = format!(
        "{} ({}) · {} to {} · version {} ({}) · generated {}",
        d.department.name,
        d.department.code,
        period.start,
        period.end,
        meta.version,
        meta.status,
        meta.generated_at
    );
    let notes: Vec<(&str, &str)> = vec![
        ("Schedule", header.as_str()),
        (
            "Classification",
            "Confidential – internal use. Contains staff names and schedules.",
        ),
        (
            "Leave",
            "Leave and unavailability appear only as \"Unavailable\".",
        ),
    ];
    xlsx::write_workbook(&[grid, long_table(doc, &shifts, schedule), open], &notes)
}
