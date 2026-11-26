import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { SettingsPanel } from "../components/SettingsPanel";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });

describe("settings backup", () => {
  it("Back up names the saved file; Restore asks the app", async () => {
    fakeBridge.reset();
    const settings = await fakeBridge.call("get_settings");
    render(<SettingsPanel page="appearance" onPage={() => undefined} settings={settings} />);
    fireEvent.click(screen.getByRole("button", { name: "About" }));
    fireEvent.click(screen.getByRole("button", { name: "Back up" }));
    await settle();
    expect(screen.getByText(/Saved peeka-settings-.*\.json in Downloads/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Restore" }));
    expect(fakeBridge.log.some((l) => l.cmd === "settings_restore")).toBe(true);
    expect(screen.getByRole("button", { name: "Reset: press and hold" })).toBeTruthy();
  });
});
