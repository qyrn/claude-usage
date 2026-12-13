use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, LogicalSize, Manager, Monitor, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

pub const PANEL_LABEL: &str = "panel";
const PANEL_WIDTH: f64 = 320.0;
const MIN_PANEL_HEIGHT: f64 = 120.0;
const MAX_PANEL_HEIGHT: f64 = 600.0;
const EDGE_GAP: f64 = 10.0;
const ASSUMED_TASKBAR_HEIGHT: f64 = 48.0;
const INITIAL_PANEL_HEIGHT: f64 = 240.0;
const REOPEN_GUARD: Duration = Duration::from_millis(250);

#[derive(Default)]
struct PanelPlacement {
    hidden_at: Option<Instant>,
    anchor: Option<PhysicalPosition<f64>>,
}

#[derive(Default)]
pub struct PanelState(Mutex<PanelPlacement>);

impl PanelState {
    fn with<R>(&self, action: impl FnOnce(&mut PanelPlacement) -> R) -> R {
        action(
            &mut self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
}

pub fn install(app: &AppHandle) {
    app.manage(PanelState::default());
}

pub fn panel_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(PANEL_LABEL)
}

fn create_panel(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window =
        WebviewWindowBuilder::new(app, PANEL_LABEL, WebviewUrl::App("panel/index.html".into()))
            .title("Usage Claude")
            .inner_size(PANEL_WIDTH, INITIAL_PANEL_HEIGHT)
            .visible(false)
            .decorations(false)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .background_color(tauri::window::Color(0x1b, 0x1a, 0x18, 0xff))
            .build()?;
    let handle = app.clone();
    let panel = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            handle
                .state::<PanelState>()
                .with(|placement| placement.hidden_at = Some(Instant::now()));
            let _ = panel.destroy();
        }
        if let WindowEvent::Destroyed = event {
            crate::memory::release_freed_memory();
        }
    });
    Ok(window)
}

pub fn toggle(app: &AppHandle, anchor: Option<PhysicalPosition<f64>>) -> bool {
    if let Some(window) = panel_window(app) {
        let _ = window.destroy();
        return false;
    }
    let recently_hidden = app.state::<PanelState>().with(|placement| {
        placement
            .hidden_at
            .is_some_and(|hidden_at| hidden_at.elapsed() < REOPEN_GUARD)
    });
    if recently_hidden {
        return false;
    }
    let usable_anchor = anchor.filter(|point| point.x > 0.0 || point.y > 0.0);
    app.state::<PanelState>()
        .with(|placement| placement.anchor = usable_anchor);
    create_panel(app).is_ok()
}

pub fn set_content_height(app: &AppHandle, height: f64) {
    let Some(window) = panel_window(app) else {
        return;
    };
    let clamped_height = height.ceil().clamp(MIN_PANEL_HEIGHT, MAX_PANEL_HEIGHT);
    let size = LogicalSize::new(PANEL_WIDTH, clamped_height);
    let _ = window.set_min_size(Some(size));
    let _ = window.set_max_size(Some(size));
    let _ = window.set_size(size);
    let anchor = app.state::<PanelState>().with(|placement| placement.anchor);
    position_near(app, &window, anchor);
    if !window.is_visible().unwrap_or(true) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn monitor_for(app: &AppHandle, anchor: Option<PhysicalPosition<f64>>) -> Option<Monitor> {
    anchor
        .and_then(|point| app.monitor_from_point(point.x, point.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
}

fn position_near(app: &AppHandle, window: &WebviewWindow, anchor: Option<PhysicalPosition<f64>>) {
    let (Some(monitor), Ok(size)) = (monitor_for(app, anchor), window.outer_size()) else {
        return;
    };
    let scale = monitor.scale_factor();
    let work_area = monitor.work_area();
    let left = f64::from(work_area.position.x);
    let top = f64::from(work_area.position.y);
    let right = left + f64::from(work_area.size.width);
    let mut bottom = top + f64::from(work_area.size.height);
    let anchor = anchor.unwrap_or_else(|| {
        if work_area.size.height == monitor.size().height {
            bottom -= ASSUMED_TASKBAR_HEIGHT * scale;
        }
        PhysicalPosition::new(right, bottom)
    });
    let width = f64::from(size.width);
    let height = f64::from(size.height);
    let gap = EDGE_GAP * scale;
    let x = (anchor.x - width / 2.0)
        .min(right - width - gap)
        .max(left + gap);
    let taskbar_at_bottom = anchor.y > f64::midpoint(top, bottom);
    let y = if taskbar_at_bottom {
        bottom - height - gap
    } else {
        top + gap
    };
    let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}
