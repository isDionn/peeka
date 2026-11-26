import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { CommandsBox } from "../components/CommandsBox";

const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });

describe("commands card", () => {
  it("runs a saved command by row and name and shows its output", async () => {
    fakeBridge.reset();
    render(<CommandsBox />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Run My IP address" }));
    await settle();
    expect(screen.getByText(/192\.168\.1\.2/)).toBeTruthy();
    expect(fakeBridge.log.find((l) => l.cmd === "command_run")?.args).toEqual({ index: 0, name: "My IP address" });
  });
});
