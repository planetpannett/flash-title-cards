//! Dictionary – the series name as a dictionary entry with the episode description.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Dimensions, Magick};
use crate::pyfmt::{fs, fx, splitlines, Num};
use std::cell::RefCell;

pub struct Dictionary {
    b: Base,
    font_color: String,
    font_file: String,
    font_interword_spacing: i64,
    font_kerning: f64,
    font_size: f64,
    background_color: String,
    background_rounding_radius: i64,
    italicize_definition: bool,
    quote_definition: bool,
    definition_text: RefCell<String>,
    definition_color: String,
    definition_line_limit: usize,
    definition_size: f64,
    reference: (f64, f64),
    separator: String,
    shadow_color: String,
    shadow_definition: String,
    word_text: String,
    word_color: String,
    word_size: f64,
    env: Env,
}

const SMUSH: i64 = 30;

impl Dictionary {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from_case(a, false);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font_color = a.s("font_color", "white");
        let position = a.s("position", "+100+100");
        let re = regex::Regex::new(r"^([-+]\d+.?\d*)([-+]\d+.?\d*)").unwrap();
        let reference = match re.captures(&position) {
            Some(c) => (c[1].parse().unwrap_or(100.0), c[2].parse().unwrap_or(100.0)),
            None => (100.0, 100.0),
        };
        Dictionary {
            font_file: a
                .opt_s("font_file")
                .unwrap_or_else(|| ps(&env.reference("dictionary").join("Mencken-Std-Text-Extra-Bold.otf"))),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_kerning: a.fl("font_kerning", 1.0),
            font_size: a.fl("font_size", 1.0),
            background_color: a.s("background_color", "rgba(12,12,12,0.8)"),
            background_rounding_radius: a.i("background_rounding_radius", 35),
            italicize_definition: a.b("italicize_definition", true),
            quote_definition: a.b("quote_definition", true),
            definition_text: RefCell::new(esc(&a.s("definition_text", ""))),
            definition_color: a.opt_s("definition_color").unwrap_or_else(|| font_color.clone()),
            definition_line_limit: a.i("definition_line_limit", 4).max(1) as usize,
            definition_size: a.fl("definition_size", 1.0),
            reference,
            separator: a.s("separator", ", "),
            shadow_color: a.s("shadow_color", "black"),
            shadow_definition: a.s("shadow_definition", "95x4+7+7").to_lowercase(),
            word_text: esc(&a.opt_s("word_text").unwrap_or_else(|| a.s("series_name", "").to_lowercase())),
            word_color: a.opt_s("word_color").unwrap_or_else(|| font_color.clone()),
            word_size: a.fl("word_size", 1.0),
            font_color,
            env: env.clone(),
            b,
        }
    }

    fn word_cmds(&self) -> Cmds {
        if self.word_text.is_empty() {
            return vec![];
        }
        add_drop_shadow(
            stack(cmds![
                "-background none",
                "-gravity center",
                format!("-interword-spacing {}", fx(75.0 * self.word_size, 1)),
                "-kerning -10.0",
                format!("-font {}", q(&self.env.reference("negative_space").join("Futura.ttc"))),
                format!("-fill \"{}\"", self.word_color),
                format!("-pointsize {}", fx(225.0 * self.word_size, 1)),
                format!("label:\"{}\"", self.word_text),
                "-trim",
            ]),
            &self.shadow_definition,
            0.0,
            0.0,
            &self.shadow_color,
            false,
        )
    }

    fn label_cmds(&self) -> Cmds {
        let b = &self.b;
        let parts = [
            format!("{}{}", b.title_text, self.separator),
            if b.hide_season_text { String::new() } else { b.season_text.clone() },
            if b.hide_episode_text { String::new() } else { b.episode_text.clone() },
        ];
        let label = parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        stack(cmds![
            "-background none",
            "-gravity center",
            format!("-interword-spacing {}", 20 + self.font_interword_spacing),
            format!("-kerning {}", fx(3.0 * self.font_kerning, 1)),
            format!("-font \"{}\"", self.font_file),
            format!("-fill \"{}\"", self.font_color),
            format!("-pointsize {}", fx(50.0 * self.font_size, 1)),
            format!("label:\"{label}\""),
            "-trim",
        ])
    }

    fn definition_cmds(&self) -> Cmds {
        let def = self.definition_text.borrow().clone();
        if def.is_empty() {
            return vec![];
        }
        let dir = self.env.reference("dictionary");
        let file = if self.italicize_definition { dir.join("Georgia Italic.ttf") } else { dir.join("Georgia.ttf") };
        let text = if self.quote_definition { format!(r#"\"{def}\""#) } else { def };
        stack(cmds![
            "-background none",
            "-gravity west",
            format!("-font {}", q(&file)),
            format!("-fill \"{}\"", self.definition_color),
            format!("-pointsize {}", fx(45.0 * self.definition_size, 1)),
            "+interline-spacing",
            "+interword-spacing",
            "+kerning",
            format!("label:\"{text}\""),
            "-trim",
        ])
    }

    fn fit_definition(&self, m: &mut Magick, max_width: f64) -> Dimensions {
        let mut d = m.get_text_label_dimensions(&self.definition_cmds(), Some(100));
        let mut lines = 1;
        while d.width.v() > max_width - 35.0 - 35.0 && {
            lines += 1;
            lines <= 24
        } {
            let t = crate::title::split_into_lines(&self.definition_text.borrow(), lines).join("\n");
            *self.definition_text.borrow_mut() = t;
            d = m.get_text_label_dimensions(&self.definition_cmds(), Some(100));
        }
        if lines > self.definition_line_limit {
            let mut tl: Vec<String> =
                splitlines(&self.definition_text.borrow()).into_iter().take(self.definition_line_limit).collect();
            if let Some(last) = tl.last_mut() {
                let head = match last.rsplit_once(' ') {
                    Some((h, _)) => h.to_string(),
                    None => last.clone(),
                };
                *last = format!("{head} (...)");
            }
            *self.definition_text.borrow_mut() = esc(&tl.join("\n"));
            d = m.get_text_label_dimensions(&self.definition_cmds(), Some(100));
        }
        d
    }
}

impl Card for Dictionary {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let word = if self.word_text.is_empty() {
            Dimensions::zero()
        } else {
            m.get_text_label_dimensions(&self.word_cmds(), Some(100))
        };
        let label = m.get_text_label_dimensions(&self.label_cmds(), Some(100));
        let (ww, wh) = (word.width.v(), word.height.v());
        let (lw, lh) = (label.width.v(), label.height.v());
        let top_width = ww.max(lw).max(300.0);
        let def = self.fit_definition(m, top_width);
        let width = 35.0 + top_width + 35.0;
        let extra = if !self.word_text.is_empty() { SMUSH as f64 + wh - (wh * 0.55) } else { SMUSH as f64 / 2.0 };
        let height = 35.0 + def.height.v() + SMUSH as f64 + lh + extra;
        let start = Coord::new(self.reference.0 - 35.0, self.reference.1 - 35.0);
        let rect = Rect::new(start, start.add(width, height));
        let radius = crate::pyfmt::f(self.background_rounding_radius as f64 + 0.01);
        let background = cmds![
            format!("-fill \"{}\"", self.background_color),
            "-draw \"",
            format!("translate 0,{HEIGHT}"),
            "scale 1,-1",
            format!("roundrectangle {} {radius},{radius}", rect.s()),
            "\"",
        ];
        m.run(&cmds![
            "convert",
            "-density 100",
            q(&self.b.source_file),
            resize_and_style(&st),
            background,
            stack(cmds![self.word_cmds(), self.label_cmds(), self.definition_cmds(), "-gravity west", format!("-smush {SMUSH}")]),
            "-gravity southwest",
            format!("-geometry {}{}", fs(self.reference.0), fs(self.reference.1)),
            "-composite",
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        let _ = Num::I(0);
        Ok(())
    }
}
