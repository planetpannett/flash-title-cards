//! The fonts installed on this computer, for the font drop-downs (Card styles and the style
//! editor). The list is read once in the background, with each font's real name; fonts are
//! shown in their own lettering as they scroll into view.
use super::theme::*;
use egui::{vec2, FontFamily, FontId, RichText};
use std::collections::{BTreeSet as HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct FontEntry {
    /// "Georgia Bold"
    pub name: String,
    /// the PostScript name ("Georgia-Bold"), to match fonts named in other files
    pub postscript: String,
    /// the file as ImageMagick takes it
    pub file: String,
    pub path: PathBuf,
}

static LIST: OnceLock<Vec<FontEntry>> = OnceLock::new();
static STARTED: OnceLock<()> = OnceLock::new();

fn dirs() -> Vec<PathBuf> {
    let mut d = Vec::new();
    if cfg!(windows) {
        d.push(PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts"));
        if let Ok(l) = std::env::var("LOCALAPPDATA") {
            d.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
        }
    } else {
        d.push(PathBuf::from("/usr/share/fonts"));
        if let Some(h) = std::env::var_os("HOME") {
            d.push(PathBuf::from(h).join(".local/share/fonts"));
        }
    }
    d.push(crate::paths::assets_dir());
    d
}

/// A font file's full name and PostScript name
pub fn names_of(path: &std::path::Path) -> Option<(String, String)> {
    let data = std::fs::read(path).ok()?;
    let face = ttf_parser::Face::parse(&data, 0).ok()?;
    let get = |id: u16| -> Option<String> {
        face.names()
            .into_iter()
            .filter(|n| n.name_id == id)
            .find_map(|n| n.to_string())
            .filter(|s| !s.trim().is_empty())
    };
    let full = get(ttf_parser::name_id::FULL_NAME).or_else(|| get(ttf_parser::name_id::FAMILY))?;
    let ps = get(ttf_parser::name_id::POST_SCRIPT_NAME).unwrap_or_default();
    Some((full, ps))
}

fn scan() -> Vec<FontEntry> {
    let mut out: Vec<FontEntry> = Vec::new();
    fn walk(dir: &std::path::Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && depth < 4 {
                walk(&p, depth + 1, out);
            } else if p.extension().map(|x| matches!(x.to_string_lossy().to_lowercase().as_str(), "ttf" | "otf" | "ttc")).unwrap_or(false) {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    for d in dirs() {
        walk(&d, 0, &mut files);
    }
    for p in files {
        let (name, postscript) = names_of(&p).unwrap_or_else(|| (p.file_stem().unwrap_or_default().to_string_lossy().replace(['-', '_'], " "), String::new()));
        out.push(FontEntry { name, postscript, file: crate::paths::for_magick(&p).display().to_string(), path: p });
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

/// Start reading the list (call early; it takes a moment on a PC with many fonts)
pub fn start() {
    if STARTED.set(()).is_ok() {
        std::thread::spawn(|| {
            let _ = LIST.set(scan());
        });
    }
}

/// The fonts, once read
pub fn list() -> Option<&'static Vec<FontEntry>> {
    start();
    LIST.get()
}

/// The installed font with this PostScript or full name
pub fn find(name: &str) -> Option<FontEntry> {
    let n = name.trim().to_lowercase();
    let squash = |s: &str| s.to_lowercase().replace([' ', '-', '_'], "");
    list()?.iter().find(|f| f.postscript.to_lowercase() == n || f.name.to_lowercase() == n || squash(&f.postscript) == squash(&n) || squash(&f.name) == squash(&n)).cloned()
}

/// A readable name for a font file
pub fn display_name(file: &str) -> String {
    if let Some(l) = list() {
        let squash = |s: &str| s.replace('\\', "/").to_lowercase();
        if let Some(f) = l.iter().find(|f| squash(&f.file) == squash(file)) {
            return f.name.clone();
        }
    }
    std::path::Path::new(file).file_stem().map(|s| s.to_string_lossy().replace(['-', '_'], " ")).unwrap_or_else(|| file.to_string())
}

// ----------------------------------------------------------------- fonts shown in their lettering

struct Previews {
    defs: Option<egui::FontDefinitions>,
    loaded: HashSet<String>,
    failed: HashSet<String>,
}

static PREVIEWS: Mutex<Previews> = Mutex::new(Previews { defs: None, loaded: HashSet::new(), failed: HashSet::new() });

/// Remember the app's own fonts, so preview fonts can be added to them
pub fn set_base(defs: egui::FontDefinitions) {
    PREVIEWS.lock().unwrap().defs = Some(defs);
}

fn family(file: &str) -> FontFamily {
    FontFamily::Name(format!("preview:{file}").into())
}

/// Load these fonts for showing (a few at a time); returns the ones ready to use this frame
fn ensure(ctx: &egui::Context, wanted: &[&FontEntry]) -> HashSet<String> {
    let ready: HashSet<String> = ctx.fonts(|f| f.families()).into_iter().filter_map(|f| match f {
        FontFamily::Name(n) => n.strip_prefix("preview:").map(|s| s.to_string()),
        _ => None,
    }).collect();
    let mut p = PREVIEWS.lock().unwrap();
    let Some(mut defs) = p.defs.clone() else { return ready };
    let mut added = 0;
    for f in wanted {
        if added >= 8 || p.loaded.contains(&f.file) || p.failed.contains(&f.file) {
            continue;
        }
        match std::fs::read(&f.path) {
            Ok(bytes) if bytes.len() < 30_000_000 && ttf_parser::Face::parse(&bytes, 0).is_ok() => {
                let key = format!("preview:{}", f.file);
                defs.font_data.insert(key.clone(), egui::FontData::from_owned(bytes));
                // the app's own font fills in any letters the font hasn't got
                let mut fam = vec![key];
                fam.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
                defs.families.insert(family(&f.file), fam);
                p.loaded.insert(f.file.clone());
                added += 1;
            }
            _ => {
                p.failed.insert(f.file.clone());
            }
        }
    }
    if added > 0 {
        p.defs = Some(defs.clone());
        ctx.set_fonts(defs);
        ctx.request_repaint();
    }
    ready
}

/// A font drop-down: the style's font, a file of your own, or any installed font, searchable.
/// `value` is the font file (None = the style's font). Returns true when it changed.
pub fn font_combo(ui: &mut egui::Ui, id: &str, value: &mut Option<String>, style_font: &str, width: f32, mixed: bool) -> bool {
    let before = value.clone();
    let shown = if mixed {
        "Mixed".to_string()
    } else {
        match value {
            Some(f) => display_name(f),
            None => format!("The style's font ({})", display_name(style_font)),
        }
    };
    let popup_id = ui.make_persistent_id(("font_combo", id));
    let search_id = ui.make_persistent_id(("font_search", id));
    let open = ui.memory(|m| m.is_popup_open(popup_id));
    let btn = egui::Button::new(RichText::new(shown).size(13.5)).fill(FIELD).stroke(egui::Stroke::new(1.0_f32, if open { ACCENT } else { BORDER })).rounding(8.0);
    let resp = ui.add_sized(vec2(width, 32.0), btn);
    arrow(ui.painter(), egui::pos2(resp.rect.right() - 14.0, resp.rect.center().y));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    // opens upwards when there's more room above
    let screen = ui.ctx().screen_rect();
    let where_ = if resp.rect.center().y > screen.center().y { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below };
    // about 14 rows, or as many as fit on the screen on that side
    let room = match where_ {
        egui::AboveOrBelow::Above => resp.rect.top() - screen.top(),
        egui::AboveOrBelow::Below => screen.bottom() - resp.rect.bottom(),
    };
    let list_h = (room - 150.0).clamp(200.0, 430.0);
    egui::popup::popup_above_or_below_widget(ui, popup_id, &resp, where_, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        ui.set_width(width.max(330.0));
        let mut search: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
        let r = ui.add(egui::TextEdit::singleline(&mut search).hint_text("Search fonts…").desired_width(f32::INFINITY));
        if open && !r.has_focus() && search.is_empty() {
            r.request_focus();
        }
        ui.data_mut(|d| d.insert_temp(search_id, search.clone()));
        if ui.add(egui::Button::new(format!("The style's font ({})", display_name(style_font))).frame(false)).clicked() {
            *value = None;
            ui.memory_mut(|m| m.close_popup());
        }
        if ui.add(egui::Button::new(RichText::new("Choose a file…").color(ACCENT_HOVER)).frame(false)).clicked() {
            if let Some(f) = rfd::FileDialog::new().add_filter("Fonts", &["ttf", "otf", "ttc"]).pick_file() {
                *value = Some(crate::paths::for_magick(&f).display().to_string());
            }
            ui.memory_mut(|m| m.close_popup());
        }
        ui.separator();
        let Some(all) = list() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Finding the fonts on this PC…").color(MUTED));
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            return;
        };
        let q = search.trim().to_lowercase();
        let rows: Vec<&FontEntry> = all.iter().filter(|f| q.is_empty() || f.name.to_lowercase().contains(&q)).collect();
        ui.label(RichText::new(format!("{} FONTS ON THIS PC", rows.len())).size(11.0).color(MUTED));
        let row_h = 30.0;
        egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, true]).show_rows(ui, row_h, rows.len(), |ui, range| {
            let visible: Vec<&FontEntry> = rows[range.clone()].to_vec();
            let ready = ensure(ui.ctx(), &visible);
            for f in visible {
                let on = value.as_deref().map(|v| v.replace('\\', "/").eq_ignore_ascii_case(&f.file.replace('\\', "/"))).unwrap_or(false);
                let font = if ready.contains(&f.file) { FontId::new(18.0, family(&f.file)) } else { FontId::proportional(15.0) };
                let text = RichText::new(&f.name).font(font).color(if on { ACCENT_HOVER } else { TEXT });
                let resp = ui
                    .allocate_ui_with_layout(vec2(ui.available_width(), row_h - 2.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::SelectableLabel::new(on, text))
                    })
                    .inner;
                if resp.clicked() {
                    *value = Some(f.file.clone());
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        });
    });
    *value != before
}

/// The little down arrow of a drop-down
pub fn arrow(p: &egui::Painter, c: egui::Pos2) {
    p.add(egui::Shape::convex_polygon(
        vec![egui::pos2(c.x - 4.5, c.y - 2.5), egui::pos2(c.x + 4.5, c.y - 2.5), egui::pos2(c.x, c.y + 3.0)],
        MUTED,
        egui::Stroke::NONE,
    ));
}
