//! Self-update of the launcher: GitHub release "dev-build" has latest.json
//! { "version", "url", "sha256", "notes" }. The new .exe replaces the running one.
use serde::{Deserialize, Serialize};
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
    let (a2, a3) = (app.clone(), app.clone());
    tauri::async_runtime::spawn_blocking(move || crate::with_busy(&a3, || -> Result<(), String> {
        let l = fetch_latest()?;
        let shown = std::cell::Cell::new(0u64);
        let data = crate::net::load(&l.url, 0, &l.sha256, 1000, &|done, total| {
            let pct = if total > 0 { done * 100 / total } else { 0 };
            if pct != shown.get() {
                shown.set(pct);
                let _ = a2.emit("launcher_progress", pct);
            }
        })?;
        let exe = exe_path()?;
        let new = exe.with_extension("exe.new");
        let old = exe.with_extension("exe.old");
        std::fs::write(&new, &data).map_err(|e| crate::i18n::t("lu_write", &[&new.display().to_string(), &e.to_string()]))?;
        // an antivirus may take the new file at once: then the old launcher stays
        std::thread::sleep(std::time::Duration::from_millis(300));
        if std::fs::read(&new).map_or(true, |b| b != data) {
            return Err(crate::i18n::t("file_gone", &["HyperWestLauncher.exe"]));
        }
        let _ = std::fs::remove_file(&old);
        // a running .exe cannot be overwritten on Windows, but it can be renamed
        std::fs::rename(&exe, &old).map_err(|e| crate::i18n::t("lu_replace", &[&e.to_string()]))?;
        if let Err(e) = std::fs::rename(&new, &exe) {
            let _ = std::fs::rename(&old, &exe);
            return Err(crate::i18n::t("lu_replace", &[&e.to_string()]));
        }
        if let Err(e) = std::process::Command::new(&exe).spawn() {
            // the new one does not start here: the old one takes its place back
            let _ = std::fs::remove_file(&exe);
            let _ = std::fs::rename(&old, &exe);
            return Err(crate::i18n::t("lu_start", &[&e.to_string()]));
        }
        Ok(())
    }))
    .await
    .map_err(|e| e.to_string())??;
    app.exit(0);
    Ok(())
}
