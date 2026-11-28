# Playlist Tool

Helper tool for formatting DJ playlists exported from different DJ software.

Originally created for my own and fellow Bassoradio DJs use back when I was doing a radio show at Bassoradio.
It is a Rust CLI, `playfmt`, which supports:

- CSV and TXT playlists exported from Serato DJ Pro
- TXT playlists exported from Rekordbox

> **Note**: Expects Finnish time and date formatting and might not work fully in case timestamps are in a different format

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
- Fix playtime calculations
