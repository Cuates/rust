# Synthesize Implementation Plan

Critically evaluate the proposed implementation strategies provided below (from one or more AI assistants) and synthesize a comprehensive, step-by-step implementation plan tailored to our active Tauri 2.0 / Svelte 5 sub-project.

## Input(s)
$ARGUMENTS

## Phase 1: Analysis & Alignment
Structure your response **exactly** as follows:

1. **Input Reconciliation Log:** Extract every unique recommendation from the provided inputs. List them bullet by bullet. Next to each, explicitly mark it as `[ACCEPTED]`, `[MODIFIED]`, or `[REJECTED]`, along with a 1-sentence technical justification.
2. **Critical Peer Review & Gap Analysis:** Flag any accepted/modified points that conflict with standard Tauri security paradigms, Svelte 5 state management, or rely on OS-specific behavior. Identify missing steps (e.g., frontend-to-backend IPC command bindings, cross-platform path normalization, `pnpm` workspace sync issues, or Rust error handling) and add them to the plan.
3. **The Structured Plan:** Organize the final implementation plan by logical domains (e.g., Workspace Configuration, Svelte 5 Frontend UI, Tauri IPC & Core Rust Logic, Cross-Platform CI/CD). Ensure CI/CD steps explicitly reference the app's workflow files in `../.github/workflows/` (at the `rust/` root).
4. **Approval Pause:** Do not write code or create files yet. Wait for explicit approval.

## Phase 2: Task Management (Upon Approval)
Once approved, your first execution step is to generate `implementation_plan.md` and `task.md` in the active sub-project root using the 3-state tracking system defined in `CLAUDE.md` (including the final **Cleanup** domain). Wait for the command to proceed with the first task before writing application code.

## Phase 3: Execution
Follow the **Strict Execution Protocol** in `CLAUDE.md`.