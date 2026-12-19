use crate::config::AppConfig;
use crate::error::{DualSaveError, Result};
use crate::fsutil::{is_symlink, load_json_or_recover, write_json};
use crate::games::{GameAdapter, SaveRules};
use crate::process::ProcessProbe;
use crate::storage::AppPaths;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct GameMeta {
    pub target_dir: Option<PathBuf>,
    pub active_profile: Option<Uuid>,
    pub last_launch: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hooks {
    pub fail_after_placed: Option<usize>,
    pub simulate_crash: bool,
}

#[derive(Clone)]
pub struct GameContext {
    pub paths: AppPaths,
    pub adapter: Arc<dyn GameAdapter>,
    pub probe: Arc<dyn ProcessProbe>,
    pub backup_root: PathBuf,
    pub keep_backups: usize,
    pub hooks: Hooks,
}

impl GameContext {
    pub fn new(
        paths: AppPaths,
        adapter: Arc<dyn GameAdapter>,
        probe: Arc<dyn ProcessProbe>,
        config: &AppConfig,
    ) -> Self {
        let id = adapter.definition().id.clone();
        let backup_root = match &config.backup_dir {
            Some(dir) => dir.join(&id),
            None => paths.backups_dir(&id),
        };
        Self {
            paths,
            adapter,
            probe,
            backup_root,
            keep_backups: config.keep_backups.max(5),
            hooks: Hooks::default(),
        }
    }

    pub fn game_id(&self) -> &str {
        &self.adapter.definition().id
    }

    pub fn rules(&self) -> &SaveRules {
        &self.adapter.definition().save_rules
    }

    pub fn load_meta(&self) -> GameMeta {
        load_json_or_recover::<GameMeta>(&self.paths.game_meta_file(self.game_id()))
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn save_meta(&self, meta: &GameMeta) -> Result<()> {
        write_json(&self.paths.game_meta_file(self.game_id()), meta)
    }

    pub fn target_dir(&self) -> Result<PathBuf> {
        let dir = self
            .load_meta()
            .target_dir
            .ok_or(DualSaveError::NoSaveFolder)?;
        if !dir.is_dir() {
            return Err(DualSaveError::Validation(format!(
                "save folder {} does not exist",
                dir.display()
            )));
        }
        if is_symlink(&dir) {
            return Err(DualSaveError::UnsafePath(format!(
                "{} is a symbolic link",
                dir.display()
            )));
        }
        Ok(dir)
    }

    pub fn set_target(&self, dir: &Path) -> Result<()> {
        if !dir.is_dir() {
            return Err(DualSaveError::Validation(format!(
                "{} is not a folder",
                dir.display()
            )));
        }
        if is_symlink(dir) {
            return Err(DualSaveError::UnsafePath(format!(
                "{} is a symbolic link",
                dir.display()
            )));
        }
        if self.adapter.identity_of(dir).is_none() {
            return Err(DualSaveError::UnsafePath(dir.display().to_string()));
        }
        let mut meta = self.load_meta();
        if meta.target_dir.as_deref() != Some(dir) {
            meta.active_profile = None;
        }
        meta.target_dir = Some(dir.to_path_buf());
        self.save_meta(&meta)
    }

    pub fn identity(&self) -> Result<String> {
        let target = self.target_dir()?;
        self.adapter
            .identity_of(&target)
            .ok_or_else(|| DualSaveError::UnsafePath(target.display().to_string()))
    }
}
