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
use ratatui::widgets::{ListState, TableState};
use riffle_core::Client;
use riffle_core::api::{self, NowPlaying, Track};
use rspotify::model::{PlaylistId, SimplifiedPlaylist};
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

pub enum Msg {
    Input(Event),
    Tick,
    User(String),
    Playlists(Vec<SimplifiedPlaylist>),
    Tracks { source: Source, title: String, tracks: Vec<Track> },
    Now(Option<NowPlaying>),
    Error(String),
    Info(String),
}

/// Where the shown track list came from. Decides how "play" works.
#[derive(Clone)]
pub enum Source {
    Playlist(PlaylistId<'static>),
    Liked,
    Search,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Focus {
    Library,
    Tracks,
}

pub enum Popup {
    None,
    Search(String),
    Help,
}

pub struct App {
    pub user: String,
    pub playlists: Vec<SimplifiedPlaylist>,
    pub library: ListState,
    pub source: Option<Source>,
    pub title: String,
    pub tracks: Vec<Track>,
    pub table: TableState,
    pub now: Option<NowPlaying>,
    pub focus: Focus,
    pub popup: Popup,
    pub status: String,
    pub loading: bool,
    /// Screen areas from the last draw, for mouse clicks.
    pub library_area: Rect,
    pub tracks_area: Rect,
    quit: bool,
}

/// Row 0 of the library list is "Liked Songs", playlists follow.
pub const LIKED_ROW: usize = 0;

impl App {
    fn new() -> Self {
        App {
            user: String::new(),
            playlists: vec![],
            library: ListState::default().with_selected(Some(0)),
            source: None,
            title: "Riffle".into(),
            tracks: vec![],
            table: TableState::default(),
            now: None,
            focus: Focus::Library,
            popup: Popup::None,
            status: "Loading your library...".into(),
            loading: true,
            library_area: Rect::default(),
            tracks_area: Rect::default(),
            quit: false,
        }
    }

    pub fn library_len(&self) -> usize {
        self.playlists.len() + 1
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

pub async fn run(s: Client) -> Result<()> {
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

    spawn(&tx, &s, |s| async move { Ok(Msg::User(api::user_name(&s).await?)) });
    spawn(&tx, &s, |s| async move { Ok(Msg::Playlists(api::playlists(&s).await?)) });
    load_liked(&tx, &s);

    let mut term = ratatui::init();
    execute!(std::io::stdout(), EnableMouseCapture)?;
    let mut app = App::new();
    let mut since_poll = 0u32;

    while !app.quit {
        term.draw(|f| ui::draw(f, &mut app))?;
        let Some(msg) = rx.recv().await else { break };
        match msg {
            Msg::Input(Event::Key(k)) if k.kind == KeyEventKind::Press => on_key(&mut app, k, &tx, &s),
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
            Msg::Tracks { source, title, tracks } => {
                app.status = format!("{} tracks", tracks.len());
                app.source = Some(source);
                app.title = title;
                app.tracks = tracks;
                app.table.select(Some(0));
                app.loading = false;
            }
            Msg::Now(n) => app.now = n,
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
    spawn(tx, s, |s| async move { Ok(Msg::Now(api::now_playing(&s).await?)) });
}

fn load_liked(tx: &UnboundedSender<Msg>, s: &Client) {
    spawn(tx, s, |s| async move {
        let tracks = api::liked_tracks(&s).await?;
        Ok(Msg::Tracks { source: Source::Liked, title: "Liked Songs".into(), tracks })
    });
}

fn open_library_row(app: &mut App, tx: &UnboundedSender<Msg>, s: &Client) {
    let Some(row) = app.library.selected() else { return };
    app.loading = true;
    app.status = "Loading...".into();
    if row == LIKED_ROW {
        load_liked(tx, s);
        return;
    }
    let Some(p) = app.playlists.get(row - 1) else { return };
    let (id, title) = (p.id.clone(), p.name.clone());
    spawn(tx, s, |s| async move {
        let tracks = api::playlist_tracks(&s, id.clone()).await?;
        Ok(Msg::Tracks { source: Source::Playlist(id), title, tracks })
    });
}

fn play_selected(app: &mut App, tx: &UnboundedSender<Msg>, s: &Client) {
    let Some(index) = app.table.selected() else { return };
    let Some(track) = app.tracks.get(index) else { return };
    let name = track.name.clone();
    let uri = track.uri.clone();
    let uris: Vec<String> = app.tracks.iter().map(|t| t.uri.clone()).collect();
    let source = app.source.clone();
    app.status = format!("Playing {name}...");
    spawn(tx, s, move |s| async move {
        match source {
            Some(Source::Playlist(id)) => api::play_in_playlist(&s, id, &uri).await?,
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
    if let Some(n) = app.now.as_mut() {
        // Show the change at once; the next poll corrects it if needed.
        match key {
            ' ' => n.is_playing = !playing,
            '+' | '-' => n.volume = Some((volume + if key == '+' { 10 } else { -10 }).clamp(0, 100) as u32),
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
        Popup::Search(text) => {
            match k.code {
                KeyCode::Esc => app.popup = Popup::None,
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char(c) => text.push(c),
                KeyCode::Enter if !text.trim().is_empty() => {
                    let q = text.trim().to_string();
                    app.popup = Popup::None;
                    app.focus = Focus::Tracks;
                    app.loading = true;
                    app.status = format!("Searching \"{q}\"...");
                    spawn(tx, s, move |s| async move {
                        let tracks = api::search_tracks(&s, &q).await?;
                        Ok(Msg::Tracks { source: Source::Search, title: format!("Search: {q}"), tracks })
                    });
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
        KeyCode::Char('/') => app.popup = Popup::Search(String::new()),
        KeyCode::Tab | KeyCode::BackTab => {
            app.focus = if app.focus == Focus::Library { Focus::Tracks } else { Focus::Library }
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
        KeyCode::Char(c @ (' ' | 'n' | 'b' | '+' | '-' | 's' | 'l' | 'h')) => control(app, tx, s, c),
        KeyCode::Char('=') => control(app, tx, s, '+'),
        _ => {}
    }
}

fn on_mouse(app: &mut App, m: MouseEvent, tx: &UnboundedSender<Msg>, s: &Client) {
    if !matches!(app.popup, Popup::None) {
        return;
    }
    let pos = Position::new(m.column, m.row);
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
            move_sel(app, if m.kind == MouseEventKind::ScrollDown { 3 } else { -3 });
        }
        MouseEventKind::Down(MouseButton::Left) => {
            app.focus = pane;
            // Border is 1 row; the track table also has a header row.
            let (area, header, offset) = match pane {
                Focus::Library => (app.library_area, 1, app.library.offset()),
                Focus::Tracks => (app.tracks_area, 2, app.table.offset()),
            };
            let Some(row) = (m.row as usize).checked_sub(area.y as usize + header) else { return };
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
