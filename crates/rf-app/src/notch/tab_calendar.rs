//! The "Calendar & Notes" tab: today's and upcoming events of an imported `.ics` file, and quick notes / to-dos
//! (`notch_core::calendar`, `notch_core::notes`). Nothing here logs an event's or a note's text.

use std::path::{Path, PathBuf};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use notch_core::calendar::{self, Event};
use notch_core::notes::{self, QuickNote};

use super::view::{card, section};
use crate::dock::look::{Palette, Tint};
use crate::t;

const UPCOMING: usize = 5;

/// What every monitor's copy of the tab shows.
#[derive(Default)]
struct Data {
    events: Vec<Event>,
    /// None: the file could not be read, so it is never written over.
    notes: Option<Vec<QuickNote>>,
    message: Option<String>,
}

impl Global for Data {}

fn load(cx: &mut App) {
    let dir = notch_core::data_dir();
    let data = Data {
        events: dir.as_deref().and_then(|d| calendar::load(d).ok()).unwrap_or_default(),
        notes: dir.as_deref().and_then(|d| notes::load(d).ok()),
        message: None,
    };
    cx.set_global(data);
}

/// Today's events, and the next ones after today (soonest first).
fn agenda<'a>(events: &'a [Event], today: &str) -> (Vec<&'a Event>, Vec<&'a Event>) {
    let mut later: Vec<&Event> = events.iter().filter(|e| e.day.as_str() > today).collect();
    later.sort_by(|a, b| (&a.day, &a.time).cmp(&(&b.day, &b.time)));
    later.truncate(UPCOMING);
    (calendar::events_on(events, today), later)
}

/// Minutes from `now` to `at` (both "HH:MM"); None once it has passed.
fn minutes_until(at: &str, now: &str) -> Option<u32> {
    let minutes = |s: &str| s.split_once(':').and_then(|(h, m)| Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?));
    minutes(at)?.checked_sub(minutes(now)?)
}

/// `2026-12-03` as `03.12`.
fn short_day(day: &str) -> String {
    match (day.get(8..10), day.get(5..7)) {
        (Some(d), Some(m)) => format!("{d}.{m}"),
        _ => day.to_string(),
    }
}

/// New text for note `id`, under the same limits as a new note.
fn set_text(list: &mut [QuickNote], id: u64, text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 280 {
        return false;
    }
    list.iter_mut().find(|n| n.id == id).map(|n| n.text = text.into()).is_some()
}

/// Applies a change to the notes as they are on disk now and saves them. False when the change was refused or not saved.
fn change_in(dir: &Path, f: impl FnOnce(&mut Vec<QuickNote>) -> bool) -> Option<Vec<QuickNote>> {
    let mut list = notes::load(dir).ok()?;
    (f(&mut list) && notes::save(dir, &list).is_ok()).then_some(list)
}

fn change(cx: &mut App, f: impl FnOnce(&mut Vec<QuickNote>) -> bool) -> bool {
    let saved = notch_core::data_dir().and_then(|d| change_in(&d, f));
    let ok = saved.is_some();
    let data = cx.default_global::<Data>();
    match saved {
        Some(list) => (data.notes, data.message) = (Some(list), None),
        None => data.message = Some(t!("Not kaydedilemedi (en çok 280 karakter, 50 not).").to_string()),
    }
    cx.refresh_windows();
    ok
}

/// Reads the chosen file and replaces the stored calendar with it; a file with no event leaves the calendar alone.
fn import(dir: &Path, file: &Path) -> std::io::Result<calendar::Import> {
    let read = calendar::import_file(file)?;
    if !read.events.is_empty() {
        std::fs::create_dir_all(dir)?;
        calendar::save(dir, &read.events)?;
    }
    Ok(read)
}

fn pick_ics(cx: &mut App) {
    let (send, receive) = futures::channel::oneshot::channel::<Option<PathBuf>>();
    let (title, files) = (t!("Takvim dosyası seçin"), t!("Takvim dosyaları"));
    rf_win::sta::run(move |owner| {
        let _ = send.send(rf_win::dialogs::pick(owner, title, rf_win::dialogs::Pick::File { filters: &[(files, "*.ics")] }));
    });
    cx.spawn(async move |cx| {
        let (Ok(Some(file)), Some(dir)) = (receive.await, notch_core::data_dir()) else { return };
        let read = cx.background_executor().spawn(async move { import(&dir, &file) }).await;
        cx.update(|cx| {
            let data = cx.default_global::<Data>();
            data.message = Some(match read {
                Ok(r) if r.events.is_empty() => t!("Dosyada etkinlik bulunamadı.").to_string(),
                Ok(r) => {
                    let mut said = t!("{n} etkinlik içe aktarıldı.").replace("{n}", &r.events.len().to_string());
                    if r.repeating > 0 {
                        said = format!("{said} {}", t!("{n} yinelenen etkinliğin yalnız ilk tarihi gösterilir.").replace("{n}", &r.repeating.to_string()));
                    }
                    data.events = r.events;
                    said
                }
                Err(e) => {
                    log::warn!("notch: calendar import failed: {:?}", e.kind());
                    t!("Takvim dosyası okunamadı.").to_string()
                }
            });
            cx.refresh_windows();
        });
    })
    .detach();
}

/// A small button of a tab.
pub(super) fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, pal: Palette, on: impl Fn(&mut Window, &mut App) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(6.))
        .bg(pal.field_fill().hsla())
        .text_size(px(12.))
        .cursor_pointer()
        .hover(move |d| d.bg(pal.pressed_fill().hsla()))
        .child(label.into())
        .on_click(move |_, window, cx| on(window, cx))
}

/// This window's text box and the note it is changing.
struct Form {
    input: Entity<InputState>,
    editing: Option<u64>,
    /// (the window that had the keyboard before the box asked for it, this Notch window); zeros: never asked.
    keys: (isize, isize),
    _sub: Subscription,
}

/// The window to give the keyboard back to when the tab is left: only while the Notch is still in front, so a window the owner
/// has since moved to is not taken from them.
fn hand_back((before, notch): (isize, isize), front: isize) -> Option<isize> {
    (before != 0 && before != notch && front == notch).then_some(before)
}

impl Drop for Form {
    fn drop(&mut self) {
        if let Some(before) = hand_back(self.keys, rf_win::window::foreground()) {
            rf_win::window::hand_foreground(before);
        }
    }
}

impl Form {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        load(cx);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Yeni not ya da yapılacak…")));
        let sub = cx.subscribe_in(&input, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.submit(window, cx);
            }
        });
        Form { input, editing: None, keys: (0, 0), _sub: sub }
    }

    /// The island never takes the keyboard by itself (`WS_EX_NOACTIVATE`): a press on the text box asks for it.
    fn take_keyboard(&mut self, window: &mut Window) {
        let (notch, front) = (crate::look::window::hwnd_of(window), rf_win::window::foreground());
        if front != notch {
            self.keys = (front, notch);
        }
        rf_win::window::bring_to_front_quietly(notch);
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        let editing = self.editing;
        let saved = change(cx, |list| match editing {
            Some(id) => set_text(list, id, &text),
            None => notes::add(list, &text),
        });
        // (refused: the text stays to be shortened)
        if saved {
            self.set("", None, window, cx);
        }
    }

    fn set(&mut self, text: &str, editing: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = editing;
        let text = text.to_string();
        self.input.update(cx, |i, cx| i.set_value(text, window, cx));
        cx.notify();
    }
}

#[derive(IntoElement)]
pub(super) struct CalendarTab {
    pub pal: Palette,
    pub accent: u32,
    pub private: bool,
}

impl RenderOnce for CalendarTab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let CalendarTab { pal, accent, private } = self;
        let secondary = pal.text_secondary().hsla();
        // made (and the files read) when the tab opens, dropped when it is left
        let form = window.use_keyed_state("notch-calendar", cx, Form::new);
        let body = v_flex().gap(px(10.)).pb(px(8.));
        if private {
            return body.child(card(pal).child(div().text_color(secondary).child(t!("Kilitliyken ve sunum sırasında gizlenir."))));
        }
        let now = chrono::Local::now();
        let (today, time) = (now.format("%Y-%m-%d").to_string(), now.format("%H:%M").to_string());
        let data = cx.default_global::<Data>();
        let (on_today, later) = agenda(&data.events, &today);
        // the next event of today that has not started
        let next = on_today.iter().position(|e| e.time.as_deref().is_some_and(|t| minutes_until(t, &time).is_some()));
        let row = |e: &Event, when: Option<String>, soon: Option<u32>| {
            let sub = [when, e.location.clone().filter(|l| !l.is_empty())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            h_flex()
                .gap(px(8.))
                .items_center()
                .px(px(8.))
                .py(px(4.))
                .rounded(px(8.))
                .when(soon.is_some(), |d| d.bg(pal.field_fill().hsla()).border_l_2().border_color(Tint { rgb: accent, alpha: 1.0 }.hsla()))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(e.title.clone()))
                        .when(!sub.is_empty(), |d| d.child(div().truncate().text_size(px(12.)).text_color(secondary).child(sub))),
                )
                .when_some(soon.filter(|m| *m < 600), |d, m| d.child(div().text_size(px(12.)).text_color(Tint { rgb: accent, alpha: 1.0 }.hsla()).child(t!("{n} dk").replace("{n}", &m.to_string()))))
        };
        let mut events = card(pal).child(
            h_flex()
                .gap(px(8.))
                .items_center()
                .child(div().flex_1().child(format!("{} · {}", t!("Bugün"), now.format("%d.%m.%Y"))))
                .child(chip("notch-ics", t!("ICS içe aktar"), pal, |_, cx| pick_ics(cx))),
        );
        if on_today.is_empty() {
            events = events.child(div().text_color(secondary).child(t!("Bugün etkinlik yok.")));
        }
        events = events.children(on_today.iter().enumerate().map(|(i, e)| {
            let soon = (next == Some(i)).then(|| e.time.as_deref().and_then(|t| minutes_until(t, &time))).flatten();
            row(e, e.time.clone(), soon)
        }));
        if !later.is_empty() {
            events = events.child(section(t!("Yaklaşan"), pal)).children(later.iter().map(|e| {
                let when = match &e.time {
                    Some(t) => format!("{} {t}", short_day(&e.day)),
                    None => short_day(&e.day),
                };
                row(e, Some(when), None)
            }));
        }

        let editing = form.read(cx).editing;
        let input = form.read(cx).input.clone();
        let data = cx.default_global::<Data>();
        let mut list = card(pal).child(div().child(t!("Hızlı Notlar")));
        match &data.notes {
            None => list = list.child(div().text_color(secondary).child(t!("Notlar okunamadı; dosyaya dokunulmadı."))),
            Some(all) => {
                list = list.children(all.iter().map(|n| {
                    let (id, done, text) = (n.id, n.done, n.text.clone());
                    let (form_edit, form_delete, current) = (form.clone(), form.clone(), text.clone());
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(8.))
                        .bg(pal.field_fill().hsla())
                        .child(
                            div()
                                .id(("notch-tick", id))
                                .size(px(16.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(pal.separator().hsla())
                                .text_size(px(11.))
                                .cursor_pointer()
                                .when(done, |d| d.bg(Tint { rgb: accent, alpha: 1.0 }.hsla()).text_color(black()).child("✓"))
                                .on_click(move |_, _, cx| {
                                    change(cx, |l| l.iter_mut().find(|n| n.id == id).map(|n| n.done = !done).is_some());
                                }),
                        )
                        .child(div().flex_1().min_w_0().when(done, |d| d.line_through().text_color(secondary)).child(text))
                        .child(chip(("notch-edit", id), t!("Düzenle"), pal, move |window, cx| {
                            form_edit.update(cx, |f, cx| {
                                f.take_keyboard(window);
                                f.set(&current, Some(id), window, cx);
                                f.input.update(cx, |i, cx| i.focus(window, cx));
                            });
                        }))
                        .child(chip(("notch-delete", id), t!("Sil"), pal, move |window, cx| {
                            change(cx, |l| {
                                l.retain(|n| n.id != id);
                                true
                            });
                            form_delete.update(cx, |f, cx| {
                                if f.editing == Some(id) {
                                    f.set("", None, window, cx);
                                }
                            });
                        }))
                }));
                let (form_key, form_save, form_click) = (form.clone(), form.clone(), form.clone());
                list = list.child(
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .rounded(px(8.))
                                .border_1()
                                .border_color(pal.separator().hsla())
                                .capture_any_mouse_down(move |_, window, cx| form_click.update(cx, |f, _| f.take_keyboard(window)))
                                // Enter and Esc typed here must not reach the Notch, where they answer an approval
                                .on_key_down(move |ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                                    "enter" => cx.stop_propagation(),
                                    "escape" => {
                                        cx.stop_propagation();
                                        form_key.update(cx, |f, cx| f.set("", None, window, cx));
                                    }
                                    _ => {}
                                })
                                .child(crate::text_menu::input(&input).appearance(false)),
                        )
                        .child(chip("notch-note-save", if editing.is_some() { t!("Kaydet") } else { t!("Ekle") }, pal, move |window, cx| {
                            form_save.update(cx, |f, cx| f.submit(window, cx));
                        })),
                );
            }
        }
        let message = cx.default_global::<Data>().message.clone();
        // (rebuilt from the global: `events` borrowed it above)
        body.child(events).child(list).when_some(message, |d, m| d.child(div().text_size(px(12.)).text_color(secondary).child(m)))
    }
}

#[cfg(test)]
mod tests {
    // (named: `super::*` would bring gpui's own `#[test]`)
    use super::{Event, agenda, calendar, change_in, hand_back, import, minutes_until, notes, set_text, short_day};

    fn event(day: &str, time: Option<&str>) -> Event {
        Event { title: "x".into(), location: None, day: day.into(), last: day.into(), time: time.map(Into::into) }
    }

    #[test]
    fn today_and_upcoming_are_split_and_sorted() {
        let list = [event("2026-12-09", None), event("2026-11-30", None), event("2026-12-01", Some("15:00")), event("2026-12-02", Some("09:00"))];
        let (today, later) = agenda(&list, "2026-12-01");
        assert_eq!(today, [&list[2]]);
        assert_eq!(later, [&list[3], &list[0]]);
        assert_eq!(minutes_until("15:00", "14:05"), Some(55));
        assert_eq!(minutes_until("09:00", "14:05"), None);
        assert_eq!(short_day("2026-12-03"), "03.12");
    }

    #[test]
    fn the_keyboard_goes_back_only_while_the_notch_still_has_it() {
        assert_eq!(hand_back((7, 9), 9), Some(7));
        assert_eq!(hand_back((7, 9), 3), None, "the owner moved on");
        assert_eq!(hand_back((0, 0), 0), None, "never asked");
    }

    #[test]
    fn notes_are_changed_on_disk_under_the_limits() {
        let dir = std::env::temp_dir().join(format!("peeka-tab-notes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let list = change_in(&dir, |l| notes::add(l, "a")).unwrap();
        let id = list[0].id;
        assert!(change_in(&dir, |l| set_text(l, id, "   ")).is_none());
        assert!(change_in(&dir, |l| set_text(l, id, &"y".repeat(281))).is_none());
        assert_eq!(change_in(&dir, |l| set_text(l, id, " b ")).unwrap()[0].text, "b");
        // a broken file is never written over
        std::fs::write(notes::path(&dir), "{").unwrap();
        let broken = change_in(&dir, |l| notes::add(l, "c"));
        let kept = std::fs::read_to_string(notes::path(&dir)).unwrap();
        // a calendar file with no event leaves the calendar alone
        let ics = dir.join("empty.ics");
        std::fs::write(&ics, "BEGIN:VCALENDAR").unwrap();
        calendar::save(&dir, &[event("2026-12-01", None)]).unwrap();
        assert!(import(&dir, &ics).unwrap().events.is_empty());
        assert_eq!(calendar::load(&dir).unwrap().len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(broken.is_none() && kept == "{");
    }
}
