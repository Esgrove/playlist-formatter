# Playlist Tool

Helper tool for formatting DJ playlists exported from different DJ software.

Originally created for my own and fellow Bassoradio DJs use back when I was doing a radio show at Bassoradio.
It is a Rust CLI, `playfmt`, which supports:

- CSV and TXT playlists exported from Serato DJ Pro
- TXT playlists exported from Rekordbox

> **Note**: Expects Finnish time and date formatting and might not work fully in case timestamps are in a different format

## Usage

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

**Note:** Cargo will put the binary under `$HOME/.cargo/bin` by default,
which needs to be added to PATH so the binaries installed through Cargo will be found.

## Format Rust code

Using [rustfmt](https://github.com/rust-lang/rustfmt)

```shell
cargo fmt
```

## Lint Rust code

Using [Clippy](https://github.com/rust-lang/rust-clippy)

```shell
cargo clippy
cargo clippy --fix
```

## Update Rust dependencies

```shell
cargo update
```

## TODO

- Add unit tests
