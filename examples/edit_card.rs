//! Draws one style with style-editor settings, to check them.
//! usage: edit_card <style> <assets> <source> <logo> <out> [key=value …]
use ftc::cards::{make, Env};
use ftc::magick::Magick;
use ftc::pipeline::*;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let style_id = a[0].clone();
    let assets = PathBuf::from(&a[1]);
    let mut opts = CardOptions::default();
    for kv in &a[5..] {
        if let Some((k, v)) = kv.split_once('=') {
            match k {
                "font_case" => opts.font_case = v.into(),
                "hide_index" => {
                    opts.hide_episode_text = true;
                    opts.hide_season_text = true;
                }
                _ => {
                    opts.values.insert(k.into(), v.into());
                }
            }
        }
    }
    let env = Env { assets: assets.clone(), card_dimensions: "1280x720".into(), quality: 95, temp_dir: std::env::temp_dir() };
    let info = EpisodeInfo {
        series_name: "The Ramparts of Ice".into(),
        season_number: 1,
        episode_number: 4,
        title: std::env::var("FTC_TITLE").unwrap_or("Impenetrable".into()),
        season_episode_max: 14,
        watched: true,
        ..Default::default()
    };
    let req = CardRequest {
        style: style(&style_id).unwrap(),
        info: &info,
        options: &opts,
        source_file: PathBuf::from(&a[2]),
        card_file: PathBuf::from(&a[4]),
        logo_file: Some(PathBuf::from(&a[3])),
        blur: false,
        grayscale: false,
    };
    let args = build_args(&req, &assets);
    let mut m = Magick::new(None);
    let (moves, shapes) = edits(&opts, &args);
    if std::env::var_os("FTC_SHOW_MOVES").is_some() { eprintln!("{:#?}", moves); }
    m.moves = moves;
    m.shapes = shapes;
    let _ = std::fs::remove_file(&a[4]);
    let r = make(&style_id, &args, &env).and_then(|c| c.create(&mut m));
    println!("{:?} shapes drawn: {}", r.err(), m.drawn);
}
