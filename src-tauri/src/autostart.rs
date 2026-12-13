use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

const INITIALIZED_MARKER: &str = "autostart-initialized";

pub fn is_enabled(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

pub fn set_enabled(app: &AppHandle, enabled: bool) {
    let autolaunch = app.autolaunch();
    let _ = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
}

pub fn enable_on_first_run(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let Ok(data_dir) = app.path().app_data_dir() else {
        return;
    };
    let marker = data_dir.join(INITIALIZED_MARKER);
    if marker.exists() {
        return;
    }
    set_enabled(app, true);
    let _ = std::fs::create_dir_all(&data_dir).and_then(|()| std::fs::write(marker, ""));
}
