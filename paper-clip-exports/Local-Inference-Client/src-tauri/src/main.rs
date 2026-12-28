#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(not(unix))]
compile_error!(
    "Windows inherited-handle transport is not implemented; do not claim Windows support."
);
use local_inference_core::backend::{Backend, Failure, Message};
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
) -> Reply<()> {
    let backend = backend.inner().clone();
    backend.check_generation(expected_generation)?;
    tauri::async_runtime::spawn_blocking(move || {
        backend.load(expected_generation, &model_id, context)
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
    context: u32,
) -> Reply<()> {
    backend.chat(
        expected_generation,
        request_id,
        &model_id,
        messages,
        context,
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
// These commands deliberately fail closed until their product acceptance tests
// pass. Synthetic secure/ Session must never be wired to this command surface.
#[tauri::command(rename_all = "camelCase")]
fn api_open(backend: State<'_, Backend>, expected_generation: u64, port: u16) -> Reply<()> {
    backend.check_generation(expected_generation)?;
    let _ = port;
    Err(unavailable())
}
#[tauri::command(rename_all = "camelCase")]
fn api_close(backend: State<'_, Backend>, expected_generation: u64) -> Reply<()> {
    backend.check_generation(expected_generation)?;
    Ok(())
}
#[tauri::command(rename_all = "camelCase")]
fn api_probe(backend: State<'_, Backend>, expected_generation: u64) -> Reply<Value> {
    backend.check_generation(expected_generation)?;
    Err(unavailable())
}
#[tauri::command(rename_all = "camelCase")]
fn api_client_select(backend: State<'_, Backend>, expected_generation: u64) -> Reply<()> {
    backend.check_generation(expected_generation)?;
    Err(unavailable())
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
fn main() {
    let app = tauri::Builder::default()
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
            tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("Local Inference Client")
            .inner_size(1100.0, 800.0)
            .incognito(true)
            .on_navigation(|url| {
                url.scheme() == "tauri" || url.as_str().starts_with("http://tauri.localhost/")
            })
            .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                window.state::<Backend>().shutdown();
            }
        })
        .invoke_handler(tauri::generate_handler![
            client_snapshot,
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
            api_client_select,
            model_estimate,
            model_download,
            download_cancel
        ])
        .build(tauri::generate_context!())
        .expect("Local Inference Client setup failed");
    app.run(|handle, event| {
        if matches!(
            event,
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
        ) {
            handle.state::<Backend>().shutdown();
        }
    });
}
