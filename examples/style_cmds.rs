//! Runs every style once and prints each style's ImageMagick commands as JSON
//! (for repeating them on another machine).
//! usage: style_cmds <assets> <source> <logo> <out folder> <temp folder>
use ftc::cards::{make, Env};
use ftc::magick::Magick;
use ftc::pipeline::*;
use std::path::PathBuf;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let assets = PathBuf::from(&a[0]);
    let out = PathBuf::from(&a[3]);
    let tmp = PathBuf::from(&a[4]);
    std::fs::create_dir_all(&out).unwrap();
    std::fs::create_dir_all(&tmp).unwrap();
    let env = Env { assets: assets.clone(), card_dimensions: "1920x1080".into(), quality: 95, temp_dir: tmp.clone() };
    let info = EpisodeInfo { series_name: "The Ramparts of Ice".into(), year: Some(2024), season_number: 1, episode_number: 4, title: "Impenetrable".into(), season_episode_max: 14, watched: true, ..Default::default() };
    let mut all = serde_json::Map::new();
    for s in styles() {
        let card = out.join(format!("{}.jpg", s.identifier.replace(' ', "_")));
        let opts = CardOptions::default();
        let req = CardRequest { style: s, info: &info, options: &opts, source_file: PathBuf::from(&a[1]), card_file: card.clone(), logo_file: Some(PathBuf::from(&a[2])), blur: false, grayscale: false };
        let args = build_args(&req, &assets);
        let mut m = Magick::new(None);
        m.workdir = Some(tmp.clone());
        let _ = make(&s.identifier, &args, &env).and_then(|c| c.create(&mut m));
        eprintln!("{:16} {}", s.identifier, card.exists());
        // each command as the app runs it: split into words, made fit for strict ImageMagick
        let cmds = m
            .history
            .iter()
            .map(|(c, _)| {
                let words = ftc::shlex::split(c).unwrap_or_default();
                serde_json::Value::Array(ftc::magick::for_strict_imagemagick(words).into_iter().map(serde_json::Value::String).collect())
            })
            .collect();
        all.insert(s.identifier.clone(), serde_json::Value::Array(cmds));
    }
    println!("{}", serde_json::to_string(&all).unwrap());
}
