// MIT License (pending owner confirmation) - Copyright (c) Peeka authors.
// Plugin development helper, no dependencies.
//   node dev.mjs my-plugin.mjs    run it and restart it on every save; a broken save keeps the last good version running
//   node dev.mjs --new my-plugin  create my-plugin.mjs from template.mjs
// shortcut: only the plugin file itself is watched, not what it imports; save the plugin file to reload.
import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, readFileSync, rmSync, unwatchFile, watchFile, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
export const GOOD_AFTER_MS = 3000; // still running after this long = a good version

export function create(name, dir = HERE) {
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(name) || name.length > 40) throw new Error("name: lower-case letters, digits and dashes (at most 40)");
  const file = join(dir, `${name}.mjs`);
  if (existsSync(file)) throw new Error(`${file} already exists`);
  const title = name.replace(/(^|-)(\w)/g, (_, dash, c) => (dash ? " " : "") + c.toUpperCase());
  const text = readFileSync(join(HERE, "template.mjs"), "utf8")
    .replace("com.example.template", `com.example.${name}`)
    .replace('name: "Template"', `name: "${title}"`);
  writeFileSync(file, text, { flag: "wx" });
  return file;
}

/** Runs `file`, reloading on save. A save with a syntax error, or one that crashes early, leaves the last good copy running. */
export function dev(file, { log = console.log, goodAfter = GOOD_AFTER_MS, interval = 300 } = {}) {
  const source = resolve(file);
  const good = join(dirname(source), `.${basename(source, ".mjs")}.last-good.mjs`); // next to it, so relative imports still work
  rmSync(good, { force: true });
  let child, timer;

  function run(path) {
    clearTimeout(timer);
    const old = child;
    old?.kill();
    const me = (child = spawn(process.execPath, [path], { stdio: "inherit" }));
    if (path !== source) return;
    timer = setTimeout(() => copyFileSync(source, good), goodAfter);
    me.on("exit", (code) => {
      if (me !== child || !code) return; // replaced by a newer run, or it ended on purpose
      clearTimeout(timer);
      if (!existsSync(good)) return log("crashed; waiting for the next save");
      log("crashed; back to the last good version");
      run(good);
    });
  }

  function reload() {
    if (!existsSync(source)) return; // an editor is replacing the file
    if (spawnSync(process.execPath, ["--check", source], { stdio: "inherit" }).status !== 0) {
      return log(child ? "syntax error; the running version stays" : "syntax error; waiting for the next save");
    }
    log(`running ${basename(source)}`);
    run(source);
  }

  watchFile(source, { interval }, (now, was) => { if (now.mtimeMs !== was.mtimeMs) reload(); });
  reload();
  return () => { unwatchFile(source); clearTimeout(timer); child?.kill(); child = undefined; rmSync(good, { force: true }); };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [a, b] = process.argv.slice(2);
  if (a === "--new" && b) console.log(`created ${create(b)}`);
  else if (a && existsSync(a)) {
    const stop = dev(a);
    process.on("SIGINT", () => { stop(); process.exit(0); });
  } else {
    console.log("usage: node dev.mjs <plugin.mjs> | node dev.mjs --new <name>");
    process.exitCode = 1;
  }
}
