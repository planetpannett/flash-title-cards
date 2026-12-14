//! Draws cards with title fitting on and off: fit_test OUT_DIR "Title" style [style…]
//! (FTC_ASSETS must point at card-assets; uses `convert` from PATH)
use ftc::engine;
use ftc::pipeline::{CardOptions, EpisodeInfo};
use ftc::settings::Settings;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(&a[1]);
    let title = &a[2];
    let _ = std::fs::create_dir_all(&out);
    let src = std::env::var("FTC_SOURCE").map(PathBuf::from).unwrap_or_else(|_| ftc::paths::assets_dir().join("sample.jpg"));
    let info = EpisodeInfo { series_name: "Northern Lights".into(), season_number: 1, episode_number: 4, title: title.clone(), season_episode_max: 10, watched: true, ..Default::default() };
    for style in &a[3..] {
        for fit in [false, true] {
            let mut s = Settings::default();
            s.card_size = "1280x720".into();
            s.fit_text = fit;
            let f = out.join(format!("{}-{}.jpg", style.replace(' ', "_"), if fit { "fit" } else { "own" }));
            let t = std::time::Instant::now();
            let mut o = CardOptions::default();
            if let Ok(dx) = std::env::var("FTC_MOVE_X") {
                for k in ["ftc_title_x", "ftc_index_x"] {
                    o.values.insert(k.into(), dx.clone());
                }
            }
            let r = engine::render(&s, style, &o, &info, &src, None, &f, "normal");
            println!("{style:<16} fit={fit:<5} {:>6}ms {:?}", t.elapsed().as_millis(), r.err());
        }
    }
}
