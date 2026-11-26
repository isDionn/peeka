// Settings › Plugins › catalogue: nothing is asked for before the click.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { Plugins } from "../components/PluginSettings";

beforeEach(() => fakeBridge.reset());
afterEach(cleanup);
const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 30)); });
const asked = (cmd: string) => fakeBridge.log.filter((l) => l.cmd === cmd);

describe("plugin catalogue", () => {
  it("loads only on the click; Get sends the id", async () => {
    render(<Plugins />);
    await settle();
    expect(asked("plugin_catalog")).toHaveLength(0);
    fireEvent.click(screen.getByRole("button", { name: "Browse plugins" }));
    await settle();
    expect(asked("plugin_catalog")).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Get Weather" }));
    await settle();
    expect(asked("plugin_catalog_open")[0].args).toEqual({ id: "com.example.weather" });
  });
});
