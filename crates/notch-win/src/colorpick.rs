//! "Pick a color": the next left click anywhere gives that pixel's colour instead of reaching the app under it; a
//! right click cancels, and the mouse hook is gone after one of them or `TIMEOUT`. The colour is only returned.

/// Windows's `COLORREF` (0x00BBGGRR) as "#RRGGBB"; `CLR_INVALID` (off screen, a protected surface) = None.
pub fn hex(colorref: u32) -> Option<String> {
    (colorref != 0xFFFF_FFFF).then(|| {
        let [r, g, b, _] = colorref.to_le_bytes();
        format!("#{r:02X}{g:02X}{b:02X}")
    })
}

#[cfg(windows)]
mod hook {
    use std::cell::Cell;
    use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, PostQuitMessage, MSLLHOOKSTRUCT, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
    };

    thread_local! {
        /// Where the left button went down; the hook thread's own.
        pub static AT: Cell<Option<POINT>> = const { Cell::new(None) };
    }

    pub unsafe extern "system" fn proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            match wparam.0 as u32 {
                WM_LBUTTONDOWN => {
                    // SAFETY: a mouse hook's lparam points to this struct for the call.
                    AT.set(Some(unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) }.pt));
                    return LRESULT(1);
                }
                WM_RBUTTONDOWN => return LRESULT(1),
                // The release is swallowed too (no stray click or context menu), then the loop ends. A release
                // whose press came before the hook (the menu click itself) passes.
                WM_LBUTTONUP if AT.get().is_some() => {
                    // SAFETY: ends this thread's message loop.
                    unsafe { PostQuitMessage(0) };
                    return LRESULT(1);
                }
                WM_RBUTTONUP => {
                    AT.set(None);
                    // SAFETY: as above.
                    unsafe { PostQuitMessage(0) };
                    return LRESULT(1);
                }
                _ => {}
            }
        }
        // SAFETY: passing the event on unchanged.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }
}

/// Blocks until the next click (or 30 s): "#RRGGBB" under a left click, None when cancelled or timed out, or when a
/// pick is already waiting.
#[cfg(windows)]
pub fn pick() -> Option<String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, KillTimer, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, MSG, WH_MOUSE_LL,
        WM_TIMER,
    };
    const TIMEOUT_MS: u32 = 30_000;
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::SeqCst) {
        return None;
    }
    // Its own thread: a low-level hook needs a message loop on the thread that installed it.
    let at = std::thread::spawn(|| {
        // SAFETY: our own module handle and a plain function; unhooked below, before the thread ends.
        let hook = unsafe {
            let module = GetModuleHandleW(None).ok().map(Into::into);
            SetWindowsHookExW(WH_MOUSE_LL, Some(hook::proc), module, 0)
        }
        .ok()?;
        // SAFETY: a thread timer, killed below.
        let timer = unsafe { SetTimer(None, 0, TIMEOUT_MS, None) };
        let mut msg = MSG::default();
        let mut timed_out = false;
        // SAFETY: the message loop the hook needs; WM_QUIT (a click) or the timer ends it.
        while !timed_out && unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            timed_out = msg.message == WM_TIMER;
            unsafe { DispatchMessageW(&msg) };
        }
        // SAFETY: the timer and hook made above.
        unsafe {
            let _ = KillTimer(None, timer);
            let _ = UnhookWindowsHookEx(hook);
        }
        hook::AT.get().filter(|_| !timed_out)
    })
    .join()
    .ok()
    .flatten();
    let colour = at.and_then(|p| {
        // SAFETY: the screen DC, read and released here.
        unsafe {
            let screen = GetDC(None);
            let c = GetPixel(screen, p.x, p.y);
            ReleaseDC(None, screen);
            hex(c.0)
        }
    });
    BUSY.store(false, Ordering::SeqCst);
    colour
}

#[cfg(test)]
mod tests {
    #[test]
    fn colorref_is_blue_green_red() {
        assert_eq!(super::hex(0x00_33_66_CC).as_deref(), Some("#CC6633"));
        assert_eq!(super::hex(0xFFFF_FFFF), None);
    }
}
