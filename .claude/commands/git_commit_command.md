# Generate Conventional Commit Message

Use terminal/workspace access to run `git diff` and `git status`. Read/cat the contents of any untracked Rust, TypeScript, or Svelte files so you fully understand the new logic before writing the commit message.

## Requirements
1. **Track & Destroy:** If you create temporary files to inspect large diffs (e.g., `diff_output.txt`), delete them immediately after reading.
2. **Format:** Conventional Commits (`feat:`, `fix:`, `refactor:`, `chore:`, `docs:`).
3. **Scope:** Use only valid monorepo scopes: `(frontend):`, `(backend):`, `(ipc):`, `(config):`, `(root):`, or `(ci):`.
4. **Structure:**
   - **Subject Line:** Strictly under 50 characters, imperative mood (e.g., `Add file selection dialog`).
   - **Body:** Single blank line after the subject, followed by a concise bulleted list explaining *why* changes were made and summarizing core logic (including untracked files, cross-platform path handling, and modified ADRs).
   - **Breaking Changes:** If Tauri IPC signatures, expected TS payloads, or core Rust traits are backwards-incompatible, append a `BREAKING CHANGE:` footer explaining the impact.
5. **Strict Output Restriction:** Output **only** the final commit message inside a single Markdown code block. No conversational filler, greetings, terminal output, or explanations.