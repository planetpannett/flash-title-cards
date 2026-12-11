//! Test harness: builds every case's card and records the ImageMagick commands, for comparing
//! with TitleCardMaker's (see tests/compare.py).
//! usage: cargo run --example harness -- <assets dir> <temp dir> <cases.json> <out.json>
use ftc::cards::{make, Args, Env};
use ftc::magick::Magick;
use serde_json::{json, Value};
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (assets, temp, cases_file, out_file) = (&a[0], &a[1], &a[2], &a[3]);
    let render = std::env::var("RENDER").as_deref() == Ok("1");
    let env = Env {
        assets: PathBuf::from(assets),
        card_dimensions: "1920x1080".into(),
        quality: 95,
        temp_dir: PathBuf::from(temp),
    };
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(cases_file).unwrap()).unwrap();
    let mut results = Vec::new();
    for case in cases {
        let mut m = Magick::new(None);
        m.filter = Some(Box::new(move |c: &str| {
            render
                || c.contains("-debug annotate")
                || c.contains("info:")
                || c.contains(" -identify")
                || c.contains("-format")
        }));
        let args = Args::new(case["kwargs"].as_object().cloned().unwrap_or_default());
        let error = match make(case["id"].as_str().unwrap(), &args, &env).and_then(|c| c.create(&mut m)) {
            Ok(()) => Value::Null,
            Err(e) => json!(e),
        };
        let commands: Vec<String> = m.history.iter().map(|(c, _)| c.replace(assets.as_str(), "<ASSETS>")).collect();
        results.push(json!({"name": case["name"], "error": error, "commands": commands}));
    }
    std::fs::write(out_file, serde_json::to_string_pretty(&results).unwrap()).unwrap();
    println!("{} cases", results.len());
}
