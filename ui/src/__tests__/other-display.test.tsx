import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { MonitorInfo, Status } from "../bridge";
import { fakeBridge } from "../bridge.fake";
import { StatusCard } from "../components/StatusCard";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });

describe("other display brightness", () => {
  it("has a slider per other monitor and sends its index", async () => {
    fakeBridge.reset();
    const status = (await fakeBridge.call("get_status")) as Status;
    const monitor = (await fakeBridge.call("get_monitor", { monitor: "0" })) as MonitorInfo;
    render(<StatusCard monitor={monitor} status={status} setStatus={() => undefined} />);
    await settle();
    fireEvent.change(screen.getByRole("slider", { name: "Other display brightness" }), { target: { value: "70" } });
    expect(fakeBridge.log.find((l) => l.cmd === "set_monitor_brightness")?.args).toEqual({ index: 0, value: 70 });
  });
});
