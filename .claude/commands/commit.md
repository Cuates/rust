# Autonomous Git Commit, Push & Pull Request

Inspect local changes, craft a Conventional Commit message, commit on a task branch, push, and open a pull request.

## Branch Description (Optional)
$ARGUMENTS

## Execution
1. Run `git status` and `git diff`, and read any untracked Rust, TypeScript, Svelte, or config files.
2. Delete any temporary files created during inspection before staging. **Never stage or commit temporary scratch plan files** (such as `task.md` or `implementation_plan.md`).
3. **Pick the Branch:**
   - On `main`: run `git fetch origin main`. If local `main` has commits that `origin/main` lacks, halt and report them. Otherwise create `<type>/<scope>-<short-description>` as defined in `CLAUDE.md` with `git switch -c`, using the description above if one was given.
   - On a task branch: stay on it. If its pull request is already merged, halt and say so.
4. Format using Conventional Commits:
   - **Header:** `<type>(<scope>): <imperative subject under 50 chars>`
   - **Types:** `feat`, `fix`, `refactor`, `chore`, `docs`, `test`, `ci`
   - **Scopes:** `(frontend)`, `(backend)`, `(ipc)`, `(config)`, `(root)`, `(ci)`
   - **Body:** Blank line, then concise bullets explaining *why* and summarizing key changes.
   - **Footer:** Add `BREAKING CHANGE:` if IPC signatures, TS payloads, or core Rust traits changed incompatibly.
5. **Zero AI Attribution:** Never include `Co-Authored-By:` trailers, contributor credits, or any AI/Claude/Anthropic verbiage in the branch name, commit or pull request.
6. **Display Before Pushing:** Output the branch name and full commit message in a Markdown code block so they are visible while the commit and push execute.
7. Stage only the intended files, then run `git commit` and `git push -u origin <branch>`. **Never force-push (`--force` / `-f`).**
8. **Open the Pull Request:** If the branch has none, run `gh pr create --base main` with the commit header as the title and the body bullets as the description. If it has one, update its description to cover the new commit. If `gh` is unavailable, give the GitHub compare link instead.
9. **Check the Description:** Read it back with `gh pr view <number> --json body` and remove any footer, "Requested by" line, session or project link, or hidden attribution comment, as `CLAUDE.md` requires. Read it again to confirm.
10. Output the commit hash, branch and pull request link. Remind the user to run `/merge` when ready.
