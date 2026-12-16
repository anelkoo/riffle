use anyhow::Result;
use clap::{Parser, Subcommand};
use riffle_core::player::{Player, Update};
use riffle_core::{api, auth, config::Config};
use tokio::io::{AsyncBufReadExt, BufReader};

#[derive(Parser)]
#[command(name = "riffle-tui", about = "Unofficial Spotify client")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Save your Spotify app's client ID
    Setup { client_id: String },
    /// Log in again in the browser
    Login,
    /// List your playlists
    Playlists,
    /// Search tracks
    Search { query: Vec<String> },
    /// Play a playlist, album, artist or track (link or URI). Controls: space, n, b, q
    Play { link: String },
    /// Stay online as a Spotify Connect device and wait for your phone
    Connect,
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Setup { client_id } => {
            let path = Config { client_id }.save()?;
            println!("Saved to {}", path.display());
        }
        Cmd::Login => {
            let s = auth::login_fresh(&Config::load()?).await?;
            println!("Logged in as {}", api::user_name(&s).await?);
        }
        Cmd::Playlists => {
            let s = auth::connect(&Config::load()?).await?;
            for p in api::playlists(&s).await? {
                println!("{:<40} {:>5} tracks", p.name, p.items.total);
            }
        }
        Cmd::Search { query } => {
            let s = auth::connect(&Config::load()?).await?;
            for line in api::search_tracks(&s, &query.join(" ")).await? {
                println!("{line}");
            }
        }
        Cmd::Play { link } => run_player(Some(link)).await?,
        Cmd::Connect => run_player(None).await?,
    }
    Ok(())
}

/// Plays until `q`. Reads one command per line from stdin.
async fn run_player(link: Option<String>) -> Result<()> {
    let (mut player, task) = Player::start().await?;
    tokio::spawn(task);
    match &link {
        Some(l) => player.play(l)?,
        None => println!("\"Riffle\" is online. Pick it as a device in Spotify on your phone."),
    }
    println!("Controls: [Enter] play/pause, n + Enter next, b + Enter back, q + Enter quit");

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    loop {
        tokio::select! {
            line = lines.next_line() => match line?.as_deref().map(str::trim) {
                None | Some("q") => break,
                Some("n") => player.spirc.next()?,
                Some("b") => player.spirc.prev()?,
                Some(_) => player.spirc.play_pause()?,
            },
            update = player.next_update() => match update {
                Some(Update::Track { name, duration_ms }) => {
                    let s = duration_ms / 1000;
                    println!("> {name} ({}:{:02})", s / 60, s % 60);
                }
                Some(Update::Paused) => println!("  paused"),
                Some(Update::Playing) | Some(Update::Stopped) => {}
                None => break,
            },
        }
    }
    player.spirc.shutdown()?;
    Ok(())
}
