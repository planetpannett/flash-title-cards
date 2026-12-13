//! Imported PSD: a card design made from a Photoshop file. The PSD's layers were saved as
//! pictures when it was imported; this draws the episode picture, the layers kept, the show's
//! logo and the title and season/episode text in the places the PSD had them.
//!
//! Options (all set by the import): psd_layers – the kept layers' files, separated by "|", in
//! order; title_box / index_box / logo_box – "x,y,w,h" on the 3200×1800 canvas; title_align /
//! index_align – left, center or right; index_color, index_font; and the usual font options
//! for the title.
use super::flash::{hex_color, Common};
use crate::cards::*;
use crate::magick::Magick;
use crate::pyfmt::f;

#[derive(Clone, Copy)]
struct BoxXY {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn parse_box(s: &str) -> Option<BoxXY> {
    let v: Vec<f64> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    (v.len() == 4 && v[2] > 1.0 && v[3] > 1.0).then(|| BoxXY { x: v[0], y: v[1], w: v[2], h: v[3] })
}

pub struct ImportedPsd {
    c: Common,
    layers: Vec<PathBuf>,
    title_box: Option<BoxXY>,
    title_align: String,
    title_lines: usize,
    index_box: Option<BoxXY>,
    index_align: String,
    index_color: String,
    index_font: Option<String>,
    logo_box: Option<BoxXY>,
    logo: Option<PathBuf>,
}

impl ImportedPsd {
    pub fn new(a: &Args, env: &Env) -> Self {
        ImportedPsd {
            c: Common::new(a, env, "white", "dictionary/Georgia.ttf", false),
            layers: a.s("psd_layers", "").split('|').filter(|s| !s.trim().is_empty()).map(PathBuf::from).collect(),
            title_box: parse_box(&a.s("title_box", "")),
            title_align: a.s("title_align", "left").to_lowercase(),
            title_lines: a.i("title_lines", 1).clamp(1, 4) as usize,
            index_box: parse_box(&a.s("index_box", "")),
            index_align: a.s("index_align", "left").to_lowercase(),
            index_color: a.s("index_color", "white"),
            index_font: a.opt_s("index_font"),
            logo_box: parse_box(&a.s("logo_box", "")),
            logo: a.path("logo_file"),
        }
    }

    /// Text fitted into a box: as tall as the box allows (per line), smaller if too wide
    fn fit(&self, m: &mut Magick, font_file: &str, text: &str, b: BoxXY, lines: usize, align: &str, fill: &str, extra: &Cmds) -> Cmds {
        if text.trim().is_empty() {
            return vec![];
        }
        let c = &self.c;
        let measure = |m: &mut Magick, size: f64| -> (f64, f64) {
            let fo = cmds![format!("-font \"{font_file}\""), format!("-pointsize {}", f(size)), extra.clone()];
            c.text_box(m, &fo, text)
        };
        let n = text.split('\n').count().max(1) as f64;
        let (_, h0) = measure(m, 100.0);
        let per_line = (b.h / lines.max(1) as f64).max(10.0);
        let mut size = (100.0 * per_line / (h0 / n).max(1.0)).clamp(10.0, 900.0);
        let (w1, _) = measure(m, size);
        if w1 > b.w * 1.1 {
            size *= b.w * 1.1 / w1;
        }
        let (gravity, x) = match align {
            "center" => ("north", (b.x + b.w / 2.0 - 1600.0).round()),
            "right" => ("northeast", (3200.0 - b.x - b.w).round()),
            _ => ("northwest", b.x.round()),
        };
        // text lines up with the bottom of the box when it's shorter than the box allows
        let (_, h) = measure(m, size);
        let y = if n < lines as f64 { b.y + b.h - h } else { b.y };
        cmds![
            format!("-font \"{font_file}\""),
            format!("-pointsize {}", f(size)),
            extra.clone(),
            format!("-fill {}", hex_color(fill)),
            format!("-gravity {gravity}"),
            format!("-annotate {:+}{:+} \"{}\"", x as i64, y.round() as i64, text),
        ]
    }
}

impl Card for ImportedPsd {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let c = &self.c;
        let mut cmd = cmds![c.base()];
        for l in self.layers.iter().filter(|l| l.exists()) {
            cmd.extend(cmds![format!("( {} -resize {TITLE_CARD_SIZE}! )", q(l)), "-gravity northwest", "-geometry +0+0", "-composite"]);
        }
        if let (Some(b), Some(logo)) = (self.logo_box, self.logo.as_ref().filter(|l| l.exists())) {
            cmd.extend(cmds![
                "(",
                q(logo),
                "-trim",
                format!("-resize {}x{}", b.w.round(), b.h.round()),
                ")",
                "-gravity northwest",
                format!("-geometry +{}+{}", b.x.round(), b.y.round()),
                "-composite",
            ]);
        }
        if let Some(b) = self.title_box {
            let fo = &c.font;
            let extra = cmds![
                "-kerning 0".to_string(),
                format!("-interline-spacing {}", fo.interline_spacing),
                format!("-interword-spacing {}", fo.interword_spacing),
            ];
            let mut b = b;
            b.h *= fo.size;
            b.y -= fo.vertical_shift as f64;
            // the title over as many lines as the PSD had
            let mut title = c.title.clone();
            let words: Vec<String> = title.replace('\n', " ").split(' ').filter(|w| !w.is_empty()).map(|w| w.to_string()).collect();
            if title.split('\n').count() != self.title_lines && words.len() >= self.title_lines {
                let total: usize = words.iter().map(|w| w.chars().count() + 1).sum();
                let per = total as f64 / self.title_lines as f64;
                let mut lines: Vec<String> = vec![String::new()];
                let mut len = 0usize;
                for (i, w) in words.iter().enumerate() {
                    let left = words.len() - i;
                    let lines_left = self.title_lines - lines.len();
                    if !lines.last().unwrap().is_empty() && lines_left > 0 && (len as f64 + w.chars().count() as f64 / 2.0 > per * lines.len() as f64 || left <= lines_left) {
                        lines.push(String::new());
                    }
                    let cur = lines.last_mut().unwrap();
                    if !cur.is_empty() {
                        cur.push(' ');
                    }
                    cur.push_str(w);
                    len += w.chars().count() + 1;
                }
                title = lines.join("\n");
            }
            let t = self.fit(m, &fo.file, &title, b, self.title_lines, &self.title_align, &fo.color, &extra);
            cmd.extend(t);
        }
        if let Some(b) = self.index_box {
            let index = c.index(" · ");
            let font = self.index_font.clone().unwrap_or_else(|| c.font.file.clone());
            let extra = cmds!["-kerning 0", "-interline-spacing 0", "-interword-spacing 0"];
            cmd.extend(self.fit(m, &font, &index, b, 1, &self.index_align, &self.index_color, &extra));
        }
        c.finish(m, cmd);
        Ok(())
    }
}
