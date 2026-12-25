---
name: all-checks
description: Run the complete applicable playlist-formatter verification suite, fix issues, and report remaining coverage gaps.
argument-hint: "[all|<crate>] [check-only] [coverage] [additional instructions]"
---

# Run all checks

Run the project's checks, not just a plan or a list of commands.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as the requested scope, mode, and constraints.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.
Default to the whole repository, fixing issues found by the checks and rerunning affected validation.
`check-only` runs non-autofixing checks and reports issues
without editing tracked source, configuration, lockfiles, or test expectations.
Do not use autofixing commands in check-only mode.
`coverage` also writes the test coverage report.
State the selected scope, opt-in tiers, and mode before starting.

## Scope and preparation

Accept these scope selectors, case-insensitively:

- `all`, or no scope: the whole repository.
- A crate directory name under `crates/`, such as `core` or `cli`: that crate with its tests.

Read root `AGENTS.md`, `README.md`, `test.sh`, `fuzz.sh`, `xtask.toml`, `common.sh`, `.github/workflows/rust.yml`,
and the pre-commit configuration before running commands.
The current scripts are authoritative if this checklist becomes stale.

1. Record `git status --short`, the host OS and architecture, and the available toolchain versions
   (`cargo`, `rustc`, the nightly toolchain, `cargo-nextest`, `cargo-llvm-cov`, `cargo-fuzz`, `xtask`,
   `prek`, `shfmt`, and `shellcheck`).
   `./setup-dev.sh --dryrun` lists how to install the missing ones.
   Do not install them without permission.
   Preserve existing work.
   Do not stage, commit, or run destructive Git commands.
   Do not clean build directories unless a check requires it.
   Do not silently install global tools, modify `.env` or local configuration, or alter toolchain defaults.
2. Check prerequisites before expensive builds, such as required submodules, generated inputs, or services.
   Initialize missing submodules or download large objects only when permitted.
3. Make a checklist of every applicable tier below.
   Run independent checks separately so one failure does not hide later checks.
   Do not run competing builds in the same workspace concurrently.
   Preserve exit codes when capturing logs (use `set -o pipefail` when piping).
4. Use isolated test runners and dedicated test targets only.
   Never modify user data, user configuration, local databases, or personal devices from a test run.
5. `./build.sh` moves the release binary to the repository root, and `./install.sh` runs `cargo install`.
   Use neither from a check.
   The `rust-fmt` pre-commit hook runs `cargo fmt`, which rewrites files, so skip it in `check-only` mode.

## Formatting and shared tooling

Run from the repository root, scoped to the selected area:

- **Rust formatting**: `cargo fmt --check` (or `cargo fmt` when fixing).
- **Shell scripts**: `prek run shellcheck --all-files`, and `prek run shfmt --all-files` when fixing
  (`shfmt -d` on the `*.sh` files in `check-only` mode).
- Keep semantic line breaks in touched Markdown, and check `.agents/commands/` and `.agents/rules/` as well.
- Do not use autofixing pre-commit hooks in `check-only` mode.
  In fix mode, run `prek run --all-files` as a final check and review any hook edits before finishing.

## Rust CLI

1. `cargo fmt --check`.
2. `cargo clippy --workspace --all-targets --locked -- -Dwarnings`.
   When fixing, run `cargo clippy --fix --allow-dirty --workspace --all-targets` first.
3. `cargo build --locked --workspace`.
4. `cargo nextest run --locked --workspace --no-fail-fast`,
   then `cargo test --locked --workspace --doc`, since nextest skips doc tests.
   Without cargo-nextest, run `cargo test --locked --workspace --no-fail-fast`.
   This includes the integration, CLI, and property tests of every crate.
5. `./fuzz.sh --fuzz-time 30`, which fuzzes each target in `fuzz/` and skips with a notice
   without nightly or cargo-fuzz.
   Report a skip as blocked.
6. `cargo deny --locked check`, which needs network access for the advisory database.
7. With `coverage`, `cargo llvm-cov nextest --locked --workspace --html`.
   Report the total line coverage and the path of the report, `target/llvm-cov/html/index.html`.

`./test.sh` runs steps 1, 2, 4, and 5 through the xtask `test` group when `xtask` is installed.

CI runs the build and tests on Linux, macOS, and Windows.
Report the platforms that were not checked locally as unavailable.

## Completion and reporting

Wait for every started check and record its exit status.
Keep passing, failing, blocked, skipped, and diagnostic-only outcomes distinct,
including exact commands and working directories.
Report a check that could not run because of a missing tool, service, or platform as blocked, not passed.
Do not claim validation for another OS or architecture than the one actually checked.

Unless `check-only` was requested, diagnose and fix issues found by the checks with minimal scoped changes.
Use applicable formatters where appropriate, and inspect every autofix carefully.
Rerun failed checks and validation affected by the changes until they pass or a concrete blocker remains.
In `check-only` mode, report findings and suggested fixes without applying them.
Never weaken tests, lints, tolerances, expectations, or security checks to obtain a pass.

Finish with a concise summary of failures first, diagnostic and coverage artifact paths,
validation gaps, the host OS and architecture actually checked,
any generated artifacts that were regenerated or replaced,
and a final `git status --short` comparison identifying any unexpected modifications.
