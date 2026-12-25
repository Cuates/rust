# MKV Subtitle Converter (`mkv-subtitle-converter/CLAUDE.md`)

Inherits all global laws, code standards, and execution protocols from `../CLAUDE.md`.

## App Context

- **Domain:** Cross-platform desktop utility for extracting and converting MKV and loose `.srt` subtitles to `.ass` using bundled FFmpeg / FFprobe sidecars.
- **Root:** `mkv-subtitle-converter/`
- **Frontend:** `frontend/` (`frontend/src/routes/guide/+page.svelte` for end-user docs)
- **Backend:** `backend/` (`backend/Cargo.toml`, `backend/tauri.conf.json`)

## CI/CD & Releases (at `rust/` root)

- **CI Workflow:** `../.github/workflows/mkv-subtitle-converter-ci.yml`
- **Release Workflow:** `../.github/workflows/mkv-subtitle-converter-release.yml`
- **Composite Setup Action:** `../.github/actions/mkv-subtitle-converter-setup/`
- **Release Tag Pattern:** `mkv-subtitle-converter-v*` (e.g., `mkv-subtitle-converter-v1.0.0`)

## App-Specific Constraints

- Isolate large FFmpeg writes using a hidden `.processing_tmp` directory in the same parent folder as `processed_files`, then atomically rename via `std::fs::rename` upon completion.
- Clean up temporary files on error.
- Preserve UTF-8 encoding and line-ending compatibility across OS targets when extracting or converting subtitle streams.
- Keep Rust subtitle/job structs strictly aligned with `frontend/src/lib/types/ipc.ts` via `pnpm run generate:types` (enforced by CI).
