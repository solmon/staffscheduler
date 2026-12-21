//! Sheet-shaped intermediate form shared by xlsx, CSV and the import/export mappers.

use crate::{IoError, MAX_CELL_CHARS, MAX_ROWS};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    pub name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    pub fn new(name: &str, headers: &[&str]) -> Self {
        Table {
            name: name.into(),
            headers: headers.iter().map(|h| h.to_string()).collect(),
            rows: Vec::new(),
        }
    }

    pub fn push(&mut self, row: Vec<String>) {
        self.rows.push(row);
    }

    pub fn col(&self, name: &str) -> Option<usize> {
        self.headers
            .iter()
            .position(|h| h.trim().eq_ignore_ascii_case(name))
    }

    /// Cell by column name, trimmed; empty string when missing.
    pub fn get<'a>(&'a self, row: &'a [String], name: &str) -> &'a str {
        self.col(name)
            .and_then(|c| row.get(c))
            .map(|s| s.trim())
            .unwrap_or("")
    }

    pub fn check_limits(&self) -> Result<(), IoError> {
        if self.rows.len() > MAX_ROWS {
            return Err(IoError::TooManyRows(self.name.clone()));
        }
        Ok(())
    }

    pub fn oversized_cell(&self) -> Option<(usize, usize)> {
        for (r, row) in self.rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                if v.chars().count() > MAX_CELL_CHARS {
                    return Some((r, c));
                }
            }
        }
        None
    }

    /// Parse RFC 4180-style CSV (FR-IMP-007). The first row holds headers.
    pub fn from_csv(name: &str, text: &str) -> Result<Table, IoError> {
        if text.len() > crate::MAX_FILE_BYTES {
            return Err(IoError::TooLarge);
        }
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut row = Vec::new();
        let mut field = String::new();
        let mut quoted = false;
        let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
        while let Some(c) = chars.next() {
            match (quoted, c) {
                (true, '"') if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                (true, '"') => quoted = false,
                (true, c) => field.push(c),
                (false, '"') if field.is_empty() => quoted = true,
                (false, ',') => row.push(std::mem::take(&mut field)),
                (false, '\r') => {}
                (false, '\n') => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                (false, c) => field.push(c),
            }
        }
        if !field.is_empty() || !row.is_empty() {
            row.push(field);
            rows.push(row);
        }
        rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
        let mut it = rows.into_iter();
        let headers = it.next().unwrap_or_default();
        let t = Table {
            name: name.into(),
            headers,
            rows: it.collect(),
        };
        t.check_limits()?;
        Ok(t)
    }

    pub fn to_csv(&self) -> String {
        let esc = |s: &str| {
            // Neutralize spreadsheet formula injection on export.
            let s = if s.starts_with(['=', '+', '-', '@']) && s.parse::<f64>().is_err() {
                format!("'{s}")
            } else {
                s.to_string()
            };
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        };
        let mut out = String::new();
        for r in std::iter::once(&self.headers).chain(&self.rows) {
            out.push_str(&r.iter().map(|c| esc(c)).collect::<Vec<_>>().join(","));
            out.push_str("\r\n");
        }
        out
    }
}
