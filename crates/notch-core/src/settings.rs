//! Notch's own settings file (`<data>/settings.json`): the taskbar mode and the rest of Notch's choices.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use crate::apps::Pin;
use crate::shortcuts::{self, Shortcut, ShortcutId};

/// How the Windows taskbar is put away. Full hide is the default (owner decision 2); auto-hide is the safety net.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HideMode {
    /// Auto-hide AND `SW_HIDE` on every taskbar ("tamamen").
    #[default]
    Full,
    /// Windows's own auto-hide only ("otomatik").
    Auto,
    /// The Windows taskbar is left alone ("Leave the Windows taskbar alone"): a permanent mode, not a fallback. The
    /// strips and their AppBars stay; only the Windows bar is never hidden.
    Off,
}

/// Strip height, strip icons and island cards each come in three sizes; the page draws them from `data-*` / `--BAR`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiSize {
    Small,
    #[default]
    Normal,
    Large,
}

impl UiSize {
    /// The strip's height in CSS px (mirrored in ui/src/hooks.ts).
    pub fn strip_px(self) -> u32 {
        match self {
            UiSize::Small => 26,
            UiSize::Normal => 30,
            UiSize::Large => 36,
        }
    }
}

/// When the strip is on screen. Only `Fixed` reserves the top 30 px; the other two draw over windows when shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StripMode {
    #[default]
    Fixed,
    /// Out of the way while the front window overlaps it; back at the top edge.
    Dodge,
    /// Out of the way until the cursor touches the top edge.
    Edge,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// File format version; a file without one is 0 and `load` migrates it (see `VERSION`).
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub taskbar_hide: HideMode,
    #[serde(default)]
    pub pins: Vec<Pin>,
    #[serde(default = "shortcuts::defaults")]
    pub shortcuts: Vec<Shortcut>,
    /// Strips on the other monitors too (Start, Search, windows, clock).
    #[serde(default = "yes")]
    pub secondary_strips: bool,
    /// No strips at all, only the island; the Windows taskbar and the Win key are left alone.
    #[serde(default)]
    pub island_only: bool,
    /// Notch's own "do not disturb" (its notices and protrusions keep quiet; Windows Focus is not touched).
    #[serde(default)]
    pub dnd: bool,
    /// The volume keys are swallowed and only Notch's indicator shows (owner decision 11). Off if Wave 0 test 10
    /// shows the hook misbehaving.
    #[serde(default = "yes")]
    pub capture_volume_keys: bool,
    /// The simple alert HTTP adapter; off until the owner turns it on.
    #[serde(default)]
    pub alerts_api: bool,
    /// Start with Windows (the per-user Run key; owner decision 2026-10-16). An old file gets it on.
    #[serde(default = "yes")]
    pub autostart: bool,
    /// Settings › Clipboard (Wave 4): the history on, images and files too, the password lifetime (minutes).
    #[serde(default = "yes")]
    pub clip_history: bool,
    #[serde(default = "yes")]
    pub clip_media: bool,
    #[serde(default = "sixty")]
    pub clip_password_min: u32,
    /// Ask Windows Hello before a password item is shown or copied (off by default).
    #[serde(default)]
    pub clip_hello: bool,
    /// Shelf: unpinned items leave after this many days; 0 = they stay (the default).
    #[serde(default)]
    pub shelf_keep_days: u32,
    /// Explorer's right-click "Send to Shelf" (HKCU registry); off until the owner turns it on.
    #[serde(default)]
    pub explorer_menu: bool,
    /// On battery or while something is full screen, Peeka's own looping animations stop. On by default.
    #[serde(default = "yes")]
    pub eco: bool,
    /// Wave 5: the mascot's idle pranks (decision 8, on by default) and colour app icons (on by default, owner 2026-10-19: one-colour cut-outs turn colourful logos into white squares).
    #[serde(default = "yes")]
    pub mascot_pranks: bool,
    #[serde(default = "yes")]
    pub color_icons: bool,
    /// Wave 6: the Windows notification mirror (decision 3), off until the owner turns it on with `mirror_enable`
    /// (Developer Mode + the registered package + Windows's yes). Only this switch is saved, never a notification.
    #[serde(default)]
    pub mirror: bool,
    /// Fidelity 3: the mascot celebrates a finished job (`job_done`; the page allows at most 3 an hour). On by default.
    #[serde(default = "yes")]
    pub celebrate: bool,
    /// Peeka Phase C (scenario 29): the Downloads folder is listed for "Download finished" (names and sizes only, see
    /// `downloads`). On by default because it reads no content; the owner can switch it off.
    #[serde(default = "yes")]
    pub watch_downloads: bool,
    /// The glow takes its colour from a tiny band under the strip (`tint`; pixels only in memory). On by default; an old
    /// file gets it on.
    #[serde(default = "yes")]
    pub screen_tint: bool,
    /// The island grows without the spring's overshoot. Off by default.
    #[serde(default)]
    pub calm_motion: bool,
    #[serde(default)]
    pub strip_mode: StripMode,
    /// App names whose Windows notifications are listed silently (`mirror::mute`).
    #[serde(default)]
    pub muted_apps: Vec<String>,
    /// Exe names (lower case): while one is in front, the strip on its monitor goes away.
    #[serde(default)]
    pub strip_hide_apps: Vec<String>,
    /// Once a day Peeka asks GitHub for the latest release number (`update`): the only network call Peeka makes on its own. On by default.
    #[serde(default = "yes")]
    pub update_check: bool,
    /// Start's pinned grid with folders. None (an old file, or no folder made yet) = the page derives the grid from the
    /// strip pins and the app list, as before folders; set the first time the owner arranges it (`set_start_items`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_items: Option<Vec<StartItem>>,
    /// The Hidden icons panel's order and groups (same shape as `start_items`; app ids are the tray's `exe:<path>`).
    /// None = Windows's order, as before; written with `set_settings` (`trayItems`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tray_items: Option<Vec<StartItem>>,
    /// The island opens on a click only; hovering shows no peek.
    #[serde(default)]
    pub island_click_open: bool,
    /// How long the pointer rests on the island before it reacts.
    #[serde(default = "hover_ms")]
    pub island_hover_ms: u32,
    /// Processor use (percent) that, held for a minute, shows the "CPU is busy" notice; 0 = never.
    #[serde(default = "cpu_line")]
    pub cpu_alert_percent: u8,
    #[serde(default)]
    pub strip_size: UiSize,
    #[serde(default)]
    pub icon_size: UiSize,
    #[serde(default)]
    pub island_size: UiSize,
    /// Tray ids (`exe:<path>`) kept out of the Hidden icons grid and the strip; search still finds them.
    #[serde(default)]
    pub tray_hidden: Vec<String>,
    /// The Windows taskbar's pins were copied once (owner RC5; only while `pins` was empty). Not a setting: after it, a
    /// strip with everything unpinned stays so; Settings' "Import Windows taskbar pins" adds them again on request.
    #[serde(default)]
    pub taskbar_pins_imported: bool,
    /// The strip and island are left out of screen shares, recordings and screenshots (the owner still sees them).
    #[serde(default)]
    pub hide_from_capture: bool,
    /// A copied password or key leaves the clipboard after this many seconds (`clip::CLEAR_SECONDS`; 0 = never).
    #[serde(default)]
    pub clip_clear_secs: u32,
}

fn cpu_line() -> u8 {
    crate::sysmon::CPU_HIGH_PERCENT as u8
}

fn hover_ms() -> u32 {
    120
}

/// One cell of Start's pinned grid: an app, or a folder of at least two apps (owner 2026-10-26).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StartItem {
    App {
        #[serde(rename = "appId")]
        app_id: String,
    },
    Folder {
        name: String,
        #[serde(rename = "appIds")]
        app_ids: Vec<String>,
    },
}

/// Most cells and apps per folder kept; longest folder name; longest app id (a Start Menu shortcut path).
pub const MAX_START_ITEMS: usize = 200;
const MAX_FOLDER_NAME: usize = 40;
const MAX_APP_ID: usize = 2048;

/// What the page sent, made safe to keep: each app once (first place wins), sane ids, a folder of one app becomes that
/// app, an empty one goes, a blank or overlong name becomes "Folder" / is cut, control characters dropped.
pub fn clean_start_items(items: Vec<StartItem>) -> Vec<StartItem> {
    let mut seen = std::collections::HashSet::new();
    let mut keep = |id: &String| !id.is_empty() && id.len() <= MAX_APP_ID && seen.insert(id.clone());
    let mut out = vec![];
    for item in items {
        if out.len() == MAX_START_ITEMS {
            break;
        }
        match item {
            StartItem::App { app_id } if keep(&app_id) => out.push(StartItem::App { app_id }),
            StartItem::App { .. } => {}
            StartItem::Folder { name, app_ids } => {
                let mut ids: Vec<String> = app_ids.into_iter().filter(|a| keep(a)).take(MAX_START_ITEMS).collect();
                match ids.len() {
                    0 => {}
                    1 => out.push(StartItem::App { app_id: ids.remove(0) }),
                    _ => {
                        let name: String = name.chars().filter(|c| !c.is_control()).take(MAX_FOLDER_NAME).collect();
                        let name = if name.trim().is_empty() { "Folder".into() } else { name.trim().to_string() };
                        out.push(StartItem::Folder { name, app_ids: ids });
                    }
                }
            }
        }
    }
    out
}

/// A list of app names or exe names from the page: trimmed, no control characters, each once (case aside), bounded.
pub fn clean_app_names(names: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    names
        .into_iter()
        .map(|n| n.chars().filter(|c| !c.is_control()).take(64).collect::<String>().trim().to_string())
        .filter(|n| !n.is_empty() && seen.insert(n.to_lowercase()))
        .take(100)
        .collect()
}

/// 1: colour icons became the default; a version-0 `"color_icons": false` was the old default, not a choice.
pub const VERSION: u32 = 1;

fn sixty() -> u32 {
    60
}

impl Settings {
    /// The taskbar mode in force: island only leaves the Windows taskbar alone whatever was chosen (the choice is kept).
    pub fn taskbar_mode(&self) -> HideMode {
        if self.island_only { HideMode::Off } else { self.taskbar_hide }
    }

    pub fn clip_config(&self) -> crate::clip::Config {
        crate::clip::Config {
            history: self.clip_history,
            media: self.clip_media,
            password_minutes: self.clip_password_min,
        }
    }
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            taskbar_hide: HideMode::Full,
            pins: vec![],
            shortcuts: shortcuts::defaults(),
            secondary_strips: true,
            island_only: false,
            dnd: false,
            capture_volume_keys: true,
            alerts_api: false,
            autostart: true,
            clip_history: true,
            clip_media: true,
            clip_password_min: 60,
            clip_hello: false,
            shelf_keep_days: 0,
            explorer_menu: false,
            eco: true,
            mascot_pranks: true,
            color_icons: true,
            mirror: false,
            celebrate: true,
            watch_downloads: true,
            screen_tint: true,
            calm_motion: false,
            strip_mode: StripMode::Fixed,
            muted_apps: vec![],
            strip_hide_apps: vec![],
            update_check: true,
            start_items: None,
            tray_items: None,
            tray_hidden: vec![],
            island_click_open: false,
            island_hover_ms: hover_ms(),
            cpu_alert_percent: cpu_line(),
            strip_size: UiSize::Normal,
            icon_size: UiSize::Normal,
            island_size: UiSize::Normal,
            taskbar_pins_imported: false,
            hide_from_capture: false,
            clip_clear_secs: 0,
        }
    }
}

/// The page's view of the settings (`ui/src/bridge.ts` `Settings`). Shortcut exceptions are the Search (Ctrl+K)
/// list: one row per exe name; `appId` is `exe:<file name>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSettings {
    /// `notch --demo`: nothing is saved (the page shows a "Demo" badge). Never in the file.
    pub demo: bool,
    pub secondary_strips: bool,
    pub island_only: bool,
    pub shortcuts: BTreeMap<ShortcutId, String>,
    pub shortcut_exceptions: Vec<UiException>,
    pub capture_volume_keys: bool,
    pub alerts_api: bool,
    pub autostart: bool,
    pub clip_history: bool,
    pub clip_media: bool,
    pub clip_password_min: u32,
    pub clip_hello: bool,
    pub shelf_keep_days: u32,
    pub explorer_menu: bool,
    pub eco: bool,
    pub mascot_pranks: bool,
    pub color_icons: bool,
    pub celebrate: bool,
    pub watch_downloads: bool,
    pub screen_tint: bool,
    pub calm_motion: bool,
    pub strip_mode: StripMode,
    pub muted_apps: Vec<String>,
    pub strip_hide_apps: Vec<UiException>,
    pub update_check: bool,
    /// Read-only here; the page changes it with `taskbar_set_mode` ("full" | "auto" | "off").
    pub taskbar_hide: HideMode,
    /// Start's grid with folders; null = derived by the page. Written with `set_start_items`.
    pub start_items: Option<Vec<StartItem>>,
    /// The Hidden icons panel's order and groups; null = Windows's order.
    pub tray_items: Option<Vec<StartItem>>,
    pub tray_hidden: Vec<String>,
    pub strip_size: UiSize,
    pub icon_size: UiSize,
    pub island_size: UiSize,
    pub island_click_open: bool,
    pub island_hover_ms: u32,
    pub cpu_alert_percent: u8,
    pub hide_from_capture: bool,
    pub clip_clear_secs: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiException {
    pub app_id: String,
    pub name: String,
    pub icon: String,
    pub keys: String,
}

/// `set_settings`' `patch`. Extra fields the page sends along (an exception's name, icon) are ignored.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiPatch {
    pub secondary_strips: Option<bool>,
    pub island_only: Option<bool>,
    pub shortcuts: Option<BTreeMap<ShortcutId, String>>,
    pub shortcut_exceptions: Option<Vec<UiExceptionIn>>,
    pub capture_volume_keys: Option<bool>,
    pub alerts_api: Option<bool>,
    pub autostart: Option<bool>,
    pub clip_history: Option<bool>,
    pub clip_media: Option<bool>,
    pub clip_password_min: Option<u32>,
    pub clip_hello: Option<bool>,
    pub shelf_keep_days: Option<u32>,
    pub explorer_menu: Option<bool>,
    pub eco: Option<bool>,
    pub mascot_pranks: Option<bool>,
    pub color_icons: Option<bool>,
    pub celebrate: Option<bool>,
    pub watch_downloads: Option<bool>,
    pub screen_tint: Option<bool>,
    pub calm_motion: Option<bool>,
    pub strip_mode: Option<StripMode>,
    pub muted_apps: Option<Vec<String>>,
    pub strip_hide_apps: Option<Vec<UiExceptionIn>>,
    pub update_check: Option<bool>,
    /// The Hidden icons panel's order and groups, cleaned like Start's grid.
    pub tray_items: Option<Vec<StartItem>>,
    pub tray_hidden: Option<Vec<String>>,
    pub strip_size: Option<UiSize>,
    pub icon_size: Option<UiSize>,
    pub island_size: Option<UiSize>,
    pub island_click_open: Option<bool>,
    pub island_hover_ms: Option<u32>,
    pub cpu_alert_percent: Option<u8>,
    pub hide_from_capture: Option<bool>,
    pub clip_clear_secs: Option<u32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiExceptionIn {
    pub app_id: String,
}

/// shortcut: at most 64 exceptions; no real list comes near it.
const MAX_EXCEPTIONS: usize = 64;

/// `name_icon(exe)` gives a display name and icon for an exe file name (from the Start list), else the stem.
pub fn to_ui(s: &Settings, name_icon: impl Fn(&str) -> Option<(String, String)>) -> UiSettings {
    let shortcuts = s.shortcuts.iter().map(|k| (k.id, shortcuts::pretty(&k.keys))).collect();
    let search = s.shortcuts.iter().find(|k| k.id == ShortcutId::Search);
    let keys = search.map(|k| shortcuts::pretty(&k.keys)).unwrap_or_default();
    let shortcut_exceptions = search
        .map(|k| k.exceptions.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|exe| {
            let low = exe.to_lowercase();
            let (name, icon) = name_icon(&low).unwrap_or_else(|| {
                (exe.strip_suffix(".exe").or(exe.strip_suffix(".EXE")).unwrap_or(exe).to_string(), String::new())
            });
            UiException { app_id: format!("exe:{low}"), name, icon, keys: keys.clone() }
        })
        .collect();
    let strip_hide_apps = s
        .strip_hide_apps
        .iter()
        .map(|exe| {
            let (name, icon) = name_icon(exe).unwrap_or_else(|| (exe.trim_end_matches(".exe").to_string(), String::new()));
            UiException { app_id: format!("exe:{exe}"), name, icon, keys: String::new() }
        })
        .collect();
    UiSettings {
        strip_hide_apps,
        demo: false,
        secondary_strips: s.secondary_strips,
        island_only: s.island_only,
        shortcuts,
        shortcut_exceptions,
        capture_volume_keys: s.capture_volume_keys,
        alerts_api: s.alerts_api,
        autostart: s.autostart,
        clip_history: s.clip_history,
        clip_media: s.clip_media,
        clip_password_min: s.clip_password_min,
        clip_hello: s.clip_hello,
        shelf_keep_days: s.shelf_keep_days,
        explorer_menu: s.explorer_menu,
        eco: s.eco,
        mascot_pranks: s.mascot_pranks,
        color_icons: s.color_icons,
        celebrate: s.celebrate,
        watch_downloads: s.watch_downloads,
        screen_tint: s.screen_tint,
        calm_motion: s.calm_motion,
        strip_mode: s.strip_mode,
        muted_apps: s.muted_apps.clone(),
        update_check: s.update_check,
        taskbar_hide: s.taskbar_hide,
        start_items: s.start_items.clone(),
        tray_items: s.tray_items.clone(),
        tray_hidden: s.tray_hidden.clone(),
        strip_size: s.strip_size,
        icon_size: s.icon_size,
        island_size: s.island_size,
        island_click_open: s.island_click_open,
        island_hover_ms: s.island_hover_ms,
        cpu_alert_percent: s.cpu_alert_percent,
        hide_from_capture: s.hide_from_capture,
        clip_clear_secs: s.clip_clear_secs,
    }
}

/// Applies a patch, or says why not (the page shows it). `check_keys` = why a key combination cannot be a
/// shortcut (the parser refuses it, or it types an AltGr character: `shortcuts::altgr_reason`), None = fine;
/// `exe_of(app_id)` = the exe file name of an app the page got from Notch (None = not Notch's, or not an exe).
pub fn apply_patch(
    s: &Settings,
    patch: UiPatch,
    check_keys: impl Fn(&str) -> Option<String>,
    exe_of: impl Fn(&str) -> Option<String>,
) -> Result<Settings, String> {
    let mut next = s.clone();
    if let Some(v) = patch.secondary_strips {
        next.secondary_strips = v;
    }
    if let Some(v) = patch.island_only {
        next.island_only = v;
    }
    if let Some(v) = patch.capture_volume_keys {
        next.capture_volume_keys = v;
    }
    if let Some(v) = patch.alerts_api {
        next.alerts_api = v;
    }
    if let Some(v) = patch.autostart {
        next.autostart = v;
    }
    if let Some(v) = patch.clip_history {
        next.clip_history = v;
    }
    if let Some(v) = patch.mascot_pranks {
        next.mascot_pranks = v;
    }
    if let Some(v) = patch.color_icons {
        next.color_icons = v;
    }
    if let Some(v) = patch.celebrate {
        next.celebrate = v;
    }
    if let Some(v) = patch.watch_downloads {
        next.watch_downloads = v;
    }
    if let Some(v) = patch.screen_tint {
        next.screen_tint = v;
    }
    if let Some(v) = patch.muted_apps {
        next.muted_apps = clean_app_names(v);
    }
    if let Some(v) = patch.strip_mode {
        next.strip_mode = v;
    }
    if let Some(v) = patch.calm_motion {
        next.calm_motion = v;
    }
    if let Some(v) = patch.update_check {
        next.update_check = v;
    }
    if let Some(v) = patch.hide_from_capture {
        next.hide_from_capture = v;
    }
    if let Some(v) = patch.clip_clear_secs {
        if !crate::clip::CLEAR_SECONDS.contains(&v) {
            return Err("Copied secrets can be cleared after 30, 60 or 120 seconds.".into());
        }
        next.clip_clear_secs = v;
    }
    if let Some(v) = patch.clip_media {
        next.clip_media = v;
    }
    if let Some(v) = patch.tray_items {
        next.tray_items = Some(clean_start_items(v));
    }
    if let Some(v) = patch.strip_size {
        next.strip_size = v;
    }
    if let Some(v) = patch.icon_size {
        next.icon_size = v;
    }
    if let Some(v) = patch.island_size {
        next.island_size = v;
    }
    if let Some(v) = patch.island_click_open {
        next.island_click_open = v;
    }
    if let Some(v) = patch.island_hover_ms {
        next.island_hover_ms = v.min(2000);
    }
    if let Some(v) = patch.cpu_alert_percent {
        next.cpu_alert_percent = v.min(100);
    }
    if let Some(v) = patch.tray_hidden {
        // The same id rules as the grid's: each once, sane length.
        next.tray_hidden = clean_start_items(v.into_iter().map(|app_id| StartItem::App { app_id }).collect())
            .into_iter()
            .filter_map(|it| match it {
                StartItem::App { app_id } => Some(app_id),
                StartItem::Folder { .. } => None,
            })
            .collect();
    }
    if let Some(v) = patch.clip_hello {
        next.clip_hello = v;
    }
    if let Some(v) = patch.clip_password_min {
        // Shorter only, never past an hour.
        if !crate::clip::PASSWORD_MINUTES.contains(&v) {
            return Err("Password lifetime can be 5, 15, 30 or 60 minutes.".into());
        }
        next.clip_password_min = v;
    }
    if let Some(v) = patch.explorer_menu {
        next.explorer_menu = v;
    }
    if let Some(v) = patch.eco {
        next.eco = v;
    }
    if let Some(v) = patch.shelf_keep_days {
        if ![0, 1, 7].contains(&v) {
            return Err("The Shelf can keep files for 1 day, 7 days or always.".into());
        }
        next.shelf_keep_days = v;
    }
    if let Some(map) = patch.shortcuts {
        for (id, keys) in map {
            if let Some(why) = check_keys(&keys) {
                return Err(why);
            }
            if let Some(k) = next.shortcuts.iter_mut().find(|k| k.id == id) {
                k.keys = keys;
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        if !next.shortcuts.iter().all(|k| seen.insert(shortcuts::normalize(&k.keys))) {
            return Err("This shortcut is assigned to another function.".into());
        }
    }
    if let Some(list) = patch.shortcut_exceptions {
        let exes = exes_of(&list, &exe_of)?;
        if let Some(k) = next.shortcuts.iter_mut().find(|k| k.id == ShortcutId::Search) {
            k.exceptions = exes;
        }
    }
    if let Some(list) = patch.strip_hide_apps {
        next.strip_hide_apps = exes_of(&list, &exe_of)?;
    }
    Ok(next)
}

/// The page's app list as exe file names, each once.
fn exes_of(list: &[UiExceptionIn], exe_of: &impl Fn(&str) -> Option<String>) -> Result<Vec<String>, String> {
    if list.len() > MAX_EXCEPTIONS {
        return Err("The exception list is too long.".into());
    }
    let mut exes: Vec<String> = Vec::with_capacity(list.len());
    for e in list {
        let exe = e
            .app_id
            .strip_prefix("exe:")
            .map(crate::apps::exe_name)
            .or_else(|| exe_of(&e.app_id))
            .filter(|x| shortcuts::valid_exe(x))
            .ok_or("Cannot add an exception for this app (its executable was not found).")?;
        if !exes.contains(&exe) {
            exes.push(exe);
        }
    }
    Ok(exes)
}

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

/// Missing = defaults. Unreadable = defaults too, and the bad file is kept beside it (`settings.json.bad`) so the
/// next save cannot destroy what the owner may still want back.
/// An older file is migrated once and written back.
pub fn load(path: &Path) -> Settings {
    match std::fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<Settings>(&bytes).map(|mut s| {
            shortcuts::fill_missing(&mut s.shortcuts);
            s
        }) {
            Ok(mut s) if s.version < VERSION => {
                s.color_icons = true;
                s.version = VERSION;
                let _ = save(path, &s);
                s
            }
            Ok(s) => s,
            Err(_) => {
                let _ = std::fs::rename(path, path.with_extension("json.bad"));
                Settings::default()
            }
        },
        Err(_) => Settings::default(),
    }
}

/// Settings › About "Restore": a backup file's bytes. Only a Peeka settings file counts (another JSON would otherwise
/// read as all defaults and wipe what is there).
pub fn import(bytes: &[u8]) -> Option<Settings> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    (v.get("version")?.is_u64() && v.get("pins")?.is_array()).then_some(())?;
    serde_json::from_value(v).ok()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Tmp;

    fn app(id: &str) -> StartItem {
        StartItem::App { app_id: id.into() }
    }
    fn folder(name: &str, ids: &[&str]) -> StartItem {
        StartItem::Folder { name: name.into(), app_ids: ids.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn an_older_file_gets_new_shortcuts() {
        let t = Tmp::new();
        let mut old = Settings::default();
        old.shortcuts.retain(|k| k.id != ShortcutId::NextSession);
        let path = t.path().join("settings.json");
        save(&path, &old).unwrap();
        assert!(load(&path).shortcuts.iter().any(|k| k.id == ShortcutId::NextSession));
    }

    #[test]
    fn a_new_shortcut_never_takes_keys_the_owner_uses() {
        let t = Tmp::new();
        let mut old = Settings::default();
        old.shortcuts.retain(|k| k.id != ShortcutId::Switcher);
        old.shortcuts.iter_mut().find(|k| k.id == ShortcutId::Ask).unwrap().keys = "Alt+Q".into();
        let path = t.path().join("settings.json");
        save(&path, &old).unwrap();
        assert!(!load(&path).shortcuts.iter().any(|k| k.id == ShortcutId::Switcher));
    }

    #[test]
    fn import_takes_a_settings_file_and_nothing_else() {
        let bytes = serde_json::to_vec(&Settings { island_only: true, ..Settings::default() }).unwrap();
        assert!(import(&bytes).unwrap().island_only);
        for other in [&b"{}"[..], br#"{"version":"1.0.0","name":"x"}"#, b"[]", b"nonsense"] {
            assert!(import(other).is_none());
        }
    }

    #[test]
    fn start_items_old_file_derives_and_a_saved_grid_round_trips() {
        // a file from before folders: no field = None (the page derives the grid; nothing migrates)
        let old: Settings = serde_json::from_str(r#"{"version":1,"pins":[]}"#).unwrap();
        assert_eq!(old.start_items, None);
        assert!(!serde_json::to_string(&old).unwrap().contains("start_items"), "None is not written");
        let tmp = Tmp::new();
        let path = settings_path(tmp.path());
        let s = Settings { start_items: Some(vec![folder("Work", &["a", "b"]), app("c")]), ..Settings::default() };
        save(&path, &s).unwrap();
        assert_eq!(load(&path).start_items, s.start_items);
        // the page's shape
        assert_eq!(
            serde_json::to_string(&s.start_items).unwrap(),
            r#"[{"kind":"folder","name":"Work","appIds":["a","b"]},{"kind":"app","appId":"c"}]"#
        );
    }

    #[test]
    fn tray_items_old_file_is_none_and_a_patch_saves_them_cleaned() {
        let old: Settings = serde_json::from_str(r#"{"version":1,"pins":[]}"#).unwrap();
        assert_eq!(old.tray_items, None);
        assert!(!serde_json::to_string(&old).unwrap().contains("tray_items"), "None is not written");
        let patch: UiPatch =
            serde_json::from_str(r#"{"trayItems":[{"kind":"folder","name":" ","appIds":["exe:a","exe:b"]},{"kind":"app","appId":"exe:a"},{"kind":"app","appId":"exe:c"}]}"#)
                .unwrap();
        let next = apply_patch(&old, patch, |_| None, |_| None).unwrap();
        assert_eq!(next.tray_items, Some(vec![folder("Folder", &["exe:a", "exe:b"]), app("exe:c")]));
        assert_eq!(next.start_items, None, "Start's grid is untouched");
        let patch: UiPatch = serde_json::from_str(r#"{"trayHidden":["exe:C:/A.exe","","exe:C:/A.exe"]}"#).unwrap();
        assert_eq!(apply_patch(&next, patch, |_| None, |_| None).unwrap().tray_hidden, ["exe:C:/A.exe"]);
        let patch: UiPatch = serde_json::from_str(r#"{"stripSize":"large","islandSize":"small"}"#).unwrap();
        let sized = apply_patch(&next, patch, |_| None, |_| None).unwrap();
        assert_eq!((sized.strip_size.strip_px(), sized.icon_size, sized.island_size), (36, UiSize::Normal, UiSize::Small));
        assert_eq!(sized.island_hover_ms, 120);
        let patch: UiPatch = serde_json::from_str(r#"{"islandClickOpen":true,"islandHoverMs":99999}"#).unwrap();
        let clicky = apply_patch(&next, patch, |_| None, |_| None).unwrap();
        assert_eq!((clicky.island_click_open, clicky.island_hover_ms), (true, 2000));
        assert_eq!(to_ui(&next, |_| None).tray_items, next.tray_items);
        // a patch without the field keeps them
        assert_eq!(apply_patch(&next, UiPatch::default(), |_| None, |_| None).unwrap().tray_items, next.tray_items);
    }

    #[test]
    fn start_items_are_cleaned() {
        let long = "x".repeat(60);
        let got = clean_start_items(vec![
            folder("  ", &["a", "b"]),
            app("a"),                     // already in the folder
            folder("Solo", &["c", "a"]), // one app left -> that app
            folder("Empty", &[]),
            folder(&long, &["d", "e\u{7}", "e\u{7}"]),
            app(""),
            folder("Tab\tname", &["f", "g"]),
        ]);
        assert_eq!(
            got,
            vec![
                folder("Folder", &["a", "b"]),
                app("c"),
                folder(&"x".repeat(40), &["d", "e\u{7}"]),
                folder("Tabname", &["f", "g"]),
            ]
        );
        assert_eq!(clean_start_items((0..300).map(|i| app(&i.to_string())).collect()).len(), MAX_START_ITEMS);
    }

    #[test]
    fn missing_is_default_and_a_round_trip_keeps_everything() {
        let tmp = Tmp::new();
        let path = settings_path(tmp.path());
        let mut s = load(&path);
        assert_eq!(s, Settings::default());
        assert_eq!(s.taskbar_hide, HideMode::Full);
        assert!(s.autostart && s.secondary_strips && !s.dnd && !s.island_only);
        s.taskbar_hide = HideMode::Auto;
        s.pins.push(Pin { app_id: "exe:c:\\a.exe".into(), name: "A".into(), relaunch: None });
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
    }

    #[test]
    fn the_ui_view_and_patches() {
        let s = Settings::default();
        let ui = to_ui(&s, |exe| (exe == "winword.exe").then(|| ("Word".into(), "data:x".into())));
        assert_eq!(ui.shortcuts[&ShortcutId::Search], "Ctrl+K");
        assert_eq!(ui.shortcuts[&ShortcutId::FocusIsland], "Ctrl+Shift+Enter");
        assert_eq!(ui.shortcut_exceptions.len(), 14);
        assert_eq!(
            (ui.shortcut_exceptions[0].app_id.as_str(), ui.shortcut_exceptions[0].name.as_str()),
            ("exe:winword.exe", "Word")
        );
        assert_eq!(ui.shortcut_exceptions[1].name, "OUTLOOK", "no Start entry: the stem");
        let json = serde_json::to_value(&ui).unwrap();
        assert!(json["shortcuts"]["hide_island"].is_string() && json["secondaryStrips"].is_boolean());
        assert_eq!((json["captureVolumeKeys"].as_bool(), json["alertsApi"].as_bool()), (Some(true), Some(false)));
        assert_eq!((json["autostart"].as_bool(), json["taskbarHide"].as_str()), (Some(true), Some("full")));
        assert_eq!((json["mascotPranks"].as_bool(), json["colorIcons"].as_bool()), (Some(true), Some(true)));
        assert_eq!((json["celebrate"].as_bool(), json["watchDownloads"].as_bool()), (Some(true), Some(true)));
        assert_eq!(json["screenTint"].as_bool(), Some(true));
        assert_eq!(json["calmMotion"].as_bool(), Some(false));
        assert_eq!(json["stripMode"].as_str(), Some("fixed"));
        let p: UiPatch = serde_json::from_str(r#"{"stripHideApps":[{"appId":"exe:Zoom.exe"},{"appId":"exe:zoom.exe"}]}"#).unwrap();
        let next = apply_patch(&s, p, |_: &str| None, |_: &str| None).unwrap();
        assert_eq!((next.strip_hide_apps.clone(), to_ui(&next, |_| None).strip_hide_apps[0].name.as_str()), (vec!["zoom.exe".to_string()], "zoom"));
        assert_eq!(clean_app_names(vec![" Mail ".into(), "mail".into(), "\n".into(), "Teams".into()]), ["Mail", "Teams"]);
        let p: UiPatch = serde_json::from_str(r#"{"stripMode":"edge"}"#).unwrap();
        assert_eq!(apply_patch(&s, p, |_: &str| None, |_: &str| None).unwrap().strip_mode, StripMode::Edge);
        let p: UiPatch = serde_json::from_str(r#"{"calmMotion":true}"#).unwrap();
        assert!(apply_patch(&s, p, |_: &str| None, |_: &str| None).unwrap().calm_motion);
        let p: UiPatch =
            serde_json::from_str(r#"{"colorIcons":false,"mascotPranks":false,"celebrate":false,"watchDownloads":false,"screenTint":false}"#)
                .unwrap();
        let n = apply_patch(&s, p, |_: &str| None, |_: &str| None).unwrap();
        assert!(!n.color_icons && !n.mascot_pranks && !n.celebrate && !n.watch_downloads && !n.screen_tint);

        let ok = |_: &str| None;
        let none = |_: &str| None;
        let p: UiPatch = serde_json::from_str(r#"{"shortcuts":{"search":"Ctrl+Shift+A"}}"#).unwrap();
        assert_eq!(apply_patch(&s, p, ok, none).unwrap_err(), "This shortcut is assigned to another function.");
        let p: UiPatch = serde_json::from_str(r#"{"shortcuts":{"ask":"Ctrl+J"},"secondaryStrips":false}"#).unwrap();
        let n = apply_patch(&s, p, ok, none).unwrap();
        assert_eq!((n.shortcuts[1].keys.as_str(), n.secondary_strips), ("Ctrl+J", false));
        let p: UiPatch = serde_json::from_str(r#"{"captureVolumeKeys":false,"alertsApi":true}"#).unwrap();
        let n = apply_patch(&s, p, ok, none).unwrap();
        assert_eq!((n.capture_volume_keys, n.alerts_api), (false, true));
        let p: UiPatch = serde_json::from_str(r#"{"autostart":false,"taskbarHide":"off"}"#).unwrap();
        let n = apply_patch(&s, p, ok, none).unwrap();
        assert_eq!((n.autostart, n.taskbar_hide), (false, HideMode::Full), "the mode is not patched here");
        let p: UiPatch = serde_json::from_str(r#"{"shortcuts":{"ask":"nope"}}"#).unwrap();
        let why = |k: &str| (k == "nope").then(|| "not allowed".to_string());
        assert_eq!(apply_patch(&s, p, why, none).unwrap_err(), "not allowed");
        let p: UiPatch = serde_json::from_str(r#"{"shortcuts":{"ask":"Ctrl+Alt+Q"}}"#).unwrap();
        let altgr = |k: &str| shortcuts::altgr_reason(k, |vk, _| (vk == u16::from(b'Q')).then(|| "@".to_string()));
        assert!(apply_patch(&s, p, altgr, none).unwrap_err().contains("\"@\""), "Turkish Q: AltGr+Q is @");
        assert_eq!(json["clipPasswordMin"].as_u64(), Some(60), "one hour by default");
        let p: UiPatch = serde_json::from_str(r#"{"clipPasswordMin":15,"clipMedia":false}"#).unwrap();
        let n = apply_patch(&s, p, ok, none).unwrap();
        assert_eq!((n.clip_password_min, n.clip_media, n.clip_history), (15, false, true));
        let p: UiPatch = serde_json::from_str(r#"{"clipPasswordMin":120}"#).unwrap();
        assert!(apply_patch(&s, p, ok, none).is_err(), "never longer than an hour");
        assert!(!s.clip_hello, "Windows Hello is opt-in");
        let p: UiPatch = serde_json::from_str(r#"{"clipHello":true}"#).unwrap();
        assert!(apply_patch(&s, p, ok, none).unwrap().clip_hello);

        let p: UiPatch = serde_json::from_str(
            r#"{"shortcutExceptions":[{"appId":"exe:winword.exe","name":"Word"},{"appId":"lnk:c:\\w.lnk"}]}"#,
        )
        .unwrap();
        let n = apply_patch(&s, p, ok, |id| (id == "lnk:c:\\w.lnk").then(|| "code.exe".into())).unwrap();
        assert_eq!(n.shortcuts[0].exceptions, ["winword.exe", "code.exe"]);
        let p: UiPatch = serde_json::from_str(r#"{"shortcutExceptions":[{"appId":"aumid:X!App"}]}"#).unwrap();
        assert!(apply_patch(&s, p, ok, none).is_err(), "an app Notch cannot name an exe for");
    }

    #[test]
    fn an_old_file_gets_the_new_defaults_and_a_corrupt_one_is_kept_aside() {
        let tmp = Tmp::new();
        let path = tmp.write("settings.json", br#"{"taskbar_hide":"off"}"#);
        let s = load(&path);
        assert_eq!((s.taskbar_hide, s.shortcuts.len()), (HideMode::Off, 7));
        assert!(s.capture_volume_keys && !s.alerts_api, "an old file gets keys on, the HTTP adapter off");
        assert!(s.autostart, "an old file starts with Windows too");
        assert!(s.watch_downloads, "an old file gets the download watch on (names only)");
        assert!(s.screen_tint, "an old file gets the screen tint on");
        assert!(s.update_check, "an old file gets the daily version check on");
        assert!(s.color_icons && s.version == VERSION, "an old file gets colour icons");
        tmp.write("settings.json", b"{nope");
        assert_eq!(load(&path), Settings::default());
        assert!(path.with_extension("json.bad").exists());
    }

    #[test]
    fn colour_icons_migrate_once_and_a_later_choice_sticks() {
        let tmp = Tmp::new();
        let path = tmp.write("settings.json", br#"{"color_icons":false,"dnd":true}"#);
        let s = load(&path);
        assert!(s.color_icons && s.dnd, "the old default false is not a choice");
        let on_disk: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!((on_disk["version"].as_u64(), on_disk["color_icons"].as_bool()), (Some(1), Some(true)), "written back once");
        let p: UiPatch = serde_json::from_str(r#"{"colorIcons":false}"#).unwrap();
        save(&path, &apply_patch(&s, p, |_: &str| None, |_: &str| None).unwrap()).unwrap();
        assert!(!load(&path).color_icons, "the user's later off is kept");
        tmp.write("settings.json", br#"{"version":1,"color_icons":false}"#);
        assert!(!load(&path).color_icons, "a versioned false is a choice");
    }

    #[test]
    fn island_only_leaves_the_taskbar_alone_and_keeps_the_chosen_mode() {
        let mut s = Settings { taskbar_hide: HideMode::Full, ..Settings::default() };
        assert_eq!(s.taskbar_mode(), HideMode::Full);
        s.island_only = true;
        assert_eq!((s.taskbar_mode(), s.taskbar_hide), (HideMode::Off, HideMode::Full));
        let p: UiPatch = serde_json::from_str(r#"{"islandOnly":false}"#).unwrap();
        assert!(!apply_patch(&s, p, |_| None, |_| None).unwrap().island_only);
    }
}
