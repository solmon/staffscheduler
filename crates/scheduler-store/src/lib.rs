//! Workspace persistence in a single SQLite file (ADR-0012).
//!
//! Schema versions are tracked with `PRAGMA user_version`; each entry in [`MIGRATIONS`] upgrades
//! by one version inside a transaction. `save_*` methods currently replace whole tables.

use rusqlite::{params, Connection, OptionalExtension};
use scheduler_core::{Assignment, Problem, Schedule, Shift, ShiftId, Staff, StaffId};
use std::path::Path;

/// Ordered migrations; index + 1 is the resulting `user_version`.
const MIGRATIONS: &[&str] = &[include_str!("../migrations/0001_initial.sql")];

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
}

pub type Result<T> = std::result::Result<T, StoreError>;

pub struct Workspace {
    conn: Connection,
}

impl Workspace {
    /// Open (or create) a workspace file, verify integrity and apply pending migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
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

    pub fn save_problem(&mut self, problem: &Problem) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute_batch("DELETE FROM assignments; DELETE FROM shifts; DELETE FROM staff;")?;
        {
            let mut ins =
                tx.prepare("INSERT INTO staff VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?;
            for s in &problem.staff {
                ins.execute(params![
                    s.id.0,
                    s.name,
                    s.primary_role,
                    serde_json::to_string(&s.secondary_roles)?,
                    serde_json::to_string(&s.skills)?,
                    serde_json::to_string(&s.credentials)?,
                    s.max_shifts,
                    serde_json::to_string(&s.unavailable)?,
                ])?;
            }
            let mut ins =
                tx.prepare("INSERT INTO shifts VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?;
            for s in &problem.shifts {
                ins.execute(params![
                    s.id.0,
                    s.date.to_string(),
                    s.start.to_string(),
                    s.end.to_string(),
                    serde_json::to_string(&s.allowed_roles)?,
                    serde_json::to_string(&s.skills_all)?,
                    serde_json::to_string(&s.credentials)?,
                    s.headcount,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_problem(&self) -> Result<Problem> {
        // Dates/times/lists are stored as JSON-compatible strings; decode through serde so the
        // format matches what the core types serialize to.
        fn json<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
            serde_json::from_str(&s).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })
        }
        fn quoted<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
            json(format!("\"{s}\""))
        }

        let mut stmt = self.conn.prepare("SELECT * FROM staff ORDER BY id")?;
        let staff = stmt
            .query_map([], |r| {
                Ok(Staff {
                    id: StaffId(r.get(0)?),
                    name: r.get(1)?,
                    primary_role: r.get(2)?,
                    secondary_roles: json(r.get(3)?)?,
                    skills: json(r.get(4)?)?,
                    credentials: json(r.get(5)?)?,
                    max_shifts: r.get(6)?,
                    unavailable: json(r.get(7)?)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut stmt = self.conn.prepare("SELECT * FROM shifts ORDER BY id")?;
        let shifts = stmt
            .query_map([], |r| {
                Ok(Shift {
                    id: ShiftId(r.get(0)?),
                    date: quoted(r.get(1)?)?,
                    start: quoted(r.get(2)?)?,
                    end: quoted(r.get(3)?)?,
                    allowed_roles: json(r.get(4)?)?,
                    skills_all: json(r.get(5)?)?,
                    credentials: json(r.get(6)?)?,
                    headcount: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        Ok(Problem { staff, shifts })
    }

    pub fn save_schedule(&mut self, schedule: &Schedule) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM assignments", [])?;
        {
            let mut ins = tx.prepare("INSERT INTO assignments VALUES (?1, ?2)")?;
            for a in &schedule.assignments {
                ins.execute(params![a.shift_id.0, a.staff_id.0])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_assignments(&self) -> Result<Vec<Assignment>> {
        let mut stmt = self
            .conn
            .prepare("SELECT shift_id, staff_id FROM assignments ORDER BY 1, 2")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Assignment {
                    shift_id: ShiftId(r.get(0)?),
                    staff_id: StaffId(r.get(1)?),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn set_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value.to_string()],
        )?;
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
    use scheduler_core::sample::demo_problem;

    /// Verifies FR-WS-001 / FR-WS-005: a workspace round-trips the problem and schedule.
    #[test]
    fn workspace_round_trips() {
        let mut ws = Workspace::open_in_memory().unwrap();
        let problem = demo_problem();
        ws.save_problem(&problem).unwrap();
        assert_eq!(ws.load_problem().unwrap(), problem);

        let a = vec![Assignment {
            shift_id: problem.shifts[0].id,
            staff_id: problem.staff[0].id,
        }];
        ws.save_schedule(&Schedule::from_assignments(&problem, a.clone()))
            .unwrap();
        assert_eq!(ws.load_assignments().unwrap(), a);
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

    #[test]
    fn settings_round_trip() {
        let ws = Workspace::open_in_memory().unwrap();
        ws.set_setting("theme", &serde_json::json!({"mode": "dark"}))
            .unwrap();
        assert_eq!(
            ws.setting("theme").unwrap(),
            Some(serde_json::json!({"mode": "dark"}))
        );
        assert_eq!(ws.setting("missing").unwrap(), None);
    }
}
