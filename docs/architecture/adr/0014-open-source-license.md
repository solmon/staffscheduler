# ADR-0014: Open-source license — MIT

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Project maintainer |

## Context

The project is a free, public tool in a public GitHub repository. Its bundled dependencies are permissively licensed:

- Tauri: MIT/Apache-2.0
- OR-Tools: Apache-2.0
- HiGHS: MIT
- SQLite: public domain
- SQLCipher Community: BSD
- React: MIT
- HeroUI v3: Apache-2.0

## Decision

License the project under the **MIT License**.

- The `LICENSE` file is at the repository root.
- Set `license = "MIT"` in Cargo and npm manifests.
- In CI, check that dependency licenses are permissive and MIT-compatible (`cargo deny`, plus a license check for npm packages).

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| **MIT** ✅ | Simplest, most widely understood; maximum adoption | No explicit patent grant; allows closed-source forks |
| MIT OR Apache-2.0 | Rust ecosystem convention; Apache adds a patent grant | Two license files; slightly more for contributors to understand |
| AGPL-3.0 | Forks that are offered as hosted services must stay open | Discourages adoption by organizations |

## Consequences

- **Positive:** Easy for anyone to use, modify and redistribute.
- **Negative:** No explicit patent grant. Apache-2.0 dependencies keep their own license and NOTICE obligations, which must be included in redistributed builds.
- **Follow-ups:**
  - Generate third-party license notices for desktop and web release bundles.
  - Add CONTRIBUTING.md. Decide whether contributions need a Developer Certificate of Origin (DCO) sign-off.
