//! Skeleton Crew – title in a rounded outline box, like the Star Wars series.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, int, splitlines, Num};
use std::cell::Cell;

pub struct SkeletonCrew {
    b: Base,
    font_color: String,
    font_size: f64,
    font_vertical_shift: i64,
    episode_text_color: String,
    episode_text_font_size: f64,
    outline_color: String,
    outline_width: Num,
    separator: String,
    stroke_color: String,
    vertical_position: String,
    title_coords: Cell<Option<(Num, Num, Num, Num)>>,
    env: Env,
    r: PathBuf,
}

impl SkeletonCrew {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("skeleton_crew");
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font_color = a.s("font_color", "white");
        let mut vp = a.s("vertical_position", "bottom");
        if vp == "random" {
            let opts = ["bottom", "center", "top"];
            vp = opts[((crate::cards::random_unit() * 3.0) as usize).min(2)].to_string();
        }
        SkeletonCrew {
            font_size: a.fl("font_size", 1.0),
            font_vertical_shift: a.i("font_vertical_shift", 0),
            episode_text_color: a.s("episode_text_color", "transparent"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            outline_color: a.opt_s("outline_color").unwrap_or_else(|| font_color.clone()),
            outline_width: a.opt_f("outline_width").map(Num::F).unwrap_or(Num::I(16)),
            separator: a.s("separator", "•"),
            stroke_color: a.s("stroke_color", "transparent"),
            vertical_position: vp,
            title_coords: Cell::new(None),
            font_color,
            env: env.clone(),
            b,
            r,
        }
    }

    fn main_font(&self) -> String {
        format!("-font {}", q(&self.r.join("SkeletonCrew.otf")))
    }

    fn lines(&self) -> (String, Option<String>) {
        match self.b.title_text.rsplit_once('\n') {
            Some((a, b)) => (a.to_string(), Some(b.to_string())),
            None => (self.b.title_text.clone(), None),
        }
    }

    fn base_y_offset(&self) -> i64 {
        match self.vertical_position.as_str() {
            "top" => 157,
            "center" => 30,
            _ => {
                if self.b.title_text.contains('\n') {
                    60
                } else {
                    217
                }
            }
        }
    }

    fn title_commands(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let (main, bottom) = self.lines();
        let gravity = match self.vertical_position.as_str() {
            "top" => "north",
            "center" => "center",
            _ => "south",
        };
        let y = self.base_y_offset() + self.font_vertical_shift;
        let stroke = if self.stroke_color != "transparent" {
            cmds![format!("-stroke \"{}\"", self.stroke_color), format!("-strokewidth {}", f(4.0 * 1.0))]
        } else {
            vec![]
        };
        let bottom_cmds = match &bottom {
            Some(bt) if !bt.is_empty() => cmds![
                format!("-font {}", q(&self.r.join("SkeletonCrew-Offset.otf"))),
                format!("label:\"{bt}\""),
                "-append"
            ],
            _ => vec![],
        };
        cmds![
            self.main_font(),
            format!("-gravity {gravity}"),
            format!("-pointsize {}", f(200.0 * self.font_size)),
            "-background transparent",
            format!("-fill \"{}\"", self.font_color),
            stack(cmds![self.main_font(), stroke, format!("label:\"{main}\""), bottom_cmds]),
            format!("-geometry +0{}", crate::pyfmt::is(y)),
            "-composite",
        ]
    }

    fn title_coordinates(&self, m: &mut Magick) -> (Num, Num, Num, Num) {
        if let Some(c) = self.title_coords.get() {
            return c;
        }
        let mut tc = self.title_commands();
        tc.pop();
        let d = m.get_text_label_dimensions(&tc, None);
        let (w, h) = (d.width, d.height);
        let mut x_start = Num::I(WIDTH).sub(w).div(Num::I(2));
        let mut x_end = Num::I(WIDTH).add(w).div(Num::I(2));
        let y_offset = Num::I(self.base_y_offset() + self.font_vertical_shift);
        let mut y_start = match self.vertical_position.as_str() {
            "top" => y_offset,
            "center" => Num::I(HEIGHT).sub(h).div(Num::I(2)).add(y_offset),
            _ => Num::I(HEIGHT).sub(h).sub(y_offset),
        };
        let mut y_end = y_start.add(h);
        x_start = x_start.sub(Num::I(56));
        x_end = x_end.add(Num::I(44));
        y_start = y_start.sub(Num::I(50));
        y_end = y_end.add(Num::I(16));
        if splitlines(&self.b.title_text).len() >= 2 {
            y_end = y_end.sub(Num::F(200.0 * self.font_size * 0.65));
        } else {
            y_end = y_end.add(Num::I(20));
        }
        let c = (x_start, y_start, x_end, y_end);
        self.title_coords.set(Some(c));
        c
    }

    fn index_commands(&self, m: &mut Magick) -> Cmds {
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
        let y = Num::I(HEIGHT).sub(self.title_coordinates(m).1).sub(Num::I(35));
        cmds![
            "-kerning 0",
            format!("-pointsize {}", f(50.0 * self.episode_text_font_size)),
            "-gravity south",
            format!("-font \"{}\"", ps(&self.r.join("SF-DistantGalaxy.ttf"))),
            format!("-fill {}", self.episode_text_color),
            "-stroke none",
            "-antialias",
            format!("-annotate +0{} \"{text}\"", y.signed()),
        ]
    }

    fn index_box(&self, m: &mut Magick) -> Cmds {
        if self.b.hide_season_text && self.b.hide_episode_text {
            return vec![];
        }
        let t = self.title_coordinates(m);
        let ic = self.index_commands(m);
        let d = m.get_text_dimensions(&ic, None, Num::I(0), 1, false);
        let (w, h) = (d.width, d.height);
        let y_offset = Num::I(HEIGHT).sub(t.1).sub(Num::I(35));
        let x0 = Num::I(WIDTH).sub(w).div(Num::I(2)).sub(Num::I(24));
        let x1 = Num::I(WIDTH).add(w).div(Num::I(2)).add(Num::I(22));
        let y1 = Num::I(HEIGHT).sub(y_offset);
        let y0 = y1.sub(h);
        let p = |n: Num, k: i64| n.add(Num::I(k));
        cmds![
            format!("-fill \"{}\"", self.outline_color),
            format!("-draw \"path 'M {},{y0} ", p(x0, 20)),
            format!("A 20,20 0 0,0 {x0},{} ", p(y0, 20)),
            format!("L {},{y0} L {},{y0} ", p(x0, 20), p(x1, -10)),
            format!("A 10,10 0 0,1 {x1},{} ", p(y0, 10)),
            format!("L {x1},{} L {x1},{} ", p(y0, 10), p(y1, -20)),
            format!("A 20,20 0 0,1 {},{y1} ", p(x1, -20)),
            format!("L {},{y1} L {},{y1} ", p(x1, -20), p(x0, 10)),
            format!("A 10,10 0 0,1 {x0},{} ", p(y1, -10)),
            format!("L {x0},{} L {x0},{} Z'\"", p(y1, -10), p(y0, 20)),
        ]
    }

    fn border(&self, m: &mut Magick) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let (main, bottom) = self.lines();
        let bottom_s = bottom.clone().unwrap_or_else(|| "None".into());
        let size = f(200.0 * self.font_size);
        let mw = m
            .get_text_dimensions(
                &cmds![self.main_font(), format!("-pointsize {size}"), format!("-annotate +0+0 \"{main}\"")],
                None,
                Num::I(0),
                1,
                false,
            )
            .width;
        let bw = m
            .get_text_dimensions(
                &cmds![self.main_font(), format!("-pointsize {size}"), format!("-annotate +0+0 \"{bottom_s}\"")],
                None,
                Num::I(0),
                1,
                false,
            )
            .width;
        let main_x_start = Num::I(WIDTH).sub(mw).div(Num::I(2));
        let main_x_end = Num::I(WIDTH).add(mw).div(Num::I(2));
        let mut bxs = Num::I(WIDTH).sub(bw).div(Num::I(2));
        let mut bxe = Num::I(WIDTH).add(bw).div(Num::I(2));
        let (mut x0, y0, mut x1, y1) = self.title_coordinates(m);
        let scaled = 72.0 * self.font_size;
        let pymax = |a: Num| if a.v() > 0.0 { a } else { Num::I(0) };
        if bxs.v() < main_x_start.v() || bxe.v() > main_x_end.v() {
            x0 = x0.sub(Num::F(scaled).add(pymax(x0.sub(bxs))));
            x1 = x1.add(Num::F(scaled).add(pymax(bxe.sub(x1))));
        }
        bxs = bxs.sub(Num::I(36));
        bxe = bxe.add(Num::I(36));
        let bottom_text = bottom.filter(|s| !s.is_empty());
        if let Some(bt) = &bottom_text {
            let first = bt.chars().next().unwrap();
            let up = match first {
                'A' | 'J' => Some(40),
                'C' | 'E' | 'G' | '2' => Some(12),
                'M' => Some(24),
                'O' | 'Q' | 'V' | 'X' | 'Y' | '0' => Some(10),
                'W' => Some(5),
                'Z' => Some(9),
                '4' => Some(32),
                '6' => Some(34),
                _ => None,
            };
            if let Some(v) = up {
                bxs = bxs.add(Num::I(int(v as f64 * self.font_size)));
            }
            let last = bt.chars().last().unwrap();
            let lo = match last {
                'a' => Some(-32),
                'b' => Some(-2),
                'd' | 'g' => Some(-10),
                'k' => Some(-18),
                'l' => Some(-36),
                'm' => Some(-22),
                'o' | 'q' | 'y' => Some(-12),
                'p' | '2' => Some(-4),
                'r' => Some(-16),
                's' | 'v' | 'w' | '3' | '8' => Some(-6),
                '5' | '9' => Some(-8),
                '6' => Some(-23),
                '0' => Some(-14),
                _ => None,
            };
            if let Some(v) = lo {
                bxe = bxe.add(Num::I(int(v as f64 * self.font_size)));
            }
        }
        let p = |n: Num, k: i64| n.add(Num::I(k));
        let middle = if bottom_text.is_some() {
            cmds![
                format!("line {},{} {bxs},{} ", p(x0, 30), p(y1, -10), p(y1, -10)),
                format!("arc {},{} {},{} 270,360 ", p(bxs, 10), p(y1, -10), p(bxs, -10), p(y1, 6)),
                format!("line {},{} {bxe},{} ", p(x1, -65), p(y1, -10), p(y1, -10)),
                format!("arc {},{} {},{} 90,180 ", p(bxe, 10), p(y1, -10), p(bxe, -10), p(y1, -26)),
            ]
        } else {
            cmds![format!("line {},{} {},{} ", p(x1, -65), p(y1, -10), p(x0, 30), p(y1, -10))]
        };
        cmds![
            "-fill transparent",
            format!("-stroke \"{}\"", self.outline_color),
            format!("-strokewidth {}", self.outline_width),
            format!("-draw \"arc {},{} {},{} 180,270 ", p(x0, 10), p(y0, 130), p(x0, 130), p(y0, 10)),
            format!("line {},{} {},{} ", p(x0, 65), p(y0, 10), p(x1, -30), p(y0, 10)),
            format!("arc {},{} {x1},{} 270,360 ", p(x1, -60), p(y0, 10), p(y0, 60)),
            format!("line {x1},{} {x1},{} ", p(y0, 30), p(y1, -65)),
            format!("arc {x1},{} {},{} 0,90 ", p(y1, -130), p(x1, -130), p(y1, -10)),
            middle,
            format!("arc {},{} {},{} 90,180 ", p(x0, 60), p(y1, -10), p(x0, 10), p(y1, -60)),
            format!("line {},{} {},{}\"", p(x0, 10), p(y1, -30), p(x0, 10), p(y0, 65)),
            "-stroke none",
        ]
    }
}

impl Card for SkeletonCrew {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let overlay = Magick::get_random_filename(&self.b.source_file, "png");
        let border = self.border(m);
        let ibox = self.index_box(m);
        let itext = self.index_commands(m);
        m.run(&cmds![
            "convert",
            format!("-size \"{TITLE_CARD_SIZE}\""),
            "xc:transparent",
            border,
            ibox,
            itext,
            q(&overlay),
        ]);
        m.run(&cmds![
            "convert",
            stack(cmds![q(&self.b.source_file), resize_and_style(&st)]),
            q(&overlay),
            "-compose over",
            "-composite",
            self.title_commands(),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        m.delete_intermediate_images(&[&overlay]);
        Ok(())
    }
}
