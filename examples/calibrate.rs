//! Checks the style editor's text moves on every style: renders each style plain, without its
//! title, without its season/episode text, and with each piece moved, then measures where the
//! text ended up. Prints one line per style.
//! usage: calibrate <assets> <source> <logo> <outdir> [style…]
use ftc::cards::{make, Env};
use ftc::magick::Magick;
use ftc::pipeline::*;
use image::GenericImageView;
use std::path::{Path, PathBuf};

const W: u32 = 1280;
const H: u32 = 720;
const SHIFT: i64 = 200; // canvas pixels (3200 wide) = 80 card pixels

fn render(style_id: &str, assets: &Path, src: &Path, logo: &Path, out: &Path, opts: &CardOptions) -> bool {
    let env = Env { assets: assets.to_path_buf(), card_dimensions: format!("{W}x{H}"), quality: 95, temp_dir: std::env::temp_dir() };
    let info = EpisodeInfo {
        series_name: "The Ramparts of Ice".into(),
        year: Some(2024),
        season_number: 1,
        episode_number: 4,
        title: "Impenetrable".into(),
        season_episode_max: 14,
        watched: true,
        ..Default::default()
    };
    let s = style(style_id).unwrap();
    let req = CardRequest {
        style: s,
        info: &info,
        options: opts,
        source_file: src.to_path_buf(),
        card_file: out.to_path_buf(),
        logo_file: Some(logo.to_path_buf()),
        blur: false,
        grayscale: false,
    };
    let args = build_args(&req, assets);
    let mut m = Magick::new(None);
    let (moves, shapes) = edits(opts, &args);
    m.moves = moves;
    m.shapes = shapes;
    let _ = std::fs::remove_file(out);
    let _ = make(style_id, &args, &env).and_then(|c| c.create(&mut m));
    out.exists()
}

/// how far the changed part of `b` is moved from `a` along one axis: the shift (in card
/// pixels) that best lines `a` up with `b` over the area where they differ
fn moved_by(a: &Path, b: &Path, horizontal: bool) -> Option<i64> {
    let (l, t, r, bo) = diff(a, b)?;
    let a = image::open(a).ok()?.to_luma8();
    let b = image::open(b).ok()?.to_luma8();
    let mut best = (u64::MAX, 0i64);
    for s in -150i64..=150 {
        let mut sum = 0u64;
        let mut cnt = 0u64;
        for y in t..=bo {
            for x in l..=r {
                let (sx, sy) = if horizontal { (x as i64 - s, y as i64) } else { (x as i64, y as i64 - s) };
                if sx < 0 || sy < 0 || sx >= W as i64 || sy >= H as i64 {
                    continue;
                }
                let p = a.get_pixel(sx as u32, sy as u32).0[0] as i64;
                let q = b.get_pixel(x, y).0[0] as i64;
                sum += (p - q).unsigned_abs();
                cnt += 1;
            }
        }
        if cnt > 0 {
            let avg = sum * 1000 / cnt;
            if avg < best.0 {
                best = (avg, s);
            }
        }
    }
    Some(best.1)
}

/// box of pixels that differ between two cards: (left, top, right, bottom)
fn diff(a: &Path, b: &Path) -> Option<(u32, u32, u32, u32)> {
    let a = image::open(a).ok()?;
    let b = image::open(b).ok()?;
    let (mut l, mut t, mut r, mut bo) = (u32::MAX, u32::MAX, 0, 0);
    let mut any = false;
    for y in 0..H {
        for x in 0..W {
            let p = a.get_pixel(x, y).0;
            let q = b.get_pixel(x, y).0;
            let d = (0..3).map(|i| (p[i] as i32 - q[i] as i32).abs()).max().unwrap();
            if d > 40 {
                any = true;
                l = l.min(x);
                t = t.min(y);
                r = r.max(x);
                bo = bo.max(y);
            }
        }
    }
    any.then_some((l, t, r, bo))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let assets = PathBuf::from(&a[0]);
    let src = PathBuf::from(&a[1]);
    let logo = PathBuf::from(&a[2]);
    let dir = PathBuf::from(&a[3]);
    std::fs::create_dir_all(&dir).unwrap();
    let only: Vec<String> = a[4..].to_vec();
    let expect = (SHIFT as f64 * W as f64 / 3200.0) as i64;
    for s in styles() {
        if !only.is_empty() && !only.contains(&s.identifier) {
            continue;
        }
        let id = &s.identifier;
        let f = |n: &str| dir.join(format!("{}-{n}.png", id.replace(' ', "_")));
        let base = CardOptions::default();
        let with = |k: &str, v: &str| {
            let mut o = base.clone();
            o.values.insert(k.into(), v.into());
            o
        };
        let mut no_title = base.clone();
        no_title.font_case = "blank".into();
        let mut no_index = base.clone();
        no_index.hide_episode_text = true;
        no_index.hide_season_text = true;
        render(id, &assets, &src, &logo, &f("a"), &base);
        render(id, &assets, &src, &logo, &f("nt"), &no_title);
        render(id, &assets, &src, &logo, &f("ni"), &no_index);
        let mut line = format!("{id:16}");
        for (layer, blank) in [("title", "nt"), ("index", "ni")] {
            let Some(b0) = diff(&f("a"), &f(blank)) else {
                line.push_str(&format!(" | {layer}: none"));
                continue;
            };
            let mut res = Vec::new();
            for axis in ["x", "y"] {
                let key = format!("ftc_{layer}_{axis}");
                let name = format!("{layer}{axis}");
                let by = if axis == "x" { SHIFT } else { -SHIFT };
                render(id, &assets, &src, &logo, &f(&name), &with(&key, &by.to_string()));
                // where the layer is now: the moved card against the card without that layer
                let got = moved_by(&f("a"), &f(&name), axis == "x");
                res.push(match got {
                    Some(g) if (g - if axis == "x" { expect } else { -expect }).abs() <= 3 => format!("{axis} ok"),
                    Some(g) => format!("{axis} {g}"),
                    None => format!("{axis} ?"),
                });
            }
            line.push_str(&format!(" | {layer} {:?}: {}", b0, res.join(", ")));
        }
        println!("{line}");
    }
}
