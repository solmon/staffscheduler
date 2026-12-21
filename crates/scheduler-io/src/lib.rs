//! Import, export and exchange (spec 05). Bytes in, bytes out: no filesystem access, so the same
//! code runs natively and in WASM. All input files are untrusted: size limits, schema checks, no
//! formula or macro evaluation (calamine reads cached values only).

pub mod doc;
pub mod exchange;
pub mod ics;
pub mod import;
pub mod roster;
pub mod sheets;
pub mod table;
mod text;
pub mod xlsx;

pub use doc::{DepartmentDoc, ScheduleRecord, ScheduleStatus};
pub use exchange::{Envelope, ExchangeError};
pub use import::{
    import_tables, import_workbook, ImportIssue, ImportOptions, ImportPreview, RecordChange,
    SheetSummary,
};
pub use roster::{assignments_csv, roster_xlsx, PublishMeta};
pub use table::Table;

/// Upper bound on any file we parse (NFR-SEC: untrusted input).
pub const MAX_FILE_BYTES: usize = 25 * 1024 * 1024;
/// Upper bound on data rows per sheet.
pub const MAX_ROWS: usize = 200_000;
/// Cells longer than this are rejected.
pub const MAX_CELL_CHARS: usize = 4_000;

#[derive(Debug, thiserror::Error)]
pub enum IoError {
    #[error("file is larger than the {} MB limit", MAX_FILE_BYTES / 1024 / 1024)]
    TooLarge,
    #[error("sheet `{0}` has more than {MAX_ROWS} rows")]
    TooManyRows(String),
    #[error("not a readable workbook: {0}")]
    Workbook(String),
    #[error("could not write workbook: {0}")]
    Write(String),
    #[error(transparent)]
    Calendar(#[from] scheduler_core::CalendarError),
}

#[cfg(test)]
mod tests;
