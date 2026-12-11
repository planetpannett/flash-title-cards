//! Poster – a vertical poster on a starry background (made for Gundam).
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, Num};

pub struct Poster {
    b: Base,
    logo: Option<PathBuf>,
    font_color: String,
    font_file: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_size: f64,
    episode_text_color: String,
    episode_text_font_size: f64,
    env: Env,
    r: PathBuf,
}

impl Poster {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("poster_card");
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.episode_text = esc(&b.episode_text);
        let font_color = a.s("font_color", "#FFFFFF");
        Poster {
            logo: a.path("logo_file"),
            font_file: a.opt_s("font_file").unwrap_or_else(|| ps(&r.join("Amuro.otf"))),
            font_interline_spacing: a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_size: a.fl("font_size", 1.0),
            episode_text_color: a.opt_s("episode_text_color").unwrap_or_else(|| font_color.clone()),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            font_color,
            env: env.clone(),
            b,
            r,
        }
    }
    fn has_logo(&self) -> bool {
        self.logo.as_ref().map(|l| l.exists()).unwrap_or(false)
    }
}

impl Card for Poster {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x30" };
        let logo_command = if self.has_logo() {
            cmds![
                "-gravity north",
                stack(cmds![q(self.logo.as_ref().unwrap()), "-resize x450", r"-resize 1775x450\>"]),
                "-geometry +649+50",
                "-composite",
            ]
        } else {
            vec![]
        };
        let episode = cmds![
            "-gravity south",
            format!("-font \"{}\"", self.font_file),
            format!("-pointsize {}", f(75.0 * self.episode_text_font_size)),
            format!("-fill \"{}\"", self.episode_text_color),
            format!("-annotate +649+50 \"{}\"", self.b.episode_text),
        ];
        let title_offset = if self.has_logo() { Num::F((450.0 / 2.0) - (50.0 / 2.0)) } else { Num::I(0) };
        let title = cmds![
            "-gravity center",
            format!("-pointsize {}", f(165.0 * self.font_size)),
            format!("-interline-spacing {}", -40 + self.font_interline_spacing),
            format!("-interword-spacing {}", self.font_interword_spacing),
            format!("-fill \"{}\"", self.font_color),
            format!("-annotate +649+{} \"{}\"", title_offset, self.b.title_text),
        ];
        m.run(&cmds![
            "convert",
            q(&self.b.source_file),
            "-resize \"x1800\"",
            format!("-extent \"{TITLE_CARD_SIZE}\""),
            style(&st),
            q(&self.r.join("stars-overlay.png")),
            "-flatten",
            logo_command,
            episode,
            title,
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
