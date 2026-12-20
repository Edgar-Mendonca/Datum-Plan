// The change record (Report › Compare Projects): what changed against the last saved version of the
// file, the plan as opened, a baseline, a closed period or another plan file. The engine (record.rs)
// works it out; the pane under the Gantt shows it, filters it, selects a task on a click, marks the
// changes on the Gantt with ghost bars for the old dates, and puts it in a sheet or a workbook.
import { For, Show, createSignal, createMemo, createResource, JSX } from "solid-js";
import { t, tx } from "./i18n";
import { call, out, P, rec, setRec, ghost, setGhost, setOut, toast, openDialog, view, setView, grid, tick } from "./store";
import { Dialog } from "./ui";
import { Entry, Out, Rec, fmtDate, dateDay } from "./api";
import { selectUid } from "./cmds";
import { ProtectLines } from "./revision";

/** A yyyy-mm-dd date in the app's date format. */
const fd = (s: string) => { const [y, m, d] = s.split("-").map(Number); return fmtDate(dateDay(new Date(y, m - 1, d))); };
const sign = (d: number) => `${d > 0 ? "+" : d < 0 ? "−" : "±"}${Math.abs(d)}`;
/** Why a task's dates moved, in words. */
export const whyText = (c: Entry) => c.why === "pred" ? t("After {0}", c.by) : tx({ added: "New task", duration: "Its duration", constraint: "Its constraint", links: "Its links", actual: "Its actual dates", status: "The status date", "": "" }[c.why] ?? "");
/** What a record compares with, in words. */
const against = (a: string, n: number, name: string) => a === "opened" ? tx("the plan as opened") : a === "saved" ? t("the last saved version ({0})", name) : a === "baseline" ? (n ? t("Baseline {0}", n) : tx("the baseline")) : a === "period" ? t("the closed period {0}", name) : name;
const title = (a: string, n: number, name: string) => a === "opened" ? tx("Changes since opened") : t("Changes against {0}", against(a, n, name));
/** The summary line: finish before and after, tasks moved, added, deleted, on and off the critical path. */
export const summary = (r: Rec) => [t("Finish {0} → {1} ({2} d, {3})", fd(r.finish[0]), fd(r.finish[1]), sign(r.days), r.finish_var), t("{0} tasks moved", r.moved), t("{0} added", r.added), t("{0} deleted", r.deleted),
  ...(r.entered ? [t("{0} joined the critical path", r.entered)] : []), ...(r.left ? [t("{0} left it", r.left)] : [])].join(" · ");

/** Works out the record against `a` (n: the baseline or closed period) and shows it under the Gantt. */
export const run = async (a: string, n = 0) => {
  const r = await call<[string, Rec] | null>("compare", { against: a, n, path: null });
  if (!r) return false;
  setRec({ against: a, n, name: r[0], rev: out()?.rev ?? 0, tab: out()?.tab ?? 0, r: r[1] });
  if (ghost()?.name === "changes") showMarks(true);
  if (!["gantt", "tracking"].includes(view())) setView("gantt");
  return true;
};
/** Marks and ghost bars of the record on the Gantt, or none. */
const showMarks = (on: boolean) => {
  const x = rec()?.r;
  if (!on || !x) { if (ghost()?.name === "changes") setGhost(null); return; }
  setGhost({ name: "changes", bars: new Map(x.ghost.map(g => [g[0], [g[1], g[2]]])), marks: new Map(x.marks) });
};
export const closeRecord = () => { showMarks(false); setRec(null); };

/** Compare Projects: what to compare the plan with, then the change record. */
export const compare = () => openDialog(() => {
  const s = out()!.summary, snaps = P().snapshots, bls = s.baselines ?? [];
  const [w, setW] = createSignal(out()!.path ? "saved" : "opened");
  const [bl, setBl] = createSignal(bls[0] ?? 0), [pd, setPd] = createSignal(Math.max(0, snaps.length - 1));
  const opt = (k: string, l: string, off = false, more?: JSX.Element) => <label class="chk" classList={{ off }}><input type="radio" name="cmpw" checked={w() === k} disabled={off} onChange={() => setW(k)} />{tx(l)}{more}</label>;
  return <Dialog title="Compare Projects" okText="Compare" help="compare" ok={() => w() === "revision" ? (setTimeout(() => import("./revision").then(m => m.bringIn()), 0), undefined) : run(w(), w() === "baseline" ? bl() : w() === "period" ? pd() : 0).then(ok => ok || false)}>
    <p class="muted">The change record lists the tasks added and deleted and every change of dates, durations, links, constraints, progress, resources and cost, with why the dates moved, the tasks critical first.</p>
    <div class="cmpw">
      {opt("saved", "The last saved version of this file", !out()!.path)}
      {opt("opened", "The plan as it was opened (changes since opened)")}
      {opt("baseline", "A baseline", !bls.length, <select disabled={!bls.length} onChange={e => { setBl(+e.currentTarget.value); setW("baseline"); }}><For each={bls}>{n => <option value={n} selected={n === bl()}>{n ? t("Baseline {0}", n) : tx("Baseline")}</option>}</For></select>)}
      {opt("period", "A closed period", !snaps.length, <select disabled={!snaps.length} onChange={e => { setPd(+e.currentTarget.value); setW("period"); }}><For each={snaps}>{(x, i) => <option value={i()} selected={i() === pd()}>{x.label || x.date || ""}</option>}</For></select>)}
      {opt("file", "Another plan file (.dplan, .xml, .xer)…")}
      {opt("revision", "A revision of this plan from someone else: accept or reject its changes…")}
    </div>
  </Dialog>;
});

/** The change record as a table: filters by kind, search, a click selects the task. */
const RecordTable = (p: { items: Entry[]; click?: (c: Entry) => void; max?: number }) => {
  const shown = () => p.items;
  return <>
    <table class="tbl chgtbl"><thead><tr><th>Change</th><th>ID</th><th>Task</th><th>Was</th><th>Now</th><th class="r" title="How far the task's finish moved, calendar days">Moved</th><th>Why</th></tr></thead>
      <tbody><For each={shown().slice(0, p.max ?? 2000)}>{c => <tr onClick={() => p.click?.(c)} classList={{ crit: c.crit }}>
        <td><span class="pill" classList={{ ok: c.kind === "Added", err: c.kind === "Deleted" || c.kind === "Link deleted" || c.cp > 0, warn: c.kind.startsWith("Link") || c.kind === "Duration" || c.kind === "Constraint" }}>{tx(c.kind)}</span></td>
        <td>{c.id}</td><td>{c.name}</td><td class="muted">{c.kind === "Critical path" ? tx(c.was) : c.was || "—"}</td><td>{c.kind === "Critical path" ? tx(c.now) : c.now || "—"}</td>
        <td class="r" classList={{ late: c.days > 0 }}>{c.days ? sign(c.days) : ""}</td><td class="muted">{whyText(c)}</td></tr>}</For></tbody></table>
    <Show when={shown().length > (p.max ?? 2000)}><p class="muted">{t("The first {0} of {1} are shown; Export… writes them all.", p.max ?? 2000, shown().length)}</p></Show>
  </>;
};

/** The pane under the Gantt while a change record is open. */
export const ChangesPane = () => {
  const x = () => rec()!;
  const [kind, setKind] = createSignal(""), [q, setQ] = createSignal("");
  const name = () => title(x().against, x().n, x().name);
  const stale = () => (out()?.rev ?? 0) !== x().rev;
  const items = createMemo(() => { const k = kind(), s = q().trim().toLowerCase(); return x().r.items.filter(c => (!k || c.kind === k) && (!s || `${c.id} ${c.name} ${c.was} ${c.now}`.toLowerCase().includes(s))); });
  const go = (c: Entry) => {
    if (c.kind === "Deleted") return toast("This task is not in the plan any more.");
    if (!grid().rows.some(r => r.uid === c.uid)) return toast("The task is not shown: a filter or a folded summary hides it.");
    selectUid(c.uid);
  };
  const sheet = async () => { const o = await call<Out | null>("change_sheet", { items: items(), title: `${name()}: ${summary(x().r)}` }); if (o) { setOut(o); toast("The change record is in a new sheet (Sheets). Undo takes it back.", true); } };
  const exp = async () => { const p = await call<string | null>("export_changes", { items: items(), title: `${name()}: ${summary(x().r)}` }); if (p) toast(t("Saved to {0}", p), true); };
  return <div class="chgpane">
    <div class="chghead"><b>{name()}</b><span class="muted">{summary(x().r)}</span><span class="grow" />
      <Show when={stale() && x().against !== "file"}><button class="btn sm pri" onClick={() => run(x().against, x().n)} title="The plan changed since: work the record out again">Refresh</button></Show>
      <label class="chk"><input type="checkbox" checked={ghost()?.name === "changes"} onChange={e => showMarks(e.currentTarget.checked)} />{tx("Show changes on the Gantt")}</label>
      <button class="btn sm" onClick={compare}>Compare with…</button><button class="btn sm" onClick={sheet}>To a sheet</button><button class="btn sm" onClick={exp}>Export…</button>
      <button class="x" title="Close the change record" onClick={closeRecord}>×</button></div>
    <ProtectLines list={x().r.protect} />
    <div class="chgbar"><div class="chips"><button class="chip" classList={{ on: !kind() }} onClick={() => setKind("")}>{t("All {0}", x().r.items.length)}</button><For each={x().r.counts}>{([k, n]) => <button class="chip" classList={{ on: kind() === k }} onClick={() => setKind(kind() === k ? "" : k)}>{tx(k)} {n}</button>}</For></div>
      <input class="chgq" type="search" placeholder="Search ID, task or value" value={q()} onInput={e => setQ(e.currentTarget.value)} /></div>
    <div class="chgbody"><Show when={x().r.items.length} fallback={<p class="empty">No changes.</p>}><RecordTable items={items()} click={go} /></Show></div>
  </div>;
};

/** The change record as a report section (printed with the report): the record open under the Gantt, else the changes since the last closed period. */
export const RecordSection = (p: { max?: number }) => {
  const [r] = createResource(() => [tick(), rec()?.rev, P().snapshots.length], async () => {
    const x = rec();
    if (x) return { title: title(x.against, x.n, x.name), r: x.r };
    const k = P().snapshots.length - 1;
    if (k < 0) return null;
    const o = await call<[string, Rec] | null>("compare", { against: "period", n: k, path: null });
    return o ? { title: title("period", k, o[0]), r: o[1] } : null;
  });
  return <div class="panel rsec"><h2>{r()?.title ?? tx("Changes")}</h2>
    <Show when={r()} fallback={<p class="empty">Close a period (Progress › Close Period) or compare the plan (Report › Compare Projects) to see what changed.</p>}>{x => <>
      <p class="muted">{summary(x().r)}</p>
      <ProtectLines list={x().r.protect} />
      <Show when={x().r.items.length} fallback={<p class="empty">No changes.</p>}><RecordTable items={x().r.items} max={p.max ?? 60} /></Show>
    </>}</Show>
  </div>;
};
