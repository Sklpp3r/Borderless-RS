// Borderless RS
// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License. See LICENSE for details.

//! Game list and settings, stored as JSON in `%APPDATA%\BorderlessRS\config.json`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::window_manager::WindowInfo;

/// Where a game entry came from.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Found by scanning Steam; `path` is the game's install folder.
    Steam,
    /// Added by the user; `path` is the game's .exe file.
    Manual,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Game {
    pub name: String,
    pub path: String,
    pub source: Source,
    /// Make the game borderless automatically when its window appears.
    #[serde(default)]
    pub auto: bool,
}

impl Game {
    pub fn from_exe(path: &str) -> Self {
        let name = Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_owned());
        Self {
            name,
            path: path.to_owned(),
            source: Source::Manual,
            auto: false,
        }
    }

    /// Does this window belong to this game?
    pub fn owns(&self, window: &WindowInfo) -> bool {
        let exe = normalize_path(&window.exe_path);
        let path = normalize_path(&self.path);
        match self.source {
            Source::Manual => exe == path,
            Source::Steam => exe.starts_with(&format!("{path}\\")),
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Config {
    pub games: Vec<Game>,
    /// Steam games the user removed, so a rescan does not add them back.
    #[serde(default)]
    pub ignored: Vec<String>,
    /// When set, changes are never written to disk (used by demo mode).
    #[serde(skip)]
    pub read_only: bool,
}

impl Config {
    #[cfg_attr(feature = "demo", allow(dead_code))]
    pub fn load() -> Self {
        std::fs::read_to_string(config_path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if self.read_only {
            return;
        }
        let path = config_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn contains(&self, path: &str) -> bool {
        let path = normalize_path(path);
        self.games.iter().any(|g| normalize_path(&g.path) == path)
    }

    pub fn is_ignored(&self, path: &str) -> bool {
        let path = normalize_path(path);
        self.ignored.iter().any(|p| normalize_path(p) == path)
    }

    pub fn sort(&mut self) {
        self.games.sort_by_key(|g| g.name.to_lowercase());
    }
}

fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("BorderlessRS").join("config.json")
}

/// Lowercase, backslash-only, no trailing separator — for comparing Windows paths.
pub fn normalize_path(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}
