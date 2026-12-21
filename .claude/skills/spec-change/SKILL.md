---
name: spec-change
description: Add or change product requirements in docs/specs (FR/NFR IDs, assumptions, open questions) and keep architecture, tests and rules consistent. Use when the user describes new behavior, changes scope, or asks to update the spec.
---

# Change the spec

Standard: [documentation.md § Specs](../../../docs/standards/documentation.md#specs).

1. **Brainstorm before writing.** This user prefers to discuss the scope first. Summarize your understanding, list your assumptions and the questions that would change the design, and confirm before making large spec edits.
2. Find the right spec file (00 scope and glossary, 01 domain, 02 rules, 03 engine, 04 scorecard, 05 import/export/exchange, 06 workflows/UI, 07 non-functional).
3. New requirements take the next free ID in their area, with MoSCoW priority: `**FR-GEN-0NN (M):** … SHALL …`. Never renumber. Mark removed requirements *Withdrawn*.
4. Add new terms to the glossary in `00-overview.md`, and add assumptions (`A-NN`) and open questions (`Q-NN`) there too.
5. Check the effects on other documents:
   - a new rule type → the `add-rule-type` skill
   - a structural or technology change → the `write-adr` and `update-c4-model` skills
   - a new personal-data field → justify it against data minimization ([security-privacy.md](../../../docs/standards/security-privacy.md#data))
   - a workflow change → the training and change management section in `06-workflows-ui.md`
6. Bump the spec's status version or date. Keep examples synthetic. Expand acronyms the first time they appear.
