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
}

static LOCK: Mutex<()> = Mutex::new(());

fn file() -> PathBuf {
    crate::paths::data_dir().join("library.json")
}

impl Library {
    pub fn load() -> Library {
        let _g = LOCK.lock();
        std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save_inner(&self) -> Result<(), String> {
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        let tmp = file().with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, json).map_err(|e| format!("couldn't save the library ({e})"))?;
        std::fs::rename(&tmp, file()).map_err(|e| format!("couldn't save the library ({e})"))
    }

    pub fn save(&self) -> Result<(), String> {
        let _g = LOCK.lock();
        self.save_inner()
    }

    /// Re-read, change and save in one go (other parts of the app may have saved meanwhile).
    pub fn update(f: impl FnOnce(&mut Library)) -> Result<Library, String> {
        let _g = LOCK.lock();
        let mut lib: Library =
            std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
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
