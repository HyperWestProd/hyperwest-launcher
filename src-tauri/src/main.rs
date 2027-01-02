// HyperWest Mods launcher: finds DCS, downloads mods from GitHub, installs, updates and removes them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod cleanup;
mod env;
mod heal;
mod i18n;
mod net;
mod paths;
mod proof;
mod reason;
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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Runtime};

struct AppState {
    busy: Mutex<bool>,
    version_cache: Mutex<Option<(String, (String, String))>>,
    /// titles of mods whose install was cut off and has been taken back, to be told once
    recovered: Mutex<Vec<String>>,
}

/// Something on the disk of the player is being changed right now: the window does not close.
static TOUCHING: AtomicUsize = AtomicUsize::new(0);
struct Touch;
impl Touch {
    fn new() -> Touch {
        TOUCHING.fetch_add(1, Ordering::SeqCst);
        Touch
    }
}
impl Drop for Touch {
    fn drop(&mut self) {
        TOUCHING.fetch_sub(1, Ordering::SeqCst);
    }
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

/// The checks pass, and none of the files the installer has put is gone since then (an antivirus, a repair of DCS).
fn whole(ctx: &Ctx, st: &state::State, m: &Mod) -> bool {
    works(ctx, m) && st.installed.get(&m.id).is_none_or(|r| proof::lost(ctx, m, &r.version).is_none())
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
    /// the mod that is installed after this one ("" = any order)
    before: String,
    /// it has a program to open outside the game, and the program is there
    web: bool,
    web_ready: bool,
    can_purge: bool,
    /// installed before the last general reinstall: the launcher asks to install it again
    stale: bool,
}

/// A mod put in by hand has no record, so nobody knows how old it is.
fn is_stale(status: &str, rec: Option<&state::Installed>, round: u32) -> bool {
    matches!(status, "installed" | "update" | "broken") && rec.map_or(0, |r| r.round) < round
}

fn mod_view(ctx: &Ctx, cat: &Catalog, st: &state::State, m: &Mod) -> ModView {
    let module = cat.modules.iter().find(|x| x.id == m.module);
    let module_ok = match module {
        Some(x) if !x.check.is_empty() => ctx.dcs.join(&x.check).is_dir(),
        _ => true,
    };
    let rec = st.installed.get(&m.id);
    let ok = whole(ctx, st, m);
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
        before: m.before.as_ref().map(|l| l.id.clone()).unwrap_or_default(),
        web: m.web.is_some(),
        web_ready: m.web.as_ref().is_some_and(|p| ctx.resolve(p, m).is_file()),
        can_purge: can_purge(m, &pkg),
        stale: is_stale(status, rec, cat.reinstall),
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
    /// why the folders do not fit
    bad_paths: paths::Bad,
    launcher_version: String,
    repo_url: String,
    /// id of the last "What's new" window the player has seen
    news_seen: String,
    /// titles of mods whose install was cut off and has just been taken back
    recovered: Vec<String>,
}

fn cached_version<R: Runtime>(app: &AppHandle<R>, dcs: &Path) -> (String, String) {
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

fn build_overview<R: Runtime>(app: &AppHandle<R>) -> Overview {
    build_overview_with(app, String::new())
}

fn build_overview_with<R: Runtime>(app: &AppHandle<R>, catalog_error: String) -> Overview {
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
        bad_paths: paths::check(&s),
        settings: s,
        catalog_error,
        families,
        mods,
        patch: PatchInfo { changed: !from.is_empty() && !version.is_empty(), from, to: version, broken },
        launcher_version: app.package_info().version.to_string(),
        repo_url: String::new(),
        news_seen: st.news_seen.clone(),
        recovered: std::mem::take(&mut *app.state::<AppState>().recovered.lock().unwrap()),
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

fn log<R: Runtime>(app: &AppHandle<R>, mod_id: &str, line: &str) {
    heal::journal(&format!("[{mod_id}] {line}"));
    let _ = app.emit("log", serde_json::json!({ "mod": mod_id, "line": line }));
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn is_param_name(a: &str) -> bool {
    a.starts_with('-') && a.len() > 1 && a[1..].chars().all(|c| c.is_ascii_alphanumeric())
}

fn run_ps1(ctx: &Ctx, dir: &Path, script: &str, args: &[String], dcs_arg: &Option<String>, sg_arg: &Option<String>) -> Result<(), String> {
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
    let (code, out, err) = powershell(&command, dir)?;
    out.iter().chain(&err).filter(|l| !l.trim().is_empty()).for_each(|l| heal::journal(&format!("    {l}")));
    if code == 0 {
        return Ok(());
    }
    let code = code.to_string();
    Err(match reason::find(&out, &err) {
        Some(why) => t("script_failed", &[&code, &why]),
        None => t("script_silent", &[&code]),
    })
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

fn run_copy<R: Runtime>(app: &AppHandle<R>, ctx: &Ctx, m: &Mod, dir: &Path, install: bool, for_update: bool) -> Result<(), String> {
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

fn run_runner<R: Runtime>(app: &AppHandle<R>, ctx: &Ctx, m: &Mod, dir: &Path, install: bool, for_update: bool, purge: bool) -> Result<(), String> {
    match &m.runner {
        Runner::Ps1 { script, install_args, uninstall_args, purge_args, dcs_arg, sg_arg } => {
            let mut args = if install { install_args.clone() } else { uninstall_args.clone() };
            if purge && !install && can_purge(m, dir) {
                args.extend(purge_args.iter().cloned());
            }
            run_ps1(ctx, dir, script, &args, dcs_arg, sg_arg)
        }
        Runner::Copy { .. } => run_copy(app, ctx, m, dir, install, for_update),
    }
}

/// The files of this mod version: the ones on disk, or downloaded (again, if some of them are gone or changed).
fn get_package<R: Runtime>(app: &AppHandle<R>, m: &Mod) -> Result<PathBuf, String> {
    let dir = net::package_dir(&m.id, &m.version);
    if net::is_ready(&dir) && net::damaged(&dir).is_none() {
        return Ok(dir);
    }
    download(app, m)
}

fn download<R: Runtime>(app: &AppHandle<R>, m: &Mod) -> Result<PathBuf, String> {
    let (a, id) = (app.clone(), m.id.clone());
    net::fetch_package(m, &move |done, total| {
        let pct = if total > 0 { done * 100 / total } else { 0 };
        let _ = a.emit("progress", serde_json::json!({ "mod": id, "pct": pct }));
    })
}

/// Runs the installer. If it fails because of the downloaded files, the player is told that, or gets them once more.
fn install_from<R: Runtime>(app: &AppHandle<R>, ctx: &Ctx, m: &Mod, dir: &Path) -> Result<(), String> {
    let run = |dir: &Path| {
        run_runner(app, ctx, m, dir, true, false, false).map_err(|e| match net::damaged(dir) {
            Some(file) => t("file_gone", &[&file]),
            None => e,
        })
    };
    let first = run(dir);
    // downloaded by an older launcher, which kept no list of files: nobody knows if they are all there
    if first.is_err() && !net::has_list(dir) && m.download.is_some() {
        if let Ok(fresh) = download(app, m) {
            stage(app, m, "install");
            return run(&fresh);
        }
    }
    first
}

/// A file of the game this mod cannot do without and that is not there: the key lists of its own aircraft.
/// The folder of the aircraft alone says little, it may be left without them.
fn lost_game_file(ctx: &Ctx, cat: &Catalog, m: &Mod) -> Option<String> {
    let check = &cat.modules.iter().find(|x| x.id == m.module)?.check;
    let plane = check.split('\\').take(3).collect::<Vec<_>>().join("\\");
    if plane.is_empty() {
        return None;
    }
    let own = format!("DCS:{plane}\\Input\\").to_lowercase();
    let guarded = m.guarded();
    let lost = guarded.iter().find(|p| {
        let l = p.to_lowercase();
        l.starts_with(&own) && l.ends_with("\\default.lua") && !ctx.resolve(p, m).is_file()
    })?;
    // "keyboard\default.lua": the name alone would say nothing
    let mut tail: Vec<&str> = lost.rsplit('\\').take(2).collect();
    tail.reverse();
    Some(tail.join("/"))
}

const SETTLE: std::time::Duration = std::time::Duration::from_millis(if cfg!(test) { 150 } else { 2000 });

/// `keep`: a mod that is taken off only to be put into another folder leaves the player's settings of it in place.
fn do_action<R: Runtime>(app: &AppHandle<R>, m: &Mod, install: bool, purge: bool, keep: bool) -> Result<(), String> {
    let s = state::load_settings();
    let ctx = ctx_from(&s);
    if !m.enabled {
        return Err(t("locked", &[]));
    }
    if install && paths::check(&s).any() {
        return Err(t("bad_paths", &[]));
    }
    if env::dcs_running() {
        return Err(t("dcs_running", &[]));
    }
    if env::running("DCS_updater.exe") {
        return Err(t("dcs_updating", &[]));
    }
    recover(app, true);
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
    if let Some(file) = lost_game_file(&ctx, &cat, m).filter(|_| install) {
        let steam = cached_version(app, &ctx.dcs).1 == "Steam" || ctx.dcs.to_string_lossy().to_lowercase().contains("steamapps");
        return Err(t(if steam { "game_file_steam" } else { "game_file" }, &[&file]));
    }
    if install {
        // three times the archive (it, its files, the copies) and some air
        let need = m.download.as_ref().map_or(0, |d| d.size) * 3 + (300 << 20);
        if let Some(p) = [s.mods_dir(), ctx.dcs.clone(), ctx.sg.clone()].iter().find(|p| env::free_space(p).is_some_and(|b| b < need)) {
            let drive: String = p.to_string_lossy().chars().take(2).collect();
            return Err(t("no_space", &[&drive, &need.div_ceil(1 << 30).to_string()]));
        }
    }
    let rec = state::load_state().installed.get(&m.id).cloned();
    let old_dir = rec.as_ref().map(|r| net::package_dir(&m.id, &r.version)).filter(|d| net::is_ready(d));
    log(app, &m.id, &if install { t("hdr_install", &[&title, &m.version]) } else { t("hdr_remove", &[&title]) });
    // everything is downloaded before anything is touched
    let dir = match (install, &old_dir) {
        // what takes the mod off is damaged: the same version is downloaded again if it can be
        (false, Some(d)) if *d == net::package_dir(&m.id, &m.version) => get_package(app, m).unwrap_or_else(|_| d.clone()),
        (false, Some(d)) => d.clone(),
        _ => get_package(app, m)?,
    };

    let _touch = Touch::new();
    stage(app, m, "copy");
    let shared: Vec<PathBuf> = m.shared.iter().map(|p| ctx.resolve(p, m)).collect();
    shared.iter().for_each(|p| safe::unhold(p));
    let paths: Vec<PathBuf> = m.guarded().iter().map(|p| ctx.resolve(p, m)).collect();
    let snap = safe::Snapshot::take(&s.mods_dir().join("snapshots").join(&m.id), &paths, &dcs_mark(&ctx.dcs)).map_err(|e| t("no_copy", &[&e]))?;
    // without copies there is nothing to take back, so the neighbours are not checked either
    let healthy = if paths.is_empty() { vec![] } else { working_mods(&ctx, &cat, &m.id) };
    let untouched: Vec<&Mod> = cat.mods.iter().filter(|o| o.id != m.id && now.installed.get(&o.id).is_some_and(|r| proof::lost(&ctx, o, &r.version).is_none())).collect();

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
            install_from(app, &ctx, m, &dir)?;
        } else {
            let needed = m.shared.iter().zip(&shared).filter(|(p, _)| used_by_others(&ctx, &cat, m, p)).map(|(_, p)| p.clone()).collect();
            let _hold = safe::Hold::new(needed);
            run_runner(app, &ctx, m, &dir, false, keep, purge)?;
        }
        stage(app, m, "check");
        if install && !m.detect.ok.iter().all(|c| check_passes_in(&ctx, m, c, &dir)) {
            return Err(t("check_failed", &[]));
        }
        if install {
            proof::remember(&ctx, m, &dir);
            // an antivirus needs a moment: what it takes right after the install is noticed before the player is told "done"
            std::thread::sleep(SETTLE);
            if let Some(f) = proof::lost(&ctx, m, &m.version).or_else(|| net::damaged(&dir)) {
                return Err(t("file_gone", &[&f]));
            }
        }
        let now = working_mods(&ctx, &cat, &m.id);
        match healthy.iter().find(|id| !now.contains(id)) {
            Some(id) => Err(t("hurts_other", &[&title_of(&cat, id)])),
            None => Ok(()),
        }
    })();
    if let Err(e) = changed {
        let e = reason::hide_paths(&e);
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
    if !install {
        proof::forget(&m.id);
    }
    // what this action took from a neighbour that still works was meant to go
    untouched.iter().for_each(|o| proof::prune(&ctx, o));
    snap.forget();
    if !install {
        // the last mod that used the shared folder is gone
        for (p, full) in m.shared.iter().zip(&shared) {
            if !used_by_others(&ctx, &cat, m, p) {
                let _ = safe::remove(full);
            }
        }
    }

    let (ver, _) = if install && env::is_dcs_dir(&ctx.dcs) { cached_version(app, &ctx.dcs) } else { (String::new(), String::new()) };
    state::change(|st| if install {
        st.installed.insert(m.id.clone(), state::Installed { version: m.version.clone(), dcs_version: ver, at: state::now(), round: cat.reinstall });
    } else {
        st.installed.remove(&m.id);
    })?;
    log(app, &m.id, &t("done", &[]));
    Ok(())
}

/// What is going on with a mod right now: copy | install | remove | check | back (put back after a failure).
fn stage<R: Runtime>(app: &AppHandle<R>, m: &Mod, name: &str) {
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

fn with_busy<T, R: Runtime>(app: &AppHandle<R>, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let st = app.state::<AppState>();
    {
        let mut b = st.busy.lock().unwrap();
        if *b {
            return Err(t("busy", &[]));
        }
        *b = true;
    }
    let _g = BusyGuard(&st.busy);
    // a second window of the launcher works with the same files. Windows lets the lock go by itself if the launcher dies
    let lock = std::fs::File::create(state::dir().join("busy.lock"));
    if let Ok(Err(std::fs::TryLockError::WouldBlock)) = lock.as_ref().map(|f| f.try_lock()) {
        return Err(t("busy_other", &[]));
    }
    recover(app, false);
    f()
}

/// The DCS these files belong to: another program file = another version of the game.
fn dcs_mark(dcs: &Path) -> String {
    ["bin", "bin-mt"]
        .iter()
        .filter_map(|b| std::fs::metadata(dcs.join(b).join("DCS.exe")).ok())
        .map(|m| format!("{} {}", m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Takes back installs that were cut off (a power failure, a closed launcher). `last`: something new is about to be installed,
/// so copies that cannot be put back now are only kept: later they would undo the new install.
fn recover<R: Runtime>(app: &AppHandle<R>, last: bool) {
    let s = state::load_settings();
    let dirs: Vec<PathBuf> = std::fs::read_dir(s.mods_dir().join("snapshots")).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.extension().is_none_or(|x| x != "kept")).collect()).unwrap_or_default();
    if dirs.is_empty() || env::dcs_running() {
        return;
    }
    let (ctx, cat, _touch) = (ctx_from(&s), catalog::load(), Touch::new());
    let mark = dcs_mark(&ctx.dcs);
    for d in dirs {
        let id = d.file_name().unwrap_or_default().to_string_lossy().to_string();
        if let Some(m) = cat.mods.iter().find(|m| m.id == id) {
            m.shared.iter().filter(|p| safe::path_ok(p)).for_each(|p| safe::unhold(&ctx.resolve(p, m)));
        }
        let back = safe::recover(&d, &mark);
        if back != safe::Back::Nothing {
            heal::journal(&format!("[{id}] cut off install: {back:?}"));
        }
        match back {
            safe::Back::Done => app.state::<AppState>().recovered.lock().unwrap().push(title_of(&cat, &id)),
            safe::Back::Failed(_) if last => safe::set_aside(&d),
            _ => {}
        }
    }
}

// ------------------------------------------------------------------ setup

#[derive(Serialize)]
struct PathCheck {
    bad: paths::Bad,
    right: paths::Right,
}

/// Every DCS and Saved Games on this PC.
#[tauri::command(async)] // reads many files: not on the thread of the window
fn find_paths() -> paths::FoundAll {
    paths::find_all()
}

/// Do these folders fit, and if not, which ones would.
#[tauri::command(async)]
fn check_paths(settings: state::Settings, found: paths::FoundAll) -> PathCheck {
    let bad = paths::check(&settings);
    PathCheck { right: paths::right(&settings, &bad, &found), bad }
}

#[derive(Serialize)]
struct Moved {
    overview: Overview,
    /// titles of mods that could not be put into the new folder
    failed: Vec<String>,
    /// titles of mods that could not be taken off the old one
    left: Vec<String>,
}

/// Changes the folders of a working launcher. `carry`: installed mods are taken off the old place and put into the new one.
#[tauri::command]
async fn move_paths(app: AppHandle, settings: state::Settings, carry: bool) -> Result<Moved, String> {
    let a = app.clone();
    let (failed, left) = tauri::async_runtime::spawn_blocking(move || with_busy(&a, || do_move(&a, settings, carry))).await.map_err(|e| e.to_string())??;
    Ok(Moved { overview: build_overview(&app), failed, left })
}

fn do_move<R: Runtime>(app: &AppHandle<R>, new: state::Settings, carry: bool) -> Result<(Vec<String>, Vec<String>), String> {
    if paths::check(&new).any() {
        return Err(t("bad_paths", &[]));
    }
    let _touch = Touch::new();
    let old = state::load_settings();
    let (from, to) = (ctx_from(&old), ctx_from(&new));
    let (dcs_moves, sg_moves) = (!paths::same(&from.dcs, &to.dcs), !paths::same(&from.sg, &to.sg));
    let cat = catalog::load();
    let st = state::load_state();
    let mut todo: Vec<Mod> = cat
        .mods
        .iter()
        .filter(|m| carry && m.enabled && (sg_moves || (dcs_moves && m.touches_dcs)))
        .filter(|m| matches!(mod_view(&from, &cat, &st, m).status.as_str(), "installed" | "broken" | "update") || (!env::is_dcs_dir(&from.dcs) && st.installed.contains_key(&m.id)))
        // the other DCS may not have this aircraft: then its mod stays where it is
        .filter(|m| cat.modules.iter().find(|x| x.id == m.module).is_none_or(|x| x.check.is_empty() || to.dcs.join(&x.check).is_dir()))
        .cloned()
        .collect();
    todo.sort_by_key(turn);
    if !todo.is_empty() && env::dcs_running() {
        return Err(t("dcs_running", &[]));
    }
    if !todo.is_empty() && env::running("DCS_updater.exe") {
        return Err(t("dcs_updating", &[]));
    }
    let mut steps: Vec<String> = Vec::new();
    if !paths::same(&old.mods_dir(), &new.mods_dir()) || !todo.is_empty() {
        steps.push("files".into());
    }
    if !todo.is_empty() {
        steps.push("remove".into());
    }
    steps.push("paths".into());
    steps.extend(todo.iter().map(|m| m.id.clone()));
    let at = |name: &str| {
        let i = steps.iter().position(|x| x == name).unwrap_or(0);
        let _ = app.emit("moving", serde_json::json!({ "steps": steps, "at": i }));
    };

    // downloaded mods first: then everything that is needed later is there before a single mod is taken off
    at("files");
    let mut now = old.clone();
    now.mods_base = new.mods_base.clone();
    make_mods_dir(&now)?;
    paths::move_packages(&old.mods_dir(), &now.mods_dir());
    state::save_settings(&now)?;
    for m in &todo {
        get_package(app, m)?;
    }

    let title = |m: &Mod| pick(&m.title_i18n, &m.title);
    let mut left = Vec::new();
    if !todo.is_empty() {
        at("remove");
    }
    for m in todo.iter().rev() {
        if let Err(e) = do_action(app, m, false, false, true) {
            log(app, &m.id, &t("err", &[&e]));
            // with no old folder there is nothing left in it
            if from.sg.is_dir() && (!m.touches_dcs || env::is_dcs_dir(&from.dcs)) {
                left.push(title(m));
            }
        }
    }

    at("paths");
    save_paths(&new)?;
    *app.state::<AppState>().version_cache.lock().unwrap() = None;

    let mut failed = Vec::new();
    for m in &todo {
        at(&m.id);
        if let Err(e) = do_action(app, m, true, false, false) {
            log(app, &m.id, &t("err", &[&e]));
            failed.push(title(m));
        }
    }
    Ok((failed, left))
}

/// Writes the settings; another DCS or Saved Games gets its own list of installed mods.
fn save_paths(new: &state::Settings) -> Result<(), String> {
    let old = state::load_settings();
    let mut s = new.clone();
    if s.lang.is_empty() {
        s.lang = old.lang.clone();
    }
    let (cat, ctx) = (catalog::load(), ctx_from(&s));
    state::save_settings(&s)?;
    state::change(|st| paths::switch(st, &old, &s, |id| cat.mods.iter().any(|m| m.id == id && works(&ctx, m))))
}

/// Creates "<folder>\HyperWest Mods".
fn make_mods_dir(s: &state::Settings) -> Result<(), String> {
    if s.mods_base.is_empty() {
        return Ok(());
    }
    let d = s.mods_dir();
    std::fs::create_dir_all(&d).map_err(|e| t("dir_create", &[&d.display().to_string(), &e.to_string()]))?;
    let _ = std::fs::write(
        d.join("README.txt"),
        "HyperWest Mods launcher keeps downloaded mods here (packages\\<mod>\\<version>).\r\n\
         Лаунчер HyperWest Mods хранит здесь скачанные моды.\r\n",
    );
    Ok(())
}

/// Saves the folders of the first-run setup.
#[tauri::command(async)] // reads many files: not on the thread of the window
fn save_settings(app: AppHandle, settings: state::Settings) -> Result<Overview, String> {
    make_mods_dir(&settings)?;
    save_paths(&settings)?;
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

/// The player closed the "What's new" window: it does not open by itself again.
#[tauri::command]
fn news_seen(id: String) -> Result<(), String> {
    state::change(|st| st.news_seen = id)
}

#[tauri::command(async)] // reads many files: not on the thread of the window
fn get_overview(app: AppHandle) -> Overview {
    let _ = with_busy(&app, || Ok(())); // takes back what was cut off last time
    build_overview(&app)
}

#[tauri::command]
async fn check_updates(app: AppHandle) -> Overview {
    let err = tauri::async_runtime::spawn_blocking(|| catalog::refresh().err().unwrap_or_default()).await.unwrap_or_default();
    build_overview_with(&app, err)
}

/// Exit code and everything the command has written.
fn powershell(command: &str, dir: &Path) -> Result<(i32, Vec<String>, Vec<String>), String> {
    let mut child = env::hidden(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", command])
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .spawn()
    .map_err(|e| t("no_ps", &[&e.to_string()]))?;
    let lines = |r: Box<dyn std::io::Read + Send>| {
        std::thread::spawn(move || BufReader::new(r).split(b'\n').map_while(Result::ok).map(|l| String::from_utf8_lossy(&l).trim_end().to_string()).collect::<Vec<_>>())
    };
    let (t1, t2) = (lines(Box::new(child.stdout.take().unwrap())), lines(Box::new(child.stderr.take().unwrap())));
    let since = std::time::Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if since.elapsed().as_secs() > 15 * 60 {
            let _ = env::hidden(Command::new("taskkill").args(["/F", "/T", "/PID", &child.id().to_string()])).output();
            let _ = child.kill();
            let _ = child.wait();
            return Err(t("script_slow", &[]));
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    };
    Ok((status.code().unwrap_or(-1), t1.join().unwrap_or_default(), t2.join().unwrap_or_default()))
}

/// Does an installer script run here at all, and can it write into these folders? Numbers of the folders it cannot write into.
fn try_powershell(dirs: &[PathBuf]) -> Result<Vec<usize>, String> {
    let (home, name) = (state::dir(), "probe.ps1");
    let script = "param([string[]]$Dirs)\r\n$n = 0\r\nforeach ($d in $Dirs) {\r\n  if (Test-Path -LiteralPath $d) {\r\n    $f = Join-Path $d '.hw_probe.tmp'\r\n    try { [System.IO.File]::WriteAllText($f, 'x'); Remove-Item -LiteralPath $f -Force -ErrorAction Stop } catch { Write-Output \"NO $n\" }\r\n  }\r\n  $n++\r\n}\r\nWrite-Output \"MODE $($ExecutionContext.SessionState.LanguageMode)\"\r\n";
    std::fs::write(home.join(name), script).map_err(|e| e.to_string())?;
    let list = dirs.iter().map(|d| ps_quote(&d.to_string_lossy())).collect::<Vec<_>>().join(",");
    let res = powershell(&format!("& {} -Dirs @({list})", ps_quote(&home.join(name).to_string_lossy())), &home);
    let _ = std::fs::remove_file(home.join(name));
    let (_, out, err) = res?;
    if !out.iter().any(|l| l.trim() == "MODE FullLanguage") {
        return Err(reason::find(&out, &err).unwrap_or_default());
    }
    Ok(out.iter().filter_map(|l| l.trim().strip_prefix("NO ")?.parse().ok()).collect())
}

// ------------------------------------------------------------------ healer

fn look<T>(ids: &[String], f: impl FnOnce(&heal::Look) -> T) -> T {
    let s = state::load_settings();
    let (ctx, cat, st) = (ctx_from(&s), catalog::load(), state::load_state());
    f(&heal::Look { ctx: &ctx, cat: &cat, st: &st, s: &s, ids })
}

/// One step of the healer's search.
#[tauri::command]
async fn heal_scan(step: String, ids: Vec<String>) -> Result<Vec<heal::Finding>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        look(&ids, |l| match step.as_str() {
            "places" => l.places(),
            "computer" => l.computer(),
            "game" => l.game(),
            "mods" => l.mods(),
            "internet" => l.internet(),
            "logs" => l.logs(),
            _ => vec![],
        })
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn heal_fix(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || with_busy(&app, || look(&[], |l| l.repair(&id)))).await.map_err(|e| e.to_string())?
}

/// Puts a mod in again, if need be from a fresh copy.
#[tauri::command]
async fn heal_mod(app: AppHandle, mod_id: String) -> Result<Overview, String> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let m = catalog::load().mods.into_iter().find(|m| m.id == mod_id).ok_or_else(|| t("unknown_mod", &[]))?;
        with_busy(&a, || {
            look(&[], heal::tidy);
            heal::deep_install(|| do_action(&a, &m, true, false, false), || do_action(&a, &m, false, false, true), || download(&a, &m).map(|_| ()))
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(build_overview(&app))
}

/// An error of the window itself: into the journal, so it is in the report.
#[tauri::command]
fn ui_error(text: String) {
    heal::journal(&format!("[window] {}", text.chars().take(600).collect::<String>()));
}

#[tauri::command]
fn heal_open(what: String) -> Result<(), String> {
    heal::open(&what, Path::new(&state::load_settings().dcs_path))
}

/// Everything for support in one zip, where the player wants it.
#[tauri::command]
async fn heal_report(path: String, text: String, ids: Vec<String>) -> Result<(), String> {
    let to = PathBuf::from(&path);
    if !to.is_absolute() || !to.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) {
        return Err("bad path".into());
    }
    tauri::async_runtime::spawn_blocking(move || look(&ids, |l| heal::report(l, &text, &to))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn run_action(app: AppHandle, mod_id: String, action: String, purge: Option<bool>) -> Result<Overview, String> {
    let a2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cat = catalog::load();
        let m = cat.mods.iter().find(|m| m.id == mod_id).ok_or_else(|| t("unknown_mod", &[]))?.clone();
        with_busy(&a2, || do_action(&a2, &m, action != "uninstall", purge.unwrap_or(false), false))
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(build_overview(&app))
}

/// Order of installs: mods that must go first, then the rest, then mods that need another one.
fn turn(m: &Mod) -> (bool, bool) {
    (m.needs.is_some(), m.before.is_none())
}

/// Text for support: what failed, versions and folders. The name of the Windows user is not in it.
#[tauri::command]
fn error_report(app: AppHandle, ids: Vec<String>, text: String) -> String {
    let ov = build_overview(&app);
    let one = |m: &ModView| format!("{} {} ({}{})", m.id, m.version, m.status, if m.installed_version.is_empty() { String::new() } else { format!(", was {}", m.installed_version) });
    let list = |f: &dyn Fn(&&ModView) -> bool| ov.mods.iter().filter(f).map(one).collect::<Vec<_>>().join(", ");
    let rows = [
        ("Launcher", ov.launcher_version.clone()),
        ("Mod", list(&|m| ids.contains(&m.id))),
        ("Error", text),
        ("DCS", format!("{} {}", ov.env.version, ov.env.edition)),
        ("DCS folder", ov.env.dcs_path.clone()),
        ("Saved Games", ov.env.saved_games.clone()),
        ("Mods folder", ov.mods_dir.clone()),
        ("Installed", list(&|m| !m.installed_version.is_empty() || matches!(m.status.as_str(), "installed" | "broken" | "update"))),
    ];
    let all = rows.iter().map(|(k, v)| format!("{k}: {}", v.trim())).collect::<Vec<_>>().join("\r\n");
    let user = std::env::var("USERPROFILE").unwrap_or_default();
    reason::hide_user(&all, &[std::env::var("USERNAME").unwrap_or_default().as_str(), user.rsplit('\\').next().unwrap_or("")])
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
            todo.sort_by_key(turn);
            if todo.is_empty() {
                return Err(t("no_installed", &[]));
            }
            let mut failed: Vec<String> = Vec::new();
            for m in &todo {
                if let Err(e) = do_action(&a2, m, true, false, false) {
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
    if !safe::path_ok(web) || !web.to_lowercase().ends_with(".exe") {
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
    std::panic::set_hook(Box::new(|e| heal::journal(&format!("[panic] {e}"))));
    updater::cleanup_old();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { busy: Mutex::new(false), version_cache: Mutex::new(None), recovered: Mutex::new(vec![]) })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                if TOUCHING.load(Ordering::SeqCst) > 0 {
                    api.prevent_close();
                    let _ = w.emit("stay", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            key_ok,
            key_set,
            access_info,
            stats,
            get_overview,
            check_updates,
            find_paths,
            check_paths,
            move_paths,
            save_settings,
            set_lang,
            news_seen,
            run_action,
            reinstall_all,
            cleanup_info,
            cleanup_run,
            open_path,
            error_report,
            heal_scan,
            heal_fix,
            heal_mod,
            heal_open,
            ui_error,
            heal_report,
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
            st.installed.insert("mig29-tablet".into(), state::Installed { version: v.into(), dcs_version: String::new(), at: state::now(), round: 0 });
            assert_eq!(link_holds(&ctx, &cat, &st, &l), yes, "{v}");
        }
        put("devices.lua", "a DCS update took it off");
        assert!(!link_holds(&ctx, &cat, &st, &l));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_general_reinstall_asks_once_for_every_installed_mod() {
        let old: state::Installed = serde_json::from_str(r#"{"version":"7.5","dcs_version":"","at":1}"#).unwrap();
        let new = state::Installed { round: 1, ..old.clone() };
        for (status, rec, round, yes) in [
            ("installed", Some(&old), 1, true),
            ("update", Some(&old), 1, true),
            ("broken", Some(&old), 1, true),
            ("installed", None, 1, true),
            ("installed", Some(&new), 1, false),
            ("installed", Some(&new), 2, true),
            ("installed", Some(&old), 0, false),
            ("no_module", Some(&old), 1, false),
            ("not_installed", None, 1, false),
        ] {
            assert_eq!(is_stale(status, rec, round), yes, "{status} {round}");
        }
        // the list of a launcher that does not know about it yet
        assert_eq!(catalog::builtin().reinstall, 0);
    }

    #[test]
    fn a_game_without_its_key_lists_is_noticed() {
        let root = std::env::temp_dir().join(format!("hw-lost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ctx = Ctx { dcs: root.join("dcs"), sg: root.join("sg") };
        let mut cat = catalog::builtin();
        cat.modules[0].id = "FC".into();
        cat.modules[0].check = "Mods\\aircraft\\MiG-29\\Input\\mig-29c".into();
        let key = |plane: &str, x: &str| format!("DCS:Mods\\aircraft\\{plane}\\{x}\\default.lua");
        let mut m = a_mod("x", "1", vec![]);
        m.module = "FC".into();
        // a key list of another aircraft is not needed
        m.guard = vec![key("Su-27", "Input\\su-27\\keyboard"), key("MiG-29", "Input\\mig-29c\\keyboard"), key("MiG-29", "Input\\mig-29c\\joystick")];
        for (lost, x) in [("keyboard/default.lua", "keyboard"), ("joystick/default.lua", "joystick")] {
            assert_eq!(lost_game_file(&ctx, &cat, &m).as_deref(), Some(lost));
            let p = ctx.resolve(&key("MiG-29", &format!("Input\\mig-29c\\{x}")), &m);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "return res").unwrap();
        }
        assert_eq!(lost_game_file(&ctx, &cat, &m), None);
        m.module = "ALL".into();
        assert_eq!(lost_game_file(&ctx, &cat, &m), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn the_healer_tries_the_folders_of_this_pc() {
        let d = std::env::temp_dir().join(format!("hw-probe-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a folder")).unwrap();
        // a file in place of the probe: nothing can be written there
        std::fs::create_dir_all(d.join("shut").join(".hw_probe.tmp")).unwrap();
        assert_eq!(try_powershell(&[d.join("a folder"), d.join("not there"), d.join("shut")]).unwrap(), [2]);
        assert!(!d.join("a folder").join(".hw_probe.tmp").exists());
        assert!(env::free_space(&d).is_some_and(|b| b > 0));
        assert!(!env::running("no-such-program.exe") && env::stop("no-such-program.exe").is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The real PowerShell: the reason comes to the screen without folders.
    #[cfg(windows)]
    #[test]
    fn the_reason_of_an_installer_is_told() {
        let d = std::env::temp_dir().join(format!("hw-why-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let ctx = Ctx { dcs: "D:\\DCS World".into(), sg: "C:\\x".into() };
        let run = |text: &str| {
            std::fs::write(d.join("i.ps1"), text).unwrap();
            run_ps1(&ctx, &d, "i.ps1", &[], &Some("-DcsPath".into()), &None)
        };
        let p = "param([string]$DcsPath)\r\n";
        assert!(run(&format!("{p}Write-Host \"ERROR: not me\"")).is_ok());
        let told = run(&format!("{p}Write-Host \"\"; Write-Host \"ERROR: File not found: $DcsPath\\Input\\default.lua\" -ForegroundColor Red; exit 1")).unwrap_err();
        assert!(told.contains("File not found: default.lua.") && !told.contains("World"), "{told}");
        let thrown = run(&format!("{p}throw \"no return in '$DcsPath\\a.lua'\"")).unwrap_err();
        assert!(thrown.contains("no return in 'a.lua'"), "{thrown}");
        let silent = run(&format!("{p}exit 3")).unwrap_err();
        assert!(silent.contains('3') && !silent.contains("{1}"), "{silent}");
        let _ = std::fs::remove_dir_all(&d);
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

    /// The whole way of a player who chose wrong folders: the mod is taken off there and put where the game looks for it.
    #[test]
    fn wrong_folders_are_repaired_with_the_mods() {
        let root = std::env::temp_dir().join(format!("hw-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::env::set_var("APPDATA", root.join("appdata"));
        let put = |p: &str, t: &str| {
            let p = root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        let has = |p: &str| root.join(p).exists();
        for f in ["game/bin/DCS.exe", "game/Mods/entry.lua", "sg/Logs/dcs.log", "sg2/Logs/dcs.log", "docs/a.txt"] {
            put(f, "x");
        }
        let a_copy = |id: &str| {
            let sg = |p: &str| format!("SG:Scripts/{id}/{p}");
            let mut m = a_mod(id, "1", vec![Check { file: sg("a.lua"), contains: None, sha256_from: None, sha256_keys: vec![] }]);
            (m.module, m.touches_dcs, m.guard, m.detect.present) = ("ALL".into(), false, vec![], vec![sg("a.lua")]);
            m.runner = Runner::Copy {
                copies: vec![catalog::CopyStep { from: "files".into(), to: format!("SG:Scripts/{id}") }],
                remove: vec![format!("SG:Scripts/{id}"), format!("SG:Saves/{id}")],
                update_remove: Some(vec![format!("SG:Scripts/{id}")]),
            };
            m
        };
        let mut cat = catalog::builtin();
        cat.mods = vec![a_copy("one"), a_copy("two")];
        let _ = state::dir();
        put("appdata/HyperWestLauncher/catalog.json", &serde_json::to_string(&cat).unwrap());
        for id in ["one", "two"] {
            put(&format!("game/Mods/HyperWest Mods/packages/{id}/1/files/a.lua"), "mod");
            put(&format!("game/Mods/HyperWest Mods/packages/{id}/1/.hw_ready"), "");
            put(&format!("game/Mods/Scripts/{id}/a.lua"), "mod");
        }
        put("game/Mods/Saves/one/my.lua", "settings of the player");
        let p = |s: &str| root.join(s).to_string_lossy().to_string();
        let set = |sg: &str, mods: &str| state::Settings { dcs_path: p("game"), saved_games: p(sg), mods_base: p(mods), lang: "ru".into(), setup_done: true };
        state::save_settings(&set("game/Mods", "game/Mods")).unwrap();
        let mut st = state::State::default();
        for id in ["one", "two"] {
            st.installed.insert(id.into(), state::Installed { version: "1".into(), ..Default::default() });
        }
        state::save_state(&st).unwrap();

        let app = tauri::test::mock_builder().manage(AppState { busy: Mutex::new(false), version_cache: Mutex::new(None), recovered: Mutex::new(vec![]) }).build(tauri::test::mock_context(tauri::test::noop_assets())).unwrap();
        let app = app.handle();
        let status = || build_overview(app).mods.iter().map(|m| m.status.clone()).collect::<Vec<_>>();
        assert_eq!(build_overview(app).bad_paths, paths::Bad { dcs_path: "", saved_games: "game", mods_base: "ingame" });
        assert!(do_action(app, &cat.mods[0], true, false, false).is_err(), "nothing is installed into a wrong folder");
        assert!(do_move(app, set("game", "docs"), true).is_err(), "another wrong folder is refused");

        assert_eq!(do_move(app, set("sg", "docs"), true).unwrap(), (vec![], vec![]));
        assert!(!build_overview(app).bad_paths.any());
        assert_eq!(status(), ["installed", "installed"]);
        assert!(has("sg/Scripts/one/a.lua") && has("sg/Scripts/two/a.lua") && has("docs/HyperWest Mods/packages/one/1/files/a.lua"));
        assert!(!has("game/Mods/Scripts/one") && !has("game/Mods/HyperWest Mods") && has("game/Mods/entry.lua"));
        assert!(has("game/Mods/Saves/one/my.lua"), "the player's settings are not thrown away");

        // a player with two Saved Games: without the tick the mods stay, and each folder remembers its own
        do_move(app, set("sg2", "docs"), false).unwrap();
        assert_eq!(status(), ["not_installed", "not_installed"]);
        do_action(app, &cat.mods[1], true, false, false).unwrap();
        assert_eq!(status(), ["not_installed", "installed"]);
        do_move(app, set("sg", "docs"), false).unwrap();
        assert_eq!(status(), ["installed", "installed"]);
        assert_eq!(state::load_state().installed["one"].version, "1");

        // a mod that cannot be put into the new place is named, the other one is moved
        put("sg3/Logs/dcs.log", "x");
        put("sg3/Scripts/one", "a file where the mod needs a folder");
        let (failed, left) = do_move(app, set("sg3", "docs"), true).unwrap();
        assert_eq!((failed.len(), left.len()), (1, 0));
        assert_eq!(status()[1], "installed");

        // an antivirus takes a file the checks of the mod know nothing about
        do_move(app, set("sg", "docs"), false).unwrap();
        let pack = "docs/HyperWest Mods/packages/two/1";
        put(&format!("{pack}/files/b.dll"), "dll");
        put(&format!("{pack}/.hw_files"), &serde_json::to_string(&std::collections::BTreeMap::from([("files/a.lua", net::sha(b"mod")), ("files/b.dll", net::sha(b"dll"))])).unwrap());
        do_action(app, &cat.mods[1], true, false, false).unwrap();
        assert_eq!(status()[1], "installed");
        put("sg/Scripts/two/a.lua", "changed by the player");
        assert_eq!(status()[1], "installed");
        std::fs::remove_file(root.join("sg/Scripts/two/b.dll")).unwrap();
        assert_eq!(status()[1], "broken");
        do_action(app, &cat.mods[1], true, false, false).unwrap();
        assert_eq!(status()[1], "installed");

        // the antivirus takes it again, before the launcher has said "done": no "done" then, and all is as it was
        let (dll, a) = (root.join("sg/Scripts/two/b.dll"), root.join("sg/Scripts/two/a.lua"));
        std::fs::remove_file(&dll).unwrap();
        let (d, stop) = (dll.clone(), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
        let (st, list) = (stop.clone(), state::dir().join("proofs/two.json"));
        proof::forget("two"); // it is written again when the installer is done
        let thief = std::thread::spawn(move || while !st.load(Ordering::SeqCst) {
            if std::fs::metadata(&list).is_ok_and(|x| x.len() > 0) {
                let _ = std::fs::remove_file(&d);
            }
        });
        std::fs::write(&a, "mine").unwrap();
        let told = do_action(app, &cat.mods[1], true, false, false).unwrap_err();
        stop.store(true, Ordering::SeqCst);
        thief.join().unwrap();
        assert!(told.contains("b.dll"), "{told}");
        assert!(!dll.exists() && std::fs::read_to_string(&a).unwrap() == "mine");
        do_action(app, &cat.mods[1], true, false, false).unwrap();

        // the power went off in the middle of an install: the next start puts the old files back and says so once
        let dir = root.join("sg/Scripts/two");
        let snap = state::load_settings().mods_dir().join("snapshots/two");
        std::mem::forget(safe::Snapshot::take(&snap, &[dir.clone()], &dcs_mark(&root.join("game"))).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(status()[1], "broken");
        with_busy(app, || Ok(())).unwrap();
        let ov = build_overview(app);
        assert_eq!((ov.mods[1].status.as_str(), ov.recovered.len()), ("installed", 1));
        assert!(!snap.exists() && build_overview(app).recovered.is_empty());

        // another window of the launcher is at work
        let other = std::fs::File::create(state::dir().join("busy.lock")).unwrap();
        other.lock().unwrap();
        assert!(with_busy(app, || Ok(())).is_err());
        drop(other);
        assert!(with_busy(app, || Ok(())).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }
}
