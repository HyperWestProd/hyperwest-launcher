// HyperWest Mods launcher. Stage 1: it finds DCS, shows the state of every mod,
// and runs the existing installers of the mods (installer\install.ps1).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod env;
mod net;
mod state;
mod updater;

use catalog::{Catalog, Check, Mod, Runner};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

struct AppState {
    busy: Mutex<bool>,
    version_cache: Mutex<Option<(String, (String, String))>>,
}

/// Paths everything is resolved against.
struct Ctx {
    dcs: PathBuf,
    sg: PathBuf,
}

impl Ctx {
    fn resolve(&self, s: &str, m: &Mod) -> PathBuf {
        if let Some(r) = s.strip_prefix("DCS:") {
            self.dcs.join(r)
        } else if let Some(r) = s.strip_prefix("SG:") {
            self.sg.join(r)
        } else if let Some(r) = s.strip_prefix("MOD:") {
            self.mod_dir(m).join(r)
        } else {
            PathBuf::from(s)
        }
    }
    /// package folder of this mod: the installed version if it is on disk, else the catalog version
    fn mod_dir(&self, m: &Mod) -> PathBuf {
        if let Some(r) = state::load_state().installed.get(&m.id) {
            let d = net::package_dir(&m.id, &r.version);
            if net::is_ready(&d) {
                return d;
            }
        }
        net::package_dir(&m.id, &m.version)
    }
}

fn effective_settings() -> state::Settings {
    let mut s = state::load_settings();
    if s.dcs_path.is_empty() {
        if let Some(p) = env::find_dcs() {
            s.dcs_path = p.to_string_lossy().to_string();
        }
    }
    if s.saved_games.is_empty() {
        s.saved_games = env::find_saved_games().to_string_lossy().to_string();
    }
    s
}

fn ctx_from(s: &state::Settings) -> Ctx {
    Ctx {
        dcs: PathBuf::from(&s.dcs_path),
        sg: PathBuf::from(&s.saved_games),
    }
}

// ------------------------------------------------------------------ status

fn sha256_file(p: &Path) -> Option<String> {
    let bytes = std::fs::read(p).ok()?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn check_passes(ctx: &Ctx, m: &Mod, c: &Check) -> bool {
    let f = ctx.resolve(&c.file, m);
    if !f.exists() {
        return false;
    }
    if let Some(needle) = &c.contains {
        match std::fs::read(&f) {
            Ok(b) => {
                if !String::from_utf8_lossy(&b).contains(needle.as_str()) {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
    if let Some(from) = &c.sha256_from {
        let json = std::fs::read_to_string(ctx.resolve(from, m))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok());
        // the package is not downloaded (mod was installed by hand): cannot check the model, trust the rest
        let Some(json) = json else { return true };
        let mut good: Vec<String> = Vec::new();
        for k in &c.sha256_keys {
            match json.get(k) {
                Some(serde_json::Value::String(s)) => good.push(s.to_lowercase()),
                Some(serde_json::Value::Array(a)) => {
                    good.extend(a.iter().filter_map(|v| v.as_str()).map(|s| s.to_lowercase()))
                }
                _ => {}
            }
        }
        match sha256_file(&f) {
            Some(h) if good.contains(&h) => {}
            _ => return false,
        }
    }
    true
}

#[derive(Serialize, Clone)]
struct ModView {
    id: String,
    family: String,
    module: String,
    module_name: String,
    title: String,
    version: String,
    touches_dcs: bool,
    /// installed | update | broken | not_installed | no_module | no_download
    status: String,
    installed_version: String,
    installed_dcs_version: String,
    package_dir: String,
    changelog: String,
    download_size: u64,
}

fn mod_view(ctx: &Ctx, cat: &Catalog, st: &state::State, m: &Mod) -> ModView {
    let module = cat.modules.iter().find(|x| x.id == m.module);
    let module_ok = match module {
        Some(x) if !x.check.is_empty() => ctx.dcs.join(&x.check).is_dir(),
        _ => true,
    };
    let rec = st.installed.get(&m.id);
    let ok = !m.detect.ok.is_empty() && m.detect.ok.iter().all(|c| check_passes(ctx, m, c));
    let present = m.detect.present.iter().any(|p| ctx.resolve(p, m).exists());
    let pkg = ctx.mod_dir(m);
    let newer = rec.map(|r| !r.version.is_empty() && r.version != m.version).unwrap_or(false);
    let status = if !m.enabled {
        "locked"
    } else if !module_ok {
        "no_module"
    } else if ok && newer {
        "update"
    } else if ok {
        "installed"
    } else if present || rec.is_some() {
        "broken"
    } else if m.download.is_none() && !net::is_ready(&pkg) {
        "no_download"
    } else {
        "not_installed"
    };
    ModView {
        id: m.id.clone(),
        family: m.family.clone(),
        module: m.module.clone(),
        module_name: module.map(|x| x.name.clone()).unwrap_or_default(),
        title: m.title.clone(),
        version: m.version.clone(),
        touches_dcs: m.touches_dcs,
        status: status.into(),
        installed_version: rec.map(|r| r.version.clone()).unwrap_or_default(),
        installed_dcs_version: rec.map(|r| r.dcs_version.clone()).unwrap_or_default(),
        package_dir: if net::is_ready(&pkg) { pkg.to_string_lossy().to_string() } else { String::new() },
        changelog: m.changelog.clone().unwrap_or_default(),
        download_size: m.download.as_ref().map(|d| d.size).unwrap_or(0),
    }
}

#[derive(Serialize)]
struct PatchInfo {
    /// DCS version is different from the one the mods were installed on
    changed: bool,
    from: String,
    to: String,
    broken: usize,
}

#[derive(Serialize)]
struct Overview {
    env: env::DcsEnv,
    settings: state::Settings,
    catalog_error: String,
    families: Vec<catalog::Family>,
    mods: Vec<ModView>,
    patch: PatchInfo,
    launcher_version: String,
}

fn cached_version(app: &AppHandle, dcs: &Path) -> (String, String) {
    let st = app.state::<AppState>();
    let key = dcs.to_string_lossy().to_string();
    if let Some((k, v)) = st.version_cache.lock().unwrap().as_ref() {
        if *k == key {
            return v.clone();
        }
    }
    let v = env::dcs_version(dcs);
    *st.version_cache.lock().unwrap() = Some((key, v.clone()));
    v
}

fn build_overview(app: &AppHandle) -> Overview {
    build_overview_with(app, String::new())
}

fn build_overview_with(app: &AppHandle, catalog_error: String) -> Overview {
    let s = effective_settings();
    let ctx = ctx_from(&s);
    let cat = catalog::load();
    let st = state::load_state();
    let dcs_found = env::is_dcs_dir(&ctx.dcs);
    let (version, edition) = if dcs_found { cached_version(app, &ctx.dcs) } else { (String::new(), String::new()) };
    let mods: Vec<ModView> = cat.mods.iter().map(|m| mod_view(&ctx, &cat, &st, m)).collect();
    let broken = mods.iter().filter(|m| m.status == "broken").count();
    let _ = &catalog_error;
    let mut from = String::new();
    for m in &mods {
        if m.status != "locked" && !m.installed_dcs_version.is_empty() && m.installed_dcs_version != version {
            from = m.installed_dcs_version.clone();
        }
    }
    Overview {
        env: env::DcsEnv {
            dcs_path: s.dcs_path.clone(),
            saved_games: s.saved_games.clone(),
            dcs_found,
            sg_found: ctx.sg.is_dir(),
            version: version.clone(),
            edition,
        },
        catalog_error,
        settings: state::load_settings(),
        families: cat.families.clone(),
        mods,
        patch: PatchInfo { changed: !from.is_empty() && !version.is_empty(), from, to: version, broken },
        launcher_version: app.package_info().version.to_string(),
    }
}

// ------------------------------------------------------------------ actions

fn log(app: &AppHandle, mod_id: &str, line: &str) {
    let _ = app.emit("log", serde_json::json!({ "mod": mod_id, "line": line }));
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn is_param_name(a: &str) -> bool {
    a.starts_with('-') && a.len() > 1 && a[1..].chars().all(|c| c.is_ascii_alphanumeric())
}

fn run_ps1(app: &AppHandle, ctx: &Ctx, m: &Mod, dir: &Path, script: &str, args: &[String], dcs_arg: &Option<String>, sg_arg: &Option<String>) -> Result<(), String> {
    let script_path = dir.join(script);
    if !script_path.is_file() {
        return Err(format!("Не найден установщик: {}", script_path.display()));
    }
    let mut parts: Vec<String> = vec![format!("& {}", ps_quote(&script_path.to_string_lossy()))];
    for a in args {
        parts.push(if is_param_name(a) { a.clone() } else { ps_quote(a) });
    }
    if let Some(a) = dcs_arg {
        parts.push(a.clone());
        parts.push(ps_quote(&ctx.dcs.to_string_lossy()));
    }
    if let Some(a) = sg_arg {
        parts.push(a.clone());
        parts.push(ps_quote(&ctx.sg.to_string_lossy()));
    }
    let command = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $global:LASTEXITCODE = 0; \
         try {{ {} ; exit $LASTEXITCODE }} catch {{ Write-Output (\"ERROR: \" + $_.Exception.Message); exit 1 }}",
        parts.join(" ")
    );
    log(app, &m.id, &format!("> {}", script_path.display()));
    let mut child = env::hidden(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &command])
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .spawn()
    .map_err(|e| format!("Не удалось запустить PowerShell: {e}"))?;

    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    let (a1, id1) = (app.clone(), m.id.clone());
    let t1 = std::thread::spawn(move || {
        for l in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            log(&a1, &id1, String::from_utf8_lossy(&l).trim_end());
        }
    });
    let (a2, id2) = (app.clone(), m.id.clone());
    let t2 = std::thread::spawn(move || {
        for l in BufReader::new(err).split(b'\n').map_while(Result::ok) {
            log(&a2, &id2, String::from_utf8_lossy(&l).trim_end());
        }
    });
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = t1.join();
    let _ = t2.join();
    if status.success() {
        Ok(())
    } else {
        Err(format!("Установщик закончил с ошибкой (код {}). Подробности в журнале.", status.code().unwrap_or(-1)))
    }
}

fn copy_dir(app: &AppHandle, id: &str, from: &Path, to: &Path) -> Result<usize, String> {
    let mut n = 0;
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let src = e.path();
        let dst = to.join(e.file_name());
        if src.is_dir() {
            n += copy_dir(app, id, &src, &dst)?;
        } else {
            std::fs::copy(&src, &dst).map_err(|er| format!("{}: {er}", dst.display()))?;
            n += 1;
        }
    }
    Ok(n)
}

fn run_copy(app: &AppHandle, ctx: &Ctx, m: &Mod, dir: &Path, install: bool, for_update: bool) -> Result<(), String> {
    let Runner::Copy { copies, remove, update_remove } = &m.runner else { unreachable!() };
    let remove = match (for_update, update_remove) {
        (true, Some(u)) => u,
        _ => remove,
    };
    if install {
        if !ctx.sg.is_dir() {
            return Err(format!("Папка Saved Games не найдена: {}", ctx.sg.display()));
        }
        for c in copies {
            let from = dir.join(&c.from);
            let to = ctx.resolve(&c.to, m);
            let n = copy_dir(app, &m.id, &from, &to)?;
            log(app, &m.id, &format!("  copied {n} files -> {}", to.display()));
        }
    } else {
        for r in remove {
            let p = ctx.resolve(r, m);
            if p.is_dir() {
                std::fs::remove_dir_all(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                log(app, &m.id, &format!("  removed {}", p.display()));
            } else if p.is_file() {
                std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                log(app, &m.id, &format!("  removed {}", p.display()));
            }
        }
    }
    Ok(())
}

fn run_runner(app: &AppHandle, ctx: &Ctx, m: &Mod, dir: &Path, install: bool) -> Result<(), String> {
    run_runner_ex(app, ctx, m, dir, install, false)
}

fn run_runner_ex(app: &AppHandle, ctx: &Ctx, m: &Mod, dir: &Path, install: bool, for_update: bool) -> Result<(), String> {
    match &m.runner {
        Runner::Ps1 { script, install_args, uninstall_args, dcs_arg, sg_arg } => {
            let args = if install { install_args } else { uninstall_args };
            run_ps1(app, ctx, m, dir, script, args, dcs_arg, sg_arg)
        }
        Runner::Copy { .. } => run_copy(app, ctx, m, dir, install, for_update),
    }
}

fn get_package(app: &AppHandle, m: &Mod) -> Result<PathBuf, String> {
    let dir = net::package_dir(&m.id, &m.version);
    if !net::is_ready(&dir) {
        log(app, &m.id, &format!("Скачиваю {} {} ...", m.title, m.version));
    }
    let (a, id) = (app.clone(), m.id.clone());
    net::ensure_package(m, &move |done, total| {
        let pct = if total > 0 { done * 100 / total } else { 0 };
        let _ = a.emit("progress", serde_json::json!({ "mod": id, "pct": pct }));
    })
}

fn do_action(app: &AppHandle, m: &Mod, install: bool) -> Result<(), String> {
    let s = effective_settings();
    let ctx = ctx_from(&s);
    if !m.enabled {
        return Err("Этот мод пока недоступен.".into());
    }
    if env::dcs_running() {
        return Err("DCS запущен. Закрой DCS полностью и повтори.".into());
    }
    if m.touches_dcs && !env::is_dcs_dir(&ctx.dcs) {
        return Err("Папка DCS не найдена. Укажи её в Настройках.".into());
    }
    let rec = state::load_state().installed.get(&m.id).cloned();
    let old_dir = rec.as_ref().map(|r| net::package_dir(&m.id, &r.version)).filter(|d| net::is_ready(d));
    log(app, &m.id, &format!("=== {} {} ===", if install { "Установка" } else { "Удаление" }, m.title));
    if install {
        let dir = get_package(app, m)?;
        // update: take the old version off first, so no old files stay behind
        if let (Some(r), Some(od)) = (&rec, &old_dir) {
            if r.version != m.version {
                log(app, &m.id, &format!("Снимаю старую версию {} ...", r.version));
                if let Err(e) = run_runner_ex(app, &ctx, m, od, false, true) {
                    log(app, &m.id, &format!("(старая версия снялась не полностью: {e})"));
                }
            }
        }
        run_runner(app, &ctx, m, &dir, true)?;
    } else {
        let dir = match old_dir {
            Some(d) => d,
            None => get_package(app, m)?,
        };
        run_runner(app, &ctx, m, &dir, false)?;
    }
    let mut st = state::load_state();
    if install {
        let (ver, _) = cached_version(app, &ctx.dcs);
        st.installed.insert(
            m.id.clone(),
            state::Installed { version: m.version.clone(), dcs_version: ver, at: state::now() },
        );
    } else {
        st.installed.remove(&m.id);
    }
    state::save_state(&st)?;
    log(app, &m.id, "Готово.");
    Ok(())
}

struct BusyGuard<'a>(&'a Mutex<bool>);
impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = false;
    }
}

fn with_busy<T>(app: &AppHandle, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let st = app.state::<AppState>();
    {
        let mut b = st.busy.lock().unwrap();
        if *b {
            return Err("Уже идёт другая операция, подожди.".into());
        }
        *b = true;
    }
    let _g = BusyGuard(&st.busy);
    f()
}

// ------------------------------------------------------------------ commands

#[tauri::command]
fn get_overview(app: AppHandle) -> Overview {
    build_overview(&app)
}

#[tauri::command]
async fn check_updates(app: AppHandle) -> Overview {
    let a2 = app.clone();
    let err = tauri::async_runtime::spawn_blocking(move || match catalog::refresh() {
        Ok(_) => String::new(),
        Err(e) => e,
    })
    .await
    .unwrap_or_default();
    build_overview_with(&a2, err)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: state::Settings) -> Result<Overview, String> {
    state::save_settings(&settings)?;
    *app.state::<AppState>().version_cache.lock().unwrap() = None;
    Ok(build_overview(&app))
}

#[tauri::command]
async fn run_action(app: AppHandle, mod_id: String, action: String) -> Result<Overview, String> {
    let a2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cat = catalog::load();
        let m = cat.mods.iter().find(|m| m.id == mod_id).ok_or("Неизвестный мод")?.clone();
        with_busy(&a2, || do_action(&a2, &m, action != "uninstall"))
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(build_overview(&app))
}

#[tauri::command]
async fn reinstall_all(app: AppHandle) -> Result<Overview, String> {
    let a2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        with_busy(&a2, || {
            let ov = build_overview(&a2);
            let cat = catalog::load();
            let todo: Vec<Mod> = cat
                .mods
                .iter()
                .filter(|m| {
                    ov.mods.iter().any(|v| v.id == m.id && matches!(v.status.as_str(), "installed" | "broken" | "update"))
                })
                .cloned()
                .collect();
            if todo.is_empty() {
                return Err("Нет установленных модов.".into());
            }
            // the installers are made to be run again after a DCS update:
            // they rebuild everything from the originals, so "reinstall" = install once more
            let mut failed: Vec<String> = Vec::new();
            for m in &todo {
                if let Err(e) = do_action(&a2, m, true) {
                    log(&a2, &m.id, &format!("ОШИБКА: {e}"));
                    failed.push(m.title.clone());
                }
            }
            if failed.is_empty() {
                Ok(())
            } else {
                Err(format!("Не получилось: {}. Подробности в журнале.", failed.join(", ")))
            }
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(build_overview(&app))
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    env::hidden(Command::new("explorer.exe").arg(path)).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn main() {
    updater::cleanup_old();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { busy: Mutex::new(false), version_cache: Mutex::new(None) })
        .invoke_handler(tauri::generate_handler![get_overview, check_updates, updater::launcher_update_info, updater::launcher_update_apply, save_settings, run_action, reinstall_all, open_folder])
        .run(tauri::generate_context!())
        .expect("error while running the launcher");
}
