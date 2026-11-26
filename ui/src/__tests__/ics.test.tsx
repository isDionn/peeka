import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { CalendarPanel } from "../components/CalendarPanel";
import { dayKey, eventsOn, parseIcs, saveEvents } from "../lib/ics";

afterEach(() => { cleanup(); localStorage.clear(); fakeBridge.reset(); });
const ics = (...lines: string[]) => ["BEGIN:VCALENDAR", ...lines, "END:VCALENDAR"].join("\r\n");

describe(".ics import", () => {
  it("reads folded lines, UTC / wall / all-day dates, skips alarms and cancelled events", () => {
    const r = parseIcs(ics(
      "BEGIN:VEVENT", "SUMMARY:Dentist\\, down", " town", "DTSTART;TZID=\"Europe/Istanbul\":20261105T143000", "DTEND:20261105T150000", "BEGIN:VALARM", "SUMMARY:ring", "END:VALARM", "END:VEVENT",
      "BEGIN:VEVENT", "SUMMARY:Holiday", "DTSTART;VALUE=DATE:20261105", "DTEND;VALUE=DATE:20261107", "RRULE:FREQ=YEARLY", "END:VEVENT",
      "BEGIN:VEVENT", "SUMMARY:Call", "DTSTART:20261105T120000Z", "END:VEVENT",
      "BEGIN:VEVENT", "SUMMARY:Gone", "STATUS:CANCELLED", "DTSTART:20261105T090000", "END:VEVENT",
    ));
    expect(r.repeating).toBe(1);
    expect(r.events[0]).toEqual({ title: "Dentist, downtown", day: "2026-11-05", last: "2026-11-05", time: "14:30" });
    expect(r.events[1]).toEqual({ title: "Holiday", day: "2026-11-05", last: "2026-11-06", time: null });
    const utc = new Date(Date.UTC(2026, 10, 5, 12));
    expect(r.events[2].time).toBe(`${String(utc.getHours()).padStart(2, "0")}:${String(utc.getMinutes()).padStart(2, "0")}`);
    expect(eventsOn(r.events, "2026-11-06").map((e) => e.title)).toEqual(["Holiday"]);
    expect(r.events).toHaveLength(3);
  });
  it("the calendar lists the picked day's events and hides them while the screen is shared", async () => {
    const today = dayKey(fakeBridge.now());
    saveEvents([{ title: "Standup", day: today, last: today, time: "09:00" }]);
    render(<CalendarPanel />);
    expect(screen.getByRole("list", { name: "Events" }).textContent).toBe("09:00Standup");
    await act(async () => { await new Promise((r) => setTimeout(r, 30)); });
    act(() => fakeBridge.emit("privacy_changed", { mic: [], camera: [], screen: true }));
    expect(screen.queryByText("Standup")).toBeNull();
  });
});
