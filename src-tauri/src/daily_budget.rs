use crate::timestamp::{format_iso, from_unix_seconds, parse_iso, unix_seconds};
use crate::usage::UsageLimit;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

const SECONDS_PER_DAY: i64 = 86_400;
const DAYS_PER_WEEK: i64 = 7;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyBudget {
    pub ceiling_percent: f64,
    pub day_ends_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct DayStart {
    reset_minute: i64,
    day_index: i64,
    start_percent: f64,
}

struct WeekDay {
    reset_minute: i64,
    index: i64,
    remaining_days: i64,
    ends_at: i64,
}

fn week_day(resets_at: &str, now: i64) -> Option<WeekDay> {
    let reset = unix_seconds(parse_iso(resets_at)?);
    let remaining = reset - now;
    if remaining <= 0 || remaining > DAYS_PER_WEEK * SECONDS_PER_DAY {
        return None;
    }
    let remaining_days = (remaining + SECONDS_PER_DAY - 1) / SECONDS_PER_DAY;
    Some(WeekDay {
        reset_minute: reset.div_euclid(60),
        index: DAYS_PER_WEEK - remaining_days,
        remaining_days,
        ends_at: reset - (remaining_days - 1) * SECONDS_PER_DAY,
    })
}

fn ceiling_for(start_percent: f64, remaining_days: i64) -> f64 {
    let remaining_percent = (100.0 - start_percent).max(0.0);
    (start_percent + remaining_percent / remaining_days as f64).min(100.0)
}

pub struct DailyBudgetTracker {
    store_path: Option<PathBuf>,
    starts: HashMap<String, DayStart>,
}

impl DailyBudgetTracker {
    pub fn load(store_path: Option<PathBuf>) -> Self {
        let starts = store_path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        Self { store_path, starts }
    }

    fn save(&self) {
        let Some(path) = &self.store_path else { return };
        let Ok(serialized) = serde_json::to_string(&self.starts) else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, serialized);
    }

    pub fn annotate(&mut self, limits: &mut [UsageLimit], now: SystemTime) {
        let now = unix_seconds(now);
        let mut changed = false;
        for limit in limits
            .iter_mut()
            .filter(|limit| limit.kind.starts_with("weekly"))
        {
            let Some(day) = limit
                .resets_at
                .as_deref()
                .and_then(|resets_at| week_day(resets_at, now))
            else {
                continue;
            };
            let is_current = self.starts.get(&limit.kind).is_some_and(|start| {
                start.reset_minute == day.reset_minute && start.day_index == day.index
            });
            if !is_current {
                self.starts.insert(
                    limit.kind.clone(),
                    DayStart {
                        reset_minute: day.reset_minute,
                        day_index: day.index,
                        start_percent: limit.percent,
                    },
                );
                changed = true;
            }
            let start_percent = self.starts[&limit.kind].start_percent;
            limit.daily_budget = Some(DailyBudget {
                ceiling_percent: ceiling_for(start_percent, day.remaining_days),
                day_ends_at: format_iso(from_unix_seconds(day.ends_at)),
            });
        }
        if changed {
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weekly(percent: f64) -> UsageLimit {
        UsageLimit {
            kind: "weekly_all".into(),
            label: String::new(),
            percent,
            resets_at: Some("2026-12-19T07:00:00Z".into()),
            daily_budget: None,
        }
    }

    #[test]
    fn keeps_the_ceiling_fixed_during_a_day() {
        let mut tracker = DailyBudgetTracker::load(None);
        let morning = parse_iso("2026-12-13T08:00:00Z").unwrap();
        let mut limits = [weekly(30.0)];
        tracker.annotate(&mut limits, morning);
        let budget = limits[0].daily_budget.clone().unwrap();
        assert_eq!(budget.day_ends_at, "2026-12-14T07:00:00Z");
        assert!((budget.ceiling_percent - 41.666).abs() < 0.01);

        let evening = parse_iso("2026-12-13T22:00:00Z").unwrap();
        let mut later = [weekly(45.0)];
        later[0].resets_at = Some("2026-12-19T07:00:00.876693+00:00".into());
        tracker.annotate(&mut later, evening);
        assert_eq!(later[0].daily_budget, Some(budget));
    }

    #[test]
    fn starts_a_new_day_at_the_reset_hour() {
        let mut tracker = DailyBudgetTracker::load(None);
        tracker.annotate(
            &mut [weekly(30.0)],
            parse_iso("2026-12-13T08:00:00Z").unwrap(),
        );
        let mut next_day = [weekly(40.0)];
        tracker.annotate(&mut next_day, parse_iso("2026-12-14T07:30:00Z").unwrap());
        let budget = next_day[0].daily_budget.clone().unwrap();
        assert_eq!(budget.day_ends_at, "2026-12-15T07:00:00Z");
        assert!((budget.ceiling_percent - 52.0).abs() < 0.01);
    }
}
