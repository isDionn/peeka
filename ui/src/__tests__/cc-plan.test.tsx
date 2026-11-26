import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { SessionList } from "../components/Notes";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });
const session = (at: number) => ({ sid: "0a1b2c3d", agent: "claude", tool: "TaskUpdate", at, state: "working" as const });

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
