//! The window: Library, Card styles, Settings and About, as in the approved mock-up.
pub mod images;
mod designs_ui;
mod cut_check;
mod cutout_edit;
mod editor_page;
mod fonts;
pub mod position;
mod psd_ui;
mod shape_picker;
mod plex_thumbs;
mod library_page;
mod settings_page;
mod styles_page;
pub mod theme;

use crate::engine::{self, Progress, Shared, Status};
use crate::library::Library;
use crate::pipeline::CardOptions;
use crate::settings::Settings;
use crate::update;
use egui::{pos2, vec2, Align2, Color32, FontId, RichText, Rounding, Sense, Stroke};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use theme::*;

/// Short rows and smaller text for a right-click menu (or one of its side menus)
pub fn compact_menu(ui: &mut egui::Ui, width: f32) {
    let st = ui.style_mut();
    st.spacing.item_spacing.y = 0.0;
    st.spacing.button_padding = vec2(10.0, 3.0);
    st.spacing.interact_size.y = 24.0;
    st.spacing.menu_margin = egui::Margin::same(4.0);
    for (ts, size) in [(egui::TextStyle::Button, 13.0), (egui::TextStyle::Body, 13.0)] {
        if let Some(f) = st.text_styles.get_mut(&ts) {
            f.size = size;
        }
    }
    ui.set_min_width(width);
    ui.set_max_width(width + 40.0);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Library,
    Styles,
    Settings,
    About,
    /// the style editor (opened from Card styles)
    Editor,
}

pub struct App {
    pub settings: Settings,
    pub draft: Settings,
    pub lib: Library,
    pub page: Page,
    pub selected: Option<String>,
    /// the episode the previews (and Move text) use, when one was picked; else the series' first
    pub preview_ep: Option<String>,
    pub season: Option<i64>,
    pub search: String,
    pub images: images::Images,
    pub plex_thumbs: plex_thumbs::PlexThumbs,
    pub examples: HashMap<String, egui::TextureHandle>,
    /// Style examples still being decoded in the background
    example_rx: Option<std::sync::mpsc::Receiver<(String, egui::ColorImage)>>,
    pub icon: Option<egui::TextureHandle>,
    pub progress: Shared,
    pub cancel: Arc<AtomicBool>,
    pub worker: Option<std::thread::JoinHandle<()>>,
    pub seen_generation: u64,
    pub outside: Option<Progress>,
    pub last_status_read: Instant,
    pub toast: Option<(String, bool, Instant)>,
    pub log_open: bool,
    // Library page
    pub series_dialog: Option<String>,
    // Card styles page
    pub style_sel: String,
    pub style_opts: HashMap<String, CardOptions>,
    pub style_search: String,
    pub preview: Arc<Mutex<PreviewState>>,
    pub preview_wanted: Option<Instant>,
    pub apply_dialog: Option<ApplyDialog>,
    /// Series style: the worked-out series title size (series key, result when ready)
    /// Check cut-outs (a series' grid of cut-outs)
    pub cut_check: Option<cut_check::CutCheck>,
    /// "Put the style on imported cards": (series, upload them after)
    pub style_imported: Option<(String, bool)>,
    pub size_probe: Option<(String, String, std::sync::Arc<std::sync::Mutex<Option<Option<(f64, String)>>>>)>,
    pub editor: Option<editor_page::Editor>,
    /// every card's status and each series' counts, worked out once (not every frame)
    pub cache: StatusCache,
    lib_version: u64,
    reload_lib: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Library page: show one Plex library ("" = all)
    pub lib_filter: String,
    /// Library page: "" / "with" / "without" cards
    pub cards_filter: String,
    /// a series' card style, copied to paste onto another series
    pub style_clip: Option<StyleClip>,
    /// the "Paste a style from text" box, when open
    pub paste_text: Option<String>,
    pub paste_target: Option<String>,
    /// a card design copied, to paste on another series
    pub design_clip: Option<designs_ui::DesignClip>,
    /// the "Copy card design…" box, when open
    pub copy_dialog: Option<designs_ui::CopyDialog>,
    /// the saved designs box on the Card styles page
    pub designs_open: bool,
    /// the Import PSD box, when open
    pub psd_dialog: Option<psd_ui::PsdDialog>,
    /// a Text position being worked out: (style, side, result)
    /// Import cards: the dialog, while it's open
    pub import: Option<ImportDialog>,
    /// episodes ticked in the library (their series), the last one clicked (for Shift), and
    /// the ticked episodes waiting for a style or a design to be picked
    pub ep_sel: Vec<String>,
    pub ep_sel_series: String,
    pub ep_anchor: Option<String>,
    pub pick_for: Option<(String, Vec<String>, bool)>,
    /// Reset to default: the style waiting for a yes, and the options before a reset (Undo)
    pub style_reset_confirm: Option<String>,
    pub style_reset_undo: Option<(String, CardOptions)>,
    /// statuses being worked out in the background
    pub cache_job: Option<std::sync::mpsc::Receiver<StatusCache>>,
    /// for waking the window from background work
    pub ctx: Option<egui::Context>,
    /// the library needs reading again / is being read / when it was last read
    pub lib_dirty: bool,
    pub lib_loading: Option<std::sync::mpsc::Receiver<Library>>,
    pub last_lib_load: Instant,
    /// jobs to run one after another
    pub queue: crate::queue::Queue,
    pub queue_open: bool,
    pub position_job: Option<(String, String, std::sync::Arc<std::sync::Mutex<Option<Result<crate::pipeline::CardOptions, String>>>>)>,
    // Settings page
    pub plex_sections: Vec<String>,
    pub pending_sections: Option<Arc<Mutex<Option<Vec<String>>>>>,
    pub tests: Arc<Mutex<HashMap<&'static str, (bool, String)>>>,
    pub magick_version: Arc<Mutex<Option<String>>>,
    // Updates
    pub update: Arc<Mutex<update::State>>,
}

/// Every card's status and each series' counts
fn work_out_statuses(settings: &Settings, lib: &Library, stamp: u64) -> StatusCache {
    let mut c = StatusCache { stamp, at: Some(Instant::now()), ..Default::default() };
    for series in &lib.series {
        let cfg = lib.config_for(&series.key);
        let started = cfg.style.is_some();
        let mut n = SeriesCounts { total: series.episodes.len(), ..Default::default() };
        for ep in &series.episodes {
            let st = crate::engine::status(settings, lib, series, ep);
            match st {
                Status::Created => {
                    n.made += 1;
                    n.unuploaded += 1;
                }
                Status::Uploaded => n.made += 1,
                Status::Outdated => {
                    n.made += 1;
                    n.old += 1;
                }
                Status::Missing => n.missing += 1,
                Status::Waiting => n.waiting += 1,
            }
            c.eps.insert(ep.key.clone(), st);
        }
        // Continue: a series with a remembered style, or with cards made before
        if started || series.episodes.iter().any(|e| lib.cards.contains_key(&e.key)) {
            n.new = n.missing;
        }
        c.series.insert(series.key.clone(), n);
    }
    c
}

/// Import cards: the pictures found and where each goes
pub struct ImportDialog {
    pub series: String,
    pub from: String,
    pub files: Vec<crate::import::Found>,
    /// the episode each goes to (None = left out)
    pub assign: Vec<Option<String>>,
    /// a picture for an episode that already has a card: replace it
    pub replace: Vec<bool>,
    pub default_season: i64,
    pub upload: bool,
    pub keep: bool,
    pub make_rest: bool,
    /// they're pictures to put a style on, not finished cards
    pub as_pictures: bool,
    /// the style to make them in (None = the series' own style)
    pub style: Option<String>,
}

impl ImportDialog {
    pub fn new(series: &crate::library::Series, from: &std::path::Path, files: Vec<crate::import::Found>) -> ImportDialog {
        let default_season = series.episodes.iter().map(|e| e.season).find(|s| *s > 0).unwrap_or(1);
        let assign: Vec<Option<String>> = files.iter().map(|f| crate::import::episode_for(series, f, default_season)).collect();
        let n = files.len();
        // two pictures for one episode: the first is used
        let mut seen = std::collections::HashSet::new();
        let assign = assign.into_iter().map(|a| a.filter(|k| seen.insert(k.clone()))).collect();
        ImportDialog {
            series: series.key.clone(),
            from: from.display().to_string(),
            files,
            assign,
            replace: vec![true; n],
            default_season,
            upload: true,
            keep: true,
            make_rest: false,
            as_pictures: false,
            style: None,
        }
    }
}

/// Card statuses and series counts, worked out once
#[derive(Default)]
pub struct StatusCache {
    stamp: u64,
    at: Option<Instant>,
    eps: HashMap<String, Status>,
    series: HashMap<String, SeriesCounts>,
}

#[derive(Default, Clone, Copy)]
pub struct SeriesCounts {
    pub total: usize,
    /// cards made (out of date ones too)
    pub made: usize,
    /// made with other settings: will be remade
    pub old: usize,
    pub missing: usize,
    /// made but not uploaded yet
    pub unuploaded: usize,
    /// what Continue makes
    pub new: usize,
    /// no card yet: Plex only has a stand-in title
    pub waiting: usize,
}

/// A card style copied from a series
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct StyleClip {
    #[serde(rename = "flash_title_cards_style")]
    pub style: String,
    pub options: CardOptions,
    #[serde(default)]
    pub from: String,
}

/// "Use this style for…": the series ticked and what to do
#[derive(Clone)]
pub struct ApplyDialog {
    pub chosen: BTreeSet<String>,
    /// library shown in the list ("" = all)
    pub filter: String,
    /// new episodes get the style automatically (the series stays in automatic runs)
    pub remember: bool,
    pub make_now: bool,
}

impl ApplyDialog {
    pub fn new(start_with: Option<String>) -> ApplyDialog {
        ApplyDialog { chosen: start_with.into_iter().collect(), filter: String::new(), remember: true, make_now: true }
    }
}

#[derive(Default)]
pub struct PreviewState {
    pub busy: bool,
    pub file: Option<PathBuf>,
    pub style: String,
    pub error: Option<String>,
}

/// Remake one card with its writing on a side ("" = as the series has it), and keep that side
/// for the episode
pub fn redo_on_side(s: &Settings, series_key: &str, ep_key: &str, side: &str) -> Result<(), String> {
    let lib = Library::load();
    let series = lib.find(series_key).cloned().ok_or("series not found")?;
    let ep = series.episodes.iter().find(|e| e.key == ep_key).cloned().ok_or("episode not found")?;
    let cfg = lib.config_for(series_key);
    let (style, base) = crate::engine::style_and_options(s, &cfg);
    let over = if side.is_empty() {
        None
    } else {
        let placed = position::place(s, &style, &base, Some((&series, &ep)), side, "redo")?;
        let mut o = crate::pipeline::CardOptions::default();
        for (k, v) in &placed.values {
            if k.starts_with("ftc_") || k == "fade_side" {
                o.values.insert(k.clone(), v.clone());
            }
        }
        // series moves the side replaced are switched off for this episode
        for k in base.values.keys() {
            if k.starts_with("ftc_") && (k.ends_with("_x") || k.ends_with("_y")) && !o.values.contains_key(k) {
                o.values.insert(k.clone(), "0".into());
            }
        }
        Some(o)
    };
    Library::update(|l| {
        let c = l.config.entry(series_key.to_string()).or_default();
        match &over {
            Some(o) => {
                c.episode_options.insert(ep_key.to_string(), o.clone());
            }
            None => {
                c.episode_options.remove(ep_key);
            }
        }
    })?;
    let was_uploaded = lib.cards.get(ep_key).map(|c| c.uploaded).unwrap_or(false);
    crate::engine::make_episode(s, &series, &ep, was_uploaded || s.upload_straight_away)?;
    Ok(())
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        setup(&cc.egui_ctx);
        let mut settings = Settings::load();
        let retired = crate::engine::retire_snapshot(&mut settings);
        crate::cutout::rt::set_gpu(settings.cutout_on_gpu);
        let lib_filter = settings.library_filter.clone();
        let cards_filter = settings.cards_filter.clone();
        let lib = Library::load();
        // cards in the cards folder the library has lost track of are taken back in
        let reload_lib = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        {
            let s = settings.clone();
            let flag = reload_lib.clone();
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                if let Ok(n) = crate::engine::adopt_found_cards(&s) {
                    if n > 0 {
                        flag.store(true, std::sync::atomic::Ordering::SeqCst);
                        ctx.request_repaint();
                    }
                }
            });
        }
        let icon = image::load_from_memory(ICON_PNG).ok().map(|i| {
            let i = i.to_rgba8();
            cc.egui_ctx.load_texture(
                "icon",
                egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()),
                egui::TextureOptions::LINEAR,
            )
        });
        let page = if settings.plex_ready() { Page::Library } else { Page::Settings };
        let selected = lib.series.first().map(|s| s.key.clone());
        let mut style_opts = HashMap::new();
        style_opts.insert(settings.default_style.clone(), settings.options_for_style(&settings.default_style));
        let mut app = App {
            draft: settings.clone(),
            style_sel: settings.default_style.clone(),
            settings,
            lib,
            page,
            selected,
            preview_ep: None,
            season: None,
            search: String::new(),
            images: images::Images::new(&cc.egui_ctx),
            plex_thumbs: plex_thumbs::PlexThumbs::new(&cc.egui_ctx),
            examples: HashMap::new(),
            example_rx: Some(images::decode_examples(&cc.egui_ctx)),
            icon,
            progress: Arc::new(Mutex::new(Progress::default())),
            cancel: Arc::new(AtomicBool::new(false)),
            worker: None,
            seen_generation: 0,
            outside: None,
            last_status_read: Instant::now() - Duration::from_secs(5),
            toast: None,
            log_open: false,
            series_dialog: None,
            style_opts,
            style_search: String::new(),
            preview: Arc::new(Mutex::new(PreviewState::default())),
            preview_wanted: None,
            apply_dialog: None,
            size_probe: None,
            cut_check: None,
            style_imported: None,
            editor: None,
            cache: StatusCache::default(),
            lib_version: 0,
            reload_lib,
            lib_filter,
            cards_filter,
            style_clip: None,
            paste_text: None,
            paste_target: None,
            design_clip: None,
            copy_dialog: None,
            designs_open: false,
            psd_dialog: None,
            position_job: None,
            queue: crate::queue::Queue::load(),
            cache_job: None,
            style_reset_confirm: None,
            import: None,
            ep_sel: Vec::new(),
            ep_sel_series: String::new(),
            ep_anchor: None,
            pick_for: None,
            style_reset_undo: None,
            ctx: Some(cc.egui_ctx.clone()),
            lib_dirty: false,
            lib_loading: None,
            last_lib_load: Instant::now(),
            queue_open: false,
            plex_sections: Vec::new(),
            pending_sections: None,
            tests: Arc::new(Mutex::new(HashMap::new())),
            magick_version: Arc::new(Mutex::new(None)),
            update: Arc::new(Mutex::new(update::State::Idle)),
        };
        if app.settings.check_updates_on_launch {
            let ctx = cc.egui_ctx.clone();
            update::check_in_background(app.update.clone(), move || ctx.request_repaint());
        }
        app.sync_background();
        app.read_magick_version();
        if !retired.is_empty() {
            app.set_lib(Library::load());
            let names = if retired.len() > 3 { format!("{} and {} more", retired[..3].join(", "), retired.len() - 3) } else { retired.join(", ") };
            app.toast(format!("Snapshot has been taken out – {names} now use Corner Title"), true);
        }
        app
    }

    /// Start with Windows and the tray part, as the settings say
    pub fn sync_background(&self) {
        crate::win::set_start_with_windows(self.settings.start_with_windows);
        let wants = self.settings.nightly || self.settings.hourly_check;
        if wants && !crate::win::mutex_exists(crate::background::TRAY_MUTEX) {
            if let Ok(exe) = std::env::current_exe() {
                crate::win::spawn_detached(&exe, &["--background"]);
            }
        }
    }

    pub fn read_magick_version(&self) {
        let exe = self.settings.magick_exe();
        let slot = self.magick_version.clone();
        std::thread::spawn(move || {
            let mut m = crate::magick::Magick::new(exe);
            m.timeout = Duration::from_secs(15);
            let out = m.run_get_output("convert -version", false);
            let v = out.lines().find(|l| l.starts_with("Version:")).map(|l| {
                l.trim_start_matches("Version:").trim().split(" https").next().unwrap_or("").trim().trim_start_matches("ImageMagick").trim().to_string()
            });
            *slot.lock().unwrap() = Some(v.unwrap_or_else(|| "not found".into()));
        });
    }

    /// Use a newly loaded or changed library (the card statuses are worked out again)
    pub fn set_lib(&mut self, lib: Library) {
        self.lib = lib;
        self.lib_version += 1;
    }

    /// Work the card statuses out again if the library or the settings changed (or now and
    /// then, for card files tidied away outside the app)
    fn refresh_cache(&mut self) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.lib_version.hash(&mut h);
        serde_json::to_string(&self.settings).unwrap_or_default().hash(&mut h);
        let stamp = h.finish();
        let age = self.cache.at.map(|t| t.elapsed());
        if stamp == self.cache.stamp && age.map(|a| a < Duration::from_secs(60)).unwrap_or(false) {
            return;
        }
        // while cards are being made the library changes every few seconds: not more often than this
        if age.map(|a| a < Duration::from_millis(1500)).unwrap_or(false) && !self.cache.series.is_empty() {
            // come back when the wait is over (the window may be idle till then)
            if let Some(ctx) = &self.ctx {
                ctx.request_repaint_after(Duration::from_millis(1600));
            }
            return;
        }
        // worked out off the window's thread (it looks at every card file); the old numbers are
        // shown until it's done
        if let Some(rx) = &self.cache_job {
            match rx.try_recv() {
                Ok(c) => {
                    self.cache = c;
                    self.cache_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    if let Some(ctx) = &self.ctx {
                        ctx.request_repaint_after(Duration::from_millis(300));
                    }
                    return;
                }
                Err(_) => self.cache_job = None,
            }
            if self.cache.stamp == stamp {
                return;
            }
        }
        let (settings, lib) = (self.settings.clone(), self.lib.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = self.ctx.clone();
        // the first time, the window waits for it (there's nothing to show yet)
        let first = self.cache.series.is_empty();
        let work = move || {
            let c = work_out_statuses(&settings, &lib, stamp);
            let _ = tx.send(c);
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        };
        if first {
            work();
            if let Ok(c) = rx.try_recv() {
                self.cache = c;
            }
        } else {
            self.cache.at = Some(Instant::now());
            std::thread::spawn(work);
            self.cache_job = Some(rx);
        }
    }

    /// A card's status, as last worked out
    pub fn status_of(&self, ep_key: &str) -> Status {
        self.cache.eps.get(ep_key).copied().unwrap_or(Status::Missing)
    }

    /// A series' counts, as last worked out
    pub fn counts_of(&self, series_key: &str) -> SeriesCounts {
        self.cache.series.get(series_key).copied().unwrap_or_default()
    }

    /// Remember how the Library page was filtered (and the editor's redraw switch)
    pub fn save_view(&mut self) {
        self.settings.library_filter = self.lib_filter.clone();
        self.settings.cards_filter = self.cards_filter.clone();
        self.draft.library_filter = self.lib_filter.clone();
        self.draft.cards_filter = self.cards_filter.clone();
        self.draft.editor_auto_redraw = self.settings.editor_auto_redraw;
        let _ = self.settings.save();
    }

    /// Save edits to a style (in the settings being edited on the Settings page too)
    pub fn save_style_options(&mut self, style: &str, opts: CardOptions) {
        // series given their own copy of this style's settings (Apply to series) get the change
        // too, except for settings a series has changed for itself
        let before = self.settings.options_for_style(style);
        if before != opts {
            let default_style = self.settings.default_style.clone();
            let mut moved = 0;
            let r = crate::library::Library::update(|l| {
                for c in l.config.values_mut() {
                    let uses = c.style.clone().unwrap_or_else(|| default_style.clone()) == style;
                    if let (true, Some(own)) = (uses, c.options.as_mut()) {
                        let next = engine::carry_style_change(&before, &opts, own);
                        if next != *own {
                            *own = next;
                            moved += 1;
                        }
                    }
                }
            });
            if let Ok(lib) = r {
                if moved > 0 {
                    self.set_lib(lib);
                }
            }
        }
        self.settings.set_style_options(style, opts.clone());
        self.draft.set_style_options(style, opts.clone());
        self.style_opts.insert(style.to_string(), opts);
        if let Err(e) = self.settings.save() {
            self.toast(e, false);
        }
    }

    /// A style's example picture, once decoded (None until then: the card shows its panel)
    pub fn example(&self, example: &str) -> Option<egui::TextureHandle> {
        self.examples.get(&example.replace(' ', "_")).cloned()
    }

    /// Put decoded style examples on the graphics card, a few at a time
    fn take_examples(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.example_rx else { return };
        for _ in 0..12 {
            match rx.try_recv() {
                Ok((name, img)) => {
                    let tex = ctx.load_texture(name.clone(), img, egui::TextureOptions::LINEAR);
                    self.examples.insert(name, tex);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(30));
                    return;
                }
                Err(_) => {
                    self.example_rx = None;
                    return;
                }
            }
        }
        ctx.request_repaint();
    }

    pub fn toast(&mut self, text: impl Into<String>, ok: bool) {
        self.toast = Some((text.into(), ok, Instant::now()));
    }

    /// Add a job to the queue (it starts straight away when nothing else is running)
    pub fn queue_job(&mut self, ctx: &egui::Context, title: &str, what: &str, job: crate::queue::Job) {
        self.queue.add(title, what, job);
        if self.busy() || self.queue.paused {
            let n = self.queue.waiting.len();
            self.toast(format!("Added to the queue – {n} waiting"), true);
        }
        self.run_queue(ctx);
    }

    /// Start the next queued job when nothing is running
    fn run_queue(&mut self, ctx: &egui::Context) {
        if self.busy() {
            return;
        }
        if let Some(it) = self.queue.running.take() {
            let last = self.progress.lock().ok().and_then(|g| g.log.front().cloned()).unwrap_or_default();
            self.queue.done.insert(0, (it, last));
            self.queue.done.truncate(30);
        }
        if engine::busy_elsewhere() {
            return;
        }
        if let Some(it) = self.queue.take_next() {
            let job = it.job.clone();
            self.queue.running = Some(it);
            self.start(ctx, move |s, p, c| crate::queue::run(s, &job, p, c));
        } else if !self.queue.waiting.is_empty() && !self.queue.paused {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    pub fn busy(&self) -> bool {
        self.worker.as_ref().map(|w| !w.is_finished()).unwrap_or(false)
            || self.outside.as_ref().map(|p| p.running).unwrap_or(false)
    }

    /// Run work on a background thread with the current settings
    pub fn start(&mut self, ctx: &egui::Context, f: impl FnOnce(&Settings, &Shared, &AtomicBool) + Send + 'static) {
        if self.busy() {
            self.toast("Already working – wait for it to finish, or stop it first", false);
            return;
        }
        if engine::busy_elsewhere() {
            self.toast("The tray part is making cards right now – try again when it's done", false);
            return;
        }
        let settings = self.settings.clone();
        let (p, c) = (self.progress.clone(), self.cancel.clone());
        c.store(false, Ordering::Relaxed);
        if let Ok(mut g) = p.lock() {
            g.running = true;
        }
        let ctx = ctx.clone();
        self.worker = Some(std::thread::spawn(move || {
            f(&settings, &p, &c);
            if let Ok(mut g) = p.lock() {
                g.running = false;
                g.generation += 1;
            }
            ctx.request_repaint();
        }));
    }

    pub fn refresh(&mut self, ctx: &egui::Context) {
        if !self.settings.plex_ready() {
            self.page = Page::Settings;
            self.toast("Add your Plex address and token first", false);
            return;
        }
        self.start(ctx, |s, p, _c| {
            if let Err(e) = engine::refresh_library(s, p) {
                if let Ok(mut g) = p.lock() {
                    g.log.push_front(format!("Couldn't refresh from Plex: {e}"));
                }
            }
            if let Ok(mut g) = p.lock() {
                g.label.clear();
            }
        });
    }

    /// The progress to show: ours, or the tray part's
    pub fn shown_progress(&self) -> Progress {
        let mine = self.progress.lock().map(|g| g.clone()).unwrap_or_default();
        if mine.running {
            return mine;
        }
        match &self.outside {
            Some(o) if o.running => o.clone(),
            _ => mine,
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.images.poll(ctx);
        // the tray part's progress, from status.json
        if self.last_status_read.elapsed() >= Duration::from_secs(1) {
            self.last_status_read = Instant::now();
            self.outside = Progress::read_file().filter(|p| p.pid != std::process::id() && crate::win::process_alive(p.pid));
        }
        let gen = self.progress.lock().map(|g| g.generation).unwrap_or(0)
            + self.outside.as_ref().map(|o| o.generation).unwrap_or(0);
        // the library is read again off the window's thread, at most every 1.5 seconds while
        // cards are being made, so the window never waits for it
        if gen != self.seen_generation || self.reload_lib.swap(false, std::sync::atomic::Ordering::SeqCst) {
            self.seen_generation = gen;
            self.lib_dirty = true;
        }
        if let Some(rx) = &self.lib_loading {
            if let Ok(lib) = rx.try_recv() {
                self.lib_loading = None;
                self.set_lib(lib);
                if self.selected.as_ref().map(|k| self.lib.find(k).is_none()).unwrap_or(true) {
                    self.selected = self.lib.series.first().map(|s| s.key.clone());
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if self.lib_dirty && self.lib_loading.is_none() {
            let wait = if self.busy() { Duration::from_millis(1500) } else { Duration::from_millis(0) };
            if self.last_lib_load.elapsed() >= wait {
                self.lib_dirty = false;
                self.last_lib_load = Instant::now();
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Library::load());
                    ctx.request_repaint();
                });
                self.lib_loading = Some(rx);
            } else {
                ctx.request_repaint_after(wait.saturating_sub(self.last_lib_load.elapsed()));
            }
        }
        if self.busy() {
            ctx.request_repaint_after(Duration::from_millis(400));
        }
    }

    fn title_bar(&mut self, ctx: &egui::Context) {
        use egui::ViewportCommand as Cmd;
        egui::TopBottomPanel::top("title")
            .exact_height(40.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(TITLE_BAR).stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let bw = 46.0;
                let close = egui::Rect::from_min_size(pos2(full.right() - bw, full.top()), vec2(bw, full.height()));
                let max_r = close.translate(vec2(-bw, 0.0));
                let min_r = max_r.translate(vec2(-bw, 0.0));
                let drag = egui::Rect::from_min_max(full.min, pos2(min_r.left() - 140.0, full.bottom()));
                let d = ui.interact(drag, egui::Id::new("drag"), Sense::click_and_drag());
                if d.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(Cmd::StartDrag);
                }
                if d.double_clicked() {
                    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(Cmd::Maximized(!max));
                }
                let mut x = full.left() + 14.0;
                if let Some(t) = &self.icon {
                    let r = egui::Rect::from_min_size(pos2(x, full.center().y - 10.0), vec2(20.0, 20.0));
                    ui.painter().image(t.id(), r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    x += 30.0;
                }
                let g = ui.painter().text(pos2(x, full.center().y), Align2::LEFT_CENTER, "Flash Title Cards", bold(14.0), TEXT);
                ui.painter().text(
                    pos2(g.right() + 10.0, full.center().y),
                    Align2::LEFT_CENTER,
                    format!("v{}", crate::paths::VERSION),
                    FontId::proportional(12.0),
                    MUTED,
                );
                // update available?
                let avail = matches!(&*self.update.lock().unwrap(), update::State::Available(_));
                if avail {
                    let r = egui::Rect::from_min_size(pos2(min_r.left() - 140.0, full.center().y - 12.0), vec2(130.0, 24.0));
                    let resp = ui.interact(r, egui::Id::new("upd"), Sense::click());
                    ui.painter().rect_filled(r, Rounding::same(12.0), if resp.hovered() { ACCENT_HOVER } else { ACCENT });
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "Update available", bold(12.0), ON_ACCENT);
                    if resp.clicked() {
                        self.page = Page::About;
                    }
                }
                for (r, which) in [(min_r, 0), (max_r, 1), (close, 2)] {
                    let resp = ui.interact(r, egui::Id::new(("tb", which)), Sense::click());
                    if resp.hovered() {
                        let bg = if which == 2 { Color32::from_rgb(196, 43, 28) } else { Color32::from_rgb(40, 44, 50) };
                        ui.painter().rect_filled(r, 0.0, bg);
                    }
                    // drawn with lines so they look the same whatever fonts Windows has
                    let c = r.center();
                    let st = Stroke::new(1.0_f32, if which == 2 && resp.hovered() { Color32::WHITE } else { SOFT });
                    let p = ui.painter();
                    match which {
                        0 => {
                            p.line_segment([pos2(c.x - 5.0, c.y), pos2(c.x + 5.0, c.y)], st);
                        }
                        1 => {
                            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            if max {
                                p.rect_stroke(egui::Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(8.0, 8.0)), 0.0, st);
                                p.line_segment([pos2(c.x - 3.5, c.y - 4.5), pos2(c.x + 4.5, c.y - 4.5)], st);
                                p.line_segment([pos2(c.x + 4.5, c.y - 4.5), pos2(c.x + 4.5, c.y + 3.5)], st);
                            } else {
                                p.rect_stroke(egui::Rect::from_center_size(c, vec2(10.0, 10.0)), 0.0, st);
                            }
                        }
                        _ => {
                            p.line_segment([pos2(c.x - 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 5.0)], st);
                            p.line_segment([pos2(c.x + 5.0, c.y - 5.0), pos2(c.x - 5.0, c.y + 5.0)], st);
                        }
                    }
                    if resp.clicked() {
                        match which {
                            0 => ctx.send_viewport_cmd(Cmd::Minimized(true)),
                            1 => {
                                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                                ctx.send_viewport_cmd(Cmd::Maximized(!max));
                            }
                            _ => ctx.send_viewport_cmd(Cmd::Close),
                        }
                    }
                }
            });
    }

    fn nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(220.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(SIDE).inner_margin(egui::Margin::symmetric(12.0, 16.0)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))))
            .show(ctx, |ui| {
                for (page, label, icon) in [
                    (Page::Library, "Library", Icon::Library),
                    (Page::Styles, "Card styles", Icon::Styles),
                    (Page::Settings, "Settings", Icon::Settings),
                    (Page::About, "About", Icon::About),
                ] {
                    let on = self.page == page || (self.page == Page::Editor && page == Page::Styles);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                    let bg = if on {
                        ACCENT_DIM
                    } else if resp.hovered() {
                        Color32::from_rgb(30, 34, 39)
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
                    let color = if on { ACCENT_HOVER } else { SOFT };
                    icon_at(ui, egui::Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(16.0, 16.0)), icon, color);
                    ui.painter().text(
                        pos2(rect.left() + 42.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        if on { bold(14.0) } else { FontId::proportional(14.0) },
                        color,
                    );
                    if resp.clicked() {
                        self.page = page;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    egui::Frame::none().fill(Color32::from_rgb(30, 34, 38)).rounding(8.0).inner_margin(12.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let dot = |ui: &mut egui::Ui, ok: bool, text: &str| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 4.0, if ok { Color32::from_rgb(61, 190, 107) } else { MUTED });
                                ui.label(RichText::new(text).size(12.5).color(SOFT));
                            });
                        };
                        dot(ui, self.settings.plex_ready(), if self.settings.plex_ready() { "Plex set up" } else { "Plex not set up" });
                        if !self.settings.sonarr_url.trim().is_empty() {
                            dot(ui, true, "Sonarr set up");
                        }
                        let next = if !(self.settings.nightly || self.settings.hourly_check) {
                            "Automatic runs: off".to_string()
                        } else if self.settings.nightly {
                            format!("Next run: {} {}", if past_today(&self.settings) { "tomorrow" } else { "tonight" }, self.settings.nightly_time)
                        } else {
                            "Checks for new episodes hourly".to_string()
                        };
                        ui.label(RichText::new(next).size(12.0).color(MUTED));
                    });
                });
            });
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        let Some((text, ok, when)) = self.toast.clone() else { return };
        if when.elapsed() > Duration::from_secs(5) {
            self.toast = None;
            return;
        }
        egui::Area::new(egui::Id::new("toast")).anchor(Align2::RIGHT_TOP, vec2(-24.0, 56.0)).show(ctx, |ui| {
            egui::Frame::none()
                .fill(if ok { OK_BG } else { Color32::from_rgb(70, 30, 28) })
                .stroke(Stroke::new(1.0_f32, (if ok { OK } else { BAD }).gamma_multiply(0.5)))
                .rounding(10.0)
                .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(text).color(if ok { OK } else { BAD }));
                });
        });
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn about(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if let Some(t) = &self.icon {
                    ui.add(egui::Image::new((t.id(), vec2(72.0, 72.0))));
                }
                ui.vertical(|ui| {
                    heading(ui, "Flash Title Cards");
                    muted(ui, &format!("Version {}", crate::paths::VERSION));
                });
            });
            ui.add_space(12.0);
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width().min(760.0));
                ui.label(
                    RichText::new(
                        "Makes title cards for the episodes on your Plex server – the picture Plex shows for each episode – \
                         and uploads them for you. All 34 card styles from TitleCardMaker are here, drawn by ImageMagick with the \
                         same instructions so the cards come out the same, plus 9 styles of its own.",
                    )
                    .color(SOFT),
                );
            });
            ui.add_space(12.0);
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width().min(760.0));
                section_title(ui, "Updates");
                let state = self.update.lock().unwrap().clone();
                match &state {
                    update::State::Idle => muted(ui, "Not checked yet."),
                    update::State::Checking => muted(ui, "Checking GitHub…"),
                    update::State::UpToDate => {
                        ui.label(RichText::new(format!("You're up to date (version {}).", crate::paths::VERSION)).color(OK));
                    }
                    update::State::Available(r) => {
                        ui.label(RichText::new(format!("Version {} is out.", r.version)).color(ACCENT_HOVER).strong());
                    }
                    update::State::Downloading(got, total) => {
                        let frac = if *total > 0 { *got as f32 / *total as f32 } else { 0.0 };
                        ui.add(egui::ProgressBar::new(frac).text(format!("Downloading… {:.1} MB", *got as f64 / 1_048_576.0)));
                    }
                    update::State::Installing => muted(ui, "Installing – Flash Title Cards will restart."),
                    update::State::Failed(e) => {
                        ui.label(RichText::new(format!("Couldn't check: {e}")).color(BAD));
                    }
                }
                ui.horizontal(|ui| {
                    if let update::State::Available(r) = &state {
                        if primary(ui, &format!("Install {}", r.version)).clicked() {
                            let c = ctx.clone();
                            update::install_in_background(r.clone(), self.update.clone(), move || c.request_repaint());
                        }
                    } else if !matches!(state, update::State::Checking | update::State::Downloading(..) | update::State::Installing)
                        && secondary(ui, "Check for updates").clicked()
                    {
                        let c = ctx.clone();
                        update::check_in_background(self.update.clone(), move || c.request_repaint());
                    }
                    if secondary(ui, "GitHub page").clicked() {
                        crate::win::open_url("https://github.com/planetpannett/flash-title-cards");
                    }
                });
            });
            ui.add_space(12.0);
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width().min(760.0));
                section_title(ui, "Credits");
                ui.label(
                    RichText::new(
                        "Card styles, fonts and artwork come from TitleCardMaker by Collin Heist and its contributors \
                         (GPL-3.0), rebuilt here in Rust. Flash Title Cards is also GPL-3.0.",
                    )
                    .color(SOFT),
                );
                ui.label(RichText::new("Pictures are drawn with ImageMagick 6 (ImageMagick License), which comes with the app.").color(SOFT));
                ui.horizontal(|ui| {
                    if small_button(ui, "TitleCardMaker").clicked() {
                        crate::win::open_url("https://github.com/TitleCardMaker/TitleCardMaker");
                    }
                    if small_button(ui, "ImageMagick").clicked() {
                        crate::win::open_url("https://imagemagick.org");
                    }
                    if small_button(ui, "Open data folder").clicked() {
                        crate::win::open(&crate::paths::data_dir().display().to_string());
                    }
                });
            });
        });
    }
}

pub fn icon_at(ui: &egui::Ui, rect: egui::Rect, which: Icon, color: Color32) {
    theme::icon(ui, rect, which, color);
}

fn past_today(s: &Settings) -> bool {
    use chrono::Timelike;
    let now = chrono::Local::now();
    let (h, m) = s.nightly_hm();
    (now.hour(), now.minute()) >= (h, m)
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let c = BG;
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // FTC_SLOW=40 logs each part of a frame that takes longer than 40 ms (finding freezes)
        let slow: Option<u128> = std::env::var("FTC_SLOW").ok().and_then(|v| v.parse().ok());
        let mut t = Instant::now();
        let mut lap = |what: &str| {
            if let Some(ms) = slow {
                let took = t.elapsed().as_millis();
                if took >= ms {
                    eprintln!("slow frame part: {what} {took} ms");
                }
                t = Instant::now();
            }
        };
        self.poll(ctx);
        self.take_examples(ctx);
        lap("poll");
        self.run_queue(ctx);
        lap("run_queue");
        self.refresh_cache();
        lap("refresh_cache");
        self.title_bar(ctx);
        self.nav(ctx);
        lap("nav");
        let page = format!("{:?}", self.page);
        match self.page {
            Page::Library => library_page::show(self, ctx),
            Page::Styles => styles_page::show(self, ctx),
            Page::Editor => editor_page::show(self, ctx),
            Page::Settings => settings_page::show(self, ctx),
            Page::About => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::symmetric(28.0, 20.0)))
                    .show(ctx, |ui| self.about(ctx, ui));
            }
        }
        lap(&page);
        self.toasts(ctx);
        // window border (no Windows frame)
        let rect = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("border")))
            .rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0_f32, BORDER));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub fn run() {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(crate::paths::APP_NAME)
        .with_inner_size([1400.0, 900.0])
        .with_min_inner_size([960.0, 600.0])
        .with_decorations(false);
    if let Ok(img) = image::load_from_memory(ICON_PNG) {
        let i = img.to_rgba8();
        viewport = viewport.with_icon(egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() });
    }
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    if let Err(e) = eframe::run_native(crate::paths::APP_NAME, options, Box::new(|cc| Ok(Box::new(App::new(cc))))) {
        crate::win::message_box(crate::paths::APP_NAME, &format!("The window couldn't open:\n\n{e}"));
    }
}
