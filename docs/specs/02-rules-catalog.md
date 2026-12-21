# 02 — Rules Catalog

| | |
|---|---|
| **Status** | Draft v0.2 |
| **Depends on** | [01 — Domain model](01-domain-model.md) |
| **Decision** | [ADR-0006 — Rules as typed data](../architecture/adr/0006-rules-as-typed-data.md) |

## Summary

Departments configure scheduling policy by **enabling rule types from a fixed catalog and setting their parameters**. They don't write code or scripts. Each rule is **hard** (never broken) or **soft** (weighted and broken only when needed). Rules are inherited along a scope chain, **Organization → Facility → Department → Employee type → Employee**, and the most specific rule wins. Organization rules marked *mandatory* can be tightened at lower levels but never loosened.

## Rule instance model

| Field | Notes |
|---|---|
| `rule_id` | Stable external key, for example `DEPT-ED-REST-10H` |
| `type` | A catalog type ID, for example `R-SEQ-01` |
| `scope` | `Organization`, `Facility`, `Department`, `EmployeeType`, `Employee` |
| `scope_ref` | Facility name, department code, employee type code, or employee number |
| `filter` | Optional narrowing: job role, skill (with minimum level), credential, shift tag, or hierarchy level |
| `severity` | `Hard` or `Soft` (each type lists which it allows) |
| `weight` | 1–100, soft rules only. Profiles scale it ([03](03-scheduling-engine.md#profiles)). |
| `params` | Typed parameters for that rule type |
| `mandatory` | Organization or facility scope only. Can be tightened, never loosened. |
| `effective_from`, `effective_to` | Rules take effect by date |
| `enabled` | |
| `source` | `Local` or `RulePack:<pack id>@<version>` |

## Resolution and inheritance

- **FR-RUL-001 (M):** For each (employee, rule type, filter), the **effective rule** is the enabled rule with the most specific scope, in this order: Employee > EmployeeType > Department > Facility > Organization.
- **FR-RUL-002 (M):** If a broader rule is `mandatory`, a more specific rule of the same type SHALL only be accepted if it is **at least as strict**. Each rule type defines what "stricter" means, for example a higher minimum rest or a lower maximum hours. Looser overrides SHALL be rejected with a validation error.
- **FR-RUL-003 (M):** The tool SHALL show the **effective rules** for any employee, including where each one came from (its scope and rule ID).
- **FR-RUL-004 (M):** The tool SHALL check for contradictions before every run. Examples: min hours greater than max hours, or a required pattern that is impossible within the period. Contradictions SHALL block the run and point to the rules involved.
- **FR-RUL-005 (S):** Organization rule packs SHALL be importable as files ([05](05-import-export-exchange.md#exchange-files)). Their rules are read-only locally, apart from enabling them.
- **FR-RUL-006 (M):** Every rule change SHALL be audited (who, when, old value, new value).

## Built-in rules (always on, not configurable)

These are the global invariants from [01](01-domain-model.md#global-invariants), INV-1 to INV-6: no overlapping assignments, effort ≤ 100%, role + skill + credential eligibility ([FR-DOM-025](01-domain-model.md#eligibility)), leave and unavailability respected, active employees only, loan limits respected.

## Catalog

**Severity key:** **H** = hard allowed, **S** = soft allowed. Each window parameter accepts `Day`, `Week`, `Period`, or `Rolling(N days)`.

### Coverage

| Type | Name | Parameters | Sev. | Stricter = | Example |
|---|---|---|---|---|---|
| R-COV-01 | Job coverage | *(from `Job.min_slots` / `target_slots`)* | H (min) / S (target) | — | Lobby needs 1 slot at 50% on every Day shift |
| R-COV-02 | Skill mix | `skill`, `min_level`, `min_count`, shift filter | H/S | higher `min_count` or `min_level` | At least 1 person with `CHARGE ≥ 2` on every shift |
| R-COV-05 | Credential mix | `credential`, `min_count`, shift filter | H/S | higher | At least 2 people with valid `ACLS` per Night shift |
| R-COV-03 | Level presence | `min_level`, `min_count`, shift filter | H/S | higher | At least 1 `Lead` per Night shift |
| R-COV-04 | Max staffing | `max_count`, job or shift filter | H/S | lower | Never more than 6 RNs on Day shift |

### Eligibility

| Type | Name | Parameters | Sev. | Stricter = | Example |
|---|---|---|---|---|---|
| R-ELG-01 | Employee-type restriction | `employee_type`, forbidden jobs, roles, skills or shift tags | H | more forbidden | Contractors may not hold `Charge` jobs |
| R-ELG-02 | Shift-tag restriction | `employee filter`, forbidden tags | H/S | more forbidden | Staff in orientation: no `Night` |
| R-ELG-03 | Department float eligibility | *(from `Employee.float_departments` and loans)* | H | — | Built-in check, listed here for explainability |

### Hours and workload

| Type | Name | Parameters | Sev. | Stricter = | Example |
|---|---|---|---|---|---|
| R-HRS-01 | Max hours | `max_hours`, `window` | H/S | lower | Contractor ≤ 40 h/week |
| R-HRS-02 | Min hours | `min_hours`, `window` | H/S | higher | Everyone ≥ 24 h per period |
| R-HRS-03 | Target hours (FTE) | `tolerance_hours`, `window = Period` | S | lower tolerance | Within ±4 h of FTE × standard hours |
| R-HRS-04 | Max shifts | `max_shifts`, `window` | H/S | lower | ≤ 5 shifts/week |
| R-HRS-05 | Min shifts | `min_shifts`, `window` | H/S | higher | Per-diem ≥ 2 shifts/period to stay active |
| R-HRS-06 | Overtime threshold | `threshold_hours`, `window` | S (cost) | lower | Hours above 40/week count as overtime |

### Sequencing and rest

| Type | Name | Parameters | Sev. | Stricter = | Example |
|---|---|---|---|---|---|
| R-SEQ-01 | Minimum rest | `min_rest_hours` | H/S | higher | ≥ 10 h between shifts |
| R-SEQ-02 | No back-to-back shifts | — *(rest = 0 across consecutive templates)* | H/S | — | Can't work Evening and then Night straight after |
| R-SEQ-03 | Max consecutive days | `max_days` | H/S | lower | ≤ 5 working days in a row |
| R-SEQ-04 | Forbidden sequence | `from_tag`, `to_tag`, `within_hours` | H/S | larger window | No `Night` followed by `Day` within 24 h |
| R-SEQ-05 | Days off after nights | `after_n_nights`, `min_days_off` | H/S | higher | After 3 nights, 2 days off |
| R-SEQ-06 | Max shifts per day | `max = 1` | H | lower | One shift instance per calendar day |
| R-SEQ-07 | Max consecutive of tag | `tag`, `max_count` | H/S | lower | ≤ 4 nights in a row |

### Fairness

Fairness rules compare **peers**: employees in the same department, job role and employee type, normalized by FTE. They read **history** from closed periods, over a lookback of `lookback_periods` (default 3, [A-05](00-overview.md#assumptions)).

| Type | Name | Parameters | Sev. | Example |
|---|---|---|---|---|
| R-FAIR-01 | Weekend cap | `max_weekends`, `per_n_weeks` | H/S | ≤ 2 weekends per 4 weeks |
| R-FAIR-02 | Weekend balance | `lookback_periods` | S | Spread weekends evenly across peers |
| R-FAIR-03 | Night balance | `lookback_periods` | S | Spread `Night` shifts evenly |
| R-FAIR-04 | Holiday balance | `lookback_periods` (default 12 months) | S | Rotate holidays |
| R-FAIR-05 | Hours balance | — | S | Even hours relative to FTE |
| R-FAIR-06 | Weekend pattern | `pattern = EveryOther` | H/S | Every-other-weekend rotation |

### Preferences

| Type | Name | Parameters | Sev. | Example |
|---|---|---|---|---|
| R-PREF-01 | Honor day-off requests | *(from `Preference`)* | S | |
| R-PREF-02 | Preferred / avoided shifts | *(from `Preference`)* | S | |
| R-PREF-03 | Pending leave | `treat_as = Soft \| Ignore` | S | Avoid scheduling over pending leave |
| R-PREF-04 | Preferred skills | *(from `Job.skills_preferred`)*, `weight` | S | Favor `PEDS ≥ 2` on the pediatric overflow job |

### Cost and stability

| Type | Name | Parameters | Sev. | Example |
|---|---|---|---|---|
| R-COST-01 | Labor cost weighting | relative cost per employee type, overtime multiplier | S | Agency = 2.0, overtime = 1.5 |
| R-COST-02 | Avoid over-qualification | `max_level_gap`, `weight` | S | Prefer a level-2 nurse over a level-4 expert for a job that needs level 2, keeping experts free for jobs that need them |
| R-STAB-01 | Minimize changes | `weight` *(applies to repairs and re-solves only)* | S | Penalize moving published assignments |

## Requirements for every rule type

Each catalog type SHALL provide all of the following. This is what makes a rule type complete and testable (see the [`add-rule-type` skill](../../.claude/skills/add-rule-type/SKILL.md)):

1. **A typed parameter schema** with validation, so bad values are rejected on import and in the UI.
2. **A "stricter" comparison**, for mandatory-rule checking ([FR-RUL-002](#resolution-and-inheritance)).
3. **Solver encodings**: a hard constraint, a soft penalty, or both, in the solver-neutral model. Each backend adapter declares whether it supports the rule type ([ADR-0011](../architecture/adr/0011-pluggable-solver-backends.md)). The heuristic backend must support **every** rule type.
4. **A checker**: an independent function that finds breaches in a finished schedule. The scorecard, manual-edit checks, and tests use it ([04](04-scorecard.md)).
5. **Explanation text**: plain-language messages for breaches and for blocked candidates, for example "Jordan Sample cannot take this shift: only 8 h rest after previous shift (rule DEPT-ED-REST-10H requires 10 h)".
6. **An Excel representation** ([05](05-import-export-exchange.md#rules-sheet)).
7. **Tests**: at least one feasible and one infeasible synthetic scenario, plus a solver ↔ checker agreement test.

- **FR-RUL-010 (M):** For any solver output, the solver encoding and the checker SHALL agree. Any hard breach the checker finds in a solver candidate is a defect.
