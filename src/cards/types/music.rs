//! Music – a music player (like Spotify's) showing the episode as the track playing.
use crate::cards::*;
use crate::magick::{escape_chars as esc, stack, Dimensions, Magick};
use crate::pyfmt::{f, fx, fxs, is, splitlines, Num};
use std::cell::{Cell, RefCell};

const HEART_SVG: &str = "m0,0c-3.6,-3.6,-9.5,-3.6,-13.2,0l-2.1,2.1l-2.1,-2.1c-3.6,\n    -3.6,-9.5,-3.6,-13.2,0c-3.6,3.6,-3.6,9.5,0,13.2l2.1,2.1l13.2,13.2l13.2,\n    -13.2l2.1,-2.1c3.7,-3.6,3.7,-9.5,0,-13.2z";
const SHUFFLE_SVG: &str = "m0,0c-0.3,-0.2,-0.7,0,-0.7,0.3v3h-5.5c-2.8,0,-4.2,-2,-5.6,\n    -4.3c1.3,-2.4,2.8,-4.3,5.6,-4.3h5.5v3.1c0,0.3,0.4,0.5,0.6,0.3l5.8,-4.4c0.2,\n    -0.2,0.2,-0.5,0,-0.6l-5.8,-4.4c-0.3,-0.2,-0.6,0,-0.6,0.3v3.6h-5.5c-3.3,0,\n    -5.3,2,-6.7,4.3c-1.4,-2.5,-3,-4.9,-6.1,-4.7c-3.7,0.2,-6.8,0,-6.8,0l-0.1,2\n    c0.1,0,3.2,0.2,7,0c2.1,-0.1,3.2,1.7,4.7,4.5c0,0.1,0.1,0.1,0.1,0.2c0,0.1,\n    -0.1,0.1,-0.1,0.2c-1.6,2.9,-2.6,4.7,-4.7,4.5c-3.8,-0.2,-6.9,0,-7,0l0.1,2c0,\n    0,3.1,-0.2,6.8,0c0.1,0,0.2,0,0.3,0c2.9,0,4.5,-2.3,5.8,-4.7c1.4,2.3,3.4,4.3,\n    6.7,4.3h5.5v3.6c0,0.4,0.4,0.6,0.7,0.3l5.7,-4.3c0.2,-0.2,0.2,-0.5,0,-0.7\n    l-5.7,-4.1z";
const PREVIOUS_SVG: &str = "m0,0l-17.1,12.2v-11.3c0,-0.6,-0.4,-1,-1,-1h-4.4c-0.6,0,\n    -1,0.4,-1,1v28.5c0,0.6,0.4,1,1,1h4.4c0.6,0,1,-0.4,1,-1v-12.4l17.1,12.2c0.7,\n    0.5,1.6,0,1.6,-0.8v-27.7c0,-0.7,-0.9,-1.1,-1.6,-0.7z";
const PAUSE_SVG: &str = "m0,0.6c-16.8,0,-30.4,13.6,-30.4,30.4s13.6,30.4,30.4,30.4\n    s30.4,-13.6,30.4,-30.4s-13.6,-30.4,-30.4,-30.4zm-4,48.2h-9.2v-34.9h9.2\n    v34.9zm16,0h-9.2v-34.9h9.2v34.9z";
const PLAY_SVG: &str = "m0,0c-16.8,0,-30.4,13.6,-30.4,30.4s13.6,30.4,30.4,30.4s30.4,\n    -13.6,30.4,-30.4s-13.6,-30.4,-30.4,-30.4zm15.5,29.8l-27.1,14.4c-0.5,0.3,\n    -1.2,-0.1,-1.2,-0.7v-28.8c0,-0.6,0.7,-1,1.2,-0.7l27.1,14.4c0.6,0.2,0.6,1.1,\n    0,1.4z";
const NEXT_SVG: &str = "m0,0h-4.7c-0.5,0,-0.8,0.4,-0.8,0.8v11.4l-17.4,-12.3c-0.6,\n    -0.4,-1.3,0,-1.3,0.7v28.3c0,0.7,0.8,1.1,1.3,0.7l17.4,-12.4v12.5c0,0.5,0.4,\n    0.8,0.8,0.8h4.7c0.5,0,0.8,-0.4,0.8,-0.8v-28.8c0,-0.5,-0.3,-0.9,-0.8,-0.9z";
const REPEAT_SVG_1: &str = "m0,0h11.9v3c0,0.3,0.3,0.4,0.5,0.3l5.2,-3.8c0.2,-0.1,0.2,\n    -0.4,0,-0.5l-5.2,-3.8c-0.2,-0.2,-0.5,0,-0.5,0.3v2.8l-11.9,-0.2c-3.9,0,-7.9,\n    2.7,-7.9,8.8h2c0,-5.1,3.2,-6.9,5.9,-6.9z";
const REPEAT_SVG_2: &str = "m16.1,7.6c0,5,-3.2,6.8,-5.9,6.8h-11.9v-3c0,-0.3,-0.3,\n    -0.4,-0.5,-0.3l-5.2,3.8c-0.2,0.1,-0.2,0.4,0,0.5l5.2,3.8c0.2,0.2,0.5,0,0.5,\n    -0.3v-2.9l11.9,0.2c3.9,0,7.9,-2.7,7.9,-8.8h-2z";

pub struct Music {
    b: Base,
    font: Font,
    font_interline_spacing: i64,
    font_vertical_shift: i64,
    add_controls: bool,
    album_cover: Option<PathBuf>,
    album_size: f64,
    control_colors: [String; 5],
    draw_heart: bool,
    episode_text_color: String,
    heart_color: String,
    heart_stroke_color: String,
    pause: bool,
    percentage: f64,
    position: String,
    player_color: String,
    inset: i64,
    style_: String,
    width: i64,
    round_corners: bool,
    subtitle: String,
    timeline_color: String,
    title_dims: Cell<Option<Dimensions>>,
    album_dims: Cell<Option<Dimensions>>,
    season_x: Cell<Option<Num>>,
    episode_x: Cell<Option<Num>>,
    cleanup: RefCell<Vec<PathBuf>>,
    env: Env,
    r: PathBuf,
}

const LINE_Y_INSET: i64 = 71;

impl Music {
    pub fn new(a: &Args, env: &Env) -> Self {
        let r = env.reference("music");
        let mut b = Base::from(a);
        let style_ = a.s("player_style", "logo");
        // album cover: given, or the logo/backdrop/poster for that style
        let mut cover = a.path("album_cover").or_else(|| match style_.as_str() {
            "artwork" => a.path("backdrop_file"),
            "logo" => a.path("logo_file"),
            "poster" => a.path("poster_file"),
            _ => None,
        });
        if let Some(c) = &cover {
            if !c.exists() {
                if let (Some(dir), Some(name)) = (b.source_file.parent(), c.file_name()) {
                    cover = Some(dir.join(name));
                }
            }
        }
        // truncate long titles (default 3 lines; "False" turns it off)
        let truncate = a.opt_s("truncate_long_titles").unwrap_or_else(|| "3".into());
        if truncate != "False" {
            let n: usize = truncate.parse().unwrap_or(3);
            let lines = splitlines(&b.title_text);
            if lines.len() > n {
                b.title_text = format!("{} ...", lines[..n].join("\n"));
            }
            if b.season_text.chars().count() > 3 {
                b.season_text = format!("{}..", b.season_text.chars().take(3).collect::<String>());
            }
            if b.episode_text.chars().count() > 3 {
                b.episode_text = format!("{}..", b.episode_text.chars().take(3).collect::<String>());
            }
        }
        b.title_text = esc(&b.title_text);
        b.season_text = esc(&b.season_text);
        b.episode_text = esc(&b.episode_text);
        let mut pause_or_play = a.s("pause_or_play", "play");
        if pause_or_play == "watched" {
            pause_or_play = match a.raw("watched") {
                None => "play".into(),
                Some(_) => if a.b("watched", false) { "pause".into() } else { "play".into() },
            };
        }
        let colors: Vec<String> = a.s("control_colors", "white white white white white").split_whitespace().map(|s| s.to_string()).collect();
        let c = |i: usize| colors.get(i).cloned().unwrap_or_else(|| "white".into());
        let percentage = match a.opt_s("percentage").as_deref() {
            None | Some("random") => random_unit(),
            Some(p) => p.parse::<f64>().map(|p| p.clamp(0.0, 1.0)).unwrap_or_else(|_| random_unit()),
        };
        let font = Font::from(a, "white", &r.join("Gotham-Bold.otf"));
        Music {
            font_interline_spacing: -10 + font.interline_spacing,
            font_vertical_shift: -15 + 10 + font.vertical_shift,
            add_controls: a.b("add_controls", false),
            album_cover: cover,
            album_size: a.fl("album_size", 1.0),
            control_colors: [c(0), c(1), c(2), c(3), c(4)],
            draw_heart: a.b("draw_heart", false),
            episode_text_color: a.s("episode_text_color", "white"),
            heart_color: a.s("heart_color", "transparent"),
            heart_stroke_color: a.s("heart_stroke_color", "white"),
            pause: pause_or_play == "pause",
            percentage,
            position: a.s("player_position", "left"),
            player_color: a.s("player_color", "rgba(0,0,0,0.50)"),
            inset: a.i("player_inset", 50),
            style_,
            width: a.i("player_width", 900),
            round_corners: a.b("round_corners", true),
            // TitleCardMaker's default subtitle is the series name
            subtitle: esc(&a.opt_s("subtitle").unwrap_or_else(|| a.s("series_name", ""))),
            timeline_color: a.s("timeline_color", "rgb(29,185,84)"),
            title_dims: Cell::new(None),
            album_dims: Cell::new(None),
            season_x: Cell::new(None),
            episode_x: Cell::new(None),
            cleanup: RefCell::new(Vec::new()),
            font,
            env: env.clone(),
            b,
            r,
        }
    }

    fn control_h(&self) -> i64 {
        if self.add_controls { 108 } else { 0 }
    }
    fn subtitle_h(&self) -> i64 {
        if self.subtitle.is_empty() { 9 } else { 60 }
    }

    /// left / middle / right x of the player's left edge plus a margin
    fn left_x(&self, margin: i64) -> Num {
        match self.position.as_str() {
            "left" => Num::I(self.inset + margin),
            "middle" => Num::F((WIDTH - self.width) as f64 / 2.0 + margin as f64),
            "right" => Num::I(WIDTH - self.width - self.inset + margin),
            _ => Num::I(0),
        }
    }

    fn title(&self) -> Cmds {
        if self.b.title_text.is_empty() {
            return vec![];
        }
        let fo = &self.font;
        let x = self.left_x(50);
        let y = self.inset + self.control_h() + 106 + self.subtitle_h() + self.font_vertical_shift;
        cmds![
            format!("-font \"{}\"", fo.file),
            format!("-fill \"{}\"", fo.color),
            format!("-pointsize {}", f(60.0 * fo.size)),
            format!("-interline-spacing {}", is(self.font_interline_spacing)),
            format!("-interword-spacing {}", is(fo.interword_spacing)),
            format!("-kerning {}", f(fo.kerning)),
            "-gravity southwest",
            format!("-annotate {}{} \"{}\"", x.signed(), is(y), self.b.title_text),
        ]
    }

    fn title_dimensions(&self, m: &mut Magick) -> Dimensions {
        if let Some(d) = self.title_dims.get() {
            return d;
        }
        if self.b.title_text.is_empty() {
            return Dimensions::zero();
        }
        let d = m.get_text_dimensions(
            &self.title(),
            Some(100),
            Num::I(self.font_interline_spacing),
            splitlines(&self.b.title_text).len() as i64,
            false,
        );
        self.title_dims.set(Some(d));
        d
    }

    fn subtitle_cmds(&self) -> Cmds {
        if self.subtitle.is_empty() {
            return vec![];
        }
        let x = self.left_x(53);
        let y = self.inset + self.control_h() + 106;
        cmds![
            format!("-font {}", q(&self.r.join("Gotham-Light.otf"))),
            format!("-fill {}", self.episode_text_color),
            "-pointsize 32",
            "-interline-spacing 0",
            "-interword-spacing 0",
            "-gravity southwest",
            format!("-annotate {}{} \"{}\"", x.signed(), is(y), self.subtitle),
        ]
    }

    fn index(&self, m: &mut Magick) -> Cmds {
        let y = Num::F(HEIGHT as f64 / 2.0 - self.inset as f64 - LINE_Y_INSET as f64 + if self.add_controls { -108.0 } else { 0.0 });
        let font = q(&self.r.join("Gotham-Medium.ttf"));
        let text_cmds = |gravity: &str, text: &str| {
            cmds![
                format!("-gravity {gravity}"),
                format!("-font {font}"),
                format!("-fill \"{}\"", self.episode_text_color),
                "-pointsize 37",
                "-kerning 1",
                "-annotate +0+0",
                format!("\"{text}\""),
            ]
        };
        let mut x = Num::I(0);
        let mut season = vec![];
        if !self.b.hide_season_text {
            season = text_cmds("east", &self.b.season_text);
            let w = m.get_text_dimensions(&season, None, Num::I(0), 1, false).width;
            let dx = Num::I(105).add(w);
            x = match self.position.as_str() {
                "left" => Num::I(WIDTH - self.inset).sub(dx),
                "middle" => Num::F((WIDTH + self.width) as f64 / 2.0).sub(dx),
                "right" => Num::I(self.inset + self.width).sub(dx),
                _ => x,
            };
            self.season_x.set(Some(x));
            let n = season.len();
            season[n - 2] = format!("-annotate {}{}", x.signed(), y.signed());
        }
        let mut episode = vec![];
        if !self.b.hide_episode_text {
            episode = text_cmds("west", &self.b.episode_text);
            let w = m.get_text_dimensions(&episode, None, Num::I(0), 1, false).width;
            let dx = Num::I(105).add(w);
            x = match self.position.as_str() {
                "left" => Num::I(self.inset + self.width).sub(dx),
                "middle" => Num::F((WIDTH + self.width) as f64 / 2.0).sub(dx),
                "right" => Num::I(WIDTH - self.inset).sub(dx),
                _ => x,
            };
            self.episode_x.set(Some(x));
            let n = episode.len();
            episode[n - 2] = format!("-annotate {}{}", x.signed(), y.signed());
        }
        cmds![season, episode]
    }

    fn has_cover(&self) -> bool {
        self.style_ != "basic" && self.album_cover.as_ref().map(|c| c.exists()).unwrap_or(false)
    }

    fn album_dimensions(&self, m: &Magick) -> Dimensions {
        if let Some(d) = self.album_dims.get() {
            return d;
        }
        if !self.has_cover() {
            return Dimensions::zero();
        }
        let max_h = match self.style_.as_str() {
            "artwork" => 300.0,
            "poster" => 400.0,
            _ => 250.0,
        } * self.album_size;
        let max_w = (self.width - 100) as f64;
        let d = m.get_image_dimensions(self.album_cover.as_ref().unwrap());
        let sw = max_w;
        let sh = d.height.v() * (sw / d.width.v());
        let down = if sh > max_h { max_h / sh } else { 1.0 };
        let r = Dimensions { width: Num::F(sw * down), height: Num::F(sh * down) };
        self.album_dims.set(Some(r));
        r
    }

    fn album(&self, m: &mut Magick) -> Cmds {
        if !self.has_cover() {
            return vec![];
        }
        let d = self.album_dimensions(m);
        let x = match self.position.as_str() {
            "left" => Num::F(-(WIDTH as f64 / 2.0) + self.inset as f64 + (self.width as f64 / 2.0)),
            "middle" => Num::I(0),
            _ => Num::F((WIDTH - self.width) as f64 / 2.0 - self.inset as f64),
        };
        let y = Num::I(self.inset + self.control_h() + 106 + self.subtitle_h() + self.font_vertical_shift)
            .add(self.title_dimensions(m).height)
            .add(Num::I(15));
        let cover = self.album_cover.clone().unwrap();
        let mut base = cmds![
            "-gravity south",
            stack(cmds![q(&cover), format!("-resize {}x", d.width), format!(r"-resize x{}\>", d.height)]),
        ];
        if self.style_ == "artwork" || self.style_ == "poster" {
            if self.round_corners {
                let rounded = m.round_image_corners(&cover, &base, Some(d), Num::I(25));
                base[2] = q(&rounded);
                self.cleanup.borrow_mut().push(rounded);
            }
            return add_drop_shadow(base, &shadow(80, 5, 10, 10), x.v(), y.v(), "black", true);
        }
        if self.style_ == "logo" {
            return cmds![base, format!("-geometry {}{}", x.signed(), y.signed()), "-composite"];
        }
        vec![]
    }

    fn glass(&self, m: &mut Magick) -> Cmds {
        let start_x = match self.position.as_str() {
            "left" => Num::I(self.inset),
            "middle" => Num::F((WIDTH - self.width) as f64 / 2.0),
            "right" => Num::I(WIDTH - self.inset - self.width),
            _ => Num::I(0),
        };
        let height = Num::I(self.control_h() + 106 + self.subtitle_h() + self.font_vertical_shift)
            .add(self.title_dimensions(m).height)
            .add(Num::I(15))
            .add(self.album_dimensions(m).height)
            .add(Num::I(if self.style_ == "basic" { 25 } else { 60 }));
        let sy = Num::I(HEIGHT - self.inset).sub(height);
        let (ex, ey) = (start_x.add(Num::I(self.width)), sy.add(height));
        let rr = format!("-draw \"roundrectangle {start_x},{sy} {ex},{ey} 25,25\"");
        cmds![
            stack(cmds!["-clone 0", "-fill white", "-colorize 100", "-fill black", rr.clone(), "-alpha off", "-write mpr:mask", "+delete"]),
            "-mask mpr:mask",
            if self.b.blur { String::new() } else { "-blur 0x12".to_string() },
            "+mask",
            format!("-fill \"{}\"", self.player_color),
            rr,
        ]
    }

    fn timeline(&self) -> Cmds {
        let mut y = (HEIGHT - self.inset - LINE_Y_INSET - 3) as f64;
        if self.add_controls {
            y -= self.control_h() as f64;
        }
        let (w, i) = (WIDTH as f64, self.inset as f64);
        let pw = self.width as f64;
        let bsx = match self.season_x.get() {
            None => match self.position.as_str() {
                "left" => i + 105.0,
                "middle" => (w - pw) / 2.0 + 105.0,
                _ => w - i - pw + 105.0,
            },
            Some(x) => w - x.v() + 15.0,
        };
        let bex = match self.episode_x.get() {
            None => match self.position.as_str() {
                "left" => i + pw - 105.0,
                "middle" => (w + pw) / 2.0 - 105.0,
                _ => w - i - 105.0,
            },
            Some(x) => x.v() - 15.0,
        };
        let fex = ((bex - bsx) * self.percentage) + bsx;
        cmds![
            "-fill \"rgb(120,120,120)\"",
            "-stroke none",
            "-strokewidth 0",
            Rect::new(Coord::new(bsx, y - 3.0), Coord::new(bex, y + 3.0)).draw(),
            format!("-fill \"{}\"", self.timeline_color),
            Rect::new(Coord::new(bsx, y - 3.5), Coord::new(fex, y + 3.5)).draw(),
            format!("-draw \"translate {} circle 0,0 15,0\"", Coord::new(fex, y).s()),
        ]
    }

    fn controls(&self) -> Cmds {
        if !self.add_controls {
            return vec![];
        }
        let x_mid = match self.position.as_str() {
            "left" => self.inset as f64 + self.width as f64 / 2.0,
            "middle" => WIDTH as f64 / 2.0,
            _ => WIDTH as f64 - self.inset as f64 - self.width as f64 / 2.0,
        };
        let y_mid = (HEIGHT - self.inset - LINE_Y_INSET - 14 - 3) as f64;
        let mut c = cmds!["-stroke none", "-strokewidth 0"];
        let visible = |s: &str| !["transparent", "none"].contains(&s.to_lowercase().as_str());
        let mut add = |color: &str, x: f64, y: f64, paths: &[&str]| {
            c.push(format!("-fill \"{color}\""));
            for p in paths {
                c.push(format!("-draw \"translate {},{} scale 1.75,1.75", fxs(x, 0), fxs(y, 0)));
                c.push(format!(r#"path \'{p}\'""#));
            }
        };
        let cc = &self.control_colors;
        if visible(&cc[0]) {
            add(&cc[0], x_mid - 197.0, y_mid + 5.0, &[SHUFFLE_SVG]);
        }
        if visible(&cc[1]) {
            add(&cc[1], x_mid - 100.0, y_mid - 22.0, &[PREVIOUS_SVG]);
        }
        if visible(&cc[2]) {
            if self.pause {
                add(&cc[2], x_mid, y_mid - 52.0, &[PAUSE_SVG]);
            } else {
                add(&cc[2], x_mid, y_mid - 51.0, &[PLAY_SVG]);
            }
        }
        if visible(&cc[3]) {
            add(&cc[3], x_mid + 139.0, y_mid - 23.0, &[NEXT_SVG]);
        }
        if visible(&cc[4]) {
            add(&cc[4], x_mid + 210.0, y_mid - 8.0, &[REPEAT_SVG_1, REPEAT_SVG_2]);
        }
        c
    }

    fn heart(&self, m: &mut Magick) -> Cmds {
        if !self.draw_heart {
            return vec![];
        }
        let x = match self.position.as_str() {
            "left" => (self.inset + self.width) as f64,
            "middle" => (WIDTH + self.width) as f64 / 2.0,
            _ => (WIDTH - self.inset) as f64,
        } - 30.0;
        let y = (HEIGHT - self.inset - self.control_h() - 106 - self.subtitle_h() - self.font_vertical_shift) as f64
            - self.title_dimensions(m).height.v()
            - 15.0
            - self.album_dimensions(m).height.v()
            - if self.style_ == "basic" { 25.0 } else { 60.0 }
            + 28.0;
        cmds![
            format!("-fill \"{}\"", self.heart_color),
            format!("-stroke \"{}\"", self.heart_stroke_color),
            "-strokewidth 2",
            format!("-draw \"translate {},{} scale 1.75,1.75", fxs(x - 7.0, 0), fxs(y + 8.0, 0)),
            format!(r#"path \'{HEART_SVG}\'""#),
        ]
    }
}

impl Card for Music {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        let glass = self.glass(m);
        let album = self.album(m);
        let title = self.title();
        let subtitle = self.subtitle_cmds();
        let index = self.index(m);
        let timeline = self.timeline();
        let controls = self.controls();
        let heart = self.heart(m);
        m.run(&cmds![
            format!("convert {}", q(&self.b.source_file)),
            "-density 100",
            resize_and_style(&st),
            glass,
            album,
            title,
            subtitle,
            index,
            timeline,
            controls,
            heart,
            add_overlay_mask(&st, &self.b.source_file, None, 0, 0),
            resize_output(&self.env),
            q(&self.b.card_file),
        ]);
        let files = self.cleanup.borrow().clone();
        for p in files {
            let _ = std::fs::remove_file(p);
        }
        let _ = fx;
        Ok(())
    }
}
