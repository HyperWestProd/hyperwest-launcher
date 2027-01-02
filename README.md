# HyperWest Mods Launcher

Windows launcher for HyperWest Mods (DCS World): install, update and remove mods with one button.
Лаунчер модов HyperWest Mods для DCS World.

## Download / Скачать

**[HyperWestLauncher-Setup.exe](https://github.com/HyperWestProd/hyperwest-launcher/releases/download/dev-build/HyperWestLauncher-Setup.exe)**

The installer puts the launcher into Program Files and creates Start menu and desktop shortcuts.
On first start the launcher asks for the mods folder, Saved Games\DCS and the DCS folder.
The launcher updates itself (blue “Update launcher” banner).

## How it works

- `ui/` — interface (HTML/CSS/JS), 3 languages: `ui/i18n.js`.
- `src-tauri/src/` — Rust: paths, downloads, install/remove, self-update.
- Mods are published in [hyperwest-mods](https://github.com/HyperWestProd/hyperwest-mods); the launcher reads
  its `catalog.json`, downloads the zip into `<mods folder>\HyperWest Mods\packages\<mod>\<version>`,
  checks the sha256 and installs it.
- One mod for several aircraft: give the mods of all aircraft the same `family` in `mod.json` (for example `ipad`), and the launcher
  shows one line with a list of aircraft inside (`ui/planes.js`). Photos and texts of each aircraft: `ui/pages.js`, `mod: '<mod id>'`.
- `safe.rs` — before a change the launcher copies every path of `guard` (`mod.json`), then checks the mod and its neighbours, and puts
  everything back if something fails. `shared` lists big folders used by several mods: they are kept until the last of these mods is removed.
  `src-tauri/known.json` holds `guard`, `shared` and the common family for mods published before these fields existed.
  **A new mod with its own installer must list in `guard` everything its installer changes**, otherwise a failure cannot be taken back.
- Mods that depend on each other (`mod.json`): `needs` `{id, min, ok}` — not installed without that mod (JDAM-ER needs the iPad); publish such a mod
  with `"enabled": false, "enabled_with_needs": true`, so launchers older than 0.3.28 keep it locked. `before` — while that mod is there, this one is neither
  installed nor removed (Lights 0.4 cannot find its lights under Night Shades). `web` — a program to open outside the game (iPad browser setup),
  `runner.purge_args` — removes the player's own data too. UI: `ui/needs.js`.
- `reinstall` (a number in `catalog-base.json` of the mods repo): add 1, and every launcher asks once to install all installed mods again;
  the window closes only after that or after a failure, then a red line stays (`ui/news.js`, `is_stale` in `main.rs`).
- “What’s new” window with pages and pictures: `NEWS` in `ui/news.js`. A new `id` shows it once to everybody who already used the launcher,
  as soon as the catalog has the mods of `need`. It can be opened again in the settings.
- A critical fix has its own window with a red warning sign, shown before “What’s new” and Kira: `ui/crit.js` (`CRIT_ID`, `CRIT_FAM`, `CRIT_VER`).
  It waits until the catalog has the fixed mods; the old ones are updated at the start without a question, together with the mods of `reinstall`.
- `cleanup.rs` — the “DCS cleanup” page: DCS shaders, NVIDIA DXCache, AMD DxCache, D3DSCache, DCS temp files, old logs, auto-recorded
  tracks (these go to the Recycle Bin). It only touches a fixed list of folders and never follows links.
- Pull requests are tested on Windows (`test.yml`), nothing is published from them.
- Every push to `main` builds version `0.3.<build number>` (GitHub Actions) and publishes it to the `dev-build` release
  with `latest.json`, which the launcher reads to offer the update.

## Access code

The launcher asks for an access code. The code and the link to the video that shows it live in `ACCESS.txt` of the private
mods repo (`code: ...`, `video: ...`). The worker reads that file, so changing it needs no deploy and no new launcher version.
The `LAUNCHER_PASSWORD` secret is used only while `ACCESS.txt` has no code.
