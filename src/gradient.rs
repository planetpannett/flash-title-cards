//! Gradient title colour: the title in two colours blending into each other, across the title
//! itself (not the whole card), on any style.
//!
//! How: the card is drawn twice, the title once in white and once in black. Everything else is
//! the same in both, so where they differ is exactly the title's letters (their soft edges too),
//! and where the title is. The black drawing then has the letters filled with the gradient.

use std::path::Path;

/// One gradient: from and to colours and a direction ("down", "right" or "diagonal")
#[derive(Clone, Debug, PartialEq)]
pub struct Blend {
    pub from: [u8; 3],
    pub to: [u8; 3],
    pub dir: String,
}

/// The gradients asked for: the title's (`ftc_title_gradient` = the second colour) and the
/// season and episode text's (`ftc_index_gradient`: "same" = the title's colours, or its own
/// second colour with `ftc_index_gradient_from`). `title_from` and `index_from` are the colours
/// they'd have otherwise.
pub fn wanted_both(opts: &crate::pipeline::CardOptions, title_from: [u8; 3], index_from: [u8; 3]) -> (Option<Blend>, Option<Blend>) {
    let get = |k: &str| opts.values.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let dir = get("ftc_title_gradient_dir").map(|d| d.to_lowercase()).unwrap_or_else(|| "down".into());
    let title = get("ftc_title_gradient").and_then(|t| parse_rgb(&t)).map(|to| Blend { from: title_from, to, dir: dir.clone() });
    let index = match get("ftc_index_gradient").as_deref() {
        None => None,
        Some("same") => Some(match &title {
            Some(t) => t.clone(),
            // the title is one colour: its colour into the episode text's
            None => Blend { from: title_from, to: index_from, dir: dir.clone() },
        }),
        Some(to) => parse_rgb(to).map(|to| Blend { from: get("ftc_index_gradient_from").and_then(|f| parse_rgb(&f)).unwrap_or(index_from), to, dir: dir.clone() }),
    };
    (title, index)
}

/// The title's gradient alone (the second colour and the direction); None for a solid colour
pub fn wanted(opts: &crate::pipeline::CardOptions) -> Option<(String, String)> {
    let to = opts.values.get("ftc_title_gradient").map(|v| v.trim().to_string()).filter(|v| !v.is_empty())?;
    parse_rgb(&to)?;
    let dir = opts.values.get("ftc_title_gradient_dir").map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()).unwrap_or_else(|| "down".into());
    Some((to, dir))
}

/// A colour as red, green and blue (#RGB, #RRGGBB, #RRGGBBAA, rgb(…) or a few names)
pub fn parse_rgb(s: &str) -> Option<[u8; 3]> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix('#') {
        let h = if h.len() == 3 || h.len() == 4 { h.chars().take(3).flat_map(|c| [c, c]).collect::<String>() } else { h.to_string() };
        let v = u32::from_str_radix(h.get(..6)?, 16).ok()?;
        return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    }
    if let Some(inner) = t.strip_prefix("rgb(").or_else(|| t.strip_prefix("rgba(")) {
        let p: Vec<f32> = inner.trim_end_matches(')').split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if p.len() >= 3 {
            return Some([p[0] as u8, p[1] as u8, p[2] as u8]);
        }
    }
    Some(match t.to_lowercase().as_str() {
        "white" => [255, 255, 255],
        "black" => [0, 0, 0],
        "red" => [255, 0, 0],
        "gold" => [255, 215, 0],
        "yellow" => [255, 255, 0],
        "orange" => [255, 165, 0],
        "crimson" => [220, 20, 60],
        "skyblue" => [135, 206, 235],
        "silver" => [192, 192, 192],
        "gray" | "grey" => [128, 128, 128],
        _ => return None,
    })
}

/// Make the card from the two drawings: `a` has the title white and the season/episode text
/// black, `b` the other way round (a piece with no gradient is the same in both). Where `a` is
/// brighter is the title, where `b` is brighter the episode text; each is filled with its
/// gradient across its own box. Returns false when neither could be told apart (the card isn't
/// written then).
pub fn apply2(a: &Path, b: &Path, title: Option<&Blend>, index: Option<&Blend>, out: &Path, quality: u8) -> Result<bool, String> {
    let ia = image::open(a).map_err(|e| format!("gradient: {e}"))?.to_rgb8();
    let ib = image::open(b).map_err(|e| format!("gradient: {e}"))?.to_rgb8();
    if ia.dimensions() != ib.dimensions() {
        return Ok(false);
    }
    let (iw, ih) = ia.dimensions();
    let n = (iw * ih) as usize;
    let mut mt = vec![0f32; n];
    let mut mi = vec![0f32; n];
    for (i, (p, q)) in ia.pixels().zip(ib.pixels()).enumerate() {
        let up = (0..3).map(|c| p[c] as i32 - q[c] as i32).max().unwrap_or(0);
        let down = (0..3).map(|c| q[c] as i32 - p[c] as i32).max().unwrap_or(0);
        if title.is_some() {
            mt[i] = up.max(0) as f32 / 255.0;
        }
        if index.is_some() {
            mi[i] = down.max(0) as f32 / 255.0;
        }
    }
    let bbox = |m: &[f32]| -> Option<(u32, u32, u32, u32)> {
        let (mut x0, mut y0, mut x1, mut y1) = (iw, ih, 0u32, 0u32);
        for y in 0..ih {
            for x in 0..iw {
                if m[(y * iw + x) as usize] > 0.5 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
    };
    let tb = title.and(bbox(&mt));
    let ib_box = index.and(bbox(&mi));
    if tb.is_none() && ib_box.is_none() {
        return Ok(false);
    }
    let colour = |bl: &Blend, bx: (u32, u32, u32, u32), x: u32, y: u32| -> [f32; 3] {
        let (x0, y0, x1, y1) = bx;
        let fx = ((x as f32 - x0 as f32) / (x1 - x0).max(1) as f32).clamp(0.0, 1.0);
        let fy = ((y as f32 - y0 as f32) / (y1 - y0).max(1) as f32).clamp(0.0, 1.0);
        let t = match bl.dir.as_str() {
            "right" | "across" => fx,
            "diagonal" => (fx + fy) / 2.0,
            _ => fy,
        };
        [0, 1, 2].map(|c| bl.from[c] as f32 + (bl.to[c] as f32 - bl.from[c] as f32) * t)
    };
    let mut o = ia.clone();
    for y in 0..ih {
        for x in 0..iw {
            let i = (y * iw + x) as usize;
            let (t, e) = (mt[i], mi[i]);
            if t <= 0.0 && e <= 0.0 {
                continue;
            }
            let p = o.get_pixel_mut(x, y);
            // `a` is the card with the title's share in white and the episode text's in black:
            // take the white out, then add both shares back in their gradients' colours
            let gt = match (title, tb) {
                (Some(bl), Some(bx)) if t > 0.0 => colour(bl, bx, x, y),
                _ => [0.0; 3],
            };
            let ge = match (index, ib_box) {
                (Some(bl), Some(bx)) if e > 0.0 => colour(bl, bx, x, y),
                _ => [0.0; 3],
            };
            for c in 0..3 {
                let base = p[c] as f32 - 255.0 * t;
                p[c] = (base + gt[c] * t + ge[c] * e).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    let ext = out.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "jpg" || ext == "jpeg" {
        let f = std::fs::File::create(out).map_err(|e| e.to_string())?;
        let mut wtr = std::io::BufWriter::new(f);
        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut wtr, quality.clamp(1, 100));
        image::DynamicImage::ImageRgb8(o).write_with_encoder(enc).map_err(|e| e.to_string())?;
    } else {
        o.save(out).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

/// The title alone: `white` has it in white, `black` in black
pub fn apply(white: &Path, black: &Path, from: [u8; 3], to: [u8; 3], dir: &str, out: &Path, quality: u8) -> Result<bool, String> {
    apply2(white, black, Some(&Blend { from, to, dir: dir.to_string() }), None, out, quality)
}

#[cfg(test)]
mod tests {
    #[test]
    fn colours() {
        assert_eq!(super::parse_rgb("#FF3D7F"), Some([255, 61, 127]));
        assert_eq!(super::parse_rgb("#fff"), Some([255, 255, 255]));
        assert_eq!(super::parse_rgb("white"), Some([255, 255, 255]));
        assert_eq!(super::parse_rgb("nonsense"), None);
    }

    #[test]
    fn blends_only_the_title() {
        let dir = std::env::temp_dir().join("ftc-grad-test");
        let _ = std::fs::create_dir_all(&dir);
        // a grey card with a 20×10 "title" at (10, 5)
        let card = |v: u8| {
            image::RgbImage::from_fn(40, 20, |x, y| if (10..30).contains(&x) && (5..15).contains(&y) { image::Rgb([v, v, v]) } else { image::Rgb([90, 90, 90]) })
        };
        card(255).save(dir.join("w.png")).unwrap();
        card(0).save(dir.join("b.png")).unwrap();
        let out = dir.join("o.png");
        assert!(super::apply(&dir.join("w.png"), &dir.join("b.png"), [255, 0, 0], [0, 0, 255], "down", &out, 95).unwrap());
        let o = image::open(&out).unwrap().to_rgb8();
        assert_eq!(o.get_pixel(0, 0).0, [90, 90, 90]);
        assert_eq!(o.get_pixel(15, 5).0, [255, 0, 0]);
        assert_eq!(o.get_pixel(15, 14).0, [0, 0, 255]);
    }

    #[test]
    fn title_and_episode_text_apart() {
        let dir = std::env::temp_dir().join("ftc-grad-test2");
        let _ = std::fs::create_dir_all(&dir);
        // title at (10..30, 5..15), episode text at (2..8, 16..19)
        let card = |t: u8, e: u8| {
            image::RgbImage::from_fn(40, 20, |x, y| {
                if (10..30).contains(&x) && (5..15).contains(&y) {
                    image::Rgb([t, t, t])
                } else if (2..8).contains(&x) && (16..19).contains(&y) {
                    image::Rgb([e, e, e])
                } else {
                    image::Rgb([90, 90, 90])
                }
            })
        };
        card(255, 0).save(dir.join("a.png")).unwrap();
        card(0, 255).save(dir.join("b.png")).unwrap();
        let out = dir.join("o.png");
        let t = super::Blend { from: [255, 0, 0], to: [0, 0, 255], dir: "down".into() };
        let e = super::Blend { from: [0, 255, 0], to: [0, 255, 0], dir: "down".into() };
        assert!(super::apply2(&dir.join("a.png"), &dir.join("b.png"), Some(&t), Some(&e), &out, 95).unwrap());
        let o = image::open(&out).unwrap().to_rgb8();
        assert_eq!(o.get_pixel(0, 0).0, [90, 90, 90]);
        assert_eq!(o.get_pixel(15, 5).0, [255, 0, 0]);
        assert_eq!(o.get_pixel(15, 14).0, [0, 0, 255]);
        assert_eq!(o.get_pixel(4, 17).0, [0, 255, 0]);
    }
}
