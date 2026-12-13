mod autostart;
mod credentials;
mod daily_budget;
mod memory;
mod panel_window;
mod timestamp;
#[cfg(target_os = "linux")]
#[path = "tray_linux.rs"]
mod tray;
#[cfg(not(target_os = "linux"))]
#[path = "tray_desktop.rs"]
mod tray;
mod tray_icon;
mod tray_menu;
mod updater;
mod usage;
mod usage_client;
mod usage_monitor;

use daily_budget::DailyBudgetTracker;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, State};
use tray::TrayController;
use tray_menu::MenuAction;
use usage::UsageState;
use usage_monitor::UsageMonitor;

const STATE_EVENT: &str = "usage:state";
const MAX_TOOLTIP_CHARS: usize = 127;

struct TrayPresenter {
    controller: TrayController,
    shown: Mutex<(String, String)>,
}

fn primary_scale_factor(app: &AppHandle) -> f64 {
    app.primary_monitor()
        .ok()
        .flatten()
        .map_or(1.0, |monitor| monitor.scale_factor())
}

fn tooltip_for(state: &UsageState) -> String {
    let Some(snapshot) = &state.snapshot else {
        let reason = state
            .error
            .as_ref()
            .map_or("chargement...", |error| error.message.as_str());
        return format!("Claude : {reason}");
    };
    let mut lines: Vec<String> = snapshot
        .limits
        .iter()
        .map(|limit| format!("{} : {} %", limit.label, limit.percent.round()))
        .collect();
    if let Some(error) = &state.error {
        lines.push(error.message.clone());
    }
    lines.join("\n").chars().take(MAX_TOOLTIP_CHARS).collect()
}

fn present_state(app: &AppHandle, state: &UsageState) {
    if let Some(presenter) = app.try_state::<TrayPresenter>() {
        let session_percent = state
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.session_percent());
        let scale_factor = primary_scale_factor(app);
        let icon_key = format!("{session_percent:?}@{scale_factor}");
        let tooltip = tooltip_for(state);
        let mut shown = presenter
            .shown
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let icon = (shown.0 != icon_key)
            .then(|| tray_icon::render_tray_icon(session_percent, scale_factor));
        let changed_tooltip = (shown.1 != tooltip).then(|| tooltip.clone());
        if icon.is_some() || changed_tooltip.is_some() {
            presenter
                .controller
                .show_usage(icon.as_ref(), changed_tooltip);
        }
        *shown = (icon_key, tooltip);
    }
    let _ = app.emit_to(panel_window::PANEL_LABEL, STATE_EVENT, state);
}

fn monitor(app: &AppHandle) -> Arc<UsageMonitor> {
    app.state::<Arc<UsageMonitor>>().inner().clone()
}

fn refresh_tray_menu(app: &AppHandle) {
    if let Some(presenter) = app.try_state::<TrayPresenter>() {
        presenter.controller.refresh_menu();
    }
}

pub(crate) fn toggle_panel(app: &AppHandle, anchor: Option<PhysicalPosition<f64>>) {
    if !panel_window::toggle(app, anchor) {
        return;
    }
    let usage_monitor = monitor(app);
    let _ = app.emit_to(
        panel_window::PANEL_LABEL,
        STATE_EVENT,
        usage_monitor.state(),
    );
    tauri::async_runtime::spawn(async move { usage_monitor.refresh_if_stale().await });
}

pub(crate) fn run_menu_action(app: &AppHandle, action: MenuAction) {
    match action {
        MenuAction::Refresh => {
            let usage_monitor = monitor(app);
            tauri::async_runtime::spawn(async move { usage_monitor.refresh().await });
        }
        MenuAction::ToggleAutoStart => {
            autostart::set_enabled(app, !autostart::is_enabled(app));
            refresh_tray_menu(app);
        }
        MenuAction::CheckUpdates => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if updater::check_now(&app).await {
                    refresh_tray_menu(&app);
                }
            });
        }
        MenuAction::InstallUpdate => updater::install_now(app),
        MenuAction::Quit => app.exit(0),
    }
}

#[tauri::command]
fn request_state(usage_monitor: State<'_, Arc<UsageMonitor>>) -> UsageState {
    usage_monitor.state()
}

#[tauri::command]
fn refresh(app: AppHandle) {
    run_menu_action(&app, MenuAction::Refresh);
}

#[tauri::command]
fn report_content_height(app: AppHandle, height: f64) {
    if height.is_finite() {
        panel_window::set_content_height(&app, height);
    }
}

fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    panel_window::install(app);
    autostart::enable_on_first_run(app);
    let ready_handle = app.clone();
    updater::start(app, move || refresh_tray_menu(&ready_handle));

    let initial_icon = tray_icon::render_tray_icon(None, primary_scale_factor(app));
    let controller = tauri::async_runtime::block_on(TrayController::install(app, &initial_icon))?;
    app.manage(TrayPresenter {
        controller,
        shown: Mutex::new((String::new(), String::new())),
    });

    let state_handle = app.clone();
    let daily_budget_store = app
        .path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("daily-budget.json"));
    let usage_monitor = UsageMonitor::new(
        Box::new(move |state| present_state(&state_handle, state)),
        DailyBudgetTracker::load(daily_budget_store),
    );
    app.manage(usage_monitor.clone());
    tauri::async_runtime::spawn(usage_monitor.run());
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            toggle_panel(app, None)
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("claude-usage")
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            request_state,
            refresh,
            report_content_height
        ])
        .setup(|app| setup(app.handle()))
        .build(tauri::generate_context!())
        .map(|app| {
            app.run(|_, event| {
                if let RunEvent::ExitRequested {
                    code: None, api, ..
                } = event
                {
                    api.prevent_exit();
                }
            });
        })
        .unwrap_or_else(|error| eprintln!("Claude Usage n'a pas pu démarrer : {error}"));
}
