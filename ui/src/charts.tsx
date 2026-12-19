// The charts of the views and dashboards, drawn by the same vector engine as the charts on sheets
// (xchart.tsx): sharp on screen, in print and in PDFs, with the same Format pane. Each chart keeps
// its look per plan (ui.chartLooks, by title), saved from "Format chart"; Copy and PNG give a
// page-wide picture with the title, Datum Plot a one-way copy of the values.
import { tx, monName } from "./i18n";
import { createEffect, createSignal, onCleanup, onMount, JSX, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { call, toast, P, act, backstage, openMenu } from "./store";
import { money, fmtDay, dayDate, dateDay } from "./api";
import { ChartData, ChartDef, Series, XChart, chartCanvas, lookOf, withLook } from "./xchart";
import { ChartPane, chartMenu } from "./sheetcharts";
import { COL, series as palette, themed } from "./palette";

export { COL, setColourSafe } from "./palette";

export type Fmt = "pct" | "money" | "hours" | "num" | "date";
export const fmtv = (v: number, f: Fmt = "num") => f === "date" ? fmtDay(v) : f === "pct" ? `${v.toFixed(1)}%` : f === "money" ? money(v, { ...P().currency, decimals: 0 }) : f === "hours" ? `${Math.round(v).toLocaleString()} h` : (Math.round(v * 100) / 100).toLocaleString();
const FMT: Record<Fmt, string> = { pct: "@pct", money: "@money", hours: "@hours", num: "@num", date: "@day" };

/** One series of a view's chart (the shape the views build with `line` and `bar`). */
export type DS = { type?: "line" | "bar"; colors?: (string | undefined)[]; label?: string; data: unknown[]; borderColor?: string; backgroundColor?: string; borderDash?: number[]; borderWidth?: number; fill?: boolean | string; stack?: string; yAxisID?: string; order?: number; tension?: number; cubicInterpolationMode?: string };
/** A point's value: a number, or the y of an {x, y} point on a time axis. */
const yv = (v: unknown): number | null => (v !== null && typeof v === "object" ? (v as { y: number | null }).y : (v as number | null) ?? null);

export interface ChartProps {
  title: string;
  type: "line" | "bar" | "doughnut" | "pie" | "scatter";
  /** A scatter chart: the x of each point (its value is the series' y there), shown as `xfmt`; and a level target line. */
  xs?: number[];
  xfmt?: Fmt;
  hline?: { at: number; label: string };
  labels: string[];
  datasets: DS[];
  y?: string;
  x?: string;
  fmt?: Fmt;
  max?: number;
  stacked?: boolean;
  horizontal?: boolean;
  marker?: number | null;
  markerLabel?: string;
  /** "fill": as tall as its box (dashboard tiles). */
  size?: "tall" | "short" | "fill";
  /** No title bar (a dashboard tile has its own). */
  bare?: boolean;
  /** The day (since 1970) of each label, for a time axis in Datum Plot. */
  days?: number[];
  extra?: JSX.Element;
  /** More of the chart's own commands, in its ⋯ menu and its right-click menu (Workbook, To Sheet). */
  actions?: { label: string; run: () => void }[];
  /** The chart's own Format (S-curves); `more` opens the Format pane (axes, labels, legend). */
  format?: (more: () => void) => void;
  /** A time axis: x is the day of each point ({x, y} data), ticks at `ticksAt`, named by `tickLabel`. */
  time?: { min: number; max: number; ticksAt: number[]; tickLabel: (i: number) => string; rotate?: boolean };
  /** A second value axis on the right (datasets with yAxisID "y2"): its title and top. */
  y2?: string;
  y2max?: number;
  /** The status line's text when the axis is a time axis. */
  markerText?: string;
  legend?: "top" | "bottom";
  /** The last value at the end of each line (default on). */
  ends?: boolean;
  /** A line under the title (data date and progress), and the title centred, as in a report. */
  subtitle?: string;
  center?: boolean;
  /** Bar corners (px) and line smoothing (0 straight). */
  radius?: number;
  tension?: number;
  /** A shaded band of the value axis: a target zone (an index of 0.95–1.05). */
  band?: [number, number];
}

/** Month names under a date axis: "Nov 26", "Dec", "Jan 27" (the year at the first month and where it changes). */
const monthOf = (d: number, year: number | null) => { const x = dayDate(d), y = x.getFullYear(); return `${monName(x.getMonth())}${y !== year ? ` ${String(y % 100).padStart(2, "0")}` : ""}`; };
/** A date axis of periods named by month: the first period of each month carries the month's name. */
export const monthTicks = (days: number[]): string[] | undefined => {
  if (days.length < 5) return undefined;
  let year: number | null = null, mon = -1;
  return days.map(d => { const x = dayDate(d); if (x.getMonth() === mon && x.getFullYear() === year) return ""; const t = monthOf(d, year); mon = x.getMonth(); year = x.getFullYear(); return t; });
};
/** The first day of each month inside a time axis, as ticks named by month. */
const monthAxis = (t: NonNullable<ChartProps["time"]>): NonNullable<ChartProps["time"]> => {
  const at: number[] = [], names: string[] = []; let year: number | null = null;
  for (let x = dayDate(t.min), k = 0; k < 400; k++) { const d0 = dateDay(new Date(x.getFullYear(), x.getMonth() + k, 1)); if (d0 > t.max) break; if (d0 < t.min) continue; names.push(monthOf(d0, year)); year = dayDate(d0).getFullYear(); at.push(d0); }
  return at.length >= 2 ? { ...t, ticksAt: at, tickLabel: i => names[i] ?? "" } : t;
};

/** The chart a view describes, as the vector engine draws it (with the plan's saved look over it). */
const toChart = (p: ChartProps, w: number, h: number, doc = false): { c: ChartDef; d: ChartData } => {
  const round = p.type === "doughnut" || p.type === "pie", sc = p.type === "scatter", isLine = (d: DS) => d.type === "line" || (!d.type && p.type === "line");
  const fmt = FMT[p.fmt ?? "num"], pal = palette();
  const series: Series[] = p.datasets.map(ds => ({
    name: tx(ds.label ?? ""), vals: "", kind: round || sc ? "" : isLine(ds) ? "line" : "column", y2: ds.yAxisID === "y2",
    color: (isLine(ds) ? ds.borderColor : ds.backgroundColor) || ds.borderColor || "", width: isLine(ds) && !sc ? (ds.borderWidth ?? 2) * (doc ? 1.15 : 1) : 0,
    dash: ds.borderDash?.length ? "dash" : "", marker: sc ? "circle" : "none", smooth: (ds.tension ?? p.tension) !== 0, fill: !!ds.fill, colors: round ? p.labels.map((_, i) => pal[i % pal.length]) : undefined,
    pts: ds.colors?.flatMap((color, i) => (color ? [{ i, color }] : [])),
  }));
  const hasLine = p.datasets.some(isLine), mk = p.marker;
  const c0: ChartDef = {
    id: 0, cell: "", w, h, kind: round || sc ? p.type : p.horizontal ? "bar" : p.type === "line" && p.datasets.every(isLine) ? "line" : "column", stack: p.stacked ? "stacked" : "", cats: "", series,
    title: doc ? p.title : "", subtitle: doc ? p.subtitle : undefined, legend: round ? "right" : p.legend ?? "top", font: doc ? 13 : 11, gap: p.horizontal ? 45 : 60, radius: p.radius ?? 2,
    x: { title: p.x && tx(p.x), fmt: sc && p.xfmt ? FMT[p.xfmt] : undefined }, hline: p.hline, y: { title: p.y && tx(p.y), fmt, max: p.max ?? null, grid: true }, y2: p.y2 ? { title: tx(p.y2), fmt, min: 0, max: p.y2max ?? null } : {},
    ends: p.ends !== false && hasLine && !p.horizontal, time: p.time, quiet: true, band: p.band,
    marker: mk !== null && mk !== undefined && mk >= 0 ? { at: mk, label: p.markerText ?? `${tx(p.markerLabel ?? "Data date")}${!p.time && p.labels[mk] ? ` ${p.labels[mk]}` : ""}` } : null,
  };
  const looks = (P()?.ui as { chartLooks?: Record<string, Partial<ChartDef>> } | undefined)?.chartLooks;
  const c1 = withLook(c0, looks?.[p.title], true);
  // Dates under the plot read as months, level, never slanted (a data table keeps the periods).
  const c: ChartDef = c1.table || round || sc || p.horizontal ? c1 : c1.time ? { ...c1, time: c1.time.rotate ? c1.time : monthAxis(c1.time) } : p.days?.length === p.labels.length ? { ...c1, ticks: monthTicks(p.days) } : c1;
  const d: ChartData = {
    cats: p.labels, xs: sc ? p.xs ?? [] : p.days ?? [], cat_fmt: "", names: p.datasets.map(x => tx(x.label ?? "")), fmts: [],
    vals: p.datasets.map(ds => ds.data.map(yv)),
    sx: p.time ? p.datasets.map(ds => ds.data.map(q => (q && typeof q === "object" ? (q as { x: number }).x : null))) : undefined,
    tips: p.time ? p.datasets.map(ds => ds.data.map(q => (q && typeof q === "object" ? (q as { t?: string }).t : undefined))) : undefined,
  };
  return { c, d };
};

/** The chart whose Format pane is open (its title), and its props; and the part it formats. */
const [formatting, setFormatting] = createSignal<ChartProps | null>(null);
const [fmtPart, setFmtPart] = createSignal("");
const looks = () => ((P()?.ui as { chartLooks?: Record<string, Partial<ChartDef>> } | undefined)?.chartLooks ?? {});
const saveLook = (title: string, nc: ChartDef | null) => { const l = { ...looks() }; if (nc) l[title] = lookOf(nc); else delete l[title]; return act({ Ui: { key: "chartLooks", value: l } }); };
const partOf = (e: Event) => ((e.target as Element).closest?.("[data-part]")?.getAttribute("data-part") ?? "area");

export const ChartBox = (p: ChartProps) => {
  let box!: HTMLDivElement;
  const [size, setSize] = createSignal<[number, number]>([600, 300]);
  /** Nothing to draw: no periods, or no values at all. Zero is a value (no slip, nothing late), except on
   *  a chart of money or hours, where all zeros means no costs or hours yet, and a pie (no shares). */
  const zeroEmpty = () => p.fmt === "money" || p.fmt === "hours" || p.type === "pie" || p.type === "doughnut";
  const empty = () => !p.labels.length && !p.time && !p.xs?.length || p.datasets.every(d => d.data.every(v => { const y = yv(v); return y === null || y === undefined || (!y && zeroEmpty()); }));
  const ro = new ResizeObserver(() => { const r = box.getBoundingClientRect(); if (r.width > 0 && r.height > 0) setSize([Math.floor(r.width), Math.floor(r.height)]); });
  onMount(() => { ro.observe(box); const r = box.getBoundingClientRect(); if (r.width > 0) setSize([Math.floor(r.width), Math.floor(Math.max(r.height, 200))]); });
  onCleanup(() => ro.disconnect());
  /** The chart drawn for a document: page-wide (960 × 470 px plus its title) at three times the sharpness, light colours. */
  const picture = async (): Promise<HTMLCanvasElement | null> => {
    const W = 960, H = (p.type === "doughnut" || p.type === "pie" ? 420 : 470) + (p.subtitle ? 62 : 40);
    const { c, d } = toChart(p, W, H, true);
    return chartCanvas({ ...c, w: W, h: H }, d, 3).catch(() => null);
  };
  const save = async () => {
    const pic = await picture();
    if (!pic) return;
    const { pngAt } = await import("./picture");
    const path = await call<string | null>("save_file", { name: `${p.title}.png`, data: pngAt(pic, 16) });
    if (path) toast(`Saved ${path}`, true);
  };
  /** A one-way copy of the values in Datum Plot: changes there never come back. */
  const toPlot = async () => {
    const units = p.fmt === "pct" ? "%" : p.fmt === "money" ? P().currency.code : p.fmt === "hours" ? "h" : "";
    // On a time axis every series is put on the chart's days: a point at a day, a period's bar at the day it ends.
    const ds0 = p.days ?? [];
    const onDays = (d: unknown[]) => ds0.map((day, j) => { const pt = (d as { x: number; y: number | null }[]).find(q => q.x <= day && (j === 0 ? q.x >= day : q.x > ds0[j - 1])); return pt ? pt.y : null; });
    const series = p.datasets.map(d => ({ name: String(d.label ?? ""), values: (p.time ? onDays(d.data) : d.data.map(yv)).map(v => (v === null || v === undefined ? null : +v)), color: String(d.borderColor && (d.type === "line" || p.type === "line") ? d.borderColor : d.backgroundColor ?? d.borderColor ?? ""), line: d.type === "line" || p.type === "line" }));
    const msg = await call<string>("open_in_plot", { chart: { title: p.title, y: p.y ?? "", units, labels: p.time ? ds0.map(d => fmtDay(d)) : p.labels, days: ds0, series } });
    if (msg) toast(msg, true);
  };
  const docChart = () => { const W = 960, H = (p.type === "doughnut" || p.type === "pie" ? 420 : 470) + (p.subtitle ? 62 : 40); const r = toChart(p, W, H, true); return { c: { ...r.c, w: W, h: H }, d: r.d }; };
  const menu = (e: MouseEvent) => {
    e.preventDefault(); e.stopPropagation();
    const [w, h] = size(), { c, d } = toChart(p, w, h), part = partOf(e), pic = docChart();
    chartMenu(e, { c, d, part, set: nc => saveLook(p.title, nc), format: pt => { setFmtPart(pt === "area" ? "" : pt); setFormatting(p); }, reset: () => saveLook(p.title, null),
      copy: async () => { const cv = await picture(); if (cv) (await import("./picture")).copyCanvas(cv, p.title, 16); }, pic: { ...pic, name: p.title },
      extra: [...(p.actions ?? []).map(a => ({ label: a.label, run: a.run })), { label: "Open in Datum Plot", icon: "chart", run: toPlot }] });
  };
  const pane = () => { setFmtPart(""); setFormatting(p); };
  const copy = async () => { const pic = await picture(); if (pic) (await import("./picture")).copyCanvas(pic, p.title, 16); };
  /** The chart's commands in one menu (the same as its right-click menu's last part). */
  const more = (e: MouseEvent) => openMenu(e, [
    { label: "Format Chart…", icon: "style", run: () => (p.format ? p.format(pane) : pane()) },
    ...(p.actions ?? []).map(a => ({ label: a.label, run: a.run })), "-",
    { label: "Copy as Picture", icon: "copy", run: copy }, { label: "Save as PNG…", icon: "savepic", run: save }, { label: "Open in Datum Plot", icon: "chart", run: toPlot }]);
  return (
    <div class="chartbox" data-marker={p.marker ?? ""} classList={{ tall: p.size === "tall", short: p.size === "short", grow: p.size === "fill", bare: p.bare }}>
      <Show when={!p.bare}><header classList={{ center: p.center }}><h3>{p.title}<Show when={p.subtitle}><small>{p.subtitle}</small></Show></h3>{p.extra}
        <button class="chmore" onClick={more} title="Format, copy or save this chart (also on its right-click menu)" aria-label="Chart menu">⋯</button></header></Show>
      <div class="cv" ref={box} classList={{ blank: empty() }} onContextMenu={menu} onDblClick={e => { const pt = partOf(e); setFmtPart(pt === "area" ? "" : pt); setFormatting(p); }}>{(() => { const [w, h] = size(); const { c, d } = toChart(p, w, h); return <XChart c={c} d={d} w={w} h={h} />; }) as unknown as JSX.Element}</div>
      <Show when={empty()}><p class="nodata">{p.fmt === "money" ? "No costs in this plan yet." : p.fmt === "hours" ? "No hours assigned yet." : "No data yet."}</p></Show>
    </div>
  );
};

/** The Format pane of a view's chart: its look is saved with the plan, by the chart's title. */
export const ChartFormat = () => (void createEffect(() => { if (backstage()) setFormatting(null); }), <Show when={formatting()}>{q => <Portal><FormatHost p={q()} /></Portal>}</Show>);
const FormatHost = (x: { p: ChartProps }) => {
  const cur = () => toChart(x.p, 600, 300);
  return <div class="chartpane-fixed"><ChartPane chart={cur().c} data={cur().d} set={nc => saveLook(x.p.title, nc)} close={() => setFormatting(null)} view reset={() => saveLook(x.p.title, null)} part={fmtPart()} /></div>;
};

/** Line dataset helpers: `fill` adds a soft fill under the line. */
export const line = (label: string, data: (number | null)[], color: string, dash?: number[], fill = false): DS =>
  ({ type: "line", label, data, borderColor: color, backgroundColor: color, borderDash: dash, borderWidth: 2, fill });
export const bar = (label: string, data: (number | null)[], color: string, stack?: string): DS =>
  ({ type: "bar", label, data, backgroundColor: color, borderColor: color, stack });

/** A sparkline: the values as a thin line in the accent colour, the last one marked (a KPI card's trend). */
export const Spark = (p: { v: (number | null)[]; color?: string }) => {
  const W = 120, H = 28, pts = () => { const v = p.v, f = v.filter((x): x is number => x !== null), lo = Math.min(...f), hi = Math.max(...f), k = hi > lo ? (H - 4) / (hi - lo) : 0;
    return v.map((x, i) => (x === null ? null : [(i / Math.max(1, v.length - 1)) * W, H - 2 - (x - lo) * k] as [number, number])); };
  const col = () => themed(p.color ?? COL.blue), last = () => [...pts()].reverse().find(Boolean);
  return <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden="true"><path d={pts().map((q, i) => (q ? `${i && pts()[i - 1] ? "L" : "M"}${q[0]} ${q[1]}` : "")).join("")} fill="none" style={{ stroke: col() }} stroke-width="1.5" vector-effect="non-scaling-stroke" />
    <Show when={last()}>{q => <circle cx={q()[0]} cy={q()[1]} r="2.2" style={{ fill: col() }} />}</Show></svg>;
};
