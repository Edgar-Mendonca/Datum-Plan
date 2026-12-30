// Calls into the Rust shell and the shapes it returns.
import { monName } from "./i18n";
declare global {
  interface Window { __TAURI__?: { core: { invoke: (cmd: string, args?: object) => Promise<any> }; event: { listen: (e: string, f: (x: { payload: any }) => void) => Promise<() => void> }; window?: { getCurrentWindow: () => { setTitle: (t: string) => Promise<void> } } } }
}

export const invoke = <T = any>(cmd: string, args?: object): Promise<T> =>
  window.__TAURI__ ? window.__TAURI__.core.invoke(cmd, args) : Promise.reject("Datum Plan must run inside its desktop window.");
export const listen = (e: string, f: (p: any) => void) => window.__TAURI__?.event.listen(e, x => f(x.payload));

export type Kind = "Text" | "Num" | "Int" | "Dur" | "Date" | "Fin" | "Cost" | "Flag" | "Pct" | "Work";
export type LinkType = "FS" | "SS" | "FF" | "SF";

export interface Currency { code: string; symbol: string; decimals: number; after: boolean }
export interface Calendar { name: string; week: [number, number][][]; exceptions: { name: string; from: string; to: string; hours: [number, number][] }[]; weather?: number[] }
export interface Rate { from: string | null; std: number; ovt: number; per_use: number }
export interface Resource {
  uid: number; name: string; kind: "Work" | "Material" | "Cost"; group: string; max: number; rate: number; per_use: number; label: string;
  initials: string; email: string; code: string; notes: string; cal: string | null; ovt: number; tables: Rate[][];
  avail: { from: string | null; to: string | null; max: number }[]; custom: Record<string, any>; country?: string; exceptions?: Calendar["exceptions"]; role?: boolean;
}
export interface Indicator { scope: number; test: string; value: string; icon: string }
export interface CustomDef { key: string; alias: string; lookup: { value: string; desc: string }[]; restrict: boolean; default: string; formula: string; rollup: string; indicators: Indicator[]; show_icons: boolean }
export interface CodeDef { name: string; scope: string; values: { value: string; desc: string; color: string }[] }
export interface BranchStep { name: string; days: number; days_min?: number; days_max?: number; cost?: number }
export interface Risk { id: number; name: string; cause: string; prob: number; impact: number; owner: string; response: string; status: string; tasks: number[]; kind: string; days: number; pct?: number; days_min?: number; days_max?: number; branch?: BranchStep[]; after?: number; before?: number }
export interface SchedOpts {
  retained: boolean; critical_float: number; longest_path: boolean; lag_cal: string; float_paths: number; open_ends_critical: boolean;
  level_within_slack: boolean; level_split: boolean; level_order: string; effort_default: boolean; task_type_default: string; from_finish: boolean; finish_date: string | null; res_cals?: boolean; keep_unstarted?: boolean; multi_critical?: boolean; keep_started?: boolean;
}
export interface ContractDate { id: number; name: string; task: number; date: string | null; value: number; ld_rate: number; ld_cap: number; grace: number; note: string }
export interface Payment { id: number; name: string; pct: number; amount: number; task: number; terms: number; invoiced: string | null; paid: string | null }
export interface Variation { id: number; no: string; desc: string; raised_by: string; status: string; submitted: string | null; decided: string | null; claimed: number; approved: number; days_claimed: number; days_granted: number; delay_event: string; remarks: string }
export interface Notice { id: number; no: string; event: string; kind: string; event_date: string | null; days: number; sent: string | null; our_ref: string; linked: string }
export interface Guarantee { id: number; name: string; basis: string; amount: number; issuer: string; number: string; from: string | null; expires: string | null; task: number; after: number; released: string | null }
export interface Invoice { id: number; no: string; payment: number; amount: number; invoiced: string | null; terms: number; certified: number; retention: number; paid: string | null; remarks: string }
export interface Obligation { id: number; clause: string; what: string; party: string; owner: string; due: string | null; every: string; done: string | null; remarks: string }
export interface Contract { number: string; value: number; warn_days: number; dates: ContractDate[]; payments: Payment[]; variations?: Variation[]; notices?: Notice[]; guarantees?: Guarantee[]; invoices?: Invoice[]; obligations?: Obligation[]; notice_kinds?: { name: string; days: number }[]; expiry_warn?: number; invoice_terms?: number }
export interface Board { kind: string; by: string; lanes: string; weeks: number; wip: Record<string, number>; blocked: Record<string, string> }
export interface CRow { id: number; due: string | null; left: number | null; status: string; key: string }
export interface ContractOut {
  value: number; status_day: string | null; late: number; at_risk: number; ld: number; ld_max: number; pay_pct: number; received: number;
  milestones: { id: number; name: string; task: number; task_name: string; date: string | null; protect?: boolean; forecast: string | null; baseline: string | null; done: boolean; var: number | null; status: string; ld: number; ld_max: number; trend: [string, string][] }[];
  payments: { id: number; name: string; amount: number; task_name: string; planned: string | null; due: string | null; invoiced: string | null; paid: string | null; status: string }[];
  cash: [string, number, number, number | null][];
  variations: CRow[]; notices: CRow[]; guarantees: CRow[]; invoices: CRow[]; obligations: CRow[];
  revised_value: number; vo_claimed: number; vo_approved: number; vo_pending: number; vo_days: number; notices_due: number; notices_late: number; guar_warn: number;
  invoiced: number; certified: number; inv_paid: number; inv_overdue: number; retention: number; obl_late: number; obl_due: number;
}
export interface VDoc { id: number; number: string; title: string; vendor: string; package: string; disc: string; kind: string; class: number; key: boolean; flags: string[]; offset: number | null; first: string | null; weight: number; progress: boolean; recurring: boolean; task: number; remarks: string; state?: string; own?: Record<string, string> }
export interface Submission { id: number; doc: number; rev: string; purpose: string; transmittal: string; sent: string | null; ret_transmittal: string; returned: string | null; code: string; crs: string }
export interface ReturnCode { code: string; meaning: string; accepted: boolean; resubmit: boolean }
export interface DocRegister {
  p_date: string | null; p_unit: string; review_days: number; turnaround_days: number; review_cal: string; work_cal: string; weights: number[][];
  codes: ReturnCode[]; purposes: [string, string][]; flow: { first: string; approval: string; construction: string; final: string }; classes?: DocClass[]; docs: VDoc[]; log: Submission[];
  lists?: RegList[]; columns?: OwnCol[]; words?: Record<string, string>;
}
/** A class of document and its steps: an issue with one of the purposes sent, or returned with a code that counts. */
export interface DocStep { name: string; purposes: string; returned: boolean; codes: string; weight: number; days: number | null }
export interface DocClass { name: string; steps: DocStep[] }
export type D6 = (string | null)[];
export interface RegList { name: string; field: string; items: ListItem[] }
export interface ListItem { value: string; label: string; off: boolean }
export interface OwnCol { name: string; kind: string; formula: string }
export interface DocRow { id: number; skey: string; own: string[]; planned: D6; actual: D6; forecast: D6; steps: string[]; done: boolean; finish: string | null; approved: string | null; approved_fc: string | null; subs: number; cycles: number; rev: string; purpose: string; sent: string | null; due: string | null; returned: string | null; code: string; status: string; late1: number; client_late: number; earned: number; planned_pct: number; task_name: string; need: string | null; late_for_task: boolean }
export interface RegPoint { end: string; planned: number; actual: number | null; first_planned: number; first_done: number }
export interface RegOut { data_date: string | null; docs: DocRow[]; subs: { id: number; due: string | null; accepted: boolean; days: number; late: number; state: string }[]; earned: number; planned: number; client_late: number; weekly: RegPoint[]; monthly: RegPoint[]; weights_ok: boolean[]; classes: string[] }
export type D5 = (string | null)[];
export interface PItem { id: number; tag: string; name: string; vendor: string; origin: string; po_no: string; value: number; manual_w: number; long_lead: boolean; task: number; need: number; required: string | null; planned: D5; actual: D5; mfg_pct: number; promised: string | null; log: { date: string | null; note: string; by: string }[]; docs: number[]; remarks: string; state?: string; own?: Record<string, string> }
export interface ProcRegister { preset: string; weights: number[]; weighting: string; irn_days: number; warn_days: number; link_docs: boolean; items: PItem[]; lists?: RegList[]; columns?: OwnCol[]; words?: Record<string, string> }
export interface ItemOut { id: number; skey: string; own: string[]; planned: D5; actual: D5; forecast: string | null; var: number | null; required: string | null; float: number | null; rag: string; status: string; next: string; next_date: string | null; days_late: number; weight: number; earned: number; planned_pct: number; task_name: string; need_name: string; docs: number; docs_ok: number; docs_late: boolean }
export interface ProcOut { data_date: string | null; items: ItemOut[]; earned: number; planned: number; weights: number[]; weights_ok: boolean; weekly: { end: string; planned: number; actual: number | null }[]; monthly: { end: string; planned: number; actual: number | null }[] }
/** The dashboard's On track / Watch / Behind limits and the near-critical float (working days), kept with the plan. */
export type DashLimits = { idx: [number, number]; pts: [number, number]; days: [number, number]; near: number };
export interface Project {
  /** The report of the import this plan came from, to read again (File › Info, Project Information). */
  import?: ImportReport;
  revisions?: { log?: Accepted[] };
  /** The format and file the plan was imported from (what it held is written back on export to it). */
  carry?: { fmt?: string; file?: string; id?: string };
  /** Shared plan mode (File › Info): on, the note of who has it open, the last saves (newest last). */
  team?: { on?: boolean; presence?: boolean; log?: TeamEntry[] };
  /** The timesheet's settings (the hours themselves stay in the engine). */
  hours?: { cost?: boolean };
  /** The baseline dates can be typed in (never saved: a plan opens locked). */
  baseline_unlocked?: boolean;
  /** Decimal places for percentages in the task sheet (0–2). */
  pct_decimals?: number;
  /** The day each baseline was last saved (yyyy-mm-dd), by number. */
  baseline_dates?: Record<string, string>;
  optimise?: { objective: string; budget_ms: number; iterations: number; seed: number; finish_by: string | null };
  ccpm?: { on: boolean; share: number; method: string; feeding: boolean; level: boolean; chain: number[]; focused_finish: string | null; committed: string | null;
    pct?: number; min_days?: number; conf?: number; milestones?: boolean; late?: boolean; resource?: boolean; res_days?: number; warnings?: string[] } | null;
  format: number; name: string; start: string; status: string | null; day_min: number; manual_default: boolean; calendar: string; calendars: Calendar[];
  resources: Resource[]; next_uid: number; columns: [string, number][]; code: string; description: string; client: string; manager: string; location: string;
  company: string; logo: string; currency: Currency; setup_done: boolean; id_prefix: string; id_start: number; id_step: number; opts: SchedOpts;
  health?: Health; limits?: DashLimits; delays?: any[]; fields: CustomDef[]; codes: CodeDef[]; risks: Risk[]; log: LogItem[]; credit: CreditRule[]; snapshots: { date: string | null; label: string; comment: string; finish: number; pct: number; cost: number; figs?: { key: string; value: number | null; text: string }[]; corrections?: unknown[] }[]; ui: any;
  /** Named layouts and the one the plan opens with. */
  layouts?: { list: Layout[]; default: string };
  /** Report packs saved in the plan (pack.rs; ui/src/packs.tsx). */
  packs?: import("./packs").Pack[];
  subplans?: SubPlan[]; master?: string; scenario_of?: string; modules?: string[]; board?: Board; contract?: Contract; documents?: DocRegister; procurement?: ProcRegister; hse?: Hse;
  titles: Record<string, string>; sheets: SheetData[]; names?: DefName[]; pictures?: Picture[]; periods: { week_end: number; month_end: number; weight: string }; notes: PeriodNote[];
}
export interface Summary {
  name: string; start: string; finish: string; s: number; f: number; status: string; status_day: number | null; measured_at: string; dur: string; pct: number; work: string; cost: string;
  bl_finish: string; var_finish: string; pv: string; ev: string; ac: string; spi: number | null; spi_progress: boolean; cpi: number | null; tasks: number; done: number; late: number;
  critical: number; milestones: number; error: string | null; week: boolean[]; off_days: number[];
  /** The baselines (0–10) some task has. */
  baselines?: number[];
  /** The headline figures as every output shows them (figures.rs). */
  figs?: { key: string; value: number | null; text: string }[];
}
export interface SubPlan { file: string; name: string; level?: number }
export interface TabInfo { name: string; path: string | null; dirty: boolean; moved: number; role: "master" | "sub" | ""; group: number; level: number; project: string; short: string; color: string }
export interface Out { tabs: TabInfo[]; tab: number; project: Project; summary: Summary; path: string | null; dirty: boolean; undo: boolean; redo: boolean; undo_names?: string[]; redo_names?: string[]; clip: number; rev: number; moved?: Moved | null; note?: string }
/** What a change moved (or would move): how many tasks, the first of them, the project finish before and after. */
export interface Moved { count: number; finish: number; new_finish: number; days: number; tasks: { uid: number; name: string; start: number; new_start: number; finish: number; new_finish: number }[]; stamp: number }
export interface ImportReport { file: string; notes: string[]; keep_started: boolean; keep_unstarted: boolean; keep_why: string; checked: number; matched: number; fix: { keep_started: boolean; keep_unstarted: boolean; retained: boolean; matched: number } | null }

export interface Bar { s: number; f: number; ls: number; lf: number; bs: number | null; bf: number | null; dl: number | null; pd?: number; pct: number; segs: [number, number][]; links: [number, LinkType][]; more?: [number, number, number][] }
export interface Row {
  uid: number; id: number; lvl: number; kind: "task" | "summary" | "group" | "project" | "subplan"; ms: boolean; crit: boolean; late: boolean; manual: boolean; off: boolean; lp: boolean; ext?: string[]; ext_out?: string[]; ext_moved?: boolean; sub?: string; suid?: number; buf?: [number, boolean];
  kids: boolean; open: boolean; hl: boolean; name: string; res: string; cells: string[]; icons?: [number, string][]; style?: Record<string, string>; bar: Bar;
}
export interface Col { key: string; name: string; kind: Kind; edit: boolean }
export interface Grid { cols: Col[]; rows: Row[]; shown: number; total: number }
export interface Rule { field: string; test: string; value: string; value2: string; or: boolean }
export interface Filter { name: string; rules: Rule[]; summaries: boolean; highlight: boolean }
export interface Query {
  cols: string[]; filter: Filter; group: string[]; sort: [string, boolean][]; flat: boolean; collapsed: number[]; level: number;
  hide_summaries: boolean; project_summary: boolean; baseline: number; bls: number[];
}
export interface FieldDef { key: string; name: string; kind: Kind; group: string; edit: boolean }
export interface FieldList { task: FieldDef[]; resource: FieldDef[]; filters: Filter[]; layouts?: Layout[] }
/** A named layout: the view, table and columns, filter, group, sort, outline level and zoom (pixels per day; 0 keeps it). */
export interface Layout { name: string; view: string; table: string; cols: [string, number][]; filter: Filter; group: string[]; sort: [string, boolean][]; level: number; zoom: number }

export interface Rel { uid: number; id: number; code: string; name: string; kind: LinkType; lag: string; driving: boolean; tf: string }
export interface TaskInfo {
  task: any; fields: [string, string, string, string][]; preds: Rel[]; succs: Rel[];
  assigns: { res: number; name: string; kind: string; units: string; work: string; cost: string }[];
}
export interface Usage { buckets: number[]; unit: string; person: number[]; capacity?: number[]; rows: { uid: number; of: number | null; name: string; lvl: number; sum: boolean; total: number; vals: number[]; over: boolean[]; cap?: number[] }[] }
export interface LogItem { id: number; uid: number; kind: string; text: string; owner: string; need: string | null; status: string }
export interface CreditRule { name: string; steps: [string, number][] }
export interface MhRow { key: string; package: string; discipline: string; planned: number[]; earned: (number | null)[]; forecast: (number | null)[]; planned_cum: number[]; earned_cum: (number | null)[]; planned_total: number; earned_total: number }
export interface HseMonth { month: string; hours: number | null; counts: number[] }
export interface Hse { months: HseMonth[]; base?: number; last_lti?: string | null; target_ltifr?: number | null; target_trir?: number | null }
export interface HseRow { month: string; hours: number; from_plan: boolean; typed: number | null; counts: number[]; recordable: number; cum_hours: number; to_date: string | null; ltifr12: number; trir12: number }
export interface HseOut { levels: string[]; base: number; rows: HseRow[]; totals: number[]; latest: number[]; latest_month: string; hours: number; ltifr: number; trir: number; days_since_lti: number | null; hours_since_lti: number; last_lti: string | null; sources: string[]; ratios: (number | null)[]; target_ltifr: number | null; target_trir: number | null; packages: { name: string; hours: number; counts: number[]; recordable: number }[] }
export interface ManHours { buckets: number[]; unit: string; status_day: number; person: number[]; packages: string[]; keys: string[]; disciplines: string[]; rows: MhRow[] }
export interface Manpower { buckets: number[]; unit: string; status_day: number; trades: { name: string; planned: number[]; actual: (number | null)[]; forecast: (number | null)[]; booked?: number[] }[] }
export interface EarnedSchedule { es: number; at: number; pd: number; spi_t: number; sv_t: number; ieac: number; planned_finish: number; forecast_finish: number }
export interface Lookahead { from: number; to: number; rows: { uid: number; code: string; name: string; es: number; ef: number; pct: number; res: string; crit: boolean; open: number; overdue: number }[] }
export interface TaskRisk { uid: number; name: string; value: number; effect?: number }
export interface SimResult { runs: number; planned: number; planned_chance: number; p10: number; p50: number; p80: number; p90: number; days: [number, number][]; cost: number; cost_p50: number; cost_p80: number; criticality: TaskRisk[]; drivers: TaskRisk[]; risks: TaskRisk[]; notes: string[]; target_finish?: number; target_cost?: number; finish_chance?: number; cost_chance?: number; joint?: number; scatter?: [number, number][] }
export interface LevelPreview { moved: { uid: number; name: string; start: number; new_start: number; finish: number; new_finish: number }[]; finish: number; new_finish: number; over_before: number; over_after: number }
/** An instant (minutes) as a short date: finishes at midnight belong to the day before. */
/** The app's date format (Options › Date format), kept here by the store. */
export const dateStyle = { fmt: "%d-%b-%y" };
const WD = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
/** A day (since 1970) in the app's date format, as the task sheet shows it (24-Oct-26, 24/10/2026…). */
export const fmtDate = (d: number) => { const x = dayDate(d), p2 = (n: number) => String(n).padStart(2, "0");
  return dateStyle.fmt.replace(/%([dmYyba])/g, (_, k: string) => k === "d" ? p2(x.getDate()) : k === "m" ? p2(x.getMonth() + 1) : k === "Y" ? String(x.getFullYear()) : k === "y" ? p2(x.getFullYear() % 100) : k === "b" ? monName(x.getMonth()) : WD[x.getDay()]); };
export const fmtAt = (t: number, fin = false) => fmtDate(Math.floor(((fin ? t - 1 : t)) / 1440));
export interface Curve { buckets: number[]; planned: number[]; forecast: number[]; actual: number[]; earned: number[]; status_day: number }
export interface Check { key: string; name: string; about: string; count: number; total: number; value: number; limit: string; pass: boolean; uids: number[]; lim: number }
export interface Limits { pct: number; high_float: number; high_dur: number; long_lag: number; index: number }
export interface Health { limits: Limits; weights: Record<string, number> }
export interface Score { score: number; grade: string; assessed: string; parts: { key: string; weight: number; earned: number; counted: boolean }[] }
export interface CheckOut { checks: Check[]; score: Score; trend: [string | null, string, number][] }
export interface Change { uid: number; id: string; name: string; kind: string; was: string; now: string }
/** One change of the change record (record.rs): the task's finish move in calendar days, why its dates moved, whether it joined (1) or left (−1) the critical path. */
export interface Entry extends Change { days: number; why: string; by: string; cp: number; crit: boolean }
/** The change record: the finish before and after, counts, every change, ghost bars of the tasks that moved and a mark per changed task (1 added, 2 later, 3 earlier, 4 changed). */
export interface Rec { finish: [string, string]; finish_var: string; days: number; tasks: number; moved: number; added: number; deleted: number; entered: number; left: number; counts: [string, number][]; items: Entry[]; ghost: [number, number, number][]; marks: [number, number][]; protect?: Warn[] }
/** A forecast past a protected date (protect.rs). */
export interface Warn { uid: number; name: string; date: string; forecast: string; days: number; by_uid: number; by: string }
/** One change of a three-way merge (merge.rs). */
export interface MergeChange { key: string; kind: string; uid: number; id: string; name: string; base: string; ours: string; theirs: string; by: "theirs" | "ours" | "both"; conflict: boolean; protected: boolean; take: boolean }
/** One save of a shared plan: who (the name typed on that computer), when, what. */
export interface TeamEntry { who: string; at: string | null; summary: string; uids?: number[]; items?: Accepted["items"] }
/** Someone else's copy open now (their note next to the plan). */
export interface TeamNote { name: string; since: string | null; seen: string | null }
/** The plan's file against this copy. */
export interface DiskInfo { state: "same" | "gone" | "unreadable" | "other" | "changed"; file: string; by: string[]; shared: boolean; dirty: boolean; here: TeamNote[]; copies: string[]; detail: string }
/** Who last changed each task since a day: names, how many tasks each, and per task the name's index. */
export interface Who { names: string[]; counts: number[]; marks: [number, number][] }
export interface ChangeSet { changes: MergeChange[]; theirs: number; ours: number; conflicts: number; protected: number; matched: number; tasks: number }
export interface Accepted { date: string | null; source: string; taken: number; left: number; items: { kind: string; task: string; was: string; now: string; took: boolean }[] }
export interface Changes { items: Change[]; finish: [string, string]; finish_var: string; counts: [string, number][]; ghost: [number, number, number][] }
export interface Trend { uid: number; name: string; points: [number, number][]; baseline: number | null }
export interface Net { nodes: { uid: number; col: number; row: number }[]; links: { from: number; to: number; kind: LinkType; crit: boolean; driving: boolean; lag: string }[]; cols: number; rows: number; bands?: { name: string; row: number; rows: number }[] }
export interface Diff { uid: number; name: string; change: string; was: string[]; now: string[]; finish_var: string }
export interface Options { lang?: string; langTerms?: boolean; langDates?: boolean; langAsked?: boolean; altCal?: string; pctStyle?: string; negRed?: string; autoSave?: boolean; chartStyles?: Record<string, Partial<import("./xchart").ChartDef>>; docTemplates?: Record<string, Partial<DocRegister>>; procTemplates?: Record<string, Partial<ProcRegister>>; dateFmt: string; autosave: number; beta: boolean; currency: Currency; company: string; logo: string; workspace: string; pool?: string; packShared?: string; viewsShared?: string; setupPanel: boolean; theme: string; colourSafe?: boolean;
  openLast: boolean; startView: string; manualDefault: boolean; weekEnd: number; monthEnd: number; paper: string; landscape: boolean; spellLang?: string; dictionary?: string[]; aiLink?: boolean; tips?: string[]; who?: string; planners?: Record<string, string> }

/** Days since 1970-01-01 (local) to a Date at local midnight + fraction. */
export const dayDate = (d: number) => { const x = new Date(1970, 0, 1); x.setDate(x.getDate() + Math.floor(d)); x.setMinutes(Math.round((d - Math.floor(d)) * 1440)); return x; };
export const dateDay = (x: Date) => Math.round((Date.UTC(x.getFullYear(), x.getMonth(), x.getDate()) - Date.UTC(1970, 0, 1)) / 864e5);
export const fmtDay = (d: number, style: "short" | "long" | "month" = "short") => {
  const x = dayDate(d);
  if (style === "month") return `${monName(x.getMonth())} ${x.getFullYear()}`;
  return style === "long" ? `${x.getDate()} ${monName(x.getMonth())} ${x.getFullYear()}` : `${x.getDate()} ${monName(x.getMonth())}`;
};
/** A yyyy-mm-dd date as "19 Dec 2026". */
export const isoLong = (s: string) => { const [y, m, d] = s.split("-").map(Number); return fmtDay(dateDay(new Date(y, m - 1, d)), "long"); };
export const iso = (d: number) => { const x = dayDate(d); return `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, "0")}-${String(x.getDate()).padStart(2, "0")}`; };
export const money = (v: number, c: Currency) => {
  const s = Math.abs(v).toLocaleString("en-US", { minimumFractionDigits: c.decimals, maximumFractionDigits: c.decimals });
  return (v < 0 ? "-" : "") + (c.after ? `${s} ${c.symbol}` : `${c.symbol}${s}`);
};

export interface SheetData { name: string; cells: Record<string, string>; fmt: Record<string, string>; widths: Record<string, number>; style?: Record<string, string>; images?: SheetImage[]; merges?: string[]; heights?: Record<string, number>; color?: string; hidden?: boolean; page?: SheetPage; cond?: CondRule[]; hide_rows?: number[]; hide_cols?: number[]; notes?: Record<string, string>; filter?: SheetFilter | null; valid?: Validation[]; charts?: import("./xchart").ChartDef[]; chartsheet?: boolean;
  tables?: SheetTable[]; sparks?: Sparkline[]; row_levels?: Record<string, number>; col_levels?: Record<string, number> }
export interface SheetTable { range: string; name: string; style?: string; total?: boolean; plain?: boolean; nofilter?: boolean }
export interface Sparkline { cell: string; src: string; kind: string; color?: string }
/** AutoFilter: the range (headings in its first row) and each filtered column (0-based on the sheet). */
export interface SheetFilter { range: string; cols: ColFilter[] }
export interface ColFilter { col: number; values?: string[] | null; op: string; a: string; b: string; color?: string }
/** A drop-down list on a range: typed values or cells (src). */
/** Data validation: kind "" is a drop-down list (list or src); "whole", "decimal", "date", "time", "len" compare with a and b by op; "any" only shows the prompt. */
export interface Validation { range: string; list: string[]; src: string; warn?: boolean; kind?: string; op?: string; a?: string; b?: string; prompt?: string; error?: string }
/** A defined name: what every sheet formula can call it by, and what it refers to (=Prices!$B$2:$B$20, =0.05);
 *  `sheet` set: a name of that sheet only (it wins there over a plan-wide name spelt the same). */
export interface DefName { name: string; formula: string; comment?: string; sheet?: string }
/** A conditional formatting rule (see condfmt.tsx). */
export interface CondRule { range: string; op: string; a: string; b: string; style: string }
/** A sheet's own page setup (empty text and missing values follow the plan's). */
export interface SheetPage { paper?: string; orient?: string; margins?: number[] | null; scale?: number; fit_w?: number; fit_h?: number; area?: string; titles?: string; no_hf?: boolean; grid?: boolean; headings?: boolean; center?: boolean; breaks?: number[]; col_breaks?: number[] }
/** A picture in the plan's library (a party's logo or any image), as a data URL. */
export interface Picture { id: number; name: string; role: string; data: string }
/** A library picture placed on a sheet at a cell, with its size in px. */
export interface SheetImage { pic: number; cell: string; w: number; h: number; fit?: boolean }
export interface Photo { data: string; caption: string }
export interface PeriodNote { kind: string; end: string | null; summary: string; progress: string; issues: string; actions: string; look_ahead: string; photos: Photo[] }
export interface SheetOut { name: string; rows: number; cols: number; cells: [string, string, string, boolean, number | null][]; filtered?: number[]; lists?: string[][]; links?: [string, string][]; invalid?: string[]; cond?: [string, string][]; stopped?: string[]; sparks?: [string, string, string, (number | null)[]][]; live?: string[] }
export interface SCurve { days: number[]; planned: number[]; actual: (number | null)[]; forecast: number[]; total: number; status_day: number; name: string; weight: string; status_at?: number | null }
export interface PRow { uid: number; code: string; name: string; start: string; finish: string; pct: number; note: string }
export interface PeriodReport {
  kind: string; from: number; to: number; prev_from: number; planned_prev: number; planned: number; actual_prev: number; actual: number;
  finish: string; baseline_finish: string; finish_var: string; spi: number | null; spi_progress: boolean; cpi: number | null; cost: string; critical: number; late: number;
  completed: PRow[]; started: PRow[]; in_progress: PRow[]; slipped: PRow[]; upcoming: PRow[]; milestones: PRow[];
  wbs: { uid: number; name: string; planned_prev: number; planned: number; actual_prev: number; actual: number }[]; hours: [number, number][];
}
