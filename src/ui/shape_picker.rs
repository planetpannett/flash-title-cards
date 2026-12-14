//! The shape picker: a drop-down with a little picture of every shape, for the style options
//! that choose one (Shape's shape, Glass Pill's badge, Framed Strip's frame).
use super::theme::*;
use egui::{pos2, vec2, Color32, Rect, RichText, Rounding, Sense, Stroke};

/// Whether a style option chooses a shape
pub fn is_shape_option(identifier: &str) -> bool {
    matches!(identifier, "shape" | "badge_shape" | "frame_shape" | "symbol" | "icon")
}

/// Draw a shape's outline inside `rect`
pub fn paint(p: &egui::Painter, rect: Rect, name: &str, stroke: Stroke) {
    if name == "random" {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(rect.height() * 0.8), stroke.color);
        return;
    }
    // a symbol (drawn as lines), or none
    if !crate::shapes::is_shape(name) && crate::symbols::is_symbol(name) {
        let r = rect.shrink(1.0);
        let at = |p: &(f64, f64)| pos2(r.left() + p.0 as f32 / 24.0 * r.width(), r.top() + p.1 as f32 / 24.0 * r.height());
        if name == "none" {
            p.circle_stroke(r.center(), r.width() * 0.38, stroke);
            p.line_segment([at(&(5.6, 18.4)), at(&(18.4, 5.6))], stroke);
            return;
        }
        for part in crate::symbols::parts(name) {
            match part {
                crate::symbols::Part::Line(v) => {
                    p.add(egui::Shape::line(v.iter().map(at).collect(), stroke));
                }
                crate::symbols::Part::Closed(v) => {
                    p.add(egui::Shape::closed_line(v.iter().map(at).collect(), stroke));
                }
                crate::symbols::Part::Circle(c, rad) => {
                    p.circle_stroke(at(&c), rad as f32 / 24.0 * r.width(), stroke);
                }
            }
        }
        return;
    }
    if name == "rectangle" {
        p.rect_stroke(Rect::from_center_size(rect.center(), vec2(rect.width(), rect.height() * 0.55)), Rounding::ZERO, stroke);
        return;
    }
    let Some(pts) = crate::shapes::outline(name) else { return };
    let r = rect.shrink(1.5);
    let pts: Vec<egui::Pos2> = pts.iter().map(|(x, y)| pos2(r.left() + *x as f32 * r.width(), r.top() + *y as f32 * r.height())).collect();
    p.add(egui::Shape::closed_line(pts, stroke));
}

/// The picker. `value` is the chosen shape ("" = the style's default)
pub fn picker(ui: &mut egui::Ui, id: &str, value: &mut String, default: &str) {
    let extra_first: &[&str] = match id {
        "shape" => &["random"],
        "frame_shape" => &["rectangle"],
        _ => &[],
    };
    let current = if value.trim().is_empty() { default.to_string() } else { value.trim().to_lowercase() };
    let label = |n: &str| {
        if n == "random" {
            "Random".to_string()
        } else if crate::shapes::is_shape(n) {
            crate::shapes::label(n)
        } else {
            crate::symbols::label(n)
        }
    };
    let shown = if value.trim().is_empty() { format!("Default ({})", label(default)) } else { label(&current) };
    let popup_id = ui.make_persistent_id(("shape_picker", id));
    let (rect, resp) = ui.allocate_exact_size(vec2(200.0, 32.0), Sense::click());
    let open = ui.memory(|m| m.is_popup_open(popup_id));
    ui.painter().rect(rect, Rounding::same(8.0), FIELD, Stroke::new(1.0_f32, if open { ACCENT } else { BORDER }));
    paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(18.0, 18.0)), &current, Stroke::new(1.6_f32, ACCENT_HOVER));
    ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), egui::Align2::LEFT_CENTER, shown, egui::FontId::proportional(13.5), TEXT);
    super::fonts::arrow(ui.painter(), pos2(rect.right() - 14.0, rect.center().y));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    // opens upwards when there's more room above
    let screen = ui.ctx().screen_rect();
    let where_ = if resp.rect.center().y > screen.center().y { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below };
    egui::popup::popup_above_or_below_widget(ui, popup_id, &resp, where_, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        ui.set_width(372.0);
        let mut names: Vec<&str> = extra_first.to_vec();
        // the symbols (line pictures), and the shapes
        let symbols = crate::symbols::SYMBOLS.iter().map(|s| s.0).filter(|s| !crate::shapes::is_shape(s));
        match id {
            "symbol" => names.extend(crate::symbols::SYMBOLS.iter().map(|s| s.0)),
            "shape" | "icon" => {
                names.extend(crate::shapes::NAMES.iter());
                names.extend(symbols);
            }
            _ => names.extend(crate::shapes::NAMES.iter()),
        }
        if ui.add(egui::Button::new(RichText::new(format!("Default ({})", label(default))).size(13.0)).frame(false)).clicked() {
            value.clear();
            ui.memory_mut(|m| m.close_popup());
        }
        ui.add_space(4.0);
        egui::Grid::new(("shape_grid", id)).spacing(vec2(6.0, 6.0)).show(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                let on = current == *n;
                let (r, rs) = ui.allocate_exact_size(vec2(68.0, 64.0), Sense::click());
                let hover = rs.hovered();
                let (bg, edge) = if on { (ACCENT_DIM, ACCENT) } else if hover { (RAISED, BORDER) } else { (FIELD, BORDER) };
                ui.painter().rect(r, Rounding::same(8.0), bg, Stroke::new(1.0_f32, edge));
                let col = if on { ACCENT_HOVER } else { TEXT };
                paint(ui.painter(), Rect::from_center_size(pos2(r.center().x, r.top() + 22.0), vec2(28.0, 28.0)), n, Stroke::new(1.8_f32, col));
                ui.painter().text(pos2(r.center().x, r.bottom() - 12.0), egui::Align2::CENTER_CENTER, label(n), egui::FontId::proportional(10.5), if on { ACCENT_HOVER } else { Color32::from_rgb(180, 186, 194) });
                if rs.clicked() {
                    *value = if *n == default { String::new() } else { n.to_string() };
                    ui.memory_mut(|m| m.close_popup());
                }
                if (i + 1) % 5 == 0 {
                    ui.end_row();
                }
            }
        });
    });
}
