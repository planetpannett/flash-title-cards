//! The pictures Plex shows for episodes right now (their current title cards), fetched only
//! for the episodes on screen, small, and kept on disk so each one is downloaded once.
use crate::clients::plex::Plex;
use crate::settings::Settings;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

pub struct PlexThumbs {
    requested: HashSet<PathBuf>,
    jobs: Sender<(PathBuf, String)>,
}

fn folder() -> PathBuf {
    let d = crate::paths::data_dir().join("plex-thumbs");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn hash(s: &str) -> u64 {
    // FNV-1a: the thumb address changes when Plex's picture changes
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl PlexThumbs {
    pub fn new(ctx: &egui::Context) -> PlexThumbs {
        let (jobs, rx) = channel::<(PathBuf, String)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..3 {
            let (rx, ctx) = (rx.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let next = rx.lock().ok().and_then(|r| r.recv().ok());
                let Some((file, thumb)) = next else { break };
                let s = Settings::load();
                if !s.plex_ready() {
                    continue;
                }
                let plex = Plex::new(&s.plex_url, &s.plex_token);
                // a 640-wide copy made by Plex, so a season loads quickly
                let small = format!("/photo/:/transcode?width=640&height=360&minSize=1&upscale=1&url={}", encode(&thumb));
                let bytes = plex.image(&small).or_else(|_| plex.image(&thumb));
                if let Ok(b) = bytes {
                    if image::load_from_memory(&b).is_ok() {
                        let tmp = file.with_extension("part");
                        if std::fs::write(&tmp, &b).is_ok() {
                            let _ = std::fs::rename(&tmp, &file);
                        }
                    }
                }
                ctx.request_repaint();
            });
        }
        PlexThumbs { requested: HashSet::new(), jobs }
    }

    /// The episode's current Plex picture, if it's been fetched; asks for it otherwise.
    pub fn get(&mut self, episode_key: &str, thumb: &str) -> Option<PathBuf> {
        if thumb.is_empty() {
            return None;
        }
        let file = folder().join(format!("{}-{:016x}.jpg", crate::paths::safe_name(episode_key), hash(thumb)));
        if file.exists() {
            return Some(file);
        }
        if self.requested.insert(file.clone()) {
            let _ = self.jobs.send((file, thumb.to_string()));
        }
        None
    }
}
