//! The Notch's Music tab and its collapsed "music" pill: what Windows says is playing (`rf_win::sysstatus::media`) and the
//! master volume (`sysstatus::audio`). Album and seek are not told by that source, so they are not shown. Titles and covers are
//! the owner's things: nothing of them is drawn while the privacy gate is closed, and nothing is logged.

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::*;
use rf_win::sysstatus::audio::{self, AudioSnapshot};
use rf_win::sysstatus::media::{self, Artwork, Media, MediaSession, MediaSnapshot, Transport};

use crate::dock::look::Palette;
use crate::t;

/// The volume track's steps (a click sets the volume to that step).
// shortcut: a stepped track, no dragging; take the control centre's slider if 5 % steps are too coarse.
const STEPS: u32 = 20;

struct Music {
    media: Media,
    _audio: rf_win::sysstatus::Subscription,
    now: MediaSnapshot,
    volume: AudioSnapshot,
    art: Option<(u64, Arc<RenderImage>)>,
    /// The collapsed pill shows the track.
    pill: bool,
}

impl Global for Music {}

enum Ev {
    Media(MediaSnapshot),
    Audio(AudioSnapshot),
}

/// The pill shows a track that plays, and keeps showing it when paused (so it can be resumed there) while its session lives.
fn pill_after(shown: bool, session: bool, playing: bool) -> bool {
    session && (playing || shown)
}

fn art_image(a: &Artwork) -> Option<Arc<RenderImage>> {
    let buf = image::RgbaImage::from_raw(a.size, a.size, a.bgra.clone())?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buf)])))
}

fn change(cx: &mut App, f: impl FnOnce(&mut Music)) {
    if cx.try_global::<Music>().is_some() {
        cx.update_global::<Music, _>(|m, _| f(m));
        cx.refresh_windows();
    }
}

/// Follows the media session and the volume for the life of the process. `open`: the Music tab is on the screen.
pub fn init(open: fn(&App) -> bool, cx: &mut App) {
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<Ev>();
    let t = tx.clone();
    let media = media::subscribe(move |s| {
        let _ = t.unbounded_send(Ev::Media(s.clone()));
    });
    let _audio = audio::subscribe(move |s| {
        let _ = tx.unbounded_send(Ev::Audio(s.clone()));
    });
    cx.set_global(Music { media, _audio, now: Default::default(), volume: Default::default(), art: None, pill: false });
    cx.spawn(async move |cx| {
        while let Some(ev) = rx.next().await {
            cx.update(|cx| {
                let mut old = None;
                change(cx, |m| match ev {
                    Ev::Audio(a) => m.volume = a,
                    Ev::Media(s) => {
                        let art = s.session.as_ref().and_then(|s| s.artwork.as_deref());
                        if art.map(|a| a.id) != m.art.as_ref().map(|a| a.0) {
                            old = m.art.take();
                            m.art = art.and_then(|a| Some((a.id, art_image(a)?)));
                        }
                        let session = s.session.as_ref();
                        m.pill = pill_after(m.pill, session.is_some(), session.is_some_and(|s| s.playing));
                        m.now = s;
                    }
                });
                if let Some((_, img)) = old {
                    cx.drop_image(img, None);
                }
            });
        }
    })
    .detach();
    // the position moves on while it plays: one look a second, only while the tab shows it
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            cx.update(|cx| {
                let moving = cx.try_global::<Music>().is_some_and(|m| m.now.timeline.is_some() && m.now.session.as_ref().is_some_and(|s| s.playing));
                if moving && open(cx) {
                    cx.refresh_windows();
                }
            });
        }
    })
    .detach();
}

/// Whether the collapsed Notch shows the music pill.
pub fn has_pill(cx: &App) -> bool {
    cx.try_global::<Music>().is_some_and(|m| m.pill)
}

fn cover(art: Option<&Arc<RenderImage>>, side: f32, radius: f32, pal: Palette) -> AnyElement {
    match art {
        Some(i) => img(i.clone()).size(px(side)).flex_none().rounded(px(radius)).into_any_element(),
        None => div()
            .size(px(side))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius))
            .bg(pal.field_fill().hsla())
            .child(Icon::new(L::Music).size(px(side * 0.45)).text_color(pal.text_secondary().hsla()))
            .into_any_element(),
    }
}

fn button(id: &'static str, icon: L, on: bool, to: Transport, fill: Option<(Hsla, Hsla)>, pal: Palette) -> Stateful<Div> {
    let (hover, secondary) = (pal.hover_fill().hsla(), pal.text_secondary().hsla());
    let color = match fill {
        Some((_, c)) => c,
        None if on => pal.text().hsla(),
        None => secondary.opacity(0.45),
    };
    let d = div().id(id).size(px(32.)).flex_none().flex().items_center().justify_center().rounded_full().child(Icon::new(icon).size(px(15.)).text_color(color));
    let d = match fill {
        Some((bg, _)) => d.bg(bg).hover(|s| s.opacity(0.85)),
        None if on => d.hover(move |s| s.bg(hover)),
        None => d,
    };
    if !on {
        return d;
    }
    d.cursor_pointer().on_click(move |_, _, cx| {
        // (the pill under the button opens the panel: this click is the button's alone)
        cx.stop_propagation();
        if let Some(m) = cx.try_global::<Music>() {
            m.media.transport(to);
        }
    })
}

fn play_icon(s: &MediaSession) -> L {
    if s.playing { L::Pause } else { L::Play }
}

/// The collapsed pill's content: cover, title and artist, play / pause.
pub fn pill(cx: &App, private: bool, accent: Hsla, pal: Palette) -> Option<Div> {
    let m = cx.try_global::<Music>()?;
    let s = m.now.session.as_ref()?;
    let (title, sub) = if private { (t!("Gizli").to_string(), s.app.clone()) } else { (s.title.clone(), join(&s.artist, &s.app)) };
    let bars = [7., 13., 9.].map(|h: f32| div().w(px(2.)).h(px(if s.playing { h } else { 3. })).rounded_full().bg(accent));
    Some(
        h_flex()
            .size_full()
            .px(px(8.))
            .gap(px(10.))
            .items_center()
            .child(cover(m.art.as_ref().filter(|_| !private).map(|a| &a.1), 28., 8., pal))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.))
                    .line_height(px(15.))
                    .child(div().truncate().child(title))
                    .child(div().truncate().text_size(px(11.)).text_color(pal.text_secondary().hsla()).child(sub)),
            )
            .child(h_flex().flex_none().gap(px(2.)).items_end().h(px(13.)).children(bars))
            .child(button("notch-pill-play", play_icon(s), s.can_toggle, Transport::PlayPause, Some((pal.field_fill().hsla(), pal.text().hsla())), pal).size(px(28.))),
    )
}

/// "a · b", or the one of the two that is there.
fn join(a: &str, b: &str) -> String {
    [a, b].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

fn note(text: &'static str, pal: Palette) -> Div {
    v_flex().h(px(200.)).items_center().justify_center().text_color(pal.text_secondary().hsla()).child(text)
}

fn volume_row(v: &AudioSnapshot, accent: Hsla, pal: Palette) -> Div {
    let level = if v.muted { 0.0 } else { audio::volume_to_slider(v.volume) };
    let filled = (level * STEPS as f32).round() as u32;
    let (muted, hover) = (v.muted, pal.hover_fill().hsla());
    h_flex()
        .gap(px(8.))
        .items_center()
        .child(
            div()
                .id("notch-mute")
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .child(Icon::new(if muted { L::VolumeX } else { L::Volume2 }).size(px(15.)).text_color(pal.text().hsla()))
                .on_click(move |_, _, _| audio::set_muted(!muted)),
        )
        .child(h_flex().flex_1().children((1..=STEPS).map(|i| {
            div()
                .id(("notch-volume", i as usize))
                .flex_1()
                .h(px(20.))
                .flex()
                .items_center()
                .cursor_pointer()
                .child(div().w_full().h(px(4.)).bg(if i <= filled { accent } else { pal.separator().hsla() }))
                .on_click(move |_, _, _| {
                    audio::set_volume(i as f32 / STEPS as f32);
                    // like Windows' own slider: setting the volume of a muted speaker unmutes it
                    if muted {
                        audio::set_muted(false);
                    }
                })
        })))
        .child(div().w(px(36.)).text_size(px(12.)).child(format!("%{}", (level * 100.0).round() as u32)))
}

/// The tab.
pub fn tab(cx: &App, private: bool, accent: Hsla, on_accent: Hsla, pal: Palette) -> Div {
    let Some(m) = cx.try_global::<Music>() else { return div() };
    if private {
        return note(t!("Gizlilik açıkken içerik gösterilmez."), pal);
    }
    let secondary = pal.text_secondary().hsla();
    let card = || v_flex().p(px(12.)).gap(px(10.)).rounded(px(12.)).bg(pal.field_fill().hsla());
    let player = match m.now.session.as_ref() {
        None => card().child(note(t!("Şu anda çalan bir şey yok."), pal)),
        Some(s) => {
            let head = h_flex()
                .gap(px(12.))
                .items_center()
                .child(cover(m.art.as_ref().map(|a| &a.1), 64., 10., pal))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(div().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(s.title.clone()))
                        .child(div().truncate().child(s.artist.clone()))
                        .child(div().truncate().text_size(px(12.)).text_color(secondary).child(join(&s.app, &m.volume.device))),
                );
            let progress = m.now.timeline.map(|t| {
                let at = Instant::now();
                let times = h_flex()
                    .justify_between()
                    .text_size(px(11.))
                    .text_color(secondary)
                    .child(media::clock(t.position_at(at, s.playing)))
                    .child(media::clock(t.duration_ms));
                v_flex()
                    .gap(px(4.))
                    .child(div().h(px(4.)).rounded_full().bg(pal.separator().hsla()).child(div().h_full().rounded_full().w(relative(t.fraction_at(at, s.playing))).bg(accent)))
                    .child(times)
            });
            let controls = h_flex()
                .gap(px(10.))
                .justify_center()
                .child(button("notch-prev", L::SkipBack, s.can_previous, Transport::Previous, None, pal))
                .child(button("notch-play", play_icon(s), s.can_toggle, Transport::PlayPause, Some((accent, on_accent)), pal))
                .child(button("notch-next", L::SkipForward, s.can_next, Transport::Next, None, pal));
            card().child(head).children(progress).child(controls)
        }
    };
    v_flex().gap(px(10.)).child(player).children(m.volume.available.then(|| card().child(volume_row(&m.volume, accent, pal))))
}

#[cfg(test)]
mod tests {
    // (not `super::*`: gpui's own `test` attribute would come with it)
    use super::{join, pill_after};

    #[test]
    fn the_pill_comes_with_playing_stays_when_paused_and_goes_with_the_session() {
        assert!(!pill_after(false, true, false), "a paused session nobody played does not take the pill");
        assert!(pill_after(false, true, true));
        assert!(pill_after(true, true, false), "paused from the pill: still there to resume");
        assert!(!pill_after(true, false, false));
        assert_eq!(join("", "Spotify"), "Spotify");
        assert_eq!(join("A", "B"), "A · B");
    }
}
