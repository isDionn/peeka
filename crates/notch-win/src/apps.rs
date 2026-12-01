//! The few window readings the Notch needs: who copied (clipboard) and where a session's terminal is.

#[cfg(windows)]
use notch_core::apps::RawWindow;

#[cfg(windows)]
mod sys {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HWND};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, GWL_EXSTYLE,
    };

    use crate::wide_to_string;

    pub fn hwnd(h: isize) -> HWND {
        HWND(h as _)
    }

    pub fn text(h: HWND) -> String {
        let mut buf = [0u16; 512];
        // SAFETY: a window handle from EnumWindows / GetForegroundWindow; the buffer is ours.
        let n = unsafe { GetWindowTextW(h, &mut buf) }.max(0) as usize;
        wide_to_string(&buf[..n.min(buf.len())])
    }

    pub fn class(h: HWND) -> String {
        let mut buf = [0u16; 256];
        // SAFETY: as above.
        let n = unsafe { GetClassNameW(h, &mut buf) }.max(0) as usize;
        wide_to_string(&buf[..n.min(buf.len())])
    }

    pub fn ex_style(h: HWND) -> u32 {
        // SAFETY: as above; a stale handle answers 0.
        unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 }
    }

    pub fn cloaked(h: HWND) -> bool {
        let mut value = 0u32;
        // SAFETY: DWMWA_CLOAKED writes one DWORD into `value`.
        let ok = unsafe {
            DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut value as *mut u32 as *mut _, std::mem::size_of::<u32>() as u32)
        };
        ok.is_ok() && value != 0
    }

    pub fn pid(h: HWND) -> u32 {
        let mut pid = 0u32;
        // SAFETY: as above; out-param is ours.
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        pid
    }

    /// Full exe path of a process; "" when it cannot be opened (elevated / protected).
    pub fn exe_path(pid: u32) -> String {
        // SAFETY: limited query rights on a plain pid; the result is checked and the handle closed.
        let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: the buffer and its length are ours; the handle is valid until CloseHandle.
        let ok = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) };
        // SAFETY: we own the handle.
        let _ = unsafe { CloseHandle(process) };
        if ok.is_ok() {
            String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())])
        } else {
            String::new()
        }
    }
}

/// The exe path of the window's process ("" = unknown); the foreground watcher uses it too.
#[cfg(windows)]
pub fn exe_of_window(hwnd: isize) -> String {
    sys::exe_path(sys::pid(sys::hwnd(hwnd)))
}

#[cfg(windows)]
pub fn pid_of_window(hwnd: isize) -> u32 {
    sys::pid(sys::hwnd(hwnd))
}

#[cfg(windows)]
pub fn title_of_window(hwnd: isize) -> String {
    sys::text(sys::hwnd(hwnd))
}

/// Every top-level window handle, front-most first.
#[cfg(windows)]
pub fn z_order() -> Vec<isize> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::EnumWindows;

    unsafe extern "system" fn collect(h: HWND, out: LPARAM) -> windows::core::BOOL {
        // SAFETY: `out` is the &mut Vec below, alive for the whole EnumWindows call.
        unsafe { &mut *(out.0 as *mut Vec<isize>) }.push(h.0 as isize);
        true.into()
    }
    let mut handles: Vec<isize> = Vec::new();
    // SAFETY: the callback only pushes into `handles`, which outlives the call.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut handles as *mut Vec<isize> as isize)) };
    handles
}

/// Top-level windows in Z-order, our own left out. Hidden windows are skipped early (the filter drops them anyway).
#[cfg(windows)]
pub fn enumerate() -> Vec<RawWindow> {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{GetPropW, GetWindow, IsWindowVisible, GW_OWNER};

    let handles = z_order();

    let (own_pid, own_exe) = (std::process::id(), std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
    handles
        .into_iter()
        .filter_map(|raw| {
            let h = sys::hwnd(raw);
            // SAFETY: handles from EnumWindows; a window that closed meanwhile only answers false / empty.
            let visible = unsafe { IsWindowVisible(h).as_bool() };
            if !visible {
                return None;
            }
            let title = sys::text(h);
            if title.trim().is_empty() {
                return None;
            }
            // SAFETY: as above.
            let owned = unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
            let pid = sys::pid(h);
            let exe_path = sys::exe_path(pid);
            if notch_core::apps::is_own(pid, &exe_path, own_pid, &own_exe) {
                return None;
            }
            Some(RawWindow {
                hwnd: raw,
                title,
                class: sys::class(h),
                ex_style: sys::ex_style(h),
                visible,
                cloaked: sys::cloaked(h),
                // SAFETY: as above; a constant property name.
                deleted: !unsafe { GetPropW(h, w!("ITaskList_Deleted")) }.is_invalid(),
                owned,
            })
        })
        .collect()
}

/// The foreground window's handle (0 = none).
#[cfg(windows)]
pub fn foreground() -> isize {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: no arguments.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Minimise a window (the strip's second click on the app already in front, as the Windows taskbar does).

/// Restores and raises a window. False = Windows declined, or the handle is stale.
#[cfg(windows)]
pub fn focus(hwnd: isize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindowAsync, SW_RESTORE};
    let h = sys::hwnd(hwnd);
    // SAFETY: a handle just listed; a stale one just fails.
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        SetForegroundWindow(h).as_bool()
    }
}
