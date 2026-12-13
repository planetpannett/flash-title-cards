//! Reading a Photoshop file to make a card design from it: each layer is saved as a picture,
//! with where it sits and its colour, and a first guess at what it is (the episode picture,
//! the title, the season and episode text, the show's logo, or a picture to keep).
use crate::designs::{Design, INDEX, STYLE, TITLE};
use crate::pipeline::CardOptions;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// replaced by each episode's picture
    Picture,
    /// drawn over every card as it is
    Keep,
    Title,
    Index,
    Logo,
    Leave,
}

impl Role {
    pub const ALL: [Role; 6] = [Role::Picture, Role::Keep, Role::Title, Role::Index, Role::Logo, Role::Leave];
    pub fn label(self) -> &'static str {
        match self {
            Role::Picture => "Episode picture",
            Role::Keep => "Keep as it is",
            Role::Title => "Title text",
            Role::Index => "Season and episode text",
            Role::Logo => "Show logo from Plex",
            Role::Leave => "Leave out",
        }
    }
    pub fn info(self) -> &'static str {
        match self {
            Role::Picture => "Replaced by each episode's picture",
            Role::Keep => "Drawn over every card",
            Role::Title => "The episode title goes here",
            Role::Index => "Becomes “Season 1 · Episode 4”",
            Role::Logo => "Swapped for each series' logo",
            Role::Leave => "",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    /// where it is on a 3200×1800 card: x, y, width, height
    pub rect: [f64; 4],
    /// the layer as a picture the size of the PSD
    pub file: PathBuf,
    /// its main colour, as #RRGGBB
    pub colour: String,
    pub role: Role,
}

#[derive(Clone, Debug)]
pub struct Imported {
    pub file_name: String,
    pub dir: PathBuf,
    /// the whole PSD as one picture
    pub preview: PathBuf,
    pub width: u32,
    pub height: u32,
    /// bottom layer first
    pub layers: Vec<Layer>,
    /// fonts the PSD's text uses (PostScript names)
    pub fonts: Vec<String>,
}

/// The fonts a PSD's text layers use, from the text engine data ("/FontSet … /Name (…)")
fn font_names(bytes: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let pat = b"/Name (\xfe\xff";
    let mut i = 0;
    while let Some(pos) = bytes[i..].windows(pat.len()).position(|w| w == pat) {
        let start = i + pos + pat.len();
        let mut units = Vec::new();
        let mut j = start;
        while j + 1 < bytes.len() && units.len() < 80 {
            let u = u16::from_be_bytes([bytes[j], bytes[j + 1]]);
            // a ")" ends the name (a "\" escapes the next byte)
            if bytes[j] == b')' || (bytes[j] == 0 && bytes[j + 1] == b')') {
                break;
            }
            if bytes[j] == b'\\' {
                j += 1;
                continue;
            }
            units.push(u);
            j += 2;
        }
        let name = String::from_utf16_lossy(&units).trim().to_string();
        if !name.is_empty() && name != "AdobeInvisFont" && !name.starts_with("Adobe") && !out.contains(&name) && name.chars().all(|c| !c.is_control()) {
            out.push(name);
        }
        i = start;
    }
    out
}

/// Some programs write a layer's blend mode back to front ("mron" for "norm"): put it right
fn fix_blend_keys(bytes: &mut [u8]) {
    const KEYS: [&[u8; 4]; 28] = [
        b"pass", b"norm", b"diss", b"dark", b"mul ", b"idiv", b"lbrn", b"dkCl", b"lite", b"scrn", b"div ", b"lddg", b"lgCl", b"over",
        b"sLit", b"hLit", b"vLit", b"lLit", b"pLit", b"hMix", b"diff", b"smud", b"fsub", b"fdiv", b"hue ", b"sat ", b"colr", b"lum ",
    ];
    let mut i = 0;
    while i + 8 <= bytes.len() {
        if &bytes[i..i + 4] == b"8BIM" {
            let mut rev = [bytes[i + 7], bytes[i + 6], bytes[i + 5], bytes[i + 4]];
            if KEYS.iter().any(|k| **k == rev) && !KEYS.iter().any(|k| **k == bytes[i + 4..i + 8]) {
                bytes[i + 4..i + 8].swap_with_slice(&mut rev);
            }
            i += 8;
        } else {
            i += 1;
        }
    }
}

fn slug(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

/// Read a PSD: save its layers as pictures and guess what each one is
pub fn read(path: &Path) -> Result<Imported, String> {
    // the PSD reader can trip over files it doesn't understand: that's an error, not a crash
    let p = path.to_path_buf();
    match std::panic::catch_unwind(move || read_inner(&p)) {
        Ok(r) => r,
        Err(_) => Err("this PSD couldn't be read – try saving it again from Photoshop with \"Maximize compatibility\" on".into()),
    }
}

fn read_inner(path: &Path) -> Result<Imported, String> {
    let mut bytes = std::fs::read(path).map_err(|e| format!("couldn't read the file ({e})"))?;
    fix_blend_keys(&mut bytes);
    let psd = psd::Psd::from_bytes(&bytes).map_err(|e| format!("this PSD couldn't be read ({e})"))?;
    let (w, h) = (psd.width(), psd.height());
    if w == 0 || h == 0 {
        return Err("the PSD is empty".into());
    }
    let file_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dir = crate::paths::data_dir().join("psd").join(format!("{}-{stamp}", slug(&file_name.trim_end_matches(".psd"))));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let save = |rgba: Vec<u8>, file: &Path| -> Result<(), String> {
        let img = image::RgbaImage::from_raw(w, h, rgba).ok_or("a layer had the wrong size")?;
        img.save(file).map_err(|e| e.to_string())
    };
    let preview = dir.join("preview.png");
    // the whole PSD as one picture, made from its visible layers (some files' own copy is blank)
    let mut flat = vec![0u8; (w * h * 4) as usize];
    for k in (3..flat.len()).step_by(4) {
        flat[k] = 255;
    }
    let (sx, sy) = (3200.0 / w as f64, 1800.0 / h as f64);
    let mut layers = Vec::new();
    // the reader gives the top layer first: go from the bottom up
    for (i, l) in psd.layers().iter().rev().enumerate() {
        let (left, top) = (l.layer_left().max(0), l.layer_top().max(0));
        let (right, bottom) = (l.layer_right().min(w as i32), l.layer_bottom().min(h as i32));
        if right <= left || bottom <= top {
            continue;
        }
        let rgba = l.rgba();
        if !l.visible() && rgba.len() == flat.len() {
            // (the reader's "visible" is the other way round: this one is shown)
            for k in (0..flat.len()).step_by(4) {
                let a = rgba[k + 3] as u32;
                if a > 0 {
                    for c in 0..3 {
                        flat[k + c] = ((rgba[k + c] as u32 * a + flat[k + c] as u32 * (255 - a)) / 255) as u8;
                    }
                }
            }
        }
        // where its pixels really are (layers can be bigger than what's drawn on them)
        let (mut bx0, mut by0, mut bx1, mut by1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for y in top..bottom {
            for x in left..right {
                let k = ((y as u32 * w + x as u32) * 4) as usize;
                if k + 3 < rgba.len() && rgba[k + 3] > 24 {
                    bx0 = bx0.min(x);
                    by0 = by0.min(y);
                    bx1 = bx1.max(x + 1);
                    by1 = by1.max(y + 1);
                }
            }
        }
        if bx1 <= bx0 || by1 <= by0 {
            continue;
        }
        let (left, top, right, bottom) = (bx0, by0, bx1, by1);
        // the main colour: the average of its solid pixels
        let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
        let mut seen = 0u64;
        for y in (top..bottom).step_by(2) {
            for x in (left..right).step_by(2) {
                let k = ((y as u32 * w + x as u32) * 4) as usize;
                if k + 3 < rgba.len() && rgba[k + 3] > 200 {
                    r += rgba[k] as u64;
                    g += rgba[k + 1] as u64;
                    b += rgba[k + 2] as u64;
                    n += 1;
                }
                seen += 1;
            }
        }
        let _ = seen;
        let colour = if n > 0 { format!("#{:02X}{:02X}{:02X}", r / n, g / n, b / n) } else { "#FFFFFF".into() };
        let file = dir.join(format!("layer{i:02}.png"));
        save(rgba, &file)?;
        layers.push(Layer {
            name: l.name().to_string(),
            // (the PSD's flag is set for a hidden layer; the reader reports it the other way round)
            visible: !l.visible(),
            rect: [left as f64 * sx, top as f64 * sy, (right - left) as f64 * sx, (bottom - top) as f64 * sy],
            file,
            colour,
            role: Role::Keep,
        });
    }
    save(flat, &preview)?;
    guess_roles(&mut layers);
    Ok(Imported { file_name, dir, preview, width: w, height: h, layers, fonts: font_names(&bytes) })
}

/// A first guess at each layer's part, from its name, size and place
fn guess_roles(layers: &mut [Layer]) {
    let lower = |s: &str| s.to_lowercase();
    let re_index = regex::Regex::new(r"(season|episode|series\s*\d|\bs\d+\s*[·:.\-]?\s*e\d+|\bep\.?\s*\d)").unwrap();
    for (i, l) in layers.iter_mut().enumerate() {
        let n = lower(&l.name);
        let full = l.rect[2] > 3000.0 && l.rect[3] > 1700.0;
        l.role = if !l.visible {
            Role::Leave
        } else if n.contains("logo") {
            Role::Logo
        } else if re_index.is_match(&n) {
            Role::Index
        } else if n.contains("title") {
            Role::Title
        } else if full && (i == 0 || n.contains("background") || n.contains("picture") || n.contains("image") || n.contains("photo") || n.contains("still")) {
            Role::Picture
        } else {
            Role::Keep
        };
    }
    // no layer called the title: the top-most short layer whose name has letters (text layers
    // are named after their text)
    if !layers.iter().any(|l| l.role == Role::Title) {
        let generic = ["layer", "shape", "rectangle", "rect", "frame", "border", "box", "line", "fade", "gradient", "overlay", "group", "copy", "bg", "ellipse", "vignette", "texture", "noise", "shadow", "glow", "mask"];
        let texty = |l: &Layer| {
            let n = lower(&l.name);
            l.role == Role::Keep && l.rect[3] < 700.0 && l.rect[2] > 150.0 && l.name.chars().filter(|c| c.is_alphabetic()).count() >= 2 && !generic.iter().any(|g| n.split(|c: char| !c.is_alphanumeric()).any(|w| w == *g))
        };
        // the title is the biggest text
        let pick = layers.iter().enumerate().filter(|(_, l)| texty(l)).max_by(|a, b| a.1.rect[3].total_cmp(&b.1.rect[3])).map(|(i, _)| i);
        if let Some(i) = pick {
            layers[i].role = Role::Title;
            // text of the same size just above or below it is more of the title
            let r = layers[i].rect;
            for j in 0..layers.len() {
                let l = &layers[j];
                if j != i && texty(l) && (l.rect[3] - r[3]).abs() < r[3] * 0.3 && ((l.rect[1] - (r[1] + r[3])).abs() < r[3] * 1.6 || ((r[1]) - (l.rect[1] + l.rect[3])).abs() < r[3] * 1.6) {
                    layers[j].role = Role::Title;
                }
            }
        }
    }
}

fn union(rects: &[[f64; 4]]) -> Option<[f64; 4]> {
    let mut it = rects.iter();
    let first = *it.next()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first[0], first[1], first[0] + first[2], first[1] + first[3]);
    for r in it {
        x0 = x0.min(r[0]);
        y0 = y0.min(r[1]);
        x1 = x1.max(r[0] + r[2]);
        y1 = y1.max(r[1] + r[3]);
    }
    Some([x0, y0, x1 - x0, y1 - y0])
}

fn box_text(r: [f64; 4]) -> String {
    format!("{:.0},{:.0},{:.0},{:.0}", r[0], r[1], r[2], r[3])
}

/// How text in a box probably lines up: by which side of the card it's near
fn align_of(r: [f64; 4]) -> &'static str {
    let (l, rt) = (r[0], 3200.0 - (r[0] + r[2]));
    if (l - rt).abs() < 160.0 {
        "center"
    } else if l < rt {
        "left"
    } else {
        "right"
    }
}

/// Choices made in the import box, besides each layer's part
pub struct Choices {
    pub name: String,
    pub title_font: Option<String>,
    pub title_colour: String,
    pub index_font: Option<String>,
    pub index_colour: String,
    pub index_upper: bool,
}

/// The design for an imported PSD
pub fn design(imp: &Imported, ch: &Choices) -> Design {
    let mut o = CardOptions::default();
    let kept: Vec<String> = imp.layers.iter().filter(|l| l.role == Role::Keep).map(|l| crate::paths::for_magick(&l.file).display().to_string()).collect();
    if !kept.is_empty() {
        o.values.insert("psd_layers".into(), kept.join("|"));
    }
    let rects = |role: Role| -> Vec<[f64; 4]> { imp.layers.iter().filter(|l| l.role == role).map(|l| l.rect).collect() };
    let titles = rects(Role::Title);
    if let Some(b) = union(&titles) {
        o.values.insert("title_box".into(), box_text(b));
        o.values.insert("title_align".into(), align_of(b).into());
        o.values.insert("title_lines".into(), titles.len().clamp(1, 4).to_string());
        o.values.insert("font_color".into(), ch.title_colour.clone());
        o.font_file = ch.title_font.clone();
        // capitals in the PSD: capitals on the cards
        let names: String = imp.layers.iter().filter(|l| l.role == Role::Title).map(|l| l.name.clone()).collect();
        if names.chars().any(|c| c.is_alphabetic()) && names.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase()) {
            o.font_case = "upper".into();
        }
    }
    if let Some(b) = union(&rects(Role::Index)) {
        o.values.insert("index_box".into(), box_text(b));
        o.values.insert("index_align".into(), align_of(b).into());
        o.values.insert("index_color".into(), ch.index_colour.clone());
        if let Some(f) = &ch.index_font {
            o.values.insert("index_font".into(), f.clone());
        }
        if ch.index_upper {
            o.season_text_format = "SEASON {season_number}".into();
            o.episode_text_format = "EPISODE {episode_number}".into();
        }
    }
    if let Some(b) = union(&rects(Role::Logo)) {
        o.values.insert("logo_box".into(), box_text(b));
    }
    let name = if ch.name.trim().is_empty() { imp.file_name.trim_end_matches(".psd").to_string() } else { ch.name.trim().to_string() };
    Design { name, style: "imported psd".into(), options: o, parts: vec![TITLE.into(), INDEX.into(), STYLE.into()] }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_font_names() {
        let mut b = b"xx /FontSet [ << /Name (\xfe\xff".to_vec();
        for u in "Georgia-Bold".encode_utf16() {
            b.extend(u.to_be_bytes());
        }
        b.extend(b") >> << /Name (\xfe\xff");
        for u in "AdobeInvisFont".encode_utf16() {
            b.extend(u.to_be_bytes());
        }
        b.extend(b") >> ]");
        assert_eq!(font_names(&b), vec!["Georgia-Bold".to_string()]);
    }
}
