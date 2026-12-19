use crate::error::{DualSaveError, IoCtx, Result};
use crate::fsutil::{is_symlink, safe_file_name, sha256_file};
use crate::games::SaveRules;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const WORK_DIR_PREFIX: &str = ".dualsave-";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Default)]
pub struct ScanReport {
    pub files: Vec<FileEntry>,
    pub unexpected: Vec<String>,
    pub issues: Vec<String>,
}

impl ScanReport {
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

pub fn scan_save_set(dir: &Path, rules: &SaveRules) -> Result<ScanReport> {
    let mut report = ScanReport::default();
    if !dir.exists() {
        return Ok(report);
    }
    if is_symlink(dir) {
        return Err(DualSaveError::UnsafePath(format!(
            "{} is a symbolic link",
            dir.display()
        )));
    }
    for entry in fs::read_dir(dir).ctx(dir)? {
        let entry = entry.ctx(dir)?;
        let path = entry.path();
        let name = match entry.file_name().into_string() {
            Ok(n) => n,
            Err(raw) => {
                report.unexpected.push(format!("{raw:?}"));
                continue;
            }
        };
        if name.starts_with(WORK_DIR_PREFIX) {
            continue;
        }
        let meta = fs::symlink_metadata(&path).ctx(&path)?;
        if meta.file_type().is_symlink() {
            report.issues.push(format!("{name} is a symbolic link"));
            continue;
        }
        if meta.is_dir() {
            report.unexpected.push(format!("{name}/"));
            continue;
        }
        if !rules.matches(&name) {
            report.unexpected.push(name);
            continue;
        }
        if meta.len() == 0 {
            report.issues.push(format!("{name} is empty"));
            continue;
        }
        if meta.len() > rules.max_file_bytes {
            report.issues.push(format!("{name} is unexpectedly large"));
            continue;
        }
        report.files.push(FileEntry {
            size: meta.len(),
            sha256: sha256_file(&path)?,
            name,
        });
    }
    report.files.sort_by(|a, b| a.name.cmp(&b.name));
    report.unexpected.sort();
    report.issues.sort();
    Ok(report)
}

pub fn verify_files(dir: &Path, entries: &[FileEntry]) -> Result<()> {
    for entry in entries {
        safe_file_name(&entry.name)?;
        let path = dir.join(&entry.name);
        let meta = fs::symlink_metadata(&path)
            .map_err(|_| DualSaveError::Validation(format!("missing file {}", entry.name)))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(DualSaveError::UnsafePath(path.display().to_string()));
        }
        if meta.len() != entry.size {
            return Err(DualSaveError::Integrity(format!(
                "size mismatch for {}",
                entry.name
            )));
        }
        if sha256_file(&path)? != entry.sha256 {
            return Err(DualSaveError::Integrity(format!(
                "hash mismatch for {}",
                entry.name
            )));
        }
    }
    Ok(())
}

pub fn validate_entries(entries: &[FileEntry], rules: &SaveRules) -> Result<()> {
    for entry in entries {
        safe_file_name(&entry.name)?;
        if !rules.matches(&entry.name) {
            return Err(DualSaveError::Validation(format!(
                "{} is not a valid save file name",
                entry.name
            )));
        }
    }
    Ok(())
}
