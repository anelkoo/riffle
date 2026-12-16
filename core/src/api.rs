//! Spotify Web API: library data and remote control of a Spotify app
//! (desktop, phone, web player) that is already running.

use anyhow::{Result, bail};
use futures::TryStreamExt;
use rspotify::model::{
    FullTrack, Offset, PlayContextId, PlayableId, PlayableItem, PlaylistId, RepeatState,
    SearchResult, SearchType, SimplifiedPlaylist, TrackId,
};
use rspotify::{AuthCodePkceSpotify, prelude::*};

#[derive(Debug, Clone)]
pub struct Track {
    pub name: String,
    pub artists: String,
    pub album: String,
    pub uri: String,
    pub duration_ms: u32,
}

impl From<FullTrack> for Track {
    fn from(t: FullTrack) -> Self {
        Track {
            uri: t.id.map(|id| id.uri()).unwrap_or_default(),
            artists: t.artists.into_iter().map(|a| a.name).collect::<Vec<_>>().join(", "),
            album: t.album.name,
            duration_ms: t.duration.num_milliseconds() as u32,
            name: t.name,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NowPlaying {
    pub track: Option<Track>,
    pub is_playing: bool,
    pub progress_ms: u32,
    pub device: String,
    pub volume: Option<u32>,
    pub shuffle: bool,
    pub repeat: bool,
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
    let SearchResult::Tracks(page) = s.search(q, SearchType::Track, None, None, Some(30), None).await? else {
        return Ok(vec![]);
    };
    Ok(page.items.into_iter().map(Into::into).collect())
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
        progress_ms: ctx.progress.map(|p| p.num_milliseconds() as u32).unwrap_or(0),
        device: ctx.device.name,
        volume: ctx.device.volume_percent,
        shuffle: ctx.shuffle_state,
        repeat: ctx.repeat_state != RepeatState::Off,
    }))
}

/// The device to send commands to: the active one, else the first one found.
/// Spotify must be open somewhere (desktop app, phone, or open.spotify.com).
pub async fn target_device(s: &AuthCodePkceSpotify) -> Result<String> {
    let devices = s.device().await?;
    let dev = devices.iter().find(|d| d.is_active).or(devices.first());
    match dev.and_then(|d| d.id.clone()) {
        Some(id) => Ok(id),
        None => bail!("no Spotify device found: open the Spotify app on this PC or your phone"),
    }
}

/// Plays `track_uri` inside a playlist, so next/previous follow the playlist.
pub async fn play_in_playlist(s: &AuthCodePkceSpotify, playlist: PlaylistId<'_>, track_uri: &str) -> Result<()> {
    let dev = target_device(s).await?;
    s.start_context_playback(
        PlayContextId::Playlist(playlist),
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
    s.start_uris_playback(ids, Some(&dev), Some(offset), None).await?;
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
    Ok(s.volume(percent.min(100), Some(&target_device(s).await?)).await?)
}

pub async fn set_shuffle(s: &AuthCodePkceSpotify, on: bool) -> Result<()> {
    Ok(s.shuffle(on, Some(&target_device(s).await?)).await?)
}

pub async fn seek(s: &AuthCodePkceSpotify, ms: u32) -> Result<()> {
    let pos = chrono::Duration::milliseconds(ms as i64);
    Ok(s.seek_track(pos, Some(&target_device(s).await?)).await?)
}
