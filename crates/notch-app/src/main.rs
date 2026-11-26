//! Notch: the strip, the island and the Windows taskbar's way back.
// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod claude_chat;
#[cfg(windows)]
mod clip_history;
#[cfg(windows)]
mod commands;
#[cfg(windows)]
mod downloads;
mod update;
mod extras;
#[cfg(windows)]
mod live;
#[cfg(windows)]
mod mirror;
#[cfg(windows)]
mod plugins;
#[cfg(windows)]
mod privacy;
#[cfg(windows)]
mod recap;
#[cfg(windows)]
mod taskbar;

fn main() {
    #[cfg(windows)]
    {
        // The guard (`peeka.exe --guard <pid>`) runs before Tauri: the single-instance plugin never sees it.
        let args: Vec<String> = std::env::args().collect();
        if let Some(code) = notch_win::taskbar::guard_main(&args) {
            std::process::exit(code);
        }
        // The uninstaller (`windows/hooks.nsh`) after it stopped Peeka and its guard: put the taskbar back, then exit.
        if args.get(1).map(String::as_str) == Some("--restore-taskbar") {
            notch_win::taskbar::restore_left_behind();
            std::process::exit(0);
        }
        // A coding agent's hook (`peeka.exe --cc-hook [agent [event]]`): forwards one sanitized event and exits, before Tauri starts.
        if args.get(1).map(String::as_str) == Some(notch_core::brand::HOOK_ARG) {
            plugins::cc_hook_main();
        }
        if args.get(1).map(String::as_str) == Some(notch_core::plugins::cc_hooks::STATUSLINE_ARG) {
            plugins::cc_statusline_main();
        }
        // `peeka list-windows [--json]`: print and exit (`notch_core::cli`).
        if args.get(1).map(String::as_str) == Some(notch_core::cli::LIST_WINDOWS) {
            notch_win::console::attach_parent();
            notch_win::com();
            let list = || notch_win::apps::enumerate(&notch_win::monitors::list());
            use std::io::Write;
            // `writeln!`, not `println!`: a closed pipe (`| head`) must not panic.
            std::process::exit(match notch_core::cli::list_windows(&args[2..], list) {
                Ok(out) => i32::from(writeln!(std::io::stdout(), "{out}").is_err()),
                Err(usage) => {
                    let _ = writeln!(std::io::stderr(), "{usage}");
                    2
                }
            });
        }
        // A restart from Settings > About (`demo_restart`): the old Peeka must be gone first, or single-instance
        // sends this one away. If it cannot be watched or is still there after 15 s, start anyway: at worst
        // single-instance does just that.
        if let Some(pid) = notch_core::supervise::after_pid(&args) {
            notch_win::taskbar::wait_for_exit(pid, Some(15_000));
        }
        app::run();
    }
    #[cfg(not(windows))]
    eprintln!("Notch runs on Windows only.");
}
