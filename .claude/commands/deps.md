# Dependency Updates

Triage open Dependabot pull requests and apply the updates that pass cleanly.

## Target Sub-Project (Optional)
$ARGUMENTS

## Execution
1. **Start Clean:** Run `git status --porcelain`. If there are uncommitted changes, halt and ask the user to run `/commit` first.
2. **List Updates:** Run `gh pr list --author "app/dependabot" --state open`. Limit the list to the target sub-project, or cover every sub-project and GitHub Actions if none is given. If `gh` is unavailable, say so and halt.
3. **Read Holds:** Collect the version holds in `CLAUDE.md` and each `<app>/CLAUDE.md`. Skip updates already applied on the current branch.
4. **Sort:**
   - **Safe:** patch and minor updates that no hold covers.
   - **Trial:** TypeScript past 6.0 and `sass-embedded` past 1.x in `mkv-filter-metadata` and `mkv-subtitle-converter`. These are pre-approved if they pass cleanly.
   - **Major:** every other major update, including `0.x` minor updates in Cargo.
   - **Held:** anything a `CLAUDE.md` hold covers.
5. **Apply:** Create one branch per sub-project from the latest `origin/main`, named `chore/<app>-deps`, plus `ci/repo-actions-deps` for GitHub Actions (keep actions pinned to full commit SHAs). Finish steps 5 to 9 on one branch before starting the next. Apply the safe set, then each trial update on its own. Regenerate lockfiles with `pnpm` and `cargo`. Never edit a lockfile by hand.
6. **Verify:** An update is clean only if all of these pass without new code changes beyond routine auto-fixes:
   - `pnpm install` with no new peer dependency warnings
   - `/hygiene`
   - `pnpm -F frontend lint`
   - `pnpm run build --no-bundle`
7. **Revert Failures:** Revert an update that is not clean, restore its lockfile, and report the reason. For a failed trial, keep the held version.
8. **Pause:** List the major updates with a one-line risk note each. Upgrade only the ones the user approves, one at a time, with the same checks.
9. **Open Pull Request:** If anything was applied, commit, push the branch and open a pull request by following `/commit`. Then return to `main`.
10. **Summary:** Output a table of applied, reverted, held and waiting updates, with each pull request link. Remind the user to run `/merge <number>` for each.

## Guardrails
- Never merge, close or comment on a Dependabot pull request. They close on their own once `main` has the update.
- GitHub Actions changes are only proven by CI. Say that they are unverified until it passes.
- Delete any logs or build artifacts created for verification.
