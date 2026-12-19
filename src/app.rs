use crate::backups::{BackupMeta, BackupReason};
use crate::config::AppConfig;
use crate::context::{GameContext, GameMeta};
use crate::error::Result;
use crate::games::{discover_profile_dirs, GameRegistry, RockstarProfileDir};
use crate::launchers;
use crate::process::{Monitor, ProcessProbe, SysProbe};
use crate::profiles::ProfileMeta;
use crate::saves::{scan_save_set, ScanReport};
use crate::storage::AppPaths;
use crate::ui::{self, ACCENT, BAD, OK, WARN};
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use uuid::Uuid;

const CLOUD_WARNING: &str = "Rockstar cloud saves can overwrite or conflict with the profile DualSave puts in place. DualSave does not control, disable or modify Rockstar cloud synchronisation or launcher account settings, because there is no officially supported way to do so. If a cloud sync replaces your local saves, restore the pre-switch backup from the Backups page. Handling cloud conflicts is a documented limitation of this version.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    Games,
    Profiles,
    Backups,
    Settings,
    About,
}

impl Page {
    const ALL: [Page; 6] = [
        Page::Dashboard,
        Page::Games,
        Page::Profiles,
        Page::Backups,
        Page::Settings,
        Page::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Games => "My Games",
            Page::Profiles => "Profiles",
            Page::Backups => "Backups",
            Page::Settings => "Settings",
            Page::About => "About",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Page::Dashboard => "dashboard",
            Page::Games => "games",
            Page::Profiles => "profiles",
            Page::Backups => "backups",
            Page::Settings => "settings",
            Page::About => "about",
        }
    }

    fn from_key(key: &str) -> Page {
        Page::ALL
            .iter()
            .copied()
            .find(|p| p.key() == key)
            .unwrap_or(Page::Dashboard)
    }
}

#[derive(Clone, PartialEq)]
enum LaunchState {
    Idle,
    Launching(Instant),
    Running,
}

enum AfterTask {
    None,
    Launch,
}

enum Dialog {
    None,
    Cloud,
    NewProfile {
        name: String,
    },
    Import {
        name: String,
        folder: Option<PathBuf>,
    },
    ConfirmDelete {
        id: Uuid,
        name: String,
    },
    ConfirmSwitch {
        id: Uuid,
        name: String,
        launch: bool,
        untracked: bool,
    },
    ConfirmRestore {
        id: String,
    },
    Rebind {
        id: Uuid,
        name: String,
    },
}

enum DialogAct {
    Close,
    AckCloud,
    CreateProfile(String),
    ImportProfile(String, PathBuf),
    Delete(Uuid),
    Switch(Uuid, bool),
    Restore(String),
    Rebind(Uuid),
}

struct Toast {
    text: String,
    ok: bool,
    at: Instant,
}

pub struct DualSaveApp {
    egui_ctx: egui::Context,
    paths: AppPaths,
    cfg: AppConfig,
    registry: GameRegistry,
    probe: Arc<dyn ProcessProbe>,
    contexts: Vec<GameContext>,
    game_idx: usize,
    monitor: Monitor,
    page: Page,
    profiles: Vec<ProfileMeta>,
    backups: Vec<BackupMeta>,
    meta: GameMeta,
    discovered: Vec<RockstarProfileDir>,
    install: Option<PathBuf>,
    scan: Option<ScanReport>,
    identity: Option<String>,
    selected: Option<Uuid>,
    dialog: Dialog,
    toast: Option<Toast>,
    busy: Option<String>,
    rx: Option<mpsc::Receiver<std::result::Result<String, String>>>,
    after: AfterTask,
    launch_state: LaunchState,
    backup_dir_text: String,
}

impl DualSaveApp {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: AppPaths, cfg: AppConfig) -> Self {
        ui::apply_theme(&cc.egui_ctx, cfg.dark_theme);
        let registry = GameRegistry::builtin();
        let probe: Arc<dyn ProcessProbe> = Arc::new(SysProbe);
        let contexts = Self::build_contexts(&registry, &paths, &cfg, &probe);
        let mut notes = Vec::new();
        for context in &contexts {
            match context.recover_interrupted() {
                Ok(found) => notes.extend(found),
                Err(err) => notes.push(format!("Recovery check failed: {err}")),
            }
        }
        let repaint = cc.egui_ctx.clone();
        let monitor = Monitor::spawn(
            contexts[0].adapter.definition().process_names.clone(),
            probe.clone(),
            Box::new(move || repaint.request_repaint()),
        );
        let page = if cfg.reopen_last_page {
            Page::from_key(&cfg.last_page)
        } else {
            Page::Dashboard
        };
        let dialog = if cfg.cloud_warning_acknowledged {
            Dialog::None
        } else {
            Dialog::Cloud
        };
        let backup_dir_text = cfg
            .backup_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let mut app = Self {
            egui_ctx: cc.egui_ctx.clone(),
            paths,
            cfg,
            registry,
            probe,
            contexts,
            game_idx: 0,
            monitor,
            page,
            profiles: Vec::new(),
            backups: Vec::new(),
            meta: GameMeta::default(),
            discovered: Vec::new(),
            install: None,
            scan: None,
            identity: None,
            selected: None,
            dialog,
            toast: None,
            busy: None,
            rx: None,
            after: AfterTask::None,
            launch_state: LaunchState::Idle,
            backup_dir_text,
        };
        app.refresh();
        if !notes.is_empty() {
            app.toast(notes.join(" "), false);
        }
        app
    }

    fn build_contexts(
        registry: &GameRegistry,
        paths: &AppPaths,
        cfg: &AppConfig,
        probe: &Arc<dyn ProcessProbe>,
    ) -> Vec<GameContext> {
        registry
            .all()
            .iter()
            .map(|a| GameContext::new(paths.clone(), a.clone(), probe.clone(), cfg))
            .collect()
    }

    fn game(&self) -> &GameContext {
        &self.contexts[self.game_idx]
    }

    fn toast(&mut self, text: impl Into<String>, ok: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            ok,
            at: Instant::now(),
        });
    }

    fn save_cfg(&mut self) {
        if let Err(err) = self.cfg.save(&self.paths) {
            self.toast(format!("Could not save settings: {err}"), false);
        }
    }

    fn refresh(&mut self) {
        let context = self.game().clone();
        self.profiles = context.list_profiles().unwrap_or_default();
        self.backups = context.list_backups();
        self.meta = context.load_meta();
        let rules = context.adapter.definition().save_rules.clone();
        let mut roots = context.adapter.discover_save_roots();
        roots.extend(
            self.cfg
                .extra_save_roots
                .iter()
                .filter(|p| p.is_dir())
                .cloned(),
        );
        roots.sort();
        roots.dedup();
        self.discovered = discover_profile_dirs(&roots, &rules);
        self.install = context.adapter.discover_install();
        self.identity = context.identity().ok();
        self.scan = context
            .target_dir()
            .ok()
            .and_then(|t| scan_save_set(&t, &rules).ok());
        if let Some(sel) = self.selected {
            if !self.profiles.iter().any(|p| p.id == sel) {
                self.selected = None;
            }
        }
    }

    fn spawn_task<F>(&mut self, label: &str, work: F)
    where
        F: FnOnce(GameContext) -> Result<String> + Send + 'static,
    {
        if self.busy.is_some() {
            self.toast("Another operation is still running.", false);
            return;
        }
        let context = self.game().clone();
        let repaint = self.egui_ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.busy = Some(label.to_string());
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let outcome = work(context).map_err(|e| e.to_string());
            let _ = tx.send(outcome);
            repaint.request_repaint();
        });
    }

    fn poll_task(&mut self) {
        let Some(rx) = &self.rx else {
            return;
        };
        let outcome = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("the operation stopped unexpectedly; check the log".to_string())
            }
        };
        self.rx = None;
        self.busy = None;
        self.refresh();
        match outcome {
            Ok(message) => {
                self.toast(message, true);
                if matches!(self.after, AfterTask::Launch) {
                    self.after = AfterTask::None;
                    self.launch_now();
                }
            }
            Err(message) => {
                self.after = AfterTask::None;
                self.toast(message, false);
            }
        }
    }

    fn poll_game(&mut self) {
        let running = self.monitor.is_running();
        if running && self.launch_state != LaunchState::Running {
            self.launch_state = LaunchState::Running;
            return;
        }
        if !running {
            match self.launch_state.clone() {
                LaunchState::Running => {
                    self.launch_state = LaunchState::Idle;
                    self.page = Page::Profiles;
                    self.refresh();
                    let actions = self.game().adapter.definition().post_exit.clone();
                    if let Err(err) = launchers::run_actions(&actions) {
                        self.toast(format!("Post-exit action failed: {err}"), false);
                    } else {
                        self.toast("The game closed. You can switch profiles again.", true);
                    }
                    if self.cfg.auto_backup
                        && self
                            .scan
                            .as_ref()
                            .map(|s| !s.files.is_empty())
                            .unwrap_or(false)
                    {
                        self.spawn_task("Backing up saves", |c| {
                            let b = c.manual_backup(BackupReason::Auto)?;
                            Ok(format!(
                                "Automatic backup created ({} files).",
                                b.files.len()
                            ))
                        });
                    }
                }
                LaunchState::Launching(since) if since.elapsed() > Duration::from_secs(120) => {
                    self.launch_state = LaunchState::Idle;
                    self.toast(
                        "The game process was not detected within two minutes. Check Steam and the Rockstar Games Launcher.",
                        false,
                    );
                }
                _ => {}
            }
        }
    }

    fn game_running(&self) -> bool {
        self.launch_state == LaunchState::Running
    }

    fn can_mutate(&self) -> bool {
        self.busy.is_none() && !self.game_running()
    }

    fn launch_now(&mut self) {
        let definition = self.game().adapter.definition().clone();
        if let Err(err) = launchers::run_actions(&definition.pre_launch) {
            self.toast(format!("Pre-launch action failed: {err}"), false);
            return;
        }
        match launchers::launcher_for(&definition).and_then(|l| l.launch()) {
            Ok(()) => {
                self.launch_state = LaunchState::Launching(Instant::now());
                let mut meta = self.game().load_meta();
                meta.last_launch = Some(chrono::Utc::now());
                let _ = self.game().save_meta(&meta);
                self.meta = meta;
                self.toast(
                    "Launch requested. The Rockstar Games Launcher may open for sign-in; DualSave is waiting for GTA5.exe.",
                    true,
                );
            }
            Err(err) => self.toast(format!("Could not launch: {err}"), false),
        }
    }

    fn request_launch(&mut self) {
        if self.game_running() || self.launch_state != LaunchState::Idle {
            self.toast("The game is already running or starting.", false);
            return;
        }
        if let Some(id) = self.selected {
            if self.meta.active_profile != Some(id) {
                let name = self.profile_name(id);
                let untracked = self.meta.active_profile.is_none()
                    && self
                        .scan
                        .as_ref()
                        .map(|s| !s.files.is_empty())
                        .unwrap_or(false);
                self.dialog = Dialog::ConfirmSwitch {
                    id,
                    name,
                    launch: true,
                    untracked,
                };
                return;
            }
        }
        if self.cfg.auto_backup
            && self
                .scan
                .as_ref()
                .map(|s| !s.files.is_empty())
                .unwrap_or(false)
        {
            self.after = AfterTask::Launch;
            self.spawn_task("Backing up saves", |c| {
                let b = c.manual_backup(BackupReason::Auto)?;
                Ok(format!("Backup created ({} files).", b.files.len()))
            });
            return;
        }
        self.launch_now();
    }

    fn request_switch(&mut self, id: Uuid) {
        let name = self.profile_name(id);
        let untracked = self.meta.active_profile.is_none()
            && self
                .scan
                .as_ref()
                .map(|s| !s.files.is_empty())
                .unwrap_or(false);
        self.dialog = Dialog::ConfirmSwitch {
            id,
            name,
            launch: false,
            untracked,
        };
    }

    fn do_switch(&mut self, id: Uuid, launch: bool) {
        self.after = if launch {
            AfterTask::Launch
        } else {
            AfterTask::None
        };
        self.spawn_task("Switching profile", move |c| {
            let report = c.switch_profile(id)?;
            Ok(format!(
                "Profile switched ({} files). Previous saves were backed up first.",
                report.files
            ))
        });
    }

    fn profile_name(&self, id: Uuid) -> String {
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "profile".to_string())
    }

    fn set_target(&mut self, path: PathBuf) {
        match self.game().set_target(&path) {
            Ok(()) => {
                self.refresh();
                self.toast(format!("Save folder set to {}", path.display()), true);
            }
            Err(err) => self.toast(err.to_string(), false),
        }
    }

    fn browse_target(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Select the Rockstar profile folder (contains SGTA files)")
            .pick_folder()
        else {
            return;
        };
        let rules = self.game().rules().clone();
        let has_saves = scan_save_set(&folder, &rules)
            .map(|s| !s.files.is_empty())
            .unwrap_or(false);
        let has_subdirs = std::fs::read_dir(&folder)
            .map(|d| d.flatten().any(|e| e.path().is_dir()))
            .unwrap_or(false);
        if has_saves || !has_subdirs {
            self.set_target(folder);
        } else {
            if !self.cfg.extra_save_roots.contains(&folder) {
                self.cfg.extra_save_roots.push(folder);
                self.save_cfg();
            }
            self.refresh();
            self.toast(
                "Choose one of the Rockstar profile folders listed below.",
                true,
            );
        }
    }

    fn handle_dialog_act(&mut self, act: DialogAct) {
        match act {
            DialogAct::Close => {}
            DialogAct::AckCloud => {
                self.cfg.cloud_warning_acknowledged = true;
                self.save_cfg();
            }
            DialogAct::CreateProfile(name) => {
                let Some(identity) = self.identity.clone() else {
                    self.toast("Select a Rockstar profile folder first.", false);
                    return;
                };
                match self.game().create_profile(&name, &identity) {
                    Ok(p) => {
                        self.selected = Some(p.id);
                        self.refresh();
                        self.toast(format!("Created empty profile {}.", p.name), true);
                    }
                    Err(err) => self.toast(err.to_string(), false),
                }
            }
            DialogAct::ImportProfile(name, folder) => {
                let Some(identity) = self.identity.clone() else {
                    self.toast("Select a Rockstar profile folder first.", false);
                    return;
                };
                self.spawn_task("Importing profile", move |c| {
                    let p = c.import_from_dir(&name, &folder, &identity)?;
                    Ok(format!("Imported {} ({} files).", p.name, p.manifest.len()))
                });
            }
            DialogAct::Delete(id) => {
                self.spawn_task("Deleting profile", move |c| {
                    c.delete_profile(id)?;
                    Ok("Profile deleted. A backup of its saves was kept.".to_string())
                });
            }
            DialogAct::Switch(id, launch) => self.do_switch(id, launch),
            DialogAct::Restore(backup_id) => {
                self.spawn_task("Restoring backup", move |c| {
                    let r = c.restore_backup(&backup_id)?;
                    Ok(format!("Backup restored ({} files).", r.files))
                });
            }
            DialogAct::Rebind(id) => {
                let Some(identity) = self.identity.clone() else {
                    self.toast("Select a Rockstar profile folder first.", false);
                    return;
                };
                match self.game().rebind_profile(id, &identity) {
                    Ok(()) => {
                        self.refresh();
                        self.toast(
                            "Profile bound to the current Rockstar profile folder.",
                            true,
                        );
                    }
                    Err(err) => self.toast(err.to_string(), false),
                }
            }
        }
    }

    fn nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(190.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                ui.label(RichText::new("DualSave").size(24.0).strong().color(ACCENT));
                ui.label(RichText::new("Game profile manager").weak());
                ui.add_space(16.0);
                let before = self.page;
                for page in Page::ALL {
                    ui.selectable_value(
                        &mut self.page,
                        page,
                        RichText::new(page.label()).size(16.0),
                    );
                }
                if before != self.page {
                    self.cfg.last_page = self.page.key().to_string();
                    self.save_cfg();
                }
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        if let Some(toast) = &self.toast {
            if toast.at.elapsed() > Duration::from_secs(20) {
                self.toast = None;
            }
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(label) = &self.busy {
                    ui.spinner();
                    ui.label(format!("{label}..."));
                } else if let Some(toast) = &self.toast {
                    ui.colored_label(if toast.ok { OK } else { BAD }, &toast.text);
                } else {
                    ui.label(RichText::new("Ready").weak());
                }
            });
        });
    }

    fn status_text(&self) -> (String, egui::Color32) {
        match self.launch_state {
            LaunchState::Running => ("GTA5.exe is running".to_string(), OK),
            LaunchState::Launching(_) => ("Waiting for the game to start".to_string(), WARN),
            LaunchState::Idle => ("Game not running".to_string(), egui::Color32::GRAY),
        }
    }

    fn page_dashboard(&mut self, ui: &mut egui::Ui) {
        ui::heading(ui, "Dashboard");
        let definition = self.game().adapter.definition().clone();
        let (status, color) = self.status_text();
        let active_name = self
            .meta
            .active_profile
            .map(|id| self.profile_name(id))
            .unwrap_or_else(|| "None".to_string());
        let last_backup = self.backups.first().map(|b| b.created);
        let selected_name = self.selected.map(|id| self.profile_name(id));
        let mut launch = false;
        let mut switch_to: Option<Uuid> = None;

        ui.horizontal_wrapped(|ui| {
            ui::card(ui, Some(250.0), false, |ui| {
                ui.label(RichText::new("Game detection").weak());
                ui.label(RichText::new(&status).size(18.0).strong().color(color));
                ui.label(format!("Watching {}", definition.process_names.join(", ")));
            });
            ui::card(ui, Some(250.0), false, |ui| {
                ui.label(RichText::new("Active profile").weak());
                ui.label(RichText::new(&active_name).size(18.0).strong());
                ui.label(match &self.identity {
                    Some(id) => format!("Rockstar folder {id}"),
                    None => "No Rockstar folder selected".to_string(),
                });
            });
            ui::card(ui, Some(250.0), false, |ui| {
                ui.label(RichText::new("Last backup").weak());
                ui.label(RichText::new(ui::fmt_time(last_backup)).size(18.0).strong());
                ui.label(format!("{} backups stored", self.backups.len()));
            });
        });

        ui.add_space(10.0);
        ui::card(ui, None, false, |ui| {
            ui.label(RichText::new("Recently used games").strong());
            ui.horizontal(|ui| {
                ui.label(&definition.name);
                ui.label(
                    RichText::new(format!(
                        "last launched {}",
                        ui::fmt_time(self.meta.last_launch)
                    ))
                    .weak(),
                );
                let enabled = self.busy.is_none() && self.launch_state == LaunchState::Idle;
                if ui
                    .add_enabled(enabled, egui::Button::new("Launch game").fill(ACCENT))
                    .clicked()
                {
                    launch = true;
                }
            });
            if let Some(name) = &selected_name {
                ui.label(RichText::new(format!("Selected profile: {name}")).weak());
            }
        });

        ui.add_space(10.0);
        ui.label(RichText::new("Available profiles").strong());
        if self.profiles.is_empty() {
            ui.label("No profiles yet. Create one on the Profiles page.");
        }
        for profile in self.profiles.clone() {
            ui::card(
                ui,
                None,
                self.meta.active_profile == Some(profile.id),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&profile.name).strong());
                        if self.meta.active_profile == Some(profile.id) {
                            ui::badge(ui, "ACTIVE", OK);
                        }
                        ui.label(
                            RichText::new(format!(
                                "last played {}",
                                ui::fmt_time(profile.last_played)
                            ))
                            .weak(),
                        );
                        let usable = self.can_mutate()
                            && self.identity.as_deref() == Some(profile.rockstar_id.as_str());
                        if ui
                            .add_enabled(usable, egui::Button::new("Switch"))
                            .clicked()
                        {
                            switch_to = Some(profile.id);
                        }
                    });
                },
            );
        }

        if launch {
            self.request_launch();
        }
        if let Some(id) = switch_to {
            self.selected = Some(id);
            self.request_switch(id);
        }
    }

    fn page_games(&mut self, ui: &mut egui::Ui) {
        ui::heading(ui, "My Games");
        let definition = self.game().adapter.definition().clone();
        let mut pick: Option<PathBuf> = None;
        let mut browse = false;
        let mut rescan = false;
        let mut launch = false;
        ui::card(ui, None, false, |ui| {
            ui.label(RichText::new(&definition.name).size(20.0).strong());
            egui::Grid::new("game_info")
                .num_columns(2)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Launcher");
                    ui.label(launchers::describe_kind(&definition.launcher));
                    ui.end_row();
                    ui.label("Process");
                    ui.label(definition.process_names.join(", "));
                    ui.end_row();
                    ui.label("Install location");
                    ui.label(
                        self.install
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "Not found automatically".to_string()),
                    );
                    ui.end_row();
                    ui.label("Save folder");
                    ui.label(
                        self.meta
                            .target_dir
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "Not selected".to_string()),
                    );
                    ui.end_row();
                    ui.label("Save files");
                    ui.label(match &self.scan {
                        Some(s) => {
                            format!("{} files, {}", s.files.len(), ui::fmt_size(s.total_bytes()))
                        }
                        None => "n/a".to_string(),
                    });
                    ui.end_row();
                });
            if let Some(scan) = &self.scan {
                for issue in &scan.issues {
                    ui.colored_label(BAD, format!("Problem: {issue}"));
                }
                if !scan.unexpected.is_empty() {
                    ui.colored_label(
                        WARN,
                        format!(
                            "Unexpected items (left untouched): {}",
                            scan.unexpected.join(", ")
                        ),
                    );
                }
            }
            let enabled = self.busy.is_none() && self.launch_state == LaunchState::Idle;
            if ui
                .add_enabled(enabled, egui::Button::new("Launch game").fill(ACCENT))
                .clicked()
            {
                launch = true;
            }
        });

        ui.add_space(10.0);
        ui::card(ui, None, false, |ui| {
            ui.label(RichText::new("Rockstar profile folders").strong());
            ui.label(RichText::new("Each folder belongs to a Rockstar account. DualSave profiles are bound to one folder and are never mixed between folders.").weak());
            if self.discovered.is_empty() {
                ui.label("No folders found automatically. Use Browse to select one manually.");
            }
            for dir in &self.discovered {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&dir.id).monospace());
                    ui.label(format!("{} save files", dir.save_files));
                    ui.label(RichText::new(ui::fmt_time(dir.modified)).weak());
                    let selected = self.meta.target_dir.as_ref() == Some(&dir.path);
                    if selected {
                        ui::badge(ui, "SELECTED", OK);
                    } else if ui
                        .add_enabled(self.can_mutate(), egui::Button::new("Use this folder"))
                        .clicked()
                    {
                        pick = Some(dir.path.clone());
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Browse...").clicked() {
                    browse = true;
                }
                if ui.button("Rescan").clicked() {
                    rescan = true;
                }
            });
        });

        ui.add_space(10.0);
        ui::card(ui, None, false, |ui| {
            ui.colored_label(WARN, "Rockstar cloud saves");
            ui.label(CLOUD_WARNING);
        });

        if let Some(p) = pick {
            self.set_target(p);
        }
        if browse {
            self.browse_target();
        }
        if rescan {
            self.refresh();
        }
        if launch {
            self.request_launch();
        }
    }

    fn page_profiles(&mut self, ui: &mut egui::Ui) {
        ui::heading(ui, "Profiles");
        let can = self.can_mutate();
        let has_target = self.identity.is_some();
        let mut act_new = false;
        let mut act_import = false;
        let mut act_current = false;
        let mut act_launch = false;
        let mut act_switch: Option<Uuid> = None;
        let mut act_select: Option<Uuid> = None;
        let mut act_export: Option<Uuid> = None;
        let mut act_delete: Option<Uuid> = None;
        let mut act_rebind: Option<Uuid> = None;

        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(can && has_target, egui::Button::new("New profile"))
                .clicked()
            {
                act_new = true;
            }
            if ui
                .add_enabled(can && has_target, egui::Button::new("Import from folder"))
                .clicked()
            {
                act_import = true;
            }
            if ui
                .add_enabled(
                    can && has_target,
                    egui::Button::new("Save current saves as profile"),
                )
                .clicked()
            {
                act_current = true;
            }
        });
        if !has_target {
            ui.colored_label(
                WARN,
                "Select a Rockstar profile folder on the My Games page first.",
            );
        }

        if let Some(id) = self.selected {
            let name = self.profile_name(id);
            ui::card(ui, None, false, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Selected: {name}")).strong());
                    let matches = self
                        .profiles
                        .iter()
                        .find(|p| p.id == id)
                        .map(|p| Some(p.rockstar_id.as_str()) == self.identity.as_deref())
                        .unwrap_or(false);
                    if ui
                        .add_enabled(can && matches, egui::Button::new("Switch profile"))
                        .clicked()
                    {
                        act_switch = Some(id);
                    }
                    let launch_ok =
                        self.busy.is_none() && self.launch_state == LaunchState::Idle && matches;
                    if ui
                        .add_enabled(launch_ok, egui::Button::new("Launch game").fill(ACCENT))
                        .clicked()
                    {
                        act_launch = true;
                    }
                });
            });
        }
        if self.game_running() {
            ui.colored_label(
                WARN,
                "The game is running. Profile changes are disabled until it closes.",
            );
        }
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            for profile in self.profiles.clone() {
                ui.push_id(profile.id, |ui| {
                    let selected = self.selected == Some(profile.id);
                    let active = self.meta.active_profile == Some(profile.id);
                    let matches = self.identity.as_deref() == Some(profile.rockstar_id.as_str());
                    ui::card(ui, Some(300.0), selected, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&profile.name).size(18.0).strong());
                            if active {
                                ui::badge(ui, "ACTIVE", OK);
                            }
                        });
                        ui.label(
                            RichText::new(format!("Rockstar folder {}", profile.rockstar_id))
                                .weak()
                                .monospace(),
                        );
                        ui.label(format!(
                            "{} files, {}",
                            profile.manifest.len(),
                            ui::fmt_size(profile.total_bytes())
                        ));
                        ui.label(
                            RichText::new(format!(
                                "Last played {}",
                                ui::fmt_time(profile.last_played)
                            ))
                            .weak(),
                        );
                        if !matches {
                            ui.colored_label(WARN, "Belongs to a different Rockstar folder");
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button(if selected { "Selected" } else { "Select" })
                                .clicked()
                            {
                                act_select = Some(profile.id);
                            }
                            if ui
                                .add_enabled(can && matches, egui::Button::new("Switch"))
                                .clicked()
                            {
                                act_switch = Some(profile.id);
                            }
                            if ui
                                .add_enabled(self.busy.is_none(), egui::Button::new("Export"))
                                .clicked()
                            {
                                act_export = Some(profile.id);
                            }
                            if ui.add_enabled(can, egui::Button::new("Delete")).clicked() {
                                act_delete = Some(profile.id);
                            }
                            if !matches
                                && ui
                                    .add_enabled(
                                        can && has_target,
                                        egui::Button::new("Bind to current"),
                                    )
                                    .clicked()
                            {
                                act_rebind = Some(profile.id);
                            }
                        });
                    });
                });
            }
        });
        if self.profiles.is_empty() {
            ui.label("No profiles yet.");
        }

        if act_new {
            self.dialog = Dialog::NewProfile {
                name: String::new(),
            };
        }
        if act_import {
            self.dialog = Dialog::Import {
                name: String::new(),
                folder: None,
            };
        }
        if act_current {
            self.dialog = Dialog::Import {
                name: String::new(),
                folder: self.meta.target_dir.clone(),
            };
        }
        if let Some(id) = act_select {
            self.selected = Some(id);
        }
        if let Some(id) = act_switch {
            self.selected = Some(id);
            self.request_switch(id);
        }
        if act_launch {
            self.request_launch();
        }
        if let Some(id) = act_export {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("Export profile to folder")
                .pick_folder()
            {
                self.spawn_task("Exporting profile", move |c| {
                    let out = c.export_profile(id, &folder)?;
                    Ok(format!("Exported to {}", out.display()))
                });
            }
        }
        if let Some(id) = act_delete {
            let name = self.profile_name(id);
            self.dialog = Dialog::ConfirmDelete { id, name };
        }
        if let Some(id) = act_rebind {
            let name = self.profile_name(id);
            self.dialog = Dialog::Rebind { id, name };
        }
    }

    fn page_backups(&mut self, ui: &mut egui::Ui) {
        ui::heading(ui, "Backups");
        let can = self.can_mutate();
        let mut create = false;
        let mut verify: Option<String> = None;
        let mut restore: Option<String> = None;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    can && self.identity.is_some(),
                    egui::Button::new("Create backup now"),
                )
                .clicked()
            {
                create = true;
            }
            ui.label(
                RichText::new(format!("Stored in {}", self.game().backup_root.display())).weak(),
            );
        });
        if self.backups.is_empty() {
            ui.label("No backups yet.");
        }
        for backup in self.backups.clone() {
            ui.push_id(&backup.id, |ui| {
                ui::card(ui, None, false, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ui::fmt_time(Some(backup.created))).strong());
                        ui.label(backup.reason.label());
                        ui.label(RichText::new(&backup.label).weak());
                        ui.label(format!(
                            "{} files, {}",
                            backup.files.len(),
                            ui::fmt_size(backup.total_bytes())
                        ));
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(self.busy.is_none(), egui::Button::new("Verify"))
                            .clicked()
                        {
                            verify = Some(backup.id.clone());
                        }
                        let same = self.identity.as_deref() == Some(backup.rockstar_id.as_str());
                        if ui
                            .add_enabled(can && same, egui::Button::new("Restore"))
                            .clicked()
                        {
                            restore = Some(backup.id.clone());
                        }
                        if !same {
                            ui.colored_label(
                                WARN,
                                format!("Rockstar folder {}", backup.rockstar_id),
                            );
                        }
                    });
                    egui::CollapsingHeader::new("Files").show(ui, |ui| {
                        for f in &backup.files {
                            ui.label(
                                RichText::new(format!("{}  {}", f.name, ui::fmt_size(f.size)))
                                    .monospace(),
                            );
                        }
                    });
                });
            });
        }
        if create {
            self.spawn_task("Creating backup", |c| {
                let b = c.manual_backup(BackupReason::Manual)?;
                Ok(format!("Backup created ({} files).", b.files.len()))
            });
        }
        if let Some(id) = verify {
            self.spawn_task("Verifying backup", move |c| {
                c.verify_backup(&id)?;
                Ok("Backup verified: all file hashes match.".to_string())
            });
        }
        if let Some(id) = restore {
            self.dialog = Dialog::ConfirmRestore { id };
        }
    }

    fn page_settings(&mut self, ui: &mut egui::Ui) {
        ui::heading(ui, "Settings");
        let mut changed = false;
        let mut rebuild = false;
        let mut remove_root: Option<usize> = None;
        let mut add_root = false;
        let mut rescan = false;

        ui::card(ui, None, false, |ui| {
            ui.label(RichText::new("Backups").strong());
            ui.horizontal(|ui| {
                ui.label("Backup directory");
                ui.text_edit_singleline(&mut self.backup_dir_text);
                if ui.button("Browse...").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        self.backup_dir_text = p.display().to_string();
                    }
                }
                if ui.button("Apply").clicked() {
                    let text = self.backup_dir_text.trim().to_string();
                    self.cfg.backup_dir = if text.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(text))
                    };
                    changed = true;
                    rebuild = true;
                }
            });
            ui.label(RichText::new("Leave empty to use the default under %APPDATA%\\DualSave. Existing backups are not moved.").weak());
            if ui
                .checkbox(
                    &mut self.cfg.auto_backup,
                    "Automatic backup before launching and after the game closes",
                )
                .changed()
            {
                changed = true;
            }
            ui.label(
                RichText::new(
                    "Backups before every profile switch and restore are always created.",
                )
                .weak(),
            );
            ui.horizontal(|ui| {
                ui.label("Backups to keep");
                if ui
                    .add(egui::Slider::new(&mut self.cfg.keep_backups, 5..=200))
                    .changed()
                {
                    changed = true;
                    rebuild = true;
                }
            });
        });
        ui.add_space(8.0);
        ui::card(ui, None, false, |ui| {
            ui.label(RichText::new("Startup and appearance").strong());
            if ui
                .checkbox(
                    &mut self.cfg.reopen_last_page,
                    "Reopen the last page on startup",
                )
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut self.cfg.dark_theme, "Dark theme")
                .changed()
            {
                ui::apply_theme(&self.egui_ctx, self.cfg.dark_theme);
                changed = true;
            }
        });
        ui.add_space(8.0);
        ui::card(ui, None, false, |ui| {
            ui.label(RichText::new("Logging").strong());
            egui::ComboBox::from_label("Log level (applies after restart)")
                .selected_text(self.cfg.log_level.clone())
                .show_ui(ui, |ui| {
                    for level in ["error", "warn", "info", "debug"] {
                        if ui
                            .selectable_value(&mut self.cfg.log_level, level.to_string(), level)
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });
            ui.label(
                RichText::new(format!("Log folder: {}", self.paths.logs_dir().display())).weak(),
            );
        });
        ui.add_space(8.0);
        ui::card(ui, None, false, |ui| {
            ui.label(RichText::new("Game discovery").strong());
            ui.label(RichText::new("Extra folders searched for Rockstar profile folders.").weak());
            for (i, root) in self.cfg.extra_save_roots.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(root.display().to_string());
                    if ui.button("Remove").clicked() {
                        remove_root = Some(i);
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Add folder...").clicked() {
                    add_root = true;
                }
                if ui.button("Rescan").clicked() {
                    rescan = true;
                }
            });
        });

        if add_root {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                if !self.cfg.extra_save_roots.contains(&p) {
                    self.cfg.extra_save_roots.push(p);
                    changed = true;
                }
                rescan = true;
            }
        }
        if let Some(i) = remove_root {
            self.cfg.extra_save_roots.remove(i);
            changed = true;
            rescan = true;
        }
        if changed {
            self.save_cfg();
        }
        if rebuild {
            self.contexts =
                Self::build_contexts(&self.registry, &self.paths, &self.cfg, &self.probe);
            self.refresh();
        }
        if rescan {
            self.refresh();
        }
    }

    fn page_about(&mut self, ui: &mut egui::Ui) {
        ui::heading(ui, "About");
        ui::card(ui, None, false, |ui| {
            ui.label(
                RichText::new(format!("DualSave {}", env!("CARGO_PKG_VERSION")))
                    .size(18.0)
                    .strong(),
            );
            ui.label("Independent game profiles for people who share one PC. MIT licensed.");
            ui.label("DualSave makes no network connections and collects no telemetry.");
            ui.add_space(6.0);
            ui.label(RichText::new("DualSave is an independent project. It is not affiliated with, endorsed by or sponsored by Rockstar Games, Take-Two Interactive, Valve/Steam or Nexus Mods.").weak());
            ui.add_space(6.0);
            ui.colored_label(WARN, "Rockstar cloud saves");
            ui.label(CLOUD_WARNING);
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Data folder: {}", self.paths.root().display())).monospace(),
            );
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let mut dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        let mut act: Option<DialogAct> = None;
        let mut open = true;
        match &mut dialog {
            Dialog::None => open = false,
            Dialog::Cloud => modal(ctx, "Rockstar cloud saves", |ui| {
                ui.label(CLOUD_WARNING);
                if ui.button("I understand").clicked() {
                    act = Some(DialogAct::AckCloud);
                }
            }),
            Dialog::NewProfile { name } => modal(ctx, "New profile", |ui| {
                ui.label("Name for the new, empty player profile:");
                ui.text_edit_singleline(name);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!name.trim().is_empty(), egui::Button::new("Create"))
                        .clicked()
                    {
                        act = Some(DialogAct::CreateProfile(name.clone()));
                    }
                    if ui.button("Cancel").clicked() {
                        act = Some(DialogAct::Close);
                    }
                });
            }),
            Dialog::Import { name, folder } => modal(ctx, "Import profile", |ui| {
                ui.label("Profile name:");
                ui.text_edit_singleline(name);
                ui.horizontal(|ui| {
                    if ui.button("Choose folder...").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            *folder = Some(p);
                        }
                    }
                    ui.label(
                        folder
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "No folder chosen".to_string()),
                    );
                });
                ui.label(
                    RichText::new(
                        "Only valid SGTA save files are copied; other files are ignored.",
                    )
                    .weak(),
                );
                ui.horizontal(|ui| {
                    let ready = !name.trim().is_empty() && folder.is_some();
                    if ui.add_enabled(ready, egui::Button::new("Import")).clicked() {
                        if let Some(f) = folder.clone() {
                            act = Some(DialogAct::ImportProfile(name.clone(), f));
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        act = Some(DialogAct::Close);
                    }
                });
            }),
            Dialog::ConfirmDelete { id, name } => modal(ctx, "Delete profile", |ui| {
                ui.label(format!("Delete profile \"{name}\"?"));
                ui.label("A backup of its saves is kept in the Backups list.");
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Delete").fill(BAD)).clicked() {
                        act = Some(DialogAct::Delete(*id));
                    }
                    if ui.button("Cancel").clicked() {
                        act = Some(DialogAct::Close);
                    }
                });
            }),
            Dialog::ConfirmSwitch {
                id,
                name,
                launch,
                untracked,
            } => modal(ctx, "Switch profile", |ui| {
                ui.label(format!("Switch to \"{name}\"?"));
                ui.label("Your current saves are backed up and verified first, the active profile's latest progress is kept, and everything rolls back automatically if a step fails.");
                if *untracked {
                    ui.colored_label(WARN, "The current save files are not tracked by any DualSave profile. They will be kept only as a backup. Cancel and use \"Save current saves as profile\" if you want them as a profile.");
                }
                if *launch {
                    ui.label("The game will launch after switching.");
                }
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Switch").fill(ACCENT)).clicked() {
                        act = Some(DialogAct::Switch(*id, *launch));
                    }
                    if ui.button("Cancel").clicked() {
                        act = Some(DialogAct::Close);
                    }
                });
            }),
            Dialog::ConfirmRestore { id } => modal(ctx, "Restore backup", |ui| {
                ui.label("Replace the current save files with this backup?");
                ui.label("The current files are backed up first and restored automatically if anything fails.");
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Restore").fill(ACCENT)).clicked() {
                        act = Some(DialogAct::Restore(id.clone()));
                    }
                    if ui.button("Cancel").clicked() {
                        act = Some(DialogAct::Close);
                    }
                });
            }),
            Dialog::Rebind { id, name } => {
                modal(ctx, "Bind profile to this Rockstar folder", |ui| {
                    ui.label(format!(
                        "\"{name}\" was created for a different Rockstar profile folder."
                    ));
                    ui.colored_label(WARN, "Binding it to the current folder means its saves will be written into another Rockstar account's folder. Only do this if you are sure the saves belong to that account.");
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new("Bind").fill(WARN)).clicked() {
                            act = Some(DialogAct::Rebind(*id));
                        }
                        if ui.button("Cancel").clicked() {
                            act = Some(DialogAct::Close);
                        }
                    });
                })
            }
        }
        if let Some(a) = act {
            open = false;
            self.handle_dialog_act(a);
        }
        if open && matches!(self.dialog, Dialog::None) {
            self.dialog = dialog;
        }
    }
}

fn modal(ctx: &egui::Context, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(460.0)
        .show(ctx, add);
}

impl eframe::App for DualSaveApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_task();
        self.poll_game();
        self.nav(ctx);
        self.status_bar(ctx);
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    match self.page {
                        Page::Dashboard => self.page_dashboard(ui),
                        Page::Games => self.page_games(ui),
                        Page::Profiles => self.page_profiles(ui),
                        Page::Backups => self.page_backups(ui),
                        Page::Settings => self.page_settings(ui),
                        Page::About => self.page_about(ui),
                    }
                });
        });
        self.dialogs(ctx);
        if self.busy.is_some() || self.launch_state != LaunchState::Idle || self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}
