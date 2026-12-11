//! Banner – a coloured banner along the bottom with the title over it.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{fx, fxs, is, Num};

pub struct Banner {
    b: Base,
    top_title: String,
    bottom_title: String,
    font_color: String,
    font_file: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_kerning: f64,
    font_size: f64,
    font_vertical_shift: i64,
    alternate_color: String,
    banner_color: String,
    banner_height: i64,
    episode_text_font_size: f64,
    episode_text_vertical_shift: i64,
    hide_banner: bool,
    x_offset: i64,
    env: Env,
    r: PathBuf,
}

impl Banner {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("banner");
        let mut b = Base::from(a);
        let lines: Vec<&str> = b.title_text.split('\n').collect();
        let (top, bottom) = if lines.len() > 1 {
            (lines[..lines.len() - 1].join("\n"), lines[lines.len() - 1].to_string())
        } else {
            (b.title_text.clone(), String::new())
        };
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font_color = a.s("font_color", "white");
        Banner {
            top_title: esc(&top),
            bottom_title: esc(&bottom),
            font_file: a.opt_s("font_file").unwrap_or_else(|| ps(&r.join("Gill Sans Nova ExtraBold.ttf"))),
            font_interline_spacing: a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_kerning: a.fl("font_kerning", 1.0),
            font_size: a.fl("font_size", 1.0),
            font_vertical_shift: a.i("font_vertical_shift", 0),
            alternate_color: a.s("alternate_color", "black"),
            banner_color: a.opt_s("banner_color").unwrap_or_else(|| font_color.clone()),
            banner_height: a.i("banner_height", 185),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_vertical_shift: a.i("episode_text_vertical_shift", 0),
            hide_banner: a.b("hide_banner", false),
            x_offset: a.i("x_offset", 50),
            font_color,
            env: env.clone(),
            b,
            r,
        }
    }

    fn banner(&self) -> Cmds {
        if self.hide_banner {
            return vec![];
        }
        cmds![
            format!("-fill \"{}\"", self.banner_color),
            format!("-draw \"rectangle 0,{HEIGHT} {WIDTH},{}\"", HEIGHT - self.banner_height),
        ]
    }

    fn index_commands(&self) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let text = if b.hide_season_text {
            b.episode_text.clone()
        } else if b.hide_episode_text {
            b.season_text.clone()
        } else {
            format!("{}\n{}", b.season_text, b.episode_text)
        };
        let y = HEIGHT - self.banner_height - 43 + self.episode_text_vertical_shift;
        cmds![
            format!("-font {}", q(&self.r.join("Gill Sans Nova ExtraBold.ttf"))),
            format!("-fill \"{}\"", self.alternate_color),
            format!("-pointsize {}", fx(95.0 * self.episode_text_font_size, 0)),
            "-gravity northwest",
            "-interline-spacing -65",
            "-interword-spacing 20",
            format!("-annotate {}{}", fxs(self.x_offset as f64, 0), fxs(y as f64, 0)),
            format!("\"{text}\""),
        ]
    }

    fn index_width(&self, m: &mut Magick) -> Num {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return Num::I(0);
        }
        let text = if b.hide_season_text {
            &b.episode_text
        } else if b.hide_episode_text {
            &b.season_text
        } else if b.season_text.chars().count() > b.episode_text.chars().count() {
            &b.season_text
        } else {
            &b.episode_text
        };
        let mut c = self.index_commands();
        let last = c.len() - 1;
        c[last] = format!("\"{text}\"");
        m.get_text_dimensions(&c, None, Num::I(0), 1, false).width
    }

    fn title_commands(&self, m: &mut Magick) -> Cmds {
        if self.top_title.is_empty() && self.bottom_title.is_empty() {
            return vec![];
        }
        let base = cmds![
            format!("-font \"{}\"", self.font_file),
            format!("-fill {}", self.font_color),
            format!("-interline-spacing {}", is(-125 + self.font_interline_spacing)),
            format!("-interword-spacing {}", is(40 + self.font_interword_spacing)),
            format!("-kerning {}", fx(1.0 * self.font_kerning, 0)),
            format!("-pointsize {}", fx(200.0 * self.font_size, 0)),
        ];
        let top_y = self.banner_height + self.font_vertical_shift - 60;
        let top = stack(cmds![
            "-background none",
            base.clone(),
            "-gravity southwest",
            format!("label:\"{}\"", self.top_title)
        ]);
        let top_width = m.get_text_dimensions(&top, None, Num::I(0), 1, false).width;
        let bottom = if !self.bottom_title.is_empty() {
            let mut bc = cmds![
                base,
                format!("-fill \"{}\"", self.alternate_color),
                "-gravity northwest",
                "-annotate +0+0",
                format!("\"{}\"", self.bottom_title),
            ];
            let mut bottom_x = Num::I(self.x_offset).add(top_width).sub(Num::I(300));
            let bottom_y = HEIGHT - self.banner_height - self.font_vertical_shift - 90 + self.font_interline_spacing;
            let left_boundary = Num::I(self.x_offset).add(self.index_width(m));
            let bottom_width = m.get_text_dimensions(&bc, None, Num::I(0), 1, false).width;
            if bottom_x.v() < left_boundary.v() + 35.0 {
                bottom_x = left_boundary.add(Num::I(35 + 40));
            }
            if bottom_x.v() + bottom_width.v() > (WIDTH - self.x_offset) as f64 {
                bottom_x = Num::I(WIDTH - self.x_offset).sub(bottom_width);
            }
            let n = bc.len();
            bc[n - 2] = format!("-annotate +{bottom_x}+{bottom_y}");
            bc
        } else {
            vec![]
        };
        cmds![
            add_drop_shadow(top, "95x4+0+0", (self.x_offset - 12) as f64, (top_y - 8) as f64, "black", true),
            self.banner(),
            bottom,
        ]
    }
}

impl Card for Banner {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let title = self.title_commands(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            title,
            self.index_commands(),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
