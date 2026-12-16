//! Tauri side of the desktop app: every Spotify action from the web UI
//! comes in as a command and is handled by riffle-core.

use riffle_core::api::{self, NowPlaying, Track};
use riffle_core::{Client, RepeatState, auth, config::Config};
use rspotify::model::{AlbumId, PlayContextId, PlaylistId};
use rspotify::prelude::Id;
use serde::Serialize;
use tauri::{
    Manager,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tokio::sync::OnceCell;

/// Logged-in Spotify client, created on first use.
static CLIENT: OnceCell<Client> = OnceCell::const_new();

/// Errors go to the UI as plain text.
type Res<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    let text = format!("{e:#}");
    if text.contains("403") {
        "Spotify refused: playback control needs Spotify Premium".into()
    } else if text.contains("404") {
        "No active Spotify device: open Spotify on this PC or your phone".into()
    } else {
        text
    }
}

async fn client() -> Res<&'static Client> {
    CLIENT
        .get_or_try_init(|| async {
            let cfg = Config::load()?;
            auth::connect(&cfg).await
        })
        .await
        .map_err(err)
}

#[derive(Serialize)]
struct Playlist {
    id: String,
    name: String,
    total: u32,
    image: Option<String>,
}

#[derive(Serialize)]
struct DeviceInfo {
    id: String,
    name: String,
    active: bool,
}

#[tauri::command]
async fn me() -> Res<String> {
    api::user_name(client().await?).await.map_err(err)
}

#[tauri::command]
async fn playlists() -> Res<Vec<Playlist>> {
    let list = api::playlists(client().await?).await.map_err(err)?;
    Ok(list
        .into_iter()
        .map(|p| Playlist {
            id: p.id.id().to_string(),
            name: p.name,
            total: p.items.total,
            image: p.images.last().map(|i| i.url.clone()),
        })
        .collect())
}

/// Songs of a list. `kind` is liked, recent, top, playlist, album, artist or search.
/// `arg` is the playlist ID, album URI, artist name or search text.
#[tauri::command]
async fn tracks(kind: String, arg: Option<String>, label: Option<String>) -> Res<Vec<Track>> {
    let s = client().await?;
    let arg = arg.unwrap_or_default();
    let r = match kind.as_str() {
        "liked" => api::liked_tracks(s).await,
        "recent" => api::recently_played(s).await,
        "top" => api::top_tracks(s).await,
        "playlist" => match PlaylistId::from_id(arg) {
            Ok(id) => api::playlist_tracks(s, id).await,
            Err(e) => Err(e.into()),
        },
        "album" => api::album_tracks(s, &arg, &label.unwrap_or_default()).await,
        "artist" => api::artist_tracks(s, &arg).await,
        "search" => api::search_tracks(s, &arg).await,
        _ => return Err(format!("unknown list: {kind}")),
    };
    r.map_err(err)
}

#[tauri::command]
async fn now_playing() -> Res<Option<NowPlaying>> {
    api::now_playing(client().await?).await.map_err(err)
}

/// Plays song `index` of `uris`. With `context` (playlist ID or album URI),
/// next/previous follow that playlist or album.
#[tauri::command]
async fn play(kind: String, context: Option<String>, uris: Vec<String>, index: usize) -> Res<()> {
    let s = client().await?;
    let uri = uris.get(index).ok_or("no such song")?.clone();
    let r = match (kind.as_str(), context) {
        ("playlist", Some(id)) => match PlaylistId::from_id(id) {
            Ok(id) => api::play_in_context(s, PlayContextId::Playlist(id), &uri).await,
            Err(e) => Err(e.into()),
        },
        ("album", Some(a)) => match AlbumId::from_uri(&a) {
            Ok(id) => api::play_in_context(s, PlayContextId::Album(id), &uri).await,
            Err(e) => Err(e.into()),
        },
        _ => api::play_tracks(s, &uris, index).await,
    };
    r.map_err(err)
}

/// Player buttons. `value` is used by volume (0-100), seek (ms) and the toggles.
#[tauri::command]
async fn control(action: String, value: Option<i64>) -> Res<()> {
    let s = client().await?;
    let v = value.unwrap_or(0);
    let r = match action.as_str() {
        "pause" => api::toggle_pause(s, true).await,
        "resume" => api::toggle_pause(s, false).await,
        "next" => api::next(s).await,
        "previous" => api::previous(s).await,
        "volume" => api::set_volume(s, v.clamp(0, 100) as u8).await,
        "seek" => api::seek(s, v.max(0) as u32).await,
        "shuffle" => api::set_shuffle(s, v != 0).await,
        "repeat" => {
            let now = match v {
                1 => RepeatState::Context,
                2 => RepeatState::Track,
                _ => RepeatState::Off,
            };
            api::cycle_repeat(s, now).await.map(|_| ())
        }
        _ => return Err(format!("unknown action: {action}")),
    };
    r.map_err(err)
}

#[tauri::command]
async fn add_to_queue(uri: String) -> Res<()> {
    api::add_to_queue(client().await?, &uri).await.map_err(err)
}

#[tauri::command]
async fn queue() -> Res<Vec<Track>> {
    api::queue(client().await?).await.map_err(err)
}

/// Returns true if the song is liked afterwards.
#[tauri::command]
async fn toggle_like(uri: String) -> Res<bool> {
    api::toggle_like(client().await?, &uri).await.map_err(err)
}

#[tauri::command]
async fn add_to_playlist(playlist: String, uri: String) -> Res<()> {
    let id = PlaylistId::from_id(playlist).map_err(|e| e.to_string())?;
    api::add_to_playlist(client().await?, id, &uri)
        .await
        .map_err(err)
}

#[tauri::command]
async fn remove_from_playlist(playlist: String, uri: String) -> Res<()> {
    let id = PlaylistId::from_id(playlist).map_err(|e| e.to_string())?;
    api::remove_from_playlist(client().await?, id, &uri)
        .await
        .map_err(err)
}

#[tauri::command]
async fn create_playlist(name: String) -> Res<()> {
    api::create_playlist(client().await?, &name)
        .await
        .map_err(err)
}

#[tauri::command]
async fn devices() -> Res<Vec<DeviceInfo>> {
    let list = api::devices(client().await?).await.map_err(err)?;
    Ok(list
        .into_iter()
        .filter_map(|d| {
            Some(DeviceInfo {
                id: d.id?,
                name: d.name,
                active: d.is_active,
            })
        })
        .collect())
}

#[tauri::command]
async fn transfer(id: String) -> Res<()> {
    api::transfer(client().await?, &id).await.map_err(err)
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

async fn tray_action(id: &'static str) {
    // Tray actions have no UI surface to report errors to.
    let Ok(s) = client().await else { return };
    match id {
        "play_pause" => {
            if let Ok(np) = api::now_playing(s).await {
                let is_playing = np.is_some_and(|n| n.is_playing);
                let _ = api::toggle_pause(s, is_playing).await;
            }
        }
        "next" => {
            let _ = api::next(s).await;
        }
        "previous" => {
            let _ = api::previous(s).await;
        }
        _ => {}
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let play_pause = MenuItem::with_id(app, "play_pause", "Play / Pause", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next", true, None::<&str>)?;
    let previous = MenuItem::with_id(app, "previous", "Previous", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let show = MenuItem::with_id(app, "show", "Show Riffle", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&play_pause, &next, &previous, &sep, &show, &quit])?;

    let mut tray = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Riffle")
        // Left-click restores the window instead of opening the menu.
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let action = match event.id.as_ref() {
                "play_pause" => "play_pause",
                "next" => "next",
                "previous" => "previous",
                "show" => return show_main(app),
                "quit" => return app.exit(0),
                _ => return,
            };
            tauri::async_runtime::spawn(tray_action(action));
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            setup_tray(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            me,
            playlists,
            tracks,
            now_playing,
            play,
            control,
            add_to_queue,
            queue,
            toggle_like,
            add_to_playlist,
            remove_from_playlist,
            create_playlist,
            devices,
            transfer
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
