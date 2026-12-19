# DualSave

Independent game profiles for people who share one PC. Written in Rust with egui/eframe for Windows 10/11 x64. MIT licensed.

DualSave is an independent project. It is not affiliated with, endorsed by or sponsored by Rockstar Games, Take-Two Interactive, Valve/Steam or Nexus Mods.

> **Status: source complete, compilation and tests pending.** The code was written in an environment without a Rust toolchain, so it has never been compiled or run. Expect to fix a handful of compile errors on the first `cargo build`. See `HANDOFF.md`.

## Features

- GTA V Legacy adapter (Steam launch, Rockstar Games Launcher sign-in, `GTA5.exe` detection)
- Rockstar profile folder discovery plus manual folder selection
- Named player profiles, each bound to one Rockstar profile folder
- Import from folder, save current saves as profile, export, rename, delete (a backup is always kept)
- Transactional profile switching with journal, hash verification, automatic rollback and crash recovery
- Timestamped, verified backups with browsing, verification and restore
- Switching and restoring are refused while the game runs, and while another operation is in progress
- Generic `GameDefinition` / `GameAdapter` architecture for future games
- No telemetry, no network access

## Safety model

Switching a profile runs these steps and rolls back automatically if any fail:

1. Refuse if the game is running or another operation holds the lock.
2. Validate the profile (every file is hashed against its manifest) and the active folder.
3. Back up the active save set and verify the backup.
4. Snapshot the outgoing profile's previous state, then store the active saves as that profile's latest.
5. Stage the incoming files inside the save folder, verify hashes.
6. Move the active save files aside, move staged files into place, verify the final set.
7. Update active-profile metadata only after verification, then commit the journal.

A journal in `%APPDATA%\DualSave\transactions` lets DualSave undo an interrupted switch on next start. Only files named `SGTA*` are ever touched. Symbolic links are refused. Executables and Rockstar authentication files are never modified.

## Known limitations

- **Rockstar cloud saves.** Cloud sync can overwrite or conflict with the locally selected profile. DualSave does not control or disable it, and never touches launcher account settings. If a sync replaces your saves, restore the pre-switch backup.
- Only GTA V Legacy is implemented. Epic, GOG, Xbox and generic launchers are declared in the architecture but return "not implemented".
- Profiles are bound to a Rockstar profile folder. Moving a profile to another account requires an explicit "Bind to current" confirmation.

## Build

Requires Rust stable (1.76+) and the MSVC toolchain on Windows.

```
cargo build --release
```

The portable executable is `target\release\dualsave.exe` (the C runtime is linked statically, see `.cargo/config.toml`).

## Test

```
cargo test
```

Tests use temporary directories only and never touch real GTA V saves.

## Data layout

```
%APPDATA%\DualSave\
  config.json
  logs\
  transactions\<game-id>\
  games\gta5-legacy\
    metadata.json
    profiles\<profile-uuid>\{metadata.json, saves\}
    backups\<timestamp>-<reason>-<id>\{backup.json, files\}
```

The backup directory can be moved in Settings.

## Adding a game

Implement `GameAdapter` (see `src/games.rs`), describe the game with a `GameDefinition` (launcher, process names, save rules), and register it in `GameRegistry::builtin()`.

## Support

Optional donations: Ko-fi link to be added by the maintainer.
THIS IS UI OVERHAUL VERSION