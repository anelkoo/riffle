mod app;
mod ui;

use anyhow::Result;
use clap::{Parser, Subcommand};
use ratatui::style::Color;
use riffle_core::{api, auth, config::Config};

#[derive(Parser)]
#[command(
    name = "riffle",
    about = "Unofficial Spotify client. Run without a command to open the app."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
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
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().cmd {
        None => {
            let cfg = Config::load()?;
            let accent = cfg
                .accent
                .as_deref()
                .and_then(|c| c.parse().ok())
                .unwrap_or(Color::Cyan);
            let s = auth::connect(&cfg).await?;
            app::run(s, accent).await?;
        }
        Some(Cmd::Setup { client_id }) => {
            let mut cfg = Config::load().unwrap_or_default();
            cfg.client_id = client_id;
            let path = cfg.save()?;
            println!("Saved to {}", path.display());
        }
        Some(Cmd::Login) => {
            let s = auth::login_fresh(&Config::load()?).await?;
            println!("Logged in as {}", api::user_name(&s).await?);
        }
        Some(Cmd::Playlists) => {
            let s = auth::connect(&Config::load()?).await?;
            for p in api::playlists(&s).await? {
                println!("{:<40} {:>5} tracks", p.name, p.items.total);
            }
        }
        Some(Cmd::Search { query }) => {
            let s = auth::connect(&Config::load()?).await?;
            for t in api::search_tracks(&s, &query.join(" ")).await? {
                println!("{} - {}", t.name, t.artists);
            }
        }
    }
    Ok(())
}
