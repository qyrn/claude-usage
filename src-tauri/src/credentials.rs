use crate::usage::{UsageError, UsageErrorKind};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn credentials_path() -> PathBuf {
    let config_dir = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".claude")))
        .unwrap_or_default();
    config_dir.join(".credentials.json")
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default()
}

pub async fn read_access_token() -> Result<String, UsageError> {
    let missing = || {
        UsageError::new(
            UsageErrorKind::Auth,
            "Identifiants Claude Code introuvables. Connecte-toi avec claude puis /login.",
        )
    };
    let raw = tokio::fs::read_to_string(credentials_path())
        .await
        .map_err(|_| missing())?;
    let credentials: Value = serde_json::from_str(&raw).map_err(|_| missing())?;
    let oauth = &credentials["claudeAiOauth"];
    let access_token = oauth["accessToken"].as_str().ok_or_else(|| {
        UsageError::new(
            UsageErrorKind::Auth,
            "Pas de connexion Claude (abonnement) dans Claude Code.",
        )
    })?;
    if let Some(expires_at) = oauth["expiresAt"].as_u64()
        && u128::from(expires_at) <= now_millis()
    {
        return Err(UsageError::new(
            UsageErrorKind::Auth,
            "Token expiré. Lance Claude Code une fois pour le rafraîchir.",
        ));
    }
    Ok(access_token.to_owned())
}
