//! Overline – small title text with a line through the season/episode text above it.
use crate::cards::*;
use crate::magick::{escape_chars as esc, Dimensions, Magick};
use crate::pyfmt::{f, fx, Num};

pub struct Overline {
    b: Base,
    font: Font,
    episode_text_color: String,
    episode_text_font_size: f64,
    hide_line: bool,
    line_color: String,
    line_top: bool,
    line_width: i64,
    omit_gradient: bool,
    separator: String,
    env: Env,
}

impl Overline {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font = Font::from(a, "white", &env.reference("overline").join("HelveticaNeueMedium.ttf"));
        let episode_text_color = a.opt_s("episode_text_color").unwrap_or_else(|| font.color.clone());
        Overline {
            line_color: a.opt_s("line_color").unwrap_or_else(|| episode_text_color.clone()),
            episode_text_color,
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            hide_line: a.b("hide_line", false),
            line_top: a.s("line_position", "top") == "top",
            line_width: a.i("line_width", 9),
            omit_gradient: a.b("omit_gradient", false),
            separator: a.s("separator", "-"),
            font,
            env: env.clone(),
            b,
        }
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        let vp = fo.vertical_shift + if self.line_top { 70 } else { 110 };
        let ils = if self.line_top { 25 } else { -25 } + fo.interline_spacing;
        cmds![
            "-density 200",
            "-gravity south",
            format!("-font \"{}\"", fo.file),
            format!("-fill \"{}\"", fo.color),
            format!("-pointsize {}", f(55.0 * fo.size)),
            format!("-strokewidth {}", f(5.0 * fo.stroke_width)),
            "-stroke black",
            format!("-kerning {}", f(-2.0 * fo.kerning)),
            format!("-interline-spacing {ils}"),
            format!("-interword-spacing {}", 50 + fo.interword_spacing),
            format!("-annotate +0+{vp} \"{}\"", self.b.title_text),
        ]
    }

    fn index(&self) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let text = if b.hide_season_text {
            b.episode_text.clone()
        } else if b.hide_episode_text {
            b.season_text.clone()
        } else {
            format!("{} {} {}", b.season_text, self.separator, b.episode_text)
        };
        let vs = self.font.vertical_shift + if self.line_top { 232 } else { 65 };
        cmds![
            "-density 200",
            "-gravity south",
            format!("-font {}", q(&self.env.reference("standard").join("Proxima Nova Semibold.otf"))),
            format!("-fill \"{}\"", self.episode_text_color),
            "-strokewidth 2",
            format!("-pointsize {}", fx(22.0 * self.episode_text_font_size, 1)),
            "-interword-spacing 18",
            "-kerning -2",
            format!("-annotate +0+{vs} \"{text}\""),
        ]
    }

    fn lines(&self, t: Dimensions, i: Dimensions) -> Cmds {
        if self.hide_line {
            return vec![];
        }
        let vp = HEIGHT - (self.font.vertical_shift + if self.line_top { 265 } else { 98 });
        let vp = vp as f64;
        let lw = self.line_width as f64 / 2.0;
        let (tw, iw) = (t.width.v(), i.width.v());
        let w = WIDTH as f64;
        let (left, right) = if self.b.hide_season_text && self.b.hide_episode_text {
            (
                Rect::new(Coord::new((w - tw) / 2.0 + 30.0, vp - lw), Coord::new((w + tw) / 2.0 - 30.0, vp + lw)),
                Rect::new(Coord::new(0.0, 0.0), Coord::new(0.0, 0.0)),
            )
        } else {
            let l = Rect::new(Coord::new((w - tw) / 2.0 + 30.0, vp - lw), Coord::new((w - iw) / 2.0 - 10.0, vp + lw));
            let r = Rect::new(Coord::new((w + iw) / 2.0 + 10.0, vp - lw), Coord::new((w + tw) / 2.0 - 30.0, vp + lw));
            if l.start.x > l.end.x
                || r.start.x > r.end.x
                || l.end.x - l.start.x < 20.0
                || r.end.x - r.start.x < 20.0
            {
                return vec![];
            }
            (l, r)
        };
        cmds![format!("-fill \"{}\"", self.line_color), "-stroke black", "-strokewidth 2", left.draw(), right.draw()]
    }
}

impl Card for Overline {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let t = m.get_text_dimensions(&self.title(), None, Num::I(0), 1, false);
        let i = m.get_text_dimensions(&self.index(), None, Num::I(0), 1, false);
        let gradient = if self.omit_gradient {
            vec![]
        } else {
            cmds![q(&self.env.reference("overline").join("small_gradient.png")), "-composite"]
        };
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            gradient,
            self.title(),
            self.index(),
            self.lines(t, i),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
