//! Check cut-outs (Sticker Cut): every episode's cut-out for a series in one grid, with the ones
//! the app isn't sure of picked out, so a bad one can be found and fixed (click → Edit style on
//! its Cut-out tab).

use super::theme::*;
use super::App;
use crate::cutout::{self, Kind};
use egui::{vec2, Color32, RichText, Sense};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)]
pub enum Flag {
    Fine,
    /// nobody found
    Nobody,
    /// the cut-out takes nearly the whole picture
    Whole,
    FixedByHand,
    /// set to no cut-out by hand
    NoneByHand,
    /// no picture downloaded yet
    NoPicture,
}

impl Flag {
    fn label(self) -> &'static str {
        match self {
            Flag::Fine => "",
            Flag::Nobody => "Nobody found",
            Flag::Whole => "Covers the whole picture",
            Flag::FixedByHand => "Fixed by hand",
            Flag::NoneByHand => "No cut-out (by hand)",
            Flag::NoPicture => "No picture yet",
        }
    }
    fn colour(self) -> Color32 {
        match self {
            Flag::Nobody => BAD,
            Flag::Whole => WARN,
            Flag::FixedByHand | Flag::NoneByHand => OK,
            _ => MUTED,
        }
    }
    fn needs_look(self) -> bool {
        matches!(self, Flag::Nobody | Flag::Whole)
    }
}

struct Entry {
    ep_key: String,
    label: String,
    flag: Flag,
    thumb: Option<egui::ColorImage>,
}

pub struct CutCheck {
    series: String,
    /// 0 = all, 1 = needs a look, 2 = fixed by hand
    filter: u8,
    found: Arc<Mutex<Vec<Entry>>>,
    total: usize,
    textures: std::collections::HashMap<String, egui::TextureHandle>,
}

/// Open the grid for a series (the cut-outs are looked at in the background, one by one)
pub fn open(app: &mut App, series_key: &str) {
    let Some(series) = app.lib.find(series_key).cloned() else { return };
    let cfg = app.lib.config_for(series_key);
    let found: Arc<Mutex<Vec<Entry>>> = Arc::new(Mutex::new(Vec::new()));
    let eps: Vec<_> = series.episodes.iter().filter(|e| e.season > 0).cloned().collect();
    let total = eps.len();
    let (s, slot) = (app.settings.clone(), found.clone());
    std::thread::spawn(move || {
        for ep in eps {
            let (_, opts) = crate::engine::options_for(&s, &cfg, &ep.key);
            let everyone = opts.values.get("cut_out").map(|v| v.eq_ignore_ascii_case("everyone")).unwrap_or(false);
            let kind = Kind::choose(opts.values.get("cut_out_model").map(String::as_str).unwrap_or("auto"), &series.library);
            let picture = crate::engine::source_path(&series, &ep);
            let label = format!("S{:02}E{:02} · {}", ep.season, ep.episode, ep.title);
            let (flag, mask) = if !picture.exists() {
                (Flag::NoPicture, None)
            } else if cutout::hand_none(&picture) {
                (Flag::NoneByHand, None)
            } else if let Some(m) = cutout::hand_mask(&picture) {
                (Flag::FixedByHand, Some(m))
            } else {
                // as the card would: the other model has a look if the first finds nobody
                let c = cutout::for_picture(&picture, everyone, kind).ok().flatten().or_else(|| cutout::for_picture(&picture, everyone, kind.other()).ok().flatten());
                match c.and_then(|c| image::open(&c.mask).ok()).map(|m| m.to_luma8()) {
                    None => (Flag::Nobody, None),
                    Some(m) => {
                        let share = m.pixels().filter(|p| p[0] >= 128).count() as f64 / (m.width() * m.height()).max(1) as f64;
                        (if share > 0.85 { Flag::Whole } else { Flag::Fine }, Some(m))
                    }
                }
            };
            let thumb = image::open(&picture).ok().map(|img| thumbnail(&img.to_rgb8(), mask.as_ref()));
            if let Ok(mut f) = slot.lock() {
                f.push(Entry { ep_key: ep.key.clone(), label, flag, thumb });
            }
        }
    });
    app.cut_check = Some(CutCheck { series: series_key.to_string(), filter: 0, found, total, textures: Default::default() });
}

/// A small copy of the picture: the cut-out bright with an amber edge, the rest dimmed
fn thumbnail(img: &image::RgbImage, mask: Option<&image::GrayImage>) -> egui::ColorImage {
    let (tw, th) = (320usize, 180usize);
    let small = image::imageops::resize(img, tw as u32, th as u32, image::imageops::FilterType::Triangle);
    let m = mask.map(|m| image::imageops::resize(m, tw as u32, th as u32, image::imageops::FilterType::Triangle));
    let mut out = egui::ColorImage::new([tw, th], Color32::BLACK);
    for y in 0..th {
        for x in 0..tw {
            let p = small.get_pixel(x as u32, y as u32);
            let k = m.as_ref().map(|m| m.get_pixel(x as u32, y as u32)[0]).unwrap_or(255);
            let on = k >= 128;
            let edge = m.is_some()
                && on
                && [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    nx < 0 || ny < 0 || nx >= tw as i32 || ny >= th as i32 || m.as_ref().unwrap().get_pixel(nx as u32, ny as u32)[0] < 128
                });
            out.pixels[y * tw + x] = if edge {
                Color32::from_rgb(229, 160, 13)
            } else {
                let f = if m.is_some() { 0.32 + 0.68 * k as f32 / 255.0 } else { 0.45 };
                Color32::from_rgb((p[0] as f32 * f) as u8, (p[1] as f32 * f) as u8, (p[2] as f32 * f) as u8)
            };
        }
    }
    out
}

/// The grid window
pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut cc) = app.cut_check.take() else { return };
    let title = app.lib.find(&cc.series).map(|s| s.title.clone()).unwrap_or_default();
    let mut open = true;
    let mut go: Option<String> = None;
    // pictures ready since last time become textures
    {
        let mut f = cc.found.lock().unwrap();
        for e in f.iter_mut() {
            if let Some(img) = e.thumb.take() {
                cc.textures.insert(e.ep_key.clone(), ctx.load_texture(format!("cutcheck-{}", e.ep_key), img, egui::TextureOptions::LINEAR));
            }
        }
    }
    let entries: Vec<(String, String, Flag)> = cc.found.lock().unwrap().iter().map(|e| (e.ep_key.clone(), e.label.clone(), e.flag)).collect();
    let done = entries.len();
    egui::Window::new(format!("{title} – check cut-outs"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(1100.0, 720.0))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let needs = entries.iter().filter(|e| e.2.needs_look()).count();
            let fixed = entries.iter().filter(|e| matches!(e.2, Flag::FixedByHand | Flag::NoneByHand)).count();
            ui.horizontal(|ui| {
                for (i, label) in [(0u8, format!("All ({done})")), (1, format!("Needs a look ({needs})")), (2, format!("Fixed by hand ({fixed})"))] {
                    let on = cc.filter == i;
                    let b = egui::Button::new(RichText::new(label).size(12.5).color(if on { ON_ACCENT } else { TEXT })).fill(if on { ACCENT } else { RAISED }).rounding(7.0).min_size(vec2(0.0, 26.0));
                    if ui.add(b).clicked() {
                        cc.filter = i;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if done < cc.total {
                        ui.label(RichText::new(format!("Looking at {} of {}…", done + 1, cc.total)).size(12.5).color(MUTED));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
                    } else {
                        ui.label(RichText::new("Click a card to fix its cut-out").size(12.5).color(MUTED));
                    }
                });
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
                    for (key, label, flag) in &entries {
                        let show = match cc.filter {
                            1 => flag.needs_look(),
                            2 => matches!(flag, Flag::FixedByHand | Flag::NoneByHand),
                            _ => true,
                        };
                        if !show {
                            continue;
                        }
                        let (rect, resp) = ui.allocate_exact_size(vec2(256.0, 168.0), Sense::click());
                        let img_rect = egui::Rect::from_min_size(rect.min, vec2(256.0, 144.0));
                        let p = ui.painter();
                        match cc.textures.get(key) {
                            Some(t) => {
                                p.image(t.id(), img_rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            None => {
                                p.rect_filled(img_rect, 6.0, TITLE_BAR);
                            }
                        }
                        if flag.needs_look() {
                            p.rect_stroke(img_rect, 6.0, egui::Stroke::new(2.0_f32, flag.colour()));
                        } else if resp.hovered() {
                            p.rect_stroke(img_rect, 6.0, egui::Stroke::new(2.0_f32, ACCENT));
                        }
                        if *flag != Flag::Fine {
                            let t = flag.label();
                            let galley = p.layout_no_wrap(t.to_string(), egui::FontId::proportional(11.5), flag.colour());
                            let r = egui::Rect::from_min_size(img_rect.min + vec2(8.0, 8.0), galley.size() + vec2(12.0, 6.0));
                            p.rect_filled(r, 9.0, Color32::from_black_alpha(190));
                            p.galley(r.min + vec2(6.0, 3.0), galley, flag.colour());
                        }
                        p.text(egui::pos2(rect.left() + 2.0, img_rect.bottom() + 6.0), egui::Align2::LEFT_TOP, label, egui::FontId::proportional(12.0), SOFT);
                        if resp.on_hover_text("Fix this cut-out").clicked() {
                            go = Some(key.clone());
                        }
                    }
                });
            });
        });
    if let Some(ep) = go {
        let series = cc.series.clone();
        super::editor_page::open_for_card(app, &series, Some(&ep));
        if let Some(ed) = app.editor.as_mut() {
            ed.cut_mode = true;
        }
        return;
    }
    if open {
        app.cut_check = Some(cc);
    }
}
