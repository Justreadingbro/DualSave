use crate::backups::BackupMeta;
use crate::context::{GameContext, GameMeta};
use crate::games::{discover_profile_dirs, RockstarProfileDir};
use crate::profiles::ProfileMeta;
use crate::saves::{scan_save_set, ScanReport};
use std::path::PathBuf;

pub struct Snapshot {
    pub profiles: Vec<ProfileMeta>,
    pub profile_error: Option<String>,
    pub backups: Vec<BackupMeta>,
    pub meta: GameMeta,
    pub discovered: Vec<RockstarProfileDir>,
    pub install: Option<PathBuf>,
    pub identity: Option<String>,
    pub scan: Option<ScanReport>,
    pub scan_error: Option<String>,
}

pub fn gather(context: &GameContext, extra_roots: &[PathBuf]) -> Snapshot {
    let (profiles, profile_error) = match context.list_profiles() {
        Ok(list) => (list, None),
        Err(err) => (Vec::new(), Some(err.to_string())),
    };
    let rules = context.adapter.definition().save_rules.clone();
    let mut roots = context.adapter.discover_save_roots();
    roots.extend(extra_roots.iter().filter(|p| p.is_dir()).cloned());
    roots.sort();
    roots.dedup();
    let (scan, scan_error) = match context.target_dir() {
        Ok(target) => match scan_save_set(&target, &rules) {
            Ok(report) => (Some(report), None),
            Err(err) => (None, Some(err.to_string())),
        },
        Err(_) => (None, None),
    };
    Snapshot {
        profiles,
        profile_error,
        backups: context.list_backups(),
        meta: context.load_meta(),
        discovered: discover_profile_dirs(&roots, &rules),
        install: context.adapter.discover_install(),
        identity: context.identity().ok(),
        scan,
        scan_error,
    }
}
