DualSave

Independent game profiles. Safer save management. One shared PC.

DualSave is a lightweight Windows application for managing separate game profiles on shared PCs. It currently supports Grand Theft Auto V Legacy, allowing users to create, switch, back up, restore, and manage multiple Rockstar save profiles independently.

Built with Rust and egui, DualSave focuses on reliability, data integrity, and a clean desktop experience.

Features

Profile Management

- Create and manage multiple named player profiles.
- Import existing profiles from folders.
- Save the current game progress as a profile.
- Switch between profiles without manually moving save files.
- Rename, edit, export, bind, and delete profiles.
- Keep independent save states for different players.

Backup and Recovery

- Automatic verified backups before profile switching.
- Browse, verify, and restore previous backups.
- Transaction-based profile switching.
- Automatic rollback when a switching operation fails.
- Crash recovery using a persistent transaction journal.
- Hash verification to detect unexpected file changes.

Safety

- Refuses profile switching while the game is running.
- Prevents overlapping save operations.
- Refuses symbolic links in managed save locations.
- Only manages files matching the GTA V save-file pattern "SGTA*".
- Never modifies game executables or Rockstar authentication files.
- Maintains backups independently of the active profile.

Interface

- Modern dark and light themes.
- Responsive profile dashboard.
- Animated navigation and interface elements.
- Profile descriptions and visual identification.
- Integrated notifications and confirmation dialogs.
- Keyboard shortcuts for navigation and rescanning.

Supported Games

Game| Support
Grand Theft Auto V Legacy| Supported
Grand Theft Auto V Enhanced| Not implemented
Other games| Planned architecture; not implemented

Platform: Windows 10/11 (64-bit).

Launcher support: GTA V Legacy through Steam and Rockstar Games Launcher, with Rockstar profile folder discovery and manual folder selection.

Epic Games, GOG, Xbox and other launchers are not currently supported.

Resource Usage

DualSave is designed to remain lightweight.

Resource| Observed idle usage
CPU| 0% (typically rounded by Windows Task Manager)
RAM| Approximately 50 MB
Network| No network activity by design

These are observed idle figures, not guaranteed system-wide benchmarks. Actual usage may vary depending on hardware, background scans, display scaling and application activity.

Privacy

DualSave operates locally on your computer.

- No telemetry.
- No analytics or tracking.
- No account registration.
- No network connectivity required.
- No collection or transmission of personal data.

Your profiles, configuration, logs and backups remain on your local system.

Installation

Download the latest Windows release from the GitHub Releases section.

Extract the application and launch "DualSave.exe".

No game modification or external account service is required.

Building from Source

Requirements

- Windows 10/11 x64
- Rust stable toolchain
- MSVC C++ build tools
- Windows SDK

Build

cargo build --release

Run tests

cargo test

Run the application

cargo run --release

The release executable is generated at:

target\release\dualsave.exe

Data Storage

DualSave stores its application data under:

%APPDATA%\DualSave\

The directory contains:

- Application configuration
- Logs
- Transaction journals
- Game-specific profile data
- Save backups and metadata

The backup directory can be changed from the application settings.

Important Notes

Rockstar Cloud Saves

Rockstar cloud synchronization can overwrite or conflict with locally selected save profiles. DualSave does not manage or disable Rockstar cloud synchronization.

Always verify your backups before performing important save operations.

Save File Safety

Although DualSave includes backup, verification and rollback mechanisms, maintaining independent backups of important game saves is strongly recommended.

License

DualSave is licensed under the Apache License 2.0.

You are free to use, modify and redistribute the software under the terms of the license. Modified files must carry prominent notices identifying the changes, and applicable original copyright and attribution notices must be retained.

Copyright © 2026 Justreadingbro.

Disclaimer

DualSave is an independent community project. It is not affiliated with, endorsed by, or sponsored by Rockstar Games, Take-Two Interactive, Valve, Steam or Nexus Mods.

All trademarks belong to their respective owners.

---

DualSave — Your saves, your profiles, your control.