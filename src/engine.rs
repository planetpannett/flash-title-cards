//! Does the work: refreshes the library from Plex, gets source images, makes cards with
//! ImageMagick and uploads them. Runs on background threads; progress goes to a shared
//! Progress (and status.json, so the window can show work the tray part is doing).
use crate::cards;
use crate::clients::plex::Plex;
use crate::clients::sonarr::Sonarr;
use crate::clients::tmdb::Tmdb;
use crate::library::{OldCard, now, CardRecord, Episode, Library, Series, SeriesConfig};
use crate::magick::Magick;
use crate::pipeline::{self, CardOptions, CardRequest, EpisodeInfo};
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub running: bool,
    pub label: String,
    pub done: usize,
    pub total: usize,
    pub made: usize,
    pub uploaded: usize,
    pub failed: usize,
    pub log: VecDeque<String>,
    /// changes whenever something finishes, so the window knows to reload
    pub generation: u64,
    pub pid: u32,
}

pub type Shared = Arc<Mutex<Progress>>;

pub fn status_file() -> PathBuf {
    crate::paths::data_dir().join("status.json")
}

impl Progress {
    pub fn read_file() -> Option<Progress> {
        std::fs::read_to_string(status_file()).ok().and_then(|s| serde_json::from_str(&s).ok())
    }
}

fn update(p: &Shared, f: impl FnOnce(&mut Progress)) {
    if let Ok(mut g) = p.lock() {
        f(&mut g);
        g.pid = std::process::id();
        if let Ok(json) = serde_json::to_string(&*g) {
            let _ = std::fs::write(status_file(), json);
        }
    }
}

pub fn log(p: &Shared, line: String) {
    update(p, |g| {
        let stamp = chrono::Local::now().format("%H:%M").to_string();
        g.log.push_front(format!("{stamp}  {line}"));
        g.log.truncate(200);
    });
}

/// Only one batch of work at a time, across the window and the tray part.
pub fn busy_elsewhere() -> bool {
    match Progress::read_file() {
        Some(p) if p.running && p.pid != std::process::id() => crate::win::process_alive(p.pid),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Library refresh

pub fn refresh_library(s: &Settings, p: &Shared) -> Result<Library, String> {
    let plex = Plex::new(&s.plex_url, &s.plex_token);
    update(p, |g| g.label = "Reading your Plex libraries".into());
    let sections = plex.tv_sections()?;
    let wanted: Vec<_> = sections
        .into_iter()
        .filter(|sec| s.libraries.is_empty() || s.libraries.iter().any(|l| l == &sec.title))
        .collect();
    let mut shows = Vec::new();
    for sec in &wanted {
        shows.extend(plex.shows(sec)?);
    }
    // Sonarr: only monitored series (matched by TVDB id, then by title)
    if s.sonarr_monitored_only && !s.sonarr_url.trim().is_empty() {
        let sonarr = Sonarr::new(&s.sonarr_url, &s.sonarr_key).series()?;
        shows.retain(|show| {
            sonarr.iter().any(|ss| {
                ss.monitored
                    && ((show.tvdb_id.is_some() && ss.tvdb_id == show.tvdb_id)
                        || ss.title.eq_ignore_ascii_case(&show.title))
            })
        });
    }
    update(p, |g| {
        g.total = shows.len();
        g.done = 0;
    });
    for show in shows.iter_mut() {
        update(p, |g| g.label = format!("Reading {}", show.title));
        match plex.episodes(&show.key) {
            Ok(eps) => show.episodes = eps,
            Err(e) => log(p, format!("{}: {e}", show.title)),
        }
        update(p, |g| g.done += 1);
    }
    shows.sort_by_key(|a| a.title.to_lowercase());
    let lib = Library::update(|lib| {
        lib.series = shows;
        lib.refreshed = now();
    })?;
    match adopt_found_cards(s) {
        Ok(0) => Ok(lib),
        Ok(n) => {
            log(p, format!("Found {n} cards already in the cards folder"));
            Ok(Library::load())
        }
        Err(_) => Ok(lib),
    }
}

/// Ask Plex for just one series again: new episodes and changed titles (a card whose title
/// changed shows as out of date). Returns (episodes before, episodes now, titles changed).
pub fn refresh_series(s: &Settings, series_key: &str) -> Result<(usize, usize, usize), String> {
    let plex = Plex::new(&s.plex_url, &s.plex_token);
    let eps = plex.episodes(series_key)?;
    let mut counts = (0, eps.len(), 0);
    Library::update(|lib| {
        if let Some(sr) = lib.series.iter_mut().find(|x| x.key == series_key) {
            counts.0 = sr.episodes.len();
            counts.2 = eps
                .iter()
                .filter(|e| sr.episodes.iter().any(|o| o.key == e.key && o.title != e.title))
                .count();
            sr.episodes = eps.clone();
        }
    })?;
    Ok(counts)
}

/// Cards in the cards folder that the library has no record of (made before its records were
/// lost, or by another copy of the app) are taken back in, as made with the series' current
/// style. Returns how many were found.
pub fn adopt_found_cards(s: &Settings) -> Result<usize, String> {
    let lib = Library::load();
    let mut found = Vec::new();
    for series in &lib.series {
        let cfg = lib.config_for(&series.key);
        for ep in &series.episodes {
            let (style, opts) = options_for(s, &cfg, &ep.key);
            if lib.cards.contains_key(&ep.key) {
                continue;
            }
            let card = card_path(s, series, ep);
            let Ok(meta) = std::fs::metadata(&card) else { continue };
            let made = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or_else(now);
            found.push((
                ep.key.clone(),
                CardRecord {
                    file: card.display().to_string(),
                    made,
                    uploaded: false,
                    fingerprint: fingerprint(s, &style, &opts, ep),
                    look: look_for(s, ep),
                    source: source_path(series, ep).display().to_string(),
                    ..Default::default()
                },
            ));
        }
    }
    if found.is_empty() {
        return Ok(0);
    }
    let n = found.len();
    Library::update(|l| {
        for (k, r) in found {
            l.cards.entry(k).or_insert(r);
        }
    })?;
    Ok(n)
}

// ---------------------------------------------------------------------------
// One card

pub fn style_and_options(s: &Settings, cfg: &SeriesConfig) -> (String, CardOptions) {
    let style = cfg.style.clone().filter(|x| pipeline::style(x).is_some()).unwrap_or_else(|| s.default_style.clone());
    // Snapshot was taken out: its series use Corner Title
    if style == "snapshot" {
        return ("corner title".into(), s.options_for_style("corner title"));
    }
    let opts = cfg.options.clone().unwrap_or_else(|| s.options_for_style(&style));
    (style, opts)
}

/// Give every series that has cards (or a remembered style) but no design of its own the
/// design it's made with now, so later cards match it whatever Card styles is changed to
pub fn keep_series_designs(s: &Settings) -> Result<Library, String> {
    let lib = Library::load();
    let todo: Vec<String> = lib.series.iter().filter(|se| started(&lib, se) && lib.config_for(&se.key).options.is_none()).map(|se| se.key.clone()).collect();
    if todo.is_empty() {
        return Ok(lib);
    }
    Library::update(|l| {
        for k in &todo {
            let cfg = l.config_for(k);
            let (style, opts) = style_and_options(s, &cfg);
            let c = l.config.entry(k.clone()).or_default();
            c.style.get_or_insert(style);
            c.options = Some(opts);
        }
    })
}

/// A style's saved settings changed from `old` to `new`: carry each change into a series'
/// own copy of them, unless that series had its own value for it (one that differed from
/// `old`), which it keeps
pub fn carry_style_change(old: &CardOptions, new: &CardOptions, series: &CardOptions) -> CardOptions {
    let mut out = series.clone();
    let keys: std::collections::BTreeSet<&String> = old.values.keys().chain(new.values.keys()).collect();
    for k in keys {
        let (o, n) = (old.values.get(k), new.values.get(k));
        if o != n && series.values.get(k) == o {
            match n {
                Some(v) => {
                    out.values.insert(k.clone(), v.clone());
                }
                None => {
                    out.values.remove(k);
                }
            }
        }
    }
    macro_rules! carry {
        ($($f:ident),*) => {$(
            if old.$f != new.$f && series.$f == old.$f {
                out.$f = new.$f.clone();
            }
        )*};
    }
    carry!(font_file, hide_season_text, hide_episode_text, season_text_format, episode_text_format, font_case);
    out
}

/// Snapshot was taken out of the styles: series that used it (and the default, if it was)
/// move to Corner Title. Returns the names of the series moved.
pub fn retire_snapshot(s: &mut Settings) -> Vec<String> {
    let lib = Library::load();
    let moved: Vec<String> = lib
        .series
        .iter()
        .filter(|sr| lib.config.get(&sr.key).and_then(|c| c.style.as_deref()) == Some("snapshot"))
        .map(|sr| sr.title.clone())
        .collect();
    if !moved.is_empty() {
        let _ = Library::update(|l| {
            for c in l.config.values_mut() {
                if c.style.as_deref() == Some("snapshot") {
                    c.style = Some("corner title".into());
                    c.options = None;
                }
            }
        });
    }
    if s.default_style == "snapshot" {
        s.default_style = "corner title".into();
        let _ = s.save();
    }
    moved
}

/// The style and options for one episode: the series' own, with anything set for just that
/// episode (Redo on another side) on top
pub fn options_for(s: &Settings, cfg: &SeriesConfig, ep_key: &str) -> (String, CardOptions) {
    let (mut style, mut opts) = style_and_options(s, cfg);
    if let Some(extra) = cfg.episode_options.get(ep_key) {
        // an episode given a style of its own (ticked and given a style or a saved design):
        // that style's options (or the design's, kept with it) instead of the series'
        if let Some(own) = extra.values.get("ftc_style").filter(|st| pipeline::style(st).is_some()) {
            style = own.clone();
            opts = if extra.values.contains_key("ftc_design") { CardOptions { values: Default::default(), ..extra.clone() } } else { s.options_for_style(own) };
        }
        for (k, v) in &extra.values {
            if k != "ftc_style" && k != "ftc_design" {
                opts.values.insert(k.clone(), v.clone());
            }
        }
    }
    // the series' title size, when it's the same on every episode
    if let Some(l) = cfg.size_lock.as_ref().filter(|l| !l.trim().is_empty()) {
        opts.values.insert("ftc_size_lock".into(), l.clone());
    }
    (style, opts)
}

/// The title size a series uses on every episode (a share of each card's own full size), and
/// which episode set it: for "match", the size the episode that needs the smallest has; for a
/// percentage, that. Worked out from the titles alone (no cards drawn), and kept for a minute.
pub fn series_title_size(s: &Settings, style_id: &str, opts: &CardOptions, series_key: &str) -> Option<(f64, String)> {
    let lock = opts.values.get("ftc_size_lock").map(|v| v.trim().to_string()).filter(|v| !v.is_empty())?;
    if lock != "match" {
        let pct: f64 = lock.trim_end_matches('%').parse().ok()?;
        return Some(((pct / 100.0).clamp(0.3, 1.5), String::new()));
    }
    use std::sync::{Mutex, OnceLock};
    static KEPT: OnceLock<Mutex<std::collections::HashMap<String, (std::time::Instant, f64, String)>>> = OnceLock::new();
    let mut probe = opts.clone();
    probe.values.remove("ftc_size_lock");
    probe.values.remove("ftc_own_layout");
    let tag = format!("{series_key}|{style_id}|{}|{}|{}", serde_json::to_string(&probe).unwrap_or_default(), s.text_area, s.long_words_past_area);
    let kept = KEPT.get_or_init(Default::default);
    if let Some((at, v, who)) = kept.lock().ok()?.get(&tag).cloned() {
        if at.elapsed().as_secs() < 60 {
            return Some((v, who));
        }
    }
    let style = pipeline::style(style_id)?;
    let lib = Library::load();
    let series = lib.find(series_key)?;
    let mut best = (1.0f64, String::new());
    for ep in series.episodes.iter().filter(|e| e.season > 0 && !e.title.trim().is_empty()) {
        let info = episode_info(series, ep);
        let f = crate::fit::decide(s, style, &probe, &info, "").map(|f| f.scale).unwrap_or(1.0);
        if f < best.0 - 1e-6 {
            best = (f, format!("S{:02}E{:02} \"{}\"", ep.season, ep.episode, ep.title));
        }
    }
    if let Ok(mut k) = kept.lock() {
        k.insert(tag, (std::time::Instant::now(), best.0, best.1.clone()));
    }
    Some(best)
}

fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

pub fn fingerprint(s: &Settings, style: &str, opts: &CardOptions, ep: &Episode) -> String {
    let o = serde_json::to_string(opts).unwrap_or_default();
    // finding a clear spot changes cards (switching it on marks them to make again)
    let auto = if crate::ui::position::auto_on(s, style, opts) {
        let so = s.options_for_style(style);
        let places = so.values.get("ftc_auto_places").or_else(|| opts.values.get("ftc_auto_places")).unwrap_or(&s.auto_spot_places).clone();
        format!("|auto:{places}:{}:people", s.auto_spot_fade)
    } else {
        String::new()
    };
    fnv(&format!("{style}|{o}|{}|{}|{}|{}|{}{auto}", s.card_size, s.card_format, s.quality, ep.title, CARD_ENGINE))
}

/// Changes only when cards would come out differently, so updating the app doesn't remake
/// every card (1.1.0 draws the same cards as 1.0.0)
const CARD_ENGINE: &str = "1.0.0";

pub fn look_for(s: &Settings, ep: &Episode) -> String {
    if ep.watched || s.unwatched_style == "normal" {
        "normal".into()
    } else {
        s.unwatched_style.clone()
    }
}

pub fn card_path(s: &Settings, series: &Series, ep: &Episode) -> PathBuf {
    let name = crate::paths::safe_name(&series.full_name());
    let season = if ep.season == 0 { "Specials".to_string() } else { format!("Season {}", ep.season) };
    let ext = match s.card_format.as_str() {
        "png" => "png",
        "webp" => "webp",
        _ => "jpg",
    };
    PathBuf::from(&s.output_dir).join(&name).join(season).join(format!("{name} - S{:02}E{:02}.{ext}", ep.season, ep.episode))
}

pub fn source_path(series: &Series, ep: &Episode) -> PathBuf {
    crate::paths::sources_dir().join(&series.key).join(format!("s{}e{}.jpg", ep.season, ep.episode))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// The episode's source picture, downloaded once and kept (so later cards still use the
/// original frame, not a card already uploaded to Plex).
pub fn ensure_source(s: &Settings, series: &Series, ep: &Episode, uploaded_before: bool) -> Result<PathBuf, String> {
    let path = source_path(series, ep);
    if path.exists() {
        return Ok(path);
    }
    let plex = Plex::new(&s.plex_url, &s.plex_token);
    // Plex's own frame from the episode, never a picture someone uploaded (that would be an
    // older title card, and the new card would be drawn on top of it). The episode's current
    // picture is only used when it has none and nothing was ever uploaded to it.
    let from_plex = || -> Result<Option<Vec<u8>>, String> {
        match plex.original_frame(&ep.key) {
            Ok(Some(b)) => Ok(Some(b)),
            _ if !uploaded_before && !ep.thumb.is_empty() && !plex.has_uploaded_picture(&ep.key) => plex.image(&ep.thumb).map(Some),
            _ => Ok(None),
        }
    };
    let from_tmdb = || -> Result<Option<Vec<u8>>, String> {
        if s.tmdb_key.trim().is_empty() {
            return Ok(None);
        }
        let tmdb = Tmdb::new(&s.tmdb_key);
        let id = match series.tmdb_id {
            Some(id) => Some(id),
            None => tmdb.find_show(&series.title, series.year)?,
        };
        match id {
            Some(id) => tmdb.episode_still(id, ep.season, ep.episode),
            None => Ok(None),
        }
    };
    let (first, second): (&dyn Fn() -> Result<Option<Vec<u8>>, String>, &dyn Fn() -> Result<Option<Vec<u8>>, String>) =
        if s.source_priority == "tmdb" { (&from_tmdb, &from_plex) } else { (&from_plex, &from_tmdb) };
    let bytes = match first() {
        Ok(Some(b)) => b,
        _ => second()?.ok_or("no picture for this episode on Plex or TMDB")?,
    };
    if image::guess_format(&bytes).is_err() {
        return Err("the downloaded picture isn't an image".into());
    }
    write_atomic(&path, &bytes)?;
    Ok(path)
}

pub fn ensure_logo(s: &Settings, series: &Series) -> Option<PathBuf> {
    let dir = crate::paths::sources_dir().join(&series.key);
    let path = dir.join("logo.png");
    if path.exists() {
        return Some(path);
    }
    if series.logo.is_empty() {
        return None;
    }
    let bytes = Plex::new(&s.plex_url, &s.plex_token).image(&series.logo).ok()?;
    // logos come as png or webp; store as png for ImageMagick
    let img = image::load_from_memory(&bytes).ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    img.save(&path).ok()?;
    Some(path)
}

pub fn episode_info(series: &Series, ep: &Episode) -> EpisodeInfo {
    EpisodeInfo {
        series_name: series.title.clone(),
        year: series.year,
        season_number: ep.season,
        episode_number: ep.episode,
        absolute_number: ep.absolute,
        title: ep.title.clone(),
        season_episode_max: series.season_max(ep.season),
        watched: ep.watched,
        library: series.library.clone(),
        series_key: series.key.clone(),
    }
}

/// Make one card from a source image. Returns the card file.
#[allow(clippy::too_many_arguments)]
/// What drawing a card found out: how many shapes the style drew, and how many lines the title
/// was split into
#[derive(Clone, Copy, Debug, Default)]
pub struct RenderInfo {
    pub shapes: usize,
    pub title_lines: usize,
}

pub fn render(
    s: &Settings,
    style_id: &str,
    opts: &CardOptions,
    info: &EpisodeInfo,
    source: &Path,
    logo: Option<PathBuf>,
    card_file: &Path,
    look: &str,
) -> Result<RenderInfo, String> {
    let style = pipeline::style(style_id).ok_or_else(|| format!("unknown style {style_id}"))?;
    if let Some(d) = card_file.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("couldn't create {} ({e})", d.display()))?;
    }
    // a gradient title (and/or season and episode text): drawn twice, the title white and the
    // episode text black, then the other way round; the letters are then filled with their
    // gradients (see gradient.rs)
    let wants_grad = ["ftc_title_gradient", "ftc_index_gradient"].iter().any(|k| opts.values.get(*k).map(|v| !v.trim().is_empty()).unwrap_or(false));
    if wants_grad && !crate::fit::measuring() {
        let mut solid = opts.clone();
        for k in ["ftc_title_gradient", "ftc_title_gradient_dir", "ftc_index_gradient", "ftc_index_gradient_from"] {
            solid.values.remove(k);
        }
        let title_from = solid
            .values
            .get("ftc_title_fill")
            .or_else(|| solid.values.get("font_color"))
            .and_then(|c| crate::gradient::parse_rgb(c))
            .or_else(|| crate::gradient::parse_rgb(&style.font_color))
            .unwrap_or([255, 255, 255]);
        let index_from = ["ftc_index_fill", "episode_text_color", "season_text_color"]
            .iter()
            .find_map(|k| solid.values.get(*k).and_then(|c| crate::gradient::parse_rgb(c)))
            .unwrap_or(title_from);
        let (tg, ig) = crate::gradient::wanted_both(opts, title_from, index_from);
        if tg.is_some() || ig.is_some() {
            let tag = format!("{}-{:x}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
            let dir_tmp = crate::paths::temp_dir();
            let (af, bf) = (dir_tmp.join(format!("grad-{tag}-a.png")), dir_tmp.join(format!("grad-{tag}-b.png")));
            let paint = |title: &str, index: &str| {
                let mut o = solid.clone();
                if tg.is_some() {
                    o.values.insert("ftc_title_fill".into(), title.into());
                }
                if ig.is_some() {
                    for k in ["ftc_index_fill", "ftc_season_fill", "ftc_episode_fill"] {
                        o.values.insert(k.into(), index.into());
                    }
                }
                o
            };
            let (pa, pb) = (paint("#FFFFFF", "#000000"), paint("#000000", "#FFFFFF"));
            let done = (|| -> Result<Option<RenderInfo>, String> {
                // both at once (they're the same card bar the colours)
                let (r, rb) = std::thread::scope(|sc| {
                    let hb = sc.spawn(|| render(s, style_id, &pb, info, source, logo.clone(), &bf, look));
                    let r = render(s, style_id, &pa, info, source, logo.clone(), &af, look);
                    (r, hb.join().unwrap_or_else(|_| Err("couldn't draw the card".into())))
                });
                let r = r?;
                rb?;
                let _ = std::fs::remove_file(card_file);
                let q = s.quality.clamp(1, 100) as u8;
                Ok(crate::gradient::apply2(&af, &bf, tg.as_ref(), ig.as_ref(), card_file, q)?.then_some(r))
            })();
            let _ = std::fs::remove_file(&af);
            let _ = std::fs::remove_file(&bf);
            match done {
                Ok(Some(r)) => return Ok(r),
                // nothing to colour could be found (or the style draws it its own way): the card
                // in solid colours
                _ => return render(s, style_id, &solid, info, source, logo, card_file, look),
            }
        }
    }
    use crate::paths::for_magick;
    let mut opts = opts.clone();
    opts.font_file = opts.font_file.as_ref().map(|f| for_magick(Path::new(f)).display().to_string());
    // Sticker Cut: cut the characters out of the picture first (once per picture; the model
    // downloads the first time)
    if style_id == "sticker cut" && !crate::fit::measuring() {
        crate::cutout::rt::set_gpu(s.cutout_on_gpu);
        let everyone = opts.values.get("cut_out").map(|v| v.eq_ignore_ascii_case("everyone")).unwrap_or(false);
        let kind = crate::cutout::Kind::choose(opts.values.get("cut_out_model").map(String::as_str).unwrap_or("auto"), &info.library);
        // if the chosen model finds nobody, the other one has a look (an anime frame sent to the
        // people model, or the other way round, would otherwise come out with no cut-out)
        let found = match crate::cutout::for_picture(source, everyone, kind).map_err(|e| format!("Sticker Cut: {e}"))? {
            Some(c) => Some(c),
            None => crate::cutout::for_picture(source, everyone, kind.other()).ok().flatten(),
        };
        match found {
            Some(mut cut) => {
                // the character with small holes filled, and the outside shape for the outline
                if let Some((solid, outer)) = crate::cutout::layers(&cut.mask) {
                    opts.values.insert("ftc_cutout_outer".into(), for_magick(&outer).display().to_string());
                    cut.mask = solid;
                }
                opts.values.insert("ftc_cutout_mask".into(), for_magick(&cut.mask).display().to_string());
                // the title always goes clear of the characters: the clearest spot (in the half
                // asked for, if a side is), made smaller if that's what it takes to fit
                let (from, to) = match opts.values.get("side").map(|v| v.to_lowercase()).as_deref() {
                    Some("left") => (0.0, 0.5),
                    Some("right") => (0.5, 1.0),
                    _ => (0.0, 1.0),
                };
                let len = info.title.chars().count() as f32;
                // (the title's box at full size, about what Sticker Cut draws; it's only made a
                // little smaller when there's no clear room)
                let w = (0.26 + len * 0.008).clamp(0.30, 0.48);
                // about 11 letters a line; each line about a ninth of the card's height
                let lines = (len / 11.0).ceil().clamp(1.0, 5.0);
                let h = (0.06 + lines * 0.115).min(0.66);
                // with Put the title in a clear spot on, only the places ticked for it
                let allowed = crate::ui::position::picked_places(s, style_id, &opts).unwrap_or_default();
                let mut best: Option<(i64, i64, f32, f32)> = None;
                // the title keeps one size on every card: only where it goes changes
                for scale in [1.0f32] {
                    if let Some((x, y, c)) = crate::cutout::clear_spot(&cut.mask, &cut.boxes, w * scale, h * scale, from, to, &allowed) {
                        if best.map(|b| c < b.2).unwrap_or(true) {
                            best = Some((x, y, c, scale));
                        }
                        if c < 0.04 {
                            best = Some((x, y, c, scale));
                            break;
                        }
                    }
                }
                // what Sticker Cut needs to find the spot again with its title measured exactly
                // (the sizes above are only a guess, often much wider than the real title)
                let bx: Vec<String> = cut.boxes.iter().map(|b| format!("{:.4},{:.4},{:.4},{:.4}", b.0, b.1, b.2, b.3)).collect();
                opts.values.insert("ftc_cutout_boxes".into(), bx.join(";"));
                opts.values.insert("ftc_cutout_range".into(), format!("{from:.2},{to:.2}"));
                opts.values.insert("ftc_cutout_places".into(), if allowed.is_empty() { String::new() } else { crate::clearspot::places_value(&allowed) });
                if let Some((x, y, _, scale)) = best {
                    opts.values.insert("ftc_cutout_x".into(), x.to_string());
                    opts.values.insert("ftc_cutout_y".into(), y.to_string());
                    opts.values.insert("ftc_cutout_scale".into(), format!("{scale:.2}"));
                }
            }
            None => {
                opts.values.remove("ftc_cutout_mask");
            }
        }
    }
    let req = CardRequest {
        style,
        info,
        options: &opts,
        source_file: for_magick(source),
        card_file: for_magick(card_file),
        logo_file: logo.as_deref().map(for_magick),
        blur: look == "blur",
        grayscale: look == "grayscale",
    };
    let env = s.card_env();
    let mut args = pipeline::build_args(&req, &env.assets);
    let mut fitted_opts: Option<CardOptions> = None;
    // fit the title to the card: onto more lines, then smaller (never off the card)
    if (s.fit_text || opts.values.contains_key("ftc_title_w")) && !crate::fit::measuring() {
        let own = args.s("title_text", "");
        let fit = crate::fit::decide(s, style, req.options, info, &own);
        // the series' title size: every episode drawn at it (never bigger than fits)
        let lock = series_title_size(s, &style.identifier, req.options, &info.series_key).map(|l| l.0);
        if fit.is_some() || lock.is_some() {
            let f = fit.unwrap_or(crate::fit::Fitted { lines: None, scale: 1.0 });
            let scale = match lock {
                Some(l) => l.min(f.scale),
                None => f.scale,
            };
            let mut fitted = req.options.clone();
            if let Some(l) = f.lines {
                fitted.values.insert("ftc_title_lines".into(), l);
            }
            if (scale - 1.0).abs() > 0.01 {
                let now = pipeline::scale_value(&fitted, "ftc_title_s");
                fitted.values.insert("ftc_title_s".into(), format!("{:.1}", now * scale * 100.0));
            }
            fitted_opts = Some(fitted);
        }
    }
    let opts = fitted_opts.as_ref().unwrap_or(&opts);
    if fitted_opts.is_some() {
        let req = CardRequest { options: opts, ..req };
        args = pipeline::build_args(&req, &env.assets);
    }
    let mut m = Magick::new(s.magick_exe());
    m.workdir = Some(crate::paths::temp_dir());
    let (moves, shapes) = pipeline::edits(opts, &args);
    let title_lines = args.s("title_text", "").split('\n').filter(|l| !l.trim().is_empty()).count();
    m.moves = moves;
    m.shapes = shapes;
    // Line spacing (a multiple, 1.0 = the style's own)
    let line_spacing: f64 = opts.values.get("ftc_line_spacing").and_then(|v| v.trim().parse().ok()).unwrap_or(1.0);
    if (line_spacing - 1.0).abs() > 0.001 {
        let lines: Vec<String> = args.s("title_text", "").split('\n').map(str::to_string).collect();
        m.line_spacing = Some((line_spacing.clamp(0.1, 5.0), lines));
    }
    let _ = std::fs::remove_file(card_file);
    cards::make(style_id, &args, &env)?.create(&mut m)?;
    if !card_file.exists() {
        // what ImageMagick said (leaving out IM7's "convert is deprecated" notice)
        let said = |e: &str| {
            e.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.to_lowercase().contains("deprecated"))
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        let err = m.history.iter().rev().map(|(_, e)| said(e)).find(|l| !l.is_empty()).unwrap_or_default();
        // the full story for troubleshooting: every command and everything ImageMagick said
        let mut log = format!("{} – {} S{:02}E{:02} ({style_id})\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), info.series_name, info.season_number, info.episode_number);
        for (c, e) in &m.history {
            log.push_str(&format!("\n> {c}\n{e}\n"));
        }
        let _ = std::fs::write(crate::paths::data_dir().join("last-error.txt"), log);
        return Err(if err.is_empty() {
            "ImageMagick didn't make the card (details in last-error.txt)".into()
        } else {
            err.into_iter().take(3).collect::<Vec<_>>().join(" ")
        });
    }
    Ok(RenderInfo { shapes: m.drawn, title_lines })
}

/// A new card's file in the temp folder while it's drawn; gone again afterwards.
struct Fresh(PathBuf);

impl Fresh {
    fn new(card: &Path) -> Fresh {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let ext = card.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
        Fresh(crate::paths::temp_dir().join(format!("new-card-{}-{n}.{ext}", std::process::id())))
    }
}

impl Drop for Fresh {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Make (and optionally upload) the card for one episode.
pub fn make_episode(s: &Settings, series: &Series, ep: &Episode, upload: bool) -> Result<bool, String> {
    let lib = Library::load();
    let cfg = lib.config_for(&series.key);
    let (style_id, opts) = options_for(s, &cfg, &ep.key);
    let previous = lib.cards.get(&ep.key).cloned();
    let style = pipeline::style(&style_id).ok_or("unknown style")?;
    let source = if style.uses_source_images {
        ensure_source(s, series, ep, previous.as_ref().map(|c| c.uploaded).unwrap_or(false))?
    } else {
        // styles that don't use a picture still need a file name to work from
        let p = source_path(series, ep);
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        p
    };
    let logo = ensure_logo(s, series);
    let card = card_path(s, series, ep);
    let look = look_for(s, ep);
    // the title in the clearest part of the picture, when that's on (a card given its own place
    // keeps it)
    let own_place = cfg.episode_options.get(&ep.key).map(|o| o.values.contains_key("ftc_position")).unwrap_or(false);
    let drawn = if style.uses_source_images {
        crate::ui::position::auto_place(s, &style_id, &opts, series, ep, own_place, &source)
    } else {
        opts.clone()
    };
    // the card it had, kept so it can be put back (when Keep the previous card is on)
    if s.keep_old_cards {
        if let Some(prev) = previous.as_ref().filter(|p| Path::new(&p.file).exists()) {
            keep_old_card(&ep.key, prev);
        }
    }
    // drawn beside the old one, which is only replaced once the new one is a complete picture
    let fresh = Fresh::new(&card);
    render(s, &style_id, &drawn, &episode_info(series, ep), &source, logo, &fresh.0, &look)?;
    let bytes = std::fs::read(&fresh.0).map_err(|e| format!("couldn't read the new card ({e})"))?;
    image::load_from_memory(&bytes).map_err(|e| format!("the new card wasn't drawn properly, so the old one was kept ({e})"))?;
    write_atomic(&card, &bytes)?;
    drop(fresh);
    let mut uploaded = false;
    if upload && s.plex_ready() {
        send_to_plex(s, &ep.key, &card)?;
        uploaded = true;
    }
    let rec = CardRecord {
        file: card.display().to_string(),
        made: now(),
        uploaded,
        fingerprint: fingerprint(s, &style_id, &opts, ep),
        look,
        source: source.display().to_string(),
        ..Default::default()
    };
    Library::update(|l| {
        l.cards.insert(ep.key.clone(), rec);
    })?;
    Ok(uploaded)
}

/// Reset one card: get the episode's title from Plex again, and make the card again (and
/// upload it if it was uploaded before or cards go up straight away)
pub fn reset_episode(s: &Settings, series_key: &str, ep_key: &str) -> Result<String, String> {
    let plex = Plex::new(&s.plex_url, &s.plex_token);
    let fresh = plex.episodes(series_key)?;
    let new = fresh.into_iter().find(|e| e.key == ep_key).ok_or("Plex doesn't have this episode any more")?;
    let title = new.title.clone();
    let lib = Library::update(|l| {
        if let Some(sr) = l.series.iter_mut().find(|sr| sr.key == series_key) {
            if let Some(e) = sr.episodes.iter_mut().find(|e| e.key == ep_key) {
                e.title = new.title.clone();
                e.thumb = new.thumb.clone();
                e.watched = new.watched;
            }
        }
    })?;
    let series = lib.find(series_key).cloned().ok_or("series not found")?;
    let ep = series.episodes.iter().find(|e| e.key == ep_key).cloned().ok_or("episode not found")?;
    if s.wait_for_title && placeholder_title(&ep.title) {
        return Err(format!("Plex still calls it \"{}\" – the card will be made when it has its real title", ep.title));
    }
    let was_uploaded = lib.cards.get(ep_key).map(|c| c.uploaded).unwrap_or(false);
    make_episode(s, &series, &ep, was_uploaded || s.upload_straight_away)?;
    Ok(title)
}

/// Undo one card: put Plex's own picture back if it was uploaded, delete the card file and
/// forget it, so the episode is Missing again
pub fn undo_episode(s: &Settings, ep_key: &str) -> Result<(), String> {
    let lib = Library::load();
    let rec = lib.cards.get(ep_key).cloned();
    if s.plex_ready() && rec.as_ref().map(|r| r.uploaded).unwrap_or(false) {
        Plex::new(&s.plex_url, &s.plex_token).restore_original(ep_key)?;
    }
    if let Some(r) = &rec {
        let _ = std::fs::remove_file(&r.file);
    }
    Library::update(|l| {
        l.cards.remove(ep_key);
    })?;
    Ok(())
}

/// Undo a whole series: every card taken off (Plex's own pictures put back where they were
/// uploaded) and the style it was given forgotten, so it's as it was before. Returns how many
/// cards were undone.
pub fn undo_series(s: &Settings, series_key: &str, p: &Shared, cancel: &AtomicBool) -> Result<usize, String> {
    let lib = Library::load();
    let series = lib.find(series_key).cloned().ok_or("series not found")?;
    let keys: Vec<String> = series.episodes.iter().filter(|e| lib.cards.contains_key(&e.key)).map(|e| e.key.clone()).collect();
    update(p, |g| {
        g.running = true;
        g.label = "Undoing cards".into();
        g.done = 0;
        g.total = keys.len();
    });
    let mut n = 0;
    for k in &keys {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        match undo_episode(s, k) {
            Ok(()) => n += 1,
            Err(e) => log(p, format!("{}: {e}", series.title)),
        }
        update(p, |g| {
            g.done += 1;
            g.generation += 1;
        });
    }
    Library::update(|l| {
        if let Some(c) = l.config.get_mut(series_key) {
            let disabled = c.disabled;
            *c = Default::default();
            c.disabled = disabled;
        }
    })?;
    Ok(n)
}

/// What's sent to Plex: the card as it is, unless it's a big PNG (film grain and noise make PNGs
/// many times bigger, and Plex can answer 500 to those) – then a high-quality JPEG copy. The card
/// in the cards folder is left as it is.
fn for_plex(bytes: Vec<u8>) -> Vec<u8> {
    const BIG: usize = 4 * 1024 * 1024;
    if bytes.len() <= BIG || !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return bytes;
    }
    as_jpeg(&bytes, 92).unwrap_or(bytes)
}

/// A card as a JPEG of the quality given (None if it can't be read)
fn as_jpeg(bytes: &[u8], quality: u8) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let mut out = Vec::new();
    let rgb = image::DynamicImage::ImageRgb8(img.to_rgb8());
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    rgb.write_with_encoder(enc).ok()?;
    Some(out)
}

/// Send a card to Plex, as Settings → Plex says: as saved (big PNGs as JPEG) or always as JPEG;
/// if Plex refuses it, once more as a smaller JPEG. Ok(true) when it took that second go.
pub fn send_to_plex(s: &Settings, ep_key: &str, card: &Path) -> Result<bool, String> {
    let raw = std::fs::read(card).map_err(|e| format!("couldn't read the card ({e})"))?;
    let bytes = if s.plex_always_jpeg && !raw.starts_with(&[0xFF, 0xD8]) { as_jpeg(&raw, 92).unwrap_or(raw.clone()) } else { for_plex(raw.clone()) };
    let plex = Plex::new(&s.plex_url, &s.plex_token);
    match plex.upload(ep_key, &bytes) {
        Ok(()) => Ok(false),
        Err(e) if s.plex_retry_jpeg => {
            let smaller = as_jpeg(&raw, 82).ok_or(e.clone())?;
            if smaller.len() >= bytes.len() && bytes.starts_with(&[0xFF, 0xD8]) {
                return Err(e);
            }
            plex.upload(ep_key, &smaller).map_err(|e2| format!("{e}; again as a smaller JPEG: {e2}"))?;
            Ok(true)
        }
        Err(e) => Err(e),
    }
}

/// Where kept old cards live (in the app's data, not the cards folder, so nothing that reads
/// the cards folder picks them up)
pub fn old_cards_dir() -> PathBuf {
    crate::paths::data_dir().join("old-cards")
}

/// Keep a copy of an episode's card before it's made again
fn keep_old_card(ep_key: &str, prev: &CardRecord) {
    let dir = old_cards_dir();
    let _ = std::fs::create_dir_all(&dir);
    let ext = Path::new(&prev.file).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "jpg".into());
    let stored = dir.join(format!("{ep_key}.{ext}"));
    // only the one before: an older kept card goes
    if let Some(old) = Library::load().old_cards.get(ep_key) {
        if old.stored != stored.display().to_string() {
            let _ = std::fs::remove_file(&old.stored);
        }
    }
    if std::fs::copy(&prev.file, &stored).is_ok() {
        let rec = OldCard { record: prev.clone(), stored: stored.display().to_string() };
        let _ = Library::update(|l| {
            l.old_cards.insert(ep_key.to_string(), rec);
        });
    }
}

/// Put an episode's old card back (the newer one is kept in its place, so this can be undone the
/// same way). Sent to Plex again if the card there was uploaded. Ok(true) when it was uploaded.
pub fn put_back_old_card(s: &Settings, ep_key: &str) -> Result<bool, String> {
    let lib = Library::load();
    let old = lib.old_cards.get(ep_key).cloned().ok_or("no old card kept for this episode")?;
    let cur = lib.cards.get(ep_key).cloned();
    if !Path::new(&old.stored).exists() {
        return Err("the kept card is missing".into());
    }
    let dir = old_cards_dir();
    let _ = std::fs::create_dir_all(&dir);
    // the card there now is kept in turn
    let mut kept_now: Option<OldCard> = None;
    if let Some(c) = cur.as_ref().filter(|c| Path::new(&c.file).exists()) {
        let ext = Path::new(&c.file).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "jpg".into());
        let swap = dir.join(format!("{ep_key}.now.{ext}"));
        std::fs::copy(&c.file, &swap).map_err(|e| format!("couldn't keep the current card ({e})"))?;
        if c.file != old.record.file {
            let _ = std::fs::remove_file(&c.file);
        }
        kept_now = Some(OldCard { record: c.clone(), stored: swap.display().to_string() });
    }
    if let Some(d) = Path::new(&old.record.file).parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::copy(&old.stored, &old.record.file).map_err(|e| format!("couldn't put the old card back ({e})"))?;
    let _ = std::fs::remove_file(&old.stored);
    // the current card's copy takes the kept card's name
    let kept_now = kept_now.map(|mut k| {
        let ext = Path::new(&k.stored).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "jpg".into());
        let to = dir.join(format!("{ep_key}.{ext}"));
        if std::fs::rename(&k.stored, &to).is_ok() {
            k.stored = to.display().to_string();
        }
        k
    });
    let was_uploaded = cur.as_ref().map(|c| c.uploaded).unwrap_or(false);
    let mut back = old.record.clone();
    back.uploaded = false;
    Library::update(|l| {
        l.cards.insert(ep_key.to_string(), back.clone());
        match &kept_now {
            Some(k) => {
                l.old_cards.insert(ep_key.to_string(), k.clone());
            }
            None => {
                l.old_cards.remove(ep_key);
            }
        }
    })?;
    if was_uploaded && s.plex_ready() {
        upload_episode(s, ep_key)?;
        return Ok(true);
    }
    Ok(false)
}

/// Delete every kept old card; how many went
pub fn clear_old_cards() -> usize {
    let n = Library::load().old_cards.len();
    let _ = std::fs::remove_dir_all(old_cards_dir());
    let _ = Library::update(|l| l.old_cards.clear());
    n
}

pub fn upload_episode(s: &Settings, ep_key: &str) -> Result<bool, String> {
    let lib = Library::load();
    let rec = lib.cards.get(ep_key).cloned().ok_or("no card made yet")?;
    let again = send_to_plex(s, ep_key, Path::new(&rec.file))?;
    Library::update(|l| {
        if let Some(r) = l.cards.get_mut(ep_key) {
            r.uploaded = true;
        }
    })?;
    Ok(again)
}

// ---------------------------------------------------------------------------
// Card status and batches

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Missing,
    /// no card yet because Plex only has a stand-in title (TBA, TBD, "Episode 4")
    Waiting,
    /// made with different settings (or watched since): will be remade
    Outdated,
    Created,
    Uploaded,
}

/// Whether an episode title is only a stand-in until the real one is known
pub fn placeholder_title(title: &str) -> bool {
    let t = title.trim().to_lowercase();
    let t = t.trim_matches(|c: char| !c.is_alphanumeric());
    if matches!(t, "" | "tba" | "tbd" | "tbc" | "tba tba" | "to be announced" | "to be determined" | "to be confirmed" | "untitled" | "untitled episode") {
        return true;
    }
    let re = regex::Regex::new(r"^(episode|ep|e|chapter|part)\s*#?\s*\d+$").unwrap();
    re.is_match(t)
}

pub fn status(s: &Settings, lib: &Library, series: &Series, ep: &Episode) -> Status {
    let Some(rec) = lib.cards.get(&ep.key) else {
        return if s.wait_for_title && placeholder_title(&ep.title) { Status::Waiting } else { Status::Missing };
    };
    if !Path::new(&rec.file).exists() {
        // the card file was tidied away, but Plex already has it
        return if rec.uploaded { Status::Uploaded } else { Status::Missing };
    }
    let cfg = lib.config_for(&series.key);
    let (style, opts) = options_for(s, &cfg, &ep.key);
    // an imported card that's kept is never out of date
    if !(rec.imported && rec.keep) && (rec.fingerprint != fingerprint(s, &style, &opts, ep) || rec.look != look_for(s, ep)) {
        return Status::Outdated;
    }
    if rec.uploaded {
        Status::Uploaded
    } else {
        Status::Created
    }
}

#[derive(Clone, Debug)]
pub enum Scope {
    All,
    Series(String),
    Season(String, i64),
    Episodes(String, Vec<String>),
    /// every episode of these series
    SeriesList(Vec<String>),
    /// these episodes, in any series that isn't left out of automatic runs
    New(Vec<String>),
}

pub enum What {
    /// cards that are missing or out of date
    Missing,
    /// remake these even if they're up to date
    Remake,
    /// upload cards already made
    Upload,
    /// only cards never made (new episodes): cards made with other settings are left alone
    New,
}

/// Run a batch on this thread (call from a worker thread).
pub fn run_batch(s: &Settings, scope: Scope, what: What, p: &Shared, cancel: &AtomicBool) {
    let lib = Library::load();
    let mut work: Vec<(Series, Episode)> = Vec::new();
    for series in &lib.series {
        // automatic runs (the nightly run, the hourly check, everything at once) only carry on
        // series that cards have been made for; one never started is left until you start it
        let automatic = matches!(scope, Scope::All | Scope::New(_));
        if automatic && (lib.config_for(&series.key).disabled || !started(&lib, series)) {
            continue;
        }
        let in_scope = |ep: &Episode| match &scope {
            Scope::All => true,
            Scope::Series(k) => &series.key == k,
            Scope::Season(k, n) => &series.key == k && ep.season == *n,
            Scope::Episodes(k, keys) => &series.key == k && keys.contains(&ep.key),
            Scope::New(keys) => keys.contains(&ep.key),
            Scope::SeriesList(ks) => ks.contains(&series.key),
        };
        for ep in series.episodes.iter().filter(|e| in_scope(e)) {
            let st = status(s, &lib, series, ep);
            // an outdated card whose title is a stand-in is left until the real title comes
            let waiting = st == Status::Waiting || (s.wait_for_title && placeholder_title(&ep.title) && !matches!(scope, Scope::Episodes(..)));
            let wanted = match what {
                _ if waiting && !matches!(what, What::Upload) => false,
                What::Missing => matches!(st, Status::Missing | Status::Outdated),
                What::Remake => true,
                What::Upload => st == Status::Created,
                What::New => st == Status::Missing,
            };
            if wanted {
                work.push((series.clone(), ep.clone()));
            }
        }
    }
    // a series that follows a style keeps its own copy of the style and settings its cards are
    // made with, so Continue (and later new episodes) match them even if the default style or
    // its settings change. Only Apply to series or the series' own Edit style changes it.
    if !matches!(what, What::Upload) {
        let keys: std::collections::BTreeSet<String> = work.iter().map(|(se, _)| se.key.clone()).collect();
        let pin: Vec<String> = keys.into_iter().filter(|k| lib.config_for(k).options.is_none()).collect();
        if !pin.is_empty() {
            let _ = Library::update(|l| {
                for k in &pin {
                    let cfg = l.config_for(k);
                    let (style, opts) = style_and_options(s, &cfg);
                    let c = l.config.entry(k.clone()).or_default();
                    c.style.get_or_insert(style);
                    c.options = Some(opts);
                }
            });
        }
    }
    let label = match what {
        What::Upload => "Uploading cards",
        _ => "Making cards",
    };
    update(p, |g| {
        g.running = true;
        g.label = label.into();
        g.done = 0;
        g.total = work.len();
        g.made = 0;
        g.uploaded = 0;
        g.failed = 0;
    });
    if work.is_empty() {
        log(p, "Nothing to do – every card is up to date".into());
    }
    let queue = Arc::new(Mutex::new(work.into_iter().collect::<VecDeque<_>>()));
    // the number in Settings is how many cards are made side by side; uploads to Plex go one
    // at a time on their own, so they never hold card-making up
    let workers = s.parallel_cards.clamp(1, 16);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    crate::magick::THREADS_EACH.store((cores / workers).max(1), Ordering::Relaxed);
    let upload_only = matches!(what, What::Upload);
    let remake = matches!(what, What::Remake);
    let upload_after = !upload_only && s.upload_straight_away && s.plex_ready();
    let (up_tx, up_rx) = std::sync::mpsc::channel::<(String, String)>();
    std::thread::scope(|sc| {
        // the uploader
        sc.spawn(move || {
            for (key, name) in up_rx {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                match upload_episode(s, &key) {
                    Ok(again) => {
                        update(p, |g| {
                            g.uploaded += 1;
                            g.generation += 1;
                        });
                        log(p, if again { format!("Uploaded {name} (Plex refused it at first – sent again as a smaller JPEG)") } else { format!("Uploaded {name}") });
                    }
                    Err(e) => {
                        update(p, |g| g.failed += 1);
                        log(p, format!("{name}: couldn't upload ({e})"));
                    }
                }
            }
        });
        for _ in 0..workers {
            let queue = queue.clone();
            let up_tx = up_tx.clone();
            sc.spawn(move || loop {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let Some((series, ep)) = queue.lock().ok().and_then(|mut q| q.pop_front()) else { break };
                let name = format!("{} S{:02}E{:02}", series.title, ep.season, ep.episode);
                let result = if upload_only {
                    upload_episode(s, &ep.key).map(|_| true)
                } else {
                    // made again on a fresh picture: download it again first (the old one is
                    // used if that fails)
                    if remake && !s.use_picture.is_empty() {
                        if let Err(e) = take_picture(s, &series, &ep, &s.use_picture) {
                            log(p, format!("{name}: {e} – used the picture it had"));
                        }
                    } else if remake && s.fresh_pictures {
                        if let Err(e) = refresh_source(s, &series, &ep) {
                            log(p, format!("{name}: no fresh picture ({e}) – used the one it had"));
                        }
                    }
                    make_episode(s, &series, &ep, false)
                };
                match result {
                    Ok(up) => {
                        update(p, |g| {
                            if upload_only {
                                g.uploaded += 1;
                            } else {
                                g.made += 1;
                            }
                        });
                        let _ = up;
                        log(p, format!("{} {name}", if upload_only { "Uploaded" } else { "Made" }));
                        if upload_after {
                            let _ = up_tx.send((ep.key.clone(), name.clone()));
                        }
                    }
                    Err(e) => {
                        update(p, |g| g.failed += 1);
                        log(p, format!("{name}: {e}"));
                    }
                }
                update(p, |g| {
                    g.done += 1;
                    g.generation += 1;
                });
            });
        }
        drop(up_tx);
    });
    crate::magick::THREADS_EACH.store(0, Ordering::Relaxed);
    let summary = {
        let g = p.lock().map(|g| g.clone()).unwrap_or_default();
        if cancel.load(Ordering::Relaxed) {
            format!("Stopped – {} made, {} uploaded", g.made, g.uploaded)
        } else if g.total > 0 {
            format!("Done – {} made, {} uploaded, {} failed", g.made, g.uploaded, g.failed)
        } else {
            String::new()
        }
    };
    if !summary.is_empty() {
        log(p, summary);
    }
    update(p, |g| {
        g.running = false;
        g.label.clear();
        g.generation += 1;
    });
}

/// Refresh from Plex, then make whatever is missing (the scheduled run).
/// A run started by the schedule or the tray. `only_new` (the hourly check) makes cards just
/// for episodes that weren't in the library before this refresh; otherwise every missing or
/// out-of-date card is made.
pub fn scheduled_run(s: &Settings, p: &Shared, cancel: &AtomicBool, only_new: bool) {
    let before: std::collections::HashSet<String> =
        Library::load().series.iter().flat_map(|sr| sr.episodes.iter().map(|e| e.key.clone())).collect();
    update(p, |g| g.running = true);
    if let Err(e) = refresh_library(s, p) {
        log(p, format!("Couldn't refresh from Plex: {e}"));
        update(p, |g| g.running = false);
        return;
    }
    if !only_new {
        run_batch(s, Scope::All, What::Missing, p, cancel);
        return;
    }
    // the very first refresh only notes what's there – everything would look new
    let fresh: Vec<String> = if before.is_empty() {
        Vec::new()
    } else {
        Library::load()
            .series
            .iter()
            .flat_map(|sr| sr.episodes.iter().map(|e| e.key.clone()))
            .filter(|k| !before.contains(k))
            .collect()
    };
    if fresh.is_empty() {
        log(p, "Checked Plex – no new episodes".into());
        update(p, |g| {
            g.running = false;
            g.label.clear();
            g.generation += 1;
        });
        return;
    }
    log(p, format!("Found {} new episode{}", fresh.len(), if fresh.len() == 1 { "" } else { "s" }));
    if !s.make_new_cards {
        log(p, "No cards made – Create new cards for newly detected episodes is off".into());
        update(p, |g| {
            g.running = false;
            g.label.clear();
            g.generation += 1;
        });
        return;
    }
    run_batch(s, Scope::New(fresh), What::Missing, p, cancel);
}

/// A preview of a style on one source image (for the Card styles page).
pub fn preview(s: &Settings, style: &str, opts: &CardOptions, series: Option<(&Series, &Episode)>, out: &Path) -> Result<(), String> {
    preview_at(s, style, opts, series, out, "1280x720").map(|_| ())
}

/// A preview at a given size ("960x540")
pub fn preview_at(
    s: &Settings,
    style: &str,
    opts: &CardOptions,
    series: Option<(&Series, &Episode)>,
    out: &Path,
    size: &str,
) -> Result<RenderInfo, String> {
    let (info, source, logo) = match series {
        Some((sr, ep)) => {
            let uploaded = Library::load().cards.get(&ep.key).map(|c| c.uploaded).unwrap_or(false);
            let src = ensure_source(s, sr, ep, uploaded)?;
            (episode_info(sr, ep), src, ensure_logo(s, sr))
        }
        None => {
            let sample = crate::paths::assets_dir().join("sample.jpg");
            (
                EpisodeInfo {
                    series_name: "Example Series".into(),
                    season_number: 1,
                    episode_number: 4,
                    title: "The Example Episode".into(),
                    season_episode_max: 10,
                    watched: true,
                    ..Default::default()
                },
                sample,
                None,
            )
        }
    };
    let mut small = s.clone();
    small.card_size = size.into();
    small.quality = 85;
    render(&small, style, opts, &info, &source, logo, out, "normal")
}

/// Whether cards have been started for a series: it has a style remembered for it or a card made
/// (or imported). Automatic runs only make cards for these.
pub fn started(lib: &Library, series: &Series) -> bool {
    lib.config_for(&series.key).style.is_some() || series.episodes.iter().any(|e| lib.cards.contains_key(&e.key))
}

/// Episodes of a series with no card yet, when the series has a style remembered for it (or has
/// had cards made before): what its Continue button makes.
pub fn continue_count(s: &Settings, lib: &Library, series: &Series) -> usize {
    if !started(lib, series) {
        return 0;
    }
    series.episodes.iter().filter(|e| status(s, lib, series, e) == Status::Missing).count()
}

/// Forget a series' downloaded episode pictures, so they're fetched again (Plex's own frames,
/// not older title cards). Returns how many were removed.
/// Download an episode's picture again (for a card made on a fresh picture). The old one is
/// kept if the new one can't be had.
pub fn refresh_source(s: &Settings, series: &Series, ep: &Episode) -> Result<PathBuf, String> {
    let path = source_path(series, ep);
    let old = path.with_extension("old");
    let had = path.exists() && std::fs::rename(&path, &old).is_ok();
    let uploaded = Library::load().cards.get(&ep.key).map(|c| c.uploaded).unwrap_or(false);
    match ensure_source(s, series, ep, uploaded) {
        Ok(p) => {
            let _ = std::fs::remove_file(&old);
            Ok(p)
        }
        Err(e) => {
            if had {
                let _ = std::fs::rename(&old, &path);
            }
            Err(e)
        }
    }
}

/// Make a picture the episode's kept picture, for the card to be drawn on: "imported" = its
/// imported card, "plex" = what Plex shows for it now. Later cards use it too.
pub fn take_picture(s: &Settings, series: &Series, ep: &Episode, from: &str) -> Result<(), String> {
    let rec = Library::load().cards.get(&ep.key).cloned();
    let bytes = match from {
        "imported" => {
            let r = rec.filter(|r| r.imported).ok_or("it isn't an imported card")?;
            std::fs::read(&r.file).map_err(|e| format!("couldn't read the imported card ({e})"))?
        }
        "plex" => {
            if !s.plex_ready() {
                return Err("Plex isn't set up".into());
            }
            // a card this app made and uploaded: drawing on it would put a title on a title
            if rec.as_ref().map(|r| r.uploaded && !r.imported).unwrap_or(false) {
                return Err("Plex is showing a card made here".into());
            }
            Plex::new(&s.plex_url, &s.plex_token).current_picture(&ep.key)?.ok_or("Plex has no picture for it")?
        }
        _ => return Err(format!("unknown picture \"{from}\"")),
    };
    let img = image::load_from_memory(&bytes).map_err(|e| format!("not a picture ({e})"))?;
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
    img.to_rgb8().write_with_encoder(enc).map_err(|e| e.to_string())?;
    write_atomic(&source_path(series, ep), &out)
}

pub fn forget_sources(series_key: &str) -> usize {
    let dir = crate::paths::sources_dir().join(series_key);
    let n = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
    let _ = std::fs::remove_dir_all(&dir);
    n
}


#[cfg(test)]
mod placeholder_tests {
    #[test]
    fn big_png_goes_to_plex_as_jpeg() {
        // a noisy card (like Film Still's grain) as a big PNG
        let mut seed = 7u32;
        let img = image::RgbImage::from_fn(1600, 1000, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgb([(seed >> 24) as u8, (seed >> 16) as u8, (seed >> 8) as u8])
        });
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        assert!(png.len() > 4 * 1024 * 1024);
        let sent = super::for_plex(png.clone());
        assert!(sent.starts_with(&[0xFF, 0xD8]), "sent as JPEG");
        // a small one goes as it is
        let small = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
        assert_eq!(super::for_plex(small.clone()), small);
    }

    use super::placeholder_title;
    #[test]
    fn stand_in_titles() {
        for t in ["TBA", "tbd", " TBA ", "Episode 4", "Episode #12", "E04", "Chapter 3", "", "To Be Announced", "TBA."] {
            assert!(placeholder_title(t), "{t}");
        }
        for t in ["The Long Road Home", "Episode Four of Many", "One", "TBA Returns", "Pilot"] {
            assert!(!placeholder_title(t), "{t}");
        }
    }
}

#[cfg(test)]
mod carry_tests {
    use super::*;
    #[test]
    fn style_changes_reach_series_copies() {
        let mut old = CardOptions::default();
        old.values.insert("font_interline_spacing".into(), "0".into());
        old.values.insert("font_color".into(), "#FFFFFF".into());
        let mut new = old.clone();
        new.values.insert("font_interline_spacing".into(), "40".into());
        new.values.insert("font_kerning".into(), "1.5".into());
        new.values.insert("font_color".into(), "#FF0000".into());
        // a series that changed the colour itself keeps its colour but gets the spacing
        let mut series = old.clone();
        series.values.insert("font_color".into(), "#00FF00".into());
        let out = carry_style_change(&old, &new, &series);
        assert_eq!(out.values["font_interline_spacing"], "40");
        assert_eq!(out.values["font_kerning"], "1.5");
        assert_eq!(out.values["font_color"], "#00FF00");
    }
}
