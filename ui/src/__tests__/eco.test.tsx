import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { useEco } from "../hooks";

const battery = (plugged: boolean) => ({ percent: 50, charging: false, plugged, remaining: null });
const on = () => document.documentElement.hasAttribute("data-eco");

describe("game / battery mode", () => {
  afterEach(() => { cleanup(); fakeBridge.reset(); });
  it("follows the battery and full screen, and the switch turns it off", async () => {
    const h = renderHook(({ enabled, plugged }) => useEco(enabled, battery(plugged) as never), { initialProps: { enabled: true, plugged: true } });
    expect(on()).toBe(false);
    h.rerender({ enabled: true, plugged: false });
    expect(on()).toBe(true);
    h.rerender({ enabled: false, plugged: false });
    expect(on()).toBe(false);
    h.rerender({ enabled: true, plugged: true });
    await act(async () => { fakeBridge.emit("fullscreen_screens", { island: false, strips: ["m1"] }); });
    expect(on()).toBe(true);
    await act(async () => { fakeBridge.emit("fullscreen_screens", { island: false, strips: [] }); });
    expect(on()).toBe(false);
  });
});
