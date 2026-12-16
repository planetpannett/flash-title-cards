//! Loads card pictures off the UI thread and keeps them as small textures.
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::SystemTime;

type Key = (PathBuf, Option<SystemTime>);

pub struct Images {
    textures: HashMap<PathBuf, (Option<SystemTime>, TextureHandle)>,
    pending: HashSet<Key>,
    failed: HashSet<Key>,
    tx: Sender<(Key, Option<ColorImage>)>,
    rx: Receiver<(Key, Option<ColorImage>)>,
    jobs: Sender<(Key, u32)>,
    /// When each loaded picture's file was last looked at
    checked: HashMap<PathBuf, std::time::Instant>,
}

fn decode(path: &Path, max_w: u32) -> Option<ColorImage> {
    let img = image::open(path).ok()?;
    let img = if img.width() > max_w { img.thumbnail(max_w, max_w * 2) } else { img };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

impl Images {
    pub fn new(ctx: &egui::Context) -> Images {
        let (tx, rx) = channel();
        let (jobs, job_rx) = channel::<(Key, u32)>();
        let job_rx = std::sync::Arc::new(std::sync::Mutex::new(job_rx));
        for _ in 0..3 {
            let (job_rx, tx, ctx) = (job_rx.clone(), tx.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let next = job_rx.lock().ok().and_then(|r| r.recv().ok());
                let Some((key, w)) = next else { break };
                let img = decode(&key.0, w);
                let _ = tx.send((key, img));
                ctx.request_repaint();
            });
        }
        Images { textures: HashMap::new(), pending: HashSet::new(), failed: HashSet::new(), tx, rx, jobs, checked: HashMap::new() }
    }

    /// Collect finished loads (call once a frame)
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((key, img)) = self.rx.try_recv() {
            self.pending.remove(&key);
            match img {
                Some(img) => {
                    let tex = ctx.load_texture(key.0.display().to_string(), img, TextureOptions::LINEAR);
                    self.textures.insert(key.0.clone(), (key.1, tex));
                }
                None => {
                    self.failed.insert(key);
                }
            }
        }
        let _ = &self.tx;
    }

    /// The texture for a file, if loaded; starts loading it otherwise. Reloads when the file
    /// changes.
    pub fn get(&mut self, path: &Path, max_w: u32) -> Option<TextureHandle> {
        // a loaded picture's file is looked at again at most every 2 seconds, not every frame
        if let (Some((_, tex)), Some(at)) = (self.textures.get(path), self.checked.get(path)) {
            if at.elapsed() < std::time::Duration::from_secs(2) {
                return Some(tex.clone());
            }
        }
        let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        self.checked.insert(path.to_path_buf(), std::time::Instant::now());
        mtime?;
        let key = (path.to_path_buf(), mtime);
        if let Some((t, tex)) = self.textures.get(path) {
            if *t == mtime {
                return Some(tex.clone());
            }
        }
        if !self.pending.contains(&key) && !self.failed.contains(&key) {
            self.pending.insert(key.clone());
            let _ = self.jobs.send((key, max_w));
        }
        // show the old picture until the new one is ready
        self.textures.get(path).map(|(_, t)| t.clone())
    }

    pub fn forget(&mut self, path: &Path) {
        self.textures.remove(path);
        self.checked.remove(path);
    }
}

/// The style example pictures (TitleCardMaker's 34 and Flash Title Cards' own), built into the app
pub fn style_example(name: &str) -> Option<&'static [u8]> {
    STYLE_EXAMPLES.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

macro_rules! examples {
    ($($name:literal),* $(,)?) => {
        const STYLE_EXAMPLES: &[(&str, &[u8])] = &[
            $( ($name, include_bytes!(concat!("../../assets/styles/", $name))), )*
        ];
    };
}

examples!(
    "accent_word.webp",
    "anime.webp",
    "anime_fade.webp",
    "banner.webp",
    "big_number.webp",
    "bold_fade.webp",
    "bracketed.webp",
    "calligraphy.webp",
    "cascade.webp",
    "cinema.webp",
    "circle_window.webp",
    "comic_book.webp",
    "corner_title.webp",
    "cutout.webp",
    "dictionary.webp",
    "distressed.webp",
    "divider.webp",
    "ember.webp",
    "fade.webp",
    "field_report.webp",
    "film_still.webp",
    "formula.webp",
    "frame.webp",
    "framed_strip.webp",
    "glass_pill.webp",
    "graph.webp",
    "highlighter.webp",
    "inset.webp",
    "kicker.webp",
    "landscape.webp",
    "logo.webp",
    "logo_magazine.webp",
    "lowercase_hand.webp",
    "marvel.webp",
    "metallic.webp",
    "mixed_serif.webp",
    "music.webp",
    "negative_space.webp",
    "neon.webp",
    "notification.webp",
    "olivier.webp",
    "overline.webp",
    "paper_frame.webp",
    "poster.webp",
    "red_grit.webp",
    "roman.webp",
    "score.webp",
    "shape.webp",
    "simple_bold.webp",
    "skeleton_crew.webp",
    "slab_serif.webp",
    "snapshot.webp",
    "soft_lowercase.webp",
    "spaced_stack.webp",
    "speed_italic.webp",
    "spelled_out.webp",
    "split_panel.webp",
    "stacked.webp",
    "standard.webp",
    "star_wars.webp",
    "sticker.webp",
    "sticker_cut.webp",
    "striped.webp",
    "symbol_tag.webp",
    "textless.webp",
    "tinted_frame.webp",
    "tinted_glass.webp",
    "typewriter.webp",
    "vhs.webp",
    "white_border.webp",
    "wide_spaced.webp",
    "worn_stamp.webp",
);

/// Decodes every built-in style example on a thread of its own (started with the app), so
/// opening Card styles never waits for them; each arrives as (file name, picture)
pub fn decode_examples(ctx: &egui::Context) -> Receiver<(String, ColorImage)> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        for (name, bytes) in STYLE_EXAMPLES {
            if let Ok(img) = image::load_from_memory(bytes) {
                let img = img.to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                if tx.send((name.to_string(), ColorImage::from_rgba_unmultiplied(size, img.as_raw()))).is_err() {
                    return;
                }
            }
        }
        ctx.request_repaint();
    });
    rx
}
