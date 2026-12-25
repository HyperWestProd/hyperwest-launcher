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
    #[serde(default)]
    pub name_i18n: I18n,
    /// folder inside DCS that exists when the module is installed ("" = always there)
    pub check: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Family {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub desc: String,
    #[serde(default)]
    pub name_i18n: I18n,
    #[serde(default)]
    pub desc_i18n: I18n,
}

/// texts in several languages: { "ru": "...", "uk": "...", "en": "..." }
pub type I18n = std::collections::BTreeMap<String, String>;

/// the text in the player's language, else the default text
pub fn pick(map: &I18n, default: &str) -> String {
    map.get(&crate::i18n::lang()).cloned().unwrap_or_else(|| default.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mod {
    pub id: String,
    pub family: String,
    pub module: String,
    pub version: String,
    pub title: String,
    #[serde(default)]
    pub title_i18n: I18n,
    pub touches_dcs: bool,
    /// "alpha" = a test version, the launcher marks it with a red ALPHA TEST plate
    #[serde(default)]
    pub stage: String,
    /// false = shown as "coming soon", cannot be installed (switched on GitHub, no launcher update needed)
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub changelog: Option<String>,
    #[serde(default)]
    pub changelog_i18n: I18n,
    /// full description with instructions (several lines), shown on the mod page
    #[serde(default)]
    pub guide: Option<String>,
    #[serde(default)]
    pub guide_i18n: I18n,
    /// "HyperWest Mods" when empty
    #[serde(default)]
    pub author: Option<String>,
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
    "https://hyperwest-mods.hyperwest.workers.dev/catalog.json";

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
    let mut last = String::new();
    let mut text = None;
    for i in 0..3 {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_secs(2 * i));
        }
        match crate::net::get(CATALOG_URL) {
            Ok(r) => match r.into_string() {
                Ok(t) => { text = Some(t); break; }
                Err(e) => last = e.to_string(),
            },
            Err(ureq::Error::Status(401, _)) => return Err(crate::net::KEY_REQUIRED.into()),
            Err(e) => last = e.to_string(),
        }
    }
    let text = text.ok_or_else(|| crate::i18n::t("offline", &[&last]))?;
    let cat: Catalog = serde_json::from_str(&text).map_err(|e| crate::i18n::t("bad_catalog", &[&e.to_string()]))?;
    let _ = std::fs::write(cache_path(), &text);
    Ok(cat)
}
