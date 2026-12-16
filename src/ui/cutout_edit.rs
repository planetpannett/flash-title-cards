//! Move text → Cut-out (Sticker Cut): fix the characters cut out of an episode's picture by
//! hand, for when they aren't found or too much is taken. Paint to add or take away (a rough
//! stroke snaps to the edges the model saw), drag a box round someone missed so it looks again
//! just there, or click a character to keep or drop all of them. The fix is kept for that
//! picture and is used whenever its card is made.

use super::editor_page::Editor;
use super::theme::*;
use super::App;
use crate::cutout::{self, Kind};
use egui::{pos2, vec2, Color32, Pos2, Rect, RichText, Rounding, Sense, Stroke};
use image::GrayImage;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Add,
    Remove,
    Box,
    Pick,
}

/// The episode's picture, what the model saw in it, and the cut-out being fixed
struct Loaded {
    picture: PathBuf,
    name: String,
    img: image::RgbImage,
    raw: GrayImage,
    mask: GrayImage,
    /// set to no cut-out by hand
    none: bool,
    /// the model that found them (a box is looked at with it too)
    kind: Kind,
}

enum Job {
    Loaded(Result<Loaded, String>),
    /// a box looked at again: where it starts and its cut-out
    Box(Result<(u32, u32, GrayImage), String>),
}

pub struct CutEdit {
    tool: Tool,
    /// brush size, a share of the picture's height
    brush: f32,
    snap: bool,
    kind: Kind,
    data: Option<Loaded>,
    undo: Vec<GrayImage>,
    redo: Vec<GrayImage>,
    tex: Option<egui::TextureHandle>,
    dirty: bool,
    composed: Option<Instant>,
    job: Arc<Mutex<Option<Job>>>,
    busy: Option<&'static str>,
    error: Option<String>,
    /// the last brush spot of a stroke, and where a box drag started (picture pixels)
    last: Option<Pos2>,
    box_from: Option<Pos2>,
    /// changed since last saved
    unsaved: bool,
    note: Option<String>,
    /// another episode asked for while the fix isn't saved: Save or Drop first
    switch_to: Option<String>,
}

impl CutEdit {
    pub fn new() -> CutEdit {
        CutEdit {
            tool: Tool::Add,
            brush: 0.035,
            snap: true,
            kind: Kind::Anime,
            data: None,
            undo: Vec::new(),
            redo: Vec::new(),
            tex: None,
            dirty: true,
            composed: None,
            job: Arc::new(Mutex::new(None)),
            busy: None,
            error: None,
            last: None,
            box_from: None,
            unsaved: false,
            note: None,
            switch_to: None,
        }
    }

    pub fn has_changes(&self) -> bool {
        self.unsaved
    }

    pub fn undo(&mut self) {
        if let (Some(m), Some(d)) = (self.undo.pop(), self.data.as_mut()) {
            self.redo.push(std::mem::replace(&mut d.mask, m));
            d.none = false;
            self.dirty = true;
            self.unsaved = true;
        }
    }

    pub fn redo(&mut self) {
        if let (Some(m), Some(d)) = (self.redo.pop(), self.data.as_mut()) {
            self.undo.push(std::mem::replace(&mut d.mask, m));
            self.dirty = true;
            self.unsaved = true;
        }
    }
}

/// Load the preview episode's picture and its cut-out (in the background: the model may need
/// to look at it first)
fn start_load(app: &App, ed: &mut Editor, ctx: &egui::Context) {
    let Some(ce) = ed.cut.as_mut() else { return };
    if ce.busy.is_some() {
        return;
    }
    ce.busy = Some("Finding the characters…");
    ce.error = None;
    let settings = app.settings.clone();
    let ep = if app.settings.plex_ready() { super::styles_page::preview_episode(app) } else { None };
    let opts = ed.opts.clone();
    let slot = ce.job.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = (|| -> Result<Loaded, String> {
            let (picture, name, library) = match &ep {
                Some((sr, e)) => {
                    let uploaded = crate::library::Library::load().cards.get(&e.key).map(|c| c.uploaded).unwrap_or(false);
                    (crate::engine::ensure_source(&settings, sr, e, uploaded)?, format!("{} S{:02}E{:02}", sr.title, e.season, e.episode), sr.library.clone())
                }
                None => (crate::paths::assets_dir().join("sample.jpg"), "the sample picture".into(), String::new()),
            };
            let img = image::open(&picture).map_err(|e| format!("{}: {e}", picture.display()))?.to_rgb8();
            let everyone = opts.values.get("cut_out").map(|v| v.eq_ignore_ascii_case("everyone")).unwrap_or(false);
            let kind = Kind::choose(opts.values.get("cut_out_model").map(String::as_str).unwrap_or("auto"), &library);
            // what the card would use: the hand fix, else what's found (the other model having a
            // look if the first finds nobody)
            let none = cutout::hand_none(&picture);
            let (mask, used) = if let Some(m) = cutout::hand_mask(&picture) {
                (Some(m), kind)
            } else if none {
                (None, kind)
            } else {
                match cutout::for_picture(&picture, everyone, kind)? {
                    Some(c) => (image::open(&c.mask).ok().map(|m| m.to_luma8()), kind),
                    None => match cutout::for_picture(&picture, everyone, kind.other()).ok().flatten() {
                        Some(c) => (image::open(&c.mask).ok().map(|m| m.to_luma8()), kind.other()),
                        None => (None, kind),
                    },
                }
            };
            let raw = cutout::raw_for(&picture, used)?;
            let (w, h) = img.dimensions();
            let fit = |m: GrayImage| if m.dimensions() == (w, h) { m } else { image::imageops::resize(&m, w, h, image::imageops::FilterType::Triangle) };
            let mask = mask.map(fit).unwrap_or_else(|| GrayImage::new(w, h));
            let raw = fit(raw);
            Ok(Loaded { picture, name, img, raw, mask, none, kind: used })
        })();
        *slot.lock().unwrap() = Some(Job::Loaded(r));
        ctx.request_repaint();
    });
}

/// The episode's picture as shown: the cut-out bright with an amber edge, the rest dimmed
fn compose(d: &Loaded) -> egui::ColorImage {
    let (w, h) = d.img.dimensions();
    let s = (1280.0 / w as f32).min(1.0);
    let (dw, dh) = (((w as f32 * s) as usize).max(1), ((h as f32 * s) as usize).max(1));
    let at = |x: usize, y: usize| -> (u32, u32) { ((((x as f32 + 0.5) / s) as u32).min(w - 1), (((y as f32 + 0.5) / s) as u32).min(h - 1)) };
    let mut m = vec![0u8; dw * dh];
    for y in 0..dh {
        for x in 0..dw {
            let (px, py) = at(x, y);
            m[y * dw + x] = d.mask.get_pixel(px, py)[0];
        }
    }
    let mut out = egui::ColorImage::new([dw, dh], Color32::BLACK);
    for y in 0..dh {
        for x in 0..dw {
            let (px, py) = at(x, y);
            let p = d.img.get_pixel(px, py);
            let k = m[y * dw + x] as f32 / 255.0;
            let on = m[y * dw + x] >= 128;
            // an edge: on the cut-out with a neighbour off it
            let edge = on
                && [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-2, 0), (2, 0), (0, -2), (0, 2)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    nx < 0 || ny < 0 || nx >= dw as i32 || ny >= dh as i32 || m[ny as usize * dw + nx as usize] < 128
                });
            out.pixels[y * dw + x] = if edge {
                Color32::from_rgb(229, 160, 13)
            } else {
                let f = 0.32 + 0.68 * k;
                Color32::from_rgb((p[0] as f32 * f) as u8, (p[1] as f32 * f) as u8, (p[2] as f32 * f) as u8)
            };
        }
    }
    out
}

/// One dab of the brush at (cx, cy), in picture pixels
fn dab(d: &mut Loaded, cx: f32, cy: f32, r: f32, add: bool, snap: bool) {
    let (w, h) = d.mask.dimensions();
    let (x0, x1) = ((cx - r).floor().max(0.0) as u32, ((cx + r).ceil() as u32).min(w - 1));
    let (y0, y1) = ((cy - r).floor().max(0.0) as u32, ((cy + r).ceil() as u32).min(h - 1));
    // snapping: when the model saw something under the brush, only that is added
    let mut seen = 0u32;
    let mut all = 0u32;
    if add && snap {
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                if dx * dx + dy * dy <= r * r {
                    all += 1;
                    if d.raw.get_pixel(x, y)[0] >= 40 {
                        seen += 1;
                    }
                }
            }
        }
    }
    let follow = add && snap && all > 0 && seen * 6 >= all;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let t = (dx * dx + dy * dy).sqrt() / r;
            if t > 1.0 {
                continue;
            }
            // a crisp edge (just smoothed over the last pixel or two), so strokes meet cleanly
            let a = ((1.0 - t) * r / 1.5).clamp(0.0, 1.0);
            let px = d.mask.get_pixel_mut(x, y);
            if add {
                let target = if follow {
                    let v = d.raw.get_pixel(x, y)[0] as f32;
                    ((v - 40.0) / 120.0).clamp(0.0, 1.0) * 255.0
                } else {
                    255.0
                };
                let v = (px[0] as f32).max(target * a);
                px[0] = v as u8;
            } else {
                px[0] = (px[0] as f32 * (1.0 - a)) as u8;
            }
        }
    }
}

/// Every pixel joined to (x, y) where `inside` holds
fn flood(w: u32, h: u32, x: u32, y: u32, inside: impl Fn(u32, u32) -> bool) -> Vec<(u32, u32)> {
    let mut seen = vec![false; (w * h) as usize];
    let mut out = Vec::new();
    let mut stack = vec![(x, y)];
    while let Some((x, y)) = stack.pop() {
        let i = (y * w + x) as usize;
        if seen[i] || !inside(x, y) {
            continue;
        }
        seen[i] = true;
        out.push((x, y));
        if x > 0 {
            stack.push((x - 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        if x + 1 < w {
            stack.push((x + 1, y));
        }
        if y + 1 < h {
            stack.push((x, y + 1));
        }
    }
    out
}

fn take_job(ce: &mut CutEdit) {
    let job = ce.job.lock().unwrap().take();
    match job {
        Some(Job::Loaded(r)) => {
            ce.busy = None;
            match r {
                Ok(d) => {
                    ce.kind = d.kind;
                    ce.data = Some(d);
                    ce.undo.clear();
                    ce.redo.clear();
                    ce.dirty = true;
                    ce.unsaved = false;
                }
                Err(e) => ce.error = Some(e),
            }
        }
        Some(Job::Box(r)) => {
            ce.busy = None;
            match (r, ce.data.as_mut()) {
                (Ok((bx, by, m)), Some(d)) => {
                    let mut got = 0u32;
                    for (x, y, p) in m.enumerate_pixels() {
                        let v = ((p[0] as f32 - 60.0) / 135.0).clamp(0.0, 1.0) * 255.0;
                        if v >= 128.0 {
                            got += 1;
                        }
                        let (tx, ty) = (bx + x, by + y);
                        if tx < d.mask.width() && ty < d.mask.height() {
                            let q = d.mask.get_pixel_mut(tx, ty);
                            q[0] = q[0].max(v as u8);
                        }
                    }
                    d.none = false;
                    ce.dirty = true;
                    ce.unsaved = true;
                    ce.note = (got == 0).then(|| "Nobody found in that box – paint them in with Add".to_string());
                }
                (Err(e), _) => ce.error = Some(e),
                _ => {}
            }
        }
        None => {}
    }
}

/// The picture with the cut-out, and the tools working on it
pub fn canvas(app: &mut App, ed: &mut Editor, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    if ed.cut.is_none() {
        ed.cut = Some(CutEdit::new());
    }
    let needs_load = ed.cut.as_ref().map(|c| c.data.is_none() && c.busy.is_none() && c.error.is_none()).unwrap_or(false);
    if needs_load {
        start_load(app, ed, &ctx);
    }
    let ce = ed.cut.as_mut().unwrap();
    take_job(ce);
    // everything stays inside the space beside the side panel
    let width = ui.available_width();
    ui.set_max_width(width);

    // which episode: step through the series, or pick one
    let eps: Vec<(String, String)> = app
        .selected
        .as_ref()
        .and_then(|k| app.lib.find(k))
        .map(|s| s.episodes.iter().filter(|e| e.season > 0).map(|e| (e.key.clone(), format!("S{:02}E{:02} · {}", e.season, e.episode, e.title))).collect())
        .unwrap_or_default();
    let now = super::styles_page::preview_episode(app).map(|(_, e)| e.key);
    let at = now.as_ref().and_then(|k| eps.iter().position(|(ek, _)| ek == k));
    let mut go: Option<String> = None;
    if !eps.is_empty() {
        ui.horizontal(|ui| {
            let busy = ce.busy.is_some();
            if ui.add_enabled(!busy && at.map(|i| i > 0).unwrap_or(false), egui::Button::new("◀").fill(RAISED).rounding(7.0).min_size(vec2(32.0, 28.0))).on_hover_text("The episode before").clicked() {
                go = at.map(|i| eps[i - 1].0.clone());
            }
            let shown = at.map(|i| eps[i].1.clone()).unwrap_or_else(|| "Pick an episode".into());
            ui.add_enabled_ui(!busy, |ui| {
                egui::ComboBox::from_id_salt("cut_episode").width(300.0).selected_text(shown).show_ui(ui, |ui| {
                    for (k, label) in &eps {
                        if ui.selectable_label(Some(k) == now.as_ref(), label).clicked() {
                            go = Some(k.clone());
                        }
                    }
                });
            });
            if ui.add_enabled(!busy && at.map(|i| i + 1 < eps.len()).unwrap_or(false), egui::Button::new("▶").fill(RAISED).rounding(7.0).min_size(vec2(32.0, 28.0))).on_hover_text("The next episode").clicked() {
                go = at.map(|i| eps[i + 1].0.clone());
            }
            if let Some(k) = ce.switch_to.clone() {
                ui.add_space(8.0);
                ui.label(RichText::new("This fix isn't saved:").size(12.5).color(WARN));
                if ui.button("Save and go").clicked() {
                    if let Some(d) = &ce.data {
                        let _ = cutout::save_hand(&d.picture, &d.mask);
                    }
                    ce.unsaved = false;
                    go = Some(k);
                } else if ui.button("Drop it and go").clicked() {
                    ce.unsaved = false;
                    go = Some(k);
                } else if ui.button("Stay").clicked() {
                    ce.switch_to = None;
                }
            }
        });
        ui.add_space(6.0);
    }
    if let Some(k) = go {
        if ce.unsaved {
            ce.switch_to = Some(k);
        } else {
            app.preview_ep = Some(k);
            let (tool, brush, snap) = (ce.tool, ce.brush, ce.snap);
            let mut fresh = CutEdit::new();
            (fresh.tool, fresh.brush, fresh.snap) = (tool, brush, snap);
            *ce = fresh;
            // the card (Text) and the Card styles preview follow
            ed.redraw_now();
            app.preview_wanted = Some(Instant::now());
            return;
        }
    }
    let ce = ed.cut.as_mut().unwrap();

    // the tools
    egui::Frame::none().fill(SIDE).stroke(Stroke::new(1.0_f32, BORDER)).rounding(10.0).inner_margin(egui::Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (t, label, tip) in [
                (Tool::Add, "+  Add", "Paint over what should be cut out (right-click paints the other way)"),
                (Tool::Remove, "–  Remove", "Paint over what shouldn't be cut out"),
                (Tool::Box, "▢ Box round a character", "Drag a box round someone it missed: it looks again just inside, zoomed in"),
                (Tool::Pick, "☝ Keep or drop", "Click a character to keep or drop all of them"),
            ] {
                let on = ce.tool == t;
                let b = egui::Button::new(RichText::new(label).size(13.0).color(if on { ON_ACCENT } else { TEXT })).fill(if on { ACCENT } else { RAISED }).rounding(7.0).min_size(vec2(0.0, 28.0));
                if ui.add(b).on_hover_text(tip).clicked() {
                    ce.tool = t;
                }
            }
            ui.separator();
            ui.label(RichText::new("Brush").size(12.0).color(MUTED));
            let mut b = ce.brush * 100.0;
            if ui.add(egui::Slider::new(&mut b, 1.0..=12.0).show_value(false)).changed() {
                ce.brush = b / 100.0;
            }
            ui.add_space(4.0);
            switch(ui, &mut ce.snap, "Snap to edges").on_hover_text("A rough stroke only adds what the model saw under it, so you don't have to paint carefully");
        });
    });
    ui.add_space(8.0);

    let avail = vec2(width, ui.available_height() - 40.0);
    let Some(d) = ce.data.as_mut() else {
        let (rect, _) = ui.allocate_exact_size(vec2(avail.x, (avail.x * 9.0 / 16.0).min(avail.y)), Sense::hover());
        ui.painter().rect_filled(rect, Rounding::same(10.0), TITLE_BAR);
        let msg = match (&ce.error, ce.busy) {
            (Some(e), _) => format!("Couldn't load the picture: {e}"),
            (None, Some(b)) => b.to_string(),
            _ => "Loading…".into(),
        };
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, msg, egui::FontId::proportional(15.0), if ce.error.is_some() { BAD } else { MUTED });
        if ce.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        return;
    };
    let (w, h) = d.img.dimensions();
    let aspect = w as f32 / h as f32;
    let dw = avail.x.min(avail.y * aspect).max(320.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(dw, dw / aspect), Sense::click_and_drag());
    let to_pic = |p: Pos2| pos2((p.x - rect.left()) / rect.width() * w as f32, (p.y - rect.top()) / rect.height() * h as f32);
    let to_screen = |p: Pos2| pos2(rect.left() + p.x / w as f32 * rect.width(), rect.top() + p.y / h as f32 * rect.height());
    let r = ce.brush * h as f32;
    let secondary = ui.input(|i| i.pointer.secondary_down());

    // painting
    if ce.busy.is_none() && matches!(ce.tool, Tool::Add | Tool::Remove) {
        let add = (ce.tool == Tool::Add) != secondary;
        if resp.drag_started_by(egui::PointerButton::Primary) || resp.drag_started_by(egui::PointerButton::Secondary) || resp.clicked() || resp.secondary_clicked() {
            ce.undo.push(d.mask.clone());
            if ce.undo.len() > 30 {
                ce.undo.remove(0);
            }
            ce.redo.clear();
            ce.last = None;
        }
        if resp.dragged() || resp.clicked() || resp.secondary_clicked() || resp.drag_started() {
            if let Some(p) = resp.interact_pointer_pos() {
                let p = to_pic(p);
                let from = ce.last.unwrap_or(p);
                let steps = ((p - from).length() / (r * 0.3).max(1.0)).ceil().max(1.0) as usize;
                for i in 1..=steps {
                    let q = from + (p - from) * (i as f32 / steps as f32);
                    dab(d, q.x, q.y, r, add, ce.snap);
                }
                ce.last = Some(p);
                d.none = false;
                ce.dirty = true;
                ce.unsaved = true;
            }
        }
        if resp.drag_stopped() {
            ce.last = None;
        }
    }
    // a box round someone missed
    if ce.busy.is_none() && ce.tool == Tool::Box {
        if resp.drag_started() {
            ce.box_from = resp.interact_pointer_pos().map(to_pic);
        }
        if resp.drag_stopped() {
            if let (Some(a), Some(b)) = (ce.box_from.take(), resp.interact_pointer_pos().map(to_pic)) {
                let (x0, y0) = (a.x.min(b.x).max(0.0) as u32, a.y.min(b.y).max(0.0) as u32);
                let (x1, y1) = ((a.x.max(b.x) as u32).min(w), (a.y.max(b.y) as u32).min(h));
                if x1 > x0 + 12 && y1 > y0 + 12 {
                    ce.undo.push(d.mask.clone());
                    ce.redo.clear();
                    ce.busy = Some("Looking inside the box…");
                    let img = image::DynamicImage::ImageRgb8(d.img.clone());
                    let kind = ce.kind;
                    let slot = ce.job.clone();
                    let ctx2 = ctx.clone();
                    std::thread::spawn(move || {
                        let r = cutout::look_in_box(&img, kind, (x0, y0, x1, y1)).map(|m| (x0, y0, m));
                        *slot.lock().unwrap() = Some(Job::Box(r));
                        ctx2.request_repaint();
                    });
                }
            }
        }
    }
    // keep or drop a whole character
    if ce.busy.is_none() && ce.tool == Tool::Pick && resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos().map(to_pic) {
            let (x, y) = ((p.x as u32).min(w - 1), (p.y as u32).min(h - 1));
            if d.mask.get_pixel(x, y)[0] >= 128 {
                ce.undo.push(d.mask.clone());
                let m = &d.mask;
                let part = flood(w, h, x, y, |x, y| m.get_pixel(x, y)[0] >= 40);
                for (x, y) in part {
                    d.mask.put_pixel(x, y, image::Luma([0]));
                }
                ce.note = Some("Dropped – click again to bring them back".into());
            } else if d.raw.get_pixel(x, y)[0] >= 90 {
                ce.undo.push(d.mask.clone());
                let raw = &d.raw;
                let part = flood(w, h, x, y, |x, y| raw.get_pixel(x, y)[0] >= 60);
                for (x, y) in part {
                    let v = ((d.raw.get_pixel(x, y)[0] as f32 - 40.0) / 120.0).clamp(0.0, 1.0) * 255.0;
                    let q = d.mask.get_pixel_mut(x, y);
                    q[0] = q[0].max(v as u8);
                }
                ce.note = None;
            } else {
                ce.note = Some("Nobody found there – paint them in with Add, or draw a box round them".into());
            }
            ce.redo.clear();
            d.none = false;
            ce.dirty = true;
            ce.unsaved = true;
        }
    }

    // the picture, redone as it changes (not more than about 20 times a second while painting)
    if ce.dirty && ce.composed.map(|t| t.elapsed() > Duration::from_millis(50)).unwrap_or(true) {
        let img = compose(d);
        ce.tex = Some(ctx.load_texture("cut-edit", img, egui::TextureOptions::LINEAR));
        ce.dirty = false;
        ce.composed = Some(Instant::now());
    } else if ce.dirty {
        ctx.request_repaint_after(Duration::from_millis(50));
    }
    let p = ui.painter_at(rect);
    if let Some(t) = &ce.tex {
        p.image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    if d.none {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, "No cut-out on this card", egui::FontId::proportional(18.0), SOFT);
    }
    if let (Some(a), Some(b)) = (ce.box_from, resp.interact_pointer_pos()) {
        p.rect_stroke(Rect::from_two_pos(to_screen(a), b), Rounding::ZERO, Stroke::new(2.0_f32, Color32::WHITE));
    }
    if let Some(hp) = resp.hover_pos() {
        match ce.tool {
            Tool::Add | Tool::Remove => {
                let add = (ce.tool == Tool::Add) != secondary;
                let rs = r / h as f32 * rect.height();
                p.circle_stroke(hp, rs, Stroke::new(2.0_f32, if add { Color32::WHITE } else { Color32::from_rgb(255, 90, 90) }));
            }
            Tool::Box => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
            Tool::Pick => ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand),
        }
    }
    if ce.busy.is_some() {
        p.rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(110));
        p.text(rect.center(), egui::Align2::CENTER_CENTER, ce.busy.unwrap_or(""), egui::FontId::proportional(16.0), TEXT);
        ctx.request_repaint_after(Duration::from_millis(200));
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{} · amber edge = cut out, dimmed = left in the background", d.name)).size(12.5).color(MUTED));
        if let Some(n) = &ce.note {
            ui.label(RichText::new(n).size(12.5).color(WARN));
        }
        if let Some(e) = &ce.error {
            ui.label(RichText::new(e).size(12.5).color(BAD));
        }
    });
}

/// The side panel in Cut-out: what the tools do, and saving the fix
pub fn panel(app: &mut App, ed: &mut Editor, ui: &mut egui::Ui, leave: &mut bool) {
    let Some(ce) = ed.cut.as_mut() else { return };
    caps(ui, "Fix the cut-out");
    ui.add_space(4.0);
    for (b, t) in [
        ("Add / Remove", "paint over what should or shouldn't be cut out. Right-click paints the other way."),
        ("Snap to edges", "a rough stroke only adds what the model saw under it."),
        ("Box round a character", "drag round someone it missed (small, faint or blurred) and it looks again just there."),
        ("Keep or drop", "click a character to keep or drop all of them."),
    ] {
        ui.label(RichText::new(format!("{b}: {t}")).size(12.5).color(SOFT));
        ui.add_space(2.0);
    }
    ui.add_space(6.0);
    ui.label(RichText::new("The fix is kept for this episode's picture, and its card uses it every time it's made. The title's clear spot is found again from it.").size(12.0).color(MUTED));
    ui.add_space(10.0);
    let full = ui.available_width();
    let busy = ce.busy.is_some();
    ui.horizontal(|ui| {
        if tool_btn(ui, "↩ Undo", !ce.undo.is_empty() && !busy, "Undo (Ctrl+Z)") {
            ce.undo();
        }
        if tool_btn(ui, "Redo ↪", !ce.redo.is_empty() && !busy, "Redo (Ctrl+Y)") {
            ce.redo();
        }
    });
    ui.add_space(6.0);
    let picture = ce.data.as_ref().map(|d| d.picture.clone());
    let mut reload = false;
    let mut redraw = false;
    ui.add_enabled_ui(picture.is_some() && !busy, |ui| {
        if ui.add_sized(vec2(full, 32.0), egui::Button::new("Back to automatic").fill(RAISED).rounding(8.0)).on_hover_text("Drop the fix and use the cut-out that's found").clicked() {
            if let Some(p) = &picture {
                cutout::clear_hand(p);
            }
            reload = true;
            redraw = true;
            app.toast("Back to the automatic cut-out".to_string(), true);
        }
        ui.add_space(4.0);
        if ui.add_sized(vec2(full, 32.0), egui::Button::new("No cut-out").fill(RAISED).rounding(8.0)).on_hover_text("Draw this episode's card without cutting anyone out").clicked() {
            if let (Some(p), Some(d)) = (&picture, ce.data.as_mut()) {
                cutout::save_hand_none(p);
                d.mask = GrayImage::new(d.mask.width(), d.mask.height());
                d.none = true;
                ce.dirty = true;
                ce.unsaved = false;
            }
            redraw = true;
        }
    });
    if reload {
        ce.data = None;
        ce.tex = None;
    }

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        let full = ui.available_width();
        if ui.add_sized(vec2(full, 34.0), egui::Button::new("Back to Card styles").fill(RAISED).rounding(8.0)).clicked() {
            *leave = true;
        }
        ui.add_space(6.0);
        let card = ed.from_card.clone();
        let mut remake = false;
        if let Some(card) = &card {
            ui.add_enabled_ui(!busy && ce.data.is_some(), |ui| {
                let b = egui::Button::new(RichText::new("Save and remake this card").font(bold(14.0)).color(ACCENT_HOVER)).fill(ACCENT_DIM).stroke(Stroke::new(1.0_f32, ACCENT)).rounding(8.0);
                if ui.add_sized(vec2(full, 38.0), b).on_hover_text(format!("Keep this fix and make {} again", card.2)).clicked() {
                    remake = true;
                }
            });
            ui.add_space(6.0);
        }
        ui.add_enabled_ui(ce.unsaved && !busy, |ui| {
            let b = egui::Button::new(RichText::new("Save").font(bold(14.0)).color(ON_ACCENT)).fill(ACCENT).rounding(8.0);
            if ui.add_sized(vec2(full, 38.0), b).on_hover_text("Keep this fix for the episode's picture (its card uses it the next time it's made)").clicked() {
                if let Some(d) = &ce.data {
                    match cutout::save_hand(&d.picture, &d.mask) {
                        Ok(()) => {
                            ce.unsaved = false;
                            redraw = true;
                            app.toast(format!("Cut-out fixed for {}", d.name), true);
                        }
                        Err(e) => ce.error = Some(e),
                    }
                }
            }
        });
        if remake {
            if let (Some(d), Some(card)) = (&ce.data, &card) {
                let saved = if ce.unsaved { cutout::save_hand(&d.picture, &d.mask) } else { Ok(()) };
                match saved {
                    Ok(()) => {
                        ce.unsaved = false;
                        redraw = true;
                        super::editor_page::remake_card(app, ui.ctx(), card);
                        app.toast(format!("Saved – making {} again", card.2), true);
                    }
                    Err(e) => ce.error = Some(e),
                }
            }
        }
    });
    if redraw {
        ed.redraw_now();
        app.preview_wanted = Some(Instant::now());
    }
}

fn tool_btn(ui: &mut egui::Ui, label: &str, enabled: bool, tip: &str) -> bool {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(label).size(13.0)).fill(RAISED).rounding(7.0).min_size(vec2(0.0, 28.0))).on_hover_text(tip).clicked()
}
