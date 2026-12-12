//! The style editor: move and resize a style's title, its season and episode text, and the
//! boxes, bars and lines it draws. Text snaps to the centre lines and can be locked to them,
//! boxes can follow their text, and the style can be put back to how it came.
//!
//! How it works on every style: the card is drawn as it is, without each piece, and with
//! nothing at all. Where the card differs from "without the title" is the title, and so on, so
//! each piece can be lifted off and moved or resized over the bare card straight away. The card
//! is drawn for real when you press Redraw (or after each change, with Redraw automatically on).
//! The changes are saved as `ftc_title_x/y/s`, `ftc_index_…` and `ftc_shape<n>_x/y/s/hide/link`
//! (pixels on the 3200×1800 canvas, sizes in percent).
use super::theme::*;
use super::{App, Page};
use crate::engine;
use crate::pipeline::{self, CardOptions};
use egui::{pos2, vec2, Color32, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const W: u32 = 960;
const H: u32 = 540;
/// how close (as a share of the card) a piece has to come to a centre line to snap to it
const SNAP: f32 = 0.02;
/// at most this many shapes are offered (each one is drawn once more to find it)
const MAX_SHAPES: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum El {
    Title,
    Index,
    Shape(usize),
}

impl El {
    fn key(self, what: &str) -> String {
        match self {
            El::Title => format!("ftc_title_{what}"),
            El::Index => format!("ftc_index_{what}"),
            El::Shape(n) => format!("ftc_shape{n}_{what}"),
        }
    }
    fn is_text(self) -> bool {
        !matches!(self, El::Shape(_))
    }
}

/// One piece of the card, as last drawn
struct Piece {
    el: El,
    /// where it is, as shares of the card
    rect: Rect,
    sprite: egui::TextureHandle,
}

/// What a finished set of drawings gives the editor
#[derive(Default)]
pub struct Shots {
    card: Option<egui::ColorImage>,
    bare: Option<egui::ColorImage>,
    pieces: Vec<(El, Rect, egui::ColorImage)>,
}

#[derive(Default)]
pub struct RenderState {
    pub busy: bool,
    pub done: Option<(u64, Result<Shots, String>, CardOptions)>,
}

/// What a change was meant to do, checked against the next drawing
struct Expect {
    el: El,
    from: Rect,
    want: Vec2,
    /// size change asked for (1 = none)
    grow: f32,
    before: (Option<String>, Option<String>),
}

#[derive(Clone, Copy)]
struct Drag {
    el: El,
    start: Pos2,
    /// resizing from a corner (else moving)
    resize: bool,
}

pub struct Editor {
    pub style: String,
    pub opts: CardOptions,
    /// the options the card on screen was drawn with
    drawn: CardOptions,
    /// draw the card again after every change
    pub auto: bool,
    sel: El,
    snap: bool,
    lock_x: bool,
    lock_y: bool,
    render: Arc<Mutex<RenderState>>,
    generation: u64,
    wanted: Option<Instant>,
    card: Option<egui::TextureHandle>,
    bare: Option<egui::TextureHandle>,
    pieces: Vec<Piece>,
    error: Option<String>,
    drag: Option<Drag>,
    expect: Vec<Expect>,
    /// drawings left that only put resized text right
    correcting: u8,
    note: Option<String>,
}

fn kind_of(r: Option<Rect>) -> &'static str {
    match r {
        Some(r) if r.height() < 0.025 || r.width() < 0.015 => "Line",
        Some(r) if r.width() > 0.8 => "Bar",
        _ => "Box",
    }
}

fn scale_rect(r: Rect, f: f32) -> Rect {
    Rect::from_center_size(r.center(), r.size() * f)
}

fn scale_about(r: Rect, c: Pos2, f: f32) -> Rect {
    Rect::from_min_max(c + (r.min - c) * f, c + (r.max - c) * f)
}

impl Editor {
    pub fn new(style: &str, opts: CardOptions) -> Editor {
        Editor {
            style: style.to_string(),
            drawn: opts.clone(),
            opts,
            auto: false,
            sel: El::Title,
            snap: true,
            lock_x: false,
            lock_y: false,
            render: Arc::new(Mutex::new(RenderState::default())),
            generation: 0,
            wanted: Some(Instant::now() - Duration::from_secs(5)),
            card: None,
            bare: None,
            pieces: Vec::new(),
            error: None,
            drag: None,
            expect: Vec::new(),
            correcting: 0,
            note: None,
        }
    }

    fn block(&self) -> bool {
        pipeline::moves_as_block(&self.style)
    }

    fn piece(&self, el: El) -> Option<&Piece> {
        self.pieces.iter().find(|p| p.el == el)
    }

    fn els(&self) -> Vec<El> {
        let mut v: Vec<El> = self.pieces.iter().map(|p| p.el).collect();
        // left-out shapes stay in the list, so they can be shown again
        for n in pipeline::shape_numbers(&self.opts) {
            if self.hidden(El::Shape(n)) && !v.contains(&El::Shape(n)) {
                v.push(El::Shape(n));
            }
        }
        v.sort_by_key(|e| match e {
            El::Title => 0,
            El::Index => 1,
            El::Shape(n) => 2 + *n,
        });
        v
    }

    fn name(&self, el: El) -> String {
        match el {
            El::Title if self.block() => "Text panel".into(),
            El::Title => "Title".into(),
            El::Index => "Season and episode text".into(),
            El::Shape(_) => {
                let kind = kind_of(self.piece(el).map(|p| p.rect));
                let before = self
                    .els()
                    .into_iter()
                    .filter(|e| matches!(e, El::Shape(_)))
                    .take_while(|e| *e != el)
                    .filter(|e| kind_of(self.piece(*e).map(|p| p.rect)) == kind)
                    .count();
                if before == 0 {
                    kind.to_string()
                } else {
                    format!("{kind} {}", before + 1)
                }
            }
        }
    }

    fn num(&self, el: El, what: &str) -> f64 {
        self.opts.values.get(&el.key(what)).and_then(|v| v.trim().parse().ok()).unwrap_or(if what == "s" { 100.0 } else { 0.0 })
    }

    fn set_num(&mut self, el: El, what: &str, v: f64) {
        let default = if what == "s" { 100.0 } else { 0.0 };
        let v = (v * 10.0).round() / 10.0;
        if (v - default).abs() < 0.05 {
            self.opts.values.remove(&el.key(what));
        } else {
            let t = if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") };
            self.opts.values.insert(el.key(what), t);
        }
        self.tidy_shape(el);
    }

    /// a shape with nothing changed keeps no settings (not even its link)
    fn tidy_shape(&mut self, el: El) {
        if let El::Shape(_) = el {
            let untouched = ["x", "y", "s", "hide"].iter().all(|w| !self.opts.values.contains_key(&el.key(w)));
            if untouched {
                self.opts.values.remove(&el.key("link"));
            }
        }
    }

    fn hidden(&self, el: El) -> bool {
        self.opts.values.get(&el.key("hide")).map(|v| v == "1").unwrap_or(false)
    }

    /// the text a shape follows: chosen by you, or (until you choose) the text it sits around
    fn link_of(&self, el: El) -> Option<El> {
        let El::Shape(_) = el else { return None };
        match self.opts.values.get(&el.key("link")).map(|s| s.as_str()) {
            Some("title") => Some(El::Title),
            Some("index") => Some(El::Index),
            Some(_) => None,
            None => {
                let r = self.piece(el)?.rect;
                if r.width() > 0.8 {
                    return None; // full-width bars stay put
                }
                [El::Title, El::Index].into_iter().find(|t| {
                    self.piece(*t)
                        .map(|p| {
                            let i = p.rect.intersect(r);
                            i.is_positive() && i.area() > 0.3 * p.rect.area().min(r.area())
                        })
                        .unwrap_or(false)
                })
            }
        }
    }

    fn linked_to(&self, text: El) -> Vec<El> {
        self.els().into_iter().filter(|e| self.link_of(*e) == Some(text)).collect()
    }

    /// write down a shape's link (so the card is drawn knowing it)
    fn write_link(&mut self, shape: El) {
        let v = match self.link_of(shape) {
            Some(El::Title) => "title",
            Some(El::Index) => "index",
            _ => "none",
        };
        self.opts.values.insert(shape.key("link"), v.into());
    }

    /// What's changed since the card on screen was drawn: (move as shares of the card, size ratio)
    fn pending(&self, el: El) -> (Vec2, f32) {
        let get = |o: &CardOptions, w: &str| -> f64 {
            o.values.get(&el.key(w)).and_then(|v| v.trim().parse().ok()).unwrap_or(if w == "s" { 100.0 } else { 0.0 })
        };
        let dx = (get(&self.opts, "x") - get(&self.drawn, "x")) / 3200.0;
        let dy = (get(&self.opts, "y") - get(&self.drawn, "y")) / 1800.0;
        let r = get(&self.opts, "s") / get(&self.drawn, "s").max(1.0);
        (vec2(dx as f32, dy as f32), r as f32)
    }

    /// where a piece is now (with changes not drawn yet)
    fn rect_now(&self, el: El) -> Option<Rect> {
        let p = self.piece(el)?;
        let (d, r) = self.pending(el);
        Some(scale_rect(p.rect, r).translate(d))
    }

    /// Move a piece (and the shapes that follow it) by a share of the card
    fn move_by(&mut self, el: El, d: Vec2) {
        if d.x.abs() < 0.0005 && d.y.abs() < 0.0005 {
            return;
        }
        let mut list = vec![el];
        if el.is_text() {
            list.extend(self.linked_to(el));
        }
        for e in list {
            // the link is written first: it decides how the moved shape is drawn
            if let El::Shape(_) = e {
                self.write_link(e);
            }
            let x = self.num(e, "x") + (d.x * 3200.0) as f64;
            let y = self.num(e, "y") + (d.y * 1800.0) as f64;
            self.set_num(e, "x", x);
            self.set_num(e, "y", y);
        }
        self.changed();
    }

    /// Resize a piece by `r` around its middle (and the shapes that follow it, around the same middle)
    fn resize_by(&mut self, el: El, r: f32) {
        if (r - 1.0).abs() < 0.005 {
            return;
        }
        let Some(centre) = self.rect_now(el).map(|b| b.center()) else { return };
        let mut list = vec![el];
        if el.is_text() {
            list.extend(self.linked_to(el));
        }
        for e in list {
            if let El::Shape(_) = e {
                self.write_link(e);
            }
            if e != el {
                // keep its place around the text's middle
                if let Some(b) = self.rect_now(e) {
                    let c = b.center();
                    let moved = centre + (c - centre) * r - c;
                    let x = self.num(e, "x") + (moved.x * 3200.0) as f64;
                    let y = self.num(e, "y") + (moved.y * 1800.0) as f64;
                    self.set_num(e, "x", x);
                    self.set_num(e, "y", y);
                }
            }
            let s = (self.num(e, "s") * r as f64).clamp(20.0, 400.0);
            self.set_num(e, "s", s);
        }
        self.changed();
    }

    fn changed(&mut self) {
        self.note = None;
        if self.auto {
            self.wanted = Some(Instant::now());
        }
    }

    /// how many pieces have changes the card on screen wasn't drawn with
    fn waiting(&self) -> usize {
        self.els()
            .into_iter()
            .filter(|e| {
                let (d, r) = self.pending(*e);
                let h = |o: &CardOptions| o.values.get(&e.key("hide")).cloned();
                d.length() > 0.0005 || (r - 1.0).abs() > 0.005 || h(&self.opts) != h(&self.drawn)
            })
            .count()
    }

    /// The move a drag of `d` becomes once snapping and locks have had their say
    fn constrain(&self, el: El, d: Vec2) -> (Vec2, bool, bool) {
        let Some(b) = self.rect_now(el) else { return (d, false, false) };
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

    fn redraw_now(&mut self) {
        self.wanted = Some(Instant::now() - Duration::from_secs(5));
    }
}

/// Open the editor for a style with the options being worked on
pub fn open(app: &mut App, style: &str) {
    let opts = app.style_opts.get(style).cloned().unwrap_or_else(|| app.settings.options_for_style(style));
    let mut ed = Editor::new(style, opts);
    ed.auto = app.settings.editor_auto_redraw;
    app.editor = Some(ed);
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
    let busy = ed.render.lock().unwrap().busy;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Card styles").color(MUTED));
        ui.label(RichText::new("›").color(MUTED));
        heading(ui, &format!("Edit {}", style.name));
        let waiting = ed.waiting();
        if waiting > 0 && !ed.auto {
            pill(ui, &format!("{waiting} change{} not drawn yet", if waiting == 1 { "" } else { "s" }), WARN_BG, WARN);
        } else if ed.opts != saved {
            pill(ui, "Not saved", WARN_BG, WARN);
        } else if app.settings.style_options.contains_key(&ed.style) {
            pill(ui, "Edited", ACCENT_DIM, ACCENT_HOVER);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(!ed.auto && !busy, |ui| {
                let b = egui::Button::new(RichText::new("Redraw").font(bold(13.5)).color(if ed.auto { MUTED } else { ON_ACCENT }))
                    .fill(if ed.auto { RAISED } else { ACCENT })
                    .rounding(8.0);
                if ui.add_sized(vec2(100.0, 32.0), b).on_hover_text("Draw the card again with your changes").clicked() {
                    ed.redraw_now();
                }
            });
            ui.add_space(6.0);
            let mut auto = ed.auto;
            if switch(ui, &mut auto, "Redraw automatically").changed() {
                ed.auto = auto;
                app.settings.editor_auto_redraw = auto;
                app.save_view();
                if auto && ed.waiting() > 0 {
                    ed.redraw_now();
                }
            }
        });
    });
    ui.add_space(10.0);

    // the card, as big as fits
    let avail = ui.available_size() - vec2(0.0, 80.0);
    let w = avail.x.min(avail.y * 16.0 / 9.0).max(320.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, Rounding::same(10.0), TITLE_BAR);
    let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let to_screen = |r: Rect| Rect::from_min_max(rect.lerp_inside(r.min.to_vec2()), rect.lerp_inside(r.max.to_vec2()));
    let frac = |pp: Pos2| ((pp - rect.min) / rect.size()).to_pos2();
    let pointer = resp.interact_pointer_pos().or(resp.hover_pos());

    // the corner handles of the selected piece
    let handles = |r: Rect| [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()];
    let sel_box = ed.rect_now(ed.sel).filter(|_| !ed.hidden(ed.sel)).map(|b| to_screen(b).expand(4.0));
    let on_handle = |pp: Pos2| sel_box.map(|b| handles(b).iter().any(|h| h.distance(pp) < 9.0)).unwrap_or(false);
    let hit = |ed: &Editor, f: Pos2| -> Option<El> {
        // text before the box it sits on, then the smallest piece under the pointer
        let mut best: Option<(El, f32)> = None;
        for el in ed.els() {
            if ed.hidden(el) {
                continue;
            }
            if let Some(b) = ed.rect_now(el) {
                if b.expand(0.008).contains(f) {
                    let a = b.area() + if el.is_text() { 0.0 } else { 10.0 };
                    if best.map(|(_, x)| a < x).unwrap_or(true) {
                        best = Some((el, a));
                    }
                }
            }
        }
        best.map(|b| b.0)
    };
    if resp.drag_started() && ed.card.is_some() {
        // where the button went down, not where the drag was noticed
        if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
            if on_handle(pos) {
                ed.drag = Some(Drag { el: ed.sel, start: pos, resize: true });
            } else if let Some(el) = hit(ed, frac(pos)) {
                ed.sel = el;
                ed.drag = Some(Drag { el, start: pos, resize: false });
            }
        }
    }
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if let Some(el) = hit(ed, frac(pos)) {
                ed.sel = el;
            }
        }
    }

    // a drag in progress: (piece, move, size, snapped across, snapped up/down)
    let mut live: Option<(El, Vec2, f32, bool, bool)> = None;
    if let Some(d) = ed.drag {
        let now = pointer.unwrap_or(d.start);
        if d.resize {
            let c = ed.rect_now(d.el).map(|b| to_screen(b).center()).unwrap_or(rect.center());
            // from the middle out (a little damped, so small pieces don't jump in size)
            let r = ((now.distance(c) + 30.0) / (d.start.distance(c) + 30.0)).clamp(0.25, 4.0);
            live = Some((d.el, Vec2::ZERO, r, false, false));
        } else {
            let raw = (now - d.start) / rect.size();
            let (mv, x, y) = ed.constrain(d.el, raw);
            live = Some((d.el, mv, 1.0, x, y));
        }
        if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            ed.drag = None;
            let (el, mv, r, _, _) = live.take().unwrap();
            if d.resize {
                ed.resize_by(el, r);
            } else {
                ed.move_by(el, mv);
            }
        }
    }
    // the pieces a drag carries along (a text's shapes go with it): (move, size, around)
    let carried = |ed: &Editor, el: El| -> Option<(Vec2, f32, Pos2)> {
        let (lel, mv, r, _, _) = live?;
        let centre = ed.rect_now(lel)?.center();
        if el == lel || (lel.is_text() && ed.link_of(el) == Some(lel)) {
            Some((mv, r, centre))
        } else {
            None
        }
    };

    // the card as drawn, or the bare card with every piece laid over it
    let preview = live.is_some() || ed.waiting() > 0;
    if ed.card.is_some() {
        match (&ed.bare, preview) {
            (Some(bare), true) => {
                p.image(bare.id(), rect, full, Color32::WHITE);
                // shapes under the text
                let mut order: Vec<&Piece> = ed.pieces.iter().filter(|pc| !pc.el.is_text()).collect();
                order.extend(ed.pieces.iter().filter(|pc| pc.el.is_text()));
                for pc in order {
                    if ed.hidden(pc.el) {
                        continue;
                    }
                    let (d, r) = ed.pending(pc.el);
                    let mut dest = scale_about(rect, to_screen(pc.rect).center(), r).translate(d * rect.size());
                    if let Some((mv, lr, centre)) = carried(ed, pc.el) {
                        dest = scale_about(dest, rect.lerp_inside(centre.to_vec2()), lr).translate(mv * rect.size());
                    }
                    p.image(pc.sprite.id(), dest, full, Color32::WHITE);
                }
            }
            _ => {
                if let Some(card) = &ed.card {
                    p.image(card.id(), rect, full, Color32::WHITE);
                }
            }
        }
        // outlines and handles
        for el in ed.els() {
            if ed.hidden(el) {
                continue;
            }
            let Some(b) = ed.rect_now(el) else { continue };
            let mut r = to_screen(b).expand(4.0);
            if let Some((mv, lr, centre)) = carried(ed, el) {
                r = scale_about(r, rect.lerp_inside(centre.to_vec2()), lr).translate(mv * rect.size());
            }
            let hovered = pointer.map(|pp| r.contains(pp)).unwrap_or(false);
            let stroke = if ed.sel == el {
                Stroke::new(2.0_f32, ACCENT)
            } else if hovered {
                Stroke::new(1.0_f32, Color32::from_white_alpha(170))
            } else {
                Stroke::new(1.0_f32, Color32::from_white_alpha(if el.is_text() { 70 } else { 40 }))
            };
            dashed_rect(&p, r, stroke);
            if ed.sel == el {
                for h in handles(r) {
                    let hr = Rect::from_center_size(h, vec2(11.0, 11.0));
                    p.rect_filled(hr, Rounding::same(3.0), ACCENT);
                    p.rect_stroke(hr, Rounding::same(3.0), Stroke::new(2.0_f32, BG));
                }
            }
        }
        if let Some(pp) = pointer {
            if ed.drag.map(|d| d.resize).unwrap_or(false) || (ed.drag.is_none() && on_handle(pp)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            } else if ed.drag.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if hit(ed, frac(pp)).is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        // centre lines while a piece sits on them
        let sits = ed.rect_now(ed.sel).map(|b| ((b.center().x - 0.5).abs() < 0.004, (b.center().y - 0.5).abs() < 0.004));
        let (on_x, on_y) = match live {
            Some((_, _, _, x, y)) => (x || ed.lock_x, y || ed.lock_y),
            None => {
                let (sx, sy) = sits.unwrap_or((false, false));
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
            Some((el, _, r, _, _)) if (r - 1.0).abs() > 0.001 => {
                format!("Resizing the {} · {}%", ed.name(el).to_lowercase(), (ed.num(el, "s") * r as f64).round())
            }
            Some((_, _, _, true, true)) => "Centred".to_string(),
            Some((_, _, _, true, false)) => "Centred across".to_string(),
            Some((_, _, _, false, true)) => "Centred up and down".to_string(),
            Some((el, _, _, _, _)) => format!("Moving the {}", ed.name(el).to_lowercase()),
            None => "Drag to move · drag a corner to resize".to_string(),
        };
        let g = p.layout_no_wrap(hint, egui::FontId::proportional(12.5), Color32::WHITE);
        let hr = Rect::from_min_size(pos2(rect.right() - g.size().x - 30.0, rect.top() + 10.0), g.size() + vec2(20.0, 10.0));
        p.rect_filled(hr, Rounding::same(hr.height() / 2.0), Color32::from_black_alpha(150));
        p.galley(hr.min + vec2(10.0, 5.0), g, Color32::WHITE);
    }
    if busy && ed.card.is_some() {
        let g = p.layout_no_wrap("Drawing the card…".into(), bold(12.5), ON_ACCENT);
        let hr = Rect::from_min_size(rect.left_top() + vec2(10.0, 10.0), g.size() + vec2(20.0, 10.0));
        p.rect_filled(hr, Rounding::same(hr.height() / 2.0), ACCENT);
        p.galley(hr.min + vec2(10.0, 5.0), g, ON_ACCENT);
    }
    if ed.card.is_none() && ed.error.is_none() {
        ui.put(Rect::from_center_size(rect.center(), vec2(32.0, 32.0)), egui::Spinner::new().size(28.0));
    }
    if let Some(e) = &ed.error {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, format!("Preview failed: {e}"), egui::FontId::proportional(14.0), BAD);
    }

    ui.add_space(10.0);
    if let Some(n) = &ed.note {
        ui.label(RichText::new(n).size(13.0).color(WARN));
    }
    muted(
        ui,
        if ed.auto {
            "Drag anything to move it; drag a corner of the selected piece to resize it. The card is drawn again after each change."
        } else {
            "Drag anything to move it; drag a corner of the selected piece to resize it. You see a quick preview – press Redraw to draw the card for real."
        },
    );
}

fn panel(app: &mut App, ed: &mut Editor, ui: &mut egui::Ui, leave: &mut bool) {
    let style = pipeline::style(&ed.style).unwrap().clone();
    caps(ui, "On the card");
    ui.add_space(4.0);
    let els = ed.els();
    egui::ScrollArea::vertical().id_salt("pieces").max_height(250.0).auto_shrink([false, true]).show(ui, |ui| {
        for el in els {
            let on = ed.sel == el;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
            let (bg, fg, edge) = if on { (ACCENT_DIM, ACCENT_HOVER, Color32::from_rgb(90, 69, 18)) } else { (FIELD, TEXT, BORDER) };
            ui.painter().rect(rect, Rounding::same(8.0), bg, Stroke::new(1.0_f32, edge));
            let name = ed.name(el);
            ui.painter().text(
                pos2(rect.left() + 12.0, rect.top() + 14.0),
                egui::Align2::LEFT_CENTER,
                &name,
                bold(13.5),
                if ed.hidden(el) { MUTED } else { fg },
            );
            let sub = if ed.hidden(el) {
                "left out".to_string()
            } else {
                match (el, ed.link_of(el)) {
                    (El::Shape(_), Some(t)) => format!("follows the {}", ed.name(t).to_lowercase()),
                    (El::Shape(_), None) => "moves on its own".into(),
                    (t, _) if !ed.linked_to(t).is_empty() => {
                        let n = ed.linked_to(t).len();
                        format!("{n} shape{} move{} with it", if n == 1 { "" } else { "s" }, if n == 1 { "s" } else { "" })
                    }
                    _ => String::new(),
                }
            };
            ui.painter().text(
                pos2(rect.left() + 12.0, rect.bottom() - 11.0),
                egui::Align2::LEFT_CENTER,
                sub,
                egui::FontId::proportional(11.5),
                MUTED,
            );
            ui.painter().text(
                pos2(rect.right() - 12.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                format!("{}%", ed.num(el, "s").round()),
                egui::FontId::proportional(12.0),
                MUTED,
            );
            if resp.clicked() {
                ed.sel = el;
            }
            ui.add_space(4.0);
        }
    });
    ui.add_space(8.0);
    let sel = ed.sel;
    caps(ui, &ed.name(sel));
    ui.add_space(4.0);
    let busy = ed.render.lock().unwrap().busy;
    let ready = ed.card.is_some() && !busy && ed.rect_now(sel).is_some() && !ed.hidden(sel);
    ui.add_enabled_ui(ready, |ui| {
        let mut size = ed.num(sel, "s") as f32;
        field(ui, &format!("Size · {}%", size.round()), |ui| {
            ui.spacing_mut().slider_width = ui.available_width() - 10.0;
            let r = ui.add(egui::Slider::new(&mut size, 25.0..=300.0).show_value(false));
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                let ratio = size / ed.num(sel, "s") as f32;
                ed.resize_by(sel, ratio);
            }
        });
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 8.0) / 2.0;
            if ui.add_sized(vec2(half, 32.0), egui::Button::new("Centre across").fill(RAISED).rounding(8.0)).clicked() {
                if let Some(b) = ed.rect_now(sel) {
                    ed.move_by(sel, vec2(0.5 - b.center().x, 0.0));
                }
            }
            if ui.add_sized(vec2(half, 32.0), egui::Button::new("Centre up/down").fill(RAISED).rounding(8.0)).clicked() {
                if let Some(b) = ed.rect_now(sel) {
                    ed.move_by(sel, vec2(0.0, 0.5 - b.center().y));
                }
            }
        });
        ui.add_space(4.0);
        if switch(ui, &mut ed.lock_x, "Lock to the middle line (across)").changed() && ed.lock_x {
            if let Some(b) = ed.rect_now(sel) {
                ed.move_by(sel, vec2(0.5 - b.center().x, 0.0));
            }
        }
        if switch(ui, &mut ed.lock_y, "Lock to the middle line (up/down)").changed() && ed.lock_y {
            if let Some(b) = ed.rect_now(sel) {
                ed.move_by(sel, vec2(0.0, 0.5 - b.center().y));
            }
        }
        switch(ui, &mut ed.snap, "Snap to centre");
    });
    if let El::Shape(_) = sel {
        ui.add_space(6.0);
        let current = ed.link_of(sel);
        let label = |ed: &Editor, l: Option<El>| match l {
            Some(t) => format!("Follows the {}", ed.name(t).to_lowercase()),
            None => "Moves on its own".to_string(),
        };
        let mut choice = current;
        egui::ComboBox::from_id_salt("link").width(ui.available_width() - 8.0).selected_text(label(ed, current)).show_ui(ui, |ui| {
            for opt in [Some(El::Title), Some(El::Index), None] {
                if opt.map(|t| ed.piece(t).is_some()).unwrap_or(true) {
                    let text = label(ed, opt);
                    ui.selectable_value(&mut choice, opt, text);
                }
            }
        });
        if choice != current {
            let v = match choice {
                Some(El::Title) => "title",
                Some(El::Index) => "index",
                _ => "none",
            };
            ed.opts.values.insert(sel.key("link"), v.into());
        }
        let mut shown = !ed.hidden(sel);
        if switch(ui, &mut shown, "Show it on the card").changed() {
            if shown {
                ed.opts.values.remove(&sel.key("hide"));
                ed.tidy_shape(sel);
            } else {
                ed.write_link(sel);
                ed.opts.values.insert(sel.key("hide"), "1".into());
            }
            ed.changed();
        }
    }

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
                ed.expect.clear();
                app.save_style_options(&ed.style, CardOptions::default());
                app.toast(format!("{} is back to how it came", style.name), true);
                ed.redraw_now();
            }
        });
        ui.add_space(6.0);
        let changed = ["x", "y", "s", "hide"].iter().any(|w| ed.opts.values.contains_key(&sel.key(w)));
        ui.add_enabled_ui(changed, |ui| {
            let label = format!("Put the {} back", ed.name(sel).to_lowercase());
            if ui.add_sized(vec2(full, 36.0), egui::Button::new(label).fill(RAISED).rounding(8.0)).clicked() {
                for w in ["x", "y", "s", "hide", "link"] {
                    ed.opts.values.remove(&sel.key(w));
                }
                ed.changed();
                ed.redraw_now();
            }
        });
        ui.add_space(6.0);
        if ui.add_sized(vec2(full, 36.0), egui::Button::new("Back to Card styles").fill(RAISED).rounding(8.0)).clicked() {
            *leave = true;
        }
    });
}

fn dashed_line(p: &egui::Painter, a: Pos2, b: Pos2, s: Stroke) {
    p.extend(egui::Shape::dashed_line(&[a, b], s, 8.0, 6.0));
}

fn dashed_rect(p: &egui::Painter, r: Rect, s: Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&pts, s, 6.0, 4.0));
}

// ------------------------------------------------------------------------------------ drawing

fn start_render(app: &mut App, ed: &mut Editor, ctx: &egui::Context) {
    let Some(t) = ed.wanted else { return };
    if t.elapsed() < Duration::from_millis(350) || ed.drag.is_some() {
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
    // what each move should do, to check against the drawing
    if ed.correcting == 0 {
        ed.expect = ed
            .els()
            .into_iter()
            .filter_map(|el| {
                let (d, grow) = ed.pending(el);
                let from = ed.piece(el)?.rect;
                let get = |o: &CardOptions, w: &str| o.values.get(&el.key(w)).cloned();
                (d.length() > 0.002 || (grow - 1.0).abs() > 0.01)
                    .then(|| Expect { el, from, want: d, grow, before: (get(&ed.drawn, "x"), get(&ed.drawn, "y")) })
            })
            .collect();
    }
    let generation = ed.generation;
    let settings = app.settings.clone();
    let style = ed.style.clone();
    let opts = ed.opts.clone();
    let block = ed.block();
    let ep = if app.settings.plex_ready() { super::styles_page::preview_episode(app) } else { None };
    let slot = ed.render.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = draw_all(&settings, &style, &opts, block, ep.as_ref().map(|(s, e)| (s, e)));
        let mut st = slot.lock().unwrap();
        st.busy = false;
        st.done = Some((generation, r, opts));
        ctx.request_repaint();
    });
}

fn take_render(ed: &mut Editor, ctx: &egui::Context) {
    let done = ed.render.lock().unwrap().done.take();
    let Some((generation, r, opts)) = done else { return };
    if generation != ed.generation {
        return;
    }
    match r {
        Err(e) => ed.error = Some(e),
        Ok(shots) => {
            ed.error = None;
            ed.drawn = opts;
            let load = |name: String, img: egui::ColorImage| ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
            ed.card = shots.card.map(|i| load("ed-card".into(), i));
            ed.bare = shots.bare.map(|i| load("ed-bare".into(), i));
            ed.pieces = shots
                .pieces
                .into_iter()
                .enumerate()
                .map(|(i, (el, rect, img))| Piece { el, rect, sprite: load(format!("ed-piece-{i}"), img) })
                .collect();
            if !ed.els().contains(&ed.sel) {
                ed.sel = ed.els().first().copied().unwrap_or(El::Title);
            }
            check(ed);
        }
    }
}

/// Did each move come out where it was meant to? A piece a style can't move that way has the
/// move undone; resized text that grew from one side is put back where it was meant to be.
fn check(ed: &mut Editor) {
    // while putting resized text right, the same expectations are checked again
    let expect = if ed.correcting > 0 { std::mem::take(&mut ed.expect) } else { std::mem::take(&mut ed.expect) };
    let tries_left = ed.correcting;
    ed.correcting = 0;
    let mut keep = Vec::new();
    let mut notes = Vec::new();
    let mut again = false;
    let restore = |v: &Option<String>| v.as_ref().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    for e in expect {
        let name = ed.name(e.el).to_lowercase();
        let Some(now) = ed.piece(e.el).map(|p| p.rect) else {
            if ed.hidden(e.el) {
                continue;
            }
            // gone from the card: moved outside the space the style draws it in
            notes.push(format!("The {name} can't go there in this style – that move was undone."));
            ed.set_num(e.el, "x", restore(&e.before.0));
            ed.set_num(e.el, "y", restore(&e.before.1));
            again = true;
            continue;
        };
        let got = now.center() - e.from.center();
        if tries_left > 0 || (e.want.length() <= 0.002) {
            // only a resize (or a correction): put the text's size and middle where meant
            if tries_left != 1 {
                if fit_text(ed, &e, now) {
                    ed.correcting = if tries_left == 0 { 2 } else { tries_left - 1 };
                    again = true;
                    keep.push(e);
                }
            }
            continue;
        }
        let mut stuck = Vec::new();
        if e.want.x.abs() > 0.01 && (got.x / e.want.x) < 0.3 {
            stuck.push("across");
        }
        if e.want.y.abs() > 0.01 && (got.y / e.want.y) < 0.3 {
            stuck.push("up and down");
        }
        if !stuck.is_empty() {
            notes.push(format!("This style keeps its {name} where it is {} – that move was undone.", stuck.join(" or ")));
            if stuck.contains(&"across") {
                ed.set_num(e.el, "x", restore(&e.before.0));
            }
            if stuck.contains(&"up and down") {
                ed.set_num(e.el, "y", restore(&e.before.1));
            }
            again = true;
        } else if fit_text(ed, &e, now) {
            ed.correcting = 2;
            again = true;
            keep.push(e);
        }
    }
    ed.expect = keep;
    if !notes.is_empty() {
        ed.note = Some(notes.join(" "));
    }
    if again {
        ed.redraw_now();
    }
}

fn draw_all(
    s: &crate::settings::Settings,
    style: &str,
    opts: &CardOptions,
    block: bool,
    ep: Option<(&crate::library::Series, &crate::library::Episode)>,
) -> Result<Shots, String> {
    let dir = crate::paths::temp_dir();
    let size = format!("{W}x{H}");
    let file = |n: &str| dir.join(format!("editor-{n}.png"));
    let shapes_drawn = engine::preview_at(s, style, opts, ep, &file("card"), &size)?;
    let shapes = if block { 0 } else { shapes_drawn.min(MAX_SHAPES) };
    // the other drawings: (name, options)
    let mut jobs: Vec<(String, CardOptions)> = Vec::new();
    // text drawn see-through, so everything the style sizes around it stays as it is
    let mut no_title = opts.clone();
    no_title.values.insert("ftc_title_hide".into(), "1".into());
    jobs.push(("nt".into(), no_title));
    let mut no_index = opts.clone();
    no_index.values.insert("ftc_index_hide".into(), "1".into());
    jobs.push(("ni".into(), no_index));
    let mut bare = opts.clone();
    bare.values.insert("ftc_title_hide".into(), "1".into());
    bare.values.insert("ftc_index_hide".into(), "1".into());
    for n in 0..shapes {
        let mut o = opts.clone();
        o.values.insert(format!("ftc_shape{n}_hide"), "1".into());
        jobs.push((format!("s{n}"), o));
        bare.values.insert(format!("ftc_shape{n}_hide"), "1".into());
    }
    jobs.push(("bare".into(), bare));
    // a few at a time
    for chunk in jobs.chunks(3) {
        std::thread::scope(|sc| {
            for (name, o) in chunk {
                let f = file(name);
                let _ = std::fs::remove_file(&f);
                let size = &size;
                sc.spawn(move || {
                    let _ = engine::preview_at(s, style, o, ep, &f, size);
                });
            }
        });
    }
    let card = image::open(file("card")).map_err(|e| format!("couldn't read the preview ({e})"))?.to_rgba8();
    let (w, h) = card.dimensions();
    let other = |n: &str| image::open(file(n)).ok().map(|i| i.to_rgba8()).filter(|i| i.dimensions() == (w, h));
    // how much each pixel differs from the card
    let diff = |o: &image::RgbaImage| -> Vec<u8> {
        card.pixels()
            .zip(o.pixels())
            .map(|(p, q)| (0..3).map(|k| (p[k] as i32 - q[k] as i32).unsigned_abs()).max().unwrap_or(0).min(255) as u8)
            .collect()
    };
    let mut shots = Shots::default();
    // shapes first: their pixels are left out of the text
    let mut shape_masks: Vec<(El, Vec<u8>)> = Vec::new();
    for n in 0..shapes {
        if let Some(o) = other(&format!("s{n}")) {
            shape_masks.push((El::Shape(n), diff(&o)));
        }
    }
    let mut text_masks: Vec<(El, Vec<u8>)> = Vec::new();
    // where any text is (to keep it out of the shapes' pictures)
    let mut any_text = vec![0u8; (w * h) as usize];
    for (el, n) in [(El::Title, "nt"), (El::Index, "ni")] {
        if let Some(o) = other(n) {
            let mut d = diff(&o);
            for (_, m) in &shape_masks {
                for (a, b) in d.iter_mut().zip(m.iter()) {
                    if *b > 40 {
                        *a = 0;
                    }
                }
            }
            for (a, b) in any_text.iter_mut().zip(d.iter()) {
                *a = (*a).max(*b);
            }
            text_masks.push((el, d));
        }
    }
    for (el, mask) in text_masks.into_iter().chain(shape_masks) {
        let (mut l, mut t, mut r, mut b) = (u32::MAX, u32::MAX, 0, 0);
        let mut count = 0u32;
        let mut sprite = image::RgbaImage::new(w, h);
        let shape = !el.is_text();
        for (i, d) in mask.iter().enumerate() {
            let (x, y) = (i as u32 % w, i as u32 / w);
            if *d > 14 {
                let p = card.get_pixel(x, y).0;
                sprite.put_pixel(x, y, image::Rgba([p[0], p[1], p[2], ((*d as u32 - 14) * 5).min(255) as u8]));
            }
            if shape && any_text[i] > 40 {
                // text drawn on this shape: fill with the shape's own colour from beside the
                // letters (when the shape is there on both sides), so the letters don't move with it
                let side = |step: i64| -> Option<[u8; 4]> {
                    let mut xx = x as i64;
                    for _ in 0..80 {
                        xx += step;
                        if xx < 0 || xx >= w as i64 {
                            return None;
                        }
                        let j = (y * w) as usize + xx as usize;
                        if any_text[j] <= 14 {
                            return (mask[j] > 40).then(|| card.get_pixel(xx as u32, y).0);
                        }
                    }
                    None
                };
                match (side(-1), side(1)) {
                    (Some(f), Some(_)) => sprite.put_pixel(x, y, image::Rgba([f[0], f[1], f[2], 255])),
                    _ => sprite.put_pixel(x, y, image::Rgba([0, 0, 0, 0])),
                }
            }
            if *d > 40 {
                count += 1;
                l = l.min(x);
                t = t.min(y);
                r = r.max(x);
                b = b.max(y);
            }
        }
        if count < 20 {
            continue;
        }
        let rect = Rect::from_min_max(
            pos2(l as f32 / w as f32, t as f32 / h as f32),
            pos2((r + 1) as f32 / w as f32, (b + 1) as f32 / h as f32),
        );
        shots.pieces.push((el, rect, to_color(&sprite)));
    }
    shots.bare = other("bare").map(|i| to_color(&i));
    shots.card = Some(to_color(&card));
    Ok(shots)
}

fn to_color(i: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw())
}

/// A resized piece doesn't always come out the size asked for (styles fit text in their own
/// way, and some size a box from its text, so it grows twice), and text grows from the side the
/// style lines it up on: set its size and middle to what was meant. Returns whether anything
/// had to change.
fn fit_text(ed: &mut Editor, e: &Expect, now: Rect) -> bool {
    let mut changed = false;
    let meant_w = e.from.width() * e.grow;
    if (e.grow - 1.0).abs() > 0.01 && now.width() > 0.001 {
        // a small step at a time: a measurement can be off
        let off = (meant_w / now.width()).clamp(0.75, 1.35);
        if (off - 1.0).abs() > 0.06 {
            let s = (ed.num(e.el, "s") * off as f64).clamp(20.0, 400.0);
            ed.set_num(e.el, "s", s);
            changed = true;
        }
    }
    let off = (e.from.center() + e.want) - now.center();
    if off.length() > 0.006 {
        let x = ed.num(e.el, "x") + (off.x * 3200.0) as f64;
        let y = ed.num(e.el, "y") + (off.y * 1800.0) as f64;
        ed.set_num(e.el, "x", x);
        ed.set_num(e.el, "y", y);
        changed = true;
    }
    changed
}

