import { describe, expect, it, vi } from "vitest";
import { createGestures } from "../gestures";

describe("island gestures", () => {
  const setup = () => {
    const a = { playPause: vi.fn(), track: vi.fn(), volume: vi.fn() };
    let t = 0;
    return { a, g: createGestures(() => a, () => t), later: () => { t += 1000; } };
  };
  it("wheel steps the volume; small touchpad deltas add up", () => {
    const { a, g } = setup();
    g.onWheel({ deltaX: 0, deltaY: -100 });
    g.onWheel({ deltaX: 0, deltaY: 30 });
    g.onWheel({ deltaX: 0, deltaY: 30 });
    expect(a.volume.mock.calls).toEqual([[1], [-1]]);
  });
  it("sideways scroll or drag changes one track; the click after a drag is swallowed", () => {
    const { a, g, later } = setup();
    g.onWheel({ deltaX: 80, deltaY: 0 });
    g.onWheel({ deltaX: 80, deltaY: 0 }); // inertia
    later();
    g.onPointerDown({ button: 0, clientX: 100, clientY: 10 });
    g.onPointerUp({ clientX: 160, clientY: 12 });
    expect(a.track.mock.calls).toEqual([["next"], ["previous"]]);
    const click = { stopPropagation: vi.fn(), preventDefault: vi.fn() };
    g.onClickCapture(click);
    g.onClickCapture(click);
    expect(click.stopPropagation).toHaveBeenCalledTimes(1);
  });
  it("middle click plays or pauses", () => {
    const { a, g } = setup();
    g.onAuxClick({ button: 1 });
    g.onAuxClick({ button: 2 });
    expect(a.playPause).toHaveBeenCalledTimes(1);
  });
});
