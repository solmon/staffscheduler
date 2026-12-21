# ADR-0001: Record architecture decisions

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Product owner, lead engineer |

## Context

The project's key choices (deployment model, solver, storage, UI) are hard to reverse, and future contributors, including AI coding assistants, need to know *why* they were made.

## Decision

Record significant decisions as numbered Markdown ADRs in `docs/architecture/adr/`, using [template.md](template.md).

- Never renumber or delete an ADR. To reverse one, write a new ADR that supersedes it, and update the old ADR's status.
- A change that contradicts an Accepted ADR needs a new ADR first.
- Each ADR links to the spec requirement IDs it serves.
- Write an ADR when a decision affects crate boundaries, adds a dependency outside the approved stack, changes data formats or storage, changes a security control, or affects the deployment model.

## Consequences

- **Positive:** Decisions are traceable and reviewable, and onboarding is faster.
- **Negative:** A small documentation overhead per decision.
