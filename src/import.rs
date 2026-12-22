//! Import cards: a folder or .zip of ready-made title cards, each matched to its episode by its
//! name (S01E02, s1e2, 1x02, "Season 1 / Episode 2", or "Episode 02" in a "Season 01" folder).
use crate::engine;
use crate::library::{CardRecord, Library, Series};
use crate::settings::Settings;
use std::path::{Path, PathBuf};

/// Where a picture comes from: a file, or a file inside a .zip
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    File(PathBuf),
    Zip(PathBuf, String),
}

#[derive(Clone, Debug)]
pub struct Found {
    /// its name as shown ("Season 01/Episode 05.jpg")
    pub name: String,
    pub source: Source,
    /// (season, episode) read from the name, if it could be
    pub number: Option<(i64, Option<i64>)>,
}

fn is_picture(name: &str) -> bool {
    let n = name.to_lowercase();
    [".jpg", ".jpeg", ".png", ".webp"].iter().any(|e| n.ends_with(e))
}

/// Season and episode from a path: (season if it says, episode)
pub fn read_numbers(path: &str) -> Option<(Option<i64>, i64)> {
    let re = |p: &str| regex::Regex::new(p).unwrap();
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let num = |c: &regex::Captures, i: usize| c.get(i).and_then(|m| m.as_str().parse::<i64>().ok());
    // S01E02 (also S01.E02, S01 - E02)
    if let Some(c) = re(r"(?i)\bs(\d{1,3})[ ._-]*e(\d{1,4})").captures(file) {
        return Some((num(&c, 1), num(&c, 2)?));
    }
    // 1x02
    if let Some(c) = re(r"(?i)\b(\d{1,2})x(\d{1,4})\b").captures(file) {
        return Some((num(&c, 1), num(&c, 2)?));
    }
    // Season 1 Episode 2 (in the name, or Season in the folder)
    if let Some(c) = re(r"(?i)season[ ._-]*(\d{1,3}).*?episode[ ._-]*(\d{1,4})").captures(path) {
        return Some((num(&c, 1), num(&c, 2)?));
    }
    let folder_season = re(r"(?i)(?:season[ ._-]*|\bs)(\d{1,3})[\\/][^\\/]*$").captures(path).and_then(|c| num(&c, 1));
    // Episode 02 / E02 / Ep 2
    if let Some(c) = re(r"(?i)\b(?:episode|ep|e)[ ._-]*(\d{1,4})\b").captures(file) {
        return Some((folder_season, num(&c, 1)?));
    }
    // a bare number ("05.jpg") in a season folder
    if folder_season.is_some() {
        if let Some(c) = re(r"^(\d{1,4})\b").captures(file) {
            return Some((folder_season, num(&c, 1)?));
        }
    }
    None
}

/// The pictures in a folder (and the folders in it) or a .zip
pub fn scan(path: &Path) -> Result<Vec<Found>, String> {
    let mut out = Vec::new();
    let is_zip = path.extension().map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false);
    if is_zip {
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut z = zip::ZipArchive::new(f).map_err(|e| format!("couldn't read the .zip ({e})"))?;
        for i in 0..z.len() {
            let Ok(entry) = z.by_index(i) else { continue };
            let Ok(name) = entry.name().map(|n| n.to_string()) else { continue };
            if entry.is_dir() || !is_picture(&name) || name.contains("__MACOSX") {
                continue;
            }
            let number = read_numbers(&name).map(|(s, e)| (e, s)).map(|(e, s)| (s.unwrap_or(-1), Some(e)));
            out.push(Found { name: name.clone(), source: Source::Zip(path.to_path_buf(), name), number });
        }
    } else if path.is_dir() {
        fn walk(dir: &Path, base: &Path, depth: usize, out: &mut Vec<Found>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
            entries.sort();
            for p in entries {
                if p.is_dir() && depth < 3 {
                    walk(&p, base, depth + 1, out);
                } else if p.is_file() && is_picture(&p.display().to_string()) {
                    let name = p.strip_prefix(base).unwrap_or(&p).display().to_string().replace('\\', "/");
                    let number = read_numbers(&name).map(|(s, e)| (s.unwrap_or(-1), Some(e)));
                    out.push(Found { name, source: Source::File(p.clone()), number });
                }
            }
        }
        walk(path, path, 0, &mut out);
    } else if path.is_file() && is_picture(&path.display().to_string()) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let number = read_numbers(&name).map(|(s, e)| (s.unwrap_or(-1), Some(e)));
        out.push(Found { name, source: Source::File(path.to_path_buf()), number });
    }
    out.sort_by(|a, b| a.number.cmp(&b.number).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// The episode a picture goes to (season −1 = the default season)
pub fn episode_for(series: &Series, f: &Found, default_season: i64) -> Option<String> {
    let (s, e) = f.number?;
    let e = e?;
    let season = if s < 0 { default_season } else { s };
    series.episodes.iter().find(|x| x.season == season && x.episode == e).map(|x| x.key.clone())
}

fn read_bytes(src: &Source) -> Result<Vec<u8>, String> {
    match src {
        Source::File(p) => std::fs::read(p).map_err(|e| e.to_string()),
        Source::Zip(z, name) => {
            let f = std::fs::File::open(z).map_err(|e| e.to_string())?;
            let mut a = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
            let mut entry = a.by_name(name).map_err(|e| e.to_string())?;
            let mut v = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut v).map_err(|e| e.to_string())?;
            Ok(v)
        }
    }
}

/// Bring one picture in as an episode's card: saved where the card goes (in the card format and
/// size), recorded as imported. Returns the card file.
pub fn import_one(s: &Settings, series: &Series, ep_key: &str, src: &Source, keep: bool) -> Result<PathBuf, String> {
    let ep = series.episodes.iter().find(|e| e.key == ep_key).ok_or("episode not found")?;
    let bytes = read_bytes(src)?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("not a picture ({e})"))?;
    let (w, h) = s.card_size.split_once('x').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))).unwrap_or((1920, 1080));
    let img = img.resize_to_fill(w, h, image::imageops::FilterType::Lanczos3);
    let card = engine::card_path(s, series, ep);
    if let Some(d) = card.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    match s.card_format.as_str() {
        "png" => img.save_with_format(&card, image::ImageFormat::Png).map_err(|e| e.to_string())?,
        "webp" => img.save_with_format(&card, image::ImageFormat::WebP).map_err(|e| e.to_string())?,
        _ => {
            let mut out = std::fs::File::create(&card).map_err(|e| e.to_string())?;
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, s.quality.clamp(1, 100) as u8);
            img.to_rgb8().write_with_encoder(enc).map_err(|e| e.to_string())?;
        }
    }
    let lib = Library::load();
    let cfg = lib.config_for(&series.key);
    let (style, opts) = engine::options_for(s, &cfg, ep_key);
    let rec = CardRecord {
        file: card.display().to_string(),
        made: chrono::Local::now().timestamp(),
        uploaded: false,
        fingerprint: engine::fingerprint(s, &style, &opts, ep),
        look: engine::look_for(s, ep),
        source: String::new(),
        imported: true,
        keep,
    };
    Library::update(|l| {
        l.cards.insert(ep_key.to_string(), rec);
    })?;
    Ok(card)
}

/// Bring one picture in as an episode's picture, for its card to be drawn on (kept like a
/// picture from Plex, so later cards use it too). The card is made after.
pub fn import_picture(series: &Series, ep_key: &str, src: &Source) -> Result<PathBuf, String> {
    let ep = series.episodes.iter().find(|e| e.key == ep_key).ok_or("episode not found")?;
    let bytes = read_bytes(src)?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("not a picture ({e})"))?;
    let path = engine::source_path(series, ep);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut out = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
    img.to_rgb8().write_with_encoder(enc).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::read_numbers;
    #[test]
    fn names() {
        assert_eq!(read_numbers("Northern Lights - S01E02.jpg"), Some((Some(1), 2)));
        assert_eq!(read_numbers("northern.lights.s1e3.png"), Some((Some(1), 3)));
        assert_eq!(read_numbers("NL 1x04 card.jpg"), Some((Some(1), 4)));
        assert_eq!(read_numbers("Season 01/Episode 05.jpg"), Some((Some(1), 5)));
        assert_eq!(read_numbers("Season 2/07.jpg"), Some((Some(2), 7)));
        assert_eq!(read_numbers("Show Season 3 Episode 12.webp"), Some((Some(3), 12)));
        assert_eq!(read_numbers("Episode 9.jpg"), Some((None, 9)));
        assert_eq!(read_numbers("poster.jpg"), None);
    }
}
