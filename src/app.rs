mod about;
mod backups_page;
mod dashboard;
mod dialogs;
mod games_page;
mod profiles_page;
mod settings_page;

use crate::backups::{BackupMeta, BackupReason};
use crate::config::AppConfig;
use crate::context::{GameContext, GameMeta};
use crate::error::Result;
use crate::games::{GameRegistry, RockstarProfileDir};
use crate::launchers;
use crate::process::{Monitor, ProcessProbe, SysProbe};
use crate::profiles::ProfileMeta;
use crate::saves::{scan_save_set, ScanReport};
use crate::snapshot::{self, Snapshot};
use crate::storage::AppPaths;
use crate::ui::widgets::{self, Kind};
use crate::ui::{self, pal, Icon};
use eframe::egui::{
    self, emath::easing, load::SizedTexture, vec2, Align, Color32, Id, Key, Layout, Margin,
    Modifiers, Order, Rect, RichText, Rounding, Stroke,
};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use uuid::Uuid;

const CLOUD_WARNING: &str = "Rockstar cloud saves can overwrite or conflict with the profile DualSave puts in place. DualSave does not control, disable or modify Rockstar cloud synchronisation or launcher account settings, because there is no officially supported way to do so. If a cloud sync replaces your local saves, restore the pre-switch backup from the Backups page. Handling cloud conflicts is a documented limitation of this version.";

const MAX_CONTENT_WIDTH: f32 = 1120.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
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

    fn icon(self) -> Icon {
        match self {
            Page::Dashboard => Icon::Dashboard,
            Page::Games => Icon::Library,
            Page::Profiles => Icon::Profiles,
            Page::Backups => Icon::Clock,
            Page::Settings => Icon::Settings,
            Page::About => Icon::About,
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
pub(crate) enum LaunchState {
    Idle,
    Launching(Instant),
    Running,
}

enum AfterTask {
    None,
    Launch,
}

pub(crate) enum Dialog {
    None,
    Cloud,
    NewProfile {
        name: String,
        description: String,
    },
    Import {
        name: String,
        description: String,
        folder: Option<PathBuf>,
        capture: bool,
    },
    EditProfile {
        id: Uuid,
        name: String,
        description: String,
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
        label: String,
    },
    Rebind {
        id: Uuid,
        name: String,
    },
}

pub(crate) enum DialogAct {
    Close,
    AckCloud,
    CreateProfile(String, String),
    ImportProfile(String, String, PathBuf),
    UpdateProfile(Uuid, String, String),
    Delete(Uuid),
    Switch(Uuid, bool),
    Restore(String),
    Rebind(Uuid),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastKind {
    Ok,
    Error,
    Info,
}

pub(crate) struct Toast {
    text: String,
    kind: ToastKind,
    at: Instant,
    life: f32,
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
    page_started: Instant,
    loaded: bool,
    profiles: Vec<ProfileMeta>,
    backups: Vec<BackupMeta>,
    meta: GameMeta,
    discovered: Vec<RockstarProfileDir>,
    install: Option<PathBuf>,
    scan: Option<ScanReport>,
    identity: Option<String>,
    load_problem: Option<String>,
    refresh_rx: Option<mpsc::Receiver<Snapshot>>,
    refresh_again: bool,
    post_exit_backup: bool,
    dialog: Dialog,
    dialog_serial: u64,
    dialog_started: Instant,
    toast: Option<Toast>,
    busy: Option<String>,
    last_busy: String,
    rx: Option<mpsc::Receiver<std::result::Result<String, String>>>,
    after: AfterTask,
    launch_state: LaunchState,
    backup_dir_text: String,
    expanded_backup: Option<String>,
    logo: Option<egui::TextureHandle>,
}

pub(crate) fn open_in_file_manager(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(not(windows))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|_| ())
}

impl DualSaveApp {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: AppPaths, cfg: AppConfig) -> Self {
        Self::with_context(&cc.egui_ctx, paths, cfg)
    }

    pub fn with_context(ctx: &egui::Context, paths: AppPaths, cfg: AppConfig) -> Self {
        ui::theme::install_fonts(ctx);
        ui::apply_theme(ctx, cfg.dark_theme);
        let logo = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
            .ok()
            .map(|icon| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                ctx.load_texture("dualsave-logo", image, egui::TextureOptions::LINEAR)
            });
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
        let repaint = ctx.clone();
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
            egui_ctx: ctx.clone(),
            paths,
            cfg,
            registry,
            probe,
            contexts,
            game_idx: 0,
            monitor,
            page,
            page_started: Instant::now(),
            loaded: false,
            profiles: Vec::new(),
            backups: Vec::new(),
            meta: GameMeta::default(),
            discovered: Vec::new(),
            install: None,
            scan: None,
            identity: None,
            load_problem: None,
            refresh_rx: None,
            refresh_again: false,
            post_exit_backup: false,
            dialog,
            dialog_serial: 1,
            dialog_started: Instant::now(),
            toast: None,
            busy: None,
            last_busy: String::new(),
            rx: None,
            after: AfterTask::None,
            launch_state: LaunchState::Idle,
            backup_dir_text,
            expanded_backup: None,
            logo,
        };
        app.refresh();
        if !notes.is_empty() {
            app.toast(notes.join(" "), ToastKind::Info);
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

    fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        let text = text.into();
        let base: f32 = match kind {
            ToastKind::Error => 14.0,
            ToastKind::Info => 8.0,
            ToastKind::Ok => 5.0,
        };
        let life = base.max(text.len() as f32 / 18.0);
        self.toast = Some(Toast {
            text,
            kind,
            at: Instant::now(),
            life,
        });
    }

    fn ok(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Ok);
    }

    fn fail(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Error);
    }

    fn save_cfg(&mut self) {
        if let Err(err) = self.cfg.save(&self.paths) {
            self.fail(format!("Could not save settings: {err}"));
        }
    }

    fn open_dialog(&mut self, dialog: Dialog) {
        self.dialog = dialog;
        self.dialog_serial += 1;
        self.dialog_started = Instant::now();
    }

    fn go(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.page_started = Instant::now();
            self.cfg.last_page = page.key().to_string();
            if self.cfg.reopen_last_page {
                self.save_cfg();
            }
        }
    }

    fn refresh(&mut self) {
        if self.busy.is_some() || self.refresh_rx.is_some() {
            self.refresh_again = true;
            return;
        }
        self.refresh_again = false;
        let context = self.game().clone();
        let roots = self.cfg.extra_save_roots.clone();
        let repaint = self.egui_ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.refresh_rx = Some(rx);
        std::thread::spawn(move || {
            let snapshot = snapshot::gather(&context, &roots);
            let _ = tx.send(snapshot);
            repaint.request_repaint();
        });
    }

    fn poll_refresh(&mut self) {
        let Some(rx) = &self.refresh_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(snap) => {
                self.refresh_rx = None;
                self.apply_snapshot(snap);
                if self.refresh_again && self.busy.is_none() {
                    self.refresh();
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.refresh_rx = None;
                self.loaded = true;
                self.fail("Scanning the save folders failed unexpectedly. Check the log.");
            }
        }
    }

    fn apply_snapshot(&mut self, snap: Snapshot) {
        self.loaded = true;
        self.profiles = snap.profiles;
        self.backups = snap.backups;
        self.meta = snap.meta;
        self.discovered = snap.discovered;
        self.install = snap.install;
        self.identity = snap.identity;
        self.scan = snap.scan;
        self.load_problem = snap.profile_error.or(snap.scan_error);
        if self.post_exit_backup {
            self.post_exit_backup = false;
            let has_saves = self.scan.as_ref().is_some_and(|s| !s.files.is_empty());
            if self.cfg.auto_backup && has_saves && !self.game_running() {
                self.spawn_task("Backing up saves", |c| {
                    let b = c.manual_backup(BackupReason::Auto)?;
                    Ok(format!(
                        "Automatic backup created ({} files).",
                        b.files.len()
                    ))
                });
            }
        }
    }

    fn spawn_task<F>(&mut self, label: &str, work: F)
    where
        F: FnOnce(GameContext) -> Result<String> + Send + 'static,
    {
        if self.busy.is_some() {
            self.toast("Another operation is still running.", ToastKind::Info);
            return;
        }
        let context = self.game().clone();
        let repaint = self.egui_ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.busy = Some(label.to_string());
        self.last_busy = label.to_string();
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
                self.ok(message);
                if matches!(self.after, AfterTask::Launch) {
                    self.after = AfterTask::None;
                    self.launch_now();
                }
            }
            Err(message) => {
                self.after = AfterTask::None;
                self.fail(message);
            }
        }
    }

    fn poll_game(&mut self) {
        let running = self.monitor.is_running();
        if running && self.launch_state != LaunchState::Running {
            self.launch_state = LaunchState::Running;
            return;
        }
        if running {
            return;
        }
        match self.launch_state.clone() {
            LaunchState::Running => {
                self.launch_state = LaunchState::Idle;
                self.refresh();
                let actions = self.game().adapter.definition().post_exit.clone();
                if let Err(err) = launchers::run_actions(&actions) {
                    self.fail(format!("Post-exit action failed: {err}"));
                } else {
                    self.ok("The game closed. You can switch profiles again.");
                }
                self.post_exit_backup = true;
            }
            LaunchState::Launching(since) if since.elapsed() > Duration::from_secs(120) => {
                self.launch_state = LaunchState::Idle;
                self.fail("The game process was not detected within two minutes. Check Steam and the Rockstar Games Launcher.");
            }
            _ => {}
        }
    }

    fn game_running(&self) -> bool {
        self.launch_state == LaunchState::Running
    }

    fn can_mutate(&self) -> bool {
        self.busy.is_none() && !self.game_running()
    }

    fn can_launch(&self) -> bool {
        self.busy.is_none() && self.launch_state == LaunchState::Idle
    }

    fn has_untracked_saves(&self) -> bool {
        self.meta.active_profile.is_none()
            && self.scan.as_ref().is_some_and(|s| !s.files.is_empty())
    }

    fn profile_matches_folder(&self, profile: &ProfileMeta) -> bool {
        self.identity.as_deref() == Some(profile.rockstar_id.as_str())
    }

    fn launch_now(&mut self) {
        let definition = self.game().adapter.definition().clone();
        if let Err(err) = launchers::run_actions(&definition.pre_launch) {
            self.fail(format!("Pre-launch action failed: {err}"));
            return;
        }
        match launchers::launcher_for(&definition).and_then(|l| l.launch()) {
            Ok(()) => {
                self.launch_state = LaunchState::Launching(Instant::now());
                let mut meta = self.game().load_meta();
                meta.last_launch = Some(chrono::Utc::now());
                if let Err(err) = self.game().save_meta(&meta) {
                    tracing::warn!("could not record last launch: {err}");
                }
                self.meta = meta;
                self.toast(
                    "Launch requested. The Rockstar Games Launcher may open for sign-in; DualSave is waiting for GTA5.exe.",
                    ToastKind::Info,
                );
            }
            Err(err) => self.fail(format!("Could not launch: {err}")),
        }
    }

    fn request_launch(&mut self, profile: Option<Uuid>) {
        if !self.can_launch() {
            self.toast(
                "The game is already running or an operation is in progress.",
                ToastKind::Info,
            );
            return;
        }
        if let Some(id) = profile {
            if self.meta.active_profile != Some(id) {
                self.request_switch(id, true);
                return;
            }
        }
        let has_saves = self.scan.as_ref().is_some_and(|s| !s.files.is_empty());
        if self.cfg.auto_backup && has_saves && self.identity.is_some() {
            self.after = AfterTask::Launch;
            self.spawn_task("Backing up saves", |c| {
                let b = c.manual_backup(BackupReason::Auto)?;
                Ok(format!("Backup created ({} files).", b.files.len()))
            });
            return;
        }
        self.launch_now();
    }

    fn request_switch(&mut self, id: Uuid, launch: bool) {
        let name = self.profile_name(id);
        let untracked = self.has_untracked_saves();
        self.open_dialog(Dialog::ConfirmSwitch {
            id,
            name,
            launch,
            untracked,
        });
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

    fn active_profile(&self) -> Option<&ProfileMeta> {
        let id = self.meta.active_profile?;
        self.profiles.iter().find(|p| p.id == id)
    }

    fn set_target(&mut self, path: PathBuf) {
        match self.game().set_target(&path) {
            Ok(()) => {
                self.refresh();
                self.ok(format!("Save folder set to {}", path.display()));
            }
            Err(err) => self.fail(err.to_string()),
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
                "That folder contains other folders. Pick one of the Rockstar profile folders listed below.",
                ToastKind::Info,
            );
        }
    }

    fn reveal(&self, index: usize) -> f32 {
        let elapsed = self.page_started.elapsed().as_secs_f32();
        let t = ((elapsed - 0.05 - index as f32 * 0.04) / 0.32).clamp(0.0, 1.0);
        easing::cubic_out(t)
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if !matches!(self.dialog, Dialog::None) {
            return;
        }
        let keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
        ];
        for (page, key) in Page::ALL.iter().zip(keys) {
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key)) {
                self.go(*page);
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)) {
            self.refresh();
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let p = pal(ctx);
        let compact = ctx.screen_rect().width() < 1000.0;
        let width = ctx.animate_value_with_time(
            Id::new("sidebar_width"),
            if compact { 76.0 } else { 232.0 },
            0.2,
        );
        let response = egui::SidePanel::left("nav")
            .exact_width(width)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(p.sidebar)
                    .inner_margin(Margin::symmetric(12.0, 18.0)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if let Some(logo) = &self.logo {
                        ui.add(
                            egui::Image::new(SizedTexture::new(logo.id(), vec2(38.0, 38.0)))
                                .rounding(Rounding::same(9.0)),
                        );
                    }
                    if !compact {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.label(RichText::new("Dual").size(20.0).strong().color(p.text));
                                ui.label(RichText::new("Save").size(20.0).strong().color(p.accent));
                            });
                            ui.label(
                                RichText::new("Profile manager")
                                    .size(12.0)
                                    .color(p.text_faint),
                            );
                        });
                    }
                });
                ui.add_space(22.0);
                for page in Page::ALL {
                    let badge = match page {
                        Page::Profiles => Some(self.profiles.len()),
                        Page::Backups => Some(self.backups.len()),
                        _ => None,
                    };
                    if widgets::nav_item(
                        ui,
                        page.icon(),
                        page.label(),
                        self.page == page,
                        compact,
                        badge,
                    )
                    .clicked()
                    {
                        self.go(page);
                    }
                    if page == Page::Backups {
                        ui.add_space(10.0);
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if !compact {
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(12.0)
                                .color(p.text_faint),
                        );
                    }
                    let (text, color, pulse) = match self.launch_state {
                        LaunchState::Running => ("GTA V is running", p.ok, true),
                        LaunchState::Launching(_) => ("Starting GTA V...", p.warn, true),
                        LaunchState::Idle => ("Game not running", p.text_faint, false),
                    };
                    egui::Frame::none()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .rounding(Rounding::same(9.0))
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                widgets::status_dot(ui, color, pulse);
                                if !compact {
                                    ui.label(RichText::new(text).size(13.0).color(p.text_dim));
                                }
                            })
                            .response
                            .on_hover_text(text);
                        });
                });
            });
        let rect = response.response.rect;
        ctx.layer_painter(egui::LayerId::background()).vline(
            rect.right() - 0.5,
            rect.y_range(),
            Stroke::new(1.0_f32, p.border),
        );
    }

    fn central(&mut self, ctx: &egui::Context) {
        let p = pal(ctx);
        let sidebar_w = ctx.available_rect().left();
        let margin_x = ((ctx.available_rect().width() - MAX_CONTENT_WIDTH) / 2.0).max(28.0);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.bg).inner_margin(Margin {
                left: margin_x,
                right: margin_x - 8.0,
                top: 26.0,
                bottom: 0.0,
            }))
            .show(ctx, |ui| {
                if self.busy.is_some() || !self.loaded {
                    let bar = Rect::from_min_size(
                        egui::pos2(sidebar_w, 0.0),
                        vec2(ctx.screen_rect().width() - sidebar_w, 3.0),
                    );
                    widgets::indeterminate_bar(
                        &ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::new("bar"))),
                        bar,
                        ctx.input(|i| i.time),
                        p.accent,
                    );
                }
                let t = easing::cubic_out(
                    (self.page_started.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0),
                );
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_opacity(t);
                        ui.add_space((1.0 - t) * 12.0);
                        ui.set_max_width((ui.available_width() - 8.0).max(300.0));
                        match self.page {
                            Page::Dashboard => self.page_dashboard(ui),
                            Page::Games => self.page_games(ui),
                            Page::Profiles => self.page_profiles(ui),
                            Page::Backups => self.page_backups(ui),
                            Page::Settings => self.page_settings(ui),
                            Page::About => self.page_about(ui),
                        }
                        ui.add_space(32.0);
                    });
            });
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        let p = pal(ctx);
        let busy_t = ctx.animate_bool_with_time(Id::new("busy_pill"), self.busy.is_some(), 0.2);
        if busy_t > 0.01 {
            egui::Area::new(Id::new("busy_area"))
                .order(Order::Foreground)
                .anchor(
                    egui::Align2::CENTER_BOTTOM,
                    vec2(0.0, -22.0 + (1.0 - busy_t) * 16.0),
                )
                .interactable(false)
                .show(ctx, |ui| {
                    ui.set_opacity(busy_t);
                    egui::Frame::none()
                        .fill(p.surface_hi)
                        .stroke(Stroke::new(1.0_f32, p.border_hi))
                        .rounding(Rounding::same(20.0))
                        .inner_margin(Margin::symmetric(16.0, 9.0))
                        .shadow(egui::epaint::Shadow {
                            offset: vec2(0.0, 6.0),
                            blur: 18.0,
                            spread: 0.0,
                            color: Color32::from_black_alpha(110),
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(16.0).color(p.accent));
                                ui.label(
                                    RichText::new(format!("{}...", self.last_busy)).color(p.text),
                                );
                            });
                        });
                });
        }

        let Some(toast) = &self.toast else {
            return;
        };
        let age = toast.at.elapsed().as_secs_f32();
        if age > toast.life {
            self.toast = None;
            return;
        }
        let appear = easing::cubic_out((age / 0.28).min(1.0));
        let fade = ((toast.life - age) / 0.35).clamp(0.0, 1.0);
        let (color, icon) = match toast.kind {
            ToastKind::Ok => (p.ok, Icon::Check),
            ToastKind::Error => (p.bad, Icon::Warning),
            ToastKind::Info => (p.accent, Icon::About),
        };
        let text = toast.text.clone();
        let mut close = false;
        egui::Area::new(Id::new("toast_area"))
            .order(Order::Tooltip)
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                vec2(-22.0 + (1.0 - appear) * 48.0, -22.0),
            )
            .show(ctx, |ui| {
                ui.set_opacity(appear * fade);
                egui::Frame::none()
                    .fill(p.surface_hi)
                    .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.55)))
                    .rounding(Rounding::same(11.0))
                    .inner_margin(Margin::same(13.0))
                    .shadow(egui::epaint::Shadow {
                        offset: vec2(0.0, 8.0),
                        blur: 22.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(130),
                    })
                    .show(ui, |ui| {
                        ui.set_max_width(380.0);
                        ui.horizontal_top(|ui| {
                            widgets::icon_label(ui, icon, 20.0, color);
                            ui.add(egui::Label::new(RichText::new(&text).color(p.text)).wrap());
                            if widgets::icon_button(ui, Icon::Close, "Dismiss", Kind::Ghost, true)
                                .clicked()
                            {
                                close = true;
                            }
                        });
                    });
            });
        if close {
            self.toast = None;
        }
        ctx.request_repaint_after(Duration::from_millis(
            if age < 0.4 || toast_ending(age, toast_life(&self.toast)) {
                16
            } else {
                250
            },
        ));
    }
}

fn toast_life(t: &Option<Toast>) -> f32 {
    t.as_ref().map(|t| t.life).unwrap_or(0.0)
}

fn toast_ending(age: f32, life: f32) -> bool {
    life - age < 0.4
}

impl eframe::App for DualSaveApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui_frame(ctx);
    }
}

impl DualSaveApp {
    pub fn ui_frame(&mut self, ctx: &egui::Context) {
        self.poll_task();
        self.poll_refresh();
        self.poll_game();
        self.handle_shortcuts(ctx);
        self.sidebar(ctx);
        self.central(ctx);
        self.overlays(ctx);
        self.dialogs(ctx);
        let animating = self.page_started.elapsed() < Duration::from_millis(900);
        if animating {
            ctx.request_repaint();
        } else if self.busy.is_some() || !self.loaded {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.launch_state != LaunchState::Idle {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}
