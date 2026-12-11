//! Smoke test: renders one card of every style from one source picture and logo.
//! usage: render_all <assets folder> <source.jpg> <logo.png> <out folder>
//! FTC_MAGICK=path\to\magick.exe uses that ImageMagick (otherwise plain `convert` from PATH).
//! Exits with 1 if any style didn't make its card.
use ftc::cards::{make, Env};
use ftc::magick::Magick;
use ftc::paths::for_magick;
use ftc::pipeline::*;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        eprintln!("usage: render_all <assets folder> <source.jpg> <logo.png> <out folder>");
        std::process::exit(2);
    }
    let assets = for_magick(&PathBuf::from(&a[0]));
    let out = PathBuf::from(&a[3]);
    std::fs::create_dir_all(&out).unwrap();
    let magick = std::env::var_os("FTC_MAGICK").map(PathBuf::from);
    let env = Env {
        assets: assets.clone(),
        card_dimensions: "1600x900".into(),
        quality: 92,
        temp_dir: for_magick(&std::env::temp_dir()),
    };
    let info = EpisodeInfo {
        series_name: "Example Series".into(),
        year: Some(2024),
        season_number: 2,
        episode_number: 7,
        title: "The Long Road Home: Part One".into(),
        season_episode_max: 10,
        ..Default::default()
    };
    let mut failed = 0;
    for s in styles() {
        let card = out.join(format!("{}.jpg", s.identifier.replace(' ', "_")));
        let _ = std::fs::remove_file(&card);
        let opts = CardOptions::default();
        let req = CardRequest {
            style: s,
            info: &info,
            options: &opts,
            source_file: for_magick(&PathBuf::from(&a[1])),
            card_file: for_magick(&card),
            logo_file: Some(for_magick(&PathBuf::from(&a[2]))),
            blur: false,
            grayscale: false,
        };
        let args = build_args(&req, &assets);
        let mut m = Magick::new(magick.clone());
        m.workdir = Some(std::env::temp_dir());
        let t = std::time::Instant::now();
        let r = make(&s.identifier, &args, &env).and_then(|c| c.create(&mut m));
        let ok = card.exists();
        if !ok {
            failed += 1;
        }
        let err = m
            .history
            .last()
            .map(|(_, e)| e.lines().filter(|l| !l.contains("Warning") && !l.contains("deprecated")).take(2).collect::<Vec<_>>().join(" | "))
            .unwrap_or_default();
        println!("{:16} {:5} {:>5}ms {:?} {}", s.identifier, ok, t.elapsed().as_millis(), r.err(), if ok { String::new() } else { err });
    }
    if failed > 0 {
        eprintln!("{failed} styles didn't make a card");
        std::process::exit(1);
    }
}
