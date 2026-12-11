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
        Magick { executable, timeout: Duration::from_secs(60), history: Vec::new(), filter: None, workdir: None }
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
