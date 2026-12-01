//! The Notch (Phase 3 of the new Peeka): a glass island at the top centre of every monitor, 6 px below the edge, always on top,
//! never activated, left out of screen captures. Collapsed it is a thin pill (Claude's state); a Claude Code session waiting for
//! its prompt peeks out as a notice, a plugin approval as a card with Allow / Deny (Alt+Y / Alt+N anywhere, Enter / Esc when the
//! Notch has the keyboard); a click opens the panel with its tabs (Music in `tab_music`, Clipboard in `tab_clipboard`). The rules are
//! `notch_core::notch` (pure, tested); this module only draws them and talks to Windows.
//!
//! THE PROCESS. `peeka.exe --notch` is a process of its own, like the dock's (`dock/control.rs`): a single instance of the group
//! [`APP`] whose pipe carries `stop`. The main app starts it when Settings' "Show the Notch" is on (on by default) and stops it
//! when it goes off; the Notch also reads the switch from the file every few seconds and ends itself when it is off.

mod consent;
mod hotkeys;
mod live;
pub mod pipe;
mod tab_clipboard;
mod tab_music;
mod plugins;
mod tab_calendar;
mod tab_commands;
mod view;

use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::App;

use crate::settings::Settings;

/// The command-line argument that makes this process the Notch.
pub const ARG: &str = "--notch";
/// The single-instance group of the Notch.
pub const APP: &str = "peeka-notch";

/// Takes the Notch's single-instance place; `None`: one already runs and this process should end.
pub fn acquire() -> Option<(rf_win::single_instance::InstanceGuard, UnboundedReceiver<String>)> {
    match rf_win::single_instance::acquire_app(APP, "hello") {
        rf_win::single_instance::Role::Forwarded => None,
        rf_win::single_instance::Role::Primary(guard) => {
            let (tx, rx) = futures::channel::mpsc::unbounded::<String>();
            rf_win::single_instance::serve_app(APP, move |m| {
                let _ = tx.unbounded_send(m);
            });
            Some((guard, rx))
        }
    }
}

/// Runs the Notch in this (already started) application until told to stop.
pub fn run(messages: Option<UnboundedReceiver<String>>, cx: &mut App) {
    view::run(messages, cx);
}

/// What the main app does about the Notch process for the switch and whether one answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Start,
    Stop,
    Nothing,
}

pub fn plan(wanted: bool, running: bool) -> Step {
    match (wanted, running) {
        (true, false) => Step::Start,
        (false, true) => Step::Stop,
        _ => Step::Nothing,
    }
}

/// Brings the Notch process in line with the switch. Blocks briefly (a pipe write, a spawn): call it off the UI thread. Nothing in a
/// side process.
pub fn sync_process(s: &Settings) {
    // (a test copy never starts or stops the owner's Notch)
    let test_copy = ["PEEKA_MULTI_INSTANCE", "PEEKA_CONFIG_DIR"].iter().any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()));
    if crate::background::side_process() || test_copy {
        return;
    }
    match plan(s.notch_enabled, rf_win::single_instance::send_to(APP, "ping")) {
        Step::Start => {
            if let Err(e) = start_process() {
                log::warn!("notch: cannot start: {e}");
            }
        }
        // (if the word is lost the Notch still stops: it reads the switch itself)
        Step::Stop => {
            let _ = rf_win::single_instance::send_to(APP, "stop");
        }
        Step::Nothing => {}
    }
}

/// Starts a running Notch again, so it reads its own settings file anew (Settings -> Notch). Blocks up to two seconds: off the UI thread.
pub fn restart(s: &Settings) {
    let test_copy = ["PEEKA_MULTI_INSTANCE", "PEEKA_CONFIG_DIR"].iter().any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()));
    if crate::background::side_process() || test_copy || !rf_win::single_instance::send_to(APP, "ping") {
        return;
    }
    let _ = rf_win::single_instance::send_to(APP, "stop");
    for _ in 0..40 {
        if !rf_win::single_instance::send_to(APP, "ping") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    sync_process(s);
}

/// At the main app's start: the Notch when the switch is on (off the UI thread).
pub fn start_if_wanted(s: &Settings) {
    if s.notch_enabled && !crate::background::side_process() {
        let s = s.clone();
        std::thread::spawn(move || sync_process(&s));
    }
}

/// Starts the process; it outlives this one (its own process group, no console).
fn start_process() -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    std::process::Command::new(std::env::current_exe()?)
        .arg(ARG)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_starts_and_stops_the_process_and_is_on_by_default() {
        assert_eq!(plan(true, false), Step::Start);
        assert_eq!(plan(false, true), Step::Stop);
        assert_eq!(plan(true, true), Step::Nothing);
        assert_eq!(plan(false, false), Step::Nothing);
        assert!(Settings::default().notch_enabled);
        assert!(!Settings::parse_lenient_pub("notch_enabled = false\n").unwrap().notch_enabled);
    }

    /// The equivalent of the old Peeka's lock test (`cmd.rs`): every place in the Notch that answers an approval goes through the
    /// one rule, `notch_core::notch::answer`, which refuses while locked; nothing calls `approval_respond` around it.
    #[test]
    fn every_approval_answer_checks_the_lock_first() {
        // shortcut: reads this module's source, like the old Peeka's test did; a renamed function fails here.
        let src = include_str!("view.rs").replace("\r\n", "\n");
        assert_eq!(src.matches("approval_respond(").count(), 1, "one place answers");
        let at = src.find("fn answer_key(").expect("answer_key");
        let body = &src[at..];
        let first = body.lines().nth(1).unwrap_or_default().trim();
        assert!(first.starts_with("let Some(allow) = notch::answer(key, focused, approval, n.locked()) else"), "{first}");
        assert!(src.contains("answer_key(if allow { Key::AltY } else { Key::AltN }") && src.contains("answer_key(Key::Enter"));
        assert!(!src.contains("approval_respond(") || src.find("approval_respond(").unwrap() > at, "only inside answer_key");
    }

    /// The equivalent of the old `every_privacy_consumer_uses_the_one_gate`: the Notch draws the owner's things (a session's
    /// folder, an approval's command) only through `notch_core::notch::private`, and has no second gate of its own.
    #[test]
    fn every_privacy_consumer_uses_the_one_gate() {
        let src = include_str!("view.rs").replace("\r\n", "\n");
        assert!(!src.contains("Presence::Presentation"), "a second gate");
        assert_eq!(src.matches("notch::private(").count(), 1, "one call, kept in `Notch::private`");
        for consumer in ["let name = if private {", "let command = if private {"] {
            assert!(src.contains(consumer), "{consumer}");
        }
    }
}
