import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { fakeBridge } from "../bridge.fake";
import { SettingsPanel } from "../components/SettingsPanel";
import { useSettings } from "../hooks";

beforeEach(() => fakeBridge.reset());
afterEach(cleanup);
const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 20)); });

function Panel() {
  const s = useSettings();
  return s && <SettingsPanel page="appearance" onPage={() => undefined} settings={s} onQuit={() => undefined} />;
}

it("the size pickers set the bar height and the page's size attributes", async () => {
  render(<Panel />);
  await settle();
  const pick = (row: string, name: string) => fireEvent.click([...screen.getByRole("radiogroup", { name: row }).querySelectorAll("button")].find((b) => b.textContent === name)!);
  pick("Strip height", "Large");
  pick("Strip icons", "Small");
  pick("Island size", "Large");
  pick("Busy processor notice", "70%");
  await settle();
  const root = document.documentElement;
  expect([root.style.getPropertyValue("--BAR"), root.dataset.icons, root.dataset.islandSize]).toEqual(["36px", "small", "large"]);
  expect((await fakeBridge.call("get_settings")).cpuAlertPercent).toBe(70);
});
