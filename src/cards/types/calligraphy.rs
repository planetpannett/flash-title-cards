//! Calligraphy – handwritten title over a paper texture with the series logo.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, splitlines};

pub struct Calligraphy {
    b: Base,
    font: Font,
    logo_file: Option<PathBuf>,
    add_texture: bool,
    deep_blur: bool,
    episode_text_color: String,
    episode_text_font_size: f64,
    logo_size: f64,
    randomize_texture: bool,
    separator: String,
    shadow_color: String,
    env: Env,
}

fn offset_title(t: &str) -> String {
    if !t.contains('\n') {
        return t.to_string();
    }
    let mut lines = splitlines(t);
    let (l0, l1) = (lines[0].chars().count(), lines.get(1).map(|l| l.chars().count()).unwrap_or(0));
    if l1 > l0 * 2 || l1 > l0 + 12 {
        return t.to_string();
    }
    let offset_count = l1.clamp(3, 10);
    lines[0] = format!("{}{}", lines[0], " ".repeat(offset_count));
    if lines.len() > 1 {
        lines[1] = format!("{}{}", " ".repeat(7), lines[1]);
    }
    lines.join("\n")
}

impl Calligraphy {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from_case(a, false);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let title = if a.b("offset_titles", true) { offset_title(&b.title_text) } else { b.title_text.clone() };
        b.title_text = esc(&title);
        let font = Font::from(a, "white", &env.reference("calligraphy").join("SlashSignature.ttf"));
        Calligraphy {
            logo_file: a.path("logo_file"),
            add_texture: a.b("add_texture", true),
            deep_blur: b.blur && a.b("deep_blur_if_unwatched", true) && !a.b("watched", false),
            episode_text_color: a.opt_s("episode_text_color").unwrap_or_else(|| font.color.clone()),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            logo_size: a.fl("logo_size", 1.0),
            randomize_texture: a.b("randomize_texture", true),
            separator: a.s("separator", "-"),
            shadow_color: a.s("shadow_color", "black"),
            font,
            env: env.clone(),
            b,
        }
    }

    fn has_logo(&self) -> bool {
        self.logo_file.as_ref().map(|l| l.exists()).unwrap_or(false)
    }

    fn logo_height(&self, m: &Magick) -> f64 {
        let Some(l) = &self.logo_file else { return 0.0 };
        let d = m.get_image_dimensions(l);
        let (w, h) = (d.width.v(), d.height.v());
        let sw = 2800.0;
        let sh = h * (sw / w);
        let max_h = 750.0 * self.logo_size;
        if sh > max_h {
            sh * (max_h / sh)
        } else {
            sh
        }
    }

    fn texture(&self) -> Cmds {
        if !self.add_texture {
            return vec![];
        }
        let tex = self.env.reference("calligraphy").join("texture.jpg");
        let t = if self.randomize_texture {
            let h = (crate::cards::random_unit() + 1.0) * HEIGHT as f64;
            stack(cmds![q(&tex), format!("-resize x{}", f(h))])
        } else {
            cmds![q(&tex)]
        };
        cmds![t, "-gravity center", "-compose multiply", "-composite", "-compose over"]
    }

    fn logo(&self) -> Cmds {
        if !self.has_logo() {
            return vec![];
        }
        add_drop_shadow(
            cmds![
                q(self.logo_file.as_ref().unwrap()),
                "-resize 2800x",
                format!(r"-resize x{}\>", f(725.0 * self.logo_size)),
            ],
            "95x10+0+35",
            0.0,
            0.0,
            "black",
            true,
        )
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        add_drop_shadow(
            cmds![
                "-background None",
                format!("-font \"{}\"", fo.file),
                format!("-pointsize {}", f(160.0 * fo.size)),
                format!("-interline-spacing {}", -70 + fo.interline_spacing),
                format!("-kerning {}", f(1.0 * fo.kerning)),
                format!("-fill \"{}\"", fo.color),
                format!("label:\"{}\"", self.b.title_text),
            ],
            &shadow(95, 2, 0, 17),
            0.0,
            (600 + fo.vertical_shift) as f64,
            &self.shadow_color,
            true,
        )
    }

    fn index(&self, m: &Magick) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        // (TitleCardMaker never shows the season on its own here)
        let text = if b.hide_season_text {
            b.episode_text.clone()
        } else {
            format!("{} {} {}", b.season_text, self.separator, b.episode_text)
        };
        let y = if !self.has_logo() { -750.0 } else { (-self.logo_height(m) / 2.0) - 125.0 };
        let fo = &self.font;
        add_drop_shadow(
            cmds![
                "-background None",
                format!("-font \"{}\"", fo.file),
                format!("-pointsize {}", f(75.0 * self.episode_text_font_size)),
                format!("-interline-spacing {}", -50 + fo.interline_spacing),
                format!("-kerning {}", f(1.0 * fo.kerning)),
                format!("-fill \"{}\"", self.episode_text_color),
                format!("label:\"{text}\""),
            ],
            "95x2+0+12",
            0.0,
            y,
            &self.shadow_color,
            true,
        )
    }
}

impl Card for Calligraphy {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x10" };
        let style_cmds = if self.deep_blur {
            cmds![
                resize(),
                "-blur 0x60",
                if self.b.grayscale { "-colorspace gray".to_string() } else { String::new() },
                "-set colorspace sRGB",
            ]
        } else {
            resize_and_style(&st)
        };
        let index = self.index(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            style_cmds,
            self.texture(),
            self.logo(),
            self.title(),
            index,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
