use crate::config::{Config, dirs};
use anyhow::{Context, Result, bail};
use rspotify::{AuthCodePkceSpotify, Credentials, OAuth, prelude::*, scopes};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

pub const REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";

fn client(cfg: &Config) -> Result<AuthCodePkceSpotify> {
    let oauth = OAuth {
        redirect_uri: REDIRECT_URI.into(),
        scopes: scopes!(
            "user-read-private",
            "user-library-read",
            "user-library-modify",
            "playlist-read-private",
            "playlist-modify-private",
            "playlist-modify-public",
            "user-read-playback-state",
            "user-modify-playback-state",
            "user-read-recently-played",
            "user-top-read",
            "streaming"
        ),
        ..Default::default()
    };
    let cache = dirs()?.cache_dir().join("token.json");
    std::fs::create_dir_all(cache.parent().unwrap())?;
    let config = rspotify::Config {
        cache_path: cache,
        token_cached: true,
        token_refreshing: true,
        ..Default::default()
    };
    Ok(AuthCodePkceSpotify::with_config(
        Credentials::new_pkce(&cfg.client_id),
        oauth,
        config,
    ))
}

/// Returns a logged-in client. Uses the cached token, or opens the browser to log in.
pub async fn connect(cfg: &Config) -> Result<AuthCodePkceSpotify> {
    let mut spotify = client(cfg)?;
    if let Ok(Some(token)) = spotify.read_token_cache(true).await {
        let expired = token.is_expired();
        *spotify.token.lock().await.unwrap() = Some(token);
        if !expired || spotify.refresh_token().await.is_ok() {
            return Ok(spotify);
        }
    }
    login(&mut spotify).await?;
    Ok(spotify)
}

/// Forces a new browser login.
pub async fn login_fresh(cfg: &Config) -> Result<AuthCodePkceSpotify> {
    let mut spotify = client(cfg)?;
    login(&mut spotify).await?;
    Ok(spotify)
}

async fn login(spotify: &mut AuthCodePkceSpotify) -> Result<()> {
    let url = spotify.get_authorize_url(None)?;
    let listener = TcpListener::bind("127.0.0.1:8888").context("port 8888 is busy")?;
    println!("Opening the browser to log in. If it does not open, visit:\n{url}");
    let _ = webbrowser::open(&url);

    // Wait for Spotify to redirect to /callback?code=...
    let (mut stream, _) = listener.accept()?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line)?;
    let path = line.split_whitespace().nth(1).unwrap_or("");
    let code = spotify.parse_response_code(&format!("http://127.0.0.1:8888{path}"));
    let body = if code.is_some() {
        "Logged in. You can close this tab."
    } else {
        "Login failed."
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;

    let Some(code) = code else {
        bail!("login failed: no code in callback ({path})")
    };
    spotify.request_token(&code).await?;
    Ok(())
}
