//! Safe installs: copies of everything a mod may change, taken right before the change and put back if it fails.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Folders of the game itself in Saved Games: never touched as a whole.
const GAME: [&str; 22] = [
    "config", "data", "downloads", "dtc", "fxo", "input", "kneeboard", "liveries", "logs", "metashaders2", "missioneditor", "missions",
    "mods", "movies", "music", "screenshots", "scripts", "snapshots", "sounds", "staticstemplate", "tracks", "_backups",
];

/// A path from the catalog may point only to something inside DCS or Saved Games: never to the folders of the game themselves,
/// never outside of them. ("DCS:Mods\aircraft\X\devices.lua" and a mod's own "SG:LiteMap" are fine, "SG:Mods" or "DCS:..\x" is not.)
pub fn path_ok(s: &str) -> bool {
    let (rest, saved) = match (s.strip_prefix("DCS:"), s.strip_prefix("SG:")) {
        (Some(r), _) => (r, false),
        (_, Some(r)) => (r, true),
        _ => return false,
    };
    let parts: Vec<&str> = rest.split(['\\', '/']).collect();
    // Windows drops dots and spaces at the end of a name: "Mods." is "Mods"
    let named = parts.iter().all(|p| !p.is_empty() && !p.ends_with(['.', ' ']) && !p.contains([':', '*', '?']));
    named && (parts.len() >= 2 || saved && !GAME.contains(&parts[0].to_lowercase().as_str()))
}

fn is_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false)
}
fn is_there(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}
fn say(p: &Path, e: std::io::Error) -> String {
    format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy())
}
fn with_ext(p: &Path, ext: &str) -> PathBuf {
    let mut n = p.file_name().unwrap_or_default().to_os_string();
    n.push(ext);
    p.with_file_name(n)
}

pub fn remove(p: &Path) -> Result<(), String> {
    if !is_there(p) {
        return Ok(());
    }
    let r = if is_dir(p) { fs::remove_dir_all(p) } else { fs::remove_file(p) };
    r.map_err(|e| say(p, e))
}

pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    if !from.is_dir() {
        return fs::copy(from, to).map(|_| ()).map_err(|e| say(from, e));
    }
    fs::create_dir_all(to).map_err(|e| say(to, e))?;
    for e in fs::read_dir(from).map_err(|e| say(from, e))? {
        let e = e.map_err(|e| say(from, e))?;
        copy(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(())
}

/// sha256 of every file under `p` ("" = `p` is a file itself).
fn sums(p: &Path, rel: &str, out: &mut BTreeMap<String, String>) -> Result<(), String> {
    if !p.is_dir() {
        out.insert(rel.into(), crate::net::sha(&fs::read(p).map_err(|e| say(p, e))?));
        return Ok(());
    }
    for e in fs::read_dir(p).map_err(|e| say(p, e))? {
        let e = e.map_err(|e| say(p, e))?;
        sums(&e.path(), &format!("{rel}/{}", e.file_name().to_string_lossy()), out)?;
    }
    Ok(())
}

/// What the copies are, on disk next to them: with it an install cut off by a power failure is taken back at the next start.
#[derive(Serialize, Deserialize)]
struct Plan {
    /// the DCS it was made on: files of an older game are never put into a new one
    mark: String,
    /// where it was, and was there anything
    items: Vec<(PathBuf, bool)>,
    sums: Vec<BTreeMap<String, String>>,
}
const PLAN: &str = "plan.json";
/// copies are being made: without a plan next to it nothing in the game was touched yet
const HALF: &str = "started";

#[derive(Debug, PartialEq)]
pub enum Back {
    Nothing,
    Done,
    /// copies of another DCS, or damaged: put aside
    Old,
    Failed(String),
}

/// Takes back an install that was cut off in the middle. `dir`: where its copies are.
pub fn recover(dir: &Path, mark: &str) -> Back {
    if !dir.join(PLAN).is_file() {
        if dir.join(HALF).is_file() {
            let _ = remove(dir);
        }
        return Back::Nothing;
    }
    let plan = fs::read(dir.join(PLAN)).ok().and_then(|b| serde_json::from_slice::<Plan>(&b).ok());
    let whole = |p: &Plan| {
        p.mark == mark && p.items.len() == p.sums.len()
            && p.items.iter().zip(&p.sums).enumerate().all(|(i, ((_, was), want))| {
                let mut now = BTreeMap::new();
                !was || sums(&dir.join(i.to_string()), "", &mut now).is_ok() && now == *want
            })
    };
    let Some(plan) = plan.filter(whole) else {
        set_aside(dir);
        return Back::Old;
    };
    let items = plan.items.into_iter().enumerate().map(|(i, (p, was))| (p, was.then(|| dir.join(i.to_string())))).collect();
    let snap = Snapshot { dir: dir.to_path_buf(), items };
    match snap.restore() {
        Ok(()) => {
            snap.forget();
            Back::Done
        }
        Err(e) => Back::Failed(e),
    }
}

/// These copies are not put back by themselves any more, they only stay on disk. The first of them are the good ones.
pub fn set_aside(dir: &Path) {
    let kept = with_ext(dir, ".kept");
    if is_there(&kept) || fs::rename(dir, &kept).is_err() {
        let _ = fs::remove_file(dir.join(PLAN));
    }
}

/// Copies of files and folders as they were before the change. `None` = there was nothing at this path.
pub struct Snapshot {
    dir: PathBuf,
    items: Vec<(PathBuf, Option<PathBuf>)>,
}

impl Snapshot {
    /// Copies everything into `dir`. On an error nothing in the game was changed yet, so the install just does not start.
    pub fn take(dir: &Path, paths: &[PathBuf], mark: &str) -> Result<Snapshot, String> {
        // copies left by a failed restore or a closed launcher are the only good ones: the first of them stay
        let kept = with_ext(dir, ".kept");
        let half = dir.join(HALF).is_file() && !dir.join(PLAN).is_file();
        if is_there(dir) && !half && !is_there(&kept) {
            fs::rename(dir, &kept).map_err(|e| say(dir, e))?;
        }
        remove(dir)?;
        fs::create_dir_all(dir).map_err(|e| say(dir, e))?;
        fs::write(dir.join(HALF), "").map_err(|e| say(dir, e))?;
        let mut snap = Snapshot { dir: dir.to_path_buf(), items: Vec::new() };
        let mut plan = Plan { mark: mark.into(), items: Vec::new(), sums: Vec::new() };
        for (i, p) in paths.iter().enumerate() {
            let to = dir.join(i.to_string());
            if !is_there(p) {
                snap.items.push((p.clone(), None));
                plan.items.push((p.clone(), false));
                plan.sums.push(BTreeMap::new());
                continue;
            }
            match copy_checked(p, &to) {
                Ok(s) => plan.sums.push(s),
                Err(e) => {
                    snap.forget();
                    return Err(e);
                }
            }
            snap.items.push((p.clone(), Some(to)));
            plan.items.push((p.clone(), true));
        }
        let text = serde_json::to_vec(&plan).map_err(|e| e.to_string());
        if let Err(e) = text.and_then(|t| crate::state::write_safe(&dir.join(PLAN), &t)) {
            snap.forget();
            return Err(e);
        }
        Ok(snap)
    }

    /// Puts everything back. Goes on after an error, so as much as possible is restored; the copies then stay on disk.
    pub fn restore(&self) -> Result<(), String> {
        let mut bad = Vec::new();
        for (p, copy_of) in &self.items {
            let r = match copy_of {
                None => remove(p),
                Some(c) => put_back(c, p),
            };
            if let Err(e) = r {
                bad.push(e);
            }
        }
        if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
    }

    pub fn forget(&self) {
        let _ = fs::remove_file(self.dir.join(PLAN)); // first: half of the copies must never be put back
        let _ = remove(&self.dir);
    }
}

/// A copy that is read again and compared: a bad one is worse than none.
fn copy_checked(from: &Path, to: &Path) -> Result<BTreeMap<String, String>, String> {
    copy(from, to)?;
    if to.is_file() {
        // a file of the game itself: on the disk for sure before the game is touched
        let _ = fs::OpenOptions::new().write(true).open(to).and_then(|f| f.sync_all());
    }
    let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
    sums(from, "", &mut a)?;
    sums(to, "", &mut b)?;
    if a == b { Ok(a) } else { Err(say(from, std::io::Error::other("the copy is not the same"))) }
}

// The copy is first made next to its place and then renamed. A new file also never writes through a hard link:
// DCS keeps equal files of several aircraft as one file.
fn put_back(from: &Path, to: &Path) -> Result<(), String> {
    if !is_dir(from) && !is_dir(to) && fs::read(from).ok() == fs::read(to).ok() && is_there(to) {
        return Ok(());
    }
    if let Some(up) = to.parent() {
        fs::create_dir_all(up).map_err(|e| say(up, e))?;
    }
    let tmp = with_ext(to, ".hwtmp");
    remove(&tmp)?;
    if let Err(e) = copy(from, &tmp) {
        let _ = remove(&tmp);
        return Err(e);
    }
    remove(to)?;
    fs::rename(&tmp, to).map_err(|e| say(to, e))
}

/// A big folder (map pieces) set aside by its name while an uninstaller runs, so it is neither deleted nor made again.
pub struct Hold(Vec<PathBuf>);

impl Hold {
    pub fn new(paths: Vec<PathBuf>) -> Hold {
        for p in &paths {
            if is_there(p) && !is_there(&with_ext(p, KEEP)) {
                let _ = fs::rename(p, with_ext(p, KEEP));
            }
        }
        Hold(paths)
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        self.0.iter().for_each(|p| unhold(p));
    }
}

const KEEP: &str = ".hwkeep";

/// Gives the folder its name back (also after the launcher was closed in the middle).
pub fn unhold(p: &Path) {
    let k = with_ext(p, KEEP);
    if is_there(&k) && !is_there(p) {
        let _ = fs::rename(&k, p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Tmp {
            let d = std::env::temp_dir().join(format!("hw-safe-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
        fn put(&self, p: &str, text: &str) -> PathBuf {
            let p = self.0.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            p
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_deep_paths_inside_the_game() {
        for good in ["DCS:Mods\\aircraft\\Su-27\\x.lua", "SG:Scripts\\Export.lua", "SG:LiteMap"] {
            assert!(path_ok(good), "{good}");
        }
        for bad in ["", "DCS:", "SG:Mods", "SG:mods.", "SG:..", "SG:MISSIONS", "DCS:LiteMap", "SG:Mods\\", "DCS:..\\x", "DCS:Mods\\..\\..\\Windows", "C:\\Windows\\x", "MOD:a\\b", "SG:\\a\\b", "DCS:a\\C:\\b"] {
            assert!(!path_ok(bad), "{bad}");
        }
    }

    #[test]
    fn failed_install_is_taken_back() {
        let t = Tmp::new("back");
        let lua = t.put("dcs/devices.lua", "old");
        let same = t.put("dcs/same.lua", "same");
        let gone = t.put("dcs/gone.lua", "gone");
        let old = t.put("dcs/Mod/sub/a.lua", "v1");
        let other = t.put("dcs/Other/b.lua", "other mod");
        let (dir, new) = (t.0.join("dcs/Mod"), t.0.join("dcs/New"));
        let s = Snapshot::take(&t.0.join("snap"), &[lua.clone(), same.clone(), gone.clone(), dir.clone(), new.clone()], "").unwrap();

        fs::write(&lua, "broken").unwrap();
        fs::remove_file(&gone).unwrap();
        fs::write(&old, "v2").unwrap();
        t.put("dcs/Mod/extra.lua", "x");
        t.put("dcs/New/c.lua", "x");
        s.restore().unwrap();

        assert_eq!(fs::read_to_string(&lua).unwrap(), "old");
        assert_eq!(fs::read_to_string(&same).unwrap(), "same");
        assert_eq!(fs::read_to_string(&gone).unwrap(), "gone");
        assert_eq!(fs::read_to_string(&old).unwrap(), "v1");
        assert!(!dir.join("extra.lua").exists() && !new.exists());
        assert_eq!(fs::read_to_string(&other).unwrap(), "other mod");
        s.forget();
        assert!(!t.0.join("snap").exists());
    }

    #[test]
    fn restore_does_not_write_through_a_hard_link() {
        let t = Tmp::new("link");
        let a = t.put("a.lua", "old");
        let s = Snapshot::take(&t.0.join("snap"), &[a.clone()], "").unwrap();
        fs::write(&a, "new").unwrap();
        let b = t.0.join("b.lua"); // the file of another aircraft
        fs::hard_link(&a, &b).unwrap();
        s.restore().unwrap();
        assert_eq!(fs::read_to_string(&a).unwrap(), "old");
        assert_eq!(fs::read_to_string(&b).unwrap(), "new");
    }

    #[test]
    fn copies_of_a_failed_restore_are_not_lost() {
        let t = Tmp::new("kept");
        let (a, dir) = (t.put("a.lua", "good"), t.0.join("snap"));
        Snapshot::take(&dir, &[a.clone()], "").unwrap();
        for text in ["broken", "broken again"] {
            fs::write(&a, text).unwrap();
            Snapshot::take(&dir, &[a.clone()], "").unwrap();
        }
        assert_eq!(fs::read_to_string(t.0.join("snap.kept/0")).unwrap(), "good");
        assert_eq!(fs::read_to_string(dir.join("0")).unwrap(), "broken again");
    }

    #[test]
    fn held_folder_survives_an_uninstaller() {
        let t = Tmp::new("hold");
        let f = t.put("sat/Caucasus/index.lua", "map");
        let dir = t.0.join("sat");
        {
            let _h = Hold::new(vec![dir.clone(), t.0.join("nothing")]);
            assert!(!dir.exists()); // the uninstaller finds nothing to delete
        }
        assert_eq!(fs::read_to_string(&f).unwrap(), "map");
        // closed in the middle: the next start gives the name back
        fs::rename(&dir, t.0.join("sat.hwkeep")).unwrap();
        unhold(&dir);
        assert!(f.exists());
    }

    #[test]
    fn an_install_cut_off_in_the_middle_is_taken_back_at_the_next_start() {
        let t = Tmp::new("cut");
        let (lua, new, dir) = (t.put("dcs/devices.lua", "old"), t.0.join("dcs/New"), t.0.join("snap"));
        let cut = || {
            fs::write(&lua, "old").unwrap();
            std::mem::forget(Snapshot::take(&dir, &[lua.clone(), new.clone()], "dcs 1").unwrap());
            fs::write(&lua, "hal").unwrap();
            t.put("dcs/New/c.lua", "x");
        };
        cut();
        assert_eq!(recover(&dir, "dcs 1"), Back::Done);
        assert!(fs::read_to_string(&lua).unwrap() == "old" && !new.exists() && !dir.exists());
        assert_eq!(recover(&dir, "dcs 1"), Back::Nothing);

        // DCS was updated since then: its new files stay
        cut();
        assert_eq!(recover(&dir, "dcs 2"), Back::Old);
        assert_eq!(fs::read_to_string(&lua).unwrap(), "hal");
        assert!(!dir.exists() && t.0.join("snap.kept/0").exists());

        // a damaged copy is not put back, and the good ones put aside before are not lost
        cut();
        fs::write(dir.join("0"), "").unwrap();
        assert_eq!(recover(&dir, "dcs 1"), Back::Old);
        assert_eq!((fs::read_to_string(&lua).unwrap(), recover(&dir, "dcs 1")), ("hal".into(), Back::Nothing));
        assert_eq!(fs::read_to_string(t.0.join("snap.kept/0")).unwrap(), "old");

        // cut off while the copies were being made: nothing was touched
        fs::write(&lua, "now").unwrap();
        drop(Snapshot::take(&dir, &[lua.clone()], "dcs 1").unwrap());
        fs::remove_file(dir.join(PLAN)).unwrap();
        assert_eq!(recover(&dir, "dcs 1"), Back::Nothing);
        assert!(!dir.exists() && fs::read_to_string(&lua).unwrap() == "now");
    }
}
