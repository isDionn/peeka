import { useEffect, useState } from "react";
import { bridge, type ShortcutId } from "../bridge";
import { BRAND } from "../brand";
import { NO_INDENT, Row } from "./common";

interface Issue { id: string; title: string; sub: string; action: string; fix: () => Promise<string | null> }

const openUri = (uri: string, manual: string) => bridge.call("open_windows_settings", { uri }).then(() => null, () => `Go to: ${manual}`);
const healthFix = (id: string) => bridge.call("health_fix", { id }).then((r) => (r.ok ? null : r.error ?? "Couldn't fix it"), () => "Couldn't fix it");

/** Everything Peeka can see is broken, each with one button. Agent hooks are only pointed to: their change keeps its preview and confirm. */
async function findIssues(shortcutNames: Record<ShortcutId, string>, toPlugins: () => void): Promise<Issue[]> {
  const [ids, mirror, claude, agents] = await Promise.all([
    bridge.call("health_check").catch(() => [] as string[]),
    bridge.call("mirror_state").catch(() => null),
    bridge.call("claude_bridge_state").catch(() => null),
    bridge.call("agent_bridges").catch(() => []),
  ]);
  const out: Issue[] = ids.map((id) => {
    if (id === "autostart") return { id, title: "Start with Windows", sub: `On, but Windows has no entry for this copy of ${BRAND.productName}`, action: "Fix", fix: () => healthFix(id) };
    if (id === "autostart_disabled") return { id, title: "Start with Windows", sub: "Switched off in Windows startup apps", action: "Open startup apps", fix: () => openUri("ms-settings:startupapps", "Windows Settings › Apps › Startup") };
    const name = shortcutNames[id.slice("shortcut:".length) as ShortcutId] ?? id;
    return { id, title: `${name} shortcut`, sub: "Not working. Another app may be using these keys", action: "Fix", fix: () => healthFix(id) };
  });
  if (mirror?.enabled && mirror.blocker === "access_denied") out.push({ id: "mirror", title: "Windows notifications", sub: "Windows didn't allow it", action: "Open permissions", fix: () => openUri("ms-settings:privacy-notifications", "Windows Settings › Privacy & security › Notifications") });
  const hooks = [...(claude ? [{ ...claude, id: "claude", name: "Claude Code" }] : []), ...agents];
  for (const a of hooks.filter((h) => h.installed && !h.healthy))
    out.push({ id: `hook:${a.id}`, title: `${a.name} connection`, sub: "Installed, but out of date. Install it again in Plugins", action: "Open Plugins", fix: async () => { toPlugins(); return null; } });
  return out;
}

export function Checkup({ shortcutNames, toPlugins }: { shortcutNames: Record<ShortcutId, string>; toPlugins: () => void }) {
  const [issues, setIssues] = useState<Issue[] | null>(null);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const check = () => { findIssues(shortcutNames, toPlugins).then(setIssues); };
  useEffect(check, []);
  const run = async (i: Issue) => {
    const error = await i.fix();
    setErrors((e) => ({ ...e, [i.id]: error ?? "" }));
    check();
  };
  return (
    <>
      <div className="t17 b6">Check-up</div>
      <div className="list glass" style={NO_INDENT} role="status">
        {issues === null ? <Row title="Checking…" />
          : !issues.length ? <Row title="No problems found" sub="Shortcuts, startup, notifications and agent connections" />
            : issues.map((i) => (
              <Row key={i.id} title={i.title} sub={errors[i.id] || i.sub}><button className="btn kk glass" aria-label={`${i.action}: ${i.title}`} onClick={() => run(i)}>{i.action}</button></Row>
            ))}
      </div>
      <button className="btn kk glass" style={{ alignSelf: "flex-start" }} onClick={() => { setErrors({}); check(); }}>Check again</button>
    </>
  );
}
