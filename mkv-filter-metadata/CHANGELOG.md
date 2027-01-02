# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.6.3] - 2027-01-02

### Fixed

- The FFmpeg, FFprobe and MKVMerge versions in the About window now appear right away. Before, they waited for the GPU encoder check at startup, which can take seconds. The encoder check now runs in the background, so GPU encoders show up in the Video Encoder list once it finishes; a saved GPU encoder choice is kept meanwhile.
- The About window shows short version numbers (for example 9.1 and v104.0) so the list no longer wraps and scrolls. Hover a version to see the full text.

## [2.6.2] - 2027-01-01

### Fixed

- The window no longer flashes at startup: it gets the theme background and title bar color before it is shown, and the saved window size and position are still restored. If the page fails to show the window, it appears after 3 seconds anyway.
- Switching themes no longer flickers, because colors no longer fade while the native title bar changes at once.

## [2.6.1] - 2027-01-01

### Fixed

- A queue row now spins only while one of its own files is actually being processed. Before, a file counted as running as soon as it took a worker slot, so a second folder could spin while its files were still waiting. Running files are now tracked by full path, so same-named files in different folders get their own progress bar, count and ring share, and finishing one no longer clears the other. Files skipped as already processed no longer leave a stale entry in the progress list.
- The log line for a file that has taken a worker slot now reads "Preparing file" instead of "Processing file", since the encode may not have started yet.

## [2.6.0] - 2026-12-29

### Changed

- The Windows installer and uninstaller now show the new app icon instead of the generic installer icon.
- New app icon: a track selector with video, audio and subtitle rows, where the kept rows have a solid border and the removed audio row is dotted. It replaces the old icon in the installer, window, taskbar, Dock, favicon and the About window, with sturdier artwork at small sizes. The unused tray icon files were removed; the app has no tray icon.
- A run where some files failed and the rest were skipped no longer says every file failed; the Stop marker in the log is amber instead of the error red; fatal log lines get the error icon; and the chosen theme is remembered so the next launch paints it from the first frame instead of flashing the system theme first.
- Layout: the collapsed re-encode settings no longer leave a blank band in Remux mode, and at widths of 800 px and up the processing log fills the column height instead of leaving it empty.
- Log messages are written with text labels such as [SUCCESS], [WARNING], [ERROR], [SKIPPED], [STOPPED] and [METRICS] instead of emoji. The log view still shows an icon in place of each label, and saved and copied logs keep the labels.
- The queue pill reads "1 file" for a single file, and the queue refreshes its folder figures when a run ends instead of keeping stale sizes.
- Front-end hardening: page listeners are removed even when the page is left while it is still starting, the scanned file total arrives as event data instead of being parsed from log text, a failing session log start shows an error and leaves the processing state, and saved settings are validated one by one (an invalid value falls back to its default instead of breaking the interface).
- Accessibility: keyboard focus is now visible on every control in both themes, queue folders can be reordered with Alt + Up and Alt + Down, the processing log can be focused and scrolled with the keyboard and is announced as a log, and the abort shortcut (Escape by default) asks for confirmation before stopping a run.
- Saving a session log now only accepts a `.log` file, reads the logs before touching the target (a missing log no longer truncates an existing file), and the capability file no longer carries a `scopes` block that Tauri ignored or the unused `opener:allow-open-path` permission.
- Runs no longer wait 1.5 seconds per file. Skipped files are checked immediately, and files that start real work are launched 250 ms apart, so a large queue of small or already processed files finishes in a fraction of the time.
- A file is now skipped as already processed only when it was processed with the same settings (subtitle languages, mode, encoder, preset, CRF and output extension) and its recorded output still exists. Changing the settings or deleting an output makes the file run again. The history database gets one more nullable column (`options_key`), added automatically; older history entries keep their previous behavior until the file is processed again.
- A damaged `history.db` is now kept as `history.db.corrupt` and replaced with a fresh history, and a warning toast explains what happened (before, history silently stopped working). Recursive scans list files by their relative path, so same-named files in different folders are counted and skipped correctly.
- Changing the video encoder now moves the encoder preset to one the new encoder accepts (a blank preset list and a failed run after switching to NVENC are fixed) and limits re-encode concurrency to 2 for CPU encoders.
- Closing the window during a run now waits (up to 10 seconds) for the stopped run to delete its temporary output, so no partial file is left in `.processing_tmp`. Stopping a run no longer leaves an empty `.processing_tmp` folder behind.
- The pipeline now rejects a concurrency outside 1 to 4 (a value of 0 used to hang the run) and an output extension that is not 1 to 8 letters or digits (a value such as `mkv:x` used to be accepted and leave an orphaned file).
- Software re-encodes (libx264 and libx265) no longer pass `-hwaccel` to ffmpeg, which crashed the bundled ffmpeg on machines where automatic hardware decode failed. When ffmpeg or mkvmerge ends unsuccessfully, the log now shows how it ended (exit code or signal) and its last lines of output.
- An unhandled error or promise rejection now shows a single plain-text banner instead of rewriting the page, so the interface stays usable and error text can no longer inject markup. The content security policy also blocks `<base>` rewrites and form submissions.
- A run now reports its real outcome. A file that fails with an error is logged with the cause and listed under Failed Files, the folder shows the warning state, the summary header and end-of-run toast say whether the run succeeded, partly failed or failed, and the Files processed figure counts only successful files. The ffmpeg-to-mkvmerge fallback counter now counts only fallbacks that succeeded, and the duplicated "Output verification failed" prefix is gone.
- Backend errors now show their actual message in toasts and logs instead of `[object Object]`, and a run stopped by the user no longer shows an error toast.
- Output files are now written to a hidden `.processing_tmp` folder beside `processed_files`, verified with `ffprobe` (video stream present, duration within 2 seconds or 1 percent of the source) and then moved into place with an atomic rename. `processed_files` only ever contains complete files.
- Re-processing a source replaces its earlier output only after the new file is verified. A failed or cancelled run keeps the earlier output. Two different sources that map to the same name get `_1`, `_2` suffixes in a stable order.
- The processing history database stores the output path of each processed source (new nullable `output_path` column, added automatically).
- Redesigned the interface: rounded cards, indigo accent, softer inputs and shadows in both Dark and Light themes.
- Replaced the overall progress bar with a circular progress ring (hidden while nothing is running).
- Replaced hand-written inline SVGs and the settings emoji with Lucide icons (`@lucide/svelte`).
- Upgraded to SvelteKit 3, Vite 8, TypeScript 6.0, `sysinfo` 0.40 and `windows` 0.62. Building now needs Rust 1.95 or newer and Node.js 22.17 or newer.
- Log lines now draw coloured Lucide icons in place of emoji markers. Saved and copied logs are plain text: markers are written as labels such as `[SUCCESS]`, `[WARNING]`, `[ERROR]`, `[SKIPPED]`, `[INFO]`, `[STOPPED]` and `[METRICS]`.

### Fixed

- Cancelling a run no longer leaves a half-written file in `processed_files`; leftover temporary files from a crash are swept at the start of the next run.
- Recursive scans no longer pick up files inside `processed_files` and `.processing_tmp` as new inputs.
- The last-run storage delta now shows files that shrank as a negative change (for example `-12.00%`, green) and files that grew as a positive change (red).
- The content security policy no longer allows inline styles and now lists what the window may connect to. About 80 static inline styles on the guide, settings, queue and configuration screens moved into classes, so the screens look the same. Dynamic styles (progress ring size, progress bar, the dragged queue row) still apply through the style API, which the policy allows.
- Stop now also ends a running ffprobe check instead of waiting for it to finish.
- Dropping a file onto the queue no longer adds it as an input folder; the app says that only folders can be added.
- The app no longer holds the permission to reveal files in the file explorer; it only opens web links through the opener plugin (the Open Folder button is unchanged).

## [2.5.0] - 2026-08-02

### Added

- Added `export_zod.rs` leveraging `specta` to automatically generate strict TypeScript definitions from Rust structs, guaranteeing perfectly synchronized IPC payloads.
- Added headless Tauri UI testing in GitHub Actions using `xvfb-action` and `libwebkit2gtk-4.1-dev`.
- Added aggressive backend unit tests across `process.rs`, `commands.rs`, and `history.rs` leveraging `cargo-llvm-cov`.
- Added automated `markdownlint` enforcement across the workspace via `pnpm run lint:md:fix` and a `.markdownlintignore` configuration.

### Changed

- Bumped application version to `2.5.0` across all Tauri, Rust, and SvelteKit configuration files.

## [2.4.0] - 2026-07-14

### Added

- Implemented a fully automated GitHub Actions Release pipeline (`mkv-filter-metadata-release.yml`) that cross-compiles and bundles Tauri native desktop installers (`.AppImage`, `.deb`, `.dmg`, `.msi`, `.exe`) into GitHub Releases when pushing a `mkv-filter-metadata-v*` tag.
- Added ADR 0012 to document the new release pipeline architecture.

### Changed

- Bumped application version to `2.4.0` across all Tauri, Rust, and SvelteKit configuration files to synchronize the stack for release.

## [2.3.0] - 2026-07-07

### Added

- Redesigned Target Processing Queue UI with modern pill-shaped layout and full-path mouse hover tooltips (`mouseenter`/`mouseleave`).
- Added live "total size" metrics directly under the total scanned files in the global metrics panel.
- Added color-coded final storage delta (green for space saved, red for space lost) for instant visual feedback.
- Displayed the total size of processed files directly within the real-time output pipeline log.
- Separated final pipeline summary metrics onto individual lines in the terminal log for better readability.
- Added explicit "Scroll to Top" and "Scroll to Bottom" buttons to easily navigate large terminal histories.

### Changed

- Bumped application version to `2.3.0` across all Tauri and SvelteKit configuration files.
- Refactored frontend to completely eliminate magic strings by migrating all DOM events, Tauri commands, and UI strings into a centralized `constants.ts` file.
- Resolved all remaining strict `any` and `unknown` TypeScript errors across frontend mock payloads.

## [2.2.0] - 2026-07-05

### Added

- Added per-row "Open Output Folder" button to directly open the processed files folder.
- **System Guard:** Implemented a 1.5s grace period in the processing pipeline to prevent false-positive resource congestion toasts at startup.
- **Testing:** Enforced strict 99%+ test coverage thresholds across the SvelteKit frontend, achieving near-perfect branch coverage on `+page.svelte`.

### Changed

- Bumped application version to `2.2.0` across all Tauri and SvelteKit configuration files.
- Refined test suite to aggressively capture and silence intentional error outputs (`stderr`) during Vitest fallback execution paths.

## [2.1.0] - 2026-07-03

### Added

- Completely redesigned Target Processing Queue UI with pill-based rows, file counts, aggregate sizes, and custom tooltips for full directory paths.
- Reached 100% test coverage (Lines/Statements) for the SvelteKit frontend via Vitest and `@testing-library/svelte`.
- Expanded backend Rust test coverage with comprehensive unit tests for configuration mapping, video codec parameters, and string validation routines.
- Implemented robust `v8 ignore` markers to accurately represent branch coverage on hardware-dependent or OS-specific focus states.

### Changed

- Promoted application to minor version 2.1.0.
- Centralized magic strings across the Tauri backend into a shared constants module for safe, typo-resistant IPC command mapping and file path resolution.
- Hardened Rust sidecar architecture with strict error handling and database history isolation.

## [2.0.0] - 2026-07-03

### Added

- Added a global Command Palette (Ctrl+K) for rapid navigation and action execution.
- Added persistent window state memory across sessions, ensuring the application re-opens with the same dimensions, coordinates, and maximized state.
- Implemented a Three-Tier Responsive Grid design that dynamically adapts from a massive three-column power-user view down to a focused single-column view based on window width.
- Introduced a clean, real-time pipeline output log that parses processing data into concise status updates (Success, Warning, Error) instead of raw terminal output.

### Changed

- Promoted application to major version 2.0.0.
- Completely redesigned the frontend user interface and aesthetics for a premium, modern experience.

## [1.4.0] - 2026-07-02

### Added

- Added an "Open Processed Files Folder" button to the Target Processing Queue UI, allowing users to instantly open their newly generated files in their native OS file explorer.

### Changed

- Promoted application to version 1.4.0.
- Updated user documentation to explicitly explain the new post-processing file access workflow.

### Fixed

- Fixed a cross-platform path resolution bug in the Rust backend where opening a processed output folder would fail if the files were generated deeply inside nested subfolders during a recursive directory scan.

## [1.3.1] - 2026-07-02

### Changed

- Promoted application to version 1.3.1.
- Synchronized all workspace markdown documentation and Architecture Decision Records (ADRs) to perfectly reflect the 1.3.1 application state and current git repository tree structure.

### Fixed

- Fixed strict `@typescript-eslint/no-explicit-any` linting errors in frontend test suites by enforcing standard `unknown` casting on Tauri plugin store mocks.
- Restored missing YAML frontmatter across all documentation files for AI agent compatibility.

## [1.3.0] - 2026-07-02

### Added

- Added a segmented Target Drive Type (SSD / NVMe vs HDD) UI control to configure physical storage constraints.
- Added intelligent Encoder-Aware Concurrency limits that automatically clamp software encoders (`libx264`/`libx265`) to a maximum of 2 parallel files to prevent OS CPU starvation, while allowing hardware encoders to scale freely with logical cores.

### Changed

- Promoted application to version 1.3.0.
- Decoupled `reencode_concurrency` from the mechanical HDD drive restriction (which now only clamps `remux_concurrency` to 1).
- Updated "How To Use" Guide documentation to explain the new encoder-aware slider clamping.

### Fixed

- Fixed an unstable Vitest DOM drag-and-drop boundary mock in `DirectoryQueue.test.ts`, restoring frontend branch coverage to 83.5%.
- Fixed a redundant zero-value check in `MetricsPanel.svelte` that was masking full statement coverage.

## [1.2.2] - 2026-07-01

### Added

- Implemented Adaptive System Throttling utilizing the `sysinfo` crate to actively monitor global CPU and RAM usage, automatically pausing pipeline generation when CPU > 90% or RAM < 15% to prevent system lockups.

### Changed

- Promoted application to version 1.2.2.
- Decoupled `reencode_concurrency` from mechanical drive restrictions. GPU-accelerated re-encodes will now run at max concurrency even when targeting an HDD, while purely IO-bound `remux_concurrency` tasks are heavily clamped to 1 to prevent read/write head thrashing.

### Fixed

- Fixed an unstable Vitest DOM drag-and-drop boundary mock in `DirectoryQueue.svelte`, restoring branch coverage back over 80%.

## [1.2.1] - 2026-06-27

### Added

- Overhauled GitHub Actions CI pipeline (`mkv-filter-metadata-ci.yml`) to use a centralized composite setup action.
- Added macOS (Apple Silicon) and Windows test jobs to the CI pipeline to ensure cross-platform compatibility.

### Changed

- Promoted application to version 1.2.1.
- Updated sidecar cache keys in CI to securely isolate OS and Architecture binaries.
- Migrated Rust backend test coverage tool from `cargo-tarpaulin` to `cargo-llvm-cov` for standardized reporting.
- Prefixed `vitest` test commands with `svelte-kit sync` to prevent frontend TypeScript config resolution warnings in isolated CI environments.

## [1.2.0] - 2026-06-27

- Split monolithic README into a decentralized `docs/` structure, alongside `frontend/README.md` and `backend/README.md` for proper AI context ingestion.

### Changed

- Promoted application to version 1.2.0.

## [1.1.12] - 2026-06-26

### Added

- Created comprehensive architecture and planning documentation (`START_HERE.md`, `plan.md`, `docs/KNOWLEDGE_GRAPH.md`).
- Implemented Architecture Decision Records (ADRs) to track historical and future tech stack choices.
- Established AI agent guidelines (`.agents/AGENTS.md`) and basic skill templates.

### Changed

- Promoted application to version 1.1.12.

## [1.1.11] - 2026-06-21

### Added

- Implemented a 3-way System/Light/Dark UI theme configuration option in the Settings page, allowing users to forcefully override the OS default theme.

### Changed

- Promoted application to version 1.1.11.

## [1.1.10] - 2026-06-20

### Added

- Added a taskbar progress indicator to allow users to monitor the overall processing status without needing to maximize the application window.

### Changed

- Promoted application to version 1.1.10.

## [1.1.9] - 2026-06-20

### Fixed

- Fixed an issue where the Total Conversion Time and ETA timers stopped updating when navigating away from the main processing page by lifting timer state into the global pipeline store.

### Changed

- Promoted application to version 1.1.9.

## [1.1.8] - 2026-06-20

### Added

- Added a "System Notifications" toggle in Settings to allow opting out of desktop notifications.
- Added a "Database History" record count badge and enforced a red confirmation modal before clearing the database history in the Settings page.

### Changed

- Promoted application to version 1.1.8.
- Hardened sidecar downloading (`download-sidecars.mjs`) by implementing exact SHA-256 hash calculation and verification before skipping existing files, automatically re-downloading corrupted binaries.
- Transitioned to offline, CSP-compliant, self-hosted web fonts using Svelte bundled `@fontsource-variable` packages instead of relying on `fonts.googleapis.com`.

## [1.1.7] - 2026-06-19

### Changed

- Updated `tauri` to version `2.11.3` and `tauri-build` to version `2.6.3` in the Rust backend.
- Updated `@tauri-apps/api` to `2.11.1` and `@tauri-apps/cli` to `2.11.3`.
- Added pnpm override to force `undici` to `^7.28.0` to resolve multiple high-severity vulnerabilities in development dependencies.

## [1.1.6] - 2026-06-15

### Changed

- Converted `vite.config.js` to TypeScript (`vite.config.ts`) to provide 100% type safety and eliminate `// @ts-nocheck` suppressions.

### Fixed

- Fixed an event bubbling bug where `onkeydown={(e) => e.stopPropagation()}` was incorrectly intercepting keyboard events in the modal card, breaking focus traps and keyboard dismissal.
- Implemented full WAI-ARIA compliance and keyboard accessibility (Tab focus trapping, Escape dismissal) for the Confirmation Modal, matching the About Modal.
- Added comprehensive unit tests for `ConfirmationModal.svelte` covering all keyboard navigation behaviors, restoring branch test coverage.

## [1.1.5] - 2026-06-15

### Changed

- Removed unused ESLint inline suppressions across Svelte components in favor of a single global rule.
- Cleaned up unused TypeScript suppressions (`@ts-expect-error`) in frontend test files.

## [1.1.4] - 2026-06-14

### Changed

- Resolved `clippy::too_many_arguments` warnings in backend `commands.rs` by refactoring function arguments into `ProcessFileContext` and `RetryAssContext` structs.

## [1.1.3] - 2026-06-14

### Added

- Added a production panic hook to the Rust backend that synchronously flushes fatal crash errors to `session.log` before the application aborts.

### Changed

- Disabled Link-Time Optimization (LTO) in the GitHub Actions CI pipeline via `CARGO_PROFILE_RELEASE_LTO=false` to significantly speed up remote builds.
- Refactored the CI workflow to chain the `test` and `build` jobs behind the `lint` job using `needs: [lint]`, preventing redundant job failures and saving runner minutes.

## [1.1.2] - 2026-06-14

### Changed

- Added comprehensive backend Rust optimizations including `opt-level = 3`, `lto = true`, and stripped release binaries for maximum execution speed and reduced bundle size.
- Configured Vite production builds to automatically drop all `console` and `debugger` outputs to keep frontend bundles lean.
- Completely restructured the GitHub Actions CI pipeline to run Lint, Test, and Build jobs in parallel, and added `Swatinem/rust-cache@v2` for drastically reduced compilation times.

## [1.1.1] - 2026-06-14

### Added

- Added a dedicated "How To Use" Guide page providing explicit instructions on queue management, conversion modes, and interpreting output logs.
- Added a Guide navigation help icon to the dashboard header.

### Changed

- Clarified UI descriptions in the Settings page regarding concurrency parameters and their impact on the dashboard.
- Refined Guide documentation to accurately reflect UI button verbiage and integrated matching SVG icons into the text for better user comprehension.
- Suppressed strict SvelteKit navigation linting rules and added comprehensive test cases to restore 100% component branch coverage.

## [1.1.0] - 2026-06-14

### Added

- Added an opt-in "Save Queue List Between Sessions" global application setting to persist target directories across reboots.

### Changed

- Relocated "Recursive Directory Scanning" and the new "Save Queue List Between Sessions" toggles out of the active conversion panel and into the dedicated Settings page for better UX organization.

## [1.0.2] - 2026-06-14

### Added

- Implemented CI caching for Sidecar binaries and PNPM dependencies to significantly improve build speeds.

### Changed

- Centralized `toggleTheme` functionality in the Svelte frontend to reduce redundancy.
- Improved frontend accessibility with focus trapping in the About Modal.
- Simplified backend codebase by removing the redundant `is_aborted` state flag in favor of relying entirely on `CancellationToken`.

### Fixed

- Fixed an issue where the About Modal would inaccurately display "(today)" for previous day builds. It now displays the exact build date.
- Fixed About Modal displaying "Loading..." instead of the exact version numbers for sidecar dependencies.
- Resolved Svelte strict compiler warnings for tabindex and click-events-have-key-events.

## [1.0.1] - 2026-06-13

### Fixed

- Fixed TerminalLog scrollbar visibility issue by constraining the terminal container height.
- Restored main window vertical scrollability.
- Fixed Storage Saved metric color coding to visually indicate positive/negative space savings dynamically.
- Removed deprecated WebdriverIO configurations from Knip.

## [1.0.0] - 2026-06-13

### Changed

- Promoted application to version 1.0.0.
- Updated main dashboard and settings page layouts to ensure fixed headers with scrollable content areas.
- Added About modal with version, dependency information, and dynamically configured GitHub links.
- Fixed dark mode and light mode contrast for top navigation icon buttons.

## [0.2.5] - 2026-06-13

### Refactored

- DRY refactoring across backend and frontend code to abstract `process_one_file` logic (validation, DB history, ASS retries, mkvmerge fallbacks) into independent, specialized helper functions.
- Centralized repetitive terminal auto-scrolling boilerplate in the Svelte components.

## [0.2.4] - 2026-06-13

### Changed

- Extracted magic strings (Tauri IPC commands and custom event names) into shared constants to improve maintainability and typo-resistance.

## [0.2.3] - 2026-06-13

### Removed

- Dead code cleanup: removed unused Tauri dependencies (`@tauri-apps/plugin-fs`, `@tauri-apps/plugin-opener`, `@tauri-apps/plugin-shell`) and `@eslint/compat` from frontend `package.json`.
- Dead code cleanup: removed unused exports and types in `types.ts`, `config.svelte.ts`, and `shortcuts.svelte.ts`.
- Added CI step and root script `check:deadcode` to automatically verify against frontend and backend dead code in future commits.

## [0.2.2] - 2026-06-13

### Documentation

- Updated `scripts/download-sidecars.mjs` to add explanatory comments for the `mkvmerge` universal binaries.
- Fortified `scripts/generate-hashes.mjs` to preserve the explanatory comments seamlessly during hash generation.

## [0.2.1] - 2026-06-13

### Fixed

- Enforced maximum concurrency limit of 2 in the UI when using software encoders (`libx264`, `libx265`).
- Resolved an `optimizeDeps` Vite development bug that caused `pnpm dev` to fail due to Svelte 5 syntax incompatible with old targets.

### Documentation

- Updated `download-sidecars.mjs` and added a `README.md` to `scripts/` detailing exactly how and when to update the checksum hashes.

## [0.2.0] - 2026-06-12

### Added

- **Parallel file processing** (JoinSet + Semaphore, configurable concurrency).
- **SQLite-backed processing history** with WAL mode + schema versioning.
- **Settings page** for shortcuts, performance/concurrency tuning, and reset-to-defaults.
- **Configurable keyboard shortcuts** (default `Shift+Enter` / `Escape`).
- **Recursive directory scanning toggle**.
- **Stale queued-directory detection** and auto-removal on launch.
- **Multi-directory processing queue** with drag-and-drop reorder and per-row status indicators.
- **Dual conversion modes:** Remux (stream copy) and Reencode (full transcode).
- **Hardware-accelerated encoder detection** — auto-detects NVENC, AMF, QSV, and VideoToolbox at startup.
- **Dynamic encoder presets** — preset dropdowns adapt per-encoder (p1–p7, speed/balanced/quality, ultrafast–veryslow).
- **Subtitle track filtering** via FFprobe stream inspection with BCP-47 language code matching.
- **Self-healing fallback** — auto-retries with ASS subtitle conversion on container incompatibility.
- **Real-time pipeline telemetry** — overall progress bar, per-file progress bar, running timer, and ETA estimation.
- **Storage savings metrics** — displays original vs. output size with percentage saved after completion.
- **Streaming terminal log** — live FFmpeg output with auto-scroll, copy-to-clipboard, and save-to-file.
- **Session resumption** — skips files whose output already exists from a prior aborted run.
- **Output filename deduplication** — prevents silent overwrites when inputs map to the same output name.
- **Per-row "Open Output Folder" button** — opens `processed_files/` directory in the file explorer.
- **OS desktop notifications** on pipeline completion via `tauri-plugin-notification`.
- **Toast notification system** with severity levels, auto-dismiss, and XSS-safe rendering.
- **Dark/light theme toggle** with system preference detection, localStorage persistence, and smooth CSS transitions.
- **Directory stats tooltips** — hover to see file counts, names, and total sizes.
- **Abort & cleanup protocol** — kills FFmpeg processes, scrubs partial outputs and empty directories.
- **Drag-and-drop directory import** — drop folders onto the window to add to queue.
- **Session logging** — all pipeline output persisted to a structured log file for post-run analysis.
- **Structured Rust logging** via `tracing` with environment-configurable log levels.
- **Zod runtime validation** — frontend validates all backend responses with typed schemas.
- **Vitest** frontend tests and **cargo test** backend tests.
- **ARIA accessibility** — `aria-live` regions on terminal and metrics panels for screen readers.
- **Tauri updater boilerplate** — plugin configuration for future auto-update support.
- **GitHub Actions CI pipeline** (`mkv-filter-metadata-ci.yml`) for automated building, linting, and testing.
- **CHANGELOG.md**, **CONTRIBUTING.md**, and **LICENSE** (MIT).

### Changed

- Migrated Rust backend to **Edition 2024**.
- Migrated state management to **Svelte 5 runes** (`$state`, `$derived`, `$effect`) — no legacy stores.
- Refactored backend into modular files: `commands.rs`, `process.rs`, `models.rs`, `error.rs`.
- Vite `customLogger` suppresses noisy Tauri-injected script warnings.
- Root `package.json` scripts unified: `pnpm fix`, `pnpm audit`, `pnpm test:coverage`.
- ETA display hides automatically when pipeline is not actively processing.
- Time values use monospace `tabular-nums` font to prevent layout jitter.

### Fixed

- Backend `Preset`, `ConversionMode`, and `VideoCodec` converted from fragile strings to type-safe Rust enums.
- Prevented identical filenames in input directories from overwriting a single output file.
- Prevented XSS vector in toast component `{@html}` tags.
- Fixed ETA dropping to "0ms" between file transitions by resetting intra-file progress on index change.
- Fixed `formatDuration` producing decimal milliseconds (e.g., `763.887ms`) by applying `Math.floor()`.
- Fixed "Open Folder" failing due to missing `tauri-plugin-opener` initialization and scope restrictions.
- Fixed time label/value vertical alignment misalignment in MetricsPanel.
