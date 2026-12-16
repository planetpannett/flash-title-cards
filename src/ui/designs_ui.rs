//! Card designs in the window: the Design part of a card's right-click menu, the "Copy card
//! design…" box (the card's pieces are found for you; click them to choose what to copy), and
//! the saved designs on the Card styles page.
use super::editor_page::{self, El, Shots};
use super::theme::*;
use super::App;
use crate::designs::{self, Design, KeptDesign, INDEX, STYLE, TITLE};
use crate::engine;
use crate::library::{Episode, Library, Series};
use crate::pipeline::{self, CardOptions};
use egui::{pos2, vec2, Color32, Rect, RichText, Rounding, Sense, Stroke};
use std::sync::{Arc, Mutex};

/// A design copied, to paste on another series
#[derive(Clone, Debug)]
pub struct DesignClip {
    pub design: Design,
    pub from: String,
}

/// One piece of the card in the copy box
struct Part {
    key: String,
    name: String,
    what: &'static str,
    rect: Option<Rect>,
}

/// The "Copy card design…" box
pub struct CopyDialog {
    title: String,
    style: String,
    options: CardOptions,
    found: Arc<Mutex<Option<Result<Shots, String>>>>,
    card: Option<egui::TextureHandle>,
    parts: Vec<Part>,
    picked: Vec<String>,
    name: String,
    error: Option<String>,
    /// opened to save the design under a name
    save: bool,
}

/// Open the copy box for a series (drawing the card with `ep`, or its first episode)
pub fn open_copy(app: &mut App, ctx: &egui::Context, series_key: &str, ep_key: Option<&str>) {
    open_copy_as(app, ctx, series_key, ep_key, false)
}

/// The same box, set up to save the whole design under a name (`save`)
pub fn open_copy_as(app: &mut App, ctx: &egui::Context, series_key: &str, ep_key: Option<&str>, save: bool) {
    let Some(series) = app.lib.find(series_key).cloned() else { return };
    let cfg = app.lib.config_for(series_key);
    let (style, options) = engine::style_and_options(&app.settings, &cfg);
    let ep: Option<Episode> = ep_key
        .and_then(|k| series.episodes.iter().find(|e| e.key == k))
        .or_else(|| series.episodes.iter().find(|e| e.season > 0))
        .or(series.episodes.first())
        .cloned();
    let found = Arc::new(Mutex::new(None));
    {
        let settings = app.settings.clone();
        let (style, options) = (style.clone(), options.clone());
        let block = pipeline::moves_as_block(&style);
        let slot = found.clone();
        let ctx = ctx.clone();
        let plex = app.settings.plex_ready();
        std::thread::spawn(move || {
            let pair: Option<(&Series, &Episode)> = match (&ep, plex) {
                (Some(e), true) => Some((&series, e)),
                _ => None,
            };
            let r = editor_page::draw_all_as("design", &settings, &style, &options, block, pair);
            *slot.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }
    let title = app.lib.find(series_key).map(|s| s.title.clone()).unwrap_or_default();
    app.copy_dialog = Some(CopyDialog {
        title,
        style,
        options,
        found,
        card: None,
        parts: Vec::new(),
        picked: if save { vec![TITLE.to_string(), INDEX.to_string(), STYLE.to_string()] } else { vec![TITLE.to_string(), INDEX.to_string()] },
        name: if save { format!("{} design", app.lib.find(series_key).map(|s| s.title.clone()).unwrap_or_default()) } else { String::new() },
        save,
        error: None,
    });
}

fn part_key(el: &El) -> String {
    match el {
        El::Text(k) if k == "title" || k.starts_with("line") => TITLE.into(),
        El::Text(_) => INDEX.into(),
        El::Shape(n) => format!("shape{n}"),
    }
}

/// Group the pieces the editor found into the parts a design can hold
fn parts_from(shots: &Shots) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let mut shape_kinds: Vec<&'static str> = Vec::new();
    for (el, r, _, _) in &shots.pieces {
        let key = part_key(el);
        if let Some(p) = parts.iter_mut().find(|p| p.key == key) {
            p.rect = Some(p.rect.map(|x| x.union(*r)).unwrap_or(*r));
            continue;
        }
        let (name, what) = match el {
            El::Text(_) if key == TITLE => ("Title text".to_string(), "Font, colour, size, shadow, outline, position"),
            El::Text(_) => ("Season and episode text".to_string(), "Font, colour, size, position"),
            El::Shape(_) => {
                let kind = editor_page::kind_of(Some(*r));
                let n = shape_kinds.iter().filter(|k| **k == kind).count();
                shape_kinds.push(kind);
                (if n == 0 { kind.to_string() } else { format!("{kind} {}", n + 1) }, "Colour, size, position")
            }
        };
        parts.push(Part { key, name, what, rect: Some(*r) });
    }
    for (key, name, what) in [(TITLE, "Title text", "Font, colour, size, shadow, outline, position"), (INDEX, "Season and episode text", "Font, colour, size, position")] {
        if !parts.iter().any(|p| p.key == key) {
            parts.push(Part { key: key.into(), name: name.into(), what, rect: None });
        }
    }
    parts.sort_by_key(|p| match p.key.as_str() {
        TITLE => 0,
        INDEX => 1,
        _ => 2,
    });
    parts.push(Part { key: STYLE.into(), name: "Everything else".into(), what: "The style itself and its own options", rect: None });
    parts
}

pub fn copy_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut d) = app.copy_dialog.take() else { return };
    if d.card.is_none() && d.error.is_none() {
        if let Some(r) = d.found.lock().unwrap().take() {
            match r {
                Ok(shots) => {
                    d.parts = parts_from(&shots);
                    d.card = shots.card.map(|i| ctx.load_texture("design-card", i, egui::TextureOptions::LINEAR));
                }
                Err(e) => d.error = Some(e),
            }
        }
    }
    let mut open = true;
    let mut go = false;
    let mut cancel = false;
    egui::Window::new(format!("{} – {}", if d.save { "Save card design" } else { "Copy card design" }, d.title))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .fixed_size(vec2(980.0, 0.0))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            muted(
                ui,
                "The pieces of the card are found for you – click them on the card (or tick them) to choose what to copy. Text only is picked to begin with. Then copy it to paste on another series, save it as a named design, or both.",
            );
            ui.add_space(10.0);
            ui.horizontal_top(|ui| {
                // the card with its pieces
                let (rect, resp) = ui.allocate_exact_size(vec2(600.0, 337.5), Sense::click());
                let p = ui.painter_at(rect);
                p.rect_filled(rect, Rounding::same(10.0), TITLE_BAR);
                let to_screen = |r: Rect| Rect::from_min_max(rect.lerp_inside(r.min.to_vec2()), rect.lerp_inside(r.max.to_vec2()));
                match (&d.card, &d.error) {
                    (Some(tex), _) => {
                        p.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        let pointer = resp.hover_pos();
                        let mut clicked: Option<String> = None;
                        // smaller pieces on top, so a box round text doesn't hide the text
                        let mut order: Vec<&Part> = d.parts.iter().filter(|pt| pt.rect.is_some()).collect();
                        order.sort_by(|a, b| b.rect.unwrap().area().total_cmp(&a.rect.unwrap().area()));
                        let hit = pointer.and_then(|pp| order.iter().rev().find(|pt| to_screen(pt.rect.unwrap()).expand(4.0).contains(pp)).map(|pt| pt.key.clone()));
                        let mut tags: Vec<Rect> = Vec::new();
                        for pt in &order {
                            let r = to_screen(pt.rect.unwrap()).expand(4.0);
                            let on = d.picked.contains(&pt.key);
                            if on {
                                p.rect_filled(r, Rounding::same(4.0), Color32::from_rgba_unmultiplied(229, 160, 13, 26));
                                p.rect_stroke(r, Rounding::same(4.0), Stroke::new(2.0_f32, ACCENT));
                            } else {
                                let a = if hit.as_deref() == Some(pt.key.as_str()) { 220 } else { 115 };
                                p.rect_stroke(r, Rounding::same(4.0), Stroke::new(1.0_f32, Color32::from_white_alpha(a)));
                            }
                            let tag = if on { "Copy" } else { "Click to copy" };
                            let g = p.layout_no_wrap(tag.into(), bold(11.0), if on { ON_ACCENT } else { TEXT });
                            let mut tr = Rect::from_min_size(pos2(r.right() - g.size().x - 12.0, (r.top() - g.size().y - 8.0).max(rect.top() + 2.0)), g.size() + vec2(12.0, 5.0));
                            if tags.iter().any(|t| t.intersects(tr)) {
                                // another piece's tag is there: put this one under its box
                                tr = Rect::from_min_size(pos2(tr.left(), (r.bottom() + 3.0).min(rect.bottom() - tr.height() - 2.0)), tr.size());
                            }
                            tags.push(tr);
                            p.rect_filled(tr, Rounding::same(tr.height() / 2.0), if on { ACCENT } else { Color32::from_black_alpha(160) });
                            p.galley(tr.min + vec2(6.0, 2.5), g, if on { ON_ACCENT } else { TEXT });
                        }
                        if resp.clicked() {
                            clicked = hit.clone();
                        }
                        if hit.is_some() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if let Some(k) = clicked {
                            toggle(&mut d.picked, &k);
                        }
                    }
                    (None, Some(e)) => {
                        p.text(rect.center(), egui::Align2::CENTER_CENTER, format!("Couldn't draw the card: {e}"), egui::FontId::proportional(13.0), BAD);
                    }
                    (None, None) => {
                        egui::Spinner::new().size(26.0).paint_at(ui, Rect::from_center_size(rect.center(), vec2(30.0, 30.0)));
                        p.text(rect.center() + vec2(0.0, 32.0), egui::Align2::CENTER_CENTER, "Finding the pieces of the card…", egui::FontId::proportional(13.0), MUTED);
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                    }
                }
                ui.add_space(12.0);
                // the parts, to tick
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    let rows: Vec<(String, String, &'static str)> = if d.parts.is_empty() {
                        vec![
                            (TITLE.into(), "Title text".into(), "Font, colour, size, shadow, outline, position"),
                            (INDEX.into(), "Season and episode text".into(), "Font, colour, size, position"),
                            (STYLE.into(), "Everything else".into(), "The style itself and its own options"),
                        ]
                    } else {
                        d.parts.iter().map(|pt| (pt.key.clone(), pt.name.clone(), pt.what)).collect()
                    };
                    for (key, name, what) in rows {
                        let on = d.picked.contains(&key);
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
                        let (bg, edge) = if on { (Color32::from_rgb(31, 28, 18), Color32::from_rgb(90, 69, 18)) } else { (FIELD, BORDER) };
                        ui.painter().rect(r, Rounding::same(10.0), bg, Stroke::new(1.0_f32, edge));
                        let cb = Rect::from_center_size(pos2(r.left() + 21.0, r.center().y), vec2(18.0, 18.0));
                        ui.painter().rect(cb, Rounding::same(5.0), if on { ACCENT } else { BG }, Stroke::new(1.0_f32, if on { ACCENT } else { Color32::from_rgb(74, 80, 89) }));
                        if on {
                            ui.painter().text(cb.center(), egui::Align2::CENTER_CENTER, "✔", egui::FontId::proportional(12.0), ON_ACCENT);
                        }
                        ui.painter().text(pos2(r.left() + 40.0, r.top() + 16.0), egui::Align2::LEFT_CENTER, name, bold(13.5), TEXT);
                        ui.painter().text(pos2(r.left() + 40.0, r.top() + 34.0), egui::Align2::LEFT_CENTER, what, egui::FontId::proportional(12.0), MUTED);
                        if resp.clicked() {
                            toggle(&mut d.picked, &key);
                        }
                        ui.add_space(6.0);
                    }
                    ui.add_space(6.0);
                    field(ui, if d.save { "Design name" } else { "Save as a design (optional)" }, |ui| {
                        text_field(ui, &mut d.name, "Give it a name to keep it", false, ui.available_width() - 4.0);
                    });
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let other = !d.picked.contains(&STYLE.to_string());
                if other {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Text only on a different style: the font, colours, size, shadow and outline go across; where it sits is matched as closely as that style allows.")
                                .size(12.0)
                                .color(MUTED),
                        )
                        .wrap(),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if d.save { "Save design" } else if d.name.trim().is_empty() { "Copy design" } else { "Copy and save design" };
                    ui.add_enabled_ui(!d.picked.is_empty() && !(d.save && d.name.trim().is_empty()), |ui| {
                        if primary(ui, label).clicked() {
                            go = true;
                        }
                    });
                    if ui.add_sized(vec2(90.0, 34.0), egui::Button::new("Cancel").fill(RAISED).rounding(8.0)).clicked() {
                        cancel = true;
                    }
                });
            });
        });
    if cancel {
        open = false;
    }
    if go {
        let design = designs::copy(&d.name, &d.style, &d.options, &d.picked);
        let what = designs::parts_text(&design.parts);
        if !design.name.is_empty() {
            app.settings.designs.retain(|x| !x.name.eq_ignore_ascii_case(&design.name));
            app.settings.designs.push(design.clone());
            app.settings.designs.sort_by_key(|x| x.name.to_lowercase());
            app.draft.designs = app.settings.designs.clone();
            let _ = app.settings.save();
            app.toast(format!("Saved \"{}\" ({}) – right-click another series to paste it", design.name, what.to_lowercase()), true);
        } else {
            app.toast(format!("Copied {} from {} – right-click another series to paste it", what.to_lowercase(), d.title), true);
        }
        app.design_clip = Some(DesignClip { design, from: d.title.clone() });
        open = false;
    }
    if open {
        app.copy_dialog = Some(d);
    }
}

fn toggle(v: &mut Vec<String>, k: &str) {
    if let Some(i) = v.iter().position(|x| x == k) {
        v.remove(i);
    } else {
        v.push(k.to_string());
    }
}

/// Put a design on a series: the series keeps its own copy, to put back later
pub fn paste_design(app: &mut App, series_key: &str, design: &Design, from: &str) {
    let cfg = app.lib.config_for(series_key);
    let (style, opts) = engine::style_and_options(&app.settings, &cfg);
    let (new_style, new_opts) = designs::apply(design, &style, &opts);
    let name = if !design.name.is_empty() {
        design.name.clone()
    } else if !from.is_empty() {
        format!("From {from}")
    } else {
        String::new()
    };
    set_series(app, series_key, &new_style, &new_opts, Some(KeptDesign { name, style: new_style.clone(), options: new_opts.clone() }));
    let title = app.lib.find(series_key).map(|s| s.title.clone()).unwrap_or_default();
    app.toast(format!("{title} now has {} – Continue makes its cards", if design.name.is_empty() { "the design".to_string() } else { format!("\"{}\"", design.name) }), true);
}

/// Put back the design a series was given
pub fn put_back(app: &mut App, series_key: &str) {
    let Some(kept) = app.lib.config_for(series_key).design else { return };
    set_series(app, series_key, &kept.style, &kept.options, Some(kept.clone()));
    let title = app.lib.find(series_key).map(|s| s.title.clone()).unwrap_or_default();
    app.toast(format!("{title} has its design back"), true);
}

fn set_series(app: &mut App, series_key: &str, style: &str, opts: &CardOptions, kept: Option<KeptDesign>) {
    let key = series_key.to_string();
    let (style, opts) = (style.to_string(), opts.clone());
    match Library::update(|l| {
        let c = l.config.entry(key.clone()).or_default();
        c.style = Some(style.clone());
        c.options = Some(opts.clone());
        c.design = kept.clone();
    }) {
        Ok(lib) => app.set_lib(lib),
        Err(e) => app.toast(e, false),
    }
}

/// The series that use the same design as this one: the same saved design, or (for a series
/// without one) the same style and settings
fn used_on(app: &App, series_key: &str) -> Vec<(String, String)> {
    let cfg = app.lib.config_for(series_key);
    let mine = engine::style_and_options(&app.settings, &cfg);
    let named = cfg.design.as_ref().map(|k| k.name.clone()).filter(|n| !n.is_empty());
    let mut out = Vec::new();
    for s in &app.lib.series {
        let c = app.lib.config_for(&s.key);
        let same = match &named {
            Some(n) => c.design.as_ref().map(|k| &k.name == n).unwrap_or(false),
            None => c.design.is_none() && engine::style_and_options(&app.settings, &c) == mine,
        };
        if same {
            out.push((s.title.clone(), s.library.clone()));
        }
    }
    out
}

/// The Design part of a right-click menu: which design the series' cards use, where else it's
/// used, and copying, pasting and putting it back
pub fn design_menu(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context, series_key: &str, ep_key: Option<&str>) {
    let cfg = app.lib.config_for(series_key);
    let (style, opts) = engine::style_and_options(&app.settings, &cfg);
    let name = match &cfg.design {
        Some(k) if !k.name.is_empty() => k.name.clone(),
        _ => pipeline::style(&style).map(|s| s.name.clone()).unwrap_or(style.clone()),
    };
    ui.set_max_width(300.0);
    egui::Frame::none().fill(FIELD).rounding(8.0).inner_margin(egui::Margin::symmetric(10.0, 8.0)).show(ui, |ui| {
        ui.set_width(280.0);
        caps(ui, "Design");
        ui.label(RichText::new(&name).font(bold(14.0)).color(ACCENT_HOVER));
        ui.label(RichText::new(designs::describe(&style, &opts)).size(12.0).color(MUTED));
        let used = used_on(app, series_key);
        egui::CollapsingHeader::new(RichText::new(format!("Used on {} series", used.len())).size(12.5))
            .id_salt(("used_on", series_key))
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                    for (t, lib) in used {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(t).size(12.5));
                            if !lib.is_empty() {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(lib).size(11.5).color(MUTED));
                                });
                            }
                        });
                    }
                });
            });
    });
    ui.add_space(4.0);
    design_items(app, ui, ctx, series_key, ep_key);
}

/// The two-line top of a card's compact right-click menu: the episode, its design, and how
/// many series use that design
pub fn design_header(app: &mut App, ui: &mut egui::Ui, series_key: &str, ep_label: &str) {
    let cfg = app.lib.config_for(series_key);
    let (style, opts) = engine::style_and_options(&app.settings, &cfg);
    let name = match &cfg.design {
        Some(k) if !k.name.is_empty() => k.name.clone(),
        _ => pipeline::style(&style).map(|s| s.name.clone()).unwrap_or(style.clone()),
    };
    let what = designs::describe(&style, &opts);
    let extra = what.strip_prefix(&name).map(|r| r.trim_start_matches([' ', '·']).to_string()).unwrap_or(what.clone());
    egui::Frame::none().inner_margin(egui::Margin { left: 8.0, right: 8.0, top: 4.0, bottom: 2.0 }).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(RichText::new(format!("{ep_label} · {name}")).size(12.0).strong().color(ACCENT_HOVER));
            if !extra.is_empty() {
                ui.label(RichText::new(format!(" · {extra}")).size(12.0).color(MUTED));
            }
        });
        let n = used_on(app, series_key).len();
        ui.label(RichText::new(format!("Design used on {n} series")).size(11.5).color(MUTED));
    });
}

/// Copy, save, paste, use a saved design and put back – the Design side menu
pub fn design_items(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context, series_key: &str, ep_key: Option<&str>) {
    let cfg = app.lib.config_for(series_key);
    let (style, opts) = engine::style_and_options(&app.settings, &cfg);
    if style == "sticker cut" {
        if ui.button("Fix the cut-out…").on_hover_text("Fix the characters cut out of this episode's picture, in Move text").clicked() {
            super::editor_page::open_cut(app, series_key, ep_key);
            ui.close_menu();
        }
    }
    if ui.button("Copy card design…").clicked() {
        open_copy(app, ctx, series_key, ep_key);
        ui.close_menu();
    }
    if ui.button("Save this design…").on_hover_text("Keep this card's design under a name, to use on other series").clicked() {
        open_copy_as(app, ctx, series_key, ep_key, true);
        ui.close_menu();
    }
    let clip = app.design_clip.clone();
    let label = match &clip {
        Some(c) => {
            let what = if c.design.name.is_empty() { designs::parts_text(&c.design.parts) } else { c.design.name.clone() };
            if c.from.is_empty() {
                format!("Paste design ({what})")
            } else {
                format!("Paste design ({what} from {})", c.from)
            }
        }
        None => "Paste design".to_string(),
    };
    if ui.add_enabled(clip.is_some(), egui::Button::new(label)).clicked() {
        if let Some(c) = clip {
            paste_design(app, series_key, &c.design, &c.from);
        }
        ui.close_menu();
    }
    let saved = app.settings.designs.clone();
    ui.add_enabled_ui(!saved.is_empty(), |ui| {
        ui.menu_button(if saved.is_empty() { "Use a saved design (none yet)" } else { "Use a saved design" }, |ui| {
            super::compact_menu(ui, 240.0);
            for d in &saved {
                let info = format!("{} · {}", designs::parts_text(&d.parts), pipeline::style(&d.style).map(|s| s.name.clone()).unwrap_or_default());
                if ui.add(egui::Button::new(RichText::new(&d.name).strong())).on_hover_text(info).clicked() {
                    paste_design(app, series_key, d, "");
                    ui.close_menu();
                }
            }
        });
    });
    let can_put_back = cfg.design.as_ref().map(|k| k.style != style || k.options != opts).unwrap_or(false);
    if ui
        .add_enabled(can_put_back, egui::Button::new("Put this series' design back"))
        .on_hover_text("The design this series was given, as it was")
        .clicked()
    {
        put_back(app, series_key);
        ui.close_menu();
    }
}

/// Saved designs, on the Card styles page
pub fn saved_designs_window(app: &mut App, ctx: &egui::Context) {
    if !app.designs_open {
        return;
    }
    let mut open = true;
    let mut remove: Option<String> = None;
    egui::Window::new("Saved designs")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            if app.settings.designs.is_empty() {
                muted(ui, "No designs saved yet. Right-click a card in the Library and choose Copy card design… – give it a name to keep it here.");
                return;
            }
            muted(ui, "Right-click a series' card and choose Use a saved design to put one on it.");
            ui.add_space(6.0);
            for d in app.settings.designs.clone() {
                let count = app.lib.config.values().filter(|c| c.design.as_ref().map(|k| k.name == d.name).unwrap_or(false)).count();
                let what = if d.parts.iter().any(|p| p == STYLE) {
                    pipeline::style(&d.style).map(|s| s.name.clone()).unwrap_or_default()
                } else {
                    designs::parts_text(&d.parts)
                };
                egui::Frame::none().fill(FIELD).stroke(Stroke::new(1.0_f32, BORDER)).rounding(10.0).inner_margin(egui::Margin::symmetric(12.0, 8.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&d.name).font(bold(14.0)));
                            ui.label(RichText::new(format!("{what} · {count} series")).size(12.0).color(MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("Delete").color(BAD)).fill(Color32::TRANSPARENT)).on_hover_text("Series that use it keep their own copy").clicked() {
                                remove = Some(d.name.clone());
                            }
                        });
                    });
                });
                ui.add_space(4.0);
            }
        });
    if let Some(n) = remove {
        app.settings.designs.retain(|d| d.name != n);
        app.draft.designs = app.settings.designs.clone();
        let _ = app.settings.save();
        app.toast(format!("Deleted \"{n}\" – series using it keep their own copy"), true);
    }
    app.designs_open = open;
}
