# ADR-0005: Encrypted embedded DuckDB storage; Arrow for analytics

| | |
|---|---|
| **Status** | Superseded by [ADR-0012](0012-sqlite-workspace-file.md) |
| **Date** | 2026-12-21 |
| **Deciders** | Product owner, lead engineer |
| **Specs** | [NFR-SEC-001](../../specs/07-non-functional.md#security-and-privacy-hipaa--hitrust-aligned), [NFR-REL-001..006](../../specs/07-non-functional.md#reliability-and-operations), [FR-EXP-003](../../specs/05-import-export-exchange.md#published-outputs-for-staff) |

## Context

- Each installation needs local, transactional storage for up to 5,000 employees, 24 months of history, runs and candidates, and an audit log.
- Fairness and scorecard queries scan history column by column.
- The technology direction includes DuckDB and Apache Arrow.

## Decision

- Use **DuckDB** (`duckdb` crate, `bundled` feature) as the embedded database, encrypted with DuckDB database encryption (AES-256). The key lives in Windows Credential Manager.
- Use **Arrow** for analytical reads (history and fairness inputs, scorecard analytics) and for Parquet export. Always use `duckdb::arrow` (re-exported by `scheduler-store`). Never add `arrow` as a separate dependency.
- Manage the schema through versioned migrations. Take a backup before each migration.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| **DuckDB** ✅ | Fast analytics; native Arrow and Parquet; single file; MIT license | Single writer; encryption is a fairly new feature; slower for high-volume single-row writes |
| SQLite + SQLCipher | Very mature; encryption well proven | Weak analytics; no native Arrow |
| Files (JSON/Parquet) only | Simple | No transactions; harder integrity guarantees |

## Consequences

- **Positive:** One file to back up. Analytics and exports come cheaply.
- **Negative:** One process at a time (NFR-REL-006). Encryption maturity needs monitoring, so BitLocker is also required.
- **Compliance:** Encryption at rest, plus a key held by the OS.
- **Follow-ups:** Add an integration test that the database can't be opened without the key. Add the migration framework.
