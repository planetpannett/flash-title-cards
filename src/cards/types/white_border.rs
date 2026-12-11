//! White Border – Standard-style text inside a white frame.
use crate::cards::*;
use crate::magick::{escape_chars as esc, Magick};
use crate::pyfmt::{f, fx};

pub struct WhiteBorder {
    b: Base,
    font: Font,
    border_color: String,
    episode_text_color: String,
    episode_text_font_size: f64,
    omit_gradient: bool,
    separator: String,
    stroke_color: String,
    env: Env,
    r: PathBuf,
}

impl WhiteBorder {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("white_border");
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        WhiteBorder {
            font: Font::from(a, "white", &r.join("Arial_Bold.ttf")),
            border_color: a.s("border_color", "white"),
            episode_text_color: a.s("episode_text_color", "white"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            omit_gradient: a.b("omit_gradient", false),
            separator: a.s("separator", "•"),
            stroke_color: a.s("stroke_color", "black"),
            env: env.clone(),
            b,
            r,
        }
    }
}

impl Card for WhiteBorder {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let fo = &self.font;
        let b = &self.b;
        let processing = cmds![
            resize_and_style(&st),
            "-gravity center",
            format!("-resize \"{}x{}^\"", WIDTH - 25 * 2, HEIGHT - 25 * 2),
            format!("-extent \"{TITLE_CARD_SIZE}\""),
        ];
        let gradient = if self.omit_gradient {
            vec![]
        } else {
            cmds![q(&self.env.reference("standard").join("gradient.png")), "-composite"]
        };
        let title = if b.title_text.is_empty() {
            vec![]
        } else {
            let vs = 250 + fo.vertical_shift;
            cmds![
                "-gravity south",
                format!("-font \"{}\"", fo.file),
                format!("-pointsize {}", f(160.0 * fo.size)),
                format!("-kerning {}", f(-1.0 * fo.kerning)),
                format!("-interline-spacing {}", fo.interline_spacing),
                format!("-interword-spacing {}", fo.interword_spacing),
                format!("-fill \"{}\"", self.stroke_color),
                format!("-stroke \"{}\"", self.stroke_color),
                format!("-strokewidth {}", f(4.0 * fo.stroke_width)),
                format!("-annotate +0+{vs} \"{}\"", b.title_text),
                format!("-fill \"{}\"", fo.color),
                format!("-annotate +0+{vs} \"{}\"", b.title_text),
            ]
        };
        let index = if b.hide_season_text && b.hide_episode_text {
            vec![]
        } else {
            let index_text = if b.hide_season_text {
                b.episode_text.clone()
            } else if b.hide_episode_text {
                b.season_text.clone()
            } else {
                format!("{} {} {}", b.season_text, self.separator, b.episode_text)
            };
            cmds![
                "-background transparent",
                "-gravity south",
                "-kerning 4",
                format!("-pointsize {}", fx(62.5 * self.episode_text_font_size, 2)),
                "-interword-spacing 14.5",
                format!("-font {}", q(&self.r.join("Arial.ttf"))),
                "-fill black",
                "-stroke black",
                "-strokewidth 6",
                format!("-annotate +0+162 \"{index_text}\""),
                format!("-fill \"{}\"", self.episode_text_color),
                format!("-stroke \"{}\"", self.episode_text_color),
                "-strokewidth 0.75",
                format!("-annotate +0+162 \"{index_text}\""),
            ]
        };
        let border = if ["white", "rgb(255,255,255)", "#ffffff"].contains(&self.border_color.to_lowercase().as_str()) {
            vec![]
        } else {
            cmds![
                "-stroke none",
                format!("-fill \"{}\"", self.border_color),
                format!("-draw \"rectangle 0,0,{WIDTH},25\""),
                format!("-draw \"rectangle {},0,{WIDTH},{HEIGHT}\"", WIDTH - 25),
                format!("-draw \"rectangle 0,{},{WIDTH},{HEIGHT}\"", HEIGHT - 25),
                format!("-draw \"rectangle 0,0,25,{HEIGHT}\""),
            ]
        };
        m.run(&cmds![
            format!("convert {}", q(&b.source_file)),
            processing.clone(),
            gradient,
            title,
            index,
            q(&self.r.join("border.png")),
            "-composite",
            border,
            add_overlay_mask(&st, &b.source_file, Some(processing), 0, 0),
            resize_output(&self.env),
            q(&b.card_file),
        ]);
        Ok(())
    }
}
