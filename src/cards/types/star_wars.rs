//! Star Wars – title over a starry gradient, "EPISODE" text in the corner.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fx, is};

pub struct StarWars {
    b: Base,
    font: Font,
    episode_prefix: Option<String>,
    episode_text: Option<String>,
    episode_text_color: String,
    env: Env,
    r: PathBuf,
}

fn py_opt(s: &Option<String>) -> String {
    s.clone().unwrap_or_else(|| "None".into())
}

impl StarWars {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("star_wars");
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text.to_uppercase());
        let (episode_prefix, episode_text) = if b.hide_episode_text {
            (None, None)
        } else if b.episode_text.contains(' ') {
            let up = b.episode_text.to_uppercase();
            let (p, t) = up.split_once(' ').unwrap();
            (Some(esc(p)), Some(esc(t)))
        } else {
            (Some(esc(&b.episode_text)), None)
        };
        StarWars {
            font: Font::from(a, "#DAC960", &r.join("Monstice-Base.ttf")),
            episode_prefix,
            episode_text,
            episode_text_color: a.s("episode_text_color", "#AB8630"),
            env: env.clone(),
            b,
            r,
        }
    }
}

impl Card for StarWars {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let fo = &self.font;
        let title = cmds![
            format!("-font \"{}\"", fo.file),
            "-gravity northwest",
            format!("-pointsize {}", f(124.0 * fo.size)),
            format!("-kerning {}", fx(0.5 * fo.kerning, 1)),
            format!("-interline-spacing {}", 20 + fo.interline_spacing),
            format!("-interword-spacing {}", fo.interword_spacing),
            format!("-fill \"{}\"", fo.color),
            format!("-annotate +320{} \"{}\"", is(829 + fo.vertical_shift), self.b.title_text),
        ];
        let episode = if self.b.hide_episode_text {
            vec![]
        } else {
            cmds![
                "-gravity west",
                "-pointsize 53",
                "-kerning 19",
                "+interword-spacing",
                format!("-fill \"{}\"", self.episode_text_color),
                "-background transparent",
                stack(cmds![
                    format!("-font {}", q(&self.r.join("HelveticaNeue.ttc"))),
                    format!("label:\"{}\"", py_opt(&self.episode_prefix)),
                    format!("-font {}", q(&self.r.join("HelveticaNeue-Bold.ttf"))),
                    format!("label:\"{}\"", py_opt(&self.episode_text)),
                    "+smush 65",
                ]),
                "-geometry +325-140",
                "-composite",
            ]
        };
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            q(&self.r.join("star_gradient.png")),
            "-composite",
            title,
            episode,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
