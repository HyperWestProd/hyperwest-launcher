fn main() {
    // The launcher writes into the DCS folder (often in Program Files),
    // so Windows must start it with administrator rights.
    let manifest = include_str!("windows-app-manifest.xml");
    let attrs = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new().app_manifest(manifest));
    tauri_build::try_build(attrs).expect("failed to run tauri-build");
}
