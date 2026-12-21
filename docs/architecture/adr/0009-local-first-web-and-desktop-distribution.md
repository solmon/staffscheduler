# ADR-0009: Local-first public tool, distributed as a static web app and Tauri desktop apps

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Project maintainer |
| **Supersedes** | [ADR-0002](0002-decentralized-department-deployment.md) |
| **Specs** | [00 Principles](../../specs/00-overview.md#product-principles), [07 Platform](../../specs/07-non-functional.md#platform-and-distribution), [05 Exchange files](../../specs/05-import-export-exchange.md#exchange-files) |

## Context

- The project is now a **free, public, open-source tool**, not an internal deployment.
- Users should be able to start in seconds (open a URL) or install a desktop app.
- All scheduling must happen on the user's device. No server should ever receive workforce data.
- Each department or scheduler still owns its own data. Staff shared between departments still need coordination ([ADR-0002](0002-decentralized-department-deployment.md) intent).

## Decision

1. **One codebase, two distributions:**
   - **Web:** a static site (HTML, JS, WASM) that runs entirely in the browser and is installable as a Progressive Web App (PWA) for offline use. Default host: GitHub Pages. Any static host works, including Azure Static Web Apps (free tier) and Cloudflare Pages.
   - **Desktop:** Tauri 2 apps for **Windows** (MSI and NSIS installers) and **Linux** (AppImage, `.deb`), published as GitHub Releases. macOS is deferred, because it needs a paid Apple developer account for signing.
2. **No backend.** No accounts, no telemetry, no remote calls at run time, apart from an optional update check on desktop.
3. **Workspaces are files the user owns** ([ADR-0012](0012-sqlite-workspace-file.md)). Users keep one or more workspaces, each holding one or more departments.
4. **Cross-department coordination keeps the versioned JSON exchange files** from ADR-0002: lending, commitment and rule-pack files. Users move them between workspaces themselves.
5. **Platform differences stay behind one adapter.** File access, storage location and native solver availability are the only things that differ.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| Desktop only | Native solvers everywhere | Install friction; can't just "try it" |
| Hosted SaaS | Collaboration, staff portal | Hosting cost, accounts, and the project would hold user data (security and HIPAA burden) |
| **Static web + desktop** ✅ | Zero-cost hosting; data never leaves the device; try in a browser, install for power | Browser limits: WASM-only solvers, browser storage quotas |

## Consequences

- **Positive:**
  - The privacy promise is easy to keep and to verify, because the code is public.
  - Hosting costs nothing.
  - No user accounts to secure.
- **Negative:**
  - The web build can't run native solvers ([ADR-0011](0011-pluggable-solver-backends.md)).
  - Browser storage can be evicted, so the app must prompt users to download backups.
  - Real-time collaboration isn't possible.
- **Compliance:** The project never processes user data, so it isn't a HIPAA business associate. Users are responsible for their own devices. The app shows guidance about using encrypted devices.
- **Follow-ups:** PWA manifest and service worker; GitHub Actions release pipeline; Windows code signing (for example, Azure Trusted Signing or another Authenticode certificate).
