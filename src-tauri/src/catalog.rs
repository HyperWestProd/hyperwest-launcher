//! The list of mods the launcher knows (catalog.json, built into the .exe).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub modules: Vec<Module>,
    pub families: Vec<Family>,
    pub mods: Vec<Mod>,
    /// one more than before = every installed mod has to be installed again once (switched on GitHub, no launcher update needed)
    #[serde(default)]
    pub reinstall: u32,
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
    /// every file and folder the installer may change ("DCS:..." / "SG:..."): copied before, put back if it fails
    #[serde(default)]
    pub guard: Vec<String>,
    /// big folders used by several mods (the satellite map): kept on an update and while another mod needs them
    #[serde(default)]
    pub shared: Vec<String>,
    /// this mod works only together with another one: it is not installed without it
    #[serde(default)]
    pub needs: Option<Link>,
    /// this mod changes the same file and must go first: while the other mod is there, it is neither installed nor removed
    #[serde(default)]
    pub before: Option<Link>,
    /// published with "enabled": false, because launchers that do not know `needs` would install it alone
    #[serde(default)]
    pub enabled_with_needs: bool,
    /// a program of the mod that opens outside the game (setup of the iPad browser): "DCS:...\\M29Web.exe"
    #[serde(default)]
    pub web: Option<String>,
}

/// Another mod, not older than `min`, whose files pass the checks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub min: String,
    #[serde(default)]
    pub ok: Vec<Check>,
}

/// "7.5" >= "6.8", "6.10" >= "6.8"
pub fn not_older(v: &str, min: &str) -> bool {
    let nums = |s: &str| s.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    let (mut a, mut b) = (nums(v), nums(min));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a >= b
}

impl Mod {
    /// what to copy before a change; a mod that is only copied lists all its paths in `remove` already
    pub fn guarded(&self) -> Vec<String> {
        match &self.runner {
            Runner::Copy { remove, .. } if self.guard.is_empty() => remove.clone(),
            _ => self.guard.clone(),
        }
    }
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
        /// added to `uninstall_args` when the player removes his own data too ("-Purge")
        #[serde(default)]
        purge_args: Vec<String>,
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
    complete(serde_json::from_str(include_str!("../catalog.json")).expect("catalog.json is broken"))
}

#[derive(Deserialize)]
struct Known {
    /// "a mod for one more aircraft" that used to be a line of its own -> the mod it belongs to
    families: std::collections::BTreeMap<String, String>,
    mods: std::collections::BTreeMap<String, KnownMod>,
}
#[derive(Deserialize)]
struct KnownMod {
    guard: Vec<String>,
    #[serde(default)]
    shared: Vec<String>,
}

fn no_alpha(s: &str) -> String {
    let s = if s.starts_with("ALPHA TEST\n") { s.split_once("\n\n").map_or("", |x| x.1) } else { s };
    s.replace(" (ALPHA TEST)", "")
}

/// Mods published before `guard`, `shared` and common families existed: adds what their catalog entry does not say yet.
fn complete(mut cat: Catalog) -> Catalog {
    let mut known: Known = serde_json::from_str(include_str!("../known.json")).expect("known.json is broken");
    for m in &mut cat.mods {
        // the test is over: the texts of the mods still begin with it
        for s in m.guide.iter_mut().chain(m.guide_i18n.values_mut()).chain(m.changelog.iter_mut()).chain(m.changelog_i18n.values_mut()) {
            *s = no_alpha(s);
        }
        if m.enabled_with_needs && m.needs.is_some() {
            m.enabled = true;
        }
        if let Some(to) = known.families.get(&m.family) {
            if cat.families.iter().any(|f| f.id == *to) {
                m.family = to.clone();
            }
        }
        if let Some(k) = known.mods.remove(&m.id) {
            if m.guard.is_empty() {
                m.guard = k.guard;
            }
            if m.shared.is_empty() {
                m.shared = k.shared;
            }
        }
    }
    cat
}

fn cache_path() -> std::path::PathBuf {
    crate::state::dir().join("catalog.json")
}

/// The last catalog downloaded from GitHub (saved on disk), else the built-in one.
pub fn load() -> Catalog {
    crate::state::read_safe(&cache_path(), |t| serde_json::from_str::<Catalog>(t).ok().filter(|c| !c.mods.is_empty()))
        .map(complete)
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
    if cat.mods.is_empty() {
        return Err(crate::i18n::t("bad_catalog", &["0"]));
    }
    let _ = crate::state::write_safe(&cache_path(), text.as_bytes());
    Ok(complete(cat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_numbers() {
        for (v, min, yes) in [("7.5", "6.8", true), ("6.8", "6.8", true), ("6.10", "6.8", true), ("7", "6.8", true), ("6.0.2", "6.8", false), ("0.12", "1.0", false), ("", "6.8", false)] {
            assert_eq!(not_older(v, min), yes, "{v} {min}");
        }
    }

    #[test]
    fn the_alpha_test_is_over() {
        assert_eq!(no_alpha("ALPHA TEST\n• Это пробная версия.\n\nУСТАНОВКА\n• Закрой DCS"), "УСТАНОВКА\n• Закрой DCS");
        assert_eq!(no_alpha("v0.4: версия (ALPHA TEST), 333"), "v0.4: версия, 333");
        assert_eq!(no_alpha("УСТАНОВКА\n\nЕЩЁ"), "УСТАНОВКА\n\nЕЩЁ");
    }

    #[test]
    fn a_mod_that_needs_another_is_locked_only_for_old_launchers() {
        let mut cat = builtin();
        let mut m = cat.mods[0].clone();
        (m.id, m.enabled, m.enabled_with_needs) = ("x".into(), false, true);
        let alone = m.clone();
        m.needs = Some(Link { id: "mig29-tablet".into(), min: "6.8".into(), ok: vec![] });
        cat.mods = vec![m, alone];
        let cat = complete(cat);
        assert!(cat.mods[0].enabled && !cat.mods[1].enabled);
    }

    #[test]
    fn aircraft_of_one_mod_stand_together() {
        let mut cat = builtin();
        let mut f = cat.families[0].clone();
        f.id = "ipad-su27".into();
        cat.families.push(f);
        let mut m = cat.mods.iter().find(|m| m.id == "mig29-tablet").unwrap().clone();
        m.id = "su27-tablet".into();
        m.family = "ipad-su27".into();
        (m.guard, m.shared) = (vec![], vec![]);
        cat.mods.push(m);
        let cat = complete(cat);
        let get = |id: &str| cat.mods.iter().find(|m| m.id == id).unwrap();
        assert_eq!(get("su27-tablet").family, "ipad");
        // the satellite map is one folder for both tablets
        assert!(get("su27-tablet").shared.contains(&get("mig29-tablet").shared[0]));
    }

    #[test]
    fn every_known_path_is_allowed_and_no_shared_folder_is_copied() {
        let known: Known = serde_json::from_str(include_str!("../known.json")).unwrap();
        for (id, m) in &known.mods {
            assert!(!m.guard.is_empty());
            for p in m.guard.iter().chain(&m.shared) {
                assert!(crate::safe::path_ok(p), "{id}: {p}");
            }
            assert!(m.shared.iter().all(|p| !m.guard.contains(p)));
        }
        for m in builtin().mods {
            assert!(!m.guarded().is_empty(), "{}", m.id);
            assert!(m.guarded().iter().all(|p| crate::safe::path_ok(p)), "{}", m.id);
        }
    }
}
