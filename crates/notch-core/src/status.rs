//! The strip's right side and the status card: volume, brightness, radios, network, battery. The Windows readers fill these from raw
//! API values through the pure mappers below.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battery {
    pub percent: Option<u8>,
    pub charging: bool,
    /// On the charger (`ACLineStatus` 1); true at 100 % too, where `charging` is false.
    pub plugged: bool,
    /// On battery: time left, "3 sa 10 dk". While charging: the approximate time to full (`time_to_full`; the page
    /// says "about"). None when Windows does not know.
    pub remaining: Option<String>,
}

/// `SYSTEM_POWER_STATUS` fields -> a battery; None = no battery (a desktop) or Windows does not know.
/// `BatteryFlag` 8 charging, 128 no battery, 255 unknown; `BatteryLifePercent` 0-100 or 255 unknown;
/// `BatteryLifeTime` seconds left or `u32::MAX` unknown; `ACLineStatus` 1 on the charger.
pub fn battery_from_raw(flag: u8, percent: u8, life_secs: u32, ac_line: u8) -> Option<Battery> {
    if flag == 255 || flag & 128 != 0 {
        return None;
    }
    let charging = flag & 8 != 0;
    Some(Battery {
        percent: (percent <= 100).then_some(percent),
        charging,
        plugged: ac_line == 1,
        remaining: (!charging && life_secs != u32::MAX).then(|| remaining_text(life_secs)),
    })
}

/// Approximate seconds to full from `SYSTEM_BATTERY_STATE` (mWh, and `Rate` in mW, positive while charging; the
/// field is a LONG Windows hands out as ULONG). None when it is not charging or the numbers make no sense. Linear:
/// the last few percent charge slower, so this reads short near full (the page says "about").
pub fn time_to_full(max_mwh: u32, remaining_mwh: u32, rate_raw: u32) -> Option<u32> {
    let rate = rate_raw as i32;
    if rate <= 0 || max_mwh == 0 || remaining_mwh >= max_mwh {
        return None;
    }
    let secs = u64::from(max_mwh - remaining_mwh) * 3600 / rate as u64;
    (secs <= 24 * 3600).then_some(secs as u32)
}

/// 11400 s -> "3 sa 10 dk", under an hour "42 dk".
pub fn remaining_text(secs: u32) -> String {
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    if h == 0 {
        format!("{m} dk")
    } else {
        format!("{h} sa {m} dk")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Volume {
    pub percent: u8,
    pub muted: bool,
}

/// `IAudioEndpointVolume::GetMasterVolumeLevelScalar` (0.0-1.0) -> whole percent.
pub fn volume_from_scalar(level: f32, muted: bool) -> Volume {
    let level = if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 };
    Volume { percent: (level * 100.0).round() as u8, muted }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    Unknown,
    None,
    Local,
    Internet,
    Constrained,
}

/// `NL_NETWORK_CONNECTIVITY_LEVEL_HINT` -> what the strip shows. 5 ("hidden") is Windows's own "do not show".
pub fn network_from_level(level: i32) -> Network {
    match level {
        1 => Network::None,
        2 => Network::Local,
        3 => Network::Internet,
        4 => Network::Constrained,
        _ => Network::Unknown,
    }
}

/// One radio tile: on/off and what it is connected to. `name` (Wi-Fi SSID, Bluetooth device) is None until Notch can
/// read it (Wave 2); the UI then shows "Open" rather than a made-up name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Radio {
    pub on: bool,
    pub name: Option<String>,
}

/// The status card's and the strip's one shape (`ui/src/bridge.ts` `Status`). Every field Windows could not give is
/// None / null, never a guess.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// 0-100; None = no speaker / unreadable.
    pub volume: Option<u8>,
    pub muted: bool,
    /// The primary monitor's, 0-100; None = not controllable (most desktop monitors without DDC/CI).
    pub brightness: Option<u8>,
    /// None = this machine has no such radio (or the radio API is unavailable).
    pub wifi: Option<Radio>,
    pub bluetooth: Option<Radio>,
    /// Notch's own "do not disturb" (settings), not Windows Focus.
    pub dnd: bool,
    /// When DND ends ("18:00'e kadar"). Always None: Notch's DND has no end time yet (`set_dnd` takes only on/off).
    #[serde(rename = "dndUntil")]
    pub dnd_until: Option<String>,
    pub network: Network,
    pub battery: Option<Battery>,
    /// "Keep awake" is on (this run only; Peeka's own, filled by the app).
    #[serde(rename = "keepAwake")]
    pub keep_awake: bool,
    /// Windows' app theme is dark; None = unreadable.
    #[serde(rename = "darkMode")]
    pub dark_mode: Option<bool>,
    /// Windows' power mode; None = this PC or plan has none.
    #[serde(rename = "powerMode")]
    pub power_mode: Option<PowerMode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerMode {
    Efficiency,
    Balanced,
    Performance,
}

impl PowerMode {
    /// Windows' "power mode overlay" ids.
    pub fn guid(self) -> u128 {
        match self {
            Self::Efficiency => 0x961cc777_2547_4f9d_8174_7d86181b8a7a,
            Self::Balanced => 0,
            Self::Performance => 0xded574b5_45a0_4f42_8737_46345c09c238,
        }
    }

    /// Any other overlay (a vendor's, Windows 10's "better performance") shows as balanced.
    pub fn from_guid(g: u128) -> Self {
        [Self::Efficiency, Self::Performance].into_iter().find(|m| m.guid() == g).unwrap_or(Self::Balanced)
    }
}

#[test]
fn power_mode_ids() {
    for m in [PowerMode::Efficiency, PowerMode::Balanced, PowerMode::Performance] {
        assert_eq!(PowerMode::from_guid(m.guid()), m);
    }
    assert_eq!(PowerMode::from_guid(7), PowerMode::Balanced);
}

impl Default for Status {
    fn default() -> Self {
        Self {
            volume: None,
            muted: false,
            brightness: None,
            wifi: None,
            bluetooth: None,
            dnd: false,
            dnd_until: None,
            network: Network::Unknown,
            battery: None,
            keep_awake: false,
            dark_mode: None,
            power_mode: None,
        }
    }
}

/// One active output device (Status panel's audio switcher). `id` is Windows's endpoint id, sent back as is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioOutput {
    pub id: String,
    pub name: String,
    pub default: bool,
}

/// `audio_get`: the outputs and the default microphone's mute (None = no microphone).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Audio {
    pub outputs: Vec<AudioOutput>,
    #[serde(rename = "micMuted")]
    pub mic_muted: Option<bool>,
}

/// One app's row in the Status panel's mixer (`audio_sessions`). `id` is `session_key` of the app id, so no exe path
/// reaches the page; `icon` "" = none (the page draws the name's letter).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioSession {
    pub id: String,
    pub app: String,
    pub icon: String,
    #[serde(rename = "colorIcon")]
    pub color_icon: Option<String>,
    /// 0..1, Windows's own session scalar.
    pub volume: f32,
    pub muted: bool,
}

/// The mixer row id the page sends back: a hash of the app id (same app, same id, for this build).
pub fn session_key(app_id: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    app_id.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// One row per app in first-seen order (Windows lists sessions oldest first, so rows don't jump): an app with several
/// sessions (Chrome's processes) shows its loudest one and counts as muted only when all are.
pub fn group_sessions(items: impl IntoIterator<Item = (String, f32, bool)>) -> Vec<(String, f32, bool)> {
    let mut out: Vec<(String, f32, bool)> = Vec::new();
    for (app, volume, muted) in items {
        match out.iter_mut().find(|r| r.0 == app) {
            Some(r) => {
                r.1 = r.1.max(volume);
                r.2 &= muted;
            }
            None => out.push((app, volume, muted)),
        }
    }
    out
}

/// A volume from the page: clamped to 0..1; NaN / infinity refused.
pub fn clamp_volume(v: f64) -> Option<f32> {
    v.is_finite().then(|| v.clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_unknowns_and_no_battery() {
        assert_eq!(battery_from_raw(128, 255, 0, 1), None, "a desktop");
        assert_eq!(battery_from_raw(255, 255, 0, 1), None);
        let b = battery_from_raw(8 | 2, 54, 600, 1).unwrap();
        assert_eq!(b, Battery { percent: Some(54), charging: true, plugged: true, remaining: None });
        let low = battery_from_raw(4, 255, u32::MAX, 0).unwrap();
        assert_eq!((low.percent, low.remaining, low.plugged), (None, None, false));
        assert_eq!(battery_from_raw(0, 78, 11400, 0).unwrap().remaining.as_deref(), Some("3 sa 10 dk"));
        assert_eq!(remaining_text(2520), "42 dk");
    }

    #[test]
    fn time_to_full_is_linear_and_refuses_nonsense() {
        assert_eq!(time_to_full(50_000, 25_000, 25_000), Some(3600));
        assert_eq!(time_to_full(50_000, 49_000, 30_000).map(remaining_text).as_deref(), Some("2 dk"));
        assert_eq!(time_to_full(50_000, 25_000, (-9_000i32) as u32), None, "discharging");
        assert_eq!(time_to_full(50_000, 25_000, 0), None);
        assert_eq!(time_to_full(50_000, 50_000, 9_000), None, "full");
        assert_eq!(time_to_full(0, 0, 9_000), None);
        assert_eq!(time_to_full(50_000, 0, 1), None, "a trickle: over a day is not an estimate");
    }

    #[test]
    fn status_serialises_as_the_ui_reads_it() {
        let v = serde_json::to_value(Status::default()).unwrap();
        assert_eq!(v["wifi"], serde_json::Value::Null);
        assert_eq!(v["network"], "unknown");
        assert_eq!(v["volume"], serde_json::Value::Null);
    }

    #[test]
    fn volume_and_network_map() {
        assert_eq!(volume_from_scalar(0.456, false), Volume { percent: 46, muted: false });
        assert_eq!(volume_from_scalar(f32::NAN, true).percent, 0);
        assert_eq!(volume_from_scalar(3.0, false).percent, 100);
        assert_eq!(network_from_level(3), Network::Internet);
        assert_eq!(network_from_level(5), Network::Unknown);
    }

    #[test]
    fn mixer_groups_per_app_and_clamps_page_volumes() {
        let s = |a: &str, v: f32, m: bool| (a.to_string(), v, m);
        let rows = group_sessions([s("exe:chrome", 0.2, true), s("exe:spotify", 0.5, false), s("exe:chrome", 0.8, false)]);
        assert_eq!(rows, vec![s("exe:chrome", 0.8, false), s("exe:spotify", 0.5, false)], "first-seen order, loudest, muted only if all");
        assert!(group_sessions([s("a", 0.1, true), s("a", 0.3, true)])[0].2, "all muted");
        assert_eq!(clamp_volume(1.7), Some(1.0));
        assert_eq!(clamp_volume(-0.2), Some(0.0));
        assert_eq!(clamp_volume(0.25), Some(0.25));
        assert_eq!(clamp_volume(f64::NAN), None);
        assert_eq!(clamp_volume(f64::INFINITY), None);
        assert_eq!(session_key("exe:c:/x/a.exe"), session_key("exe:c:/x/a.exe"));
        assert_ne!(session_key("exe:a"), session_key("exe:b"));
        assert!(!session_key("exe:c:/secret/a.exe").contains("secret"), "no path in the id");
    }
}
