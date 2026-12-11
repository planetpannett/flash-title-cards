//! Prints the ImageMagick commands for one card (for debugging on another machine).
//! usage: one_card <style> <assets> <source> <logo> <out>
use ftc::cards::{make, Env};
use ftc::magick::Magick;
use ftc::pipeline::*;
use std::path::PathBuf;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let assets = PathBuf::from(&a[1]);
    let env = Env { assets: assets.clone(), card_dimensions: "1920x1080".into(), quality: 95, temp_dir: std::env::temp_dir() };
    let info = EpisodeInfo { series_name: "The Ramparts of Ice".into(), year: Some(2024), season_number: 1, episode_number: 4, title: "Impenetrable".into(), season_episode_max: 14, watched: true, ..Default::default() };
    let s = style(&a[0]).unwrap();
    let opts = CardOptions::default();
    let req = CardRequest { style: s, info: &info, options: &opts, source_file: PathBuf::from(&a[2]), card_file: PathBuf::from(&a[4]), logo_file: Some(PathBuf::from(&a[3])), blur: false, grayscale: false };
    let args = build_args(&req, &assets);
    let mut m = Magick::new(None);
    let r = make(&a[0], &args, &env).and_then(|c| c.create(&mut m));
    eprintln!("{:?} exists={}", r, std::path::Path::new(&a[4]).exists());
    for (c, _) in &m.history { println!("{c}"); }
}
