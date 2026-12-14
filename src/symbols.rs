//! Symbols: small line pictures (a sword, a game controller, a basketball…) drawn in a 24×24 box,
//! for Symbol Tag's "[ S02 ⚔ E13 ]" and the shape picker. Each is lines, closed outlines and
//! circles, so ImageMagick and the app's own picker draw them the same.

/// (identifier, name)
pub const SYMBOLS: [(&str, &str); 17] = [
    ("sword", "Sword"),
    ("controller", "Controller"),
    ("basketball", "Basketball"),
    ("gun", "Gun"),
    ("car", "Car"),
    ("football", "American football"),
    ("soccer", "Football"),
    ("star", "Star"),
    ("heart", "Heart"),
    ("lightning", "Lightning"),
    ("skull", "Skull"),
    ("crown", "Crown"),
    ("music", "Music"),
    ("film", "Film"),
    ("flame", "Flame"),
    ("rocket", "Rocket"),
    ("none", "None"),
];

pub fn is_symbol(id: &str) -> bool {
    SYMBOLS.iter().any(|(s, _)| *s == id.trim().to_lowercase())
}

pub fn label(id: &str) -> String {
    SYMBOLS.iter().find(|(s, _)| *s == id.trim().to_lowercase()).map(|s| s.1.to_string()).unwrap_or_else(|| id.to_string())
}

pub type P = (f64, f64);

/// One part of a symbol
pub enum Part {
    Line(Vec<P>),
    Closed(Vec<P>),
    Circle(P, f64),
}

fn arc(cx: f64, cy: f64, r: f64, from: f64, to: f64, n: usize) -> Vec<P> {
    (0..=n)
        .map(|i| {
            let a = (from + (to - from) * i as f64 / n as f64).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// A symbol's parts, in a 24×24 box
pub fn parts(id: &str) -> Vec<Part> {
    use Part::*;
    match id.trim().to_lowercase().as_str() {
        "sword" => vec![
            Closed(vec![(20.0, 3.0), (21.0, 3.0), (21.0, 5.5), (11.5, 15.0), (9.0, 12.5), (18.5, 3.0)]),
            Line(vec![(6.5, 10.5), (13.5, 17.5)]),
            Line(vec![(9.0, 15.0), (4.5, 19.5)]),
            Circle((3.7, 20.3), 1.2),
        ],
        "controller" => {
            let mut body = vec![(6.0, 8.0), (18.0, 8.0)];
            body.extend(arc(18.0, 12.5, 4.5, -90.0, 30.0, 6));
            body.extend([(21.0, 17.5), (19.0, 18.3), (17.3, 17.3), (15.5, 15.0), (8.5, 15.0), (6.7, 17.3), (5.0, 18.3), (3.0, 17.5)]);
            body.extend(arc(6.0, 12.5, 4.5, 150.0, 270.0, 6));
            vec![Closed(body), Line(vec![(7.0, 10.5), (7.0, 13.5)]), Line(vec![(5.5, 12.0), (8.5, 12.0)]), Circle((16.0, 11.0), 0.8), Circle((18.0, 13.0), 0.8)]
        }
        "basketball" => vec![
            Circle((12.0, 12.0), 9.0),
            Line(vec![(3.0, 12.0), (21.0, 12.0)]),
            Line(vec![(12.0, 3.0), (12.0, 21.0)]),
            Line(vec![(5.6, 5.6), (7.8, 8.6), (8.7, 12.0), (7.8, 15.4), (5.6, 18.4)]),
            Line(vec![(18.4, 5.6), (16.2, 8.6), (15.3, 12.0), (16.2, 15.4), (18.4, 18.4)]),
        ],
        "gun" => vec![
            Closed(vec![(3.0, 7.0), (21.0, 7.0), (21.0, 11.0), (13.0, 11.0), (12.0, 13.0), (10.0, 13.0), (8.8, 19.0), (5.0, 19.0), (6.4, 11.0), (3.0, 11.0)]),
            Line(vec![(10.5, 13.0), (11.0, 15.0), (12.8, 15.0)]),
        ],
        "car" => vec![
            Closed(vec![(3.0, 16.0), (3.0, 12.0), (5.2, 7.0), (18.8, 7.0), (21.0, 12.0), (21.0, 16.0)]),
            Line(vec![(5.0, 12.0), (19.0, 12.0)]),
            Circle((7.5, 16.5), 1.9),
            Circle((16.5, 16.5), 1.9),
        ],
        "football" => vec![
            Closed(vec![(5.0, 19.0), (4.6, 14.0), (6.5, 9.5), (10.0, 6.4), (14.0, 5.0), (19.0, 5.0), (19.4, 10.0), (17.5, 14.5), (14.0, 17.6), (10.0, 19.0)]),
            Line(vec![(9.0, 15.0), (15.0, 9.0)]),
            Line(vec![(10.0, 11.5), (12.5, 14.0)]),
            Line(vec![(11.5, 10.0), (14.0, 12.5)]),
        ],
        "soccer" => vec![
            Circle((12.0, 12.0), 9.0),
            Closed(vec![(12.0, 8.0), (15.0, 10.2), (13.9, 13.6), (10.1, 13.6), (9.0, 10.2)]),
            Line(vec![(12.0, 8.0), (12.0, 3.2)]),
            Line(vec![(15.0, 10.2), (20.3, 8.6)]),
            Line(vec![(13.9, 13.6), (17.0, 19.4)]),
            Line(vec![(10.1, 13.6), (7.0, 19.4)]),
            Line(vec![(9.0, 10.2), (3.7, 8.6)]),
        ],
        "star" => {
            let pts: Vec<P> = (0..10)
                .map(|i| {
                    let r = if i % 2 == 0 { 9.5 } else { 4.0 };
                    let a = (-90.0 + 36.0 * i as f64).to_radians();
                    (12.0 + r * a.cos(), 12.8 + r * a.sin())
                })
                .collect();
            vec![Closed(pts)]
        }
        "heart" => {
            let pts: Vec<P> = (0..40)
                .map(|i| {
                    let t = std::f64::consts::TAU * i as f64 / 40.0;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                    (12.0 + x * 0.55, 11.5 - y * 0.55)
                })
                .collect();
            vec![Closed(pts)]
        }
        "lightning" => vec![Closed(vec![(13.0, 2.0), (4.0, 14.0), (11.0, 14.0), (10.0, 22.0), (19.0, 10.0), (12.0, 10.0)])],
        "skull" => {
            let mut head = arc(12.0, 11.0, 8.0, 150.0, 390.0, 14);
            head.extend([(17.0, 15.6), (17.0, 20.0), (7.0, 20.0), (7.0, 15.6)]);
            vec![Closed(head), Circle((9.0, 11.0), 1.7), Circle((15.0, 11.0), 1.7), Line(vec![(10.0, 20.0), (10.0, 17.5)]), Line(vec![(14.0, 20.0), (14.0, 17.5)])]
        }
        "crown" => vec![Closed(vec![(3.0, 8.0), (7.5, 12.0), (12.0, 5.0), (16.5, 12.0), (21.0, 8.0), (19.0, 19.0), (5.0, 19.0)])],
        "music" => vec![Line(vec![(9.0, 18.0), (9.0, 5.0), (20.0, 3.0), (20.0, 16.0)]), Circle((6.5, 18.0), 2.5), Circle((17.5, 16.0), 2.5)],
        "film" => vec![
            Closed(vec![(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0)]),
            Line(vec![(7.0, 5.0), (7.0, 19.0)]),
            Line(vec![(17.0, 5.0), (17.0, 19.0)]),
            Line(vec![(3.0, 9.0), (7.0, 9.0)]),
            Line(vec![(3.0, 15.0), (7.0, 15.0)]),
            Line(vec![(17.0, 9.0), (21.0, 9.0)]),
            Line(vec![(17.0, 15.0), (21.0, 15.0)]),
        ],
        "flame" => vec![Closed(vec![
            (12.0, 22.0), (8.0, 21.0), (5.0, 18.0), (4.0, 14.0), (6.0, 9.5), (8.0, 6.0), (8.0, 3.0), (11.0, 5.0), (13.0, 8.5), (12.0, 13.0), (14.0, 12.5), (16.0, 11.0), (17.5, 14.0), (17.5, 17.5), (15.5, 20.5),
        ])],
        "rocket" => vec![
            Closed(vec![(12.0, 15.0), (9.0, 12.0), (11.0, 8.0), (15.5, 4.0), (22.0, 2.0), (20.0, 8.5), (16.0, 13.0)]),
            Line(vec![(9.0, 12.0), (5.0, 12.0), (7.0, 9.0), (11.0, 8.0)]),
            Line(vec![(12.0, 15.0), (12.0, 19.0), (15.0, 17.0), (16.0, 13.0)]),
            Line(vec![(7.5, 16.5), (4.5, 19.5)]),
        ],
        _ => vec![],
    }
}

fn n(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
}

/// The symbol as ImageMagick drawing commands (lines in `colour`, `width` thick at 24×24), in a
/// box of `size` at (x, y)
pub fn mvg(id: &str, x: f64, y: f64, size: f64) -> Option<String> {
    let ps = parts(id);
    if ps.is_empty() {
        return None;
    }
    let k = size / 24.0;
    let pt = |p: &P| format!("{},{}", n(x + p.0 * k), n(y + p.1 * k));
    let mut out = Vec::new();
    for part in &ps {
        match part {
            Part::Line(v) => out.push(format!("polyline {}", v.iter().map(pt).collect::<Vec<_>>().join(" "))),
            Part::Closed(v) => out.push(format!("polygon {}", v.iter().map(pt).collect::<Vec<_>>().join(" "))),
            Part::Circle(c, r) => out.push(format!("circle {} {}", pt(c), pt(&(c.0 + r, c.1)))),
        }
    }
    Some(out.join(" "))
}

/// ImageMagick commands drawing a symbol: outlines `stroke` thick (at 24×24) in `colour`
pub fn draw(id: &str, x: f64, y: f64, size: f64, colour: &str, stroke: f64) -> Vec<String> {
    match mvg(id, x, y, size) {
        Some(d) => vec![
            "-fill none".into(),
            format!("-stroke \"{colour}\""),
            format!("-strokewidth {}", n((stroke * size / 24.0).max(1.0))),
            format!("-draw \"stroke-linecap round stroke-linejoin round {d}\""),
            "+stroke".into(),
        ],
        None => vec![],
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_symbol_draws() {
        for (id, _) in super::SYMBOLS {
            if id != "none" {
                assert!(super::mvg(id, 0.0, 0.0, 24.0).is_some(), "{id}");
            }
        }
    }
}
