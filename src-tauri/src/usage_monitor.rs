use crate::credentials::read_access_token;
use crate::daily_budget::DailyBudgetTracker;
use crate::usage::{UsageErrorKind, UsageState};
use crate::usage_client::fetch_usage;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};
use tokio::sync::Notify;

const BASE_POLL_INTERVAL: Duration = Duration::from_secs(15 * 60);
const MAX_POLL_INTERVAL: Duration = Duration::from_secs(60 * 60);
const PANEL_STALE_AFTER: Duration = Duration::from_secs(5 * 60);
const WAKE_CHECK_INTERVAL: Duration = Duration::from_secs(60);

fn elapsed_since(time: SystemTime) -> Duration {
    time.elapsed().unwrap_or_default()
}

type StateListener = Box<dyn Fn(&UsageState) + Send + Sync>;

struct MonitorData {
    state: UsageState,
    consecutive_rate_limits: u32,
    next_attempt_at: SystemTime,
}

pub struct UsageMonitor {
    data: Mutex<MonitorData>,
    daily_budget: Mutex<DailyBudgetTracker>,
    refresh_lock: tokio::sync::Mutex<()>,
    schedule_changed: Notify,
    on_change: StateListener,
}

impl UsageMonitor {
    pub fn new(on_change: StateListener, daily_budget: DailyBudgetTracker) -> Arc<Self> {
        Arc::new(Self {
            data: Mutex::new(MonitorData {
                state: UsageState::default(),
                consecutive_rate_limits: 0,
                next_attempt_at: SystemTime::now(),
            }),
            daily_budget: Mutex::new(daily_budget),
            refresh_lock: tokio::sync::Mutex::new(()),
            schedule_changed: Notify::new(),
            on_change,
        })
    }

    fn lock_data(&self) -> MutexGuard<'_, MonitorData> {
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn state(&self) -> UsageState {
        self.lock_data().state.clone()
    }

    fn update(&self, change: impl FnOnce(&mut MonitorData)) {
        let state = {
            let mut data = self.lock_data();
            change(&mut data);
            data.state.clone()
        };
        (self.on_change)(&state);
    }

    fn schedule_next(data: &mut MonitorData, delay: Duration) {
        data.next_attempt_at = SystemTime::now() + delay;
    }

    pub async fn refresh(&self) {
        let Ok(_guard) = self.refresh_lock.try_lock() else {
            let _wait = self.refresh_lock.lock().await;
            return;
        };
        self.update(|data| data.state.is_refreshing = true);
        let mut result = match read_access_token().await {
            Ok(token) => fetch_usage(&token).await,
            Err(error) => Err(error),
        };
        if let Ok(snapshot) = &mut result {
            self.daily_budget
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .annotate(&mut snapshot.limits, snapshot.fetched_at_time);
        }
        self.update(|data| {
            data.state.is_refreshing = false;
            match result {
                Ok(snapshot) => {
                    data.consecutive_rate_limits = 0;
                    data.state.snapshot = Some(snapshot);
                    data.state.error = None;
                    Self::schedule_next(data, BASE_POLL_INTERVAL);
                }
                Err(error) => {
                    let delay = if error.kind == UsageErrorKind::RateLimit {
                        data.consecutive_rate_limits += 1;
                        let backoff =
                            BASE_POLL_INTERVAL * 2u32.pow(data.consecutive_rate_limits.min(8) - 1);
                        backoff.min(MAX_POLL_INTERVAL)
                    } else {
                        BASE_POLL_INTERVAL
                    };
                    data.state.error = Some(error);
                    Self::schedule_next(data, delay);
                }
            }
        });
        self.schedule_changed.notify_one();
    }

    pub async fn refresh_if_stale(&self) {
        let should_refresh = {
            let data = self.lock_data();
            let is_fresh = data.state.snapshot.as_ref().is_some_and(|snapshot| {
                elapsed_since(snapshot.fetched_at_time) < PANEL_STALE_AFTER
            });
            !is_fresh && SystemTime::now() >= data.next_attempt_at
        };
        if should_refresh {
            self.refresh().await;
        }
    }

    pub async fn run(self: Arc<Self>) {
        loop {
            let next_attempt_at = self.lock_data().next_attempt_at;
            let remaining = next_attempt_at
                .duration_since(SystemTime::now())
                .unwrap_or_default();
            if remaining.is_zero() {
                self.refresh().await;
                continue;
            }
            tokio::select! {
                () = tokio::time::sleep(remaining.min(WAKE_CHECK_INTERVAL)) => {}
                () = self.schedule_changed.notified() => {}
            }
        }
    }
}
