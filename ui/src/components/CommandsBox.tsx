import { useEffect, useState } from "react";
import { Play, Terminal } from "lucide-react";
import { bridge } from "../bridge";

/** Modules › Commands: the owner's saved commands (`commands.txt`), run one at a time, the output below. */
export function CommandsBox() {
  const [names, setNames] = useState<string[] | null>(null);
  const [busy, setBusy] = useState<number | null>(null);
  const [result, setResult] = useState<{ name: string; ok: boolean; output: string } | null>(null);
  const load = () => { bridge.call("command_list").then(setNames).catch(() => setNames([])); };
  useEffect(load, []);
  const run = (index: number, name: string) => {
    setBusy(index);
    setResult(null);
    bridge.call("command_run", { index, name })
      .then((r) => setResult({ name, ...r }), () => { setResult({ name, ok: false, output: "Couldn't run it. The list may have changed." }); load(); })
      .finally(() => setBusy(null));
  };
  return (
    <div className="box glass">
      <h4><Terminal />Commands</h4>
      {names?.length === 0 && <div className="t13 l2 b4">No saved commands yet. "Edit list" opens a text file: one "Name = command" a line.</div>}
      {names?.map((name, i) => (
        <div key={i} className="cmdRow">
          <span className="t13">{name}</span>
          <button className="btn kk glass" aria-label={`Run ${name}`} disabled={busy !== null} onClick={() => run(i, name)}><Play />{busy === i ? "Running…" : "Run"}</button>
        </div>
      ))}
      {result && (
        <div role="status">
          <div className="t12 l3">{result.name}: {result.ok ? "done" : "failed"}</div>
          <pre className="cmdOut" tabIndex={0}>{result.output.trim() || "(no output)"}</pre>
        </div>
      )}
      <div className="cmdFoot">
        <button className="btn kk glass" onClick={() => { bridge.call("command_edit").catch(() => undefined); }}>Edit list</button>
        <button className="btn kk glass" onClick={load}>Reload</button>
      </div>
    </div>
  );
}
