//! The Notch's Windows adapters behind `notch-core`. Every Win32 call is `#[cfg(windows)]`; the small pure helpers
//! beside them carry the decision tests, so `cargo test` never reaches the live desktop.

pub mod apps;
pub mod capture;
pub mod clip_image;
pub mod clipboard;
pub mod colorpick;
pub mod cpu;
pub mod dpapi;
pub mod drag;
pub mod hello;
pub mod ocr;
pub mod presence;
pub mod session_window;
pub mod sysmon;

/// UTF-16 buffer up to its first NUL, lossy.
pub fn wide_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// NUL-terminated UTF-16 for a Win32 `PCWSTR`.
pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// COM (and WinRT) for this thread, multi-threaded; "already initialised" in either apartment is fine.
#[cfg(windows)]
pub fn com() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    // SAFETY: plain COM init, no reserved pointer.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_strings_round_trip_and_stop_at_nul() {
        let w = to_wide("Éa");
        assert_eq!(w.last(), Some(&0));
        assert_eq!(wide_to_string(&w), "Éa");
        assert_eq!(wide_to_string(&[0x41, 0, 0x42]), "A");
        assert_eq!(wide_to_string(&[0x41, 0x42]), "AB");
    }
}
