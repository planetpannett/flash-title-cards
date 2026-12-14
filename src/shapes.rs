//! Shapes for the styles that draw one (Shape, Glass Pill's badge, Framed Strip's frame): each
//! is an outline of points in a 1×1 box (y down), so it can be drawn by ImageMagick at any size
//! and shown as a little picture in the shape picker.
use std::f64::consts::PI;

/// Every shape, in the order the picker shows them
pub const NAMES: [&str; 21] = [
    "circle",
    "diamond",
    "square",
    "rounded square",
    "up triangle",
    "down triangle",
    "pentagon",
    "hexagon",
    "octagon",
    "star",
    "starburst",
    "heart",
    "wiggly circle",
    "cloud",
    "moon",
    "shield",
    "lightning",
    "speech bubble",
    "witch hat",
    "christmas tree",
    "flame",
];

/// The name as shown ("Witch hat")
pub fn label(name: &str) -> String {
    let mut c = name.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn is_shape(name: &str) -> bool {
    NAMES.contains(&name.trim().to_lowercase().as_str())
}

type P = (f64, f64);

fn regular(n: usize, rot_deg: f64, r: f64) -> Vec<P> {
    (0..n)
        .map(|i| {
            let a = (rot_deg + 360.0 * i as f64 / n as f64).to_radians();
            (0.5 + r * a.cos(), 0.5 + r * a.sin())
        })
        .collect()
}

fn star(n: usize, r1: f64, r2: f64) -> Vec<P> {
    (0..2 * n)
        .map(|i| {
            let r = if i % 2 == 0 { r1 } else { r2 };
            let a = (-90.0 + 180.0 * i as f64 / n as f64).to_radians();
            (0.5 + r * a.cos(), 0.5 + r * a.sin())
        })
        .collect()
}

/// Points along a path of cubic curves: start, then (c1, c2, end) for each curve, in a 48×48 box
fn curves(start: P, segs: &[(P, P, P)]) -> Vec<P> {
    let mut out = vec![start];
    let mut p0 = start;
    for &(c1, c2, p3) in segs {
        for k in 1..=16 {
            let t = k as f64 / 16.0;
            let u = 1.0 - t;
            let x = u * u * u * p0.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * p3.0;
            let y = u * u * u * p0.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * p3.1;
            out.push((x, y));
        }
        p0 = p3;
    }
    out
}

fn from48(v: Vec<P>) -> Vec<P> {
    v.into_iter().map(|(x, y)| (x / 48.0, y / 48.0)).collect()
}

fn line(a: P, b: P) -> (P, P, P) {
    (a, b, b)
}

/// The outline of a shape as points in a 1×1 box, or None for a name that isn't a shape
pub fn outline(name: &str) -> Option<Vec<P>> {
    let n = name.trim().to_lowercase();
    let pts = match n.as_str() {
        "circle" => (0..96).map(|i| {
            let a = 2.0 * PI * i as f64 / 96.0;
            (0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin())
        })
        .collect(),
        "diamond" => vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)],
        "square" => vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        "rounded square" => {
            let r = 0.22;
            let mut v = Vec::new();
            for (cx, cy, a0) in [(1.0 - r, r, -90.0), (1.0 - r, 1.0 - r, 0.0), (r, 1.0 - r, 90.0), (r, r, 180.0)] {
                for k in 0..=12 {
                    let a = (a0 + 90.0 * k as f64 / 12.0_f64).to_radians();
                    v.push((cx + r * a.cos(), cy + r * a.sin()));
                }
            }
            v
        }
        "up triangle" => vec![(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)],
        "down triangle" => vec![(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)],
        "pentagon" => regular(5, -90.0, 0.5),
        "hexagon" => regular(6, 0.0, 0.5),
        "octagon" => regular(8, 22.5, 0.5),
        "star" => star(5, 0.5, 0.21),
        "starburst" => star(12, 0.5, 0.36),
        "wiggly circle" => (0..180)
            .map(|i| {
                let t = 2.0 * PI * i as f64 / 180.0;
                let r = 0.44 + 0.06 * (10.0 * t).sin();
                (0.5 + r * t.cos(), 0.5 + r * t.sin())
            })
            .collect(),
        "heart" => from48(curves(
            (24.0, 43.0),
            &[
                ((10.0, 33.0), (3.0, 24.0), (3.0, 15.5)),
                ((3.0, 9.0), (8.0, 4.0), (14.0, 4.0)),
                ((18.0, 4.0), (21.5, 6.5), (24.0, 10.5)),
                ((26.5, 6.5), (30.0, 4.0), (34.0, 4.0)),
                ((40.0, 4.0), (45.0, 9.0), (45.0, 15.5)),
                ((45.0, 24.0), (38.0, 33.0), (24.0, 43.0)),
            ],
        )),
        "cloud" => from48(curves(
            (13.0, 37.0),
            &[
                ((6.0, 37.0), (3.0, 32.5), (3.0, 28.0)),
                ((3.0, 23.0), (7.5, 20.0), (12.0, 20.5)),
                ((12.5, 13.5), (18.0, 9.5), (24.0, 10.0)),
                ((29.5, 10.5), (33.5, 14.0), (34.5, 18.5)),
                ((40.0, 18.0), (45.0, 22.0), (45.0, 27.5)),
                ((45.0, 33.0), (41.0, 37.0), (36.0, 37.0)),
                line((36.0, 37.0), (13.0, 37.0)),
            ],
        )),
        "moon" => from48(curves(
            (31.0, 4.0),
            &[
                ((19.0, 6.0), (10.0, 14.5), (10.0, 25.0)),
                ((10.0, 36.0), (19.0, 44.0), (31.0, 44.0)),
                ((35.0, 44.0), (38.5, 43.0), (41.5, 41.0)),
                ((31.0, 39.5), (23.0, 32.0), (23.0, 23.0)),
                ((23.0, 14.5), (27.0, 8.0), (31.0, 4.0)),
            ],
        )),
        "shield" => from48(curves(
            (24.0, 3.0),
            &[
                line((24.0, 3.0), (42.0, 9.5)),
                ((42.0, 26.0), (36.0, 38.0), (24.0, 45.0)),
                ((12.0, 38.0), (6.0, 26.0), (6.0, 9.5)),
                line((6.0, 9.5), (24.0, 3.0)),
            ],
        )),
        "lightning" => from48(vec![(28.0, 2.0), (8.0, 27.0), (22.0, 27.0), (17.0, 46.0), (40.0, 18.0), (26.0, 18.0), (32.0, 2.0)]),
        "speech bubble" => from48(curves(
            (8.0, 6.0),
            &[
                line((8.0, 6.0), (40.0, 6.0)),
                ((42.5, 6.0), (44.0, 7.5), (44.0, 10.0)),
                line((44.0, 10.0), (44.0, 31.0)),
                ((44.0, 33.5), (42.5, 35.0), (40.0, 35.0)),
                line((40.0, 35.0), (20.0, 35.0)),
                line((20.0, 35.0), (10.0, 44.0)),
                line((10.0, 44.0), (11.0, 35.0)),
                line((11.0, 35.0), (8.0, 35.0)),
                ((5.5, 35.0), (4.0, 33.5), (4.0, 31.0)),
                line((4.0, 31.0), (4.0, 10.0)),
                ((4.0, 7.5), (5.5, 6.0), (8.0, 6.0)),
            ],
        )),
        // one outline: the brim, up one side of the cone to the bent tip, and back down
        "witch hat" => from48(curves(
            (2.0, 39.0),
            &[
                ((10.0, 35.5), (14.0, 35.0), (16.0, 35.0)),
                line((16.0, 35.0), (22.0, 12.0)),
                ((23.5, 7.0), (28.0, 3.5), (34.5, 3.0)),
                ((29.5, 7.5), (28.5, 12.5), (31.0, 18.0)),
                line((31.0, 18.0), (33.5, 35.0)),
                ((36.0, 35.0), (40.0, 35.5), (46.0, 39.0)),
                ((36.0, 43.0), (12.0, 43.0), (2.0, 39.0)),
            ],
        )),
        "christmas tree" => from48(vec![
            (24.0, 2.0),
            (35.0, 16.0),
            (29.5, 16.0),
            (39.0, 28.0),
            (32.0, 28.0),
            (43.0, 40.0),
            (27.0, 40.0),
            (27.0, 46.0),
            (21.0, 46.0),
            (21.0, 40.0),
            (5.0, 40.0),
            (16.0, 28.0),
            (9.0, 28.0),
            (18.5, 16.0),
            (13.0, 16.0),
        ]),
        "flame" => from48(curves(
            (24.0, 46.0),
            &[
                ((14.0, 46.0), (7.0, 39.0), (7.0, 30.0)),
                ((7.0, 21.0), (14.0, 15.0), (17.0, 7.0)),
                ((20.0, 12.0), (19.0, 17.0), (21.0, 21.0)),
                ((24.0, 13.0), (29.0, 6.0), (28.0, 1.0)),
                ((36.0, 8.0), (41.0, 18.0), (41.0, 29.0)),
                ((41.0, 39.0), (34.0, 46.0), (24.0, 46.0)),
            ],
        )),
        _ => return None,
    };
    Some(pts)
}

/// An ImageMagick `polygon` for a shape fitted into the box at (x, y) of size w×h
pub fn polygon(name: &str, x: f64, y: f64, w: f64, h: f64) -> Option<String> {
    let pts = outline(name)?;
    let s: Vec<String> = pts.iter().map(|(px, py)| format!("{:.1},{:.1}", x + px * w, y + py * h)).collect();
    Some(format!("polygon {}", s.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_shape_has_an_outline_inside_its_box() {
        for n in NAMES {
            let p = outline(n).unwrap_or_else(|| panic!("{n}"));
            assert!(p.len() >= 3, "{n}");
            for (x, y) in p {
                assert!((-0.01..=1.01).contains(&x) && (-0.01..=1.01).contains(&y), "{n} {x},{y}");
            }
        }
        assert!(polygon("heart", 0.0, 0.0, 100.0, 100.0).unwrap().starts_with("polygon "));
    }
}
