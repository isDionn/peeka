// Drag a notification card sideways to dismiss it. State lives on the element, so a re-render mid-drag loses nothing.
import type { MouseEvent, PointerEvent } from "react";

const AWAY = 80; // px: past this the card goes
const drag = new WeakMap<HTMLElement, { x: number; dx: number }>();
const back = (el: HTMLElement) => { el.style.transition = "translate .2s cubic-bezier(.23,1,.32,1), opacity .2s ease"; el.style.translate = ""; el.style.opacity = ""; };

export function swipeAway(onAway: (card: HTMLElement) => void) {
  const end = (e: PointerEvent<HTMLElement>) => {
    const el = e.currentTarget, d = drag.get(el);
    if (!d || e.type === "pointercancel") { drag.delete(el); return back(el); }
    d.x = NaN; // released; `dx` stays for the click that follows
    if (Math.abs(d.dx) < AWAY) return back(el);
    el.style.transition = "translate .15s cubic-bezier(.23,1,.32,1), opacity .15s ease";
    el.style.translate = `${Math.sign(d.dx) * 100}% 0`;
    el.style.opacity = "0";
    onAway(el);
    setTimeout(() => back(el), 600); // still here = the removal failed
  };
  return {
    onPointerDown(e: PointerEvent<HTMLElement>) {
      const el = e.currentTarget, hit = (e.target as Element).closest("button, a, input");
      drag.delete(el);
      if (e.button === 0 && (!hit || hit === el)) drag.set(el, { x: e.clientX, dx: 0 });
    },
    onPointerMove(e: PointerEvent<HTMLElement>) {
      const el = e.currentTarget, d = drag.get(el);
      if (!d || Number.isNaN(d.x)) return;
      if (!(e.buttons & 1)) { drag.delete(el); return back(el); } // released outside
      d.dx = e.clientX - d.x;
      if (Math.abs(d.dx) < 6) return;
      el.setPointerCapture?.(e.pointerId);
      el.style.transition = "none";
      el.style.translate = `${d.dx}px 0`;
      el.style.opacity = String(1 - Math.min(Math.abs(d.dx) / 200, 0.7));
    },
    onPointerUp: end,
    onPointerCancel: end,
    onClickCapture(e: MouseEvent<HTMLElement>) {
      const d = drag.get(e.currentTarget);
      drag.delete(e.currentTarget);
      if (d && Math.abs(d.dx) >= 6) { e.preventDefault(); e.stopPropagation(); }
    },
  };
}
