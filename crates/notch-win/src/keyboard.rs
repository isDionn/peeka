// Peeka — original implementation (MIT).
//! Asks the installed keyboard layouts what a Ctrl+Alt(+Shift) combination types, for
//! `notch_core::shortcuts::altgr_reason`.

/// Text that Ctrl+Alt(+Shift)+`vk` produces on the first installed layout where it produces any printable
/// character. Windows treats Ctrl+Alt as AltGr, so registering such a combination globally would stop the owner
/// typing that character (on Turkish Q, AltGr+Q is `@`).
#[cfg(windows)]
pub fn ctrl_alt_types(vk: u16, shift: bool) -> Option<String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayoutList, MapVirtualKeyExW, ToUnicodeEx, MAPVK_VK_TO_VSC, VK_CONTROL, VK_MENU, VK_SHIFT,
    };
    // ToUnicodeEx flag: leave the keyboard state alone, so probing a dead key does not alter the next keystroke.
    const KEEP_STATE: u32 = 0x4;
    const DOWN: u8 = 0x80;

    let mut layouts = [Default::default(); 32];
    // SAFETY: the slice is valid for writes of its full length, which the call is told.
    let count = unsafe { GetKeyboardLayoutList(Some(&mut layouts)) };
    let count = usize::try_from(count).unwrap_or(0).min(layouts.len());

    let mut state = [0u8; 256];
    state[usize::from(VK_CONTROL.0)] = DOWN;
    state[usize::from(VK_MENU.0)] = DOWN;
    if shift {
        state[usize::from(VK_SHIFT.0)] = DOWN;
    }

    for &hkl in &layouts[..count] {
        let mut out = [0u16; 8];
        // SAFETY: plain lookups with a layout handle the OS just listed; `state` and `out` are live local buffers
        // whose lengths the bindings pass on, and KEEP_STATE leaves the shared keyboard state untouched.
        let n = unsafe {
            let scan = MapVirtualKeyExW(u32::from(vk), MAPVK_VK_TO_VSC, Some(hkl));
            ToUnicodeEx(u32::from(vk), scan, &state, &mut out, KEEP_STATE, Some(hkl))
        };
        let typed = match n {
            0 => continue,
            // Dead key: its mark is left in the first unit.
            n if n < 0 => &out[..1],
            n => &out[..(n as usize).min(out.len())],
        };
        // Layouts without AltGr answer Ctrl+letter with control codes; those type nothing.
        if char::decode_utf16(typed.iter().copied()).any(|c| c.map_or(true, |c| !c.is_control())) {
            return Some(String::from_utf16_lossy(typed));
        }
    }
    None
}

#[cfg(not(windows))]
pub fn ctrl_alt_types(_vk: u16, _shift: bool) -> Option<String> {
    None
}

/// The language of the layout the window in front types with ("TR", "EN"); None with one layout, or when
/// Windows would not say (console windows).
#[cfg(windows)]
pub fn front_language() -> Option<String> {
    use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME};
    let (_, layouts, front) = front_layout()?;
    if layouts.len() < 2 || front == 0 {
        return None;
    }
    // The low word of a layout handle is its language id, which is the locale id with the default sort.
    let mut name = [0u16; 9];
    // SAFETY: `name` is a live buffer and the slice tells the call its length.
    let n = unsafe { GetLocaleInfoW((front & 0xFFFF) as u32, LOCALE_SISO639LANGNAME, Some(&mut name)) };
    (n > 1).then(|| String::from_utf16_lossy(&name[..n as usize - 1]).to_uppercase())
}

/// Asks the window in front to switch to the next installed layout.
#[cfg(windows)]
pub fn next_layout() -> bool {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_INPUTLANGCHANGEREQUEST};
    let Some((hwnd, layouts, front)) = front_layout() else { return false };
    let Some(next) = next_of(&layouts, front) else { return false };
    // SAFETY: posting to a window handle we just got; a gone window only makes the call fail.
    unsafe { PostMessageW(Some(hwnd), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(next as isize)) }.is_ok()
}

/// (the window in front, every installed layout, that window's layout)
#[cfg(windows)]
fn front_layout() -> Option<(windows::Win32::Foundation::HWND, Vec<usize>, usize)> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut layouts = [Default::default(); 32];
    // SAFETY: plain queries; the slice is valid for writes of its full length, which the call is told.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let count = usize::try_from(GetKeyboardLayoutList(Some(&mut layouts))).unwrap_or(0).min(layouts.len());
        let front = GetKeyboardLayout(GetWindowThreadProcessId(hwnd, None));
        Some((hwnd, layouts[..count].iter().map(|l| l.0 as usize).collect(), front.0 as usize))
    }
}

/// The layout after `current`, wrapping; None when there is nothing to switch to.
fn next_of(layouts: &[usize], current: usize) -> Option<usize> {
    if layouts.len() < 2 {
        return None;
    }
    let at = layouts.iter().position(|&l| l == current).map_or(0, |i| i + 1);
    Some(layouts[at % layouts.len()])
}

#[cfg(not(windows))]
pub fn front_language() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn next_layout() -> bool {
    false
}

#[cfg(test)]
mod layout_tests {
    #[test]
    fn the_next_layout_wraps_and_needs_two() {
        let next = super::next_of;
        assert_eq!((next(&[1, 2, 3], 1), next(&[1, 2, 3], 3), next(&[1, 2], 9)), (Some(2), Some(1), Some(1)));
        assert_eq!((next(&[1], 1), next(&[], 0)), (None, None));
    }
}
