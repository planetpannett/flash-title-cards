//! Settings, saved as settings.json in %APPDATA%\FlashTitleCards.
use crate::pipeline::CardOptions;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Set when settings.json is there but couldn't be opened, so these are only the defaults:
    /// they're never saved over the real ones.
    #[serde(skip)]
    pub not_loaded: Option<String>,
    // Plex
    pub plex_url: String,
    #[serde(with = "crate::secret")]
    pub plex_token: String,
    /// library section names to use (empty = every TV library)
    pub libraries: Vec<String>,

    // Sonarr
    pub sonarr_url: String,
    #[serde(with = "crate::secret")]
    pub sonarr_key: String,
    /// only show series Sonarr is monitoring
    pub sonarr_monitored_only: bool,

    // Artwork
    #[serde(with = "crate::secret")]
    pub tmdb_key: String,
    /// "plex" = Plex's episode frame first, "tmdb" = TMDB still first
    pub source_priority: String,
    /// When a card is made again: false = on the picture it already has, true = on a fresh one
    /// downloaded again
    pub fresh_pictures: bool,
    /// For one remake only (never saved): "imported" = the episode's imported card is the
    /// picture, "plex" = the picture Plex shows for the episode now
    #[serde(skip)]
    pub use_picture: String,

    // Cards
    pub output_dir: String,
    pub default_style: String,
    /// options for the default style (font, colours, style extras)
    pub default_options: CardOptions,
    /// Library page: the Plex library shown ("" = all)
    pub library_filter: String,
    /// Library page: "" = every series, "with" = series with cards, "without" = none yet
    pub cards_filter: String,
    /// style editor: draw the card again after every change
    pub editor_auto_redraw: bool,
    /// styles you've edited (text moved, colours, options), by style; a style that isn't here
    /// uses its own defaults
    pub style_options: std::collections::BTreeMap<String, CardOptions>,
    /// card designs saved under a name
    pub designs: Vec<crate::designs::Design>,
    /// "1920x1080" or "3200x1800"
    pub card_size: String,
    /// "jpg", "png" or "webp"
    pub card_format: String,
    pub quality: i64,
    /// "normal", "blur" or "grayscale" for episodes not watched yet
    pub unwatched_style: String,

    // Automation
    pub nightly: bool,
    /// "HH:MM"
    pub nightly_time: String,
    /// check Plex for new episodes (every `check_every` `check_unit`)
    pub hourly_check: bool,
    pub check_every: u32,
    /// "hours" or "mins"
    pub check_unit: String,
    /// make cards for the new episodes a check finds (only shows that already have cards)
    pub make_new_cards: bool,
    pub upload_straight_away: bool,
    /// don't make cards for episodes Plex calls TBA, TBD or "Episode 4" until the real title comes
    pub wait_for_title: bool,
    pub start_with_windows: bool,

    // Image engine
    pub use_own_imagemagick: bool,
    pub own_imagemagick: String,
    pub parallel_cards: usize,

    // Updates
    pub check_updates_on_launch: bool,

    // Text (1.6)
    /// the most of the card's width the title may take, as a percentage (30–40)
    pub text_area: f64,
    /// fit titles to the text area: next line, then smaller (and short titles a little bigger)
    pub fit_text: bool,
    /// a word too long for the text area may go past it (up to the card's edge) rather than the
    /// whole title being made smaller
    pub long_words_past_area: bool,

    // Plex uploads (1.6.2)
    /// send every card to Plex as a JPEG (the cards folder keeps the chosen format)
    pub plex_always_jpeg: bool,
    /// if Plex refuses a card, send it again once as a smaller JPEG
    pub plex_retry_jpeg: bool,
    /// keep the card from before a remake, so it can be put back
    pub keep_old_cards: bool,
    /// Sticker Cut's cut-outs on the graphics card (DirectML) rather than the processor
    pub cutout_on_gpu: bool,
    /// gradients saved with "Save this one" (from, to)
    pub gradient_presets: Vec<(String, String)>,
    /// put the title where the picture is quietest
    pub auto_spot: bool,
    /// "all", "sides" (left and right) or "bottom"
    pub auto_spot_places: String,
    /// the fade follows the title to its side
    pub auto_spot_fade: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            not_loaded: None,
            plex_url: "http://localhost:32400".into(),
            plex_token: String::new(),
            libraries: Vec::new(),
            sonarr_url: String::new(),
            sonarr_key: String::new(),
            sonarr_monitored_only: false,
            tmdb_key: String::new(),
            source_priority: "plex".into(),
            fresh_pictures: false,
            use_picture: String::new(),
            output_dir: default_output_dir(),
            default_style: "standard".into(),
            default_options: CardOptions::default(),
            library_filter: String::new(),
            cards_filter: String::new(),
            editor_auto_redraw: false,
            style_options: Default::default(),
            designs: Vec::new(),
            card_size: "1920x1080".into(),
            card_format: "jpg".into(),
            quality: 95,
            unwatched_style: "normal".into(),
            nightly: false,
            nightly_time: "03:00".into(),
            hourly_check: true,
            check_every: 1,
            check_unit: "hours".into(),
            make_new_cards: true,
            upload_straight_away: true,
            wait_for_title: true,
            start_with_windows: true,
            use_own_imagemagick: false,
            own_imagemagick: String::new(),
            parallel_cards: 4,
            check_updates_on_launch: true,
            text_area: 35.0,
            fit_text: true,
            long_words_past_area: false,
            plex_always_jpeg: false,
            plex_retry_jpeg: true,
            keep_old_cards: true,
            cutout_on_gpu: true,
            gradient_presets: Vec::new(),
            auto_spot: false,
            auto_spot_places: "all".into(),
            auto_spot_fade: true,
        }
    }
}

fn default_output_dir() -> String {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Pictures").join("Title Cards").display().to_string()
}

fn file() -> PathBuf {
    crate::paths::data_dir().join("settings.json")
}

/// The same as settings.json at the last save, for when that gets damaged.
fn second_copy(file: &Path) -> PathBuf {
    file.with_file_name("settings.backup.json")
}

impl Settings {
    pub fn load() -> Settings {
        Settings::load_from(&file())
    }

    fn load_from(file: &Path) -> Settings {
        let mut last = String::new();
        for attempt in 0..20 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            match std::fs::read_to_string(file) {
                Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
                    Ok(s) => return s,
                    // caught half-written, or damaged: a few more tries, then the second copy
                    Err(e) if attempt < 5 => last = e.to_string(),
                    Err(_) => {
                        let _ = std::fs::copy(file, file.with_file_name("settings.damaged.json"));
                        let second = std::fs::read_to_string(second_copy(file)).ok();
                        return second.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                    }
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Settings::default(),
                Err(e) => last = e.to_string(),
            }
        }
        Settings { not_loaded: Some(last), ..Default::default() }
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&file())
    }

    fn save_to(&self, file: &Path) -> Result<(), String> {
        if let Some(why) = &self.not_loaded {
            return Err(format!(
                "your settings couldn't be opened when Flash Title Cards started ({why}), so nothing was saved over them – close it and open it again"
            ));
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let swap_in = |target: &Path| -> std::io::Result<()> {
            let tmp = target.with_extension("json.tmp");
            std::fs::write(&tmp, &json)?;
            // (a file can't be replaced in the moment another part of the app is reading it)
            let mut r = std::fs::rename(&tmp, target);
            for _ in 0..10 {
                if r.is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
                r = std::fs::rename(&tmp, target);
            }
            r
        };
        swap_in(file).map_err(|e| format!("couldn't save settings ({e})"))?;
        let _ = swap_in(&second_copy(file));
        Ok(())
    }

    pub fn plex_ready(&self) -> bool {
        !self.plex_url.trim().is_empty() && !self.plex_token.trim().is_empty()
    }

    pub fn magick_exe(&self) -> Option<PathBuf> {
        if self.use_own_imagemagick && !self.own_imagemagick.trim().is_empty() {
            return Some(PathBuf::from(self.own_imagemagick.trim()));
        }
        let bundled = crate::paths::bundled_magick();
        if bundled.exists() {
            return Some(bundled);
        }
        if cfg!(windows) {
            Some(PathBuf::from("convert.exe"))
        } else {
            None // plain `convert` from PATH
        }
    }

    pub fn card_env(&self) -> crate::cards::Env {
        crate::cards::Env {
            assets: crate::paths::for_magick(&crate::paths::assets_dir()),
            card_dimensions: self.card_size.clone(),
            quality: self.quality.clamp(1, 100),
            temp_dir: crate::paths::for_magick(&crate::paths::temp_dir()),
        }
    }

    /// How often to check Plex for new episodes, in seconds (at least 5 minutes)
    pub fn check_secs(&self) -> i64 {
        let n = self.check_every.max(1) as i64;
        let secs = if self.check_unit == "mins" { n * 60 } else { n * 3600 };
        secs.max(300)
    }

    /// "every hour", "every 3 hours", "every 30 minutes"
    pub fn check_every_text(&self) -> String {
        let n = self.check_every.max(1);
        let mins = self.check_unit == "mins";
        match (n, mins) {
            (1, false) => "every hour".into(),
            (n, false) => format!("every {n} hours"),
            (n, true) => format!("every {} minutes", n.max(5)),
        }
    }

    /// The time the nightly run starts, as (hour, minute)
    pub fn nightly_hm(&self) -> (u32, u32) {
        let mut it = self.nightly_time.split(':').map(|p| p.trim().parse::<u32>().unwrap_or(0));
        let h = it.next().unwrap_or(3).min(23);
        let m = it.next().unwrap_or(0).min(59);
        (h, m)
    }
}

impl Settings {
    /// The options a style is used with when a series has none of its own: your edits to it, or
    /// (for the default style, from before styles could be edited) the default options.
    pub fn options_for_style(&self, style: &str) -> CardOptions {
        if let Some(o) = self.style_options.get(style) {
            return o.clone();
        }
        if style == self.default_style {
            return self.default_options.clone();
        }
        CardOptions::default()
    }

    /// Save edits to a style (all-default options take the style back to how it came)
    pub fn set_style_options(&mut self, style: &str, opts: CardOptions) {
        if opts == CardOptions::default() {
            self.style_options.remove(style);
        } else {
            self.style_options.insert(style.to_string(), opts.clone());
        }
        if style == self.default_style {
            self.default_options = opts;
        }
    }
}


#[cfg(test)]
mod keep_tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("flash-title-cards-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn damaged_settings_come_back_from_the_second_copy() {
        let d = folder("damaged");
        let file = d.join("settings.json");
        Settings { plex_token: "my-token".into(), ..Default::default() }.save_to(&file).unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("my-token"));
        std::fs::write(&file, "{\"plex_url\": ").unwrap();
        assert_eq!(Settings::load_from(&file).plex_token, "my-token");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn locked_settings_are_never_saved_over() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = folder("locked");
        let file = d.join("settings.json");
        Settings { plex_token: "my-token".into(), ..Default::default() }.save_to(&file).unwrap();
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
        let s = Settings::load_from(&file);
        assert!(s.not_loaded.is_some());
        drop(lock);
        assert!(s.save_to(&file).is_err());
        assert_eq!(Settings::load_from(&file).plex_token, "my-token");
        let _ = std::fs::remove_dir_all(&d);
    }
}
