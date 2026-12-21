# 05 — Import, Export, and Exchange

| | |
|---|---|
| **Status** | Draft v0.2 |
| **Depends on** | [01](01-domain-model.md), [02](02-rules-catalog.md) |
| **Decisions** | [ADR-0009 — Local-first distribution](../architecture/adr/0009-local-first-web-and-desktop-distribution.md) · [ADR-0012 — SQLite workspace](../architecture/adr/0012-sqlite-workspace-file.md) |

## Summary

v1 has no system integrations. Excel parsing and writing run in Rust (in WASM on the web), so the same validation applies everywhere. Data enters the tool **by hand or from an Excel workbook template**, and leaves as **published outputs** (roster PDF and Excel, personal `.ics` calendar files) or **exchange files** (staff lending, commitments, organization rule packs). Every import is checked and previewed before it is committed. Every file in or out is recorded in the audit log.

## Excel import

### Workbook template

One workbook with one sheet per entity. The tool can generate a blank template that includes column notes and example rows using **synthetic data**.

| Sheet | Key column | Required columns (abbreviated) |
|---|---|---|
| `Departments` | `code` | name, facility, time_zone, period_length, period_anchor, week_start |
| `Holidays` | `calendar` + `date` | name, premium |
| `JobRoles` | `code` | name |
| `JobTitles` | `code` | name, default_role, default_skills (`ICU:2;TELE:2`) |
| `Skills` | `code` | name, levels (default 4), reviewable |
| `Credentials` | `code` | name, expires |
| `EmployeeTypes` | `code` | name |
| `Employees` | `employee_number` | display_name, home_department, job_title, primary_role, secondary_roles, employee_type, fte, level, supervisor_number, seniority_date, float_departments, active |
| `EmployeeSkills` | `employee_number` + `skill` | level, review_date, remove (TRUE to remove a title default) |
| `EmployeeCredentials` | `employee_number` + `credential` | valid_from, valid_to |
| `ShiftTemplates` | `department` + `code` | name, start_time, duration_hours, days_of_week, paid_hours, tags |
| `Jobs` | `department` + `code` | name, shift_templates, allowed_roles, skills_all (`ICU:3;CHARGE:2`), skills_any (`TELE:2|CSD:2`, groups separated by `;`), skills_preferred, credentials, effort_pct, min_slots, target_slots, priority, combinable, days_of_week |
| `Leave` | `employee_number` + `start` | end, category, status |
| `Availability` | `employee_number` + weekday/date | window, kind |
| `Preferences` | `employee_number` + target | kind, weight |
| `Rules` | `rule_id` | see [Rules sheet](#rules-sheet) |

Lists inside a cell (for example `tags`, `days_of_week`) are separated by semicolons, such as `Mon;Tue;Wed`.

### Rules sheet

| Column | Example |
|---|---|
| `rule_id` | `DEPT-ED-REST-10H` |
| `type` | `R-SEQ-01` |
| `scope` / `scope_ref` | `Department` / `ED-MAIN` |
| `filter` | `role=NURSE;skill=ICU:2` |
| `severity` / `weight` | `Hard` / *(blank)* |
| `params` | `min_rest_hours=10` *(key=value pairs separated by `;`)* |
| `effective_from` / `effective_to` | `2027-01-01` / *(blank)* |
| `enabled` | `TRUE` |

### Import process

```mermaid
flowchart LR
    U[Select workbook] --> P[Parse sheets]
    P --> V[Validate<br/>types, keys, references, rule params]
    V -->|errors| R[Error report<br/>workbook with error column]
    V --> D[Preview changes<br/>add / update / deactivate per sheet]
    D -->|user confirms| C[Commit in one transaction]
    C --> A[Audit entry + import summary]
```

- **FR-IMP-001 (M):** Imports SHALL be **all-or-nothing** per workbook. Any error blocks the commit.
- **FR-IMP-002 (M):** Validation SHALL cover data types, required columns, unique keys, references between sheets (for example, every `Jobs.allowed_roles` entry exists, and skill levels are within the skill's range), rule parameter schemas ([02](02-rules-catalog.md#requirements-for-every-rule-type)), and domain invariants (for example, effort in 25% steps).
- **FR-IMP-003 (M):** Errors SHALL be returned as a copy of the workbook with an `errors` column and highlighted cells. The UI shows a summary.
- **FR-IMP-004 (M):** Before committing, a preview SHALL show, for each sheet, the records that will be added, updated (field-level changes), or deactivated.
- **FR-IMP-005 (M):** Import mode is **upsert by key**. Records missing from the file are left unchanged unless the user chooses *Deactivate missing* for that sheet.
- **FR-IMP-006 (S):** Partial workbooks are allowed. For example, a workbook with only `Leave` updates leave only.
- **FR-IMP-007 (M):** CSV files SHALL be accepted for single-sheet imports, using the same columns.

## Published outputs (for staff)

Staff have no access to the tool in v1 ([00](00-overview.md#users)). These files are how they view the schedule.

| Output | Contents | Notes |
|---|---|---|
| **Roster PDF** | Department × period grid: who works which shift and job, open gaps, version number and publish timestamp | Printable. Marked *Confidential – internal use*. |
| **Roster Excel** | Same as the PDF, plus a long-format sheet (one row per assignment) | For managers to share or analyze |
| **Personal `.ics`** | One calendar file per employee with their shifts | Can be imported into Outlook. Contains only that employee's shifts. |
| **Change list** | After a repair: affected employees and their old and new shifts | For notifying people |

- **FR-EXP-001 (M):** Published outputs SHALL show leave or unavailability only as "Unavailable", never the leave category.
- **FR-EXP-002 (M):** Each output SHALL include the department, period, schedule version, and the time it was generated.
- **FR-EXP-003 (S):** Analytics export of schedule and scorecard data as Parquet or CSV (through Apache Arrow) for reporting tools. *(Deferred: Apache Arrow was removed from the core in [ADR-0012](../architecture/adr/0012-sqlite-workspace-file.md); CSV is the v1 analytics export.)*
- **FR-EXP-004 (M):** Every export SHALL be audited: who, what, and the destination file name.

## Exchange files

Exchange files are how separate workspaces (for example, two departments run by different schedulers) share staff ([ADR-0009](../architecture/adr/0009-local-first-web-and-desktop-distribution.md)). They are **versioned JSON** documents that follow a published JSON Schema in `docs/specs/schemas/` *(to be added in the low-level design)*.

| File | From → To | Contents |
|---|---|---|
| **Lending file** (`*.lend.json`) | Home department → borrowing department | Employee external key, display name, job role(s), effective skills with levels, credentials with validity dates, loan window, `max_hours`, allowed shift templates or tags, the home department's resolved rules that travel with the person (for example, max hours and rest) |
| **Commitment file** (`*.commit.json`) | Borrowing department → home department | Published assignments for borrowed staff (shift timestamps, hours), schedule version |
| **Rule pack** (`*.rules.json`) | Policy owner → all departments | Organization and facility rules, `mandatory` flags, pack ID and version |

Common envelope:

```json
{
  "format": "staffscheduler.lend",
  "format_version": 1,
  "file_id": "uuid",
  "created_at": "2027-01-02T14:00:00-05:00",
  "source": { "workspace_id": "uuid", "department": "ED-MAIN" },
  "target": { "department": "RAD-MAIN" },
  "payload": { "...": "..." },
  "sha256": "hex digest of canonical payload"
}
```

- **FR-XCH-001 (M):** On import, the tool SHALL check the format version, checksum, and target department, and SHALL reject a file that has already been applied (same `file_id`).
- **FR-XCH-002 (M):** Importing a commitment file SHALL check it against local assignments and leave. Conflicts, such as a lent employee now scheduled at home during the same hours, SHALL be listed for the user to resolve. They are never silently overwritten.
- **FR-XCH-003 (M):** Exchange files SHALL contain only the data needed for scheduling ([01](01-domain-model.md#employee), data minimization). Leave categories are never included. Blocked time is shown as "unavailable".
- **FR-XCH-004 (S):** The app SHALL remind users that exchange files contain personal data and should be shared through their organization's approved file-sharing channels. Signing files to prove who sent them is planned for a later release.
- **FR-XCH-005 (M):** A newer lending file for the same loan replaces the earlier one. A shortened window or reduced hours SHALL flag borrowed assignments that no longer fit.

## Workspace files and backup

Decision: [ADR-0012](../architecture/adr/0012-sqlite-workspace-file.md).

- **FR-WS-001 (M):** A workspace SHALL be a single SQLite file (`.ssched`) containing all data, rules, runs, candidates, schedules, change history and theme settings.
- **FR-WS-002 (M):** **Start screen:** recent workspaces, *New workspace*, *Open workspace file*, *Open sample workspace* (synthetic data).
- **FR-WS-003 (M):** **Desktop:** workspaces live at paths the user chooses. *Save as* copies the file.
- **FR-WS-004 (M):** **Web:** workspaces live in browser private storage (OPFS). *Download workspace* saves the `.ssched` file. *Open workspace file* imports one.
- **FR-WS-005 (M):** Reopening a workspace SHALL restore the last state: the selected department and period, existing runs and candidates, and drafts.
- **FR-WS-006 (S):** Optional passphrase protection: SQLCipher on desktop, encryption on download for the web ([NFR-SEC-002](07-non-functional.md#privacy-and-security)).
- **FR-EXP-010 (M):** Backup means downloading or copying the workspace file. Opening a file SHALL check integrity (`PRAGMA integrity_check`) and schema version before use ([NFR-REL-004](07-non-functional.md#reliability)).
