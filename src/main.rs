//! Flash Title Cards – makes Plex episode title cards in all 34 TitleCardMaker styles.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ftc::{background, paths, ui, win};

const UI_MUTEX: &str = "Local\\FlashTitleCards.UI";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    win::set_app_id();
    if args.iter().any(|a| a == "--background") {
        background::run();
        return;
    }
    // One window at a time: bring the open one to the front instead.
    if win::already_running(UI_MUTEX) {
        win::focus_window(paths::APP_NAME);
        return;
    }
    ui::run();
}
