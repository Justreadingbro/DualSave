use super::*;
use crate::ui::widgets::{button, panel, setting_row, text_input, toggle};

impl DualSaveApp {
    pub(super) fn page_settings(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        widgets::page_header(ui, "Settings", "Changes are saved automatically.");
        let mut changed = false;
        let mut rebuild = false;
        let mut remove_root: Option<usize> = None;
        let mut add_root = false;
        let mut rescan = false;
        let mut apply_backup_dir: Option<Option<PathBuf>> = None;
        let mut theme_changed = false;

        widgets::section_title(ui, "Backups");
        panel(ui, |ui| {
            ui.label(RichText::new("Backup folder").strong().color(p.text));
            ui.label(
                RichText::new("Leave empty to use the default under %APPDATA%\\DualSave. Existing backups are not moved.")
                    .size(13.0)
                    .color(p.text_dim),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let enabled = self.busy.is_none();
                ui.add_enabled_ui(enabled, |ui| {
                    ui.allocate_ui_with_layout(
                        vec2((ui.available_width() - 270.0).max(160.0), 36.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            text_input(ui, &mut self.backup_dir_text, "Default location", 400);
                        },
                    );
                });
                if button(ui, "Browse", Some(Icon::Folder), Kind::Secondary, enabled).clicked() {
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        self.backup_dir_text = path.display().to_string();
                    }
                }
                if button(ui, "Apply", Some(Icon::Check), Kind::Primary, enabled).clicked() {
                    let text = self.backup_dir_text.trim().to_string();
                    apply_backup_dir = Some(if text.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(text))
                    });
                }
            });
            widgets::divider(ui);
            setting_row(
                ui,
                "Automatic backups",
                "Back up before launching and after the game closes. Backups before every switch or restore are always created.",
                |ui| {
                    if toggle(ui, &mut self.cfg.auto_backup).changed() {
                        changed = true;
                    }
                },
            );
            widgets::divider(ui);
            setting_row(
                ui,
                "Backups to keep",
                "Older backups are pruned, but the newest backup for each profile is always kept.",
                |ui| {
                    let resp = ui.add(
                        egui::Slider::new(&mut self.cfg.keep_backups, 5..=200).suffix(" backups"),
                    );
                    if resp.drag_stopped()
                        || (resp.changed() && !resp.dragged() && !resp.is_pointer_button_down_on())
                    {
                        changed = true;
                        rebuild = true;
                    }
                },
            );
        });

        ui.add_space(14.0);
        widgets::section_title(ui, "General");
        panel(ui, |ui| {
            setting_row(
                ui,
                "Dark theme",
                "Switch between the dark and light appearance.",
                |ui| {
                    if toggle(ui, &mut self.cfg.dark_theme).changed() {
                        theme_changed = true;
                        changed = true;
                    }
                },
            );
            widgets::divider(ui);
            setting_row(
                ui,
                "Reopen last page",
                "Open DualSave on the page you were using when you closed it.",
                |ui| {
                    if toggle(ui, &mut self.cfg.reopen_last_page).changed() {
                        changed = true;
                    }
                },
            );
            widgets::divider(ui);
            setting_row(
                ui,
                "Log level",
                "Applies after restarting DualSave.",
                |ui| {
                    egui::ComboBox::from_id_salt("log_level")
                        .selected_text(self.cfg.log_level.clone())
                        .show_ui(ui, |ui| {
                            for level in ["error", "warn", "info", "debug"] {
                                if ui
                                    .selectable_value(
                                        &mut self.cfg.log_level,
                                        level.to_string(),
                                        level,
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );
        });

        ui.add_space(14.0);
        widgets::section_title(ui, "Game discovery");
        panel(ui, |ui| {
            ui.label(
                RichText::new("Extra folders searched for Rockstar profile folders.")
                    .size(13.0)
                    .color(p.text_dim),
            );
            ui.add_space(6.0);
            if self.cfg.extra_save_roots.is_empty() {
                ui.label(RichText::new("No extra folders added.").color(p.text_faint));
            }
            for (i, root) in self.cfg.extra_save_roots.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(root.display().to_string())
                                .monospace()
                                .size(12.5)
                                .color(p.text),
                        )
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::icon_button(
                            ui,
                            Icon::Close,
                            "Remove folder",
                            Kind::Danger,
                            true,
                        )
                        .clicked()
                        {
                            remove_root = Some(i);
                        }
                    });
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if button(ui, "Add folder", Some(Icon::Plus), Kind::Secondary, true).clicked() {
                    add_root = true;
                }
                if button(ui, "Rescan", Some(Icon::Refresh), Kind::Ghost, true).clicked() {
                    rescan = true;
                }
            });
        });

        if let Some(dir) = apply_backup_dir {
            let usable = match &dir {
                Some(path) => std::fs::create_dir_all(path)
                    .map_err(|e| e.to_string())
                    .and_then(|_| {
                        let probe = path.join(".dualsave-write-test");
                        std::fs::write(&probe, b"ok")
                            .and_then(|_| std::fs::remove_file(&probe))
                            .map_err(|e| e.to_string())
                    }),
                None => Ok(()),
            };
            match usable {
                Ok(()) => {
                    self.cfg.backup_dir = dir;
                    changed = true;
                    rebuild = true;
                    self.ok("Backup folder updated.");
                }
                Err(err) => self.fail(format!("That backup folder can't be used: {err}")),
            }
        }
        if theme_changed {
            ui::apply_theme(&self.egui_ctx, self.cfg.dark_theme);
        }
        if add_root {
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                if !self.cfg.extra_save_roots.contains(&path) {
                    self.cfg.extra_save_roots.push(path);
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
        if rebuild && self.busy.is_none() {
            self.contexts =
                Self::build_contexts(&self.registry, &self.paths, &self.cfg, &self.probe);
            self.refresh();
        }
        if rescan {
            self.refresh();
        }
    }
}
