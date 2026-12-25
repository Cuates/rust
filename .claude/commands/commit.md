# Autonomous Git Commit & Push

Inspect local changes, craft a Conventional Commit message, and commit and push on the user's behalf.

## Execution
1. Run `git status` and `git diff`, and read any untracked Rust, TypeScript, Svelte, or config files.
2. Delete any temporary files created during inspection before staging. **Never stage or commit `task.md` or `implementation_plan.md`** (exclude them from both the commit message and `git add`).
3. Format using Conventional Commits:
   - **Header:** `<type>(<scope>): <imperative subject under 50 chars>`
   - **Types:** `feat`, `fix`, `refactor`, `chore`, `docs`, `test`, `ci`
   - **Scopes:** `(frontend)`, `(backend)`, `(ipc)`, `(config)`, `(root)`, `(ci)`
   - **Body:** Blank line, then concise bullets explaining *why* and summarizing key changes.
   - **Footer:** Add `BREAKING CHANGE:` if IPC signatures, TS payloads, or core Rust traits changed incompatibly.
4. **Zero AI Attribution:** Never include `Co-Authored-By:` trailers, contributor credits, or any AI/Claude/Anthropic verbiage.
5. **Display Before Pushing:** Output the full Conventional Commit message in a Markdown code block so it is visible while the commit and push execute.
6. Stage only the intended files (explicitly excluding `task.md` and `implementation_plan.md`), then run `git commit` and `git push` to the current upstream branch. **Never force-push (`--force` / `-f`).**
7. Output a brief confirmation with the commit hash and pushed branch.
