# Changelog

## 0.1.0 (unreleased)

- Initial source: GTA V Legacy adapter, profiles, transactional switching, backups, recovery, egui interface.
- Compiles and passes all tests on Linux; Windows build and GUI not yet verified; see HANDOFF.md.
- Added application icon (ico/png), Windows resource embedding via build.rs, window icon, asset tests.
- Fixed float-literal and clippy warnings.
- Complete UI overhaul: new theme, vector icons, animations, responsive profile grid, toasts, modal dialogs, light/dark themes.
- Profiles can be edited (name and description); descriptions are stored backward-compatibly.
- Scans run off the UI thread; the game closing no longer forces navigation to Profiles.
- Settings: backup folder validated before applying; slider no longer rebuilds on every drag step.
- Added headless UI smoke tests and engine tests for update_profile, legacy metadata and snapshots.
