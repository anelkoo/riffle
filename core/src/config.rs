use anyhow::{Context, Result, bail};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    /// Client ID of the app from developer.spotify.com.
    pub client_id: String,
    /// Accent color of the TUI: a name like "cyan", "magenta", "green" or "#ff8800".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
}

pub fn dirs() -> Result<ProjectDirs> {
    ProjectDirs::from("", "", "riffle").context("no home folder found")
}

pub fn config_path() -> Result<PathBuf> {
    Ok(dirs()?.config_dir().join("config.toml"))
}

impl Config {
    /// Loads config.toml. `RIFFLE_CLIENT_ID` overrides the file.
    pub fn load() -> Result<Self> {
        let path = config_path()?;
        let mut cfg: Config = match std::fs::read_to_string(&path) {
            Ok(text) => {
                toml::from_str(&text).with_context(|| format!("bad config: {}", path.display()))?
            }
            Err(_) => Config::default(),
        };
        if let Ok(id) = std::env::var("RIFFLE_CLIENT_ID") {
            cfg.client_id = id;
        }
        if cfg.client_id.is_empty() {
            bail!("no client_id: run `riffle-tui setup <client-id>` first");
        }
        Ok(cfg)
    }

    pub fn save(&self) -> Result<PathBuf> {
        let path = config_path()?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, toml::to_string(self)?)?;
        Ok(path)
    }
}
