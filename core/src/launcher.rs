//! Starts the Spotify desktop app in the background, so Riffle has something to play on.

use anyhow::{Result, bail};
use std::process::Command;

pub fn start_spotify() -> Result<()> {
    // Installer version lives in %APPDATA%\Spotify; the Microsoft Store version
    // only answers to the spotify: link.
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let exe = std::path::Path::new(&appdata)
            .join("Spotify")
            .join("Spotify.exe");
        if exe.exists() {
            Command::new(exe).arg("--minimized").spawn()?;
            return Ok(());
        }
    }
    if cfg!(windows) {
        Command::new("cmd")
            .args(["/C", "start", "", "/min", "spotify:"])
            .spawn()?;
    } else if cfg!(target_os = "macos") {
        Command::new("open").args(["-g", "-a", "Spotify"]).spawn()?;
    } else {
        match Command::new("spotify").spawn() {
            Ok(_) => {}
            Err(_) => bail!("Spotify app not found: install it or open it on your phone"),
        }
    }
    Ok(())
}
