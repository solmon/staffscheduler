# ADR-0008: Diagrams as code: Structurizr DSL for C4, Mermaid for flows

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Lead engineer |

## Context

Architecture diagrams must stay in sync with the code, be reviewable in pull requests, and avoid binary files that drift out of date.

## Decision

- Use the **Structurizr DSL** ([`c4/workspace.dsl`](../c4/workspace.dsl)) as the single C4 model: context, container, component, dynamic and deployment views generated from one model.
- Use **Mermaid**, inline in Markdown, for sequences, state machines and flowcharts within specs.
- Don't commit rendered images. Render with Structurizr Lite or the CLI.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| **Structurizr DSL** ✅ | One model, many views; C4 is its native concept; checks references between diagrams | Needs Docker or Java to render |
| Mermaid C4 | Renders on GitHub | Experimental; one diagram per block, so models get duplicated |
| PlantUML C4 | Mature | Separate diagrams, no shared model |
| Drawing tools (Visio, draw.io) | Easy | Binary files; drift out of date; hard to review |

## Consequences

- **Positive:** Model consistency. Diagram changes are reviewable in diffs.
- **Negative:** Reviewers need a renderer for the C4 views.
- **Follow-ups:** Add a CI step: `structurizr/cli validate`.
