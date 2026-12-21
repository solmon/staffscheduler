---
name: write-adr
description: Write a new Architecture Decision Record (or supersede an existing one) in docs/architecture/adr. Use when a change affects crate boundaries, adds a dependency outside the approved stack, changes storage/data/exchange formats, security controls, or deployment — or when the user asks to record a decision.
---

# Write an ADR

Process: [ADR-0001](../../../docs/architecture/adr/0001-record-architecture-decisions.md). Template: [template.md](../../../docs/architecture/adr/template.md).

1. Read the [ADR index](../../../docs/architecture/adr/README.md) and any related ADRs. If the decision reverses an Accepted ADR, the new ADR **supersedes** it. Never edit the old ADR's decision. Only change its status to `Superseded by ADR-NNNN`.
2. Take the next number (4 digits). The file name is `NNNN-kebab-case-title.md`.
3. Fill in the template:
   - **Context:** the forces at play, with links to spec requirement IDs.
   - **Decision:** stated plainly.
   - **Alternatives considered:** a table with at least two real alternatives and their pros and cons.
   - **Consequences:** positive, negative, privacy (local-first, no data leaving the device; HIPAA where relevant), licensing (permissive, compatible with MIT), lock-in, cost to users and maintainers, and follow-ups.
4. Use roles, not personal names, under Deciders. Status is `Proposed` unless the user confirms `Accepted`.
5. Add the ADR to the index table.
6. Update the parts this affects in the same change: `docs/architecture/README.md`, the C4 model (`update-c4-model` skill), specs, `docs/standards/`, `.claude/rules/`, and `CLAUDE.md` if the guidance for Claude changes.
