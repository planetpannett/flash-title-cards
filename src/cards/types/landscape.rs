//! Landscape – big centred title in a box, for landscape shots.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{fx, Num};

#[derive(PartialEq)]
enum Darken {
    No,
    Box,
    All,
}

pub struct Landscape {
    b: Base,
    font_color: String,
    font_file: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_size: f64,
    font_kerning: f64,
    font_vertical_shift: i64,
    add_bounding_box: bool,
    blur_box: bool,
    box_adjustments: [i64; 4],
    box_blur_profile: String,
    box_color: String,
    box_width: i64,
    darken: Darken,
    darken_color: String,
    rounding_radius: i64,
    shadow_color: String,
    env: Env,
}

type Coords = [Num; 4];

impl Landscape {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        let font_color = a.s("font_color", "white");
        let darken = match a.opt_s("darken").as_deref() {
            None | Some("box") => Darken::Box,
            Some("all") => Darken::All,
            Some(v) => match v.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" | "t" | "y" => Darken::All,
                _ => Darken::No,
            },
        };
        Landscape {
            font_file: a.opt_s("font_file").unwrap_or_else(|| ps(&env.reference("landscape").join("Geometos.ttf"))),
            font_interline_spacing: a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_size: a.fl("font_size", 1.0),
            font_kerning: a.fl("font_kerning", 1.0),
            font_vertical_shift: a.i("font_vertical_shift", 0),
            add_bounding_box: a.b("add_bounding_box", true),
            blur_box: a.b("blur_box", false),
            box_adjustments: box_adjustments(a, "box_adjustments"),
            box_blur_profile: a.s("box_blur_profile", "0x12"),
            box_color: a.opt_s("box_color").unwrap_or_else(|| font_color.clone()),
            box_width: a.i("box_width", 10),
            darken,
            darken_color: a.s("darken_color", "#00000030"),
            rounding_radius: a.i("rounding_radius", 0),
            shadow_color: a.s("shadow_color", "black"),
            font_color,
            env: env.clone(),
            b,
        }
    }

    fn rect(&self, c: Coords) -> String {
        if self.rounding_radius > 0 {
            format!(
                "roundrectangle {},{},{},{} {},{}",
                c[0], c[1], c[2], c[3], self.rounding_radius, self.rounding_radius
            )
        } else {
            format!("rectangle {},{},{},{}", c[0], c[1], c[2], c[3])
        }
    }

    fn darken_commands(&self, c: Coords) -> Cmds {
        if self.b.blur || self.darken == Darken::No {
            return vec![];
        }
        if self.darken == Darken::Box {
            return cmds![format!("-fill \"{}\"", self.darken_color), format!("-draw \"{}\"", self.rect(c))];
        }
        cmds![
            stack(cmds![format!("-size \"{TITLE_CARD_SIZE}\""), format!("xc:\"{}\"", self.darken_color)]),
            "-gravity center",
            "-composite",
        ]
    }

    fn blur_commands(&self, c: Coords) -> Cmds {
        if self.b.blur || !self.blur_box {
            return vec![];
        }
        cmds![
            stack(cmds![
                "-clone 0",
                format!("-crop {}x{}+0+0", c[2].sub(c[0]), c[3].sub(c[1])),
                format!("-blur {}", self.box_blur_profile),
            ]),
            format!("-geometry -{}-20", Num::I(self.box_width).div(Num::I(2))),
            "-composite",
        ]
    }

    fn text_cmds(&self) -> Cmds {
        cmds![
            format!("-font \"{}\"", self.font_file),
            "-gravity center",
            format!("-pointsize {}", fx(150.0 * self.font_size, 1)),
            format!("-interline-spacing {}", fx((60 + self.font_interline_spacing) as f64, 1)),
            format!("-interword-spacing {}", fx((40 + self.font_interword_spacing) as f64, 1)),
            format!("-kerning {}", fx(40.0 * self.font_kerning, 2)),
            format!("-fill \"{}\"", self.font_color),
            format!("label:\"{}\"", self.b.title_text),
        ]
    }

    fn bounding_box(&self, m: &mut Magick) -> Coords {
        if !self.add_bounding_box {
            return [Num::I(0); 4];
        }
        let d = m.get_text_label_dimensions(&cmds!["-background none", self.text_cmds()], None);
        let (w, h) = (d.width, d.height.add(Num::I(20)));
        let mut x0 = Num::I(WIDTH).sub(w).div(Num::I(2));
        let mut x1 = Num::I(WIDTH).add(w).div(Num::I(2));
        let mut y0 = Num::I(HEIGHT).sub(h).div(Num::I(2));
        let mut y1 = Num::I(HEIGHT).add(h).div(Num::I(2));
        y1 = y1.sub(Num::I(35));
        let vs = Num::I(self.font_vertical_shift);
        y0 = y0.add(vs);
        y1 = y1.add(vs);
        let adj = self.box_adjustments;
        x0 = x0.sub(Num::I(150 + adj[3]));
        x1 = x1.add(Num::I(150 + adj[1]));
        y0 = y0.sub(Num::I(150 + adj[0]));
        y1 = y1.add(Num::I(150 + adj[2]));
        [x0, y0, x1, y1]
    }

    fn box_commands(&self, c: Coords) -> Cmds {
        if !self.add_bounding_box {
            return vec![];
        }
        add_drop_shadow(
            cmds![
                format!("-size {TITLE_CARD_SIZE}"),
                "xc:None",
                "-fill transparent",
                format!("-strokewidth {}", self.box_width),
                format!("-stroke \"{}\"", self.box_color),
                format!("-draw \"{}\"", self.rect(c)),
            ],
            &shadow(85, 3, 10, 10),
            0.0,
            0.0,
            &self.shadow_color,
            true,
        )
    }
}

impl Card for Landscape {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        if self.b.title_text.is_empty() {
            m.run(&cmds![
                format!("convert {}", q(&self.b.source_file)),
                resize_and_style(&st),
                self.darken_commands([Num::I(0); 4]),
                q(&self.b.card_file),
            ]);
            return Ok(());
        }
        let bb = self.bounding_box(m);
        m.run(&cmds![
            "convert",
            q(&self.b.source_file),
            resize_and_style(&st),
            self.darken_commands(bb),
            self.blur_commands(bb),
            add_drop_shadow(self.text_cmds(), &shadow(85, 3, 10, 10), 0.0, self.font_vertical_shift as f64, &self.shadow_color, true),
            self.box_commands(bb),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
