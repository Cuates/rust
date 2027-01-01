# File Finder Rust (Tauri + Svelte)

## Project Overview
A cross-platform desktop evolution of the `file_finder.py` script.
It provides a high-performance GUI for recursive file searching with structured JSON exports.

## Screenshots

Captured from the Windows build with sample folders and files. Dark is the default theme.

| View | Dark | Light |
| :- | :-: | :-: |
| Ready | ![Main view, dark theme](docs/screenshots/01-main-dark.png) | ![Main view, light theme](docs/screenshots/02-main-light.png) |
| Scanning | ![Scanning view, dark theme](docs/screenshots/03-scanning-dark.png) | ![Scanning view, light theme](docs/screenshots/04-scanning-light.png) |
| Results | ![Results view, dark theme](docs/screenshots/05-results-dark.png) | ![Results view, light theme](docs/screenshots/06-results-light.png) |
| Error | ![Error view, dark theme](docs/screenshots/07-error-dark.png) | ![Error view, light theme](docs/screenshots/08-error-light.png) |

## Tech Stack
- **Backend:** Rust (Tauri 2.0) for high-performance file system traversal.
- **Frontend:** Svelte 5 + TypeScript for a reactive, lightweight UI using Runes.
- **Styling:** SCSS (External) with CSS variables for the light and dark themes.
- **Icons:** [Lucide](https://lucide.dev) (`@lucide/svelte`, ISC license), imported per icon.
- **Package Manager:** `pnpm`.

## Project Structure
```text
file-finder/
├── backend/                    # Rust backend (Tauri)
│   ├── src/
│   │   ├── lib.rs              # Tauri commands, app state, and setup
│   │   ├── search.rs           # Directory scan and JSON export, with tests
│   │   └── main.rs             # Entry point: minimal wrapper for the Tauri app
│   ├── capabilities/
│   │   └── default.json        # Permissions granted to the window
│   ├── icons/                  # App icons
│   ├── Cargo.toml              # Rust manifest
│   └── tauri.conf.json         # Tauri config: window, security policy, bundles
├── frontend/                   # SvelteKit frontend
│   ├── src/
│   │   ├── lib/                # Input parsing and theme helpers (with tests), theme switch
│   │   ├── routes/
│   │   │   ├── +layout.svelte  # App shell
│   │   │   ├── +layout.ts      # Disables SSR for Tauri compatibility
│   │   │   └── +page.svelte    # Main UI: search form, progress, and results
│   │   ├── styles/app.scss     # Design tokens (dark/light), layouts, and animations
│   │   └── app.html            # HTML template
│   ├── static/                 # Static assets
│   └── vite.config.js          # Vite and SvelteKit configuration
├── docs/
│   ├── PROJECT_LOG.md          # Historical log of development and bug fixes
│   └── screenshots/            # README screenshots, named NN-view-theme.png
├── CLAUDE.md                   # App context for AI assistants
├── package.json                # Workspace scripts
├── pnpm-workspace.yaml         # pnpm workspace definition
└── README.md
```

## Data Flow

1. **Input**: The user picks or pastes a folder, then sets extensions and exclusions. Rust validates them before anything else happens.
2. **Save destination**: Rust opens the save dialog before the scan and keeps the chosen path. The frontend cannot choose where the app writes.
3. **Scan**: Rust walks the folder on a worker thread, builds the result tree in memory, and emits `search-progress` (`{ filesFound, dirsScanned }`) every 100 entries. A failed command rejects with `{ kind, message }`; the kinds are listed in `frontend/src/lib/ipc.ts`.
4. **Export**: Rust writes the JSON to a temporary file beside the destination, then renames it into place. A failed write leaves any previous export intact, and the app keeps the scan in memory so you can pick another destination (**Save elsewhere**) without scanning again. The kept scan is dropped when the next search starts.
5. **Summary**: Only the metadata and a count of skipped paths go back to the UI, so large result trees never reach the frontend.

Memory use grows with the number of matching files, because the tree is held in memory until it is written.

## Search Rules

- **Extensions** match in any letter case, with or without the leading dot.
- **File names that are not matched:** a file whose whole name is the extension (such as `.xml`) has no extension in the operating system's sense, so it is never matched. A name that ends in a dot (such as `report.xml.`) is not matched either.
- **Exclusions** are glob patterns matched against the whole name of a folder, ignoring letter case. Files are never excluded by name, and exclusions never apply to the chosen folder itself. A plain `temp` skips only folders named `temp`; use `*temp*` to skip every folder with that text in its name, which also catches names such as `templates` or `Bone Temple (2026)`. Case is folded by simple lowercasing, so `straße` and `STRASSE` count as different names.
- **Unreadable paths** are skipped, and the export lists them in `skippedPaths`:

```json
"skippedPaths": [
  { "path": "C:\\Data\\Private", "reason": "Access is denied. (os error 5)" }
]
```

The field is left out when nothing was skipped.

## Export Timestamps

`metadata.startTime` and `metadata.endTime` are local time with no offset. `startTimeUtc` and `endTimeUtc` hold the same instants in UTC, ending in `Z` (for example `2026-12-26T20:33:56.925813Z`). Use those when another tool needs an unambiguous time.

## Key Features (Legacy Parity)

* [x] **Safe Exports**: Writes to a temporary file and renames it, so an export is never left half-written.
* [x] **High Speed**: Significantly faster than Python `rglob`.
* [x] **Path Validation**: Detects and displays invalid/missing directories immediately.
* [x] **Live Monitor**: Visual indeterminate progress and real-time file counters.
* [x] **Custom Filters**: Extension-based filtering and glob-pattern exclusions.
* [x] **Deterministic Output**: JSON keys and files are sorted alphanumerically for consistent diffing.
* [x] **Dynamic Theming**: Light, System, or Dark mode from a switch in the header. Dark is the default, the choice is saved, and System follows the OS live. The OS title bar follows the active theme.
* [x] **Remembers the Window**: The window reopens at its last size, position and maximized state.

## Developer Commands

Requires Rust 1.95 or newer and Node.js 22.17 or newer (22, 24, or 26 series). Run these from `file-finder/`:

* `pnpm install`: Install dependencies.
* `pnpm run dev`: Start the development environment.
* `pnpm run build`: Build the app and installers for the current platform.
* `pnpm test`: Run the frontend and backend tests.
* `pnpm run test:coverage`: Run the tests with coverage (needs `cargo install cargo-llvm-cov`).
* `pnpm run check`: Type-check the frontend and backend.
* `pnpm run audit`: Check dependencies for known vulnerabilities (needs `cargo install cargo-audit`).

## Releases

Pushing a `file-finder-v<version>` tag (the `/tag` command) builds the installers and publishes a public GitHub release. Nothing is published unless all three builds succeed.

| Platform | Installers |
| :- | :- |
| Linux | `.deb`, `.rpm`, `.AppImage` |
| macOS (Apple Silicon only) | `.dmg` |
| Windows | `.msi`, setup `.exe` |

The installers are not code-signed, so Windows and macOS warn on first launch, and macOS may block the app until you allow it.

If a build fails or no runner is assigned, re-run the failed jobs on GitHub. If the code needs a fix, merge it and run `/tag update`.

To withdraw a bad release:

- [ ] Delete the release on GitHub.
- [ ] Run `/tag delete`.

## Update Log: 2026-12-24

* Updated all dependencies, including SvelteKit 3, Vite 8, and Tauri 2.13. TypeScript stays on 6.0 and sass-embedded on 1.x until `typescript-eslint` and Vite support newer versions.
* Added a content security policy and narrowed the window's permissions.
* Fixed searches that lost results, and added tests. See Search Rules above.

## Update Log: 2026-05-09

### Architectural Refactor

* **Lib-Centric Design**: Migrated all core logic from `main.rs` to `lib.rs` to adhere to Tauri 2.0 modular standards and resolve "multiple definition" errors.
* **Save-First Workflow**: Finalized the architecture where the save location is determined before scanning begins, ensuring disk availability.

### UI & UX Refinement

* **Redesign**: Fluent-style cards and controls, Lucide icons instead of emoji, a red-outline Stop button, and a Light/System/Dark switch (Dark by default, saved between launches).

* **Theme Persistence**: Fixed a bug where live monitor text remained dark in Dark Mode.
* **Title Bar Sync**: The frontend sets the window theme through the Tauri window API to ensure the OS window frame switches along with the UI.
* **Visual Alignment**: Corrected the vertical alignment of emojis and count values in the status bar using flexbox centering.

### RAM Optimization

* Reduced Frontend memory footprint by returning only Metadata to the UI.
* The UI no longer holds a copy of the massive file tree, allowing for scans of entire server drives.
