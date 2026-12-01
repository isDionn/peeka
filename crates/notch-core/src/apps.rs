//! "Would the Windows taskbar show a button for this window?" — the filter behind "Open terminal" (`session_window`):
//! visible, titled, not a tool / no-activate window, not cloaked, not removed with `ITaskbarList::DeleteTab`, not owned
//! (unless `WS_EX_APPWINDOW`), not the shell's own furniture. Idea from YASB (MIT): `ITaskList_Deleted`.

pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const SHELL_CLASSES: [&str; 4] = ["progman", "workerw", "shell_traywnd", "shell_secondarytraywnd"];

/// What the enumerator saw of one top-level window, before the filter.
#[derive(Clone, Debug, Default)]
pub struct RawWindow {
    pub hwnd: isize,
    pub title: String,
    pub class: String,
    pub ex_style: u32,
    pub visible: bool,
    pub cloaked: bool,
    /// The window carries the `ITaskList_Deleted` property (`ITaskbarList::DeleteTab`): its app asked for no button.
    pub deleted: bool,
    pub owned: bool,
}

/// Notch's own window (its process, or another `peeka.exe`: the guard, a second start)? Never listed as an app: the
/// strip is not a program on the strip. `own_exe` empty = unknown, then only the pid decides.
pub fn is_own(pid: u32, exe_path: &str, own_pid: u32, own_exe: &str) -> bool {
    pid == own_pid || (!own_exe.is_empty() && exe_path.eq_ignore_ascii_case(own_exe))
}

/// Would the Windows taskbar show a button for this window?
pub fn is_app_window(w: &RawWindow) -> bool {
    w.visible
        && !w.deleted
        && !w.title.trim().is_empty()
        && !SHELL_CLASSES.contains(&w.class.to_ascii_lowercase().as_str())
        && w.ex_style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) == 0
        && !w.cloaked
        && (!w.owned || w.ex_style & WS_EX_APPWINDOW != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(hwnd: isize) -> RawWindow {
        RawWindow {
            hwnd,
            title: format!("w{hwnd}"),
            class: "Chrome_WidgetWin_1".into(),
            visible: true,
            ..Default::default()
        }
    }

    #[test]
    fn notchs_own_processes_are_not_apps() {
        let own = "C:/Peeka/peeka.exe";
        assert!(is_own(7, "", 7, own), "same process, exe unreadable");
        assert!(is_own(8, "c:/peeka/PEEKA.exe", 7, own), "the guard / a second start: same exe, other pid");
        assert!(!is_own(9, "C:/a.exe", 7, own));
        assert!(!is_own(9, "", 7, own), "an unreadable process is not Notch");
        assert!(!is_own(9, "", 7, ""), "unknown own exe: only the pid counts");
    }

    #[test]
    fn the_filter_is_the_taskbar_rule() {
        let ok = win(1);
        assert!(is_app_window(&ok));
        assert!(!is_app_window(&RawWindow { visible: false, ..ok.clone() }), "hidden to the tray");
        assert!(!is_app_window(&RawWindow { deleted: true, ..ok.clone() }), "ITaskList_Deleted");
        assert!(!is_app_window(&RawWindow { title: "  ".into(), ..ok.clone() }));
        assert!(!is_app_window(&RawWindow { class: "Shell_TrayWnd".into(), ..ok.clone() }));
        assert!(!is_app_window(&RawWindow { ex_style: WS_EX_TOOLWINDOW, ..ok.clone() }));
        assert!(!is_app_window(&RawWindow { ex_style: WS_EX_NOACTIVATE, ..ok.clone() }));
        assert!(!is_app_window(&RawWindow { cloaked: true, ..ok.clone() }), "another virtual desktop / a hidden UWP");
        assert!(!is_app_window(&RawWindow { owned: true, ..ok.clone() }), "a dialog");
        assert!(is_app_window(&RawWindow { owned: true, ex_style: WS_EX_APPWINDOW, ..ok }), "forced onto the bar");
    }
}
