// Resource › Optimise Resources (optimise.rs): the engine searches for the shortest finish (or the lowest
// peak) within the resources' capacity and returns the options, the trade-off and what holds the finish;
// this dialog shows them and applies the chosen one (Op::Optimise with its delays: one undo step).
import { For, Show, createSignal } from "solid-js";
import { createStore } from "solid-js/store";
import { fmtAt } from "./api";
import { act, call, openDialog, P, toast } from "./store";
import { Dialog, Row, Text, Pick, Seg } from "./ui";
import { t, tx } from "./i18n";

type Peak = { uid: number; name: string; peak: number; max: number };
type Moved = { uid: number; name: string; start: number; new_start: number; finish: number; new_finish: number };
export type Choice = { key: string; finish: number; days: number; peak: number; peaks: Peak[]; delay_days: number; moved: number; over_days: number; estimated: boolean; repaired: boolean; delays: [number, number][]; tasks: Moved[] };
type Hold = { uid: number; id: number; name: string; start: number; finish: number; by: string; resource: string; after: string; after_uid: number };
export type Outcome = { objective: string; options: Choice[]; pick: number; points: { finish: number; peak: number; front: boolean }[]; start: number; base_finish: number; finish_now: number; holds: Hold[]; more: { uid: number; name: string; steps: number; days: number }[];
  tasks: number; candidates: number; iterations: number; budget_hit: boolean; ms: number; nothing: boolean; limit_missed: boolean; fallback: boolean };
type Settings = { objective: string; budget_ms: number; iterations: number; seed: number; finish_by: string | null };

const NAMES: Record<string, string> = { finish: "Shortest finish", peak: "Lowest peak", balanced: "Best balance", levelling: "Today's levelling" };
const day = (t0: number) => Math.floor(t0 / 1440);

/** Finish against peak for every candidate tried: the front joined up, today's levelling and the options marked. */
const TradeOff = (p: { o: Outcome; sel: number }) => {
  const W = 280, H = 150, L = 34, B = 22;
  const pts = () => p.o.points;
  const all = () => [...pts().map(x => [day(x.finish), x.peak]), ...p.o.options.map(c => [day(c.finish), c.peak])];
  const xr = () => { const v = all().map(a => a[0]); const a = Math.min(...v), b = Math.max(...v); return [a, Math.max(b, a + 1)]; };
  const yr = () => { const v = all().map(a => a[1]); const a = Math.min(0, ...v), b = Math.max(...v); return [a, Math.max(b, a + 1)]; };
  const X = (d: number) => L + ((d - xr()[0]) / (xr()[1] - xr()[0])) * (W - L - 10);
  const Y = (v: number) => H - B - ((v - yr()[0]) / (yr()[1] - yr()[0])) * (H - B - 10);
  const front = () => pts().filter(x => x.front).map(x => `${X(day(x.finish))},${Y(x.peak)}`).join(" ");
  const lev = () => p.o.options.find(c => c.key === "levelling");
  return <svg class="optchart" viewBox={`0 0 ${W} ${H}`} width="100%" preserveAspectRatio="xMinYMin meet">
    <line x1={L} y1={H - B} x2={W - 6} y2={H - B} class="ax" /><line x1={L} y1={8} x2={L} y2={H - B} class="ax" />
    <text x={L} y={H - 6} class="lb">{fmtAt(xr()[0] * 1440)}</text><text x={W - 6} y={H - 6} class="lb" text-anchor="end">{fmtAt(xr()[1] * 1440)}</text>
    <text x={L - 4} y={Y(yr()[1]) + 4} class="lb" text-anchor="end">{yr()[1]}</text><text x={L - 4} y={H - B} class="lb" text-anchor="end">{yr()[0]}</text>
    <text x={W - 6} y={14} class="lb" text-anchor="end">Peak (people at once)</text><text x={(W + L) / 2} y={H - 6} class="lb" text-anchor="middle">Finish</text>
    <polyline points={front()} class="front" />
    <For each={pts()}>{x => <circle cx={X(day(x.finish))} cy={Y(x.peak)} r={x.front ? 3 : 2} classList={{ pt: true, on: x.front }}><title>{`${fmtAt(x.finish, true)} · ${x.peak}`}</title></circle>}</For>
    <Show when={lev()}>{c => <rect x={X(day(c().finish)) - 4} y={Y(c().peak) - 4} width="8" height="8" class="lev"><title>{tx("Today's levelling")}</title></rect>}</Show>
    <Show when={p.o.options[p.sel]}>{c => <circle cx={X(day(c().finish))} cy={Y(c().peak)} r="6" class="sel"><title>{tx(NAMES[c().key])}</title></circle>}</Show>
  </svg>;
};

/** Resource › Optimise Resources: settings, the search, the options and what holds the finish; Apply writes the chosen option. */
export const optimiseResources = (sel: number[] = []) => openDialog(() => {
  const saved = P().optimise as Partial<Settings> | undefined;
  const [st, setSt] = createStore<Settings>({ objective: "finish", budget_ms: 3000, iterations: 0, seed: 1, finish_by: null, ...(saved ?? {}) });
  const [scope, setScope] = createSignal("all");
  const [o, setO] = createSignal<Outcome | null>(null);
  const [pick, setPick] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [cmp, setCmp] = createSignal(false);
  const uids = () => (scope() === "sel" ? sel : []);
  const run = async () => {
    setBusy(true);
    try { const r = await call<Outcome>("optimise_run", { uids: uids(), settings: { ...st } }); if (r) { setO(r); setPick(r.pick); setCmp(false); } } finally { setBusy(false); }
  };
  const cur = () => o()?.options[pick()];
  const apply = async () => {
    const c = cur();
    if (!c) { await run(); return false; }
    const ok = await act({ Optimise: { uids: uids(), option: c.key, settings: { ...st }, delays: c.delays } });
    if (ok) toast(t("{0} applied: {1} tasks moved, finish {2}.", tx(NAMES[c.key]), c.moved, fmtAt(c.finish, true)), true);
    return ok;
  };
  const by = (h: Hold) => (h.by === "resource" ? t("waits for {0} (busy on {1})", h.resource, h.after) : h.by === "link" ? t("waits for {0}", h.after) : tx("its own start"));
  return <Dialog title="Optimise Resources" wide help="optimise" okText={cur() ? "Apply" : "Search"} ok={apply} extra={<Show when={o()}><button class="btn" onClick={run} disabled={busy()}>Search again</button><button class="btn optcmp" classList={{ on: cmp() }} onClick={() => setCmp(!cmp())}>Compare</button></Show>}>
    <div class="form optform">
      <Row label="Objective"><Seg value={st.objective} set={x => setSt("objective", x)} options={[["finish", "Shortest finish"], ["peak", "Lowest peak"], ["balanced", "Balanced"]]} /></Row>
      <Row label="Finish no later than"><Text type="date" value={st.finish_by ?? ""} set={x => setSt("finish_by", x || null)} /></Row>
      <Row label="Tasks"><Pick value={scope()} set={setScope} options={sel.length ? [["all", "All tasks"], ["sel", t("The selected tasks ({0})", sel.length)]] : [["all", "All tasks"]]} /></Row>
      <Row label="Time budget (s)"><Text type="number" value={st.budget_ms / 1000} set={x => setSt("budget_ms", Math.round(Math.min(600, Math.max(0.1, +x || 3)) * 1000))} /></Row>
      <Row label="Candidates"><Text type="number" value={st.iterations || ""} placeholder={tx("By the plan's size")} set={x => setSt("iterations", Math.max(0, Math.min(100000, Math.round(+x || 0))))} /></Row>
      <Row label="Seed"><Text type="number" value={st.seed} set={x => setSt("seed", Math.max(0, Math.round(+x || 0)))} /></Row>
    </div>
    <Show when={busy()}><p class="note optbusy">{t("Searching… (at most {0} s)", st.budget_ms / 1000)}</p></Show>
    <Show when={!o() && !busy()}><p class="muted">The search tries many orders of the work, keeps every person and crew within capacity, and offers the shortest finish, the lowest peak and a balance, beside today's levelling. Nothing changes until you click Apply.</p></Show>
    <Show when={o()}>{r => <>
      <Show when={r().nothing}><p class="note">Nobody is over capacity: nothing to optimise.</p></Show>
      <Show when={!r().nothing}>
        <div class="optgrid"><div>
          <table class="tbl opttab"><thead><tr><th>Option</th><th>Finish</th><th class="r">Days later</th><th class="r">Peak</th><th class="r">Delay (days)</th><th class="r">Tasks moved</th></tr></thead>
            <tbody><For each={r().options}>{(c, k) => <tr classList={{ on: k() === pick() }} onClick={() => setPick(k())}>
              <td><input type="radio" checked={k() === pick()} /> {tx(NAMES[c.key] ?? c.key)}<Show when={k() === r().pick}> <span class="pill">{tx("picked")}</span></Show><Show when={c.estimated}> <span class="muted" title={tx("A plan this big is not levelled pass by pass here: the same placement in the levelling order stands in for it.")}>{tx("(estimated)")}</span></Show></td>
              <td>{fmtAt(c.finish, true)}</td><td class="r">{c.days > 0 ? `+${c.days}` : c.days}</td><td class="r">{c.peak}</td><td class="r">{c.delay_days}</td><td class="r">{c.moved}</td></tr>}</For></tbody></table>
          <Show when={cur()}>{c => <p class="muted optpeaks">{tx("Peak per resource")}: {c().peaks.map(x => `${x.name} ${x.peak} / ${x.max}`).join(" · ")}</p>}</Show>
          <Show when={r().fallback}><p class="muted">Nothing found finishes sooner than today's levelling.</p></Show>
          <Show when={r().limit_missed}><p class="note">No option finishes by the limit: the lowest peak and the balance are picked without it.</p></Show>
          <Show when={r().budget_hit}><p class="muted">{t("Stopped at the time budget after {0} of {1} candidates: a longer budget may find a better order.", r().candidates, r().iterations)}</p></Show>
          <Show when={!r().budget_hit}><p class="muted">{t("{0} candidates in {1} s. The same plan and settings give the same answer.", r().candidates, (r().ms / 1000).toFixed(1))}</p></Show>
        </div><div><TradeOff o={r()} sel={pick()} /><p class="muted small">Each dot is a candidate; the line joins those no other beats on both finish and peak. The square is today's levelling.</p></div></div>
        <Show when={!cmp()}>
          <h4>What holds the finish</h4>
          <Show when={r().holds.some(h => h.by === "resource")} fallback={<p class="muted">The links alone hold the finish: no task on the chain waits for a resource.</p>}>
            <table class="tbl optholds"><thead><tr><th>Task</th><th>Start</th><th>Finish</th><th>Why it starts then</th></tr></thead>
              <tbody><For each={r().holds}>{h => <tr classList={{ late: h.by === "resource" }}><td>{h.name}</td><td>{fmtAt(h.start)}</td><td>{fmtAt(h.finish, true)}</td><td>{by(h)}</td></tr>}</For></tbody></table>
            <Show when={r().more.length}><p class="optmore"><b>{tx("One more unit")}</b>: <For each={r().more}>{(m, k) => <>{k() ? " · " : ""}{t("{0}: {1} days sooner", m.name, m.days)}</>}</For></p></Show>
          </Show>
        </Show>
        <Show when={cmp() && cur()}>{c => <>
          <h4>{t("{0}: the tasks that move", tx(NAMES[c().key]))}</h4>
          <Show when={c().tasks.length} fallback={<p class="muted">No task moves.</p>}>
            <div class="mapwrap"><table class="tbl optmoved"><thead><tr><th>Task</th><th>Start</th><th>New start</th><th>Finish</th><th>New finish</th></tr></thead>
              <tbody><For each={c().tasks}>{m => <tr><td>{m.name}</td><td>{fmtAt(m.start)}</td><td><b>{fmtAt(m.new_start)}</b></td><td>{fmtAt(m.finish, true)}</td><td><b>{fmtAt(m.new_finish, true)}</b></td></tr>}</For></tbody></table></div>
            <Show when={c().moved > c().tasks.length}><p class="muted">{t("The first {0} of {1}, the furthest moved first.", c().tasks.length, c().moved)}</p></Show>
          </Show>
        </>}</Show>
      </Show>
    </>}</Show>
  </Dialog>;
});
