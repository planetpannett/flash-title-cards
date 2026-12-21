//! The style editor: move, resize, recolour and change the font of a style's pieces – each line
//! of the title, the season text, the episode text, and the boxes, bars and lines it draws.
//! Click a piece, shift-click to add more, or drag a box round several; the picked pieces move,
//! resize and change together. Text snaps to the centre lines and can be locked to them, boxes
//! follow their text, changes can be undone and redone, and the style can be put back to how it
//! came.
//!
//! How it works on every style: the card is drawn as it is, without each piece, and with
//! nothing at all. Where the card differs from "without the first line of the title" is that
//! line, and so on, so each piece can be lifted off and moved or resized over the bare card
//! straight away. The card is drawn for real when you press Redraw (or after each change, with
//! Redraw automatically on). The changes are saved as `ftc_<piece>_x/y/s/hide/fill/font` (pieces:
//! `title`, `line0`…, `season`, `episode`, `index`) and `ftc_shape<n>_x/y/s/hide/fill/link`
//! (pixels on the 3200×1800 canvas, sizes in percent).
use crate::library::Library;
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
/// how many changes Undo can go back
const HISTORY: usize = 100;

/// One piece of the card: a piece of text (by its key: title, line0, season, episode, index)
/// or a shape the style draws
#[derive(Clone, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum El {
    Text(String),
    Shape(usize),
}

impl El {
    fn key(&self, what: &str) -> String {
        match self {
            El::Text(k) => format!("ftc_{k}_{what}"),
            El::Shape(n) => format!("ftc_shape{n}_{what}"),
        }
    }
    fn is_text(&self) -> bool {
        matches!(self, El::Text(_))
    }
    fn order(&self) -> (usize, usize) {
        match self {
            El::Text(k) if k == "title" => (0, 0),
            El::Text(k) if k.starts_with("line") => (0, 1 + k[4..].parse::<usize>().unwrap_or(0)),
            El::Text(k) if k == "season" => (1, 0),
            El::Text(k) if k == "episode" => (1, 1),
            El::Text(_) => (1, 2),
            El::Shape(n) => (2, *n),
        }
    }
}

/// One piece of the card, as last drawn
struct Piece {
    el: El,
    /// where it is, as shares of the card
    rect: Rect,
    sprite: egui::TextureHandle,
    /// its colour as drawn (for showing in the panel)
    colour: Color32,
}

/// What a finished set of drawings gives the editor
#[derive(Default)]
pub struct Shots {
    pub card: Option<egui::ColorImage>,
    pub bare: Option<egui::ColorImage>,
    pub pieces: Vec<(El, Rect, egui::ColorImage, Color32)>,
    /// how busy the episode's own picture is (what Put the title in a clear spot looks at)
    pub busy: Option<crate::clearspot::BusyMap>,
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

#[derive(Clone)]
enum DragKind {
    Move,
    Resize,
    /// the title's box made narrower or wider (its words wrap to fit): from the right side or
    /// the left, and the box's width when the drag started
    Width { right: bool, from: f32 },
    /// picking pieces with a box; `base` = what was picked before (shift)
    Marquee { base: Vec<El> },
}

#[derive(Clone)]
struct Drag {
    start: Pos2,
    kind: DragKind,
}

pub struct Editor {
    pub style: String,
    pub opts: CardOptions,
    /// the options the card on screen was drawn with
    drawn: CardOptions,
    /// draw the card again after every change
    pub auto: bool,
    sel: Vec<El>,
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
    /// drawings left that only put resized pieces right
    correcting: u8,
    note: Option<String>,
    /// the options after each change, for Undo and Redo
    history: Vec<CardOptions>,
    /// how busy the card's picture is, and whether it's shown
    busy_map: Option<crate::clearspot::BusyMap>,
    show_spots: bool,
    hpos: usize,
    /// Sticker Cut: fixing the cut-out instead of moving text
    pub cut_mode: bool,
    pub cut: Option<super::cutout_edit::CutEdit>,
    /// opened from a card (Edit style): its series, episode and name, for Save and remake
    pub from_card: Option<(String, String, String)>,
    /// opened from a card: Save goes to that card only (its episode's own options) rather than
    /// the whole style
    pub card_only: bool,
}

pub fn kind_of(r: Option<Rect>) -> &'static str {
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

fn union(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects.reduce(|a, b| a.union(b))
}

impl Editor {
    pub fn new(style: &str, opts: CardOptions) -> Editor {
        Editor {
            style: style.to_string(),
            drawn: opts.clone(),
            history: vec![opts.clone()],
            hpos: 0,
            opts,
            auto: false,
            sel: Vec::new(),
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
            busy_map: None,
            show_spots: false,
            cut_mode: false,
            cut: None,
            from_card: None,
            card_only: false,
        }
    }

    /// The title's box width (a share of the card): set in the editor, else as drawn
    fn title_box_width(&self) -> f32 {
        if let Some(w) = self.opts.values.get("ftc_title_w").and_then(|v| v.parse::<f32>().ok()) {
            return w / 100.0;
        }
        let title: Vec<El> = self.els().into_iter().filter(|e| matches!(e, El::Text(k) if k == "title" || k.starts_with("line"))).collect();
        union(title.iter().filter_map(|e| self.rect_now(e))).map(|r| r.width()).unwrap_or(0.35)
    }

    fn block(&self) -> bool {
        pipeline::moves_as_block(&self.style)
    }

    fn piece(&self, el: &El) -> Option<&Piece> {
        self.pieces.iter().find(|p| &p.el == el)
    }

    /// every piece: as drawn, and those left out (so they can be shown again)
    fn els(&self) -> Vec<El> {
        let mut v: Vec<El> = self.pieces.iter().map(|p| p.el.clone()).collect();
        for (k, val) in &self.opts.values {
            if val != "1" || !k.ends_with("_hide") {
                continue;
            }
            let name = &k[4..k.len() - 5];
            let el = match name.strip_prefix("shape").and_then(|n| n.parse().ok()) {
                Some(n) => El::Shape(n),
                None => El::Text(name.to_string()),
            };
            if !v.contains(&el) {
                v.push(el);
            }
        }
        v.sort_by_key(|e| e.order());
        v
    }

    fn name(&self, el: &El) -> String {
        match el {
            El::Text(k) if k == "title" && self.block() => "Text panel".into(),
            El::Text(k) if k == "title" => "Title".into(),
            El::Text(k) if k.starts_with("line") => format!("Title – line {}", k[4..].parse::<usize>().unwrap_or(0) + 1),
            El::Text(k) if k == "season" => "Season text".into(),
            El::Text(k) if k == "episode" => "Episode text".into(),
            El::Text(_) => "Season and episode text".into(),
            El::Shape(_) => {
                let kind = kind_of(self.piece(el).map(|p| p.rect));
                let before = self
                    .els()
                    .into_iter()
                    .filter(|e| matches!(e, El::Shape(_)))
                    .take_while(|e| e != el)
                    .filter(|e| kind_of(self.piece(e).map(|p| p.rect)) == kind)
                    .count();
                if before == 0 {
                    kind.to_string()
                } else {
                    format!("{kind} {}", before + 1)
                }
            }
        }
    }

    fn group(&self, el: &El) -> &'static str {
        match el {
            El::Text(k) if k == "title" || k.starts_with("line") => "Title",
            El::Text(_) => "Season/episode",
            El::Shape(_) => "Shape",
        }
    }

    fn num(&self, el: &El, what: &str) -> f64 {
        self.opts.values.get(&el.key(what)).and_then(|v| v.trim().parse().ok()).unwrap_or(if what == "s" { 100.0 } else { 0.0 })
    }

    fn set_num(&mut self, el: &El, what: &str, v: f64) {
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

    fn text_value(&self, el: &El, what: &str) -> Option<String> {
        self.opts.values.get(&el.key(what)).cloned().filter(|v| !v.trim().is_empty())
    }

    fn set_text_value(&mut self, el: &El, what: &str, v: Option<String>) {
        match v.filter(|v| !v.trim().is_empty()) {
            Some(v) => {
                self.opts.values.insert(el.key(what), v);
                if let El::Shape(_) = el {
                    self.write_link(el);
                }
            }
            None => {
                self.opts.values.remove(&el.key(what));
                self.tidy_shape(el);
            }
        }
    }

    /// a shape with nothing changed keeps no settings (not even its link)
    fn tidy_shape(&mut self, el: &El) {
        if let El::Shape(_) = el {
            let untouched = ["x", "y", "s", "hide", "fill"].iter().all(|w| !self.opts.values.contains_key(&el.key(w)));
            if untouched {
                self.opts.values.remove(&el.key("link"));
            }
        }
    }

    fn hidden(&self, el: &El) -> bool {
        self.opts.values.get(&el.key("hide")).map(|v| v == "1").unwrap_or(false)
    }

    /// the text a shape follows: chosen by you, or (until you choose) the text it sits around
    fn link_of(&self, el: &El) -> Option<El> {
        let El::Shape(_) = el else { return None };
        match self.opts.values.get(&el.key("link")).map(|s| s.as_str()) {
            Some("none") => None,
            Some(k) => Some(El::Text(k.to_string())),
            None => {
                let r = self.piece(el)?.rect;
                if r.width() > 0.8 {
                    return None; // full-width bars stay put
                }
                self.pieces
                    .iter()
                    .filter(|p| p.el.is_text())
                    .filter_map(|p| {
                        let i = p.rect.intersect(r);
                        (i.is_positive() && i.area() > 0.3 * p.rect.area().min(r.area())).then(|| (p.el.clone(), i.area()))
                    })
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|x| x.0)
            }
        }
    }

    /// write down a shape's link (so the card is drawn knowing it)
    fn write_link(&mut self, shape: &El) {
        let v = match self.link_of(shape) {
            Some(El::Text(k)) => k,
            _ => "none".to_string(),
        };
        self.opts.values.insert(shape.key("link"), v);
    }

    /// the pieces given, and the shapes that follow any text among them
    fn with_links(&self, els: &[El]) -> Vec<El> {
        let mut v: Vec<El> = els.to_vec();
        for e in self.els() {
            if let Some(t) = self.link_of(&e) {
                if els.contains(&t) && !v.contains(&e) {
                    v.push(e);
                }
            }
        }
        v
    }

    /// What's changed since the card on screen was drawn: (move as shares of the card, size ratio)
    fn pending(&self, el: &El) -> (Vec2, f32) {
        let get = |o: &CardOptions, w: &str| -> f64 {
            o.values.get(&el.key(w)).and_then(|v| v.trim().parse().ok()).unwrap_or(if w == "s" { 100.0 } else { 0.0 })
        };
        let dx = (get(&self.opts, "x") - get(&self.drawn, "x")) / 3200.0;
        let dy = (get(&self.opts, "y") - get(&self.drawn, "y")) / 1800.0;
        let r = get(&self.opts, "s") / get(&self.drawn, "s").max(1.0);
        (vec2(dx as f32, dy as f32), r as f32)
    }

    /// where a piece is now (with changes not drawn yet)
    fn rect_now(&self, el: &El) -> Option<Rect> {
        let p = self.piece(el)?;
        let (d, r) = self.pending(el);
        Some(scale_rect(p.rect, r).translate(d))
    }

    /// the frame round the picked pieces
    fn sel_rect(&self) -> Option<Rect> {
        union(self.sel.iter().filter(|e| !self.hidden(e)).filter_map(|e| self.rect_now(e)))
    }

    /// Move pieces (and the shapes that follow their text) by a share of the card
    fn move_els(&mut self, els: &[El], d: Vec2) {
        if d.x.abs() < 0.0005 && d.y.abs() < 0.0005 {
            return;
        }
        for e in self.with_links(els) {
            if let El::Shape(_) = e {
                self.write_link(&e);
            }
            let x = self.num(&e, "x") + (d.x * 3200.0) as f64;
            let y = self.num(&e, "y") + (d.y * 1800.0) as f64;
            self.set_num(&e, "x", x);
            self.set_num(&e, "y", y);
        }
        self.changed();
    }

    /// Resize pieces by `r` around the middle of them all (each keeps its place around it)
    fn resize_els(&mut self, els: &[El], r: f32) {
        if (r - 1.0).abs() < 0.005 {
            return;
        }
        let all = self.with_links(els);
        let Some(centre) = union(els.iter().filter_map(|e| self.rect_now(e))).map(|b| b.center()) else { return };
        for e in all {
            if let El::Shape(_) = e {
                self.write_link(&e);
            }
            if let Some(b) = self.rect_now(&e) {
                let c = b.center();
                let moved = centre + (c - centre) * r - c;
                let x = self.num(&e, "x") + (moved.x * 3200.0) as f64;
                let y = self.num(&e, "y") + (moved.y * 1800.0) as f64;
                self.set_num(&e, "x", x);
                self.set_num(&e, "y", y);
            }
            let s = (self.num(&e, "s") * r as f64).clamp(20.0, 400.0);
            self.set_num(&e, "s", s);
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
        if self.opts == self.drawn {
            return 0;
        }
        let n = self
            .els()
            .into_iter()
            .filter(|e| {
                let (d, r) = self.pending(e);
                let o = |o: &CardOptions, w: &str| o.values.get(&e.key(w)).cloned();
                d.length() > 0.0005
                    || (r - 1.0).abs() > 0.005
                    || ["hide", "fill", "font"].iter().any(|w| o(&self.opts, w) != o(&self.drawn, w))
            })
            .count();
        n.max(1)
    }

    /// whether the card on screen can't show the changes in its quick preview (colours, fonts,
    /// pieces left out or shown again)
    fn needs_drawing(&self) -> bool {
        self.els().iter().any(|e| {
            let o = |o: &CardOptions, w: &str| o.values.get(&e.key(w)).cloned();
            ["fill", "font"].iter().any(|w| o(&self.opts, w) != o(&self.drawn, w))
        })
    }

    /// The move a drag of `d` becomes once snapping and locks have had their say
    fn constrain(&self, d: Vec2) -> (Vec2, bool, bool) {
        let Some(b) = self.sel_rect() else { return (d, false, false) };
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

    pub fn redraw_now(&mut self) {
        self.wanted = Some(Instant::now() - Duration::from_secs(5));
    }

    /// Remember the options after a change (for Undo); corrections the editor makes itself
    /// replace the last step rather than adding one
    fn record(&mut self) {
        if self.drag.is_some() || self.history.get(self.hpos) == Some(&self.opts) {
            return;
        }
        if self.correcting > 0 && self.hpos > 0 {
            self.history[self.hpos] = self.opts.clone();
            return;
        }
        self.history.truncate(self.hpos + 1);
        self.history.push(self.opts.clone());
        if self.history.len() > HISTORY {
            self.history.remove(0);
        }
        self.hpos = self.history.len() - 1;
    }

    fn can_undo(&self) -> bool {
        self.hpos > 0
    }

    fn can_redo(&self) -> bool {
        self.hpos + 1 < self.history.len()
    }

    fn undo(&mut self) {
        if self.can_undo() {
            self.hpos -= 1;
            self.go_to_history();
        }
    }

    fn redo(&mut self) {
        if self.can_redo() {
            self.hpos += 1;
            self.go_to_history();
        }
    }

    fn go_to_history(&mut self) {
        self.opts = self.history[self.hpos].clone();
        self.expect.clear();
        self.correcting = 0;
        self.note = None;
        if self.auto || self.needs_drawing() {
            self.redraw_now();
        }
    }

}

/// Open the editor for a style with the options being worked on
/// Edit style, from a card's right-click menu: the card's own style in Move text, on that
/// episode's picture (Sticker Cut also gets its Cut-out tab there)
pub fn open_for_card(app: &mut App, series: &str, ep: Option<&str>) {
    let cfg = app.lib.config_for(series);
    let (style, _) = match ep {
        Some(k) => engine::options_for(&app.settings, &cfg, k),
        None => engine::style_and_options(&app.settings, &cfg),
    };
    app.selected = Some(series.to_string());
    app.preview_ep = ep.map(str::to_string);
    app.style_sel = style.clone();
    let name = match (app.lib.find(series), ep) {
        (Some(s), Some(k)) => s.episodes.iter().find(|e| e.key == k).map(|e| format!("{} S{:02}E{:02}", s.title, e.season, e.episode)),
        _ => None,
    };
    open(app, &style);
    if let (Some(k), Some(n)) = (ep, name) {
        let card = (series.to_string(), k.to_string(), n);
        let own = card_saved(app, &card);
        if let Some(ed) = app.editor.as_mut() {
            ed.from_card = Some(card);
            // starts on This card only, showing the card as it's made now
            ed.card_only = true;
            ed.opts = own;
            ed.redraw_now();
        }
    }
}

/// A series' design (its own copy of its style's settings)
pub fn series_saved(app: &App, series: &str) -> CardOptions {
    engine::style_and_options(&app.settings, &app.lib.config_for(series)).1
}

/// Save the editor's changes as a series' design
pub fn save_series_design(app: &mut App, series: &str, style: &str, opts: &CardOptions) {
    let (k, st, o) = (series.to_string(), style.to_string(), opts.clone());
    match crate::library::Library::update(|l| {
        let c = l.config.entry(k.clone()).or_default();
        c.style = Some(st.clone());
        c.options = Some(o.clone());
    }) {
        Ok(lib) => app.set_lib(lib),
        Err(e) => app.toast(e, false),
    }
}

/// The options a card is made with now (the series' and the episode's own)
pub fn card_saved(app: &App, card: &(String, String, String)) -> CardOptions {
    let cfg = app.lib.config_for(&card.0);
    engine::options_for(&app.settings, &cfg, &card.1).1
}

/// Keys an episode's own options can hold that aren't layout (kept when its layout is saved
/// or cleared)
const NOT_LAYOUT: [&str; 4] = ["ftc_style", "ftc_design", "ftc_position", "ftc_own_layout"];

/// Save the editor's changes for one card only: what differs from the series goes into the
/// episode's own options, listed in `ftc_own_layout` so it can be taken out again
pub fn save_card_layout(app: &mut App, card: &(String, String, String), opts: &CardOptions) {
    let cfg = app.lib.config_for(&card.0);
    // the series' options, without this episode's own layout
    let mut bare = cfg.clone();
    if let Some(eo) = bare.episode_options.get_mut(&card.1) {
        for k in eo.values.get("ftc_own_layout").cloned().unwrap_or_default().split(',').filter(|k| !k.is_empty()) {
            eo.values.remove(k);
        }
    }
    let base = engine::options_for(&app.settings, &bare, &card.1).1;
    let diff: Vec<(String, String)> = opts.values.iter().filter(|(k, v)| !NOT_LAYOUT.contains(&k.as_str()) && base.values.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    let (sk, ek) = (card.0.clone(), card.1.clone());
    let _ = Library::update(|l| {
        let c = l.config.entry(sk.clone()).or_default();
        let eo = c.episode_options.entry(ek.clone()).or_default();
        for k in eo.values.get("ftc_own_layout").cloned().unwrap_or_default().split(',').filter(|k| !k.is_empty()) {
            eo.values.remove(k);
        }
        eo.values.remove("ftc_own_layout");
        if !diff.is_empty() {
            for (k, v) in &diff {
                eo.values.insert(k.clone(), v.clone());
            }
            eo.values.insert("ftc_own_layout".into(), diff.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(","));
        }
        if eo.values.is_empty() {
            c.episode_options.remove(&ek);
        }
    });
    app.lib = Library::load();
}

/// Whether a card has text moved for it alone
pub fn has_own_layout(lib: &Library, series: &str, ep: &str) -> bool {
    lib.config.get(series).and_then(|c| c.episode_options.get(ep)).map(|o| o.values.contains_key("ftc_own_layout")).unwrap_or(false)
}

/// Back to the style's layout: the card's own text moves go
pub fn clear_own_layout(app: &mut App, series: &str, ep: &str) {
    let (sk, ek) = (series.to_string(), ep.to_string());
    let _ = Library::update(|l| {
        if let Some(c) = l.config.get_mut(&sk) {
            if let Some(eo) = c.episode_options.get_mut(&ek) {
                for k in eo.values.get("ftc_own_layout").cloned().unwrap_or_default().split(',').filter(|k| !k.is_empty()) {
                    eo.values.remove(k);
                }
                eo.values.remove("ftc_own_layout");
                if eo.values.is_empty() {
                    c.episode_options.remove(&ek);
                }
            }
        }
    });
    app.lib = Library::load();
    app.toast("Back to the style's layout – make the card again to see it".to_string(), true);
}

/// ◀ episode ▶ above the card in the Text tab: draw the layout on other episodes of the series.
/// Opened from a card on This card only, moving on is held while there are unsaved changes.
fn text_stepper(app: &mut App, ed: &mut Editor, ui: &mut egui::Ui) {
    let eps: Vec<(String, String)> = app
        .selected
        .as_ref()
        .and_then(|k| app.lib.find(k))
        .map(|s| s.episodes.iter().filter(|e| e.season > 0).map(|e| (e.key.clone(), format!("S{:02}E{:02} · {}", e.season, e.episode, e.title))).collect())
        .unwrap_or_default();
    if eps.is_empty() {
        return;
    }
    let now = super::styles_page::preview_episode(app).map(|(_, e)| e.key);
    let at = now.as_ref().and_then(|k| eps.iter().position(|(ek, _)| ek == k));
    let held = ed.card_only && ed.from_card.as_ref().map(|c| ed.opts != card_saved(app, c)).unwrap_or(false);
    let mut go: Option<String> = None;
    ui.horizontal(|ui| {
        let tip = if held { "Save first (these changes are for this card only)" } else { "The episode before" };
        if ui.add_enabled(!held && at.map(|i| i > 0).unwrap_or(false), egui::Button::new("◀").fill(RAISED).rounding(7.0).min_size(vec2(32.0, 28.0))).on_hover_text(tip).on_disabled_hover_text(tip).clicked() {
            go = at.map(|i| eps[i - 1].0.clone());
        }
        let shown = at.map(|i| eps[i].1.clone()).unwrap_or_else(|| "Pick an episode".into());
        ui.add_enabled_ui(!held, |ui| {
            egui::ComboBox::from_id_salt("text_episode").width(320.0).selected_text(shown).show_ui(ui, |ui| {
                for (k, label) in &eps {
                    if ui.selectable_label(Some(k) == now.as_ref(), label).clicked() {
                        go = Some(k.clone());
                    }
                }
            });
        });
        if ui.add_enabled(!held && at.map(|i| i + 1 < eps.len()).unwrap_or(false), egui::Button::new("▶").fill(RAISED).rounding(7.0).min_size(vec2(32.0, 28.0))).on_hover_text(if held { "Save first (these changes are for this card only)" } else { "The next episode" }).clicked() {
            go = at.map(|i| eps[i + 1].0.clone());
        }
    });
    ui.add_space(6.0);
    if let Some(k) = go {
        app.preview_ep = Some(k.clone());
        // opened from a card: that episode's card is the one being edited now
        if let Some(c) = ed.from_card.clone() {
            let name = eps.iter().find(|(ek, _)| ek == &k).map(|(_, l)| l.split(" · ").next().unwrap_or("").to_string()).unwrap_or_default();
            let title = app.lib.find(&c.0).map(|s| s.title.clone()).unwrap_or_default();
            let card = (c.0.clone(), k.clone(), format!("{title} {name}"));
            if ed.card_only {
                ed.opts = card_saved(app, &card);
            }
            ed.from_card = Some(card);
        }
        ed.cut = None;
        ed.redraw_now();
        app.preview_wanted = Some(Instant::now());
    }
}

/// Make the card the editor was opened from again (queued if something's already running)
pub fn remake_card(app: &mut App, ctx: &egui::Context, card: &(String, String, String)) {
    let job = crate::queue::Job::Make { series: card.0.clone(), season: None, episodes: vec![card.1.clone()], remake: true };
    app.queue_job(ctx, &card.2, "Make this card again", job);
}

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
    // Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) when no text box is being typed in
    if ctx.memory(|m| m.focused().is_none()) {
        let (undo, redo) = ctx.input(|i| {
            let z = i.modifiers.command && i.key_pressed(egui::Key::Z);
            (z && !i.modifiers.shift, (z && i.modifiers.shift) || (i.modifiers.command && i.key_pressed(egui::Key::Y)))
        });
        if ed.cut_mode {
            if let Some(c) = ed.cut.as_mut() {
                if undo {
                    c.undo();
                } else if redo {
                    c.redo();
                }
            }
        } else if undo {
            ed.undo();
        } else if redo {
            ed.redo();
        }
    }
    let mut leave = false;
    egui::SidePanel::right("editor_panel")
        .exact_width(350.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(SIDE).inner_margin(18.0).stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))))
        .show(ctx, |ui| panel(app, &mut ed, ui, &mut leave));
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::symmetric(24.0, 18.0)))
        .show(ctx, |ui| canvas(app, &mut ed, ui));
    ed.record();
    start_render(app, &mut ed, ctx);
    // the working options are kept for the Card styles page, saved or not (not a card's own)
    if !ed.card_only {
        app.style_opts.insert(ed.style.clone(), ed.opts.clone());
    }
    if leave {
        app.page = Page::Styles;
        app.preview_wanted = Some(Instant::now());
    } else {
        app.editor = Some(ed);
    }
}

fn tool_button(ui: &mut egui::Ui, label: &str, enabled: bool, tip: &str) -> bool {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(label).size(13.0)).fill(RAISED).rounding(7.0).min_size(vec2(0.0, 28.0)))
        .on_hover_text(tip)
        .clicked()
}

fn canvas(app: &mut App, ed: &mut Editor, ui: &mut egui::Ui) {
    let style = pipeline::style(&ed.style).unwrap().clone();
    let saved = match (&ed.from_card, ed.card_only) {
        (Some(c), true) => card_saved(app, c),
        (Some(c), false) => series_saved(app, &c.0),
        _ => app.settings.options_for_style(&ed.style),
    };
    let busy = ed.render.lock().unwrap().busy;
    // opened from a card: where Save goes
    if let Some(card) = ed.from_card.clone() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} · changes go to", card.2)).size(13.0).color(MUTED));
            for (only, label, tip) in [(true, "This card only", "Save these changes for this episode only; the rest of the series is untouched"), (false, "The whole series", "Save these changes to this series' design: its other cards get them when they're made again, and new episodes are made with them")] {
                let on = ed.card_only == only;
                let b = egui::Button::new(RichText::new(label).size(12.5).color(if on { ON_ACCENT } else { TEXT })).fill(if on { ACCENT } else { RAISED }).rounding(7.0).min_size(vec2(0.0, 26.0));
                if ui.add(b).on_hover_text(tip).clicked() && ed.card_only != only {
                    // nothing changed yet: show what the other one has
                    if ed.opts == saved {
                        ed.opts = if only { card_saved(app, &card) } else { series_saved(app, &card.0) };
                        ed.redraw_now();
                    }
                    ed.card_only = only;
                }
            }
        });
        ui.add_space(6.0);
    }
    // which episode the card is drawn on: step through the series (Cut-out has its own)
    if !ed.cut_mode {
        text_stepper(app, ed, ui);
    }
    // Sticker Cut: moving the text, or fixing the cut-out, in the same window
    if ed.style == "sticker cut" {
        ui.horizontal(|ui| {
            for (cut, label, tip) in [(false, "Text", "Move the text round the card"), (true, "Cut-out", "Fix the characters cut out of this episode's picture")] {
                let on = ed.cut_mode == cut;
                let b = egui::Button::new(RichText::new(label).font(bold(13.5)).color(if on { ON_ACCENT } else { TEXT })).fill(if on { ACCENT } else { RAISED }).rounding(8.0);
                if ui.add_sized(vec2(96.0, 30.0), b).on_hover_text(tip).clicked() && !on {
                    ed.cut_mode = cut;
                    if !cut {
                        // back to the text: the card drawn with the cut-out as it now is
                        ed.redraw_now();
                    }
                }
            }
            if ed.cut_mode {
                ui.add_space(8.0);
                heading(ui, "Fix the cut-out");
            }
        });
        ui.add_space(8.0);
        if ed.cut_mode {
            super::cutout_edit::canvas(app, ed, ui);
            return;
        }
    }
    // title row: name, Undo / Redo, Redraw
    ui.horizontal(|ui| {
        ui.label(RichText::new("Card styles").color(MUTED));
        ui.label(RichText::new("›").color(MUTED));
        heading(ui, &format!("Edit {}", style.name));
        let waiting = ed.waiting();
        if waiting > 0 && !ed.auto {
            pill(ui, &format!("{waiting} not drawn", ), WARN_BG, WARN);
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
                if ui.add_sized(vec2(92.0, 32.0), b).on_hover_text("Draw the card again with your changes").clicked() {
                    ed.redraw_now();
                }
            });
            ui.add_space(4.0);
            let mut auto = ed.auto;
            if switch(ui, &mut auto, "Redraw automatically").changed() {
                ed.auto = auto;
                app.settings.editor_auto_redraw = auto;
                app.save_view();
                if auto && ed.waiting() > 0 {
                    ed.redraw_now();
                }
            }
            ui.add_space(10.0);
            if tool_button(ui, "Redo ↪", ed.can_redo(), "Redo (Ctrl+Y)") {
                ed.redo();
            }
            if tool_button(ui, "↩ Undo", ed.can_undo(), "Undo (Ctrl+Z)") {
                ed.undo();
            }
        });
    });
    ui.add_space(8.0);

    // the bar for what's picked: lining up and centring
    let sel_n = ed.sel.len();
    egui::Frame::none().fill(SIDE).stroke(Stroke::new(1.0_f32, BORDER)).rounding(10.0).inner_margin(egui::Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let what = match sel_n {
                0 => "Nothing picked".to_string(),
                1 => ed.name(&ed.sel[0]),
                n => format!("{n} pieces picked"),
            };
            ui.add_sized(vec2(160.0, 28.0), egui::Label::new(RichText::new(what).size(13.0).color(SOFT)).truncate());
            ui.separator();
            ui.label(RichText::new("Line up").size(12.0).color(MUTED));
            let several = sel_n > 1 && !busy;
            for (label, how, tip) in [("Left", 0, "Line up their left edges"), ("Centre", 1, "Line up their middles"), ("Right", 2, "Line up their right edges")] {
                if tool_button(ui, label, several, tip) {
                    if let Some(b) = ed.sel_rect() {
                        let els = ed.sel.clone();
                        for e in els {
                            if let Some(r) = ed.rect_now(&e) {
                                let dx = match how {
                                    0 => b.left() - r.left(),
                                    1 => b.center().x - r.center().x,
                                    _ => b.right() - r.right(),
                                };
                                ed.move_els(std::slice::from_ref(&e), vec2(dx, 0.0));
                            }
                        }
                    }
                }
            }
            ui.separator();
            let any = sel_n > 0 && !busy;
            if tool_button(ui, "Centre across", any, "Put the middle of what's picked on the card's middle line, across") {
                if let Some(b) = ed.sel_rect() {
                    let els = ed.sel.clone();
                    ed.move_els(&els, vec2(0.5 - b.center().x, 0.0));
                }
            }
            if tool_button(ui, "Centre up/down", any, "Put the middle of what's picked on the card's middle line, up and down") {
                if let Some(b) = ed.sel_rect() {
                    let els = ed.sel.clone();
                    ed.move_els(&els, vec2(0.0, 0.5 - b.center().y));
                }
            }

        });
    });
    ui.add_space(8.0);

    // the card, as big as fits
    let avail = ui.available_size() - vec2(0.0, 50.0);
    let w = avail.x.min(avail.y * 16.0 / 9.0).max(320.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, Rounding::same(10.0), TITLE_BAR);
    let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let to_screen = |r: Rect| Rect::from_min_max(rect.lerp_inside(r.min.to_vec2()), rect.lerp_inside(r.max.to_vec2()));
    let frac = |pp: Pos2| ((pp - rect.min) / rect.size()).to_pos2();
    let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
    let shift = ui.input(|i| i.modifiers.shift);

    let handles = |r: Rect| [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()];
    let sel_box = ed.sel_rect().map(|b| to_screen(b).expand(5.0));
    let on_handle = |pp: Pos2| sel_box.map(|b| handles(b).iter().any(|h| h.distance(pp) < 9.0)).unwrap_or(false);
    // the title (or a line of it) alone: side handles change its box's width
    let title_only = ed.sel.len() == 1 && matches!(&ed.sel[0], El::Text(k) if k == "title" || k.starts_with("line"));
    let side_handles = |r: Rect| [r.left_center(), r.right_center()];
    let on_side = |pp: Pos2| -> Option<bool> {
        if !title_only {
            return None;
        }
        let b = sel_box?;
        let [l, r] = side_handles(b);
        if r.distance(pp) < 10.0 {
            Some(true)
        } else if l.distance(pp) < 10.0 {
            Some(false)
        } else {
            None
        }
    };
    // what's under the pointer: text before the box it sits on, then the smallest piece
    let hit = |ed: &Editor, f: Pos2| -> Option<El> {
        let mut best: Option<(El, f32)> = None;
        for el in ed.els() {
            if ed.hidden(&el) {
                continue;
            }
            if let Some(b) = ed.rect_now(&el) {
                if b.expand(0.006).contains(f) {
                    let a = b.area() + if el.is_text() { 0.0 } else { 10.0 };
                    if best.as_ref().map(|(_, x)| a < *x).unwrap_or(true) {
                        best = Some((el, a));
                    }
                }
            }
        }
        best.map(|b| b.0)
    };
    if resp.drag_started() && ed.card.is_some() {
        if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
            if let Some(right) = on_side(pos) {
                let from = ed.title_box_width();
                ed.drag = Some(Drag { start: pos, kind: DragKind::Width { right, from } });
            } else if on_handle(pos) && !ed.sel.is_empty() {
                ed.drag = Some(Drag { start: pos, kind: DragKind::Resize });
            } else if let Some(el) = hit(ed, frac(pos)) {
                if shift {
                    if !ed.sel.contains(&el) {
                        ed.sel.push(el);
                    }
                } else if !ed.sel.contains(&el) {
                    ed.sel = vec![el];
                }
                ed.drag = Some(Drag { start: pos, kind: DragKind::Move });
            } else {
                let base = if shift { ed.sel.clone() } else { Vec::new() };
                ed.sel = base.clone();
                ed.drag = Some(Drag { start: pos, kind: DragKind::Marquee { base } });
            }
        }
    }
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            match hit(ed, frac(pos)) {
                Some(el) if shift => {
                    if let Some(i) = ed.sel.iter().position(|e| e == &el) {
                        ed.sel.remove(i);
                    } else {
                        ed.sel.push(el);
                    }
                }
                Some(el) => ed.sel = vec![el],
                None if !shift => ed.sel.clear(),
                None => {}
            }
        }
    }

    // a drag in progress: (move, size, snapped across, snapped up/down)
    let mut live: Option<(Vec2, f32, bool, bool)> = None;
    let mut marquee: Option<Rect> = None;
    // a box width being dragged: (the box on the card, its width)
    let mut width_live: Option<(Rect, f32)> = None;
    if let Some(d) = ed.drag.clone() {
        let now = pointer.unwrap_or(d.start);
        let released = resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down());
        match &d.kind {
            DragKind::Resize => {
                let c = ed.sel_rect().map(|b| to_screen(b).center()).unwrap_or(rect.center());
                let r = ((now.distance(c) + 30.0) / (d.start.distance(c) + 30.0)).clamp(0.25, 4.0);
                live = Some((Vec2::ZERO, r, false, false));
            }
            DragKind::Move => {
                let (mv, x, y) = ed.constrain((now - d.start) / rect.size());
                live = Some((mv, 1.0, x, y));
            }
            DragKind::Width { right, from } => {
                let dx = (now.x - d.start.x) / rect.width();
                let w = (from + if *right { dx } else { -dx }).clamp(0.08, 0.95);
                if let Some(b) = ed.sel_rect() {
                    let r = if *right { Rect::from_min_size(b.min, vec2(w, b.height())) } else { Rect::from_min_max(pos2(b.max.x - w, b.min.y), b.max) };
                    width_live = Some((r, w));
                }
            }
            DragKind::Marquee { base } => {
                let m = Rect::from_two_pos(frac(d.start), frac(now));
                marquee = Some(m);
                let mut sel = base.clone();
                for el in ed.els() {
                    if ed.hidden(&el) {
                        continue;
                    }
                    if ed.rect_now(&el).map(|b| b.intersects(m)).unwrap_or(false) && !sel.contains(&el) {
                        sel.push(el);
                    }
                }
                ed.sel = sel;
            }
        }
        if released {
            ed.drag = None;
            marquee = None;
            if let Some((_, w)) = width_live.take() {
                ed.opts.values.insert("ftc_title_w".into(), format!("{:.0}", w * 100.0));
                ed.changed();
                ed.redraw_now();
            }
            let els = ed.sel.clone();
            if let Some((mv, r, _, _)) = live.take() {
                match d.kind {
                    DragKind::Resize => ed.resize_els(&els, r),
                    _ => ed.move_els(&els, mv),
                }
            }
        }
    }
    // the pieces a drag carries along: the picked ones and the shapes following their text
    let carried: Vec<El> = if live.is_some() { ed.with_links(&ed.sel) } else { Vec::new() };
    let live_centre = ed.sel_rect().map(|b| b.center()).unwrap_or(pos2(0.5, 0.5));
    let place = |el: &El, r: Rect| -> Rect {
        match live {
            Some((mv, lr, _, _)) if carried.contains(el) => {
                scale_about(r, rect.lerp_inside(live_centre.to_vec2()), lr).translate(mv * rect.size())
            }
            _ => r,
        }
    };

    // the card as drawn, or the bare card with every piece laid over it
    let preview = live.is_some() || ed.waiting() > 0;
    if ed.card.is_some() {
        match (&ed.bare, preview) {
            (Some(bare), true) => {
                p.image(bare.id(), rect, full, Color32::WHITE);
                let mut order: Vec<&Piece> = ed.pieces.iter().filter(|pc| !pc.el.is_text()).collect();
                order.extend(ed.pieces.iter().filter(|pc| pc.el.is_text()));
                for pc in order {
                    if ed.hidden(&pc.el) {
                        continue;
                    }
                    let (d, r) = ed.pending(&pc.el);
                    let dest = place(&pc.el, scale_about(rect, to_screen(pc.rect).center(), r).translate(d * rect.size()));
                    p.image(pc.sprite.id(), dest, full, Color32::WHITE);
                }
            }
            _ => {
                if let Some(card) = &ed.card {
                    p.image(card.id(), rect, full, Color32::WHITE);
                }
            }
        }
        // clear spots: busy parts red, the clearest place for the writing green
        if ed.show_spots {
            if let Some(map) = &ed.busy_map {
                use crate::clearspot::{COLS, ROWS};
                let (cw, ch) = (rect.width() / COLS as f32, rect.height() / ROWS as f32);
                for y in 0..ROWS {
                    for x in 0..COLS {
                        let v = map.cells[y * COLS + x];
                        if v > 0.3 {
                            let r = Rect::from_min_size(rect.min + vec2(x as f32 * cw, y as f32 * ch), vec2(cw, ch));
                            p.rect_filled(r, Rounding::ZERO, Color32::from_rgba_unmultiplied(255, 59, 47, ((v - 0.3) / 0.7 * 170.0) as u8));
                        }
                    }
                }
                for &(l, t, r, b) in &map.people {
                    let pr = Rect::from_min_max(rect.lerp_inside(vec2(l, t)), rect.lerp_inside(vec2(r, b)));
                    p.rect_filled(pr, Rounding::same(4.0), Color32::from_rgba_unmultiplied(40, 120, 255, 40));
                    p.rect_stroke(pr, Rounding::same(4.0), Stroke::new(2.0_f32, Color32::from_rgb(60, 140, 255)));
                    p.text(pr.left_top() + vec2(6.0, 4.0), egui::Align2::LEFT_TOP, "person", egui::FontId::proportional(11.0), Color32::from_rgb(140, 190, 255));
                }
                let texts: Vec<El> = ed.els().into_iter().filter(|e| e.is_text()).collect();
                if let Some(g) = union(texts.iter().filter_map(|e| ed.rect_now(e))) {
                    let places = ed.opts.values.get("ftc_auto_places").cloned().unwrap_or_else(|| app.settings.auto_spot_places.clone());
                    for (a, u) in crate::clearspot::places(&places) {
                        let (l, t, r, b) = crate::clearspot::place_box(a, u, g.width(), g.height());
                        dashed_rect(&p, to_screen(Rect::from_min_max(pos2(l, t), pos2(r, b))), Stroke::new(1.0_f32, Color32::from_white_alpha(120)));
                    }
                    if let Some(((a, u), _)) = crate::clearspot::best(map, g.width(), g.height(), &places) {
                        let (l, t, r, b) = crate::clearspot::place_box(a, u, g.width(), g.height());
                        p.rect_stroke(to_screen(Rect::from_min_max(pos2(l, t), pos2(r, b))), Rounding::same(4.0), Stroke::new(3.0_f32, Color32::from_rgb(76, 217, 100)));
                    }
                }
            }
        }
        // outlines
        for el in ed.els() {
            if ed.hidden(&el) {
                continue;
            }
            let Some(b) = ed.rect_now(&el) else { continue };
            let r = place(&el, to_screen(b).expand(3.0));
            let picked = ed.sel.contains(&el);
            let hovered = pointer.map(|pp| r.contains(pp)).unwrap_or(false);
            let stroke = if picked {
                Stroke::new(1.5_f32, ACCENT)
            } else if hovered {
                Stroke::new(1.0_f32, Color32::from_white_alpha(170))
            } else {
                Stroke::new(1.0_f32, Color32::from_white_alpha(if el.is_text() { 70 } else { 40 }))
            };
            dashed_rect(&p, r, stroke);
        }
        // the frame round what's picked, with its corner handles
        if let Some(b) = ed.sel_rect() {
            let mut r = to_screen(b).expand(5.0);
            if let Some((mv, lr, _, _)) = live {
                r = scale_about(r, rect.lerp_inside(live_centre.to_vec2()), lr).translate(mv * rect.size());
            }
            if ed.sel.len() > 1 {
                dashed_rect(&p, r, Stroke::new(2.0_f32, ACCENT));
            }
            for h in handles(r) {
                let hr = Rect::from_center_size(h, vec2(11.0, 11.0));
                p.rect_filled(hr, Rounding::same(3.0), ACCENT);
                p.rect_stroke(hr, Rounding::same(3.0), Stroke::new(2.0_f32, BG));
            }
            if title_only {
                for h in side_handles(r) {
                    let hr = Rect::from_center_size(h, vec2(9.0, 18.0));
                    p.rect_filled(hr, Rounding::same(3.0), Color32::WHITE);
                    p.rect_stroke(hr, Rounding::same(3.0), Stroke::new(2.0_f32, ACCENT));
                }
            }
        }
        if let Some((b, w)) = width_live {
            let r = to_screen(b).expand(5.0);
            dashed_rect(&p, r, Stroke::new(2.0_f32, ACCENT));
            let g = p.layout_no_wrap(format!("↔ box width {:.0}%", w * 100.0), bold(12.0), ON_ACCENT);
            let lr = Rect::from_min_size(pos2(r.right() - g.size().x - 16.0, r.bottom() + 6.0), g.size() + vec2(16.0, 8.0));
            p.rect_filled(lr, Rounding::same(6.0), ACCENT);
            p.galley(lr.min + vec2(8.0, 4.0), g, ON_ACCENT);
        }
        if let Some(m) = marquee {
            let r = to_screen(m);
            p.rect_filled(r, Rounding::ZERO, Color32::from_rgba_unmultiplied(229, 160, 13, 30));
            p.rect_stroke(r, Rounding::ZERO, Stroke::new(1.0_f32, ACCENT));
        }
        if let Some(pp) = pointer {
            match ed.drag.as_ref().map(|d| &d.kind) {
                Some(DragKind::Resize) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe),
                Some(DragKind::Move) => ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing),
                Some(DragKind::Marquee { .. }) => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
                Some(DragKind::Width { .. }) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal),
                None if on_side(pp).is_some() => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal),
                None if on_handle(pp) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe),
                None if hit(ed, frac(pp)).is_some() => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
                None => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
            }
        }
        // centre lines while what's picked sits on them
        let sits = ed.sel_rect().map(|b| ((b.center().x - 0.5).abs() < 0.004, (b.center().y - 0.5).abs() < 0.004));
        let (on_x, on_y) = match live {
            Some((_, _, x, y)) => (x || ed.lock_x, y || ed.lock_y),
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
        let n = ed.sel.len();
        let hint = if marquee.is_some() {
            "Picking everything the box touches".to_string()
        } else {
            match live {
                Some((_, r, _, _)) if (r - 1.0).abs() > 0.001 => format!("Resizing · {}%", (r * 100.0).round()),
                Some((_, _, true, true)) => "Centred".to_string(),
                Some((_, _, true, false)) => "Centred across".to_string(),
                Some((_, _, false, true)) => "Centred up and down".to_string(),
                Some(_) if n > 1 => format!("Moving {n} pieces"),
                Some(_) => "Moving".to_string(),
                None if n > 1 => format!("{n} pieces picked"),
                None => "Drag a box to pick several".to_string(),
            }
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
        egui::Spinner::new().size(28.0).paint_at(ui, Rect::from_center_size(rect.center(), vec2(32.0, 32.0)));
        ui.ctx().request_repaint();
    }
    if let Some(e) = &ed.error {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, format!("Preview failed: {e}"), egui::FontId::proportional(14.0), BAD);
    }
    ui.add_space(8.0);
    if let Some(n) = &ed.note {
        ui.label(RichText::new(n).size(13.0).color(WARN));
    } else if !ed.auto && ed.needs_drawing() {
        ui.label(RichText::new("Colour and font changes show when the card is drawn – press Redraw.").size(13.0).color(WARN));
    } else {
        muted(ui, "Each line of the title, the season text and the episode text are pieces of their own. Drag a corner of the frame to resize what's picked; drag the title's side handles to make its box narrower or wider – the words wrap to fit.");
    }
}

fn panel(app: &mut App, ed: &mut Editor, ui: &mut egui::Ui, leave: &mut bool) {
    if ed.cut_mode && ed.style == "sticker cut" {
        super::cutout_edit::panel(app, ed, ui, leave);
        return;
    }
    let style = pipeline::style(&ed.style).unwrap().clone();
    let busy = ed.render.lock().unwrap().busy;
    let room = (ui.available_height() - 196.0).max(120.0);
    egui::ScrollArea::vertical().id_salt("editor_panel_scroll").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
    switch(ui, &mut ed.show_spots, "Show clear spots").on_hover_text("Red = busy parts of the picture; blue = people it found; green = where Put the title in a clear spot would put the writing");
    if ed.show_spots {
        let places = ed.opts.values.get("ftc_auto_places").cloned().unwrap_or_else(|| app.settings.auto_spot_places.clone());
        if let Some(v) = super::position::place_picker(ui, &places, "editor_places") {
            if v == app.settings.auto_spot_places {
                ed.opts.values.remove("ftc_auto_places");
            } else {
                ed.opts.values.insert("ftc_auto_places".into(), v);
            }
        }
    }
    ui.add_space(6.0);
    caps(ui, "On the card");
    ui.add_space(4.0);
    let els = ed.els();
    let shift = ui.input(|i| i.modifiers.shift);
    {
        for el in els {
            let on = ed.sel.contains(&el);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
            let (bg, fg, edge) = if on { (ACCENT_DIM, ACCENT_HOVER, Color32::from_rgb(90, 69, 18)) } else { (FIELD, TEXT, BORDER) };
            ui.painter().rect(rect, Rounding::same(8.0), bg, Stroke::new(1.0_f32, edge));
            let colour = ed
                .text_value(&el, "fill")
                .and_then(|c| super::styles_page::parse_colour_alpha(&c))
                .or_else(|| ed.piece(&el).map(|p| p.colour))
                .unwrap_or(Color32::GRAY);
            let dot = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(12.0, 12.0));
            ui.painter().rect_filled(dot, Rounding::same(3.0), colour);
            ui.painter().rect_stroke(dot, Rounding::same(3.0), Stroke::new(1.0_f32, Color32::from_gray(80)));
            let label = if ed.hidden(&el) { format!("{} (left out)", ed.name(&el)) } else { ed.name(&el) };
            ui.painter().text(pos2(rect.left() + 30.0, rect.center().y), egui::Align2::LEFT_CENTER, label, bold(13.0), if ed.hidden(&el) { MUTED } else { fg });
            let right = match (&el, ed.link_of(&el)) {
                (El::Shape(_), Some(t)) => format!("follows {}", ed.name(&t).to_lowercase()),
                _ => ed.group(&el).to_string(),
            };
            ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, right, egui::FontId::proportional(11.5), MUTED);
            if resp.clicked() {
                if shift {
                    if let Some(i) = ed.sel.iter().position(|e| e == &el) {
                        ed.sel.remove(i);
                    } else {
                        ed.sel.push(el.clone());
                    }
                } else {
                    ed.sel = vec![el.clone()];
                }
            }
            ui.add_space(3.0);
        }
    }
    ui.add_space(8.0);

    // what's picked: font, colour, size
    let sel = ed.sel.clone();
    egui::Frame::none().fill(FIELD).stroke(Stroke::new(1.0_f32, BORDER)).rounding(12.0).inner_margin(12.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let title = match sel.len() {
            0 => "Pick something to change it".to_string(),
            1 => ed.name(&sel[0]),
            n => format!("{n} pieces"),
        };
        caps(ui, &title);
        if sel.is_empty() {
            muted(ui, "Click a piece on the card or in the list. Shift-click or drag a box to pick more than one.");
            return;
        }
        ui.add_space(4.0);
        let texts: Vec<El> = sel.iter().filter(|e| e.is_text()).cloned().collect();
        // font (text only)
        if !texts.is_empty() {
            let fonts: Vec<Option<String>> = texts.iter().map(|e| ed.text_value(e, "font")).collect();
            let mixed = !fonts.iter().all(|f| f == &fonts[0]);
            let mut value = if mixed { None } else { fonts[0].clone() };
            let style_font = pipeline::style(&ed.style).map(|s| s.font_file.clone()).unwrap_or_default();
            let mut choice: Option<Option<String>> = None;
            field(ui, "Font", |ui| {
                let w = ui.available_width() - 6.0;
                if super::fonts::font_combo(ui, "piece_font", &mut value, &style_font, w, mixed) {
                    choice = Some(value.clone());
                }
            });
            if let Some(c) = choice {
                for e in &texts {
                    ed.set_text_value(e, "font", c.clone());
                }
                ed.changed();
            }
        }
        // colour
        let fills: Vec<Option<String>> = sel.iter().map(|e| ed.text_value(e, "fill")).collect();
        let same = fills.iter().all(|f| f == &fills[0]);
        let drawn_colour = ed.piece(&sel[0]).map(|p| p.colour).unwrap_or(Color32::WHITE);
        let default = if same {
            let (r, g, b, _) = drawn_colour.to_tuple();
            format!("#{r:02X}{g:02X}{b:02X}")
        } else {
            "Mixed".to_string()
        };
        let mut value = if same { fills[0].clone().unwrap_or_default() } else { String::new() };
        let before = value.clone();
        let used: Vec<String> = ed
            .pieces
            .iter()
            .map(|p| {
                let (r, g, b, _) = p.colour.to_tuple();
                format!("#{r:02X}{g:02X}{b:02X}")
            })
            .chain(["#FFFFFF", "#000000", "#E5A00D", "#E04F5F", "#3B82F6"].iter().map(|s| s.to_string()))
            .fold(Vec::new(), |mut v, c| {
                if !v.contains(&c) && v.len() < 10 {
                    v.push(c);
                }
                v
            });
        field(ui, "Colour", |ui| {
            ui.horizontal(|ui| {
                super::styles_page::colour_swatch(ui, "piece_colour", &mut value, &default, &used);
                text_field(ui, &mut value, &default, false, ui.available_width() - 4.0);
            });
        });
        if value != before {
            let v = Some(value.trim().to_string()).filter(|v| !v.is_empty());
            for e in &sel {
                ed.set_text_value(e, "fill", v.clone());
            }
            ed.changed();
        }
        if !texts.is_empty() {
            muted(ui, "The colour is the text's own – shadows and outlines keep theirs.");
        }
        // size
        ui.add_space(4.0);
        ui.add_enabled_ui(!busy && ed.card.is_some(), |ui| {
            let first = ed.num(&sel[0], "s") as f32;
            let mut size = first;
            let same_size = sel.iter().all(|e| (ed.num(e, "s") as f32 - first).abs() < 0.5);
            field(ui, &if same_size { format!("Size · {}%", size.round()) } else { "Size · mixed".to_string() }, |ui| {
                ui.spacing_mut().slider_width = ui.available_width() - 10.0;
                let r = ui.add(egui::Slider::new(&mut size, 25.0..=300.0).show_value(false));
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    let els = sel.clone();
                    ed.resize_els(&els, size / first.max(1.0));
                }
            });
        });
        // where it is, and (the title) its box, as numbers
        if let Some(b) = ed.sel_rect() {
            ui.add_enabled_ui(!busy && ed.card.is_some(), |ui| {
                ui.horizontal(|ui| {
                    let (mut x, mut y) = (b.center().x * 100.0, b.center().y * 100.0);
                    let (x0, y0) = (x, y);
                    ui.label(RichText::new("Across").size(12.0).color(MUTED));
                    let rx = ui.add(egui::DragValue::new(&mut x).range(0.0..=100.0).speed(0.2).suffix("%").max_decimals(1));
                    ui.label(RichText::new("Up/down").size(12.0).color(MUTED));
                    let ry = ui.add(egui::DragValue::new(&mut y).range(0.0..=100.0).speed(0.2).suffix("%").max_decimals(1));
                    if (rx.drag_stopped() || rx.lost_focus() || (rx.changed() && !rx.dragged())) && (x - x0).abs() > 0.05
                        || (ry.drag_stopped() || ry.lost_focus() || (ry.changed() && !ry.dragged())) && (y - y0).abs() > 0.05
                    {
                        let els = sel.clone();
                        ed.move_els(&els, vec2((x - x0) / 100.0, (y - y0) / 100.0));
                    }
                });
            });
        }
        if sel.len() == 1 && matches!(&sel[0], El::Text(k) if k == "title" || k.starts_with("line")) {
            ui.add_space(4.0);
            let mut w = ed.title_box_width() * 100.0;
            let set = ed.opts.values.contains_key("ftc_title_w");
            ui.horizontal(|ui| {
                ui.label(RichText::new("Box width").size(12.0).color(MUTED));
                let r = ui.add_enabled(!busy, egui::DragValue::new(&mut w).range(8.0..=95.0).speed(0.3).suffix("%").max_decimals(0));
                if r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged()) {
                    ed.opts.values.insert("ftc_title_w".into(), format!("{:.0}", w));
                    ed.changed();
                    ed.redraw_now();
                }
                if set && small_button(ui, "Auto").on_hover_text("Use the text area from Settings").clicked() {
                    ed.opts.values.remove("ftc_title_w");
                    ed.changed();
                    ed.redraw_now();
                }
            });
            let now = ed.opts.values.get("ftc_title_fit").cloned().unwrap_or_else(|| "wrap".into());
            let label = |k: &str| match k {
                "shrink" => "Smaller only",
                "run" => "Let it run",
                _ => "Next line, then smaller",
            };
            field(ui, "If it doesn't fit the box", |ui| {
                egui::ComboBox::from_id_salt("title_fit").width(ui.available_width() - 8.0).selected_text(label(&now)).show_ui(ui, |ui| {
                    for k in ["wrap", "shrink", "run"] {
                        if ui.selectable_label(now == k, label(k)).clicked() && now != k {
                            if k == "wrap" {
                                ed.opts.values.remove("ftc_title_fit");
                            } else {
                                ed.opts.values.insert("ftc_title_fit".into(), k.into());
                            }
                            ed.changed();
                            ed.redraw_now();
                        }
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            switch(ui, &mut ed.lock_x, "Lock across");
            switch(ui, &mut ed.lock_y, "Lock up/down");
        });
        switch(ui, &mut ed.snap, "Snap to centre");
        // one shape: what it follows; one piece: shown or left out
        if sel.len() == 1 {
            let el = sel[0].clone();
            if let El::Shape(_) = el {
                let current = ed.link_of(&el);
                let label = |ed: &Editor, l: &Option<El>| match l {
                    Some(t) => format!("Follows the {}", ed.name(t).to_lowercase()),
                    None => "Moves on its own".to_string(),
                };
                let mut choice = current.clone();
                let options: Vec<Option<El>> = ed.els().into_iter().filter(|e| e.is_text()).map(Some).chain([None]).collect();
                egui::ComboBox::from_id_salt("link").width(ui.available_width() - 8.0).selected_text(label(ed, &current)).show_ui(ui, |ui| {
                    for opt in options {
                        let text = label(ed, &opt);
                        ui.selectable_value(&mut choice, opt, text);
                    }
                });
                if choice != current {
                    let v = match choice {
                        Some(El::Text(k)) => k,
                        _ => "none".to_string(),
                    };
                    ed.opts.values.insert(el.key("link"), v);
                }
            }
            let mut shown = !ed.hidden(&el);
            if switch(ui, &mut shown, "Show it on the card").changed() {
                if shown {
                    ed.opts.values.remove(&el.key("hide"));
                    ed.tidy_shape(&el);
                } else {
                    if let El::Shape(_) = el {
                        ed.write_link(&el);
                    }
                    ed.opts.values.insert(el.key("hide"), "1".into());
                }
                ed.changed();
                if !ed.auto {
                    ed.redraw_now();
                }
            }
        }
    });
    });

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        let full = ui.available_width();
        let card_only = ed.card_only && ed.from_card.is_some();
        let saved = match (&ed.from_card, card_only) {
            (Some(c), true) => card_saved(app, c),
            (Some(c), false) => series_saved(app, &c.0),
            _ => app.settings.options_for_style(&ed.style),
        };
        ui.add_enabled_ui(ed.opts != saved, |ui| {
            let b = egui::Button::new(RichText::new("Save changes").font(bold(14.0)).color(ON_ACCENT)).fill(ACCENT).rounding(8.0);
            if ui.add_sized(vec2(full, 38.0), b).clicked() {
                match (&ed.from_card, card_only) {
                    (Some(c), true) => {
                        let c = c.clone();
                        save_card_layout(app, &c, &ed.opts);
                        app.toast(format!("Saved for {} only", c.2), true);
                    }
                    (Some(c), false) => {
                        let c = c.clone();
                        save_series_design(app, &c.0, &ed.style, &ed.opts);
                        app.toast("Saved to the series' design – its cards show as out of date until made again".to_string(), true);
                    }
                    _ => {
                        app.save_style_options(&ed.style, ed.opts.clone());
                        app.toast(format!("{} saved – series using it will get the new look on the next run", style.name), true);
                    }
                }
            }
        });
        // opened from a card: save (if there's anything to) and make that card again
        if let Some(card) = ed.from_card.clone() {
            ui.add_space(6.0);
            let b = egui::Button::new(RichText::new("Save and remake this card").font(bold(14.0)).color(ACCENT_HOVER)).fill(ACCENT_DIM).stroke(Stroke::new(1.0_f32, ACCENT)).rounding(8.0);
            let tip = if card_only { format!("Save for {} only and make it again", card.2) } else { format!("Save the series' design and make {} again", card.2) };
            if ui.add_sized(vec2(full, 38.0), b).on_hover_text(tip).clicked() {
                if ed.opts != saved {
                    if card_only {
                        save_card_layout(app, &card, &ed.opts);
                    } else {
                        save_series_design(app, &card.0, &ed.style, &ed.opts);
                    }
                }
                remake_card(app, ui.ctx(), &card);
                app.toast(format!("Saved – making {} again", card.2), true);
            }
        }
        ui.add_space(6.0);
        if let (Some(card), true) = (ed.from_card.clone(), card_only) {
            // this card's own moves go, back to how the series has it
            let own = has_own_layout(&app.lib, &card.0, &card.1);
            ui.add_enabled_ui(own, |ui| {
                if ui.add_sized(vec2(full, 34.0), egui::Button::new("Back to the style's layout").fill(RAISED).rounding(8.0)).on_hover_text("Drop the text moves made for this card only").clicked() {
                    clear_own_layout(app, &card.0, &card.1);
                    ed.opts = card_saved(app, &card);
                    ed.redraw_now();
                }
            });
        }
        let edited = ed.from_card.is_none() && (app.settings.style_options.contains_key(&ed.style) || ed.opts != CardOptions::default());
        ui.add_enabled_ui(edited, |ui| {
            let b = egui::Button::new(RichText::new(format!("Reset {} to its default", style.name)).color(BAD))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(92, 43, 41)))
                .rounding(8.0);
            if ui.add_sized(vec2(full, 34.0), b).clicked() {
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
        let changed = ed.sel.iter().any(|e| ["x", "y", "s", "hide", "fill", "font"].iter().any(|w| ed.opts.values.contains_key(&e.key(w))));
        ui.add_enabled_ui(changed, |ui| {
            let label = if ed.sel.len() == 1 { format!("Put the {} back", ed.name(&ed.sel[0]).to_lowercase()) } else { "Put the picked pieces back".into() };
            if ui.add_sized(vec2(full, 34.0), egui::Button::new(label).fill(RAISED).rounding(8.0)).clicked() {
                for e in ed.sel.clone() {
                    for w in ["x", "y", "s", "hide", "link", "fill", "font"] {
                        ed.opts.values.remove(&e.key(w));
                    }
                    if matches!(&e, El::Text(k) if k == "title" || k.starts_with("line")) {
                        ed.opts.values.remove("ftc_title_w");
                        ed.opts.values.remove("ftc_title_fit");
                    }
                }
                ed.changed();
                ed.redraw_now();
            }
        });
        ui.add_space(6.0);
        if ui.add_sized(vec2(full, 34.0), egui::Button::new("Back to Card styles").fill(RAISED).rounding(8.0)).clicked() {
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
                let (d, grow) = ed.pending(&el);
                let from = ed.piece(&el)?.rect;
                let before = (ed.drawn.values.get(&el.key("x")).cloned(), ed.drawn.values.get(&el.key("y")).cloned());
                (d.length() > 0.002 || (grow - 1.0).abs() > 0.01).then(|| Expect {
                    before,
                    el,
                    from,
                    want: d,
                    grow,
                })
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
        let mut r = draw_all(&settings, &style, &opts, block, ep.as_ref().map(|(s, e)| (s, e)));
        // the picture the card is made from, as Put the title in a clear spot sees it
        if let Ok(shots) = r.as_mut() {
            let picture = match &ep {
                Some((sr, e)) => {
                    let uploaded = crate::library::Library::load().cards.get(&e.key).map(|c| c.uploaded).unwrap_or(false);
                    crate::engine::ensure_source(&settings, sr, e, uploaded).ok()
                }
                None => Some(crate::paths::assets_dir().join("sample.jpg")),
            };
            shots.busy = picture.and_then(|p| crate::clearspot::BusyMap::of_file(&p));
        }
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
            ed.busy_map = shots.busy;
            ed.bare = shots.bare.map(|i| load("ed-bare".into(), i));
            ed.pieces = shots
                .pieces
                .into_iter()
                .enumerate()
                .map(|(i, (el, rect, img, colour))| Piece { el, rect, sprite: load(format!("ed-piece-{i}"), img), colour })
                .collect();
            let els = ed.els();
            ed.sel.retain(|e| els.contains(e));
            check(ed);
        }
    }
}

/// Did each change come out where it was meant to? A piece a style can't move that way has the
/// move undone; a resized piece that came out another size, or grew from one side, is put right.
fn check(ed: &mut Editor) {
    let expect = std::mem::take(&mut ed.expect);
    let tries_left = ed.correcting;
    ed.correcting = 0;
    let mut keep = Vec::new();
    let mut notes = Vec::new();
    let mut again = false;
    let restore = |v: &Option<String>| v.as_ref().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    for e in expect {
        let name = ed.name(&e.el).to_lowercase();
        let Some(now) = ed.piece(&e.el).map(|p| p.rect) else {
            if ed.hidden(&e.el) {
                continue;
            }
            // gone from the card: moved outside the space the style draws it in
            notes.push(format!("The {name} can't go there in this style – that move was undone."));
            ed.set_num(&e.el, "x", restore(&e.before.0));
            ed.set_num(&e.el, "y", restore(&e.before.1));
            again = true;
            continue;
        };
        if tries_left > 0 || e.want.length() <= 0.002 {
            if tries_left != 1 && fit(ed, &e, now) {
                ed.correcting = if tries_left == 0 { 2 } else { tries_left - 1 };
                again = true;
                keep.push(e);
            }
            continue;
        }
        let got = now.center() - e.from.center();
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
                ed.set_num(&e.el, "x", restore(&e.before.0));
            }
            if stuck.contains(&"up and down") {
                ed.set_num(&e.el, "y", restore(&e.before.1));
            }
            again = true;
        } else if fit(ed, &e, now) {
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

/// A resized piece doesn't always come out the size asked for (styles fit text in their own
/// way, and some size a box from its text, so it grows twice), and text grows from the side the
/// style lines it up on: set its size and middle to what was meant. Returns whether anything
/// had to change.
fn fit(ed: &mut Editor, e: &Expect, now: Rect) -> bool {
    let mut changed = false;
    let meant_w = e.from.width() * e.grow;
    if (e.grow - 1.0).abs() > 0.01 && now.width() > 0.001 {
        // a small step at a time: a measurement can be off
        let off = (meant_w / now.width()).clamp(0.75, 1.35);
        if (off - 1.0).abs() > 0.06 {
            let s = (ed.num(&e.el, "s") * off as f64).clamp(20.0, 400.0);
            ed.set_num(&e.el, "s", s);
            changed = true;
        }
    }
    let off = (e.from.center() + e.want) - now.center();
    if off.length() > 0.006 {
        let x = ed.num(&e.el, "x") + (off.x * 3200.0) as f64;
        let y = ed.num(&e.el, "y") + (off.y * 1800.0) as f64;
        ed.set_num(&e.el, "x", x);
        ed.set_num(&e.el, "y", y);
        changed = true;
    }
    changed
}

pub fn draw_all(
    s: &crate::settings::Settings,
    style: &str,
    opts: &CardOptions,
    block: bool,
    ep: Option<(&crate::library::Series, &crate::library::Episode)>,
) -> Result<Shots, String> {
    draw_all_as("editor", s, style, opts, block, ep)
}

/// The same, with its own file names (so two can run at once)
pub fn draw_all_as(
    tag: &str,
    s: &crate::settings::Settings,
    style: &str,
    opts: &CardOptions,
    block: bool,
    ep: Option<(&crate::library::Series, &crate::library::Episode)>,
) -> Result<Shots, String> {
    let dir = crate::paths::temp_dir();
    let size = format!("{W}x{H}");
    let file = |n: &str| dir.join(format!("{tag}-{n}.png"));
    let info = engine::preview_at(s, style, opts, ep, &file("card"), &size)?;
    let shapes = if block { 0 } else { info.shapes.min(MAX_SHAPES) };
    // the text pieces to look for: the title (or each of its lines), the season and episode
    // text on their own, and the two together (for styles that draw them as one)
    let mut text_keys: Vec<String> = if info.title_lines > 1 && !block {
        (0..info.title_lines).map(|i| format!("line{i}")).collect()
    } else {
        vec!["title".into()]
    };
    if !block {
        text_keys.extend(["season".to_string(), "episode".to_string(), "index".to_string()]);
    }
    // the other drawings: (name, options) – each without one piece, and one without any
    let mut jobs: Vec<(String, CardOptions)> = Vec::new();
    let mut bare = opts.clone();
    for k in &text_keys {
        let mut o = opts.clone();
        o.values.insert(format!("ftc_{k}_hide"), "1".into());
        jobs.push((format!("t-{k}"), o));
        bare.values.insert(format!("ftc_{k}_hide"), "1".into());
    }
    bare.values.insert("ftc_title_hide".into(), "1".into());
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
    let strong = |m: &[u8]| m.iter().filter(|d| **d > 40).count();
    let mut shots = Shots::default();
    // shapes first: their pixels are left out of the text
    let mut shape_masks: Vec<(El, Vec<u8>)> = Vec::new();
    for n in 0..shapes {
        if let Some(o) = other(&format!("s{n}")) {
            shape_masks.push((El::Shape(n), diff(&o)));
        }
    }
    let mut text_masks: Vec<(El, Vec<u8>)> = Vec::new();
    for k in &text_keys {
        if let Some(o) = other(&format!("t-{k}")) {
            let mut d = diff(&o);
            for (_, m) in &shape_masks {
                for (a, b) in d.iter_mut().zip(m.iter()) {
                    if *b > 40 {
                        *a = 0;
                    }
                }
            }
            text_masks.push((El::Text(k.clone()), d));
        }
    }
    // the season and episode text on their own when the style draws them so; else together
    // (a style that draws them as one shows the same pixels for both)
    let bounds = |m: &[u8]| -> Option<(u32, u32, u32, u32)> {
        let mut r: Option<(u32, u32, u32, u32)> = None;
        for (i, d) in m.iter().enumerate() {
            if *d > 40 {
                let (x, y) = (i as u32 % w, i as u32 / w);
                r = Some(match r {
                    None => (x, y, x, y),
                    Some((l, t, rr, b)) => (l.min(x), t.min(y), rr.max(x), b.max(y)),
                });
            }
        }
        r
    };
    let mask_of = |k: &str| text_masks.iter().find(|(e, m)| e == &El::Text(k.into()) && strong(m) >= 20).map(|x| bounds(&x.1));
    let (se, ep) = (mask_of("season"), mask_of("episode"));
    let together = match (se, ep) {
        (Some(Some(a)), Some(Some(b))) => {
            let ix = (a.2.min(b.2) as i64 - a.0.max(b.0) as i64).max(0) * (a.3.min(b.3) as i64 - a.1.max(b.1) as i64).max(0);
            let area = |r: (u32, u32, u32, u32)| ((r.2 - r.0) as i64 + 1) * ((r.3 - r.1) as i64 + 1);
            ix as f64 > 0.8 * area(a).min(area(b)) as f64
        }
        _ => false,
    };
    if together {
        text_masks.retain(|(e, _)| e != &El::Text("season".into()) && e != &El::Text("episode".into()));
    } else if se.is_some() || ep.is_some() {
        text_masks.retain(|(e, _)| e != &El::Text("index".into()));
    }
    let mut any_text = vec![0u8; (w * h) as usize];
    for (_, m) in &text_masks {
        for (a, b) in any_text.iter_mut().zip(m.iter()) {
            *a = (*a).max(*b);
        }
    }
    for (el, mask) in text_masks.into_iter().chain(shape_masks) {
        let (mut l, mut t, mut r, mut b) = (u32::MAX, u32::MAX, 0, 0);
        let mut count = 0u32;
        let (mut cr, mut cg, mut cb, mut cn) = (0u64, 0u64, 0u64, 0u64);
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
                // the piece's colour: from its strongest pixels (the text, not its soft edges)
                if *d > 120 && !(shape && any_text[i] > 40) {
                    let p = card.get_pixel(x, y).0;
                    cr += p[0] as u64;
                    cg += p[1] as u64;
                    cb += p[2] as u64;
                    cn += 1;
                }
            }
        }
        if count < 20 {
            continue;
        }
        let colour = if cn > 0 {
            Color32::from_rgb((cr / cn) as u8, (cg / cn) as u8, (cb / cn) as u8)
        } else {
            Color32::GRAY
        };
        let rect = Rect::from_min_max(
            pos2(l as f32 / w as f32, t as f32 / h as f32),
            pos2((r + 1) as f32 / w as f32, (b + 1) as f32 / h as f32),
        );
        shots.pieces.push((el, rect, to_color(&sprite), colour));
    }
    shots.bare = other("bare").map(|i| to_color(&i));
    shots.card = Some(to_color(&card));
    Ok(shots)
}

fn to_color(i: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw())
}
