//! Olivier – left-aligned title with stroked text and an "EPISODE" line above it.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, is, Num};

pub struct Olivier {
    b: Base,
    font: Font,
    episode_prefix: Option<String>,
    episode_text: String,
    hide_episode_text: bool,
    omit_gradient: bool,
    episode_text_color: String,
    episode_text_font_size: f64,
    episode_text_vertical_shift: i64,
    gradient_type: String,
    stroke_color: String,
    env: Env,
}

impl Olivier {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        let mut episode_text = b.episode_text.clone();
        let hide = b.hide_episode_text || episode_text.is_empty();
        let mut prefix = None;
        if !hide && episode_text.contains(' ') {
            let (p, n) = episode_text.split_once(' ').map(|(p, n)| (p.to_string(), n.to_string())).unwrap();
            prefix = Some(p.to_uppercase());
            episode_text = n;
        }
        Olivier {
            font: Font::from(a, "white", &env.reference("olivier").join("Montserrat-Bold.ttf")),
            episode_prefix: prefix,
            episode_text: esc(&episode_text),
            hide_episode_text: hide,
            omit_gradient: a.b("omit_gradient", true),
            episode_text_color: a.s("episode_text_color", "white"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_vertical_shift: a.i("episode_text_vertical_shift", 0),
            gradient_type: a.s("gradient_type", "improved"),
            stroke_color: a.s("stroke_color", "black"),
            env: env.clone(),
            b,
        }
    }

    fn gradient(&self) -> Cmds {
        if self.omit_gradient {
            return vec![];
        }
        if self.gradient_type == "original" || self.gradient_type == "improved" {
            let g = if self.gradient_type == "original" {
                cmds![q(&self.env.reference("overline").join("small_gradient.png")), "-rotate 90"]
            } else {
                cmds![q(&self.env.reference("olivier").join("alt_gradient.png"))]
            };
            return cmds![stack(g), format!("-geometry -{}+0", f((WIDTH - HEIGHT) as f64 / 2.0)), "-composite"];
        }
        vec![self.gradient_type.strip_prefix("custom:").unwrap_or(&self.gradient_type).to_string()]
    }

    fn title(&self) -> Cmds {
        let fo = &self.font;
        let vs = 785 + fo.vertical_shift;
        cmds![
            stack(cmds![
                format!("-font \"{}\"", fo.file),
                "-gravity northwest",
                format!("-pointsize {}", f(124.0 * fo.size)),
                format!("-kerning {}", f(0.5 * fo.kerning)),
                format!("-interline-spacing {}", -20 + fo.interline_spacing),
                format!("-interword-spacing {}", fo.interword_spacing),
                format!("-fill \"{}\"", self.stroke_color),
                format!("-stroke \"{}\"", self.stroke_color),
                format!("-strokewidth {}", f(8.0 * fo.stroke_width)),
                format!("-annotate +320+{vs} \"{}\"", self.b.title_text),
            ]),
            stack(cmds![
                format!("-fill \"{}\"", fo.color),
                format!("-stroke \"{}\"", fo.color),
                "-strokewidth 0",
                format!("-annotate +320+{vs} \"{}\"", self.b.title_text),
            ]),
        ]
    }

    fn prefix(&self) -> Cmds {
        let Some(prefix) = &self.episode_prefix else { return vec![] };
        if self.hide_episode_text {
            return vec![];
        }
        let s = self.episode_text_font_size;
        let vs = -150 + self.episode_text_vertical_shift;
        let font = self.env.reference("star_wars").join("HelveticaNeue.ttc");
        cmds![
            "-gravity west",
            format!("-font {}", q(&font)),
            format!("-pointsize {}", f(60.0 * s)),
            format!("-kerning {}", f(19.0 * s)),
            "-fill black",
            "-stroke black",
            format!("-strokewidth {}", f(5.0 * s)),
            format!("-annotate +325{} \"{prefix}\"", is(vs)),
            format!("-fill \"{}\"", self.episode_text_color),
            format!("-stroke \"{}\"", self.episode_text_color),
            "-strokewidth 0",
            format!("-annotate +325{} \"{prefix}\"", is(vs)),
        ]
    }

    fn number(&self) -> Cmds {
        if self.hide_episode_text {
            return vec![];
        }
        let s = self.episode_text_font_size;
        let vs = -150 + self.episode_text_vertical_shift;
        let offset = match self.episode_prefix.as_deref() {
            None => Num::I(0),
            Some("EPISODE") | Some("CHAPTER") => Num::F(425.0 * s),
            Some("PART") => Num::F(275.0 * s),
            Some(p) => Num::F(425.0 / 7.0 * p.chars().count() as f64 * 1.10 * s),
        };
        let x = Num::I(325).add(offset);
        let font = self.env.reference("star_wars").join("HelveticaNeue-Bold.ttf");
        cmds![
            "-gravity west",
            format!("-font {}", q(&font)),
            format!("-pointsize {}", f(60.0 * s)),
            format!("-kerning {}", f(19.0 * s)),
            "-fill black",
            "-stroke black",
            format!("-strokewidth {}", f(7.0 * s)),
            format!("-annotate +{x}{} \"{}\"", is(vs), self.episode_text),
            format!("-fill \"{}\"", self.episode_text_color),
            format!("-stroke \"{}\"", self.episode_text_color),
            "-strokewidth 1",
            format!("-annotate {}{} \"{}\"", x.signed(), is(vs), self.episode_text),
        ]
    }
}

impl Card for Olivier {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            self.gradient(),
            self.title(),
            self.prefix(),
            self.number(),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
