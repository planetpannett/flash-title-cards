//! The 34 title card styles, ported from TitleCardMaker. Each style builds the same ImageMagick
//! command TitleCardMaker builds, so the cards come out the same.
pub mod types;

use crate::magick::Magick;
use crate::pyfmt::{f, fx, fxs, Num};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub const WIDTH: i64 = 3200;
pub const HEIGHT: i64 = 1800;
pub const TITLE_CARD_SIZE: &str = "3200x1800";

/// Everything a card needs from outside: where the bundled files are and how big to save.
#[derive(Clone, Debug)]
pub struct Env {
    /// TitleCardMaker's assets folder (fonts, gradients, textures)
    pub assets: PathBuf,
    /// output size, e.g. "1920x1080"
    pub card_dimensions: String,
    pub quality: i64,
    /// scratch folder for intermediate images
    pub temp_dir: PathBuf,
}

impl Env {
    pub fn reference(&self, folder: &str) -> PathBuf {
        self.assets.join(folder)
    }
}

pub type Cmds = Vec<String>;
pub use crate::cmds;
pub use std::path::{Path as StdPath};

/// Builds a command list from strings and lists of strings (Python's `[a, *b, c]`).
#[macro_export]
macro_rules! cmds {
    ($($e:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut v: Vec<String> = Vec::new();
        $( $crate::cards::Extend::extend_into($e, &mut v); )*
        v
    }};
}

pub trait Extend {
    fn extend_into(self, v: &mut Vec<String>);
}
impl Extend for String {
    fn extend_into(self, v: &mut Vec<String>) {
        v.push(self)
    }
}
impl Extend for &String {
    fn extend_into(self, v: &mut Vec<String>) {
        v.push(self.clone())
    }
}
impl Extend for &str {
    fn extend_into(self, v: &mut Vec<String>) {
        v.push(self.to_string())
    }
}
impl Extend for Vec<String> {
    fn extend_into(self, v: &mut Vec<String>) {
        v.extend(self)
    }
}
impl Extend for &Vec<String> {
    fn extend_into(self, v: &mut Vec<String>) {
        v.extend(self.iter().cloned())
    }
}

pub fn q(p: &Path) -> String {
    format!("\"{}\"", p.display())
}

/// `str(path.resolve())`
pub fn ps(p: &Path) -> String {
    p.display().to_string()
}

// ---------------------------------------------------------------------------
// Card arguments (what TitleCardMaker's pydantic models validate)

#[derive(Clone, Debug, Default)]
pub struct Args {
    pub map: Map<String, Value>,
}

impl Args {
    pub fn new(map: Map<String, Value>) -> Self {
        Args { map }
    }
    pub fn has(&self, k: &str) -> bool {
        self.map.get(k).map(|v| !v.is_null()).unwrap_or(false)
    }
    pub fn raw(&self, k: &str) -> Option<&Value> {
        self.map.get(k).filter(|v| !v.is_null())
    }
    pub fn s(&self, k: &str, default: &str) -> String {
        self.opt_s(k).unwrap_or_else(|| default.to_string())
    }
    pub fn opt_s(&self, k: &str) -> Option<String> {
        match self.raw(k)? {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(if *b { "True".into() } else { "False".into() }),
            other => Some(other.to_string()),
        }
    }
    pub fn fl(&self, k: &str, default: f64) -> f64 {
        self.opt_f(k).unwrap_or(default)
    }
    pub fn opt_f(&self, k: &str) -> Option<f64> {
        match self.raw(k)? {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.trim().parse().ok(),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            _ => None,
        }
    }
    pub fn i(&self, k: &str, default: i64) -> i64 {
        self.opt_i(k).unwrap_or(default)
    }
    pub fn opt_i(&self, k: &str) -> Option<i64> {
        match self.raw(k)? {
            Value::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|x| x.fract() == 0.0).map(|x| x as i64)),
            Value::String(s) => s.trim().parse().ok(),
            Value::Bool(b) => Some(*b as i64),
            _ => None,
        }
    }
    pub fn b(&self, k: &str, default: bool) -> bool {
        match self.raw(k) {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" | "t" | "y" => true,
                "false" | "0" | "no" | "off" | "f" | "n" => false,
                _ => default,
            },
            Some(Value::Number(n)) => n.as_f64().map(|x| x != 0.0).unwrap_or(default),
            _ => default,
        }
    }
    pub fn path(&self, k: &str) -> Option<PathBuf> {
        self.opt_s(k).filter(|s| !s.is_empty()).map(PathBuf::from)
    }
    /// A number that keeps Python's int/float type from the JSON value.
    pub fn num(&self, k: &str, default: Num) -> Num {
        match self.raw(k) {
            Some(Value::Number(n)) => {
                if let Some(i) = n.as_i64() {
                    match default {
                        Num::F(_) => Num::F(i as f64),
                        Num::I(_) => Num::I(i),
                    }
                } else {
                    Num::F(n.as_f64().unwrap_or(default.v()))
                }
            }
            Some(Value::String(s)) => match default {
                Num::I(_) => s.trim().parse().map(Num::I).unwrap_or(default),
                Num::F(_) => s.trim().parse().map(Num::F).unwrap_or(default),
            },
            _ => default,
        }
    }
}

/// The text and style flags every card with title/season/episode text takes
/// (TitleCardMaker's BaseCardTypeAllText).
#[derive(Clone, Debug)]
pub struct Base {
    pub source_file: PathBuf,
    pub card_file: PathBuf,
    pub blur: bool,
    pub grayscale: bool,
    pub title_text: String,
    pub season_text: String,
    pub episode_text: String,
    pub hide_season_text: bool,
    pub hide_episode_text: bool,
}

impl Base {
    pub fn from(a: &Args) -> Base {
        Base::from_case(a, true)
    }
    /// `upper` = false for styles whose model doesn't uppercase season/episode text
    pub fn from_case(a: &Args, upper: bool) -> Base {
        let up = |s: String| if upper { s.to_uppercase() } else { s };
        let season_text = up(a.s("season_text", ""));
        let episode_text = up(a.s("episode_text", ""));
        Base {
            source_file: a.path("source_file").unwrap_or_default(),
            card_file: a.path("card_file").unwrap_or_default(),
            blur: a.b("blur", false),
            grayscale: a.b("grayscale", false),
            title_text: a.s("title_text", ""),
            hide_season_text: a.b("hide_season_text", false) || season_text.is_empty(),
            hide_episode_text: a.b("hide_episode_text", false) || episode_text.is_empty(),
            season_text,
            episode_text,
        }
    }
}

/// TitleCardMaker's title font customisations.
#[derive(Clone, Debug)]
pub struct Font {
    pub color: String,
    pub file: String,
    pub interline_spacing: i64,
    pub interword_spacing: i64,
    pub kerning: f64,
    pub size: f64,
    pub stroke_width: f64,
    pub vertical_shift: i64,
}

impl Font {
    pub fn from(a: &Args, default_color: &str, default_file: &Path) -> Font {
        Font {
            color: a.s("font_color", default_color),
            file: a.opt_s("font_file").unwrap_or_else(|| ps(default_file)),
            interline_spacing: a.i("font_interline_spacing", 0),
            interword_spacing: a.i("font_interword_spacing", 0),
            kerning: a.fl("font_kerning", 1.0),
            size: a.fl("font_size", 1.0),
            stroke_width: a.fl("font_stroke_width", 1.0),
            vertical_shift: a.i("font_vertical_shift", 0),
        }
    }
}

// ---------------------------------------------------------------------------
// Shared commands from BaseCardType

pub struct Style {
    pub blur: bool,
    pub grayscale: bool,
    pub blur_profile: &'static str,
}

pub fn resize() -> Cmds {
    cmds![
        "-sampling-factor 4:4:4",
        "-set colorspace sRGB",
        "+profile \"*\"",
        "-background transparent",
        "-gravity center",
        format!("-resize \"{TITLE_CARD_SIZE}^\""),
        format!("-extent \"{TITLE_CARD_SIZE}\""),
    ]
}

pub fn style(s: &Style) -> Cmds {
    cmds![
        "-sampling-factor 4:4:4",
        "-set colorspace sRGB",
        "+profile \"*\"",
        if s.blur { format!("-blur {}", s.blur_profile) } else { String::new() },
        if s.grayscale { "-colorspace gray".to_string() } else { String::new() },
        if s.grayscale { "-set colorspace sRGB".to_string() } else { String::new() },
    ]
}

pub fn resize_and_style(s: &Style) -> Cmds {
    cmds![
        "-sampling-factor 4:4:4",
        "-set colorspace sRGB",
        "+profile \"*\"",
        "-background transparent",
        "-gravity center",
        format!("-resize \"{TITLE_CARD_SIZE}^\""),
        format!("-extent \"{TITLE_CARD_SIZE}\""),
        if s.blur { format!("-blur {}", s.blur_profile) } else { String::new() },
        if s.grayscale { "-colorspace gray".to_string() } else { String::new() },
        "-set colorspace sRGB",
    ]
}

/// A "mask" image next to the source (e.g. s1e1-mask.png) drawn on top of the card.
pub fn find_mask(file: &Path) -> Option<PathBuf> {
    let dir = file.parent()?;
    let stem = file.file_stem()?.to_string_lossy().to_string();
    let entries: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    let find = |prefix: &str| {
        let mut m: Vec<&PathBuf> = entries
            .iter()
            .filter(|p| {
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                name.starts_with(prefix) && name.len() > prefix.len()
            })
            .collect();
        m.sort();
        m.first().map(|p| (*p).clone())
    };
    find(&format!("{stem}-mask.")).or_else(|| find(&format!("{stem}_mask."))).or_else(|| find("mask."))
}

pub fn add_overlay_mask(s: &Style, file: &Path, pre: Option<Cmds>, x: i64, y: i64) -> Cmds {
    if s.blur || s.grayscale {
        return vec![];
    }
    let Some(mask) = find_mask(file) else { return vec![] };
    let pre = pre.unwrap_or_else(|| resize_and_style(s));
    cmds![r"\(", q(&mask), resize(), pre, r"\)", format!("-geometry {}{}", crate::pyfmt::is(x), crate::pyfmt::is(y)), r"-composite",]
}

pub fn resize_output(env: &Env) -> Cmds {
    cmds![
        "-sampling-factor 4:4:4",
        "-set colorspace sRGB",
        "+profile \"*\"",
        "-background transparent",
        "-gravity center",
        format!("-resize \"{}\"", env.card_dimensions),
        format!("-extent \"{}\"", env.card_dimensions),
        format!("-quality {}", env.quality),
    ]
}

/// `add_drop_shadow(commands, shadow, x, y, shadow_color=, compose=)`
pub fn add_drop_shadow(commands: Cmds, shadow: &str, x: f64, y: f64, shadow_color: &str, compose: bool) -> Cmds {
    if commands.is_empty() {
        return vec![];
    }
    let compose_cmds =
        if compose { cmds![format!("-geometry {}{}", fxs(x, 0), fxs(y, 0)), "-composite"] } else { vec![] };
    cmds![
        r"\(",
        commands,
        r"\(",
        "+clone",
        format!("-background \"{shadow_color}\""),
        format!("-shadow {shadow}"),
        r"\)",
        "+swap",
        "-background None",
        "-layers merge",
        "+repage",
        r"\)",
        compose_cmds,
    ]
}

/// TitleCardMaker's Shadow: `{opacity}x{sigma}{x:+}{y:+}`
pub fn shadow(opacity: i64, sigma: i64, x: i64, y: i64) -> String {
    format!("{opacity}x{sigma}{}{}", crate::pyfmt::is(x), crate::pyfmt::is(y))
}

/// Coordinate string `x,y` with no decimals
#[derive(Clone, Copy, Debug)]
pub struct Coord {
    pub x: f64,
    pub y: f64,
}

impl Coord {
    pub fn new(x: f64, y: f64) -> Self {
        Coord { x, y }
    }
    pub fn s(&self) -> String {
        format!("{},{}", fx(self.x, 0), fx(self.y, 0))
    }
    pub fn svg(&self) -> String {
        format!("{} {}", fx(self.x, 1), fx(self.y, 1))
    }
    pub fn add(&self, x: f64, y: f64) -> Coord {
        Coord::new(self.x + x, self.y + y)
    }
}

pub struct Rect {
    pub start: Coord,
    pub end: Coord,
}

impl Rect {
    pub fn new(start: Coord, end: Coord) -> Self {
        Rect { start, end }
    }
    pub fn s(&self) -> String {
        format!("{},{}", self.start.s(), self.end.s())
    }
    pub fn draw(&self) -> String {
        format!("-draw \"rectangle {}\"", self.s())
    }
    pub fn width(&self) -> f64 {
        (self.start.x - self.end.x).abs()
    }
    pub fn height(&self) -> f64 {
        (self.start.y - self.end.y).abs()
    }
}

pub fn line_draw(a: Coord, b: Coord) -> String {
    format!("-draw \"path 'M {} L {}'\"", a.s(), b.s())
}

pub fn fnum(x: f64) -> String {
    f(x)
}

/// Run the final card command.
pub fn finish(m: &mut Magick, c: Cmds) {
    m.run(&c);
}

/// "top right bottom left" box adjustments, e.g. "0 10 0 -5"
pub fn box_adjustments(a: &Args, key: &str) -> [i64; 4] {
    let Some(s) = a.opt_s(key) else { return [0; 4] };
    let parts: Vec<i64> = s.split_whitespace().filter_map(|p| p.trim_start_matches('+').parse().ok()).collect();
    if parts.len() == 4 {
        [parts[0], parts[1], parts[2], parts[3]]
    } else {
        [0; 4]
    }
}

/// A random number in [0, 1) (for the styles with a "random" option)
pub fn random_unit() -> f64 {
    if std::env::var_os("FTC_PREDICTABLE_RANDOM").is_some() {
        return 0.0; // tests: always the first choice, like the Python harness
    }
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let mut x = n as u64 ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    (x % 1_000_000) as f64 / 1_000_000.0
}

/// Python's `random.randint(a, b)`; None where Python raises (a > b)
pub fn randint(a: i64, b: i64) -> Option<i64> {
    if a > b {
        return None;
    }
    let r = random_unit();
    Some((a + (r * (b - a + 1) as f64) as i64).min(b))
}

// ---------------------------------------------------------------------------
// Style registry

pub trait Card {
    fn create(&self, m: &mut Magick) -> Result<(), String>;
}

pub fn make(identifier: &str, a: &Args, env: &Env) -> Result<Box<dyn Card>, String> {
    types::make(identifier, a, env)
}
