# Squash-Merge Pull Request

Check a pull request, squash-merge it into `main`, and clean up its branch. Running this command is the approval to merge.

## Pull Request (Optional)
$ARGUMENTS

## Execution
1. **Find It:** Use the number above, or the open pull request of the current branch. If there is none, halt and ask the user to run `/commit`.
2. **Check the Branch:** Run `git status --porcelain` and `git fetch origin`. Halt if there are uncommitted changes or unpushed commits.
3. **Catch Up:** If the branch is behind `origin/main`, merge `origin/main` into it and push (never rebase or force-push). Halt on conflicts.
4. **Check CI:** Run `gh pr checks <number>`.
   - Pending: wait with `gh pr checks <number> --watch` in the background.
   - Failed or cancelled: halt and report which.
   - The `PR Description` check reads only the description. It tests no files, so leave it out when judging what CI covered.
   - **No checks:** this is not a pass. Each `.github/workflows/<app>-ci.yml` covers only the paths it lists, so read those filters. If the changed files are covered, checks may not have started: wait a minute, look again, and halt if there are still none. If they are not covered, say that nothing was tested by CI and ask before merging.
   - **Partly covered:** name the changed areas that no check covered (such as `docs/`) and ask before merging.
5. **Merge:** Run `gh pr merge <number> --squash --delete-branch --match-head-commit <head-sha>` with an explicit `--subject "<title> (#<number>)"` and `--body` taken from the description, with any AI attribution or footer removed.
6. **Clean Up:** Run `git switch main` and `git pull --ff-only`. Confirm the local and remote task branch are gone. Delete no other branch. If a deletion is refused, report it.
7. **Summary:** Output the merge commit hash and link, and what CI did or did not cover.
