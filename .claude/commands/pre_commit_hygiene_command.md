# Pre-Commit Hygiene Pipeline

Run our workspace hygiene checks sequentially to ensure the full-stack codebase is in pristine condition before committing to GitHub.

## Phase 1: Task Management (Initialization)
Your very first action is to append the following pipeline tasks to `task.md` under `## Pre-Commit Hygiene & Validation`, initialized as `- [ ]`:

- `pnpm run generate:types` (Exports Rust backend types to Zod/TS schemas for the frontend)
- `pnpm run check` (TypeScript checks on frontend; `cargo check` on backend)
- `pnpm run check:deadcode` (`knip` on frontend; `clippy -D dead_code` on backend)
- `pnpm run fix` (Formats/lints Svelte/TS; `cargo fmt` / `clippy --fix` on Rust)
- `pnpm run lint:md` (Lints all Markdown files)
- `pnpm run app-info` (Prints active `tauri info` environment state)
- `pnpm run audit` (Scans `pnpm` and `cargo` dependency trees for vulnerabilities)
- `pnpm run test` (Executes unit tests across frontend and backend)
- `pnpm run test:coverage` (Generates test coverage reports for both ecosystems)

Do not execute any commands yet. Output the updated `task.md` snippet and wait for the command to proceed with the first task.

## Phase 2: Strict Sequential Execution
Follow the **Strict Execution Protocol** in `CLAUDE.md`, plus:
- **Sequential Execution:** Run each `pnpm run` command one by one. Never chain them with `&&`. Evaluate each output independently across both tech stacks.
- **Artifact Cleanup:** Immediately delete any untracked temporary files or coverage directories (e.g., `lcov.info`, `coverage/`, `audit_results.txt`) if they are not ignored by `.gitignore`.