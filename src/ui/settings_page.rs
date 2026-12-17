//! Settings: Plex, Sonarr, artwork, cards, automation and the image engine.
use super::theme::*;
use super::App;
use crate::clients::plex::Plex;
use crate::clients::sonarr::Sonarr;
use crate::clients::tmdb::Tmdb;
use crate::pipeline;
use egui::{vec2, RichText};

pub fn show(app: &mut App, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(egui::Color32::from_rgb(18, 20, 23)).inner_margin(egui::Margin::symmetric(28.0, 20.0)))
        .show(ctx, |ui| {
            let dirty = app.draft != app.settings;
            ui.horizontal(|ui| {
                heading(ui, "Settings");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(dirty, |ui| {
                        if primary(ui, "Save").clicked() {
                            save(app);
                        }
                    });
                    if dirty {
                        if small_button(ui, "Undo changes").clicked() {
                            app.draft = app.settings.clone();
                        }
                        muted(ui, "Unsaved changes");
                    }
                });
            });
            ui.add_space(12.0);
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                let wide = ui.available_width() > 900.0;
                if wide {
                    ui.columns(2, |cols| {
                        plex(app, ctx, &mut cols[0]);
                        cols[0].add_space(16.0);
                        artwork(app, ctx, &mut cols[0]);
                        cols[0].add_space(16.0);
                        automation(app, &mut cols[0]);
                        sonarr(app, ctx, &mut cols[1]);
                        cols[1].add_space(16.0);
                        cards(app, &mut cols[1]);
                        cols[1].add_space(16.0);
                        text_section(app, &mut cols[1]);
                        cols[1].add_space(16.0);
                        engine_section(app, &mut cols[1]);
                    });
                } else {
                    plex(app, ctx, ui);
                    ui.add_space(16.0);
                    sonarr(app, ctx, ui);
                    ui.add_space(16.0);
                    artwork(app, ctx, ui);
                    ui.add_space(16.0);
                    cards(app, ui);
                    ui.add_space(16.0);
                    text_section(app, ui);
                    ui.add_space(16.0);
                    automation(app, ui);
                    ui.add_space(16.0);
                    engine_section(app, ui);
                }
            });
        });
}

fn save(app: &mut App) {
    let engine_changed = app.draft.use_own_imagemagick != app.settings.use_own_imagemagick
        || app.draft.own_imagemagick != app.settings.own_imagemagick;
    match app.draft.save() {
        Ok(()) => {
            app.settings = app.draft.clone();
            crate::cutout::rt::set_gpu(app.settings.cutout_on_gpu);
            app.sync_background();
            if engine_changed {
                app.read_magick_version();
            }
            app.toast("Settings saved", true);
        }
        Err(e) => app.toast(e, false),
    }
}

fn badge(ui: &mut egui::Ui, result: Option<&(bool, String)>) {
    match result {
        Some((true, msg)) => pill(ui, msg, OK_BG, OK),
        Some((false, msg)) => {
            ui.label(RichText::new(msg).size(12.5).color(BAD));
        }
        None => {}
    }
}

fn test_result(app: &App, which: &'static str) -> Option<(bool, String)> {
    app.tests.lock().unwrap().get(which).cloned()
}

fn run_test(app: &App, ctx: &egui::Context, which: &'static str, f: impl FnOnce() -> Result<String, String> + Send + 'static) {
    let tests = app.tests.clone();
    tests.lock().unwrap().insert(which, (true, "Testing…".into()));
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = f();
        tests.lock().unwrap().insert(which, match r {
            Ok(m) => (true, m),
            Err(e) => (false, e),
        });
        ctx.request_repaint();
    });
}

fn plex(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section_title(ui, "Plex");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| badge(ui, test_result(app, "plex").as_ref()));
        });
        let w = ui.available_width();
        field(ui, "Server address", |ui| text_field(ui, &mut app.draft.plex_url, "http://192.168.1.50:32400", false, w));
        field(ui, "Plex token", |ui| text_field(ui, &mut app.draft.plex_token, "Your X-Plex-Token", true, w));
        ui.label(RichText::new("Libraries to use (none ticked = every TV library)").size(12.0).color(MUTED));
        // libraries found by the test (plus any saved)
        let mut names: Vec<String> = app.plex_sections.clone();
        for l in &app.draft.libraries {
            if !names.contains(l) {
                names.push(l.clone());
            }
        }
        if names.is_empty() {
            muted(ui, "Press Test connection to list your TV libraries.");
        }
        ui.horizontal_wrapped(|ui| {
            for n in names {
                let mut on = app.draft.libraries.contains(&n);
                if check(ui, &mut on, &n).changed() {
                    if on {
                        app.draft.libraries.push(n.clone());
                    } else {
                        app.draft.libraries.retain(|x| x != &n);
                    }
                }
            }
        });
        if small_button(ui, "Test connection").clicked() {
            let (url, token) = (app.draft.plex_url.clone(), app.draft.plex_token.clone());
            let sections = std::sync::Arc::new(std::sync::Mutex::new(None));
            let s2 = sections.clone();
            run_test(app, ctx, "plex", move || {
                let p = Plex::new(&url, &token);
                let name = p.test()?;
                let secs = p.tv_sections()?;
                *s2.lock().unwrap() = Some(secs.iter().map(|s| s.title.clone()).collect::<Vec<_>>());
                Ok(format!("Connected to {name}"))
            });
            app.pending_sections = Some(sections);
        }
        if let Some(p) = &app.pending_sections {
            if let Some(list) = p.lock().unwrap().take() {
                app.plex_sections = list;
            }
        }
        muted(ui, "Find your token: open any episode in Plex Web, choose Get Info, then View XML – it's the X-Plex-Token in the address.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Send cards to Plex as").size(13.5).color(TEXT));
            let mut jpeg = app.draft.plex_always_jpeg;
            choice_pair(ui, &mut jpeg, "As saved", "Always JPEG");
            app.draft.plex_always_jpeg = jpeg;
        })
        .response
        .on_hover_text("Your cards folder keeps whichever format you chose; this is only what's sent to Plex. Big PNG cards are always sent as JPEG.");
        switch(ui, &mut app.draft.plex_retry_jpeg, "If Plex refuses a card, try again as a smaller JPEG");
    });
}

/// Two choices side by side (false = the first, true = the second)
pub(super) fn choice_pair(ui: &mut egui::Ui, value: &mut bool, a: &str, b: &str) {
    for (on, label) in [(false, a), (true, b)] {
        let picked = *value == on;
        let btn = egui::Button::new(RichText::new(label).size(12.5).color(if picked { ON_ACCENT } else { TEXT })).fill(if picked { ACCENT } else { RAISED }).rounding(7.0).min_size(vec2(0.0, 26.0));
        if ui.add(btn).clicked() {
            *value = on;
        }
    }
}

fn sonarr(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section_title(ui, "Sonarr (optional)");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| badge(ui, test_result(app, "sonarr").as_ref()));
        });
        let w = ui.available_width();
        field(ui, "Server address", |ui| text_field(ui, &mut app.draft.sonarr_url, "http://192.168.1.50:8989", false, w));
        field(ui, "API key", |ui| text_field(ui, &mut app.draft.sonarr_key, "Settings › General › API Key", true, w));
        switch(ui, &mut app.draft.sonarr_monitored_only, "Only series Sonarr is monitoring");
        if small_button(ui, "Test connection").clicked() {
            let (url, key) = (app.draft.sonarr_url.clone(), app.draft.sonarr_key.clone());
            run_test(app, ctx, "sonarr", move || {
                let n = Sonarr::new(&url, &key).series()?.len();
                Ok(format!("Connected – {n} series"))
            });
        }
    });
}

fn artwork(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section_title(ui, "Episode pictures");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| badge(ui, test_result(app, "tmdb").as_ref()));
        });
        let w = ui.available_width();
        field(ui, "TMDB API key (optional, for episodes Plex has no picture for)", |ui| {
            text_field(ui, &mut app.draft.tmdb_key, "themoviedb.org › Settings › API", true, w)
        });
        field(ui, "Where to get pictures first", |ui| {
            egui::ComboBox::from_id_salt("source").width(w).selected_text(if app.draft.source_priority == "tmdb" {
                "TMDB still, then Plex episode frame"
            } else {
                "Plex episode frame, then TMDB still"
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.draft.source_priority, "plex".into(), "Plex episode frame, then TMDB still");
                ui.selectable_value(&mut app.draft.source_priority, "tmdb".into(), "TMDB still, then Plex episode frame");
            });
        });
        field(ui, "When a card is made again", |ui| {
            ui.vertical(|ui| {
                ui.radio_value(&mut app.draft.fresh_pictures, false, "Use the picture it already has");
                ui.radio_value(&mut app.draft.fresh_pictures, true, "Get a fresh picture from online each time");
                ui.label(
                    RichText::new("The first is quicker and keeps cards the same. A fresh picture is asked for again from Plex or TMDB (whichever is first above), so you get any newer artwork; if none can be had, the old one is used.")
                        .size(12.0)
                        .color(MUTED),
                );
            })
            .response
        });
        ui.horizontal(|ui| {
            if !app.draft.tmdb_key.trim().is_empty() && small_button(ui, "Test TMDB key").clicked() {
                let key = app.draft.tmdb_key.clone();
                run_test(app, ctx, "tmdb", move || Tmdb::new(&key).test().map(|_| "Key works".to_string()));
            }
            if small_button(ui, "Open pictures folder").clicked() {
                crate::win::open(&crate::paths::sources_dir().display().to_string());
            }
        });
        muted(ui, "Pictures are downloaded once and kept, so remade cards still use the original frame.");
    });
}

fn cards(app: &mut App, ui: &mut egui::Ui) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_title(ui, "Cards");
        let w = ui.available_width();
        field(ui, "Save cards to", |ui| {
            ui.horizontal(|ui| {
                text_field(ui, &mut app.draft.output_dir, "Folder", false, w - 100.0);
                if small_button(ui, "Browse…").clicked() {
                    if let Some(d) = rfd::FileDialog::new().pick_folder() {
                        app.draft.output_dir = d.display().to_string();
                    }
                }
            });
        });
        let half = (w - 12.0) / 2.0;
        ui.horizontal(|ui| {
            field(ui, "Default style", |ui| {
                let name = pipeline::style(&app.draft.default_style).map(|s| s.name.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("defstyle").width(half - 10.0).selected_text(name).show_ui(ui, |ui| {
                    for s in pipeline::styles().iter().filter(|s| !s.hidden) {
                        if ui.selectable_label(app.draft.default_style == s.identifier, &s.name).clicked()
                            && app.draft.default_style != s.identifier
                        {
                            let o = app.draft.style_options.get(&s.identifier).cloned().unwrap_or_default();
                            app.draft.default_style = s.identifier.clone();
                            app.draft.default_options = o;
                        }
                    }
                });
            });
            field(ui, "Card size", |ui| {
                egui::ComboBox::from_id_salt("size").width(half - 10.0).selected_text(app.draft.card_size.replace('x', " × ")).show_ui(
                    ui,
                    |ui| {
                        for s in ["1920x1080", "3200x1800", "1280x720"] {
                            ui.selectable_value(&mut app.draft.card_size, s.to_string(), s.replace('x', " × "));
                        }
                    },
                );
            });
        });
        ui.horizontal(|ui| {
            field(ui, "File format", |ui| {
                egui::ComboBox::from_id_salt("fmt").width(half - 10.0).selected_text(app.draft.card_format.to_uppercase()).show_ui(
                    ui,
                    |ui| {
                        for f in ["jpg", "png", "webp"] {
                            ui.selectable_value(&mut app.draft.card_format, f.to_string(), f.to_uppercase());
                        }
                    },
                );
            });
            field(ui, "Episodes not watched yet", |ui| {
                let label = |s: &str| match s {
                    "blur" => "Blur (spoiler-free)",
                    "grayscale" => "Greyscale",
                    _ => "Show normally",
                };
                egui::ComboBox::from_id_salt("unwatched").width(half - 10.0).selected_text(label(&app.draft.unwatched_style)).show_ui(
                    ui,
                    |ui| {
                        for s in ["normal", "blur", "grayscale"] {
                            ui.selectable_value(&mut app.draft.unwatched_style, s.to_string(), label(s));
                        }
                    },
                );
            });
        });
        if small_button(ui, "Open cards folder").clicked() {
            let _ = std::fs::create_dir_all(&app.draft.output_dir);
            crate::win::open(&app.draft.output_dir);
        }
        ui.add_space(6.0);
        switch(ui, &mut app.draft.keep_old_cards, "Keep the previous card when remaking")
            .on_hover_text("The card from before a remake is kept, so a card's right-click menu can Put the old card back");
        let kept = app.lib.old_cards.len();
        ui.horizontal(|ui| {
            let id = egui::Id::new("clear_old_cards_sure");
            let sure = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
            let label = if sure { format!("Click again to delete {kept} old card{}", if kept == 1 { "" } else { "s" }) } else { "Clear old cards…".to_string() };
            if ui.add_enabled(kept > 0, egui::Button::new(RichText::new(label).size(13.0).color(if sure { BAD } else { TEXT })).fill(RAISED).rounding(7.0)).clicked() {
                if sure {
                    let n = crate::engine::clear_old_cards();
                    app.lib = crate::library::Library::load();
                    app.toast(format!("Deleted {n} old card{}", if n == 1 { "" } else { "s" }), true);
                    ui.ctx().data_mut(|d| d.insert_temp(id, false));
                } else {
                    ui.ctx().data_mut(|d| d.insert_temp(id, true));
                }
            }
            muted(ui, &format!("{kept} kept (one a card, in the app's own data folder)"));
        });
    });
}

fn text_section(app: &mut App, ui: &mut egui::Ui) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_title(ui, "Text");
        switch(ui, &mut app.draft.fit_text, "Fit titles to the card")
            .on_hover_text("A line too wide drops its last words onto the next line, then gets smaller only if it's still too big – it never goes off the card. Short titles grow a little.");
        if app.draft.fit_text {
            field(ui, "Text area – the most of the card's width a title takes", |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(120.0);
                ui.add(egui::Slider::new(&mut app.draft.text_area, 30.0..=40.0).step_by(1.0).suffix("%").max_decimals(0));
            });
            switch(ui, &mut app.draft.long_words_past_area, "Long words may go past the text area")
                .on_hover_text("A word wider than the text area runs past it, up to the card's edge, instead of the whole title getting smaller. A box width set in the style editor is always kept to.");
        }
        ui.add_space(4.0);
        switch(ui, &mut app.draft.auto_spot, "Put the title in a clear spot")
            .on_hover_text("Each card looks at its own picture and puts the writing where there's least detail. A card you've moved, or redone on another side, keeps its place. Styles can switch this on or off for themselves.");
        if app.draft.auto_spot {
            if let Some(v) = super::position::place_picker(ui, &app.draft.auto_spot_places.clone(), "settings_places") {
                app.draft.auto_spot_places = v;
            }
            switch(ui, &mut app.draft.auto_spot_fade, "Fade follows the title");
        }
    });
}

fn automation(app: &mut App, ui: &mut egui::Ui) {
    let mut check_now = false;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_title(ui, "Automation");
        switch(ui, &mut app.draft.make_new_cards, "Create new cards for newly detected episodes");
        ui.horizontal(|ui| {
            ui.add_space(46.0);
            muted(ui, "Only for shows that already have title cards made with a card style");
        });
        ui.horizontal(|ui| {
            switch(ui, &mut app.draft.hourly_check, "Check for new episodes every");
            let mut text = if app.draft.check_every == 0 { String::new() } else { app.draft.check_every.to_string() };
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(44.0).margin(vec2(8.0, 5.0)));
            if r.changed() {
                let digits: String = text.chars().filter(|c| c.is_ascii_digit()).take(4).collect();
                app.draft.check_every = digits.parse().unwrap_or(0);
            }
            if r.lost_focus() && app.draft.check_every == 0 {
                app.draft.check_every = 1;
            }
            let unit = if app.draft.check_unit == "mins" { "mins" } else { "hours" };
            egui::ComboBox::from_id_salt("check_unit").width(78.0).selected_text(unit).show_ui(ui, |ui| {
                ui.selectable_value(&mut app.draft.check_unit, "mins".to_string(), "mins");
                ui.selectable_value(&mut app.draft.check_unit, "hours".to_string(), "hours");
            });
            let busy = app.busy();
            if ui.add_enabled(!busy && app.settings.plex_ready(), egui::Button::new("Check now")).on_hover_text("Check Plex for new episodes now").clicked() {
                check_now = true;
            }
        });
        if app.draft.check_unit == "mins" && app.draft.check_every > 0 && app.draft.check_every < 5 {
            ui.horizontal(|ui| {
                ui.add_space(46.0);
                muted(ui, "Checks are at least 5 minutes apart.");
            });
        }
        switch(ui, &mut app.draft.upload_straight_away, "Upload to Plex once created automatically");
        switch(ui, &mut app.draft.wait_for_title, "Wait for real title")
            .on_hover_text("Episodes Plex calls TBA, TBD or \"Episode 4\" get no card until the real title comes – then it's made (or remade) on the next check");
        switch(ui, &mut app.draft.start_with_windows, "Start in system tray upon login");
        muted(ui, "Checks happen in the system tray, even with this window closed.");
    });
    if check_now {
        let ctx = ui.ctx().clone();
        app.start(&ctx, |s, p, c| crate::engine::scheduled_run(s, p, c, true));
    }
}

fn engine_section(app: &mut App, ui: &mut egui::Ui) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let version = app.magick_version.lock().unwrap().clone();
        ui.horizontal(|ui| {
            section_title(ui, "Image engine");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match &version {
                Some(v) if v != "not found" => pill(ui, "Ready", OK_BG, OK),
                Some(_) => pill(ui, "Not found", WARN_BG, WARN),
                None => pill(ui, "Checking…", INFO_BG, INFO),
            });
        });
        ui.label(
            RichText::new("Cards are drawn with the ImageMagick copy bundled with the app, so they come out the same as TitleCardMaker's.")
                .color(SOFT),
        );
        if let Some(v) = &version {
            muted(ui, &format!("ImageMagick {v}"));
        }
        switch(ui, &mut app.draft.use_own_imagemagick, "Use my own installed ImageMagick instead");
        if app.draft.use_own_imagemagick {
            let w = ui.available_width();
            field(ui, "convert.exe (ImageMagick 6) or magick.exe", |ui| {
                ui.horizontal(|ui| {
                    text_field(ui, &mut app.draft.own_imagemagick, "C:\\Program Files\\ImageMagick-6\\convert.exe", false, w - 100.0);
                    if small_button(ui, "Browse…").clicked() {
                        if let Some(f) = rfd::FileDialog::new().add_filter("ImageMagick", &["exe"]).pick_file() {
                            app.draft.own_imagemagick = f.display().to_string();
                        }
                    }
                });
            });
        }
        field(ui, "Cards made at the same time", |ui| {
            egui::ComboBox::from_id_salt("par").width(120.0).selected_text(app.draft.parallel_cards.to_string()).show_ui(ui, |ui| {
                for n in [1usize, 2, 4, 6, 8] {
                    ui.selectable_value(&mut app.draft.parallel_cards, n, n.to_string());
                }
            });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Cut-outs run on").size(13.5).color(TEXT));
            let mut cpu = !app.draft.cutout_on_gpu;
            choice_pair(ui, &mut cpu, "Graphics card", "Processor");
            app.draft.cutout_on_gpu = !cpu;
        })
        .response
        .on_hover_text("Only Sticker Cut's character cut-outs; cards are drawn by ImageMagick either way");
        let (last, note) = crate::cutout::rt::status();
        let line = match (last, &note) {
            (Some((crate::cutout::Device::Gpu, t)), _) => format!("Last cut-out: {:.1} s on the graphics card", t),
            (Some((crate::cutout::Device::Cpu, t)), Some(n)) if app.draft.cutout_on_gpu => format!("The graphics card couldn't be used ({n}) – {:.1} s on the processor", t),
            (Some((crate::cutout::Device::Cpu, t)), _) => format!("Last cut-out: {:.1} s on the processor", t),
            (Some((crate::cutout::Device::Tract, t)), _) => format!("Last cut-out: {:.1} s on the processor (ONNX Runtime not found next to the app)", t),
            (None, _) => "Shows here after the first cut-out".to_string(),
        };
        muted(ui, &line);
        switch(ui, &mut app.draft.check_updates_on_launch, "Check GitHub for updates when the app opens");
    });
}
