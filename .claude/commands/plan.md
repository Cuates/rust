# Implementation Plan

Design a step-by-step implementation plan for the active Tauri 2.0 / Svelte 5 sub-project.

## Input
$ARGUMENTS

## Phase 1: Analysis & Plan (Pause for Approval)
1. **Scope / Reconciliation:**
   - If external AI proposals are included above, reconcile each unique point as `[ACCEPTED]`, `[MODIFIED]`, or `[REJECTED]` with a 1-sentence justification.
   - Otherwise, inspect the relevant files in the active sub-project and list the affected files, Tauri IPC commands, Svelte 5 components, and configs.
2. **Gap & Risk Check:** Flag any Tauri security, IPC serialization, Svelte 5 reactivity, cross-platform path, `pnpm` workspace, or Rust error-handling risks. Verify all planned UI changes use Lucide (`https://lucide.dev`) SVG icons, contain zero emojis, and preserve existing brand logo SVGs.
3. **Structured Plan:** Group steps by domain (Workspace/Config, Frontend, Backend/IPC, CI/CD in `../.github/workflows/`).
4. **Pause:** Do not edit files yet. Wait for explicit approval.

## Phase 2: Autonomous Execution (Upon Approval)
1. Create `implementation_plan.md` and `task.md` (3-state checklist ending with a **Cleanup** domain).
2. Execute all tasks continuously, updating `task.md` on disk (`- [ ]` → `- [>]` → `- [x]`) and following the global protocols in `CLAUDE.md`.
