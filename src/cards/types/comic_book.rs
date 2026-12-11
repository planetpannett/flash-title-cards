//! Comic Book – title and episode text in tilted comic-style caption boxes.
use crate::cards::*;
use crate::magick::{escape_chars as esc, Magick};
use crate::pyfmt::{f, fx, splitlines, Num};

pub struct ComicBook {
    b: Base,
    font: Font,
    episode_text_color: String,
    index_text_position: String,
    text_box_fill_color: String,
    episode_text_box_fill_color: String,
    text_box_edge_color: String,
    title_angle: f64,
    index_angle: f64,
    banner_fill_color: String,
    title_banner_shift: i64,
    index_banner_shift: i64,
    hide_title_banner: bool,
    hide_index_banner: bool,
    env: Env,
}

struct SvgRect {
    width: Num,
    height: Num,
    center: (f64, f64),
    rotation: f64,
    offset: (f64, f64),
}

impl SvgRect {
    fn new(width: Num, height: Num, rotation: f64, center: (f64, f64)) -> Self {
        SvgRect { width, height, center, rotation, offset: (0.0, 0.0) }
    }
    fn draw(&self) -> Cmds {
        let sx = -self.width.v() / 2.0 + self.offset.0;
        let sy = -self.height.v() / 2.0 + self.offset.1;
        cmds![
            format!("-draw \"translate {} {}", fx(self.center.0, 1), fx(self.center.1, 1)),
            format!("rotate {}", f(self.rotation)),
            format!("path 'M {} {}", fx(sx, 1), fx(sy, 1)),
            format!("l {} 0", self.width),
            format!("l 0 {}", self.height),
            format!("l {} 0", self.width.neg()),
            format!("l 0 {}' \"", self.height.neg()),
        ]
    }
}

fn angle(a: &Args, key: &str, b: &Base) -> f64 {
    // TitleCardMaker only normalises angles that are given (the default stays -4.0)
    let Some(raw) = a.opt_s(key) else { return -4.0 };
    let v = if let Some(inner) = raw.trim().strip_prefix("random[").and_then(|s| s.strip_suffix(']')) {
        let parts: Vec<f64> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        if parts.len() == 2 && parts[0] < parts[1] {
            parts[0] + crate::cards::random_unit() * (parts[1] - parts[0])
        } else {
            -4.0
        }
    } else {
        raw.trim().parse().unwrap_or(-4.0)
    };
    let _ = b;
    v.rem_euclid(360.0)
}

impl ComicBook {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font = Font::from(a, "black", &env.reference("comic_book").join("cc-wild-words-bold-italic.ttf"));
        let text_box_fill_color = a.s("text_box_fill_color", "white");
        ComicBook {
            episode_text_color: a.s("episode_text_color", "black"),
            index_text_position: a.s("index_text_position", "left"),
            episode_text_box_fill_color: a
                .opt_s("episode_text_box_fill_color")
                .unwrap_or_else(|| text_box_fill_color.clone()),
            text_box_edge_color: a.opt_s("text_box_edge_color").unwrap_or_else(|| font.color.clone()),
            text_box_fill_color,
            title_angle: angle(a, "title_text_rotation_angle", &b),
            index_angle: angle(a, "index_text_rotation_angle", &b),
            banner_fill_color: a.s("banner_fill_color", "rgba(235,73,69,0.6)"),
            title_banner_shift: a.i("title_banner_shift", 0),
            index_banner_shift: a.i("index_banner_shift", 0),
            hide_title_banner: a.b("hide_title_banner", false),
            hide_index_banner: a.b("hide_index_banner", false),
            font,
            env: env.clone(),
            b,
        }
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        let rot = format!("{}x{}", f(self.title_angle), f(self.title_angle));
        cmds![
            "-gravity south",
            format!("-pointsize {}", f(100.0 * fo.size)),
            format!("-font \"{}\"", fo.file),
            format!("-fill \"{}\"", fo.color),
            format!("-kerning {}", f(1.0 * fo.kerning)),
            format!("-interline-spacing {}", fo.interline_spacing),
            format!("-interword-spacing {}", fo.interword_spacing),
            "-strokewidth 0",
            "+stroke",
            format!("-annotate {rot}+0+{} \"{}\"", 125 + fo.vertical_shift, self.b.title_text),
        ]
    }

    fn title_box(&self, m: &mut Magick) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let d = m.get_text_dimensions(
            &self.title(),
            None,
            Num::I(self.font.interline_spacing),
            splitlines(&self.b.title_text).len() as i64,
            false,
        );
        let (tw, th) = (d.width, d.height);
        let cy = HEIGHT as f64 - 125.0 - th.v() / 2.0;
        let rect = SvgRect::new(tw.add(Num::I(50)), th.add(Num::I(50)), self.title_angle, (WIDTH as f64 / 2.0, cy));
        if self.hide_title_banner {
            return cmds![
                "-gravity center",
                format!("-fill \"{}\"", self.text_box_fill_color),
                format!("-stroke \"{}\"", self.text_box_edge_color),
                "-strokewidth 5",
                rect.draw(),
            ];
        }
        let mut fill = SvgRect::new(
            Num::I(WIDTH * 2),
            Num::I(125 + 500),
            self.title_angle,
            (WIDTH as f64 / 2.0, cy + (125.0 + 500.0) / 2.0),
        );
        fill.offset = (0.0, self.title_banner_shift as f64);
        cmds![
            "-gravity center",
            format!("-fill \"{}\"", self.banner_fill_color),
            format!("-stroke \"{}\"", self.text_box_edge_color),
            "-strokewidth 5",
            fill.draw(),
            "-gravity center",
            format!("-fill \"{}\"", self.text_box_fill_color),
            rect.draw(),
        ]
    }

    fn index(&self) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let text = if b.hide_season_text {
            b.episode_text.clone()
        } else if b.hide_episode_text {
            b.season_text.clone()
        } else {
            format!("{} {}", b.season_text, b.episode_text)
        };
        let (gravity, x) = match self.index_text_position.as_str() {
            "left" => ("northwest", 35),
            "middle" => ("north", 0),
            _ => ("northeast", 35),
        };
        let rot = format!("{}x{}", f(self.index_angle), f(self.index_angle));
        cmds![
            format!("-gravity {gravity}"),
            format!("-pointsize {}", f(50.0 * self.font.size)),
            format!("-font \"{}\"", self.font.file),
            format!("-fill \"{}\"", self.episode_text_color),
            "+kerning",
            "-strokewidth 0",
            "+stroke",
            "+interword-spacing",
            format!("-annotate {rot}+{x}+75 \"{text}\""),
        ]
    }

    fn index_box(&self, m: &mut Magick) -> Cmds {
        if self.b.hide_season_text && self.b.hide_episode_text {
            return vec![];
        }
        let d = m.get_text_dimensions(&self.index(), None, Num::I(0), 1, false);
        let (iw, ih) = (d.width.v(), d.height.v());
        let mut rect = SvgRect::new(Num::F(iw + 25.0), Num::F(ih + 25.0), self.index_angle, (0.0, 0.0));
        let y = 75.0 + ih / 2.0;
        let rad = self.index_angle * std::f64::consts::PI / 180.0;
        let off = |x: f64| (x * rad.cos() - 0.0 * rad.sin(), (x * rad.sin() + 0.0 * rad.cos()) / self.index_angle.abs());
        match self.index_text_position.as_str() {
            "left" => {
                rect.center = (35.0, y);
                rect.offset = off(iw / 2.0);
            }
            "middle" => rect.center = (WIDTH as f64 / 2.0 - 10.0, y),
            _ => {
                rect.center = ((WIDTH - 35) as f64, y);
                rect.offset = off(-iw / 2.0);
            }
        }
        if self.hide_index_banner {
            return cmds![
                "-gravity center",
                format!("-fill \"{}\"", self.episode_text_box_fill_color),
                format!("-stroke \"{}\"", self.text_box_edge_color),
                "-strokewidth 5",
                rect.draw(),
            ];
        }
        let fy = 75.0 + ih / 2.0 - (75.0 + 500.0) / 2.0 + self.index_banner_shift as f64;
        let fx_ = match self.index_text_position.as_str() {
            "left" => 35.0,
            "middle" => WIDTH as f64 / 2.0,
            _ => (WIDTH - 35) as f64,
        };
        let fill = SvgRect::new(Num::I(WIDTH * 2), Num::I(75 + 500), self.index_angle, (fx_, fy));
        cmds![
            format!("-fill \"{}\"", self.banner_fill_color),
            format!("-stroke \"{}\"", self.text_box_edge_color),
            "-strokewidth 5",
            fill.draw(),
            format!("-fill \"{}\"", self.episode_text_box_fill_color),
            rect.draw(),
        ]
    }
}

impl Card for ComicBook {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let tb = self.title_box(m);
        let ib = self.index_box(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            tb,
            ib,
            self.title(),
            self.index(),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
