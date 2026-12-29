// Closed periods and the change ledger (ledger.rs), and the quality benchmark (quality.rs). The engine
// stores each period's figures, source hash and ledger when the period is closed; this window shows
// them, exports the ledger and sends a correction (Op::PeriodCorrect: the only way to reopen a period).
import { For, Show, createResource, createSignal } from "solid-js";
import { act, call, kept, openDialog, tick, toast } from "./store";
import { Dialog, Row, Text, Seg } from "./ui";
import { t, tx } from "./i18n";

export type Fig = { key: string; value: number | null; text: string };
type Line = { uid: number; id: string; name: string; scope?: string; start: [string, string]; finish: [string, string]; days: number; driver: string; cal?: [string, string]; status?: [string, string]; rem?: [string, string]; pct?: [string, string]; source?: string; by?: string; accepted?: string; crit?: boolean };
type Correction = { on: string | null; by: string; reason: string; figs: Fig[] };
export type Period = { n: number; label: string; date: string | null; state: string; hash: string; template: string; since: string; moved: number; figs: Fig[]; corrected: Fig[]; corrections: Correction[]; notes: string[]; lines: Line[]; shown: number; old: boolean };

/** The figures' names, as the engine's FIGS table says them. */
export const FIG_NAMES: Record<string, string> = { finish: "Forecast finish", bl_finish: "Baseline finish", variance: "Finish variance", pct: "% complete (duration)", pct_work: "% complete (work)", pct_phys: "% complete (physical)",
  progress: "Progress", planned: "Planned progress", spi: "SPI", cpi: "CPI", eac: "EAC", float: "Float of the critical path", bac: "Budget at completion (BAC)", cost: "Forecast cost", ac: "Actual cost", budget: "Current budget",
  issues: "Open issues", mh_planned: "Man-hours planned", mh_earned: "Man-hours earned", health: "Health score", tasks: "Tasks" };
const pair = (v?: [string, string]) => (v && (v[0] || v[1]) ? `${v[0] || "—"} → ${v[1] || "—"}` : "");
const [who, setWho] = kept("ledger-who", "");
const today = () => new Date().toISOString().slice(0, 10);

/** Progress › Closed Periods: every closed period, its figures (original and corrected) and its change ledger. */
export const closedPeriods = (start?: number) => openDialog(() => {
  // The period shown: the one asked for, else the last.
  const [n, setN] = createSignal<number>(start ?? -1);
  const [q, setQ] = createSignal("");
  const [v] = createResource(() => [tick(), n()] as const, ([, k]) => call<Period[]>("closed_periods", { n: k < 0 ? null : k }));
  const cur = () => { const all = v() ?? []; return all.find(x => x.n === n()) ?? all[all.length - 1]; };
  const exp = async () => { const f = await call<string | null>("ledger_export", { n: cur()!.n }); if (f) toast(t("Saved to {0}", f), true); };
  const lines = () => { const s = q().trim().toLowerCase(); return (cur()?.lines ?? []).filter(l => !s || `${l.id} ${l.name} ${l.driver} ${l.source ?? ""}`.toLowerCase().includes(s)); };
  return <Dialog title="Closed Periods" wide help="ledger" extra={<Show when={cur()}><button class="btn" onClick={() => correct(cur()!)}>Correct…</button><button class="btn" onClick={exp}>Export…</button></Show>}>
    <Show when={v()?.length} fallback={<p class="empty">No closed periods yet. Close one at each update (Progress › Close Period, or the last step of Update Period).</p>}>
      <div class="ledger">
        <table class="tbl ldperiods"><thead><tr><th>#</th><th>Period</th><th>Status date</th><th>State</th><th class="r">Moved</th><th>Compared with</th></tr></thead>
          <tbody><For each={v()}>{x => <tr classList={{ on: x.n === cur()?.n }} onClick={() => setN(x.n)}><td>{x.n + 1}</td><td>{x.label}</td><td>{x.date ?? ""}</td><td><span class="pill" classList={{ warn: x.state === "Corrected" }}>{tx(x.state)}</span></td><td class="r">{x.old ? "—" : x.moved}</td><td class="muted">{x.since}</td></tr>}</For></tbody></table>
        <Show when={cur()}>{c => <>
          <Show when={c().old}><p class="muted">This period was closed before closing records and ledgers were kept: its stored figures are shown.</p></Show>
          <div class="ldbody"><div class="ldside">
          <table class="tbl ldfigs"><thead><tr><th>Figure</th><th class="r">As closed</th><Show when={c().corrected.length}><th class="r">Corrected</th></Show></tr></thead>
            <tbody><For each={c().figs}>{f => { const k = c().corrected.find(x => x.key === f.key); return <tr><td>{tx(FIG_NAMES[f.key] ?? f.key)}</td><td class="r">{tx(f.text)}</td><Show when={c().corrected.length}><td class="r" classList={{ late: !!k && k.text !== f.text }}>{tx(k?.text ?? "")}</td></Show></tr>; }}</For></tbody></table>
          <For each={c().corrections}>{x => <p class="muted ldcor">{t("Corrected {0} by {1}: {2}", x.on ?? "", x.by, x.reason)}</p>}</For>
          <For each={c().notes}>{x => <p class="warnline">{x}</p>}</For>
          <Show when={!c().old}><p class="muted">{t("Source hash {0} · {1}", c().hash, c().template)}</p></Show>
          </div><div class="ldmain">
          <div class="chgbar"><b>{t("Change ledger: {0} tasks moved", c().moved)}</b><span class="grow" /><input class="chgq" type="search" placeholder="Search ID, task, driver or source" value={q()} onInput={e => setQ(e.currentTarget.value)} /></div>
          <Show when={c().lines.length} fallback={<p class="empty">{c().old ? tx("No ledger was kept for this period.") : tx("No task moved in this period.")}</p>}>
            <div class="ldwrap"><table class="tbl ldtbl"><thead><tr><th>ID</th><th>Task</th><th>Start</th><th>Finish</th><th class="r" title="How far the finish moved, calendar days">Moved</th><th>Driver</th><th>Calendar</th><th>Status</th><th>Remaining</th><th>Source</th><th>Author</th><th>Acceptance</th></tr></thead>
              <tbody><For each={lines()}>{l => <tr classList={{ crit: !!l.crit }}><td>{l.id}</td><td>{l.name}{l.scope ? <span class="pill" classList={{ ok: l.scope === "Added", err: l.scope === "Deleted" }}>{tx(l.scope)}</span> : null}</td>
                <td>{pair(l.start)}</td><td>{pair(l.finish)}</td><td class="r" classList={{ late: l.days > 0 }}>{l.days ? (l.days > 0 ? `+${l.days}` : `−${-l.days}`) : ""}</td><td class="lddrv">{l.driver}</td>
                <td>{pair(l.cal)}</td><td>{pair(l.status)}</td><td>{pair(l.rem)}</td><td>{l.source ?? ""}</td><td>{l.by ?? ""}</td><td>{l.accepted ?? ""}</td></tr>}</For></tbody></table></div>
            <Show when={c().shown < c().moved}><p class="muted">{t("The first {0} of {1} are shown; Export… writes them all.", c().shown, c().moved)}</p></Show>
          </Show>
          </div></div>
        </>}</Show>
      </div>
    </Show>
  </Dialog>;
});

/** Correct…: the corrected figures beside the original ones, with the reason and who makes it. */
const correct = (p: Period) => openDialog(() => {
  const nums = p.figs.filter(f => !["finish", "bl_finish"].includes(f.key));
  const [vals, setVals] = createSignal<Record<string, string>>({});
  const [reason, setReason] = createSignal(""), [by, setBy] = createSignal(who());
  const ok = async () => {
    const values = Object.entries(vals()).filter(([, x]) => x.trim() !== "").map(([k, x]) => [k, x.trim() === "—" ? null : Number(x.replace(/[^0-9.\-]/g, ""))]);
    if (!reason().trim()) { toast("A correction needs its reason."); return false; }
    if (!values.length) { toast("Type at least one corrected figure."); return false; }
    if (by().trim()) setWho(by().trim());
    const done = await act({ PeriodCorrect: { period: p.n, reason: reason(), by: by(), on: today(), values } });
    if (done) toast(t("Period {0} corrected: its original figures are kept beside the corrected ones.", p.label), true);
    return done || false;
  };
  return <Dialog title={t("Correct {0}", p.label)} ok={ok} okText="Correct" help="ledger">
    <p class="muted">A closed period is never changed by later edits. A correction keeps the original figures and records the corrected ones beside them, with the reason, who made it and the date; the period then reads Corrected. Type — for a figure that cannot be worked out.</p>
    <div class="form"><Row label="Reason"><Text value={reason()} set={setReason} /></Row><Row label="By"><Text value={by()} set={setBy} /></Row></div>
    <table class="tbl ldcorr"><thead><tr><th>Figure</th><th class="r">As closed</th><th>Corrected</th></tr></thead>
      <tbody><For each={nums}>{f => <tr><td>{tx(FIG_NAMES[f.key] ?? f.key)}</td><td class="r">{f.text}</td><td><input class="ldin" data-key={f.key} value={vals()[f.key] ?? ""} onInput={e => setVals({ ...vals(), [f.key]: e.currentTarget.value })} /></td></tr>}</For></tbody></table>
  </Dialog>;
});

type QRow = { key: string; name: string; unit: string; values: (number | null)[] };
type QCol = { name: string; file: string; status: string | null; grade: string; assessed: string; state: string; problem: string };
export type Bench = { plans: QCol[]; rows: QRow[]; trends: { plan: string; periods: string[]; rows: QRow[] }[]; unread: number; stale: number };
const cell = (r: QRow, v: number | null) => v === null ? "—" : r.unit === "%" ? `${v.toFixed(1)}%` : r.unit === "index" || r.unit === "ratio" ? v.toFixed(2) : r.unit === "pass" ? tx(v >= 100 ? "Pass" : "Fail") : r.unit === "score" ? v.toFixed(1) : String(Math.round(v));

/** Schedule › Quality Benchmark: the quality figures of this project's plans (or a folder's) side by side, and each plan's trend. */
export const qualityBench = () => openDialog(() => {
  const [b, setB] = createSignal<Bench | null>(null), [checks, setChecks] = createSignal(false);
  const run = async (folder: boolean) => { const r = await call<Bench | null>("quality_bench", { folder }); if (r) setB(r); };
  run(false);
  const rows = () => (b()?.rows ?? []).filter(r => !r.key.startsWith("cnt:") && (checks() || !r.key.startsWith("chk:")));
  return <Dialog title="Quality Benchmark" wide help="qualitybench" extra={<><button class="btn" onClick={() => run(false)}>This project</button><button class="btn" onClick={() => run(true)}>A folder…</button></>}>
    <p class="muted">The schedule-quality figures of several plans side by side: this plan with its subplans, or every plan in a folder. Plans that cannot be read, or whose status date lags the others by more than two weeks, are listed, never left out.</p>
    <Show when={b()} fallback={<p class="empty">Working it out…</p>}>{x => <div class="qbench">
      <div class="chgbar"><Seg options={[["", "Summary"], ["c", "With every check"]]} value={checks() ? "c" : ""} set={k => setChecks(k === "c")} /><span class="grow" /><span class="muted">{t("{0} plans · {1} not read · {2} stale", x().plans.length, x().unread, x().stale)}</span></div>
      <div class="ldwrap"><table class="tbl qtbl"><thead><tr><th>Figure</th><For each={x().plans}>{c => <th class="r" classList={{ late: c.state !== "" }} title={c.problem || c.file}>{c.name}{c.state ? ` (${tx(c.state === "unread" ? "not read" : "stale")})` : ""}</th>}</For></tr></thead>
        <tbody><For each={rows()}>{r => <tr><td>{tx(r.name)}</td><For each={r.values}>{v => <td class="r">{cell(r, v)}</td>}</For></tr>}</For></tbody></table></div>
      <For each={x().plans.filter(c => c.state)}>{c => <p class="warnline">{t("{0}: {1} ({2})", c.name, tx(c.state === "unread" ? "not read" : "stale"), c.problem)}</p>}</For>
      <For each={x().trends}>{tr => <><h3>{t("{0} over its closed periods", tr.plan)}</h3>
        <div class="ldwrap"><table class="tbl qtrend"><thead><tr><th>Figure</th><For each={tr.periods}>{p => <th class="r">{tx(p)}</th>}</For></tr></thead>
          <tbody><For each={tr.rows.filter(r => !r.key.includes(":"))}>{r => <tr><td>{tx(r.name)}</td><For each={r.values}>{v => <td class="r">{cell(r, v)}</td>}</For></tr>}</For></tbody></table></div></>}</For>
    </div>}</Show>
  </Dialog>;
});
