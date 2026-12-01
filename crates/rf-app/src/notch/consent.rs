//! The plugin consent window (the old Peeka's `Consent.tsx`): a new plugin asks to connect and the owner allows or denies it.
//! The Notch draws it; only the plugin's name, publisher, version, id and its "why" lines come from the plugin, as plain text. Deny has
//! the keyboard (Enter and Esc deny), Allow takes a click and the host ignores one in the first moments (`Consent::answer`'s guard),
//! no answer in two minutes is Deny (`Host::tick`). Never over a full-screen app: the plugin waits and it is tried again each second.

use std::collections::BTreeMap;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use notch_core::plugins::consent::ConsentView;
use notch_core::plugins::{Level, Scope};
use rf_win::dock::layout::Rect;

use super::view::{self, unix_ms};
use crate::dock::look::Palette;
use crate::t;

/// The window, logical px (clamped to the monitor's height).
const W: f32 = 600.0;
const H: f32 = 620.0;

#[derive(Default)]
struct Open {
    win: Option<(WindowHandle<ConsentWin>, String)>,
    tried: u64,
    painted: u64,
}

impl Global for Open {}

/// Opens, refreshes or closes the window to match the host's pending request. Called with the Notch's frames.
pub(super) fn sync(cx: &mut App) {
    let now = unix_ms();
    let pending = view::host(cx, |h| h.consent_pending()).unwrap_or(false);
    let open = cx.default_global::<Open>();
    let shown = open.win.take();
    let (tried, painted) = (open.tried, open.painted);
    if let Some((handle, id)) = shown {
        // (still on screen: the host's view is the one it shows, so asking again starts no clock early)
        let current = if pending { view::host(cx, |h| h.consent_get(now)).flatten() } else { None };
        let alive = handle.update(cx, |_, _, _| ()).is_ok();
        if alive && current.as_ref().is_some_and(|c| c.request_id == id) {
            if now.saturating_sub(painted) >= 1000 {
                let _ = handle.update(cx, |_, w, _| w.refresh()); // the countdown
                cx.global_mut::<Open>().painted = now;
            }
            cx.global_mut::<Open>().win = Some((handle, id));
            return;
        }
        let _ = handle.update(cx, |_, w, _| w.remove_window());
        if let Some(c) = current {
            open_window(c, cx); // another request took its place
        }
        return;
    }
    if !pending || now.saturating_sub(tried) < 1000 {
        return;
    }
    cx.global_mut::<Open>().tried = now;
    let Some(m) = rf_win::dock::monitors::displays().into_iter().find(|d| d.primary) else { return };
    if rf_win::dock::fullscreen::on_monitor(m.info.rect) {
        return;
    }
    if let Some(c) = view::host(cx, |h| h.consent_get(now)).flatten() {
        open_window(c, cx);
    }
}

fn open_window(c: ConsentView, cx: &mut App) {
    let Some(m) = rf_win::dock::monitors::displays().into_iter().find(|d| d.primary) else { return };
    let scale = m.info.dpi.max(48) as f32 / 96.0;
    let work: Rect = m.info.work;
    let h = H.min(work.height() as f32 / scale - 40.0);
    let x = work.left as f32 / scale + (work.width() as f32 / scale - W) / 2.0;
    let y = work.top as f32 / scale + 40.0;
    let dark = view::dark(cx);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(x), px(y)), size(px(W), px(h))))),
        titlebar: None,
        focus: true,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        ..Default::default()
    };
    let id = c.request_id.clone();
    let on = c.lines.iter().map(|l| (l.scope, l.checked)).collect();
    match cx.open_window(opts, move |w, cx| {
        cx.new(|cx| {
            let focus = cx.focus_handle();
            w.focus(&focus, cx);
            ConsentWin { c, on, main: false, dark, focus }
        })
    }) {
        Ok(handle) => cx.global_mut::<Open>().win = Some((handle, id)),
        Err(e) => log::warn!("notch: cannot open the consent window: {e:#}"),
    }
}

struct ConsentWin {
    c: ConsentView,
    on: BTreeMap<Scope, bool>,
    main: bool,
    dark: bool,
    focus: FocusHandle,
}

impl ConsentWin {
    fn answer(&self, allow: bool, never: bool, cx: &mut App) {
        let Ok(request) = self.c.request_id.parse::<u64>() else { return };
        let scopes: Vec<Scope> = self.on.iter().filter(|(_, on)| **on).map(|(s, _)| *s).collect();
        let main = allow && self.main;
        // too early (the guard) or already answered: nothing happens and the window stays
        view::host_run(cx, |h, now| h.consent_respond(request, allow, Some(&scopes), main, never, now).unwrap_or_default());
    }
}

/// The scope's line in the owner's language (`Scope::text` is the English one).
fn scope_text(s: Scope) -> &'static str {
    match s {
        Scope::IslandProtrusion => t!("Notch'ta kısa bir satır göstermek istiyor (bu sürümde kullanılmıyor)"),
        Scope::CardModule => t!("Notch'ta kendi sekmelerini istiyor (bu sürümde kullanılmıyor)"),
        Scope::AlertsPost => t!("Notch'ta kısa uyarılar ve süren bir iş gösterebilir"),
        Scope::NotificationsPost => t!("Bildirim listesine kayıt eklemek istiyor (bu sürümde kullanılmıyor)"),
        Scope::SearchProvider => t!("Arama sonucu eklemek ve aradıklarını görmek istiyor (bu sürümde kullanılmıyor)"),
        Scope::ComposerHandler => t!("Bir asistana yazdıklarını alıp yanıtlamak istiyor (bu sürümde kullanılmıyor)"),
        Scope::VoiceLine => t!("Ses satırı ve canlı döküm göstermek istiyor (bu sürümde kullanılmıyor)"),
        Scope::ApprovalsPrompt => t!("Notch'ta onayını isteyebilir; risk düzeyini eklenti söyler, Peeka bunu doğrulayamaz"),
        Scope::FilesDrop => t!("Notch'a bıraktığın dosyaların yollarını istiyor (bu sürümde kullanılmıyor)"),
        Scope::LockSignal => t!("Notch'u kilitleyip özel içeriğini gizleyebilir (kilidi yalnız sen açarsın)"),
        Scope::MediaRead => t!("Çalan parçanın adını ve sanatçısını istiyor (bu sürümde kullanılmıyor)"),
        Scope::WindowsRead => t!("Açık pencerelerin başlıklarını istiyor (bu sürümde kullanılmıyor)"),
        Scope::ClipboardRead => t!("Pano geçmişini istiyor (bu sürümde kullanılmıyor)"),
        Scope::NotificationsRead => t!("Windows bildirimlerini istiyor (bu sürümde kullanılmıyor)"),
        Scope::SystemRead => t!("Notch kilitlenince ya da açılınca, şarj ve pil düzeyi değişince haberi olur"),
    }
}

fn level_name(l: Level) -> &'static str {
    match l {
        Level::Low => t!("Düşük"),
        Level::Medium => t!("Orta"),
        Level::High => t!("Yüksek"),
    }
}

/// "C:\Program Files\Compass\compass.exe" -> "C:\…\Compass\compass.exe" (drive and the last two parts).
fn short_path(p: &str) -> String {
    let parts: Vec<&str> = p.split('\\').collect();
    if parts.len() > 3 { format!("{}\\…\\{}\\{}", parts[0], parts[parts.len() - 2], parts[parts.len() - 1]) } else { p.to_owned() }
}

/// Plain one-line text from the plugin: control characters and direction marks out, at most `max` characters.
fn plain(s: &str, max: usize) -> String {
    // (the direction marks too: a name must not reorder what follows it)
    s.chars().filter(|c| !c.is_control() && !matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')).take(max).collect()
}

fn check(id: SharedString, on: bool, pal: Palette, accent: Hsla, click: impl Fn(&mut ConsentWin) + 'static, cx: &mut Context<ConsentWin>) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(18.))
        .flex_none()
        .rounded(px(5.))
        .border_1()
        .border_color(pal.text_secondary().hsla())
        .when(on, |d| d.bg(accent).border_color(accent).child(div().size_full().flex().items_center().justify_center().text_size(px(12.)).text_color(gpui_kit::white()).child("✓")))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            click(this);
            cx.notify();
        }))
}

impl Render for ConsentWin {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Palette { mix: if self.dark { 0.0 } else { 1.0 } };
        let (secondary, accent) = (pal.text_secondary().hsla(), view::accent(cx));
        let c = &self.c;
        let name = { let n = plain(&c.plugin.name, 64); if n.is_empty() { t!("Eklenti").to_string() } else { n } };
        let left = c.expires_at.saturating_sub(unix_ms()).div_ceil(1000);
        let program = if c.program.path.is_empty() { "—".to_string() } else { short_path(&plain(&c.program.path, 260)) };
        let signed = match &c.program.signed_by {
            Some(by) => format!("{}: {}", t!("İmzalayan"), plain(by, 60)),
            None if c.program.signature == "unknown" => t!("İmza denetlenemedi").to_string(),
            None => t!("İmzasız").to_string(),
        };
        let not_verified = t!("doğrulanmadı");
        let main_at = [Level::Low, Level::Medium, Level::High]
            .into_iter()
            .flat_map(|l| c.lines.iter().filter(move |x| x.level == l))
            .find(|x| matches!(x.scope, Scope::ComposerHandler | Scope::VoiceLine))
            .map(|x| x.scope)
            .filter(|_| c.ask_main);
        let mut groups = v_flex().gap(px(8.)).p(px(10.)).rounded(px(12.)).bg(pal.field_fill().hsla());
        for level in [Level::Low, Level::Medium, Level::High] {
            let rows: Vec<_> = c.lines.iter().filter(|l| l.level == level).collect();
            if rows.is_empty() {
                continue;
            }
            groups = groups.child(div().text_size(px(11.)).text_color(secondary).child(level_name(level)));
            for l in rows {
                let scope = l.scope;
                let why = c.why.get(&scope).map(|w| plain(w, 140)).filter(|w| !w.is_empty());
                groups = groups.child(
                    h_flex()
                        .gap(px(10.))
                        .items_start()
                        .child(check(SharedString::from(format!("scope-{scope:?}")), self.on.get(&scope).copied().unwrap_or(false), pal, accent, move |this| {
                            let v = this.on.entry(scope).or_default();
                            *v = !*v;
                        }, cx))
                        .child(
                            v_flex()
                                .flex_1()
                                .child(scope_text(scope))
                                .when_some(why, |d, w| d.child(div().text_color(secondary).child(format!("“{w}”")))),
                        ),
                );
                if Some(scope) == main_at {
                    groups = groups.child(
                        h_flex()
                            .pl(px(28.))
                            .gap(px(10.))
                            .items_center()
                            .child(check("main".into(), self.main, pal, accent, |this| this.main = !this.main, cx))
                            .child(div().child(t!("Ana asistan yapılsın mı?")).child(div().text_color(secondary).child(t!("(Notch'ta şimdilik bir şey değiştirmez)")))),
                    );
                }
            }
        }
        let accent_text = if self.dark { hsla(0., 0., 0., 0.9) } else { gpui_kit::white() };
        let button = |id: &'static str, label: String, fill: Hsla, text: Hsla| {
            h_flex().id(id).h(px(32.)).px(px(14.)).items_center().rounded(px(8.)).bg(fill).text_color(text).cursor_pointer().hover(|d| d.opacity(0.85)).child(label)
        };
        v_flex()
            .size_full()
            .p(px(16.))
            .gap(px(10.))
            .bg(pal.fallback_fill().hsla())
            .text_size(px(13.))
            .text_color(pal.text().hsla())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "escape") {
                    this.answer(false, false, cx);
                }
            }))
            .child(
                h_flex()
                    .gap(px(10.))
                    .items_center()
                    .child(div().flex_1().text_size(px(17.)).child(t!("Yeni bir eklenti bağlanmak istiyor")))
                    .child(div().text_size(px(12.)).text_color(secondary).child(format!("{} {}:{:02}", t!("Reddedilmesine"), left / 60, left % 60))),
            )
            .child(
                h_flex()
                    .gap(px(10.))
                    .items_center()
                    .child(div().size(px(36.)).flex_none().rounded(px(10.)).bg(accent).text_color(accent_text).flex().items_center().justify_center().text_size(px(17.)).child(plain(&c.initial, 2)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(h_flex().gap(px(6.)).child(div().child(name)).child(div().text_color(secondary).truncate().child(format!("{} · {}", plain(&c.plugin.version, 24), plain(&c.plugin.id, 64)))))
                            .child(div().text_size(px(12.)).text_color(secondary).child(format!(
                                "{}: {} · {not_verified} · {}: {program} · {signed} · {not_verified}",
                                t!("Yayıncı"),
                                Some(plain(&c.plugin.publisher, 64)).filter(|p| !p.is_empty()).unwrap_or_else(|| "—".into()),
                                t!("Program"),
                            ))),
                    ),
            )
            .when(c.lookalike.is_some(), |d| {
                d.child(div().p(px(8.)).rounded(px(8.)).bg(hsla(0.09, 1.0, 0.5, 0.18)).child(t!("Bu ad, zaten bağlı bir eklentiye benziyor.")))
            })
            .child(div().id("consent-scopes").flex_1().overflow_y_scroll().child(groups))
            .child(div().text_size(px(12.)).child(t!("Hiçbir eklenti parolalarını, tuş vuruşlarını ya da Peeka ayarlarını göremez, bilgisayarında komut çalıştıramaz.")))
            .child(div().text_size(px(12.)).text_color(secondary).child(t!("Bu eklenti kendi internet bağlantısını kullanabilir; Peeka bunu denetleyemez.")))
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(button("consent-deny", t!("Reddet").to_string(), accent, accent_text).on_click(cx.listener(|this, _, _, cx| this.answer(false, false, cx))))
                    .child(button("consent-allow", t!("İzin ver").to_string(), pal.field_fill().hsla(), pal.text().hsla()).on_click(cx.listener(|this, _, _, cx| this.answer(true, false, cx))))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("consent-never")
                            .text_size(px(12.))
                            .text_color(secondary)
                            .cursor_pointer()
                            .hover(|d| d.text_color(pal.text().hsla()))
                            .child(t!("Bu eklenti için bir daha sorma"))
                            .on_click(cx.listener(|this, _, _, cx| this.answer(false, true, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{plain, short_path}; // (not `*`: gpui's `test` would shadow the built-in one)

    #[test]
    fn a_long_program_path_keeps_its_drive_and_last_two_parts() {
        assert_eq!(short_path(r"C:\Program Files\Compass\bin\compass.exe"), r"C:\…\bin\compass.exe");
        assert_eq!(short_path(r"C:\a\b.exe"), r"C:\a\b.exe");
        assert_eq!(plain("a\u{202E}b\nc", 2), "ab");
    }
}
