//! The Notch core: the data and rules behind the Notch (Claude Code sessions and approvals, notifications, timer,
//! clipboard history, system stats, plugins). Nothing here calls Windows or draws, so `cargo test` runs anywhere.

pub mod alerts;
pub mod apps;
pub mod brand;
pub mod capture;
pub mod calendar;
pub mod commandbook;
pub mod notes;
pub mod runner;
mod storage;
pub mod clip;
pub mod live;
pub mod lock;
pub mod mirror;
pub mod notch;
pub mod plugins;
pub mod presence;
pub mod session_window;
pub mod settings;
pub mod sysmon;
pub mod timer;

#[cfg(test)]
pub(crate) mod test_util;

use std::ffi::OsString;
use std::path::PathBuf;

/// The product name (brand file).
pub const PRODUCT_NAME: &str = brand::PRODUCT_NAME;
/// Code name: data folder, pipe name, file names. Never the product name.
pub const CODE_NAME: &str = brand::CODE_NAME;
/// Tests and dev runs point the data folder elsewhere.
pub const DATA_DIR_ENV: &str = brand::DATA_DIR_ENV;
/// The app's data folder name, the same as `rf-app`'s.
const APP_DIR: &str = "isDionn.Peeka";

/// The Notch's folder for what must outlive an uninstall (settings, plugin pairings): `NOTCH_DATA_DIR`, else
/// `PEEKA_CONFIG_DIR\notch`, else `%APPDATA%\isDionn.Peeka\notch`, beside the app's own settings.
/// shortcut: the portable copy's folder is not known here; the app passes it in when it wires the Notch (Phase 3).
pub fn data_dir() -> Option<PathBuf> {
    data_dir_in("APPDATA")
}

/// The same for what must never roam to another PC (clipboard history and vault): under `%LOCALAPPDATA%`, which
/// is also the install folder, so an uninstall removes it.
pub fn local_data_dir() -> Option<PathBuf> {
    data_dir_in("LOCALAPPDATA")
}

fn data_dir_in(base: &str) -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k);
    data_dir_from(var(DATA_DIR_ENV), var("PEEKA_CONFIG_DIR"), var(base))
}

/// The old (Tauri) Peeka's data folder, only ever read.
pub fn old_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(|l| PathBuf::from(l).join(CODE_NAME))
}

fn data_dir_from(over: Option<OsString>, app: Option<OsString>, base: Option<OsString>) -> Option<PathBuf> {
    let set = |v: Option<OsString>| v.filter(|v| !v.is_empty()).map(PathBuf::from);
    set(over).or_else(|| set(app).or_else(|| set(base).map(|b| b.join(APP_DIR))).map(|d| d.join(CODE_NAME)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_folder_sits_inside_the_apps_own() {
        let dir = |o: Option<&str>, a: Option<&str>, l: Option<&str>| data_dir_from(o.map(Into::into), a.map(Into::into), l.map(Into::into));
        assert_eq!(dir(Some("X:\\t"), Some("P:\\p"), Some("C:\\L")), Some(PathBuf::from("X:\\t")));
        assert_eq!(dir(None, Some("P:\\p"), Some("C:\\L")), Some(PathBuf::from("P:\\p").join("notch")));
        assert_eq!(dir(None, None, Some("C:\\L")), Some(PathBuf::from("C:\\L").join("isDionn.Peeka").join("notch")));
        assert_eq!(dir(Some(""), None, None), None);
    }
}
