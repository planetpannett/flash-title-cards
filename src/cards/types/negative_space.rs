//! Negative Space – a giant episode number with the title cut through it.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, is};

pub struct NegativeSpace {
    b: Base,
    episode_text: String,
    font_color: String,
    font_file: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_kerning: f64,
    font_size: f64,
    font_vertical_shift: i64,
    episode_text_color: String,
    episode_text_font_size: f64,
    episode_text_horizontal_offset: i64,
    episode_text_vertical_offset: i64,
    title_text_horizontal_offset: i64,
    left: bool,
    env: Env,
}

fn last_or_first(s: &str, left: bool) -> Option<char> {
    if left { s.chars().next() } else { s.chars().last() }
}

impl NegativeSpace {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        let font_color = a.s("font_color", "white");
        let default_font = env.reference("negative_space").join("Futura.ttc");
        let mut side = a.s("text_side", "left");
        if side == "random" {
            side = if crate::cards::random_unit() <= 0.5 { "left".into() } else { "right".into() };
        }
        NegativeSpace {
            episode_text: esc(&b.episode_text),
            font_file: a.opt_s("font_file").unwrap_or_else(|| ps(&default_font)),
            font_interline_spacing: -55 + a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_kerning: 1.0 * a.fl("font_kerning", 1.0),
            font_size: a.fl("font_size", 1.0),
            font_vertical_shift: a.i("font_vertical_shift", 0),
            episode_text_color: a.opt_s("episode_text_color").unwrap_or_else(|| font_color.clone()),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_horizontal_offset: a.i("episode_text_horizontal_offset", 0),
            episode_text_vertical_offset: a.i("episode_text_vertical_offset", 0),
            title_text_horizontal_offset: a.i("title_text_horizontal_offset", 0),
            left: side == "left",
            font_color,
            env: env.clone(),
            b,
        }
    }

    fn title_commands(&self, color: Option<&str>) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let color = color.unwrap_or(&self.font_color);
        let gravity = if self.left { "west" } else { "east" };
        let mut offset: i64 = 125;
        if !self.b.hide_episode_text {
            offset = match last_or_first(&self.episode_text, self.left) {
                Some('0') => 350 - 325,
                Some('1') => 350 - 240,
                Some('2') | Some('3') => 350 - 300,
                Some('4') => 350 - 250,
                Some('5') => 350 - 275,
                Some('6') => 350 - 325,
                Some('7') => 350 - 275,
                Some('8') => 350 - 290,
                Some('9') => 350 - 325,
                _ => offset,
            };
        }
        offset += self.title_text_horizontal_offset;
        cmds![
            format!("-font \"{}\"", self.font_file),
            format!("-gravity {gravity}"),
            format!("-fill \"{color}\""),
            format!("-pointsize {}", f(150.0 * self.font_size)),
            format!("-kerning {}", f(self.font_kerning)),
            format!("-interline-spacing {}", self.font_interline_spacing),
            format!("-interword-spacing {}", self.font_interword_spacing),
            format!("-annotate {}{}", is(offset), is(self.font_vertical_shift)),
            format!("\"{}\"", self.b.title_text),
        ]
    }

    fn numeral_commands(&self, color: Option<&str>) -> Cmds {
        if self.b.hide_episode_text {
            return vec![];
        }
        let color = color.unwrap_or(&self.episode_text_color);
        let gravity = if self.left { "west" } else { "east" };
        let extra = match last_or_first(&self.episode_text, self.left) {
            Some('0') | Some('4') | Some('5') | Some('9') => 50,
            Some('1') => -50,
            Some('7') => {
                if self.left {
                    0
                } else {
                    25
                }
            }
            _ => 0,
        };
        let x = self.episode_text_horizontal_offset + extra;
        cmds![
            format!("-font \"{}\"", ps(&self.env.reference("negative_space").join("Futura.ttc"))),
            format!("-gravity {gravity}"),
            format!("-fill \"{color}\""),
            format!("-pointsize {}", f(1250.0 * self.episode_text_font_size)),
            "-kerning -125",
            format!("-annotate {}{}", is(x), is(self.episode_text_vertical_offset)),
            format!("\"{}\"", self.episode_text),
        ]
    }
}

impl Card for NegativeSpace {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let text_image = Magick::get_random_filename(&self.b.source_file, "webp");
        m.run(&cmds![
            "convert",
            format!("-size \"{TITLE_CARD_SIZE}\""),
            "xc:transparent",
            self.numeral_commands(None),
            self.title_commands(None),
            q(&text_image),
        ]);
        let diff = Magick::get_random_filename(&self.b.source_file, "jpg");
        m.run(&cmds![
            "convert",
            format!("-size \"{TITLE_CARD_SIZE}\""),
            stack(cmds!["xc:black", self.numeral_commands(Some("white"))]),
            stack(cmds!["xc:white", self.title_commands(Some("black"))]),
            "-compose difference",
            "-composite",
            q(&diff),
        ]);
        m.run(&cmds![
            "convert",
            q(&text_image),
            stack(cmds![q(&self.b.source_file), resize_and_style(&st)]),
            q(&diff),
            "-composite",
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        m.delete_intermediate_images(&[&text_image, &diff]);
        Ok(())
    }
}
