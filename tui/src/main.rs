mod app;
mod ui;

use anyhow::Result;
use clap::{Parser, Subcommand};
use riffle_core::{api, auth, config::Config};

#[derive(Parser)]
#[command(name = "riffle", about = "Unofficial Spotify client. Run without a command to open the app.")]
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
            let s = auth::connect(&Config::load()?).await?;
            app::run(s).await?;
        }
        Some(Cmd::Setup { client_id }) => {
            let path = Config { client_id }.save()?;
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
