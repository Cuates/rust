# MKV Filter Metadata (`mkv-filter-metadata/CLAUDE.md`)

Inherits all global laws, code standards, and execution protocols from `../CLAUDE.md`.

## App Context

- **Domain:** Cross-platform desktop utility for filtering and cleaning MKV container metadata using bundled FFmpeg / FFprobe / MKVMerge sidecars.
- **Root:** `mkv-filter-metadata/`
- **Frontend:** `frontend/` (`frontend/src/routes/guide/+page.svelte` for end-user docs)
- **Backend:** `backend/` (`backend/Cargo.toml`, `backend/tauri.conf.json`)

## CI/CD & Releases (at `rust/` root)

- **CI Workflow:** `../.github/workflows/mkv-filter-metadata-ci.yml`
- **Release Workflow:** `../.github/workflows/mkv-filter-metadata-release.yml`
- **Composite Setup Action:** `../.github/actions/mkv-filter-metadata-setup/`
- **Release Tag Pattern:** `mkv-filter-metadata-v*` (e.g., `mkv-filter-metadata-v2.4.0`)

## App-Specific Constraints

- New or changed code that writes large FFmpeg outputs must isolate them in a hidden `.processing_tmp` directory in the same parent folder as `processed_files`, then atomically rename via `std::fs::rename` upon completion.
- Clean up orphaned temporary files on failure.
- Normalize media file paths and handle spaces and Unicode characters safely across Windows, macOS, and Linux.
- Keep Rust metadata structs serializing cleanly to the TypeScript/Zod schemas generated via `pnpm run generate:types`.
