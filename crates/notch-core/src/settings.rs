//! The Notch's own settings file (`<data>/settings.json`), and the one-time import of the old Peeka's.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Size of the island's cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiSize {
    Small,
    #[default]
    Normal,
    Large,
}

/// A missing field takes its default; an unknown one (the old Peeka's taskbar and mascot choices) is ignored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The Notch's own "do not disturb" (Windows Focus is not touched).
    pub dnd: bool,
    pub clip_history: bool,
    /// Images and files too.
    pub clip_media: bool,
    /// Password lifetime, minutes (`clip::PASSWORD_MINUTES`).
    pub clip_password_min: u32,
    /// Ask Windows Hello before a password item is shown or copied.
    pub clip_hello: bool,
    /// A copied password or key leaves the clipboard after this many seconds (`clip::CLEAR_SECONDS`; 0 = never).
    pub clip_clear_secs: u32,
    /// The Windows notification list in the Notch; off until the owner turns it on. Never a notification itself.
    pub mirror: bool,
    /// App names whose notifications are listed silently (`mirror::mute`).
    pub muted_apps: Vec<String>,
    /// On battery or while something is full screen, looping animations stop.
    pub eco: bool,
    /// The island grows without the spring's overshoot.
    pub calm_motion: bool,
    /// The island opens on a click only.
    pub island_click_open: bool,
    /// How long the pointer rests on the island before it reacts.
    pub island_hover_ms: u32,
    pub island_size: UiSize,
    /// Processor use (percent) that, held for a minute, shows "CPU is busy"; 0 = never.
    pub cpu_alert_percent: u8,
    /// The Notch is left out of screen shares, recordings and screenshots.
    pub hide_from_capture: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dnd: false,
            clip_history: true,
            clip_media: true,
            clip_password_min: 60,
            clip_hello: false,
            clip_clear_secs: 0,
            mirror: false,
            muted_apps: vec![],
            eco: true,
            calm_motion: false,
            island_click_open: false,
            island_hover_ms: 120,
            island_size: UiSize::Normal,
            cpu_alert_percent: crate::sysmon::CPU_HIGH_PERCENT as u8,
            hide_from_capture: false,
        }
    }
}

impl Settings {
    pub fn clip_config(&self) -> crate::clip::Config {
        crate::clip::Config { history: self.clip_history, media: self.clip_media, password_minutes: self.clip_password_min }
    }

    /// A hand-edited file can't ask for what the app never offers (a password that stays for a week).
    fn sanitized(mut self) -> Self {
        let d = Self::default();
        if !crate::clip::PASSWORD_MINUTES.contains(&self.clip_password_min) {
            self.clip_password_min = d.clip_password_min;
        }
        if !crate::clip::CLEAR_SECONDS.contains(&self.clip_clear_secs) {
            self.clip_clear_secs = d.clip_clear_secs;
        }
        self.island_hover_ms = self.island_hover_ms.min(2000);
        self.cpu_alert_percent = self.cpu_alert_percent.min(100);
        self.muted_apps = clean_app_names(self.muted_apps);
        self
    }
}

/// App names: trimmed, no control characters, each once (case aside), bounded.
pub fn clean_app_names(names: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    names
        .into_iter()
        .map(|n| n.chars().filter(|c| !c.is_control()).take(64).collect::<String>().trim().to_string())
        .filter(|n| !n.is_empty() && seen.insert(n.to_lowercase()))
        .take(100)
        .collect()
}

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

fn parse(bytes: &[u8]) -> Option<Settings> {
    serde_json::from_slice::<Settings>(bytes).ok().map(Settings::sanitized)
}

/// Missing = defaults. Unreadable = defaults too, and the bad file is kept beside it (`settings.json.bad`) so the
/// next save cannot destroy what the owner may still want back.
pub fn load(path: &Path) -> Settings {
    let Ok(bytes) = std::fs::read(path) else { return Settings::default() };
    parse(&bytes).unwrap_or_else(|| {
        let _ = std::fs::rename(path, path.with_extension("json.bad"));
        Settings::default()
    })
}

/// Write to a temp file, then rename over: a crash mid-write never leaves half a file.
pub fn save(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(settings).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}

/// One-time import of the old Peeka's settings: only while the Notch has none of its own. The old folder is only
/// read. False = nothing imported (already done, no old file, or one that cannot be read as settings).
pub fn import_old(old_dir: &Path, new_dir: &Path) -> std::io::Result<bool> {
    let new = settings_path(new_dir);
    if new.try_exists()? {
        return Ok(false);
    }
    let Some(old) = std::fs::read(settings_path(old_dir)).ok().and_then(|b| parse(&b)) else { return Ok(false) };
    save(&new, &old)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Tmp;

    #[test]
    fn the_old_settings_come_over_once_and_the_old_file_is_untouched() {
        let (old, new) = (Tmp::new(), Tmp::new());
        let bytes: &[u8] = br#"{"version":1,"pins":[{"appId":"x"}],"taskbar_hide":"auto","mascot_pranks":false,
            "clip_history":false,"clip_password_min":15,"muted_apps":["Mail"],"island_size":"large","mirror":true}"#;
        old.write("settings.json", bytes);
        assert!(import_old(old.path(), new.path()).unwrap());
        let s = load(&settings_path(new.path()));
        assert_eq!((s.clip_history, s.clip_password_min, s.mirror, s.island_size), (false, 15, true, UiSize::Large));
        assert_eq!(s.muted_apps, ["Mail"]);
        assert!(s.clip_media, "a field the old file lacks keeps its default");
        let written = std::fs::read_to_string(settings_path(new.path())).unwrap();
        assert!(!written.contains("pins") && !written.contains("taskbar") && !written.contains("mascot"));
        assert_eq!(std::fs::read(settings_path(old.path())).unwrap(), bytes);

        old.write("settings.json", br#"{"clip_history":true}"#);
        assert!(!import_old(old.path(), new.path()).unwrap(), "never twice");
        assert!(!load(&settings_path(new.path())).clip_history);
    }

    #[test]
    fn no_old_file_or_a_broken_one_imports_nothing() {
        let (old, new) = (Tmp::new(), Tmp::new());
        assert!(!import_old(old.path(), new.path()).unwrap());
        old.write("settings.json", b"nonsense");
        assert!(!import_old(old.path(), new.path()).unwrap());
        assert!(!settings_path(new.path()).exists());
        assert_eq!(std::fs::read(settings_path(old.path())).unwrap(), b"nonsense", "not renamed");
    }

    #[test]
    fn values_the_app_never_offers_are_put_back_and_a_broken_file_is_kept() {
        let tmp = Tmp::new();
        let path = settings_path(tmp.path());
        tmp.write("settings.json", br#"{"clip_password_min":10000,"clip_clear_secs":7,"island_hover_ms":99999}"#);
        let s = load(&path);
        assert_eq!((s.clip_password_min, s.clip_clear_secs, s.island_hover_ms), (60, 0, 2000));
        tmp.write("settings.json", b"{");
        assert_eq!(load(&path), Settings::default());
        assert!(path.with_extension("json.bad").exists());
    }
}
