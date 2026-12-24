# Sidecar Scripts

This directory contains scripts for fetching and verifying the external binary dependencies (FFmpeg, FFprobe, and MKVToolNix) needed by this project.

## Updating Sidecars

The sidecar binaries are fetched from GitHub Releases. If you release new versions of these binaries or change the release URL in `download-sidecars.mjs`, you **must** update the SHA-256 hashes to maintain production security.

1. Generate new hashes for all binaries (you can use `generate-hashes.mjs` if available).
2. Open `download-sidecars.mjs`.
3. Update `REPO_URL` if you created a new release tag, and record the new sources in `docs/sidecar-sources.md`.
4. Replace the old hashes in the `sidecars` map with the newly generated ones.
5. For Linux and macOS, also update the `mkvmerge-libs-*.tar.gz` archive hashes. The app bundles them (Linux: `resources`, macOS: `Contents/MacOS/libs`) and CI checks that mkvmerge runs with them.

## Running the Download Script

```bash
node scripts/download-sidecars.mjs          # only this device's OS and CPU
node scripts/download-sidecars.mjs --all    # every platform (releases, cross-packaging)
```

Every entry in the `sidecars` map must have a pinned SHA-256 hash. A missing hash is an error, not a skipped check.
