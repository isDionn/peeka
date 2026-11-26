// MIT License (pending owner confirmation) - Copyright (c) Peeka authors.
// Starting point for a new plugin. Copy it with `node dev.mjs --new my-plugin`, then run `node dev.mjs my-plugin.mjs`.
import { fileURLToPath } from "node:url";
import { runPlugin } from "./plugin-runner.mjs";

export const MANIFEST = {
  id: "com.example.template", name: "Template", publisher: "Example", version: "0.1.0", api: 1,
  scopes: ["card.module"], why: { "card.module": "Show one tab in the modules card" },
};

export const card = (text) => ({
  tabs: [{ id: "main", title: MANIFEST.name, blocks: [{ type: "text", text }] }],
  summary: [{ title: MANIFEST.name, value: text }],
});

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  runPlugin({
    manifest: MANIFEST,
    start(send) {
      send("card.module.set", card("Hello"));
      // return () => clearInterval(timer); // stop whatever you started here
    },
  });
}
