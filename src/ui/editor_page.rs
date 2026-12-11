//! The style editor: drag a style's title, or its season and episode text, around the card.
//! Text snaps to the centre lines, can be locked to them, and the style can be put back to how
//! it came.
//!
//! How dragging works on every style: the card is drawn three times (as it is, without its
//! title, and without its season/episode text). Where the first differs from the others is the
//! text, so while you drag, that text is lifted off and moved over the card without it. When you
//! let go, the move is saved as `ftc_title_x/y` or `ftc_index_x/y` (pixels on the 3200×1800
//! canvas) and the card is drawn again for real.
use super::theme::*;
use super::{App, Page};
use crate::engine;
use crate::pipeline::{self, CardOptions};
use egui::{pos2, vec2, Color32, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const W: u32 = 960;
const H: u32 = 540;
/// how close (as a share of the card) text has to come to a centre line to snap to it
const SNAP: f32 = 0.02;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Title,
    Index,
}

impl Layer {
    fn key(self, axis: char) -> String {
        match self {
            Layer::Title => format!("ftc_title_{axis}"),
            Layer::Index => format!("ftc_index_{axis}"),
        }
    }
}

/// What a finished set of drawings gives the editor
#[derive(Default)]
pub struct Shots {
    pub card: Option<egui::ColorImage>,
    pub without: [Option<egui::ColorImage>; 2],
    pub sprite: [Option<egui::ColorImage>; 2],
    /// where the text is, as shares of the card (left, top, right, bottom)
    pub boxes: [Option<Rect>; 2],
}

#[derive(Default)]
pub struct RenderState {
    pub busy: bool,
    pub done: Option<(u64, Result<Shots, String>)>,
}

struct Tex {
    card: Option<egui::TextureHandle>,
    without: [Option<egui::TextureHandle>; 2],
    sprite: [Option<egui::TextureHandle>; 2],
    boxes: [Option<Rect>; 2],
}

/// A move waiting to be checked against the next drawing: did the text really go there?
struct Check {
    layer: Layer,
    from: Rect,
    want: Vec2,
    before: (String, String),
}

pub struct Editor {
    pub style: String,
    pub opts: CardOptions,
    sel: Layer,
    snap: bool,
    lock_x: bool,
    lock_y: bool,
    render: Arc<Mutex<RenderState>>,
    generation: u64,
    wanted: Option<Instant>,
    tex: Option<Tex>,
    error: Option<String>,
    drag: Option<(Layer, egui::Pos2)>,
    check: Option<Check>,
    note: Option<String>,
}

impl Editor {
    pub fn new(style: &str, opts: CardOptions) -> Editor {
        Editor {
            style: style.to_string(),
            opts,
            sel: Layer::Title,
            snap: true,
            lock_x: false,
            lock_y: false,
            render: Arc::new(Mutex::new(RenderState::default())),
            generation: 0,
            wanted: Some(Instant::now() - Duration::from_secs(5)),
            tex: None,
            error: None,
            drag: None,
            check: None,
            note: None,
        }
    }

    fn layers(&self) -> Vec<Layer> {
        let has_index = self.tex.as_ref().map(|t| t.boxes[1].is_some()).unwrap_or(true);
        if pipeline::moves_as_block(&self.style) || !has_index {
            vec![Layer::Title]
        } else {
            vec![Layer::Title, Layer::Index]
        }
    }

    fn layer_name(&self, l: Layer) -> &'static str {
        match l {
            Layer::Title if pipeline::moves_as_block(&self.style) => "Text panel",
            Layer::Title => "Title",
            Layer::Index => "Season and episode text",
        }
    }

    fn value(&self, l: Layer, axis: char) -> i64 {
        pipeline::move_value(&self.opts, &l.key(axis))
    }

    fn set_value(&mut self, l: Layer, axis: char, v: i64) {
        if v == 0 {
            self.opts.values.remove(&l.key(axis));
        } else {
            self.opts.values.insert(l.key(axis), v.to_string());
        }
    }

    fn values(&self, l: Layer) -> (String, String) {
        let g = |a: char| self.opts.values.get(&l.key(a)).cloned().unwrap_or_default();
        (g('x'), g('y'))
    }

    fn box_of(&self, l: Layer) -> Option<Rect> {
        self.tex.as_ref().and_then(|t| t.boxes[l as usize])
    }

    /// Move a layer by a share of the card, then draw it again (and check it went)
    fn move_by(&mut self, l: Layer, d: Vec2) {
        if d.x.abs() < 0.001 && d.y.abs() < 0.001 {
            return;
        }
        let Some(from) = self.box_of(l) else { return };
        let before = self.values(l);
        let nx = self.value(l, 'x') + (d.x * 3200.0).round() as i64;
        let ny = self.value(l, 'y') + (d.y * 1800.0).round() as i64;
        self.set_value(l, 'x', nx);
        self.set_value(l, 'y', ny);
        self.check = Some(Check { layer: l, from, want: d, before });
        self.note = None;
        self.wanted = Some(Instant::now() - Duration::from_secs(5));
    }

    /// The move a drag of `d` becomes once snapping and locks have had their say
    fn constrain(&self, l: Layer, d: Vec2) -> (Vec2, bool, bool) {
        let Some(b) = self.box_of(l) else { return (d, false, false) };
        let c = b.center();
        let mut d = d;
        let (mut on_x, mut on_y) = (false, false);
        if self.lock_x || (self.snap && (c.x + d.x - 0.5).abs() < SNAP) {
            d.x = 0.5 - c.x;
            on_x = true;
        }
        if self.lock_y || (self.snap && (c.y + d.y - 0.5).abs() < SNAP) {
            d.y = 0.5 - c.y;
            on_y = true;
        }
        (d, on_x, on_y)
    }
}

/// Open the editor for a style with the options being worked on
pub fn open(app: &mut App, style: &str) {
    let opts = app.style_opts.get(style).cloned().unwrap_or_else(|| app.settings.options_for_style(style));
    app.editor = Some(Editor::new(style, opts));
    app.page = Page::Editor;
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut ed) = app.editor.take() else {
        app.page = Page::Styles;
        return;
    };
    take_render(&mut ed, ctx);
    let mut leave = false;
    egui::SidePanel::right("editor_panel")
        .exact_width(340.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(SIDE).inner_margin(20.0).stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))))
        .show(ctx, |ui| panel(app, &mut ed, ui, &mut leave));
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::symmetric(24.0, 20.0)))
        .show(ctx, |ui| canvas(app, &mut ed, ui));
    start_render(app, &mut ed, ctx);
    // the working options are kept for the Card styles page, saved or not
    app.style_opts.insert(ed.style.clone(), ed.opts.clone());
    if leave {
        app.page = Page::Styles;
        app.preview_wanted = Some(Instant::now());
    } else {
        app.editor = Some(ed);
    }
}

fn canvas(app: &mut App, ed: &mut Editor, ui: &mut egui::Ui) {
    let style = pipeline::style(&ed.style).unwrap().clone();
    let saved = app.settings.options_for_style(&ed.style);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Card styles").color(MUTED));
        ui.label(RichText::new("›").color(MUTED));
        heading(ui, &format!("Edit {}", style.name));
        if ed.opts != saved {
            pill(ui, "Not saved", WARN_BG, WARN);
        } else if app.settings.style_options.contains_key(&ed.style) {
            pill(ui, "Edited", ACCENT_DIM, ACCENT_HOVER);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let src = match super::styles_page::preview_episode(app) {
                Some((s, e)) if app.settings.plex_ready() => format!("Previewing {} S{:02}E{:02}", s.title, e.season, e.episode),
                _ => "Previewing a sample picture".into(),
            };
            ui.add(egui::Label::new(RichText::new(src).size(13.0).color(MUTED)).truncate());
        });
    });
    ui.add_space(12.0);

    // the card, as big as fits
    let avail = ui.available_size() - vec2(0.0, 90.0);
    let w = avail.x.min(avail.y * 16.0 / 9.0).max(320.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, Rounding::same(10.0), TITLE_BAR);
    let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let to_screen = |r: Rect| Rect::from_min_max(rect.lerp_inside(r.min.to_vec2()), rect.lerp_inside(r.max.to_vec2()));
    let busy = ed.render.lock().unwrap().busy;

    // picking up text
    let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
    let frac = |p: egui::Pos2| ((p - rect.min) / rect.size()).to_pos2();
    if resp.drag_started() && ed.tex.is_some() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let f = frac(pos);
            let hit = ed.layers().into_iter().find(|l| ed.box_of(*l).map(|b| b.expand(0.01).contains(f)).unwrap_or(false));
            if let Some(l) = hit {
                ed.sel = l;
                ed.drag = Some((l, pos));
            }
        }
    }
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let f = frac(pos);
            if let Some(l) = ed.layers().into_iter().find(|l| ed.box_of(*l).map(|b| b.expand(0.01).contains(f)).unwrap_or(false)) {
                ed.sel = l;
            }
        }
    }
    let mut live: Option<(Layer, Vec2, bool, bool)> = None;
    if let Some((l, start)) = ed.drag {
        let now = pointer.unwrap_or(start);
        let raw = (now - start) / rect.size();
        let (d, on_x, on_y) = ed.constrain(l, raw);
        live = Some((l, d, on_x, on_y));
        if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            ed.drag = None;
            live = None;
            ed.move_by(l, d);
        }
    }

    if let Some(t) = &ed.tex {
        match live {
            Some((l, d, _, _)) if t.without[l as usize].is_some() && t.sprite[l as usize].is_some() => {
                let base = t.without[l as usize].as_ref().unwrap();
                p.image(base.id(), rect, full, Color32::WHITE);
                let off = d * rect.size();
                p.image(t.sprite[l as usize].as_ref().unwrap().id(), rect.translate(off), full, Color32::WHITE);
            }
            _ => {
                if let Some(c) = &t.card {
                    p.image(c.id(), rect, full, Color32::WHITE);
                }
            }
        }
        // the boxes around the text
        for l in ed.layers() {
            if let Some(b) = t.boxes[l as usize] {
                let mut r = to_screen(b).expand(4.0);
                if let Some((dl, d, _, _)) = live {
                    if dl == l {
                        r = r.translate(d * rect.size());
                    }
                }
                let hovered = pointer.map(|pp| r.contains(pp)).unwrap_or(false);
                let stroke = if ed.sel == l {
                    Stroke::new(2.0_f32, ACCENT)
                } else if hovered {
                    Stroke::new(1.0_f32, Color32::from_white_alpha(170))
                } else {
                    Stroke::new(1.0_f32, Color32::from_white_alpha(70))
                };
                dashed_rect(&p, r, stroke);
                if hovered && ed.drag.is_none() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
            }
        }
        if ed.drag.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        // centre lines while text sits on them
        let sits = |l: Layer| t.boxes[l as usize].map(|b| ((b.center().x - 0.5).abs() < 0.004, (b.center().y - 0.5).abs() < 0.004));
        let (on_x, on_y) = match live {
            Some((_, _, x, y)) => (x || ed.lock_x, y || ed.lock_y),
            None => {
                let (sx, sy) = sits(ed.sel).unwrap_or((false, false));
                (ed.lock_x || sx, ed.lock_y || sy)
            }
        };
        let guide = Stroke::new(2.0_f32, ACCENT);
        if on_x {
            dashed_line(&p, pos2(rect.center().x, rect.top()), pos2(rect.center().x, rect.bottom()), guide);
        }
        if on_y {
            dashed_line(&p, pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y), guide);
        }
        if on_x && on_y {
            p.circle_stroke(rect.center(), 11.0, guide);
        }
        let hint = match live {
            Some((_, _, true, true)) => "Centred".to_string(),
            Some((_, _, true, false)) => "Centred across".to_string(),
            Some((_, _, false, true)) => "Centred up and down".to_string(),
            Some((l, _, _, _)) => format!("Moving the {}", ed.layer_name(l).to_lowercase()),
            None => "Drag text to move it".to_string(),
        };
        let g = p.layout_no_wrap(hint, egui::FontId::proportional(12.5), Color32::WHITE);
        let hr = Rect::from_min_size(pos2(rect.right() - g.size().x - 30.0, rect.top() + 10.0), g.size() + vec2(20.0, 10.0));
        p.rect_filled(hr, Rounding::same(hr.height() / 2.0), Color32::from_black_alpha(150));
        p.galley(hr.min + vec2(10.0, 5.0), g, Color32::WHITE);
    }
    if busy || (ed.tex.is_none() && ed.error.is_none()) {
        p.rect_filled(rect, Rounding::same(10.0), Color32::from_black_alpha(if ed.tex.is_some() { 70 } else { 0 }));
        ui.put(Rect::from_center_size(rect.center(), vec2(32.0, 32.0)), egui::Spinner::new().size(28.0));
    }
    if let Some(e) = &ed.error {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, format!("Preview failed: {e}"), egui::FontId::proportional(14.0), BAD);
    }

    ui.add_space(10.0);
    if let Some(n) = &ed.note {
        ui.label(RichText::new(n).size(13.0).color(WARN));
    }
    muted(ui, "Drag the text on the card. It snaps to the centre lines when it gets close; lock it to a line to keep it there.");
    if ed.tex.as_ref().map(|t| t.boxes.iter().all(|b| b.is_none())).unwrap_or(false) {
        muted(ui, "This style has no text to move.");
    }
}

fn panel(app: &mut App, ed: &mut Editor, ui: &mut egui::Ui, leave: &mut bool) {
    let style = pipeline::style(&ed.style).unwrap().clone();
    caps(ui, "Text on the card");
    ui.add_space(4.0);
    for l in ed.layers() {
        let on = ed.sel == l;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
        let (bg, fg, edge) = if on { (ACCENT_DIM, ACCENT_HOVER, Color32::from_rgb(90, 69, 18)) } else { (FIELD, TEXT, BORDER) };
        ui.painter().rect(rect, Rounding::same(8.0), bg, Stroke::new(1.0_f32, edge));
        ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), egui::Align2::LEFT_CENTER, ed.layer_name(l), bold(13.5), fg);
        let moved = ed.value(l, 'x') != 0 || ed.value(l, 'y') != 0;
        let pos = match ed.box_of(l) {
            Some(b) => format!("{}% · {}%", (b.center().x * 100.0).round(), (b.center().y * 100.0).round()),
            None => "—".into(),
        };
        ui.painter().text(
            pos2(rect.right() - 12.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            if moved { format!("moved · {pos}") } else { pos },
            egui::FontId::proportional(12.0),
            MUTED,
        );
        if resp.clicked() {
            ed.sel = l;
        }
        ui.add_space(4.0);
    }
    ui.add_space(10.0);
    let sel = ed.sel;
    caps(ui, ed.layer_name(sel));
    ui.add_space(4.0);
    let ready = ed.tex.is_some() && !ed.render.lock().unwrap().busy && ed.box_of(sel).is_some();
    ui.add_enabled_ui(ready, |ui| {
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 8.0) / 2.0;
            if ui.add_sized(vec2(half, 34.0), egui::Button::new("Centre across").fill(RAISED).rounding(8.0)).clicked() {
                if let Some(b) = ed.box_of(sel) {
                    ed.move_by(sel, vec2(0.5 - b.center().x, 0.0));
                }
            }
            if ui.add_sized(vec2(half, 34.0), egui::Button::new("Centre up/down").fill(RAISED).rounding(8.0)).clicked() {
                if let Some(b) = ed.box_of(sel) {
                    ed.move_by(sel, vec2(0.0, 0.5 - b.center().y));
                }
            }
        });
        ui.add_space(6.0);
        if switch(ui, &mut ed.lock_x, "Lock to the middle line (across)").changed() && ed.lock_x {
            if let Some(b) = ed.box_of(sel) {
                ed.move_by(sel, vec2(0.5 - b.center().x, 0.0));
            }
        }
        if switch(ui, &mut ed.lock_y, "Lock to the middle line (up/down)").changed() && ed.lock_y {
            if let Some(b) = ed.box_of(sel) {
                ed.move_by(sel, vec2(0.0, 0.5 - b.center().y));
            }
        }
        switch(ui, &mut ed.snap, "Snap to centre");
    });
    if sel == Layer::Title && style.has_field("font_size") {
        ui.add_space(8.0);
        let mut size: f32 = ed.opts.values.get("font_size").and_then(|v| v.parse().ok()).unwrap_or(1.0);
        field(ui, &format!("Title size · {}%", (size * 100.0).round()), |ui| {
            ui.spacing_mut().slider_width = ui.available_width() - 10.0;
            if ui.add(egui::Slider::new(&mut size, 0.5..=2.0).show_value(false)).changed() {
                let v = (size * 100.0).round() / 100.0;
                if (v - 1.0).abs() < 0.001 {
                    ed.opts.values.remove("font_size");
                } else {
                    ed.opts.values.insert("font_size".into(), format!("{v}"));
                }
                ed.wanted = Some(Instant::now());
            }
        });
    }
    ui.add_space(6.0);
    muted(ui, "Colours, fonts and the style's other options are on the Card styles page.");

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        let full = ui.available_width();
        let saved = app.settings.options_for_style(&ed.style);
        ui.add_enabled_ui(ed.opts != saved, |ui| {
            let b = egui::Button::new(RichText::new("Save changes").font(bold(14.0)).color(ON_ACCENT)).fill(ACCENT).rounding(8.0);
            if ui.add_sized(vec2(full, 38.0), b).clicked() {
                app.save_style_options(&ed.style, ed.opts.clone());
                app.toast(format!("{} saved – series using it will get the new look on the next run", style.name), true);
            }
        });
        ui.add_space(6.0);
        let edited = app.settings.style_options.contains_key(&ed.style) || ed.opts != CardOptions::default();
        ui.add_enabled_ui(edited, |ui| {
            let b = egui::Button::new(RichText::new(format!("Reset {} to its default", style.name)).color(BAD))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(92, 43, 41)))
                .rounding(8.0);
            if ui.add_sized(vec2(full, 36.0), b).clicked() {
                ed.opts = CardOptions::default();
                ed.lock_x = false;
                ed.lock_y = false;
                ed.check = None;
                app.save_style_options(&ed.style, CardOptions::default());
                app.toast(format!("{} is back to how it came", style.name), true);
                ed.wanted = Some(Instant::now() - Duration::from_secs(5));
            }
        });
        ui.add_space(6.0);
        let moved = ed.value(sel, 'x') != 0 || ed.value(sel, 'y') != 0;
        ui.add_enabled_ui(moved, |ui| {
            let what = if sel == Layer::Title && !pipeline::moves_as_block(&ed.style) { "the title" } else if sel == Layer::Title { "the text panel" } else { "the season and episode text" };
            if ui.add_sized(vec2(full, 36.0), egui::Button::new(format!("Put {what} back")).fill(RAISED).rounding(8.0)).clicked() {
                ed.set_value(sel, 'x', 0);
                ed.set_value(sel, 'y', 0);
                ed.check = None;
                ed.wanted = Some(Instant::now() - Duration::from_secs(5));
            }
        });
        ui.add_space(6.0);
        if ui.add_sized(vec2(full, 36.0), egui::Button::new("Back to Card styles").fill(RAISED).rounding(8.0)).clicked() {
            *leave = true;
        }
    });
}

fn dashed_line(p: &egui::Painter, a: egui::Pos2, b: egui::Pos2, s: Stroke) {
    p.extend(egui::Shape::dashed_line(&[a, b], s, 8.0, 6.0));
}

fn dashed_rect(p: &egui::Painter, r: Rect, s: Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&pts, s, 6.0, 4.0));
}

// ------------------------------------------------------------------------------------ drawing

fn start_render(app: &mut App, ed: &mut Editor, ctx: &egui::Context) {
    let Some(t) = ed.wanted else { return };
    if t.elapsed() < Duration::from_millis(350) {
        ctx.request_repaint_after(Duration::from_millis(100));
        return;
    }
    {
        let mut st = ed.render.lock().unwrap();
        if st.busy {
            ctx.request_repaint_after(Duration::from_millis(150));
            return;
        }
        st.busy = true;
    }
    ed.wanted = None;
    ed.generation += 1;
    let generation = ed.generation;
    let settings = app.settings.clone();
    let style = ed.style.clone();
    let opts = ed.opts.clone();
    let ep = if app.settings.plex_ready() { super::styles_page::preview_episode(app) } else { None };
    let slot = ed.render.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = draw_all(&settings, &style, &opts, ep.as_ref().map(|(s, e)| (s, e)));
        let mut st = slot.lock().unwrap();
        st.busy = false;
        st.done = Some((generation, r));
        ctx.request_repaint();
    });
}

fn take_render(ed: &mut Editor, ctx: &egui::Context) {
    let done = ed.render.lock().unwrap().done.take();
    let Some((generation, r)) = done else { return };
    if generation != ed.generation {
        return;
    }
    match r {
        Err(e) => ed.error = Some(e),
        Ok(shots) => {
            ed.error = None;
            let load = |name: &str, img: Option<egui::ColorImage>| img.map(|i| ctx.load_texture(name, i, egui::TextureOptions::LINEAR));
            let [w0, w1] = shots.without;
            let [s0, s1] = shots.sprite;
            ed.tex = Some(Tex {
                card: load("ed-card", shots.card),
                without: [load("ed-w0", w0), load("ed-w1", w1)],
                sprite: [load("ed-s0", s0), load("ed-s1", s1)],
                boxes: shots.boxes,
            });
            if !ed.layers().contains(&ed.sel) {
                ed.sel = Layer::Title;
            }
            check_move(ed);
        }
    }
}

/// Some styles keep a piece of text in place (TitleCardMaker draws it in a way that can't be
/// moved from outside). If a move didn't take, say so and put the setting back.
fn check_move(ed: &mut Editor) {
    let Some(c) = ed.check.take() else { return };
    let Some(now) = ed.box_of(c.layer) else { return };
    let got = now.center() - c.from.center();
    let mut stuck = Vec::new();
    if c.want.x.abs() > 0.01 && (got.x / c.want.x) < 0.3 {
        stuck.push("across");
    }
    if c.want.y.abs() > 0.01 && (got.y / c.want.y) < 0.3 {
        stuck.push("up and down");
    }
    if stuck.is_empty() {
        return;
    }
    let name = ed.layer_name(c.layer).to_lowercase();
    ed.note = Some(format!("This style keeps its {name} where it is {} – that move was undone.", stuck.join(" or ")));
    let restore = |v: &str| v.trim().parse::<i64>().unwrap_or(0);
    if stuck.contains(&"across") {
        ed.set_value(c.layer, 'x', restore(&c.before.0));
    }
    if stuck.contains(&"up and down") {
        ed.set_value(c.layer, 'y', restore(&c.before.1));
    }
    ed.wanted = Some(Instant::now() - Duration::from_secs(5));
}

fn draw_all(
    s: &crate::settings::Settings,
    style: &str,
    opts: &CardOptions,
    ep: Option<(&crate::library::Series, &crate::library::Episode)>,
) -> Result<Shots, String> {
    let dir = crate::paths::temp_dir();
    let size = format!("{W}x{H}");
    let file = |n: &str| dir.join(format!("editor-{n}.png"));
    engine::preview_at(s, style, opts, ep, &file("card"), &size)?;
    let mut no_title = opts.clone();
    no_title.font_case = "blank".into();
    let mut no_index = opts.clone();
    no_index.hide_season_text = true;
    no_index.hide_episode_text = true;
    let _ = std::fs::remove_file(file("nt"));
    let _ = std::fs::remove_file(file("ni"));
    let _ = engine::preview_at(s, style, &no_title, ep, &file("nt"), &size);
    let _ = engine::preview_at(s, style, &no_index, ep, &file("ni"), &size);
    let card = image::open(file("card")).map_err(|e| format!("couldn't read the preview ({e})"))?.to_rgba8();
    let mut shots = Shots::default();
    for (i, n) in ["nt", "ni"].iter().enumerate() {
        let Ok(other) = image::open(file(n)) else { continue };
        let other = other.to_rgba8();
        if other.dimensions() != card.dimensions() {
            continue;
        }
        let (w, h) = card.dimensions();
        let mut sprite = image::RgbaImage::new(w, h);
        let (mut l, mut t, mut r, mut b) = (u32::MAX, u32::MAX, 0, 0);
        let mut count = 0u32;
        for y in 0..h {
            for x in 0..w {
                let p = card.get_pixel(x, y).0;
                let q = other.get_pixel(x, y).0;
                let d = (0..3).map(|k| (p[k] as i32 - q[k] as i32).abs()).max().unwrap_or(0);
                if d > 14 {
                    let a = ((d - 14) * 5).min(255) as u8;
                    sprite.put_pixel(x, y, image::Rgba([p[0], p[1], p[2], a]));
                }
                if d > 40 {
                    count += 1;
                    l = l.min(x);
                    t = t.min(y);
                    r = r.max(x);
                    b = b.max(y);
                }
            }
        }
        if count < 20 {
            continue;
        }
        shots.boxes[i] = Some(Rect::from_min_max(
            pos2(l as f32 / w as f32, t as f32 / h as f32),
            pos2((r + 1) as f32 / w as f32, (b + 1) as f32 / h as f32),
        ));
        shots.without[i] = Some(to_color(&other));
        shots.sprite[i] = Some(to_color(&sprite));
    }
    shots.card = Some(to_color(&card));
    Ok(shots)
}

fn to_color(i: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw())
}
