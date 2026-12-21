# Privacy (always applies)

Full standard: @docs/standards/security-privacy.md

- This is a **public, local-first** tool. Code must never send user data anywhere. No telemetry, analytics, remote fonts or scripts, or CDNs. The only allowed network call is the optional desktop update check.
- Use synthetic data only ("Avery Example", "Jordan Sample", …) in code, tests, fixtures, the sample workspace, docs, screenshots and commit messages. If a user pastes real data, replace it with synthetic data and say so.
- No personal-data fields such as national ID, date of birth, address, personal phone or medical reason without a justifying spec change. Leave and call-outs are stored as a category only.
- Excel, workspace, exchange and pack files are untrusted input: size limits, schema and version checks, no formula or macro evaluation.
- No names or leave data in logs or `console.log`. Use IDs.
- Run `/security-review` for changes to file parsing, encryption, the CSP, Tauri capabilities or commands, the updater, or dependencies.
