use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageLimit {
    pub kind: String,
    pub label: String,
    pub percent: f64,
    pub resets_at: Option<String>,
    pub daily_budget: Option<crate::daily_budget::DailyBudget>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ExtraSpend {
    pub amount: f64,
    pub currency: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSnapshot {
    pub limits: Vec<UsageLimit>,
    pub extra_spend: Option<ExtraSpend>,
    pub fetched_at: String,
    #[serde(skip)]
    pub fetched_at_time: std::time::SystemTime,
}

impl UsageSnapshot {
    pub fn session_percent(&self) -> Option<f64> {
        self.limits
            .iter()
            .find(|limit| limit.kind == "session")
            .map(|limit| limit.percent)
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum UsageErrorKind {
    Auth,
    RateLimit,
    Network,
    Unexpected,
}

#[derive(Clone, Debug, Serialize)]
pub struct UsageError {
    pub message: String,
    pub kind: UsageErrorKind,
}

impl UsageError {
    pub fn new(kind: UsageErrorKind, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageState {
    pub snapshot: Option<UsageSnapshot>,
    pub error: Option<UsageError>,
    pub is_refreshing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageLevel {
    Normal,
    Warning,
    Critical,
}

pub fn usage_level_for(percent: f64) -> UsageLevel {
    if percent >= 90.0 {
        UsageLevel::Critical
    } else if percent >= 70.0 {
        UsageLevel::Warning
    } else {
        UsageLevel::Normal
    }
}
