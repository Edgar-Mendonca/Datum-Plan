// The chart kinds laid out by the engine (chartx.rs): waterfall, box and whisker, funnel and treemap are
// drawn here; Pareto and histogram become a column chart (with the running share as a line on a
// percent axis) drawn by XChart. Same look as every chart: IBM Plex, the palette roles, theme tokens.
import { JSX } from "solid-js";
import { ChartData, ChartDef, XChart, fmtNum, scale, tw, PALETTE } from "./xchart";
import { themed, COL, inkFor } from "./palette";

export const SPECIAL = ["waterfall", "pareto", "histogram", "box", "funnel", "treemap"];
const FONT = "'IBM Plex Sans', 'Segoe UI', sans-serif";
const INK = "var(--ch-ink, #3A4553)", TITLE = "var(--ch-title, #1B2733)", GRID = "var(--ch-grid, #E3E7EC)", AXIS = "var(--ch-axis, #8D99A8)", BG = "var(--ch-bg, #FFFFFF)";

/** A Pareto or histogram chart as the column chart XChart draws. */
const asColumns = (c: ChartDef, d?: ChartData): ChartDef => {
  const col = c.series[0]?.color || PALETTE[0];
  return c.kind === "pareto"
    ? { ...c, kind: "column", skip: [], legend: c.legend || "bottom", gap: c.gap ?? 40, series: [{ name: "", vals: "", color: col, labels: c.series[0]?.labels }, { name: "", vals: "", kind: "line", y2: true, color: c.series[1]?.color || COL.orange, marker: "circle" }], y2: { ...(c.y2 ?? {}), min: 0, max: 1, fmt: "0%" } }
    // Counts step by whole numbers.
    : { ...c, kind: "column", skip: [], legend: c.legend || "none", gap: c.gap ?? 6, series: [{ name: "", vals: "", color: col, labels: c.series[0]?.labels }], y: { ...(c.y ?? {}), major: c.y?.major ?? (Math.max(0, ...(d?.vals[0] ?? []).map(x => x ?? 0)) <= 8 ? 1 : null) } };
};

/** A chart of one of the special kinds at `w` × `h`. */
export const ShapeChart = (p: { c: ChartDef; d?: ChartData; w: number; h: number; hover?: boolean; sel?: string }): JSX.Element => {
  const c = p.c, d = p.d, sh = d?.shape;
  if (c.kind === "pareto" || c.kind === "histogram") return <XChart c={asColumns(c, d)} d={d} w={p.w} h={p.h} hover={p.hover} sel={p.sel} />;
  const W = p.w, H = p.h, fs = c.font || 11;
  const T = (x: number, y: number, t: string, o: { size?: number; anchor?: string; bold?: boolean; color?: string } = {}) =>
    <text pointer-events="none" x={x} y={y} font-size={String(o.size ?? fs)} font-family={FONT} font-weight={o.bold ? "600" : "400"} style={{ fill: o.color ?? INK }} text-anchor={(o.anchor ?? "start") as "start"} dominant-baseline="middle">{t}</text>;
  let top = 8; const bottom = H - 8, left = 8, right = W - 8, els: JSX.Element[] = [];
  if (c.title) { els.push(<g data-part="title">{T(W / 2, top + fs * 0.8, c.title, { size: fs * 1.35, bold: true, anchor: "middle", color: TITLE })}</g>); top += fs * 1.35 + 12; }
  const cats = d?.cats ?? [], v = (d?.vals[0] ?? []).map(x => x ?? 0), fmt = c.y?.fmt || d?.fmts[0] || "", col = (i: number) => themed(c.series[i]?.color || PALETTE[i % PALETTE.length]);
  const body: JSX.Element[] = [];
  const empty = !sh || !cats.length && !sh.boxes?.length;
  // A value axis on the left and categories along the bottom (waterfall, box plot).
  const axes = (lo: number, hi: number, n: number, names: (j: number) => string) => {
    const g0 = scale(lo, hi, c.y, bottom - top, true, 8), lw = Math.max(0, ...g0.ticks.map(t => tw(fmtNum(t, fmt), fs))) + 8;
    const pl = left + lw, pb = bottom - fs * 1.8, pt = top, pr = right, s = scale(lo, hi, c.y, pb - pt, true, 8);
    const y = (x: number) => pb - ((x - s.mn) / (s.mx - s.mn)) * (pb - pt), band = (pr - pl) / Math.max(1, n);
    for (const t of s.ticks) { body.push(<line x1={pl} x2={pr} y1={y(t)} y2={y(t)} style={{ stroke: GRID }} stroke-width=".8" />); body.push(T(pl - 6, y(t), fmtNum(t, fmt), { anchor: "end" })); }
    body.push(<line x1={pl} x2={pr} y1={y(Math.max(s.mn, Math.min(0, s.mx)))} y2={y(Math.max(s.mn, Math.min(0, s.mx)))} style={{ stroke: AXIS }} />);
    const every = Math.max(1, Math.ceil((Math.max(0, ...Array.from({ length: n }, (_, j) => tw(names(j), fs))) + 6) / band));
    for (let j = 0; j < n; j += every) body.push(T(pl + band * (j + 0.5), pb + fs, names(j), { anchor: "middle" }));
    body.push(<rect data-part="plot" x={pl} y={pt} width={pr - pl} height={pb - pt} fill="transparent" />);
    return { y, band, pl };
  };
  if (!empty && c.kind === "waterfall") {
    const st = sh!.steps ?? [], lo = Math.min(0, ...st.flatMap(x => [x[0], x[1]])), hi = Math.max(0, ...st.flatMap(x => [x[0], x[1]]));
    const { y, band, pl } = axes(lo, hi, st.length, j => cats[j] ?? "");
    const tone = [themed(COL.green), themed(COL.red), col(0)];
    st.forEach(([a, b, k], j) => {
      const x = pl + band * j + band * 0.18, w = band * 0.64, y0 = Math.min(y(a), y(b)), h = Math.max(1, Math.abs(y(a) - y(b)));
      body.push(<rect data-part="s0" data-j={j} x={x} y={y0} width={w} height={h} style={{ fill: tone[k] }}><title>{`${cats[j] ?? ""}: ${fmtNum(k === 2 ? b : b - a, fmt)}`}</title></rect>);
      if (j + 1 < st.length) body.push(<line x1={x + w} x2={x + band} y1={y(b)} y2={y(b)} style={{ stroke: AXIS }} stroke-dasharray="2 2" />);
      if (c.labels || c.series[0]?.labels) body.push(T(x + w / 2, y0 - fs * 0.7, fmtNum(k === 2 ? b : b - a, fmt), { anchor: "middle", size: fs * 0.9 }));
    });
    // A key for rise, fall and total.
    let lx = left; for (const [t, k] of [["Increase", 0], ["Decrease", 1], ["Total", 2]] as [string, number][]) { els.push(<rect x={lx} y={H - 12} width="9" height="9" style={{ fill: tone[k] }} />); els.push(T(lx + 13, H - 7.5, t, { size: fs * 0.9 })); lx += tw(t, fs * 0.9) + 30; }
  } else if (!empty && c.kind === "box") {
    const bx = sh!.boxes ?? [], all = [...bx.flat(), ...(sh!.outliers ?? []).flat()], names = d?.names ?? [];
    const { y, band, pl } = axes(Math.min(...all), Math.max(...all), bx.length, j => names[j] ?? "");
    bx.forEach(([lo, q1, md, q3, hi, mean], i) => {
      const cx = pl + band * (i + 0.5), w = Math.min(60, band * 0.5), k = col(i);
      body.push(<g data-part={`s${i}`}><title>{`${names[i] ?? ""}\nMax ${fmtNum(hi, fmt)} · Q3 ${fmtNum(q3, fmt)} · Median ${fmtNum(md, fmt)} · Q1 ${fmtNum(q1, fmt)} · Min ${fmtNum(lo, fmt)} · Mean ${fmtNum(mean, fmt)}`}</title>
        <line x1={cx} x2={cx} y1={y(hi)} y2={y(q3)} style={{ stroke: k }} /><line x1={cx} x2={cx} y1={y(q1)} y2={y(lo)} style={{ stroke: k }} />
        <line x1={cx - w / 4} x2={cx + w / 4} y1={y(hi)} y2={y(hi)} style={{ stroke: k }} /><line x1={cx - w / 4} x2={cx + w / 4} y1={y(lo)} y2={y(lo)} style={{ stroke: k }} />
        <rect x={cx - w / 2} y={y(q3)} width={w} height={Math.max(1, y(q1) - y(q3))} style={{ fill: k, "fill-opacity": 0.22, stroke: k }} stroke-width="1.2" />
        <line x1={cx - w / 2} x2={cx + w / 2} y1={y(md)} y2={y(md)} style={{ stroke: k }} stroke-width="2" />
        <path d={`M${cx - 3.5} ${y(mean)}h7M${cx} ${y(mean) - 3.5}v7`} style={{ stroke: k }} stroke-width="1.4" />
        {(sh!.outliers?.[i] ?? []).map(o => <circle cx={cx} cy={y(o)} r="2.6" style={{ fill: BG, stroke: k }} stroke-width="1.2" />)}</g>);
    });
  } else if (!empty && c.kind === "funnel") {
    const n = v.length, rowH = (bottom - top) / Math.max(1, n), mx = Math.max(...v.map(Math.abs), 1e-9), lw = Math.min((right - left) * 0.3, Math.max(0, ...cats.map(t => tw(t, fs))) + 10), x0 = left + lw, wid = right - x0;
    v.forEach((x, j) => {
      if (!x) { body.push(T(x0 - 8, top + rowH * (j + 0.5), cats[j] ?? "", { anchor: "end", color: AXIS })); return; }
      const w = Math.max(2, (Math.abs(x) / mx) * wid), yy = top + rowH * j, cx = x0 + wid / 2;
      body.push(<rect data-part="s0" data-j={j} x={cx - w / 2} y={yy + rowH * 0.1} width={w} height={rowH * 0.8} style={{ fill: col(0), "fill-opacity": 1 - (0.55 * j) / Math.max(1, n) }}><title>{`${cats[j] ?? ""}: ${fmtNum(x, fmt)} (${Math.round((sh!.share?.[j] ?? 0) * 100)}%)`}</title></rect>);
      body.push(T(x0 - 8, yy + rowH / 2, cats[j] ?? "", { anchor: "end" }));
      body.push(T(cx, yy + rowH / 2, `${fmtNum(x, fmt)}${j ? ` · ${Math.round((sh!.share?.[j] ?? 0) * 100)}%` : ""}`, { anchor: "middle", bold: true, color: "#FFFFFF" }));
    });
  } else if (!empty && c.kind === "treemap") {
    const pw = right - left, ph = bottom - top;
    (sh!.rects ?? []).forEach(([x, yy, w, h], j) => {
      if (w <= 0 || h <= 0) return;
      const rx = left + x * pw, ry = top + yy * ph, rw = w * pw, rh = h * ph, k = themed(c.series[0]?.pts?.find(q => q.i === j)?.color || PALETTE[j % PALETTE.length]);
      body.push(<rect data-part="s0" data-j={j} x={rx} y={ry} width={rw} height={rh} style={{ fill: k, stroke: BG }} stroke-width="1.5"><title>{`${cats[j] ?? ""}: ${fmtNum(v[j], fmt)}`}</title></rect>);
      if (rw > 40 && rh > fs * 2.6) { body.push(T(rx + 6, ry + fs, cats[j] ?? "", { bold: true, color: "#FFFFFF" })); body.push(T(rx + 6, ry + fs * 2.3, fmtNum(v[j], fmt), { color: "#FFFFFF", size: fs * 0.9 })); }
    });
  }
  return <svg width={W} height={H} viewBox={`0 0 ${W} ${H}`} xmlns="http://www.w3.org/2000/svg" style={{ display: "block", "user-select": "none", ...inkFor(c.bg) }}>
    <rect data-part="area" x="0" y="0" width={W} height={H} style={{ fill: c.bg || BG }} />{body}{els}
    {empty ? T(W / 2, H / 2, "No data in the chart's ranges yet", { anchor: "middle", color: AXIS }) : null}
    {p.sel === "area" ? <rect x="1" y="1" width={W - 2} height={H - 2} fill="none" stroke="var(--blue, #2F6FCF)" stroke-width="1.2" pointer-events="none" /> : null}
  </svg>;
};
