# File Finder (`file-finder/CLAUDE.md`)

Inherits all global laws, code standards, and execution protocols from `../CLAUDE.md`.

## App Context

- **Domain:** Cross-platform desktop utility that searches folders by extension and exports the results as JSON. No sidecars.
- **Root:** `file-finder/`
- **Frontend:** `frontend/` (main UI in `frontend/src/routes/+page.svelte`; no guide page)
- **Backend:** `backend/` (`backend/Cargo.toml`, `backend/tauri.conf.json`)

## CI/CD & Releases

- CI: `../.github/workflows/file-finder-ci.yml`, with setup in `../.github/actions/file-finder-setup/`.
- No release workflow or release tag pattern yet.

## App-Specific Constraints

- Only the Rust save dialog may set the export path. Never accept a write path from the frontend.
- Exports may be read by other tools. Add optional fields only; do not rename or remove existing ones.
- Skip unreadable paths, record the reason in `skippedPaths`, and continue the scan.
- Exclusions are case-insensitive on every OS and never apply to the chosen folder.
- Keep TypeScript on 6.0 until `typescript-eslint` supports newer versions, and `sass-embedded` on 1.x until Vite does.
