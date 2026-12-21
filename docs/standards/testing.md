# Testing Standard

## Test levels

| Level | Where | What |
|---|---|---|
| Unit | `#[cfg(test)]` in each crate | Pure functions: rule parameter validation, strictness checks, metric formulas, time expansion |
| Rule-type tests | `scheduler-rules`, `scheduler-engine` | For **each** rule type: one feasible scenario, one infeasible or breaching scenario, and a **solver ↔ checker agreement** test |
| Invariant tests | `scheduler-engine` | Every solver output passes all built-in invariants (INV-1 to INV-6) and all enabled hard rules |
| Property tests | `proptest` | Random synthetic problems: invariants hold; scoring is deterministic; resolving rules twice gives the same result |
| Round-trip tests | `scheduler-store`, `scheduler-io` | Save → load and export → import keep data unchanged; migrations upgrade old fixtures correctly |
| Scenario ("golden") tests | `tests/scenarios/` | Named synthetic departments with expected outcome *properties* (for example "0 hard breaches; weekend Jain ≥ 0.9"), not exact assignments |
| Performance | `criterion` benchmarks, run in CI on demand | Targets from [07](../specs/07-non-functional.md#performance-targets) |
| WASM build | CI | `cargo check --target wasm32-unknown-unknown` for core, rules, scoring, engine, io and wasm |
| Solver backends | `scheduler-engine` | The same scenario suite runs against **every** backend compiled in. Each result passes the checkers. Benchmarks compare backends' scorecards. |
| Frontend unit / component | `apps/web` (Vitest + Testing Library) | Components, hooks, the theme engine, the engine client using a mocked transport |
| Visual / theme | Storybook | Every design-system component renders in light, dark and a sample brand pack |
| End-to-end | Playwright | Core flows (open sample workspace → generate → compare → accept → export) on the web build. Desktop smoke test through Tauri's WebDriver support. |

## Rules

- **Synthetic data only.** Use obviously fictional names (for example "Avery Example", "Jordan Sample") and fictional department codes. Generate larger fixtures with seeded generators in a test-support module. Never copy production exports into the repository, even if anonymized.
- **Assert properties, not exact solver output.** CP-SAT may return different equally good solutions. Assert invariants, scores and counts.
- **Trace requirement IDs.** Name tests or add a doc comment with the IDs they verify, for example `/// Verifies FR-DOM-030, INV-2`.
- **Deterministic.** Fixed seeds, no wall-clock dependence. Use fixed dates in fixtures. Inject "now" where it is needed.
- **Fast by default.** Unit tests run in under a few seconds. Slow solver scenarios use `#[ignore]` with a reason and run in a separate CI job.
- **CP-SAT tests** are behind `--features cpsat`. The same scenarios run against the heuristic and greedy backends.
- **Accessibility:** Playwright runs `axe` checks on key screens in both themes.

## Commands

```bash
cargo test                                     # native default members
cargo test -p scheduler-engine --features cpsat
cargo test -- --ignored                        # slow scenarios
cargo test -p scheduler-engine greedy   # tests matching a name
npm test -w apps/web                    # frontend unit tests
npm run e2e -w apps/web                 # Playwright
```
