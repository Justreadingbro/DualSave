use chrono::{DateTime, Local, Utc};
use eframe::egui::{self, Color32, RichText};

pub const ACCENT: Color32 = Color32::from_rgb(92, 141, 255);
pub const OK: Color32 = Color32::from_rgb(88, 200, 120);
pub const WARN: Color32 = Color32::from_rgb(240, 180, 60);
pub const BAD: Color32 = Color32::from_rgb(235, 90, 90);

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    if dark {
        visuals.panel_fill = Color32::from_rgb(20, 22, 27);
        visuals.window_fill = Color32::from_rgb(28, 31, 38);
        visuals.faint_bg_color = Color32::from_rgb(30, 33, 41);
        visuals.extreme_bg_color = Color32::from_rgb(14, 15, 19);
    }
    visuals.selection.bg_fill = ACCENT;
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
    });
}

pub fn card<R>(
    ui: &mut egui::Ui,
    width: Option<f32>,
    highlighted: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let stroke_color = if highlighted {
        ACCENT
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke.color
    };
    egui::Frame::none()
        .fill(ui.visuals().faint_bg_color)
        .stroke(egui::Stroke::new(
            if highlighted { 2.0_f32 } else { 1.0_f32 },
            stroke_color,
        ))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            match width {
                Some(w) => ui.set_width(w),
                None => ui.set_min_width(ui.available_width()),
            }
            add(ui)
        })
        .inner
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(RichText::new(text).small().strong().color(color));
}

pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(22.0).strong());
    ui.add_space(4.0);
}

pub fn fmt_time(time: Option<DateTime<Utc>>) -> String {
    match time {
        Some(t) => t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string(),
        None => "never".to_string(),
    }
}

pub fn fmt_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1_048_576.0 {
        format!("{:.1} MB", b / 1_048_576.0)
    } else if b >= 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
