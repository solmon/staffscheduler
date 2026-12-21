# Architecture Overview

| | |
|---|---|
| **Status** | Draft v0.2 — local-first public tool |
| **Diagrams** | [C4 model (Structurizr DSL)](c4/workspace.dsl) |
| **Decisions** | [ADR index](adr/README.md) |

## Summary

Staff Scheduler is **one codebase with two distributions**: a static web app that runs entirely in the browser, and Tauri 2 desktop apps for Windows and Linux. The UI is **React, TypeScript, Tailwind CSS and HeroUI**. All scheduling logic is **Rust**: the domain model, rules, scoring, solvers and Excel handling. It's compiled to **WebAssembly (WASM)** for the browser and natively for desktop. Solvers are **pluggable**: a pure-Rust heuristic runs everywhere, and OR-Tools CP-SAT runs on desktop. Work is saved in a **SQLite workspace file** that the user owns. There is no server.

## Drivers

| Driver | Architectural response |
|---|---|
| Free public tool, local-first, private | Static hosting, no backend, no telemetry ([ADR-0009](adr/0009-local-first-web-and-desktop-distribution.md)) |
| Quick to try, also installable | Web app (PWA) + Tauri desktop from the same frontend |
| Modern, brandable UI | React + Tailwind + HeroUI; design tokens and brand packs ([ADR-0010](adr/0010-react-tailwind-heroui-frontend.md), [ADR-0013](adr/0013-theming-design-tokens-and-branding.md)) |
| Rust for the logic | Pure-Rust crates compiled to WASM and native; generated TypeScript types at the boundary |
| Choice of solvers; several scored candidates | Solver registry with capability descriptors ([ADR-0011](adr/0011-pluggable-solver-backends.md)); scoring independent of the solver ([ADR-0007](adr/0007-shared-scoring-engine-wasm.md)) |
| Configurable rules, role + skill matching | Typed rule catalog ([ADR-0006](adr/0006-rules-as-typed-data.md)); eligibility compiled into the problem index |
| Reopen sessions later | SQLite workspace file ([ADR-0012](adr/0012-sqlite-workspace-file.md)) |

## Runtime view

```
┌──────────────── apps/web — React + TypeScript (same bundle for web & desktop) ────────────────┐
│  design-system/ (wraps HeroUI) · theme/ (tokens, light/dark, brand packs) · screens/          │
│  state (Zustand) · router (TanStack) · grid (TanStack Table/Virtual + dnd-kit) · charts         │
│        │                                                                                        │
│        ▼  engine/ (typed client, generated TS types)                                            │
│  ┌─────────────────────────────────────────┐        ┌───────────────────────────────────────┐   │
│  │ Web Workers (Comlink)                   │        │ platform/ adapter                     │   │
│  │  scheduler-wasm: core · rules · scoring │        │  web:   OPFS + SQLite-WASM, download  │   │
│  │  engine (heuristic) · io (Excel)        │        │  tauri: invoke() → native commands    │   │
│  └─────────────────────────────────────────┘        └───────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
          web: static host (GitHub Pages)                desktop: apps/desktop (Tauri 2, Rust)
                                                          native engine incl. CP-SAT · rusqlite/SQLCipher
```

- **On the web,** everything runs in the browser. Solvers run in Web Workers: one per candidate, which gives parallelism without WASM threads.
- **On desktop,** the same React bundle runs in the system webview. The `platform/` adapter routes heavy calls to **native Rust** through Tauri commands, which unlocks CP-SAT, real threads and direct file access. The TypeScript interface stays the same.

## C4 views

Defined in [`c4/workspace.dsl`](c4/workspace.dsl):

| View | Key | Shows |
|---|---|---|
| System context | `SystemContext` | User, peer schedulers, file-based exchange, static host, release host |
| Containers | `Containers` | Web frontend, engine workers, desktop backend, workspace file, local files |
| Engine components | `EngineComponents` | Rust crates shared by WASM and native builds |
| Frontend components | `FrontendComponents` | Screens, design system, theme, engine client, platform adapter |
| Dynamic | `GenerateCandidates` | Generate → parallel solves → score → compare |
| Deployment | `WebDeployment`, `DesktopDeployment` | Browser + static host; Windows/Linux desktop |

### Diagrams

The DSL file is the single source of truth. Don't commit rendered images.

```bash
docker run -it --rm -p 8080:8080 -v "$PWD/docs/architecture/c4:/usr/local/structurizr" structurizr/lite   # viewer
docker run --rm -v "$PWD/docs/architecture/c4:/work" structurizr/cli validate -workspace /work/workspace.dsl
```

Flows inside specs use Mermaid ([documentation standard](../standards/documentation.md#diagrams)).

## Technology map

| Technology | Role | Where |
|---|---|---|
| **Rust** | Domain, rules, scoring, solvers, Excel, persistence, desktop shell | `crates/*`, `apps/desktop` |
| **WebAssembly** | Runs the Rust engine in the browser | `crates/scheduler-wasm` |
| **React + TypeScript + Vite** | UI and app state | `apps/web` |
| **Tailwind CSS v4 + HeroUI** | Styling, components, theming | `apps/web/src/design-system`, `apps/web/src/theme` |
| **Tauri 2** | Desktop shell, native commands, installers, updater | `apps/desktop` |
| **SQLite** | Workspace file. Web: SQLite-WASM + OPFS. Desktop: rusqlite (+ SQLCipher) | `crates/scheduler-store` |
| **Heuristic local search** | Default solver everywhere | `crates/scheduler-engine` |
| **OR-Tools CP-SAT** | Desktop solver | `crates/scheduler-engine` (feature `cpsat`) |
| **calamine / rust_xlsxwriter** | Excel read / write (pure Rust, works in WASM) | `crates/scheduler-io` |

## Repository layout (target)

```
apps/
  web/                 React app (website + Tauri frontend)
    src/design-system/ HeroUI wrappers — screens import only from here
    src/theme/         tokens, light/dark, brand packs
    src/engine/        typed client over workers / Tauri commands
    src/platform/      web vs tauri adapters (storage, files, native engine)
    src/screens/       feature screens
  desktop/             Tauri 2 shell (src-tauri): commands, file dialogs, native engine, updater
crates/
  scheduler-core       domain model, eligibility, invariants, time        wasm + native
  scheduler-rules      rule catalog, resolver, strictness, checkers       wasm + native
  scheduler-scoring    scorecard, incremental move scoring, diffs         wasm + native
  scheduler-engine     problem index, solver registry, heuristic,         wasm + native
                       CP-SAT adapter (feature, native only), repair
  scheduler-io         Excel/CSV import-export, .ics, exchange files      wasm + native
  scheduler-store      SQLite repositories + migrations                   native (web: TS store, ADR-0015)
  scheduler-wasm       wasm-bindgen API + tsify types for apps/web        wasm
Cargo.toml             Cargo workspace
package.json           npm workspaces (apps/web, apps/desktop)
```

### Dependency rules

```
core ← rules ← scoring ← engine
core, rules ← io
core ← store
core, rules, scoring, engine, io ← wasm        (no store: the web store is TypeScript, ADR-0015)
all crates ← apps/desktop
apps/web → scheduler-wasm (generated package) and platform adapters only
```

- Crates marked `wasm + native` SHALL NOT use threads directly, `std::fs`, `tokio` or native libraries, except behind native-only features such as `cpsat`.
- Only `scheduler-engine` (feature `cpsat`) may depend on `cp_sat`. Only `scheduler-store` may depend on `rusqlite`.
- No scheduling or validation logic in TypeScript ([ADR-0010](adr/0010-react-tailwind-heroui-frontend.md)).

### Current state compared with the target

| Area | Status (2026-12-21) |
|---|---|
| `scheduler-core` | ✅ Model v2: fractional effort, skill levels, credentials, leave, preferences, DST-aware calendar; sample generator |
| `scheduler-rules` | ✅ Typed catalog (24 rule types), scope resolution with overrides, contradiction checks, sink-based evaluator, independent checker |
| `scheduler-scoring` | ✅ Spec 04 metrics, Jain's fairness per peer group, sub-scores, dominance, diffs |
| `scheduler-engine` | ✅ Greedy + late-acceptance hill climbing (heuristic) backends, profiles, diversity, repair (call-outs), explanations. CP-SAT adapter **never compiled locally**; CI job is non-blocking |
| `scheduler-io` | ✅ Excel/CSV import with preview, department/roster workbooks, CSV, `.ics`, sealed exchange files (lend, commit, rule pack) |
| `scheduler-store` | ✅ Schema v2 (document store), versioned publishing, audit, settings, backup before migration (native) |
| `apps/web` | ✅ Full product UI; web store over official SQLite WASM in OPFS ([ADR-0015](adr/0015-web-store-and-delivery-dependencies.md), Proposed); offline PWA |
| `apps/desktop` | ✅ Tauri 2 commands mirror the engine and store. **Not yet compiled** locally (needs WebKitGTK); compiled by CI |
| CI / delivery | ✅ CI (fmt, clippy, tests, wasm32, web build, size budget, cargo-deny, npm audit, desktop compile), GitHub Pages deploy, draft desktop releases. ⏳ Windows code signing, updater, SBOM |
| Gaps | ⏳ FR-IMP-003 error workbook (errors are listed on screen only); passphrase encryption; storage-persistence prompt |

## Crosscutting concepts

### Rust ↔ TypeScript boundary

- **Coarse-grained API.** For example: `open_snapshot(bytes)`, `generate(run_request) → progress events + candidates`, `score(schedule)`, `apply_edit(edit) → score delta + violations`, `import_xlsx(bytes) → preview`, `export_xlsx(request) → bytes`.
- **Generated types.** Rust structs derive `tsify`, so TypeScript types are generated and never written by hand.
- **Snapshots once, deltas after.** The engine keeps the compiled problem index inside the worker, so live edits send small deltas.
- **One interface, two transports.** `apps/web/src/engine` exposes a single interface implemented by a worker transport (web) and a Tauri-command transport (desktop).

### Solver pipeline

1. The snapshot is compiled into a **problem index**: dense IDs, an eligibility matrix (role, skill level, credential validity, leave), conflicting shift pairs, and incremental totals.
2. The **registry** filters to the backends that support the enabled rules.
3. **One solve per profile** runs in parallel: workers on web, threads on desktop.
4. The independent **checkers** verify each result, then the **scoring engine** scores it.

### Time

Instants are stored in UTC along with the department's IANA time zone. Shift instances are expanded with `chrono-tz`, using real durations so daylight-saving changes are handled correctly.

### Privacy and security

| Control | Implementation |
|---|---|
| No data egress | No backend, no telemetry. CSP `connect-src 'self'` on the web. The Tauri updater is the only remote call and can be turned off. |
| Encryption at rest | Desktop: SQLCipher passphrase (optional). Web: passphrase encryption on download (AES-256-GCM, Argon2id). Device encryption recommended. |
| Untrusted files | Size limits, schema checks, no formula or macro evaluation, checksums on exchange files |
| Desktop isolation | Tauri capabilities allow only the app's own commands. Paths come only from native dialogs. |
| Supply chain | Lockfiles; SHA-pinned GitHub Actions; `cargo deny` (licenses, RustSec advisories, sources) and `npm audit` in CI; releases built only in CI as drafts. Planned: Windows code signing, SBOM |

### Future integration path

The versioned exchange payloads ([05](../specs/05-import-export-exchange.md#exchange-files)) and external keys keep these options open without redesign:
- HR or EHR connectors, for example FHIR R4 (Fast Healthcare Interoperability Resources) resources `Practitioner`, `PractitionerRole`, `Schedule` and `Slot`
- an optional sync service

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Heuristic quality vs CP-SAT | Weaker schedules on the web | Compare-solvers mode; benchmark scenarios in CI; desktop Auto picks CP-SAT |
| Two store implementations (Rust desktop, TypeScript web) | Behavior drift between platforms | Shared SQL migrations and `WorkspaceStore` contract; planned cross-store conformance test ([ADR-0015](adr/0015-web-store-and-delivery-dependencies.md)) |
| `chrono` / `chrono-tz` declared unmaintained (RUSTSEC-2026-0543/0555) | No security fixes for date handling | Acknowledged in `deny.toml`; evaluate migrating to `jiff` |
| Browser storage eviction | Data loss on the web | `navigator.storage.persist()`, backup reminders, easy download |
| CP-SAT packaging for Windows and Linux | Release complexity | Build once in CI and pin the version; the heuristic keeps everything working without it |
| HeroUI / React churn | Upgrade cost | Design-system wrapper; pinned versions; Storybook visual checks |
| Large roster grids | UI lag | Virtualization; incremental scoring in the worker |
| JS ↔ WASM chattiness | Latency | Snapshot once, deltas after; batched calls |
