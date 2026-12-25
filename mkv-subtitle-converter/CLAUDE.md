# App Context: MKV Subtitle Converter

> **Note:** This file extends the root `rust/CLAUDE.md`. All global laws (3-state `task.md`, Approval Pause, Track & Destroy, and Circuit Breaker) apply here.

## Overview

- **Purpose:** Cross-platform desktop application for extracting and converting subtitle tracks from MKV media files.
- **Local Tracking Files:** `task.md` and `implementation_plan.md` live in this subfolder root.

## Key Paths

- **User Guide:** `frontend/src/routes/guide/+page.svelte`
- **Tauri Backend Commands:** `backend/src/commands.rs`
- **Tauri Config:** `backend/tauri.conf.json`
- **Generated IPC Types:** `frontend/src/lib/types/ipc.ts`
- **CI Workflow:** `../.github/workflows/mkv-subtitle-converter-ci.yml`
- **Release Workflow:** `../.github/workflows/mkv-subtitle-converter-release.yml` (triggered by `mkv-subtitle-converter-v*` tags)
- **Setup Action:** `../.github/actions/mkv-subtitle-converter-setup`

## Domain-Specific Constraints

- **Subtitle Encoding & Formats:** Preserve UTF-8 encoding and line-ending compatibility across OS targets when extracting or converting subtitle streams.
- **Temp Media Handling:** Use hidden temporary directories (e.g., `.processing_tmp`) for intermediate extraction/conversion outputs and atomically move completed files to their destination, ensuring cleanup on error.
- **IPC Payloads:** Keep Rust subtitle/job structs strictly aligned with `frontend/src/lib/types/ipc.ts` via `pnpm run generate:types` (enforced by CI).
