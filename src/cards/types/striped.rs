//! Striped – the image shows through slanted stripes on a solid colour.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fs, is, splitlines, Num};

struct Distribution {
    distribution: Option<Vec<String>>,
    order: Vec<String>,
    sizes: Vec<(String, [i64; 2])>,
    repeating: bool,
}

impl Distribution {
    fn new(polygons: &str) -> Distribution {
        let s = polygons.to_lowercase();
        let defaults = vec![("s".to_string(), [15, 40]), ("m".to_string(), [50, 200]), ("l".to_string(), [250, 500])];
        let parse_sizes = |items: &[String]| -> Vec<(String, [i64; 2])> {
            items
                .iter()
                .map(|r| {
                    if r.contains('-') {
                        let v: Vec<i64> = r.split('-').filter_map(|x| x.parse().ok()).collect();
                        (r.clone(), [v.first().copied().unwrap_or(0), v.get(1).copied().unwrap_or(0)])
                    } else {
                        let n = r.parse().unwrap_or(0);
                        (r.clone(), [n, n])
                    }
                })
                .collect()
        };
        let mut d = Distribution { distribution: None, order: vec![], sizes: defaults.clone(), repeating: false };
        if let Some(inner) = s.strip_prefix("random[").and_then(|x| x.strip_suffix(']')) {
            if inner.chars().all(|c| "sml".contains(c)) {
                d.distribution = Some(inner.chars().map(|c| c.to_string()).collect());
            } else {
                let items: Vec<String> = inner.split(',').map(|x| x.to_string()).collect();
                d.sizes = parse_sizes(&items);
                d.distribution = Some(items);
            }
        } else {
            let mut st = s.clone();
            if st.ends_with('+') {
                d.repeating = true;
                st.pop();
            }
            if st.chars().all(|c| "sml".contains(c)) {
                d.order = st.chars().map(|c| c.to_string()).collect();
            } else {
                d.order = st.split(',').map(|x| x.to_string()).collect();
                d.sizes = parse_sizes(&d.order);
            }
        }
        d
    }

    fn size(&self, key: &str) -> [i64; 2] {
        self.sizes.iter().find(|(k, _)| k == key).map(|(_, v)| *v).unwrap_or([0, 0])
    }

    fn generate(&self, inset: i64, spacing: i64) -> Vec<i64> {
        let mut x = inset;
        let mut c = vec![inset];
        let step = |x: &mut i64, key: &str, c: &mut Vec<i64>| {
            let s = self.size(key);
            *x += randint(s[0], s[1].min(WIDTH - inset)).unwrap_or(s[0]);
            c.push(*x);
            *x += spacing;
            c.push(*x);
        };
        if let Some(dist) = &self.distribution {
            while x < WIDTH - inset {
                let i = ((random_unit() * dist.len() as f64) as usize).min(dist.len() - 1);
                step(&mut x, &dist[i], &mut c);
            }
            return c;
        }
        let order: Vec<String> = if self.repeating { (0..100).flat_map(|_| self.order.iter().cloned()).collect() } else { self.order.clone() };
        for key in order {
            if self.repeating && x > WIDTH - inset {
                break;
            }
            step(&mut x, &key, &mut c);
        }
        c
    }
}

pub struct Striped {
    b: Base,
    font: Font,
    font_interline_spacing: i64,
    angle: f64,
    episode_text_color: String,
    episode_text_font_size: f64,
    episode_text_vertical_shift: i64,
    inset: i64,
    inter_stripe_spacing: i64,
    overlay_color: String,
    distribution: Distribution,
    separator: String,
    text_position: String,
    env: Env,
}

impl Striped {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from_case(a, false);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font = Font::from(a, "black", &env.reference("shape").join("Golca Bold Italic.ttf"));
        Striped {
            font_interline_spacing: -20 + font.interline_spacing,
            angle: a.fl("angle", 79.5),
            episode_text_color: a.s("episode_text_color", "crimson"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_vertical_shift: a.i("episode_text_vertical_shift", 0),
            inset: a.i("inset", 50),
            inter_stripe_spacing: a.i("inter_stripe_spacing", 8),
            overlay_color: a.s("overlay_color", "white"),
            distribution: Distribution::new(a.s("polygons", "random[ssmmmlll]").trim()),
            separator: a.s("separator", " - "),
            text_position: a.s("text_position", "lower left"),
            font,
            env: env.clone(),
            b,
        }
    }

    fn gravity(&self) -> &'static str {
        match self.text_position.as_str() {
            "upper left" => "northwest",
            "upper right" => "northeast",
            "lower right" => "southeast",
            _ => "southwest",
        }
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        let y = 35 + fo.vertical_shift;
        cmds![
            format!("-font \"{}\"", fo.file),
            format!("-fill \"{}\"", fo.color),
            format!("-pointsize {}", f(100.0 * fo.size)),
            format!("-interline-spacing {}", is(self.font_interline_spacing)),
            format!("-interword-spacing {}", is(25 + fo.interword_spacing)),
            format!("-kerning {}", f(-2.0 * fo.kerning)),
            format!("-gravity {}", self.gravity()),
            format!("-annotate {}{} \"{}\"", is(50), is(y), self.b.title_text),
        ]
    }

    fn title_dims(&self, m: &mut Magick) -> crate::magick::Dimensions {
        m.get_text_dimensions(
            &self.title(),
            Some(100),
            Num::I(self.font_interline_spacing),
            splitlines(&self.b.title_text).len() as i64,
            false,
        )
    }

    fn index(&self, m: &mut Magick) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let text = if b.hide_season_text {
            b.episode_text.clone()
        } else if b.hide_episode_text {
            b.season_text.clone()
        } else {
            format!("{}{}{}", b.season_text, self.separator, b.episode_text)
        };
        let h = self.title_dims(m).height;
        let y = Num::I(50 + self.font_interline_spacing).add(h).sub(Num::I(25)).add(Num::I(self.episode_text_vertical_shift));
        cmds![
            format!("-font \"{}\"", ps(&self.env.reference("shape").join("Golca Bold Italic.ttf"))),
            format!("-fill \"{}\"", self.episode_text_color),
            format!("-pointsize {}", f(45.0 * self.episode_text_font_size)),
            "-kerning 1.0",
            "-interword-spacing 10",
            "-interline-spacing -10",
            format!("-gravity {}", self.gravity()),
            format!("-annotate {}{} \"{text}\"", is(55), y.signed()),
        ]
    }

    fn polygons(&self, m: &mut Magick) -> Vec<String> {
        let coords = self.distribution.generate(self.inset, self.inter_stripe_spacing);
        let slope = (self.angle * std::f64::consts::PI / 180.0).tan();
        let x_at = |y: f64, b: f64| (y / slope) + b;
        let td = self.title_dims(m);
        let ic = self.index(m);
        let id = m.get_text_dimensions(&ic, None, Num::I(0), 1, false);
        let text_width = td.width.v().max(id.width.v()) + 50.0;
        let text_height = td.height.v() + id.height.v() + self.font.vertical_shift as f64 + 55.0;
        let min_h3 = (HEIGHT / 2) / 3;
        let mut out = Vec::new();
        for pair in coords.chunks(2) {
            if pair.len() < 2 {
                break;
            }
            let (b0, b1) = (pair[0] as f64, pair[1] as f64);
            let mut top_bound = self.inset as f64;
            let mut bottom_bound = (HEIGHT - self.inset) as f64;
            let tp = self.text_position.as_str();
            if (tp == "upper left" && x_at(text_height, b0) < text_width)
                || (tp == "upper right" && x_at(text_height, b1) > WIDTH as f64 - text_width)
            {
                top_bound = text_height;
            } else if (tp == "lower left" && x_at(text_height, b0) < text_width)
                || (tp == "lower right" && x_at(text_height, b1) > WIDTH as f64 - text_width)
            {
                bottom_bound = HEIGHT as f64 - text_height;
            }
            let top_y = randint(top_bound as i64, HEIGHT / 2 - min_h3).unwrap_or(HEIGHT / 2 - min_h3);
            let bottom_y = randint(HEIGHT / 2 + min_h3, bottom_bound as i64).unwrap_or(HEIGHT / 2 + min_h3);
            let pts = [
                Coord::new(x_at((HEIGHT - bottom_y) as f64, b0), bottom_y as f64),
                Coord::new(x_at((HEIGHT - bottom_y) as f64, b1), bottom_y as f64),
                Coord::new(x_at((HEIGHT - top_y) as f64, b1), top_y as f64),
                Coord::new(x_at((HEIGHT - top_y) as f64, b0), top_y as f64),
            ];
            let in_bounds = pts.iter().all(|p| (0.0..=WIDTH as f64).contains(&p.x) && (0.0..=HEIGHT as f64).contains(&p.y));
            if in_bounds {
                out.push(format!("polygon {} {} {} {}", pts[0].s(), pts[1].s(), pts[2].s(), pts[3].s()));
            }
        }
        out
    }
}

impl Card for Striped {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let mask = Magick::get_random_filename(&self.b.source_file, "webp");
        let polys = self.polygons(m);
        m.run(&cmds![
            "convert",
            format!("-size {WIDTH}x{HEIGHT}"),
            "xc:white",
            "-fill black",
            "-draw \"",
            polys,
            format!("\" {}", q(&mask)),
        ]);
        let index = self.index(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            "-density 100",
            resize_and_style(&st),
            stack(cmds![format!("-size \"{TITLE_CARD_SIZE}\""), format!("xc:\"{}\"", self.overlay_color)]),
            q(&mask),
            "-composite",
            self.title(),
            index,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        m.delete_intermediate_images(&[&mask]);
        let _ = fs;
        Ok(())
    }
}
