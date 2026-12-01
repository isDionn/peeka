//! The "Commands" tab: the owner's saved commands (`commands.txt`), run one at a time, the output below, as the old
//! Peeka's Commands card did. Only names are shown; a command line and its output are never logged.

use std::path::Path;
use std::time::Duration;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use notch_core::{commandbook, runner};

use super::tab_calendar::chip;
use super::view::card;
use crate::dock::look::Palette;
use crate::t;

#[derive(Default)]
struct Commands {
    book: Vec<(String, String)>,
    /// The row now running: one at a time, they share the output file.
    busy: Option<usize>,
    /// (name, ended well, output)
    result: Option<(String, bool, String)>,
    message: Option<&'static str>,
}

impl Global for Commands {}

fn read_book() -> Vec<(String, String)> {
    notch_core::data_dir().and_then(|d| std::fs::read_to_string(d.join(commandbook::FILE)).ok()).map(|t| commandbook::parse(&t)).unwrap_or_default()
}

fn reload(cx: &mut App) {
    let book = read_book();
    cx.default_global::<Commands>().book = book;
    cx.refresh_windows();
}

/// The line to run for a click on row `index` named `name`: none while private (locked, presenting) or another command runs, or
/// when the file's row no longer carries the name that was shown.
fn admit(private: bool, busy: bool, book: &[(String, String)], index: usize, name: &str) -> Option<String> {
    if private || busy {
        return None;
    }
    book.get(index).filter(|c| c.0 == name).map(|c| c.1.clone())
}

fn run(private: bool, index: usize, name: String, cx: &mut App) {
    let busy = cx.default_global::<Commands>().busy.is_some();
    if private || busy {
        return;
    }
    let line = admit(private, busy, &read_book(), index, &name);
    let dirs = notch_core::data_dir().zip(std::env::var_os("USERPROFILE"));
    let state = cx.default_global::<Commands>();
    (state.result, state.message) = (None, None);
    let (Some(line), Some((data, home))) = (line, dirs) else {
        state.message = Some(t!("Çalıştırılamadı. Liste değişmiş olabilir."));
        reload(cx);
        return;
    };
    state.busy = Some(index);
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        let ran = cx
            .background_executor()
            .spawn(async move { runner::run(&line, Path::new(&home), &data.join("command-output.txt"), Duration::from_secs(30)) })
            .await;
        cx.update(|cx| {
            let state = cx.default_global::<Commands>();
            state.busy = None;
            match ran {
                Ok(r) => state.result = Some((name, r.ok, r.output)),
                Err(e) => {
                    log::warn!("notch: a command could not be run: {:?}", e.kind());
                    state.message = Some(t!("Çalıştırılamadı. Liste değişmiş olabilir."));
                }
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

/// "Edit list": the file (written with an example the first time) in Notepad.
fn edit_list(cx: &mut App) {
    let open = || -> Option<()> {
        let dir = notch_core::data_dir()?;
        let path = dir.join(commandbook::FILE);
        if !path.exists() {
            std::fs::create_dir_all(&dir).ok()?;
            std::fs::write(&path, commandbook::TEMPLATE).ok()?;
        }
        let notepad = Path::new(&std::env::var_os("SystemRoot")?).join("System32").join("notepad.exe");
        std::process::Command::new(notepad).arg(path).spawn().ok().map(|_| ())
    };
    let failed = open().is_none();
    cx.default_global::<Commands>().message = failed.then(|| t!("Liste açılamadı."));
    reload(cx);
}

#[derive(IntoElement)]
pub(super) struct CommandsTab {
    pub pal: Palette,
    pub private: bool,
}

impl RenderOnce for CommandsTab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let CommandsTab { pal, private } = self;
        let secondary = pal.text_secondary().hsla();
        // the file is read when the tab opens (and on Reload), not at every frame
        window.use_keyed_state("notch-commands", cx, |_, cx| reload(cx));
        let body = v_flex().gap(px(10.)).pb(px(8.));
        if private {
            return body.child(card(pal).child(div().text_color(secondary).child(t!("Kilitliyken ve sunum sırasında gizlenir."))));
        }
        let state = cx.default_global::<Commands>();
        let busy = state.busy;
        let mut list = card(pal);
        if state.book.is_empty() {
            list = list.child(div().text_color(secondary).child(t!("Kayıtlı komut yok. \"Listeyi düzenle\" bir metin dosyası açar: her satıra bir \"Ad = komut\".")));
        }
        list = list.children(state.book.iter().enumerate().map(|(i, (name, _))| {
            let name = name.clone();
            let label = if busy == Some(i) { t!("Çalışıyor…") } else { t!("Çalıştır") };
            let shown = name.clone();
            h_flex()
                .h(px(30.))
                .gap(px(8.))
                .items_center()
                .child(div().flex_1().truncate().child(shown))
                .child(chip(("notch-run", i), label, pal, move |_, cx| run(private, i, name.clone(), cx)).when(busy.is_some() && busy != Some(i), |d| d.opacity(0.4)))
        }));
        let result = state.result.as_ref().map(|(name, ok, output)| {
            let output = match output.trim() {
                "" => t!("(çıktı yok)").to_string(),
                o => o.to_string(),
            };
            card(pal)
                .child(div().text_size(px(12.)).text_color(secondary).child(format!("{name}: {}", if *ok { t!("tamamlandı") } else { t!("başarısız") })))
                .child(div().id("notch-output").max_h(px(180.)).overflow_y_scroll().font_family("Cascadia Mono").text_size(px(12.)).child(output))
        });
        let message = state.message;
        body.child(list)
            .children(result)
            .when_some(message, |d, m| d.child(div().text_size(px(12.)).text_color(secondary).child(m)))
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(chip("notch-command-edit", t!("Listeyi düzenle"), pal, |_, cx| edit_list(cx)))
                    .child(chip("notch-command-reload", t!("Yeniden yükle"), pal, |_, cx| {
                        cx.default_global::<Commands>().message = None;
                        reload(cx);
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::admit;

    #[test]
    fn only_the_shown_row_runs_and_never_while_private() {
        let book = [("Ping".to_string(), "ping -n 1 127.0.0.1".to_string())];
        assert_eq!(admit(false, false, &book, 0, "Ping").as_deref(), Some("ping -n 1 127.0.0.1"));
        assert_eq!(admit(true, false, &book, 0, "Ping"), None, "locked or presenting");
        assert_eq!(admit(false, true, &book, 0, "Ping"), None, "one at a time");
        assert_eq!(admit(false, false, &book, 0, "Other"), None, "the list changed");
        assert_eq!(admit(false, false, &book, 1, "Ping"), None);
    }
}
