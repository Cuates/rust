# Full-Stack Test Coverage Analysis

Analyze the current sub-project codebase and recent changes to identify gaps in test coverage and existing tests that need to be fixed across both the Rust backend and Svelte 5 frontend.

## Phase 1: Full-Stack Coverage Gap Analysis
Break down your analysis into:

1. **Rust Backend (Tauri Core):** Missing unit and integration tests for core business logic, file-system handlers, and data models using `cargo test --manifest-path backend/Cargo.toml`.
2. **Frontend (Svelte 5 & TypeScript):** Missing UI tests, Svelte 5 reactivity/state tests, and utility function tests using our `pnpm` testing framework (e.g., Vitest).
3. **Tauri IPC Integration:** Missing tests or type-checks validating the bridge between Rust structs and TypeScript interfaces for all Tauri commands.
4. **Broken/Outdated Tests:** Existing tests likely to fail due to recent architectural changes (altered IPC signatures, renamed components, path normalization fixes, or CI workflow updates).
5. **Approval Pause:** Do not write test code yet. Output a bulleted checklist of tests to add or fix, explaining why each is necessary, and wait for approval.

## Phase 2: Task Management (Upon Approval)
Append the approved testing tasks to `task.md` under a `## Test Coverage` header (separated by Frontend, Backend, and IPC), initialized as `- [ ]`. Wait for permission before executing.

## Phase 3: Execution
Follow the **Strict Execution Protocol** in `CLAUDE.md`.