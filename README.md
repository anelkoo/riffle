# Riffle

Unofficial music client for Spotify in Rust, with a terminal UI and a desktop app. Not affiliated with Spotify.

Riffle browses your library and remote-controls a Spotify app that is already open (desktop, phone or web player). Playback control needs Premium.

Status: early setup. See [PLAN.md](PLAN.md) for the roadmap.

## Desktop app (GUI)

```
cd gui
npm install
npm run tauri dev      # run
npm run tauri build    # installer in target/release/bundle
```

It uses the same login and config as the terminal app, so run `riffle-tui setup <client-id>` once first.

Shortcuts: Space play/pause, Ctrl+← / → previous/next, Ctrl+↑ / ↓ volume, s shuffle, r repeat, / or Ctrl+K search, Ctrl+F filter. Drag songs onto a playlist in the sidebar to add them. Riffle also sits in the system tray.

## Build

```
cargo build
cargo run -p riffle-tui
```

## Setup

1. Create an app at developer.spotify.com/dashboard with redirect URI `http://127.0.0.1:8888/callback` and the Web API enabled.
2. Save its client ID (no client secret needed):

```
cargo run -p riffle-tui -- setup <client-id>
cargo run -p riffle-tui                  # opens the app, ? shows the keys
cargo run -p riffle-tui -- playlists
cargo run -p riffle-tui -- search daft punk
```

The first command that needs Spotify opens the browser to log in. The token is cached, so later runs log in by themselves.

## Keys

| Key | Action |
|---|---|
| ↑ ↓ / j k, Tab, ← → | move, switch pane |
| Enter | open playlist / play song |
| Space, n, b | play/pause, next, previous |
| h, l | back / forward 10 s |
| + -, s, r | volume, shuffle, repeat (off, list, song) |
| / | search songs |
| Ctrl+F | filter the open list (Esc clears) |
| o, i | open the song's album, more songs by the artist |
| a, u | add to queue, show queue |
| f | like / unlike |
| p, x, N | add to playlist, remove from playlist, new playlist |
| d | choose device |
| ? , q | help, quit |

Mouse: click to select, click again to play, wheel to scroll, click the progress bar to seek.

If no Spotify app is open, Riffle starts the desktop app minimized in the background.

## Config

`%APPDATA%\riffle\config\config.toml` (Windows) or `~/.config/riffle/config.toml`:

```toml
client_id = "..."
accent = "magenta"   # optional: any color name or "#rrggbb"
```
