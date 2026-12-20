use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface_hi: Color32,
    pub border: Color32,
    pub border_hi: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub orange: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: Color32::from_rgb(13, 15, 20),
            sidebar: Color32::from_rgb(10, 12, 16),
            surface: Color32::from_rgb(21, 24, 33),
            surface_hi: Color32::from_rgb(29, 33, 45),
            border: Color32::from_rgb(38, 43, 58),
            border_hi: Color32::from_rgb(58, 66, 90),
            text: Color32::from_rgb(232, 235, 243),
            text_dim: Color32::from_rgb(155, 164, 184),
            text_faint: Color32::from_rgb(98, 107, 128),
            accent: Color32::from_rgb(88, 130, 255),
            accent_text: Color32::WHITE,
            ok: Color32::from_rgb(72, 206, 140),
            warn: Color32::from_rgb(245, 176, 65),
            bad: Color32::from_rgb(240, 90, 100),
            orange: Color32::from_rgb(255, 150, 60),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(242, 244, 249),
            sidebar: Color32::from_rgb(250, 251, 253),
            surface: Color32::from_rgb(255, 255, 255),
            surface_hi: Color32::from_rgb(237, 240, 247),
            border: Color32::from_rgb(220, 225, 236),
            border_hi: Color32::from_rgb(190, 198, 216),
            text: Color32::from_rgb(24, 28, 40),
            text_dim: Color32::from_rgb(92, 101, 122),
            text_faint: Color32::from_rgb(140, 148, 168),
            accent: Color32::from_rgb(58, 104, 240),
            accent_text: Color32::WHITE,
            ok: Color32::from_rgb(28, 150, 96),
            warn: Color32::from_rgb(196, 124, 10),
            bad: Color32::from_rgb(214, 56, 70),
            orange: Color32::from_rgb(226, 112, 24),
        }
    }
}

fn palette_id() -> egui::Id {
    egui::Id::new("dualsave_palette")
}

pub fn pal(ctx: &egui::Context) -> Palette {
    ctx.data(|d| d.get_temp::<Palette>(palette_id()))
        .unwrap_or_else(Palette::dark)
}

pub fn install_fonts(ctx: &egui::Context) {
    let Ok(windir) = std::env::var("WINDIR") else {
        return;
    };
    let fonts_dir = std::path::Path::new(&windir).join("Fonts");
    let mut defs = FontDefinitions::default();
    let mut added = false;
    for (key, file, front) in [
        ("segoe-ui", "segoeui.ttf", true),
        ("segoe-symbols", "seguisym.ttf", false),
    ] {
        match std::fs::read(fonts_dir.join(file)) {
            Ok(bytes) => {
                defs.font_data
                    .insert(key.to_string(), FontData::from_owned(bytes));
                let list = defs.families.entry(FontFamily::Proportional).or_default();
                if front {
                    list.insert(0, key.to_string());
                } else {
                    list.push(key.to_string());
                }
                added = true;
            }
            Err(err) => tracing::debug!("font {file} not loaded: {err}"),
        }
    }
    if added {
        ctx.set_fonts(defs);
    }
}

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    let p = if dark {
        Palette::dark()
    } else {
        Palette::light()
    };
    ctx.data_mut(|d| d.insert_temp(palette_id(), p));

    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.faint_bg_color = p.surface;
    v.extreme_bg_color = if dark { p.sidebar } else { p.surface_hi };
    v.code_bg_color = p.surface_hi;
    v.window_stroke = egui::Stroke::new(1.0_f32, p.border_hi);
    v.window_rounding = egui::Rounding::same(12.0);
    v.menu_rounding = egui::Rounding::same(8.0);
    v.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if dark { 150 } else { 50 }),
    };
    v.window_shadow = v.popup_shadow;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    v.text_cursor.stroke = egui::Stroke::new(2.0_f32, p.accent);
    v.slider_trailing_fill = true;

    let r = egui::Rounding::same(7.0);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    w.noninteractive.rounding = r;
    w.inactive.bg_fill = p.surface_hi;
    w.inactive.weak_bg_fill = p.surface_hi;
    w.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    w.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    w.inactive.rounding = r;
    w.hovered.bg_fill = p.surface_hi;
    w.hovered.weak_bg_fill = p.surface_hi;
    w.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.border_hi);
    w.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    w.hovered.rounding = r;
    w.active.bg_fill = p.accent;
    w.active.weak_bg_fill = p.surface_hi;
    w.active.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    w.active.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    w.active.rounding = r;
    w.open.bg_fill = p.surface_hi;
    w.open.weak_bg_fill = p.surface_hi;
    w.open.bg_stroke = egui::Stroke::new(1.0_f32, p.border_hi);
    w.open.rounding = r;
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.combo_width = 140.0;
        s.interaction.tooltip_delay = 0.35;
        s.animation_time = 0.14;
        let text_styles = [
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Heading, FontId::proportional(26.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ];
        for (style, font) in text_styles {
            s.text_styles.insert(style, font);
        }
    });
}
