# Rust Monorepo — Global Agent Laws (`CLAUDE.md`)

## Workspace Overview

This repository (`rust/`) hosts cross-platform desktop applications built with:

- **Backend:** Tauri 2.0 + Rust (`backend/`)
- **Frontend:** Svelte 5 + TypeScript + SCSS (`frontend/`)
- **Package Manager:** `pnpm` workspaces
- **CI/CD:** Shared GitHub Actions at the `rust/` root (`.github/workflows/` and `.github/actions/`)

### Active Sub-Projects

- `file-finder/`
- `mkv-filter-metadata/`
- `mkv-subtitle-converter/`

All binaries, file paths, and CI pipelines must remain strictly cross-platform (Windows, Linux, macOS).

---

## Agent Mode Execution Protocol

### 1. Autonomous Progression

- Once a `/plan` is **Approved** (or when running self-contained commands like `/hygiene`, `/build`, `/bump`, `/docs-sync`, `/commit`, `/merge`, or `/tag`), execute all tasks continuously from start to finish without pausing between steps.
- Track all multi-step work using **Claude's built-in task list** (never create a `task.md` file on disk). Prefix every task title with its logical domain (e.g., `[Config]`, `[Frontend]`, `[Backend]`, `[IPC]`, `[CI/CD]`, `[Cleanup]`) and update task states natively as you work.

### 2. When to Pause and Prompt the User

Stop and ask for human input **only** when one of the following occurs:

1. **Phase 1 Approval:** Before writing application code during planning (Plan Mode or the `/plan` sidebar).
2. **Circuit Breaker Triggered:** If compilation, linting, or tests fail after **three (3)** fix attempts, halt immediately, state `CIRCUIT BREAKER TRIGGERED`, provide the raw error output, and wait.
3. **Scope / Architecture Drift:** If execution uncovers a required architectural change, breaking IPC change, or out-of-scope modification not covered by the approved plan, add it to your built-in task list (with its `[Domain]` prefix) and ask before proceeding.
4. **Destructive Git Actions:** Never force-push branches (`--force`/`-f`), delete branches, or force-reset without explicit approval. Standard `git push` of a task branch is permitted during `/commit` and `/deps`, `/merge` may delete the branch of the pull request it has just merged, and tag creation/updates/deletions are permitted when explicitly invoked via `/tag`.

### 3. Track & Destroy (Active Cleanup)

- Always include a final `[Cleanup]` task in your built-in task list.
- Any temporary scratch files, mock media, test scripts, or untracked coverage/log artifacts created during execution must be deleted immediately after use.

### 4. Branches, Commits & Zero-Attribution Policy

- **Never commit or push directly to `main`.** Every change, including documentation, goes on a short-lived branch and reaches `main` through a pull request.
- **Branch names:** `<type>/<scope>-<short-description>`, where `<type>` is a commit type and `<scope>` is the app folder name or `repo`. Branch from the latest `origin/main`, one branch per task.
- **Merging:** Squash-merge only, with `/merge` or when the user explicitly asks. Never merge with failing or pending checks.
- You are authorized to stage, commit, push the task branch, and open a pull request on the user's behalf when executing `/commit` or `/deps`, or when explicitly requested.
- **Never Commit Working Scratch Plans:** Never stage or commit temporary scratch plan files (such as `task.md` or `implementation_plan.md`) at the root or in any sub-project.
- **Strictly No AI Attribution:** Never add `Co-Authored-By:` trailers, contributor credits, "Generated with Claude", or any AI/Anthropic verbiage to branch names, commit messages, PR titles and descriptions, changelogs, or code comments.
- Use Conventional Commits (`feat`, `fix`, `refactor`, `chore`, `docs`, `test`, `ci`) with monorepo scopes: `(frontend)`, `(backend)`, `(ipc)`, `(config)`, `(root)`, or `(ci)`.
- When a command is added or changed, update `docs/commands.md` in the same pull request.

### 5. Code Standards

- **Strict Typing & Constants:** Never introduce `any`/`unknown` in TypeScript, loose `serde_json::Value`/stringly-typed errors in Rust, or hardcoded magic strings/paths—extract constants and keep Tauri IPC types strictly aligned.
- **No Emojis in the App:** Do not use Unicode emojis anywhere in the application UI, Svelte components, status messages, notifications, or in-app guides.
- **Lucide SVG Icons & Brand Logos:** Use Lucide (`https://lucide.dev`) SVG icons for all UI iconography. Keep existing custom brand logo SVGs intact (do not replace or strip brand logos, as Lucide does not maintain brand icons).

### 6. Planning Standards (Native Plan Mode)

When planning, in Plan Mode or the `/plan` sidebar:

- **Scope / Reconciliation:** If external AI proposals are pasted, reconcile each point as `[ACCEPTED]`, `[MODIFIED]`, or `[REJECTED]` with a 1-sentence justification; otherwise list affected files, Tauri IPC commands, Svelte 5 components, and configs.
- **Gap & Risk Check:** Flag Tauri security, IPC serialization, Svelte 5 reactivity, cross-platform path, `pnpm` workspace, and Rust error-handling risks. Verify UI changes use Lucide SVGs, zero emojis, and preserve brand logos.
- **Structure & Handoff:** Group steps by domain (Config, Frontend, Backend/IPC, CI/CD in `../.github/workflows/`). Upon approval, populate the built-in task list with `[Domain]` prefixes and a final `[Cleanup]` task, then execute continuously.
