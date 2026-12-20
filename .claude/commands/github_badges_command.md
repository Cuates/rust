# Generate README Badges

Generate a contiguous block of Markdown code for a professional badge banner to place directly below the main header in the sub-project's `README.md`.

## Repository Details
$ARGUMENTS
*(Provide GitHub target `username/repo-name` and workflow filename in `../.github/workflows/`)*

## Requirements
- **Style Reference:** Use standard dynamic endpoints (GitHub native badges or Shields.io).
- **Version Badge:** Reflects the current application version.
- **CI/CD Pipeline Badge:** Dynamic badge checking the GitHub Actions workflow status, linking to the relative `.github/workflows/` path at the repository root.
- **Tech Stack Badges:** Static badges for our monorepo stack (e.g., Rust, Tauri, SvelteKit, TypeScript).
- **Output:** Output only the contiguous Markdown badge block—do not rewrite the entire README.