//! Marvel – a white border with the title in a black box along the bottom.
use crate::cards::*;
use crate::magick::{escape_chars as esc, Dimensions, Magick};
use crate::pyfmt::{f, is, Num};
use std::cell::Cell;

pub struct Marvel {
    b: Base,
    font: Font,
    modifier: Cell<f64>,
    border_color: String,
    border_size: i64,
    episode_text_color: String,
    compact: bool,
    fit_text: bool,
    hide_border: bool,
    text_box_color: String,
    text_box_height: i64,
    env: Env,
}

impl Marvel {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        Marvel {
            font: Font::from(a, "white", &env.reference("marvel").join("Qualion ExtraBold.ttf")),
            modifier: Cell::new(1.0),
            border_color: a.s("border_color", "white"),
            border_size: a.i("border_size", 55),
            episode_text_color: a.s("episode_text_color", "#C9C9C9"),
            compact: a.s("episode_text_location", "fixed") == "compact",
            fit_text: a.b("fit_text", true),
            hide_border: a.b("hide_border", false),
            text_box_color: a.s("text_box_color", "black"),
            text_box_height: a.i("text_box_height", 200),
            env: env.clone(),
            b,
        }
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        let md = self.modifier.get();
        let vs = 820.0 + fo.vertical_shift as f64 - ((md - 1.0) * -10.0);
        cmds![
            format!("-font \"{}\"", fo.file),
            format!("-fill \"{}\"", fo.color),
            format!("-pointsize {}", f(150.0 * fo.size * md)),
            format!("-kerning {}", f(1.0 * fo.kerning * md)),
            format!("-interline-spacing {}", fo.interline_spacing),
            format!("-interword-spacing {}", fo.interword_spacing),
            "-gravity center",
            format!("-annotate +0+{} \"{}\"", f(vs), self.b.title_text),
        ]
    }

    fn side_text(&self, t: Dimensions, hide: bool, text: &str, compact_gravity: &str, fixed_gravity: &str) -> Cmds {
        if hide {
            return vec![];
        }
        let y = 810 + self.font.vertical_shift;
        let tc = if self.compact {
            let x = Num::I(WIDTH).add(t.width).div(Num::I(2)).add(Num::I(20));
            cmds![format!("-gravity {compact_gravity}"), format!("-annotate {}{} \"{text}\"", x.signed(), is(y))]
        } else {
            cmds![format!("-gravity {fixed_gravity}"), format!("-annotate +{}{} \"{text}\"", self.border_size, is(y))]
        };
        cmds![
            format!("-font {}", q(&self.env.reference("marvel").join("Qualion ExtraBold.ttf"))),
            format!("-fill \"{}\"", self.episode_text_color),
            format!("-pointsize {}", f(70.0 * self.modifier.get())),
            "-kerning 1",
            "-interword-spacing 15",
            tc,
        ]
    }

    fn season(&self, t: Dimensions) -> Cmds {
        self.side_text(t, self.b.hide_season_text, &self.b.season_text, "east", "west")
    }
    fn episode(&self, t: Dimensions) -> Cmds {
        self.side_text(t, self.b.hide_episode_text, &self.b.episode_text, "west", "east")
    }

    fn scale_text(&self, m: &mut Magick, t: Dimensions) -> Dimensions {
        if !self.fit_text {
            return t;
        }
        let s = m.get_text_dimensions(&self.season(t), None, Num::I(0), 1, true);
        let e = m.get_text_dimensions(&self.episode(t), None, Num::I(0), 1, true);
        let half = t.width.v() / 2.0;
        let mut left = half + s.width.v();
        let mut right = half + e.width.v();
        left += if self.b.hide_season_text { 0.0 } else { 40.0 };
        right += if self.b.hide_episode_text { 0.0 } else { 40.0 };
        let max_width = (WIDTH as f64 / 2.0) - self.border_size as f64;
        if left > max_width || right > max_width {
            self.modifier.set((max_width / left).min(max_width / right));
        }
        if self.modifier.get() < 1.0 {
            return m.get_text_dimensions(&self.title(), None, Num::I(0), 1, false);
        }
        t
    }
}

impl Card for Marvel {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let border_size = if self.hide_border { 0 } else { self.border_size };
        let processing =
            cmds![resize_and_style(&st), format!("-resize {}x", WIDTH - border_size), format!("-extent {TITLE_CARD_SIZE}")];
        let t = m.get_text_dimensions(&self.title(), None, Num::I(0), 1, false);
        let t = self.scale_text(m, t);
        let border = if self.hide_border {
            vec![]
        } else {
            let bs = self.border_size as f64;
            cmds![
                format!("-fill \"{}\"", self.border_color),
                Rect::new(Coord::new(0.0, 0.0), Coord::new(bs, HEIGHT as f64)).draw(),
                Rect::new(Coord::new(0.0, 0.0), Coord::new(WIDTH as f64, bs)).draw(),
                Rect::new(Coord::new(WIDTH as f64 - bs, 0.0), Coord::new(WIDTH as f64, HEIGHT as f64)).draw(),
            ]
        };
        let bottom = cmds![
            format!("-fill \"{}\"", self.text_box_color),
            Rect::new(Coord::new(0.0, (HEIGHT - self.text_box_height) as f64), Coord::new(WIDTH as f64, HEIGHT as f64))
                .draw(),
        ];
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            processing.clone(),
            border,
            bottom,
            self.title(),
            self.season(t),
            self.episode(t),
            add_overlay_mask(&st, &self.b.source_file, Some(processing), 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
