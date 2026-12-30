// HyperWest Mods launcher: finds DCS, downloads mods from GitHub, installs, updates and removes them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod cleanup;
mod env;
mod i18n;
mod net;
mod safe;
mod state;
mod updater;

use catalog::{pick, Catalog, Check, Link, Mod, Runner};
use i18n::t;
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

fn ctx_from(s: &state::Settings) -> Ctx {
    Ctx { dcs: PathBuf::from(&s.dcs_path), sg: PathBuf::from(&s.saved_games) }
}

// ------------------------------------------------------------------ status

fn sha256_file(p: &Path) -> Option<String> {
    let bytes = std::fs::read(p).ok()?;
    Some(Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect())
}

fn check_passes(ctx: &Ctx, m: &Mod, c: &Check) -> bool {
    check_passes_in(ctx, m, c, &ctx.mod_dir(m))
}

/// The same check with the package folder given: right after an install the log still names the old version.
fn check_passes_in(ctx: &Ctx, m: &Mod, c: &Check, dir: &Path) -> bool {
    let f = ctx.resolve(&c.file, m);
    if !f.exists() {
        return false;
    }
    if let Some(needle) = &c.contains {
        match std::fs::read(&f) {
            Ok(b) if String::from_utf8_lossy(&b).contains(needle.as_str()) => {}
            _ => return false,
        }
    }
    if let Some(from) = &c.sha256_from {
        let json = std::fs::read_to_string(from.strip_prefix("MOD:").map(|r| dir.join(r)).unwrap_or_else(|| ctx.resolve(from, m)))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok());
        // the package is not downloaded (mod was installed by hand): cannot check the model, trust the rest
        let Some(json) = json else { return true };
        let mut good: Vec<String> = Vec::new();
        for k in &c.sha256_keys {
            match json.get(k) {
                Some(serde_json::Value::String(s)) => good.push(s.to_lowercase()),
                Some(serde_json::Value::Array(a)) => good.extend(a.iter().filter_map(|v| v.as_str()).map(|s| s.to_lowercase())),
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

/// Does this mod work now (all its checks pass)?
fn works(ctx: &Ctx, m: &Mod) -> bool {
    !m.detect.ok.is_empty() && m.detect.ok.iter().all(|c| check_passes(ctx, m, c))
}

/// The mod `l` points to works, its files pass the checks of `l`, and the version (when it is known) is not older than `l.min`.
fn link_holds(ctx: &Ctx, cat: &Catalog, st: &state::State, l: &Link) -> bool {
    let Some(o) = cat.mods.iter().find(|m| m.id == l.id) else { return false };
    let ver = st.installed.get(&o.id).map(|r| r.version.as_str()).unwrap_or("");
    works(ctx, o) && l.ok.iter().all(|c| check_passes(ctx, o, c)) && (ver.is_empty() || catalog::not_older(ver, &l.min))
}

fn title_of(cat: &Catalog, id: &str) -> String {
    cat.mods.iter().find(|m| m.id == id).map(|m| pick(&m.title_i18n, &m.title)).unwrap_or_default()
}

/// The installer in this package can also remove the player's own data. An older one would stop at an unknown parameter.
fn can_purge(m: &Mod, dir: &Path) -> bool {
    match &m.runner {
        Runner::Ps1 { script, purge_args, .. } if !purge_args.is_empty() => std::fs::read(dir.join(script))
            .map(|b| {
                let text = String::from_utf8_lossy(&b).to_lowercase();
                purge_args.iter().all(|a| text.contains(&format!("[switch]${}", a.trim_start_matches('-').to_lowercase())))
            })
            .unwrap_or(false),
        _ => false,
    }
}

#[derive(Serialize, Clone)]
struct NeedView {
    id: String,
    min: String,
    ok: bool,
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
    /// "alpha" = a test version
    stage: String,
    /// installed | update | broken | not_installed | no_module | no_download | locked
    status: String,
    installed_version: String,
    installed_dcs_version: String,
    /// where the files of the mod are kept ("" = not downloaded yet)
    package_dir: String,
    /// where the mod is downloaded from
    source_url: String,
    changelog: String,
    guide: String,
    author: String,
    download_size: u64,
    /// the mod it works with only
    needs: Option<NeedView>,
    /// it has a program to open outside the game, and the program is there
    web: bool,
    web_ready: bool,
    can_purge: bool,
}

fn mod_view(ctx: &Ctx, cat: &Catalog, st: &state::State, m: &Mod) -> ModView {
    let module = cat.modules.iter().find(|x| x.id == m.module);
    let module_ok = match module {
        Some(x) if !x.check.is_empty() => ctx.dcs.join(&x.check).is_dir(),
        _ => true,
    };
    let rec = st.installed.get(&m.id);
    let ok = works(ctx, m);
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
        module_name: module.map(|x| pick(&x.name_i18n, &x.name)).unwrap_or_default(),
        title: pick(&m.title_i18n, &m.title),
        version: m.version.clone(),
        touches_dcs: m.touches_dcs,
        stage: m.stage.clone(),
        status: status.into(),
        installed_version: rec.map(|r| r.version.clone()).unwrap_or_default(),
        installed_dcs_version: rec.map(|r| r.dcs_version.clone()).unwrap_or_default(),
        package_dir: if net::is_ready(&pkg) { pkg.to_string_lossy().to_string() } else { String::new() },
        source_url: m.download.as_ref().map(|d| d.url.clone()).unwrap_or_default(),
        changelog: pick(&m.changelog_i18n, m.changelog.as_deref().unwrap_or("")),
        guide: pick(&m.guide_i18n, m.guide.as_deref().unwrap_or("")),
        author: m.author.clone().unwrap_or_default(),
        download_size: m.download.as_ref().map(|d| d.size).unwrap_or(0),
        needs: m.needs.as_ref().map(|l| NeedView { id: l.id.clone(), min: l.min.clone(), ok: link_holds(ctx, cat, st, l) }),
        web: m.web.is_some(),
        web_ready: m.web.as_ref().is_some_and(|p| ctx.resolve(p, m).is_file()),
        can_purge: can_purge(m, &pkg),
    }
}

#[derive(Serialize)]
struct FamilyView {
    id: String,
    name: String,
    icon: String,
    desc: String,
}

#[derive(Serialize)]
struct PatchInfo {
    changed: bool,
    from: String,
    to: String,
    broken: usize,
}

#[derive(Serialize)]
struct Overview {
    env: env::DcsEnv,
    settings: state::Settings,
    mods_dir: String,
    catalog_error: String,
    families: Vec<FamilyView>,
    mods: Vec<ModView>,
    patch: PatchInfo,
    launcher_version: String,
    repo_url: String,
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
    let s = state::load_settings();
    let ctx = ctx_from(&s);
    let cat = catalog::load();
    let st = state::load_state();
    let dcs_found = env::is_dcs_dir(&ctx.dcs);
    let (version, edition) = if dcs_found { cached_version(app, &ctx.dcs) } else { (String::new(), String::new()) };
    let mods: Vec<ModView> = cat.mods.iter().map(|m| mod_view(&ctx, &cat, &st, m)).collect();
    let broken = mods.iter().filter(|m| m.status == "broken").count();
    let mut from = String::new();
    for m in &mods {
        if m.status != "locked" && !m.installed_dcs_version.is_empty() && m.installed_dcs_version != version {
            from = m.installed_dcs_version.clone();
        }
    }
    let families = cat
        .families
        .iter()
        .filter(|f| mods.iter().any(|m| m.family == f.id))
        .map(|f| FamilyView { id: f.id.clone(), name: pick(&f.name_i18n, &f.name), icon: f.icon.clone(), desc: pick(&f.desc_i18n, &f.desc) })
        .collect();
    Overview {
        env: env::DcsEnv {
            dcs_path: s.dcs_path.clone(),
            saved_games: s.saved_games.clone(),
            dcs_found,
            sg_found: ctx.sg.is_dir(),
            version: version.clone(),
            edition,
        },
        mods_dir: s.mods_dir().to_string_lossy().to_string(),
        settings: s,
        catalog_error,
        families,
        mods,
        patch: PatchInfo { changed: !from.is_empty() && !version.is_empty(), from, to: version, broken },
        launcher_version: app.package_info().version.to_string(),
        repo_url: String::new(),
    }
}

// ------------------------------------------------------------------ actions

#[tauri::command]
async fn key_ok() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| net::check_key(&net::key())).await.map_err(|e| e.to_string())?
}

#[derive(serde::Serialize)]
struct AccessInfo {
    video: String,
    had_key: bool,
}

#[tauri::command]
async fn access_info() -> AccessInfo {
    let video = tauri::async_runtime::spawn_blocking(net::access_video).await.unwrap_or_default();
    AccessInfo { video, had_key: !net::key().is_empty() }
}

#[tauri::command]
async fn key_set(key: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ok = net::check_key(&key)?;
        if ok { net::set_key(&key); }
        Ok(ok)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn stats() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(net::stats).await.map_err(|e| e.to_string())?
}

fn log(app: &AppHandle, mod_id: &str, line: &str) {
    let _ = app.emit("log", serde_json::json!({ "mod": mod_id, "line": line }));
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn is_param_name(a: &str) -> bool {
    a.starts_with('-') && a.len() > 1 && a[1..].chars().all(|c| c.is_ascii_alphanumeric())
}

#[allow(clippy::too_many_arguments)]
fn run_ps1(app: &AppHandle, ctx: &Ctx, m: &Mod, dir: &Path, script: &str, args: &[String], dcs_arg: &Option<String>, sg_arg: &Option<String>) -> Result<(), String> {
    let script_path = dir.join(script);
    if !script_path.is_file() {
        return Err(t("no_script", &[&script_path.display().to_string()]));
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
    {}
    let mut child = env::hidden(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &command])
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .spawn()
    .map_err(|e| t("no_ps", &[&e.to_string()]))?;
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    let (a1, id1) = (app.clone(), m.id.clone());
    let t1 = std::thread::spawn(move || {
        for l in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            let l = String::from_utf8_lossy(&l); if l.trim_start().starts_with("ERROR") { log(&a1, &id1, l.trim_end()); }
        }
    });
    let (a2, id2) = (app.clone(), m.id.clone());
    let t2 = std::thread::spawn(move || {
        for l in BufReader::new(err).split(b'\n').map_while(Result::ok) {
            let l = String::from_utf8_lossy(&l); if l.trim_start().starts_with("ERROR") { log(&a2, &id2, l.trim_end()); }
        }
    });
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = t1.join();
    let _ = t2.join();
    if status.success() {
        Ok(())
    } else {
        Err(t("script_failed", &[&status.code().unwrap_or(-1).to_string()]))
    }
}

fn copy_dir(from: &Path, to: &Path) -> Result<usize, String> {
    let mut n = 0;
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let src = e.path();
        let dst = to.join(e.file_name());
        if src.is_dir() {
            n += copy_dir(&src, &dst)?;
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
            return Err(t("no_sg", &[&ctx.sg.display().to_string()]));
        }
        for c in copies {
            let to = ctx.resolve(&c.to, m);
            let n = copy_dir(&dir.join(&c.from), &to)?;
            {}
        }
    } else {
        for r in remove {
            let p = ctx.resolve(r, m);
            let res = if p.is_dir() {
                std::fs::remove_dir_all(&p)
            } else if p.is_file() {
                std::fs::remove_file(&p)
            } else {
                continue;
            };
            res.map_err(|e| format!("{}: {e}", p.display()))?;
            {}
        }
    }
    Ok(())
}

fn run_runner(app: &AppHandle, ctx: &Ctx, m: &Mod, dir: &Path, install: bool, for_update: bool, purge: bool) -> Result<(), String> {
    match &m.runner {
        Runner::Ps1 { script, install_args, uninstall_args, purge_args, dcs_arg, sg_arg } => {
            let mut args = if install { install_args.clone() } else { uninstall_args.clone() };
            if purge && !install && can_purge(m, dir) {
                args.extend(purge_args.iter().cloned());
            }
            run_ps1(app, ctx, m, dir, script, &args, dcs_arg, sg_arg)
        }
        Runner::Copy { .. } => run_copy(app, ctx, m, dir, install, for_update),
    }
}

fn get_package(app: &AppHandle, m: &Mod) -> Result<PathBuf, String> {
    let dir = net::package_dir(&m.id, &m.version);
    if net::is_ready(&dir) {
        {}
        return Ok(dir);
    }
    if let Some(d) = &m.download {
        {}
    }
    let (a, id) = (app.clone(), m.id.clone());
    let dir = net::ensure_package(m, &move |done, total| {
        let pct = if total > 0 { done * 100 / total } else { 0 };
        let _ = a.emit("progress", serde_json::json!({ "mod": id, "pct": pct }));
    })?;
    {}
    Ok(dir)
}

fn do_action(app: &AppHandle, m: &Mod, install: bool, purge: bool) -> Result<(), String> {
    let s = state::load_settings();
    let ctx = ctx_from(&s);
    if !m.enabled {
        return Err(t("locked", &[]));
    }
    if env::dcs_running() {
        return Err(t("dcs_running", &[]));
    }
    if m.touches_dcs && !env::is_dcs_dir(&ctx.dcs) {
        return Err(t("no_dcs", &[]));
    }
    if let Some(bad) = m.guarded().iter().chain(&m.shared).find(|p| !safe::path_ok(p)) {
        return Err(t("bad_catalog", &[bad]));
    }
    let title = pick(&m.title_i18n, &m.title);
    let cat = catalog::load();
    let now = state::load_state();
    if let Some(l) = m.needs.as_ref().filter(|l| install && !link_holds(&ctx, &cat, &now, l)) {
        return Err(t("needs_first", &[&title_of(&cat, &l.id), &l.min]));
    }
    if let Some(l) = m.before.as_ref().filter(|l| link_holds(&ctx, &cat, &now, l)) {
        return Err(t("take_off_first", &[&title_of(&cat, &l.id)]));
    }
    let rec = state::load_state().installed.get(&m.id).cloned();
    let old_dir = rec.as_ref().map(|r| net::package_dir(&m.id, &r.version)).filter(|d| net::is_ready(d));
    log(app, &m.id, &if install { t("hdr_install", &[&title, &m.version]) } else { t("hdr_remove", &[&title]) });
    // everything is downloaded before anything is touched
    let dir = match (install, &old_dir) {
        (false, Some(d)) => d.clone(),
        _ => get_package(app, m)?,
    };

    stage(app, m, "copy");
    let shared: Vec<PathBuf> = m.shared.iter().map(|p| ctx.resolve(p, m)).collect();
    shared.iter().for_each(|p| safe::unhold(p));
    let paths: Vec<PathBuf> = m.guarded().iter().map(|p| ctx.resolve(p, m)).collect();
    let snap = safe::Snapshot::take(&s.mods_dir().join("snapshots").join(&m.id), &paths).map_err(|e| t("no_copy", &[&e]))?;
    // without copies there is nothing to take back, so the neighbours are not checked either
    let healthy = if paths.is_empty() { vec![] } else { working_mods(&ctx, &cat, &m.id) };

    let changed = (|| {
        stage(app, m, if install { "install" } else { "remove" });
        if install {
            // update: take the old version off first, so no old files stay behind
            if let (Some(r), Some(od)) = (&rec, &old_dir) {
                if r.version != m.version {
                    let _hold = safe::Hold::new(shared.clone());
                    log(app, &m.id, &t("old_off", &[&r.version]));
                    if let Err(e) = run_runner(app, &ctx, m, od, false, true, false) {
                        log(app, &m.id, &t("old_off_fail", &[&e]));
                    }
                }
            }
            run_runner(app, &ctx, m, &dir, true, false, false)?;
        } else {
            let needed = m.shared.iter().zip(&shared).filter(|(p, _)| used_by_others(&ctx, &cat, m, p)).map(|(_, p)| p.clone()).collect();
            let _hold = safe::Hold::new(needed);
            run_runner(app, &ctx, m, &dir, false, false, purge)?;
        }
        stage(app, m, "check");
        if install && !m.detect.ok.iter().all(|c| check_passes_in(&ctx, m, c, &dir)) {
            return Err(t("check_failed", &[]));
        }
        let now = working_mods(&ctx, &cat, &m.id);
        match healthy.iter().find(|id| !now.contains(id)) {
            Some(id) => Err(t("hurts_other", &[&title_of(&cat, id)])),
            None => Ok(()),
        }
    })();
    if let Err(e) = changed {
        if paths.is_empty() {
            snap.forget();
            return Err(e);
        }
        stage(app, m, "back");
        return Err(match snap.restore() {
            Ok(()) => {
                snap.forget();
                t("taken_back", &[&e])
            }
            Err(r) => {
                log(app, &m.id, &t("err", &[&r]));
                t("not_taken_back", &[&e])
            }
        });
    }
    snap.forget();
    if !install {
        // the last mod that used the shared folder is gone
        for (p, full) in m.shared.iter().zip(&shared) {
            if !used_by_others(&ctx, &cat, m, p) {
                let _ = safe::remove(full);
            }
        }
    }

    let mut st = state::load_state();
    if install {
        let (ver, _) = if env::is_dcs_dir(&ctx.dcs) { cached_version(app, &ctx.dcs) } else { (String::new(), String::new()) };
        st.installed.insert(m.id.clone(), state::Installed { version: m.version.clone(), dcs_version: ver, at: state::now() });
    } else {
        st.installed.remove(&m.id);
    }
    state::save_state(&st)?;
    log(app, &m.id, &t("done", &[]));
    Ok(())
}

/// What is going on with a mod right now: copy | install | remove | check | back (put back after a failure).
fn stage(app: &AppHandle, m: &Mod, name: &str) {
    let _ = app.emit("stage", serde_json::json!({ "mod": m.id, "stage": name }));
}

/// Ids of the other mods that work now. A change that breaks one of them is taken back.
fn working_mods(ctx: &Ctx, cat: &Catalog, except: &str) -> Vec<String> {
    cat.mods.iter().filter(|m| m.id != except && works(ctx, m)).map(|m| m.id.clone()).collect()
}

/// Is another installed mod using the same shared folder?
fn used_by_others(ctx: &Ctx, cat: &Catalog, m: &Mod, path: &str) -> bool {
    cat.mods.iter().any(|o| o.id != m.id && o.shared.iter().any(|p| p.eq_ignore_ascii_case(path)) && o.detect.present.iter().any(|p| ctx.resolve(p, o).exists()))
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
            return Err(t("busy", &[]));
        }
        *b = true;
    }
    let _g = BusyGuard(&st.busy);
    f()
}

// ------------------------------------------------------------------ setup

#[derive(Serialize)]
struct PathCheck {
    dcs_ok: bool,
    dcs_version: String,
    sg_ok: bool,
    mods_ok: bool,
    mods_dir: String,
}

/// What the launcher found by itself (for the first-run setup).
#[tauri::command(async)] // reads many files: not on the thread of the window
fn setup_defaults() -> state::Settings {
    let s = state::load_settings();
    let docs = std::env::var("USERPROFILE").map(|u| format!("{u}\\Documents")).unwrap_or_default();
    state::Settings {
        dcs_path: if s.dcs_path.is_empty() { env::find_dcs().map(|p| p.to_string_lossy().to_string()).unwrap_or_default() } else { s.dcs_path },
        saved_games: if s.saved_games.is_empty() { env::find_saved_games().to_string_lossy().to_string() } else { s.saved_games },
        mods_base: if s.mods_base.is_empty() { docs } else { s.mods_base },
        lang: s.lang,
        setup_done: s.setup_done,
    }
}

fn mods_base_ok(base: &str) -> bool {
    let p = PathBuf::from(base);
    !base.is_empty() && p.is_absolute() && p.parent().map(|x| x.exists()).unwrap_or(true)
}

#[tauri::command(async)] // reads many files: not on the thread of the window
fn check_paths(app: AppHandle, settings: state::Settings) -> PathCheck {
    let dcs = PathBuf::from(&settings.dcs_path);
    let dcs_ok = !settings.dcs_path.is_empty() && env::is_dcs_dir(&dcs);
    PathCheck {
        dcs_version: if dcs_ok { cached_version(&app, &dcs).0 } else { String::new() },
        dcs_ok,
        sg_ok: !settings.saved_games.is_empty() && PathBuf::from(&settings.saved_games).is_dir(),
        mods_ok: mods_base_ok(&settings.mods_base),
        mods_dir: if settings.mods_base.is_empty() { String::new() } else { settings.mods_dir().to_string_lossy().to_string() },
    }
}

/// Saves paths (first-run setup or Settings). Creates "<folder>\HyperWest Mods".
#[tauri::command(async)] // reads many files: not on the thread of the window
fn save_settings(app: AppHandle, settings: state::Settings) -> Result<Overview, String> {
    let mut s = settings;
    if !s.mods_base.is_empty() {
        let d = s.mods_dir();
        std::fs::create_dir_all(&d).map_err(|e| t("dir_create", &[&d.display().to_string(), &e.to_string()]))?;
        let _ = std::fs::write(
            d.join("README.txt"),
            "HyperWest Mods launcher keeps downloaded mods here (packages\\<mod>\\<version>).\r\n\
             Лаунчер HyperWest Mods хранит здесь скачанные моды.\r\n",
        );
    }
    let old = state::load_settings();
    if s.lang.is_empty() {
        s.lang = old.lang;
    }
    state::save_settings(&s)?;
    *app.state::<AppState>().version_cache.lock().unwrap() = None;
    Ok(build_overview(&app))
}

#[tauri::command]
fn set_lang(lang: String) -> Result<(), String> {
    let mut s = state::load_settings();
    s.lang = lang;
    state::save_settings(&s)
}

// ------------------------------------------------------------------ commands

#[tauri::command(async)] // reads many files: not on the thread of the window
fn get_overview(app: AppHandle) -> Overview {
    build_overview(&app)
}

#[tauri::command]
async fn check_updates(app: AppHandle) -> Overview {
    let err = tauri::async_runtime::spawn_blocking(|| catalog::refresh().err().unwrap_or_default()).await.unwrap_or_default();
    build_overview_with(&app, err)
}

#[tauri::command]
async fn run_action(app: AppHandle, mod_id: String, action: String, purge: Option<bool>) -> Result<Overview, String> {
    let a2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cat = catalog::load();
        let m = cat.mods.iter().find(|m| m.id == mod_id).ok_or_else(|| t("unknown_mod", &[]))?.clone();
        with_busy(&a2, || do_action(&a2, &m, action != "uninstall", purge.unwrap_or(false)))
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
            let ctx = ctx_from(&state::load_settings());
            let st = state::load_state();
            let mut todo: Vec<Mod> = cat
                .mods
                .iter()
                .filter(|m| ov.mods.iter().any(|v| v.id == m.id && matches!(v.status.as_str(), "installed" | "broken" | "update")))
                // it works and sits under another mod: nothing to do
                .filter(|m| !(works(&ctx, m) && m.before.as_ref().is_some_and(|l| link_holds(&ctx, &cat, &st, l))))
                .cloned()
                .collect();
            // order: mods that must go first, then the rest, then mods that need another one
            todo.sort_by_key(|m| (m.needs.is_some(), m.before.is_none()));
            if todo.is_empty() {
                return Err(t("no_installed", &[]));
            }
            let mut failed: Vec<String> = Vec::new();
            for m in &todo {
                if let Err(e) = do_action(&a2, m, true, false) {
                    if e == net::KEY_REQUIRED {
                        return Err(e);
                    }
                    log(&a2, &m.id, &t("err", &[&e]));
                    failed.push(pick(&m.title_i18n, &m.title));
                }
            }
            if failed.is_empty() { Ok(()) } else { Err(t("failed_list", &[&failed.join(", ")])) }
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(build_overview(&app))
}

fn cleanup_roots() -> cleanup::Roots {
    let s = state::load_settings();
    let mods = s.mods_dir();
    cleanup::Roots::new(PathBuf::from(&s.saved_games), vec![PathBuf::from(&s.dcs_path), mods])
}

/// Sizes for the "DCS cleanup" page. Changes nothing.
#[tauri::command]
async fn cleanup_info() -> Result<cleanup::Info, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let (items, tracks) = cleanup::scan(&cleanup_roots());
        cleanup::Info { running: env::dcs_running(), items, tracks }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Cleans the chosen items (ids from cleanup::IDS; anything else is ignored).
#[tauri::command]
async fn cleanup_run(app: AppHandle, ids: Vec<String>, track_days: u64) -> Result<cleanup::Report, String> {
    tauri::async_runtime::spawn_blocking(move || {
        with_busy(&app, || {
            if env::dcs_running() {
                return Err(t("dcs_running", &[]));
            }
            Ok(cleanup::clean(&cleanup_roots(), &ids, track_days, &cleanup::bin_works, &cleanup::to_bin))
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens a folder in Explorer, or an https link in the browser.
#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    if !(path.starts_with("https://") || Path::new(&path).is_absolute()) {
        return Err("bad path".into());
    }
    env::hidden(Command::new("explorer.exe").arg(path)).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Opens the program of a mod that works outside the game (setup of the iPad browser).
#[tauri::command(async)]
fn open_browser(mod_id: String) -> Result<(), String> {
    let s = state::load_settings();
    let ctx = ctx_from(&s);
    let cat = catalog::load();
    let m = cat.mods.iter().find(|m| m.id == mod_id).ok_or_else(|| t("unknown_mod", &[]))?;
    let web = m.web.as_deref().unwrap_or_default();
    if !web.starts_with("DCS:") || !safe::path_ok(web) || !web.to_lowercase().ends_with(".exe") {
        return Err(t("bad_catalog", &[web]));
    }
    let exe = ctx.resolve(web, m);
    if !exe.is_file() {
        return Err(t("no_web", &[&title_of(&cat, &m.id)]));
    }
    let mut cmd = Command::new(&exe);
    // it finds the usual Saved Games folder by itself
    if ctx.sg != env::find_saved_games() {
        cmd.args(["--setup", "--data"]).arg(ctx.sg.join("MiG29Tablet\\web"));
    }
    cmd.current_dir(exe.parent().unwrap_or(&exe)).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn main() {
    updater::cleanup_old();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { busy: Mutex::new(false), version_cache: Mutex::new(None) })
        .invoke_handler(tauri::generate_handler![
            key_ok,
            key_set,
            access_info,
            stats,
            get_overview,
            check_updates,
            setup_defaults,
            check_paths,
            save_settings,
            set_lang,
            run_action,
            reinstall_all,
            cleanup_info,
            cleanup_run,
            open_path,
            open_browser,
            updater::launcher_update_info,
            updater::launcher_update_apply
        ])
        .run(tauri::generate_context!())
        .expect("error while running the launcher");
}

#[cfg(test)]
mod tests {
    use super::*;

    const IPAD: &str = "DCS:Mods\\aircraft\\MiG-29-Fulcrum\\Cockpit\\Scripts\\";

    fn a_mod(id: &str, version: &str, ok: Vec<Check>) -> Mod {
        let mut m = catalog::builtin().mods.into_iter().find(|m| m.id == "mig29-tablet").unwrap();
        (m.id, m.version, m.detect.ok) = (id.into(), version.into(), ok);
        m
    }
    fn has(file: &str, contains: &str) -> Check {
        Check { file: format!("{IPAD}{file}"), contains: Some(contains.into()), sha256_from: None, sha256_keys: vec![] }
    }

    #[test]
    fn jdam_goes_only_with_a_new_ipad() {
        let root = std::env::temp_dir().join(format!("hw-needs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ctx = Ctx { dcs: root.join("dcs"), sg: root.join("sg") };
        let mut cat = catalog::builtin();
        cat.mods = vec![a_mod("mig29-tablet", "7.5", vec![has("devices.lua", "-- MiG29Tablet BEGIN")])];
        let l = Link { id: "mig29-tablet".into(), min: "6.8".into(), ok: vec![has("bombs.lua", "{MIG29_JDAM_ER}")] };
        let put = |f: &str, t: &str| {
            let p = ctx.resolve(&format!("{IPAD}{f}"), &cat.mods[0]);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        let mut st = state::State::default();
        assert!(!link_holds(&ctx, &cat, &st, &l), "no iPad");
        put("devices.lua", "-- MiG29Tablet BEGIN");
        assert!(!link_holds(&ctx, &cat, &st, &l), "an old iPad put in by hand: its version is not known, it has no bombs.lua");
        put("bombs.lua", "{MIG29_JDAM_ER}");
        assert!(link_holds(&ctx, &cat, &st, &l), "a new iPad put in by hand");
        for (v, yes) in [("6.0.2", false), ("7.5", true)] {
            st.installed.insert("mig29-tablet".into(), state::Installed { version: v.into(), dcs_version: String::new(), at: state::now() });
            assert_eq!(link_holds(&ctx, &cat, &st, &l), yes, "{v}");
        }
        put("devices.lua", "a DCS update took it off");
        assert!(!link_holds(&ctx, &cat, &st, &l));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn purge_is_offered_only_by_an_installer_that_knows_it() {
        let d = std::env::temp_dir().join(format!("hw-purge-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut m = a_mod("x", "1", vec![]);
        if let Runner::Ps1 { script, purge_args, .. } = &mut m.runner {
            (*script, *purge_args) = ("i.ps1".into(), vec!["-Purge".into()]);
        }
        std::fs::write(d.join("i.ps1"), "param([switch]$Uninstall)").unwrap();
        assert!(!can_purge(&m, &d));
        std::fs::write(d.join("i.ps1"), "param(\n    [switch]$Purge,\n)").unwrap();
        assert!(can_purge(&m, &d));
        let _ = std::fs::remove_dir_all(&d);
    }
}
