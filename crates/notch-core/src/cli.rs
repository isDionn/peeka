//! `peeka list-windows [--json]`: the command line, run by `main.rs` before Tauri starts. It reads, prints and exits;
//! nothing is sent anywhere and a running Peeka is not involved. A sensitive app's window title is left out, as the
//! plugin API does.

use serde::Serialize;

use crate::apps::{app_id, exe_name, is_app_window, RawWindow};
use crate::clip::secret::{sensitive_exe, sensitive_title};

pub const LIST_WINDOWS: &str = "list-windows";

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub hwnd: isize,
    /// null for a sensitive app (password manager, bank...).
    pub title: Option<String>,
    /// The program's file name; empty when Windows would not say.
    pub app: String,
    pub app_id: Option<String>,
    pub minimized: bool,
    pub monitor: Option<usize>,
}

/// The windows the strip would show, front to back.
pub fn rows(windows: &[RawWindow]) -> Vec<Row> {
    windows
        .iter()
        .filter(|w| is_app_window(w))
        .map(|w| Row {
            hwnd: w.hwnd,
            title: (!sensitive_exe(&w.exe_path) && !sensitive_title(&w.title)).then(|| w.title.clone()),
            app: exe_name(&w.exe_path),
            app_id: app_id(w.aumid.as_deref(), &w.exe_path),
            minimized: w.minimized,
            monitor: w.monitor,
        })
        .collect()
}

/// What the command prints; `Err` = how to call it.
pub fn list_windows(flags: &[String], windows: impl FnOnce() -> Vec<RawWindow>) -> Result<String, &'static str> {
    let json = match flags {
        [] => false,
        [f] if f == "--json" => true,
        _ => return Err("usage: peeka list-windows [--json]"),
    };
    let rows = rows(&windows());
    Ok(if json {
        serde_json::to_string(&rows).unwrap_or_else(|_| "[]".into())
    } else {
        // one line per window: a tab or a line break inside a title must not add columns or rows
        let line = |r: &Row| format!("{}\t{}", r.app, r.title.as_deref().unwrap_or("(hidden)").replace(char::is_control, " "));
        rows.iter().map(line).collect::<Vec<_>>().join("\n")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(title: &str, exe: &str) -> RawWindow {
        RawWindow { hwnd: 7, title: title.into(), exe_path: exe.into(), visible: true, ..RawWindow::default() }
    }

    #[test]
    fn prints_text_or_json_hides_sensitive_titles_and_refuses_other_flags() {
        let all = || vec![window("Notes\ttoday", r"C:\apps\notepad.exe"), window("My vault", r"C:\apps\KeePassXC.exe")];
        let text = list_windows(&[], all).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("\tNotes today") && text.contains("(hidden)") && !text.contains("My vault"), "{text}");
        let json: serde_json::Value = serde_json::from_str(&list_windows(&["--json".into()], all).unwrap()).unwrap();
        assert_eq!((json[0]["title"].as_str(), json[1]["title"].is_null()), (Some("Notes\ttoday"), true));
        assert!(list_windows(&["--all".into()], all).is_err());
    }
}
