fn main() {
    // Only commands named here exist for the page, and each still needs a capability.
    let app = tauri_build::AppManifest::new().commands(&["core"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(app)).expect("tauri build script");
}
