---
paths:
  - "docs/**"
  - "README.md"
---

# Documentation rules

Full standard: @docs/standards/documentation.md

- Specs: status table + Summary first. Requirement IDs are `FR-/NFR-<AREA>-NNN (M|S|C|W)`. **Never renumber**; mark removed ones *Withdrawn*. Assumptions (`A-NN`) and open questions (`Q-NN`) go in `docs/specs/00-overview.md`.
- Accepted ADRs outrank specs. A contradicting change needs a new superseding ADR (`write-adr` skill).
- C4: edit only `docs/architecture/c4/workspace.dsl` (`update-c4-model` skill). No rendered images. Flows inside specs use Mermaid.
- This is a **public** repository: no internal organization names, systems, hostnames or people. Use roles, not personal names.
- Expand acronyms the first time they appear in each document. Tables for comparisons. Synthetic examples only.
- Where relevant, cover privacy (local-first, no data leaving the device), accessibility, licensing and lock-in, and the impact on users' workflow.
