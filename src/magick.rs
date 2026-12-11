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
}

/// Moves one piece of a card's text (the title, or the season and episode text) by a number of
/// pixels on the 3200×1800 canvas, whichever way the style lines it up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextMove {
    /// what the text says, one entry per thing to match (lines of the title, season text, …)
    pub texts: Vec<String>,
    /// how to match: true = the drawn text must be one of `texts` (or a line of one);
    /// false = the drawn text only has to contain one of them
    pub whole: bool,
    pub dx: i64,
    pub dy: i64,
}

fn plain(s: &str) -> String {
    s.replace('\\', "").trim().to_lowercase()
}

impl TextMove {
    fn matches(&self, drawn: &str) -> bool {
        let d = plain(drawn);
        if d.is_empty() {
            return false;
        }
        self.texts.iter().map(|t| plain(t)).filter(|t| !t.is_empty()).any(|t| {
            if self.whole {
                d == t || (!d.contains('\n') && t.split('\n').any(|line| line.trim() == d))
                    || d.split('\n').all(|line| line.trim().is_empty() || t.split('\n').any(|l| l.trim() == line.trim()))
            } else {
                // the season and episode text, or a piece of it drawn on its own ("EPISODE", "FOUR")
                d.contains(&t) || (d.chars().filter(|c| c.is_alphanumeric()).count() >= 3 && t.contains(&d))
            }
        })
    }
}

/// Shift moved text. Text drawn straight onto the card has its `-annotate` offset changed; text
/// drawn in a `( … )` group of its own (a label, or text with its box or glow) is moved as a whole,
/// by the offset the group is laid on the card with. With east gravity ImageMagick counts x from
/// the right, and with south gravity y from the bottom, so those offsets go the other way.
pub fn apply_moves(args: Vec<String>, moves: &[TextMove]) -> Vec<String> {
    let active: Vec<&TextMove> = moves.iter().filter(|m| m.dx != 0 || m.dy != 0).collect();
    if active.is_empty() {
        return args;
    }
    // which move (if any) each drawn text belongs to
    let text_at = |i: usize| -> Option<usize> {
        let a = args[i].as_str();
        let drawn = if i > 1 && args[i - 2] == "-annotate" {
            Some(a)
        } else {
            ["label:", "caption:", "text:"].iter().find_map(|p| a.strip_prefix(p))
        };
        let d = drawn?;
        moves.iter().position(|m| (m.dx != 0 || m.dy != 0) && m.matches(d))
    };
    let n = args.len();
    let mut layer_of: Vec<Option<usize>> = vec![None; n];
    for (i, slot) in layer_of.iter_mut().enumerate() {
        *slot = text_at(i);
    }
    // groups: ( start, end ) with the layers drawn inside and whether they read a picture file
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
    // groups moved whole: the outermost groups whose text is all one layer, with no picture file
    let mut whole: Vec<(usize, usize, usize)> = Vec::new(); // (open, close, move)
    let mut i = 0;
    while i < n {
        if args[i] == "(" && close[i] != usize::MAX {
            let c = close[i];
            let mut layers: Vec<usize> = (i..c).filter_map(|k| layer_of[k]).collect();
            layers.sort();
            layers.dedup();
            if layers.len() == 1 && !(i..c).any(reads_file) {
                whole.push((i, c, layers[0]));
                i = c + 1;
                continue;
            }
            if layers.is_empty() {
                i = c + 1;
                continue;
            }
        }
        i += 1;
    }
    let inside_whole = |k: usize| whole.iter().any(|(o, c, _)| k > *o && k < *c);
    let geo = re(r"^(.*?)([+-]\d+(?:\.\d+)?)([+-]\d+(?:\.\d+)?)$");
    let shift = |g: &str, gravity: &str, mv: &TextMove| -> String {
        let sx = if gravity.contains("east") { -1 } else { 1 };
        let sy = if gravity.starts_with("south") { -1 } else { 1 };
        let (head, x, y) = match geo.captures(g) {
            Some(c) => (c[1].to_string(), c[2].parse::<f64>().unwrap_or(0.0), c[3].parse::<f64>().unwrap_or(0.0)),
            None => (g.to_string(), 0.0, 0.0),
        };
        let num = |v: f64| if v.fract() == 0.0 { format!("{:+}", v as i64) } else { format!("{v:+}") };
        format!("{head}{}{}", num(x + (sx * mv.dx) as f64), num(y + (sy * mv.dy) as f64))
    };
    let mut out: Vec<String> = Vec::with_capacity(n + 4);
    let mut gravity = String::from("northwest");
    let mut pending: Option<usize> = None; // a whole group waiting for its -composite
    let mut k = 0;
    while k < n {
        let a = args[k].clone();
        match a.as_str() {
            "-gravity" if k + 1 < n => gravity = args[k + 1].to_lowercase(),
            "+gravity" => gravity = "northwest".into(),
            _ => {}
        }
        if a == "-annotate" && k + 2 < n && !inside_whole(k) {
            if let Some(m) = layer_of[k + 2] {
                out.push(a);
                out.push(shift(&args[k + 1], &gravity, &moves[m]));
                out.push(args[k + 2].clone());
                k += 3;
                continue;
            }
        }
        if let Some(m) = pending {
            if a == "-geometry" && k + 1 < n {
                out.push(a);
                out.push(shift(&args[k + 1], &gravity, &moves[m]));
                pending = None;
                k += 2;
                continue;
            }
            if a == "-composite" {
                out.push("-geometry".into());
                out.push(shift("+0+0", &gravity, &moves[m]));
                pending = None;
            } else if a == "(" || a.ends_with("-append") || a == "-layers" || a == "-flatten" || a == "-mosaic" {
                // laid out some other way: leave it where it is
                pending = None;
            }
        }
        if let Some((_, _, m)) = whole.iter().find(|(_, c, _)| *c == k) {
            pending = Some(*m);
        }
        out.push(a);
        k += 1;
    }
    out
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
        Magick { executable, timeout: Duration::from_secs(60), history: Vec::new(), filter: None, workdir: None, moves: Vec::new() }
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
        let args = apply_moves(args, &self.moves);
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

fn run_process(args: &[String], timeout: Duration, workdir: Option<&Path>) -> (Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(&args[0]);
    if let Some(w) = workdir {
        cmd.current_dir(w);
    }
    cmd.args(&args[1..]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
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
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(_) => break,
        }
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
