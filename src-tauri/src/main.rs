#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(not(unix))]
compile_error!(
    "Windows inherited-handle transport is not implemented; do not claim Windows support."
);
mod desktop;
use local_inference_core::backend::{Backend, Failure, Message};
use local_inference_core::{
    api::Sharing,
    engine::{LoadSettings, Sampling},
};
use serde_json::Value;
use std::sync::Arc;
use tauri::{Emitter, Manager, State};
type Reply<T> = Result<T, Failure>;
fn unavailable() -> Failure {
    Failure {
        code: "UNAVAILABLE",
    }
}

#[tauri::command]
fn client_snapshot(backend: State<'_, Backend>) -> Value {
    backend.snapshot()
}
#[tauri::command(rename_all = "camelCase")]
async fn model_pick(backend: State<'_, Backend>, expected_generation: u64) -> Reply<Option<Value>> {
    backend.check_generation(expected_generation)?;
    let file = rfd::AsyncFileDialog::new()
        .add_filter("GGUF", &["gguf"])
        .pick_file()
        .await;
    backend.check_generation(expected_generation)?;
    file.map(|f| backend.select(expected_generation, f.path().to_path_buf()))
        .transpose()
}
#[tauri::command(rename_all = "camelCase")]
async fn model_import(
    backend: State<'_, Backend>,
    expected_generation: u64,
    selection_id: String,
    accept_unverified: bool,
) -> Reply<()> {
    let backend = backend.inner().clone();
    backend.check_generation(expected_generation)?;
    tauri::async_runtime::spawn_blocking(move || {
        backend.import(expected_generation, &selection_id, accept_unverified)
    })
    .await
    .map_err(|_| unavailable())?
}
#[tauri::command(rename_all = "camelCase")]
async fn model_load(
    backend: State<'_, Backend>,
    expected_generation: u64,
    model_id: String,
    context: u32,
    settings: Option<LoadSettings>,
) -> Reply<()> {
    let backend = backend.inner().clone();
    backend.check_generation(expected_generation)?;
    tauri::async_runtime::spawn_blocking(move || match settings {
        Some(opts) => backend.load_configured(expected_generation, &model_id, opts),
        None => backend.load(expected_generation, &model_id, context),
    })
    .await
    .map_err(|_| unavailable())?
}
#[tauri::command(rename_all = "camelCase")]
async fn model_unload(backend: State<'_, Backend>, expected_generation: u64) -> Reply<()> {
    let backend = backend.inner().clone();
    backend.check_generation(expected_generation)?;
    tauri::async_runtime::spawn_blocking(move || backend.unload(expected_generation))
        .await
        .map_err(|_| unavailable())?
}
#[tauri::command(rename_all = "camelCase")]
async fn model_remove(
    backend: State<'_, Backend>,
    expected_generation: u64,
    model_id: String,
) -> Reply<()> {
    let backend = backend.inner().clone();
    backend.check_generation(expected_generation)?;
    tauri::async_runtime::spawn_blocking(move || backend.remove(expected_generation, &model_id))
        .await
        .map_err(|_| unavailable())?
}
#[tauri::command(rename_all = "camelCase")]
fn chat_start(
    backend: State<'_, Backend>,
    expected_generation: u64,
    request_id: String,
    model_id: String,
    messages: Vec<Message>,
    sampling: Option<Sampling>,
    context: u32,
) -> Reply<()> {
    backend.chat_configured(
        expected_generation,
        request_id,
        &model_id,
        messages,
        context,
        sampling.unwrap_or_default(),
        None,
    )
}
#[tauri::command(rename_all = "camelCase")]
async fn chat_cancel(
    backend: State<'_, Backend>,
    expected_generation: u64,
    request_id: String,
) -> Reply<()> {
    let backend = backend.inner().clone();
    backend.check_generation(expected_generation)?;
    tauri::async_runtime::spawn_blocking(move || backend.cancel(expected_generation, &request_id))
        .await
        .map_err(|_| unavailable())?
}
#[tauri::command(rename_all = "camelCase")]
fn api_open(
    backend: State<'_, Backend>,
    sharing: State<'_, Sharing>,
    expected_generation: u64,
    port: u16,
    address: String,
) -> Reply<Value> {
    if port < 1024 {
        return Err(unavailable());
    }
    sharing.start(
        backend.inner().clone(),
        expected_generation,
        address.parse().map_err(|_| unavailable())?,
        port,
    )
}
#[tauri::command(rename_all = "camelCase")]
fn api_close(
    backend: State<'_, Backend>,
    sharing: State<'_, Sharing>,
    expected_generation: u64,
) -> Reply<()> {
    sharing.close(&backend, expected_generation)
}
#[tauri::command(rename_all = "camelCase")]
fn api_probe(
    backend: State<'_, Backend>,
    sharing: State<'_, Sharing>,
    expected_generation: u64,
) -> Reply<Value> {
    backend.check_generation(expected_generation)?;
    Ok(sharing.info())
}
#[tauri::command(rename_all = "camelCase")]
fn model_estimate(
    backend: State<'_, Backend>,
    expected_generation: u64,
    model_id: String,
    context: u32,
) -> Reply<()> {
    backend.estimate(expected_generation, &model_id, context)
}
#[tauri::command(rename_all = "camelCase")]
async fn model_download(
    backend: State<'_, Backend>,
    expected_generation: u64,
    catalog_id: String,
) -> Reply<()> {
    let backend = backend.inner().clone();
    backend.check_generation(expected_generation)?;
    tauri::async_runtime::spawn_blocking(move || backend.download(expected_generation, &catalog_id))
        .await
        .map_err(|_| unavailable())?
}
#[tauri::command(rename_all = "camelCase")]
fn download_cancel(backend: State<'_, Backend>, expected_generation: u64) -> Reply<()> {
    backend.cancel_download(expected_generation)
}
// Only typed, non-conversation settings may cross the persistence boundary.
#[tauri::command(rename_all = "camelCase")]
fn model_preferences(
    app: tauri::AppHandle,
    backend: State<'_, Backend>,
    expected_generation: u64,
    model_id: String,
    settings: Option<LoadSettings>,
    sampling: Option<Sampling>,
) -> Reply<Value> {
    backend.check_generation(expected_generation)?;
    use local_inference_core::preferences::{access, Preferences};
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|_| unavailable())?
        .join("preferences");
    let update = match (settings, sampling) {
        (Some(settings), Some(sampling)) => Some(Preferences { settings, sampling }),
        (None, None) => None,
        _ => {
            return Err(Failure {
                code: "INVALID_SETTINGS",
            })
        }
    };
    let result = access(&dir, &model_id, update).map_err(|code| Failure { code })?;
    serde_json::to_value(result).map_err(|_| unavailable())
}

#[tauri::command(rename_all = "camelCase")]
fn profiles(
    app: tauri::AppHandle,
    backend: State<'_, Backend>,
    expected_generation: u64,
    name: Option<String>,
    values: Option<local_inference_core::preferences::Preferences>,
) -> Reply<Value> {
    backend.check_generation(expected_generation)?;
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|_| unavailable())?
        .join("preferences");
    let result = local_inference_core::preferences::profiles(&dir, name, values)
        .map_err(|code| Failure { code })?;
    serde_json::to_value(result).map_err(|_| unavailable())
}
#[tauri::command(rename_all = "camelCase")]
async fn catalog_search(
    backend: State<'_, Backend>,
    expected_generation: u64,
    query: String,
) -> Reply<Value> {
    backend.check_generation(expected_generation)?;
    local_inference_core::catalog::search(&query)
        .await
        .map_err(|code| Failure { code })
}
#[tauri::command]
async fn system_metrics() -> Reply<Value> {
    tauri::async_runtime::spawn_blocking(local_inference_core::telemetry::sample)
        .await
        .map_err(|_| unavailable())
}
fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let directory = app.path().app_data_dir()?.join("models");
            let helper = app.path().resource_dir()?.join("engine/inference-helper");
            let backend = Backend::new(
                directory,
                helper,
                Arc::new(move |name, payload| {
                    let _ = handle.emit(name, payload);
                }),
            );
            app.manage(backend);
            app.manage(Sharing::default());
            tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("OIN Node")
            .inner_size(1180.0, 800.0)
            .min_inner_size(880.0, 600.0)
            .incognito(true)
            .on_navigation(|url| {
                url.scheme() == "tauri" || url.as_str().starts_with("http://tauri.localhost/")
            })
            .build()?;
            desktop::setup(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window
                    .state::<desktop::Session>()
                    .stay
                    .load(std::sync::atomic::Ordering::Acquire)
                {
                    api.prevent_close();
                    let _ = window.hide();
                    return;
                }
                let backend = window.state::<Backend>();
                let _ = window
                    .state::<Sharing>()
                    .close(&backend, backend.snapshot()["generation"].as_u64().unwrap());
                backend.shutdown();
                window.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            client_snapshot,
            system_metrics,
            model_preferences,
            profiles,
            catalog_search,
            model_pick,
            model_import,
            model_load,
            model_unload,
            model_remove,
            chat_start,
            chat_cancel,
            api_open,
            api_close,
            api_probe,
            model_estimate,
            model_download,
            download_cancel
        ])
        .build(tauri::generate_context!())
        .expect("OIN Node setup failed");
    app.run(|handle, event| {
        if matches!(event, tauri::RunEvent::Reopen { .. }) {
            desktop::show(handle);
        }
        if matches!(
            event,
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
        ) {
            let backend = handle.state::<Backend>();
            let _ = handle
                .state::<Sharing>()
                .close(&backend, backend.snapshot()["generation"].as_u64().unwrap());
            backend.shutdown();
        }
    });
}
