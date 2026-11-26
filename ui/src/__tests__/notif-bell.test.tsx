// The strip's bell: there while something is listed, dotted until the list was opened.
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { Strip } from "../components/Strip";

beforeEach(() => fakeBridge.reset());
afterEach(cleanup);
const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 60)); });
const strip = (openPanel: "notif" | null) => <Strip monitor={{ id: "m1", primary: true, scale: 1 } as never} windows={[]} pins={[]} status={null} openPanel={openPanel} onPanel={() => undefined} onMenu={() => undefined} onReorder={() => undefined} />;

describe("strip bell", () => {
  it("unread dot on arrival, gone once the list was open, back for the next one", async () => {
    await fakeBridge.call("clear_alerts");
    const view = render(strip(null));
    await settle();
    expect(screen.queryByRole("button", { name: /^Notifications/ })).toBeNull();
    act(() => fakeBridge.pushAlert({ id: "a", title: "One" }));
    await settle();
    expect(screen.getByRole("button", { name: "Notifications, new" })).toBeTruthy();
    view.rerender(strip("notif"));
    await settle();
    view.rerender(strip(null));
    await settle();
    expect(screen.getByRole("button", { name: "Notifications" })).toBeTruthy();
    act(() => fakeBridge.pushAlert({ id: "b", title: "Two" }));
    await settle();
    expect(screen.getByRole("button", { name: "Notifications, new" })).toBeTruthy();
  });
});
