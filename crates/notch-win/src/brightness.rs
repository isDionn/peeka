//! Monitor brightness over DDC/CI (`dxva2`: `GetMonitorBrightness` / `SetMonitorBrightness`).
//! shortcut: a laptop's built-in panel answers only through WMI (`WmiMonitorBrightnessMethods`), not read here; such
//! a machine gets "unsupported" and the slider is hidden. Add the WMI path in Wave 2 if the owner's machine needs it.
//! DDC/CI calls can take ~50 ms each: read once at start and after a set, never on the status tick.

/// Raw DDC value in `min..=max` -> whole percent.
pub fn percent(min: u32, cur: u32, max: u32) -> Option<u8> {
    (max > min).then(|| ((cur.clamp(min, max) - min) as f64 * 100.0 / (max - min) as f64).round() as u8)
}

/// Percent -> the raw value for `min..=max`.
pub fn raw(min: u32, max: u32, pct: u8) -> u32 {
    min + ((max.saturating_sub(min)) as f64 * f64::from(pct.min(100)) / 100.0).round() as u32
}

#[cfg(windows)]
fn primary() -> windows::Win32::Graphics::Gdi::HMONITOR {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
    // SAFETY: (0,0) is always on the primary.
    unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) }
}

/// The other monitors, in Windows' enumeration order.
#[cfg(windows)]
fn others() -> Vec<windows::Win32::Graphics::Gdi::HMONITOR> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the Vec below, alive for the whole enumeration.
        unsafe { (*(list.0 as *mut Vec<HMONITOR>)).push(m) };
        true.into()
    }
    let mut list: Vec<HMONITOR> = vec![];
    // SAFETY: the callback only runs during this call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut list as *mut _ as isize)) };
    let first = primary();
    list.retain(|m| *m != first);
    list
}

#[cfg(windows)]
fn with_monitor<T>(hmon: windows::Win32::Graphics::Gdi::HMONITOR, f: impl FnOnce(windows::Win32::Foundation::HANDLE) -> Option<T>) -> Option<T> {
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitors, GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
        PHYSICAL_MONITOR,
    };
    // SAFETY: the physical monitor array is ours and destroyed before returning.
    unsafe {
        let mut n = 0u32;
        GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut n).ok()?;
        if n == 0 {
            return None;
        }
        let mut list = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(hmon, &mut list).ok()?;
        let out = f(list[0].hPhysicalMonitor);
        let _ = DestroyPhysicalMonitors(&list);
        out
    }
}

/// The primary monitor: 0-100, None = not controllable.
#[cfg(windows)]
pub fn read() -> Option<u8> {
    read_of(primary())
}

/// (position among the other monitors, 0-100) for those that answer.
#[cfg(windows)]
pub fn read_others() -> Vec<(usize, u8)> {
    others().into_iter().enumerate().filter_map(|(i, m)| Some((i, read_of(m)?))).collect()
}

#[cfg(windows)]
fn read_of(m: windows::Win32::Graphics::Gdi::HMONITOR) -> Option<u8> {
    use windows::Win32::Devices::Display::GetMonitorBrightness;
    with_monitor(m, |h| {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        // SAFETY: a physical monitor handle valid inside `with_monitor`; out-params are ours.
        (unsafe { GetMonitorBrightness(h, &mut min, &mut cur, &mut max) } != 0).then_some(())?;
        percent(min, cur, max)
    })
}

/// True = the monitor took it.
#[cfg(windows)]
pub fn set(pct: u8) -> bool {
    set_of(primary(), pct)
}

#[cfg(windows)]
pub fn set_other(index: usize, pct: u8) -> bool {
    others().get(index).is_some_and(|m| set_of(*m, pct))
}

#[cfg(windows)]
fn set_of(m: windows::Win32::Graphics::Gdi::HMONITOR, pct: u8) -> bool {
    use windows::Win32::Devices::Display::{GetMonitorBrightness, SetMonitorBrightness};
    with_monitor(m, |h| {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        // SAFETY: as in `read`.
        unsafe {
            (GetMonitorBrightness(h, &mut min, &mut cur, &mut max) != 0).then_some(())?;
            (SetMonitorBrightness(h, raw(min, max, pct)) != 0).then_some(())
        }
    })
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ddc_ranges_map_to_percent_and_back() {
        assert_eq!(percent(0, 50, 100), Some(50));
        assert_eq!(percent(10, 10, 10), None, "a fake range is not controllable");
        assert_eq!(percent(0, 300, 255), Some(100));
        assert_eq!(raw(0, 255, 50), 128);
        assert_eq!(raw(20, 120, 200), 120, "over 100 % is 100 %");
    }
}
