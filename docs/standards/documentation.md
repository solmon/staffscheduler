# Documentation Standard

## Where things go

| Content | Location |
|---|---|
| What the product must do | `docs/specs/NN-*.md` with requirement IDs |
| Why a significant technical choice was made | `docs/architecture/adr/NNNN-*.md` |
| Structure (systems, containers, components, deployment) | `docs/architecture/c4/workspace.dsl` |
| Crosscutting design and current state compared with the target | `docs/architecture/README.md` |
| How to build and run | `README.md` |
| Guidance for Claude Code | `CLAUDE.md`, `.claude/rules/`, `.claude/skills/` |

## Specs

- Start each spec with a status table and a short **Summary**.
- Requirements use `FR-<AREA>-NNN` / `NFR-<AREA>-NNN`, with MoSCoW priority in parentheses: `**FR-GEN-010 (M):**`.
- Use "SHALL" for mandatory behavior and "SHOULD" or "MAY" for weaker requirements.
- **Never renumber a requirement ID.** Mark removed requirements *Withdrawn* and keep the ID.
- Record assumptions (`A-NN`) and open questions (`Q-NN`) in [00-overview](../specs/00-overview.md).
- Expand acronyms the first time they appear in each document.
- Examples use synthetic data only.

## ADRs

- Follow [ADR-0001](../architecture/adr/0001-record-architecture-decisions.md) and the [template](../architecture/adr/template.md). Add each new ADR to the [index](../architecture/adr/README.md).
- Each ADR includes an alternatives table, plus consequences covering compliance, lock-in and cost where relevant.

## Diagrams

- **C4:** edit `workspace.dsl` only. Don't commit rendered images. Validate with `structurizr/cli validate` (see [architecture § Diagrams](../architecture/README.md#diagrams)).
- **Flows within specs:** Mermaid (`sequenceDiagram`, `stateDiagram-v2`, `flowchart`, `erDiagram`).
- When a crate, container or external dependency is added or removed, update the C4 model in the same pull request.

## Traceability

- Tests reference the requirement IDs they verify (see the [testing standard](testing.md#rules)).
- Commit messages for behavioral changes reference requirement IDs or ADRs where it helps, for example `Implement R-SEQ-01 minimum rest (FR-RUL-010)`.
