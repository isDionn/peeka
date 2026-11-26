import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { QuickNotes } from "../components/QuickNotes";

afterEach(() => { cleanup(); localStorage.clear(); });

describe("quick notes", () => {
  it("adds, ticks and removes; they survive reopening and stay hidden while generic", () => {
    const first = render(<QuickNotes />);
    const input = screen.getByRole("textbox", { name: "New note" });
    fireEvent.change(input, { target: { value: "  call the bank  " } });
    fireEvent.submit(input.closest("form")!);
    fireEvent.click(screen.getByRole("checkbox", { name: "call the bank" }));
    first.unmount();
    const again = render(<QuickNotes />);
    expect(screen.getByRole("checkbox", { name: "call the bank" }).getAttribute("aria-checked")).toBe("true");
    again.rerender(<QuickNotes generic />);
    expect(again.container.textContent).not.toContain("bank");
    again.rerender(<QuickNotes />);
    fireEvent.click(screen.getByRole("button", { name: "Remove note: call the bank" }));
    expect(screen.queryByText("call the bank")).toBeNull();
  });
  it("a broken store starts empty", () => {
    localStorage.setItem("peeka.quickNotes", "{nope");
    render(<QuickNotes />);
    expect(screen.getByText(/Nothing yet/)).toBeTruthy();
  });
});
