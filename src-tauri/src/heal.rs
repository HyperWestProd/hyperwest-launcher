//! The healer: looks for everything that is known to break installs, repairs what it can, and packs a report when it cannot.
//! The steps are asked for one by one by the window (ui/heal.js), which also has the texts of every finding.
use crate::catalog::{self, Catalog, Mod};
use crate::{env, net, paths, reason, safe, state, Ctx};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// One thing that is wrong. `fix`: "auto" = the launcher repairs it itself, "open" = one button of the player, "you" = only advice, "note" = for the report.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub id: String,
    pub fix: String,
    /// name of a file, a mod or a drive for the text
    #[serde(default)]
    pub arg: String,
    /// the mod to install again
    #[serde(default)]
    pub mod_id: String,
}

fn found(id: &str, fix: &str, arg: impl Into<String>, mod_id: &str) -> Finding {
    Finding { id: id.into(), fix: fix.into(), arg: arg.into(), mod_id: mod_id.into() }
}

pub struct Look<'a> {
    pub ctx: &'a Ctx,
    pub cat: &'a Catalog,
    pub st: &'a state::State,
    pub s: &'a state::Settings,
    /// mods the player has just failed to install
    pub ids: &'a [String],
}

impl Look<'_> {
    /// Mods the player has or wanted to have, in the order of installs.
    fn mine(&self) -> Vec<&Mod> {
        let mut v: Vec<&Mod> = self.cat.mods.iter().filter(|m| m.enabled && (self.ids.contains(&m.id) || self.has(m))).filter(|m| self.plane(m)).collect();
        v.sort_by_key(|m| crate::turn(m));
        v
    }
    fn has(&self, m: &Mod) -> bool {
        self.st.installed.contains_key(&m.id) || m.detect.present.iter().any(|p| self.ctx.resolve(p, m).exists())
    }
    fn plane(&self, m: &Mod) -> bool {
        self.cat.modules.iter().find(|x| x.id == m.module).is_none_or(|x| x.check.is_empty() || self.ctx.dcs.join(&x.check).is_dir())
    }
    fn steam(&self) -> bool {
        self.ctx.dcs.to_string_lossy().to_lowercase().contains("steamapps")
    }

    /// The game is closed, the folders are right and are the ones the player really flies with.
    pub fn places(&self) -> Vec<Finding> {
        let mut v = Vec::new();
        if env::dcs_running() {
            v.push(found("dcs_on", "open", "", ""));
        } else if env::running("M29Web.exe") {
            v.push(found("web_on", "auto", "", ""));
        }
        if paths::check(self.s).any() {
            v.push(found("folders", "open", "", ""));
            return v;
        }
        let all = paths::find_all();
        v.extend(other_place(self.s, &all));
        v
    }

    /// Room on the drives, files that cannot be written, PowerShell that is forbidden.
    pub fn computer(&self) -> Vec<Finding> {
        let mut v = Vec::new();
        let mods = self.s.mods_dir();
        let mut drives: Vec<String> = Vec::new();
        for p in [&self.ctx.dcs, &self.ctx.sg, &mods] {
            let d: String = p.to_string_lossy().chars().take(2).collect::<String>().to_uppercase();
            if !drives.contains(&d) {
                if env::free_space(p).is_some_and(|b| b < 3 << 30) {
                    v.push(found("disk", "open", d.clone(), ""));
                }
                drives.push(d);
            }
        }
        let locked: Vec<String> = self.read_only().iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).collect();
        if let Some(name) = locked.first() {
            v.push(found("read_only", "auto", name.clone(), ""));
        }
        match crate::try_powershell(&[self.ctx.sg.clone(), self.ctx.dcs.join("Mods"), mods]) {
            Err(_) => v.push(found("no_ps", "you", "", "")),
            Ok(bad) if !bad.is_empty() => {
                let names = ["Saved Games", "DCS", "HyperWest Mods"];
                v.push(found("no_write", "open", bad.iter().filter_map(|i| names.get(*i)).copied().collect::<Vec<_>>().join(", "), ""));
            }
            Ok(_) => {}
        }
        v
    }

    fn read_only(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.mine().iter().flat_map(|m| m.guarded().into_iter().map(|p| self.ctx.resolve(&p, m)).collect::<Vec<_>>()).filter(|p| fs::metadata(p).is_ok_and(|x| x.is_file() && x.permissions().readonly())).collect();
        v.sort();
        v.dedup();
        v
    }

    /// Files of the game itself the mods are put into.
    pub fn game(&self) -> Vec<Finding> {
        let mut v: Vec<Finding> = Vec::new();
        for m in self.mine() {
            if let Some(file) = crate::lost_game_file(self.ctx, self.cat, m) {
                let f = found(if self.steam() { "game_steam" } else { "game_files" }, "open", file, "");
                if !v.contains(&f) {
                    v.push(f);
                }
            }
        }
        v
    }

    /// Downloaded files, and the mods in the game: each one is named once, with the worst that is wrong with it.
    pub fn mods(&self) -> Vec<Finding> {
        let mut v = Vec::new();
        for m in self.mine() {
            // without its game files it cannot be installed, that is told by another step
            if crate::lost_game_file(self.ctx, self.cat, m).is_some() {
                continue;
            }
            let (works, title) = (crate::whole(self.ctx, self.st, m), crate::title_of(self.cat, &m.id));
            let rec = self.st.installed.get(&m.id);
            let pack = net::package_dir(&m.id, &m.version);
            let lost = Some(&pack).filter(|d| net::is_ready(d)).and_then(|d| net::damaged(d));
            // the iPad under the bombs is not there (one that is there but broken or old has been named above, it is installed before them)
            let alone = m.needs.as_ref().filter(|l| !crate::link_holds(self.ctx, self.cat, self.st, l));
            if let Some(l) = alone.filter(|l| !v.iter().any(|f: &Finding| f.mod_id == l.id)) {
                v.push(found("need", "auto", crate::title_of(self.cat, &l.id), &l.id));
            }
            if !works || (alone.is_some() && self.ids.contains(&m.id)) {
                v.push(found(if lost.is_some() { "pack" } else if self.has(m) { "broken" } else { "failed" }, "auto", title, &m.id));
            } else if rec.is_some_and(|r| r.version != m.version) {
                v.push(found("old", "auto", title, &m.id));
            } else if lost.is_some() {
                v.push(found("pack", "auto", title, &m.id));
            }
        }
        v
    }

    /// Our server answers, when something has to be downloaded.
    pub fn internet(&self) -> Vec<Finding> {
        match net::check_key(&net::key()) {
            Ok(true) => vec![],
            Ok(false) => vec![found("key", "open", "", "")],
            Err(_) => vec![found("offline", "you", "", "")],
        }
    }

    /// What the game itself wrote about our mods in the last flight.
    pub fn logs(&self) -> Vec<Finding> {
        let log = scrap(&self.ctx.sg.join("Logs").join("dcs.log"));
        let mine = self.mine();
        let names = own_names(&mine);
        log_errors(&log, &names).first().map(|_| found("log", "note", "", "")).into_iter().collect()
    }

    /// Repairs that are not an install of a mod.
    pub fn repair(&self, id: &str) -> Result<(), String> {
        match id {
            "web_on" => env::stop("M29Web.exe"),
            "dcs_on" => env::stop("DCS.exe").and_then(|_| env::stop("DCS_mt.exe")),
            "read_only" => {
                for p in self.read_only() {
                    let mut x = fs::metadata(&p).map_err(|e| e.to_string())?.permissions();
                    #[allow(clippy::permissions_set_readonly_false)]
                    x.set_readonly(false);
                    fs::set_permissions(&p, x).map_err(|e| reason::hide_paths(&format!("{}: {e}", p.display())))?;
                }
                Ok(())
            }
            _ => Err("?".into()),
        }
    }
}

/// The player flies with another DCS or another Saved Games than the launcher knows: the mods are there, but not in the game.
fn other_place(s: &state::Settings, all: &paths::FoundAll) -> Option<Finding> {
    let newest = |v: &[paths::Found], now: &str| {
        let used = |p: &str| v.iter().find(|f| paths::same(Path::new(&f.path), Path::new(p))).map_or(0, |f| f.used);
        let top = v.iter().max_by_key(|f| f.used).filter(|f| f.used > 0)?;
        // a day: who keeps two games and flies both is not told at every scan
        (!paths::same(Path::new(&top.path), Path::new(now)) && top.used > used(now) + 86_400).then(|| top.path.clone())
    };
    let other = newest(&all.saved_games, &s.saved_games).or_else(|| newest(&all.dcs_path, &s.dcs_path))?;
    Some(found("other_place", "open", reason::hide_user(&other, &me_ref(&me())), ""))
}

// ------------------------------------------------------------------ logs

const MB: u64 = 1 << 20;

/// The beginning and the end of a text file: a log of a long evening may be huge.
fn scrap(p: &Path) -> String {
    let read = || -> std::io::Result<String> {
        let mut f = fs::File::open(p)?;
        let len = f.metadata()?.len();
        let mut b = Vec::new();
        if len <= 3 * MB {
            f.read_to_end(&mut b)?;
            return Ok(String::from_utf8_lossy(&b).to_string());
        }
        (&mut f).take(MB / 2).read_to_end(&mut b)?;
        let mut out = String::from_utf8_lossy(&b).to_string();
        out.push_str("\r\n... cut ...\r\n");
        f.seek(SeekFrom::Start(len - 2 * MB))?;
        b.clear();
        f.take(2 * MB).read_to_end(&mut b)?;
        out.push_str(&String::from_utf8_lossy(&b));
        Ok(out)
    };
    read().unwrap_or_default()
}

/// Names of the folders and files our mods put into the game.
fn own_names(mods: &[&Mod]) -> Vec<String> {
    let mut v: Vec<String> = mods.iter().flat_map(|m| m.detect.present.iter().chain(&m.guard).filter(|p| p.starts_with("SG:") || p.contains("\\Cockpit\\Scripts\\")).filter_map(|p| p.rsplit(['\\', '/', ':']).next()).map(|n| n.trim_end_matches(".lua").to_lowercase()).collect::<Vec<_>>()).collect();
    v.retain(|n| n.len() > 5 && !["export", "default", "devices", "device_init", "mainpanel_init", "mig-29a", "mig-29g", "mig-29s"].contains(&n.as_str()));
    v.sort();
    v.dedup();
    v
}

fn log_errors(log: &str, names: &[String]) -> Vec<String> {
    log.lines()
        .filter(|l| l.contains("ERROR") || l.contains("ALERT"))
        .filter(|l| { let l = l.to_lowercase(); names.iter().any(|n| l.contains(n.as_str())) })
        .take(200)
        .map(String::from)
        .collect()
}

/// Everything the installers say, kept on disk for the report. Folders are cut out, as on the screen.
pub fn journal(line: &str) {
    let p = state::dir().join("launcher.log");
    if fs::metadata(&p).is_ok_and(|m| m.len() > MB / 2) {
        let _ = fs::rename(&p, state::dir().join("launcher.old.log"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{} {}", stamp(state::now()), reason::hide_paths(line.trim_end()));
    }
}

/// Seconds since 1970 -> "2027-01-02 01:39:04" (UTC).
fn stamp(t: u64) -> String {
    let (d, s) = ((t / 86_400) as i64 + 719_468, t % 86_400);
    let era = d / 146_097;
    let doe = d - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60)
}

// ------------------------------------------------------------------ report

fn me() -> [String; 2] {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    [std::env::var("USERNAME").unwrap_or_default(), home.rsplit('\\').next().unwrap_or("").to_string()]
}
fn me_ref(v: &[String; 2]) -> [&str; 2] {
    [&v[0], &v[1]]
}

fn state_of(p: &Path) -> String {
    match fs::metadata(p) {
        Err(_) => "no".into(),
        Ok(m) if m.is_dir() => "folder".into(),
        Ok(m) => format!("{} bytes{}", m.len(), if m.permissions().readonly() { ", read only" } else { "" }),
    }
}

fn names_in(p: &Path) -> String {
    let mut v: Vec<String> = fs::read_dir(p).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    v.sort();
    v.join(", ")
}

/// Logs of the last crashes: DCS packs each into Logs\dcs.log-<date>.zip.
fn crashes(logs: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, PathBuf)> = fs::read_dir(logs).map(|r| r.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path())).collect()).unwrap_or_default();
    v.retain(|(n, _)| n.starts_with("dcs.log-") && n.ends_with(".zip"));
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter()
        .take(3)
        .map(|(n, p)| {
            let text = || -> Option<String> {
                let mut z = zip::ZipArchive::new(fs::File::open(&p).ok()?).ok()?;
                let i = (0..z.len()).find(|i| z.by_index(*i).is_ok_and(|f| { let n = f.name().to_lowercase(); n.ends_with(".log") || n.ends_with(".crash") }))?;
                let mut b = Vec::new();
                z.by_index(i).ok()?.take(64 * MB).read_to_end(&mut b).ok()?;
                Some(String::from_utf8_lossy(&b[b.len().saturating_sub(MB as usize)..]).to_string())
            };
            (format!("crash {}.txt", n.trim_end_matches(".zip")), text().unwrap_or_default())
        })
        .collect()
}

/// `text`: what the window knows (versions, the error, what was tried).
pub fn report(l: &Look, text: &str, to: &Path) -> Result<(), String> {
    let (sg, mine) = (&l.ctx.sg, l.mine());
    let logs = sg.join("Logs");
    let dcs_log = scrap(&logs.join("dcs.log"));
    let mut r = format!("HyperWest Launcher report, {} UTC\r\n\r\n{}\r\n", stamp(state::now()), text.trim());
    for m in &mine {
        let pack = net::package_dir(&m.id, &m.version);
        let have = if net::is_ready(&pack) { net::damaged(&pack).map_or("whole".into(), |f| format!("damaged: {f}")) } else { "not downloaded".into() };
        r.push_str(&format!("\r\n== {} {} | installed: {} | works: {} | download: {have}\r\n", m.id, m.version, l.st.installed.get(&m.id).map_or("-", |x| &x.version), crate::works(l.ctx, m)));
        for p in m.guarded() {
            let tail: Vec<&str> = p.split('\\').collect();
            r.push_str(&format!("  {}: {}\r\n", tail[tail.len().saturating_sub(2)..].join("/"), state_of(&l.ctx.resolve(&p, m))));
        }
        if let Some(f) = l.st.installed.get(&m.id).and_then(|x| crate::proof::lost(l.ctx, m, &x.version)) {
            r.push_str(&format!("  gone since the install: {f}\r\n"));
        }
        for c in &m.detect.ok {
            r.push_str(&format!("  check {}: {}\r\n", c.file.rsplit('\\').next().unwrap_or(""), if crate::check_passes(l.ctx, m, c) { "ok" } else { "FAILED" }));
        }
    }
    r.push_str("\r\n== What else is in Saved Games\r\n");
    for d in ["Mods\\tech", "Mods\\aircraft", "Mods\\Services", "Scripts", "Scripts\\Hooks"] {
        r.push_str(&format!("  {d}: {}\r\n", names_in(&d.split('\\').fold(sg.clone(), |p, x| p.join(x)))));
    }
    r.push_str(&format!("\r\n== Errors of our mods in dcs.log\r\n{}\r\n", log_errors(&dcs_log, &own_names(&mine)).join("\r\n")));

    let mut files = vec![("report.txt".to_string(), r), ("dcs.log".into(), dcs_log), ("dcs.log.old".into(), scrap(&logs.join("dcs.log.old"))), ("Export.lua".into(), scrap(&sg.join("Scripts").join("Export.lua")))];
    files.extend(["launcher.log", "launcher.old.log"].map(|n| (n.to_string(), scrap(&state::dir().join(n)))));
    files.push(("LiteMap.log".into(), scrap(&logs.join("LiteMap.log"))));
    for d in fs::read_dir(sg).map(|r| r.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default() {
        let n = d.file_name().unwrap_or_default().to_string_lossy().to_string();
        if n.to_lowercase().ends_with("tablet") {
            files.extend(["tablet.log", "web.log"].map(|f| (format!("{n} {f}"), scrap(&d.join(f)))));
        }
    }
    files.extend(crashes(&logs));

    let who = me();
    let pack = || -> Result<Vec<u8>, String> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in files.iter().filter(|(_, t)| !t.is_empty()) {
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).map_err(|e| e.to_string())?;
            z.write_all(reason::scrub(text, &me_ref(&who)).as_bytes()).map_err(|e| e.to_string())?;
        }
        Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
    };
    fs::write(to, pack()?).map_err(|e| reason::hide_paths(&format!("{}: {e}", to.display())))
}

/// A mod that failed or is broken: if a plain install does not help, it is taken off completely, downloaded again and put in as new.
pub fn deep_install(first: impl Fn() -> Result<(), String>, remove: impl Fn() -> Result<(), String>, fetch: impl Fn() -> Result<(), String>) -> Result<(), String> {
    let why = match first() {
        Ok(()) => return Ok(()),
        Err(e) if e == net::KEY_REQUIRED => return Err(e),
        Err(e) => e,
    };
    // without a fresh copy the mod is not taken off: there would be nothing to put back
    if let Err(e) = fetch() {
        return Err(if e == net::KEY_REQUIRED { e } else { why });
    }
    let _ = remove();
    first()
}

/// Opens what the player has to use. Only these, nothing else can be asked for.
pub fn open(what: &str, dcs: &Path) -> Result<(), String> {
    let url = match what {
        "game_steam" => "steam://validate/223750",
        "no_write" => "windowsdefender://ransomwareprotection",
        "defender" => "windowsdefender://threat",
        "game_files" => {
            let exe = dcs.join("bin").join("DCS_updater.exe");
            return std::process::Command::new(&exe).arg("repair").current_dir(dcs).spawn().map(|_| ()).map_err(|e| reason::hide_paths(&e.to_string()));
        }
        _ => return Err("?".into()),
    };
    env::hidden(std::process::Command::new("explorer.exe").arg(url)).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn tidy(l: &Look) {
    for m in l.mine() {
        m.shared.iter().filter(|p| safe::path_ok(p)).for_each(|p| safe::unhold(&l.ctx.resolve(p, m)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn dates_are_right() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00");
        assert_eq!(stamp(1_798_846_744), "2027-01-01 23:39:04");
        assert_eq!(stamp(951_782_400), "2000-02-29 00:00:00");
    }

    #[test]
    fn another_saved_games_is_noticed_only_when_it_is_really_used() {
        let f = |p: &str, used| paths::Found { path: p.into(), used, ..Default::default() };
        let s = state::Settings { saved_games: "/sg/DCS".into(), dcs_path: "/dcs".into(), ..Default::default() };
        let all = |a, b| paths::FoundAll { saved_games: vec![f("/sg/DCS", a), f("/sg/DCS.openbeta", b)], dcs_path: vec![f("/dcs", a)], ..Default::default() };
        assert_eq!(other_place(&s, &all(1_000_000, 2_000_000)).unwrap().arg, "/sg/DCS.openbeta");
        assert_eq!(other_place(&s, &all(1_000_000, 1_000_500)), None);
        assert_eq!(other_place(&s, &all(2_000_000, 1_000_000)), None);
        assert_eq!(other_place(&s, &all(0, 0)), None);
    }

    #[test]
    fn a_mod_is_taken_off_only_with_a_fresh_copy_at_hand() {
        for (bad, net, want, ok) in [(0, true, "i", true), (1, true, "ifri", true), (2, true, "ifri", false), (1, false, "if", false)] {
            let (did, n) = (RefCell::new(String::new()), RefCell::new(0));
            let r = deep_install(
                || { did.borrow_mut().push('i'); *n.borrow_mut() += 1; if *n.borrow() > bad { Ok(()) } else { Err("x".into()) } },
                || { did.borrow_mut().push('r'); Err("nothing to take off".into()) },
                || { did.borrow_mut().push('f'); if net { Ok(()) } else { Err("offline".into()) } },
            );
            assert_eq!((did.borrow().as_str(), r.is_ok()), (want, ok));
        }
    }

    #[test]
    fn bombs_without_their_ipad_are_noticed() {
        let root = std::env::temp_dir().join(format!("hw-alone-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let ctx = Ctx { dcs: root.join("dcs"), sg: root.join("sg") };
        let mut cat = catalog::builtin();
        cat.mods.retain(|m| m.id == "mig29-tablet");
        let pad = &mut cat.mods[0];
        (pad.module, pad.detect.present, pad.detect.ok) = ("ALL".into(), vec!["SG:OurTablet".into()], vec![]);
        pad.guard = vec![];
        let mut bombs = pad.clone();
        (bombs.id, bombs.detect.present) = ("bombs".into(), vec!["SG:bombs.txt".into()]);
        bombs.detect.ok = vec![catalog::Check { file: "SG:bombs.txt".into(), contains: None, sha256_from: None, sha256_keys: vec![] }];
        bombs.needs = Some(catalog::Link { id: "mig29-tablet".into(), min: "1.0".into(), ok: vec![] });
        cat.mods.iter_mut().for_each(|m| m.enabled = true);
        bombs.enabled = true;
        cat.mods.push(bombs);
        fs::create_dir_all(&ctx.sg).unwrap();
        fs::write(ctx.sg.join("bombs.txt"), "x").unwrap();
        let (s, st) = (state::Settings { mods_base: root.to_string_lossy().into(), ..Default::default() }, state::State::default());
        let seen = |ids: &[String]| Look { ctx: &ctx, cat: &cat, st: &st, s: &s, ids }.mods().iter().map(|f| format!("{} {}", f.id, f.mod_id)).collect::<Vec<_>>();
        assert_eq!(seen(&[]), ["need mig29-tablet"]);
        assert_eq!(seen(&["bombs".to_string()]), ["need mig29-tablet", "broken bombs"], "the install has just failed: the iPad first, then the bombs");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_healer_finds_what_is_wrong_and_the_report_has_no_private_things() {
        let root = std::env::temp_dir().join(format!("hw-heal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let ctx = Ctx { dcs: root.join("dcs"), sg: root.join("sg") };
        let put = |p: PathBuf, t: &str| { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap(); };
        let mut cat = catalog::builtin();
        cat.mods.retain(|m| m.id == "mig29-tablet");
        let m = &mut cat.mods[0];
        (m.module, m.detect.present, m.detect.ok) = ("ALL".into(), vec!["SG:OurTablet".into()], vec![]);
        m.guard = vec!["SG:OurTablet".into(), "SG:Scripts/Export.lua".into()];
        m.enabled = true;
        let (id, s) = (m.id.clone(), state::Settings { mods_base: root.to_string_lossy().into(), ..Default::default() });
        let st = state::State::default();
        let look = |ids: &'static [String]| Look { ctx: &ctx, cat: &cat, st: &st, s: &s, ids };
        assert!(look(&[]).mods().is_empty(), "a mod the player does not have is not a trouble");
        put(ctx.sg.join("OurTablet/tablet.log"), "ok");
        assert_eq!(look(&[]).mods().iter().map(|f| (f.id.as_str(), f.mod_id.clone())).collect::<Vec<_>>(), [("broken", id)]);

        let export = ctx.sg.join("Scripts/Export.lua");
        put(export.clone(), "x");
        let mut p = fs::metadata(&export).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&export, p).unwrap();
        assert_eq!(look(&[]).read_only(), [export.clone()]);
        look(&[]).repair("read_only").unwrap();
        assert!(look(&[]).read_only().is_empty());

        put(ctx.sg.join("Logs/dcs.log"), "INFO ourtablet\nERROR Lua: C:\\Users\\Ivan\\Saved Games\\DCS\\OurTablet\\a.lua\nERROR someone else\nconnect 93.184.216.34:10308 DCS/2.9.34.31370 a.b@c.com");
        assert_eq!(look(&[]).logs().len(), 1);
        let to = root.join("r.zip");
        report(&look(&[]), "Error: x", &to).unwrap();
        let mut z = zip::ZipArchive::new(fs::File::open(&to).unwrap()).unwrap();
        let mut all = String::new();
        for i in 0..z.len() {
            z.by_index(i).unwrap().read_to_string(&mut all).unwrap();
        }
        assert!(all.contains("Error: x") && all.contains("DCS/2.9.34.31370") && all.contains("OurTablet"));
        for private in ["Ivan", "93.184", "a.b@c.com"] {
            assert!(!all.contains(private), "{private}");
        }
        let _ = fs::remove_dir_all(&root);
    }
}
