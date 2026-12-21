---
name: update-c4-model
description: Update the C4 architecture model (Structurizr DSL at docs/architecture/c4/workspace.dsl) when systems, containers, components, crates, external dependencies, or deployment change. Use for any architecture diagram request.
---

# Update the C4 model

Decision: [ADR-0008](../../../docs/architecture/adr/0008-diagrams-as-code-structurizr.md). The model file is `docs/architecture/c4/workspace.dsl`, and it is the single source of truth.

1. Read the whole `workspace.dsl` first. It uses `!identifiers hierarchical`, so refer to elements as `ss.workers.engine`, `ss.web.theme`, `ss.desktop.commands`, and so on.
2. Map the change to C4 levels:
   - a new **shared Rust crate** → a `component` in `ss.workers` (crate name as technology). If it's native-only, put it in `ss.desktop` instead.
   - a new **frontend module** → a `component` in `ss.web`
   - a new **process or runtime or data store** → a `container`
   - a new **external system** → a `softwareSystem`. Tag it `"Future"` if it isn't in v1, or `"External"` for third-party hosts and tools. Remember the app has no backend. A new network dependency contradicts [ADR-0009](../../../docs/architecture/adr/0009-local-first-web-and-desktop-distribution.md) and needs an ADR.
3. Add relationships with a verb phrase and, where useful, the technology. Elements without relationships disappear from `include *` views.
4. If a flow changes, update the dynamic view `GenerateCandidates` or add one. A container-scoped dynamic view may only use components of that container plus other containers and people. Every step must match a relationship that exists in the model, or an implied one.
5. Update the `Web` and/or `Desktop` deployment environments if hosting, packaging or storage locations change.
6. Validate if Docker is available:
   ```bash
   docker run --rm -v "$PWD/docs/architecture/c4:/work" structurizr/cli validate -workspace /work/workspace.dsl
   ```
   If validation can't run, say so explicitly. Don't claim the diagram is valid.
7. Keep `docs/architecture/README.md` consistent: the C4 views table, the target crate structure, and the technology map. Don't commit rendered images.
