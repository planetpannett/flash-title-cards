//! Formula 1 – race weekend cards with the country flag and a frame.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::f;

pub struct FormulaOne {
    b: Base,
    font_color: String,
    font_file: String,
    font_size: f64,
    country: PathBuf,
    episode_text_color: String,
    episode_text_font_size: f64,
    year: i64,
    race: String,
    env: Env,
    r: PathBuf,
}

pub const COUNTRIES: [(&str, &str); 25] = [
    ("ABU DHABI", "uae.webp"),
    ("AUSTRALIAN", "australia.webp"),
    ("AUSTRIAN", "austria.webp"),
    ("AZERBAIJAN", "azerbaijan.webp"),
    ("BAHRAIN", "bahrain.webp"),
    ("BELGIAN", "belgium.webp"),
    ("BRITISH", "british.webp"),
    ("CANADIAN", "canada.webp"),
    ("CHINESE", "chinese.webp"),
    ("DUTCH", "dutch.webp"),
    ("HUNGARIAN", "hungarian.webp"),
    ("ITALIAN", "italian.webp"),
    ("JAPANESE", "japan.webp"),
    ("LAS VEGAS", "unitedstates.webp"),
    ("MEXICAN", "mexico.webp"),
    ("MONACO", "monaco.webp"),
    ("QATAR", "qatar.webp"),
    ("SAO PAULO", "brazil.webp"),
    ("SAUDI ARABIAN", "saudiarabia.webp"),
    ("SINGAPORE", "singapore.webp"),
    ("SPANISH", "spain.webp"),
    ("MIAMI", "unitedstates.webp"),
    ("UNITED ARAB EMIRATES", "uae.webp"),
    ("UNITED STATES", "unitedstates.webp"),
    ("GENERIC", "generic.webp"),
];

fn flag_for(name: &str) -> Option<&'static str> {
    COUNTRIES.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}

impl FormulaOne {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("formula");
        let mut b = Base::from(a);
        let country = match a.opt_s("country") {
            Some(c) => c,
            None => {
                if flag_for(&b.season_text.to_uppercase()).is_some() {
                    b.season_text.to_uppercase()
                } else {
                    "generic".into()
                }
            }
        };
        let flag = a.path("flag").filter(|p| p.exists());
        let country = match flag {
            Some(p) => p,
            None => r.join(flag_for(&country.to_uppercase()).unwrap_or("generic.webp")),
        };
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        FormulaOne {
            font_color: a.s("font_color", "white"),
            font_file: a.opt_s("font_file").unwrap_or_else(|| ps(&r.join("Formula1-Bold.otf"))),
            font_size: a.fl("font_size", 1.0),
            country,
            episode_text_color: a.s("episode_text_color", "white"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            year: a.opt_i("frame_year").unwrap_or(2026),
            race: a.s("race", "GRAND PRIX").to_uppercase(),
            env: env.clone(),
            b,
            r,
        }
    }

    fn fitted(&self, m: &mut Magick, gravity: &str, size: f64, annotate: String) -> Cmds {
        let mut c = cmds![
            format!("-gravity {gravity}"),
            format!("-font \"{}\"", self.font_file),
            format!("-fill \"{}\"", self.font_color),
            format!("-pointsize {}", f(size)),
            annotate,
        ];
        let w = m.get_text_dimensions(&c, None, crate::pyfmt::Num::I(0), 1, false).width.v();
        let inner = (1725 - 50 * 2) as f64;
        if w > inner {
            let n = c.len();
            c[n - 2] = format!("-pointsize {}", f(size * (inner / w)));
        }
        c
    }
}

impl Card for FormulaOne {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let b = &self.b;
        let font = q(&self.r.join("Formula1-Bold.otf"));
        let race = if self.race.is_empty() {
            vec![]
        } else {
            self.fitted(m, "center", 205.0 * self.font_size, format!("-annotate +0-222 \"{}\"", self.race))
        };
        let episode = if b.hide_episode_text {
            vec![]
        } else {
            cmds![
                "-gravity north",
                format!("-font {font}"),
                format!("-fill \"{}\"", self.episode_text_color),
                format!("-pointsize {}", f(82.0 * self.episode_text_font_size)),
                "-annotate +0+275",
                format!("\"{}\"", b.episode_text),
            ]
        };
        let season = if b.hide_season_text {
            vec![]
        } else {
            cmds![
                "-gravity north",
                format!("-font {font}"),
                format!("-fill \"{}\"", self.episode_text_color),
                format!("-pointsize {}", f(170.0 * self.episode_text_font_size)),
                "-annotate +0+390",
                format!("\"{}\"", b.season_text),
            ]
        };
        let title = if b.title_text.is_empty() {
            vec![]
        } else {
            self.fitted(m, "north", 155.0 * self.font_size, format!("-annotate +0+800 \"{}\"", b.title_text))
        };
        m.run(&cmds![
            format!("convert {}", q(&b.source_file)),
            resize_and_style(&st),
            "-gravity center",
            stack(cmds![format!("-size {TITLE_CARD_SIZE}"), "xc:\"rgba(0,0,0,0.5)\""]),
            "-composite",
            q(&self.r.join("frame.png")),
            "-composite",
            q(&self.country),
            "-composite",
            race,
            episode,
            season,
            title,
            "-gravity southeast",
            format!("-font {}", q(&self.r.join("Formula1-Numbers.otf"))),
            "-fill white",
            "-kerning -10",
            "-pointsize 165",
            format!("-annotate +1915+625 \"{}\"", self.year),
            "+kerning",
            add_overlay_mask(&st, &b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&b.card_file),
        ]);
        Ok(())
    }
}
