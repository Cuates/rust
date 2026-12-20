# Update End-User Guide (`+page.svelte`)

Update the "How To Use" page located at `frontend/src/routes/guide/+page.svelte` so end-users know how to use the newly implemented features.

## Features to Document
$ARGUMENTS

## Phase 1: Content Strategy & Svelte Component Audit
Before writing any markup, provide:

1. **User-Centric Translation:** Extract every feature from the input and state how you will translate technical terminology into user-facing actions (hiding Rust/IPC details; focusing on UI clicks, file selections, and visual feedback).
2. **Svelte Integration Plan:** Explain how you will weave these instructions into the existing flow of `frontend/src/routes/guide/+page.svelte` rather than appending them to the bottom.
3. **Content Outline:** Draft a brief outline prioritizing clear headings, numbered step-by-step lists, and bold text for UI buttons or menus.
4. **Approval Pause:** Do not modify the file yet. Wait for explicit approval.

## Phase 2: Task Management (Upon Approval)
Append these tasks to `task.md` under `## Documentation: User Guide Update`, initialized as `- [ ]`. Wait for the command to proceed.

## Phase 3: Execution
Follow the **Strict Execution Protocol** in `CLAUDE.md`. Maintain all existing Svelte 5 runes, `<script>` tags, and SCSS styling logic in `frontend/src/routes/guide/+page.svelte`.