//! Text position: move a style's writing – and any box, bar or line that goes with it – to the
//! left, right, top or bottom of the card. The card is drawn once to find its pieces (as the
//! style editor does), and the moves that put them on that side are kept with the options.
use super::editor_page::{self, El};
use crate::library::{Episode, Series};
use crate::pipeline::{self, CardOptions};
use crate::settings::Settings;

pub const SIDES: [(&str, &str); 5] = [("", "Style default"), ("left", "Left"), ("right", "Right"), ("top", "Top"), ("bottom", "Bottom")];

/// The options with any earlier position (and the moves it made) taken off
pub fn without_position(o: &CardOptions) -> CardOptions {
    let mut o = o.clone();
    if o.values.remove("ftc_position").is_some() {
        o.values.retain(|k, _| !(k.starts_with("ftc_") && (k.ends_with("_x") || k.ends_with("_y") || k.ends_with("_link"))));
        o.values.remove("fade_side");
    }
    o
}

/// The options with the writing moved to `side` ("" = where the style puts it), worked out on
/// this episode's card (or a sample card)
pub fn place(s: &Settings, style: &str, opts: &CardOptions, ep: Option<(&Series, &Episode)>, side: &str, tag: &str) -> Result<CardOptions, String> {
    let mut base = without_position(opts);
    // moves made in the editor are replaced by the side's
    base.values.retain(|k, _| !(k.starts_with("ftc_") && (k.ends_with("_x") || k.ends_with("_y") || k.ends_with("_link"))));
    if side.is_empty() {
        return Ok(base);
    }
    let block = pipeline::moves_as_block(style);
    let shots = editor_page::draw_all_as(tag, s, style, &base, block, ep)?;
    let texts: Vec<(El, egui::Rect)> = shots.pieces.iter().filter(|p| matches!(p.0, El::Text(_))).map(|p| (p.0.clone(), p.1)).collect();
    let Some(text_box) = texts.iter().map(|t| t.1).reduce(|a, b| a.union(b)) else {
        return Err("this style has no writing to move".into());
    };
    // boxes, bars and lines round the writing go with it (full-width bars stay)
    let mut group: Vec<(El, egui::Rect)> = texts.clone();
    for p in shots.pieces.iter().filter(|p| matches!(p.0, El::Shape(_))) {
        let r = p.1;
        if r.width() < 0.8 && r.intersects(text_box.expand(0.02)) {
            group.push((p.0.clone(), r));
        }
    }
    let g = group.iter().map(|p| p.1).reduce(|a, b| a.union(b)).unwrap_or(text_box);
    let (dx, dy) = match side {
        "left" => (0.06 - g.left(), 0.0),
        "right" => (0.94 - g.right(), 0.0),
        "top" => (0.5 - g.center().x, 0.08 - g.top()),
        _ => (0.5 - g.center().x, 0.92 - g.bottom()),
    };
    let key = |el: &El, what: &str| match el {
        El::Text(k) => format!("ftc_{k}_{what}"),
        El::Shape(n) => format!("ftc_shape{n}_{what}"),
    };
    // a title split into lines moves as the whole title
    let has_lines = group.iter().any(|p| matches!(&p.0, El::Text(k) if k.starts_with("line")));
    for (el, _) in &group {
        if has_lines && matches!(el, El::Text(k) if k == "title") {
            continue;
        }
        let el = match el {
            El::Text(k) if k.starts_with("line") => El::Text("title".into()),
            other => other.clone(),
        };
        base.values.insert(key(&el, "x"), format!("{}", (dx * 3200.0).round() as i64));
        base.values.insert(key(&el, "y"), format!("{}", (dy * 1800.0).round() as i64));
        if matches!(el, El::Shape(_)) {
            base.values.insert(key(&el, "link"), "none".into());
        }
    }
    base.values.insert("ftc_position".into(), side.into());
    if pipeline::style(style).map(|st| st.has_field("fade_side")).unwrap_or(false) {
        base.values.insert("fade_side".into(), side.into());
    }
    Ok(base)
}
