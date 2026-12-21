# 03 — Scheduling Engine

| | |
|---|---|
| **Status** | Draft v0.2 — pluggable solvers |
| **Depends on** | [01](01-domain-model.md), [02](02-rules-catalog.md), [04](04-scorecard.md) |
| **Decisions** | [ADR-0011 — Pluggable solvers](../architecture/adr/0011-pluggable-solver-backends.md) · [ADR-0009 — Local-first distribution](../architecture/adr/0009-local-first-web-and-desktop-distribution.md) |

## Summary

The engine turns a **frozen input snapshot** (one department, one period) into **several candidate schedules**. Each candidate meets every hard rule. Candidates differ in how they trade off soft rules, because each is solved with a different **profile** and must differ from the others by a minimum amount. The same engine **repairs** published schedules after a call-out, keeping changes to a minimum. Every result includes reasons for unfilled slots and a scorecard.

## Run inputs (snapshot)

- **FR-GEN-001 (M):** A run SHALL work on an immutable **snapshot** of everything below. The snapshot's hash, the engine and solver versions, the parameters, and the random seed SHALL be stored with the run.

| Input | Source |
|---|---|
| Department(s), period, shift instances | [01](01-domain-model.md) |
| Jobs and demand overrides | [01](01-domain-model.md#job) |
| Employees: home staff plus borrowed staff (with loan limits) | [01](01-domain-model.md#loan-cross-department) |
| Effective rules for each employee | [02](02-rules-catalog.md#resolution-and-inheritance) |
| Leave, availability, preferences | [01](01-domain-model.md#supply) |
| Locked assignments | Draft or published schedule |
| External commitments (lent staff working elsewhere) | Imported commitment files |
| Fairness history (closed periods within the lookback) | Store |

## Pipeline

```mermaid
flowchart LR
    A[Snapshot] --> B[Validate<br/>rules + data]
    B -->|contradictions| X[Block run<br/>with reasons]
    B --> C[Capacity pre-check<br/>per role/skill/shift]
    C --> D[Build model<br/>variables + hard constraints]
    D --> D2[Compile problem index<br/>eligibility, conflicts]
    D2 --> E{For each profile}
    E --> F[Set objective<br/>+ diversity cuts]
    F --> G[Selected backend solves<br/>time-limited, in a worker]
    G --> H[Check hard rules<br/>independently]
    H --> I[Score + explain]
    I --> E
    E --> J[Candidates ready]
```

1. **Validate (FR-GEN-002, M).** Data integrity and rule contradictions ([FR-RUL-004](02-rules-catalog.md#resolution-and-inheritance)). Problems block the run.
2. **Capacity pre-check (FR-GEN-003, S).** For each role, skill requirement and shift, compare required effort with the eligible available capacity. Report likely shortfalls *before* solving, for example "Night RN demand 14 slots/week; only 11 eligible after leave."
3. **Build the model and compile the problem index (FR-GEN-005, M).** The snapshot is compiled into dense in-memory structures: integer IDs, an eligibility matrix (role, skill level, credential validity, leave), a precomputed table of conflicting shift pairs (overlap, rest, sequences that aren't allowed), and running totals that are updated incrementally. **No database access happens during solving.** Then build the model. Create decision variables only for eligible (employee, shift instance, job) triples, at the job's effort. Hard rules become constraints. Soft rules become weighted penalty terms. Coverage below `min_slots` is allowed but heavily penalized, so the solver always returns a schedule and reports unfilled slots rather than failing.
4. **Solve each profile.** The selected backend ([Solver backends](#solver-backends)) solves with the profile's objective, the diversity constraints and a time limit. Profiles run in parallel: one Web Worker each on the web, threads on desktop.
5. **Check independently (FR-GEN-004, M).** Re-check each candidate with the rule checkers ([FR-RUL-010](02-rules-catalog.md#requirements-for-every-rule-type)). Any hard breach is a defect. The candidate is withheld and the problem logged.
6. **Score and explain.** Compute the scorecard ([04](04-scorecard.md)) and reason codes for unfilled slots.

## Profiles

A **profile** is a named set of weights over soft-rule categories. Rule-level `weight`s are multiplied by the profile's category multiplier.

| Profile (default set) | Emphasis |
|---|---|
| **Balanced** | Default weights |
| **Coverage first** | Fill target slots, minimize partial use |
| **Fairness first** | Weekend, night, and holiday balance; hours balance |
| **Cost saver** | Minimize overtime and agency hours |
| **Preferences first** | Honor requests and preferred shifts |

- **FR-GEN-010 (M):** A run SHALL produce **N candidates** (default 4, configurable 1–6) from the department's selected profiles.
- **FR-GEN-011 (S):** Departments SHALL be able to define custom profiles and choose a default set.
- **FR-GEN-012 (C):** A *Quick draft* candidate from the greedy baseline solver MAY be included for speed and comparison. It is labeled as non-optimized.

## Diversity

- **FR-GEN-020 (M):** Each candidate SHALL differ from every earlier candidate in the same run by at least **D%** of assignments (default 15%). The difference is measured as the share of (employee, shift instance, job) assignments that differ.
- **FR-GEN-021 (M):** If the diversity requirement can't be met within the time limit, the engine SHALL relax D step by step, and report the difference actually achieved for each candidate.
- **FR-GEN-022 (M):** The engine SHALL NOT present two candidates where one is no better on any metric and worse on at least one (*dominated*) without flagging it ([04](04-scorecard.md#comparison)).

## Time limits, progress, reproducibility

- **FR-GEN-030 (M):** Each candidate solve has a time limit (default 60 s). The run has an overall budget. Both are configurable per department.
- **FR-GEN-031 (M):** The UI SHALL show progress (current candidate, best objective so far, elapsed time) and allow cancellation. A cancelled run keeps the candidates already finished.
- **FR-GEN-032 (M):** Each candidate SHALL report the solver status (`Optimal`, `Feasible`, `TimeLimit`) and, where available, the optimality gap.
- **FR-GEN-033 (S):** Given the same snapshot, seed, parameters, and engine version, results SHOULD be reproducible. Where a backend is non-deterministic (for example, multi-threaded CP-SAT), the stored inputs SHALL still make it possible to re-solve and compare.

## Manual editing and partial re-solve

- **FR-GEN-040 (M):** In a Draft, users can add, remove, or move assignments and lock or unlock them. Each edit is checked **immediately**: hard-rule breaches are blocked, and soft-rule breaches are flagged with their score impact ([04](04-scorecard.md)).
- **FR-GEN-041 (M):** **Fill remaining** re-solves only the unlocked and unfilled parts of a Draft. Locked assignments stay fixed.

## Explainability

- **FR-GEN-050 (M):** Every unfilled slot SHALL have **reason codes** summarizing why the candidates were blocked. For example: `ROLE_NOT_ALLOWED`, `SKILL_MISSING`, `SKILL_LEVEL_LOW`, `CREDENTIAL_EXPIRED` ([FR-DOM-026](01-domain-model.md#eligibility)), `ON_LEAVE (n)`, `REST_RULE (n, rule id)`, `MAX_HOURS (n, rule id)`, `ALREADY_ASSIGNED (n)`, `LOAN_LIMIT (n)`.
- **FR-GEN-051 (M):** For any assignment or slot, the user SHALL be able to ask **"Why not this person?"** and get the specific rules that block that employee.
- **FR-GEN-052 (S):** Each candidate SHALL list the soft-rule breaches it accepted, grouped by rule, with their penalty contribution.

## Call-out repair

Recording a call-out ([06](06-workflows-ui.md#call-out)) creates a **repair run** on the current published (or draft) version.

```mermaid
sequenceDiagram
    actor S as Scheduler
    participant UI
    participant E as Engine
    participant St as Store
    S->>UI: Record call-out (employee, shift/date range, category)
    UI->>St: Save call-out + mark affected assignments
    UI->>E: Repair run (snapshot + frozen set)
    E->>E: Level 1: fill gaps from free capacity
    E->>E: Level 2: allow ≤ K moves within ±1 day
    E->>E: Level 3: re-optimize rest of period (stability-weighted)
    E-->>UI: 2–3 repair options + scorecards + change lists
    S->>UI: Compare and accept option (or leave unfilled)
    UI->>St: New published version + audit entries
    UI-->>S: Changed-staff list for re-distribution
```

- **FR-REP-001 (M):** A repair SHALL freeze: everything in the past, shifts already in progress, locked assignments, and any assignment outside the current *repair radius*.
- **FR-REP-002 (M):** Repairs SHALL escalate through radius levels. **Level 1:** assign only free, eligible capacity. **Level 2:** additionally move up to K other assignments (default 3) within ±1 day. **Level 3:** re-optimize the rest of the period with a high `R-STAB-01` weight.
- **FR-REP-003 (M):** A repair SHALL return **2–3 options**, ideally from different radius levels or candidate pools (float pool, PRN, overtime). Each option has a scorecard with **Stability** shown prominently, plus a list of people affected.
- **FR-REP-004 (M):** Nothing changes until a user accepts an option. Accepting one creates a new schedule version ([FR-DOM-040](01-domain-model.md#schedule-period-lifecycle)) and audit entries.
- **FR-REP-005 (M):** The user may choose **leave unfilled** with a comment. The slot then stays as an open gap on the roster.
- **FR-REP-006 (S):** Candidate order for Level 1 SHALL follow department policy. Default: float pool → PRN/per-diem → part-time below target hours → overtime → agency.

## Multiple departments and shared staff

- **FR-GEN-060 (M):** Departments in the **same workspace** that share employees SHALL be solved jointly when the combined model is within size limits. Otherwise they are solved one after another, in a priority order the user sets. Each department's assignments become fixed commitments for the next.
- **FR-GEN-061 (M):** Staff borrowed from **other workspaces** are limited by their loan window, `max_hours`, and allowed shifts. Staff lent out are blocked during their imported commitments ([05](05-import-export-exchange.md#exchange-files)).
- **FR-GEN-062 (M):** An employee's hours rules SHALL count hours across all departments the workspace knows about, including imported commitments.

## Solver backends

Decision: [ADR-0011](../architecture/adr/0011-pluggable-solver-backends.md).

- **FR-GEN-070 (M):** Solvers SHALL be pluggable adapters behind a common `Solver` interface. Each declares a **capability descriptor**: platforms (`web`, `desktop`), supported rule types (hard and soft), warm start and repair support, whether it can prove optimality, and its license.
- **FR-GEN-071 (M):** A **solver registry** SHALL list the backends available in the running build. For the current rule set, it reports which backends are **eligible**: every enabled hard rule supported. Backends that are present but ineligible are shown with the reason.
- **FR-GEN-072 (M):** The run dialog SHALL offer **Auto** (the default) and each eligible backend. Auto picks CP-SAT on desktop when it's eligible, and otherwise the heuristic backend.
- **FR-GEN-073 (M):** If the selected backend doesn't support an enabled **soft** rule, the run SHALL warn the user before starting and list the rule in the candidate's notes.
- **FR-GEN-074 (S):** **Compare solvers** mode SHALL generate candidates for the same profile with two or more backends, compared on the standard scorecard.
- **FR-GEN-075 (M):** Every backend's output SHALL pass the independent checkers ([FR-GEN-004](#pipeline)).
- **FR-GEN-076 (M):** Model building SHALL be backend-neutral. Backend-specific code lives only in its adapter.

| Backend | Web | Desktop | Repair / warm start | Proves optimality | Phase |
|---|---|---|---|---|---|
| Heuristic local search (pure Rust) | ✅ | ✅ | ✅ | ❌ | v1 (M) |
| OR-Tools CP-SAT | ❌ | ✅ | ✅ (hints, fixed variables) | ✅ | v1 (M) |
| HiGHS (MILP) | ⚠️ evaluate | ✅ | Partial | ✅ (for the linear model) | v1.x (S) |
| Pumpkin (Rust constraint programming) | ⚠️ spike | ✅ | ✅ | ✅ | Spike (C) |
| Gurobi / CPLEX (user's own license) | ❌ | ✅ | ✅ | ✅ | Later (C) |

The greedy constructor provides the heuristic's starting schedule, the *Quick draft* option ([FR-GEN-012](#profiles)), and a test oracle.
