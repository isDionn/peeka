import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import type { MonitorInfo, Status } from "../bridge";
import { fakeBridge } from "../bridge.fake";
import { StatusCard } from "../components/StatusCard";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });

describe("quick tiles", () => {
  it("toggles dark mode, steps the power mode, and night light only opens Windows' setting", async () => {
    fakeBridge.reset();
    const first = (await fakeBridge.call("get_status")) as Status;
    const monitor = (await fakeBridge.call("get_monitor", { monitor: "0" })) as MonitorInfo;
    const Card = () => { const [s, set] = useState(first); return <StatusCard monitor={monitor} status={s} setStatus={set} />; };
    render(<Card />);
    fireEvent.click(screen.getByRole("button", { name: "Dark mode, on" }));
    fireEvent.click(screen.getByRole("button", { name: "Power mode, Balanced" }));
    await settle();
    expect(screen.getByRole("button", { name: "Dark mode, off" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Power mode, Performance" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Night light/ }));
    expect(await fakeBridge.call("get_status")).toMatchObject({ darkMode: false, powerMode: "performance" });
  });
});
