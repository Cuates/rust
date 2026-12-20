# Batched Documentation & AI Context Sync

Audit and update project Markdown files in controlled batches to reflect the current state of the codebase. Use `package.json`, `frontend/package.json`, `backend/Cargo.toml`, `backend/Cargo.lock`, and `backend/tauri.conf.json` as the absolute source of truth.

## Recent Changes to Document
$ARGUMENTS

## Phase 1: Session Analysis & ADR Audit
Before modifying any files, output an **ADR Assessment** stating:
1. Whether any new architectural decisions require drafting a new ADR in `docs/adr/`.
2. Whether any existing ADRs need modification.
3. A brief summary of the features you intend to document.
4. **Approval Pause:** Wait for explicit approval before updating `task.md`.

## Phase 2: Task Management (Upon Approval)
Append all four batches below to `task.md` under `## Documentation & Sync`, initialized as `- [ ]` (including specific ADRs identified in Phase 1 under Batch 4). Wait for the command to proceed with Batch 1.

## Phase 3: Strict Batched Execution
Follow the **Strict Execution Protocol** in `CLAUDE.md`, plus:
- **Batch Delivery:** Execute strictly one batch at a time and wait for explicit permission before starting the next batch.
- **Markdown Linting:** After each batch, run `pnpm run lint:md` (or `pnpm exec markdownlint "**/*.md"`). Fix errors immediately, or use targeted `<!-- markdownlint-disable -->` comments for valid ASCII trees/tables.

### Batches
- **Batch 1 (Project History & Architecture):** `CHANGELOG.md`, `docs/architecture.md` (update ASCII directory tree and architectural explanations).
- **Batch 2 (Technical Documentation):** `docs/scaffolding.md`, `docs/distribution.md`, `docs/troubleshooting.md`.
- **Batch 3 (Standard READMEs):** `README.md`, `frontend/README.md`, `backend/README.md`.
- **Batch 4 (AI Context Files & ADRs):** `START_HERE.md`, `plan.md`, `KNOWLEDGE_GRAPH.md`, `docs/adr/`, `SKILL.md`, `AGENTS.md`.