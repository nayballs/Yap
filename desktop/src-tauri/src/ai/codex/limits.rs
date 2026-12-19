//! **The ChatGPT plan's limits, as Codex reports them** (19 Dec 2026; the
//! maintainer: "can you confirm that the usage for ChatGPT is correct?" —
//! Yap counted the plan's tokens but never said how much of the plan was
//! left). `account/rateLimits/read` answers with a snapshot: each window's
//! used percent, its length in minutes and when it resets, the plan's kind.
//! A plan may have one weekly window (10,080 minutes) and no second one (seen
//! on a real plan, 19 Dec 2026) — so a window is named by its length, never
//! taken to be "5-hour" because it's the first.
//!
//! Read by a short app-server of its own (no prompt, no usage), kept
//! [`KEEP_FOR`], and freshened by what a Code chat's turn hears as it works
//! (`account/rateLimits/updated`, partial: merged into the kept one).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

/// How long a read is kept.
pub const KEEP_FOR: Duration = Duration::from_secs(60);

/// One window of the plan's limit.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// "5-hour", "Weekly", "Daily", "3-day"…: by its length.
    pub title: String,
    pub used_percent: f64,
    pub window_mins: u64,
    /// Unix seconds (0: not said).
    pub resets_at: i64,
}

/// The plan's limits.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    /// Codex's own word for the plan ("plus", "pro"…), or "".
    pub plan: String,
    pub windows: Vec<Window>,
    /// The plan is at a limit now ("usageLimitExceeded"-like `rateLimitReachedType`).
    pub reached: bool,
    /// Usage credits on top (`credits.hasCredits`).
    pub credits: bool,
}

impl Limits {
    /// **When the limit that stops it resets**: the latest reset of a window
    /// that's used up (else of any window). Pure.
    pub fn resets_at(&self) -> Option<i64> {
        let full: Vec<&Window> = self.windows.iter().filter(|w| w.used_percent >= 100.0 && w.resets_at > 0).collect();
        let pool: Vec<&Window> = if full.is_empty() { self.windows.iter().filter(|w| w.resets_at > 0).collect() } else { full };
        pool.iter().map(|w| w.resets_at).max()
    }
}

/// A window's name from its length in minutes. Pure.
pub fn title_of(mins: u64) -> String {
    match mins {
        10_080 => "Weekly".into(),
        1_440 => "Daily".into(),
        m if m % 1_440 == 0 && m > 0 => format!("{}-day", m / 1_440),
        m if m % 60 == 0 && m > 0 => format!("{}-hour", m / 60),
        m => format!("{m}-minute"),
    }
}

/// **A snapshot → [`Limits`]** (`rateLimits`, or the `codex` one of
/// `rateLimitsByLimitId`). `None` with nothing in it. Pure.
pub fn from_snapshot(s: &Value) -> Option<Limits> {
    if !s.is_object() {
        return None;
    }
    let window = |w: &Value| -> Option<Window> {
        let mins = w.get("windowDurationMins").and_then(Value::as_u64)?;
        Some(Window {
            title: title_of(mins),
            used_percent: w.get("usedPercent").and_then(Value::as_f64).unwrap_or(0.0),
            window_mins: mins,
            resets_at: w.get("resetsAt").and_then(Value::as_i64).unwrap_or(0),
        })
    };
    let mut windows: Vec<Window> = ["primary", "secondary"].iter().filter_map(|k| s.get(*k).and_then(window)).collect();
    windows.sort_by_key(|w| w.window_mins);
    Some(Limits {
        plan: s.get("planType").and_then(Value::as_str).unwrap_or("").to_string(),
        windows,
        reached: s.get("rateLimitReachedType").is_some_and(|r| !r.is_null()),
        credits: s.pointer("/credits/hasCredits").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// `account/rateLimits/read`'s answer → [`Limits`] (the `codex` limit's,
/// else the one it leads with). Pure.
pub fn from_response(v: &Value) -> Option<Limits> {
    v.pointer("/rateLimitsByLimitId/codex").filter(|s| s.is_object()).or_else(|| v.get("rateLimits")).and_then(from_snapshot)
}

static KEPT: Mutex<Option<(Instant, Limits)>> = Mutex::new(None);

/// What a turn heard (`account/rateLimits/updated`'s params: `{rateLimits}`,
/// partial): merged into the kept read, window by window.
pub fn heard(params: &Value) {
    let Some(new) = params.get("rateLimits").and_then(from_snapshot) else { return };
    let mut kept = KEPT.lock().unwrap_or_else(|p| p.into_inner());
    let merged = match kept.take() {
        Some((_, mut old)) => {
            for w in new.windows {
                match old.windows.iter_mut().find(|o| o.window_mins == w.window_mins) {
                    Some(o) => *o = w,
                    None => old.windows.push(w),
                }
            }
            old.windows.sort_by_key(|w| w.window_mins);
            if !new.plan.is_empty() {
                old.plan = new.plan;
            }
            old.reached = new.reached;
            old
        }
        None => new,
    };
    *kept = Some((Instant::now(), merged));
}

/// The kept limits, however old (`None` before any read).
pub fn kept() -> Option<Limits> {
    KEPT.lock().unwrap_or_else(|p| p.into_inner()).clone().map(|(_, l)| l)
}

/// **Read them** (kept [`KEEP_FOR`] unless `fresh`): a short app-server of
/// its own, `initialize` and `account/rateLimits/read`, ended. Blocking.
pub fn read(fresh: bool) -> Option<Limits> {
    if !fresh {
        if let Some((at, l)) = KEPT.lock().unwrap_or_else(|p| p.into_inner()).clone() {
            if at.elapsed() < KEEP_FOR {
                return Some(l);
            }
        }
    }
    if !super::cli::status().usable() {
        return None;
    }
    let program = super::cli::find()?;
    let dir = std::env::temp_dir();
    let mut client = super::rpc::Client::start(&program, &dir, &[]).ok()?;
    let limits = client.initialize().ok().and_then(|_| client.request("account/rateLimits/read", serde_json::json!({}), Duration::from_secs(20)).ok()).and_then(|v| from_response(&v));
    client.kill();
    if let Some(l) = &limits {
        tracing::info!(windows = l.windows.len(), reached = l.reached, "Codex: the plan's limits read");
        *KEPT.lock().unwrap_or_else(|p| p.into_inner()) = Some((Instant::now(), l.clone()));
    }
    limits
}

/// **The ChatGPT plan's limits for the page** (Chat's usage, Settings):
/// `None` without a usable Codex (Yap has no other way to read them).
#[tauri::command]
pub async fn codex_plan_limits(fresh: Option<bool>) -> Option<Limits> {
    // (Codex not usable now: what was read before, however old.)
    tauri::async_runtime::spawn_blocking(move || read(fresh.unwrap_or(false)).or_else(kept)).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_window_is_named_by_its_length_never_by_its_place() {
        assert_eq!(title_of(300), "5-hour");
        assert_eq!(title_of(10_080), "Weekly");
        assert_eq!(title_of(1_440), "Daily");
        assert_eq!(title_of(4_320), "3-day");
        assert_eq!(title_of(45), "45-minute");
    }

    #[test]
    fn the_plans_limits_read_as_codex_says_them() {
        // One weekly window and no second, as a real plan's was (19 Dec 2026).
        let answer = json!({"ordinaryUsageAllowed":true,"rateLimits":{"limitId":"codex","primary":{"usedPercent":35,"windowDurationMins":10080,"resetsAt":1798300800},"secondary":null,"credits":{"hasCredits":false,"unlimited":false,"balance":"0"},"planType":"plus","rateLimitReachedType":null},"rateLimitsByLimitId":{"codex":{"limitId":"codex","primary":{"usedPercent":35,"windowDurationMins":10080,"resetsAt":1798300800},"secondary":null,"credits":{"hasCredits":false},"planType":"plus","rateLimitReachedType":null}}});
        let l = from_response(&answer).unwrap();
        assert_eq!(l.plan, "plus");
        assert_eq!(l.windows, vec![Window { title: "Weekly".into(), used_percent: 35.0, window_mins: 10_080, resets_at: 1_798_300_800 }]);
        assert!(!l.reached && !l.credits);
        // Two windows, the shorter first; at a limit, the full one's reset.
        let both = json!({"rateLimits":{"primary":{"usedPercent":100,"windowDurationMins":300,"resetsAt":2000},"secondary":{"usedPercent":40,"windowDurationMins":10080,"resetsAt":9000},"rateLimitReachedType":"primary"}});
        let l = from_response(&both).unwrap();
        assert_eq!(l.windows.iter().map(|w| w.title.as_str()).collect::<Vec<_>>(), ["5-hour", "Weekly"]);
        assert!(l.reached);
        assert_eq!(l.resets_at(), Some(2000));
        assert_eq!(from_response(&json!({})), None);
    }

    #[test]
    fn what_a_turn_hears_is_merged_into_what_was_read() {
        *KEPT.lock().unwrap() = None;
        heard(&json!({"rateLimits":{"primary":{"usedPercent":10,"windowDurationMins":10080,"resetsAt":5}, "planType":"plus"}}));
        heard(&json!({"rateLimits":{"primary":{"usedPercent":12,"windowDurationMins":300,"resetsAt":3}}}));
        let k = kept().unwrap();
        assert_eq!(k.plan, "plus");
        assert_eq!(k.windows.iter().map(|w| (w.window_mins, w.used_percent)).collect::<Vec<_>>(), [(300, 12.0), (10_080, 10.0)]);
        *KEPT.lock().unwrap() = None;
    }
}
