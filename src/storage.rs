use crate::error::{IoCtx, Result};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppPaths {
    root: PathBuf,
}

impl AppPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn system_default() -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(base.join("DualSave"))
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn games_dir(&self) -> PathBuf {
        self.root.join("games")
    }

    pub fn game_dir(&self, game_id: &str) -> PathBuf {
        self.games_dir().join(game_id)
    }

    pub fn game_meta_file(&self, game_id: &str) -> PathBuf {
        self.game_dir(game_id).join("metadata.json")
    }

    pub fn profiles_dir(&self, game_id: &str) -> PathBuf {
        self.game_dir(game_id).join("profiles")
    }

    pub fn backups_dir(&self, game_id: &str) -> PathBuf {
        self.game_dir(game_id).join("backups")
    }

    pub fn transactions_dir(&self, game_id: &str) -> PathBuf {
        self.root.join("transactions").join(game_id)
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        for dir in [self.root.clone(), self.logs_dir(), self.games_dir()] {
            fs::create_dir_all(&dir).ctx(&dir)?;
        }
        Ok(())
    }
}
