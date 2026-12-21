---
paths:
  - "crates/**/*.rs"
  - "crates/**/Cargo.toml"
  - "apps/desktop/**/*.rs"
  - "Cargo.toml"
---

# Rust rules

Full standards: @docs/standards/rust.md and @docs/standards/testing.md

- **Crate boundaries:** `scheduler-core`, `scheduler-rules`, `scheduler-scoring`, `scheduler-io` and `scheduler-engine` (without features) must build for `wasm32-unknown-unknown`: no threads, `std::fs`, `tokio` or native libraries. `cp_sat` only in `scheduler-engine` behind the native-only `cpsat` feature. `rusqlite` only in `scheduler-store`. Tauri commands in `apps/desktop` are thin adapters with no business logic.
- **Eligibility** (role + skills at level + valid credentials) lives in one function in `scheduler-core`. Reuse it; never re-implement it.
- **Solvers** implement the `Solver` trait with a capability descriptor and work on the compiled problem index. No storage access or string lookups in hot loops. Every result passes the independent checkers.
- Types that cross into TypeScript derive `Serialize`, `Deserialize` and `Tsify` (wasm feature). Never hand-write the matching TypeScript types.
- Library errors use `thiserror`; `anyhow` only in `apps/desktop` and tests. Rule breaches are `Violation` values, not `Err`.
- Newtype IDs; `EffortPct` in 25% steps; `SkillLevel` validated against its range; UTC instants plus the department `Tz`, with real durations.
- Tests: synthetic fixtures; assert invariants and properties, not exact solver output; run the scenario suite against every compiled backend; reference requirement IDs (`/// Verifies FR-…`).
- Before finishing: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`, and the wasm32 check (see CLAUDE.md).
