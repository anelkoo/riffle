use anyhow::Result;
use clap::{Parser, Subcommand};
use riffle_core::{api, auth, config::Config};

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
    }
    Ok(())
}
