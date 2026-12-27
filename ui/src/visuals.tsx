// Project-controls visuals for custom dashboards and the Report Builder: SPI and CPI over the closed
// periods, the critical path's count and float, milestone trend, variance by phase, a look-ahead strip,
// progress by phase and period, manpower against capacity, and status cards (procurement, risks,
// schedule quality, documents, what changed). The engine works out every figure (controls.rs); these
// only draw them, each with a plain note of what to do when there is nothing to show yet.
import { For, JSX, Match, Show, Switch, createMemo, createResource } from "solid-js";
import { call, out, P, tick } from "./store";
import { CheckOut, Lookahead, ProcOut, RegOut, Trend, Usage, fmtDay } from "./api";
import { ChartBox, COL, bar, line } from "./charts";
import { label } from "./reports";
import { RiskMatrix } from "./views";
import { tx } from "./i18n";

type PerfPoint = { day: number; label: string; now: boolean; spi: number | null; cpi: number | null; spi_t: number | null; crit: number | null; near: number | null; float: number | null };
type PerfTrend = { points: PerfPoint[]; near_days: number };
type Moved = { uid: number; name: string; days: number };
type Delta = { since: number | null; label: string; finish_was: number; finish_now: number; finish_moved: number; pct_was: number; pct_now: number; finished: number; started: number; new_late: Moved[]; new_critical: number; added: number; slipped: Moved[] };
type VarRow = { uid: number; name: string; planned: number; actual: number; var: number; days: number | null };
type Heat = { days: number[]; rows: { uid: number; name: string; planned: number[]; actual: number[] }[] };

/** The visuals a dashboard tile or a report section can show, by key. */
export const VISUALS: [string, string][] = [
  ["perf", "SPI and CPI trend"], ["crittrend", "Critical path trend"], ["mstrend", "Milestone trend"], ["variance", "Variance by phase"],
  ["lookstrip", "Look-ahead strip"], ["heat", "Progress heat map"], ["capacity", "Manpower and capacity"], ["procstatus", "Procurement status"],
  ["riskmatrix", "Risk matrix"], ["quality", "Schedule quality"], ["docstatus", "Document status"], ["changes", "What changed this period"],
];
export const isVisual = (k?: string) => !!k && VISUALS.some(v => v[0] === k);
/** Visuals drawn as charts (with their own title bar outside a tile); the others are cards. */
const CHARTS = ["perf", "crittrend", "mstrend", "variance", "capacity"];
/** A card (not a chart): its tile scrolls on screen and grows on paper, as tables do. */
export const isCard = (k?: string) => isVisual(k) && !CHARTS.includes(k!);
/** What the tile's number means for each visual that takes one (outline level, weeks). */
export const VISUAL_OPT: Record<string, [string, number[], number]> = { variance: ["Outline level", [1, 2, 3], 1], heat: ["Outline level", [1, 2, 3], 1], lookstrip: ["Weeks", [2, 3, 4, 6], 4] };

type VP = { kind: string; title: string; unit: string; opt?: number; fill?: boolean };
const fx = (v: number | null | undefined, d = 2) => (v === null || v === undefined || !isFinite(v) ? "—" : v.toFixed(d));
const sign = (v: number, d = 1) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v).toFixed(d)}`;
const Empty = (p: { children: JSX.Element }) => <p class="empty vempty">{p.children}</p>;

/** One visual: a chart, or a card in a panel (in a report) or bare (in a dashboard tile). */
export const Visual = (p: VP): JSX.Element => {
  const body = () => (
    <Switch>
      <Match when={p.kind === "perf"}><PerfChart {...p} /></Match>
      <Match when={p.kind === "crittrend"}><CritChart {...p} /></Match>
      <Match when={p.kind === "mstrend"}><MsTrend {...p} /></Match>
      <Match when={p.kind === "variance"}><VarianceChart {...p} /></Match>
      <Match when={p.kind === "capacity"}><CapacityChart {...p} /></Match>
      <Match when={p.kind === "lookstrip"}><LookStrip {...p} /></Match>
      <Match when={p.kind === "heat"}><HeatGrid {...p} /></Match>
      <Match when={p.kind === "procstatus"}><ProcCard /></Match>
      <Match when={p.kind === "riskmatrix"}><RiskCard /></Match>
      <Match when={p.kind === "quality"}><QualityCard /></Match>
      <Match when={p.kind === "docstatus"}><DocCard /></Match>
      <Match when={p.kind === "changes"}><ChangesCard /></Match>
    </Switch>
  );
  return p.fill || CHARTS.includes(p.kind) ? <div class="visual" classList={{ vfill: p.fill }}>{body()}</div> : <div class="panel visual"><h2>{p.title}</h2>{body()}</div>;
};
const box = (p: VP) => (p.fill ? { size: "fill" as const, bare: true } : {});

// ---------- charts ----------
const usePerf = () => createResource(() => tick(), () => call<PerfTrend>("perf_trend"))[0];
const dayLabel = (x: PerfPoint) => (x.now ? `${fmtDay(x.day)} (${tx("now")})` : fmtDay(x.day));

const PerfChart = (p: VP) => {
  const t = usePerf();
  const pts = () => (t()?.points ?? []).filter(x => [x.spi, x.cpi, x.spi_t].some(v => v !== null));
  return (
    <Show when={pts().length} fallback={<Empty>No performance figures yet. Set a baseline (Progress › Set Baseline) and a status date, then close each period (Progress › Close Period) to follow SPI and CPI.</Empty>}>
      <ChartBox title={p.title} type="line" fmt="num" y="Index" {...box(p)} labels={pts().map(dayLabel)} band={[0.95, 1.05]}
        datasets={[line("SPI", pts().map(x => x.spi), COL.blue), line("CPI", pts().map(x => x.cpi), COL.green), line("SPI(t)", pts().map(x => x.spi_t), COL.orange, [5, 3]), line("On plan (1.0)", pts().map(() => 1), COL.grey, [2, 3])]} />
    </Show>
  );
};

const CritChart = (p: VP) => {
  const t = usePerf();
  const pts = () => (t()?.points ?? []).filter(x => x.crit !== null);
  return (
    <Show when={pts().length} fallback={<Empty>Close a period at each update (Progress › Close Period) to follow the critical path. Periods closed before this version did not record float.</Empty>}>
      <ChartBox title={p.title} type="bar" fmt="num" y="Unfinished tasks" y2={tx("Float (days)")} {...box(p)} labels={pts().map(dayLabel)}
        datasets={[bar("Critical", pts().map(x => x.crit), COL.red), bar(`${tx("Near-critical")} (≤ ${t()?.near_days ?? 10} d)`, pts().map(x => x.near), COL.gold),
          { ...line("Driving path float", pts().map(x => x.float), COL.blue), yAxisID: "y2" }]} />
    </Show>
  );
};

const MsTrend = (p: VP) => {
  const [tr] = createResource(() => tick(), () => call<Trend[]>("milestone_trend"));
  // The first six milestones (in plan order), as the Milestone Trend dialog draws them first.
  const list = () => (tr() ?? []).slice(0, 6);
  const days = createMemo(() => [...new Set(list().flatMap(t => t.points.map(q => q[0])))].sort((a, b) => a - b));
  const pal = Object.values(COL);
  return (
    <Show when={list().length} fallback={<Empty>This plan has no milestones. A milestone is a task of zero duration; close a period at each update to see how their dates move.</Empty>}>
      <ChartBox title={p.title} type="line" fmt="date" y="Forecast finish" {...box(p)} labels={days().map(d => fmtDay(d))}
        datasets={list().map((t, k) => line(t.name, days().map(d => t.points.find(q => q[0] === d)?.[1] ?? null), pal[k % pal.length]))} />
    </Show>
  );
};

const VarianceChart = (p: VP) => {
  const lv = () => p.opt ?? 1;
  const [v] = createResource(() => [tick(), lv()], () => call<VarRow[]>("wbs_variance", { level: lv() }));
  const rows = () => v() ?? [];
  return (
    <Show when={rows().length} fallback={<Empty>{`${tx("No summary tasks at outline level")} ${lv()}. ${tx("Group the tasks under summary tasks (phases) to compare each one's progress with its plan.")}`}</Empty>}>
      <ChartBox title={p.title} type="bar" horizontal fmt="pct" y={tx("Actual − planned (behind < 0 < ahead)")} {...box(p)}
        labels={rows().map(r => (r.days !== null && Math.abs(r.days) >= 0.05 ? `${r.name} (${sign(r.days)} d)` : r.name))}
        datasets={[{ ...bar(tx("Actual − planned"), rows().map(r => r.var), COL.green), colors: rows().map(r => (r.var < -0.05 ? COL.red : COL.green)) }]} />
    </Show>
  );
};

const CapacityChart = (p: VP) => {
  const [u] = createResource(() => [tick(), p.unit], () => call<Usage>("usage", { by: "resource", what: "work", unit: p.unit }));
  const pal = Object.values(COL).filter(c => c !== COL.red);
  const sets = () => {
    const x = u(); if (!x) return [];
    const top = x.rows.filter(r => r.of === null && r.total > 0).sort((a, b) => b.total - a.total), keep = top.slice(0, 6), rest = top.slice(6);
    const ds = keep.map((r, i) => bar(r.name, r.vals, pal[i % pal.length], "h"));
    if (rest.length) ds.push(bar("Others", x.buckets.map((_, j) => rest.reduce((s, r) => s + (r.vals[j] ?? 0), 0)), COL.grey, "h"));
    if (x.capacity?.some(v => v > 0)) ds.push(line("Capacity", x.capacity, COL.red, [6, 3]));
    return ds;
  };
  return <Show when={u()}>{x => <ChartBox title={p.title} type="bar" fmt="hours" stacked {...box(p)} days={x().buckets} labels={x().buckets.map(d => label(d, p.unit))} datasets={sets()} />}</Show>;
};

// ---------- look-ahead strip and heat grid ----------
const LookStrip = (p: VP) => {
  const wk = () => p.opt ?? 4;
  const [la] = createResource(() => [tick(), wk()], () => call<Lookahead>("lookahead", { weeks: wk() }));
  const MAX = 14;
  const span = () => { const x = la(); return x ? Math.max(1, x.to - x.from) : 1; };
  const at = (t: number) => Math.max(0, Math.min(100, ((t / 1440 - la()!.from) / span()) * 100));
  const weeks = () => { const x = la(); return x ? Array.from({ length: Math.ceil(span() / 7) }, (_, k) => x.from + k * 7) : []; };
  return (
    <Show when={la()?.rows.length} fallback={<Empty>{`${tx("Nothing to do in the next")} ${wk()} ${tx("weeks from the status date.")}`}</Empty>}>
      {(() => { const x = la()!; return (
        <div class="vstrip">
          <div class="vhead"><span /><div class="vtrack"><For each={weeks()}>{d => <span class="vtick" style={{ left: `${((d - x.from) / span()) * 100}%` }}>{fmtDay(d)}</span>}</For></div></div>
          <For each={x.rows.slice(0, MAX)}>{r => (
            <div class="vrow" title={`${r.code ? r.code + " " : ""}${r.name}: ${fmtDay(Math.floor(r.es / 1440))} – ${fmtDay(Math.floor((r.ef - 1) / 1440))} · ${r.pct}%${r.crit ? ` · ${tx("critical")}` : ""}`}>
              <span class="vname" classList={{ crit: r.crit }}>{r.name}</span>
              <div class="vtrack" style={{ "background-size": `${(7 / span()) * 100}% 100%` }}>{r.ef === r.es
                ? <i class="vms" style={{ left: `${at(r.es)}%`, background: r.crit ? COL.red : COL.blue }} />
                : <i class="vbar" style={{ left: `${at(r.es)}%`, width: `${Math.max(0.8, at(r.ef) - at(r.es))}%`, background: r.crit ? COL.red : COL.blue }}><b style={{ width: `${r.pct}%` }} /></i>}</div>
            </div>
          )}</For>
          <Show when={x.rows.length > MAX}><p class="muted vmore">{`+${x.rows.length - MAX} ${tx("more in the Look-ahead view")}`}</p></Show>
          <p class="muted vkey"><i style={{ background: COL.blue }} />{tx("Task")} <i style={{ background: COL.red }} />{tx("Critical")}</p>
        </div>
      ); })()}
    </Show>
  );
};

/** A cell's colour by actual − planned: behind (red), a little behind (amber), on plan or ahead (green). */
const heatCol = (a: number, pl: number) => { const v = a - pl; return `${v < -5 ? COL.red : v < -0.5 ? COL.gold : COL.green}${Math.abs(v) < 0.5 ? "22" : Math.abs(v) < 5 ? "44" : "66"}`; };
const HeatGrid = (p: VP) => {
  const lv = () => p.opt ?? 1;
  const [h] = createResource(() => [tick(), p.unit, lv()], () => call<Heat>("progress_heat", { unit: p.unit, level: lv(), n: p.unit === "month" ? 6 : 8 }));
  return (
    <Show when={h()?.days.length && h()!.rows.length} fallback={<Empty>Nothing to show yet: add tasks with durations, and progress at a status date.</Empty>}>
      <div class="vheat"><table class="tbl">
        <thead><tr><th /><For each={h()!.days}>{d => <th class="r">{label(d, p.unit)}</th>}</For></tr></thead>
        <tbody><For each={h()!.rows}>{(r, i) => <tr classList={{ tot: i() === 0 }}><td>{r.name}</td><For each={r.actual}>{(a, j) => (
          <td class="r" style={{ background: heatCol(a, r.planned[j()]) }} title={`${tx("Planned")} ${r.planned[j()].toFixed(1)}% · ${tx("Actual")} ${a.toFixed(1)}%`}>{a.toFixed(0)}<small>/{r.planned[j()].toFixed(0)}</small></td>
        )}</For></tr>}</For></tbody>
      </table><p class="muted vkey">Actual / planned % at each period end. Green: on plan or ahead; amber: up to 5 points behind; red: more.</p></div>
    </Show>
  );
};

// ---------- status cards ----------
const Stat = (p: { v: string | number; l: string; sub?: string; bad?: boolean }) => <div class="vstat" classList={{ bad: p.bad }}><b>{p.v}</b><span>{tx(p.l)}</span><Show when={p.sub}><small>{p.sub}</small></Show></div>;
/** This plan's entry of a register (the shell lists the plan and its subplans). */
const mine = <T,>(list: { tab: number; on: boolean; out: T }[] | null | undefined) => list?.find(x => x.tab === out()?.tab) ?? list?.[0];

const STAGES = ["not_started", "rfq", "po", "mfg", "irn", "delivered"];
const ProcCard = () => {
  const [d] = createResource(() => tick(), () => call<{ tab: number; on: boolean; out: ProcOut }[]>("procurement"));
  const items = () => (mine(d())?.out.items ?? []).filter(x => x.skey !== "off");
  const stages = () => STAGES.map(k => [items().find(x => x.skey === k)?.status ?? k, items().filter(x => x.skey === k).length] as [string, number]).filter(x => x[1] > 0);
  return (
    <Show when={mine(d())?.on} fallback={<Empty>Switch the Procurement module on (Project › Modules) and add the orders to show their status.</Empty>}>
      <Show when={items().length} fallback={<Empty>No orders yet: add them in the Procurement Register.</Empty>}>
        <div class="vstats"><Stat v={items().length} l="orders" /><Stat v={items().filter(x => x.rag === "red").length} l="late for the plan" bad={items().some(x => x.rag === "red")} />
          <Stat v={items().filter(x => x.days_late > 0).length} l="milestones overdue" bad={items().some(x => x.days_late > 0)} /><Stat v={`${fx(mine(d())!.out.earned, 1)}%`} l="earned" sub={`/ ${fx(mine(d())!.out.planned, 1)}%`} /></div>
        <div class="vbars"><For each={stages()}>{([s, n]) => <div class="vbr"><span>{s}</span><i style={{ width: `${(n / items().length) * 100}%`, background: COL.blue }} /><b>{n}</b></div>}</For></div>
      </Show>
    </Show>
  );
};

const RiskCard = () => {
  const open = () => (P().risks ?? []).filter(r => r.status !== "Closed");
  return (
    <Show when={open().length} fallback={<Empty>No open risks. Record threats and opportunities in the Risks view and score them.</Empty>}>
      <div class="vrisk"><RiskMatrix /><div class="vstats col"><Stat v={open().length} l="open risks" /><Stat v={open().filter(r => r.prob * r.impact >= 15).length} l="high (score 15 or more)" bad={open().some(r => r.prob * r.impact >= 15)} />
        <p class="muted">Rows: probability (5 at the top). Columns: impact.</p></div></div>
    </Show>
  );
};

const QualityCard = () => {
  const [c] = createResource(() => tick(), () => call<CheckOut>("checks"));
  const failed = () => (c()?.checks ?? []).filter(x => !x.pass).sort((a, b) => b.count - a.count).slice(0, 5);
  return (
    <Show when={c() && (out()?.summary.tasks ?? 0) > 0} fallback={<Empty>Add tasks to check the schedule's quality.</Empty>}>
      <div class="vqual">
        <div class="vscore"><b>{c()!.score.grade ? fx(c()!.score.score, 0) : "—"}</b><span>{tx(c()!.score.grade || c()!.score.assessed)}</span><Show when={c()!.score.assessed === "Partly assessed"}><span class="muted">{tx("Partly assessed")}</span></Show></div>
        <Show when={failed().length} fallback={<p class="muted">Every check passes.</p>}>
          <table class="tbl"><tbody><For each={failed()}>{x => <tr><td>{x.name}</td><td class="r bad">{x.count}</td><td class="r muted">{x.limit}</td></tr>}</For></tbody></table>
        </Show>
      </div>
    </Show>
  );
};

const DocCard = () => {
  const [d] = createResource(() => tick(), () => call<{ tab: number; on: boolean; out: RegOut }[]>("documents"));
  const docs = () => mine(d())?.out.docs ?? [];
  const by = () => { const m = new Map<string, number>(); for (const x of docs()) m.set(x.status, (m.get(x.status) ?? 0) + 1); return [...m].sort((a, b) => b[1] - a[1]); };
  return (
    <Show when={mine(d())?.on} fallback={<Empty>Switch the Documents module on (Project › Modules) and register the documents to show their status.</Empty>}>
      <Show when={docs().length} fallback={<Empty>No documents yet: add them in the Document Register.</Empty>}>
        <div class="vstats"><Stat v={docs().length} l="documents" /><Stat v={docs().filter(x => x.late1 > 0).length} l="first issue overdue" bad={docs().some(x => x.late1 > 0)} />
          <Stat v={mine(d())!.out.client_late} l="client reviews late" bad={mine(d())!.out.client_late > 0} /><Stat v={`${fx(mine(d())!.out.earned, 1)}%`} l="earned" sub={`/ ${fx(mine(d())!.out.planned, 1)}%`} /></div>
        <div class="vbars"><For each={by()}>{([s, n]) => <div class="vbr"><span>{s}</span><i style={{ width: `${(n / docs().length) * 100}%`, background: COL.blue }} /><b>{n}</b></div>}</For></div>
      </Show>
    </Show>
  );
};

const ChangesCard = () => {
  const [d] = createResource(() => tick(), () => call<Delta>("period_delta"));
  return (
    <Show when={d()?.since !== null && d()?.since !== undefined} fallback={<Empty>Close a period (Progress › Close Period) at each update to see what changed since.</Empty>}>
      {(() => { const x = () => d()!; return <div class="vchg">
        <p class="muted">{`${tx("Since")} ${x().label || fmtDay(x().since!)} (${fmtDay(x().since!)})`}</p>
        <div class="vstats">
          <Stat v={`${sign(x().finish_moved)} d`} l="finish moved" sub={`${fmtDay(x().finish_was)} → ${fmtDay(x().finish_now)}`} bad={x().finish_moved > 0.05} />
          <Stat v={`${sign(x().pct_now - x().pct_was)} pts`} l="progress" sub={`${x().pct_was.toFixed(1)}% → ${x().pct_now.toFixed(1)}%`} />
          <Stat v={x().finished} l="tasks finished" /><Stat v={x().started} l="tasks started" />
          <Stat v={x().new_late.length} l="newly late" bad={x().new_late.length > 0} /><Stat v={x().new_critical} l="newly critical" bad={x().new_critical > 0} />
        </div>
        <Show when={x().slipped.length}><table class="tbl"><thead><tr><th>Finish moved most</th><th class="r">Days</th></tr></thead>
          <tbody><For each={x().slipped}>{m => <tr><td>{m.name}</td><td class="r bad">{sign(m.days)}</td></tr>}</For></tbody></table></Show>
      </div>; })()}
    </Show>
  );
};
