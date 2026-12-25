---
name: audit-docs
description: Audit the agent instructions and READMEs for drift from the scripts, workflows, and manifests they describe, without editing.
argument-hint: "[all|<crate>] [focus]"
---

# Audit the documentation for drift

Check that the documentation still describes the repository as it is. Do not edit any file.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as the scope and focus.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.

## Scope

Accept the scope selectors of `.agents/commands/code-review.md`, case-insensitively, defaulting to `all`.
The documents in scope are `AGENTS.md`, `README.md`, `playfmt.toml`, and the commands and rules in `.agents/`.
The sources of truth are the scripts and their `--help` output, `playfmt --help`, the `.github/workflows/` files,
`Cargo.toml`, `fuzz/Cargo.toml`, `xtask.toml`, `.pre-commit-config.yaml`, and the code itself.

## What to check

- **Commands and options**: every command, script option, and example in the documents exists and works as described.
  Compare each documented option with the script's `--help`, and each documented script with the files on disk.
- **Paths and layout**: every file, directory, and module that a document names exists,
  and the layout lists every module that exists.
- **Workflows**: the CI descriptions match the jobs, steps, triggers, path filters, and artifacts of the workflows.
- **Versions and pins**: documented dependency pins and toolchains match the manifests.
  Rolling requirements belong in their configuration, so flag duplicated values in prose.
- **Behavior**: the documented file formats, save directory order, config keys, and defaults match the code and tests.
- **Cross references**: links and anchors resolve.
- **Style**: run `slb` on the documents and report its findings,
  and flag prose that narrates change history instead of describing the current state.

Read the code before reporting a claim as wrong, and quote the document line and the evidence that contradicts it.
Do not run builds, tests, or other commands with side effects. Reading files and `--help` output is enough.

## Report

List the findings by document, most misleading first, each with the line, what is wrong, and the evidence.
Separate stale statements from missing documentation of something that exists.
End with the documents that were checked and found accurate, and anything that could not be verified.
