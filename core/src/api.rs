//! Spotify Web API: library data and remote control of a Spotify app
//! (desktop, phone, web player) that is already running.

use anyhow::{Result, bail};
use futures::TryStreamExt;
use rspotify::model::{
    AlbumId, Device, FullTrack, LibraryId, Offset, PlayContextId, PlayableId, PlayableItem,
    PlaylistId, RepeatState, SearchResult, SearchType, SimplifiedPlaylist, SimplifiedTrack,
    TimeRange, TrackId, UserId,
};
use rspotify::{AuthCodePkceSpotify, prelude::*};

#[derive(Debug, Clone, serde::Serialize)]
pub struct Track {
    pub name: String,
    /// spotify:album:... of the song's album, if known.
    pub album_uri: Option<String>,
    /// Album cover URL (smallest image that is at least 64 px), if known.
    pub image: Option<String>,
    pub artists: String,
    pub album: String,
    pub uri: String,
    pub duration_ms: u32,
}

impl From<FullTrack> for Track {
    fn from(t: FullTrack) -> Self {
        Track {
            album_uri: t.album.id.as_ref().map(|id| id.uri()),
            image: t
                .album
                .images
                .iter()
                .rev()
                .find(|i| i.width.unwrap_or(0) >= 64)
                .or(t.album.images.first())
                .map(|i| i.url.clone()),
            uri: t.id.map(|id| id.uri()).unwrap_or_default(),
            artists: t
                .artists
                .into_iter()
                .map(|a| a.name)
                .collect::<Vec<_>>()
                .join(", "),
            album: t.album.name,
            duration_ms: t.duration.num_milliseconds() as u32,
            name: t.name,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct NowPlaying {
    pub track: Option<Track>,
    pub is_playing: bool,
    pub progress_ms: u32,
    pub device: String,
    pub volume: Option<u32>,
    pub shuffle: bool,
    pub repeat: RepeatState,
}

pub async fn user_name(s: &AuthCodePkceSpotify) -> Result<String> {
    let me = s.current_user().await?;
    Ok(me.display_name.unwrap_or(me.id.to_string()))
}

/// All playlists of the user (follows paging).
pub async fn playlists(s: &AuthCodePkceSpotify) -> Result<Vec<SimplifiedPlaylist>> {
    Ok(s.current_user_playlists().try_collect().await?)
}

/// All tracks of a playlist. Local files and podcast episodes are skipped.
pub async fn playlist_tracks(s: &AuthCodePkceSpotify, id: PlaylistId<'_>) -> Result<Vec<Track>> {
    let items: Vec<_> = s.playlist_items(id, None, None).try_collect().await?;
    Ok(items
        .into_iter()
        .filter_map(|i| match i.item {
            Some(PlayableItem::Track(t)) if t.id.is_some() => Some(t.into()),
            _ => None,
        })
        .collect())
}

/// Liked songs (follows paging).
pub async fn liked_tracks(s: &AuthCodePkceSpotify) -> Result<Vec<Track>> {
    let items: Vec<_> = s.current_user_saved_tracks(None).try_collect().await?;
    Ok(items.into_iter().map(|i| i.track.into()).collect())
}

pub async fn search_tracks(s: &AuthCodePkceSpotify, q: &str) -> Result<Vec<Track>> {
    search_pages(s, q, 3).await
}

/// Spotify allows at most 10 search results per request, so ask page by page.
async fn search_pages(s: &AuthCodePkceSpotify, q: &str, pages: u32) -> Result<Vec<Track>> {
    let mut out = vec![];
    for page in 0..pages {
        let SearchResult::Tracks(p) = s
            .search(q, SearchType::Track, None, None, Some(10), Some(page * 10))
            .await?
        else {
            break;
        };
        let last = p.next.is_none();
        out.extend(p.items.into_iter().map(Track::from));
        if last {
            break;
        }
    }
    Ok(out)
}

pub async fn now_playing(s: &AuthCodePkceSpotify) -> Result<Option<NowPlaying>> {
    let Some(ctx) = s.current_playback(None, None::<Vec<_>>).await? else {
        return Ok(None);
    };
    Ok(Some(NowPlaying {
        track: match ctx.item {
            Some(PlayableItem::Track(t)) => Some(t.into()),
            _ => None,
        },
        is_playing: ctx.is_playing,
        progress_ms: ctx
            .progress
            .map(|p| p.num_milliseconds() as u32)
            .unwrap_or(0),
        device: ctx.device.name,
        volume: ctx.device.volume_percent,
        shuffle: ctx.shuffle_state,
        repeat: ctx.repeat_state,
    }))
}

/// The device to send commands to: the active one, else the first one found.
/// Spotify must be open somewhere (desktop app, phone, or open.spotify.com).
pub async fn target_device(s: &AuthCodePkceSpotify) -> Result<String> {
    if let Some(id) = pick_device(s.device().await?) {
        return Ok(id);
    }
    // Nothing open: start the Spotify desktop app in the background and wait for it.
    crate::launcher::start_spotify()?;
    for _ in 0..20 {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        if let Some(id) = pick_device(s.device().await?) {
            return Ok(id);
        }
    }
    bail!("no Spotify device found: open the Spotify app on this PC or your phone")
}

fn pick_device(devices: Vec<Device>) -> Option<String> {
    let dev = devices.iter().find(|d| d.is_active).or(devices.first());
    dev.and_then(|d| d.id.clone())
}

/// Plays `track_uri` inside a playlist or album, so next/previous follow it.
pub async fn play_in_context(
    s: &AuthCodePkceSpotify,
    context: PlayContextId<'_>,
    track_uri: &str,
) -> Result<()> {
    let dev = target_device(s).await?;
    s.start_context_playback(
        context,
        Some(&dev),
        Some(Offset::Uri(track_uri.to_string())),
        None,
    )
    .await?;
    Ok(())
}

/// Plays a list of tracks (liked songs, search results), starting at `start`.
pub async fn play_tracks(s: &AuthCodePkceSpotify, uris: &[String], start: usize) -> Result<()> {
    let dev = target_device(s).await?;
    // The API takes at most 100 URIs; send a window around the chosen track.
    let from = start.saturating_sub(10);
    let ids: Vec<_> = uris[from..uris.len().min(from + 100)]
        .iter()
        .filter_map(|u| TrackId::from_uri(u).ok().map(PlayableId::Track))
        .collect();
    let offset = Offset::Uri(uris[start].clone());
    s.start_uris_playback(ids, Some(&dev), Some(offset), None)
        .await?;
    Ok(())
}

pub async fn toggle_pause(s: &AuthCodePkceSpotify, playing: bool) -> Result<()> {
    let dev = target_device(s).await?;
    if playing {
        s.pause_playback(Some(&dev)).await?;
    } else {
        s.resume_playback(Some(&dev), None).await?;
    }
    Ok(())
}

pub async fn next(s: &AuthCodePkceSpotify) -> Result<()> {
    Ok(s.next_track(Some(&target_device(s).await?)).await?)
}

pub async fn previous(s: &AuthCodePkceSpotify) -> Result<()> {
    Ok(s.previous_track(Some(&target_device(s).await?)).await?)
}

pub async fn set_volume(s: &AuthCodePkceSpotify, percent: u8) -> Result<()> {
    Ok(s.volume(percent.min(100), Some(&target_device(s).await?))
        .await?)
}

pub async fn set_shuffle(s: &AuthCodePkceSpotify, on: bool) -> Result<()> {
    Ok(s.shuffle(on, Some(&target_device(s).await?)).await?)
}

pub async fn seek(s: &AuthCodePkceSpotify, ms: u32) -> Result<()> {
    let pos = chrono::Duration::milliseconds(ms as i64);
    Ok(s.seek_track(pos, Some(&target_device(s).await?)).await?)
}

fn track_id(uri: &str) -> Result<TrackId<'static>> {
    Ok(TrackId::from_uri(uri)?.into_static())
}

/// Last 50 played songs, newest first.
pub async fn recently_played(s: &AuthCodePkceSpotify) -> Result<Vec<Track>> {
    let page = s.current_user_recently_played(Some(50), None).await?;
    Ok(page.items.into_iter().map(|h| h.track.into()).collect())
}

/// Your 50 most played songs of the last 6 months.
pub async fn top_tracks(s: &AuthCodePkceSpotify) -> Result<Vec<Track>> {
    let page = s
        .current_user_top_tracks_manual(Some(TimeRange::MediumTerm), Some(50), None)
        .await?;
    Ok(page.items.into_iter().map(Into::into).collect())
}

/// Songs that play after the current one.
pub async fn queue(s: &AuthCodePkceSpotify) -> Result<Vec<Track>> {
    let q = s.current_user_queue().await?;
    Ok(q.queue
        .into_iter()
        .filter_map(|i| match i {
            PlayableItem::Track(t) => Some(t.into()),
            _ => None,
        })
        .collect())
}

pub async fn add_to_queue(s: &AuthCodePkceSpotify, uri: &str) -> Result<()> {
    let dev = target_device(s).await?;
    Ok(
        s.add_item_to_queue(PlayableId::Track(track_id(uri)?), Some(&dev))
            .await?,
    )
}

/// Likes the song, or removes the like if it is already liked. Returns the new state.
pub async fn toggle_like(s: &AuthCodePkceSpotify, uri: &str) -> Result<bool> {
    let id = LibraryId::Track(track_id(uri)?);
    let liked = s
        .library_contains([id.clone()])
        .await?
        .first()
        .copied()
        .unwrap_or(false);
    if liked {
        s.library_remove([id]).await?;
    } else {
        s.library_add([id]).await?;
    }
    Ok(!liked)
}

pub async fn add_to_playlist(
    s: &AuthCodePkceSpotify,
    playlist: PlaylistId<'_>,
    uri: &str,
) -> Result<()> {
    s.playlist_add_items(playlist, [PlayableId::Track(track_id(uri)?)], None)
        .await?;
    Ok(())
}

pub async fn devices(s: &AuthCodePkceSpotify) -> Result<Vec<Device>> {
    Ok(s.device().await?)
}

/// Moves playback to another device and keeps it playing.
pub async fn transfer(s: &AuthCodePkceSpotify, device_id: &str) -> Result<()> {
    Ok(s.transfer_playback(device_id, Some(true)).await?)
}

/// Tracks of an album, in album order.
pub async fn album_tracks(
    s: &AuthCodePkceSpotify,
    album_uri: &str,
    album_name: &str,
) -> Result<Vec<Track>> {
    let id = AlbumId::from_uri(album_uri)?;
    let items: Vec<SimplifiedTrack> = s.album_track(id.clone(), None).try_collect().await?;
    Ok(items
        .into_iter()
        .map(|t| Track {
            name: t.name,
            album_uri: Some(id.uri()),
            image: None,
            artists: t
                .artists
                .into_iter()
                .map(|a| a.name)
                .collect::<Vec<_>>()
                .join(", "),
            album: album_name.to_string(),
            uri: t.id.map(|i| i.uri()).unwrap_or_default(),
            duration_ms: t.duration.num_milliseconds() as u32,
        })
        .collect())
}

/// Popular songs by an artist. Spotify removed the "top tracks" endpoint,
/// so this searches for the artist's songs instead.
pub async fn artist_tracks(s: &AuthCodePkceSpotify, artist_name: &str) -> Result<Vec<Track>> {
    search_pages(s, &format!("artist:\"{artist_name}\""), 5).await
}

/// Off, then whole list, then this song, then off again. Returns the new state.
pub async fn cycle_repeat(s: &AuthCodePkceSpotify, now: RepeatState) -> Result<RepeatState> {
    let next = match now {
        RepeatState::Off => RepeatState::Context,
        RepeatState::Context => RepeatState::Track,
        RepeatState::Track => RepeatState::Off,
    };
    s.repeat(next, Some(&target_device(s).await?)).await?;
    Ok(next)
}

pub async fn remove_from_playlist(
    s: &AuthCodePkceSpotify,
    playlist: PlaylistId<'_>,
    uri: &str,
) -> Result<()> {
    s.playlist_remove_all_occurrences_of_items(playlist, [PlayableId::Track(track_id(uri)?)], None)
        .await?;
    Ok(())
}

/// Creates a private playlist.
pub async fn create_playlist(s: &AuthCodePkceSpotify, name: &str) -> Result<()> {
    let me = s.me().await?;
    s.user_playlist_create(UserId::from_id(me.id.id())?, name, Some(false), None, None)
        .await?;
    Ok(())
}
