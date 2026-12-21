# 00 — Product Overview

| | |
|---|---|
| **Status** | Draft v0.2 — local-first public tool |
| **Last updated** | 2026-12-21 |
| **Related** | [Architecture](../architecture/README.md) · [ADRs](../architecture/adr/README.md) |

## Summary

Staff Scheduler is a **free, open-source, local-first workforce scheduling tool**. You can use it in a web browser, where everything runs on your device, or install it as a desktop app for Windows or Linux.

You load employees, departments, job roles, skills, jobs, shifts and rules, either by hand or from an Excel workbook. The tool then uses an optimization solver to generate **several candidate schedules** for a period of your choosing, such as one or two months. Each candidate has a **scorecard** covering coverage, workload, rest between shifts and fairness. You compare the candidates, accept the best one, and adjust it by hand. When someone calls out, the tool proposes **repaired schedules** that change as little as possible.

Your work is saved in a **workspace file** that you own. You can reopen it later or download the roster as Excel. **No data ever leaves your device.**

## Problem

Schedulers often build rosters by hand in spreadsheets. That makes it hard to:

- apply department, employee-type and labor rules consistently
- match the right **role and skill combination** to each job
- share weekends, nights and holidays fairly
- split a person's shift across several part-time jobs ("fractional" jobs)
- react quickly and fairly when someone calls out
- explain *why* a schedule looks the way it does

## Product principles

1. **Local-first and private.** All computation and storage happen on the user's device. There are no accounts, telemetry or servers ([ADR-0009](../architecture/adr/0009-local-first-web-and-desktop-distribution.md)).
2. **Quick, simple, downloadable.** Open a URL and start, or install a desktop app. Excel goes in and Excel comes out.
3. **People decide, the solver suggests.** The tool proposes options and repairs. A user always accepts them before they take effect.
4. **Rules are data.** Users configure a fixed catalog of rule types. They never write code or scripts ([ADR-0006](../architecture/adr/0006-rules-as-typed-data.md)).
5. **Every schedule is explainable and scored.** Solver output, repairs and manual edits all get the same scorecard ([ADR-0007](../architecture/adr/0007-shared-scoring-engine-wasm.md)).
6. **Choose your solver.** The best solver available on each platform is used by default, and users can pick another ([ADR-0011](../architecture/adr/0011-pluggable-solver-backends.md)).
7. **Modern and brandable.** Polished UI, light and dark mode, and organization branding through theme files ([ADR-0013](../architecture/adr/0013-theming-design-tokens-and-branding.md)).

## Users

| Persona | Role |
|---|---|
| **Scheduler** | Maintains data and rules, generates candidates, edits drafts, records call-outs. The primary user. |
| **Manager** | Reviews and accepts candidates and repairs, publishes schedules. Often the same person as the Scheduler, since it's a single-user tool. |
| **Staff member** | Receives published outputs (roster Excel or PDF, personal `.ics` calendar file). Doesn't use the tool. |
| **Peer scheduler** | Uses their own workspace. Lends or borrows staff through exchange files. |
| **Policy owner** | Optionally publishes organization-wide rule packs and brand packs as files. |

There are no enforced roles in v1. A workspace belongs to whoever holds the file.

## Scope

### In scope (v1)

- Web app (static, works offline as an installable PWA, a Progressive Web App) and desktop apps for Windows and Linux, all from one codebase.
- **Workspaces**: SQLite files that are saved automatically and can be reopened, downloaded and opened again from disk. A start screen lists recent workspaces.
- Multiple departments per workspace, each with its own shifts, jobs, calendar, planning period and rules.
- Workforce data: employees, hierarchy, **job titles, job roles, skills with proficiency levels, credentials with expiry**, employee types, leave, availability, preferences.
- Demand: shift templates and jobs with **role + skill requirements** and **fractional effort**.
- Layered rule catalog with hard and soft rules ([02](02-rules-catalog.md)).
- Candidate generation for a period the user chooses (1 week up to 3 months), using profiles and a minimum difference between candidates ([03](03-scheduling-engine.md)).
- **Solver selection**: heuristic solver everywhere; CP-SAT on desktop; more solvers later.
- Scorecard and side-by-side comparison ([04](04-scorecard.md)).
- Manual editing with live re-scoring, call-out repair.
- Excel import and export, roster outputs, `.ics` files, lending and commitment exchange files ([05](05-import-export-exchange.md)).
- Light, dark and system modes. Brand packs in phase 2.

### Out of scope (v1)

| Item | Notes |
|---|---|
| Server, accounts, cloud sync, real-time collaboration | Conflicts with local-first. Revisit through an ADR if needed. |
| HR, timekeeping or EHR (electronic health record) integrations | External keys in the data model keep this possible later |
| Staff self-service | Staff receive files |
| Notifications (email, chat) | Users distribute outputs themselves |
| Automatic call-out reassignment | Always suggest-and-accept |
| macOS desktop build | Deferred because of Apple signing cost. The web app works on macOS. |
| Payroll, time and attendance | Not planned |

## Document map

| Spec | Contents |
|---|---|
| [01 — Domain model](01-domain-model.md) | Entities, role + skill model, invariants |
| [02 — Rules catalog](02-rules-catalog.md) | Rule types, parameters, inheritance |
| [03 — Scheduling engine](03-scheduling-engine.md) | Pipeline, solver backends, candidates, repair |
| [04 — Scorecard](04-scorecard.md) | Metrics, composite score, comparison |
| [05 — Import, export and exchange](05-import-export-exchange.md) | Excel, outputs, exchange files, workspace files |
| [06 — Workflows and UI](06-workflows-ui.md) | Flows, screens, theming |
| [07 — Non-functional requirements](07-non-functional.md) | Platforms, performance, privacy, reliability |

## Requirement IDs

- `FR-<AREA>-NNN` for functional requirements. Areas: `DOM`, `RUL`, `GEN`, `REP`, `SCO`, `IMP`, `EXP`, `XCH`, `WF`, `WS` (workspace), `UI`.
- `NFR-<AREA>-NNN` for non-functional requirements. Areas: `PERF`, `SEC`, `REL`, `OPS`, `USE`.
- Priority uses **MoSCoW**: **M**ust, **S**hould, **C**ould, **W**on't (this release). Never renumber an ID. Mark dropped requirements *Withdrawn*.

## Assumptions

| ID | Assumption | Impact if wrong |
|---|---|---|
| A-01 | One person edits a workspace at a time. | Collaboration would need a server. |
| A-02 | The largest department has about 2,000 employees. A typical one has about 500. | Solver decomposition needed |
| A-03 | Users run on their own devices. The app recommends device encryption for real staff data. | — |
| A-04 | Fractional effort uses 25% steps. A split shift stays within one job role and one department. | Model changes |
| A-05 | Fairness looks back over the last 3 closed periods (configurable). | Low |
| A-06 | Each department plans in a single time zone. | Multi-zone handling |
| A-07 | Each employee has one home department. | Exchange design |
| A-08 | Skills have proficiency levels 1–4 (Novice, Competent, Proficient, Expert). | Can collapse to yes/no |
| A-09 | Jobs can require skills as "all of" plus optional "any of" groups, and can list preferred skills (soft). | Simpler matching |
| A-10 | Job titles supply a default role and skill set, which can be overridden per employee. | Import mapping |
| A-11 | One skill and credential catalog per workspace, shared by all departments in it. Department-specific skills (for example, unit orientation) are ordinary catalog entries. | Per-department catalogs |

## Open questions

| ID | Question |
|---|---|
| Q-01 | Should the web build offer optional workspace encryption if a reliable encrypted SQLite build for WASM appears? ([ADR-0012](../architecture/adr/0012-sqlite-workspace-file.md)) |
| Q-02 | Do union or collective-bargaining rules require rule types beyond [02](02-rules-catalog.md)? Community input wanted. |
| Q-03 | License confirmation ([ADR-0014](../architecture/adr/0014-open-source-license.md), Proposed). |

## Glossary

| Term | Meaning |
|---|---|
| **Workspace** | A SQLite file holding one or more departments and all their data, runs and schedules |
| **Department** / **scheduling unit** | The unit a schedule is built for |
| **Home department** | The department that owns an employee's record |
| **Job title** | HR label, for example "RN II", that maps to a default role and skills |
| **Job role** | Scheduling family, for example Nurse, Operator or Security. Called *classification* in v0.1. |
| **Skill** | A competency with a proficiency level, for example ICU care at level 3 |
| **Credential** | A license or certification with validity dates, for example BLS |
| **Employee type** | Full-time, Part-time, Per-diem/PRN, Contractor, Agency, Temporary |
| **Shift template / instance** | A recurring time window / that window on a specific date |
| **Job** | Work needed during a shift: allowed roles, skill and credential requirements, effort %, slots |
| **Effort** | The share of a person's shift a job uses (25, 50, 75 or 100%) |
| **Assignment** | An employee doing a job in a shift instance at a given effort |
| **Run / Candidate** | One generation request / one proposed schedule it produced |
| **Profile** | A named set of objective weights, for example "Fairness first" |
| **Solver backend** | An optimization engine plugged in through the solver registry |
| **Scorecard** | The standard set of metrics computed for any schedule |
| **Call-out / Repair** | An absence after publication / a proposed fix that changes as little as possible |
| **Lending / commitment file** | Exchange files used to share employees between workspaces |
| **Rule pack / Brand pack** | Importable files of organization rules / of theme and branding |
