use crate::backups::BackupReason;
use crate::context::GameContext;
use crate::error::{DualSaveError, IoCtx, Result};
use crate::fsutil::{
    copy_verified, is_symlink, join_safe, load_json_or_recover, remove_dir_all_quiet,
    safe_file_name, short_id, timestamp_id, write_json,
};
use crate::profiles::ProfileMeta;
use crate::saves::{scan_save_set, validate_entries, verify_files, FileEntry, ScanReport};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxKind {
    Switch,
    Restore,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxState {
    Started,
    BackedUp,
    OutgoingSaved,
    Staged,
    Displacing,
    Displaced,
    Placing,
    Placed,
    Verified,
    Committed,
    RolledBack,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Journal {
    pub id: String,
    pub kind: TxKind,
    pub state: TxState,
    pub target: PathBuf,
    pub staging: PathBuf,
    pub displaced: PathBuf,
    pub displaced_files: Vec<String>,
    pub displaced_manifest: Vec<FileEntry>,
    pub placed_files: Vec<String>,
    pub backup_id: Option<String>,
    pub from_profile: Option<Uuid>,
    pub to_profile: Option<Uuid>,
    pub started: DateTime<Utc>,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SwitchReport {
    pub backup_id: Option<String>,
    pub files: usize,
    pub from: Option<Uuid>,
    pub to: Option<Uuid>,
}

pub struct OpLock {
    path: PathBuf,
}

impl Drop for OpLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

impl GameContext {
    pub fn transactions_dir(&self) -> PathBuf {
        self.paths.transactions_dir(self.game_id())
    }

    fn journal_path(&self, id: &str) -> PathBuf {
        self.transactions_dir().join(format!("{id}.json"))
    }

    pub fn acquire_lock(&self) -> Result<OpLock> {
        let dir = self.transactions_dir();
        fs::create_dir_all(&dir).ctx(&dir)?;
        let path = dir.join("operation.lock");
        for attempt in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let _ = write!(file, "{}", std::process::id());
                    let _ = file.sync_all();
                    return Ok(OpLock { path: path.clone() });
                }
                Err(err) if err.kind() == ErrorKind::AlreadyExists => {
                    let pid = fs::read_to_string(&path)
                        .ok()
                        .and_then(|s| s.trim().parse::<u32>().ok());
                    let stale = match pid {
                        Some(p) => p != std::process::id() && !self.probe.pid_alive(p),
                        None => false,
                    };
                    if stale && attempt == 0 {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                    return Err(DualSaveError::Busy);
                }
                Err(err) => {
                    return Err(DualSaveError::Io {
                        path: path.clone(),
                        source: err,
                    })
                }
            }
        }
        Err(DualSaveError::Busy)
    }

    pub fn ensure_not_running(&self) -> Result<()> {
        let running = self
            .probe
            .running_matches(&self.adapter.definition().process_names);
        if running.is_empty() {
            Ok(())
        } else {
            Err(DualSaveError::GameRunning(running.join(", ")))
        }
    }

    fn new_tx(&self, kind: TxKind, target: &Path, from: Option<Uuid>, to: Option<Uuid>) -> Journal {
        let id = format!("{}-{}", timestamp_id(), short_id());
        Journal {
            staging: target.join(format!(".dualsave-staging-{id}")),
            displaced: target.join(format!(".dualsave-displaced-{id}")),
            id,
            kind,
            state: TxState::Started,
            target: target.to_path_buf(),
            displaced_files: Vec::new(),
            displaced_manifest: Vec::new(),
            placed_files: Vec::new(),
            backup_id: None,
            from_profile: from,
            to_profile: to,
            started: Utc::now(),
            error: None,
        }
    }

    fn persist(&self, tx: &Journal) -> Result<()> {
        write_json(&self.journal_path(&tx.id), tx)
    }

    fn set_state(&self, tx: &mut Journal, state: TxState) -> Result<()> {
        tx.state = state;
        self.persist(tx)
    }

    fn run_tx<T, F>(&self, mut tx: Journal, body: F) -> Result<T>
    where
        F: FnOnce(&mut Journal) -> Result<T>,
    {
        self.persist(&tx)?;
        match body(&mut tx) {
            Ok(value) => {
                self.set_state(&mut tx, TxState::Committed)?;
                remove_dir_all_quiet(&tx.staging);
                remove_dir_all_quiet(&tx.displaced);
                self.prune_journals(25);
                Ok(value)
            }
            Err(err) => {
                tx.error = Some(err.to_string());
                tracing::error!("transaction {} failed: {err}", tx.id);
                if self.hooks.simulate_crash {
                    let _ = self.persist(&tx);
                    return Err(err);
                }
                match self.rollback(&mut tx) {
                    Ok(()) => Err(err),
                    Err(rollback_err) => Err(DualSaveError::Other(format!(
                        "{err}; automatic rollback also failed: {rollback_err}"
                    ))),
                }
            }
        }
    }

    fn rollback(&self, tx: &mut Journal) -> Result<()> {
        for name in &tx.placed_files {
            let path = join_safe(&tx.target, name)?;
            if path.exists() {
                fs::remove_file(&path).ctx(&path)?;
            }
        }
        for name in &tx.displaced_files {
            let from = join_safe(&tx.displaced, name)?;
            let to = join_safe(&tx.target, name)?;
            if from.exists() {
                fs::rename(&from, &to).ctx(&from)?;
            }
        }
        if !tx.displaced_manifest.is_empty() {
            verify_files(&tx.target, &tx.displaced_manifest).map_err(|err| {
                DualSaveError::Integrity(format!(
                    "rollback verification failed ({err}); restore from backup {}",
                    tx.backup_id.clone().unwrap_or_else(|| "(none)".to_string())
                ))
            })?;
        }
        remove_dir_all_quiet(&tx.staging);
        remove_dir_all_quiet(&tx.displaced);
        self.set_state(tx, TxState::RolledBack)?;
        tracing::info!("transaction {} rolled back", tx.id);
        Ok(())
    }

    fn prune_journals(&self, keep: usize) {
        let dir = self.transactions_dir();
        let Ok(entries) = fs::read_dir(&dir) else {
            return;
        };
        let mut done: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
            .filter(|p| {
                crate::fsutil::read_json::<Journal>(p)
                    .map(|j| matches!(j.state, TxState::Committed | TxState::RolledBack))
                    .unwrap_or(false)
            })
            .collect();
        done.sort();
        if done.len() > keep {
            for old in &done[..done.len() - keep] {
                let _ = fs::remove_file(old);
            }
        }
    }

    pub fn recover_interrupted(&self) -> Result<Vec<String>> {
        let _lock = self.acquire_lock()?;
        self.recover_locked()
    }

    fn recover_locked(&self) -> Result<Vec<String>> {
        let mut notes = Vec::new();
        let dir = self.transactions_dir();
        if dir.is_dir() {
            let mut files: Vec<PathBuf> = fs::read_dir(&dir)
                .ctx(&dir)?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
                .collect();
            files.sort();
            for path in files {
                let Some(mut tx) = load_json_or_recover::<Journal>(&path)? else {
                    notes.push(format!(
                        "A corrupt transaction journal was set aside: {}",
                        path.display()
                    ));
                    continue;
                };
                if matches!(tx.state, TxState::Committed | TxState::RolledBack) {
                    continue;
                }
                let stage = tx.state;
                self.rollback(&mut tx)?;
                notes.push(format!(
                    "Recovered an interrupted {:?} (stopped at {:?}); your previous saves were restored.",
                    tx.kind, stage
                ));
            }
        }
        self.recover_profile_residue()?;
        self.clean_partial_backups()?;
        Ok(notes)
    }

    fn replace_profile_saves(
        &self,
        profile: &ProfileMeta,
        source: &Path,
        files: &[FileEntry],
        tx_id: &str,
    ) -> Result<()> {
        let pdir = self.profile_dir(profile.id);
        let current = pdir.join("saves");
        let fresh = pdir.join(format!("saves.new-{tx_id}"));
        let old = pdir.join(format!("saves.old-{tx_id}"));
        fs::create_dir_all(&fresh).ctx(&fresh)?;
        let staged = (|| -> Result<()> {
            for entry in files {
                let from = join_safe(source, &entry.name)?;
                let to = join_safe(&fresh, &entry.name)?;
                if copy_verified(&from, &to)? != entry.sha256 {
                    return Err(DualSaveError::Integrity(format!(
                        "{} changed while it was being saved to the profile",
                        entry.name
                    )));
                }
            }
            verify_files(&fresh, files)
        })();
        if let Err(err) = staged {
            remove_dir_all_quiet(&fresh);
            return Err(err);
        }
        if current.exists() {
            fs::rename(&current, &old).ctx(&current)?;
        }
        if let Err(err) = fs::rename(&fresh, &current) {
            if old.exists() {
                let _ = fs::rename(&old, &current);
            }
            remove_dir_all_quiet(&fresh);
            return Err(DualSaveError::Io {
                path: current,
                source: err,
            });
        }
        let mut updated = profile.clone();
        updated.manifest = files.to_vec();
        updated.last_updated = Some(Utc::now());
        if let Err(err) = self.save_profile(&updated) {
            remove_dir_all_quiet(&current);
            if old.exists() {
                let _ = fs::rename(&old, &current);
            }
            return Err(err);
        }
        remove_dir_all_quiet(&old);
        Ok(())
    }

    fn apply_set(&self, tx: &mut Journal, source: &Path, incoming: &[FileEntry]) -> Result<()> {
        let rules = self.rules().clone();
        validate_entries(incoming, &rules)?;
        fs::create_dir_all(&tx.staging).ctx(&tx.staging)?;
        for entry in incoming {
            let from = join_safe(source, &entry.name)?;
            if is_symlink(&from) {
                return Err(DualSaveError::UnsafePath(from.display().to_string()));
            }
            if !from.is_file() {
                return Err(DualSaveError::Validation(format!(
                    "missing source file {}",
                    entry.name
                )));
            }
            let to = join_safe(&tx.staging, &entry.name)?;
            if copy_verified(&from, &to)? != entry.sha256 {
                return Err(DualSaveError::Integrity(format!(
                    "{} does not match its recorded hash",
                    entry.name
                )));
            }
        }
        verify_files(&tx.staging, incoming)?;
        self.set_state(tx, TxState::Staged)?;

        let current = scan_save_set(&tx.target, &rules)?;
        if !current.issues.is_empty() {
            return Err(DualSaveError::Validation(current.issues.join("; ")));
        }
        fs::create_dir_all(&tx.displaced).ctx(&tx.displaced)?;
        tx.displaced_files = current.files.iter().map(|f| f.name.clone()).collect();
        tx.displaced_manifest = current.files.clone();
        self.set_state(tx, TxState::Displacing)?;
        for name in tx.displaced_files.clone() {
            let from = join_safe(&tx.target, &name)?;
            let to = join_safe(&tx.displaced, &name)?;
            fs::rename(&from, &to).ctx(&from)?;
        }
        self.set_state(tx, TxState::Displaced)?;

        self.set_state(tx, TxState::Placing)?;
        for (index, entry) in incoming.iter().enumerate() {
            if let Some(limit) = self.hooks.fail_after_placed {
                if index >= limit {
                    return Err(DualSaveError::Injected(format!(
                        "stopped after placing {index} file(s)"
                    )));
                }
            }
            tx.placed_files.push(entry.name.clone());
            self.persist(tx)?;
            let from = join_safe(&tx.staging, &entry.name)?;
            let to = join_safe(&tx.target, &entry.name)?;
            fs::rename(&from, &to).ctx(&from)?;
        }
        self.set_state(tx, TxState::Placed)?;

        verify_files(&tx.target, incoming)?;
        let after = scan_save_set(&tx.target, &rules)?;
        let expected: BTreeSet<&str> = incoming.iter().map(|e| e.name.as_str()).collect();
        let actual: BTreeSet<&str> = after.files.iter().map(|e| e.name.as_str()).collect();
        if expected != actual {
            return Err(DualSaveError::Integrity(
                "the active folder does not contain exactly the expected save files".to_string(),
            ));
        }
        self.set_state(tx, TxState::Verified)
    }

    fn precheck_active(&self) -> Result<(PathBuf, String, ScanReport)> {
        let target = self.target_dir()?;
        let identity = self.identity()?;
        let scan = scan_save_set(&target, self.rules())?;
        if !scan.issues.is_empty() {
            return Err(DualSaveError::Validation(scan.issues.join("; ")));
        }
        Ok((target, identity, scan))
    }

    pub fn switch_profile(&self, to: Uuid) -> Result<SwitchReport> {
        let _lock = self.acquire_lock()?;
        self.recover_locked()?;
        self.ensure_not_running()?;
        let (target, identity, active) = self.precheck_active()?;
        let incoming = self.load_profile(to)?;
        if incoming.rockstar_id != identity {
            return Err(DualSaveError::IdentityMismatch {
                expected: incoming.rockstar_id,
                actual: identity,
            });
        }
        self.verify_profile(to)?;
        let mut meta = self.load_meta();
        let tx = self.new_tx(TxKind::Switch, &target, meta.active_profile, Some(to));
        let from = meta.active_profile;

        self.run_tx(tx, |tx| {
            let mut backup_id = None;
            if !active.files.is_empty() {
                let label = from
                    .and_then(|id| self.load_profile(id).ok())
                    .map(|p| p.name)
                    .unwrap_or_else(|| "untracked active saves".to_string());
                let backup = self.create_backup(
                    &target,
                    &active.files,
                    BackupReason::PreSwitch,
                    from,
                    &identity,
                    &label,
                )?;
                tx.backup_id = Some(backup.id.clone());
                backup_id = Some(backup.id);
            }
            self.set_state(tx, TxState::BackedUp)?;

            if let Some(out_id) = from {
                if let Ok(outgoing) = self.load_profile(out_id) {
                    if outgoing.rockstar_id != identity {
                        tracing::warn!(
                            "active profile {} belongs to another Rockstar profile; its saves were not updated",
                            outgoing.name
                        );
                    } else if !active.files.is_empty() {
                        let saves = self.profile_saves_dir(outgoing.id);
                        let snapshot = scan_save_set(&saves, self.rules())?;
                        if !snapshot.files.is_empty() {
                            self.create_backup(
                                &saves,
                                &snapshot.files,
                                BackupReason::ProfileSnapshot,
                                Some(outgoing.id),
                                &outgoing.rockstar_id,
                                &outgoing.name,
                            )?;
                        }
                        self.replace_profile_saves(&outgoing, &target, &active.files, &tx.id)?;
                    }
                }
            }
            self.set_state(tx, TxState::OutgoingSaved)?;

            let incoming = self.load_profile(to)?;
            self.verify_profile(to)?;
            let source = self.profile_saves_dir(to);
            self.apply_set(tx, &source, &incoming.manifest)?;

            let mut played = self.load_profile(to)?;
            played.last_played = Some(Utc::now());
            self.save_profile(&played)?;
            meta.active_profile = Some(to);
            self.save_meta(&meta)?;

            Ok(SwitchReport {
                backup_id,
                files: incoming.manifest.len(),
                from,
                to: Some(to),
            })
        })
    }

    pub fn restore_backup(&self, backup_id: &str) -> Result<SwitchReport> {
        safe_file_name(backup_id)?;
        let _lock = self.acquire_lock()?;
        self.recover_locked()?;
        self.ensure_not_running()?;
        let (target, identity, active) = self.precheck_active()?;
        let backup = self.load_backup(backup_id)?;
        if backup.rockstar_id != identity {
            return Err(DualSaveError::IdentityMismatch {
                expected: backup.rockstar_id,
                actual: identity,
            });
        }
        self.verify_backup(backup_id)?;
        let meta = self.load_meta();
        let tx = self.new_tx(
            TxKind::Restore,
            &target,
            meta.active_profile,
            meta.active_profile,
        );

        self.run_tx(tx, |tx| {
            let mut pre_id = None;
            if !active.files.is_empty() {
                let created = self.create_backup(
                    &target,
                    &active.files,
                    BackupReason::PreRestore,
                    meta.active_profile,
                    &identity,
                    "before restore",
                )?;
                tx.backup_id = Some(created.id.clone());
                pre_id = Some(created.id);
            }
            self.set_state(tx, TxState::BackedUp)?;
            let source = self.backup_dir(backup_id).join("files");
            self.apply_set(tx, &source, &backup.files)?;
            Ok(SwitchReport {
                backup_id: pre_id,
                files: backup.files.len(),
                from: meta.active_profile,
                to: meta.active_profile,
            })
        })
    }
}
