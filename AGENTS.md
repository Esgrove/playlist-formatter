# Agent instructions

## Project Overview

playlist-formatter formats DJ playlists exported from Serato DJ Pro (CSV and TXT) and Rekordbox (TXT).
It is a Rust workspace with a core library, the `playfmt` CLI, and a desktop app.
The CLI prints the formatted playlist and can write it as TXT, CSV, or XLSX, and the app views and edits it.
It expects Finnish date and time formatting in the exported timestamps.

## Layout

- `Cargo.toml`: a virtual workspace with the shared package metadata, dependency versions, lints, and profiles.
- `crates/core/`: the `playlist-formatter` package with the `playlist_formatter` library.
  It has the playlist model in `playlist.rs`, file reading in `read.rs`, file writing in `write.rs`,
  text formatting in `text.rs`, editing with undo in `document.rs`,
  the input formats in `serato.rs`, `rekordbox.rs`, and `formatted.rs`,
  the track model in `track.rs`, the format enums in `types.rs`, helpers in `utils.rs`,
  and the user config file in `config.rs`.
    - `tests/playlist_tests.rs`: integration tests parsing playlist content and the fixtures in `tests/files/`.
    - `tests/document_tests.rs`: edits, undo, and saving of a playlist document, with property tests.
    - `tests/playlist_property_tests.rs`: proptest properties for the parsers and duration helpers.
- `crates/cli/`: the `playfmt` binary, with its clap arguments in `cli.rs`.
    - `tests/playfmt_cli_tests.rs`: tests that run the binary with a temporary home directory and config file.
- `crates/gui/`: the `playlist-formatter-gui` desktop app on gpui-kit, for macOS and Windows.
  It has the main view in `app/`, with opening in `files.rs`, saving and the discard questions in `saving.rs`,
  and the name and date form in `details_form.rs`.
  The table of the tracks is in `track_table.rs`, with editing a cell in `track_table/cell_editor.rs`
  and the track commands in `track_table/commands.rs`.
  The actions with their shortcuts and menus are in `menus.rs`, the embedded icons in `assets.rs`,
  the light and dark color palettes in `theme.rs`, and the remembered preferences in `settings.rs`.
  `PLAYFMT_DATA_DIR` moves the preferences to another directory, for trying the app without changing the real ones.
    - `src/app/tests.rs`, `editing_tests.rs`, and `saving_tests.rs`:
      tests that drive the real view in a headless window with clicks and keys, and answer its dialogs.
    - `src/snapshot.rs`: saves an image of the window with the `snapshot` feature,
      for the README images in `docs/` and for checking the layout.
- `assets/`: the fonts that the desktop app embeds, with their licenses,
  and the app icon, whose `icon.icns` and `icon.ico` are made from `icon.svg`, and the `Info.plist` of the macOS app.
- `crates/build-info/`: build script helper that records the version, build time, and git commit for `--version`.
- `fuzz/`: cargo-fuzz targets for the TXT and CSV parsers, in a separate workspace that needs the nightly toolchain.
- `playfmt.toml`: an example user config file.
- `deny.toml`: the accepted licenses and git sources of the dependencies, for `xtask deny`.
- `xtask.toml`: the test, coverage, deny, install, and bump task groups for the cli-tools `xtask` runner.
- `test.sh`, `fuzz.sh`, `setup-dev.sh`, `build.sh`, `install.sh`, `bundle.sh`, `completions.sh`,
  and the shared `common.sh` shell helpers.
  Version tags are created with the cli-tools `vtag` binary.
- `.github/workflows/rust.yml`: Rust build and tests on Linux, macOS, and Windows,
  plus `cargo fmt --check` and clippy on every platform.

## Planning

When Plan Mode is active or when creating or adjusting an implementation plan,
read and follow `.agents/skills/plan-workflow/SKILL.md`.

## Build and Test Commands

After making Rust changes, always run:

```shell
cargo clippy --fix --allow-dirty --workspace --all-targets
cargo fmt
cargo clippy --workspace --all-targets -- -Dwarnings
cargo nextest run --workspace
cargo test --workspace --doc
```

`cargo test` also runs every test when cargo-nextest is not installed.
`./test.sh` runs the formatting, item order, and prose checks, clippy, all tests, and the fuzz targets,
through `xtask` when it is installed.
`./test.sh --coverage` also writes an HTML coverage report with cargo-llvm-cov.

Run the pre-commit hooks with `prek` for changed files.
They run shfmt and ShellCheck for the shell scripts,
`rsorder --fix`, `cargo fmt`, and `cargo clippy` for the Rust code,
`slb --fix` for the prose in comments and Markdown, and the generic file checks:

```shell
prek run --files <paths>
```

```shell
# Install the development tools
./setup-dev.sh

# Check the licenses, advisories, and sources of the dependencies
xtask deny

# Fuzz each parser for the given number of seconds
./fuzz.sh --fuzz-time 30

# Build the release binary into the repository root
./build.sh

# Install playfmt with cargo install, and its shell completions
./install.sh

# Build the macOS app bundle to target/, and with --install copy it to /Applications
./bundle.sh
```

## Code Style

- Rust 2024 with `.rustfmt.toml` (`max_width = 120`).
- Clippy `pedantic` and `nursery` are denied,
  as are `unwrap_used`, `indexing_slicing`, `string_slice`, `panic`, and the other lints in `Cargo.toml`,
  and `unsafe_code` is forbidden.
  `clippy.toml` allows `unwrap`, indexing, and panics in tests.
- Take general path, file, and terminal helpers from `cli-tools-common` instead of writing them here.
- Use `anyhow` for errors, `clap` derive macros for arguments,
  `log` with `env_logger` for logging, and `colored` for terminal output.
- Keep the playlist logic in the core library, the CLI focused on arguments and output,
  and the desktop app on showing the document and passing edits to it.
- Update `README.md` when CLI options or supported formats change.
- Use semantic line breaks in Markdown, comments, and doc comments.

## Git Commands

**NEVER run destructive git commands**, such as `git checkout -- <file>`, `git restore`, `git reset --hard`,
`git clean`, or `git stash drop`.
They can permanently destroy uncommitted work, so ask the user to do it manually if something needs undoing.
Stage with explicit paths, and do not push or amend commits unless asked.

## Agent Commands and Rules

Reusable command prompts live in [`.agents/commands/`](.agents/commands/)
and scoped rules live in [`.agents/rules/`](.agents/rules/).
`.claude/commands`, `.cursor/commands`, and `.opencode/commands` link to `.agents/commands/`.
`.agents/skills/<name>/SKILL.md` links to `.agents/commands/<name>.md` for agents that discover slash commands as skills.
`.claude/skills` links to `.agents/skills/`, and `.claude/rules` links to `.agents/rules/`,
the `.mdc` files in `.cursor/rules/` link to its files because Cursor reads only `.mdc` rules there,
and `opencode.json` loads them as opencode instructions.
`CLAUDE.md` is a symlink to `AGENTS.md`.
Edit only the canonical files in `.agents/` and `AGENTS.md`.

- `/all-checks [scope] [check-only]` runs the applicable verification suite
  and fixes found issues by default. Add `check-only` to report without applying fixes.
- `/code-review [scope] [changes|base=<ref>] [focus]` reviews current project code without editing.
- `/guidelines-review [scope] [changes|path] [check-only]` applies small,
  behavior-preserving organization and style fixes.
- `/plan-workflow [goal or plan to adjust]` creates
  or adjusts an implementation plan with commit, test, guideline, and verification steps.
- `/update-deps [dependency|all] [version] [check-only]` updates dependencies
  and adapts the code to their release notes.
- `/update-gpui-kit [version] [check-only]` moves the desktop app to a new gpui-kit release with its `gpui` pins.
- `/audit-docs [scope] [focus]` audits the documentation for drift from the scripts, workflows, and code,
  without editing.
- `/address-pr-comments [pr] [filter]` validates each review comment against the code
  and fixes the confirmed issues with reproducing tests first, without pushing or replying.
- `/commit` splits completed work into logical commits using
  [`.agents/rules/commit-messages.md`](.agents/rules/commit-messages.md).

Scopes default to `all` and accept a crate directory name under `crates/`, such as `core`.
