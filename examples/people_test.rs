//! people_test PICTURE… : prints the people found and the clearest place (FTC_ASSETS = card-assets)
fn main() {
    for p in std::env::args().skip(1) {
        let t = std::time::Instant::now();
        let img = image::open(&p).expect("picture");
        let map = ftc::clearspot::BusyMap::of_image(&img);
        let best = ftc::clearspot::best(&map, 0.35, 0.25, "all");
        println!("{p}: {} people {:?} best {:?} in {}ms", map.people.len(), map.people, best, t.elapsed().as_millis());
    }
}
