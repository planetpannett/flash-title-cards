//! What the app remembers about your shows: the Plex shows and episodes it last saw, each
//! series' chosen style, and the cards it has made. Saved as library.json.
use crate::pipeline::CardOptions;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Episode {
    pub key: String,
    pub season: i64,
    pub episode: i64,
    pub absolute: Option<i64>,
    pub title: String,
    pub thumb: String,
    pub watched: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Series {
    pub key: String,
    pub title: String,
    pub year: Option<i64>,
    pub library: String,
    pub tmdb_id: Option<i64>,
    pub tvdb_id: Option<i64>,
    pub logo: String,
    pub thumb: String,
    pub episodes: Vec<Episode>,
}

impl Series {
    pub fn full_name(&self) -> String {
        match self.year {
            Some(y) => format!("{} ({y})", self.title),
            None => self.title.clone(),
        }
    }
    pub fn seasons(&self) -> Vec<i64> {
        let mut s: Vec<i64> = self.episodes.iter().map(|e| e.season).collect();
        s.sort();
        s.dedup();
        // specials last
        if s.first() == Some(&0) {
            s.remove(0);
            s.push(0);
        }
        s
    }
    pub fn season_max(&self, season: i64) -> i64 {
        self.episodes.iter().filter(|e| e.season == season).map(|e| e.episode).max().unwrap_or(0)
    }
}

/// A series' own choices (None = use the defaults from Settings)
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SeriesConfig {
    pub style: Option<String>,
    pub options: Option<CardOptions>,
    pub disabled: bool,
    /// the design the series was given (its own copy, to put back)
    pub design: Option<crate::designs::KeptDesign>,
    /// options for single episodes, on top of the series' (episode key → options)
    #[serde(default)]
    pub episode_options: std::collections::BTreeMap<String, CardOptions>,
    /// Same title size on every episode: "match" (the size the episode that needs the smallest
    /// has) or a percentage ("90"); None = each card sized on its own
    #[serde(default)]
    pub size_lock: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CardRecord {
    pub file: String,
    /// unix seconds
    pub made: i64,
    pub uploaded: bool,
    /// fingerprint of the style and options used, so changed settings remake the card
    pub fingerprint: String,
    /// "normal", "blur" or "grayscale"
    pub look: String,
    pub source: String,
    /// brought in with Import cards; `keep` = not replaced by made cards (until made again by hand)
    pub imported: bool,
    pub keep: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub series: Vec<Series>,
    pub config: BTreeMap<String, SeriesConfig>,
    /// keyed by the episode's Plex rating key
    pub cards: BTreeMap<String, CardRecord>,
    /// unix seconds of the last Plex refresh
    pub refreshed: i64,
    /// the card each episode had before it was last made again (Put the old card back)
    pub old_cards: BTreeMap<String, OldCard>,
}

/// A card kept from before a remake: its record and where its file is kept
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OldCard {
    pub record: CardRecord,
    pub stored: String,
}

static LOCK: Mutex<()> = Mutex::new(());

fn file() -> PathBuf {
    crate::paths::data_dir().join("library.json")
}

/// Held while the library is read, changed and saved, so the window and the tray part don't
/// save over each other's changes (a lock file both of them respect).
struct FileLock(PathBuf);

impl FileLock {
    fn take() -> FileLock {
        let path = crate::paths::data_dir().join("library.lock");
        for _ in 0..200 {
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return FileLock(path),
                Err(_) => {
                    // left behind by a part of the app that stopped mid-save
                    let stale = std::fs::metadata(&path)
                        .and_then(|m| m.modified())
                        .map(|t| t.elapsed().map(|d| d.as_secs() > 15).unwrap_or(false))
                        .unwrap_or(false);
                    if stale {
                        let _ = std::fs::remove_file(&path);
                        continue;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            }
        }
        FileLock(PathBuf::new())
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

fn backup() -> PathBuf {
    crate::paths::data_dir().join("library.backup.json")
}

/// Read library.json. The window and the tray part both save it, and on Windows a file being
/// replaced can't be read for a moment, so a failed read is tried again. If it still can't be
/// read, this says so – it never pretends the library is empty, which would wipe every card
/// record the next time something is saved.
fn read() -> Result<Library, String> {
    let mut last = String::new();
    for attempt in 0..12 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        match std::fs::read_to_string(file()) {
            Ok(text) => match serde_json::from_str::<Library>(&text) {
                Ok(lib) => return Ok(lib),
                Err(e) => last = format!("library.json couldn't be read ({e})"),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // never saved yet – or lost: fall back to the copy kept on the last good save
                return Ok(read_backup().unwrap_or_default());
            }
            Err(e) => last = format!("library.json couldn't be read ({e})"),
        }
    }
    // the file is there but unreadable: use the backup if there is one
    read_backup().ok_or(last)
}

fn read_backup() -> Option<Library> {
    std::fs::read_to_string(backup()).ok().and_then(|t| serde_json::from_str(&t).ok())
}

impl Library {
    pub fn load() -> Library {
        let _g = LOCK.lock();
        read().unwrap_or_default()
    }

    fn save_inner(&self) -> Result<(), String> {
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        let tmp = file().with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, &json).map_err(|e| format!("couldn't save the library ({e})"))?;
        let mut last = None;
        for attempt in 0..12 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            match std::fs::rename(&tmp, file()) {
                Ok(()) => {
                    last = None;
                    break;
                }
                Err(e) => last = Some(e),
            }
        }
        if let Some(e) = last {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("couldn't save the library ({e})"));
        }
        // a second copy, for when library.json is lost or can't be read
        if !self.cards.is_empty() || !self.config.is_empty() {
            let btmp = backup().with_extension(format!("json.{}.tmp", std::process::id()));
            if std::fs::write(&btmp, &json).is_ok() && std::fs::rename(&btmp, backup()).is_err() {
                let _ = std::fs::remove_file(&btmp);
            }
        }
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let _g = LOCK.lock();
        let _f = FileLock::take();
        self.save_inner()
    }

    /// Re-read, change and save in one go (other parts of the app may have saved meanwhile).
    /// If the saved library can't be read, nothing is changed: saving over it would lose the
    /// records of every card made.
    pub fn update(f: impl FnOnce(&mut Library)) -> Result<Library, String> {
        let _g = LOCK.lock();
        let _f = FileLock::take();
        let mut lib = read()?;
        f(&mut lib);
        lib.save_inner()?;
        Ok(lib)
    }

    pub fn find(&self, key: &str) -> Option<&Series> {
        self.series.iter().find(|s| s.key == key)
    }

    pub fn config_for(&self, key: &str) -> SeriesConfig {
        self.config.get(key).cloned().unwrap_or_default()
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
