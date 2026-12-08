// Borderless RS
// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License. See LICENSE for details.

//! Made-up games used for README screenshots (`cargo build --release --features demo`).

use crate::config::{Config, Game, Source};
use crate::window_manager::WindowInfo;

pub struct DemoData {
    pub config: Config,
    /// Pretend these games are running.
    pub windows: Vec<WindowInfo>,
    /// Pretend these windows were already made borderless.
    pub borderless: Vec<WindowInfo>,
    pub status: String,
}

const STEAM_LIBRARY: &str = "D:\\SteamLibrary\\steamapps\\common";

/// (name, source, auto, running, already borderless)
const GAMES: &[(&str, Source, bool, bool, bool)] = &[
    ("Ashen Frontier", Source::Steam, false, false, false),
    ("Crimson Harbor", Source::Steam, true, true, true),
    ("Echoes of Valor", Source::Steam, false, false, false),
    ("Frostbound", Source::Steam, false, false, false),
    ("Iron Tide", Source::Manual, false, false, false),
    ("Last Signal", Source::Steam, true, false, false),
    ("Neon Drift", Source::Steam, false, true, false),
    ("Starfall Odyssey", Source::Steam, false, false, false),
    ("Sunken Kingdom", Source::Manual, false, false, false),
    ("Wildroot", Source::Steam, false, false, false),
];

pub fn sample() -> DemoData {
    let mut config = Config {
        read_only: true,
        ..Default::default()
    };
    let mut windows = Vec::new();
    let mut borderless = Vec::new();

    for (index, &(name, source, auto, running, is_borderless)) in GAMES.iter().enumerate() {
        let folder = name.replace(' ', "");
        let path = match source {
            Source::Steam => format!("{STEAM_LIBRARY}\\{name}"),
            Source::Manual => format!("C:\\Games\\{name}\\{folder}.exe"),
        };
        if running {
            let exe_path = match source {
                Source::Steam => format!("{path}\\{folder}.exe"),
                Source::Manual => path.clone(),
            };
            let window = WindowInfo {
                hwnd: index as isize + 1,
                title: name.to_owned(),
                exe_path,
                area: 1920 * 1080,
            };
            if is_borderless {
                borderless.push(window.clone());
            }
            windows.push(window);
        }
        config.games.push(Game {
            name: name.to_owned(),
            path,
            source,
            auto,
        });
    }

    DemoData {
        config,
        windows,
        borderless,
        status: "Made borderless: Crimson Harbor".to_owned(),
    }
}
