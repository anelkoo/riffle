use anyhow::Result;
use futures::TryStreamExt;
use rspotify::model::{SearchResult, SearchType, SimplifiedPlaylist};
use rspotify::{AuthCodePkceSpotify, prelude::*};

pub async fn user_name(s: &AuthCodePkceSpotify) -> Result<String> {
    let me = s.current_user().await?;
    Ok(me.display_name.unwrap_or(me.id.to_string()))
}

/// All playlists of the user (follows paging).
pub async fn playlists(s: &AuthCodePkceSpotify) -> Result<Vec<SimplifiedPlaylist>> {
    Ok(s.current_user_playlists().try_collect().await?)
}

/// Searches tracks.
pub async fn search_tracks(s: &AuthCodePkceSpotify, q: &str) -> Result<Vec<String>> {
    let SearchResult::Tracks(page) = s.search(q, SearchType::Track, None, None, Some(10), None).await? else {
        return Ok(vec![]);
    };
    Ok(page
        .items
        .into_iter()
        .map(|t| {
            let artists: Vec<_> = t.artists.into_iter().map(|a| a.name).collect();
            format!("{} - {}", t.name, artists.join(", "))
        })
        .collect())
}
