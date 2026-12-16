//! Playback through librespot. Runs a Spotify Connect device named "Riffle".

use crate::config::dirs;
use anyhow::{Context, Result, anyhow};
use librespot_connect::{ConnectConfig, LoadRequest, LoadRequestOptions, Spirc};
use librespot_core::{SessionConfig, authentication::Credentials, cache::Cache, session::Session};
use librespot_playback::{
    audio_backend,
    config::{AudioFormat, PlayerConfig},
    mixer::{Mixer, MixerConfig, softmixer::SoftMixer},
    player::{Player as LsPlayer, PlayerEvent},
};
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedReceiver;

// librespot must log in with Spotify's own client ID; tokens from our app
// cannot stream audio. Credentials are cached, so this login happens once.
const SPOTIFY_CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
const SPOTIFY_REDIRECT_URI: &str = "http://127.0.0.1:8898/login";

pub struct Player {
    pub spirc: Spirc,
    events: UnboundedReceiver<PlayerEvent>,
}

/// What the UI needs to know when something changes.
pub enum Update {
    Track { name: String, duration_ms: u32 },
    Playing,
    Paused,
    Stopped,
}

async fn credentials(cache: &Cache) -> Result<Credentials> {
    if let Some(c) = cache.credentials() {
        return Ok(c);
    }
    println!("Logging in for playback (one time only)...");
    let client = librespot_oauth::OAuthClientBuilder::new(
        SPOTIFY_CLIENT_ID,
        SPOTIFY_REDIRECT_URI,
        vec!["streaming"],
    )
    .open_in_browser()
    .build()?;
    let token = client.get_access_token_async().await?;
    Ok(Credentials::with_access_token(token.access_token))
}

impl Player {
    /// Logs in, starts the audio output and the Connect device.
    /// The returned future must be spawned; it drives playback.
    pub async fn start() -> Result<(Self, impl Future<Output = ()>)> {
        let d = dirs()?;
        let cache = Cache::new(
            Some(d.cache_dir().join("librespot")),
            Some(d.cache_dir().join("librespot")),
            Some(d.cache_dir().join("audio")),
            Some(1 << 30), // 1 GB audio cache
        )?;
        let creds = credentials(&cache).await?;
        let session = Session::new(SessionConfig::default(), Some(cache));

        let mixer: Arc<dyn Mixer> = Arc::new(SoftMixer::open(MixerConfig::default())?);
        let backend = audio_backend::find(None).context("no audio output found")?;
        let player = LsPlayer::new(
            PlayerConfig::default(),
            session.clone(),
            mixer.get_soft_volume(),
            move || backend(None, AudioFormat::default()),
        );
        let events = player.get_player_event_channel();

        let config = ConnectConfig { name: "Riffle".into(), ..Default::default() };
        let (spirc, task) = Spirc::new(config, session, creds, player, mixer)
            .await
            .map_err(|e| anyhow!("playback login failed: {e}"))?;
        Ok((Self { spirc, events }, task))
    }

    /// Plays a playlist, album, artist or track (URI or open.spotify.com link).
    pub fn play(&self, uri_or_url: &str) -> Result<()> {
        let uri = to_uri(uri_or_url).context("not a Spotify link or URI")?;
        let opts = LoadRequestOptions { start_playing: true, ..Default::default() };
        self.spirc.activate()?;
        let req = if uri.starts_with("spotify:track:") {
            LoadRequest::from_tracks(vec![uri], opts)
        } else {
            LoadRequest::from_context_uri(uri, opts)
        };
        self.spirc.load(req)?;
        Ok(())
    }

    /// Waits for the next update the UI cares about. `None` when playback ended.
    pub async fn next_update(&mut self) -> Option<Update> {
        loop {
            return Some(match self.events.recv().await? {
                PlayerEvent::TrackChanged { audio_item } => Update::Track {
                    name: audio_item.name.clone(),
                    duration_ms: audio_item.duration_ms,
                },
                PlayerEvent::Playing { .. } => Update::Playing,
                PlayerEvent::Paused { .. } => Update::Paused,
                PlayerEvent::Stopped { .. } | PlayerEvent::EndOfTrack { .. } => Update::Stopped,
                _ => continue,
            });
        }
    }
}

/// `https://open.spotify.com/playlist/ID?si=x` or `spotify:playlist:ID` -> `spotify:playlist:ID`.
pub fn to_uri(s: &str) -> Option<String> {
    if s.starts_with("spotify:") {
        return Some(s.to_string());
    }
    let path = s.split("open.spotify.com/").nth(1)?.split('?').next()?;
    let parts: Vec<_> = path.split('/').filter(|p| !p.starts_with("intl-")).collect();
    match parts.as_slice() {
        [kind, id] => Some(format!("spotify:{kind}:{id}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::to_uri;

    #[test]
    fn converts_links() {
        assert_eq!(to_uri("https://open.spotify.com/playlist/abc?si=1").unwrap(), "spotify:playlist:abc");
        assert_eq!(to_uri("https://open.spotify.com/intl-de/track/xyz").unwrap(), "spotify:track:xyz");
        assert_eq!(to_uri("spotify:album:q").unwrap(), "spotify:album:q");
        assert!(to_uri("hello").is_none());
    }
}
