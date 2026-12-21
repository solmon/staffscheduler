-- Workspace schema v2: document-oriented. Departments and schedules are stored as the serde JSON
-- of scheduler-io's DepartmentDoc / ScheduleRecord, so the native store (rusqlite) and the web
-- store (SQLite WASM in TypeScript) read and write the same file. Scalar columns are copies used
-- for listing and filtering. v1 tables were scaffold-only and held no user data.
DROP TABLE IF EXISTS assignments;
DROP TABLE IF EXISTS shifts;
DROP TABLE IF EXISTS staff;

CREATE TABLE departments (
    code        TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    doc         TEXT NOT NULL,              -- JSON DepartmentDoc
    updated_at  TEXT NOT NULL               -- ISO 8601
) STRICT;

CREATE TABLE schedules (
    id            INTEGER PRIMARY KEY,
    department    TEXT    NOT NULL REFERENCES departments(code) ON DELETE CASCADE,
    period_start  TEXT    NOT NULL,
    period_end    TEXT    NOT NULL,
    status        TEXT    NOT NULL CHECK (status IN ('Draft', 'Published', 'Archived')),
    version       INTEGER NOT NULL DEFAULT 0,
    name          TEXT    NOT NULL,
    created_at    TEXT    NOT NULL,
    composite     REAL,
    record        TEXT    NOT NULL           -- JSON ScheduleRecord
) STRICT;
CREATE INDEX schedules_by_department ON schedules (department, period_start);

-- Who/what/when. Detail holds IDs and counts only, never names or leave data.
CREATE TABLE audit (
    id          INTEGER PRIMARY KEY,
    at          TEXT NOT NULL,
    department  TEXT,
    action      TEXT NOT NULL,
    detail      TEXT NOT NULL DEFAULT '{}'
) STRICT;

-- Exchange files already applied (FR-XCH-001).
CREATE TABLE applied_files (
    file_id     TEXT PRIMARY KEY,
    format      TEXT NOT NULL,
    applied_at  TEXT NOT NULL
) STRICT;
