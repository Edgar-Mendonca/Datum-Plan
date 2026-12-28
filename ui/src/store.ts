// Window state: the open plan, the current view and its table, filter, group and sort, selection.
import { order as fillOrder } from "./cells";
import { createSignal, createEffect, createMemo, createRoot, on, batch, JSX } from "solid-js";
import { invoke, Out, Grid, Query, Filter, FieldList, Options, Moved, dateStyle } from "./api";
import { setLang, setTermsOn, setDatesOn, t } from "./i18n";

export const [out, setOutRaw] = createSignal<Out | null>(null);
export const [tick, setTick] = createSignal(0);
export const setOut = (o: Out | null | undefined) => { if (o) batch(() => { const prev = out(); setOutRaw(o); swapView(prev, o); setTick(t => t + 1); noteMoved(o); }); };
/** What the last change moved (the status-bar note), and the tasks whose Start and Finish cells light up for a moment. */
export const [moved, setMoved] = createSignal<Moved | null>(null);
export const [flash, setFlash] = createSignal<Set<number>>(new Set());
let lastStamp = 0, flashTimer: ReturnType<typeof setTimeout> | undefined;
const noteMoved = (o: Out) => {
  const m = o.moved;
  // A newer change shows its note and lights its cells; an older one (another tab's) shows nothing.
  setMoved(m && m.stamp >= lastStamp ? m : null);
  if (m && m.stamp > lastStamp) {
    lastStamp = m.stamp;
    setFlash(new Set(m.tasks.map(t => t.uid)));
    clearTimeout(flashTimer); flashTimer = setTimeout(() => setFlash(new Set<number>()), 2500);
  }
};
export const P = () => out()!.project;
export const [fields, setFields] = createSignal<FieldList>({ task: [], resource: [], filters: [] });
/** auto, light or dark; auto follows Windows. */
export const [theme, setThemeRaw] = createSignal("auto");
const darkMq = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null;
export const applyTheme = () => { document.documentElement.dataset.theme = theme() === "auto" ? (darkMq?.matches ? "dark" : "light") : theme(); setThemeTick(t => t + 1); };
export const [themeTick, setThemeTick] = createSignal(0);
darkMq?.addEventListener("change", () => theme() === "auto" && applyTheme());
export const setTheme = (t: string) => { setThemeRaw(t); applyTheme(); invoke("set_options", { opts: { ...opts(), theme: t } }).then(o => setOut(o as Out)).catch(() => {}); setOpts({ ...opts(), theme: t }); };
export const [opts, setOpts] = createSignal<Options>({ dateFmt: "%d-%b-%y", autosave: 5, beta: false, currency: { code: "USD", symbol: "$", decimals: 2, after: false }, company: "", logo: "", workspace: "", setupPanel: true, theme: "auto", openLast: false, startView: "gantt", manualDefault: false, weekEnd: 4, monthEnd: 0, paper: "A4", landscape: true });
/** The window's language and its two choices (terms, month names), shown at once. */
export const applyLang = (o: Options) => { setTermsOn(!!o.langTerms); setDatesOn(!!o.langDates); return setLang(o.lang || "en"); };
/** Changes the language choices (Options, View › Language, the first-start question) and remembers them. */
export const setLanguage = (c: Pick<Options, "lang" | "langTerms" | "langDates" | "langAsked">) => {
  const o = { ...opts(), ...c };
  setOpts(o); applyLang(o);
  invoke("set_options", { opts: o }).then(x => setOut(x as Out)).catch(() => {});
};
// Fill series read 03/04/2026 the way the plan writes dates (day first unless the format starts with the month).
createRoot(() => createEffect(() => { fillOrder.dayFirst = !opts().dateFmt.startsWith("%m"); dateStyle.fmt = opts().dateFmt || "%d-%b-%y"; }));

export type View = "setup" | "gantt" | "tracking" | "network" | "calendar" | "taskusage" | "ressheet" | "resusage" | "resgraph" | "team" | "dashboard" | "reports" | "portfolio" | "risks" | "simrisk" | "checks" | "lookahead" | "manpower" | "timeline" | "progress" | "scurve" | "sheets" | "update" | "relations" | "builder" | "contract" | "documents" | "procurement" | "hse" | "delay" | "board" | "milestones" | "workload" | "logic" | "wbs" | "linear" | "ccpm" | "packs" | "timesheet" | "budget" | "issues";
export const [view, setView] = createSignal<View>("gantt");
export const [backstage, setBackstage] = createSignal<string | null>("home");
export const [tab, setTab] = createSignal("task");

// ---------- tables (column sets) ----------
type Cols = [string, number][];
const N: [string, number] = ["name", 260];
export const TABLES: Record<string, Cols> = {
  Entry: [["mode", 34], N, ["dur", 74], ["start", 92], ["finish", 92], ["preds", 90], ["res", 140], ["pct", 64], ["tf", 70]],
  Schedule: [N, ["start", 92], ["finish", 92], ["ls", 92], ["lf", 92], ["ff", 70], ["tf", 70]],
  Tracking: [N, ["astart", 92], ["afinish", 92], ["pct", 64], ["phys", 64], ["adur", 74], ["rem", 74], ["acost", 92], ["awork", 80]],
  Cost: [N, ["fixedcost", 90], ["accrual", 80], ["cost", 100], ["b0cost", 100], ["vcost", 90], ["acost", 92], ["rcost", 92]],
  Work: [N, ["work", 80], ["b0work", 80], ["vwork", 80], ["awork", 80], ["rwork", 80], ["workpct", 64]],
  Variance: [N, ["start", 92], ["finish", 92], ["b0start", 92], ["b0finish", 92], ["vstart", 74], ["vfinish", 74]],
  "Earned Value": [N, ["bcws", 100], ["bcwp", 100], ["acwp", 100], ["sv", 90], ["cv", 90], ["spi", 54], ["cpi", 54], ["bac", 100], ["eac", 100], ["vac", 90]],
  Summary: [N, ["dur", 74], ["start", 92], ["finish", 92], ["pct", 64], ["cost", 100], ["work", 80]],
  Baseline: [N, ["b0dur", 74], ["b0start", 92], ["b0finish", 92], ["b0work", 80], ["b0cost", 100]],
  "Activities": [["code", 80], N, ["acttype", 110], ["dur", 70], ["rem", 70], ["start", 92], ["finish", 92], ["tf", 66], ["pct", 60], ["res", 120]],
};
export const tables = (): Record<string, Cols> => ({ ...TABLES, ...(out()?.project.ui?.tables ?? {}) });

// ---------- the view's query ----------
export const ALL: Filter = { name: "All Tasks", rules: [], summaries: true, highlight: false };
export const [table, setTable] = createSignal("Entry");
/** All columns of the table; a negative width marks a hidden column. `cols()` is what the grid shows. */
export const [allCols, setCols] = createSignal<Cols>(TABLES.Entry);
export const cols = (): Cols => allCols().filter(c => c[1] > 0);
export const [filter, setFilter] = createSignal<Filter>(ALL);
export const [group, setGroup] = createSignal<string[]>([]);
export const [sort, setSort] = createSignal<[string, boolean][]>([]);
export const [collapsed, setCollapsed] = createSignal<number[]>([]);
export const [level, setLevel] = createSignal(0);
/** A pane, or a show/hide tick, as the user last left it (kept on this computer across restarts). The details pane starts shown (it takes at most a third of
 *  the height); the timeline starts closed on a short window (a laptop at 125 %), so the task rows have room. */
export const pane = (key: string, first: boolean) => {
  let v = first;
  try { const s = localStorage.getItem(key); if (s !== null) v = s === "1"; } catch { /* no storage */ }
  const [get, put] = createSignal(v);
  return [get, (x: boolean) => { put(x); try { localStorage.setItem(key, x ? "1" : "0"); } catch { /* no storage */ } }] as const;
};
/** Home › Critical Path: critical tasks stand out in the task sheet (a red edge and name) and the Gantt (red bars), with every task still shown. */
export const [critHi, setCritHi] = pane("crit-highlight", false);
/** A layout choice kept on this computer, the same for every plan (a width, a tab, a box size). */
export const kept = <T,>(key: string, first: T) => {
  let v = first;
  try { const s = localStorage.getItem(key); if (s !== null) v = JSON.parse(s) as T; } catch { /* no storage */ }
  const [get, put] = createSignal<T>(v);
  return [get, (x: T) => { put(() => x); try { localStorage.setItem(key, JSON.stringify(x)); } catch { /* no storage */ } }] as const;
};
export const [showBase, setShowBase] = pane("show-base", false);
export const [projSum, setProjSum] = pane("show-projsum", false);
export const [hideSum, setHideSum] = pane("hide-summaries", false);
export const [baseline, setBaseline] = createSignal(0);
/** More baselines drawn under the Gantt bars, each in its own colour (kept on this computer). */
export const [moreBls, setMoreBls] = kept<number[]>("gantt-more-baselines", []);
/** A baseline's colour on the Gantt (the main one keeps the theme's grey). */
export const BL_COLOURS = ["#AEB7C4", "#2F80ED", "#9B51E0", "#F2994A", "#27AE60", "#EB5757", "#56CCF2", "#BB6BD9", "#6FCF97", "#F2C94C", "#828282"];
/** Ghost bars: another version's bars (uid → start, finish in days) drawn behind the Gantt's, and its name. */
export const [ghost, setGhost] = createSignal<{ name: string; bars: Map<number, [number, number]>; marks?: Map<number, number> } | null>(null);
/** The change record shown under the Gantt (Report › Compare Projects): what it compares with (against, n), its name, the plan's revision when it was made, and the record. */
export const [rec, setRec] = createSignal<{ against: string; n: number; name: string; rev: number; tab: number; r: import("./api").Rec } | null>(null);
/** A master's combined view: its subplans shown under its tasks, and which are expanded (files). */
export const [showSubs, setShowSubs] = pane("show-subplans", true);
export const [openSubs, setOpenSubs] = createSignal<string[]>([]);
export const toggleSub = (file: string) => setOpenSubs(o => (o.includes(file) ? o.filter(f => f !== file) : [...o, file]));
export const [grid, setGrid] = createSignal<Grid>({ cols: [], rows: [], shown: 0, total: 0 });

export const query = (): Query => ({
  cols: cols().map(c => c[0]), filter: filter(), group: group(), sort: sort(), flat: false, collapsed: collapsed(), level: level(),
  hide_summaries: hideSum(), project_summary: projSum(), baseline: baseline(), bls: showBase() ? moreBls() : [],
});

/** Switches table; the plan's own columns (saved with the file) back the Entry table. */
export const useTable = (name: string) => batch(() => { setTable(name); setCols(name === "Entry" && out()?.project.columns.length ? out()!.project.columns : tables()[name] ?? TABLES.Entry); });

let pending = 0;
export const refresh = async () => {
  if (!out()) return;
  const n = ++pending;
  try { const g = await invoke<Grid>("query", { q: query(), subs: { show: showSubs(), open: openSubs() } }); if (n === pending) setGrid(g); } catch (e) { toast(String(e)); }
};
createRoot(() => {
  const colKeys = createMemo(() => cols().map(c => c[0]).join("|"));
  createEffect(on([tick, colKeys, filter, group, sort, collapsed, level, projSum, hideSum, baseline, showSubs, openSubs], () => { refresh(); }));
});

/** Saves the Entry table's columns into the plan; other tables go to plan settings. */
export const saveCols = (shown: Cols) => {
  // Hidden columns keep their places; the shown ones fill the other slots in their new order.
  const rest = [...shown], c: Cols = [];
  for (const x of allCols()) c.push(x[1] > 0 ? rest.shift()! : x);
  c.push(...rest);
  saveAll(c.filter(Boolean));
};
export const saveAll = (c: Cols) => {
  setCols(c);
  if (table() === "Entry") act({ Columns: { cols: c } });
  else act({ Ui: { key: "tables", value: { ...(out()?.project.ui?.tables ?? {}), [table()]: c } } });
};

// ---------- selection ----------
export const [sel, setSel] = createSignal<number[]>([]);
export const [cur, setCur] = createSignal<{ row: number; col: number }>({ row: 0, col: 0 });
export const selRows = () => { const s = new Set(sel()); return grid().rows.filter(r => s.has(r.uid) && r.uid > 0); };
export const curRow = () => grid().rows[cur().row];
export const curUid = () => curRow()?.uid ?? 0;

// ---------- layout ----------
export const [details, setDetails] = pane("pane-details", true);
export const [detailsTab, setDetailsTab] = kept("details-tab", "general");
export const [timeline, setTimeline] = pane("pane-timeline", typeof innerHeight !== "number" || innerHeight >= 700);
export const [zoom, setZoom] = createSignal(24);
/** Project Setup is a page (sidebar › Setup). */
export const setupOpen = () => view() === "setup";
export const setSetupOpen = (v: boolean) => setView(v ? "setup" : ((opts().startView || "gantt") as View));
export const [gridW, setGridW] = kept("grid-width", 620);

// ---------- editing ----------
/** How many tasks with progress an edit sets to 0 %, which clears their actual dates too. */
const zeroed = (op: any): number => {
  const c: [number, string, string][] = op?.Set ? [[op.Set.uid, op.Set.field, op.Set.value]] : op?.Cells?.cells ?? [];
  const done = new Set(grid().rows.filter(r => r.kind === "task" && r.bar.pct > 0).map(r => r.uid));
  return c.filter(([u, f, v]) => f === "pct" && parseFloat(String(v)) === 0 && done.has(u)).length;
};
export const act = async (op: object, quiet = false): Promise<boolean> => {
  const z = quiet ? 0 : zeroed(op);
  if (z && !(await (await import("./ui")).askYes("Clear Progress", z === 1 ? "Setting 0 % clears the task's actual start and finish too, not only its % complete. Ctrl+Z takes it back." : `Setting 0 % clears the actual start and finish of ${z} tasks too, not only their % complete. Ctrl+Z takes it back.`, "Clear Progress"))) return false;
  try { setOut(await invoke<Out>("apply", { op })); return true; }
  catch (e) {
    // A protected date: a direct edit of one task (or the Contract Register) may change it once confirmed.
    const m = String(e).match(PROTECTED);
    if (!quiet && m && direct(op) && (await (await import("./ui")).askYes("Protected date", t("“{0}” has a protected date ({1}). Change it anyway? Ctrl+Z takes it back.", m[1], m[2]), "Change it"))) {
      try { setOut(await invoke<Out>("apply", { op: { Confirm: op } })); return true; } catch (e2) { toast(String(e2)); return false; }
    }
    if (!quiet) toast(String(e)); return false;
  }
};
/** The engine's refusal of a change to a protected date (protect.rs). */
export const PROTECTED = /“(.*)” has a protected date \(([^)]*)\)/;
/** A direct edit: one field of one task, a task deleted, or the Contract Register. */
const direct = (op: object) => { const o = op as Record<string, { cells?: unknown[]; uids?: unknown[] }>; return !!(o.Set || o.Contract || (o.Cells && o.Cells.cells!.length === 1) || (o.Delete && o.Delete.uids!.length === 1)); };
/** One change to the plan shown and the other open plans of its project (master and subplans),
 * each its own Undo step; returns the names of the plans changed (none when it failed). */
export const actGroup = async (op: object): Promise<string[]> => {
  try { const [o, names] = await invoke<[Out, string[]]>("apply_group", { op }); setOut(o); return names; }
  catch (e) { toast(String(e)); return []; }
};
export const set = (uid: number, field: string, value: string) => act({ Set: { uid, field, value } });
export const call = async <T = any>(cmd: string, args?: object): Promise<T | undefined> => {
  try { return await invoke<T>(cmd, args); } catch (e) {
    // The plan's file changed on disk since it was read or saved: ask (Compare / Reload / Keep mine), then save again.
    if (/changed on disk since you opened it/.test(String(e)) && /^save/.test(cmd)) {
      // A save that met a change on disk while writing kept both: say where this copy went.
      const rest = String(e).replace(/^.*?changed on disk since you opened it\.\s*/, "");
      if (rest) toast(rest);
      import("./shared").then(m => m.onDisk(cmd === "save")); return undefined;
    }
    toast(String(e)); return undefined;
  }
};
export const loadOut = async (cmd: string, args?: object) => { const o = await call<Out | null>(cmd, args); if (o) { setOut(o); setBackstage(null); useTable(table()); setView((opts().startView || "gantt") as View); if (cmd === "open") { import("./layouts").then(m => m.openDefault()); import("./plans").then(m => m.afterOpen()); } } return o; };

export const hideCol = (key: string) => saveAll(allCols().map(c => (c[0] === key && c[1] > 0 ? [c[0], -c[1]] : c)));
export const unhideCol = (key: string) => saveAll(allCols().map(c => (c[0] === key ? [c[0], Math.abs(c[1]) || 90] : c)));
export const hiddenCols = () => allCols().filter(c => c[1] <= 0).map(c => c[0]);
/** Removes a column from the table; `field` also deletes a custom field's definition and values. */
export const deleteCol = (key: string, field = false) => {
  const c = allCols().filter(x => x[0] !== key);
  if (!field || !key.startsWith("c:")) return saveAll(c);
  setCols(c);
  const k = key.slice(2), ops: unknown[] = [{ DeleteField: { key: k } }];
  ops.push(table() === "Entry" ? { Columns: { cols: c } } : { Ui: { key: "tables", value: { ...(out()?.project.ui?.tables ?? {}), [table()]: c } } });
  return act({ Batch: ops });
};

// ---------- messages, menus, dialogs ----------
export const [msg, setMsg] = createSignal<{ text: string; ok: boolean } | null>(null);
let timer = 0;
export const toast = (text: string, ok = false) => { setMsg({ text, ok }); clearTimeout(timer); timer = window.setTimeout(() => setMsg(null), ok ? 3000 : 7000); };
export type Item = { label: string; run?: () => void; keys?: string; off?: boolean; on?: boolean; sub?: Item[]; icon?: string; swatch?: string } | "-";
export const [menu, setMenu] = createSignal<{ x: number; y: number; items: Item[] } | null>(null);
export const openMenu = (e: MouseEvent | { x: number; y: number }, items: Item[]) => {
  if ("preventDefault" in e) e.preventDefault();
  const r = (e as MouseEvent).currentTarget instanceof HTMLElement && (e as MouseEvent).type === "click" ? ((e as MouseEvent).currentTarget as HTMLElement).getBoundingClientRect() : null;
  setMenu({ x: r ? r.left : (e as MouseEvent).clientX ?? (e as any).x, y: r ? r.bottom + 2 : (e as MouseEvent).clientY ?? (e as any).y, items });
};
export const [dialogs, setDialogs] = createSignal<(() => JSX.Element)[]>([]);
export const openDialog = (d: () => JSX.Element) => setDialogs(v => [...v, d]);
export const closeDialog = () => setDialogs(v => v.slice(0, -1));

// ---------- each plan's view, as it was left ----------
/** What a plan was showing (table, filter, group, sort, outline, zoom, baseline, sheet, dashboard) is kept for
 *  that plan: on this computer by its file, so it opens the way it was closed, and in memory for a new plan.
 *  Switching tabs swaps it, so one plan's outline or filter never shows on another. Not in the plan file: it is
 *  a view, not plan data, and changing it neither marks the plan changed nor fills Undo. */
const views: Record<string, [() => unknown, (v: any) => void, unknown]> = {};
const [vver, setVver] = createSignal(0);
const vmem = new Map<string, Record<string, unknown>>();
let vkey = "";
const keyOf = (o: Out) => (o.path ? `view:${o.path}` : `new:${o.tab}`);
const vread = (k: string): Record<string, unknown> | null => {
  if (vmem.has(k)) return vmem.get(k)!;
  try { const s = k.startsWith("view:") ? localStorage.getItem(k) : null; return s ? JSON.parse(s) : null; } catch { return null; }
};
const vsnap = () => Object.fromEntries(Object.entries(views).map(([n, [g]]) => [n, g()]));
/** Registers a signal as part of a plan's view; its first value is the default for a plan seen the first time. */
export const keepView = <T,>(name: string, get: () => T, set: (v: T) => void) => {
  views[name] = [get, set, get()];
  const st = vkey ? vread(vkey) : null;
  if (st && name in st) set(st[name] as T);
  setVver(v => v + 1);
};
const swapView = (prev: Out | null, o: Out) => {
  const k = keyOf(o);
  if (k === vkey) return;
  if (vkey) vmem.set(vkey, vsnap());
  // Saving a plan (first time, or Save As) gives it a file: its view goes with it.
  const carry = prev && prev.tab === o.tab && prev.tabs.length === o.tabs.length && !vread(k);
  vkey = k;
  if (carry) return;
  const st = vread(k);
  for (const [n, [, set, d]] of Object.entries(views)) set(st && n in st ? st[n] : d);
};
keepView("table", table, useTable);
keepView("filter", filter, setFilter);
keepView("group", group, setGroup);
keepView("sort", sort, setSort);
keepView("collapsed", collapsed, setCollapsed);
keepView("level", level, setLevel);
keepView("baseline", baseline, setBaseline);
keepView("zoom", zoom, setZoom);
keepView("subs", openSubs, setOpenSubs);
createRoot(() => createEffect(() => {
  vver(); const s = vsnap();
  if (!vkey) return;
  if (vkey.startsWith("view:")) try { localStorage.setItem(vkey, JSON.stringify(s)); } catch { /* no storage */ }
  vmem.set(vkey, s);
}));
