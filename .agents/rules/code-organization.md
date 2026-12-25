---
description: Code organization, module boundaries, and file structure for playlist-formatter
trigger: glob
globs: crates/**, fuzz/**, *.sh
paths:
  - "crates/**"
  - "fuzz/**"
  - "*.sh"
alwaysApply: false
---

# Code organization

These rules apply to first-party Rust sources and shell scripts in playlist-formatter.

## Workspace and crate boundaries

- `crates/core`, the `playlist-formatter` package with the `playlist_formatter` library,
  holds the playlist model and logic:
  `playlist.rs` the playlist, `read.rs`, `write.rs`, and `text.rs` reading, saving, and formatting it,
  `document.rs` editing it with undo and redo,
  `serato.rs`, `rekordbox.rs`, and `formatted.rs` the input formats,
  `track.rs` the track model, `types.rs` the format enums, and `utils.rs` shared helpers.
- `crates/cli` holds the `playfmt` binary, with its arguments in `cli.rs`.
  Keep it focused on arguments, logging, and calling the library.
  Reusable helpers belong in the library, never inside a binary.
- `crates/gui` holds the desktop app, with the main view in `app/`.
  It draws the state of the library's `PlaylistDocument` and calls it for every edit,
  so the playlist rules stay in the library and work without a window.
- The root `Cargo.toml` is a virtual workspace that holds the shared package metadata, dependency versions,
  lints, and profiles. Every crate uses `workspace = true` for these.
- The `fuzz/` crate is a separate nightly workspace with its own `Cargo.lock`.

## Rust declaration order and modules

Keep `use` imports at the top of each file or module, never inside functions.
Place platform- or config-gated imports at file scope behind the same `#[cfg]` gate as the code that uses them.
Order items within a Rust file or module as follows:

1. Module-level constants and statics.
2. Structs (public before private).
3. Enums (public before private).
4. Trait implementations and inherent `impl` blocks, in the order their types are defined.
5. Public functions.
6. Private functions.
7. The `#[cfg(test)]` module.

Within an inherent `impl` block, put associated constants and types first, then constructors and factories:
`new`, `new_*`, `default`, `from_*`, associated functions whose return type holds `Self`,
such as `Self`, `Result<Self>`, or `Option<Self>`,
and builder-style `with_*` methods that return `Self`, also inside a `Result`.
Order the remaining methods by visibility first, then by receiver:

1. Public instance methods.
2. Public associated functions (no `self` receiver).
3. Private instance methods.
4. Private associated functions.

The order details that the lists leave open:

- Any `pub` visibility, including `pub(crate)` and `pub(super)`, counts as public.
- `use` and `mod` items stay at the top, before the constants.
- Traits and type aliases sort with the structs.
- Impl blocks for types defined elsewhere follow the impl blocks of the file's own types.
- Item-level macro calls that close a file, such as `proptest!`, go after the private functions.
- Every other macro call, such as `include!`, keeps its place,
  and the items before and after it are ordered separately.
- A `macro_rules!` definition stays directly after the item it follows.
- Items behind different `#[cfg]` gates keep their relative order within the same position.
- Trait implementation members are not reordered.
- Everything from the first `#[cfg(test)]` module onward is left as written.

`rsorder` reports items that break this order, and `rsorder --fix` moves them into place.
Declaration sorting is subordinate to correctness and lifetime or initialization dependencies.

- Keep visibility as narrow as possible.
  A helper that only crosses into a sibling module of the same parent is `pub(super)`, not `pub`.
- Prefer small structs with descriptive named fields over tuples in struct fields, return types,
  parameters, and collections, unless the tuple is genuinely trivial or immediately obvious
  (such as a `(start, end)` range or a standard `(key, value)` pair).
  Name a struct for the result of a function that returns several values of the same type.
- Use descriptive names and full names over abbreviations, such as `directories` instead of `dirs`,
  and no single character variables.
- Use named constants instead of repeated or unexplained magic literals.
- Avoid shadowing variables in a way that hides meaning. Rename instead of suppressing the warning.

## Errors and lints

- Use `anyhow` with `Result<T>` and add context to errors.
- Do not use `unwrap` in non-test code. `unwrap_used` is denied, and `clippy.toml` allows it in tests.
- Keep the code clean under clippy `pedantic` and `nursery`. `unsafe_code` is forbidden.
- Give every `#[allow]` or `#[expect]` a `reason = "..."` and prefer `#[expect]` for intentional exceptions.
- Use `clap` derive macros, and give every CLI option both a short and a long form.

## Tests

- Keep unit tests next to the code they exercise,
  and integration tests in the `tests/` directory of the crate they test.
  The playlist fixtures are in `crates/core/tests/files/`.
- Name the property test files `tests/<topic>_property_tests.rs` and the CLI test files `tests/<binary>_cli_tests.rs`.
  When a property test finds a failure, add the shrunk input as a regular test with the fix.
- Run the binary in CLI tests with a temporary `HOME` and `USERPROFILE`,
  a temporary `PLAYFMT_CONFIG` file, and `NO_COLOR`,
  so tests never read or write the user's config, Dropbox directory, or shell completion directories.
- Never nest modules inside test modules.
  Every test module is a separate root-level `#[cfg(test)]` module, and none is wrapped in a parent `mod tests`.
- When several files share test helpers, put them in a `#[cfg(test)]` gated module
  such as `test_helpers.rs` declared from the parent module.

## File size and cohesion

- Keep substantial reusable types in cohesive files within their owning domain.
  Small related helper types and enums may remain together without mechanically demanding one type per file.
- Around 1000 lines of non-test code is a signal to inspect whether a file mixes separate concerns,
  not a hard limit or permission for arbitrary splits or tiny single-helper files.
  Going over 1000 lines is fine when most of the file is test code.
  When splitting, split along the concerns the file has grown into, and give each new file its own module docs.
- Avoid very small files. Fold tiny helpers into the closest topic file in the same domain.

## Shell scripts

- Keep scripts in separate files rather than embedding them in configuration files,
  so they can be syntax-highlighted, formatted with `shfmt`, and linted with `shellcheck -x`.
- Source `common.sh` for shared platform detection, logging helpers, and repository paths.
  Use `BASH_PLATFORM` (`mac`, `windows`, or `linux`) from `common.sh` for platform checks
  unless there is a clear reason for something else.
- Never define a `main` function in a shell script.
  Handle command-line arguments only in a dedicated `parse_args` function called at the top level
  before running the script's work.
- Give every option defined by a shell script both a short and a long form, and list both in its help text.
  Use `-h` / `--help` for help and `-d` / `--dryrun` for dry runs.
- Always pass `--locked` to `cargo install`, including in setup instructions and error messages.
