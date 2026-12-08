// Borderless RS
// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License. See LICENSE for details.

//! Finds Steam libraries (on every drive) and the games installed in them.

use std::fs;
use std::path::{Path, PathBuf};

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

pub struct SteamGame {
    pub name: String,
    pub dir: PathBuf,
}

/// Steam tools and runtimes that are not games.
const NOT_GAMES: &[&str] = &[
    "steamworks common redistributables",
    "proton",
    "steam linux runtime",
    "steamvr",
    "wallpaper engine",
];

/// Scan all Steam libraries and return installed games, sorted by name.
pub fn scan() -> Result<Vec<SteamGame>, String> {
    let root = steam_root().ok_or("Steam installation not found")?;
    let mut games = Vec::new();

    for library in libraries(&root) {
        let steamapps = library.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_lowercase();
            if !(file_name.starts_with("appmanifest_") && file_name.ends_with(".acf")) {
                continue;
            }
            if let Some(game) = read_manifest(&entry.path(), &steamapps) {
                games.push(game);
            }
        }
    }

    games.sort_by_key(|g| g.name.to_lowercase());
    Ok(games)
}

fn read_manifest(manifest: &Path, steamapps: &Path) -> Option<SteamGame> {
    let text = fs::read_to_string(manifest).ok()?;
    let name = find_value(&text, "name")?;
    let install_dir = find_value(&text, "installdir")?;

    let lower = name.to_lowercase();
    if NOT_GAMES.iter().any(|skip| lower.starts_with(skip)) {
        return None;
    }

    let dir = steamapps.join("common").join(install_dir);
    dir.is_dir().then_some(SteamGame { name, dir })
}

/// Steam install folder, from the registry or the default location.
fn steam_root() -> Option<PathBuf> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey("Software\\Valve\\Steam")
        && let Ok(path) = key.get_value::<String, _>("SteamPath")
    {
        let path = PathBuf::from(path.replace('/', "\\"));
        if path.exists() {
            return Some(path);
        }
    }

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for subkey in [
        "SOFTWARE\\WOW6432Node\\Valve\\Steam",
        "SOFTWARE\\Valve\\Steam",
    ] {
        if let Ok(key) = hklm.open_subkey(subkey)
            && let Ok(path) = key.get_value::<String, _>("InstallPath")
        {
            let path = PathBuf::from(path);
            if path.exists() {
                return Some(path);
            }
        }
    }

    let default = PathBuf::from("C:\\Program Files (x86)\\Steam");
    default.exists().then_some(default)
}

/// All library folders listed in `steamapps/libraryfolders.vdf`, plus the Steam folder itself.
fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut libraries = vec![root.to_path_buf()];
    let vdf = root.join("steamapps").join("libraryfolders.vdf");
    let Ok(text) = fs::read_to_string(vdf) else {
        return libraries;
    };

    for line in text.lines() {
        let tokens = quoted_tokens(line);
        if tokens.len() < 2 || !tokens[0].eq_ignore_ascii_case("path") {
            continue;
        }
        let path = PathBuf::from(&tokens[1]);
        let key = path.to_string_lossy().to_lowercase();
        let duplicate = libraries
            .iter()
            .any(|l| l.to_string_lossy().to_lowercase() == key);
        if !duplicate && path.exists() {
            libraries.push(path);
        }
    }
    libraries
}

/// Value of a `"key"  "value"` line in a VDF/ACF file.
fn find_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let tokens = quoted_tokens(line);
        (tokens.len() >= 2 && tokens[0].eq_ignore_ascii_case(key)).then(|| tokens[1].clone())
    })
}

/// Splits a VDF line into its quoted strings, handling `\` escapes.
fn quoted_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut inside = false;
    let mut chars = line.chars();

    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if inside {
                    tokens.push(std::mem::take(&mut current));
                }
                inside = !inside;
            }
            '\\' if inside => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            _ if inside => current.push(c),
            _ => {}
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_escaped_library_path() {
        let tokens = quoted_tokens("\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"");
        assert_eq!(tokens, ["path", "D:\\SteamLibrary"]);
    }

    #[test]
    fn finds_manifest_values() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"374320\"\n\t\"name\"\t\t\"DARK SOULS III\"\n\t\"installdir\"\t\t\"DARK SOULS III\"\n}";
        assert_eq!(find_value(acf, "name").as_deref(), Some("DARK SOULS III"));
        assert_eq!(
            find_value(acf, "installdir").as_deref(),
            Some("DARK SOULS III")
        );
    }
}
