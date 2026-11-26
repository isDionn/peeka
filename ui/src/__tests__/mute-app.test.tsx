// A muted app stays in the list but sets no unread dot; the card's bell button toggles it.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { NotificationList } from "../components/Notifications";

beforeEach(() => fakeBridge.reset());
afterEach(cleanup);
const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 60)); });

describe("mute an app", () => {
  it("mutes from the card and unmutes again", async () => {
    render(<NotificationList onReview={() => undefined} />);
    await settle();
    act(() => fakeBridge.pushNotice({ id: "win.1", app: "Discord", title: "Hi" }));
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Mute Discord, Hi" }));
    await settle();
    expect((await fakeBridge.call("get_settings")).mutedApps).toEqual(["Discord"]);
    expect((await fakeBridge.call("mirror_list")).items[0].muted).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Unmute Discord, Hi" }));
    await settle();
    expect((await fakeBridge.call("get_settings")).mutedApps).toEqual([]);
  });
});
