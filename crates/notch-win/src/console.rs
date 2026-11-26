//! The command line from the release build, which has no console of its own (`windows_subsystem = "windows"`).

/// Writes to the calling terminal. A redirected or piped stdout is already there and is left alone.
#[cfg(windows)]
pub fn attach_parent() {
    use windows::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};
    // SAFETY: no pointers; both calls only fail.
    unsafe {
        if GetStdHandle(STD_OUTPUT_HANDLE).map_or(true, |h| h.0.is_null() || h.is_invalid()) {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}
