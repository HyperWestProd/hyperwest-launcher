//! The files an installer has put into the game, written down right after a good install.
//! The checks of a mod look at one or two files; with this list a mod that lost any other one (an antivirus, a repair of DCS) is noticed too.
use crate::catalog::Mod;
use crate::{net, state, Ctx};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct Proof {
    version: String,
    /// the game and Saved Games it was installed into
    place: String,
    /// as in the catalog: "DCS:Mods\\aircraft\\..."
    files: Vec<String>,
}

fn file_of(id: &str) -> PathBuf {
    let d = state::dir().join("proofs");
    let _ = std::fs::create_dir_all(&d);
    d.join(format!("{id}.json"))
}
fn place(ctx: &Ctx) -> String {
    format!("{}|{}", ctx.dcs.display(), ctx.sg.display()).to_lowercase()
}
fn read(ctx: &Ctx, m: &Mod, version: &str) -> Option<Proof> {
    let p = serde_json::from_slice::<Proof>(&std::fs::read(file_of(&m.id)).ok()?).ok()?;
    (p.version == version && p.place == place(ctx)).then_some(p)
}
fn write(m: &Mod, p: &Proof) {
    if let Ok(t) = serde_json::to_vec(p) {
        let _ = std::fs::write(file_of(&m.id), t);
    }
}
/// There and not emptied. What is in it may change: another mod or the player may edit it.
fn there(ctx: &Ctx, m: &Mod, f: &str) -> bool {
    std::fs::metadata(ctx.resolve(f, m)).is_ok_and(|x| x.len() > 0)
}

fn walk(p: &Path, spec: String, out: &mut Vec<(PathBuf, String)>) {
    if p.is_file() {
        out.push((p.to_path_buf(), spec));
    } else if let Ok(r) = std::fs::read_dir(p) {
        r.flatten().for_each(|e| walk(&e.path(), format!("{spec}{}{}", std::path::MAIN_SEPARATOR, e.file_name().to_string_lossy()), out));
    }
}

/// Only files that came from the package as they are, and only where the game keeps programs: missions, loadouts and copies are the player's to delete.
pub fn remember(ctx: &Ctx, m: &Mod, package: &Path) {
    let sums = net::sums_of(package);
    let mut all = Vec::new();
    for g in m.guarded() {
        let l = g.to_lowercase().replace('/', "\\");
        if l.starts_with("dcs:") || l.starts_with("sg:mods\\") || l.starts_with("sg:scripts\\") {
            walk(&ctx.resolve(&g, m), g, &mut all);
        }
    }
    let files = all.into_iter().filter(|(p, _)| std::fs::read(p).is_ok_and(|b| !b.is_empty() && sums.contains(&net::sha(&b)))).map(|x| x.1).collect();
    write(m, &Proof { version: m.version.clone(), place: place(ctx), files });
}

/// The first file that is gone since the install. Nothing is known about mods put in by hand or by an older launcher.
pub fn lost(ctx: &Ctx, m: &Mod, version: &str) -> Option<String> {
    let f = read(ctx, m, version)?.files.into_iter().find(|f| !there(ctx, m, f))?;
    f.rsplit(['\\', '/']).next().map(String::from)
}

/// Another mod was installed or removed and took some of these files with it on purpose.
pub fn prune(ctx: &Ctx, m: &Mod) {
    let Some(v) = state::load_state().installed.get(&m.id).map(|r| r.version.clone()) else { return };
    if let Some(mut p) = read(ctx, m, &v) {
        let n = p.files.len();
        p.files.retain(|f| there(ctx, m, f));
        if p.files.len() < n {
            write(m, &p);
        }
    }
}

pub fn forget(id: &str) {
    let _ = std::fs::remove_file(file_of(id));
}
