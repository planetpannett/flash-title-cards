//! Fade – image on the right fading to black, logo and text on the left.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::f;

pub struct Fade {
    b: Base,
    font: Font,
    logo: Option<PathBuf>,
    index_text: String,
    episode_text_color: String,
    episode_text_font_size: f64,
    logo_size: f64,
    env: Env,
    r: PathBuf,
}

impl Fade {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        let separator = a.s("separator", "•");
        let index_text = if b.hide_season_text && b.hide_episode_text {
            String::new()
        } else if b.hide_season_text {
            b.episode_text.clone()
        } else if b.hide_episode_text {
            b.season_text.clone()
        } else {
            format!("{} {separator} {}", b.season_text, b.episode_text)
        };
        b.title_text = esc(&b.title_text);
        Fade {
            font: Font::from(a, "white", &env.reference("standard").join("Sequel-Neue.otf")),
            logo: a.path("logo_file"),
            index_text: esc(&index_text),
            episode_text_color: a.s("episode_text_color", "rgb(163, 163, 163)"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            logo_size: a.fl("logo_size", 1.0),
            env: env.clone(),
            r: env.reference("fade"),
            b,
        }
    }
}

impl Card for Fade {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let add_logo = match &self.logo {
            Some(l) if l.exists() => cmds![
                stack(cmds![q(l), "-resize 900x", format!(r"-resize x{}\>", f(500.0 * self.logo_size))]),
                "-gravity west",
                "-geometry +100-550",
                "-composite",
            ],
            _ => vec![],
        };
        let fo = &self.font;
        let title = if self.b.title_text.is_empty() {
            vec![]
        } else {
            cmds![
                "-gravity northwest",
                format!("-font \"{}\"", fo.file),
                format!("-pointsize {}", f(115.0 * fo.size)),
                format!("-kerning {}", f(5.0 * fo.kerning)),
                format!("-interline-spacing {}", -20 + fo.interline_spacing),
                format!("-interword-spacing {}", fo.interword_spacing),
                format!("-fill \"{}\"", fo.color),
                format!("-annotate +100+{} \"{}\"", 800 + fo.vertical_shift, self.b.title_text),
            ]
        };
        let index = if self.index_text.is_empty() {
            vec![]
        } else {
            cmds![
                "-gravity northwest",
                format!("-font {}", q(&self.env.reference("standard").join("Proxima Nova Semibold.otf"))),
                format!("-pointsize {}", f(65.0 * self.episode_text_font_size)),
                "-kerning 5",
                format!("-fill \"{}\"", self.episode_text_color),
                format!("-annotate +105+725 \"{}\"", self.index_text),
            ]
        };
        m.run(&cmds![
            "convert",
            format!("-size \"{TITLE_CARD_SIZE}\""),
            "xc:None",
            stack(cmds![q(&self.b.source_file), "-resize x1525", style(&st)]),
            "-gravity east",
            "-geometry +100+0",
            "-composite",
            q(&self.r.join("gradient_fade.png")),
            "-composite",
            add_logo,
            index,
            title,
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
