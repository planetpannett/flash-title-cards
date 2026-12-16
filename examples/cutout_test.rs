//! cutout_test OUT_DIR PICTURE…: times the cut-out and saves each mask
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = std::path::PathBuf::from(&a[1]);
    let _ = std::fs::create_dir_all(&out);
    for (i, p) in a[2..].iter().enumerate() {
        let img = image::open(p).unwrap();
        let t = std::time::Instant::now();
        let kind = if std::env::var("FTC_KIND").as_deref() == Ok("anime") { ftc::cutout::Kind::Anime } else { ftc::cutout::Kind::People };
        match ftc::cutout::raw_mask(&img, kind) {
            Ok(m) => {
                println!("{p}: {:.2}s", t.elapsed().as_secs_f32());
                m.save(out.join(format!("{i}.png"))).unwrap();
                match ftc::cutout::keep_parts(&m, false) {
                    Some((k, b)) => {
                        k.save(out.join(format!("{i}-main.png"))).unwrap();
                        println!("  kept {} piece(s): {b:?}", b.len());
                    }
                    None => println!("  nobody found"),
                }
            }
            Err(e) => println!("{p}: {e}"),
        }
    }
}
