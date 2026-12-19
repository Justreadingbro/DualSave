# HANDOFF

## Build status

- Compiled: **NO**. The authoring environment had no Rust toolchain and no network.
- Tests run: **NO**. Tests are written but have never been executed.
- `Cargo.lock` is **not** present; `cargo build` will generate it. Commit it afterwards.
- Dependency versions chosen from memory and not verified against the registry: eframe 0.29 (egui 0.29), sysinfo 0.30, rfd 0.14, tracing-subscriber 0.3, uuid 1, chrono 0.4, sha2 0.10, thiserror 1.

## Implemented (unverified until compiled)

- `games.rs`: `GameDefinition`, `GameAdapter`, `GameRegistry`, `Gta5Legacy` adapter, save-root/install discovery, Rockstar profile-folder discovery, `SaveRules`.
- `launchers.rs`: Steam URI launcher, executable launcher, Rockstar launcher lookup; Epic/GOG/Xbox return "not implemented".
- `process.rs`: `ProcessProbe` trait, sysinfo probe, background `Monitor`.
- `saves.rs`: scan/validate/verify save sets with SHA-256 manifests; symlink refusal.
- `profiles.rs`: create, import (folder / active saves), export, rename, rebind, delete (with backup), metadata recovery, residue recovery.
- `backups.rs`: verified backups, listing, verification, pruning (keeps newest N plus newest per profile), partial cleanup.
- `transactions.rs`: operation lock (stale-lock aware), journal, `switch_profile`, `restore_backup`, rollback, `recover_interrupted`, fault-injection `Hooks`.
- `app.rs` / `ui.rs`: egui interface with Dashboard, My Games, Profiles, Backups, Settings, About; background tasks; launch + monitor flow; cloud-save warning.
- Tests: `tests/engine.rs` (profile create/delete/import/export, backup/restore, switching, rollback, missing/tampered files, corrupt metadata, path validation, game-running guard, crash recovery, locking, identity mismatch, pruning), `tests/games.rs`.

## Structure

```
Cargo.toml  .cargo/config.toml  LICENSE  README.md  HANDOFF.md  CHANGELOG.md
CONTRIBUTING.md  SECURITY.md  .github/{workflows,ISSUE_TEMPLATE}  screenshots/
src/{lib,main,app,ui,config,context,error,fsutil,games,launchers,logging,process,profiles,saves,backups,storage,transactions}.rs
tests/{engine.rs,games.rs,common/mod.rs}
```

## Known risks / bugs to expect

- First compile will likely show errors, most probably in `app.rs` (egui 0.29 API details, closure borrows) and API-version mismatches (sysinfo, rfd, eframe `run_native` signature).
- `sha256`-based scans run on the UI thread inside `refresh()`; fine for small save sets, move to a task if slow.
- `fs::rename` of save files assumes staging/displaced folders live inside the save folder (same volume); this is intentional.
- Backups are not moved when the backup directory setting changes.
- Log level changes need a restart.

## Incomplete / not started

- No application icon or Windows resource metadata.
- No installer; portable exe only.
- Startup-with-Windows option is not implemented (Settings has "reopen last page" only).
- Post-exit and pre-launch actions are supported in the engine but GTA V defines none.
- Epic, GOG, Xbox, standalone-executable adapters beyond the generic launcher.

## Next tasks (in order)

1. `cargo build`; fix compile errors without changing behaviour.
2. `cargo test`; fix failures, especially `interrupted_transaction_is_recovered`, `pruning_keeps_newest_and_last_known_good_per_profile`, `stale_lock_from_dead_process_is_cleared`.
3. `cargo clippy` and `cargo fmt`; commit `Cargo.lock`.
4. Launch the GUI on Windows with a scratch copy of saves; exercise create/import/switch/restore/launch.
5. Build release exe, add icon, publish GitHub release.

## Technical decisions

- Save set = top-level files matching `SGTA*`; everything else in the Rockstar profile folder is never touched.
- Transaction work dirs live inside the save folder (`.dualsave-*`) so renames are same-volume; journal lives under `%APPDATA%\DualSave\transactions\<game>`.
- Any non-committed journal is rolled back on recovery (metadata is only updated before commit, so rollback is always consistent).
- Profiles carry `rockstar_id` (the Rockstar profile folder name); switching to a mismatching folder is refused. Rebuilt profiles get `unknown` and need an explicit rebind.
- Pre-switch backups are mandatory; the "automatic backup" setting only controls extra backups around launching/exit.
- Rockstar cloud sync is a documented limitation; DualSave never touches it.

## Continuation prompt

You are continuing the DualSave project (Rust, egui/eframe, Windows). Extract the ZIP, read HANDOFF.md and README.md, and inspect the existing source in `src/` and `tests/`. The code has been written but never compiled or tested. Do not recreate it. Run `cargo build`, fix compile errors in place, run `cargo test` and fix failures, then run `cargo fmt` and `cargo clippy`. Keep the save-safety behaviour (transactions, backups, rollback, identity checks) intact. Do not add explanatory comments to code. Report build and test results truthfully, update HANDOFF.md, and re-zip the project.
