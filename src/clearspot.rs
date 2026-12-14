//! Finding a clear spot for the title: how busy each part of a picture is (edges and detail),
//! and which of the nine places (left, middle, right × top, middle, bottom) covers the least.

/// How busy a picture is, on a grid of COLS × ROWS cells, from 0 (plain) to 1 (the busiest)
pub const COLS: usize = 64;
pub const ROWS: usize = 36;

pub struct BusyMap {
    pub cells: Vec<f32>,
    /// people in the picture (left, top, right, bottom as shares): the writing keeps off them
    pub people: Vec<(f32, f32, f32, f32)>,
}

impl BusyMap {
    pub fn of_image(img: &image::DynamicImage) -> BusyMap {
        let small = img.resize_exact(320, 180, image::imageops::FilterType::Triangle).to_luma8();
        let (w, h) = (320usize, 180usize);
        let px = |x: usize, y: usize| small.get_pixel(x as u32, y as u32)[0] as f32;
        // edge strength (Sobel), leaving out the outer pixels
        let mut edge = vec![0f32; w * h];
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let gx = px(x + 1, y - 1) + 2.0 * px(x + 1, y) + px(x + 1, y + 1) - px(x - 1, y - 1) - 2.0 * px(x - 1, y) - px(x - 1, y + 1);
                let gy = px(x - 1, y + 1) + 2.0 * px(x, y + 1) + px(x + 1, y + 1) - px(x - 1, y - 1) - 2.0 * px(x, y - 1) - px(x + 1, y - 1);
                edge[y * w + x] = (gx * gx + gy * gy).sqrt();
            }
        }
        let (cw, ch) = (w / COLS, h / ROWS);
        let mut cells = vec![0f32; COLS * ROWS];
        for cy in 0..ROWS {
            for cx in 0..COLS {
                let mut sum = 0.0;
                for y in cy * ch..(cy + 1) * ch {
                    for x in cx * cw..(cx + 1) * cw {
                        sum += edge[y * w + x];
                    }
                }
                cells[cy * COLS + cx] = sum / (cw * ch) as f32;
            }
        }
        // soften (a little spread), then scale so the busiest few cells are 1
        let mut soft = vec![0f32; COLS * ROWS];
        for cy in 0..ROWS {
            for cx in 0..COLS {
                let (mut s, mut n) = (0.0, 0.0);
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (x, y) = (cx as i32 + dx, cy as i32 + dy);
                        if x >= 0 && y >= 0 && (x as usize) < COLS && (y as usize) < ROWS {
                            s += cells[y as usize * COLS + x as usize];
                            n += 1.0;
                        }
                    }
                }
                soft[cy * COLS + cx] = s / n;
            }
        }
        let mut sorted = soft.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let top = sorted[(sorted.len() as f32 * 0.95) as usize].max(1.0);
        let people = crate::people::find(img).into_iter().map(|f| f.0).collect();
        BusyMap { cells: soft.iter().map(|v| (v / top).min(1.0)).collect(), people }
    }

    pub fn of_file(path: &std::path::Path) -> Option<BusyMap> {
        image::open(path).ok().map(|i| BusyMap::of_image(&i))
    }

    /// How much of a box (fractions of the card) is over people, 0–1
    pub fn on_people(&self, l: f32, t: f32, r: f32, b: f32) -> f32 {
        let area = ((r - l) * (b - t)).max(1e-6);
        let covered: f32 = self
            .people
            .iter()
            .map(|p| (r.min(p.2) - l.max(p.0)).max(0.0) * (b.min(p.3) - t.max(p.1)).max(0.0))
            .sum();
        (covered / area).min(1.0)
    }

    /// How bad a place is for the writing: over people counts far more than over busy detail
    pub fn cost(&self, l: f32, t: f32, r: f32, b: f32) -> f32 {
        self.on_people(l, t, r, b) * 3.0 + self.score(l, t, r, b)
    }

    /// How busy a box is (in fractions of the card), 0–1
    pub fn score(&self, l: f32, t: f32, r: f32, b: f32) -> f32 {
        let x0 = ((l.max(0.0) * COLS as f32) as usize).min(COLS - 1);
        let x1 = ((r.min(1.0) * COLS as f32).ceil() as usize).clamp(x0 + 1, COLS);
        let y0 = ((t.max(0.0) * ROWS as f32) as usize).min(ROWS - 1);
        let y1 = ((b.min(1.0) * ROWS as f32).ceil() as usize).clamp(y0 + 1, ROWS);
        let (mut s, mut n) = (0.0, 0.0);
        for y in y0..y1 {
            for x in x0..x1 {
                s += self.cells[y * COLS + x];
                n += 1.0;
            }
        }
        if n > 0.0 { s / n } else { 1.0 }
    }
}

/// Where a box of this size (fractions of the card) lands in each place, as the text position
/// puts it: 6% in from the sides, 8% from the top and bottom
pub fn place_box(across: &str, updown: &str, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let l = match across {
        "left" => 0.06,
        "right" => 0.94 - w,
        _ => 0.5 - w / 2.0,
    };
    let t = match updown {
        "top" => 0.08,
        "bottom" => 0.92 - h,
        _ => 0.5 - h / 2.0,
    };
    (l, t, l + w, t + h)
}

/// The nine places, as (across, up/down)
pub const ALL: [(&str, &str); 9] = [
    ("left", "top"), ("middle", "top"), ("right", "top"),
    ("left", "middle"), ("middle", "middle"), ("right", "middle"),
    ("left", "bottom"), ("middle", "bottom"), ("right", "bottom"),
];

/// A place's name in the setting: "left-top"
pub fn key(p: (&str, &str)) -> String {
    format!("{}-{}", p.0, p.1)
}

/// The places allowed by the setting: the ones picked ("left-top,right-top"), or the older
/// "all", "sides" or "bottom"
pub fn places(which: &str) -> Vec<(&'static str, &'static str)> {
    if which.trim() == "none" {
        return Vec::new();
    }
    if which.contains('-') {
        let picked: Vec<&str> = which.split(',').map(|w| w.trim()).collect();
        let v: Vec<(&'static str, &'static str)> = ALL.into_iter().filter(|p| picked.contains(&key(*p).as_str())).collect();
        if !v.is_empty() {
            return v;
        }
    }
    let all = [
        ("left", "top"), ("middle", "top"), ("right", "top"),
        ("left", "middle"), ("middle", "middle"), ("right", "middle"),
        ("left", "bottom"), ("middle", "bottom"), ("right", "bottom"),
    ];
    all.into_iter()
        .filter(|(a, u)| match which {
            "sides" => *a != "middle",
            "bottom" => *u == "bottom",
            _ => true,
        })
        .collect()
}

/// The setting for a set of picked places: "all", "none" or "left-top,right-top"
pub fn places_value(picked: &[(&str, &str)]) -> String {
    let on: Vec<String> = ALL.into_iter().filter(|p| picked.contains(p)).map(key).collect();
    match on.len() {
        0 => "none".into(),
        9 => "all".into(),
        _ => on.join(","),
    }
}

/// The clearest place for a box of this size, and how busy it is there
pub fn best(map: &BusyMap, w: f32, h: f32, which: &str) -> Option<((&'static str, &'static str), f32)> {
    places(which)
        .into_iter()
        .map(|p| {
            let (l, t, r, b) = place_box(p.0, p.1, w, h);
            // a small nudge toward the style's usual middle-height places, so ties look calm
            let tie = if p.1 == "middle" && p.0 == "middle" { 0.03 } else { 0.0 };
            (p, map.cost(l, t, r, b) + tie)
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
}

/// Busier than this everywhere: the text gets more shadow behind it
pub const BUSY: f32 = 0.42;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_the_plain_side() {
        // left half noisy, right half plain
        let mut img = image::RgbImage::new(640, 360);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let v = if x < 320 { if (x / 3 + y / 3) % 2 == 0 { 255 } else { 0 } } else { 128 };
            *p = image::Rgb([v, v, v]);
        }
        let mut map = BusyMap::of_image(&image::DynamicImage::ImageRgb8(img));
        map.people.clear();
        let ((a, _), score) = best(&map, 0.35, 0.25, "all").unwrap();
        assert_eq!(a, "right");
        assert!(score < 0.1);
        // a person on the plain side: it goes over the busy side instead
        map.people.push((0.55, 0.0, 1.0, 1.0));
        let ((a, _), _) = best(&map, 0.35, 0.25, "all").unwrap();
        assert_eq!(a, "left");
        let ((a, u), _) = best(&map, 0.35, 0.25, "right-top,right-bottom").unwrap();
        assert_eq!(a, "right");
        assert!(u == "top" || u == "bottom");
    }
}
