---
name: add-rule-type
description: Add or change a scheduling rule type (R-COV/ELG/HRS/SEQ/FAIR/PREF/COST/STAB) end to end — spec, typed params, strictness, checker, solver encodings per backend, explanation, Excel mapping, UI editor and tests. Use whenever a new scheduling constraint, fairness rule, or labor rule is requested.
---

# Add a rule type

A rule type is complete only when it passes every item below ([spec 02 § Requirements for every rule type](../../../docs/specs/02-rules-catalog.md#requirements-for-every-rule-type), [ADR-0006](../../../docs/architecture/adr/0006-rules-as-typed-data.md)).

## Steps

1. **Spec first.** Add a row to the right category table in `docs/specs/02-rules-catalog.md`:
   - the next free ID in that category (never reuse an ID)
   - parameters
   - allowed severities (H/S)
   - what counts as "stricter"
   - a synthetic example

   If the rule needs new domain data, update `docs/specs/01-domain-model.md` as well. Ask the user about anything ambiguous, such as the window semantics or how it interacts with fractional effort.
2. **Typed definition** (`scheduler-rules`): add an enum variant with a params struct. Add `validate()` for parameter ranges and cross-field checks, and `is_at_least_as_strict_as()` for mandatory-rule checking.
3. **Contradiction checks:** extend the resolver's contradiction detection if the new type can conflict with existing ones (for example, min vs max).
4. **Checker** (`scheduler-rules`): a pure function `(snapshot, schedule, rule) -> Vec<Violation>`. It must be wasm32-safe, because the UI runs it for live scoring.
5. **Explanation:** plain-language messages for breaches and for "why not this person," with synthetic names in tests.
6. **Solver encodings** (`scheduler-engine`):
   - Add the rule to the backend-neutral model.
   - **Heuristic backend (required):** the move evaluation and incremental delta for the rule. Use the problem index; no allocations in the hot loop.
   - **CP-SAT adapter** (`feature = "cpsat"`): a constraint or penalty, or declare it unsupported in the capability descriptor.
   - **Other adapters:** encode it or declare it unsupported. The registry must reflect reality.
7. **Greedy constructor:** if the rule is hard, the greedy solver must respect it too.
8. **Excel mapping** (`scheduler-io`): parse and validate the `params` string (`key=value;…`). Update the Rules sheet docs in `docs/specs/05-import-export-exchange.md` if new keys appear.
9. **UI:** add the parameter editor to the Rules screen in `apps/web` (design-system components only; validation messages come from the Rust `validate()` through the engine client). TypeScript types are regenerated from Rust.
10. **Scorecard:** if the rule feeds a metric (for example, rest or fairness), update `scheduler-scoring` and `docs/specs/04-scorecard.md`.
11. **Tests** (synthetic data, referencing the rule ID):
    - parameter validation and strictness unit tests
    - a feasible scenario: the solver output has 0 breaches
    - an infeasible or breaching scenario: the checker reports the breach, and the explanation names the rule ID
    - solver ↔ checker agreement (FR-RUL-010), for every backend that declares support (CP-SAT under `--features cpsat`)
12. **Verify:** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`, `cargo check -p scheduler-rules -p scheduler-scoring -p scheduler-engine --target wasm32-unknown-unknown`, and `npm test -w apps/web` if the UI changed.

Report which checklist items were completed, and explicitly list any that were skipped (for example, CP-SAT tests when OR-Tools isn't installed), and which backends declare the rule unsupported.
