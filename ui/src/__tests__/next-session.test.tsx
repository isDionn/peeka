import { act, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { Island } from "../components/Island";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 20)); });

describe("next session shortcut", () => {
  it("raises the waiting session whatever monitor index Rust sends", async () => {
    fakeBridge.reset();
    render(<Island monitor="m1" init={{ view: null }} />);
    await settle();
    await act(async () => {
      fakeBridge.emit("cc_event", { kind: "prompt", sid: "aaaaaaaa" });
      fakeBridge.emit("cc_event", { kind: "permission", sid: "bbbbbbbb" });
      fakeBridge.emit("shortcut", { name: "next_session", monitor: "0" });
    });
    await settle();
    expect(fakeBridge.log.filter((l) => l.cmd === "cc_focus").map((l) => l.args)).toEqual([{ sid: "bbbbbbbb" }]);
  });
});
