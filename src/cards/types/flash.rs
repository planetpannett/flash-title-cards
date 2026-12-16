//! Flash Title Cards' own styles (not in TitleCardMaker): Cinema, Split Panel, Glass Pill, Neon,
//! VHS, Big Number, Logo Magazine, Snapshot and Corner Title.
//!
//! Like TitleCardMaker's styles, each draws at 3200×1800 and is resized to the card size at the
//! end, and every option comes from the style's extras in styles.json.
use crate::cards::*;
use crate::magick::{escape_chars as esc, Magick};
use crate::pyfmt::f;

/// What every Flash style starts from
pub(super) struct Common {
    pub(super) b: Base,
    pub(super) font: Font,
    pub(super) env: Env,
    pub(super) title: String,
    pub(super) season: String,
    pub(super) episode: String,
    pub(super) series: String,
    pub(super) episode_number: i64,
}

impl Common {
    pub(super) fn new(a: &Args, env: &Env, default_color: &str, default_font: &str, upper_index: bool) -> Common {
        let b = Base::from_case(a, upper_index);
        let font = Font::from(a, default_color, &env.assets.join(default_font));
        Common {
            title: esc(&b.title_text),
            season: if b.hide_season_text { String::new() } else { esc(&b.season_text) },
            episode: if b.hide_episode_text { String::new() } else { esc(&b.episode_text) },
            series: esc(&a.s("series_name", "")),
            episode_number: a.i("episode_number", 1),
            b,
            font,
            env: env.clone(),
        }
    }

    pub(super) fn font(&self, rel: &str) -> String {
        q(&self.env.assets.join(rel))
    }

    /// "SEASON 1 · EPISODE 4", leaving out whichever is hidden
    pub(super) fn index(&self, sep: &str) -> String {
        match (self.season.is_empty(), self.episode.is_empty()) {
            (false, false) => format!("{}{sep}{}", self.season, self.episode),
            (false, true) => self.season.clone(),
            (true, false) => self.episode.clone(),
            (true, true) => String::new(),
        }
    }

    /// The source picture filling the card (or a blank card), blurred or greyscale if asked
    pub(super) fn base(&self) -> Cmds {
        let src = &self.b.source_file;
        let add = if !src.as_os_str().is_empty() && src.exists() {
            cmds![q(src)]
        } else {
            cmds![format!("-size {TITLE_CARD_SIZE}"), "xc:black"]
        };
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        cmds![add, resize_and_style(&st)]
    }

    /// The title's settings (font, size, spacing, colour) at `size` points
    pub(super) fn title_font(&self, size: f64, kerning: f64, interline: i64) -> Cmds {
        let fo = &self.font;
        cmds![
            format!("-font \"{}\"", fo.file),
            format!("-pointsize {}", f(size * fo.size)),
            format!("-kerning {}", f(self.kern(size, kerning))),
            format!("-interline-spacing {}", interline + fo.interline_spacing),
            format!("-interword-spacing {}", fo.interword_spacing),
        ]
    }

    /// The style's letter spacing `kerning` at `size` points, with Letter spacing applied:
    /// 1.0 leaves it alone; above or below 1.0 spreads or tightens the letters, even for a
    /// style that draws them with no spacing of its own
    pub(super) fn kern(&self, size: f64, kerning: f64) -> f64 {
        let k = self.font.kerning;
        kerning * k + (k - 1.0) * size * self.font.size * 0.06
    }

    /// Width and height of `text` as -annotate lays it out with `font` (lines, ascent, descent
    /// and line spacing, as ImageMagick measures them)
    pub(super) fn text_box(&self, m: &mut Magick, font: &Cmds, text: &str) -> (f64, f64) {
        if text.is_empty() {
            return (0.0, 0.0);
        }
        let interline = font
            .iter()
            .find_map(|c| c.strip_prefix("-interline-spacing ").and_then(|v| v.trim().parse::<i64>().ok()))
            .unwrap_or(0);
        let lines = text.split('\n').count() as i64;
        let mut c = font.clone();
        c.push(format!("-annotate +0+0 \"{text}\""));
        let d = m.get_text_dimensions(&c, None, crate::pyfmt::Num::I(interline), lines, false);
        (d.width.v(), d.height.v())
    }

    /// Height of the title as drawn with `font` (0 if there's no title)
    pub(super) fn title_height(&self, m: &mut Magick, font: &Cmds) -> f64 {
        self.text_box(m, font, &self.title).1
    }

    pub(super) fn finish(&self, m: &mut Magick, mut c: Cmds) {
        let mut cmd = cmds!["convert"];
        cmd.append(&mut c);
        cmd.extend(resize_output(&self.env));
        cmd.push(q(&self.b.card_file));
        m.run(&cmd);
    }
}

pub(super) fn hex_color(s: &str) -> String {
    format!("\"{s}\"")
}

// ------------------------------------------------------------------------------------------ Cinema

pub struct Cinema {
    c: Common,
    bar_height: i64,
    bar_color: String,
    episode_text_color: String,
    episode_text_font_size: f64,
    separator: String,
}

impl Cinema {
    pub fn new(a: &Args, env: &Env) -> Self {
        Cinema {
            c: Common::new(a, env, "white", "dictionary/Georgia Italic.ttf", true),
            bar_height: a.i("bar_height", 250),
            bar_color: a.s("bar_color", "black"),
            episode_text_color: a.s("episode_text_color", "#E5A00D"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            separator: a.s("separator", "·"),
        }
    }
}

impl Card for Cinema {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let h = self.bar_height.clamp(0, 900);
        let mut cmd = cmds![
            c.base(),
            format!("-fill {}", hex_color(&self.bar_color)),
            format!("-draw \"rectangle 0,0 3200,{h}\""),
            format!("-draw \"rectangle 0,{} 3200,1800\"", 1800 - h),
        ];
        let index = c.index(&format!("  {}  ", self.separator));
        if !index.is_empty() {
            cmd.extend(cmds![
                format!("-font {}", c.font("standard/Proxima Nova Semibold.otf")),
                format!("-fill {}", hex_color(&self.episode_text_color)),
                format!("-pointsize {}", f(50.0 * self.episode_text_font_size)),
                "-kerning 13",
                "-interword-spacing 0",
                "-gravity center",
                format!("-annotate +0{:+} \"{index}\"", -900 + h / 2),
            ]);
        }
        if !c.title.is_empty() {
            cmd.extend(c.title_font(103.0, 0.0, 0));
            cmd.extend(cmds![
                format!("-fill {}", hex_color(&c.font.color)),
                "-gravity center",
                format!("-annotate +0{:+} \"{}\"", 900 - h / 2 - c.font.vertical_shift, c.title),
            ]);
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ------------------------------------------------------------------------------------- Split Panel

pub struct SplitPanel {
    c: Common,
    panel_color: Option<String>,
    panel_width: i64,
    panel_side: String,
    number_toggle: bool,
    number_text: Option<String>,
    number_color: String,
    episode_text_color: String,
}

impl SplitPanel {
    pub fn new(a: &Args, env: &Env) -> Self {
        SplitPanel {
            c: Common::new(a, env, "white", "banner/Gill Sans Nova ExtraBold.ttf", true),
            panel_color: a.opt_s("panel_color").filter(|s| !s.trim().is_empty()),
            panel_width: a.i("panel_width", 1133),
            panel_side: a.s("panel_side", "left").to_lowercase(),
            number_toggle: a.b("number_toggle", true),
            number_text: a.opt_s("number_text"),
            number_color: a.s("number_color", "rgba(255,255,255,0.19)"),
            episode_text_color: a.s("episode_text_color", "white"),
        }
    }

    /// A colour from the episode picture: its average, darker and richer
    fn auto_color(&self, m: &mut Magick) -> String {
        let src = &self.c.b.source_file;
        if !src.exists() {
            return "#3A3F47".into();
        }
        let out = m.run_get_output(
            &format!("convert {} -resize 1x1! -modulate 60,140 -format \"#%[hex:u]\" info:", q(src)),
            true,
        );
        let hex = out.trim().chars().take(7).collect::<String>();
        if hex.len() == 7 && hex.starts_with('#') {
            hex
        } else {
            "#3A3F47".into()
        }
    }
}

impl Card for SplitPanel {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let color = self.panel_color.clone().unwrap_or_else(|| self.auto_color(m));
        let w = self.panel_width.clamp(400, 2400);
        let right = self.panel_side == "right";
        let pic_w = 3200 - w;
        let src = &c.b.source_file;
        let picture = if src.exists() {
            cmds![
                "(",
                q(src),
                format!("-resize {pic_w}x1800^"),
                "-gravity center",
                format!("-extent {pic_w}x1800"),
                ")",
            ]
        } else {
            cmds!["(", format!("-size {pic_w}x1800"), "xc:black", ")"]
        };
        let (pic_x, fade_x, fade_rot, text_x) = if right { (0, pic_w - 533, 90, pic_w + 133) } else { (w, w, -90, 133) };
        let gravity = "northwest";
        let mut cmd = cmds![
            format!("-size {TITLE_CARD_SIZE}"),
            format!("xc:{}", hex_color(&color)),
            picture,
            "-gravity northwest",
            format!("-geometry +{pic_x}+0"),
            "-composite",
            "(",
            "-size 1800x533",
            format!("gradient:{}-{}", hex_color(&color), hex_color(&format!("{color}00"))),
            format!("-rotate {fade_rot}"),
            ")",
            format!("-geometry +{fade_x}+0"),
            "-composite",
        ];
        if c.b.blur || c.b.grayscale {
            let st = Style { blur: c.b.blur, grayscale: c.b.grayscale, blur_profile: "0x60" };
            cmd.extend(resize_and_style(&st));
        }
        if self.number_toggle {
            let number = self.number_text.clone().unwrap_or_else(|| format!("{:02}", c.episode_number));
            cmd.extend(cmds![
                format!("-font {}", c.font("negative_space/Futura.ttc")),
                format!("-fill {}", hex_color(&self.number_color)),
                "-pointsize 867",
                "-kerning 0",
                format!("-gravity {gravity}"),
                format!("-annotate +{}+200 \"{}\"", text_x - 33, esc(&number)),
            ]);
        }
        let title_font = c.title_font(140.0, 0.0, -10);
        let title_h = c.title_height(m, &title_font).max(140.0);
        let top = 1067 + c.font.vertical_shift;
        let index = c.index(" · ");
        if !index.is_empty() {
            cmd.extend(cmds![
                format!("-font {}", c.font("standard/Proxima Nova Semibold.otf")),
                format!("-fill {}", hex_color(&self.episode_text_color)),
                "-pointsize 57",
                "-kerning 10",
                format!("-gravity {gravity}"),
                format!("-annotate +{text_x}+{top} \"{index}\""),
            ]);
        }
        if !c.title.is_empty() {
            cmd.extend(title_font);
            cmd.extend(cmds![
                format!("-fill {}", hex_color(&c.font.color)),
                format!("-gravity {gravity}"),
                format!("-annotate +{}+{} \"{}\"", text_x - 13, top + 83, c.title),
            ]);
        }
        let rule_y = top + 83 + title_h as i64 + 30;
        cmd.extend(cmds![
            format!("-fill {}", hex_color(&c.font.color)),
            format!("-draw \"rectangle {text_x},{rule_y} {},{}\"", text_x + 200, rule_y + 10),
        ]);
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------------- Glass Pill

pub struct GlassPill {
    c: Common,
    position: String,
    badge_text: Option<String>,
    badge_color: String,
    badge_text_color: String,
    badge_shape: String,
    glass_blur: i64,
    glass_darken: i64,
    episode_text_color: String,
    /// the style editor moves the whole pill
    move_x: i64,
    move_y: i64,
}

impl GlassPill {
    pub fn new(a: &Args, env: &Env) -> Self {
        GlassPill {
            c: Common::new(a, env, "white", "music/Gotham-Bold.otf", true),
            position: a.s("position", "lower left").to_lowercase(),
            badge_text: a.opt_s("badge_text"),
            badge_color: a.s("badge_color", "#E5A00D"),
            badge_text_color: a.s("badge_text_color", "#1A1300"),
            badge_shape: a.s("badge_shape", "circle").to_lowercase(),
            glass_blur: a.i("glass_blur", 37),
            glass_darken: a.i("glass_darken", 35),
            episode_text_color: a.s("episode_text_color", "rgba(255,255,255,0.8)"),
            move_x: a.i("move_x", 0),
            move_y: a.i("move_y", 0),
        }
    }
}

impl Card for GlassPill {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let index = c.index(" · ");
        let title_font = c.title_font(87.0, 0.0, -10);
        // the pill fits the longer of the two lines
        let (tw_w, tw_h) = c.text_box(m, &title_font, if c.title.is_empty() { " " } else { &c.title });
        let iw = if index.is_empty() {
            0.0
        } else {
            let f = cmds![
                format!("-font {}", c.font("standard/Proxima Nova Semibold.otf")),
                "-pointsize 43",
                "-kerning 7",
            ];
            c.text_box(m, &f, &index).0
        };
        let text_h = tw_h.max(87.0);
        let h = (text_h + if index.is_empty() { 0.0 } else { 60.0 } + 90.0).round() as i64;
        let w = (tw_w.max(iw) + 240.0 + 80.0).round().min(3000.0) as i64;
        let (left, bottom) = (117, 117);
        let right = self.position.contains("right");
        let upper = self.position.contains("upper");
        let x0 = (if right { 3200 - left - w } else { left } + self.move_x).clamp(0, (3200 - w).max(0));
        let y0 = (if upper { bottom } else { 1800 - bottom - h } + self.move_y).clamp(0, (1800 - h).max(0));
        let (x1, y1) = (x0 + w, y0 + h);
        let r = (h / 2).min(125);
        let mut cmd = cmds![
            c.base(),
            "(",
            "+clone",
            format!("-blur 0x{}", self.glass_blur.clamp(0, 120)),
            "-fill black",
            format!("-colorize {}", self.glass_darken.clamp(0, 100)),
            ")",
            "(",
            format!("-size {TITLE_CARD_SIZE}"),
            "xc:black",
            "-fill white",
            format!("-draw \"roundrectangle {x0},{y0} {x1},{y1} {r},{r}\""),
            ")",
            "-composite",
            "-fill none",
            "-stroke \"rgba(255,255,255,0.25)\"",
            "-strokewidth 3",
            format!("-draw \"roundrectangle {x0},{y0} {x1},{y1} {r},{r}\""),
            "+stroke",
        ];
        // the badge
        let cx = x0 + 125;
        let cy = (y0 + y1) / 2;
        let badge = self.badge_text.clone().unwrap_or_else(|| format!("E{}", c.episode_number));
        let badge_draw = if self.badge_shape == "circle" || !crate::shapes::is_shape(&self.badge_shape) {
            format!("circle {cx},{cy} {cx},{}", cy + 62)
        } else {
            crate::shapes::polygon(&self.badge_shape, cx as f64 - 72.0, cy as f64 - 72.0, 144.0, 144.0).unwrap_or_default()
        };
        cmd.extend(cmds![
            format!("-fill {}", hex_color(&self.badge_color)),
            format!("-draw \"{badge_draw}\""),
            format!("-font {}", c.font("music/Gotham-Bold.otf")),
            format!("-fill {}", hex_color(&self.badge_text_color)),
            "-pointsize 50",
            "-kerning 0",
            "-gravity center",
            format!("-annotate {:+}{:+} \"{}\"", cx - 1600, cy - 900, esc(&badge)),
        ]);
        let tx = x0 + 240;
        let mut ty = y0 + 50;
        if !index.is_empty() {
            cmd.extend(cmds![
                format!("-font {}", c.font("standard/Proxima Nova Semibold.otf")),
                format!("-fill {}", hex_color(&self.episode_text_color)),
                "-pointsize 43",
                "-kerning 7",
                "-gravity northwest",
                format!("-annotate +{tx}+{ty} \"{index}\""),
            ]);
            ty += 60;
        }
        if !c.title.is_empty() {
            cmd.extend(title_font);
            cmd.extend(cmds![
                format!("-fill {}", hex_color(&c.font.color)),
                "-gravity northwest",
                format!("-annotate +{tx}+{} \"{}\"", ty + c.font.vertical_shift, c.title),
            ]);
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// -------------------------------------------------------------------------------------------- Neon

pub struct Neon {
    c: Common,
    glow_color: String,
    episode_text_color: String,
    glow_size: f64,
    tint_color: String,
    tint_strength: i64,
}

impl Neon {
    pub fn new(a: &Args, env: &Env) -> Self {
        Neon {
            c: Common::new(a, env, "#FF9FF8", "landscape/Geometos.ttf", true),
            glow_color: a.s("glow_color", "#FF3DF0"),
            episode_text_color: a.s("episode_text_color", "#5EF2FF"),
            glow_size: a.fl("glow_size", 1.0),
            tint_color: a.s("tint_color", "#0A0620"),
            tint_strength: a.i("tint_strength", 55),
        }
    }
}

impl Card for Neon {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let glow = |cmds_: Cmds, blur: f64| -> Cmds {
            cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none", cmds_, format!("-blur 0x{}", f(blur * self.glow_size)), ")", "-composite"]
        };
        let mut cmd = cmds![
            c.base(),
            format!("-fill {}", hex_color(&self.tint_color)),
            format!("-colorize {}", self.tint_strength.clamp(0, 100)),
        ];
        let y = 67 + c.font.vertical_shift;
        let title_h = c.title_height(m, &c.title_font(217.0, 0.0, 0)).max(200.0);
        if !c.title.is_empty() {
            let outline = |color: &str, width: f64| -> Cmds {
                let mut t = c.title_font(217.0, 0.0, 0);
                t.extend(cmds![
                    "-gravity center",
                    "-fill none",
                    format!("-stroke {}", hex_color(color)),
                    format!("-strokewidth {}", f(width * c.font.stroke_width.max(0.1))),
                    format!("-annotate +0{y:+} \"{}\"", c.title),
                ]);
                t
            };
            cmd.extend(glow(outline(&self.glow_color, 10.0), 23.0));
            cmd.extend(cmds!["(", format!("-size {TITLE_CARD_SIZE}"), "xc:none", outline(&c.font.color, 7.0), ")", "-composite"]);
        }
        let index = c.index(" · ");
        if !index.is_empty() {
            let text = cmds![
                format!("-font \"{}\"", c.font.file),
                "-pointsize 63",
                "-kerning 20",
                "-gravity center",
                format!("-fill {}", hex_color(&self.episode_text_color)),
                format!("-annotate +0{:+} \"{index}\"", y - (title_h / 2.0) as i64 - 70),
            ];
            cmd.extend(glow(text.clone(), 10.0));
            cmd.extend(text);
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------------------------------------------- VHS

pub struct Vhs {
    c: Common,
    play_text: String,
    counter_text: String,
    fringe: i64,
    scanlines: bool,
    grain: f64,
}

impl Vhs {
    pub fn new(a: &Args, env: &Env) -> Self {
        Vhs {
            c: Common::new(a, env, "white", "white_border/Arial_Bold.ttf", true),
            play_text: a.s("play_text", "PLAY ►"),
            counter_text: a.s("counter_text", "SP  -0:23:41"),
            fringe: a.i("fringe", 12),
            scanlines: a.b("scanlines", true),
            grain: a.fl("grain", 0.25),
        }
    }
}

impl Card for Vhs {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let d = self.fringe.clamp(0, 60);
        let mut cmd = cmds![
            c.base(),
            "-alpha off",
            "-modulate 100,80",
            "-separate",
            "(",
            "-clone 0",
            format!("-roll -{d}+0"),
            ")",
            "(",
            "-clone 2",
            format!("-roll +{d}+0"),
            ")",
            "-swap 0,3",
            "-swap 2,4",
            "-delete 3,4",
            "-combine",
            "-alpha off",
        ];
        if self.scanlines {
            // every third line darkened, as a multiply over the picture
            cmd.extend(cmds![
                "(",
                "-size 1920x1080",
                "pattern:horizontal3",
                "-fill gray70",
                "-opaque black",
                "-resize 3200x1800!",
                ")",
                "-compose multiply",
                "-composite",
                "-compose over",
            ]);
        }
        if self.grain > 0.0 {
            cmd.extend(cmds![format!("-attenuate {}", f(self.grain)), "+noise gaussian"]);
        }
        let fo = &c.font;
        let text = |size: f64, gravity: &str, x: i64, y: i64, s: &str| -> Cmds {
            cmds![
                format!("-font \"{}\"", fo.file),
                format!("-fill {}", hex_color(&fo.color)),
                "-stroke \"rgba(0,0,0,0.55)\"",
                "-strokewidth 3",
                format!("-pointsize {}", f(size * fo.size)),
                format!("-kerning {}", f(fo.kerning - 1.0)),
                format!("-gravity {gravity}"),
                format!("-annotate +{x}+{y} \"{s}\""),
            ]
        };
        if !self.play_text.is_empty() {
            cmd.extend(text(90.0, "northwest", 133, 117, &esc(&self.play_text)));
        }
        let index = c.index(" ");
        if !index.is_empty() {
            cmd.extend(text(90.0, "northeast", 133, 117, &index));
        }
        if !c.title.is_empty() {
            cmd.extend(cmds![
                format!("-interline-spacing {}", fo.interline_spacing),
                text(110.0, "southwest", 133, 183 + fo.vertical_shift, &c.title),
            ]);
        }
        if !self.counter_text.is_empty() {
            cmd.extend(text(63.0, "southwest", 133, 100, &esc(&self.counter_text)));
        }
        cmd.push("+stroke".into());
        c.finish(m, cmd);
        Ok(())
    }
}

// --------------------------------------------------------- Big Number and Corner Title (the same layout)

pub struct BigNumber {
    c: Common,
    show_number: bool,
    darken: i64,
    shadow: bool,
    number_text: Option<String>,
    number_side: String,
    number_color: String,
    number_size: f64,
    top_text: Option<String>,
    episode_text_color: String,
    episode_font: &'static str,
}

impl BigNumber {
    pub fn new(a: &Args, env: &Env) -> Self {
        BigNumber {
            c: Common::new(a, env, "white", "olivier/Montserrat-Bold.ttf", true),
            show_number: true,
            darken: a.i("darken", 35),
            shadow: a.b("shadow", false),
            number_text: a.opt_s("number_text"),
            number_side: a.s("number_side", "right").to_lowercase(),
            number_color: a.s("number_color", "rgba(255,255,255,0.22)"),
            number_size: a.fl("number_size", 1.0),
            top_text: a.opt_s("top_text"),
            episode_text_color: a.s("episode_text_color", "#E5A00D"),
            episode_font: "standard/Proxima Nova Semibold.otf",
        }
    }

    /// Corner Title: the same writing, no number and no darkening, with a soft shadow
    pub fn corner(a: &Args, env: &Env) -> Self {
        BigNumber {
            c: Common::new(a, env, "white", "olivier/Montserrat-Bold.ttf", true),
            show_number: false,
            darken: a.i("darken", 0),
            shadow: a.b("shadow", true),
            number_text: None,
            number_side: String::new(),
            number_color: String::new(),
            number_size: 1.0,
            top_text: a.opt_s("top_text"),
            episode_text_color: a.s("episode_text_color", "#F2B533"),
            episode_font: "music/Gotham-Bold.otf",
        }
    }
}

impl Card for BigNumber {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base()];
        if self.darken > 0 {
            cmd.extend(cmds!["-fill black", format!("-colorize {}", self.darken.clamp(0, 100))]);
        }
        if self.show_number {
            let number = self.number_text.clone().unwrap_or_else(|| c.episode_number.to_string());
            let gravity = if self.number_side == "left" { "west" } else { "east" };
            cmd.extend(cmds![
                format!("-font {}", c.font("negative_space/Futura.ttc")),
                format!("-fill {}", hex_color(&self.number_color)),
                format!("-pointsize {}", f(1500.0 * self.number_size)),
                "-kerning 0",
                format!("-gravity {gravity}"),
                format!("-annotate +117+100 \"{}\"", esc(&number)),
            ]);
        }
        let title_font = c.title_font(160.0, 0.0, -20);
        let title_y = 283 + c.font.vertical_shift;
        let title_h = c.title_height(m, &title_font).max(120.0);
        let top = self.top_text.clone().map(|t| esc(&t)).unwrap_or_else(|| {
            let season = c.season.clone();
            match (c.series.is_empty(), season.is_empty()) {
                (false, false) => format!("{}  ·  {}", c.series.to_uppercase(), season),
                (false, true) => c.series.to_uppercase(),
                (true, false) => season,
                (true, true) => String::new(),
            }
        });
        let top_y = title_y + title_h as i64 + 45;
        // the words, drawn twice when there's a shadow: blurred black first, then the colours
        let words = |fill_title: &str, fill_top: &str| -> Cmds {
            let mut w = vec![];
            if !c.title.is_empty() {
                w.extend(title_font.iter().cloned());
                w.extend(cmds![
                    format!("-fill {}", hex_color(fill_title)),
                    "-gravity southwest",
                    format!("-annotate +167+{title_y} \"{}\"", c.title),
                ]);
            }
            if !top.is_empty() {
                w.extend(cmds![
                    format!("-font {}", c.font(self.episode_font)),
                    format!("-fill {}", hex_color(fill_top)),
                    "-pointsize 50",
                    "-kerning 10",
                    "-interline-spacing 0",
                    "-gravity southwest",
                    format!("-annotate +173+{top_y} \"{top}\""),
                ]);
            }
            w
        };
        if self.shadow {
            cmd.extend(cmds![
                "(",
                format!("-size {TITLE_CARD_SIZE}"),
                "xc:none",
                words("black", "black"),
                "-blur 0x20",
                "-channel A",
                "-evaluate multiply 1.6",
                "+channel",
                ")",
                "-composite",
            ]);
        }
        cmd.extend(words(&c.font.color, &self.episode_text_color));
        c.finish(m, cmd);
        Ok(())
    }
}

// ----------------------------------------------------------------------------------- Logo Magazine

pub struct LogoMagazine {
    c: Common,
    logo: Option<PathBuf>,
    logo_size: f64,
    rule_color: String,
    issue_text: Option<String>,
    episode_text_color: String,
    gradient_strength: f64,
}

impl LogoMagazine {
    pub fn new(a: &Args, env: &Env) -> Self {
        LogoMagazine {
            c: Common::new(a, env, "white", "dictionary/Mencken-Std-Text-Extra-Bold.otf", false),
            logo: a.path("logo_file"),
            logo_size: a.fl("logo_size", 1.0),
            rule_color: a.s("rule_color", "white"),
            issue_text: a.opt_s("issue_text"),
            episode_text_color: a.s("episode_text_color", "white"),
            gradient_strength: a.fl("gradient_strength", 0.82),
        }
    }
}

impl Card for LogoMagazine {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let alpha = (self.gradient_strength.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut cmd = cmds![
            c.base(),
            "(",
            format!("-size {TITLE_CARD_SIZE}"),
            format!("gradient:\"#00000000\"-\"#000000{alpha:02x}\""),
            ")",
            "-composite",
        ];
        if let Some(l) = self.logo.as_ref().filter(|l| l.exists()) {
            cmd.extend(cmds![
                "(",
                q(l),
                "-trim",
                format!("-resize x{}", f(150.0 * self.logo_size)),
                format!(r"-resize 1400x\>"),
                ")",
                "-gravity northwest",
                "-geometry +150+133",
                "-composite",
            ]);
        }
        if !c.title.is_empty() {
            cmd.extend(c.title_font(200.0, 0.0, -30));
            cmd.extend(cmds![
                format!("-fill {}", hex_color(&c.font.color)),
                "-gravity southwest",
                format!("-annotate +150+{} \"{}\"", 217 + c.font.vertical_shift, c.title),
            ]);
        }
        cmd.extend(cmds![format!("-fill {}", hex_color(&self.rule_color)), "-draw \"rectangle 157,1606 3043,1610\""]);
        let index = c.index(", ");
        if !index.is_empty() {
            cmd.extend(cmds![
                format!("-font {}", c.font("dictionary/Georgia Italic.ttf")),
                format!("-fill {}", hex_color(&self.episode_text_color)),
                "-pointsize 57",
                "-kerning 0",
                "-interline-spacing 0",
                "-gravity southwest",
                format!("-annotate +157+100 \"{index}\""),
            ]);
        }
        let issue = self.issue_text.clone().unwrap_or_else(|| format!("No. {:02}", c.episode_number));
        if !issue.is_empty() {
            cmd.extend(cmds![
                format!("-font {}", c.font("standard/Proxima Nova Semibold.otf")),
                format!("-fill {}", hex_color(&self.episode_text_color)),
                "-pointsize 47",
                "-kerning 10",
                "-gravity southeast",
                format!("-annotate +157+107 \"{}\"", esc(&issue)),
            ]);
        }
        c.finish(m, cmd);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------- Snapshot

pub struct Snapshot {
    c: Common,
    angle: f64,
    frame_color: String,
    background_blur: i64,
    episode_text_color: String,
}

impl Snapshot {
    pub fn new(a: &Args, env: &Env) -> Self {
        Snapshot {
            c: Common::new(a, env, "#222222", "calligraphy/SlashSignature.ttf", true),
            angle: a.fl("angle", -4.0),
            frame_color: a.s("frame_color", "white"),
            background_blur: a.i("background_blur", 42),
            episode_text_color: a.s("episode_text_color", "white"),
        }
    }
}

impl Card for Snapshot {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let src = &c.b.source_file;
        let mut cmd = cmds![
            c.base(),
            format!("-blur 0x{}", self.background_blur.clamp(0, 150)),
            "-modulate 70",
        ];
        if src.exists() {
            let st = Style { blur: c.b.blur, grayscale: c.b.grayscale, blur_profile: "0x30" };
            let mut photo = cmds!["(", q(src), "-resize 2067x1163^", "-gravity center", "-extent 2067x1163"];
            if c.b.grayscale {
                photo.push("-colorspace gray".into());
            }
            if c.b.blur {
                photo.push(format!("-blur {}", st.blur_profile));
            }
            photo.extend(cmds![
                format!("-bordercolor {}", hex_color(&self.frame_color)),
                "-border 40x40",
                "-gravity south",
                format!("-background {}", hex_color(&self.frame_color)),
                "-splice 0x183",
            ]);
            if !c.title.is_empty() {
                let (tw, _) = c.text_box(m, &c.title_font(150.0, 0.0, 0), &c.title);
                let fit = if tw > 1950.0 { 1950.0 / tw } else { 1.0 };
                photo.extend(c.title_font(150.0 * fit, 0.0, 0));
                photo.extend(cmds![
                    format!("-fill {}", hex_color(&c.font.color)),
                    "-gravity south",
                    format!("-annotate +0+{} \"{}\"", 30 + c.font.vertical_shift, c.title),
                ]);
            }
            photo.extend(cmds![
                "-background none",
                format!("-rotate {}", f(self.angle)),
                "(",
                "+clone",
                "-background black",
                "-shadow 60x30+23+30",
                ")",
                "+swap",
                "-background none",
                "-layers merge",
                "+repage",
                ")",
                "-gravity center",
                "-geometry +0-17",
                "-composite",
            ]);
            cmd.extend(photo);
        }
        let index = c.index(" · ");
        if !index.is_empty() {
            cmd.extend(cmds![
                format!("-font {}", c.font("standard/Proxima Nova Semibold.otf")),
                format!("-fill {}", hex_color(&self.episode_text_color)),
                "-pointsize 47",
                "-kerning 10",
                "-gravity southeast",
                format!("-annotate +117+83 \"{index}\""),
            ]);
        }
        c.finish(m, cmd);
        Ok(())
    }
}
