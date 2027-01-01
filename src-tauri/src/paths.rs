//! The three folders of the launcher: finds them, tells by what is inside if they are the right ones, and moves the mods when they change.
use crate::env::{self, is_dcs_dir};
use crate::state::{Installed, Settings, State};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Reasons why a folder does not fit, "" = it is fine. The texts are in ui/i18n.js ("pb_<reason>").
#[derive(Serialize, Clone, Default, Debug, PartialEq)]
pub struct Bad {
    pub dcs_path: &'static str,
    pub saved_games: &'static str,
    pub mods_base: &'static str,
}

impl Bad {
    pub fn any(&self) -> bool {
        !(self.dcs_path.is_empty() && self.saved_games.is_empty() && self.mods_base.is_empty())
    }
}

/// DCS makes these files on its first start; no other folder of the game has them.
fn is_sg_dir(p: &Path) -> bool {
    !is_dcs_dir(p) && (p.join("Logs").join("dcs.log").is_file() || p.join("Config").join("options.lua").is_file())
}

/// Good enough to leave the player alone: a real one, or a "DCS..." folder in Saved Games of Windows that was cleaned or made by a mod.
fn sg_fits(p: &Path, bases: &[PathBuf]) -> bool {
    let usual = is_dcs_name(p) && p.parent().is_some_and(|up| bases.iter().any(|b| same(b, up)));
    is_sg_dir(p) || (!is_dcs_dir(p) && p.is_dir() && (usual || (p.join("Config").is_dir() && p.join("Logs").is_dir())))
}

fn is_dcs_name(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("dcs"))
}

pub fn same(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.components().collect::<PathBuf>().to_string_lossy().to_lowercase();
    n(a) == n(b)
}

/// The folder itself or one above it.
fn up(p: &Path, f: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    p.ancestors().filter(|a| a.is_absolute()).find(|a| f(a)).map(Path::to_path_buf)
}

fn dirs_in(p: &Path) -> Vec<PathBuf> {
    fs::read_dir(p).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

fn sg_below(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = dirs_in(p).into_iter().chain(dirs_in(&p.join("Saved Games"))).filter(|d| is_sg_dir(d)).collect();
    sort_sg(&mut v);
    v
}

fn dcs_below(p: &Path) -> Option<PathBuf> {
    let steam = [p.join("DCSWorld"), p.join("common").join("DCSWorld"), p.join("steamapps").join("common").join("DCSWorld")];
    steam.into_iter().chain(dirs_in(p)).find(|d| is_dcs_dir(d))
}

pub fn why_dcs(s: &str) -> &'static str {
    match (s.is_empty(), is_dcs_dir(Path::new(s))) {
        (true, _) => "nogame",
        (_, true) => "",
        _ => "nodcs",
    }
}

pub fn why_sg(s: &str, bases: &[PathBuf]) -> &'static str {
    let p = Path::new(s);
    if s.is_empty() || !p.is_dir() {
        return "none";
    }
    if sg_fits(p, bases) {
        ""
    } else if up(p, is_sg_dir).is_some() {
        "deep"
    } else if up(p, is_dcs_dir).is_some() {
        "game"
    } else if !sg_below(p).is_empty() {
        "parent"
    } else {
        "other"
    }
}

pub fn why_mods(s: &str) -> &'static str {
    let p = Path::new(s);
    if s.is_empty() || !p.is_absolute() || !p.parent().map(|x| x.exists()).unwrap_or_else(|| p.exists()) {
        "nodir"
    } else if up(p, is_sg_dir).is_some() {
        "insg"
    } else if up(p, is_dcs_dir).is_some() {
        "ingame"
    } else if up(p, is_downloads).is_some() {
        "inmods"
    } else {
        ""
    }
}

/// "HyperWest Mods\packages": the launcher's own downloads. Moving them into a folder below would copy them into themselves without end.
fn is_downloads(p: &Path) -> bool {
    let named = |p: &Path, n: &str| p.file_name().is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(n));
    named(p, "packages") && p.parent().is_some_and(|up| named(up, crate::state::MODS_FOLDER))
}

pub fn check(s: &Settings) -> Bad {
    Bad { dcs_path: why_dcs(&s.dcs_path), saved_games: why_sg(&s.saved_games, &env::sg_bases()), mods_base: why_mods(&s.mods_base) }
}

// ------------------------------------------------------------------ search

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Found {
    pub path: String,
    /// "Steam" | "Standalone" ("" for Saved Games)
    pub edition: String,
    pub version: String,
    /// when DCS was last used with this folder, seconds; 0 = not known
    pub used: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FoundAll {
    pub dcs_path: Vec<Found>,
    pub saved_games: Vec<Found>,
    pub mods_base: Vec<Found>,
}

fn text(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

/// DCS writes this log all the time, so its age is the age of the last flight.
fn used(sg: &Path) -> u64 {
    fs::metadata(sg.join("Logs").join("dcs.log")).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

/// The last used one goes first; a dedicated server goes last, however often it runs.
fn sort_sg(v: &mut [PathBuf]) {
    v.sort_by_cached_key(|p| {
        let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        (n.contains("server"), Reverse(used(p)), n != "dcs", n)
    });
}

/// The game that wrote this log: its command line is in the first lines.
fn game_of(log: &str) -> Option<PathBuf> {
    let line = log.lines().find(|l| l.to_ascii_lowercase().contains("\\dcs.exe"))?;
    let exe = line.to_ascii_lowercase().find("\\dcs.exe")?;
    let from = line[..exe].rfind(":\\").filter(|i| *i > 0 && line.is_char_boundary(i - 1))? - 1;
    let bin = &line[from..exe];
    Some(PathBuf::from(&bin[..bin.rfind('\\')?]))
}

fn head(p: &Path) -> String {
    use std::io::Read;
    let mut b = Vec::new();
    let _ = fs::File::open(p).map(|f| f.take(64 * 1024).read_to_end(&mut b));
    String::from_utf8_lossy(&b).to_string()
}

pub fn find_all() -> FoundAll {
    let mut sg: Vec<PathBuf> = Vec::new();
    for b in env::sg_bases() {
        for d in dirs_in(&b).into_iter().filter(|d| is_dcs_name(d) && is_sg_dir(d)) {
            if !sg.iter().any(|x| same(x, &d)) {
                sg.push(d);
            }
        }
    }
    sort_sg(&mut sg);
    if sg.is_empty() {
        sg.extend(Some(env::find_saved_games()).filter(|p| p.is_dir()));
    }
    let played: Vec<(PathBuf, u64)> = sg.iter().filter_map(|s| Some((game_of(&head(&s.join("Logs").join("dcs.log")))?, used(s)))).collect();
    let last = |d: &Path| played.iter().filter(|(p, _)| same(p, d)).map(|(_, t)| *t).max().unwrap_or(0);
    let mut dcs: Vec<PathBuf> = Vec::new();
    for d in env::all_dcs().into_iter().chain(played.iter().map(|(p, _)| p.clone()).filter(|p| is_dcs_dir(p))) {
        if !dcs.iter().any(|x| same(x, &d)) {
            dcs.push(d);
        }
    }
    dcs.sort_by_key(|d| Reverse(last(d))); // stable: with no dates the order of the search stays
    dcs.truncate(6);
    let docs = env::documents();
    FoundAll {
        dcs_path: dcs
            .iter()
            .map(|d| {
                let (version, edition) = env::dcs_version(d);
                Found { path: text(d), edition, version, used: last(d) }
            })
            .collect(),
        saved_games: sg.iter().map(|d| Found { path: text(d), used: used(d), ..Default::default() }).collect(),
        mods_base: docs.iter().map(|d| Found { path: text(d), ..Default::default() }).collect(),
    }
}

/// The right folder for each wrong one, "" = the launcher does not know it.
#[derive(Serialize, Clone, Default, Debug)]
pub struct Right {
    pub dcs_path: String,
    pub saved_games: String,
    pub mods_base: String,
}

pub fn right(s: &Settings, bad: &Bad, found: &FoundAll) -> Right {
    let first = |v: &[Found]| v.first().map(|f| f.path.clone());
    let (dcs, sg) = (Path::new(&s.dcs_path), Path::new(&s.saved_games));
    let dcs = (bad.dcs_path == "nodcs").then(|| up(dcs, is_dcs_dir).or_else(|| dcs_below(dcs))).flatten().map(|p| text(&p));
    let sg = match bad.saved_games {
        "deep" => up(sg, is_sg_dir),
        "parent" => sg_below(sg).into_iter().next(),
        _ => None,
    }
    .map(|p| text(&p));
    // Documents may itself be inside a folder of the game on a strange PC
    let mods = first(&found.mods_base).filter(|p| why_mods(p).is_empty());
    let pick = |bad: &str, own: Option<String>, any: Option<String>| if bad.is_empty() { String::new() } else { own.or(any).unwrap_or_default() };
    Right { dcs_path: pick(bad.dcs_path, dcs, first(&found.dcs_path)), saved_games: pick(bad.saved_games, sg, first(&found.saved_games)), mods_base: pick(bad.mods_base, None, mods) }
}

// ------------------------------------------------------------------ change of folders

fn key(s: &Settings) -> String {
    format!("{}|{}", s.dcs_path, s.saved_games).to_lowercase()
}

/// Another DCS or Saved Games has its own list of installed mods. The list of the old place is kept for the way back.
/// `works` = the files of this mod are fine in the new place (it was only the other folder that changed).
pub fn switch(st: &mut State, old: &Settings, new: &Settings, works: impl Fn(&str) -> bool) {
    if key(old) == key(new) || old.dcs_path.is_empty() && old.saved_games.is_empty() {
        return;
    }
    let was = std::mem::take(&mut st.installed);
    let mut now: BTreeMap<String, Installed> = st.places.remove(&key(new)).unwrap_or_default();
    for (id, r) in &was {
        if !now.contains_key(id) && works(id) {
            now.insert(id.clone(), r.clone());
        }
    }
    st.installed = now;
    if !was.is_empty() {
        st.places.insert(key(old), was);
    }
}

/// Moves downloaded mods to the new folder. What cannot be moved is downloaded again later, so there are no errors here.
pub fn move_packages(from: &Path, to: &Path) {
    if same(from, to) || up(to, |d| same(d, &from.join("packages"))).is_some() {
        return;
    }
    let (a, b) = (from.join("packages"), to.join("packages"));
    for id in dirs_in(&a) {
        for ver in dirs_in(&id).into_iter().filter(|v| crate::net::is_ready(v)) {
            let dst = b.join(id.file_name().unwrap_or_default()).join(ver.file_name().unwrap_or_default());
            if crate::net::is_ready(&dst) || move_dir(&ver, &dst).is_ok() {
                let _ = crate::safe::remove(&ver);
            }
        }
        let _ = fs::remove_dir(&id); // only when it is empty
    }
    let _ = fs::remove_dir(&a);
    // the folder made by the launcher goes too, if nothing else is in it
    if from.file_name().is_some_and(|n| n == crate::state::MODS_FOLDER) && dirs_in(from).iter().all(|d| fs::read_dir(d).is_ok_and(|mut r| r.next().is_none())) {
        let _ = fs::remove_file(from.join("README.txt"));
        dirs_in(from).iter().for_each(|d| drop(fs::remove_dir(d)));
        let _ = fs::remove_dir(from);
    }
}

fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    let up = to.parent().ok_or("no parent")?;
    fs::create_dir_all(up).map_err(|e| e.to_string())?;
    crate::safe::remove(to)?;
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // another drive: the copy gets its name only when it is complete
    let tmp = up.join(".moving");
    crate::safe::remove(&tmp)?;
    crate::safe::copy(from, &tmp).and_then(|_| fs::rename(&tmp, to).map_err(|e| e.to_string())).inspect_err(|_| drop(crate::safe::remove(&tmp)))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Tmp {
            let d = std::env::temp_dir().join(format!("hw-paths-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
        fn put(&self, p: &str) -> PathBuf {
            let f = self.0.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(&f, "x").unwrap();
            f
        }
        fn s(&self, p: &str) -> String {
            text(&self.0.join(p))
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// a PC with a game, Saved Games of it and some other folders
    fn pc(name: &str) -> (Tmp, Vec<PathBuf>) {
        let t = Tmp::new(name);
        t.put("steam/common/DCSWorld/bin/DCS.exe");
        t.put("steam/common/DCSWorld/Config/x.lua"); // the game has a Config folder too
        t.put("steam/common/DCSWorld/Mods/aircraft/a.lua");
        t.put("user/Saved Games/DCS/Logs/dcs.log");
        t.put("user/Saved Games/DCS/Config/options.lua");
        t.put("user/Saved Games/DCS/Mods/tech/a.lua");
        t.put("user/Saved Games/Other/save.dat");
        t.put("user/Documents/a.txt");
        t.put("user/Desktop/a.txt");
        let bases = vec![t.0.join("user/Saved Games")];
        (t, bases)
    }

    #[test]
    fn saved_games_is_told_by_its_files() {
        let (t, b) = pc("sg");
        for (p, want) in [
            ("user/Saved Games/DCS", ""),
            ("user/Saved Games/DCS/Mods", "deep"),
            ("user/Saved Games", "parent"),
            ("user", "parent"),
            ("steam/common/DCSWorld", "game"),
            ("steam/common/DCSWorld/Mods", "game"),
            ("user/Desktop", "other"),
            ("user/Saved Games/Other", "other"),
            ("nothing", "none"),
        ] {
            assert_eq!(why_sg(&t.s(p), &b), want, "{p}");
        }
        assert_eq!(why_sg("", &b), "none");
    }

    #[test]
    fn unusual_but_right_folders_are_not_blamed() {
        let (t, b) = pc("ok");
        // cleaned by the player, or made before the first start of the game
        t.put("user/Saved Games/DCS.openbeta/Scripts/a.lua");
        assert_eq!(why_sg(&t.s("user/Saved Games/DCS.openbeta"), &b), "");
        // moved to another drive, kept inside the folder of the game
        t.put("steam/common/DCSWorld/my saves/Logs/dcs.log");
        assert_eq!(why_sg(&t.s("steam/common/DCSWorld/my saves"), &b), "");
        t.put("server/Config/serverSettings.lua");
        t.put("server/Logs/a.log");
        assert_eq!(why_sg(&t.s("server"), &b), "");
        for p in ["user/Documents", "user/Desktop", "user", "user/new folder"] {
            assert_eq!(why_mods(&t.s(p)), "", "{p}");
        }
    }

    #[test]
    fn game_and_mods_folders() {
        let (t, _) = pc("game");
        assert_eq!(why_dcs(&t.s("steam/common/DCSWorld")), "");
        assert_eq!(why_dcs(&t.s("steam/common")), "nodcs");
        assert_eq!(why_dcs(""), "nogame");
        assert_eq!(why_mods(&t.s("steam/common/DCSWorld/Mods")), "ingame");
        assert_eq!(why_mods(&t.s("user/Saved Games/DCS/Mods")), "insg");
        assert_eq!(why_mods(&t.s("no/such/folder")), "nodir");
        assert_eq!(why_mods(""), "nodir");
        t.put("user/Documents/HyperWest Mods/packages/ipad/1.6/installer/install.ps1");
        for p in ["packages", "packages/ipad", "packages/ipad/1.6", "packages/ipad/1.6/installer"] {
            assert_eq!(why_mods(&t.s(&format!("user/Documents/HyperWest Mods/{p}"))), "inmods", "{p}");
        }
        assert_eq!(why_mods(&t.s("user/Documents/HyperWest Mods")), "");
        assert_eq!(why_mods("Mods"), "nodir");
    }

    #[test]
    fn the_right_folder_is_offered() {
        let (t, b) = pc("right");
        let found = FoundAll {
            dcs_path: vec![Found { path: "first dcs".into(), ..Default::default() }],
            saved_games: vec![Found { path: "first sg".into(), ..Default::default() }],
            mods_base: vec![Found { path: t.s("user/Documents"), ..Default::default() }],
        };
        let ask = |dcs: &str, sg: &str, mods: &str| {
            let s = Settings { dcs_path: t.s(dcs), saved_games: t.s(sg), mods_base: t.s(mods), ..Default::default() };
            let bad = Bad { dcs_path: why_dcs(&s.dcs_path), saved_games: why_sg(&s.saved_games, &b), mods_base: why_mods(&s.mods_base) };
            right(&s, &bad, &found)
        };
        let is = |a: &str, b: &str| same(Path::new(a), &t.0.join(b));
        let r = ask("steam/common", "user", "steam/common/DCSWorld/Mods");
        assert!(is(&r.dcs_path, "steam/common/DCSWorld") && is(&r.saved_games, "user/Saved Games/DCS") && is(&r.mods_base, "user/Documents"), "{r:?}");
        let r = ask("steam/common/DCSWorld/bin", "user/Saved Games/DCS/Mods/tech", "user");
        assert!(is(&r.dcs_path, "steam/common/DCSWorld") && is(&r.saved_games, "user/Saved Games/DCS") && r.mods_base.is_empty(), "{r:?}");
        let r = ask("user", "steam/common/DCSWorld", "user");
        assert_eq!((r.dcs_path.as_str(), r.saved_games.as_str()), ("first dcs", "first sg"));
    }

    #[test]
    fn the_last_used_goes_first_and_the_server_last() {
        let t = Tmp::new("sort");
        let at = |p: &str, age: u64| {
            let f = fs::File::options().write(true).open(t.put(&format!("{p}/Logs/dcs.log"))).unwrap();
            f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
            t.0.join(p)
        };
        let mut v = vec![at("DCS", 900), at("DCS.dcs_serverrelease", 1), at("DCS.openbeta", 10)];
        sort_sg(&mut v);
        let names: Vec<_> = v.iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, ["DCS.openbeta", "DCS", "DCS.dcs_serverrelease"]);
    }

    #[test]
    fn the_game_is_read_from_the_log() {
        let log = "=== Log opened UTC\n2026-12-30 INFO APP (Main): Command line: \"D:\\Игры\\DCS World\\bin-mt\\DCS.exe\" --x\n";
        assert_eq!(game_of(log), Some(PathBuf::from("D:\\Игры\\DCS World")));
        for bad in ["", "DCS.exe", "x \\DCS.exe", "Й:\\DCS.exe", "C:\\DCS.exe"] {
            let _ = game_of(bad); // strange lines do not crash it
        }
    }

    #[test]
    fn every_place_has_its_own_list() {
        let s = |sg: &str| Settings { dcs_path: "D".into(), saved_games: sg.into(), ..Default::default() };
        let mut st = State::default();
        let rec = |v: &str| Installed { version: v.into(), ..Default::default() };
        st.installed.insert("litemap".into(), rec("1"));
        st.installed.insert("ipad".into(), rec("7"));
        switch(&mut st, &s("A"), &s("B"), |id| id == "ipad");
        assert_eq!(st.installed.keys().collect::<Vec<_>>(), ["ipad"]);
        switch(&mut st, &s("B"), &s("a"), |_| false);
        assert_eq!(st.installed.len(), 2);
        switch(&mut st, &s("A"), &s("a"), |_| false); // the same folder
        assert_eq!(st.installed.len(), 2);
    }

    #[test]
    fn packages_move_and_other_files_stay() {
        let t = Tmp::new("move");
        t.put("game/HyperWest Mods/packages/ipad/7.5/.hw_ready");
        t.put("game/HyperWest Mods/packages/ipad/7.5/files/a.lua");
        t.put("game/HyperWest Mods/README.txt");
        fs::create_dir_all(t.0.join("game/HyperWest Mods/snapshots")).unwrap();
        let near = t.put("game/other.lua");
        move_packages(&t.0.join("game/HyperWest Mods"), &t.0.join("docs/HyperWest Mods"));
        assert!(t.0.join("docs/HyperWest Mods/packages/ipad/7.5/files/a.lua").is_file());
        assert!(!t.0.join("game/HyperWest Mods").exists() && near.exists());

        // into a downloaded mod itself: nothing is copied and nothing is lost
        t.put("self/HyperWest Mods/packages/ipad/1.6/.hw_ready");
        let inner = t.0.join("self/HyperWest Mods/packages/ipad/1.6/HyperWest Mods");
        move_packages(&t.0.join("self/HyperWest Mods"), &inner);
        assert!(t.0.join("self/HyperWest Mods/packages/ipad/1.6/.hw_ready").is_file() && !inner.exists());

        // copies of files saved after a failure are never thrown away
        t.put("old/HyperWest Mods/snapshots/ipad.kept/0");
        t.put("old/HyperWest Mods/packages/x/1/.hw_ready");
        move_packages(&t.0.join("old/HyperWest Mods"), &t.0.join("docs/HyperWest Mods"));
        assert!(t.0.join("old/HyperWest Mods/snapshots/ipad.kept/0").is_file());
        assert!(t.0.join("docs/HyperWest Mods/packages/x/1/.hw_ready").is_file());
    }
}
