# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.13.2] - 2027-01-02

### Changed

- The About page shows the FFmpeg and FFprobe versions sooner: both are read at the same time, cached between launches, and shown in a short form with the full text in a tooltip.

## [1.13.1] - 2027-01-01

### Fixed

- The window no longer flashes white at startup in the Dark theme.
- The window closes at once; the cleanup finishes after it is hidden.
- The window no longer shows before the saved theme is applied, so there is no dark flash or dark title bar in the Light theme when Windows is in dark mode.
- Themes switch without the page fading behind the title bar.

## [1.13.0] - 2027-01-01

### Added

- The window now remembers its size, position and maximized state between sessions.

### Changed

- The header, the Settings page title and the About dialog label now say "MKV Subtitle Extractor Converter".
- The count pills in the folder queue open a tooltip that stays open while the pointer is on it, lists the files of the selected source with their sizes, and can be scrolled.
- The count pill follows the selected source at all times. Counts left by the previous run no longer override it once the run has finished.
- Log messages are written with text labels such as [SUCCESS], [WARNING], [ERROR], [SKIPPED], [INFO], [DELETED] and [STOPPED] instead of emoji. The log view still shows an icon in place of each label, and saved and copied logs keep the labels.

## [1.12.0] - 2026-12-29

### Added

- **Loose SRT conversion**: `.srt` files that sit next to your videos can now be converted to `.ass` with the same style as embedded tracks. A new **Conversion** panel offers three modes: Embedded (the previous behaviour, still the default), Loose and Both. Cards show live MKV and SRT counts for the queued folders.
- **Existing-file policy**: choose what happens when the `.ass` already exists: Skip (default), Overwrite (also re-processes MKVs that were converted before) or Keep both (numbered name).
- **Optional source deletion**: a loose `.srt` can be deleted after a verified conversion. It is permanent, so the Start button and the panel warn about it. The source is kept when the encoding had to be guessed, any cue could not be converted, the file had no cues, the output already existed, or the run was cancelled.
- **Encoding handling**: subtitles are now read as UTF-8 (with or without BOM) or UTF-16, falling back to Windows-1252. This also applies to embedded tracks.
- **Layout**: a two column workspace from 800 px and three columns from 1400 px, with sticky Start/Stop, "Already exists" and per-source metrics, and FFmpeg/FFprobe version chips on the log.
- **ADR 0011** documents the design.

### Changed

- **App icon**: new icon (an open box with a play mark and subtitle lines rising out) for the app, installer, window and favicon, also shown in the header and About dialog. The 16 to 32 px sizes use a simplified, bolder drawing. The unused `icons/tray` images were removed.
- **SvelteKit 3**: upgraded `@sveltejs/kit` to 3.7 and `@sveltejs/adapter-static` to 4. `svelte.config.js` moved into the `sveltekit()` options in `vite.config.ts`, `$lib` imports became `#lib` subpath imports, and `tsconfig.json` extends `$app/tsconfig`. The temporary `cookie` override was removed because SvelteKit 3 uses cookie 2. This clears the SvelteKit advisories reported by the dependency audit.
- **Safer writes**: subtitles are written to a hidden `.processing_tmp` folder and renamed into place, so a crash or cancel never leaves a half-written `.ass`. Empty temporary folders are removed after every run.
- **Cue text safety**: valid ASS override blocks such as `{\an8}` are kept, stray `{` and `}` are escaped, HTML entities are decoded, `<br>` becomes a line break, a lone `<` is kept as text, and zero-width and control characters are removed. This applies to embedded tracks too.
- **Run summary**: `process_mkv_directory` now returns a typed summary (`RunSummary`) with per-source counts.
- **Log heading**: the log heading, FFmpeg/FFprobe chips and Save/Copy buttons now wrap cleanly instead of being clipped when the log column is narrow.
- **Window close**: closing the window during a run waits briefly for workers to stop, then removes the unfinished temporary files (finished subtitles are kept).

- **Sidecars**: FFmpeg and FFprobe are now version 9.1, downloaded from the shared `mkv-filter-metadata-sidecars-2026-12` release with pinned SHA-256 hashes.
- **Lint**: the Rust lint (`cargo clippy -D warnings`) passes again; `abort_mkv_directory_processing` now returns `Result<(), AppError>` and two test-only warnings were cleaned up.
- **Licensing**: the bundled FFmpeg and FFprobe builds are GPL on every platform (Windows, Linux and macOS). The About modal and README now say so.
- **Platforms**: Intel macOS (`x86_64-apple-darwin`) is no longer supported; macOS builds target Apple Silicon only.

### Security

- **Release gate**: the release workflow now waits for a passing CI run on the tagged commit before building. Tag a commit that touched this app (the version bump does).
- **Sidecar hashes**: CI re-checks the SHA-256 of FFmpeg and FFprobe even when they come from the cache, and `cargo-audit` is pinned to a version.
- **Dependencies**: `chrono` (unmaintained) was replaced by `jiff`; log and report timestamps keep the same format. The remaining three unmaintained crates (`zbus_names`, `zvariant`, `zvariant_derive`) come from Linux-only plugin dependencies and are recorded in `backend/.cargo/audit.toml` with a review date.
- **Fewer permissions**: removed the unused `shell:allow-execute` (any arguments), `shell:default` and `opener:allow-open-path` permissions from the window capability, and the unused `open_folder`, `show_item_in_folder` and `log_message` commands. FFmpeg and FFprobe still run from the backend as before.

### Fixed

- **Stop no longer reports false failures**: stopping a run while FFprobe or FFmpeg was working on a file could log "FFprobe failed" or "Extraction failed" for a healthy file. The stop is now recognised first.
- **Stricter security policy**: inline styles are no longer allowed by the content security policy (static styles moved into classes), and the opener permission is limited to opening web links. Saving the log is limited to `.log` files.
- **Stop during probing**: Stop now also ends an FFprobe that is still reading a file, and a timed-out or stopped FFmpeg extraction removes its temporary file.
- **Dropped files**: dropping something that is not a folder shows a message instead of queuing it and failing the whole run later.
- **Open Settings shortcut**: the shortcut listed in Settings (Ctrl+, by default) now opens the Settings page from any page.
- **Shortcut conflicts**: Settings now compares a new shortcut with all saved ones, so binding a key that another action uses is refused.
- **Large-batch warning**: the warning toast is removed when the run ends instead of staying on screen and piling up.
- **Stop shortcut**: the Stop key (Esc by default) now asks for confirmation. The Stop button still stops at once.
- **History and deleted subtitles**: an MKV in the processing history is now skipped only while at least one of its `.ass` files still exists, so deleting the outputs and running again converts the file again.
- **Damaged history database**: a history database that cannot be opened is now set aside as `history.db.damaged-<time>` and replaced with a new one, and the app shows a message at start-up (the old event was sent before the page could receive it). Clear History now reports an error when the history is unavailable instead of silently doing nothing.
- **Stopping keeps finished files**: stopping a run or closing the window during one no longer deletes the `.ass` files it already finished, in Loose mode as well as Embedded mode (the Stop prompt already said so). Only the unfinished temporary files are removed.
- **Cmd key on macOS**: shortcuts can now use the Meta (Cmd) key, the Settings capture field records it, and on macOS Cmd also triggers the default Ctrl shortcuts. Not tested on a Mac.
- **Large display scaling**: the header buttons now wrap below the title instead of running off the right edge at 200% zoom.
- **Dialog names**: the confirmation dialog now has an accessible name and description for screen readers.
- **Event listeners**: listeners that finish registering after the window or page has closed are removed immediately instead of staying active.
- **Stuck tools**: FFprobe is stopped after 60 seconds and an FFmpeg extraction after 30 minutes, and a cancel now stops FFmpeg even when it prints nothing.
- **Leftover temporary files**: a run now removes `.part` and `_extracted.srt` files that an earlier killed run left in `.processing_tmp`.
- **Queue entries**: a file path in the queue is rejected with a clear message instead of being treated as a folder.
- **Shortcuts behind dialogs**: Ctrl+Enter and the other shortcuts no longer work while a confirmation or About dialog is open (F1 still closes About).
- **Cancelled runs**: a cancelled run no longer shows the green "Done" message.
- **Queue counts**: the MKV and SRT counts in the queue refresh after a run finishes.
- **Large batch message**: the warning now says "files" instead of "MKV files", since SRT files are counted too.
- **Cancel keeps your reports**: cancelling a run no longer deletes `converted_files.json` and `failed_files.json` from an earlier run. Reports are now written only when a run finishes.
- **Broken MKV files are reported**: a corrupt, empty or non-MKV file that FFprobe cannot read is now listed as failed with the FFprobe message, instead of being counted as "No tracks".
- **Retry after a partial failure**: a file with a failed subtitle track is no longer recorded in the history, so the next run tries it again.
- **Safer `.srt` deletion**: "Delete the .srt after a verified conversion" is now off by default and only shown for Loose and Both modes. A source is also kept when any formatting could not be carried over (for example `<font>` colours, positioning data, a literal `\N`) or when the file is read-only. Existing saved choices are not changed.
- **Large batches**: the log no longer slows the window to a crawl on runs with over a thousand files. Log lines are now applied in batches of 100 ms, and rows keep a stable key so only new lines are drawn once the 2000 line cap is reached.
- **Damaged settings**: values in `config.json` are now checked when the app starts. An invalid value (for example a mistyped existing-file policy) falls back to its default instead of opening a 500 error page. If an error page does appear, it now offers Reload and Reset settings.
- **Path safety**: the language tag of an embedded subtitle track is now reduced to letters, digits and `-` (at most 12 characters, otherwise `und`) before it becomes part of the output file name. A crafted MKV could previously write the `.ass` file outside the queued folder.
- **Folder progress**: each file is now counted once per folder, even when an MKV has several subtitle tracks or was skipped. Files that were skipped, had no tracks or failed probing previously never advanced the folder counter.
- **Folder file counts**: the folder badge read the wrong field names from the backend, so the pre-run file count never appeared. It now shows MKV and SRT counts and refreshes when "Include subfolders" changes.
- **History database recovery**: only a file that SQLite reports as not a database or as corrupt is set aside. Other open errors (locked file, I/O error) no longer rename a healthy history.
- **Saving the log**: a name typed in the save dialog without the `.log` extension gets it added instead of being refused.

## [1.11.0] - 2026-08-09

### Added

- **IPC Type Generation**: Added `specta` + `specta-zod` pipeline (`backend/src/bin/export_zod.rs`) to auto-generate Zod schemas from Rust structs, ensuring strict runtime type-safety across the Tauri IPC boundary.
- **CI Sync Verification**: Added `Verify IPC Types are in Sync` step to the GitHub Actions CI pipeline to enforce that `frontend/src/lib/types/ipc.ts` is always regenerated and committed alongside any backend model changes.
- **Dependency Audit CI Gate**: Added a `Dependency Audit` step (`pnpm run audit` + `cargo audit`) to the CI pipeline to block merges containing known vulnerabilities.

### Changed

- **Frontend Test Coverage**: Expanded unit test suites to cover `ReportModal.svelte`, `ConfirmationModal.svelte`, `AboutModal.svelte`, and `+page.svelte`. Achieved >90% statement, line, and function coverage. Branch coverage threshold set to 70% to accommodate Svelte 5 Rune compilation artifacts.
- **Dead Code Analysis**: Integrated `knip` for frontend dead-code detection and `cargo clippy -D dead_code` for the Rust backend, both gated in the CI `Lint & Check` job.
- **TypeScript Strict Typing**: Replaced all `any` type usages in test files with strongly-typed `Channel<IpcPayloadData>` from `@tauri-apps/api/core`, eliminating `eslint-disable` suppressions.
- **Markdown Linting**: Introduced `.markdownlint.json` project-wide config (disabling `MD013`, `MD024`, `MD033`, `MD041`) and added `pnpm run lint:md` / `lint:md:fix` scripts.

### Fixed

- **Security**: Resolved frontend dependency vulnerabilities via `pnpm update -r` and forced `markdownlint-cli` upgrade. Resolved Rust `quick-xml` transitive vulnerability via `cargo update`.
- **IPC Payload Typing**: Corrected `fileProcessed` payload shape in test mocks to include the required `fileCompleted` field, matching the Rust-generated Zod schema exactly.

## [1.10.0] - 2026-07-14

### Added

- **Release Pipeline**: Implemented an automated GitHub Actions Release Pipeline to automatically compile and distribute cross-platform system installers (`.msi`, `.dmg`, `.AppImage`, etc.) via GitHub Releases.

## [1.9.3] - 2026-06-27

### Changed

- **CI/CD Pipeline**: Refactored GitHub Actions workflows to run multiple test targets (Windows, macOS, Linux) in parallel, removed redundant double-execution of the test suite on Ubuntu runners to significantly decrease pipeline duration, and renamed the Ubuntu job to "Test Coverage" for semantic clarity.
- **Environment Automation**: Added a reusable Composite Action (`.github/actions/mkv-subtitle-converter-setup`) to centralize Node, pnpm, and Rust environment setups.
- **Test Coverage**: Updated `package.json` test scripts to integrate frontend coverage collection alongside backend coverage using `cargo llvm-cov`.
- **Documentation**: Updated repository guides (`scaffolding.md`, `architecture.md`) to correctly reflect the direct `frontend`/`backend` directory structure.

## [1.9.2] - 2026-06-27

### Changed

- **Documentation**: Split the monolithic README.md into modular, domain-specific markdown files across `docs/`, `frontend/`, and `backend/` directories.

## [1.9.1] - 2026-06-27

### Changed

- **Documentation**: Synchronized all AI-assisted markdown files (`START_HERE.md`, `plan.md`, `SKILL.md`, `AGENTS.md`) and verified `KNOWLEDGE_GRAPH.md`.
- **Architecture Decision Record**: Authored ADR `0004-cancellation-state-management.md` formalizing the use of `tokio_util::sync::CancellationToken` for abort commands to delegate physical state cleanup to the main processing loop.
- **Agent Rules**: Updated the `.agents/AGENTS.md` guidelines to instruct future AI agents on the new backend cancellation constraints.

### Fixed

- **Testing**: Improved history command test completeness by asserting database records are cleared properly (1 -> 0).
- **Backend Refactoring**: Removed duplicate cleanup code (`active_paths.clear()`) in `process_mkv_directory`. Cleaned up confusing dummy data injection in `test_abort_mkv_directory_processing`. Corrected contradictory comments above Tauri builder mock tests.

## [1.8.3] - 2026-06-26

### Fixed

- **Dependencies**: Resolved vulnerabilities by updating the pnpm devEngines requirement.
- **CI Pipeline**: Separated test execution in `mkv-subtitle-converter-ci.yml` on macOS to fix `--nocapture` routing issue.
- **Backend Refactoring & Tests**: Extracted pure logic (like JSON and version string parsing) into testable functions (`parse_ffprobe_output` and `parse_sidecar_version`), decoupled from Tauri commands. Implemented state and integration tests using mocked Tauri setup to improve test coverage to ~21%. Fixed a macOS CI compilation error by updating `tauri::test::mock_context()` to conform to the new Tauri v2 API signature (passing `tauri::test::noop_assets()` instead of four arguments). Resolved CI integration test panics by replacing `blocking_lock()` on Tokio Mutexes with `.lock().await` inside async test runtimes, and omitting lifecycle `setup()` database initialisation checks since Tauri mock builders do not run setup hooks. Resolved `cargo fmt` formatting violations that were blocking the CI pipeline.

## [1.8.2] - 2026-06-25

### Fixed

- **CI Pipeline**: Added runner architecture to cache keys for macOS sidecars to prevent cache conflicts between Intel and ARM runners. Added a 20-minute timeout for macOS test runners. Removed `macos-13` (Intel) runner from the matrix due to excessive queue times on GitHub's free tier, relying on Apple Silicon (`macos-latest`) for macOS validations.
- **Testing**: Wrapped Rust integration tests with `tokio::time::timeout` and `tokio::task::spawn_blocking` to prevent test deadlocks and hanging.

## [1.8.1] - 2026-06-24

### Fixed

- **Testing**: Reverted Tauri `mock_builder` application instantiation in integration tests to prevent `WebView2Loader.dll` entrypoint load failures (`STATUS_ENTRYPOINT_NOT_FOUND`) on local Windows test runners.

## [1.8.0] - 2026-06-24

### Changed

- **Continuous Integration**: Added Windows and macOS testing jobs to the GitHub Actions CI pipeline.
- **Automated Testing**: Integrated `proptest` for property-based testing and added Tauri command integration tests.
- **Frontend Refinements**: Refactored component state reactivity and test assertions for improved stability.

## [1.7.1] - 2026-06-23

### Fixed

- **Performance**: Optimized the frontend app theme initialization which fixes the brief white flash that occurs on startup for OS users utilizing a light theme.
- **State Hygiene**: Added state guard against stale file sizes when the parent queue component rapidly unmounts or deletes queue items.
- **Accessibility**: Replaced deprecated `autofocus` attribute within modals and added semantic `aria-labelledby` attributes to report dialogs to ensure accurate context for screen readers. Restored focus properly on close to prevent users from losing their place in the queue list.
- **Test Coverage**: Added test coverage assertions for the "No Tracks" breakdown box within the metrics panel suite.

## [1.7.0] - 2026-06-22

### Added

- **Configurable Keyboard Shortcuts**: The keyboard shortcuts for moving folders up and down the queue (`Alt+ArrowUp` / `Alt+ArrowDown`) are now fully configurable via the Settings page.

### Changed

- **Smart Idempotent Retries**: Removed the "Retry Failed" button. Instead, clicking the main "Start Conversion" button now intelligently references the internal processing cache. It will automatically skip any files that were already successfully processed in the past, and seamlessly retry any new or previously failed files without manual selection.

## [1.6.0] - 2026-06-22

### Added

- **In-App Report Previews**: The successful file reports now list embedded metadata alongside filenames (Subtitle Language, Codec, and Track Name).
- **Per-Folder Progress Tracking**: A live `[ M / N files ]` badge now updates dynamically on folders as they process.
- **Retry Failed Files**: Added a "Retry Failed" button to queue items that failed, which seamlessly extracts the failed files and pushes them back into the active queue for a quick retry.

### Fixed

- **Paginated Log Export**: Fixed log exporting to properly capture and concatenate full session history (`session.2.log`, `session.1.log`, `session.log`).
- **SRT Parser Integrity**: Fixed an edge case where standalone numbers in subtitles were incorrectly parsed as timestamps, silently dropping dialogue lines.
- **Memory Accumulation**: Fixed an unbounded memory leak by ensuring `CommandChild` subprocess entries are actively removed from the tracker once they complete.

## [1.5.1] - 2026-06-21

### Fixed

- **Performance**: Optimized the frontend's logging system, which drastically reduced the memory overhead and CPU usage that previously caused the UI testing suite to timeout during operations that emit high volume logs.

## [1.5.0] - 2026-06-20

### Added

- **Taskbar Progress Indicator**: The application now seamlessly mirrors the overall conversion progress directly to your OS taskbar/dock icon across Windows, macOS, and supported Linux environments.

### Fixed

- **Timer Migration**: Moved the execution timer logic from local component state to the global pipeline store. The "Total Conversion Time" and "ETA" now properly persist in the background when navigating away from the queue page while a job is running.

## [1.3.0] - 2026-06-19

### Changed

- **Monorepo Synchronization**: Standardized configurations (SvelteKit, Vite, Prettier, ESLint, TSConfig) with the sibling `mkv-filter-metadata` project.
- **CI Pipeline**: Added `.github/workflows/mkv-subtitle-converter-ci.yml` for automated testing and linting across the monorepo.
- **Sidecar Scripts**: Aligned `download-sidecars.mjs` and `generate-hashes.mjs` with the metadata project, strictly isolating ffmpeg and ffprobe.
- **UI Architecture & Theming**: Pinned headers in the Dashboard, Settings, and Guide pages for independent content scrolling. Swapped tooltip colors to match the active UI theme and added dynamic text confirmations ("Copied!", "Saved!") to terminal actions with bounded edge alignments.
- **Metrics Accuracy**: The Elapsed Time display now formally tracks and renders precise processing milliseconds instead of fuzzy rounding, utilizing a reactive font scaler to ensure long time sequences gracefully fit on a single line.

## [1.1.0] - 2026-06-19

### Added

- **Multi-folder Processing Queue**: Drag and drop or browse to add multiple folders for sequential batch processing.
- **Concurrent Processing System**: Extractor now processes up to 3 MKV files in parallel using Tokio's `JoinSet` and `Semaphore` for a massive performance boost.
- **Structured SQLite History**: Added `rusqlite` processing history to persist state across sessions and safely skip already converted files.
- **Detailed JSON Reports**: Generates per-folder `converted_files.json` and `failed_files.json` reports locally on completion for easy auditing.
- **Disk Logging**: Added `tracing` subscriber to persist a running `session.log` up to 10MB across restarts.
- **Recursive Scanning Option**: Users can optionally toggle scanning within all sub-directories.
- **Keyboard Shortcuts Registry**: Full keyboard navigation support (Ctrl+O, Ctrl+Enter, Esc, F1).
- **Zod IPC Payload Validation**: Added strong runtime validation to all Rust-to-Frontend events.
- **About Modal Enhancements**: Expanded modal to include app details, versioning, GitHub/Changelog/License links, and sidecar FFmpeg versions.
- **How To Use Guide**: Added a dedicated in-app guide page to walk users through directory management, queue persistence, and the SRT extraction process.

### Changed

- **Tauri Architecture Update**: Fully migrated backend commands and app setup to follow Tauri 2.x best practices with strict module separation (`commands.rs`, `process.rs`, `models.rs`, `history.rs`).
- **UI Rewrite**: Completely rewrote SvelteKit frontend using Svelte 5 Runes for highly responsive UI state management.
- **Terminal Log Interface**: Improved the terminal logs to feature a pinned header layout with quick-access export and copy log functions.
- **Keyboard Shortcuts Interface**: Updated the layout to use list-based rows with bottom borders and descriptions to match the main settings.
- **Window Management**: Implemented `visible: false` on startup and immediate `win.show()` to eliminate white-screen flashing.

### Fixed

- **Critical Resource Leak**: Sidecar processes are now explicitly tracked in memory and forcefully killed via `kill()` upon cancellation, preventing orphaned FFmpeg processes.
- **Event Loop Blocking**: Rewrote the window close handler to run asynchronously, fixing the issue where closing the application would freeze the OS native title bar.
- **Overly Aggressive File Cleanup**: Changed the wildcard `.ass` deletion on cancellation to specifically track and remove only the output files created during the _current active session_.
- **Regex Panic Bug**: Extracted heavily used Regex compilation to a `std::sync::LazyLock` to avoid recompiling it hundreds of times per second and panicking.
- **Time String Parsing**: Fixed byte-index panics when parsing non-standard SRT timestamps by switching to semantic string splitting.
- **HTML Tag Leaking**: Automatically strips unsupported SRT HTML formatting tags (e.g. `<font>`) to prevent ASS rendering issues.
