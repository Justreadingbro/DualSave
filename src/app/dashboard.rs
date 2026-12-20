use super::*;
use crate::ui::widgets::{avatar, button, chip, columns_for, icon_label, paint_artwork, panel};
use eframe::egui::{pos2, Align2, FontId, Sense};

impl DualSaveApp {
    pub(super) fn page_dashboard(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        widgets::page_header(
            ui,
            "Dashboard",
            "Your game, your active profile and the health of your saves at a glance.",
        );
        if let Some(problem) = self.load_problem.clone() {
            widgets::callout(
                ui,
                p.bad,
                Icon::Warning,
                "Something needs attention",
                &problem,
                |_| {},
            );
        }
        self.hero(ui);
        ui.add_space(14.0);
        self.stat_tiles(ui);
        ui.add_space(14.0);
        self.quick_switch(ui);
        ui.add_space(14.0);
        self.health_panel(ui);
    }

    fn hero(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        let definition = self.game().adapter.definition().clone();
        let width = ui.available_width();
        let height = if width < 640.0 { 230.0 } else { 208.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        paint_artwork(ui.painter(), &p, rect, 14.0);
        ui.painter().rect_stroke(
            rect,
            Rounding::same(14.0),
            Stroke::new(1.0_f32, p.border_hi),
        );

        let inner = rect.shrink2(vec2(28.0, 22.0));
        let mut c = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        c.spacing_mut().item_spacing.y = 6.0;
        c.horizontal(|c| {
            chip(c, "Legacy", p.orange);
            let (text, color) = match &self.install {
                Some(_) => ("Installed", p.ok),
                None => ("Install not found", p.warn),
            };
            chip(c, text, color);
        });
        c.add_space(2.0);
        c.label(
            RichText::new(&definition.name)
                .size(32.0)
                .strong()
                .color(Color32::WHITE),
        );
        let subtitle = match self.active_profile() {
            Some(profile) => format!("Active profile: {}", profile.name),
            None if self.profiles.is_empty() => "No profiles yet".to_string(),
            None => "No profile is active".to_string(),
        };
        c.label(
            RichText::new(subtitle)
                .size(14.5)
                .color(Color32::from_white_alpha(200)),
        );
        c.add_space(10.0);
        c.horizontal(|c| {
            c.spacing_mut().item_spacing.x = 10.0;
            let (label, tip) = match self.launch_state {
                LaunchState::Running => ("Running", "GTA V is already running"),
                LaunchState::Launching(_) => ("Starting...", "Waiting for GTA5.exe"),
                LaunchState::Idle => ("Play", "Launch the game with the active profile"),
            };
            let resp = button(c, label, Some(Icon::Play), Kind::Primary, self.can_launch());
            if resp.on_hover_text(tip).clicked() {
                self.request_launch(None);
            }
            if button(
                c,
                "Manage profiles",
                Some(Icon::Profiles),
                Kind::Secondary,
                true,
            )
            .clicked()
            {
                self.go(Page::Profiles);
            }
        });

        let side = Rect::from_min_max(
            pos2(inner.right() - 230.0, inner.top()),
            inner.right_bottom(),
        );
        if width > 760.0 {
            let t = ui.painter();
            t.text(
                pos2(side.right(), side.bottom() - 34.0),
                Align2::RIGHT_BOTTOM,
                "LAST PLAYED",
                FontId::proportional(11.0),
                Color32::from_white_alpha(120),
            );
            t.text(
                pos2(side.right(), side.bottom() - 10.0),
                Align2::RIGHT_BOTTOM,
                ui::fmt_relative(self.meta.last_launch),
                FontId::proportional(16.0),
                Color32::from_white_alpha(230),
            );
        }
    }

    fn stat_tiles(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        let (cols, w) = columns_for(ui.available_width(), 230.0, 12.0);
        let active = self
            .active_profile()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "None".to_string());
        let files = self
            .scan
            .as_ref()
            .map(|s| s.files.len().to_string())
            .unwrap_or_else(|| "-".to_string());
        let size = self
            .scan
            .as_ref()
            .map(|s| format!("{} on disk", ui::fmt_size(s.total_bytes())))
            .unwrap_or_else(|| "No save folder selected".to_string());
        let last_backup = self.backups.first().map(|b| b.created);
        let tiles: Vec<(Icon, &str, String, String, Color32)> = vec![
            (
                Icon::Profiles,
                "Active profile",
                active,
                self.identity
                    .as_ref()
                    .map(|i| format!("Rockstar folder {i}"))
                    .unwrap_or_else(|| "No Rockstar folder".to_string()),
                p.accent,
            ),
            (
                Icon::Library,
                "Profiles",
                self.profiles.len().to_string(),
                if self.profiles.len() == 1 {
                    "1 profile available".to_string()
                } else {
                    format!("{} profiles available", self.profiles.len())
                },
                p.orange,
            ),
            (Icon::Save, "Current saves", files, size, p.ok),
            (
                Icon::Clock,
                "Last backup",
                ui::fmt_relative(last_backup),
                format!("{} backups stored", self.backups.len()),
                p.warn,
            ),
        ];
        for (row, chunk) in tiles.chunks(cols).enumerate() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (i, (icon, label, value, sub, color)) in chunk.iter().enumerate() {
                    let reveal = self.reveal(row * cols + i);
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 96.0), Sense::hover());
                    let rect = rect.translate(vec2(0.0, (1.0 - reveal) * 10.0));
                    let mut c = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    c.set_opacity(reveal);
                    widgets::paint_card(c.painter(), &p, rect, 0.0, false, None);
                    let inner = rect.shrink2(vec2(16.0, 14.0));
                    let mut t = c.new_child(
                        egui::UiBuilder::new()
                            .max_rect(inner)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    t.spacing_mut().item_spacing.y = 3.0;
                    t.label(RichText::new(*label).size(12.5).color(p.text_dim));
                    t.add(
                        egui::Label::new(RichText::new(value).size(21.0).strong().color(p.text))
                            .truncate(),
                    );
                    t.add(
                        egui::Label::new(RichText::new(sub).size(12.5).color(p.text_faint))
                            .truncate(),
                    );
                    c.painter().circle_filled(
                        pos2(rect.right() - 26.0, rect.top() + 26.0),
                        15.0,
                        color.gamma_multiply(0.14),
                    );
                    icon.paint(
                        c.painter(),
                        pos2(rect.right() - 26.0, rect.top() + 26.0),
                        17.0,
                        *color,
                    );
                }
            });
            ui.add_space(4.0);
        }
    }

    fn quick_switch(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        widgets::section_title(ui, "Quick switch");
        if !self.loaded {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().color(p.accent));
                ui.label(RichText::new("Scanning save folders...").color(p.text_dim));
            });
            return;
        }
        if self.profiles.is_empty() {
            let can = self.can_mutate() && self.identity.is_some();
            let mut go = false;
            widgets::empty_state(
                ui,
                Icon::Profiles,
                "Create your first profile",
                "Profiles keep each player's saves separate on a shared PC. Start fresh, or capture the saves you already have.",
                |ui| {
                    if button(ui, "Go to Profiles", Some(Icon::Profiles), Kind::Primary, true)
                        .clicked()
                    {
                        go = true;
                    }
                    if !can {
                        ui.label(
                            RichText::new("Select a Rockstar profile folder first (My Games).")
                                .color(p.warn),
                        );
                    }
                },
            );
            if go {
                self.go(Page::Profiles);
            }
            return;
        }
        let can = self.can_mutate();
        let mut target: Option<Uuid> = None;
        let profiles = self.profiles.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for prof in &profiles {
                let active = self.meta.active_profile == Some(prof.id);
                let matches = self.profile_matches_folder(prof);
                let enabled = can && matches && !active;
                let resp = profile_pill(ui, &prof.name, active, enabled);
                let tip = if active {
                    "Currently active".to_string()
                } else if !matches {
                    "Belongs to a different Rockstar folder".to_string()
                } else if !can {
                    "Unavailable while the game is running or busy".to_string()
                } else {
                    format!("Switch to {}", prof.name)
                };
                if resp.on_hover_text(tip).clicked() && enabled {
                    target = Some(prof.id);
                }
            }
        });
        if let Some(id) = target {
            self.request_switch(id, false);
        }
    }

    fn health_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        widgets::section_title(ui, "Detection and health");
        let mut go_games = false;
        panel(ui, |ui| {
            let issues = self
                .scan
                .as_ref()
                .map(|s| s.issues.clone())
                .unwrap_or_default();
            let rows: Vec<(bool, &str, String)> = vec![
                (
                    self.install.is_some(),
                    "Game installation",
                    self.install
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| {
                            "Not detected automatically. You can still launch through the launcher."
                                .to_string()
                        }),
                ),
                (
                    self.identity.is_some(),
                    "Rockstar profile folder",
                    self.meta
                        .target_dir
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "Not selected".to_string()),
                ),
                (
                    issues.is_empty() && self.scan.is_some(),
                    "Save file integrity",
                    if self.scan.is_none() {
                        "Select a Rockstar profile folder to scan".to_string()
                    } else if issues.is_empty() {
                        "All save files passed validation".to_string()
                    } else {
                        issues.join("; ")
                    },
                ),
                (
                    true,
                    "Process monitor",
                    format!(
                        "Watching {}",
                        self.game().adapter.definition().process_names.join(", ")
                    ),
                ),
            ];
            for (i, (good, title, detail)) in rows.iter().enumerate() {
                if i > 0 {
                    widgets::divider(ui);
                }
                ui.horizontal(|ui| {
                    let (icon, color) = if *good {
                        (Icon::Check, p.ok)
                    } else {
                        (Icon::Warning, p.warn)
                    };
                    icon_label(ui, icon, 18.0, color);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(*title).strong().color(p.text));
                        ui.add(
                            egui::Label::new(RichText::new(detail).size(13.0).color(p.text_dim))
                                .wrap(),
                        );
                    });
                    if !good && *title == "Rockstar profile folder" {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(
                                ui,
                                "Choose folder",
                                Some(Icon::Folder),
                                Kind::Secondary,
                                true,
                            )
                            .clicked()
                            {
                                go_games = true;
                            }
                        });
                    }
                });
            }
        });
        if go_games {
            self.go(Page::Games);
        }
    }
}

pub(super) fn profile_pill(
    ui: &mut egui::Ui,
    name: &str,
    active: bool,
    enabled: bool,
) -> egui::Response {
    let p = pal(ui.ctx());
    let font = FontId::proportional(14.0);
    let shown = if name.chars().count() > 22 {
        format!("{}...", name.chars().take(21).collect::<String>())
    } else {
        name.to_string()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(shown.clone(), font.clone(), p.text);
    let size = vec2(galley.size().x + 66.0, 40.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hov = ui
        .ctx()
        .animate_bool_with_time(resp.id, enabled && resp.hovered(), 0.12);
    let fill = if active {
        p.accent.gamma_multiply(0.14)
    } else {
        p.surface.lerp_to_gamma(p.surface_hi, hov)
    };
    let stroke = if active {
        p.accent
    } else {
        p.border.lerp_to_gamma(p.border_hi, hov)
    };
    ui.painter().rect_filled(rect, Rounding::same(20.0), fill);
    ui.painter()
        .rect_stroke(rect, Rounding::same(20.0), Stroke::new(1.0_f32, stroke));
    let alpha = if enabled || active { 1.0 } else { 0.5 };
    let avatar_rect =
        Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(26.0, 26.0));
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(avatar_rect));
    c.set_opacity(alpha);
    avatar(&mut c, name, 26.0, false);
    ui.painter().text(
        pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        shown,
        font,
        p.text.gamma_multiply(alpha),
    );
    if active {
        Icon::Check.paint(
            ui.painter(),
            pos2(rect.right() - 14.0, rect.center().y),
            14.0,
            p.accent,
        );
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
