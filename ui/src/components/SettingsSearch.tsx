import { BRAND } from "../brand";
import type { SettingsPage } from "./SettingsPanel";

export type Where = SettingsPage | "about";
/** One settings row (its title as drawn) or a whole page, and other words someone may type for it. */
export interface Entry { title: string; where: Where; words?: string; more?: boolean }

const rows = (where: Where, list: [string, string?][], more?: boolean): Entry[] => list.map(([title, words]) => ({ title, where, words, more }));

// shortcut: a hand-written list; settings-search.test renders each page and fails when a title here no longer exists there.
export const SETTINGS_INDEX: Entry[] = [
  ...rows("appearance", [["Strip"], ["Hide island for now"], ["Color app icons", "colour"], ["Strip on other displays", "monitor screen"], ["Windows taskbar", "restore hide"], ["Windows taskbar pins", "import"], [`Lock ${BRAND.productName}`, "privacy"]]),
  ...rows("appearance", [["Island only"], ["Taskbar mode", "auto-hide"], ["Handle volume keys"], ["Alert endpoint for scripts", "http api"], ["Hide from screen sharing", "capture recording screenshot privacy"], ["Windows notifications"], ["Download complete alert"], ["Check for updates", "version"], ["Screen colour glow", "color tint"], ["Start with Windows", "autostart startup boot"]], true),
  ...rows("shortcuts", [["Search", "hotkey"], ["Ask the assistant", "hotkey"], ["Go to approval", "hotkey"], ["Go to the next agent session", "hotkey"]]),
  ...rows("clipboard", [["Clipboard history"], ["Keep images and files"], ["Password lifetime"], ["Windows Hello for passwords", "pin vault lock"], ["Clear copied secrets", "password key"], ["Delete all", "history"]]),
  ...rows("mascot", [["Mascot pranks", "ghost"], ["Celebrate finished tasks"]]),
  ...rows("about", [["Diagnostics", "bug report log"], ["Backup", "restore export import"], ["Reset settings"], ["Updates", "version"], ["Emergency shortcut"], ["Demo mode"]]),
  { title: "Plugins", where: "plugins", words: "claude codex agent hooks connect permissions" },
  { title: "Modules", where: "modules", words: "cards island order" },
  { title: "Check-up", where: "checkup", words: "problem broken fix" },
];

/** Every typed word has to appear in the title, the extra words or the page name. */
export function findSettings(q: string, pages: Where[]): Entry[] {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  return SETTINGS_INDEX.filter((e) => pages.includes(e.where) && words.every((w) => `${e.title} ${e.words ?? ""} ${e.where}`.toLowerCase().includes(w)));
}
