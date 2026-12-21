//! Workspace persistence in a single SQLite file (ADR-0012), native side.
//!
//! Schema versions are tracked with `PRAGMA user_version`; each file in `migrations/` upgrades by
//! one version inside a transaction. The same SQL files are applied by the web store
//! (`apps/web/src/storage`), and documents are the serde JSON of `scheduler-io` types, so a
//! `.ssched` file moves freely between desktop and browser.

use rusqlite::{params, Connection, OptionalExtension};
use scheduler_io::{DepartmentDoc, ScheduleRecord, ScheduleStatus};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Ordered migrations; index + 1 is the resulting `user_version`.
pub const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_initial.sql"),
    include_str!("../migrations/0002_documents.sql"),
];

pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("stored JSON is malformed: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "workspace schema v{found} is newer than this app supports (v{supported}); please update"
    )]
    TooNew { found: u32, supported: u32 },
    #[error("workspace failed integrity check: {0}")]
    Corrupt(String),
    #[error("not found: {0}")]
    NotFound(String),
}

pub type Result<T> = std::result::Result<T, StoreError>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DepartmentSummary {
    pub code: String,
    pub name: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleSummary {
    pub id: u32,
    pub department: String,
    pub period_start: String,
    pub period_end: String,
    pub status: ScheduleStatus,
    pub version: u32,
    pub name: String,
    pub created_at: String,
    pub composite: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: u32,
    pub at: String,
    pub department: Option<String>,
    pub action: String,
    pub detail: serde_json::Value,
}

pub struct Workspace {
    conn: Connection,
}

fn status_text(s: ScheduleStatus) -> &'static str {
    match s {
        ScheduleStatus::Draft => "Draft",
        ScheduleStatus::Published => "Published",
        ScheduleStatus::Archived => "Archived",
    }
}

fn parse_status(s: &str) -> ScheduleStatus {
    match s {
        "Published" => ScheduleStatus::Published,
        "Archived" => ScheduleStatus::Archived,
        _ => ScheduleStatus::Draft,
    }
}

fn json_err(e: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
}

impl Workspace {
    /// Open (or create) a workspace file, verify integrity and apply pending migrations.
    /// Before upgrading an existing file, a copy is saved next to it as
    /// `<file>.v<old>-<unix-seconds>.bak` (ADR-0012).
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let backup = move |v: u32| {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".v{v}-{secs}.bak"));
            name.to_string_lossy().into_owned()
        };
        Self::init_with_backup(Connection::open(path)?, Some(&backup))
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        Self::init_with_backup(conn, None)
    }

    fn init_with_backup(
        mut conn: Connection,
        backup: Option<&dyn Fn(u32) -> String>,
    ) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let integrity: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if integrity != "ok" {
            return Err(StoreError::Corrupt(integrity));
        }
        let version: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(StoreError::TooNew {
                found: version,
                supported: SCHEMA_VERSION,
            });
        }
        if let Some(target) = backup.filter(|_| version > 0 && version < SCHEMA_VERSION) {
            conn.execute("VACUUM INTO ?1", [target(version)])?;
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i as u32 + 1)?;
            tx.commit()?;
        }
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> Result<u32> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    /// Copy the whole workspace to a new file (desktop *Save as*, FR-WS-003).
    pub fn backup_to(&self, path: &str) -> Result<()> {
        self.conn.execute("VACUUM INTO ?1", [path])?;
        Ok(())
    }

    // --- Departments -------------------------------------------------------------------------

    pub fn save_department(&self, doc: &DepartmentDoc, now: &str) -> Result<()> {
        let d = &doc.dataset.department;
        self.conn.execute(
            "INSERT INTO departments (code, name, doc, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(code) DO UPDATE SET name = excluded.name, doc = excluded.doc, updated_at = excluded.updated_at",
            params![d.code, d.name, serde_json::to_string(doc)?, now],
        )?;
        Ok(())
    }

    pub fn load_department(&self, code: &str) -> Result<DepartmentDoc> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT doc FROM departments WHERE code = ?1", [code], |r| {
                r.get(0)
            })
            .optional()?;
        let raw = raw.ok_or_else(|| StoreError::NotFound(format!("department {code}")))?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn list_departments(&self) -> Result<Vec<DepartmentSummary>> {
        let mut st = self
            .conn
            .prepare("SELECT code, name, updated_at FROM departments ORDER BY name")?;
        let rows = st
            .query_map([], |r| {
                Ok(DepartmentSummary {
                    code: r.get(0)?,
                    name: r.get(1)?,
                    updated_at: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn delete_department(&self, code: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM departments WHERE code = ?1", [code])?;
        Ok(())
    }

    // --- Schedules ---------------------------------------------------------------------------

    /// Insert (`id == 0`) or update a schedule; returns its id.
    pub fn save_schedule(&self, rec: &ScheduleRecord) -> Result<u32> {
        let mut rec = rec.clone();
        if rec.id == 0 {
            self.conn.execute(
                "INSERT INTO schedules (department, period_start, period_end, status, version, name, created_at, composite, record) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '{}')",
                params![rec.department, rec.period.start.to_string(), rec.period.end.to_string(), status_text(rec.status), rec.version, rec.name, rec.created_at, rec.composite],
            )?;
            rec.id = self.conn.last_insert_rowid() as u32;
        }
        self.conn.execute(
            "UPDATE schedules SET department = ?2, period_start = ?3, period_end = ?4, status = ?5, version = ?6, name = ?7, created_at = ?8, composite = ?9, record = ?10 WHERE id = ?1",
            params![rec.id, rec.department, rec.period.start.to_string(), rec.period.end.to_string(), status_text(rec.status), rec.version, rec.name, rec.created_at, rec.composite, serde_json::to_string(&rec)?],
        )?;
        Ok(rec.id)
    }

    pub fn load_schedule(&self, id: u32) -> Result<ScheduleRecord> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT record FROM schedules WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        let raw = raw.ok_or_else(|| StoreError::NotFound(format!("schedule {id}")))?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn list_schedules(&self, department: &str) -> Result<Vec<ScheduleSummary>> {
        let mut st = self.conn.prepare("SELECT id, department, period_start, period_end, status, version, name, created_at, composite FROM schedules WHERE department = ?1 ORDER BY period_start DESC, id DESC")?;
        let rows = st
            .query_map([department], |r| {
                Ok(ScheduleSummary {
                    id: r.get(0)?,
                    department: r.get(1)?,
                    period_start: r.get(2)?,
                    period_end: r.get(3)?,
                    status: parse_status(&r.get::<_, String>(4)?),
                    version: r.get(5)?,
                    name: r.get(6)?,
                    created_at: r.get(7)?,
                    composite: r.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Publish a draft: next version for its (department, period start); the previous published
    /// version is archived (FR-DOM-040).
    pub fn publish(&mut self, id: u32) -> Result<ScheduleRecord> {
        let mut rec = self.load_schedule(id)?;
        let tx = self.conn.transaction()?;
        let start = rec.period.start.to_string();
        let max: Option<u32> = tx.query_row(
            "SELECT MAX(version) FROM schedules WHERE department = ?1 AND period_start = ?2",
            params![rec.department, start],
            |r| r.get(0),
        )?;
        let prev: Vec<(u32, String)> = {
            let mut st = tx.prepare("SELECT id, record FROM schedules WHERE department = ?1 AND period_start = ?2 AND status = 'Published' AND id != ?3")?;
            let rows = st
                .query_map(params![rec.department, start, id], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };
        for (pid, raw) in prev {
            let mut p: ScheduleRecord = serde_json::from_str(&raw).map_err(json_err)?;
            p.status = ScheduleStatus::Archived;
            tx.execute(
                "UPDATE schedules SET status = 'Archived', record = ?2 WHERE id = ?1",
                params![pid, serde_json::to_string(&p)?],
            )?;
        }
        rec.status = ScheduleStatus::Published;
        rec.version = max.unwrap_or(0) + 1;
        tx.execute(
            "UPDATE schedules SET status = 'Published', version = ?2, record = ?3 WHERE id = ?1",
            params![id, rec.version, serde_json::to_string(&rec)?],
        )?;
        tx.commit()?;
        Ok(rec)
    }

    pub fn delete_schedule(&self, id: u32) -> Result<()> {
        self.conn
            .execute("DELETE FROM schedules WHERE id = ?1", [id])?;
        Ok(())
    }

    // --- Audit, exchange, settings -----------------------------------------------------------

    pub fn audit(
        &self,
        at: &str,
        department: Option<&str>,
        action: &str,
        detail: &serde_json::Value,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO audit (at, department, action, detail) VALUES (?1, ?2, ?3, ?4)",
            params![at, department, action, detail.to_string()],
        )?;
        Ok(())
    }

    pub fn audit_log(&self, limit: u32) -> Result<Vec<AuditEntry>> {
        let mut st = self.conn.prepare(
            "SELECT id, at, department, action, detail FROM audit ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = st
            .query_map([limit], |r| {
                Ok(AuditEntry {
                    id: r.get(0)?,
                    at: r.get(1)?,
                    department: r.get(2)?,
                    action: r.get(3)?,
                    detail: serde_json::from_str(&r.get::<_, String>(4)?).map_err(json_err)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn mark_applied(&self, file_id: &str, format: &str, at: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO applied_files VALUES (?1, ?2, ?3)",
            params![file_id, format, at],
        )?;
        Ok(())
    }

    pub fn applied_files(&self) -> Result<Vec<String>> {
        let mut st = self.conn.prepare("SELECT file_id FROM applied_files")?;
        let rows = st
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn set_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        self.conn.execute("INSERT INTO settings VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, value.to_string()])?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(raw.map(|s| serde_json::from_str(&s)).transpose()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scheduler_core::sample::{sample_dataset, sample_period};
    use scheduler_core::Schedule;

    fn doc() -> DepartmentDoc {
        let dataset = sample_dataset();
        let rules = scheduler_rules::sample::sample_rules(&dataset.department.code);
        DepartmentDoc {
            dataset,
            rules,
            history: vec![],
        }
    }

    fn rec(code: &str) -> ScheduleRecord {
        ScheduleRecord {
            id: 0,
            department: code.into(),
            period: sample_period(),
            status: ScheduleStatus::Draft,
            version: 0,
            name: "Balanced".into(),
            created_at: "2027-01-01T00:00:00Z".into(),
            note: String::new(),
            schedule: Schedule::default(),
            composite: Some(81.5),
        }
    }

    /// Verifies FR-WS-001/005: departments and schedules round-trip.
    #[test]
    fn documents_round_trip() {
        let ws = Workspace::open_in_memory().unwrap();
        let d = doc();
        ws.save_department(&d, "2027-01-01T00:00:00Z").unwrap();
        assert_eq!(ws.load_department(&d.dataset.department.code).unwrap(), d);
        assert_eq!(ws.list_departments().unwrap().len(), 1);
        let id = ws.save_schedule(&rec(&d.dataset.department.code)).unwrap();
        let got = ws.load_schedule(id).unwrap();
        assert_eq!(got.id, id);
        assert_eq!(
            ws.list_schedules(&d.dataset.department.code).unwrap()[0].composite,
            Some(81.5)
        );
        assert!(matches!(
            ws.load_schedule(999),
            Err(StoreError::NotFound(_))
        ));
    }

    /// Verifies FR-DOM-040: publishing versions and archives the previous publication.
    #[test]
    fn publish_versions() {
        let mut ws = Workspace::open_in_memory().unwrap();
        let d = doc();
        let code = d.dataset.department.code.clone();
        ws.save_department(&d, "t").unwrap();
        let a = ws.save_schedule(&rec(&code)).unwrap();
        let b = ws.save_schedule(&rec(&code)).unwrap();
        assert_eq!(ws.publish(a).unwrap().version, 1);
        assert_eq!(ws.publish(b).unwrap().version, 2);
        assert_eq!(
            ws.load_schedule(a).unwrap().status,
            ScheduleStatus::Archived
        );
        let list = ws.list_schedules(&code).unwrap();
        assert_eq!(
            list.iter()
                .filter(|s| s.status == ScheduleStatus::Published)
                .count(),
            1
        );
        ws.delete_department(&code).unwrap();
        assert!(ws.list_schedules(&code).unwrap().is_empty(), "cascade");
    }

    /// Verifies NFR-REL-004: migrations set the version; newer files are refused.
    #[test]
    fn migrations_and_version_guard() {
        let ws = Workspace::open_in_memory().unwrap();
        assert_eq!(ws.schema_version().unwrap(), SCHEMA_VERSION);
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
        assert!(matches!(
            Workspace::init(conn),
            Err(StoreError::TooNew { .. })
        ));
    }

    /// Verifies ADR-0012: upgrading an older file first saves a backup copy beside it.
    #[test]
    fn upgrade_backs_up_old_file() {
        let dir = std::env::temp_dir().join(format!("ssched-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("old.ssched");
        let _ = std::fs::remove_file(&file);
        {
            let conn = Connection::open(&file).unwrap();
            conn.execute_batch(MIGRATIONS[0]).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
        }
        let ws = Workspace::open(&file).unwrap();
        assert_eq!(ws.schema_version().unwrap(), SCHEMA_VERSION);
        let backups: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("old.ssched.v1-")
            })
            .collect();
        assert_eq!(backups.len(), 1);
        let old = Connection::open(backups[0].path()).unwrap();
        let v: u32 = old
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 1, "backup keeps the old schema");
        drop(ws);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn audit_settings_and_applied_files() {
        let ws = Workspace::open_in_memory().unwrap();
        ws.audit(
            "t1",
            Some("MS-4W"),
            "export.roster",
            &serde_json::json!({"file": "roster.xlsx"}),
        )
        .unwrap();
        assert_eq!(ws.audit_log(10).unwrap()[0].action, "export.roster");
        ws.mark_applied("f-1", "staffscheduler.lend", "t").unwrap();
        ws.mark_applied("f-1", "staffscheduler.lend", "t").unwrap();
        assert_eq!(ws.applied_files().unwrap(), vec!["f-1".to_string()]);
        ws.set_setting("theme", &serde_json::json!({"mode": "dark"}))
            .unwrap();
        assert_eq!(
            ws.setting("theme").unwrap(),
            Some(serde_json::json!({"mode": "dark"}))
        );
    }
}
