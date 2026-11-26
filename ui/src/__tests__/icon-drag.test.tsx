import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeBridge } from "../bridge.fake";
import type { MonitorInfo, PinnedApp } from "../bridge";
import { Strip, UNPIN_Y } from "../components/Strip";

const pins = [{ appId: "exe:c:\\a.exe", name: "A" }, { appId: "aumid:Store!App", name: "S" }] as PinnedApp[];
const strip = (onReorder: (ids: string[]) => void) =>
  render(<Strip monitor={{ id: "m1", primary: true } as MonitorInfo} windows={[]} pins={pins} status={null} openPanel={null} onPanel={() => undefined} onMenu={() => undefined} onReorder={onReorder} />);
const pin = (i: number) => document.querySelectorAll<HTMLElement>(".pins .pin")[i];

describe("strip icons and drags", () => {
  afterEach(() => { cleanup(); fakeBridge.reset(); vi.restoreAllMocks(); });

  it("a pin released below the strip is unpinned; a cancelled drag is not", () => {
    HTMLElement.prototype.setPointerCapture = () => undefined;
    const onReorder = vi.fn();
    strip(onReorder);
    const drag = (end: "pointerUp" | "pointerCancel") => {
      fireEvent.pointerDown(pin(0), { button: 0, clientX: 10, clientY: 10 });
      fireEvent.pointerMove(pin(0), { clientX: 10, clientY: UNPIN_Y + 20 });
      expect(pin(0).className).toContain("unpinning");
      fireEvent[end](pin(0), { clientX: 10, clientY: UNPIN_Y + 20 });
    };
    drag("pointerCancel");
    expect(onReorder).not.toHaveBeenCalled();
    drag("pointerUp");
    expect(onReorder).toHaveBeenCalledWith(["aumid:Store!App"]);
  });

  it("a dragged file marks an app that can open it and tells Rust; a Store app is not marked", async () => {
    strip(() => undefined);
    let under: Element | null = null;
    document.elementFromPoint = () => under;
    const over = async (el: Element | null) => { under = el; await act(async () => { fakeBridge.emit("file_over", { monitor: "m1", pos: [1, 1] }); }); };
    await over(pin(0));
    expect(pin(0).hasAttribute("data-drop")).toBe(true);
    await over(pin(1));
    expect(document.querySelector("[data-drop]")).toBeNull();
    expect(fakeBridge.log.filter((l) => l.cmd === "drop_target").map((l) => l.args)).toEqual([{ appId: "exe:c:\\a.exe" }, { appId: null }]);
  });
});
