// Spreadsheet tabs inside the plan (dashboards, quantities, estimates, vendor lists). They work like
// a spreadsheet: type = and click cells to build a formula, functions are suggested as you type, the fill
// handle and paste carry formulas along, and the plan is read live by name: Tasks[Finish],
// Resources[Country], ProjectFinish. The GridCraft engine (in crates/core) calculates everything.
import { JSX, For, Index, Show, batch, createEffect, createMemo, createResource, createSignal, onCleanup, onMount, on } from "solid-js";
import { SheetOut, SheetData, SheetPage } from "./api";
import { act, call, grid, P, tick, openMenu, toast, Item, out, setOut, kept } from "./store";
import { tx } from "./i18n";
import type { Out } from "./api";
import * as F from "./fmt";
import { parseTsv, toTsv, transpose, series, clip, asDate } from "./cells";
import { createSel } from "./selection";
import { Catalog, ERRORS, Suggestion, a1, blankStrings, callAt, canPoint, colName, cycleAnchor, refs, sheetRef, sigArgs, suggest } from "./formulas";
import { CountryList, FlagText } from "./flags";
import { SheetImage } from "./api";
import { pictureMenu, picData } from "./pictures";
import { ChartLayer, ChartPane, chartSel, setChartSel, fmtChart, setFmtChart, chartPart, setChartPart, withPoint } from "./sheetcharts";
import { PickBar } from "./charttools";
import { ChartData, ChartDef, chartFrom } from "./xchart";
import { autoHeights, fitBox, sheetK, setSheetK, sheetMode, setSheetMode, sheetZoom, zoomSheet } from "./sheetlayout";
import { sheetPages, SheetPagesView, pageRoom } from "./print";
import { Icon } from "./ui";
import { askText, askYes, Dialog, Row } from "./ui";
import { condLooks, lookCss, condMenu, bounds as cfBounds } from "./condfmt";
import type { CondRule } from "./api";
import { colorPalette } from "./colors";
import { openDialog, setTab, backstage } from "./store";
import * as X from "./sheetcells";
import * as V from "./sheetvis";
import type { ColFilter, DefName, Validation } from "./api";

const RH = 22, CW = 96, HW = 46;
const DIRS: Record<string, [number, number]> = { ArrowDown: [1, 0], ArrowUp: [-1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
/** Reference colours of the formula being typed: the box on the grid and the reference in the formula bar match. */
const COLORS = [1, 2, 3, 4, 5, 6].map(i => `var(--sh-ref-${i})`);
const parseA1 = (s: string): [number, number] => { const m = s.match(/^([A-Z]+)(\d+)$/)!; let c = 0; for (const ch of m[1]) c = c * 26 + ch.charCodeAt(0) - 64; return [+m[2] - 1, c - 1]; };
/** Brackets left open are closed when Enter is pressed. */
const closeParens = (t: string) => { const b = blankStrings(t); return t + ")".repeat(Math.max(0, (b.match(/\(/g)?.length ?? 0) - (b.match(/\)/g)?.length ?? 0))); };
/** Number formats offered on the toolbar and the cell menu: label and format (spreadsheet format code or our short name). */
export const FORMATS: [string, string][] = [["General", ""], ["Number (1,234.50)", "#,##0.00"], ["Whole number (1,235)", "#,##0"], ["Percent of 1 (0.28 → 28%)", "0%"], ["Percent of 100 (28 → 28%)", '0"%"'],
  ["Currency", "money"], ["Date", "date"], ["Long date (30 October 2026)", "d mmmm yyyy"], ["Month (Oct-26)", "mmm-yy"], ["Text", "@"], ["Country with flag", "flag"]];
/** One more or one fewer decimal in a format code. */
const decimals = (code: string, d: number) => {
  // Currency becomes its own code ("$"#,##0.00) so its decimals can change too.
  if (code === "money") { const c = P().currency; code = `"${c.symbol}"#,##0${c.decimals ? "." + "0".repeat(c.decimals) : ""}`; }
  if (["date", "flag", "@"].includes(code)) return code;
  if (code === "pct") code = "0.0%";
  return (code || "0").split(";").map(sec => sec.replace(/0(\.(0+))?(?=[^0.]*$)/, (_m, _x, zs?: string) => { const n = Math.max(0, (zs?.length ?? 0) + d); return n ? `0.${"0".repeat(n)}` : "0"; })).join(";");
};
/** The last copy inside Sheets: typed inputs (formulas move when pasted elsewhere) and where they came from. */
const sclip = { merges: [] as { r0: number; c0: number; r1: number; c1: number }[], text: "", inputs: [] as string[][], styles: [] as string[][], fmts: [] as string[][], k: 0, r0: 0, c0: 0, cut: false };

/** Cell styles (palette after GridCraft's built-in styles). */
export const CELL_STYLES: [string, string][] = [
  ["Normal", ""], ["Good", "c:#006100;f:#C6EFCE"], ["Bad", "c:#9C0006;f:#FFC7CE"], ["Neutral", "c:#9C5700;f:#FFEB9C"],
  ["Calculation", "b;c:#FA7D00;f:#F2F2F2;bt:thin #7F7F7F;bb:thin #7F7F7F;bl:thin #7F7F7F;br:thin #7F7F7F"], ["Check Cell", "b;c:#FFFFFF;f:#A5A5A5;bt:dbl #3F3F3F;bb:dbl #3F3F3F;bl:dbl #3F3F3F;br:dbl #3F3F3F"],
  ["Input", "c:#3F3F76;f:#FFCC99;bt:thin #7F7F7F;bb:thin #7F7F7F;bl:thin #7F7F7F;br:thin #7F7F7F"], ["Output", "b;c:#3F3F3F;f:#F2F2F2;bt:thin #3F3F3F;bb:thin #3F3F3F;bl:thin #3F3F3F;br:thin #3F3F3F"],
  ["Note", "f:#FFFFCC;bt:thin #B2B2B2;bb:thin #B2B2B2;bl:thin #B2B2B2;br:thin #B2B2B2"], ["Warning Text", "c:#FF0000"], ["Explanatory Text", "i;c:#7F7F7F"], ["Linked Cell", "c:#FA7D00;bb:dbl #FF8001"],
  ["Title", "b;c:#0C1A2B;z:24"], ["Heading 1", "b;c:#0C1A2B;z:20;bb:thick #0B5CAD"], ["Heading 2", "b;c:#0C1A2B;z:17;bb:thick #9DC3E6"], ["Heading 3", "b;c:#0C1A2B;z:14;bb:med #BDD7EE"], ["Heading 4", "b;c:#0C1A2B"],
  ["Total", "b;bt:thin #0B5CAD;bb:dbl #0B5CAD"], ["Accent", "b;c:#FFFFFF;f:#0B5CAD"], ["Accent, light", "c:#0C1A2B;f:#DDEBF7"],
];
/** The cell style gallery: sections of styles. Accents use the family colours, at 20, 40 and 60 % strength and full. */
const ACCENTS: [string, string][] = [["Blue", "#0B5CAD"], ["Orange", "#E67E22"], ["Green", "#1E8449"], ["Purple", "#7D3C98"], ["Teal", "#138D90"], ["Red", "#C0392B"]];
const tint = (h: string, t: number) => "#" + [1, 3, 5].map(i => Math.round(parseInt(h.slice(i, i + 2), 16) + (255 - parseInt(h.slice(i, i + 2), 16)) * (1 - t)).toString(16).padStart(2, "0")).join("").toUpperCase();
export const STYLE_SECTIONS: [string, [string, string][]][] = [
  ["Good, bad and neutral", CELL_STYLES.filter(x => ["Normal", "Good", "Bad", "Neutral"].includes(x[0]))],
  ["Data and checks", CELL_STYLES.filter(x => ["Calculation", "Check Cell", "Input", "Output", "Note", "Warning Text", "Explanatory Text", "Linked Cell"].includes(x[0]))],
  ["Titles and headings", CELL_STYLES.filter(x => ["Title", "Heading 1", "Heading 2", "Heading 3", "Heading 4", "Total"].includes(x[0]))],
  ...[0.2, 0.4, 0.6, 1].map(t => [t < 1 ? `Accents, ${t * 100} %` : "Accents", ACCENTS.map(([n, c]) => [t < 1 ? `${n} ${t * 100} %` : n, t < 1 ? `c:#0C1A2B;f:${tint(c, t)}` : `b;c:#FFFFFF;f:${c}`] as [string, string])] as [string, [string, string][]]),
];
/** Standard tab and line colours. */
export const STD_COLORS = ["#C00000", "#FF0000", "#FFC000", "#FFFF00", "#92D050", "#00B050", "#00B0F0", "#0070C0", "#002060", "#7030A0", "#000000", "#7F7F7F"];
/** What the Sheet Tools ribbon tab can do on the sheet shown (set while Sheets is open). */
export type SheetApi = Record<string, (...a: any[]) => unknown> & { frozen: () => boolean; pen: () => [string, string]; page: () => SheetPage; setPage: (x: Partial<SheetPage>) => Promise<unknown> };
export const [sheetApi, setSheetApi] = createSignal<SheetApi | null>(null);

/** The sheet tab shown (also what File › Print prints). */
export { sheetK, setSheetK };
export const Sheets = () => {
  const k = sheetK, setK = setSheetK;
  const [data] = createResource(() => [tick(), k(), P().sheets.length], () => (P().sheets.length ? call<SheetOut>("sheet_view", { k: Math.min(k(), P().sheets.length - 1) }) : undefined));
  const [cat] = createResource(() => `${P().fields.length}|${(P().names ?? []).map(n => `${n.name} ${n.formula} ${n.comment ?? ""} ${n.sheet ?? ""}`).join("|")}`, () => call<Catalog>("sheet_catalog"));
  const cells = createMemo(() => new Map((data()?.cells ?? []).map(c => [c[0], c])));
  const sheet = () => P().sheets[k()];
  const looks = createMemo(() => condLooks(sheet(), cells(), data()?.cond));
  const tables = createMemo(() => V.liveTables(sheet(), a => !!cells().get(a)?.[2])), sparks = createMemo(() => new Map((data()?.sparks ?? []).map(x => [x[0], x])));
  const input = (kk: number, r: number, c: number) => P().sheets[kk]?.cells[a1(r, c)] ?? "";
  const fmtOf = (r: number, c: number) => sheet()?.fmt?.[a1(r, c)] ?? "";
  // Editing: the text, the cell it goes to (which may be on another tab while pointing), the caret,
  // the reference last added by clicking (a drag replaces it), and the chosen suggestion.
  const [edit, setEdit] = createSignal<string | null>(null);
  const [home, setHome] = createSignal<{ k: number; r: number; c: number } | null>(null);
  const [caret, setCaret] = createSignal(0);
  const [point, setPoint] = createSignal<{ start: number; end: number } | null>(null);
  const [sug, setSug] = createSignal(0), [hideSug, setHideSug] = createSignal(false);
  const [quick, setQuick] = createSignal(false);
  const [top, setTop] = createSignal(0);
  const [h, setH] = createSignal(600);
  const [tw, setTw] = createSignal<[number, number] | null>(null);
  // The grid reaches past the used cells, and grows as you go further (by keys or by scrolling).
  const [reach, setReach] = createSignal<[number, number]>([0, 0]);
  const nrows = () => Math.max(200, (data()?.rows ?? 0) + 30, reach()[0] + 40), ncols = () => Math.max(26, (data()?.cols ?? 0) + 6, reach()[1] + 8);
  /** Rows the AutoFilter leaves out: copy, clear, fill and formats skip them, as in a spreadsheet. */
  const fltRows = createMemo(() => new Set(sheet()?.filter ? data()?.filtered ?? [] : []));
  const eachShown = (f: (r: number, c: number) => void, max?: number) => S.each((r, c) => { if (!fltRows().has(r)) f(r, c); }, max);
  const hidR = createMemo(() => new Set([...(sheet()?.hide_rows ?? []), ...fltRows()])), hidC = createMemo(() => new Set(sheet()?.hide_cols ?? []));
  const width = (c: number) => (hidC().has(c) ? 0 : tw()?.[0] === c ? tw()![1] : sheet()?.widths?.[c] ?? CW);
  const lefts = createMemo(() => { let x = HW; return Array.from({ length: ncols() }, (_, c) => { const l = x; x += width(c); return l; }); });
  // Row heights: tops[r] is where row r starts (below the header); a row being dragged uses th.
  const [th, setTh] = createSignal<[number, number] | null>(null);
  // Rows grow to fit a bigger font or wrapped text, unless their height was set by hand.
  const auto = createMemo(() => autoHeights(sheet(), a => cells().get(a)?.[2] ?? "", cells().keys()));
  const rh = (r: number) => (hidR().has(r) ? 0 : th()?.[0] === r ? th()![1] : sheet()?.heights?.[r] ?? auto().get(r) ?? RH);
  const tops = createMemo(() => { let y = 0; const t = new Array<number>(nrows() + 1); for (let r = 0; r <= nrows(); r++) { t[r] = y; y += rh(r); } return t; });
  const top_ = (r: number) => tops()[Math.min(r, nrows())] ?? r * RH;
  /** The row at y (px below the header). */
  const rowAt = (y: number) => { const t = tops(); let lo = 0, hi = nrows() - 1; if (y < 0) return -1; while (lo < hi) { const m = (lo + hi + 1) >> 1; if (t[m] <= y) lo = m; else hi = m - 1; } return lo; };
  // Merged ranges: the top-left cell shows across the range.
  const merges = createMemo(() => (sheet()?.merges ?? []).map(m => { const [a, b = a] = m.split(":"); const [r0, c0] = parseA1(a), [r1, c1] = parseA1(b); return { r0, c0, r1, c1 }; }));
  const mergeAt = (r: number, c: number) => merges().find(m => r >= m.r0 && r <= m.r1 && c >= m.c0 && c <= m.c1);
  let box!: HTMLDivElement, cellEl: HTMLInputElement | HTMLTextAreaElement | undefined, barEl!: HTMLTextAreaElement, lastEl: "cell" | "bar" = "cell";
  const ro = new ResizeObserver(() => setH(box.clientHeight));
  // The shared grid engine's selection (as in the task sheet): several ranges, whole rows and columns.
  const S = createSel(() => [nrows() - 1, ncols()], (r, c) => reveal(r, c));
  const cur = (): [number, number] => [S.cur().row, S.cur().col];
  const end = (): [number, number] => { const g = S.ranges()[S.ranges().length - 1]; return g ? [g.r1, g.c1] : cur(); };
  const setCur = ([r, c]: [number, number]) => { S.setCur({ row: r, col: c }); S.setRanges([{ r0: r, c0: c, r1: r, c1: c }]); };
  const setEnd = ([r, c]: [number, number]) => S.drag(r, c);
  const reveal = (r: number, c: number) => {
    if (r > reach()[0] - 10 || c > reach()[1] - 4) setReach([Math.max(reach()[0], r), Math.max(reach()[1], c)]);
    if (!box) return;
    const [fr, fc] = frozen(), y0 = top_(fr), x0 = lefts()[fc] ?? HW;
    const z = sheetZoom();
    if (r >= fr) { if ((top_(r) - y0) * z < box.scrollTop) box.scrollTop = (top_(r) - y0) * z; else if ((top_(r + 1) + RH) * z > box.scrollTop + box.clientHeight - 24) box.scrollTop = (top_(r + 1) + RH) * z - box.clientHeight + 24; }
    if (c >= fc) { const l = lefts()[c] ?? 0, w = width(c); if ((l - x0) * z < box.scrollLeft) box.scrollLeft = (l - x0) * z; else if ((l + w) * z > box.scrollLeft + box.clientWidth - 16) box.scrollLeft = (l + w) * z - box.clientWidth + 16; }
  };
  // The number format the Format Painter copied (with the style).
  let paintFmt: string | null = null;
  createEffect(() => { if (F.painter() !== null && F.target() === fmtTarget) paintFmt = fmtOf(...cur()); });
  const fmtTarget: F.Target = {
    get: () => { const st = sheet()?.style ?? {}, out: [string, string][] = []; eachShown((r, c) => out.push([a1(r, c), st[a1(r, c)] ?? ""]), 20000); return out; },
    set: list => act({ SheetStyle: { k: k(), cells: list } }),
    paste: (what, tr) => pasteSpecial(what, tr),
  };
  onMount(() => { if (box) ro.observe(box); F.setTarget(fmtTarget); });
  onCleanup(() => { ro.disconnect(); if (F.target() === fmtTarget) F.setTarget(null); if (edit() !== null) commit(null); });
  const range = () => { const g = S.last(); return [g.r0, g.c0, g.r1, g.c1]; };
  // Average, Count, Sum, Min, Max and Numerical count of the selection, for the status bar (hidden rows and columns left out).
  const stats = createMemo(() => {
    const gs = S.ranges().map(g => [Math.min(g.r0, g.r1), Math.min(g.c0, g.c1), Math.max(g.r0, g.r1), Math.max(g.c0, g.c1)]);
    if (gs.length === 1 && gs[0][0] === gs[0][2] && gs[0][1] === gs[0][3]) return null;
    let n = 0, m = 0, sum = 0, min = Infinity, max = -Infinity;
    for (const [a, , shown, , v] of cells().values()) {
      if (shown === "") continue;
      const [r, c] = parseA1(a);
      if (!gs.some(g => r >= g[0] && r <= g[2] && c >= g[1] && c <= g[3]) || hidR().has(r) || hidC().has(c)) continue;
      n++; if (typeof v === "number") { m++; sum += v; min = Math.min(min, v); max = Math.max(max, v); }
    }
    return n ? { count: n, nums: m, sum, avg: m ? sum / m : null, min: m ? min : null, max: m ? max : null } : null;
  });
  // Copy and Cut mark the cells copied with a moving dashed line until Escape, typing or the paste of a cut.
  const [ants, setAnts] = createSignal<{ k: number; r0: number; c0: number; r1: number; c1: number; cut: boolean } | null>(null);
  const inR = S.inRange;
  const put = async (list: [string, string][], kk = k()) => { if (list.length) await act({ SheetCells: { k: kk, cells: list, fmt: null } }); };
  const go = (r: number, c: number, ext = false, add = false) => S.pick(r, c, ext, add);

  // ---------- editing ----------
  const el = () => (lastEl === "cell" && cellEl?.isConnected ? cellEl : barEl);
  const startEdit = (text: string, r = cur()[0], c = cur()[1], typed = false) => batch(() => { setAnts(null); setHome({ k: k(), r, c }); setEdit(text); setCaret(text.length); setPoint(null); setSug(0); setHideSug(false); setQuick(typed); });
  const setText = (t: string, at: number) => {
    batch(() => { setEdit(t); setCaret(at); setSug(0); });
    const e = el();
    queueMicrotask(() => { if (!e) return; e.value = t; e.focus(); e.setSelectionRange(at, at); });
  };
  const cancel = () => { const hm = home(); batch(() => { setEdit(null); setHome(null); setPoint(null); }); if (hm && hm.k !== k()) setK(hm.k); box?.focus(); };
  /** Saves the typed text into the cell being edited; `move` then moves the cursor (null: stay put). */
  const commit = async (move: [number, number] | null, cycle = false) => {
    const v = edit(), hm = home();
    if (v === null || !hm) return;
    batch(() => { setEdit(null); setHome(null); setPoint(null); });
    if (hm.k !== k()) setK(hm.k);
    // "+A1*2" or "-SUM(B:B)" starts a formula, as in a spreadsheet; "-5" stays a number.
    const v2 = /^[+-](?=[A-Za-z$(])/.test(v) ? `=${v}` : v;
    const val = v2.startsWith("=") && v2.length > 1 ? closeParens(v2) : v2;
    const li = hm.k === k() ? validAt(hm.r, hm.c) : -1, vd = li >= 0 ? sheet().valid![li] : undefined, allowed = vd && !vd.kind ? listOf(li) : [];
    const back = () => { setEdit(v); setHome(hm); };
    if (vd && !vd.kind && val && !val.startsWith("=") && !allowed.some(x => x.toLowerCase() === val.toLowerCase())) {
      if (!vd.warn) { toast(vd.error || `This cell takes a value from its list: ${allowed.slice(0, 8).join(", ")}${allowed.length > 8 ? "…" : ""}.`); back(); return; }
      toast(vd.error || "That value is not in the cell's list.");
    }
    // Numbers, dates, times and lengths: the engine checks the value as it will read it.
    if (vd?.kind && vd.kind !== "any" && val && val !== input(hm.k, hm.r, hm.c)) {
      // Keys typed while the engine checks the value wait, then go where the cursor lands.
      hold++;
      try {
        const bad = await call<[string, boolean] | null>("sheet_check", { k: hm.k, cell: a1(hm.r, hm.c), input: val });
        if (bad && (!bad[1] ? (toast(bad[0]), true) : !(await askYes("Data Validation", `${bad[0]} Keep this value anyway?`, "Keep")))) { back(); return; }
      } finally { hold--; queueMicrotask(flush); }
    }
    if (move) { step(move[0], move[1], hm.r, hm.c, cycle); box?.focus(); }
    if (val !== input(hm.k, hm.r, hm.c)) await put([[a1(hm.r, hm.c), val]], hm.k);
  };
  /** Enter and Tab (`cycle`): inside a selected range the cursor goes round it, and the range stays; after a run of
   *  Tabs, Enter goes down to the column the run started from. Other moves step over a merged range as one cell. */
  let tabCol: number | null = null;
  const step = (dr: number, dc: number, r: number, c: number, cycle = false) => {
    const b = bounds();
    if (cycle && S.ranges().length === 1 && (b.r0 !== b.r1 || b.c0 !== b.c1) && r >= b.r0 && r <= b.r1 && c >= b.c0 && c <= b.c1) {
      let [nr, nc] = [r + dr, c + dc];
      if (nr > b.r1) [nr, nc] = [b.r0, nc + 1 > b.c1 ? b.c0 : nc + 1]; else if (nr < b.r0) [nr, nc] = [b.r1, nc - 1 < b.c0 ? b.c1 : nc - 1];
      if (nc > b.c1) [nr, nc] = [nr + 1 > b.r1 ? b.r0 : nr + 1, b.c0]; else if (nc < b.c0) [nr, nc] = [nr - 1 < b.r0 ? b.r1 : nr - 1, b.c1];
      S.setCur({ row: nr, col: nc }); reveal(nr, nc); return;
    }
    if (cycle && dc) tabCol ??= c;
    const back = cycle && dr > 0 ? tabCol : null;
    if (dr) tabCol = null;
    const m = mergeAt(r, c), [fr, fc] = m ? [dr > 0 ? m.r1 : m.r0, dc > 0 ? m.c1 : m.c0] : [r, c];
    go(Math.max(0, fr + dr), back ?? Math.max(0, fc + dc));
  };
  /** Ctrl+Enter: the text typed goes into every selected cell (formulas move with each cell). */
  const fillSel = async () => {
    const v = edit(), hm = home(); if (v === null || !hm) return;
    batch(() => { setEdit(null); setHome(null); setPoint(null); });
    const val = v.startsWith("=") && v.length > 1 ? closeParens(v) : v, items: [string, number, number][] = [], at: string[] = [];
    eachShown((r, c) => { items.push([val, r - hm.r, c - hm.c]); at.push(a1(r, c)); }, 20000);
    const moved = val.startsWith("=") ? await call<string[]>("formula_shift", { items }) : null;
    await put(at.map((a, i) => [a, moved?.[i] ?? val]));
    box?.focus();
  };
  const typed = (e: HTMLInputElement | HTMLTextAreaElement) => batch(() => { setEdit(e.value); setCaret(e.selectionStart ?? e.value.length); setPoint(null); setSug(0); setHideSug(false); });
  const sugs = createMemo((): Suggestion[] => (edit() === null || hideSug() ? [] : suggest(edit()!, caret(), cat())));
  const accept = (s: Suggestion) => { const t = edit()!; setText(t.slice(0, s.from) + s.insert + t.slice(caret()), s.from + s.insert.length); };
  /** The function the caret is in: its signature split into arguments, the current one marked. */
  const sig = createMemo(() => {
    if (edit() === null || !edit()!.startsWith("=")) return null;
    const c = callAt(edit()!, caret()), f = c && cat()?.functions.find(x => x[0] === c.name);
    if (!c || !f) return null;
    const args = sigArgs(f[1]), dots = args[args.length - 1] === "...";
    return { name: f[0], args, at: dots && c.arg >= args.length - 1 ? args.length - 2 : Math.min(c.arg, args.length - 1), about: f[2] };
  });
  /** The pointing reference's cells: where it was started (ar, ac) and its moving end (r, c). */
  let pref = { ar: 0, ac: 0, r: 0, c: 0 };
  /** Adds (or, while dragging, replaces) a reference at the caret: A1, A1:B5, Sheet2!A1, C:C. */
  const pointText = (ref: string) => {
    const t = edit()!, p = point(), s = p ? p.start : caret(), e = p ? p.end : caret();
    setPoint({ start: s, end: s + ref.length });
    setText(t.slice(0, s) + ref + t.slice(e), s + ref.length);
  };
  const pointTo = (r0: number, c0: number, r1: number, c1: number) => {
    pref = { ar: r0, ac: c0, r: r1, c: c1 };
    const pre = home() && home()!.k !== k() ? `${sheetRef(sheet().name)}!` : "";
    const [a, b] = [a1(Math.min(r0, r1), Math.min(c0, c1)), a1(Math.max(r0, r1), Math.max(c0, c1))];
    pointText(pre + (a === b ? a : `${a}:${b}`));
  };
  const pointing = () => edit() !== null && (point() !== null || canPoint(edit()!, caret()));
  const edKey = (e: KeyboardEvent) => {
    e.stopPropagation();
    const list = sugs();
    if (list.length && (e.key === "ArrowDown" || e.key === "ArrowUp")) { e.preventDefault(); setSug((sug() + (e.key === "ArrowDown" ? 1 : -1) + list.length) % list.length); return; }
    if (list.length && e.key === "Tab") { e.preventDefault(); accept(list[sug()]); return; }
    if (e.key === "F4") { e.preventDefault(); const [t, c] = cycleAnchor(edit()!, caret()); setText(t, c); return; }
    if ((e.ctrlKey || e.metaKey) && (e.key === ";" || e.key === ":")) { e.preventDefault(); const t = edit()!, at = caret(), x = stamp(e.shiftKey); setText(t.slice(0, at) + x + t.slice(at), at + x.length); return; }
    // Alt+Enter: a line break in the cell (not in a country cell, whose box suggests countries).
    if (e.key === "Enter" && e.altKey) { e.preventDefault(); const t = edit()!, x = el(); if (x instanceof HTMLTextAreaElement) { const a = x.selectionStart ?? caret(), b = x.selectionEnd ?? a; setPoint(null); setText(t.slice(0, a) + "\n" + t.slice(b), a + 1); } return; }
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); fillSel(); return; }
    if (e.key === "Enter") { e.preventDefault(); commit([e.shiftKey ? -1 : 1, 0], true); }
    else if (e.key === "Tab") { e.preventDefault(); commit([0, e.shiftKey ? -1 : 1], true); }
    else if (e.key === "Escape") { e.preventDefault(); if (list.length) setHideSug(true); else cancel(); }
    // Point mode: after =, an operator, ( or , the arrows move a reference cursor (Shift+arrows stretch it into a range).
    else if (DIRS[e.key] && !e.altKey && !e.ctrlKey && !e.metaKey && edit()!.startsWith("=") && (point() !== null || (quick() && canPoint(edit()!, caret())))) {
      e.preventDefault();
      const [dr, dc] = DIRS[e.key], hm = home()!, from = point() ? pref : hm.k === k() ? { ar: hm.r, ac: hm.c, r: hm.r, c: hm.c } : { ar: cur()[0], ac: cur()[1], r: cur()[0], c: cur()[1] };
      const r = Math.max(0, from.r + dr), c = Math.max(0, from.c + dc);
      if (e.shiftKey && point()) pointTo(from.ar, from.ac, r, c); else pointTo(r, c, r, c);
      reveal(r, c);
    }
    else if (quick() && !edit()!.startsWith("=") && !edit()!.includes("\n") && DIRS[e.key]) { e.preventDefault(); commit(DIRS[e.key]); }
  };
  const caretOf = (e: Event) => setCaret((e.currentTarget as HTMLInputElement).selectionStart ?? 0);
  const blur = (e: FocusEvent) => { const to = e.relatedTarget as HTMLElement | null; if (to?.closest(".sheetgrid, .fbar, .sheettabs, .dlg, .fhint")) return; if (edit() !== null) commit(null); };
  // While pointing at another tab, the formula bar holds the text.
  createEffect(() => { if (edit() !== null && home() && home()!.k !== k()) { lastEl = "bar"; queueMicrotask(() => { barEl?.focus(); barEl?.setSelectionRange(caret(), caret()); }); } });

  // ---------- keys, clipboard, fill ----------
  const clear = () => { const out: [string, string][] = []; eachShown((r, c) => { if (input(k(), r, c)) out.push([a1(r, c), ""]); }); put(out); };
  /** Keys that arrive while a commit waits for the engine, kept in order and replayed after it. */
  let hold = 0, replaying = false;
  const queued: KeyboardEvent[] = [];
  const flush = () => { if (replaying) return; replaying = true; while (!hold && queued.length) key(queued.shift()!, true); replaying = false; };
  const key = (e: KeyboardEvent, again = false) => {
    if (!again && (hold || queued.length) && !e.repeat) { e.preventDefault(); queued.push(e); return; }
    if (picSel() >= 0 && edit() === null && (e.key === "Delete" || e.key === "Backspace")) { e.preventDefault(); putImgs(imgs().filter((_, j) => j !== picSel())); setPicSel(-1); return; }
    if (chartSel() >= 0 && edit() === null && (e.key === "Delete" || e.key === "Backspace")) {
      // Delete removes the selected part (a series, the title, the legend, an axis) or, with none selected, the chart.
      e.preventDefault();
      const i = chartSel(), c = charts()[i], pt = chartPart(), si = pt.startsWith("s") ? +pt.slice(1) : -1;
      const set = (x: ChartDef) => putCharts(charts().map((y, j) => (j === i ? x : y)));
      if (pt.startsWith("p")) set(withPoint(c, pt, ""));
      else if (si >= 0 && c.series.length > 1) set({ ...c, series: c.series.filter((_, j) => j !== si) });
      else if (pt === "title") set({ ...c, title: "" });
      else if (pt === "legend") set({ ...c, legend: "none" });
      else if (pt === "x" || pt === "y" || pt === "y2") set({ ...c, [pt]: { ...(c[pt] ?? {}), hide: true } });
      else if (!pt || pt === "area") { putCharts(charts().filter((_, j) => j !== i)); setChartSel(-1); setFmtChart(null); }
      setChartPart(""); return;
    }
    if (chartSel() >= 0 && e.key === "Escape") { if (chartPart()) setChartPart(""); else setChartSel(-1); return; }
    // Keys typed before the cell editor has focus still go into it (fast typing loses nothing).
    if (edit() !== null) {
      if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) { e.preventDefault(); const t = edit()!, at = caret(); setText(t.slice(0, at) + e.key + t.slice(at), at + 1); }
      // Enter, Tab, Escape (and arrows while typing) act as in the editor: a fast Tab is not lost.
      else if (["Enter", "Tab", "Escape"].includes(e.key) || e.key.startsWith("Arrow")) edKey(e);
      return;
    }
    if (e.key === "Escape" && ants()) setAnts(null);
    const [r, c] = e.shiftKey ? end() : cur();
    // Arrows step over a merged range as over one cell, and land on its top-left cell.
    const mv = (dr: number, dc: number) => {
      e.preventDefault(); tabCol = null;
      const here = mergeAt(r, c), [fr, fc] = here ? [dr > 0 ? here.r1 : here.r0, dc > 0 ? here.c1 : here.c0] : [r, c];
      let tr = Math.max(0, fr + dr), tc = Math.max(0, fc + dc);
      // Hidden rows and columns are stepped over.
      for (let n = 0; n < 5000 && (hidR().has(tr) || hidC().has(tc)) && tr + Math.sign(dr) >= 0 && tc + Math.sign(dc) >= 0 && (dr || dc); n++) { tr += Math.sign(dr); tc += Math.sign(dc); }
      const m = mergeAt(tr, tc);
      if (m && !e.shiftKey) { go(m.r0, m.c0); setEnd([m.r1, m.c1]); } else go(tr, tc, e.shiftKey);
    };
    const ctrl = e.ctrlKey || e.metaKey;
    if (e.altKey && e.key === "=") { e.preventDefault(); return autoSum("SUM"); }
    if (ctrl && (e.key === "+" || (e.shiftKey && e.key === "="))) { e.preventDefault(); return shiftDlg(false); }
    if (ctrl && !e.shiftKey && e.key === "-") { e.preventDefault(); return shiftDlg(true); }
    if (ctrl && e.key === "1") { e.preventDefault(); return formatDlg(); }
    if (ctrl && (e.key === "`" || e.code === "Backquote")) { e.preventDefault(); return audit.showFormulas(); }
    if (e.altKey && e.shiftKey && (e.key === "ArrowRight" || e.key === "ArrowLeft")) { e.preventDefault(); const g = bounds(); return audit.group(g.r0 === 0 && g.r1 >= nrows() - 2, e.key === "ArrowRight" ? "group" : "ungroup"); }
    if (ctrl && (e.key === ";" || e.key === ":")) { e.preventDefault(); return put([[a1(...cur()), stamp(e.shiftKey)]]); }
    if (ctrl && e.shiftKey && e.key.toLowerCase() === "l") { e.preventDefault(); return toggleFilter(); }
    if (e.key === "F5" || (ctrl && e.key.toLowerCase() === "g")) { e.preventDefault(); return X.goToDialog(goTo); }
    if (e.shiftKey && e.key === "F2") { e.preventDefault(); return editNote(); }
    if (e.altKey && e.key === "ArrowDown") { e.preventDefault(); const [r0, c0] = cur(), fb = fbox(); if (fb && r0 === fb.r0 && c0 >= fb.c0 && c0 <= fb.c1) return filterCol(c0); if (validAt(r0, c0) >= 0 && !sheet()?.valid?.[validAt(r0, c0)]?.kind) return listMenu(); return; }
    if (e.key === " " && (ctrl || e.shiftKey) && !(ctrl && e.shiftKey)) { e.preventDefault(); const [r0, c0] = cur(); return ctrl ? S.cols(c0, c0, false, false) : S.rows(r0, r0, false, false); }
    // Ctrl+arrow: to the edge of the data (the next filled cell after a gap, or the last of a filled run).
    const filled = (rr: number, cc: number) => !!cells().get(a1(rr, cc))?.[2];
    const jump = (dr: number, dc: number) => {
      e.preventDefault();
      let [rr, cc] = [r, c]; const lim = (x: number, y: number) => x >= 0 && y >= 0 && x < nrows() && y < ncols();
      if (lim(rr + dr, cc + dc) && filled(rr, cc) && filled(rr + dr, cc + dc)) { while (lim(rr + dr, cc + dc) && filled(rr + dr, cc + dc)) { rr += dr; cc += dc; } }
      else { rr += dr; cc += dc; while (lim(rr, cc) && !filled(rr, cc) && lim(rr + dr, cc + dc)) { rr += dr; cc += dc; } if (!lim(rr, cc)) { rr -= dr; cc -= dc; } }
      go(Math.max(0, rr), Math.max(0, cc), e.shiftKey);
    };
    if (ctrl && DIRS[e.key]) { tabCol = null; return jump(...DIRS[e.key]); }
    const page = Math.max(1, Math.floor((box?.clientHeight ?? 400) / (RH * sheetZoom())) - 2);
    switch (e.key) {
      case "Home": e.preventDefault(); return ctrl ? go(0, 0, e.shiftKey) : go(r, 0, e.shiftKey);
      case "End": e.preventDefault(); return ctrl ? go(Math.max(0, (data()?.rows ?? 1) - 1), Math.max(0, (data()?.cols ?? 1) - 1), e.shiftKey) : go(r, Math.max(0, (data()?.cols ?? 1) - 1), e.shiftKey);
      case "PageDown": return mv(page, 0); case "PageUp": return mv(-page, 0);
      case "ArrowDown": return mv(1, 0); case "ArrowUp": return mv(-1, 0); case "ArrowLeft": return mv(0, -1); case "ArrowRight": return mv(0, 1);
      case "Tab": e.preventDefault(); return step(0, e.shiftKey ? -1 : 1, ...cur(), true);
      // Enter edits one cell; in a selected range, or after a run of Tabs, it moves on (Shift+Enter back).
      case "Enter": { e.preventDefault(); const g = S.last(); if (tabCol !== null || e.shiftKey || (S.ranges().length === 1 && (g.r0 !== g.r1 || g.c0 !== g.c1))) return step(e.shiftKey ? -1 : 1, 0, ...cur(), true); return startEdit(input(k(), ...cur())); }
      case "F2": e.preventDefault(); return startEdit(input(k(), ...cur()));
      case "Delete": e.preventDefault(); return clear();
      // Backspace on one cell clears it and starts typing there; on a range it clears the range.
      case "Backspace": e.preventDefault(); { const g = S.last(); return g.r0 === g.r1 && g.c0 === g.c1 && S.ranges().length === 1 ? startEdit("", cur()[0], cur()[1], true) : clear(); }
    }
    if (ctrl && e.shiftKey && !e.altKey && e.key.toLowerCase() === "v") { e.preventDefault(); return pasteSpecial("values", false); }
    if (ctrl && e.altKey && e.key.toLowerCase() === "v") { e.preventDefault(); return import("./dialogs").then(d => d.pasteSpecial()); }
    if (ctrl && !e.altKey && e.key.toLowerCase() === "d" && range()[0] === range()[2] && range()[0] > 0) { e.preventDefault(); const [r0, c0, , c1] = range(); setCur([r0 - 1, c0]); setEnd([r0 - 1, c1]); fillRange(r0, c1, true); return; }
    if (ctrl && !e.altKey && e.key.toLowerCase() === "d") { e.preventDefault(); const [a, , c2] = range(); if (c2 > a) { const [r0, c0, , c1] = range(); setCur([r0, c0]); setEnd([r0, c1]); fillRange(c2, c1, true); } return; }
    if (ctrl && e.key.toLowerCase() === "r") { e.preventDefault(); const [, b, , d] = range(); if (d > b) { const [r0, c0, r1] = range(); setCur([r0, c0]); setEnd([r1, c0]); fillRange(r1, d, true); } return; }
    if (ctrl && !e.altKey && ["b", "i", "u"].includes(e.key.toLowerCase())) { e.preventDefault(); return F.toggle(e.key.toLowerCase() as "b"); }
    if (ctrl && e.key.toLowerCase() === "a") { e.preventDefault(); S.all(); return; }
    if (ctrl && (e.key.toLowerCase() === "f" || e.key.toLowerCase() === "h")) { e.preventDefault(); return findDialog(e.key.toLowerCase() === "h"); }
    if (!ctrl && !e.altKey && e.key.length === 1) { e.preventDefault(); startEdit(e.key, cur()[0], cur()[1], true); }
  };
  const copy = (cut = false) => {
    const [r0, c0, r1, c1] = range();
    setAnts({ k: k(), r0: Math.min(r0, r1), c0: Math.min(c0, c1), r1: Math.max(r0, r1), c1: Math.max(c0, c1), cut });
    const shownRows = Array.from({ length: r1 - r0 + 1 }, (_, i) => r0 + i).filter(r => !fltRows().has(r));
    if (shownRows.length <= r1 - r0) {
      const st = sheet()?.style ?? {}, cs = Array.from({ length: c1 - c0 + 1 }, (_, j) => c0 + j);
      clip.text = toTsv(shownRows.map(r => cs.map(c => cells().get(a1(r, c))?.[2] ?? ""))); clip.styles = shownRows.map(r => cs.map(c => st[a1(r, c)] ?? ""));
      sclip.text = "";
      return clip.text;
    }
    const lines: string[][] = [], inputs: string[][] = [];
    for (let r = r0; r <= r1; r++) { const l = [], m = []; for (let c = c0; c <= c1; c++) { const shown = cells().get(a1(r, c))?.[2] ?? ""; l.push(shown); m.push(input(k(), r, c) || shown); } lines.push(l); inputs.push(m); }
    const st = sheet()?.style ?? {};
    clip.text = toTsv(lines); clip.styles = Array.from({ length: r1 - r0 + 1 }, (_, i) => Array.from({ length: c1 - c0 + 1 }, (_, j) => st[a1(r0 + i, c0 + j)] ?? ""));
    const fm = sheet()?.fmt ?? {};
    const mg = merges().filter(m => m.r0 >= r0 && m.r1 <= r1 && m.c0 >= c0 && m.c1 <= c1).map(m => ({ r0: m.r0 - r0, c0: m.c0 - c0, r1: m.r1 - r0, c1: m.c1 - c0 }));
    Object.assign(sclip, { merges: mg, text: clip.text, inputs, styles: clip.styles, fmts: Array.from({ length: r1 - r0 + 1 }, (_, i) => Array.from({ length: c1 - c0 + 1 }, (_, j) => fm[a1(r0 + i, c0 + j)] ?? "")), k: k(), r0, c0, cut });
    return clip.text;
  };
  /** The selection as an HTML table (shown values, fonts, fills, borders, alignment, merged cells, column
   *  widths), so it pastes into a document, a spreadsheet program or an e-mail as a real table. */
  const htmlTable = () => {
    const [r0, c0, r1, c1] = range();
    const st = sheet()?.style ?? {}, esc = (t: string) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\n/g, "<br>");
    const rows = Array.from({ length: r1 - r0 + 1 }, (_, i) => r0 + i).filter(r => !fltRows().has(r) && rh(r) > 0);
    const cols = Array.from({ length: c1 - c0 + 1 }, (_, j) => c0 + j).filter(c => width(c) > 0);
    const inside = merges().filter(m => m.r0 >= r0 && m.r1 <= r1 && m.c0 >= c0 && m.c1 <= c1);
    const covered = (r: number, c: number) => inside.some(m => r >= m.r0 && r <= m.r1 && c >= m.c0 && c <= m.c1 && !(r === m.r0 && c === m.c0));
    const kebab = (o: Record<string, unknown>) => Object.entries(o).filter(([, v]) => v !== undefined && v !== "").map(([k2, v]) => `${k2}:${v}`).join(";");
    const body = rows.map(r => `<tr style="height:${rh(r)}px">${cols.filter(c => !covered(r, c)).map(c => {
      const x = cells().get(a1(r, c)), m = inside.find(g => g.r0 === r && g.c0 === c);
      const css = F.css(st[a1(r, c)]) as Record<string, unknown>;
      delete css["justify-content"];
      const align = css["text-align"] ?? (x?.[3] ? "right" : undefined);
      const span = m ? ` colspan="${cols.filter(cc => cc >= m.c0 && cc <= m.c1).length}" rowspan="${rows.filter(rr => rr >= m.r0 && rr <= m.r1).length}"` : "";
      return `<td${span} style="${kebab({ "font-family": "Calibri, 'IBM Plex Sans', Arial, sans-serif", "font-size": "11pt", "vertical-align": "middle", padding: "2px 5px", border: "0.5pt solid #D4D9E1", "white-space": css["white-space"] ?? "nowrap", ...css, "text-align": align })}">${esc(x?.[2] ?? "")}</td>`;
    }).join("")}</tr>`).join("");
    return `<html><body><table style="border-collapse:collapse"><colgroup>${cols.map(c => `<col style="width:${width(c)}px">`).join("")}</colgroup>${body}</table></body></html>`;
  };
  const onCopy = (e: ClipboardEvent, cut = false) => { if (edit() !== null) return; e.preventDefault(); e.clipboardData?.setData("text/plain", copy(cut)); e.clipboardData?.setData("text/html", htmlTable()); };
  /** What a paste puts at the cursor: copies made in Sheets bring their formulas (moved by the distance); anything else pastes as text. */
  const pasted = async (text: string, tr = false): Promise<[string, string][]> => {
    const [r0, c0] = cur();
    if (text && text === sclip.text) {
      let m = sclip.inputs;
      if (tr) m = transpose(m);
      const dr = r0 - sclip.r0, dc = c0 - sclip.c0, list = m.flatMap((l, i) => l.map((v, j) => [a1(r0 + i, c0 + j), v] as [string, string]));
      if (sclip.cut) { sclip.text = ""; return list; }
      const moved = await call<string[]>("formula_shift", { items: list.map(([, v]) => [v, dr, dc]) });
      return list.map(([at], i) => [at, moved?.[i] ?? list[i][1]]);
    }
    let m = parseTsv(text);
    if (tr) m = transpose(m);
    return m.flatMap((l, i) => l.map((v, j) => [a1(r0 + i, c0 + j), v] as [string, string]));
  };
  /** A paste in one undo step: a copy made in Sheets brings formulas (moved), styles and number formats; a cut
   *  clears where it came from; one copied cell pasted on a larger selection fills all of it. */
  const pasteAll = async (text: string, tr = false) => {
    const own = !!text && text === sclip.text, cutting = own && sclip.cut, src = { ...sclip }, b = bounds();
    if (cutting) setAnts(null);
    let list = await pasted(text, tr);
    if (!list.length) return;
    const [r0, c0] = cur(), ops: unknown[] = [];
    const one = src.inputs.length === 1 && src.inputs[0].length === 1 && own && !cutting;
    if (one && (b.r1 > b.r0 || b.c1 > b.c0)) {
      const items: [string, number, number][] = [], at: string[] = [];
      for (let r = b.r0; r <= b.r1; r++) for (let c = b.c0; c <= b.c1; c++) { items.push([src.inputs[0][0], r - src.r0, c - src.c0]); at.push(a1(r, c)); }
      const moved = await call<string[]>("formula_shift", { items });
      list = at.map((a, i) => [a, moved?.[i] ?? src.inputs[0][0]]);
    }
    if (cutting) { const ids = src.inputs.flatMap((l, i) => l.map((_, j) => a1(src.r0 + i, src.c0 + j)));
      ops.push({ SheetCells: { k: src.k, cells: ids.map(a => [a, ""]), fmt: null } }, { SheetStyle: { k: src.k, cells: ids.map(a => [a, ""]) } }, { SheetCells: { k: src.k, cells: ids.map(a => [a, ""]), fmt: "" } }); }
    ops.push({ SheetCells: { k: k(), cells: list, fmt: null } });
    if (own) {
      const rep = (m: string[][]) => one ? list.map(([a]) => [a, m[0]?.[0] ?? ""] as [string, string]) : (tr ? transpose(m) : m).flatMap((l, i) => l.map((v, j) => [a1(r0 + i, c0 + j), v] as [string, string]));
      ops.push({ SheetStyle: { k: k(), cells: rep(src.styles) } });
      const by = new Map<string, [string, string][]>(); rep(src.fmts).forEach(([a, f]) => by.set(f, [...(by.get(f) ?? []), [a, ""]]));
      by.forEach((cells2, f) => ops.push({ SheetCells: { k: k(), cells: cells2, fmt: f } }));
      // Merged cells inside the copy are merged where they land (not when transposed).
      if (!tr && !one && src.merges.length) {
        const add = src.merges.map(m => ({ r0: r0 + m.r0, c0: c0 + m.c0, r1: r0 + m.r1, c1: c0 + m.c1 }));
        const inSrc = (m: { r0: number; c0: number; r1: number; c1: number }) => cutting && src.k === k() && m.r0 >= src.r0 && m.c0 >= src.c0 && m.r1 < src.r0 + src.inputs.length && m.c1 < src.c0 + (src.inputs[0]?.length ?? 0);
        const keep = merges().filter(m => !inSrc(m) && !add.some(x => m.r0 <= x.r1 && x.r0 <= m.r1 && m.c0 <= x.c1 && x.c0 <= m.c1)).map(m => `${a1(m.r0, m.c0)}:${a1(m.r1, m.c1)}`);
        ops.unshift({ Sheet: { k: k(), sheet: { ...sheet(), merges: [...keep, ...add.map(m => `${a1(m.r0, m.c0)}:${a1(m.r1, m.c1)}`)] } } });
      }
    }
    await act({ Batch: ops });
  };
  const clipText = async () => ((await navigator.clipboard?.readText().catch(() => "")) || sclip.text).replace(/\r/g, "");
  /** Paste Special: values, formats or both, optionally transposed. */
  const pasteSpecial = async (what: "all" | "values" | "formats", tr: boolean) => {
    const text = (await clipText()) || clip.text;
    if (!text) return toast("Copy some cells first.");
    let st = clip.text === text ? clip.styles : [];
    if (tr && st.length) st = transpose(st);
    const [r0, c0] = cur();
    if (what === "all") return pasteAll(text, tr);
    if (what === "values") { let m = parseTsv(text); if (tr) m = transpose(m); await put(m.flatMap((l, i) => l.map((v, j) => [a1(r0 + i, c0 + j), v] as [string, string]))); }
    if (what !== "values" && st.length) await act({ SheetStyle: { k: k(), cells: st.flatMap((l, i) => l.map((v, j) => [a1(r0 + i, c0 + j), v] as [string, string])) } });
  };
  const onPaste = async (e: ClipboardEvent) => {
    if (edit() !== null) return; e.preventDefault();
    const text = (e.clipboardData?.getData("text/plain") ?? "").replace(/\r/g, ""), html = e.clipboardData?.getData("text/html") ?? "";
    // A table from a web page or a document (not a copy made here) comes in with its bold, italic, fill and alignment.
    if (/<table/i.test(html) && !(text && (text === sclip.text || text === clip.text))) return pasteHtml(html, text);
    pasteAll(text);
  };
  const pasteHtml = async (html: string, text: string) => {
    const t = await call<[string, string][][]>("sheet_html", { html });
    if (!t?.length) return text ? pasteAll(text) : undefined;
    const [r0, c0] = cur(), vals: [string, string][] = [], sty: [string, string][] = [];
    t.forEach((row, i) => row.forEach(([v, st], j) => { vals.push([a1(r0 + i, c0 + j), v.startsWith("=") ? `'${v}` : v]); sty.push([a1(r0 + i, c0 + j), st]); }));
    if (await act({ Batch: [{ SheetCells: { k: k(), cells: vals, fmt: null } }, { SheetStyle: { k: k(), cells: sty } }] })) setEnd([r0 + t.length - 1, c0 + Math.max(1, ...t.map(r => r.length)) - 1]);
  };
  /** Fills from the selection's first rows down (or first columns right): numbers and dates continue
   *  their series, formulas move their references; Ctrl copies. */
  const fillRange = async (r1: number, c1: number, copyOnly = false) => {
    const [a, b, c, d] = range(), out: [string, string][] = [], moves: [string, number, number][] = [], at: string[] = [], sty: [string, string][] = [], fms = new Map<string, [string, string][]>();
    const one = (src: string[], k2: number, srcAt: (i: number) => [number, number], to: [number, number]) => {
      const i = (k2 - 1) % src.length, s = src[i], [sr0, sc0] = srcAt(i), f0 = fmtOf(sr0, sc0);
      sty.push([a1(...to), sheet()?.style?.[a1(sr0, sc0)] ?? ""]); fms.set(f0, [...(fms.get(f0) ?? []), [a1(...to), ""]]);
      if (src.some(x => x.startsWith("="))) { if (s.startsWith("=")) { const [sr, sc] = srcAt(i); moves.push([s, to[0] - sr, to[1] - sc]); at.push(a1(...to)); } else out.push([a1(...to), s]); }
      else out.push([a1(...to), series(src, k2, copyOnly, true)]);
    };
    if (r1 > c) for (let cc = b; cc <= d; cc++) { const src = Array.from({ length: c - a + 1 }, (_, i) => input(k(), a + i, cc)); for (let r = c + 1; r <= r1; r++) one(src, r - c, i => [a + i, cc], [r, cc]); }
    else if (c1 > d) for (let r = a; r <= c; r++) { const src = Array.from({ length: d - b + 1 }, (_, i) => input(k(), r, b + i)); for (let cc = d + 1; cc <= c1; cc++) one(src, cc - d, i => [r, b + i], [r, cc]); }
    if (moves.length) (await call<string[]>("formula_shift", { items: moves }))?.forEach((f, i) => out.push([at[i], f]));
    setEnd([Math.max(c, r1), Math.max(d, c1)]);
    await act({ Batch: [{ SheetCells: { k: k(), cells: out, fmt: null } }, { SheetStyle: { k: k(), cells: sty } }, ...[...fms].map(([f, cl]) => ({ SheetCells: { k: k(), cells: cl, fmt: f } }))] });
  };
  const [fillTo, setFillTo] = createSignal<[number, number] | null>(null);
  const [back, setBack] = createSignal<[number, number] | null>(null);
  /** Fills up (or left) from the selection: the series runs backwards, formulas move, looks go along. */
  const fillBack = async (dir: "up" | "left", to: number, copyOnly: boolean) => {
    const [a, b, c, d] = range(), out: [string, string][] = [], moves: [string, number, number][] = [], at2: string[] = [], sty: [string, string][] = [], fms = new Map<string, [string, string][]>();
    const lines = dir === "up" ? Array.from({ length: d - b + 1 }, (_, j) => b + j) : Array.from({ length: c - a + 1 }, (_, i) => a + i);
    for (const ln of lines) {
      const src = dir === "up" ? Array.from({ length: c - a + 1 }, (_, i) => c - i) : Array.from({ length: d - b + 1 }, (_, j) => d - j);
      const vals = src.map(x => (dir === "up" ? input(k(), x, ln) : input(k(), ln, x)));
      const first = dir === "up" ? a : b;
      for (let pos = first - 1, n = 1; pos >= to; pos--, n++) {
        const i = (n - 1) % src.length, [sr, sc] = dir === "up" ? [src[i], ln] : [ln, src[i]], [tr, tc] = dir === "up" ? [pos, ln] : [ln, pos];
        const v = vals[i];
        if (vals.some(x => x.startsWith("="))) { if (v.startsWith("=")) { moves.push([v, tr - sr, tc - sc]); at2.push(a1(tr, tc)); } else out.push([a1(tr, tc), v]); }
        else out.push([a1(tr, tc), series(vals, n, copyOnly, true)]);
        sty.push([a1(tr, tc), sheet()?.style?.[a1(sr, sc)] ?? ""]); const f0 = fmtOf(sr, sc); fms.set(f0, [...(fms.get(f0) ?? []), [a1(tr, tc), ""]]);
      }
    }
    if (moves.length) (await call<string[]>("formula_shift", { items: moves }))?.forEach((f, i) => out.push([at2[i], f]));
    if (dir === "up") { setCur([to, b]); setEnd([c, d]); } else { setCur([a, to]); setEnd([c, d]); }
    await act({ Batch: [{ SheetCells: { k: k(), cells: out, fmt: null } }, { SheetStyle: { k: k(), cells: sty } }, ...[...fms].map(([f, cl]) => ({ SheetCells: { k: k(), cells: cl, fmt: f } }))] });
  };
  const fillDrag = (e: MouseEvent) => {
    e.preventDefault(); e.stopPropagation();
    const [, , r1, c1] = range();
    const [r0, c0] = range();
    // Down or right past the selection, or up or left before it (the series runs backwards).
    let back: "up" | "left" | null = null, reach = 0;
    const mv = (m: MouseEvent) => {
      const [r, c0m] = at(m.clientX, m.clientY), c = c0m < 0 ? c1 : c0m;
      const down = r - r1, right = c - c1, upw = r0 - r, left = c0 - c;
      const best = Math.max(down, right, upw, left);
      back = null;
      if (best <= 0) { setFillTo(null); return; }
      if (best === upw) { back = "up"; reach = Math.max(0, r); setFillTo([r1, c1]); setBack([reach, c0]); }
      else if (best === left) { back = "left"; reach = Math.max(0, c); setFillTo([r1, c1]); setBack([r0, reach]); }
      else { setBack(null); setFillTo(best === down ? [Math.max(r1, r), c1] : [r1, Math.max(c1, c)]); }
    };
    const up = (u: MouseEvent) => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); const t = fillTo(); setFillTo(null); setBack(null); if (back) fillBack(back, reach, u.ctrlKey); else if (t && (t[0] > r1 || t[1] > c1)) fillRange(t[0], t[1], u.ctrlKey); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  };

  /** Double-click on the fill handle: fills down as far as the data in the column next to the selection goes. */
  const fillAuto = () => {
    const b = bounds(), has = (r: number, c: number) => c >= 0 && !!cells().get(a1(r, c))?.[2];
    for (const c of [b.c0 - 1, b.c1 + 1]) { let r = b.r1; while (r < b.r1 + 100_000 && has(r + 1, c)) r++; if (r > b.r1 && has(b.r1, c)) return fillRange(r, b.c1); }
  };
  /** Home › Fill › Series…: the engine steps numbers, days, working days (the plan's calendar), months or years. */
  const fillSeries = () => { const b = bounds(); import("./sheetdlg").then(d => d.seriesDialog(b.r1 > b.r0 || b.c1 === b.c0, asDate(input(k(), b.r0, b.c0)) !== null, x => { refocus(); act({ SheetSeries: { k: k(), range: selA1(), ...x } }); })); };
  // ---------- spreadsheet commands ----------
  /** AutoSum (Alt+=): one cell gets =SUM of the numbers above it (or to its left); a range gets totals under each column. */
  const autoSum = (fn: string) => {
    const g = S.last(), num = (r: number, c: number) => !!cells().get(a1(r, c))?.[3];
    if (g.r0 === g.r1 && g.c0 === g.c1) {
      const [r, c] = [g.r0, g.c0];
      let t = r - 1, l = c - 1;
      while (t >= 0 && num(t, c)) t--;
      while (l >= 0 && num(r, l)) l--;
      const ref = t < r - 1 ? `${a1(t + 1, c)}:${a1(r - 1, c)}` : l < c - 1 ? `${a1(r, l + 1)}:${a1(r, c - 1)}` : "";
      // The proposed range stays "live": clicking or dragging other cells replaces it.
      startEdit(`=${fn}(${ref})`);
      setCaret(fn.length + 2 + ref.length);
      setPoint(ref ? { start: fn.length + 2, end: fn.length + 2 + ref.length } : null);
      return;
    }
    const out: [string, string][] = [];
    for (let c = g.c0; c <= g.c1; c++) out.push([a1(g.r1 + 1, c), `=${fn}(${a1(g.r0, c)}:${a1(g.r1, c)})`]);
    put(out);
  };
  const insertFn = () => import("./sheetdlg").then(d => d.insertFunction(cat(), name => {
    if (edit() === null) { startEdit(`=${name}(`); return; }
    const t = edit()!, at = caret(), ins = `${name}(`;
    setText(t.slice(0, at) + ins + t.slice(at), at + ins.length);
  }));
  /** Writes a Plan Data list at the cursor: bold headings, one live formula, formats down the columns. */
  const putList = (x: { formula: string; heads: string[]; fmt: string[] }) => {
    const [r, c] = cur();
    const n = Math.max(grid().rows.length, P().resources.length) + 20;
    const cellsOut: [string, string][] = x.heads.map((hd, j) => [a1(r, c + j), hd]);
    cellsOut.push([a1(r + 1, c), x.formula]);
    const ops: unknown[] = [{ SheetCells: { k: k(), cells: cellsOut, fmt: null } }, { SheetStyle: { k: k(), cells: x.heads.map((_, j) => [a1(r, c + j), "b"]) } }];
    x.fmt.forEach((f, j) => { if (f) ops.push({ SheetCells: { k: k(), cells: Array.from({ length: n }, (_, i) => [a1(r + 1 + i, c + j), ""]), fmt: f } }); });
    // A live list comes out as a table with filter buttons (unless the sheet has a filter already); it grows with what the formula spills.
    if (x.heads.length) ops.push({ SheetTable: { k: k(), range: `${a1(r, c)}:${a1(r + 1, c + x.heads.length - 1)}`, nofilter: !!sheet()?.filter } });
    // Names need room; other columns keep their width. (First: it replaces the tab as it is now.)
    const nameCol = x.heads.indexOf("Name");
    if (nameCol >= 0 && width(c + nameCol) < 220) ops.unshift({ Sheet: { k: k(), sheet: { ...sheet(), widths: { ...(sheet().widths ?? {}), [c + nameCol]: 240 } } } });
    act({ Batch: ops });
  };
  const planData = () => import("./sheetdlg").then(d => d.planDataDialog(cat(), putList));
  /** One click from the plan: a ready-made live list at the selected cell. */
  const quickList = (table: "Tasks" | "Resources", rows: string, cols: string[], sortBy = "") => import("./sheetdlg").then(d => {
    const all = (table === "Tasks" ? cat()?.tasks : cat()?.resources) ?? [];
    putList(d.planData(table, all, cols.filter(x => all.includes(x)), rows, sortBy, false, 0));
  });
  /** The project's key figures, each a live name (ProjectFinish, SPI…), with labels. */
  const projectFacts = () => {
    const [r, c] = cur();
    // A figure that is not set says why ("— not set", "— no baseline"), in grey (a rule on the column).
    const why = (n: string, t: string) => `=IF(ISNUMBER(${n}),${n},"— ${t}")`;
    const facts: [string, string][] = [["Project", "=ProjectName"], ["Start", "=ProjectStart"], ["Finish", "=ProjectFinish"], ["Status date", why("StatusDate", "not set")], ["Baseline finish", why("BaselineFinish", "no baseline")], ["Finish variance (days)", why("FinishVariance", "no baseline")],
      ["% complete", "=PercentComplete"], ["Planned % complete", "=PlannedPercent"], ["SPI", why("SPI", "no baseline or status date")], ["CPI", why("CPI", "no actual cost")], ["Tasks", "=TaskCount"], ["Tasks done", "=TasksDone"], ["Late tasks", "=TasksLate"], ["Critical tasks", "=CriticalCount"], ["Milestones", "=MilestoneCount"]];
    const ops: unknown[] = [{ SheetCells: { k: k(), cells: facts.flatMap(([l, f], i) => [[a1(r + i, c), l], [a1(r + i, c + 1), f]]), fmt: null } }, { SheetStyle: { k: k(), cells: facts.map((_, i) => [a1(r + i, c), "b"]) } }];
    const rng = `${a1(r, c + 1)}:${a1(r + facts.length - 1, c + 1)}`;
    const patch: Partial<SheetData> = {};
    if (!condList().some(x => x.range === rng && x.op === "begins" && x.a === "—")) patch.cond = [...condList(), { range: rng, op: "begins", a: "—", b: "", style: "i;c:#8A939E" }];
    if (width(c) < 170) patch.widths = { ...(sheet().widths ?? {}), [c]: 180 };
    if (Object.keys(patch).length) ops.unshift({ Sheet: { k: k(), sheet: { ...sheet(), ...patch } } });
    act({ Batch: ops });
  };
  /** One value of one task (its finish, % complete…), live: =XLOOKUP(its Unique ID, Tasks[Unique ID], Tasks[field]). */
  const taskValue = () => openDialog(() => {
    const tasks = grid().rows.filter(x => x.uid > 0 && (x.kind === "task" || x.kind === "summary") && !x.sub), fields = () => (cat()?.tasks ?? []).filter(f => f !== "Unique ID");
    const [uid, setUid] = createSignal(tasks[0]?.uid ?? 0), [field, setField] = createSignal("Finish"), [label, setLabel] = createSignal(true), [q, setQ] = createSignal("");
    const shown = () => tasks.filter(x => !q() || x.name.toLowerCase().includes(q().toLowerCase())).slice(0, 400);
    return <Dialog title="Task Value" okText="Insert" ok={async () => {
      const t = tasks.find(x => x.uid === uid()); if (!t) return false;
      const [r, c] = cur(), d = await import("./sheetdlg"), fm = d.planData("Tasks", cat()?.tasks ?? [], [field()], "all", "", false, 0).fmt[0];
      const at = label() ? c + 1 : c, f = `=XLOOKUP(${t.uid},Tasks[Unique ID],Tasks[${field()}])`;
      const ops: unknown[] = [{ SheetCells: { k: k(), cells: [...(label() ? [[a1(r, c), `${t.name} – ${field()}`] as [string, string]] : []), [a1(r, at), f]], fmt: null } }];
      if (fm) ops.push({ SheetCells: { k: k(), cells: [[a1(r, at), ""]], fmt: fm } });
      act({ Batch: ops });
    }}>
      <p class="muted">Puts one value of a task in the selected cell. It stays live: when the plan changes, so does the cell.</p>
      <div class="form">
        <Row label="Find"><input placeholder="Type part of the task's name" value={q()} onInput={e => setQ(e.currentTarget.value)} /></Row>
        <Row label="Task"><select size="8" class="tasklist" onChange={e => setUid(+e.currentTarget.value)}><For each={shown()}>{t => <option value={t.uid} selected={t.uid === uid()}>{"\u00a0".repeat(t.lvl * 3)}{t.id}. {t.name}</option>}</For></select></Row>
        <Row label="Value"><select onChange={e => setField(e.currentTarget.value)}><For each={fields()}>{f => <option selected={f === field()}>{f}</option>}</For></select></Row>
        <Row label=""><label class="chk"><input type="checkbox" checked={label()} onChange={e => setLabel(e.currentTarget.checked)} />Put the task's name in the cell to the left</label></Row>
      </div>
    </Dialog>;
  });
  /** Inserts (or deletes) as many whole rows as the selection is tall, or columns when whole columns are selected. */
  const insertCells = (del: boolean, cols?: boolean) => {
    const g = S.last(), wholeCols = g.r0 === 0 && g.r1 >= nrows() - 1;
    const c = cols ?? wholeCols;
    const n = Math.min(1000, c ? g.c1 - g.c0 + 1 : g.r1 - g.r0 + 1);
    act({ SheetInsert: { k: k(), cols: c, at: c ? g.c0 : g.r0, count: del ? -n : n } });
  };
  const setFmt = (f: string) => { const out: [string, string][] = []; eachShown((r, c) => out.push([a1(r, c), ""]), 20000); act({ SheetCells: { k: k(), cells: out, fmt: f } }); };
  const customFmt = () => { const f = prompt("Number format code, for example #,##0.0 or dd/mm/yyyy or 0.0\"%\"", fmtOf(...cur())); if (f !== null) setFmt(f.trim()); };
  const moreDecimals = (d: number) => {
    const by = new Map<string, [string, string][]>();
    eachShown((r, c) => { const f = decimals(fmtOf(r, c), d); by.set(f, [...(by.get(f) ?? []), [a1(r, c), ""]]); }, 20000);
    act({ Batch: [...by].map(([f, list]) => ({ SheetCells: { k: k(), cells: list, fmt: f } })) });
  };
  // ---------- Home tab commands ----------
  const bounds = () => { const g = S.last(); return { r0: Math.min(g.r0, g.r1), c0: Math.min(g.c0, g.c1), r1: Math.max(g.r0, g.r1), c1: Math.max(g.c0, g.c1) }; };
  const [pen, setPen] = createSignal<[string, string]>(["thin", "#000000"]);
  let lastClick: MouseEvent | undefined;
  const trackClick = (e: MouseEvent) => { lastClick = e; };
  addEventListener("mousedown", trackClick, true); onCleanup(() => removeEventListener("mousedown", trackClick, true));
  /** Borders on the selection, as a spreadsheet draws them (inner lines once, not twice). */
  const border = (kind: string) => { const b = bounds(); F.changeEach((st, id) => { const [r, c] = parseA1(id); return X.edges(kind, pen(), b, r, c, st); }); };
  const BI = (label: string, kind: string): Item => ({ label, icon: `bd-${kind}`, run: () => border(kind) });
  const borderItems = (): Item[] => [
    BI("Bottom Border", "bottom"), BI("Top Border", "top"), BI("Left Border", "left"), BI("Right Border", "right"), "-",
    BI("No Border", "none"), BI("All Borders", "all"), BI("Outside Borders", "outside"), BI("Thick Outside Borders", "thickbox"), "-",
    BI("Bottom Double Border", "dblbottom"), BI("Thick Bottom Border", "thickbottom"), BI("Top and Bottom Border", "topbottom"), BI("Top and Thick Bottom Border", "topthickbottom"), "-",
    { label: "Line Color…", icon: "palette", swatch: pen()[1], run: () => colorPalette(lastClick ?? new MouseEvent("click", { clientX: 400, clientY: 160 }), pen()[1], c => setPen([pen()[0], c || "#000000"]), "Automatic") },
    { label: "Line Style", sub: ([["Thin", "thin"], ["Medium", "med"], ["Thick", "thick"], ["Double", "dbl"], ["Dashed", "dash"], ["Dotted", "dot"]] as [string, string][]).map(([l, k2]) => ({ label: l, icon: `ls-${k2}`, on: pen()[0] === k2, run: () => setPen([k2, pen()[1]]) })) },
  ];
  const saveMerges = (list: string[], extra: unknown[] = []) => act({ Batch: [{ Sheet: { k: k(), sheet: { ...sheet(), merges: list } } }, ...extra] });
  const overlaps = (b: { r0: number; c0: number; r1: number; c1: number }) => (m: { r0: number; c0: number; r1: number; c1: number }) => m.r0 <= b.r1 && b.r0 <= m.r1 && m.c0 <= b.c1 && b.c0 <= m.c1;
  const asA1 = (m: { r0: number; c0: number; r1: number; c1: number }) => `${a1(m.r0, m.c0)}:${a1(m.r1, m.c1)}`;
  /** Merge & Center, Merge Across, Merge Cells, Unmerge Cells. */
  const merge = (kind: "center" | "across" | "cells" | "unmerge") => {
    const b = bounds(), keep = merges().filter(m => !overlaps(b)(m)).map(asA1);
    if (kind === "unmerge") return saveMerges(keep);
    if (b.r0 === b.r1 && b.c0 === b.c1) return toast("Select two or more cells to merge.");
    const add = kind === "across" ? Array.from({ length: b.r1 - b.r0 + 1 }, (_, i) => ({ ...b, r0: b.r0 + i, r1: b.r0 + i })).filter(m => m.c1 > m.c0) : [b];
    const centre = kind === "center" ? [{ SheetStyle: { k: k(), cells: [[a1(b.r0, b.c0), F.ser({ ...F.parse(sheet()?.style?.[a1(b.r0, b.c0)]), a: "c" })]] } }] : [];
    // As in a spreadsheet: a merged range keeps only its upper-left value (Undo brings the others back).
    const lost = [] as string[];
    for (const m of add) for (let r = m.r0; r <= m.r1; r++) for (let c = m.c0; c <= m.c1; c++) if (!(r === m.r0 && c === m.c0) && input(k(), r, c)) lost.push(a1(r, c));
    if (lost.length) toast(`Merged: only the upper-left value is kept (${lost.length} other value${lost.length === 1 ? "" : "s"} cleared; Undo brings ${lost.length === 1 ? "it" : "them"} back).`);
    return saveMerges([...keep, ...add.map(asA1)], [...centre, ...(lost.length ? [{ SheetCells: { k: k(), cells: lost.map(x => [x, ""]), fmt: null } }] : [])]);
  };
  const merged = () => merges().some(overlaps(bounds()));
  /** A cell style sets font and fill; alignment, wrapping and (unless the style has its own) borders stay, as in a spreadsheet. */
  const cellStyle = (st: string) => { const n = F.parse(st), own = F.SIDES.some(k2 => n[k2]); F.changeEach(o => ({ a: o.a, v: o.v, w: o.w, x: o.x, ...(own ? {} : { bt: o.bt, bb: o.bb, bl: o.bl, br: o.br }), ...n })); };
  const clearKind = async (kind: "all" | "formats" | "contents") => {
    const ids: string[] = []; eachShown((r, c) => ids.push(a1(r, c)), 20000);
    const ops: unknown[] = [];
    if (kind !== "formats") ops.push({ SheetCells: { k: k(), cells: ids.filter(a => sheet().cells[a]).map(a => [a, ""]), fmt: null } });
    if (kind !== "contents") { ops.push({ SheetStyle: { k: k(), cells: ids.filter(a => sheet().style?.[a]).map(a => [a, ""]) } }); ops.push({ SheetCells: { k: k(), cells: ids.filter(a => sheet().fmt?.[a]).map(a => [a, ""]), fmt: "" } }); }
    await act({ Batch: ops });
  };
  const fillDown = () => { const b = bounds(); if (b.r1 > b.r0) { setCur([b.r0, b.c0]); setEnd([b.r0, b.c1]); fillRange(b.r1, b.c1, true); } };
  const fillRight = () => { const b = bounds(); if (b.c1 > b.c0) { setCur([b.r0, b.c0]); setEnd([b.r1, b.c0]); fillRange(b.r1, b.c1, true); } };
  const rowHeight = async () => { const b = bounds(), v = await askText("Row Height", "Row height (pixels)", String(rh(b.r0))); const n = Math.round(+(v ?? "")); if (!v || !(n >= 6 && n <= 600)) return; const hs = { ...(sheet().heights ?? {}) }; for (let r = b.r0; r <= Math.min(b.r1, b.r0 + 5000); r++) { if (n === RH) delete hs[r]; else hs[r] = n; } act({ Sheet: { k: k(), sheet: { ...sheet(), heights: hs } } }); };
  const colWidth = async () => { const b = bounds(), v = await askText("Column Width", "Column width (pixels)", String(width(b.c0))); const n = Math.round(+(v ?? "")); if (!v || !(n >= 16 && n <= 1200)) return; const ws = { ...(sheet().widths ?? {}) }; for (let c = b.c0; c <= Math.min(b.c1, b.c0 + 500); c++) ws[c] = n; saveWidths(ws); };
  /** AutoFit Row Height: rows with wrapped text grow to fit it; others go back to the standard height. */
  const autofitRows = () => {
    const b = bounds(), hs = { ...(sheet().heights ?? {}) };
    for (let r = b.r0; r <= Math.min(b.r1, b.r0 + 2000); r++) {
      let need = RH;
      for (let c = 0; c < ncols(); c++) { const st = F.parse(sheet()?.style?.[a1(r, c)]), t = cells().get(a1(r, c))?.[2] ?? "", z = st.z || 12; if (!t) continue; const lines = st.w ? Math.ceil((t.length * z * 0.55) / Math.max(20, width(c) - 10)) : 1; need = Math.max(need, Math.ceil(lines * z * 1.25 + 6)); }
      if (need === RH) delete hs[r]; else hs[r] = need;
    }
    act({ Sheet: { k: k(), sheet: { ...sheet(), heights: hs } } });
  };
  const autofitCols = () => { const b = bounds(); for (let c = b.c0; c <= b.c1; c++) autofit(c); };
  const fmtItems = (): Item[] => [...FORMATS.map(([l, f]) => ({ label: l, on: fmtOf(...cur()) === f, run: () => setFmt(f) })), "-", { label: "Custom…", run: customFmt }, { label: "More Number Formats…", keys: "Ctrl+1", run: () => formatDlg("num") }];
  const sumItems = (): Item[] => ["SUM", "AVERAGE", "COUNT", "MAX", "MIN"].map(f => ({ label: f[0] + f.slice(1).toLowerCase(), keys: f === "SUM" ? "Alt+=" : undefined, run: () => autoSum(f) }));
  const pasteItems = (): Item[] => [{ label: "Paste Special…", keys: "Ctrl+Alt+V", run: () => import("./dialogs").then(d => d.pasteSpecial()) }, "-",
    { label: "Values", keys: "Ctrl+Shift+V", run: () => pasteSpecial("values", false) }, { label: "Formatting", icon: "paint", run: () => pasteSpecial("formats", false) }, { label: "Transpose", run: () => pasteSpecial("all", true) }];
  const clipItems = (): Item[] => [
    { label: "Cut", icon: "cut", keys: "Ctrl+X", run: () => { navigator.clipboard?.writeText(copy(true)).catch(() => {}); } },
    { label: "Copy", icon: "copy", keys: "Ctrl+C", run: () => { navigator.clipboard?.writeText(copy()).catch(() => {}); } },
    { label: "Paste", icon: "paste", keys: "Ctrl+V", run: async () => pasteAll(await clipText()) },
    { label: "Paste Special", icon: "paste", sub: pasteItems() }];
  /** Right-click on a row number or a column letter: the commands for whole rows or columns. */
  const lineMenu = (e: MouseEvent, cols: boolean) => {
    const b = bounds(), n = cols ? b.c1 - b.c0 + 1 : b.r1 - b.r0 + 1, w = cols ? "Column" : "Row", ws = `${n > 1 ? `${n} ` : ""}${w}${n > 1 ? "s" : ""}`;
    openMenu(e, [...clipItems(), "-",
      { label: `Insert ${ws}`, run: () => insertCells(false, cols) }, { label: `Delete ${ws}`, run: () => insertCells(true, cols) }, { label: "Clear Contents", keys: "Delete", run: clear }, "-",
      { label: "Format Cells…", keys: "Ctrl+1", run: () => formatDlg() },
      cols ? { label: "Column Width…", run: colWidth } : { label: "Row Height…", run: rowHeight }, { label: cols ? "AutoFit Column Width" : "AutoFit Row Height", run: cols ? autofitCols : autofitRows }, "-",
      { label: "Hide", run: () => hideLines(cols, true) }, { label: "Unhide", off: !(cols ? sheet()?.hide_cols : sheet()?.hide_rows)?.length, run: () => hideLines(cols, false) }]);
  };
  const cellMenu = (e: MouseEvent) => {
    const [r, c] = at(e.clientX, e.clientY);
    // On the headings: whole rows or columns (the clicked one, unless it is in the selection).
    if (r < 0 && c >= 0) { if (!S.ranges().some(g => c >= Math.min(g.c0, g.c1) && c <= Math.max(g.c0, g.c1) && Math.min(g.r0, g.r1) === 0)) S.cols(c, c, false, false); return lineMenu(e, true); }
    if (c < 0 && r >= 0) { if (!S.ranges().some(g => r >= Math.min(g.r0, g.r1) && r <= Math.max(g.r0, g.r1) && Math.min(g.c0, g.c1) === 0)) S.rows(r, r, false, false); return lineMenu(e, false); }
    if (r >= 0 && c >= 0 && !inR(r, c)) go(r, c);
    const pg = page(), [cr, cc] = cur(), nt = sheet()?.notes?.[a1(cr, cc)], st = F.parse(sheet()?.style?.[a1(cr, cc)]), fz = frozen()[0] || frozen()[1];
    const anyNote = () => { let f = false; S.each((rr, c2) => { if (sheet()?.notes?.[a1(rr, c2)]) f = true; }, 20000); return f; };
    openMenu(e, [
      ...(sheetMode() === "breaks" ? [
        { label: "Insert Page Break", icon: "pbreak", run: () => breakHere() },
        { label: "Remove Page Break", icon: "pbreak", off: !(pg.breaks ?? []).includes(cr) && !(pg.col_breaks ?? []).includes(cc), run: unbreakHere },
        { label: "Reset All Page Breaks", icon: "pbreak", off: !(pg.breaks ?? []).length && !(pg.col_breaks ?? []).length, run: resetBreaks },
        { label: "Set Print Area", icon: "pagesetup", run: areaFromSel },
        { label: "Reset Print Area", icon: "pagesetup", off: !pg.area, run: () => setPage({ area: "" }) }, "-" as const] : []),
      ...clipItems(), "-",
      { label: "Insert…", icon: "insert", keys: "Ctrl++", run: () => shiftDlg(false) }, { label: "Delete…", icon: "del", keys: "Ctrl+-", run: () => shiftDlg(true) }, { label: "Clear Contents", icon: "clear", keys: "Delete", run: clear }, "-",
      { label: "Sort", icon: "az", sub: [{ label: "Sort A to Z", run: () => sortRows(true) }, { label: "Sort Z to A", icon: "za", run: () => sortRows(false) }, "-", { label: "Custom Sort…", icon: "sort", run: customSort }] },
      { label: "Filter", icon: "filter", sub: [{ label: "Filter by Selected Cell's Value", run: filterByValue }, { label: sheet()?.filter ? "Remove Filter" : "Filter", icon: "filter", keys: "Ctrl+Shift+L", on: !!sheet()?.filter, run: toggleFilter }, { label: "Clear Filter", icon: "filter", off: !sheet()?.filter?.cols.length, run: clearFilter }] },
      { label: nt ? "Edit Note…" : "New Note…", icon: "note", keys: "Shift+F2", run: editNote }, ...(nt || anyNote() ? [{ label: "Delete Note", icon: "note", run: deleteNotes }] : []),
      ...(linkOf(cr, cc) ? [{ label: "Open Link", icon: "link", keys: "Ctrl+click", run: () => openLink(linkOf(cr, cc)!) }] : []), { label: linkOf(cr, cc) ? "Edit Link…" : "Link…", icon: "link", run: editLink }, "-",
      { label: "Format Cells…", icon: "fmtcells", keys: "Ctrl+1", run: () => formatDlg() },
      { label: "Number Format", icon: "numfmt", sub: fmtItems() },
      { label: "Borders", icon: "bd-all", sub: borderItems() },
      { label: merged() ? "Unmerge Cells" : "Merge & Center", icon: "merge", run: () => merge(merged() ? "unmerge" : "center") },
      { label: "Wrap Text", icon: "wrap", on: !!st.w, run: () => F.setProp("w", !st.w || undefined) }, "-",
      { label: "Rows and Columns", icon: "rowh", sub: [{ label: "Row Height…", icon: "rowh", run: rowHeight }, { label: "Column Width…", icon: "cols", run: colWidth }, { label: "AutoFit Row Height", icon: "rowh", run: autofitRows }, { label: "AutoFit Column Width", icon: "cols", run: autofitCols }, "-",
        { label: "Hide Rows", icon: "hide", run: () => hideLines(false, true) }, { label: "Unhide Rows", icon: "hide", off: !(sheet()?.hide_rows ?? []).length, run: () => hideLines(false, false) },
        { label: "Hide Columns", icon: "hide", run: () => hideLines(true, true) }, { label: "Unhide Columns", icon: "hide", off: !(sheet()?.hide_cols ?? []).length, run: () => hideLines(true, false) }] },
      { label: "Freeze Panes", icon: "freeze", sub: [{ label: "Freeze Panes", icon: "freeze", on: !!fz, run: () => freeze([cr, cc]) }, { label: "Freeze Top Row", icon: "freeze", run: () => freeze([1, 0]) }, { label: "Freeze First Column", icon: "freeze", run: () => freeze([0, 1]) }, { label: "Unfreeze Panes", icon: "freeze", off: !fz, run: () => freeze([0, 0]) }] }, "-",
      { label: "AutoSum", icon: "sum", sub: sumItems() },
      { label: "Insert Function…", icon: "fx", run: insertFn },
      { label: "Plan Data…", icon: "table", run: planData },
      { label: "Define Name…", icon: "fields", run: defineName },
      { label: "Data Validation…", icon: "list", run: editList },
    ]);
  };
  // ---------- notes, filter, drop-down lists, sort, go to ----------
  /** After a dialog: the keys go to the grid again. */
  const refocus = () => setTimeout(() => box?.focus());
  const putNotes = (list: [string, string][]) => { refocus(); return list.length ? act({ SheetNotes: { k: k(), cells: list } }) : undefined; };
  const editNote = () => { const id = a1(...cur()); X.noteDialog(id, sheet()?.notes?.[id] ?? "", t => putNotes([[id, t]])); };
  const deleteNotes = () => { const out: [string, string][] = []; eachShown((r, c) => { if (sheet()?.notes?.[a1(r, c)]) out.push([a1(r, c), ""]); }, 20000); putNotes(out); };
  const [hover, setHover] = createSignal<{ x: number; y: number; t: string } | null>(null);
  const noteHover = (e: MouseEvent) => { const el = (e.target as HTMLElement).closest?.(".c.note") as HTMLElement | null, t = el?.dataset.note; if (!el || !t) return setHover(null); const b = el.getBoundingClientRect(); setHover({ x: b.right + 6, y: b.top, t }); };
  /** Today's date (Ctrl+;) or the time now (Ctrl+Shift+;), typed as the plan writes them. */
  const stamp = (time: boolean) => { const d = new Date(), z = (n: number) => String(n).padStart(2, "0"); return time ? `${z(d.getHours())}:${z(d.getMinutes())}` : `${d.getFullYear()}-${z(d.getMonth() + 1)}-${z(d.getDate())}`; };
  /** The filled block around a cell (as far as filled cells touch it), for Filter and Sort on one cell. */
  const region = (r: number, c: number) => {
    const b = { r0: r, c0: c, r1: r, c1: c }, has = (rr: number, cc: number) => rr >= 0 && cc >= 0 && !!cells().get(a1(rr, cc))?.[2];
    const rowHas = (rr: number) => { for (let cc = Math.max(0, b.c0 - 1); cc <= b.c1 + 1; cc++) if (has(rr, cc)) return true; return false; };
    const colHas = (cc: number) => { for (let rr = Math.max(0, b.r0 - 1); rr <= b.r1 + 1; rr++) if (has(rr, cc)) return true; return false; };
    for (let n = 0, grew = true; grew && n < 5000; n++) { grew = false;
      if (b.r0 > 0 && rowHas(b.r0 - 1)) { b.r0--; grew = true; } if (rowHas(b.r1 + 1)) { b.r1++; grew = true; }
      if (b.c0 > 0 && colHas(b.c0 - 1)) { b.c0--; grew = true; } if (colHas(b.c1 + 1)) { b.c1++; grew = true; } }
    return b;
  };
  // A table's filter reaches as far as the table does now (a Plan Data list grows with what it spills); the engine filters the same rows.
  const fbox = createMemo(() => { const g = sheet()?.filter?.range ? cfBounds(sheet()!.filter!.range) : null, t = g && tables().find(x => !x.t.total && x.r0 === g.r0 && x.c0 === g.c0); return g ? { r0: g.r0, c0: g.c0, r1: t ? Math.max(g.r1, t.r1) : g.r1, c1: g.c1 } : null; });
  const setFilter = (f: SheetData["filter"]) => (refocus(), act({ Sheet: { k: k(), sheet: { ...sheet(), filter: f ?? null } } }));
  const toggleFilter = () => {
    if (sheet()?.filter) return setFilter(null);
    const b0 = bounds(), b = b0.r0 === b0.r1 ? region(b0.r0, b0.c0) : b0;
    if (b.r1 <= b.r0) return toast("Select a list with headings in its first row, then turn on Filter.");
    return setFilter({ range: `${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}`, cols: [] });
  };
  const clearFilter = () => { const f = sheet()?.filter; if (f) setFilter({ ...f, cols: [] }); };
  const colValues = (c: number) => { const b = fbox(); if (!b) return []; const seen = new Set<string>(); for (let r = b.r0 + 1; r <= b.r1; r++) seen.add(cells().get(a1(r, c))?.[2] ?? ""); return [...seen].sort((x, y) => (x === "" ? 1 : y === "" ? -1 : x.localeCompare(y, undefined, { numeric: true }))); };
  const setColFilter = (c: number, cf: ColFilter | null) => { const f = sheet()?.filter; if (f) setFilter({ ...f, cols: [...f.cols.filter(x => x.col !== c), ...(cf ? [cf] : [])] }); };
  /** The column's filter drop-down, under its header button: values, dates by year and month, the fills in it. */
  const filterCol = (c: number) => {
    const b = fbox(); if (!b) return;
    const btn = box.querySelector<HTMLElement>(`.fltb[data-c="${c}"]`)?.getBoundingClientRect(), cell = box.getBoundingClientRect();
    // A conditional formatting rule's fill counts as the cell's fill (the engine filters the same way).
    const fills = new Set<string>(); for (let r = b.r0 + 1; r <= Math.min(b.r1, b.r0 + 20000); r++) { const l = looks().get(a1(r, c))?.st; fills.add((l && F.parse(l).f || F.parse(sheet()?.style?.[a1(r, c)]).f)?.toUpperCase() || "none"); }
    X.filterDialog({ title: cells().get(a1(b.r0, c))?.[2] || colName(c), values: colValues(c), cur: sheet()?.filter?.cols.find(x => x.col === c), col: c, at: btn ? { left: Math.max(4, btn.right - 260), top: btn.top, bottom: btn.bottom } : { left: cell.left + 60, top: cell.top + 20, bottom: cell.top + 40 },
      fills: fills.size > 1 || sheet()?.filter?.cols.some(x => x.col === c && x.color) ? [...fills].sort((x, y) => (x === "none" ? 1 : y === "none" ? -1 : x.localeCompare(y))) : [], day: asDate,
      sort: asc => sortBy([[c, asc]], { r0: b.r0 + 1, c0: b.c0, r1: b.r1, c1: b.c1 }), save: cf => setColFilter(c, cf) });
  };
  /** Filter by the selected cell's value: turns the filter on (the block around the cell) if it is off. */
  const filterByValue = async () => {
    const [r, c] = cur(), v = cells().get(a1(r, c))?.[2] ?? "";
    let f = sheet()?.filter, b = fbox();
    if (!f || !b || r <= b.r0 || r > b.r1 || c < b.c0 || c > b.c1) { const g = region(r, c); if (g.r1 <= g.r0 || r === g.r0) return toast("Select a cell in a list with headings in its first row."); f = { range: `${a1(g.r0, g.c0)}:${a1(g.r1, g.c1)}`, cols: [] }; }
    await setFilter({ ...f, cols: [...f.cols.filter(x => x.col !== c), { col: c, values: [v], op: "", a: "", b: "" }] });
  };
  /** Sorts rows by several columns (values, formulas, styles and formats move with their rows). */
  const sortBy = async (levels: [number, boolean][], b = bounds()) => {
    if (b.r1 <= b.r0) return toast("Select the rows to sort (two or more).");
    const key = (r: number, c: number) => { const x = cells().get(a1(r, c)); return x?.[4] !== null && x?.[4] !== undefined ? x[4] : (x?.[2] ?? "").toLowerCase(); };
    const blank = (r: number, c: number) => !(cells().get(a1(r, c))?.[2] ?? "");
    const rows = Array.from({ length: b.r1 - b.r0 + 1 }, (_, i) => b.r0 + i).sort((x, y) => {
      for (const [c, asc] of levels) {
        if (blank(x, c) !== blank(y, c)) return blank(x, c) ? 1 : -1;
        const p = key(x, c), q = key(y, c); const d = typeof p === "number" && typeof q === "number" ? p - q : String(p).localeCompare(String(q), undefined, { numeric: true });
        if (d) return asc ? d : -d;
      }
      return x - y; });
    const items: [string, number, number][] = [], at: string[] = [], sts: [string, string][] = [], fms = new Map<string, [string, string][]>(), nts: [string, string][] = [];
    rows.forEach((src, i) => { for (let c = b.c0; c <= b.c1; c++) { const to = a1(b.r0 + i, c); items.push([input(k(), src, c), b.r0 + i - src, 0]); at.push(to); sts.push([to, sheet().style?.[a1(src, c)] ?? ""]); nts.push([to, sheet().notes?.[a1(src, c)] ?? ""]); const f = fmtOf(src, c); fms.set(f, [...(fms.get(f) ?? []), [to, ""]]); } });
    const moved = await call<string[]>("formula_shift", { items });
    act({ Batch: [{ SheetCells: { k: k(), cells: at.map((a, i) => [a, moved?.[i] ?? items[i][0]]), fmt: null } }, { SheetStyle: { k: k(), cells: sts } }, ...[...fms].map(([f, cl]) => ({ SheetCells: { k: k(), cells: cl, fmt: f } })), ...(sheet().notes && Object.keys(sheet().notes!).length ? [{ SheetNotes: { k: k(), cells: nts } }] : [])] });
  };
  const sortRows = (asc: boolean) => { const b0 = bounds(), b = b0.r0 === b0.r1 ? region(b0.r0, b0.c0) : b0, hd = b !== b0 && !cells().get(a1(b.r0, b0.c0))?.[3] && !!cells().get(a1(b.r0, b0.c0))?.[2] && !!cells().get(a1(b.r0 + 1, b0.c0))?.[3];
    return sortBy([[b0.c0, asc]], hd ? { ...b, r0: b.r0 + 1 } : b); };
  /** The list the selection is in (or the selection), its columns named by their headings, and whether it seems to have headings. */
  const listCols = () => {
    const b0 = bounds(), b = b0.r0 === b0.r1 ? region(b0.r0, b0.c0) : b0;
    const head = (c: number) => cells().get(a1(b.r0, c))?.[2] ?? "", looks = Array.from({ length: b.c1 - b.c0 + 1 }, (_, i) => b.c0 + i).some(c => head(c) && !cells().get(a1(b.r0, c))?.[3]);
    return { b, looks, cols: Array.from({ length: Math.min(200, b.c1 - b.c0 + 1) }, (_, i) => [b.c0 + i, `Column ${colName(b.c0 + i)}${head(b.c0 + i) ? `: ${head(b.c0 + i)}` : ""}`] as [number, string]) };
  };
  const customSort = () => { const { b, looks, cols } = listCols(); X.sortDialog(cols, looks, (lv, hd) => { refocus(); sortBy(lv, hd ? { ...b, r0: b.r0 + 1 } : b); }); };
  const dedupe = () => {
    const { b, looks, cols } = listCols();
    if (b.r1 <= b.r0) return toast("Select a list of two or more rows.");
    X.dedupeDialog(cols, looks, (cs, hd) => { refocus(); act({ SheetDedupe: { k: k(), range: `${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}`, cols: cs, header: hd } }); });
  };
  /** The drop-down list that covers a cell (its index in the sheet's lists), or -1. */
  const validAt = (r: number, c: number) => (sheet()?.valid ?? []).findIndex(v => { const g = cfBounds(v.range); return !!g && r >= g.r0 && r <= g.r1 && c >= g.c0 && c <= g.c1; });
  const listOf = (i: number) => data()?.lists?.[i] ?? sheet()?.valid?.[i]?.list ?? [];
  const listMenu = (e?: MouseEvent) => {
    const [r, c] = cur(), i = validAt(r, c); if (i < 0) return;
    const b = (box.querySelector(".lstb") as HTMLElement | null)?.getBoundingClientRect();
    openMenu(e ?? { x: b?.left ?? 200, y: (b?.bottom ?? 200) + 2 }, listOf(i).length ? listOf(i).map(v => ({ label: v, on: input(k(), r, c) === v, run: () => { put([[a1(r, c), v]]); box.focus(); } })) : [{ label: "(the list is empty)", off: true }]);
  };
  const editList = () => {
    const b = bounds(), i = (sheet()?.valid ?? []).findIndex(v => { const g = cfBounds(v.range); return !!g && g.r0 <= b.r1 && b.r0 <= g.r1 && g.c0 <= b.c1 && b.c0 <= g.c1; });
    X.listDialog(selA1(), i >= 0 ? sheet().valid![i] : undefined, v => (refocus(), act({ Sheet: { k: k(), sheet: { ...sheet(), valid: [...(sheet().valid ?? []).filter((_, j) => j !== i), ...(v ? [v] : [])] as Validation[] } } })));
  };
  /** The message a validated cell shows while it is selected. */
  const vmsg = () => { if (edit() !== null) return ""; const i = validAt(...cur()); return i >= 0 ? sheet()?.valid?.[i]?.prompt ?? "" : ""; };
  // Circle Invalid Data: red rings round the cells that break their rules (the engine says which).
  const [circles, setCircles] = createSignal(false);
  const circle = () => { const n = data()?.invalid?.length ?? 0; setCircles(true); toast(n ? `${n} cell${n === 1 ? "" : "s"} break${n === 1 ? "s" : ""} the sheet's data validation.` : "Every value passes the sheet's data validation.", true); };
  // ---------- links ----------
  const links = createMemo(() => new Map(data()?.links ?? []));
  // Formulas the engine stopped because they took too long to work out (they show #CALC!).
  const stopped = createMemo(() => new Set(data()?.stopped ?? []));
  const linkOf = (r: number, c: number) => { const m = mergeAt(r, c); return links().get(m ? a1(m.r0, m.c0) : a1(r, c)); };
  /** A link opens only after the app's own dialog has shown its full address. */
  const openLink = (url: string) => X.openLinkDialog(url, () => { call("open_link", { url }); refocus(); });
  const q = (t: string) => `"${t.replace(/"/g, '""')}"`;
  const HL = /^=HYPERLINK\(\s*"((?:[^"]|"")*)"\s*(?:,\s*"((?:[^"]|"")*)"\s*)?\)$/i;
  /** Insert › Link…: a web or mail address in the cell, with the text it shows (as =HYPERLINK). */
  const editLink = () => {
    const [r, c] = cur(), id = a1(r, c), inp = input(k(), r, c), m = HL.exec(inp), un = (t?: string) => (t ?? "").replace(/""/g, '"');
    const now = m ? { url: un(m[1]), text: un(m[2]) } : linkOf(r, c) && !inp.startsWith("=") ? { url: inp, text: "" } : { url: "", text: inp.startsWith("=") ? "" : inp };
    X.linkDialog(now, x => { refocus(); put([[id, !x ? (now.text || (now.url ? `'${now.url}` : "")) : x.text && x.text !== x.url ? `=HYPERLINK(${q(x.url)},${q(x.text)})` : x.url]]); });
  };
  // ---------- defined names ----------
  const names = () => P().names ?? [];
  const abs = (r: string) => r.split(":").map(x => x.replace(/^([A-Z]+)(\d+)$/, "$$$1$$$2")).join(":");
  const here = () => `=${sheetRef(sheet().name)}!${abs(selA1())}`;
  const saveNames = (l: DefName[]) => { refocus(); return act({ Names: { names: l } }); };
  /** Define Name: the selection (or a value or formula) under a name every sheet's formulas can use. */
  const defineName = () => X.nameDialog({ name: "", formula: here() }, n => (names().some(x => X.sameName(x, n)) ? (toast(`There is already a name ${n.name} (${X.scopeOf(n)}); change it in the Name Manager.`), false) : saveNames([...names(), n])));
  const nameManager = () => X.nameManager(names(), here(), saveNames, f => { goTo(f.replace(/^=/, "")); });
  /** Insert… / Delete…: whole rows or columns when they are selected; otherwise ask how the other cells move. */
  const shiftDlg = (del: boolean) => {
    const g = S.last(), b = bounds();
    if (g.r0 === 0 && g.r1 >= nrows() - 1) return insertCells(del, true);
    if (Math.min(g.c0, g.c1) === 0 && Math.max(g.c0, g.c1) >= ncols() - 1) return insertCells(del, false);
    X.shiftDialog(del, how => { refocus(); if (how === "rows" || how === "cols") return insertCells(del, how === "cols"); act({ SheetShift: { k: k(), range: `${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}`, down: how === "down", del } }); });
  };
  /** Format Cells (Ctrl+1): the dialog's choices on every selected cell, in one step to undo. */
  const formatDlg = (tab?: string) => X.formatCells({ st: F.parse(sheet()?.style?.[a1(...cur())]), fmt: fmtOf(...cur()), tab }, r => {
    const b = bounds(), list: [string, string][] = [], ids: string[] = [], ops: unknown[] = [];
    eachShown((rr, cc) => {
      const id = a1(rr, cc), was = sheet()?.style?.[id] ?? "";
      let o = F.parse(was) as Record<string, unknown>;
      for (const key of r.touched) o[key] = (r.st as Record<string, unknown>)[key] || undefined;
      for (const kind of r.borders) o = X.edges(kind, r.pen, b, rr, cc, o as F.St) as Record<string, unknown>;
      const v = F.ser(o as F.St); if (v !== was) list.push([id, v]); ids.push(id);
    }, 20000);
    if (list.length) ops.push({ SheetStyle: { k: k(), cells: list } });
    if (r.fmt !== null) ops.push({ SheetCells: { k: k(), cells: ids.map(a => [a, ""]), fmt: r.fmt } });
    refocus(); if (ops.length) act({ Batch: ops });
  });
  /** Go To and the Name Box: A1, A1:C9, Sheet2!B4, or a defined name (a new name in the Name Box names the selection). */
  const goTo = (ref: string): boolean => {
    // This sheet's own name first, then the plan's.
    const named = names().filter(x => x.name.toLowerCase() === ref.trim().toLowerCase() && (!x.sheet || x.sheet === sheet()?.name)), dn = named.find(x => x.sheet) ?? named[0];
    if (dn) { if (!/^=?('(?:[^']|'')+'|[^!=(]+)?!?\$?[A-Z]+\$?\d+(:\$?[A-Z]+\$?\d+)?$/i.test(dn.formula)) { toast(`${dn.name} is ${dn.formula}: a value, not cells to go to.`); return false; } return goTo(dn.formula.replace(/^=/, "")); }
    if (/^[A-Za-z_\\][\w.\\]*$/.test(ref.trim()) && !cfBounds(ref.trim().toUpperCase()) && ref.trim().length > 1 && !/^R\d*C\d*$/i.test(ref.trim())) { const n = { name: ref.trim(), formula: here() }; saveNames([...names(), n]).then(ok => { if (ok) toast(`${n.name} now names ${n.formula.slice(1)}.`, true); }); return true; }
    const t = ref.trim().replace(/\$/g, ""), bang = t.lastIndexOf("!"), name = bang > 0 ? t.slice(0, bang).replace(/^'|'$/g, "").replace(/''/g, "'") : "", g = cfBounds((bang > 0 ? t.slice(bang + 1) : t).toUpperCase());
    if (!g) { toast(`${ref} is not a cell or range (for example B12, A1:D20 or Sheet2!A1).`); return false; }
    const tab = name ? P().sheets.findIndex(x => x.name.toLowerCase() === name.toLowerCase()) : k();
    if (tab < 0) { toast(`There is no sheet called ${name}.`); return false; }
    // The grid grows to the target first, so a cell past the rows and columns shown is reached, not clamped.
    setK(tab); setReach([Math.max(reach()[0], g.r1), Math.max(reach()[1], g.c1)]); queueMicrotask(() => { go(g.r0, g.c0); if (g.r1 > g.r0 || g.c1 > g.c0) setEnd([g.r1, g.c1]); box?.focus(); });
    return true;
  };

  // ---------- panes, mouse, columns ----------
  // Freeze panes: rows above and columns left of the cursor stay in view (saved per sheet).
  const frozen = (): [number, number] => (P().ui?.freeze?.[sheet()?.name ?? ""] as [number, number]) ?? [0, 0];
  const freeze = (v: [number, number]) => act({ Ui: { key: "freeze", value: { ...(P().ui?.freeze ?? {}), [sheet().name]: v } } });
  /** The cell under a point; frozen rows and columns do not scroll. */
  const at = (cx: number, cy: number): [number, number] => {
    const b = box.getBoundingClientRect(), [fr, fc] = frozen(), z = sheetZoom(), vy = (cy - b.top) / z - RH, vx = (cx - b.left) / z;
    const y = vy < top_(fr) ? vy : vy + box.scrollTop / z, x = fc && vx < lefts()[fc] ? vx : vx + box.scrollLeft / z;
    return [rowAt(y), lefts().findIndex((l, j) => x >= l && x < l + width(j))];
  };
  // Pictures on the sheet: anchored at a cell, dragged to another cell, resized from the corner.
  const [picSel, setPicSel] = createSignal(-1);
  const imgs = () => (sheet()?.images ?? []) as SheetImage[];
  /** Where a picture is drawn: its own size at its cell, or (placed in the cell) fitted and centred in the cell or merged range. */
  const picBox = (im: SheetImage): [number, number, number, number] => {
    const [r, c] = parseA1(im.cell), x = lefts()[c] ?? 0, y = top_(r);
    if (!im.fit) return [x, y, im.w, im.h];
    const [w, h] = fitBox(sheet(), r, c, im, rh), m = mergeAt(r, c), bw = m ? lefts()[m.c1] + width(m.c1) - x : width(c), bh = m ? top_(m.r1 + 1) - y : rh(r);
    return [x + (bw - w) / 2, y + (bh - h) / 2, w, h];
  };
  const putImgs = (images: SheetImage[]) => act({ SheetImages: { k: k(), images } });
  // Charts on the sheet: their data comes from the engine, read from their ranges after every edit.
  const charts = () => (sheet()?.charts ?? []) as ChartDef[];
  const isCS = () => !!sheet()?.chartsheet;
  // File (the backstage) closes the Format pane; it never stays on top of it.
  createEffect(() => { if (backstage()) setFmtChart(null); });
  // When the Format pane opens, the sheet scrolls so the selected chart is not under it.
  createEffect(on(fmtChart, id => {
    if (id === null || isCS()) return;
    setTimeout(() => {
      const ch = document.querySelector<HTMLElement>(".sheetgrid .schart.on"), pane = document.querySelector<HTMLElement>(".ganttview > .chartpane");
      if (!ch || !pane || !box) return;
      const over = ch.getBoundingClientRect().right + 40 - pane.getBoundingClientRect().left;
      if (over > 0) box.scrollLeft += Math.min(over, Math.max(0, ch.getBoundingClientRect().left - box.getBoundingClientRect().left - 60));
    }, 30);
  }));
  const [csSize, setCsSize] = createSignal<[number, number]>([900, 560]);
  const csRo = new ResizeObserver(es => { const r = es[0]?.contentRect; if (r && r.width > 40 && r.height > 40) setCsSize([Math.floor(r.width) - 24, Math.floor(r.height) - 24]); });
  onCleanup(() => csRo.disconnect());
  // A chart sheet's chart is selected when its tab opens; another tab starts with no chart selected.
  createEffect(on(k, () => { setChartPart(""); setChartSel(isCS() ? 0 : -1); }));
  const [chartData] = createResource(() => [tick(), k(), charts().length], () => (charts().length ? call<ChartData[]>("sheet_charts", { k: k() }) : Promise.resolve([] as ChartData[])));
  const putCharts = (list: ChartDef[], kk = k()) => act({ SheetCharts: { k: kk, charts: list } });
  /** Where a new chart goes: right of the cells used (and the charts) in the rows it covers, one column
   *  clear; below the data in its columns when that is far to the right. Never over filled cells. */
  const chartSpot = (r0: number, c0: number, c1: number, w: number, h: number) => {
    const span = (r: number, px: number) => { let n = 0; for (let y = 0; y < px && n < 500; n++) y += rh(r + n) || RH; return Math.max(1, n); };
    const after = (c: number, px: number) => { let j = c; for (let x = 0; x < px && j < c + 500; j++) x += width(j) || CW; return j; };
    const used = Object.entries(sheet()?.cells ?? {}).filter(e => e[1] !== "").map(e => parseA1(e[0].toUpperCase()));
    const others = charts().map(o => { const [r, c] = parseA1(o.cell); return { r0: r, r1: r + span(r, o.h) - 1, c0: c, c1: after(c, o.w) - 1 }; });
    const nr = span(r0, h), r1 = r0 + nr - 1;
    let c = c1;
    for (const [r, x] of used) if (r >= r0 && r <= r1) c = Math.max(c, x);
    for (const o of others) if (o.r0 <= r1 && o.r1 >= r0) c = Math.max(c, o.c1);
    if (c + 2 <= c1 + 12) return a1(r0, c + 2);
    // Too far: below everything in the columns the chart takes.
    const cR = after(c0, w) - 1;
    let r = r0;
    for (const [y, x] of used) if (x >= c0 && x <= cR) r = Math.max(r, y);
    for (const o of others) if (o.c0 <= cR && o.c1 >= c0) r = Math.max(r, o.r1);
    return a1(r + 2, c0);
  };
  /** Insert › Chart: from the selected cells (first column the categories, first row the names), placed beside them. */
  const insertChart = (kind = "column") => {
    const b = bounds(), shown = new Map((data()?.cells ?? []).map(x => [x[0], x[2]]));
    const ch = chartFrom(sheet()!.name, b.r0, b.c0, b.r1, b.c1, a1, a => shown.get(a) ?? "", kind);
    if (!ch || b.r1 === b.r0 && b.c1 === b.c0) return toast("Select the cells to chart first: a column of labels or dates and one or more columns of numbers, with their headings.");
    if (kind === "line" || kind === "scatter") ch.series = ch.series.map(s => ({ ...s, width: 2.25 }));
    ch.cell = chartSpot(b.r0, b.c0, b.c1, ch.w, ch.h);
    if (!ch.title) ch.title = `Chart ${charts().length + 1}`;
    putCharts([...charts(), ch]).then(() => { setChartSel(charts().length - 1); setTab("chart"); setFmtChart(charts()[charts().length - 1]?.id ?? null); });
  };
  const placePic = (id: number) => {
    const im = new Image();
    im.onload = () => { const w = Math.min(240, im.naturalWidth || 160), h = Math.max(8, Math.round(w * (im.naturalHeight || 80) / (im.naturalWidth || 160))); putImgs([...imgs(), { pic: id, cell: a1(...cur()), w, h, fit: true }]).then(() => { setPicSel(imgs().length - 1); box.focus(); }); };
    im.src = picData(id);
  };
  const picDrag = (e: MouseEvent, i: number, resize: boolean) => {
    e.preventDefault(); e.stopPropagation(); setPicSel(i); box.focus();
    const o = imgs()[i], x0 = e.clientX;
    let next = o;
    const mv = (m: MouseEvent) => {
      if (resize) { const w = Math.max(16, o.w + (m.clientX - x0) / sheetZoom()); next = { ...o, w: Math.round(w), h: Math.max(8, Math.round(w * o.h / o.w)) }; }
      else { const [r, c] = at(m.clientX, m.clientY); if (r >= 0 && c >= 0) next = { ...o, cell: a1(r, c) }; }
      const el = document.querySelector<HTMLElement>(`.simg[data-i="${i}"]`);
      if (el) { const [r, c] = parseA1(next.cell); Object.assign(el.style, { left: `${lefts()[c]}px`, top: `${top_(r)}px`, width: `${next.w}px`, height: `${next.h}px` }); }
    };
    const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); if (next !== o) putImgs(imgs().map((x, j) => (j === i ? next : x))); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  };
  // While a selection is dragged out, the Name Box shows its size ("3R × 2C").
  const [sizing, setSizing] = createSignal(false);
  const sizeText = () => { const b = bounds(); return `${b.r1 - b.r0 + 1}R × ${b.c1 - b.c0 + 1}C`; };
  const down = (e: MouseEvent) => {
    setPicSel(-1); setChartSel(-1);
    if (e.button !== 0) return;
    const [r, c] = at(e.clientX, e.clientY);
    if (r < 0) return;
    tabCol = null;
    if (pointing() && c >= 0) {
      // Building a formula: the click (or drag) adds a reference instead of leaving the cell; Shift+click stretches it to a range.
      e.preventDefault();
      const [ar, ac] = e.shiftKey && point() ? [pref.ar, pref.ac] : [r, c];
      pointTo(ar, ac, r, c);
      const mv = (m: MouseEvent) => { const [r2, c2] = at(m.clientX, m.clientY); if (r2 >= 0 && c2 >= 0) pointTo(ar, ac, r2, c2); };
      const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); };
      addEventListener("mousemove", mv); addEventListener("mouseup", up);
      return;
    }
    if (edit() === null && c >= 0 && !e.shiftKey && onEdge(e)) return moveDrag(e);
    if (edit() !== null) commit(null);
    // Ctrl+click on a link opens it (after showing where it goes).
    if ((e.ctrlKey || e.metaKey) && c >= 0 && linkOf(r, c)) { e.preventDefault(); go(r, c); openLink(linkOf(r, c)!); return; }
    const mg = c >= 0 && !e.shiftKey ? mergeAt(r, c) : undefined;
    if (c < 0) S.rows(r, r, e.shiftKey, e.ctrlKey); else if (mg) { go(mg.r0, mg.c0, false, e.ctrlKey); setEnd([mg.r1, mg.c1]); } else go(r, c, e.shiftKey, e.ctrlKey);
    const mv = (m: MouseEvent) => { const [r2, c2] = at(m.clientX, m.clientY); setEnd([Math.max(0, r2), c < 0 ? ncols() - 1 : c2 < 0 ? end()[1] : c2]); setSizing(true); };
    const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); setSizing(false); if (F.painter() !== null && paintFmt !== null) { const f = paintFmt; paintFmt = null; setFmt(f); } F.painted(); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  };
  /** Whether the pointer is on the selection's border (not its fill handle): a drag from there moves the cells. */
  const onEdge = (e: MouseEvent) => {
    if (S.ranges().length !== 1 || isCS() || sheetMode() === "breaks") return false;
    const bx = box.getBoundingClientRect(), z = sheetZoom(), [fr, fc] = frozen(), vy = (e.clientY - bx.top) / z - RH, vx = (e.clientX - bx.left) / z;
    const y = vy < top_(fr) ? vy : vy + box.scrollTop / z, x = fc && vx < lefts()[fc] ? vx : vx + box.scrollLeft / z;
    const b = bounds(), c1 = Math.min(b.c1, ncols() - 1), L = lefts()[b.c0], R = lefts()[c1] + width(c1), T = top_(b.r0), B = top_(Math.min(b.r1, nrows() - 1) + 1), m = 3 / z;
    if (x < L - m || x > R + m || y < T - m || y > B + m || (x > R - 8 && y > B - 8)) return false;
    return x < L + m || x > R - m || y < T + m || y > B - m;
  };
  const [moving, setMoving] = createSignal<{ r0: number; c0: number; r1: number; c1: number; copy: boolean } | null>(null);
  /** Drag the selection by its border to move it (a cut and paste: formulas that read it follow); Ctrl copies it. */
  const moveDrag = (e: MouseEvent) => {
    e.preventDefault(); box.focus();
    const b = bounds(), [sr, sc] = at(e.clientX, e.clientY);
    let to: [number, number] | null = null;
    const mv = (m: MouseEvent) => {
      const [r, c] = at(m.clientX, m.clientY); if (r < 0 || c < 0) return;
      const t: [number, number] = [Math.max(0, b.r0 + r - sr), Math.max(0, b.c0 + c - sc)];
      to = t[0] === b.r0 && t[1] === b.c0 ? null : t;
      setMoving(to ? { r0: t[0], c0: t[1], r1: t[0] + b.r1 - b.r0, c1: t[1] + b.c1 - b.c0, copy: m.ctrlKey || m.metaKey } : null);
    };
    const up = (u: MouseEvent) => {
      removeEventListener("mousemove", mv); removeEventListener("mouseup", up); setMoving(null);
      if (to) return moveCells(b, to, u.ctrlKey || u.metaKey);
      const [r, c] = at(u.clientX, u.clientY); if (r >= 0 && c >= 0) go(r, c, false, u.ctrlKey || u.metaKey);
    };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  };
  const moveCells = async (b: { r0: number; c0: number; r1: number; c1: number }, [tr, tc]: [number, number], copy: boolean) => {
    const h = b.r1 - b.r0, w = b.c1 - b.c0, inB = (r: number, c: number) => r >= b.r0 && r <= b.r1 && c >= b.c0 && c <= b.c1;
    const full = Object.entries(sheet()?.cells ?? {}).some(([a, v]) => { if (!v) return false; const [r, c] = parseA1(a); return r >= tr && r <= tr + h && c >= tc && c <= tc + w && (copy || !inB(r, c)); });
    if (full && !(await askYes(copy ? "Copy Cells" : "Move Cells", "There is already data where these cells go. Replace it?", "Replace"))) return box.focus();
    if (await act({ SheetMoveCells: { k: k(), range: `${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}`, to: a1(tr, tc), copy } })) { setCur([tr, tc]); setEnd([tr + h, tc + w]); }
    box.focus();
  };
  const colDown = (e: MouseEvent, c: number) => {
    e.stopPropagation();
    if (pointing()) { e.preventDefault(); pointText(`${colName(c)}:${colName(c)}`); return; }
    if (edit() !== null) commit(null);
    S.cols(c, c, e.shiftKey, e.ctrlKey); box.focus();
  };
  const saveWidths = (widths: Record<number, number>) => act({ Sheet: { k: k(), sheet: { ...sheet(), widths } } });
  const resize = (e: MouseEvent, c: number) => {
    e.preventDefault(); e.stopPropagation();
    const x0 = e.clientX, w0 = width(c);
    const mv = (m: MouseEvent) => setTw([c, Math.max(24, Math.round(w0 + (m.clientX - x0) / sheetZoom()))]);
    const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); const t = tw(); if (t) saveWidths({ ...(sheet().widths ?? {}), [c]: t[1] }).then(() => setTw(null)); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  };
  /** Double-click on a column edge: fit the widest text in the column. */
  const autofit = (c: number) => {
    const w = Math.max(40, ...[...cells().values()].filter(x => parseA1(x[0])[1] === c).map(x => x[2].length * 7.2 + (fmtOf(...parseA1(x[0])) === "flag" ? 26 : 12)));
    saveWidths({ ...(sheet().widths ?? {}), [c]: Math.min(600, Math.round(w)) });
  };
  const newName = (base = "Sheet") => { let n = P().sheets.length + 1; while (P().sheets.some(s2 => s2.name.toLowerCase() === `${base}${n}`.toLowerCase())) n++; return `${base}${n}`; };
  const addSheet = () => act({ Sheet: { k: null, sheet: { name: newName(), cells: {}, fmt: {}, widths: {} } } }).then(() => setK(P().sheets.length - 1));
  // Tabs as in a spreadsheet: double-click renames in place; right-click for the rest; drag to move.
  const [renaming, setRenaming] = createSignal(-1);
  const rename = (i: number, n: string) => {
    setRenaming(-1); n = n.trim();
    if (!n || n === P().sheets[i].name) return;
    if (/[:\\/?*[\]]/.test(n) || n.length > 31) return toast("A sheet name has at most 31 characters and none of : \\ / ? * [ ].");
    const old = P().sheets[i].name, fz = { ...(P().ui?.freeze ?? {}) } as Record<string, unknown>;
    const ops: unknown[] = [{ Sheet: { k: i, sheet: { ...P().sheets[i], name: n } } }];
    if (fz[old]) { fz[n] = fz[old]; delete fz[old]; ops.push({ Ui: { key: "freeze", value: fz } }); }
    act({ Batch: ops });
  };
  const putTab = (i: number, x: Partial<SheetData>) => act({ Sheet: { k: i, sheet: { ...P().sheets[i], ...x } } });
  const delSheet = async (i: number) => { if (await askYes("Delete Sheet", `Delete the sheet ${P().sheets[i].name}? Formulas on other sheets that read it will show #REF!.`, "Delete")) act({ Sheet: { k: i, sheet: null } }).then(() => setK(Math.max(0, Math.min(i, P().sheets.length - 1)))); };
  /** Moves (or copies) a sheet into another open plan, such as a subplan of this master. */
  const toPlan = async (i: number, j: number, copy: boolean) => { const r = await call<[Out, string]>("sheet_to_plan", { k: i, to: j, copy }); if (r) { setOut(r[0]); setK(Math.max(0, Math.min(i, P().sheets.length - 1))); toast(r[1], true); } };
  const moveCopy = (i: number) => openDialog(() => {
    const [to, setTo] = createSignal(i), [copy, setCopy] = createSignal(false), [plan, setPlan] = createSignal(out()?.tab ?? 0);
    // The other open plans: a master's sheet can go to one of its subplans (and back).
    const plans = () => (out()?.tabs ?? []).map((t, j) => [j, t.name + (j === out()?.tab ? " (this plan)" : t.role === "master" ? " (master)" : t.role === "sub" ? " (subplan)" : "")] as [number, string]);
    return <Dialog title="Move or Copy" okText="OK" ok={async () => {
      if (plan() !== out()?.tab) {
        return toPlan(i, plan(), copy());
      }
      const n = P().sheets.length, dest = Math.min(to(), n);
      if (copy()) {
        // A copy's name stays within 31 characters, so it fits a workbook.
        const named = (j: number) => { const t = ` (${j})`; return P().sheets[i].name.slice(0, 31 - t.length).trimEnd() + t; };
        let j = 2, name = named(j); while (P().sheets.some(x => x.name.toLowerCase() === name.toLowerCase())) name = named(++j);
        await act({ Sheet: { k: null, sheet: { ...JSON.parse(JSON.stringify(P().sheets[i])), name } } });
        if (dest < n) await act({ SheetMove: { from: n, to: dest } });
        setK(dest);
      } else { const t = dest > i ? dest - 1 : dest; if (t !== i) await act({ SheetMove: { from: i, to: t } }); setK(t); }
    }}>
      <Show when={plans().length > 1}><Row label="To plan"><select class="mcplan" value={plan()} onChange={e => setPlan(+e.currentTarget.value)}><For each={plans()}>{([j, n]) => <option value={j}>{n}</option>}</For></select></Row></Show>
      <Show when={plan() === out()?.tab} fallback={<p class="muted">The sheet goes after that plan's sheets, with its pictures. Its formulas on plan data (Tasks[…], ProjectFinish…) then read that plan. Save both plans to keep the change.</p>}>
      <p>Move <b>{P().sheets[i].name}</b> before sheet:</p>
      <div class="mclist"><For each={[...P().sheets.map((x, j) => [j, x.name] as [number, string]), [P().sheets.length, "(move to end)"] as [number, string]]}>{([j, n]) => <button classList={{ on: to() === j }} onClick={() => setTo(j)}>{n}</button>}</For></div></Show>
      <label class="chk"><input type="checkbox" checked={copy()} onChange={e => setCopy(e.currentTarget.checked)} /> Create a copy</label>
    </Dialog>;
  });
  const tabColor = (i: number, c: string) => putTab(i, { color: c });
  const tabMenu = (e: MouseEvent, i: number) => {
    const hidden = P().sheets.map((x, j) => [j, x] as const).filter(([, x]) => x.hidden);
    openMenu(e, [
      { label: "Insert", run: addSheet },
      { label: "Delete", run: () => delSheet(i) },
      { label: "Rename", run: () => setRenaming(i) },
      { label: "Move or Copy…", run: () => moveCopy(i) },
      ...((out()?.tabs ?? []).length > 1 ? [{ label: "Move to Plan", sub: (out()?.tabs ?? []).map((t, j) => ({ label: t.name + (t.role === "master" ? " (master)" : t.role === "sub" ? " (subplan)" : ""), off: j === out()?.tab, run: () => toPlan(i, j, false) })) }] : []),
      "-",
      { label: "Tab Color…", icon: "palette", swatch: P().sheets[i].color || undefined, run: () => colorPalette(e, P().sheets[i].color, c => tabColor(i, c), "No Color") },
      "-",
      { label: "Hide", off: P().sheets.filter(x => !x.hidden).length < 2, run: () => { putTab(i, { hidden: true }).then(() => { const v = P().sheets.findIndex(x => !x.hidden); setK(Math.max(0, v)); }); } },
      { label: "Unhide", off: !hidden.length, sub: hidden.length ? hidden.map(([j, x]) => ({ label: x.name, run: () => putTab(j, { hidden: false }).then(() => setK(j)) })) : undefined },
    ]);
  };
  const [dragTab, setDragTab] = createSignal(-1);
  // Tabs that do not fit scroll: ‹ › and ≡ (every sheet) appear, and the tab shown is kept in view.
  const [tabsOver, setTabsOver] = createSignal(false);
  let tabsEl: HTMLDivElement | undefined;
  const fitTabs = () => { if (tabsEl) setTabsOver(tabsEl.scrollWidth > tabsEl.clientWidth + 1); };
  const tabsRo = new ResizeObserver(fitTabs);
  const tabsRef = (el: HTMLDivElement) => { tabsEl = el; tabsRo.observe(el); };
  onCleanup(() => tabsRo.disconnect());
  createEffect(on(() => [k(), P().sheets.length, P().sheets.map(x => x.name).join("|")], () => requestAnimationFrame(() => { fitTabs(); tabsEl?.querySelector<HTMLElement>("button.on")?.scrollIntoView({ block: "nearest", inline: "nearest" }); })));
  /** Hide or show the selected rows or columns (Unhide also shows hidden ones inside the selection). */
  const hideLines = (cols: boolean, hide: boolean) => {
    const b = bounds(), [a, z] = cols ? [b.c0, b.c1] : [b.r0, b.r1], key = cols ? "hide_cols" : "hide_rows";
    const now = new Set((cols ? sheet()?.hide_cols : sheet()?.hide_rows) ?? []);
    for (let i = a; i <= Math.min(z, a + 20000); i++) { if (hide) now.add(i); else now.delete(i); }
    // Unhide with one line selected next to hidden ones: show the hidden run beside it.
    if (!hide && a === z) { for (const d of [-1, 1]) { let i = a + d; while (now.has(i)) { now.delete(i); i += d; } } }
    act({ Sheet: { k: k(), sheet: { ...sheet(), [key]: [...now].sort((x, y) => x - y) } } });
  };
  const unhideAll = () => act({ Sheet: { k: k(), sheet: { ...sheet(), hide_rows: [], hide_cols: [] } } });
  const condList = () => sheet()?.cond ?? [];
  const setCond = (l: CondRule[]) => act({ Sheet: { k: k(), sheet: { ...sheet(), cond: l } } });
  const selA1 = () => { const b = bounds(); return b.r0 === b.r1 && b.c0 === b.c1 ? a1(b.r0, b.c0) : `${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}`; };
  const condMenuAt = (e: MouseEvent) => openMenu(e, condMenu(selA1(), condList, setCond, () => { const b = bounds(); setCond(condList().filter(r => { const x = cfBounds(r.range); return !x || x.r1 < b.r0 || x.r0 > b.r1 || x.c1 < b.c0 || x.c0 > b.c1; })); }));
  // ---------- Find and Replace (Ctrl+F, Ctrl+H) ----------
  const findDialog = (replace: boolean) => openDialog(() => {
    const [q, setQ] = createSignal(""), [w, setW] = createSignal(""), [mc, setMc] = createSignal(false), [whole, setWhole] = createSignal(false), [note, setNote] = createSignal("");
    const [look, setLook] = createSignal("both"), [every, setEvery] = createSignal(false), [found, setFound] = createSignal<[number, string, string][]>([]);
    const hit = (t: string) => { const a = mc() ? t : t.toLowerCase(), b = mc() ? q() : q().toLowerCase(); return !!b && (whole() ? a === b : a.includes(b)); };
    /** Values shown, formulas typed, or both. */
    const hitCell = (shown: string, typed: string) => (look() !== "formulas" && hit(shown)) || (look() !== "values" && !!typed && hit(typed));
    const order = () => [...cells().values()].map(x => [parseA1(x[0]), x] as const).sort((p2, q2) => p2[0][0] - q2[0][0] || p2[0][1] - q2[0][1]);
    /** Find All: every match on this sheet (or every sheet: what was typed there), to click through. */
    const findAll = () => {
      const out: [number, string, string][] = [];
      P().sheets.forEach((sh, i) => {
        if (i === k()) order().forEach(([, x]) => { if (hitCell(x[2], x[1])) out.push([i, x[0], x[2]]); });
        else if (every() && !sh.hidden) Object.entries(sh.cells).forEach(([a, t]) => { if (hitCell(t, t)) out.push([i, a, t]); });
      });
      setFound(out.slice(0, 500)); setNote(`${out.length} cell${out.length === 1 ? "" : "s"} found.`);
    };
    const next = () => {
      const [r0, c0] = cur(), list = order().filter(([, x]) => hitCell(x[2], x[1]));
      if (!list.length) return setNote(`Nothing found for “${q()}”.`);
      const after = list.find(([[r, c]]) => r > r0 || (r === r0 && c > c0)) ?? list[0];
      go(after[0][0], after[0][1]); setNote(`${list.length} cell${list.length > 1 ? "s" : ""} found.`);
    };
    const swap = (t: string) => { const re = new RegExp(q().replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), mc() ? "g" : "gi"); return whole() ? w() : t.replace(re, () => w()); };
    const replaceOne = () => { const t = input(k(), ...cur()); if (t && hit(t)) put([[a1(...cur()), swap(t)]]); next(); };
    const replaceAll = () => {
      let n = 0; const ops = P().sheets.map((sh, i) => [i, i === k() || every() ? Object.entries(sh.cells).filter(([, t]) => hit(t)).map(([a, t]) => [a, swap(t)]) : []] as const).filter(([, l]) => l.length).map(([i, l]) => { n += l.length; return { SheetCells: { k: i, cells: l, fmt: null } }; });
      if (ops.length) act({ Batch: ops }); setNote(`Replaced in ${n} cell${n === 1 ? "" : "s"}.`);
    };
    return <Dialog title={replace ? "Find and Replace" : "Find"} help="sheetediting">
      <div class="form">
        <Row label="Find"><input value={q()} onInput={e => setQ(e.currentTarget.value)} onKeyDown={e => { if (e.key === "Enter") { e.preventDefault(); e.stopPropagation(); next(); } }} /></Row>
        <Show when={replace}><Row label="Replace with"><input value={w()} onInput={e => setW(e.currentTarget.value)} /></Row></Show>
        <Row label=""><label class="chk"><input type="checkbox" checked={mc()} onChange={e => setMc(e.currentTarget.checked)} />Match case</label><label class="chk"><input type="checkbox" checked={whole()} onChange={e => setWhole(e.currentTarget.checked)} />Match the whole cell</label></Row>
        <Row label="Look in"><select onChange={e => setLook(e.currentTarget.value)}><option value="both">Values and formulas</option><option value="values">Values shown</option><option value="formulas">Formulas typed</option></select></Row>
        <Row label=""><label class="chk"><input type="checkbox" checked={every()} onChange={e => setEvery(e.currentTarget.checked)} />Every sheet (Find All and Replace All)</label></Row>
      </div>
      <p class="muted">{note() || "Looks in the values shown and in what was typed (formulas too)."}</p>
      <div class="row2"><button class="btn pri" onClick={next}>Find Next</button><button class="btn" onClick={findAll}>Find All</button><Show when={replace}><button class="btn" onClick={replaceOne}>Replace</button><button class="btn" onClick={replaceAll}>Replace All</button></Show></div>
      <Show when={found().length}><div class="mclist findall"><For each={found()}>{([i, at, t]) => <button onClick={() => { setK(i); queueMicrotask(() => { const [r, c] = parseA1(at); go(r, c); }); }}><b>{P().sheets[i]?.name}!{at}</b> {t}</button>}</For></div></Show>
    </Dialog>;
  });
  // ---------- the sheet's own page setup (Sheet Tools › Format) ----------
  const page = (): SheetPage => sheet()?.page ?? {};
  const setPage = (x: Partial<SheetPage>) => act({ Sheet: { k: k(), sheet: { ...sheet(), page: { ...page(), ...x } } } });
  const areaFromSel = () => { const b = bounds(); setPage({ area: `${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}` }); toast(`Print area: ${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}. Only these cells print.`, true); };
  const titlesFromSel = () => { const b = bounds(); setPage({ titles: `${b.r0 + 1}:${b.r1 + 1}` }); toast(`Rows ${b.r0 + 1}–${b.r1 + 1} print at the top of every page.`, true); };
  const addTo = (l: number[] | undefined, x: number) => [...new Set([...(l ?? []), x])].sort((a, b) => a - b);
  /** A new page at the cursor: above its row and left of its column ("row" or "col" for only one of them). */
  const breakHere = (only?: "row" | "col") => {
    const [r, c] = cur(), row = only !== "col" && r > 0, cl = only !== "row" && c > 0;
    if (!row && !cl) return toast(only === "col" ? "Select a cell right of column A: the new page starts at its column." : "Select a cell below the first row: the new page starts at its row.");
    setPage({ ...(row ? { breaks: addTo(page().breaks, r) } : {}), ...(cl ? { col_breaks: addTo(page().col_breaks, c) } : {}) }); setSheetMode("breaks");
  };
  const unbreakHere = () => setPage({ breaks: (page().breaks ?? []).filter(b => b !== cur()[0]), col_breaks: (page().col_breaks ?? []).filter(b => b !== cur()[1]) });
  const resetBreaks = () => setPage({ breaks: [], col_breaks: [] });
  // ---------- Page Breaks view: drag the blue print-area edges and the page breaks ----------
  const colX = (c: number) => (c < ncols() ? lefts()[c] : (lefts()[ncols() - 1] ?? HW) + width(ncols() - 1) + (c - ncols()) * CW);
  const abox = createMemo(() => { const p = sheetMode() === "breaks" ? sheetPages() : []; if (!p.length) return null; return { r0: Math.min(...p.map(x => x.r0)), r1: Math.max(...p.map(x => x.r1)), c0: Math.min(...p.map(x => x.c0)), c1: Math.max(...p.map(x => x.c1)) }; });
  const rowCuts = () => { const b = abox(); return b ? [...new Set(sheetPages().map(p => p.r0))].filter(r => r > b.r0).sort((x, y) => x - y) : []; };
  const colCuts = () => { const b = abox(); return b ? [...new Set(sheetPages().map(p => p.c0))].filter(c => c > b.c0).sort((x, y) => x - y) : []; };
  type PDrag = { kind: "top" | "bottom" | "left" | "right" | "row" | "col"; from: number; to: number };
  const [pdrag, setPdrag] = createSignal<PDrag | null>(null);
  /** The row or column edge nearest the pointer. */
  const edgeAt = (e: MouseEvent, v: boolean) => {
    const b = box.getBoundingClientRect(), [r, c] = at(e.clientX, e.clientY);
    const z = sheetZoom();
    if (v) { const x = (e.clientX - b.left + box.scrollLeft) / z; return Math.max(0, c < 0 ? 0 : x - colX(c) > width(c) / 2 ? c + 1 : c); }
    const y = (e.clientY - b.top + box.scrollTop) / z - RH; return Math.max(0, r < 0 ? 0 : y - top_(r) > rh(r) / 2 ? r + 1 : r);
  };
  const pageDrag = (e: MouseEvent, kind: PDrag["kind"], from: number) => {
    e.preventDefault(); e.stopPropagation();
    const v = kind === "left" || kind === "right" || kind === "col";
    setPdrag({ kind, from, to: from });
    const mv = (m: MouseEvent) => setPdrag({ kind, from, to: edgeAt(m, v) });
    const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); const d = pdrag(); setPdrag(null); if (d && d.to !== d.from) dropPage(d); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  };
  /** A dragged edge: the print area's sides set the area; a break moved inside it becomes a manual one (dragged out, it goes). A page made larger than the paper shrinks the print to fit, as the page setup's scale. */
  const dropPage = (d: PDrag) => {
    const b = abox(); if (!b) return;
    const pg = page(), x: Partial<SheetPage> = {};
    if (d.kind === "row" || d.kind === "col") {
      const row = d.kind === "row", [lo, hi] = row ? [b.r0, b.r1] : [b.c0, b.c1], key = row ? "breaks" : "col_breaks";
      const list = (pg[key] ?? []).filter(z => z !== d.from);
      const inside = d.to > lo && d.to <= hi, at = inside ? d.to : d.from;
      x[key] = inside ? addTo(list, d.to) : list;
      // The pages either side of the break (or the one page it leaves, when dragged out) must fit the paper: if not, the print shrinks to fit.
      const cuts = (row ? rowCuts() : colCuts()).filter(z => z !== d.from), prev = Math.max(lo, ...cuts.filter(z => z < at)), next = Math.min(hi + 1, ...cuts.filter(z => z > at));
      const span = (u: number, v: number) => (row ? top_(v) - top_(u) : colX(v) - colX(u)), room = pageRoom();
      const need = inside ? Math.max(span(prev, d.to), span(d.to, next)) : span(prev, next), have = row ? room.h : room.w;
      if (need > have) { x.scale = Math.max(10, Math.floor((room.k * 100 * have) / need * 0.97)); x.fit_w = 0; x.fit_h = 0; }
    } else {
      const r = { ...b };
      if (d.kind === "top") r.r0 = d.to; if (d.kind === "bottom") r.r1 = d.to - 1; if (d.kind === "left") r.c0 = d.to; if (d.kind === "right") r.c1 = d.to - 1;
      const [r0, r1, c0, c1] = [Math.min(r.r0, r.r1), Math.max(r.r0, r.r1), Math.min(r.c0, r.c1), Math.max(r.c0, r.c1)];
      x.area = `${a1(r0, c0)}:${a1(r1, c1)}`;
    }
    setPage(x);
  };
  /** Plan Data ▾ on the ribbon: the ready-made live lists, then the dialog for any list. */
  const planItems = (): Item[] => [
    { label: "Project facts", run: projectFacts }, { label: "Milestones", run: () => quickList("Tasks", "milestones", ["Name", "Finish", "% Complete"]) },
    { label: "Critical", run: () => quickList("Tasks", "critical", ["Name", "Start", "Finish", "Total Float", "% Complete"]) }, { label: "Late", run: () => quickList("Tasks", "late", ["Name", "Finish", "% Complete"]) },
    { label: "Next 4 weeks", run: () => quickList("Tasks", "next", ["Name", "Start", "Finish", "Resources"], "Start") }, { label: "In progress", run: () => quickList("Tasks", "now", ["Name", "Start", "Finish", "% Complete"]) },
    { label: "Resources", run: () => quickList("Resources", "", ["Name", "Group", "Country", "Work"]) }, "-", { label: "Task value…", run: taskValue }, { label: "Custom list…", icon: "table", run: planData },
  ];
  /** A table's name into the formula being typed (or a new formula), ready for its columns. */
  const tableRef = (t: string) => { if (edit() === null) { startEdit(`=${t}[`); return; } const x = edit()!, at = caret(); setText(x.slice(0, at) + `${t}[` + x.slice(at), at + t.length + 1); };
  /** The Name Box list: the defined names (go to their cells) and the plan's tables (into a formula). */
  const nameList = (e: MouseEvent) => {
    const c = cat(), tabs = ["Tasks", "Resources", ...(c?.documents?.length ? ["Documents"] : []), ...(c?.transmittals?.length ? ["Transmittals"] : []), ...(c?.orders?.length ? ["Orders"] : []), ...(c?.expediting?.length ? ["Expediting"] : []), ...(c?.more ?? []).map(m => m[0])];
    const ns = names().filter(n => !n.sheet || n.sheet === sheet()?.name);
    openMenu(e, [...(ns.length ? ns.map(n => ({ label: n.name, keys: n.formula.replace(/^=/, "").slice(0, 28), run: () => { if (goTo(n.name)) box?.focus(); } } as Item)) : [{ label: "Define Name…", run: defineName } as Item]),
      "-", { label: "Tables", sub: tabs.map(t => ({ label: t, run: () => tableRef(t) })) }, { label: "Name Manager…", run: nameManager }]);
  };
  const audit = V.visApi({ k, sheet, sel: bounds, cur, has: (r, c) => !!cells().get(a1(r, c))?.[2], shown: (r, c) => cells().get(a1(r, c))?.[2] ?? "", focus: () => box?.focus() });
  createEffect(on(k, () => V.setArrows([]), { defer: true }));
  const api: SheetApi = {
    ...audit, resetBreaks, planItems, selStats: () => stats(),
    frozen: () => !!(frozen()[0] || frozen()[1]), pen, merged,
    border, borderItems, merge, cellStyle, clearKind, fillDown, fillRight, fillSeries, sortRows, rowHeight, colWidth, autofitRows, autofitCols,
    autoSum, sumItems, insertFn, planData, fmtItems, setFmt, moreDecimals, insertCells, addSheet, rename: () => setRenaming(k()), del: () => delSheet(k()), moveCopy: () => moveCopy(k()), tabMenu: (e: MouseEvent) => tabMenu(e, k()),
    picture: (e: MouseEvent) => pictureMenu(e, placePic), chart: (kind?: string) => insertChart(typeof kind === "string" ? kind : "column"), freeze: () => freeze(frozen()[0] || frozen()[1] ? [0, 0] : [cur()[0], cur()[1]]),
    fmtLabel: () => FORMATS.find(f => f[1] === fmtOf(...cur()))?.[0].split(" (")[0] ?? (fmtOf(...cur()) || "General"),
    copy: () => { navigator.clipboard?.writeText(copy()).catch(() => {}); box?.focus(); }, cut: () => { navigator.clipboard?.writeText(copy(true)).catch(() => {}); box?.focus(); },
    paste: async () => { await pasteAll(await clipText()); box?.focus(); },
    focus: () => { box?.focus(); F.setTarget(fmtTarget); },
    page, setPage, areaFromSel, titlesFromSel, breakHere, unbreakHere, condMenu: condMenuAt, hideLines, unhideAll, find: () => findDialog(false), replace: () => findDialog(true),
    formatCells: formatDlg, shiftDlg, customSort, dedupe, toggleFilter, clearFilter, filterByValue, filtering: () => !!sheet()?.filter, editNote, deleteNotes, editList, goTo: () => X.goToDialog(goTo),
    editLink, defineName, nameManager, circle, clearCircles: () => setCircles(false), circling: () => circles(),
    insertShift: (del: boolean, down: boolean) => { const b = bounds(); act({ SheetShift: { k: k(), range: `${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}`, down, del } }); },
  };
  setSheetApi(api);
  onCleanup(() => { if (sheetApi() === api) setSheetApi(null); });
  // The tab shown is never a hidden one.
  createEffect(() => { const sh = P().sheets; if (sh[k()]?.hidden) { const v = sh.findIndex(x => !x.hidden); if (v >= 0) setK(v); } });
  const vis = createMemo(() => { const z = sheetZoom(), f = Math.max(0, rowAt(top() / z) - 2), l = Math.min(nrows() - 1, rowAt((top() + h()) / z) + 4); return Array.from({ length: Math.max(0, l - f + 1) }, (_, j) => f + j); });
  const curCell = () => cells().get(a1(...cur()));
  /** The formula being typed in pieces, each reference in the colour of its box on the grid (drawn under the formula bar's text). */
  const hlParts = createMemo((): [string, string][] => {
    const t = edit(); if (t === null || !t.startsWith("=")) return [];
    const out: [string, string][] = []; let at = 0;
    refs(t).forEach((r, i) => { if (r.start > at) out.push([t.slice(at, r.start), ""]); out.push([t.slice(r.start, r.end), COLORS[i % COLORS.length]]); at = r.end; });
    if (at < t.length) out.push([t.slice(at), ""]);
    return out;
  });
  const [tall, setTall] = createSignal(false);
  let hlEl: HTMLDivElement | undefined;
  /** Coloured boxes round the references of the formula being typed (those on the tab shown). */
  const boxes = createMemo(() => {
    if (edit() === null || !edit()!.startsWith("=") || !home()) return [];
    const here = sheet()?.name.toLowerCase();
    return refs(edit()!).map((r, i) => ({ ...r, color: COLORS[i % COLORS.length] })).filter(r => (r.sheet ? r.sheet.toLowerCase() === here : home()!.k === k()) && r.c1 < ncols());
  });
  /** A cell's look: its style, and how its text sits when wrapped, aligned up or down, or in a tall row. */
  const cellCss = (r: number, c: number, hgt: number, st = sheet()?.style?.[a1(r, c)]): JSX.CSSProperties => {
    // Line breaks typed with Alt+Enter show as lines (wrapped text also wraps).
    const p = F.parse(st), o = { ...(V.tableCss(tables(), r, c) as Record<string, string>), ...(F.css(st) as Record<string, string>), ...lookCss(looks().get(a1(r, c))) }, nl = (cells().get(a1(r, c))?.[2] ?? "").includes("\n"), flex = p.w || p.v || nl || hgt !== RH;
    if (!flex) return { ...o, "line-height": `${hgt - 1}px` };
    return { ...o, display: "flex", "align-items": p.v === "t" ? "flex-start" : p.v === "b" ? "flex-end" : "center", "justify-content": o["justify-content"] ?? (cells().get(a1(r, c))?.[3] ? "flex-end" : "flex-start"),
      "line-height": p.w || nl ? "1.25" : `${RH - 3}px`, "white-space": p.w ? "pre-wrap" : nl ? "pre" : "nowrap", "text-align": o["text-align"] ?? "left", "padding-top": "1px", "padding-bottom": "1px" } as JSX.CSSProperties;
  };
  /** Text runs on over the empty cells to its right (unless it wraps, is a number or the next cell has something). */
  const spill = (r: number, c: number): JSX.CSSProperties => {
    const x = cells().get(a1(r, c));
    if (!x?.[2] || x[3] || mergeAt(r, c)) return {};
    const p = F.parse(sheet()?.style?.[a1(r, c)]); if (p.w || p.a === "r" || p.a === "c") return {};
    if (cells().get(a1(r, c + 1))?.[2] || mergeAt(r, c + 1)) return {};
    return { overflow: "visible", "text-overflow": "clip", "z-index": 1, position: "relative" };
  };
  /** Merged ranges drawn over the grid: the top-left cell's value and style across the range. */
  const MergeView = (m: { r0: number; c0: number; r1: number; c1: number }) => {
    const x = () => cells().get(a1(m.r0, m.c0)), st = () => sheet()?.style ?? {};
    const sides = () => { const t = F.parse(st()[a1(m.r0, m.c0)]), b = F.parse(st()[a1(m.r1, m.c0)]), rr = F.parse(st()[a1(m.r0, m.c1)]); return { "border-bottom": F.line(b.bb) ?? "1px solid var(--line2)", "border-right": F.line(rr.br) ?? "1px solid var(--line2)", ...(t.bt ? { "border-top": F.line(t.bt) } : {}), ...(t.bl ? { "border-left": F.line(t.bl) } : {}) }; };
    return <div class="c mcell" classList={{ r: !!x()?.[3], sin: inR(m.r0, m.c0), at: cur()[0] === m.r0 && cur()[1] === m.c0, editing: edit() !== null && home()?.r === m.r0 && home()?.c === m.c0 }}
      style={{ left: `${lefts()[m.c0]}px`, top: `${top_(m.r0)}px`, width: `${lefts()[m.c1] + width(m.c1) - lefts()[m.c0]}px`, height: `${top_(m.r1 + 1) - top_(m.r0)}px`, ...cellCss(m.r0, m.c0, top_(m.r1 + 1) - top_(m.r0)), ...sides() }}>
      <Show when={fmtOf(m.r0, m.c0) === "flag" && x()?.[2]} fallback={<span>{x()?.[2] ?? ""}</span>}><FlagText country={x()![2]} /></Show></div>;
  };
  const saveHeights = (r: number, hgt: number | null) => { const hs = { ...(sheet().heights ?? {}) }; if (hgt === null || hgt === RH) delete hs[r]; else hs[r] = hgt; return act({ Sheet: { k: k(), sheet: { ...sheet(), heights: hs } } }); };
  const rowResize = (e: MouseEvent, r: number) => {
    e.preventDefault(); e.stopPropagation();
    const y0 = e.clientY, h0 = rh(r);
    const mv = (m: MouseEvent) => setTh([r, Math.max(8, Math.round(h0 + (m.clientY - y0) / sheetZoom()))]);
    const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); const t = th(); if (t) saveHeights(t[0], t[1]).then(() => setTh(null)); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  };
  /** The in-cell editor: a box that grows with the lines typed (Alt+Enter); a country cell keeps its list of countries. */
  const EditBox = () => {
    // Over a merged range the box covers the whole range (and hides its text), so nothing shows twice.
    const box2 = () => {
      const hm = home()!, m = mergeAt(hm.r, hm.c);
      const w = m ? lefts()[m.c1] + width(m.c1) - lefts()[m.c0] : width(hm.c), h = m ? top_(m.r1 + 1) - top_(m.r0) : rh(hm.r);
      return { left: `${lefts()[m ? m.c0 : hm.c]}px`, top: `${top_(m ? m.r0 : hm.r)}px`, width: `${Math.max(w, m ? 0 : 180)}px`, height: `${Math.max(RH, h, (edit() ?? "").split("\n").length * 17 + 5)}px`, "text-align": m ? "center" : undefined } as JSX.CSSProperties;
    };
    const on = { onMouseDown: (e: MouseEvent) => e.stopPropagation(), onFocus: () => { lastEl = "cell"; }, onInput: (e: InputEvent) => typed(e.currentTarget as HTMLTextAreaElement), onKeyDown: edKey, onKeyUp: caretOf, onClick: caretOf, onBlur: blur };
    const ref = (e: HTMLInputElement | HTMLTextAreaElement) => { cellEl = e; setTimeout(() => { if (document.activeElement !== barEl) { lastEl = "cell"; e.focus(); e.setSelectionRange(caret(), caret()); } }); };
    return <Show when={fmtOf(home()!.r, home()!.c) === "flag"} fallback={<textarea class="edit" rows={1} spellcheck={false} style={box2()} value={edit()!} ref={ref} {...on} />}><input class="edit" list="countries" style={box2()} value={edit()!} ref={ref} {...on} /></Show>;
  };
  const rowView = (r: number) => (
    <div class="row" classList={{ rhid: rh(r) === 0, rnext: hidR().has(r - 1) }} style={{ top: `${top_(r)}px`, height: `${rh(r)}px` }}>
      <div class="c idc rowh" classList={{ on: S.ranges().some(g => r >= Math.min(g.r0, g.r1) && r <= Math.max(g.r0, g.r1)) }} style={{ width: `${HW}px`, position: "sticky", left: "0", "z-index": 5, "text-align": "center", "line-height": `${rh(r) - 1}px` }}>{r + 1}<i class="rszr" title="Drag to change the row height; double-click for the standard height" onMouseDown={e => rowResize(e, r)} onDblClick={e => { e.stopPropagation(); saveHeights(r, null); }} /></div>
      <For each={Array.from({ length: ncols() }, (_, c) => c)}>{c => {
        const x = () => cells().get(a1(r, c));
        const err = () => (stopped().has(a1(r, c)) ? "Stopped: this formula took too long to work out. Change it to try again." : ERRORS[x()?.[2] ?? ""]);
        const nt = () => sheet()?.notes?.[a1(r, c)], fh = () => { const b = fbox(); return !!b && r === b.r0 && c >= b.c0 && c <= b.c1; };
        const lk = () => links().get(a1(r, c));
        return <div class="c" classList={{ chid: width(c) === 0, r: !!x()?.[3], sin: inR(r, c), at: cur()[0] === r && cur()[1] === c, err: !!err(), fz: c < frozen()[1], spill: x()?.[1] === "", note: !!nt(), fh: fh(), lnk: !!lk() }} title={err() ?? (lk() ? `${lk()}\nCtrl+click to open` : undefined)} data-note={nt()}
          style={{ width: `${width(c)}px`, ...cellCss(r, c, rh(r)), ...(c < frozen()[1] ? { position: "sticky", left: `${lefts()[c]}px`, "z-index": 3 } : {}), ...spill(r, c) }}>
          <Show when={!mergeAt(r, c)}><Show when={fmtOf(r, c) === "flag" && x()?.[2]} fallback={<V.CellBody text={x()?.[2] ?? ""} input={x()?.[1] ?? ""} fmt={fmtOf(r, c)} look={looks().get(a1(r, c))} spark={sparks().get(a1(r, c))} w={width(c)} h={rh(r)} flip={v => put([[a1(r, c), v]])} />}><FlagText country={x()![2]} /></Show></Show>
          <Show when={fh()}><button class="fltb" data-c={c} classList={{ on: !!sheet()?.filter?.cols.some(f => f.col === c) }} title={sheet()?.filter?.cols.some(f => f.col === c) ? "Filtered: click to change or clear the filter (Alt+Down)" : "Filter and sort this column (Alt+Down)"} onMouseDown={e => { e.preventDefault(); e.stopPropagation(); go(r, c); filterCol(c); }}><Show when={sheet()?.filter?.cols.some(f => f.col === c)} fallback="▾"><Icon n="filter" /></Show></button></Show></div>;
      }}</For>
    </div>
  );
  // Below the cell, or above it when there is more room there; never past the window (it scrolls instead).
  const hintPos = () => {
    void edit(); void caret(); const b = el()?.getBoundingClientRect(); if (!b) return {};
    const below = innerHeight - b.bottom - 8, above = b.top - 8, up = below < 240 && above > below, left = `${Math.max(0, Math.min(b.left, innerWidth - 420))}px`;
    return up ? { left, bottom: `${innerHeight - b.top + 2}px`, "max-height": `${above}px` } : { left, top: `${b.bottom + 2}px`, "max-height": `${below}px` };
  };
  return (
    <section class="ganttview">
      <Show when={fmtChart() !== null && charts().find(c => c.id === fmtChart())}>{ch => (
        <ChartPane chart={ch()} data={chartData()?.[charts().findIndex(c => c.id === fmtChart())]} close={() => setFmtChart(null)} part={charts()[chartSel()]?.id === fmtChart() ? chartPart() : ""}
          set={nc => putCharts(charts().map(c => (c.id === nc.id ? nc : c)))} />)}</Show>
      <CountryList />
      <datalist id="sheetnames"><For each={names()}>{n => <option value={n.name} />}</For></datalist>
      <Show when={P().sheets.length} fallback={<Starters add={addSheet} />}>
        <Show when={isCS()}><div class="chsheet" tabindex="0" ref={el => csRo.observe(el)} onKeyDown={e => { if (["Delete", "Backspace", "Escape"].includes(e.key)) key(e); }} onMouseDown={e => { if (e.target === e.currentTarget) { setChartPart(""); setChartSel(0); } }}>
          <ChartLayer k={k()} charts={charts().slice(0, 1)} data={chartData()} put={putCharts} focus={() => (document.querySelector(".chsheet") as HTMLElement | null)?.focus()} fill={csSize()} moved={setK}
            g={{ x: () => 0, y: () => 0, cell: () => [0, 0], a1, parse: parseA1, zoom: () => 1 }} /></div></Show>
        <div class="fbar" classList={{ csoff: isCS(), tall: tall() }}><span class="nbox"><input class="fname" list="sheetnames" title="Name Box: type a cell, a range (B12, A1:D20, Sheet2!A1) or a defined name and press Enter to go there; a new name names the selection" value={home() ? `${home()!.k !== k() ? `${P().sheets[home()!.k]?.name}!` : ""}${a1(home()!.r, home()!.c)}` : sizing() && (bounds().r1 > bounds().r0 || bounds().c1 > bounds().c0) ? sizeText() : selA1()}
          onFocus={e => e.currentTarget.select()} onKeyDown={e => { e.stopPropagation(); if (e.key === "Enter") { e.preventDefault(); if (goTo(e.currentTarget.value)) box?.focus(); } if (e.key === "Escape") { e.currentTarget.value = selA1(); box?.focus(); } }} />
          <button class="nbdd" title="Defined names and tables" onMouseDown={e => e.preventDefault()} onClick={nameList}>▾</button></span>
          <span class="fbtn"><button class="fok x" title="Cancel (Esc)" disabled={edit() === null} onMouseDown={e => e.preventDefault()} onClick={cancel}>✕</button><button class="fok" title="Enter" disabled={edit() === null} onMouseDown={e => e.preventDefault()} onClick={() => { commit(null); box?.focus(); }}>✓</button>
            <button class="fx" title="Insert Function" onMouseDown={e => e.preventDefault()} onClick={insertFn}>ƒx</button></span>
          <div class="fbwrap" classList={{ hl: hlParts().length > 0 }}><Show when={hlParts().length}><div class="fbhl" ref={hlEl} aria-hidden="true"><For each={hlParts()}>{([t, col]) => <span style={col ? { color: col } : undefined}>{t}</span>}</For>{"\u200b"}</div></Show>
          <textarea class="fbin" rows={1} spellcheck={false} ref={barEl} value={edit() ?? curCell()?.[1] ?? ""} placeholder={curCell() && curCell()![1] === "" ? "(the result of a formula above or to the left)" : ""}
            style={{ height: `${Math.max(tall() ? 3 : 1, Math.min(6, (edit() ?? curCell()?.[1] ?? "").split("\n").length)) * 17 + 10}px` }} onScroll={e => { if (hlEl) { hlEl.scrollTop = e.currentTarget.scrollTop; hlEl.scrollLeft = e.currentTarget.scrollLeft; } }}
            onFocus={() => { lastEl = "bar"; if (edit() === null) startEdit(input(k(), ...cur())); }} onInput={e => typed(e.currentTarget)} onKeyDown={edKey} onKeyUp={caretOf} onClick={caretOf} onBlur={blur} /></div>
          <button class="fbexp" title={tall() ? "Collapse the formula bar" : "Expand the formula bar to three lines"} onMouseDown={e => e.preventDefault()} onClick={() => setTall(!tall())}>{tall() ? "⌃" : "⌄"}</button></div>
        <Show when={sheetMode() === "layout"}><div class="slayoutwrap" title="The pages as they will print. Double-click to go back to the cells." onDblClick={() => setSheetMode("normal")}><SheetPagesView zoom={0.85 * sheetZoom()} /></div></Show>
        <V.OutlineBand box={() => box} sheet={sheet} top={top_} left={c => lefts()[c] ?? 0} zoom={sheetZoom} head={RH} hw={HW} hidden={(cl, x) => (cl ? hidC() : hidR()).has(x)}
          run={(cols, a, from, level) => act({ SheetOutline: { k: k(), cols, from, to: from, act: a, level: level ?? 0 } })} />
        <div class="gscroll sheetgrid" classList={{ breaks: sheetMode() === "breaks", hidden: sheetMode() === "layout" || isCS() }} ref={el => { box = el; ro.observe(el); el.addEventListener("wheel", e => { if (!e.ctrlKey) return; e.preventDefault(); zoomSheet(e.deltaY < 0 ? 1 : -1); }, { passive: false }); }} tabindex="0" onFocus={() => F.setTarget(fmtTarget)} onKeyDown={key} onMouseDown={down} onCopy={e => onCopy(e)} onCut={e => onCopy(e, true)} onPaste={onPaste} onScroll={() => { const z = sheetZoom(); setTop(box.scrollTop); if ((box.scrollTop + box.clientHeight) / z > top_(nrows()) - 300) setReach([nrows(), reach()[1]]); if ((box.scrollLeft + box.clientWidth) / z > (lefts()[ncols() - 1] ?? 0) - 200) setReach([reach()[0], ncols()]); }}
          onContextMenu={e => { e.preventDefault(); if (edit() === null) cellMenu(e); }} onMouseOver={noteHover} onMouseMove={e => { if (!e.buttons) box.style.cursor = edit() === null && onEdge(e) ? "move" : ""; }} onMouseLeave={() => setHover(null)} onDblClick={() => { if (edit() === null) startEdit(input(k(), ...cur())); }}>
          <div class="gsheet" style={{ width: `${lefts()[ncols() - 1] + width(ncols() - 1) + 40}px`, height: `${top_(nrows()) + RH}px`, zoom: sheetZoom() }}>
            <div class="ghead" style={{ height: `${RH}px` }}>
              <div class="hc idc corner" title="Select all (Ctrl+A)" style={{ width: `${HW}px`, position: "sticky", left: "0", "z-index": 2 }} onMouseDown={e => { e.preventDefault(); e.stopPropagation(); if (edit() === null) S.all(); box?.focus(); }} />
              <For each={Array.from({ length: ncols() }, (_, c) => c)}>{c => <div class="hc colh" onMouseDown={e => colDown(e, c)} classList={{ chid: width(c) === 0, cnext: hidC().has(c - 1), on: S.ranges().some(g => c >= Math.min(g.c0, g.c1) && c <= Math.max(g.c0, g.c1)) }} style={{ width: `${width(c)}px`, "justify-content": "center", "align-items": "center", position: "relative" }}>{colName(c)}<i class="rsz" title="Drag to resize; double-click to fit" onMouseDown={e => resize(e, c)} onDblClick={e => { e.stopPropagation(); autofit(c); }} /></div>}</For>
            </div>
            <Show when={frozen()[0] > 0}><div class="sfrozen" style={{ top: `${RH}px`, height: `${top_(frozen()[0])}px`, "margin-bottom": `${-top_(frozen()[0])}px` }}><For each={Array.from({ length: frozen()[0] }, (_, r) => r)}>{r => rowView(r)}</For>
              <For each={merges().filter(m => m.r0 < frozen()[0])}>{m => MergeView(m)}</For>
              <Show when={edit() !== null && home()?.k === k() && home()!.r < frozen()[0]}>{EditBox()}</Show></div></Show>
            <div class="gbody">
              <Show when={sheetMode() === "breaks"}><For each={sheetPages()}>{pg => <div class="pbg" style={{ left: `${lefts()[pg.c0]}px`, top: `${top_(pg.r0)}px`, width: `${lefts()[pg.c1] + width(pg.c1) - lefts()[pg.c0]}px`, height: `${top_(pg.r1 + 1) - top_(pg.r0)}px` }} />}</For></Show>
              <For each={vis().filter(r => r >= frozen()[0])}>{r => rowView(r)}</For>
              <For each={merges().filter(m => m.r0 >= frozen()[0] && m.r1 >= (vis()[0] ?? 0) && m.r0 <= (vis()[vis().length - 1] ?? 0))}>{m => MergeView(m)}</For>
              <Show when={abox()}>{b => <>
                <div class="parea" style={{ left: `${colX(b().c0)}px`, top: `${top_(b().r0)}px`, width: `${colX(b().c1 + 1) - colX(b().c0)}px`, height: `${top_(b().r1 + 1) - top_(b().r0)}px` }} />
                <For each={rowCuts()}>{r => <div class="pcut h" classList={{ man: (page().breaks ?? []).includes(r) }} title="Drag to move this page break; drag it out of the print area to remove it" style={{ left: `${colX(b().c0)}px`, top: `${top_(r) - 4}px`, width: `${colX(b().c1 + 1) - colX(b().c0)}px` }} onMouseDown={e => pageDrag(e, "row", r)} />}</For>
                <For each={colCuts()}>{c => <div class="pcut v" classList={{ man: (page().col_breaks ?? []).includes(c) }} title="Drag to move this page break; drag it out of the print area to remove it" style={{ left: `${colX(c) - 4}px`, top: `${top_(b().r0)}px`, height: `${top_(b().r1 + 1) - top_(b().r0)}px` }} onMouseDown={e => pageDrag(e, "col", c)} />}</For>
                <div class="pedge h" title="Drag to change the print area" style={{ left: `${colX(b().c0)}px`, top: `${top_(b().r0) - 4}px`, width: `${colX(b().c1 + 1) - colX(b().c0)}px` }} onMouseDown={e => pageDrag(e, "top", b().r0)} />
                <div class="pedge h" title="Drag to change the print area" style={{ left: `${colX(b().c0)}px`, top: `${top_(b().r1 + 1) - 4}px`, width: `${colX(b().c1 + 1) - colX(b().c0)}px` }} onMouseDown={e => pageDrag(e, "bottom", b().r1 + 1)} />
                <div class="pedge v" title="Drag to change the print area" style={{ left: `${colX(b().c0) - 4}px`, top: `${top_(b().r0)}px`, height: `${top_(b().r1 + 1) - top_(b().r0)}px` }} onMouseDown={e => pageDrag(e, "left", b().c0)} />
                <div class="pedge v" title="Drag to change the print area" style={{ left: `${colX(b().c1 + 1) - 4}px`, top: `${top_(b().r0)}px`, height: `${top_(b().r1 + 1) - top_(b().r0)}px` }} onMouseDown={e => pageDrag(e, "right", b().c1 + 1)} />
                <Show when={pdrag()}>{d => { const v = ["left", "right", "col"].includes(d().kind); return <div class={`pghost ${v ? "v" : "h"}`} style={v ? { left: `${colX(d().to) - 1}px`, top: `${top_(b().r0)}px`, height: `${top_(b().r1 + 1) - top_(b().r0)}px` } : { left: `${colX(b().c0)}px`, top: `${top_(d().to) - 1}px`, width: `${colX(b().c1 + 1) - colX(b().c0)}px` }} />; }}</Show>
              </>}</Show>
              <Show when={sheetMode() === "breaks"}><For each={sheetPages()}>{pg => <div class="pbreak" style={{ left: `${lefts()[pg.c0]}px`, top: `${top_(pg.r0)}px`, width: `${lefts()[pg.c1] + width(pg.c1) - lefts()[pg.c0]}px`, height: `${top_(pg.r1 + 1) - top_(pg.r0)}px` }}><span>Page {pg.n}</span></div>}</For></Show>
              <Show when={!isCS()}><Index each={S.ranges()}>{g => { const b = () => ({ r0: Math.min(g().r0, g().r1), c0: Math.min(g().c0, g().c1), r1: Math.min(nrows() - 1, Math.max(g().r0, g().r1)), c1: Math.min(ncols() - 1, Math.max(g().c0, g().c1)) });
                return <div class="selbox" classList={{ one: b().r0 === b().r1 && b().c0 === b().c1 }} style={{ left: `${lefts()[b().c0]}px`, top: `${top_(b().r0)}px`, width: `${lefts()[b().c1] + width(b().c1) - lefts()[b().c0]}px`, height: `${top_(b().r1 + 1) - top_(b().r0)}px` }} />; }}</Index></Show>
              <Show when={ants()?.k === k() && ants()}>{a => <div class="ants" classList={{ cut: a().cut }} style={{ left: `${lefts()[a().c0]}px`, top: `${top_(a().r0)}px`, width: `${lefts()[Math.min(a().c1, ncols() - 1)] + width(Math.min(a().c1, ncols() - 1)) - lefts()[a().c0]}px`, height: `${top_(Math.min(a().r1, nrows() - 1) + 1) - top_(a().r0)}px` }} />}</Show>
              <For each={data()?.live ?? []}>{g => { const b = () => cfBounds(g); return <Show when={b() && b()!.r0 < nrows() && b()!.c0 < ncols()}><div class="livebox" style={{ left: `${lefts()[b()!.c0]}px`, top: `${top_(b()!.r0)}px`, width: `${lefts()[Math.min(b()!.c1, ncols() - 1)] + width(Math.min(b()!.c1, ncols() - 1)) - lefts()[b()!.c0]}px`, height: `${top_(Math.min(b()!.r1, nrows() - 1) + 1) - top_(b()!.r0)}px` }} /></Show>; }}</For>
              <Show when={moving()}>{m => <div class="movebox" classList={{ copy: m().copy }} style={{ left: `${lefts()[Math.min(m().c0, ncols() - 1)]}px`, top: `${top_(m().r0)}px`, width: `${lefts()[Math.min(m().c1, ncols() - 1)] + width(Math.min(m().c1, ncols() - 1)) - lefts()[Math.min(m().c0, ncols() - 1)]}px`, height: `${top_(Math.min(m().r1, nrows() - 1) + 1) - top_(m().r0)}px` }} />}</Show>
              <For each={boxes()}>{b => <div class="refbox" classList={{ pt: point()?.start === b.start }} style={{ left: `${lefts()[b.c0]}px`, top: `${top_(b.r0)}px`, width: `${lefts()[b.c1] + width(b.c1) - lefts()[b.c0]}px`, height: `${top_(Math.min(b.r1, nrows() - 1) + 1) - top_(b.r0)}px`, "border-color": b.color, background: `color-mix(in srgb, ${b.color} 9%, transparent)` }} />}</For>
              <V.Arrows box={(r, c) => [lefts()[c] ?? 0, top_(r), width(c), rh(r)]} />
              <ChartLayer k={k()} charts={isCS() ? [] : charts()} data={chartData()} put={putCharts} moved={setK} focus={() => box.focus()} g={{ x: c => lefts()[c] ?? 0, y: r => top_(r), cell: at, a1, parse: parseA1, zoom: sheetZoom }} />
              <For each={imgs()}>{(im, i) => { const rc = () => parseA1(im.cell), box2 = () => picBox(im); return (
                <div class="simg" data-i={i()} classList={{ on: picSel() === i(), fit: !!im.fit }} style={{ left: `${box2()[0]}px`, top: `${box2()[1]}px`, width: `${box2()[2]}px`, height: `${box2()[3]}px` }}
                  title={im.fit ? "Placed in the cell: it follows the cell's size. Drag to move it to another cell." : "Drag to move; drag the corner to resize; Delete removes it"} onMouseDown={e => picDrag(e, i(), false)}>
                  <img src={picData(im.pic)} alt="" draggable={false} />
                  <Show when={picSel() === i()}><Show when={!im.fit}><i class="corner" onMouseDown={e => picDrag(e, i(), true)} /></Show>
                    <button class="x" title="Remove the picture from the sheet" onMouseDown={e => e.stopPropagation()} onClick={() => { putImgs(imgs().filter((_, j) => j !== i())); setPicSel(-1); }}>×</button>
                    <button class="pinc" title={im.fit ? "Place over cells (free size)" : "Place in cell: fit the picture inside its cell or merged cells"} onMouseDown={e => e.stopPropagation()}
                      onClick={() => putImgs(imgs().map((x, j) => (j === i() ? { ...x, fit: !x.fit } : x)))}><Icon n={im.fit ? "image" : "pincell"} /></button></Show>
                </div>); void rc; }}</For>
              <Show when={back()}>{t => { const [a, b, c, d] = range(); return <div class="fillprev" style={{ left: `${lefts()[Math.min(t()[1], b)]}px`, top: `${top_(Math.min(t()[0], a))}px`, width: `${lefts()[d] + width(d) - lefts()[Math.min(t()[1], b)]}px`, height: `${top_(c + 1) - top_(Math.min(t()[0], a))}px` }} />; }}</Show>
              <Show when={fillTo()}>{t => { const [a, b] = cur(); return <div class="fillprev" style={{ left: `${lefts()[Math.min(b, range()[1])]}px`, top: `${top_(Math.min(a, range()[0]))}px`, width: `${lefts()[t()[1]] + width(t()[1]) - lefts()[Math.min(b, range()[1])]}px`, height: `${top_(t()[0] + 1) - top_(Math.min(a, range()[0]))}px` }} />; }}</Show>
              <Show when={edit() === null}><i class="fill" title="Drag to fill (series; formulas follow); hold Ctrl to copy. Double-click fills down as far as the data beside it" style={{ left: `${lefts()[range()[3]] + width(range()[3]) - 4}px`, top: `${top_(range()[2] + 1) - 4}px` }} onMouseDown={fillDrag} onDblClick={e => { e.stopPropagation(); fillAuto(); }} /></Show>
              <For each={circles() ? data()?.invalid ?? [] : []}>{id => { const [r, c] = parseA1(id); return <div class="vcircle" title="This value breaks the cell's data validation" style={{ left: `${lefts()[c] - 3}px`, top: `${top_(r) - 2}px`, width: `${width(c) + 6}px`, height: `${rh(r) + 4}px` }} />; }}</For>
              <Show when={vmsg()}>{t => <div class="vmsg" style={{ left: `${lefts()[cur()[1]] + 12}px`, top: `${top_(cur()[0] + 1) + 3}px` }}>{t()}</div>}</Show>
              <Show when={edit() === null && validAt(...cur()) >= 0 && !sheet()?.valid?.[validAt(...cur())]?.kind}><button class="lstb" title="Pick from the list (Alt+Down)" style={{ left: `${lefts()[cur()[1]] + width(cur()[1]) + 1}px`, top: `${top_(cur()[0])}px`, height: `${rh(cur()[0])}px` }} onMouseDown={e => { e.preventDefault(); e.stopPropagation(); }} onClick={e => listMenu(e)}>▾</button></Show>
              <Show when={edit() !== null && home()?.k === k() && home()!.r >= frozen()[0]}>{EditBox()}</Show>
            </div>
          </div>
        </div>
      </Show>
      <PickBar sel={() => { if (isCS()) return null; const b = bounds(), r = b.r0 === b.r1 && b.c0 === b.c1 ? a1(b.r0, b.c0) : `${a1(b.r0, b.c0)}:${a1(b.r1, b.c1)}`; return { k: k(), name: sheet()?.name ?? "", range: r }; }} />
      <Show when={hover()}>{n => <div class="snote" style={{ left: `${Math.min(n().x, innerWidth - 260)}px`, top: `${n().y}px` }}>{n().t}</div>}</Show>
      <Show when={edit() !== null && (sugs().length || sig())}>
        <div class="fhint" style={hintPos()} onMouseDown={e => e.preventDefault()}>
          <Show when={sugs().length} fallback={<Show when={sig()}>{s => <div class="fsig"><code>{s().name}(<For each={s().args}>{(a, i) => <>{i() ? ", " : ""}<span classList={{ on: i() === s().at }}>{a}</span></>}</For>)</code><p>{s().about}</p></div>}</Show>}>
            <For each={sugs()}>{(s, i) => <button classList={{ on: i() === sug() }} onClick={() => accept(s)}><b>{s.label}</b><span>{s.about}</span></button>}</For>
            <p class="muted">Tab to insert · ↑↓ to choose</p>
          </Show>
        </div>
      </Show>
      <div class="sheettabs">
        <div class="stabs" ref={tabsRef}><For each={P().sheets}>{(s2, i) => <Show when={!s2.hidden}>
          <Show when={renaming() === i()} fallback={
            <button classList={{ on: i() === k(), drop: dragTab() >= 0 && dragTab() !== i() }} style={s2.color ? { "--tabc": s2.color } : undefined} draggable={true}
              onDragStart={e => { setDragTab(i()); e.dataTransfer?.setData("text/plain", String(i())); }} onDragEnd={() => setDragTab(-1)} onDragOver={e => e.preventDefault()}
              onDrop={e => { e.preventDefault(); const f = dragTab(); setDragTab(-1); if (f >= 0 && f !== i()) act({ SheetMove: { from: f, to: i() } }).then(() => setK(i())); }}
              onMouseDown={e => { if (pointing()) e.preventDefault(); }} onClick={() => setK(i())} onContextMenu={e => { e.preventDefault(); setK(i()); tabMenu(e, i()); }} onDblClick={() => setRenaming(i())}
              title="Double-click to rename; right-click for more; drag to move">{s2.chartsheet && <Icon n="chart" />}{s2.name}</button>}>
            <input class="tabname" value={s2.name} ref={el2 => setTimeout(() => { el2.focus(); el2.select(); })} onKeyDown={e => { e.stopPropagation(); if (e.key === "Enter") rename(i(), e.currentTarget.value); if (e.key === "Escape") setRenaming(-1); }} onBlur={e => rename(i(), e.currentTarget.value)} />
          </Show></Show>}</For></div>
        <Show when={tabsOver()}><span class="snav"><button title="Scroll the sheet tabs left" onClick={() => tabsEl?.scrollBy({ left: -200, behavior: "smooth" })}>‹</button><button title="Scroll the sheet tabs right" onClick={() => tabsEl?.scrollBy({ left: 200, behavior: "smooth" })}>›</button>
          <button class="sall" title="All sheets" onClick={e => openMenu(e, P().sheets.map((x, j) => ({ label: x.hidden ? `${x.name} (hidden)` : x.name, on: j === k(), off: x.hidden, run: () => setK(j) })))}>≡</button></span></Show>
        <button class="sadd" onClick={addSheet} title="New sheet">＋</button>
        <span class="grow" />
        <span class="smodes">
          <button classList={{ on: sheetMode() === "normal" }} title="Normal: the cells" onClick={() => setSheetMode("normal")}><Icon n="vnormal" /></button>
          <button classList={{ on: sheetMode() === "layout" }} title="Page Layout: the pages as they will print, with header and footer" onClick={() => setSheetMode("layout")}><Icon n="vlayout" /></button>
          <button classList={{ on: sheetMode() === "breaks" }} title="Page Breaks: where each printed page starts and ends" onClick={() => setSheetMode("breaks")}><Icon n="vbreaks" /></button>
        </span>
      </div>
    </section>
  );
};
/** No sheets yet: starter sheets built from the plan (live formulas, made by the engine), a blank sheet or a workbook. */
const STARTERS: [string, string, string, string][] = [
  ["weekly", "Weekly report", "Key figures at the status date, what finished this week, what starts next week and what is late.", "report"],
  ["procurement", "Procurement tracker", "Orders with their vendor, the date each is needed on site (from its task's start) and days late.", "proc"],
  ["cost", "Cost report", "Budget, earned value, CPI and SPI, the estimate at completion, and cost by top-level task.", "money"],
  ["lookahead", "3-week look-ahead", "Unfinished work in the next three weeks, by start, with a mark in each week it runs.", "cal"],
];
const Starters = (p: { add: () => void }) => {
  const start = (kind: string) => act({ SheetStarter: { kind } }).then(ok => { if (ok) setSheetK(P().sheets.length - 1); });
  return (
    <div class="page sstart">
      <h2>Start a sheet</h2>
      <p class="muted">Sheets are spreadsheets inside the plan: reports, trackers, quantities, estimates. They read the plan live by name (Tasks[Finish], ProjectFinish), so nothing is copied by hand.</p>
      <div class="scards">
        <For each={STARTERS}>{([k, t, about, ic]) => <button class="scard" onClick={() => start(k)}><Icon n={ic} /><b>{tx(t)}</b><span>{tx(about)}</span></button>}</For>
        <button class="scard" onClick={() => import("./ribbon").then(m => m.importWorkbook())}><Icon n="import" /><b>Bring in a workbook</b><span>The sheets of a workbook (.xlsx, .xls, .ods) as tabs: values, formulas, formats and pictures.</span></button>
      </div>
      <p><button class="btn" onClick={p.add}>Blank sheet</button></p>
    </div>
  );
};
/** The status bar in Sheets: figures of the selected cells (Average · Count · Sum by default); a click chooses which. */
const STATS: [string, string][] = [["avg", "Average"], ["count", "Count"], ["nums", "Numerical count"], ["min", "Min"], ["max", "Max"], ["sum", "Sum"]];
const [statsShown, setStatsShown] = kept<string[]>("sheet-stats", ["avg", "count", "sum"]);
export const SheetStats = () => {
  const st = () => sheetApi()?.selStats?.() as Record<string, number | null> | null | undefined;
  const f = (x: number) => x.toLocaleString(undefined, { maximumFractionDigits: 4 });
  const parts = () => { const v = st(); return v ? STATS.filter(([key]) => statsShown().includes(key) && v[key] !== null && v[key] !== undefined).map(([key, l]) => `${tx(l)}: ${f(v[key]!)}`) : []; };
  const pick = (e: MouseEvent) => openMenu(e, STATS.map(([key, l]) => ({ label: l, on: statsShown().includes(key), run: () => setStatsShown(statsShown().includes(key) ? statsShown().filter(x => x !== key) : STATS.map(x => x[0]).filter(x => x === key || statsShown().includes(x))) })));
  return <Show when={P().sheets.length}><button class="mode sstats" title="Figures of the selected cells. Click to choose which: Average, Count, Numerical count, Min, Max, Sum" onClick={pick} onContextMenu={pick}>{parts().join("   ") || tx("Select cells to see their sum")}</button></Show>;
};
export { parseA1, toast };
