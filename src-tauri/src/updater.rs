use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::{Update, UpdaterExt};

pub const UPDATES_SUPPORTED: bool = cfg!(target_os = "windows");
const PERIODIC_CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

struct ReadyUpdate {
    update: Update,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub struct UpdaterState(Mutex<Option<ReadyUpdate>>);

impl UpdaterState {
    fn with<R>(&self, action: impl FnOnce(&mut Option<ReadyUpdate>) -> R) -> R {
        action(
            &mut self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

pub fn ready_version(app: &AppHandle) -> Option<String> {
    app.state::<UpdaterState>()
        .with(|ready| ready.as_ref().map(|ready| ready.update.version.clone()))
}

async fn download_if_available(
    app: &AppHandle,
) -> Result<Option<String>, tauri_plugin_updater::Error> {
    if ready_version(app).is_some() {
        return Ok(None);
    }
    let Some(update) = app.updater()?.check().await? else {
        return Ok(None);
    };
    let bytes = update.download(|_, _| {}, || {}).await?;
    let version = update.version.clone();
    app.state::<UpdaterState>()
        .with(|ready| *ready = Some(ReadyUpdate { update, bytes }));
    notify(
        app,
        &format!("Claude Usage {version} est prête"),
        "Clique sur l'icône avec le bouton droit, puis sur Redémarrer pour l'installer.",
    );
    Ok(Some(version))
}

pub fn start(app: &AppHandle, on_ready: impl Fn() + Send + 'static) {
    app.manage(UpdaterState::default());
    if !UPDATES_SUPPORTED || cfg!(debug_assertions) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            if let Ok(Some(_)) = download_if_available(&app).await {
                on_ready();
            }
            tokio::time::sleep(PERIODIC_CHECK_INTERVAL).await;
        }
    });
}

pub async fn check_now(app: &AppHandle) -> bool {
    match download_if_available(app).await {
        Ok(Some(_)) => true,
        Ok(None) => {
            if ready_version(app).is_none() {
                notify(
                    app,
                    "Mises à jour",
                    &format!("Claude Usage {} est à jour.", app.package_info().version),
                );
            }
            false
        }
        Err(_) => {
            notify(
                app,
                "Mises à jour",
                "Impossible de vérifier les mises à jour. Réessaie plus tard.",
            );
            false
        }
    }
}

pub fn install_now(app: &AppHandle) {
    let installed = app.state::<UpdaterState>().with(|ready| {
        ready
            .as_ref()
            .map(|ready| ready.update.install(&ready.bytes))
    });
    if let Some(Ok(())) = installed {
        app.restart();
    }
}
