//! Peeka 0.3.x (the earlier app, an NSIS per-user install) goes away when this one is installed. Its update notice only opened the
//! release page, so its users run this Setup by hand, and they must end with one Peeka. Its own uninstaller is NOT run: it ends
//! every `peeka.exe` of the user by name (this one too, and the hook that would run it) and deletes the Run value `Peeka`, which is
//! this app's own. So its steps are done here, each matched by path. Its data folder (`%LOCALAPPDATA%\notch`) stays: the Notch
//! imports its settings from there at its first start.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use rf_win::apps_direct::same_target;

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Peeka";
/// Where the old installer remembered its folder and language.
const PUBLISHER_KEY: &str = r"Software\isDionn\Peeka";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The old app's Run value (its code name); this app's is `Peeka`.
const OLD_RUN_VALUE: &str = "notch";
/// Explorer's "Send to Shelf" verbs the old app added.
const SHELF_VERBS: [&str; 2] = [r"Software\Classes\*\shell\notch.shelf", r"Software\Classes\Directory\shell\notch.shelf"];

/// The exe the old uninstall entry names: only a 0.x version (this app's own entry is `isDionn.Peeka`, this guards a reuse of the
/// name), `InstallLocation` as NSIS writes it, quoted. Pure.
fn installed_exe(version: &str, location: &str) -> Option<PathBuf> {
    let dir = location.trim().trim_matches('"');
    (version.trim().starts_with("0.") && !dir.is_empty()).then(|| Path::new(dir).join("peeka.exe"))
}

/// The program a Run value starts: `"C:\...\peeka.exe" --autostart`. Pure.
fn run_exe(value: &str) -> Option<PathBuf> {
    let v = value.trim();
    let path = match v.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => v.split(' ').next()?,
    };
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// From the install hook (and again after each update, should one have failed). Blocks a few seconds at most: the hook has 30.
pub fn remove() {
    let user = windows_registry::CURRENT_USER;
    let installed = user
        .open(UNINSTALL_KEY)
        .ok()
        .and_then(|k| installed_exe(&k.get_string("DisplayVersion").ok()?, &k.get_string("InstallLocation").ok()?));
    // a portable 0.3.x copy has no uninstall entry, only this
    let autostart = user.open(RUN_KEY).and_then(|k| k.get_string(OLD_RUN_VALUE)).ok();
    if installed.is_none() && autostart.is_none() {
        return;
    }
    let me = std::env::current_exe().ok();
    let mut exes: Vec<PathBuf> = installed.iter().cloned().chain(autostart.as_deref().and_then(run_exe)).collect();
    exes.retain(|e| !me.as_deref().is_some_and(|m| same_target(e, m)));
    exes.dedup_by(|a, b| same_target(a, b));
    log::info!("old peeka: removing {} program(s)", exes.len());

    // the app and its guard together, then once more: the guard brings the app back 1 s after it ends
    for _ in 0..2 {
        for exe in &exes {
            rf_win::tasklist::end_program(exe);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    // the ended app hid the taskbar: its own exe puts it back (what its uninstaller does), at most 10 s
    if let Some(exe) = exes.iter().find(|e| e.is_file()) {
        if let Ok(mut child) = Command::new(exe).arg("--restore-taskbar").spawn() {
            let start = Instant::now();
            while child.try_wait().ok().flatten().is_none() && start.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = child.kill();
        }
    }

    if let Some(exe) = &installed {
        // shortcuts only while they still point at the old exe (this Setup has already written its own "Peeka.lnk" over them)
        let start_menu = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs"));
        for dir in [start_menu, rf_win::desktop::items::user_desktop_dir()].into_iter().flatten() {
            let lnk = dir.join("Peeka.lnk");
            if rf_win::shortcut::resolve(&lnk).is_ok_and(|i| same_target(&i.target, exe)) {
                let _ = std::fs::remove_file(&lnk);
            }
        }
        // only the two files it installed, then the folder if empty: the folder comes from the registry and may be anything
        if let Some(dir) = exe.parent() {
            let _ = std::fs::remove_file(exe);
            let _ = std::fs::remove_file(dir.join("uninstall.exe"));
            let _ = std::fs::remove_dir(dir);
        }
        // its entry goes only with its exe, so a locked exe is tried again at the next update
        if !exe.exists() {
            let _ = user.remove_tree(UNINSTALL_KEY);
            let _ = user.remove_tree(PUBLISHER_KEY);
        }
    }
    for verb in SHELF_VERBS {
        let _ = user.remove_tree(verb);
    }
    // (`open` is read-only: the helper opens the key for writing)
    let _ = rf_win::dialogs::set_start_with_windows_as(OLD_RUN_VALUE, Path::new(""), &[], false);
    // it started with Windows: so does this one
    if let (Some(_), Some(me)) = (autostart, me) {
        let _ = rf_win::dialogs::set_start_with_windows(&me, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_install_is_a_0x_entry_with_a_quoted_folder() {
        let local = r"C:\Users\a b\AppData\Local\Peeka";
        assert_eq!(installed_exe("0.3.9", &format!("\"{local}\"")), Some(Path::new(local).join("peeka.exe")));
        assert_eq!(installed_exe("1.0.0", local), None, "never this app's own");
        assert_eq!(installed_exe("0.3.9", "\"\""), None);
    }

    #[test]
    fn the_run_value_names_its_program() {
        assert_eq!(run_exe(r#""C:\P a\peeka.exe" --autostart"#), Some(PathBuf::from(r"C:\P a\peeka.exe")));
        assert_eq!(run_exe(r"C:\P\peeka.exe --autostart"), Some(PathBuf::from(r"C:\P\peeka.exe")));
        assert_eq!(run_exe("  "), None);
    }
}
