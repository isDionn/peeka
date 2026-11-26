// Quick notes / to-dos in the Modules card. Kept in this PC's page storage only: never sent, never logged; hidden while generic (locked, presenting, screen shared).
import { useEffect, useRef, useState } from "react";
import { Check, X } from "lucide-react";
import { bridge } from "../bridge";

export interface QuickNote { id: number; text: string; done: boolean }
const KEY = "peeka.quickNotes";
// shortcut: 50 notes of 280 characters; a real notes app is for more
const MAX = 50;

function load(): QuickNote[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((n): n is QuickNote => !!n && typeof n.id === "number" && typeof n.text === "string" && typeof n.done === "boolean").slice(0, MAX) : [];
  } catch { return []; }
}

const typing = (on: boolean) => bridge.call("typing_focus", { label: "island", on }).catch(() => undefined);

export function QuickNotes({ generic = false }: { generic?: boolean }) {
  const [notes, setNotes] = useState(load);
  const [text, setText] = useState("");
  const focused = useRef(false);
  // the card closed while the field had the keyboard: give it back
  useEffect(() => () => { if (focused.current) typing(false); }, []);
  const keep = (next: QuickNote[]) => { setNotes(next); try { localStorage.setItem(KEY, JSON.stringify(next)); } catch { /* storage full: this session still has them */ } };
  if (generic) return <div className="box glass"><div className="t13 l2 b4">Notes are hidden right now.</div></div>;
  const add = () => {
    const t = text.trim();
    if (!t || notes.length >= MAX) return;
    keep([{ id: Math.max(0, ...notes.map((n) => n.id)) + 1, text: t, done: false }, ...notes]);
    setText("");
  };
  return (
    <div className="box glass quickNotes">
      <form onSubmit={(e) => { e.preventDefault(); add(); }}>
        <input className="sessInput" value={text} maxLength={280} disabled={notes.length >= MAX} placeholder={notes.length >= MAX ? "Remove a note to add more" : "Add a note, press Enter"} aria-label="New note"
          onChange={(e) => setText(e.target.value)} onFocus={() => { focused.current = true; typing(true); }} onBlur={() => { focused.current = false; typing(false); }} />
      </form>
      {notes.length === 0 && <div className="t13 l3 b4">Nothing yet. Notes stay on this PC.</div>}
      <ul>
        {notes.map((n) => (
          <li key={n.id} className={n.done ? "done" : undefined}>
            <button type="button" className="tick" role="checkbox" aria-checked={n.done} aria-label={n.text} onClick={() => keep(notes.map((x) => (x.id === n.id ? { ...x, done: !x.done } : x)))}>{n.done && <Check aria-hidden="true" />}</button>
            <span className="t13">{n.text}</span>
            <button type="button" className="mini" title="Remove" aria-label={`Remove note: ${n.text}`} onClick={() => keep(notes.filter((x) => x.id !== n.id))}><X /></button>
          </li>
        ))}
      </ul>
    </div>
  );
}
