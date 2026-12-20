# Validation & QA Plan

Generate a comprehensive, step-by-step validation plan to verify that our recent implementation succeeded across the entire cross-platform Tauri/Svelte sub-project.

## Phase 1: Validation Strategy & Traceability Audit
Structure your response with the following domains:

1. **Implementation Traceability Audit:** Review the finalized implementation plan and list every implemented feature or modification (frontend and backend). Next to each item, explicitly state which validation step below tests it. Do not gloss over any item.
2. **Backend Logic & Tauri Core (Rust):** Provide Windows-compatible terminal commands (`cargo test --manifest-path backend/Cargo.toml`, etc.) to verify core logic, file handlers, and native API interactions.
3. **Frontend UI & IPC Bridge (Svelte 5 / TS):** Provide commands and methods (e.g., Vitest, Playwright) to validate Svelte 5 components, reactivity, and Tauri IPC payload serialization.
4. **Cross-Platform CI/CD Pipeline:** Outline steps to validate automated builds, linting (`cargo clippy` / `eslint` / `pnpm run lint:md`), and formatting (`cargo fmt` / `prettier`), referencing the app's CI/release workflows in `../.github/workflows/`.
5. **Manual QA Desktop Scenarios:** Provide 3–5 critical end-to-end user flows to test locally via `pnpm tauri dev` (native dialogs, UI rendering, state updates).
6. **Track & Destroy (QA Cleanup):** Include a final checklist item to remove any temporary files, scratch data, or test scripts generated during QA.
7. **Approval Pause:** Output only the validation plan and wait for explicit approval.

## Phase 2: Task Management (Upon Approval)
Append these QA steps to `task.md` under a `## Validation & QA` header, initialized as `- [ ]`. Wait for the command to proceed with the first task.

## Phase 3: Execution
Follow the **Strict Execution Protocol** in `CLAUDE.md`. If validation uncovers a bug, do not fix it silently—append it to `task.md` and ask for permission first.