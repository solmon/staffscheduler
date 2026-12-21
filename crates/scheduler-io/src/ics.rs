//! Personal iCalendar files (RFC 5545): one employee's shifts only.

use crate::doc::DepartmentDoc;
use crate::IoError;
use scheduler_core::{expand_shifts, EmployeeId, Period, Schedule};

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n")
}

fn utc(minutes: i64) -> String {
    chrono::DateTime::from_timestamp(minutes * 60, 0)
        .map(|d| d.format("%Y%m%dT%H%M%SZ").to_string())
        .unwrap_or_default()
}

/// `stamp_utc_minutes`: generation time (host clock) as UTC minutes since epoch.
pub fn employee_ics(
    doc: &DepartmentDoc,
    period: &Period,
    schedule: &Schedule,
    employee: EmployeeId,
    version: u32,
    stamp_utc_minutes: i64,
) -> Result<String, IoError> {
    let d = &doc.dataset;
    let shifts = expand_shifts(d, period)?;
    let Some(e) = d.employees.iter().find(|x| x.id == employee) else {
        return Ok(String::new());
    };
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//staffscheduler//EN\r\nCALSCALE:GREGORIAN\r\nMETHOD:PUBLISH\r\n");
    out.push_str(&format!(
        "X-WR-CALNAME:{}\r\n",
        esc(&format!("{} shifts", d.department.name))
    ));
    for a in schedule
        .assignments
        .iter()
        .filter(|a| a.employee == employee)
    {
        let (Some(s), Some(j)) = (shifts.get(a.shift.0 as usize), d.jobs.get(a.job.0 as usize))
        else {
            continue;
        };
        let tname = d
            .templates
            .iter()
            .find(|t| t.code == s.template)
            .map(|t| t.name.as_str())
            .unwrap_or(&s.template);
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!(
            "UID:{}-{}-{}-{}@staffscheduler.local\r\n",
            esc(&d.department.code),
            s.start,
            esc(&j.code),
            esc(&e.number)
        ));
        out.push_str(&format!("DTSTAMP:{}\r\n", utc(stamp_utc_minutes)));
        out.push_str(&format!(
            "DTSTART:{}\r\nDTEND:{}\r\n",
            utc(s.start),
            utc(s.end)
        ));
        let effort = if a.effort_pct < 100 {
            format!(" ({}%)", a.effort_pct)
        } else {
            String::new()
        };
        out.push_str(&format!(
            "SUMMARY:{}\r\n",
            esc(&format!("{tname} – {}{effort}", j.name))
        ));
        out.push_str(&format!("LOCATION:{}\r\n", esc(&d.department.name)));
        out.push_str(&format!(
            "DESCRIPTION:{}\r\n",
            esc(&format!("Schedule version {version}"))
        ));
        out.push_str("END:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    Ok(out)
}
