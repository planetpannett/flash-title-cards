//! One file per card style.
use super::{Args, Card, Env};

pub mod anime;
pub mod flash;
pub mod flash2;
pub mod flash3;
pub mod flash4;
pub mod flash5;
pub mod psd;
pub mod anime_fade;
pub mod banner;
pub mod landscape;
pub mod calligraphy;
pub mod cascade;
pub mod comic_book;
pub mod cutout;
pub mod shape;
pub mod skeleton_crew;
pub mod logo;
pub mod marvel;
pub mod notification;
pub mod overline;
pub mod score;
pub mod tinted_frame;
pub mod tinted_glass;
pub mod dictionary;
pub mod divider;
pub mod fade;
pub mod music;
pub mod negative_space;
pub mod olivier;
pub mod formula_one;
pub mod frame;
pub mod roman_numeral;
pub mod graph;
pub mod inset;
pub mod white_border;
pub mod poster;
pub mod standard;
pub mod star_wars;
pub mod striped;
pub mod textless;

/// Card style identifiers, as TitleCardMaker names them (plus its alternate names).
pub fn make(identifier: &str, a: &Args, env: &Env) -> Result<Box<dyn Card>, String> {
    let id = identifier.to_lowercase();
    let c: Box<dyn Card> = match id.as_str() {
        "standard" | "generic" | "polymath" => Box::new(standard::Standard::new(a, env)),
        "textless" => Box::new(textless::Textless::new(a, env)),
        "poster" | "gundam" => Box::new(poster::Poster::new(a, env)),
        "star wars" => Box::new(star_wars::StarWars::new(a, env)),
        "fade" | "4x3" => Box::new(fade::Fade::new(a, env)),
        "white border" | "musikmann" => Box::new(white_border::WhiteBorder::new(a, env)),
        "frame" | "photo" => Box::new(frame::Frame::new(a, env)),
        "inset" => Box::new(inset::Inset::new(a, env)),
        "cutout" | "phendrena" => Box::new(cutout::Cutout::new(a, env)),
        "negative space" | "negative" => Box::new(negative_space::NegativeSpace::new(a, env)),
        "olivier" | "ishalioh" => Box::new(olivier::Olivier::new(a, env)),
        "divider" => Box::new(divider::Divider::new(a, env)),
        "tinted glass" | "sherlock" => Box::new(tinted_glass::TintedGlass::new(a, env)),
        "banner" => Box::new(banner::Banner::new(a, env)),
        "notification" => Box::new(notification::Notification::new(a, env)),
        "overline" => Box::new(overline::Overline::new(a, env)),
        "marvel" => Box::new(marvel::Marvel::new(a, env)),
        "score" => Box::new(score::Score::new(a, env)),
        "anime fade" => Box::new(anime_fade::AnimeFade::new(a, env)),
        "landscape" => Box::new(landscape::Landscape::new(a, env)),
        "anime" => Box::new(anime::Anime::new(a, env)),
        "logo" | "reality tv" => Box::new(logo::Logo::new(a, env)),
        "skeleton crew" => Box::new(skeleton_crew::SkeletonCrew::new(a, env)),
        "comic book" => Box::new(comic_book::ComicBook::new(a, env)),
        "formula 1" => Box::new(formula_one::FormulaOne::new(a, env)),
        "roman numeral" | "roman" => Box::new(roman_numeral::RomanNumeral::new(a, env)),
        "tinted frame" | "blurred border" => Box::new(tinted_frame::TintedFrame::new(a, env)),
        "calligraphy" => Box::new(calligraphy::Calligraphy::new(a, env)),
        "graph" => Box::new(graph::Graph::new(a, env)),
        "striped" | "polygon" => Box::new(striped::Striped::new(a, env)),
        "dictionary" => Box::new(dictionary::Dictionary::new(a, env)),
        "cascade" => Box::new(cascade::Cascade::new(a, env)),
        "shape" => Box::new(shape::Shape::new(a, env)),
        "music" | "spotify" => Box::new(music::Music::new(a, env)),
        // Flash Title Cards' own styles
        "cinema" => Box::new(flash::Cinema::new(a, env)),
        "split panel" => Box::new(flash::SplitPanel::new(a, env)),
        "glass pill" => Box::new(flash::GlassPill::new(a, env)),
        "neon" => Box::new(flash::Neon::new(a, env)),
        "vhs" => Box::new(flash::Vhs::new(a, env)),
        "big number" => Box::new(flash::BigNumber::new(a, env)),
        "corner title" => Box::new(flash::BigNumber::corner(a, env)),
        "logo magazine" => Box::new(flash::LogoMagazine::new(a, env)),
        "snapshot" => Box::new(flash::Snapshot::new(a, env)),
        "spelled out" => Box::new(flash2::SpelledOut::new(a, env)),
        "kicker" => Box::new(flash2::Kicker::new(a, env)),
        "wide spaced" => Box::new(flash2::WideSpaced::new(a, env)),
        "mixed serif" => Box::new(flash2::MixedSerif::new(a, env)),
        "typewriter" => Box::new(flash2::Typewriter::new(a, env)),
        "field report" => Box::new(flash2::FieldReport::new(a, env)),
        "framed strip" => Box::new(flash2::FramedStrip::new(a, env)),
        "speed italic" => Box::new(flash2::SpeedItalic::new(a, env)),
        "bracketed" => Box::new(flash2::Bracketed::new(a, env)),
        "highlighter" => Box::new(flash2::Highlighter::new(a, env)),
        "stacked" => Box::new(flash2::Stacked::new(a, env)),
        "distressed" => Box::new(flash2::Distressed::new(a, env)),
        "imported psd" => Box::new(psd::ImportedPsd::new(a, env)),
        "ember" => Box::new(flash3::Ember::new(a, env)),
        "spaced stack" => Box::new(flash3::SpacedStack::new(a, env)),
        "paper frame" => Box::new(flash3::PaperFrame::new(a, env)),
        "metallic" => Box::new(flash3::Metallic::new(a, env)),
        "accent word" => Box::new(flash3::AccentWord::new(a, env)),
        "sticker" => Box::new(flash3::Sticker::new(a, env)),
        "worn stamp" => Box::new(flash3::WornStamp::new(a, env)),
        "slab serif" => Box::new(flash3::SlabSerif::new(a, env)),
        "simple bold" => Box::new(flash3::SimpleBold::new(a, env)),
        "red grit" => Box::new(flash4::RedGrit::new(a, env)),
        "symbol tag" => Box::new(flash4::SymbolTag::new(a, env)),
        "soft lowercase" => Box::new(flash4::SoftLowercase::new(a, env)),
        "sticker cut" => Box::new(flash5::StickerCut::new(a, env)),
        "film still" => Box::new(flash5::FilmStill::new(a, env)),
        "bold fade" => Box::new(flash5::BoldFade::new(a, env)),
        "circle window" => Box::new(flash3::CircleWindow::new(a, env)),
        "lowercase hand" => Box::new(flash3::LowercaseHand::new(a, env)),
        other => return Err(format!("unknown card style \"{other}\"")),
    };
    Ok(c)
}
