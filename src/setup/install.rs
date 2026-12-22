//! What the setup actually does: finds an earlier install, closes it, copies the app with its
//! ImageMagick and card assets, makes shortcuts, sets "Start with Windows" and adds the Apps &
//! features entry. Also the uninstaller, and packing the app folder into the setup exe.
//!
//! Settings, the library and downloaded pictures live in %APPDATA%\FlashTitleCards, and cards
//! in the folder chosen in Settings, so an update never touches them.
#![cfg_attr(not(windows), allow(dead_code))]

use crate::shell;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
#[cfg(windows)]
use winreg::enums::*;
#[cfg(windows)]
use winreg::RegKey;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_NAME: &str = "Flash Title Cards";
pub const APP_EXE: &str = "FlashTitleCards.exe";
pub const UNINSTALLER: &str = "uninstall.exe";
pub const APP_ID: &str = "FlashTitleCards.App";
pub const LNK_NAME: &str = "Flash Title Cards.lnk";
const DESCRIPTION: &str = "Title cards for your Plex episodes";
/// Folders that ship with the app (replaced whole on every update)
const APP_FOLDERS: [&str; 2] = ["magick", "assets"];
const SETTINGS: &str = "settings.json";

/// This setup's Apps & features entry
pub const ARP_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\FlashTitleCards";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "FlashTitleCards";

const MAGIC: &[u8; 8] = b"FTCSETUP";

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

// =============================================================================== payload

/// The app folder (a zip carried inside the setup) and the setup program on its own (which
/// becomes uninstall.exe).
pub struct Payload {
    pub zip: Vec<u8>,
    pub stub: Vec<u8>,
}

/// Split an exe into (program, packed zip) – the zip sits at the end, followed by its length
/// and "FTCSETUP".
fn split(bytes: &[u8]) -> (usize, Option<std::ops::Range<usize>>) {
    let n = bytes.len();
    if n >= 16 && &bytes[n - 8..] == MAGIC {
        let mut len = [0u8; 8];
        len.copy_from_slice(&bytes[n - 16..n - 8]);
        let len = u64::from_le_bytes(len) as usize;
        if len > 0 && len <= n - 16 {
            let start = n - 16 - len;
            return (start, Some(start..n - 16));
        }
    }
    (n, None)
}

impl Payload {
    /// The app packed into this setup (None if this exe has nothing packed into it).
    pub fn load() -> Result<Option<Payload>, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let bytes = std::fs::read(&exe).map_err(|e| format!("couldn't read {}: {e}", exe.display()))?;
        let (stub_len, zip) = split(&bytes);
        Ok(zip.map(|r| Payload { zip: bytes[r].to_vec(), stub: bytes[..stub_len].to_vec() }))
    }

    /// Total size once unpacked, in bytes
    pub fn unpacked_size(&self) -> u64 {
        zip::ZipArchive::new(std::io::Cursor::new(&self.zip))
            .map(|mut z| (0..z.len()).filter_map(|i| z.by_index(i).ok().map(|f| f.size())).sum())
            .unwrap_or(self.zip.len() as u64)
    }
}

fn add_dir(zw: &mut zip::ZipWriter<std::io::Cursor<Vec<u8>>>, root: &Path, dir: &Path) -> Result<usize, String> {
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(9));
    let mut n = 0;
    let mut entries: Vec<_> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            n += add_dir(zw, root, &path)?;
        } else {
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            zw.start_file(rel, opts).map_err(|e| e.to_string())?;
            zw.write_all(&bytes).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

/// `FlashTitleCardsSetup.exe --pack <app folder> <out.exe>`: this program + the zipped app
/// folder (FlashTitleCards.exe, magick\, assets\) = the setup.
pub fn pack(folder: &Path, out: &Path) -> Result<(usize, usize), String> {
    let app = folder.join(APP_EXE);
    let head = std::fs::read(&app).map_err(|e| format!("couldn't read {}: {e}", app.display()))?;
    if head.len() < 1024 || &head[..2] != b"MZ" {
        return Err(format!("{} isn't a program", app.display()));
    }
    for f in APP_FOLDERS {
        if !folder.join(f).is_dir() {
            return Err(format!("{} is missing the {f} folder", folder.display()));
        }
    }
    if !folder.join("magick").join("convert.exe").is_file() {
        return Err("magick\\convert.exe is missing".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let me = std::fs::read(&exe).map_err(|e| format!("couldn't read {}: {e}", exe.display()))?;
    let (stub_len, _) = split(&me);

    let mut zw = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let files = add_dir(&mut zw, folder, folder)?;
    let zip = zw.finish().map_err(|e| e.to_string())?.into_inner();

    let mut data = Vec::with_capacity(stub_len + zip.len() + 16);
    data.extend_from_slice(&me[..stub_len]);
    data.extend_from_slice(&zip);
    data.extend_from_slice(&(zip.len() as u64).to_le_bytes());
    data.extend_from_slice(MAGIC);
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(out, &data).map_err(|e| format!("couldn't write {}: {e}", out.display()))?;
    Ok((data.len(), files))
}

// =============================================================================== finding an earlier install

/// Everything setup found about an earlier install.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// installed by this setup before: (version, folder)
    pub ours: Option<(String, Option<PathBuf>)>,
    /// is "Start with Windows" on now?
    pub startup: Option<bool>,
}

fn folder(s: Option<String>) -> Option<PathBuf> {
    s.map(|s| PathBuf::from(s.trim().trim_matches('"').trim_end_matches(['\\', '/'])))
        .filter(|p| !p.as_os_str().is_empty())
}

/// `"C:\path\Program.exe" --background` -> C:\path\Program.exe
#[allow(dead_code)]
fn exe_of_command(cmd: &str) -> PathBuf {
    let c = cmd.trim();
    let exe = if let Some(rest) = c.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        c.split(' ').next().unwrap_or("")
    };
    PathBuf::from(exe)
}

/// Same folder? (case-insensitive, ignores a trailing backslash)
pub fn same_dir(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    n(a) == n(b)
}

/// Where the app keeps settings, the library and downloaded pictures
pub fn data_dir() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|a| PathBuf::from(a).join("FlashTitleCards"))
}

pub fn default_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Users\\Public".into()))
            .join("AppData")
            .join("Local")
    });
    base.join("Programs").join(APP_NAME)
}

fn settings_value(key: &str) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(data_dir()?.join(SETTINGS)).ok()?;
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    v.get(key).cloned()
}

impl Found {
    #[cfg(windows)]
    pub fn detect() -> Found {
        let mut f = Found::default();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(k) = hkcu.open_subkey(ARP_KEY) {
            let version = k.get_value::<String, _>("DisplayVersion").unwrap_or_default();
            f.ours = Some((version, folder(k.get_value::<String, _>("InstallLocation").ok())));
        }
        let run_on = hkcu
            .open_subkey(RUN_KEY)
            .ok()
            .map(|k| k.get_value::<String, _>(RUN_VALUE).is_ok())
            .unwrap_or(false);
        f.startup = match settings_value("start_with_windows") {
            Some(serde_json::Value::Bool(b)) => Some(b),
            _ if f.ours.is_some() => Some(run_on),
            _ => None,
        };
        f
    }

    #[cfg(not(windows))]
    pub fn detect() -> Found {
        Found::default()
    }

    /// The version that's installed now, if any.
    pub fn previous_version(&self) -> Option<String> {
        let v = self.ours.as_ref().map(|o| o.0.clone())?;
        Some(if v.is_empty() { "An older version".into() } else { v })
    }

    /// The folder the installed version lives in.
    pub fn previous_location(&self) -> Option<PathBuf> {
        self.ours.as_ref().and_then(|o| o.1.clone())
    }

    pub fn anything(&self) -> bool {
        self.ours.is_some()
    }

    /// Was "Start with Windows" on?
    pub fn startup_setting(&self, _dir: &Path) -> Option<bool> {
        self.startup
    }

    /// The notice on the welcome page.
    pub fn notice(&self) -> Option<String> {
        let v = self.previous_version()?;
        Some(if v == VERSION {
            format!("{APP_NAME} {v} is already installed. Setup will close it and install {VERSION} again. Your settings, library and cards are kept.")
        } else {
            format!("{APP_NAME} {v} is already installed. Setup will close it and update it to {VERSION}. Your settings, library and cards are kept.")
        })
    }
}

pub fn desktop_shortcut_exists() -> bool {
    shell::desktop_dir().map(|d| d.join(LNK_NAME).exists()).unwrap_or(false)
}

/// Is this a folder setup can install to? Doesn't create anything.
pub fn check_dir(input: &str) -> Result<PathBuf, String> {
    let s = input.trim().trim_matches('"').trim_end_matches(['\\', '/']);
    if s.is_empty() {
        return Err("Choose a folder to install to.".into());
    }
    let dir = PathBuf::from(s);
    if !dir.is_absolute() || s.len() < 3 {
        return Err("Use a full folder path, like C:\\Users\\you\\Apps\\Flash Title Cards.".into());
    }
    if dir.is_file() {
        return Err("That's a file, not a folder.".into());
    }
    // the nearest folder that exists must be writable
    let mut probe_dir = dir.clone();
    while !probe_dir.is_dir() {
        match probe_dir.parent() {
            Some(p) => probe_dir = p.to_path_buf(),
            None => return Err("That drive isn't available.".into()),
        }
    }
    let probe = probe_dir.join(format!(".flashtitlecards-setup-{}", std::process::id()));
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            Ok(dir)
        }
        Err(_) => Err(
            "Setup can't write to this folder without admin rights. Pick one in your user folder (the default is a good choice)."
                .into(),
        ),
    }
}

// =============================================================================== progress

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StepState {
    Waiting,
    Working,
    Done,
    Skipped,
    Failed,
}

#[derive(Debug)]
pub struct Progress {
    pub steps: Vec<(String, StepState)>,
    pub finished: bool,
    pub error: Option<String>,
    pub warnings: Vec<String>,
    /// kept for the wizard's finish page (settings live in AppData, so never moved)
    pub kept_settings_from: Option<PathBuf>,
}

impl Progress {
    pub fn new(labels: &[&str]) -> Progress {
        Progress {
            steps: labels.iter().map(|l| (l.to_string(), StepState::Waiting)).collect(),
            finished: false,
            error: None,
            warnings: Vec::new(),
            kept_settings_from: None,
        }
    }

    pub fn fraction(&self) -> f32 {
        if self.finished {
            return 1.0;
        }
        let n = self.steps.len().max(1) as f32;
        let done = self
            .steps
            .iter()
            .map(|(_, s)| match s {
                StepState::Done | StepState::Skipped | StepState::Failed => 1.0,
                StepState::Working => 0.5,
                StepState::Waiting => 0.0,
            })
            .sum::<f32>();
        done / n
    }
}

/// Updates the shared progress (and redraws the window, if there is one).
#[derive(Clone)]
pub struct Reporter {
    pub progress: Arc<Mutex<Progress>>,
    pub ctx: Option<egui::Context>,
    /// a short pause between steps so you can see them tick off (none in silent mode)
    pub pace: bool,
}

impl Reporter {
    fn with(&self, f: impl FnOnce(&mut Progress)) {
        if let Ok(mut p) = self.progress.lock() {
            f(&mut p);
        }
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    fn set(&self, i: usize, s: StepState) {
        self.with(|p| {
            if let Some(step) = p.steps.get_mut(i) {
                step.1 = s;
            }
        });
        if self.pace && s != StepState::Working {
            std::thread::sleep(ms(180));
        }
    }

    fn warn(&self, w: String) {
        self.with(|p| p.warnings.push(w));
    }

    fn finish(&self, error: Option<String>) {
        self.with(|p| {
            p.finished = true;
            p.error = error;
        });
    }
}

// =============================================================================== install

pub const INSTALL_STEPS: [&str; 6] = [
    "Closing Flash Title Cards",
    "Checking your settings",
    "Removing the older version",
    "Copying files",
    "Creating shortcuts",
    "Finishing up",
];

pub struct Plan {
    pub dir: PathBuf,
    pub start_menu: bool,
    pub desktop: bool,
    pub startup: bool,
    pub found: Found,
    pub payload: Arc<Payload>,
}

/// Close the window and the tray part, and any card drawing still going.
fn close_running() {
    let a = shell::run_hidden("taskkill.exe", &["/F", "/IM", APP_EXE]);
    if a == Some(0) {
        std::thread::sleep(ms(800)); // let Windows let go of the files
    }
}

fn remove_with_retry(path: &Path) -> std::io::Result<()> {
    let mut last = Ok(());
    for _ in 0..15 {
        match std::fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => {
                last = Err(e);
                std::thread::sleep(ms(300));
            }
        }
    }
    last
}

fn remove_dir_with_retry(path: &Path) {
    for _ in 0..10 {
        match std::fs::remove_dir_all(path) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => std::thread::sleep(ms(300)),
        }
    }
}

/// Remove the app's own files from a folder (never anything else in it).
fn remove_files(dir: &Path) {
    for f in [APP_EXE, UNINSTALLER] {
        let _ = remove_with_retry(&dir.join(f));
    }
    for f in APP_FOLDERS {
        remove_dir_with_retry(&dir.join(f));
    }
    let _ = std::fs::remove_dir(dir); // only if it's now empty
}

/// An earlier install in a different folder. Returns true if there was something to remove.
fn remove_old(plan: &Plan) -> bool {
    match &plan.found.ours {
        Some((_, Some(old))) if !same_dir(old, &plan.dir) => {
            remove_files(old);
            true
        }
        _ => false,
    }
}

fn write_with_retry(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut last = String::new();
    for _ in 0..20 {
        match std::fs::write(path, bytes) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = e.to_string();
                std::thread::sleep(ms(300));
            }
        }
    }
    Err(format!("couldn't write {} ({last}). Close Flash Title Cards and try again.", path.display()))
}

fn write_files(plan: &Plan) -> Result<(), String> {
    std::fs::create_dir_all(&plan.dir).map_err(|e| format!("couldn't create {}: {e}", plan.dir.display()))?;
    // the bundled folders are replaced whole, so nothing from an older version is left behind
    for f in APP_FOLDERS {
        remove_dir_with_retry(&plan.dir.join(f));
    }
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&plan.payload.zip))
        .map_err(|e| format!("setup is damaged – download it again ({e})"))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| format!("setup is damaged – download it again ({e})"))?;
        let Some(rel) = f.enclosed_name() else { continue };
        let target = plan.dir.join(rel);
        if f.is_dir() {
            let _ = std::fs::create_dir_all(&target);
            continue;
        }
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("couldn't create {}: {e}", p.display()))?;
        }
        let mut bytes = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut bytes).map_err(|e| format!("setup is damaged – download it again ({e})"))?;
        write_with_retry(&target, &bytes)?;
    }
    write_with_retry(&plan.dir.join(UNINSTALLER), &plan.payload.stub)?;
    Ok(())
}

fn shortcuts(plan: &Plan, rep: &Reporter) -> bool {
    let exe = plan.dir.join(APP_EXE);
    let mut made = false;
    for (want, place) in [(plan.start_menu, shell::programs_dir()), (plan.desktop, shell::desktop_dir())] {
        let Some(place) = place else { continue };
        let lnk = place.join(LNK_NAME);
        if want {
            match shell::create_shortcut(&lnk, &exe, &plan.dir, DESCRIPTION, APP_ID) {
                Ok(()) => made = true,
                Err(e) => rep.warn(format!("Couldn't create the shortcut {}: {e}", lnk.display())),
            }
        } else {
            let _ = std::fs::remove_file(&lnk);
        }
    }
    made
}

/// Turn "Start with Windows" in the app's settings.json on or off to match the Run entry.
fn set_startup_setting(on: bool) {
    let Some(dir) = data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(SETTINGS);
    // (a file that's there but can't be read is left as it is, not started again)
    let mut v = match std::fs::read_to_string(&path) {
        Ok(t) => match serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')) {
            Ok(v) => v,
            Err(_) => return,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
        Err(_) => return,
    };
    let Some(obj) = v.as_object_mut() else { return };
    if obj.get("start_with_windows").and_then(|s| s.as_bool()) == Some(on) {
        return;
    }
    obj.insert("start_with_windows".into(), serde_json::Value::Bool(on));
    if let Ok(out) = serde_json::to_string_pretty(&v) {
        let tmp = dir.join("settings.json.tmp");
        if std::fs::write(&tmp, out.as_bytes()).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::write(&path, out.as_bytes());
        }
    }
}

#[cfg(windows)]
fn finish_up(plan: &Plan) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let exe = plan.dir.join(APP_EXE);

    // Start with Windows: the tray part, which runs the schedule
    if let Ok((run, _)) = hkcu.create_subkey(RUN_KEY) {
        if plan.startup {
            let _ = run.set_value(RUN_VALUE, &format!("\"{}\" --background", exe.display()));
        } else {
            let _ = run.delete_value(RUN_VALUE);
        }
    }
    set_startup_setting(plan.startup);

    // Apps & features
    let (k, _) = hkcu.create_subkey(ARP_KEY).map_err(|e| format!("couldn't add Flash Title Cards to Apps: {e}"))?;
    let uninst = plan.dir.join(UNINSTALLER);
    let size_kb = ((plan.payload.unpacked_size() + plan.payload.stub.len() as u64) / 1024) as u32;
    let _ = k.set_value("DisplayName", &APP_NAME.to_string());
    let _ = k.set_value("DisplayVersion", &VERSION.to_string());
    let _ = k.set_value("Publisher", &"Flash".to_string());
    let _ = k.set_value("DisplayIcon", &format!("\"{}\",0", exe.display()));
    let _ = k.set_value("InstallLocation", &plan.dir.display().to_string());
    let _ = k.set_value("UninstallString", &format!("\"{}\" --uninstall", uninst.display()));
    let _ = k.set_value("QuietUninstallString", &format!("\"{}\" --uninstall --silent", uninst.display()));
    let _ = k.set_value("URLInfoAbout", &"https://github.com/planetpannett/flash-title-cards".to_string());
    let _ = k.set_value("NoModify", &1u32);
    let _ = k.set_value("NoRepair", &1u32);
    let _ = k.set_value("EstimatedSize", &size_kb);
    if let Some(date) = today_yyyymmdd() {
        let _ = k.set_value("InstallDate", &date);
    }
    Ok(())
}

#[cfg(not(windows))]
fn finish_up(plan: &Plan) -> Result<(), String> {
    set_startup_setting(plan.startup);
    Ok(())
}

/// Today's date as YYYYMMDD (UTC is close enough for Apps & features).
#[allow(dead_code)]
fn today_yyyymmdd() -> Option<String> {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    let days = secs.div_euclid(86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    Some(format!("{y:04}{m:02}{d:02}"))
}

pub fn run_install(plan: Plan, rep: Reporter) {
    use StepState::*;
    let result = (|| -> Result<(), String> {
        rep.set(0, Working);
        close_running();
        rep.set(0, Done);

        // settings live in AppData and stay where they are
        rep.set(1, Working);
        let has = data_dir().map(|d| d.join(SETTINGS).is_file()).unwrap_or(false);
        rep.set(1, if has { Done } else { Skipped });

        rep.set(2, Working);
        let removed = remove_old(&plan);
        rep.set(2, if removed { Done } else { Skipped });

        rep.set(3, Working);
        if let Err(e) = write_files(&plan) {
            rep.set(3, Failed);
            return Err(e);
        }
        rep.set(3, Done);

        rep.set(4, Working);
        let made = shortcuts(&plan, &rep);
        rep.set(4, if made { Done } else { Skipped });

        rep.set(5, Working);
        if let Err(e) = finish_up(&plan) {
            rep.set(5, Failed);
            return Err(e);
        }
        rep.set(5, Done);
        Ok(())
    })();
    rep.finish(result.err());
}

// =============================================================================== uninstall

pub const UNINSTALL_STEPS: [&str; 4] =
    ["Closing Flash Title Cards", "Removing shortcuts", "Removing files", "Cleaning up"];

/// `remove_settings` also removes settings, the library and downloaded pictures
/// (%APPDATA%\FlashTitleCards). Cards already made are never deleted.
pub fn run_uninstall(dir: PathBuf, remove_settings: bool, rep: Reporter) {
    use StepState::*;
    rep.set(0, Working);
    close_running();
    rep.set(0, Done);

    rep.set(1, Working);
    for place in [shell::programs_dir(), shell::desktop_dir()].into_iter().flatten() {
        let _ = std::fs::remove_file(place.join(LNK_NAME));
    }
    rep.set(1, Done);

    rep.set(2, Working);
    remove_files(&dir);
    if remove_settings {
        if let Some(a) = data_dir() {
            remove_dir_with_retry(&a);
        }
    }
    if dir.join(APP_EXE).exists() {
        rep.warn(format!("Some files couldn't be removed from {}. You can delete the folder yourself.", dir.display()));
        rep.set(2, Failed);
    } else {
        rep.set(2, Done);
    }

    rep.set(3, Working);
    #[cfg(windows)]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(run) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_ALL_ACCESS) {
            // only our entry (a copy elsewhere keeps its own)
            let ours = run
                .get_value::<String, _>(RUN_VALUE)
                .ok()
                .map(|c| exe_of_command(&c).parent().map(|p| same_dir(p, &dir)).unwrap_or(false))
                .unwrap_or(false);
            if ours {
                let _ = run.delete_value(RUN_VALUE);
            }
        }
        let _ = hkcu.delete_subkey_all(ARP_KEY);
    }
    rep.set(3, Done);
    rep.finish(None);
}
