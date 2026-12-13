use crate::tray_icon::IconPixels;
use crate::tray_menu::{MenuAction, MenuEntry, menu_entries};
use ksni::TrayMethods;
use tauri::{AppHandle, PhysicalPosition};

const TRAY_TITLE: &str = "Usage Claude";
const LEGACY_ELECTRON_TRAY_ID: &str = "claude-usage_status_icon_1";

struct UsageTray {
    app: AppHandle,
    icon: Vec<ksni::Icon>,
    tooltip: String,
}

impl ksni::Tray for UsageTray {
    fn id(&self) -> String {
        LEGACY_ELECTRON_TRAY_ID.into()
    }

    fn title(&self) -> String {
        TRAY_TITLE.into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: TRAY_TITLE.into(),
            description: self.tooltip.clone(),
            ..Default::default()
        }
    }

    fn activate(&mut self, x: i32, y: i32) {
        crate::toggle_panel(
            &self.app,
            Some(PhysicalPosition::new(f64::from(x), f64::from(y))),
        );
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{CheckmarkItem, StandardItem};
        let on_activate = |action: MenuAction| {
            Box::new(move |tray: &mut Self| crate::run_menu_action(&tray.app, action))
        };
        menu_entries(&self.app)
            .into_iter()
            .map(|entry| match entry {
                MenuEntry::Action { label, action } => StandardItem {
                    label,
                    activate: on_activate(action),
                    ..Default::default()
                }
                .into(),
                MenuEntry::Checkbox {
                    label,
                    checked,
                    action,
                } => CheckmarkItem {
                    label,
                    checked,
                    activate: on_activate(action),
                    ..Default::default()
                }
                .into(),
                MenuEntry::Disabled(label) => StandardItem {
                    label,
                    enabled: false,
                    ..Default::default()
                }
                .into(),
                MenuEntry::Separator => ksni::MenuItem::Separator,
            })
            .collect()
    }
}

fn to_ksni_icon(pixels: &IconPixels) -> ksni::Icon {
    let size = i32::try_from(pixels.size).unwrap_or(16);
    ksni::Icon {
        width: size,
        height: size,
        data: pixels
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[red, green, blue, alpha]| [alpha, red, green, blue])
            .collect(),
    }
}

pub struct TrayController {
    handle: ksni::Handle<UsageTray>,
}

impl TrayController {
    pub async fn install(app: &AppHandle, initial_icon: &IconPixels) -> Result<Self, ksni::Error> {
        let tray = UsageTray {
            app: app.clone(),
            icon: vec![to_ksni_icon(initial_icon)],
            tooltip: String::new(),
        };
        Ok(Self {
            handle: tray.spawn().await?,
        })
    }

    pub fn show_usage(&self, icon: Option<&IconPixels>, tooltip: Option<String>) {
        let handle = self.handle.clone();
        let icon = icon.map(to_ksni_icon);
        tauri::async_runtime::spawn(async move {
            handle
                .update(move |tray| {
                    if let Some(icon) = icon {
                        tray.icon = vec![icon];
                    }
                    if let Some(tooltip) = tooltip {
                        tray.tooltip = tooltip;
                    }
                })
                .await;
        });
    }

    pub fn refresh_menu(&self) {
        let handle = self.handle.clone();
        tauri::async_runtime::spawn(async move {
            handle.update(|_| {}).await;
        });
    }
}
