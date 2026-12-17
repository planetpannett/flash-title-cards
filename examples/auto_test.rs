//! auto_test OUT STYLE PLACES PICTURE "Title" ["Title"…]: auto places each title and draws it
use ftc::library::{Episode, Series};
use ftc::pipeline::CardOptions;
use ftc::settings::Settings;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(&a[1]);
    let _ = std::fs::create_dir_all(&out);
    let mut s = Settings::default();
    s.card_size = std::env::var("FTC_SIZE").unwrap_or_else(|_| "1280x720".into());
    s.auto_spot = true;
    s.long_words_past_area = std::env::var("FTC_LONG").is_ok();
    s.auto_spot_places = a[3].clone();
    let pic = PathBuf::from(&a[4]);
    let mut series = Series { key: "1".into(), title: "A Will Eternal".into(), ..Default::default() };
    for (i, t) in a[5..].iter().enumerate() {
        let ep = Episode { key: format!("e{i}"), season: 1, episode: i as i64 + 1, title: t.clone(), ..Default::default() };
        series.episodes.push(ep.clone());
        let sp = ftc::engine::source_path(&series, &ep);
        let _ = std::fs::create_dir_all(sp.parent().unwrap());
        let _ = std::fs::copy(&pic, &sp);
        let mut o = CardOptions::default();
        if let Ok(v) = std::env::var("FTC_OPTS") {
            for kv in v.split(';').filter(|x| !x.is_empty()) {
                let (k, val) = kv.split_once('=').unwrap();
                o.values.insert(k.into(), val.into());
            }
        }
        let placed = ftc::ui::position::auto_place(&s, &a[2], &o, &series, &ep, false, &pic);
        let mut pos: Vec<_> = placed.values.iter().filter(|(k, _)| k.starts_with("ftc_")).collect();
        pos.sort();
        println!("{t}: {pos:?}");
        let info = ftc::engine::episode_info(&series, &ep);
        let f = out.join(format!("{i}.jpg"));
        if let Err(e) = ftc::engine::render(&s, &a[2], &placed, &info, &pic, None, &f, "normal") {
            println!("  render: {e}");
        }
    }
}
