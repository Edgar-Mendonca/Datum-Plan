// Dashboards and reports in this order: KPIs → charts → tables → notes. Period reports compare
// this week or month with the previous one; S-curves for the project, phases, cost and hours.
import { tx } from "./i18n";
import { CustomDashboard, DashTabs, dashK, dashboards } from "./dashboards";
import { For, Show, createSignal, createResource, createMemo, createEffect, on, JSX } from "solid-js";
import { createStore } from "solid-js/store";
import { Curve, Grid, Rule, fmtDay, money, dateDay, iso, SCurve, PeriodReport, PeriodNote, PRow, Usage, EarnedSchedule, fmtAt } from "./api";
import { call, out, P, tick, toast, act, openMenu, openDialog, setView, themeTick } from "./store";
import { setSheetK } from "./sheetlayout";
import { C, selectUid } from "./cmds";
import { Seg, Dialog, Row, Check, Pick, Text } from "./ui";
import { ChartBox, COL, line, bar } from "./charts";
import { Help } from "./help";

export const q = (cols: string[], rules: Rule[] = [], extra: object = {}) => ({
  cols, filter: { name: "", rules, summaries: false, highlight: false }, group: [], sort: [], flat: false, collapsed: [], level: 0, hide_summaries: false, project_summary: false, baseline: 0, ...extra,
});
export const r = (field: string, test: string, value = "", value2 = "", or = false): Rule => ({ field, test, value, value2, or });
export const useRows = (key: () => any, query: () => object) => createResource(() => [tick(), JSON.stringify(key())], () => call<Grid>("query", { q: query() }));
export const cum = (v: number[]) => { let s = 0; return v.map(x => (s += x)); };
/** Decimals for progress figures: the plan's percent decimals (Format › Percent), at least one. */
const pdp = () => Math.max(1, Math.min(2, P().pct_decimals ?? 0));
/** A number to `dp` places, never "-0.0". */
export const fix = (v: number, dp: number) => { const t = v.toFixed(dp); return /^-0(\.0+)?$/.test(t) ? t.slice(1) : t; };
export const pct = (v: number) => `${fix(v, pdp())}%`;
/** A difference in percentage points with its sign: +0.05%, -1.20%, 0.00%. */
const pctDiff = (v: number) => { const t = fix(v, pdp()); return `${v > 0 && Number(t) !== 0 ? "+" : ""}${t}%`; };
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
  return { marker: Math.max(0, k - 0.5 + Math.min(1, (day + 1 - b[k]) / Math.max(1, len))), markerText: `${tx("Status")} · ${fmtDay(day)}` };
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
export const Kpi = (p: { v: JSX.Element; l: string; d?: number; unit?: string; bad?: boolean; good?: boolean }) => (
  <div class="kpi" classList={{ bad: p.bad, good: p.good }}>
    <div class="v">{typeof p.v === "string" ? tx(p.v) : p.v}</div><div class="l">{tx(p.l)}</div>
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
export const SC_DEF: ScOpts = { style: "report", title: "", sub: true, pbars: true, abars: true, fc: "auto", smooth: true, marker: true, legend: "bottom", rotate: false, cp: "#1F3864", ca: "#2E8B3E", cf: "#E07B24", bp: "#9DC3E6", ba: "#A9D18E" };
export const scOpts = (): ScOpts => ({ ...SC_DEF, ...((out()?.project.ui?.scurve ?? {}) as Partial<ScOpts>) });
export const scurveOptions = () => openDialog(() => {
  const [o, setO] = createStore<ScOpts>({ ...scOpts() });
  const cols: [keyof ScOpts, string][] = [["cp", "Planned (cumulative)"], ["ca", "Actual (cumulative)"], ["cf", "Forecast"], ["bp", "Planned per period"], ["ba", "Actual per period"]];
  return (
    <Dialog title="S-curve Format" help="scurves" ok={() => act({ Ui: { key: "scurve", value: { ...o } } })}
      extra={<button class="btn" onClick={() => setO({ ...SC_DEF })}>Reset</button>}>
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
  // The default navy of the planned line is too dark on the dark theme: a lighter blue there.
  const cp = () => (o().cp === SC_DEF.cp && themeTick() >= 0 && document.documentElement.dataset.theme === "dark" ? "#6FA3E8" : o().cp);
  const k = createMemo(() => p.c.status_at ?? p.c.days.findIndex(d => d >= p.c.status_day));
  const conv = (v: (number | null)[]) => (p.money ? v.map(x => (x === null ? null : (x / 100) * p.c.total)) : v);
  const f = (v: number | null | undefined) => (v === null || v === undefined ? "–" : p.money ? money(v, { ...P().currency, decimals: 0 }) : `${v.toFixed(1)}%`);
  const own = () => p.title ?? `S-curve: ${p.c.name}`;
  const title = () => (o().title && !p.money && p.c.name === P().name ? o().title : own());
  const sub = () => {
    if (!o().sub) return undefined;
    const i = k() >= 0 ? k() : p.c.days.length - 1, day = k() >= 0 ? p.c.days[i] : p.c.status_day;
    const cv = (v: (number | null)[]) => conv(v)[i];
    return `Data date: ${fmtDay(day)}   |   Planned ${f(cv(p.c.planned))}   |   Actual ${f(cv(p.c.actual))}`;
  };
  // The forecast is drawn from the status date on, and (auto) only when it leaves the plan's curve.
  const showFc = () => o().fc === "on" || (o().fc === "auto" && k() >= 0 && p.c.forecast.some((v, i) => i >= k() && Math.abs(v - p.c.planned[i]) > 0.05));
  const fcData = () => conv(p.c.forecast.map((v, i) => (i >= k() && k() >= 0 ? v : null)));
  const tension = () => (o().smooth ? undefined : 0);
  const lines = () => (
    <ChartBox title={title()} subtitle={sub()} type="line" size={p.size} days={p.c.days} labels={p.c.days.map((d, i) => (i === p.c.status_at ? fmtDay(d) : label(d, p.unit)))} fmt={p.money ? "money" : "pct"} max={p.money ? undefined : 100}
      y={p.money ? `Cumulative (${P().currency.code})` : "Cumulative progress"} marker={o().marker && k() >= 0 ? k() : null} bare={p.bare} legend={o().legend} tension={tension()} extra={<><button onClick={scurveOptions} title="How the plan's S-curves look: bars, curves, colours, title">Format</button><button onClick={() => scBook(p.c, p.scope ?? null, title())} title="Save as a workbook: a Weekly and a Monthly sheet, each with the figures and a chart (bars and cumulative curves) to edit in the spreadsheet program">Workbook</button><button onClick={() => scSheet(p.c, p.unit, p.scope ?? null, title())} title="Put the figures on a sheet of this plan, to see, edit and use them in formulas or a dashboard">To Sheet</button></>}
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
    const L = (name: string, v: (number | null)[], col: string, dash?: number[]) => ({ ...line(name, [], col, dash), data: pts(v), yAxisID: ax, order: 0, borderWidth: dash ? 2.2 : 2.6 }) as never;
    const B = (name: string, v: (number | null)[], col: string) => ({ ...bar(name, [], col), data: per(v), yAxisID: "y", order: 1 }) as never;
    const per1 = p.unit === "month" ? "Month" : p.unit === "week" ? "Week" : "Period";
    const cum = p.money ? `Cumulative (${P().currency.code})` : "Cumulative %";
    const ds = [...(o().pbars ? [B(`Planned ${per1.toLowerCase()} ${p.money ? "" : "%"}`.trim(), pc.planned, o().bp)] : []), ...(o().abars ? [B(`Actual ${per1.toLowerCase()} ${p.money ? "" : "%"}`.trim(), pc.actual, o().ba)] : []),
      L(`Planned cum.${p.money ? "" : " %"}`, c.planned, cp()), L(`Actual cum.${p.money ? "" : " %"}`, c.actual, o().ca), ...(showFc() ? [L("Forecast", fcData() as number[], o().cf, [6, 4])] : [])];
    const mk = k() >= 0 ? c.days[k()] : null;
    return <ChartBox title={title()} subtitle={sub()} center type="bar" size={p.size} days={c.days} labels={labs} fmt={p.money ? "money" : "pct"} bare={p.bare} legend={o().legend} ends={false} radius={1} tension={tension()}
      y={bars ? `${per1} ${p.money ? `(${P().currency.code})` : "%"}` : cum} max={bars || p.money ? undefined : 100} y2={bars ? cum : undefined} y2max={bars && !p.money ? 100 : undefined}
      time={{ min: c.days[0], max: c.days[c.days.length - 1], ticksAt: mids, tickLabel: i => labs[i] ?? "", rotate: o().rotate }}
      marker={o().marker ? mk : null} markerText={mk !== null ? `Status · ${fmtDay(mk)}` : undefined}
      extra={<><button onClick={scurveOptions} title="How the plan's S-curves look: bars, curves, colours, title">Format</button><button onClick={() => scBook(p.c, p.scope ?? null, title())} title="Save as a workbook: a Weekly and a Monthly sheet, each with the figures and a chart (bars and cumulative curves) to edit in the spreadsheet program">Workbook</button><button onClick={() => scSheet(p.c, p.unit, p.scope ?? null, title())} title="Put the figures on a sheet of this plan, to see, edit and use them in formulas or a dashboard">To Sheet</button></>}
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
    datasets={[bar("Planned", delta(p.c.planned), scOpts().style === "report" ? scOpts().bp : COL.grey), bar("Actual", delta(p.c.actual), scOpts().style === "report" ? scOpts().ba : COL.blue)]} />;
};

// ---------- dashboard ----------
/** The Dashboard page: the built-in project dashboard, or one of the plan's own (tabs on top). */
export const Dashboard = () => (
  <section class="page report">
    <Tools title="Dashboard" help="dashboard"><Show when={!(dashK() >= 0 && dashboards()[dashK()])}><button class="btn" title="Choose the cards on this dashboard" onClick={e => cardsMenu()?.(e)}>Cards ▾</button></Show></Tools>
    <DashTabs />
    <Show when={dashK() >= 0 && dashboards()[dashK()]} fallback={<ProjectDashboard />}><CustomDashboard k={dashK()} /></Show>
  </section>
);
const [cardsMenu, setCardsMenu] = createSignal<((e: MouseEvent) => void) | null>(null);
/** The project dashboard. A card shows when the plan has data for it (no costs: no cost cards), unless the
 *  user chose otherwise in Cards ▾ (kept with the plan); a card chosen without data stays blank, also in print. */
const ProjectDashboard = () => {
  const s = () => out()!.summary;
  const unit = () => (s().f - s().s > 240 ? "month" : "week");
  const [sc] = createResource(() => [tick(), P().periods.weight], () => call<SCurve>("scurve", { unit: unit(), how: P().periods.weight, scope: null }));
  const [rep] = createResource(() => tick(), () => call<PeriodReport>("period_report", { kind: unit(), end: null }));
  const [curve] = createResource(() => tick(), () => call<Curve>("curve", { unit: unit() }));
  const [use] = createResource(() => tick(), () => call<Usage>("usage", { by: "resource", what: "work", unit: unit() }));
  const [late] = useRows(() => 2, () => q(["code", "name", "finish", "pct", "res"], [r("late", "equals", "Yes"), r("summary", "equals", "No")]));
  const [ms] = useRows(() => 3, () => q(["code", "name", "finish", "b0finish", "vfinish", "pct"], [r("milestone", "equals", "Yes")]));
  const some = (v?: number[]) => !!v?.some(x => x);
  const cost = () => !!curve() && (some(curve()!.planned) || some(curve()!.actual) || some(curve()!.forecast));
  const CARDS: [string, string, () => boolean][] = [
    ["actual", "Actual progress", () => true], ["planned", "Planned progress", () => !!rep()], ["variance", "Variance", () => !!rep()],
    ["finish", "Forecast finish", () => true], ["spi", "SPI", () => s().spi !== null], ["es", "Earned schedule", () => s().spi !== null && !s().spi_progress],
    ["cpi", "CPI", () => s().cpi !== null], ["cost", "Forecast cost", cost], ["late", "Late tasks", () => true], ["done", "Tasks complete", () => true], ["critical", "Critical tasks", () => true],
    ["scurve", "Project S-curve", () => true], ["period", "Progress per period", () => true], ["phase", "Progress by phase", () => !!rep()?.wbs.length],
    ["evm", "Cost and earned value", cost], ["manpower", "Manpower histogram", () => !!use()?.rows.some(x => some(x.vals))],
    ["milestones", "Milestones", () => s().milestones > 0], ["latelist", "Late tasks list", () => true]];
  const pick = () => (P().ui?.dashcards ?? {}) as Record<string, boolean>;
  const on = (k: string) => pick()[k] ?? CARDS.find(c => c[0] === k)![2]();
  setCardsMenu(() => (e: MouseEvent) => openMenu(e, [...CARDS.map(([k, l]) => ({ label: l, on: on(k), run: () => act({ Ui: { key: "dashcards", value: { ...pick(), [k]: !on(k) } } }) })), "-",
    { label: "Show the cards that have data", run: () => act({ Ui: { key: "dashcards", value: {} } }) }]));
  const scurve = () => on("scurve") && sc();
  return (
    <>
      <Brand title="Project Dashboard" />
      <Show when={s().error}><div class="panel late">{s().error}</div></Show>
      <div class="kpis">
        <Show when={on("actual")}><Kpi v={pct(rep()?.actual ?? s().pct)} l={s().measured_at ? `Actual progress (no status date: at ${s().measured_at})` : "Actual progress"} d={rep() ? rep()!.actual - rep()!.actual_prev : undefined} unit="%" /></Show>
        <Show when={on("planned")}><Kpi v={pct(rep()?.planned ?? 0)} l="Planned progress" d={rep() ? rep()!.planned - rep()!.planned_prev : undefined} unit="%" /></Show>
        <Show when={on("variance")}><Kpi v={rep() ? pctDiff(rep()!.actual - rep()!.planned) : ""} l="Variance (actual − planned)" bad={!!rep() && rep()!.actual < rep()!.planned - 0.5} good={!!rep() && rep()!.actual >= rep()!.planned} /></Show>
        <Show when={on("finish")}><Kpi v={s().finish} l={`Forecast finish${s().var_finish ? ` (${s().var_finish} vs baseline)` : ""}`} /></Show>
        <Show when={on("spi")}><Kpi v={s().spi?.toFixed(2) ?? ""} l={s().spi_progress ? "SPI (progress)" : "SPI"} bad={s().spi !== null && s().spi! < 0.95} good={s().spi !== null && s().spi! >= 1} /></Show>
        <Show when={on("es")}><EsKpis /></Show>
        <Show when={on("cpi")}><Kpi v={s().cpi?.toFixed(2) ?? ""} l="CPI" bad={s().cpi !== null && s().cpi! < 0.95} good={s().cpi !== null && s().cpi! >= 1} /></Show>
        <Show when={on("cost")}><Kpi v={cost() ? s().cost : ""} l="Forecast cost" /></Show>
        <Show when={on("late")}><Kpi v={s().late} l="Late tasks" bad={s().late > 0} /></Show>
        <Show when={on("done")}><Kpi v={`${s().done} / ${s().tasks}`} l="Tasks complete" /></Show>
        <Show when={on("critical")}><Kpi v={s().critical} l="Critical tasks" /></Show>
      </div>
      <Show when={scurve()}>{c => <div class="charts wide"><SCurveChart c={c()} unit={unit()} title="Project S-curve" size="tall" /></div>}</Show>
      <div class="charts flow">
        <Show when={on("period") && sc()}>{c => <PeriodBars c={c()} unit={unit()} />}</Show>
        <Show when={on("phase") && rep()}>{x => <ChartBox title="Progress by phase" type="bar" horizontal fmt="pct" max={100} y="Complete" labels={x().wbs.map(w => w.name)}
          datasets={[bar("Planned", x().wbs.map(w => w.planned), COL.grey), bar("Actual", x().wbs.map(w => w.actual), COL.blue)]} />}</Show>
        <Show when={on("evm") && curve()}>{c => <ChartBox title="Cost and earned value" type="line" fmt="money" y={`Cumulative (${P().currency.code})`} days={c().buckets} labels={c().buckets.map(d => label(d, unit()))}
          {...statusMark(c().buckets, c().status_day)}
          datasets={[line("Planned value", cum(c().planned), COL.grey, [6, 4]), line("Earned value", cumTo(c().earned, c().buckets, c().status_day), COL.green), line("Actual cost", cumTo(c().actual, c().buckets, c().status_day), COL.red), line("Forecast", cum(c().forecast), COL.blue, [2, 3])]} />}</Show>
        <Show when={on("manpower") && use()}>{u => <ChartBox title="Manpower histogram" type="bar" fmt="hours" y="Hours" stacked days={u().buckets} labels={u().buckets.map(d => label(d, unit()))}
          datasets={u().rows.filter(x => x.of === null).slice(0, 8).map((x, i) => bar(x.name, x.vals, Object.values(COL)[i % 8], "h"))} />}</Show>
      </div>
      <div class="cols">
        <Show when={on("milestones")}><div class="panel"><h2>Milestones</h2><Table g={ms()} empty="No milestones." /></div></Show>
        <Show when={on("latelist")}><div class="panel"><h2>Late tasks</h2><Table g={late()} empty="Nothing is late." /></div></Show>
      </div>
    </>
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
          datasets={[line("Planned", c().planned.map(v => (v / 100) * c().total), COL.grey, [6, 4]), line("Actual", c().actual.map(v => (v === null ? null : (v / 100) * c().total)), COL.blue, undefined, true), line("Forecast", c().forecast.map(v => (v / 100) * c().total), COL.red, [2, 3])]} />}</Show>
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
            datasets={[bar("Actual (previous)", x().wbs.map(w => w.actual_prev), COL.sky), bar("Actual (this period)", x().wbs.map(w => w.actual), COL.blue), bar("Planned", x().wbs.map(w => w.planned), COL.grey)]} />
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
  ["trend", "Trend (Snapshots)", "Finish date, complete and cost across stored snapshots."],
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
        <Kpi v={`${Math.round(s().pct)}%`} l="Complete" /><Kpi v={s().finish} l="Finish" /><Kpi v={s().var_finish || "—"} l="Finish variance" />
        <Kpi v={s().cost} l="Cost" /><Kpi v={s().spi?.toFixed(2) ?? "—"} l={s().spi_progress ? "SPI (progress)" : "SPI"} bad={(s().spi ?? 1) < 0.95} /><Kpi v={s().cpi?.toFixed(2) ?? "—"} l="CPI" bad={(s().cpi ?? 1) < 0.95} /><Kpi v={s().late} l="Late tasks" bad={s().late > 0} />
      </div>
      <Show when={(p.kind === "ev" || p.kind === "cost") && curve()}>{cv => {
        const c = cv();
        const k = statusMark(c.buckets, c.status_day);
        return <div class="charts">
          <ChartBox title={p.kind === "ev" ? "Earned value over time" : "Cumulative cost"} type="line" fmt="money" size="tall" days={c.buckets} labels={c.buckets.map(d => label(d, unit()))} {...k}
            datasets={p.kind === "ev" ? [line("Planned value (PV)", cum(c.planned), COL.grey, [6, 4]), line("Earned value (EV)", cumTo(c.earned, c.buckets, c.status_day), COL.green), line("Actual cost (AC)", cumTo(c.actual, c.buckets, c.status_day), COL.red)]
              : [line("Baseline", cum(c.planned), COL.grey, [6, 4]), line("Forecast", cum(c.forecast), COL.blue, undefined, true)]} />
          <ChartBox title="Cash flow per period" type="bar" fmt="money" days={c.buckets} labels={c.buckets.map(d => label(d, unit()))} {...k}
            datasets={[bar("Baseline", c.planned, COL.grey), bar("Forecast", c.forecast, COL.blue), bar("Actual", c.actual, COL.red)]} />
        </div>;
      }}</Show>
      <Show when={p.kind === "work" && res()}>{x => <ChartBox title="Hours per resource" type="bar" horizontal fmt="hours" labels={x().map(v => v[2][0])} datasets={[bar("Hours", x().map(v => parseFloat(v[2][1].replace(/,/g, "")) || 0), COL.orange)]} />}</Show>
      <Show when={p.kind === "trend"}>
        <Show when={P().snapshots.length} fallback={<div class="panel"><p class="empty">No snapshots yet. Use Project › Store Snapshot each reporting period.</p></div>}>
          <div class="charts">
            <ChartBox title="Complete at each snapshot" type="line" fmt="pct" max={100} labels={P().snapshots.map(x => snapDay(x.date))} datasets={[line("% complete", P().snapshots.map(x => x.pct), COL.blue)]} />
            <ChartBox title="Forecast finish at each snapshot (days from first)" type="line" labels={P().snapshots.map(x => snapDay(x.date))} datasets={[line("Finish slip (days)", P().snapshots.map(x => (x.finish - P().snapshots[0].finish) / 1440), COL.red)]} />
          </div>
          <div class="panel"><table class="tbl"><thead><tr><th>Date</th><th>Label</th><th>Finish</th><th class="r">Complete</th><th class="r">Cost</th><th>Comment</th></tr></thead>
            <tbody><For each={P().snapshots}>{x => <tr><td>{snapDay(x.date)}</td><td>{x.label}</td><td>{fmtDay(x.finish / 1440 - 0.01, "long")}</td><td class="r">{Math.round(x.pct)}%</td><td class="r">{money(x.cost, P().currency)}</td><td>{x.comment}</td></tr>}</For></tbody></table></div>
        </Show>
      </Show>
      <Show when={cols[p.kind]}><div class="panel"><h2>{name()}</h2><Table g={g()} empty="No tasks match." /></div></Show>
    </section>
  );
};

/** A snapshot's day (stored as yyyy-mm-dd) in the plan's date format. */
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
