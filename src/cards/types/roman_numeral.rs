//! Roman Numeral – the episode number as a huge roman numeral behind the title.
use crate::cards::*;
use crate::magick::{escape_chars as esc, Magick};
use crate::pyfmt::{f, fs, splitlines, Num};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug)]
struct Offset {
    x: f64,
    y: f64,
}

impl Offset {
    fn parse(s: &str) -> Offset {
        // ([-+]\d+.?\d*)([-+]\d+.?\d*)
        let bytes: Vec<char> = s.chars().collect();
        let split = bytes.iter().enumerate().skip(1).find(|(_, c)| **c == '+' || **c == '-').map(|(i, _)| i).unwrap_or(s.len());
        let x: String = bytes[..split].iter().collect();
        let y: String = bytes[split..].iter().collect();
        Offset { x: x.parse().unwrap_or(0.0), y: y.parse().unwrap_or(0.0) }
    }
    fn s(&self) -> String {
        format!("{}{}", fs(self.x), fs(self.y))
    }
}

fn positions(letter: char) -> Vec<(&'static str, &'static str)> {
    // (offset, rotation)
    match letter {
        'I' => vec![("+0+425", "0x0"), ("+0-360", "0x0"), ("+0+300", "0x0"), ("+0-250", "0x0"), ("-75+0", "-90x-90"), ("+75+0", "90x90")],
        'V' => vec![
            ("+0-275", "0x0"),
            ("+0-365", "0x0"),
            ("+0+315", "0x0"),
            ("-185+350", "0x0"),
            ("+175+350", "0x0"),
            ("+90+280", "-67x-67"),
            ("-120+260", "67x67"),
            ("-270-370", "0x0"),
            ("+280-370", "0x0"),
        ],
        'X' => vec![("+230-360", "0x0"), ("-230-360", "0x0"), ("+240+425", "0x0"), ("-240+425", "0x0"), ("+0+325", "0x0"), ("+175+150", "55x55")],
        'L' => vec![("+0+425", "0x0"), ("-110-365", "0x0"), ("-190+0", "-90x-90"), ("-45+0", "90x90")],
        'C' => vec![("+0-375", "0x0"), ("+0+425", "0x0"), ("-365+0", "-90x-90"), ("+0+0", "0x0")],
        'D' => vec![
            ("+0-375", "0x0"),
            ("+0+425", "0x0"),
            ("-325+0", "-90x-90"),
            ("+400+0", "90x90"),
            ("+0+0", "0x0"),
            ("-240-355", "0x0"),
            ("-240+425", "0x0"),
        ],
        _ => vec![
            ("+0-300", "0x0"),
            ("+0+300", "0x0"),
            ("-350+425", "0x0"),
            ("+340+425", "0x0"),
            ("-145-180", "59x59"),
            ("-375+0", "-88x-88"),
            ("+395+0", "88x88"),
        ],
    }
}

fn rand_index(n: usize) -> usize {
    ((crate::cards::random_unit() * n as f64) as usize).min(n.saturating_sub(1))
}

pub struct RomanNumeral {
    b: Base,
    roman_numeral: String,
    lines: usize,
    scalar: f64,
    font_color: String,
    font_file: String,
    font_interline_spacing: i64,
    font_interword_spacing: i64,
    font_size: f64,
    background: String,
    roman_numeral_color: String,
    season_text_color: String,
    season_text_size: f64,
    placed: RefCell<(Option<String>, Option<Offset>)>,
    env: Env,
    r: PathBuf,
}

impl RomanNumeral {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("roman");
        let mut b = Base::from(a);
        let digits: String = b.episode_text.chars().filter(|c| c.is_ascii_digit()).collect();
        let mut number: usize = digits.parse().unwrap_or(0);
        number = number.min(3999);
        let m_ = ["", "M", "MM", "MMM"];
        let c_ = ["", "C", "CC", "CCC", "CD", "D", "DC", "DCC", "DCCC", "CM"];
        let x_ = ["", "X", "XX", "XXX", "XL", "L", "LX", "LXX", "LXXX", "XC"];
        let i_ = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
        let numeral =
            format!("{}{}{}{}", m_[number / 1000], c_[(number % 1000) / 100], x_[(number % 100) / 10], i_[number % 10]);
        let (lines, text) = if numeral.len() >= 5 {
            let h = numeral.len() / 2;
            (2, vec![numeral[..h].to_string(), numeral[h..].to_string()])
        } else {
            (1, vec![numeral.clone()])
        };
        let width = |c: char| match c {
            'I' => 364,
            'V' => 782,
            'X' => 727,
            'L' => 599,
            'C' => 779,
            'D' => 856,
            _ => 1004,
        };
        let max_width = text.iter().map(|l| l.chars().map(width).sum::<i64>()).max().unwrap_or(0);
        let scalar = if max_width > WIDTH - 100 { (WIDTH - 100) as f64 / max_width as f64 } else { 1.0 };
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        RomanNumeral {
            roman_numeral: text.join("\n"),
            lines,
            scalar,
            font_color: a.s("font_color", "white"),
            font_file: a.opt_s("font_file").unwrap_or_else(|| ps(&r.join("flanker-griffo.otf"))),
            font_interline_spacing: a.i("font_interline_spacing", 0),
            font_interword_spacing: a.i("font_interword_spacing", 0),
            font_size: a.fl("font_size", 1.0),
            background: a.s("background", "black"),
            roman_numeral_color: a.s("roman_numeral_color", "#AE2317"),
            season_text_color: a.s("season_text_color", "rgb(200, 200, 200)"),
            season_text_size: a.fl("season_text_size", 1.0),
            placed: RefCell::new((None, None)),
            env: env.clone(),
            b,
            r,
        }
    }

    fn numeral_cmd(&self, numeral: &str) -> Cmds {
        if self.b.hide_episode_text {
            return vec![];
        }
        cmds![
            format!("-font {}", q(&self.r.join("sinete-regular.otf"))),
            format!("-fill \"{}\"", self.roman_numeral_color),
            format!("-pointsize {}", f(1250.0 * self.scalar)),
            "-gravity center",
            format!("-interline-spacing {}", f(-400.0 * self.scalar)),
            format!("-annotate +0-30 \"{numeral}\""),
        ]
    }

    fn season_cmd(&self, rotation: Option<&str>, offset: Option<Offset>) -> Cmds {
        let (Some(rotation), Some(offset)) = (rotation, offset) else { return vec![] };
        if self.b.hide_season_text || self.b.hide_episode_text {
            return vec![];
        }
        let color = if self.season_text_color != "rgb(200, 200, 200)" {
            &self.season_text_color
        } else if self.background != "black" {
            &self.font_color
        } else {
            &self.season_text_color
        };
        cmds![
            format!("-size \"{TITLE_CARD_SIZE}\""),
            "-gravity center",
            format!("-font {}", q(&self.r.join("flanker-griffo.otf"))),
            format!("-fill \"{color}\""),
            format!("-pointsize {}", f(50.0 * self.season_text_size)),
            "+interword-spacing",
            "+interline-spacing",
            format!("-annotate {rotation}{} \"{}\"", offset.s(), self.b.season_text),
        ]
    }

    fn title_cmd(&self) -> Cmds {
        cmds![
            format!("-font \"{}\"", self.font_file),
            format!("-pointsize {}", f(150.0 * self.font_size)),
            format!("-interline-spacing {}", self.font_interline_spacing),
            format!("-interword-spacing {}", 40 + self.font_interword_spacing),
            format!("-fill \"{}\"", self.font_color),
            format!("-annotate +0+0 \"{}\"", self.b.title_text),
        ]
    }

    fn randomize(&self, m: &mut Magick) -> (&'static str, Offset) {
        let chars: Vec<char> = self.roman_numeral.chars().collect();
        let mut idx = rand_index(chars.len());
        if chars[idx] == '\n' {
            idx -= 1;
        }
        let pos = positions(chars[idx]);
        let (poff, prot) = pos[rand_index(pos.len())];
        let mut offset = Offset::parse("+0-30");
        let (left, right, numeral_cmd);
        if self.lines > 1 {
            let (top, bottom) = self.roman_numeral.split_once('\n').unwrap();
            let on_top = idx < top.len();
            let line = if on_top { top } else { bottom };
            offset.y += (425.0 * self.scalar) * if on_top { -1.0 } else { 1.0 };
            let adj = idx - if on_top { 0 } else { top.len() + 1 };
            left = line[..adj].to_string();
            right = line[adj + 1..].to_string();
            numeral_cmd = self.numeral_cmd(line);
        } else {
            left = self.roman_numeral[..idx].to_string();
            right = self.roman_numeral[idx + 1..].to_string();
            numeral_cmd = self.numeral_cmd(&self.roman_numeral);
        }
        let total = m.get_text_dimensions(&numeral_cmd, None, Num::I(0), 1, true).width.v();
        let lw = if left.is_empty() { 0.0 } else { m.get_text_dimensions(&self.numeral_cmd(&left), None, Num::I(0), 1, true).width.v() };
        let rw = if right.is_empty() { 0.0 } else { m.get_text_dimensions(&self.numeral_cmd(&right), None, Num::I(0), 1, true).width.v() };
        let on_right = lw > rw;
        let mut amount = (if on_right { lw } else { rw }) - (total / 2.0) + ((total - lw - rw) / 2.0);
        amount *= if on_right { 1.0 } else { -1.0 };
        offset.x += amount;
        let p = Offset::parse(poff);
        offset.x += p.x * self.scalar;
        offset.y += p.y * self.scalar;
        (prot, offset)
    }

    fn place_season_text(&self, m: &mut Magick) {
        if self.b.hide_season_text || self.b.hide_episode_text {
            return;
        }
        let d = m.get_text_dimensions(
            &self.title_cmd(),
            None,
            Num::I(self.font_interline_spacing),
            splitlines(&self.b.title_text).len() as i64,
            false,
        );
        let (w, h) = (d.width.v(), d.height.v());
        let b0 = ((-w + WIDTH as f64) / 2.0, (-h + HEIGHT as f64) / 2.0, (w + WIDTH as f64) / 2.0, (h + HEIGHT as f64) / 2.0);
        let mut attempts = 5;
        loop {
            attempts -= 1;
            if attempts <= 0 {
                break;
            }
            let (rot, off) = self.randomize(m);
            *self.placed.borrow_mut() = (Some(rot.to_string()), Some(off));
            let sd = m.get_text_dimensions(&self.season_cmd(Some(rot), Some(off)), None, Num::I(0), 1, false);
            let (mut sw, mut sh) = (sd.width.v(), sd.height.v());
            let mut margin = 0.0;
            if rot == "0x0" {
            } else if rot == "90x90" || rot == "-90x-90" {
                std::mem::swap(&mut sw, &mut sh);
            } else {
                margin = (sw - sh).abs() / 2.0;
            }
            let b1 = (
                off.x - sw / 2.0 + 1600.0 - margin,
                off.y - sh / 2.0 + 900.0 - margin,
                off.x + sw / 2.0 + 1600.0 + margin,
                off.y + sh / 2.0 + 900.0 + margin,
            );
            let outside = b1.0 < 0.0 || b1.0 > 3200.0 || b1.2 < 0.0 || b1.2 > 3200.0 || b1.1 < 0.0 || b1.1 > 1800.0 || b1.3 < 0.0 || b1.3 > 1800.0;
            let overlaps = b0.0 < b1.2 && b0.2 > b1.0 && b0.1 < b1.3 && b0.3 > b1.1;
            if !(outside || overlaps) {
                break;
            }
        }
    }
}

impl Card for RomanNumeral {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x30" };
        self.place_season_text(m);
        let (rot, off) = self.placed.borrow().clone();
        m.run(&cmds![
            "convert",
            format!("-size \"{TITLE_CARD_SIZE}\""),
            format!("xc:\"{}\"", self.background),
            "-alpha on",
            self.numeral_cmd(&self.roman_numeral),
            self.season_cmd(rot.as_deref(), off),
            style(&st),
            self.title_cmd(),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        Ok(())
    }
}
