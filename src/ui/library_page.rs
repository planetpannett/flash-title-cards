//! Library: your Plex shows down the side, the selected show's episodes as cards.
use super::theme::*;
use super::{App, Page};
use crate::engine::{self, Scope, Status, What};
use crate::library::{Episode, Library, Series};
use crate::pipeline;
use egui::{pos2, vec2, Align2, Color32, FontId, RichText, Rounding, Sense, Stroke};
use std::path::PathBuf;

fn counts(app: &App, s: &Series) -> (usize, usize) {
    let total = s.episodes.len();
    let done = s
        .episodes
        .iter()
        .filter(|e| matches!(engine::status(&app.settings, &app.lib, s, e), Status::Created | Status::Uploaded))
        .count();
    (done, total)
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    series_list(app, ctx);
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 24.0, right: 24.0, top: 20.0, bottom: 16.0 }))
        .show(ctx, |ui| main(app, ctx, ui));
    series_dialog(app, ctx);
    log_window(app, ctx);
}

fn series_list(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::left("series")
        .exact_width(310.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(BG).inner_margin(16.0).stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45))))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("TV Shows").font(bold(16.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    muted(ui, &format!("{} series", app.lib.series.len()));
                });
            });
            field(ui, "Search library", |ui| text_field(ui, &mut app.search, "Filter series…", false, ui.available_width()));
            ui.add_space(4.0);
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
            let rows: Vec<(String, String, String, (usize, usize), bool)> = app
                .lib
                .series
                .iter()
                .filter(|s| q.is_empty() || s.title.to_lowercase().contains(&q))
                .map(|s| {
                    let seasons = s.seasons().iter().filter(|n| **n > 0).count();
                    let meta = format!(
                        "{} season{} · {} episodes",
                        seasons,
                        if seasons == 1 { "" } else { "s" },
                        s.episodes.len()
                    );
                    (s.key.clone(), s.title.clone(), meta, counts(app, s), app.lib.config_for(&s.key).disabled)
                })
                .collect();
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (key, title, meta, (done, total), disabled) in rows {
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
                }
            });
        });
}

fn status_pill(ui: &mut egui::Ui, st: Status) {
    let (text, bg, fg) = match st {
        Status::Uploaded => ("Uploaded", OK_BG, OK),
        Status::Created => ("Created", INFO_BG, INFO),
        Status::Outdated => ("Out of date", WARN_BG, WARN),
        Status::Missing => ("Missing", WARN_BG, WARN),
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
    let cfg = app.lib.config_for(&series.key);
    let (style_id, _) = engine::style_and_options(&app.settings, &cfg);
    let style_name = pipeline::style(&style_id).map(|s| s.name.clone()).unwrap_or(style_id.clone());
    let missing = series
        .episodes
        .iter()
        .filter(|e| matches!(engine::status(&app.settings, &app.lib, &series, e), Status::Missing | Status::Outdated))
        .count();
    let unuploaded = series.episodes.iter().filter(|e| engine::status(&app.settings, &app.lib, &series, e) == Status::Created).count();

    // header: buttons on the right, the title takes what's left (and is cut short if needed)
    let busy = app.busy();
    ui.horizontal(|ui| {
        let buttons_w = 640.0_f32.min(ui.available_width() * 0.62);
        let title_w = (ui.available_width() - buttons_w - 16.0).max(120.0);
        ui.allocate_ui_with_layout(vec2(title_w, 52.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(title_w);
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add(egui::Label::new(RichText::new(series.full_name()).font(bold(24.0))).truncate())
                .on_hover_text(series.full_name());
            let src = if app.settings.source_priority == "tmdb" { "TMDB still" } else { "Plex episode frame" };
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "Style: {style_name}{} · Source: {src}",
                        if cfg.style.is_none() { " (default)" } else { "" }
                    ))
                    .color(MUTED),
                )
                .truncate(),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(!busy && missing > 0, |ui| {
                if primary(ui, &format!("Create missing cards ({missing})")).clicked() {
                    let key = series.key.clone();
                    app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Series(key), What::Missing, p, c));
                }
            });
            ui.add_enabled_ui(!busy && unuploaded > 0 && app.settings.plex_ready(), |ui| {
                if secondary(ui, "Upload all to Plex").clicked() {
                    let key = series.key.clone();
                    app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Series(key), What::Upload, p, c));
                }
            });
            if secondary(ui, "Series style").clicked() {
                app.series_dialog = Some(series.key.clone());
            }
            ui.add_enabled_ui(!busy, |ui| {
                if secondary(ui, "Refresh").on_hover_text("Refresh from Plex").clicked() {
                    app.refresh(ctx);
                }
            });
        });
    });
    ui.add_space(10.0);

    // season chips
    let seasons = series.seasons();
    if app.season.map(|s| !seasons.contains(&s)).unwrap_or(true) {
        app.season = seasons.iter().copied().find(|s| *s > 0).or(seasons.first().copied());
    }
    ui.horizontal_wrapped(|ui| {
        for s in &seasons {
            let label = if *s == 0 { "Specials".to_string() } else { format!("Season {s}") };
            if chip(ui, &label, app.season == Some(*s)).clicked() {
                app.season = Some(*s);
            }
        }
    });
    ui.add_space(10.0);

    let season = app.season.unwrap_or(1);
    let eps: Vec<Episode> = series.episodes.iter().filter(|e| e.season == season).cloned().collect();
    let activity_h = 64.0;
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
    activity(app, ctx, ui);
}

fn episode_card(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui, series: &Series, ep: &Episode, w: f32) {
    let st = engine::status(&app.settings, &app.lib, series, ep);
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
    let stroke = if resp.hovered() { Stroke::new(1.5_f32, ACCENT) } else { Stroke::new(1.0_f32, Color32::from_rgb(35, 39, 45)) };
    ui.painter().rect_stroke(rect, Rounding::same(10.0), stroke);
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
    resp.on_hover_text("Right-click for options, double-click to open the card").context_menu(|ui| {
        ui.set_min_width(200.0);
        if ui.add_enabled(!busy, egui::Button::new("Make this card again")).clicked() {
            let (k, e) = (key.clone(), ep_key.clone());
            app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Episodes(k, vec![e]), What::Remake, p, c));
            ui.close_menu();
        }
        if ui
            .add_enabled(!busy && file.is_some() && app.settings.plex_ready(), egui::Button::new("Upload to Plex"))
            .clicked()
        {
            let e = ep_key.clone();
            app.start(ctx, move |s, p, _c| {
                let line = match engine::upload_episode(s, &e) {
                    Ok(()) => "Uploaded 1 card".to_string(),
                    Err(err) => format!("Upload failed: {err}"),
                };
                if let Ok(mut g) = p.lock() {
                    g.log.push_front(line);
                    g.generation += 1;
                }
            });
            ui.close_menu();
        }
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
        if ui.add_enabled(!busy, egui::Button::new(format!("Make every card in Season {}", ep.season))).clicked() {
            let (k, s_no) = (key.clone(), ep.season);
            app.start(ctx, move |s, p, c| engine::run_batch(s, Scope::Season(k, s_no), What::Remake, p, c));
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
                    for s in pipeline::styles() {
                        if ui.selectable_label(cfg.style.as_deref() == Some(&s.identifier), &s.name).clicked() {
                            cfg.style = Some(s.identifier.clone());
                            cfg.options = app.style_opts.get(&s.identifier).cloned();
                            changed = true;
                        }
                    }
                });
            });
            ui.add_space(4.0);
            if cfg.options.is_some() {
                muted(ui, "This series has its own style options.");
            }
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
            app.lib = lib;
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
