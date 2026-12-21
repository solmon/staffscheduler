# Rust Standard

## Crate boundaries

Follow the dependency rules in [architecture § Dependency rules](../architecture/README.md#dependency-rules):

| Crate | May depend on | Must not |
|---|---|---|
| `scheduler-core`, `scheduler-rules`, `scheduler-scoring`, `scheduler-io` | Each other following core ← rules ← scoring; pure-Rust crates (`serde`, `chrono`, `chrono-tz`, `thiserror`, `calamine`, `rust_xlsxwriter`) | Threads, `std::fs`, `tokio`, native libraries, `rusqlite`, `cp_sat`. **Must build for `wasm32-unknown-unknown`.** |
| `scheduler-engine` | core, rules, scoring; `cp_sat` **only** behind the native-only `cpsat` feature | `rusqlite`, Tauri, file I/O. Without features, it must build for wasm32. |
| `scheduler-store` | core, `rusqlite` (native); WASM SQLite per [ADR-0012](../architecture/adr/0012-sqlite-workspace-file.md) | engine, Tauri |
| `scheduler-wasm` | core, rules, scoring, engine, io; `wasm-bindgen`, `tsify`, `serde-wasm-bindgen` | Anything native-only |
| `apps/desktop` (Tauri) | all crates, Tauri | Business logic. Commands are thin adapters. |

- Shared dependency versions live once under `[workspace.dependencies]`. Member crates use `x.workspace = true`.
- A new third-party dependency outside the approved stack ([technology map](../architecture/README.md#technology-map)) needs a justification in the PR, and an ADR if it's significant. License: permissive and MIT-compatible only ([ADR-0014](../architecture/adr/0014-open-source-license.md)).
- **Types crossing into TypeScript** derive `serde::{Serialize, Deserialize}` and `tsify::Tsify` (behind a `wasm` feature in the shared crates), so TypeScript types are generated and never hand-written.

## Errors

- Library crates define error enums with `thiserror`. `anyhow` is allowed only in `scheduler-app` and in tests or examples.
- Library code must not use `unwrap()`, `expect()` or `panic!` on paths reachable from user data. `expect("reason")` is acceptable for real invariants, and the reason must say why the invariant holds.
- **Rule breaches are values, not errors.** Return `Vec<Violation>` (rule ID, subject, severity, message). Use `Err` only for failures such as I/O or invalid input.

## Domain modeling

- Use newtype IDs (`StaffId(u32)`, `ShiftId(u32)`), never bare integers, across crate APIs.
- Skill levels are `SkillLevel(u8)` validated against the skill's range. Eligibility (role + skills + credentials) is computed in **one** function in `scheduler-core` and reused everywhere.
- Effort is an integer percentage in 25-point steps (`EffortPct(u8)`), never a float.
- Time: store instants as UTC (`DateTime<Utc>`) together with the department's `chrono_tz::Tz`. Expand shift instances in local time, and calculate durations from real instants so daylight-saving changes are handled correctly. Never assume a day has 24 hours.
- Keep the domain model free of persistence and UI concerns. Mapping to database rows lives in `scheduler-store`, and mapping to Excel lives in `scheduler-io`.

## Solver code

- Build the model in `scheduler-engine` in a backend-neutral form. Backend-specific code lives only in its adapter module (`heuristic`, `cpsat` behind `#[cfg(feature = "cpsat")]`, …). Each adapter declares a capability descriptor ([ADR-0011](../architecture/adr/0011-pluggable-solver-backends.md)).
- Solvers work on the compiled **problem index** (dense IDs, eligibility matrix, conflict tables, incremental totals). Never query storage or use `HashMap<String, …>` lookups in hot loops.
- Create decision variables only for **eligible** (employee, shift, job) triples.
- Each rule type's encoding lives next to its checker in the same module tree, so that they change together.
- Every solver result passes through the independent checkers before it is returned (FR-GEN-004).

## Logging

- Use `tracing`. **Never log employee names, leave categories, file contents or exchange payloads.** Log internal IDs and counts.
- Log levels: `error` for failures the user sees, `warn` for problems the tool recovered from, `info` for lifecycle events (run started or finished, import committed), `debug` for diagnostics.

## Style

- `cargo fmt` defaults. `cargo clippy -- -D warnings`.
- Public items in library crates have doc comments. Module docs explain *why* (constraints, invariants), not *what*.
- Prefer clear names over comments. Comment only non-obvious constraints, such as "SQLite connections are not Sync, so …".
- No `unsafe` without an ADR.
