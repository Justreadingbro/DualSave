use crate::error::{DualSaveError, IoCtx, Result};
use chrono::Utc;
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub fn timestamp_id() -> String {
    Utc::now().format("%Y%m%dT%H%M%S%3f").to_string()
}

pub fn short_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..6].to_string()
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).ctx(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ctx(path)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect())
}

pub fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

pub fn safe_file_name(name: &str) -> Result<()> {
    let valid = !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if valid {
        Ok(())
    } else {
        Err(DualSaveError::UnsafePath(format!("{name:?}")))
    }
}

pub fn join_safe(base: &Path, name: &str) -> Result<PathBuf> {
    safe_file_name(name)?;
    let joined = base.join(name);
    ensure_within(base, &joined)?;
    Ok(joined)
}

pub fn ensure_within(base: &Path, path: &Path) -> Result<()> {
    let rel = path
        .strip_prefix(base)
        .map_err(|_| DualSaveError::UnsafePath(path.display().to_string()))?;
    if rel.components().all(|c| matches!(c, Component::Normal(_))) {
        Ok(())
    } else {
        Err(DualSaveError::UnsafePath(path.display().to_string()))
    }
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).ctx(parent)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut file = File::create(&tmp).ctx(&tmp)?;
        file.write_all(bytes).ctx(&tmp)?;
        file.sync_all().ctx(&tmp)?;
    }
    fs::rename(&tmp, path).ctx(path)
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|source| DualSaveError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    write_atomic(path, &bytes)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).ctx(path)?;
    serde_json::from_slice(&bytes).map_err(|source| DualSaveError::Json {
        path: path.to_path_buf(),
        source,
    })
}

pub fn load_json_or_recover<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(path).ctx(path)?;
    match serde_json::from_slice::<T>(&bytes) {
        Ok(value) => Ok(Some(value)),
        Err(err) => {
            let mut name = path
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_default();
            name.push(format!(".corrupt-{}", timestamp_id()));
            let quarantined = path.with_file_name(name);
            tracing::warn!(
                "metadata {} is corrupt ({err}); moved to {}",
                path.display(),
                quarantined.display()
            );
            fs::rename(path, &quarantined).ctx(path)?;
            Ok(None)
        }
    }
}

pub fn copy_verified(src: &Path, dst: &Path) -> Result<String> {
    let before = sha256_file(src)?;
    fs::copy(src, dst).ctx(dst)?;
    fs::OpenOptions::new()
        .write(true)
        .open(dst)
        .ctx(dst)?
        .sync_all()
        .ctx(dst)?;
    let after = sha256_file(dst)?;
    if before != after {
        return Err(DualSaveError::Integrity(format!(
            "copy of {} does not match its source",
            src.display()
        )));
    }
    Ok(after)
}

pub fn remove_dir_all_quiet(path: &Path) {
    if path.exists() {
        if let Err(err) = fs::remove_dir_all(path) {
            tracing::warn!("could not remove {}: {err}", path.display());
        }
    }
}
