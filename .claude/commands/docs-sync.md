# Documentation & AI Context Sync

Synchronize project docs, ADRs, and AI context files in the active sub-project autonomously using `package.json`, `frontend/package.json`, `backend/Cargo.toml`, `backend/Cargo.lock`, and `backend/tauri.conf.json` as the source of truth.

## Execution
1. **Determine Recent Changes:** Use the current session context alongside `git status`, `git diff`, `git diff origin/main...HEAD`, and recent `git log` commits to identify everything that changed.
2. **ADR Assessment (Autonomous):**
   - Only draft a new ADR in `docs/adr/` or update an existing one for genuine architectural shifts (e.g., Tauri IPC contract changes, new sidecar binaries, state-management paradigms, or cross-platform file-handling patterns). Skip ADRs for routine bug fixes, styling, or minor tweaks.
3. **Update Documentation:** Update all relevant files sequentially without pausing:
   - `CHANGELOG.md`, `docs/architecture.md`
   - `docs/scaffolding.md`, `docs/distribution.md`, `docs/troubleshooting.md`
   - `README.md`, `frontend/README.md`, `backend/README.md`
   - `START_HERE.md`, `plan.md`, `KNOWLEDGE_GRAPH.md`, `docs/adr/`, `SKILL.md`, `AGENTS.md`
4. **Single Lint Pass:** Once all Markdown files are updated, run `pnpm run lint:md` **once** at the end. Fix any reported formatting issues in a single pass (using targeted `<!-- markdownlint-disable -->` for valid ASCII trees or wide tables), then re-run `pnpm run lint:md` to verify a clean pass. Skip this step if the sub-project has no `lint:md` script.
5. **Final Summary:** Output a brief list of modified files and explicitly note whether any ADRs were created, updated, or skipped (with a 1-line reason).
