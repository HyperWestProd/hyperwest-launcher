//! The list of mods the launcher knows (catalog.json, built into the .exe).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub modules: Vec<Module>,
    pub families: Vec<Family>,
    pub mods: Vec<Mod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Module {
    pub id: String,
    pub name: String,
    /// folder inside DCS that exists when the module is installed ("" = always there)
    pub check: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Family {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mod {
    pub id: String,
    pub family: String,
    pub module: String,
    pub version: String,
    pub title: String,
    pub touches_dcs: bool,
    /// false = shown as "coming soon", cannot be installed (switched on GitHub, no launcher update needed)
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub changelog: Option<String>,
    /// where the zip of this version is (from the online catalog)
    #[serde(default)]
    pub download: Option<Download>,
    pub runner: Runner,
    pub detect: Detect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Download {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Runner {
    /// existing PowerShell installer of the mod
    Ps1 {
        script: String,
        #[serde(default)]
        install_args: Vec<String>,
        #[serde(default)]
        uninstall_args: Vec<String>,
        #[serde(default)]
        dcs_arg: Option<String>,
        #[serde(default)]
        sg_arg: Option<String>,
    },
    /// plain copy of folders (no installer script)
    Copy {
        copies: Vec<CopyStep>,
        remove: Vec<String>,
        /// what to remove before an update (keeps the player's settings); default = `remove`
        #[serde(default)]
        update_remove: Option<Vec<String>>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopyStep {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Detect {
    /// any of these exists -> something of the mod is on disk
    #[serde(default)]
    pub present: Vec<String>,
    /// all of these pass -> the mod works
    #[serde(default)]
    pub ok: Vec<Check>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Check {
    pub file: String,
    #[serde(default)]
    pub contains: Option<String>,
    #[serde(default)]
    pub sha256_from: Option<String>,
    #[serde(default)]
    pub sha256_keys: Vec<String>,
}

fn yes() -> bool {
    true
}

pub const CATALOG_URL: &str =
    "https://github.com/HyperWestProd/hyperwest-mods/releases/download/catalog/catalog.json";

/// Built into the .exe: used only when there is no internet and no saved copy.
pub fn builtin() -> Catalog {
    serde_json::from_str(include_str!("../catalog.json")).expect("catalog.json is broken")
}

fn cache_path() -> std::path::PathBuf {
    crate::state::dir().join("catalog.json")
}

/// The last catalog downloaded from GitHub (saved on disk), else the built-in one.
pub fn load() -> Catalog {
    std::fs::read_to_string(cache_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(builtin)
}

/// Downloads catalog.json from GitHub and saves it. Returns an error text when offline.
pub fn refresh() -> Result<Catalog, String> {
    let text = crate::net::agent()
        .get(CATALOG_URL)
        .call()
        .map_err(|e| format!("Нет связи с GitHub: {e}"))?
        .into_string()
        .map_err(|e| e.to_string())?;
    let cat: Catalog = serde_json::from_str(&text).map_err(|e| format!("Каталог модов повреждён: {e}"))?;
    let _ = std::fs::write(cache_path(), &text);
    Ok(cat)
}
