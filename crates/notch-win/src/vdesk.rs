//! Which virtual desktop is in front, read from Explorer's own registry values (read-only; no undocumented COM).

#[cfg(windows)]
fn binary(key: &str, value: &str) -> Option<Vec<u8>> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
    let (key, value) = (crate::to_wide(key), crate::to_wide(value));
    // shortcut: 64 desktops of 16 bytes; more reads as "unknown".
    let mut buf = [0u8; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: NUL-terminated strings; at most `size` bytes go into `buf`.
    let got = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(value.as_ptr()), RRF_RT_REG_BINARY, None, Some(buf.as_mut_ptr().cast()), Some(&mut size))
    };
    got.is_ok().then(|| buf[..size as usize].to_vec())
}

/// None = unreadable, or Windows has not written the values yet (only one desktop so far).
#[cfg(windows)]
pub fn current() -> Option<notch_core::screens::VirtualDesktop> {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";
    let ids = binary(KEY, "VirtualDesktopIDs")?;
    // Windows 11 keeps the current id beside the list; Windows 10 under the sign-in session.
    // shortcut: session 1 only (the console user); a second Windows session shows nothing on Windows 10.
    let now = binary(KEY, "CurrentVirtualDesktop").or_else(|| {
        binary(r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\1\VirtualDesktops", "CurrentVirtualDesktop")
    })?;
    notch_core::screens::desktop_position(&ids, &now)
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn this_machine_reads_a_sane_position_or_nothing() {
        let d = super::current();
        eprintln!("virtual desktop: {d:?}"); // seen with --nocapture
        if let Some(d) = d {
            assert!(d.current >= 1 && d.current <= d.count);
        }
    }
}
