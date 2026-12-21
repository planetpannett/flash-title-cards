//! Runs ImageMagick the same way TitleCardMaker's ImageMagickInterface does: the command pieces
//! are joined with spaces and split like Python's shlex, then run as `magick convert ...`.
use crate::pyfmt::Num;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dimensions {
    pub width: Num,
    pub height: Num,
}

impl Dimensions {
    pub fn ints(w: i64, h: i64) -> Self {
        Dimensions { width: Num::I(w), height: Num::I(h) }
    }
    pub fn zero() -> Self {
        Self::ints(0, 0)
    }
}

/// Decides whether a command really runs (the test harness only runs measuring commands).
pub type RunFilter = Box<dyn FnMut(&str) -> bool + Send>;

pub struct Magick {
    /// ImageMagick 6's convert.exe, or ImageMagick 7's magick.exe (run as `magick convert`);
    /// None runs plain `convert` from PATH (used by the tests on Linux)
    pub executable: Option<PathBuf>,
    pub timeout: Duration,
    pub history: Vec<(String, String)>,
    pub filter: Option<RunFilter>,
    /// folder ImageMagick runs in (stray files from measuring land here)
    pub workdir: Option<PathBuf>,
    /// text the style editor has moved: every `-annotate` of that text is shifted
    pub moves: Vec<TextMove>,
    /// shapes the style editor has moved, resized or left out
    pub shapes: Vec<ShapeEdit>,
    /// how many shapes have been drawn so far (the shapes' numbers)
    pub drawn: usize,
    /// Line spacing as a multiple of the title font's own line height (1.0 = as the style
    /// draws it), with the title's lines it's for
    pub line_spacing: Option<(f64, Vec<String>)>,
}

/// Which piece of a card's text a change is for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceKind {
    /// the whole title
    Title,
    /// one line of the title (from 0)
    Line(usize),
    /// the season text, when the style draws it on its own
    Season,
    /// the episode text, when the style draws it on its own
    Episode,
    /// the season and episode text together
    Index,
}

/// A change to one piece of a card's text: moved by a number of pixels on the 3200×1800 canvas
/// (whichever way the style lines it up), resized, recoloured, given another font, or left out.
#[derive(Clone, Debug, PartialEq)]
pub struct TextMove {
    pub kind: PieceKind,
    /// what the text says: the title; the line; or the season text then the episode text
    pub texts: Vec<String>,
    pub dx: i64,
    pub dy: i64,
    /// size, 1.0 = as the style draws it
    pub scale: f64,
    /// left out (the style editor finds the text by drawing the card without it)
    pub hide: bool,
    /// the text's colour (not its shadow's or outline's)
    pub fill: Option<String>,
    /// another font file
    pub font: Option<String>,
}

impl Default for TextMove {
    fn default() -> Self {
        TextMove { kind: PieceKind::Title, texts: Vec::new(), dx: 0, dy: 0, scale: 1.0, hide: false, fill: None, font: None }
    }
}

fn plain(s: &str) -> String {
    s.replace('\\', "").trim().to_lowercase()
}

impl TextMove {
    fn active(&self) -> bool {
        self.hide
            || self.dx != 0
            || self.dy != 0
            || (self.scale - 1.0).abs() > 0.001
            || self.fill.is_some()
            || self.font.is_some()
    }

    /// Whether drawn text is (part of) this piece
    fn matches(&self, drawn: &str) -> bool {
        let d = plain(drawn);
        if d.is_empty() {
            return false;
        }
        let t = |i: usize| self.texts.get(i).map(|s| plain(s)).unwrap_or_default();
        // a piece of the text drawn on its own ("EPISODE", "FOUR")
        let part_of = |whole: &str| !whole.is_empty() && (d.contains(whole) || (d.chars().filter(|c| c.is_alphanumeric()).count() >= 3 && whole.contains(&d)));
        match self.kind {
            PieceKind::Title => {
                let t = t(0);
                // the same letters (a style that breaks long words with a hyphen: "LIGHT-" /
                // "HOUSE" is still the title)
                let letters = |x: &str| x.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect::<String>();
                !t.is_empty()
                    && (d == t
                        || (d.contains('\n') && letters(&d).len() >= 2 && letters(&d) == letters(&t))
                        || (!d.contains('\n') && t.split('\n').any(|line| line.trim() == d))
                        || d.split('\n').all(|line| line.trim().is_empty() || t.split('\n').any(|l| l.trim() == line.trim())))
            }
            PieceKind::Line(_) => {
                let t = t(0);
                !t.is_empty() && d.split('\n').count() == 1 && d.trim() == t.trim()
            }
            PieceKind::Season | PieceKind::Episode => {
                let (own, other) = (t(0), t(1));
                part_of(&own) && (other.is_empty() || !d.contains(&other))
            }
            PieceKind::Index => (0..self.texts.len()).any(|i| part_of(&t(i))),
        }
    }
}

/// What all the changes for one piece of drawn text add up to
#[derive(Clone, Debug, Default, PartialEq)]
struct Effect {
    dx: i64,
    dy: i64,
    scale: f64,
    hide: bool,
    fill: Option<String>,
    font: Option<String>,
}

fn effect(moves: &[TextMove], set: &[usize]) -> Effect {
    let mut e = Effect { scale: 1.0, ..Default::default() };
    for &i in set {
        let m = &moves[i];
        e.dx += m.dx;
        e.dy += m.dy;
        e.scale *= m.scale;
        e.hide |= m.hide;
        // the more particular piece (a line, the season text) wins: they come later
        if m.fill.is_some() {
            e.fill = m.fill.clone();
        }
        if m.font.is_some() {
            e.font = m.font.clone();
        }
    }
    e
}

impl Effect {
    fn moves(&self) -> bool {
        self.dx != 0 || self.dy != 0 || (self.scale - 1.0).abs() > 0.001 || self.hide
    }
}

/// A shape the style draws (a box, a line, a panel), numbered in the order the style draws
/// them: the style editor can move it, resize it, recolour it or leave it out.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeEdit {
    pub n: usize,
    pub dx: i64,
    pub dy: i64,
    pub scale: f64,
    pub hide: bool,
    /// its colour
    pub fill: Option<String>,
    /// the text the shape is linked to (index into the text moves): when the style draws the
    /// shape together with that text, it already moves with it
    pub link: Option<usize>,
}

/// Is this -draw a shape (not text or a picture)?
fn is_shape(draw: &str) -> bool {
    let d = draw.to_lowercase();
    !(d.contains("text ") || d.contains("image ")) && shape_re().is_match(&d) || d.contains("path ")
}

fn shape_re() -> regex::Regex {
    re(r"\b(roundrectangle|rectangle|polyline|polygon|line|circle|ellipse|arc|bezier|point)\b")
}

/// Move a shape by (dx, dy) and resize it by `f` around its middle
pub fn transform_draw(draw: &str, dx: f64, dy: f64, f: f64) -> Option<String> {
    let num = |v: f64| {
        let r = (v * 10.0).round() / 10.0;
        if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
    };
    let tr = re(r"translate\s+(-?[\d.]+)[\s,]+(-?[\d.]+)");
    if let Some(c) = tr.captures(draw) {
        let x: f64 = c[1].parse().ok()?;
        let y: f64 = c[2].parse().ok()?;
        let m = c.get(0).unwrap();
        let scale = if (f - 1.0).abs() > 0.001 { format!(" scale {},{}", num(f), num(f)) } else { String::new() };
        return Some(format!("{}translate {} {}{}{}", &draw[..m.start()], num(x + dx), num(y + dy), scale, &draw[m.end()..]));
    }
    let caps = shape_re().captures(draw)?;
    let m = caps.get(1).unwrap();
    let prim = m.as_str().to_lowercase();
    let rest = &draw[m.end()..];
    if !rest.chars().all(|c| c.is_ascii_digit() || " \t,.+-".contains(c)) {
        return None;
    }
    let nums: Vec<f64> = rest.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).filter_map(|t| t.parse().ok()).collect();
    let point_count = match prim.as_str() {
        "roundrectangle" | "arc" => 2,
        "ellipse" => 1,
        _ => nums.len() / 2,
    };
    if nums.len() < point_count * 2 || point_count == 0 {
        return None;
    }
    let pts: Vec<(f64, f64)> = (0..point_count).map(|i| (nums[2 * i], nums[2 * i + 1])).collect();
    let (cx, cy) = if prim == "circle" || prim == "ellipse" {
        pts[0]
    } else {
        let (mut l, mut t, mut r, mut b) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (x, y) in &pts {
            l = l.min(*x);
            t = t.min(*y);
            r = r.max(*x);
            b = b.max(*y);
        }
        ((l + r) / 2.0, (t + b) / 2.0)
    };
    let mut out: Vec<String> =
        pts.iter().map(|(x, y)| format!("{},{}", num(cx + (x - cx) * f + dx), num(cy + (y - cy) * f + dy))).collect();
    let extra = &nums[point_count * 2..];
    match prim.as_str() {
        // corner sizes / radii grow with the shape; angles stay
        "roundrectangle" | "ellipse" if extra.len() >= 2 => {
            out.push(format!("{},{}", num(extra[0] * f), num(extra[1] * f)));
            for pair in extra[2..].chunks(2) {
                out.push(pair.iter().map(|v| num(*v)).collect::<Vec<_>>().join(","));
            }
        }
        _ => {
            for pair in extra.chunks(2) {
                out.push(pair.iter().map(|v| num(*v)).collect::<Vec<_>>().join(","));
            }
        }
    }
    Some(format!("{}{} {}", &draw[..m.start()], m.as_str(), out.join(" ")))
}

/// Measures a font: (ascent, descent) in pixels, for the font file, point size and density
pub type Measure<'a> = dyn FnMut(&str, f64, Option<&str>) -> Option<(f64, f64)> + 'a;

/// The style editor's changes, made to one ImageMagick command:
///  - text drawn straight onto the card has its `-annotate` offset, size, colour and font
///    changed, and a title on several lines is split into lines when a line has its own change;
///  - text drawn in a `( … )` group of its own (a label, or text with its box or glow) is moved,
///    and resized, as a whole;
///  - shapes (`-draw` boxes, lines, panels) are moved, resized, recoloured or left out.
/// With east gravity ImageMagick counts x from the right, and with south gravity y from the
/// bottom, so those offsets go the other way. `drawn` counts the shapes across a card's commands.
/// Line spacing as a multiple: each `-annotate` of the title that has more than one line gets
/// its lines closer (below 1) or further apart (above 1): the gap changes by half a line
/// for each 1.0 (0.6 = snug, 1.5 = a quarter of a line more),
/// on top of the style's own spacing. Anything else is left alone.
pub fn apply_line_spacing(
    args: Vec<String>,
    m: f64,
    title_lines: &[String],
    measure: &mut dyn FnMut(&str, f64, Option<&str>) -> Option<(f64, f64)>,
) -> Vec<String> {
    let wanted: Vec<String> = title_lines.iter().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect();
    let is_title = |text: &str| {
        let lines: Vec<String> = text.split('\n').map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect();
        lines.len() > 1 && lines.iter().any(|l| wanted.iter().any(|w| w == l || w.contains(l.as_str()) || l.contains(w.as_str())))
    };
    // where each piece of text is: (index of its -annotate, vertical anchor, y, is the title)
    let geo = regex::Regex::new(r"^([^+-]*)([+-][0-9.]+)([+-][0-9.]+)$").unwrap();
    let vertical = |g: &str| -> i8 {
        if g.starts_with("north") {
            -1
        } else if g.starts_with("south") {
            1
        } else {
            0
        }
    };
    let mut texts: Vec<(usize, i8, f64, bool)> = Vec::new();
    {
        let mut g = String::from("northwest");
        let mut k = 0;
        while k < args.len() {
            match args[k].as_str() {
                "-gravity" if k + 1 < args.len() => g = args[k + 1].to_lowercase(),
                "+gravity" => g = "northwest".into(),
                "-annotate" if k + 2 < args.len() => {
                    if let Some(c) = geo.captures(&args[k + 1]) {
                        if !args[k + 2].trim().is_empty() {
                            texts.push((k, vertical(&g), c[3].parse().unwrap_or(0.0), is_title(&args[k + 2])));
                        }
                    }
                }
                _ => {}
            }
            k += 1;
        }
    }
    // How far the title's anchor moves so its edge next to other text stays put (that text is
    // above: keep its top; below: keep its bottom; none found: keep the edge the style anchors
    // it on – e.g. a bottom-anchored title has its season text drawn under it). `h` is how much
    // taller the title got.
    let anchor_move = |k: usize, h: f64| -> f64 {
        let Some(&(_, v, y, _)) = texts.iter().find(|t| t.0 == k) else { return 0.0 };
        // nearest other text anchored the same way; "above" in card terms
        let other = texts.iter().filter(|t| !t.3 && t.1 == v).min_by(|a, b| (a.2 - y).abs().total_cmp(&(b.2 - y).abs()));
        let above = other.map(|o| if v == 1 { o.2 > y } else { o.2 < y });
        // y grows downward for north/centre anchors, upward for south ones
        match (v, above) {
            (1, Some(true)) => -h,
            (1, Some(false)) => 0.0,
            (1, None) => 0.0,
            (-1, Some(true)) => 0.0,
            (-1, Some(false)) => -h,
            (-1, None) => 0.0,
            (_, Some(true)) => h / 2.0,
            (_, Some(false)) => -h / 2.0,
            (_, None) => 0.0,
        }
    };
    let mut cache: std::collections::HashMap<(String, String, Option<String>), Option<(f64, f64)>> = std::collections::HashMap::new();
    let (mut pointsize, mut font, mut density, mut interline) = (None::<f64>, String::new(), None::<String>, 0.0_f64);
    let mut out = Vec::with_capacity(args.len() + 8);
    let n = args.len();
    let mut k = 0;
    while k < n {
        let a = &args[k];
        match a.as_str() {
            "-pointsize" if k + 1 < n => pointsize = args[k + 1].parse().ok(),
            "-font" if k + 1 < n => font = args[k + 1].clone(),
            "-density" if k + 1 < n => density = Some(args[k + 1].clone()),
            "-interline-spacing" if k + 1 < n => interline = args[k + 1].parse().unwrap_or(0.0),
            _ => {}
        }
        if a == "-annotate" && k + 2 < n && is_title(&args[k + 2]) {
            if let Some(p) = pointsize {
                let key = (font.clone(), format!("{p}"), density.clone());
                let metrics = *cache.entry(key).or_insert_with(|| measure(&font, p, density.as_deref()));
                if let Some((asc, desc)) = metrics {
                    let line = asc - desc;
                    // half strength: 0.6 = snug, 1.5 = a clear gap (the font's line height already
                    // includes a little room between lines)
                    let spaced = ((interline + (m - 1.0) * line * 0.5) * 100.0).round() / 100.0;
                    out.extend(["-interline-spacing".to_string(), format!("{spaced}")]);
                    let gaps = (args[k + 2].split('\n').count().max(1) - 1) as f64;
                    let dy = anchor_move(k, (spaced - interline) * gaps);
                    out.push(args[k].clone());
                    out.push(match geo.captures(&args[k + 1]) {
                        Some(c) if dy.abs() > 0.01 => {
                            let y: f64 = c[3].parse().unwrap_or(0.0) + dy;
                            let y = (y * 100.0).round() / 100.0;
                            format!("{}{}{}", &c[1], &c[2], if y < 0.0 { format!("{y}") } else { format!("+{y}") })
                        }
                        _ => args[k + 1].clone(),
                    });
                    out.push(args[k + 2].clone());
                    out.extend(["-interline-spacing".to_string(), format!("{interline}")]);
                    k += 3;
                    continue;
                }
            }
        }
        out.push(a.clone());
        k += 1;
    }
    out
}

pub fn apply_edits(
    args: Vec<String>,
    moves: &[TextMove],
    shapes: &[ShapeEdit],
    drawn: &mut usize,
    measure: &mut Measure,
) -> Vec<String> {
    let any_text = moves.iter().any(|m| m.active());
    let n = args.len();
    // a command that only measures text (its size is read back): text is never left out of it
    let measuring = args.last().map(|l| l == "null:" || l.ends_with("info:")).unwrap_or(false) || args.iter().any(|a| a == "-format");
    // the text each argument draws, if any
    let drawn_text = |i: usize| -> Option<&str> {
        let a = args[i].as_str();
        if i > 1 && args[i - 2] == "-annotate" {
            Some(a)
        } else if i == 0 || args[i - 1] != "-annotate" {
            ["label:", "caption:", "text:"].iter().find_map(|p| a.strip_prefix(p))
        } else {
            None
        }
    };
    // which changes each drawn text gets (a set of moves)
    let mut layer_of: Vec<Option<Vec<usize>>> = vec![None; n];
    if any_text {
        for (i, slot) in layer_of.iter_mut().enumerate() {
            if let Some(d) = drawn_text(i) {
                let mut set: Vec<usize> = (0..moves.len()).filter(|&m| moves[m].active() && moves[m].matches(d)).collect();
                // text that is the title itself is only the title, even when the title is a word
                // of the season or episode text (a title "Two" with "Episode Two")
                let title_text = moves.iter().find(|m| matches!(m.kind, PieceKind::Title)).and_then(|m| m.texts.first()).map(|t| plain(t));
                if title_text.as_deref() == Some(plain(d).as_str()) {
                    set.retain(|&m| !matches!(moves[m].kind, PieceKind::Index | PieceKind::Season | PieceKind::Episode));
                }
                // the lines of a title on several lines, each with changes of its own
                let lined = d.contains('\n') && d.split('\n').any(|line| line_set(moves, line).is_some());
                if !set.is_empty() || lined {
                    *slot = Some(set);
                }
            }
        }
    }
    // the last time each text is drawn in this command is the text itself (earlier ones are
    // its shadow or outline): only that one is recoloured
    let mut last_of: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for i in 0..n {
        if layer_of[i].is_some() {
            if let Some(d) = drawn_text(i) {
                last_of.insert(d.to_string(), i);
            }
        }
    }
    let mut close = vec![usize::MAX; n];
    let mut stack = Vec::new();
    for i in 0..n {
        match args[i].as_str() {
            "(" => stack.push(i),
            ")" => {
                if let Some(o) = stack.pop() {
                    close[o] = i;
                }
            }
            _ => {}
        }
    }
    let reads_file = |i: usize| -> bool {
        let a = &args[i];
        if i > 0 && matches!(args[i - 1].as_str(), "-font" | "-family") {
            return false;
        }
        a.len() > 3 && !a.starts_with('-') && !a.starts_with('+') && std::path::Path::new(a).is_file()
    };
    // groups moved whole: the outermost groups whose text all gets the same moves, with no
    // picture file
    let mut whole: Vec<(usize, usize, Effect)> = Vec::new(); // (open, close, effect)
    let mut i = 0;
    while any_text && i < n {
        if args[i] == "(" && close[i] != usize::MAX {
            let c = close[i];
            let mut sets: Vec<&Vec<usize>> = (i..c).filter_map(|k| layer_of[k].as_ref()).collect();
            sets.sort();
            sets.dedup();
            // a layer the size of the whole card (a shadow drawn on a see-through card) isn't
            // resized whole – that would move it; its text is changed where it's drawn
            let card_layer = (i..c).any(|k| args[k] == "-size" && k + 1 < n && args[k + 1].starts_with("3200x1800") || args[k].starts_with("-size 3200x1800"));
            // texts that move the same way (the season text and the episode text with colours of
            // their own, as a gradient gives them) still move as one group; each keeps its colour
            let effs: Vec<Effect> = sets.iter().map(|s| effect(moves, s)).collect();
            let same_motion = !effs.is_empty()
                && effs.windows(2).all(|w| w[0].dx == w[1].dx && w[0].dy == w[1].dy && (w[0].scale - w[1].scale).abs() < 1e-9 && w[0].hide == w[1].hide);
            if same_motion && !(i..c).any(reads_file) && !(card_layer && (effs[0].scale - 1.0).abs() > 0.001) {
                let e = Effect { fill: None, font: None, ..effs[0].clone() };
                if e.moves() {
                    whole.push((i, c, e));
                }
                i = c + 1;
                continue;
            }
            if sets.is_empty() {
                i = c + 1;
                continue;
            }
        }
        i += 1;
    }
    let whole_of = |k: usize| whole.iter().find(|(o, c, _)| k > *o && k < *c).map(|w| w.2.clone());
    let geo = re(r"^(.*?)([+-]\d+(?:\.\d+)?)([+-]\d+(?:\.\d+)?)$");
    let shift_by = |g: &str, gravity: &str, dx: f64, dy: f64| -> String {
        let sx = if gravity.contains("east") { -1.0 } else { 1.0 };
        let sy = if gravity.starts_with("south") { -1.0 } else { 1.0 };
        let (head, x, y) = match geo.captures(g) {
            Some(c) => (c[1].to_string(), c[2].parse::<f64>().unwrap_or(0.0), c[3].parse::<f64>().unwrap_or(0.0)),
            None => (g.to_string(), 0.0, 0.0),
        };
        let num = |v: f64| {
            let v = (v * 100.0).round() / 100.0;
            if v.fract() == 0.0 { format!("{:+}", v as i64) } else { format!("{v:+}") }
        };
        format!("{head}{}{}", num(x + sx * dx), num(y + sy * dy))
    };
    let shift = |g: &str, gravity: &str, e: &Effect| shift_by(g, gravity, e.dx as f64, e.dy as f64);
    let mut out: Vec<String> = Vec::with_capacity(n + 8);
    let mut gravity = String::from("northwest");
    let mut pointsize: Option<f64> = None;
    let mut density: Option<String> = None;
    let mut interline = 0.0_f64;
    let mut font: Option<String> = None;
    let mut fill = String::from("black");
    let mut stroke = String::from("none");
    let mut pending: Option<Effect> = None; // a whole group waiting for its -composite
    // copies made from a moved group (Cascade's echoes): groups that clone it are laid on the
    // card where it went
    let mut echo: Option<Effect> = None;
    let mut groups: Vec<bool> = Vec::new(); // open groups: whether each clones an image
    let mut k = 0;
    while k < n {
        let a = args[k].clone();
        match a.as_str() {
            "(" => groups.push(close[k] != usize::MAX && (k..close[k]).any(|j| args[j] == "-clone")),
            ")" => {
                groups.pop();
            }
            _ if groups.is_empty() => echo = None,
            _ => {}
        }
        if let Some(e) = &echo {
            if a == "-geometry" && k + 1 < n && groups.last() == Some(&true) && whole_of(k).is_none() {
                out.push(a);
                out.push(shift(&args[k + 1], &gravity, e));
                k += 2;
                continue;
            }
        }
        match a.as_str() {
            "-gravity" if k + 1 < n => gravity = args[k + 1].to_lowercase(),
            "+gravity" => gravity = "northwest".into(),
            "-pointsize" if k + 1 < n => pointsize = args[k + 1].parse().ok(),
            "-density" if k + 1 < n => density = Some(args[k + 1].clone()),
            "-interline-spacing" if k + 1 < n => interline = args[k + 1].parse().unwrap_or(0.0),
            "-font" if k + 1 < n => font = Some(args[k + 1].clone()),
            "-fill" if k + 1 < n => fill = args[k + 1].clone(),
            "-stroke" if k + 1 < n => stroke = args[k + 1].clone(),
            "+stroke" => stroke = "none".into(),
            _ => {}
        }
        // shapes
        if a == "-draw" && k + 1 < n && is_shape(&args[k + 1]) {
            let index = *drawn;
            *drawn += 1;
            if let Some(e) = shapes.iter().find(|e| e.n == index) {
                if let Some(c) = e.fill.as_ref().filter(|_| !e.hide) {
                    out.extend(["-fill".to_string(), c.clone()]);
                }
                out.push(a);
                if e.hide {
                    out.push("point -10,-10".into());
                } else {
                    let (mut dx, mut dy, mut f) = (e.dx as f64, e.dy as f64, e.scale);
                    // drawn in its text's group, which is already moved and resized
                    if let (Some(g), Some(l)) = (whole_of(k), e.link) {
                        let le = effect(moves, &[l]);
                        if g.dx == le.dx && g.dy == le.dy {
                            dx -= le.dx as f64;
                            dy -= le.dy as f64;
                            f /= le.scale;
                        }
                    }
                    let d = &args[k + 1];
                    out.push(transform_draw(d, dx, dy, f).unwrap_or_else(|| d.clone()));
                }
                if e.fill.is_some() && !e.hide {
                    out.extend(["-fill".to_string(), fill.clone()]);
                }
                k += 2;
                continue;
            }
        }
        let resize = |e: &Effect| (e.scale - 1.0).abs() > 0.001;
        // text drawn straight onto the card (or into a group that isn't moved whole)
        if a == "-annotate" && k + 2 < n {
            if let Some(set) = layer_of[k + 2].clone() {
                let text = args[k + 2].clone();
                let in_whole = whole_of(k).is_some();
                let last = last_of.get(&text) == Some(&(k + 2));
                let lines: Vec<&str> = text.split('\n').collect();
                // per line: its changes (the whole title's, and the line's own)
                let per_line: Vec<Vec<usize>> = lines
                    .iter()
                    .map(|line| {
                        let mut s = set.clone();
                        if let Some(l) = line_set(moves, line) {
                            s.push(l);
                        }
                        s.sort();
                        s.dedup();
                        s
                    })
                    .collect();
                let split = !measuring && !in_whole && lines.len() > 1 && per_line.iter().any(|s| s != &set);
                let parts: Vec<(String, Vec<usize>, f64)> = if split {
                    // ImageMagick spaces the lines by ascent − descent + interline spacing
                    let step = pointsize
                        .and_then(|p| measure(font.as_deref().unwrap_or(""), p, density.as_deref()))
                        .map(|(asc, desc)| asc - desc + interline);
                    match step {
                        Some(step) => {
                            let count = lines.len() as f64;
                            lines
                                .iter()
                                .enumerate()
                                .map(|(i, l)| {
                                    let i = i as f64;
                                    let off = if gravity.starts_with("south") {
                                        -(count - 1.0 - i) * step
                                    } else if gravity.starts_with("north") {
                                        i * step
                                    } else {
                                        (i - (count - 1.0) / 2.0) * step
                                    };
                                    (l.to_string(), per_line[i as usize].clone(), off)
                                })
                                .collect()
                        }
                        None => vec![(text.clone(), set.clone(), 0.0)],
                    }
                } else {
                    vec![(text.clone(), set.clone(), 0.0)]
                };
                for (t, s, line_off) in parts {
                    let e = effect(moves, &s);
                    if in_whole {
                        // moved with its group; only colour and font change here
                        if let Some(f) = &e.font {
                            out.extend(["-font".to_string(), f.clone()]);
                        }
                        let recolour = e.fill.is_some() && last && !measuring;
                        if recolour {
                            out.extend(["-fill".to_string(), e.fill.clone().unwrap()]);
                        }
                        out.extend([a.clone(), args[k + 1].clone(), t]);
                        if recolour {
                            out.extend(["-fill".to_string(), fill.clone()]);
                        }
                        if e.font.is_some() {
                            if let Some(f) = &font {
                                out.extend(["-font".to_string(), f.clone()]);
                            }
                        }
                        continue;
                    }
                    if e.hide && !measuring {
                        continue; // left out (but still measured, so what's sized around it stays)
                    }
                    let sized = resize(&e) && pointsize.is_some();
                    if sized {
                        out.extend(["-pointsize".to_string(), format!("{}", (pointsize.unwrap() * e.scale * 100.0).round() / 100.0)]);
                        // the space between lines grows and shrinks with the text
                        if interline != 0.0 {
                            out.extend(["-interline-spacing".to_string(), format!("{}", (interline * e.scale * 100.0).round() / 100.0)]);
                        }
                    }
                    if let Some(f) = &e.font {
                        out.extend(["-font".to_string(), f.clone()]);
                    }
                    let recolour = e.fill.is_some() && last && !measuring;
                    if recolour {
                        out.extend(["-fill".to_string(), e.fill.clone().unwrap()]);
                    }
                    out.push(a.clone());
                    // line_off is down the card (negative = higher up), like the moves
                    out.push(shift_by(&args[k + 1], &gravity, e.dx as f64, e.dy as f64 + line_off));
                    out.push(t);
                    if recolour {
                        out.extend(["-fill".to_string(), fill.clone()]);
                    }
                    if e.font.is_some() {
                        if let Some(f) = &font {
                            out.extend(["-font".to_string(), f.clone()]);
                        }
                    }
                    if sized {
                        out.extend(["-pointsize".to_string(), format!("{}", pointsize.unwrap())]);
                        if interline != 0.0 {
                            out.extend(["-interline-spacing".to_string(), format!("{interline}")]);
                        }
                    }
                }
                k += 3;
                continue;
            }
        }
        // a label or caption of changed text
        if !a.starts_with('-') && (k == 0 || args[k - 1] != "-annotate") && !(k > 1 && args[k - 2] == "-annotate") {
            if let Some(set) = layer_of[k].clone() {
                let e = effect(moves, &set);
                let in_whole = whole_of(k).is_some();
                let last = drawn_text(k).map(|d| last_of.get(d) == Some(&k)).unwrap_or(false);
                if e.hide && !measuring && !in_whole {
                    out.extend(["-fill".into(), "none".into(), "-stroke".into(), "none".into()]);
                    out.push(a);
                    out.extend(["-fill".into(), fill.clone(), "-stroke".into(), stroke.clone()]);
                    k += 1;
                    continue;
                }
                let sized = !in_whole && resize(&e) && pointsize.is_some();
                if sized {
                    out.extend(["-pointsize".to_string(), format!("{}", (pointsize.unwrap() * e.scale * 100.0).round() / 100.0)]);
                }
                if let Some(f) = &e.font {
                    out.extend(["-font".to_string(), f.clone()]);
                }
                let recolour = e.fill.is_some() && last && !measuring;
                if recolour {
                    out.extend(["-fill".to_string(), e.fill.clone().unwrap()]);
                }
                out.push(a);
                if recolour {
                    out.extend(["-fill".to_string(), fill.clone()]);
                }
                if e.font.is_some() {
                    if let Some(f) = &font {
                        out.extend(["-font".to_string(), f.clone()]);
                    }
                }
                if sized {
                    out.extend(["-pointsize".to_string(), format!("{}", pointsize.unwrap())]);
                }
                k += 1;
                continue;
            }
        }
        if let Some(e) = pending.clone() {
            if a == "-geometry" && k + 1 < n {
                out.push(a);
                out.push(shift(&args[k + 1], &gravity, &e));
                pending = None;
                k += 2;
                continue;
            }
            if a == "-composite" {
                out.push("-geometry".into());
                out.push(shift("+0+0", &gravity, &e));
                pending = None;
            } else if a == "(" || a.ends_with("-append") || a == "-layers" || a == "-flatten" || a == "-mosaic" {
                // laid out some other way: leave it where it is (but copies made from it follow)
                if a == "(" {
                    echo = Some(e.clone());
                }
                pending = None;
            }
        }
        if let Some((_, _, e)) = whole.iter().find(|(_, c, _)| *c == k) {
            if e.hide && !measuring {
                // the text's own group, made see-through
                out.extend(["-alpha".into(), "set".into(), "-channel".into(), "A".into(), "-evaluate".into(), "set".into(), "0".into(), "+channel".into()]);
            }
            if resize(e) {
                out.push("-resize".into());
                out.push(format!("{}%", (e.scale * 10000.0).round() / 100.0));
            }
            pending = Some(e.clone());
        }
        out.push(a);
        k += 1;
    }
    out
}

/// The change (index into the moves) for one line of a title on several lines, if it has one
fn line_set(moves: &[TextMove], line: &str) -> Option<usize> {
    (0..moves.len()).find(|&m| matches!(moves[m].kind, PieceKind::Line(_)) && moves[m].active() && moves[m].matches(line))
}

const ESCAPE: [char; 4] = ['\\', '"', '`', '%'];

pub fn escape_chars(s: &str) -> String {
    let mut out = s.to_string();
    for c in ESCAPE {
        out = out.replace(c, &format!("\\{c}"));
    }
    out
}

/// Wrap commands in `\(` `\)`
pub fn stack(cmds: Vec<String>) -> Vec<String> {
    let mut v = Vec::with_capacity(cmds.len() + 2);
    v.push(r"\(".to_string());
    v.extend(cmds);
    v.push(r"\)".to_string());
    v
}

fn re(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).unwrap()
}

impl Magick {
    pub fn new(executable: Option<PathBuf>) -> Self {
        Magick { executable, timeout: Duration::from_secs(60), history: Vec::new(), filter: None, workdir: None, moves: Vec::new(), shapes: Vec::new(), drawn: 0, line_spacing: None }
    }

    /// Run the command; returns (stdout, stderr).
    pub fn run(&mut self, command: &[String]) -> (Vec<u8>, Vec<u8>) {
        self.run_str(&command.join(" "))
    }

    pub fn run_str(&mut self, command: &str) -> (Vec<u8>, Vec<u8>) {
        let mut command = command.to_string();
        if cfg!(windows) {
            command = command.replace(r"\(", "(").replace(r"\)", ")");
        }
        if let Some(filter) = self.filter.as_mut() {
            if !filter(&command) {
                self.history.push((command, String::new()));
                return (Vec::new(), Vec::new());
            }
        }
        let full = match &self.executable {
            Some(exe) => {
                // convert.exe is the command itself; magick.exe takes "convert" after it
                let is_convert = exe
                    .file_stem()
                    .map(|n| n.to_string_lossy().eq_ignore_ascii_case("convert"))
                    .unwrap_or(false);
                let rest = match command.strip_prefix("convert ") {
                    Some(r) if is_convert => r.to_string(),
                    _ if is_convert && command == "convert" => String::new(),
                    _ => command.clone(),
                };
                format!("\"{}\" {rest}", crate::paths::for_magick(exe).display())
            }
            None => command.clone(),
        };
        let args = match crate::shlex::split(&full) {
            Ok(a) if !a.is_empty() => a,
            _ => {
                self.history.push((command, "invalid command".into()));
                return (Vec::new(), Vec::new());
            }
        };
        // FTC_KEEP_GROUPS turns the strict-ImageMagick fixes off (for checking they change nothing)
        let args = if std::env::var_os("FTC_KEEP_GROUPS").is_some() { args } else { for_strict_imagemagick(args) };
        let mut drawn = self.drawn;
        // a font's ascent and descent, for splitting a title into lines
        let prefix: Vec<String> = if args.get(1).map(|a| a == "convert").unwrap_or(false) { args[..2].to_vec() } else { args[..1].to_vec() };
        let (timeout, workdir) = (self.timeout, self.workdir.clone());
        let mut measure = |font: &str, size: f64, density: Option<&str>| -> Option<(f64, f64)> {
            let mut q = prefix.clone();
            q.extend(["-debug".into(), "annotate".into()]);
            if let Some(d) = density {
                q.extend(["-density".into(), d.to_string()]);
            }
            q.push("xc:".into());
            if !font.is_empty() {
                q.extend(["-font".into(), font.to_string()]);
            }
            q.extend(["-pointsize".into(), format!("{size}"), "-annotate".into(), "+0+0".into(), "Hg".into(), "null:".into()]);
            let (_, err) = run_process(&q, timeout, workdir.as_deref());
            let err = String::from_utf8_lossy(&err);
            let num = |key: &str| -> Option<f64> {
                let i = err.find(key)? + key.len();
                err[i..].trim_start().split(|c: char| c == ';' || c.is_whitespace()).next()?.parse().ok()
            };
            Some((num("ascent:")?, num("descent:")?))
        };
        let args = match &self.line_spacing {
            Some((m, lines)) if (m - 1.0).abs() > 0.001 => apply_line_spacing(args, *m, lines, &mut measure),
            _ => args,
        };
        let args = apply_edits(args, &self.moves, &self.shapes, &mut drawn, &mut measure);
        self.drawn = drawn;
        if std::env::var_os("FTC_SHOW_ARGS").is_some() {
            eprintln!("ARGS {:?}", args);
        }
        let (out, err) = run_process(&args, self.timeout, self.workdir.as_deref());
        self.history.push((command, String::from_utf8_lossy(&err).to_string()));
        (out, err)
    }

    pub fn run_get_output(&mut self, command: &str, stdout_only: bool) -> String {
        let (out, err) = self.run_str(command);
        let mut all = out;
        if !stdout_only {
            all.extend(err);
        }
        match String::from_utf8(all.clone()) {
            Ok(s) => s,
            Err(_) => all.iter().map(|&b| b as char).collect(),
        }
    }

    pub fn get_image_dimensions(&self, image: &Path) -> Dimensions {
        if !image.exists() {
            return Dimensions::zero();
        }
        match imagesize::size(image) {
            Ok(s) => Dimensions::ints(s.width as i64, s.height as i64),
            Err(_) => Dimensions::zero(),
        }
    }

    pub fn get_text_label_dimensions(&mut self, text_command: &[String], density: Option<i64>) -> Dimensions {
        if text_command.is_empty() {
            return Dimensions::zero();
        }
        let mut parts = vec!["convert".to_string(), density.map(|d| format!("-density {d}")).unwrap_or_default()];
        parts.extend(text_command.iter().cloned());
        parts.push("-trim".into());
        parts.push("-format \"%w,%h\"".into());
        parts.push("info:".into());
        let output = self.run_get_output(&parts.join(" "), false);
        // .*?(\d+),(\d+).*  with re.match (anchored at the start, . doesn't match newlines)
        let first_line = output.split('\n').next().unwrap_or("");
        let r = re(r"^.*?(\d+),(\d+)");
        if let Some(c) = r.captures(first_line) {
            if let (Ok(w), Ok(h)) = (c[1].parse::<i64>(), c[2].parse::<i64>()) {
                return Dimensions::ints(w, h);
            }
        }
        Dimensions::zero()
    }

    /// `width_sum` = true for width='sum'
    pub fn get_text_dimensions(
        &mut self,
        text_command: &[String],
        density: Option<i64>,
        interline_spacing: Num,
        line_count: i64,
        width_sum: bool,
    ) -> Dimensions {
        if text_command.is_empty() {
            return Dimensions::zero();
        }
        let joined = text_command.join(" ");
        let mut parts = vec![
            "convert".to_string(),
            "-debug annotate".to_string(),
            density.map(|d| format!("-density {d}")).unwrap_or_default(),
            if joined.contains("-annotate ") { String::new() } else { "xc: ".to_string() },
        ];
        parts.extend(text_command.iter().cloned());
        parts.push("null: 2>&1".into());
        let command = parts.join(" ");
        let metrics = self.run_get_output(&command, false);
        let grab = |pat: &str| -> Vec<i64> {
            re(pat).captures_iter(&metrics).filter_map(|c| c[1].parse().ok()).collect()
        };
        let widths = grab(r"Metrics:.*width:\s+(\d+)");
        let ascents = grab(r"Metrics:.*ascent:\s+(\d+)");
        let descents = grab(r"Metrics:.*descent:\s+-(\d+)");
        let div = if command.contains(" label:\"") { 2.0 } else { 1.0 };
        let sum_ = |v: &[i64]| v.iter().sum::<i64>() as f64 / div;
        if !width_sum && widths.is_empty() {
            return Dimensions::zero();
        }
        let height_adjustment = interline_spacing.mul(Num::I(line_count - 1));
        let width = if width_sum { Num::F(sum_(&widths)) } else { Num::I(*widths.iter().max().unwrap()) };
        let height = Num::F(sum_(&ascents) + sum_(&descents)).add(height_adjustment);
        Dimensions { width, height }
    }

    pub fn delete_intermediate_images(&self, paths: &[&Path]) {
        for p in paths {
            let _ = std::fs::remove_file(p);
        }
    }

    pub fn get_random_filename(base: &Path, extension: &str) -> PathBuf {
        const HEX: &[u8] = b"0123456789abcdefABCDEF";
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(7)
            ^ (std::process::id() as u64) << 32;
        let mut s = String::new();
        for _ in 0..8 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            s.push(HEX[(seed % HEX.len() as u64) as usize] as char);
        }
        let stem = base.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        base.parent().unwrap_or(Path::new("")).join(format!("{stem}.{s}.{extension}"))
    }

    pub fn round_image_corners(
        &mut self,
        image: &Path,
        commands: &[String],
        dimensions: Option<Dimensions>,
        radius: Num,
    ) -> PathBuf {
        let d = dimensions.unwrap_or_else(|| self.get_image_dimensions(image));
        let temp = Self::get_random_filename(image, "webp");
        let mut c = vec!["convert".to_string(), "-background none".into()];
        c.extend(commands.iter().cloned());
        c.extend([
            "-matte".to_string(),
            r"\(".into(),
            format!("-size {}x{}", d.width, d.height),
            "xc:none".into(),
            "-draw \"roundrectangle".into(),
            format!("0,0 {},{}", crate::pyfmt::fx(d.width.v(), 0), crate::pyfmt::fx(d.height.v(), 0)),
            format!("{},{}\"", crate::pyfmt::fx(radius.v(), 0), crate::pyfmt::fx(radius.v(), 0)),
            r"\)".into(),
            "-compose DstIn".into(),
            "-composite".into(),
            format!("\"{}\"", temp.display()),
        ]);
        self.run(&c);
        temp
    }

    /// Colours used most in an image, as rgb(...) strings.
    pub fn get_primary_colors(&mut self, image: &Path, colors: usize) -> Vec<String> {
        let (alpha_threshold, black_threshold, white_threshold) = (70, 40.0, 210.0);
        let histogram = self.run_get_output(
            &[
                "convert".to_string(),
                format!("\"{}\"", image.display()),
                r"-resize x300\>".into(),
                "-channel alpha".into(),
                format!("-threshold \"{alpha_threshold}%\""),
                "+channel".into(),
                format!("-colors {colors}"),
                "-format \"%c\"".into(),
                "histogram:info:".into(),
            ]
            .join(" "),
            false,
        );
        let r = re(r"^\s*(\d+):\s*\(([^)]+)\)");
        let mut list: Vec<(i64, String)> = Vec::new();
        for line in histogram.lines() {
            if let Some(c) = r.captures(line) {
                let vals: Result<Vec<f64>, _> = c[2].split(',').take(3).map(|v| v.trim().parse::<f64>()).collect();
                let Ok(vals) = vals else { continue };
                if vals.iter().all(|v| *v < black_threshold) || vals.iter().all(|v| *v > white_threshold) {
                    continue;
                }
                list.push((c[1].parse().unwrap_or(0), format!("rgb({})", &c[2])));
            }
        }
        list.sort_by(|a, b| b.0.cmp(&a.0));
        list.into_iter().take(colors).map(|c| c.1).collect()
    }
}

/// How many threads each ImageMagick may use (0 = its own choice); set while cards are being
/// made side by side
pub static THREADS_EACH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn run_process(args: &[String], timeout: Duration, workdir: Option<&Path>) -> (Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(&args[0]);
    if let Some(w) = workdir {
        cmd.current_dir(w);
    }
    cmd.args(&args[1..]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // several cards are made at once: each ImageMagick gets its share of the processor, at a
    // lower priority than the window, so the app stays smooth
    let threads = THREADS_EACH.load(std::sync::atomic::Ordering::Relaxed);
    if threads > 0 {
        cmd.env("MAGICK_THREAD_LIMIT", threads.to_string());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000 | 0x0000_4000); // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (Vec::new(), format!("couldn't start ImageMagick ({}): {e}", args[0]).into_bytes()),
    };
    let mut so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let t1 = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = so.read_to_end(&mut b);
        b
    });
    let t2 = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = se.read_to_end(&mut b);
        b
    });
    let start = Instant::now();
    // short checks at first (most commands – measuring text – take a few milliseconds), then
    // every 15 ms
    let mut nap = 1u64;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            Ok(None) => {
                std::thread::sleep(Duration::from_millis(nap));
                nap = (nap * 2).min(15);
            }
            Err(_) => break,
        }
    }
    if std::env::var_os("FTC_TIMES").is_some() {
        let line: String = args.iter().skip(1).map(|a| a.as_str()).collect::<Vec<_>>().join(" ");
        eprintln!("[im {:>5} ms] {}", start.elapsed().as_millis(), line.chars().take(std::env::var("FTC_TIMES").ok().and_then(|v| v.parse().ok()).unwrap_or(160)).collect::<String>());
    }
    (t1.join().unwrap_or_default(), t2.join().unwrap_or_default())
}

/// Options whose next word is their value (never a picture)
const TAKES_VALUE: &[&str] = &[
    "-font", "-fill", "-stroke", "-background", "-annotate", "-bordercolor", "-mattecolor", "-undercolor",
    "-define", "-format", "-size", "-gravity", "-compose", "-pointsize", "-kerning", "-family", "-weight",
    "-interline-spacing", "-interword-spacing", "-strokewidth", "-resize", "-extent", "-crop", "-geometry",
    "-draw", "-distort", "+distort", "-colorspace", "-alpha", "-blur", "-modulate", "-quality", "-density",
    "-fx", "-evaluate", "-channel", "-level", "-shadow", "-rotate", "-sigmoidal-contrast", "-sampling-factor",
    "-profile", "+profile", "-set", "-border", "-shave", "-transparent", "-opaque", "-fuzz", "-motion-blur",
    "-gaussian-blur", "-vignette", "-tint", "-colorize", "-brightness-contrast", "-gamma", "-threshold",
    "-repage", "-page", "-scale", "-sample", "-thumbnail", "-swirl", "-implode", "-wave", "-roll", "-chop",
    "-splice", "-frame", "-raise", "-composite-geometry", "-clut", "-negate-channel", "-dissolve", "-blend",
    "-label", "-depth", "-type", "-units", "-virtual-pixel", "-interpolate", "-filter", "-direction",
    "-stretch", "-style", "-align", "-encoding", "-dither", "-colors", "-posterize", "-sharpen", "-unsharp",
    "-adaptive-blur", "-spread", "-paint", "-charcoal", "-emboss", "-edge", "-statistic", "-morphology",
    "-trim-fuzz", "-write", "-delete", "-swap", "-flatten-color", "-matte-color", "-linewidth", "-tile",
    "-texture", "-region", "-lat", "-white-threshold", "-black-threshold", "-level-colors", "+level-colors",
    "-sparse-color", "-function", "-auto-level-channel", "-shear", "-affine", "-transform-matrix", "-pointsize-scale",
];

/// The words that make a picture: `xc:`, `label:` and the like, a picture file, or a clone.
fn makes_picture(args: &[String], i: usize) -> bool {
    let t = args[i].as_str();
    if t == "-clone" || t == "+clone" || t == "-duplicate" || t == "+duplicate" {
        return true;
    }
    let is_option = (t.starts_with('-') || t.starts_with('+'))
        && t.len() > 1
        && !t[1..].starts_with(|c: char| c.is_ascii_digit() || c == '.');
    if is_option || t == "(" || t == ")" {
        return false;
    }
    if i > 0 && TAKES_VALUE.contains(&args[i - 1].as_str()) {
        return false;
    }
    let lower = t.to_lowercase();
    let spec = lower.find(':').map(|p| p > 1 && lower[..p].chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).unwrap_or(false);
    spec || [".png", ".jpg", ".jpeg", ".webp", ".gif", ".tif", ".tiff", ".svg", ".bmp"].iter().any(|e| lower.ends_with(e))
}

/// TitleCardMaker's commands as ImageMagick 6.9.12 took them, made acceptable to newer, stricter
/// versions without changing what they draw: picture-less `( … )` groups lose their brackets, and
/// a text measurement (drawn onto `null:`) gets a blank 1-pixel picture to draw on.
pub fn for_strict_imagemagick(args: Vec<String>) -> Vec<String> {
    // TitleCardMaker's commands were written for a shell: `2>&1` is a redirect, not a file name
    // (stderr is collected here anyway)
    let mut args: Vec<String> = args.into_iter().filter(|a| a != "2>&1").collect();
    args = drop_empty_groups(args);
    if args.last().map(|a| a == "null:").unwrap_or(false) {
        if let Some(first) = args.iter().position(|a| a == "-annotate") {
            if !(0..first).any(|i| makes_picture(&args, i)) {
                args.insert(first, "xc:".into());
            }
        }
    }
    args
}

/// TitleCardMaker sometimes draws text inside `( … )` with no picture in the group (Olivier's
/// title and its outline). ImageMagick 6.9.12 drew it onto the picture before the group; newer
/// ImageMagick 6 and 7 stop with "no images found". Leaving out the brackets of a group that
/// makes no picture keeps what it drew and works with every version.
pub fn drop_empty_groups(args: Vec<String>) -> Vec<String> {
    let mut open: Vec<(usize, bool)> = Vec::new(); // (index of "(", has a picture)
    let mut remove = std::collections::HashSet::new();
    for i in 0..args.len() {
        match args[i].as_str() {
            "(" => open.push((i, false)),
            ")" => {
                if let Some((start, has)) = open.pop() {
                    if has {
                        if let Some(parent) = open.last_mut() {
                            parent.1 = true;
                        }
                    } else {
                        remove.insert(start);
                        remove.insert(i);
                    }
                }
            }
            _ => {
                if makes_picture(&args, i) {
                    if let Some(g) = open.last_mut() {
                        g.1 = true;
                    }
                }
            }
        }
    }
    if remove.is_empty() {
        return args;
    }
    args.into_iter().enumerate().filter(|(i, _)| !remove.contains(i)).map(|(_, a)| a).collect()
}
