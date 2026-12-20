use super::*;
use crate::profiles::{MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS};
use crate::ui::widgets::{button, callout, text_input};

pub(super) fn name_problem(
    existing: &[ProfileMeta],
    name: &str,
    except: Option<Uuid>,
) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some(String::new());
    }
    if name.chars().any(|c| c.is_control()) {
        return Some("Names can't contain control characters.".to_string());
    }
    if existing
        .iter()
        .any(|p| Some(p.id) != except && p.name.to_lowercase() == name.to_lowercase())
    {
        return Some("A profile with this name already exists.".to_string());
    }
    None
}

struct Frame<'a> {
    title: &'a str,
    icon: Icon,
    color: Color32,
}

fn modal(ctx: &egui::Context, serial: u64, frame: Frame<'_>, add: impl FnOnce(&mut egui::Ui)) {
    let p = pal(ctx);
    let t = easing::cubic_out(ctx.animate_bool_with_time(Id::new(("dialog_t", serial)), true, 0.2));
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("dialog_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
            ui.painter().rect_filled(
                rect,
                Rounding::ZERO,
                Color32::from_black_alpha((165.0 * t) as u8),
            );
        });
    let width = (screen.width() - 48.0).clamp(280.0, 470.0);
    egui::Area::new(Id::new("dialog_area"))
        .order(Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, (1.0 - t) * 18.0))
        .show(ctx, |ui| {
            ui.set_opacity(t);
            egui::Frame::none()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border_hi))
                .rounding(Rounding::same(14.0))
                .inner_margin(Margin::same(22.0))
                .shadow(egui::epaint::Shadow {
                    offset: vec2(0.0, 14.0),
                    blur: 40.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(170),
                })
                .show(ui, |ui| {
                    ui.set_width(width - 44.0);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            18.0,
                            frame.color.gamma_multiply(0.16),
                        );
                        frame
                            .icon
                            .paint(ui.painter(), rect.center(), 19.0, frame.color);
                        ui.label(RichText::new(frame.title).size(19.0).strong().color(p.text));
                    });
                    add(ui);
                });
        });
    if t < 1.0 {
        ctx.request_repaint();
    }
}

fn body(ui: &mut egui::Ui, text: &str) {
    let p = pal(ui.ctx());
    ui.add(egui::Label::new(RichText::new(text).color(p.text_dim)).wrap());
}

fn field_label(ui: &mut egui::Ui, text: &str, counter: Option<(usize, usize)>) {
    let p = pal(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new(text).size(13.0).strong().color(p.text));
        if let Some((n, max)) = counter {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{n}/{max}"))
                        .size(12.0)
                        .color(p.text_faint),
                );
            });
        }
    });
}

impl DualSaveApp {
    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        if matches!(self.dialog, Dialog::None) {
            return;
        }
        let p = pal(ctx);
        let serial = self.dialog_serial;
        let first_frames = self.dialog_started.elapsed() < Duration::from_millis(120);
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        let mut dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        let mut act: Option<DialogAct> = None;
        let existing = &self.profiles;

        match &mut dialog {
            Dialog::None => {}
            Dialog::Cloud => modal(
                ctx,
                serial,
                Frame {
                    title: "Rockstar cloud saves",
                    icon: Icon::Warning,
                    color: p.warn,
                },
                |ui| {
                    body(ui, CLOUD_WARNING);
                    ui.add_space(4.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "I understand", Some(Icon::Check), Kind::Primary, true)
                            .clicked()
                            || enter
                        {
                            act = Some(DialogAct::AckCloud);
                        }
                    });
                },
            ),
            Dialog::NewProfile { name, description } => modal(
                ctx,
                serial,
                Frame {
                    title: "New profile",
                    icon: Icon::Plus,
                    color: p.accent,
                },
                |ui| {
                    body(ui, "Create an empty profile. It starts with no save files.");
                    field_label(ui, "Name", Some((name.chars().count(), MAX_NAME_CHARS)));
                    let resp = text_input(ui, name, "e.g. Michael's story run", MAX_NAME_CHARS);
                    if first_frames {
                        resp.request_focus();
                    }
                    let problem = name_problem(existing, name, None);
                    if let Some(msg) = problem.as_ref().filter(|m| !m.is_empty()) {
                        ui.label(RichText::new(msg).size(12.5).color(p.bad));
                    }
                    field_label(
                        ui,
                        "Description (optional)",
                        Some((description.chars().count(), MAX_DESCRIPTION_CHARS)),
                    );
                    text_input(
                        ui,
                        description,
                        "Who plays this profile, progress notes...",
                        MAX_DESCRIPTION_CHARS,
                    );
                    let valid = problem.is_none();
                    ui.add_space(4.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "Create profile", Some(Icon::Plus), Kind::Primary, valid)
                            .clicked()
                            || (enter && valid)
                        {
                            act = Some(DialogAct::CreateProfile(name.clone(), description.clone()));
                        }
                        if button(ui, "Cancel", None, Kind::Ghost, true).clicked() || esc {
                            act = Some(DialogAct::Close);
                        }
                    });
                },
            ),
            Dialog::Import {
                name,
                description,
                folder,
                capture,
            } => {
                let title = if *capture {
                    "Capture current saves"
                } else {
                    "Import profile"
                };
                modal(
                    ctx,
                    serial,
                    Frame {
                        title,
                        icon: if *capture { Icon::Save } else { Icon::Import },
                        color: p.accent,
                    },
                    |ui| {
                        body(
                            ui,
                            if *capture {
                                "The save files currently in your game folder will be copied into a new profile. Nothing is removed."
                            } else {
                                "Choose a folder containing SGTA save files. Only valid save files are copied; other files are ignored."
                            },
                        );
                        field_label(ui, "Name", Some((name.chars().count(), MAX_NAME_CHARS)));
                        let resp = text_input(ui, name, "Profile name", MAX_NAME_CHARS);
                        if first_frames {
                            resp.request_focus();
                        }
                        let problem = name_problem(existing, name, None);
                        if let Some(msg) = problem.as_ref().filter(|m| !m.is_empty()) {
                            ui.label(RichText::new(msg).size(12.5).color(p.bad));
                        }
                        field_label(
                            ui,
                            "Description (optional)",
                            Some((description.chars().count(), MAX_DESCRIPTION_CHARS)),
                        );
                        text_input(
                            ui,
                            description,
                            "Notes about these saves",
                            MAX_DESCRIPTION_CHARS,
                        );
                        if !*capture {
                            field_label(ui, "Source folder", None);
                            ui.horizontal(|ui| {
                                if button(
                                    ui,
                                    "Choose folder",
                                    Some(Icon::Folder),
                                    Kind::Secondary,
                                    true,
                                )
                                .clicked()
                                {
                                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                        *folder = Some(path);
                                    }
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            folder
                                                .as_ref()
                                                .map(|p| p.display().to_string())
                                                .unwrap_or_else(|| "No folder chosen".to_string()),
                                        )
                                        .size(12.5)
                                        .color(p.text_dim),
                                    )
                                    .truncate(),
                                );
                            });
                        }
                        let valid = problem.is_none() && folder.is_some();
                        ui.add_space(4.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(
                                ui,
                                if *capture { "Capture" } else { "Import" },
                                Some(Icon::Import),
                                Kind::Primary,
                                valid,
                            )
                            .clicked()
                                || (enter && valid)
                            {
                                if let Some(f) = folder.clone() {
                                    act = Some(DialogAct::ImportProfile(
                                        name.clone(),
                                        description.clone(),
                                        f,
                                    ));
                                }
                            }
                            if button(ui, "Cancel", None, Kind::Ghost, true).clicked() || esc {
                                act = Some(DialogAct::Close);
                            }
                        });
                    },
                );
            }
            Dialog::EditProfile {
                id,
                name,
                description,
            } => {
                let id = *id;
                modal(
                    ctx,
                    serial,
                    Frame {
                        title: "Edit profile",
                        icon: Icon::Edit,
                        color: p.accent,
                    },
                    |ui| {
                        field_label(ui, "Name", Some((name.chars().count(), MAX_NAME_CHARS)));
                        let resp = text_input(ui, name, "Profile name", MAX_NAME_CHARS);
                        if first_frames {
                            resp.request_focus();
                        }
                        let problem = name_problem(existing, name, Some(id));
                        if let Some(msg) = problem.as_ref().filter(|m| !m.is_empty()) {
                            ui.label(RichText::new(msg).size(12.5).color(p.bad));
                        }
                        field_label(
                            ui,
                            "Description",
                            Some((description.chars().count(), MAX_DESCRIPTION_CHARS)),
                        );
                        text_input(
                            ui,
                            description,
                            "Notes about this profile",
                            MAX_DESCRIPTION_CHARS,
                        );
                        let valid = problem.is_none();
                        ui.add_space(4.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(ui, "Save changes", Some(Icon::Check), Kind::Primary, valid)
                                .clicked()
                                || (enter && valid)
                            {
                                act = Some(DialogAct::UpdateProfile(
                                    id,
                                    name.clone(),
                                    description.clone(),
                                ));
                            }
                            if button(ui, "Cancel", None, Kind::Ghost, true).clicked() || esc {
                                act = Some(DialogAct::Close);
                            }
                        });
                    },
                );
            }
            Dialog::ConfirmDelete { id, name } => modal(
                ctx,
                serial,
                Frame {
                    title: "Delete profile",
                    icon: Icon::Trash,
                    color: p.bad,
                },
                |ui| {
                    body(
                        ui,
                        &format!("Delete \"{name}\"? This removes the profile from DualSave."),
                    );
                    callout(ui, p.ok, Icon::Shield, "A backup is kept", "A verified backup of its saves is stored on the Backups page before deletion.", |_| {});
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "Delete profile", Some(Icon::Trash), Kind::Danger, true)
                            .clicked()
                        {
                            act = Some(DialogAct::Delete(*id));
                        }
                        if button(ui, "Cancel", None, Kind::Ghost, true).clicked() || esc {
                            act = Some(DialogAct::Close);
                        }
                    });
                },
            ),
            Dialog::ConfirmSwitch {
                id,
                name,
                launch,
                untracked,
            } => modal(
                ctx,
                serial,
                Frame {
                    title: "Switch profile",
                    icon: Icon::Switch,
                    color: p.accent,
                },
                |ui| {
                    body(ui, &format!("Switch to \"{name}\"?"));
                    body(ui, "Your current saves are backed up and verified first, the active profile's latest progress is kept, and everything rolls back automatically if a step fails.");
                    if *untracked {
                        callout(
                            ui,
                            p.warn,
                            Icon::Warning,
                            "Current saves aren't in any profile",
                            "They will only be kept as a backup. Cancel and use \"Capture current saves\" if you want them as a profile.",
                            |_| {},
                        );
                    }
                    if *launch {
                        body(ui, "The game will launch after switching.");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if *launch { "Switch and play" } else { "Switch" };
                        if button(ui, label, Some(Icon::Switch), Kind::Primary, true).clicked()
                            || enter
                        {
                            act = Some(DialogAct::Switch(*id, *launch));
                        }
                        if button(ui, "Cancel", None, Kind::Ghost, true).clicked() || esc {
                            act = Some(DialogAct::Close);
                        }
                    });
                },
            ),
            Dialog::ConfirmRestore { id, label } => modal(
                ctx,
                serial,
                Frame {
                    title: "Restore backup",
                    icon: Icon::Clock,
                    color: p.accent,
                },
                |ui| {
                    body(
                        ui,
                        &format!("Replace the current save files with the backup \"{label}\"?"),
                    );
                    body(ui, "The current files are backed up first and restored automatically if anything fails.");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "Restore", Some(Icon::Switch), Kind::Primary, true).clicked()
                            || enter
                        {
                            act = Some(DialogAct::Restore(id.clone()));
                        }
                        if button(ui, "Cancel", None, Kind::Ghost, true).clicked() || esc {
                            act = Some(DialogAct::Close);
                        }
                    });
                },
            ),
            Dialog::Rebind { id, name } => modal(
                ctx,
                serial,
                Frame {
                    title: "Bind to this Rockstar folder",
                    icon: Icon::Link,
                    color: p.warn,
                },
                |ui| {
                    body(
                        ui,
                        &format!("\"{name}\" was created for a different Rockstar profile folder."),
                    );
                    callout(
                        ui,
                        p.warn,
                        Icon::Warning,
                        "Only continue if you're sure",
                        "Binding it to the current folder means its saves will be written into another Rockstar account's folder.",
                        |_| {},
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "Bind profile", Some(Icon::Link), Kind::Primary, true)
                            .clicked()
                        {
                            act = Some(DialogAct::Rebind(*id));
                        }
                        if button(ui, "Cancel", None, Kind::Ghost, true).clicked() || esc {
                            act = Some(DialogAct::Close);
                        }
                    });
                },
            ),
        }
        match act {
            Some(a) => self.handle_dialog_act(a),
            None => self.dialog = dialog,
        }
    }

    fn handle_dialog_act(&mut self, act: DialogAct) {
        match act {
            DialogAct::Close => {}
            DialogAct::AckCloud => {
                self.cfg.cloud_warning_acknowledged = true;
                self.save_cfg();
            }
            DialogAct::CreateProfile(name, description) => {
                let Some(identity) = self.identity.clone() else {
                    self.fail("Select a Rockstar profile folder first.");
                    return;
                };
                let result = self.game().create_profile(&name, &identity).and_then(|p| {
                    if description.trim().is_empty() {
                        Ok(p)
                    } else {
                        self.game().update_profile(p.id, &p.name, &description)?;
                        Ok(p)
                    }
                });
                match result {
                    Ok(p) => {
                        self.refresh();
                        self.ok(format!("Created empty profile {}.", p.name));
                    }
                    Err(err) => self.fail(err.to_string()),
                }
            }
            DialogAct::ImportProfile(name, description, folder) => {
                let Some(identity) = self.identity.clone() else {
                    self.fail("Select a Rockstar profile folder first.");
                    return;
                };
                self.spawn_task("Importing profile", move |c| {
                    let p = c.import_from_dir(&name, &folder, &identity)?;
                    if !description.trim().is_empty() {
                        c.update_profile(p.id, &p.name, &description)?;
                    }
                    Ok(format!("Imported {} ({} files).", p.name, p.manifest.len()))
                });
            }
            DialogAct::UpdateProfile(id, name, description) => {
                match self.game().update_profile(id, &name, &description) {
                    Ok(()) => {
                        self.refresh();
                        self.ok("Profile updated.");
                    }
                    Err(err) => self.fail(err.to_string()),
                }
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
                    self.fail("Select a Rockstar profile folder first.");
                    return;
                };
                match self.game().rebind_profile(id, &identity) {
                    Ok(()) => {
                        self.refresh();
                        self.ok("Profile bound to the current Rockstar folder.");
                    }
                    Err(err) => self.fail(err.to_string()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn profile(name: &str) -> ProfileMeta {
        ProfileMeta {
            id: Uuid::new_v4(),
            name: name.to_string(),
            rockstar_id: "X".to_string(),
            created: Utc::now(),
            last_played: None,
            last_updated: None,
            manifest: Vec::new(),
            description: String::new(),
        }
    }

    #[test]
    fn name_validation_matches_engine_rules() {
        let a = profile("Alpha");
        let list = vec![a.clone()];
        assert_eq!(name_problem(&list, "  ", None), Some(String::new()));
        assert!(name_problem(&list, "alpha", None)
            .unwrap()
            .contains("already exists"));
        assert_eq!(name_problem(&list, "alpha", Some(a.id)), None);
        assert_eq!(name_problem(&list, "Beta", None), None);
        assert!(name_problem(&list, "bad\tname", None).is_some());
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    use crate::storage::AppPaths;

    #[test]
    fn every_dialog_renders() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("appdata"));
        paths.ensure_dirs().unwrap();
        let cfg = AppConfig {
            cloud_warning_acknowledged: true,
            ..AppConfig::default()
        };
        let ctx = egui::Context::default();
        let mut app = DualSaveApp::with_context(&ctx, paths, cfg);
        let id = Uuid::new_v4();
        let dialogs = vec![
            Dialog::Cloud,
            Dialog::NewProfile {
                name: "x".into(),
                description: String::new(),
            },
            Dialog::Import {
                name: String::new(),
                description: String::new(),
                folder: None,
                capture: false,
            },
            Dialog::Import {
                name: "n".into(),
                description: "d".into(),
                folder: Some(PathBuf::from("/tmp")),
                capture: true,
            },
            Dialog::EditProfile {
                id,
                name: "n".into(),
                description: "d".into(),
            },
            Dialog::ConfirmDelete {
                id,
                name: "n".into(),
            },
            Dialog::ConfirmSwitch {
                id,
                name: "n".into(),
                launch: true,
                untracked: true,
            },
            Dialog::ConfirmRestore {
                id: "b".into(),
                label: "l".into(),
            },
            Dialog::Rebind {
                id,
                name: "n".into(),
            },
        ];
        for dialog in dialogs {
            app.open_dialog(dialog);
            for i in 0..4 {
                let input = egui::RawInput {
                    time: Some(f64::from(i) * 0.05),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::pos2(0.0, 0.0),
                        egui::vec2(800.0, 600.0),
                    )),
                    ..Default::default()
                };
                let out = ctx.run(input, |ctx| app.ui_frame(ctx));
                assert!(!out.shapes.is_empty());
            }
            assert!(!matches!(app.dialog, Dialog::None));
        }
    }
}
