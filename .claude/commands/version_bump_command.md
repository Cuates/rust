# Release Version Bump

Bump the active sub-project's version number to **$ARGUMENTS** across all relevant configuration files so the Svelte frontend, Rust workspace crates, and Tauri configuration stay synchronized.

## Phase 1: Full-Stack File Audit & Strategy
1. **The Audit:** Provide a bulleted list of the exact file paths you intend to modify. Explicitly check: sub-project root `package.json`, `frontend/package.json`, `backend/Cargo.toml`, `backend/tauri.conf.json`, `CHANGELOG.md`, and `README.md`.
2. **Dual-Lockfile Protocol:** Acknowledge that you will **NOT** manually edit `backend/Cargo.lock` or `pnpm-lock.yaml`. Instead, you will run `pnpm install` and `cargo check --manifest-path backend/Cargo.toml` to safely regenerate both lockfiles after updating manifests.
3. **Release Tag Note:** Note the matching Git tag format (`<app-name>-v$ARGUMENTS`) that triggers the release workflow in `../.github/workflows/`.
4. **Approval Pause:** Do not output modified file contents or run commands yet. Wait for explicit approval.

## Phase 2: Task Management (Upon Approval)
Append these tasks to `task.md` under `## Release Version Bump`, initialized as `- [ ]`. Wait for the command to proceed.

## Phase 3: Execution
Follow the **Strict Execution Protocol** in `CLAUDE.md`, plus:
- **Complete Code Blocks:** Provide complete, copy-pasteable code for modified files (targeted diffs are allowed for massive files like `CHANGELOG.md`).
- **Automated Markdown Linting:** After modifying any `.md` file, run `pnpm run lint:md` (or `pnpm exec markdownlint "**/*.md"`). Fix formatting errors immediately, or apply targeted `<!-- markdownlint-disable -->` comments if valid elements trigger a rule.