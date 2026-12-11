//! Tinted Frame – a frame around a sharp centre, blurred edges, text in the frame's gaps.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, Num};

pub struct TintedFrame {
    b: Base,
    font: Font,
    logo: Option<PathBuf>,
    separator: String,
    episode_text_color: String,
    episode_text_font: PathBuf,
    episode_text_font_size: f64,
    episode_text_vertical_shift: i64,
    frame_color: String,
    frame_width: i64,
    index_text_horizontal_shift: i64,
    title_horizontal_shift: i64,
    top: String,
    middle: String,
    bottom: String,
    logo_size: f64,
    logo_vertical_shift: i64,
    blur_edges: bool,
    shadow_color: String,
    env: Env,
}

const INSET: i64 = 185;

fn select_color(c: &str) -> String {
    let lower = c.to_lowercase();
    if lower.starts_with("random[") {
        if let Some(end) = c.find(']') {
            let inner = &c[7..end];
            if !inner.contains('[') {
                let opts: Vec<String> = inner.split(", ").map(|s| s.trim().to_string()).collect();
                let i = ((crate::cards::random_unit() * opts.len() as f64) as usize).min(opts.len() - 1);
                return opts[i].clone();
            }
        }
    }
    c.to_string()
}

impl TintedFrame {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("tinted_frame");
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font = Font::from(a, "white", &r.join("Galey Semi Bold.ttf"));
        let default_etf = r.join("Galey Semi Bold.ttf");
        let episode_text_font = match a.opt_s("episode_text_font") {
            None => default_etf,
            Some(s) if s == "{title_font}" || s == "{font_file}" => PathBuf::from(&font.file),
            Some(s) => {
                let p = PathBuf::from(&s);
                if p.exists() {
                    p
                } else {
                    let near = b.source_file.parent().map(|d| d.join(p.file_name().unwrap_or_default()));
                    match near {
                        Some(n) if n.exists() => n,
                        _ => p,
                    }
                }
            }
        };
        TintedFrame {
            logo: a.path("logo_file"),
            separator: a.s("separator", "-"),
            episode_text_color: a.opt_s("episode_text_color").unwrap_or_else(|| font.color.clone()),
            episode_text_font,
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_vertical_shift: a.i("episode_text_vertical_shift", 0),
            frame_color: select_color(&a.opt_s("frame_color").unwrap_or_else(|| font.color.clone())),
            frame_width: a.i("frame_width", 5),
            index_text_horizontal_shift: a.i("index_text_horizontal_shift", 0),
            title_horizontal_shift: a.i("title_horizontal_shift", 0),
            top: a.s("top_element", "title"),
            middle: a.s("middle_element", "omit"),
            bottom: a.s("bottom_element", "index"),
            logo_size: a.fl("logo_size", 1.0),
            logo_vertical_shift: a.i("logo_vertical_shift", 0),
            blur_edges: a.b("blur_edges", true),
            shadow_color: a.s("shadow_color", "black"),
            font,
            env: env.clone(),
            b,
        }
    }

    fn st(&self) -> Style {
        Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" }
    }

    fn has_logo(&self) -> bool {
        self.logo.as_ref().map(|l| l.exists()).unwrap_or(false)
    }

    fn blur(&self) -> Cmds {
        if !self.blur_edges || self.b.blur {
            return vec![];
        }
        let cw = WIDTH - 2 * INSET - 6;
        let ch = HEIGHT - 2 * INSET - 4;
        cmds![
            "-blur 0x20",
            "-gravity center",
            stack(cmds![q(&self.b.source_file), resize_and_style(&self.st()), format!("-crop {cw}x{ch}+0+0"), "+repage"]),
            "-composite",
        ]
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() || (self.top != "title" && self.bottom != "title") {
            return vec![];
        }
        let fo = &self.font;
        let vs = if self.top == "title" { -700 } else { 722 } + fo.vertical_shift;
        add_drop_shadow(
            cmds![
                "-background transparent",
                format!("-font \"{}\"", fo.file),
                format!("-pointsize {}", f(100.0 * fo.size)),
                format!("-kerning {}", f(1.0 * fo.kerning)),
                format!("-interline-spacing {}", fo.interline_spacing),
                format!("-interword-spacing {}", fo.interword_spacing),
                format!("-fill \"{}\"", fo.color),
                format!("label:\"{}\"", self.b.title_text),
            ],
            &shadow(85, 3, 8, 8),
            self.title_horizontal_shift as f64,
            vs as f64,
            &self.shadow_color,
            true,
        )
    }

    fn index(&self) -> Cmds {
        let b = &self.b;
        if (self.top != "index" && self.bottom != "index") || (b.hide_season_text && b.hide_episode_text) {
            return vec![];
        }
        let text = if b.hide_season_text {
            b.episode_text.clone()
        } else if b.hide_episode_text {
            b.season_text.clone()
        } else {
            format!("{} {} {}", b.season_text, self.separator, b.episode_text)
        };
        let vs = if self.top == "index" { -705 } else { 722 } + self.episode_text_vertical_shift;
        add_drop_shadow(
            cmds![
                "-background transparent",
                format!("-font {}", q(&self.episode_text_font)),
                "+kerning +interline-spacing +interword-spacing",
                format!("-pointsize {}", f(60.0 * self.episode_text_font_size)),
                format!("-fill \"{}\"", self.episode_text_color),
                format!("label:\"{text}\""),
            ],
            &shadow(85, 3, 6, 6),
            self.index_text_horizontal_shift as f64,
            vs as f64,
            &self.shadow_color,
            true,
        )
    }

    fn logo_cmds(&self) -> Cmds {
        if (self.top != "logo" && self.middle != "logo" && self.bottom != "logo") || !self.has_logo() {
            return vec![];
        }
        let vs = if self.top == "logo" {
            -720
        } else if self.middle == "logo" {
            0
        } else if self.bottom == "logo" {
            700
        } else {
            0
        } + self.logo_vertical_shift;
        let middle = self.middle == "logo";
        let h = if middle { 350.0 } else { 150.0 } * self.logo_size;
        let resize = if middle {
            cmds![format!("-resize x{}", f(h)), format!(r"-resize {}x{}\>", f(2500.0 * self.logo_size), f(h))]
        } else {
            cmds![format!("-resize x{}", f(h))]
        };
        add_drop_shadow(
            cmds![stack(cmds![q(self.logo.as_ref().unwrap()), resize]), "-gravity center"],
            &shadow(85, 4, 10, 10),
            0.0,
            vs as f64,
            "black",
            true,
        )
    }

    fn element_box(&self, m: &mut Magick, element: &str) -> Option<(f64, f64)> {
        let (mut w, mut margin, mut lm, mut rm) = (0.0, 0.0, 0.0, 0.0);
        match element {
            "index" => {
                w = m.get_text_dimensions(&self.index(), None, Num::I(0), 1, false).width.v();
                margin = 25.0;
                lm = self.index_text_horizontal_shift as f64;
                rm = lm;
            }
            "logo" => {
                let d = m.get_image_dimensions(self.logo.as_ref().unwrap());
                w = d.width.v() / (d.height.v() / 150.0) * self.logo_size;
                margin = 25.0;
            }
            "title" => {
                w = m.get_text_dimensions(&self.title(), None, Num::I(0), 1, false).width.v();
                margin = 10.0;
                lm = self.title_horizontal_shift as f64;
                rm = lm;
            }
            _ => {}
        }
        let left = (WIDTH as f64 / 2.0) - (w / 2.0) - margin + lm;
        let right = (WIDTH as f64 / 2.0) + (w / 2.0) + margin + rm;
        if left < INSET as f64 || right > (WIDTH - INSET) as f64 {
            return None;
        }
        Some((left, right))
    }

    fn element_missing(&self, element: &str) -> bool {
        element == "omit"
            || (element == "index" && self.b.hide_season_text && self.b.hide_episode_text)
            || (element == "logo" && !self.has_logo())
            || (element == "title" && self.b.title_text.is_empty())
    }

    fn frame(&self, m: &mut Magick) -> Cmds {
        let (i, bw) = (INSET as f64, self.frame_width as f64);
        let (w, h) = (WIDTH as f64, HEIGHT as f64);
        let top_left = Coord::new(i, i);
        let top_right = Coord::new(w - i, i + bw);
        let top = if self.element_missing(&self.top) {
            cmds![Rect::new(top_left, top_right).draw()]
        } else {
            match self.element_box(m, &self.top.clone()) {
                None => vec![],
                Some((l, r)) => cmds![
                    Rect::new(top_left, Coord::new(l, i + bw)).draw(),
                    Rect::new(Coord::new(r, i), top_right).draw()
                ],
            }
        };
        let bottom_right = Coord::new(w - i, h - i);
        let bottom = if self.element_missing(&self.bottom) {
            cmds![Rect::new(Coord::new(i, h - i - bw), bottom_right).draw()]
        } else {
            match self.element_box(m, &self.bottom.clone()) {
                None => vec![],
                Some((l, r)) => cmds![
                    Rect::new(Coord::new(i, h - i - bw), Coord::new(l, h - i)).draw(),
                    Rect::new(Coord::new(r, h - i - bw), bottom_right).draw(),
                ],
            }
        };
        let left = Rect::new(top_left, Coord::new(i + bw, h - i)).draw();
        let right = Rect::new(Coord::new(w - i - bw, i), bottom_right).draw();
        add_drop_shadow(
            cmds![
                format!("-size {TITLE_CARD_SIZE}"),
                "xc:transparent",
                format!("-fill \"{}\"", self.frame_color),
                top,
                left,
                right,
                bottom,
            ],
            &shadow(85, 3, 4, 4),
            0.0,
            0.0,
            &self.shadow_color,
            true,
        )
    }
}

impl Card for TintedFrame {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = self.st();
        let frame = self.frame(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            self.blur(),
            self.logo_cmds(),
            self.title(),
            self.index(),
            frame,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
