# Playlist Tool

Helper tool for formatting DJ playlists exported from different DJ software.

Originally created for my own and fellow Bassoradio DJs use back when I was doing a radio show at Bassoradio.
It has a CLI, `playfmt`, and a desktop app for macOS and Windows, which support:

- CSV and TXT playlists exported from Serato DJ Pro
- TXT playlists exported from Rekordbox

CSV files are read as UTF-8, and rows that are not valid UTF-8 as Windows-1252.

Some Serato exports have only the start time of each track.
The play times are then estimated from the start of the next track,
or as 3 minutes for the last track and for a track before a break of over 15 minutes.

> **Note**: Expects Finnish time and date formatting and might not work fully in case timestamps are in a different format

## Desktop app

The app shows a playlist as a table, where the tracks can be edited, reordered, added, and removed.
It has a dark and a light theme, and follows the system by default.

![The app with the dark theme](docs/app-dark.png)

![The app with the light theme](docs/app-light.png)

Open a playlist from the File menu, or drop the file on the window.
Double-click a value to edit it, or press Enter or F2 to edit the selected track.
Drag the number of a track to move it, and right-click a track for more commands.
Click the playlist name to edit the name, date, and total time.
Changing the total time scales the play times to add up to it, for a set whose exact length is known,
such as a radio show of two hours.
The start times stay as they were recorded,
and Recalculate Play Times calculates the play times from them again.
A line between two tracks marks a break in the set, when their start times are over 15 minutes apart.

Saving writes a formatted CSV, which can be opened again.
The app never replaces an original Serato or Rekordbox export, so its first save asks for a new file.
Export writes a copy as text, CSV, or Excel.
The save dialogs start from the `save_dir` and `output_format` of the [config file](#config-file).

On macOS, choosing Quit from the Dock menu and logging out close the app without asking about unsaved changes.

## Command line

```console
$ playfmt -h
DJ playlist formatting utility

Usage: playfmt [OPTIONS] [FILE] [OUTPUT]

Arguments:
  [FILE]    Playlist file to process
  [OUTPUT]  Optional output path to save playlist to

Options:
  -l, --log <LEVEL>           Log level [possible values: trace, debug, info, warn, error]
  -t, --type <OUTPUT_FORMAT>  Output format [possible values: txt, csv, xlsx]
  -d, --default               Use default save directory
  -f, --force                 Overwrite an existing output file
  -b, --basic                 Use basic print formatting style
  -n, --numbered              Use numbered print formatting style
  -q, --quiet                 Don't print playlist
  -s, --save [<OUTPUT_FILE>]  Save formatted playlist to file
      --total <DURATION>      Scale the play times to this total time, such as 2:00:00 or 2h
  -c, --completion <SHELL>    Print the shell completion script, or install it with --install [possible values: bash, elvish, fish, powershell, zsh]
  -I, --install               Install the shell completion script to the shell's completion directory
  -h, --help                  Print help (see more with '--help')
  -V, --version               Print version
```

The playlist is printed as a table by default,
or as plain `artist - title` lines with `--basic` and `--numbered`.
Giving an output path or `--save` saves the formatted playlist as TXT, CSV, or XLSX.
The output format comes from the output file extension,
then from `--type`, and defaults to XLSX.
Without an output path, the file is named after the playlist and saved to the default directory.
`--default` also moves an output file given with a directory to the default directory.

`--total 2h` scales the play times to add up to exactly two hours.
It takes a value such as `2:00:00`, `2h`, or `1h 30min`.

The default directory is the `save_dir` from the config file,
then `~/Dropbox/DJ/PLAYLIST` when it exists,
and otherwise the directory of the input playlist.

### Config file

`playfmt` reads its settings from `~/.config/playfmt.toml`,
or from the file the `PLAYFMT_CONFIG` environment variable names.
See [playfmt.toml](playfmt.toml) for an example.
Command line options take precedence over the config file.

```toml
save_dir = "~/Music/Playlists"
output_format = "csv"
```

### Shell completions

`playfmt --completion <SHELL>` prints the completion script for bash, elvish, fish, PowerShell, or zsh,
and `--install` writes it to the completion directory of that shell instead.
`./install.sh` and `./completions.sh` install the completions for the shells of the platform.

## Build

Using helper script, which will move the release executable to the repo root:

```shell
./build.sh
```

## Install

Install a release binary locally using [cargo install](https://doc.rust-lang.org/cargo/commands/cargo-install.html).

```shell
./install.sh
```

After this you should have `playfmt` available globally.

Build the desktop app for macOS as `target/Playlist Formatter.app`, or install it to `/Applications`:

```shell
./bundle.sh
./bundle.sh --install
```

On Windows, install it with `cargo install`:

```shell
cargo install --locked --path crates/gui
```

`xtask install` installs both the CLI and the app.

**Note:** Cargo will put the binary under `$HOME/.cargo/bin` by default,
which needs to be added to PATH so the binaries installed through Cargo will be found.

## Development

Install the development tools:
the nightly toolchain for fuzzing, cargo-nextest, cargo-llvm-cov, cargo-fuzz, cargo-edit, cargo-deny,
rsorder, slb, and xtask from [cli-tools](https://github.com/Esgrove/cli-tools),
prek, shellcheck, and shfmt, and the prek git hooks:

```shell
./setup-dev.sh
```

### Test

`./test.sh` checks the formatting, the item order, and the prose line breaks, runs clippy,
runs the unit, integration, CLI, property, and doc tests,
and fuzzes each parser for 30 seconds.
It runs the `test` group of [xtask.toml](xtask.toml) when the cli-tools `xtask` runner is installed,
and otherwise runs the same checks with cargo.

```shell
./test.sh
# Skip fuzzing, and run 1000 cases for each property test
./test.sh --no-fuzz --cases 1000
# Or with xtask
xtask
```

### Coverage

Write an HTML coverage report to `target/llvm-cov/html/index.html` with
[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov):

```shell
./test.sh --coverage
# Or directly
cargo llvm-cov nextest --workspace --html --open
```

### Fuzzing

The [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) targets in `fuzz/` parse arbitrary TXT and CSV content,
starting from the playlist fixtures in `crates/core/tests/files/`.
Fuzzing needs the nightly toolchain.

```shell
./fuzz.sh --fuzz-time 60
```

### Dependency audit

[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) checks the licenses, advisories,
and sources of the dependencies against [deny.toml](deny.toml):

```shell
xtask deny
```

### Format and lint

Using [rustfmt](https://github.com/rust-lang/rustfmt) and [Clippy](https://github.com/rust-lang/rust-clippy):

```shell
cargo fmt
cargo clippy --workspace --all-targets -- -Dwarnings
```

`rsorder` keeps the items of the Rust files in the documented order,
and `slb` keeps semantic line breaks in comments and Markdown:

```shell
rsorder --fix .
slb --fix .
```

### Update dependencies

```shell
cargo update
# Or upgrade to new major versions, run the checks, and commit the Cargo files
xtask update -c
```

### Release

Bump the version with `xtask bump -c`,
and create the git version tags with the cli-tools `vtag` binary.
