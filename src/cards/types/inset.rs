//! Inset – big title with the episode text "cut into" the image below it.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fx, splitlines, Num};

pub struct Inset {
    b: Base,
    font_color: String,
    font_file: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_kerning: f64,
    font_size: f64,
    font_vertical_shift: i64,
    episode_text_color: String,
    episode_text_font_size: f64,
    omit_gradient: bool,
    separator: String,
    transparency: f64,
    env: Env,
}

impl Inset {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        Inset {
            font_color: a.s("font_color", "white"),
            font_file: a
                .opt_s("font_file")
                .unwrap_or_else(|| ps(&env.reference("star_wars").join("HelveticaNeue.ttc"))),
            font_interline_spacing: -100 + a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_kerning: a.fl("font_kerning", 1.0),
            font_size: a.fl("font_size", 1.0),
            font_vertical_shift: 75 + a.i("font_vertical_shift", 0),
            episode_text_color: a.s("episode_text_color", "crimson"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            omit_gradient: a.b("omit_gradient", false),
            separator: a.s("separator", "-"),
            transparency: a.fl("transparency", 1.0),
            env: env.clone(),
            b,
        }
    }

    fn st(&self) -> Style {
        Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" }
    }

    fn title_commands_with(&self, label: &str) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        cmds![
            stack(cmds![
                "-background none",
                format!("-pointsize {}", f(250.0 * self.font_size)),
                format!("-font \"{}\"", self.font_file),
                format!("-interline-spacing {}", self.font_interline_spacing),
                format!("-interword-spacing {}", self.font_interword_spacing),
                format!("-kerning {}", f(self.font_kerning)),
                format!("-fill \"{}\"", self.font_color),
                format!("label:\"{label}\""),
                "-trim",
            ]),
            "-gravity south",
        ]
    }

    fn title_height(&self, m: &mut Magick) -> i64 {
        if self.b.title_text.is_empty() {
            return 0;
        }
        let bottom = splitlines(&self.b.title_text).last().cloned().unwrap_or_default();
        let cmds = self.title_commands_with(&bottom);
        match m.get_text_label_dimensions(&cmds, None).height {
            Num::I(h) => h,
            Num::F(h) => h as i64,
        }
    }

    fn gradient(&self) -> Cmds {
        if self.omit_gradient {
            vec![]
        } else {
            cmds![q(&self.env.reference("overline").join("small_gradient.png")), "-composite"]
        }
    }

    fn index_commands(&self, m: &mut Magick) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let index_text = if b.hide_season_text {
            b.episode_text.clone()
        } else if b.hide_episode_text {
            b.season_text.clone()
        } else {
            format!("{} {} {}", b.season_text, self.separator, b.episode_text)
        };
        let index_cmds = stack(cmds![
            "-background none",
            format!("-font {}", q(&self.env.reference("inset").join("HelveticaNeue-BoldItalic.ttf"))),
            "+interline-spacing",
            format!("-fill \"{}\"", self.episode_text_color),
            format!("-pointsize {}", f(75.0 * self.episode_text_font_size)),
            "-gravity south",
            format!("label:\"{index_text}\""),
            "-trim",
        ]);
        let d = m.get_text_label_dimensions(&index_cmds, None);
        let (iw, ih) = (d.width.v() as i64, d.height.v() as i64);
        let crop_width = iw + 40;
        let crop_height = ih + 10;
        let title_height = self.title_height(m);
        let crop_y = self.font_vertical_shift as f64 + (title_height as f64 / 2.0) - 10.0 - 6.0;
        cmds![
            stack(cmds![
                q(&b.source_file),
                "-alpha set",
                "-channel A",
                format!("-evaluate multiply {}", fx(self.transparency, 2)),
                "+channel",
                resize_and_style(&self.st()),
                self.gradient(),
                "-gravity south",
                format!("-crop {crop_width}x{crop_height}+0+{}", fx(crop_y, 0)),
                "-gravity center",
                format!("-extent {}x{}", fx((crop_width + 40) as f64, 0), fx((crop_height + 40) as f64, 0)),
                "-blur 0x7",
                "-gravity south",
            ]),
            format!("-geometry +0+{}", fx(crop_y - 20.0, 0)),
            "-composite",
            add_drop_shadow(index_cmds, &shadow(95, 4, -6, 6), 3.0, crop_y - 6.0, "black", true),
        ]
    }
}

impl Card for Inset {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = self.st();
        let title = self.title_commands_with(&self.b.title_text);
        let index = self.index_commands(m);
        m.run(&cmds![
            "convert",
            q(&self.b.source_file),
            resize_and_style(&st),
            self.gradient(),
            add_drop_shadow(title, &shadow(95, 6, -12, 12), 0.0, self.font_vertical_shift as f64, "black", true),
            index,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
