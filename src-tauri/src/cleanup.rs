//! "DCS cleanup" page: sizes and removal of caches, temp files, old logs and auto-recorded tracks.
//!
//! Safety rules:
//! - only the fixed places listed in `places` are touched, never a path that comes from the UI;
//! - links and junctions are never followed and never removed, also when a cache folder itself is one;
//! - a cache folder that contains the player's DCS, Saved Games or mods folder is skipped;
//! - only the contents are removed, the cache folders stay;
//! - tracks are recordings, not cache: they go to the Recycle Bin.
use serde::Serialize;
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Folders everything is looked up in.
pub struct Roots {
    /// Saved Games\DCS from the settings
    pub sg: PathBuf,
    /// %LOCALAPPDATA%
    pub local: PathBuf,
    /// %USERPROFILE%\AppData\LocalLow
    pub local_low: PathBuf,
    /// %TEMP%
    pub temp: PathBuf,
    /// never cleaned, even if one of them ends up inside a cache folder
    pub protected: Vec<PathBuf>,
}

impl Roots {
    pub fn new(sg: PathBuf, others: Vec<PathBuf>) -> Self {
        let var = |k: &str| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
        let mut protected = others;
        protected.push(sg.clone());
        Roots { sg, local: var("LOCALAPPDATA"), local_low: var("USERPROFILE").join("AppData").join("LocalLow"), temp: std::env::temp_dir(), protected }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Pick {
    /// everything inside, with subfolders
    All,
    /// old DCS logs and crash reports; dcs.log and logs of mods stay
    OldLogs,
    /// "<mission>-YYYYMMDD-HHMMSS.trk" written by DCS itself
    AutoTracks,
}

pub const IDS: [&str; 7] = ["shaders", "dxcache", "amdcache", "d3dcache", "temp", "logs", "tracks"];
/// ages offered for tracks, in days; 0 = all
pub const TRACK_DAYS: [u64; 3] = [7, 30, 0];

fn places(r: &Roots, id: &str) -> (Pick, Vec<PathBuf>) {
    let (pick, list): (Pick, Vec<(&PathBuf, &[&str])>) = match id {
        "shaders" => (Pick::All, vec![(&r.sg, &["fxo"]), (&r.sg, &["metashaders2"])]),
        "dxcache" => (Pick::All, vec![(&r.local, &["NVIDIA", "DXCache"]), (&r.local_low, &["NVIDIA", "DXCache"])]),
        "amdcache" => (Pick::All, vec![(&r.local, &["AMD", "DxCache"]), (&r.local_low, &["AMD", "DxCache"])]),
        "d3dcache" => (Pick::All, vec![(&r.local, &["D3DSCache"])]),
        "temp" => (Pick::All, vec![(&r.temp, &["DCS"]), (&r.temp, &["DCS.openbeta"])]),
        "logs" => (Pick::OldLogs, vec![(&r.sg, &["Logs"])]),
        "tracks" => (Pick::AutoTracks, vec![(&r.sg, &["Tracks", "Multiplayer"])]),
        _ => (Pick::All, vec![]),
    };
    (pick, list.into_iter().filter_map(|(base, parts)| real_dir(base, parts, &r.protected)).collect())
}

/// base\part\part, if every part is a real folder (not a link) and nothing protected lies inside.
fn real_dir(base: &Path, parts: &[&str], protected: &[PathBuf]) -> Option<PathBuf> {
    if !base.is_absolute() {
        return None;
    }
    let mut p = base.to_path_buf();
    for part in parts {
        p.push(part);
        if !is_real_dir(&std::fs::symlink_metadata(&p).ok()?) {
            return None;
        }
    }
    let full = p.canonicalize().ok()?;
    let inside = |x: &PathBuf| x.is_absolute() && x.canonicalize().map(|x| x.starts_with(&full)).unwrap_or(false);
    if protected.iter().any(inside) {
        return None;
    }
    Some(p)
}

/// On Windows `is_symlink` is also true for junctions.
fn is_real_dir(m: &Metadata) -> bool {
    m.is_dir() && !m.file_type().is_symlink()
}

fn is_old_log(name: &str) -> bool {
    let n = name.to_lowercase();
    n == "dcs.log.old" || (n.starts_with("dcs.log-") && n.ends_with(".zip")) || (n.starts_with("dcs.") && (n.ends_with(".dmp") || n.ends_with(".crash")))
}

fn is_auto_track(name: &str) -> bool {
    let n = name.to_lowercase();
    let Some(stem) = n.strip_suffix(".trk") else { return false };
    let mut it = stem.rsplitn(3, '-');
    let digits = |s: Option<&str>, len: usize| s.is_some_and(|s| s.len() == len && s.bytes().all(|b| b.is_ascii_digit()));
    digits(it.next(), 6) && digits(it.next(), 8) && it.next().is_some_and(|s| !s.is_empty())
}

fn older_than(m: &Metadata, days: u64) -> bool {
    days == 0 || m.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|age| age > Duration::from_secs(days * 86400))
}

/// Calls `on_file` for every file to clean and `on_dir` for every subfolder after its files.
fn walk(dir: &Path, pick: Pick, days: u64, on_file: &mut dyn FnMut(&Path, u64), on_dir: &mut dyn FnMut(&Path)) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        if m.file_type().is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if m.is_dir() {
            if pick == Pick::All {
                walk(&p, pick, days, on_file, on_dir);
                on_dir(&p);
            }
        } else if m.is_file()
            && match pick {
                Pick::All => true,
                Pick::OldLogs => is_old_log(&name),
                Pick::AutoTracks => is_auto_track(&name) && older_than(&m, days),
            }
        {
            on_file(&p, m.len());
        }
    }
}

fn files(r: &Roots, id: &str, days: u64) -> Vec<(PathBuf, u64)> {
    let (pick, dirs) = places(r, id);
    let mut out = Vec::new();
    for d in dirs {
        walk(&d, pick, days, &mut |p, n| out.push((p.to_path_buf(), n)), &mut |_| {});
    }
    out
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    /// false = there is no such folder on this PC
    pub found: bool,
    pub size: u64,
}

#[derive(Serialize)]
pub struct Info {
    pub running: bool,
    pub items: Vec<Item>,
    /// size of the tracks for every age in TRACK_DAYS
    pub tracks: Vec<(u64, u64)>,
}

pub fn scan(r: &Roots) -> (Vec<Item>, Vec<(u64, u64)>) {
    let sum = |id: &str, days| files(r, id, days).iter().map(|f| f.1).sum::<u64>();
    let items = IDS.iter().map(|id| Item { id: id.to_string(), found: !places(r, id).1.is_empty(), size: sum(id, 0) }).collect();
    (items, TRACK_DAYS.iter().map(|d| (*d, sum("tracks", *d))).collect())
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Report {
    /// bytes removed for good
    pub freed: u64,
    /// bytes moved to the Recycle Bin
    pub binned: u64,
    /// files that are in use or could not be removed
    pub skipped: usize,
    /// the Recycle Bin does not work for this drive, so the tracks were left alone
    pub no_bin: bool,
}

/// `bin` moves one file to the Recycle Bin; `bin_ok` tells if the bin works in this folder.
pub fn clean(r: &Roots, ids: &[String], days: u64, bin_ok: &dyn Fn(&Path) -> bool, bin: &dyn Fn(&Path) -> bool) -> Report {
    let mut rep = Report::default();
    for id in IDS.iter().filter(|x| ids.iter().any(|i| i == *x)) {
        if *id == "tracks" {
            let list = files(r, id, days);
            let Some(dir) = list.first().and_then(|f| f.0.parent()) else { continue };
            if !bin_ok(dir) {
                rep.no_bin = true;
                continue;
            }
            for (p, n) in &list {
                if bin(p) { rep.binned += n } else { rep.skipped += 1 }
            }
            continue;
        }
        let (pick, dirs) = places(r, id);
        for d in dirs {
            let (mut freed, mut skipped) = (0, 0);
            // remove_dir only removes empty folders, so skipped files and links keep theirs
            walk(&d, pick, 0, &mut |p, n| if std::fs::remove_file(p).is_ok() { freed += n } else { skipped += 1 }, &mut |p| {
                let _ = std::fs::remove_dir(p);
            });
            rep.freed += freed;
            rep.skipped += skipped;
        }
    }
    rep
}

/// Windows deletes files for good when the bin is off or the drive has none, so try it on an own file first.
#[cfg(windows)]
pub fn bin_works(dir: &Path) -> bool {
    let name = format!("hyperwest-bin-test-{}.tmp", std::process::id());
    let p = dir.join(&name);
    if std::fs::write(&p, b"test").is_err() {
        return false;
    }
    if trash::delete(&p).is_err() {
        let _ = std::fs::remove_file(&p);
        return false;
    }
    let mine: Vec<_> = trash::os_limited::list().unwrap_or_default().into_iter().filter(|i| i.name.to_string_lossy().starts_with(name.trim_end_matches(".tmp"))).collect();
    let ok = !mine.is_empty();
    let _ = trash::os_limited::purge_all(mine);
    ok
}

#[cfg(windows)]
pub fn to_bin(p: &Path) -> bool {
    trash::delete(p).is_ok()
}

#[cfg(not(windows))]
pub fn bin_works(_: &Path) -> bool {
    false
}
#[cfg(not(windows))]
pub fn to_bin(_: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn put(p: PathBuf, n: usize) -> PathBuf {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, vec![b'x'; n]).unwrap();
        p
    }

    fn setup(name: &str) -> (Tmp, Roots) {
        let base = std::env::temp_dir().join(format!("hw-cleanup-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        for d in ["sg", "local", "low", "temp"] {
            fs::create_dir_all(base.join(d)).unwrap();
        }
        let r = Roots { sg: base.join("sg"), local: base.join("local"), local_low: base.join("low"), temp: base.join("temp"), protected: vec![base.join("sg")] };
        (Tmp(base), r)
    }

    fn all() -> Vec<String> {
        IDS.iter().map(|s| s.to_string()).collect()
    }

    /// moves the file aside instead of the Recycle Bin
    fn fake_bin(p: &Path) -> bool {
        fs::rename(p, p.with_extension("binned")).is_ok()
    }

    #[cfg(unix)]
    fn link_dir(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }
    /// a junction: needs no admin rights, this is what players use to move folders
    #[cfg(windows)]
    fn link_dir(target: &Path, link: &Path) {
        // mklink reads "/" in a path as a switch, so use "\\" only
        let win = |p: &Path| p.components().collect::<PathBuf>();
        let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(win(link)).arg(win(target)).status().unwrap().success();
        assert!(ok);
    }

    #[test]
    fn cleans_only_the_listed_files() {
        let (_t, r) = setup("basic");
        let gone = [
            put(r.sg.join("fxo/a.fxo"), 10),
            put(r.sg.join("metashaders2/sub/b.meta2"), 20),
            put(r.local.join("NVIDIA/DXCache/c.nvph"), 30),
            put(r.local.join("AMD/DxCache/a.bin"), 15),
            put(r.local_low.join("AMD/DxCache/b.bin"), 10),
            put(r.local.join("D3DSCache/x/d.lock"), 40),
            put(r.temp.join("DCS/e.ogg"), 50),
            put(r.temp.join("DCS.openbeta/f.png"), 60),
            put(r.sg.join("Logs/dcs.log-20261201-141313.zip"), 70),
            put(r.sg.join("Logs/dcs.20261223-045328.dmp"), 80),
            put(r.sg.join("Logs/dcs.20261223-045328.crash"), 5),
            put(r.sg.join("Logs/dcs.log.old"), 5),
        ];
        let track = put(r.sg.join("Tracks/Multiplayer/BSC_Caucasus_3.1.5-20261214-185408.trk"), 90);
        let kept = [
            put(r.sg.join("Logs/dcs.log"), 1),
            put(r.sg.join("Logs/LiteMap.log"), 1),
            put(r.sg.join("Logs/debrief.log"), 1),
            put(r.sg.join("Tracks/my flight.trk"), 1),
            put(r.sg.join("Tracks/Multiplayer/my best.trk"), 1),
            put(r.sg.join("Config/options.lua"), 1),
            put(r.sg.join("Config/Input/a.diff.lua"), 1),
            put(r.sg.join("Missions/m.miz"), 1),
            put(r.sg.join("Liveries/l.dds"), 1),
            put(r.sg.join("_Backups/b.lua"), 1),
            put(r.local.join("NVIDIA/GLCache/g"), 1),
            put(r.local.join("AMD/VkCache/v"), 1),
            put(r.local.join("AMD/CN/settings.db"), 1),
            put(r.local_low.join("NVIDIA/PerDriverVersion/DXCache/p"), 1),
            put(r.temp.join("other/o.tmp"), 1),
        ];
        let (items, tracks) = scan(&r);
        assert!(items.iter().all(|i| i.found));
        assert_eq!(items.iter().map(|i| i.size).collect::<Vec<_>>(), [30, 30, 25, 40, 110, 160, 90]);
        assert_eq!(tracks, [(7, 0), (30, 0), (0, 90)]);

        let rep = clean(&r, &all(), 0, &|_| true, &fake_bin);
        assert_eq!(rep, Report { freed: 395, binned: 90, skipped: 0, no_bin: false });
        assert!(gone.iter().all(|p| !p.exists()));
        assert!(!track.exists() && track.with_extension("binned").exists());
        assert!(kept.iter().all(|p| p.exists()));
        assert!(r.sg.join("fxo").is_dir() && r.temp.join("DCS").is_dir());
        assert!(!r.sg.join("metashaders2/sub").exists());
    }

    #[test]
    fn cleans_only_the_chosen_items() {
        let (_t, r) = setup("chosen");
        let a = put(r.sg.join("fxo/a.fxo"), 10);
        let b = put(r.temp.join("DCS/b.ogg"), 10);
        let rep = clean(&r, &["temp".into(), "../sg".into()], 0, &|_| true, &fake_bin);
        assert_eq!(rep.freed, 10);
        assert!(a.exists() && !b.exists());
    }

    #[test]
    fn new_tracks_stay_and_no_bin_means_no_delete() {
        let (_t, r) = setup("tracks");
        let dir = r.sg.join("Tracks/Multiplayer");
        let new = put(dir.join("server-20261223-184625.trk"), 5);
        let old = put(dir.join("server-20261201-162809.trk"), 7);
        let f = fs::File::options().write(true).open(&old).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(10 * 86400)).unwrap();
        drop(f);
        assert_eq!(scan(&r).1, [(7, 7), (30, 0), (0, 12)]);
        let rep = clean(&r, &all(), 7, &|_| false, &fake_bin);
        assert!(rep.no_bin && old.exists() && new.exists());
        let rep = clean(&r, &all(), 7, &|_| true, &fake_bin);
        assert_eq!(rep.binned, 7);
        assert!(!old.exists() && new.exists());
    }

    #[test]
    fn links_are_not_followed() {
        let (t, r) = setup("links");
        let outside = put(t.0.join("outside/important.miz"), 100);
        let dir = outside.parent().unwrap().to_path_buf();
        put(r.sg.join("fxo/a.fxo"), 10);
        link_dir(&dir, &r.sg.join("fxo/link"));
        fs::create_dir_all(r.sg.join("fxo/deep")).unwrap();
        link_dir(&dir, &r.sg.join("fxo/deep/link"));
        // the cache folder itself, or its parent, is a link
        link_dir(&dir, &r.sg.join("metashaders2"));
        link_dir(&dir, &r.temp.join("DCS"));
        put(t.0.join("nv/DXCache/x"), 100);
        link_dir(&t.0.join("nv"), &r.local.join("NVIDIA"));
        let (items, _) = scan(&r);
        assert_eq!(items[0].size, 10);
        assert!(!items[1].found && !items[4].found);
        let rep = clean(&r, &all(), 0, &|_| true, &fake_bin);
        assert_eq!(rep.freed, 10);
        assert!(outside.exists() && t.0.join("nv/DXCache/x").exists());
        assert!(fs::symlink_metadata(r.sg.join("fxo/link")).is_ok());
    }

    #[test]
    fn moved_saved_games_work() {
        let (t, mut r) = setup("moved");
        let real = t.0.join("other drive/Saved Games/DCS.openbeta");
        let a = put(real.join("fxo/a.fxo"), 10);
        let keep = put(real.join("Config/options.lua"), 1);
        link_dir(&real, &t.0.join("moved"));
        r.sg = t.0.join("moved");
        assert_eq!(clean(&r, &all(), 0, &|_| true, &fake_bin).freed, 10);
        assert!(!a.exists() && keep.exists());
    }

    #[test]
    fn empty_or_nested_settings_are_safe() {
        let (_t, mut r) = setup("nested");
        // Saved Games inside a cache folder: that cache folder is not cleaned
        let a = put(r.temp.join("DCS/Saved/Config/options.lua"), 10);
        r.sg = r.temp.join("DCS/Saved");
        r.protected = vec![r.sg.clone()];
        assert_eq!(clean(&r, &all(), 0, &|_| true, &fake_bin).freed, 0);
        assert!(a.exists());
        let empty = Roots { sg: PathBuf::new(), local: PathBuf::new(), local_low: PathBuf::new(), temp: PathBuf::new(), protected: vec![PathBuf::new()] };
        assert!(scan(&empty).0.iter().all(|i| !i.found));
    }

    #[cfg(windows)]
    #[test]
    fn busy_files_are_skipped() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_t, r) = setup("busy");
        let p = put(r.sg.join("fxo/a.fxo"), 10);
        let _open = fs::File::options().read(true).share_mode(1).open(&p).unwrap();
        assert_eq!(clean(&r, &all(), 0, &|_| true, &fake_bin), Report { skipped: 1, ..Default::default() });
        assert!(p.exists());
    }

    #[cfg(windows)]
    #[test]
    fn recycle_bin_keeps_the_track() {
        let (_t, r) = setup("bin");
        let p = put(r.sg.join("Tracks/Multiplayer/hwtest-20261201-162809.trk"), 10);
        let rep = clean(&r, &all(), 0, &bin_works, &to_bin);
        assert_eq!(rep, Report { binned: 10, ..Default::default() });
        assert!(!p.exists());
        let mine: Vec<_> = trash::os_limited::list().unwrap().into_iter().filter(|i| i.name.to_string_lossy().starts_with("hwtest-20261201")).collect();
        assert!(!mine.is_empty());
        trash::os_limited::purge_all(mine).unwrap();
    }
}
