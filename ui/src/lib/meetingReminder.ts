import type { CalendarNext, PluginRef, ProtrusionItem } from "../bridge";
import { flat } from "./plugin";

/** Meeting reminder (plan row 22): for the next meeting from the assistant's calendar (`calendar_next`), a peek 5 min before, the main strip 1 min before. No sound. */
export const SOON_S = 300, NOW_S = 60, GRACE_S = 60;
export const REMINDER_GENERIC = "Meeting coming up";
/** The reminder doesn't come from a plugin; it's Peeka's own record (not the main assistant, no mascot). */
export const REMINDER_PLUGIN: PluginRef = { id: "peeka.calendar", name: "Calendar", main: false };
type CalendarEntry = CalendarNext["next"][number];
export type ReminderItem = ProtrusionItem & { link?: string };

/** "Snooze": the meeting's reminder goes away and comes back this much later, even when it has started by then. */
export const SNOOZE_S = 300;
export interface Snoozed { event: CalendarEntry; until: number }
let shown: CalendarEntry | null = null; // the meeting in the current reminder (kept off the item: a locked one carries no title)
let snoozed: Snoozed | null = null; // shortcut: one at a time, in memory; a second snooze replaces the first
const listeners = new Set<() => void>();
export const getSnoozed = () => snoozed;
export const clearSnooze = () => { shown = snoozed = null; };
export const onSnooze = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f); }; };
export const snooze = (now = Date.now()) => { snoozed = shown && { event: shown, until: now + SNOOZE_S * 1000 }; listeners.forEach((f) => f()); };
const same = (a: CalendarEntry, b: CalendarEntry) => a.start === b.start && a.title === b.title;

/** `generic`: lock or presentation; no title and no link at all. The first row starting in ≤ 5 min or started ≤ 1 min ago; otherwise null. */
export function meetingReminder(cal: CalendarNext | null, nowMs: number, generic: boolean, held: Snoozed | null = null): ReminderItem | null {
  // the calendar may drop a meeting once it starts: a snoozed one is listed from memory
  const rows = cal?.next ?? [];
  for (const e of held && !rows.some((r) => same(r, held.event)) ? [held.event, ...rows] : rows) {
    const startMs = e.start ? Date.parse(e.start) : NaN;
    const left = (startMs - nowMs) / 1000; // NaN: the row never enters the countdown
    const mine = held && same(e, held.event) ? held : null;
    if (mine && nowMs < mine.until) continue;
    const again = !!mine && nowMs < mine.until + SOON_S * 1000;
    if (!(left <= SOON_S && (left > -GRACE_S || again))) continue;
    const now = left <= NOW_S;
    const when = left <= 0 ? "Started" : `In ${now ? 1 : Math.ceil(left / 60)} min`;
    const link = !generic && e.link ? e.link : undefined;
    shown = e;
    return {
      plugin: REMINDER_PLUGIN, state: "attention", title: generic ? REMINDER_GENERIC : `${when}: ${flat(e.title, 60)}`,
      icon: now ? "calendar" : "clock", // "calendar" = the island's "meeting" rank (priority.ts); at 5 min an ordinary peek
      actions: link ? [{ id: "join", label: "Join", style: "primary" }] : [], link,
    };
  }
  return null;
}

/** "Join": Peeka has no page command that opens links (the shell opens only fixed settings URIs and alert links); once Rust gets `calendar_join`, this one line hooks into it. */
export let openJoinLink: (url: string) => Promise<void> = () => Promise.reject(new Error("open-url command missing"));
export const setOpenJoinLink = (f: typeof openJoinLink) => { openJoinLink = f; };
