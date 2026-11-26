/**
 * Events from an .ics file the user picked: read in the page, never sent anywhere.
 * shortcut: a repeating event (RRULE) shows on its first date only (the import says how many); a TZID time is shown as
 * written (right when it is this PC's zone). Add recurrence and zones if the owner's calendars need them.
 */
export interface IcsEvent { title: string; /** Local "YYYY-MM-DD", first and last day. */ day: string; last: string; /** "HH:MM"; null = all day. */ time: string | null }
export interface IcsImport { events: IcsEvent[]; repeating: number }

export const MAX_ICS_BYTES = 2_000_000;
const MAX_EVENTS = 2000;
const two = (n: number) => String(n).padStart(2, "0");
export const dayKey = (d: Date) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;

/** A DTSTART / DTEND value: "20261105", "20261105T143000" (wall time) or "…Z" (UTC, moved to local). */
function when(v: string): { at: Date; timed: boolean } | null {
  const m = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)\d\d(Z)?)?$/.exec(v.trim());
  if (!m) return null;
  const [y, mo, d, h, mi] = [1, 2, 3, 4, 5].map((i) => Number(m[i] ?? 0));
  return { at: m[6] ? new Date(Date.UTC(y, mo - 1, d, h, mi)) : new Date(y, mo - 1, d, h, mi), timed: m[4] !== undefined };
}

const unescape = (s: string) => s.replace(/\\([\\;,nN])/g, (_, c: string) => (c === "n" || c === "N" ? " " : c));

export function parseIcs(text: string): IcsImport {
  const events: IcsEvent[] = [];
  let repeating = 0, depth = 0;
  let cur: Record<string, string> | null = null;
  // a line starting with a space or tab continues the one before it
  for (const line of text.replace(/\r?\n[ \t]/g, "").split(/\r?\n/)) {
    if (line === "BEGIN:VEVENT") { cur = {}; depth = 0; continue; }
    if (!cur) continue;
    if (line.startsWith("BEGIN:")) { depth++; continue; } // an alarm inside the event has its own SUMMARY
    if (line.startsWith("END:") && depth > 0) { depth--; continue; }
    if (line === "END:VEVENT") {
      const start = when(cur.DTSTART ?? "");
      if (start && cur.STATUS !== "CANCELLED" && events.length < MAX_EVENTS) {
        const end = when(cur.DTEND ?? "");
        // DTEND is exclusive: an all-day end is the morning after, a timed end at midnight belongs to the day before
        const lastAt = end && end.at > start.at ? new Date(end.at.getTime() - 1) : start.at;
        events.push({ title: unescape(cur.SUMMARY ?? "").trim().slice(0, 200) || "Untitled event", day: dayKey(start.at), last: dayKey(lastAt), time: start.timed ? `${two(start.at.getHours())}:${two(start.at.getMinutes())}` : null });
        if (cur.RRULE) repeating++;
      }
      cur = null;
      continue;
    }
    const m = /^([A-Z-]+)(?:;(?:"[^"]*"|[^":])*)?:(.*)$/.exec(line);
    if (m && depth === 0) cur[m[1]] = m[2];
  }
  return { events, repeating };
}

/** The events of one day: all-day first, then by time. */
export const eventsOn = (all: readonly IcsEvent[], day: string) =>
  all.filter((e) => e.day <= day && day <= e.last).sort((a, b) => (a.time ?? "").localeCompare(b.time ?? ""));

const KEY = "peeka.icsEvents";
export function loadEvents(): IcsEvent[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((e): e is IcsEvent => !!e && typeof e.title === "string" && typeof e.day === "string" && typeof e.last === "string") : [];
  } catch { return []; }
}
/** False = storage is full. */
export function saveEvents(events: IcsEvent[]): boolean {
  try { localStorage.setItem(KEY, JSON.stringify(events)); return true; } catch { return false; }
}
