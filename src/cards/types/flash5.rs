//! Flash Title Cards' styles 70–72: Sticker Cut, Film Still and Bold Fade.
//!
//! The episode's characters are cut out (see crate::cutout: the app does that before the card
//! is drawn and passes the mask in as ftc_cutout_mask), given a thick outline and a soft
//! shadow, over the rest of the picture blurred and darkened, with a heavy title beside them.
//! Every part can be switched off: outline, shadow, darken, blur, title shadow.
//! Drawn at 3200×1800 like the others.
use super::flash::{hex_color, Common};
use super::flash2::{at, small};
use crate::cards::*;
use crate::magick::Magick;
use crate::pyfmt::f;

const ARCHIVO: &str = "flash2/ArchivoBlack-Regular.ttf";
const INTER: &str = "flash2/Inter-SemiBold.otf";

pub struct StickerCut {
    c: Common,
    mask: Option<String>,
    /// the character's outside shape (holes filled): the outline and shadow go round this
    outer: Option<String>,
    /// which side the title goes: "left", "right", "middle", or "spot" (the clear spot found)
    side: String,
    /// the clear spot found away from the characters (offset from the middle), and the size the
    /// title is drawn at to fit there
    spot: Option<(i64, i64)>,
    spot_scale: f64,
    /// the characters' boxes, the part of the card the title may go in, and the places ticked:
    /// with these the clear spot is found again here, with the title measured as drawn
    boxes: Vec<(f32, f32, f32, f32)>,
    range: (f32, f32),
    places: String,
    outline: f64,
    outline_color: String,
    shadow: f64,
    shadow_color: String,
    darken: f64,
    darken_color: String,
    blur: f64,
    text_shadow: f64,
    kicker: bool,
    kicker_color: String,
}

impl StickerCut {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mask = a.opt_s("ftc_cutout_mask").filter(|m| !m.trim().is_empty() && std::path::Path::new(m).exists());
        // Side: Auto (the side away from the characters, worked out from the cut-out) or set
        let chosen = a.s("side", "auto").to_lowercase();
        // with characters cut out, the title always goes in the clear spot found (within the side
        // asked for); without, on the side asked for
        let side = match chosen.as_str() {
            _ if mask.is_some() => "spot".into(),
            "left" | "right" | "middle" => chosen,
            _ => "middle".into(),
        };
        StickerCut {
            c: Common::new(a, env, "white", ARCHIVO, true),
            spot: match (a.opt_s("ftc_cutout_x").and_then(|v| v.parse().ok()), a.opt_s("ftc_cutout_y").and_then(|v| v.parse().ok())) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            },
            spot_scale: a.fl("ftc_cutout_scale", 1.0).clamp(0.4, 1.0),
            boxes: a
                .opt_s("ftc_cutout_boxes")
                .unwrap_or_default()
                .split(';')
                .filter_map(|b| {
                    let v: Vec<f32> = b.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                    (v.len() == 4).then(|| (v[0], v[1], v[2], v[3]))
                })
                .collect(),
            range: a
                .opt_s("ftc_cutout_range")
                .and_then(|r| {
                    let (x, y) = r.split_once(',')?;
                    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
                })
                .unwrap_or((0.0, 1.0)),
            places: a.opt_s("ftc_cutout_places").unwrap_or_default(),
            outer: a.opt_s("ftc_cutout_outer").filter(|m| !m.trim().is_empty() && std::path::Path::new(m).exists()),
            mask,
            side,
            outline: a.fl("outline", 28.0).clamp(0.0, 100.0),
            outline_color: a.s("outline_color", "white"),
            shadow: a.fl("shadow", 0.75).clamp(0.0, 1.0),
            shadow_color: a.s("shadow_color", "black"),
            darken: a.fl("darken", 0.6).clamp(0.0, 1.0),
            darken_color: a.s("darken_color", "#10131A"),
            blur: a.fl("background_blur", 0.3).clamp(0.0, 1.0),
            text_shadow: a.fl("text_shadow", 0.6).clamp(0.0, 1.0),
            kicker: a.b("season_episode_text", false),
            kicker_color: a.s("episode_text_color", "white"),
        }
    }

    /// The cut-out mask filling the card the same way the picture does
    fn mask(&self, path: &str, name: &str) -> Cmds {
        cmds![
            "(",
            q(std::path::Path::new(path)),
            "-colorspace gray",
            "-background black",
            "-gravity center",
            format!("-resize \"{TITLE_CARD_SIZE}^\""),
            format!("-extent \"{TITLE_CARD_SIZE}\""),
            "-alpha off",
            format!("-write mpr:{name}"),
            "+delete",
            ")",
        ]
    }

    /// The mask grown by `px` (worked at a quarter of the size, so big outlines stay quick),
    /// with a crisp edge
    fn grown(px: f64) -> Cmds {
        if px < 1.0 {
            return cmds!["mpr:outer"];
        }
        let r = (px / 4.0).max(1.0).round() as i64;
        cmds![
            "(",
            "mpr:outer",
            "-resize 25%",
            "-threshold 50%",
            format!("-morphology Dilate Disk:{r}"),
            format!("-resize \"{TITLE_CARD_SIZE}!\""),
            "-blur 0x3",
            "-level 40%,60%",
            ")",
        ]
    }
}

impl Card for StickerCut {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base(), "-write mpr:pic"];
        // the background: blurred and darkened
        // (big blurs are done at a quarter of the size: the same look, many times quicker)
        if self.blur > 0.0 {
            cmd.extend(cmds!["-resize 25%", format!("-blur 0x{}", f((self.blur * 10.0).max(0.5))), format!("-resize \"{TITLE_CARD_SIZE}!\"")]);
        }
        if self.darken > 0.0 {
            cmd.extend(cmds![format!("-fill {}", hex_color(&self.darken_color)), format!("-colorize {}%", f((self.darken * 100.0).round()))]);
        }
        if let Some(mask) = &self.mask {
            cmd.extend(self.mask(mask, "mask"));
            cmd.extend(self.mask(self.outer.as_deref().unwrap_or(mask), "outer"));
            let solid = |color: &str, alpha: Cmds| -> Cmds {
                let mut v = cmds!["(", format!("-size {TITLE_CARD_SIZE}"), format!("xc:{}", hex_color(color))];
                v.extend(alpha);
                v.extend(cmds!["-alpha off", "-compose CopyOpacity", "-composite", ")"]);
                v
            };
            // the character grown by the outline, worked out once for the shadow and outline
            let grown = if self.outline >= 1.0 && (self.shadow > 0.0 || self.outline > 0.0) {
                let mut g = Self::grown(self.outline);
                g.pop();
                cmd.extend(g);
                cmd.extend(cmds!["-write mpr:grown", "+delete", ")"]);
                cmds!["mpr:grown"]
            } else {
                Self::grown(self.outline)
            };
            // soft shadow under the character (and its outline)
            if self.shadow > 0.0 {
                // (blurred on its own: the colour under it needs no blurring)
                let mut a = cmds!["("];
                a.extend(grown.clone());
                a.extend(cmds!["-resize 25%", "-blur 0x9", format!("-resize \"{TITLE_CARD_SIZE}!\""), format!("-evaluate multiply {}", f(self.shadow)), ")"]);
                cmd.extend(solid(&self.shadow_color, a));
                cmd.extend(cmds!["-geometry +14+24", "-compose Over", "-composite"]);
            }
            // the outline: the character grown, in the outline colour
            if self.outline > 0.0 {
                cmd.extend(solid(&self.outline_color, grown.clone()));
                cmd.extend(cmds!["-geometry +0+0", "-compose Over", "-composite"]);
            }
            // the character itself, as it is in the picture
            cmd.extend(cmds!["(", "mpr:pic", "mpr:mask", "-alpha off", "-compose CopyOpacity", "-composite", ")", "-geometry +0+0", "-compose Over", "-composite"]);
        }
        // the title, in the clear half (or the middle)
        let (x, sy) = match self.side.as_str() {
            "left" => (-800, 0),
            "right" => (800, 0),
            "spot" => self.spot.unwrap_or((0, 0)),
            _ => (0, 0),
        };
        let (mut x, mut sy, mut k) = (x, sy, if self.side == "spot" { self.spot_scale } else { 1.0 });
        // the clear spot found again with the title measured as it will be drawn (season and
        // episode line included), rather than the rough guess made before drawing
        if let (Some(mask), "spot", false) = (&self.mask, self.side.as_str(), self.boxes.is_empty() || c.title.is_empty()) {
            let allowed = if self.places.is_empty() { Vec::new() } else { crate::clearspot::places(&self.places) };
            let mut best: Option<(i64, i64, f32, f64)> = None;
            // one size on every card (a title made smaller to squeeze into a gap looked
            // different from card to card): only where it goes changes
            for scale in [1.0f64] {
                let tf = c.title_font(290.0 * scale, 1.0, (-58.0 * scale) as i64);
                let (tw, th) = c.text_box(m, &tf, &c.title);
                let extra = if self.kicker && !c.index(" · ").is_empty() { 140.0 } else { 0.0 };
                // a little room round the letters for their shadow
                let (w, h) = (((tw + 90.0) / 3200.0) as f32, ((th + extra + 80.0) / 1800.0) as f32);
                let found = crate::cutout::clear_spot(std::path::Path::new(self.outer.as_deref().unwrap_or(mask)), &self.boxes, w, h, self.range.0, self.range.1, &allowed);
                if std::env::var("FTC_DEBUG_SPOT").is_ok() {
                    eprintln!("spot scale {scale} box {w:.3}x{h:.3} tw {tw} th {th} places {:?} -> {found:?}", allowed);
                }
                if let Some((sx, sy2, cov)) = found {
                    // the kicker sits above the title: the title's own middle is a little lower
                    let sy2 = sy2 + (extra / 2.0) as i64;
                    if best.map(|b| cov < b.2).unwrap_or(true) {
                        best = Some((sx, sy2, cov, scale));
                    }
                    if cov < 0.02 {
                        break;
                    }
                }
            }
            if let Some((bx, by, _, scale)) = best {
                (x, sy, k) = (bx, by, scale);
            }
        }
        let tf = c.title_font(290.0 * k, 1.0, (-58.0 * k) as i64);
        // the whole title stays on the card, clear of its edges, however big it's drawn
        let (tw, th0) = c.text_box(m, &tf, &c.title);
        let (hx, hy) = ((1600.0 - tw / 2.0 - 110.0).max(0.0) as i64, (900.0 - th0 / 2.0 - 90.0).max(0.0) as i64);
        let x = x.clamp(-hx, hx);
        let ty = (sy + c.font.vertical_shift).clamp(-hy, hy);
        let index = c.index(" · ");
        if self.kicker && !index.is_empty() {
            let th = c.title_height(m, &tf).max(170.0);
            let k = small(c, INTER, 64.0, 4.0, &self.kicker_color);
            cmd.extend(k);
            cmd.extend(at("center", x, ty - (th / 2.0) as i64 - 70, &index));
        }
        if !c.title.is_empty() {
            if self.text_shadow > 0.0 {
                cmd.extend(cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none"]);
                cmd.extend(tf.clone());
                cmd.push("-fill black".into());
                cmd.extend(at("center", x + 6, ty + 12, &c.title));
                cmd.extend(cmds!["-resize 25%", "-blur 0x4.5", format!("-resize \"{TITLE_CARD_SIZE}!\""), "-channel A", format!("-evaluate multiply {}", f(self.text_shadow * 1.4)), "+channel", ")", "-gravity northwest", "-compose Over", "-composite"]);
            }
            cmd.extend(tf);
            cmd.push(format!("-fill {}", hex_color(&c.font.color)));
            cmd.extend(at("center", x, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// -------------------------------------------------------------------------------- Film Still

const MONT_900: &str = "flash5/montserrat-900.ttf";
const MONT_300: &str = "flash3/montserrat-300.ttf";

/// The picture inset in an old cream paper frame, warm and grainy like a film still, with
/// a big cream title and "SEASON ONE · EPISODE EIGHT" (light, then bold) above it
pub struct FilmStill {
    c: Common,
    fx: super::flash2::Fx,
    side: String,
    paper: i64,
    paper_color: String,
    tone: f64,
    tone_color: String,
    grain: f64,
    kicker_color: String,
}

impl FilmStill {
    pub fn new(a: &Args, env: &Env) -> Self {
        FilmStill {
            fx: super::flash2::Fx::new(a),
            c: Common::new(a, env, "#EFE6D6", MONT_900, true),
            side: a.s("side", "right").to_lowercase(),
            paper: a.i("paper_border", 72).clamp(0, 300),
            paper_color: a.s("paper_border_color", "#EEE6D3"),
            tone: a.fl("warm_tint", 0.3).clamp(0.0, 1.0),
            tone_color: a.s("warm_tint_color", "#6B4A2B"),
            grain: a.fl("grain", 0.3).clamp(0.0, 1.0),
            kicker_color: a.s("episode_text_color", "#EFE6D6"),
        }
    }
}

impl Card for FilmStill {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let right = self.side != "left";
        let g = if right { "east" } else { "west" };
        let mut pic = cmds![c.base()];
        if self.tone > 0.0 {
            pic.extend(cmds![
                format!("-modulate 100,{}", f((100.0 - self.tone * 35.0).round())),
                format!("-fill {}", hex_color(&self.tone_color)),
                format!("-colorize {}%", f((self.tone * 30.0).round())),
            ]);
        }
        pic.extend(self.fx.cmds(g, 0.8));
        if self.grain > 0.0 {
            pic.extend(cmds![format!("-attenuate {}", f(self.grain * 0.5)), "+noise Gaussian"]);
        }
        let b = self.paper;
        let mut cmd: Cmds;
        if b > 0 {
            // the paper: its colour, a fine grain and soft blotches – made once per colour and
            // kept, as it's the slowest part of the card and the same every time
            cmd = match paper_file(m, &self.paper_color) {
                Some(p) => cmds![q(&p), "("],
                None => paper_cmds(&self.paper_color),
            };
            cmd.extend(pic);
            cmd.extend(cmds![format!("-resize \"{}x{}!\"", 3200 - 2 * b, 1800 - 2 * b), ")", "-gravity center", "-geometry +0+0", "-composite"]);
        } else {
            cmd = pic;
        }
        // the writing: a block lined up on its own left, in the clear side of the picture
        let tf = c.title_font(300.0, -2.0, -64);
        let (tw, th) = c.text_box(m, &tf, &c.title);
        let th = th.max(250.0);
        // the block always starts in the same place (a little past the middle, or near the left
        // edge): a long title is wrapped onto more lines to fit, not moved, so it's measured as
        // lined up on its left and keeps its size wherever it's put
        let _ = tw;
        let x = if right { 1830 } else { 230 + b };
        let ty = 40 + c.font.vertical_shift;
        let ky = ty - (th / 2.0) as i64 - 70;
        let light = small(c, MONT_300, 74.0, 0.0, &self.kicker_color);
        let bold = small(c, MONT_900, 74.0, 0.0, &self.kicker_color);
        let ep = if c.season.is_empty() || c.episode.is_empty() { c.episode.clone() } else { format!("· {}", c.episode) };
        let se = if c.season.is_empty() { String::new() } else if c.episode.is_empty() { c.season.clone() } else { format!("{} ", c.season) };
        let (ws, _) = c.text_box(m, &light, &se);
        if !se.is_empty() {
            cmd.extend(light);
            cmd.extend(at("west", x, ky, &se));
        }
        if !ep.is_empty() {
            cmd.extend(bold);
            cmd.extend(at("west", x + ws as i64 + 12, ky, &ep));
        }
        if !c.title.is_empty() {
            cmd.extend(tf);
            cmd.push(format!("-fill {}", hex_color(&c.font.color)));
            cmd.extend(at("west", x, ty, &c.title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}

/// Film Still's paper, without the picture: ends with "(" ready for the picture
fn paper_cmds(color: &str) -> Cmds {
    cmds![
        format!("-size {TITLE_CARD_SIZE}"),
        format!("xc:{}", hex_color(color)),
        "-attenuate 0.12",
        "+noise Gaussian",
        "(",
        "-size 160x90",
        "xc:",
        "-seed 7",
        "+noise Random",
        "-colorspace gray",
        "-blur 0x3",
        format!("-resize \"{TITLE_CARD_SIZE}!\""),
        "-level 35%,65%",
        ")",
        "-compose SoftLight",
        "-composite",
        "-compose Over",
        "(",
    ]
}

/// Film Still's paper in that colour, made once and kept in the temp folder (none when it
/// can't be made, e.g. while only checking the commands)
fn paper_file(m: &mut Magick, color: &str) -> Option<std::path::PathBuf> {
    let name: String = color.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let file = crate::paths::temp_dir().join(format!("paper-{}-{name}.png", TITLE_CARD_SIZE));
    if file.is_file() {
        return Some(file);
    }
    // one at a time (cards are drawn side by side), and written under another name first so
    // nothing reads it half made
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    if file.is_file() {
        return Some(file);
    }
    let part = file.with_extension(format!("{}.part.png", std::process::id()));
    let mut cmd = cmds!["convert"];
    let mut paper = paper_cmds(color);
    paper.pop();
    cmd.extend(paper);
    cmd.extend(cmds!["-define png:compression-level=1", q(&part)]);
    m.run(&cmd);
    (part.is_file() && std::fs::rename(&part, &file).is_ok()).then_some(file)
}

// ---------------------------------------------------------------------------------- Bold Fade

/// A dark fade from one side with a big heavy title on it, its lines close together (a long
/// word is broken with a hyphen), and a tiny SEASON ONE · EPISODE ONE above
pub struct BoldFade {
    c: Common,
    fx: super::flash2::Fx,
    side: String,
    hyphenate: bool,
    kicker_color: String,
    text_shadow: f64,
}

impl BoldFade {
    pub fn new(a: &Args, env: &Env) -> Self {
        BoldFade {
            fx: super::flash2::Fx::new(a),
            c: Common::new(a, env, "white", MONT_900, true),
            side: a.s("side", "left").to_lowercase(),
            hyphenate: a.b("hyphenate", true),
            kicker_color: a.s("episode_text_color", "white"),
            text_shadow: a.fl("text_shadow", 0.35).clamp(0.0, 1.0),
        }
    }

    fn lines(&self) -> String {
        if !self.hyphenate {
            return self.c.title.clone();
        }
        hyphen_lines(&self.c.title)
    }
}

/// Bold Fade's title: any word longer than 9 letters broken onto two lines with a hyphen
/// ("DISCONNECTED" → "DISCON-" / "NECTED"). The title fitter measures titles this way too.
pub fn hyphen_lines(title: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in title.split('\n') {
        let words: Vec<&str> = line.split(' ').collect();
        let mut cur = String::new();
        for w in words {
            let n = w.chars().count();
            // (a word of one letter repeated is the title fitter's test title: left whole)
            let first = w.chars().next().unwrap_or(' ');
            if n > 9 && w.chars().all(|ch| ch.is_alphabetic()) && !w.chars().all(|ch| ch == first) {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                let cut = n.div_ceil(2);
                let head: String = w.chars().take(cut).collect();
                let tail: String = w.chars().skip(cut).collect();
                out.push(format!("{head}-"));
                cur = tail;
            } else if cur.is_empty() {
                cur = w.to_string();
            } else {
                cur = format!("{cur} {w}");
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out.join("\n")
}

impl Card for BoldFade {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let right = self.side == "right";
        let g = if right { "east" } else { "west" };
        let mut cmd = cmds![c.base()];
        cmd.extend(self.fx.cmds(g, 0.85));
        let x = 240;
        let title = self.lines();
        let tf = c.title_font(230.0, -1.0, -62);
        let th = c.text_box(m, &tf, &title).1.max(180.0);
        let ty = c.font.vertical_shift;
        let ky = ty - (th / 2.0) as i64 - 44;
        let index = c.index(" · ");
        if !index.is_empty() {
            cmd.extend(small(c, "flash5/montserrat-800.ttf", 44.0, 1.0, &self.kicker_color));
            cmd.extend(at(g, x + 6, ky, &index));
        }
        if !title.is_empty() {
            if self.text_shadow > 0.0 {
                cmd.extend(cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none"]);
                cmd.extend(tf.clone());
                cmd.push("-fill black".into());
                cmd.extend(at(g, x + 4, ty + 10, &title));
                cmd.extend(cmds!["-resize 25%", "-blur 0x4", format!("-resize \"{TITLE_CARD_SIZE}!\""), "-channel A", format!("-evaluate multiply {}", f(self.text_shadow * 1.5)), "+channel", ")", "-gravity northwest", "-compose Over", "-composite"]);
            }
            cmd.extend(tf);
            cmd.push(format!("-fill {}", hex_color(&c.font.color)));
            cmd.extend(at(g, x, ty, &title));
        }
        c.finish(m, cmd);
        Ok(())
    }
}
