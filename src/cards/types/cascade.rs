//! Cascade – the title echoed above and below itself, fading out, on a glass panel.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Dimensions, Magick};
use crate::pyfmt::{f, int, is, splitlines, Num};

/// TitleCardMaker's SequenceGenerator, e.g. "66,/2" = 66, 33, 16.5, ...
struct Sequence {
    values: Vec<String>,
    bounds: (i64, i64),
}

impl Sequence {
    fn take(&self, n: usize) -> Vec<Num> {
        let clamp = |v: f64| -> Num {
            let (lo, hi) = self.bounds;
            if v <= lo as f64 {
                Num::I(lo)
            } else if v > hi as f64 {
                Num::I(hi)
            } else {
                Num::F(v)
            }
        };
        let mut out = Vec::new();
        let (mut index, mut value) = (0usize, 0.0f64);
        let mut op: Option<(char, f64)> = None;
        while out.len() < n {
            if index < self.values.len() {
                let v = &self.values[index];
                if v.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                    op = None;
                    index += 1;
                    value = v.parse().unwrap_or(0.0);
                    out.push(clamp(value));
                    continue;
                }
                let mut chars = v.chars();
                let o = chars.next().unwrap_or('+');
                op = Some((o, chars.as_str().parse().unwrap_or(0.0)));
            }
            if let Some((o, step)) = op {
                match o {
                    '+' => value += step,
                    '-' => value -= step,
                    '/' => value /= step,
                    _ => value *= step,
                }
                index += 1;
                out.push(clamp(value));
                continue;
            }
            index += 1;
            value = self.values.last().and_then(|v| v.parse().ok()).unwrap_or(0.0);
            out.push(clamp(value));
        }
        out
    }
}

pub struct Cascade {
    b: Base,
    raw_title: String,
    font: Font,
    allow_kanji: bool,
    alt_text: String,
    alt_text_color: String,
    cascade_count: i64,
    alphas: Sequence,
    cropping: Sequence,
    cascade_fill_color: String,
    cascade_outline_color: String,
    cascade_width: i64,
    episode_text_color: String,
    episode_text_font_size: f64,
    enable_glass: bool,
    glass_color: String,
    glass_edge_color: String,
    italicize: bool,
    env: Env,
    r: PathBuf,
}

impl Cascade {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("cascade");
        let mut b = Base::from(a);
        let raw_title = b.title_text.clone();
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let font = Font::from(a, "white", &r.join("SpockEssAlt1.ttf"));
        let episode_text_color = a.opt_s("episode_text_color").unwrap_or_else(|| font.color.clone());
        let split = |s: String| s.split(',').map(|x| x.to_string()).collect::<Vec<_>>();
        Cascade {
            raw_title,
            allow_kanji: a.b("allow_kanji_episode_text", false),
            alt_text: esc(&a.opt_s("alt_text").unwrap_or_else(|| a.s("series_name", "").to_uppercase())),
            alt_text_color: a.opt_s("alt_text_color").unwrap_or_else(|| episode_text_color.clone()),
            cascade_count: a.i("cascade_count", 2),
            alphas: Sequence { values: split(a.s("cascade_alphas", "66,/2")), bounds: (0, 100) },
            cropping: Sequence { values: split(a.s("cascade_cropping", "66,/2")), bounds: (1, 100) },
            cascade_fill_color: a.s("cascade_fill_color", "transparent"),
            cascade_outline_color: a.s("cascade_outline_color", "white"),
            cascade_width: a.i("cascade_width", 5),
            episode_text_color,
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            enable_glass: a.b("enable_glass", true),
            glass_color: a.s("glass_color", "rgba(0,0,0,0.3)"),
            glass_edge_color: a.s("glass_edge_color", "rgba(12,12,12,0.4)"),
            italicize: a.b("italicize_title_text", false),
            font,
            env: env.clone(),
            b,
            r,
        }
    }

    fn multiline(&self) -> bool {
        splitlines(&self.raw_title).len() > 1
    }

    fn title_cmds(&self, which: &str) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let lines = splitlines(&self.b.title_text);
        let text = match which {
            "all" => self.b.title_text.clone(),
            "bottom" => lines.last().cloned().unwrap_or_default(),
            _ => lines.first().cloned().unwrap_or_default(),
        };
        let fo = &self.font;
        let file = if self.italicize { ps(&self.r.join("SpockEssAlt1-It.ttf")) } else { fo.file.clone() };
        cmds![
            stack(cmds![
                "-background none",
                format!("-fill \"{}\"", fo.color),
                format!("-font \"{file}\""),
                format!("-interline-spacing {}", fo.interline_spacing),
                format!("-interword-spacing {}", 30 + fo.interword_spacing),
                format!("-kerning {}", f(1.0 * fo.kerning)),
                format!("-pointsize {}", f(120.0 * fo.size)),
                "-gravity center",
                format!("label:\"{text}\""),
                "-trim",
            ]),
            format!("-geometry +0{}", is(fo.vertical_shift)),
            "-composite",
        ]
    }

    fn measure(&self, m: &mut Magick, which: &str) -> Dimensions {
        let c = self.title_cmds(which);
        if c.len() < 5 {
            return m.get_text_label_dimensions(&[], Some(100));
        }
        m.get_text_label_dimensions(&c[1..c.len() - 4], Some(100))
    }

    fn glass(&self, t: Dimensions, top: Dimensions, bottom: Dimensions) -> Cmds {
        if !self.enable_glass || self.b.title_text.is_empty() {
            return vec![];
        }
        let mut alt_h = (45.0 * self.episode_text_font_size) + 30.0;
        if self.b.hide_season_text && self.b.hide_episode_text && self.alt_text.is_empty() {
            alt_h = 0.0;
        }
        let width = t.width.v() + 50.0;
        let height = t.height.v() + top.height.v() * self.cascade_count as f64 + bottom.height.v() * self.cascade_count as f64 + 50.0;
        let c = Coord::new(WIDTH as f64 / 2.0, HEIGHT as f64 / 2.0);
        let rect = Rect::new(c.add(-width / 2.0, -((height / 2.0) + alt_h)), c.add(width / 2.0, height / 2.0));
        cmds![
            stack(cmds![
                "-clone 0",
                "-fill white",
                "-colorize 100",
                "-fill black",
                format!("-draw \"roundrectangle {} 25,25\"", rect.s()),
                "-alpha off",
                "-write mpr:mask",
                "+delete",
            ]),
            "-mask mpr:mask",
            if self.b.blur { String::new() } else { "-blur 0x12".to_string() },
            "+mask",
            format!("-fill \"{}\"", self.glass_color),
            format!("-stroke \"{}\" -strokewidth 2", self.glass_edge_color),
            format!("-draw \"roundrectangle {} 25,25\"", rect.s()),
            "+stroke",
        ]
    }

    fn cascading(&self, t: Dimensions, top: Dimensions, bottom: Dimensions) -> Cmds {
        if self.cascade_count <= 0 || self.b.title_text.is_empty() {
            return vec![];
        }
        let lines = splitlines(&self.b.title_text);
        let label = |text: &str| {
            stack(cmds![
                "-background none",
                format!("-fill \"{}\"", self.cascade_fill_color),
                format!("-stroke \"{}\"", self.cascade_outline_color),
                format!("-strokewidth {}", self.cascade_width),
                format!("label:\"{text}\""),
                "-trim",
                "+repage",
            ])
        };
        let ml = self.multiline();
        let mut c = label(lines.first().map(|s| s.as_str()).unwrap_or(""));
        if ml {
            c.extend(label(lines.last().map(|s| s.as_str()).unwrap_or("")));
        }
        let n = self.cascade_count as usize;
        let alphas = self.alphas.take(n);
        let crops = self.cropping.take(n);
        for i in 0..n {
            let alpha = alphas[i].v() / 100.0;
            let crop = crops[i];
            let top_dy = ((t.height.v() / 2.0) - (top.height.v() * (crop.v() / 100.0 / 2.0))) + top.height.v() * (i + 1) as f64;
            let bottom_dy =
                ((t.height.v() / 2.0) - (bottom.height.v() * (crop.v() / 100.0 / 2.0))) + bottom.height.v() * (i + 1) as f64;
            c.extend(stack(cmds![
                "-clone 1",
                "-gravity north",
                format!("-crop 0x{crop}%"),
                "-channel A",
                format!("-evaluate multiply {}", f(alpha)),
                "+channel",
                if i == 0 { "-clone 0" } else { "+clone" },
                "+swap",
                "-gravity center",
                format!("-geometry +0-{}", f(top_dy)),
                "-composite",
            ]));
            c.extend(stack(cmds![
                format!("-clone {}", if ml { 2 } else { 1 }),
                "-gravity south",
                format!("-crop 0x{crop}%"),
                "-channel A",
                format!("-evaluate multiply {}", f(alpha)),
                "+channel",
                "+clone",
                "+swap",
                "-gravity center",
                format!("-geometry +0+{}", f(bottom_dy)),
                "-composite",
            ]));
        }
        let count = (self.cascade_count * 2) + if ml { 2 } else { 1 };
        c.push(format!("-delete {}", (0..count).map(|x| x.to_string()).collect::<Vec<_>>().join(",")));
        c
    }

    fn index(&self, t: Dimensions, top: Dimensions) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let text = if b.hide_season_text {
            b.episode_text.clone()
        } else if b.hide_episode_text {
            b.season_text.clone()
        } else {
            format!("{} {}", b.season_text, b.episode_text)
        };
        let font = if self.allow_kanji {
            ps(&self.env.reference("anime").join("hiragino-mincho-w3.ttc"))
        } else {
            ps(&self.r.join("SpockEssAlt1.ttf"))
        };
        let dx = (WIDTH as f64 - t.width.v()) / 2.0 + 8.0;
        let dy = (t.height.v() / 2.0) + (top.height.v() * self.cascade_count as f64) + 50.0;
        cmds![
            format!("-font \"{font}\""),
            format!("-fill \"{}\"", self.episode_text_color),
            format!("-pointsize {}", f(40.0 * self.episode_text_font_size)),
            "-gravity east",
            format!("-annotate +{}-{} \"{text}\"", f(dx), f(dy)),
        ]
    }

    fn alt(&self, m: &mut Magick, t: Dimensions, top: Dimensions) -> Cmds {
        if self.alt_text.is_empty() {
            return vec![];
        }
        let iw = m.get_text_dimensions(&self.index(t, top), Some(100), Num::I(0), 1, false).width.v();
        let tw = t.width.v();
        if iw > tw {
            return vec![];
        }
        let dx = (WIDTH as f64 - tw) / 2.0 - 8.0;
        let dy = (t.height.v() / 2.0) + (top.height.v() * self.cascade_count as f64) + 50.0;
        let mut c = cmds![
            format!("-font {}", q(&self.r.join("SpockEssAlt1.ttf"))),
            format!("-fill \"{}\"", self.alt_text_color),
            format!("-pointsize {}", f(40.0 * self.episode_text_font_size)),
            "-gravity west",
            format!("-annotate +{}-{} \"{}\"", f(dx), f(dy), self.alt_text),
        ];
        let mut probe = cmds!["-background none"];
        probe.extend(c[..c.len() - 1].iter().cloned());
        probe.push(format!("label:\"{}\"", self.alt_text));
        let aw = m.get_text_label_dimensions(&probe, Some(100)).width.v();
        if aw <= 0.0 {
            return vec![]; // the text couldn't be measured
        }
        if iw + aw + 25.0 > tw {
            let new_width = tw - iw - 25.0;
            let new_len = int(new_width / aw * self.alt_text.chars().count() as f64) - 1;
            if new_len <= 0 {
                return vec![];
            }
            let short: String = self.alt_text.chars().take(new_len as usize).collect();
            let n = c.len();
            c[n - 1] = format!("-annotate +{}-{} \"{short}..\"", f(dx), f(dy));
        }
        c
    }
}

impl Card for Cascade {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let t = self.measure(m, "all");
        let (top, bottom) = if self.multiline() { (self.measure(m, "top"), self.measure(m, "bottom")) } else { (t, t) };
        let alt = self.alt(m, t, top);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            "-density 100",
            resize_and_style(&st),
            self.glass(t, top, bottom),
            self.index(t, top),
            alt,
            self.title_cmds("all"),
            self.cascading(t, top, bottom),
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
