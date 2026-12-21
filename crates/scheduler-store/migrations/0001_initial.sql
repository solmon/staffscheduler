-- Workspace schema v1. Migrations are plain SQL so a TypeScript SQLite-WASM fallback can reuse them
-- (ADR-0012). List-valued fields are JSON for now; normalize when queries need them.
CREATE TABLE staff (
    id              INTEGER PRIMARY KEY,
    name            TEXT    NOT NULL,
    primary_role    TEXT    NOT NULL,
    secondary_roles TEXT    NOT NULL DEFAULT '[]',  -- JSON array of role codes
    skills          TEXT    NOT NULL DEFAULT '[]',  -- JSON array of {skill, level}
    credentials     TEXT    NOT NULL DEFAULT '[]',  -- JSON array of {code, valid_from, valid_to}
    max_shifts      INTEGER NOT NULL,
    unavailable     TEXT    NOT NULL DEFAULT '[]'   -- JSON array of ISO dates
) STRICT;

CREATE TABLE shifts (
    id             INTEGER PRIMARY KEY,
    date           TEXT    NOT NULL,                -- ISO date
    start_time     TEXT    NOT NULL,                -- HH:MM:SS
    end_time       TEXT    NOT NULL,
    allowed_roles  TEXT    NOT NULL DEFAULT '[]',
    skills_all     TEXT    NOT NULL DEFAULT '[]',
    credentials    TEXT    NOT NULL DEFAULT '[]',
    headcount      INTEGER NOT NULL
) STRICT;

CREATE TABLE assignments (
    shift_id  INTEGER NOT NULL REFERENCES shifts(id) ON DELETE CASCADE,
    staff_id  INTEGER NOT NULL REFERENCES staff(id)  ON DELETE CASCADE,
    PRIMARY KEY (shift_id, staff_id)
) STRICT;

CREATE TABLE settings (
    key    TEXT PRIMARY KEY,
    value  TEXT NOT NULL                            -- JSON
) STRICT;
