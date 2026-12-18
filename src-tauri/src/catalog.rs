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
    /// package folder, relative to the mods folder
    pub folder: String,
    pub touches_dcs: bool,
    pub runner: Runner,
    pub detect: Detect,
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
    Copy { copies: Vec<CopyStep>, remove: Vec<String> },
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

pub fn load() -> Catalog {
    serde_json::from_str(include_str!("../catalog.json")).expect("catalog.json is broken")
}
