//! Tinted Glass – title and episode text on blurred, tinted "glass" boxes.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fxs, splitlines, Num};

pub struct TintedGlass {
    b: Base,
    line_count: i64,
    font_file: String,
    font_size: f64,
    font_color: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_kerning: f64,
    font_vertical_shift: i64,
    box_adjustments: [i64; 4],
    episode_text_color: String,
    episode_text_position: String,
    glass_color: String,
    rounding_radius: i64,
    vertical_adjustment: i64,
    env: Env,
}

#[derive(Clone, Copy)]
struct BoxC {
    x0: Num,
    y0: Num,
    x1: Num,
    y1: Num,
}

impl TintedGlass {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        let line_count = splitlines(&b.title_text).len() as i64;
        b.title_text = esc(&b.title_text);
        b.episode_text = esc(&b.episode_text);
        TintedGlass {
            line_count,
            font_file: a
                .opt_s("font_file")
                .unwrap_or_else(|| ps(&env.reference("star_wars").join("HelveticaNeue-Bold.ttf"))),
            font_size: a.fl("font_size", 1.0),
            font_color: a.s("font_color", "white"),
            font_interline_spacing: -50 + a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_kerning: a.fl("font_kerning", 1.0),
            font_vertical_shift: a.i("font_vertical_shift", 0),
            box_adjustments: box_adjustments(a, "box_adjustments"),
            episode_text_color: a.s("episode_text_color", "SlateGray1"),
            episode_text_position: a.s("episode_text_position", "center"),
            glass_color: a.s("glass_color", "rgba(25, 25, 25, 0.7)"),
            rounding_radius: a.i("rounding_radius", 40),
            vertical_adjustment: a.i("vertical_adjustment", 0) - 50,
            env: env.clone(),
            b,
        }
    }

    fn blur_rectangle(&self, c: BoxC, radius: i64) -> Cmds {
        let draw = format!("{},{} {},{} {radius},{radius}", c.x0, c.y0, c.x1, c.y1);
        cmds![
            stack(cmds![
                "-clone 0",
                "-fill white",
                "-colorize 100",
                "-fill black",
                format!("-draw \"roundrectangle {draw}\""),
                "-alpha off",
                "-write mpr:mask",
                "+delete",
            ]),
            "-mask mpr:mask",
            if !self.b.blur { "-blur 0x6".to_string() } else { String::new() },
            "+mask",
            format!("-fill \"{}\"", self.glass_color),
            format!("-draw \"roundrectangle {draw}\""),
        ]
    }

    fn title_commands(&self) -> Cmds {
        let vs = 300 + self.font_vertical_shift + self.vertical_adjustment;
        cmds![
            "-gravity south",
            format!("-font \"{}\"", self.font_file),
            format!("-pointsize {}", f(200.0 * self.font_size)),
            format!("-interline-spacing {}", self.font_interline_spacing),
            format!("-interword-spacing {}", 40 + self.font_interword_spacing),
            format!("-kerning {}", f(-5.0 * self.font_kerning)),
            format!("-fill \"{}\"", self.font_color),
            format!("-annotate +0+{vs} \"{}\"", self.b.title_text),
        ]
    }

    fn title_box(&self, m: &mut Magick) -> BoxC {
        let d = m.get_text_dimensions(
            &self.title_commands(),
            None,
            Num::I(self.font_interline_spacing),
            self.line_count,
            false,
        );
        let (w, h) = (d.width, d.height);
        let mut x_start = Num::I(WIDTH).sub(w).div(Num::I(2));
        let mut x_end = Num::I(WIDTH).add(w).div(Num::I(2));
        let mut y_start = Num::I(HEIGHT - 300).sub(h);
        let mut y_end = Num::I(HEIGHT - 300);
        x_start = x_start.sub(Num::I(40));
        x_end = x_end.add(Num::I(28));
        y_start = y_start.add(Num::I(12));
        let shift = Num::I(self.font_vertical_shift + self.vertical_adjustment);
        y_start = y_start.sub(shift);
        y_end = y_end.sub(shift);
        let a = self.box_adjustments;
        x_start = x_start.sub(Num::I(a[3]));
        x_end = x_end.add(Num::I(a[1]));
        y_start = y_start.sub(Num::I(a[0]));
        y_end = y_end.add(Num::I(a[2]));
        BoxC { x0: x_start, y0: y_start, x1: x_end, y1: y_end }
    }

    fn episode_commands(&self, m: &mut Magick, t: BoxC) -> Cmds {
        if self.b.hide_episode_text {
            return vec![];
        }
        let pos = self.episode_text_position.as_str();
        let (gravity, x, mut y) = match pos {
            "center" => ("south", Num::I(0), Num::I(150)),
            "left" => ("southwest", t.x0.add(Num::I(30)), Num::I(150)),
            "right" => ("southeast", Num::I(WIDTH).sub(t.x1).add(Num::I(25)), Num::I(150)),
            _ => ("center", Num::I(0), Num::I(0)),
        };
        y = y.add(Num::I(self.vertical_adjustment));
        let position = format!("{}{}", fxs(x.v(), 1), fxs(y.v(), 1));
        let command = cmds![
            format!("-gravity {gravity}"),
            format!("-font {}", q(&self.env.reference("star_wars").join("HelveticaNeue-Bold.ttf"))),
            format!("-fill \"{}\"", self.episode_text_color),
            "-pointsize 75",
            "+kerning",
            "-interword-spacing 0",
            format!("-annotate {position} \"{}\"", self.b.episode_text),
        ];
        let d = m.get_text_dimensions(&command, None, Num::I(0), 1, false);
        let (w, h) = (d.width, d.height);
        let (mut x_start, mut x_end) = (Num::I(0), Num::I(0));
        match pos {
            "center" => {
                x_start = Num::I(WIDTH).sub(w).div(Num::I(2)).sub(Num::I(30));
                x_end = Num::I(WIDTH).add(w).div(Num::I(2)).add(Num::I(20));
            }
            "left" => {
                x_start = t.x0;
                x_end = t.x0.add(w).add(Num::I(30 + 20));
            }
            "right" => {
                x_start = t.x1.sub(w).sub(Num::I(30 + 20));
                x_end = t.x1;
            }
            _ => {}
        }
        let y_start = Num::I(HEIGHT - 150).sub(h).sub(Num::I(7)).sub(Num::I(self.vertical_adjustment));
        let y_end = Num::I(HEIGHT - 150).add(Num::I(10)).sub(Num::I(self.vertical_adjustment));
        cmds![self.blur_rectangle(BoxC { x0: x_start, y0: y_start, x1: x_end, y1: y_end }, 20), command]
    }
}

impl Card for TintedGlass {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let tb = self.title_box(m);
        let episode = self.episode_commands(m, tb);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            resize_and_style(&st),
            self.blur_rectangle(tb, self.rounding_radius),
            self.title_commands(),
            episode,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
