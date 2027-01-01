//! Downloading mod packages from GitHub.
use crate::catalog::Mod;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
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

/// Names and sha256 of the files of a package, as they came from the zip. Packages of older launchers have no list.
const LIST: &str = ".hw_files";

pub fn has_list(dir: &Path) -> bool {
    dir.join(LIST).is_file()
}

fn sha(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// The first file of the package that is gone (an antivirus takes them) or is not what was downloaded.
pub fn damaged(dir: &Path) -> Option<String> {
    let text = std::fs::read(dir.join(LIST)).ok()?;
    let Ok(list) = serde_json::from_slice::<BTreeMap<String, String>>(&text) else { return Some(LIST.into()) };
    let bad = list.into_iter().find(|(f, hash)| std::fs::read(dir.join(f)).map_or(true, |d| sha(&d) != *hash))?;
    bad.0.rsplit('/').next().map(String::from)
}

/// Downloads the package of this mod version and unpacks it in place of the one on disk, which stays if the download fails.
/// `progress(done_bytes, total_bytes)` is called while downloading.
pub fn fetch_package(m: &Mod, progress: &dyn Fn(u64, u64)) -> Result<PathBuf, String> {
    let dir = package_dir(&m.id, &m.version);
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
    if sha(&data) != d.sha256.to_lowercase() {
        return Err(crate::i18n::t("bad_hash", &[]));
    }
    unpack(data, &dir)?;
    std::fs::write(dir.join(READY), &m.version).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn unpack(data: Vec<u8>, dir: &Path) -> Result<(), String> {
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| crate::i18n::t("bad_zip", &[&e.to_string()]))?;
    let mut list = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else { continue };
        let out = dir.join(&rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        std::fs::write(&out, &bytes).map_err(|e| format!("{}: {e}", rel.file_name().unwrap_or_default().to_string_lossy()))?;
        list.insert(rel.to_string_lossy().replace('\\', "/"), sha(&bytes));
    }
    std::fs::write(dir.join(LIST), serde_json::to_vec(&list).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    match damaged(dir) {
        Some(file) => Err(crate::i18n::t("file_gone", &[&file])),
        None => Ok(()),
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_lost_or_changed_file_is_noticed() {
        let dir = std::env::temp_dir().join(format!("hw-pack-{}", std::process::id()));
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (f, t) in [("installer/install.ps1", "run"), ("files/web/M29Video.dll", "dll")] {
            z.start_file(f, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(t.as_bytes()).unwrap();
        }
        let zip = z.finish().unwrap().into_inner();
        unpack(zip.clone(), &dir).unwrap();
        assert!(has_list(&dir) && damaged(&dir).is_none());
        std::fs::write(dir.join("extra.txt"), "x").unwrap();
        assert_eq!(damaged(&dir), None, "a file of somebody else is no damage");
        std::fs::write(dir.join("installer/install.ps1"), "other").unwrap();
        assert_eq!(damaged(&dir).unwrap(), "install.ps1");
        unpack(zip, &dir).unwrap();
        std::fs::remove_file(dir.join("files/web/M29Video.dll")).unwrap();
        assert_eq!(damaged(&dir).unwrap(), "M29Video.dll");
        std::fs::remove_file(dir.join(LIST)).unwrap();
        assert_eq!(damaged(&dir), None, "a package of an older launcher has no list");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
