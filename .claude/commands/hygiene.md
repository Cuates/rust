# Pre-Commit Hygiene Pipeline

Run the full pre-commit hygiene pipeline for the active sub-project autonomously (no upfront approval needed).

## Execution
Execute each command **one by one** (never chained with `&&`):
1. `pnpm run generate:types`
2. `pnpm run check`
3. `pnpm run check:deadcode`
4. `pnpm run fix` (apply auto-fixes directly)
5. `pnpm run app-info`
6. `pnpm run audit`
7. `pnpm run lint:md`
8. `pnpm run test:coverage`

If a script is not defined in the sub-project's `package.json`, skip it and report it as skipped.

## Guardrails
- Delete any untracked logs or coverage artifacts immediately after evaluating them.
- Pause only if a failure requires non-trivial application code changes outside routine auto-fixes (or if the global Circuit Breaker in `CLAUDE.md` triggers).
