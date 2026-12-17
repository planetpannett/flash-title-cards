//! Fitting titles to the card: a title takes at most the text area (30–40% of the card's
//! width), never goes off the card, and drops words onto the next line before it gets smaller.
//!
//! Every style draws its title its own way, so each style is measured once: the card is drawn
//! with a short and a long test title, with and without the title, and the difference shows how
//! wide a title comes out for its letters and where it's lined up (left, right or centred).
//! After that a title's width is worked out from the font file alone, with no drawing.
use crate::pipeline::{self, CardOptions, EpisodeInfo, StyleInfo};
use crate::settings::Settings;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

thread_local! {
    /// set while a style is being measured, so the measuring cards aren't fitted themselves
    static MEASURING: Cell<bool> = const { Cell::new(false) };
}

pub fn measuring() -> bool {
    MEASURING.with(|m| m.get())
}

/// How a style draws its title, in fractions of the card
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Calib {
    /// width per em of text (the font's own unit)
    pub per_em: f64,
    /// width a title has beyond its letters (outline, glow, box)
    pub extra: f64,
    /// how it's lined up: "l", "r" or "c", and that edge (or middle) across the card
    pub anchor: char,
    pub at: f64,
    /// the height of one line of capitals
    pub cap: f64,
}

/// How a title doesn't fit: drop words onto the next line, then make it smaller ("wrap"); only
/// make it smaller ("shrink"); or leave it as the style draws it ("run")
fn mode(opts: &CardOptions) -> &str {
    opts.values.get("ftc_title_fit").map(|s| s.as_str()).unwrap_or("wrap")
}

// ------------------------------------------------------------------------------- measuring

fn font_widths(path: &Path) -> Option<Arc<HashMap<char, f64>>> {
    static FONTS: OnceLock<Mutex<HashMap<PathBuf, Option<Arc<HashMap<char, f64>>>>>> = OnceLock::new();
    let mut all = FONTS.get_or_init(Default::default).lock().unwrap();
    if let Some(f) = all.get(path) {
        return f.clone();
    }
    let found = (|| {
        let data = std::fs::read(path).ok()?;
        let face = ttf_parser::Face::parse(&data, 0).ok()?;
        let em = face.units_per_em() as f64;
        let mut map = HashMap::new();
        // the characters titles use; others count as an average letter
        for c in (32u8..127).map(|b| b as char).chain("’‘“”–—…éèêëáàâäóòôöúùûüíìîïçñÉÈÁÀÓÚÍÇÑ".chars()) {
            if let Some(g) = face.glyph_index(c) {
                if let Some(a) = face.glyph_hor_advance(g) {
                    map.insert(c, a as f64 / em);
                }
            }
        }
        Some(Arc::new(map))
    })();
    all.insert(path.to_path_buf(), found.clone());
    found
}

/// A line's width in ems in this font
fn ems(widths: &HashMap<char, f64>, line: &str) -> f64 {
    let avg = widths.get(&'n').copied().unwrap_or(0.55);
    line.chars().map(|c| widths.get(&c).copied().unwrap_or(avg)).sum()
}

/// The font the title is drawn in
fn title_font(s: &Settings, style: &StyleInfo, opts: &CardOptions) -> PathBuf {
    if let Some(f) = opts.values.get("ftc_title_font").filter(|f| !f.trim().is_empty()) {
        return PathBuf::from(f);
    }
    if let Some(f) = opts.font_file.as_ref().filter(|f| !f.trim().is_empty()) {
        return PathBuf::from(f);
    }
    let _ = s;
    crate::paths::assets_dir().join(&style.font_file)
}

/// The options a style is measured with: its own, without sizes the fitting sets or the editor
/// gives the title
fn measure_options(opts: &CardOptions) -> CardOptions {
    let mut o = opts.clone();
    o.values.retain(|k, _| {
        !(k == "ftc_title_s" || k == "ftc_title_w" || k == "ftc_title_fit" || (k.starts_with("ftc_line") && k.ends_with("_s")) || k.ends_with("_hide"))
    });
    // where the writing has been moved to doesn't change how big it's drawn: the style is
    // measured where it puts its writing, and the move is added on after
    o.values.retain(|k, _| !(k.starts_with("ftc_") && (k.ends_with("_x") || k.ends_with("_y") || k.ends_with("_link") || k == "ftc_position")));
    // a picture's cut-out (Sticker Cut) doesn't change how the title is sized
    o.values.retain(|k, _| !k.starts_with("ftc_cutout_"));
    // nor do a series' title size, a card's own layout list or a gradient
    o.values.retain(|k, _| !matches!(k.as_str(), "ftc_size_lock" | "ftc_own_layout" | "ftc_title_gradient" | "ftc_title_gradient_dir"));
    o
}

fn draw(s: &Settings, style_id: &str, opts: &CardOptions, title: &str, file: &Path) -> Option<image::RgbImage> {
    let info = EpisodeInfo {
        series_name: "Example Series".into(),
        season_number: 1,
        episode_number: 4,
        title: title.into(),
        season_episode_max: 10,
        watched: true,
        ..Default::default()
    };
    let sample = crate::paths::assets_dir().join("sample.jpg");
    let mut small = s.clone();
    small.card_size = "960x540".into();
    small.quality = 92;
    crate::engine::render(&small, style_id, opts, &info, &sample, None, file, "normal").ok()?;
    let img = image::open(file).ok()?.to_rgb8();
    let _ = std::fs::remove_file(file);
    Some(img)
}

/// Where the title is on a card (a), from the same card without it (b): (left, right, top,
/// bottom), fractions
fn title_box(a: &image::RgbImage, b: &image::RgbImage) -> Option<(f64, f64, f64, f64)> {
    if a.dimensions() != b.dimensions() {
        return None;
    }
    let (w, h) = a.dimensions();
    let changed = |x: u32, y: u32| {
        let (p, q) = (a.get_pixel(x, y), b.get_pixel(x, y));
        (0..3).map(|k| (p[k] as i32 - q[k] as i32).abs()).max().unwrap_or(0) > 40
    };
    // the rows the title changes, in bands; the title is the band with the most of it (a small
    // line drawn with it, like a kicker above, is left out)
    let rows: Vec<u32> = (0..h).map(|y| (0..w).filter(|&x| changed(x, y)).count() as u32).collect();
    let mut bands: Vec<(u32, u32, u32)> = Vec::new(); // (top, bottom, pixels)
    let mut y = 0;
    while y < h {
        if rows[y as usize] == 0 {
            y += 1;
            continue;
        }
        let top = y;
        let mut gap = 0;
        let mut px = 0;
        let mut last = y;
        while y < h && gap <= 3 {
            if rows[y as usize] > 0 {
                px += rows[y as usize];
                last = y;
                gap = 0;
            } else {
                gap += 1;
            }
            y += 1;
        }
        bands.push((top, last, px));
    }
    let (top, bottom, px) = bands.into_iter().max_by_key(|b| b.2)?;
    if px < 30 {
        return None;
    }
    let (mut l, mut r) = (u32::MAX, 0);
    for y in top..=bottom {
        for x in 0..w {
            if changed(x, y) {
                l = l.min(x);
                r = r.max(x);
            }
        }
    }
    Some((l as f64 / w as f64, (r + 1) as f64 / w as f64, top as f64 / h as f64, (bottom + 1) as f64 / h as f64))
}

fn cache_file() -> PathBuf {
    crate::paths::data_dir().join("fit-cache.json")
}

/// Measure a style (once, then kept, also on disk)
pub fn calibrate(s: &Settings, style: &StyleInfo, opts: &CardOptions) -> Option<Calib> {
    type Slot = Arc<Mutex<Option<Option<Calib>>>>;
    static MEM: OnceLock<Mutex<HashMap<String, Slot>>> = OnceLock::new();
    let base = measure_options(opts);
    let font = title_font(s, style, &base);
    // colours and effects don't change the title's size or place: they're left out of the key,
    // so changing them doesn't measure the style again
    let mut shape = base.clone();
    shape.values.retain(|k, _| {
        let k = k.to_lowercase();
        !["color", "colour", "fade", "blur", "shadow", "glow", "dim", "darken", "tint", "texture", "icon", "stroke", "_fill", "gradient", "metal", "wash", "paper", "border"]
            .iter()
            .any(|w| k.contains(w))
    });
    // the app's own fonts by their name in the assets folder, so measurements made here hold
    // wherever the app is installed (the app comes with every style measured)
    let assets = crate::paths::assets_dir();
    let font_name = font.strip_prefix(&assets).map(|p| format!("assets/{}", p.display().to_string().replace('\\', "/"))).unwrap_or_else(|_| font.display().to_string());
    // a style whose lining up changed is measured again (its old measurements are left behind)
    let style_id = match style.identifier.as_str() {
        "film still" => "film still#2".to_string(),
        other => other.to_string(),
    };
    let key = format!("3|{}|{}|{}", style_id, serde_json::to_string(&shape).unwrap_or_default(), font_name);
    let slot = MEM.get_or_init(Default::default).lock().unwrap().entry(key.clone()).or_default().clone();
    let mut got = slot.lock().unwrap();
    if let Some(c) = *got {
        return c;
    }
    let disk: HashMap<String, Option<Calib>> = std::fs::read(cache_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if let Some(c) = disk.get(&key) {
        *got = Some(*c);
        return *c;
    }
    let shipped: HashMap<String, Option<Calib>> = std::fs::read(assets.join("fit-cache.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if let Some(c) = shipped.get(&key) {
        *got = Some(*c);
        return *c;
    }
    let found = (|| {
        let widths = font_widths(&font)?;
        let case = if base.font_case.is_empty() { style.font_case.as_str() } else { base.font_case.as_str() };
        let tag = format!("{:x}", key.bytes().fold(0u64, |h, b| h.wrapping_mul(131).wrapping_add(b as u64)));
        let dir = crate::paths::temp_dir();
        let mut hidden = base.clone();
        hidden.values.insert("ftc_title_hide".into(), "1".into());
        let off = |a: &(f64, f64, f64, f64), b: &(f64, f64, f64, f64)| a.0 < 0.003 || b.0 < 0.003 || a.1 > 0.997 || b.1 > 0.997;
        // two test titles; if the longer runs off the card (a style that starts its title past
        // the middle), shorter ones
        let mut got_ab = None;
        for (short, long) in [("HHHH", "HHHHHHHHHH"), ("HH", "HHHHH")] {
            MEASURING.with(|m| m.set(true));
            let none = draw(s, &style.identifier, &hidden, long, &dir.join(format!("fit-{tag}-n.png")));
            let with_short = draw(s, &style.identifier, &base, short, &dir.join(format!("fit-{tag}-s.png")));
            let with_long = draw(s, &style.identifier, &base, long, &dir.join(format!("fit-{tag}-l.png")));
            let (a, b) = match (&none, &with_short, &with_long) {
                (Some(n), Some(sh), Some(lo)) => (title_box(sh, n), title_box(lo, n)),
                _ => (None, None),
            };
            MEASURING.with(|m| m.set(false));
            if std::env::var_os("FTC_FIT_DEBUG").is_some() {
                eprintln!("fit {}: {short}/{long}: short {a:?} long {b:?}", style.identifier);
            }
            let (a, b) = (a?, b?);
            if !off(&a, &b) {
                got_ab = Some((short, long, a, b));
                break;
            }
        }
        // a test title running off the card can't be measured
        let (short, long, a, b) = got_ab?;
        let (ea, eb) = (ems(&widths, &pipeline::apply_case(case, short)), ems(&widths, &pipeline::apply_case(case, long)));
        let (wa, wb) = (a.1 - a.0, b.1 - b.0);
        let per_em = (wb - wa) / (eb - ea);
        // a style that sizes its title to a width itself (the longer title no wider): leave it
        if per_em <= 0.0 || wb < wa * 1.6 {
            return None;
        }
        let extra = (wa - per_em * ea).max(0.0);
        let (anchor, at) = if (a.0 - b.0).abs() < 0.012 {
            ('l', (a.0 + b.0) / 2.0)
        } else if (a.1 - b.1).abs() < 0.012 {
            ('r', (a.1 + b.1) / 2.0)
        } else {
            ('c', (b.0 + b.1) / 2.0)
        };
        Some(Calib { per_em, extra, anchor, at, cap: a.3 - a.2 })
    })();
    *got = Some(found);
    let mut disk = disk;
    disk.insert(key, found);
    if let Ok(bytes) = serde_json::to_vec(&disk) {
        let _ = std::fs::write(cache_file(), bytes);
    }
    found
}

// --------------------------------------------------------------------------------- fitting

/// Split words into `n` lines of even width (the widest line as narrow as it can be)
pub fn split_even(words: &[&str], n: usize, width: &dyn Fn(&str) -> f64) -> Vec<String> {
    if n <= 1 || words.len() <= 1 {
        return vec![words.join(" ")];
    }
    let n = n.min(words.len());
    // try every place for the breaks (titles are short), keep the narrowest widest line
    fn go(words: &[&str], n: usize, width: &dyn Fn(&str) -> f64) -> (f64, Vec<String>) {
        if n == 1 {
            let l = words.join(" ");
            return (width(&l), vec![l]);
        }
        let mut best: (f64, Vec<String>) = (f64::MAX, Vec::new());
        for i in 1..=words.len() - (n - 1) {
            let first = words[..i].join(" ");
            let w0 = width(&first);
            if w0 >= best.0 {
                break;
            }
            let (rest_w, rest) = go(&words[i..], n - 1, width);
            let m = w0.max(rest_w);
            if m < best.0 {
                let mut v = vec![first];
                v.extend(rest);
                best = (m, v);
            }
        }
        best
    }
    go(words, n, width).1
}

/// What fitting does to one card: the title's lines (None = as the style splits it) and how
/// much bigger or smaller it's drawn
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    pub lines: Option<String>,
    pub scale: f64,
}

/// The widest the title may be: the text area, and never past the card's edges
/// (the text area, the room to the card's edges) as shares of the card's width
fn room(s: &Settings, opts: &CardOptions, c: &Calib) -> (f64, f64) {
    let area = opts
        .values
        .get("ftc_title_w")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| *v > 1.0)
        .unwrap_or(s.text_area.clamp(20.0, 90.0))
        / 100.0;
    let margin = 0.04;
    let edge = match c.anchor {
        'l' => 1.0 - margin - c.at,
        'r' => c.at - margin,
        _ => 2.0 * (c.at - margin).min(1.0 - margin - c.at),
    };
    (area, edge.max(0.08))
}

pub fn decide(s: &Settings, style: &StyleInfo, opts: &CardOptions, info: &EpisodeInfo, own_split: &str) -> Option<Fitted> {
    let m = mode(opts);
    if m == "run" || info.title.trim().is_empty() {
        return None;
    }
    let c = calibrate(s, style, opts)?;
    let widths = font_widths(&title_font(s, style, opts))?;
    let user = pipeline::scale_value(opts, "ftc_title_s");
    let case = if opts.font_case.is_empty() { style.font_case.as_str() } else { opts.font_case.as_str() };
    // Bold Fade breaks a long word onto two lines with a hyphen: measured as it's drawn
    let hyphen = style.identifier == "bold fade"
        && !matches!(opts.values.get("hyphenate").map(|v| v.trim().to_lowercase()).as_deref(), Some("false" | "0" | "no" | "off"));
    let pieces = |line: &str| -> Vec<String> {
        if hyphen {
            crate::cards::types::flash5::hyphen_lines(&pipeline::apply_case(case, line)).split('\n').map(str::to_string).collect()
        } else {
            vec![pipeline::apply_case(case, line)]
        }
    };
    let width = |line: &str| pieces(line).iter().map(|p| c.per_em * ems(&widths, p) * user + c.extra).fold(0.0_f64, f64::max);
    let widest = |lines: &[String]| lines.iter().map(|l| width(l)).fold(0.0_f64, f64::max);
    let count = |lines: &[String]| lines.iter().map(|l| pieces(l).len()).sum::<usize>();
    // the style measured where it puts its writing; any move is added to where it's lined up
    let mut c = c;
    c.at += pipeline::move_value(opts, "ftc_title_x") as f64 / 3200.0;
    let (area, edge) = room(s, opts, &c);
    let room = area.min(edge).max(0.08);
    // with Long words may go past the text area on, the text area decides where a title wraps
    // and it only gets smaller when it would otherwise run off the card (a long word wider than
    // the text area isn't shrunk for it); a box width set in the editor is always kept to
    let user_box = opts.values.get("ftc_title_w").and_then(|v| v.trim().parse::<f64>().ok()).map(|v| v > 1.0).unwrap_or(false);
    let hard = if user_box || !s.long_words_past_area { room } else { edge.max(room) };
    let max_h = 0.5; // the title block: at most half the card's height
    let pitch = c.cap * 1.35 * user;
    let fits_height = |n: usize, f: f64| n as f64 * pitch * f <= max_h;

    let own: Vec<String> = own_split.split('\n').map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let own_w = widest(&own);
    // the style's own split already fits: grow a short one-line title a little, else leave it
    if own_w <= room && fits_height(count(&own), 1.0) {
        // (from the text area alone, so a title is the same size wherever it's put)
        if own.len() == 1 && own_w < area * 0.6 && m == "wrap" {
            let f = (area * 0.75 / own_w).min(1.25).min(edge / own_w);
            if f > 1.05 && fits_height(1, f) {
                return Some(Fitted { lines: None, scale: f });
            }
        }
        return None;
    }
    let plain = pipeline::apply_replacements(&info.title, &style.font_replacements, true).replace('\n', " ");
    let words: Vec<&str> = plain.split_whitespace().collect();
    // a style that keeps its title on one line only gets it smaller
    // (Banner lays its lines out across the card in its own way: it only gets smaller too)
    if m == "shrink" || words.len() <= 1 || style.title_max_line_count <= 1 || style.identifier == "banner" {
        let f = (if m == "shrink" { room } else { hard } / own_w).min(1.0);
        let f = if fits_height(count(&own), f) { f } else { f.min(max_h / (count(&own) as f64 * pitch)) };
        return Some(Fitted { lines: None, scale: f });
    }
    // no more lines than the style has room for (our own styles take three)
    let own_style = style.creators.iter().any(|c| c == "Flash Title Cards");
    let max_lines = if own_style { style.title_max_line_count.max(3) } else { style.title_max_line_count }.clamp(2, 4).min(words.len());
    for n in 1..=max_lines {
        let lines = split_even(&words, n, &|l: &str| width(l));
        let w = widest(&lines);
        if w <= room && fits_height(count(&lines), 1.0) {
            return Some(Fitted { lines: Some(lines.join("\n")), scale: 1.0 });
        }
    }
    // still too wide for the text area on the most lines: as it is if it stays on the card,
    // else smaller
    let lines = split_even(&words, max_lines, &|l: &str| width(l));
    let w = widest(&lines);
    let mut f = (hard / w).min(1.0);
    if !fits_height(count(&lines), f) {
        f = f.min(max_h / (count(&lines) as f64 * pitch));
    }
    Some(Fitted { lines: Some(lines.join("\n")), scale: f })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn even_lines() {
        let w = |l: &str| l.chars().count() as f64;
        let words = ["a", "really", "long", "episode", "title", "here"];
        let two = split_even(&words, 2, &w);
        assert_eq!(two, vec!["a really long", "episode title here"]);
        let three = split_even(&words, 3, &w);
        assert_eq!(three.len(), 3);
        assert!(three.iter().all(|l| l.chars().count() <= 12));
    }
}
