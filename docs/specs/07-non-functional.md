# 07 — Non-Functional Requirements

| | |
|---|---|
| **Status** | Draft v0.2 — local-first public tool |
| **Decisions** | [ADR-0009](../architecture/adr/0009-local-first-web-and-desktop-distribution.md) · [ADR-0010](../architecture/adr/0010-react-tailwind-heroui-frontend.md) · [ADR-0011](../architecture/adr/0011-pluggable-solver-backends.md) · [ADR-0012](../architecture/adr/0012-sqlite-workspace-file.md) |

## Summary

The tool runs entirely on the user's device, either in a modern browser or as a Windows or Linux desktop app. It must load quickly, handle a department of up to about 2,000 employees, generate candidates within minutes, and repair a call-out within seconds. Privacy comes from architecture: no server, no accounts, no telemetry. Users own their workspace files, so the app helps them keep those files safe with backup reminders, optional encryption and clear guidance.

## Platform and distribution

| ID | Requirement | Pri. |
|---|---|---|
| NFR-OPS-001 | **Web:** the current and previous major versions of Chrome, Edge, Firefox and Safari. Needs WebAssembly, Web Workers and OPFS (Origin Private File System). | M |
| NFR-OPS-002 | **Desktop:** Windows 10/11 x64 (MSI and NSIS installers) and Linux x64 (AppImage, `.deb`), built with Tauri 2. macOS is deferred. | M |
| NFR-OPS-003 | **Offline:** after the first load, the web app works offline as an installable PWA. The desktop app never needs a network connection. | M |
| NFR-OPS-004 | **Distribution:** web as static files (default host GitHub Pages). Desktop installers through GitHub Releases. Windows installers are code-signed. | M |
| NFR-OPS-005 | **Updates:** web updates on reload, with an "update available" prompt from the service worker. Desktop updates through the Tauri updater, which reads a signed static manifest (optional, can be turned off). | S |
| NFR-OPS-006 | **Licensing:** only permissively licensed dependencies are bundled. Commercial solvers are bring-your-own-license and never bundled ([ADR-0011](../architecture/adr/0011-pluggable-solver-backends.md)). | M |
| NFR-OPS-007 | **Download size:** initial web download (gzip) ≤ 3 MB, excluding optional solver modules, which load on demand. | S |

## Scale and performance

Reference device: 4-core laptop, 16 GB RAM. Web = Chrome, desktop = native.

| ID | Operation | Web target | Desktop target | Pri. |
|---|---|---|---|---|
| NFR-PERF-001 | Workspace capacity | 10 departments, 5,000 employees, 24 months of history | same | M |
| NFR-PERF-002 | Department size | up to 2,000 employees, 20 shift templates, 100 jobs | same | M |
| NFR-PERF-003 | Cold start to a usable home screen | ≤ 3 s (cached) | ≤ 3 s | S |
| NFR-PERF-004 | 4 candidates, 500 employees, 1 month | ≤ 5 min (heuristic, parallel workers) | ≤ 5 min (CP-SAT or heuristic) | M |
| NFR-PERF-005 | 4 candidates, 2,000 employees, 1 month | ≤ 20 min, first feasible result early | ≤ 15 min | S |
| NFR-PERF-006 | Call-out repair, first option, 500 employees | ≤ 30 s | ≤ 15 s | M |
| NFR-PERF-007 | Excel import of 5,000 employees to the change preview | ≤ 15 s | ≤ 10 s | M |
| NFR-PERF-008 | Open a workspace (5,000 employees, 24 months) | ≤ 5 s | ≤ 3 s | S |
| NFR-PERF-010 | Re-score after a manual edit (500 employees, 1 month) | ≤ 200 ms | ≤ 200 ms | M |
| NFR-PERF-011 | The UI stays responsive (no frame longer than 100 ms) while solving | Solvers run in Web Workers | Solvers run off the UI thread | M |

## Privacy and security

v1 holds workforce data, which may include sensitive leave information. It holds no patient data. The **project never receives user data**, so it isn't a HIPAA business associate. These controls protect users on their own devices and keep the project's privacy promise verifiable.

| ID | Requirement | Pri. |
|---|---|---|
| NFR-SEC-001 | **No data egress.** No telemetry, analytics, crash reporting or remote fonts or scripts. The only network request allowed is the optional desktop update check. The Content Security Policy (CSP) enforces this on the web. | M |
| NFR-SEC-002 | **Encryption at rest:** on desktop, optional SQLCipher workspace encryption with a passphrase. On the web, optional passphrase encryption when downloading (AES-256-GCM, Argon2id key derivation). The app recommends device encryption when real data is loaded. | M |
| NFR-SEC-003 | **Data minimization:** only fields relevant to scheduling ([01](01-domain-model.md#employee)). Leave is stored as a category only. | M |
| NFR-SEC-004 | **Change history:** every change to data, rules and schedules is recorded in the workspace (timestamp, entity, before and after) for traceability and undo across sessions. Hash chaining is a "Could". | M |
| NFR-SEC-005 | **No sensitive data in logs or console output.** Use internal IDs. | M |
| NFR-SEC-006 | **Safe file parsing:** Excel, workspace and exchange files are untrusted input. Enforce size limits, a schema check, and no formula evaluation or macro execution. | M |
| NFR-SEC-007 | **Desktop isolation:** Tauri capabilities expose only the app's own commands. No shell or general file-system access from the UI. File paths come only from native file dialogs. | M |
| NFR-SEC-008 | **Supply chain:** lockfiles committed; `cargo audit`, `cargo deny` and `npm audit` in CI; release builds from CI only; signed installers; Software Bill of Materials (SBOM) published with each release. | M |
| NFR-SEC-009 | **Synthetic data only** in the repository, demos, screenshots and the built-in sample workspace. | M |

## Reliability

| ID | Requirement | Pri. |
|---|---|---|
| NFR-REL-001 | All changes are transactional. A crash never leaves a half-applied import, acceptance or publish. | M |
| NFR-REL-002 | Changes are saved automatically. A crash loses at most the edit in progress. | M |
| NFR-REL-003 | **Backup reminders:** on the web, the app reminds the user to download the workspace if it has changed and hasn't been downloaded for 7 days, because browser storage can be evicted. The app requests persistent storage. | M |
| NFR-REL-004 | Workspace schemas are versioned and upgraded by automatic migrations. A backup copy is taken first. A newer workspace opened in an older app version is refused with a clear message. | M |
| NFR-REL-005 | Exchange, brand pack and rule pack formats are versioned. Each release reads the current and previous versions. | M |
| NFR-REL-006 | Only one writer per workspace. On the web, a second tab opens it read-only (Web Locks API). On desktop, a lock file is used. | M |

## Usability

See [06 — Usability](06-workflows-ui.md#usability) for WCAG 2.1 AA (Web Content Accessibility Guidelines), keyboard support, undo, and theming requirements.

## Maintainability

| ID | Requirement | Pri. |
|---|---|---|
| NFR-OPS-010 | The standards in [`docs/standards/`](../standards/README.md) are enforced in CI. | M |
| NFR-OPS-011 | Each rule type meets the completeness checklist ([02](02-rules-catalog.md#requirements-for-every-rule-type)), including declared support for each solver backend. | M |
| NFR-OPS-012 | Each requirement ID is traceable to a test or a documented manual check. | S |
