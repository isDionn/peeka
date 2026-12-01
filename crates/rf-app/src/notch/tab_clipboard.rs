//! The Notch's Clipboard tab. Every rule is `notch_core::clip`'s (what is kept, what is a secret, expiry, pins); the Windows
//! listener is `notch_win::clipboard`; this file moves data and draws rows. A password row never holds its text, nothing of the
//! history is drawn while the privacy gate is closed, and no content is ever logged.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use futures::StreamExt;
use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use notch_core::clip::{ClipHistory, ItemView, PlainView};
use notch_core::mirror::CodeClear;
use notch_win::clipboard;
use notch_win::dpapi::Dpapi;

use crate::dock::look::Palette;
use crate::t;

/// How much of a text a row keeps (it is cut to the row's width anyway).
const ROW_CHARS: usize = 160;

struct Clips {
    history: ClipHistory,
    /// A copied secret waiting to leave the clipboard ("Clear copied secrets").
    clear: CodeClear,
    clear_ms: u64,
    /// The thumbnails, decoded once per item.
    thumbs: HashMap<String, Arc<RenderImage>>,
    locked: fn(&App) -> bool,
    deleted_ms: u64,
}

impl Global for Clips {}

impl Clips {
    fn arm_clear(&mut self, seq: u32) {
        if self.clear_ms > 0 {
            self.clear.arm_for(seq, unix_ms(), self.clear_ms);
        }
    }
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// A `data:image/png;base64,` thumbnail as the BGRA picture GPUI draws.
fn thumbnail(data_url: &str) -> Option<Arc<RenderImage>> {
    let b64 = data_url.split_once(',')?.1;
    let png = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let mut rgba = image::load_from_memory(&png).ok()?.to_rgba8();
    rf_win::sysstatus::media::rgba_to_bgra(&mut rgba);
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

/// Runs `f` on the history, brings the thumbnails in line with it and repaints.
fn change(cx: &mut App, f: impl FnOnce(&mut Clips)) {
    if cx.try_global::<Clips>().is_none() {
        return;
    }
    let gone = cx.update_global::<Clips, _>(|c, _| {
        f(c);
        let mut old = std::mem::take(&mut c.thumbs);
        for item in c.history.list(false) {
            let ItemView::Plain(PlainView { id, thumb: Some(url), .. }) = item else { continue };
            if let Some(img) = old.remove(&id).or_else(|| thumbnail(&url)) {
                c.thumbs.insert(id, img);
            }
        }
        old
    });
    for img in gone.into_values() {
        cx.drop_image(img, None);
    }
    cx.refresh_windows();
}

/// Loads the history and starts listening. `locked`: the Notch's lock, asked at every copy.
pub fn init(data: std::path::PathBuf, locked: fn(&App) -> bool, cx: &mut App) {
    let settings = notch_core::settings::load(&notch_core::settings::settings_path(&data));
    let history = ClipHistory::load(data, settings.clip_config(), unix_ms());
    cx.set_global(Clips { history, clear: Default::default(), clear_ms: u64::from(settings.clip_clear_secs) * 1000, thumbs: HashMap::new(), locked, deleted_ms: 0 });
    change(cx, |_| {});

    let (tx, mut copies) = futures::channel::mpsc::unbounded();
    if !clipboard::listen(move |copied| {
        // the counter is read first: a newer copy must not be the one cleared
        let secret = copied.is_secret().then(clipboard::sequence);
        let _ = tx.unbounded_send((copied, secret));
    }) {
        log::warn!("notch: cannot listen to the clipboard; the history will stay empty");
    }
    cx.spawn(async move |cx| {
        while let Some((copied, secret)) = copies.next().await {
            cx.update(|cx| {
                let locked = locked(cx);
                change(cx, |c| {
                    if let Some(seq) = secret {
                        c.arm_clear(seq);
                    }
                    c.history.capture(copied, locked, unix_ms(), &Dpapi);
                })
            });
        }
    })
    .detach();
    // password expiry, the 24 h limit, the copied secret's time
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            cx.update(|cx| {
                if cx.try_global::<Clips>().is_none() {
                    return;
                }
                let gone = cx.update_global::<Clips, _>(|c, _| {
                    if let Some(seq) = c.clear.due(unix_ms()) {
                        clipboard::clear_if(seq);
                    }
                    !c.history.tick(unix_ms()).is_empty()
                });
                if gone {
                    change(cx, |_| {});
                }
            });
        }
    })
    .detach();
}

/// The Notch is closing: a secret still waiting leaves the clipboard now.
pub fn clear_now(cx: &mut App) {
    if cx.try_global::<Clips>().is_some() {
        if let Some(seq) = cx.update_global::<Clips, _>(|c, _| c.clear.take()) {
            clipboard::clear_if(seq);
        }
    }
}

/// The item back onto the clipboard (a password too, without ever being shown; refused while locked).
fn copy(id: &str, cx: &mut App) {
    let Some(locked) = cx.try_global::<Clips>().map(|c| (c.locked)(cx)) else { return };
    change(cx, |c| {
        let secret = c.history.is_password(id);
        let Ok(payload) = c.history.payload(id, locked, &Dpapi) else { return };
        let Some(seq) = clipboard::write_seq(&payload) else {
            log::warn!("notch: the clipboard could not be written");
            return;
        };
        if secret {
            c.arm_clear(seq);
        }
        c.history.bump(id, unix_ms());
    });
}

/// A text as one row: runs of white space and line ends become one space, cut at `ROW_CHARS`.
fn one_line(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.extend(word.chars().take(ROW_CHARS));
        if out.chars().count() >= ROW_CHARS {
            break;
        }
    }
    out.chars().take(ROW_CHARS).collect()
}

/// How long ago, in the largest unit that fits.
fn age(created_ms: u64, now_ms: u64) -> String {
    match now_ms.saturating_sub(created_ms) / 60_000 {
        0 => t!("şimdi").to_string(),
        m @ 1..=59 => format!("{m} {}", t!("dk")),
        m @ 60..=1439 => format!("{} {}", m / 60, t!("saat")),
        m => format!("{} {}", m / 1440, t!("gün")),
    }
}

/// The list shifts after a delete: a double click must not land on the next row's delete (the old Peeka's guard).
fn delete_ok(last_ms: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(last_ms) >= 500
}

fn action(id: SharedString, icon: L, color: Hsla, pal: Palette, on: impl Fn(&mut App) + 'static) -> Stateful<Div> {
    let hover = pal.hover_fill().hsla();
    div()
        .id(id)
        .size(px(26.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(Icon::new(icon).size(px(13.)).text_color(color))
        .on_click(move |_, _, cx| {
            // (the row under the button copies: this click is the button's alone)
            cx.stop_propagation();
            on(cx)
        })
}

fn row(item: ItemView, thumbs: &HashMap<String, Arc<RenderImage>>, accent: Hsla, pal: Palette) -> Stateful<Div> {
    let secondary = pal.text_secondary().hsla();
    let now = unix_ms();
    // (id, pinned: None = cannot be pinned, picture or icon, first line, second line)
    let (id, pinned, lead, title, sub) = match item {
        ItemView::Password(p) => {
            let left = p.expires_at.saturating_sub(now).div_ceil(60_000);
            let lead = Icon::new(L::Lock).size(px(14.)).text_color(secondary).into_any_element();
            let sub = [p.source.unwrap_or_default(), format!("{left} {}", t!("dk sonra silinir"))];
            (p.id, None, lead, "••••••••".to_string(), sub)
        }
        ItemView::Plain(p) => {
            let lead = match thumbs.get(&p.id) {
                Some(i) => img(i.clone()).size(px(34.)).object_fit(ObjectFit::Cover).rounded(px(6.)).into_any_element(),
                None => Icon::new(match p.kind {
                    "image" => L::Image,
                    "file" => L::File,
                    _ => L::Type,
                })
                .size(px(14.))
                .text_color(secondary)
                .into_any_element(),
            };
            let title = match p.kind {
                // (an image has no text: its size)
                "image" => format!("{} {}", t!("Görsel"), p.sub.unwrap_or_default()),
                _ => one_line(p.text.as_deref().unwrap_or_default()),
            };
            let sub = [p.source.unwrap_or_default(), age(p.created_at, now)];
            (p.id, Some(p.pinned), lead, title, sub)
        }
    };
    let sub = sub.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    let hover = pal.hover_fill().hsla();
    let (copy_id, pin_id, delete_id) = (id.clone(), id.clone(), id.clone());
    h_flex()
        .id(SharedString::from(format!("notch-clip-{id}")))
        .h(px(44.))
        .px(px(8.))
        .gap(px(8.))
        .items_center()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .on_click(move |_, _, cx| copy(&copy_id, cx))
        .child(div().size(px(34.)).flex_none().flex().items_center().justify_center().child(lead))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(title))
                .child(div().truncate().text_size(px(11.)).text_color(secondary).child(sub)),
        )
        .when_some(pinned, |d, on| {
            d.child(action(format!("pin-{id}").into(), L::Pin, if on { accent } else { secondary }, pal, move |cx| {
                change(cx, |c| {
                    let _ = c.history.pin(&pin_id, !on);
                })
            }))
        })
        .child(action(format!("del-{id}").into(), L::Trash, secondary, pal, move |cx| {
            change(cx, |c| {
                let now = unix_ms();
                if delete_ok(c.deleted_ms, now) {
                    c.deleted_ms = now;
                    let _ = c.history.delete(&delete_id);
                }
            })
        }))
}

/// The tab.
pub fn tab(cx: &App, private: bool, accent: Hsla, pal: Palette) -> Div {
    let Some(c) = cx.try_global::<Clips>() else { return div() };
    let note = |text: &'static str| v_flex().h(px(200.)).items_center().justify_center().text_color(pal.text_secondary().hsla()).child(text);
    if private {
        return note(t!("Gizlilik açıkken içerik gösterilmez."));
    }
    let items = c.history.list(false);
    if items.is_empty() {
        return note(if c.history.config().history { t!("Pano geçmişi boş. Kopyaladıkların burada görünür.") } else { t!("Pano geçmişi kapalı.") });
    }
    v_flex().p(px(4.)).rounded(px(12.)).bg(pal.field_fill().hsla()).children(items.into_iter().map(|i| row(i, &c.thumbs, accent, pal)))
}

#[cfg(test)]
mod tests {
    // (not `super::*`: gpui's own `test` attribute would come with it)
    use super::{ROW_CHARS, age, delete_ok, one_line, thumbnail};

    #[test]
    fn a_second_delete_right_after_one_is_ignored() {
        assert!(delete_ok(0, 1_000));
        assert!(!delete_ok(1_000, 1_499));
        assert!(delete_ok(1_000, 1_500));
    }

    #[test]
    fn a_row_is_one_short_line() {
        assert_eq!(one_line("  a\r\n\tb   c "), "a b c");
        assert_eq!(one_line(&"ş".repeat(500)).chars().count(), ROW_CHARS);
        assert_eq!(one_line(&"ab ".repeat(500)).chars().count(), ROW_CHARS);
    }

    #[test]
    fn the_age_takes_the_largest_unit() {
        let unit = |ms| age(0, ms).split(' ').next().unwrap().to_string();
        assert_eq!([unit(5 * 60_000), unit(3 * 3_600_000), unit(50 * 3_600_000)], ["5", "3", "2"]);
        assert_eq!(age(10, 0), age(0, 59_999), "under a minute (or a clock set back) is now");
    }

    #[test]
    fn a_thumbnail_is_read_from_its_data_url_with_red_and_blue_swapped() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let img = thumbnail(&notch_core::clip::data_url(&png)).expect("decodes");
        assert_eq!(&img.as_bytes(0).unwrap()[..4], &[0, 0, 255, 255]);
        assert!(thumbnail("no comma").is_none());
    }
}
