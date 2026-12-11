//! Graph – a progress ring showing how far through the season the episode is.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fx, fxs, Num};

pub struct Graph {
    b: Base,
    numerator: String,
    denominator: String,
    font_color: String,
    font_file: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_kerning: f64,
    font_size: f64,
    text_size: f64,
    graph_background_color: String,
    graph_color: String,
    inset: i64,
    radius: i64,
    width: i64,
    fill_scale: f64,
    omit_gradient: bool,
    percentage: f64,
    pos: String,
    env: Env,
}

fn circle(radius: i64, percentage: f64) -> Cmds {
    let r = radius as f64;
    let positioning = format!("M {radius},-{}", 2 * radius);
    let angle = 360.0 * percentage;
    let rad = angle * std::f64::consts::PI / 180.0;
    let adj = if angle > 180.0 { -r } else { r };
    let (x, y) = (r * rad.sin(), -r * rad.cos() + adj);
    if percentage <= 0.5 {
        return cmds!["path '", positioning, format!("a {radius},{radius} 0 0 1 {},{}", fxs(x, 1), fxs(y, 1)), "'"];
    }
    cmds![
        "path '",
        positioning,
        format!("a {radius},{radius} 0 0 1 {},{}", fxs(0.0, 1), 2 * radius),
        format!("a {radius},{radius} 0 0 1 {},{}", fxs(x, 1), fxs(y, 1)),
        "'",
    ]
}

impl Graph {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        let episode_text = b.episode_text.clone();
        b.title_text = esc(&b.title_text);
        let (num, den) = if !b.hide_episode_text && episode_text.contains('/') {
            let (n, d) = episode_text.split_once('/').unwrap();
            (n.trim().to_string(), d.trim().to_string())
        } else {
            ("-".to_string(), episode_text.clone())
        };
        let radius = a.i("graph_radius", 175);
        let mut width = a.i("graph_width", 25);
        if width > radius {
            width = radius;
        }
        let mut percentage = a.fl("percentage", 0.75);
        let re = regex::Regex::new(r"^(\d+)\s*/\s*(\d+)$").unwrap();
        if let Some(c) = re.captures(&episode_text) {
            let (n, d): (f64, f64) = (c[1].parse().unwrap_or(0.0), c[2].parse().unwrap_or(1.0));
            percentage = n / d;
        }
        Graph {
            numerator: esc(&num),
            denominator: esc(&den),
            font_color: a.s("font_color", "rgb(247, 247, 247)"),
            font_file: a
                .opt_s("font_file")
                .unwrap_or_else(|| ps(&env.reference("inset").join("HelveticaNeue-BoldItalic.ttf"))),
            font_interline_spacing: a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_kerning: a.fl("font_kerning", 1.0),
            font_size: a.fl("font_size", 1.0),
            text_size: a.opt_f("graph_text_font_size").unwrap_or(radius as f64 / 175.0),
            graph_background_color: a.s("graph_background_color", "rgba(140,140,140,0.5)"),
            graph_color: a.s("graph_color", "SteelBlue1"),
            inset: a.i("graph_inset", 75),
            radius,
            width,
            fill_scale: a.fl("fill_scale", 0.6),
            omit_gradient: a.b("omit_gradient", false),
            percentage,
            pos: a.s("text_position", "lower left"),
            env: env.clone(),
            b,
        }
    }

    fn has(&self, s: &str) -> bool {
        self.pos.contains(s)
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

    fn graph(&self) -> Cmds {
        let (i, r) = (self.inset, self.radius);
        let x = if self.has("left") { i } else { WIDTH - i - 2 * r };
        let y = if self.has("upper") {
            Num::I(i + 2 * r)
        } else if self.has("lower") {
            Num::I(HEIGHT - i)
        } else {
            Num::F(HEIGHT as f64 / 2.0 + r as f64)
        };
        add_drop_shadow(
            cmds![
                format!("-size {TITLE_CARD_SIZE}"),
                "xc:none",
                "-fill none",
                format!("-stroke \"{}\"", self.graph_background_color),
                format!("-strokewidth {}", fx(self.width as f64, 1)),
                format!("-draw \"translate {x},{y}"),
                circle(r, 1.0),
                "\"",
                format!("-stroke \"{}\"", self.graph_color),
                format!("-strokewidth {}", fx(self.width as f64 * self.fill_scale, 1)),
                format!("-draw \"translate {x},{y}"),
                circle(r, self.percentage),
                "\"",
            ],
            "95x2+4+4",
            0.0,
            0.0,
            "black",
            true,
        )
    }

    fn slant(&self) -> bool {
        self.numerator.chars().count() < 3 && self.denominator.chars().count() < 3
    }

    fn divider(&self) -> Cmds {
        if self.b.hide_episode_text {
            return vec![];
        }
        let (i, r) = (self.inset as f64, self.radius as f64);
        let (w, h) = (WIDTH as f64, HEIGHT as f64);
        let io = 85.0 * (r / 175.0);
        let sx = if self.has("left") { i + io } else { w - 2.0 * r - i + io };
        let slant = self.slant();
        let sy = if slant {
            if self.has("upper") {
                i + 2.0 * r - io
            } else if self.has("lower") {
                h - i - io
            } else {
                h / 2.0 + r - io
            }
        } else if self.has("upper") {
            i + r
        } else if self.has("lower") {
            h - i - r
        } else {
            h / 2.0
        };
        let ex = if self.has("left") { i + 2.0 * r - io } else { w - i - io };
        let ey = if slant {
            if self.has("upper") {
                i + io
            } else if self.has("lower") {
                h - i - 2.0 * r + io
            } else {
                h / 2.0 - r + io
            }
        } else {
            sy
        };
        let color = if self.percentage >= 1.0 { self.graph_color.as_str() } else { "white" };
        add_drop_shadow(
            cmds![
                format!("-size {TITLE_CARD_SIZE}"),
                "xc:none",
                "-fill none",
                format!("-stroke \"{color}\""),
                "-strokewidth 8",
                line_draw(Coord::new(sx, sy), Coord::new(ex, ey)),
            ],
            "90x3+5+5",
            0.0,
            0.0,
            "black",
            true,
        )
    }

    fn fraction(&self) -> Cmds {
        if self.b.hide_episode_text {
            return vec![];
        }
        let (i, r) = (self.inset as f64, self.radius as f64);
        let (w, h) = (WIDTH as f64, HEIGHT as f64);
        let slant = self.slant();
        let (ng, dg) = if slant { ("southeast", "northwest") } else { ("south", "north") };
        let (num_x, den_x) = if slant {
            if self.has("left") {
                (w - i - r, i + r)
            } else {
                (i + r, w - i - r)
            }
        } else {
            let mut n = (w / 2.0) - i - r;
            n *= if self.has("left") { -1.0 } else { 1.0 };
            (n, n)
        };
        let (num_y, den_y) = if self.has("upper") {
            (h - i - r + 10.0, i + r + 10.0)
        } else if self.has("lower") {
            (i + r - 10.0, h - i - r - 10.0)
        } else {
            (h / 2.0, h / 2.0)
        };
        let den_color =
            if self.numerator == self.denominator || self.percentage >= 1.0 { self.graph_color.as_str() } else { "white" };
        let base = cmds![
            "-background None",
            format!("-font {}", q(&self.env.reference("inset").join("HelveticaNeue-BoldItalic.ttf"))),
            "-stroke none",
            "-strokewidth 0",
            format!("-kerning {}", fx(4.0 * self.text_size, 2)),
            format!("-pointsize {}", fx(70.0 * self.text_size, 2)),
        ];
        cmds![
            format!("-gravity {ng}"),
            add_drop_shadow(
                cmds![base.clone(), format!("-fill \"{}\"", self.graph_color), format!("label:\"{}\"", self.numerator)],
                "95x2+8+8",
                num_x,
                num_y,
                "black",
                true
            ),
            format!("-gravity {dg}"),
            add_drop_shadow(
                cmds![base, format!("-fill \"{den_color}\""), format!("label:\"{}\"", self.denominator)],
                "95x2+8+8",
                den_x,
                den_y,
                "black",
                true
            ),
        ]
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let (i, r) = (self.inset as f64, self.radius as f64);
        let x = i + 2.0 * r + 50.0;
        let gravity = if self.has("left") { "west" } else { "east" };
        let y = if self.has("upper") {
            -(HEIGHT as f64 / 2.0) + i + r
        } else if self.has("lower") {
            (HEIGHT as f64 / 2.0) - i - r
        } else {
            0.0
        };
        cmds![
            format!("-gravity {gravity}"),
            add_drop_shadow(
                cmds![
                    "-background None",
                    format!("-font \"{}\"", self.font_file),
                    "-stroke none",
                    "-strokewidth 0",
                    format!("-fill \"{}\"", self.font_color),
                    format!("-pointsize {}", f(95.0 * self.font_size)),
                    format!("-interline-spacing {}", -35 + self.font_interline_spacing),
                    format!("-interword-spacing {}", 25 + self.font_interword_spacing),
                    format!("-kerning {}", fx(2.0 * self.font_kerning, 2)),
                    format!("label:\"{}\"", self.b.title_text),
                ],
                "95x2+8+8",
                x,
                y,
                "black",
                true
            ),
        ]
    }
}

impl Card for Graph {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            "-density 100",
            resize_and_style(&st),
            self.gradient(),
            self.graph(),
            self.divider(),
            self.fraction(),
            self.title(),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
