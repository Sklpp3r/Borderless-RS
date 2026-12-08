// Borderless RS
// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License. See LICENSE for details.

//! Borderless RS — make windowed games borderless fullscreen with one click.

#![windows_subsystem = "windows"]

#[cfg(not(windows))]
compile_error!("Borderless RS only supports Windows.");

mod app;
mod config;
#[cfg(feature = "demo")]
mod demo;
mod memory;
mod steam;
mod ui;
mod window_manager;

use eframe::egui;

pub const APP_NAME: &str = "Borderless RS";
pub const AUTHOR_NAME: &str = "Sklpp3r";
pub const AUTHOR_URL: &str = "https://github.com/Sklpp3r";

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([960.0, 600.0])
            .with_min_inner_size([640.0, 400.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_fonts(minimal_fonts());
            #[cfg(feature = "demo")]
            let app = app::App::demo();
            #[cfg(not(feature = "demo"))]
            let app = app::App::new();
            Ok(Box::new(app))
        }),
    )
}

/// Keep only the fonts the UI actually uses, so unused font data is not loaded into memory.
fn minimal_fonts() -> egui::FontDefinitions {
    const KEEP: [&str; 2] = ["Ubuntu-Light", "egui-icons"];

    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .retain(|name, _| KEEP.contains(&name.as_str()));
    for family in fonts.families.values_mut() {
        family.retain(|name| KEEP.contains(&name.as_str()));
        if !family.iter().any(|name| name == KEEP[0]) {
            family.insert(0, KEEP[0].to_owned());
        }
    }
    fonts
}
