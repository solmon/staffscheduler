# ADR-0007: Solver-independent scoring engine shared with the UI via WASM

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Product owner, lead engineer |
| **Specs** | [FR-SCO-001..003](../../specs/04-scorecard.md#principles), [NFR-PERF-010](../../specs/04-scorecard.md#performance), [FR-GEN-040](../../specs/03-scheduling-engine.md#manual-editing-and-partial-re-solve) |

## Context

- Candidates, repairs and manual edits must be comparable on the same scorecard.
- Manual edits need feedback in 200 ms or less.
- If the solver scored its own output, the scores couldn't be trusted independently.

## Decision

- Put the scorecard in a `scheduler-scoring` crate that depends only on `scheduler-core` and `scheduler-rules`, and keep it **wasm32-compatible**.
- The backend uses it natively. The UI uses the same code compiled to WASM.
- Scoring takes (snapshot, schedule) and never uses solver internals.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| **Shared crate, native + WASM** ✅ | One implementation; instant UI feedback; independent of the solver | wasm32 limits on dependencies |
| Score only in the backend, via IPC | Simpler UI | Round-trip latency for every edit; snapshot must be serialized repeatedly |
| Use solver objective values as scores | Free | Not comparable across profiles; meaningless for manual edits |

## Consequences

- **Positive:** Identical numbers everywhere. Rule checkers are exercised continuously.
- **Negative:** The rules, scoring and core crates must stay free of native dependencies. Large snapshots in the UI need memory care.
- **Follow-ups:** Add a CI job: `cargo check --target wasm32-unknown-unknown` for the shared crates.
