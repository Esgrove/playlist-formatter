# playlist-formatter

The playlist library: reads Serato, Rekordbox, and formatted playlists, edits them with undo,
and writes them as TXT, CSV, or XLSX.

`document::PlaylistDocument` is an open playlist that can be edited, and `playlist::Playlist` is its content.

```shell
cargo nextest run -p playlist-formatter
```
