# ADR-0006: Rules as a typed, layered data catalog

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Product owner, lead engineer |
| **Specs** | [02 — Rules catalog](../../specs/02-rules-catalog.md) |

## Context

- Each department needs its own policy: hours, rest, fairness, employee-type limits.
- Organization policy must be enforceable.
- Every rule must turn into solver constraints, an independent checker, and plain-language explanations.

## Decision

- Model rules as a **closed Rust enum of rule types**. Each type has typed parameters.
- Rules are stored as data (type ID + parameters as JSON) along with scope, severity, weight and effective dates.
- Rules resolve by the most specific scope, and `mandatory` rules can only be overridden by stricter ones.
- Each rule type must provide: a parameter schema, a strictness comparison, a solver encoding, a checker, explanation text, an Excel representation, and tests.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| **Typed catalog** ✅ | Testable; explainable; maps cleanly to CP-SAT; safe for non-programmers | New rule types need a release |
| Custom rule language / expressions | Very flexible | Hard to compile to CP-SAT, explain, or validate; users can write rules that are infeasible or slow |
| Rules hard-coded per department | Fast to start | Doesn't scale beyond a handful of departments |

## Consequences

- **Positive:** Consistent behavior. Checker and solver agreement is testable. Effective rules are easy to inspect.
- **Negative:** The catalog has to grow through releases. Open question Q-03 (union rules) may add rule types.
- **Follow-ups:** The `add-rule-type` skill encodes the completeness checklist.
