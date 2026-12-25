---
name: update-gpui-kit
description: Update gpui-kit and its gpui pins, then adapt the desktop app to the release notes.
argument-hint: "[version] [check-only]"
---

# Update gpui-kit

Move the desktop app in `crates/gui` to a new gpui-kit release, and adapt the code that its release notes affect.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as the target version and options.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.
A version such as `1.2.0` or `v1.2.0` selects that release. Without one, use the latest release.
`check-only` reports the available update, the breaking changes, and the code they touch, without editing anything.

Use `/update-deps` for every other dependency.
The app supports macOS and Windows, so do not add Linux code paths or features.

## Find the release

1. Read the current version from `gpui-kit` in the root `Cargo.toml`.
2. List the releases with `gh release list -R longbridge/gpui-kit` and pick the target.
   Stop and report if the target is not newer than the current version.
3. Read the full notes of every release
   after the current one up to the target with `gh release view <tag> -R longbridge/gpui-kit`,
   not only the latest, because breaking changes accumulate across skipped releases.
4. Collect the breaking changes, deprecations, renamed or removed APIs, new default features,
   and the `gpui` version that each release moves to.

## Update the pins

1. Set `gpui-kit` in the root `[workspace.dependencies]` to the target as a full `major.minor.patch` version.
2. Set the exact `gpui` and `gpui_platform` pins to the `gpui` version that the target depends on.
   The `Cargo.toml` of the published crate confirms it. Both pins keep their `=` and carry the same version.
3. Run `cargo update -p gpui-kit` to refresh `Cargo.lock`, and list the crates that changed version.

## Adapt the code

1. Build with `cargo check --workspace --all-targets --all-features`,
   and fix each compile error at its cause, following the migration advice in the release notes.
2. Search `crates/gui` for every API that the notes list as changed, because not every break is a compile error.
   These parts depend on how the components behave:
   - `track_table.rs` has its own padding in the cells and headers, and the drop handlers of the rows
   - `track_table/cell_editor.rs` and `menus.rs` replace keys of the text field through key contexts
   - `app/saving.rs` waits for the native dialogs
   - the tests find table cells by the element ids that the table component makes
3. Apply small improvements that the notes make possible, such as a fix that makes a workaround unnecessary.
   List larger ones for the user instead of doing them.
4. Keep `AGENTS.md` and the READMEs accurate, written as current state.

## Verify

1. Run the checks in `.agents/commands/all-checks.md`, and `cargo deny --locked check`.
2. Build with `--features snapshot`, since only that feature uses the `gpui` pins directly,
   and compare images of the window in both themes with the ones in `docs/`.
3. Do not edit expectations to make a test pass.
   Find out whether a failure is a regression or a deliberate upstream change, and report it.

## Report

Do not commit unless the user asks. When committing, follow `.agents/rules/commit-messages.md`.
Summarize the old and new versions, each code change with the release note that required it,
the improvements left for the user to decide, and the verification with anything that could not run.
