//! Frame – a photo in a frame, with season and episode text beside the title.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, Num};

pub struct Frame {
    b: Base,
    font: Font,
    episode_text_color: String,
    episode_text_position: String,
    env: Env,
    r: PathBuf,
}

impl Frame {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("frame");
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        Frame {
            font: Font::from(a, "rgb(80, 80, 80)", &r.join("guess-sans-medium.otf")),
            episode_text_color: a.s("episode_text_color", "rgb(100, 100, 100)"),
            episode_text_position: a.s("episode_text_position", "surround"),
            env: env.clone(),
            b,
            r,
        }
    }

    fn title_font(&self) -> Cmds {
        let fo = &self.font;
        cmds![
            format!("-font \"{}\"", fo.file),
            format!("-fill \"{}\"", fo.color),
            format!("-pointsize {}", f(125.0 * fo.size)),
            format!("-interline-spacing {}", -45 + fo.interline_spacing),
            format!("-interword-spacing {}", fo.interword_spacing),
            format!("-kerning {}", f(5.0 * fo.kerning)),
            "-gravity center",
        ]
    }

    fn index_font(&self) -> Cmds {
        cmds![
            "-background transparent",
            format!("-font {}", q(&self.r.join("guess-sans-medium.otf"))),
            "-pointsize 50",
            format!("-fill \"{}\"", self.episode_text_color),
        ]
    }

    fn text_commands(&self, m: &mut Magick) -> Cmds {
        let b = &self.b;
        let vs = 675 + self.font.vertical_shift;
        let title_only = cmds![self.title_font(), format!("-annotate +0+{vs} \"{}\"", b.title_text)];
        if b.hide_season_text && b.hide_episode_text {
            return title_only;
        }
        let width = m.get_text_dimensions(&title_only, None, Num::I(0), 1, false).width;
        let offset = Num::I(WIDTH).add(width).div(Num::I(2)).add(Num::I(25));
        if self.episode_text_position == "left" || self.episode_text_position == "right" {
            let gravity = if self.episode_text_position == "left" { "east" } else { "west" };
            return cmds![
                format!("-gravity {gravity}"),
                stack(cmds![
                    self.index_font(),
                    if !b.hide_season_text { format!("label:\"{}\"", b.season_text) } else { String::new() },
                    if !b.hide_episode_text { format!("label:\"{}\"", b.episode_text) } else { String::new() },
                    "-smush 25",
                ]),
                format!("-geometry +{offset}+{vs}"),
                "-composite",
                title_only,
            ];
        }
        let season = if b.hide_season_text {
            vec![]
        } else {
            cmds![
                "-gravity east",
                stack(cmds![self.index_font(), format!("label:\"{}\"", b.season_text)]),
                "-gravity east",
                format!("-geometry +{offset}+{vs}"),
                "-composite",
            ]
        };
        let episode = if b.hide_episode_text {
            vec![]
        } else {
            cmds![
                "-gravity west",
                stack(cmds![self.index_font(), format!("label:\"{}\"", b.episode_text)]),
                format!("-geometry +{offset}+{vs}"),
                "-composite",
            ]
        };
        cmds![season, episode, title_only]
    }
}

impl Card for Frame {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let processing = cmds![style(&st), "-resize 2915x", r"-resize x1275\<", "-modulate 100,125"];
        let text = self.text_commands(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            processing.clone(),
            "-background \"black\"",
            "-gravity center",
            format!("-extent \"{TITLE_CARD_SIZE}\""),
            q(&self.r.join("frame.png")),
            "-composite",
            text,
            add_overlay_mask(&st, &self.b.source_file, Some(processing), 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
