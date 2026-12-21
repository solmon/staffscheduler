# ADR-0011: Pluggable solver backends with a platform-aware registry

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Project maintainer |
| **Supersedes** | [ADR-0004](0004-or-tools-cp-sat-solver.md) |
| **Specs** | [03 Solver backends](../../specs/03-scheduling-engine.md#solver-backends) |

## Context

- The web build can only run solvers that compile to WASM. OR-Tools CP-SAT is C++ with threads, so it can't.
- Users want to choose solvers, and the desktop app can run native ones.
- Scoring is already independent of the solver ([ADR-0007](0007-shared-scoring-engine-wasm.md)), so results from different solvers can be compared fairly.

## Decision

- The engine builds a **solver-neutral model** from the snapshot.
- Backends are adapters behind a `Solver` trait. Each adapter declares a **capability descriptor**:
  - platforms it runs on (`web`, `desktop`)
  - the rule types it supports, hard and soft
  - whether it supports warm starts or repairs
  - whether it can prove optimality
  - its license
- A **registry** lists the backends compiled into the current build and checks which ones can handle the enabled rules. The UI offers **Auto** (recommended) plus each eligible backend. Backends that can't be used are shown with the reason.
- **Rollout:**

| Backend | Platforms | Phase |
|---|---|---|
| **Heuristic local search** (construction + late acceptance / large neighborhood search; pure Rust) | Web + desktop | v1 (default for Auto on web) |
| **OR-Tools CP-SAT** (`cp_sat` crate) | Desktop | v1 (default for Auto on desktop) |
| **HiGHS** (MILP) | Desktop (web via its JS build, to evaluate) | v1.x |
| Pumpkin (pure-Rust constraint programming) | Web + desktop, if it builds for WASM | Spike |
| Gurobi / CPLEX | Desktop; **user supplies their own license**, never bundled | Later, on demand |

- A pure-Rust greedy constructor remains as the heuristic's starting point and as a test oracle.
- **Every** backend's output goes through the independent rule checkers before it's shown.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| Single pure-Rust heuristic | Simplest; runs everywhere | No optimality proofs; users can't choose |
| Single CP-SAT | Best quality | No web build |
| **Pluggable registry** ✅ | Best available solver per platform; users can choose; compare-solvers mode | Each adapter is ongoing work; rule coverage varies by backend |

## Consequences

- **Positive:**
  - The web build works fully.
  - Desktop gets proven solver quality.
  - Users can compare candidates across solvers on the same scorecard.
- **Negative:**
  - Each new rule type needs an encoding per backend, or the backend declares it unsupported.
  - Builds need to package native solvers per platform.
- **Lock-in / cost:** Bundled backends are free and permissively licensed. Commercial solvers are optional and the user brings the license.
- **Follow-ups:**
  - Define the capability schema.
  - Build CP-SAT for Windows and Linux in CI.
  - Spike HiGHS-WASM and Pumpkin.
