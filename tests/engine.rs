mod common;

use common::*;
use dualsave::backups::BackupReason;
use dualsave::config::AppConfig;
use dualsave::context::Hooks;
use dualsave::error::DualSaveError;
use dualsave::fsutil::{join_safe, safe_file_name};
use dualsave::storage::AppPaths;
use std::fs;
use std::sync::atomic::Ordering;
use uuid::Uuid;

fn two_profiles(e: &Env) -> (Uuid, Uuid) {
    write_saves(
        &e.target,
        &[("SGTA50000", "alpha-1"), ("SGTA50001", "alpha-2")],
    );
    let a = e.ctx.import_from_active("Alpha").unwrap();
    let source = e.tmp.path().join("beta_src");
    write_saves(&source, &[("SGTA50000", "beta-1"), ("SGTA50002", "beta-3")]);
    let b = e.ctx.import_from_dir("Beta", &source, IDENTITY).unwrap();
    (a.id, b.id)
}

#[test]
fn creates_and_lists_profiles() {
    let e = env();
    let p = e.ctx.create_profile("Pritam", IDENTITY).unwrap();
    let list = e.ctx.list_profiles().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, p.id);
    assert!(matches!(
        e.ctx.create_profile("pritam", IDENTITY),
        Err(DualSaveError::DuplicateName(_))
    ));
    assert!(matches!(
        e.ctx.create_profile("   ", IDENTITY),
        Err(DualSaveError::InvalidName(_))
    ));
}

#[test]
fn imports_only_valid_save_files() {
    let e = env();
    let src = e.tmp.path().join("src");
    write_saves(
        &src,
        &[
            ("SGTA50000", "one"),
            ("SGTA50001", "two"),
            ("pc_settings.bin", "x"),
        ],
    );
    let p = e.ctx.import_from_dir("Imported", &src, IDENTITY).unwrap();
    assert_eq!(p.manifest.len(), 2);
    let stored = read_set(&e.ctx.profile_saves_dir(p.id));
    assert_eq!(stored, set(&[("SGTA50000", "one"), ("SGTA50001", "two")]));
    assert!(!e
        .ctx
        .profile_saves_dir(p.id)
        .join("pc_settings.bin")
        .exists());
}

#[test]
fn import_rejects_folder_without_saves() {
    let e = env();
    let src = e.tmp.path().join("empty");
    write_saves(&src, &[("notes.txt", "hello")]);
    assert!(matches!(
        e.ctx.import_from_dir("Nothing", &src, IDENTITY),
        Err(DualSaveError::Validation(_))
    ));
    assert!(e.ctx.list_profiles().unwrap().is_empty());
}

#[test]
fn backup_and_restore_round_trip() {
    let e = env();
    write_saves(
        &e.target,
        &[("SGTA50000", "original"), ("SGTA50001", "second")],
    );
    let backup = e.ctx.manual_backup(BackupReason::Manual).unwrap();
    e.ctx.verify_backup(&backup.id).unwrap();
    clear_saves(&e.target);
    write_saves(
        &e.target,
        &[("SGTA50000", "changed"), ("SGTA50009", "extra")],
    );
    e.ctx.restore_backup(&backup.id).unwrap();
    assert_eq!(
        read_set(&e.target),
        set(&[("SGTA50000", "original"), ("SGTA50001", "second")])
    );
    let reasons: Vec<_> = e.ctx.list_backups().iter().map(|b| b.reason).collect();
    assert!(reasons.contains(&BackupReason::PreRestore));
    assert!(work_dirs(&e.target).is_empty());
}

#[test]
fn backup_detects_tampering() {
    let e = env();
    write_saves(&e.target, &[("SGTA50000", "original")]);
    let backup = e.ctx.manual_backup(BackupReason::Manual).unwrap();
    let file = e.ctx.backup_dir(&backup.id).join("files").join("SGTA50000");
    fs::write(&file, "tampered").unwrap();
    assert!(e.ctx.verify_backup(&backup.id).is_err());
    assert!(e.ctx.restore_backup(&backup.id).is_err());
    assert_eq!(read_set(&e.target), set(&[("SGTA50000", "original")]));
}

#[test]
fn switches_between_profiles_and_preserves_progress() {
    let e = env();
    let (a, b) = two_profiles(&e);
    e.ctx.switch_profile(a).unwrap();
    assert_eq!(e.ctx.load_meta().active_profile, Some(a));
    write_saves(&e.target, &[("SGTA50000", "alpha-progress")]);

    let report = e.ctx.switch_profile(b).unwrap();
    assert!(report.backup_id.is_some());
    assert_eq!(
        read_set(&e.target),
        set(&[("SGTA50000", "beta-1"), ("SGTA50002", "beta-3")])
    );
    assert_eq!(e.ctx.load_meta().active_profile, Some(b));

    e.ctx.switch_profile(a).unwrap();
    assert_eq!(
        read_set(&e.target),
        set(&[("SGTA50000", "alpha-progress"), ("SGTA50001", "alpha-2")])
    );
    assert!(work_dirs(&e.target).is_empty());
}

#[test]
fn switch_keeps_unrelated_files() {
    let e = env();
    let (a, _b) = two_profiles(&e);
    write_saves(&e.target, &[("pc_settings.bin", "settings")]);
    e.ctx.switch_profile(a).unwrap();
    assert_eq!(
        fs::read_to_string(e.target.join("pc_settings.bin")).unwrap(),
        "settings"
    );
}

#[test]
fn failed_copy_rolls_back_everything() {
    let e = env();
    let (a, b) = two_profiles(&e);
    e.ctx.switch_profile(a).unwrap();
    let before = read_set(&e.target);
    let mut failing = e.ctx.clone();
    failing.hooks = Hooks {
        fail_after_placed: Some(1),
        simulate_crash: false,
    };
    let err = failing.switch_profile(b).unwrap_err();
    assert!(matches!(err, DualSaveError::Injected(_)));
    assert_eq!(read_set(&e.target), before);
    assert_eq!(e.ctx.load_meta().active_profile, Some(a));
    assert!(work_dirs(&e.target).is_empty());
}

#[test]
fn missing_profile_file_blocks_switch() {
    let e = env();
    let (a, b) = two_profiles(&e);
    e.ctx.switch_profile(a).unwrap();
    fs::remove_file(e.ctx.profile_saves_dir(b).join("SGTA50002")).unwrap();
    let before = read_set(&e.target);
    assert!(e.ctx.switch_profile(b).is_err());
    assert_eq!(read_set(&e.target), before);
}

#[test]
fn tampered_profile_file_blocks_switch() {
    let e = env();
    let (a, b) = two_profiles(&e);
    e.ctx.switch_profile(a).unwrap();
    fs::write(e.ctx.profile_saves_dir(b).join("SGTA50000"), "corrupted").unwrap();
    assert!(matches!(
        e.ctx.switch_profile(b),
        Err(DualSaveError::Integrity(_))
    ));
}

#[test]
fn corrupt_profile_metadata_is_rebuilt_and_quarantined() {
    let e = env();
    let (a, _b) = two_profiles(&e);
    fs::write(e.ctx.profile_meta_path(a), "{ not json").unwrap();
    let rebuilt = e.ctx.load_profile(a).unwrap();
    assert_eq!(rebuilt.rockstar_id, "unknown");
    assert_eq!(rebuilt.manifest.len(), 2);
    assert!(rebuilt.name.starts_with("Recovered"));
    let quarantined = fs::read_dir(e.ctx.profile_dir(a))
        .unwrap()
        .flatten()
        .any(|f| f.file_name().to_string_lossy().contains(".corrupt-"));
    assert!(quarantined);
    assert!(matches!(
        e.ctx.switch_profile(a),
        Err(DualSaveError::IdentityMismatch { .. })
    ));
}

#[test]
fn corrupt_config_falls_back_to_defaults() {
    let tmp = tempfile::TempDir::new().unwrap();
    let paths = AppPaths::new(tmp.path());
    fs::write(paths.config_file(), "garbage").unwrap();
    let cfg = AppConfig::load(&paths).unwrap();
    assert!(cfg.auto_backup);
    assert!(!paths.config_file().exists());
}

#[test]
fn corrupt_game_metadata_falls_back_to_defaults() {
    let e = env();
    fs::write(e.ctx.paths.game_meta_file(e.ctx.game_id()), "][").unwrap();
    let meta = e.ctx.load_meta();
    assert!(meta.target_dir.is_none());
}

#[test]
fn path_validation_rejects_unsafe_names() {
    for bad in [
        "",
        "..",
        ".",
        "a/b",
        "a\\b",
        "C:evil",
        "SGTA 1",
        ".hidden",
        "trail.",
        "SGTA\u{0}",
    ] {
        assert!(safe_file_name(bad).is_err(), "{bad:?} should be rejected");
    }
    assert!(safe_file_name("SGTA50000").is_ok());
    let base = std::path::Path::new("/tmp/base");
    assert!(join_safe(base, "../escape").is_err());
    assert!(join_safe(base, "SGTA50000").is_ok());
}

#[test]
fn game_running_blocks_changes() {
    let e = env();
    let (a, _b) = two_profiles(&e);
    write_saves(&e.target, &[("SGTA50000", "live")]);
    e.running.store(true, Ordering::SeqCst);
    assert!(matches!(
        e.ctx.switch_profile(a),
        Err(DualSaveError::GameRunning(_))
    ));
    assert!(matches!(
        e.ctx.manual_backup(BackupReason::Manual),
        Err(DualSaveError::GameRunning(_))
    ));
    assert_eq!(read_set(&e.target).get("SGTA50000").unwrap(), "live");
    e.running.store(false, Ordering::SeqCst);
    assert!(e.ctx.switch_profile(a).is_ok());
}

#[test]
fn interrupted_transaction_is_recovered() {
    let e = env();
    let (a, b) = two_profiles(&e);
    e.ctx.switch_profile(a).unwrap();
    let before = read_set(&e.target);
    let mut crashing = e.ctx.clone();
    crashing.hooks = Hooks {
        fail_after_placed: Some(1),
        simulate_crash: true,
    };
    assert!(crashing.switch_profile(b).is_err());
    assert_ne!(read_set(&e.target), before);
    assert!(!work_dirs(&e.target).is_empty());

    let notes = e.ctx.recover_interrupted().unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(read_set(&e.target), before);
    assert!(work_dirs(&e.target).is_empty());
    assert!(e.ctx.recover_interrupted().unwrap().is_empty());
}

#[test]
fn concurrent_operations_are_refused() {
    let e = env();
    let (a, _b) = two_profiles(&e);
    let held = e.ctx.acquire_lock().unwrap();
    assert!(matches!(e.ctx.switch_profile(a), Err(DualSaveError::Busy)));
    assert!(matches!(e.ctx.acquire_lock(), Err(DualSaveError::Busy)));
    drop(held);
    assert!(e.ctx.switch_profile(a).is_ok());
}

#[test]
fn stale_lock_from_dead_process_is_cleared() {
    let e = env();
    let (a, _b) = two_profiles(&e);
    let dir = e.ctx.transactions_dir();
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("operation.lock"), "4000000000").unwrap();
    assert!(e.ctx.switch_profile(a).is_ok());
}

#[test]
fn profile_bound_to_other_rockstar_folder_is_refused() {
    let e = env();
    let src = e.tmp.path().join("other");
    write_saves(&src, &[("SGTA50000", "other")]);
    let p = e.ctx.import_from_dir("Other", &src, "FFFF0000").unwrap();
    write_saves(&e.target, &[("SGTA50000", "mine")]);
    assert!(matches!(
        e.ctx.switch_profile(p.id),
        Err(DualSaveError::IdentityMismatch { .. })
    ));
    assert_eq!(read_set(&e.target), set(&[("SGTA50000", "mine")]));
}

#[test]
fn deleting_profile_keeps_a_backup() {
    let e = env();
    let (a, _b) = two_profiles(&e);
    e.ctx.delete_profile(a).unwrap();
    assert!(e.ctx.list_profiles().unwrap().iter().all(|p| p.id != a));
    let kept = e
        .ctx
        .list_backups()
        .into_iter()
        .find(|b| b.profile_id == Some(a) && b.reason == BackupReason::PreDelete)
        .expect("pre-delete backup");
    e.ctx.verify_backup(&kept.id).unwrap();
}

#[test]
fn deleting_active_profile_clears_active_marker() {
    let e = env();
    let (a, _b) = two_profiles(&e);
    e.ctx.switch_profile(a).unwrap();
    e.ctx.delete_profile(a).unwrap();
    assert_eq!(e.ctx.load_meta().active_profile, None);
}

#[test]
fn export_then_import_preserves_hashes() {
    let e = env();
    let (a, _b) = two_profiles(&e);
    let out = e.tmp.path().join("exports");
    fs::create_dir_all(&out).unwrap();
    let exported = e.ctx.export_profile(a, &out).unwrap();
    assert!(exported.join("dualsave-profile.json").is_file());
    let original = e.ctx.load_profile(a).unwrap();
    let again = e
        .ctx
        .import_from_dir("Alpha copy", &exported, IDENTITY)
        .unwrap();
    assert_eq!(original.manifest, again.manifest);
}

#[test]
fn pruning_keeps_newest_and_last_known_good_per_profile() {
    let e = env();
    let (a, b) = two_profiles(&e);
    e.ctx.switch_profile(a).unwrap();
    e.ctx.switch_profile(b).unwrap();
    let mut small = e.ctx.clone();
    small.keep_backups = 1;
    for _ in 0..4 {
        write_saves(&e.target, &[("SGTA50000", "tick")]);
        small.manual_backup(BackupReason::Manual).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let remaining = small.list_backups();
    assert!(remaining.iter().any(|x| x.profile_id == Some(a)));
    assert!(remaining.iter().any(|x| x.profile_id == Some(b)));
    assert!(remaining.len() < 8);
}

#[test]
fn switching_with_untracked_active_saves_creates_backup() {
    let e = env();
    let src = e.tmp.path().join("fresh");
    write_saves(&src, &[("SGTA50000", "new-player")]);
    let p = e.ctx.import_from_dir("New", &src, IDENTITY).unwrap();
    write_saves(&e.target, &[("SGTA50000", "untracked-progress")]);
    let report = e.ctx.switch_profile(p.id).unwrap();
    let id = report.backup_id.expect("backup of untracked saves");
    e.ctx.verify_backup(&id).unwrap();
    assert_eq!(read_set(&e.target), set(&[("SGTA50000", "new-player")]));
    let backup_dir = e.ctx.backup_dir(&id).join("files");
    assert_eq!(
        read_set(&backup_dir),
        set(&[("SGTA50000", "untracked-progress")])
    );
}

#[test]
fn update_profile_sets_name_and_description() {
    let e = env();
    let (a, b) = two_profiles(&e);
    e.ctx
        .update_profile(a, "Alpha Prime", "Story mode, 80% complete")
        .unwrap();
    let list = e.ctx.list_profiles().unwrap();
    let alpha = list.iter().find(|p| p.id == a).unwrap();
    assert_eq!(alpha.name, "Alpha Prime");
    assert_eq!(alpha.description, "Story mode, 80% complete");
    assert_eq!(alpha.manifest.len(), 2);
    assert!(matches!(
        e.ctx.update_profile(a, "beta", ""),
        Err(DualSaveError::DuplicateName(_))
    ));
    assert!(e.ctx.update_profile(b, "Beta", &"x".repeat(121)).is_err());
    assert!(e.ctx.update_profile(b, "Beta", "bad\nline").is_err());
}

#[test]
fn legacy_profile_metadata_without_description_still_loads() {
    let e = env();
    let (a, _) = two_profiles(&e);
    let path = e.ctx.profile_meta_path(a);
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    value.as_object_mut().unwrap().remove("description");
    fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
    let loaded = e.ctx.load_profile(a).unwrap();
    assert_eq!(loaded.name, "Alpha");
    assert!(loaded.description.is_empty());
}

#[test]
fn snapshot_reflects_current_state() {
    let e = env();
    let (a, _) = two_profiles(&e);
    let snap = dualsave::snapshot::gather(&e.ctx, &[e.target.parent().unwrap().to_path_buf()]);
    assert_eq!(snap.profiles.len(), 2);
    assert_eq!(snap.identity.as_deref(), Some(IDENTITY));
    assert_eq!(snap.scan.as_ref().unwrap().files.len(), 2);
    assert!(snap.profile_error.is_none());
    assert!(snap.discovered.iter().any(|d| d.id == IDENTITY));
    assert!(snap.meta.active_profile.is_none() || snap.meta.active_profile == Some(a));
}
