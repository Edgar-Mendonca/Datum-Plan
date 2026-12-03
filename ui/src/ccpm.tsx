// Critical chain (CCPM): the settings dialog (Project › Critical Chain), Update Buffer Status, and
// the Buffers view with its fever chart. The engine (ccpm.rs) does the work; this only shows it.
import { For, Show, createResource, createSignal } from "solid-js";
import { act, call, out, tick, toast, P, setSel, setView, closeDialog, openDialog } from "./store";
import { Dialog, Row, Pick, Check, Text } from "./ui";
import { Page } from "./views";
import { Kpi } from "./reports";
import { iso, dateDay } from "./api";

export type BufInfo = { uid: number; name: string; kind: "Project" | "Feeding"; size_days: number; used_days: number; used_share: number; zone: string | null; protects: string[]; feeds: string | null;
  readings: { date: string; chain_complete: number; buffer_used: number }[] };
export type CcpmInfo = { on: boolean; share?: number; method?: string; feeding?: boolean; chain?: { uid: number; name: string }[]; focused_finish?: string | null; committed_finish?: string | null; buffers?: BufInfo[] };
export const ccpmInfo = () => call<CcpmInfo>("ccpm_info");

const ZONE: Record<string, string> = { green: "#2E9D57", yellow: "#D9A400", red: "#C8102E" };
const fmt = (n: number) => (Math.round(n * 10) / 10).toString();

/** Buffer status on the status date (or today, if none is set). */
export const bufferStatus = async () => {
  const d = P().status ?? iso(dateDay(new Date()));
  if (await act({ BufferStatus: { date: d } })) toast(`Buffer status on ${d}: each buffer gives up what its chain has used.`, true);
};

/** The fever chart: each buffer's readings, chain % complete across and buffer % used up, on the zones. */
export const FeverChart = (p: { buffers: BufInfo[]; w?: number; h?: number }) => {
  const W = p.w ?? 520, H = p.h ?? 300, L = 44, B = 34, T = 12, R = 12, iw = W - L - R, ih = H - T - B;
  const X = (c: number) => L + Math.max(0, Math.min(1, c)) * iw, Y = (u: number) => T + ih - Math.max(0, Math.min(1.2, u)) / 1.2 * ih;
  return (
    <svg class="fever" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Fever chart">
      <path d={`M${X(0)},${Y(0)} L${X(1)},${Y(0)} L${X(1)},${Y(0.6)} L${X(0)},${Y(0.15)} Z`} fill="#2E9D57" fill-opacity="0.16" />
      <path d={`M${X(0)},${Y(0.15)} L${X(1)},${Y(0.75)} L${X(1)},${Y(0.9)} L${X(0)},${Y(0.3)} Z`} fill="#D9A400" fill-opacity="0.2" />
      <path d={`M${X(0)},${Y(0.3)} L${X(1)},${Y(0.9)} L${X(1)},${Y(1.2)} L${X(0)},${Y(1.2)} Z`} fill="#C8102E" fill-opacity="0.16" />
      <For each={[0, 0.25, 0.5, 0.75, 1]}>{v => <>
        <line x1={X(v)} x2={X(v)} y1={T} y2={T + ih} stroke="#0002" /><text x={X(v)} y={H - B + 14} font-size="10" text-anchor="middle" fill="#5C6B7A">{v * 100}%</text>
        <line x1={L} x2={L + iw} y1={Y(v)} y2={Y(v)} stroke="#0002" /><text x={L - 6} y={Y(v) + 3} font-size="10" text-anchor="end" fill="#5C6B7A">{v * 100}%</text>
      </>}</For>
      <text x={L + iw / 2} y={H - 4} font-size="10.5" text-anchor="middle" fill="#334">Chain complete</text>
      <text x={12} y={T + ih / 2} font-size="10.5" text-anchor="middle" fill="#334" transform={`rotate(-90 12 ${T + ih / 2})`}>Buffer used</text>
      <For each={p.buffers}>{(b, k) => {
        const pts = b.readings.map(r => [X(r.chain_complete), Y(r.buffer_used)] as const);
        const last = b.readings[b.readings.length - 1];
        return <g>
          <Show when={pts.length > 1}><polyline points={pts.map(q => q.join(",")).join(" ")} fill="none" stroke={b.kind === "Project" ? "#0B5CAD" : "#6B7A8C"} stroke-width={b.kind === "Project" ? 2 : 1.2} /></Show>
          <For each={pts}>{(q, j) => <circle cx={q[0]} cy={q[1]} r={j() === pts.length - 1 ? 5 : 3} fill={last ? ZONE[zoneOf(b.readings[j()])] : "#999"} stroke="#fff"><title>{`${b.name} · ${b.readings[j()].date}: chain ${Math.round(b.readings[j()].chain_complete * 100)}% complete, buffer ${Math.round(b.readings[j()].buffer_used * 100)}% used`}</title></circle>}</For>
          <Show when={last}><text x={pts[pts.length - 1][0] + 7} y={pts[pts.length - 1][1] - 6 - k() * 0} font-size="10" fill="#223">{b.kind === "Project" ? "Project buffer" : b.name.replace("Feeding Buffer – ", "FB ")}</text></Show>
        </g>;
      }}</For>
    </svg>
  );
};
const zoneOf = (r: { chain_complete: number; buffer_used: number }) => (r.buffer_used > 0.3 + 0.6 * Math.min(1, r.chain_complete) ? "red" : r.buffer_used > 0.15 + 0.6 * Math.min(1, r.chain_complete) ? "yellow" : "green");

const BufTable = (p: { buffers: BufInfo[] }) => (
  <table class="tbl"><thead><tr><th>Buffer</th><th>Protects</th><th class="r">Size</th><th class="r">Used</th><th class="r">Used %</th><th class="r">Chain done</th><th>Zone</th></tr></thead>
    <tbody><For each={p.buffers}>{b => { const r = b.readings[b.readings.length - 1]; const z = r ? zoneOf(r) : null; return (
      <tr class="click" onClick={() => { setSel([b.uid]); setView("gantt"); }} title="Show it on the Gantt chart">
        <td><b>{b.name}</b></td><td class="muted">{b.kind === "Project" ? "the critical chain" : `${b.feeds} (from ${b.protects[0] ?? ""})`}</td>
        <td class="r">{fmt(b.size_days)} d</td><td class="r">{fmt(b.used_days)} d</td><td class="r">{Math.round(b.used_share * 100)}%</td><td class="r">{r ? `${Math.round(r.chain_complete * 100)}%` : "–"}</td>
        <td>{z ? <span class="zone" style={{ background: ZONE[z] }}>{z}</span> : <span class="muted">no reading yet</span>}</td>
      </tr>); }}</For></tbody></table>
);

/** Project › Critical Chain: turn it on (or rebuild the buffers), set how, or turn it off. */
export const criticalChain = () => openDialog(() => {
  const c = P().ccpm, on = !!c?.on;
  const [share, setShare] = createSignal(String(Math.round((c?.share ?? 0.5) * 100)));
  const [method, setMethod] = createSignal(c?.method === "Ssq" ? "ssq" : "half");
  const [feeding, setFeeding] = createSignal(c?.feeding ?? true), [level, setLevel] = createSignal(c?.level ?? true), [reset, setReset] = createSignal(false);
  const [info] = createResource(() => tick(), () => ccpmInfo());
  const go = async () => {
    const sh = +share() / 100;
    if (!(sh >= 0.05 && sh <= 1)) { toast("The focused share is between 5 and 100 % of the safe duration."); return false; }
    const ok = await act({ Ccpm: { on: true, share: sh, method: method(), feeding: feeding(), level: level(), reset: reset() } });
    if (ok) { const i = await ccpmInfo(); toast(`Critical chain ${on ? "rebuilt" : "on"}: ${i?.chain?.length ?? 0} tasks on the chain, ${i?.buffers?.length ?? 0} buffer(s); finish to promise ${i?.committed_finish ?? "–"}.`, true); }
    return ok ? undefined : false;
  };
  return (
    <Dialog title="Critical Chain" help="ccpm" wide okText={on ? "Rebuild Buffers" : "Turn On"} ok={go}
      extra={<Show when={on}><button class="btn" onClick={() => { closeDialog(); bufferStatus(); }}>Update Buffer Status</button><button class="btn" onClick={() => { closeDialog(); setView("ccpm"); }}>Buffers & Fever Chart</button>
        <button class="btn" onClick={async () => { if (await act({ Ccpm: { on: false } })) { closeDialog(); toast("Critical chain off: every task has its safe duration back.", true); } }}>Turn Off</button></Show>}>
      <p class="muted">Each task has a <b>safe</b> duration (with the usual padding) and a <b>focused</b> one (no padding, about even odds). Turned on, the plan runs on the focused durations, people are levelled, and the <b>critical chain</b> is found: the longest chain of tasks, counting both the links and who waits for whom. The safety taken out is pooled into <b>buffers</b>: a project buffer at the end of the chain (its end is the date to promise) and a feeding buffer where another chain joins it.</p>
      <div class="form">
        <Row label="Focused duration"><span><Text value={share()} set={setShare} /> % of the safe duration, for tasks with none typed</span></Row>
        <Row label="Buffer size"><Pick value={method()} set={setMethod} options={[["half", "Half of the safety removed"], ["ssq", "Root of the sum of squares (long chains)"]]} /></Row>
        <Row label=""><Check label="Feeding buffers where other chains join the critical chain" value={feeding()} set={setFeeding} /></Row>
        <Row label=""><Check label="Level people first (the chain counts who waits for whom)" value={level()} set={setLevel} /></Row>
        <Row label=""><Check label="Recalculate every focused duration from the share (otherwise typed ones are kept)" value={reset()} set={setReset} /></Row>
      </div>
      <Show when={on && info()?.on ? info() : undefined}>{inf => { const i = inf(); return <>
        <div class="kpis">
          <Kpi v={i.focused_finish ?? "–"} l="focused finish (the chain on focused durations)" />
          <Kpi v={i.committed_finish ?? "–"} l="finish to promise (end of the project buffer)" good />
          <Kpi v={String(i.chain?.length ?? 0)} l="tasks on the critical chain" />
        </div>
        <BufTable buffers={i.buffers ?? []} />
      </>; }}</Show>
    </Dialog>
  );
});

/** The Buffers view: the chain's dates, each buffer and the fever chart. */
export const BuffersView = () => {
  const [info] = createResource(() => [tick(), out()?.tab] as const, () => ccpmInfo());
  return (
    <Page title="Critical Chain Buffers" help="ccpm" tools={<>
      <button class="btn" onClick={criticalChain}>Critical Chain…</button>
      <Show when={info()?.on}><button class="btn primary" onClick={bufferStatus} title="Take a reading on the status date">Update Buffer Status</button></Show>
    </>}>
      <Show when={info()?.on ? info() : undefined} fallback={<div class="empty"><p>Critical chain is off for this plan.</p><p class="muted">Project › Critical Chain turns it on: tasks run on their focused durations, the critical chain is found and buffers protect the finish.</p><button class="btn primary" onClick={criticalChain}>Critical Chain…</button></div>}>
        {inf => { const i = inf(); const late = (i.buffers ?? []).filter(b => { const r = b.readings[b.readings.length - 1]; return r && zoneOf(r) === "red"; }).length; return <>
          <div class="kpis">
            <Kpi v={i.focused_finish ?? "–"} l="focused finish" />
            <Kpi v={i.committed_finish ?? "–"} l="finish to promise" good />
            <Kpi v={String(i.chain?.length ?? 0)} l="tasks on the critical chain" />
            <Kpi v={String(late)} l="buffers in the red: act now" bad={late > 0} />
          </div>
          <div class="ccrow">
            <div><h3>Fever chart</h3><FeverChart buffers={i.buffers ?? []} />
              <p class="muted">Green: on track. Yellow: watch, plan how to recover. Red: act now. Each point is a buffer status reading; take one at every progress update.</p></div>
            <div class="grow"><h3>Buffers</h3><BufTable buffers={i.buffers ?? []} />
              <h3>The critical chain</h3><ol class="chain"><For each={i.chain ?? []}>{t => <li><a href="#" onClick={e => { e.preventDefault(); setSel([t.uid]); setView("gantt"); }}>{t.name}</a></li>}</For></ol></div>
          </div>
        </>; }}
      </Show>
    </Page>
  );
};
