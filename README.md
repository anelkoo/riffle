# Riffle

Unofficial music client for Spotify in Rust, with a terminal UI and a desktop app. Not affiliated with Spotify.

Riffle browses your library and remote-controls a Spotify app that is already open (desktop, phone or web player). Playback control needs Premium.

Status: early setup. See [PLAN.md](PLAN.md) for the roadmap.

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
