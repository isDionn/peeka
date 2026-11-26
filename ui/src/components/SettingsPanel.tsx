import { useEffect, useRef, useState, type CSSProperties } from "react";
import { ChevronRight, Clipboard, FileText, Ghost, HeartPulse, Info, Keyboard, LayoutGrid, LayoutPanelTop, Lock, Plus, Puzzle, RotateCcw, Trash2, X } from "lucide-react";
import { bridge, type AppRef, type MirrorBlocker, type MirrorState, type Settings, type ShortcutId, type UiSize } from "../bridge";
import { formatCombo } from "../lib/shortcut";
import { resetFirstRun } from "../lib/firstRun";
import { sendX } from "../lib/xwin";
import { AppIcon, HoldButton, Kbd, NO_INDENT, radioKeys, Row, Switch } from "./common";
import { Modules, Plugins } from "./PluginSettings";
import { PluginExtras } from "./PluginExtras";
import { Checkup } from "./Checkup";
import { findSettings, type Entry, type Where } from "./SettingsSearch";
import { BRAND, brandHides } from "../brand";
import "../fidelity-settings.css";

export type SettingsPage = "appearance" | "shortcuts" | "plugins" | "modules" | "clipboard" | "mascot" | "checkup";
const NAV = ([["appearance", "Appearance", LayoutPanelTop], ["shortcuts", "Shortcuts", Keyboard], ["plugins", "Plugins", Puzzle], ["modules", "Modules", LayoutGrid], ["clipboard", "Clipboard", Clipboard], ["mascot", "Mascot", Ghost], ["checkup", "Check-up", HeartPulse]] as [SettingsPage, string, typeof Keyboard][]).filter(([id]) => id !== "mascot" || BRAND.mascot);

const TASKBAR_MODES: [Settings["taskbarHide"], string][] = [["full", "Always hide"], ["auto", "Auto-hide"], ["off", "Keep Windows taskbar"]];
/** Windows taskbar mode: read from Rust (`taskbarHide`), written with `taskbar_set_mode`; the choice is also kept locally until the change event arrives. */
function TaskbarMode({ value, disabled }: { value: Settings["taskbarHide"]; disabled?: boolean }) {
  const [mode, setMode] = useState(value);
  useEffect(() => setMode(value), [value]);
  return (
    <div className="seg glass segSmall" role="radiogroup" aria-label="Windows taskbar" onKeyDown={radioKeys}>
      {TASKBAR_MODES.map(([m, title]) => (
        <button key={m} disabled={disabled} className={"segb" + (mode === m ? " on" : "")} role="radio" aria-checked={mode === m} tabIndex={mode === m ? 0 : -1} onClick={() => { setMode(m); bridge.call("taskbar_set_mode", { mode: m }).catch(() => setMode(value)); }}>{title}</button>
      ))}
    </div>
  );
}

const STRIP_MODES: Record<Settings["stripMode"], [string, string]> = {
  fixed: ["Fixed", "Always visible, hidden in full screen. Reserves its height at the top of the screen"],
  dodge: ["Dodge", "Leaves while a window overlaps it. Touch the top edge to bring it back"],
  edge: ["At edge", "Shows only when you touch the top edge of the screen"],
};

const SIZES: [UiSize, string][] = [["small", "Small"], ["normal", "Default"], ["large", "Large"]];
function SizeRow({ title, sub, value, set }: { title: string; sub: string; value: UiSize; set: (v: UiSize) => void }) {
  return (
    <Row title={title} sub={sub}>
      <div className="seg glass segSmall" role="radiogroup" aria-label={title} onKeyDown={radioKeys}>
        {SIZES.map(([v, name]) => <button key={v} className={"segb" + (value === v ? " on" : "")} role="radio" aria-checked={value === v} tabIndex={value === v ? 0 : -1} onClick={() => set(v)}>{name}</button>)}
      </div>
    </Row>
  );
}

/** Blocker reason: the row, the Windows setting (only addresses on Rust's allowlist open) and a manual path if that fails. */
const BLOCKERS: Record<MirrorBlocker, { text: string; uri: string | null; link: string; manual: string }> = {
  access_denied: { text: "Windows didn't allow it", uri: "ms-settings:privacy-notifications", link: "Open notification permissions", manual: "Windows Settings › Privacy & security › Notifications" },
  unavailable: { text: "Windows notifications can't be read on this PC", uri: null, link: "", manual: "" },
};

/** Settings › Appearance › Windows notifications (optional, off by default). The switch calls `mirror_enable` / `mirror_disable`; any blocker shows below it. */
function MirrorSetting({ muted }: { muted: string[] }) {
  const [st, setSt] = useState<MirrorState | null>(null);
  const [hint, setHint] = useState<string | null>(null);
  useEffect(() => { bridge.call("mirror_state").then(setSt).catch(() => undefined); }, []);
  const toggle = (v: boolean) => { setHint(null); bridge.call(v ? "mirror_enable" : "mirror_disable").then(setSt).catch(() => undefined); };
  const b = st?.enabled && st.blocker ? BLOCKERS[st.blocker] : null;
  const open = (uri: string, manual: string) => bridge.call("open_windows_settings", { uri }).then(() => setHint(null)).catch(() => setHint(manual));
  return (
    <>
      <Row title="Windows notifications" sub="Shown as cards in the Notifications list at top right. They stay on this PC and are never sent anywhere">
        <Switch on={!!st?.enabled} label="Windows notifications" onChange={toggle} />
      </Row>
      {muted.map((app) => (
        <Row key={app} title={app} sub="Muted: listed without a card or dot">
          <button className="btn kk glass" aria-label={`Unmute ${app}`} onClick={() => bridge.call("set_settings", { patch: { mutedApps: muted.filter((a) => a !== app) } })}>Unmute</button>
        </Row>
      ))}
      {b && (
        <div className="row mWarning" role="status" data-blocker={st!.blocker}>
          <div className="t12 l2">{b.text}</div>
          {b.uri && <button className="btn kk glass" style={{ alignSelf: "flex-start" }} onClick={() => open(b.uri!, b.manual)}>{b.link}</button>}
          {hint && <div className="t12 l3">Couldn't open settings. Go to: {hint}</div>}
        </div>
      )}
    </>
  );
}

/** Owner RC5: the Windows taskbar's pins, added after the strip's own (nothing removed, no duplicates). */
function ImportPins() {
  const [res, setRes] = useState<string | null>(null);
  const run = () => bridge.call("import_taskbar_pins").then((p) => setRes(`Done. ${p.length} app${p.length === 1 ? "" : "s"} pinned on the strip`), () => setRes("Couldn't import right now"));
  return (
    <Row title="Windows taskbar pins" sub={res ?? "Pins the apps from your Windows taskbar here too. Nothing is removed"}>
      <button className="btn kk glass" aria-label="Import Windows taskbar pins" onClick={run}>Import</button>
    </Row>
  );
}

/** Settings › Appearance (mockup ayg): two cards. Settings outside the mockup (volume keys, script endpoint, Windows notifications, autostart, taskbar mode) are the only UI for owner decisions; they live under "More settings". */
/** Apps (games, calls) that take the strip off their monitor while in front. */
function HideStripIn({ list }: { list: Settings["stripHideApps"] }) {
  const [adding, setAdding] = useState(false);
  const [apps, setApps] = useState<AppRef[]>([]);
  useEffect(() => { if (adding) bridge.call("list_apps").then(setApps); }, [adding]);
  const save = (next: Settings["stripHideApps"]) => bridge.call("set_settings", { patch: { stripHideApps: next } });
  const free = apps.filter((a) => !list.some((e) => e.appId === a.appId));
  return (
    <>
      <div className="sectionHead">
        <span>Hide the strip while these apps are in front</span>
        <button className="btn kk glass" aria-label="Add an app that hides the strip" aria-expanded={adding} onClick={() => setAdding(!adding)}><Plus />Add</button>
      </div>
      {adding && (
        <div className="list glass addException" role="group" aria-label="Apps that can hide the strip" style={{ "--indent": "36px" } as CSSProperties}>
          {free.map((a) => (
            <button key={a.appId} className="row" onClick={() => { save([...list, { appId: a.appId, name: a.name, icon: a.icon }]); setAdding(false); }}>
              <AppIcon src={a.icon} /><span className="text" style={{ textAlign: "left" }}>{a.name}</span>
            </button>
          ))}
          {!free.length && <div className="noResults">No more apps to add.</div>}
        </div>
      )}
      {list.length > 0 && (
        <div className="list glass exceptions" style={{ "--indent": "36px" } as CSSProperties}>
          {list.map((e) => (
            <div key={e.appId} className="row">
              <span className="app"><AppIcon src={e.icon} size={13} /></span><span className="text">{e.name}</span>
              <button className="mini" aria-label={`Show the strip over ${e.name} again`} onClick={() => save(list.filter((x) => x.appId !== e.appId))}><X /></button>
            </div>
          ))}
        </div>
      )}
    </>
  );
}

/** What changes the look right away: tried live, and Cancel puts it back. */
const TRIED = ["colorIcons", "secondaryStrips", "islandOnly", "screenTint", "hideFromCapture"] as const;

function TryBar({ before, settings, onKeep }: { before: Settings; settings: Settings; onKeep: () => void }) {
  const keys = TRIED.filter((k) => settings[k] !== before[k]);
  const taskbar = settings.taskbarHide !== before.taskbarHide;
  if (!keys.length && !taskbar) return null;
  const cancel = async () => {
    if (keys.length) await bridge.call("set_settings", { patch: Object.fromEntries(keys.map((k) => [k, before[k]])) });
    if (taskbar) await bridge.call("taskbar_set_mode", { mode: before.taskbarHide });
  };
  return (
    <div className="list glass" style={NO_INDENT} role="status">
      <Row title="Trying new settings" sub="Already applied. Cancel puts them back">
        <span style={{ display: "flex", gap: 8 }}><button className="btn kk glass" onClick={() => { cancel().catch(() => undefined); }}>Cancel</button><button className="btn kk primary" onClick={onKeep}>Keep</button></span>
      </Row>
    </div>
  );
}

function Appearance({ settings, openMore }: { settings: Settings; openMore?: boolean }) {
  const [more, setMore] = useState(false);
  useEffect(() => { if (openMore) setMore(true); }, [openMore]);
  const mode = settings.taskbarHide;
  return (
    <>
      <div className="t17 b6">Appearance</div>
      <div className="list glass" style={NO_INDENT}>
        <Row title="Strip" sub={STRIP_MODES[settings.stripMode][1]}>
          <div className="seg glass segSmall" role="radiogroup" aria-label="Strip" onKeyDown={radioKeys}>
            {(Object.keys(STRIP_MODES) as Settings["stripMode"][]).map((m) => (
              <button key={m} disabled={settings.islandOnly} className={"segb" + (settings.stripMode === m ? " on" : "")} role="radio" aria-checked={settings.stripMode === m} tabIndex={settings.stripMode === m ? 0 : -1} onClick={() => bridge.call("set_settings", { patch: { stripMode: m } })}>{STRIP_MODES[m][0]}</button>
            ))}
          </div>
        </Row>
        <SizeRow title="Strip height" sub="26, 30 or 36 px" value={settings.stripSize} set={(stripSize) => bridge.call("set_settings", { patch: { stripSize } })} />
        <SizeRow title="Strip icons" sub="Icons on the strip" value={settings.iconSize} set={(iconSize) => bridge.call("set_settings", { patch: { iconSize } })} />
        <SizeRow title="Island size" sub="The cards that open from the island" value={settings.islandSize} set={(islandSize) => bridge.call("set_settings", { patch: { islandSize } })} />
        <Row title="Island opens" sub={settings.islandClickOpen ? "Only when you click it" : "A peek on hover, the card on click"}>
          <div className="seg glass segSmall" role="radiogroup" aria-label="Island opens" onKeyDown={radioKeys}>
            {[false, true].map((click) => <button key={String(click)} className={"segb" + (settings.islandClickOpen === click ? " on" : "")} role="radio" aria-checked={settings.islandClickOpen === click} tabIndex={settings.islandClickOpen === click ? 0 : -1} onClick={() => bridge.call("set_settings", { patch: { islandClickOpen: click } })}>{click ? "On click" : "On hover"}</button>)}
          </div>
        </Row>
        {!settings.islandClickOpen && (
          <Row title="Hover delay" sub="How long the pointer rests before the island reacts">
            <div className="seg glass segSmall" role="radiogroup" aria-label="Hover delay" onKeyDown={radioKeys}>
              {[0, 120, 300, 600].map((ms) => <button key={ms} className={"segb" + (settings.islandHoverMs === ms ? " on" : "")} role="radio" aria-checked={settings.islandHoverMs === ms} tabIndex={settings.islandHoverMs === ms ? 0 : -1} onClick={() => bridge.call("set_settings", { patch: { islandHoverMs: ms } })}>{ms} ms</button>)}
            </div>
          </Row>
        )}
        <Row title="Busy processor notice" sub={settings.cpuAlertPercent ? `When CPU stays above ${settings.cpuAlertPercent}% for a minute` : "Never shown"}>
          <div className="seg glass segSmall" role="radiogroup" aria-label="Busy processor notice" onKeyDown={radioKeys}>
            {[0, 50, 70, 80, 90, 95].map((v) => <button key={v} className={"segb" + (settings.cpuAlertPercent === v ? " on" : "")} role="radio" aria-checked={settings.cpuAlertPercent === v} tabIndex={settings.cpuAlertPercent === v ? 0 : -1} onClick={() => bridge.call("set_settings", { patch: { cpuAlertPercent: v } })}>{v ? v + "%" : "Off"}</button>)}
          </div>
        </Row>
        <Row title="Hide island for now" sub="For 1 hour or until you press it again. Approvals still come through"><Kbd keys={settings.shortcuts.hide_island} /></Row>
        <Row title="Color app icons" sub="Show the real color icon on hover">
          <Switch on={settings.colorIcons} label="Color app icons" onChange={(v) => bridge.call("set_settings", { patch: { colorIcons: v } })} />
        </Row>
        <Row title="Calm animations" sub="The island opens without bouncing">
          <Switch on={settings.calmMotion} label="Calm animations" onChange={(v) => bridge.call("set_settings", { patch: { calmMotion: v } })} />
        </Row>
        <Row title="Strip on other displays" sub="Start, Search, windows and clock">
          <Switch on={settings.secondaryStrips} label="Strip on other displays" onChange={(v) => bridge.call("set_settings", { patch: { secondaryStrips: v } })} />
        </Row>
      </div>
      {!settings.islandOnly && <HideStripIn list={settings.stripHideApps} />}
      <div className="list glass" style={NO_INDENT}>
        <Row title="Windows taskbar" sub={`${mode === "off" ? "Windows taskbar is on" : mode === "auto" ? "Auto-hiding" : "Hidden"}. Emergency shortcut: ${settings.shortcuts.emergency}`}>
          {mode === "off"
            ? <button className="btn kk glass" onClick={() => bridge.call("taskbar_set_mode", { mode: "full" }).catch(() => undefined)}>Hide taskbar</button>
            : <button className="btn kk glass" onClick={() => bridge.call("restore_taskbar")}>Restore taskbar</button>}
        </Row>
        <ImportPins />
        <Row title={`Lock ${BRAND.productName}`} sub="Hides Clipboard and plugin cards">
          <button className="btn kk glass" aria-label={`Lock ${BRAND.productName}`} onClick={() => bridge.call("lock_now").catch(() => undefined)}><Lock />Lock</button>
        </Row>
      </div>
      <button className="btn kk glass otherSettings" aria-expanded={more} onClick={() => setMore(!more)}><ChevronRight />More settings</button>
      {more && (
        <div className="list glass" style={NO_INDENT}>
          <Row title="Island only" sub="Hide the top strip; the Windows taskbar stays">
            <Switch on={settings.islandOnly} label="Island only" onChange={(v) => bridge.call("set_settings", { patch: { islandOnly: v } })} />
          </Row>
          <Row title="Taskbar mode" sub="Always hide, auto-hide, or keep Windows'"><TaskbarMode value={mode} disabled={settings.islandOnly} /></Row>
          <Row title="Handle volume keys" sub={`Show ${BRAND.productName}'s volume indicator instead of Windows'`}>
            <Switch on={settings.captureVolumeKeys} label="Handle volume keys" onChange={(v) => bridge.call("set_settings", { patch: { captureVolumeKeys: v } })} />
          </Row>
          <Row title="Alert endpoint for scripts" sub={`Simple alert HTTP on 127.0.0.1. The key is in the ${BRAND.productName} folder`}>
            <Switch on={settings.alertsApi} label="Alert endpoint for scripts" onChange={(v) => bridge.call("set_settings", { patch: { alertsApi: v } })} />
          </Row>
          <Row title="Hide from screen sharing" sub={`The strip and island are left out of shares, recordings and your screenshots. You still see them`}>
            <Switch on={settings.hideFromCapture} label="Hide from screen sharing" onChange={(v) => bridge.call("set_settings", { patch: { hideFromCapture: v } })} />
          </Row>
          <MirrorSetting muted={settings.mutedApps} />
          <Row title="Download complete alert" sub="Watches the Downloads folder. Reads only name and size, never contents">
            <Switch on={settings.watchDownloads} label="Download complete alert" onChange={(v) => bridge.call("set_settings", { patch: { watchDownloads: v } })} />
          </Row>
          {BRAND.updatesUrl && <Row title="Check for updates" sub="Once a day, asks GitHub for the latest version number">
            <Switch on={settings.updateCheck} label="Check for updates" onChange={(v) => bridge.call("set_settings", { patch: { updateCheck: v } })} />
          </Row>}{/* a build without an update channel never asks */}
          <Row title="Screen colour glow" sub={`${BRAND.productName} shrinks the screen to a few dozen pixels in memory to tint the glow. Nothing is saved.`}>
            <Switch on={settings.screenTint} label="Screen colour glow" onChange={(v) => bridge.call("set_settings", { patch: { screenTint: v } })} />
          </Row>
          <Row title="Calm on battery and in full screen" sub={`${BRAND.productName}'s looping animations stop to save power`}>
            <Switch on={settings.eco} label="Calm on battery and in full screen" onChange={(v) => bridge.call("set_settings", { patch: { eco: v } })} />
          </Row>
          <Row title="Start with Windows" sub={`${BRAND.productName} starts when you sign in`}>
            <Switch on={settings.autostart} label="Start with Windows" onChange={(v) => bridge.call("set_settings", { patch: { autostart: v } })} />
          </Row>
        </div>
      )}
    </>
  );
}

/** Settings › Mascot (mockup ays): pranks and celebration on/off, show the first-run intro again. */
function MascotSettings({ settings }: { settings: Settings }) {
  return (
    <>
      <div className="t17 b6">Mascot</div>
      <div className="list glass" style={NO_INDENT}>
        <Row title="Mascot pranks" sub="Every 45–90 min, up to 6 a day. Never in full screen, Do not disturb or meetings">
          <Switch on={settings.mascotPranks} label="Mascot pranks" onChange={(v) => bridge.call("set_settings", { patch: { mascotPranks: v } })} />
        </Row>
        <Row title="Celebrate finished tasks" sub="Up to 3 an hour">
          <Switch on={settings.celebrate} label="Celebrate finished tasks" onChange={(v) => bridge.call("set_settings", { patch: { celebrate: v } })} />
        </Row>
        {!brandHides("settings.intro") && <Row title="Show intro again" sub={`Introduces ${BRAND.productName} and the main assistant`}>
          <button className="btn kk glass" aria-label="Show intro again" onClick={() => { resetFirstRun(); sendX({ t: "firstrun" }); }}>Show</button>
        </Row>}
      </div>
      <div className="t12 l3 b4">The mascot is {BRAND.productName}'s own character. It sleeps while the main assistant is disconnected and hides when there isn't one.</div>
    </>
  );
}

const LIFETIMES = [5, 15, 30, 60] as const;
const CLEAR_AFTER = [[0, "Off"], [30, "30 s"], [60, "1 min"], [120, "2 min"]] as const;
const SHELF_KEEP = [[0, "Always"], [1, "1 day"], [7, "1 week"]] as const;
/** Settings › Clipboard (mockup ayp, ADR-0063 §3): password lifetime can only be shortened (60 min max); "Delete all" on press and hold. */
function ClipboardSettings({ settings }: { settings: Settings }) {
  const set = (patch: Partial<Settings>) => bridge.call("set_settings", { patch });
  const [helloError, setHelloError] = useState<string | null>(null);
  const setHello = (clipHello: boolean) => { setHelloError(null); set({ clipHello }).then((r) => setHelloError(r.ok ? null : r.error ?? null), () => undefined); };
  return (
    <>
      <div className="t17 b6">Clipboard</div>
      <div className="list glass" style={NO_INDENT}>
        <Row title="Clipboard history" sub="Last 24 hours, up to 50 items, on this PC only"><Switch on={settings.clipHistory} label="Clipboard history" onChange={(v) => set({ clipHistory: v })} /></Row>
        <Row title="Keep images and files" sub="Stores the file's location, not a copy"><Switch on={settings.clipMedia} label="Keep images and files" onChange={(v) => set({ clipMedia: v })} /></Row>
        <Row title="Password lifetime" sub="Stored encrypted (DPAPI), then deleted">
          <div className="seg glass segSmall segEqual" role="radiogroup" aria-label="Password lifetime" onKeyDown={radioKeys}>
            {LIFETIMES.map((m) => <button key={m} className={"segb" + (settings.clipPasswordMin === m ? " on" : "")} role="radio" aria-checked={settings.clipPasswordMin === m} tabIndex={settings.clipPasswordMin === m ? 0 : -1} onClick={() => set({ clipPasswordMin: m })}>{m} min</button>)}
          </div>
        </Row>
        <Row title="Windows Hello for passwords" sub={helloError ?? "Asks for your PIN, face or fingerprint before a password is shown or copied. No hover preview"}><Switch on={settings.clipHello} label="Windows Hello for passwords" onChange={setHello} /></Row>
        <Row title="Clear copied secrets" sub="Removes a copied password or key from the clipboard. Windows history (Win+V) keeps its own copy">
          <div className="seg glass segSmall segEqual" role="radiogroup" aria-label="Clear copied secrets" onKeyDown={radioKeys}>
            {CLEAR_AFTER.map(([s, label]) => <button key={s} className={"segb" + (settings.clipClearSecs === s ? " on" : "")} role="radio" aria-checked={settings.clipClearSecs === s} tabIndex={settings.clipClearSecs === s ? 0 : -1} onClick={() => set({ clipClearSecs: s })}>{label}</button>)}
          </div>
        </Row>
        <Row title="Delete all" sub="Can't be undone"><HoldButton label="Delete all" icon={<Trash2 />} danger onDone={() => { bridge.call("clip_clear", {}).catch(() => undefined); }} /></Row>
      </div>
      <div className="t17 b6">Shelf</div>
      <div className="list glass" style={NO_INDENT}>
        <Row title="Keep files for" sub="Then they leave the Shelf; pinned ones stay. Your own files are never deleted">
          <div className="seg glass segSmall segEqual" role="radiogroup" aria-label="Keep files for" onKeyDown={radioKeys}>
            {SHELF_KEEP.map(([d, label]) => <button key={d} className={"segb" + (settings.shelfKeepDays === d ? " on" : "")} role="radio" aria-checked={settings.shelfKeepDays === d} tabIndex={settings.shelfKeepDays === d ? 0 : -1} onClick={() => set({ shelfKeepDays: d })}>{label}</button>)}
          </div>
        </Row>
        <Row title="Send to Shelf in Explorer" sub="Right-click a file or folder. On Windows 11 it is under “Show more options”">
          <Switch on={settings.explorerMenu} label="Send to Shelf in Explorer" onChange={(v) => set({ explorerMenu: v })} />
        </Row>
      </div>
    </>
  );
}

const SHORTCUT_ROWS: [ShortcutId, string][] = [["search", "Search"], ["ask", "Ask the assistant"], ["focus_island", "Go to approval"], ["hide_island", "Hide island for now"], ["next_session", "Go to the next agent session"], ["switcher", "Switch windows"], ["emergency", "Restore taskbar (emergency)"]];

/** Shortcut row: "Change" records the next key combo (Esc cancels); the backend rejects conflicts and the reason shows here. */
const SHORTCUT_NAMES = Object.fromEntries(SHORTCUT_ROWS) as Record<ShortcutId, string>;

function ShortcutRow({ id, title, keys }: { id: ShortcutId; title: string; keys: string }) {
  const [rec, setRec] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (!rec) return;
    const onKey = async (e: KeyboardEvent) => {
      e.preventDefault(); e.stopPropagation();
      if (e.key === "Escape") return setRec(false);
      const combo = formatCombo(e);
      if (!combo) return;
      setRec(false);
      const r = await bridge.call("set_settings", { patch: { shortcuts: { [id]: combo } as Settings["shortcuts"] } });
      setErr(r.ok ? null : r.error ?? "This shortcut can't be used.");
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [rec, id]);
  return (
    <div className="row">
      <span className="text">{title}{err && <span className="consentWarning" role="alert">{err}</span>}</span>
      {rec ? <span className="t12 l2">Press keys… (Esc to cancel)</span> : <Kbd keys={keys} />}
      <button className="btn kk glass" aria-label={`Change ${title} shortcut`} onClick={() => { setErr(null); setRec(true); }}>Change</button>
    </div>
  );
}

const HEAD = 3;
/** Exception row: app icon, name, shortcut (can be an app-specific list like "Ctrl+K, Ctrl+Space"); the remove button appears on hover. */
function ExceptionRow({ e, onRemove }: { e: Settings["shortcutExceptions"][number]; onRemove: () => void }) {
  return (
    <div className="row">
      <span className="app"><AppIcon src={e.icon} size={13} /></span>
      <span className="text">{e.name}</span>
      <span className="t12 l3">{e.keys}</span>
      <button className="mini" aria-label={`Remove ${e.name} exception`} onClick={onRemove}><X /></button>
    </div>
  );
}

function Shortcuts({ settings }: { settings: Settings }) {
  const [adding, setAdding] = useState(false);
  const [apps, setApps] = useState<AppRef[]>([]);
  useEffect(() => { if (adding) bridge.call("list_apps").then(setApps); }, [adding]);
  // rule: apps with a non-default shortcut come first (one per row); those using the default are grouped into one row at the end
  const def = settings.shortcuts.search;
  const ex = [...settings.shortcutExceptions].sort((a, b) => +(b.keys !== def) - +(a.keys !== def));
  const save = (list: Settings["shortcutExceptions"]) => bridge.call("set_settings", { patch: { shortcutExceptions: list } });
  const free = apps.filter((a) => !ex.some((e) => e.appId === a.appId));
  const [grouped, setGrouped] = useState(true); // beyond the first three they're grouped into one row; clicking expands them
  const rest = ex.slice(HEAD);
  return (
    <>
      <div className="t17 b6">Shortcuts</div>
      <div className="list glass" style={NO_INDENT}>
        {SHORTCUT_ROWS.map(([id, title]) => <ShortcutRow key={id} id={id} title={title} keys={settings.shortcuts[id]} />)}
      </div>
      <div className="sectionHead">
        <span>When these apps are in front, shortcuts go to the app</span>
        <button className="btn kk glass" aria-expanded={adding} onClick={() => setAdding(!adding)}><Plus />Add</button>
      </div>
      {adding && (
        <div className="list glass addException" role="group" aria-label="Apps you can add" style={{ "--indent": "36px" } as CSSProperties}>
          {free.map((a) => (
            <button key={a.appId} className="row" onClick={() => { save([...ex, { ...a, keys: settings.shortcuts.search }]); setAdding(false); }}>
              <AppIcon src={a.icon} /><span className="text" style={{ textAlign: "left" }}>{a.name}</span>
            </button>
          ))}
          {!free.length && <div className="noResults">No more apps to add.</div>}
        </div>
      )}
      <div className="list glass exceptions" style={{ "--indent": "36px" } as CSSProperties}>
        {ex.slice(0, HEAD).map((e) => <ExceptionRow key={e.appId} e={e} onRemove={() => save(ex.filter((x) => x.appId !== e.appId))} />)}
        {rest.length > 0 && !grouped && rest.map((e) => <ExceptionRow key={e.appId} e={e} onRemove={() => save(ex.filter((x) => x.appId !== e.appId))} />)}
        {rest.length > 0 && grouped && (
          <button className="row exceptionGroup" aria-label={`${rest.length} more apps: ${rest.map((e) => e.name).join(", ")}. Show each`} onClick={() => setGrouped(false)}>
            <span className="app"><FileText /></span><span className="text" title={rest.map((e) => e.name).join(", ")}>{rest.map((e) => e.name).join(", ")}</span>
            <span className="t12 l3">{rest.every((e) => e.keys === rest[0].keys) ? rest[0].keys : "various"}</span>
          </button>
        )}
      </div>
    </>
  );
}

/** One local text file to attach to a bug report (also Ctrl+Alt+Shift+D). Nothing is sent; the island shows "Open folder" too. */
function Diagnostics() {
  const [saved, setSaved] = useState<string | null>(null);
  const save = () => bridge.call("save_diagnostics").then(setSaved).catch(() => setSaved(null));
  return (
    <Row title="Diagnostics" sub={saved ? `Saved ${saved}. Nothing was sent` : "Saves a text file for bug reports: versions and screen sizes, no window titles or text. Ctrl+Alt+Shift+D"}>
      {saved
        ? <button className="btn kk glass" onClick={() => bridge.call("diagnostics_open_folder").catch(() => undefined)}>Open folder</button>
        : <button className="btn kk glass" onClick={save}>Save diagnostics</button>}
    </Row>
  );
}

/** Settings to a file and back, or to first-run defaults. Restore and reset restart Peeka. */
function Backup() {
  const [note, setNote] = useState<string | null>(null);
  const backup = () => bridge.call("settings_backup").then((f) => setNote(`Saved ${f} in Downloads`), () => setNote("Couldn't save the backup"));
  const restore = () => bridge.call("settings_restore").catch((e) => setNote(String(e).includes("invalid") ? "That isn't a settings backup" : "Couldn't restore"));
  return (
    <>
      <Row title="Backup" sub={note ?? `Your settings as one file, to move to another PC. Restoring restarts ${BRAND.productName}`}>
        <span style={{ display: "flex", gap: 8 }}><button className="btn kk glass" onClick={backup}>Back up</button><button className="btn kk glass" onClick={restore}>Restore</button></span>
      </Row>
      <Row title="Reset settings" sub={`Back to first-run settings; ${BRAND.productName} restarts. Plugins, agent hooks and clipboard history stay`}>
        <HoldButton label="Reset" icon={<RotateCcw />} danger onDone={() => { bridge.call("settings_reset").catch(() => setNote("Couldn't reset")); }} />
      </Row>
    </>
  );
}

function About({ settings, onQuit }: { settings: Settings; onQuit?: () => void }) {
  return (
    <>
      <div className="t17 b6">About</div>
      <div className="list glass" style={NO_INDENT}>
        {!brandHides("settings.about-line") && <Row title={BRAND.productName} sub="A strip and island that replace the Windows taskbar. Assistants connect to it as plugins." />}
        {BRAND.updatesUrl
          ? <Row title="Updates" sub="Opens the latest release on GitHub"><button className="btn kk glass" onClick={() => bridge.call("open_windows_settings", { uri: BRAND.updatesUrl! }).catch(() => undefined)}>Check for updates</button></Row>
          : <Row title="Updates" sub="No update channel; this build never checks on its own"><span /></Row>}
        <Row title="Emergency shortcut" sub="Restores the taskbar"><Kbd keys={settings.shortcuts.emergency} /></Row>
        <Diagnostics />
        {!settings.demo && <Backup />}
        {!brandHides("settings.demo") && <Row title="Demo mode" sub={settings.demo ? `Sample data, nothing is saved. ${BRAND.productName} restarts normally` : `Try ${BRAND.productName} with sample data. Nothing is saved; ${BRAND.productName} restarts`}><button className="btn kk glass" style={{ width: 92 }} onClick={() => bridge.call("demo_restart", { on: !settings.demo }).catch(() => undefined)}>{settings.demo ? "Stop demo" : "Try demo"}</button></Row>}
        {onQuit && <Row title={`Quit ${BRAND.productName}`} sub="The Windows taskbar comes back. You'll be asked to confirm first"><button className="btn kk glass destructive" onClick={onQuit}>Quit</button></Row>}
      </div>
    </>
  );
}

export function SettingsPanel({ page, onPage, settings, onQuit, window: label = "island", open = true }: { page: SettingsPage; onPage: (p: SettingsPage) => void; settings: Settings; onQuit?: () => void; window?: string; open?: boolean }) {
  const [about, setAbout] = useState(false); // About has no page id (mockup: empty id); it opens via local state
  const [before, setBefore] = useState(settings); // as the panel opened, or as last kept
  const [q, setQ] = useState("");
  const [target, setTarget] = useState<Entry | null>(null);
  const inner = useRef<HTMLDivElement>(null);
  const hits = findSettings(q, [...NAV.map(([id]) => id), "about"]);
  const typing = (on: boolean) => { bridge.call("typing_focus", { label, on }).catch(() => undefined); };
  // the panel closed while the field had the keyboard: give it back
  const focused = useRef(false);
  useEffect(() => () => { if (focused.current) typing(false); }, []);
  // a reopened panel starts "Trying new settings" from what is set now
  useEffect(() => { if (open) setBefore(settings); }, [open]);
  const pageName = (w: Where) => NAV.find(([id]) => id === w)?.[1] ?? "About";
  const pick = (e: Entry) => {
    setQ("");
    setAbout(e.where === "about");
    if (e.where !== "about") onPage(e.where);
    setTarget(e);
  };
  // bring the picked row into view and mark it ("More settings" opens first, hence the timer)
  useEffect(() => {
    if (!target) return;
    const id = setTimeout(() => {
      const row = [...(inner.current?.querySelectorAll(".row") ?? [])].find((r) => r.textContent?.startsWith(target.title));
      row?.classList.add("found");
      row?.scrollIntoView?.({ block: "nearest" });
    }, 30);
    return () => { clearTimeout(id); inner.current?.querySelector(".found")?.classList.remove("found"); };
  }, [target]);
  return (
    <div className="body">
      <div className="settings">
        <nav className="settingsNav" aria-label="Settings sections">
          <input className="settingsFind" type="search" value={q} placeholder="Find a setting" aria-label="Find a setting" autoComplete="off" spellCheck={false}
            onChange={(e) => setQ(e.target.value)} onFocus={() => { focused.current = true; typing(true); }} onBlur={() => { focused.current = false; typing(false); }}
            onKeyDown={(e) => { if (e.key === "Escape" && q) { e.stopPropagation(); setQ(""); } else if (e.key === "Enter" && hits[0]) pick(hits[0]); }} />
          {NAV.map(([id, title, Icon]) => (
            <button key={id} className={"settingsItem" + (!about && id === page ? " on" : "")} aria-current={!about && id === page ? "page" : undefined} data-autofocus={id === page ? "" : undefined} onClick={() => { setQ(""); setTarget(null); setAbout(false); onPage(id); }}><Icon />{title}</button>
          ))}
          <button className={"settingsItem" + (about ? " on" : "")} aria-current={about ? "page" : undefined} onClick={() => { setQ(""); setTarget(null); setAbout(true); }}><Info />About</button>
        </nav>
        <div className="settingsInner" ref={inner}>{q.trim() ? (
          <div className="list glass" style={NO_INDENT} aria-label="Found settings" role="group">
            {hits.map((e) => <button key={e.where + e.title} className="row" onClick={() => pick(e)}><span className="text" style={{ textAlign: "left" }}>{e.title}</span><span className="t12 l3">{pageName(e.where)}</span></button>)}
            {!hits.length && <div className="noResults">No setting by that name.</div>}
          </div>
        ) : about ? <About settings={settings} onQuit={onQuit} /> : page === "appearance" ? <><TryBar before={before} settings={settings} onKeep={() => setBefore(settings)} /><Appearance settings={settings} openMore={target?.more} /></> : page === "shortcuts" ? <Shortcuts settings={settings} /> : page === "plugins" ? <><Plugins /><PluginExtras /></> : page === "clipboard" ? <ClipboardSettings settings={settings} /> : page === "mascot" ? <MascotSettings settings={settings} /> : page === "checkup" ? <Checkup shortcutNames={SHORTCUT_NAMES} toPlugins={() => onPage("plugins")} /> : <Modules />}</div>
      </div>
    </div>
  );
}
