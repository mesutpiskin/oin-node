fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "client_snapshot",
            "system_metrics",
            "model_preferences",
            "profiles",
            "catalog_search",
            "model_pick",
            "model_import",
            "model_load",
            "model_unload",
            "model_remove",
            "chat_start",
            "chat_cancel",
            "api_open",
            "api_close",
            "api_probe",
            "model_estimate",
            "model_download",
            "download_cancel",
        ]),
    ))
    .expect("Tauri build configuration");
}
