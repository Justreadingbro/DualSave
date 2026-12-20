use super::*;
use crate::ui::widgets::{button, chip, columns_for, icon_button, icon_label};
use eframe::egui::{Sense, UiBuilder};

enum ProfileAct {
    None,
    New,
    Import,
    Capture,
    Switch(Uuid),
    Play(Uuid),
    Export(Uuid),
    Delete(Uuid),
    Edit(Uuid),
    Rebind(Uuid),
    ChooseFolder,
}

const CARD_HEIGHT: f32 = 214.0;

impl DualSaveApp {
    pub(super) fn page_profiles(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        let can = self.can_mutate();
        let has_target = self.identity.is_some();
        let has_saves = self.scan.as_ref().is_some_and(|s| !s.files.is_empty());
        let mut act = ProfileAct::None;

        let subtitle = match self.profiles.len() {
            0 => "Keep every player's saves separate.".to_string(),
            1 => "1 profile. Switch between them in one click.".to_string(),
            n => format!("{n} profiles. Switch between them in one click."),
        };
        widgets::page_header(ui, "Profiles", &subtitle);

        widgets::toolbar(ui, |ui| {
            if button(
                ui,
                "New profile",
                Some(Icon::Plus),
                Kind::Primary,
                can && has_target,
            )
            .on_hover_text("Create an empty profile")
            .clicked()
            {
                act = ProfileAct::New;
            }
            if button(
                ui,
                "Import folder",
                Some(Icon::Import),
                Kind::Secondary,
                can && has_target,
            )
            .on_hover_text("Create a profile from a folder containing SGTA save files")
            .clicked()
            {
                act = ProfileAct::Import;
            }
            if button(
                ui,
                "Capture current saves",
                Some(Icon::Save),
                Kind::Secondary,
                can && has_target && has_saves,
            )
            .on_hover_text("Store the save files currently in the game folder as a new profile")
            .clicked()
            {
                act = ProfileAct::Capture;
            }
        });

        if let Some(problem) = self.load_problem.clone() {
            widgets::callout(
                ui,
                p.bad,
                Icon::Warning,
                "Could not read profiles",
                &problem,
                |_| {},
            );
        }
        if !has_target && self.loaded {
            widgets::callout(
                ui,
                p.warn,
                Icon::Folder,
                "No Rockstar profile folder selected",
                "Choose the folder that holds your GTA V saves before creating or switching profiles.",
                |ui| {
                    if button(ui, "Choose folder", Some(Icon::Folder), Kind::Secondary, true).clicked() {
                        act = ProfileAct::ChooseFolder;
                    }
                },
            );
        }
        if self.game_running() {
            widgets::callout(
                ui,
                p.warn,
                Icon::Warning,
                "The game is running",
                "Profile changes are disabled until it closes, so your saves can't be corrupted.",
                |_| {},
            );
        }

        if !self.loaded {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().color(p.accent));
                ui.label(RichText::new("Loading profiles...").color(p.text_dim));
            });
        } else if self.profiles.is_empty() {
            widgets::empty_state(
                ui,
                Icon::Profiles,
                "No profiles yet",
                "Create an empty profile for a fresh start, or capture the saves currently in your game folder so nothing is lost.",
                |ui| {
                    if button(ui, "New profile", Some(Icon::Plus), Kind::Primary, can && has_target).clicked() {
                        act = ProfileAct::New;
                    }
                    if button(
                        ui,
                        "Capture current saves",
                        Some(Icon::Save),
                        Kind::Secondary,
                        can && has_target && has_saves,
                    )
                    .clicked()
                    {
                        act = ProfileAct::Capture;
                    }
                },
            );
        } else {
            let (cols, w) = columns_for(ui.available_width(), 320.0, 14.0);
            let profiles = self.profiles.clone();
            for (row, chunk) in profiles.chunks(cols).enumerate() {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for (i, profile) in chunk.iter().enumerate() {
                        self.profile_card(ui, profile, w, row * cols + i, &mut act);
                    }
                });
                ui.add_space(6.0);
            }
        }

        match act {
            ProfileAct::None => {}
            ProfileAct::New => self.open_dialog(Dialog::NewProfile {
                name: String::new(),
                description: String::new(),
            }),
            ProfileAct::Import => self.open_dialog(Dialog::Import {
                name: String::new(),
                description: String::new(),
                folder: None,
                capture: false,
            }),
            ProfileAct::Capture => {
                let folder = self.meta.target_dir.clone();
                self.open_dialog(Dialog::Import {
                    name: String::new(),
                    description: String::new(),
                    folder,
                    capture: true,
                });
            }
            ProfileAct::Switch(id) => self.request_switch(id, false),
            ProfileAct::Play(id) => self.request_launch(Some(id)),
            ProfileAct::Export(id) => {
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
            ProfileAct::Delete(id) => {
                let name = self.profile_name(id);
                self.open_dialog(Dialog::ConfirmDelete { id, name });
            }
            ProfileAct::Edit(id) => {
                if let Some(profile) = self.profiles.iter().find(|p| p.id == id) {
                    let dialog = Dialog::EditProfile {
                        id,
                        name: profile.name.clone(),
                        description: profile.description.clone(),
                    };
                    self.open_dialog(dialog);
                }
            }
            ProfileAct::Rebind(id) => {
                let name = self.profile_name(id);
                self.open_dialog(Dialog::Rebind { id, name });
            }
            ProfileAct::ChooseFolder => self.go(Page::Games),
        }
    }

    fn profile_card(
        &self,
        ui: &mut egui::Ui,
        profile: &ProfileMeta,
        width: f32,
        index: usize,
        act: &mut ProfileAct,
    ) {
        let p = pal(ui.ctx());
        let can = self.can_mutate();
        let active = self.meta.active_profile == Some(profile.id);
        let matches = self.profile_matches_folder(profile);
        let reveal = self.reveal(index);

        let (slot, _) = ui.allocate_exact_size(vec2(width, CARD_HEIGHT), Sense::hover());
        let rect = slot.translate(vec2(0.0, (1.0 - reveal) * 12.0));
        let hover = ui.ctx().animate_bool_with_time(
            Id::new(("profile_card", profile.id)),
            ui.rect_contains_pointer(slot),
            0.15,
        );
        let mut card = ui.new_child(UiBuilder::new().max_rect(rect));
        card.set_opacity(reveal);
        widgets::paint_card(
            card.painter(),
            &p,
            rect,
            hover,
            active,
            if active { Some(p.ok) } else { None },
        );
        if active {
            let bar =
                Rect::from_min_size(rect.min + vec2(18.0, 0.0), vec2(rect.width() - 36.0, 2.5));
            card.painter()
                .rect_filled(bar, Rounding::same(2.0), p.ok.gamma_multiply(0.9));
        }

        let inner = rect.shrink2(vec2(16.0, 16.0));
        let mut top = card.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        top.spacing_mut().item_spacing = vec2(8.0, 4.0);
        top.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            widgets::avatar(ui, &profile.name, 42.0, active);
            let chip_w = if active { 70.0 } else { 0.0 };
            let text_w = (inner.width() - 42.0 - 12.0 - chip_w).max(60.0);
            ui.allocate_ui_with_layout(vec2(text_w, 42.0), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(&profile.name)
                            .size(17.0)
                            .strong()
                            .color(p.text),
                    )
                    .truncate(),
                )
                .on_hover_text(&profile.name);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Rockstar folder {}", profile.rockstar_id))
                            .monospace()
                            .size(11.5)
                            .color(p.text_faint),
                    )
                    .truncate(),
                );
            });
            if active {
                chip(ui, "Active", p.ok);
            }
        });
        top.add_space(2.0);
        if profile.description.is_empty() {
            top.add(
                egui::Label::new(
                    RichText::new("No description")
                        .size(13.0)
                        .italics()
                        .color(p.text_faint),
                )
                .truncate(),
            );
        } else {
            top.add(
                egui::Label::new(
                    RichText::new(&profile.description)
                        .size(13.0)
                        .color(p.text_dim),
                )
                .truncate(),
            )
            .on_hover_text(&profile.description);
        }
        top.add_space(2.0);
        let mine: Vec<&BackupMeta> = self
            .backups
            .iter()
            .filter(|b| b.profile_id == Some(profile.id))
            .collect();
        top.label(
            RichText::new(format!(
                "{} files  -  {}",
                profile.manifest.len(),
                ui::fmt_size(profile.total_bytes())
            ))
            .size(13.0)
            .color(p.text),
        );
        top.label(
            RichText::new(format!(
                "Last played {}",
                ui::fmt_relative(profile.last_played)
            ))
            .size(12.5)
            .color(p.text_dim),
        );
        if !matches {
            top.horizontal(|ui| {
                icon_label(ui, Icon::Warning, 14.0, p.warn);
                ui.add(
                    egui::Label::new(
                        RichText::new("Different Rockstar folder")
                            .size(12.5)
                            .color(p.warn),
                    )
                    .truncate(),
                );
            });
        } else {
            let text = match mine.iter().map(|b| b.created).max() {
                Some(latest) => format!(
                    "{} backups  -  latest {}",
                    mine.len(),
                    ui::fmt_relative(Some(latest))
                ),
                None => "No backups yet".to_string(),
            };
            top.label(RichText::new(text).size(12.5).color(p.text_faint));
        }

        let bottom = Rect::from_min_max(
            egui::pos2(inner.left(), inner.bottom() - 34.0),
            inner.right_bottom(),
        );
        let mut row = card.new_child(
            UiBuilder::new()
                .max_rect(bottom)
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 6.0;
        let why = if self.game_running() {
            "Close the game first"
        } else if self.busy.is_some() {
            "Another operation is running"
        } else {
            ""
        };
        if !matches {
            if button(
                &mut row,
                "Bind to folder",
                Some(Icon::Link),
                Kind::Secondary,
                can && self.identity.is_some(),
            )
            .on_hover_text("Bind this profile to the currently selected Rockstar folder")
            .clicked()
            {
                *act = ProfileAct::Rebind(profile.id);
            }
        } else if active {
            button(&mut row, "In use", Some(Icon::Check), Kind::Ghost, false);
        } else if button(&mut row, "Switch", Some(Icon::Switch), Kind::Primary, can)
            .on_hover_text(if can { "Switch to this profile" } else { why })
            .clicked()
        {
            *act = ProfileAct::Switch(profile.id);
        }
        if matches
            && icon_button(
                &mut row,
                Icon::Play,
                if active {
                    "Play with this profile"
                } else {
                    "Switch and play"
                },
                Kind::Secondary,
                self.can_launch(),
            )
            .clicked()
        {
            *act = ProfileAct::Play(profile.id);
        }
        row.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_button(ui, Icon::Trash, "Delete profile", Kind::Danger, can).clicked() {
                *act = ProfileAct::Delete(profile.id);
            }
            if icon_button(
                ui,
                Icon::Export,
                "Export to a folder",
                Kind::Ghost,
                self.busy.is_none(),
            )
            .clicked()
            {
                *act = ProfileAct::Export(profile.id);
            }
            if icon_button(
                ui,
                Icon::Edit,
                "Edit name and description",
                Kind::Ghost,
                can,
            )
            .clicked()
            {
                *act = ProfileAct::Edit(profile.id);
            }
        });
    }
}
