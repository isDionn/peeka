//! The Notch's live bits that need no Windows: which alert peeks out of the collapsed Notch, the pill's next calendar item and the
//! strip's battery text.

use crate::alerts::{Alert, Kind};
use crate::calendar::Event;

/// How long a new alert (a plugin's, or a Windows notification) peeks out of the collapsed Notch.
pub const PEEK_MS: u64 = 6_000;

/// The alert that peeks now: the first in the list's order (`AlertList::sorted`) that came within `PEEK_MS` and has not run out.
/// Approvals have their own mode; nothing peeks behind the privacy gate.
pub fn peek(sorted: &[Alert], private: bool, now: u64) -> Option<&Alert> {
    if private {
        return None;
    }
    sorted.iter().find(|a| a.kind != Kind::Approval && now < a.updated_at + PEEK_MS && a.expires_at.is_none_or(|t| t > now))
}

/// The pill's next item while Claude has nothing to say: today's next calendar event, "HH:MM title" (all day: the title only).
/// `today` is "YYYY-MM-DD", the calendar's own day format.
pub fn pill_event(claude_quiet: bool, private: bool, next: Option<&Event>, today: &str) -> Option<String> {
    let e = next.filter(|e| claude_quiet && !private && e.day.as_str() <= today && today <= e.last.as_str())?;
    Some(match &e.time {
        Some(t) if e.day == today => format!("{t} {}", e.title),
        _ => e.title.clone(),
    })
}

/// The strip's battery: "%73" (charging: "%73 ⚡"); none without a battery or a known level.
pub fn battery_text(present: bool, percent: Option<u8>, charging: bool) -> Option<String> {
    let p = percent.filter(|_| present)?;
    Some(if charging { format!("%{p} ⚡") } else { format!("%{p}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(id: &str, at: u64, kind: Kind) -> Alert {
        Alert { id: id.into(), title: id.into(), updated_at: at, expires_at: Some(at + 60_000), kind, ..Alert::default() }
    }

    #[test]
    fn a_new_alert_peeks_for_six_seconds_never_an_approval_and_never_behind_the_gate() {
        let list = [alert("ok", 1_000, Kind::Approval), alert("a", 1_000, Kind::Alert)];
        assert_eq!(peek(&list, false, 1_000).map(|a| a.id.as_str()), Some("a"));
        assert!(peek(&list, false, 1_000 + PEEK_MS).is_none());
        assert!(peek(&list, true, 1_000).is_none());
    }

    #[test]
    fn the_pill_shows_todays_next_event_only_when_claude_is_quiet() {
        let e = |day: &str, last: &str, time: Option<&str>| Event { title: "Standup".into(), location: None, day: day.into(), last: last.into(), time: time.map(Into::into) };
        let today = "2026-12-01";
        let at = e(today, today, Some("10:00"));
        assert_eq!(pill_event(true, false, Some(&at), today).as_deref(), Some("10:00 Standup"));
        assert_eq!(pill_event(false, false, Some(&at), today), None, "Claude speaks first");
        assert_eq!(pill_event(true, true, Some(&at), today), None, "private");
        assert_eq!(pill_event(true, false, Some(&e("2026-12-02", "2026-12-02", Some("9:00"))), today), None, "tomorrow");
        assert_eq!(pill_event(true, false, Some(&e("2026-11-30", "2026-12-02", Some("9:00"))), today).as_deref(), Some("Standup"), "ongoing");
    }

    #[test]
    fn the_battery_shows_only_when_there_is_one() {
        assert_eq!(battery_text(true, Some(73), true).as_deref(), Some("%73 ⚡"));
        assert_eq!(battery_text(true, Some(73), false).as_deref(), Some("%73"));
        assert_eq!(battery_text(false, Some(73), false), None);
        assert_eq!(battery_text(true, None, false), None);
    }
}
