# ADR-0004: Google OR-Tools CP-SAT as the primary solver

| | |
|---|---|
| **Status** | Superseded by [ADR-0011](0011-pluggable-solver-backends.md) |
| **Date** | 2026-12-21 |
| **Deciders** | Product owner, lead engineer |
| **Specs** | [03 — Scheduling engine](../../specs/03-scheduling-engine.md), [FR-GEN-070..072](../../specs/03-scheduling-engine.md#solver-backends) |

## Context

- Scheduling is combinatorial. It combines boolean assignments, fractional effort, sequencing and rest rules, fairness, and weighted soft rules.
- The tool must produce several diverse candidates and minimal-change repairs.

## Decision

- Use **OR-Tools CP-SAT** through the `cp_sat` Rust crate, behind the `ortools` Cargo feature of `scheduler-solver`.
- Keep a pure-Rust **greedy baseline**, used for quick drafts, as a test oracle, and to keep builds working when OR-Tools isn't installed.
- Hide all backends behind a `Solver` trait. Model building stays separate from the encoding for each backend.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| **CP-SAT** ✅ | State of the art for rostering; supports hints, fixed variables, time limits and parallel search; Apache-2.0 | C++ dependency; packaging on Windows; the Rust bindings are a community crate |
| MILP solvers (HiGHS, CBC) | Pure open source; HiGHS is easy to build | Weaker at sequencing and logical constraints |
| Commercial (Gurobi, CPLEX) | Very fast | License cost and lock-in |
| Pure-Rust metaheuristics | No native dependencies; also runs in WASM | No optimality guarantees; much more custom code to write |

## Consequences

- **Positive:** Expressive and fast. Repair support (fixed variables, hints) is built in.
- **Negative:** The C++ build and distribution need to be solved in CI. The `cp_sat` crate's API may lag behind OR-Tools releases.
- **Lock-in / cost:** Open source. The `Solver` trait leaves room to add HiGHS or another backend later.
- **Follow-ups:**
  - Pin the OR-Tools version.
  - Add a Windows CI job that builds with `--features ortools`.
  - The scaffold's CP-SAT module has not yet been compiled against a real OR-Tools install.
