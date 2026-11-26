import { act, fireEvent, render, screen } from "@testing-library/react";
import { useEffect, useState } from "react";
import { describe, expect, it } from "vitest";
import type { Settings } from "../bridge";
import { fakeBridge } from "../bridge.fake";
import { SettingsPanel } from "../components/SettingsPanel";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });

describe("try settings", () => {
  it("a look change shows the bar; Cancel puts it back", async () => {
    fakeBridge.reset();
    const first = (await fakeBridge.call("get_settings")) as Settings;
    const Panel = () => {
      const [s, set] = useState(first);
      useEffect(() => { fakeBridge.on("settings_changed", set); }, []);
      return <SettingsPanel page="appearance" onPage={() => undefined} settings={s} />;
    };
    render(<Panel />);
    await settle();
    expect(screen.queryByText("Trying new settings")).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Color app icons" }));
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await settle();
    expect(((await fakeBridge.call("get_settings")) as Settings).colorIcons).toBe(first.colorIcons);
    expect(screen.queryByText("Trying new settings")).toBeNull();
  });
});
