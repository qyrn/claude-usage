use crate::usage::{ExtraSpend, UsageError, UsageErrorKind, UsageLimit, UsageSnapshot};
use serde_json::Value;
use std::sync::LazyLock;
use std::time::{Duration, SystemTime};

const USAGE_ENDPOINT: &str = "https://api.anthropic.com/api/oauth/usage";

static HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap_or_default()
});

fn label_for(kind: &str, scope: &Value) -> String {
    match kind {
        "session" => "Session (5 h)".into(),
        "weekly_all" => "Semaine, tous modèles".into(),
        "weekly_scoped" => match scope["model"]["display_name"].as_str() {
            Some(model_name) => format!("Semaine, {model_name}"),
            None => kind.into(),
        },
        _ => kind.into(),
    }
}

fn parse_limit(raw: &Value) -> Option<UsageLimit> {
    let kind = raw["kind"].as_str()?;
    Some(UsageLimit {
        kind: kind.into(),
        label: label_for(kind, &raw["scope"]),
        percent: raw["percent"].as_f64()?,
        resets_at: raw["resets_at"].as_str().map(Into::into),
    })
}

fn parse_extra_spend(raw: &Value) -> Option<ExtraSpend> {
    if raw["enabled"] != Value::Bool(true) {
        return None;
    }
    let used = &raw["used"];
    let amount_minor = used["amount_minor"].as_f64()?;
    let exponent = i32::try_from(used["exponent"].as_i64()?).ok()?;
    Some(ExtraSpend {
        amount: amount_minor / 10f64.powi(exponent),
        currency: used["currency"].as_str()?.into(),
    })
}

fn error_for_status(status: reqwest::StatusCode) -> UsageError {
    match status.as_u16() {
        401 | 403 => UsageError::new(
            UsageErrorKind::Auth,
            "Token refusé. Lance Claude Code une fois pour le rafraîchir.",
        ),
        429 => UsageError::new(
            UsageErrorKind::RateLimit,
            "Chiffres non rafraîchis, le serveur limite les requêtes.",
        ),
        code => UsageError::new(
            UsageErrorKind::Unexpected,
            format!("Le serveur a répondu {code}."),
        ),
    }
}

fn iso_timestamp(time: SystemTime) -> String {
    let seconds = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default();
    let days = seconds / 86_400;
    let seconds_of_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days as i64);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds_of_day / 3600,
        seconds_of_day % 3600 / 60,
        seconds_of_day % 60
    )
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let shifted = days_since_epoch + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub async fn fetch_usage(access_token: &str) -> Result<UsageSnapshot, UsageError> {
    let response = HTTP_CLIENT
        .get(USAGE_ENDPOINT)
        .bearer_auth(access_token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .send()
        .await
        .map_err(|_| {
            UsageError::new(
                UsageErrorKind::Network,
                "Serveur injoignable. Vérifie ta connexion.",
            )
        })?;
    if !response.status().is_success() {
        return Err(error_for_status(response.status()));
    }
    let unexpected =
        || UsageError::new(UsageErrorKind::Unexpected, "Réponse inattendue du serveur.");
    let body: Value = response.json().await.map_err(|_| unexpected())?;
    let limits = body["limits"].as_array().ok_or_else(unexpected)?;
    let fetched_at_time = SystemTime::now();
    Ok(UsageSnapshot {
        limits: limits.iter().filter_map(parse_limit).collect(),
        extra_spend: parse_extra_spend(&body["spend"]),
        fetched_at: iso_timestamp(fetched_at_time),
        fetched_at_time,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_unix_time_as_iso() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_609_200);
        assert_eq!(iso_timestamp(time), "2025-12-13T07:00:00Z");
    }

    #[test]
    fn parses_limits_and_spend() {
        let body: Value = serde_json::json!({
            "limits": [
                { "kind": "session", "percent": 12.5, "resets_at": "2026-12-13T12:00:00Z" },
                { "kind": "weekly_scoped", "percent": 3, "scope": { "model": { "display_name": "Fable" } } },
                { "kind": "broken" }
            ],
            "spend": { "enabled": true, "used": { "amount_minor": 1234, "currency": "EUR", "exponent": 2 } }
        });
        let limits: Vec<UsageLimit> = body["limits"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(parse_limit)
            .collect();
        assert_eq!(limits.len(), 2);
        assert_eq!(limits[1].label, "Semaine, Fable");
        assert_eq!(parse_extra_spend(&body["spend"]).unwrap().amount, 12.34);
    }
}
