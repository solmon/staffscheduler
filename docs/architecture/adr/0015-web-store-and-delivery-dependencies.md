# ADR-0015: Web workspace store in TypeScript over official SQLite WASM; delivery dependencies

| | |
|---|---|
| **Status** | Proposed |
| **Date** | 2026-12-21 |
| **Deciders** | Project maintainer |
| **Refines** | [ADR-0012](0012-sqlite-workspace-file.md) (resolves its pending web spike by taking its documented fallback) |
| **Specs** | [NFR-OPS-001/003/004/005/006/007](../../specs/07-non-functional.md#platform), [NFR-OPS-010](../../specs/07-non-functional.md), [05 Workspace files](../../specs/05-import-export-exchange.md#workspace-files-and-backup), [NFR-SEC-001](../../specs/07-non-functional.md#security-and-privacy-hipaa--hitrust-aligned) |

## Context

- ADR-0012 chose one SQLite workspace file (`.ssched`) on both platforms. It planned a spike to run the Rust `scheduler-store` code on wasm32, with a fallback: the official SQLite WASM build driven from TypeScript, using the same SQL migrations.
- Building the product UI (M6/M7) needed working web persistence. The Rust-on-wasm route would need a wasm-targeted SQLite crate with an OPFS VFS inside a worker. It would also add size to an engine bundle that is already about 1.4 MB gzip, against a 3 MB first-load budget (NFR-OPS-007).
- The official build (`@sqlite.org/sqlite-wasm`) ships an **OPFS SyncAccessHandle pool VFS**. It persists durably in a dedicated worker and needs no cross-origin isolation headers (COOP/COEP), which GitHub Pages can't set (NFR-OPS-004).
- The same milestone added three other dependencies and controls that should be on record:
  - list virtualization for large rosters (NFR-PERF)
  - native file dialogs on desktop
  - offline support as a PWA (NFR-OPS-003/005)
  - supply-chain checks in CI (NFR-OPS-006/010)

## Decision

1. **Web store.** `apps/web/src/storage/sqlite-worker.ts` uses `@sqlite.org/sqlite-wasm` (Apache-2.0) with the SAH pool VFS, in a Comlink worker.
   - It loads the **same migration files** as `crates/scheduler-store/migrations/*.sql`.
   - It mirrors the Rust store's operations and row shapes behind the `WorkspaceStore` interface: integrity check, `user_version` guard, publish versioning, audit and settings.
   - Desktop keeps `scheduler-store` (rusqlite) behind the `ws_*` Tauri commands.
   - Both stores save a backup copy before running a migration on an existing file.
2. **Large lists** use `@tanstack/react-virtual` (MIT).
3. **Desktop file dialogs** use `tauri-plugin-dialog` (MIT/Apache-2.0), called **only from Rust commands**. The webview gets no dialog or filesystem capability. JavaScript receives only the bytes or paths the user picked.
4. **Offline PWA.** The service worker is generated at build time by a small Vite plugin: it precaches the app's own static build output and nothing else. There's no new dependency (Workbox and vite-plugin-pwa were considered). Updates are offered with an "Update available, reload" prompt. The worker never caches or intercepts workspace data.
5. **CI supply-chain controls:**
   - GitHub Actions are pinned to commit SHAs.
   - `cargo-deny` enforces the license allowlist, RustSec advisories, wildcard bans and crates.io-only sources (`deny.toml`).
   - `npm audit --omit=dev --audit-level=high` checks shipped JavaScript.
   - A size-budget script enforces NFR-OPS-007.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| Rust `scheduler-store` on wasm32 (e.g. `sqlite-wasm-rs` + OPFS VFS) | One store implementation; no logic drift | Newer, less proven OPFS path; bigger engine bundle; store and engine share a worker or need a second WASM instance; spike cost before any UI could persist |
| **Official `@sqlite.org/sqlite-wasm` from TypeScript** ✅ | Maintained by the SQLite project; durable OPFS without COOP/COEP; same SQL migrations and file format; works today | Store logic (publish versioning, audit) exists twice — Rust and TypeScript — and can drift |
| IndexedDB with serialized documents | No WASM SQLite needed | Breaks ADR-0012's single-file format; no shared migrations; workspace download needs a separate format |
| vite-plugin-pwa / Workbox | Feature-rich caching strategies | Extra dependencies and generated code for a cache-the-build-output need |
| Dialogs through `@tauri-apps/plugin-dialog` from JavaScript | Simpler wiring | Grants the webview dialog and filesystem permissions; larger attack surface if the UI were ever compromised |

## Consequences

- **Positive:**
  - The web app persists workspaces in this milestone.
  - The `.ssched` file is byte-compatible across web and desktop, so files can be downloaded on the web and opened on desktop, and the other way round.
  - First-load download is about 2.0 MB gzip.
  - The app works offline after the first visit.
  - Desktop JavaScript has no file-system or dialog permissions.
- **Negative / trade-offs:**
  - **Two store implementations.** Mitigations: shared migrations, a shared `WorkspaceStore` contract and row shapes, and store tests on the Rust side.
  - **Follow-up:** add a cross-implementation test that runs the same scenario through both stores and compares the resulting files.
  - Browser storage can be evicted. Settings remind users to download copies.
  - Backups in OPFS take pool slots and aren't yet cleaned up automatically.
- **Privacy / compliance (HIPAA/HITRUST-aligned):**
  - All storage stays on the device. OPFS is origin-private.
  - The service worker caches only public static assets.
  - No new network calls.
  - Workspace files contain staff names and schedules, so the Settings screen tells users to keep copies only on storage their organization approves, such as encrypted, access-controlled drives.
  - SHA-pinned actions and cargo-deny support HITRUST-style change and supply-chain controls.
- **Licensing:**
  - All additions are permissive: Apache-2.0, MIT, or MIT/Apache-2.0.
  - `deny.toml` also allows MPL-2.0. This is weak, file-level copyleft used by a few Tauri/WebView crates, and is compatible with distributing an MIT application.
- **Lock-in / cost:**
  - Low. SQLite's file format is the long-term contract, and the store sits behind `WorkspaceStore`, so the Rust-on-wasm route can replace the TypeScript store later without changing the format.
  - No cost to users.
- **Follow-ups:**
  - Cross-store conformance test.
  - OPFS backup retention.
  - Passphrase encryption on download (ADR-0012).
  - RustSec has declared `chrono`/`chrono-tz` unmaintained (RUSTSEC-2026-0543/0555; ignored in `deny.toml` with a reason). Decide on migrating to `jiff`.
  - Windows code signing in the release workflow (NFR-OPS-004).
