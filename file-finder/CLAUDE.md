# App Context: File Finder

> **Note:** This file extends the root `rust/CLAUDE.md`. All global laws (3-state `task.md`, Approval Pause, Track & Destroy, and Circuit Breaker) apply here.

## Overview
- **Purpose:** Cross-platform desktop application that searches folders by extension and exports the results as JSON.
- **Local Tracking Files:** `task.md` and `implementation_plan.md` live in this subfolder root.

## Key Paths
- **Tauri Commands and State:** `backend/src/lib.rs`
- **Search and Export Logic:** `backend/src/search.rs`
- **Tauri Config:** `backend/tauri.conf.json`
- **Permissions:** `backend/capabilities/default.json`
- **Main UI:** `frontend/src/routes/+page.svelte`
- **Input Helpers:** `frontend/src/lib/search-input.ts`

## Domain-Specific Constraints
- **Write Destination:** Only the Rust save dialog may set the export path. Never accept a write path from the frontend.
- **JSON Layout:** Exports may be read by other tools. Add optional fields only; do not rename or remove existing ones.
- **Unreadable Paths:** Skip them, record the reason in `skippedPaths`, and continue the scan.
- **Exclusions:** Case-insensitive on every OS, and never applied to the chosen folder.
- **Pinned Tools:** Keep TypeScript on 6.0 until `typescript-eslint` supports newer versions, and `sass-embedded` on 1.x until Vite does.
- **CI:** None yet.
