# App Context: MKV Filter Metadata

> **Note:** This file extends the root `rust/CLAUDE.md`. All global laws (3-state `task.md`, Approval Pause, Track & Destroy, and Circuit Breaker) apply here.

## Overview
- **Purpose:** Cross-platform desktop application for inspecting and filtering metadata tracks in MKV media files.
- **Local Tracking Files:** `task.md` and `implementation_plan.md` live in this subfolder root.

## Key Paths
- **User Guide:** `frontend/src/routes/guide/+page.svelte`
- **Tauri Backend Commands:** `backend/src/commands.rs`
- **Tauri Config:** `backend/tauri.conf.json`
- **CI Workflow:** `../.github/workflows/mkv-filter-metadata-ci.yml`
- **Release Workflow:** `../.github/workflows/mkv-filter-metadata-release.yml` (triggered by `mkv-filter-metadata-v*` tags)
- **Setup Action:** `../.github/actions/mkv-filter-metadata-setup`

## Domain-Specific Constraints
- **Media & FFmpeg I/O:** Avoid writing large in-progress video/MKV outputs directly into watched workspace directories; prefer hidden temporary directories (e.g., `.processing_tmp`) with atomic renames (`std::fs::rename`) on completion, and clean up orphaned temp files on failure.
- **Cross-Platform Paths:** Always normalize media file paths and handle spaces/Unicode characters safely across Windows, macOS, and Linux.
- **IPC Payloads:** Ensure Rust metadata structs serialize cleanly to the TypeScript/Zod schemas generated via `pnpm run generate:types`.