//! The background part (FlashTitleCards.exe --background): the tray icon and the schedule –
//! the nightly run and the hourly check for new episodes. It has no window; the window is a
//! separate process that only runs while it's open.
use crate::engine::{self, Progress, Shared};
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const TRAY_MUTEX: &str = "Local\\FlashTitleCards.Tray";

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Schedule {
    /// "YYYY-MM-DD" of the last nightly run
    last_nightly: String,
    /// unix seconds of the last hourly check
    last_check: i64,
}

fn schedule_file() -> std::path::PathBuf {
    crate::paths::data_dir().join("schedule.json")
}

fn load_schedule() -> Schedule {
    std::fs::read_to_string(schedule_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_schedule(s: &Schedule) {
    if let Ok(j) = serde_json::to_string(s) {
        let _ = std::fs::write(schedule_file(), j);
    }
}

/// Is a run due now? Returns a short reason for the log.
fn due(settings: &Settings, sched: &Schedule) -> Option<&'static str> {
    if !settings.plex_ready() {
        return None;
    }
    let now = chrono::Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    let (h, m) = settings.nightly_hm();
    use chrono::Timelike;
    let past_time = (now.hour(), now.minute()) >= (h, m);
    if settings.nightly && past_time && sched.last_nightly != today {
        return Some("nightly run");
    }
    if settings.hourly_check && crate::library::now() - sched.last_check >= 3600 {
        return Some("hourly check for new episodes");
    }
    None
}

pub fn open_window() {
    if !crate::win::focus_window(crate::paths::APP_NAME) {
        let _ = crate::win::spawn_detached(&std::env::current_exe().unwrap_or_default(), &[]);
    }
}

pub fn run() {
    if crate::win::already_running(TRAY_MUTEX) {
        return;
    }
    let progress: Shared = Arc::new(Mutex::new(Progress::default()));
    let cancel = Arc::new(AtomicBool::new(false));
    let worker: Arc<Mutex<Option<std::thread::JoinHandle<()>>>> = Arc::new(Mutex::new(None));

    // First start: the first nightly run is the next night and the hourly check starts
    // counting from now, so setting up Plex doesn't set off a run straight away.
    if !schedule_file().exists() {
        save_schedule(&Schedule {
            last_nightly: chrono::Local::now().format("%Y-%m-%d").to_string(),
            last_check: crate::library::now(),
        });
    }

    let start_run = |why: &str| {
        let mut w = worker.lock().unwrap();
        if w.as_ref().map(|h| !h.is_finished()).unwrap_or(false) || engine::busy_elsewhere() {
            return;
        }
        let settings = Settings::load();
        let mut sched = load_schedule();
        sched.last_check = crate::library::now();
        if why == "nightly run" || why == "tray" {
            sched.last_nightly = chrono::Local::now().format("%Y-%m-%d").to_string();
        }
        save_schedule(&sched);
        let (p, c) = (progress.clone(), cancel.clone());
        c.store(false, Ordering::Relaxed);
        let only_new = why == "hourly check for new episodes";
        *w = Some(std::thread::spawn(move || engine::scheduled_run(&settings, &p, &c, only_new)));
    };

    #[cfg(windows)]
    let tray = tray::Tray::new();

    let mut last_tick = Instant::now() - Duration::from_secs(60);
    loop {
        let quit = crate::win::pump_messages(250);
        #[cfg(windows)]
        {
            match tray.as_ref().map(|t| t.poll()).unwrap_or(tray::Action::None) {
                tray::Action::Open => open_window(),
                tray::Action::RunNow => start_run("tray"),
                tray::Action::Quit => break,
                tray::Action::None => {}
            }
        }
        if quit {
            break;
        }
        if last_tick.elapsed() >= Duration::from_secs(30) {
            last_tick = Instant::now();
            let settings = Settings::load();
            if let Some(why) = due(&settings, &load_schedule()) {
                start_run(why);
            }
        }
    }
    cancel.store(true, Ordering::Relaxed);
    let handle = worker.lock().unwrap().take();
    if let Some(h) = handle {
        let _ = h.join();
    }
}

#[cfg(windows)]
mod tray {
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub enum Action {
        None,
        Open,
        RunNow,
        Quit,
    }

    pub struct Tray {
        _icon: TrayIcon,
        open: MenuId,
        run: MenuId,
        quit: MenuId,
    }

    impl Tray {
        pub fn new() -> Option<Tray> {
            let menu = Menu::new();
            let open = MenuItem::new("Open Flash Title Cards", true, None);
            let run = MenuItem::new("Make missing cards now", true, None);
            let quit = MenuItem::new("Quit", true, None);
            let _ = menu.append(&open);
            let _ = menu.append(&run);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&quit);
            let img = image::load_from_memory(crate::ui::theme::ICON_PNG).ok()?.resize(32, 32, image::imageops::FilterType::Lanczos3).to_rgba8();
            let (w, h) = (img.width(), img.height());
            let icon = tray_icon::Icon::from_rgba(img.into_raw(), w, h).ok()?;
            let t = TrayIconBuilder::new()
                .with_tooltip("Flash Title Cards")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_icon(icon)
                .build()
                .ok()?;
            Some(Tray { _icon: t, open: open.id().clone(), run: run.id().clone(), quit: quit.id().clone() })
        }

        pub fn poll(&self) -> Action {
            if let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == self.open {
                    return Action::Open;
                } else if ev.id == self.run {
                    return Action::RunNow;
                } else if ev.id == self.quit {
                    return Action::Quit;
                }
            }
            if let Ok(TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) =
                TrayIconEvent::receiver().try_recv()
            {
                return Action::Open;
            }
            Action::None
        }
    }
}
