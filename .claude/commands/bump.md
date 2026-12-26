# Release Version Bump

Synchronize a release version bump across the active sub-project autonomously.

## Target Version
$ARGUMENTS

## Execution
1. **Validate Input:** If no target version is provided above, pause and ask for it before proceeding.
2. **Use a Branch:** If on `main`, run `git pull --ff-only` and create `chore/<app>-release-<version>`.
3. **Update Manifests:** Locate and update the version string across `package.json`, `frontend/package.json`, `backend/Cargo.toml`, `backend/tauri.conf.json`, `CHANGELOG.md`, and `README.md` (plus any other workspace manifests with the app version). Skip any of these files that does not exist, and do not add a version field to a manifest that has none.
4. **Regenerate Lockfiles:** Run `pnpm install` and `cargo check --manifest-path backend/Cargo.toml` (never manually edit `pnpm-lock.yaml` or `backend/Cargo.lock`).
5. **Lint Markdown:** Run `pnpm run lint:md` once after updating `CHANGELOG.md` and `README.md` and resolve any formatting errors. Skip this step if the sub-project has no `lint:md` script.
6. **Summary:** Do **not** commit or push tags automatically. Output a brief list of modified files and remind the user to run `/commit`, `/merge`, then `/tag` when ready to release.
