//! Turns a Plex episode and the user's choices into the arguments a card style takes, the same
//! way TitleCardMaker's card settings do: font replacements, title splitting, text case,
//! season and episode text formats.
use crate::cards::Args;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize)]
pub struct Extra {
    pub name: String,
    pub identifier: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tooltip: String,
    #[serde(default)]
    pub default: Option<Value>,
    #[serde(default)]
    pub allowed_values: Option<Vec<Value>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct StyleInfo {
    pub identifier: String,
    pub name: String,
    pub example: String,
    pub creators: Vec<String>,
    pub supports_custom_fonts: bool,
    pub supports_custom_seasons: bool,
    pub description: String,
    pub font_file: String,
    pub font_color: String,
    pub font_case: String,
    pub font_replacements: BTreeMap<String, String>,
    pub title_max_line_width: usize,
    pub title_max_line_count: usize,
    pub title_split_style: String,
    pub episode_text_format: String,
    pub season_text_format: Option<String>,
    pub uses_source_images: bool,
    pub needs_logo: bool,
    pub fields: Vec<String>,
    pub extras: Vec<Extra>,
    /// not listed with the others (Imported PSD: used through saved designs)
    #[serde(default)]
    pub hidden: bool,
}

impl StyleInfo {
    pub fn has_field(&self, f: &str) -> bool {
        self.fields.iter().any(|x| x == f)
    }
}

pub fn styles() -> &'static [StyleInfo] {
    use std::sync::OnceLock;
    static STYLES: OnceLock<Vec<StyleInfo>> = OnceLock::new();
    STYLES.get_or_init(|| serde_json::from_str(include_str!("../assets/styles.json")).expect("styles.json"))
}

pub fn style(identifier: &str) -> Option<&'static StyleInfo> {
    styles().iter().find(|s| s.identifier == identifier)
}

// ---------------------------------------------------------------------------
// Text helpers (TitleCardMaker's format string functions)

const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

fn under_thousand(n: u64) -> String {
    let mut parts = String::new();
    let h = n / 100;
    let rest = n % 100;
    if h > 0 {
        parts.push_str(&format!("{} hundred", ONES[h as usize]));
        if rest > 0 {
            parts.push_str(" and ");
        }
    }
    if rest > 0 || h == 0 {
        if rest < 20 {
            parts.push_str(ONES[rest as usize]);
        } else {
            parts.push_str(TENS[(rest / 10) as usize]);
            if rest % 10 > 0 {
                parts.push('-');
                parts.push_str(ONES[(rest % 10) as usize]);
            }
        }
    }
    parts
}

/// English cardinal words, as num2words writes them ("one thousand, two hundred and thirty-four")
pub fn to_cardinal(n: i64) -> String {
    if n < 0 {
        return format!("minus {}", to_cardinal(-n));
    }
    let n = n as u64;
    if n < 1000 {
        return under_thousand(n);
    }
    let scales = [(1_000_000_000u64, "billion"), (1_000_000, "million"), (1_000, "thousand")];
    let mut out: Vec<String> = Vec::new();
    let mut rest = n;
    for (value, name) in scales {
        if rest >= value {
            out.push(format!("{} {name}", under_thousand(rest / value)));
            rest %= value;
        }
    }
    if rest > 0 {
        if rest < 100 {
            return format!("{} and {}", out.join(", "), under_thousand(rest));
        }
        out.push(under_thousand(rest));
    }
    out.join(", ")
}

pub fn to_roman(n: i64) -> String {
    if !(1..=3999).contains(&n) {
        return n.to_string();
    }
    let n = n as usize;
    let m = ["", "M", "MM", "MMM"];
    let c = ["", "C", "CC", "CCC", "CD", "D", "DC", "DCC", "DCCC", "CM"];
    let x = ["", "X", "XX", "XXX", "XL", "L", "LX", "LXX", "LXXX", "XC"];
    let i = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    format!("{}{}{}{}", m[n / 1000], c[(n % 1000) / 100], x[(n % 100) / 10], i[n % 10])
}

const SMALL: [&str; 17] =
    ["a", "an", "and", "as", "at", "but", "by", "en", "for", "if", "in", "of", "on", "or", "the", "to", "via"];

fn cap(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Title Case (close to Python's titlecase: small words stay lower case, words already in
/// capitals or mixed case are left alone).
pub fn titlecase(s: &str) -> String {
    let words: Vec<&str> = s.split(' ').collect();
    let mut out = Vec::with_capacity(words.len());
    let mut after_colon = true;
    for (i, w) in words.iter().enumerate() {
        let letters: Vec<char> = w.chars().filter(|c| c.is_alphabetic()).collect();
        let has_inner_caps = letters.iter().skip(1).any(|c| c.is_uppercase());
        let word = if has_inner_caps {
            w.to_string()
        } else if !after_colon && i != words.len() - 1 && SMALL.contains(&w.to_lowercase().as_str()) {
            w.to_lowercase()
        } else {
            w.split('-').map(|p| p.split('/').map(cap).collect::<Vec<_>>().join("/")).collect::<Vec<_>>().join("-")
        };
        after_colon = w.ends_with(':');
        out.push(word);
    }
    out.join(" ")
}

pub fn apply_case(case: &str, s: &str) -> String {
    match case {
        "blank" => String::new(),
        "lower" => s.to_lowercase(),
        "title" => titlecase(s),
        "upper" => s.to_uppercase(),
        _ => s.to_string(),
    }
}

/// Fills in a format string like "Episode {to_cardinal(episode_number)}".
pub fn format(fmt: &str, vars: &BTreeMap<String, Value>) -> String {
    fn eval(expr: &str, vars: &BTreeMap<String, Value>) -> String {
        let expr = expr.trim();
        if let Some(inner) = expr.strip_suffix(".upper()") {
            return eval(inner, vars).to_uppercase();
        }
        if let Some(inner) = expr.strip_suffix(".lower()") {
            return eval(inner, vars).to_lowercase();
        }
        if let Some(inner) = expr.strip_suffix(".title()") {
            return titlecase(&eval(inner, vars).to_lowercase());
        }
        if let Some((func, rest)) = expr.split_once('(') {
            let arg = rest.trim_end_matches(')');
            let num = || eval(arg, vars).trim().parse::<i64>().unwrap_or(0);
            return match func.trim() {
                "to_cardinal" => to_cardinal(num()),
                "to_roman_numeral" => to_roman(num()),
                "titlecase" => titlecase(&eval(arg, vars)),
                "to_lowercase" | "lower" => eval(arg, vars).to_lowercase(),
                "to_uppercase" | "upper" => eval(arg, vars).to_uppercase(),
                _ => eval(arg, vars),
            };
        }
        // {episode_number:02}
        let (name, spec) = match expr.split_once(':') {
            Some((n, s)) => (n, Some(s)),
            None => (expr, None),
        };
        let v = match vars.get(name) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        };
        match spec {
            Some(s) if s.starts_with('0') => {
                let w: usize = s.parse().unwrap_or(0);
                match v.parse::<i64>() {
                    Ok(n) => format!("{n:0w$}"),
                    Err(_) => v,
                }
            }
            _ => v,
        }
    }
    let mut out = String::new();
    let mut chars = fmt.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            let mut depth = 1;
            let mut expr = String::new();
            for d in chars.by_ref() {
                if d == '{' {
                    depth += 1;
                } else if d == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                expr.push(d);
            }
            out.push_str(&eval(&expr, vars));
        } else {
            out.push(c);
        }
    }
    out
}

pub fn apply_replacements(text: &str, repl: &BTreeMap<String, String>, pre: bool) -> String {
    let mut t = text.to_string();
    for (from, to) in repl {
        if (pre && from.starts_with("post:")) || (!pre && from.starts_with("pre:")) {
            continue;
        }
        let from = from.strip_prefix("pre:").or_else(|| from.strip_prefix("post:")).unwrap_or(from);
        if !from.is_empty() {
            t = t.replace(from, to);
        }
    }
    t
}

// ---------------------------------------------------------------------------
// Building a card

/// What we know about the episode a card is for.
#[derive(Clone, Debug, Default)]
pub struct EpisodeInfo {
    pub series_name: String,
    pub year: Option<i64>,
    pub season_number: i64,
    pub episode_number: i64,
    pub absolute_number: Option<i64>,
    pub title: String,
    pub season_episode_max: i64,
    pub watched: bool,
    /// the Plex library the series is in (Sticker Cut picks its cut-out model by it)
    pub library: String,
    /// the series' key (for working out a series-wide title size)
    pub series_key: String,
}

/// The user's choices for one series (or the defaults).
#[derive(Clone, Debug, Default, serde::Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CardOptions {
    /// font_color, font_size, ... and style extras, as text
    pub values: BTreeMap<String, String>,
    pub font_file: Option<String>,
    pub hide_season_text: bool,
    pub hide_episode_text: bool,
    /// custom formats ("" = the style's own)
    pub season_text_format: String,
    pub episode_text_format: String,
    /// "" = the style's own case
    pub font_case: String,
}

pub struct CardRequest<'a> {
    pub style: &'a StyleInfo,
    pub info: &'a EpisodeInfo,
    pub options: &'a CardOptions,
    pub source_file: PathBuf,
    pub card_file: PathBuf,
    pub logo_file: Option<PathBuf>,
    pub blur: bool,
    pub grayscale: bool,
}

/// Number-like option values keep their type (TitleCardMaker validates them the same way).
fn value_of(text: &str) -> Value {
    let t = text.trim();
    if let Ok(i) = t.parse::<i64>() {
        return Value::from(i);
    }
    if let Ok(f) = t.parse::<f64>() {
        if let Some(n) = serde_json::Number::from_f64(f) {
            return Value::Number(n);
        }
    }
    match t {
        "True" | "true" => Value::Bool(true),
        "False" | "false" => Value::Bool(false),
        _ => Value::String(text.to_string()),
    }
}

pub fn vars(info: &EpisodeInfo) -> BTreeMap<String, Value> {
    let mut v = BTreeMap::new();
    v.insert("series_name".into(), Value::from(info.series_name.clone()));
    v.insert(
        "series_full_name".into(),
        Value::from(match info.year {
            Some(y) => format!("{} ({y})", info.series_name),
            None => info.series_name.clone(),
        }),
    );
    if let Some(y) = info.year {
        v.insert("year".into(), Value::from(y));
    }
    v.insert("season_number".into(), Value::from(info.season_number));
    v.insert("episode_number".into(), Value::from(info.episode_number));
    v.insert("absolute_number".into(), Value::from(info.absolute_number.unwrap_or(info.episode_number)));
    v.insert("season_episode_max".into(), Value::from(info.season_episode_max));
    v.insert("title".into(), Value::from(info.title.clone()));
    v.insert("episode_title".into(), Value::from(info.title.clone()));
    v
}

/// Season text when no format is set: TitleCardMaker's defaults per style.
pub fn season_text(style: &StyleInfo, info: &EpisodeInfo, options: &CardOptions) -> String {
    let v = vars(info);
    if !options.season_text_format.is_empty() {
        return format(&options.season_text_format, &v);
    }
    if style.identifier == "calligraphy" && info.season_number == 0 {
        return "Specials".into();
    }
    if let Some(f) = &style.season_text_format {
        return format(f, &v);
    }
    if info.season_number == 0 {
        "Specials".into()
    } else {
        format!("Season {}", info.season_number)
    }
}

/// One of the style editor's moves, in pixels on the 3200×1800 canvas
pub fn move_value(options: &CardOptions, key: &str) -> i64 {
    options.values.get(key).and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0).round() as i64
}

/// Styles that move their text themselves, as one block (the editor moves both together)
pub fn moves_as_block(style: &str) -> bool {
    style == "glass pill"
}

/// The style editor's moves for one card: the title, and the season and episode text, shifted
/// by the pixels stored in `ftc_title_x`, `ftc_title_y`, `ftc_index_x` and `ftc_index_y`.
pub fn text_moves(options: &CardOptions, args: &Args) -> Vec<crate::magick::TextMove> {
    edits(options, args).0
}

/// A size set in the style editor, as a share (ftc_…_s is a percentage; 100 = as drawn)
pub fn scale_value(options: &CardOptions, key: &str) -> f64 {
    options.values.get(key).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| *v > 1.0).map(|v| v / 100.0).unwrap_or(1.0)
}

/// Shapes the style editor has changed: ftc_shape<n>_x, _y, _s, _hide and _link
pub fn shape_numbers(options: &CardOptions) -> Vec<usize> {
    let mut out: Vec<usize> = options
        .values
        .keys()
        .filter_map(|k| k.strip_prefix("ftc_shape"))
        .filter_map(|k| k.split('_').next())
        .filter_map(|k| k.parse().ok())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The style editor's pieces of text, by their key in the options (ftc_<key>_x, _y, _s, _hide,
/// _fill, _font): the whole title, each line of it, the season and episode text together, and
/// the season text and episode text on their own
pub fn text_piece_keys(title_lines: usize) -> Vec<String> {
    let mut v = vec!["title".to_string(), "index".to_string()];
    v.extend((0..title_lines).map(|i| format!("line{i}")));
    v.push("season".into());
    v.push("episode".into());
    v
}

/// The style editor's changes for one card: the text moves (general ones first: the whole
/// title, then the season and episode text together, then lines and the season and episode
/// text on their own, whose colour and font win) and the shape changes
pub fn edits(options: &CardOptions, args: &Args) -> (Vec<crate::magick::TextMove>, Vec<crate::magick::ShapeEdit>) {
    use crate::magick::{PieceKind, TextMove};
    // a style that moves its text itself (Glass Pill moves the pill): the text isn't moved again
    let own = args.opt_s("move_x").is_some();
    let n = |k: &str| if own { 0 } else { move_value(options, k) };
    let get = |k: &str| options.values.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let title = args.s("title_text", "");
    let season = args.s("season_text", "");
    let episode = args.s("episode_text", "");
    let lines: Vec<String> = title.split('\n').map(|l| l.to_string()).collect();
    let mut out: Vec<TextMove> = Vec::new();
    let mut at: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut push = |key: &str, kind: PieceKind, texts: Vec<String>, out: &mut Vec<TextMove>| {
        if texts.iter().all(|t| t.trim().is_empty()) {
            return;
        }
        at.insert(key.to_string(), out.len());
        out.push(TextMove {
            kind,
            texts,
            dx: n(&format!("ftc_{key}_x")),
            dy: n(&format!("ftc_{key}_y")),
            scale: scale_value(options, &format!("ftc_{key}_s")),
            hide: get(&format!("ftc_{key}_hide")).map(|v| v == "1").unwrap_or(false),
            fill: get(&format!("ftc_{key}_fill")),
            font: get(&format!("ftc_{key}_font")),
        });
    };
    push("title", PieceKind::Title, vec![title.clone()], &mut out);
    push("index", PieceKind::Index, vec![season.clone(), episode.clone()], &mut out);
    if lines.len() > 1 {
        for (i, l) in lines.iter().enumerate() {
            push(&format!("line{i}"), PieceKind::Line(i), vec![l.clone()], &mut out);
        }
    }
    push("season", PieceKind::Season, vec![season.clone(), episode.clone()], &mut out);
    push("episode", PieceKind::Episode, vec![episode.clone(), season.clone()], &mut out);
    let shapes = shape_numbers(options)
        .into_iter()
        .map(|i| {
            let k = |suffix: &str| format!("ftc_shape{i}_{suffix}");
            let link = options.values.get(&k("link")).and_then(|v| at.get(v.as_str()).copied());
            crate::magick::ShapeEdit {
                n: i,
                dx: n(&k("x")),
                dy: n(&k("y")),
                scale: scale_value(options, &k("s")),
                hide: options.values.get(&k("hide")).map(|v| v == "1").unwrap_or(false),
                fill: get(&k("fill")),
                link,
            }
        })
        .collect();
    (out, shapes)
}

pub fn build_args(req: &CardRequest, assets: &std::path::Path) -> Args {
    let s = req.style;
    let o = req.options;
    let v = vars(req.info);
    let mut m = Map::new();
    let set = |m: &mut Map<String, Value>, k: &str, val: Value| {
        m.insert(k.to_string(), val);
    };

    // title: replacements, split, case, replacements again
    let default_font = assets.join(&s.font_file).display().to_string();
    let font_file = o.font_file.clone().filter(|f| !f.is_empty()).unwrap_or_else(|| default_font.clone());
    let title = apply_replacements(&req.info.title, &s.font_replacements, true);
    let mut width = s.title_max_line_width;
    let mut split_style = s.title_split_style.clone();
    if s.identifier == "striped" {
        if let Some(p) = o.values.get("text_position") {
            split_style = if p.contains("upper") { "top".into() } else { "bottom".into() };
        }
    }
    if s.identifier == "music" {
        if let Some(w) = o.values.get("player_width").and_then(|w| w.parse::<i64>().ok()) {
            width = (width as i64 * w / 900) as usize;
        }
    }
    if let Some(size) = o.values.get("font_size").and_then(|x| x.parse::<f64>().ok()) {
        if font_file == default_font && size > 0.0 {
            width = (width as f64 / size) as usize;
        }
    }
    if let Some(m) = o.values.get("font_line_split_modifier").and_then(|x| x.parse::<i64>().ok()) {
        width = (width as i64 + m).max(1) as usize;
    }
    // lines worked out by fitting the title to the card (see fit.rs), else the style's own split
    let split = match o.values.get("ftc_title_lines").filter(|l| !l.trim().is_empty()) {
        Some(lines) => lines.clone(),
        None => crate::title::split(&title, width, s.title_max_line_count, &split_style),
    };
    let case = if o.font_case.is_empty() { s.font_case.as_str() } else { o.font_case.as_str() };
    let title_text = apply_replacements(&apply_case(case, &split), &s.font_replacements, false);

    let season = season_text(s, req.info, o);
    let episode_fmt = if o.episode_text_format.is_empty() { &s.episode_text_format } else { &o.episode_text_format };
    let episode = format(episode_fmt, &v);

    set(&mut m, "source_file", Value::from(req.source_file.display().to_string()));
    set(&mut m, "card_file", Value::from(req.card_file.display().to_string()));
    set(&mut m, "title_text", Value::from(title_text));
    set(&mut m, "season_text", Value::from(season));
    set(&mut m, "episode_text", Value::from(episode));
    set(&mut m, "hide_season_text", Value::Bool(o.hide_season_text));
    set(&mut m, "hide_episode_text", Value::Bool(o.hide_episode_text));
    set(&mut m, "blur", Value::Bool(req.blur));
    set(&mut m, "grayscale", Value::Bool(req.grayscale));
    set(&mut m, "watched", Value::Bool(req.info.watched));
    set(&mut m, "series_name", Value::from(req.info.series_name.clone()));
    // the numbers themselves, for Flash Title Cards' own styles (TitleCardMaker's ignore them)
    set(&mut m, "season_number", Value::from(req.info.season_number));
    set(&mut m, "episode_number", Value::from(req.info.episode_number));
    if let Some(l) = &req.logo_file {
        set(&mut m, "logo_file", Value::from(l.display().to_string()));
    } else if s.needs_logo || s.identifier == "music" {
        // a path that doesn't exist: the style skips the logo
        set(&mut m, "logo_file", Value::from(req.source_file.with_file_name("logo.png").display().to_string()));
    }
    if font_file != default_font {
        set(&mut m, "font_file", Value::from(font_file));
    }
    for (k, val) in &o.values {
        // ftc_… are the style editor's own (text moves), not the style's
        // (except the cut-out Sticker Cut is given)
        if val.trim().is_empty() || k == "font_line_split_modifier" || (k.starts_with("ftc_") && !k.starts_with("ftc_cutout_")) {
            continue;
        }
        // text options may use {series_name} and friends
        let text = if val.contains('{') { format(val, &v) } else { val.clone() };
        set(&mut m, k, value_of(&text));
    }
    if moves_as_block(&s.identifier) {
        set(&mut m, "move_x", Value::from(move_value(o, "ftc_title_x")));
        set(&mut m, "move_y", Value::from(move_value(o, "ftc_title_y")));
    }
    if s.identifier == "graph" && !m.contains_key("percentage") && req.info.season_episode_max > 0 {
        set(&mut m, "percentage", Value::from(req.info.episode_number as f64 / req.info.season_episode_max as f64));
    }
    Args::new(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        assert_eq!(to_cardinal(21), "twenty-one");
        assert_eq!(to_cardinal(105), "one hundred and five");
        assert_eq!(to_cardinal(1005), "one thousand and five");
        assert_eq!(to_cardinal(1234), "one thousand, two hundred and thirty-four");
        assert_eq!(titlecase("twenty-one"), "Twenty-One");
        assert_eq!(titlecase("one hundred and five"), "One Hundred and Five");
        assert_eq!(titlecase("the lord of the rings"), "The Lord of the Rings");
        let mut v = BTreeMap::new();
        v.insert("episode_number".to_string(), Value::from(3));
        assert_eq!(format("Episode {titlecase(to_cardinal(episode_number))}", &v), "Episode Three");
        assert_eq!(format("E{episode_number:02}", &v), "E03");
        assert_eq!(styles().len(), 73);
        assert_eq!(styles().iter().filter(|s| !s.hidden).count(), 71);
    }
}
