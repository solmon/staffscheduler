# Staff Scheduler

**Free, open-source, local-first workforce scheduling.** Use it in your browser or install it on Windows or Linux. Your data never leaves your device.

Load your employees, departments, job roles, skills and rules, by hand or from Excel. Generate several candidate schedules for the next month or two, compare them on a clear scorecard (coverage, workload, rest, fairness), accept the best one, and export it back to Excel. When someone calls out, get repair suggestions that change as little as possible.

> **Status: early development.** The architecture and specs are drafted. The app currently runs a sample workspace with a quick-draft solver. See the [roadmap in the specs](docs/specs/00-overview.md#scope).

## Highlights

| | |
|---|---|
| 🔒 **Private by design** | No accounts, no servers, no telemetry. Everything runs on your machine. |
| 🧩 **Role + skill matching** | Jobs require roles, skill levels and valid credentials, so "ICU nurse with Charge ≥ 2" is a real requirement. |
| ⚖️ **Rules as data** | Hours, rest, consecutive shifts, fairness and employee-type limits, configured per department |
| 🧮 **Choose your solver** | A fast built-in solver everywhere, plus Google OR-Tools CP-SAT on desktop (more planned) |
| 📊 **Scored candidates** | Several options per run, each with a scorecard. Compare them side by side. |
| 💾 **Workspaces you own** | A single `.ssched` file (SQLite). Reopen, back up or share it. Excel import and export. |
| 🎨 **Modern UI** | React, Tailwind CSS and HeroUI, with light and dark mode. Brand packs planned. |

## Quick start (development)

Prerequisites: [Rust](https://rustup.rs) (the toolchain is pinned in `rust-toolchain.toml`) and Node.js ≥ 22.12 (`nvm use` reads `.nvmrc`).

```bash
npm run setup     # build the Rust engine to WebAssembly, install JS dependencies
npm run dev       # http://localhost:5173
```

Desktop app (Tauri 2). This needs the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS, such as WebKitGTK on Linux or WebView2 on Windows:

```bash
npm run desktop:dev
```

### Common commands

| Command | What it does |
|---|---|
| `npm run build` | Production web build → `apps/web/dist` (deploy anywhere static) |
| `npm test` / `npm run lint` | Frontend tests / typecheck |
| `cargo test` | Rust tests |
| `cargo clippy --workspace --exclude staffscheduler-desktop --all-targets -- -D warnings` | Rust lints |
| `npm run build:wasm` | Rebuild the WASM engine after Rust changes |
| `cargo test -p scheduler-engine --features cpsat` | CP-SAT backend tests (requires OR-Tools installed) |

## Repository layout

```
apps/web/              React + TypeScript + Tailwind + HeroUI (website and desktop UI)
apps/desktop/          Tauri 2 desktop shell
crates/scheduler-core      domain model and eligibility (role + skills + credentials)
crates/scheduler-engine    solver registry, built-in solvers, optional CP-SAT, independent checker
crates/scheduler-store     SQLite workspace files with migrations
crates/scheduler-wasm      WebAssembly bindings with generated TypeScript types
docs/                  specs, architecture (C4 + ADRs), engineering standards
```

## Documentation

- [Product specs](docs/specs/00-overview.md): scope, domain, rules, engine, scorecard, import/export, UI, non-functional requirements
- [Architecture](docs/architecture/README.md): overview, [C4 model](docs/architecture/c4/workspace.dsl), [decision records](docs/architecture/adr/README.md)
- [Engineering standards](docs/standards/README.md)

## Privacy

Staff Scheduler never transmits your data. The web app is static files plus a strict Content Security Policy that blocks outbound connections. Workspaces live in your browser's private storage or in files you choose. If you load real staff data, use an encrypted device and keep your downloaded workspace files safe.

## License

[MIT](LICENSE) — see [ADR-0014](docs/architecture/adr/0014-open-source-license.md).
