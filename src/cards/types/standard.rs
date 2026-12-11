//! Standard – centred title with season • episode text underneath.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fx, is};

pub struct Standard {
    b: Base,
    font: Font,
    separator: String,
    omit_gradient: bool,
    stroke_color: String,
    episode_text_color: String,
    episode_text_font_size: f64,
    episode_text_stroke_color: String,
    episode_text_vertical_shift: i64,
    env: Env,
    r: PathBuf,
}

impl Standard {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("standard");
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        Standard {
            font: Font::from(a, "#EBEBEB", &r.join("Sequel-Neue.otf")),
            separator: a.s("separator", "•"),
            omit_gradient: a.b("omit_gradient", false),
            stroke_color: a.s("stroke_color", "black"),
            episode_text_color: a.s("episode_text_color", "#CFCFCF"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_stroke_color: a.s("episode_text_stroke_color", "black"),
            episode_text_vertical_shift: a.i("episode_text_vertical_shift", 0),
            env: env.clone(),
            b,
            r,
        }
    }

    fn st(&self) -> Style {
        Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" }
    }

    fn index_commands(&self) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let season_font = self.r.join("Proxima Nova Semibold.otf");
        let episode_font = self.r.join("Proxima Nova Regular.otf");
        let size = 67.75 * self.episode_text_font_size;
        let base = cmds![
            "-background transparent",
            "-kerning 5.42",
            format!("-pointsize {}", fx(size, 2)),
            "-interword-spacing 14.5",
            "-gravity north",
        ];
        let y = 1555 + self.episode_text_vertical_shift;
        let (sc, ec) = (&self.episode_text_stroke_color, &self.episode_text_color);
        if b.hide_season_text {
            return cmds![
                base,
                format!("-font {}", q(&episode_font)),
                format!("-fill \"{sc}\""),
                format!("-stroke \"{sc}\""),
                "-strokewidth 6",
                format!("-annotate +0{} \"{}\"", is(y), b.episode_text),
                format!("-fill \"{ec}\""),
                format!("-stroke \"{ec}\""),
                "-strokewidth 0.75",
                format!("-annotate +0{} \"{}\"", is(y), b.episode_text),
            ];
        }
        if b.hide_episode_text {
            return cmds![
                base,
                format!("-fill \"{sc}\""),
                format!("-stroke \"{sc}\""),
                "-strokewidth 6",
                format!("-font {}", q(&season_font)),
                format!("-annotate +0{} \"{}\"", is(y), b.season_text),
                format!("-fill \"{ec}\""),
                format!("-stroke \"{ec}\""),
                "-strokewidth 0.75",
                format!("-annotate +0{} \"{}\"", is(y), b.season_text),
            ];
        }
        cmds![
            base,
            "-gravity center",
            stack(cmds![
                format!("-fill \"{sc}\""),
                format!("-stroke \"{sc}\""),
                "-strokewidth 6",
                format!("-font {}", q(&season_font)),
                format!("label:\"{} {}\"", b.season_text, self.separator),
                format!("-font {}", q(&episode_font)),
                format!("label:\"{}\"", b.episode_text),
                "+smush 25",
            ]),
            "-gravity north",
            format!("-geometry +0{}", is(y)),
            "-composite",
            "-gravity center",
            stack(cmds![
                format!("-fill \"{ec}\""),
                format!("-stroke \"{ec}\""),
                "-strokewidth 0.75",
                format!("-font {}", q(&season_font)),
                format!("label:\"{} {}\"", b.season_text, self.separator),
                format!("-font {}", q(&episode_font)),
                format!("label:\"{}\"", b.episode_text),
                "+smush 30",
            ]),
            "-gravity north",
            format!("-geometry +0{}", is(y + 2)),
            "-composite",
        ]
    }

    fn black_title_commands(&self) -> Cmds {
        if self.font.stroke_width == 0.0 {
            return vec![];
        }
        let stroke_width = 3.0 * self.font.stroke_width;
        let vertical_shift = 245 + self.font.vertical_shift;
        cmds![
            format!("-fill \"{}\"", self.stroke_color),
            format!("-stroke \"{}\"", self.stroke_color),
            format!("-strokewidth {}", f(stroke_width)),
            format!("-annotate +0+{vertical_shift} \"{}\"", self.b.title_text),
        ]
    }
}

impl Card for Standard {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let font_size = 157.41 * self.font.size;
        let interline_spacing = -22 + self.font.interline_spacing;
        let interword_spacing = 50 + self.font.interword_spacing;
        let kerning = -1.25 * self.font.kerning;
        let vertical_shift = 245 + self.font.vertical_shift;
        let gradient = if self.omit_gradient { vec![] } else { cmds![q(&self.r.join("gradient.png")), "-composite"] };
        let st = self.st();
        let c = cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            gradient,
            "-gravity south",
            format!("-font \"{}\"", self.font.file),
            format!("-kerning {}", f(kerning)),
            format!("-interword-spacing {interword_spacing}"),
            format!("-interline-spacing {interline_spacing}"),
            format!("-pointsize {}", f(font_size)),
            self.black_title_commands(),
            format!("-fill \"{}\"", self.font.color),
            format!("-annotate +0+{vertical_shift} \"{}\"", self.b.title_text),
            self.index_commands(),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ];
        m.run(&c);
        Ok(())
    }
}
