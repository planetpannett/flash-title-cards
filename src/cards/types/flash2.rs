//! Flash Title Cards' styles 44–55, after typography seen on fan-made title cards: Spelled Out,
//! Kicker, Wide Spaced, Mixed Serif, Typewriter, Field Report, Framed Strip, Speed Italic,
//! Bracketed, Highlighter, Stacked and Distressed.
//!
//! Like the others, each draws at 3200×1800 and is resized to the card size at the end. Fonts
//! are in the flash2 folder of the card assets.
use super::flash::{hex_color, Common};
use crate::cards::*;
use crate::magick::{escape_chars as esc, Magick};
use crate::pyfmt::f;

const INTER_SB: &str = "flash2/Inter-SemiBold.otf";
const INTER_L: &str = "flash2/Inter-Light.otf";
const CRIMSON: &str = "flash2/CrimsonText-Regular.ttf";

/// The same in a colour (#RRGGBB)
pub(super) fn fade_c(side: &str, strength: f64, colour: &str) -> Cmds {
    let a = (strength.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a == 0 {
        return vec![];
    }
    let hex = {
        let h = colour.trim().trim_start_matches('#');
        if h.len() >= 6 && h[..6].chars().all(|c| c.is_ascii_hexdigit()) { h[..6].to_uppercase() } else { "000000".into() }
    };
    let (size, rotate) = match side {
        "north" => ("3200x1800", "-rotate 180"),
        "west" => ("1800x3200", "-rotate 90"),
        "east" => ("1800x3200", "-rotate -90"),
        _ => ("3200x1800", ""),
    };
    let mut c = cmds!["(", format!("-size {size}"), format!("gradient:\"#{hex}00\"-\"#{hex}{a:02x}\"")];
    if !rotate.is_empty() {
        c.push(rotate.to_string());
    }
    c.extend(cmds![")", "-gravity center", "-composite"]);
    c
}

/// Settings for a line of text in one of the bundled fonts
pub(super) fn small(c: &Common, font: &str, size: f64, kerning: f64, fill: &str) -> Cmds {
    cmds![
        format!("-font {}", c.font(font)),
        format!("-pointsize {}", f(size)),
        format!("-kerning {}", f(kerning)),
        "-interline-spacing 0",
        "-interword-spacing 0",
        format!("-fill {}", hex_color(fill)),
    ]
}

pub(super) fn at(gravity: &str, x: i64, y: i64, text: &str) -> Cmds {
    cmds![format!("-gravity {gravity}"), format!("-annotate {x:+}{y:+} \"{text}\"")]
}

/// The side a style is on: "left" or "right" (anything else is left)
pub(super) fn right(s: &str) -> bool {
    s.trim().eq_ignore_ascii_case("right")
}

/// The fade every style here has: how strong (0 = off) and its colour
pub(super) struct Fx {
    fade: Option<f64>,
    pub(super) colour: String,
    /// which side the fade comes from, if not the style's own
    side: Option<String>,
}

impl Fx {
    pub(super) fn new(a: &Args) -> Fx {
        Fx {
            fade: a.opt_s("fade").and_then(|v| v.trim().parse().ok()),
            colour: a.s("fade_color", "#000000"),
            side: a.opt_s("fade_side").map(|s| s.trim().to_lowercase()).and_then(|s| match s.as_str() {
                "left" | "west" => Some("west".to_string()),
                "right" | "east" => Some("east".to_string()),
                "top" | "north" => Some("north".to_string()),
                "bottom" | "south" => Some("south".to_string()),
                _ => None,
            }),
        }
    }
    /// the fade asked for, or the style's own amount
    pub(super) fn amount(&self, default: f64) -> f64 {
        self.fade.unwrap_or(default)
    }
    pub(super) fn cmds(&self, side: &str, default: f64) -> Cmds {
        fade_c(self.side.as_deref().unwrap_or(side), self.amount(default), &self.colour)
    }
}

// ---------------------------------------------------------------------------------- Spelled Out

/// "EPISODE FOUR" as the big line, a small line above it and the title small underneath
pub struct SpelledOut {
    c: Common,
    fx: Fx,
    top_text: Option<String>,
    top_color: String,
    show_title: bool,
    fade: f64,
}

impl SpelledOut {
    pub fn new(a: &Args, env: &Env) -> Self {
        SpelledOut {
            fx: Fx::new(a),
            c: Common::new(a, env, "#F3EEE3", "flash2/Cardo-Regular.ttf", true),
            top_text: a.opt_s("top_text"),
            top_color: a.s("episode_text_color", "#D8D2C4"),
            show_title: a.b("show_title", true),
            fade: a.fl("fade", 0.85),
        }
    }
}

impl Card for SpelledOut {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("south", self.fade)];
        // the big line is the episode text (or the title when that's hidden)
        let (big, under) = if c.episode.is_empty() { (c.title.clone(), String::new()) } else { (c.episode.clone(), c.title.clone()) };
        let top = match &self.top_text {
            Some(t) if !c.season.is_empty() => format!("{}  ·  {}", esc(&t.to_uppercase()), c.season),
            Some(t) => esc(&t.to_uppercase()),
            None => c.season.clone(),
        };
        let shift = c.font.vertical_shift;
        let under_y = 137 + shift;
        let big_y = if self.show_title && !under.is_empty() { 233 + shift } else { 150 + shift };
        let big_font = c.title_font(250.0, 16.0, -20);
        let big_h = c.text_box(m, &big_font, if big.is_empty() { " " } else { &big }).1.max(150.0);
        if !top.is_empty() {
            cmd.extend(small(c, CRIMSON, 57.0, 10.0, &self.top_color));
            cmd.extend(at("southwest", 183, big_y + big_h as i64 + 40, &top));
        }
        if !big.is_empty() {
            cmd.extend(big_font);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("southwest", 173, big_y, &big));
        }
        if self.show_title && !under.is_empty() {
            cmd.extend(small(c, CRIMSON, 77.0, 3.0, &self.top_color));
            cmd.extend(at("southwest", 187, under_y, &under.replace('\n', " ")));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------------- Kicker

/// A small coloured season and episode line above a big condensed title
pub struct Kicker {
    c: Common,
    fx: Fx,
    kicker_color: String,
    side: String,
    fade: f64,
}

impl Kicker {
    pub fn new(a: &Args, env: &Env) -> Self {
        Kicker {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash2/Anton-Regular.ttf", true),
            kicker_color: a.s("episode_text_color", "#E0453A"),
            side: a.s("side", "left"),
            fade: a.fl("fade", 0.8),
        }
    }
}

impl Card for Kicker {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let r = right(&self.side);
        let g = if r { "east" } else { "west" };
        let mut cmd = cmds![c.base(), self.fx.cmds(if r { "east" } else { "west" }, self.fade)];
        let title_font = c.title_font(250.0, 0.0, -30);
        let th = c.title_height(m, &title_font).max(150.0);
        let ty = 33 + c.font.vertical_shift;
        let index = c.index("  •  ");
        if !index.is_empty() {
            cmd.extend(small(c, INTER_SB, 60.0, 7.0, &self.kicker_color));
            cmd.extend(at(g, 200, ty - (th / 2.0) as i64 - 60, &index));
        }
        if !c.title.is_empty() {
            cmd.extend(title_font);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at(g, 187, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------- Wide Spaced

/// Thin, widely spaced capitals on a dimmed picture
pub struct WideSpaced {
    c: Common,
    fx: Fx,
    spacing: f64,
    dim: i64,
    side: String,
    index_color: String,
}

impl WideSpaced {
    pub fn new(a: &Args, env: &Env) -> Self {
        WideSpaced {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash2/Inter-ExtraLight.otf", true),
            spacing: a.fl("letter_spacing", 60.0),
            dim: a.i("dim", 30),
            side: a.s("side", "left"),
            index_color: a.s("episode_text_color", "#C9CDD2"),
        }
    }
}

impl Card for WideSpaced {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let r = right(&self.side);
        let g = if r { "east" } else { "west" };
        let dim = self.dim.clamp(0, 90);
        let mut cmd = cmds![c.base()];
        if dim > 0 {
            cmd.push(format!("-modulate {},{}", 100 - dim, 100 - dim));
        }
        cmd.extend(self.fx.cmds(if r { "east" } else { "west" }, 0.7));
        let title_font = c.title_font(140.0, self.spacing, 10);
        let th = c.title_height(m, &title_font).max(110.0);
        let ty = 33 + c.font.vertical_shift;
        let index = c.index(" · ");
        if !index.is_empty() {
            cmd.extend(small(c, INTER_L, 43.0, 23.0, &self.index_color));
            cmd.extend(at(g, 250, ty - (th / 2.0) as i64 - 55, &index));
        }
        if !c.title.is_empty() {
            cmd.extend(title_font);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at(g, 233, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------- Mixed Serif

/// A serif title in a top corner, with a short first word ("The", "A") set small beside it
pub struct MixedSerif {
    c: Common,
    fx: Fx,
    small_words: Vec<String>,
    corner: String,
    index_color: String,
}

impl MixedSerif {
    pub fn new(a: &Args, env: &Env) -> Self {
        MixedSerif {
            fx: Fx::new(a),
            c: Common::new(a, env, "#F4EEDF", "flash2/Cardo-Regular.ttf", true),
            small_words: a
                .s("small_words", "the,a,an,of,and,or,in,on,at,to,for,with")
                .split(',')
                .map(|w| w.trim().to_lowercase())
                .filter(|w| !w.is_empty())
                .collect(),
            corner: a.s("corner", "right"),
            index_color: a.s("episode_text_color", "#E9E2D0"),
        }
    }
}

impl Card for MixedSerif {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let r = !self.corner.trim().eq_ignore_ascii_case("left");
        let g = if r { "northeast" } else { "northwest" };
        let mut cmd = cmds![c.base(), self.fx.cmds("north", 0.55)];
        let index = c.index("  ·  ");
        let ty = 233 + c.font.vertical_shift;
        if !index.is_empty() {
            cmd.extend(small(c, CRIMSON, 43.0, 10.0, &self.index_color));
            cmd.extend(at(g, 250, ty - 73, &index));
        }
        if !c.title.is_empty() {
            // a short first word is taken off and drawn small
            let mut title = c.title.replace('\n', " ");
            let mut lead = String::new();
            if let Some((first, rest)) = title.split_once(' ') {
                if self.small_words.contains(&first.to_lowercase()) && !rest.trim().is_empty() {
                    lead = first.to_string();
                    title = rest.trim().to_string();
                }
            }
            // the rest over two lines when it's long
            let words: Vec<&str> = title.split(' ').collect();
            let body = if title.chars().count() > 10 && words.len() > 1 {
                let half = title.chars().count() / 2;
                let mut n = 0;
                let mut split = words.len() - 1;
                for (i, w) in words.iter().enumerate() {
                    n += w.chars().count() + 1;
                    if n >= half {
                        split = (i + 1).min(words.len() - 1);
                        break;
                    }
                }
                format!("{}\n{}", words[..split].join(" "), words[split..].join(" "))
            } else {
                title.clone()
            };
            let title_font = c.title_font(210.0, 0.0, -30);
            cmd.extend(title_font.clone());
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at(g, 233, ty, &body));
            if !lead.is_empty() {
                let first_line = body.split('\n').next().unwrap_or("");
                let w = c.text_box(m, &title_font, first_line).0;
                cmd.extend(cmds![format!("-pointsize {}", f(93.0 * c.font.size)), "-kerning 0"]);
                cmd.extend(at(g, 233 + w as i64 + 27, ty + 73, &lead.to_uppercase()));
            }
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------- Typewriter

/// The title typed on a paper strip near the bottom
pub struct Typewriter {
    c: Common,
    fx: Fx,
    strip: bool,
    strip_color: String,
    index_color: String,
}

impl Typewriter {
    pub fn new(a: &Args, env: &Env) -> Self {
        Typewriter {
            fx: Fx::new(a),
            c: Common::new(a, env, "#1C1A17", "flash2/texgyrecursor-regular.otf", false),
            strip: a.b("strip", true),
            strip_color: a.s("strip_color", "#F1ECDF"),
            index_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for Typewriter {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("south", 0.6)];
        let title_font = c.title_font(120.0, 0.0, 0);
        let by = 230 + c.font.vertical_shift;
        if !c.title.is_empty() {
            let (w, h) = c.text_box(m, &title_font, &c.title);
            if self.strip {
                let (x0, x1) = (1600 - (w / 2.0) as i64 - 70, 1600 + (w / 2.0) as i64 + 70);
                let (y1, y0) = (1800 - by + 45, 1800 - by - h as i64 - 40);
                cmd.extend(cmds![
                    format!("-fill {}", hex_color(&self.strip_color)),
                    format!("-draw \"rectangle {x0},{y0} {x1},{y1}\""),
                ]);
            }
            cmd.extend(title_font);
            cmd.extend(cmds![format!("-fill {}", hex_color(if self.strip { &c.font.color } else { &self.strip_color }))]);
            cmd.extend(at("south", 0, by, &c.title));
        }
        let index = {
            let s = if c.season.is_empty() { String::new() } else { c.season.clone() };
            let e = c.episode.clone();
            match (s.is_empty(), e.is_empty()) {
                (false, false) => format!("{s} · {e}"),
                (false, true) => s,
                (true, false) => e,
                _ => String::new(),
            }
        };
        if !index.is_empty() {
            cmd.extend(small(c, "flash2/texgyrecursor-regular.otf", 77.0, 0.0, &self.index_color));
            cmd.extend(at("south", 0, 103, &index));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// -------------------------------------------------------------------------------- Field Report

/// Spaced monospaced capitals stacked on the left, with a small coded line above
pub struct FieldReport {
    c: Common,
    fx: Fx,
    tint: String,
    separator: String,
    index_color: String,
}

impl FieldReport {
    pub fn new(a: &Args, env: &Env) -> Self {
        FieldReport {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash2/AnonymousPro-Bold.ttf", true),
            tint: a.s("tint_color", "#1B2A3A"),
            separator: a.s("separator", "  /  "),
            index_color: a.s("episode_text_color", "#9FB7C9"),
        }
    }
}

impl Card for FieldReport {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), "-modulate 80,60", format!("-fill {}", hex_color(&self.tint)), "-colorize 18"];
        cmd.extend(self.fx.cmds("west", 0.8));
        let title_font = c.title_font(153.0, 23.0, 17);
        let th = c.title_height(m, &title_font).max(120.0);
        let ty = c.font.vertical_shift;
        let index = c.index(&self.separator);
        if !index.is_empty() {
            cmd.extend(small(c, "flash2/AnonymousPro-Bold.ttf", 50.0, 8.0, &self.index_color));
            cmd.extend(at("west", 217, ty - (th / 2.0) as i64 - 70, &index));
        }
        if !c.title.is_empty() {
            cmd.extend(title_font);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("west", 207, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// -------------------------------------------------------------------------------- Framed Strip

/// A thin frame along the bottom with an outlined title inside it
pub struct FramedStrip {
    c: Common,
    fx: Fx,
    frame_color: String,
    frame_fill: String,
    frame_shape: String,
    outline_title: bool,
}

impl FramedStrip {
    pub fn new(a: &Args, env: &Env) -> Self {
        FramedStrip {
            fx: Fx::new(a),
            c: Common::new(a, env, "#F2EEE6", "flash2/Anton-Regular.ttf", true),
            frame_color: a.s("frame_color", "#F2EEE6"),
            frame_fill: a.s("frame_fill", "rgba(0,0,0,0.4)"),
            frame_shape: a.s("frame_shape", "rectangle").to_lowercase(),
            outline_title: a.b("outline_title", true),
        }
    }
}

impl Card for FramedStrip {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("south", 0.7)];
        let title_font = c.title_font(160.0, 7.0, -10);
        let (w, h) = c.text_box(m, &title_font, if c.title.is_empty() { " " } else { &c.title });
        let h = h.max(120.0);
        let shift = c.font.vertical_shift;
        let bottom = 1600 - shift;
        let fw = (w + 260.0).max(1300.0).min(3000.0);
        let fh = h + 110.0;
        let (x0, x1) = (1600.0 - fw / 2.0, 1600.0 + fw / 2.0);
        let (y0, y1) = (bottom as f64 - fh, bottom as f64);
        let frame = if self.frame_shape != "rectangle" && crate::shapes::is_shape(&self.frame_shape) {
            crate::shapes::polygon(&self.frame_shape, x0, y0, fw, fh).unwrap_or_default()
        } else {
            format!("rectangle {},{} {},{}", f(x0.round()), f(y0.round()), f(x1.round()), f(y1.round()))
        };
        cmd.extend(cmds![
            format!("-fill {}", hex_color(&self.frame_fill)),
            format!("-stroke {}", hex_color(&self.frame_color)),
            "-strokewidth 6",
            format!("-draw \"{frame}\""),
            "+stroke",
        ]);
        if !c.title.is_empty() {
            cmd.extend(title_font);
            if self.outline_title {
                cmd.extend(cmds!["-fill none", format!("-stroke {}", hex_color(&c.font.color)), format!("-strokewidth {}", f(5.0 * c.font.stroke_width))]);
            } else {
                cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            }
            cmd.extend(at("center", 0, (y0 + y1) as i64 / 2 - 900 - 6, &c.title));
            cmd.push("+stroke".into());
        }
        let index = c.index(" • ");
        if !index.is_empty() {
            cmd.extend(small(c, INTER_SB, 40.0, 8.0, &self.frame_color));
            cmd.extend(at("north", 0, bottom + 40, &index));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// -------------------------------------------------------------------------------- Speed Italic

/// Bold condensed italic with a thick dark outline, centred low
pub struct SpeedItalic {
    c: Common,
    fx: Fx,
    outline_color: String,
    outline_width: f64,
}

impl SpeedItalic {
    pub fn new(a: &Args, env: &Env) -> Self {
        SpeedItalic {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash2/texgyreheroscn-bolditalic.otf", true),
            outline_color: a.s("outline_color", "#0B1D3A"),
            outline_width: a.fl("outline_width", 1.0),
        }
    }
}

impl Card for SpeedItalic {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("south", 0.5)];
        let ty = 250 + c.font.vertical_shift;
        let ow = 23.0 * self.outline_width * c.font.stroke_width;
        if !c.title.is_empty() {
            let tf = c.title_font(233.0, 0.0, -30);
            cmd.extend(tf.clone());
            cmd.extend(cmds![format!("-fill {}", hex_color(&self.outline_color)), format!("-stroke {}", hex_color(&self.outline_color)), format!("-strokewidth {}", f(ow))]);
            cmd.extend(at("south", 0, ty, &c.title));
            cmd.extend(cmds!["+stroke", format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("south", 0, ty, &c.title));
        }
        let index = c.index("  ·  ");
        if !index.is_empty() {
            cmd.extend(small(c, INTER_SB, 50.0, 8.0, &self.outline_color));
            cmd.extend(cmds![format!("-stroke {}", hex_color(&self.outline_color)), format!("-strokewidth {}", f(ow * 0.45))]);
            cmd.extend(at("south", 0, 160, &index));
            cmd.extend(cmds!["+stroke", format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("south", 0, 160, &index));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ----------------------------------------------------------------------------------- Bracketed

/// A handwritten title in square brackets over two lines, the second pushed right
pub struct Bracketed {
    c: Common,
    fx: Fx,
    brackets: bool,
    indent: i64,
    index_color: String,
}

impl Bracketed {
    pub fn new(a: &Args, env: &Env) -> Self {
        Bracketed {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash2/ComicRelief-Regular.ttf", true),
            brackets: a.b("brackets", true),
            indent: a.i("indent", 233),
            index_color: a.s("episode_text_color", "#E8E8E8"),
        }
    }
}

impl Card for Bracketed {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("west", 0.75)];
        let ty = c.font.vertical_shift;
        let index = c.index(" · ");
        if !index.is_empty() {
            cmd.extend(small(c, INTER_SB, 40.0, 8.0, &self.index_color));
            cmd.extend(at("west", 317, ty - 250, &index));
        }
        if !c.title.is_empty() {
            let t = c.title.replace('\n', " ");
            let words: Vec<&str> = t.split(' ').filter(|w| !w.is_empty()).collect();
            let (a, b) = if words.len() < 2 {
                (t.clone(), String::new())
            } else {
                let split = (words.len() + 1) / 2;
                (words[..split].join(" "), words[split..].join(" "))
            };
            let wrap = |s: &str| if self.brackets { format!("[{s}]") } else { s.to_string() };
            cmd.extend(c.title_font(183.0, 0.0, 0));
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            if b.is_empty() {
                cmd.extend(at("west", 200, ty + 40, &wrap(&a)));
            } else {
                // Line spacing pushes the two lines apart (or together) about their middle
                let gap = c.font.interline_spacing;
                cmd.extend(at("west", 200, ty - 33 - gap / 2, &wrap(&a)));
                cmd.extend(at("west", 200 + self.indent, ty + 183 + gap - gap / 2, &wrap(&b)));
            }
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------- Highlighter

/// A chunky title in a bright colour with a black outline, an underline bar and a script
/// season and episode line in the same colour
pub struct Highlighter {
    c: Common,
    fx: Fx,
    outline_color: String,
    underline: bool,
}

impl Highlighter {
    pub fn new(a: &Args, env: &Env) -> Self {
        Highlighter {
            fx: Fx::new(a),
            c: Common::new(a, env, "#F7DC2E", "flash2/ArchivoBlack-Regular.ttf", false),
            outline_color: a.s("outline_color", "#111111"),
            underline: a.b("underline", true),
        }
    }
}

impl Card for Highlighter {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("south", 0.35)];
        let ty = -250 + c.font.vertical_shift;
        let colour = hex_color(&c.font.color);
        let outline = hex_color(&self.outline_color);
        let tf = c.title_font(217.0, 0.0, -20);
        let (w, h) = c.text_box(m, &tf, if c.title.is_empty() { " " } else { &c.title });
        if !c.title.is_empty() {
            cmd.extend(tf.clone());
            cmd.extend(cmds![format!("-fill {outline}"), format!("-stroke {outline}"), format!("-strokewidth {}", f(43.0 * c.font.stroke_width))]);
            cmd.extend(at("center", 0, ty, &c.title));
            cmd.extend(cmds!["+stroke", format!("-fill {colour}")]);
            cmd.extend(at("center", 0, ty, &c.title));
            if self.underline {
                let (x0, x1) = (1600 - (w / 2.0) as i64, 1600 + (w / 2.0) as i64);
                let y = 900 + ty + (h / 2.0) as i64 + 40;
                cmd.extend(cmds![
                    format!("-fill {outline}"),
                    format!("-draw \"rectangle {},{} {},{}\"", x0 - 10, y - 10, x1 + 10, y + 37),
                    format!("-fill {colour}"),
                    format!("-draw \"rectangle {x0},{y} {x1},{}\"", y + 27),
                ]);
            }
        }
        let index = c.index(" · ");
        if !index.is_empty() {
            let iy = 900 + ty + (h / 2.0) as i64 + 210 - 900;
            cmd.extend(small(c, "flash2/texgyrechorus-mediumitalic.otf", 160.0, 0.0, &self.outline_color));
            cmd.extend(cmds![format!("-stroke {outline}"), "-strokewidth 20"]);
            cmd.extend(at("center", 0, iy, &index));
            cmd.extend(cmds!["+stroke", format!("-fill {colour}")]);
            cmd.extend(at("center", 0, iy, &index));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ------------------------------------------------------------------------------------- Stacked

/// Tall condensed capitals stacked in the middle at the bottom, with a small season line below
pub struct Stacked {
    c: Common,
    fx: Fx,
    fade: f64,
    index_color: String,
}

impl Stacked {
    pub fn new(a: &Args, env: &Env) -> Self {
        Stacked {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash2/Anton-Regular.ttf", true),
            fade: a.fl("fade", 0.85),
            index_color: a.s("episode_text_color", "#D9D9D9"),
        }
    }
}

impl Card for Stacked {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("south", self.fade)];
        let index = c.index("  •  ");
        let ty = if index.is_empty() { 120 } else { 183 } + c.font.vertical_shift;
        if !c.title.is_empty() {
            cmd.extend(c.title_font(200.0, 0.0, -10));
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("south", 0, ty, &c.title));
        }
        if !index.is_empty() {
            cmd.extend(small(c, INTER_SB, 43.0, 10.0, &self.index_color));
            cmd.extend(at("south", 0, 110, &index));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------- Distressed

/// A rough, worn title stacked in a top corner
pub struct Distressed {
    c: Common,
    fx: Fx,
    wear: i64,
    corner: String,
    index_color: String,
}

impl Distressed {
    pub fn new(a: &Args, env: &Env) -> Self {
        Distressed {
            fx: Fx::new(a),
            c: Common::new(a, env, "#C8231E", "flash2/Anton-Regular.ttf", true),
            wear: a.i("wear", 20),
            corner: a.s("corner", "right"),
            index_color: a.s("episode_text_color", "#E8C9C5"),
        }
    }
}

impl Card for Distressed {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let r = !self.corner.trim().eq_ignore_ascii_case("left");
        let g = if r { "northeast" } else { "northwest" };
        let mut cmd = cmds![c.base(), "-modulate 75,80"];
        cmd.extend(self.fx.cmds(if r { "east" } else { "west" }, 0.6));
        let ty = 183 + c.font.vertical_shift;
        let index = c.index(" · ");
        if !index.is_empty() {
            cmd.extend(small(c, INTER_SB, 40.0, 10.0, &self.index_color));
            cmd.extend(at(g, 210, ty - 50, &index));
        }
        if !c.title.is_empty() {
            let wear = self.wear.clamp(0, 60);
            // the title on its own layer, with specks taken out of it
            cmd.extend(cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none"]);
            cmd.extend(c.title_font(283.0, 0.0, -75));
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at(g, 200, ty, &c.title));
            if wear > 0 {
                cmd.extend(cmds![
                    "(",
                    "-size 1600x900",
                    "xc:",
                    format!("-seed {}", 7 + c.episode_number.rem_euclid(1000)),
                    "+noise Random",
                    "-colorspace gray",
                    format!("-threshold {}%", 100 - wear),
                    format!("-resize {TITLE_CARD_SIZE}!"),
                    "-threshold 60%",
                    "-transparent black",
                    ")",
                    "-compose DstOut",
                    "-composite",
                ]);
            }
            cmd.extend(cmds![")", "-compose Over", "-composite"]);
        }
        c.finish(m, cmd);
        Ok(())
    }
}
