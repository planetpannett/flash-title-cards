//! Makes one episode's card the way the app does, from the saved settings and library
//! (XDG_CONFIG_HOME / APPDATA as the app uses). usage: lib_card <series title> <SxxEyy> <out.jpg>
use ftc::library::Library;
use ftc::settings::Settings;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = Settings::load();
    let lib = Library::load();
    let series = lib.series.iter().find(|x| x.title == a[1]).expect("series");
    let (se, ep): (i64, i64) = (a[2][1..3].parse().unwrap(), a[2][4..6].parse().unwrap());
    let ep = series.episodes.iter().find(|e| e.season == se && e.episode == ep).expect("episode");
    let cfg = lib.config_for(&series.key);
    let (style, opts) = ftc::engine::options_for(&s, &cfg, &ep.key);
    eprintln!("style {style}: {:?}", opts.values);
    s.output_dir = std::path::Path::new(&a[3]).parent().unwrap().display().to_string();
    let src = ftc::engine::source_path(series, ep);
    let info = ftc::engine::episode_info(series, ep);
    let tp = std::time::Instant::now();
    let opts = ftc::ui::position::auto_place(&s, &style, &opts, series, ep, false, &src);
    eprintln!("clear spot {} ms", tp.elapsed().as_millis());
    let t0 = std::time::Instant::now();
    let r = ftc::engine::render(&s, &style, &opts, &info, &src, None, std::path::Path::new(&a[3]), "normal");
    eprintln!("{:?} total {} ms", r.map(|_| ()), t0.elapsed().as_millis());
}
