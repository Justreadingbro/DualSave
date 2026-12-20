use super::icons::Icon;
use super::theme::{pal, Palette};
use eframe::egui::{
    self, emath::easing, epaint::Shadow, pos2, vec2, Align, Align2, Color32, CursorIcon, FontId,
    Layout, Mesh, Painter, Rect, Response, RichText, Rounding, Sense, Shape, Stroke, Ui,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

fn button_colors(
    p: &Palette,
    kind: Kind,
    t: f32,
    down: bool,
    enabled: bool,
) -> (Color32, Color32, Color32) {
    let (mut fill, mut stroke, mut fg) = match kind {
        Kind::Primary => {
            let base = lerp(p.accent, Color32::WHITE, 0.14 * t);
            let base = if down {
                lerp(base, Color32::BLACK, 0.14)
            } else {
                base
            };
            (base, lerp(base, Color32::WHITE, 0.1), p.accent_text)
        }
        Kind::Secondary => (
            lerp(p.surface_hi, p.border, t * 0.8),
            lerp(p.border, p.border_hi, t),
            p.text,
        ),
        Kind::Danger => (
            p.bad.gamma_multiply(0.1 + 0.8 * t),
            p.bad.gamma_multiply(0.45 + 0.55 * t),
            lerp(p.bad, Color32::WHITE, t),
        ),
        Kind::Ghost => (
            p.surface_hi.gamma_multiply(t),
            Color32::TRANSPARENT,
            lerp(p.text_dim, p.text, t),
        ),
    };
    if !enabled {
        fill = fill.gamma_multiply(0.45);
        stroke = stroke.gamma_multiply(0.45);
        fg = fg.gamma_multiply(0.45);
    }
    (fill, stroke, fg)
}

fn finish_button(
    ui: &Ui,
    resp: &Response,
    rect: Rect,
    enabled: bool,
    colors: (Color32, Color32, Color32),
    radius: f32,
) {
    let (fill, stroke, _) = colors;
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(radius), fill);
    painter.rect_stroke(rect, Rounding::same(radius), Stroke::new(1.0_f32, stroke));
    if resp.has_focus() && enabled {
        painter.rect_stroke(
            rect.expand(2.0),
            Rounding::same(radius + 2.0),
            Stroke::new(1.5_f32, pal(ui.ctx()).accent),
        );
    }
}

pub fn button(ui: &mut Ui, label: &str, icon: Option<Icon>, kind: Kind, enabled: bool) -> Response {
    let p = pal(ui.ctx());
    let font = FontId::proportional(13.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let icon_w = if icon.is_some() { 23.0 } else { 0.0 };
    let pad = 14.0;
    let size = vec2(pad * 2.0 + icon_w + galley.size().x, 34.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id, enabled && resp.hovered(), 0.12);
    let down = enabled && resp.is_pointer_button_down_on();
    let colors = button_colors(&p, kind, t, down, enabled);
    finish_button(ui, &resp, rect, enabled, colors, 8.0);
    let mut x = rect.left() + pad;
    if let Some(icon) = icon {
        icon.paint(ui.painter(), pos2(x + 8.0, rect.center().y), 16.0, colors.2);
        x += icon_w;
    }
    ui.painter().text(
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        colors.2,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, kind: Kind, enabled: bool) -> Response {
    let p = pal(ui.ctx());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), sense);
    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id, enabled && resp.hovered(), 0.12);
    let down = enabled && resp.is_pointer_button_down_on();
    let kind = if kind == Kind::Secondary {
        Kind::Ghost
    } else {
        kind
    };
    let colors = button_colors(&p, kind, t, down, enabled);
    finish_button(ui, &resp, rect, enabled, colors, 8.0);
    icon.paint(ui.painter(), rect.center(), 17.0, colors.2);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text(tip)
}

pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let p = pal(ui.ctx());
    let (rect, mut resp) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.16);
    let t = easing::cubic_out(t);
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let track = lerp(lerp(p.border, p.border_hi, hover), p.accent, t);
    ui.painter().rect_filled(rect, Rounding::same(12.0), track);
    let knob_x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    ui.painter()
        .circle_filled(pos2(knob_x, rect.center().y), 9.0, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_uppercase(), font.clone(), color);
    let size = vec2(galley.size().x + 16.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(10.0), color.gamma_multiply(0.16));
    ui.painter().rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0_f32, color.gamma_multiply(0.35)),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text.to_uppercase(),
        font,
        color,
    );
    resp
}

pub fn status_dot(ui: &mut Ui, color: Color32, pulse: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    if pulse {
        let time = ui.input(|i| i.time) as f32;
        let ph = (time * 1.4).fract();
        ui.painter().circle_filled(
            rect.center(),
            4.0 + ph * 5.0,
            color.gamma_multiply((1.0 - ph) * 0.35),
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

pub fn icon_label(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size + 4.0, size + 4.0), Sense::hover());
    icon.paint(ui.painter(), rect.center(), size, color);
    resp
}

pub fn avatar(ui: &mut Ui, name: &str, size: f32, active: bool) -> Response {
    let p = pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let hue = super::name_hue(name);
    let top: Color32 =
        egui::ecolor::Hsva::new(hue, 0.55, if p.dark { 0.78 } else { 0.8 }, 1.0).into();
    let bottom: Color32 = egui::ecolor::Hsva::new((hue + 0.08).fract(), 0.7, 0.5, 1.0).into();
    let r = size / 2.0;
    ui.painter().circle_filled(rect.center(), r, bottom);
    ui.painter().circle_filled(
        rect.center() - vec2(0.0, size * 0.04),
        r * 0.92,
        top.gamma_multiply(0.85),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        super::initials(name),
        FontId::proportional(size * 0.38),
        Color32::WHITE,
    );
    if active {
        ui.painter()
            .circle_stroke(rect.center(), r + 2.5, Stroke::new(2.0_f32, p.ok));
    }
    resp
}

pub fn paint_card(
    painter: &Painter,
    p: &Palette,
    rect: Rect,
    hover_t: f32,
    active: bool,
    tint: Option<Color32>,
) {
    let rounding = Rounding::same(12.0);
    if hover_t > 0.01 {
        painter.add(
            Shadow {
                offset: vec2(0.0, 6.0),
                blur: 18.0,
                spread: 0.0,
                color: Color32::from_black_alpha((70.0 * hover_t) as u8),
            }
            .as_shape(rect, rounding),
        );
    }
    let mut fill = lerp(p.surface, p.surface_hi, hover_t * 0.45);
    if let Some(tint) = tint {
        fill = lerp(fill, tint, 0.07);
    }
    painter.rect_filled(rect, rounding, fill);
    let stroke = if active {
        p.accent
    } else {
        lerp(p.border, p.border_hi, hover_t)
    };
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, stroke),
    );
}

pub fn panel<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui.ctx());
    egui::Frame::none()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(12.0))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section_title(ui: &mut Ui, text: &str) {
    let p = pal(ui.ctx());
    ui.add_space(4.0);
    ui.label(
        RichText::new(text.to_uppercase())
            .size(11.5)
            .strong()
            .color(p.text_faint),
    );
    ui.add_space(2.0);
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    let p = pal(ui.ctx());
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(RichText::new(title).size(28.0).strong().color(p.text));
    ui.label(RichText::new(subtitle).size(13.5).color(p.text_dim));
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.add_space(12.0);
}

pub fn toolbar(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        add(ui);
    });
    ui.add_space(10.0);
}

pub fn divider(ui: &mut Ui) {
    let p = pal(ui.ctx());
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::ZERO, p.border);
    ui.add_space(6.0);
}

pub fn callout(
    ui: &mut Ui,
    color: Color32,
    icon: Icon,
    title: &str,
    body: &str,
    actions: impl FnOnce(&mut Ui),
) {
    let p = pal(ui.ctx());
    egui::Frame::none()
        .fill(color.gamma_multiply(if p.dark { 0.09 } else { 0.1 }))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.4)))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                icon_label(ui, icon, 20.0, color);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(RichText::new(title).strong().color(p.text));
                    if !body.is_empty() {
                        ui.label(RichText::new(body).size(13.5).color(p.text_dim));
                    }
                    ui.horizontal_wrapped(actions);
                });
            });
        });
    ui.add_space(10.0);
}

pub fn empty_state(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    body: &str,
    actions: impl FnOnce(&mut Ui),
) {
    let p = pal(ui.ctx());
    panel(ui, |ui| {
        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            ui.add_space(6.0);
            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 32.0, p.surface_hi);
            ui.painter()
                .circle_stroke(rect.center(), 32.0, Stroke::new(1.0_f32, p.border));
            icon.paint(ui.painter(), rect.center(), 28.0, p.accent);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new(title).size(18.0).strong().color(p.text));
                ui.label(RichText::new(body).color(p.text_dim));
                ui.add_space(6.0);
                ui.horizontal_wrapped(actions);
            });
        });
        ui.add_space(10.0);
    });
}

pub fn setting_row(ui: &mut Ui, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    let p = pal(ui.ctx());
    let avail = ui.available_width();
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2((avail * 0.6).max(220.0), 10.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).strong().color(p.text));
                if !desc.is_empty() {
                    ui.label(RichText::new(desc).size(13.0).color(p.text_dim));
                }
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

pub fn text_input(ui: &mut Ui, text: &mut String, hint: &str, limit: usize) -> Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .char_limit(limit)
            .margin(vec2(10.0, 8.0))
            .desired_width(f32::INFINITY),
    )
}

pub fn nav_item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    compact: bool,
    badge: Option<usize>,
) -> Response {
    let p = pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let sel = easing::cubic_out(
        ui.ctx()
            .animate_bool_with_time(resp.id.with("s"), selected, 0.2),
    );
    let hov = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let bg = p
        .surface_hi
        .gamma_multiply((0.55 * sel + 0.45 * hov).min(1.0));
    ui.painter().rect_filled(rect, Rounding::same(9.0), bg);
    if sel > 0.01 {
        let h = 20.0 * sel;
        let bar = Rect::from_center_size(pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, h));
        ui.painter().rect_filled(bar, Rounding::same(2.0), p.accent);
    }
    let icon_color = lerp(p.text_dim, p.accent, sel);
    let icon_x = if compact {
        rect.center().x
    } else {
        rect.left() + 24.0
    };
    icon.paint(
        ui.painter(),
        pos2(icon_x, rect.center().y),
        19.0,
        icon_color,
    );
    if !compact {
        ui.painter().text(
            pos2(rect.left() + 46.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(14.5),
            lerp(p.text_dim, p.text, sel.max(hov)),
        );
    }
    if let Some(n) = badge.filter(|n| *n > 0) {
        let text = n.to_string();
        let center = if compact {
            pos2(rect.right() - 8.0, rect.top() + 9.0)
        } else {
            pos2(rect.right() - 18.0, rect.center().y)
        };
        let r = Rect::from_center_size(center, vec2(18.0 + (text.len() as f32 - 1.0) * 6.0, 17.0));
        ui.painter()
            .rect_filled(r, Rounding::same(9.0), p.accent.gamma_multiply(0.22));
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(11.0),
            p.accent,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if compact {
        resp.on_hover_text(label)
    } else {
        resp
    }
}

pub fn indeterminate_bar(painter: &Painter, rect: Rect, time: f64, color: Color32) {
    painter.rect_filled(rect, Rounding::ZERO, color.gamma_multiply(0.12));
    let cycle = (time * 0.8).fract() as f32;
    let e = easing::cubic_in_out(cycle);
    let seg = rect.width() * 0.32;
    let x = egui::lerp((rect.left() - seg)..=rect.right(), e);
    let bar = Rect::from_min_max(
        pos2(x.max(rect.left()), rect.top()),
        pos2((x + seg).min(rect.right()), rect.bottom()),
    );
    if bar.width() > 0.0 {
        painter.rect_filled(bar, Rounding::ZERO, color);
    }
}

pub fn paint_artwork(painter: &Painter, p: &Palette, rect: Rect, round: f32) {
    let painter = painter.with_clip_rect(rect);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), Color32::from_rgb(14, 20, 42));
    mesh.colored_vertex(rect.right_top(), Color32::from_rgb(38, 52, 122));
    mesh.colored_vertex(rect.right_bottom(), Color32::from_rgb(96, 52, 58));
    mesh.colored_vertex(rect.left_bottom(), Color32::from_rgb(12, 14, 26));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));

    let w = rect.width();
    let h = rect.height();
    let skew = h * 0.55;
    for (start, width, color) in [
        (0.58, 0.16, p.accent.gamma_multiply(0.22)),
        (0.76, 0.07, p.orange.gamma_multiply(0.30)),
        (0.86, 0.14, p.accent.gamma_multiply(0.14)),
    ] {
        let x0 = rect.left() + w * start;
        let x1 = x0 + w * width;
        painter.add(Shape::convex_polygon(
            vec![
                pos2(x0 + skew, rect.top()),
                pos2(x1 + skew, rect.top()),
                pos2(x1, rect.bottom()),
                pos2(x0, rect.bottom()),
            ],
            color,
            Stroke::NONE,
        ));
    }
    painter.text(
        pos2(rect.right() - w * 0.06, rect.center().y + h * 0.05),
        Align2::RIGHT_CENTER,
        "V",
        FontId::proportional(h * 1.15),
        Color32::from_white_alpha(20),
    );
    let mut fade = Mesh::default();
    fade.colored_vertex(rect.left_top(), Color32::from_black_alpha(190));
    fade.colored_vertex(
        pos2(rect.left() + w * 0.7, rect.top()),
        Color32::from_black_alpha(0),
    );
    fade.colored_vertex(
        pos2(rect.left() + w * 0.7, rect.bottom()),
        Color32::from_black_alpha(0),
    );
    fade.colored_vertex(rect.left_bottom(), Color32::from_black_alpha(190));
    fade.add_triangle(0, 1, 2);
    fade.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(fade));
    painter.rect_stroke(
        rect.expand(round / 2.0),
        Rounding::same(round + round / 2.0),
        Stroke::new(round, p.bg),
    );
}

pub fn columns_for(avail: f32, min_w: f32, gap: f32) -> (usize, f32) {
    let cols = (((avail + gap) / (min_w + gap)).floor() as usize).max(1);
    let w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
    (cols, w.floor())
}

#[cfg(test)]
mod tests {
    use super::columns_for;

    #[test]
    fn column_math_fills_width() {
        let (cols, w) = columns_for(1000.0, 300.0, 14.0);
        assert_eq!(cols, 3);
        assert!((w * 3.0 + 28.0) <= 1000.0);
        assert_eq!(columns_for(200.0, 300.0, 14.0).0, 1);
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    use crate::ui::{apply_theme, Icon};

    const ICONS: [Icon; 23] = [
        Icon::Dashboard,
        Icon::Library,
        Icon::Profiles,
        Icon::Clock,
        Icon::Settings,
        Icon::About,
        Icon::Plus,
        Icon::Import,
        Icon::Export,
        Icon::Trash,
        Icon::Switch,
        Icon::Play,
        Icon::Check,
        Icon::Close,
        Icon::Edit,
        Icon::Refresh,
        Icon::Folder,
        Icon::Warning,
        Icon::Save,
        Icon::Shield,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::Link,
    ];

    #[test]
    fn widgets_render_headless_in_both_themes() {
        for dark in [true, false] {
            let ctx = egui::Context::default();
            apply_theme(&ctx, dark);
            let mut on = true;
            for frame in 0..3 {
                let input = egui::RawInput {
                    time: Some(f64::from(frame) * 0.1),
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0))),
                    ..Default::default()
                };
                let output = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        for kind in [Kind::Primary, Kind::Secondary, Kind::Danger, Kind::Ghost] {
                            button(ui, "Label", Some(Icon::Play), kind, true);
                            button(ui, "Disabled", None, kind, false);
                            icon_button(ui, Icon::Trash, "tip", kind, true);
                        }
                        toggle(ui, &mut on);
                        chip(ui, "Active", pal(ui.ctx()).ok);
                        avatar(ui, "Alpha Beta", 40.0, true);
                        status_dot(ui, pal(ui.ctx()).ok, true);
                        nav_item(ui, Icon::Profiles, "Profiles", true, false, Some(12));
                        nav_item(ui, Icon::Clock, "Backups", false, true, Some(3));
                        for icon in ICONS {
                            icon_label(ui, icon, 18.0, pal(ui.ctx()).text);
                        }
                        let (rect, _) = ui.allocate_exact_size(vec2(500.0, 200.0), Sense::hover());
                        paint_artwork(ui.painter(), &pal(ui.ctx()), rect, 14.0);
                        callout(
                            ui,
                            pal(ui.ctx()).warn,
                            Icon::Warning,
                            "Title",
                            "Body",
                            |_| {},
                        );
                        empty_state(ui, Icon::Profiles, "Empty", "Body text", |_| {});
                        setting_row(ui, "Title", "Description", |ui| {
                            toggle(ui, &mut on);
                        });
                        page_header(ui, "Header", "Sub");
                    });
                });
                assert!(!output.shapes.is_empty());
            }
        }
    }
}
