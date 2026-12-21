# Architecture Decision Records

ADRs record significant, hard-to-reverse decisions, with the context and the alternatives considered. Use [template.md](template.md). The process is described in [ADR-0001](0001-record-architecture-decisions.md) and the [`write-adr` skill](../../../.claude/skills/write-adr/SKILL.md).

| ADR | Title | Status |
|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-decentralized-department-deployment.md) | Decentralized, per-department deployment with file-based exchange | Superseded by 0009 |
| [0003](0003-tauri-desktop-shell-with-leptos-ui.md) | Tauri 2 desktop shell with a Leptos (WASM) UI | Superseded by 0010 |
| [0004](0004-or-tools-cp-sat-solver.md) | Google OR-Tools CP-SAT as the primary solver | Superseded by 0011 |
| [0005](0005-duckdb-embedded-storage-and-arrow.md) | Encrypted embedded DuckDB storage; Arrow for analytics | Superseded by 0012 |
| [0006](0006-rules-as-typed-data.md) | Rules as a typed, layered data catalog | Accepted |
| [0007](0007-shared-scoring-engine-wasm.md) | Solver-independent scoring engine shared with the UI via WASM | Accepted |
| [0008](0008-diagrams-as-code-structurizr.md) | Diagrams as code: Structurizr DSL for C4, Mermaid for flows | Accepted |
| [0009](0009-local-first-web-and-desktop-distribution.md) | Local-first public tool: static web app + Tauri desktop | Accepted |
| [0010](0010-react-tailwind-heroui-frontend.md) | React + TypeScript + Tailwind + HeroUI frontend, Rust logic in WASM | Accepted |
| [0011](0011-pluggable-solver-backends.md) | Pluggable solver backends with a platform-aware registry | Accepted |
| [0012](0012-sqlite-workspace-file.md) | SQLite workspace file for persistence on web and desktop | Accepted |
| [0013](0013-theming-design-tokens-and-branding.md) | Theming through design tokens: light/dark mode and brand packs | Accepted |
| [0014](0014-open-source-license.md) | Open-source license: MIT | Accepted |
| [0015](0015-web-store-and-delivery-dependencies.md) | Web workspace store in TypeScript over official SQLite WASM; delivery dependencies | Proposed |
