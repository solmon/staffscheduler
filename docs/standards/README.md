# Engineering Standards

These standards apply to every change. They are also loaded into Claude Code through `.claude/rules/`, so AI-assisted changes follow them.

| Standard | Scope |
|---|---|
| [Rust](rust.md) | Crate boundaries, errors, dependencies, time, logging, style |
| [TypeScript and React](typescript-react.md) | Frontend boundaries, styling with tokens, accessibility, privacy |
| [Testing](testing.md) | Test levels, synthetic fixtures, solver and checker agreement, performance |
| [Security and privacy](security-privacy.md) | Data handling, no data leaving the device, untrusted files, encryption, Tauri isolation, supply chain |
| [Documentation](documentation.md) | Specs, requirement IDs, ADRs, diagrams, traceability |

## Definition of done (every pull request)

- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test` pass.
- [ ] Shared crates still build for wasm32 (see the [testing standard](testing.md)).
- [ ] Frontend: `npm run lint -w apps/web`, `npm test -w apps/web` and `npm run build -w apps/web` pass. UI changes are checked in light and dark mode.
- [ ] New or changed behavior is covered by tests that name the requirement IDs they verify.
- [ ] Specs, ADRs and C4 model are updated if the behavior or structure changed.
- [ ] No real personal data or PHI anywhere in the diff.
