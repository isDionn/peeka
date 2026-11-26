import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { SettingsPanel } from "../components/SettingsPanel";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });

describe("check-up", () => {
  it("names what is broken and Fix clears it", async () => {
    fakeBridge.reset();
    fakeBridge.setHealth(["shortcut:search"]);
    const settings = await fakeBridge.call("get_settings");
    render(<SettingsPanel page="checkup" onPage={() => undefined} settings={settings} />);
    await settle();
    expect(screen.getByText("Search shortcut")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Fix: Search shortcut" }));
    await settle();
    await settle();
    expect(fakeBridge.log.some((l) => l.cmd === "health_fix")).toBe(true);
    expect(screen.queryByText("Search shortcut")).toBeNull();
  });
});
