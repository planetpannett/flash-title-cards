//! Anime – bottom-left title with optional kanji above it.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fx, splitlines, Num};

pub struct Anime {
    b: Base,
    font: Font,
    kanji: Option<String>,
    kanji_vertical_shift: i64,
    episode_text_size: f64,
    episode_stroke_color: String,
    episode_text_color: String,
    logo_file: Option<PathBuf>,
    logo_position: String,
    logo_size: f64,
    omit_gradient: bool,
    kanji_color: String,
    kanji_font_size: f64,
    kanji_stroke_color: String,
    kanji_stroke_width: f64,
    separator: String,
    season_text_color: String,
    stroke_color: String,
    env: Env,
}

impl Anime {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let episode_text_color = a.s("episode_text_color", "#CFCFCF");
        let stroke_color = a.s("stroke_color", "black");
        let logo_position = a.s("logo_position", "omit");
        Anime {
            font: Font::from(a, "white", &env.reference("anime").join("Flanker Griffo.otf")),
            kanji: a.opt_s("kanji").map(|k| esc(&k)),
            kanji_vertical_shift: a.i("kanji_vertical_shift", 0),
            episode_text_size: a.fl("episode_text_font_size", 1.0),
            episode_stroke_color: a.s("episode_stroke_color", "black"),
            season_text_color: a.opt_s("season_text_color").filter(|s| !s.is_empty()).unwrap_or_else(|| episode_text_color.clone()),
            episode_text_color,
            logo_file: if logo_position == "omit" { None } else { a.path("logo_file") },
            logo_position,
            logo_size: a.fl("logo_size", 1.0),
            omit_gradient: a.b("omit_gradient", false),
            kanji_color: a.s("kanji_color", "white"),
            kanji_font_size: a.fl("kanji_font_size", 1.0),
            kanji_stroke_color: a.opt_s("kanji_stroke_color").unwrap_or_else(|| stroke_color.clone()),
            kanji_stroke_width: a.fl("kanji_stroke_width", 1.0),
            separator: a.s("separator", "·"),
            stroke_color,
            env: env.clone(),
            b,
        }
    }

    fn title_global(&self) -> Cmds {
        let fo = &self.font;
        cmds![
            format!("-font \"{}\"", fo.file),
            format!("-kerning {}", f(2.0 * fo.kerning)),
            format!("-interline-spacing {}", -30 + fo.interline_spacing),
            format!("-interword-spacing {}", fo.interword_spacing),
            format!("-pointsize {}", f(150.0 * fo.size)),
            "-gravity southwest",
        ]
    }

    fn title_stroke(&self) -> Cmds {
        if self.font.stroke_width == 0.0 {
            return vec![];
        }
        cmds![
            format!("-fill \"{}\"", self.stroke_color),
            format!("-stroke \"{}\"", self.stroke_color),
            format!("-strokewidth {}", f(5.0 * self.font.stroke_width)),
        ]
    }

    fn title_effects(&self) -> Cmds {
        cmds![format!("-fill \"{}\"", self.font.color), format!("-stroke \"{}\"", self.font.color), "-strokewidth 0.5"]
    }

    fn count_global(&self) -> Cmds {
        cmds![
            format!("-font {}", q(&self.env.reference("anime").join("Avenir.ttc"))),
            "-kerning 2",
            format!("-pointsize {}", f(67.0 * self.episode_text_size)),
            "-interword-spacing 25",
            "-gravity southwest",
        ]
    }

    fn title(&self, m: &mut Magick) -> Cmds {
        let base_offset = 175 + self.font.vertical_shift;
        let t = &self.b.title_text;
        let title = cmds![
            self.title_global(),
            self.title_stroke(),
            format!("-annotate +75+{base_offset} \"{t}\""),
            self.title_effects(),
            format!("-annotate +75+{base_offset} \"{t}\""),
        ];
        let Some(kanji) = &self.kanji else { return title };
        let h = m
            .get_text_dimensions(
                &cmds![self.title_global(), self.title_effects(), format!("-annotate +75+{base_offset} \"{t}\"")],
                None,
                Num::I(-30 + self.font.interline_spacing),
                splitlines(t).len() as i64,
                false,
            )
            .height;
        let kanji_offset = Num::I(base_offset).add(h).add(Num::I(self.kanji_vertical_shift));
        cmds![
            title,
            format!("-font {}", q(&self.env.reference("anime").join("hiragino-mincho-w3.ttc"))),
            "-kerning 2",
            format!("-pointsize {}", f(85.0 * self.kanji_font_size)),
            format!("-strokewidth {}", fx(5.0 * self.kanji_stroke_width, 2)),
            format!("-fill \"{}\"", self.kanji_stroke_color),
            format!("-stroke \"{}\"", self.kanji_stroke_color),
            format!("-annotate +75+{kanji_offset} \"{kanji}\""),
            format!("-fill \"{}\"", self.kanji_color),
            format!("-stroke \"{}\"", self.kanji_stroke_color),
            "-strokewidth 0.5",
            format!("-annotate +75+{kanji_offset} \"{kanji}\""),
        ]
    }

    fn index(&self) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let esc_ = &self.episode_stroke_color;
        if b.hide_season_text || b.hide_episode_text {
            let (color, text) = if b.hide_season_text {
                (&self.episode_text_color, &b.episode_text)
            } else {
                (&self.season_text_color, &b.season_text)
            };
            return cmds![
                self.count_global(),
                format!("-fill \"{esc_}\""),
                format!("-stroke \"{esc_}\""),
                "-strokewidth 6",
                format!("-annotate +75+90 \"{text}\""),
                format!("-fill \"{color}\""),
                format!("-stroke \"{color}\""),
                "-strokewidth 0",
                format!("-annotate +75+90 \"{text}\""),
            ];
        }
        cmds![
            "-background transparent",
            self.count_global(),
            format!("-fill \"{esc_}\""),
            format!("-stroke \"{esc_}\""),
            "-strokewidth 6",
            stack(cmds![
                "-gravity center",
                format!("label:\"{} {}\"", b.season_text, self.separator),
                format!("label:\"{}\"", b.episode_text),
                "+smush 30",
            ]),
            "-gravity southwest",
            "-geometry +73+88",
            "-composite",
            self.count_global(),
            format!("-fill \"{}\"", self.season_text_color),
            format!("-stroke \"{}\"", self.season_text_color),
            stack(cmds![
                "-gravity center",
                "-strokewidth 2",
                format!("label:\"{} {}\"", b.season_text, self.separator),
                "-strokewidth 0",
                format!("-fill \"{}\"", self.episode_text_color),
                format!("-stroke \"{}\"", self.episode_text_color),
                format!("label:\"{}\"", b.episode_text),
                "+smush 35",
            ]),
            "-gravity southwest",
            "-geometry +75+90",
            "-composite",
        ]
    }

    fn logo(&self) -> Cmds {
        let Some(logo) = &self.logo_file else { return vec![] };
        if self.logo_position == "omit" || !logo.exists() {
            return vec![];
        }
        let gravity = match self.logo_position.as_str() {
            "bottom right" => "southeast",
            "top left" => "northwest",
            _ => "northeast",
        };
        add_drop_shadow(
            cmds![
                stack(cmds![q(logo), format!("-resize x{}", f(100.0 * self.logo_size))]),
                format!("-gravity {gravity}")
            ],
            &shadow(85, 4, 10, 10),
            75.0,
            75.0,
            "black",
            true,
        )
    }
}

impl Card for Anime {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let gradient = if self.omit_gradient {
            vec![]
        } else {
            cmds![q(&self.env.reference("anime").join("gradient.png")), "-composite"]
        };
        let title = self.title(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            "-modulate 100,125",
            gradient,
            self.logo(),
            title,
            self.index(),
            add_overlay_mask(&st, &self.b.source_file, Some(cmds![resize_and_style(&st), "-modulate 100,125"]), 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
