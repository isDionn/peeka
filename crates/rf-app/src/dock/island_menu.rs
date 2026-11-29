//! The dock's menu for a right click on an island (first the right island's; then, a Discord request of 2026-11-28, the empty glass of
//! the middle and the left one too: "the dock's quick operations ... instead of having to open the settings (such as adjusting the
//! auto-hide, fixing the icon position)"): what a right click on it offers (a Discord request, 2026-11-28: the input language "TUR" should be
//! hideable from the island's own right-click menu, and a right click on it should offer that too).
//!
//! WHERE THE CLICK WAS decides the rows ([`items`]), as on Windows' taskbar, where the empty bar, the clock and each symbol have
//! their own menu:
//! * the empty glass: Task Manager and "Masaüstünü göster" (with its shortcut, a double click on the empty glass), which of the
//!   island's own symbols are shown (ticks), the "Show desktop" strip and the tray's two layouts (ticks), and the dock's settings;
//! * one of the island's own symbols: the Windows Settings page it belongs to and "hide this symbol" (the volume symbol keeps its own
//!   right click, the list of output devices, and has no menu);
//! * the clock: the date and time settings; the bell: the notification settings.
//!
//! A hidden symbol comes back from the empty glass's menu, so hiding one never needs a trip to the Settings window.
//!
//! THE WINDOW is the app menu's kind (`app_menu.rs`): made at the first right click and kept hidden afterwards, shown above the click
//! on glass, activated (arrows, Home, End, Enter, Escape), put away on Escape, a click outside, another window in front, a full-screen
//! application or a changed layout, and when a row was chosen.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_win::dock::layout::Rect;
use rf_win::dock::panel::{self as geo, CloseCause};
use rf_win::dock::preview as place;
use rf_win::dock::status_order::{self, Status};

use super::backdrop::IslandGlass;
use super::host::{self, MonId};
use super::popup_win;
use crate::glass_watch::{self, PopupGlass};
use crate::settings::DockMagnify;
use crate::t;

pub const WIDTH: f32 = 268.0;
const ROW_H: f32 = 32.0;
const HEADER_H: f32 = 26.0;
const SEPARATOR_H: f32 = 9.0;
const PAD: f32 = 6.0;

/// How often an open menu looks at the foreground and the mouse (the app menu's rate).
const WATCH_EVERY: Duration = Duration::from_millis(50);

// ---------------------------------------------------------------- the rows (pure)

/// What the right click was on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The glass between and around the controls (or the "Show desktop" strip).
    Glass,
    Status(Status),
    Clock,
    Bell,
}

/// A page of Windows' Settings (or Windows Security) a row opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Language,
    Network,
    Power,
    Security,
    DateTime,
    Notifications,
}

impl Page {
    pub fn uri(self) -> &'static str {
        match self {
            Page::Language => "ms-settings:regionlanguage",
            Page::Network => "ms-settings:network",
            Page::Power => "ms-settings:powersleep",
            Page::Security => "windowsdefender:",
            Page::DateTime => "ms-settings:dateandtime",
            Page::Notifications => "ms-settings:notifications",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    TaskManager,
    /// Minimizes every window (again: brings them back); its shortcut, a double click on the empty glass, is written beside it.
    ShowDesktop,
    /// One of the island's own symbols, ticked while it is shown.
    Shown(Status),
    /// The "Show desktop" strip after the bell, ticked while it is there.
    DesktopStrip,
    TrayCompact,
    TrayTwoRows,
    /// The dock's quick switches, ticked while on: hide it until the pointer comes, keep the icons where they are (no drag moves
    /// them), the apps' names under their icons.
    AutoHide,
    LockIcons,
    Labels,
    /// How much the icons grow under the pointer: the one chosen is ticked.
    Magnify(DockMagnify),
    DockSettings,
    /// rustyfiles ends: the main app, the dock, DirectLook (issue 410). Only while Explorer runs: without it the dock is the taskbar.
    Quit,
    Page(Page),
    Hide(Status),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Row(Row),
    /// A title over a group of ticks.
    Header(Head),
    Separator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Dock,
    Magnify,
    Symbols,
}

/// The Settings page of one of the island's own symbols (none for safe removal and the volume: the click opens their panel).
pub fn page_of(s: Status) -> Option<Page> {
    match s {
        Status::Language => Some(Page::Language),
        Status::Network => Some(Page::Network),
        Status::Battery => Some(Page::Power),
        Status::Security => Some(Page::Security),
        Status::Eject | Status::Volume => None,
    }
}

/// The symbols this PC can show, in the usual order: the input language only with two keyboard layouts or more, the battery only
/// on a PC that has one. Pure.
pub fn offered(languages: bool, battery: bool) -> Vec<Status> {
    Status::ALL.into_iter().filter(|s| match s {
        Status::Language => languages,
        Status::Battery => battery,
        _ => true,
    }).collect()
}

/// The menu for a right click on `spot` of the `right` island or another. `home`: the primary monitor's island (the only right
/// island with the symbols, the tray and the strip); `offered`: the symbols this PC can show; `tray`: the island has a tray strip.
/// Every island's empty glass has the dock's quick switches; the right island's has its own groups after them. Pure.
pub fn items(spot: Spot, right: bool, home: bool, offered: &[Status], tray: bool) -> Vec<Item> {
    let mut v = Vec::new();
    match spot {
        Spot::Status(s) => {
            if let Some(p) = page_of(s) {
                v.push(Item::Row(Row::Page(p)));
            }
            v.push(Item::Row(Row::Hide(s)));
        }
        Spot::Clock => v.push(Item::Row(Row::Page(Page::DateTime))),
        Spot::Bell => v.push(Item::Row(Row::Page(Page::Notifications))),
        Spot::Glass => {
            v.push(Item::Row(Row::TaskManager));
            v.push(Item::Row(Row::ShowDesktop));
            v.push(Item::Separator);
            v.push(Item::Header(Head::Dock));
            v.extend([Row::AutoHide, Row::LockIcons, Row::Labels].map(Item::Row));
            v.push(Item::Separator);
            v.push(Item::Header(Head::Magnify));
            v.extend([DockMagnify::Off, DockMagnify::Subtle, DockMagnify::Full].map(|m| Item::Row(Row::Magnify(m))));
            if right && home && !offered.is_empty() {
                v.push(Item::Separator);
                v.push(Item::Header(Head::Symbols));
                v.extend(offered.iter().map(|s| Item::Row(Row::Shown(*s))));
            }
            if right && home {
                v.push(Item::Separator);
                v.push(Item::Row(Row::DesktopStrip));
                if tray {
                    v.push(Item::Row(Row::TrayCompact));
                    v.push(Item::Row(Row::TrayTwoRows));
                }
            }
        }
    }
    v.push(Item::Separator);
    v.push(Item::Row(Row::DockSettings));
    v
}

/// The menu's height, logical px.
pub fn height(items: &[Item]) -> f32 {
    2.0 * PAD
        + items
            .iter()
            .map(|i| match i {
                Item::Row(_) => ROW_H,
                Item::Header(_) => HEADER_H,
                Item::Separator => SEPARATOR_H,
            })
            .sum::<f32>()
}

/// The highlighted row after a step of `by` rows (wrapping), from `now` (`None`: from before the first or after the last). Pure.
pub fn step(items: &[Item], now: Option<Row>, by: i32) -> Option<Row> {
    let rows: Vec<Row> = items.iter().filter_map(|i| if let Item::Row(r) = i { Some(*r) } else { None }).collect();
    if rows.is_empty() {
        return None;
    }
    let n = rows.len() as i32;
    let at = now.and_then(|r| rows.iter().position(|x| *x == r)).map(|i| i as i32);
    let next = match at {
        Some(i) => (i + by).rem_euclid(n),
        None if by >= 0 => 0,
        None => n - 1,
    };
    Some(rows[next as usize])
}

// ---------------------------------------------------------------- opening and closing

/// What a right click asks for.
pub struct MenuRequest {
    /// The island that was clicked (the menu stands above its glass).
    pub kind: host::Kind,
    pub spot: Spot,
    pub mon: MonId,
    pub offered: Vec<Status>,
    pub tray: bool,
    /// The click, device px, screen coordinates (the menu stands above it).
    pub anchor_x: f32,
    /// The island's glass (its tone is the menu's).
    pub glass: Rc<RefCell<IslandGlass>>,
}

struct Made {
    handle: WindowHandle<MenuView>,
    hwnd: isize,
    window: WindowId,
}

#[derive(Default)]
struct MenuHost {
    made: Option<Made>,
    open: bool,
    serial: u64,
    rect: Rect,
    /// The scale, the work area and the island's glass top the menu was placed from.
    basis: Option<(f32, Rect, i32)>,
    mon: Option<MonId>,
    kind: Option<host::Kind>,
    opened_at: Option<Instant>,
    been_front: bool,
    mouse_was_down: bool,
    watcher: Option<Task<()>>,
}

impl Global for MenuHost {}

fn host_g(cx: &mut App) -> &mut MenuHost {
    if !cx.has_global::<MenuHost>() {
        cx.set_global(MenuHost::default());
    }
    cx.global_mut::<MenuHost>()
}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<MenuHost>().is_some_and(|h| h.open)
}

/// Whether the menu is open for a right click on the `kind` island.
pub fn is_open_on(kind: host::Kind, cx: &App) -> bool {
    cx.try_global::<MenuHost>().is_some_and(|h| h.open && h.kind == Some(kind))
}

pub fn window_ids(cx: &App) -> Vec<WindowId> {
    cx.try_global::<MenuHost>().and_then(|h| h.made.as_ref().map(|m| m.window)).into_iter().collect()
}

/// The dock ends: the window goes with it.
pub fn shutdown(cx: &mut App) {
    if !cx.has_global::<MenuHost>() {
        return;
    }
    let host = cx.remove_global::<MenuHost>();
    if let Some(m) = host.made {
        let _ = m.handle.update(cx, |v, window, cx| {
            v.on_hidden(cx);
            window.remove_window();
        });
    }
}

/// Opens the menu (or moves the open one). Safe from a click handler: the work is done from the message loop.
pub fn open(req: MenuRequest, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.update(|cx| open_now(req, cx));
    })
    .detach();
}

/// What the menu is placed from: the island's monitor's scale and work area and the island's glass.
fn basis_of(mon: MonId, kind: host::Kind, cx: &App) -> Option<(f32, Rect, i32)> {
    let (scale, work) = host::monitor_work(cx)?;
    let glass = host::current_glass_rect_on(mon, kind, cx)?;
    Some((scale, work, glass.top))
}

fn on_window_close(cx: &mut App) {
    close(CloseCause::WindowClose, cx);
}

fn open_now(req: MenuRequest, cx: &mut App) {
    if host::is_fullscreen(cx) {
        return;
    }
    // (the pop-ups work on the monitor that was clicked)
    host::set_active(req.mon, cx);
    let Some((scale, work, glass_top)) = basis_of(req.mon, req.kind, cx) else { return };
    let made = cx.try_global::<MenuHost>().and_then(|h| h.made.as_ref().map(|m| (m.handle, m.hwnd)));
    let (handle, hwnd) = match made {
        Some(m) => m,
        None => {
            let Some((_, _, near)) = popup_win::anchor_basis(cx) else { return };
            let display = cx.primary_display().map(|d| d.id());
            let isl = req.glass.clone();
            let Some(handle) = popup_win::open_hidden((WIDTH, 200.0), display, near, scale, on_window_close, move |window, cx| MenuView::new(isl, window, cx), cx) else {
                log::warn!("dock: cannot make the right island's menu window");
                return;
            };
            let Some(hwnd) = handle.update(cx, |_, window, _| crate::look::window::hwnd_of(window)).ok().filter(|h| *h != 0) else { return };
            host_g(cx).made = Some(Made { handle, hwnd, window: handle.window_id() });
            (handle, hwnd)
        }
    };
    let dark = req.glass.borrow().dark();
    let serial = {
        let p = host_g(cx);
        p.serial += 1;
        p.open = true;
        p.opened_at = Some(Instant::now());
        p.been_front = false;
        p.mouse_was_down = geo::any_button_down();
        p.basis = Some((scale, work, glass_top));
        p.mon = Some(req.mon);
        p.kind = Some(req.kind);
        p.serial
    };
    let mut items = items(req.spot, req.kind == host::Kind::Right, req.mon.is_home(), &req.offered, req.tray);
    if req.spot == Spot::Glass && rf_win::engine_guard::shell_present() {
        items.push(Item::Row(Row::Quit));
    }
    let h = height(&items);
    let _ = handle.update(cx, |v, _, cx| v.on_open(items, req.glass.clone(), cx));
    let rect = place::above_icon(req.anchor_x.round() as i32, glass_top, (WIDTH, h), scale, host::size_on(req.mon, cx), work);
    host_g(cx).rect = rect;
    cx.spawn(async move |cx| {
        rf_win::window::set_dark_mode(hwnd, dark);
        geo::show_at(hwnd, rect);
        rf_win::window::bring_to_front_quietly(hwnd);
        cx.update(|cx| {
            let _ = handle.update(cx, |v, window, cx| v.on_shown(dark, window, cx));
        });
    })
    .detach();
    let watcher = cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(WATCH_EVERY).await;
            if !cx.update(|cx| watch_once(serial, cx)) {
                break;
            }
        }
    });
    host_g(cx).watcher = Some(watcher);
}

/// One look of the open menu at the foreground and the mouse. False when this watch is over.
fn watch_once(serial: u64, cx: &mut App) -> bool {
    let Some(h) = cx.try_global::<MenuHost>() else { return false };
    let (Some(made), true) = (h.made.as_ref(), h.open && h.serial == serial) else { return false };
    let hwnd = made.hwnd;
    let (rect, opened_at, been_front, was_down, then, mon, kind) = (h.rect, h.opened_at, h.been_front, h.mouse_was_down, h.basis, h.mon, h.kind);
    if host::is_fullscreen(cx) {
        close(CloseCause::FullScreen, cx);
        return false;
    }
    if then.is_some() && mon.zip(kind).and_then(|(m, k)| basis_of(m, k, cx)) != then {
        close(CloseCause::LayoutChanged, cx);
        return false;
    }
    let fg = rf_win::dock::foreground_root();
    let front = fg == hwnd;
    let down = geo::any_button_down();
    let outside = geo::cursor().is_some_and(|c| geo::outside_click(was_down, down, c, rect, Rect::default()));
    {
        let h = cx.global_mut::<MenuHost>();
        h.been_front |= front;
        h.mouse_was_down = down;
    }
    if outside {
        close(CloseCause::ClickOutside, cx);
        return false;
    }
    let since = opened_at.map_or(0, |t| t.elapsed().as_millis() as u64);
    if geo::lost_foreground(hwnd, fg, been_front || front, since) {
        close(CloseCause::ForegroundLost, cx);
        return false;
    }
    true
}

/// Puts the menu away (eased out, then hidden). Does nothing when none is open.
pub fn close(cause: CloseCause, cx: &mut App) {
    let Some(h) = cx.try_global::<MenuHost>() else { return };
    let (true, Some(made)) = (h.open, h.made.as_ref()) else { return };
    let (hwnd, handle) = (made.hwnd, made.handle);
    let animate = crate::settings::animations();
    {
        let h = cx.global_mut::<MenuHost>();
        h.open = false;
        h.serial += 1;
        h.watcher = None;
    }
    let _ = handle.update(cx, |v, _, cx| v.on_close(cx));
    // (the window that had the keyboard is not taken back here: the menu was opened by a click on the dock, which kept it)
    let _ = cause;
    cx.spawn(async move |cx| {
        if animate {
            cx.background_executor().timer(Duration::from_millis(u64::from(geo::ANIM_MS) + 20)).await;
        }
        if cx.update(|cx| is_open(cx)) {
            return;
        }
        geo::hide(hwnd);
        cx.update(|cx| {
            let _ = handle.update(cx, |v, _, cx| v.on_hidden(cx));
        });
    })
    .detach();
}

// ---------------------------------------------------------------- the view

pub struct MenuView {
    island: Rc<RefCell<IslandGlass>>,
    hwnd: isize,
    popup: Option<PopupGlass>,
    _watch: Option<Task<()>>,
    shown: bool,
    closing: bool,
    anim: Option<(Instant, bool)>,
    focus: FocusHandle,
    items: Vec<Item>,
    hot: Option<Row>,
}

impl MenuView {
    fn new(island: Rc<RefCell<IslandGlass>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        MenuView {
            island,
            hwnd: crate::look::window::hwnd_of(window),
            popup: None,
            _watch: None,
            shown: false,
            closing: false,
            anim: None,
            focus: cx.focus_handle(),
            items: Vec::new(),
            hot: None,
        }
    }

    fn on_open(&mut self, items: Vec<Item>, island: Rc<RefCell<IslandGlass>>, cx: &mut Context<Self>) {
        self.items = items;
        self.island = island;
        self.hot = None;
        self.shown = true;
        self.closing = false;
        self.anim = Some((Instant::now(), true));
        cx.notify();
    }

    fn on_shown(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup.is_none() && self.shown {
            self.popup = Some(PopupGlass::start_panel(self.hwnd, dark));
            self._watch = Some(glass_watch::watch(cx, |this: &mut Self| this.popup.as_mut()));
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn on_close(&mut self, cx: &mut Context<Self>) {
        self.closing = true;
        self.anim = Some((Instant::now(), false));
        cx.notify();
    }

    fn on_hidden(&mut self, cx: &mut Context<Self>) {
        self.shown = false;
        self.closing = false;
        self.anim = None;
        self.popup = None;
        self._watch = None;
        self.items.clear();
        self.hot = None;
        cx.notify();
    }

    fn live(&self) -> bool {
        self.shown && !self.closing
    }

    fn hover(&mut self, row: Row, on: bool, cx: &mut Context<Self>) {
        if on {
            self.hot = Some(row);
        } else if self.hot == Some(row) {
            self.hot = None;
        } else {
            return;
        }
        cx.notify();
    }

    /// A row was chosen: do it, and put the menu away.
    fn choose(&mut self, row: Row, cx: &mut Context<Self>) {
        if !self.live() {
            return;
        }
        match row {
            Row::TaskManager => super::actions::open_task_manager(),
            Row::ShowDesktop => {
                // (after the menu is away: it is in front now, and the windows are counted as they are when it is gone)
                cx.spawn(async move |_, cx| {
                    cx.background_executor().timer(Duration::from_millis(u64::from(geo::ANIM_MS) + 60)).await;
                    crate::shell::keylayer::toggle_show_desktop();
                })
                .detach();
            }
            Row::Shown(s) => {
                let show = !shown(s, cx);
                crate::settings::update(cx, move |st| st.dock_status_hidden = status_order::with_hidden(&st.dock_status_hidden, s, show));
            }
            Row::Hide(s) => crate::settings::update(cx, move |st| st.dock_status_hidden = status_order::with_hidden(&st.dock_status_hidden, s, false)),
            Row::DesktopStrip => crate::settings::update(cx, |st| st.dock_show_desktop = !st.dock_show_desktop),
            Row::TrayCompact => crate::settings::update(cx, |st| st.dock_tray_compact = !st.dock_tray_compact),
            Row::TrayTwoRows => crate::settings::update(cx, |st| st.dock_tray_two_rows = !st.dock_tray_two_rows),
            Row::AutoHide => crate::settings::update(cx, |st| st.dock_autohide = !st.dock_autohide),
            Row::LockIcons => crate::settings::update(cx, |st| st.dock_lock_icons = !st.dock_lock_icons),
            Row::Labels => crate::settings::update(cx, |st| st.dock_labels = !st.dock_labels),
            Row::Magnify(m) => crate::settings::update(cx, move |st| st.dock_magnify = m),
            Row::DockSettings => {
                rf_win::look::win::allow_any_foreground();
                super::actions::run_rustyfiles(vec!["--settings=dock".to_string()]);
            }
            Row::Page(p) => super::panel_parts::open_uri(p.uri()),
            Row::Quit => {
                // the main app ends everything (`background::quit_all`); with no main app running the dock ends itself
                std::thread::spawn(|| {
                    if !crate::search_pipe::ask_quit() {
                        super::control::stop_now();
                    }
                });
            }
        }
        self.closing = true;
        cx.defer(|cx| close(CloseCause::Chosen, cx));
    }

    fn key(&mut self, key: &str, shift: bool, cx: &mut Context<Self>) {
        if !self.live() {
            return;
        }
        match key {
            "escape" => {
                self.closing = true;
                cx.defer(|cx| close(CloseCause::Escape, cx));
                return;
            }
            "enter" | "space" => {
                if let Some(r) = self.hot {
                    self.choose(r, cx);
                }
                return;
            }
            "down" => self.hot = step(&self.items, self.hot, 1),
            "up" => self.hot = step(&self.items, self.hot, -1),
            "tab" => self.hot = step(&self.items, self.hot, if shift { -1 } else { 1 }),
            "home" => self.hot = step(&self.items, None, 1),
            "end" => self.hot = step(&self.items, None, -1),
            _ => return,
        }
        cx.notify();
    }
}

/// Whether one of the island's own symbols is shown now (not hidden in the settings).
fn shown(s: Status, cx: &App) -> bool {
    cx.try_global::<crate::settings::Settings>().is_none_or(|st| !status_order::is_hidden(&st.dock_status_hidden, s))
}

/// The tick of a tick row: `None` for a row that has none.
fn ticked(row: Row, cx: &App) -> Option<bool> {
    let st = cx.try_global::<crate::settings::Settings>();
    match row {
        Row::Shown(s) => Some(shown(s, cx)),
        Row::DesktopStrip => Some(st.is_some_and(|s| s.dock_show_desktop)),
        Row::TrayCompact => Some(st.is_some_and(|s| s.dock_tray_compact)),
        Row::TrayTwoRows => Some(st.is_some_and(|s| s.dock_tray_two_rows)),
        Row::AutoHide => Some(st.is_some_and(|s| s.dock_autohide)),
        Row::LockIcons => Some(st.is_some_and(|s| s.dock_lock_icons)),
        Row::Labels => Some(st.is_some_and(|s| s.dock_labels)),
        Row::Magnify(m) => Some(st.is_some_and(|s| s.dock_magnify == m)),
        _ => None,
    }
}

/// A row's glyph, its text and the shortcut written at its right end.
fn label(row: Row) -> (Option<L>, String, Option<&'static str>) {
    match row {
        Row::TaskManager => (Some(L::Activity), t!("Görev Yöneticisi").to_string(), None),
        Row::ShowDesktop => (Some(L::Monitor), t!("Masaüstünü göster").to_string(), Some(t!("Çift tık"))),
        Row::Shown(s) => (None, super::status_card::name(s).to_string(), None),
        Row::DesktopStrip => (None, t!("Masaüstünü göster şeridi").to_string(), None),
        Row::TrayCompact => (None, t!("Sıkışık tepsi").to_string(), None),
        Row::TrayTwoRows => (None, t!("Tepsi iki satırda").to_string(), None),
        Row::AutoHide => (None, t!("Dock'u otomatik gizle").to_string(), None),
        Row::LockIcons => (None, t!("Simgeleri kilitle").to_string(), None),
        Row::Labels => (None, t!("İkonların altında adlar").to_string(), None),
        Row::Magnify(DockMagnify::Off) => (None, t!("Kapalı").to_string(), None),
        Row::Magnify(DockMagnify::Subtle) => (None, t!("Hafif").to_string(), None),
        Row::Magnify(DockMagnify::Full) => (None, t!("Tam").to_string(), None),
        Row::DockSettings => (Some(L::Settings), t!("Dock ayarları").to_string(), None),
        Row::Page(Page::Language) => (Some(L::Languages), t!("Dil ve klavye ayarları").to_string(), None),
        Row::Page(Page::Network) => (Some(L::Network), t!("Ağ ve İnternet ayarları").to_string(), None),
        Row::Page(Page::Power) => (Some(L::BatteryFull), t!("Güç ve pil ayarları").to_string(), None),
        Row::Page(Page::Security) => (Some(L::ShieldCheck), t!("Windows Güvenliği'ni aç").to_string(), None),
        Row::Page(Page::DateTime) => (Some(L::Clock), t!("Tarih ve saat ayarları").to_string(), None),
        Row::Page(Page::Notifications) => (Some(L::Bell), t!("Bildirim ayarları").to_string(), None),
        Row::Hide(_) => (Some(L::EyeOff), t!("Bu simgeyi gizle").to_string(), None),
        Row::Quit => (Some(L::LogOut), t!("Çıkış").to_string(), None),
    }
}

impl Render for MenuView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.shown || self.items.is_empty() {
            return div().size_full().into_any_element();
        }
        let (pal, _) = host::frame_palette(&self.island, window);
        let dark = pal.mix < 0.5;
        let fill = glass_watch::panel_fill(dark, self.popup.as_ref().is_none_or(|g| g.fallback()));
        let frame = match self.anim {
            Some((t, opening)) => geo::frame(t.elapsed().as_millis() as u32, opening, crate::settings::animations()),
            None => geo::Frame { opacity: 1.0, drop_px: 0.0, done: true },
        };
        if !frame.done {
            window.request_animation_frame();
        }
        let (hover, text, secondary, line) = (pal.hover_fill().hsla(), pal.text().hsla(), pal.text_secondary().hsla(), pal.separator().hsla());
        let mut column = v_flex().size_full().p(px(PAD)).opacity(frame.opacity).mt(px(frame.drop_px));
        for item in self.items.clone() {
            column = column.child(match item {
                Item::Row(row) => {
                    let (glyph, text_of, hint) = label(row);
                    let lead: AnyElement = match (ticked(row, cx), glyph) {
                        (Some(true), _) => Icon::new(L::Check).size(px(16.)).text_color(text).into_any_element(),
                        (Some(false), _) | (None, None) => div().size(px(16.)).into_any_element(),
                        (None, Some(g)) => Icon::new(g).size(px(16.)).text_color(text).into_any_element(),
                    };
                    h_flex()
                        .id(SharedString::from(format!("island-menu-{row:?}")))
                        .h(px(ROW_H))
                        .flex_shrink_0()
                        .px(px(10.))
                        .gap(px(10.))
                        .items_center()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .when(self.hot == Some(row), move |d| d.bg(hover))
                        .child(div().size(px(18.)).flex_shrink_0().flex().items_center().justify_center().child(lead))
                        .child(div().flex_1().min_w_0().truncate().child(text_of))
                        .when_some(hint, move |d, h| d.child(div().flex_shrink_0().text_xs().text_color(secondary).child(h)))
                        .on_hover(cx.listener(move |this, on: &bool, _, cx| this.hover(row, *on, cx)))
                        .on_click(cx.listener(move |this, _, _, cx| this.choose(row, cx)))
                        .into_any_element()
                }
                Item::Header(head) => div()
                    .h(px(HEADER_H))
                    .flex_shrink_0()
                    .px(px(10.))
                    .flex()
                    .items_end()
                    .pb(px(3.))
                    .text_xs()
                    .text_color(secondary)
                    .child(match head {
                        Head::Dock => t!("Dock"),
                        Head::Magnify => t!("Simge büyütme"),
                        Head::Symbols => t!("Gösterilen simgeler"),
                    })
                    .into_any_element(),
                Item::Separator => div()
                    .h(px(SEPARATOR_H))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .px(px(6.))
                    .child(div().h(px(1.)).w_full().bg(line))
                    .into_any_element(),
            });
        }
        div()
            .id("island-menu")
            .relative()
            .size_full()
            .bg(fill)
            .text_color(text)
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let key = ev.keystroke.key.as_str();
                if matches!(key, "escape" | "enter" | "space" | "down" | "up" | "tab" | "home" | "end") {
                    cx.stop_propagation();
                    this.key(key, ev.keystroke.modifiers.shift, cx);
                }
            }))
            .child(column)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{DockMagnify, Item, PAD, Page, ROW_H, Row, SEPARATOR_H, Spot, Status, height, items, offered, step};

    fn rows(items: &[Item]) -> Vec<Row> {
        items.iter().filter_map(|i| if let Item::Row(r) = i { Some(*r) } else { None }).collect()
    }

    #[test]
    fn a_symbol_offers_its_settings_page_and_to_hide_it() {
        let m = items(Spot::Status(Status::Language), true, true, &[], true);
        assert_eq!(rows(&m), [Row::Page(Page::Language), Row::Hide(Status::Language), Row::DockSettings]);
        assert_eq!(rows(&items(Spot::Status(Status::Eject), true, true, &[], true)), [Row::Hide(Status::Eject), Row::DockSettings], "safe removal has no page");
        assert_eq!(rows(&items(Spot::Clock, true, false, &[], false)), [Row::Page(Page::DateTime), Row::DockSettings]);
        assert_eq!(rows(&items(Spot::Bell, true, false, &[], false)), [Row::Page(Page::Notifications), Row::DockSettings]);
    }

    #[test]
    fn the_empty_glass_offers_the_symbols_ticks_and_brings_a_hidden_one_back() {
        let offered = offered(true, false);
        assert_eq!(offered, [Status::Eject, Status::Security, Status::Language, Status::Network, Status::Volume], "no battery on this PC");
        let m = rows(&items(Spot::Glass, true, true, &offered, true));
        assert_eq!(&m[..2], [Row::TaskManager, Row::ShowDesktop]);
        assert!(m.contains(&Row::Shown(Status::Language)));
        assert!(m.contains(&Row::TrayCompact) && m.contains(&Row::DesktopStrip));
        assert_eq!(m.last(), Some(&Row::DockSettings));
        assert!(!super::offered(false, true).contains(&Status::Language), "one keyboard layout: no language symbol to offer");
        // a secondary monitor's right island has no symbols, tray or strip, only the dock's switches
        let quick = [Row::AutoHide, Row::LockIcons, Row::Labels, Row::Magnify(DockMagnify::Off), Row::Magnify(DockMagnify::Subtle), Row::Magnify(DockMagnify::Full)];
        let plain: Vec<Row> = [Row::TaskManager, Row::ShowDesktop].into_iter().chain(quick).chain([Row::DockSettings]).collect();
        assert_eq!(rows(&items(Spot::Glass, true, false, &offered, true)), plain);
        assert!(!rows(&items(Spot::Glass, true, true, &offered, false)).contains(&Row::TrayCompact), "no tray strip: no tray rows");
        // the middle and the left island's empty glass: the dock's switches, none of the right island's own groups
        assert_eq!(rows(&items(Spot::Glass, false, true, &offered, true)), plain);
    }

    #[test]
    fn the_keys_walk_the_rows_and_skip_the_rest() {
        let m = items(Spot::Glass, true, true, &[Status::Network], false);
        assert_eq!(step(&m, None, 1), Some(Row::TaskManager));
        assert_eq!(step(&m, None, -1), Some(Row::DockSettings));
        assert_eq!(step(&m, Some(Row::ShowDesktop), 1), Some(Row::AutoHide), "over the separator and the title");
        assert_eq!(step(&m, Some(Row::Magnify(DockMagnify::Full)), 1), Some(Row::Shown(Status::Network)));
        assert_eq!(step(&m, Some(Row::DockSettings), 1), Some(Row::TaskManager), "round");
        assert_eq!(height(&[Item::Row(Row::TaskManager), Item::Separator]), 2.0 * PAD + ROW_H + SEPARATOR_H);
    }
}
