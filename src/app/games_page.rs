use super::*;
use crate::ui::widgets::{button, chip, icon_label, paint_artwork, panel};
use eframe::egui::{pos2, Align2, FontId, Sense};

impl DualSaveApp {
    pub(super) fn page_games(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        widgets::page_header(
            ui,
            "My Games",
            "Detected games, their save locations and the Rockstar accounts DualSave can see.",
        );
        let definition = self.game().adapter.definition().clone();
        let mut launch = false;

        let width = ui.available_width();
        let art_h = 120.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, art_h), Sense::hover());
        paint_artwork(ui.painter(), &p, rect, 12.0);
        ui.painter().rect_stroke(
            rect,
            Rounding::same(12.0),
            Stroke::new(1.0_f32, p.border_hi),
        );
        ui.painter().text(
            pos2(rect.left() + 24.0, rect.bottom() - 18.0),
            Align2::LEFT_BOTTOM,
            &definition.name,
            FontId::proportional(26.0),
            Color32::WHITE,
        );
        ui.add_space(10.0);

        panel(ui, |ui| {
            ui.horizontal(|ui| {
                chip(
                    ui,
                    if self.install.is_some() {
                        "Installed"
                    } else {
                        "Install not found"
                    },
                    if self.install.is_some() { p.ok } else { p.warn },
                );
                chip(
                    ui,
                    if self.meta.target_dir.is_some() {
                        "Save folder set"
                    } else {
                        "No save folder"
                    },
                    if self.meta.target_dir.is_some() {
                        p.ok
                    } else {
                        p.warn
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(
                        ui,
                        "Play",
                        Some(Icon::Play),
                        Kind::Primary,
                        self.can_launch(),
                    )
                    .clicked()
                    {
                        launch = true;
                    }
                });
            });
            ui.add_space(8.0);
            egui::Grid::new("game_info")
                .num_columns(2)
                .spacing([24.0, 10.0])
                .show(ui, |ui| {
                    let row = |ui: &mut egui::Ui, k: &str, v: String| {
                        ui.label(RichText::new(k).color(p.text_dim));
                        ui.add(egui::Label::new(RichText::new(v).color(p.text)).wrap());
                        ui.end_row();
                    };
                    row(
                        ui,
                        "Launcher",
                        launchers::describe_kind(&definition.launcher).to_string(),
                    );
                    row(ui, "Process", definition.process_names.join(", "));
                    row(
                        ui,
                        "Install location",
                        self.install
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "Not found automatically".to_string()),
                    );
                    row(
                        ui,
                        "Save folder",
                        self.meta
                            .target_dir
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "Not selected".to_string()),
                    );
                    row(
                        ui,
                        "Save files",
                        match &self.scan {
                            Some(s) => format!(
                                "{} files, {}",
                                s.files.len(),
                                ui::fmt_size(s.total_bytes())
                            ),
                            None => "n/a".to_string(),
                        },
                    );
                });
            if let Some(scan) = &self.scan {
                for issue in &scan.issues {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        icon_label(ui, Icon::Warning, 16.0, p.bad);
                        ui.label(RichText::new(issue).color(p.bad));
                    });
                }
                if !scan.unexpected.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        icon_label(ui, Icon::About, 16.0, p.warn);
                        ui.label(
                            RichText::new(format!(
                                "Unexpected items (left untouched): {}",
                                scan.unexpected.join(", ")
                            ))
                            .color(p.warn),
                        );
                    });
                }
            }
        });

        ui.add_space(14.0);
        widgets::section_title(ui, "Rockstar profile folders");
        let mut pick: Option<PathBuf> = None;
        let mut browse = false;
        let mut rescan = false;
        panel(ui, |ui| {
            ui.label(
                RichText::new("Each folder belongs to one Rockstar account. DualSave profiles are bound to a single folder and are never mixed between folders.")
                    .size(13.0)
                    .color(p.text_dim),
            );
            ui.add_space(8.0);
            if !self.loaded {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().color(p.accent));
                    ui.label(RichText::new("Scanning...").color(p.text_dim));
                });
            } else if self.discovered.is_empty() {
                widgets::callout(
                    ui,
                    p.warn,
                    Icon::Folder,
                    "No Rockstar profile folders found",
                    "Use Browse to select one manually (the folder that contains your SGTA files).",
                    |_| {},
                );
            }
            for dir in &self.discovered {
                let selected = self.meta.target_dir.as_ref() == Some(&dir.path);
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
                let hov = ui.ctx().animate_bool_with_time(
                    Id::new(("dir", &dir.id)),
                    ui.rect_contains_pointer(rect),
                    0.12,
                );
                let fill = if selected {
                    p.accent.gamma_multiply(0.1)
                } else {
                    p.surface.lerp_to_gamma(p.surface_hi, hov)
                };
                ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
                ui.painter().rect_stroke(
                    rect,
                    Rounding::same(9.0),
                    Stroke::new(1.0_f32, if selected { p.accent } else { p.border }),
                );
                let mut c = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(vec2(14.0, 8.0)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                icon_label(
                    &mut c,
                    Icon::Folder,
                    20.0,
                    if selected { p.accent } else { p.text_dim },
                );
                c.vertical(|c| {
                    c.spacing_mut().item_spacing.y = 0.0;
                    c.label(RichText::new(&dir.id).monospace().strong().color(p.text));
                    c.label(
                        RichText::new(format!(
                            "{} save files, modified {}",
                            dir.save_files,
                            ui::fmt_time(dir.modified)
                        ))
                        .size(12.5)
                        .color(p.text_dim),
                    );
                });
                c.with_layout(Layout::right_to_left(Align::Center), |c| {
                    if selected {
                        chip(c, "Selected", p.ok);
                    } else if button(
                        c,
                        "Use this folder",
                        None,
                        Kind::Secondary,
                        self.can_mutate(),
                    )
                    .clicked()
                    {
                        pick = Some(dir.path.clone());
                    }
                });
                ui.add_space(6.0);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if button(ui, "Browse...", Some(Icon::Folder), Kind::Secondary, true).clicked() {
                    browse = true;
                }
                if button(ui, "Rescan", Some(Icon::Refresh), Kind::Ghost, true).clicked() {
                    rescan = true;
                }
            });
        });

        ui.add_space(14.0);
        widgets::callout(
            ui,
            p.warn,
            Icon::Warning,
            "Rockstar cloud saves",
            CLOUD_WARNING,
            |_| {},
        );

        if let Some(path) = pick {
            self.set_target(path);
        }
        if browse {
            self.browse_target();
        }
        if rescan {
            self.refresh();
            self.ok("Rescanning save folders.");
        }
        if launch {
            self.request_launch(None);
        }
    }
}
