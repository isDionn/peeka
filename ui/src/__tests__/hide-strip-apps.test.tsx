// Settings › Appearance: apps that hide the strip are added from the app list and removed again.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { SettingsPanel } from "../components/SettingsPanel";
import { useSettings } from "../hooks";

beforeEach(() => fakeBridge.reset());
afterEach(cleanup);
const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 80)); });
function Page() { const s = useSettings(); return s ? <SettingsPanel page="appearance" onPage={() => undefined} settings={s} /> : null; }
const list = async () => (await fakeBridge.call("get_settings")).stripHideApps;

describe("hide the strip in chosen apps", () => {
  it("adds and removes an app", async () => {
    render(<Page />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Add an app that hides the strip" }));
    await settle();
    const first = screen.getByRole("group", { name: "Apps that can hide the strip" }).querySelector("button")!;
    fireEvent.click(first);
    await settle();
    expect(await list()).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: /^Show the strip over .+ again$/ }));
    await settle();
    expect(await list()).toEqual([]);
  });
});
