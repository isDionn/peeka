import { useEffect, useState } from "react";
import { bridge, type UpdateNews } from "../bridge";

/** The newer release, if any (asked once, then whenever `update_available` fires). */
export function useUpdateNews(on: boolean) {
  const [news, setNews] = useState<UpdateNews | null>(null);
  useEffect(() => {
    if (!on) return;
    const load = () => { bridge.call("update_info").then(setNews).catch(() => undefined); };
    load();
    const off = bridge.on("update_available", load);
    return () => { off.then((f) => f()); };
  }, [on]);
  return news;
}

/** "What's new" (the strip's dot opens it): the release's own notes. Dismiss hides the dot until a newer one. */
export function WhatsNew({ news, onClose }: { news: UpdateNews; onClose: () => void }) {
  const done = (open: boolean) => () => { (open ? bridge.call("update_open") : Promise.resolve()).catch(() => undefined); bridge.call("update_dismiss").catch(() => undefined); onClose(); };
  return (
    <div className="body">
      <div className="t17 b6">What's new in {news.version}</div>
      <div className="newsNotes t12 l2">{news.notes || "No notes with this release."}</div>
      <div className="newsActions"><button className="btn kk primary" onClick={done(true)}>Download</button><button className="btn kk gray" onClick={done(false)}>Dismiss</button></div>
    </div>
  );
}
