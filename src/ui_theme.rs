use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Pos2, Rect, Stroke, Vec2};

// Palette sampled directly from the live Elgato Stream Deck desktop app.
pub const BG_CANVAS: Color32 = Color32::from_rgb(45, 45, 45); // #2D2D2D
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(34, 34, 34); // #222222
pub const BG_HEADER: Color32 = Color32::from_rgb(38, 38, 38); // #262626
pub const BG_PANEL: Color32 = Color32::from_rgb(34, 34, 34); // #222222
pub const BG_CARD: Color32 = Color32::from_rgb(41, 41, 41); // #292929
pub const BG_CONTROL: Color32 = Color32::from_rgb(59, 59, 59); // #3B3B3B (inputs & dropdowns)
pub const BG_CONTROL_HOVER: Color32 = Color32::from_rgb(71, 71, 71); // #474747
pub const BG_CONTROL_ACTIVE: Color32 = Color32::from_rgb(82, 82, 82); // #525252
pub const BG_STATUS_BAR: Color32 = Color32::from_rgb(28, 28, 28); // #1C1C1C

pub const BORDER_HAIRLINE: Color32 = Color32::from_rgb(58, 58, 58); // #3A3A3A
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(78, 78, 78); // #4E4E4E
pub const BORDER_HOVER: Color32 = Color32::from_rgb(102, 102, 102); // #666666

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(240, 240, 240); // #F0F0F0
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(190, 190, 190); // #BEBEBE
pub const TEXT_MUTED: Color32 = Color32::from_rgb(154, 154, 154); // #9A9A9A (>=4.5:1 on #2D2D2D)

pub const ACCENT: Color32 = Color32::from_rgb(47, 139, 255); // #2F8BFF
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(33, 56, 86); // tinted navy fill

pub const SUCCESS: Color32 = Color32::from_rgb(63, 194, 125);
pub const WARNING: Color32 = Color32::from_rgb(229, 169, 60);
pub const ERROR: Color32 = Color32::from_rgb(232, 93, 102);
pub const ERROR_BG: Color32 = Color32::from_rgb(58, 34, 38);
pub const ERROR_BORDER: Color32 = Color32::from_rgb(138, 62, 70);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavIcon {
    Deck,
    Icons,
    Wallpaper,
    Profiles,
    Settings,
}

pub fn apply_theme(ctx: &egui::Context) {
    load_native_fonts(ctx);

    // Force egui 0.31 Dark theme so Windows Light Mode never turns dropdowns/inputs white.
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| {
        o.theme_preference = egui::ThemePreference::Dark;
    });

    let mut style = egui::Style::default();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.combo_height = 280.0;
    style.spacing.window_margin = egui::Margin::same(16);

    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_CANVAS;
    visuals.faint_bg_color = BG_CARD;
    visuals.extreme_bg_color = BG_CONTROL;
    visuals.code_bg_color = BG_CONTROL;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.hyperlink_color = ACCENT;
    visuals.text_cursor.stroke = Stroke::new(1.5_f32, ACCENT);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_HAIRLINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = BG_CONTROL;
    visuals.widgets.inactive.weak_bg_fill = BG_CONTROL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_CONTROL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = BG_CONTROL_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_CONTROL_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);

    visuals.widgets.active.bg_fill = BG_CONTROL_ACTIVE;
    visuals.widgets.active.weak_bg_fill = BG_CONTROL_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);

    visuals.widgets.open.bg_fill = BG_CONTROL_ACTIVE;
    visuals.widgets.open.weak_bg_fill = BG_CONTROL_ACTIVE;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(6);

    visuals.window_corner_radius = egui::CornerRadius::same(8);
    visuals.menu_corner_radius = egui::CornerRadius::same(6);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_CONTROL);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(130),
    };

    style.visuals = visuals;
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style(style);
}

fn load_native_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe".into(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe".into());
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf") {
        fonts
            .font_data
            .insert("segoe_bold".into(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Name("Bold".into()))
            .or_default()
            .push("segoe_bold".into());
    }
    ctx.set_fonts(fonts);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(16))
}

/// Elgato Stream Deck-style dark search input with painted magnifying glass and clear button.
pub fn search_box(ui: &mut egui::Ui, text: &mut String, hint: &str) -> egui::Response {
    egui::Frame::new()
        .fill(BG_CONTROL)
        .stroke(Stroke::new(1.0_f32, BORDER_CONTROL))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                let c = Pos2::new(icon_r.min.x + 5.0, icon_r.min.y + 5.0);
                let s = Stroke::new(1.3_f32, TEXT_MUTED);
                ui.painter().circle_stroke(c, 4.0, s);
                ui.painter()
                    .line_segment([c + Vec2::new(2.9, 2.9), c + Vec2::new(6.2, 6.2)], s);

                let clear_w = if text.is_empty() { 0.0 } else { 24.0 };
                let input_w = (ui.available_width() - clear_w).max(60.0);
                let resp = ui.add_sized(
                    [input_w, 18.0],
                    egui::TextEdit::singleline(text)
                        .frame(false)
                        .hint_text(egui::RichText::new(hint).color(TEXT_MUTED)),
                );
                if !text.is_empty() {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("×").size(13.0).color(TEXT_SECONDARY))
                                .frame(false),
                        )
                        .clicked()
                    {
                        text.clear();
                    }
                }
                resp
            })
            .inner
        })
        .inner
}

pub fn draw_brand_mark(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 7.0, BG_CONTROL);
    painter.rect_stroke(
        rect,
        7.0,
        Stroke::new(1.0_f32, BORDER_HOVER),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(5.5);
    let cols = 3;
    let rows = 2;
    let gap = 2.5;
    let cell_w = (inner.width() - gap * (cols as f32 - 1.0)) / cols as f32;
    let cell_h = (inner.height() - gap * (rows as f32 - 1.0)) / rows as f32;
    for r in 0..rows {
        for c in 0..cols {
            let min = Pos2::new(
                inner.min.x + c as f32 * (cell_w + gap),
                inner.min.y + r as f32 * (cell_h + gap),
            );
            let fill = if c == 2 {
                ACCENT
            } else {
                Color32::from_rgb(175, 175, 175)
            };
            painter.rect_filled(
                Rect::from_min_size(min, Vec2::new(cell_w, cell_h)),
                1.5,
                fill,
            );
        }
    }
}

pub fn draw_nav_icon(painter: &egui::Painter, rect: Rect, icon: NavIcon, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    let r = rect.shrink(1.0);
    match icon {
        NavIcon::Deck => {
            let gap = 2.5;
            let cw = (r.width() - gap) / 2.0;
            let ch = (r.height() - gap) / 2.0;
            for gy in 0..2 {
                for gx in 0..2 {
                    let cell = Rect::from_min_size(
                        Pos2::new(r.min.x + gx as f32 * (cw + gap), r.min.y + gy as f32 * (ch + gap)),
                        Vec2::new(cw, ch),
                    );
                    painter.rect_stroke(cell, 1.5, s, egui::StrokeKind::Inside);
                }
            }
        }
        NavIcon::Icons => {
            let c = r.center();
            let rad = r.width() * 0.22;
            painter.circle_stroke(Pos2::new(r.min.x + rad + 1.0, r.min.y + rad + 1.0), rad, s);
            painter.circle_filled(Pos2::new(r.max.x - rad - 1.0, r.min.y + rad + 1.0), rad, color);
            painter.rect_stroke(
                Rect::from_min_size(Pos2::new(r.min.x + 1.0, c.y + 1.5), Vec2::splat(rad * 2.0)),
                1.5,
                s,
                egui::StrokeKind::Inside,
            );
            painter.circle_stroke(Pos2::new(r.max.x - rad - 1.0, r.max.y - rad - 1.0), rad, s);
        }
        NavIcon::Wallpaper => {
            painter.rect_stroke(r, 2.0, s, egui::StrokeKind::Inside);
            let p1 = Pos2::new(r.min.x + 1.5, r.max.y - 2.5);
            let p2 = Pos2::new(r.min.x + r.width() * 0.38, r.min.y + r.height() * 0.48);
            let p3 = Pos2::new(r.min.x + r.width() * 0.62, r.max.y - 4.0);
            let p4 = Pos2::new(r.min.x + r.width() * 0.78, r.min.y + r.height() * 0.56);
            let p5 = Pos2::new(r.max.x - 1.5, r.max.y - 2.5);
            painter.line_segment([p1, p2], s);
            painter.line_segment([p2, p3], s);
            painter.line_segment([p3, p4], s);
            painter.line_segment([p4, p5], s);
            painter.circle_filled(Pos2::new(r.min.x + r.width() * 0.7, r.min.y + r.height() * 0.3), 1.3, color);
        }
        NavIcon::Profiles => {
            let top = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.min.y + r.height() * 0.42));
            let b1 = Pos2::new(r.min.x, r.min.y + r.height() * 0.65);
            let b2 = Pos2::new(r.max.x, r.min.y + r.height() * 0.65);
            let c1 = Pos2::new(r.min.x, r.max.y - 1.0);
            let c2 = Pos2::new(r.max.x, r.max.y - 1.0);
            painter.rect_stroke(top, 1.5, s, egui::StrokeKind::Inside);
            painter.line_segment([b1, b2], s);
            painter.line_segment([c1, c2], s);
        }
        NavIcon::Settings => {
            let center = r.center();
            painter.circle_stroke(center, r.width() * 0.22, s);
            painter.circle_stroke(center, r.width() * 0.42, Stroke::new(1.2_f32, color));
            for i in 0..4 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_2;
                let dir = Vec2::new(ang.cos(), ang.sin());
                painter.line_segment(
                    [center + dir * (r.width() * 0.38), center + dir * (r.width() * 0.54)],
                    Stroke::new(1.8_f32, color),
                );
            }
        }
    }
}

pub fn draw_alert_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let center = rect.center();
    let r = rect.width().min(rect.height()) * 0.44;
    painter.circle_stroke(center, r, Stroke::new(1.5_f32, color));
    painter.line_segment(
        [Pos2::new(center.x, center.y - r * 0.48), Pos2::new(center.x, center.y + r * 0.1)],
        Stroke::new(1.6_f32, color),
    );
    painter.circle_filled(Pos2::new(center.x, center.y + r * 0.42), 1.1, color);
}

pub fn primary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(text).color(Color32::WHITE))
        .fill(ACCENT)
        .stroke(Stroke::new(1.0_f32, ACCENT))
        .corner_radius(egui::CornerRadius::same(6))
}
