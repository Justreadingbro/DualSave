use crate::backups::BackupReason;
use crate::context::GameContext;
use crate::error::{DualSaveError, IoCtx, Result};
use crate::fsutil::{
    copy_verified, is_symlink, join_safe, remove_dir_all_quiet, safe_file_name, write_json,
};
use crate::saves::{scan_save_set, validate_entries, verify_files, FileEntry};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProfileMeta {
    pub id: Uuid,
    pub name: String,
    pub rockstar_id: String,
    pub created: DateTime<Utc>,
    #[serde(default)]
    pub last_played: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_updated: Option<DateTime<Utc>>,
    #[serde(default)]
    pub manifest: Vec<FileEntry>,
    #[serde(default)]
    pub description: String,
}

impl ProfileMeta {
    pub fn total_bytes(&self) -> u64 {
        self.manifest.iter().map(|f| f.size).sum()
    }
}

pub const MAX_DESCRIPTION_CHARS: usize = 120;
pub const MAX_NAME_CHARS: usize = 40;

#[derive(Serialize, Deserialize)]
struct ExportInfo {
    name: String,
    exported: DateTime<Utc>,
    files: Vec<FileEntry>,
}

fn check_identity(id: &str) -> Result<()> {
    safe_file_name(id).map_err(|_| {
        DualSaveError::Validation(format!("{id:?} is not a valid Rockstar profile identifier"))
    })
}

impl GameContext {
    pub fn profiles_dir(&self) -> PathBuf {
        self.paths.profiles_dir(self.game_id())
    }

    pub fn profile_dir(&self, id: Uuid) -> PathBuf {
        self.profiles_dir().join(id.to_string())
    }

    pub fn profile_saves_dir(&self, id: Uuid) -> PathBuf {
        self.profile_dir(id).join("saves")
    }

    pub fn profile_meta_path(&self, id: Uuid) -> PathBuf {
        self.profile_dir(id).join("metadata.json")
    }

    pub fn save_profile(&self, profile: &ProfileMeta) -> Result<()> {
        write_json(&self.profile_meta_path(profile.id), profile)
    }

    pub fn list_profiles(&self) -> Result<Vec<ProfileMeta>> {
        let dir = self.profiles_dir();
        let mut out = Vec::new();
        if !dir.is_dir() {
            return Ok(out);
        }
        for entry in fs::read_dir(&dir).ctx(&dir)?.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Ok(id) = Uuid::parse_str(&name) else {
                continue;
            };
            match self.load_profile(id) {
                Ok(profile) => out.push(profile),
                Err(err) => tracing::warn!("skipping profile {name}: {err}"),
            }
        }
        out.sort_by_key(|p| p.name.to_lowercase());
        Ok(out)
    }

    pub fn load_profile(&self, id: Uuid) -> Result<ProfileMeta> {
        if !self.profile_dir(id).is_dir() {
            return Err(DualSaveError::ProfileNotFound(id));
        }
        match crate::fsutil::load_json_or_recover::<ProfileMeta>(&self.profile_meta_path(id))? {
            Some(profile) => Ok(profile),
            None => self.rebuild_profile(id),
        }
    }

    fn rebuild_profile(&self, id: Uuid) -> Result<ProfileMeta> {
        let saves = self.profile_saves_dir(id);
        fs::create_dir_all(&saves).ctx(&saves)?;
        let scan = scan_save_set(&saves, self.rules())?;
        let profile = ProfileMeta {
            id,
            name: format!("Recovered {}", &id.simple().to_string()[..8]),
            rockstar_id: "unknown".to_string(),
            created: Utc::now(),
            last_played: None,
            last_updated: None,
            manifest: scan.files,
            description: String::new(),
        };
        self.save_profile(&profile)?;
        tracing::warn!("rebuilt metadata for profile {id}");
        Ok(profile)
    }

    fn validate_name(&self, name: &str, except: Option<Uuid>) -> Result<String> {
        let name = name.trim().to_string();
        if name.is_empty()
            || name.chars().count() > MAX_NAME_CHARS
            || name.chars().any(|c| c.is_control())
        {
            return Err(DualSaveError::InvalidName(
                "use 1 to 40 printable characters".to_string(),
            ));
        }
        let clash = self
            .list_profiles()?
            .iter()
            .any(|p| Some(p.id) != except && p.name.to_lowercase() == name.to_lowercase());
        if clash {
            return Err(DualSaveError::DuplicateName(name));
        }
        Ok(name)
    }

    pub fn create_profile(&self, name: &str, rockstar_id: &str) -> Result<ProfileMeta> {
        let name = self.validate_name(name, None)?;
        check_identity(rockstar_id)?;
        let id = Uuid::new_v4();
        let saves = self.profile_saves_dir(id);
        fs::create_dir_all(&saves).ctx(&saves)?;
        let profile = ProfileMeta {
            id,
            name,
            rockstar_id: rockstar_id.to_string(),
            created: Utc::now(),
            last_played: None,
            last_updated: Some(Utc::now()),
            manifest: Vec::new(),
            description: String::new(),
        };
        if let Err(err) = self.save_profile(&profile) {
            remove_dir_all_quiet(&self.profile_dir(id));
            return Err(err);
        }
        Ok(profile)
    }

    pub fn import_from_dir(
        &self,
        name: &str,
        src: &Path,
        rockstar_id: &str,
    ) -> Result<ProfileMeta> {
        let name = self.validate_name(name, None)?;
        check_identity(rockstar_id)?;
        if is_symlink(src) || !src.is_dir() {
            return Err(DualSaveError::UnsafePath(src.display().to_string()));
        }
        let scan = scan_save_set(src, self.rules())?;
        if !scan.issues.is_empty() {
            return Err(DualSaveError::Validation(scan.issues.join("; ")));
        }
        if scan.files.is_empty() {
            return Err(DualSaveError::Validation(
                "no valid save files were found in that folder".to_string(),
            ));
        }
        let id = Uuid::new_v4();
        let saves = self.profile_saves_dir(id);
        fs::create_dir_all(&saves).ctx(&saves)?;
        let copied = (|| -> Result<()> {
            for entry in &scan.files {
                let from = join_safe(src, &entry.name)?;
                let to = join_safe(&saves, &entry.name)?;
                if copy_verified(&from, &to)? != entry.sha256 {
                    return Err(DualSaveError::Integrity(format!(
                        "{} changed while importing",
                        entry.name
                    )));
                }
            }
            verify_files(&saves, &scan.files)
        })();
        if let Err(err) = copied {
            remove_dir_all_quiet(&self.profile_dir(id));
            return Err(err);
        }
        let profile = ProfileMeta {
            id,
            name,
            rockstar_id: rockstar_id.to_string(),
            created: Utc::now(),
            last_played: None,
            last_updated: Some(Utc::now()),
            manifest: scan.files,
            description: String::new(),
        };
        if let Err(err) = self.save_profile(&profile) {
            remove_dir_all_quiet(&self.profile_dir(id));
            return Err(err);
        }
        Ok(profile)
    }

    pub fn import_from_active(&self, name: &str) -> Result<ProfileMeta> {
        let target = self.target_dir()?;
        let identity = self.identity()?;
        self.import_from_dir(name, &target, &identity)
    }

    pub fn verify_profile(&self, id: Uuid) -> Result<()> {
        let profile = self.load_profile(id)?;
        validate_entries(&profile.manifest, self.rules())?;
        verify_files(&self.profile_saves_dir(id), &profile.manifest)
    }

    pub fn export_profile(&self, id: Uuid, dest_parent: &Path) -> Result<PathBuf> {
        self.verify_profile(id)?;
        let profile = self.load_profile(id)?;
        let safe_name: String = profile
            .name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let dest = dest_parent.join(format!("{}-{}", safe_name, &id.simple().to_string()[..8]));
        if dest.exists() {
            return Err(DualSaveError::Validation(format!(
                "{} already exists",
                dest.display()
            )));
        }
        fs::create_dir_all(&dest).ctx(&dest)?;
        let saves = self.profile_saves_dir(id);
        let result = (|| -> Result<()> {
            for entry in &profile.manifest {
                let from = join_safe(&saves, &entry.name)?;
                let to = join_safe(&dest, &entry.name)?;
                copy_verified(&from, &to)?;
            }
            verify_files(&dest, &profile.manifest)?;
            write_json(
                &dest.join("dualsave-profile.json"),
                &ExportInfo {
                    name: profile.name.clone(),
                    exported: Utc::now(),
                    files: profile.manifest.clone(),
                },
            )
        })();
        if let Err(err) = result {
            remove_dir_all_quiet(&dest);
            return Err(err);
        }
        Ok(dest)
    }

    pub fn delete_profile(&self, id: Uuid) -> Result<()> {
        let _lock = self.acquire_lock()?;
        let profile = self.load_profile(id)?;
        let saves = self.profile_saves_dir(id);
        let scan = scan_save_set(&saves, self.rules())?;
        if !scan.files.is_empty() {
            self.create_backup(
                &saves,
                &scan.files,
                BackupReason::PreDelete,
                Some(id),
                &profile.rockstar_id,
                &profile.name,
            )?;
        }
        let mut meta = self.load_meta();
        if meta.active_profile == Some(id) {
            meta.active_profile = None;
            self.save_meta(&meta)?;
        }
        let dir = self.profile_dir(id);
        fs::remove_dir_all(&dir).ctx(&dir)
    }

    pub fn update_profile(&self, id: Uuid, name: &str, description: &str) -> Result<()> {
        let name = self.validate_name(name, Some(id))?;
        let description = description.trim().to_string();
        if description.chars().count() > MAX_DESCRIPTION_CHARS
            || description.chars().any(|c| c.is_control())
        {
            return Err(DualSaveError::InvalidName(format!(
                "description must be at most {MAX_DESCRIPTION_CHARS} printable characters"
            )));
        }
        let _lock = self.acquire_lock()?;
        let mut profile = self.load_profile(id)?;
        profile.name = name;
        profile.description = description;
        profile.last_updated = Some(Utc::now());
        self.save_profile(&profile)
    }

    pub fn rename_profile(&self, id: Uuid, name: &str) -> Result<()> {
        let name = self.validate_name(name, Some(id))?;
        let mut profile = self.load_profile(id)?;
        profile.name = name;
        self.save_profile(&profile)
    }

    pub fn rebind_profile(&self, id: Uuid, rockstar_id: &str) -> Result<()> {
        check_identity(rockstar_id)?;
        let _lock = self.acquire_lock()?;
        let mut profile = self.load_profile(id)?;
        profile.rockstar_id = rockstar_id.to_string();
        self.save_profile(&profile)?;
        let mut meta = self.load_meta();
        if meta.active_profile == Some(id) {
            meta.active_profile = None;
            self.save_meta(&meta)?;
        }
        Ok(())
    }

    pub(crate) fn recover_profile_residue(&self) -> Result<()> {
        let dir = self.profiles_dir();
        if !dir.is_dir() {
            return Ok(());
        }
        for entry in fs::read_dir(&dir).ctx(&dir)?.flatten() {
            let pdir = entry.path();
            let Ok(id) = Uuid::parse_str(&entry.file_name().to_string_lossy()) else {
                continue;
            };
            let Ok(inner) = fs::read_dir(&pdir) else {
                continue;
            };
            let mut news = Vec::new();
            let mut olds = Vec::new();
            for e in inner.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with("saves.new-") {
                    news.push(e.path());
                } else if n.starts_with("saves.old-") {
                    olds.push(e.path());
                }
            }
            for n in news {
                remove_dir_all_quiet(&n);
            }
            if olds.is_empty() {
                continue;
            }
            let saves = pdir.join("saves");
            let manifest = self
                .load_profile(id)
                .map(|p| p.manifest)
                .unwrap_or_default();
            let current_ok = saves.is_dir() && verify_files(&saves, &manifest).is_ok();
            if current_ok {
                for o in olds {
                    remove_dir_all_quiet(&o);
                }
                continue;
            }
            if let Some(old) = olds.iter().find(|o| verify_files(o, &manifest).is_ok()) {
                remove_dir_all_quiet(&saves);
                fs::rename(old, &saves).ctx(old)?;
                for o in olds.iter().filter(|o| *o != old) {
                    remove_dir_all_quiet(o);
                }
            } else {
                tracing::warn!(
                    "profile {id} has leftover save directories that match neither state; left untouched"
                );
            }
        }
        Ok(())
    }
}
