---
name: plan-workflow
description: Create or adjust implementation plans following playlist-formatter scope, commit, testing, coding guideline, and verification standards. Use whenever Plan Mode is active or when creating, updating, or refining an implementation plan.
argument-hint: "[goal or plan to adjust]"
---

# Plan implementation work

Apply these standards whenever Plan Mode is active, when authoring a new implementation plan,
or when adjusting an existing plan.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as the goal, scope, or plan to adjust.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.

## Creating or adjusting a plan

- When creating a new plan, structure every task, test, commit, and verification step around the rules below.
- When adjusting an existing plan, preserve the requested scope and technical direction
  while adding any missing scope, commit, regression test, coding guideline, or verification steps.
- Keep plans proportional to the task complexity without omitting the required testing, commit, or verification steps.

## Scope

- Plan for the full scope the user asked for.
  Do not infer a narrower scope from the open file, the current directory, or the most recent discussion.
- The Rust CLI is the maintained version.
  Change the legacy Python app only when the request names it.
- Read the agent instructions of every touched project before planning its changes:
  root `AGENTS.md`.

## Task and commit structure

- Structure each subitem or task as one or more logical, self-contained commits.
- Follow `.agents/rules/commit-messages.md` and `.agents/commands/commit.md` for commit splitting and message format.
- Use the area prefix when appropriate,
  such as `cli:`, `serato:`, `rekordbox:`, `python:`, `docs:`, `ci:`, and `build:`,
  and never use `feat:` or `chore:`.
- Include a concise commit body explaining what changed and why.
- Stage with explicit paths, and do not amend existing commits or push changes unless explicitly asked.

## Bugfix and shortcoming tests

- Whenever a task fixes an identified bug, issue, or shortcoming,
  plan test cases that reproduce the issue before implementing the fix.
- Confirm those tests fail against the existing behavior,
  then verify they pass after the fix to demonstrate the resolution and prevent future regressions.
- Follow the testing conventions in `AGENTS.md` and `.agents/rules/code-organization.md`,
  with Rust unit tests next to the code and integration tests with fixtures in `tests/`.
- Do not plan implementation-specific expected values or widened tolerances to make divergent results pass.
  When a fix changes fixtures or expected output, regenerate only the affected entries.

## Per-task lightweight verification

- Require lightweight, targeted checks and tests for each task and commit
  rather than deferring all validation to the end.
- Prefer fast scoped checks for the affected area, such as
  `cargo clippy --all-targets -- -Dwarnings`, `cargo test <filter>`, or `prek run --files <paths>`.
- Require running the repository pre-commit hooks (`prek`, configured in `.pre-commit-config.yaml`) for each commit.

## Coding guidelines

Plan for the repository's organization, style, and documentation conventions from the start
rather than deferring cleanup to the end:

- **Structure and boundaries**: reusable logic in the library modules and a thin binary,
  narrow visibility, and the Rust item order in `.agents/rules/code-organization.md`.
- **Style and APIs**: clean under clippy `pedantic` and `nursery`, no `unwrap` outside tests,
  `anyhow` errors, and clap derive arguments.
- **Docs, comments, and config**: current-state comments, semantic line breaks,
  and the README updated when CLI options or supported formats change.
- **Guideline check for larger edits**: when a task adds modules, changes public APIs, or refactors existing code,
  include a lightweight guideline pass over the changed files matching `.agents/commands/guidelines-review.md`,
  using `AGENTS.md`, `.agents/rules/code-organization.md`, and `.agents/rules/comments.md` as authority.

## Final full verification

- Always include a final task after all implementation items are complete to run the full applicable checks,
  tests, builds, and lints, following `.agents/commands/all-checks.md`.
- Require fixing any findings, warnings, formatting issues, or test failures surfaced by the full run before finishing.

## Plan checklist

Before presenting or updating a plan, verify that it covers:

- [ ] The full requested scope, with shared tests for shared behavior
- [ ] Each subitem or task maps to one or more logical commits with area prefixes and a concise commit body
- [ ] Every bugfix or shortcoming task writes reproducing tests first, then verifies the fix and prevents regression
- [ ] Each task includes targeted lightweight checks, tests, and pre-commit hooks
- [ ] Implementation tasks explicitly adhere to repository coding and documentation guidelines
- [ ] A final task runs the full applicable checks, tests, builds, and lints and fixes any findings or errors
