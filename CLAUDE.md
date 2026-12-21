# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A **free, open-source, local-first** staff scheduler, published as a public GitHub repository (`solmon/staffscheduler`). The same React app runs as a static website, where the Rust engine runs as WASM in Web Workers, and inside Tauri 2 as a desktop app for Windows and Linux, where the engine runs natively. It has no backend. User data never leaves the device.

- Specs: `docs/specs/` (start with [00-overview](docs/specs/00-overview.md)).
- Architecture: [docs/architecture/README.md](docs/architecture/README.md), the C4 model in `docs/architecture/c4/workspace.dsl`, and ADRs in `docs/architecture/adr/`. ADRs 0002–0005 are **superseded** by 0009–0012.
- Standards: `docs/standards/`, loaded automatically through `.claude/rules/` (privacy always; Rust, frontend and docs rules by path).

Order of authority: **Accepted ADRs > specs > standards > code**. If they disagree, fix the disagreement or raise it with the user.

## Commands

Requires Rust (pinned through `rust-toolchain.toml`, including the wasm32 target) and Node ≥ 22.12. Run `nvm use` to pick up `.nvmrc`. The system Node on this machine is 20.16, which is too old.

```bash
npm run setup                 # first time: builds packages/engine-wasm (wasm-pack via npx) + npm install
npm run dev                   # rebuild WASM, then Vite dev server at http://localhost:5173
npm run build                 # WASM + production web build → apps/web/dist
npm test                      # frontend unit tests (Vitest)
npm run lint                  # TypeScript typecheck

cargo test                    # Rust crates (desktop excluded from default-members)
cargo test -p scheduler-core eligibility    # single test by name
cargo clippy --workspace --exclude staffscheduler-desktop --all-targets -- -D warnings
cargo fmt --all
cargo check -p scheduler-wasm --target wasm32-unknown-unknown   # shared crates must stay wasm-safe

npm run desktop:dev           # Tauri dev. Needs WebKitGTK 4.1 + pkg-config on Linux
LD_LIBRARY_PATH=/opt/ortools/lib cargo test -p scheduler-engine --features cpsat   # OR-Tools C++ in /opt/ortools (or $ORTOOLS_PREFIX) + protoc
(cd apps/desktop && npx tauri dev --features cpsat)   # desktop with CP-SAT; build.rs embeds the OR-Tools RPATH
cargo deny --all-features check                   # licenses/advisories/sources policy in deny.toml (CI gate)
node scripts/size-budget.mjs apps/web/dist 3145728 # NFR-OPS-007 first-load budget (CI gate)
```

CI lives in `.github/workflows/` (`ci.yml`, `pages.yml`, `release.yml`). Actions are pinned to commit SHAs. Keep that when you add steps.

**Rebuild WASM after changing Rust** (`npm run build:wasm`). `packages/engine-wasm` is generated and gitignored, and its `.d.ts` file is the source of the frontend's engine types.

## Layout and how it fits together

```
crates/scheduler-core     domain model, DST-aware calendar, the single eligibility check, sample data   wasm+native
crates/scheduler-rules    typed rule catalog, scope resolution, evaluator (sink-based), checker        wasm+native
crates/scheduler-scoring  scorecard metrics (spec 04), fairness, dominance, diff                        wasm+native
crates/scheduler-engine   Solver trait, Registry ("auto"), greedy, heuristic (LAHC), run, repair,
                          explain; CP-SAT adapter behind feature `cpsat` (native only, never compiled) wasm+native
crates/scheduler-io       Excel/CSV import + preview, workbooks, roster, .ics, sealed exchange files   wasm+native
crates/scheduler-store    SQLite workspace (.ssched): PRAGMA user_version migrations in migrations/*.sql native
crates/scheduler-wasm     wasm-bindgen API; serde-wasm-bindgen + tsify types (unchecked_*_type attrs)   wasm
apps/web                  React 19 + Vite + Tailwind v4 + HeroUI v3; src/app (state, shell), screens,
                          storage (web store worker over @sqlite.org/sqlite-wasm), platform, engine
apps/desktop/src-tauri    Tauri 2 shell; engine commands mirror the WASM API; ws_* commands wrap the store
```

- **One engine interface, two transports.** `apps/web/src/engine/client.ts` uses a Comlink worker (`worker.ts`, which loads the WASM) on the web, and Tauri `invoke` on desktop. Platform detection lives **only** in `src/platform/`. When adding an engine call, add it in four places: `scheduler-wasm`, the desktop command, `src/engine/api.ts` (`EngineApi`), and both transports (`worker.ts`, the native client in `client.ts`).
- **Two workspace stores, one schema** ([ADR-0015](docs/architecture/adr/0015-web-store-and-delivery-dependencies.md), Proposed). Desktop uses `scheduler-store` (Rust). The web uses `apps/web/src/storage/sqlite-worker.ts`, which loads the **same** `crates/scheduler-store/migrations/*.sql`. Schema or store-behavior changes go in both, plus the `ws_*` commands and `src/storage/types.ts`.
- **Option fields** are typed `T | undefined` by tsify, but the JSON-compatible serializer returns `null`. Send `undefined` from TypeScript and test with `== null`.
- **No `tsify` `into_wasm_abi`.** It's deprecated because it leaks memory. Types derive `Tsify` for generated `.d.ts` only. Values cross the boundary through `serde_wasm_bindgen`, with `#[wasm_bindgen(unchecked_return_type = "…")]` and `unchecked_param_type` for typing.
- **Eligibility is computed once**, in `Staff::eligibility` (returns `Ineligible` reason codes). Every backend and the checker must reuse it. Every backend's output is verified by `scheduler_engine::check`, and `every_backend_passes_checker_on_demo` loops over the registry.
- **Not yet built:** the FR-IMP-003 error workbook (import errors are listed on screen), passphrase encryption, a cross-store conformance test, and Windows code signing.

## Frontend specifics

- HeroUI **v3**: compound components (`Card.Header`, `Card.Content`), `onPress`/`isDisabled` (React Aria), Button variants `primary | secondary | tertiary | outline | ghost | danger`, Chip `color`/`variant`. Dark mode is the `.dark` class plus `data-theme` on `<html>`, set by `ThemeProvider` and by `public/theme-init.js` before first paint. Inline scripts are blocked by the CSP.
- Screens import only from `src/design-system/`. Use token classes only (`bg-surface`, `text-muted`, `bg-accent-soft`, `bg-shift-night`, `from-brand-from`, …). Scheduling and brand tokens are defined in `src/index.css`.
- The strict CSP (`connect-src 'self'`) lives in `apps/web/index.html` and `tauri.conf.json`. Keep both in sync. Never add remote origins.
- Headless Chrome `--virtual-time-budget` stalls Web Workers. For visual checks, use real time (for example, a DevTools Protocol script) rather than `--dump-dom` or screenshot timing.

## Project skills

| Skill | Use when |
|---|---|
| `spec-change` | New or changed behavior. **Brainstorm with the user before making large spec edits.** |
| `add-rule-type` | Any new scheduling, labor or fairness rule |
| `add-ui-screen` | Any React screen, component or theme token work |
| `write-adr` | Crate boundaries, dependencies, formats, security, distribution |
| `update-c4-model` | Structural changes or diagram requests (validation needs Docker, whose daemon isn't reachable here) |

## Constraints

- Public repository: no internal organization names, systems or people in code or docs. Synthetic data only.
- No telemetry and no remote resources. The only allowed network call is the optional desktop update check.
- License: **MIT** ([ADR-0014](docs/architecture/adr/0014-open-source-license.md), `LICENSE`). New dependencies must be permissively licensed and MIT-compatible.
