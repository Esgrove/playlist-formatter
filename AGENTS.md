# Agent instructions

## Project Overview

playlist-formatter formats DJ playlists exported from Serato DJ Pro (CSV and TXT) and Rekordbox (TXT).
The Rust CLI `playfmt` is the maintained version.
It prints the formatted playlist and can write it as TXT, CSV, or XLSX.
It expects Finnish date and time formatting in the exported timestamps.
The original Python version with a PyQt6 GUI and a CLI is kept as a legacy app.

## Layout

- `src/lib.rs`: the library, with the playlist model in `playlist.rs`,
  the input formats in `serato.rs`, `rekordbox.rs`, and `formatted.rs`,
  the track model in `track.rs`, the format enums in `types.rs`, and helpers in `utils.rs`.
- `src/main.rs` and `src/cli.rs`: the `playfmt` binary and its clap arguments.
- `tests/playlist_tests.rs`: integration tests reading the playlist fixtures in `tests/files/`.
- `PlaylistFormatter/` and `playlist_tool.py`: the legacy Python GUI and CLI.
- `build.sh`, `install.sh`, `git-tag-version.sh`, and the shared `common.sh` shell helpers.
- `.github/workflows/rust.yml`: Rust build and tests on Linux, macOS, and Windows,
  plus `cargo fmt --check` and clippy.

## Planning

When Plan Mode is active or when creating or adjusting an implementation plan,
read and follow `.agents/skills/plan-workflow/SKILL.md`.

## Build and Test Commands

After making Rust changes, always run:

```shell
cargo clippy --fix --allow-dirty --all-targets
cargo fmt
cargo clippy --all-targets -- -Dwarnings
cargo test
```

Run the pre-commit hooks with `prek` for changed files.
They run ruff and ty for Python through uv, shfmt and ShellCheck for the shell scripts,
`cargo fmt`, `cargo clippy`, and the generic file checks:

```shell
prek run --files <paths>
```

```shell
# Build the release binary into the repository root
./build.sh

# Install playfmt with cargo install
./install.sh

# Install the Python dependencies with uv (Python 3.11 or newer)
uv sync

# Run the legacy Python GUI, or the CLI when given a playlist file
uv run playlist_tool.py [playlist]

# Format, lint, and type-check the Python code
uv run ruff format
uv run ruff check --fix
uv run ty check
```

## Code Style

- Rust 2024 with `.rustfmt.toml` (`max_width = 120`).
- Clippy `pedantic` and `nursery` warn, `unwrap_used` and `enum_glob_use` are denied,
  and `unsafe_code` is forbidden.
  `clippy.toml` allows `unwrap` in tests.
- Use `anyhow` for errors, `clap` derive macros for arguments,
  `log` with `env_logger` for logging, and `colored` for terminal output.
- Keep playlist logic in the library and the binary focused on arguments and output.
- Python follows the ruff and ty settings in `pyproject.toml` (120 columns).
  Change the legacy Python app only when a task names it.
- Update `README.md` when CLI options or supported formats change.
- Use semantic line breaks in Markdown, comments, and doc comments.

## Agent Commands and Rules

Reusable command prompts live in [`.agents/commands/`](.agents/commands/)
and scoped rules live in [`.agents/rules/`](.agents/rules/).
`.claude/commands`, `.cursor/commands`, and `.opencode/commands` link to `.agents/commands/`.
`.agents/skills/<name>/SKILL.md` links to `.agents/commands/<name>.md` for agents that discover slash commands as skills.
`.claude/rules` links to `.agents/rules/`,
the `.mdc` files in `.cursor/rules/` link to its files because Cursor reads only `.mdc` rules there,
and `opencode.json` loads them as opencode instructions.
`CLAUDE.md` is a symlink to `AGENTS.md`.
Edit only the canonical files in `.agents/` and `AGENTS.md`.

- `/all-checks [scope] [check-only]` runs the applicable verification suite
  and fixes found issues by default. Add `check-only` to report without applying fixes.
- `/code-review [scope] [changes|base=<ref>] [focus]` reviews current project code without editing.
- `/guidelines-review [scope] [changes|path] [check-only]` applies small,
  behavior-preserving organization and style fixes.
- `/plan-workflow [goal or plan to adjust]` creates or adjusts an implementation plan
  with commit, test, guideline, and verification steps.
- `/update-deps [dependency|all] [version] [check-only]` updates dependencies
  and adapts the code to their release notes.
- `/commit` splits completed work into logical commits using
  [`.agents/rules/commit-messages.md`](.agents/rules/commit-messages.md).

Scopes default to `all` and accept `rust` and `python`.
