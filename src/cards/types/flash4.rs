//! Flash Title Cards' styles 67–69: Red Grit, Symbol Tag and Soft Lowercase.
//!
//! Drawn at 3200×1800 like the others.
use super::flash::{hex_color, Common};
use super::flash2::{at, right, small, Fx};
use crate::cards::*;
use crate::magick::Magick;
use crate::pyfmt::f;

const BEBAS: &str = "flash3/bebas-neue-400.ttf";
const RUSSO: &str = "flash3/russo-one-400.ttf";
const RALE_L: &str = "flash3/raleway-300.ttf";
const RALE_B: &str = "flash3/raleway-800.ttf";

/// Specks and blotches taken out of the layer drawn so far (0 = none, up to 60)
fn wear(amount: i64, seed: i64) -> Cmds {
    let w = amount.clamp(0, 60);
    if w == 0 {
        return vec![];
    }
    cmds![
        "(",
        "-size 1600x900",
        "xc:",
        format!("-seed {}", 11 + seed.rem_euclid(1000)),
        "+noise Random",
        "-colorspace gray",
        format!("-threshold {}%", 100 - w),
        format!("-resize {TITLE_CARD_SIZE}!"),
        "-threshold 60%",
        "-transparent black",
        ")",
        "-compose DstOut",
        "-composite",
        "-compose Over",
    ]
}

// ------------------------------------------------------------------------------------ Red Grit

/// Big worn red capitals with a spaced SEASON ONE · EPISODE TWO line above, on a dark fade
pub struct RedGrit {
    c: Common,
    fx: Fx,
    wear: i64,
    kicker_color: String,
    spacing: f64,
    side: String,
}

impl RedGrit {
    pub fn new(a: &Args, env: &Env) -> Self {
        RedGrit {
            fx: Fx::new(a),
            c: Common::new(a, env, "#C8191B", "flash2/Anton-Regular.ttf", true),
            wear: a.i("wear", 16),
            kicker_color: a.s("episode_text_color", "#C8191B"),
            spacing: a.fl("letter_spacing", 12.0),
            side: a.s("side", "right"),
        }
    }
}

impl Card for RedGrit {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let r = right(&self.side);
        let mut cmd = cmds![c.base()];
        // the fade twice over: dark on the writing's side, the picture clear on the other
        let side = if r { "east" } else { "west" };
        cmd.extend(self.fx.cmds(side, 0.9));
        cmd.extend(self.fx.cmds(side, 0.9));
        // the middle of the block, from the card's middle
        let cx: i64 = if r { 900 } else { -900 };
        let tf = c.title_font(300.0, 0.0, -70);
        let th = c.title_height(m, &tf).max(260.0);
        let ty = 60 + c.font.vertical_shift;
        let index = c.index(" · ").to_uppercase();
        if !index.is_empty() {
            cmd.extend(small(c, BEBAS, 92.0, self.spacing, &self.kicker_color));
            cmd.extend(at("center", cx, ty - (th / 2.0) as i64 - 70, &index));
        }
        if !c.title.is_empty() {
            // the title on its own layer, worn
            cmd.extend(cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none"]);
            cmd.extend(tf);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at("center", cx, ty, &c.title));
            cmd.extend(wear(self.wear, c.episode_number));
            cmd.extend(cmds![")", "-compose Over", "-composite"]);
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------- Symbol Tag

/// "[ S02 ⚔ E13 ]" with a symbol between the numbers, over a tall condensed title with a soft
/// dark glow behind
pub struct SymbolTag {
    c: Common,
    fx: Fx,
    symbol: String,
    symbol_color: String,
    brackets: bool,
    glow: f64,
    glow_color: String,
    kicker_color: String,
    side: String,
}

impl SymbolTag {
    pub fn new(a: &Args, env: &Env) -> Self {
        SymbolTag {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", "flash3/oswald-600.ttf", true),
            symbol: a.s("symbol", "sword"),
            symbol_color: a.s("symbol_color", "white"),
            brackets: a.b("brackets", true),
            glow: a.fl("glow", 60.0),
            glow_color: a.s("glow_color", "black"),
            kicker_color: a.s("episode_text_color", "white"),
            side: a.s("side", "left"),
        }
    }
}

impl Card for SymbolTag {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let r = right(&self.side);
        let mut cmd = cmds![c.base()];
        cmd.extend(self.fx.cmds(if r { "east" } else { "west" }, 0.75));
        // the middle of the block, across the card
        let mid: f64 = if r { 2370.0 } else { 830.0 };
        let cx = (mid - 1600.0) as i64;
        let tf = c.title_font(285.0, 0.0, -10);
        let th = c.title_height(m, &tf).max(240.0);
        let ty = 70 + c.font.vertical_shift;
        let ky = ty - (th / 2.0) as i64 - 100;
        // the tag: [ S02 (symbol) E13 ]
        let kf = small(c, RUSSO, 80.0, 4.0, &self.kicker_color);
        let (open, close) = if self.brackets { ("[ ", " ]") } else { ("", "") };
        let left = format!("{open}{}", c.season);
        let right_t = format!("{}{close}", c.episode);
        let sym = !self.symbol.trim().eq_ignore_ascii_case("none") && crate::symbols::is_symbol(&self.symbol);
        let (wl, _) = c.text_box(m, &kf, &left);
        let (wr, _) = c.text_box(m, &kf, &right_t);
        let (gap, size) = (26.0, 84.0);
        let total = wl + wr + if sym { size + gap * 2.0 } else { 30.0 };
        let x0 = mid - total / 2.0;
        // the words on their own layer, drawn twice: a blurred glow, then the words
        let words = |fill: Option<&str>| -> Cmds {
            let mut w = vec![];
            if !c.season.is_empty() || !c.episode.is_empty() {
                let mut kf = kf.clone();
                if let Some(fl) = fill {
                    kf.push(format!("-fill {}", hex_color(fl)));
                }
                w.extend(kf);
                w.extend(at("west", x0 as i64, ky, &left));
                w.extend(at("west", (x0 + total - wr) as i64, ky, &right_t));
                if sym {
                    let colour = hex_color(fill.unwrap_or(&self.symbol_color));
                    w.extend(crate::symbols::draw(&self.symbol, x0 + wl + gap, 900.0 + ky as f64 - size / 2.0, size, &colour, 1.9));
                }
            }
            if !c.title.is_empty() {
                w.extend(tf.clone());
                w.push(format!("-fill {}", hex_color(fill.unwrap_or(&c.font.color))));
                w.extend(at("center", cx, ty, &c.title));
            }
            w
        };
        let glow = self.glow.clamp(0.0, 100.0);
        if glow > 0.0 {
            cmd.extend(cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none"]);
            cmd.extend(words(Some(&self.glow_color)));
            cmd.extend(cmds![
                format!("-blur 0x{}", f((glow * 0.7).max(4.0).round())),
                "-channel A",
                format!("-evaluate multiply {}", f((0.6 + glow / 100.0).min(1.6))),
                "+channel",
                ")",
                "-compose Over",
                "-composite",
            ]);
        }
        cmd.extend(words(None));
        c.finish(m, cmd);
        Ok(())
    }
}

// ------------------------------------------------------------------------------ Soft Lowercase

/// A lowercase rounded title lined up on one side, with "season one" bold and "· episode two"
/// light above it, over a warm dark fade
pub struct SoftLowercase {
    c: Common,
    fx: Fx,
    kicker_color: String,
    side: String,
}

impl SoftLowercase {
    pub fn new(a: &Args, env: &Env) -> Self {
        SoftLowercase {
            fx: Fx::new(a),
            c: Common::new(a, env, "white", RALE_B, false),
            kicker_color: a.s("episode_text_color", "white"),
            side: a.s("side", "right"),
        }
    }
}

impl Card for SoftLowercase {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let r = right(&self.side);
        let g = if r { "east" } else { "west" };
        let mut cmd = cmds![c.base()];
        cmd.extend(self.fx.cmds(g, 0.93));
        let x = 370i64;
        let tf = c.title_font(190.0, 0.0, -18);
        let th = c.title_height(m, &tf).max(170.0);
        let ty = 40 + c.font.vertical_shift;
        let ky = ty - (th / 2.0) as i64 - 60;
        // season (bold) and · episode (light), on one line, lined up with the title
        let bold = small(c, RALE_B, 62.0, 0.0, &self.kicker_color);
        let light = small(c, RALE_L, 62.0, 0.0, &self.kicker_color);
        let ep = if c.season.is_empty() || c.episode.is_empty() { c.episode.clone() } else { format!("· {}", c.episode) };
        let se = if c.episode.is_empty() { c.season.clone() } else if c.season.is_empty() { String::new() } else { format!("{} ", c.season) };
        if r {
            let (we, _) = c.text_box(m, &light, &ep);
            if !ep.is_empty() {
                cmd.extend(light.clone());
                cmd.extend(at(g, x, ky, &ep));
            }
            if !se.is_empty() {
                cmd.extend(bold.clone());
                cmd.extend(at(g, x + we as i64 + 12, ky, &se));
            }
        } else {
            let (ws, _) = c.text_box(m, &bold, &se);
            if !se.is_empty() {
                cmd.extend(bold.clone());
                cmd.extend(at(g, x, ky, &se));
            }
            if !ep.is_empty() {
                cmd.extend(light.clone());
                cmd.extend(at(g, x + ws as i64 + 12, ky, &ep));
            }
        }
        if !c.title.is_empty() {
            cmd.extend(tf);
            cmd.extend(cmds![format!("-fill {}", hex_color(&c.font.color))]);
            cmd.extend(at(g, x, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}
