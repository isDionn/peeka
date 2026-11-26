import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { SessionList } from "../components/Notes";
import { ccSummary, nextSession } from "../lib/notes";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });
const session = (at: number) => ({ sid: "0a1b2c3d", agent: "claude", tool: "TaskUpdate", at, state: "working" as const });

describe("session summary and jumping", () => {
  const s = (sid: string, state: "working" | "waiting" | "idle") => ({ sid, agent: "claude", tool: null, at: 1, state });
  it("counts working and waiting; the shortcut walks the waiting ones first", () => {
    const list = [s("a", "working"), s("b", "waiting"), s("c", "working")];
    expect(ccSummary(list)).toBe("2 working, 1 waiting");
    expect(ccSummary([s("a", "idle")])).toBe("");
    expect(nextSession(list, null)?.sid).toBe("b");
    expect([nextSession([s("a", "idle"), s("c", "idle")], "a")?.sid, nextSession([s("a", "idle"), s("c", "idle")], "c")?.sid]).toEqual(["c", "a"]);
    expect(nextSession([], null)).toBeNull();
  });
});

describe("session row actions", () => {
  beforeEach(() => { fakeBridge.reset(); localStorage.clear(); });
  it("rename sticks, the branch shows, Open folder and Stop go to that session", async () => {
    const view = render(<SessionList n={1} list={[{ ...session(1), name: "api" }]} last={null} locked={false} />);
    await settle();
    expect(screen.getByTitle("Git branch").textContent).toBe("main");
    fireEvent.click(screen.getByRole("button", { name: "Rename api" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Session name" }), { target: { value: "Backend" } });
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Session name" }), { key: "Enter" });
    fireEvent.click(screen.getByRole("button", { name: "Open folder of Backend" }));
    fireEvent.click(screen.getByRole("button", { name: "Stop Backend" }));
    expect(fakeBridge.log.filter((l) => l.cmd === "cc_stop" || l.cmd === "cc_open_folder").map((l) => l.cmd)).toEqual(["cc_open_folder", "cc_stop"]);
    view.unmount();
    render(<SessionList n={1} list={[{ ...session(2), name: "api" }]} last={null} locked={false} />);
    await settle();
    expect(screen.getByRole("group", { name: "Backend" })).toBeTruthy();
  });
});

describe("Claude Code task list", () => {
  beforeEach(() => fakeBridge.reset());
  it("shows 3/5-style progress and the current step, follows new events, opens to every step", async () => {
    fakeBridge.setCcPlan([{ id: "1", text: "Read the code", status: "completed" }, { id: "2", text: "Write the fix", status: "in_progress" }]);
    const view = render(<SessionList n={1} list={[session(1)]} last={null} locked={false} />);
    await settle();
    expect(screen.getByText("1/2")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Write the fix/ }));
    expect(screen.getByText("Read the code")).toBeTruthy();
    fakeBridge.setCcPlan([{ id: "1", text: "Read the code", status: "completed" }, { id: "2", text: "Write the fix", status: "completed" }]);
    view.rerender(<SessionList n={1} list={[session(2)]} last={null} locked={false} />);
    await settle();
    expect(screen.getByText("2/2")).toBeTruthy();
    expect(screen.getByText("All done")).toBeTruthy();
  });
});
