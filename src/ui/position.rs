//! Text position: move a style's writing – and any box, bar or line that goes with it – to the
//! left, right, top or bottom of the card. The card is drawn once to find its pieces (as the
//! style editor does), and the moves that put them on that side are kept with the options.
use crate::engine;
use super::editor_page::{self, El};
use crate::library::{Episode, Series};
use crate::pipeline::{self, CardOptions};
use crate::settings::Settings;

/// Across the card, and up and down it, chosen separately ("" = where the style puts it)
pub const ACROSS: [(&str, &str); 3] = [("left", "Left"), ("middle", "Middle"), ("right", "Right")];
pub const UPDOWN: [(&str, &str); 3] = [("top", "Top"), ("middle", "Middle"), ("bottom", "Bottom")];

/// A position as (across, up/down): "right,middle". Older single words still read: "left" and
/// "right" keep the height, "top" and "bottom" go to the middle across.
pub fn parse(pos: &str) -> (String, String) {
    match pos.trim() {
        "" => (String::new(), String::new()),
        "left" | "right" => (pos.trim().into(), String::new()),
        "top" | "bottom" => ("middle".into(), pos.trim().into()),
        p => {
            let (a, b) = p.split_once(',').unwrap_or((p, ""));
            (a.trim().to_string(), b.trim().to_string())
        }
    }
}

pub fn join(across: &str, updown: &str) -> String {
    if across.is_empty() && updown.is_empty() {
        String::new()
    } else {
        format!("{across},{updown}")
    }
}

/// How a position reads: "Top right", "Left", "Middle"
pub fn describe(pos: &str) -> String {
    let (a, u) = parse(pos);
    let t = match (u.as_str(), a.as_str()) {
        ("", "") => return "where the style puts it".into(),
        ("", a) | (a, "") => a.to_string(),
        ("middle", "middle") => "middle".into(),
        (u, a) => format!("{u} {a}"),
    };
    t
}

/// The options with any earlier position (and the moves it made) taken off
pub fn without_position(o: &CardOptions) -> CardOptions {
    let mut o = o.clone();
    if o.values.remove("ftc_position").is_some() {
        o.values.retain(|k, _| !(k.starts_with("ftc_") && (k.ends_with("_x") || k.ends_with("_y") || k.ends_with("_link"))));
        o.values.remove("fade_side");
    }
    o
}

/// The writing and what goes with it on a card: each piece and the box round them all
/// (fractions of the card)
#[derive(Clone)]
pub struct Group {
    pub pieces: Vec<(El, egui::Rect)>,
    pub rect: egui::Rect,
}

/// Find the writing (and the boxes, bars and lines round it) by drawing the card
pub fn measure(s: &Settings, style: &str, base: &CardOptions, ep: Option<(&Series, &Episode)>, tag: &str) -> Result<Group, String> {
    let block = pipeline::moves_as_block(style);
    let shots = editor_page::draw_all_as(tag, s, style, base, block, ep)?;
    let texts: Vec<(El, egui::Rect)> = shots.pieces.iter().filter(|p| matches!(p.0, El::Text(_))).map(|p| (p.0.clone(), p.1)).collect();
    let Some(text_box) = texts.iter().map(|t| t.1).reduce(|a, b| a.union(b)) else {
        return Err("this style has no writing to move".into());
    };
    // boxes, bars and lines round the writing go with it (full-width bars stay)
    let mut pieces: Vec<(El, egui::Rect)> = texts.clone();
    for p in shots.pieces.iter().filter(|p| matches!(p.0, El::Shape(_))) {
        let r = p.1;
        if r.width() < 0.8 && r.intersects(text_box.expand(0.02)) {
            pieces.push((p.0.clone(), r));
        }
    }
    let rect = pieces.iter().map(|p| p.1).reduce(|a, b| a.union(b)).unwrap_or(text_box);
    Ok(Group { pieces, rect })
}

/// Where the writing (and the boxes and lines round it) is, for Put the title in a clear spot:
/// like `measure`, but with as few drawings as it can, all at once – the card, the card with no
/// writing, and without the season or the episode text (to know how they're drawn); the
/// gradient is left out (it doesn't move anything) and the picture is the one already here
fn measure_for_spot(s: &Settings, style: &str, base: &CardOptions, ep: (&Series, &Episode), picture: &std::path::Path, tag: &str) -> Result<Group, String> {
    use egui::{pos2, Rect};
    const W: u32 = 960;
    const H: u32 = 540;
    let mut opts = base.clone();
    for k in ["ftc_title_gradient", "ftc_title_gradient_dir", "ftc_index_gradient", "ftc_index_gradient_from"] {
        opts.values.remove(k);
    }
    let block = pipeline::moves_as_block(style);
    let dir = crate::paths::temp_dir();
    let file = |n: &str| dir.join(format!("{tag}-{n}.png"));
    let mut small = s.clone();
    small.card_size = format!("{W}x{H}");
    small.quality = 85;
    let info = engine::episode_info(ep.0, ep.1);
    let logo = engine::ensure_logo(s, ep.0);
    let hide = |keys: &[&str]| {
        let mut o = opts.clone();
        for k in keys {
            o.values.insert(format!("ftc_{k}_hide"), "1".into());
        }
        o
    };
    let draw = |jobs: Vec<(String, CardOptions)>| -> Vec<Option<engine::RenderInfo>> {
        std::thread::scope(|sc| {
            let hs: Vec<_> = jobs
                .iter()
                .map(|(n, o)| {
                    let f = file(n);
                    let _ = std::fs::remove_file(&f);
                    let (small, info, logo) = (&small, &info, logo.clone());
                    sc.spawn(move || engine::render(small, style, o, info, picture, logo, &f, "normal").ok())
                })
                .collect();
            hs.into_iter().map(|h| h.join().ok().flatten()).collect()
        })
    };
    let mut jobs = vec![("card".to_string(), opts.clone())];
    if block {
        jobs.push(("bare".into(), hide(&["title", "season", "episode", "index"])));
    } else {
        for k in ["title", "season", "episode", "index"] {
            jobs.push((format!("t-{k}"), hide(&[k])));
        }
    }
    let done = draw(jobs);
    let shapes = if block { 0 } else { done[0].as_ref().map(|i| i.shapes).unwrap_or(0).min(8) };
    if shapes > 0 {
        draw((0..shapes).map(|n| (format!("s{n}"), { let mut o = opts.clone(); o.values.insert(format!("ftc_shape{n}_hide"), "1".into()); o })).collect());
    }
    let read = |n: &str| image::open(file(n)).ok().map(|i| i.to_rgb8()).filter(|i| i.dimensions() == (W, H));
    let card = read("card").ok_or("couldn't draw the card")?;
    // the box round the pixels that change when a piece is left out
    let changed = |n: &str| -> Option<Rect> {
        let o = read(n)?;
        let (mut l, mut t, mut r, mut b, mut count) = (u32::MAX, u32::MAX, 0u32, 0u32, 0u32);
        for (x, y, p) in card.enumerate_pixels() {
            let q = o.get_pixel(x, y);
            if (0..3).any(|k| (p[k] as i32 - q[k] as i32).abs() > 40) {
                count += 1;
                l = l.min(x);
                t = t.min(y);
                r = r.max(x);
                b = b.max(y);
            }
        }
        (count >= 20).then(|| Rect::from_min_max(pos2(l as f32 / W as f32, t as f32 / H as f32), pos2((r + 1) as f32 / W as f32, (b + 1) as f32 / H as f32)))
    };
    let title_box = changed(if block { "bare" } else { "t-title" }).ok_or("this style has no writing to move")?;
    let mut pieces: Vec<(El, Rect)> = vec![(El::Text("title".into()), title_box)];
    if !block {
        // the season and episode text on their own when the style draws them so; else together
        let (se, epi) = (changed("t-season"), changed("t-episode"));
        let together = match (se, epi) {
            (Some(a), Some(b)) => {
                let i = a.intersect(b);
                let ix = if i.is_positive() { i.area() } else { 0.0 };
                ix > 0.8 * a.area().min(b.area())
            }
            _ => false,
        };
        if !together && (se.is_some() || epi.is_some()) {
            for (k, r) in [("season", se), ("episode", epi)] {
                if let Some(r) = r {
                    pieces.push((El::Text(k.into()), r));
                }
            }
        } else if let Some(r) = changed("t-index").or(se).or(epi) {
            pieces.push((El::Text("index".into()), r));
        }
    }
    let text_box = pieces.iter().map(|p| p.1).reduce(|a, b| a.union(b)).unwrap_or(title_box);
    // boxes, bars and lines round the writing go with it (full-width bars stay)
    for n in 0..shapes {
        if let Some(r) = changed(&format!("s{n}")) {
            if r.width() < 0.8 && r.intersects(text_box.expand(0.02)) {
                pieces.push((El::Shape(n), r));
            }
        }
    }
    let rect = pieces.iter().map(|p| p.1).reduce(|a, b| a.union(b)).unwrap_or(text_box);
    for n in ["card", "bare", "t-title", "t-season", "t-episode", "t-index"].map(String::from).into_iter().chain((0..shapes).map(|n| format!("s{n}"))) {
        let _ = std::fs::remove_file(file(&n));
    }
    Ok(Group { pieces, rect })
}

/// The options with no moves of their own: what `place` starts from
pub fn base_of(opts: &CardOptions) -> CardOptions {
    let mut base = without_position(opts);
    // moves made in the editor are replaced by the side's
    base.values.retain(|k, _| !(k.starts_with("ftc_") && (k.ends_with("_x") || k.ends_with("_y") || k.ends_with("_link"))));
    base
}

/// The options with the writing moved to `side` ("" = where the style puts it), worked out on
/// this episode's card (or a sample card)
pub fn place(s: &Settings, style: &str, opts: &CardOptions, ep: Option<(&Series, &Episode)>, side: &str, tag: &str) -> Result<CardOptions, String> {
    let base = base_of(opts);
    if side.is_empty() {
        return Ok(base);
    }
    let group = measure(s, style, &base, ep, tag)?;
    Ok(apply(style, base, &group, side, true))
}

/// Move a measured group to a position; `fade` lets the fade follow it
pub fn apply(style: &str, mut base: CardOptions, group: &Group, side: &str, fade: bool) -> CardOptions {
    let g = group.rect;
    let (across, updown) = parse(side);
    let dx = match across.as_str() {
        "left" => 0.06 - g.left(),
        "right" => 0.94 - g.right(),
        "middle" => 0.5 - g.center().x,
        _ => 0.0,
    };
    let dy = match updown.as_str() {
        "top" => 0.08 - g.top(),
        "bottom" => 0.92 - g.bottom(),
        "middle" => 0.5 - g.center().y,
        _ => 0.0,
    };
    let key = |el: &El, what: &str| match el {
        El::Text(k) => format!("ftc_{k}_{what}"),
        El::Shape(n) => format!("ftc_shape{n}_{what}"),
    };
    // a title split into lines moves as the whole title
    let has_lines = group.pieces.iter().any(|p| matches!(&p.0, El::Text(k) if k.starts_with("line")));
    for (el, _) in &group.pieces {
        if has_lines && matches!(el, El::Text(k) if k == "title") {
            continue;
        }
        let el = match el {
            El::Text(k) if k.starts_with("line") => El::Text("title".into()),
            other => other.clone(),
        };
        base.values.insert(key(&el, "x"), format!("{}", (dx * 3200.0).round() as i64));
        base.values.insert(key(&el, "y"), format!("{}", (dy * 1800.0).round() as i64));
        if matches!(el, El::Shape(_)) {
            base.values.insert(key(&el, "link"), "none".into());
        }
    }
    base.values.insert("ftc_position".into(), join(&across, &updown));
    if fade && pipeline::style(style).map(|st| st.has_field("fade_side")).unwrap_or(false) {
        // the fade comes from the side the writing went to
        let fade = match (across.as_str(), updown.as_str()) {
            ("left", _) | ("right", _) => across.clone(),
            (_, "top") | (_, "bottom") => updown.clone(),
            _ => String::new(),
        };
        if !fade.is_empty() {
            base.values.insert("fade_side".into(), fade);
        }
    }
    base
}

/// Whether a card should find a clear spot: on for the style or series ("ftc_auto_spot" = 1),
/// or on in Settings and not switched off for it (= 0)
/// The places ticked for Put the title in a clear spot (None when it's off): the style's own
/// (Card styles) win over the series' copy, then Settings
pub fn picked_places(s: &Settings, style: &str, opts: &CardOptions) -> Option<Vec<(&'static str, &'static str)>> {
    if !auto_on(s, style, opts) {
        return None;
    }
    let style_opts = s.options_for_style(style);
    let which = style_opts.values.get("ftc_auto_places").or_else(|| opts.values.get("ftc_auto_places")).cloned().unwrap_or_else(|| s.auto_spot_places.clone());
    Some(crate::clearspot::places(&which))
}

pub fn auto_on(s: &Settings, style: &str, opts: &CardOptions) -> bool {
    // the style's own switch (Card styles) wins over the copy a series keeps
    let style_opts = s.options_for_style(style);
    let set = style_opts.values.get("ftc_auto_spot").or_else(|| opts.values.get("ftc_auto_spot"));
    match set.map(|v| v.trim()) {
        Some("1") => true,
        Some("0") => false,
        _ => s.auto_spot,
    }
}

/// The writing's measured size for a style with these options, worked out once (on the first
/// episode it's needed for) and kept while the app runs
fn group_for(s: &Settings, style: &str, base: &CardOptions, ep: (&Series, &Episode), picture: &std::path::Path) -> Result<Group, String> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Mutex<Option<Group>>>>>> = OnceLock::new();
    // each title is measured (a long one wraps onto more lines, so its box is taller)
    let key = format!("{style}|{}|{}|{}", ep.1.title, ep.1.episode, serde_json::to_string(base).unwrap_or_default());
    let slot = CACHE.get_or_init(Default::default).lock().unwrap().entry(key.clone()).or_default().clone();
    let mut g = slot.lock().unwrap();
    if let Some(found) = g.as_ref() {
        return Ok(found.clone());
    }
    let tag = format!("auto-{:x}", key.len() * 31 + key.bytes().map(|b| b as usize).sum::<usize>());
    let found = measure_for_spot(s, style, base, ep, picture, &tag)?;
    *g = Some(found.clone());
    Ok(found)
}

/// The options for one card with the writing put in the clearest spot of its picture, if
/// that's switched on and the card has no place of its own. Busy everywhere: the fade (when the
/// style has one) is turned up behind it.
pub fn auto_place(s: &Settings, style: &str, opts: &CardOptions, series: &Series, ep: &Episode, own_place: bool, picture: &std::path::Path) -> CardOptions {
    if own_place || !auto_on(s, style, opts) {
        return opts.clone();
    }
    let Some(map) = crate::clearspot::BusyMap::of_file(picture) else {
        eprintln!("clear spot: can't read {}", picture.display());
        return opts.clone();
    };
    // Sticker Cut places its own title clear of the characters it cuts out
    if style == "sticker cut" {
        return opts.clone();
    }
    let base = base_of(opts);
    let group = match group_for(s, style, &base, (series, ep), picture) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("clear spot: can't measure {style}: {e}");
            return opts.clone();
        }
    };
    // the places set on Card styles for the style win (a series keeps a copy of the style's
    // options from when it was given it), then the series', then Settings
    let style_opts = s.options_for_style(style);
    let which = style_opts
        .values
        .get("ftc_auto_places")
        .or_else(|| opts.values.get("ftc_auto_places"))
        .cloned()
        .unwrap_or_else(|| s.auto_spot_places.clone());
    let Some(((a, u), busy)) = crate::clearspot::best(&map, group.rect.width(), group.rect.height(), &which) else { return opts.clone() };
    let fade = style_opts.values.get("ftc_auto_fade").or_else(|| opts.values.get("ftc_auto_fade")).map(|v| v == "1").unwrap_or(s.auto_spot_fade);
    let mut out = apply(style, base, &group, &join(a, u), fade);
    out.values.insert("ftc_auto_spot".into(), opts.values.get("ftc_auto_spot").cloned().unwrap_or_default());
    out.values.retain(|k, v| !(k == "ftc_auto_spot" && v.is_empty()));
    // only when the fade is the style's own: a fade you've set (or switched off) is kept
    let fade_set = |o: &CardOptions| o.values.get("fade").map(|v| !v.trim().is_empty()).unwrap_or(false);
    if busy > crate::clearspot::BUSY && !fade_set(opts) && !fade_set(&style_opts) {
        if let Some(st) = pipeline::style(style) {
            if st.has_field("fade") {
                let now = out.values.get("fade").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.8);
                out.values.insert("fade".into(), format!("{}", now.max(0.95)));
            }
        }
    }
    out
}

/// The 9-box place picker: a little card split into 9; click a box to turn it on or off.
/// Returns the new setting when it changed.
pub fn place_picker(ui: &mut egui::Ui, which: &str, id: &str) -> Option<String> {
    use super::theme::*;
    use egui::{pos2, vec2, Color32, RichText, Rect, Rounding, Sense, Stroke};
    let mut on: Vec<(&str, &str)> = crate::clearspot::places(which);
    let mut changed = false;
    ui.label(RichText::new("Places it may use – click to turn on or off").size(12.0).color(MUTED));
    let w = ui.available_width().min(270.0);
    let h = w * 9.0 / 16.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter_at(rect.expand(2.0));
    p.rect(rect, Rounding::same(8.0), FIELD, Stroke::new(1.0_f32, BORDER));
    let gap = 4.0;
    let (cw, ch) = ((w - gap * 4.0) / 3.0, (h - gap * 4.0) / 3.0);
    for (i, place) in crate::clearspot::ALL.into_iter().enumerate() {
        let (cx, cy) = ((i % 3) as f32, (i / 3) as f32);
        let r = Rect::from_min_size(pos2(rect.left() + gap + cx * (cw + gap), rect.top() + gap + cy * (ch + gap)), vec2(cw, ch));
        let resp = ui.interact(r, ui.id().with((id, i)), Sense::click());
        let is_on = on.contains(&place);
        let (fill, edge) = if is_on {
            (ACCENT_DIM, ACCENT)
        } else if resp.hovered() {
            (Color32::from_white_alpha(14), Color32::from_white_alpha(70))
        } else {
            (Color32::TRANSPARENT, Color32::from_white_alpha(35))
        };
        p.rect(r, Rounding::same(5.0), fill, Stroke::new(if is_on { 2.0_f32 } else { 1.0 }, edge));
        if is_on {
            let c = r.center() - vec2(0.0, 8.0);
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(-2.0, 4.0)], Stroke::new(2.2_f32, ACCENT));
            p.line_segment([c + vec2(-2.0, 4.0), c + vec2(6.0, -5.0)], Stroke::new(2.2_f32, ACCENT));
        }
        let name = format!("{} {}", place.1, place.0).replace("middle middle", "middle");
        p.text(r.center() + vec2(0.0, if is_on { 9.0 } else { 0.0 }), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(10.5), if is_on { TEXT } else { MUTED });
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            if is_on {
                on.retain(|x| *x != place);
            } else {
                on.push(place);
            }
            changed = true;
        }
    }
    ui.horizontal(|ui| {
        for (label, all) in [("All", true), ("None", false)] {
            if ui.add(egui::Button::new(RichText::new(label).size(12.0).color(TEXT)).fill(FIELD).rounding(7.0)).clicked() {
                on = if all { crate::clearspot::ALL.to_vec() } else { Vec::new() };
                changed = true;
            }
        }
        let n = on.len();
        ui.label(RichText::new(format!("{n} of 9 on")).size(12.0).color(if n == 0 { WARN } else { MUTED }));
    });
    if on.is_empty() {
        ui.label(RichText::new("None on – the writing stays where the style puts it.").size(11.5).color(WARN));
    }
    changed.then(|| crate::clearspot::places_value(&on))
}
