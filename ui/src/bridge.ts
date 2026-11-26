// The ONLY place the Peeka UI talks to the back end (Rust/Tauri). Command and event names live here; the Rust side follows them.
// Outside Tauri (browser preview, tests) bridge.fake.ts takes over.
import { fakeBridge } from "./bridge.fake";
import type { COMMAND_NAMES, EVENT_NAMES } from "./commands.generated";
import type { PluginCommands, PluginEvents } from "./plugin-api";
import type { PluginRef } from "./plugin-api";
export * from "./plugin-api";

/* ---------- data types ---------- */
/** One monitor's strip. `id` is the stable id Rust gives; the page URL carries `?monitor=<id>`. */
export interface MonitorInfo {
  id: string;
  primary: boolean;
  hasBattery: boolean;
  /** 'denied' when Windows.Devices.Radios refuses access to Wi-Fi/Bluetooth: the button opens ms-settings instead. */
  radios: "ok" | "denied";
  /** Whether brightness can be controlled (usually not on desktop monitors). */
  brightness: boolean;
  /** Account name shown in the Start panel. */
  user: string;
  /** Monitor refresh rate (0 = Windows didn't say). */
  hz: number;
}
/** Monochrome icon: data URL (SVG or PNG). The UI paints it only as an alpha mask. */
export interface AppRef { appId: string; name: string; icon: string; /** Wave 5: color icon; Rust sends it while `colorIcons` is on, or when the mask would be a blank shape (never for a nearly black icon). */ colorIcon?: string | null }
export interface WindowInfo extends AppRef { hwnd: number; title: string; active: boolean; monitor: string; /** Elevated (admin) window: Peeka can't close it, the menu suggests Task Manager. */ elevated?: boolean; /** Asking for attention (its taskbar button would flash); never the foreground window. */ attention?: boolean }
export type PinnedApp = AppRef;
/** On/off and what it's connected to. `name` (Wi-Fi network, Bluetooth device) isn't read yet: it comes as null and the UI shows "On". */
export interface Radio { on: boolean; name: string | null }
/** Connection level (as Windows reports it; Wi-Fi vs. cable isn't known yet). */
export type NetworkLevel = "unknown" | "none" | "local" | "internet" | "constrained";
/** The single Rust `Status` type (notch-core status.rs). Every field Windows can't provide is null: no made-up values. */
/** Rust `update::News`: the notes are the release's own text (plain). */
export interface UpdateNews { version: string; notes: string }
export interface Status {
  volume: number | null; // 0..100, null without speakers
  muted: boolean;
  brightness: number | null; // 0..100, null if not controllable
  wifi: Radio | null; // null if this machine has no such radio
  bluetooth: Radio | null;
  dnd: boolean; // Peeka's own Do Not Disturb mode
  /** When Do Not Disturb ends ("until 6:00 PM"); Rust has no end time, so always null (the UI shows no end). */
  dndUntil: string | null;
  network: NetworkLevel;
  battery: { percent: number | null; charging: boolean; /** Plugged in (at 100% charging turns false). */ plugged: boolean; remaining: string | null } | null; // null on machines without a battery
  /** "Keep awake" is on: no idle sleep, until turned off or Peeka quits. */
  keepAwake: boolean;
  /** Absent / null: unreadable here, no tile. */
  darkMode?: boolean | null;
  powerMode?: "efficiency" | "balanced" | "performance" | null;
}
/** One active output device (Rust `AudioOutput`); `id` is Windows's endpoint id, sent back unchanged. */
export interface AudioOutput { id: string; name: string; default: boolean }
/** `audio_get` (Rust `Audio`): outputs in Windows's order; `micMuted` null = no microphone. */
export interface Audio { outputs: AudioOutput[]; micMuted: boolean | null }
/** `audio_sessions` (Rust `AudioSession`): one app on the default output. `id` is an opaque hash, sent back to `audio_session_set`; `icon` "" = none (draw the letter). */
export interface AudioSession { id: string; app: string; icon: string; colorIcon: string | null; volume: number; muted: boolean }
/** Shortcut names (Rust `ShortcutId`). */
export type ShortcutId = "search" | "ask" | "focus_island" | "hide_island" | "next_session" | "switcher" | "emergency";
/** Command error (Rust `CmdError`): in Tauri, `call` rejects with this string. */
/** `ignored`: a click caught by the ~300 ms guard (the prompt stays open); `not_connected`: no main assistant connected. */
export type CmdError = "unknown" | "refused" | "invalid" | "io" | "unsupported" | "denied" | "missing" | "not_yet" | "ignored" | "not_connected";
export interface ShortcutException { appId: string; name: string; icon: string; keys: string }
/** One cell of Start's pinned grid: an app, or a folder of two or more apps (Rust `settings::StartItem`). */
export type StartItem = { kind: "app"; appId: string } | { kind: "folder"; name: string; appIds: string[] };

export type UiSize = "small" | "normal" | "large";
export interface Settings extends ClipSettings {
  /** Idle mascot pranks (once every 45-90 min, at most 6 a day). On by default. */
  mascotPranks: boolean;
  /** Stop looping animations on battery and while something is full screen. */
  eco: boolean;
  /** The mascot celebrates finished jobs (on by default; the page applies it at most 3 times an hour). */
  celebrate: boolean;
  /** The Downloads folder is watched and `download_done` fires for finished files (name and size only; content isn't read and never goes to plugins). On by default. */
  watchDownloads: boolean;
  /** Once a day Peeka asks GitHub for the latest version number (the only network call it makes on its own). On by default. */
  updateCheck: boolean;
  /** The glow takes its colour from a thin band under the strip (`screen_tint`; pixels stay in memory, never stored or given to plugins). On by default. */
  screenTint: boolean;
  /** The island grows without the spring's overshoot. Off by default. */
  calmMotion: boolean;
  /** "fixed" reserves the screen edge; "dodge" leaves while a window overlaps; "edge" shows only at the top edge. */
  stripMode: "fixed" | "dodge" | "edge";
  /** App names whose Windows notifications are listed silently. */
  mutedApps: string[];
  /** While one of these is in front, the strip on its monitor goes away (written as `{ appId }` rows). */
  stripHideApps: { appId: string; name: string; icon: string }[];
  /** The strip and island are left out of screen shares, recordings and screenshots. Off by default. */
  hideFromCapture: boolean;
  /** Color app icons (decision 14: off by default, monochrome). */
  colorIcons: boolean;
  /** Starts with Windows (HKCU Run, on by default). */
  autostart: boolean;
  /** Windows taskbar state (read-only here; changed with `taskbar_set_mode`): fully hidden / auto-hide / keep Windows' own. */
  taskbarHide: "full" | "auto" | "off";
  /** Start's pinned grid with folders; absent / null = derived from the strip pins and the app list (as before folders). Written with `set_start_items`. */
  startItems?: StartItem[] | null;
  /** The Hidden icons panel's order and groups (same shape; app ids are the tray's `exe:<path>`); absent / null = Windows's order. Written with `set_settings`. */
  trayItems?: StartItem[] | null;
  /** Tray ids kept out of the Hidden icons grid and the strip ("always hidden"); search still finds them. */
  trayHidden: string[];
  /** Strip height (26 / 30 / 36 px), strip icon size and island card size. */
  stripSize: UiSize;
  iconSize: UiSize;
  islandSize: UiSize;
  /** The island opens on a click only; and how long the pointer rests on it before it reacts. */
  islandClickOpen: boolean;
  islandHoverMs: number;
  /** Processor percent that, held a minute, shows the busy notice; 0 = never. */
  cpuAlertPercent: number;
  secondaryStrips: boolean;
  /** No strip anywhere, only the island; the Windows taskbar and the Win key are left alone. */
  islandOnly: boolean;
  shortcuts: Record<ShortcutId, string>;
  shortcutExceptions: ShortcutException[];
  /** Volume keys are swallowed; only Peeka's indicator appears. */
  captureVolumeKeys: boolean;
  /** Simple HTTP alert adapter, off by default. */
  alertsApi: boolean;
  /** `notch --demo`: nothing is saved; the strip shows a "Demo" badge and some commands return `unsupported`. Never in the file. */
  demo?: boolean;
}
/** `paint`: visible but not clickable (shadow, bubble); Rust opens the window region for it too. */
export interface Rect { x: number; y: number; w: number; h: number; paint?: true }
export type PowerAction = "lock" | "sleep" | "restart" | "shutdown";
/** Now playing (Rust `notch_core::media::Media`). The position is the value at `positionAt` (Unix ms): the UI advances it while playing. `durationMs` 0 = the player gives no duration. */
export interface Media {
  title: string; artist: string; album: string; /** "Spotify", "Chrome" */ app: string; /** Cover data URL or null. */ art: string | null; /** The player's app icon and its colour copy, when it is a listed app. */ appIcon?: string | null; appColorIcon?: string | null;
  playing: boolean; positionMs: number; positionAt: number; durationMs: number; canNext: boolean; canPrevious: boolean; canSeek: boolean;
}
/** A row in Peeka's alert list (Rust `notch_core::alerts::Alert`). Text is plain; links open only through `open_alert`. */
export interface Alert {
  id: string; title: string; subtitle: string | null; icon: string | null; color: string | null; progress: number | null;
  priority: number; /** http/https link or `"task_manager"` (Rust opens Task Manager its own way). */ action: string | null; style: "standard" | "level"; expand: boolean; kind: "alert" | "approval";
  source: string; /** Unix ms; null = stays until removed. */ expiresAt: number | null; /** Unix ms. */ updatedAt: number;
  /** Not sent by Rust yet (plugin wave): approval card content for a plugin that asks for "Review". */
  review?: { title: string; detail: string; items: { name: string; size: string }[] } | null;
}
/** Payload of `list_alerts` and `alerts_changed` (Rust `AlertsView`): sorted list, the one alert that may open the island now, and how long to bring down a hidden strip. */
export interface AlertsView { items: Alert[]; top: string | null; dropStripMs: number | null }
/** System monitor sample (Rust `SysmonTick`); unreadable fields are null (nothing made up). Memory and disk are bytes, network is bytes/s. */
export interface SysmonTick { cpu: number | null; gpu: number | null; memUsed: number | null; memTotal: number | null; down: number | null; up: number | null; diskUsed: number | null; diskTotal: number | null; uptimeS: number | null; /** Up to 3 programs using the most CPU (value = percent; exe name without ".exe", processes summed); empty until the first sample or if nothing passes 1%. Refreshed every ~10 s while the card is open. */ topCpu: TopApp[]; /** Up to 3 programs holding the most memory (value = private bytes). */ topMem: TopApp[] }
export interface TopApp { name: string; value: number }
/** Volume key or volume change: our own volume indicator only. */
export interface VolumeOsd { percent: number; muted: boolean; device?: string | null; /** Set by the page: the indicator shows a lock key instead. */ lock?: LockKey }
export interface LockKey { key: "caps" | "num"; on: boolean }

/* ---------- search ---------- */
export type SearchKind = "app" | "window" | "file" | "setting" | "plugin";
/** `app`/`window`: `icon` is a monochrome data URL. Other kinds send an empty `icon` (the UI picks one by kind). `plugin`: drawn with a `plugin` + `group` ("Notes") name prefix. On an empty query Rust returns mixed-kind "recents". */
export interface SearchResult {
  id: string; kind: SearchKind; title: string; subtitle: string | null; appId: string; icon: string; hwnd: number | null;
  plugin?: PluginRef | null; group?: string | null;
}
export interface SearchIndexState { files: "on" | "off" }

/* ---------- clipboard ---------- */
export type ClipHint = "link" | "color" | "command";
interface ClipBase { id: string; createdAt: number; pinned: boolean; /** Source app name. */ source: string | null }
/** Text, image or file. `text`: the text value or file name; null for images. `thumb`: image thumbnail (data URL). */
export interface ClipPlain extends ClipBase {
  kind: "text" | "image" | "file"; text: string | null; hint?: ClipHint | null; sub: string | null; thumb: string | null;
  /** Screen snip taken with Win+Shift+S. */ screenshot: boolean; /** File no longer exists: row is dimmed. */ missing?: boolean;
}
/** Password class: content is in no list, event or log. `expiresAt` (Unix ms) is when it expires. */
export interface ClipPassword extends ClipBase { kind: "password"; expiresAt: number }
export type ClipItem = ClipPlain | ClipPassword;
export type ClipChange = { reason: "added" | "removed" | "updated" | "expired" | "cleared"; item: ClipItem | null };
export interface ClipReveal { text: string; /** Reveal duration given by Rust; the UI caps it at 5000 ms. */ ttlMs: number }
export interface LockState { locked: boolean; reason: "windows" | "manual" | "plugin" | null }
/** Settings › Clipboard (merged into Settings). */
export interface ClipSettings { clipHistory: boolean; clipMedia: boolean; clipPasswordMin: 5 | 15 | 30 | 60; clipHello: boolean; clipClearSecs: 0 | 30 | 60 | 120; /** Days an unpinned Shelf item stays; 0 = always. */ shelfKeepDays: 0 | 1 | 7; /** Explorer's right-click "Send to Shelf". */ explorerMenu: boolean }

/* ---------- timer (Peeka's own timer; mockup zam) ---------- */
export interface TimerState {
  label: string;
  /** Total duration (s). */ totalS: number;
  /** Remaining (s); frozen while paused. */ remainingS: number;
  running: boolean;
  /** When Rust wrote the state (Unix ms): while running, the UI counts down from this moment. */ at: number;
}
export type TimerAction = "pause" | "resume" | "add5" | "stop";

/* ---------- shelf (mockup g0, g) ---------- */
export interface ShelfItem { id: string; name: string; sub: string; kind: "pdf" | "video" | "sheet" | "image" | "other"; /** Kept at the top. */ pinned: boolean; missing?: boolean }

/* ---------- Bluetooth earbuds (mockup bt): no case battery ---------- */
export interface CcEdit { sid: string | null; file: string | null; add: number | null; del: number | null }
export interface CcStep { id: string; text: string; status: "pending" | "in_progress" | "completed" }
export interface CcDiff { file: string; add: number; del: number; lines: string[]; more: number }
export interface DownloadDone { id: string; name: string; size: number }
export interface FullscreenScreens { island: boolean; strips: string[] }
export interface ApprovalBadge { monitor: string; count: number }
/** The Windows virtual desktop in front (1-based) and how many there are. */
export interface VirtualDesktop { current: number; count: number }
export interface CpuHigh { app: string | null }
export interface MusicStopped { name: string; app: string | null }
export interface BluetoothEvent { name: string; /** 0..100; null if the device doesn't report it (just "connected"). */ battery: number | null }

/* ---------- mic and camera privacy dot ---------- */
/** `screen`: the screen is being shared or recorded (a flag, never an app name); Rust also reports it as `input_tick.presentation`. */
export interface PrivacyState { mic: string[]; camera: string[]; screen: boolean }

/* ---------- input (mascot pranks and eye tracking) ---------- */
export interface InputTick {
  lastInputAgoMs: number; cursor: { x: number; y: number } | null;
  /** Windows presentation mode (QUNS_PRESENTATION_MODE): no pranks. */ presentation?: boolean;
  /** Windows busy (QUNS_BUSY, fullscreen D3D or Store app): no pranks. */ busy?: boolean;
  /** The front window's keyboard language ("TR"); null with a single layout. */ keyboard?: string | null;
}


/* ---------- Wave 6: tray list, Windows notification mirror ---------- */
export interface TrayIcon { id: string; name: string; exe: string; promoted: boolean; /** PNG data URL (alpha painted monochrome); "" = none. */ icon: string }
export type MirrorBlocker = "access_denied" | "unavailable";
/** `registered` = the optional listener route (package identity); `history` = the no-setup route (Windows's notification history, read-only). */
export interface MirrorState { registered: boolean; access: string; history: boolean; enabled: boolean; on: boolean; blocker: MirrorBlocker | null }
/** Windows notification. Card only in the top right; no strip ripple (`ripple` always false); `tile` is an alpha mask, `tileMono` always true. */
export interface Notice { /** The owner silenced this app: no card, peek or unread dot. */ muted?: boolean; id: string; app: string; title: string; body: string | null; tile: string; tileMono: boolean; ripple: boolean; openLabel: string; canOpen: boolean; at: number; /** The notification has a one-time verification code (show "Copy code"; Rust always sends this, old fakes don't). The code itself never reaches the page as a SEPARATE field; only `notif_copy_code` puts it on the clipboard. The notification mirror is off by default; while off there are no notifications, and so no codes. */ hasCode?: boolean }
/** `quiet`: do not disturb / fullscreen / presentation: no card opens by itself. */
export interface MirrorView { items: Notice[]; quiet: boolean }

/* ---------- Fidelity 3 (Rust `fidelity.rs`, `plugins/host/assistant.rs`) ---------- */
export type RecentKind = "pdf" | "video" | "sheet" | "image" | "other" | "app";
/** Start "Recommended": recently used files (Windows Recent). `sub`: "Just now", "3h ago", "Yesterday". Rust sends no app rows. */
export interface RecentItem { id: string; name: string; sub: string; kind: RecentKind; icon?: string }
/** Counts on the main assistant's status card. `memory`: "Notes" count; `approvals`: "Waiting for approval" count (Rust always sends it, 0 on the old bridge). */
export interface AssistantCounts { jobs: number; memory: number; approvals?: number }
/** Claude Code hook bridge (as reported by the main assistant). `lastEventAgoS`: seconds since the last event, null if none yet. */
export interface BridgeState { installed: boolean; healthy: boolean; lastEventAgoS: number | null }
/** Rust `cc_hooks::Preview`: the file's changed lines (`+x` / `-x` / ` x` context, ` …` for skipped parts), at most 200 then `more`; `fingerprint` goes back with the confirm. */
export interface BridgePreview { fingerprint: string; add: number; del: number; lines: string[]; more: number }
/** One other coding agent's hook row (Rust `agent_bridges`): `file` is the config Install changes (`~` = user folder); `present` = the agent's own folder exists. */
export interface AgentBridge extends BridgeState { id: string; name: string; file: string; present: boolean }
/** Permission history row (newest first): who got or gave up which scope, and when. `at` is Unix ms. */
export interface PermissionEvent { at: number; plugin: string; scope: string; granted: boolean }
/** `open_tray` result + color icon (same rule as `AppRef.colorIcon`). Rust gives NO badge count: without `badge` no badge is drawn. */
export interface TrayIconX extends TrayIcon { badge?: number; colorIcon?: string | null }
/** `start`: ISO time (absent on all-day rows); `link`: https only on meeting hosts (Rust filters). Both absent on the old bridge. */
export interface CalendarNext { detail: string | null; next: { time: string; title: string; source: string; start?: string; link?: string }[] }
export interface ShelfSuggestion { id: string; text: string }
/** Ctrl+Space attachment kinds; the page sends only the kind, Rust resolves the path. `window_info` only comes from `window_pick`. */
export type ComposerKind = "screen_image" | "file" | "clipboard_link" | "shelf" | "window_info";
export interface Attached { kind: ComposerKind; label: string }
/** F8: one week's counts (Rust `notch_core::recap::Week`). `startDay` = its Monday, local days since 1970-01-01; `days` = coding activity per weekday, Monday first. */
export interface RecapWeek { startDay: number; sessions: number; sessionMs: number; allowed: number; denied: number; files: number; clips: number; days: number[] }

/* ---------- commands: Rust #[tauri::command] name = key ---------- */
export interface CatalogEntry { id: string; name: string; publisher: string; description: string; scopes: string[] }

export interface Commands {
  get_monitor: { args: { monitor: string }; ret: MonitorInfo };
  list_windows: { args: { monitor: string }; ret: WindowInfo[] };
  /** The window switcher (Alt+Q): every window, front-most first. */
  switch_windows: { args: void; ret: WindowInfo[] };
  /** null = Windows doesn't say (only one desktop so far). */
  virtual_desktop: { args: void; ret: VirtualDesktop | null };
  get_pins: { args: void; ret: PinnedApp[] };
  /** Order of pinned apps; pin / unpin / drag-reorder all call this. */
  set_pins: { args: { appIds: string[] }; ret: PinnedApp[] };
  /** Settings: the Windows taskbar's pins, in its order, added after Peeka's own (none removed, no duplicates); also runs once on first start while Peeka has no pins. `unsupported` in demo. */
  import_taskbar_pins: { args: void; ret: PinnedApp[] };
  /** The strip's right-edge "Show desktop": Win+D (a second call brings the windows back). `unsupported` in demo. */
  show_desktop: { args: void; ret: void };
  next_keyboard_layout: { args: void; ret: void };
  size_window: { args: { hwnd: number; maximize: boolean }; ret: void };
  activate_window: { args: { hwnd: number; toggle?: boolean }; ret: void };
  close_window: { args: { hwnd: number }; ret: void };
  new_window: { args: { appId: string }; ret: void };
  launch_app: { args: { appId: string }; ret: void };
  /** Start's menu "Open file location": Explorer with the app's shortcut (or exe) selected. `invalid` for a Store app, `unknown` for an id Notch never listed. */
  app_show_in_folder: { args: { appId: string }; ret: void };
  /** Start's menu "Run as administrator": Windows's UAC prompt; `refused` when declined. Same ids as `app_show_in_folder`. */
  launch_app_admin: { args: { appId: string }; ret: void };
  list_apps: { args: void; ret: AppRef[] };
  /** Wave 4: file, setting and plugin results too; empty query = recents (wave4-api.ts). */
  search: { args: { query: string }; ret: SearchResult[] };
  /** Open a search result: launch the app or bring the window forward. */
  open_result: { args: { id: string }; ret: void };
  get_status: { args: void; ret: Status };
  set_volume: { args: { value: number }; ret: void };
  set_brightness: { args: { value: number }; ret: void };
  audio_get: { args: void; ret: Audio };
  /** `unknown`: not an active output any more; `refused`: Windows (the undocumented IPolicyConfig) said no. */
  set_audio_output: { args: { id: string }; ret: void };
  set_mic_muted: { args: { muted: boolean }; ret: void };
  /** Per-app mixer rows; `denied` while Peeka is locked. */
  audio_sessions: { args: void; ret: AudioSession[] };
  /** `volume` 0..1; at least one field. `refused`: the app's sessions are gone or Windows said no. */
  audio_session_set: { args: { id: string; volume?: number; muted?: boolean }; ret: void };
  /** Access refusal returns a `denied` error: the UI then opens the ms-settings page. */
  set_radio: { args: { kind: "wifi" | "bluetooth"; on: boolean }; ret: void };
  set_dnd: { args: { on: boolean }; ret: void };
  set_keep_awake: { args: { on: boolean }; ret: void };
  set_dark_mode: { args: { on: boolean }; ret: void };
  /** Monitors other than the primary that answer DDC/CI; `index` goes back to `set_monitor_brightness`. */
  monitor_brightness_list: { args: void; ret: { index: number; value: number }[] };
  set_monitor_brightness: { args: { index: number; value: number }; ret: void };
  /** Commands card: names from `commands.txt`; `command_run` takes a row number and its name, never a command line. */
  command_list: { args: void; ret: string[] };
  command_run: { args: { index: number; name: string }; ret: { ok: boolean; output: string } };
  command_edit: { args: void; ret: void };
  set_power_mode: { args: { mode: "efficiency" | "balanced" | "performance" }; ret: void };
  /** Windows settings link. Rust accepts only a fixed list: ms-settings:, :network-wifi, :bluetooth, :quiethours. */
  open_windows_settings: { args: { uri: string }; ret: void };
  /** Read hidden icons: read-only tray list (fallback for Wave 0 test 4). */
  open_tray: { args: { monitor: string }; ret: TrayIcon[] };
  power: { args: { action: PowerAction }; ret: void };
  restore_taskbar: { args: void; ret: void };
  /** Quit Peeka (after the UI asks its own confirmation). */
  quit: { args: void; ret: void };
  /** Settings > About: restart Peeka in demo mode (`on`) or normally. Peeka quits right after; Err = nothing happened. */
  demo_restart: { args: { on: boolean }; ret: void };
  /** Settings JSON written to Downloads (returns its name) and shown in its folder. */
  settings_backup: { args: void; ret: string };
  /** Windows's Open dialog; a Peeka settings file replaces the settings and Peeka restarts. `invalid` = not one. */
  settings_restore: { args: void; ret: void };
  settings_reset: { args: void; ret: void };
  get_settings: { args: void; ret: Settings };
  set_settings: { args: { patch: Partial<Settings> }; ret: { ok: boolean; error: string | null } };
  /** Clickable rectangles (CSS pixels inside the window). Clicks outside pass through to the window below. Shared by the strip and island pages. */
  /** `dpr` and `view` (the open panel or card, Peeka's own label) only go into "Save diagnostics". */
  report_hit_rects: { args: { page: "strip" | "island"; monitor: string; rects: Rect[]; dpr?: number; view?: string }; ret: void };
  /** The calling strip window grows to the monitor's bottom (`tall`) or back to the bar and its glow. */
  window_tall: { args: { tall: boolean }; ret: void };
  /** Ctrl+Alt+Shift+D / Settings > About: writes one local text file (versions and geometry, no titles or text), returns its name and emits `diagnostics_saved`. `unsupported` in demo mode. */
  save_diagnostics: { args: void; ret: string };
  /** Explorer with the last diagnostics file selected; `unknown` before one was saved. */
  diagnostics_open_folder: { args: void; ret: void };
  /** Settings › Check-up: ids of what is broken (`shortcut:<id>`, `autostart`, `autostart_disabled`) and the "Fix" for one. */
  health_check: { args: void; ret: string[] };
  health_fix: { args: { id: string }; ret: { ok: boolean; error?: string | null } };
  /** Wi-Fi long-press picker: a fresh scan (up to 4 s), one row per network, connected first then strongest. `unsupported`: no Wi-Fi adapter; `denied` while locked. */
  wifi_networks: { args: void; ret: WifiNetwork[] };
  /** null = connected (waits up to 20 s). `wrong_password` also means a password is needed (secured network without `known`). The password goes only to Windows. `invalid`: empty or >32-byte SSID; `denied` while locked. */
  wifi_connect: { args: { ssid: string; password?: string }; ret: WifiError | null };
  /** Bluetooth long-press picker: paired devices. `denied` while locked. */
  bt_devices: { args: void; ret: BtDevice[] };
  /** Connect / disconnect a listed device. Audio devices only: `unsupported` for other kinds; `unknown`: not in the last `bt_devices`; `refused`: Windows didn't take it. The state change arrives later (call `bt_devices` again). */
  bt_set: { args: { id: string; connect: boolean }; ret: void };
  get_media: { args: void; ret: Media | null };
  /** `seek` needs `positionMs`. */
  media_control: { args: { action: "play_pause" | "next" | "previous" | "seek"; positionMs?: number }; ret: void };
  /** Highest priority first, newest first on ties (Rust sorts; the UI sorts anyway). */
  list_alerts: { args: void; ret: AlertsView };
  dismiss_alert: { args: { id: string }; ret: void };
  /** Rust opens the alert's `action` link (checked http/https only). */
  open_alert: { args: { id: string }; ret: void };
  clear_alerts: { args: void; ret: void };
  /** Starts when the system monitor card opens and stops when it closes; samples arrive via the `sysmon_tick` event. */
  sysmon_start: { args: void; ret: void };
  sysmon_stop: { args: void; ret: void };
  /** The music bars are shown / gone: the speaker's level arrives via `audio_level` meanwhile (only while music plays, never locked or presenting). */
  audio_level_start: { args: void; ret: void };
  audio_level_stop: { args: void; ret: void };
  /** Manual taskbar mode (also clears the emergency shortcut's "off"). No button in the UI yet. */
  taskbar_set_mode: { args: { mode: "full" | "auto" | "off" }; ret: void };
  /* Wave 4: search, clipboard, lock */
  search_index_state: { args: void; ret: SearchIndexState };
  /** Open a search result (app, window, file, setting, plugin; Rust knows the kind from the id). */
  search_open: { args: { id: string }; ret: void };
  /** "Ask the assistant": `not_connected` if no main assistant. Rust opens the Ctrl+Space chat on the island card with this text. */
  search_ask: { args: { query: string }; ret: { turn: number } };
  clip_list: { args: void; ret: ClipItem[] };
  /** Copy back. Works on passwords without revealing them; Peeka puts it on the clipboard with "don't track" flags. `denied` while locked. */
  clip_copy: { args: { id: string }; ret: void };
  /** Local calculator and conversion result: plain text through Peeka's Windows clipboard path. */
  clipboard_write: { args: { text: string }; ret: void };
  /** Strip menu "Pick a color": waits for the next click anywhere; "#RRGGBB", or null on right click / 30 s. The click doesn't reach the app under it. */
  pick_color: { args: void; ret: string | null };
  /** Pastes a text clip without its rich clipboard formats, then restores the clipboard. Passwords are refused. */
  clip_paste_plain: { args: { id: string }; ret: void };
  clip_pin: { args: { id: string; on: boolean }; ret: void };
  clip_delete: { args: { id: string }; ret: void };
  /** `passwords: true` = passwords only (Settings › Clipboard "Delete all passwords"); missing or false = everything ("Delete all"). */
  clip_clear: { args: { passwords?: boolean }; ret: void };
  /** Password plain text, for at most 5 s. `denied` while locked. */
  clip_reveal: { args: { id: string }; ret: ClipReveal };
  /** One-time share with the main assistant. `denied` for passwords, `not_connected` if not connected. */
  clip_share: { args: { id: string }; ret: void };
  /** Open a screen snip in the Windows editor. */
  clip_edit: { args: { id: string }; ret: void };
  /** Start a drag out (Windows' native drag image, for images and files). */
  clip_drag: { args: { id: string }; ret: void };
  /** Open an image or file item with its default app (images from a temp copy). `denied` while locked, for passwords and executables; `missing` if the file is gone; `invalid` for text. */
  clip_open: { args: { id: string }; ret: void };
  /** Put an image or file item on the shelf (`shelf_changed` fires). `denied` while locked and for passwords, `invalid` for text. */
  clip_to_shelf: { args: { id: string }; ret: void };
  /** Large preview of an image item: PNG data URL, long edge at most 1024 px (as is if smaller). `denied` while locked, `invalid` if not an image. */
  clip_preview: { args: { id: string }; ret: string };
  /** "Copy text" on an image item: Windows OCR on this PC, the text copied back. `false` = no text found. `denied` while locked and for passwords, `invalid` if not an image, `unsupported` without an OCR language. */
  clip_ocr: { args: { id: string }; ret: boolean };
  /** Open a finished download with its default app. `denied` while locked and for executables (exe, bat, ps1, lnk...); `missing` for an id Rust never reported or a deleted file. */
  download_open: { args: { id: string }; ret: void };
  /** Show a finished download selected in Explorer. `denied` while locked, `missing` if the id/file is gone. */
  download_show_in_folder: { args: { id: string }; ret: void };
  /** The update notice's "Download": opens the release page Rust remembers in the browser. `denied` while locked, `refused` if there is none. */
  /** The newer release (strip dot and "What's new" card), or null. `update_available` ("" after a dismiss) says to ask again. */
  update_info: { args: void; ret: UpdateNews | null };
  update_open: { args: void; ret: void };
  /** "Browse plugins": fetches the catalogue (the only time it is asked for). `missing` = could not load it; `denied` while locked. */
  plugin_catalog: { args: void; ret: CatalogEntry[] };
  /** "Get": opens that plugin's page in the browser. `unknown` for an id the last fetch did not list. */
  plugin_catalog_open: { args: { id: string }; ret: void };
  /** The update notice was dismissed (or used): that version is not announced again. */
  update_dismiss: { args: void; ret: void };
  /** Clipboard card or Clipboard tab visible/closed: Rust turns on `WDA_EXCLUDEFROMCAPTURE` for the island window and removes it on close. The page waits for the `on: true` reply BEFORE the first frame; the return value says whether the island is now excluded from capture. `false`, an error or no reply = not excluded: the page draws the card but NEVER draws password rows (safe side). */
  clip_visible: { args: { on: boolean }; ret: boolean };
  lock_state: { args: void; ret: LockState };
  lock_now: { args: void; ret: void };
  /** The owner's "Unlock" click on Peeka's lock card: clears "Lock" and the plugin lock; the Windows lock lifts when Windows unlocks. */
  lock_release: { args: void; ret: void };
  /* Wave 5 */
  /** Window snapshot (PrintWindow, PW_RENDERFULLCONTENT) as a PNG data URL; cached for minimized windows. */
  window_preview: { args: { hwnd: number }; ret: string };
  /** Open the Windows share sheet (no separate Nearby Share). With a file id on the shelf. */
  share_open: { args: { id: string }; ret: void };
  shelf_list: { args: void; ret: ShelfItem[] };
  /** Ask the main assistant about shelf files (one-time share); `not_connected` if not connected. */
  shelf_ask: { args: { ids: string[] }; ret: void };
  /** Shelf card (direction A). Every action takes ids from `shelf_list`; `unknown` for any other id, `denied` while locked. */
  /** "Add files": Windows' Open dialog, several files; cancelling is not an error. */
  shelf_add: { args: void; ret: void };
  /** Open with the default app; `denied` for a file Windows would run. */
  shelf_open: { args: { id: string }; ret: void };
  /** Quick look (Space on a tile): the file's own thumbnail as a data URL, null when Windows has none. `denied` while locked, `missing` for a gone file. */
  shelf_preview: { args: { id: string }; ret: string | null };
  shelf_locate: { args: { id: string }; ret: void };
  shelf_pin: { args: { id: string; on: boolean }; ret: void };
  /** Off the shelf (Peeka's own copies are deleted, the owner's files never). */
  shelf_remove: { args: { ids: string[] }; ret: void };
  /** Windows's folder dialog, then the files move there (no overwrite). How many went; null = cancelled. */
  shelf_move: { args: { ids: string[] }; ret: number | null };
  /** Undoes the last remove or move (kept for a minute). */
  shelf_undo: { args: void; ret: void };
  /** This strip: a dragged file is over this app's icon (a drop opens it with that app); null = over none. */
  drop_target: { args: { appId: string | null }; ret: void };
  /** The files onto the clipboard as files. */
  shelf_copy_files: { args: { ids: string[] }; ret: void };
  /** The Windows share sheet with every file. */
  shelf_share: { args: { ids: string[] }; ret: void };
  shelf_show_in_folder: { args: { id: string }; ret: void };
  /** One zip of the files, added to the top of the shelf (`shelf_changed`). */
  shelf_zip: { args: { ids: string[] }; ret: void };
  /** Windows' drag out (call on pointer move with the button down); the files stay. `refused` = nothing dropped. */
  shelf_drag: { args: { ids: string[] }; ret: void };
  timer_get: { args: void; ret: TimerState | null };
  timer_control: { args: { action: TimerAction }; ret: void };
  privacy_get: { args: void; ret: PrivacyState };
  /* Wave 6 */
  /** New timer (replaces a running one). 0 s or over 24 hours is `invalid`. */
  timer_start: { args: { label: string; seconds: number }; ret: TimerState };
  /** Tray list (fallback until Wave 0 test 4 lands). */
  tray_open: { args: { id: string }; ret: void };
  /** The app-owned tray context menu at this screen point. */
  tray_menu: { args: { id: string; x: number; y: number }; ret: void };
  mirror_state: { args: void; ret: MirrorState };
  mirror_enable: { args: void; ret: MirrorState };
  mirror_disable: { args: void; ret: MirrorState };
  mirror_list: { args: void; ret: MirrorView };
  mirror_dismiss: { args: { id: string }; ret: void };
  mirror_open_app: { args: { id: string }; ret: void };
  /** "Let the assistant reply": main assistant only, one-time. `denied` while locked, `not_connected` without an assistant. */
  mirror_ask: { args: { id: string }; ret: { turn: number } };
  /** "Copy code": puts the notification's one-time code on the clipboard (with the same "no history/cloud/tracking" flags as passwords; it doesn't enter Peeka's own clipboard); cleared after 60 s if the clipboard still holds that code. `denied` while locked; `missing` without an id or code. The code never returns to the page and is never logged. */
  notif_copy_code: { args: { id: string }; ret: void };
  /* Fidelity 3 */
  /** Start "Recommended" (at most 8; the page shows 4). */
  recent_files: { args: void; ret: RecentItem[] };
  open_recent: { args: { id: string }; ret: void };
  /** The app's jump-list files (names only); `[]` for an app without an AUMID. */
  app_recent: { args: { appId: string }; ret: RecentItem[] };
  app_recent_open: { args: { id: string }; ret: void };
  /** Save Start's pinned grid with folders (Rust cleans it: each app once, a one-app folder becomes the app); returns the settings, also sent as `settings_changed`. */
  set_start_items: { args: { items: StartItem[] }; ret: Settings };
  /** Open the Windows Start menu (Win key). */
  open_start_menu: { args: void; ret: void };
  /** The strip clock: Windows's notification center and calendar (Win+N; it opens even with the taskbar hidden). */
  open_calendar: { args: void; ret: void };
  /** "Quit app": sends close to all of that app's windows (never force-kills). */
  quit_app: { args: { appId: string }; ret: void };
  /** Hide the island for 1 hour (`on: true`) or bring it back. */
  island_hide: { args: { on: boolean }; ret: void };
  island_hidden: { args: void; ret: boolean };
  /** `open_tray` + color icon; no badge count. */
  tray_icons: { args: { monitor: string }; ret: TrayIconX[] };
  /** Latest counts reported by the main assistant; `not_yet` before that. */
  assistant_counts: { args: void; ret: AssistantCounts };
  assistant_open: { args: { kind: "approval" | "jobs" | "memory" }; ret: void };
  calendar_next: { args: void; ret: CalendarNext };
  claude_bridge_state: { args: void; ret: BridgeState };
  /** "Install" in Settings: Peeka's own Claude Code hook (`peeka.exe --cc-hook`) is merged into settings.json; only on the confirm under the preview (`agent_bridge_preview`), whose `fingerprint` it sends back: `refused` if the file changed since (or in demo mode). The failure reason arrives via `notch://notice`. */
  claude_bridge_install: { args: { fingerprint: string }; ret: BridgeState };
  /** "Remove": only Peeka's own entries go; same preview and fingerprint. */
  claude_bridge_remove: { args: { fingerprint: string }; ret: BridgeState };
  /** What Install (`remove` false) or Remove would change in that agent's file; nothing is written. */
  agent_bridge_preview: { args: { agent: string; remove: boolean }; ret: BridgePreview };
  /** Codex CLI, Cursor, Gemini CLI, GitHub Copilot CLI: Peeka's status-only hook per agent (Claude Code has its own row). */
  agent_bridges: { args: void; ret: AgentBridge[] };
  /** Offline plan meters from local agent session files only. */
  agent_usage: { args: { refresh: boolean }; ret: { agent: string; contextPercent?: number; windows: { usedPercent: number; windowMinutes: number; resetsAt?: number; resetsInSeconds?: number }[] }[] };
  /** Same rules as `claude_bridge_install` (preview fingerprint, backup, merge, `refused` in demo mode), for one agent `id`. */
  agent_bridge_install: { args: { agent: string; fingerprint: string }; ret: AgentBridge };
  agent_bridge_remove: { args: { agent: string; fingerprint: string }; ret: AgentBridge };
  permission_history: { args: void; ret: PermissionEvent[] };
  /** Whether the main assistant has connected for the first time (once ever); cleared by `first_connect_ack`. */
  first_connect_get: { args: void; ret: boolean };
  first_connect_ack: { args: void; ret: void };
  /** The main assistant's suggestion for a shelf file; null if there is none (or it doesn't arrive within 3 s). */
  shelf_suggest: { args: { id: string }; ret: ShelfSuggestion | null };
  /** "Add to Notes": hands the shelf file to the main assistant (one-time). */
  shelf_memory: { args: { id: string }; ret: void };
  /** "Launch": Rust opens the `launch` exe from the main assistant's manifest (only on the owner's click); `missing` without a main assistant, `launch` or file. */
  assistant_start: { args: void; ret: void };
  /** Attachment kinds Rust accepts in `composer_submit`. */
  composer_kinds: { args: void; ret: ComposerKind[] };
  /** "Open terminal": brings Claude Code's terminal window forward using the row's `session` id. Errors: `unknown` | `not_connected` | `missing` | `refused` | `unsupported` (demo). */
  cc_focus_terminal: { args: { sessionId: string }; ret: void };
  /** "Send" on a session row: `text` typed into that Claude Code session's own console, then Enter. Errors: `unknown` (Peeka's hook never placed it) | `denied` (locked, presenting, shared) | `invalid` (empty, over 2000 chars, a control char) | `missing` (it ended) | `refused` (its console can't be joined) | `unsupported` (demo). */
  cc_send: { args: { sid: string; text: string }; ret: void };
  /** The last Edit/Write of hook session `sid` (`cc_edit.sid`), read on demand from the hook's local cache: at most 200 lines (`more` = lines past that). `denied` while locked or presenting, `missing` when nothing is cached (or it is older than 30 min). */
  cc_diff: { args: { sid: string }; ret: CcDiff };
  /** Claude Code's task list of that session, from the hook's local cache; empty = none, `denied` while locked. */
  cc_plan: { args: { sid: string }; ret: CcStep[] };
  /** One Esc to that session's console (interrupts the turn); errors as `cc_send`. */
  cc_stop: { args: { sid: string }; ret: void };
  /** The session folder's git branch; `missing` = Peeka doesn't know the folder yet. */
  cc_info: { args: { sid: string }; ret: { branch: string | null } };
  cc_open_folder: { args: { sid: string }; ret: void };
  /** Raise that hook session's terminal or editor window. */
  cc_focus: { args: { sid: string }; ret: void };
  /** "Open in editor": that file with its default app. `denied` while locked/presenting or for a runnable file, `missing` when it's gone. */
  cc_diff_open: { args: { sid: string }; ret: void };
  /** Elevated window menu and alert button: opens Task Manager. */
  open_task_manager: { args: void; ret: void };
  /** Tab order across windows: granted only while focus is already in a Peeka window (focus is never stolen from another app); otherwise `refused`. When the island leaves its last control, to the `monitor` strip. */
  focus_strip: { args: { monitor: string }; ret: void };
  /** When the strip hands focus back with Tab, focus goes to the island window (one for all screens). */
  focus_island: { args: void; ret: void };
  /** F8 weekly recap: last week's counts while the card is still to be offered this week (a new week began, not closed yet, anything counted); null otherwise or while locked. */
  recap_get: { args: void; ret: RecapWeek | null };
  /** The card was closed: not again this week. */
  recap_ack: { args: void; ret: void };
  /** "Copy image": a 1080x1350 PNG (bytes) onto the clipboard; never saved. `invalid` for another size, `denied` while locked, `refused` when the clipboard is busy. */
  recap_copy_image: { args: { png: number[] }; ret: void };
  /** `on` true when a typing panel (Search, Ask box) opens: only now may the window take keyboard focus; false on close: focus returns to the previous app. `label` = "island" | "strip-<monitor>". Errors: `unknown` (no other label/window) or `refused`. */
  typing_focus: { args: { label: string; on: boolean }; ret: void };
  /** Take a screenshot; cancel = null. */
  composer_scan: { args: void; ret: Attached | null };
  /** File picker; cancel = null. */
  composer_attach_file: { args: void; ret: Attached | null };
  /** Called on pointerdown on the mascot; resolves on release. null = no drag (a plain click), [] = cancelled (Esc, or released over no app window), else the chips for the window it was dropped on (already kept by Rust for the next send). */
  window_pick: { args: void; ret: Attached[] | null };
  /** The Modules card's Claude chat (the owner's Claude Code CLI, no tools). No tokens spent: version and sign-in checks only. */
  claude_chat_state: { args: void; ret: ClaudeChatState };
  /** Sends `text` (trimmed, 1-8000 chars, else `invalid`); the reply streams as `claude_chat_delta`, then one `claude_chat_done`. `refused` while a reply runs, `missing` without Claude Code, `denied` while locked. */
  claude_chat_send: { args: { text: string }; ret: void };
  /** Kills the running reply (`claude_chat_done` with `stopped`); the conversation continues with the next message. */
  claude_chat_stop: { args: void; ret: void };
  /** A new conversation: stops a running reply and forgets the session. */
  claude_chat_new: { args: void; ret: void };
}
export interface ClaudeChatState { available: boolean; version: string | null; signedIn: boolean; busy: boolean }
/** `ok` false with `stopped` false carries the CLI's error text (sign-in, limits, timeout). */
/** A `wifi_networks` row. `signal` 0-100; `known`: Windows has a profile, `wifi_connect` needs no password. */
export interface WifiNetwork { ssid: string; signal: number; secure: boolean; connected: boolean; known: boolean }
export type WifiError = "wrong_password" | "failed" | "unsupported";
/** A paired Bluetooth device (`bt_devices`). `battery` 0-100 or null when Windows has none. */
export interface BtDevice { id: string; name: string; kind: "audio" | "input" | "phone" | "computer" | "other"; battery: number | null; connected: boolean }
/** `screen_tint`: left / centre / right colour (#rrggbb) of a thin band under that monitor's strip, every 2 s. `colors` null = sampling off or unavailable (use --glow-color). Nothing is sent while paused (locked, presentation, fullscreen, screen sharing, clipboard on screen): keep the last colours. */
export interface ScreenTint { monitor: string; colors: [string, string, string] | null }
export interface ClaudeChatDone { ok: boolean; error: string | null; stopped: boolean }
export type CommandName = keyof Commands;
// Must match Rust's list (commands.generated.ts) exactly: tsc stops here if one is missing or extra. Plugin commands and
// events (plugin-api.ts) are in Rust too (Wave 3); the check covers both.
type GeneratedName = (typeof COMMAND_NAMES)[number];
const _sameCommands: [Exclude<keyof AllCommands, GeneratedName>, Exclude<GeneratedName, keyof AllCommands>] extends [never, never] ? true : never = true;
void _sameCommands;
type GeneratedEvent = (typeof EVENT_NAMES)[number];
const _sameEvents: [Exclude<keyof AllEvents, GeneratedEvent>, Exclude<GeneratedEvent, keyof AllEvents>] extends [never, never] ? true : never = true;
void _sameEvents;
export type AllCommands = Commands & PluginCommands;
export type AllEvents = Events & PluginEvents;
type ArgsOf<K extends keyof AllCommands> = AllCommands[K]["args"];
export type CallArgs<K extends keyof AllCommands> = ArgsOf<K> extends void ? [] : [args: ArgsOf<K>];

/* ---------- events: Rust emit name = key ---------- */
export interface Events {
  windows_changed: { monitor: string };
  /** One listed tray entry's live icon or tooltip changed (or fell back to the registry snapshot). */
  tray_icon: TrayIconX;
  pins_changed: null;
  status_changed: Status;
  settings_changed: Settings;
  /** Global shortcut pressed; `monitor` is the screen with the cursor, only that screen's strip reacts. */
  shortcut: { name: Exclude<ShortcutId, "emergency"> | "start" | "settings"; monitor: string }; // "start": a lone Win tap (Rust winkey hook); "settings": Peeka was launched again (monitor "": Island only)
  media_changed: Media | null;
  alerts_changed: AlertsView;
  sysmon_tick: SysmonTick;
  /** The default speaker's peak [left, right], 0..1 linear, about 30 a second (the level only, never the sound). */
  audio_level: [number, number];
  volume_osd: VolumeOsd;
  /** Caps / Num Lock was toggled. */
  lock_key: LockKey;
  /** The strip behind the island retreated (dodge / edge mode). */
  strip_away: boolean;
  /** Whether the strips are hidden because of fullscreen (Rust). */
  "notch://fullscreen": boolean;
  /** Short plain-text notice from Rust. */
  "notch://notice": string;
  /** Mouse pressed outside the strip (real window): monitor of the pressed strip, "" = not a strip. */
  "notch://outside_press": string;
  /** The cursor left the island's clickable rects (Rust poll; the window turns click-through, so the page gets no pointerleave). */
  "notch://island_leave": null;
  /* Wave 4 */
  clip_changed: ClipChange;
  lock_changed: LockState;
  /* Wave 5 */
  /** No separate battery/charging/bluetooth event: charging and low battery derive from `status_changed`. */
  bluetooth_connected: BluetoothEvent;
  /** Headphones disconnected and playing music was paused ("Music stopped" + "Resume": `media_control` play_pause). `app`: player app name, null if unknown. Doesn't fire if music keeps playing from the speakers. */
  music_stopped: MusicStopped;
  /** CPU stayed at 95% or more for at least 60 s (one cheap background read every 15 s; measured cost ~0.001% of a core). `app`: exe name of the top program (no ".exe"), null if unclear. At most once every 10 min. */
  cpu_high: CpuHigh;
  /** What a fullscreen app hides, per monitor (39): a fullscreen video on the second screen hides only that screen's strip, the main island stays. `island`: whether the island is hidden (same value as `notch://fullscreen`); `strips`: monitor ids of hidden strips. A strip page can read its own monitor from this list. */
  fullscreen_screens: FullscreenScreens;
  virtual_desktop_changed: VirtualDesktop | null;
  /** While an approval waits and the mouse is on another monitor (40): an "N approvals" badge on that monitor's secondary strip (the island window stays on the primary screen only; opening the card on that screen isn't part of this event, it's UI work). `null` = no badge. Doesn't fire for a monitor without a strip or one hidden by fullscreen. */
  approval_badge: ApprovalBadge | null;
  /** A new file finished in Downloads (size unchanged across two looks; .crdownload/.part/.tmp don't count). No path: use `id` with `download_open` / `download_show_in_folder`. Doesn't fire while `watchDownloads` is off or while locked. */
  download_done: DownloadDone;
  /** A newer release exists (the version, e.g. "0.4.0"); at most once a day, never for a dismissed version, never while `updateCheck` is off. */
  update_available: string;
  privacy_changed: PrivacyState;
  input_tick: InputTick;
  timer_changed: TimerState | null;
  shelf_changed: null;
  /** A dragged file reached / left the island (Windows drag event in Rust); while on, the shelf peek shows two drop targets. */
  shelf_drag: boolean;
  /** A dragged file over one strip, in CSS pixels; `pos` null = it left. */
  file_over: { monitor: string; pos: [number, number] | null };
  notifications_changed: MirrorView;
  /* Fidelity 3 */
  island_hidden_changed: boolean;
  /** Clipboard drag ended (dropped or cancelled): the source thumbnail shows again. */
  clip_drag_end: null;
  /** The main assistant connected for the first time. */
  first_connect: null;
  /** Job done (while `celebrate` is on; the mascot hops on the strip, at most 3 times an hour). */
  job_done: { title: string; took: string; /** Duration in seconds (for the 2-minute rule); null if the main assistant didn't send it. */ seconds?: number | null };
  /** The main assistant's offline mode. */
  assistant_offline: boolean;
  /** Whether there's a meeting (main assistant `meeting.set`): mascot pranks go quiet. */
  meeting_changed: boolean;
  /** The main assistant's `cc.event`: a Claude Code hook event (drives the mascot state). `tool` is the tool name, `reason` the error class; no free text. */
  /** `agent`: claude | codex | cursor | gemini | copilot | opencode (absent = claude). */
  cc_event: { agent?: string | null; kind: string; tool?: string | null; reason?: string | null; sid?: string | null; origin?: string | null; name?: string | null };
  /** Peeka's own hook only: an Edit/Write inside the session folder. `file` is relative to it; `file`/`add`/`del` are null while locked or presenting (generic label only). The diff itself comes only from `cc_diff`. */
  cc_edit: CcEdit;
  /** Claude chat: reply text as it streams. */
  claude_chat_delta: { text: string };
  claude_chat_done: ClaudeChatDone;
  /** The file name `save_diagnostics` just wrote. */
  diagnostics_saved: string;
  screen_tint: ScreenTint;
}
export type EventName = keyof Events;

export interface Bridge {
  call<K extends keyof AllCommands>(cmd: K, ...args: CallArgs<K>): Promise<AllCommands[K]["ret"]>;
  on<E extends keyof AllEvents>(evt: E, cb: (payload: AllEvents[E]) => void): Promise<() => void>;
  /** Clock: `new Date()` for real; the fake can freeze it for previews. */
  now(): Date;
}

/* ---------- real (Tauri) app ---------- */
const tauriBridge: Bridge = {
  async call(cmd, ...args) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke(cmd, args[0] as Record<string, unknown> | undefined) as never;
  },
  async on(evt, cb) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen(evt, (e) => cb(e.payload as never));
  },
  now: () => new Date(),
};

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const base: Bridge = inTauri ? tauriBridge : fakeBridge;
/** For every command that returns `unsupported` in demo mode, the island shows a short notice ("Not available in demo mode"). */
export const UNSUPPORTED_EVENT = "notch-unsupported";
export const bridge: Bridge = {
  ...base,
  call: (cmd, ...args) => base.call(cmd, ...args).catch((e) => { if (e === "unsupported" && typeof window !== "undefined") window.dispatchEvent(new Event(UNSUPPORTED_EVENT)); throw e; }),
};
