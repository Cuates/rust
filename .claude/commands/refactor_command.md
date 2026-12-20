# Refactoring: Strict Typing & Constants

Clean up the codebase by eliminating hardcoded values (magic strings/numbers) and aggressively eradicating `any` and `unknown` types across both the frontend and backend.

## Phase 1: Codebase Audit & Refactoring Strategy
Scan the workspace and break down your strategy into:

1. **Frontend Strict Typing (Svelte 5 / TS):** Identify `any` or `unknown` in TypeScript files, Svelte component props, and API/state definitions. Propose strict interfaces or types to replace them.
2. **Backend Strict Typing (Rust):** Identify loose typing (e.g., `serde_json::Value`, unconstrained generics, stringly-typed errors) and propose concrete structs, enums, or `thiserror`/`anyhow` implementations.
3. **Tauri IPC Alignment:** Verify that the proposed strict TypeScript interfaces mirror the serialized Rust structs for all Tauri command payloads and responses.
4. **Constant Extraction:** Identify hardcoded values (default paths, OS delimiters, UI text, event names, timeouts) and propose extracting them into dedicated modules (e.g., `backend/src/constants.rs` and `frontend/src/lib/constants.ts`), accounting for cross-platform path normalization.
5. **Approval Pause:** Do not write refactored code yet. Output your audit and wait for explicit approval.

## Phase 2: Task Management (Upon Approval)
Append these tasks to `task.md` under `## Refactoring: Strict Typing & Constants` (separated by Frontend, Backend, and IPC), initialized as `- [ ]`. Wait for the command to proceed.

## Phase 3: Execution
Follow the **Strict Execution Protocol** in `CLAUDE.md`.