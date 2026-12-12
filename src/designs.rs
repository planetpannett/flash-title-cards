//! Card designs: the look of a card (or just part of it – the title text, the season and
//! episode text, a shape, or the style itself), copied from one series to paste on others and
//! kept under a name if you like.
//!
//! A design holds the options of the parts it was copied with. Pasting it puts those parts on
//! the series' own options and leaves the rest as they were; with "Everything else" the style
//! itself comes across too. A series keeps its own copy of the design it was given, so editing
//! the style afterwards never changes it, and that copy can be put back in one click.
use crate::pipeline::{self, CardOptions};
use serde::{Deserialize, Serialize};

/// Pieces of a card a design can hold
pub const TITLE: &str = "title";
pub const INDEX: &str = "index";
pub const STYLE: &str = "style";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Design {
    /// "" for a design copied without a name
    pub name: String,
    /// the style it was copied from (used when `parts` has "style")
    pub style: String,
    /// the options of the parts copied (all of them with "style")
    pub options: CardOptions,
    /// "title", "index", "shape0"…, "style"
    pub parts: Vec<String>,
}

/// The design a series was given, kept so it can be put back
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct KeptDesign {
    pub name: String,
    pub style: String,
    pub options: CardOptions,
}

/// Which part of a card an option belongs to. The struct's own fields go by these names:
/// font_file, font_case, season_text_format, episode_text_format, hide_season_text,
/// hide_episode_text.
pub fn part_of(key: &str) -> String {
    let k = key.to_ascii_lowercase();
    if let Some(rest) = k.strip_prefix("ftc_") {
        if let Some(n) = rest.strip_prefix("shape") {
            let n: String = n.chars().take_while(|c| c.is_ascii_digit()).collect();
            return format!("shape{n}");
        }
        if rest.starts_with("title") || rest.starts_with("line") {
            return TITLE.into();
        }
        if rest.starts_with("season") || rest.starts_with("episode") || rest.starts_with("index") {
            return INDEX.into();
        }
        return STYLE.into();
    }
    if k.contains("season") || k.contains("episode") || k.starts_with("index") || k.starts_with("hide_") {
        return INDEX.into();
    }
    if k.starts_with("font")
        || k.starts_with("title")
        || k.contains("stroke")
        || k.contains("shadow")
        || k.contains("outline")
        || k.contains("kerning")
        || k.contains("interline")
        || k.contains("interword")
    {
        return TITLE.into();
    }
    STYLE.into()
}

/// The options as one list of (key, value), the struct's own fields included
fn flat(o: &CardOptions) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = o.values.iter().map(|(k, x)| (k.clone(), x.clone())).collect();
    if let Some(f) = &o.font_file {
        v.push(("font_file".into(), f.clone()));
    }
    if !o.font_case.is_empty() {
        v.push(("font_case".into(), o.font_case.clone()));
    }
    if !o.season_text_format.is_empty() {
        v.push(("season_text_format".into(), o.season_text_format.clone()));
    }
    if !o.episode_text_format.is_empty() {
        v.push(("episode_text_format".into(), o.episode_text_format.clone()));
    }
    if o.hide_season_text {
        v.push(("hide_season_text".into(), "1".into()));
    }
    if o.hide_episode_text {
        v.push(("hide_episode_text".into(), "1".into()));
    }
    v
}

fn set(o: &mut CardOptions, key: &str, value: &str) {
    match key {
        "font_file" => o.font_file = Some(value.to_string()),
        "font_case" => o.font_case = value.to_string(),
        "season_text_format" => o.season_text_format = value.to_string(),
        "episode_text_format" => o.episode_text_format = value.to_string(),
        "hide_season_text" => o.hide_season_text = value == "1",
        "hide_episode_text" => o.hide_episode_text = value == "1",
        _ => {
            o.values.insert(key.to_string(), value.to_string());
        }
    }
}

/// Take away every option of a part
fn clear_part(o: &mut CardOptions, part: &str) {
    o.values.retain(|k, _| part_of(k) != part);
    if part == TITLE {
        o.font_file = None;
        o.font_case.clear();
    }
    if part == INDEX {
        o.season_text_format.clear();
        o.episode_text_format.clear();
        o.hide_season_text = false;
        o.hide_episode_text = false;
    }
}

/// Only the options of the parts given
pub fn only_parts(o: &CardOptions, parts: &[String]) -> CardOptions {
    let mut out = CardOptions::default();
    for (k, v) in flat(o) {
        if parts.contains(&part_of(&k)) {
            set(&mut out, &k, &v);
        }
    }
    out
}

/// Copy a design from a series' style and options
pub fn copy(name: &str, style: &str, opts: &CardOptions, parts: &[String]) -> Design {
    let options = if parts.iter().any(|p| p == STYLE) {
        // the style and all its options, but leaving out the pieces not picked
        let mut o = opts.clone();
        for p in all_parts(opts) {
            if p != STYLE && !parts.contains(&p) {
                clear_part(&mut o, &p);
            }
        }
        o
    } else {
        only_parts(opts, parts)
    };
    Design { name: name.trim().to_string(), style: style.to_string(), options, parts: parts.to_vec() }
}

/// Every part a set of options touches (title and season/episode text always)
fn all_parts(o: &CardOptions) -> Vec<String> {
    let mut v = vec![TITLE.to_string(), INDEX.to_string(), STYLE.to_string()];
    for (k, _) in flat(o) {
        let p = part_of(&k);
        if !v.contains(&p) {
            v.push(p);
        }
    }
    v
}

/// A series' style and options with a design put on them
pub fn apply(d: &Design, style: &str, opts: &CardOptions) -> (String, CardOptions) {
    let whole = d.parts.iter().any(|p| p == STYLE) && pipeline::style(&d.style).is_some();
    let (new_style, mut out) = if whole {
        // the design's style; the pieces it wasn't copied with stay as the series had them
        // (when the series was on the same style)
        let mut o = d.options.clone();
        if style == d.style {
            for p in all_parts(opts) {
                if p != STYLE && !d.parts.contains(&p) {
                    clear_part(&mut o, &p);
                    for (k, v) in flat(opts) {
                        if part_of(&k) == p {
                            set(&mut o, &k, &v);
                        }
                    }
                }
            }
        }
        (d.style.clone(), o)
    } else {
        (style.to_string(), opts.clone())
    };
    if !whole {
        for p in &d.parts {
            clear_part(&mut out, p);
        }
        for (k, v) in flat(&d.options) {
            set(&mut out, &k, &v);
        }
        // moves only make sense on the style they were made on
        if style != d.style {
            out.values.retain(|k, _| !(k.starts_with("ftc_") && (k.ends_with("_x") || k.ends_with("_y") || k.ends_with("_link"))));
            out.values.retain(|k, _| !k.starts_with("ftc_shape"));
        }
    }
    (new_style, out)
}

/// What the parts of a design are, in a few words
pub fn parts_text(parts: &[String]) -> String {
    let mut v = Vec::new();
    if parts.iter().any(|p| p == STYLE) {
        v.push("Whole design");
    } else {
        if parts.iter().any(|p| p == TITLE) {
            v.push("Title text");
        }
        if parts.iter().any(|p| p == INDEX) {
            v.push("Season and episode text");
        }
        if parts.iter().any(|p| p.starts_with("shape")) {
            v.push("Shapes");
        }
    }
    if v.is_empty() {
        return "Nothing".into();
    }
    if v.len() == 2 && v[0] == "Title text" && v[1] == "Season and episode text" {
        return "Text only".into();
    }
    v.join(", ")
}

/// A short description of a style and its options: "Corner Title · coloured title, text moved"
pub fn describe(style: &str, o: &CardOptions) -> String {
    let name = pipeline::style(style).map(|s| s.name.clone()).unwrap_or_else(|| style.to_string());
    let mut bits: Vec<String> = Vec::new();
    let colour = o.values.get("ftc_title_fill").or(o.values.get("font_color")).cloned();
    if let Some(c) = colour {
        bits.push(format!("{} title", colour_name(&c)));
    }
    if o.font_file.is_some() || o.values.keys().any(|k| k.starts_with("ftc_") && k.ends_with("_font")) {
        bits.push("own font".into());
    }
    let moved = o.values.iter().filter(|(k, v)| k.starts_with("ftc_") && (k.ends_with("_x") || k.ends_with("_y")) && v.trim() != "0").count();
    if moved > 0 {
        bits.push("text moved".into());
    }
    if o.values.keys().any(|k| k.starts_with("ftc_") && k.ends_with("_s")) {
        bits.push("resized".into());
    }
    if o.values.keys().any(|k| k.starts_with("ftc_") && k.ends_with("_hide")) {
        bits.push("pieces left out".into());
    }
    if bits.is_empty() {
        if *o == CardOptions::default() {
            return format!("{name} · as it comes");
        }
        return format!("{name} · own settings");
    }
    format!("{name} · {}", bits.join(", "))
}

/// A rough name for a colour ("red", "gold", …) for descriptions
pub fn colour_name(c: &str) -> String {
    let h = c.trim().trim_start_matches('#');
    if h.len() < 6 || !h[..6].chars().all(|x| x.is_ascii_hexdigit()) {
        return c.trim().to_string();
    }
    let n = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
    let (r, g, b) = (n(0), n(2), n(4));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max - min < 0.12 {
        return if max > 0.8 {
            "white".into()
        } else if max < 0.2 {
            "black".into()
        } else {
            "grey".into()
        };
    }
    let d = max - min;
    let hue = if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    match hue as i32 {
        0..=14 | 345..=360 => "red",
        15..=34 => "orange",
        35..=52 => "gold",
        53..=70 => "yellow",
        71..=160 => "green",
        161..=195 => "teal",
        196..=255 => "blue",
        256..=290 => "purple",
        _ => "pink",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(pairs: &[(&str, &str)]) -> CardOptions {
        let mut o = CardOptions::default();
        for (k, v) in pairs {
            set(&mut o, k, v);
        }
        o
    }

    #[test]
    fn text_only_keeps_the_rest() {
        let from = opts(&[("font_color", "#E04F5F"), ("ftc_title_y", "-80"), ("episode_text_color", "#FFF"), ("ftc_shape0_fill", "#000"), ("blur", "True")]);
        let d = copy("", "standard", &from, &[TITLE.into(), INDEX.into()]);
        assert!(d.options.values.contains_key("font_color"));
        assert!(d.options.values.contains_key("episode_text_color"));
        assert!(!d.options.values.contains_key("ftc_shape0_fill"));
        assert!(!d.options.values.contains_key("blur"));
        let to = opts(&[("font_color", "#FFFFFF"), ("separator", "-")]);
        let (style, out) = apply(&d, "standard", &to);
        assert_eq!(style, "standard");
        assert_eq!(out.values.get("font_color").unwrap(), "#E04F5F");
        assert_eq!(out.values.get("ftc_title_y").unwrap(), "-80");
        assert_eq!(out.values.get("separator").unwrap(), "-");
        // on another style the moves are left behind
        let (_, out) = apply(&d, "corner title", &to);
        assert!(!out.values.contains_key("ftc_title_y"));
        assert_eq!(out.values.get("font_color").unwrap(), "#E04F5F");
    }

    #[test]
    fn whole_design_brings_the_style() {
        let from = opts(&[("font_color", "#E04F5F"), ("blur", "True")]);
        let d = copy("Red", "corner title", &from, &[TITLE.into(), INDEX.into(), STYLE.into()]);
        let (style, out) = apply(&d, "standard", &CardOptions::default());
        assert_eq!(style, "corner title");
        assert_eq!(out, from);
    }

    #[test]
    fn colour_names() {
        assert_eq!(colour_name("#E04F5F"), "red");
        assert_eq!(colour_name("#E5A00D"), "gold");
        assert_eq!(colour_name("#FFFFFF"), "white");
        assert_eq!(colour_name("#3B82F6"), "blue");
    }
}
