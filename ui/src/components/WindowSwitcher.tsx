import { useEffect, useId, useRef, useState } from "react";
import { Search } from "lucide-react";
import { bridge, type WindowInfo } from "../bridge";
import { flat } from "../lib/plugin";
import { AppIcon, Kbd } from "./common";
import { usePreview } from "./WindowPreview";

// "İ", "ı" and accents match plain letters
const fold = (s: string) => s.toLowerCase().replace(/ı/g, "i").normalize("NFD").replace(/\p{M}/gu, "");

/** Only the selected window is captured (captures are rate-limited in Rust). */
function Shot({ hwnd }: { hwnd: number }) {
  const src = usePreview(hwnd);
  return <div className="swShot">{src && <img src={src} alt="" draggable={false} />}</div>;
}

/** Alt+Q: open windows, front-most first, filtered by app or title. The window used before starts selected, so Alt+Q then Enter flips back. */
export function WindowSwitcher({ onClose }: { onClose: () => void }) {
  const [all, setAll] = useState<WindowInfo[]>([]);
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(1);
  const id = useId();
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => { bridge.call("switch_windows").then(setAll).catch(() => undefined); }, []);
  const words = fold(q).split(/\s+/).filter(Boolean);
  const rows = all.filter((w) => { const text = fold(`${w.name} ${w.title}`); return words.every((x) => text.includes(x)); });
  const cur = Math.max(0, Math.min(rows.length - 1, sel));
  useEffect(() => { list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" }); }, [cur]);
  const open = (w?: WindowInfo) => { if (!w) return; bridge.call("activate_window", { hwnd: w.hwnd }).catch(() => undefined); onClose(); };
  const onKey = (e: React.KeyboardEvent) => {
    const step = e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey) ? 1 : e.key === "ArrowUp" || e.key === "Tab" ? -1 : 0;
    if (step && rows.length) { e.preventDefault(); e.stopPropagation(); setSel((cur + step + rows.length) % rows.length); }
    else if (e.key === "Enter") { e.preventDefault(); open(rows[cur]); }
  };
  return (
    <div className="body">
      <div className="inputBox large glass">
        <Search className="l3" />
        <input data-autofocus value={q} onChange={(e) => { setQ(e.target.value); setSel(0); }} onKeyDown={onKey} placeholder="Switch to a window" aria-label="Switch to a window" autoComplete="off"
          role="combobox" aria-controls={id} aria-expanded="true" aria-activedescendant={rows.length ? `${id}-${cur}` : undefined} />
        <Kbd keys="Esc" />
      </div>
      <div className="swBody">
        <div className="results plat glass" id={id} role="listbox" aria-label="Windows" ref={list}>
          {rows.map((w, i) => (
            <div key={w.hwnd} id={`${id}-${i}`} role="option" aria-selected={i === cur} className={"result" + (i === cur ? " selected" : "")} onMouseMove={() => setSel(i)} onClick={() => open(w)}>
              <span className="tile none"><AppIcon src={w.icon} color={w.colorIcon} size={22} /></span>
              <span className="name" title={w.title}>{flat(w.title, 80)}<small>{w.name}</small></span>
            </div>
          ))}
          {!rows.length && <div className="noResults">{q ? `No window matches “${q}”.` : "No open windows."}</div>}
        </div>
        {rows[cur] && <Shot key={rows[cur].hwnd} hwnd={rows[cur].hwnd} />}
      </div>
      <div className="searchFoot"><span className="key-hint"><kbd>↑</kbd><kbd>↓</kbd> select</span><span className="key-hint"><kbd>↵</kbd> switch</span></div>
    </div>
  );
}
