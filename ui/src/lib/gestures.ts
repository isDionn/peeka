// Mouse gestures on the island: middle click plays / pauses, a sideways scroll or drag changes the track,
// the wheel changes the volume.
export interface GestureActions { playPause: () => void; track: (action: "next" | "previous") => void; volume: (steps: 1 | -1) => void }

const NOTCH = 50; // wheel px for one volume step (a mouse notch is ~100, touchpads send many small ones)
const SWIPE = 60; // sideways wheel px for a track change
const DRAG = 40; // pointer px for a track change
const COOLDOWN = 600; // one swipe, one track: touchpad inertia keeps sending

export function createGestures(actions: () => GestureActions, now: () => number = Date.now) {
  let x = 0, y = 0, lastTrack = -COOLDOWN, down: { x: number; y: number } | null = null, dragged = false;
  const track = (d: number) => {
    if (now() - lastTrack < COOLDOWN) return;
    lastTrack = now();
    actions().track(d > 0 ? "next" : "previous");
  };
  return {
    onWheel(e: { deltaX: number; deltaY: number }) {
      if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
        x += e.deltaX;
        if (Math.abs(x) >= SWIPE) { track(x); x = 0; }
        return;
      }
      y += e.deltaY;
      if (Math.abs(y) >= NOTCH) { actions().volume(y < 0 ? 1 : -1); y = 0; }
    },
    onMouseDown(e: { button: number; preventDefault(): void }) { if (e.button === 1) e.preventDefault(); }, // no autoscroll cursor
    onAuxClick(e: { button: number }) { if (e.button === 1) actions().playPause(); },
    onPointerDown(e: { button: number; clientX: number; clientY: number }) { dragged = false; down = e.button === 0 ? { x: e.clientX, y: e.clientY } : null; },
    onPointerUp(e: { clientX: number; clientY: number }) {
      if (!down) return;
      const dx = e.clientX - down.x, dy = e.clientY - down.y;
      down = null;
      if (Math.abs(dx) >= DRAG && Math.abs(dx) > 1.5 * Math.abs(dy)) { dragged = true; track(-dx); } // dragged left = next
    },
    /** A drag ends in a click too: swallow that one. */
    onClickCapture(e: { stopPropagation(): void; preventDefault(): void }) { if (dragged) { dragged = false; e.preventDefault(); e.stopPropagation(); } },
  };
}
