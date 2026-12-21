# ADR-0012: SQLite workspace file for persistence on web and desktop

| | |
|---|---|
| **Status** | Accepted (web data-access approach pending spike) |
| **Date** | 2026-12-21 |
| **Deciders** | Project maintainer |
| **Supersedes** | [ADR-0005](0005-duckdb-embedded-storage-and-arrow.md) |
| **Specs** | [05 Workspace files](../../specs/05-import-export-exchange.md#workspace-files-and-backup), [07 Reliability](../../specs/07-non-functional.md#reliability) |

## Context

- Users must be able to close the app and reopen their work later: data, runs, candidates and accepted schedules.
- DuckDB's Rust crate doesn't run in browser WASM.
- Solver speed comes from compiled in-memory structures, not from the database ([03](../../specs/03-scheduling-engine.md#pipeline)).

## Decision

- **A workspace is one SQLite database file** (`.ssched`), following SQLite's guidance on using it as an application file format.
- **Desktop:** `rusqlite` with bundled SQLite, saved at a path the user chooses. Optional encryption with **SQLCipher** (`bundled-sqlcipher`, BSD license).
- **Web:** SQLite compiled to WASM, persisted in the browser's private file storage (OPFS, Origin Private File System). Users can download the `.ssched` file and open one from disk.
- **Shared, versioned SQL migrations** for both platforms. A backup is taken automatically before each migration.
- **Spike first:** run the same Rust repository code on the web using a WASM SQLite build such as `sqlite-wasm-rs`.
  - **Fallback:** the official SQLite WASM build driven from TypeScript, using the same SQL migrations.
- **Web encryption:** if no reliable encrypted SQLite exists for WASM, the web build relies on device encryption and offers **passphrase encryption on download** (AES-256-GCM with an Argon2id-derived key, in pure Rust).
- **DuckDB and Apache Arrow are removed.** A Parquet analytics export may come back later as an optional feature.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| DuckDB | Fast analytics | Doesn't run from Rust in the browser; DuckDB-WASM is large and JS-only |
| IndexedDB + serialized blobs | No extra dependencies | No queries or migrations; harder to keep history |
| **SQLite** ✅ | Ubiquitous, tiny, stable file format, one schema on both platforms | Web support from Rust is newer, so it needs a spike |

## Consequences

- **Positive:** Saving, sharing or backing up means copying one file. The workspace opens identically on web and desktop. SQLite's file format is stable for the long term.
- **Negative:**
  - Browser storage can be evicted, so the app reminds users to download backups.
  - Encryption on the web is limited.
  - Only one tab or process at a time should write to a workspace.
- **Follow-ups:**
  - Spike Rust SQLite on wasm32 with OPFS.
  - Choose a migration tool.
  - Decide the passphrase UX.
