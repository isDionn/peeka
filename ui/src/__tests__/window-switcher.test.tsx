import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { WindowSwitcher } from "../components/WindowSwitcher";
import { Shell } from "../components/Shell";

afterEach(() => { cleanup(); fakeBridge.reset(); });

describe("window switcher", () => {
  it("Alt+Q opens it in Search's panel; Ctrl+K swaps back to search", async () => {
    render(<Shell monitor="m1" />);
    await screen.findByRole("button", { name: "Search" });
    await new Promise((r) => setTimeout(r, 50)); // Shell subscribes to events after a tick
    fakeBridge.emit("shortcut", { name: "switcher", monitor: "m1" });
    await screen.findByLabelText("Switch to a window", { selector: "input" });
    fakeBridge.emit("shortcut", { name: "search", monitor: "m1" });
    await screen.findByLabelText("Search", { selector: "input" });
  });
  it("starts on the previous window, filters by title, Enter switches to it", async () => {
    const onClose = vi.fn();
    render(<WindowSwitcher onClose={onClose} />);
    const options = await screen.findAllByRole("option");
    expect(options[1].getAttribute("aria-selected")).toBe("true");
    const input = screen.getByRole("combobox");
    const target = (await fakeBridge.call("switch_windows"))[1];
    fireEvent.change(input, { target: { value: target.title } });
    await waitFor(() => expect(screen.getAllByRole("option")[0].getAttribute("aria-selected")).toBe("true"));
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onClose).toHaveBeenCalled();
    await waitFor(async () => expect((await fakeBridge.call("list_windows", { monitor: "m1" })).find((w) => w.active)?.title).toBe(target.title));
  });
});
