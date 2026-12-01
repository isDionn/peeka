//! Alt+Y / Alt+N as global keys, registered ONLY while an approval the owner can answer is shown (so they are never taken from
//! other apps otherwise). A thread of its own with its own message queue: `RegisterHotKey` with no window posts `WM_HOTKEY` there.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY};

const ALLOW: i32 = 1;
const DENY: i32 = 2;

/// Starts the thread. Set `want` while an approval is shown; the receiver gets `true` for Alt+Y and `false` for Alt+N.
pub fn start() -> (Arc<AtomicBool>, UnboundedReceiver<bool>) {
    let want = Arc::new(AtomicBool::new(false));
    let (tx, rx) = unbounded();
    let w = want.clone();
    let _ = std::thread::Builder::new().name("notch-hotkeys".into()).spawn(move || {
        let mut on = false;
        let mut msg = MSG::default();
        loop {
            let wanted = w.load(Ordering::Relaxed);
            if wanted != on {
                // SAFETY: plain calls for this thread's own hot keys.
                unsafe {
                    if wanted {
                        let y = RegisterHotKey(None, ALLOW, MOD_ALT | MOD_NOREPEAT, u32::from(b'Y'));
                        let n = RegisterHotKey(None, DENY, MOD_ALT | MOD_NOREPEAT, u32::from(b'N'));
                        if y.is_err() || n.is_err() {
                            log::warn!("notch: Alt+Y / Alt+N are taken by another program");
                        }
                    } else {
                        let _ = UnregisterHotKey(None, ALLOW);
                        let _ = UnregisterHotKey(None, DENY);
                    }
                }
                on = wanted;
            }
            // SAFETY: `msg` outlives the call.
            while unsafe { PeekMessageW(&mut msg, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) }.as_bool() {
                if on && tx.unbounded_send(msg.wParam.0 as i32 == ALLOW).is_err() {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });
    (want, rx)
}
