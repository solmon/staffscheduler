# ADR-0002: Decentralized, per-department deployment with file-based exchange

| | |
|---|---|
| **Status** | Superseded by [ADR-0009](0009-local-first-web-and-desktop-distribution.md) |
| **Date** | 2026-12-21 |
| **Deciders** | Product owner, lead engineer |
| **Specs** | [00 Principles](../../specs/00-overview.md#product-principles), [FR-XCH-*](../../specs/05-import-export-exchange.md#exchange-files), [FR-GEN-060..062](../../specs/03-scheduling-engine.md#multiple-departments-and-shared-staff), [NFR-PERF-003](../../specs/07-non-functional.md#scale-and-capacity) |

## Context

- The organization has about 50,000 employees and more than 100 departments. Departments want to own their scheduling.
- v1 must be a local tool with no integrations.
- Employees can work across departments, so some data must be shared.
- A single central installation would create a bottleneck, and DuckDB allows only one writer, which rules out sharing one database across a network.

## Decision

- **Each department (or small group of departments) runs its own installation** with its own encrypted database.
- **Each employee has exactly one home department**, and its installation owns the employee's record.
- **Cross-department work uses versioned, checksummed JSON exchange files:**
  - lending files: home → borrower
  - commitment files: borrower → home
  - rule packs: policy owner → all departments
- Files are shared through approved Microsoft 365 locations.
- Imports check for conflicts and never overwrite anything silently.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| **Central installation** (one staffing office) | Single source of truth; no stale data | Bottleneck; goes against department ownership; one machine holds data for 50,000 people |
| **Shared database on a network drive** | Simple sharing | DuckDB is single-writer; risk of corruption; poor security posture |
| **Central server (Azure)** with department tenants | Real-time consistency; staff self-service possible | Out of v1 scope ("local tool"); needs hosting, Entra ID, ongoing operations |
| **Decentralized + exchange files** ✅ | Department ownership; offline; small exposure per device | Cross-department data only as current as the last exchange; manual file handling |

## Consequences

- **Positive:** Departments work independently. If a device is compromised, only that department's data is exposed. No server to run.
- **Negative:** Commitments can go stale between exchanges, mitigated by conflict detection and the solver invariant INV-1. Users must move files by hand.
- **Lock-in / cost:** None; open file formats.
- **Follow-ups:**
  - Publish JSON Schemas for exchange files.
  - Consider file signing.
  - If staff self-service or real-time consistency becomes a requirement, write an ADR for a central Azure service that reuses the exchange payloads.
