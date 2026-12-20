<div align="center">

# DualSave

### Independent game profiles. One shared PC.

A lightweight Windows desktop application for managing separate **Grand Theft Auto V Legacy** save profiles.

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4?logo=windows&logoColor=white)](#compatibility)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/interface-egui-blue)](https://github.com/emilk/egui)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)

**[Download](https://github.com/Justreadingbro/DualSave/releases)** · **[Report a Bug](https://github.com/Justreadingbro/DualSave/issues)** · **[Source Code](https://github.com/Justreadingbro/DualSave)**

</div>

---

<!--
  Recommended:
  Add real application screenshots to /screenshots and uncomment this section.
  Use GitHub image paths, for example:
  ![DualSave dashboard](screenshots/dashboard.png)
-->

## What is DualSave?

Sharing a PC shouldn't mean sharing a game save.

DualSave gives each player a separate profile for GTA V Legacy. Create profiles, switch between them, preserve previous saves, and recover from interrupted operations—all from one desktop interface.

It is built with **Rust** and **egui**, with an emphasis on safe file handling and predictable profile switching.

## At a glance

| | |
|---|---|
| **Supported game** | Grand Theft Auto V Legacy |
| **Operating system** | Windows 10 / 11 (64-bit) |
| **Supported launchers** | Steam and Rockstar Games Launcher |
| **Technology** | Rust · egui |
| **Storage** | Local application data |
| **License** | Apache License 2.0 |

## Features

### Profiles, without the file juggling

- Create and manage multiple named player profiles.
- Import existing profiles from folders.
- Save current game progress as a profile.
- Switch profiles from the application.
- Rename, edit, export, bind, and delete profiles.
- Keep each player's save state separate.

### Backups and recovery

- Create verified backups before profile switching.
- Browse, verify, and restore previous backups.
- Use transaction-based switching to avoid partially applied operations.
- Roll back when a switching operation fails.
- Recover interrupted operations using a persistent transaction journal.
- Verify file hashes to detect unexpected changes.

### Safety by design

- Refuses to switch profiles while the game is running.
- Prevents overlapping save operations.
- Rejects symbolic links in managed save locations.
- Limits managed files to the GTA save-file pattern `SGTA*`.
- Does not modify game executables or Rockstar authentication files.

### A focused desktop interface

- Dark and light themes.
- Profile dashboard with descriptions and visual identification.
- Animated navigation and interface elements.
- Notifications and confirmation dialogs.
- Keyboard shortcuts for navigation and rescanning.

## Screenshots

> **Add screenshots here before publishing.** A few clear screenshots make a project page much easier to understand than a long feature list.

Suggested images:

| Screenshot | Suggested file |
|---|---|
| Main dashboard | `screenshots/dashboard.png` |
| Profile management | `screenshots/profiles.png` |
| Backup and restore | `screenshots/backups.png` |

When the images are ready, replace this note with:

```markdown
<div align="center">
  <img src="screenshots/dashboard.png" alt="DualSave dashboard" width="850">
  <p><em>DualSave profile dashboard</em></p>
</div>
```

## Compatibility

| Game | Status |
|---|---|
| Grand Theft Auto V Legacy | **Supported** |
| Grand Theft Auto V Enhanced | Not implemented |
| Other games | Not currently supported |

**Launcher support:** Steam and Rockstar Games Launcher for GTA V Legacy. Rockstar profile folders can be discovered automatically or selected manually.

Epic Games, GOG, Xbox, and other launchers are not currently supported.

## Download and run

1. Open **[GitHub Releases](https://github.com/Justreadingbro/DualSave/releases)**.
2. Download the latest Windows release.
3. Extract the archive.
4. Run `DualSave.exe`.

No game modification or additional account registration is required.

## Data and privacy

DualSave is designed to work locally. Its core functionality does not require an internet connection.

- No telemetry or analytics.
- No account registration.
- No tracking.
- No personal-data collection or transmission by the application.

Application configuration, logs, transaction journals, profiles, and backups are stored locally under:

```text
%APPDATA%\DualSave\
```

The backup directory can be changed in application settings.

## Resource usage

Observed idle usage during testing:

| Resource | Observation |
|---|---:|
| CPU | 0% (typically rounded by Windows Task Manager) |
| Memory | Approximately 50 MB |
| Network | No activity observed |

These are observations, not performance guarantees. Actual usage varies with hardware and application activity.

## Build from source

### Requirements

- Windows 10 or 11 (64-bit)
- Rust stable toolchain
- Microsoft C++ Build Tools (MSVC)
- Windows SDK

### Build

```bash
cargo build --release
```

### Run tests

```bash
cargo test
```

### Run the application

```bash
cargo run --release
```

The release executable is generated at:

```text
target\release\dualsave.exe
```

## Important notes

### Rockstar cloud synchronization

Rockstar cloud synchronization operates independently of DualSave. It may overwrite or conflict with locally selected save profiles. DualSave does not disable or control cloud synchronization.

### Protect important saves

DualSave includes backup verification, transaction recovery, and rollback mechanisms. However, keep independent copies of important game saves.

## License

DualSave is distributed under the [Apache License 2.0](LICENSE).

You may use, modify, and redistribute the software under the terms of the license. Modifications must comply with its applicable attribution and change-notice requirements.

Copyright © 2026 Justreadingbro.

## Disclaimer

DualSave is an independent community project. It is not affiliated with, endorsed by, or sponsored by Rockstar Games, Take-Two Interactive, Valve, Steam, or Nexus Mods. All trademarks belong to their respective owners.

---

<div align="center">

**DualSave** · Your saves. Your profiles. Your control.

</div>
