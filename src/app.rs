// Borderless RS
// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License. See LICENSE for details.

//! Application state and behavior (no drawing code — see `ui.rs`).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::config::{Config, Game, Source};
use crate::window_manager::{self as wm, SavedState, WindowInfo};
use crate::{memory, steam};

/// How often open windows are re-checked.
pub const REFRESH_INTERVAL: Duration = Duration::from_millis(1500);
/// How often memory is trimmed while the app is in the background.
const TRIM_INTERVAL: Duration = Duration::from_secs(10);
/// Trim once shortly after startup, when loading is done.
const STARTUP_TRIM_DELAY: Duration = Duration::from_secs(3);

pub struct App {
    pub config: Config,
    /// Open windows, refreshed every `REFRESH_INTERVAL`.
    pub windows: Vec<WindowInfo>,
    /// Windows we made borderless, with their original state for "Restore".
    pub saved: HashMap<isize, SavedState>,
    /// Windows the user restored; auto mode leaves them alone.
    user_restored: HashSet<isize>,
    pub search: String,
    pub status: String,
    pub ram_mb: f64,
    last_refresh: Option<Instant>,
    started: Instant,
    last_trim: Option<Instant>,
    was_in_background: bool,
    /// Demo mode: sample data only, no real windows are touched.
    demo: bool,
}

impl App {
    #[cfg_attr(feature = "demo", allow(dead_code))]
    pub fn new() -> Self {
        let mut app = Self::with_config(Config::load());
        app.scan_steam();
        app
    }

    fn with_config(config: Config) -> Self {
        Self {
            config,
            windows: Vec::new(),
            saved: HashMap::new(),
            user_restored: HashSet::new(),
            search: String::new(),
            status: String::new(),
            ram_mb: 0.0,
            last_refresh: None,
            started: Instant::now(),
            last_trim: None,
            was_in_background: false,
            demo: false,
        }
    }

    /// Sample games and windows for screenshots (built with `--features demo`).
    #[cfg(feature = "demo")]
    pub fn demo() -> Self {
        let data = crate::demo::sample();
        let mut app = Self::with_config(data.config);
        app.demo = true;
        for window in &data.borderless {
            app.saved.insert(window.hwnd, SavedState::placeholder());
        }
        app.windows = data.windows;
        app.status = data.status;
        app
    }

    // ----- Game list -----

    pub fn scan_steam(&mut self) {
        let games = match steam::scan() {
            Ok(games) => games,
            Err(err) => {
                self.status = format!("Steam: {err}");
                return;
            }
        };

        let mut added = 0;
        for game in games {
            let path = game.dir.to_string_lossy().into_owned();
            if self.config.contains(&path) || self.config.is_ignored(&path) {
                continue;
            }
            self.config.games.push(Game {
                name: game.name,
                path,
                source: Source::Steam,
                auto: false,
            });
            added += 1;
        }
        self.config.sort();
        self.config.save();
        self.status = format!("Steam scanned: {added} new game(s) added.");
    }

    pub fn pick_exe(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("Select the game's EXE")
            .add_filter("Executable", &["exe"])
            .pick_file();
        if let Some(path) = picked {
            self.add_exe(&path.to_string_lossy());
        }
    }

    pub fn add_exe(&mut self, path: &str) {
        if self.config.contains(path) {
            self.status = "This EXE is already in the list.".into();
            return;
        }
        let game = Game::from_exe(path);
        self.status = format!("Added: {}", game.name);
        self.config.games.push(game);
        self.config.sort();
        self.config.save();
    }

    pub fn remove_game(&mut self, index: usize) {
        let game = self.config.games.remove(index);
        if game.source == Source::Steam {
            self.config.ignored.push(game.path);
        }
        self.config.save();
    }

    // ----- Windows -----

    /// The game's main window (the largest one, if it has several).
    pub fn window_of(&self, game: &Game) -> Option<&WindowInfo> {
        self.windows
            .iter()
            .filter(|w| game.owns(w))
            .max_by_key(|w| w.area)
    }

    pub fn make_borderless(&mut self, window: &WindowInfo) {
        match wm::make_borderless(window.hwnd) {
            Ok(saved) => {
                self.saved.entry(window.hwnd).or_insert(saved);
                self.user_restored.remove(&window.hwnd);
                self.status = format!("Made borderless: {}", window.title);
            }
            Err(err) => self.status = err,
        }
    }

    pub fn restore(&mut self, hwnd: isize) {
        if let Some(saved) = self.saved.remove(&hwnd) {
            wm::restore(hwnd, &saved);
            self.user_restored.insert(hwnd);
            self.status = "Window restored.".into();
        }
    }

    // ----- Background work -----

    /// Runs every frame, even while the window is minimized.
    pub fn update_background(&mut self, in_background: bool) {
        self.trim_memory_if_needed(in_background);

        let due = self
            .last_refresh
            .is_none_or(|t| t.elapsed() >= REFRESH_INTERVAL);
        if !due {
            return;
        }
        self.last_refresh = Some(Instant::now());
        self.ram_mb = memory::usage_mb();
        if self.demo {
            return;
        }

        self.windows = wm::list_windows();
        self.saved.retain(|hwnd, _| wm::is_alive(*hwnd));
        self.user_restored.retain(|hwnd| wm::is_alive(*hwnd));
        self.apply_auto_mode();
    }

    fn apply_auto_mode(&mut self) {
        let targets: Vec<WindowInfo> = self
            .config
            .games
            .iter()
            .filter(|g| g.auto)
            .filter_map(|g| self.window_of(g))
            .filter(|w| !self.user_restored.contains(&w.hwnd) && !wm::is_borderless(w.hwnd))
            .cloned()
            .collect();
        for window in targets {
            self.make_borderless(&window);
        }
    }

    /// While the app is minimized or another window (e.g. a game) has focus,
    /// hand unused memory back to Windows.
    fn trim_memory_if_needed(&mut self, in_background: bool) {
        let since_last = self.last_trim.map_or(Duration::MAX, |t| t.elapsed());
        let entered_background = in_background && !self.was_in_background;
        let startup = self.last_trim.is_none() && self.started.elapsed() >= STARTUP_TRIM_DELAY;

        if entered_background || (in_background && since_last >= TRIM_INTERVAL) || startup {
            memory::trim();
            self.last_trim = Some(Instant::now());
        }
        self.was_in_background = in_background;
    }
}
