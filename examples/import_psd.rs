//! Try the PSD import: import_psd <file.psd> <assets> <source.jpg> <out.jpg>
use ftc::cards::{make, Env};
use ftc::magick::Magick;
use ftc::paths::for_magick;
use ftc::pipeline::*;
use ftc::psd_import::{self, Choices, Role};
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let imp = psd_import::read(std::path::Path::new(&a[0])).expect("read");
    println!("{} × {} · fonts {:?}", imp.width, imp.height, imp.fonts);
    for l in &imp.layers {
        println!("{:<28} {:?} {:?} {}", l.name, l.role, l.rect.map(|v| v.round()), l.colour);
    }
    let title = imp.layers.iter().find(|l| l.role == Role::Title).map(|l| l.colour.clone()).unwrap_or("#FFFFFF".into());
    let index = imp.layers.iter().find(|l| l.role == Role::Index).map(|l| l.colour.clone()).unwrap_or("#FFFFFF".into());
    let d = psd_import::design(&imp, &Choices { name: String::new(), title_font: None, title_colour: title, index_font: None, index_colour: index, index_upper: true });
    println!("{:#?}", d.options.values);
    let assets = for_magick(&PathBuf::from(&a[1]));
    let env = Env { assets, card_dimensions: "1600x900".into(), quality: 92, temp_dir: for_magick(&std::env::temp_dir()) };
    let info = EpisodeInfo { series_name: "Example".into(), season_number: 1, episode_number: 4, title: "The Long Road Home".into(), season_episode_max: 10, ..Default::default() };
    let style = style("imported psd").unwrap();
    let req = CardRequest {
        style,
        info: &info,
        options: &d.options,
        source_file: for_magick(&PathBuf::from(&a[2])),
        card_file: for_magick(&PathBuf::from(&a[3])),
        logo_file: None,
        blur: false,
        grayscale: false,
    };
    let args = build_args(&req, &env.assets);
    let card = make("imported psd", &args, &env).unwrap();
    let mut m = Magick::new(None);
    m.workdir = Some(std::env::temp_dir());
    card.create(&mut m).unwrap();
    println!("made {}", a[3]);
}
