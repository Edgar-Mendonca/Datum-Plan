// Charts drawn as vectors (SVG), with the controls of a spreadsheet's charts: kinds and stacking,
// combined series on a secondary axis, titles, axis bounds, steps and number formats, gridlines,
// legend, data labels, colours, lines, markers, smooth lines and linear trend lines. Sharp on
// screen, in print and in PDFs. The data comes from the engine (`sheet::chart_data`).
import { monName } from "./i18n";
import { JSX, Show, createSignal } from "solid-js";
import { render } from "solid-js/web";
import { P } from "./store";
import { money, fmtDay } from "./api";
import { PALETTE, themed, inkFor } from "./palette";
import { SPECIAL, ShapeChart } from "./xshape";
export { PALETTE };

export type Axis = { title?: string; min?: number | null; max?: number | null; major?: number | null; fmt?: string; grid?: boolean; hide?: boolean; angle?: number | null; every?: number };
export type Series = { name: string; vals: string; kind?: string; y2?: boolean; color?: string; width?: number; dash?: string; marker?: string; smooth?: boolean; labels?: boolean; trend?: string; period?: number; hide?: boolean; pts?: { i: number; color: string }[]; lpos?: string; lwhat?: string;
  /** In the window only: a soft fill under a line, and a pie's own slice colours. */
  fill?: boolean; colors?: string[] };
export type ChartDef = { id: number; cell: string; w: number; h: number; kind: string; stack?: string; cats: string; series: Series[]; title?: string; legend?: string; labels?: boolean; font?: number; x?: Axis; y?: Axis; y2?: Axis; bg?: string; plot?: string; gap?: number; skip?: number[]; table?: boolean; empty?: string; dx?: number; dy?: number; bins?: number; totals?: number[];
  /** In the window's views only: a subtitle, the status date's line, the last value at each line's end,
   *  rounded bars, a time axis (x by date, ticks named), and no "no data" text. */
  subtitle?: string; marker?: { at: number; label: string } | null; ends?: boolean; radius?: number; quiet?: boolean;
  /** In the window's views only: a shaded band of the value axis (a target zone, such as an index of 0.95–1.05). */
  band?: [number, number] | null;
  time?: { min: number; max: number; ticksAt: number[]; tickLabel: (i: number) => string; rotate?: boolean };
  /** The text under each category on the axis ("" for none: months on a weekly axis); tooltips keep the category's name. */
  ticks?: string[];
  /** A dashed level line at a value of the primary axis (a target), with its label. */
  hline?: { at: number; label: string } };
export type ChartData = { cats: string[]; xs: (number | null)[]; cat_fmt: string; names: string[]; vals: (number | null)[][]; fmts: string[];
  /** On a time axis: each series' own x (days), and the text of each point's tooltip. */
  sx?: (number | null)[][]; tips?: (string | undefined)[][];
  /** From the engine: a special kind's layout, and each series' trendline as points (x: category place or scatter x). */
  shape?: { steps?: [number, number, number][]; boxes?: number[][]; outliers?: number[][]; share?: number[]; rects?: number[][] }; trend?: [number, number][][] };

export const KINDS: [string, string][] = [["column", "Column"], ["bar", "Bar"], ["line", "Line"], ["area", "Area"], ["scatter", "Scatter (X Y)"], ["pie", "Pie"], ["doughnut", "Doughnut"],
  ["waterfall", "Waterfall"], ["pareto", "Pareto"], ["histogram", "Histogram"], ["box", "Box and Whisker"], ["funnel", "Funnel"], ["treemap", "Treemap"]];
const FONT = "'IBM Plex Sans', 'Segoe UI', sans-serif";

let mctx: CanvasRenderingContext2D | null | undefined;
export const tw = (t: string, px: number, bold = false) => { if (mctx === undefined) mctx = document.createElement("canvas").getContext("2d"); if (!mctx) return t.length * px * 0.55; mctx.font = `${bold ? 600 : 400} ${px}px ${FONT}`; return mctx.measureText(t).width; };

// ---------- number formats (the common spreadsheet codes) ----------
const MONTH = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/** A spreadsheet date serial (days since 30-Dec-1899) as a date. */
const serialDate = (v: number) => new Date(Date.UTC(1899, 11, 30) + Math.round(v) * 864e5);
export const isDateFmt = (f: string) => /(^|[^"\\])[dmy]/i.test(f.replace(/"[^"]*"/g, "")) && !/[0#]/.test(f.replace(/"[^"]*"/g, ""));
/** A number written with a spreadsheet format code: 0, 0.0, #,##0, 0%, 0.0%, $#,##0, dd-mmm-yy, mmm-yy… ("" = a tidy general format). */
export const fmtNum = (v: number, code = ""): string => {
  if (!isFinite(v)) return "";
  // The window's own report formats: a % already in percent, money, hours, a day since 1970, a plain number.
  if (code.startsWith("@")) return code === "@pct" ? `${v.toFixed(1)}%` : code === "@pct0" ? `${Math.round(v)}%` : code === "@money" ? money(v, { ...P().currency, decimals: 0 }) : code === "@hours" ? `${Math.round(v).toLocaleString()} h` : code === "@day" ? fmtDay(v) : (Math.round(v * 100) / 100).toLocaleString();
  const f = code.split(";")[0].trim();
  if (!f || f.toLowerCase() === "general") { const a = Math.abs(v); const d = a >= 1000 ? 0 : a >= 10 ? 1 : a >= 1 ? 2 : 3; return (+v.toFixed(d)).toLocaleString("en-GB", { maximumFractionDigits: d }); }
  if (isDateFmt(f)) {
    const t = serialDate(v), y = t.getUTCFullYear(), m = t.getUTCMonth(), d = t.getUTCDate();
    return f.replace(/"([^"]*)"|\\(.)|yyyy|yy|mmmm|mmm|mm|m|dd|d/gi, (x, q, e) => q ?? e ?? ({ yyyy: String(y), yy: String(y).slice(2), mmmm: MONTH[m], mmm: monName(m), mm: String(m + 1).padStart(2, "0"), m: String(m + 1), dd: String(d).padStart(2, "0"), d: String(d) } as Record<string, string>)[x.toLowerCase()] ?? x);
  }
  const lit = (s: string) => s.replace(/"([^"]*)"/g, "$1").replace(/\\(.)/g, "$1").replace(/[_*]./g, "");
  const i0 = f.search(/[0#?]/), i1 = Math.max(f.lastIndexOf("0"), f.lastIndexOf("#"), f.lastIndexOf("?"));
  if (i0 < 0) return lit(f);
  const body = f.slice(i0, i1 + 1), pre = lit(f.slice(0, i0)), post = f.slice(i1 + 1), pct = post.replace(/"[^"]*"/g, "").includes("%") ? 100 : 1;
  const dec = body.includes(".") ? body.split(".")[1].replace(/[^0#?]/g, "").length : 0;
  const x = Math.abs(v * pct), s = body.includes(",") ? x.toLocaleString("en-GB", { minimumFractionDigits: dec, maximumFractionDigits: dec }) : x.toFixed(dec);
  return `${v < 0 ? "-" : ""}${pre}${s}${lit(post)}`;
};

// ---------- scales ----------
const niceStep = (span: number, n: number) => { const raw = span / Math.max(1, n), mag = 10 ** Math.floor(Math.log10(raw || 1)), f = raw / mag; return (f <= 1 ? 1 : f <= 2 ? 2 : f <= 2.5 ? 2.5 : f <= 5 ? 5 : 10) * mag; };
/** Bounds and step of a value axis: the user's where given, otherwise as a spreadsheet picks them
 *  (zero included unless all values sit high above it). */
export const scale = (lo: number, hi: number, a: Axis | undefined, room: number, zero: boolean, most = 10) => {
  if (!isFinite(lo) || !isFinite(hi)) { lo = 0; hi = 1; }
  if (zero || lo > 0 && (hi - lo) / hi > 1 / 6) lo = Math.min(lo, 0);
  if (zero && hi < 0) hi = 0;
  const min0 = a?.min ?? null, max0 = a?.max ?? null;
  let mn = min0 ?? lo, mx = max0 ?? hi;
  if (mx <= mn) mx = mn + (mn === 0 ? 1 : Math.abs(mn) * 0.1);
  const step = a?.major && a.major > 0 ? a.major : niceStep(mx - mn, Math.max(2, Math.min(most, Math.floor(room / 42))));
  if (min0 === null) mn = Math.floor(mn / step + 1e-9) * step;
  if (max0 === null) mx = Math.ceil(mx / step - 1e-9) * step;
  if (mx <= mn) mx = mn + step;
  const ticks: number[] = []; for (let t = mn, k = 0; t <= mx + step * 1e-6 && k < 200; t = mn + step * ++k) ticks.push(+t.toFixed(12));
  return { mn, mx, ticks };
};

const dashOf = (d?: string, w = 2) => (d === "dash" ? `${w * 3.5} ${w * 2}` : d === "dot" ? `${w} ${w * 1.6}` : undefined);
/** A smooth path through points (Catmull-Rom as cubic Béziers); breaks at gaps. */
const pathOf = (pts: ([number, number] | null)[], smooth: boolean) => {
  let d = "", run: [number, number][] = [];
  const flush = () => {
    if (!run.length) return;
    d += `M${run[0][0]} ${run[0][1]}`;
    for (let i = 1; i < run.length; i++) {
      if (!smooth || run.length < 3) { d += `L${run[i][0]} ${run[i][1]}`; continue; }
      const p0 = run[i - 2] ?? run[i - 1], p1 = run[i - 1], p2 = run[i], p3 = run[i + 1] ?? p2, t = 6;
      d += `C${p1[0] + (p2[0] - p0[0]) / t} ${p1[1] + (p2[1] - p0[1]) / t} ${p2[0] - (p3[0] - p1[0]) / t} ${p2[1] - (p3[1] - p1[1]) / t} ${p2[0]} ${p2[1]}`;
    }
    run = [];
  };
  for (const p of pts) { if (p) run.push(p); else flush(); }
  flush();
  return d;
};
const Marker = (p: { x: number; y: number; kind: string; c: string; r: number }) => {
  const { x, y, r } = p, st = { fill: p.c, stroke: BG };
  if (p.kind === "square") return <rect x={x - r} y={y - r} width={r * 2} height={r * 2} style={st} stroke-width=".8" />;
  if (p.kind === "diamond") return <path d={`M${x} ${y - r * 1.25}L${x + r * 1.25} ${y}L${x} ${y + r * 1.25}L${x - r * 1.25} ${y}Z`} style={st} stroke-width=".8" />;
  if (p.kind === "triangle") return <path d={`M${x} ${y - r * 1.2}L${x + r * 1.15} ${y + r * 0.9}L${x - r * 1.15} ${y + r * 0.9}Z`} style={st} stroke-width=".8" />;
  return <circle cx={x} cy={y} r={r} style={st} stroke-width=".8" />;
};

/** The colour of series `i` (its own, or the palette's). */
export const colorOf = (c: ChartDef, i: number) => c.series[i]?.color || PALETTE[i % PALETTE.length];
/** The kind a series is drawn as: its own in a column, line or area chart (a combined chart), else the chart's. */
export const kindOf = (c: ChartDef, i: number) => (["bar", "scatter", "pie", "doughnut"].includes(c.kind) ? c.kind : c.series[i]?.kind || c.kind);

// Colours that follow the theme inside the window (CSS variables) and stay light in pictures and print.
const INK = "var(--ch-ink, #3A4553)", TITLE = "var(--ch-title, #1B2733)", GRID = "var(--ch-grid, #E3E7EC)", AXIS = "var(--ch-axis, #8D99A8)", BG = "var(--ch-bg, #FFFFFF)", SUB = "var(--ch-sub, #5B6573)", LINE = "var(--ch-line, #D3D7D6)";
let gid = 0;

/** A label cut to `w` px with an ellipsis (the whole name is in the tooltip). */
const clip = (t: string, w: number, px: number) => { if (tw(t, px) <= w + 0.5) return t; let k = t.length; while (k > 1 && tw(t.slice(0, k) + "…", px) > w) k--; return t.slice(0, k).trimEnd() + "…"; };

/** The parts of a chart a click selects (`data-part`): its area, plot, title, legend, axes and series. */
export const partName = (c: ChartDef, part: string, names?: string[]): string => part === "title" ? "Chart Title" : part === "legend" ? "Legend" : part === "plot" ? "Plot Area" : part === "x" ? (c.kind === "bar" ? "Vertical (Category) Axis" : "Horizontal (Category) Axis")
  : part === "y" ? (c.kind === "bar" ? "Horizontal (Value) Axis" : "Vertical (Value) Axis") : part === "y2" ? "Secondary Vertical (Value) Axis" : part.startsWith("s") ? `Series “${names?.[+part.slice(1)] || c.series[+part.slice(1)]?.name || `Series ${+part.slice(1) + 1}`}”`
  : part.startsWith("p") ? `Data Point ${+part.split(":")[1] + 1} of ${partName(c, `s${part.slice(1).split(":")[0]}`, names)}` : "Chart Area";
type Tip = { head: string; rows: { col: string; name: string; val: string }[]; guide?: number; band?: [number, number, number, number]; dots?: [number, number, string][] };

/** A chart as SVG at `w` × `h` px. In the window (`hover`, the default) moving over it shows the
 *  values at that place, and `sel` outlines the selected part. */
export const XChart = (p: { c: ChartDef; d?: ChartData; w: number; h: number; hover?: boolean; sel?: string }): JSX.Element => {
  if (SPECIAL.includes(p.c.kind)) return ShapeChart(p);
  // The chart's filter: hidden series and skipped categories are left out (colours stay with their series).
  const d0 = p.d ?? { cats: [], xs: [], cat_fmt: "", names: [], vals: [], fmts: [] }, keep = p.c.series.map((_, i) => i).filter(i => !p.c.series[i].hide);
  const skip = new Set(p.c.skip ?? []), cut = <T,>(a: T[] | undefined) => (skip.size && a ? a.filter((_, j) => !skip.has(j)) : a);
  const c: ChartDef = { ...p.c, series: keep.map(i => ({ ...p.c.series[i], color: themed(colorOf(p.c, i)), colors: p.c.series[i].colors?.map(themed) })) };
  /** A view's chart (dashboards, reports): the calm look, y gridlines only, at most six ticks, level labels. */
  const view = !!p.c.quiet;
  const n0 = Math.max(d0.cats.length, ...d0.vals.map(v => v.length), 0), jmap = Array.from({ length: n0 }, (_, j) => j).filter(j => !skip.has(j)), jo = (j: number) => jmap[j] ?? j;
  const z0 = p.c.empty === "zero" && !p.c.time;
  const d: ChartData = { ...d0, cats: cut(d0.cats)!, xs: cut(d0.xs)!, names: keep.map(i => d0.names[i]), fmts: keep.map(i => d0.fmts[i]), vals: keep.map(i => cut((d0.vals[i] ?? []).map(v => (v === null && z0 ? 0 : v)))!),
    sx: d0.sx && keep.map(i => cut(d0.sx![i] ?? [])!), tips: d0.tips && keep.map(i => cut(d0.tips![i] ?? [])!), trend: d0.trend && keep.map(i => d0.trend![i] ?? []) };
  const sp = (i: number) => `s${keep[i]}`;
  const fs = c.font || 11, W = p.w, H = p.h;
  const time = c.time, sxOf = (i: number, j: number) => (time ? d.sx?.[i]?.[j] ?? d.xs[j] ?? null : null);
  const n = Math.max(d.cats.length, ...d.vals.map(v => v.length), 0);
  const names = c.series.map((s, i) => d.names[i] || s.name || `Series ${i + 1}`);
  const pie = c.kind === "pie" || c.kind === "doughnut", horiz = c.kind === "bar", scatter = c.kind === "scatter";
  const els: JSX.Element[] = [];
  /** Each part's box (for the selection outline) and each series' points (for its handles). */
  const box: Record<string, [number, number, number, number]> = { area: [0, 0, W, H] }, spts: [number, number][][] = c.series.map(() => []), pbox: Record<string, [number, number, number, number]> = {};
  const hit = (part: string, b: [number, number, number, number]) => { box[part] = b; return <rect data-part={part} x={b[0]} y={b[1]} width={Math.max(0, b[2])} height={Math.max(0, b[3])} fill="transparent" />; };
  const [hv, setHv] = createSignal<[number, number] | null>(null);
  let tipAt: (mx: number, my: number) => Tip | null = () => null;
  const text = (x: number, y: number, t: string, o: { size?: number; anchor?: string; bold?: boolean; color?: string; rot?: number; base?: string } = {}) =>
    <text pointer-events="none" x={x} y={y} font-size={String(o.size ?? fs)} font-family={FONT} font-weight={o.bold ? "600" : "400"} style={{ fill: o.color ?? INK }} text-anchor={(o.anchor ?? "start") as "start" | "middle" | "end"} dominant-baseline={(o.base ?? "middle") as "middle" | "hanging"} transform={o.rot ? `rotate(${o.rot} ${x} ${y})` : undefined}>{t}</text>;
  // Title (and subtitle) and legend take their room first.
  let top = 8, bottom = H - 8, left = 8, right = W - 8;
  if (c.title) { const tw0 = tw(c.title, fs * 1.35, true); els.push(text(W / 2, top + fs * 0.8, c.title, { size: fs * 1.35, bold: true, anchor: "middle", color: TITLE })); els.push(hit("title", [W / 2 - tw0 / 2 - 5, top + fs * 0.8 - fs * 0.95, tw0 + 10, fs * 1.9])); top += fs * 1.35 + 8; }
  if (c.subtitle) { els.push(text(W / 2, top + fs * 0.6, c.subtitle, { size: fs * 1.02, anchor: "middle", color: SUB })); top += fs * 1.3 + 4; }
  if (c.title || c.subtitle) top += 4;
  const legend = c.legend || (pie ? "right" : "bottom");
  const items = pie ? d.cats.map((t, i) => [t, c.series[0]?.colors?.[i] ?? themed(PALETTE[i % PALETTE.length]), "column"] as const) : names.map((t, i) => [t, colorOf(c, i), kindOf(c, i)] as const);
  if (legend !== "none" && items.length) {
    const sw = fs * 1.6, gap = fs * 1.2, iw = items.map(([t]) => sw + 5 + tw(t, fs)), lh = fs * 1.6;
    const sym = (x: number, y: number, col: string, k: string, i: number) => (k === "scatter" && c.series[i]?.marker && !c.series[i]?.width ? <circle cx={x + sw / 2} cy={y} r={fs * 0.32} style={{ fill: col }} />
      : k === "line" || k === "scatter"
      ? <line x1={x} x2={x + sw} y1={y} y2={y} style={{ stroke: col }} stroke-width={Math.min(3, c.series[i]?.width || 2.25)} stroke-dasharray={dashOf(c.series[i]?.dash, 1.5)} stroke-linecap="round" />
      : <rect class="lsw" x={x + sw * 0.2} y={y - fs * 0.4} width={sw * 0.6} height={fs * 0.8} style={{ fill: col }} rx={view ? 0 : 1.5} />);
    if (legend === "right" || legend === "left") {
      const lw = Math.min(W * 0.4, Math.max(...iw) + 8), x0 = legend === "right" ? right - lw : left, y0 = (top + bottom) / 2 - items.length * lh / 2;
      items.forEach(([t, col, k], i) => { const y = y0 + i * lh + lh / 2; els.push(sym(x0, y, col, k, i)); els.push(text(x0 + sw + 5, y, t)); });
      els.push(hit("legend", [x0 - 3, y0 - 2, lw + 2, items.length * lh + 4]));
      if (legend === "right") right -= lw + 8; else left += lw + 8;
    } else {
      const rows: number[][] = [[]]; let x = 0; const avail = right - left;
      iw.forEach((w, i) => { if (x + w > avail && rows[rows.length - 1].length) { rows.push([]); x = 0; } rows[rows.length - 1].push(i); x += w + gap; });
      const lhTot = rows.length * lh, y0 = legend === "top" ? top : bottom - lhTot;
      let lx0 = Infinity, lx1 = -Infinity;
      rows.forEach((r, ri) => { const rw = r.reduce((a, i) => a + iw[i] + gap, -gap); let xx = view && legend === "top" ? left : left + (avail - rw) / 2; lx0 = Math.min(lx0, xx); lx1 = Math.max(lx1, xx + rw); for (const i of r) { const y = y0 + ri * lh + lh / 2; els.push(sym(xx, y, items[i][1], items[i][2], i)); els.push(text(xx + sw + 5, y, items[i][0])); xx += iw[i] + gap; } });
      els.push(hit("legend", [lx0 - 4, y0 - 1, lx1 - lx0 + 8, lhTot + 2]));
      if (legend === "top") top += lhTot + (view ? 12 : 6); else bottom -= lhTot + 6;
    }
  }
  const bg = <rect data-part="area" x="0" y="0" width={W} height={H} style={{ fill: c.bg || BG }} />;
  const shell = (body: JSX.Element) => {
    let svg!: SVGSVGElement;
    const at = (e: MouseEvent): [number, number] => { const r = svg.getBoundingClientRect(); return [(e.clientX - r.left) * W / (r.width || W), (e.clientY - r.top) * H / (r.height || H)]; };
    return (
      <svg ref={svg} width={W} height={H} viewBox={`0 0 ${W} ${H}`} xmlns="http://www.w3.org/2000/svg" style={{ display: "block", "user-select": "none", "-webkit-user-select": "none", ...inkFor(c.bg) }}
        onMouseMove={p.hover === false ? undefined : e => setHv(at(e))} onMouseLeave={() => setHv(null)}>
        {body}
        {(() => (p.sel ? selection(p.sel) : null)) as unknown as JSX.Element}
        {p.hover === false ? null : (() => { const m = hv(); const t = m && tipAt(m[0], m[1]); return t ? tipBox(t, m![0], m![1]) : null; }) as unknown as JSX.Element}
      </svg>
    );
  };
  // The selected part: a dashed frame with corner handles, or a handle on each point of a series.
  const selection = (part: string) => {
    const SEL = "var(--blue, #2F6FCF)";
    if (part.startsWith("p")) { const b = pbox[part.slice(1)]; return b ? <g pointer-events="none"><rect x={b[0] - 2} y={b[1] - 2} width={b[2] + 4} height={b[3] + 4} fill="none" stroke={SEL} stroke-width="1.4" />{[[b[0] - 2, b[1] - 2], [b[0] + b[2] + 2, b[1] - 2], [b[0] - 2, b[1] + b[3] + 2], [b[0] + b[2] + 2, b[1] + b[3] + 2]].map(([a, b2]) => <rect x={a - 2.5} y={b2 - 2.5} width="5" height="5" fill="#fff" stroke={SEL} stroke-width="1.2" />)}</g> : null; }
    if (part.startsWith("s")) return <g pointer-events="none">{(spts[keep.indexOf(+part.slice(1))] ?? []).slice(0, 400).map(([x, y]) => <rect x={x - 3} y={y - 3} width="6" height="6" fill="#fff" stroke={SEL} stroke-width="1.2" />)}</g>;
    const b = box[part]; if (!b) return null;
    const [x, y, w, h] = part === "area" ? [1, 1, W - 2, H - 2] : b;
    return <g pointer-events="none"><rect x={x} y={y} width={w} height={h} fill="none" stroke={SEL} stroke-width="1.2" stroke-dasharray={part === "area" ? undefined : "4 3"} />
      {[[x, y], [x + w, y], [x, y + h], [x + w, y + h]].map(([a, b2]) => <rect x={a - 3} y={b2 - 3} width="6" height="6" fill="#fff" stroke={SEL} stroke-width="1.2" />)}</g>;
  };
  // The values at the pointer: a box with the place's name and each series' value, in its colour.
  const tipBox = (t: Tip, mx: number, my: number) => {
    const f = Math.max(10.5, fs * 0.95), pad = 8, lh = f * 1.5, rows = t.rows.slice(0, 14);
    const w = Math.max(t.head ? tw(t.head, f, true) : 0, ...rows.map(r => 16 + tw(r.name, f) + 14 + tw(r.val, f, true))) + pad * 2;
    const ht = pad * 2 + lh * (rows.length + (t.head ? 1 : 0)) - f * 0.3;
    let x = mx + 16; if (x + w > W - 2) x = mx - 16 - w; x = Math.max(2, x);
    const y = Math.max(2, Math.min(H - ht - 2, my - ht / 2));
    return <g pointer-events="none">
      {t.band ? <rect x={t.band[0]} y={t.band[1]} width={t.band[2]} height={t.band[3]} style={{ fill: INK }} opacity=".07" /> : null}
      {t.guide !== undefined ? <line x1={t.guide} x2={t.guide} y1={box.plot?.[1] ?? 0} y2={(box.plot?.[1] ?? 0) + (box.plot?.[3] ?? H)} style={{ stroke: AXIS }} stroke-width="1" stroke-dasharray="3 3" /> : null}
      {(t.dots ?? []).map(([a, b, col]) => <circle cx={a} cy={b} r="4.2" style={{ fill: col, stroke: BG }} stroke-width="1.6" />)}
      <rect x={x} y={y} width={w} height={ht} rx="2" style={{ fill: "var(--ch-tip, #FFFFFF)", stroke: LINE, filter: "drop-shadow(0 1px 3px rgba(0,0,0,.12))" }} stroke-width="1" />
      {t.head ? text(x + pad, y + pad + f * 0.55, t.head, { size: f, bold: true, color: TITLE }) : null}
      {rows.map((r, k) => { const yy = y + pad + f * 0.55 + lh * (k + (t.head ? 1 : 0)); return <g>
        <rect x={x + pad} y={yy - f * 0.38} width={f * 0.76} height={f * 0.76} style={{ fill: r.col }} />
        {text(x + pad + 16, yy, r.name, { size: f })}{text(x + w - pad, yy, r.val, { size: f, bold: true, anchor: "end", color: TITLE })}</g>; })}
    </g>;
  };
  if (pie) {
    const cx = (left + right) / 2, cy = (top + bottom) / 2, r = Math.max(10, Math.min(right - left, bottom - top) / 2 - fs * 2);
    const v = (d.vals[0] ?? []).map(x => Math.max(0, x ?? 0)), tot = v.reduce((a, b) => a + b, 0), hole = c.kind === "doughnut" ? r * 0.58 : 0;
    box.plot = [cx - r, cy - r, r * 2, r * 2];
    tipAt = (mx, my) => {
      const dx = mx - cx, dy = my - cy, rr = Math.hypot(dx, dy); if (!tot || rr > r || rr < hole) return null;
      let a = Math.atan2(dy, dx) + Math.PI / 2; if (a < 0) a += Math.PI * 2;
      let acc = 0; for (let i = 0; i < v.length; i++) { acc += (v[i] / tot) * Math.PI * 2; if (a <= acc && v[i]) return { head: d.cats[i] ?? "", rows: [{ col: c.series[0]?.colors?.[i] ?? themed(PALETTE[i % PALETTE.length]), name: names[0], val: `${fmtNum(d.vals[0][i] ?? 0, c.y?.fmt || d.fmts[0] || "")} (${Math.round((v[i] / tot) * 1000) / 10}%)` }] }; }
      return null;
    };
    return shell(<>{bg}{els}{pieOf(c, d, cx, cy, r, fs, text)}</>);
  }
  // Value axes: the primary, and the secondary when a series is on it.
  const onY2 = (i: number) => !!c.series[i]?.y2 && !horiz && !scatter;
  const stacked = c.stack === "stacked" || c.stack === "percent", pctStack = c.stack === "percent";
  const len = (i: number) => (time ? d.vals[i]?.length ?? 0 : n);
  const val = (i: number, j: number) => d.vals[i]?.[j] ?? null;
  const extent = (two: boolean) => {
    let lo = Infinity, hi = -Infinity, zero = false;
    const idx = c.series.map((_, i) => i).filter(i => onY2(i) === two);
    if (!idx.length) return null;
    for (const i of idx) if (["column", "bar", "area"].includes(kindOf(c, i)) || c.series[i].fill) zero = true;
    if (stacked && !scatter && !time) {
      for (let j = 0; j < n; j++) {
        let pos = 0, neg = 0, tot = 0;
        for (const i of idx) { const v = val(i, j); if (v === null) continue; tot += Math.abs(v); if (v >= 0) pos += v; else neg += v; }
        if (pctStack) { if (tot) { hi = Math.max(hi, pos / tot); lo = Math.min(lo, neg / tot); } } else { hi = Math.max(hi, pos); lo = Math.min(lo, neg); }
      }
    } else for (const i of idx) for (const v of d.vals[i] ?? []) if (v !== null) { lo = Math.min(lo, v); hi = Math.max(hi, v); }
    if (!isFinite(lo)) { lo = 0; hi = 1; }
    return { lo, hi, zero };
  };
  const e1 = extent(false), e2 = extent(true);
  const fmtFor = (a: Axis | undefined, i: number) => a?.fmt || (pctStack ? "0%" : d.fmts[i] || "");
  const y1fmt = fmtFor(c.y, c.series.findIndex((_, i) => !onY2(i))), y2fmt = fmtFor(c.y2, c.series.findIndex((_, i) => onY2(i)));
  // Room for the axis titles and tick labels (a first pass with a guessed scale).
  const valLen = horiz ? right - left : bottom - top;
  const guess1 = e1 ? scale(e1.lo, e1.hi, c.y, valLen, e1.zero, view ? 5 : 10) : null, guess2 = e2 ? scale(e2.lo, e2.hi, c.y2, valLen, e2.zero, view ? 5 : 10) : null;
  const xs = d.xs.map(v => v ?? NaN), xfin = xs.filter(isFinite);
  const xsc = scatter ? scale(Math.min(...xfin, Infinity), Math.max(...xfin, -Infinity), c.x, right - left, false) : null;
  // Dates a month or more apart read as months (Jun-27), a year or more apart as years, unless the axis has its own format.
  const autoFmt = (() => {
    if (c.x?.fmt || time || !isDateFmt(d.cat_fmt || "")) return "";
    const v = d.xs.filter((x): x is number => x !== null && x !== undefined);
    if (v.length < 3) return "";
    const g = v.slice(1).map((x, k) => Math.abs(x - v[k])).sort((a, b) => a - b)[(v.length - 1) >> 1];
    return g >= 360 ? "yyyy" : g >= 27 && /d/i.test(d.cat_fmt.replace(/"[^"]*"/g, "")) ? "mmm-yy" : "";
  })();
  const catFmt = c.x?.fmt || autoFmt || d.cat_fmt, xf = c.x?.fmt || autoFmt;
  const tickOf = (j: number) => c.ticks?.[jo(j)] ?? catLabel(j);
  const catLabel = (j: number) => (scatter ? "" : xf && d.xs[j] !== null && d.xs[j] !== undefined ? fmtNum(d.xs[j]!, xf) : d.cats[j] ?? "");
  let yT = 0, y2T = 0, xT = 0;
  if (c.y?.title && !c.y.hide) { if (horiz) { yT = bottom - fs * 0.7; bottom -= fs * 1.6; } else { yT = left + fs * 0.7; left += fs * 1.6; } }
  if (guess2 && c.y2?.title && !c.y2.hide) { y2T = right - fs * 0.7; right -= fs * 1.6; }
  if (c.x?.title && !c.x.hide) { if (horiz) { xT = left + fs * 0.7; left += fs * 1.6; } else { xT = bottom - fs * 0.7; bottom -= fs * 1.6; } }
  const tl = (g: ReturnType<typeof scale> | null, f: string) => (g ? Math.max(0, ...g.ticks.map(t => tw(fmtNum(t, f), fs))) : 0);
  const catW = horiz ? Math.min((right - left) * 0.4, Math.max(0, ...Array.from({ length: n }, (_, j) => tw(catLabel(j), fs)))) : 0;
  // (the value labels under a bar chart are centred on their ticks: the last one needs half its width on the right)
  if (horiz) { left += (c.x?.hide ? 0 : catW + 8); bottom -= c.y?.hide ? 0 : fs * 1.6; if (!c.y?.hide && guess1) right -= tl(guess1, y1fmt) / 2 + 2; }
  else { left += c.y?.hide || !guess1 ? 4 : tl(guess1, y1fmt) + 8; if (guess2) right -= c.y2?.hide ? 4 : tl(guess2, y2fmt) + 8; }
  // The last value at the end of each line needs room on the right.
  const lineIdx = c.series.map((_, i) => i).filter(i => ["line", "area"].includes(kindOf(c, i)));
  if (c.ends && lineIdx.length && !horiz) right -= Math.max(...lineIdx.map(i => { const v = [...(d.vals[i] ?? [])].reverse().find(x => x !== null); return v === undefined || v === null ? 0 : tw(fmtNum(v, onY2(i) ? y2fmt : y1fmt), fs, true) + 8; }), 0);
  // Category (or time) labels under the plot: level, slanted, or every k-th when crowded.
  let rot = 0, every = 1, xlabH = 0;
  // Named ticks (months on a weekly axis): only those are labelled, thinned evenly when crowded.
  const tk = !time && !scatter && !horiz && c.ticks ? Array.from({ length: n }, (_, j) => j).filter(j => tickOf(j)) : null;
  const gapN = tk && tk.length > 1 ? Math.min(...tk.slice(1).map((j, k) => j - tk[k])) : 1;
  const tickShown = (j: number) => (tk ? !!tickOf(j) && tk.indexOf(j) % every === 0 : j % every === 0);
  // A data table under the plot: a row per series under the categories (it takes the axis labels' place).
  const tableOn = !!c.table && !horiz && !scatter && (time ? time.ticksAt.length > 0 : n > 0), rh = fs * 1.5;
  const nameW = tableOn ? Math.max(...names.map(t => tw(t, fs * 0.9))) + fs * 1.5 + 8 : 0;
  if (tableOn && left < nameW + 6) left = nameW + 6;
  if (tableOn) { xlabH = rh * (c.series.length + 1) + 2; bottom -= xlabH + 4; }
  else if (!horiz) {
    const nt = time ? time.ticksAt.length : n;
    const band = (right - left) / Math.max(1, nt), lw = scatter && xsc ? Math.max(...xsc.ticks.map(t => tw(fmtNum(t, catFmt), fs))) : time ? Math.max(0, ...time.ticksAt.map((_, k) => tw(time.tickLabel(k), fs))) : Math.max(0, ...Array.from({ length: n }, (_, j) => tw(tickOf(j), fs)));
    const ang = c.x?.angle, room = band * gapN;
    if (!scatter && ang !== null && ang !== undefined) { rot = ang; every = rot ? Math.max(1, Math.ceil(fs * 1.5 / band)) : Math.max(1, Math.ceil((lw + 6) / band)); }
    else if (!scatter && (lw + 6 > room || time?.rotate)) { if (view && !time?.rotate) every = Math.max(1, Math.ceil((lw + 12) / room)); else { rot = -45; every = Math.max(1, Math.ceil(fs * 1.5 / band)); } }
    if (c.x?.every && !scatter) every = c.x.every;
    xlabH = c.x?.hide ? 0 : !rot ? fs * 1.6 : Math.abs(rot) >= 80 ? lw + 10 : lw * 0.72 + fs * 0.8 + 6;
    bottom -= c.x?.hide ? 4 : xlabH;
  } else if (c.x?.every) every = c.x.every;
  const pl = left, pr = Math.max(left + 20, right), pt = top + (c.marker ? fs * 1.7 : 0), pb = Math.max(pt + 20, bottom);
  const vlen = horiz ? pr - pl : pb - pt;
  const s1 = e1 ? scale(e1.lo, e1.hi, c.y, vlen, e1.zero, view ? 5 : 10) : null, s2 = e2 ? scale(e2.lo, e2.hi, c.y2, vlen, e2.zero, view ? 5 : 10) : null;
  const pos = (v: number, s: { mn: number; mx: number }) => { const t = (v - s.mn) / (s.mx - s.mn); return horiz ? pl + t * (pr - pl) : pb - t * (pb - pt); };
  const sc = (i: number) => (onY2(i) ? s2! : s1!);
  const band = (horiz ? pb - pt : pr - pl) / Math.max(1, n);
  const catAt = (j: number) => (horiz ? pt + band * (j + 0.5) : pl + band * (j + 0.5));
  const tX = (v: number) => (time ? pl + ((v - time.min) / Math.max(1e-9, time.max - time.min)) * (pr - pl) : pl);
  const xAt = (i: number, j: number) => (time ? tX(sxOf(i, j) ?? NaN) : scatter && xsc ? pl + ((xs[j] - xsc.mn) / (xsc.mx - xsc.mn)) * (pr - pl) : catAt(j));
  const plotBg = <rect data-part="plot" x={pl} y={pt} width={pr - pl} height={pb - pt} fill={c.plot || "transparent"} />;
  box.plot = [pl, pt, pr - pl, pb - pt];
  const grid: JSX.Element[] = [], axes: JSX.Element[] = [];
  if (s1) for (const t of s1.ticks) {
    const v = pos(t, s1);
    if (c.y?.grid) grid.push(horiz ? <line x1={v} x2={v} y1={pt} y2={pb} style={{ stroke: GRID }} stroke-width={view ? 1 : 0.8} stroke-dasharray={view ? "2 3" : undefined} /> : <line x1={pl} x2={pr} y1={v} y2={v} style={{ stroke: GRID }} stroke-width={view ? 1 : 0.8} stroke-dasharray={view ? "2 3" : undefined} />);
    if (!c.y?.hide) axes.push(horiz ? text(v, pb + fs * 0.9, fmtNum(t, y1fmt), { anchor: "middle" }) : text(pl - 6, v, fmtNum(t, y1fmt), { anchor: "end" }));
  }
  if (c.band && s1 && !horiz) { const y0 = Math.max(pt, Math.min(pb, pos(c.band[1], s1))), y1 = Math.max(pt, Math.min(pb, pos(c.band[0], s1))); if (y1 > y0) grid.push(<rect data-band="1" x={pl} y={y0} width={pr - pl} height={y1 - y0} fill="#2E9D57" opacity=".12" />); }
  if (s2 && !c.y2?.hide) for (const t of s2.ticks) { const v = pos(t, s2); axes.push(text(pr + 6 + (c.ends && lineIdx.length ? 0 : 0), v, fmtNum(t, y2fmt))); if (c.y2?.grid) grid.push(<line x1={pl} x2={pr} y1={v} y2={v} style={{ stroke: GRID }} stroke-width=".8" stroke-dasharray="3 3" />); }
  if (time) time.ticksAt.forEach((t, k) => { if (k % every) return; const x = tX(t); if (c.x?.grid) grid.push(<line x1={x} x2={x} y1={pt} y2={pb} style={{ stroke: GRID }} stroke-width=".8" />); if (!c.x?.hide && !tableOn) axes.push(rot ? text(x + fs * 0.3, pb + 6, time.tickLabel(k), { anchor: "end", rot, base: "hanging" }) : text(x, pb + fs * 0.9, time.tickLabel(k), { anchor: "middle" })); });
  else if (scatter && xsc) { for (const t of xsc.ticks) { const x = pl + ((t - xsc.mn) / (xsc.mx - xsc.mn)) * (pr - pl); if (c.x?.grid) grid.push(<line x1={x} x2={x} y1={pt} y2={pb} style={{ stroke: GRID }} stroke-width=".8" />); if (!c.x?.hide) axes.push(text(x, pb + fs * 0.9, fmtNum(t, catFmt), { anchor: "middle" })); } }
  else for (let j = 0; j < n; j++) {
    const at = catAt(j);
    if (c.x?.grid) grid.push(horiz ? <line x1={pl} x2={pr} y1={pt + band * j} y2={pt + band * j} style={{ stroke: GRID }} stroke-width=".8" /> : <line x1={pl + band * j} x2={pl + band * j} y1={pt} y2={pb} style={{ stroke: GRID }} stroke-width=".8" />);
    if (c.x?.hide || !tickShown(j) || tableOn) continue;
    axes.push(horiz ? text(pl - 6, at, clip(catLabel(j), catW, fs), { anchor: "end" }) : rot ? text(at + fs * 0.3, pb + 6, tickOf(j), { anchor: "end", rot, base: "hanging" }) : text(at, pb + fs * 0.9, tickOf(j), { anchor: "middle" }));
  }
  if (tableOn) {
    const y0 = pb + 4, x0 = pl - nameW, rows = c.series.length, yb = y0 + rh * (rows + 1);
    // On a time axis a column is a labelled period: each series shows its last point in it (a bar's
    // period value, a curve's value at the period's end).
    const tk = time?.ticksAt ?? [], cols = time ? tk.length : n;
    const at = (j: number) => (time ? tX(tk[j]) : catAt(j)), edge = (j: number) => (!time ? pl + band * j : j <= 0 ? pl : j >= cols ? pr : (at(j - 1) + at(j)) / 2);
    const tv = (i: number, j: number) => { if (!time) return val(i, j); let b: number | null = null, bx = -Infinity;
      for (let q = 0; q < (d.vals[i]?.length ?? 0); q++) { const x = sxOf(i, q), v = val(i, q); if (x === null || v === null || x < tk[j] || (j + 1 < cols && x >= tk[j + 1]) || x < bx) continue; b = v; bx = x; } return b; };
    const fv = (i: number, v: number) => fmtNum(v, d.fmts[i] || (onY2(i) ? y2fmt : y1fmt)), cells = (j: number) => [time ? time.tickLabel(j) : catLabel(j), ...c.series.map((_, i) => { const v = tv(i, j); return v === null ? "" : fv(i, v); })];
    const fit = Math.min(...Array.from({ length: cols }, (_, j) => (edge(j + 1) - edge(j) - 6) / Math.max(1, ...cells(j).map(t => tw(t, fs * 0.9)))));
    const tf = Math.max(6, Math.min(fs * 0.9, fs * 0.9 * fit));
    const L = (a: number, b: number, c2: number, d2: number) => <line x1={a} x2={b} y1={c2} y2={d2} style={{ stroke: AXIS }} stroke-width=".7" />;
    axes.push(L(pl, pr, y0, y0)); for (let r = 1; r <= rows + 1; r++) axes.push(L(x0, pr, y0 + rh * r, y0 + rh * r));
    for (let j = 0; j <= cols; j++) axes.push(L(edge(j), edge(j), y0, yb));
    axes.push(L(x0, x0, y0 + rh, yb));
    for (let j = 0; j < cols; j++) { const cl = cells(j); cl.forEach((t, r) => t && axes.push(text(at(j), y0 + rh * r + rh / 2, t, { size: tf, anchor: "middle", bold: r === 0 }))); }
    c.series.forEach((_, i) => { const y = y0 + rh * (i + 1) + rh / 2; axes.push(<rect x={x0 + 4} y={y - fs * 0.32} width={fs * 0.9} height={fs * 0.64} style={{ fill: colorOf(c, i) }} rx="1" />); axes.push(text(x0 + 6 + fs, y, names[i], { size: fs * 0.9 })); });
  }
  // Each axis's labels (and title) are a part a click selects.
  { const l1 = s1 ? tl(s1, y1fmt) : 0, l2 = s2 ? tl(s2, y2fmt) : 0, tt = fs * 1.6;
    if (horiz) {
      if (s1 && !c.y?.hide) axes.push(hit("y", [pl, pb + 2, pr - pl, fs * 1.6 + (yT ? tt : 0)]));
      if (!c.x?.hide) axes.push(hit("x", [pl - catW - 8 - (xT ? tt : 0), pt, catW + 6 + (xT ? tt : 0), pb - pt]));
    } else {
      if (s1 && !c.y?.hide) { const x0 = Math.min(yT ? yT - fs * 0.8 : Infinity, pl - l1 - 8); axes.push(hit("y", [x0, pt - fs * 0.7, pl - x0 - 1, pb - pt + fs * 1.4])); }
      if (s2 && !c.y2?.hide) axes.push(hit("y2", [pr + 1, pt - fs * 0.7, l2 + 8 + (y2T ? tt : 0), pb - pt + fs * 1.4]));
      if (!c.x?.hide || tableOn) axes.push(hit("x", [tableOn ? pl - nameW : pl - 4, pb + 2, pr - pl + 8 + (tableOn ? nameW : 0), xlabH + (xT ? tt : 0) + 4]));
    } }
  const zero1 = s1 ? pos(Math.min(Math.max(0, s1.mn), s1.mx), s1) : horiz ? pl : pb;
  const zc = view ? LINE : AXIS;
  axes.push(horiz ? <line x1={zero1} x2={zero1} y1={pt} y2={pb} style={{ stroke: zc }} stroke-width="1" /> : <line x1={pl} x2={pr} y1={zero1} y2={zero1} style={{ stroke: zc }} stroke-width="1" />);
  if (yT) axes.push(horiz ? text((pl + pr) / 2, yT, c.y!.title!, { anchor: "middle", bold: true }) : text(yT, (pt + pb) / 2, c.y!.title!, { anchor: "middle", bold: true, rot: -90 }));
  if (y2T && s2) axes.push(text(y2T, (pt + pb) / 2, c.y2!.title!, { anchor: "middle", bold: true, rot: 90 }));
  if (xT) axes.push(horiz ? text(xT, (pt + pb) / 2, c.x!.title!, { anchor: "middle", bold: true, rot: -90 }) : text((pl + pr) / 2, xT, c.x!.title!, { anchor: "middle", bold: true }));
  // The series: columns (or bars) side by side or stacked, then areas, lines and markers on top.
  const marks: JSX.Element[] = [], over: JSX.Element[] = [], labels: JSX.Element[] = [];
  const fmtV = (i: number, v: number) => fmtNum(v, d.fmts[i] || (onY2(i) ? y2fmt : y1fmt));
  const bars = c.series.map((_, i) => i).filter(i => ["column", "bar"].includes(kindOf(c, i)));
  const gapPct = c.gap ?? 150, slots = stacked ? 1 : Math.max(1, bars.length);
  // On a time axis, a bar is as wide as the gap between its neighbours allows.
  const tband = (i: number) => { const v = (d.sx?.[i] ?? []).filter((x): x is number => x !== null); let g = Infinity; for (let k = 1; k < v.length; k++) g = Math.min(g, v[k] - v[k - 1]); return isFinite(g) ? Math.abs(tX(v[0] + g) - tX(v[0])) : band; };
  const base = (j: number, i: number, v: number) => {
    if (!stacked || time) return 0;
    let s = 0, tot = 0;
    for (let k = 0; k < c.series.length; k++) { const x = val(k, j); if (x === null || onY2(k) !== onY2(i) || kindOf(c, k) !== kindOf(c, i)) continue; tot += Math.abs(x); if (k < i && Math.sign(x || 1) === Math.sign(v || 1)) s += x; }
    return pctStack && tot ? s / tot : s;
  };
  const scaled = (j: number, i: number, v: number) => { if (!pctStack || time) return v; let tot = 0; for (let k = 0; k < c.series.length; k++) { const x = val(k, j); if (x !== null && onY2(k) === onY2(i) && kindOf(c, k) === kindOf(c, i)) tot += Math.abs(x); } return tot ? v / tot : 0; };
  const rad = c.radius ?? 0;
  const pcol = (i: number, j: number) => { const o = c.series[i].pts?.find(q => q.i === jo(j))?.color; return o ? themed(o) : colorOf(c, i); };
  const ltext = (i: number, j: number, v: number) => { const w2 = c.series[i].lwhat; return w2 === "name" ? names[i] : w2 === "cat" ? catLabel(j) : w2 === "catval" ? `${catLabel(j)}, ${fmtV(i, v)}` : fmtV(i, v); };
  bars.forEach((i, bi) => {
    const s = sc(i); if (!s) return;
    const bnd = time ? tband(i) : band, bw = bnd / (slots + gapPct / 100);
    for (let j = 0; j < len(i); j++) {
      const v0 = val(i, j); if (v0 === null) continue;
      const v = scaled(j, i, v0), b = base(j, i, v), a = pos(b, s), z = pos(b + v, s), cx = time ? xAt(i, j) : catAt(j), mid = cx - (slots * bw) / 2 + (stacked ? 0 : bi * bw);
      if (time && !isFinite(cx)) continue;
      const [x, y, w, h] = horiz ? [Math.min(a, z), mid, Math.abs(z - a), bw] : [mid, Math.min(a, z), bw, Math.abs(z - a)];
      marks.push(<rect data-part={sp(i)} data-j={jo(j)} x={x} y={y} width={Math.max(0.5, w)} height={Math.max(0.5, h)} rx={Math.min(rad, w / 2, h / 2)} style={{ fill: pcol(i, j) }} />);
      spts[i].push(horiz ? [x + w, y + h / 2] : [x + w / 2, y]);
      pbox[`${keep[i]}:${jo(j)}`] = [x, y, Math.max(0.5, w), Math.max(0.5, h)];
      if (c.series[i].labels || c.labels) {
        // Outside the end (the default), inside the end, centred, or inside at the base.
        const lp = c.series[i].lpos || "outside", dir = z === a ? -1 : Math.sign(z - a), inner = lp !== "outside", o = { size: fs * 0.9, color: inner ? "#FFFFFF" : undefined, bold: inner };
        const at = lp === "center" ? (a + z) / 2 : lp === "base" ? a + dir * (horiz ? 3 : fs * 0.75) : lp === "inside" ? z - dir * (horiz ? 3 : fs * 0.75) : z + dir * (horiz ? 3 : fs * 0.65);
        labels.push(horiz ? text(at, mid + bw / 2, ltext(i, j, v0), { ...o, anchor: lp === "center" ? "middle" : (lp === "inside") === (dir > 0) ? "end" : "start" }) : text(mid + bw / 2, at, ltext(i, j, v0), { ...o, anchor: "middle" }));
      }
    }
  });
  const endsAt: number[] = [];
  c.series.forEach((ser, i) => {
    const k = kindOf(c, i); if (k === "column" || k === "bar") return;
    const s = sc(i); if (!s) return;
    const col = colorOf(c, i), w = ser.width || 2.25;
    const pts = Array.from({ length: len(i) }, (_, j) => { const v0 = val(i, j), x = xAt(i, j); if (v0 === null || !isFinite(x)) return null; const v = scaled(j, i, v0); return [x, pos(base(j, i, v) + v, s)] as [number, number]; });
    const floor = (j: number) => { const v0 = val(i, j); return v0 === null ? pb : pos(base(j, i, scaled(j, i, v0)), s); };
    if (k === "area" || ser.fill) {
      // An area (or a line's soft fill): down to the axis, or to the series below when stacked.
      const id = `xg${++gid}`;
      let d2 = "", run: number[] = [];
      const lowY = (j: number) => (k === "area" ? floor(j) : pos(Math.max(s.mn, Math.min(0, s.mx)), s));
      const flush = () => { if (run.length) { d2 += `M${run.map(j => `${pts[j]![0]} ${pts[j]![1]}`).join("L")}L${[...run].reverse().map(j => `${pts[j]![0]} ${lowY(j)}`).join("L")}Z`; } run = []; };
      pts.forEach((p2, j) => { if (p2) run.push(j); else flush(); }); flush();
      marks.push(<g><defs><linearGradient id={id} x1="0" x2="0" y1="0" y2="1"><stop offset="0" style={{ "stop-color": col }} stop-opacity={k === "area" ? ".75" : view ? ".18" : ".32"} /><stop offset="1" style={{ "stop-color": col }} stop-opacity={k === "area" ? ".55" : ".02"} /></linearGradient></defs><path data-part={sp(i)} d={d2} fill={`url(#${id})`} style={{ stroke: k === "area" ? col : "none" }} stroke-width="1" pointer-events={k === "area" ? undefined : "none"} /></g>);
      if (k === "area") pts.forEach(q => q && spts[i].push(q));
      if (k === "area") return;
    }
    const smooth = !!ser.smooth;
    pts.forEach(q => q && spts[i].push(q));
    const path = pathOf(c.empty === "span" ? pts.filter(Boolean) : pts, smooth);
    over.push(<path data-part={sp(i)} d={path} fill="none" stroke="transparent" stroke-width="12" />);
    over.push(<path data-part={sp(i)} d={path} fill="none" style={{ stroke: col, ...(scatter && ser.marker !== "none" && !ser.width ? { display: "none" } : {}) }} stroke-width={w} stroke-dasharray={dashOf(ser.dash, w)} stroke-linejoin="round" stroke-linecap="round" />);
    const mk = ser.marker === "none" ? "" : ser.marker && ser.marker !== "auto" ? ser.marker : scatter || (!time && n <= 30 && !c.ends) ? "circle" : "";
    const mr = Math.max(2.5, w * 1.3);
    if (mk) pts.forEach((p2, j) => { if (p2) { over.push(<g data-part={sp(i)} data-j={jo(j)}><Marker x={p2[0]} y={p2[1]} kind={mk} c={pcol(i, j)} r={mr} /></g>); pbox[`${keep[i]}:${jo(j)}`] = [p2[0] - mr - 1, p2[1] - mr - 1, mr * 2 + 2, mr * 2 + 2]; } });
    const lp = ser.lpos === "below" ? fs * 0.9 : ser.lpos === "center" ? 0 : -fs * 0.9;
    if (ser.labels || c.labels) pts.forEach((p2, j) => { if (p2) labels.push(text(p2[0], p2[1] + lp, ltext(i, j, val(i, j)!), { size: fs * 0.9, anchor: "middle" })); });
    // The last value at the line's end, in its colour (labels kept apart).
    if (c.ends) { let j = pts.length - 1; while (j >= 0 && !pts[j]) j--; if (j >= 0) { let y = pts[j]![1]; while (endsAt.some(u => Math.abs(u - y) < fs * 1.2)) y -= fs * 1.2; endsAt.push(y); labels.push(text(pts[j]![0] + 6, y, fmtV(i, val(i, j)!), { bold: true, color: view ? TITLE : col }));
      if (view && !ser.dash && !mk) over.push(<circle cx={pts[j]![0]} cy={pts[j]![1]} r="3.5" style={{ fill: col, stroke: BG }} stroke-width="1.5" pointer-events="none" />); } }
  });
  // Trendlines: the engine's points (linear, exponential, moving average), or a linear fit worked out here (the window's own charts).
  c.series.forEach((ser, i) => {
    const s = sc(i); if (!s || !ser.trend) return;
    const tp = d.trend?.[i];
    if (tp?.length) {
      const X = (x: number) => (scatter && xsc ? pl + ((x - xsc.mn) / (xsc.mx - xsc.mn)) * (pr - pl) : catAt(x));
      const path = tp.map(([x, y], k) => { const [a, b] = horiz ? [pos(y, s), X(x)] : [X(x), pos(y, s)]; return `${k ? "L" : "M"}${a.toFixed(1)} ${b.toFixed(1)}`; }).join("");
      over.push(<path d={path} fill="none" style={{ stroke: colorOf(c, i) }} stroke-width="1.5" stroke-dasharray="6 4" opacity=".85" pointer-events="none" />);
      return;
    }
    if (ser.trend !== "linear") return;
    const P: [number, number][] = []; for (let j = 0; j < len(i); j++) { const v = val(i, j); const x = time ? sxOf(i, j) : scatter ? xs[j] : j; if (v !== null && x !== null && isFinite(x)) P.push([x, v]); }
    if (P.length < 2) return;
    const mx = P.reduce((a, q) => a + q[0], 0) / P.length, my = P.reduce((a, q) => a + q[1], 0) / P.length, sxx = P.reduce((a, q) => a + (q[0] - mx) ** 2, 0);
    if (!sxx) return;
    const b = P.reduce((a, q) => a + (q[0] - mx) * (q[1] - my), 0) / sxx, a0 = my - b * mx, x0 = P[0][0], x1 = P[P.length - 1][0];
    const X = (x: number) => (time ? tX(x) : scatter && xsc ? pl + ((x - xsc.mn) / (xsc.mx - xsc.mn)) * (pr - pl) : catAt(x));
    const Y = (x: number) => pos(a0 + b * x, s);
    over.push(horiz ? <line x1={Y(x0)} x2={Y(x1)} y1={X(x0)} y2={X(x1)} style={{ stroke: colorOf(c, i) }} stroke-width="1.5" stroke-dasharray="6 4" opacity=".85" /> : <line x1={X(x0)} x2={X(x1)} y1={Y(x0)} y2={Y(x1)} style={{ stroke: colorOf(c, i) }} stroke-width="1.5" stroke-dasharray="6 4" opacity=".85" pointer-events="none" />);
  });
  // The status date: a dashed line with its label above the plot.
  const mk = c.marker;
  if (mk && !horiz) {
    const x = time ? tX(mk.at) : scatter && xsc ? pl + ((mk.at - xsc.mn) / (xsc.mx - xsc.mn)) * (pr - pl) : catAt(mk.at);
    if (isFinite(x) && x >= pl - 1 && x <= pr + 1) over.push(dataDate(x, pt, pb, mk.label, fs, pl, pr));
  }
  // A level line across the plot (a target value), labelled at its right end.
  if (c.hline && s1 && !horiz) { const y = pos(c.hline.at, s1); if (y >= pt - 1 && y <= pb + 1) over.push(<g pointer-events="none"><line x1={pl} x2={pr} y1={y} y2={y} style={{ stroke: TITLE }} stroke-width="1" stroke-dasharray="3 3" opacity=".7" />{text(pr - 4, y - fs * 0.75, c.hline.label, { size: fs * 0.92, bold: true, anchor: "end", color: TITLE })}</g>); }
  const empty = !n || d.vals.every(v => v.every(x => x === null || x === undefined));
  // What the pointer is over: a category (every series' value there), a time (each series' nearest
  // point), or a point of a scatter chart.
  const yOf = (i: number, j: number) => { const v0 = val(i, j), s = sc(i); if (v0 === null || !s) return null; const v = scaled(j, i, v0); return pos(base(j, i, v) + v, s); };
  const isLine = (i: number) => !["column", "bar"].includes(kindOf(c, i));
  const row = (i: number, j: number) => ({ col: colorOf(c, i), name: names[i], val: fmtV(i, val(i, j)!) });
  tipAt = (mx, my) => {
    if (empty || mx < pl - 2 || mx > pr + 2 || my < pt - 2 || my > pb + 2) return null;
    const idx = c.series.map((_, i) => i);
    if (scatter) {
      let best: [number, number, number] | null = null;
      for (const i of idx) for (let j = 0; j < n; j++) { const y = yOf(i, j), x = xAt(i, j); if (y === null || !isFinite(x)) continue; const dd = Math.hypot(x - mx, y - my); if (dd < 24 && (!best || dd < best[2])) best = [i, j, dd]; }
      if (!best) return null; const [i, j] = best;
      return { head: names[i], rows: [{ col: colorOf(c, i), name: fmtNum(xs[j], catFmt), val: fmtV(i, val(i, j)!) }], dots: [[xAt(i, j), yOf(i, j)!, colorOf(c, i)]] };
    }
    if (time) {
      let g: [number, number, number] | null = null; const near: [number, number][] = [];
      for (const i of idx) { let b = -1, bd = Infinity; for (let j = 0; j < len(i); j++) { if (val(i, j) === null) continue; const dd = Math.abs(xAt(i, j) - mx); if (dd < bd) { bd = dd; b = j; } } if (b >= 0 && bd <= Math.max(10, tband(i) / 2 + 2)) { near.push([i, b]); if (!g || bd < g[2]) g = [i, b, bd]; } }
      if (!g) return null;
      return { head: d.tips?.[g[0]]?.[g[1]] ?? fmtNum(sxOf(g[0], g[1]) ?? 0, "@day"), rows: near.map(([i, j]) => row(i, j)), guide: xAt(g[0], g[1]), dots: near.filter(([i]) => isLine(i)).map(([i, j]) => [xAt(i, j), yOf(i, j)!, colorOf(c, i)] as [number, number, string]) };
    }
    const j = Math.max(0, Math.min(n - 1, Math.floor(((horiz ? my - pt : mx - pl)) / band)));
    const here = idx.filter(i => val(i, j) !== null);
    if (!here.length) return null;
    return { head: catLabel(j), rows: here.map(i => row(i, j)), band: bars.length ? (horiz ? [pl, pt + band * j, pr - pl, band] : [pl + band * j, pt, band, pb - pt]) : undefined,
      guide: !bars.length && !horiz ? catAt(j) : undefined, dots: horiz ? [] : here.filter(isLine).map(i => [catAt(j), yOf(i, j)!, colorOf(c, i)] as [number, number, string]) };
  };
  return shell(<>
    {bg}{plotBg}{grid}{marks}{axes}{over}{labels}{els}
    <Show when={empty && !c.quiet}><text pointer-events="none" x={W / 2} y={(pt + pb) / 2} font-size={String(fs)} font-family={FONT} style={{ fill: AXIS }} text-anchor="middle">No data in the chart's ranges yet</text></Show>
  </>);
};

/** The data date on every chart of the window: a thin dashed line over the plot, its label above it
 *  ("Data date 04-Dec-26"), kept inside the plot's width. */
export const dataDate = (x: number, top: number, bottom: number, label: string, fs: number, l: number, r: number) => {
  const f = fs * 0.92, w = tw(label, f, true) + 8, lx = Math.min(Math.max(x - w / 2, l), r - w);
  return <g pointer-events="none"><line x1={x} x2={x} y1={top - 2} y2={bottom} style={{ stroke: TITLE }} stroke-width="1" stroke-dasharray="3 3" opacity=".7" />
    <rect x={lx} y={top - f * 1.75} width={w} height={f * 1.4} style={{ fill: BG }} />
    <text x={lx + w / 2} y={top - f * 1.05} font-size={String(f)} font-family={FONT} font-weight="600" style={{ fill: TITLE }} text-anchor="middle" dominant-baseline="middle">{label}</text></g>;
};

/** A pie or doughnut of the first series, slices labelled with their share. */
const pieOf = (c: ChartDef, d: ChartData, cx: number, cy: number, r: number, fs: number, text: (x: number, y: number, t: string, o?: { size?: number; anchor?: string; bold?: boolean; color?: string }) => JSX.Element) => {
  const v = (d.vals[0] ?? []).map(x => Math.max(0, x ?? 0)), tot = v.reduce((a, b) => a + b, 0);
  if (!tot) return c.quiet ? null : <text x={cx} y={cy} font-size={String(fs)} font-family={FONT} style={{ fill: AXIS }} text-anchor="middle">No data in the chart's ranges yet</text>;
  const hole = c.kind === "doughnut" ? r * 0.58 : 0, out: JSX.Element[] = [];
  let a = -Math.PI / 2;
  v.forEach((x, i) => {
    if (!x) return;
    const b = a + (x / tot) * Math.PI * 2, big = b - a > Math.PI ? 1 : 0, P = (ang: number, rr: number) => `${cx + rr * Math.cos(ang)} ${cy + rr * Math.sin(ang)}`;
    const dd = x === tot ? (hole ? `M${P(0, r)}A${r} ${r} 0 1 1 ${P(Math.PI, r)}A${r} ${r} 0 1 1 ${P(0, r)}M${P(0, hole)}A${hole} ${hole} 0 1 0 ${P(Math.PI, hole)}A${hole} ${hole} 0 1 0 ${P(0, hole)}Z` : `M${P(0, r)}A${r} ${r} 0 1 1 ${P(Math.PI, r)}A${r} ${r} 0 1 1 ${P(0, r)}Z`)
      : hole ? `M${P(a, r)}A${r} ${r} 0 ${big} 1 ${P(b, r)}L${P(b, hole)}A${hole} ${hole} 0 ${big} 0 ${P(a, hole)}Z` : `M${cx} ${cy}L${P(a, r)}A${r} ${r} 0 ${big} 1 ${P(b, r)}Z`;
    out.push(<path d={dd} style={{ fill: c.series[0]?.colors?.[i] ?? themed(PALETTE[i % PALETTE.length]), stroke: BG }} stroke-width="1.5" fill-rule="evenodd" data-part="s0" />);
    if (x / tot >= 0.04) { const m = (a + b) / 2, rr = hole ? (r + hole) / 2 : r * 0.68; out.push(text(cx + rr * Math.cos(m), cy + rr * Math.sin(m), (c.labels || c.series[0]?.labels) ? fmtNum(d.vals[0][i] ?? 0, c.y?.fmt || d.fmts[0] || "") : `${Math.round((x / tot) * 100)}%`, { anchor: "middle", color: "#FFFFFF", bold: true, size: fs * 0.95 })); }
    a = b;
  });
  return <g>{out}</g>;
};

/** The look of a chart (what a saved style keeps): not its data, place or titles. */
export const lookOf = (c: ChartDef): Partial<ChartDef> => ({
  legend: c.legend, labels: c.labels, font: c.font, bg: c.bg, plot: c.plot, gap: c.gap, stack: c.stack, kind: c.kind, table: c.table, empty: c.empty,
  x: { fmt: c.x?.fmt, grid: c.x?.grid, title: c.x?.title, angle: c.x?.angle, every: c.x?.every }, y: { fmt: c.y?.fmt, grid: c.y?.grid, min: c.y?.min, max: c.y?.max, major: c.y?.major, title: c.y?.title }, y2: { fmt: c.y2?.fmt, grid: c.y2?.grid, min: c.y2?.min, max: c.y2?.max, major: c.y2?.major, title: c.y2?.title },
  series: c.series.map(s => ({ name: "", vals: "", kind: s.kind, y2: s.y2, color: s.color, width: s.width, dash: s.dash, marker: s.marker, smooth: s.smooth, labels: s.labels, trend: s.trend, lpos: s.lpos, lwhat: s.lwhat })),
});
/** A chart with a look given: `strict` takes each series' look by position only (a view's own series);
 *  otherwise the last look serves the series beyond it (a style saved from a smaller chart). */
export const withLook = (c: ChartDef, l: Partial<ChartDef> | undefined, strict = false): ChartDef => {
  if (!l) return c;
  const def = <T,>(o: T) => Object.fromEntries(Object.entries(o as object).filter(([, v]) => v !== undefined)) as Partial<T>;
  return {
    ...c, ...def(Object.fromEntries(Object.entries(l).filter(([k]) => !["series", "x", "y", "y2"].includes(k)))),
    x: { ...c.x, ...def(l.x ?? {}) }, y: { ...c.y, ...def(l.y ?? {}) }, y2: { ...c.y2, ...def(l.y2 ?? {}) },
    series: c.series.map((s, i) => { const t = l.series?.[i] ?? (strict ? undefined : l.series?.[l.series.length - 1]); return t ? { ...s, ...def(Object.fromEntries(Object.entries(t).filter(([k]) => k !== "name" && k !== "vals"))) } : s; }),
  };
};

/** A chart as a standalone SVG document (for print, PDF and pictures). */
export const chartSvg = (c: ChartDef, d: ChartData | undefined) => {
  const host = document.createElement("div");
  const dispose = render(() => <XChart c={c} d={d} w={c.w} h={c.h} hover={false} />, host);
  const svg = host.innerHTML; dispose();
  return svg;
};
export const svgUrl = (svg: string) => `data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(svg)))}`;
/** A chart drawn on a canvas at `scale` (2 = sharp on paper and high-density screens). */
export const chartCanvas = (c: ChartDef, d: ChartData | undefined, scale = 2) => new Promise<HTMLCanvasElement>((ok, no) => {
  const im = new Image();
  im.onload = () => { const cv = document.createElement("canvas"); cv.width = c.w * scale; cv.height = c.h * scale; const x = cv.getContext("2d")!; x.fillStyle = "#fff"; x.fillRect(0, 0, cv.width, cv.height); x.drawImage(im, 0, 0, cv.width, cv.height); ok(cv); };
  im.onerror = () => no(new Error("The chart could not be drawn as a picture."));
  im.src = svgUrl(chartSvg(c, d));
});

/** A new chart from a block of cells: its first column the categories, its first row the series names. */
export const chartFrom = (sheet: string, r0: number, c0: number, r1: number, c1: number, a1: (r: number, c: number) => string, cells: (a: string) => string, kind = "column"): ChartDef | null => {
  if (r1 < r0 || c1 < c0) return null;
  const head = (c: number) => { const t = cells(a1(r0, c)); return t !== "" && isNaN(+t); };
  const hasHead = Array.from({ length: c1 - c0 + 1 }, (_, i) => c0 + i).some(head) && r1 > r0;
  const firstText = r1 > r0 && Array.from({ length: r1 - r0 }, (_, i) => r0 + 1 + i).some(r => { const t = cells(a1(r, c0)); return t !== "" && isNaN(+t); });
  const catCol = c1 > c0 && (firstText || /date|week|month|period|day/i.test(cells(a1(r0, c0)))) ? c0 : -1;
  const d0 = hasHead ? r0 + 1 : r0;
  // A column of text only (a second label column: vendor, owner) has nothing to plot: it is left out, not an empty series.
  const text = (c: number) => { const v = Array.from({ length: r1 - d0 + 1 }, (_, i) => cells(a1(d0 + i, c))).filter(t => t !== ""); return v.length > 0 && v.every(t => { const x = t.replace(/[,%\s]/g, "").replace(/^[^\p{L}\d.-]+/u, ""); return x === "" || isNaN(+x); }); };
  const cols = Array.from({ length: c1 - c0 + 1 }, (_, i) => c0 + i).filter(c => c !== catCol && !text(c));
  if (!cols.length) return null;
  void sheet;
  // Named after what it shows: the headings of its series (up to three).
  const heads = hasHead ? cols.map(c => cells(a1(r0, c))).filter(Boolean) : [];
  return {
    id: 0, cell: "", w: 560, h: 320, kind, cats: catCol >= 0 ? `${a1(d0, catCol)}:${a1(r1, catCol)}` : "",
    series: cols.map((c, i) => ({ name: hasHead ? `=${a1(r0, c)}` : `Series ${i + 1}`, vals: `${a1(d0, c)}:${a1(r1, c)}`, color: PALETTE[i % PALETTE.length] })),
    title: heads.length && heads.length <= 3 ? heads.join(", ") : "", legend: "bottom", x: {}, y: { grid: true }, y2: {}, gap: 150,
    // A waterfall's last bar is its total when its label says so (Total, End, Net, Final).
    ...(kind === "waterfall" && catCol >= 0 && /total|end|net|final|closing/i.test(cells(a1(r1, catCol))) ? { totals: [r1 - d0] } : {}),
  };
};
