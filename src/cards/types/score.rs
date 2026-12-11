//! Score – season and episode numbers like a scoreboard either side of the title.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fx, is, Num};

pub struct Score {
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
    episode_text_horizontal_offset: i64,
    episode_text_vertical_offset: i64,
    season_text_color: String,
    stroke_color: String,
    title_text_horizontal_offset: i64,
    above: bool,
    omit_gradient: bool,
    top: bool,
    variation: String,
    env: Env,
}

fn pick<'a>(options: &[&'a str]) -> &'a str {
    let i = (crate::cards::random_unit() * options.len() as f64) as usize;
    options[i.min(options.len() - 1)]
}

impl Score {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font_color = a.s("font_color", "white");
        let episode_text_color = a.opt_s("episode_text_color").map(|s| s.trim().to_string()).unwrap_or_else(|| font_color.clone());
        let season_text_color =
            a.opt_s("season_text_color").map(|s| s.trim().to_string()).unwrap_or_else(|| episode_text_color.clone());
        let mut label = a.s("label_placement", "above");
        if label == "random" {
            label = pick(&["above", "below"]).into();
        }
        let mut placement = a.s("placement", "bottom");
        if placement == "random" {
            placement = pick(&["bottom", "top"]).into();
        }
        let mut variation = a.s("variation", "surround");
        if variation == "random" {
            variation = pick(&["left", "surround", "right"]).into();
        }
        Score {
            font_file: a.opt_s("font_file").unwrap_or_else(|| ps(&env.reference("negative_space").join("Futura.ttc"))),
            font_interline_spacing: a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_kerning: 1.0 * a.fl("font_kerning", 1.0),
            font_size: a.fl("font_size", 1.0),
            font_vertical_shift: a.i("font_vertical_shift", 0),
            episode_text_color,
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_horizontal_offset: a.i("episode_text_horizontal_offset", 0),
            episode_text_vertical_offset: a.i("episode_text_vertical_offset", 0),
            season_text_color,
            stroke_color: a.s("stroke_color", "black"),
            title_text_horizontal_offset: a.i("title_text_horizontal_offset", 0),
            above: label == "above",
            omit_gradient: a.b("omit_gradient", false),
            top: placement == "top",
            variation,
            font_color,
            env: env.clone(),
            b,
        }
    }

    fn number_text(&self, hide: bool, colors: &str, text: &str) -> Cmds {
        if hide {
            return vec![];
        }
        let s = self.episode_text_font_size;
        let (text_color, number_color) = match colors.split_once(' ') {
            Some((a, b)) => (a.to_string(), b.to_string()),
            None => (colors.to_string(), colors.to_string()),
        };
        let (prefix, number) = match text.rsplit_once(' ') {
            Some((p, n)) => (p.to_string(), n.to_string()),
            None => (String::new(), text.to_string()),
        };
        let prefix_cmds = if prefix.is_empty() {
            vec![]
        } else {
            cmds![
                format!("-fill \"{text_color}\""),
                format!("-pointsize {}", fx(70.0 * s, 1)),
                "-gravity center",
                format!("label:\"{prefix}\""),
            ]
        };
        let number_cmds = cmds![
            format!("-fill \"{number_color}\""),
            format!("-pointsize {}", fx(325.0 * s, 1)),
            "-gravity center",
            format!("label:\"{number}\""),
        ];
        let (first, second) =
            if self.above { (prefix_cmds, number_cmds) } else { (number_cmds, prefix_cmds) };
        add_drop_shadow(
            stack(cmds![
                "-background transparent",
                format!("-font \"{}\"", ps(&self.env.reference("negative_space").join("Futura.ttc"))),
                first,
                second,
                "-gravity center",
                if prefix.is_empty() { String::new() } else { "-smush 15".to_string() },
            ]),
            &shadow(90, 2, 7, 7),
            0.0,
            0.0,
            &self.stroke_color,
            false,
        )
    }

    fn season(&self) -> Cmds {
        self.number_text(self.b.hide_season_text, &self.season_text_color, &self.b.season_text)
    }
    fn episode(&self) -> Cmds {
        self.number_text(self.b.hide_episode_text, &self.episode_text_color, &self.b.episode_text)
    }

    fn index(&self) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let gp = if self.top { "north" } else { "south" };
        let x = 50 + self.episode_text_horizontal_offset;
        let y = self.episode_text_vertical_offset
            + match (self.top, self.above) {
                (true, true) => -25 + 50,
                (true, false) => -25 + 25,
                (false, true) => 25 - 50,
                (false, false) => 25 + 25,
            };
        let geo = format!("-geometry {}{}", is(x), is(y));
        if self.variation == "surround" {
            let s = if b.hide_season_text {
                vec![]
            } else {
                cmds![self.season(), format!("-gravity {gp}west"), geo.clone(), "-composite"]
            };
            let e = if b.hide_episode_text {
                vec![]
            } else {
                cmds![self.episode(), format!("-gravity {gp}east"), geo.clone(), "-composite"]
            };
            return cmds![s, e];
        }
        let side = if self.variation == "left" { "west" } else { "east" };
        cmds![
            stack(cmds![self.season(), self.episode(), format!("-gravity {side}"), "+smush 65"]),
            format!("-gravity {gp}{side}"),
            geo,
            "-composite",
        ]
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let gravity = if self.top { "north" } else { "south" };
        let y = 85 + self.font_vertical_shift;
        let mut x = Num::I(0);
        if self.variation != "surround" {
            let count = (!self.b.hide_season_text) as i64 + (!self.b.hide_episode_text) as i64;
            let mut width = 187.0 * count as f64 * self.episode_text_font_size;
            width *= if self.variation == "left" { 1.0 } else { -1.0 };
            x = Num::F(width);
        }
        x = x.add(Num::I(self.title_text_horizontal_offset));
        add_drop_shadow(
            cmds![
                format!("-fill \"{}\"", self.font_color),
                format!("-font \"{}\"", self.font_file),
                format!("-interline-spacing {}", -30 + self.font_interline_spacing),
                format!("-interword-spacing {}", 40 + self.font_interword_spacing),
                format!("-kerning {}", f(1.0 * self.font_kerning)),
                format!("-pointsize {}", f(135.0 * self.font_size)),
                format!("-gravity {gravity}"),
                format!("label:\"{}\"", self.b.title_text),
            ],
            &shadow(90, 2, 7, 7),
            x.v(),
            y as f64,
            &self.stroke_color,
            true,
        )
    }
}

impl Card for Score {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let gradient = if self.omit_gradient {
            vec![]
        } else {
            cmds![
                stack(cmds![
                    q(&self.env.reference("anime").join("gradient.png")),
                    "-gravity center",
                    format!("-rotate {}", if self.top { 180 } else { 0 }),
                ]),
                "-composite",
            ]
        };
        m.run(&cmds![
            "convert",
            q(&self.b.source_file),
            resize_and_style(&st),
            gradient,
            self.index(),
            self.title(),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
