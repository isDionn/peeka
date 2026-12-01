//! Settings -> Notch: the Notch's switch, and the settings of its own file (`notch_core::settings`, `<data>/settings.json`) that the
//! Notch reads (the owner, 2026-12-02: they were in that file only). The Notch reads the file when it starts: a change here starts it
//! again.

use std::path::PathBuf;

use gpui_kit::assets::IconName as L;
use gpui_kit::*;
use notch_core::settings::{self as ns, Settings as NotchSettings};

use crate::select_box::{Choice, select_box};
use crate::settings::Settings;
use crate::settings_view::{button, card, section, switch};
use crate::t;
use crate::theme::Palette;

fn file() -> Option<PathBuf> {
    notch_core::data_dir().map(|d| ns::settings_path(&d))
}

/// Writes the Notch's file with `set` made, then starts the Notch again so it reads the file.
fn change(set: impl FnOnce(&mut NotchSettings), window: &mut Window, cx: &mut App) {
    let Some(path) = file() else { return };
    let mut n = ns::load(&path);
    set(&mut n);
    if let Err(e) = ns::save(&path, &n) {
        log::warn!("notch settings: {e}");
        return;
    }
    let s = cx.try_global::<Settings>().cloned().unwrap_or_default();
    std::thread::spawn(move || crate::notch::restart(&s));
    window.refresh();
}

fn flip(field: fn(&mut NotchSettings) -> &mut bool) -> impl Fn(&mut Window, &mut App) + 'static {
    move |window, cx| {
        change(
            |n| {
                let f = field(n);
                *f = !*f;
            },
            window,
            cx,
        )
    }
}

fn pick(id: &'static str, p: &Palette, current: u32, options: Vec<(u32, String)>, set: fn(&mut NotchSettings, u32)) -> AnyElement {
    let label = options.iter().find(|(v, _)| *v == current).map(|(_, l)| l.clone()).unwrap_or_default();
    select_box(id, p, label, move |_| {
        options
            .iter()
            .map(|(v, l)| {
                let v = *v;
                Choice::new(l.clone(), v == current, move |window, cx| change(|n| set(n, v), window, cx))
            })
            .collect()
    })
}

pub fn page(p: &Palette, s: &Settings) -> Vec<AnyElement> {
    let on = s.notch_enabled;
    let n = file().map(|f| ns::load(&f)).unwrap_or_default();
    let minutes = notch_core::clip::PASSWORD_MINUTES.iter().map(|m| (*m, t!("{n} dakika").replace("{n}", &m.to_string()))).collect();
    let clear = notch_core::clip::CLEAR_SECONDS
        .iter()
        .map(|c| (*c, if *c == 0 { t!("Asla").to_string() } else { t!("{n} saniye sonra").replace("{n}", &c.to_string()) }))
        .collect();
    let muted = if n.muted_apps.is_empty() { t!("Yok").to_string() } else { n.muted_apps.join(", ") };
    vec![
        card(
            p,
            L::PanelTop,
            t!("Notch'u göster"),
            Some(t!("Ekranın üst ortasında, Claude Code oturumlarını ve onaylarını gösteren cam ada.")),
            switch("notch-show", p, on, move |_, cx| crate::settings::update(cx, |s| s.notch_enabled = !on)),
        ),
        crate::plugin_catalog::card_with_list(p),
        section(p, t!("Pano")),
        card(p, L::Clipboard, t!("Pano geçmişi"), None, switch("notch-clip", p, n.clip_history, flip(|n| &mut n.clip_history))),
        card(p, L::Image, t!("Resimler ve dosyalar da"), None, switch("notch-clip-media", p, n.clip_media, flip(|n| &mut n.clip_media))),
        card(p, L::Clock, t!("Şifreler ne kadar saklansın"), None, pick("notch-pw-min", p, n.clip_password_min, minutes, |n, v| n.clip_password_min = v)),
        card(p, L::Lock, t!("Şifreleri Windows Hello ile koru"), None, switch("notch-hello", p, n.clip_hello, flip(|n| &mut n.clip_hello))),
        card(p, L::Timer, t!("Kopyalanan şifreyi panodan sil"), None, pick("notch-clear", p, n.clip_clear_secs, clear, |n, v| n.clip_clear_secs = v)),
        section(p, t!("Bildirimler")),
        card(
            p,
            L::Bell,
            t!("Windows bildirimleri"),
            Some(t!("Windows'un bildirimleri Notch'ta listelenir")),
            switch("notch-mirror", p, n.mirror, flip(|n| &mut n.mirror)),
        ),
        card(
            p,
            L::BellOff,
            t!("Susturulan uygulamalar"),
            Some(&muted),
            button("notch-unmute", p, t!("Temizle"), |window, cx| change(|n| n.muted_apps.clear(), window, cx)),
        ),
    ]
}
