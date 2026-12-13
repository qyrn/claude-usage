use crate::{autostart, updater};
use tauri::AppHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Refresh,
    ToggleAutoStart,
    CheckUpdates,
    InstallUpdate,
    Quit,
}

pub enum MenuEntry {
    Action {
        label: String,
        action: MenuAction,
    },
    Checkbox {
        label: String,
        checked: bool,
        action: MenuAction,
    },
    Disabled(String),
    Separator,
}

pub fn menu_entries(app: &AppHandle) -> Vec<MenuEntry> {
    let mut entries = vec![
        MenuEntry::Action {
            label: "Rafraîchir".into(),
            action: MenuAction::Refresh,
        },
        MenuEntry::Checkbox {
            label: "Lancer au démarrage".into(),
            checked: autostart::is_enabled(app),
            action: MenuAction::ToggleAutoStart,
        },
        MenuEntry::Separator,
    ];
    if updater::UPDATES_SUPPORTED {
        entries.push(match updater::ready_version(app) {
            Some(version) => MenuEntry::Action {
                label: format!("Redémarrer pour installer la {version}"),
                action: MenuAction::InstallUpdate,
            },
            None => MenuEntry::Action {
                label: "Rechercher des mises à jour".into(),
                action: MenuAction::CheckUpdates,
            },
        });
    }
    entries.push(MenuEntry::Disabled(format!(
        "Version {}",
        app.package_info().version
    )));
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::Action {
        label: "Quitter".into(),
        action: MenuAction::Quit,
    });
    entries
}
