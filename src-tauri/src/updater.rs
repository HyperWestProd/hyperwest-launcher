//! Self-update of the launcher: GitHub release "dev-build" has latest.json
//! { "version", "url", "sha256", "notes" }. The new .exe replaces the running one.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};

const LATEST_URL: &str =
    "https://github.com/HyperWestProd/hyperwest-launcher/releases/download/dev-build/latest.json";

#[derive(Deserialize, Clone)]
struct Latest {
    version: String,
    url: String,
    sha256: String,
    #[serde(default)]
    notes: String,
}

#[derive(Serialize)]
pub struct UpdateInfo {
    current: String,
    latest: String,
    available: bool,
    notes: String,
    error: String,
}

fn parse(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap_or(0)).collect()
}

fn newer(a: &str, b: &str) -> bool {
    parse(a) > parse(b)
}

fn fetch_latest() -> Result<Latest, String> {
    let t = crate::net::agent()
        .get(LATEST_URL)
        .call()
        .map_err(|e| crate::i18n::t("offline", &[&e.to_string()]))?
        .into_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&t).map_err(|e| e.to_string())
}

fn exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

/// Removes the previous .exe left after an update.
pub fn cleanup_old() {
    if let Ok(exe) = exe_path() {
        let _ = std::fs::remove_file(exe.with_extension("exe.old"));
    }
}

#[tauri::command]
pub async fn launcher_update_info(app: AppHandle) -> UpdateInfo {
    let current = app.package_info().version.to_string();
    let r = tauri::async_runtime::spawn_blocking(fetch_latest).await.map_err(|e| e.to_string()).and_then(|x| x);
    match r {
        Ok(l) => UpdateInfo { available: newer(&l.version, &current), current, latest: l.version, notes: l.notes, error: String::new() },
        Err(e) => UpdateInfo { current, latest: String::new(), available: false, notes: String::new(), error: e },
    }
}

#[tauri::command]
pub async fn launcher_update_apply(app: AppHandle) -> Result<(), String> {
    let a2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let l = fetch_latest()?;
        let resp = crate::net::agent().get(&l.url).call().map_err(|e| crate::i18n::t("dl_failed", &[&e.to_string()]))?;
        let total: u64 = resp.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
        let mut r = resp.into_reader();
        let mut data = Vec::new();
        let mut buf = vec![0u8; 256 * 1024];
        let mut shown = 0u64;
        loop {
            let n = r.read(&mut buf).map_err(|e| crate::i18n::t("dl_broken", &[&e.to_string()]))?;
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);
            let pct = if total > 0 { data.len() as u64 * 100 / total } else { 0 };
            if pct > shown {
                shown = pct;
                let _ = a2.emit("launcher_progress", pct);
            }
        }
        let hash: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        if hash != l.sha256.to_lowercase() {
            return Err(crate::i18n::t("bad_hash", &[]));
        }
        let exe = exe_path()?;
        let new = exe.with_extension("exe.new");
        let old = exe.with_extension("exe.old");
        std::fs::write(&new, &data).map_err(|e| crate::i18n::t("lu_write", &[&new.display().to_string(), &e.to_string()]))?;
        let _ = std::fs::remove_file(&old);
        // a running .exe cannot be overwritten on Windows, but it can be renamed
        std::fs::rename(&exe, &old).map_err(|e| crate::i18n::t("lu_replace", &[&e.to_string()]))?;
        if let Err(e) = std::fs::rename(&new, &exe) {
            let _ = std::fs::rename(&old, &exe);
            return Err(crate::i18n::t("lu_replace", &[&e.to_string()]));
        }
        std::process::Command::new(&exe).spawn().map_err(|e| crate::i18n::t("lu_start", &[&e.to_string()]))?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    app.exit(0);
    Ok(())
}
