// Dashboards and reports in this order: KPIs → charts → tables → notes. Period reports compare
// this week or month with the previous one; S-curves for the project, phases, cost and hours.
import { RecordSection } from "./changes";
import { RevisionLog, warnText } from "./revision";
import { Attention } from "./regkit";
import { t, tx } from "./i18n";
import { CustomDashboard, DashTabs, dashK, dashboards } from "./dashboards";
import { For, Show, createSignal, createResource, createMemo, createEffect, on, JSX } from "solid-js";
import { createStore } from "solid-js/store";
import { Curve, Filter, Grid, Rule, fmtDay, fmtDate, money, dateDay, iso, SCurve, PeriodReport, PeriodNote, PRow, Usage, EarnedSchedule, fmtAt, Warn } from "./api";
import { call, out, P, tick, toast, act, openMenu, openDialog, closeDialog, setView, setFilter } from "./store";
import { Visual } from "./visuals";
import { setSheetK } from "./sheetlayout";
import { C, selectUid } from "./cmds";
import { Seg, Dialog, Row, Check, Pick, Text } from "./ui";
import { ChartBox, COL, line, bar, Spark } from "./charts";
import { Help } from "./help";

export const q = (cols: string[], rules: Rule[] = [], extra: object = {}) => ({
  cols, filter: { name: "", rules, summaries: false, highlight: false }, group: [], sort: [], flat: false, collapsed: [], level: 0, hide_summaries: false, project_summary: false, baseline: 0, ...extra,
});
export const r = (field: string, test: string, value = "", value2 = "", or = false): Rule => ({ field, test, value, value2, or });
export const useRows = (key: () => any, query: () => object) => createResource(() => [tick(), JSON.stringify(key())], () => call<Grid>("query", { q: query() }));
export const cum = (v: number[]) => { let s = 0; return v.map(x => (s += x)); };
/** Decimals for progress figures: the plan's percent decimals (Gantt Format › Columns), at least one. */
const pdp = () => Math.max(1, Math.min(2, P().pct_decimals ?? 0));
/** A number to `dp` places, never "-0.0". */
export const fix = (v: number, dp: number) => { const t = v.toFixed(dp); return /^-0(\.0+)?$/.test(t) ? t.slice(1) : t; };
export const pct = (v: number) => `${fix(v, pdp())}%`;
/** The bucket (first days in `b`) that holds `day`, for the status marker; null before the first. */
export const bucketAt = (b: number[], day: number) => { const k = b.findIndex(x => x > day); return k < 0 ? b.length - 1 : k > 0 ? k - 1 : null; };
/** Cumulative values up to the period that holds the status day (actual cost, earned value): none
 *  after it, so the line stops at the status date instead of running flat to the end. */
export const cumTo = (v: number[], b: number[], day: number) => { const k = bucketAt(b, day) ?? -1; return cum(v).map((x, j) => (j <= k ? x : null)); };
/** The status marker on a chart of periods: at the status day itself within its period, named by that day
 *  (as on the S-curve), not at the period's first day. */
export const statusMark = (b: number[], day: number): { marker: number | null; markerText?: string } => {
  const k = bucketAt(b, day);
  if (k === null) return { marker: null };
  const len = (b[k + 1] ?? b[k] + (k > 0 ? b[k] - b[k - 1] : 7)) - b[k];
  return { marker: Math.max(0, k - 0.5 + Math.min(1, (day + 1 - b[k]) / Math.max(1, len))), markerText: `${tx("Data date")} ${fmtDate(day)}` };
};
export const label = (d: number, unit: string) => (unit === "month" ? fmtDay(d, "month") : fmtDay(d));
const WEIGHTS: [string, string][] = [["duration", "Duration"], ["cost", "Cost"], ["work", "Hours"], ["physical", "Physical %"]];

/** Report page header with logo and company, as printed. */
export const Brand = (p: { title: string; sub?: string }) => (
  <div class="brand">
    <Show when={P().logo}><img src={P().logo} alt="" /></Show>
    {/* In print, the plan's name and the printed date are left out here when the page header or footer carries them. */}
    <div><h1>{p.title}</h1><div class="muted"><For each={[P().name, P().company, P().client, p.sub].filter(Boolean)}>{(x, i) => <span classList={{ bproj: i() === 0 && x === P().name }}><Show when={i()}><i class="bsep"> · </i></Show>{x}</span>}</For></div></div>
    <span class="grow" /><div class="muted r">Status date {out()!.summary.status || `not set (progress at ${out()!.summary.measured_at})`}<div class="printonly bprinted">Printed {fmtDay(dateDay(new Date()), "long")}</div></div>
  </div>
);
/** A key figure: its value, label and change since the last period; optionally a status chip (On track,
 *  Watch, Behind) and a sparkline (`spark`: the values of the last periods). */
export const Kpi = (p: { v: JSX.Element; l: string; d?: number; unit?: string; bad?: boolean; good?: boolean; status?: "ok" | "watch" | "behind"; spark?: (number | null)[] }) => (
  <div class="kpi" classList={{ bad: p.bad, good: p.good }}>
    <div class="v">{typeof p.v === "string" ? tx(p.v) : p.v}</div><div class="l">{tx(p.l)}</div>
    <Show when={p.status}>{st => <span class={`chip st ${st()}`}>{tx(st() === "ok" ? "On track" : st() === "watch" ? "Watch" : "Behind")}</span>}</Show>
    <Show when={p.spark && p.spark.length > 1}><div class="spark"><Spark v={p.spark!} /></div></Show>
    <Show when={p.d !== undefined && !isNaN(p.d!)}><div class="d" classList={{ up: p.d! > 0.005, down: p.d! < -0.005 }}>{p.d! > 0 ? "▲" : p.d! < 0 ? "▼" : "■"} {fix(Math.abs(p.d!), p.unit === "%" ? pdp() : 1)}{p.unit ?? ""} vs last period</div></Show>
  </div>
);
export const Table = (p: { g?: Grid; empty: string }) => (
  <Show when={p.g?.rows.length} fallback={<p class="empty">{p.empty}</p>}>
    <table class="tbl"><thead><tr><For each={p.g!.cols}>{c => <th classList={{ r: ["Cost", "Num", "Pct", "Work", "Dur"].includes(c.kind) }}>{c.name}</th>}</For></tr></thead>
      <tbody><For each={p.g!.rows.slice(0, 300)}>{row => <tr classList={{ sumr: row.kind !== "task", link: row.uid > 0 }} onClick={() => row.uid > 0 && selectUid(row.uid)}><For each={row.cells}>{(c, k) => <td classList={{ r: ["Cost", "Num", "Pct", "Work", "Dur"].includes(p.g!.cols[k()].kind), late: row.late && k() === 0 }}>{c}</td>}</For></tr>}</For></tbody></table>
  </Show>
);
export const Rows = (p: { rows: PRow[]; empty: string; note?: string }) => (
  <Show when={p.rows.length} fallback={<p class="empty">{p.empty}</p>}>
    <table class="tbl"><thead><tr><th>Activity ID</th><th>Task</th><th>Start</th><th>Finish</th><th class="r">Complete</th><Show when={p.note}><th>{p.note}</th></Show></tr></thead>
      <tbody><For each={p.rows.slice(0, 300)}>{x => <tr><td>{x.code}</td><td>{x.name}</td><td>{x.start}</td><td>{x.finish}</td><td class="r">{x.pct}%</td><Show when={p.note}><td>{x.note}</td></Show></tr>}</For></tbody></table>
  </Show>
);
/** Earned schedule: when the plan expected the progress made so far, and the finish that implies. */
export const EsKpis = () => {
  const [es] = createResource(() => tick(), () => call<EarnedSchedule | null>("earned_schedule"));
  const d1 = (v: number) => (Math.round(v * 10) / 10).toLocaleString();
  return (
    <Show when={es()}>{e => <>
      <Kpi v={e().spi_t.toFixed(2)} l="SPI(t): schedule performance in time" bad={e().spi_t < 0.95} good={e().spi_t >= 1} />
      <Kpi v={`${e().sv_t > 0 ? "+" : ""}${d1(e().sv_t)} d`} l={`Earned schedule ${d1(e().es)} of ${d1(e().at)} days`} bad={e().sv_t < -0.5} good={e().sv_t >= 0} />
      <Kpi v={fmtAt(e().forecast_finish, true)} l={`Finish at this pace (plan ${fmtAt(e().planned_finish, true)})`} bad={e().forecast_finish > e().planned_finish} />
    </>}</Show>
  );
};

export const Tools = (p: { title: string; help?: string; children?: JSX.Element }) => (
  <div class="ptools noprint">{p.help && <Help k={p.help} />}{p.children}<span class="grow" /><button class="btn" onClick={() => C.print()}>Print / PDF</button><button class="btn" onClick={() => saveHtml(p.title)}>Save as HTML</button></div>
);

/** S-curve chart from engine data: planned, actual and forecast cumulative %. */
/** The curve without its status-date point (for per-period figures). */
/** The periods only, with the period under way when the status date falls inside it: its actual is the
 *  progress up to the status date (it has no period-end actual yet). `cur` is that period's index. */
export const periodsToDate = (c: SCurve): SCurve & { cur: number } => {
  const k = c.status_at, pc = periodsOnly(c);
  if (k === null || k === undefined) return { ...pc, cur: -1 };
  const j = pc.days.findIndex(d => d > c.days[k]);
  if (j < 1 || pc.actual[j] !== null || pc.actual[j - 1] === null) return { ...pc, cur: -1 };
  const actual = pc.actual.slice(); actual[j] = c.actual[k];
  return { ...pc, actual, cur: j };
};
export const periodsOnly = (c: SCurve): SCurve => { const k = c.status_at; if (k === null || k === undefined) return c; const cut = <T,>(v: T[]) => v.filter((_, i) => i !== k); return { ...c, days: cut(c.days), planned: cut(c.planned), actual: cut(c.actual), forecast: cut(c.forecast), status_at: null }; };
/** How the plan's S-curves look (Format in the chart's corner), kept with the plan. "report": the
 *  progress of each period as bars on the left axis and the cumulative curves on the right, the data
 *  date and progress under a centred title, the legend below; "lines": the cumulative curves only. */
export type ScOpts = { style: "report" | "lines"; title: string; sub: boolean; pbars: boolean; abars: boolean; fc: "auto" | "on" | "off"; smooth: boolean; marker: boolean; legend: "bottom" | "top"; rotate: boolean; cp: string; ca: string; cf: string; bp: string; ba: string };
export const SC_DEF: ScOpts = { style: "report", title: "", sub: true, pbars: true, abars: true, fc: "auto", smooth: true, marker: true, legend: "top", rotate: false, cp: "#0B5CAD", ca: "#2E9D57", cf: "#D9701A", bp: "#A9C7EA", ba: "#A3D6B5" };
export const scOpts = (): ScOpts => ({ ...SC_DEF, ...((out()?.project.ui?.scurve ?? {}) as Partial<ScOpts>) });
export const scurveOptions = (more?: () => void) => openDialog(() => {
  const [o, setO] = createStore<ScOpts>({ ...scOpts() });
  const cols: [keyof ScOpts, string][] = [["cp", "Planned (cumulative)"], ["ca", "Actual (cumulative)"], ["cf", "Forecast"], ["bp", "Planned per period"], ["ba", "Actual per period"]];
  return (
    <Dialog title="S-curve Format" help="scurves" ok={() => act({ Ui: { key: "scurve", value: { ...o } } })}
      extra={<><button class="btn" onClick={() => setO({ ...SC_DEF })}>Reset</button><Show when={more}><button class="btn" title="Axes, labels, gridlines and legend of this chart" onClick={() => { closeDialog(); more!(); }}>Axes and Labels…</button></Show></>}>
      <div class="form">
        <Row label="Style"><Seg options={[["report", "Bars and curves"], ["lines", "Curves only"]]} value={o.style} set={v => setO("style", v as ScOpts["style"])} /></Row>
        <Row label="Title"><Text value={o.title} placeholder="As each chart is named (Project S-curve)" set={v => setO("title", v)} /></Row>
        <Row label=""><Check label="Data date, planned and actual % under the title" value={o.sub} set={v => setO("sub", v)} /></Row>
        <Row label="Bars per period"><span class="inline"><Check label="Planned" value={o.pbars} disabled={o.style !== "report"} set={v => setO("pbars", v)} /><Check label="Actual" value={o.abars} disabled={o.style !== "report"} set={v => setO("abars", v)} /></span></Row>
        <Row label="Forecast curve"><Pick value={o.fc} set={v => setO("fc", v as ScOpts["fc"])} options={[["auto", "When it differs from the plan"], ["on", "Always"], ["off", "Never"]]} /></Row>
        <Row label="Legend"><Seg options={[["bottom", "Below"], ["top", "Above"]]} value={o.legend} set={v => setO("legend", v as ScOpts["legend"])} /></Row>
        <Row label=""><span class="inline"><Check label="Smooth curves" value={o.smooth} set={v => setO("smooth", v)} /><Check label="Status date line" value={o.marker} set={v => setO("marker", v)} /><Check label="Slanted dates" value={o.rotate} set={v => setO("rotate", v)} /></span></Row>
        <For each={cols}>{([k, l]) => <Row label={l}><input type="color" value={o[k] as string} onInput={e => setO(k, e.currentTarget.value as never)} /></Row>}</For>
      </div>
      <p class="muted">For every S-curve in this plan (reports, dashboards, print and Copy), saved with the plan.</p>
    </Dialog>
  );
});
/** An S-curve from the engine's data (planned, actual and forecast cumulative %), drawn as `scOpts` says. */
/** The S-curve as a workbook with a spreadsheet chart, or its table as a sheet of the plan. */
const scBook = async (c: SCurve, scope: number | null, title: string) => {
  const path = await call<string | null>("export_scurve", { how: c.weight, scope, style: { ...scOpts(), title } });
  if (path) toast(`Saved ${path}: a Weekly and a Monthly sheet, each with its data and a chart to edit in your spreadsheet program.`, true);
};
const scSheet = async (c: SCurve, unit: string, scope: number | null, title: string) => {
  const u = unit === "month" ? "month" : "week";
  const s = await call<{ name: string; cells: Record<string, string>; fmt: Record<string, string> } | null>("scurve_sheet", { unit: u, how: c.weight, scope, style: { ...scOpts(), title } });
  if (!s) return;
  const k = P().sheets.findIndex(x => x.name.toLowerCase() === s.name.toLowerCase());
  let ok: boolean;
  if (k < 0) ok = await act({ Sheet: { k: null, sheet: s } });
  else {
    // The sheet is already there: its values are refreshed (cells the curve no longer reaches are cleared).
    const groups = new Map<string, [string, string][]>(), put = (f: string, a: string, v: string) => groups.set(f, [...(groups.get(f) ?? []), [a, v]]);
    for (const a of Object.keys(P().sheets[k].cells ?? {})) if (!(a in s.cells)) put("", a, "");
    for (const [a, v] of Object.entries(s.cells)) put(s.fmt[a] ?? "", a, v);
    ok = await act({ Batch: [...groups].map(([f, cells]) => ({ SheetCells: { k, cells, fmt: f || null } })) });
  }
  if (!ok) return;
  setSheetK(k < 0 ? P().sheets.length - 1 : k); setView("sheets");
  toast(`The S-curve's ${u === "month" ? "monthly" : "weekly"} figures are on the sheet “${s.name}”: the period columns are formulas over the cumulative ones. Do it again to refresh them.`, true);
};
export const SCurveChart = (p: { c: SCurve; unit: string; title?: string; size?: "tall" | "short" | "fill"; money?: boolean; bare?: boolean; scope?: number }) => {
  const o = scOpts;
  // (palette colours, the earlier defaults included, are drawn a step lighter on the dark theme: palette.ts)
  const cp = () => o().cp;
  const k = createMemo(() => p.c.status_at ?? p.c.days.findIndex(d => d >= p.c.status_day));
  const conv = (v: (number | null)[]) => (p.money ? v.map(x => (x === null ? null : (x / 100) * p.c.total)) : v);
  const f = (v: number | null | undefined) => (v === null || v === undefined ? "–" : p.money ? money(v, { ...P().currency, decimals: 0 }) : `${v.toFixed(1)}%`);
  const own = () => p.title ?? `S-curve: ${p.c.name}`;
  const title = () => (o().title && !p.money && p.c.name === P().name ? o().title : own());
  const sub = () => {
    if (!o().sub) return undefined;
    const i = k() >= 0 ? k() : p.c.days.length - 1, day = k() >= 0 ? p.c.days[i] : p.c.status_day;
    const cv = (v: (number | null)[]) => conv(v)[i];
    return `${tx("Data date")}: ${fmtDate(day)}   |   Planned ${f(cv(p.c.planned))}   |   Actual ${f(cv(p.c.actual))}`;
  };
  // The forecast is drawn from the status date on, and (auto) only when it leaves the plan's curve.
  const showFc = () => o().fc === "on" || (o().fc === "auto" && k() >= 0 && p.c.forecast.some((v, i) => i >= k() && Math.abs(v - p.c.planned[i]) > 0.05));
  const fcData = () => conv(p.c.forecast.map((v, i) => (i >= k() && k() >= 0 ? v : null)));
  const tension = () => (o().smooth ? undefined : 0);
  /** The S-curve's own commands (in the chart's ⋯ menu): a workbook with a chart, or the figures on a sheet. */
  const acts = () => [{ label: "Save as Workbook…", run: () => scBook(p.c, p.scope ?? null, title()) }, { label: "Put the Figures on a Sheet", run: () => scSheet(p.c, p.unit, p.scope ?? null, title()) }];
  const lines = () => (
    <ChartBox title={title()} subtitle={sub()} type="line" size={p.size} days={p.c.days} labels={p.c.days.map((d, i) => (i === p.c.status_at ? fmtDay(d) : label(d, p.unit)))} fmt={p.money ? "money" : "pct"} max={p.money ? undefined : 100}
      y={p.money ? `Cumulative (${P().currency.code})` : "Cumulative progress"} marker={o().marker && k() >= 0 ? k() : null} bare={p.bare} legend={o().legend} tension={tension()} format={scurveOptions} actions={acts()}
      datasets={[line("Planned", conv(p.c.planned), cp()), line("Actual", conv(p.c.actual), o().ca, undefined, true), ...(showFc() ? [line("Forecast", fcData(), o().cf, [6, 4])] : [])]} />
  );
  const report = () => {
    const c = p.c, pc = periodsToDate(c), pd = pc.days;
    // the period under way is labelled with the status date its actual runs to
    const to = (i: number) => (i + 1 === pc.cur && c.status_at !== null && c.status_at !== undefined ? ` (${tx("to")} ${fmtDay(c.days[c.status_at])})` : "");
    const mids = pd.slice(1).map((d, i) => (pd[i] + d) / 2), labs = pd.slice(1).map((d, i) => label(d, p.unit) + to(i));
    const per = (v: (number | null)[]) => { const w = conv(v); return mids.map((x, i) => ({ x, y: w[i + 1] === null || w[i] === null ? null : (w[i + 1] as number) - (w[i] as number), t: labs[i] })); };
    const pts = (v: (number | null)[]) => { const w = conv(v); return c.days.map((x, i) => ({ x, y: w[i] })); };
    const bars = o().pbars || o().abars, ax = bars ? "y2" : "y";
    const L = (name: string, v: (number | null)[], col: string, dash?: number[]) => ({ ...line(name, [], col, dash), data: pts(v), yAxisID: ax, order: 0, borderWidth: 2 }) as never;
    const B = (name: string, v: (number | null)[], col: string) => ({ ...bar(name, [], col), data: per(v), yAxisID: "y", order: 1 }) as never;
    const per1 = p.unit === "month" ? "Month" : p.unit === "week" ? "Week" : "Period";
    const cum = p.money ? `Cumulative (${P().currency.code})` : "Cumulative %";
    const ds = [...(o().pbars ? [B(`Planned ${per1.toLowerCase()} ${p.money ? "" : "%"}`.trim(), pc.planned, o().bp)] : []), ...(o().abars ? [B(`Actual ${per1.toLowerCase()} ${p.money ? "" : "%"}`.trim(), pc.actual, o().ba)] : []),
      L(`Planned cum.${p.money ? "" : " %"}`, c.planned, cp()), L(`Actual cum.${p.money ? "" : " %"}`, c.actual, o().ca), ...(showFc() ? [L("Forecast", fcData() as number[], o().cf, [6, 4])] : [])];
    const mk = k() >= 0 ? c.days[k()] : null;
    return <ChartBox title={title()} subtitle={sub()} center type="bar" size={p.size} days={c.days} labels={labs} fmt={p.money ? "money" : "pct"} bare={p.bare} legend={o().legend} ends={false} radius={1} tension={tension()}
      y={bars ? `${per1} ${p.money ? `(${P().currency.code})` : "%"}` : cum} max={bars || p.money ? undefined : 100} y2={bars ? cum : undefined} y2max={bars && !p.money ? 100 : undefined}
      time={{ min: c.days[0], max: c.days[c.days.length - 1], ticksAt: mids, tickLabel: i => labs[i] ?? "", rotate: o().rotate }}
      marker={o().marker ? mk : null} markerText={mk !== null ? `${tx("Data date")} ${fmtDate(mk)}` : undefined}
      format={scurveOptions} actions={acts()}
      datasets={ds} />;
  };
  // per-period bars need the periods' own values: periodsOnly drops the status-date point
  return <Show when={o().style === "report"} fallback={lines()}>{report()}</Show>;
};
/** Progress per period (not cumulative): planned vs actual bars. */
export const PeriodBars = (p0: { c: SCurve; unit: string; last?: number; size?: "fill"; bare?: boolean }) => {
  const p = { get c() { return periodsToDate(p0.c); }, get unit() { return p0.unit; }, get last() { return p0.last; }, get size() { return p0.size; }, get bare() { return p0.bare; } };
  const n = () => p.c.days.length;
  const from = () => Math.max(1, n() - (p.last ?? 24));
  const delta = (v: (number | null)[]) => v.slice(from()).map((x, i) => (x === null || v[from() + i - 1] === null ? null : x - (v[from() + i - 1] as number)));
  return <ChartBox title={`Progress per ${p.unit}`} type="bar" fmt="pct" y="Progress in period" size={p.size} bare={p.bare} days={p.c.days.slice(from())} labels={p.c.days.slice(from()).map((d, i) => label(d, p.unit) + (from() + i === p.c.cur && p0.c.status_at != null ? ` (${tx("to")} ${fmtDay(p0.c.days[p0.c.status_at])})` : ""))}
    datasets={[bar("Planned", delta(p.c.planned), scOpts().style === "report" ? scOpts().bp : COL.sky), bar("Actual", delta(p.c.actual), scOpts().style === "report" ? scOpts().ba : COL.green)]} />;
};

// ---------- dashboard ----------
/** The Dashboard page: the built-in project dashboard, or one of the plan's own (tabs on top, with the actions beside them). */
export const Dashboard = () => (
  <section class="page report">
    <div class="dashtop"><DashTabs /><Tools title="Dashboard" help="dashboard"><Show when={!(dashK() >= 0 && dashboards()[dashK()])}><button class="btn" title="Choose the cards on this dashboard" onClick={e => cardsMenu()?.(e)}>Cards ▾</button></Show></Tools></div>
    <Show when={dashK() >= 0 && dashboards()[dashK()]} fallback={<ProjectDashboard />}><CustomDashboard k={dashK()} /></Show>
  </section>
);
const [cardsMenu, setCardsMenu] = createSignal<((e: MouseEvent) => void) | null>(null);
/** The engine's figures for the Project Dashboard (controls::dash_figures). */
type Stat = { key: string; n: number; of: number | null; filter: Filter | null };
type DashFig = { actual: number; planned: number; finish_days: number | null; bac: number | null; eac: number | null; progress_st: string; finish_st: string; spi_st: string; cpi_st: string;
  limits: { idx: [number, number]; pts: [number, number]; days: [number, number] } | null; stats: Stat[]; slipping: { uid: number; code: string; name: string; days: number; crit: boolean }[]; due_days: number; protect?: Warn[] };
/** The cards of the Project Dashboard, in Cards ▾ order: key, name, and whether the plan has data for it. */
const CARD_KEYS = ["progress", "finish", "spi", "cost", "strip", "scurve", "why", "evm", "capacity", "mstrend", "lookahead", "latelist", "critlist", "milestones", "period", "phase"] as const;
/** Choices saved before 0.13.6 (one card per figure): a new card is hidden when every old card it replaces was hidden. */
const OLD_CARDS: Record<string, string[]> = { progress: ["actual", "planned", "variance"], spi: ["spi", "es"], cost: ["cpi", "cost"], strip: ["late", "done", "critical"], capacity: ["manpower"] };
export const cardChoice = (pick: Record<string, boolean>, k: string): boolean | undefined => {
  if (pick[k] !== undefined) return pick[k];
  const old = (OLD_CARDS[k] ?? []).map(o => pick[o]).filter(v => v !== undefined);
  return old.length ? old.some(Boolean) : undefined;
};
const sgn = (v: number, d = 1) => `${v > 0.05 ? "+" : v < -0.05 ? "−" : ""}${fix(Math.abs(v), d)}`;
/** A main figure: label and status chip, the value, what it is measured against, and a sparkline of the closed periods. */
const Hero = (p: { k: string; l: string; v: JSX.Element; delta?: JSX.Element; sub?: JSX.Element; st?: string; tip?: string | null; spark?: (number | null)[]; children?: JSX.Element }) => (
  <div class={`kpi hero k-${p.k}`}>
    <div class="hl"><span class="l">{tx(p.l)}</span><Show when={p.st}>{st => <span class={`chip st ${st()}`} title={p.tip ?? undefined}>{tx(st() === "ok" ? "On track" : st() === "watch" ? "Watch" : "Behind")}</span>}</Show></div>
    <div class="hv"><span class="v">{p.v}</span>{p.delta}</div>
    {p.children}
    <Show when={p.sub}><div class="hs">{p.sub}</div></Show>
    <Show when={(p.spark ?? []).filter(x => x !== null && isFinite(x)).length > 1}><div class="spark" title={tx("At each closed period, then now")}><Spark v={p.spark!} /></div></Show>
  </div>
);
/** "On track ≥ 0.95 · Watch ≥ 0.85 · Behind below": the limits of a status chip, for its tooltip. */
const limitsTip = (what: string, ok: string, watch: string, behind: string) => `${tx(what)}: ${tx("On track")} ${ok} · ${tx("Watch")} ${watch} · ${tx("Behind")} ${behind}`;
/** Show tasks in the Gantt chart through a filter (the dashboard's strip and "View all"). */
const showInGantt = (f: Filter) => { setFilter(f); setView("gantt"); };
/** The project dashboard, as one story: where the project is (four main figures and a strip of counts), why
 *  (the S-curve beside variance by phase and the tasks slipping most), and what comes next (charts, the
 *  look-ahead and the lists). A card shows when the plan has data for it, unless chosen otherwise in Cards ▾
 *  (kept with the plan). On paper the first page holds the figures, the S-curve and Why. */
const ProjectDashboard = () => {
  const s = () => out()!.summary;
  const unit = () => (s().f - s().s > 240 ? "month" : "week");
  const [sc] = createResource(() => [tick(), P().periods.weight], () => call<SCurve>("scurve", { unit: unit(), how: P().periods.weight, scope: null }));
  const [rep] = createResource(() => tick(), () => call<PeriodReport>("period_report", { kind: unit(), end: null }));
  const [curve] = createResource(() => tick(), () => call<Curve>("curve", { unit: unit() }));
  const [use] = createResource(() => tick(), () => call<Usage>("usage", { by: "resource", what: "work", unit: unit() }));
  const [fig] = createResource(() => tick(), () => call<DashFig>("dash_figures", { unit: unit() }));
  const [perf] = createResource(() => tick(), () => call<{ points: { spi: number | null; cpi: number | null }[] }>("perf_trend"));
  const [es] = createResource(() => tick(), () => call<EarnedSchedule | null>("earned_schedule"));
  const N = 8;
  const [late] = useRows(() => 2, () => q(["code", "name", "finish", "pct"], [r("late", "equals", "Yes"), r("summary", "equals", "No")]));
  const [crit] = useRows(() => 4, () => q(["code", "name", "finish", "tf"], [r("critical", "equals", "Yes"), r("summary", "equals", "No"), r("pct", "is less than", "100")]));
  const [ms] = useRows(() => 3, () => q(["code", "name", "finish", "b0finish", "vfinish", "pct"], [r("milestone", "equals", "Yes")]));
  const some = (v?: number[]) => !!v?.some(x => x);
  const cost = () => !!curve() && (some(curve()!.planned) || some(curve()!.actual) || some(curve()!.forecast));
  const has: Record<string, () => boolean> = {
    progress: () => true, finish: () => true, spi: () => s().spi !== null, cost: () => s().cpi !== null || cost(), strip: () => true,
    scurve: () => true, why: () => !!fig(), evm: cost, capacity: () => !!use()?.rows.some(x => some(x.vals)), mstrend: () => s().milestones > 0,
    lookahead: () => s().tasks > 0, latelist: () => true, critlist: () => true, milestones: () => false, period: () => false, phase: () => false,
  };
  const NAMES: Record<string, string> = { progress: "Progress", finish: "Finish", spi: "Schedule performance", cost: "Cost", strip: "Counts (complete, late, critical…)", scurve: "Project S-curve", why: "Why: variance by phase and slipping tasks",
    evm: "Cost and earned value", capacity: "Manpower and capacity", mstrend: "Milestone trend", lookahead: "Look-ahead", latelist: "Late tasks list", critlist: "Critical tasks list", milestones: "Milestones list", period: "Progress per period", phase: "Progress by phase" };
  const pick = () => (P().ui?.dashcards ?? {}) as Record<string, boolean>;
  const on = (k: string) => cardChoice(pick(), k) ?? has[k]();
  setCardsMenu(() => (e: MouseEvent) => openMenu(e, [...CARD_KEYS.map(k => ({ label: NAMES[k], on: on(k), run: () => act({ Ui: { key: "dashcards", value: { ...pick(), [k]: !on(k) } } }) })), "-",
    { label: "Show the cards that have data", run: () => act({ Ui: { key: "dashcards", value: {} } }) }]));
  // The data date and how old it is (amber when older than a period).
  const today = dateDay(new Date());
  const dd = () => (s().status_day !== null ? s().status_day! - 1 : null);
  const age = () => (dd() === null ? 0 : Math.max(0, today - dd()!));
  const stale = () => dd() !== null && age() > (unit() === "month" ? 31 : 7);
  const L = () => fig()?.limits;
  const snaps = () => [...P().snapshots].filter(x => x.date).sort((a, b) => (a.date! < b.date! ? -1 : 1));
  const pts = () => perf()?.points ?? [];
  const money0 = (v: number) => money(v, { ...P().currency, decimals: 0 });
  const stat = (k: string) => fig()?.stats.find(x => x.key === k);
  const STRIP: [string, string][] = [["done", "Tasks complete"], ["late", "Late"], ["critical", "Critical"], ["near", "Near-critical"], ["msdue", "Milestones due"], ["risks", "Open risks"]];
  const stripTip: Record<string, string> = { near: "Unfinished tasks that are not critical, with total float of 10 working days or less", msdue: "Unfinished milestones due in the next 30 days from the data date", risks: "Risks not closed (opens the Risks view)", critical: "Unfinished critical tasks", late: "Tasks finishing after their baseline or deadline, or behind their planned progress", done: "Tasks at 100 %" };
  const short = (g: Grid | undefined) => (g ? { ...g, rows: g.rows.slice(0, N) } : g);
  const more = (g: Grid | undefined, f: Filter) => <Show when={(g?.rows.length ?? 0) > 0}><button class="link vall noprint" onClick={() => showInGantt(f)}>{tx("View all")}{(g?.rows.length ?? 0) > N ? ` (${g!.rows.length})` : ""} ›</button></Show>;
  const FL = (name: string, rules: Rule[]): Filter => ({ name, rules, summaries: true, highlight: false });
  return (
    <div class="pdash">
      <header class="brand pdhead">
        <Show when={P().logo}><img src={P().logo} alt="" /></Show>
        <div class="pdtitle"><div class="pdkick">{tx("Project Dashboard")}</div><h1 class="bproj">{P().name}</h1>
          <Show when={[P().company, P().client].filter(Boolean).length}><div class="muted">{[P().company, P().client].filter(Boolean).join(" · ")}</div></Show></div>
        <span class="grow" />
        <span class="chip ddate" classList={{ stale: stale() }} title={dd() === null ? tx("No status date: progress is measured at the latest progress. Set one in Progress › Status Date.") : stale() ? tx("The data date is older than a reporting period: update progress and move the status date.") : tx("The status date progress is measured at")}>
          {dd() === null ? `${tx("No data date")} · ${tx("progress at")} ${s().measured_at}` : `${tx("Data date")} ${fmtDate(dd()!)}`}<Show when={dd() !== null}> · {age() === 0 ? tx("today") : age() === 1 ? tx("1 day old") : `${age()} ${tx("days old")}`}</Show>
        </span>
        <div class="printonly bprinted">{tx("Printed")} {fmtDay(dateDay(new Date()), "long")}</div>
      </header>
      <Show when={s().error}><div class="panel late">{s().error}</div></Show>
      <div class="kpis heroes">
        <Show when={on("progress")}><Hero k="progress" l="Progress" v={pct(fig()?.actual ?? rep()?.actual ?? s().pct)} st={fig()?.progress_st} spark={[...snaps().map(x => x.pct), s().pct]}
          tip={L() && limitsTip("Actual − planned", `≥ −${L()!.pts[0]}`, `≥ −${L()!.pts[1]}`, `< −${L()!.pts[1]} ${tx("points")}`)}
          delta={<Show when={fig()}>{f => <span class="dchip" classList={{ bad: f().actual < f().planned - 0.05, good: f().actual > f().planned + 0.05 }} title={tx("Actual − planned")}>{sgn(f().actual - f().planned, pdp())} {tx("pts")}</span>}</Show>}
          sub={<>{tx("Planned")} {pct(fig()?.planned ?? rep()?.planned ?? 0)}</>}>
          <div class="bullet" title={`${tx("Actual")} ${pct(fig()?.actual ?? 0)} · ${tx("Planned")} ${pct(fig()?.planned ?? 0)}`}><i style={{ width: `${Math.max(0, Math.min(100, fig()?.actual ?? 0))}%` }} /><b style={{ left: `${Math.max(0, Math.min(100, fig()?.planned ?? 0))}%` }} /></div>
        </Hero></Show>
        <Show when={on("finish")}><Hero k="finish" l="Finish" v={s().finish} st={fig()?.finish_st} spark={[...snaps().map(x => x.finish / 1440), s().f]}
          tip={L() && limitsTip("Working days after the baseline finish", `≤ ${L()!.days[0]}`, `≤ ${L()!.days[1]}`, `> ${L()!.days[1]}`)}
          delta={<Show when={fig()?.finish_days != null}><span class="dchip" classList={{ bad: fig()!.finish_days! > 0.05, good: fig()!.finish_days! < -0.05 }} title={tx("Working days against the baseline finish")}>{Math.abs(fig()!.finish_days!) < 0.05 ? tx("on baseline") : `${sgn(fig()!.finish_days!)} d`}</span></Show>}
          sub={s().bl_finish ? <>{tx("Baseline")} {s().bl_finish}</> : <>{tx("No baseline: Progress › Set Baseline")}</>} /></Show>
        <Show when={on("spi")}><Hero k="spi" l="Schedule performance" v={<>{s().spi === null ? "—" : s().spi!.toFixed(2)}<small> SPI{s().spi_progress ? ` (${tx("progress")})` : ""}</small></>} st={fig()?.spi_st} spark={pts().map(x => x.spi)}
          tip={L() && limitsTip("SPI", `≥ ${L()!.idx[0]}`, `≥ ${L()!.idx[1]}`, `< ${L()!.idx[1]}`)}
          sub={<Show when={es()} fallback={s().spi_progress ? <>{tx("No costs: % complete ÷ planned %")}</> : s().spi === null ? <>{tx("Set a baseline and a status date")}</> : undefined}>{e => <>SPI(t) {e().spi_t.toFixed(2)} · {tx("finish at this pace")} {fmtAt(e().forecast_finish, true)}</>}</Show>} /></Show>
        <Show when={on("cost")}><Hero k="cost" l="Cost" v={s().cpi !== null ? <>{s().cpi!.toFixed(2)}<small> CPI</small></> : cost() ? s().cost : "—"} st={fig()?.cpi_st} spark={pts().map(x => x.cpi)}
          tip={L() && limitsTip("CPI", `≥ ${L()!.idx[0]}`, `≥ ${L()!.idx[1]}`, `< ${L()!.idx[1]}`)}
          delta={<Show when={fig()?.eac != null && fig()?.bac != null && Math.abs(fig()!.eac! - fig()!.bac!) > 0.5}><span class="dchip" classList={{ bad: fig()!.eac! > fig()!.bac!, good: fig()!.eac! < fig()!.bac! }} title={tx("Estimate at completion against the budget")}>{fig()!.eac! > fig()!.bac! ? "+" : "−"}{money0(Math.abs(fig()!.eac! - fig()!.bac!))}</span></Show>}
          sub={<Show when={fig()?.bac != null} fallback={cost() ? <>{tx("Forecast cost. Set a baseline to follow CPI and EAC.")}</> : <>{tx("No costs in this plan: add rates in the Resource Sheet or costs on tasks")}</>}>
            {fig()?.eac != null ? <>EAC {money0(fig()!.eac!)} · BAC {money0(fig()!.bac!)}</> : <>BAC {money0(fig()!.bac!)} · {tx("CPI after the first actual costs")}</>}</Show>} /></Show>
      </div>
      <Show when={on("strip") && fig()}>
        <div class="dstrip">
          <For each={STRIP}>{([k, l]) => <Show when={stat(k)}>{x => (
            <button class={`dstat s-${k}`} classList={{ bad: k === "late" && x().n > 0 }} title={`${tx(stripTip[k])}. ${x().filter ? tx("Click to show them in the Gantt chart.") : ""}`}
              onClick={() => (x().filter ? showInGantt(x().filter!) : setView("risks"))}>
              <b>{x().n}<Show when={x().of !== null}><small> / {x().of}</small></Show></b><span>{tx(l)}<Show when={k === "msdue"}> ({fig()!.due_days} {tx("d")})</Show></span>
            </button>)}</Show>}</For>
        </div>
      </Show>
      <Show when={fig()?.protect?.length}>
        <Attention title={tx("Protected dates the forecast passes")} empty="" rows={fig()!.protect!.map(w => ({ key: w.name, text: warnText(w), note: t("+{0} d", w.days), bad: true, open: () => selectUid(w.uid) }))} />
      </Show>
      <Show when={(on("scurve") && sc()) || on("why")}>
        <div class="pdrow pdmain">
          <Show when={on("scurve") && sc()}>{c => <div class="pdsc"><SCurveChart c={c()} unit={unit()} title="Project S-curve" /></div>}</Show>
          <Show when={on("why")}>
            <div class="panel pdwhy"><h2>{tx("Why")}</h2>
              <Visual kind="variance" title={tx("Variance by phase")} unit={unit()} />
              <h3>{tx("Slipping most")} <small class="muted">{tx("working days against the baseline")}</small></h3>
              <Show when={fig()?.slipping.length} fallback={<p class="empty">{s().tasks === 0 || !s().bl_finish ? tx("Set a baseline to see which tasks slip.") : tx("No unfinished task finishes later than its baseline.")}</p>}>
                <table class="tbl slip"><tbody><For each={fig()!.slipping}>{x => <tr class="link" onClick={() => selectUid(x.uid)}><td class="muted">{x.code}</td><td classList={{ late: x.crit }} title={x.crit ? tx("Critical") : ""}>{x.name}</td><td class="r late">+{fix(x.days, 1)} d</td></tr>}</For></tbody></table>
              </Show>
            </div>
          </Show>
        </div>
      </Show>
      <div class="pagebreak soft pdbreak" />
      <div class="pdrow pdcharts">
        <Show when={on("evm") && curve()}>{c => <ChartBox title="Cost and earned value" type="line" fmt="money" y={`Cumulative (${P().currency.code})`} days={c().buckets} labels={c().buckets.map(d => label(d, unit()))}
          {...statusMark(c().buckets, c().status_day)}
          datasets={[line("Planned value", cum(c().planned), COL.blue, [6, 4]), line("Earned value", cumTo(c().earned, c().buckets, c().status_day), COL.green), line("Actual cost", cumTo(c().actual, c().buckets, c().status_day), COL.purple), line("Forecast", cum(c().forecast), COL.orange, [2, 3])]} />}</Show>
        <Show when={on("capacity")}><Visual kind="capacity" title={tx("Manpower and capacity")} unit={unit()} /></Show>
        <Show when={on("mstrend")}><Visual kind="mstrend" title={tx("Milestone trend")} unit={unit()} /></Show>
        <Show when={on("period") && sc()}>{c => <PeriodBars c={c()} unit={unit()} last={12} />}</Show>
        <Show when={on("phase") && rep()?.wbs.length}><ChartBox title="Progress by phase" type="bar" horizontal fmt="pct" max={100} y="Complete" labels={rep()!.wbs.map(w => w.name)}
          datasets={[bar("Planned", rep()!.wbs.map(w => w.planned), COL.sky), bar("Actual", rep()!.wbs.map(w => w.actual), COL.green)]} /></Show>
      </div>
      <div class="pdrow pdlists">
        <Show when={on("lookahead")}><Visual kind="lookstrip" title={tx("Look-ahead")} unit={unit()} opt={2} /></Show>
        <Show when={on("latelist")}><div class="panel"><h2>{tx("Late tasks")}{more(late(), FL("Late Tasks", [r("late", "equals", "Yes")]))}</h2><Table g={short(late())} empty="Nothing is late." /></div></Show>
        <Show when={on("critlist")}><div class="panel"><h2>{tx("Critical tasks")}{more(crit(), FL("Critical", [r("critical", "equals", "Yes"), r("pct", "is less than", "100")]))}</h2><Table g={short(crit())} empty="No unfinished critical tasks." /></div></Show>
        <Show when={on("milestones")}><div class="panel"><h2>{tx("Milestones")}{more(ms(), FL("Milestones", [r("milestone", "equals", "Yes")]))}</h2><Table g={short(ms())} empty="No milestones." /></div></Show>
      </div>
    </div>
  );
};

// ---------- S-curves ----------
// The choices on these pages live outside them: the printed copy is another instance and must show the same.
const [unitPick, setUnit] = createSignal<string | null>(null), [howPick, setHow] = createSignal<string | null>(null);
export const SCurves = () => {
  const s = () => out()!.summary;
  const unit = () => unitPick() ?? (s().f - s().s > 240 ? "month" : "week"), how = () => howPick() ?? (P().periods.weight || "duration");
  const [phases] = useRows(() => "top", () => q(["name"], [r("level", "equals", "1"), r("summary", "equals", "Yes")]));
  const [main] = createResource(() => [tick(), unit(), how()], () => call<SCurve>("scurve", { unit: unit(), how: how(), scope: null }));
  const [each] = createResource(() => [tick(), unit(), how(), phases()?.rows.length], async () => Promise.all((phases()?.rows ?? []).slice(0, 12).map(x => call<SCurve>("scurve", { unit: unit(), how: how(), scope: x.uid }))));
  const [costc] = createResource(() => [tick(), unit()], () => call<SCurve>("scurve", { unit: unit(), how: "cost", scope: null }));
  const [hours] = createResource(() => [tick(), unit()], () => call<SCurve>("scurve", { unit: unit(), how: "work", scope: null }));
  return (
    <section class="page report">
      <Tools title="S-Curves" help="scurves"><Seg options={[["week", "Weekly"], ["month", "Monthly"]]} value={unit()} set={setUnit} /><Seg options={WEIGHTS} value={how()} set={setHow} /></Tools>
      <Brand title="S-Curves" sub={`Weighted by ${WEIGHTS.find(w => w[0] === how())?.[1].toLowerCase()}`} />
      <div class="kpis"><EsKpis /></div>
      <Show when={P().snapshots.length}><p class="muted">Actual progress follows the {P().snapshots.length} stored period{P().snapshots.length === 1 ? "" : "s"} (Close Period), then runs to today's status.</p></Show>
      <div class="charts">
        <Show when={main()}>{c => <SCurveChart c={c()} unit={unit()} title="Project progress" size="tall" />}</Show>
        <Show when={main()}>{c => <PeriodBars c={c()} unit={unit()} />}</Show>
        <Show when={costc()?.weight === "cost" && costc()}>{c => <SCurveChart c={c()} unit={unit()} title="Cost S-curve" money />}</Show>
        <Show when={hours()?.weight === "work" && hours()}>{c => <ChartBox title="Hours S-curve" type="line" fmt="hours" y="Cumulative hours" days={c().days} labels={c().days.map(d => label(d, unit()))}
          datasets={[line("Planned", c().planned.map(v => (v / 100) * c().total), COL.blue, [6, 4]), line("Actual", c().actual.map(v => (v === null ? null : (v / 100) * c().total)), COL.green, undefined, true), line("Forecast", c().forecast.map(v => (v / 100) * c().total), COL.orange, [2, 3])]} />}</Show>
        <For each={each() ?? []}>{(c, i) => <Show when={c}><SCurveChart c={c!} unit={unit()} size="short" scope={phases()?.rows[i()]?.uid} /></Show>}</For>
      </div>
      <Show when={main()}>{c => (
        <div class="panel"><h2>Data</h2><div class="dscroll"><table class="tbl"><thead><tr><th>Period end</th><th class="r">Planned</th><th class="r">Actual</th><th class="r">Forecast</th><th class="r">Variance</th></tr></thead>
          <tbody><For each={c().days.slice(1)}>{(d, i) => { const k = i() + 1, a = c().actual[k]; return <tr classList={{ hl: k === c().status_at }}><td>{fmtDay(d, "long")}{k === c().status_at ? " (status date)" : ""}</td><td class="r">{pct(c().planned[k])}</td><td class="r">{a === null ? "" : pct(a)}</td><td class="r">{pct(c().forecast[k])}</td><td class="r" classList={{ late: a !== null && a < c().planned[k] - 0.05 }}>{a === null ? "" : pct(a - c().planned[k])}</td></tr>; }}</For></tbody></table></div></div>
      )}</Show>
    </section>
  );
};

// ---------- period progress report (weekly / monthly) ----------
const shrink = (file: File): Promise<string> => new Promise(ok => {
  const img = new Image();
  img.onload = () => { const k = Math.min(1, 1400 / Math.max(img.width, img.height)); const cv = document.createElement("canvas"); cv.width = img.width * k; cv.height = img.height * k; cv.getContext("2d")!.drawImage(img, 0, 0, cv.width, cv.height); ok(cv.toDataURL("image/jpeg", 0.82)); URL.revokeObjectURL(img.src); };
  img.src = URL.createObjectURL(file);
});
const [kind, setKind] = createSignal("week"), [end, setEnd] = createSignal<number | null>(null);
export const Progress = () => {
  const [ends] = createResource(() => [tick(), kind()], () => call<number[]>("periods", { kind: kind() }));
  const [rep] = createResource(() => [tick(), kind(), end()], () => call<PeriodReport>("period_report", { kind: kind(), end: end() }));
  const [sc] = createResource(() => [tick(), kind(), P().periods.weight], () => call<SCurve>("scurve", { unit: kind(), how: P().periods.weight, scope: null }));
  const blank = (): PeriodNote => ({ kind: kind(), end: rep() ? iso(rep()!.to) : null, summary: "", progress: "", issues: "", actions: "", look_ahead: "", photos: [] });
  const note = createMemo(() => (rep() ? P().notes.find(n => n.kind === kind() && n.end === iso(rep()!.to)) : undefined));
  const [draft, setDraft] = createStore<PeriodNote>(blank());
  const reload = () => setDraft(JSON.parse(JSON.stringify(note() ?? blank())));
  createEffect(on(() => [rep(), note()], reload));
  const saveNote = () => act({ Note: { note: { ...JSON.parse(JSON.stringify(draft)), kind: kind(), end: rep() ? iso(rep()!.to) : null } } }).then(ok => ok && toast("Notes saved with the plan.", true));
  const addPhotos = async (files: FileList | null) => {
    if (!files) return;
    const list = Array.from(files), datas = await Promise.all(list.map(shrink));
    setDraft("photos", ph => [...ph, ...datas.map((d, i) => ({ data: d, caption: list[i].name.replace(/\.[^.]+$/, "") }))]);
  };
  const name = () => (kind() === "week" ? "Weekly" : "Monthly");
  const sec = (k: keyof PeriodNote, l: string, ph: string) => <div class="notesec" classList={{ pnone: !String(draft[k] ?? "").trim() }}><label>{tx(l)}</label><textarea class="noprint" value={draft[k] as string} placeholder={tx(ph)} onInput={e => setDraft(k as "summary", e.currentTarget.value)} /><div class="notes-print printonly">{draft[k] as string}</div></div>;
  return (
    <section class="page report">
      <Tools title={`${name()} progress report`} help="period">
        <Seg options={[["week", "Weekly"], ["month", "Monthly"]]} value={kind()} set={k => { setKind(k); setEnd(null); }} />
        <select onChange={e => setEnd(e.currentTarget.value ? +e.currentTarget.value : null)}>
          <option value="" selected={end() === null}>Current period</option><For each={(ends() ?? []).slice().reverse()}>{d => <option value={d} selected={d === end()}>Period ending {fmtDay(d, "long")}</option>}</For>
        </select>
        <button class="btn" onClick={() => import("./dialogs").then(d => d.periodSettings())}>Period settings</button>
      </Tools>
      <Show when={rep()}>{x => <>
        <Brand title={`${name()} Progress Report`} sub={`${fmtDay(x().from, "long")} – ${fmtDay(x().to, "long")}`} />
        <div class="kpis">
          <Kpi v={pct(x().actual)} l="Actual progress (cumulative)" d={x().actual - x().actual_prev} unit="%" />
          <Kpi v={pct(x().planned)} l="Planned progress (cumulative)" d={x().planned - x().planned_prev} unit="%" />
          <Kpi v={pct(x().actual - x().actual_prev)} l={`Progress this ${kind()}`} good={x().actual - x().actual_prev >= x().planned - x().planned_prev} bad={x().actual - x().actual_prev < x().planned - x().planned_prev - 0.5} />
          <Kpi v={pct(x().planned - x().planned_prev)} l={`Planned this ${kind()}`} />
          <Kpi v={pct(x().actual - x().planned)} l="Variance (cumulative)" bad={x().actual < x().planned - 0.5} good={x().actual >= x().planned} />
          <Kpi v={x().finish} l={`Forecast finish${x().finish_var ? ` (${x().finish_var})` : ""}`} />
          <Kpi v={x().spi?.toFixed(2) ?? "—"} l={x().spi_progress ? "SPI (progress)" : "SPI"} bad={(x().spi ?? 1) < 0.95} /><Kpi v={x().cpi?.toFixed(2) ?? "—"} l="CPI" bad={(x().cpi ?? 1) < 0.95} />
          <Kpi v={x().completed.length} l={`Finished this ${kind()}`} /><Kpi v={x().late} l="Late tasks" bad={x().late > 0} />
        </div>
        <div class="charts">
          <Show when={sc()}>{c => <SCurveChart c={c()} unit={kind()} title="Cumulative progress" size="tall" />}</Show>
          <Show when={sc()}>{c => <PeriodBars c={c()} unit={kind()} last={16} />}</Show>
          <ChartBox title={`Progress by phase: last ${kind()} vs this ${kind()}`} type="bar" horizontal fmt="pct" max={100} labels={x().wbs.map(w => w.name)}
            datasets={[bar("Actual (previous)", x().wbs.map(w => w.actual_prev), COL.mint), bar("Actual (this period)", x().wbs.map(w => w.actual), COL.green), bar("Planned", x().wbs.map(w => w.planned), COL.sky)]} />
          <ChartBox title="Planned hours per period" type="bar" fmt="hours" days={x().hours.slice(-16).map(h => h[0])} labels={x().hours.slice(-16).map(h => label(h[0], kind()))} marker={x().hours.slice(-16).findIndex(h => h[0] >= x().to)}
            datasets={[bar("Hours", x().hours.slice(-16).map(h => h[1]), COL.orange)]} />
        </div>
        <div class="panel"><h2>Progress by phase</h2>
          <table class="tbl"><thead><tr><th>Phase</th><th class="r">Planned prev.</th><th class="r">Planned now</th><th class="r">Actual prev.</th><th class="r">Actual now</th><th class="r">This period</th><th class="r">Variance</th></tr></thead>
            <tbody><For each={x().wbs}>{w => <tr><td>{w.name}</td><td class="r">{pct(w.planned_prev)}</td><td class="r">{pct(w.planned)}</td><td class="r">{pct(w.actual_prev)}</td><td class="r">{pct(w.actual)}</td>
              <td class="r"><span class="delta" classList={{ up: w.actual - w.actual_prev >= w.planned - w.planned_prev, down: w.actual - w.actual_prev < w.planned - w.planned_prev - 0.05 }}>{pct(w.actual - w.actual_prev)}</span></td>
              <td class="r" classList={{ late: w.actual < w.planned - 0.05 }}>{pct(w.actual - w.planned)}</td></tr>}</For></tbody></table></div>
        <div class="cols">
          <div class="panel"><h2>Completed this {kind()}</h2><Rows rows={x().completed} empty="Nothing finished in this period." /></div>
          <div class="panel"><h2>Started this {kind()}</h2><Rows rows={x().started} empty="Nothing started in this period." /></div>
          <div class="panel"><h2>In progress</h2><Rows rows={x().in_progress} empty="No other tasks in progress." /></div>
          <div class="panel"><h2>Behind baseline</h2><Rows rows={x().slipped} note="Baseline" empty="Nothing is behind its baseline." /></div>
          <div class="panel"><h2>Look-ahead: next {kind()}</h2><Rows rows={x().upcoming} empty="Nothing starts in the next period." /></div>
          <div class="panel"><h2>Milestones</h2><Rows rows={x().milestones} note="Variance" empty="No milestones." /></div>
        </div>
        <RecordSection />
        <RevisionLog />
        <div class="panel" classList={{ pnone: !draft.photos.length && (["summary", "progress", "issues", "actions", "look_ahead"] as const).every(k => !String(draft[k] ?? "").trim()) }}><h2>Notes</h2>
          {sec("summary", "Executive summary", "The headline of this period: overall status, key achievements, main concerns.")}
          {sec("progress", "Progress narrative", "What was done this period by area or phase.")}
          {sec("issues", "Issues and risks", "Delays, constraints, risks and their impact.")}
          {sec("actions", "Actions and decisions", "Who does what by when.")}
          {sec("look_ahead", "Look-ahead", "Plan for the next period.")}
          <div class="notesec" classList={{ pnone: !draft.photos.length }}><label>Photos</label>
            <div class="photos"><For each={draft.photos}>{(ph, i) => <figure><img src={ph.data} alt={ph.caption} /><figcaption><input value={ph.caption} onInput={e => setDraft("photos", i(), "caption", e.currentTarget.value)} /><button class="x noprint" onClick={() => setDraft("photos", v => v.filter((_, j) => j !== i()))}>×</button></figcaption></figure>}</For></div>
            <label class="btn noprint" style={{ width: "fit-content" }}>Add photos<input type="file" accept="image/*" multiple hidden onChange={e => addPhotos(e.currentTarget.files)} /></label>
          </div>
          <div class="ptools noprint"><button class="btn pri" onClick={saveNote}>Save notes</button><button class="btn" onClick={reload}>Discard changes</button><span class="muted">Notes and photos are saved inside the plan, one set per period.</span></div>
        </div>
      </>}</Show>
    </section>
  );
};

// ---------- reports gallery ----------
const REPORTS: [string, string, string][] = [
  ["dashboard", "Dashboard", "KPIs with change vs last period, S-curve, phases, cost, manpower."],
  ["progress", "Weekly / Monthly Progress", "This period vs last: progress, variance, completed, started, look-ahead, notes and photos."],
  ["scurve", "S-Curves", "Progress, cost and hours S-curves for the project and each phase."],
  ["ev", "Earned Value", "Planned, earned and actual cost over time, SPI, CPI, EAC and the EV table."],
  ["cost", "Cost Overview", "Cash flow per period, cumulative cost and cost by phase."],
  ["work", "Work Overview", "Hours per resource and overallocation."],
  ["critical", "Critical Tasks", "The tasks that drive the finish date."],
  ["late", "Late & Slipping Tasks", "Late tasks and tasks behind their baseline."],
  ["milestones", "Milestone Report", "Every milestone with baseline and variance."],
  ["trend", "Trend (Closed Periods)", "Finish date, complete and cost at each closed period."],
];
const [pick, setPick] = createSignal<string | null>(null);
export const Reports = () => {
  return (
    <Show when={pick()} fallback={
      <section class="page"><div class="ptools"><h1>Reports <Help k="reports" /></h1></div>
        <div class="tiles"><For each={REPORTS}>{([k, n, d]) => <button class="tile" onClick={() => (["dashboard", "progress", "scurve"].includes(k) ? C.view(k as "dashboard") : setPick(k))}><div class="pic"><svg class="ic"><use href="#i-report" /></svg></div><b>{tx(n)}</b><span>{tx(d)}</span></button>}</For></div>
      </section>}>
      {k => <Report kind={k()} back={() => setPick(null)} />}
    </Show>
  );
};

const Report = (p: { kind: string; back: () => void }) => {
  const s = () => out()!.summary;
  /** A headline figure as every output shows it ("—" when it cannot be worked out). */
  const fig = (k: string) => s().figs?.find(f => f.key === k)?.text ?? "—";
  const name = () => REPORTS.find(x => x[0] === p.kind)![1];
  const unit = () => (s().f - s().s > 240 ? "month" : "week");
  const [curve] = createResource(() => [tick(), p.kind], () => call<Curve>("curve", { unit: unit() }));
  const cols: Record<string, string[]> = {
    critical: ["code", "name", "dur", "start", "finish", "tf", "res"], late: ["code", "name", "finish", "b0finish", "vfinish", "pct", "res"],
    milestones: ["code", "name", "finish", "b0finish", "vfinish", "pct"],
    ev: ["name", "bcws", "bcwp", "acwp", "sv", "cv", "spi", "cpi", "bac", "eac", "vac"], cost: ["name", "cost", "b0cost", "vcost", "acost", "rcost"],
    work: ["name", "work", "b0work", "awork", "rwork", "workpct"],
  };
  const rules = (): Rule[] => ({
    critical: [r("critical", "equals", "Yes"), r("summary", "equals", "No")], late: [r("late", "equals", "Yes"), r("vfinish", "is greater than", "0", "", true)],
    milestones: [r("milestone", "equals", "Yes")], ev: [r("level", "is less than or equal to", "2")], cost: [r("level", "is less than or equal to", "2")], work: [r("level", "is less than or equal to", "2")],
  } as Record<string, Rule[]>)[p.kind] ?? [];
  const [g] = useRows(() => p.kind, () => q(cols[p.kind] ?? ["name"], rules()));
  const [res] = createResource(() => [tick(), p.kind], () => (p.kind === "work" ? call<[number, boolean, string[]][]>("resources", { cols: ["name", "work", "cost"] }) : undefined));
  return (
    <section class="page report">
      <Tools title={name()}><button class="btn" onClick={p.back}>‹ All reports</button></Tools>
      <Brand title={name()} />
      <div class="kpis">
        <Kpi v={fig("pct")} l="Complete" /><Kpi v={fig("finish")} l="Finish" /><Kpi v={fig("variance")} l="Finish variance" />
        <Kpi v={fig("cost")} l="Cost" /><Kpi v={fig("spi")} l={s().spi_progress ? "SPI (progress)" : "SPI"} bad={(s().spi ?? 1) < 0.95} /><Kpi v={fig("cpi")} l="CPI" bad={(s().cpi ?? 1) < 0.95} /><Kpi v={s().late} l="Late tasks" bad={s().late > 0} />
      </div>
      <Show when={(p.kind === "ev" || p.kind === "cost") && curve()}>{cv => {
        const c = cv();
        const k = statusMark(c.buckets, c.status_day);
        return <div class="charts">
          <ChartBox title={p.kind === "ev" ? "Earned value over time" : "Cumulative cost"} type="line" fmt="money" size="tall" days={c.buckets} labels={c.buckets.map(d => label(d, unit()))} {...k}
            datasets={p.kind === "ev" ? [line("Planned value (PV)", cum(c.planned), COL.blue, [6, 4]), line("Earned value (EV)", cumTo(c.earned, c.buckets, c.status_day), COL.green), line("Actual cost (AC)", cumTo(c.actual, c.buckets, c.status_day), COL.purple)]
              : [line("Baseline", cum(c.planned), COL.grey, [6, 4]), line("Forecast", cum(c.forecast), COL.orange, undefined, true)]} />
          <ChartBox title="Cash flow per period" type="bar" fmt="money" days={c.buckets} labels={c.buckets.map(d => label(d, unit()))} {...k}
            datasets={[bar("Baseline", c.planned, COL.grey), bar("Forecast", c.forecast, COL.orange), bar("Actual", c.actual, COL.green)]} />
        </div>;
      }}</Show>
      <Show when={p.kind === "work" && res()}>{x => <ChartBox title="Hours per resource" type="bar" horizontal fmt="hours" labels={x().map(v => v[2][0])} datasets={[bar("Hours", x().map(v => parseFloat(v[2][1].replace(/,/g, "")) || 0), COL.orange)]} />}</Show>
      <Show when={p.kind === "trend"}>
        <Show when={P().snapshots.length} fallback={<div class="panel"><p class="empty">No closed periods yet. Use Progress › Close Period each reporting period.</p></div>}>
          <div class="charts">
            <ChartBox title="Complete at each closed period" type="line" fmt="pct" max={100} labels={P().snapshots.map(x => snapDay(x.date))} datasets={[line("% complete", P().snapshots.map(x => x.pct), COL.blue)]} />
            <ChartBox title="Forecast finish at each closed period (days from the first)" type="line" labels={P().snapshots.map(x => snapDay(x.date))} datasets={[line("Finish slip (days)", P().snapshots.map(x => (x.finish - P().snapshots[0].finish) / 1440), COL.blue)]} />
          </div>
          <div class="panel"><table class="tbl"><thead><tr><th>Date</th><th>Label</th><th>Finish</th><th class="r">Complete</th><th class="r">Cost</th><th>Comment</th><th /></tr></thead>
            <tbody><For each={P().snapshots}>{(x, i) => <tr><td>{snapDay(x.date)}</td><td>{x.label}</td><td>{fmtDay(x.finish / 1440 - 0.01, "long")}</td><td class="r">{snapFig(x, "pct", `${Math.round(x.pct)}%`)}</td><td class="r">{snapFig(x, "cost", money(x.cost, P().currency))}</td><td>{x.comment}</td>
              <td><button class="btn sm ldopen" title="The period's figures and change ledger" onClick={() => import("./ledger").then(m => m.closedPeriods(i()))}>Ledger…</button></td></tr>}</For></tbody></table></div>
        </Show>
      </Show>
      <Show when={cols[p.kind]}><div class="panel"><h2>{name()}</h2><Table g={g()} empty="No tasks match." /></div></Show>
    </section>
  );
};

/** A closed period's figure as stored at the close (periods closed before 0.14.14: the fallback). */
const snapFig = (x: { figs?: { key: string; text: string }[] }, k: string, old: string) => x.figs?.find(f => f.key === k)?.text ?? old;

/** A closed period's day (stored as yyyy-mm-dd) in the plan's date format. */
const snapDay = (d: string | null) => (d ? fmtDay(dateDay(new Date(`${d}T00:00`))) : "");

/** Saves the visible report as a standalone HTML file; charts become pictures. */
export const saveHtml = async (title: string) => {
  const el = document.querySelector(".report") as HTMLElement | null;
  if (!el) return;
  const copy = el.cloneNode(true) as HTMLElement;
  const live = el.querySelectorAll("canvas"), dead = copy.querySelectorAll("canvas");
  live.forEach((cv, i) => { const img = document.createElement("img"); img.src = cv.toDataURL("image/png"); img.style.width = "100%"; dead[i].replaceWith(img); });
  copy.querySelectorAll("textarea").forEach(t => t.remove());
  const css = [...document.styleSheets].flatMap(s => { try { return [...s.cssRules].map(r => r.cssText).filter(t => !t.startsWith("@font-face")); } catch { return []; } }).join("\n");
  const html = `<!doctype html><html data-theme="light"><head><meta charset="utf-8"><title>${title.replace(/[&<]/g, c => (c === "&" ? "&amp;" : "&lt;"))}</title><style>${css}\n.noprint{display:none!important}.printonly{display:block!important}html,body{overflow:auto;height:auto}</style></head><body>${copy.outerHTML}</body></html>`;
  const path = await call<string | null>("save_file", { name: `${P().name} - ${title}.html`, data: html });
  if (path) toast(`Saved ${path}`, true);
};
