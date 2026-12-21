# Security and Privacy Standard

This standard applies the requirements in [07 — Privacy and security](../specs/07-non-functional.md#privacy-and-security) to everyday engineering. The project is a **local-first public tool**: it never receives user data, so its privacy promise depends on the code never sending any.

## Data

- **No real data in the repository**: fixtures, docs, screenshots, issues or commit messages. Use synthetic data only.
- **Minimize data.** No national IDs, dates of birth, addresses, personal phone numbers or medical details. A new personal-data field needs a spec change that justifies it.
- **Leave and call-outs** are stored as a category only. Outputs show "Unavailable."
- Exchange files and exports contain only the fields listed in [05](../specs/05-import-export-exchange.md).

## No data egress

- No telemetry, analytics, crash reporting, remote fonts, CDNs or third-party scripts.
- Web Content Security Policy: `default-src 'self'`, `connect-src 'self'`, and `'wasm-unsafe-eval'` for WASM. Add nothing else without an ADR.
- The only allowed network call is the optional desktop update check, against a signed manifest.

## Files are untrusted input

- Excel, workspace, exchange, brand pack and rule pack files: enforce size limits, validate schema and version, never evaluate formulas or macros, and verify checksums on exchange files.
- When opening a workspace file: run `PRAGMA integrity_check`, check the schema version, and back it up before migrating.
- Brand pack images are embedded and size-limited. No remote URLs, and no SVG with scripts (sanitize or rasterize).

## Encryption

- Desktop: optional SQLCipher passphrase. Never store the passphrase. An OS keychain option may be added later.
- Web: optional passphrase encryption on download (AES-256-GCM, Argon2id). Passphrases never touch `localStorage`.
- Show a "use device encryption for real staff data" notice the first time a workspace is created with real data, meaning not the sample workspace.

## Desktop (Tauri) isolation

- Capabilities expose only the app's own commands. No `shell`. File-system access goes only through dialogs.
- Commands accept IDs and data, never arbitrary paths from the UI.

## Logging

- No personal data in logs, the console or error messages. Use internal IDs.

## Supply chain and releases

- Lockfiles (`Cargo.lock`, `package-lock.json`) are committed. CI runs `cargo audit`, `cargo deny` (licenses: permissive) and `npm audit`.
- Releases are built only in GitHub Actions. Windows installers are code-signed. The updater manifest is signed. An SBOM is attached to each release.
- Protect the `main` branch; changes go through pull requests with review.

## Review triggers

Run `/security-review` for changes to: file parsing (Excel, workspace, exchange, packs), encryption, the CSP, Tauri capabilities or commands, the updater, or new dependencies.
