//! Card styles: every style as a picture; pick one to preview it with your settings and
//! change its options.
use super::theme::*;
use super::App;
use crate::engine;
use crate::library::Library;
use crate::pipeline::{self, CardOptions, StyleInfo};
use egui::{pos2, vec2, Color32, RichText, Rounding, Sense, Stroke};
use std::time::{Duration, Instant};

pub fn show(app: &mut App, ctx: &egui::Context) {
    if pipeline::style(&app.style_sel).is_none() {
        app.style_sel = "standard".into();
    }
    egui::SidePanel::right("style_panel")
        .exact_width(460.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(SIDE).inner_margin(20.0).stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))))
        .show(ctx, |ui| panel(app, ctx, ui));
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::symmetric(24.0, 20.0)))
        .show(ctx, |ui| gallery(app, ctx, ui));
    apply_dialog(app, ctx);
    super::designs_ui::saved_designs_window(app, ctx);
    super::psd_ui::dialog(app, ctx);
    debounce_preview(app, ctx);
}

fn gallery(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            heading(ui, "Card styles");
            ui.label(RichText::new("34 styles from TitleCardMaker and 37 of our own. Click one to preview and set it up.").color(MUTED));
            let n = app.settings.designs.len();
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(RichText::new(format!("Saved designs ({n}) ›")).size(13.0).color(ACCENT_HOVER)).frame(false))
                    .on_hover_text("Designs you've copied from a card and kept under a name")
                    .clicked()
                {
                    app.designs_open = true;
                }
                ui.add_space(10.0);
                if ui
                    .add(egui::Button::new(RichText::new("Import PSD… ›").size(13.0).color(ACCENT_HOVER)).frame(false))
                    .on_hover_text("Make a design from a Photoshop file")
                    .clicked()
                {
                    super::psd_ui::open(app, ctx);
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Max), |ui| {
            field(ui, "Find a style", |ui| text_field(ui, &mut app.style_search, "Search styles…", false, 220.0));
        });
    });
    ui.add_space(12.0);
    let q = app.style_search.to_lowercase();
    let list: Vec<&StyleInfo> =
        pipeline::styles().iter().filter(|s| !s.hidden).filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q)).collect();
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        let width = ui.available_width();
        let gap = 12.0;
        let cols = ((width + gap) / (170.0 + gap)).floor().max(1.0) as usize;
        let w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
        for row in list.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for s in row {
                    let h = w * 9.0 / 16.0;
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, h + 32.0), Sense::click());
                    let selected = app.style_sel == s.identifier;
                    ui.painter().rect_filled(rect, Rounding::same(10.0), PANEL);
                    let img = egui::Rect::from_min_size(rect.min, vec2(w, h));
                    if let Some(t) = app.example(&s.example) {
                        ui.painter().image(t.id(), img, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.painter().text(
                        pos2(rect.left() + 10.0, img.bottom() + 16.0),
                        egui::Align2::LEFT_CENTER,
                        &s.name,
                        bold(13.0),
                        TEXT,
                    );
                    if s.identifier == app.settings.default_style {
                        ui.painter().text(
                            pos2(rect.right() - 10.0, img.bottom() + 16.0),
                            egui::Align2::RIGHT_CENTER,
                            "Default",
                            bold(11.0),
                            ACCENT_HOVER,
                        );
                    }
                    let stroke = if selected {
                        Stroke::new(2.0_f32, ACCENT)
                    } else if resp.hovered() {
                        Stroke::new(1.0_f32, Color32::from_rgb(80, 86, 96))
                    } else {
                        Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))
                    };
                    ui.painter().rect_stroke(rect, Rounding::same(10.0), stroke);
                    if resp.clicked() && !selected {
                        app.style_sel = s.identifier.clone();
                        let mut pv = app.preview.lock().unwrap();
                        pv.file = None;
                        pv.error = None;
                    }
                }
            });
            ui.add_space(gap - 8.0);
        }
    });
}

/// The options being edited for this style
fn opts_for(app: &mut App, style: &str) -> CardOptions {
    if let Some(o) = app.style_opts.get(style) {
        return o.clone();
    }
    let o = app.settings.options_for_style(style);
    app.style_opts.insert(style.to_string(), o.clone());
    o
}

fn value_text(v: &Option<serde_json::Value>) -> String {
    match v {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn panel(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui) {
    let style = pipeline::style(&app.style_sel).unwrap().clone();
    let mut opts = opts_for(app, &style.identifier);
    let before = opts.clone();

    // a series' design brought in (Use this design in Card styles)
    if app.design_from.is_some() && app.design_from_style.as_deref() != Some(style.identifier.as_str()) {
        app.design_from = None;
    }
    if let Some((_, title)) = app.design_from.clone() {
        egui::Frame::none()
            .fill(Color32::from_rgb(42, 36, 16))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(90, 69, 18)))
            .rounding(8.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(RichText::new(format!("Loaded from {title}. Change it, then Apply to series… to use it there or on other series.")).size(12.5)).wrap());
                    if ui.add(egui::Button::new("✕").frame(false)).on_hover_text("Hide").clicked() {
                        app.design_from = None;
                    }
                });
            });
        ui.add_space(8.0);
    }

    // preview
    let pv = app.preview.lock().unwrap();
    let preview_file = pv.file.clone().filter(|_| pv.style == style.identifier);
    let busy = pv.busy;
    let error = pv.error.clone().filter(|_| pv.style == style.identifier);
    drop(pv);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(10.0), TITLE_BAR);
    let tex = match &preview_file {
        Some(f) => app.images.get(f, 1280),
        None => {
            app.example(&style.example)
        }
    };
    if let Some(t) = tex {
        ui.painter().image(t.id(), rect, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    if busy {
        ui.painter().rect_filled(rect, Rounding::same(10.0), Color32::from_black_alpha(120));
        ui.put(rect, egui::Spinner::new().size(28.0));
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(&style.name).font(bold(20.0)));
        if app.settings.style_options.contains_key(&style.identifier) {
            pill(ui, "Edited", ACCENT_DIM, ACCENT_HOVER);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if preview_file.is_some() { "Your preview" } else { "Example from TitleCardMaker" };
            muted(ui, label);
        });
    });
    if let Some(e) = &error {
        ui.label(RichText::new(format!("Preview failed: {e}")).size(12.5).color(BAD));
    }
    ui.horizontal(|ui| {
        if small_button(ui, "Move text…").on_hover_text("Drag the text around the card, centre it and reset the style").clicked() {
            app.style_opts.insert(style.identifier.clone(), opts.clone());
            super::editor_page::open(app, &style.identifier);
        }
        if small_button(ui, "Refresh preview").clicked() {
            start_preview(app, ctx, &style.identifier, &opts);
        }
        let using = preview_source_name(app);
        // a long series name is cut short rather than widening the panel
        ui.add(egui::Label::new(RichText::new(format!("Uses {using}")).size(13.0).color(MUTED)).truncate());
    });

    ui.add_space(6.0);
    // room for the buttons at the bottom (and the "unsaved changes" line when it shows)
    let unsaved_line = !is_saved_default(app, &style.identifier, &opts) && app.settings.default_style != style.identifier;
    let confirm_line = app.style_reset_confirm.as_deref() == Some(style.identifier.as_str());
    let room = 52.0 + if unsaved_line { 44.0 } else { 0.0 } + if confirm_line { 40.0 } else { 0.0 };
    egui::ScrollArea::vertical().auto_shrink([false; 2]).max_height(ui.available_height() - room).show(ui, |ui| {
        ui.label(RichText::new(&style.description).size(12.5).color(MUTED));
        if !style.creators.is_empty() {
            ui.label(RichText::new(format!("By {}", style.creators.join(", "))).size(12.0).color(Color32::from_rgb(120, 126, 135)));
        }
        ui.add_space(8.0);
        position_row(app, ui, ctx, &style.identifier, &mut opts);
        if style.uses_source_images {
            ui.add_space(6.0);
            clear_spot_rows(app, ui, &style.identifier, &mut opts);
        }
        ui.add_space(8.0);
        caps(ui, "Text");
        let presets = app.settings.gradient_presets.clone();
        let mut new_preset: Option<(String, String)> = None;
        egui::Grid::new("text_opts").num_columns(2).spacing(vec2(12.0, 10.0)).show(ui, |ui| {
            if style.supports_custom_fonts || style.has_field("font_file") {
                field(ui, "Font", |ui| {
                    super::fonts::font_combo(ui, "style_font", &mut opts.font_file, &style.font_file, 250.0, false);
                });
            }
            if style.has_field("font_color") {
                if let Some(p) = font_colour_field(ui, &mut opts, &style.font_color, &presets) {
                    new_preset = Some(p);
                }
            }
            ui.end_row();
            if style.has_field("font_color") {
                episode_colour_field(ui, &mut opts);
                ui.label("");
                ui.end_row();
            }
            for (key, label, hint) in [
                ("font_size", "Font size", "1.0"),
                ("font_kerning", "Letter spacing", "1.0"),
                ("ftc_line_spacing", "Line spacing", "1.0"),
                ("font_interword_spacing", "Word spacing", "0"),
                ("font_vertical_shift", "Move text up/down", "0"),
                ("font_stroke_width", "Outline width", "1.0"),
            ]
            .iter()
            // Line spacing (a multiple) is offered wherever the style has its own line spacing
            .filter(|(k, _, _)| style.has_field(if *k == "ftc_line_spacing" { "font_interline_spacing" } else { k }))
            .collect::<Vec<_>>()
            .chunks(2)
            .flat_map(|c| c.iter().copied().chain(std::iter::once(&("", "", ""))))
            {
                if key.is_empty() {
                    ui.end_row();
                    continue;
                }
                number_field(ui, label, &mut opts, key, hint);
            }
            if style.has_field("season_text") {
                field(ui, "Season text", |ui| {
                    let hint = style.season_text_format.clone().unwrap_or_else(|| "Season {season_number}".into());
                    text_field(ui, &mut opts.season_text_format, &hint, false, 190.0)
                });
            }
            if style.has_field("episode_text") {
                field(ui, "Episode text", |ui| {
                    text_field(ui, &mut opts.episode_text_format, &style.episode_text_format, false, 190.0)
                });
            }
            ui.end_row();
            field(ui, "Title case", |ui| {
                let label = |c: &str| match c {
                    "" => format!("Style default ({})", style.font_case),
                    "source" => "As written".to_string(),
                    other => other[..1].to_uppercase() + &other[1..],
                };
                egui::ComboBox::from_id_salt("case").selected_text(label(&opts.font_case)).width(180.0).show_ui(ui, |ui| {
                    for c in ["", "upper", "lower", "title", "source", "blank"] {
                        ui.selectable_value(&mut opts.font_case, c.to_string(), label(c));
                    }
                });
            });
            ui.vertical(|ui| {
                if style.has_field("hide_season_text") {
                    switch(ui, &mut opts.hide_season_text, "Hide season text");
                }
                if style.has_field("hide_episode_text") {
                    switch(ui, &mut opts.hide_episode_text, "Hide episode text");
                }
            });
            ui.end_row();
        });
        muted(ui, "Text formats can use {season_number}, {episode_number}, {to_cardinal(episode_number)}, {series_name}…");
        if let Some(p) = new_preset {
            if !app.settings.gradient_presets.contains(&p) {
                app.settings.gradient_presets.push(p.clone());
                app.draft.gradient_presets.push(p);
                let _ = app.settings.save();
                app.toast("Gradient saved – it's with the presets now".to_string(), true);
            }
        }

        ui.add_space(10.0);
        caps(ui, &format!("{} options", style.name));
        if style.extras.is_empty() {
            muted(ui, "This style has no extra options.");
        }
        let used = used_colours(&opts);
        let effects: Vec<&pipeline::Extra> = style.extras.iter().filter(|e| is_effect(&e.identifier)).collect();
        let others: Vec<&pipeline::Extra> = style.extras.iter().filter(|e| !is_effect(&e.identifier)).collect();
        if others.is_empty() && !style.extras.is_empty() {
            muted(ui, "Everything this style has is under Effects.");
        }
        egui::Grid::new("extras").num_columns(2).spacing(vec2(12.0, 8.0)).striped(false).show(ui, |ui| {
            for ex in others {
                let r = ui.label(RichText::new(&ex.name).size(13.0).color(SOFT));
                let tip = format!("{}\n{}", ex.description, ex.tooltip);
                r.on_hover_text(tip.trim());
                let default = value_text(&ex.default);
                let mut value = opts.values.get(&ex.identifier).cloned().unwrap_or_default();
                match &ex.allowed_values {
                    _ if super::shape_picker::is_shape_option(&ex.identifier) => {
                        super::shape_picker::picker(ui, &ex.identifier, &mut value, &default);
                    }
                    Some(allowed) if !allowed.is_empty() => {
                        let shown = if value.is_empty() { format!("Default ({default})") } else { value.clone() };
                        egui::ComboBox::from_id_salt(&ex.identifier).selected_text(shown).width(200.0).show_ui(ui, |ui| {
                            ui.selectable_value(&mut value, String::new(), format!("Default ({default})"));
                            for a in allowed {
                                let t = value_text(&Some(a.clone()));
                                ui.selectable_value(&mut value, t.clone(), t);
                            }
                        });
                    }
                    _ if is_colour_option(&ex.identifier) => {
                        ui.horizontal(|ui| {
                            colour_swatch(ui, &ex.identifier, &mut value, &default, &used);
                            text_field(ui, &mut value, if default.is_empty() { "Default" } else { &default }, false, 158.0);
                        });
                    }
                    _ => {
                        text_field(ui, &mut value, if default.is_empty() { "Default" } else { &default }, false, 200.0);
                    }
                }
                if value.is_empty() {
                    opts.values.remove(&ex.identifier);
                } else {
                    opts.values.insert(ex.identifier.clone(), value);
                }
                ui.end_row();
            }
        });
        if !effects.is_empty() {
            ui.add_space(10.0);
            caps(ui, "Effects");
            effects_section(ui, &effects, &mut opts, &used);
        }
        if style.needs_logo {
            ui.add_space(6.0);
            muted(ui, "This style uses the series logo from Plex.");
        }
        if !style.uses_source_images {
            muted(ui, "This style doesn't use the episode picture.");
        }
    });

    if opts != before {
        app.style_opts.insert(style.identifier.clone(), opts.clone());
        // redraw the preview a moment after you stop changing things
        app.preview_wanted = Some(Instant::now());
    }
    // a style you've just picked is previewed straight away, on one of your episodes
    {
        let pv = app.preview.lock().unwrap();
        let shown = pv.style == style.identifier && (pv.file.is_some() || pv.error.is_some());
        let busy_here = pv.busy && pv.style == style.identifier;
        drop(pv);
        if !shown && !busy_here && app.preview_wanted.is_none() {
            app.preview_wanted = Some(Instant::now() - Duration::from_secs(5));
        }
    }

    // buttons
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.horizontal(|ui| {
            let saved = app.settings.options_for_style(&style.identifier);
            let is_default = app.settings.default_style == style.identifier;
            if is_default {
                ui.add_enabled_ui(opts != saved, |ui| {
                    if secondary(ui, "Save changes").clicked() {
                        app.save_style_options(&style.identifier, opts.clone());
                        app.toast(format!("{} saved", style.name), true);
                    }
                });
            } else if secondary(ui, "Set as default style").clicked() {
                app.settings.default_style = style.identifier.clone();
                app.draft.default_style = style.identifier.clone();
                app.save_style_options(&style.identifier, opts.clone());
                app.toast(format!("{} is now the default style", style.name), true);
            }
            reset_button(app, ui, &style.identifier, &opts);
            if primary(ui, "Apply to series…").clicked() {
                let mut d = super::ApplyDialog::new(None);
                // loaded from a series: that series is ticked to start with
                if let Some((k, _)) = app.design_from.as_ref().filter(|_| app.style_sel == style.identifier) {
                    d.chosen.insert(k.clone());
                }
                app.apply_dialog = Some(d);
            }
        });
        reset_confirm_row(app, ui, &style.identifier, &style.name, &opts);
        if !is_saved_default(app, &style.identifier, &opts) && app.settings.default_style != style.identifier {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if small_button(ui, "Save changes").clicked() {
                    app.save_style_options(&style.identifier, opts.clone());
                    app.toast(format!("{} saved", style.name), true);
                }
                muted(ui, "Unsaved changes to this style");
            });
        }
    });
}

/// Reset to default: every option, position and effect of the style back to how it comes
fn reset_button(app: &mut App, ui: &mut egui::Ui, id: &str, opts: &CardOptions) {
    let undo = app.style_reset_undo.as_ref().filter(|(s, _)| s == id).map(|(_, o)| o.clone());
    if let Some(old) = undo {
        if secondary(ui, "Undo reset").clicked() {
            app.style_opts.insert(id.to_string(), old);
            app.style_reset_undo = None;
            app.preview_wanted = Some(Instant::now());
        }
        return;
    }
    ui.add_enabled_ui(*opts != CardOptions::default(), |ui| {
        if secondary(ui, "Reset to default").on_hover_text("Put every option, position and effect of this style back to how it comes").clicked() {
            app.style_reset_confirm = Some(id.to_string());
        }
    });
}

fn reset_confirm_row(app: &mut App, ui: &mut egui::Ui, id: &str, name: &str, opts: &CardOptions) {
    if app.style_reset_confirm.as_deref() != Some(id) {
        return;
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Put {name} back to how it comes?")).color(TEXT));
        if small_button(ui, "Reset").clicked() {
            app.style_reset_undo = Some((id.to_string(), opts.clone()));
            app.style_opts.insert(id.to_string(), CardOptions::default());
            app.style_reset_confirm = None;
            app.preview_wanted = Some(Instant::now());
            app.toast(format!("{name} is back to its defaults – Undo reset brings your changes back (Save changes to keep it)"), true);
        }
        if small_button(ui, "Cancel").clicked() {
            app.style_reset_confirm = None;
        }
    });
}

/// Font colour: Solid (one colour, as before) or Gradient (a second colour and a direction; the
/// blend runs across the title itself)
/// Built-in gradients (name, from, to)
const GRADIENT_PRESETS: [(&str, &str, &str); 4] = [("Sunset", "#FFB347", "#FF3D7F"), ("Ocean", "#4FACFE", "#00F2FE"), ("Gold", "#F7E27A", "#C9963A"), ("Dusk", "#B06AB3", "#4568DC")];

/// A clickable strip showing a gradient
fn gradient_swatch(ui: &mut egui::Ui, a: Color32, b: Color32, w: f32, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click());
    let steps = 16;
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let c = Color32::from_rgb(
            (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
            (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
            (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        );
        let x0 = rect.left() + rect.width() * i as f32 / steps as f32;
        ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x0 + rect.width() / steps as f32 + 0.5, rect.bottom())), 0.0, c);
    }
    if resp.hovered() {
        ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.5_f32, ACCENT));
    }
    resp.on_hover_text(tip)
}

/// Season & episode text colour: the style's own (Solid), a gradient of its own, or the same
/// gradient as the title
fn episode_colour_field(ui: &mut egui::Ui, opts: &mut CardOptions) {
    let used = used_colours(opts);
    field(ui, "Season & episode text", |ui| {
        ui.vertical(|ui| {
            let now = opts.values.get("ftc_index_gradient").cloned().unwrap_or_default();
            let mode = if now.is_empty() { 0 } else if now == "same" { 2 } else { 1 };
            ui.horizontal(|ui| {
                for (m, label, tip) in [(0, "Solid", "The style's own colours"), (1, "Gradient", "A gradient of its own"), (2, "Same as title", "The title's gradient (or the title's colour blending into the episode text's)")] {
                    let picked = mode == m;
                    let b = egui::Button::new(RichText::new(label).size(12.0).color(if picked { ON_ACCENT } else { TEXT })).fill(if picked { ACCENT } else { RAISED }).rounding(7.0).min_size(vec2(0.0, 26.0));
                    if ui.add(b).on_hover_text(tip).clicked() && !picked {
                        match m {
                            0 => {
                                opts.values.remove("ftc_index_gradient");
                                opts.values.remove("ftc_index_gradient_from");
                            }
                            1 => {
                                opts.values.insert("ftc_index_gradient".into(), "#4FACFE".into());
                            }
                            _ => {
                                opts.values.insert("ftc_index_gradient".into(), "same".into());
                                opts.values.remove("ftc_index_gradient_from");
                            }
                        }
                    }
                }
            });
            if mode == 1 {
                let mut from = opts.values.get("ftc_index_gradient_from").cloned().unwrap_or_default();
                let mut to = opts.values.get("ftc_index_gradient").cloned().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("From").size(12.0).color(MUTED));
                    colour_swatch(ui, "ftc_index_gradient_from", &mut from, "#FFFFFF", &used);
                    text_field(ui, &mut from, "style's own", false, 84.0);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("To    ").size(12.0).color(MUTED));
                    colour_swatch(ui, "ftc_index_gradient", &mut to, "#4FACFE", &used);
                    text_field(ui, &mut to, "#4FACFE", false, 84.0);
                });
                if from.trim().is_empty() {
                    opts.values.remove("ftc_index_gradient_from");
                } else {
                    opts.values.insert("ftc_index_gradient_from".into(), from);
                }
                let to = if to.trim().is_empty() || to == "same" { "#4FACFE".to_string() } else { to };
                opts.values.insert("ftc_index_gradient".into(), to);
            }
        });
    });
}

fn font_colour_field(ui: &mut egui::Ui, opts: &mut CardOptions, default: &str, presets: &[(String, String)]) -> Option<(String, String)> {
    let used = used_colours(opts);
    let mut save: Option<(String, String)> = None;
    field(ui, "Font colour", |ui| {
        ui.vertical(|ui| {
            let mut gradient = opts.values.contains_key("ftc_title_gradient");
            ui.horizontal(|ui| {
                for (on, label, tip) in [(false, "Solid", "One colour"), (true, "Gradient", "Two colours blending into each other, across the title")] {
                    let picked = gradient == on;
                    let b = egui::Button::new(RichText::new(label).size(12.5).color(if picked { ON_ACCENT } else { TEXT })).fill(if picked { ACCENT } else { RAISED }).rounding(7.0).min_size(vec2(0.0, 26.0));
                    if ui.add(b).on_hover_text(tip).clicked() && !picked {
                        gradient = on;
                        if on {
                            opts.values.insert("ftc_title_gradient".into(), "#FF3D7F".into());
                        } else {
                            // back to Solid: the first colour stays
                            opts.values.remove("ftc_title_gradient");
                            opts.values.remove("ftc_title_gradient_dir");
                        }
                    }
                }
            });
            let mut from = opts.values.get("font_color").cloned().unwrap_or_default();
            if !gradient {
                ui.horizontal(|ui| {
                    colour_swatch(ui, "font_color", &mut from, default, &used);
                    text_field(ui, &mut from, default, false, 140.0);
                });
            } else {
                let mut to = opts.values.get("ftc_title_gradient").cloned().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("From").size(12.0).color(MUTED));
                    colour_swatch(ui, "font_color", &mut from, default, &used);
                    text_field(ui, &mut from, default, false, 84.0);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("To    ").size(12.0).color(MUTED));
                    colour_swatch(ui, "ftc_title_gradient", &mut to, "#FF3D7F", &used);
                    text_field(ui, &mut to, "#FF3D7F", false, 84.0);
                });
                let dir = opts.values.get("ftc_title_gradient_dir").cloned().unwrap_or_else(|| "down".into());
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(170.0);
                    for (d, label, tip) in [("down", "Down", "Top to bottom"), ("right", "Across", "Left to right"), ("diagonal", "Diagonal", "From the top left to the bottom right")] {
                        let picked = dir == d;
                        let b = egui::Button::new(RichText::new(label).size(12.0).color(if picked { ON_ACCENT } else { TEXT })).fill(if picked { ACCENT } else { RAISED }).rounding(7.0).min_size(vec2(0.0, 26.0));
                        if ui.add(b).on_hover_text(tip).clicked() {
                            if d == "down" {
                                opts.values.remove("ftc_title_gradient_dir");
                            } else {
                                opts.values.insert("ftc_title_gradient_dir".into(), d.into());
                            }
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new("Swap").size(12.0)).fill(RAISED).rounding(7.0).min_size(vec2(0.0, 26.0))).on_hover_text("Swap the two colours").clicked() {
                        let a = if from.trim().is_empty() { default.to_string() } else { from.clone() };
                        from = if to.trim().is_empty() { "#FF3D7F".into() } else { to.clone() };
                        to = a;
                    }
                });
                // how the blend looks
                let (a, b) = (
                    parse_colour(if from.trim().is_empty() { default } else { &from }).unwrap_or(Color32::WHITE),
                    parse_colour(if to.trim().is_empty() { "#FF3D7F" } else { &to }).unwrap_or(Color32::WHITE),
                );
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(150.0).max(60.0), 10.0), Sense::hover());
                let steps = 40;
                for i in 0..steps {
                    let t = i as f32 / (steps - 1) as f32;
                    let c = Color32::from_rgb(
                        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
                        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
                        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
                    );
                    let x0 = rect.left() + rect.width() * i as f32 / steps as f32;
                    let r = egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x0 + rect.width() / steps as f32 + 0.5, rect.bottom()));
                    ui.painter().rect_filled(r, 0.0, c);
                }
                // presets: the built-in ones and any saved
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(190.0);
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    let all: Vec<(String, String, String)> = GRADIENT_PRESETS.iter().map(|(n, a, b)| (n.to_string(), a.to_string(), b.to_string())).chain(presets.iter().map(|(a, b)| (format!("{a} to {b}"), a.clone(), b.clone()))).collect();
                    for (name, pa, pb) in all {
                        let (ca, cb) = (parse_colour(&pa).unwrap_or(Color32::WHITE), parse_colour(&pb).unwrap_or(Color32::WHITE));
                        if gradient_swatch(ui, ca, cb, 40.0, &name).clicked() {
                            from = pa.clone();
                            to = pb.clone();
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new("+ Save this one").size(11.5)).fill(RAISED).rounding(6.0)).on_hover_text("Keep this gradient with the presets").clicked() {
                        let a = if from.trim().is_empty() { default.to_string() } else { from.clone() };
                        let b = if to.trim().is_empty() { "#FF3D7F".to_string() } else { to.clone() };
                        save = Some((a, b));
                    }
                });
                if to.trim().is_empty() {
                    opts.values.insert("ftc_title_gradient".into(), "#FF3D7F".into());
                } else {
                    opts.values.insert("ftc_title_gradient".into(), to);
                }
            }
            if from.trim().is_empty() {
                opts.values.remove("font_color");
            } else {
                opts.values.insert("font_color".into(), from);
            }
        });
    });
    save
}

/// Whether a style option is a colour (by its name)
pub fn is_colour_option(identifier: &str) -> bool {
    let i = identifier.to_lowercase();
    i.contains("color")
        || i.contains("colour")
        || matches!(i.as_str(), "gradient_top" | "gradient_bottom" | "metal_top" | "metal_bottom" | "ftc_title_gradient")
}

/// The colours already used on this card, to pick again
fn used_colours(opts: &CardOptions) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (k, v) in &opts.values {
        if is_colour_option(k) && parse_colour_alpha(v).is_some() && !out.iter().any(|o| o.eq_ignore_ascii_case(v)) {
            out.push(v.clone());
        }
    }
    for c in ["#FFFFFF", "#000000", "#E5A00D", "#F2B533", "#3B82F6", "#E04F5F"] {
        if out.len() < 10 && !out.iter().any(|o| o.eq_ignore_ascii_case(c)) {
            out.push(c.to_string());
        }
    }
    out
}

/// A colour swatch: click it to pick a colour, see-through ones too, or type a hex code
pub fn colour_swatch(ui: &mut egui::Ui, id: &str, value: &mut String, default: &str, used: &[String]) {
    let shown = if value.trim().is_empty() { default.to_string() } else { value.clone() };
    let colour = parse_colour_alpha(&shown);
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
    let p = ui.painter();
    // a chequerboard under see-through colours
    let half = rect.shrink(1.0);
    p.rect_filled(half, Rounding::same(7.0), Color32::from_gray(90));
    for i in 0..4 {
        for j in 0..4 {
            if (i + j) % 2 == 0 {
                let w = half.width() / 4.0;
                let h = half.height() / 4.0;
                p.rect_filled(
                    egui::Rect::from_min_size(half.min + vec2(i as f32 * w, j as f32 * h), vec2(w, h)),
                    Rounding::ZERO,
                    Color32::from_gray(150),
                );
            }
        }
    }
    match colour {
        Some(c) => {
            p.rect_filled(half, Rounding::same(7.0), c);
        }
        None => {
            p.rect_filled(half, Rounding::same(7.0), Color32::from_gray(40));
            p.text(half.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(14.0), MUTED);
        }
    }
    let popup = ui.make_persistent_id(("colour", id));
    let open = ui.memory(|m| m.is_popup_open(popup));
    p.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, if open || resp.hovered() { ACCENT } else { BORDER }));
    let resp = resp.on_hover_text("Pick a colour");
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    if open {
        // kept inside the window, whichever side the swatch is on
        let w = 410.0;
        let screen = ui.ctx().screen_rect();
        let x = rect.left().min(screen.right() - w - 8.0).max(screen.left() + 8.0);
        let y = if rect.bottom() + 470.0 > screen.bottom() { (rect.top() - 470.0).max(screen.top() + 8.0) } else { rect.bottom() + 4.0 };
        let area = egui::Area::new(popup.with("area")).order(egui::Order::Foreground).fixed_pos(pos2(x, y)).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(w - 20.0);
                let mut c = colour.unwrap_or(Color32::WHITE);
                if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::OnlyBlend) {
                    *value = to_hex(c);
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Hex").size(12.0).color(MUTED));
                    let mut hex = if value.trim().is_empty() { colour.map(to_hex).unwrap_or_default() } else { value.clone() };
                    let r = ui.add(egui::TextEdit::singleline(&mut hex).desired_width(110.0).font(egui::TextStyle::Monospace));
                    if r.changed() {
                        let h = hex.trim();
                        let h = if !h.starts_with('#') && h.len() >= 6 && h.chars().all(|c| c.is_ascii_hexdigit()) { format!("#{h}") } else { h.to_string() };
                        *value = h;
                    }
                    if let Some(c) = parse_colour_alpha(value) {
                        ui.label(RichText::new(format!("{}% opaque", (c.a() as f32 / 2.55).round())).size(12.0).color(MUTED));
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Used on this card").size(12.0).color(MUTED));
                ui.horizontal_wrapped(|ui| {
                    for u in used {
                        if let Some(c) = parse_colour_alpha(u) {
                            let (r, sresp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                            ui.painter().rect_filled(r, Rounding::same(5.0), c);
                            ui.painter().rect_stroke(r, Rounding::same(5.0), Stroke::new(1.0_f32, BORDER));
                            if sresp.on_hover_text(u).clicked() {
                                *value = u.clone();
                            }
                        }
                    }
                });
                ui.add_space(4.0);
                if !value.trim().is_empty() && ui.small_button(format!("Back to the style's colour ({default})")).clicked() {
                    value.clear();
                }
        
            });
        });
        // a click outside closes it
        let clicked_outside = ui.input(|i| i.pointer.any_pressed())
            && ui.input(|i| i.pointer.interact_pos()).map(|p| !area.response.rect.contains(p) && !rect.contains(p)).unwrap_or(false);
        if clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.memory_mut(|m| m.close_popup());
        }
    }
}

fn to_hex(c: Color32) -> String {
    let (r, g, b, a) = c.to_srgba_unmultiplied().into();
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

/// A colour as ImageMagick reads it: #RGB, #RRGGBB, #RRGGBBAA, rgb()/rgba() or a few names
pub fn parse_colour_alpha(s: &str) -> Option<Color32> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix('#') {
        let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect::<String>() } else { h.to_string() };
        if !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        return match h.len() {
            6 => {
                let v = u32::from_str_radix(&h, 16).ok()?;
                Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
            }
            8 => {
                let v = u32::from_str_radix(&h, 16).ok()?;
                Some(Color32::from_rgba_unmultiplied((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8))
            }
            _ => None,
        };
    }
    if let Some(inner) = t.strip_prefix("rgba(") {
        let p: Vec<f32> = inner.trim_end_matches(')').split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if p.len() == 4 {
            let a = if p[3] <= 1.0 { p[3] * 255.0 } else { p[3] };
            return Some(Color32::from_rgba_unmultiplied(p[0] as u8, p[1] as u8, p[2] as u8, a as u8));
        }
    }
    parse_colour(t)
}

fn number_field(ui: &mut egui::Ui, label: &str, opts: &mut CardOptions, key: &str, hint: &str) {
    field(ui, label, |ui| {
        let mut v = opts.values.get(key).cloned().unwrap_or_default();
        text_field(ui, &mut v, hint, false, 190.0);
        if v.trim().is_empty() {
            opts.values.remove(key);
        } else {
            opts.values.insert(key.to_string(), v.trim().to_string());
        }
    });
}

pub fn parse_colour(s: &str) -> Option<Color32> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        let v = u32::from_str_radix(h.get(..6)?, 16).ok()?;
        return Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
    }
    if let Some(inner) = s.strip_prefix("rgb(").or_else(|| s.strip_prefix("rgba(")) {
        let p: Vec<f32> = inner.trim_end_matches(')').split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if p.len() >= 3 {
            return Some(Color32::from_rgb(p[0] as u8, p[1] as u8, p[2] as u8));
        }
    }
    match s.to_lowercase().as_str() {
        "white" => Some(Color32::WHITE),
        "black" => Some(Color32::BLACK),
        "crimson" => Some(Color32::from_rgb(220, 20, 60)),
        "skyblue" => Some(Color32::from_rgb(135, 206, 235)),
        "gold" => Some(Color32::from_rgb(255, 215, 0)),
        "red" => Some(Color32::RED),
        _ => None,
    }
}

fn preview_source_name(app: &App) -> String {
    match preview_episode(app) {
        Some((s, e)) => format!("{} S{:02}E{:02}", s.title, e.season, e.episode),
        None => "a sample picture".into(),
    }
}

pub fn preview_episode(app: &App) -> Option<(crate::library::Series, crate::library::Episode)> {
    let s = app.selected.as_ref().and_then(|k| app.lib.find(k))?;
    let picked = app.preview_ep.as_ref().and_then(|k| s.episodes.iter().find(|e| &e.key == k));
    let e = picked.or_else(|| s.episodes.iter().find(|e| e.season > 0)).or(s.episodes.first())?;
    Some((s.clone(), e.clone()))
}

fn start_preview(app: &mut App, ctx: &egui::Context, style: &str, opts: &CardOptions) {
    {
        let mut pv = app.preview.lock().unwrap();
        if pv.busy {
            app.preview_wanted = Some(Instant::now());
            return;
        }
        pv.busy = true;
        pv.style = style.to_string();
        pv.error = None;
    }
    app.preview_wanted = None;
    let settings = app.settings.clone();
    let (style, opts) = (style.to_string(), opts.clone());
    let ep = if app.settings.plex_ready() { preview_episode(app) } else { None };
    let slot = app.preview.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let out = crate::paths::temp_dir().join(format!("preview-{}.jpg", style.replace(' ', "_")));
        // the preview goes where a card would: in a clear spot, when that's on
        let mut opts = opts;
        if let Some((sr, e)) = ep.as_ref() {
            let mut s2 = settings.clone();
            s2.set_style_options(&style, opts.clone());
            if crate::ui::position::auto_on(&s2, &style, &opts) {
                if let Ok(src) = engine::ensure_source(&s2, sr, e, false) {
                    opts = crate::ui::position::auto_place(&s2, &style, &opts, sr, e, false, &src);
                }
            }
        }
        let r = engine::preview(&settings, &style, &opts, ep.as_ref().map(|(s, e)| (s, e)), &out);
        let mut pv = slot.lock().unwrap();
        pv.busy = false;
        match r {
            Ok(()) => pv.file = Some(out),
            Err(e) => pv.error = Some(e),
        }
        ctx.request_repaint();
    });
}

/// Re-render the preview a moment after the options stop changing
fn debounce_preview(app: &mut App, ctx: &egui::Context) {
    let Some(t) = app.preview_wanted else { return };
    if t.elapsed() >= Duration::from_millis(450) && !app.preview.lock().unwrap().busy {
        let style = app.style_sel.clone();
        let opts = opts_for(app, &style);
        start_preview(app, ctx, &style, &opts);
    } else {
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

fn apply_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut d) = app.apply_dialog.clone() else { return };
    let style = pipeline::style(&app.style_sel).unwrap().clone();
    let mut open = true;
    let mut apply = false;
    let libraries = super::library_page::libraries(app);
    egui::Window::new(format!("Use {} for…", style.name))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            if app.lib.series.is_empty() {
                muted(ui, "No series yet – refresh from Plex on the Library page.");
                return;
            }
            muted(ui, "With your edits and the options from this page.");
            ui.add_space(6.0);
            let shown: Vec<_> = app.lib.series.iter().filter(|s| d.filter.is_empty() || s.library == d.filter).collect();
            ui.horizontal(|ui| {
                if libraries.len() > 1 {
                    if chip(ui, "All", d.filter.is_empty()).clicked() {
                        d.filter.clear();
                    }
                    for l in &libraries {
                        if chip(ui, l, &d.filter == l).clicked() {
                            d.filter = l.clone();
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if small_button(ui, "None").clicked() {
                        for s in &shown {
                            d.chosen.remove(&s.key);
                        }
                    }
                    if small_button(ui, "Tick all shown").clicked() {
                        d.chosen.extend(shown.iter().map(|s| s.key.clone()));
                    }
                });
            });
            ui.add_space(6.0);
            egui::Frame::none().fill(SIDE).stroke(Stroke::new(1.0_f32, BORDER)).rounding(10.0).inner_margin(8.0).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                    for s in &shown {
                        let mut on = d.chosen.contains(&s.key);
                        let now = engine::style_and_options(&app.settings, &app.lib.config_for(&s.key)).0;
                        let now = pipeline::style(&now).map(|x| x.name.clone()).unwrap_or(now);
                        ui.horizontal(|ui| {
                            if check(ui, &mut on, &s.title).changed() {
                                if on {
                                    d.chosen.insert(s.key.clone());
                                } else {
                                    d.chosen.remove(&s.key);
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let lib = if s.library.is_empty() { String::new() } else { format!("{} · ", s.library) };
                                ui.label(RichText::new(format!("{lib}now {now}")).size(12.0).color(MUTED));
                            });
                        });
                    }
                });
            });
            ui.add_space(8.0);
            let option = |ui: &mut egui::Ui, on: &mut bool, title: &str, text: &str| {
                let (bg, edge) = if *on { (Color32::from_rgb(31, 28, 18), Color32::from_rgb(90, 69, 18)) } else { (SIDE, BORDER) };
                let r = egui::Frame::none().fill(bg).stroke(Stroke::new(1.0_f32, edge)).rounding(10.0).inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    check(ui, on, title);
                    ui.horizontal(|ui| {
                        ui.add_space(26.0);
                        ui.label(RichText::new(text).size(12.0).color(MUTED));
                    });
                });
                if r.response.interact(Sense::click()).clicked() {
                    *on = !*on;
                }
            };
            option(
                ui,
                &mut d.remember,
                "Remember this for new episodes",
                &format!("New episodes get {} automatically, and the series shows a Continue button.", style.name),
            );
            ui.add_space(4.0);
            option(ui, &mut d.make_now, "Make the missing cards now", "Cards already made stay as they are until the next run remakes them.");
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!d.chosen.is_empty(), |ui| {
                    if primary(ui, &format!("Apply to {} series", d.chosen.len())).clicked() {
                        apply = true;
                    }
                });
            });
        });
    if apply {
        // the style's edits are saved first: the series follow the style from now on
        let opts = opts_for(app, &style.identifier);
        if opts != app.settings.options_for_style(&style.identifier) {
            app.save_style_options(&style.identifier, opts);
        }
        let id = style.identifier.clone();
        let design = app.settings.options_for_style(&id);
        let keys: Vec<String> = d.chosen.iter().cloned().collect();
        let remember = d.remember;
        match Library::update(|l| {
            for k in &keys {
                let c = l.config.entry(k.clone()).or_default();
                c.style = Some(id.clone());
                // the series keeps this design as it is now
                c.options = Some(design.clone());
                c.disabled = !remember;
            }
        }) {
            Ok(lib) => {
                app.set_lib(lib);
                app.toast(format!("{} now used for {} series", style.name, keys.len()), true);
                if d.make_now {
                    app.start(ctx, move |s, p, c| engine::run_batch(s, engine::Scope::SeriesList(keys), engine::What::Missing, p, c));
                }
            }
            Err(e) => app.toast(e, false),
        }
        open = false;
    }
    app.apply_dialog = if open { Some(d) } else { None };
}

fn is_saved_default(app: &App, style: &str, opts: &CardOptions) -> bool {
    &app.settings.options_for_style(style) == opts
}

/// Options that are an effect: blur, glow, shadow, fade (and the like)
pub fn is_effect(id: &str) -> bool {
    let id = id.to_lowercase();
    ["blur", "glow", "shadow", "fade", "darken", "dim", "tint", "vignette", "outline"].iter().any(|w| id.contains(w)) && !id.starts_with("deep_blur")
}

/// The part of an effect's name its colour shares ("fade" for fade and fade_color)
fn effect_stem(id: &str) -> String {
    let id = id.to_lowercase();
    for w in ["glow", "shadow", "fade", "darken", "tint", "blur", "dim", "vignette", "outline"] {
        if id.contains(w) {
            return w.to_string();
        }
    }
    id
}

/// Effects: each one on or off, how much (a slider and a number) and its colour
fn effects_section(ui: &mut egui::Ui, effects: &[&pipeline::Extra], opts: &mut CardOptions, used: &[String]) {
    let colours: Vec<&pipeline::Extra> = effects.iter().copied().filter(|e| is_colour_option(&e.identifier)).collect();
    let mut shown_colours: Vec<String> = Vec::new();
    egui::Grid::new("effects").num_columns(5).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
        for ex in effects.iter().copied().filter(|e| !is_colour_option(&e.identifier)) {
            let default = value_text(&ex.default);
            let mut value = opts.values.get(&ex.identifier).cloned().unwrap_or_default();
            let is_bool = ex.allowed_values.as_ref().map(|a| a.iter().all(|v| v.is_boolean() || matches!(v.as_str(), Some("True") | Some("False")))).unwrap_or(false)
                || matches!(default.as_str(), "True" | "False" | "true" | "false");
            let numeric = default.trim().parse::<f64>().ok();
            if let (false, Some(def)) = (is_bool, numeric) {
                // a number: on/off, slider, typed number
                let current = if value.trim().is_empty() { def } else { value.trim().parse::<f64>().unwrap_or(def) };
                let mut on = current != 0.0;
                let r = switch(ui, &mut on, "");
                r.on_hover_text(format!("{}\n{}", ex.description, ex.tooltip).trim().to_string());
                ui.label(RichText::new(&ex.name).size(13.0).color(SOFT));
                let max = if def <= 1.0 && def >= 0.0 && !default.contains('x') && (default.contains('.') || def == 0.0 || def == 1.0) && !ex.identifier.contains("size") { 1.0 } else if def <= 100.0 { 100.0 } else { (def * 3.0).max(100.0) };
                let mut v = current as f32;
                ui.add_enabled_ui(on, |ui| {
                    ui.spacing_mut().slider_width = 120.0;
                    let step = if max <= 1.0 { 0.05 } else { 1.0 };
                    if ui.add(egui::Slider::new(&mut v, 0.0..=max as f32).step_by(step).show_value(false)).changed() {
                        value = if max <= 1.0 { format!("{:.2}", v) } else { format!("{}", v.round() as i64) };
                    }
                });
                ui.add_enabled_ui(on, |ui| {
                    text_field(ui, &mut value, &default, false, 60.0);
                });
                if r_changed(&mut on, current) {
                    value = if on { String::new() } else { "0".into() };
                }
                // its colour, if it has one
                let stem = effect_stem(&ex.identifier);
                if let Some(c) = colours.iter().find(|c| effect_stem(&c.identifier) == stem && !shown_colours.contains(&c.identifier)) {
                    shown_colours.push(c.identifier.clone());
                    let cd = value_text(&c.default);
                    let mut cv = opts.values.get(&c.identifier).cloned().unwrap_or_default();
                    colour_swatch(ui, &c.identifier, &mut cv, &cd, used);
                    set_value(opts, &c.identifier, cv);
                } else {
                    ui.label("");
                }
            } else if is_bool {
                let mut on = if value.is_empty() { default.eq_ignore_ascii_case("true") } else { value.eq_ignore_ascii_case("true") };
                let before = on;
                switch(ui, &mut on, "");
                ui.label(RichText::new(&ex.name).size(13.0).color(SOFT)).on_hover_text(ex.description.clone());
                ui.label("");
                ui.label("");
                ui.label("");
                if on != before {
                    value = if on { "True".into() } else { "False".into() };
                }
            } else {
                ui.label("");
                ui.label(RichText::new(&ex.name).size(13.0).color(SOFT)).on_hover_text(ex.description.clone());
                match &ex.allowed_values {
                    Some(allowed) if !allowed.is_empty() => {
                        let shown = if value.is_empty() { format!("Default ({})", if default.is_empty() { "the style's" } else { &default }) } else { value.clone() };
                        egui::ComboBox::from_id_salt(&ex.identifier).selected_text(shown).width(140.0).show_ui(ui, |ui| {
                            ui.selectable_value(&mut value, String::new(), "Default");
                            for a in allowed {
                                let t = value_text(&Some(a.clone()));
                                if !t.is_empty() {
                                    ui.selectable_value(&mut value, t.clone(), t);
                                }
                            }
                        });
                    }
                    _ => {
                        text_field(ui, &mut value, if default.is_empty() { "Default" } else { &default }, false, 140.0);
                    }
                }
                ui.label("");
                ui.label("");
            }
            set_value(opts, &ex.identifier, value);
            ui.end_row();
        }
        // colours that go with no number
        for c in colours.iter().filter(|c| !shown_colours.contains(&c.identifier)) {
            let cd = value_text(&c.default);
            let mut cv = opts.values.get(&c.identifier).cloned().unwrap_or_default();
            ui.label("");
            ui.label(RichText::new(&c.name).size(13.0).color(SOFT));
            colour_swatch(ui, &c.identifier, &mut cv, &cd, used);
            ui.label("");
            ui.label("");
            set_value(opts, &c.identifier, cv);
            ui.end_row();
        }
    });
}

/// Whether an on/off switch was just flipped (it says on when the value isn't 0)
fn r_changed(on: &mut bool, current: f64) -> bool {
    *on != (current != 0.0)
}

fn set_value(opts: &mut CardOptions, key: &str, value: String) {
    if value.trim().is_empty() {
        opts.values.remove(key);
    } else {
        opts.values.insert(key.to_string(), value);
    }
}

/// Text position: Style default / Left / Right / Top / Bottom
/// Put the title in a clear spot: on, off, or as Settings has it; which places; fade follows
fn clear_spot_rows(app: &mut App, ui: &mut egui::Ui, style_id: &str, opts: &mut CardOptions) {
    let before = opts.clone();
    let now = opts.values.get("ftc_auto_spot").cloned().unwrap_or_default();
    let on = match now.as_str() {
        "1" => true,
        "0" => false,
        _ => app.settings.auto_spot,
    };
    let mut v = on;
    if switch(ui, &mut v, "Put the title in a clear spot")
        .on_hover_text("Each card looks at its own picture and puts the writing where there's least detail (one of 9 places). A card given its own place keeps it.")
        .changed()
    {
        // the same as Settings: follow Settings
        if v == app.settings.auto_spot {
            opts.values.remove("ftc_auto_spot");
        } else {
            opts.values.insert("ftc_auto_spot".into(), if v { "1" } else { "0" }.into());
        }
    }
    if !v {
        return;
    }
    let places = opts.values.get("ftc_auto_places").cloned().unwrap_or_else(|| app.settings.auto_spot_places.clone());
    if let Some(v) = super::position::place_picker(ui, &places, "style_places") {
        if v == app.settings.auto_spot_places {
            opts.values.remove("ftc_auto_places");
        } else {
            opts.values.insert("ftc_auto_places".into(), v);
        }
    }
    let mut fade = opts.values.get("ftc_auto_fade").map(|v| v == "1").unwrap_or(app.settings.auto_spot_fade);
    if switch(ui, &mut fade, "Fade follows the title").changed() {
        opts.values.insert("ftc_auto_fade".into(), if fade { "1" } else { "0" }.into());
    }
    ui.label(RichText::new("Saved straight away – cards and the preview only ever use the places that are on.").size(11.5).color(MUTED));
    save_clear_spot(app, style_id, &before, opts);
}

/// The clear spot switch and places take effect at once (no Save changes needed): they're
/// copied into the style's saved options, leaving any other unsaved changes as they are
fn save_clear_spot(app: &mut App, style_id: &str, before: &CardOptions, opts: &CardOptions) {
    const KEYS: [&str; 3] = ["ftc_auto_spot", "ftc_auto_places", "ftc_auto_fade"];
    if KEYS.iter().all(|k| before.values.get(*k) == opts.values.get(*k)) {
        return;
    }
    let mut saved = app.settings.options_for_style(style_id);
    for k in KEYS {
        match opts.values.get(k) {
            Some(v) => {
                saved.values.insert(k.into(), v.clone());
            }
            None => {
                saved.values.remove(k);
            }
        }
    }
    app.settings.set_style_options(style_id, saved.clone());
    app.draft.set_style_options(style_id, saved);
    if let Err(e) = app.settings.save() {
        app.toast(e, false);
    }
    app.preview_wanted = Some(Instant::now());
}

fn position_row(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context, style_id: &str, opts: &mut CardOptions) {
    // a finished calculation
    if let Some((st, side, slot)) = app.position_job.as_ref() {
        let done = slot.lock().unwrap().take();
        if let Some(r) = done {
            let (st, side) = (st.clone(), side.clone());
            app.position_job = None;
            match r {
                Ok(o) if st == style_id => {
                    *opts = o;
                }
                Ok(_) => {}
                Err(e) => app.toast(format!("Couldn't move the writing to the {}: {e}", super::position::describe(&side)), false),
            }
        }
    }
    let current = opts.values.get("ftc_position").cloned().unwrap_or_default();
    let (cur_a, cur_u) = super::position::parse(&current);
    let working = app.position_job.as_ref().map(|j| j.0 == style_id).unwrap_or(false);
    let mut wanted: Option<String> = None;
    let seg = |ui: &mut egui::Ui, items: &[(&str, &str)], now: &str, wanted: &mut Option<String>, make: &dyn Fn(&str) -> String| {
        egui::Frame::none().fill(FIELD).stroke(Stroke::new(1.0_f32, BORDER)).rounding(9.0).inner_margin(3.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (v, label) in items {
                    let on = now == *v;
                    let b = egui::Button::new(RichText::new(*label).size(12.5).color(if on { ON_ACCENT } else { TEXT }))
                        .fill(if on { ACCENT } else { Color32::TRANSPARENT })
                        .rounding(7.0)
                        .min_size(egui::vec2(64.0, 0.0));
                    if ui.add_enabled(!working, b).clicked() && !on {
                        *wanted = Some(make(v));
                    }
                }
            });
        });
    };
    ui.label(RichText::new("Text position").size(13.0).color(SOFT));
    egui::Grid::new(("pos_rows", style_id)).num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(RichText::new("Across").size(12.0).color(MUTED));
        seg(ui, &super::position::ACROSS, &cur_a, &mut wanted, &|v| super::position::join(v, &cur_u));
        ui.end_row();
        ui.label(RichText::new("Up / down").size(12.0).color(MUTED));
        seg(ui, &super::position::UPDOWN, &cur_u, &mut wanted, &|v| super::position::join(&cur_a, v));
        ui.end_row();
        ui.label("");
        ui.horizontal(|ui| {
            let b = egui::Button::new(RichText::new("Style default").size(12.5)).fill(FIELD).stroke(Stroke::new(1.0_f32, BORDER)).rounding(7.0);
            if ui.add_enabled(!working && !current.is_empty(), b).clicked() {
                wanted = Some(String::new());
            }
            if working {
                ui.spinner();
            }
        });
        ui.end_row();
    });
    if let Some(v) = wanted {
        let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        let (s, st, o, side) = (app.settings.clone(), style_id.to_string(), opts.clone(), v.clone());
        let ep = preview_episode(app);
        let sl = slot.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let r = super::position::place(&s, &st, &o, ep.as_ref().map(|(a, b)| (a, b)), &side, "position");
            *sl.lock().unwrap() = Some(r);
            ctx2.request_repaint();
        });
        app.position_job = Some((style_id.to_string(), v, slot));
    }
    if working {
        ui.label(RichText::new("Finding the writing and moving it…").size(12.0).color(MUTED));
    } else if !current.is_empty() {
        ui.label(RichText::new("The writing and the boxes with it are moved; shadows and glows go with them.").size(12.0).color(MUTED));
    }
}
