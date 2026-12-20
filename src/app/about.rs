use super::*;
use crate::ui::widgets::{button, panel};

impl DualSaveApp {
    pub(super) fn page_about(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui.ctx());
        widgets::page_header(
            ui,
            "About",
            "Application information, data locations and notices.",
        );
        let mut open: Option<PathBuf> = None;
        panel(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(logo) = &self.logo {
                    ui.add(
                        egui::Image::new(SizedTexture::new(logo.id(), vec2(72.0, 72.0)))
                            .rounding(Rounding::same(16.0)),
                    );
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(RichText::new("Dual").size(26.0).strong().color(p.text));
                        ui.label(RichText::new("Save").size(26.0).strong().color(p.accent));
                    });
                    ui.label(
                        RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                            .color(p.text_dim),
                    );
                    ui.label(
                        RichText::new("Independent game profiles for people who share one PC.")
                            .color(p.text_dim),
                    );
                });
            });
            widgets::divider(ui);
            ui.label("Released under the MIT License. DualSave makes no network connections and collects no telemetry.");
            ui.add_space(6.0);
            ui.label(
                RichText::new("DualSave is an independent project. It is not affiliated with, endorsed by or sponsored by Rockstar Games, Take-Two Interactive, Valve/Steam or Nexus Mods.")
                    .size(13.0)
                    .color(p.text_dim),
            );
        });
        ui.add_space(14.0);
        widgets::section_title(ui, "Locations");
        panel(ui, |ui| {
            let rows = [
                ("Data folder", self.paths.root().to_path_buf()),
                ("Log folder", self.paths.logs_dir()),
                ("Backup folder", self.game().backup_root.clone()),
            ];
            for (i, (label, path)) in rows.iter().enumerate() {
                if i > 0 {
                    widgets::divider(ui);
                }
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(*label).strong().color(p.text));
                        ui.label(
                            RichText::new(path.display().to_string())
                                .monospace()
                                .size(12.5)
                                .color(p.text_dim),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "Open", Some(Icon::Folder), Kind::Secondary, true).clicked() {
                            open = Some(path.clone());
                        }
                    });
                });
            }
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
        if let Some(path) = open {
            if !path.exists() {
                let _ = std::fs::create_dir_all(&path);
            }
            if let Err(err) = open_in_file_manager(&path) {
                self.fail(format!("Could not open {}: {err}", path.display()));
            }
        }
    }
}
