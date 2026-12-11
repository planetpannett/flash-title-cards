//! Divider – title and season/episode text either side of a thin line.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, Num};

pub struct Divider {
    b: Base,
    font: Font,
    font_interline_spacing: i64,
    divider_color: String,
    divider_width: i64,
    stroke_color: String,
    text_gravity: Option<String>,
    title_left: bool,
    text_position: String,
    env: Env,
}

impl Divider {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from_case(a, false);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font = Font::from(a, "white", &env.reference("anime").join("Flanker Griffo.otf"));
        Divider {
            font_interline_spacing: -20 + font.interline_spacing,
            divider_color: a.opt_s("divider_color").unwrap_or_else(|| font.color.clone()),
            divider_width: a.i("divider_width", 7),
            stroke_color: a.s("stroke_color", "black"),
            text_gravity: a.opt_s("text_gravity").filter(|s| !s.is_empty()),
            title_left: a.s("title_text_position", "left") == "left",
            text_position: a.s("text_position", "lower right"),
            font,
            env: env.clone(),
            b,
        }
    }

    fn index_text(&self) -> Cmds {
        let b = &self.b;
        let gravity = match &self.text_gravity {
            Some(g) => g.clone(),
            None => (if self.title_left { "west" } else { "east" }).to_string(),
        };
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let size = f(100.0 * self.font.size);
        if b.hide_season_text || b.hide_episode_text {
            let text = if b.hide_season_text { &b.episode_text } else { &b.season_text };
            return cmds![format!("-gravity {gravity}"), format!("-pointsize {size}"), format!("label:\"{text}\"")];
        }
        cmds![
            format!("-gravity {gravity}"),
            format!("-pointsize {size}"),
            format!("label:\"{}\n{}\"", b.season_text, b.episode_text),
        ]
    }

    fn title_text(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let gravity = if self.title_left { "east" } else { "west" };
        cmds![
            format!("-gravity {gravity}"),
            format!("-pointsize {}", f(100.0 * self.font.size)),
            format!("label:\"{}\"", self.b.title_text),
        ]
    }

    fn no_divider(&self) -> bool {
        self.b.title_text.is_empty() || (self.b.hide_season_text && self.b.hide_episode_text)
    }

    fn divider_height(&self, m: &mut Magick) -> i64 {
        if self.no_divider() {
            return 0;
        }
        let pre = cmds![
            format!("-font \"{}\"", self.font.file),
            format!("-interline-spacing {}", self.font_interline_spacing)
        ];
        let a = m.get_text_label_dimensions(&cmds![pre.clone(), self.index_text()], None).height;
        let b = m.get_text_label_dimensions(&cmds![pre, self.title_text()], None).height;
        let h = |n: Num| n.v() as i64;
        h(a).max(h(b))
    }

    fn divider(&self, height: i64, color: &str) -> Cmds {
        if self.no_divider() {
            return vec![];
        }
        cmds![
            stack(cmds![format!("-size {}x{}", self.divider_width, height + 25), format!("xc:\"{color}\"")]),
            "+size",
            "-gravity center",
            "+smush 25",
        ]
    }

    fn text(&self, height: i64, stroke: bool) -> Cmds {
        let color = if stroke { &self.stroke_color } else { &self.divider_color };
        if self.title_left {
            cmds![self.title_text(), self.divider(height, color), self.index_text()]
        } else {
            cmds![self.index_text(), self.divider(height, color), self.title_text()]
        }
    }
}

impl Card for Divider {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let fo = &self.font;
        let gravity = match self.text_position.as_str() {
            "upper left" => "northwest",
            "upper right" => "northeast",
            "right" => "east",
            "lower right" => "southeast",
            "lower left" => "southwest",
            "left" => "west",
            other => return Err(format!("unknown text position \"{other}\"")),
        };
        let height = self.divider_height(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            "-background transparent",
            "-bordercolor transparent",
            format!("-font \"{}\"", fo.file),
            format!("-kerning {}", f(-0.5 * fo.kerning)),
            format!("-strokewidth {}", f(8.0 * fo.stroke_width)),
            format!("-interline-spacing {}", self.font_interline_spacing),
            format!("-interword-spacing {}", fo.interword_spacing),
            stack(cmds![
                format!("-stroke \"{}\"", self.stroke_color),
                self.text(height, true),
                "+smush 25",
                format!("-border 50x{}", 50 + fo.vertical_shift),
                "-blur 0x5",
            ]),
            format!("-gravity {gravity}"),
            "-composite",
            stack(cmds![
                format!("-fill \"{}\"", fo.color),
                "-stroke \"rgba(1, 1, 1, 0.01)\"",
                self.text(height, false),
                "+smush 25",
                format!("-border 50x{}", 50 + fo.vertical_shift),
            ]),
            format!("-gravity {gravity}"),
            "-composite",
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
