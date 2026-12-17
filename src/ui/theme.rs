//! Colours, fonts and the small widgets the window is built from (dark, with Plex yellow).
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2};

pub const ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

pub const BG: Color32 = Color32::from_rgb(18, 20, 23);
pub const TITLE_BAR: Color32 = Color32::from_rgb(11, 12, 14);
pub const SIDE: Color32 = Color32::from_rgb(22, 25, 29);
pub const PANEL: Color32 = Color32::from_rgb(26, 29, 33);
pub const RAISED: Color32 = Color32::from_rgb(35, 39, 45);
pub const FIELD: Color32 = Color32::from_rgb(30, 34, 38);
pub const BORDER: Color32 = Color32::from_rgb(46, 51, 58);
pub const TEXT: Color32 = Color32::from_rgb(232, 234, 237);
pub const SOFT: Color32 = Color32::from_rgb(196, 201, 208);
pub const MUTED: Color32 = Color32::from_rgb(154, 161, 171);
pub const ACCENT: Color32 = Color32::from_rgb(229, 160, 13);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(242, 181, 51);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(42, 36, 16);
pub const ON_ACCENT: Color32 = Color32::from_rgb(18, 20, 23);
pub const OK_BG: Color32 = Color32::from_rgb(23, 58, 37);
pub const OK: Color32 = Color32::from_rgb(110, 219, 149);
pub const INFO_BG: Color32 = Color32::from_rgb(22, 48, 74);
pub const INFO: Color32 = Color32::from_rgb(127, 184, 240);
pub const WARN_BG: Color32 = Color32::from_rgb(58, 46, 16);
pub const WARN: Color32 = Color32::from_rgb(242, 181, 51);
pub const BAD: Color32 = Color32::from_rgb(255, 128, 118);

pub fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let f = std::path::Path::new(&dir).join("Fonts");
    let mut bold_family = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Ok(b) = std::fs::read(f.join("segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(b));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".into());
        bold_family.insert(0, "segoe".into());
    }
    if let Ok(b) = std::fs::read(f.join("seguisb.ttf")).or_else(|_| std::fs::read(f.join("segoeuib.ttf"))) {
        fonts.font_data.insert("segoe-bold".into(), egui::FontData::from_owned(b));
        bold_family.insert(0, "segoe-bold".into());
    }
    // symbols (✓ ✕ ▶ …) from Segoe UI Symbol when there
    if let Ok(b) = std::fs::read(f.join("seguisym.ttf")) {
        fonts.font_data.insert("symbols".into(), egui::FontData::from_owned(b));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().push("symbols".into());
        bold_family.push("symbols".into());
    }
    fonts.families.insert(egui::FontFamily::Name("bold".into()), bold_family);
    super::fonts::set_base(fonts.clone());
    super::fonts::start();
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_rounding = Rounding::same(12.0);
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = PANEL;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.linear_multiply(0.6);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.rounding = Rounding::same(8.0);
    }
    v.widgets.inactive.bg_fill = RAISED;
    v.widgets.inactive.weak_bg_fill = RAISED;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.hovered.bg_fill = Color32::from_rgb(45, 50, 57);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(45, 50, 57);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(70, 76, 86));
    v.widgets.active.bg_fill = Color32::from_rgb(52, 58, 66);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(52, 58, 66);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(12.0));
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(14.0, 7.0);
        s.spacing.interact_size.y = 32.0;
        s.interaction.selectable_labels = false;
    });
}

pub fn primary(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(bold(14.0)).color(ON_ACCENT))
            .fill(ACCENT)
            .stroke(Stroke::NONE)
            .rounding(8.0)
            .min_size(vec2(0.0, 36.0)),
    )
}

/// A primary button that can be greyed out (without a child Ui, so it can wrap in a row)
pub fn primary_if(ui: &mut Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).font(bold(14.0)).color(ON_ACCENT)).fill(ACCENT).stroke(Stroke::NONE).rounding(8.0).min_size(vec2(0.0, 36.0)),
    )
}

/// A secondary button that can be greyed out (without a child Ui, so it can wrap in a row)
pub fn secondary_if(ui: &mut Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).color(TEXT)).fill(RAISED).stroke(Stroke::new(1.0_f32, BORDER)).rounding(8.0).min_size(vec2(0.0, 36.0)),
    )
}

pub fn secondary(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(TEXT))
            .fill(RAISED)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(8.0)
            .min_size(vec2(0.0, 36.0)),
    )
}

pub fn small_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(TEXT))
            .fill(RAISED)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(8.0)
            .min_size(vec2(0.0, 30.0)),
    )
}

/// Coloured pill, e.g. "Uploaded"
pub fn pill(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), bold(11.5), fg);
    let size = galley.size() + vec2(16.0, 6.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(size.y / 2.0), bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
}

pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> egui::Response {
    let (bg, fg, stroke) = if selected { (TEXT, BG, Stroke::NONE) } else { (FIELD, SOFT, Stroke::new(1.0_f32, BORDER)) };
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(fg).strong())
            .fill(bg)
            .stroke(stroke)
            .rounding(999.0)
            .min_size(vec2(0.0, 28.0)),
    )
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::none().fill(PANEL).stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))).rounding(12.0).inner_margin(18.0)
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(24.0)).color(TEXT));
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(16.0)).color(TEXT));
}

pub fn caps(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).font(bold(11.5)).color(MUTED));
}

pub fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(13.0).color(MUTED));
}

/// A labelled field: small grey label above the widget
pub fn field<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(label).size(12.0).color(MUTED));
        add(ui)
    })
    .inner
}

pub fn text_field(ui: &mut Ui, value: &mut String, hint: &str, password: bool, width: f32) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(RichText::new(hint).color(Color32::from_rgb(110, 116, 125)))
            .password(password)
            .desired_width(width)
            .margin(vec2(10.0, 8.0)),
    )
}

/// On/off switch like the mock-up's checkboxes, with a label to the right
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    let resp = ui
        .horizontal(|ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
            let p = ui.painter();
            if *on {
                p.rect_filled(rect, Rounding::same(11.0), ACCENT);
                p.circle_filled(pos2(rect.right() - 11.0, rect.center().y), 7.0, ON_ACCENT);
            } else {
                p.rect(rect, Rounding::same(11.0), FIELD, Stroke::new(1.0_f32, Color32::from_rgb(90, 96, 106)));
                p.circle_filled(pos2(rect.left() + 11.0, rect.center().y), 7.0, MUTED);
            }
            let l = ui.add(egui::Label::new(RichText::new(label).color(SOFT)).sense(Sense::click()));
            resp.union(l)
        })
        .inner;
    let mut resp = resp;
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

/// A tick box drawn to match the rest of the app
pub fn check(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    let mut resp = ui
        .horizontal(|ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
            let p = ui.painter();
            if *on {
                p.rect_filled(rect, Rounding::same(4.0), ACCENT);
                let c = rect.center();
                let st = Stroke::new(2.0_f32, ON_ACCENT);
                p.line_segment([pos2(c.x - 4.5, c.y + 0.5), pos2(c.x - 1.5, c.y + 3.5)], st);
                p.line_segment([pos2(c.x - 1.5, c.y + 3.5), pos2(c.x + 4.5, c.y - 3.5)], st);
            } else {
                let edge = if resp.hovered() { ACCENT } else { Color32::from_rgb(90, 96, 106) };
                p.rect(rect, Rounding::same(4.0), FIELD, Stroke::new(1.0_f32, edge));
            }
            let l = ui.add(egui::Label::new(RichText::new(label).color(SOFT)).sense(Sense::click()));
            resp.union(l)
        })
        .inner;
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

/// Hatched placeholder for an episode without a card
pub fn placeholder(ui: &mut Ui, rect: Rect, text: &str) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, Rounding::ZERO, FIELD);
    let step = 14.0;
    let mut x = rect.left() - rect.height();
    while x < rect.right() {
        p.line_segment(
            [pos2(x, rect.bottom()), pos2(x + rect.height(), rect.top())],
            Stroke::new(6.0_f32, PANEL),
        );
        x += step;
    }
    p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), MUTED);
}

/// Simple line icons drawn with the painter (no icon font needed)
#[derive(Clone, Copy)]
pub enum Icon {
    Library,
    Styles,
    Settings,
    About,
    Bolt,
}

pub fn icon(ui: &Ui, rect: Rect, which: Icon, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.8_f32, color);
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    match which {
        Icon::Library => {
            let screen = Rect::from_center_size(c - vec2(0.0, r * 0.15), vec2(r * 1.8, r * 1.3));
            p.rect_stroke(screen, Rounding::same(2.0), s);
            p.line_segment([pos2(c.x - r * 0.5, c.y + r * 0.85), pos2(c.x + r * 0.5, c.y + r * 0.85)], s);
        }
        Icon::Styles => {
            let q = r * 0.42;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                p.rect_stroke(Rect::from_center_size(c + vec2(dx * q * 1.15, dy * q * 1.15), Vec2::splat(q * 1.6)), Rounding::same(1.0), s);
            }
        }
        Icon::Settings => {
            p.circle_stroke(c, r * 0.38, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * r * 0.62, c + d * r * 0.95], s);
            }
        }
        Icon::About => {
            p.circle_stroke(c, r * 0.9, s);
            p.line_segment([pos2(c.x, c.y - r * 0.05), pos2(c.x, c.y + r * 0.5)], s);
            p.circle_filled(pos2(c.x, c.y - r * 0.4), 1.6, color);
        }
        Icon::Bolt => {
            let pts = vec![
                pos2(c.x + r * 0.35, c.y - r),
                pos2(c.x - r * 0.45, c.y + r * 0.1),
                pos2(c.x + r * 0.45, c.y - r * 0.1),
                pos2(c.x - r * 0.35, c.y + r),
            ];
            p.add(egui::Shape::line(pts, Stroke::new(r * 0.32, color)));
        }
    }
}
