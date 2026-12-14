//! Shape – a shape outline (circle, diamond, square, triangle) wrapped around the title.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fx, fxs, splitlines, Num};
use std::cell::Cell;

/// TitleCardMaker's shapes, drawn its way (with the outline broken where the title crosses it)
const TCM_SHAPES: [&str; 5] = ["circle", "diamond", "square", "down triangle", "up triangle"];

fn tan60() -> f64 {
    (60.0 * std::f64::consts::PI / 180.0).tan()
}

pub struct Shape {
    b: Base,
    font: Font,
    font_interline_spacing: i64,
    hide_shape: bool,
    italicize_season_text: bool,
    omit_gradient: bool,
    season_text_color: String,
    season_text_font_size: f64,
    above: bool,
    shape: String,
    shape_color: String,
    shape_inset: i64,
    shape_stroke_color: String,
    shape_stroke_width: f64,
    shape_width: i64,
    stroke_color: String,
    text_position: String,
    length: f64,
    title_dims: Cell<Option<(Num, Num)>>,
    /// where the title starts (worked out when the title is laid out)
    title_x: Cell<Option<f64>>,
    env: Env,
    r: PathBuf,
}

fn select_shape(s: &str) -> String {
    let pick = |opts: &[String]| -> String {
        let i = ((random_unit() * opts.len() as f64) as usize).min(opts.len() - 1);
        opts[i].clone()
    };
    let s = s.trim().to_lowercase();
    if s == "random" {
        return pick(&crate::shapes::NAMES.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    }
    if let Some(list) = s.strip_prefix("random[").and_then(|r| r.strip_suffix(']')) {
        let opts: Vec<String> = list.split(',').map(|x| x.trim().to_string()).filter(|x| crate::shapes::is_shape(x) || crate::symbols::is_symbol(x)).collect();
        if !opts.is_empty() {
            return pick(&opts);
        }
    }
    s
}

impl Shape {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("shape");
        let mut b = Base::from_case(a, false);
        if !b.hide_episode_text {
            b.title_text = format!("{} {}", b.episode_text, b.title_text);
        }
        let shape = select_shape(&a.s("shape", "diamond"));
        let base_len = match shape.as_str() {
            "circle" => 175.0,
            "diamond" => 200.0,
            "square" => 150.0,
            "down triangle" | "up triangle" => 225.0,
            _ => 180.0,
        };
        let mut length = base_len * a.fl("shape_size", 1.0);
        length *= 1.0 + (0.30 * (splitlines(&b.title_text).len() as f64 - 1.0));
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        let font = Font::from(a, "white", &r.join("Golca Extra Bold.ttf"));
        let shape_color = a.s("shape_color", "skyblue");
        Shape {
            font_interline_spacing: -30 + font.interline_spacing,
            hide_shape: a.b("hide_shape", false),
            italicize_season_text: a.b("italicize_season_text", false),
            omit_gradient: a.b("omit_gradient", false),
            season_text_color: a.opt_s("season_text_color").unwrap_or_else(|| shape_color.clone()),
            season_text_font_size: a.fl("season_text_font_size", 1.0),
            above: a.s("season_text_position", "below") == "above",
            shape,
            shape_color,
            shape_inset: a.i("shape_inset", 75),
            shape_stroke_color: a.s("shape_stroke_color", "black"),
            shape_stroke_width: a.fl("shape_stroke_width", 0.0),
            shape_width: a.i("shape_width", 8),
            stroke_color: a.s("stroke_color", "black"),
            text_position: a.s("text_position", "lower left"),
            length,
            title_dims: Cell::new(None),
            title_x: Cell::new(None),
            font,
            env: env.clone(),
            b,
            r,
        }
    }

    fn has(&self, s: &str) -> bool {
        self.text_position.contains(s)
    }
    /// One of the shapes TitleCardMaker doesn't have, drawn as a whole outline
    fn extra_shape(&self) -> bool {
        !TCM_SHAPES.contains(&self.shape.as_str())
    }
    fn tri(&self) -> bool {
        self.shape.contains("triangle")
    }
    fn shape_height(&self) -> f64 {
        if self.tri() { self.length * tan60() } else { self.length * 2.0 }
    }

    fn gradient(&self) -> Cmds {
        if self.omit_gradient {
            return vec![];
        }
        let half = f((WIDTH - HEIGHT) as f64 / 2.0);
        let (rotation, geometry) = if self.has("lower") {
            (0, "+0+0".to_string())
        } else if self.has("upper") {
            (180, "+0+0".to_string())
        } else if self.has("left") {
            (90, format!("-{half}+0"))
        } else {
            (270, format!("+{half}+0"))
        };
        cmds![
            stack(cmds![q(&self.env.reference("overline").join("small_gradient.png")), format!("-rotate {rotation}")]),
            format!("-geometry {geometry}"),
            "-composite",
        ]
    }

    fn base_title(&self, x: f64, y: f64, gravity: &str) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        cmds![
            format!("-font \"{}\"", fo.file),
            format!("-interline-spacing {}", self.font_interline_spacing),
            format!("-interword-spacing {}", fo.interword_spacing),
            format!("-pointsize {}", fx(125.0 * fo.size, 1)),
            format!("-fill \"{}\"", fo.color),
            "+stroke",
            format!("-stroke \"{}\"", self.stroke_color),
            format!("-strokewidth {}", fx(4.0 * fo.stroke_width, 1)),
            format!("-gravity {gravity}"),
            format!("-annotate {}{}", fxs(x, 0), fxs(y, 0)),
        ]
    }

    fn dims(&self, m: &mut Magick) -> (f64, f64) {
        if self.b.title_text.is_empty() {
            return (0.0, 0.0);
        }
        if let Some((w, h)) = self.title_dims.get() {
            return (w.v(), h.v());
        }
        let d = m.get_text_dimensions(
            &cmds![self.base_title(300.0, 200.0, "west"), format!("\"{}\"", self.b.title_text)],
            None,
            Num::I(self.font_interline_spacing),
            splitlines(&self.b.title_text).len() as i64,
            false,
        );
        let h = d.height.add(Num::I(10));
        self.title_dims.set(Some((d.width, h)));
        (d.width.v(), h.v())
    }

    fn title(&self, m: &mut Magick) -> Cmds {
        let t = &self.b.title_text;
        if t.is_empty() {
            return vec![];
        }
        let center: String = if t.chars().count() <= 3 {
            t.clone()
        } else if self.text_position.ends_with("left") {
            let first = t.split(' ').next().unwrap_or("");
            let re = regex::Regex::new(r"^(\d+)\.?").unwrap();
            match re.captures(first) {
                Some(c) => c[1].to_string(),
                None => t.chars().next().unwrap().to_string(),
            }
        } else {
            let last = t.split(' ').last().unwrap_or("");
            if t.contains(' ') && last.chars().count() <= 3 {
                last.to_string()
            } else {
                t.chars().last().unwrap().to_string()
            }
        };
        let w = m
            .get_text_dimensions(
                &cmds![self.base_title(300.0, 200.0, "west"), format!("\"{center}\"")],
                None,
                Num::I(self.font_interline_spacing),
                1,
                false,
            )
            .width
            .v();
        let x = self.shape_inset as f64 + self.length - (w / 2.0);
        self.title_x.set(Some(x));
        let gravity = if self.has("left") { "west" } else { "east" };
        let sh = if self.tri() { (self.length * tan60()) / 2.0 } else { self.length };
        let mut y = if self.has("upper") {
            -(HEIGHT as f64 / 2.0) + self.shape_inset as f64 + sh
        } else if self.has("lower") {
            (HEIGHT as f64 / 2.0) - self.shape_inset as f64 - sh
        } else {
            0.0
        };
        y += -5.0 + self.font.vertical_shift as f64;
        if self.shape == "down triangle" {
            y -= self.length * tan60() / 6.0;
        } else if self.shape == "up triangle" {
            y += self.length * tan60() / 6.0;
        }
        cmds![self.base_title(x, y, gravity), format!("\"{t}\"")]
    }

    fn index_y(&self, m: &mut Magick) -> f64 {
        let (inset, h) = (self.shape_inset as f64, HEIGHT as f64);
        let sh = self.shape_height();
        let mut y = if self.has("upper") {
            if self.above { h - inset - sh / 2.0 } else { inset + sh / 2.0 }
        } else if self.has("lower") {
            if self.above { inset + sh / 2.0 } else { h - inset - sh / 2.0 }
        } else {
            h / 2.0
        };
        if self.shape == "down triangle" {
            y += if self.above { sh / 6.0 } else { -sh / 6.0 };
        } else if self.shape == "up triangle" {
            y += if self.above { -sh / 6.0 } else { sh / 6.0 };
        }
        y += self.font.vertical_shift as f64;
        y += self.dims(m).1 / 2.0;
        y - 20.0
    }

    fn index_x(&self, m: &mut Magick) -> f64 {
        let sh = self.shape_height() / 3.0;
        let half = self.dims(m).1 / 2.0;
        let x = self.shape_inset as f64 + (self.length * 2.0) + 30.0;
        match self.shape.as_str() {
            "circle" => {
                let dy = half + 10.0;
                let ratio = dy / self.length;
                let theta = if (-1.0..=1.0).contains(&ratio) { ratio.asin() } else { 90.0 };
                let dx = dy / theta.tan();
                x - (self.length - dx)
            }
            "diamond" => x - (half + 10.0),
            "square" => x,
            "down triangle" => {
                let dy = if self.above { sh - half + 20.0 - 55.0 } else { sh + half - 20.0 + 55.0 };
                x - (dy / tan60())
            }
            "up triangle" => {
                let dy = if self.above { sh + half - 20.0 + 55.0 } else { sh - half + 20.0 - 55.0 };
                x - (dy / tan60())
            }
            _ => x,
        }
    }

    fn index(&self, m: &mut Magick) -> Cmds {
        if self.b.hide_season_text {
            return vec![];
        }
        let (x, y) = (self.index_x(m), self.index_y(m));
        let mut gravity = (if self.above { "south" } else { "north" }).to_string();
        gravity += if self.has("left") { "west" } else { "east" };
        let file = if self.italicize_season_text { self.r.join("Golca Bold Italic.ttf") } else { self.r.join("Golca Bold.ttf") };
        cmds![
            format!("-font {}", q(&file)),
            format!("-pointsize {}", f(75.0 * self.season_text_font_size)),
            format!("-fill \"{}\"", self.season_text_color),
            "-strokewidth 2",
            format!("-gravity {gravity}"),
            format!("-annotate {}{} \"{}\"", fxs(x, 0), fxs(y, 0), self.b.season_text),
        ]
    }

    fn line_length(&self, m: &mut Magick) -> f64 {
        let (w, h) = self.dims(m);
        if w < self.length {
            self.length
        } else {
            self.length - (h / 2.0) - 10.0
        }
    }

    fn translation(&self, left: bool) -> String {
        let x = if left { self.shape_inset as f64 } else { (WIDTH - self.shape_inset) as f64 };
        let y = if self.has("upper") {
            self.shape_inset as f64 + self.shape_height()
        } else if self.has("lower") {
            (HEIGHT - self.shape_inset) as f64
        } else {
            (HEIGHT as f64 + self.shape_height()) / 2.0
        };
        Coord::new(x, y).s()
    }

    fn shape_cmds(&self, m: &mut Magick, left: bool) -> Cmds {
        let l = self.length;
        let ls = f(l);
        let tr = format!("\"translate {}", self.translation(left));
        let (tw, th) = self.dims(m);
        match self.shape.as_str() {
            "circle" => {
                let (x, y) = if tw < l {
                    (2.0 * l, 0.0)
                } else {
                    let y = if left { (th / 2.0 + 10.0).min(l) } else { th / 2.0 + 10.0 };
                    let ratio = y / l;
                    let theta = if (-1.0..=1.0).contains(&ratio) { ratio.asin() } else { 90.0 };
                    (l + (l * theta.cos()), y)
                };
                if left {
                    cmds![
                        tr,
                        format!("path 'M 0,-{ls}"),
                        format!("a {ls},{ls} 0 0 1 {},-{}", fxs(x, 1), fx(y, 1)),
                        format!("M 0,-{ls}"),
                        format!("a {ls},{ls} 0 0 0 {},+{}", fxs(x, 1), fx(y, 1)),
                        "'\"",
                    ]
                } else {
                    cmds![
                        tr,
                        format!("path 'M 0,-{ls}"),
                        format!("a {ls},{ls} 0 0 0 -{},-{}", fx(x, 1), fx(y, 1)),
                        format!("M 0,-{ls}"),
                        format!("a {ls},{ls} 0 0 1 -{},+{}", fx(x, 1), fx(y, 1)),
                        "'\"",
                    ]
                }
            }
            "diamond" => {
                let ll = f(self.line_length(m));
                let s = if left { "" } else { "-" };
                cmds![
                    tr,
                    format!("path 'M 0,-{ls}"),
                    format!("l {s}{ls},-{ls}"),
                    format!("l {s}{ll},{ll}"),
                    format!("M 0,-{ls}"),
                    format!("l {s}{ls},{ls}"),
                    format!("l {s}{ll},-{ll}"),
                    "'\"",
                ]
            }
            "square" => {
                let ll = f(self.line_length(m));
                let l2 = f(l * 2.0);
                let s = if left { "" } else { "-" };
                cmds![
                    tr,
                    "path 'M 0,0",
                    format!("l 0,-{l2}"),
                    format!("l {s}{l2},0"),
                    format!("l 0,{ll}"),
                    "M 0,0",
                    format!("l {s}{l2},0"),
                    format!("l 0,-{ll}"),
                    "'\"",
                ]
            }
            tri => {
                let height = l * tan60();
                let hs = f(height);
                let l2 = f(l * 2.0);
                let down = tri == "down triangle";
                let (bx, by, tx, ty) = if tw < l {
                    (Num::I(0), Num::I(0), Num::F(l), Num::F(height))
                } else if down {
                    let by = (height * 2.0 / 3.0) - (th / 2.0);
                    let ty = (height / 3.0) - (th / 2.0);
                    (Num::F(by / tan60()), Num::F(by), Num::F(ty / tan60()), Num::F(ty))
                } else {
                    let by = (height / 3.0) - (th / 2.0);
                    let ty = (height * 2.0 / 3.0) - (th / 2.0);
                    (Num::F(by / tan60()), Num::F(by), Num::F(ty / tan60()), Num::F(ty))
                };
                let (bx, by, tx, ty) = (bx.v(), by.v(), tx.v(), ty.v());
                match (down, left) {
                    (true, true) => cmds![
                        tr,
                        format!("path 'M 0,-{hs}"),
                        format!("l +{l2},0"),
                        format!("l -{},{}", fx(tx, 1), fxs(ty, 1)),
                        format!("M 0,-{hs}"),
                        format!("l {ls},{hs}"),
                        format!("l {},-{}", fxs(bx, 1), fx(by, 1)),
                        "'\"",
                    ],
                    (true, false) => cmds![
                        tr,
                        format!("path 'M 0,-{hs}"),
                        format!("l -{l2},0"),
                        format!("l +{},+{}", fx(tx, 1), fx(ty, 1)),
                        format!("M 0,-{hs}"),
                        format!("l -{ls},+{hs}"),
                        format!("l -{},-{}", fx(bx, 1), fx(by, 1)),
                        "'\"",
                    ],
                    (false, true) => cmds![
                        tr,
                        "path 'M 0,0",
                        format!("l +{l2},0"),
                        format!("l -{},-{}", fx(bx, 1), fx(by, 1)),
                        "M 0,0",
                        format!("l {ls},-{hs}"),
                        // (no space before the closing quote, as in TitleCardMaker)
                        format!("l +{},+{}'\"", fx(tx, 1), fx(ty, 1)),
                    ],
                    (false, false) => cmds![
                        tr,
                        "path 'M 0,0",
                        format!("l -{l2},0"),
                        format!("l +{},-{}", fx(bx, 1), fx(by, 1)),
                        "M 0,0",
                        format!("l -{ls},-{hs}"),
                        format!("l -{},+{}", fx(tx, 1), fx(ty, 1)),
                        "'\"",
                    ],
                }
            }
        }
    }

    fn shapes(&self, m: &mut Magick) -> Cmds {
        if self.hide_shape {
            return vec![];
        }
        if self.extra_shape() {
            return self.whole_shape(m);
        }
        let sc = self.shape_cmds(m, self.has("left"));
        let stroke = if self.shape_stroke_width > 0.0 {
            cmds![
                "-fill none",
                format!("-stroke \"{}\"", self.shape_stroke_color),
                format!("-strokewidth {}", f(self.shape_width as f64 + self.shape_stroke_width)),
                "-draw",
                sc.clone(),
            ]
        } else {
            vec![]
        };
        cmds![stroke, "-fill none", format!("-stroke \"{}\"", self.shape_color), format!("-strokewidth {}", self.shape_width), "-draw", sc]
    }
}

impl Shape {
    /// The shapes TitleCardMaker doesn't have: the whole outline, with a gap cut where the
    /// title runs across it
    fn whole_shape(&self, m: &mut Magick) -> Cmds {
        let size = self.length * 2.0;
        let left = self.has("left");
        let x0 = if left { self.shape_inset as f64 } else { WIDTH as f64 - self.shape_inset as f64 - size };
        let bottom = if self.has("upper") {
            self.shape_inset as f64 + size
        } else if self.has("lower") {
            (HEIGHT - self.shape_inset) as f64
        } else {
            (HEIGHT as f64 + size) / 2.0
        };
        // a shape, or one of the symbols (drawn as lines)
        let poly = if crate::shapes::is_shape(&self.shape) {
            crate::shapes::polygon(&self.shape, x0, bottom - size, size, size)
        } else {
            crate::symbols::mvg(&self.shape, x0, bottom - size, size).map(|d| format!("stroke-linecap round stroke-linejoin round {d}"))
        };
        let Some(poly) = poly else { return vec![] };
        let mut layer = cmds!["(", format!("-size {}x{}", WIDTH, HEIGHT), "xc:none", "-fill none"];
        if self.shape_stroke_width > 0.0 {
            layer.extend(cmds![
                format!("-stroke \"{}\"", self.shape_stroke_color),
                format!("-strokewidth {}", f(self.shape_width as f64 + self.shape_stroke_width)),
                format!("-draw \"{poly}\""),
            ]);
        }
        layer.extend(cmds![
            format!("-stroke \"{}\"", self.shape_color),
            format!("-strokewidth {}", self.shape_width),
            format!("-draw \"{poly}\""),
        ]);
        // the gap for the title
        let (tw, th) = self.dims(m);
        if tw > 0.0 {
            let _ = self.title(m);
            let tx = self.title_x.get().unwrap_or(self.shape_inset as f64);
            let cy = bottom - size / 2.0 + self.font.vertical_shift as f64 - 5.0;
            let (gx0, gx1) = if left { (tx - 20.0, tx + tw + 20.0) } else { (WIDTH as f64 - tx - tw - 20.0, WIDTH as f64 - tx + 20.0) };
            layer.extend(cmds![
                "(",
                "+clone",
                "-alpha transparent",
                "-fill black",
                "+stroke",
                format!("-draw \"rectangle {},{} {},{}\"", f(gx0.round()), f((cy - th / 2.0 - 12.0).round()), f(gx1.round()), f((cy + th / 2.0 + 12.0).round())),
                ")",
                "-compose DstOut",
                "-composite",
            ]);
        }
        layer.extend(cmds![")", "-compose Over", "-composite", "+stroke"]);
        layer
    }
}

impl Card for Shape {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let shapes = self.shapes(m);
        let title = self.title(m);
        let index = self.index(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            self.gradient(),
            shapes,
            title,
            index,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
