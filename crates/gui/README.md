# playlist-formatter-gui

The desktop app for macOS and Windows, built on [gpui-kit](https://github.com/longbridge/gpui-kit).
See the [main README](../../README.md#desktop-app) for what it does.

`PLAYFMT_DATA_DIR` moves its preferences to another directory.
The `snapshot` feature saves an image of the window, see `src/snapshot.rs`.

```shell
cargo run -p playlist-formatter-gui -- playlist.csv
cargo nextest run -p playlist-formatter-gui
```
