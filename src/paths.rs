//! Where things live: the install folder (exe, bundled ImageMagick and assets) and the data
//! folder in %APPDATA% (settings, the card list, source images).
use std::path::PathBuf;

pub const APP_NAME: &str = "Flash Title Cards";
pub const APP_EXE: &str = "FlashTitleCards.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

/// %APPDATA%\FlashTitleCards
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("FlashTitleCards");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Downloaded source images (one folder per series)
pub fn sources_dir() -> PathBuf {
    let d = data_dir().join("sources");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn temp_dir() -> PathBuf {
    let d = std::env::temp_dir().join("FlashTitleCards");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// TitleCardMaker's fonts, gradients and textures, installed next to the app
pub fn assets_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("FTC_ASSETS") {
        return PathBuf::from(p);
    }
    exe_dir().join("assets")
}

/// The ImageMagick that comes with the app
/// (ImageMagick 6's convert.exe – TitleCardMaker's commands are written for ImageMagick 6, and
/// ImageMagick 7.1.2 no longer runs them)
pub fn bundled_magick() -> PathBuf {
    exe_dir().join("magick").join(if cfg!(windows) { "convert.exe" } else { "convert" })
}

/// Turn a series or episode name into a safe file name
pub fn safe_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { ' ' } else { c })
        .collect();
    let t = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    t.trim_end_matches(['.', ' ']).to_string()
}

/// A path as it goes into an ImageMagick command. Commands are split like a POSIX shell, where
/// a backslash can swallow the next character (`\\server` would become `\server`), so on
/// Windows paths use forward slashes, which Windows and ImageMagick both accept.
pub fn for_magick(p: &std::path::Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(p.to_string_lossy().replace('\\', "/"))
    } else {
        p.to_path_buf()
    }
}
