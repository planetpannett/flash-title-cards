//! Anime Fade – the Fade layout with Anime-style text and optional kanji.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::f;

pub struct AnimeFade {
    b: Base,
    font: Font,
    kanji: Option<String>,
    episode_text_size: f64,
    episode_text_color: String,
    logo_file: Option<PathBuf>,
    logo_size: f64,
    kanji_color: String,
    kanji_font_size: f64,
    separator: String,
    season_text_color: String,
    bottom: bool,
    env: Env,
}

impl AnimeFade {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let episode_text_color = a.s("episode_text_color", "rgb(163,163,163)");
        let logo_size = a.fl("logo_size", 1.0);
        AnimeFade {
            font: Font::from(a, "white", &env.reference("anime").join("Flanker Griffo.otf")),
            kanji: a.opt_s("kanji").map(|k| esc(&k)),
            episode_text_size: a.fl("episode_text_font_size", 1.0),
            season_text_color: a.opt_s("season_text_color").filter(|s| !s.is_empty()).unwrap_or_else(|| episode_text_color.clone()),
            episode_text_color,
            logo_file: if logo_size <= 0.0 { None } else { a.path("logo_file") },
            logo_size,
            kanji_color: a.s("kanji_color", "white"),
            kanji_font_size: a.fl("kanji_font_size", 1.0),
            separator: a.s("separator", "·"),
            bottom: a.s("text_position", "bottom") == "bottom",
            env: env.clone(),
            b,
        }
    }

    fn index(&self) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let base = cmds![
            "-kerning 2",
            format!("-pointsize {}", f(60.0 * self.episode_text_size)),
            "-interword-spacing 22",
            format!("-font {}", q(&self.env.reference("anime").join("Avenir.ttc"))),
        ];
        let (sc, ec) = (&self.season_text_color, &self.episode_text_color);
        if b.hide_episode_text {
            return stack(cmds![
                base,
                format!("-fill \"{sc}\""),
                format!("-stroke \"{sc}\""),
                "-strokewidth 2",
                format!("label:\"{}\"", b.season_text),
            ]);
        }
        if b.hide_season_text {
            return stack(cmds![
                base,
                format!("-fill \"{ec}\""),
                format!("-stroke \"{ec}\""),
                "-strokewidth 0",
                format!("label:\"{}\"", b.episode_text),
            ]);
        }
        stack(cmds![
            base,
            format!("-fill \"{sc}\""),
            format!("-stroke \"{sc}\""),
            "-strokewidth 2",
            format!("label:\"{} {}\"", b.season_text, self.separator),
            "-strokewidth 0",
            format!("-fill \"{ec}\""),
            format!("-stroke \"{ec}\""),
            format!("label:\"{}\"", b.episode_text),
            r"+smush 30",
        ])
    }

    fn text_stack(&self) -> Cmds {
        let fo = &self.font;
        let gravity = if self.bottom { "southwest" } else { "west" };
        let kanji = match &self.kanji {
            Some(k) => stack(cmds![
                format!("-font {}", q(&self.env.reference("anime").join("hiragino-mincho-w3.ttc"))),
                "-kerning 2",
                format!("-pointsize {}", f(68.0 * self.kanji_font_size)),
                format!("-fill \"{}\"", self.kanji_color),
                format!("label:\"{k}\""),
            ]),
            None => vec![],
        };
        cmds![
            stack(cmds![
                "-gravity southwest",
                "-background transparent",
                "+size",
                kanji,
                stack(cmds![
                    format!("-fill \"{}\"", fo.color),
                    format!("-font \"{}\"", fo.file),
                    format!("-kerning {}", f(2.0 * fo.kerning)),
                    format!("-interline-spacing {}", -30 + fo.interline_spacing),
                    format!("-interword-spacing {}", fo.interword_spacing),
                    format!("-pointsize {}", f(112.0 * fo.size)),
                    "-gravity southwest",
                    format!("label:\"{}\"", self.b.title_text),
                ]),
                self.index(),
                "-smush 45",
            ]),
            format!("-gravity {gravity}"),
            "-geometry +75+175",
            "-composite",
        ]
    }

    fn logo(&self) -> Cmds {
        match &self.logo_file {
            Some(l) if self.logo_size > 0.0 && l.exists() => cmds![
                stack(cmds![q(l), "-resize 900x", format!(r"-resize x{}\>", f(500.0 * self.logo_size))]),
                "-gravity west",
                "-geometry +100-550",
                "-composite",
            ],
            _ => vec![],
        }
    }
}

impl Card for AnimeFade {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let pre = cmds![resize_and_style(&st), "-modulate 100,125"];
        m.run(&cmds![
            "convert",
            format!("-size \"{TITLE_CARD_SIZE}\""),
            "xc:None",
            stack(cmds![q(&self.b.source_file), "-resize x1525", style(&st)]),
            "-gravity east",
            "-geometry +100+0",
            "-composite",
            q(&self.env.reference("fade").join("gradient_fade.png")),
            "-composite",
            self.logo(),
            self.text_stack(),
            add_overlay_mask(&st, &self.b.source_file, Some(pre), 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
