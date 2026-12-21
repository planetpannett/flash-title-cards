//! Library: your Plex shows down the side, the selected show's episodes as cards.
use super::theme::*;
use super::{App, Page};
use crate::engine::{self, Scope, Status, What};
use crate::library::{Episode, Library, Series};
use crate::pipeline;
use egui::{pos2, vec2, Align2, Color32, FontId, RichText, Rounding, Sense, Stroke};
use std::path::PathBuf;

/// (cards made, episodes, cards made with other settings)
fn counts(app: &App, s: &Series) -> (usize, usize, usize) {
    let c = app.counts_of(&s.key);
    (c.made, c.total, c.old)
}

/// Copy a series' card style (with its options) to paste onto another series
pub fn copy_style(app: &mut App, series_key: &str) {
    let cfg = app.lib.config_for(series_key);
    let (style, options) = engine::style_and_options(&app.settings, &cfg);
    let from = app.lib.find(series_key).map(|s| s.title.clone()).unwrap_or_default();
    let name = pipeline::style(&style).map(|s| s.name.clone()).unwrap_or(style.clone());
    app.style_clip = Some(super::StyleClip { style, options, from: from.clone() });
    app.toast(format!("Copied {name} from {from} – right-click another series to paste it"), true);
}

/// Put a copied style on a series
pub fn paste_style(app: &mut App, series_key: &str, clip: super::StyleClip) {
    let Some(style) = pipeline::style(&clip.style).cloned() else {
        app.toast("That isn't a style this app knows", false);
        return;
    };
    let key = series_key.to_string();
    match Library::update(|l| {
        let c = l.config.entry(key.clone()).or_default();
        c.style = Some(clip.style.clone());
        c.options = Some(clip.options.clone());
    }) {
        Ok(lib) => {
            app.set_lib(lib);
            let title = app.lib.find(series_key).map(|s| s.title.clone()).unwrap_or_default();
            let has_cards = app.lib.find(series_key).map(|sr| sr.episodes.iter().any(|e| app.lib.cards.contains_key(&e.key))).unwrap_or(false);
            if has_cards {
                app.toast(format!("{title} now uses {} – its cards are out of date until they're made again", style.name), true);
            } else {
                app.toast(format!("{title} now uses {} – Continue makes its cards", style.name), true);
            }
        }
        Err(e) => app.toast(e, false),
    }
}

/// The copy and paste items of a right-click menu, for one series
fn style_menu(app: &mut App, ui: &mut egui::Ui, series_key: &str) {
    let busy = app.busy();
    let ctx = ui.ctx().clone();
    let title = app.lib.find(series_key).map(|s| s.title.clone()).unwrap_or_default();
    let seasons: Vec<i64> = {
        let mut v: Vec<i64> = app.lib.find(series_key).map(|s| s.episodes.iter().map(|e| e.season).collect()).unwrap_or_default();
        v.sort();
        v.dedup();
        v
    };
    if ui.button("Import cards from a folder…").on_hover_text("Ready-made title cards, matched to episodes by their names (S01E02, 1x02, Season 1/Episode 2)").clicked() {
        ui.close_menu();
        // (FTC_IMPORT_PATH skips the folder window, for testing)
        let picked = std::env::var_os("FTC_IMPORT_PATH").map(std::path::PathBuf::from).or_else(|| rfd::FileDialog::new().pick_folder());
        if let Some(d) = picked {
            open_import(app, series_key, &d);
        }
    }
    if ui.button("Import cards from a .zip…").clicked() {
        ui.close_menu();
        if let Some(f) = rfd::FileDialog::new().add_filter("Zip", &["zip"]).pick_file() {
            open_import(app, series_key, &f);
        }
    }
    ui.separator();
    ui.menu_button("Queue the whole series", |ui| {
        super::compact_menu(ui, 230.0);
        let k = series_key.to_string();
        if ui.button("Make missing cards").clicked() {
            app.queue_job(&ctx, &title, "Make missing cards", crate::queue::Job::Make { series: k.clone(), season: None, episodes: vec![], remake: false });
            ui.close_menu();
        }
        if ui.button("Make every card again").clicked() {
            app.queue_job(&ctx, &title, "Make every card again", crate::queue::Job::Make { series: k.clone(), season: None, episodes: vec![], remake: true });
            ui.close_menu();
        }
        for n in &seasons {
            if ui.button(format!("Make every card in Season {n} again")).clicked() {
                app.queue_job(&ctx, &format!("{title} · Season {n}"), "Make every card again", crate::queue::Job::Make { series: k.clone(), season: Some(*n), episodes: vec![], remake: true });
                ui.close_menu();
            }
        }
        if ui.add_enabled(app.settings.plex_ready(), egui::Button::new("Upload all to Plex")).clicked() {
            app.queue_job(&ctx, &title, "Upload all to Plex", crate::queue::Job::Upload { series: k.clone() });
            ui.close_menu();
        }
    });
    let made = app.lib.find(series_key).map(|s| s.episodes.iter().filter(|e| app.lib.cards.contains_key(&e.key)).count()).unwrap_or(0);
    if ui
        .add_enabled(made > 0 || app.lib.config.contains_key(series_key), egui::Button::new(RichText::new("Undo this series").color(BAD)))
        .on_hover_text("Takes every card of this series off (Plex's own pictures go back) and forgets the style it was given")
        .clicked()
    {
        app.queue_job(&ctx, &title, &format!("Undo this series ({made} cards)"), crate::queue::Job::UndoSeries { series: series_key.to_string() });
        ui.close_menu();
    }
    ui.separator();
    if ui
        .add_enabled(!busy, egui::Button::new("Get clean pictures and remake cards"))
        .on_hover_text("For cards drawn on top of older title cards: downloads Plex's own frames (or TMDB stills) again and makes every card of this series again")
        .clicked()
    {
        engine::forget_sources(series_key);
        let k = series_key.to_string();
        app.start(ui.ctx(), move |s, p, c| engine::run_batch(s, Scope::Series(k), What::Remake, p, c));
        ui.close_menu();
    }
    ui.menu_button("Copy and paste the whole style", |ui| {
        super::compact_menu(ui, 240.0);
        style_clip_menu(app, ui, series_key);
    });
    let _ = ctx;
}

/// The older whole-style copy and paste (also as text, to keep or share)
fn style_clip_menu(app: &mut App, ui: &mut egui::Ui, series_key: &str) {
    if ui.button("Copy card style").clicked() {
        copy_style(app, series_key);
        ui.close_menu();
    }
    let clip = app.style_clip.clone();
    let label = match &clip {
        Some(c) => {
            let name = pipeline::style(&c.style).map(|s| s.name.clone()).unwrap_or(c.style.clone());
            if c.from.is_empty() {
                format!("Paste card style ({name})")
            } else {
                format!("Paste card style ({name} from {})", c.from)
            }
        }
        None => "Paste card style".to_string(),
    };
    if ui.add_enabled(clip.is_some(), egui::Button::new(label)).clicked() {
        if let Some(c) = clip {
            paste_style(app, series_key, c);
        }
        ui.close_menu();
    }
    if ui
        .button("Copy card style as text")
        .on_hover_text("To keep it, or share it with someone else using Flash Title Cards")
        .clicked()
    {
        let cfg = app.lib.config_for(series_key);
        let (style, options) = engine::style_and_options(&app.settings, &cfg);
        let from = app.lib.find(series_key).map(|s| s.title.clone()).unwrap_or_default();
        let clip = super::StyleClip { style, options, from };
        if let Ok(text) = serde_json::to_string_pretty(&clip) {
            ui.ctx().copy_text(text);
            app.toast("Card style copied as text", true);
        }
        ui.close_menu();
    }
    if ui.button("Paste card style from text…").clicked() {
        app.paste_text = Some(String::new());
        app.paste_target = Some(series_key.to_string());
        ui.close_menu();
    }
}

/// The box for pasting a style copied as text
fn paste_text_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut text) = app.paste_text.clone() else { return };
    let mut open = true;
    let mut apply = false;
    egui::Window::new("Paste a card style")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            muted(ui, "Paste the text from \"Copy card style as text\" (Ctrl+V):");
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );
            ui.add_space(6.0);
            let parsed =
                serde_json::from_str::<super::StyleClip>(text.trim()).ok().filter(|c| pipeline::style(&c.style).is_some());
            ui.horizontal(|ui| {
                match &parsed {
                    Some(c) => muted(ui, &format!("{} style", pipeline::style(&c.style).map(|s| s.name.clone()).unwrap_or_default())),
                    None if !text.trim().is_empty() => {
                        ui.label(RichText::new("That isn't a copied card style").color(BAD));
                    }
                    None => {}
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(parsed.is_some(), |ui| {
                        if primary(ui, "Use it for this series").clicked() {
                            apply = true;
                        }
                    });
                });
            });
        });
    if apply {
        if let (Some(c), Some(key)) = (serde_json::from_str::<super::StyleClip>(text.trim()).ok(), app.paste_target.clone()) {
            paste_style(app, &key, c);
        }
        open = false;
    }
    app.paste_text = if open { Some(text) } else { None };
}


/// The Plex libraries the shows come from, in the order first seen
pub fn libraries(app: &App) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in &app.lib.series {
        if !s.library.is_empty() && !out.contains(&s.library) {
            out.push(s.library.clone());
        }
    }
    out
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    series_list(app, ctx);
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 24.0, right: 24.0, top: 20.0, bottom: 16.0 }))
        .show(ctx, |ui| main(app, ctx, ui));
    series_dialog(app, ctx);
    super::cut_check::show(app, ctx);
    pick_dialog(app, ctx);
    import_dialog(app, ctx);
    style_imported_dialog(app, ctx);
    // a folder or .zip dropped on the window: import it into the series shown
    let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if let (Some(p), Some(key)) = (dropped.first(), app.selected.clone()) {
        open_import(app, &key, p);
    }
    log_window(app, ctx);
    queue_window(app, ctx);
    paste_text_dialog(app, ctx);
    super::designs_ui::copy_dialog(app, ctx);
}

fn series_list(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::left("series")
        .exact_width(310.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(BG).inner_margin(16.0).stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))))
        .show(ctx, |ui| {
            let libs = libraries(app);
            if !app.lib_filter.is_empty() && !libs.contains(&app.lib_filter) {
                app.lib_filter.clear();
            }
            let in_lib = |s: &Series, f: &str| f.is_empty() || s.library == f;
            let shown_count = app.lib.series.iter().filter(|s| in_lib(s, &app.lib_filter)).count();
            ui.horizontal(|ui| {
                let heading = if !app.lib_filter.is_empty() {
                    app.lib_filter.clone()
                } else if libs.len() == 1 {
                    libs[0].clone()
                } else {
                    "All libraries".to_string()
                };
                ui.label(RichText::new(heading).font(bold(16.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    muted(ui, &format!("{shown_count} series"));
                });
            });
            if libs.len() > 1 {
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    let total = app.lib.series.len();
                    if chip(ui, &format!("All  {total}"), app.lib_filter.is_empty()).clicked() {
                        app.lib_filter.clear();
                        app.save_view();
                    }
                    for l in &libs {
                        let n = app.lib.series.iter().filter(|s| &s.library == l).count();
                        if chip(ui, &format!("{l}  {n}"), &app.lib_filter == l).clicked() {
                            app.lib_filter = l.clone();
                            app.save_view();
                            // keep the selection inside the library being shown
                            if app.selected.as_ref().and_then(|k| app.lib.find(k)).map(|s| &s.library != l).unwrap_or(true) {
                                app.selected = app.lib.series.iter().find(|s| &s.library == l).map(|s| s.key.clone());
                                app.season = None;
                            }
                        }
                    }
                });
                ui.add_space(2.0);
            }
            field(ui, "Search library", |ui| text_field(ui, &mut app.search, "Filter series…", false, ui.available_width()));
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (v, label) in [("", "Any"), ("with", "With cards"), ("part", "Missing"), ("without", "No cards yet")] {
                    if chip(ui, label, app.cards_filter == v).clicked() && app.cards_filter != v {
                        app.cards_filter = v.to_string();
                        app.save_view();
                    }
                }
            });
            ui.add_space(4.0);
            // Continue all: new episodes of every series (in this library) with a remembered style
            let pending: Vec<(String, usize)> = app
                .lib
                .series
                .iter()
                .filter(|s| in_lib(s, &app.lib_filter) && !app.lib.config_for(&s.key).disabled)
                .map(|s| (s.key.clone(), app.counts_of(&s.key).new))
                .filter(|(_, n)| *n > 0)
                .collect();
            if !pending.is_empty() {
                let new: usize = pending.iter().map(|(_, n)| n).sum();
                let label = format!(
                    "▶  Continue all · {new} new in {} series",
                    pending.len()
                );
                let b = egui::Button::new(RichText::new(label).font(bold(13.0)).color(ACCENT_HOVER))
                    .fill(ACCENT_DIM)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(90, 69, 18)))
                    .rounding(10.0);
                let busy = app.busy();
                let r = ui.add_enabled(!busy, b.min_size(vec2(ui.available_width(), 38.0)));
                if r.on_hover_text("Make the cards for new episodes, in each series' remembered style").clicked() {
                    let keys: Vec<String> = pending.into_iter().map(|(k, _)| k).collect();
                    app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::SeriesList(keys), What::New, p, c));
                }
                ui.add_space(4.0);
            }
            if app.lib.series.is_empty() {
                ui.add_space(20.0);
                muted(ui, if app.settings.plex_ready() { "No shows yet – refresh from Plex." } else { "Set up Plex in Settings first." });
                ui.add_space(8.0);
                if secondary(ui, "Refresh from Plex").clicked() {
                    app.refresh(ctx);
                }
                return;
            }
            let q = app.search.to_lowercase();
            let rows: Vec<(String, String, String, (usize, usize, usize), bool)> = app
                .lib
                .series
                .iter()
                .filter(|s| in_lib(s, &app.lib_filter))
                .filter(|s| q.is_empty() || s.title.to_lowercase().contains(&q))
                .map(|s| {
                    let seasons = s.seasons().iter().filter(|n| **n > 0).count();
                    let c = counts(app, s);
                    let mut meta = format!(
                        "{} season{} · {} episodes",
                        seasons,
                        if seasons == 1 { "" } else { "s" },
                        s.episodes.len()
                    );
                    if c.2 > 0 {
                        meta.push_str(&format!(" · {} out of date", c.2));
                    }
                    (s.key.clone(), s.title.clone(), meta, c, app.lib.config_for(&s.key).disabled)
                })
                .filter(|(_, _, _, c, _)| match app.cards_filter.as_str() {
                    "with" => c.0 > 0,
                    "part" => c.0 > 0 && c.0 < c.1,
                    "without" => c.0 == 0,
                    _ => true,
                })
                .collect();
            if rows.is_empty() && !app.lib.series.is_empty() {
                ui.add_space(8.0);
                muted(ui, match app.cards_filter.as_str() {
                    "with" => "No series here has cards yet.",
                    "part" => "No half-done series here: each has all its cards or none.",
                    "without" => "Every series here has cards.",
                    _ => "No series match.",
                });
            }
            // only the rows on screen are drawn (libraries can have a thousand series)
            ui.spacing_mut().item_spacing.y = 2.0;
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show_rows(ui, 52.0, rows.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (key, title, meta, (done, total, _old), disabled) in rows[range].iter().cloned() {
                    let on = app.selected.as_deref() == Some(&key);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
                    let bg = if on {
                        RAISED
                    } else if resp.hovered() {
                        Color32::from_rgb(28, 31, 36)
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
                    let max_w = rect.width() - 100.0;
                    let title_g = ui.painter().layout(title.clone(), bold(14.0), if disabled { MUTED } else { TEXT }, max_w);
                    let title_g = if title_g.rows.len() > 1 {
                        let mut t = title.clone();
                        while t.chars().count() > 3
                            && ui.painter().layout_no_wrap(format!("{t}…"), bold(14.0), TEXT).size().x > max_w
                        {
                            t.pop();
                        }
                        ui.painter().layout_no_wrap(format!("{t}…"), bold(14.0), if disabled { MUTED } else { TEXT })
                    } else {
                        title_g
                    };
                    ui.painter().galley(pos2(rect.left() + 12.0, rect.top() + 8.0), title_g, TEXT);
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.bottom() - 9.0),
                        Align2::LEFT_BOTTOM,
                        if disabled { format!("{meta} · excluded") } else { meta },
                        FontId::proportional(12.0),
                        MUTED,
                    );
                    let badge = format!("{done}/{total}");
                    let full = done == total && total > 0;
                    let g = ui.painter().layout_no_wrap(badge, bold(12.0), if full { OK } else { WARN });
                    let br = egui::Rect::from_center_size(
                        pos2(rect.right() - 12.0 - (g.size().x + 16.0) / 2.0, rect.center().y),
                        g.size() + vec2(16.0, 6.0),
                    );
                    ui.painter().rect_filled(br, Rounding::same(br.height() / 2.0), if full { OK_BG } else { WARN_BG });
                    ui.painter().galley(br.center() - g.size() / 2.0, g, TEXT);
                    if resp.clicked() {
                        app.selected = Some(key.clone());
                        app.season = None;
                    }
                    resp.context_menu(|ui| {
                        super::compact_menu(ui, 260.0);
                        let ctx = ui.ctx().clone();
                        if ui
                            .button("Use this design in Card styles")
                            .on_hover_text("Open Card styles with this series' design, to change it a little or use it on other series (it becomes the default for new series)")
                            .clicked()
                        {
                            use_design_in_styles(app, &key);
                            ui.close_menu();
                        }
                        super::designs_ui::design_menu(app, ui, &ctx, &key, None);
                        ui.separator();
                        style_menu(app, ui, &key);
                        let n_imp = app.lib.find(&key).map(|s| imported_in(&app.lib, s).len()).unwrap_or(0);
                        if n_imp > 0 {
                            ui.separator();
                            if ui.button(format!("Put the style on imported cards ({n_imp})")).clicked() {
                                app.style_imported = Some((key.clone(), true));
                                ui.close_menu();
                            }
                        }
                    });
                }
            });
        });
}

fn ep_name_for(series: &crate::library::Series, ep: &crate::library::Episode) -> String {
    format!("{} S{:02}E{:02}", series.title, ep.season, ep.episode)
}

fn status_pill(ui: &mut egui::Ui, st: Status) {
    let (text, bg, fg) = match st {
        Status::Uploaded => ("Uploaded", OK_BG, OK),
        Status::Created => ("Created", INFO_BG, INFO),
        Status::Outdated => ("Out of date", WARN_BG, WARN),
        Status::Missing => ("Missing", WARN_BG, WARN),
        Status::Waiting => ("Waiting for title", Color32::from_rgb(40, 36, 30), Color32::from_rgb(200, 180, 140)),
    };
    pill(ui, text, bg, fg);
}

fn main(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui) {
    let Some(series) = app.selected.as_ref().and_then(|k| app.lib.find(k)).cloned() else {
        ui.add_space(60.0);
        ui.vertical_centered(|ui| {
            heading(ui, "Your shows will appear here");
            muted(ui, "Flash Title Cards reads your TV libraries from Plex.");
            ui.add_space(10.0);
            if primary(ui, "Refresh from Plex").clicked() {
                app.refresh(ctx);
            }
        });
        activity(app, ctx, ui);
        return;
    };
    if app.ep_sel_series != series.key {
        app.ep_sel.clear();
        app.ep_anchor = None;
        app.ep_sel_series = series.key.clone();
    }
    let cfg = app.lib.config_for(&series.key);
    let (style_id, _) = engine::style_and_options(&app.settings, &cfg);
    let style_name = pipeline::style(&style_id).map(|s| s.name.clone()).unwrap_or(style_id.clone());
    let n = app.counts_of(&series.key);
    let missing = n.missing + n.old;
    let unuploaded = n.unuploaded;
    let new = n.new;

    // header: buttons on the right, the title takes what's left (and is cut short if needed);
    // when the buttons leave the title too little room they go on a row of their own
    let busy = app.busy();
    let btn_id = egui::Id::new("series_header_buttons_w");
    let buttons_w: f32 = ui.data(|d| d.get_temp(btn_id)).unwrap_or(640.0);
    let two_rows = ui.available_width() - buttons_w - 16.0 < 300.0;
    let src = if app.settings.source_priority == "tmdb" { "TMDB still" } else { "Plex episode frame" };
    let design = if cfg.options.is_some() { Some(design_summary(app, &cfg)) } else { None };
    let header_title = |ui: &mut egui::Ui, title_w: f32| {
        ui.allocate_ui_with_layout(vec2(title_w, 52.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(title_w);
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add(egui::Label::new(RichText::new(series.full_name()).font(bold(24.0))).truncate())
                .on_hover_text(series.full_name());
            let lib = if series.library.is_empty() { String::new() } else { format!("{} · ", series.library) };
            let size = match cfg.size_lock.as_deref() {
                Some("match") => " · Title size: matched".to_string(),
                Some(p) => format!(" · Title size: {}%", p.trim_end_matches('%')),
                None => String::new(),
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(format!("{lib}Source: {src}{size} ·")).color(MUTED));
                if let Some((short, all)) = &design {
                    // the series' own design: what new episodes are made with
                    let chip = egui::Button::new(RichText::new(format!("Design: {short}")).size(12.5).color(TEXT))
                        .fill(RAISED)
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(90, 69, 18)))
                        .rounding(10.0);
                    let r = ui.add(chip);
                    let pid = ui.make_persistent_id(("design_pop", &series.key));
                    if r.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(pid));
                    }
                    let list = |ui: &mut egui::Ui| {
                        ui.set_min_width(300.0);
                        ui.label(RichText::new("This series' design").strong());
                        muted(ui, "New episodes are made with it. Change it with Apply to series or a card's Edit style.");
                        ui.add_space(4.0);
                        egui::Grid::new(("design_grid", &series.key)).num_columns(2).spacing(vec2(14.0, 3.0)).show(ui, |ui| {
                            for (k, v) in all {
                                ui.label(RichText::new(k).color(MUTED).size(12.0));
                                ui.label(RichText::new(v).size(12.0));
                                ui.end_row();
                            }
                        });
                    };
                    egui::popup_below_widget(ui, pid, &r, egui::PopupCloseBehavior::CloseOnClickOutside, list);
                    if !ui.memory(|m| m.is_popup_open(pid)) {
                        r.on_hover_text("Click to see everything this series' design keeps");
                    }
                } else {
                    ui.label(RichText::new(format!("Style: {style_name} (default)")).color(MUTED));
                }
            });
        });
    };
    let mut buttons = |ui: &mut egui::Ui, wrap: bool| {
        // (on a row of their own they run left to right, so they can wrap)
        let layout = if wrap { egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true) } else { egui::Layout::right_to_left(egui::Align::Center) };
        let size = if wrap { vec2(ui.available_width(), 36.0) } else { ui.available_size() };
        ui.allocate_ui_with_layout(size, layout, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let label = format!("Create missing cards ({missing})");
            let can = !busy && missing > 0;
            let r = if new > 0 { secondary_if(ui, can, &label) } else { primary_if(ui, can, &label) };
            if r.clicked() {
                let key = series.key.clone();
                app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Series(key), What::Missing, p, c));
            }
            if secondary_if(ui, !busy && unuploaded > 0 && app.settings.plex_ready(), "Upload all to Plex").clicked() {
                let key = series.key.clone();
                app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Series(key), What::Upload, p, c));
            }
            if secondary(ui, "Series style").clicked() {
                app.series_dialog = Some(series.key.clone());
            }
            let n_imp = imported_in(&app.lib, &series).len();
            if n_imp > 0 && secondary(ui, &format!("Style imported ({n_imp})")).on_hover_text("Put the style on imported cards: each imported card is made again in the series' style, on its imported picture").clicked() {
                app.style_imported = Some((series.key.clone(), true));
            }
            if engine::style_and_options(&app.settings, &cfg).0 == "sticker cut" && secondary(ui, "Check cut-outs").on_hover_text("Every episode's cut-out at a glance, with the ones to look at picked out").clicked() {
                super::cut_check::open(app, &series.key);
            }
            if secondary_if(ui, !busy && app.settings.plex_ready(), "⟳ Refresh this series")
                .on_hover_text("Ask Plex for just this series: new episodes and changed titles (a card whose title changed shows as out of date)")
                .clicked()
            {
                refresh_one(app, ctx, &series.key);
            }
            // (measured on one row; wrapped, it's as wide as the room)
            if !wrap {
                let w = ui.min_rect().width();
                ui.data_mut(|d| d.insert_temp(btn_id, w));
            }
        });
    };
    if two_rows {
        header_title(ui, ui.available_width());
        ui.add_space(6.0);
        buttons(ui, true);
    } else {
        ui.horizontal(|ui| {
            let title_w = (ui.available_width() - buttons_w - 16.0).max(120.0);
            header_title(ui, title_w);
            buttons(ui, false);
        });
    }
    ui.add_space(10.0);
    if new > 0 {
        egui::Frame::none()
            .fill(Color32::from_rgb(28, 26, 18))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(74, 58, 16)))
            .rounding(10.0)
            .inner_margin(egui::Margin::symmetric(14.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let text_w = (ui.available_width() - 190.0).max(200.0);
                    ui.allocate_ui_with_layout(vec2(text_w, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{new} new episode{} since cards were last made for this series. Continue makes {} with this series' design – {style_name}, its colours, font, size and layout, as on its other cards.",
                                    if new == 1 { "" } else { "s" },
                                    if new == 1 { "it" } else { "them" }
                                ))
                                .color(TEXT),
                            )
                            .wrap(),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled_ui(!busy, |ui| {
                            if primary(ui, &format!("▶  Continue · {new} new"))
                                .on_hover_text(format!("Make the cards for the new episodes in {style_name}"))
                                .clicked()
                            {
                                let key = series.key.clone();
                                app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Series(key), What::New, p, c));
                            }
                        });
                    });
                });
            });
        ui.add_space(10.0);
    }

    // season chips
    let seasons = series.seasons();
    if app.season.map(|s| !seasons.contains(&s)).unwrap_or(true) {
        app.season = seasons.iter().copied().find(|s| *s > 0).or(seasons.first().copied());
    }
    let season = app.season.unwrap_or(1);
    let eps: Vec<Episode> = series.episodes.iter().filter(|e| e.season == season).cloned().collect();
    ui.horizontal_wrapped(|ui| {
        for s in &seasons {
            let label = if *s == 0 { "Specials".to_string() } else { format!("Season {s}") };
            if chip(ui, &label, app.season == Some(*s)).clicked() {
                app.season = Some(*s);
            }
        }
        ui.add_space(8.0);
        let all_ticked = !eps.is_empty() && eps.iter().all(|e| app.ep_sel.contains(&e.key));
        if small_button(ui, if all_ticked { "Clear season" } else { "Select season" })
            .on_hover_text("Tick every episode of this season (Ctrl+A ticks the whole series, Esc clears)")
            .clicked()
        {
            if all_ticked {
                app.ep_sel.retain(|k| !eps.iter().any(|e| &e.key == k));
            } else {
                for e in &eps {
                    if !app.ep_sel.contains(&e.key) {
                        app.ep_sel.push(e.key.clone());
                    }
                }
            }
        }
    });
    // Ctrl+A: the whole series; Esc: none
    let no_text_focus = ctx.memory(|m| m.focused().is_none());
    if no_text_focus {
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) {
            app.ep_sel = series.episodes.iter().map(|e| e.key.clone()).collect();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.ep_sel.clear();
        }
    }
    ui.add_space(10.0);
    let activity_h = 64.0 + if app.ep_sel.is_empty() { 0.0 } else { 54.0 };
    let avail = ui.available_height() - activity_h;
    egui::ScrollArea::vertical().max_height(avail).auto_shrink([false; 2]).show(ui, |ui| {
        let width = ui.available_width();
        let gap = 16.0;
        let cols = ((width + gap) / (230.0 + gap)).floor().max(1.0) as usize;
        let card_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
        for row in eps.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for ep in row {
                    episode_card(app, ctx, ui, &series, ep, card_w);
                }
            });
            ui.add_space(gap - 8.0);
        }
        if eps.is_empty() {
            muted(ui, "No episodes in this season on Plex.");
        }
    });
    selection_bar(app, ctx, ui, &series);
    activity(app, ctx, ui);
}

/// Look in a folder or .zip for cards to import into a series
pub fn open_import(app: &mut App, series_key: &str, from: &std::path::Path) {
    let Some(series) = app.lib.find(series_key).cloned() else { return };
    match crate::import::scan(from) {
        Ok(files) if files.is_empty() => app.toast("No pictures (.jpg, .png, .webp) found there".to_string(), false),
        Ok(files) => app.import = Some(super::ImportDialog::new(&series, from, files)),
        Err(e) => app.toast(format!("Couldn't read it: {e}"), false),
    }
}

fn import_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut d) = app.import.take() else { return };
    let Some(series) = app.lib.find(&d.series).cloned() else { return };
    let mut open = true;
    let mut go = false;
    let ep_name = |k: &str| series.episodes.iter().find(|e| e.key == k).map(|e| format!("S{} · E{} {}", e.season, e.episode, e.title)).unwrap_or_default();
    egui::Window::new(format!("Import into {}", series.title))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(760.0)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let matched = d.assign.iter().filter(|a| a.is_some()).count();
            let has_card = |k: &Option<String>| k.as_ref().map(|k| app.lib.cards.contains_key(k)).unwrap_or(false);
            let existing = d.assign.iter().filter(|a| has_card(a)).count();
            let unplaced = d.assign.iter().filter(|a| a.is_none()).count();
            ui.label(
                RichText::new(format!("{} files · {} matched{} · {} to choose or leave out", d.files.len(), matched, if existing > 0 { format!(" · {existing} already have a card") } else { String::new() }, unplaced))
                    .color(MUTED),
            );
            ui.label(RichText::new(&d.from).size(11.5).color(MUTED));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("These are").strong());
                super::settings_page::choice_pair(ui, &mut d.as_pictures, "Finished cards", "Pictures to put a style on");
            });
            if d.as_pictures {
                let lib_cfg = app.lib.config_for(&series.key);
                let own = engine::style_and_options(&app.settings, &lib_cfg).0;
                let name_of = |id: &str| pipeline::styles().iter().find(|s| s.identifier == id).map(|s| s.name.clone()).unwrap_or(id.to_string());
                let shown = match &d.style {
                    None => format!("The series' style – {}", name_of(&own)),
                    Some(id) => name_of(id),
                };
                ui.horizontal(|ui| {
                    ui.label("Make them in");
                    egui::ComboBox::from_id_salt("imp_style").width(300.0).selected_text(shown).height(360.0).show_ui(ui, |ui| {
                        if ui.selectable_label(d.style.is_none(), format!("The series' style – {}", name_of(&own))).clicked() {
                            d.style = None;
                        }
                        for st in pipeline::styles().iter().filter(|s| !s.hidden) {
                            if ui.selectable_label(d.style.as_deref() == Some(st.identifier.as_str()), &st.name).clicked() {
                                d.style = Some(st.identifier.clone());
                            }
                        }
                    });
                });
            }
            ui.add_space(6.0);
            let eps: Vec<(String, String)> = series.episodes.iter().map(|e| (e.key.clone(), format!("S{} · E{} {}", e.season, e.episode, e.title))).collect();
            egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("import_grid").num_columns(4).striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
                    for i in 0..d.files.len() {
                        let a = d.assign[i].clone();
                        let (mark, col) = match &a {
                            None => ("?", BAD),
                            Some(_) if has_card(&a) => ("!", WARN),
                            Some(_) => ("✓", OK),
                        };
                        ui.label(RichText::new(mark).font(bold(14.0)).color(col));
                        ui.add_sized(vec2(270.0, 22.0), egui::Label::new(RichText::new(&d.files[i].name).monospace().size(12.0)).truncate()).on_hover_text(&d.files[i].name);
                        let shown = a.as_deref().map(ep_name).unwrap_or_else(|| "Not an episode – choose".into());
                        egui::ComboBox::from_id_salt(("imp", i)).width(280.0).selected_text(shown).show_ui(ui, |ui| {
                            if ui.selectable_label(a.is_none(), "Leave it out").clicked() {
                                d.assign[i] = None;
                            }
                            for (k, name) in &eps {
                                if ui.selectable_label(a.as_deref() == Some(k), name).clicked() {
                                    d.assign[i] = Some(k.clone());
                                }
                            }
                        });
                        if has_card(&a) {
                            let mut r = d.replace[i];
                            if ui.checkbox(&mut r, "Replace its card").changed() {
                                d.replace[i] = r;
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Season if the name has none").color(MUTED));
                let before = d.default_season;
                ui.add(egui::DragValue::new(&mut d.default_season).range(0..=99));
                if d.default_season != before {
                    for i in 0..d.files.len() {
                        if d.files[i].number.map(|n| n.0 < 0).unwrap_or(false) {
                            d.assign[i] = crate::import::episode_for(&series, &d.files[i], d.default_season);
                        }
                    }
                }
            });
            ui.add_space(4.0);
            switch(ui, &mut d.upload, "Upload them to Plex");
            if !d.as_pictures {
                switch(ui, &mut d.keep, "Keep them – don't replace with made cards");
            }
            switch(ui, &mut d.make_rest, "Make cards for the episodes that weren't in the import");
            if d.as_pictures {
                muted(ui, "The pictures are kept as each episode's picture, so making a card again later uses them, not Plex's frame.");
            } else {
                muted(ui, "Imported cards show an Imported tag. Make this card again, Reset and Undo work on them like any other card.");
            }
            ui.add_space(6.0);
            let count = (0..d.files.len()).filter(|&i| d.assign[i].is_some() && (!has_card(&d.assign[i]) || d.replace[i])).count();
            ui.horizontal(|ui| {
                ui.add_enabled_ui(count > 0, |ui| {
                    let verb = if d.as_pictures { "Make" } else { "Import" };
                    if primary(ui, &format!("{verb} {count} card{}", if count == 1 { "" } else { "s" })).clicked() {
                        go = true;
                    }
                });
            });
        });
    if go {
        let has = |k: &String| app.lib.cards.contains_key(k);
        let jobs: Vec<(String, crate::import::Source)> = (0..d.files.len())
            .filter_map(|i| d.assign[i].clone().filter(|k| !has(k) || d.replace[i]).map(|k| (k, d.files[i].source.clone())))
            .collect();
        let (key, keep, upload, make_rest, title) = (d.series.clone(), d.keep, d.upload, d.make_rest, series.title.clone());
        let eps: Vec<String> = jobs.iter().map(|j| j.0.clone()).collect();
        let sr = series.clone();
        if d.as_pictures {
            // the pictures become the episodes' pictures now (so the queued cards use them)
            let mut ok = Vec::new();
            for (k, src) in &jobs {
                match crate::import::import_picture(&sr, k, src) {
                    Ok(_) => ok.push(k.clone()),
                    Err(e) => app.toast(format!("Couldn't bring in a picture: {e}"), false),
                }
            }
            if let Some(style) = d.style.clone() {
                let _ = crate::library::Library::update(|l| {
                    let c = l.config.entry(key.clone()).or_default();
                    for e in &ok {
                        let o = c.episode_options.entry(e.clone()).or_default();
                        o.values.insert("ftc_style".into(), style.clone());
                    }
                });
                app.lib = crate::library::Library::load();
            }
            if !ok.is_empty() {
                app.queue_job(ctx, &title, &format!("Cards on imported pictures ({})", ok.len()), crate::queue::Job::Make { series: key.clone(), season: None, episodes: ok.clone(), remake: true });
                if upload && app.settings.plex_ready() {
                    app.queue_job(ctx, &title, &format!("Upload ({})", ok.len()), crate::queue::Job::UploadEpisodes { series: key.clone(), episodes: ok });
                }
            }
            if make_rest {
                app.queue_job(ctx, &title, "Make missing cards", crate::queue::Job::Make { series: key, season: None, episodes: vec![], remake: false });
            }
            return;
        }
        app.start(ctx, move |s, p, _c| {
            let mut ok = 0;
            for (k, src) in &jobs {
                match crate::import::import_one(s, &sr, k, src, keep) {
                    Ok(_) => ok += 1,
                    Err(e) => engine::log(p, format!("Couldn't import a card: {e}")),
                }
            }
            engine::log(p, format!("Imported {ok} card{} into {}", if ok == 1 { "" } else { "s" }, sr.title));
        });
        if upload && app.settings.plex_ready() {
            app.queue_job(ctx, &title, &format!("Upload imported cards ({})", eps.len()), crate::queue::Job::UploadEpisodes { series: key.clone(), episodes: eps });
        }
        if make_rest {
            app.queue_job(ctx, &title, "Make missing cards", crate::queue::Job::Make { series: key, season: None, episodes: vec![], remake: false });
        }
        return;
    }
    if open {
        app.import = Some(d);
    }
}

/// Ask Plex for one series again (in the background)
fn refresh_one(app: &mut App, ctx: &egui::Context, key: &str) {
    let k = key.to_string();
    app.start(ctx, move |s, p, _c| {
        let line = match engine::refresh_series(s, &k) {
            Ok((before, now, changed)) => {
                let added = now.saturating_sub(before);
                let mut parts = Vec::new();
                if added > 0 {
                    parts.push(format!("{added} new episode{}", if added == 1 { "" } else { "s" }));
                }
                if changed > 0 {
                    parts.push(format!("{changed} title{} changed", if changed == 1 { "" } else { "s" }));
                }
                if parts.is_empty() {
                    "Refreshed the series – nothing new".to_string()
                } else {
                    format!("Refreshed the series – {}", parts.join(", "))
                }
            }
            Err(e) => format!("Couldn't refresh the series: {e}"),
        };
        engine::log(p, line);
    });
}

/// The bar for ticked episodes: what to do to just those
fn selection_bar(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui, series: &Series) {
    if app.ep_sel.is_empty() {
        return;
    }
    let sel = app.ep_sel.clone();
    let n = sel.len();
    let key = series.key.clone();
    let title = series.title.clone();
    ui.add_space(6.0);
    egui::Frame::none()
        .fill(Color32::from_rgb(36, 40, 47))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(58, 64, 74)))
        .rounding(10.0)
        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let narrow = ui.available_width() < 900.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{n} selected")).font(bold(14.0)).color(ACCENT));
                ui.add_space(2.0);
                let what = |w: &str| format!("{w} ({n} card{})", if n == 1 { "" } else { "s" });
                ui.menu_button(RichText::new("Make again ▾").size(13.0), |ui| {
                    super::compact_menu(ui, 220.0);
                    if ui.button("On the same pictures").clicked() {
                        app.queue_job(ctx, &title, &what("Make again"), crate::queue::Job::Make { series: key.clone(), season: None, episodes: sel.clone(), remake: true });
                        ui.close_menu();
                    }
                    if ui.button("On fresh pictures").on_hover_text("Downloads each episode's picture again first").clicked() {
                        app.queue_job(ctx, &title, &what("Make again on fresh pictures"), crate::queue::Job::MakeFresh { series: key.clone(), episodes: sel.clone() });
                        ui.close_menu();
                    }
                    if ui.add_enabled(app.settings.plex_ready(), egui::Button::new("On the pictures on Plex now")).on_hover_text("Draws the style on whatever each episode shows on Plex – your imported or uploaded cards").clicked() {
                        app.queue_job(ctx, &title, &what("Make on the pictures on Plex now"), crate::queue::Job::MakeFrom { series: key.clone(), episodes: sel.clone(), from: "plex".into() });
                        ui.close_menu();
                    }
                });
                if small_button(ui, if narrow { "Style…" } else { "Apply a style…" }).clicked() {
                    app.pick_for = Some((key.clone(), sel.clone(), false));
                }
                if small_button(ui, if narrow { "Design…" } else { "Saved design…" }).clicked() {
                    app.pick_for = Some((key.clone(), sel.clone(), true));
                }
                ui.menu_button(RichText::new(if narrow { "Side" } else { "Redo on a side" }).size(13.0), |ui| {
                    let mut pick: Option<String> = None;
                    if ui.button("As the series has it").clicked() {
                        pick = Some(String::new());
                    }
                    ui.separator();
                    egui::Grid::new("sel_redo_grid").num_columns(3).spacing([4.0, 4.0]).show(ui, |ui| {
                        for (u, ul) in super::position::UPDOWN {
                            for (a, al) in super::position::ACROSS {
                                let label = match (u, a) {
                                    ("middle", "middle") => "Middle".to_string(),
                                    ("middle", _) => al.to_string(),
                                    (_, "middle") => ul.to_string(),
                                    _ => format!("{ul} {}", al.to_lowercase()),
                                };
                                if ui.add_sized(egui::vec2(76.0, 26.0), egui::Button::new(label)).clicked() {
                                    pick = Some(super::position::join(a, u));
                                }
                            }
                            ui.end_row();
                        }
                    });
                    if let Some(v) = pick {
                        for e in &sel {
                            let name = series.episodes.iter().find(|x| &x.key == e).map(|x| format!("{} S{:02}E{:02}", series.title, x.season, x.episode)).unwrap_or(title.clone());
                            let w = if v.is_empty() { "Redo as the series has it".to_string() } else { format!("Redo at the {}", super::position::describe(&v)) };
                            app.queue_job(ctx, &name, &w, crate::queue::Job::Redo { series: key.clone(), episode: e.clone(), side: v.clone() });
                        }
                        ui.close_menu();
                    }
                });
                ui.add_enabled_ui(app.settings.plex_ready(), |ui| {
                    if small_button(ui, "Upload").clicked() {
                        app.queue_job(ctx, &title, &what("Upload"), crate::queue::Job::UploadEpisodes { series: key.clone(), episodes: sel.clone() });
                    }
                    if small_button(ui, "Reset").on_hover_text("Get the titles from Plex again and make the cards again").clicked() {
                        app.queue_job(ctx, &title, &what("Reset"), crate::queue::Job::Reset { series: key.clone(), episodes: sel.clone() });
                    }
                    if small_button(ui, "Undo").on_hover_text("Take these cards off and put Plex's own pictures back").clicked() {
                        app.queue_job(ctx, &title, &what("Undo"), crate::queue::Job::Undo { episodes: sel.clone() });
                    }
                });
                if small_button(ui, "Clear").on_hover_text("Untick them all (Esc)").clicked() {
                    app.ep_sel.clear();
                }
            });
        });
}

/// Card styles gets a series' design: its style becomes the default, with the series' settings
pub fn use_design_in_styles(app: &mut App, key: &str) {
    let cfg = app.lib.config_for(key);
    let (style, opts) = engine::style_and_options(&app.settings, &cfg);
    let title = app.lib.find(key).map(|s| s.title.clone()).unwrap_or_default();
    app.save_style_options(&style, opts);
    app.settings.default_style = style.clone();
    app.draft.default_style = style.clone();
    let _ = app.settings.save();
    app.style_sel = style.clone();
    app.design_from = Some((key.to_string(), title.clone()));
    app.design_from_style = Some(style);
    app.page = super::Page::Styles;
    app.toast(format!("{title}'s design is in Card styles"), true);
}

/// What a series' design is, in a few words: the style, the title colour or gradient, the size
pub fn design_summary(app: &App, cfg: &crate::library::SeriesConfig) -> (String, Vec<(String, String)>) {
    let (style, opts) = engine::style_and_options(&app.settings, cfg);
    let name = pipeline::style(&style).map(|s| s.name.clone()).unwrap_or(style.clone());
    let v = |k: &str| opts.values.get(k).map(|x| x.trim().to_string()).filter(|x| !x.is_empty());
    let colour = match (v("font_color"), v("ftc_title_gradient")) {
        (Some(a), Some(b)) => Some(format!("{a} to {b}")),
        (None, Some(b)) => Some(format!("gradient to {b}")),
        (Some(a), None) => Some(a),
        _ => None,
    };
    let size = v("font_size").and_then(|x| x.parse::<f64>().ok()).filter(|x| (x - 1.0).abs() > 0.001).map(|x| format!("{:.0}%", x * 100.0));
    let mut short = vec![name.clone()];
    short.extend(colour.clone());
    short.extend(size.clone());
    // the full list, for the hover
    let label = |k: &str| -> String {
        match k {
            "font_color" => "Title colour".into(),
            "ftc_title_gradient" => "Gradient to".into(),
            "ftc_title_gradient_dir" => "Gradient direction".into(),
            "ftc_index_gradient" => "Season/episode gradient".into(),
            "font_size" => "Title size".into(),
            "font_file" => "Font".into(),
            "font_case" => "Title case".into(),
            "font_interline_spacing" => "Line spacing".into(),
            "font_kerning" => "Letter spacing".into(),
            "ftc_position" => "Text position".into(),
            other => other.replace("ftc_", "").replace('_', " "),
        }
    };
    let mut all: Vec<(String, String)> = vec![("Style".into(), name)];
    if let Some(f) = &opts.font_file {
        all.push(("Font".into(), std::path::Path::new(f).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()));
    }
    if opts.hide_season_text {
        all.push(("Season text".into(), "hidden".into()));
    }
    if opts.hide_episode_text {
        all.push(("Episode text".into(), "hidden".into()));
    }
    if !opts.font_case.is_empty() {
        all.push(("Title case".into(), opts.font_case.clone()));
    }
    if !opts.season_text_format.is_empty() {
        all.push(("Season text".into(), opts.season_text_format.clone()));
    }
    if !opts.episode_text_format.is_empty() {
        all.push(("Episode text".into(), opts.episode_text_format.clone()));
    }
    for (k, val) in &opts.values {
        if !val.trim().is_empty() {
            all.push((label(k), if k == "font_size" { size.clone().unwrap_or(val.clone()) } else { val.clone() }));
        }
    }
    if let Some(l) = &cfg.size_lock {
        all.push(("Same title size on every episode".into(), if l == "match" { "matched".into() } else { format!("{l}%") }));
    }
    if all.len() == 1 {
        all.push(("Everything else".into(), "the style's own (nothing changed)".into()));
    }
    (short.join(" · "), all)
}

/// The series' episodes whose card was imported
fn imported_in(lib: &Library, series: &Series) -> Vec<String> {
    series.episodes.iter().filter(|e| lib.cards.get(&e.key).map(|c| c.imported).unwrap_or(false)).map(|e| e.key.clone()).collect()
}

/// "Put the style on imported cards": asks first, then makes them on their imported pictures
fn style_imported_dialog(app: &mut App, ctx: &egui::Context) {
    let Some((key, mut upload)) = app.style_imported.clone() else { return };
    let Some(series) = app.lib.find(&key).cloned() else {
        app.style_imported = None;
        return;
    };
    let eps = imported_in(&app.lib, &series);
    let cfg = app.lib.config_for(&key);
    let style = engine::style_and_options(&app.settings, &cfg).0;
    let style_name = pipeline::styles().iter().find(|s| s.identifier == style).map(|s| s.name.clone()).unwrap_or(style);
    let n = eps.len();
    let mut open = true;
    let mut go = false;
    let mut cancel = false;
    egui::Window::new(format!("Put {style_name} on {n} imported card{}?", if n == 1 { "" } else { "s" }))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            muted(ui, "Each card is made again on its imported picture. The imported cards are kept, so you can put any of them back: right-click a card, then Put the old card back.");
            ui.add_space(6.0);
            ui.add_enabled_ui(app.settings.plex_ready(), |ui| switch(ui, &mut upload, "Upload them to Plex when they're made"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(n > 0, |ui| {
                    if primary(ui, &format!("Make {n} card{}", if n == 1 { "" } else { "s" })).clicked() {
                        go = true;
                    }
                });
                if secondary(ui, "Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    if go {
        app.style_imported = None;
        let title = series.title.clone();
        app.queue_job(ctx, &title, &format!("Style on imported cards ({n})"), crate::queue::Job::MakeFrom { series: key.clone(), episodes: eps.clone(), from: "imported".into() });
        if upload && app.settings.plex_ready() {
            app.queue_job(ctx, &title, &format!("Upload ({n})"), crate::queue::Job::UploadEpisodes { series: key, episodes: eps });
        }
    } else if !open || cancel {
        app.style_imported = None;
    } else {
        app.style_imported = Some((key, upload));
    }
}

/// Picking a style or a saved design for the ticked episodes
fn pick_dialog(app: &mut App, ctx: &egui::Context) {
    let Some((key, eps, design)) = app.pick_for.clone() else { return };
    let mut open = true;
    let mut chosen: Option<(String, Option<crate::pipeline::CardOptions>, String)> = None;
    let search_id = egui::Id::new("pick_style_search");
    egui::Window::new(if design { format!("Use a saved design on {} episodes", eps.len()) } else { format!("Apply a style to {} episodes", eps.len()) })
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            muted(ui, "Only the ticked episodes change – the rest of the series keeps its own look. The cards are made again through the queue.");
            ui.add_space(6.0);
            if !design {
                let mut q: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut q).hint_text("Find a style…").desired_width(f32::INFINITY));
                ui.data_mut(|d| d.insert_temp(search_id, q));
            }
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                if design {
                    if app.settings.designs.is_empty() {
                        muted(ui, "No saved designs yet – right-click a card and choose Save this design….");
                    }
                    for d in app.settings.designs.clone() {
                        let name = if d.name.is_empty() { "Unnamed design".to_string() } else { d.name.clone() };
                        if ui.selectable_label(false, &name).clicked() {
                            chosen = Some((d.style.clone(), Some(d.options.clone()), name));
                        }
                    }
                } else {
                    let q: String = ui.data(|d| d.get_temp::<String>(search_id)).unwrap_or_default().to_lowercase();
                    for st in pipeline::styles().iter().filter(|s| !s.hidden && (q.is_empty() || s.name.to_lowercase().contains(&q))) {
                        if ui.selectable_label(false, &st.name).clicked() {
                            chosen = Some((st.identifier.clone(), None, st.name.clone()));
                        }
                    }
                }
            });
        });
    if !open {
        app.pick_for = None;
    }
    if let Some((style, opts, name)) = chosen {
        app.pick_for = None;
        let mut o = opts.clone().unwrap_or_default();
        o.values.insert("ftc_style".into(), style);
        if opts.is_some() {
            o.values.insert("ftc_design".into(), "1".into());
        }
        let _ = crate::library::Library::update(|l| {
            let c = l.config.entry(key.clone()).or_default();
            for e in &eps {
                c.episode_options.insert(e.clone(), o.clone());
            }
        });
        app.lib = crate::library::Library::load();
        let title = app.lib.find(&key).map(|s| s.title.clone()).unwrap_or_default();
        app.queue_job(ctx, &title, &format!("{name} on {} episodes", eps.len()), crate::queue::Job::Make { series: key.clone(), season: None, episodes: eps.clone(), remake: true });
    }
}

fn episode_card(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui, series: &Series, ep: &Episode, w: f32) {
    let st = app.status_of(&ep.key);
    let file: Option<PathBuf> = app.lib.cards.get(&ep.key).map(|c| PathBuf::from(&c.file)).filter(|p| p.exists());
    let img_h = w * 9.0 / 16.0;
    let total = vec2(w, img_h + 62.0);
    let (rect, resp) = ui.allocate_exact_size(total, Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, Rounding::same(10.0), PANEL);
    let img_rect = egui::Rect::from_min_size(rect.min, vec2(w, img_h));
    // our card if there is one, otherwise what Plex shows for the episode now
    let on_plex = if file.is_none() && app.settings.plex_ready() { app.plex_thumbs.get(&ep.key, &ep.thumb) } else { None };
    let shown = file.as_ref().or(on_plex.as_ref()).and_then(|f| app.images.get(f, 640));
    match shown {
        Some(tex) => {
            ui.painter().with_clip_rect(img_rect).image(
                tex.id(),
                img_rect,
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            if file.is_none() {
                let g = ui.painter().layout_no_wrap("Now on Plex".into(), bold(11.0), Color32::WHITE);
                let r = egui::Rect::from_min_size(img_rect.min + vec2(8.0, 8.0), g.size() + vec2(12.0, 6.0));
                ui.painter().rect_filled(r, Rounding::same(r.height() / 2.0), Color32::from_black_alpha(170));
                ui.painter().galley(r.min + vec2(6.0, 3.0), g, Color32::WHITE);
            }
        }
        None => placeholder(
            ui,
            img_rect,
            if file.is_some() || (app.settings.plex_ready() && !ep.thumb.is_empty()) { "Loading…" } else { "No card yet" },
        ),
    }
    let ticked = app.ep_sel.contains(&ep.key);
    let stroke = if ticked {
        Stroke::new(2.5_f32, ACCENT)
    } else if resp.hovered() {
        Stroke::new(1.5_f32, ACCENT)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))
    };
    ui.painter().rect_stroke(rect, Rounding::same(10.0), stroke);
    // the tick box: shown on hover, when ticked, or while any are ticked
    let tick = egui::Rect::from_min_size(pos2(img_rect.right() - 32.0, img_rect.top() + 9.0), vec2(22.0, 22.0));
    if ticked || resp.hovered() || !app.ep_sel.is_empty() {
        let p = ui.painter();
        if ticked {
            p.rect_filled(tick, Rounding::same(5.0), ACCENT);
            let (a, b, c) = (tick.lerp_inside(vec2(0.24, 0.52)), tick.lerp_inside(vec2(0.43, 0.72)), tick.lerp_inside(vec2(0.78, 0.30)));
            p.line_segment([a, b], Stroke::new(2.6_f32, ON_ACCENT));
            p.line_segment([b, c], Stroke::new(2.6_f32, ON_ACCENT));
        } else {
            p.rect_filled(tick, Rounding::same(5.0), Color32::from_black_alpha(110));
            p.rect_stroke(tick, Rounding::same(5.0), Stroke::new(1.5_f32, Color32::from_white_alpha(200)));
        }
    }
    if resp.clicked() {
        let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
        let on_tick = resp.interact_pointer_pos().map(|pp| tick.expand(4.0).contains(pp)).unwrap_or(false);
        if shift {
            // everything between the last one clicked and this one (in this season)
            let season: Vec<String> = series.episodes.iter().filter(|e| e.season == ep.season).map(|e| e.key.clone()).collect();
            let a = app.ep_anchor.as_ref().and_then(|k| season.iter().position(|x| x == k));
            let b = season.iter().position(|x| x == &ep.key);
            if let (Some(a), Some(b)) = (a, b) {
                for k in &season[a.min(b)..=a.max(b)] {
                    if !app.ep_sel.contains(k) {
                        app.ep_sel.push(k.clone());
                    }
                }
            } else if !ticked {
                app.ep_sel.push(ep.key.clone());
            }
        } else if ctrl || on_tick || !app.ep_sel.is_empty() {
            if ticked {
                app.ep_sel.retain(|k| k != &ep.key);
            } else {
                app.ep_sel.push(ep.key.clone());
            }
        }
        app.ep_anchor = Some(ep.key.clone());
    }
    // text under the picture
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_max(
                pos2(rect.left() + 12.0, img_rect.bottom() + 8.0),
                pos2(rect.right() - 12.0, rect.bottom() - 6.0),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.spacing_mut().item_spacing.y = 4.0;
    child.horizontal(|ui| {
        ui.label(RichText::new(format!("S{:02}E{:02}", ep.season, ep.episode)).font(bold(14.0)));
        if app.lib.cards.get(&ep.key).map(|c| c.imported).unwrap_or(false) {
            ui.label(RichText::new("Imported").size(11.0).color(INFO));
        }
        // its own text layout (Edit style → This card only)
        if super::editor_page::has_own_layout(&app.lib, &series.key, &ep.key) {
            ui.label(RichText::new("Own layout").size(11.0).color(INFO)).on_hover_text("Its text was moved for this card only – right-click it, then Back to the style's layout");
        }
        if app.lib.old_cards.contains_key(&ep.key) {
            ui.label(RichText::new("Old kept").size(11.0).color(MUTED)).on_hover_text("The card from before it was made again is kept – right-click it, then Put the old card back");
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| status_pill(ui, st));
    });
    child.add(egui::Label::new(RichText::new(&ep.title).size(12.5).color(MUTED)).truncate());

    if resp.double_clicked() {
        if let Some(f) = &file {
            crate::win::open(&f.display().to_string());
        }
    }
    let key = series.key.clone();
    let ep_key = ep.key.clone();
    let busy = app.busy();
    resp.on_hover_text("Right-click for options, double-click to open the card, Ctrl+click or the tick to pick several").context_menu(|ui| {
        super::compact_menu(ui, 236.0);
        // a ticked card: the same choices for all the ticked ones
        let many = app.ep_sel.len();
        if many > 1 && app.ep_sel.contains(&ep_key) {
            caps(ui, &format!("{many} ticked cards"));
            let sel = app.ep_sel.clone();
            let title = series.title.clone();
            if ui.button(format!("Make all {many} again")).clicked() {
                app.queue_job(ctx, &title, &format!("Make again ({many} cards)"), crate::queue::Job::Make { series: key.clone(), season: None, episodes: sel.clone(), remake: true });
                ui.close_menu();
            }
            if ui.add_enabled(!busy, egui::Button::new(format!("Make all {many} again on fresh pictures"))).clicked() {
                app.queue_job(ctx, &title, &format!("Make again on fresh pictures ({many} cards)"), crate::queue::Job::MakeFresh { series: key.clone(), episodes: sel.clone() });
                ui.close_menu();
            }
            if ui
                .add_enabled(app.settings.plex_ready(), egui::Button::new(format!("Make all {many} on the pictures on Plex now")))
                .on_hover_text("Draws the style on whatever each episode shows on Plex – your imported or uploaded cards. A card made here and uploaded keeps its own picture.")
                .clicked()
            {
                app.queue_job(ctx, &title, &format!("Make on the pictures on Plex now ({many} cards)"), crate::queue::Job::MakeFrom { series: key.clone(), episodes: sel.clone(), from: "plex".into() });
                ui.close_menu();
            }
            if ui.button(format!("Apply a style to all {many}…")).clicked() {
                app.pick_for = Some((key.clone(), sel.clone(), false));
                ui.close_menu();
            }
            if ui.button(format!("Use a saved design on all {many}…")).clicked() {
                app.pick_for = Some((key.clone(), sel.clone(), true));
                ui.close_menu();
            }
            if ui.add_enabled(app.settings.plex_ready(), egui::Button::new(format!("Upload all {many} to Plex"))).clicked() {
                app.queue_job(ctx, &title, &format!("Upload ({many} cards)"), crate::queue::Job::UploadEpisodes { series: key.clone(), episodes: sel.clone() });
                ui.close_menu();
            }
            ui.separator();
        }
        let ep_label = format!("S{:02}E{:02}", ep.season, ep.episode);
        super::designs_ui::design_header(app, ui, &key, &ep_label);
        ui.separator();
        if ui.add_enabled(!busy, egui::Button::new("Make this card again")).clicked() {
            let (k, e) = (key.clone(), ep_key.clone());
            app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Episodes(k, vec![e]), What::Remake, p, c));
            ui.close_menu();
        }
        if ui.button("Edit style…").on_hover_text("Open this card's style on this episode's picture: move the text, and fix the cut-out when the style has one").clicked() {
            super::editor_page::open_for_card(app, &key, Some(&ep_key));
            ui.close_menu();
        }
        if app.lib.old_cards.contains_key(&ep_key) {
            if ui.add_enabled(!busy, egui::Button::new("Put the old card back")).on_hover_text("Go back to the card from before it was last made again (sent to Plex again if it was uploaded). Do it again to swap back.").clicked() {
                let e = ep_key.clone();
                let name = ep_name_for(&series, &ep);
                app.start(ctx, move |s, p, _c| {
                    let line = match engine::put_back_old_card(s, &e) {
                        Ok(true) => format!("Put the old card back for {name} and sent it to Plex"),
                        Ok(false) => format!("Put the old card back for {name}"),
                        Err(err) => format!("{name}: couldn't put the old card back ({err})"),
                    };
                    if let Ok(mut g) = p.lock() {
                        g.log.push_front(line);
                        g.generation += 1;
                    }
                });
                ui.close_menu();
            }
        }
        if super::editor_page::has_own_layout(&app.lib, &key, &ep_key) {
            if ui.button("Back to the style's layout").on_hover_text("Drop the text moves made for this card only (make the card again to see it)").clicked() {
                super::editor_page::clear_own_layout(app, &key, &ep_key);
                ui.close_menu();
            }
        }
        let ep_name = format!("{} S{:02}E{:02}", series.title, ep.season, ep.episode);
        let own_side = app.lib.config_for(&key).episode_options.get(&ep_key).and_then(|o| o.values.get("ftc_position").cloned()).unwrap_or_default();
        ui.menu_button("Redo on another side", |ui| {
            super::compact_menu(ui, 240.0);
            let mut pick: Option<String> = None;
            if ui.add(egui::SelectableLabel::new(own_side.is_empty(), "As the series has it")).clicked() {
                pick = Some(String::new());
            }
            ui.separator();
            let (oa, ou) = super::position::parse(&own_side);
            egui::Grid::new(("redo_grid", &ep_key)).num_columns(3).spacing([4.0, 4.0]).show(ui, |ui| {
                for (u, ul) in super::position::UPDOWN {
                    for (a, al) in super::position::ACROSS {
                        let label = match (u, a) {
                            ("middle", "middle") => "Middle".to_string(),
                            ("middle", _) => al.to_string(),
                            (_, "middle") => ul.to_string(),
                            _ => format!("{ul} {}", al.to_lowercase()),
                        };
                        let on = oa == a && ou == u;
                        if ui.add_sized(egui::vec2(76.0, 26.0), egui::SelectableLabel::new(on, label)).clicked() {
                            pick = Some(super::position::join(a, u));
                        }
                    }
                    ui.end_row();
                }
            });
            if let Some(v) = pick {
                let what = if v.is_empty() { "Redo as the series has it".to_string() } else { format!("Redo at the {}", super::position::describe(&v)) };
                app.queue_job(ctx, &ep_name, &what, crate::queue::Job::Redo { series: key.clone(), episode: ep_key.clone(), side: v });
                ui.close_menu();
            }
        });
        ui.menu_button("Picture", |ui| {
            super::compact_menu(ui, 268.0);
            // (source priority: None = as Settings has it)
            let mut go: Option<(bool, Option<&str>)> = None;
            if ui.add_enabled(!busy, egui::Button::new("Make again on the same picture")).clicked() {
                go = Some((false, None));
            }
            if ui.add_enabled(!busy, egui::Button::new("Make again on a fresh picture")).clicked() {
                go = Some((true, None));
            }
            ui.separator();
            let imported = app.lib.cards.get(&ep_key).map(|c| c.imported).unwrap_or(false);
            let mut from: Option<&str> = None;
            if ui
                .add_enabled(imported, egui::Button::new("Use the imported picture"))
                .on_hover_text("Make the card in its style on the picture you imported")
                .on_disabled_hover_text("For cards you imported (marked Imported)")
                .clicked()
            {
                from = Some("imported");
            }
            if ui
                .add_enabled(app.settings.plex_ready(), egui::Button::new("Use the picture on Plex now"))
                .on_hover_text("Make the card in its style on whatever Plex shows for the episode now – a card you uploaded elsewhere too")
                .clicked()
            {
                from = Some("plex");
            }
            if let Some(f) = from {
                let what = if f == "imported" { "Make on the imported picture" } else { "Make on the picture on Plex now" };
                app.queue_job(ctx, &ep_name, what, crate::queue::Job::MakeFrom { series: key.clone(), episodes: vec![ep_key.clone()], from: f.into() });
                ui.close_menu();
            }
            ui.separator();
            if ui.add_enabled(!busy && app.settings.plex_ready(), egui::Button::new("Fresh picture from Plex")).clicked() {
                go = Some((true, Some("plex")));
            }
            let tmdb = !app.settings.tmdb_key.trim().is_empty();
            if ui
                .add_enabled(!busy && tmdb, egui::Button::new("Fresh still from TMDB"))
                .on_disabled_hover_text("Add a TMDB key in Settings, under Episode pictures")
                .clicked()
            {
                go = Some((true, Some("tmdb")));
            }
            ui.separator();
            ui.label(RichText::new("\"Fresh\" downloads the episode's picture again. \"Use the imported picture\" and \"Use the picture on Plex now\" draw the style on that picture, and keep it for later cards.").size(11.0).color(MUTED));
            if let Some((fresh, from)) = go {
                let (k, e) = (key.clone(), ep_key.clone());
                let from = from.map(str::to_string);
                app.start(ctx, move |s, p, c| {
                    let mut s = s.clone();
                    s.fresh_pictures = fresh;
                    if let Some(f) = from {
                        s.source_priority = f;
                    }
                    engine::run_batch(&s, Scope::Episodes(k, vec![e]), What::Remake, p, c)
                });
                ui.close_menu();
            }
        });
        if ui
            .add_enabled(!busy && file.is_some() && app.settings.plex_ready(), egui::Button::new("Upload to Plex"))
            .clicked()
        {
            let e = ep_key.clone();
            app.start(ctx, move |s, p, _c| {
                let line = match engine::upload_episode(s, &e) {
                    Ok(false) => "Uploaded 1 card".to_string(),
                    Ok(true) => "Uploaded 1 card (Plex refused it at first – sent again as a smaller JPEG)".to_string(),
                    Err(err) => format!("Upload failed: {err}"),
                };
                if let Ok(mut g) = p.lock() {
                    g.log.push_front(line);
                    g.generation += 1;
                }
            });
            ui.close_menu();
        }
        ui.separator();
        ui.menu_button("Design", |ui| {
            super::compact_menu(ui, 240.0);
            super::designs_ui::design_items(app, ui, ctx, &key, Some(&ep_key));
        });
        if ui.add_enabled(file.is_some(), egui::Button::new("Open the card")).clicked() {
            if let Some(f) = &file {
                crate::win::open(&f.display().to_string());
            }
            ui.close_menu();
        }
        if ui.add_enabled(file.is_some(), egui::Button::new("Show in folder")).clicked() {
            if let Some(f) = &file {
                show_in_folder(f);
            }
            ui.close_menu();
        }
        ui.menu_button("More", |ui| {
            super::compact_menu(ui, 260.0);
            if ui.button("Add to queue").on_hover_text("Make this card again when the queue gets to it").clicked() {
                app.queue_job(ctx, &ep_name, "Make this card again", crate::queue::Job::Make { series: key.clone(), season: None, episodes: vec![ep_key.clone()], remake: true });
                ui.close_menu();
            }
        if ui
            .add_enabled(!busy && app.settings.plex_ready(), egui::Button::new("Reset this card"))
            .on_hover_text("Gets the title from Plex again and makes the card again with the series' style – for a card made while the title was TBA")
            .clicked()
        {
            let (k, e) = (key.clone(), ep_key.clone());
            app.start(ctx, move |s, p, _c| {
                let line = match engine::reset_episode(s, &k, &e) {
                    Ok(t) => format!("Reset the card for \"{t}\""),
                    Err(err) => format!("Couldn't reset the card: {err}"),
                };
                if let Ok(mut g) = p.lock() {
                    g.log.push_front(line);
                    g.generation += 1;
                }
            });
            ui.close_menu();
        }
        if ui.add_enabled(!busy, egui::Button::new(format!("Make every card in Season {}", ep.season))).clicked() {
            let (k, s_no) = (key.clone(), ep.season);
            app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Season(k, s_no), What::Remake, p, c));
            ui.close_menu();
        }
            ui.separator();
            style_menu(app, ui, &key);
        });
        ui.separator();
        let has_card = app.lib.cards.contains_key(&ep_key);
        if ui
            .add_enabled(!busy && has_card, egui::Button::new(RichText::new("Undo this card").color(if has_card { BAD } else { MUTED })))
            .on_hover_text("Deletes the card and puts back the picture Plex had before")
            .clicked()
        {
            let e = ep_key.clone();
            app.start(ctx, move |s, p, _c| {
                let line = match engine::undo_episode(s, &e) {
                    Ok(()) => "Undid the card – the episode has no card now".to_string(),
                    Err(err) => format!("Couldn't undo the card: {err}"),
                };
                if let Ok(mut g) = p.lock() {
                    g.log.push_front(line);
                    g.generation += 1;
                }
            });
            ui.close_menu();
        }
    });
}

fn show_in_folder(f: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", f.display())).spawn();
    }
    #[cfg(not(windows))]
    {
        if let Some(d) = f.parent() {
            crate::win::open(&d.display().to_string());
        }
    }
}

fn activity(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui) {
    let p = app.shown_progress();
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        egui::Frame::none()
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45)))
            .rounding(10.0)
            .inner_margin(egui::Margin::symmetric(16.0, 10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Activity").font(bold(14.0)));
                    let line = if p.running && !p.label.is_empty() {
                        if p.total > 0 {
                            format!("{} – {} of {}", p.label, p.done, p.total)
                        } else {
                            p.label.clone()
                        }
                    } else {
                        p.log.front().cloned().unwrap_or_else(|| "Nothing running".into())
                    };
                    let w = ui.available_width() - 360.0;
                    ui.add_sized(vec2(w.max(80.0), 20.0), egui::Label::new(RichText::new(line).size(13.0).color(MUTED)).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_button(ui, "Log").clicked() {
                            app.log_open = !app.log_open;
                        }
                        let n = app.queue.waiting.len();
                        let qlabel = if app.queue.paused && n > 0 { format!("Queue · {n} paused") } else if n > 0 { format!("Queue · {n} waiting") } else { "Queue".to_string() };
                        if small_button(ui, &qlabel).clicked() {
                            app.queue_open = !app.queue_open;
                        }
                        let mine = app.worker.as_ref().map(|w| !w.is_finished()).unwrap_or(false);
                        if mine && small_button(ui, "Stop").clicked() {
                            app.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        let frac = if p.total > 0 { p.done as f32 / p.total as f32 } else { 0.0 };
                        let (r, _) = ui.allocate_exact_size(vec2(220.0, 6.0), Sense::hover());
                        ui.painter().rect_filled(r, Rounding::same(3.0), BORDER);
                        if p.running {
                            let mut fill = r;
                            fill.set_width(r.width() * frac.max(0.02));
                            ui.painter().rect_filled(fill, Rounding::same(3.0), ACCENT);
                        }
                    });
                });
            });
    });
    let _ = ctx;
}

/// The queue: what's running, what's waiting (in order) and what's finished
fn queue_window(app: &mut App, ctx: &egui::Context) {
    if !app.queue_open {
        return;
    }
    let mut open = true;
    let p = app.shown_progress();
    let mut remove: Option<u64> = None;
    let mut moves: Option<(u64, i64)> = None;
    egui::Window::new("Queue").open(&mut open).default_size([640.0, 460.0]).collapsible(false).show(ctx, |ui| {
        muted(ui, "Jobs run one after another while you keep working. The queue is kept if you close the app.");
        ui.add_space(6.0);
        let row = |ui: &mut egui::Ui, title: &str, what: &str, state: &str, frac: f32, colour: Color32| -> egui::Response {
            egui::Frame::none().fill(FIELD).rounding(9.0).inner_margin(egui::Margin::symmetric(12.0, 8.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).size(14.0).strong());
                        ui.label(RichText::new(what).size(12.0).color(MUTED));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(state).size(12.0).color(SOFT));
                        let (r, _) = ui.allocate_exact_size(vec2(120.0, 6.0), Sense::hover());
                        ui.painter().rect_filled(r, Rounding::same(3.0), BORDER);
                        let mut fill = r;
                        fill.set_width(r.width() * frac.clamp(0.0, 1.0));
                        ui.painter().rect_filled(fill, Rounding::same(3.0), colour);
                    })
                    .response
                })
                .inner
            })
            .inner
        };
        egui::ScrollArea::vertical().max_height(340.0).auto_shrink([false, true]).show(ui, |ui| {
            if let Some(it) = app.queue.running.clone() {
                let frac = if p.total > 0 { p.done as f32 / p.total as f32 } else { 0.1 };
                let state = if p.total > 0 { format!("{} of {}", p.done, p.total) } else { "Running".into() };
                row(ui, &it.title, &it.what, &state, frac, ACCENT);
                ui.add_space(4.0);
            }
            let waiting = app.queue.waiting.clone();
            for (i, it) in waiting.iter().enumerate() {
                egui::Frame::none().fill(FIELD).rounding(9.0).inner_margin(egui::Margin::symmetric(12.0, 8.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&it.title).size(14.0).strong());
                            ui.label(RichText::new(&it.what).size(12.0).color(MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Remove").clicked() {
                                remove = Some(it.id);
                            }
                            if ui.add_enabled(i + 1 < waiting.len(), egui::Button::new("Later").small()).clicked() {
                                moves = Some((it.id, 1));
                            }
                            if ui.add_enabled(i > 0, egui::Button::new("Sooner").small()).clicked() {
                                moves = Some((it.id, -1));
                            }
                            ui.label(RichText::new(if app.queue.paused { "Paused" } else { "Waiting" }).size(12.0).color(MUTED));
                        });
                    });
                });
                ui.add_space(4.0);
            }
            for (it, last) in app.queue.done.clone() {
                row(ui, &it.title, &format!("{} – {}", it.what, last), "Done", 1.0, OK);
                ui.add_space(4.0);
            }
            if app.queue.running.is_none() && app.queue.waiting.is_empty() && app.queue.done.is_empty() {
                muted(ui, "Nothing in the queue. Right-click a series or a card and choose Add to queue.");
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let label = if app.queue.paused { "Carry on" } else { "Pause queue" };
            if small_button(ui, label).clicked() {
                app.queue.paused = !app.queue.paused;
                app.queue.save();
            }
            if small_button(ui, "Clear finished").clicked() {
                app.queue.done.clear();
            }
            if !app.queue.waiting.is_empty() && small_button(ui, "Remove all waiting").clicked() {
                app.queue.waiting.clear();
                app.queue.save();
            }
        });
    });
    if let Some(id) = remove {
        app.queue.remove(id);
    }
    if let Some((id, by)) = moves {
        app.queue.move_by(id, by);
    }
    app.queue_open = open;
}

fn log_window(app: &mut App, ctx: &egui::Context) {
    if !app.log_open {
        return;
    }
    let p = app.shown_progress();
    let mut open = true;
    egui::Window::new("Activity log").open(&mut open).default_size([620.0, 420.0]).collapsible(false).show(ctx, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            if p.log.is_empty() {
                muted(ui, "Nothing yet.");
            }
            for line in &p.log {
                ui.label(RichText::new(line).size(13.0).color(SOFT));
            }
        });
    });
    app.log_open = open;
}

fn series_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(key) = app.series_dialog.clone() else { return };
    let Some(series) = app.lib.find(&key).cloned() else {
        app.series_dialog = None;
        return;
    };
    let mut cfg = app.lib.config_for(&key);
    let mut open = true;
    let mut changed = false;
    let mut go_styles = false;
    egui::Window::new(format!("{} – style", series.title))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let default_name = pipeline::style(&app.settings.default_style).map(|s| s.name.clone()).unwrap_or_default();
            let current = match &cfg.style {
                None => format!("Default ({default_name})"),
                Some(s) => pipeline::style(s).map(|x| x.name.clone()).unwrap_or(s.clone()),
            };
            field(ui, "Card style for this series", |ui| {
                egui::ComboBox::from_id_salt("series_style").selected_text(current).width(300.0).show_ui(ui, |ui| {
                    if ui.selectable_label(cfg.style.is_none(), format!("Default ({default_name})")).clicked() {
                        cfg.style = None;
                        cfg.options = None;
                        changed = true;
                    }
                    for s in pipeline::styles().iter().filter(|s| !s.hidden) {
                        if ui.selectable_label(cfg.style.as_deref() == Some(&s.identifier), &s.name).clicked() {
                            cfg.style = Some(s.identifier.clone());
                            cfg.options = None;
                            changed = true;
                        }
                    }
                });
            });
            ui.add_space(4.0);
            if cfg.options.is_some() {
                muted(ui, "This series has its own style options.");
            }
            // one title size for the whole series
            let mut same = cfg.size_lock.is_some();
            if switch(ui, &mut same, "Same title size on every episode").on_hover_text("Every card in the series drawn with its title at one size, so a season matches").changed() {
                cfg.size_lock = if same { Some("match".into()) } else { None };
                changed = true;
            }
            if let Some(lock) = cfg.size_lock.clone() {
                ui.indent("size_lock", |ui| {
                    let is_match = lock == "match";
                    if ui.radio(is_match, "Match the episode that needs the smallest").clicked() && !is_match {
                        cfg.size_lock = Some("match".into());
                        changed = true;
                    }
                    if is_match {
                        // worked out in the background (the style may need measuring first)
                        let tag = format!("{}|{}", key, serde_json::to_string(&cfg).unwrap_or_default());
                        let fresh = app.size_probe.as_ref().map(|p| p.0 == key && p.1 == tag).unwrap_or(false);
                        if !fresh {
                            let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
                            let (s2, c2, k2, sl) = (app.settings.clone(), cfg.clone(), key.clone(), slot.clone());
                            let ctx2 = ui.ctx().clone();
                            std::thread::spawn(move || {
                                let (style, opts) = engine::style_and_options(&s2, &c2);
                                let mut opts = opts;
                                opts.values.insert("ftc_size_lock".into(), "match".into());
                                let r = engine::series_title_size(&s2, &style, &opts, &k2);
                                *sl.lock().unwrap() = Some(r);
                                ctx2.request_repaint();
                            });
                            app.size_probe = Some((key.clone(), tag, slot));
                        }
                        let got = app.size_probe.as_ref().and_then(|p| p.2.lock().ok().and_then(|g| g.clone()));
                        let line = match got {
                            None => "Working it out…".to_string(),
                            Some(Some((f, who))) if !who.is_empty() => format!("Set by {who} – {:.0}%", f * 100.0),
                            Some(Some(_)) => "Every title fits at full size".to_string(),
                            Some(None) => "Worked out when the cards are made".to_string(),
                        };
                        muted(ui, &line);
                    }
                    ui.horizontal(|ui| {
                        if ui.radio(!is_match, "A size I choose").clicked() && is_match {
                            cfg.size_lock = Some("90".into());
                            changed = true;
                        }
                        if !is_match {
                            let mut pct: f64 = lock.trim_end_matches('%').parse().unwrap_or(90.0);
                            if ui.add(egui::DragValue::new(&mut pct).range(40.0..=130.0).suffix("%").speed(1.0)).changed() {
                                cfg.size_lock = Some(format!("{:.0}", pct));
                                changed = true;
                            }
                        }
                    });
                    muted(ui, "A title that wouldn't fit at that size is still made smaller to stay on the card.");
                });
            }
            ui.add_space(4.0);
            let mut excluded = cfg.disabled;
            if switch(ui, &mut excluded, "Leave this series out of automatic runs").changed() || excluded != cfg.disabled {
                cfg.disabled = excluded;
                changed = true;
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if secondary(ui, "Change options in Card styles").clicked() {
                    go_styles = true;
                }
                if cfg.options.is_some() && small_button(ui, "Reset options").clicked() {
                    cfg.options = None;
                    changed = true;
                }
            });
            muted(ui, "Changing the style marks this series' cards as out of date – they're remade on the next run.");
        });
    if changed {
        let saved = cfg.clone();
        if let Ok(lib) = Library::update(|l| {
            l.config.insert(key.clone(), saved);
        }) {
            app.set_lib(lib);
        }
    }
    if go_styles {
        let (style, _) = engine::style_and_options(&app.settings, &cfg);
        app.style_sel = style;
        app.page = Page::Styles;
        open = false;
    }
    if !open {
        app.series_dialog = None;
    }
}
