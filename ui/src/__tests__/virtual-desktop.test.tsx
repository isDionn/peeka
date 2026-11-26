import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { Shell } from "../components/Shell";

afterEach(() => { cleanup(); fakeBridge.reset(); });
const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 60)); });

describe("virtual desktop number", () => {
  it("shows 'current/count' only with two or more desktops", async () => {
    render(<Shell monitor="m1" />);
    await settle();
    expect(screen.queryByTitle(/^Desktop \d/)).toBeNull();
    act(() => fakeBridge.emit("virtual_desktop_changed", { current: 2, count: 3 }));
    expect(screen.getByTitle("Desktop 2 of 3").textContent).toBe("2/3");
    act(() => fakeBridge.emit("virtual_desktop_changed", { current: 1, count: 1 }));
    expect(screen.queryByTitle(/^Desktop \d/)).toBeNull();
  });
});
