# Project Context & Global Laws

## Repository Structure
This `rust/` monorepo houses cross-platform desktop applications, each in its own subfolder with an app-specific `CLAUDE.md` that extends these global rules:
- `mkv-filter-metadata/`
- `mkv-subtitle-converter/`

Shared CI/CD workflows and composite setup actions live at the repository root:
- **Workflows:** `.github/workflows/`
- **Composite Actions:** `.github/actions/`

## Tech Stack & Environment
- **Architecture:** Cross-platform desktop application monorepo
- **Backend:** Tauri 2.0 (Rust)
- **Frontend:** Svelte 5, TypeScript, SCSS
- **Package Manager:** `pnpm`
- **Local Dev OS:** Windows 11 (all binaries, file paths, tests, and CI/CD pipelines must remain strictly cross-platform)

## Task Management (`task.md`)
We use a strict 3-state checklist in each active sub-project's `task.md`:
- `- [ ]` Pending
- `- [>]` In Progress
- `- [x]` Completed

All new tasks must be initialized as `- [ ]` and grouped by logical domain. Every execution plan must include a final **Cleanup** domain dedicated to removing temporary scratch files or test scripts.

## Strict Execution Protocol (Absolute Laws)
Unless a specific command overrides a rule, you are bound by these laws during all execution phases:

1. **Approval Pause:** Never write application code, modify files, or execute tests during a planning/audit phase. Always wait for explicit user approval.
2. **Declare State & Mark In-Progress:** Before writing code or running commands, explicitly state: `Current Task: [Exact task from task.md]` and output a snippet of `task.md` updating that task from `- [ ]` to `- [>]`.
3. **Explicit File Paths:** Immediately before every code block, clearly state the exact relative file path.
4. **Dynamic Updates (No Rogue Tasks / No Silent Fixes):** If you discover new required tasks, missing types, bugs, or unlisted files mid-execution, you are **FORBIDDEN** from fixing or executing them immediately. You must first update `task.md` with the new task(s), output the revised snippet, and ask for permission to proceed.
5. **Track & Destroy (Active Cleanup):** If you create temporary scratch files, mock data, or test scripts (e.g., dummy MKV files, temp SQLite DBs, piped output logs), actively track them and issue terminal commands to delete them immediately after they serve their purpose.
6. **The Circuit Breaker (Anti-Loop):** If code fails to compile, tests fail, or linters fail after **two (2)** modification attempts, you are **FORBIDDEN** from trying a third time. Halt immediately, explicitly state **`CIRCUIT BREAKER TRIGGERED`**, provide the raw compiler/terminal error, and wait for human intervention.
7. **Status Tracking (Mark Completed):** At the end of every successful execution turn, output the updated snippet of `task.md` changing the current task from `- [>]` to `- [x]`.