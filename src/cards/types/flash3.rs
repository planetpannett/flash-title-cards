//! Flash Title Cards' styles 56–66: Ember, Spaced Stack, Paper Frame, Metallic, Accent Word,
//! Sticker, Worn Stamp, Slab Serif, Simple Bold, Circle Window and Lowercase Hand.
//!
//! Drawn at 3200×1800 like the others. Fonts are in the flash3 folder of the card assets.
use super::flash::{hex_color, Common};
use super::flash2::{at, right, small, Fx};
use crate::cards::*;
use crate::magick::{escape_chars as esc, Magick};
use crate::pyfmt::f;

const BEBAS: &str = "flash3/bebas-neue-400.ttf";
const RALE_L: &str = "flash3/raleway-300.ttf";
const RALE_B: &str = "flash3/raleway-800.ttf";
const FIRA_B: &str = "flash3/fira-sans-700.ttf";
const INTER_SB: &str = "flash2/Inter-SemiBold.otf";

/// Text in a colour gradient running down it, on its own layer: `font` and `place` (gravity
/// and -annotate) as for any text; `top`/`bottom` are where the gradient starts and ends (y)
fn gradient_text(font: Cmds, place: Cmds, top: f64, bottom: f64, c1: &str, c2: &str) -> Cmds {
    let mut c = cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none"];
    c.extend(font);
    c.push("-fill white".into());
    c.extend(place);
    c.extend(cmds![
        "(",
        format!("-size {TITLE_CARD_SIZE}"),
        "xc:",
        format!("-sparse-color Barycentric \"0,{} {} 0,{} {}\"", f(top.round()), hex_color(c1), f(bottom.round()), hex_color(c2)),
        ")",
        "-compose SrcIn",
        "-composite",
        ")",
        "-compose Over",
        "-composite",
    ]);
    c
}

/// A small shape drawn as an icon in a box (x, y = top left)
fn icon(name: &str, x: f64, y: f64, size: f64, colour: &str, outline: bool) -> Cmds {
    let n = name.trim().to_lowercase();
    if n.is_empty() || n == "none" {
        return vec![];
    }
    if !crate::shapes::is_shape(&n) && crate::symbols::is_symbol(&n) {
        return crate::symbols::draw(&n, x, y, size, &hex_color(colour), 2.0);
    }
    let Some(poly) = crate::shapes::polygon(&n, x, y, size, size) else { return vec![] };
    if outline {
        cmds!["-fill none", format!("-stroke {}", hex_color(colour)), format!("-strokewidth {}", f((size / 12.0).max(3.0).round())), format!("-draw \"{poly}\""), "+stroke"]
    } else {
        cmds![format!("-fill {}", hex_color(colour)), "+stroke", format!("-draw \"{poly}\"")]
    }
}

/// Split the last word off ("EPISODE SIX" → "EPISODE ", "SIX")
fn last_word(s: &str) -> (String, String) {
    match s.trim_end().rsplit_once(' ') {
        Some((a, b)) => (format!("{a} "), b.to_string()),
        None => (String::new(), s.to_string()),
    }
}

/// Season and episode joined, or whichever there is
fn join(season: &str, episode: &str, sep: &str) -> String {
    match (season.is_empty(), episode.is_empty()) {
        (false, false) => format!("{season}{sep}{episode}"),
        (false, true) => season.to_string(),
        (true, false) => episode.to_string(),
        _ => String::new(),
    }
}

// --------------------------------------------------------------------------------------- Ember

/// Season and episode in two weights with an icon between, and a gradient-filled title
pub struct Ember {
    c: Common,
    fx: Fx,
    top: String,
    bottom: String,
    icon: String,
    icon_color: String,
    season_color: String,
}

impl Ember {
    pub fn new(a: &Args, env: &Env) -> Self {
        Ember {
            fx: Fx::new(a),
            c: Common::new(a, env, "#FF8A3A", "flash3/russo-one-400.ttf", true),
            top: a.s("gradient_top", "#FF8A3A"),
            bottom: a.s("gradient_bottom", "#B01408"),
            icon: a.s("icon", "flame"),
            icon_color: a.s("icon_color", "#F26B22"),
            season_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for Ember {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("west", 0.85)];
        let x = 450.0;
        let tf = c.title_font(330.0, 0.0, -40);
        let th = c.title_height(m, &tf).max(250.0);
        let ty = 250.0 + c.font.vertical_shift as f64;
        let ky = ty - th / 2.0 - 110.0;
        // season (thin), icon, episode (bold)
        let mut kx = x;
        if !c.season.is_empty() {
            let sf = small(c, BEBAS, 103.0, 5.0, &self.season_color);
            let w = c.text_box(m, &sf, &c.season).0;
            cmd.extend(sf);
            cmd.extend(at("west", kx as i64, ky as i64, &c.season));
            kx += w + 40.0;
            if !c.episode.is_empty() {
                cmd.extend(icon(&self.icon, kx, 900.0 + ky - 40.0, 72.0, &self.icon_color, false));
                kx += if self.icon.trim().eq_ignore_ascii_case("none") { 10.0 } else { 112.0 };
            }
        }
        if !c.episode.is_empty() {
            let ef = cmds![format!("-font \"{}\"", c.font.file), format!("-pointsize {}", f(97.0 * c.font.size)), "-kerning 2", "-interline-spacing 0", format!("-fill {}", hex_color(&self.season_color))];
            cmd.extend(ef);
            cmd.extend(at("west", kx as i64, ky as i64, &c.episode));
        }
        if !c.title.is_empty() {
            let top = 900.0 + ty - th / 2.0;
            cmd.extend(gradient_text(tf, at("west", x as i64, ty as i64, &c.title), top, top + th, &self.top, &self.bottom));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// -------------------------------------------------------------------------------- Spaced Stack

/// A small spaced line over the episode in thin, very widely spaced capitals on two lines
pub struct SpacedStack {
    c: Common,
    fx: Fx,
    top_text: Option<String>,
    spacing: f64,
    dim: i64,
    show_title: bool,
    small_color: String,
}

impl SpacedStack {
    pub fn new(a: &Args, env: &Env) -> Self {
        SpacedStack {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash3/jost-300.ttf", true),
            top_text: a.opt_s("top_text"),
            spacing: a.fl("letter_spacing", 60.0),
            dim: a.i("dim", 30),
            show_title: a.b("show_title", true),
            small_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for SpacedStack {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let dim = self.dim.clamp(0, 90);
        let mut cmd = cmds![c.base()];
        if dim > 0 {
            cmd.push(format!("-modulate {},{}", 100 - dim, 100 - dim / 2));
        }
        cmd.extend(self.fx.cmds("west", 0.8));
        let cx = -700i64; // the middle of the block, from the card's middle
        let shift = c.font.vertical_shift;
        // the big lines: the episode ("EPISODE / ONE"), or the title
        let big = if !c.episode.is_empty() { c.episode.replace(' ', "\n") } else { c.title.clone() };
        let top = match &self.top_text {
            Some(t) => esc(&t.to_uppercase()),
            None if !c.episode.is_empty() => c.season.clone(),
            None => String::new(),
        };
        if !top.is_empty() {
            cmd.extend(small(c, "flash3/jost-400.ttf", 67.0, 20.0, &self.small_color));
            cmd.extend(at("north", cx, 583 - shift, &top));
        }
        if !big.is_empty() {
            cmd.extend(c.title_font(217.0, self.spacing, 30));
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("north", cx, 700 - shift, &big));
        }
        if self.show_title && !c.episode.is_empty() && !c.title.is_empty() {
            // the title under it, in the same thin spaced capitals (two lines when it's long)
            let one = c.title.replace('\n', " ").to_uppercase();
            let t = if one.chars().count() > 24 { crate::title::evenly_split(&one) } else { one };
            cmd.extend(small(c, "flash3/jost-300.ttf", 84.0, 18.0, &self.small_color));
            cmd.extend(cmds!["-interline-spacing 20"]);
            cmd.extend(at("north", cx, 1400 - shift, &t));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------- Paper Frame

/// The picture set into a sheet of paper with a thin border and a shadow
pub struct PaperFrame {
    c: Common,
    fx: Fx,
    paper: String,
    texture: f64,
    border: String,
    shadow: f64,
    inset: i64,
    index_color: String,
}

impl PaperFrame {
    pub fn new(a: &Args, env: &Env) -> Self {
        PaperFrame {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", BEBAS, true),
            paper: a.s("paper_color", "#EFEBE4"),
            texture: a.fl("texture", 0.35),
            border: a.s("border_color", "#111111"),
            shadow: a.fl("shadow", 60.0),
            inset: a.i("inset", 160),
            index_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for PaperFrame {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let inset = self.inset.clamp(40, 500);
        let (w, h) = (3200 - 2 * inset, 1800 - 2 * inset * 9 / 16 - 2 * 40);
        let mut cmd = cmds![
            c.base(),
            "(",
            format!("-size {TITLE_CARD_SIZE}"),
            format!("xc:{}", hex_color(&self.paper)),
            format!("-attenuate {}", f(self.texture.clamp(0.0, 2.0))),
            "+noise Multiplicative",
            ")",
            "(",
            "-clone 0",
            format!("-resize {w}x{h}^"),
            "-gravity center",
            format!("-extent {w}x{h}"),
            format!("-bordercolor {}", hex_color(&self.border)),
            "-border 5",
        ];
        if self.shadow > 0.0 {
            cmd.extend(cmds![
                "(",
                "+clone",
                "-background black",
                format!("-shadow {}x24+0+16", f(self.shadow.clamp(0.0, 100.0))),
                ")",
                "+swap",
                "-background none",
                "-layers merge",
                "+repage",
            ]);
        }
        cmd.extend(cmds![")", "-delete 0", "-gravity center", "-geometry +0+0", "-compose Over", "-composite"]);
        cmd.extend(self.fx.cmds("west", 0.55));
        let shift = c.font.vertical_shift;
        let index = join(&c.season, &c.episode, " · ");
        if !index.is_empty() {
            let (a, b) = last_word(&index);
            let lf = small(c, RALE_L, 77.0, 7.0, &self.index_color);
            let wa = if a.is_empty() { 0.0 } else { c.text_box(m, &lf, &a).0 };
            cmd.extend(lf);
            cmd.extend(at("west", inset + 123, -167 + shift, &a));
            cmd.extend(small(c, RALE_B, 77.0, 7.0, &self.index_color));
            cmd.extend(at("west", inset + 123 + wa as i64 + 10, -167 + shift, &b));
        }
        if !c.title.is_empty() {
            cmd.extend(c.title_font(383.0, 2.0, -60));
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("west", inset + 107, 100 + shift, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ------------------------------------------------------------------------------------ Metallic

/// A silver serif title over a black fade, with a ring between the season and episode
pub struct Metallic {
    c: Common,
    fx: Fx,
    top: String,
    bottom: String,
    icon: String,
    index_color: String,
}

impl Metallic {
    pub fn new(a: &Args, env: &Env) -> Self {
        Metallic {
            fx: Fx::new(a),
            c: Common::new(a, env, "#FFFFFF", "flash3/cinzel-700.ttf", true),
            top: a.s("metal_top", "#FFFFFF"),
            bottom: a.s("metal_bottom", "#8A9097"),
            icon: a.s("icon", "circle"),
            index_color: a.s("episode_text_color", "#EDEAE3"),
        }
    }
}

impl Card for Metallic {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), "-modulate 80"];
        cmd.extend(self.fx.cmds("west", 0.95));
        let tf = c.title_font(250.0, 0.0, -30);
        let th = c.title_height(m, &tf).max(180.0);
        let ty = 67.0 + c.font.vertical_shift as f64;
        let ky = ty - th / 2.0 - 90.0;
        let x = 333.0;
        let mut kx = x;
        if !c.season.is_empty() {
            let sf = small(c, "flash3/cinzel-600.ttf", 63.0, 3.0, &self.index_color);
            let w = c.text_box(m, &sf, &c.season).0;
            cmd.extend(sf);
            cmd.extend(at("west", kx as i64, ky as i64, &c.season));
            kx += w + 40.0;
            if !c.episode.is_empty() {
                cmd.extend(icon(&self.icon, kx, 900.0 + ky - 22.0, 44.0, &self.index_color, true));
                kx += if self.icon.trim().eq_ignore_ascii_case("none") { 10.0 } else { 84.0 };
            }
        }
        if !c.episode.is_empty() {
            cmd.extend(small(c, "flash3/cinzel-600.ttf", 63.0, 3.0, &self.index_color));
            cmd.extend(at("west", kx as i64, ky as i64, &c.episode));
        }
        if !c.title.is_empty() {
            let top = 900.0 + ty - th / 2.0;
            cmd.extend(gradient_text(tf, at("west", x as i64 - 33, ty as i64, &c.title), top, top + th, &self.top, &self.bottom));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------- Accent Word

/// EPISODE ONE with the number word in an accent colour, a thin title, the picture tinted
pub struct AccentWord {
    c: Common,
    fx: Fx,
    accent: String,
    tint: String,
    tint_amount: i64,
    index_color: String,
}

impl AccentWord {
    pub fn new(a: &Args, env: &Env) -> Self {
        AccentWord {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash3/montserrat-300.ttf", true),
            accent: a.s("accent_color", "#5B7BFF"),
            tint: a.s("tint_color", "#2A0B12"),
            tint_amount: a.i("tint_strength", 28),
            index_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for AccentWord {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base()];
        if self.tint_amount > 0 {
            cmd.extend(cmds![format!("-fill {}", hex_color(&self.tint)), format!("-colorize {}", self.tint_amount.clamp(0, 100))]);
        }
        cmd.extend(self.fx.cmds("west", 0.6));
        let tf = c.title_font(283.0, 0.0, -15);
        let th = c.title_height(m, &tf).max(200.0);
        let ty = 67 + c.font.vertical_shift;
        let index = if !c.episode.is_empty() { c.episode.clone() } else { c.season.clone() };
        if !index.is_empty() {
            let (a, b) = last_word(&index);
            let lf = small(c, "flash3/montserrat-400.ttf", 97.0, 0.0, &self.index_color);
            let wa = if a.is_empty() { 0.0 } else { c.text_box(m, &lf, &a).0 };
            let iy = ty - (th / 2.0) as i64 - 90;
            cmd.extend(lf);
            cmd.extend(at("west", 250, iy, &a));
            cmd.extend(small(c, "flash3/montserrat-400.ttf", 97.0, 0.0, &self.accent));
            cmd.extend(at("west", 250 + wa as i64 + 14, iy, &b));
        }
        if !c.title.is_empty() {
            cmd.extend(tf);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("west", 200, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ------------------------------------------------------------------------------------- Sticker

/// A heavy title in dark letters with a thick white sticker outline and a drop shadow
pub struct Sticker {
    c: Common,
    fx: Fx,
    outline: String,
    outline_width: f64,
    shadow: f64,
    shadow_color: String,
    dim: i64,
    index_color: String,
}

impl Sticker {
    pub fn new(a: &Args, env: &Env) -> Self {
        Sticker {
            fx: Fx::new(a),
            c: Common::new(a, env, "#1D1D1F", "flash3/bowlby-one-400.ttf", true),
            outline: a.s("sticker_color", "white"),
            outline_width: a.fl("outline_width", 73.0),
            shadow: a.fl("shadow", 75.0),
            shadow_color: a.s("shadow_color", "black"),
            dim: a.i("dim", 25),
            index_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for Sticker {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base()];
        if self.dim > 0 {
            cmd.push(format!("-modulate {}", 100 - self.dim.clamp(0, 90)));
        }
        cmd.extend(self.fx.cmds("west", 0.0));
        let tf = c.title_font(283.0, 0.0, -15);
        let th = c.title_height(m, &tf).max(200.0);
        let ty = -67 + c.font.vertical_shift;
        let ow = self.outline_width.clamp(0.0, 200.0);
        if !c.title.is_empty() {
            if self.shadow > 0.0 {
                cmd.extend(cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none"]);
                cmd.extend(tf.clone());
                cmd.extend(cmds![format!("-fill {}", hex_color(&self.shadow_color)), format!("-stroke {}", hex_color(&self.shadow_color)), format!("-strokewidth {}", f(ow + 10.0))]);
                cmd.extend(at("west", 250, ty, &c.title));
                cmd.extend(cmds![
                    "+stroke",
                    "-blur 0x23",
                    "-channel A",
                    format!("-evaluate multiply {}", f((self.shadow / 100.0).clamp(0.0, 1.0))),
                    "+channel",
                    ")",
                    "-gravity northwest",
                    "-geometry +20+30",
                    "-compose Over",
                    "-composite",
                ]);
            }
            cmd.extend(tf.clone());
            if ow > 0.0 {
                cmd.extend(cmds![format!("-fill {}", hex_color(&self.outline)), format!("-stroke {}", hex_color(&self.outline)), format!("-strokewidth {}", f(ow))]);
                cmd.extend(at("west", 250, ty, &c.title));
                cmd.push("+stroke".into());
            }
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("west", 250, ty, &c.title));
        }
        let index = c.index("  ·  ");
        if !index.is_empty() {
            let iy = ty - (th / 2.0) as i64 - 110;
            cmd.extend(small(c, INTER_SB, 63.0, 6.0, &self.index_color));
            cmd.extend(cmds![format!("-stroke {}", hex_color(&self.shadow_color)), "-strokewidth 8"]);
            cmd.extend(at("west", 270, iy, &index));
            cmd.extend(cmds!["+stroke"]);
            cmd.extend(at("west", 270, iy, &index));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------- Worn Stamp

/// A rough stamped title with the season line above (its last word bold)
pub struct WornStamp {
    c: Common,
    fx: Fx,
    dim: i64,
    index_color: String,
}

impl WornStamp {
    pub fn new(a: &Args, env: &Env) -> Self {
        WornStamp {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash3/rubik-dirt-400.ttf", true),
            dim: a.i("dim", 35),
            index_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for WornStamp {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base()];
        if self.dim > 0 {
            cmd.push(format!("-modulate {},{}", 100 - self.dim.clamp(0, 90), 100 - self.dim.clamp(0, 90) / 2 * 2 / 3));
        }
        cmd.extend(self.fx.cmds("west", 0.8));
        let tf = c.title_font(283.0, 0.0, -20);
        let th = c.title_height(m, &tf).max(200.0);
        let ty = 83 + c.font.vertical_shift;
        let index = join(&c.season, &c.episode, " · ");
        if !index.is_empty() {
            let (a, b) = last_word(&index);
            let lf = small(c, RALE_L, 90.0, 10.0, &self.index_color);
            let wa = if a.is_empty() { 0.0 } else { c.text_box(m, &lf, &a).0 };
            let iy = ty - (th / 2.0) as i64 - 90;
            cmd.extend(lf);
            cmd.extend(at("west", 283, iy, &a));
            cmd.extend(small(c, RALE_B, 90.0, 10.0, &self.index_color));
            cmd.extend(at("west", 283 + wa as i64 + 10, iy, &b));
        }
        if !c.title.is_empty() {
            cmd.extend(tf);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("west", 267, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------- Slab Serif

/// A heavy slab-serif title over two lines with a spaced slab season line above
pub struct SlabSerif {
    c: Common,
    fx: Fx,
    spacing: f64,
    index_color: String,
}

impl SlabSerif {
    pub fn new(a: &Args, env: &Env) -> Self {
        SlabSerif {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash3/alfa-slab-one-400.ttf", true),
            spacing: a.fl("letter_spacing", 17.0),
            index_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for SlabSerif {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("west", 0.75)];
        let cx = -867i64;
        let shift = c.font.vertical_shift;
        let index = c.index(" · ");
        if !index.is_empty() {
            cmd.extend(small(c, "flash3/alfa-slab-one-400.ttf", 73.0, self.spacing, &self.index_color));
            cmd.extend(at("north", cx, 633 - shift, &index));
        }
        if !c.title.is_empty() {
            cmd.extend(c.title_font(250.0, 0.0, -33));
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("north", cx, 750 - shift, &c.title));
        }
        let _ = m;
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------- Simple Bold

/// S02 • E02 over a bold title on the left
pub struct SimpleBold {
    c: Common,
    fx: Fx,
    index_color: String,
}

impl SimpleBold {
    pub fn new(a: &Args, env: &Env) -> Self {
        SimpleBold {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash3/fira-sans-800.ttf", true),
            index_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for SimpleBold {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), self.fx.cmds("west", 0.7)];
        let tf = c.title_font(233.0, 0.0, -20);
        let th = c.title_height(m, &tf).max(170.0);
        let ty = 33 + c.font.vertical_shift;
        let index = c.index(" • ");
        if !index.is_empty() {
            cmd.extend(small(c, FIRA_B, 103.0, 0.0, &self.index_color));
            cmd.extend(at("west", 150, ty - (th / 2.0) as i64 - 85, &index));
        }
        if !c.title.is_empty() {
            cmd.extend(tf);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("west", 133, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ------------------------------------------------------------------------------- Circle Window

/// The picture washed out as a light background, with the episode in a circle beside the title
pub struct CircleWindow {
    c: Common,
    wash: String,
    wash_amount: i64,
    blur: i64,
    circle_size: i64,
    side: String,
    index_color: String,
}

impl CircleWindow {
    pub fn new(a: &Args, env: &Env) -> Self {
        CircleWindow {
            c: Common::new(a, env, "#111111", "flash3/luckiest-guy-400.ttf", true),
            wash: a.s("wash_color", "white"),
            wash_amount: a.i("wash", 88),
            blur: a.i("background_blur", 20),
            circle_size: a.i("circle_size", 1200),
            side: a.s("side", "right"),
            index_color: a.s("episode_text_color", "#111111"),
        }
    }
}

impl Card for CircleWindow {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let d = self.circle_size.clamp(400, 1700);
        let r = d / 2;
        let circle_right = right(&self.side) || !self.side.trim().eq_ignore_ascii_case("left");
        let cx = if circle_right { 3200 - 200 - d } else { 200 };
        let cy = (1800 - d) / 2;
        let mut cmd = cmds![
            c.base(),
            "(",
            "-clone 0",
            format!("-resize {d}x{d}^"),
            "-gravity center",
            format!("-extent {d}x{d}"),
            "(",
            format!("-size {d}x{d}"),
            "xc:black",
            "-fill white",
            format!("-draw \"circle {r},{r} {r},0\""),
            ")",
            "-alpha off",
            "-compose CopyOpacity",
            "-composite",
            ")",
            "(",
            "-clone 0",
        ];
        if self.blur > 0 {
            cmd.push(format!("-blur 0x{}", self.blur.clamp(0, 80)));
        }
        cmd.extend(cmds![
            format!("-fill {}", hex_color(&self.wash)),
            format!("-colorize {}", self.wash_amount.clamp(0, 100)),
            ")",
            "-delete 0",
            "+swap",
            "-gravity northwest",
            format!("-geometry +{cx}+{cy}"),
            "-compose Over",
            "-composite",
        ]);
        let tx = if circle_right { 400 } else { 200 + d + 200 };
        let shift = c.font.vertical_shift;
        let index = c.index(" · ");
        if !index.is_empty() {
            cmd.extend(small(c, FIRA_B, 67.0, 2.0, &self.index_color));
            cmd.extend(at("northwest", tx, 600 - shift, &index));
        }
        if !c.title.is_empty() {
            cmd.extend(c.title_font(200.0, 0.0, -17));
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("northwest", tx - 7, 700 - shift, &c.title));
        }
        let _ = m;
        c.finish(m, cmd);
        Ok(())
    }
}

// ------------------------------------------------------------------------------ Lowercase Hand

/// Everything in lowercase handwriting: a small season • episode line over the title
pub struct LowercaseHand {
    c: Common,
    fx: Fx,
    index_color: String,
    corner: String,
}

impl LowercaseHand {
    pub fn new(a: &Args, env: &Env) -> Self {
        LowercaseHand {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash3/patrick-hand-400.ttf", false),
            index_color: a.s("episode_text_color", "white"),
            corner: a.s("corner", "right"),
        }
    }
}

impl Card for LowercaseHand {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let r = !self.corner.trim().eq_ignore_ascii_case("left");
        let g = if r { "northeast" } else { "northwest" };
        let mut cmd = cmds![c.base(), self.fx.cmds(if r { "east" } else { "west" }, 0.35)];
        let shift = c.font.vertical_shift;
        let index = c.index("  •  ").to_lowercase();
        if !index.is_empty() {
            cmd.extend(small(c, "flash3/patrick-hand-400.ttf", 103.0, 3.0, &self.index_color));
            cmd.extend(at(g, 317, 700 - shift, &index));
        }
        if !c.title.is_empty() {
            cmd.extend(c.title_font(283.0, 0.0, -20));
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at(g, 283, 817 - shift, &c.title.to_lowercase()));
        }
        let _ = m;
        c.finish(m, cmd);
        Ok(())
    }
}
