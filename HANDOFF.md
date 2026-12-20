# HANDOFF

## Build status

- Compiled (Linux, Rust 1.97): `cargo build --all-targets` and `--release` **YES**.
- `cargo test`: **YES, 39 passed**, 0 failed (7 lib unit, 2 assets, 27 engine, 3 games, 2 ui_smoke).
- `cargo clippy --all-targets -- -D warnings`: clean. `cargo fmt`: applied.
- UI tests are **headless egui runs** (every page, every dialog, dark and light, 900 and 1500 px wide) that prove nothing panics. They do **not** prove the layout looks right.
- Windows MSVC target: **NOT compiled** (target unavailable in sandbox). Icon embedding via `build.rs`/`winresource` and Segoe UI font loading are **unverified on Windows**.
- GUI: **never launched or visually inspected.** Expect spacing/overflow tweaks after first real run.

## Implemented

- Engine as before, plus `update_profile` (name + description), `ProfileMeta.description` (serde default, old data loads), `snapshot::gather` (pure scan used by the UI).
- UI overhaul: `src/ui/{theme,icons,widgets,mod}.rs` (palette dark/light, vector icon set, animated buttons/toggles/chips/nav/cards, artwork painter) and `src/app.rs` + `src/app/{dashboard,games_page,profiles_page,backups_page,settings_page,about,dialogs}.rs`.
- Animations: page fade/slide, staggered card reveal, hover transitions, animated sidebar collapse (<1000 px), toggles, expandable backup rows, modal fade/slide with backdrop, toasts with slide/fade, indeterminate top progress bar, pulsing status dot.
- Async: save scans run on a background thread (`refresh`), deferred while a transaction is running; post-exit backup runs after the fresh scan.
- Profiles: responsive card grid, avatars, active highlight, description, per-profile backup info, switch / switch-and-play / edit / export / delete / bind, inline name validation, Esc/Enter in dialogs.
- Shortcuts: Ctrl+1..6 pages, F5 rescan.
- Icon: `assets/icon.ico` + `icon.png` (`tools/make_icon.py`), embedded on Windows, window icon at runtime.

## Structure

```
Cargo.toml  .cargo/config.toml  LICENSE  README.md  HANDOFF.md  CHANGELOG.md
CONTRIBUTING.md  SECURITY.md  .github/{workflows,ISSUE_TEMPLATE}  screenshots/
src/{lib,main,app,ui,config,context,error,fsutil,games,launchers,logging,process,profiles,saves,backups,storage,transactions}.rs
tests/{engine.rs,games.rs,common/mod.rs}
```

## Known risks

- Visual layout unverified (see above). Fixed-height profile card is 214 px; very long fonts/scaling may clip.
- Segoe UI is loaded from `%WINDIR%\\Fonts` at runtime; falls back to egui default if missing.
- Backups are not moved when the backup directory setting changes. Log level needs a restart.
- Monitor watches only the first game's process names (single game today).
- Create/edit/rebind profile run on the UI thread (tiny metadata writes).

## Incomplete / not started

- Startup-with-Windows option; installer; Epic/GOG/Xbox adapters.
- No UI scale setting beyond OS DPI.
- Fix: nothing placeholder; no decorative buttons remain.

## Next tasks (in order)

1. On Windows: `cargo build --release`; launch against a scratch copy of saves; walk every page; fix layout issues.
2. Confirm exe icon/version info and taskbar icon.
3. Take screenshots into `screenshots/`.
4. Publish GitHub release.

## Technical decisions

- Save set = top-level files matching `SGTA*`; everything else in the Rockstar profile folder is never touched.
- Transaction work dirs live inside the save folder (`.dualsave-*`) so renames are same-volume; journal lives under `%APPDATA%\DualSave\transactions\<game>`.
- Any non-committed journal is rolled back on recovery (metadata is only updated before commit, so rollback is always consistent).
- Profiles carry `rockstar_id` (the Rockstar profile folder name); switching to a mismatching folder is refused. Rebuilt profiles get `unknown` and need an explicit rebind.
- Pre-switch backups are mandatory; the "automatic backup" setting only controls extra backups around launching/exit.
- Rockstar cloud sync is a documented limitation; DualSave never touches it.

## Continuation prompt

You are continuing DualSave (Rust, egui/eframe 0.29, Windows, MIT). Extract the ZIP, read HANDOFF.md, inspect `src/` and `tests/`. Everything compiles and 39 tests pass on Linux; the GUI has never been seen. Do not recreate anything. Do the next task in HANDOFF.md, keep save-safety behaviour (transactions, backups, rollback, identity checks) intact, run fmt/clippy/test, report results truthfully, update HANDOFF.md, and re-zip.
