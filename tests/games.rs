use dualsave::games::{discover_profile_dirs, GameAdapter, GameRegistry, Gta5Legacy, LauncherKind};
use std::fs;

#[test]
fn gta_definition_matches_specification() {
    let gta = Gta5Legacy::new();
    let def = gta.definition();
    assert_eq!(def.id, "gta5-legacy");
    assert!(def.process_names.iter().any(|n| n == "GTA5.exe"));
    assert!(matches!(
        def.launcher,
        LauncherKind::Steam { app_id: 271590 }
    ));
    assert!(def.save_rules.matches("SGTA50000"));
    assert!(def.save_rules.matches("sgta50001"));
    assert!(!def.save_rules.matches("pc_settings.bin"));
    assert!(!def.save_rules.matches("SGTA/../x"));
}

#[test]
fn registry_resolves_games() {
    let registry = GameRegistry::builtin();
    assert!(registry.get("gta5-legacy").is_some());
    assert!(registry.get("unknown-game").is_none());
}

#[test]
fn discovers_rockstar_profile_folders() {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = tmp.path().join("Profiles");
    fs::create_dir_all(root.join("AAAA1111")).unwrap();
    fs::create_dir_all(root.join("BBBB2222")).unwrap();
    fs::write(root.join("AAAA1111").join("SGTA50000"), "x").unwrap();
    fs::write(root.join("AAAA1111").join("pc_settings.bin"), "x").unwrap();
    let gta = Gta5Legacy::new();
    let found = discover_profile_dirs(&[root], &gta.definition().save_rules);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].id, "AAAA1111");
    assert_eq!(found[0].save_files, 1);
    assert_eq!(found[1].save_files, 0);
}
