# Riffle: Plan

An unofficial music client for Spotify, written in Rust. One shared core, two front ends: a terminal UI (TUI) and a desktop app (GUI).

The code is written by Claude; the owner tests and gives feedback. So every phase ends with something you can run and check.

## Decisions

| Topic | Choice | Why |
|---|---|---|
| Spotify data (search, playlists, library) | `rspotify` | Mature wrapper for the official Web API |
| Audio playback | `librespot` | Only way to play audio in your own app. Needs Premium. Unofficial, so it can break when Spotify changes things |
| Async runtime | `tokio` | Both libraries use it |
| TUI | `ratatui` + `crossterm` | Standard, works on Windows |
| GUI | Tauri 2 + Svelte | Web UI is easiest to make look good; Rust stays in `core` |
| Login | OAuth PKCE, token cached locally | No client secret in the repo |

## Layout

```
core/  riffle-core   login, API calls, player, queue, app state
tui/   riffle-tui    terminal front end
gui/   riffle-gui    Tauri desktop app (phase 5)
```

`core` takes commands (`Play`, `Pause`, `Search`, ...) and sends state updates over a `tokio::sync::broadcast` channel. Front ends only send commands and draw state. No Spotify logic in them.

## Phases

### Phase 0: Setup (done)
- Cargo workspace, public repo.

### Phase 1: Login and data (about 1 week)
- Register an app at developer.spotify.com, redirect URI `http://127.0.0.1:8888/callback`.
- PKCE login, token saved in the user config folder, auto refresh.
- Read: profile, playlists, liked songs, albums, artists, search.
- **Check:** `cargo run -p riffle-tui -- playlists` prints your playlists.

### Phase 2: Playback (1 to 2 weeks)
- `librespot` session with the same account.
- Play, pause, next, previous, seek, volume, shuffle, repeat.
- Queue owned by `core`.
- Spotify Connect: Riffle shows up as a device on your phone.
- **Check:** a song plays and you can control it from your phone.

### Phase 3: TUI (2 to 3 weeks)
- Panes: library sidebar, track list, now-playing bar, search popup.
- Keyboard controls, help screen (`?`).
- Album cover as image in terminals that support it.
- **Check:** use it for a day instead of the real app.

### Phase 4: Extras (1 to 2 weeks)
- Lyrics (if a source is available), recently played, top tracks, playlist edit (add, remove, create).
- Media keys and OS notifications.
- Config file (theme, keybinds, audio quality).

### Phase 5: GUI (4 to 8 weeks)
- Tauri app that uses `riffle-core` directly.
- Screens: home, search, library, playlist/album/artist pages, now-playing, queue.
- Light and dark mode.
- **Check:** same features as the TUI.

### Phase 6: Release
- GitHub Actions: build and test on Windows, Linux, macOS.
- Release binaries and installers per tag.

## Not possible

- Offline downloads, Canvas videos, DJ, Jam: DRM or private APIs.
- Free accounts: `librespot` needs Premium.

## Risks

- `librespot` uses an unofficial protocol. Spotify can break it, and use may go against Spotify's terms. Use at your own risk.
- Spotify's dev mode allows only users you add in the dashboard (fine for personal use).
