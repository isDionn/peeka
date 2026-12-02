//! The Notch's windows, its state and its picture. One window per monitor, all showing the same state; the state is a global of this
//! process (`Notch`), changed only on the UI thread. What shows when, the sizes, the keys and the privacy gate are
//! `notch_core::notch`'s rules; the colours are the dock's (`dock::look`) and the glass is the dock islands' (`dock::backdrop`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use notch_core::notch::{self, Key, Mode, Sessions, State, TABS, Tab};
use notch_core::plugins::host::{Decision, Host, Out, Surface, UiEvent};
use notch_core::alerts::Alert;
use notch_core::lock::Reason;
use notch_core::plugins::items::Approval;
use notch_core::plugins::usage::{self, Window as UsageWindow};
use notch_core::presence::Presence;
use rf_win::dock::layout::Rect;

use super::plugins::{self, Conns, Event, Msg};
use crate::dock::backdrop::{self, IslandGlass};
use crate::dock::look::{self, Palette, Tint};
use crate::t;

/// The state every Notch window draws.
struct Notch {
    host: Host,
    sessions: Sessions,
    /// The tab the owner opened; None = not expanded.
    open: Option<Tab>,
    usage: Vec<UsageWindow>,
    context: Option<u8>,
    presence: Presence,
    accent: u32,
    dark: bool,
    wins: Vec<Win>,
    want_keys: Arc<AtomicBool>,
    data: Option<PathBuf>,
    /// The plugin connections' outgoing queues (`plugins.rs`).
    conns: Conns,
    /// Notifications, CPU, battery, the calendar's next item, the Windows lock (`live.rs`).
    live: super::live::Live,
    /// The monitors the windows were opened for: a change (one added or gone, a new scale) opens them again.
    mons: Vec<(Rect, u32)>,
    /// Appearance's window material, as the Notch wears it; a change opens the windows again.
    mat: Mat,
}

/// The Notch's material: the glass engine, an opaque fill, or one of Windows' own (Mica, Mica Alt, Acrylic).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mat {
    Glass,
    Solid,
    System(WindowBackgroundAppearance),
}

fn mat_of(s: &crate::settings::Settings) -> Mat {
    use crate::settings::BackdropPref as B;
    if !crate::settings::materials_available() {
        return Mat::Solid;
    }
    match s.backdrop {
        B::Glass => Mat::Glass,
        B::Solid => Mat::Solid,
        // shortcut: Windows' own Mica / Acrylic drew the dock as a flat square box (inactive popup, region ignored); the glass stays
        // until the glass engine has look-alike presets
        B::Mica | B::MicaAlt | B::Acrylic => Mat::Glass,
    }
}

impl Global for Notch {}

/// One monitor's window and its size animation (logical px).
struct Win {
    handle: AnyWindowHandle,
    hwnd: isize,
    /// The whole monitor (full-screen test) and its work area (placement).
    mon: Rect,
    work: Rect,
    scale: f32,
    glass: Rc<RefCell<IslandGlass>>,
    from: (f32, f32),
    to: (f32, f32),
    since: u64,
    now: (f32, f32),
}

pub(super) fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Notch {
    fn locked(&self) -> bool {
        self.host.locked()
    }

    fn private(&self) -> bool {
        notch::private(self.host.locked(), self.presence)
    }

    /// The approvals the owner can answer here (plugins'; a Claude Code hook never asks, see `pipe.rs`).
    fn approvals(&self) -> Vec<Approval> {
        let ctx = notch_core::alerts::Attention { presence: self.presence, ..Default::default() };
        self.host.surfaces_view(&ctx, None, None).approvals
    }

    fn mode(&self) -> Mode {
        notch::mode(self.open, !self.approvals().is_empty(), self.sessions.notice().is_some() || self.peek().is_some())
    }

    /// A new alert or Windows notification peeking out of the collapsed Notch.
    fn peek(&self) -> Option<Alert> {
        notch_core::live::peek(&self.live.alerts.sorted(), self.private(), unix_ms()).cloned()
    }

    /// Carries out what the plugin host asks: lines to the plugins, the Claude Code events to the sessions. (The consent window
    /// follows `consent_pending` by itself, `consent.rs`.)
    fn run(&mut self, outs: Vec<Out>) {
        for o in outs {
            match o {
                Out::Send(c, line) => self.conns.send(c, Msg::Line(line)),
                Out::Close(c) => self.conns.send(c, Msg::Close),
                Out::Ui(UiEvent::CcEvent { agent, kind, reason, sid: Some(sid), name, .. }) if agent == "claude" => {
                    self.sessions.event(&sid, &kind, reason.as_deref(), name.as_deref(), unix_ms())
                }
                // (only a plugin id, a method and a result code: no owner content)
                Out::Log(line) => log::info!("notch: {line}"),
                Out::AlertPut { alert, system: true } => self.live.alerts.put_system(alert, unix_ms()),
                Out::AlertPut { alert, system: false } => {
                    self.live.alerts.put(alert, unix_ms());
                }
                Out::AlertRemove(id) => {
                    self.live.alerts.remove(&id);
                }
                Out::AlertClear(source) => {
                    self.live.alerts.clear(Some(&source));
                }
                _ => {}
            }
        }
    }

    fn read_usage(&mut self) {
        let bytes = self.data.as_ref().and_then(|d| std::fs::read(d.join(super::pipe::USAGE_FILE)).ok()).unwrap_or_default();
        self.usage = usage::claude_windows(&bytes);
        self.context = usage::claude_context(&bytes);
    }
}

/// The owner's answer to the shown approval. True when it was taken.
fn answer_key(key: Key, focused: bool, approval: bool, n: &mut Notch) -> bool {
    let Some(allow) = notch::answer(key, focused, approval, n.locked()) else { return false };
    let Some(a) = n.approvals().into_iter().next() else { return false };
    let d = if allow { Decision::Allow } else { Decision::Deny };
    match n.host.approval_respond(&a.plugin.id, &a.id, d, None, None, Surface::Card, unix_ms()) {
        Ok(outs) => {
            n.run(outs);
            true
        }
        Err(_) => false,
    }
}

/// The plugin host, for the consent window.
pub(super) fn host<R>(cx: &mut App, f: impl FnOnce(&mut Host) -> R) -> Option<R> {
    cx.try_global::<Notch>()?;
    Some(cx.update_global::<Notch, _>(|n, _| f(&mut n.host)))
}

/// Asks the host something and carries out its answer.
pub(super) fn host_run(cx: &mut App, f: impl FnOnce(&mut Host, u64) -> Vec<Out>) {
    update(cx, |n| {
        let outs = f(&mut n.host, unix_ms());
        n.run(outs);
    });
}

pub(super) fn dark(cx: &App) -> bool {
    cx.try_global::<Notch>().is_none_or(|n| n.dark)
}

pub(super) fn accent(cx: &App) -> Hsla {
    hsla(cx.try_global::<Notch>().map_or(0x0A84FF, |n| n.accent), 1.0)
}

fn update(cx: &mut App, f: impl FnOnce(&mut Notch)) {
    if cx.try_global::<Notch>().is_some() {
        cx.update_global::<Notch, _>(|n, _| f(n));
        cx.refresh_windows();
    }
}

fn set_open(tab: Option<Tab>, cx: &mut App) {
    update(cx, |n| n.open = tab);
}

pub fn run(messages: Option<UnboundedReceiver<String>>, cx: &mut App) {
    let data = notch_core::data_dir();
    if let Some(d) = &data {
        if notch::first_start(notch_core::old_data_dir().as_deref(), d) {
            log::info!("notch: the old Peeka's settings were imported");
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let n = super::pipe::rewire(&exe.to_string_lossy());
        if n > 0 {
            log::info!("notch: {n} agent hook file(s) now point at this program");
        }
    }
    let local = notch_core::local_data_dir();
    if let (Some(d), Some(l)) = (&data, &local) {
        notch_core::plugins::move_host_files(d, l);
    }
    let (want_keys, mut keys) = super::hotkeys::start();
    let env = look::Env::read_sized(1.0, 1.0);
    let mut n = Notch {
        host: Host::new(local.unwrap_or_default()),
        sessions: Sessions::default(),
        open: None,
        usage: vec![],
        context: None,
        presence: notch_win::presence::read(),
        accent: env.accent,
        dark: env.dark,
        wins: vec![],
        want_keys,
        data,
        conns: Conns::default(),
        live: Default::default(),
        mons: vec![],
        mat: mat_of(cx.global::<crate::settings::Settings>()),
    };
    n.read_usage();
    let clip_data = n.data.clone();
    cx.set_global(n);
    open_windows(env.dark, cx);
    // Windows notifications peek only when the owner turned the Notch's mirror on (off by default), muted apps never
    let ns = cx.global::<Notch>().data.as_deref().map(|d| notch_core::settings::load(&notch_core::settings::settings_path(d))).unwrap_or_default();
    let (tx, mut toasts) = futures::channel::mpsc::unbounded::<Vec<rf_win::toasts::Toast>>();
    if ns.mirror {
        let watch = super::live::watch_toasts(move |list| {
            let _ = tx.unbounded_send(list);
        });
        cx.update_global::<Notch, _>(|n, _| (n.live.toasts, n.live.muted) = (Some(watch), ns.muted_apps));
    }
    cx.spawn(async move |cx| {
        while let Some(list) = toasts.next().await {
            cx.update(|cx| update(cx, |n| n.live.toasts(&list, unix_ms())));
        }
    })
    .detach();
    super::tab_music::init(|cx| cx.try_global::<Notch>().is_some_and(|n| n.open == Some(Tab::Music)), cx);
    if let Some(d) = clip_data {
        super::tab_clipboard::init(d, |cx| cx.try_global::<Notch>().is_none_or(Notch::locked), cx);
    }

    // Claude Code's hook lines
    let (tx, mut lines) = futures::channel::mpsc::unbounded::<Vec<u8>>();
    if !super::pipe::serve_cc(move |l| {
        let _ = tx.unbounded_send(l);
    }) {
        log::warn!("notch: the Claude Code pipe could not be opened; sessions will not show");
    }
    cx.spawn(async move |cx| {
        while let Some(line) = lines.next().await {
            cx.update(|cx| update(cx, |n| {
                if let Some(outs) = n.host.cc_hook(&line, unix_ms()) {
                    n.run(outs);
                }
            }));
        }
    })
    .detach();

    // the plugins (a test copy leaves the owner's pipe and endpoint.json alone)
    let test_copy = ["PEEKA_MULTI_INSTANCE", "PEEKA_CONFIG_DIR"].iter().any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()));
    let (tx, mut events) = futures::channel::mpsc::unbounded::<Event>();
    let conns = cx.global::<Notch>().conns.clone();
    match (!test_copy).then(|| plugins::serve(conns, move |e| {
        let _ = tx.unbounded_send(e);
    })) {
        Some(Some(name)) => {
            // where plugins look for it: %LOCALAPPDATA%\isDionn.Peeka\notch (or NOTCH_DATA_DIR), the plugin authors' contract
            if let Some(d) = notch_core::local_data_dir() {
                if notch_core::plugins::pipe::write_endpoint(&d, &name, std::process::id()).is_err() {
                    log::warn!("notch: could not write endpoint.json; plugins cannot find the Notch");
                }
            }
        }
        Some(None) => log::warn!("notch: the plugin pipe could not be opened; plugins cannot connect"),
        None => {}
    }
    cx.spawn(async move |cx| {
        while let Some(e) = events.next().await {
            cx.update(|cx| update(cx, |n| {
                let now = unix_ms();
                let outs = match e {
                    Event::Connect(id, client) => {
                        n.host.connect(id, client);
                        vec![]
                    }
                    Event::Line(id, line) => n.host.line(id, &line, now),
                    Event::Disconnect(id) => n.host.disconnect(id, now),
                };
                n.run(outs);
            }));
        }
    })
    .detach();

    // Alt+Y / Alt+N
    cx.spawn(async move |cx| {
        while let Some(allow) = keys.next().await {
            cx.update(|cx| update(cx, |n| {
                let approval = !n.approvals().is_empty();
                answer_key(if allow { Key::AltY } else { Key::AltN }, false, approval, n);
            }));
        }
    })
    .detach();

    // stop
    if let Some(mut messages) = messages {
        cx.spawn(async move |cx| {
            while let Some(line) = messages.next().await {
                if line.trim() == "stop" {
                    cx.update(shutdown);
                    break;
                }
            }
        })
        .detach();
    }

    // the size animation, the keys' registration, the glass
    cx.spawn(async move |cx| {
        loop {
            let busy = cx.update(step);
            cx.background_executor().timer(Duration::from_millis(if busy { 16 } else { 120 })).await;
        }
    })
    .detach();

    // the slow things: sessions gone stale, usage, presentation mode, full screen, the switch in the settings file
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            // read off the UI thread and without touching the file, as the dock does
            let fresh = cx.background_executor().spawn(async { crate::settings::Settings::load_followed() }).await;
            if fresh.as_ref().is_some_and(|(s, _)| !s.notch_enabled) {
                cx.update(shutdown);
                break;
            }
            // Appearance's theme and accent: read below with the rest of the look
            if let Some((s, _)) = &fresh {
                s.apply_look();
            }
            let mat = fresh.as_ref().map(|(s, _)| mat_of(s));
            cx.update(|cx| {
                update(cx, |n| {
                    let now = unix_ms();
                    n.sessions.tick(now);
                    n.read_usage();
                    n.presence = notch_win::presence::read();
                    for c in n.live.sample(n.data.as_deref()) {
                        let outs = match c {
                            super::live::Change::WindowsLock(on) => n.host.lock_set(Reason::Windows, on),
                            super::live::Change::Power(v) => n.host.publish("power", v),
                        };
                        n.run(outs);
                    }
                });
                // the theme, the accent, the monitors and their scale
                let env = look::Env::read_sized(1.0, 1.0);
                let mons = monitors();
                let Some(n) = cx.try_global::<Notch>() else { return };
                let mat_changed = mat.is_some_and(|m| m != n.mat);
                if n.mons != mons || mat_changed {
                    if let Some(m) = mat {
                        cx.update_global::<Notch, _>(|n, _| n.mat = m);
                    }
                    reopen(env.dark, cx);
                    return;
                }
                follow_work_areas(cx);
                let Some(n) = cx.try_global::<Notch>() else { return };
                if (n.dark, n.accent) != (env.dark, env.accent) {
                    update(cx, |n| {
                        (n.dark, n.accent) = (env.dark, env.accent);
                        for w in &n.wins {
                            w.glass.borrow_mut().sync(env.dark, w.scale, backdrop::now_ms());
                            // (Windows' own material takes its light or dark from the window)
                            rf_win::window::set_dark_mode(w.hwnd, env.dark);
                        }
                    });
                }
                let Some(n) = cx.try_global::<Notch>() else { return };
                for w in &n.wins {
                    // left out of screen captures (Windows 10 2004+); asked again in case the glass engine reset it
                    let _ = notch_core::capture::Affinity::exclude(&notch_win::capture::IslandAffinity(w.hwnd), true);
                    rf_win::dock::island::set_visible(w.hwnd, !rf_win::dock::fullscreen::on_monitor(w.mon));
                }
            });
        }
    })
    .detach();
}

fn shutdown(cx: &mut App) {
    super::tab_clipboard::clear_now(cx);
    if let Some(n) = cx.try_global::<Notch>() {
        for w in &n.wins {
            w.glass.borrow_mut().release();
        }
        if let Some(d) = notch_core::local_data_dir() {
            notch_core::plugins::pipe::remove_endpoint(&d, std::process::id()); // only if it is still ours
        }
    }
    log::info!("notch: stopped");
    cx.quit();
}

/// Opens one window per monitor, collapsed.
fn monitors() -> Vec<(Rect, u32)> {
    rf_win::dock::monitors::displays().iter().map(|d| (d.info.rect, d.info.dpi)).collect()
}

/// A work area moved (an AppBar such as the Dock came or went): the windows move with it, nothing reopens.
fn follow_work_areas(cx: &mut App) {
    let displays = rf_win::dock::monitors::displays();
    cx.update_global::<Notch, _>(|n, _| {
        for w in &mut n.wins {
            if let Some(d) = displays.iter().find(|d| d.info.rect == w.mon).filter(|d| d.info.work != w.work) {
                w.work = d.info.work;
                place(w.hwnd, rect_for(w.work, w.scale, w.now), w.scale, &w.glass);
            }
        }
    });
}

/// A monitor came, went or changed its scale: every window goes and opens again where the monitors now are.
fn reopen(dark: bool, cx: &mut App) {
    // the new windows first, then the old ones go (no moment without a window)
    let old = cx.update_global::<Notch, _>(|n, _| std::mem::take(&mut n.wins));
    open_windows(dark, cx);
    for w in old {
        w.glass.borrow_mut().release();
        let _ = w.handle.update(cx, |_, window, _| window.remove_window());
    }
    log::info!("notch: the monitors changed; windows opened again");
}

fn open_windows(dark: bool, cx: &mut App) {
    let start = notch::size(Mode::Collapsed);
    let mons = monitors();
    let mat = cx.try_global::<Notch>().map_or(Mat::Glass, |n| n.mat);
    cx.update_global::<Notch, _>(|n, _| n.mons = mons);
    for d in rf_win::dock::monitors::displays() {
        let scale = d.info.dpi.max(48) as f32 / 96.0;
        let r = rect_for(d.info.work, scale, start);
        let glass = Rc::new(RefCell::new(IslandGlass::new()));
        let g = glass.clone();
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(r.left as f32 / scale), px(r.top as f32 / scale)), size(px(start.0), px(start.1))))),
            titlebar: None,
            focus: false,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: if let Mat::System(b) = mat { b } else { WindowBackgroundAppearance::Transparent },
            ..Default::default()
        };
        let handle = match cx.open_window(opts, move |_, cx| cx.new(|cx| NotchView { focus: cx.focus_handle(), glass: g })) {
            Ok(h) => h,
            Err(e) => {
                log::error!("notch: cannot open a window: {e:#}");
                continue;
            }
        };
        let Ok(hwnd) = handle.update(cx, |_, window, _| crate::look::window::hwnd_of(window)) else { continue };
        if let Err(e) = rf_win::dock::island::make_island(hwnd) {
            log::warn!("notch: island style: {e:#}");
        }
        place(hwnd, r, scale, &glass);
        rf_win::window::set_dark_mode(hwnd, dark);
        match mat {
            // Windows draws the material: the glass engine stays off; the tone still follows the theme
            Mat::System(_) => glass.borrow_mut().sync(dark, scale, backdrop::now_ms()),
            Mat::Solid => {
                glass.borrow_mut().set_plain(true);
                glass.borrow_mut().start(hwnd, dark, scale, backdrop::now_ms());
            }
            Mat::Glass => {
                glass.borrow_mut().set_plain(false);
                glass.borrow_mut().start(hwnd, dark, scale, backdrop::now_ms());
            }
        }
        let _ = notch_core::capture::Affinity::exclude(&notch_win::capture::IslandAffinity(hwnd), true);
        cx.update_global::<Notch, _>(|n, _| n.wins.push(Win { handle: handle.into(), hwnd, mon: d.info.rect, work: d.info.work, scale, glass, from: start, to: start, since: 0, now: start }));
    }
}

/// The window's rectangle (device px) for a size (logical px): centred at the top of the work area, `TOP_GAP` below it.
fn rect_for(work: Rect, scale: f32, (w, h): (f32, f32)) -> Rect {
    let (w, h) = ((w * scale).round() as i32, (h * scale).round() as i32);
    let left = work.left + (work.width() - w) / 2;
    let top = work.top + (notch::TOP_GAP * scale).round() as i32;
    Rect::new(left, top, left + w, top + h)
}

/// The corner radius (device px): a pill while short, the dock panels' 22 px when tall.
fn radius(scale: f32, h: f32) -> f32 {
    (h / 2.0).min(22.0) * scale
}

fn place(hwnd: isize, r: Rect, scale: f32, glass: &Rc<RefCell<IslandGlass>>) {
    rf_win::dock::island::place(hwnd, r);
    let (w, h) = (r.width(), r.height());
    // click-through outside the rounded shape
    let parts = rf_win::dock::hit::parts([0.0, 0.0, w as f32, h as f32], radius(scale, h as f32 / scale), &[], w, h);
    rf_win::dock::hit::set_region(hwnd, &parts);
    glass.borrow_mut().set_shape([0.0, 0.0, w as f32, h as f32]);
}

/// One frame: every window moves toward the size of the current mode; the global keys follow whether an approval shows. True while
/// a window is still moving.
fn step(cx: &mut App) -> bool {
    // the plugin host's clock (approvals and the consent expire, batched events go out) and the consent window
    let ticked = host(cx, |h| h.tick(unix_ms())).unwrap_or_default();
    if !ticked.is_empty() {
        update(cx, |n| n.run(ticked));
    }
    super::consent::sync(cx);
    let Some(n) = cx.try_global::<Notch>() else { return false };
    let mode = n.mode();
    let target = match mode {
        Mode::Collapsed if music_pill(n, cx) => notch::MUSIC_PILL,
        _ => notch::size(mode),
    };
    n.want_keys.store(mode == Mode::Approval || matches!(mode, Mode::Expanded(_)) && !n.approvals().is_empty(), Ordering::Relaxed);
    let now = backdrop::now_ms();
    let (mut busy, mut repaint) = (false, false);
    cx.update_global::<Notch, _>(|n, _| {
        for w in &mut n.wins {
            if w.to != target {
                (w.from, w.to, w.since) = (w.now, target, now);
            }
            let s = notch::tween(w.from, w.to, now.saturating_sub(w.since));
            if s != w.now {
                w.now = s;
                place(w.hwnd, rect_for(w.work, w.scale, s), w.scale, &w.glass);
            }
            busy |= w.now != w.to;
            // the glass came or went: the view paints its own fill instead, or stops
            repaint |= w.glass.borrow_mut().tick(now);
            // the page behind went darker or lighter: the text turns with it
            repaint |= w.glass.borrow_mut().poll_tone(now);
        }
    });
    if repaint {
        cx.refresh_windows();
    }
    busy
}

struct NotchView {
    focus: FocusHandle,
    glass: Rc<RefCell<IslandGlass>>,
}

fn hsla(rgb: u32, alpha: f32) -> Hsla {
    Tint { rgb, alpha }.hsla()
}

const GREEN: u32 = 0x30D158;
const AMBER: u32 = 0xFF9F0A;
const MONO: &str = "Cascadia Mono";

fn dot(rgb: u32) -> Div {
    div().size(px(8.)).flex_none().rounded_full().bg(hsla(rgb, 1.0))
}

fn status_line(n: &Notch) -> (u32, String) {
    let approvals = n.approvals().len();
    let (waiting, working) = (n.sessions.count(State::Waiting) + approvals, n.sessions.count(State::Working));
    if waiting > 0 {
        (look::attention_dot().rgb, format!("{} ({waiting})", t!("Claude seni bekliyor")))
    } else if working > 0 {
        (GREEN, format!("{} ({working})", t!("Claude çalışıyor")))
    } else if let Some(next) = notch_core::live::pill_event(true, n.private(), n.live.next.as_ref(), &n.live.today) {
        // Claude has nothing to say: the calendar's next item today
        (n.accent, next)
    } else {
        (n.accent, t!("Claude hazır").to_string())
    }
}

/// The collapsed Notch shows the track unless Claude waits for the owner.
fn music_pill(n: &Notch, cx: &App) -> bool {
    notch::music_pill(n.sessions.count(State::Waiting) + n.approvals().len(), super::tab_music::has_pill(cx))
}

fn accent_text(n: &Notch) -> Hsla {
    if n.dark { hsla(0x000000, 0.9) } else { hsla(0xFFFFFF, 1.0) }
}

fn button(id: &'static str, label: String, fill: Hsla, text: Hsla, on: impl Fn(&mut App) + 'static) -> Stateful<Div> {
    h_flex()
        .id(id)
        .h(px(30.))
        .px(px(12.))
        .gap(px(6.))
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(fill)
        .text_color(text)
        .cursor_pointer()
        .hover(|d| d.opacity(0.85))
        .child(label)
        .on_click(move |_, _, cx| on(cx))
}

fn approval_card(n: &Notch, a: &Approval, pal: Palette) -> Div {
    let private = n.private();
    let command = if private { None } else { a.command.clone().or_else(|| a.detail.clone()) };
    let accent = hsla(n.accent, 1.0);
    let accent_text = accent_text(n);
    v_flex()
        .gap(px(8.))
        .child(
            h_flex()
                .gap(px(8.))
                .items_center()
                .child(dot(look::attention_dot().rgb))
                .child(div().flex_1().truncate().child(format!("{} · {}", a.plugin.name, a.title)))
                .child(div().text_color(pal.text_secondary().hsla()).child(a.source.clone())),
        )
        .when_some(command, |d, c| {
            d.child(div().px(px(10.)).py(px(6.)).rounded(px(8.)).bg(pal.field_fill().hsla()).font_family(MONO).text_size(px(12.)).truncate().child(c))
        })
        .child(
            h_flex()
                .gap(px(8.))
                .justify_end()
                .child(button("deny", format!("{}  Alt+N", t!("Reddet")), pal.field_fill().hsla(), pal.text().hsla(), |cx| {
                    update(cx, |n| {
                        answer_key(Key::Esc, true, true, n);
                    })
                }))
                .child(button("allow", format!("{}  Alt+Y", t!("İzin ver")), accent, accent_text, |cx| {
                    update(cx, |n| {
                        answer_key(Key::Enter, true, true, n);
                    })
                })),
        )
}

fn tab_name(t: Tab) -> &'static str {
    match t {
        Tab::Music => t!("Müzik"),
        Tab::Claude => "Claude",
        Tab::Calendar => t!("Takvim ve Notlar"),
        Tab::Clipboard => t!("Pano"),
        Tab::Commands => t!("Komutlar"),
    }
}

pub(super) fn section(title: &'static str, pal: Palette) -> Div {
    div().text_size(px(11.)).text_color(pal.text_secondary().hsla()).child(title)
}

pub(super) fn card(pal: Palette) -> Div {
    v_flex().p(px(10.)).gap(px(6.)).rounded(px(12.)).bg(pal.field_fill().hsla())
}

fn window_label(w: &UsageWindow) -> String {
    match w.window_minutes {
        m if m >= 1440 && m % 1440 == 0 => format!("{} {}", m / 1440, t!("gün")),
        m => format!("{} {}", m.div_ceil(60), t!("saat")),
    }
}

fn claude_tab(n: &Notch, pal: Palette) -> Div {
    let private = n.private();
    let secondary = pal.text_secondary().hsla();
    let approvals = n.approvals();
    let mut body = v_flex().gap(px(10.));
    if !approvals.is_empty() {
        body = body.child(section(t!("Onaylar"), pal)).children(approvals.iter().map(|a| card(pal).child(approval_card(n, a, pal))));
    }
    let sessions = n.sessions.list();
    let rows: Vec<Div> = sessions
        .iter()
        .map(|(_, s)| {
            let (rgb, state) = match s.state {
                State::Working => (GREEN, t!("çalışıyor")),
                State::Waiting => (AMBER, t!("bekliyor")),
                State::Ready => (n.accent, t!("hazır")),
            };
            let name = if private { t!("Gizli").to_string() } else { s.name.clone().unwrap_or_else(|| "Claude Code".into()) };
            h_flex().h(px(30.)).gap(px(8.)).items_center().child(dot(rgb)).child(div().flex_1().truncate().child(name)).child(div().text_color(secondary).child(state))
        })
        .collect();
    body = body.child(section(t!("Oturumlar"), pal)).child(if rows.is_empty() {
        card(pal).child(div().text_color(secondary).child(t!("Açık Claude Code oturumu yok.")))
    } else {
        card(pal).children(rows)
    });
    let mut meters: Vec<(String, u8)> = n.usage.iter().map(|w| (window_label(w), w.used_percent)).collect();
    if let Some(c) = n.context {
        meters.push((t!("Bağlam").to_string(), c));
    }
    let usage = if meters.is_empty() {
        card(pal).child(div().text_color(secondary).child(t!("Kullanım bilgisi yok: Claude Code durum satırı henüz bir şey yazmadı.")))
    } else {
        card(pal).children(meters.into_iter().map(|(label, pct)| {
            let pct = pct.min(100);
            h_flex()
                .gap(px(8.))
                .items_center()
                .child(div().w(px(64.)).text_color(secondary).child(label))
                .child(div().flex_1().h(px(6.)).rounded_full().bg(pal.separator().hsla()).child(div().h_full().w(relative(pct as f32 / 100.0)).rounded_full().bg(hsla(if pct >= 90 { look::attention_dot().rgb } else { n.accent }, 1.0))))
                .child(div().w(px(40.)).font_family(MONO).text_size(px(12.)).child(format!("%{pct}")))
        }))
    };
    body.child(section(t!("Kullanım"), pal)).child(usage)
}

fn expanded(n: &Notch, tab: Tab, pal: Palette, cx: &App) -> Div {
    let tabs = TABS.into_iter().map(|t| {
        let on = t == tab;
        div()
            .id(SharedString::from(format!("notch-tab-{t:?}")))
            .px(px(10.))
            .py(px(5.))
            .rounded(px(8.))
            .when(on, |d| d.bg(pal.pressed_fill().hsla()))
            .when(!on, |d| d.text_color(pal.text_secondary().hsla()).hover(move |d| d.bg(pal.hover_fill().hsla())))
            .cursor_pointer()
            .child(tab_name(t))
            .on_click(move |_, _, cx| set_open(Some(t), cx))
    });
    let content = match tab {
        Tab::Claude => claude_tab(n, pal),
        Tab::Music => super::tab_music::tab(cx, n.private(), hsla(n.accent, 1.0), accent_text(n), pal),
        Tab::Clipboard => super::tab_clipboard::tab(cx, n.private(), hsla(n.accent, 1.0), pal),
        Tab::Calendar => div().child(super::tab_calendar::CalendarTab { pal, accent: n.accent, private: n.private() }),
        Tab::Commands => div().child(super::tab_commands::CommandsTab { pal, private: n.private() }),
        _ => v_flex().size_full().items_center().justify_center().text_color(pal.text_secondary().hsla()).child(t!("Bu sekme sonraki sürümde dolacak.")),
    };
    let (rgb, status) = status_line(n);
    v_flex()
        .size_full()
        .child(h_flex().h(px(44.)).px(px(12.)).gap(px(4.)).items_center().children(tabs))
        .child(div().id("notch-body").flex_1().px(px(12.)).overflow_y_scroll().child(content))
        .child(
            h_flex()
                .h(px(36.))
                .px(px(14.))
                .gap(px(8.))
                .items_center()
                .border_t_1()
                .border_color(pal.separator().hsla())
                .text_size(px(12.))
                .child(dot(rgb))
                .child(div().flex_1().truncate().child(status))
                // the strip: CPU and battery
                .when_some(n.live.cpu, |d, c| d.child(div().font_family(MONO).text_color(pal.text_secondary().hsla()).child(format!("CPU %{}", c.round() as u32))))
                .when_some(n.live.battery.clone(), |d, b| d.child(div().font_family(MONO).text_color(pal.text_secondary().hsla()).child(b)))
                // a lock the owner or a plugin set (a Windows lock goes by itself)
                .when(n.locked() && !n.live.windows_locked, |d| {
                    d.child(div().id("notch-unlock").px(px(8.)).py(px(3.)).rounded(px(6.)).cursor_pointer().hover(move |d| d.bg(pal.hover_fill().hsla())).child(t!("Kilidi aç")).on_click(|_, _, cx| host_run(cx, |h, _| h.lock_release())))
                })
                .child(div().id("notch-collapse").px(px(8.)).py(px(3.)).rounded(px(6.)).cursor_pointer().hover(move |d| d.bg(pal.hover_fill().hsla())).child(t!("Daralt")).on_click(|_, _, cx| set_open(None, cx))),
        )
}

impl Render for NotchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (pal, fallback, settled) = {
            let g = self.glass.borrow();
            let now = backdrop::now_ms();
            (g.palette(now), g.fallback() || g.plain(), g.tone_settled(now))
        };
        // (under Windows' own material the island paints no fill of its own)
        let fallback = fallback && !cx.try_global::<Notch>().is_some_and(|n| matches!(n.mat, Mat::System(_)));
        if !settled {
            window.request_animation_frame();
        }
        let root = div()
            .size_full()
            .track_focus(&self.focus)
            .text_size(px(13.))
            .text_color(pal.text().hsla())
            .when(fallback, |d| d.bg(pal.fallback_fill().hsla()))
            .rounded(px(22.))
            .overflow_hidden()
            .on_key_down(cx.listener(|_, ev: &KeyDownEvent, _, cx| {
                let key = match ev.keystroke.key.as_str() {
                    "enter" => Key::Enter,
                    "escape" => Key::Esc,
                    _ => return,
                };
                update(cx, |n| {
                    let approval = !n.approvals().is_empty();
                    if !answer_key(key, true, approval, n) && key == Key::Esc {
                        n.open = None;
                    }
                });
            }));
        let Some(n) = cx.try_global::<Notch>() else { return root };
        let mode = n.mode();
        let body = match mode {
            Mode::Collapsed if music_pill(n, cx) => div()
                .id("notch-pill")
                .size_full()
                .cursor_pointer()
                .children(super::tab_music::pill(cx, n.private(), hsla(n.accent, 1.0), pal))
                .on_click(|_, _, cx| set_open(Some(Tab::Music), cx))
                .into_any_element(),
            Mode::Collapsed => {
                let (rgb, text) = status_line(n);
                h_flex()
                    .id("notch-pill")
                    .size_full()
                    .px(px(14.))
                    .gap(px(8.))
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(dot(rgb))
                    .child(div().truncate().child(text))
                    .on_click(|_, _, cx| set_open(Some(Tab::Claude), cx))
                    .into_any_element()
            }
            Mode::Notice if n.sessions.notice().is_none() => match n.peek() {
                Some(a) => {
                    let id = a.id.clone();
                    h_flex()
                        .id("notch-peek")
                        .size_full()
                        .px(px(14.))
                        .gap(px(10.))
                        .items_center()
                        .child(dot(n.accent))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().child(a.title))
                                .when_some(a.subtitle, |d, s| d.child(div().truncate().text_size(px(12.)).text_color(pal.text_secondary().hsla()).child(s))),
                        )
                        .child(div().id("notch-peek-dismiss").px(px(8.)).cursor_pointer().child("×").on_click(move |_, _, cx| {
                            let id = id.clone();
                            update(cx, move |n| {
                                n.live.alerts.remove(&id);
                            })
                        }))
                        .into_any_element()
                }
                None => div().into_any_element(),
            },
            Mode::Notice => {
                let (sid, s) = n.sessions.notice().map(|(k, s)| (k.to_owned(), s.clone())).unzip();
                let private = n.private();
                let name = if private { None } else { s.and_then(|s| s.name) };
                h_flex()
                    .id("notch-notice")
                    .size_full()
                    .px(px(14.))
                    .gap(px(10.))
                    .items_center()
                    .cursor_pointer()
                    .on_click(|_, _, cx| set_open(Some(Tab::Claude), cx))
                    .child(dot(AMBER))
                    .child(
                        v_flex()
                            .flex_1()
                            .child(div().truncate().child(t!("Claude Code onay bekliyor")))
                            .child(div().truncate().text_size(px(12.)).text_color(pal.text_secondary().hsla()).child(match name {
                                Some(n) => format!("{n} · {}", t!("Onay terminalde verilir.")),
                                None => t!("Onay terminalde verilir.").to_string(),
                            })),
                    )
                    .child(div().id("notch-dismiss").px(px(8.)).cursor_pointer().child("×").on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let sid = sid.clone();
                        update(cx, move |n| {
                            if let Some(sid) = sid {
                                n.sessions.dismiss(&sid);
                            }
                        })
                    }))
                    .into_any_element()
            }
            Mode::Approval => match n.approvals().first() {
                Some(a) => div().size_full().p(px(12.)).child(approval_card(n, a, pal)).into_any_element(),
                None => div().into_any_element(),
            },
            Mode::Expanded(tab) => expanded(n, tab, pal, cx).into_any_element(),
        };
        root.child(body)
    }
}
