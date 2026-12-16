# Riffle: Plan

> **Update 2026-12-16:** Own audio playback with `librespot` does not work for this account. Spotify blocks audio keys for librespot on newer accounts (`error audio key 0 1`, see librespot issue #1649; no fix known). Riffle now **remote-controls the official Spotify app** (desktop, phone or web player) through the Web API instead. Phase 2 below is replaced by that; Spotify must be open somewhere, and control needs Premium.

An unofficial music client for Spotify, written in Rust. One shared core, two front ends: a terminal UI (TUI) and a desktop app (GUI).

Claude writes the code. The owner runs it, tests it and gives feedback. Every phase ends with a check you can do yourself in a few minutes.

---

## 1. Decisions

| Topic | Choice | Why |
|---|---|---|
| Spotify data (search, playlists, library) | `rspotify` | Mature wrapper for the official Web API |
| Audio playback | `librespot` (`librespot-core`, `-playback`, `-connect`, `-metadata`) | Only way to play audio in your own app. Needs Premium. Unofficial |
| Audio output | `librespot` with the `rodio` backend | Works on Windows, Linux and macOS without extra installs |
| Async runtime | `tokio` | Both Spotify libraries use it |
| Errors | `anyhow` in apps, `thiserror` in `core` | Clear error types where they matter, short code elsewhere |
| Logging | `tracing` + `tracing-subscriber`, log file in the cache folder | The TUI owns the screen, so logs go to a file |
| Config | `serde` + `toml`, folders from `directories` | One readable file per user |
| Secrets | `keyring` for the refresh token | Token not stored as plain text |
| TUI | `ratatui` + `crossterm`, `ratatui-image` for covers | Standard, works on Windows Terminal |
| GUI | Tauri 2 + Svelte 5 + TypeScript | Web UI is the easiest to make look good; all logic stays in `core` |
| Login | OAuth 2 Authorization Code with PKCE | No client secret needed, safe to ship |
| CI | GitHub Actions | Free for public repos |

## 2. Layout

```
riffle/
├── Cargo.toml              workspace
├── core/                   riffle-core (library)
│   └── src/
│       ├── lib.rs          public API: Core::start(), Command, Event, State
│       ├── config.rs       load/save config.toml
│       ├── auth.rs         PKCE login, token cache, refresh
│       ├── api.rs          rspotify calls, paging, rate-limit retry
│       ├── cache.rs        in-memory + disk cache for playlists and covers
│       ├── player.rs       librespot session, player, volume, events
│       ├── connect.rs      Spotify Connect device (Spirc)
│       ├── queue.rs        queue, shuffle, repeat
│       ├── state.rs        AppState: what the UI draws
│       └── error.rs        error types
├── tui/                    riffle-tui (binary)
│   └── src/
│       ├── main.rs         terminal setup, event loop
│       ├── app.rs          UI state: focus, selection, popups
│       ├── keys.rs         keybinds (from config)
│       ├── ui/             one file per pane
│       └── cli.rs          subcommands without UI (playlists, play, pause)
└── gui/                    riffle-gui (Tauri app, phase 5)
    ├── src-tauri/          Rust side: wraps riffle-core as Tauri commands
    └── src/                Svelte front end
```

## 3. How the core works

```
 TUI / GUI  ──Command──▶  Core task  ──Event──▶  TUI / GUI
                           │      │
                       rspotify  librespot
```

- `Core::start(config) -> (CommandSender, EventReceiver)`
- `Command` (mpsc): `Play { context, offset }`, `Pause`, `Resume`, `Next`, `Prev`, `Seek(ms)`, `Volume(u8)`, `Shuffle(bool)`, `Repeat(Mode)`, `Enqueue(TrackId)`, `Search(String)`, `LoadPlaylist(Id)`, `LoadLibrary`, `Like(Id)`, `Quit`
- `Event` (broadcast): `StateChanged(Arc<AppState>)`, `SearchResults(..)`, `PlaylistLoaded(..)`, `Error(String)`, `LoginRequired(url)`
- `AppState`: user, current track, position, playing flag, volume, shuffle, repeat, queue, device list
- The UI never calls Spotify itself. That means the TUI and GUI behave the same, and `core` can be tested alone.

## 4. Phases

Each task is one commit (or a small PR). Times assume evenings and weekends.

### Phase 0: Setup (done)
- [x] Cargo workspace, public repo, plan.

### Phase 1: Login and data (about 1 week)
Owner first: create an app at developer.spotify.com, redirect URI `http://127.0.0.1:8888/callback`, send the Client ID.

1. `config.rs`: `config.toml` in the user config folder, holds `client_id`.
2. `auth.rs`: PKCE login. Open the browser, small local server on port 8888 catches the code, swap it for tokens.
3. Save the refresh token in the OS keyring. Refresh before it runs out.
4. Scopes: `user-read-private`, `user-library-read`, `user-library-modify`, `playlist-read-private`, `playlist-modify-private`, `playlist-modify-public`, `user-read-playback-state`, `user-modify-playback-state`, `user-read-recently-played`, `user-top-read`, `streaming`.
5. `api.rs`: profile, all playlists (with paging), playlist tracks, liked songs, saved albums, followed artists, search (tracks, albums, artists, playlists).
6. Retry on HTTP 429 using the `Retry-After` header.
7. CLI: `riffle-tui login`, `riffle-tui playlists`, `riffle-tui search <text>`.

**Check:** `cargo run -p riffle-tui -- playlists` prints your playlists. Second run needs no new login.

### Phase 2: Playback (1 to 2 weeks)
1. `player.rs`: `librespot` session with the same account (OAuth token from phase 1).
2. Player with `rodio` output, 320 kbps if Premium allows.
3. Map librespot player events to `Event::StateChanged`.
4. `queue.rs`: own queue for play-from-list, plus manual queue, shuffle and repeat (off, all, one).
5. Volume with normalisation on.
6. `connect.rs`: Spotify Connect, so Riffle shows up as a device on phone and PC.
7. CLI: `riffle-tui play <url>`, `pause`, `next`.

**Check:** `riffle-tui play <playlist url>` plays music. You can skip songs from your phone.

### Phase 3: TUI (2 to 3 weeks)
Done 2026-12-16: library, track table, now-playing bar, search, filter (Ctrl+F), album and artist views, help, mouse (select, play, scroll, seek). Album covers as images are not done.

1. Terminal setup and clean restore on crash (panic hook).
2. Layout: sidebar (Home, Search, Liked, Albums, Artists, Playlists), main list, now-playing bar at the bottom.
3. Track list: title, artist, album, length; sort; filter with `/`.
4. Pages for album, artist (top tracks, albums) and playlist.
5. Search popup with live results (debounced, 300 ms).
6. Now-playing bar: progress, time, volume, shuffle/repeat icons.
7. Queue view: show, reorder, remove.
8. Keybinds: Vim-style and arrow keys. Help screen on `?`.
9. Album cover with `ratatui-image` in terminals that support images, text fallback otherwise.
10. Mouse: click and scroll.

**Check:** use it for a full day instead of the real app. Note anything that annoys you.

### Phase 4: Extras (1 to 2 weeks)
Also done: repeat, remove from playlist, new playlist, accent color in config, Spotify desktop app starts in the background when no device is open.
Done 2026-12-16: queue (`a`, `u`), like (`f`), add to playlist (`p`), device picker (`d`), Recently Played, Top Tracks. Media keys and notifications are handled by the Spotify app itself while Riffle remote-controls it.

1. Playlists: create, rename, add and remove tracks.
2. Like and unlike songs and albums.
3. Recently played and top tracks/artists (4 weeks, 6 months, all time).
4. Lyrics: only if a public source works. Otherwise skip.
5. Media keys and OS media controls via `souvlaki` (Windows SMTC, MPRIS on Linux).
6. Desktop notification on track change via `notify-rust`.
7. Themes and keybinds in `config.toml`.
8. Discord Rich Presence (optional).

**Check:** media keys on the keyboard work, and the Windows media overlay shows the song.

### Phase 5: GUI (4 to 8 weeks)
First version done 2026-12-16: Tauri 2 + SvelteKit, sidebar with search and playlists, song table with filter and context menu, player bar with seek and volume, queue, devices, add to playlist, new playlist. Later the same day: drag songs onto playlists, tray icon (play/pause, next, previous, show, quit), light mode following the OS, keyboard shortcuts (Space, Ctrl+←/→, Ctrl+↑/↓, s, r, /, Ctrl+K, Ctrl+F).

1. Tauri 2 app in `gui/`, Svelte 5 + TypeScript + Vite.
2. `src-tauri`: start `riffle-core`, expose each `Command` as a Tauri command, forward `Event`s to the front end.
3. Screens: Home (recent, top), Search, Library, Playlist, Album, Artist, Queue, Settings.
4. Now-playing bar with cover, seek bar, volume.
5. Light and dark mode, follows the OS.
6. Drag and drop tracks into playlists and the queue.
7. Keyboard shortcuts like the TUI.
8. Tray icon with play/pause/next.

**Check:** everything from the TUI works in the GUI.

### Phase 6: Quality and release (1 week, then ongoing)
CI (fmt, clippy, tests on 3 OSes, svelte-check) and release workflow (installers + TUI binaries on tag `v*`) added 2026-12-16. First unit tests in core/tests/model.rs (track mapping, config).

1. Tests: unit tests for `queue.rs`, `config.rs`, paging; API tests with recorded responses (`wiremock`).
2. GitHub Actions: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` on Windows, Linux and macOS.
3. Release workflow on tag `v*`: TUI binaries per OS, GUI installers (`.msi`, `.dmg`, `.AppImage`) via `tauri-action`.
4. README with screenshots and setup guide.

**Check:** push a tag, download the installer from the release page, it runs.

## 5. Timeline

| Phase | Time | Total |
|---|---|---|
| 1 Login and data | 1 week | week 1 |
| 2 Playback | 1 to 2 weeks | week 3 |
| 3 TUI | 2 to 3 weeks | week 6 |
| 4 Extras | 1 to 2 weeks | week 8 |
| 5 GUI | 4 to 8 weeks | week 16 |
| 6 Release | 1 week | week 17 |

## 6. Not possible

- Offline downloads, Canvas videos, DJ, Jam: DRM or private APIs.
- Free accounts: `librespot` needs Premium.
- Video podcasts.

## 7. Risks

| Risk | What happens | What we do |
|---|---|---|
| Spotify changes its protocol | Playback breaks | Pin `librespot`, update when a fix is out |
| Terms of service | `librespot` may go against Spotify's terms; small ban risk | Personal use only, no mass requests |
| Dev mode limit | Only users you add in the dashboard can log in | Fine for personal use |
| Web API rate limits | HTTP 429 | Retry with `Retry-After`, cache results |
| Scope creep | Never done | Finish each phase before starting the next |
