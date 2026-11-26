import { useCallback, useEffect, useRef, useState } from "react";
import { justPressed, isTextEntry } from "../lib/justPressed";
import { bridge, inTauri, type Alert, type Notice } from "../bridge";
import { useClips, useHitRects, useLock, useMirror, useMonitor, usePins, useSettings, useStatus, useWindows, useEco } from "../hooks";
import { CalendarPanel } from "./CalendarPanel";
import { ContextMenu, QuitConfirm } from "./Menus";
import { NoticeReply, NoticeToast, NotificationList, ReviewCard } from "./Notifications";
import { SetupPanel, setupDone } from "./SetupWizard";
import { Panel } from "./common";
import { SearchPanel } from "./SearchPanel";
import { WindowSwitcher } from "./WindowSwitcher";
import { SettingsPanel, type SettingsPage } from "./SettingsPanel";
import { StartPanel } from "./StartPanel";
import { StatusCard } from "./StatusCard";
import { stripKind } from "./Pano";
import { TrayList } from "./TrayList";
import "../panel-surface.css";
import { onX, sendX } from "../lib/xwin";
import { Strip, type MenuState, type PanelKind } from "./Strip";
import { STRIP_IDLE_HEIGHT, useWindowTall } from "../lib/windowTall";
import { BRAND } from "../brand";
import { useUpdateNews, WhatsNew } from "./WhatsNew";

export interface ShellInit { panel?: PanelKind | null; menu?: MenuState | null; review?: Alert | null; /** Preview: Ctrl+K opens with this text and this selected row (mockup ara1, ara2). */ query?: string; sel?: number; /** Preview: setup wizard at this step (0-based). */ setupStep?: number; /** Preview: the setup wizard opens by itself on first run (in the product, only in Tauri). */ setup?: boolean }
const SETTINGS_PAGES: (PanelKind | null)[] = ["appearance", "shortcuts", "plugins", "modules", "clipboard", "mascot", "checkup"];

/** A monitor's strip page: strip + panels hanging below it + right-click menu. The window is taller than the strip; clickable areas are reported with `data-hit`. */
export function Shell({ monitor: monitorId, init, center }: { monitor: string; init?: ShellInit; center?: React.ReactNode }) {
  const monitor = useMonitor(monitorId);
  const windows = useWindows(monitorId);
  const [pins, setPins] = usePins();
  const [status, setStatus] = useStatus();
  const settings = useSettings();
  useEco(settings?.eco ?? true, status?.battery);
  const [panel, setPanel] = useState<PanelKind | null>(init?.panel ?? null);
  const [menu, setMenu] = useState<MenuState | null>(init?.menu ?? null);
  const [review, setReview] = useState<Alert | null>(init?.review ?? null);
  const lock = useLock();
  const news = useUpdateNews(!!monitor?.primary);
  const [toast, setToast] = useState<{ n: Notice; turn?: number } | null>(null);
  const [hoverToast, setHoverToast] = useState(false);
  const [trayRight, setTrayRight] = useState(8);
  const hang = useHitRects("strip", monitorId, panel ?? (menu ? "menu" : "none"));
  // the window is short until something hangs below the bar: what hangs renders only once it is tall (`shown`, `tall`)
  const [stripHang, setStripHang] = useState(false);
  // a Windows notification opens the top-right card by itself: only on the main strip, and not when quiet (do not disturb / full screen / presenting), locked, or another panel is open
  const mirror = useMirror();
  const seenNotices = useRef<Set<string> | null>(null);
  const panelRef = useRef<PanelKind | null>(null);
  const primary = !!monitor?.primary;
  useEffect(() => {
    if (!mirror.ready) return;
    const ids = new Set(mirror.items.map((n) => n.id));
    const prev = seenNotices.current;
    seenNotices.current = ids;
    // new Windows notification: brief top-right card (6 s); not shown when quiet, locked, or another panel is open
    const fresh = prev ? mirror.items.find((n) => !n.muted && !prev.has(n.id)) : undefined;
    if (fresh && primary && !mirror.quiet && !lock.locked) setToast((t) => (t || panelRef.current !== null ? t : { n: fresh }));
  }, [mirror, primary, lock.locked]);
  useEffect(() => { if (panel !== null || lock.locked) setToast(null); }, [panel, lock.locked]); // locking also closes an open notification card
  // newly copied plain text: no copy-strip peek shows for it, so "Copied" appears below the strip for 1.6 s (R2-O1). Images, files and links
  // have their peek ("Link copied", over which this note sat); passwords show nothing.
  const clips = useClips();
  const seenClips = useRef<Set<string> | null>(null);
  const [clipNote, setClipNote] = useState(false);
  const noteTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => {
    const prev = seenClips.current;
    seenClips.current = new Set(clips.map((c) => c.id));
    const now = bridge.now().getTime();
    if (prev && primary && clips.some((c) => !prev.has(c.id) && c.kind !== "password" && !stripKind(c) && now - c.createdAt < 5000)) {
      setClipNote(true);
      clearTimeout(noteTimer.current);
      noteTimer.current = setTimeout(() => setClipNote(false), 1600);
    }
  }, [clips, primary]);
  useEffect(() => () => clearTimeout(noteTimer.current), []);
  useEffect(() => {
    if (!toast || toast.turn !== undefined || hoverToast) return; // the draft view doesn't close by itself
    const t = setTimeout(() => setToast(null), 6000);
    return () => clearTimeout(t);
  }, [toast, hoverToast]);
  useEffect(() => {
    if (!toast) return;
    const k = (e: KeyboardEvent) => { if (e.key === "Escape") setToast(null); };
    document.addEventListener("keydown", k);
    return () => document.removeEventListener("keydown", k);
  }, [toast]);
  // the gear on the island page: Settings › Modules
  useEffect(() => onX((m) => { if (m.t === "open-panel" && primary) setPanel(m.panel); }), [primary]);
  // setup wizard on first run (only in the real app or when a preview asks; once)
  // The island page's welcome card comes first; when it closes (Skip / Start / Esc) the wizard opens. If the island doesn't answer (2 s), don't wait.
  const [welcome, setWelcome] = useState<boolean | null>(null);
  useEffect(() => {
    const off = onX((m) => { if (m.t === "welcome") setWelcome(m.open); });
    sendX({ t: "welcome?" });
    const t = setTimeout(() => setWelcome((w) => w ?? false), 2000);
    return () => { off(); clearTimeout(t); };
  }, []);
  const setupAsked = useRef(false);
  useEffect(() => { if (primary && welcome === false && !setupAsked.current && (inTauri || init?.setup) && !setupDone()) { setupAsked.current = true; setPanel((p) => p ?? "setup"); } }, [primary, init?.setup, welcome]);
  // the island window shows the short label in the strip center ("say it once"): tell it which panel is open
  panelRef.current = panel;
  // one mascot on screen: the island's strip ghost steps aside only while a panel really shows its own ghost (the empty Notifications board)
  const [notifEmpty, setNotifEmpty] = useState(false);
  const ghost = !!monitor?.primary && panel === "notif" && notifEmpty;
  useEffect(() => { if (monitor?.primary) sendX({ t: "ghost", on: ghost }); }, [ghost, monitor?.primary]);
  useEffect(() => { if (monitor?.primary) sendX({ t: "panel", panel: panel === "search" ? "search" : SETTINGS_PAGES.includes(panel) ? "settings" : panel === "status" || panel === "start" || panel === "cleanup" || panel === "notif" ? panel : null }); if (monitor?.primary && panel) sendX({ t: "panel-open", panel }); }, [panel, monitor?.primary]);
  useEffect(() => {
    if (panel !== "tray") return;
    const el = document.querySelector('[data-panel-trigger="tray"]'); // the panel sits under the arrow, right edges aligned
    if (el) setTrayRight(Math.max(8, Math.round(window.innerWidth - el.getBoundingClientRect().right)));
  }, [panel, monitor]);

  // while Search is open or focus is in a text field (the Start box, Settings) the strip window keeps focus; afterwards it hands it back to the previous app (ADR-0062 §1)
  const [inText, setInText] = useState(false);
  useEffect(() => {
    const fin = (e: FocusEvent) => { if (isTextEntry(e.target)) setInText(true); };
    const fout = (e: FocusEvent) => { if (!isTextEntry(e.relatedTarget)) setInText(false); };
    document.addEventListener("focusin", fin);
    document.addEventListener("focusout", fout);
    return () => { document.removeEventListener("focusin", fin); document.removeEventListener("focusout", fout); };
  }, []);
  // Start too: its box is focused on open, but an unfocused window fires no focusin, so Win + typing would go nowhere
  const searching = panel === "search" || panel === "start" || panel === "tray" || (inText && panel !== null); // a hidden field that kept focus in a closed panel doesn't count
  useEffect(() => {
    if (!searching) return;
    const arg = { label: `strip-${monitorId}` };
    bridge.call("typing_focus", { ...arg, on: true }).catch(() => undefined);
    return () => { bridge.call("typing_focus", { ...arg, on: false }).catch(() => undefined); };
  }, [searching, monitorId]);

  const closeAll = useCallback(() => { setPanel(null); setMenu(null); }, []);
  // locked: Start and Search would show app, file and user names, so they stay shut (owner rule: lock shows no content)
  const lockedRef = useRef(lock.locked);
  lockedRef.current = lock.locked;
  // Alt+Q shows the window switcher in Search's panel, so it inherits Search's focus and lock rules
  const [switching, setSwitching] = useState(false);
  const switchingRef = useRef(switching);
  switchingRef.current = switching;
  const toggle = useCallback((k: PanelKind, windows = false) => {
    setMenu(null);
    if (lockedRef.current && (k === "start" || k === "search")) return;
    const swap = k === "search" && switchingRef.current !== windows; // the other key, same panel: swap its content
    if (k === "search") setSwitching(windows);
    setPanel((p) => (p === k && !swap ? null : k));
  }, []);
  useEffect(() => { if (lock.locked) setPanel((p) => (p === "start" || p === "search" ? null : p)); }, [lock.locked]);

  useEffect(() => {
    const down = (e: PointerEvent) => { if (!(e.target as HTMLElement).closest("[data-panel],.context,[data-panel-trigger]")) closeAll(); };
    document.addEventListener("pointerdown", down);
    const onBlur = () => { setMenu(null); setPanel((p) => (p === "setup" ? p : null)); }; // switching to another window closes panels; the setup wizard hands off to Windows via "Open settings" and stays open (O8)
    const onWinBlur = () => { if (!justPressed()) onBlur(); }; // handing focus back after a click doesn't close the panel
    // Shift+F10 / Menu key: the Peeka menu (lock, quit, restore taskbar) from any strip button. App tabs open their own menu via the native contextmenu event (F-06)
    const strip = (e: KeyboardEvent) => {
      if (!(e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) return;
      const t = e.target as HTMLElement;
      if (!t.closest("header.bar") || t.closest(".pin,.tabA")) return;
      e.preventDefault();
      setPanel(null);
      setMenu({ kind: "strip", x: t.getBoundingClientRect().left });
    };
    document.addEventListener("keydown", strip);
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape" && !e.defaultPrevented) closeAll(); }; // one Esc closes the top panel even if focus has left it
    window.addEventListener("blur", onWinBlur);
    document.addEventListener("keydown", esc);
    const off = bridge.on("shortcut", (e) => { if (e.monitor !== monitorId) return; if (e.name === "search" || e.name === "start") toggle(e.name); else if (e.name === "switcher") toggle("search", true); else if (e.name === "settings") { setMenu(null); setPanel("appearance"); } });
    // in the real window, clicks outside (another app, the island, the other strip) never reach this page and the strip doesn't get focus: Rust reports them and they close like a blur
    const offPress = bridge.on("notch://outside_press", (m) => { if (m !== monitorId) onBlur(); });
    return () => { document.removeEventListener("pointerdown", down); window.removeEventListener("blur", onWinBlur); document.removeEventListener("keydown", esc); document.removeEventListener("keydown", strip); off.then((f) => f()); offPress.then((f) => f()); };
  }, [closeAll, toggle, monitorId]);

  const reorder = (ids: string[]) => {
    setPins((cur) => ids.map((id) => cur.find((p) => p.appId === id)!).filter(Boolean));
    bridge.call("set_pins", { appIds: ids }).then(setPins);
  };
  const tall = useWindowTall(panel !== null || !!menu || !!toast || clipNote || stripHang, hang, STRIP_IDLE_HEIGHT);
  const shown = tall ? panel : null;
  if (!monitor) return null;
  const close = () => setPanel(null);
  const glow = monitor.primary ? monitor.id : undefined; // the strip draws the Drift glow on the primary only; its panels continue it

  return (
    <>
      <Strip monitor={monitor} windows={windows} pins={pins} status={status} news={news?.version} openPanel={shown} tall={tall} onHang={setStripHang} onPanel={toggle} onMenu={(m) => { setPanel(null); setMenu(m); }} onReorder={reorder} center={center} />
      <Panel glow={glow} side="left" width={600} label="Start" dataKind="start" open={shown === "start"} onClose={close}>
        <StartPanel monitor={monitor} pins={pins} onClose={close} onSettings={() => setPanel("appearance")} />
      </Panel>
      {monitor.primary && (
        <Panel glow={glow} side="right" width={360} label="Status" dataKind="status" open={shown === "status"} onClose={close}>
          {status && <StatusCard monitor={monitor} status={status} setStatus={setStatus} />}
        </Panel>
      )}
      {monitor.primary && (
        <Panel glow={glow} side="right" width={188} offset={trayRight} label="Hidden icons" dataKind="tray" open={shown === "tray"} onClose={close}>
          <TrayList monitor={monitor.id} onClose={close} />
        </Panel>
      )}
      {news && (
        <Panel glow={glow} side="right" width={360} label="What's new" dataKind="news" open={shown === "news"} onClose={close}>
          <WhatsNew news={news} onClose={close} />
        </Panel>
      )}
      <Panel glow={glow} side="right" width={360} label="Calendar" dataKind="calendar" open={shown === "calendar"} onClose={close}>
        <CalendarPanel />
      </Panel>
      <Panel glow={glow} side="right" width={400} label="Notifications" dataKind="notif" open={shown === "notif"} onClose={close}>
        <NotificationList onReview={(a) => { setReview(a); setPanel("cleanup"); }} onClose={close} onEmpty={setNotifEmpty} />
      </Panel>
      <Panel glow={glow} side="center" width={520} amb="#FF9F0A" label="Cleanup approval" dataKind="cleanup" open={shown === "cleanup" && !!review} onClose={close}>
        {review && <ReviewCard alert={review} onClose={close} />}
      </Panel>
      <Panel glow={glow} side="center" width={640} label="Search" dataKind="search" open={shown === "search"} onClose={close}>
        {switching ? <WindowSwitcher onClose={close} /> : <SearchPanel onClose={close} initialQuery={init?.query} initialSel={init?.sel} />}
      </Panel>
      <Panel glow={glow} side="center" width={780} label={`${BRAND.productName} settings`} dataKind="settings" open={SETTINGS_PAGES.includes(shown)} onClose={close}>
        {settings && <SettingsPanel page={panel === "shortcuts" || panel === "plugins" || panel === "modules" || panel === "clipboard" || panel === "mascot" || panel === "checkup" ? panel : "appearance"} onPage={(p: SettingsPage) => setPanel(p)} settings={settings} onQuit={() => setPanel("quit")} window={`strip-${monitorId}`} open={SETTINGS_PAGES.includes(shown)} />}
      </Panel>
      <Panel glow={glow} side="center" width={400} label={`Quit ${BRAND.productName}`} dataKind="quit" open={shown === "quit"} onClose={close}>
        <QuitConfirm onCancel={close} />
      </Panel>
      <SetupPanel open={shown === "setup"} onClose={close} startStep={init?.setupStep} />
      {clipNote && tall && panel === null && <div className="clipNote" data-paint role="status">Copied</div>}
      {toast && tall && (
        <div style={{ display: "contents" }} onPointerEnter={() => setHoverToast(true)} onPointerLeave={() => setHoverToast(false)}>
          {toast.turn === undefined
            ? <NoticeToast n={toast.n} onClose={() => setToast(null)} onAsk={(turn) => setToast({ n: toast.n, turn })} />
            : <NoticeReply n={toast.n} turn={toast.turn} onClose={() => setToast(null)} />}
        </div>
      )}
      {menu && tall && (
        <ContextMenu menu={{ ...menu, x: Math.max(8, Math.min(menu.x, window.innerWidth - 248)) }} pins={pins} windows={windows} locked={lock.locked} glow={glow} onClose={() => setMenu(null)}
          onPins={reorder} onQuit={() => setPanel("quit")} />
      )}
    </>
  );
}
