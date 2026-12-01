//! The Notch's live feeds: Windows notifications (they peek), CPU and battery (the strip), the calendar's next item (the pill) and
//! the Windows lock. Sampled on the slow tick; what shows when is `notch_core::live`. Notification texts stay in memory and never
//! reach the log.

use std::path::Path;
use std::time::Duration;

use notch_core::alerts::{Alert, AlertList};
use notch_core::calendar::{self, Event};
use notch_core::live::PEEK_MS;
use rf_win::toasts::Toast;
use rf_win::toasts::listener::Watch;
use serde_json::{Value, json};

/// What the plugin host must hear after a sample.
pub(super) enum Change {
    WindowsLock(bool),
    Power(Value),
}

#[derive(Default)]
pub(super) struct Live {
    pub alerts: AlertList,
    pub cpu: Option<f32>,
    cpu_prev: Option<notch_core::sysmon::CpuTimes>,
    pub battery: Option<String>,
    power: Option<(Option<u8>, bool, bool)>,
    /// Today's next calendar event and today as "YYYY-MM-DD".
    pub next: Option<Event>,
    pub today: String,
    pub windows_locked: bool,
    /// The notification ids already seen; None until the first reading (what is already there does not peek).
    seen: Option<Vec<u32>>,
    pub toasts: Option<Watch>,
    /// Apps the owner silenced (`muted_apps`): listed nowhere here, they never peek.
    pub muted: Vec<String>,
}

impl Live {
    /// The slow tick: CPU, battery, today's next event, the Windows lock.
    pub fn sample(&mut self, data: Option<&Path>) -> Vec<Change> {
        let mut out = vec![];
        // run-out notification titles leave memory
        self.alerts.prune(super::view::unix_ms());
        if let Some(t) = notch_win::cpu::system_times() {
            if let Some(p) = self.cpu_prev {
                self.cpu = notch_core::sysmon::cpu_percent(p, t);
            }
            self.cpu_prev = Some(t);
        }
        let b = rf_win::sysstatus::power::read();
        self.battery = notch_core::live::battery_text(b.present, b.percent, b.charging);
        let power = (b.percent, b.charging, b.on_ac);
        if b.present && self.power != Some(power) {
            self.power = Some(power);
            out.push(Change::Power(json!({"percent": b.percent, "charging": b.charging, "plugged": b.on_ac})));
        }
        let t = rf_win::dock::clock::local_time();
        self.today = format!("{:04}-{:02}-{:02}", t.year, t.month, t.day);
        let now = format!("{:02}:{:02}", t.hour, t.minute);
        let events = data.and_then(|d| calendar::load(d).ok()).unwrap_or_default();
        self.next = calendar::next_event(&events, &self.today, &now).cloned();
        // shortcut: a UAC prompt or the Ctrl+Alt+Del screen counts as locked for a moment too; a WTS session watch needs a window proc
        let locked = rf_win::glass::input_desktop_locked();
        if locked != self.windows_locked {
            self.windows_locked = locked;
            out.push(Change::WindowsLock(locked));
        }
        out
    }

    /// A reading of Windows' notification list: the ones not seen before peek.
    pub fn toasts(&mut self, list: &[Toast], now: u64) {
        if let Some(seen) = &self.seen {
            for t in list.iter().filter(|t| !seen.contains(&t.id) && !self.muted.iter().any(|m| m.eq_ignore_ascii_case(&t.app))) {
                let title = if t.title.trim().is_empty() { t.app.clone() } else { format!("{} · {}", t.app, t.title) };
                self.alerts.put_system(Alert::system(&format!("toast.{}", t.id), "notifications", title, 70, now, PEEK_MS), now);
            }
        }
        self.seen = Some(list.iter().map(|t| t.id).collect());
    }
}

/// Reads Windows' notifications only when the owner already allowed it (the access prompt is never shown).
pub(super) fn watch_toasts(on: impl Fn(Vec<Toast>) + Send + 'static) -> Watch {
    rf_win::toasts::listener::watch(Duration::from_secs(2), move |s| {
        if s.access.may_read() {
            on(s.toasts.clone());
        }
    })
}
