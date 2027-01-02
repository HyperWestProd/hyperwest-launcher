//! Launcher settings and its log of installs (in %APPDATA%\HyperWestLauncher).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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
    read_safe(&dir().join(name), |t| serde_json::from_str(t).ok()).unwrap_or_default()
}

/// Writes a file so that a power cut leaves either the old text or the new one, never a half. The text before it stays next to it (.bak).
pub fn write_safe(p: &Path, data: &[u8]) -> Result<(), String> {
    let say = |e: std::io::Error| e.to_string();
    let (tmp, bak) = (p.with_extension("tmp"), p.with_extension("bak"));
    let mut f = std::fs::File::create(&tmp).map_err(say)?;
    f.write_all(data).and_then(|_| f.sync_all()).map_err(say)?;
    drop(f);
    if p.is_file() {
        let _ = std::fs::copy(p, bak);
    }
    std::fs::rename(&tmp, p).map_err(say)
}

/// The file, or the one before it if this one is lost or cannot be read.
pub fn read_safe<T>(p: &Path, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    [p.to_path_buf(), p.with_extension("bak")].iter().find_map(|p| parse(&std::fs::read_to_string(p).ok()?))
}

static WRITING: Mutex<()> = Mutex::new(());

/// Reads the state, changes it and writes it as one step: two commands at once do not undo each other.
pub fn change(f: impl FnOnce(&mut State)) -> Result<(), String> {
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut st = load_state();
    f(&mut st);
    save_state(&st)
}

fn save<T: Serialize>(name: &str, v: &T) -> Result<(), String> {
    let t = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    write_safe(&dir().join(name), t.as_bytes())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_file_is_read_from_the_one_before() {
        let p = std::env::temp_dir().join(format!("hw-safe-write-{}.json", std::process::id()));
        let read = || read_safe(&p, |t| serde_json::from_str::<u32>(t).ok());
        assert_eq!(read(), None);
        write_safe(&p, b"1").unwrap();
        write_safe(&p, b"2").unwrap();
        assert_eq!(read(), Some(2));
        std::fs::write(&p, [0u8; 4]).unwrap(); // what a power cut leaves
        assert_eq!(read(), Some(1));
        std::fs::remove_file(&p).unwrap();
        assert_eq!(read(), Some(1));
        let _ = std::fs::remove_file(p.with_extension("bak"));
    }
}
