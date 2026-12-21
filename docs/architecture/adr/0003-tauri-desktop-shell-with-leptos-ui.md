# ADR-0003: Tauri 2 desktop shell with a Leptos (WASM) UI

| | |
|---|---|
| **Status** | Superseded by [ADR-0010](0010-react-tailwind-heroui-frontend.md) |
| **Date** | 2026-12-21 |
| **Deciders** | Product owner, lead engineer |
| **Specs** | [NFR-OPS-001..004](../../specs/07-non-functional.md#platform), [NFR-SEC-007](../../specs/07-non-functional.md#security-and-privacy-hipaa--hitrust-aligned), [NFR-PERF-010](../../specs/07-non-functional.md#performance-targets) |

## Context

- The tool is local and runs on Intune-managed Windows machines, which already have WebView2.
- The technology direction calls for Rust and WebAssembly.
- The initial scaffold used a localhost Axum HTTP server, which exposes an unauthenticated local port.

## Decision

- Package the app with **Tauri 2**. The Rust backend runs in the Tauri host process.
- Write the UI in **Leptos (client-side rendering)**, compiled to `wasm32-unknown-unknown` and served by Tauri inside WebView2.
- The UI calls the backend only through **allow-listed Tauri commands**, restricted by Tauri capability files.
- Replace the `scheduler-server` Axum crate with a `scheduler-app` Tauri crate.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| **Axum on localhost + browser** (scaffold) | Simple; any browser works | Open local port with no authentication; no installer or update story; users must keep a server running |
| **Dioxus desktop** | One framework; good developer experience | Desktop mode doesn't run the UI as WASM, so live scoring couldn't share the WASM build; less mature installer, updater and permission model; faster API churn |
| **Tauri 2 + Leptos** ✅ | Signed MSI installer; capability-based least privilege; no network port; WASM UI can reuse the shared crates | Two compile targets; Tauri IPC adds a layer to maintain |
| **Native GUI** (egui, Slint) | Single target | Weaker data-grid and accessibility support; no WASM reuse |

## Consequences

- **Positive:** No exposed port. Least privilege is enforced through capabilities. Deploys through Intune. The rules and scoring crates are reused in the UI.
- **Negative:** The build needs Trunk or Tauri tooling plus the wasm32 target. Leptos and Tauri version upgrades must be coordinated.
- **Compliance:** UI isolation supports NFR-SEC-007. No remote content is loaded.
- **Lock-in / cost:** Open source (MIT/Apache-2.0). Uses the WebView2 runtime that ships with Windows.
- **Follow-ups:** Migrate the scaffold. Define the capability file. Set up MSI signing in CI.
