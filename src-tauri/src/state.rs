//! Launcher settings and its log of installs (in %APPDATA%\HyperWestLauncher).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Settings {
    #[serde(default)]
    pub dcs_path: String,
    #[serde(default)]
    pub saved_games: String,
    /// folder the player chose; the launcher keeps its files in "<this>\HyperWest Mods"
    #[serde(default)]
    pub mods_base: String,
    /// "en" | "ru" | "uk"
    #[serde(default)]
    pub lang: String,
    /// first-run setup finished
    #[serde(default)]
    pub setup_done: bool,
}

pub const MODS_FOLDER: &str = "HyperWest Mods";

impl Settings {
    /// "<chosen folder>\HyperWest Mods" (or %APPDATA% before the first-run setup)
    pub fn mods_dir(&self) -> PathBuf {
        if self.mods_base.is_empty() {
            dir()
        } else {
            PathBuf::from(&self.mods_base).join(MODS_FOLDER)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Installed {
    pub version: String,
    pub dcs_version: String,
    pub at: u64,
    /// the general reinstall (catalog `reinstall`) this mod has been through
    #[serde(default)]
    pub round: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct State {
    /// mod id -> what was installed and on which DCS version
    #[serde(default)]
    pub installed: BTreeMap<String, Installed>,
    /// the same lists for the folders used before ("<dcs>|<saved games>"), see paths::switch
    #[serde(default)]
    pub places: BTreeMap<String, BTreeMap<String, Installed>>,
    /// id of the last "What's new" window the player has seen
    #[serde(default)]
    pub news_seen: String,
}

pub fn dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let d = PathBuf::from(base).join("HyperWestLauncher");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn load<T: for<'a> Deserialize<'a> + Default>(name: &str) -> T {
    std::fs::read_to_string(dir().join(name))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save<T: Serialize>(name: &str, v: &T) -> Result<(), String> {
    let t = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    std::fs::write(dir().join(name), t).map_err(|e| e.to_string())
}

pub fn load_settings() -> Settings {
    load("settings.json")
}
pub fn save_settings(s: &Settings) -> Result<(), String> {
    save("settings.json", s)
}
pub fn load_state() -> State {
    load("state.json")
}
pub fn save_state(s: &State) -> Result<(), String> {
    save("state.json", s)
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
