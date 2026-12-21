# 04 — Scorecard

| | |
|---|---|
| **Status** | Draft v0.2 |
| **Depends on** | [01](01-domain-model.md), [02](02-rules-catalog.md) |
| **Decision** | [ADR-0007 — Shared scoring engine in WASM](../architecture/adr/0007-shared-scoring-engine-wasm.md) |

## Summary

Every schedule gets the same **scorecard**, whether it came from the solver, a call-out repair, or manual edits. The scorecard is computed by one **scoring engine** that is separate from the solver. That engine also runs in the UI as WebAssembly (WASM), so manual edits are re-scored instantly. The scorecard shows the individual metrics, a configurable **0–100 composite score**, and a flag for candidates that are worse than another on every metric (**dominated**).

## Principles

- **FR-SCO-001 (M):** Scoring SHALL depend only on (snapshot, schedule). It SHALL NOT use solver internals.
- **FR-SCO-002 (M):** The same scoring code SHALL run natively (engine, exports) and in the browser UI (WASM). Given the same inputs, it SHALL produce the same numbers.
- **FR-SCO-003 (M):** If a schedule breaks a hard rule, its composite score SHALL show as **Invalid**. All other metrics are still displayed.

## Metrics

**Peer group** = employees in the same department, job role and employee type, scheduled in the period. Per-person counts are normalized by FTE where noted.

| ID | Category | Metric | Definition | Better |
|---|---|---|---|---|
| M-COV-1 | Coverage | Effort coverage % | Σ assigned effort ÷ Σ required effort (`min_slots` × `effort_pct`) | ↑ |
| M-COV-2 | Coverage | Unfilled slots | Number of slots below `min_slots`, weighted by priority (Critical ×3, Standard ×1, Optional ×0.25) | ↓ |
| M-COV-3 | Coverage | Target attainment % | Σ assigned ÷ Σ target effort | ↑ |
| M-COV-4 | Coverage | Partial utilization | Number of employee-shifts with less than 100% effort assigned | ↓ |
| M-WRK-1 | Workload | Max shifts per person | Max over employees (also shown: min, mean, standard deviation) | ↓ (spread) |
| M-WRK-2 | Workload | Target-hours deviation | Mean of \|hours − FTE target\| | ↓ |
| M-WRK-3 | Workload | Overtime | Total overtime hours and number of people with overtime (R-HRS-06) | ↓ |
| M-RST-1 | Rest | Minimum gap between shifts | Smallest rest between two shifts for any employee, in hours | ↑ |
| M-RST-2 | Rest | Short-rest count | Number of rest gaps below the soft threshold | ↓ |
| M-RST-3 | Rest | Longest consecutive run | Max consecutive working days for any employee | ↓ |
| M-FAI-1 | Fairness | Weekend fairness | Jain's index over weekends per FTE, by peer group, **including history** | ↑ |
| M-FAI-2 | Fairness | Night fairness | Jain's index over nights per FTE | ↑ |
| M-FAI-3 | Fairness | Holiday fairness | Jain's index over holidays per FTE (12-month history) | ↑ |
| M-FAI-4 | Fairness | Hours fairness | Jain's index over hours ÷ FTE target | ↑ |
| M-PRF-1 | Preferences | Requests honored % | Day-off requests honored ÷ total | ↑ |
| M-PRF-2 | Preferences | Preference score % | Weighted preferred/avoided shifts satisfied | ↑ |
| M-SKL-1 | Skills | Preferred-skill match % | Slots with a preferred skill (R-PREF-04) filled by someone who has it ÷ slots with a preferred skill | ↑ |
| M-SKL-2 | Skills | Over-qualification | Σ (employee level − required level) beyond `max_level_gap` (R-COST-02) | ↓ |
| M-STB-1 | Stability | Changes vs baseline | Number of assignments added, removed, or moved compared with the published version (repairs and re-solves only) | ↓ |
| M-STB-2 | Stability | People affected | Number of employees whose schedule changed | ↓ |
| M-CST-1 | Cost | Weighted labor cost index | Σ hours × employee-type cost × overtime multiplier (R-COST-01), relative to an all-straight-time baseline | ↓ |
| M-VIO-1 | Validity | Hard breaches | Number of hard-rule breaches (must be 0 for solver output) | ↓ |
| M-VIO-2 | Validity | Soft breaches | Number of soft-rule breaches, with penalty totals by rule | ↓ |

### Jain's fairness index

For values x₁…xₙ in a peer group:

```
J = (Σ xᵢ)² / (n · Σ xᵢ²)
```

- J ranges from 1/n (one person carries everything) to 1.0 (perfectly even).
- If n ≤ 1 or Σ xᵢ = 0, J = 1.0, because there is nothing to share unfairly.
- The department-level figure is the average across peer groups, weighted by headcount. The breakdown for each peer group stays visible.
- *Why Jain's index rather than the Gini coefficient:* it reads directly as "how even," on a 0–1 scale where higher is better, which managers found easier to interpret. The Gini coefficient MAY be shown as a secondary measure.

## Composite score

- **FR-SCO-010 (M):** Each metric SHALL be converted to a 0–1 **sub-score** using a department-configured mapping: a *threshold* (scores 0 at or beyond this value) and a *target* (scores 1 at or better than this value), linear in between.
- **FR-SCO-011 (M):** **Composite = 100 × Σ(wᵢ × subᵢ) ÷ Σ wᵢ**, using department-configurable weights per metric. The tool ships recommended defaults for each department type.
- **FR-SCO-012 (M):** The composite score SHALL always be shown alongside its category breakdown. The UI SHALL NOT show the composite alone.

## Comparison

- **FR-SCO-020 (M):** Side-by-side view of 2–6 candidates: metrics as rows, candidates as columns, with the best value in each row highlighted.
- **FR-SCO-021 (M):** **Dominance flag:** mark any candidate that is no better than another on every metric and worse on at least one.
- **FR-SCO-022 (M):** **Difference view** between any two candidates: assignments added, removed, or moved, filterable by employee, shift, or job.
- **FR-SCO-023 (S):** Per-employee breakdown: hours, shifts, weekends, nights, rest gaps, preferences honored, and the trend compared with their history.
- **FR-SCO-024 (S):** Plain-language metric help in the UI (see *Training* in [06](06-workflows-ui.md#training-and-change-management)).

## Performance

- **NFR-PERF-010 (M):** Re-scoring after one manual edit SHALL take ≤ 200 ms in the UI for a 500-employee, 1-month department ([07](07-non-functional.md)). Incremental scoring is allowed if full re-scoring is too slow.
