import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { swipeAway } from "../swipeAway";

afterEach(cleanup);
// jsdom has no PointerEvent: the coordinates ride on a MouseEvent of the same type
const ev = (el: Element, type: string, clientX: number) => fireEvent(el, new MouseEvent(type, { bubbles: true, button: 0, buttons: 1, clientX }));

describe("swipe to dismiss", () => {
  it("a long drag dismisses and swallows its click; a short one springs back", () => {
    const away = vi.fn(), click = vi.fn();
    render(<div data-testid="card" {...swipeAway(away)} onClick={click} />);
    const card = screen.getByTestId("card");
    ev(card, "pointerdown", 0); ev(card, "pointermove", 40); ev(card, "pointerup", 40); fireEvent.click(card);
    expect([away.mock.calls.length, click.mock.calls.length, card.style.translate]).toEqual([0, 0, ""]);
    ev(card, "pointerdown", 0); ev(card, "pointermove", -120); ev(card, "pointerup", -120);
    expect(away).toHaveBeenCalledTimes(1);
    fireEvent.click(card); fireEvent.click(card);
    expect(click).toHaveBeenCalledTimes(1);
  });
});
