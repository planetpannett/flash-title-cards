//! Gradient title colour: the title in two colours blending into each other, across the title
//! itself (not the whole card), on any style.
//!
//! How: the card is drawn twice, the title once in white and once in black. Everything else is
//! the same in both, so where they differ is exactly the title's letters (their soft edges too),
//! and where the title is. The black drawing then has the letters filled with the gradient.

use std::path::Path;

/// The gradient asked for: the second colour and the direction ("down", "right" or
/// "diagonal"); None for a solid colour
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

/// Make the card from the two drawings: `white` (title in white) and `black` (title in black).
/// Returns false when no title could be told apart (the card isn't written then).
pub fn apply(white: &Path, black: &Path, from: [u8; 3], to: [u8; 3], dir: &str, out: &Path, quality: u8) -> Result<bool, String> {
    let w = image::open(white).map_err(|e| format!("gradient: {e}"))?.to_rgb8();
    let mut b = image::open(black).map_err(|e| format!("gradient: {e}"))?.to_rgb8();
    if w.dimensions() != b.dimensions() {
        return Ok(false);
    }
    let (iw, ih) = b.dimensions();
    // how much of each pixel is title (0–1)
    let mask: Vec<f32> = w
        .pixels()
        .zip(b.pixels())
        .map(|(p, q)| (0..3).map(|c| p[c].saturating_sub(q[c])).max().unwrap_or(0) as f32 / 255.0)
        .collect();
    // the title's box: where it's clearly there
    let (mut x0, mut y0, mut x1, mut y1) = (iw, ih, 0u32, 0u32);
    for y in 0..ih {
        for x in 0..iw {
            if mask[(y * iw + x) as usize] > 0.5 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return Ok(false);
    }
    let (bw, bh) = ((x1 - x0).max(1) as f32, (y1 - y0).max(1) as f32);
    for y in 0..ih {
        for x in 0..iw {
            let m = mask[(y * iw + x) as usize];
            if m <= 0.0 {
                continue;
            }
            let fx = ((x as f32 - x0 as f32) / bw).clamp(0.0, 1.0);
            let fy = ((y as f32 - y0 as f32) / bh).clamp(0.0, 1.0);
            let t = match dir {
                "right" | "across" => fx,
                "diagonal" => (fx + fy) / 2.0,
                _ => fy,
            };
            let p = b.get_pixel_mut(x, y);
            for c in 0..3 {
                let g = from[c] as f32 + (to[c] as f32 - from[c] as f32) * t;
                // the black drawing is the card with the title's share taken out: add it back in
                // the gradient's colour
                p[c] = (p[c] as f32 + g * m).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    let ext = out.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "jpg" || ext == "jpeg" {
        let f = std::fs::File::create(out).map_err(|e| e.to_string())?;
        let mut wtr = std::io::BufWriter::new(f);
        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut wtr, quality.clamp(1, 100));
        image::DynamicImage::ImageRgb8(b).write_with_encoder(enc).map_err(|e| e.to_string())?;
    } else {
        b.save(out).map_err(|e| e.to_string())?;
    }
    Ok(true)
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
}
