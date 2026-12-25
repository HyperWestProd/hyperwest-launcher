//! Downloading mod packages from GitHub.
use crate::catalog::Mod;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("HyperWestLauncher/", env!("CARGO_PKG_VERSION")))
        .tls_connector(std::sync::Arc::new(native_tls::TlsConnector::new().expect("TLS is not available")))
        .build()
}

fn safe(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_' { c } else { '_' }).collect()
}

/// <mods folder>\HyperWest Mods\packages\<id>\<version>
pub fn package_dir(id: &str, version: &str) -> PathBuf {
    crate::state::load_settings().mods_dir().join("packages").join(safe(id)).join(safe(version))
}

const READY: &str = ".hw_ready";

pub fn is_ready(dir: &Path) -> bool {
    dir.join(READY).is_file()
}

/// Makes sure the package of this mod version is on disk; downloads and unpacks it if not.
/// `progress(done_bytes, total_bytes)` is called while downloading.
pub fn ensure_package(m: &Mod, progress: &dyn Fn(u64, u64)) -> Result<PathBuf, String> {
    let dir = package_dir(&m.id, &m.version);
    if is_ready(&dir) {
        return Ok(dir);
    }
    let d = m
        .download
        .as_ref()
        .ok_or_else(|| crate::i18n::t("no_link", &[]))?;
    let resp = get(&d.url).map_err(|e| match e {
        ureq::Error::Status(401, _) => KEY_REQUIRED.to_string(),
        e => crate::i18n::t("dl_failed", &[&e.to_string()]),
    })?;
    let mut reader = resp.into_reader();
    let mut data: Vec<u8> = Vec::with_capacity(d.size as usize);
    let mut buf = vec![0u8; 256 * 1024];
    let mut last = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| crate::i18n::t("dl_broken", &[&e.to_string()]))?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        let done = data.len() as u64;
        if done - last > 512 * 1024 || done == d.size {
            progress(done, d.size);
            last = done;
        }
    }
    let hash: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if hash != d.sha256.to_lowercase() {
        return Err(crate::i18n::t("bad_hash", &[]));
    }
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| crate::i18n::t("bad_zip", &[&e.to_string()]))?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else { continue };
        let out = dir.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut w = std::fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        std::io::copy(&mut f, &mut w).map_err(|e| e.to_string())?;
        w.flush().map_err(|e| e.to_string())?;
    }
    std::fs::write(dir.join(READY), &m.version).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub const SERVER: &str = "https://hyperwest-mods.hyperwest.workers.dev";

fn key_path() -> std::path::PathBuf {
    crate::state::dir().join("access.key")
}

pub fn key() -> String {
    std::fs::read_to_string(key_path()).unwrap_or_default().trim().to_string()
}

pub fn set_key(k: &str) {
    let _ = std::fs::create_dir_all(crate::state::dir());
    let _ = std::fs::write(key_path(), k.trim());
}

/// GET that adds the access password for our mods server.
pub fn get(url: &str) -> Result<ureq::Response, ureq::Error> {
    let r = agent().get(url);
    if url.starts_with(SERVER) { r.set("X-HW-Key", &key()).call() } else { r.call() }
}

/// Error text the UI turns into the access code screen (the code was changed).
pub const KEY_REQUIRED: &str = "HW_KEY_REQUIRED";

/// Link to the video with the current access code ("" when it is not set or offline).
pub fn access_video() -> String {
    agent()
        .get(&format!("{SERVER}/access"))
        .call()
        .ok()
        .and_then(|r| r.into_string().ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["video"].as_str().map(String::from))
        .filter(|v| v.starts_with("https://youtu.be/"))
        .unwrap_or_default()
}

/// Download numbers for the settings page: { "launcher": 1, "mods": { "<mod id>": 1 } }.
pub fn stats() -> Result<serde_json::Value, String> {
    let text = get(&format!("{SERVER}/stats")).map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// true = password accepted by the server.
pub fn check_key(k: &str) -> Result<bool, String> {
    if !k.trim().chars().all(|c| c.is_ascii_graphic()) {
        return Ok(false); // cannot be sent in a header, and codes are plain latin letters and digits
    }
    match agent().get(&format!("{SERVER}/auth")).set("X-HW-Key", k.trim()).call() {
        Ok(_) => Ok(true),
        Err(ureq::Error::Status(401, _)) => Ok(false),
        Err(e) => Err(crate::i18n::t("offline", &[&e.to_string()])),
    }
}
