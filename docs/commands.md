# Command Guide

Every command you can type in a Claude Code session for this repo. `<x>` is required, `[x]` is optional.

## Where commands come from

```text
rust/
|-- CLAUDE.md                 rules every command follows
|-- .claude/commands/         custom commands (one .md file each)
|-- docs/commands.md          this guide
|-- file-finder/              .claude/commands is a junction to the root folder
|-- mkv-filter-metadata/      same
`-- mkv-subtitle-converter/   same
```

The junctions are not in git. A fresh clone must recreate them.

**Start Claude Code in the app folder** for `/hygiene`, `/bump`, `/tag` and `/docs-sync`. They work on the app you are in.

## Which order

Every change goes on a branch and reaches `main` through a pull request. You never commit to `main` directly.

```text
Everyday change
  /plan -> approve -> changes -> /code-review -> /verify -> /hygiene -> /docs-sync
  -> /commit (branch + pull request) -> /merge
  (add /security-review between /commit and /merge if the change touches files or Tauri commands)

Release one app
  /bump <version> -> /docs-sync -> /hygiene -> /build -> install and try it
  -> /commit -> /merge -> wait for CI on main -> /tag

Dependency updates
  /deps [app] (opens the pull requests) -> /merge <number> for each

Sidecar update (FFmpeg or MKVToolNix)
  /sidecars <tool> <version> -> approve publishing -> /commit -> /merge
```

## Branch names

`<type>/<app or repo>-<short-description>`, with no mention of Claude or AI.

- `feat/file-finder-regex-search`
- `fix/mkv-filter-metadata-temp-cleanup`
- `docs/repo-command-guide`

## Your commands

| Command | Parameters | Needs | Outcome |
| :- | :- | :- | :- |
| `/build` (proposed) | `[app\|all] [--no-bundle]` | pnpm, Rust | Installers for your operating system, with version, result and paths. No commit. |
| `/hygiene` | none | app folder | Runs type, lint, audit and test scripts and **edits files** with auto-fixes. Missing scripts are reported as skipped. |
| `/docs-sync` | none | app folder | Updates docs, changelog and ADRs to match recent changes. No commit. |
| `/commit` | `[description]` | local changes, `gh` | Creates a branch if you are on `main`, commits, pushes and **opens a pull request**. No AI attribution; reads the description back. |
| `/merge` | `[pr number]` | clean tree, `gh` | Waits for CI, **squash-merges** into `main`, deletes that branch. Halts on failures, including the `PR Description` check. Asks first if CI did not cover the change. |
| `/bump` | `<version>` (asks if missing) | app folder | Sets the version in manifests, changelog, README and lockfiles. Creates a release branch if on `main`. No commit or tag. |
| `/tag` | none | app folder, on `main`, clean tree, CI passed | Pushes `<app>-v<version>`. For every app this **publishes a public GitHub release**. |
| `/tag update` | `update` | same | Moves the existing tag to the current commit and force-pushes the tag. The release runs again. |
| `/tag delete` | `delete [version\|tag]` | the tag | Deletes the tag here and on GitHub. A published release is not removed by this command. |
| `/deps` | `[app]` | clean tree, `gh` | Applies Dependabot updates that pass checks, one branch and pull request per app, asks before major ones. |
| `/sidecars` | `<ffmpeg\|mkvtoolnix> <version>` (asks if missing) | `gh`, network | Downloads and verifies builds, **asks before publishing** a new release, updates scripts and docs on a new branch. |

Apps: `file-finder`, `mkv-filter-metadata`, `mkv-subtitle-converter`. `/tag` checks CI and publishes a release only where `.github/workflows/` has `<app>-ci.yml` and `<app>-release.yml`. Without a CI file it skips the check, and without a release file the tag publishes nothing.

## If something goes wrong

- [ ] Edits not committed: `/rewind`, or `git restore <file>`. `/rewind` does not undo commands run in the shell.
- [ ] Bad change not yet merged: close the pull request.
- [ ] Bad change already merged: on a new branch run `git revert <hash>`, then `/commit` and `/merge`. Do not force-push.
- [ ] Bad release: delete the release on GitHub, then `/tag delete`.
- [ ] Command missing from the menu: type `/reload-skills`; after a fresh clone, check the junction.

## Built-in Claude Code commands

From the [official list](https://code.claude.com/docs/en/commands), checked 2026-12-26. Not every one appears for every account or app: type `/` to see yours. Plugins and MCP servers can add more.


### Most useful for this repo

| Command and parameters | What happens |
| :- | :- |
| `/plan [open\|description]` | Claude writes a plan and waits before editing. `open` shows the current plan. |
| `/diff` | Shows uncommitted changes. |
| `/code-review [low\|medium\|high\|xhigh\|max\|ultra] [--fix] [--comment] [--include-nits] [--include-pre-existing] [--max-findings n\|all\|default] [pr#\|branch\|path]` | Reports bugs in your changes. `--fix` edits files. `ultra` runs in the cloud and can cost credits. |
| `/simplify [target]` | Tidies changed code and applies the edits. Does not look for bugs. |
| `/security-review` | Reports vulnerabilities in the branch diff. Needs an `origin` remote. |
| `/verify` | Builds and runs the app, then checks the change works. |
| `/run` | Launches the app and drives it. |
| `/run-skill-generator` | Writes a per-project skill that teaches `/run` and `/verify` to launch the app. Once per app. |
| `/rewind` | Returns code and/or conversation to an earlier checkpoint. |
| `/clear [name]` | Starts an empty conversation. The old one can be resumed. |
| `/compact [instructions]` | Summarizes the conversation to free space. |
| `/context [all]` | Shows what is filling the context window. |
| `/doctor [prompt-audit [path]]` | Checks your setup and `CLAUDE.md`; asks before fixing. |
| `/permissions` | Edit what runs without asking. |
| `/fewer-permission-prompts` | Adds an allow list to `.claude/settings.json` from your past sessions. |
| `/memory` | Edit `CLAUDE.md` files and auto memory. |
| `/help` | Lists available commands. |

### Session and conversation

| Command and parameters | What happens |
| :- | :- |
| `/resume [session]` | Reopens an earlier conversation. |
| `/branch [name]` | Tries another direction in a copy of this conversation. |
| `/rename [name]` | Names the session. |
| `/recap` | One-line summary of the session. |
| `/export [filename]` | Saves the conversation as text. |
| `/copy [N]` | Copies a reply to the clipboard. |
| `/btw [question]` | Side question that stays out of history. |
| `/cd <path>` | Moves the session to another folder. |
| `/add-dir <path>` | Gives access to one more folder. |
| `/exit` | Closes the CLI. |
| `/restart` | Restarts and resumes, applying an update. |

### Model, cost and limits

| Command and parameters | What happens |
| :- | :- |
| `/model [model]` | Switches model and saves it as default. |
| `/effort [level\|auto\|status\|ultracode [on\|off]]` | Sets how much reasoning is used. |
| `/fast [on\|off]` | Toggles fast mode. |
| `/advisor [model\|off]` | Second-model advice. Deprecated. |
| `/usage` | Cost, plan limits and stats. |
| `/cost` | Alias of `/usage`. |
| `/stats` | Alias of `/usage`. |
| `/autocompact [auto\|<tokens>]` | Sets when auto-compaction happens. |
| `/usage-credits` | Buy or request extra credits. |
| `/rate-limit-options` | Choices when you hit a limit. |
| `/upgrade` | Opens the plan upgrade page. |

### Background and parallel work

| Command and parameters | What happens |
| :- | :- |
| `/tasks` | Lists background work. |
| `/background [prompt]` | Detaches the session to run on its own. |
| `/fork [prompt]` | Copies the conversation into a background session. |
| `/subtask <task>` | A side agent does the task and reports back. |
| `/stop` | Stops a background session. |
| `/batch <instruction>` | Splits a large change across many agents and pull requests, with its own branch names. |
| `/goal [condition\|clear]` | Keeps working until a condition is met. |
| `/loop [interval] [prompt]` | Repeats a prompt while the session is open. |
| `/schedule [description]` | Manages cloud scheduled tasks. |
| `/workflows` | Watches running workflows. |
| `/deep-research <question>` | Researches a question and writes a cited report. Uses many agents. |
| `/list-agents` | Lists agents and sessions Claude can message. |

### Pull requests and GitHub (`/commit` and `/merge` cover the normal flow)

| Command and parameters | What happens |
| :- | :- |
| `/review [low\|medium\|high\|xhigh\|max\|ultra] [--fix] [--comment] [--include-nits] [--include-pre-existing] [--max-findings n\|all\|default] [pr#\|branch\|path]` | Alias of `/code-review`. |
| `/ship:review` | Alias of `/code-review`. |
| `/ultrareview [PR or branch]` | Alias of `/code-review ultra`. |
| `/ship [level] [pr] [+bot]` | Commits, pushes, opens a pull request and watches it. |
| `/steward [pr] [+bot]` | Watches an open pull request and pushes fixes. |
| `/autofix-pr [prompt]` | A cloud session fixes a pull request's failures. |
| `/install-github-app` | Sets up the Claude GitHub App. |
| `/web-setup` | Connects GitHub for cloud sessions. |

### Cloud, desktop and other devices

| Command and parameters | What happens |
| :- | :- |
| `/remote-control` | Continue this session from another device. |
| `/teleport` | Pulls a cloud session into this terminal. |
| `/desktop` | Moves the session to the desktop app. |
| `/remote-env` | Picks the default cloud environment. |
| `/mobile` | QR code for the mobile app. |
| `/chrome` | Chrome integration settings. |
| `/claude-in-chrome [task]` | Claude does a task in your browser. |
| `/ide` | Editor integration status. |

### Setup and customizing

| Command and parameters | What happens |
| :- | :- |
| `/init` | Writes a starter `CLAUDE.md`. You already have one. |
| `/config [key=value ...]` | Settings. |
| `/status` | Version, model and account. |
| `/update-config [request]` | Claude edits `settings.json` for you. |
| `/mcp [(reconnect\|enable\|disable) (<server>\|all)]` | Manages MCP server connections. |
| `/plugin [subcommand]` | Manages plugins. |
| `/plugin-authoring` | Reference for writing a mod. |
| `/reload-plugins [--force]` | Applies plugin changes. |
| `/reload-skills` | Picks up new or changed commands without restarting. |
| `/skills` | Lists skills and turns them on or off. |
| `/skill-doctor` | Cost and use of each skill. |
| `/agents` | Reminder on how to manage subagents. |
| `/hooks` | Shows hook settings. |
| `/sandbox` | Toggles sandbox mode. |
| `/import [codex\|gemini\|cursor] [--dry-run] [--yes]` | Imports settings from Codex, Gemini or Cursor. |
| `/auto-mode-setup` | Drafts auto mode settings. |
| `/claude-approvals [what to change or explain]` | Edits an approvals policy. |
| `/eval-builder [question]` | Tests and tunes `/code-review` on past bugs. |

### Appearance and terminal

| Command and parameters | What happens |
| :- | :- |
| `/theme` | Color theme. |
| `/color [color\|default]` | Prompt bar color. |
| `/output-style [style]` | Reply style. |
| `/focus` | Shows only prompt and result. |
| `/tui [classic\|fullscreen]` | Switches terminal renderer. |
| `/statusline` | Configures the status line. |
| `/keybindings` | Keyboard shortcuts file. |
| `/terminal-setup` | Sets up Shift+Enter newlines. |
| `/scroll-speed` | Mouse wheel speed. |
| `/voice [hold\|tap\|off]` | Voice dictation. |

### Creating artifacts

| Command and parameters | What happens |
| :- | :- |
| `/artifacts` | Lists your artifacts. |
| `/artifact-capabilities` | Reference for what artifacts can do. |
| `/artifact-diagramming` | Diagram guidance. |
| `/dataviz [request]` | Chart design guidance. |
| `/design [brief]` | UI mockups on a canvas. |
| `/design-sync [hint]` | Publishes a React design system. Not for Svelte. |
| `/slides [brief]` | Slide deck. |
| `/whiteboard [brief]` | Whiteboard. |
| `/motion [brief]` | Animation. |
| `/claude-api [migrate\|upgrade\|api-version\|managed-agents-onboard\|managed-agents-secure\|prompt-audit\|harness-audit\|cost-optimize\|latency-optimize\|build-eval\|hillclimb\|preserved-thinking-migration]` | Claude API reference. |
| `/workflow-authoring` | Reference for workflow scripts. |

### Account, help and extras

| Command and parameters | What happens |
| :- | :- |
| `/login` | Sign in. |
| `/logout` | Sign out. |
| `/access` | Verification programs on your account. |
| `/privacy-settings` | Privacy settings. |
| `/bug [report]` | Reports a bug; asks what to share. |
| `/feedback [report]` | Sends product feedback. |
| `/debug [description]` | Turns on debug logging and troubleshoots. |
| `/heapdump` | Memory dump. The snapshot holds credentials, so never share it. |
| `/changelog` | Release notes. |
| `/insights` | Report on your recent sessions. |
| `/team-onboarding` | Onboarding guide from your usage. |
| `/notifications` | Session notices. |
| `/powerup` | Short feature lessons. |
| `/project [id\|address\|clear] [--save]` | Project tag for usage reports (Enterprise). |
| `/tags [tag=value ...\|clear]` | Usage report tags (Enterprise). |
| `/big-bets [area or idea]` | Cloud session looking for high-value work. |
| `/install-slack-app` | Installs the Slack app. |
| `/setup-bedrock` | Amazon Bedrock setup. |
| `/setup-vertex` | Google Cloud setup. |
| `/passes` | Share a free week. |
| `/stickers` | Stickers. |
| `/radio` | Lo-fi radio. |
| `/buddy` | Seasonal virtual pet. |

Removed from Claude Code: `/pr-comments`, `/ultraplan`, `/vim`, `/design consent`, `/design revoke`, `/design-login`.
