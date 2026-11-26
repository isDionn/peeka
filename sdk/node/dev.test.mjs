// MIT License (pending owner confirmation)
// Self-check for dev.mjs: real child processes, no pipe, no network.
import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { create, dev } from "./dev.mjs";

const until = async (ok) => {
  for (let i = 0; i < 200; i++) { if (ok()) return; await new Promise((r) => setTimeout(r, 50)); }
  throw new Error("timed out");
};

test("template copy gets its own id and name; bad or taken names are refused", () => {
  const dir = mkdtempSync(join(tmpdir(), "peeka-sdk-"));
  const text = readFileSync(create("my-clock", dir), "utf8");
  assert.match(text, /com\.example\.my-clock/);
  assert.match(text, /name: "My Clock"/);
  assert.throws(() => create("my-clock", dir));
  assert.throws(() => create("../x", dir));
  rmSync(dir, { recursive: true, force: true });
});

test("a broken save leaves the last good version running", async () => {
  const dir = mkdtempSync(join(tmpdir(), "peeka-sdk-"));
  const file = join(dir, "p.mjs"), out = join(dir, "out.txt"), logs = [];
  const plugin = (tag) => `import { appendFileSync } from "node:fs"; appendFileSync(${JSON.stringify(out)}, "${tag};"); setInterval(() => {}, 1000);`;
  const runs = () => (existsSync(out) ? readFileSync(out, "utf8") : "");
  writeFileSync(file, plugin("one"));
  const stop = dev(file, { log: (m) => logs.push(m), goodAfter: 500, interval: 50 });
  try {
    await until(() => existsSync(join(dir, ".p.last-good.mjs")));
    writeFileSync(file, "this is not javascript (");
    await until(() => logs.some((m) => m.startsWith("syntax error")));
    writeFileSync(file, "process.exit(1); // crashes at once");
    await until(() => runs() === "one;one;");
    assert.ok(logs.includes("crashed; back to the last good version"));
  } finally {
    stop();
  }
  await new Promise((r) => setTimeout(r, 200)); // let Windows release the files
  rmSync(dir, { recursive: true, force: true });
});
