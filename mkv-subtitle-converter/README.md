# 🎬 MKV Subtitle Converter (Tauri v2 + SvelteKit Workspace)

[![Maintenance](https://img.shields.io/badge/Maintained%3F-yes-green.svg)](https://github.com/Cuates/rust/graphs/commit-activity)
[![CI Pipeline](https://github.com/Cuates/rust/actions/workflows/mkv-subtitle-converter-ci.yml/badge.svg)](https://github.com/Cuates/rust/actions/workflows/mkv-subtitle-converter-ci.yml)
[![Version](https://img.shields.io/badge/version-1.13.1-blue.svg)](https://github.com/Cuates/rust/tree/main/mkv-subtitle-converter)
[![Made with Rust](https://img.shields.io/badge/Made%20with-Rust-1f425f.svg)](https://www.rust-lang.org/)
[![Made with Svelte](https://img.shields.io/badge/Made%20with-Svelte-ff3e00.svg)](https://svelte.dev/)
[![Tauri](https://img.shields.io/badge/Tauri-2.0-24c8db.svg)](https://tauri.app/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](https://opensource.org/licenses/MIT)

A professional-grade, high-performance desktop utility designed to scan local directories, parse layout tracks inside multi-stream MKV video containers, and batch-extract embedded SubRip (SRT) files into highly formatted, custom-styled Advanced SubStation Alpha (ASS) subtitles.

Built on top of a highly optimized **pnpm monorepo workspace architecture**, the app cleanly splits its responsibilities across a reactive **Svelte 5 / SvelteKit** web-view frontend layout layer and a native **Tauri v2 / Rust** system execution backend layer. Crucially, the app ships completely self-contained by embedding cross-platform, static **FFmpeg** and **FFprobe** architecture sidecars, completely removing the requirement for users to have global dependencies installed on their operating systems.

> **Licensing:** this project's code is MIT licensed. The bundled FFmpeg and FFprobe sidecars are third-party **GPL** builds on every platform (Windows, Linux and macOS), run as separate programs. If you redistribute the app, you must also comply with the GPL for those binaries.

## Screenshots

Captured from the Windows build with sample folders and files. Dark is the default theme.

| View | Dark | Light |
| :- | :-: | :-: |
| Main | ![Main view, dark theme](docs/screenshots/01-main-dark.png) | ![Main view, light theme](docs/screenshots/02-main-light.png) |
| Results | ![Results view, dark theme](docs/screenshots/03-results-dark.png) | ![Results view, light theme](docs/screenshots/04-results-light.png) |
| Output log | ![Output log view, dark theme](docs/screenshots/05-log-dark.png) | ![Output log view, light theme](docs/screenshots/06-log-light.png) |
| Settings | ![Settings view, dark theme](docs/screenshots/07-settings-dark.png) | ![Settings view, light theme](docs/screenshots/08-settings-light.png) |
| Guide | ![Guide view, dark theme](docs/screenshots/09-guide-dark.png) | ![Guide view, light theme](docs/screenshots/10-guide-light.png) |

## Subtitle sources

The **Conversion** panel chooses what a run converts:

| Mode         | What it converts                                                              |
| ------------ | ----------------------------------------------------------------------------- |
| **Embedded** | SubRip tracks inside `.mkv` files (default, the original behaviour)           |
| **Loose**    | `.srt` files next to your videos, written as a same-named `.ass`              |
| **Both**     | Everything above in one run                                                   |

If the `.ass` already exists you can **Skip** it (default), **Overwrite** it, or **Keep both**. Loose conversions can optionally delete the source `.srt`; this is permanent and only happens after the new file is verified (see [ADR 0011](docs/adr/0011-loose-srt-conversion.md)).

---

## 📖 Documentation Directory

For in-depth documentation, please refer to the specific files below:

- [**Architecture & Tree Structure**](docs/architecture.md): Overview of the monorepo layout and workspace configurations.
- [**Frontend Layer (SvelteKit)**](frontend/README.md): Details on the reactive Svelte 5 frontend, IPC communication, and test coverage.
- [**Backend Layer (Rust)**](backend/README.md): Details on the Tauri backend, native operations, and IPC type generation.
- [**Building for Distribution**](docs/distribution.md): Instructions for compiling production releases and CI pre-flight checks.
- [**Troubleshooting**](docs/troubleshooting.md): Solutions to common errors, audit failures, and how to run the clean suite.
- [**Scaffolding Guide**](docs/scaffolding.md): A historical guide on how this workspace was initially configured from scratch.
- [**Loose SRT design (ADR 0011)**](docs/adr/0011-loose-srt-conversion.md): Modes, collision policy, atomic writes and source deletion rules.
- [**Testing Guide**](TESTING.md): Frontend and backend testing strategies, coverage thresholds, and CI integration.

---

## 1. Prerequisites

Before attempting to compile or run the application locally, ensure your developer machine fulfills the mandatory runtime environments and toolchain compilers required for Tauri v2 and Rust.

### Global Software Requirements

- **Node.js:** v20 LTS or higher recommended.
- **pnpm:** v8 or higher (Global installation: `npm install -g pnpm`).
- **Rust Toolchain:** Stable channel version via `rustup` (Includes `rustc`, `cargo`, and `cargo-clippy`).

### Operating System Build Pillars

- **Windows 11 / 10:** Install the **Visual Studio C++ Build Tools** through the official installer. Ensure the "Desktop development with C++" workload is selected.
- **macOS (Apple Silicon):** Install the official command line development environment by executing `xcode-select --install` inside your terminal application.
- **Linux (\*nix Distros):** System-wide C-compilers and developer system packages for WebKit are mandatory. For Debian/Ubuntu distributions, execute the following block:

```bash
  sudo apt-get update && sudo apt-get install -y build-essential curl wget libssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev libappindicator3-dev textlive-fonts-recommended
```

---

## 2. Developer Commands

All administrative, runtime development, and pipeline compilation configurations must be invoked exclusively from the **root terminal directory**.

| Execution Command         | Scope Strategy | Pipeline Processing Action                                                                                                       |
| ------------------------- | -------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `pnpm install`            | Workspace Root | Parses multi-package configuration trees and securely symlinks workspace dependencies.                                           |
| `pnpm dev`                | Workspace Root | Orchestrates the Svelte web views via Vite, handles Hot Module Reloading, and mounts the native Rust shell.                     |
| `pnpm build`              | Workspace Root | Enforces strict generation rules on frontend distributions, builds static structures, and compiles standalone platform binaries. |
| `pnpm clean`              | Workspace Root | Invokes atomic filesystem purges across all workspace scopes, wiping artifacts, caches, and modules cleanly.                    |
| `pnpm test`               | Workspace Root | Runs frontend Vitest unit tests and Rust `cargo test` integration tests.                                                        |
| `pnpm run test:coverage`  | Workspace Root | Generates full coverage reports: Vitest (V8) for frontend and `cargo-llvm-cov` for backend. Enforces thresholds.               |
| `pnpm run generate:types` | Workspace Root | Runs `export_zod` binary to regenerate `frontend/src/lib/types/ipc.ts` from Rust structs via `specta`.                         |
| `pnpm run check`          | Workspace Root | Runs `svelte-check` (TypeScript) and `cargo check` across both layers.                                                          |
| `pnpm run check:deadcode` | Workspace Root | Runs `knip` (frontend dead-code) and `cargo clippy -D dead_code` (backend).                                                    |
| `pnpm run fix`            | Workspace Root | Auto-formats and auto-fixes: Prettier, ESLint, `cargo fmt`, and `cargo clippy --fix`.                                           |
| `pnpm run lint:md`        | Workspace Root | Lints all markdown files using `markdownlint-cli` against `.markdownlint.json` rules.                                           |
| `pnpm run lint:md:fix`    | Workspace Root | Auto-fixes markdown lint violations where possible.                                                                              |
| `pnpm run audit`          | Workspace Root | Runs `pnpm audit` (frontend) and `cargo audit` (backend) to detect known dependency vulnerabilities.                            |
| `pnpm run app-info`       | Workspace Root | Prints `tauri info` environment summary (OS, Rust, Node, WebView2, plugin versions).                                            |
