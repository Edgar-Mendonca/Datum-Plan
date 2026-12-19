// Sheets beyond values: tables (header, banded rows, total row; they grow with their data), in-cell
// visuals (tick boxes, sparklines, icon sets), the outline band for grouped rows and columns, Show
// Formulas and the arrows of Trace Precedents and Dependents. The engine works out the values, the
// sparklines' data, the outlines and what a cell reads (sheetvis.rs); this draws them.
import { For, JSX, Show, createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { SheetData, SheetTable } from "./api";
import { act, call, openMenu, toast, Item, openDialog } from "./store";
import { Dialog, Row } from "./ui";
import { CellIcon, Look } from "./condfmt";
import { themed } from "./palette";

type Rect = { r0: number; c0: number; r1: number; c1: number };
const parse = (s: string): [number, number] | null => { const m = /^\$?([A-Z]+)\$?(\d+)$/.exec(s.trim().toUpperCase()); if (!m) return null; let c = 0; for (const ch of m[1]) c = c * 26 + ch.charCodeAt(0) - 64; return [+m[2] - 1, c - 1]; };
export const rect = (g: string): Rect | null => { const [a, b = a] = g.split(":"), p = parse(a), q = parse(b); return p && q ? { r0: Math.min(p[0], q[0]), c0: Math.min(p[1], q[1]), r1: Math.max(p[0], q[0]), c1: Math.max(p[1], q[1]) } : null; };
const name = (c: number) => { let s = ""; c += 1; while (c > 0) { const m = (c - 1) % 26; s = String.fromCharCode(65 + m) + s; c = Math.floor((c - 1) / 26); } return s; };
const a1 = (r: number, c: number) => `${name(c)}${r + 1}`;

/** Show Formulas (Ctrl+`): cells show what was typed instead of the results. */
export const [showFormulas, setShowFormulas] = createSignal(false);
/** The arrows of Trace Precedents and Dependents: from a cell to a range (or another sheet, "Data!C3"). */
export const [arrows, setArrows] = createSignal<{ from: string; to: string; dep: boolean }[]>([]);

// ---------- tables ----------
const ACCENT: Record<string, string> = { "": "#0B5CAD", green: "#2E9D57", orange: "#D9701A", grey: "#7D8794" };
export const TABLE_STYLES: [string, string][] = [["", "Blue"], ["green", "Green"], ["orange", "Orange"], ["grey", "Grey"]];
/** Each table as drawn: its stored range, grown down over the rows a formula spills into below it. */
export const liveTables = (sh: SheetData | undefined, has: (a: string) => boolean) => (sh?.tables ?? []).flatMap(t => {
  const g = rect(t.range); if (!g) return [];
  let r1 = g.r1;
  if (!t.total) while (r1 - g.r1 < 5000 && Array.from({ length: g.c1 - g.c0 + 1 }, (_, i) => g.c0 + i).some(c => has(a1(r1 + 1, c)))) r1++;
  return [{ t, ...g, r1 }];
});
export type Live = ReturnType<typeof liveTables>[number];
/** A cell's look from the table it is in: the heading row in the accent, banded rows, the total row. */
export const tableCss = (list: Live[], r: number, c: number): JSX.CSSProperties => {
  const x = list.find(g => r >= g.r0 && r <= g.r1 && c >= g.c0 && c <= g.c1); if (!x) return {};
  const col = themed(ACCENT[x.t.style ?? ""] ?? ACCENT[""]);
  if (r === x.r0) return { background: col, color: "#FFFFFF", "font-weight": "600" };
  if (x.t.total && r === x.r1) return { "font-weight": "600", "border-top": `2px double ${col}`, background: `color-mix(in srgb, ${col} 6%, var(--sh-bg))` };
  return !x.t.plain && (r - x.r0) % 2 === 0 ? { background: `color-mix(in srgb, ${col} 9%, var(--sh-bg))` } : {};
};
/** The same look as a cell style string, for printing (light colours, as on paper). */
export const tableStyle = (list: Live[], r: number, c: number) => {
  const x = list.find(g => r >= g.r0 && r <= g.r1 && c >= g.c0 && c <= g.c1); if (!x) return "";
  const h = ACCENT[x.t.style ?? ""] ?? ACCENT[""], tint = (t: number) => "#" + [1, 3, 5].map(i => Math.round(255 - (255 - parseInt(h.slice(i, i + 2), 16)) * t).toString(16).padStart(2, "0")).join("");
  return r === x.r0 ? `b;c:#FFFFFF;f:${h}` : x.t.total && r === x.r1 ? `b;bt:dbl ${h}` : !x.t.plain && (r - x.r0) % 2 === 0 ? `f:${tint(0.1)}` : "";
};
/** The table at a cell, if any. */
export const tableAt = (sh: SheetData | undefined, r: number, c: number) => (sh?.tables ?? []).find(t => { const g = rect(t.range); return g && r >= g.r0 && r <= g.r1 && c >= g.c0 && c <= g.c1; });

/** Format as Table ▾: a style for the selection (or the block of filled cells around the cursor), then the
 *  options of the table at the cursor: total row, banded rows, filter buttons, convert to cells. */
export const tableMenu = (e: MouseEvent, o: { k: number; sheet: SheetData; sel: Rect; has: (r: number, c: number) => boolean }) => {
  const at = tableAt(o.sheet, o.sel.r0, o.sel.c0);
  const region = (): Rect => {
    let { r0, c0, r1, c1 } = o.sel;
    if (r0 !== r1 || c0 !== c1) return o.sel;
    // One cell: the block of filled cells around it, as a spreadsheet picks it.
    const any = (r: number, a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i).some(c => o.has(r, c));
    const anyC = (c: number, a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i).some(r => o.has(r, c));
    for (let k = 0, grew = true; grew && k < 200; k++) {
      grew = false;
      if (r0 > 0 && any(r0 - 1, c0, c1)) { r0--; grew = true; } if (any(r1 + 1, c0, c1) && r1 - r0 < 20000) { r1++; grew = true; }
      if (c0 > 0 && anyC(c0 - 1, r0, r1)) { c0--; grew = true; } if (anyC(c1 + 1, r0, r1) && c1 - c0 < 400) { c1++; grew = true; }
    }
    return { r0, c0, r1, c1 };
  };
  const put = (x: Partial<SheetTable>) => act({ Sheet: { k: o.k, sheet: { ...o.sheet, tables: (o.sheet.tables ?? []).map(t => (t === at ? { ...t, ...x } : t)), ...(x.nofilter === undefined ? {} : { filter: x.nofilter ? null : { range: (() => { const g = rect(at!.range)!; return `${a1(g.r0, g.c0)}:${a1(g.r1 - (at!.total ? 1 : 0), g.c1)}`; })(), cols: [] } }) } } });
  const make = (style: string, total = false) => { const g = region(); act({ SheetTable: { k: o.k, range: `${a1(g.r0, g.c0)}:${a1(g.r1, g.c1)}`, total, style } }).then(ok => ok && toast("Formatted as a table: type under it or at its right and it grows.")); };
  openMenu(e, [
    ...TABLE_STYLES.map(([v, l]) => ({ label: at ? `${l}` : `${l} table`, swatch: ACCENT[v], on: !!at && (at.style ?? "") === v, run: () => (at ? act({ SheetTable: { k: o.k, range: at.range, total: !!at.total, style: v } }) : make(v)) } as Item)),
    ...(at ? ["-" as const, { label: "Total Row", on: !!at.total, run: () => act({ SheetTable: { k: o.k, range: at.range, total: !at.total, style: at.style ?? "" } }) },
      { label: "Banded Rows", on: !at.plain, run: () => put({ plain: !at.plain }) }, { label: "Filter Buttons", on: !at.nofilter, run: () => put({ nofilter: !at.nofilter }) },
      "-" as const, { label: `Convert ${at.name} to Range`, run: () => act({ SheetTable: { k: o.k, range: at.range, remove: true } }) }] as Item[]
      : ["-" as const, { label: "Table with a Total Row", run: () => make("", true) }] as Item[]),
  ]);
};

// ---------- in-cell visuals ----------
/** A sparkline: line, columns or win/loss marks of the values, in a `w` × `h` box. */
export const Spark = (p: { kind: string; color: string; vals: (number | null)[]; w: number; h: number }) => {
  const v = p.vals, nums = v.filter((x): x is number => x !== null), w = Math.max(10, p.w), h = Math.max(6, p.h);
  if (!nums.length) return null;
  const lo = Math.min(0, ...nums), hi = Math.max(...nums, lo + 1e-9), col = themed(p.color || "#0B5CAD"), neg = themed("#C0392B");
  const n = v.length, bw = w / n, y = (x: number) => h - ((x - (p.kind === "line" ? Math.min(...nums) : lo)) / ((p.kind === "line" ? hi - Math.min(...nums) : hi - lo) || 1)) * h;
  return <svg class="spark" width={w} height={h} viewBox={`0 0 ${w} ${h}`} aria-hidden="true">{
    p.kind === "line" ? (() => {
      const pts = v.map((x, i) => (x === null ? null : [n > 1 ? (i / (n - 1)) * (w - 4) + 2 : w / 2, Math.max(1.5, Math.min(h - 1.5, y(x)))] as [number, number]));
      const last = [...pts].reverse().find(Boolean);
      return <><path d={pts.reduce((d, q, i) => (q ? d + `${d && pts[i - 1] ? "L" : "M"}${q[0].toFixed(1)} ${q[1].toFixed(1)}` : d), "")} fill="none" stroke={col} stroke-width="1.4" stroke-linejoin="round" />
        {last ? <circle cx={last[0]} cy={last[1]} r="1.8" fill={col} /> : null}</>;
    })()
    : p.kind === "winloss" ? v.map((x, i) => (x === null || x === 0 ? null : <rect x={i * bw + bw * 0.15} y={x > 0 ? 1 : h / 2 + 0.5} width={bw * 0.7} height={h / 2 - 1.5} fill={x > 0 ? col : neg} />))
    : v.map((x, i) => (x === null ? null : <rect x={i * bw + bw * 0.15} y={Math.min(y(x), y(0))} width={bw * 0.7} height={Math.max(0.8, Math.abs(y(x) - y(0)))} fill={x < 0 ? neg : col} />))
  }</svg>;
};
/** A tick box for TRUE / FALSE; a click turns it over. */
export const Check = (p: { on: boolean; flip: () => void }) =>
  <span class="cbox" classList={{ on: p.on }} role="checkbox" aria-checked={p.on} title="Click to tick or untick" onMouseDown={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); p.flip(); }}>{p.on ? "✓" : ""}</span>;
/** What a cell shows inside: its text (or its formula, with Show Formulas), with an icon, a sparkline or a tick box. */
export const CellBody = (p: { text: string; input: string; fmt: string; look?: Look; spark?: [string, string, string, (number | null)[]]; w: number; h: number; flip: (v: string) => void }) =>
  <Show when={!p.spark} fallback={<Spark kind={p.spark![1]} color={p.spark![2]} vals={p.spark![3]} w={p.w - 8} h={p.h - 7} />}>
    <Show when={p.fmt === "check" && !showFormulas() && /^(TRUE|FALSE)$/i.test(p.text)} fallback={<>
      {p.look?.icon ? <CellIcon set={p.look.icon[0]} level={p.look.icon[1]} /> : null}
      <span>{showFormulas() && p.input.startsWith("=") ? p.input : p.text}</span></>}>
      <Check on={/^TRUE$/i.test(p.text)} flip={() => p.flip(/^TRUE$/i.test(p.text) ? "FALSE" : "TRUE")} />
    </Show>
  </Show>;

/** Sparklines ▾: a small chart in each selected cell of one row (or column) of the data range. */
export const sparkDialog = (o: { k: number; sheet: SheetData; sel: Rect; guess: string; kind: string }) => openDialog(() => {
  const [src, setSrc] = createSignal(o.guess), [kind, setKind] = createSignal(o.kind);
  const loc = `${a1(o.sel.r0, o.sel.c0)}:${a1(o.sel.r1, o.sel.c1)}`;
  return <Dialog title="Sparklines" okText="OK" help="sheets" ok={() => {
    const s = src().trim().replace(/^=/, "").toUpperCase().replace(/\$/g, ""), g = rect(s.split("!").pop()!);
    if (!g) { toast("Type the data range, such as B2:M10.", false); return false; }
    const n = o.sel.r1 - o.sel.r0 + o.sel.c1 - o.sel.c0 + 1, rows = g.r1 - g.r0 + 1, cols = g.c1 - g.c0 + 1;
    if (n > 1 && rows !== n && cols !== n) { toast(`The data range needs one row (or column) for each of the ${n} cells.`, false); return false; }
    act({ Sheet: { k: o.k, sheet: { ...o.sheet, sparks: [...(o.sheet.sparks ?? []).filter(x => x.cell !== loc), { cell: loc, src: src().trim().replace(/^=/, ""), kind: kind() }] } } });
  }}>
    <div class="form">
      <Row label="Data range"><input value={src()} placeholder="B2:M10" onInput={e => setSrc(e.currentTarget.value)} /></Row>
      <Row label="In the cells"><input value={loc} disabled /></Row>
      <Row label="Type"><select onChange={e => setKind(e.currentTarget.value)}><For each={[["line", "Line"], ["column", "Column"], ["winloss", "Win/Loss"]]}>{([v, l]) => <option value={v} selected={v === kind()}>{l}</option>}</For></select></Row>
    </div>
  </Dialog>;
});

// ---------- outline band ----------
const BAND = 14;
/** The outline band for grouped rows (left of the row numbers) and columns (above the letters): a bracket
 *  over each group with − (or + when collapsed) at the line after it, and the level buttons 1, 2, 3… */
export const OutlineBand = (p: { box: () => HTMLDivElement | undefined; sheet: () => SheetData | undefined; top: (r: number) => number; left: (c: number) => number; zoom: () => number; head: number; hw: number;
  hidden: (cols: boolean, x: number) => boolean; run: (cols: boolean, act: string, from: number, level?: number) => void }) => {
  const lv = (cols: boolean) => Object.entries((cols ? p.sheet()?.col_levels : p.sheet()?.row_levels) ?? {}).map(([x, l]) => [+x, l] as [number, number]).sort((a, b) => a[0] - b[0]);
  const max = (cols: boolean) => Math.max(0, ...lv(cols).map(x => x[1]));
  const rw = () => (max(false) ? (max(false) + 1) * BAND + 4 : 0), ch = () => (max(true) ? (max(true) + 1) * BAND + 4 : 0);
  const [scroll, setScroll] = createSignal<[number, number]>([0, 0]), [size, setSize] = createSignal<[number, number]>([0, 0]);
  createEffect(() => {
    const b = p.box(); if (!b) return;
    b.style.marginLeft = rw() ? `${rw()}px` : ""; b.style.marginTop = ch() ? `${ch()}px` : "";
    const on = () => setScroll([b.scrollTop, b.scrollLeft]), ro = new ResizeObserver(() => setSize([b.clientWidth, b.clientHeight]));
    b.addEventListener("scroll", on); ro.observe(b); on();
    onCleanup(() => { b.removeEventListener("scroll", on); ro.disconnect(); b.style.marginLeft = ""; b.style.marginTop = ""; });
  });
  // Runs of lines at each level or deeper: [level, first, last].
  const runs = (cols: boolean) => {
    const out: [number, number, number][] = [], l = lv(cols);
    for (let k = 1; k <= max(cols); k++) { let a = -1, b = -1; for (const [x, v] of l) { if (v < k) continue; if (a >= 0 && x === b + 1) b = x; else { if (a >= 0) out.push([k, a, b]); a = b = x; } } if (a >= 0) out.push([k, a, b]); }
    return out;
  };
  const z = () => p.zoom();
  return <div class="olwrap">
    <Show when={rw()}><div class="olband rows" style={{ top: `${ch()}px`, width: `${rw()}px`, height: `${size()[1]}px` }}>
      <div class="ollevels" style={{ height: `${p.head * z()}px` }}><For each={Array.from({ length: max(false) + 1 }, (_, i) => i + 1)}>{n => <button title={`Show outline level ${n}`} onClick={() => p.run(false, "level", 0, n)}>{n}</button>}</For></div>
      <For each={runs(false)}>{([l, a, b]) => {
        const y0 = () => (p.head + p.top(a)) * z() - scroll()[0], y1 = () => (p.head + p.top(b + 1)) * z() - scroll()[0], x = (l - 1) * BAND + BAND / 2 + 2, shut = () => p.hidden(false, a) && p.hidden(false, b);
        return <><Show when={!shut()}><i class="olline" style={{ left: `${x}px`, top: `${y0() + 3}px`, height: `${Math.max(0, y1() - y0() - 3)}px` }} /></Show>
          <button class="olbtn" style={{ left: `${x - 6}px`, top: `${y1() + ((p.top(b + 2) - p.top(b + 1)) * z()) / 2 - 6}px` }} title={shut() ? "Show the detail" : "Hide the detail"} onClick={() => p.run(false, shut() ? "expand" : "collapse", a, l)}>{shut() ? "+" : "−"}</button></>;
      }}</For>
    </div></Show>
    <Show when={ch()}><div class="olband cols" style={{ left: `${rw()}px`, height: `${ch()}px`, width: `${size()[0]}px` }}>
      <div class="ollevels" style={{ width: `${p.hw * z()}px` }}><For each={Array.from({ length: max(true) + 1 }, (_, i) => i + 1)}>{n => <button title={`Show outline level ${n}`} onClick={() => p.run(true, "level", 0, n)}>{n}</button>}</For></div>
      <For each={runs(true)}>{([l, a, b]) => {
        const x0 = () => p.left(a) * z() - scroll()[1], x1 = () => p.left(b + 1) * z() - scroll()[1], y = (l - 1) * BAND + BAND / 2 + 2, shut = () => p.hidden(true, a) && p.hidden(true, b);
        return <><Show when={!shut()}><i class="olline h" style={{ top: `${y}px`, left: `${x0() + 3}px`, width: `${Math.max(0, x1() - x0() - 3)}px` }} /></Show>
          <button class="olbtn" style={{ top: `${y - 6}px`, left: `${x1() + ((p.left(b + 2) - p.left(b + 1)) * z()) / 2 - 6}px` }} title={shut() ? "Show the detail" : "Hide the detail"} onClick={() => p.run(true, shut() ? "expand" : "collapse", a, l)}>{shut() ? "+" : "−"}</button></>;
      }}</For>
    </div></Show>
  </div>;
};

// ---------- trace precedents and dependents ----------
/** Trace Precedents (or Dependents) of the active cell: arrows added to those already shown. */
export const trace = async (k: number, cell: string, dependents: boolean) => {
  const list = (await call<string[]>("sheet_trace", { k, cell, dependents })) ?? [];
  if (!list.length) return toast(dependents ? "No formula reads this cell." : "This cell reads no other cells.", false);
  setArrows(a => [...a.filter(x => !(x.from === cell && x.dep === dependents)), ...list.map(to => ({ from: cell, to, dep: dependents }))]);
};
/** The arrows over the grid (in the sheet's own pixels): blue from each precedent to the cell, a box round
 *  a range, a dot at the start; a dashed arrow from a sheet symbol for another sheet or a table. */
export const Arrows = (p: { box: (r: number, c: number) => [number, number, number, number] }) => {
  const mid = (a: string) => { const g = rect(a); if (!g) return null; const [x, y] = p.box(g.r0, g.c0), [x2, y2, w2, h2] = p.box(g.r1, g.c1); return { g, x, y, w: x2 + w2 - x, h: y2 + h2 - y }; };
  const list = createMemo(() => arrows().map(a => {
    const f = mid(a.from); if (!f) return null;
    const off = a.to.includes("!") || !rect(a.to), t = off ? { x: f.x - 34, y: f.y - 26, w: 16, h: 12, g: null } : mid(a.to)!;
    const [sx, sy] = [t.x + Math.min(t.w, 60) / 2, t.y + Math.min(t.h, 22) / 2], [ex, ey] = [f.x + Math.min(f.w, 60) / 2, f.y + f.h / 2];
    return a.dep ? { off, t, x1: ex, y1: ey, x2: sx, y2: sy, label: a.to } : { off, t, x1: sx, y1: sy, x2: ex, y2: ey, label: a.to };
  }).filter(Boolean));
  return <Show when={arrows().length}><svg class="traces" aria-hidden="true">
    <defs><marker id="trhead" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L8 4L0 8z" fill="var(--sh-accent)" /></marker></defs>
    <For each={list()}>{a => <g>
      {a!.off ? <g><rect x={a!.t.x} y={a!.t.y} width="16" height="12" fill="var(--sh-bg)" stroke="var(--sh-accent)" /><path d={`M${a!.t.x + 3} ${a!.t.y + 4}h10M${a!.t.x + 3} ${a!.t.y + 8}h10`} stroke="var(--sh-accent)" /><title>{a!.label}</title></g>
        : a!.t.w > 0 && (a!.t.g!.r0 !== a!.t.g!.r1 || a!.t.g!.c0 !== a!.t.g!.c1) ? <rect x={a!.t.x} y={a!.t.y} width={a!.t.w} height={a!.t.h} fill="none" stroke="var(--sh-accent)" stroke-width="1.5" /> : null}
      <circle cx={a!.x1} cy={a!.y1} r="2.6" fill="var(--sh-accent)" />
      <line x1={a!.x1} y1={a!.y1} x2={a!.x2} y2={a!.y2} stroke="var(--sh-accent)" stroke-width="1.5" stroke-dasharray={a!.off ? "4 3" : undefined} marker-end="url(#trhead)" />
    </g>}</For>
  </svg></Show>;
};

/** The auditing and in-cell commands of the ribbon, for the sheet's API. */
export const visApi = (o: { k: () => number; sheet: () => SheetData; sel: () => Rect; cur: () => [number, number]; has: (r: number, c: number) => boolean; shown: (r: number, c: number) => string; focus: () => void }) => ({
  tableMenu: (e: MouseEvent) => tableMenu(e, { k: o.k(), sheet: o.sheet(), sel: o.sel(), has: o.has }),
  sparklines: (kind = "line") => {
    const g = o.sel(); let c = g.c0 - 1;
    // The numbers just left of the cells (or above, for a row of cells) are the guess.
    const num = (r: number, c2: number) => o.shown(r, c2) !== "" && !isNaN(+o.shown(r, c2).replace(/[,%$\s]/g, ""));
    if (g.c0 === g.c1) { while (c >= 0 && num(g.r0, c)) c--; }
    const guess = g.c0 === g.c1 && c < g.c0 - 1 ? `${a1(g.r0, c + 1)}:${a1(g.r1, g.c0 - 1)}` : "";
    sparkDialog({ k: o.k(), sheet: o.sheet(), sel: g, guess, kind: typeof kind === "string" ? kind : "line" });
  },
  clearSparks: () => { const g = o.sel(); act({ Sheet: { k: o.k(), sheet: { ...o.sheet(), sparks: (o.sheet().sparks ?? []).filter(x => { const r = rect(x.cell); return !r || r.r1 < g.r0 || r.r0 > g.r1 || r.c1 < g.c0 || r.c0 > g.c1; }) } } }); },
  checkboxes: () => {
    const g = o.sel(), cells: [string, string][] = [];
    for (let r = g.r0; r <= Math.min(g.r1, g.r0 + 5000); r++) for (let c = g.c0; c <= Math.min(g.c1, g.c0 + 200); c++) if (!/^(TRUE|FALSE)$/i.test(o.shown(r, c))) cells.push([a1(r, c), "FALSE"]);
    const all: [string, string][] = []; for (let r = g.r0; r <= Math.min(g.r1, g.r0 + 5000); r++) for (let c = g.c0; c <= Math.min(g.c1, g.c0 + 200); c++) all.push([a1(r, c), ""]);
    act({ Batch: [{ SheetCells: { k: o.k(), cells: all, fmt: "check" } }, ...(cells.length ? [{ SheetCells: { k: o.k(), cells, fmt: null } }] : [])] });
  },
  group: (cols: boolean, act2 = "group") => { const g = o.sel(); act({ SheetOutline: { k: o.k(), cols, from: cols ? g.c0 : g.r0, to: cols ? g.c1 : g.r1, act: act2 } }); },
  showFormulas: () => { setShowFormulas(!showFormulas()); o.focus(); },
  formulasShown: () => showFormulas(),
  tracePrecedents: () => trace(o.k(), a1(...o.cur()), false),
  traceDependents: () => trace(o.k(), a1(...o.cur()), true),
  removeArrows: () => setArrows([]),
  arrowsOn: () => arrows().length > 0,
});
/** The Group ▾ menu: rows or columns, ungroup, and showing or hiding the detail of the group at the cursor. */
export const groupItems = (A: ReturnType<typeof visApi> | undefined): Item[] => [
  { label: "Group Rows", keys: "Alt+Shift+→", run: () => A?.group(false) }, { label: "Group Columns", run: () => A?.group(true) }, "-",
  { label: "Ungroup Rows", keys: "Alt+Shift+←", run: () => A?.group(false, "ungroup") }, { label: "Ungroup Columns", run: () => A?.group(true, "ungroup") }, "-",
  { label: "Hide Detail", run: () => A?.group(false, "collapse") }, { label: "Show Detail", run: () => A?.group(false, "expand") },
];
export const openGroupMenu = (e: MouseEvent, A: ReturnType<typeof visApi> | undefined) => openMenu(e, groupItems(A));
