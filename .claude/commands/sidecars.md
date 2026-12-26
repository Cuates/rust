# Sidecar Binary Update

Update the FFmpeg / FFprobe or MKVToolNix sidecars used by `mkv-filter-metadata` and `mkv-subtitle-converter`.

## Arguments
$ARGUMENTS

## Execution
1. **Validate Input:** Expect `<ffmpeg|mkvtoolnix> <version>`. If either is missing, pause and ask.
2. **Start a Branch:** Run `git status --porcelain` and halt if there are uncommitted changes. Create `chore/repo-<tool>-<version>` from the latest `origin/main`.
3. **Read Current State:** Read both `scripts/download-sidecars.mjs` files and `mkv-filter-metadata/docs/sidecar-sources.md` for the current release tag, asset names, upstream sources and approved exceptions.
4. **Download Upstream Builds:** Work in a new temporary folder outside the repository. Get Windows x64, Linux x64 and macOS arm64 builds from the same publishers as before, and verify each published checksum. Report any download that has none. FFmpeg builds must be GPL without `--enable-nonfree`. Pause before changing publisher.
5. **Assemble the Release Set:** Start from every asset of the current release, then replace only the updated tool. For MKVToolNix, rebuild the `mkvmerge-libs-*.tar.gz` archives too.
6. **Hash:** Compute SHA-256 for every asset and write `SHA256SUMS.txt` and `SOURCES.md`. `generate-hashes.mjs` does not cover the `mkvmerge-libs-*` archives, so hash those separately.
7. **Pause:** Show the asset list, versions, sources and hashes. Wait for explicit approval before publishing.
8. **Publish:** Create a new `mkv-filter-metadata-sidecars-YYYY-MM` release with `gh release create`, adding a suffix if that tag exists. Never overwrite or delete an existing release or asset, because shipped versions download from it.
9. **Update the Repository:**
   - `REPO_URL` and the hashes in both `download-sidecars.mjs` files
   - `mkv-filter-metadata/docs/sidecar-sources.md` and the sidecar ADR in `mkv-filter-metadata/docs/adr/`
   - Each app's `CHANGELOG.md`, and any other file that names the old version or tag
10. **Verify:** In each app, run `node scripts/download-sidecars.mjs`, run each downloaded binary with its version flag, then run `pnpm run test`. Say that the other platforms are unverified until CI passes.
11. **Clean Up:** Delete the temporary folder. Remind the user to run `/commit`, then `/merge`.
