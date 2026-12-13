//! "Import PSD…" on the Card styles page: pick a Photoshop file, say what each layer is, and it
//! becomes a saved design.
use super::theme::*;
use super::App;
use crate::psd_import::{self, Choices, Imported, Role};
use egui::{pos2, vec2, Color32, Rect, RichText, Rounding, Sense, Stroke};
use std::sync::{Arc, Mutex};

pub struct PsdDialog {
    found: Arc<Mutex<Option<Result<Imported, String>>>>,
    imp: Option<Imported>,
    error: Option<String>,
    preview: Option<egui::TextureHandle>,
    picked: Option<usize>,
    name: String,
    title_font: Option<String>,
    title_colour: String,
    index_font: Option<String>,
    index_colour: String,
    index_upper: bool,
}

/// Ask for a PSD and start reading it
pub fn open(app: &mut App, ctx: &egui::Context) {
    // (FTC_PSD_FILE skips the file box, for testing)
    let picked = std::env::var_os("FTC_PSD_FILE").map(std::path::PathBuf::from).or_else(|| rfd::FileDialog::new().add_filter("Photoshop files", &["psd"]).pick_file());
    let Some(path) = picked else { return };
    let found = Arc::new(Mutex::new(None));
    {
        let slot = found.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = psd_import::read(&path);
            *slot.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }
    app.psd_dialog = Some(PsdDialog {
        found,
        imp: None,
        error: None,
        preview: None,
        picked: None,
        name: String::new(),
        title_font: None,
        title_colour: "#FFFFFF".into(),
        index_font: None,
        index_colour: "#FFFFFF".into(),
        index_upper: false,
    });
}

/// The font file for a font the PSD names, if it's installed
fn installed(name: &str) -> Option<String> {
    super::fonts::find(name).map(|f| f.file)
}

pub fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut d) = app.psd_dialog.take() else { return };
    if d.imp.is_none() && d.error.is_none() {
        if let Some(r) = d.found.lock().unwrap().take() {
            match r {
                Ok(imp) => {
                    if let Ok(img) = image::open(&imp.preview) {
                        let img = img.thumbnail(1280, 720).to_rgba8();
                        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                        d.preview = Some(ctx.load_texture("psd-preview", ci, egui::TextureOptions::LINEAR));
                    }
                    // first guesses at the fonts and colours, from the PSD
                    d.title_font = imp.fonts.first().and_then(|f| installed(f));
                    d.index_font = imp.fonts.get(1).or(imp.fonts.first()).and_then(|f| installed(f));
                    if let Some(l) = imp.layers.iter().find(|l| l.role == Role::Title) {
                        d.title_colour = l.colour.clone();
                    }
                    if let Some(l) = imp.layers.iter().find(|l| l.role == Role::Index) {
                        d.index_colour = l.colour.clone();
                        d.index_upper = l.name.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
                    }
                    d.name = imp.file_name.trim_end_matches(".psd").trim_end_matches(".PSD").to_string();
                    d.imp = Some(imp);
                }
                Err(e) => d.error = Some(e),
            }
        }
    }
    let mut open = true;
    let mut go = false;
    let mut cancel = false;
    let title = d.imp.as_ref().map(|i| format!("Import PSD – {}", i.file_name)).unwrap_or_else(|| "Import PSD".into());
    egui::Window::new(title)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .fixed_size(vec2(1060.0, 0.0))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            if let Some(e) = &d.error {
                ui.label(RichText::new(e).color(BAD));
                return;
            }
            let Some(imp) = d.imp.as_mut() else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Reading the layers…").color(MUTED));
                });
                return;
            };
            muted(ui, "Choose what each layer becomes. The title and the season and episode text go where those layers are, as big as they are; the layers kept are drawn on every card. It's saved as a design – right-click a series and choose Use a saved design.");
            if (imp.width as f64 / imp.height as f64 - 16.0 / 9.0).abs() > 0.05 {
                ui.label(RichText::new(format!("This PSD is {} × {} – it will be stretched to 16:9.", imp.width, imp.height)).size(12.5).color(WARN));
            }
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                // the PSD with its layers outlined
                ui.vertical(|ui| {
                    let (rect, resp) = ui.allocate_exact_size(vec2(560.0, 315.0), Sense::click());
                    let p = ui.painter_at(rect);
                    p.rect_filled(rect, Rounding::same(8.0), TITLE_BAR);
                    if let Some(t) = &d.preview {
                        p.image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    let to_screen = |r: [f64; 4]| {
                        Rect::from_min_size(
                            pos2(rect.left() + (r[0] / 3200.0) as f32 * rect.width(), rect.top() + (r[1] / 1800.0) as f32 * rect.height()),
                            vec2((r[2] / 3200.0) as f32 * rect.width(), (r[3] / 1800.0) as f32 * rect.height()),
                        )
                    };
                    let mut hit = None;
                    for (i, l) in imp.layers.iter().enumerate() {
                        if matches!(l.role, Role::Picture | Role::Leave) {
                            continue;
                        }
                        let r = to_screen(l.rect).expand(2.0);
                        let on = d.picked == Some(i);
                        let col = match l.role {
                            Role::Title | Role::Index => ACCENT,
                            Role::Logo => Color32::from_rgb(120, 170, 255),
                            _ => Color32::from_white_alpha(110),
                        };
                        p.rect_stroke(r, Rounding::same(3.0), Stroke::new(if on { 2.5_f32 } else { 1.2_f32 }, col));
                        if resp.hover_pos().map(|pp| r.contains(pp)).unwrap_or(false) {
                            hit = Some(i);
                        }
                    }
                    if resp.clicked() {
                        d.picked = hit;
                    }
                    ui.label(RichText::new(format!("{} · {} × {} · {} layers", imp.file_name, imp.width, imp.height, imp.layers.len())).size(12.0).color(MUTED));
                    ui.add_space(8.0);
                    // fonts and colours for the text
                    egui::Grid::new("psd_text").num_columns(3).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                        ui.label(RichText::new("Title").size(13.0).color(SOFT));
                        super::fonts::font_combo(ui, "psd_title_font", &mut d.title_font, "dictionary/Georgia.ttf", 300.0, false);
                        super::styles_page::colour_swatch(ui, "psd_title_colour", &mut d.title_colour, "#FFFFFF", &[]);
                        ui.end_row();
                        ui.label(RichText::new("Season text").size(13.0).color(SOFT));
                        super::fonts::font_combo(ui, "psd_index_font", &mut d.index_font, "dictionary/Georgia.ttf", 300.0, false);
                        super::styles_page::colour_swatch(ui, "psd_index_colour", &mut d.index_colour, "#FFFFFF", &[]);
                        ui.end_row();
                    });
                    switch(ui, &mut d.index_upper, "Season text in capitals");
                    if !imp.fonts.is_empty() {
                        let missing: Vec<&String> = imp.fonts.iter().filter(|f| installed(f).is_none()).collect();
                        let line = if missing.is_empty() {
                            format!("Fonts in the PSD: {}", imp.fonts.join(", "))
                        } else {
                            format!("Fonts in the PSD: {} – not installed: {}", imp.fonts.join(", "), missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))
                        };
                        ui.add(egui::Label::new(RichText::new(line).size(12.0).color(MUTED)).wrap());
                    }
                });
                ui.add_space(12.0);
                // the layers, top first
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        let n = imp.layers.len();
                        for i in (0..n).rev() {
                            let on = d.picked == Some(i);
                            let l = &mut imp.layers[i];
                            egui::Frame::none()
                                .fill(if on { ACCENT_DIM } else { FIELD })
                                .stroke(Stroke::new(1.0_f32, if on { ACCENT } else { BORDER }))
                                .rounding(8.0)
                                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (dot, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                        let c = super::styles_page::parse_colour_alpha(&l.colour).unwrap_or(Color32::GRAY);
                                        ui.painter().rect_filled(dot, Rounding::same(3.0), c);
                                        let name = if l.name.trim().is_empty() { format!("Layer {}", i + 1) } else { l.name.clone() };
                                        let r = ui
                                            .allocate_ui_with_layout(vec2(200.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                ui.set_min_width(200.0);
                                                ui.add(egui::Label::new(RichText::new(name).size(13.0).strong()).truncate().sense(Sense::click()))
                                            })
                                            .inner;
                                        if r.clicked() {
                                            d.picked = Some(i);
                                        }
                                        egui::ComboBox::from_id_salt(("psd_role", i)).width(200.0).selected_text(l.role.label()).show_ui(ui, |ui| {
                                            for role in Role::ALL {
                                                ui.selectable_value(&mut l.role, role, role.label());
                                            }
                                        });
                                    });
                                    let info = l.role.info();
                                    if !info.is_empty() {
                                        ui.label(RichText::new(info).size(11.5).color(MUTED));
                                    }
                                });
                            ui.add_space(4.0);
                        }
                    });
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Design name").size(13.0).color(SOFT));
                text_field(ui, &mut d.name, "Name", false, 300.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary(ui, "Import as design").clicked() {
                        go = true;
                    }
                    if ui.add_sized(vec2(90.0, 34.0), egui::Button::new("Cancel").fill(RAISED).rounding(8.0)).clicked() {
                        cancel = true;
                    }
                });
            });
        });
    if go {
        if let Some(imp) = &d.imp {
            let ch = Choices {
                name: d.name.clone(),
                title_font: d.title_font.clone(),
                title_colour: d.title_colour.clone(),
                index_font: d.index_font.clone(),
                index_colour: d.index_colour.clone(),
                index_upper: d.index_upper,
            };
            let design = psd_import::design(imp, &ch);
            if !imp.layers.iter().any(|l| l.role == Role::Title) {
                app.toast("Pick which layer is the title first", false);
                app.psd_dialog = Some(d);
                return;
            }
            app.settings.designs.retain(|x| !x.name.eq_ignore_ascii_case(&design.name));
            app.settings.designs.push(design.clone());
            app.settings.designs.sort_by_key(|x| x.name.to_lowercase());
            app.draft.designs = app.settings.designs.clone();
            let _ = app.settings.save();
            app.toast(format!("Imported \"{}\" – right-click a series and choose Use a saved design", design.name), true);
            app.design_clip = Some(super::designs_ui::DesignClip { design, from: String::new() });
        }
        open = false;
    }
    if cancel {
        open = false;
    }
    if open {
        app.psd_dialog = Some(d);
    }
}
