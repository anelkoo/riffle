//! App state and event loop. API calls run as background tasks and report
//! back through `Msg`, so the screen never freezes.

use crate::ui;
use anyhow::Result;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;
use ratatui::widgets::{ListState, TableState};
use riffle_core::api::{self, NowPlaying, Track};
use riffle_core::{Client, RepeatState};
use rspotify::model::{AlbumId, PlayContextId, PlaylistId, SimplifiedPlaylist};
use rspotify::prelude::Id;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

pub enum Msg {
    Input(Event),
    Tick,
    User(String),
    Playlists(Vec<SimplifiedPlaylist>),
    Tracks {
        source: Source,
        title: String,
        tracks: Vec<Track>,
    },
    Now(Option<NowPlaying>),
    Queue(Vec<Track>),
    Devices(Vec<rspotify::model::Device>),
    Error(String),
    Info(String),
    /// Reload playlists and the open list after a change.
    Reload,
}

/// Where the shown track list came from. Decides how "play" works.
#[derive(Clone)]
pub enum Source {
    Playlist(PlaylistId<'static>),
    Liked,
    Recent,
    Top,
    Search,
    /// spotify:album:... ; plays in album order.
    Album(String),
}

#[derive(PartialEq, Clone, Copy)]
pub enum Focus {
    Library,
    Tracks,
}

pub enum Popup {
    None,
    /// A one-line text box.
    Input(InputKind, String),
    /// Yes/no question before removing a song from a playlist.
    ConfirmRemove {
        playlist: PlaylistId<'static>,
        uri: String,
        name: String,
    },
    Help,
    Queue(Vec<Track>),
    Pick(Picker),
}

/// A list popup to choose one item (a playlist or a device).
pub struct Picker {
    pub title: String,
    pub kind: PickKind,
    /// (label shown, id used)
    pub items: Vec<(String, String)>,
    pub state: ListState,
}

#[derive(PartialEq, Clone, Copy)]
pub enum InputKind {
    Search,
    Filter,
    NewPlaylist,
}

impl InputKind {
    pub fn title(self) -> &'static str {
        match self {
            InputKind::Search => "Search songs (Enter search, Esc close)",
            InputKind::Filter => "Filter this list (Enter keep, Esc clear)",
            InputKind::NewPlaylist => "Name of the new playlist (Enter create, Esc cancel)",
        }
    }
}

pub enum PickKind {
    /// Add this track URI to the picked playlist.
    AddToPlaylist(String),
    Device,
}

pub struct App {
    pub user: String,
    pub playlists: Vec<SimplifiedPlaylist>,
    pub library: ListState,
    pub source: Option<Source>,
    pub title: String,
    /// Shown songs (filtered); `all_tracks` keeps the full list.
    pub tracks: Vec<Track>,
    pub all_tracks: Vec<Track>,
    pub filter: String,
    pub table: TableState,
    pub now: Option<NowPlaying>,
    pub focus: Focus,
    pub popup: Popup,
    pub status: String,
    pub loading: bool,
    /// Screen areas from the last draw, for mouse clicks.
    pub library_area: Rect,
    pub tracks_area: Rect,
    pub bar_area: Rect,
    quit: bool,
}

/// Fixed rows at the top of the library list; playlists follow.
pub const FIXED_ROWS: [(&str, &str); 3] = [
    ("♥ ", "Liked Songs"),
    ("◷ ", "Recently Played"),
    ("★ ", "Top Tracks"),
];

impl App {
    fn new() -> Self {
        App {
            user: String::new(),
            playlists: vec![],
            library: ListState::default().with_selected(Some(0)),
            source: None,
            title: "Riffle".into(),
            tracks: vec![],
            all_tracks: vec![],
            filter: String::new(),
            table: TableState::default(),
            now: None,
            focus: Focus::Library,
            popup: Popup::None,
            status: "Loading your library...".into(),
            loading: true,
            library_area: Rect::default(),
            tracks_area: Rect::default(),
            bar_area: Rect::default(),
            quit: false,
        }
    }

    pub fn library_len(&self) -> usize {
        self.playlists.len() + FIXED_ROWS.len()
    }

    /// Shows only songs whose title, artist or album contains the filter text.
    fn apply_filter(&mut self) {
        let f = self.filter.to_lowercase();
        self.tracks = self
            .all_tracks
            .iter()
            .filter(|t| {
                f.is_empty()
                    || [&t.name, &t.artists, &t.album]
                        .iter()
                        .any(|x| x.to_lowercase().contains(&f))
            })
            .cloned()
            .collect();
        self.table.select(if self.tracks.is_empty() {
            None
        } else {
            Some(0)
        });
    }
}

/// Runs a Spotify call in the background and sends its result back.
fn spawn<F, Fut>(tx: &UnboundedSender<Msg>, s: &Client, f: F)
where
    F: FnOnce(Client) -> Fut + Send + 'static,
    Fut: Future<Output = Result<Msg>> + Send,
{
    let (tx, s) = (tx.clone(), s.clone());
    tokio::spawn(async move {
        let msg = f(s).await.unwrap_or_else(|e| Msg::Error(friendly(&e)));
        let _ = tx.send(msg);
    });
}

fn friendly(e: &anyhow::Error) -> String {
    let text = format!("{e:#}");
    if text.contains("403") {
        "Spotify refused: playback control needs Spotify Premium".into()
    } else if text.contains("404") {
        "No active Spotify device: open Spotify on this PC or your phone".into()
    } else {
        text
    }
}

pub async fn run(s: Client, accent: Color) -> Result<()> {
    let (tx, mut rx) = unbounded_channel();

    // Keyboard and mouse come from a plain thread, because crossterm's read() blocks.
    let input_tx = tx.clone();
    std::thread::spawn(move || {
        while let Ok(ev) = event::read() {
            if input_tx.send(Msg::Input(ev)).is_err() {
                break;
            }
        }
    });
    let tick_tx = tx.clone();
    tokio::spawn(async move {
        let mut every = tokio::time::interval(Duration::from_secs(1));
        loop {
            every.tick().await;
            if tick_tx.send(Msg::Tick).is_err() {
                break;
            }
        }
    });

    spawn(&tx, &s, |s| async move {
        Ok(Msg::User(api::user_name(&s).await?))
    });
    spawn(&tx, &s, |s| async move {
        Ok(Msg::Playlists(api::playlists(&s).await?))
    });
    load_liked(&tx, &s);

    let mut term = ratatui::init();
    execute!(std::io::stdout(), EnableMouseCapture)?;
    let _ = ui::ACCENT.set(accent);
    let mut app = App::new();
    let mut since_poll = 0u32;

    while !app.quit {
        term.draw(|f| ui::draw(f, &mut app))?;
        let Some(msg) = rx.recv().await else { break };
        match msg {
            Msg::Input(Event::Key(k)) if k.kind == KeyEventKind::Press => {
                on_key(&mut app, k, &tx, &s)
            }
            Msg::Input(Event::Mouse(m)) => on_mouse(&mut app, m, &tx, &s),
            Msg::Input(_) => {}
            Msg::Tick => {
                // Move the progress bar locally, ask Spotify every 3 seconds.
                if let Some(n) = app.now.as_mut().filter(|n| n.is_playing) {
                    n.progress_ms += 1000;
                }
                since_poll += 1;
                if since_poll >= 3 {
                    since_poll = 0;
                    poll_now(&tx, &s);
                }
            }
            Msg::User(u) => app.user = u,
            Msg::Playlists(p) => app.playlists = p,
            Msg::Tracks {
                source,
                title,
                tracks,
            } => {
                app.status = format!("{} songs", tracks.len());
                app.source = Some(source);
                app.title = title;
                app.all_tracks = tracks;
                app.filter.clear();
                app.apply_filter();
                app.loading = false;
            }
            Msg::Reload => {
                spawn(&tx, &s, |s| async move {
                    Ok(Msg::Playlists(api::playlists(&s).await?))
                });
                open_library_row(&mut app, &tx, &s);
            }
            Msg::Now(n) => app.now = n,
            Msg::Queue(q) => app.popup = Popup::Queue(q),
            Msg::Devices(d) => {
                let items: Vec<_> = d
                    .into_iter()
                    .filter_map(|d| {
                        let mark = if d.is_active { "  (active)" } else { "" };
                        Some((format!("{}{mark}", d.name), d.id?))
                    })
                    .collect();
                if items.is_empty() {
                    app.status =
                        "! No Spotify device found: open Spotify on this PC or your phone".into();
                } else {
                    app.popup = Popup::Pick(Picker {
                        title: "Play on device".into(),
                        kind: PickKind::Device,
                        items,
                        state: ListState::default().with_selected(Some(0)),
                    });
                }
            }
            Msg::Error(e) => {
                app.status = format!("! {e}");
                app.loading = false;
            }
            Msg::Info(i) => {
                app.status = i;
                poll_now(&tx, &s);
            }
        }
    }

    execute!(std::io::stdout(), DisableMouseCapture)?;
    ratatui::restore();
    Ok(())
}

fn poll_now(tx: &UnboundedSender<Msg>, s: &Client) {
    spawn(tx, s, |s| async move {
        Ok(Msg::Now(api::now_playing(&s).await?))
    });
}

fn load_liked(tx: &UnboundedSender<Msg>, s: &Client) {
    spawn(tx, s, |s| async move {
        let tracks = api::liked_tracks(&s).await?;
        Ok(Msg::Tracks {
            source: Source::Liked,
            title: "Liked Songs".into(),
            tracks,
        })
    });
}

fn open_library_row(app: &mut App, tx: &UnboundedSender<Msg>, s: &Client) {
    let Some(row) = app.library.selected() else {
        return;
    };
    app.loading = true;
    app.status = "Loading...".into();
    match row {
        0 => return load_liked(tx, s),
        1 => {
            return spawn(tx, s, |s| async move {
                let tracks = api::recently_played(&s).await?;
                Ok(Msg::Tracks {
                    source: Source::Recent,
                    title: "Recently Played".into(),
                    tracks,
                })
            });
        }
        2 => {
            return spawn(tx, s, |s| async move {
                let tracks = api::top_tracks(&s).await?;
                Ok(Msg::Tracks {
                    source: Source::Top,
                    title: "Top Tracks (6 months)".into(),
                    tracks,
                })
            });
        }
        _ => {}
    }
    let Some(p) = app.playlists.get(row - FIXED_ROWS.len()) else {
        return;
    };
    let (id, title) = (p.id.clone(), p.name.clone());
    spawn(tx, s, |s| async move {
        let tracks = api::playlist_tracks(&s, id.clone()).await?;
        Ok(Msg::Tracks {
            source: Source::Playlist(id),
            title,
            tracks,
        })
    });
}

fn play_selected(app: &mut App, tx: &UnboundedSender<Msg>, s: &Client) {
    let Some(index) = app.table.selected() else {
        return;
    };
    let Some(track) = app.tracks.get(index) else {
        return;
    };
    if track.uri.is_empty() {
        app.status = "! This song cannot be played".into();
        return;
    }
    let name = track.name.clone();
    let uri = track.uri.clone();
    let uris: Vec<String> = app.tracks.iter().map(|t| t.uri.clone()).collect();
    let source = app.source.clone();
    app.status = format!("Playing {name}...");
    spawn(tx, s, move |s| async move {
        match source {
            Some(Source::Playlist(id)) => {
                api::play_in_context(&s, PlayContextId::Playlist(id), &uri).await?
            }
            Some(Source::Album(a)) => {
                api::play_in_context(&s, PlayContextId::Album(AlbumId::from_uri(&a)?), &uri).await?
            }
            _ => api::play_tracks(&s, &uris, index).await?,
        }
        Ok(Msg::Info(format!("Playing {name}")))
    });
}

fn control(app: &mut App, tx: &UnboundedSender<Msg>, s: &Client, key: char) {
    let now = app.now.clone();
    let playing = now.as_ref().is_some_and(|n| n.is_playing);
    let volume = now.as_ref().and_then(|n| n.volume).unwrap_or(50) as i32;
    let shuffle = now.as_ref().is_some_and(|n| n.shuffle);
    let progress = now.as_ref().map(|n| n.progress_ms as i64).unwrap_or(0);
    let repeat = now.as_ref().map(|n| n.repeat).unwrap_or(RepeatState::Off);
    if let Some(n) = app.now.as_mut() {
        // Show the change at once; the next poll corrects it if needed.
        match key {
            ' ' => n.is_playing = !playing,
            '+' | '-' => {
                n.volume = Some((volume + if key == '+' { 10 } else { -10 }).clamp(0, 100) as u32)
            }
            's' => n.shuffle = !shuffle,
            _ => {}
        }
    }
    spawn(tx, s, move |s| async move {
        let info = match key {
            ' ' => {
                api::toggle_pause(&s, playing).await?;
                if playing { "Paused" } else { "Playing" }
            }
            'n' => {
                api::next(&s).await?;
                "Next track"
            }
            'b' => {
                api::previous(&s).await?;
                "Previous track"
            }
            '+' | '-' => {
                let v = (volume + if key == '+' { 10 } else { -10 }).clamp(0, 100);
                api::set_volume(&s, v as u8).await?;
                "Volume changed"
            }
            's' => {
                api::set_shuffle(&s, !shuffle).await?;
                if shuffle { "Shuffle off" } else { "Shuffle on" }
            }
            'r' => match api::cycle_repeat(&s, repeat).await? {
                RepeatState::Off => "Repeat off",
                RepeatState::Context => "Repeat list",
                RepeatState::Track => "Repeat this song",
            },
            'l' | 'h' => {
                let ms = (progress + if key == 'l' { 10_000 } else { -10_000 }).max(0);
                api::seek(&s, ms as u32).await?;
                "Seek"
            }
            _ => return Ok(Msg::Tick),
        };
        Ok(Msg::Info(info.into()))
    });
}

/// The song under the cursor in the track table.
fn selected_track(app: &App) -> Option<Track> {
    if app.focus != Focus::Tracks {
        return None;
    }
    app.table
        .selected()
        .and_then(|i| app.tracks.get(i))
        .cloned()
}

/// Runs `f` for the selected song, or tells the user to pick one.
fn with_selected<F, Fut>(app: &mut App, tx: &UnboundedSender<Msg>, s: &Client, f: F)
where
    F: FnOnce(Client, Track) -> Fut + Send + 'static,
    Fut: Future<Output = Result<Msg>> + Send,
{
    match selected_track(app) {
        Some(t) => spawn(tx, s, move |s| f(s, t)),
        None => app.status = "Select a song in the list first".into(),
    }
}

fn move_sel(app: &mut App, delta: i32) {
    let (len, state_sel) = match app.focus {
        Focus::Library => (app.library_len(), app.library.selected()),
        Focus::Tracks => (app.tracks.len(), app.table.selected()),
    };
    if len == 0 {
        return;
    }
    let cur = state_sel.unwrap_or(0) as i32;
    let next = (cur + delta).clamp(0, len as i32 - 1) as usize;
    match app.focus {
        Focus::Library => app.library.select(Some(next)),
        Focus::Tracks => app.table.select(Some(next)),
    }
}

fn on_key(app: &mut App, k: KeyEvent, tx: &UnboundedSender<Msg>, s: &Client) {
    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
        app.quit = true;
        return;
    }
    // Popups take the keys first.
    match &mut app.popup {
        Popup::Help => {
            app.popup = Popup::None;
            return;
        }
        Popup::Input(kind, text) => {
            let kind = *kind;
            match k.code {
                KeyCode::Esc => {
                    if kind == InputKind::Filter {
                        app.filter.clear();
                        app.apply_filter();
                    }
                    app.popup = Popup::None;
                }
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char(c) => text.push(c),
                KeyCode::Enter => {
                    let text = text.trim().to_string();
                    app.popup = Popup::None;
                    submit_input(app, kind, text, tx, s);
                    return;
                }
                _ => {}
            }
            // Filter updates while typing.
            if let Popup::Input(InputKind::Filter, text) = &app.popup {
                app.filter = text.clone();
                app.apply_filter();
            }
            return;
        }
        Popup::ConfirmRemove { .. } => {
            let Popup::ConfirmRemove {
                playlist,
                uri,
                name,
            } = std::mem::replace(&mut app.popup, Popup::None)
            else {
                return;
            };
            if matches!(
                k.code,
                KeyCode::Char('y') | KeyCode::Char('j') | KeyCode::Enter
            ) {
                app.status = format!("Removing {name}...");
                spawn(tx, s, move |s| async move {
                    api::remove_from_playlist(&s, playlist, &uri).await?;
                    Ok(Msg::Reload)
                });
            }
            return;
        }
        Popup::Queue(_) => {
            app.popup = Popup::None;
            return;
        }
        Popup::Pick(p) => {
            let len = p.items.len();
            let sel = p.state.selected().unwrap_or(0);
            match k.code {
                KeyCode::Esc | KeyCode::Char('q') => app.popup = Popup::None,
                KeyCode::Up | KeyCode::Char('k') => p.state.select(Some(sel.saturating_sub(1))),
                KeyCode::Down | KeyCode::Char('j') => p.state.select(Some((sel + 1).min(len - 1))),
                KeyCode::Enter => {
                    let (label, id) = p.items[sel].clone();
                    let Popup::Pick(p) = std::mem::replace(&mut app.popup, Popup::None) else {
                        return;
                    };
                    match p.kind {
                        PickKind::Device => spawn(tx, s, move |s| async move {
                            api::transfer(&s, &id).await?;
                            Ok(Msg::Info(format!("Playing on {label}")))
                        }),
                        PickKind::AddToPlaylist(uri) => spawn(tx, s, move |s| async move {
                            let pid = PlaylistId::from_id(id)?;
                            api::add_to_playlist(&s, pid, &uri).await?;
                            Ok(Msg::Info(format!("Added to {label}")))
                        }),
                    }
                }
                _ => {}
            }
            return;
        }
        Popup::None => {}
    }

    match k.code {
        KeyCode::Char('q') => app.quit = true,
        KeyCode::Char('?') => app.popup = Popup::Help,
        KeyCode::Char('/') => app.popup = Popup::Input(InputKind::Search, String::new()),
        KeyCode::Char('f') if k.modifiers.contains(KeyModifiers::CONTROL) => {
            app.focus = Focus::Tracks;
            app.popup = Popup::Input(InputKind::Filter, app.filter.clone());
        }
        KeyCode::Char('N') => app.popup = Popup::Input(InputKind::NewPlaylist, String::new()),
        KeyCode::Esc if !app.filter.is_empty() => {
            app.filter.clear();
            app.apply_filter();
        }
        KeyCode::Char('o') => {
            let Some(t) = selected_track(app) else { return };
            let Some(album) = t.album_uri.clone() else {
                return;
            };
            app.loading = true;
            spawn(tx, s, move |s| async move {
                let tracks = api::album_tracks(&s, &album, &t.album).await?;
                Ok(Msg::Tracks {
                    source: Source::Album(album),
                    title: format!("Album: {}", t.album),
                    tracks,
                })
            });
        }
        KeyCode::Char('i') => {
            let Some(t) = selected_track(app) else { return };
            let artist = t.artists.split(", ").next().unwrap_or_default().to_string();
            app.loading = true;
            spawn(tx, s, move |s| async move {
                let tracks = api::artist_tracks(&s, &artist).await?;
                Ok(Msg::Tracks {
                    source: Source::Search,
                    title: format!("Artist: {artist}"),
                    tracks,
                })
            });
        }
        KeyCode::Char('x') => {
            let Some(t) = selected_track(app) else { return };
            match &app.source {
                Some(Source::Playlist(pid)) => {
                    app.popup = Popup::ConfirmRemove {
                        playlist: pid.clone(),
                        uri: t.uri,
                        name: t.name,
                    }
                }
                _ => app.status = "Songs can only be removed from a playlist".into(),
            }
        }
        KeyCode::Tab | KeyCode::BackTab => {
            app.focus = if app.focus == Focus::Library {
                Focus::Tracks
            } else {
                Focus::Library
            }
        }
        KeyCode::Left => app.focus = Focus::Library,
        KeyCode::Right => app.focus = Focus::Tracks,
        KeyCode::Up | KeyCode::Char('k') => move_sel(app, -1),
        KeyCode::Down | KeyCode::Char('j') => move_sel(app, 1),
        KeyCode::PageUp => move_sel(app, -15),
        KeyCode::PageDown => move_sel(app, 15),
        KeyCode::Home | KeyCode::Char('g') => move_sel(app, -100_000),
        KeyCode::End | KeyCode::Char('G') => move_sel(app, 100_000),
        KeyCode::Enter => match app.focus {
            Focus::Library => {
                open_library_row(app, tx, s);
                app.focus = Focus::Tracks;
            }
            Focus::Tracks => play_selected(app, tx, s),
        },
        KeyCode::Char(c @ (' ' | 'n' | 'b' | '+' | '-' | 's' | 'r' | 'l' | 'h')) => {
            control(app, tx, s, c)
        }
        KeyCode::Char('=') => control(app, tx, s, '+'),
        KeyCode::Char('a') => with_selected(app, tx, s, |s, t| async move {
            api::add_to_queue(&s, &t.uri).await?;
            Ok(Msg::Info(format!("Added to queue: {}", t.name)))
        }),
        KeyCode::Char('f') => with_selected(app, tx, s, |s, t| async move {
            let liked = api::toggle_like(&s, &t.uri).await?;
            Ok(Msg::Info(format!(
                "{} {}",
                if liked { "Liked" } else { "Removed like:" },
                t.name
            )))
        }),
        KeyCode::Char('u') => {
            app.status = "Loading queue...".into();
            spawn(
                tx,
                s,
                |s| async move { Ok(Msg::Queue(api::queue(&s).await?)) },
            );
        }
        KeyCode::Char('d') => {
            app.status = "Looking for devices...".into();
            spawn(tx, s, |s| async move {
                Ok(Msg::Devices(api::devices(&s).await?))
            });
        }
        KeyCode::Char('p') => {
            let Some(t) = selected_track(app) else { return };
            let items = app
                .playlists
                .iter()
                .map(|p| (p.name.clone(), p.id.id().to_string()))
                .collect();
            app.popup = Popup::Pick(Picker {
                title: format!("Add \"{}\" to playlist", t.name),
                kind: PickKind::AddToPlaylist(t.uri),
                items,
                state: ListState::default().with_selected(Some(0)),
            });
        }
        _ => {}
    }
}

fn submit_input(
    app: &mut App,
    kind: InputKind,
    text: String,
    tx: &UnboundedSender<Msg>,
    s: &Client,
) {
    if text.is_empty() {
        return;
    }
    match kind {
        InputKind::Filter => {
            app.status = format!(
                "{} of {} songs (Esc clears filter)",
                app.tracks.len(),
                app.all_tracks.len()
            )
        }
        InputKind::Search => {
            app.focus = Focus::Tracks;
            app.loading = true;
            app.status = format!("Searching \"{text}\"...");
            spawn(tx, s, move |s| async move {
                let tracks = api::search_tracks(&s, &text).await?;
                Ok(Msg::Tracks {
                    source: Source::Search,
                    title: format!("Search: {text}"),
                    tracks,
                })
            });
        }
        InputKind::NewPlaylist => spawn(tx, s, move |s| async move {
            api::create_playlist(&s, &text).await?;
            let playlists = api::playlists(&s).await?;
            Ok(Msg::Playlists(playlists))
        }),
    }
}

fn on_mouse(app: &mut App, m: MouseEvent, tx: &UnboundedSender<Msg>, s: &Client) {
    if !matches!(app.popup, Popup::None) {
        return;
    }
    let pos = Position::new(m.column, m.row);
    if m.kind == MouseEventKind::Down(MouseButton::Left) && app.bar_area.contains(pos) {
        let dur = app
            .now
            .as_ref()
            .and_then(|n| n.track.as_ref())
            .map(|t| t.duration_ms)
            .unwrap_or(0);
        let ratio = (m.column - app.bar_area.x) as f64 / app.bar_area.width.max(1) as f64;
        let ms = (dur as f64 * ratio) as u32;
        if let Some(n) = app.now.as_mut() {
            n.progress_ms = ms;
        }
        spawn(tx, s, move |s| async move {
            api::seek(&s, ms).await?;
            Ok(Msg::Info("Seek".into()))
        });
        return;
    }
    let pane = if app.library_area.contains(pos) {
        Focus::Library
    } else if app.tracks_area.contains(pos) {
        Focus::Tracks
    } else {
        return;
    };
    match m.kind {
        MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
            app.focus = pane;
            move_sel(
                app,
                if m.kind == MouseEventKind::ScrollDown {
                    3
                } else {
                    -3
                },
            );
        }
        MouseEventKind::Down(MouseButton::Left) => {
            app.focus = pane;
            // Border is 1 row; the track table also has a header row.
            let (area, header, offset) = match pane {
                Focus::Library => (app.library_area, 1, app.library.offset()),
                Focus::Tracks => (app.tracks_area, 2, app.table.offset()),
            };
            let Some(row) = (m.row as usize).checked_sub(area.y as usize + header) else {
                return;
            };
            let index = offset + row;
            let clicked_same = match pane {
                Focus::Library => app.library.selected() == Some(index),
                Focus::Tracks => app.table.selected() == Some(index),
            };
            match pane {
                Focus::Library if index < app.library_len() => {
                    app.library.select(Some(index));
                    open_library_row(app, tx, s);
                }
                Focus::Tracks if index < app.tracks.len() => {
                    app.table.select(Some(index));
                    // Click once to select, click again to play.
                    if clicked_same {
                        play_selected(app, tx, s);
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}
