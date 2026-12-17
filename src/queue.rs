//! The queue: jobs to run one after another (make a series' missing cards, remake a season,
//! redo one card on another side, upload, undo a series…). Kept in queue.json in the data
//! folder so it survives closing the app.
use crate::engine::{self, Scope, Shared, What};
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Job {
    /// make cards: `season` None = the whole series; `episodes` empty = all of them
    Make { series: String, season: Option<i64>, episodes: Vec<String>, remake: bool },
    Upload { series: String },
    /// make these cards again on fresh pictures (downloaded again)
    MakeFresh { series: String, episodes: Vec<String> },
    /// make these cards again on another picture: "imported" (their imported cards) or "plex"
    /// (what Plex shows now)
    MakeFrom { series: String, episodes: Vec<String>, from: String },
    /// remake one card with its writing on a side
    Redo { series: String, episode: String, side: String },
    /// take a series' cards off (and put Plex's pictures back)
    UndoSeries { series: String },
    /// upload these episodes' cards
    UploadEpisodes { series: String, episodes: Vec<String> },
    /// reset these cards (the title from Plex again, made again)
    Reset { series: String, episodes: Vec<String> },
    /// undo these cards (Plex's own pictures back)
    Undo { episodes: Vec<String> },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: u64,
    /// "Northern Lights"
    pub title: String,
    /// "Make missing cards"
    pub what: String,
    pub job: Job,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Queue {
    pub waiting: Vec<Item>,
    pub paused: bool,
    /// finished jobs, newest first (not saved)
    #[serde(skip)]
    pub done: Vec<(Item, String)>,
    #[serde(skip)]
    pub running: Option<Item>,
    pub next_id: u64,
}

fn file() -> std::path::PathBuf {
    crate::paths::data_dir().join("queue.json")
}

impl Queue {
    pub fn load() -> Queue {
        std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(file(), t);
        }
    }

    pub fn add(&mut self, title: &str, what: &str, job: Job) {
        // the same job waiting already is left as it is
        if self.waiting.iter().any(|i| i.job == job) {
            return;
        }
        self.next_id += 1;
        self.waiting.push(Item { id: self.next_id, title: title.into(), what: what.into(), job });
        self.save();
    }

    pub fn remove(&mut self, id: u64) {
        self.waiting.retain(|i| i.id != id);
        self.save();
    }

    pub fn move_by(&mut self, id: u64, by: i64) {
        if let Some(i) = self.waiting.iter().position(|x| x.id == id) {
            let j = (i as i64 + by).clamp(0, self.waiting.len() as i64 - 1) as usize;
            let it = self.waiting.remove(i);
            self.waiting.insert(j, it);
            self.save();
        }
    }

    /// The next job to run, taken off the list
    pub fn take_next(&mut self) -> Option<Item> {
        if self.paused || self.waiting.is_empty() {
            return None;
        }
        let it = self.waiting.remove(0);
        self.save();
        Some(it)
    }
}

/// Run one job (on the background thread)
pub fn run(s: &Settings, job: &Job, p: &Shared, cancel: &AtomicBool) {
    match job {
        Job::Make { series, season, episodes, remake } => {
            let scope = if !episodes.is_empty() {
                Scope::Episodes(series.clone(), episodes.clone())
            } else if let Some(n) = season {
                Scope::Season(series.clone(), *n)
            } else {
                Scope::Series(series.clone())
            };
            engine::run_batch(s, scope, if *remake { What::Remake } else { What::Missing }, p, cancel);
        }
        Job::MakeFresh { series, episodes } => {
            let mut s = s.clone();
            s.fresh_pictures = true;
            engine::run_batch(&s, Scope::Episodes(series.clone(), episodes.clone()), What::Remake, p, cancel);
        }
        Job::MakeFrom { series, episodes, from } => {
            let mut s = s.clone();
            s.use_picture = from.clone();
            engine::run_batch(&s, Scope::Episodes(series.clone(), episodes.clone()), What::Remake, p, cancel);
        }
        Job::Upload { series } => engine::run_batch(s, Scope::Series(series.clone()), What::Upload, p, cancel),
        Job::UploadEpisodes { series, episodes } => engine::run_batch(s, Scope::Episodes(series.clone(), episodes.clone()), What::Upload, p, cancel),
        Job::Reset { series, episodes } => {
            for e in episodes {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let line = match engine::reset_episode(s, series, e) {
                    Ok(t) => format!("Reset the card for \"{t}\""),
                    Err(err) => format!("Couldn't reset a card: {err}"),
                };
                engine::log(p, line);
            }
        }
        Job::Undo { episodes } => {
            let mut n = 0;
            for e in episodes {
                match engine::undo_episode(s, e) {
                    Ok(()) => n += 1,
                    Err(err) => engine::log(p, format!("Couldn't undo a card: {err}")),
                }
            }
            engine::log(p, format!("Undid {n} card{}", if n == 1 { "" } else { "s" }));
        }
        Job::Redo { series, episode, side } => {
            let line = match crate::ui::redo_on_side(s, series, episode, side) {
                Ok(()) => format!("Redid the card at the {}", crate::ui::position::describe(side)),
                Err(e) => format!("Couldn't redo the card: {e}"),
            };
            engine::log(p, line);
        }
        Job::UndoSeries { series } => {
            let line = match engine::undo_series(s, series, p, cancel) {
                Ok(n) => format!("Undid {n} card{}", if n == 1 { "" } else { "s" }),
                Err(e) => format!("Couldn't undo the series: {e}"),
            };
            engine::log(p, line);
        }
    }
}
