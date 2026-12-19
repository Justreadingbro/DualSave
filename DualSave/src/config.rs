use crate::error::Result;
use crate::fsutil::{load_json_or_recover, write_json};
use crate::storage::AppPaths;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AppConfig {
    pub backup_dir: Option<PathBuf>,
    pub auto_backup: bool,
    pub keep_backups: usize,
    pub dark_theme: bool,
    pub log_level: String,
    pub reopen_last_page: bool,
    pub last_page: String,
    pub extra_save_roots: Vec<PathBuf>,
    pub cloud_warning_acknowledged: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            backup_dir: None,
            auto_backup: true,
            keep_backups: 30,
            dark_theme: true,
            log_level: "info".to_string(),
            reopen_last_page: false,
            last_page: "dashboard".to_string(),
            extra_save_roots: Vec::new(),
            cloud_warning_acknowledged: false,
        }
    }
}

impl AppConfig {
    pub fn load(paths: &AppPaths) -> Result<Self> {
        Ok(load_json_or_recover::<AppConfig>(&paths.config_file())?.unwrap_or_default())
    }

    pub fn save(&self, paths: &AppPaths) -> Result<()> {
        write_json(&paths.config_file(), self)
    }
}
