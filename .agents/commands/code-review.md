---
name: code-review
description: Review playlist-formatter correctness, safety, architecture, and tests, optionally limited to a subproject.
argument-hint: "[all|rust|python] [changes|base=<ref>] [focus]"
---

# Review the project

Perform an evidence-based code review.
Do not modify code unless the user explicitly requests fixes.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as scope, review target, and focus.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.

## Select scope and target

Default to reviewing the current first-party code across the whole repository, not just the latest diff.
Do not infer a narrower scope from an open file, current directory, or recent conversation about one area.
Accept these scope selectors, case-insensitively:

- `all`, or no selector: the entire repository.
- `rust`: the maintained `playfmt` CLI and library in `src/`, the integration tests and fixtures in `tests/`,
  `Cargo.toml`, `Cargo.lock`, and the shell scripts.
- `python`: the legacy PyQt6 GUI and CLI in `PlaylistFormatter/`, `playlist_tool.py`, `playlist_tool.bat`,
  `pyproject.toml`, and `poetry.lock`.

Shared support is in scope only where it affects the selected area.
Read callers, consumers, and counterpart implementations as needed to establish behavior,
but do not turn a limited review into an unrelated audit of the rest of the repository.
Exclude generated files, vendored code, and build outputs from routine review,
such as `target/` and the screenshots.
Review generator configuration and dependency manifests when relevant.

An explicit file or directory further narrows the selected scope.
`changes` selects staged, unstaged, and non-ignored untracked changes relative to `HEAD`.
`base=<ref>` selects branch changes from the merge base of that ref and `HEAD`, plus local changes.
Resolve the named ref without changing branches or fetching unless permitted.
If an explicitly requested ref is missing, ask rather than guessing a different comparison.
For either diff mode, read the full affected functions and callers and report issues introduced by the selected changes.
A clean diff is an empty change review, not permission to silently switch to a whole-project audit.
Do not interpolate arbitrary command arguments into shell commands.

## Load project guidance

1. Read root `AGENTS.md`, `README.md`, and record `git status --short`.
2. Read the READMEs, nested `AGENTS.md` files, and rules for the selected scopes:
   - The `README.md` section for the selected version, `pyproject.toml` for Python,
     and `.pre-commit-config.yaml`.
   - Applicable `.agents/rules/` files (`code-organization.md`, `comments.md`).
3. When a skill exists for a framework or domain in the selected scope, load it before judging that code.

Use repository instructions as the authority, not personal style preferences.
A focused style-and-organization cleanup belongs in `.agents/commands/guidelines-review.md`.
Do not invoke specialized Bugbot or security-review agents unless the user explicitly requests that kind of review.

## Review workflow

1. State the interpreted scope, target, and any requested focus before investigating.
   Map the selected domains and their tests so a default whole-project review does not become a diff-only review.
2. Inspect implementation, call sites, ownership, invariants, error paths, and the tests that establish the contract.
   Prioritize risky boundaries over mechanically reading repetitive or generated code.
3. Where useful, split independent domains among read-only reviewers with explicit scope and shared contracts.
   Reconcile findings centrally.
   Do not duplicate reports or let reviewers edit the working tree.
4. Validate each candidate finding against the actual API, platform behavior, and existing tests.
   Look for a concrete triggering input or sequence, then trace it to an observable failure.
   Run a focused existing test or a safe scratch reproduction where practical.
   Distinguish confirmed defects from hypotheses.
   Drop speculative findings instead of padding the report.
5. Run only checks needed to substantiate findings, using non-autofixing modes and isolated test runners.
   Read `.agents/commands/all-checks.md` for verification commands, but do not run the complete suite by default.
   Missing tools or unavailable platform coverage must be reported as limits, not converted into code defects.

### Project-specific checklist

- **Playlist parsing**: Serato CSV and TXT and Rekordbox TXT exports,
  file encodings, header detection, and empty or malformed rows.
- **Dates and play times**: the Finnish date and time formats, `chrono` parsing,
  play time calculation, and playlists that cross midnight.
- **Track formatting**: artist and title cleanup with regexes and `titlecase`, and duplicate handling.
- **Output files**: TXT, CSV, and XLSX writing, output paths, and overwriting only with `--force`.
- **CLI arguments**: clap option conflicts and defaults, log levels, and the README usage kept in sync.
- **Error handling**: no `unwrap` in non-test code, and errors with enough context to find the bad input.
- **Python app**: the GUI and CLI share `PlaylistFormatter/PlaylistFormatter.py`,
  so a parsing fix there affects both.
- **Architecture and guideline violations**:
  report violations when they create a concrete maintenance, safety, or dependency problem.
  Keep cosmetic preferences and broad speculative refactors out of the defect list.

## Report

Put actionable findings first, ordered by severity.
For each finding, give a concise title, repository-relative file and precise line range,
the triggering conditions, the observable consequence, and the evidence or reproduction.
Use priorities consistently: P0 for a release-blocking critical failure, P1 for a high-impact defect,
P2 for a normal defect, and P3 for a low-impact actionable issue.
Do not assign a high priority without explaining the impact and reach.

Then summarize the areas inspected, checks actually run, and remaining coverage gaps or open questions.
If there are no confirmed findings, say so explicitly and still state the review limits.
Do not imply the repository is bug-free, every platform was tested, or the whole scope was reviewed
when only a subset was inspected.
Verify that the review left existing work unchanged.
