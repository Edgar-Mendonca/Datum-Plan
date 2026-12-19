// Critical chain (CCPM): the settings dialog (Schedule › Critical Chain), Update Buffer Status, and
// the Buffers view with its fever chart. The engine (ccpm.rs) does the work; this only shows it.
import { For, Show, createResource, createSignal } from "solid-js";
import { act, call, out, tick, toast, P, setSel, setView, closeDialog, openDialog } from "./store";
import { Dialog, Row, Pick, Check, Text } from "./ui";
import { Page } from "./views";
import { Kpi } from "./reports";
import { iso, dateDay } from "./api";

export type BufInfo = { uid: number; name: string; kind: "Project" | "Feeding" | "Milestone" | "Phase" | "Resource"; start: string | null; finish: string | null; size_days: number; used_days: number; used_share: number; zone: string | null; protects: string[]; feeds: string | null;
  readings: { date: string; chain_complete: number; buffer_used: number }[] };
type Link = { uid: number; name: string };
export type CcpmInfo = { on: boolean; share?: number; method?: string; feeding?: boolean; chain?: Link[]; others?: Link[][]; warnings?: string[]; focused_finish?: string | null; committed_finish?: string | null; buffers?: BufInfo[] };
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
      <For each={p.buffers.filter(b => b.kind !== "Resource")}>{(b, k) => {
        const pts = b.readings.map(r => [X(r.chain_complete), Y(r.buffer_used)] as const);
        const last = b.readings[b.readings.length - 1];
        return <g>
          <Show when={pts.length > 1}><polyline points={pts.map(q => q.join(",")).join(" ")} fill="none" stroke={b.kind === "Project" ? "#0B5CAD" : "#6B7A8C"} stroke-width={b.kind === "Project" ? 2 : 1.2} /></Show>
          <For each={pts}>{(q, j) => <circle cx={q[0]} cy={q[1]} r={j() === pts.length - 1 ? 5 : 3} fill={last ? ZONE[zoneOf(b.readings[j()])] : "#999"} stroke="#fff"><title>{`${b.name} · ${b.readings[j()].date}: chain ${Math.round(b.readings[j()].chain_complete * 100)}% complete, buffer ${Math.round(b.readings[j()].buffer_used * 100)}% used`}</title></circle>}</For>
          <Show when={last}><text x={pts[pts.length - 1][0] + 7} y={pts[pts.length - 1][1] - 6 - k() * 0} font-size="10" fill="#223">{short(b)}</text></Show>
        </g>;
      }}</For>
    </svg>
  );
};
const short = (b: BufInfo) => b.kind === "Project" ? "Project buffer" : b.name.replace("Feeding Buffer – ", "FB ").replace("Phase Buffer – ", "Phase ").replace("Milestone Buffer – ", "MB ");
const protects = (b: BufInfo) => b.kind === "Project" ? "the critical chain" : b.kind === "Phase" ? `the chain ending with ${b.protects[b.protects.length - 1] ?? ""}` : b.kind === "Milestone" ? `${b.feeds} (the chain before it)` : `${b.feeds} (from ${b.protects[0] ?? ""})`;
const zoneOf = (r: { chain_complete: number; buffer_used: number }) => (r.buffer_used > 0.3 + 0.6 * Math.min(1, r.chain_complete) ? "red" : r.buffer_used > 0.15 + 0.6 * Math.min(1, r.chain_complete) ? "yellow" : "green");

const BufTable = (p: { buffers: BufInfo[] }) => (
  <table class="tbl"><thead><tr><th>Buffer</th><th>Protects</th><th class="r">Size</th><th class="r">Used</th><th class="r">Used %</th><th class="r">Chain done</th><th>Zone</th></tr></thead>
    <tbody><For each={p.buffers.filter(b => b.kind !== "Resource")}>{b => { const r = b.readings[b.readings.length - 1]; const z = r ? zoneOf(r) : null; return (
      <tr class="click" onClick={() => { setSel([b.uid]); setView("gantt"); }} title="Show it on the Gantt chart">
        <td><b>{b.name}</b></td><td class="muted">{protects(b)}</td>
        <td class="r">{fmt(b.size_days)} d</td><td class="r">{fmt(b.used_days)} d</td><td class="r">{Math.round(b.used_share * 100)}%</td><td class="r">{r ? `${Math.round(r.chain_complete * 100)}%` : "–"}</td>
        <td>{z ? <span class="zone" style={{ background: ZONE[z] }}>{z}</span> : <span class="muted">no reading yet</span>}</td>
      </tr>); }}</For></tbody></table>
);

/** Resource buffers: the alerts, each the day to tell people they are needed on a chain. */
const Alerts = (p: { buffers: BufInfo[] }) => { const a = () => p.buffers.filter(b => b.kind === "Resource"); return (
  <Show when={a().length}><h3>Resource alerts</h3><table class="tbl"><thead><tr><th>Alert on</th><th>Who, for what</th></tr></thead>
    <tbody><For each={a()}>{b => <tr class="click" onClick={() => { setSel([b.uid]); setView("gantt"); }}><td>{b.start ?? "–"}</td><td>{b.name.replace("Resource Buffer – ", "")}</td></tr>}</For></tbody></table></Show>); };

/** What the last build could not protect, or where a buffer runs into a later phase. */
const Warnings = (p: { list?: string[] }) => <Show when={p.list?.length}><div class="warnbox"><b>Check</b><ul><For each={p.list}>{w => <li>{w}</li>}</For></ul></div></Show>;

/** Schedule › Critical Chain: turn it on (or rebuild the buffers), set how, or turn it off. */
export const criticalChain = () => openDialog(() => {
  const c = P().ccpm, on = !!c?.on;
  const [share, setShare] = createSignal(String(Math.round((c?.share ?? 0.5) * 100)));
  const [method, setMethod] = createSignal(({ Ssq: "ssq", Pct: "pct", Risk: "risk" } as Record<string, string>)[c?.method ?? ""] ?? "half");
  const [feeding, setFeeding] = createSignal(c?.feeding ?? true), [level, setLevel] = createSignal(c?.level ?? true), [reset, setReset] = createSignal(false);
  const [pct, setPct] = createSignal(String(Math.round((c?.pct ?? 0.5) * 100))), [minDays, setMinDays] = createSignal(String(c?.min_days ?? 0)), [conf, setConf] = createSignal(String(c?.conf ?? 80));
  const [late, setLate] = createSignal(c?.late ?? true), [miles, setMiles] = createSignal(c?.milestones ?? false), [res, setRes] = createSignal(c?.resource ?? false), [resDays, setResDays] = createSignal(String(c?.res_days ?? 5));
  const [info] = createResource(() => tick(), () => ccpmInfo());
  const go = async () => {
    const sh = +share() / 100;
    if (!(sh >= 0.05 && sh <= 1)) { toast("The focused share is between 5 and 100 % of the safe duration."); return false; }
    const pc = +pct() / 100, md = +minDays(), rd = +resDays();
    if (method() === "pct" && !(pc >= 0.05 && pc <= 2)) { toast("The buffer share is between 5 and 200 % of the chain."); return false; }
    if (!(md >= 0 && md <= 1000)) { toast("The smallest buffer is from 0 to 1000 days."); return false; }
    if (res() && !(rd > 0 && rd <= 100)) { toast("The resource alert is from 1 to 100 days ahead."); return false; }
    const ok = await act({ Ccpm: { on: true, share: sh, method: method(), feeding: feeding(), level: level(), reset: reset(), pct: pc, min_days: md, conf: +conf(), late: late(), milestones: miles(), resource: res(), res_days: rd } });
    if (ok) { const i = await ccpmInfo(); const w = i?.warnings?.length ?? 0; toast(`Critical chain ${on ? "rebuilt" : "on"}: ${i?.chain?.length ?? 0} tasks on the chain, ${i?.buffers?.length ?? 0} buffer(s); finish to promise ${i?.committed_finish ?? "–"}.${w ? ` ${w} thing(s) to check in Buffers.` : ""}`, true); }
    return ok ? undefined : false;
  };
  return (
    <Dialog title="Critical Chain" help="ccpm" wide okText={on ? "Rebuild Buffers" : "Turn On"} ok={go}
      extra={<Show when={on}><button class="btn" onClick={() => { closeDialog(); bufferStatus(); }}>Update Buffer Status</button><button class="btn" onClick={() => { closeDialog(); setView("ccpm"); }}>Buffers & Fever Chart</button>
        <button class="btn" onClick={async () => { if (await act({ Ccpm: { on: false } })) { closeDialog(); toast("Critical chain off: every task has its safe duration back.", true); } }}>Turn Off</button></Show>}>
      <p class="muted">Each task has a <b>safe</b> duration (with the usual padding) and a <b>focused</b> one (no padding, about even odds). Turned on, the plan runs on the focused durations, people are levelled, and the <b>critical chain</b> is found: the longest chain of tasks, counting both the links and who waits for whom. The safety taken out is pooled into <b>buffers</b>: a project buffer at the end of the chain (its end is the date to promise), a phase buffer after every other chain that ends on its own, and a feeding buffer where another chain joins one.</p>
      <div class="form">
        <Row label="Focused duration"><span><Text value={share()} set={setShare} /> % of the safe duration, for tasks with none typed</span></Row>
        <Row label="Buffer size"><Pick value={method()} set={setMethod} options={[["half", "Half of the safety removed"], ["ssq", "Root of the sum of squares (long chains)"], ["pct", "A share of the chain's length"], ["risk", "From the risk analysis (project buffer)"]]} /></Row>
        <Show when={method() === "pct"}><Row label="Share"><span><Text value={pct()} set={setPct} /> % of the chain's focused length</span></Row></Show>
        <Show when={method() === "risk"}><Row label="Confidence"><span><Pick value={conf()} set={setConf} options={[["50", "50 %"], ["80", "80 %"], ["90", "90 %"]]} /> chance of the date to promise; other buffers by the root of the sum of squares</span></Row></Show>
        <Row label="Smallest buffer"><span><Text value={minDays()} set={setMinDays} /> days (0: none)</span></Row>
        <Row label=""><Check label="Feeding buffers where other chains join a chain" value={feeding()} set={setFeeding} /></Row>
        <Row label=""><Check label="Start feeding chains as late as their buffers allow" value={late()} set={setLate} disabled={!feeding()} /></Row>
        <Row label=""><Check label="Milestone buffers before each milestone on a chain (phase gates)" value={miles()} set={setMiles} /></Row>
        <Row label=""><Check label="Resource buffers: alert people before they join a chain" value={res()} set={setRes} /></Row>
        <Show when={res()}><Row label="Alert"><span><Text value={resDays()} set={setResDays} /> working days ahead</span></Row></Show>
        <Row label=""><Check label="Level people first (the chain counts who waits for whom)" value={level()} set={setLevel} /></Row>
        <Row label=""><Check label="Recalculate every focused duration from the share (otherwise typed ones are kept)" value={reset()} set={setReset} /></Row>
      </div>
      <Show when={on && info()?.on ? info() : undefined}>{inf => { const i = inf(); return <>
        <div class="kpis">
          <Kpi v={i.focused_finish ?? "–"} l="focused finish (the chain on focused durations)" />
          <Kpi v={i.committed_finish ?? "–"} l="finish to promise (end of the project buffer)" good />
          <Kpi v={String(i.chain?.length ?? 0)} l="tasks on the critical chain" />
        </div>
        <Warnings list={i.warnings} />
        <BufTable buffers={i.buffers ?? []} />
      </>; }}</Show>
    </Dialog>
  );
});

const Chain = (p: { list: Link[] }) => <ol class="chain"><For each={p.list}>{t => <li><a href="#" onClick={e => { e.preventDefault(); setSel([t.uid]); setView("gantt"); }}>{t.name}</a></li>}</For></ol>;

/** The Buffers view: the chain's dates, each buffer and the fever chart. */
export const BuffersView = () => {
  const [info] = createResource(() => [tick(), out()?.tab] as const, () => ccpmInfo());
  return (
    <Page title="Critical Chain Buffers" help="ccpm" tools={<>
      <button class="btn" onClick={criticalChain}>Critical Chain…</button>
      <Show when={info()?.on}><button class="btn primary" onClick={bufferStatus} title="Take a reading on the status date">Update Buffer Status</button></Show>
    </>}>
      <Show when={info()?.on ? info() : undefined} fallback={<div class="empty"><p>Critical chain is off for this plan.</p><p class="muted">Schedule › Critical Chain turns it on: tasks run on their focused durations, the critical chain is found and buffers protect the finish.</p><button class="btn primary" onClick={criticalChain}>Critical Chain…</button></div>}>
        {inf => { const i = inf(); const late = (i.buffers ?? []).filter(b => b.kind !== "Resource").filter(b => { const r = b.readings[b.readings.length - 1]; return r && zoneOf(r) === "red"; }).length; return <>
          <div class="kpis">
            <Kpi v={i.focused_finish ?? "–"} l="focused finish" />
            <Kpi v={i.committed_finish ?? "–"} l="finish to promise" good />
            <Kpi v={String(i.chain?.length ?? 0)} l="tasks on the critical chain" />
            <Kpi v={String(late)} l="buffers in the red: act now" bad={late > 0} />
          </div>
          <div class="ccrow">
            <div><h3>Fever chart</h3><FeverChart buffers={i.buffers ?? []} />
              <p class="muted">Green: on track. Yellow: watch, plan how to recover. Red: act now. Each point is a buffer status reading; take one at every progress update.</p></div>
            <div class="grow"><Warnings list={i.warnings} /><h3>Buffers</h3><BufTable buffers={i.buffers ?? []} />
              <Alerts buffers={i.buffers ?? []} />
              <h3>The critical chain</h3><Chain list={i.chain ?? []} />
              <For each={i.others ?? []}>{ch => <><h3>Chain ending with {ch[ch.length - 1]?.name}</h3><Chain list={ch} /></>}</For></div>
          </div>
        </>; }}
      </Show>
    </Page>
  );
};
