# Production Build

Build installers for one sub-project or all three autonomously (no upfront approval needed).

## Arguments
$ARGUMENTS

Optional: `file-finder`, `mkv-filter-metadata`, `mkv-subtitle-converter` or `all`, plus `--no-bundle` to compile the app without installers.

## Execution
1. **Pick Targets:** Use the named app. If none is named, build the active sub-project, or all three when run from the monorepo root. If an argument matches nothing above, pause and ask.
2. **Record State:** Note the branch, short commit hash and `git status --porcelain` output. Build the working tree as it is, and do not pull, stash or switch branches.
3. **Build Each App:** Work from the app folder, one app at a time, running each command separately (never chained with `&&`):
   1. `pnpm install --frozen-lockfile`
   2. `pnpm run build` (append `--no-bundle` if requested)
4. **Allow for Long Builds:** A build can take longer than the foreground command limit. Run it in the background and wait for it to finish.
5. **Handle Failures:**
   - If a sidecar download fails in the `prebuild` step, retry once, then report it. Never skip or edit a hash check.
   - For any other failure, report the raw error and likely cause, then continue with the next app. Do not change source code, manifests or lockfiles to make a build pass.
6. **Collect Output:** Read the version from `backend/tauri.conf.json`. In `backend/target/release/`, list the app executable and, unless `--no-bundle` was used, the installers under `bundle/` whose names contain that version. Ignore installers left over from older versions.
7. **Summary:** State the branch, commit and whether the tree had local changes. Then output a table of app, version, result and full output paths. Note any tracked file the build changed, and say that nothing was installed or launched.

## Guardrails
- Builds only target the current operating system. Say that other platforms are unbuilt.
- Keep `backend/target/` and `backend/sidecars/`. They are build output and cache, not temporary files.
- Do not commit, tag or push.
