// Protected dates and revisions brought in (0.14.0). The engine (protect.rs, merge.rs) works out the
// warnings and the three-way change set; this file shows them. `review` is the accept-or-reject screen:
// it takes any change set and gives back the choice (key → true for theirs), so saving a shared plan
// and bringing back an exchange file can use it too.
import { For, Show, createMemo, createSignal } from "solid-js";
import { t, tx } from "./i18n";
import { call, out, P, setOut, toast, openDialog, opts, setOpts } from "./store";
import { Dialog, askYes, Icon } from "./ui";
import { Accepted, MergeChange as Change, ChangeSet, Out, Warn, fmtDate, dateDay, invoke } from "./api";
import { selectUid } from "./cmds";

/** A yyyy-mm-dd date in the app's date format. */
const fd = (s: string | null) => { if (!s) return ""; const [y, m, d] = s.split("-").map(Number); return fmtDate(dateDay(new Date(y, m - 1, d))); };

/** "<milestone>: forecast N days after the protected date <date>, driven by <task>". */
export const warnText = (w: Warn) => w.by ? t("{0}: forecast {1} days after the protected date {2}, driven by {3}", w.name, w.days, fd(w.date), w.by) : t("{0}: forecast {1} days after the protected date {2}", w.name, w.days, fd(w.date));

/** The warnings as lines (a click selects the milestone). */
export const ProtectLines = (p: { list?: Warn[] }) => (
  <Show when={p.list?.length}><div class="dwarn pwarn">
    <For each={p.list}>{w => <p class="link" title="Show it in the Gantt chart" onClick={() => selectUid(w.uid)}>⚠ {warnText(w)}</p>}</For>
  </div></Show>
);

/** Who changed it, in words. */
const by = (c: Change) => c.by === "theirs" ? tx("Theirs") : c.by === "ours" ? tx("Ours") : tx("Both (conflict)");

/** The accept-or-reject screen: every change with a tick (theirs taken), mine or theirs for each conflict;
 *  changes to protected dates are flagged and unticked. Resolves with the choice and whether it takes a
 *  protected change, or null when cancelled. */
export const review = (title: string, set: ChangeSet, base: string, mine = "Ours", theirs = "Theirs") => new Promise<{ pick: Record<string, boolean>; protectedTaken: boolean } | null>(res => openDialog(() => {
  let done = false;
  const init: Record<string, boolean | undefined> = {};
  for (const c of set.changes) if (c.by === "theirs") init[c.key] = c.take;
  const [pick, setPick] = createSignal(init);
  const [show, setShow] = createSignal("");
  const put = (k: string, v: boolean) => setPick({ ...pick(), [k]: v });
  const shown = createMemo(() => set.changes.filter(c => !show() || (show() === "protected" ? c.protected : show() === "conflict" ? c.conflict : c.by === show())));
  const open = () => set.changes.filter(c => c.conflict && pick()[c.key] === undefined).length;
  const taken = () => set.changes.filter(c => c.by !== "ours" && pick()[c.key]).length;
  const all = (v: boolean) => { const n = { ...pick() }; for (const c of set.changes) if (c.by === "theirs" && (!c.protected || !v)) n[c.key] = v; setPick(n); };
  const chip = (k: string, l: string, n: number) => <Show when={n || !k}><button class="chip" classList={{ on: show() === k }} onClick={() => setShow(show() === k ? "" : k)}>{tx(l)} {n}</button></Show>;
  const ok = () => {
    if (open()) { toast(t("Choose mine or theirs for every conflict ({0} left).", open())); return false; }
    done = true;
    const p: Record<string, boolean> = {};
    for (const [k, v] of Object.entries(pick())) if (v !== undefined) p[k] = v;
    res({ pick: p, protectedTaken: set.changes.some(c => c.protected && p[c.key]) });
  };
  return <Dialog title={title} wide help="revision" okText="Accept the ticked changes" ok={ok} onCancel={() => { if (!done) res(null); }}
    extra={<><button class="btn" onClick={() => all(true)}>Tick all theirs</button><button class="btn" onClick={() => all(false)}>Untick all</button></>}>
    <p class="muted">{t("Compared three ways with {0}: {1} changes of theirs, {2} of ours (kept), {3} conflicts. {4} of their {5} tasks matched tasks of this plan.", base, set.theirs, set.ours, set.conflicts, set.matched, set.tasks)}</p>
    <Show when={set.protected}><p class="dwarn pwarn">{t("{0} changes would touch a protected date: they are not ticked. Ticking one asks you to confirm.", set.protected)}</p></Show>
    <div class="chips revchips">{chip("", "All", set.changes.length)}{chip("theirs", "Theirs", set.theirs)}{chip("conflict", "Conflicts", set.conflicts)}{chip("ours", "Ours", set.ours)}{chip("protected", "Protected", set.protected)}</div>
    <div class="fieldlist revlist"><table class="tbl revtbl"><thead><tr><th>Take</th><th>Change</th><th>ID</th><th>Task</th><th>{tx("Starting point")}</th><th>{tx(mine)}</th><th>{tx(theirs)}</th><th>By</th></tr></thead>
      <tbody><For each={shown().slice(0, 2000)}>{(c: Change) => <tr classList={{ conflict: c.conflict, prot: c.protected, kept: c.by === "ours" }}>
        <td>{c.conflict
          ? <span class="mt"><label class="chk"><input type="radio" name={`r${c.key}`} checked={pick()[c.key] === false} onChange={() => put(c.key, false)} />{tx("Mine")}</label><label class="chk"><input type="radio" name={`r${c.key}`} checked={pick()[c.key] === true} onChange={() => put(c.key, true)} />{tx("Theirs")}</label></span>
          : c.by === "theirs" ? <input type="checkbox" checked={!!pick()[c.key]} onChange={e => put(c.key, e.currentTarget.checked)} title={c.protected ? tx("Touches a protected date") : ""} /> : <span class="muted" title="Your own change: it stays">✓</span>}</td>
        <td><span class="pill" classList={{ ok: c.kind === "Added", err: c.kind === "Deleted" || c.protected, warn: c.conflict }}>{tx(c.kind)}</span>{c.protected ? <span class="lockmark"><Icon n="lock" size={12} /></span> : ""}</td>
        <td>{c.id}</td><td>{c.name}</td><td class="muted">{c.base || "—"}</td><td>{c.ours || "—"}</td><td>{c.theirs || "—"}</td><td class="muted">{by(c)}</td></tr>}</For></tbody></table></div>
    <Show when={shown().length > 2000}><p class="muted">{t("The first {0} of {1} are shown.", 2000, shown().length)}</p></Show>
    <p class="muted">{t("{0} changes ticked. Accepting is one step: Ctrl+Z takes it back.", taken())}</p>
  </Dialog>;
}));

/** Report › Bring in a Revision: an incoming revision of this plan (any format Datum Plan reads), its
 *  changes ticked or not, then taken in as one Undo step; a subplan's master then shows what its links move. */
export const bringIn = async (path?: string, project?: string | null) => {
  const r = await call<[string, string, ChangeSet] | null>("revision_open", { path: path ?? null, project: project ?? null });
  if (!r) return false;
  const [name, from, set] = r;
  if (!set.changes.some(c => c.by !== "ours")) { toast(t("{0}: nothing changed on their side since the starting point.", name), true); return false; }
  const got = await review(t("Bring in a Revision: {0}", name), set, from === "opened" ? tx("the plan as opened") : from === "imported" ? tx("the file as imported") : tx("the revision last accepted"));
  if (!got) return false;
  if (got.protectedTaken && !(await askYes("Protected date", tx("Some ticked changes change protected dates. Take them anyway? Ctrl+Z takes the whole revision back."), "Take them"))) return false;
  const o = await call<Out>("revision_apply", { pick: got.pick, confirm: got.protectedTaken });
  if (!o) return false;
  setOut(o);
  const n = Object.values(got.pick).filter(Boolean).length;
  toast(t("{0} changes taken from {1}. Ctrl+Z takes them all back.", n, name), true);
  if (P().master) import("./plans").then(m => m.updateLinks(true));
  return true;
};

/** The revisions taken in, for the monthly report: when, from which file, and what was taken. */
export const RevisionLog = (p: { max?: number }) => {
  const log = () => [...(P().revisions?.log ?? [])].reverse().slice(0, 3);
  return <Show when={log().length}><div class="panel rsec"><h2>{tx("Revisions brought in")}</h2>
    <For each={log()}>{(a: Accepted) => <>
      <p class="muted">{t("{0} · {1}: {2} changes taken, {3} left", fd(a.date), a.source, a.taken, a.left)}</p>
      <table class="tbl chgtbl"><thead><tr><th>Change</th><th>Task</th><th>Was</th><th>Now</th></tr></thead>
        <tbody><For each={a.items.filter(i => i.took).slice(0, p.max ?? 30)}>{i => <tr><td>{tx(i.kind)}</td><td>{i.task}</td><td class="muted">{i.was || "—"}</td><td>{i.now || "—"}</td></tr>}</For></tbody></table>
    </>}</For>
  </div></Show>;
};

/** The first time a plan with milestones is opened: a tip about protected dates (once per computer). */
export const protectTip = () => {
  const o = opts();
  if ((o.tips ?? []).includes("protect")) return;
  if (!(out()?.summary?.milestones ?? 0)) return;
  const next = { ...o, tips: [...(o.tips ?? []), "protect"] };
  setOpts(next);
  invoke("set_options", { opts: next }).catch(() => {});
  toast(tx("Tip: a milestone's contract date can be protected (Task Information › Protected Date, or the Contract Register). Nothing can then change it without your confirmation, and a forecast past it is flagged."), true);
};
