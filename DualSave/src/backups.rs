use crate::context::GameContext;
use crate::error::{DualSaveError, IoCtx, Result};
use crate::fsutil::{
    copy_verified, is_symlink, join_safe, read_json, remove_dir_all_quiet, safe_file_name,
    short_id, timestamp_id, write_json,
};
use crate::saves::{scan_save_set, validate_entries, verify_files, FileEntry};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackupReason {
    PreSwitch,
    ProfileSnapshot,
    PreRestore,
    PreDelete,
    Manual,
    Auto,
}

impl BackupReason {
    pub fn slug(self) -> &'static str {
        match self {
            BackupReason::PreSwitch => "pre-switch",
            BackupReason::ProfileSnapshot => "profile-snapshot",
            BackupReason::PreRestore => "pre-restore",
            BackupReason::PreDelete => "pre-delete",
            BackupReason::Manual => "manual",
            BackupReason::Auto => "auto",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BackupReason::PreSwitch => "Before profile switch",
            BackupReason::ProfileSnapshot => "Profile snapshot",
            BackupReason::PreRestore => "Before restore",
            BackupReason::PreDelete => "Before profile deletion",
            BackupReason::Manual => "Manual",
            BackupReason::Auto => "Automatic",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BackupMeta {
    pub id: String,
    pub created: DateTime<Utc>,
    pub game_id: String,
    pub reason: BackupReason,
    pub profile_id: Option<Uuid>,
    pub rockstar_id: String,
    pub label: String,
    pub files: Vec<FileEntry>,
    pub verified: bool,
}

impl BackupMeta {
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

impl GameContext {
    pub fn backup_dir(&self, id: &str) -> PathBuf {
        self.backup_root.join(id)
    }

    pub fn create_backup(
        &self,
        src: &Path,
        files: &[FileEntry],
        reason: BackupReason,
        profile_id: Option<Uuid>,
        rockstar_id: &str,
        label: &str,
    ) -> Result<BackupMeta> {
        validate_entries(files, self.rules())?;
        let id = format!("{}-{}-{}", timestamp_id(), reason.slug(), short_id());
        fs::create_dir_all(&self.backup_root).ctx(&self.backup_root)?;
        let partial = self.backup_root.join(format!("{id}.partial"));
        let final_dir = self.backup_root.join(&id);
        let files_dir = partial.join("files");
        fs::create_dir_all(&files_dir).ctx(&files_dir)?;

        let copied = (|| -> Result<()> {
            for entry in files {
                let from = join_safe(src, &entry.name)?;
                if is_symlink(&from) {
                    return Err(DualSaveError::UnsafePath(from.display().to_string()));
                }
                let to = join_safe(&files_dir, &entry.name)?;
                if copy_verified(&from, &to)? != entry.sha256 {
                    return Err(DualSaveError::Integrity(format!(
                        "{} changed while it was being backed up",
                        entry.name
                    )));
                }
            }
            verify_files(&files_dir, files)
        })();
        if let Err(err) = copied {
            remove_dir_all_quiet(&partial);
            return Err(err);
        }

        let meta = BackupMeta {
            id: id.clone(),
            created: Utc::now(),
            game_id: self.game_id().to_string(),
            reason,
            profile_id,
            rockstar_id: rockstar_id.to_string(),
            label: label.to_string(),
            files: files.to_vec(),
            verified: true,
        };
        if let Err(err) = write_json(&partial.join("backup.json"), &meta) {
            remove_dir_all_quiet(&partial);
            return Err(err);
        }
        fs::rename(&partial, &final_dir).ctx(&partial)?;
        tracing::info!("created backup {id} ({} files)", files.len());
        Ok(meta)
    }

    pub fn manual_backup(&self, reason: BackupReason) -> Result<BackupMeta> {
        let _lock = self.acquire_lock()?;
        self.ensure_not_running()?;
        let target = self.target_dir()?;
        let identity = self.identity()?;
        let scan = scan_save_set(&target, self.rules())?;
        if !scan.issues.is_empty() {
            return Err(DualSaveError::Validation(scan.issues.join("; ")));
        }
        if scan.files.is_empty() {
            return Err(DualSaveError::Validation(
                "there are no save files to back up".to_string(),
            ));
        }
        let meta = self.load_meta();
        let label = match meta
            .active_profile
            .and_then(|id| self.load_profile(id).ok())
        {
            Some(p) => p.name,
            None => "active saves".to_string(),
        };
        let backup = self.create_backup(
            &target,
            &scan.files,
            reason,
            meta.active_profile,
            &identity,
            &label,
        )?;
        let _ = self.prune_backups();
        Ok(backup)
    }

    pub fn list_backups(&self) -> Vec<BackupMeta> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(&self.backup_root) else {
            return out;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".partial") || !path.is_dir() {
                continue;
            }
            match read_json::<BackupMeta>(&path.join("backup.json")) {
                Ok(meta) => out.push(meta),
                Err(err) => tracing::warn!("skipping unreadable backup {name}: {err}"),
            }
        }
        out.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
        out
    }

    pub fn load_backup(&self, id: &str) -> Result<BackupMeta> {
        safe_file_name(id)?;
        let dir = self.backup_dir(id);
        if !dir.is_dir() {
            return Err(DualSaveError::BackupNotFound(id.to_string()));
        }
        read_json(&dir.join("backup.json"))
    }

    pub fn verify_backup(&self, id: &str) -> Result<()> {
        let meta = self.load_backup(id)?;
        validate_entries(&meta.files, self.rules())?;
        verify_files(&self.backup_dir(id).join("files"), &meta.files)
    }

    pub fn prune_backups(&self) -> Result<usize> {
        let backups = self.list_backups();
        let mut keep: HashSet<String> = backups
            .iter()
            .take(self.keep_backups)
            .map(|b| b.id.clone())
            .collect();
        let mut seen: HashSet<Option<Uuid>> = HashSet::new();
        for backup in &backups {
            if seen.insert(backup.profile_id) {
                keep.insert(backup.id.clone());
            }
        }
        let mut removed = 0;
        for backup in backups.iter().filter(|b| !keep.contains(&b.id)) {
            let dir = self.backup_dir(&backup.id);
            if fs::remove_dir_all(&dir).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }

    pub fn clean_partial_backups(&self) -> Result<()> {
        let Ok(entries) = fs::read_dir(&self.backup_root) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().ends_with(".partial") {
                remove_dir_all_quiet(&entry.path());
            }
        }
        Ok(())
    }
}
