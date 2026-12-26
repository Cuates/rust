# Release Tag Management

Create, update, or delete Git release tags (`<app>-v<version>`) for the active sub-project.

## Action / Arguments (Optional)
$ARGUMENTS

## Execution
1. **Resolve Tag Name:**
   - Determine `<app>` from the active sub-project directory (e.g., `mkv-filter-metadata`, `mkv-subtitle-converter`) and `<version>` from `package.json`, `backend/Cargo.toml`, and `backend/tauri.conf.json`. Ignore a manifest that has no version field.
   - If the manifest versions do not match, halt and report the mismatch.
   - Default tag name is `<app>-v<version>` (unless a specific version or full tag name is passed with `delete`).
   - If the sub-project has no release workflow in `../.github/workflows/`, say that the tag will not trigger a release.

2. **CI Gate (create and `update` only):**
   - Skip with a note if the sub-project has no `../.github/workflows/<app>-ci.yml`.
   - Tags are cut from `main`. If another branch is checked out, halt and say to run `/merge` or switch to `main`.
   - Run `git fetch origin main`. If `HEAD` is not on `origin/main`, halt and say so.
   - Run `gh run list --workflow <app>-ci.yml --branch main --limit 1 --json status,conclusion,headSha`. Halt unless that run completed with `success`. If it is still running after a merge, say so and ask the user to run `/tag` again when it finishes.
   - Workflows are path-filtered, so `HEAD` may have no run of its own. Halt if `git diff <headSha> HEAD` shows changes under `<app>/`, `.github/workflows/<app>-*` or `.github/actions/<app>-setup/`.
   - If `gh` is unavailable, say that CI was not checked and ask before continuing.

3. **Route by Action:**
   - **Default (no arguments — Create & Push):**
     1. Run `git status --porcelain`. If there are uncommitted changes, halt and ask the user to run `/commit` first.
     2. Check if `<app>-v<version>` already exists locally or on `origin`. If it does, halt and ask whether to run `/tag update` instead.
     3. Run `git tag <app>-v<version>` and `git push origin <app>-v<version>`.
   - **`update` (Move Existing Tag to `HEAD`):**
     1. Run `git status --porcelain`. If there are uncommitted changes, halt and ask the user to run `/commit` first.
     2. Run `git tag -f <app>-v<version>` and `git push origin <app>-v<version> --force`.
   - **`delete [version|tag]` (Remove Local & Remote Tag):**
     1. Resolve the target tag (defaults to `<app>-v<version>` if no version/tag is provided).
     2. Delete locally (`git tag -d <tag>`, ignoring if absent locally) and remotely (`git push origin --delete <tag>`, ignoring if absent on `origin`).

4. **Confirmation:** Output the action taken, the exact tag name, and the commit hash it points to (or confirmation of deletion).
