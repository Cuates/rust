# Task: Loose SRT conversion and UI modernization

Status legend: `- [ ]` Pending, `- [>]` In Progress, `- [x]` Completed.

## Decisions folded in

- Q1: Reuse the hard-coded `convert_srt_to_ass` style. No style editor now. One shared engine.
- Q2: BOM / non-UTF-8 handling goes into the shared engine (embedded benefits too).
- Q3: Collision policy (default Skip) applies to both embedded and loose output.
- Q4: Embedded path migrates to `.processing_tmp` + rename now, sharing `write_ass_atomic`.
- Q5: Each app keeps its own accent colour (indigo here). Layout, cards, spacing are shared.
- Q6: No wildcard sweep. Cleanup relies on tracked `session_output_files` plus a bounded wait on window close.
- Q7: No command palette this pass.
- Q8: Delete the source `.srt` after a successful conversion, only once the `.ass` is written and renamed. Never on skip, zero cues, failure or cancel, or when the encoding was guessed or any cue was dropped. Deletion is permanent (`fs::remove_file`), confirmed. Config flag `delete_source_srt`, default on, visible toggle on the Conversion card, tooltip on the Start button, disabled or hidden in Embedded mode. A delete failure is logged as a warning and does not fail the conversion. No recycle bin.

## Audit and shared-repo decisions

- Repository: `mkv-subtitle-converter` is one project inside the shared `rust` monorepo. MKV Filter Metadata publishes one shared release with all binaries; each app downloads only the files it needs. Workflows and root config may also be shared.
- FFmpeg version: 9.1 on every supported platform. Linux uses the BtbN build (9.1 plus later fixes from the same branch).
- FFmpeg licence: **GPL on every platform** (decided 2026-12-24: the shared release ships GPL builds; no LGPL builds will be published).
- Intel Mac: dropped (no Intel sidecars, no Intel builds). Code signing: out of scope.
- Dependencies: security fixes, compatible updates and major upgrades are all in scope, including `rusqlite`.
- GitHub Actions: update, pin to commit SHAs, and use Dependabot for later updates.
- Order: Phase A (A1 to A5) is a separate change set, finished before the subtitle work in Domains 1 to 12.
- Commits: local branches in the `rust` repository; the owner pushes. No co-author lines, tool attribution or contributor credit anywhere.

---

# Phase A: Toolchain, dependencies and sidecars

## Domain A1: Shared-repo safeguards

- [x] Confirm the working copy is clean and level with `origin/main`, then create a local branch for Phase A.
- [x] List every project, script and workflow in the monorepo that uses the `v2.0.0-binaries` release, and which files each one downloads.
- [x] List which workflows, lockfiles and root config files are shared. Limit edits to this project unless a shared file has to change, and name the affected siblings when it does.
- [x] Record a baseline before any upgrade: `cargo test`, `cargo clippy`, `pnpm lint`, `pnpm check` and `pnpm test:unit`.
- [ ] NEW (needs approval): baseline `cargo clippy -- -D warnings` already fails on `main` with rustc 1.99.1 (`clippy::result_unit_err` at `backend/src/commands.rs:475`, `abort_mkv_directory_processing` returns `Result<(), ()>`). CI runs this check, so it must be fixed or allowed before CI can pass. Not touched yet.

A1 findings: `v2.0.0-binaries` is used only by `mkv-subtitle-converter/scripts/download-sidecars.mjs` and `mkv-filter-metadata/scripts/download-sidecars.mjs` (no workflow references it). Each project has its own workflows, setup action and lockfiles. The only shared file is `.github/dependabot.yml`, which does not exist on `main`; the unmerged branch `mkv-filter-metadata/sidecar-and-security-updates` already adds it. Baseline: `cargo test` 19 passed; `cargo fmt --check` clean; `pnpm lint` clean; `pnpm check` 0 errors; vitest 109 passed; clippy 1 pre-existing error.

## Domain A2: Sidecar binaries

- [x] Wait for the MKV Filter Metadata project to publish the shared release. This project does not collect, upload or change release assets.
- [x] Confirm the release has the FFmpeg and FFprobe 9.1 files this app needs: Windows x64 (LGPL), Linux x64 (LGPL, BtbN) and Apple Silicon (GPL). Report anything missing before changing the scripts. **Mismatch:** all three FFmpeg builds are GPL (`--enable-gpl`), not LGPL; Windows is gyan.dev essentials, Linux is BtbN GPL, macOS is Martin Riedl GPL. Reported.
- [x] Record the release tag, exact file names, build versions, licences and SHA-256 hashes, and check the hashes against the downloaded files. Tag `mkv-filter-metadata-sidecars-2026-12`; hashes in `scripts/download-sidecars.mjs`; all six ffmpeg/ffprobe files match `SHA256SUMS.txt`.
- [x] Confirm each build has the Matroska demuxer and the SubRip decoder, encoder and muxer. Extract a real SubRip track with every build that can be run; report any platform that could not be tested. Windows and Linux (via WSL) verified and a real SubRip track extracted; macOS Apple Silicon could not be run here.
- [x] Update `scripts/download-sidecars.mjs` (URL, file list and hashes) and `scripts/generate-hashes.mjs` to fetch only the FFmpeg and FFprobe files this app uses, not mkvmerge.
- [x] Remove the Intel Mac target from this app's sidecar scripts, build workflow, configuration and docs.
- [>] Update the About modal, README, CHANGELOG and licence notices to say GPL for FFmpeg on every platform. CHANGELOG and README done for the Intel removal; GPL wording is now decided and tracked in Domain 11 ("GPL licence wording").
- [>] Replace the unreadable local `ffmpeg-aarch64-apple-darwin` file on CUATESWC and verify its hash. Not touched: that file lives in the main checkout, outside this worktree. `node scripts/download-sidecars.mjs` replaces it after the old hash fails.

## Domain A3: Dependencies

Target versions come from the 24 December 2026 audit and are rechecked at execution. Each group is upgraded, tested and committed separately.

- [x] Security fixes: `pnpm` 11.11.0 or later, `serde_json` 1.0.157, `tokio` 1.55, `url` 2.5.9, `cookie` 0.18.3, `rustix` 1.1.6, and `chrono` to its latest release.
- [x] `rusqlite` 0.31 to 0.44, which brings in a fixed `libsqlite3-sys`. Test that an existing history database still opens and keeps its records.
- [x] Tauri 2.13.1, `tauri-build` 2.8.1, the Tauri plugins and the matching JavaScript packages, moved together.
- [x] Type generation set, moved together: `specta` rc.29, `specta-zod` 0.0.7, `specta-serde` 0.0.16. Keep exact pins and review the diff in the generated types.
- [x] `walkdir` 2.5 to 3.1.1. Recheck recursion and symlink behaviour.
- [x] `zod` 3 to 4.6.7, including the generated IPC schemas and `export_zod.rs`.
- [>] Frontend build set, moved together: `vite` 8, `@sveltejs/kit` 3, `vite-plugin-svelte` 7, `adapter-static` 4, `svelte` 5.63.0, `vitest` 5. **CIRCUIT BREAKER TRIGGERED** on SvelteKit 3: Vite 8 and vite-plugin-svelte 7 are in. SvelteKit stays on 2.70.4 (adapter-static 3.0.11) and vitest on 4.x (jest-dom 8 types fail with vitest 5).
- [>] `typescript` 7.1.2, `jsdom` 31, `sass-embedded` 2, `@types/node`, `eslint`, `prettier` and `knip`. Keep `@types/node` in line with the Node version CI uses. Held at TypeScript 6.0.3 (TS 7 failed under SvelteKit 3 with `$lib` unresolved, same errors on TS 6). jsdom 31, sass-embedded 1.x (Vite 8 peer), `@types/node` 24 done.
- [x] If a major upgrade is blocked by an incompatible package, hold it at the newest compatible, patched version and report the blocker.
- [x] Install `cargo-audit` as a developer tool and rescan both lockfiles. List any advisory left open and why, such as those inherited from Tauri on Linux.

Phase A results: held back SvelteKit 3 (open advisories: 1 high, 1 moderate, 2 low in `@sveltejs/kit`), TypeScript 7 and vitest 5. `cargo audit`: 0 vulnerabilities, 4 unmaintained warnings (chrono, zbus_names, zvariant, zvariant_derive). NEW (needs approval): frontend line coverage fell to 89.93% against a 90% gate (baseline 90.05%), fixed with a TerminalLog scroll-button test (now 90.5%); `pnpm run lint:md` fails on the project's own CLAUDE.md files (7 errors); `svelte-check` reports 13 deprecation warnings under Svelte 5.63; knip flagged `ToastType`, whose `export` was removed.

## Domain A4: GitHub Actions

- [x] Update the outdated actions: `checkout` v7, `upload-artifact` v7 with `download-artifact` v8 (confirm the pair is compatible), `setup-node` v7, `cache` v6, `pnpm/action-setup` v6 and `action-gh-release` v3.
- [x] Pin every action to a full commit SHA, with the version in a comment.
- [x] Add or extend the repository's Dependabot config for GitHub Actions, without changing the settings of sibling projects.

## Domain A5: Phase A verification

- [x] Rerun the A1 baseline checks and compare the results.
- [x] Run a clean sidecar download, build the app and convert a sample MKV. Release build passes; a real MKV was probed and extracted with the new Windows and Linux ffmpeg/ffprobe using the app arguments.
- [x] Confirm sibling projects that use shared files still resolve their assets. Only `.github/dependabot.yml` is shared; sibling branch adds the same file (merge needs a trivial resolution).
- [x] Remove temporary downloads and scratch files, and confirm `git status` shows only intended changes.
- [x] Check that no commit message or file carries co-author or tool attribution, then hand the branch over to be pushed.

---

# Phase B: Loose SRT conversion and UI (separate branch, after Phase A)

## Domain 1: Backend models and IPC types

- [x] Add `ConversionMode { Embedded, Loose, Both }`, `CollisionPolicy { Skip, Overwrite, KeepBoth }`, `SourceKind { Embedded, Loose }` to `backend/src/models.rs` (serde camelCase, `specta::Type`).
- [x] Add `source: SourceKind` to `SubtitleMetadata`.
- [x] Extend `IpcPayloadData::StartedScanned` with `mkv_count` and `srt_count`; update the serialization test.
- [x] Add typed `RunSummary` and `SourceCounts` (replaces the `json!` summary), including `skipped_existing` and `source_deleted` counts.
- [x] Extend `DirectoryStats` with `mkv_count`, `srt_count`.
- [x] Register new types in `backend/src/bin/export_zod.rs` (add `z.lazy` workarounds if needed) and run `pnpm run generate:types`.

## Domain 2: Shared conversion engine

- [x] Make `convert_srt_to_ass` decode input robustly: strip UTF-8 BOM, UTF-16 by BOM, UTF-8 first, `encoding_rs` fallback (Windows-1252); output stays UTF-8. Add `encoding_rs` to `backend/Cargo.toml`.
- [x] Escape `{` and `}` in cue text.
- [x] Add a cancellation check every N cues (returns `io::ErrorKind::Interrupted`).
- [x] Add `write_ass_atomic(input, final_path, tmp_dir, cancel)`: writes `<folder>/.processing_tmp/<stem>.<id>.part`, renames onto the final path, never leaves a final file on failure.
- [x] Return a conversion report from the shared engine: cue count, dropped-cue count, and whether the encoding was guessed (the Windows-1252 fallback). Log a warning for a guessed encoding or dropped cues.
- [x] Unit tests: encodings, BOM, CRLF, escaping, empty and malformed SRT, cancel mid-write, atomicity.

## Domain 3: Discovery and collisions

- [x] In `backend/src/process.rs`, extract `walk_by_extension`; keep `discover_mkv_files`; add `discover_srt_files` and `discover_work(paths, recursive, mode) -> Vec<WorkItem>`.
- [x] Ignore `.processing_tmp` directories and `*_extracted.srt`; match `.srt` case-insensitively; de-duplicate by canonical path.
- [x] Add run-scoped collision resolver (`Mutex<HashSet<PathBuf>>` reservation) implementing Skip, Overwrite, KeepBoth at execution time.
- [x] Add `FileOutcome::ExistingSkipped` and `FileCategory::ExistingSkipped`; update `classify_result` and its tests.
- [x] Make Overwrite bypass the MKV history check in `process_one_mkv_file`, so converted MKVs are processed again. Skip and KeepBoth keep using the history. Add a test for each policy.
- [x] Tests: discovery rules, concurrent KeepBoth never picks the same name, policy matrix.

## Domain 4: Loose SRT processing and source deletion

- [x] Add `process_one_loose_srt(ctx, policy, delete_source)` returning the same tuple as `process_one_mkv_file`.
- [x] Derive output as same-stem `.ass`; parse a trailing 2 to 3 letter language tag, otherwise `und`.
- [x] Track the `.part` path in `session_output_files` before writing and untrack after rename.
- [x] Delete the source `.srt` only after successful rename, a non-zero `.ass`, no cancellation, no guessed encoding and no dropped cues; log a warning on delete failure and keep the result as success.
- [x] Zero cues maps to `NoTracks` (source kept, `.part` removed).
- [x] Tests: success deletes source; skip, empty, failure, cancel, guessed encoding and dropped cues keep it; locked source file; language tag parsing.

## Domain 5: Embedded path migration

- [x] Switch `process_one_mkv_file` to `write_ass_atomic` with the same collision policy (embedded names unchanged).
- [x] Fix the per-folder counter: send `root_directory: None` on per-track `FileProcessed` events and `Some` only on the final per-file event.
- [x] Regression tests: embedded output names unchanged, completed tracks survive an abort, 2-track MKV counts once.

## Domain 6: Command, counters and cancellation

- [x] Update `process_mkv_directory` signature: add `mode`, `collision`, `delete_source_srt`; return `RunSummary`; dispatch on `WorkItem.kind`.
- [x] Update `get_directory_stats(dir_path, recursive, mode)`.
- [x] Maintain counters so found = succeeded + failed + skipped + already-exists + empty (+ not-started on cancel); test the invariant.
- [x] Loose-only runs must not depend on sidecars; sidecar lookup failures never fail the run.
- [x] Cancellation: signal-only abort (ADR 0004) unchanged; remove empty `.processing_tmp` at the end of every run, normal or cancelled, only when empty (never a wildcard sweep).
- [x] `backend/src/lib.rs` `CloseRequested`: bounded wait for in-flight work, then delete tracked files, retry once; no wildcard sweep.
- [x] Test: after a normal run and after a cancelled run, no empty `.processing_tmp` directory is left in any queued folder.

## Domain 7: Frontend state and types

- [x] `frontend/src/lib/types.ts`: add `conversion_mode`, `collision_policy`, `delete_source_srt` to `AppConfig` and `DEFAULT_CONFIG`; replace `FinishedDataSchema` with the generated `RunSummary` schema.
- [x] `frontend/src/lib/stores/config.svelte.ts`: add the three keys to the persisted list in `initConfigWatcher`.
- [x] `frontend/src/lib/stores/pipeline.svelte.ts`: add `mkvFound`, `srtFound`, `filesSkippedExisting`, per-source counts; fix `handleFileProcessed` to count a folder file once; update reset and finish handlers.
- [x] `frontend/src/lib/constants.ts`: add `UI_STRINGS` for mode labels and descriptions.
- [x] Extract `getLogClass` into `frontend/src/lib/utils/logClassifier.ts` with tests.

## Domain 8: Frontend components and layout

- [x] New `ConversionPanel.svelte`: Embedded / Loose / Both selection cards with live counts, shared "Include subfolders" toggle, collision segmented control, delete-source toggle (disabled or hidden when Embedded is selected, since it only applies to loose .srt files), read-only ASS style chip.
- [x] `routes/+page.svelte`: two-column (800px) and three-column (1400px) workspace shell; sticky Start / Stop in the left column; pass the new options to `invoke`; update Start label and success toast.
- [x] `DirectoryQueue.svelte`: key stats cache by folder, recursive flag and mode; show `N MKV · M SRT` badge.
- [x] `MetricsPanel.svelte`: always mounted (idle, active, last run); add "Already exists" and per-source counts; relabel "Subtitles converted".
- [x] `TerminalLog.svelte`: use `logClassifier`; add FFmpeg / FFprobe version chips.
- [x] `routes/settings/+page.svelte`: default mode, default collision policy, delete-source default.
- [x] Start button tooltip: say when source `.srt` files will be permanently deleted. Show it only in Loose or Both mode with the toggle on.
- [x] Accessibility: radiogroup keyboard support, `aria-live` on metrics, reduced-motion guard.

## Domain 9: Styling

- [x] `frontend/src/styles/_variables.scss`: add `--bg-canvas` alias, card radius and shadow, divider, success and warning tokens. Keep indigo `--accent-color`. Map the reference's card colour to `--bg-panel`, not `--bg-surface`.
- [x] `frontend/src/styles/app.scss`: workspace shell classes, breakpoints, themed scrollbars, shared transitions.
- [x] Verify dark and light themes at 800px, 1400px and wider.

## Domain 10: Tests and verification

- [x] Vitest: `ConversionPanel`, pipeline and config stores, `MetricsPanel` states, `logClassifier`, `page.test.ts` wiring.
- [x] Run `cargo test`, `cargo clippy`, `pnpm lint`, `pnpm check`, `pnpm test:unit`, and confirm `generate:types` produces no diff.
- [x] Manual matrix from the plan (10 scenarios), with expected results updated for source deletion and for Overwrite ignoring the history, plus: loose run deletes sources only for successful files; skip, empty and cancelled files keep theirs. **Result:** 10 scenarios run end to end with the real FFmpeg 9.1 and the real command (mock app, throwaway fixtures, since deleted): embedded, loose, both, skip, overwrite (ignores history), keep both, delete on/off, bad encoding and dropped cue keep the source, empty file keeps the source, cancel mid-run, plus a loose-only run with no sidecars present. Layout checked in dark and light at 700, 1000, 1500 and 1900 px using a mocked Tauri bridge. Not run: the packaged Tauri window itself.

## Domain 11: Documentation

- [x] Update `frontend/src/routes/guide/+page.svelte`, `README.md`, `CHANGELOG.md`, `TESTING.md`, `docs/architecture.md`, `docs/KNOWLEDGE_GRAPH.md`.
- [x] Add `docs/adr/0011-loose-srt-conversion.md` covering mode design, collision policy, atomic writes and source deletion.
- [x] GPL licence wording (Phase A follow-up): About modal, README, CHANGELOG and any licence notice say FFmpeg is GPL on Windows, Linux and macOS. Keep this in its own commit so it can move to the Phase A branch.

## Domain 11b: Cue text safety and Phase A copy (approved 2026-12-25)

- [x] Keep valid ASS override blocks such as `{\an8}`, escape only stray braces, decode HTML entities, strip invisible and control characters, test each case, and check a render with the bundled FFmpeg
- [ ] Copy a60965a and bf18848 onto `worktree-phase-a-upgrades`, verify clippy and tests there, and verify this branch still sits on top of it

## Domain 11c: Log heading layout (approved 2026-12-25)

- [x] Fix wrapping and clipping of the log heading, version chips and Save/Copy buttons; check at 800, 1000, 1400, 1500 and 1900 px; capture real-app screenshots

## Domain 13: SvelteKit 3 upgrade (approved 2026-12-25)

- [x] Upgrade `@sveltejs/kit` to 3 and migrate (`$lib` to `#lib`, `svelte.config.js` into the Vite plugin, `$app/env`, tsconfig)
- [ ] Verify tests, coverage, build, audit, check, lint and the real app window
- [ ] Merge and report

## Domain 12: Cleanup (required)

- [x] Delete dummy MKV and SRT fixtures created for manual testing.
- [x] Delete any temporary scripts, piped output logs and scratch files created during the work.
- [x] Confirm no `.processing_tmp` directories or `.part` files remain in any test folder.
- [x] Confirm `git status` shows only intended changes.

## Execution notes

- Order: Phase A (A1 to A5) on its own branch first. Then, on a second branch, Domain 1, 2, 3, 4, 5, 6 (backend), then 7, 8, 9, then 10, 11, 12.
- Each task is announced as `Current Task: ...`, marked `- [>]`, then `- [x]`. New work discovered mid-run is added here and approved before acting. After two failed attempts, stop and report the raw error.
