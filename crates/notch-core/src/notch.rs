//! The Notch's state rules (Phase 3): which of its states shows (collapsed pill, peek, expanded panel), its size, the
//! approval keys, the Claude Code sessions heard from the hook, the privacy gate and the first start. Pure: the window
//! code in `rf-app/src/notch` feeds events and Unix ms in and draws what comes out.

use std::collections::BTreeMap;
use std::path::Path;

use crate::presence::Presence;

/// The expanded panel's tabs, in the bar's order. Only Claude is filled in Phase 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Music,
    Claude,
    Calendar,
    Clipboard,
    Commands,
}

pub const TABS: [Tab; 5] = [Tab::Music, Tab::Claude, Tab::Calendar, Tab::Clipboard, Tab::Commands];

/// What the Notch shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The thin pill with the idle text.
    Collapsed,
    /// A plugin approval the owner can answer (Allow / Deny).
    Approval,
    /// A notice: a Claude Code session waits for its own prompt (hook-only, so no Allow / Deny here).
    Notice,
    Expanded(Tab),
}

/// The owner's open panel wins (it shows approvals in its Claude tab), then an answerable approval, then a notice.
pub fn mode(open: Option<Tab>, approval: bool, notice: bool) -> Mode {
    match open {
        Some(t) => Mode::Expanded(t),
        None if approval => Mode::Approval,
        None if notice => Mode::Notice,
        None => Mode::Collapsed,
    }
}

/// Logical px (width, height) of each state (the mock-ups in tanitim/notch-maket).
pub fn size(m: Mode) -> (f32, f32) {
    match m {
        Mode::Collapsed => (300.0, 36.0),
        Mode::Approval => (468.0, 120.0),
        Mode::Notice => (392.0, 72.0),
        Mode::Expanded(_) => (492.0, 440.0),
    }
}

/// The collapsed pill while it shows the track (a little taller: two lines and a cover).
pub const MUSIC_PILL: (f32, f32) = (300.0, 42.0);

/// The collapsed pill shows the track when there is one to show and no Claude Code session or approval waits for the owner.
pub fn music_pill(waiting: usize, track: bool) -> bool {
    track && waiting == 0
}

/// From the top edge of the monitor's work area, logical px.
pub const TOP_GAP: f32 = 6.0;

/// A size change takes this long (ease-out, no overshoot).
pub const RESIZE_MS: u64 = 180;

/// The size `t_ms` into a change from `from` to `to`: ease-out cubic, never past `to` (no bouncing).
pub fn tween(from: (f32, f32), to: (f32, f32), t_ms: u64) -> (f32, f32) {
    let x = (t_ms as f32 / RESIZE_MS as f32).clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - x).powi(3);
    (from.0 + (to.0 - from.0) * e, from.1 + (to.1 - from.1) * e)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    AltY,
    AltN,
    Enter,
    Esc,
}

/// The owner's answer to the shown approval, or None. Alt+Y / Alt+N work without focus (global); Enter / Esc only
/// while the Notch has the keyboard, so a stray Enter in another app never allows anything. Nothing while locked.
pub fn answer(key: Key, focused: bool, approval: bool, locked: bool) -> Option<bool> {
    if !approval || locked {
        return None;
    }
    match key {
        Key::AltY => Some(true),
        Key::AltN => Some(false),
        Key::Enter if focused => Some(true),
        Key::Esc if focused => Some(false),
        _ => None,
    }
}

/// THE privacy gate of the Notch: while it is closed (Notch locked, or Windows says a presentation runs) nothing of
/// the owner's (session folder names, approval commands) is drawn. Every consumer calls this one function.
pub fn private(locked: bool, presence: Presence) -> bool {
    locked || presence == Presence::Presentation
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Working,
    /// Claude Code waits for the owner at its own prompt (a permission or an idle question).
    Waiting,
    Ready,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub name: Option<String>,
    pub state: State,
    pub at: u64,
    /// The owner put the notice for this wait away; the next wait shows it again.
    pub seen: bool,
}

/// A session not heard from for this long is gone (a crashed terminal sends no session_end).
pub const SESSION_TTL_MS: u64 = 2 * 3_600_000;

/// The Claude Code sessions Peeka's own hook reported (`UiEvent::CcEvent` with agent "claude"), by session tag.
#[derive(Clone, Debug, Default)]
pub struct Sessions(BTreeMap<String, Session>);

impl Sessions {
    /// One hook event. `kind` is one of `cc_hooks::CC_KINDS`, `reason` its short word.
    pub fn event(&mut self, sid: &str, kind: &str, reason: Option<&str>, name: Option<&str>, now: u64) {
        if kind == "session_end" {
            self.0.remove(sid);
            return;
        }
        let state = match (kind, reason) {
            ("permission", _) => State::Waiting,
            ("notification", Some(r)) if r.contains("permission") || r.contains("Permission") => State::Waiting,
            // idle_prompt: Claude Code has waited a while for the owner's next message, which is no approval
            ("stop" | "stop_failure" | "session_start", _) | ("notification", Some("idle_prompt")) => State::Ready,
            _ => State::Working,
        };
        let s = self.0.entry(sid.to_owned()).or_insert(Session { name: None, state, at: now, seen: false });
        if s.state != state {
            s.seen = false;
        }
        s.state = state;
        s.at = now;
        if let Some(n) = name {
            s.name = Some(n.to_owned());
        }
    }

    /// Drops the sessions past `SESSION_TTL_MS`.
    pub fn tick(&mut self, now: u64) {
        self.0.retain(|_, s| now.saturating_sub(s.at) < SESSION_TTL_MS);
    }

    /// Newest first.
    pub fn list(&self) -> Vec<(&str, &Session)> {
        let mut v: Vec<_> = self.0.iter().map(|(k, s)| (k.as_str(), s)).collect();
        v.sort_by_key(|(_, s)| std::cmp::Reverse(s.at));
        v
    }

    /// The waiting session whose notice the owner has not put away (the newest).
    pub fn notice(&self) -> Option<(&str, &Session)> {
        self.list().into_iter().find(|(_, s)| s.state == State::Waiting && !s.seen)
    }

    pub fn dismiss(&mut self, sid: &str) {
        if let Some(s) = self.0.get_mut(sid) {
            s.seen = true;
        }
    }

    pub fn count(&self, state: State) -> usize {
        self.0.values().filter(|s| s.state == state).count()
    }
}

/// At the Notch's first start: the old Peeka's settings come over once (`settings::import_old` never overwrites).
/// True when they were imported now. A failure only means a fresh start.
pub fn first_start(old_dir: Option<&Path>, new_dir: &Path) -> bool {
    old_dir.is_some_and(|old| crate::settings::import_old(old, new_dir).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Tmp;

    #[test]
    fn a_waiting_claude_wins_the_pill_over_the_track() {
        assert!(music_pill(0, true));
        assert!(!music_pill(1, true));
        assert!(!music_pill(0, false));
    }

    #[test]
    fn the_open_panel_wins_then_an_approval_then_a_notice() {
        assert_eq!(mode(None, false, false), Mode::Collapsed);
        assert_eq!(mode(None, false, true), Mode::Notice);
        assert_eq!(mode(None, true, true), Mode::Approval);
        assert_eq!(mode(Some(Tab::Music), true, true), Mode::Expanded(Tab::Music));
        assert!(size(Mode::Collapsed).1 < size(Mode::Notice).1 && size(Mode::Approval).0 < size(Mode::Expanded(Tab::Claude)).0);
    }

    #[test]
    fn resizing_eases_out_and_never_overshoots() {
        let (a, b) = ((300.0, 36.0), (492.0, 440.0));
        assert_eq!(tween(a, b, 0), a);
        assert_eq!(tween(a, b, RESIZE_MS), b);
        assert_eq!(tween(a, b, 10 * RESIZE_MS), b);
        let mut last = a;
        for t in 1..=RESIZE_MS {
            let s = tween(a, b, t);
            assert!(s.0 >= last.0 && s.0 <= b.0 && s.1 >= last.1 && s.1 <= b.1);
            last = s;
        }
        assert!(tween(b, a, RESIZE_MS / 2).0 >= a.0, "shrinking too");
    }

    #[test]
    fn approval_keys_alt_anywhere_enter_and_esc_only_with_focus() {
        assert_eq!(answer(Key::AltY, false, true, false), Some(true));
        assert_eq!(answer(Key::AltN, false, true, false), Some(false));
        assert_eq!(answer(Key::Enter, false, true, false), None, "a stray Enter elsewhere allows nothing");
        assert_eq!(answer(Key::Esc, false, true, false), None);
        assert_eq!(answer(Key::Enter, true, true, false), Some(true));
        assert_eq!(answer(Key::Esc, true, true, false), Some(false));
        assert_eq!(answer(Key::AltY, true, false, false), None, "no approval shown");
        assert_eq!(answer(Key::AltY, true, true, true), None, "locked");
    }

    #[test]
    fn the_gate_closes_when_locked_or_presenting() {
        assert!(!private(false, Presence::Normal) && !private(false, Presence::Busy));
        assert!(private(true, Presence::Normal) && private(false, Presence::Presentation));
    }

    #[test]
    fn sessions_follow_the_hook_and_a_wait_shows_once() {
        let mut s = Sessions::default();
        s.event("a1", "session_start", None, Some("peeka"), 1);
        s.event("a1", "pre_tool", None, None, 2);
        assert_eq!(s.list()[0].1.state, State::Working);
        assert_eq!(s.list()[0].1.name.as_deref(), Some("peeka"), "the name stays");
        assert_eq!((s.count(State::Working), s.count(State::Waiting)), (1, 0));
        s.event("a1", "permission", None, None, 3);
        assert_eq!(s.notice().map(|n| n.0), Some("a1"));
        assert_eq!(s.count(State::Waiting), 1);
        s.dismiss("a1");
        assert!(s.notice().is_none());
        s.event("a1", "notification", Some("permission_prompt"), None, 4);
        assert!(s.notice().is_none(), "still the same wait");
        s.event("a1", "post_tool", None, None, 5);
        s.event("a1", "permission", None, None, 6);
        assert!(s.notice().is_some(), "a new wait shows again");
        s.event("a1", "notification", Some("idle_prompt"), None, 7);
        assert!(s.notice().is_none(), "an idle prompt is no approval");
        assert_eq!(s.count(State::Ready), 1);
        s.event("b2", "prompt", None, None, 8);
        assert_eq!(s.list()[0].0, "b2", "newest first");
        s.event("b2", "session_end", None, None, 9);
        s.tick(7 + SESSION_TTL_MS);
        assert!(s.list().is_empty());
    }

    #[test]
    fn the_first_start_imports_the_old_settings_once() {
        let (old, new) = (Tmp::new(), Tmp::new());
        old.write("settings.json", br#"{"clip_history":false}"#);
        assert!(!first_start(None, new.path()));
        assert!(first_start(Some(old.path()), new.path()));
        assert!(!first_start(Some(old.path()), new.path()), "never twice");
        assert!(!crate::settings::load(&crate::settings::settings_path(new.path())).clip_history);
    }
}
