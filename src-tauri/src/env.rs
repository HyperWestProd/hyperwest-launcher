//! Finding DCS, Saved Games and the DCS version.
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Default)]
pub struct DcsEnv {
    pub dcs_path: String,
    pub saved_games: String,
    pub dcs_found: bool,
    pub sg_found: bool,
    pub version: String,
    /// "Steam" or "Standalone"
    pub edition: String,
}

pub fn is_dcs_dir(p: &Path) -> bool {
    p.join("bin").join("DCS.exe").is_file() || p.join("bin-mt").join("DCS.exe").is_file()
}

#[cfg(windows)]
fn reg_str(root: winreg::HKEY, key: &str, name: &str) -> Option<String> {
    let k = winreg::RegKey::predef(root).open_subkey(key).ok()?;
    k.get_value::<String, _>(name).ok()
}

#[cfg(windows)]
fn dcs_candidates() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let mut v: Vec<PathBuf> = Vec::new();
    for k in ["Software\\Eagle Dynamics\\DCS World", "Software\\Eagle Dynamics\\DCS World OpenBeta"] {
        if let Some(p) = reg_str(HKEY_CURRENT_USER, k, "Path") {
            v.push(PathBuf::from(p));
        }
        if let Some(p) = reg_str(HKEY_LOCAL_MACHINE, k, "Path") {
            v.push(PathBuf::from(p));
        }
    }
    // Steam libraries
    if let Some(steam) = reg_str(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath") {
        let steam = PathBuf::from(steam.replace('/', "\\"));
        let mut libs = vec![steam.clone()];
        if let Ok(vdf) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) {
            for line in vdf.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("\"path\"") {
                    let val = rest.trim().trim_matches('"').replace("\\\\", "\\");
                    if !val.is_empty() {
                        libs.push(PathBuf::from(val));
                    }
                }
            }
        }
        for l in libs {
            v.push(l.join("steamapps").join("common").join("DCSWorld"));
        }
    }
    v
}

#[cfg(not(windows))]
fn dcs_candidates() -> Vec<PathBuf> {
    Vec::new()
}

/// Every DCS on this PC, the ones Windows and Steam know about first.
pub fn all_dcs() -> Vec<PathBuf> {
    let mut c = dcs_candidates();
    for d in 'C'..='K' {
        for p in [
            "Program Files\\Eagle Dynamics\\DCS World", "Program Files\\Eagle Dynamics\\DCS World OpenBeta",
            "Eagle Dynamics\\DCS World", "DCS World", "DCS World OpenBeta", "Games\\DCS World", "Games\\DCS World OpenBeta",
            "Program Files (x86)\\Steam\\steamapps\\common\\DCSWorld", "SteamLibrary\\steamapps\\common\\DCSWorld",
        ] {
            c.push(PathBuf::from(format!("{d}:\\{p}")));
        }
    }
    c.retain(|p| is_dcs_dir(p));
    c
}

#[cfg(windows)]
fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        if let Some(b) = after.find('%') {
            let name = &after[..b];
            match std::env::var(name) {
                Ok(v) => out.push_str(&v),
                Err(_) => {
                    out.push('%');
                    out.push_str(name);
                    out.push('%');
                }
            }
            rest = &after[b + 1..];
        } else {
            out.push_str(&rest[a..]);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

/// A folder of the player as Windows knows it (it may be moved to another drive).
#[cfg(windows)]
fn shell_folder(name: &str) -> Option<PathBuf> {
    let key = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders";
    reg_str(winreg::enums::HKEY_CURRENT_USER, key, name).map(|s| PathBuf::from(expand_env(&s))).filter(|p| p.is_absolute())
}
#[cfg(not(windows))]
fn shell_folder(_: &str) -> Option<PathBuf> {
    None
}

fn in_profile(name: &str) -> PathBuf {
    PathBuf::from(format!("{}\\{name}", std::env::var("USERPROFILE").unwrap_or_default()))
}

/// "Saved Games" of Windows: where it is now, then the usual place.
pub fn sg_bases() -> Vec<PathBuf> {
    let mut v = vec![in_profile("Saved Games")];
    v.extend(shell_folder("{4C5C32FF-BB9D-43B0-B5B4-2D72E54EAAA4}"));
    v.reverse();
    v.dedup();
    v
}

/// Documents: the usual place, or the one Windows knows (OneDrive, another drive) if there is no usual one.
pub fn documents() -> Option<PathBuf> {
    [Some(in_profile("Documents")), shell_folder("Personal")].into_iter().flatten().find(|p| p.is_dir())
}

pub fn find_saved_games() -> PathBuf {
    let base = sg_bases().remove(0);
    for n in ["DCS", "DCS.openbeta"] {
        let p = base.join(n);
        if p.is_dir() {
            return p;
        }
    }
    base.join("DCS")
}

/// Hidden console window for child processes.
pub fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

pub fn dcs_version(dcs: &Path) -> (String, String) {
    // Standalone: autoupdate.cfg is JSON with "version"
    if let Ok(t) = std::fs::read_to_string(dcs.join("autoupdate.cfg")) {
        if let Ok(j) = serde_json::from_str::<serde_json::Value>(&t) {
            if let Some(v) = j.get("version").and_then(|v| v.as_str()) {
                return (v.to_string(), "Standalone".into());
            }
        }
    }
    let edition = if dcs.to_string_lossy().to_lowercase().contains("steamapps") { "Steam" } else { "Standalone" };
    // Steam (or no autoupdate.cfg): version of bin\DCS.exe
    for b in ["bin", "bin-mt"] {
        let exe = dcs.join(b).join("DCS.exe");
        if exe.is_file() {
            let ps = format!(
                "(Get-Item -LiteralPath '{}').VersionInfo.ProductVersion",
                exe.to_string_lossy().replace('\'', "''")
            );
            if let Ok(o) = hidden(Command::new("powershell.exe").args(["-NoProfile", "-Command", &ps])).output() {
                let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !v.is_empty() {
                    return (v, edition.into());
                }
            }
        }
    }
    (String::new(), edition.into())
}

/// Free bytes on the drive of this folder.
#[cfg(windows)]
pub fn free_space(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, all_free: *mut u64) -> i32;
    }
    let dir = p.ancestors().find(|a| a.is_dir())?;
    let w: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: a string with a zero at the end and a number that live until the call returns; the other two may be null
    let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}
#[cfg(not(windows))]
pub fn free_space(_: &Path) -> Option<u64> {
    None
}

/// Ends a program by its name (only ones the player has agreed to).
pub fn stop(name: &str) -> Result<(), String> {
    if !running(name) {
        return Ok(());
    }
    hidden(Command::new("taskkill").args(["/F", "/IM", name])).output().map_err(|e| e.to_string())?;
    for _ in 0..20 {
        if !running(name) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Err(name.to_string())
}

pub fn dcs_running() -> bool {
    ["DCS.exe", "DCS_mt.exe"].into_iter().any(running)
}

pub fn running(name: &str) -> bool {
    let out = hidden(Command::new("tasklist").args(["/FI", &format!("IMAGENAME eq {name}"), "/NH"])).output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&name.to_lowercase()))
}
