// Borderless RS
// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License. See LICENSE for details.

//! Drawing the user interface.

use eframe::egui::{self, Align, Color32, Layout, RichText};

use crate::app::{App, REFRESH_INTERVAL};
use crate::config::Source;
use crate::window_manager::WindowInfo;
use crate::{APP_NAME, AUTHOR_NAME, AUTHOR_URL};

const RUNNING: Color32 = Color32::LIGHT_GREEN;
const STOPPED: Color32 = Color32::DARK_GRAY;

/// Something the user clicked, applied after drawing so the list is not changed mid-loop.
enum Action {
    MakeBorderless(WindowInfo),
    Restore(isize),
    Remove(usize),
}

impl eframe::App for App {
    /// Runs before every frame and also while the window is minimized.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let in_background = ctx.input(|i| {
            let viewport = i.viewport();
            viewport.minimized == Some(true) || viewport.focused == Some(false)
        });
        self.update_background(in_background);
        ctx.request_repaint_after(REFRESH_INTERVAL);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_dropped_files(ui.ctx());

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status_bar").show(ui, |ui| self.status_bar(ui));

        let mut actions = Vec::new();
        egui::CentralPanel::default().show(ui, |ui| self.game_list(ui, &mut actions));

        for action in actions {
            match action {
                Action::MakeBorderless(window) => self.make_borderless(&window),
                Action::Restore(hwnd) => self.restore(hwnd),
                Action::Remove(index) => self.remove_game(index),
            }
        }
    }
}

impl App {
    /// Adds any .exe files dropped onto the window.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_string_lossy().into_owned())
                .filter(|p| p.to_lowercase().ends_with(".exe"))
                .collect()
        });
        for path in dropped {
            self.add_exe(&path);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.heading(APP_NAME);
            ui.add_space(12.0);
            if ui.button("Scan Steam").clicked() {
                self.scan_steam();
            }
            if ui.button("Add EXE").clicked() {
                self.pick_exe();
            }
            ui.add_space(12.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search games...")
                    .desired_width(180.0),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.hyperlink_to(
                    RichText::new(format!("by {AUTHOR_NAME}")).small(),
                    AUTHOR_URL,
                );
            });
        });
        ui.add_space(6.0);
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let status = if self.status.is_empty() {
                "Ready. You can also drag and drop an .exe onto this window."
            } else {
                &self.status
            };
            ui.label(status);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("RAM Usage: {:.1} MB", self.ram_mb)).color(RUNNING))
                    .on_hover_text("Memory used by this app");
            });
        });
        ui.add_space(2.0);
    }

    fn game_list(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let windows: Vec<Option<WindowInfo>> = self
            .config
            .games
            .iter()
            .map(|g| self.window_of(g).cloned())
            .collect();
        let running = windows.iter().flatten().count();

        ui.horizontal(|ui| {
            ui.strong(format!("My Games ({})", self.config.games.len()));
            if running > 0 {
                ui.label(RichText::new(format!("{running} running")).color(RUNNING));
            }
        });
        ui.separator();

        if self.config.games.is_empty() {
            ui.add_space(20.0);
            ui.label("No games yet. Use \"Scan Steam\" or \"Add EXE\" to get started.");
            return;
        }

        let search = self.search.to_lowercase();

        // Borderless games first, then running ones, then the rest (each group by name).
        let rank = |index: usize| match windows[index].as_ref() {
            Some(w) if self.saved.contains_key(&w.hwnd) => 0,
            Some(_) => 1,
            None => 2,
        };
        let mut order: Vec<usize> = (0..self.config.games.len()).collect();
        order.sort_by_key(|&i| rank(i)); // stable: keeps name order inside each group

        egui::ScrollArea::vertical()
            .id_salt("games")
            .show(ui, |ui| {
                for index in order {
                    let game = &self.config.games[index];
                    if !search.is_empty() && !game.name.to_lowercase().contains(&search) {
                        continue;
                    }
                    let window = windows[index].as_ref();
                    let is_borderless = window.is_some_and(|w| self.saved.contains_key(&w.hwnd));

                    ui.group(|ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            status_dot(ui, window.is_some());
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&game.name).strong());
                                let tag = match game.source {
                                    Source::Steam => "Steam",
                                    Source::Manual => "EXE",
                                };
                                ui.small(format!("{tag} · {}", game.path));
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button("Remove")
                                    .on_hover_text("Remove from list")
                                    .clicked()
                                {
                                    actions.push(Action::Remove(index));
                                }
                                match window {
                                    Some(w) if is_borderless => {
                                        let restore = egui::Button::new(
                                            RichText::new("Restore").color(Color32::BLACK),
                                        )
                                        .fill(RUNNING);
                                        if ui
                                            .add(restore)
                                            .on_hover_text("Borderless is on")
                                            .clicked()
                                        {
                                            actions.push(Action::Restore(w.hwnd));
                                        }
                                    }
                                    Some(w) => {
                                        if ui.button("Make Borderless").clicked() {
                                            actions.push(Action::MakeBorderless(w.clone()));
                                        }
                                    }
                                    None => {
                                        ui.add_enabled(false, egui::Button::new("Make Borderless"))
                                            .on_disabled_hover_text("Start the game first");
                                    }
                                }
                            });
                        });
                    });
                }
            });
    }
}

/// Small green (running) or gray (not running) circle.
fn status_dot(ui: &mut egui::Ui, running: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    let color = if running { RUNNING } else { STOPPED };
    ui.painter().circle_filled(rect.center(), 5.0, color);
}
