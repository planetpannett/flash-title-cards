//! Notification – text on blurred "notification" boxes in a corner.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, is, splitlines, Num};

pub struct Notification {
    b: Base,
    font: Font,
    box_adjustments: [i64; 4],
    edge_color: String,
    edge_width: i64,
    episode_text_color: String,
    episode_text_font_size: f64,
    episode_text_vertical_shift: i64,
    glass_color: String,
    left: bool,
    separator: String,
    env: Env,
}

const TITLE_Y: i64 = 215;
const TITLE_MARGIN: i64 = 50;
const INDEX_Y: i64 = 75;
const INDEX_MARGIN: i64 = 45;
const TEXT_X: i64 = 35;

impl Notification {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from_case(a, false);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font = Font::from(a, "white", &env.reference("music").join("Gotham-Bold.otf"));
        Notification {
            box_adjustments: box_adjustments(a, "box_adjustments"),
            edge_color: a.opt_s("edge_color").unwrap_or_else(|| font.color.clone()),
            edge_width: a.i("edge_width", 5),
            episode_text_color: a.opt_s("episode_text_color").unwrap_or_else(|| font.color.clone()),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_vertical_shift: a.i("episode_text_vertical_shift", 0),
            glass_color: a.s("glass_color", "rgba(0,0,0,0.50)"),
            left: a.s("position", "right") == "left",
            separator: a.s("separator", "-"),
            font,
            env: env.clone(),
            b,
        }
    }

    fn gravity(&self) -> &'static str {
        if self.left { "southwest" } else { "southeast" }
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        let y = TITLE_Y + fo.vertical_shift;
        cmds![
            format!("-gravity {}", self.gravity()),
            format!("-font \"{}\"", fo.file),
            format!("-fill \"{}\"", fo.color),
            format!("-pointsize {}", f(80.0 * fo.size)),
            format!("-interline-spacing {}", is(-10 + fo.interline_spacing)),
            format!("-interword-spacing {}", fo.interword_spacing),
            format!("-kerning {}", f(1.0 * fo.kerning)),
            format!("-annotate {}{}", is(TEXT_X), is(y)),
            format!("\"{}\"", self.b.title_text),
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
        let y = INDEX_Y + self.episode_text_vertical_shift;
        cmds![
            format!("-gravity {}", self.gravity()),
            "-interline-spacing -10",
            "-interword-spacing 0",
            "-kerning 1",
            format!("-pointsize {}", f(40.0 * self.episode_text_font_size)),
            format!("-fill \"{}\"", self.episode_text_color),
            format!("-font {}", q(&self.env.reference("music").join("Gotham-Bold.otf"))),
            format!("-annotate {}{}", is(TEXT_X), is(y)),
            format!("\"{text}\""),
        ]
    }

    fn glass(&self, m: &mut Magick, text: &Cmds, lines: i64, margin: i64, y_offset: i64, adj: [i64; 4]) -> Cmds {
        if text.is_empty() {
            return vec![];
        }
        let d = m.get_text_dimensions(text, Some(100), Num::I(self.font.interline_spacing), lines, false);
        let (w, h) = (d.width.v(), d.height.v());
        let mg = margin as f64;
        let (glass, edge) = if self.left {
            let tl = Coord::new((0 - adj[3]) as f64, HEIGHT as f64 - y_offset as f64 - h - mg / 3.0 - adj[0] as f64);
            let g = Rect::new(
                tl,
                Coord::new(
                    TEXT_X as f64 + w + mg + adj[1] as f64,
                    HEIGHT as f64 - y_offset as f64 + mg / 3.0 + adj[2] as f64,
                ),
            );
            let e = Rect::new(Coord::new(g.end.x - self.edge_width as f64, tl.y), Coord::new(g.end.x, g.end.y));
            (g, e)
        } else {
            let tl = Coord::new(
                WIDTH as f64 - TEXT_X as f64 - w - mg - adj[3] as f64,
                HEIGHT as f64 - y_offset as f64 - h - mg / 3.0 - adj[0] as f64,
            );
            let g = Rect::new(
                tl,
                Coord::new((WIDTH + adj[1]) as f64, HEIGHT as f64 - y_offset as f64 + mg / 3.0 + adj[2] as f64),
            );
            let e = Rect::new(tl, Coord::new(tl.x + self.edge_width as f64, tl.y + g.height()));
            (g, e)
        };
        cmds![
            stack(cmds![
                "-clone 0",
                "-fill white",
                "-colorize 100",
                "-fill black",
                glass.draw(),
                "-alpha off",
                "-write mpr:mask",
                "+delete",
            ]),
            "-mask mpr:mask",
            if self.b.blur { String::new() } else { "-blur 0x12".to_string() },
            "+mask",
            format!("-fill \"{}\"", self.glass_color),
            glass.draw(),
            format!("-fill \"{}\"", self.edge_color),
            edge.draw(),
        ]
    }
}

impl Card for Notification {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let title = self.title();
        let index = self.index();
        let lines = splitlines(&self.b.title_text).len() as i64;
        let g1 = self.glass(m, &title, lines, TITLE_MARGIN, TITLE_Y + self.font.vertical_shift, self.box_adjustments);
        let g2 = self.glass(m, &index, 1, INDEX_MARGIN, INDEX_Y + self.episode_text_vertical_shift, [0; 4]);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            "-density 100",
            resize_and_style(&st),
            g1,
            g2,
            title,
            index,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
