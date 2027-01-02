//! Native-only lifecycle controls. There is no updater or tray IPC for the WebView.
use super::*;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle,
};
use tauri_plugin_updater::UpdaterExt;

const PUBLIC_KEY: &str = match option_env!("OIN_UPDATE_PUBLIC_KEY") {
    Some(key) => key,
    None => "",
};
const FEED: &str = "https://github.com/mesutpiskin/oin-node/releases/latest/download/latest.json";

#[derive(Default)]
pub struct Session {
    pub stay: AtomicBool,
    checking: AtomicBool,
}

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
pub fn stop(app: &AppHandle) {
    let backend = app.state::<Backend>();
    let generation = backend.snapshot()["generation"].as_u64().unwrap();
    let _ = app.state::<Sharing>().close(&backend, generation);
}

fn notify(message: &str) {
    rfd::MessageDialog::new()
        .set_title("OIN Node")
        .set_description(message)
        .show();
}

fn installable(snapshot: &Value) -> bool {
    snapshot["busy"] == false
        && snapshot["model"].is_null()
        && snapshot["api"]["enabled"] == false
        && snapshot["download"].is_null()
}

async fn update(
    app: &AppHandle,
    manual: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let updater = app
        .updater_builder()
        .pubkey(PUBLIC_KEY.trim())
        .endpoints(vec![FEED.parse()?])?
        .timeout(Duration::from_secs(90))
        .build()?;
    let Some(release) = updater.check().await? else {
        if manual {
            notify("You are running the latest available version.")
        }
        return Ok(());
    };
    let expected=format!("https://github.com/mesutpiskin/oin-node/releases/download/v{}/OIN-Node-macos-arm64.app.tar.gz",release.version);
    if release.download_url.as_str() != expected {
        return Err("unexpected update location".into());
    }
    let ready = || installable(&app.state::<Backend>().snapshot());
    if !ready() {
        notify("An update is available. Stop sharing, finish transfers and unload the model before updating.");
        return Ok(());
    }
    let consent=rfd::AsyncMessageDialog::new().set_title("OIN Node update")
       .set_description(format!("Download and verify version {}? Installation restarts OIN Node and clears this conversation.",release.version))
       .set_buttons(rfd::MessageButtons::YesNo).show().await;
    if consent != rfd::MessageDialogResult::Yes {
        return Ok(());
    }
    let bytes = release.download(|_, _| {}, || {}).await?;
    if !ready() {
        notify("The app is in use. Check again when idle.");
        return Ok(());
    }
    release.install(bytes)?;
    app.restart()
}
fn check(app: &AppHandle, manual: bool) {
    if PUBLIC_KEY.trim().is_empty() {
        if manual {
            let _ = std::process::Command::new("/usr/bin/open")
                .arg("https://github.com/mesutpiskin/oin-node/releases")
                .spawn();
        }
        return;
    }
    if app.state::<Session>().checking.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if update(&app, manual).await.is_err() && manual {
            notify("No verified update could be installed. Check the published releases and your connection.");
        }
        app.state::<Session>()
            .checking
            .store(false, Ordering::Release);
    });
}

pub fn setup(app: &tauri::App) -> tauri::Result<()> {
    app.manage(Session::default());
    let flag = app.path().app_data_dir()?.join("check-on-start");
    let signed = !PUBLIC_KEY.trim().is_empty();
    let item = |id, label| MenuItem::with_id(app, id, label, true, None::<&str>);
    let reopen = item("oin.show", "Show OIN Node")?;
    let hide = item("oin.hide", "Hide window")?;
    let stop_item = item("oin.stop", "Stop sharing")?;
    let stay = CheckMenuItem::with_id(
        app,
        "oin.stay",
        "Keep running on close (this session)",
        true,
        false,
        None::<&str>,
    )?;
    let updates = item(
        "oin.check",
        if signed {
            "Check for updates…"
        } else {
            "View releases…"
        },
    )?;
    let auto = CheckMenuItem::with_id(
        app,
        "oin.auto",
        "Check for updates at startup",
        signed,
        signed && flag.is_file(),
        None::<&str>,
    )?;
    let quit = item("oin.quit", "Quit OIN Node")?;
    let menu = Menu::with_items(
        app,
        &[&reopen, &hide, &stay, &stop_item, &updates, &auto, &quit],
    )?;
    let on_start = auto.is_checked()?;
    TrayIconBuilder::new()
        .title("OIN")
        .tooltip("OIN Node")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "oin.show" => show(app),
            "oin.hide" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            "oin.stay" => app
                .state::<Session>()
                .stay
                .store(stay.is_checked().unwrap_or(false), Ordering::Release),
            "oin.stop" => {
                stop(app);
                let _ = app.emit("api:refresh", ());
            }
            "oin.check" => check(app, true),
            "oin.auto" if signed => {
                let enabled = auto.is_checked().unwrap_or(false);
                let result = if enabled {
                    std::fs::create_dir_all(flag.parent().unwrap())
                        .and_then(|_| std::fs::write(&flag, b"1"))
                } else {
                    std::fs::remove_file(&flag)
                };
                if result.is_err() {
                    let _ = auto.set_checked(flag.is_file());
                    notify("Could not save the update preference.")
                }
            }
            "oin.quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    if on_start {
        check(app.handle(), false);
    }
    Ok(())
}

#[test]
fn updates_require_an_idle_node() {
    let mut s =
        serde_json::json!({"busy":false,"model":null,"api":{"enabled":false},"download":null});
    assert!(installable(&s));
    for key in ["model", "download", "busy"] {
        let mut working = s.clone();
        working[key] = true.into();
        assert!(!installable(&working));
    }
    s["api"]["enabled"] = true.into();
    assert!(!installable(&s));
}
