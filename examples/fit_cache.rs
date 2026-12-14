//! Measures every style for title fitting (with its own options), so the app comes with them
//! measured: fit_cache OUT.json (FTC_ASSETS must point at card-assets; uses `convert` from PATH)
fn main() {
    let out = std::env::args().nth(1).expect("OUT.json");
    let s = ftc::settings::Settings::default();
    for st in ftc::pipeline::styles().iter().filter(|s| !s.hidden) {
        let t = std::time::Instant::now();
        let c = ftc::fit::calibrate(&s, st, &ftc::pipeline::CardOptions::default());
        println!("{:<16} {:>6}ms {}", st.identifier, t.elapsed().as_millis(), if c.is_some() { "measured" } else { "sizes itself" });
    }
    std::fs::copy(ftc::paths::data_dir().join("fit-cache.json"), &out).expect("copy");
}
