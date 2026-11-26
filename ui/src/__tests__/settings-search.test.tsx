import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { SettingsPanel, type SettingsPage } from "../components/SettingsPanel";
import { findSettings, SETTINGS_INDEX } from "../components/SettingsSearch";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 50)); });

describe("settings search", () => {
  it("matches words, and a pick opens the page with its row marked", async () => {
    expect(findSettings("screen shar", ["appearance"]).map((e) => e.title)).toContain("Hide from screen sharing");
    fakeBridge.reset();
    const settings = await fakeBridge.call("get_settings");
    render(<SettingsPanel page="appearance" onPage={() => undefined} settings={settings} />);
    fireEvent.change(screen.getByRole("searchbox", { name: "Find a setting" }), { target: { value: "autostart" } });
    fireEvent.click(screen.getByRole("button", { name: /Start with Windows/ }));
    await settle();
    expect(document.querySelector(".row.found")?.textContent).toContain("Start with Windows");
  });

  it("every indexed row exists on its page", async () => {
    fakeBridge.reset();
    const settings = await fakeBridge.call("get_settings");
    for (const where of ["appearance", "shortcuts", "clipboard", "mascot", "about"] as const) {
      render(<SettingsPanel page={where === "about" ? "appearance" : (where as SettingsPage)} onPage={() => undefined} settings={settings} onQuit={() => undefined} />);
      if (where === "about") fireEvent.click(screen.getByRole("button", { name: "About" }));
      if (where === "appearance") fireEvent.click(screen.getByRole("button", { name: "More settings" }));
      await settle();
      const text = [...document.querySelectorAll(".settingsInner .row")].map((r) => r.textContent ?? "");
      for (const e of SETTINGS_INDEX.filter((x) => x.where === where))
        expect(text.some((t) => t.startsWith(e.title)), `${where}: ${e.title}`).toBe(true);
      cleanup();
    }
  });
});
