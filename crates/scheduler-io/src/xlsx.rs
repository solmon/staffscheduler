//! Workbook ⇄ tables. Reading uses calamine (cached cell values only; formulas and macros are
//! never evaluated). Writing uses rust_xlsxwriter.

use crate::table::Table;
use crate::{IoError, MAX_FILE_BYTES};
use calamine::{open_workbook_auto_from_rs, Data, Reader};
use rust_xlsxwriter::{Color, Format, Workbook};
use std::io::Cursor;

fn cell_text(d: &Data) -> String {
    match d {
        Data::Int(i) => i.to_string(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        Data::Float(f) => f.to_string(),
        Data::String(s) => s.clone(),
        Data::Bool(b) => {
            if *b {
                "TRUE".into()
            } else {
                "FALSE".into()
            }
        }
        Data::DateTime(dt) => {
            let serial = dt.as_f64();
            if serial < 1.0 {
                let secs = (serial * 86_400.0).round() as u32;
                format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
            } else {
                let date = chrono::NaiveDate::from_ymd_opt(1899, 12, 30).expect("valid")
                    + chrono::Duration::days(serial.floor() as i64);
                date.to_string()
            }
        }
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(_) | Data::Empty => String::new(),
    }
}

/// Read every sheet of an `.xlsx`/`.xls`/`.ods` workbook. The first row of each sheet is headers.
pub fn read_workbook(bytes: &[u8]) -> Result<Vec<Table>, IoError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(IoError::TooLarge);
    }
    let mut wb = open_workbook_auto_from_rs(Cursor::new(bytes))
        .map_err(|e| IoError::Workbook(e.to_string()))?;
    let mut out = Vec::new();
    for name in wb.sheet_names() {
        let range = wb
            .worksheet_range(&name)
            .map_err(|e| IoError::Workbook(e.to_string()))?;
        let mut rows = range
            .rows()
            .map(|r| r.iter().map(cell_text).collect::<Vec<_>>());
        let headers = rows.next().unwrap_or_default();
        let rows: Vec<Vec<String>> = rows
            .filter(|r| r.iter().any(|c| !c.trim().is_empty()))
            .collect();
        let t = Table {
            name,
            headers,
            rows,
        };
        t.check_limits()?;
        out.push(t);
    }
    Ok(out)
}

/// Write tables to an `.xlsx`. `notes` become a leading `README` sheet.
pub fn write_workbook(tables: &[Table], notes: &[(&str, &str)]) -> Result<Vec<u8>, IoError> {
    let w = |e: rust_xlsxwriter::XlsxError| IoError::Write(e.to_string());
    let mut wb = Workbook::new();
    let head = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xE8E6F8))
        .set_font_color(Color::RGB(0x2A2560));
    if !notes.is_empty() {
        let ws = wb.add_worksheet();
        ws.set_name("README").map_err(w)?;
        ws.set_column_width(0, 22).map_err(w)?;
        ws.set_column_width(1, 110).map_err(w)?;
        for (i, (k, v)) in notes.iter().enumerate() {
            ws.write_string_with_format(i as u32, 0, *k, &head)
                .map_err(w)?;
            ws.write_string(i as u32, 1, *v).map_err(w)?;
        }
    }
    for t in tables {
        let ws = wb.add_worksheet();
        ws.set_name(&t.name).map_err(w)?;
        for (c, h) in t.headers.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, h, &head)
                .map_err(w)?;
            ws.set_column_width(c as u16, (h.len() as f64 + 4.0).max(12.0))
                .map_err(w)?;
        }
        ws.set_freeze_panes(1, 0).map_err(w)?;
        for (r, row) in t.rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                if v.is_empty() {
                    continue;
                }
                ws.write_string((r + 1) as u32, c as u16, v).map_err(w)?;
            }
        }
    }
    wb.save_to_buffer().map_err(w)
}
