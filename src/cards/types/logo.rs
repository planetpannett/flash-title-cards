//! Logo – the series logo centred on a plain (or image) background.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fs, fx, is};

pub struct Logo {
    b: Base,
    font: Font,
    logo: PathBuf,
    use_background_image: bool,
    blur_only_image: bool,
    background: String,
    episode_text_color: String,
    episode_text_font_size: f64,
    episode_text_vertical_shift: i64,
    omit_gradient: bool,
    logo_horizontal_shift: i64,
    logo_size: f64,
    logo_vertical_shift: i64,
    separator: String,
    stroke_color: String,
    env: Env,
    r: PathBuf,
}

impl Logo {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("standard");
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        Logo {
            font: Font::from(a, "#EBEBEB", &r.join("Sequel-Neue.otf")),
            logo: a.path("logo_file").unwrap_or_default(),
            use_background_image: a.b("use_background_image", false),
            blur_only_image: a.b("blur_only_image", false),
            background: a.s("background", "black"),
            episode_text_color: a.s("episode_text_color", "#CFCFCF"),
            episode_text_font_size: a.fl("episode_text_font_size", 1.0),
            episode_text_vertical_shift: a.i("episode_text_vertical_shift", 0),
            omit_gradient: a.b("omit_gradient", true),
            logo_horizontal_shift: a.i("logo_horizontal_shift", 0),
            logo_size: a.fl("logo_size", 1.0),
            logo_vertical_shift: a.i("logo_vertical_shift", 0),
            separator: a.s("separator", "•"),
            stroke_color: a.s("stroke_color", "black"),
            env: env.clone(),
            b,
            r,
        }
    }

    fn logo_commands(&self, m: &Magick) -> Result<Cmds, String> {
        let max_width = 1875.0 * self.logo_size;
        let max_height = 1030.0 * self.logo_size;
        let d = m.get_image_dimensions(&self.logo);
        let (cw, ch) = (d.width.v(), d.height.v());
        if ch == 0.0 {
            return Err("the logo image couldn't be read".into());
        }
        let mut scale = max_height / ch;
        if cw * scale > max_width {
            scale = max_width / cw;
        }
        let offset = 60.0 + ((1030.0 - (ch * scale)) / 2.0).floor() + self.logo_vertical_shift as f64;
        Ok(cmds![
            "-gravity north",
            stack(cmds![
                q(&self.logo),
                format!("-resize x{}", f(max_height)),
                format!(r"-resize {}x{}\>", f(max_width), f(max_height)),
            ]),
            format!("-geometry {}{}", is(self.logo_horizontal_shift), fs(offset)),
            "-composite",
        ])
    }

    fn index(&self) -> Cmds {
        let b = &self.b;
        if b.hide_season_text && b.hide_episode_text {
            return vec![];
        }
        let size = fx(67.75 * self.episode_text_font_size, 1);
        let y = fs(697.2 + self.episode_text_vertical_shift as f64);
        let (sfont, efont) = (q(&self.r.join("Proxima Nova Semibold.otf")), q(&self.r.join("Proxima Nova Regular.otf")));
        let ec = &self.episode_text_color;
        if b.hide_episode_text || b.hide_season_text {
            let (font, first) = if b.hide_episode_text { (&sfont, &b.season_text) } else { (&efont, &b.episode_text) };
            return cmds![
                "-kerning 5.42",
                format!("-pointsize {size}"),
                "-interword-spacing 14.5",
                format!("-font {font}"),
                "-gravity center",
                "-fill black",
                "-stroke black",
                "-strokewidth 6",
                format!("-annotate +0{y} \"{first}\""),
                format!("-fill \"{ec}\""),
                format!("-stroke \"{ec}\""),
                "-strokewidth 0.75",
                // TitleCardMaker draws the episode text here in both cases
                format!("-annotate +0{y} \"{}\"", b.episode_text),
            ];
        }
        cmds![
            "-background transparent",
            "-gravity center",
            "-kerning 5.42",
            format!("-pointsize {size}"),
            "-interword-spacing 14.5",
            stack(cmds![
                "-fill black",
                "-stroke black",
                "-strokewidth 6",
                format!("-font {sfont}"),
                format!("label:\"{} {}\"", b.season_text, self.separator),
                format!("-font {efont}"),
                format!("label:\"{}\"", b.episode_text),
                "+smush 25",
                "-trim",
            ]),
            format!("-geometry +0{y}"),
            "-composite",
            stack(cmds![
                format!("-fill \"{ec}\""),
                format!("-stroke \"{ec}\""),
                "-strokewidth 0.75",
                format!("-font {sfont}"),
                format!("label:\"{} {}\"", b.season_text, self.separator),
                format!("-font {efont}"),
                format!("label:\"{}\"", b.episode_text),
                "+smush 30",
                "-trim",
            ]),
            format!("-geometry +0{y}"),
            "-composite",
        ]
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        let vs = 245 + fo.vertical_shift;
        cmds![
            "-gravity south",
            format!("-font \"{}\"", fo.file),
            format!("-kerning {}", f(-1.25 * fo.kerning)),
            format!("-interword-spacing {}", 50 + fo.interword_spacing),
            format!("-interline-spacing {}", -22 + fo.interline_spacing),
            format!("-pointsize {}", f(157.41 * fo.size)),
            format!("-fill \"{}\"", self.stroke_color),
            format!("-stroke \"{}\"", self.stroke_color),
            format!("-strokewidth {}", f(3.0 * fo.stroke_width)),
            format!("-annotate +0+{vs} \"{}\"", self.b.title_text),
            format!("-fill \"{}\"", fo.color),
            format!("-annotate +0+{vs} \"{}\"", self.b.title_text),
        ]
    }
}

impl Card for Logo {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let background = if self.use_background_image {
            let blur = if self.b.blur && self.blur_only_image { "-blur 0x60".to_string() } else { String::new() };
            cmds![q(&self.b.source_file), resize(), blur]
        } else {
            cmds!["-set colorspace sRGB", format!("-size \"{TITLE_CARD_SIZE}\""), format!("xc:\"{}\"", self.background)]
        };
        let gradient =
            if self.omit_gradient { vec![] } else { cmds![q(&self.r.join("gradient.png")), "-composite"] };
        let style_cmd = if self.blur_only_image && self.b.grayscale {
            cmds!["-colorspace gray", "-set colorspace sRGB"]
        } else if !self.blur_only_image {
            style(&st)
        } else {
            vec![]
        };
        let mask = if self.b.source_file.as_os_str().is_empty() {
            vec![]
        } else {
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0)
        };
        m.run(&cmds![
            "convert",
            background,
            self.logo_commands(m)?,
            gradient,
            style_cmd,
            self.title(),
            self.index(),
            mask,
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
