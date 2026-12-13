use crate::tray_icon::IconPixels;
use crate::tray_menu::{MenuAction, MenuEntry, menu_entries};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, PhysicalPosition, Wry};

const ALL_ACTIONS: [MenuAction; 5] = [
    MenuAction::Refresh,
    MenuAction::ToggleAutoStart,
    MenuAction::CheckUpdates,
    MenuAction::InstallUpdate,
    MenuAction::Quit,
];

fn action_id(action: MenuAction) -> &'static str {
    match action {
        MenuAction::Refresh => "refresh",
        MenuAction::ToggleAutoStart => "toggle-autostart",
        MenuAction::CheckUpdates => "check-updates",
        MenuAction::InstallUpdate => "install-update",
        MenuAction::Quit => "quit",
    }
}

fn action_from_id(id: &str) -> Option<MenuAction> {
    ALL_ACTIONS
        .into_iter()
        .find(|action| action_id(*action) == id)
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for entry in menu_entries(app) {
        match entry {
            MenuEntry::Action { label, action } => {
                menu.append(&MenuItem::with_id(
                    app,
                    action_id(action),
                    label,
                    true,
                    None::<&str>,
                )?)?;
            }
            MenuEntry::Checkbox {
                label,
                checked,
                action,
            } => {
                menu.append(&CheckMenuItem::with_id(
                    app,
                    action_id(action),
                    label,
                    true,
                    checked,
                    None::<&str>,
                )?)?;
            }
            MenuEntry::Disabled(label) => {
                menu.append(&MenuItem::new(app, label, false, None::<&str>)?)?;
            }
            MenuEntry::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }
    Ok(menu)
}

fn to_image(pixels: &IconPixels) -> Image<'static> {
    Image::new_owned(pixels.rgba.clone(), pixels.size, pixels.size)
}

pub struct TrayController {
    tray: TrayIcon,
    app: AppHandle,
}

impl TrayController {
    pub async fn install(app: &AppHandle, initial_icon: &IconPixels) -> tauri::Result<Self> {
        let tray = TrayIconBuilder::with_id("usage")
            .icon(to_image(initial_icon))
            .menu(&build_menu(app)?)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| {
                if let Some(action) = action_from_id(event.id().as_ref()) {
                    crate::run_menu_action(app, action);
                }
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    rect,
                    ..
                } = event
                {
                    let scale = tray
                        .app_handle()
                        .primary_monitor()
                        .ok()
                        .flatten()
                        .map_or(1.0, |monitor| monitor.scale_factor());
                    let position = rect.position.to_physical::<f64>(scale);
                    let size = rect.size.to_physical::<f64>(scale);
                    let center = PhysicalPosition::new(
                        position.x + size.width / 2.0,
                        position.y + size.height / 2.0,
                    );
                    crate::toggle_panel(tray.app_handle(), Some(center));
                }
            })
            .build(app)?;
        Ok(Self {
            tray,
            app: app.clone(),
        })
    }

    pub fn show_usage(&self, icon: Option<&IconPixels>, tooltip: Option<String>) {
        if let Some(icon) = icon {
            let _ = self.tray.set_icon(Some(to_image(icon)));
        }
        if let Some(tooltip) = tooltip {
            let _ = self.tray.set_tooltip(Some(tooltip));
        }
    }

    pub fn refresh_menu(&self) {
        if let Ok(menu) = build_menu(&self.app) {
            let _ = self.tray.set_menu(Some(menu));
        }
    }
}
