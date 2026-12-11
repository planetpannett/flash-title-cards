//! Cutout – the episode number cut out of a solid colour, the image showing through.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Magick};
use crate::pyfmt::{f, fx, is, repr_list};

pub struct Cutout {
    b: Base,
    episode_text: String,
    font_color: String,
    font_file: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_size: f64,
    font_vertical_shift: i64,
    blur_edges: bool,
    cutout_vertical_shift: i64,
    number_blur_profile: String,
    overlay_color: String,
    overlay_transparency: f64,
    title_horizontal_shift: i64,
    env: Env,
}

fn format_episode_text(t: &str) -> String {
    if let Some((top, bottom)) = t.split_once(" and ") {
        if !bottom.contains(" and ") {
            return format!("{top}\nand {bottom}");
        }
    }
    let words: Vec<String> = t.split(' ').map(|s| s.to_string()).collect();
    if words.len() > 3 {
        // TitleCardMaker prints the word list here (a quirk kept for identical cards)
        let top = words[..words.len() / 2].join(" ");
        return format!("{top}\n{}", repr_list(&words));
    }
    t.split('-').collect::<Vec<_>>().join("\n")
}

impl Cutout {
    pub fn new(a: &Args, env: &Env) -> Self {
        let mut b = Base::from(a);
        b.title_text = esc(&b.title_text);
        let raw_episode = a.s("episode_text", "").to_uppercase();
        Cutout {
            episode_text: esc(&format_episode_text(&raw_episode).to_uppercase()),
            font_color: a.s("font_color", "white"),
            font_file: a.opt_s("font_file").unwrap_or_else(|| ps(&env.reference("olivier").join("Montserrat-Bold.ttf"))),
            font_interline_spacing: a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_size: a.fl("font_size", 1.0),
            font_vertical_shift: a.i("font_vertical_shift", 0),
            blur_edges: a.b("blur_edges", false),
            cutout_vertical_shift: a.i("cutout_vertical_shift", 0),
            number_blur_profile: a.s("blur_profile", "0x20"),
            overlay_color: a.s("overlay_color", "black"),
            overlay_transparency: a.fl("overlay_transparency", 0.0),
            title_horizontal_shift: a.i("title_horizontal_shift", 0),
            env: env.clone(),
            b,
        }
    }
    fn st(&self) -> Style {
        Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x20" }
    }
}

impl Card for Cutout {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = self.st();
        let blur = if self.blur_edges { format!("-blur \"{}\"", self.number_blur_profile) } else { String::new() };
        let text_commands = cmds![
            "-set colorspace sRGB",
            "-background transparent",
            "-density 200",
            "-pointsize 500",
            "-gravity center",
            "-interline-spacing -300",
            format!("-font {}", q(&self.env.reference("star_wars").join("HelveticaNeue-Bold.ttf"))),
            "-fill white",
            "+size",
            format!("label:\"{}\"", self.episode_text),
            "-resize 3100x1700",
            format!("-extent \"{TITLE_CARD_SIZE}\""),
        ];
        let mut text_mask = None;
        let mask = if self.cutout_vertical_shift != 0 {
            let gravity = if self.cutout_vertical_shift > 0 { "north" } else { "south" };
            let path = Magick::get_random_filename(&self.b.source_file, "webp");
            m.run(&cmds![
                "convert",
                text_commands,
                format!("-gravity {gravity}"),
                format!("-extent 3200x{}", 1800 + self.cutout_vertical_shift.abs()),
                "-gravity center -extent 3200x1800",
                blur,
                q(&path),
            ]);
            let c = cmds![q(&path)];
            text_mask = Some(path);
            c
        } else {
            stack(cmds![text_commands, blur])
        };
        let overlay = if self.overlay_transparency <= 0.0 {
            vec![]
        } else {
            cmds![
                stack(cmds![
                    q(&self.b.source_file),
                    "-alpha set",
                    "-channel A",
                    format!("-evaluate multiply {}", fx(self.overlay_transparency, 2)),
                    "+channel",
                    resize_and_style(&st),
                ]),
                "-composite",
            ]
        };
        let title = cmds![
            "-gravity south",
            format!("-pointsize {}", f(50.0 * self.font_size)),
            format!("-fill \"{}\"", self.font_color),
            format!("-font \"{}\"", self.font_file),
            format!("-interline-spacing {}", self.font_interline_spacing),
            format!("-interword-spacing {}", 35 + self.font_interword_spacing),
            format!("-kerning {}", f(1.0 * 1.0)),
            format!(
                "-annotate {}+{} \"{}\"",
                is(self.title_horizontal_shift),
                100 + self.font_vertical_shift,
                self.b.title_text
            ),
        ];
        m.run(&cmds![
            "convert",
            "-set colorspace sRGB",
            stack(cmds![format!("-size \"{TITLE_CARD_SIZE}\""), format!("xc:\"{}\"", self.overlay_color)]),
            stack(cmds![q(&self.b.source_file), resize_and_style(&st)]),
            mask,
            "-gravity center",
            "-composite",
            overlay,
            "-density 200",
            title,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        if let Some(p) = text_mask {
            m.delete_intermediate_images(&[&p]);
        }
        Ok(())
    }
}
