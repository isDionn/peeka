//! Quick settings Windows has no public switch for: the app/system theme (the Personalize registry values, then the
//! "ImmersiveColorSet" broadcast apps listen for) and the power mode (powrprof.dll's overlay calls, loaded at run time
//! so a Windows without them just has no tile).

use notch_core::status::PowerMode;

#[cfg(windows)]
mod imp {
    use super::PowerMode;
    use windows::core::{s, w, GUID, PCWSTR};
    use windows::Win32::Foundation::{ERROR_SUCCESS, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD};
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

    const THEME: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

    pub fn dark_mode() -> Option<bool> {
        let (mut light, mut len) = (0u32, 4u32);
        // SAFETY: a DWORD value into a DWORD of that length.
        let code = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, THEME, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some((&mut light as *mut u32).cast()), Some(&mut len))
        };
        (code == ERROR_SUCCESS).then_some(light == 0)
    }

    pub fn set_dark_mode(on: bool) -> bool {
        let light = u32::from(!on);
        let ok = [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")].into_iter().all(|name| {
            // SAFETY: a DWORD of 4 bytes.
            let code = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, THEME, name, REG_DWORD.0, Some((&light as *const u32).cast()), 4) };
            code == ERROR_SUCCESS
        });
        let what = w!("ImmersiveColorSet");
        // SAFETY: a static string; a hung window costs at most the timeout.
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.0 as isize), SMTO_ABORTIFHUNG, 100, None) };
        ok
    }

    type Get = unsafe extern "system" fn(*mut GUID) -> u32;
    type Set = unsafe extern "system" fn(GUID) -> u32;

    fn proc(name: windows::core::PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
        // SAFETY: a system DLL by name, from System32 only; it stays loaded.
        unsafe { GetProcAddress(LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?, name) }
    }

    pub fn power_mode() -> Option<PowerMode> {
        // SAFETY: the export's signature.
        let get: Get = unsafe { std::mem::transmute(proc(s!("PowerGetActualOverlayScheme"))?) };
        let mut g = GUID::zeroed();
        // SAFETY: writes one GUID.
        (unsafe { get(&mut g) } == 0).then(|| PowerMode::from_guid(g.to_u128()))
    }

    pub fn set_power_mode(mode: PowerMode) -> bool {
        let Some(p) = proc(s!("PowerSetActiveOverlayScheme")) else { return false };
        // SAFETY: the export's signature; the GUID goes by value (16 bytes: by hidden pointer on x64, as C passes it).
        let set: Set = unsafe { std::mem::transmute(p) };
        // SAFETY: as above.
        unsafe { set(GUID::from_u128(mode.guid())) == 0 }
    }
}

#[cfg(windows)]
pub use imp::{dark_mode, power_mode, set_dark_mode, set_power_mode};

#[cfg(not(windows))]
pub fn dark_mode() -> Option<bool> {
    None
}
#[cfg(not(windows))]
pub fn set_dark_mode(_on: bool) -> bool {
    false
}
#[cfg(not(windows))]
pub fn power_mode() -> Option<PowerMode> {
    None
}
#[cfg(not(windows))]
pub fn set_power_mode(_mode: PowerMode) -> bool {
    false
}

/// Real registry and powrprof, read only.
#[cfg(all(test, windows))]
#[test]
fn reads_without_writing() {
    let _ = (dark_mode(), power_mode());
}
