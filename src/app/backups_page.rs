use super::*;
use crate::ui::widgets::{button, chip, icon_button, icon_label};
use eframe::egui::{Sense, UiBuilder};

impl DualSaveApp {
    pub(super) fn page_backups(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        let can = self.can_mutate();
        let total: u64 = self.backups.iter().map(|b| b.total_bytes()).sum();
        widgets::page_header(
            ui,
            "Backups",
            &format!(
                "{} stored, {}. Backups are created before every switch and restore.",
                self.backups.len(),
                ui::fmt_size(total)
            ),
        );
        let has_saves = self.scan.as_ref().is_some_and(|s| !s.files.is_empty());
        let mut create = false;
        let mut open_folder = false;
        let mut verify: Option<String> = None;
        let mut restore: Option<(String, String)> = None;
        let mut toggle: Option<String> = None;

        widgets::toolbar(ui, |ui| {
            if button(
                ui,
                "Create backup now",
                Some(Icon::Save),
                Kind::Primary,
                can && self.identity.is_some() && has_saves,
            )
            .on_hover_text("Back up the save files currently in the game folder")
            .clicked()
            {
                create = true;
            }
            if button(
                ui,
                "Open backup folder",
                Some(Icon::Folder),
                Kind::Secondary,
                true,
            )
            .clicked()
            {
                open_folder = true;
            }
        });

        if !self.loaded {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().color(p.accent));
                ui.label(RichText::new("Loading backups...").color(p.text_dim));
            });
        } else if self.backups.is_empty() {
            widgets::empty_state(
                ui,
                Icon::Clock,
                "No backups yet",
                "A verified backup is created automatically before any profile switch or restore. You can also create one manually.",
                |ui| {
                    if button(ui, "Create backup now", Some(Icon::Save), Kind::Primary, can && self.identity.is_some() && has_saves).clicked() {
                        create = true;
                    }
                },
            );
        }

        let backups = self.backups.clone();
        for (index, backup) in backups.iter().enumerate() {
            let expanded = self.expanded_backup.as_deref() == Some(backup.id.as_str());
            let same = self.identity.as_deref() == Some(backup.rockstar_id.as_str());
            let reveal = self.reveal(index.min(12));
            let expand_t =
                ui.ctx()
                    .animate_bool_with_time(Id::new(("bk_exp", &backup.id)), expanded, 0.2);
            let files_h = backup.files.len() as f32 * 22.0 + 12.0;
            let height = 74.0 + easing::cubic_out(expand_t) * files_h;
            let (slot, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            let rect = slot.translate(vec2(0.0, (1.0 - reveal) * 10.0));
            let hover = ui.ctx().animate_bool_with_time(
                Id::new(("bk_card", &backup.id)),
                ui.rect_contains_pointer(Rect::from_min_size(slot.min, vec2(slot.width(), 74.0))),
                0.12,
            );
            let mut card = ui.new_child(UiBuilder::new().max_rect(rect));
            card.set_opacity(reveal);
            widgets::paint_card(card.painter(), &p, rect, hover * 0.6, false, None);

            let (color, _) = reason_style(&p, backup.reason);
            let head = Rect::from_min_size(rect.min, vec2(rect.width(), 74.0));
            card.painter().circle_filled(
                egui::pos2(head.left() + 34.0, head.center().y),
                18.0,
                color.gamma_multiply(0.15),
            );
            Icon::Clock.paint(
                card.painter(),
                egui::pos2(head.left() + 34.0, head.center().y),
                18.0,
                color,
            );

            let mut row = card.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_max(
                        egui::pos2(head.left() + 66.0, head.top() + 12.0),
                        egui::pos2(head.right() - 14.0, head.bottom() - 12.0),
                    ))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let actions_w = 250.0;
            let text_w = (row.max_rect().width() - actions_w).max(120.0);
            row.allocate_ui_with_layout(vec2(text_w, 50.0), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(backup.reason.label()).strong().color(p.text),
                        )
                        .truncate(),
                    );
                    if backup.verified {
                        chip(ui, "Verified", p.ok);
                    }
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{}  -  {}  -  {} files, {}",
                            ui::fmt_relative(Some(backup.created)),
                            backup.label,
                            backup.files.len(),
                            ui::fmt_size(backup.total_bytes())
                        ))
                        .size(12.5)
                        .color(p.text_dim),
                    )
                    .truncate(),
                )
                .on_hover_text(ui::fmt_time(Some(backup.created)));
                if !same {
                    ui.horizontal(|ui| {
                        icon_label(ui, Icon::Warning, 13.0, p.warn);
                        ui.label(
                            RichText::new(format!("Rockstar folder {}", backup.rockstar_id))
                                .size(12.0)
                                .color(p.warn),
                        );
                    });
                }
            });
            row.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let chevron = if expanded {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                };
                if icon_button(
                    ui,
                    chevron,
                    if expanded { "Hide files" } else { "Show files" },
                    Kind::Ghost,
                    true,
                )
                .clicked()
                {
                    toggle = Some(backup.id.clone());
                }
                if button(
                    ui,
                    "Restore",
                    Some(Icon::Switch),
                    Kind::Secondary,
                    can && same,
                )
                .clicked()
                {
                    restore = Some((backup.id.clone(), backup.label.clone()));
                }
                if button(
                    ui,
                    "Verify",
                    Some(Icon::Shield),
                    Kind::Ghost,
                    self.busy.is_none(),
                )
                .clicked()
                {
                    verify = Some(backup.id.clone());
                }
            });

            if expand_t > 0.02 {
                let files_rect = Rect::from_min_max(
                    egui::pos2(rect.left() + 66.0, head.bottom() - 2.0),
                    egui::pos2(rect.right() - 14.0, rect.bottom() - 6.0),
                );
                let mut files = card.new_child(
                    UiBuilder::new()
                        .max_rect(files_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                files.set_clip_rect(files_rect.intersect(card.clip_rect()));
                files.set_opacity(expand_t);
                files.spacing_mut().item_spacing.y = 4.0;
                for f in &backup.files {
                    files.label(
                        RichText::new(format!("{}    {}", f.name, ui::fmt_size(f.size)))
                            .monospace()
                            .size(12.0)
                            .color(p.text_dim),
                    );
                }
            }
            ui.add_space(4.0);
        }

        if open_folder {
            let path = self.game().backup_root.clone();
            if !path.exists() {
                let _ = std::fs::create_dir_all(&path);
            }
            if let Err(err) = open_in_file_manager(&path) {
                self.fail(format!("Could not open {}: {err}", path.display()));
            }
        }
        if let Some(id) = toggle {
            self.expanded_backup = if self.expanded_backup.as_deref() == Some(id.as_str()) {
                None
            } else {
                Some(id)
            };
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
        if let Some((id, label)) = restore {
            self.open_dialog(Dialog::ConfirmRestore { id, label });
        }
    }
}

fn reason_style(p: &ui::Palette, reason: BackupReason) -> (Color32, &'static str) {
    match reason {
        BackupReason::Manual => (p.accent, "Manual"),
        BackupReason::Auto => (p.ok, "Automatic"),
        _ => (p.orange, "Safety"),
    }
}
