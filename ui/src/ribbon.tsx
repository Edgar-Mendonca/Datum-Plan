// Title bar, quick access toolbar, Tell Me and the ribbon.
import { modules, openContract, openDocuments, openProcurement } from "./contract";
import { openHse } from "./hse";
import { linkSelected, linkedPlans, updateLinks, subplans, shareSetup } from "./plans";
import { For, Show, JSX, createSignal, createMemo, createEffect, onMount, onCleanup } from "solid-js";
import { critHi, setCritHi, setLanguage, kept, opts, setOpts, setOut, call, out, grid, cur, tab, setTab, setBackstage, view, openMenu, Item, toast, fields, filter, setFilter, ALL, setGroup, group, setSort, sort, useTable, tables, table, setProjSum, projSum, showSubs, setShowSubs, setHideSum, hideSum, baseline, setBaseline, moreBls, setMoreBls, details, timeline, P, act, openDialog, closeDialog, setLevel, setZoom, saveCols, cols, theme, setTheme } from "./store";
import { C, ALL_CMDS, SYNONYMS } from "./cmds";
import RIBBON from "virtual:ribbon-index";
import { aiOn, aiLink } from "./ai";
import { pathOn, setPathOn } from "./path";
import * as D from "./dialogs";
import * as P2 from "./progress";
import { Icon } from "./ui";
import { STYLES, gstyle, LABELS, setBarLabel } from "./gantt";
import { showCrit, setShowCrit, showBase, setShowBase, showSlack, setShowSlack, showLate, setShowLate, showLabels, setShowLabels } from "./gantt";
import { fieldMenu, wrapKeys, toggleWrap, findApi } from "./grid";
import * as F from "./fmt";
import { Help, helpCard, HELP } from "./help";
import { sheetApi, STYLE_SECTIONS } from "./sheets";
import { groupItems, visApi } from "./sheetvis";
import { sheetMode, setSheetMode, setSheetK } from "./sheetlayout";
import type { Out } from "./api";
import { PAPERS, sheetPage } from "./print";
import type { SheetPage } from "./api";
import { askText } from "./ui";
import { tx, tl } from "./i18n";
import { LangPick } from "./ui";
import { colorPalette } from "./colors";
import { chartCtl } from "./sheetcharts";
import { elementMenu, quickLayout, changeColours, moreStyles, changeType, switchRowCol, STYLES as CSTYLES, Thumb } from "./charttools";
import { savePicture, plainLook } from "./sheetcharts";
import { KeyTips, TAB_KEYS } from "./keytips";
import { side } from "./sidebar";
import { treeOn, setTreeOn } from "./tree";

const GH = "https://github.com/Edgar-Mendonca/Datum-Plan";
export const FONTS = ["Aptos", "Calibri", "Arial", "Segoe UI", "Tahoma", "Verdana", "Times New Roman", "Cambria", "Georgia", "Garamond", "Consolas", "IBM Plex Sans"];
/** Spreadsheet-style Font and Alignment controls; they act on the selected cells of the task sheet or a sheet tab. */
const SIZES = [8, 9, 10, 11, 12, 13, 14, 16, 18, 20, 24, 28, 32, 36, 48];
const Font = (p0: { noAlign?: boolean }) => {
  const s = () => F.current(), [last, setLast] = createSignal<[string, string]>(["#C0392B", "#FFF2CC"]);
  const T = (p: { k: "b" | "i" | "u" | "s"; l: string; t: string; st: JSX.CSSProperties }) => <button class="rb fb" classList={{ on: !!s()[p.k] }} title={p.t} onClick={() => F.toggle(p.k)}><span style={p.st}>{p.l}</span></button>;
  const A = (p: { a: string; i: string; t: string }) => <button class="rb fb" classList={{ on: (s().a || "") === p.a }} title={p.t} onClick={() => F.setProp("a", p.a || undefined)}><Icon n={p.i} /></button>;
  return <>
    <G l="Font" h="font"><div class="fontg">
      <div><select class="ffam" title="Font" value={s().n || ""} onChange={e => F.setProp("n", e.currentTarget.value || undefined)}><option value="">Default font</option><For each={FONTS}>{f => <option value={f} style={{ "font-family": `'${f}'` }}>{f}</option>}</For></select>
        <select class="fsize" title="Font size" value={String(s().z || 12)} onChange={e => F.setProp("z", +e.currentTarget.value === 12 ? undefined : +e.currentTarget.value)}><For each={SIZES}>{z => <option value={z}>{z}</option>}</For></select>
        <button class="rb fb" title="Increase font size" onClick={() => F.setProp("z", SIZES.find(z => z > (s().z || 12)) ?? 48)}><span>A<sup>+</sup></span></button><button class="rb fb" title="Decrease font size" onClick={() => F.setProp("z", [...SIZES].reverse().find(z => z < (s().z || 12)) ?? 8)}><span>A<sup>−</sup></span></button></div>
      <div><T k="b" l="B" t="Bold (Ctrl+B)" st={{ "font-weight": 700 }} /><T k="i" l="I" t="Italic (Ctrl+I)" st={{ "font-style": "italic" }} /><T k="u" l="U" t="Underline (Ctrl+U)" st={{ "text-decoration": "underline" }} /><T k="s" l="S" t="Strikethrough" st={{ "text-decoration": "line-through" }} />
        <span class="fcol"><button class="rb fb" title="Font color" onClick={() => F.setProp("c", last()[0])}><span class="ca">A<i style={{ background: last()[0] }} /></span></button><button class="rb sarr" title="Font Color" onClick={e => colorPalette(e, F.current().c, v => { F.setProp("c", v || undefined); if (v) setLast([v, last()[1]]); }, "Automatic")}>▾</button></span>
        <span class="fcol"><button class="rb fb" title="Fill color" onClick={() => F.setProp("f", last()[1])}><span class="ca"><Icon n="bucket" /><i style={{ background: last()[1] }} /></span></button><button class="rb sarr" title="Fill Color" onClick={e => colorPalette(e, F.current().f, v => { F.setProp("f", v || undefined); if (v) setLast([last()[0], v]); }, "No Fill")}>▾</button></span></div>
    </div></G>
    <Show when={!p0.noAlign}><G l="Alignment" h="alignment"><div class="fontg"><div><A a="l" i="al" t="Align left" /><A a="c" i="ac" t="Center" /><A a="r" i="ar" t="Align right" /></div><div><button class="rb fb" classList={{ on: wrapKeys().has(grid().cols[cur().col]?.key ?? "") }} title="Wrap Text: long text in this column wraps onto more lines and the row grows" onClick={() => grid().cols[cur().col] && toggleWrap(grid().cols[cur().col].key)}><Icon n="wrap" /></button><button class="rb fb" title="Clear Formatting" onClick={F.clearFmt}><Icon n="clear" /></button></div></div>
</G></Show>
  </>;
};

/** Locks or unlocks the baseline dates for typing in the task sheet (a plan always opens locked). */
const lockBaseline = (u: boolean) => act({ BaselineLock: { unlocked: u } }).then(ok => ok && toast(u ? "Baseline unlocked: type new dates in Baseline Start and Baseline Finish (insert those columns if they are not shown). Lock it again when you are done." : "Baseline locked: its dates can no longer be typed in.", true));
/** Shortcuts named in the button tooltips (from the command list, plus the ribbon's own names). */
const KEYS = (): Record<string, string> => (KEYS_ ??= { ...Object.fromEntries(ALL_CMDS.filter(c => c[2]).map(c => [c[0].toLowerCase(), c[2]!])),
  link: "Ctrl+F2", information: "Shift+F2", "task information": "Shift+F2", find: "Ctrl+F", "go to": "Ctrl+G", "zoom in": "Ctrl++ on the chart", "zoom out": "Ctrl+− on the chart", "entire project": "Ctrl+0 on the chart",
  "fill": "Ctrl+D", "paste special": "Ctrl+Alt+V", italic: "Ctrl+I", underline: "Ctrl+U", "wrap text": "", spelling: "F7", "print preview": "Ctrl+P" });
let KEYS_: Record<string, string> | undefined;
/** One line on what a button does, where its own title would only repeat its label. */
const TIPS: Record<string, string> = {
  "New Task": tl("Insert a task above the selected row (the arrow: summary, milestone, recurring)"), "Summary": tl("Put the selected tasks under a new summary task"), "Milestone": tl("Insert a milestone: a moment with no duration"),
  "Recurring": tl("Insert a task that repeats every day, week or month"), "Delete": tl("Delete the selected tasks (a summary takes its tasks with it)"), "Link Tasks": tl("Link the selected tasks finish-to-start, in order"),
  "Unlink": tl("Remove every link between the selected tasks"), "Relationships": tl("The Relationship Diagram: the selected task and the tasks linked to it"), "Outdent": tl("Move the selected tasks one level up the outline"),
  "Indent": tl("Put the selected tasks under the task above them"), "Outline Level": tl("Show the outline down to a level"), "Move Up": tl("Move the selected tasks up one row"), "Move Down": tl("Move the selected tasks down one row"),
  "Manually Schedule": tl("The selected tasks keep the dates you type; links no longer move them"), "Auto Schedule": tl("Links, calendars and constraints set the selected tasks' dates again"),
  "Split": tl("Pause the selected task part way and resume it later"), "Inactivate": tl("Keep the task in the plan but out of the schedule and totals (click again to bring it back)"),
  "Information": tl("Every field of the selected task, in tabs (Shift+F2)"), "Notes": tl("The selected task's notes"), "Details": tl("The pane under the chart: the selected task's fields in tabs"),
  "Add to Timeline": tl("Show the selected tasks on the timeline bar"), "Constraint": tl("As soon or as late as possible, or a constraint with its date (Task Information)"),
  "Critical Path": tl("Show the critical tasks in red in the task sheet and the Gantt; every task stays listed"), "Task Path": tl("Colour what drives the selected task and what it drives"),
  "Find": tl("Find, replace or go to a task (Ctrl+F, Ctrl+H, Ctrl+G)"), "Fill": tl("Copy the top cell of the selection down (Ctrl+D)"),
  "Relationship Diagram": tl("The selected task and the tasks linked to it"), "Longest Path": tl("List only the tasks on the longest path to the project finish"), "Check Schedule": tl("Find missing links, open ends, constraints and other weak points"), "Quality Benchmark": tl("The schedule-quality figures of this project's plans, or of a folder's, side by side, and each plan's trend over its closed periods"),
  "Scroll to Task": tl("Scroll the Gantt chart to the selected task's bar"), "Inspect": tl("Every field of the selected task in one list"), "Global Change": tl("Set one field of many tasks at once, by a rule"),
  "Schedule Options": tl("How the plan is calculated: the status date, out-of-sequence progress, critical tasks, lags, leveling"),
  "Mark on Track": tl("Give the selected tasks the progress the plan expects at the status date"), "Update Tasks": tl("Actual dates, % complete and remaining duration of the selected task (Task Information › Status)"),
  "Update Period": tl("The period's update in five steps: the status date, what happened, the checks, the thresholds and the result; Close Period at the end (Ctrl+Alt+U)"),
  "Issues": tl("The issues register: issues raised when the plan breaks a threshold rule (float, slip, SPI, forecast over budget…) and those added by hand; Check Now shows what a check would raise and clear"),
  "Budget": tl("The approved budget by cost account against baseline, forecast, actual and committed cost; the budget-change log and the funding"),
  "Timesheet": tl("Each person's hours per task and day, typed like a spreadsheet; Apply to Progress turns them into actual work and % complete"),
  "Update Project": tl("Move the status date, and record progress as planned or reschedule unfinished work up to it"),
  "Update Progress": tl("The tasks due this period, to type actual dates and % complete row by row"), "Look-ahead": tl("The work due in the next weeks, for the site meeting"),
  "Status Date": tl("The day progress is measured at (Ctrl+Alt+D)"), "Reporting Periods": tl("Weekly or monthly periods, and the day each one ends"),
  "Set Baseline": tl("Save the current dates, durations, work and costs as the plan to measure against (Ctrl+Alt+B)"),
  "Close Period": tl("Close the reporting period: keep this status for trend reports (Milestone Trend, Delay Analysis, S-Curves)"), "Closed Periods": tl("Every closed period: its figures as closed and as corrected, and its change ledger (the tasks that moved and what drove them); Correct… and Export…"), "Show Baseline": tl("Draw a baseline's bars under the Gantt bars, and more than one at a time"),
  "Tracking Gantt": tl("The Gantt with the baseline under each bar and progress labels"), "Progress Report": tl("The progress report: done, late and coming up, with the S-curve"),
  "S-Curves": tl("Planned against actual progress, period by period and cumulative"), "Manpower": tl("People needed per period, planned and actual"), "Dashboard": tl("The plan's key figures and charts on one page"),
  "Rules of Credit": tl("Weighted steps that earn a task's % complete as each one is done"),
  "Resource Sheet": tl("The people, crews, equipment and materials of the plan"), "Team Planner": tl("Each person's tasks on one row, to move work between people"),
  "Assign Resources": tl("The selected task's resources and units (Task Information › Resources)"), "Resource Pool": tl("Every resource's load across the workspace's plans against its capacity (Portfolio › Resource Pool)"),
  "Resource Usage": tl("Each resource's work per period, task by task"), "Resource Graph": tl("A resource's load per period against its availability"), "Add Resource": tl("Add a resource to the Resource Sheet"),
  "Level All": tl("Delay tasks where a resource is overbooked, after a preview"), "Level Selection": tl("Level only the selected tasks"), "Clear Leveling": tl("Remove the delays leveling added"),
  "Leveling Options": tl("The leveling order and whether leveling stays within slack"),
  "Line of Balance": tl("The Time-Location view in Locations mode: a flow line per trade through the locations, with its rates and warnings"), "Locations": tl("The location breakdown (site, buildings, levels, zones): add, move and rename locations, put tasks in them, or use an activity code as locations"),
  "Takt Planner": tl("Takt zones, a takt time and a train of trades: the takt grid, and the tasks and links generated or updated in one step"),
  "4D Link": tl("Link the tasks to a Datum Layout plant model's objects (by hand or by rules), check the links, preview the objects by date and export the 4D file"),
  "Optimise Resources": tl("Search for the shortest finish (or the lowest peak) that keeps everyone within capacity, compare it with today's leveling and see what holds the finish"),
  "Report Builder": tl("Build a report of your own from tables, charts and text"), "Reports": tl("Ready-made reports to view, print or export"), "Risks": tl("The risk register: causes, owners, scores and responses"),
  "Schedule Risk": tl("Run the plan many times with uncertain durations: how likely each finish date is"), "Portfolio": tl("Every plan in the workspace folder, side by side"), "Bring in a Revision": tl("Accept or reject each change of an incoming revision, three ways: theirs, ours and conflicts"), "Compare Projects": tl("The change record: what changed against the saved file, the plan as opened, a baseline, a closed period or another plan file"),
  "Print / PDF": tl("Print the current view or save it as PDF (Ctrl+P)"), "Page Setup": tl("Paper, margins, header and footer, and what prints"), "Export": tl("Save the plan in another format: workbook, XML, XER, CSV and more"),
  "Project Information": tl("The project's name, dates, calendar and statistics; when its baseline was set"), "Custom Fields": tl("Your own columns: text, numbers, dates, flags, formulas and lookup lists"),
  "Activity Codes": tl("Codes to group and filter tasks by area, discipline, phase or anything else"), "Change Working Time": tl("Calendars: working days, hours and holidays"),
  "Project Setup": tl("The step-by-step setup: dates, calendar, IDs and scheduling"), "Linked Plans": tl("The plans this one links to, and their links"), "Update Links": tl("Bring in the dates and progress of linked tasks in other plans"),
};
const tipOf = (title: string | undefined, l: string) => { const k = KEYS()[l.toLowerCase()]; return (title ?? (TIPS[l] ? tx(TIPS[l]) : tx(l))) + (k && !(title ?? TIPS[l] ?? "").includes(k) ? ` (${k})` : ""); };
/** The Undo (or Redo) list: the steps by name, newest first; a click takes back that step and every one after it. */
const histMenu = (e: MouseEvent, redo: boolean) => openMenu(e, ((redo ? out()?.redo_names : out()?.undo_names) ?? []).map((n, k) => ({ label: `${k + 1}. ${tx(n || "Change")}`, run: () => C.history(redo, k + 1) })));
const B = (p: { i: string; l: string; run?: (e: MouseEvent) => void; big?: boolean; on?: boolean; off?: boolean; dd?: (e: MouseEvent) => void; title?: string }) => p.big && p.run && p.dd ? (
  // Split button: the picture runs the command, the label opens the menu.
  <div class="rbw big splitbig" classList={{ on: p.on }} data-l={p.l}>
    <button class="rb top" title={tipOf(p.title, p.l)} onClick={e => p.run!(e)}><Icon n={p.i} /></button>
    <button class="rb bot" title={`${tx(p.l)} options`} onClick={e => p.dd!(e)}><span>{tx(p.l)}</span><b class="car">▾</b></button>
  </div>
) : (
  <div class="rbw" classList={{ big: p.big, sp: !p.big && !!p.run && !!p.dd }} data-l={p.l}>
    <button class="rb" classList={{ big: p.big, on: p.on }} disabled={p.off} title={tipOf(p.title, p.l)} onClick={e => (p.run ?? p.dd)?.(e)}><Icon n={p.i} />{p.big ? <span>{tx(p.l)}{p.dd && !p.run ? " ▾" : ""}</span> : <span>{tx(p.l)}</span>}{!p.big && p.dd && !p.run && <b class="car">▾</b>}</button>
    {p.run && p.dd && <button class="rb sarr" title={`${tx(p.l)} options`} onClick={e => p.dd!(e)}>▾</button>}
  </div>
);
const G = (p: { l: string; h?: string; children: JSX.Element }) => {
  let g!: HTMLDivElement;
  // Folded (a narrow window): one button with the group's name opens its commands, named, below it.
  const open = (e: MouseEvent) => {
    const was = g.classList.contains("open");
    document.querySelectorAll(".ribbon .grp.open").forEach(x => x.classList.remove("open"));
    if (was) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect(), items = g.querySelector<HTMLElement>(".items")!;
    g.classList.add("open");
    items.style.left = `${Math.max(4, Math.min(r.left, innerWidth - items.offsetWidth - 8))}px`;
    items.style.top = `${r.bottom + 2}px`;
    const close = (ev: MouseEvent) => { if (!items.contains(ev.target as Node) && ev.target !== e.currentTarget) { g.classList.remove("open"); removeEventListener("mousedown", close, true); } };
    addEventListener("mousedown", close, true);
  };
  const ran = (e: MouseEvent) => { if (g.classList.contains("open") && (e.target as Element).closest("button") && !(e.target as Element).closest(".dd")) setTimeout(() => g.classList.remove("open"), 0); };
  return <div class="grp" ref={g} data-g={p.l}><div class="items" onClick={ran}>{p.children}</div><button class="gfold" title={tx(p.l)} onClick={open}><span>{tx(p.l)}</span> ▾</button><div class="cap">{tx(p.l)}{p.h && <Help k={p.h} />}</div></div>;
};
const S = (p: { children: JSX.Element }) => <div class="stack">{p.children}</div>;

const views: [string, string, Parameters<typeof C.view>[0]][] = [
  ["Gantt Chart", "gantt", "gantt"], ["Tracking Gantt", "base", "tracking"], ["Network Diagram", "net", "network"], ["Time-scaled Logic", "net", "logic"], ["WBS Map", "tree", "wbs"], ["Time-Location", "track", "linear"], ["Calendar", "cal", "calendar"], ["Task Usage", "table", "taskusage"],
  ["Timeline", "tl", "timeline"], ["Resource Sheet", "res", "ressheet"], ["Resource Usage", "load", "resusage"], ["Resource Graph", "load", "resgraph"], ["Team Planner", "team", "team"],
];
const viewMenu = (): Item[] => views.map(([l, , v]) => ({ label: l, run: () => C.view(v), on: view() === v }));
const filterMenu = (): Item[] => [
  ...fields().filters.map(f => ({ label: f.name, run: () => setFilter(f.rules.length ? f : ALL), on: filter().name === f.name })),
  ...((P().ui?.filters ?? []) as any[]).map(f => ({ label: `${f.name} (saved)`, run: () => setFilter(f), on: filter().name === f.name })),
  "-", { label: "Clear Filter", run: () => setFilter(ALL) }, { label: "New Filter…", run: () => D.filterEditor() },
  { label: "Display Related Summary Tasks", run: () => setFilter({ ...filter(), summaries: !filter().summaries }), on: filter().summaries },
  { label: "Highlight Instead of Filter", run: () => setFilter({ ...filter(), highlight: !filter().highlight }), on: filter().highlight },
];
const GROUPS: [string, string[]][] = [["Critical", ["critical"]], ["Duration", ["dur"]], ["Milestones", ["milestone"]], ["Priority", ["priority"]], ["Resource", ["res"]], ["Status", ["status"]], ["Constraint Type", ["ctype"]], ["Activity Type", ["acttype"]], ["Responsible", ["responsible"]]];
const groupMenu = (): Item[] => [
  { label: "No Group", run: () => setGroup([]), on: !group().length }, ...GROUPS.map(([l, g]) => ({ label: l, run: () => setGroup(g), on: group().join() === g.join() })),
  ...P().codes.map(c => ({ label: c.name, run: () => setGroup([`code:${c.name}`]) })),
  ...((P().ui?.groups ?? []) as { name: string; fields: string[] }[]).map(g => ({ label: `${g.name} (saved)`, run: () => setGroup(g.fields), on: group().join() === g.fields.join() })), "-", { label: "Group by Field", sub: fieldMenu(k => setGroup([k])) }, { label: "New Group By…", run: () => D.groupEditor() },
];
const sortMenu = (): Item[] => [
  ...[["ID", "id"], ["Start Date", "start"], ["Finish Date", "finish"], ["Priority", "priority"], ["Cost", "cost"], ["Total Float", "tf"], ["Activity ID", "code"]].map(([l, k]) => ({ label: `by ${l}`, run: () => setSort(k === "id" ? [] : [[k, k === "cost" || k === "priority"]]), on: (sort()[0]?.[0] ?? "id") === k })),
  "-", { label: "Sort by…", run: () => D.sortEditor() },
];
const tableMenu = (): Item[] => [...Object.keys(tables()).map(t => ({ label: t, run: () => useTable(t), on: table() === t })), "-", { label: "More Tables…", run: () => D.tablesDialog() }];
const outlineMenu = (): Item[] => [{ label: "Show Subtasks", run: C.expandAll }, { label: "Hide Subtasks", run: C.collapseAll }, "-", ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map(n => ({ label: `Level ${n}`, run: () => C.outline(n) })), { label: "All Subtasks", run: () => setLevel(0) }];
const zoomMenu = (): Item[] => [
  ...([["Days", 40], ["Weeks", 14], ["Months", 4], ["Quarters", 1.6], ["Years", 0.5]] as [string, number][]).map(([l, z]) => ({ label: l, run: () => setZoom(z) })),
  "-", { label: "Zoom In", run: C.zoomIn }, { label: "Zoom Out", run: C.zoomOut }, { label: "Entire Project", run: C.fit },
];
/** Report › Copy Picture: the task sheet and Gantt as shown. */
const copyGantt = async () => {
  if (!["gantt", "tracking"].includes(view())) return toast("Copy Picture copies the Gantt chart: open the Gantt (or the Tracking Gantt) first. Each chart has its own Copy button.");
  const { ganttPicture } = await import("./gantt"), { copyCanvas } = await import("./picture");
  const cv = ganttPicture();
  if (cv) copyCanvas(cv, "The Gantt chart", cv.width / 2 / 96 * 2.54);
};
const exportMenu = (): Item[] => [["Workbook (.xlsx)", "xlsx"], ["OpenDocument spreadsheet (.ods)", "ods"], ["Project XML (.xml)", "xml"], ["XER (.xer)", "xer"], ["PMXML (.xml)", "pmxml"], ["MPX (.mpx)", "mpx"], ["CSV (.csv)", "csv"], ["Web page (.html)", "html"], ["iCalendar (.ics)", "ics"], ["JSON (.json)", "json"]].map(([l, k]) => ({ label: l, run: () => C.exportAs(k) }));
const baselineMenu = (): Item[] => [
  ...Array.from({ length: 11 }, (_, k) => ({ label: k ? `Baseline ${k}` : "Baseline", run: () => { setBaseline(k); setShowBase(true); }, on: baseline() === k && showBase() })),
  "-" as const,
  // Multiple Baselines Gantt: up to three more under each bar, each in its own colour.
  ...Array.from({ length: 11 }, (_, k) => k).filter(k => k !== baseline()).map(k => ({ label: `Also show ${k ? `Baseline ${k}` : "Baseline"}`, on: moreBls().includes(k),
    run: () => { const m = moreBls().includes(k) ? moreBls().filter(x => x !== k) : [...moreBls(), k].slice(-3); setMoreBls(m); setShowBase(true); } })),
];

/** Tell Me / command search (Ctrl+K, Alt+Q): the commands, every ribbon button, tick box and menu item (read from this
 *  file when the window is built), the sidebar's views, the filters and the "?" help cards, with words people also use. */
type Hit = { label: string; path: string; keys?: string; title: string; extra: string; run: () => void };
const TAB_NAMES: Record<string, string> = { task: "Home", schedule: "Schedule", progress: "Progress", resource: "Resource", report: "Report", project: "Project", view: "View", format: "Gantt Format", sheet: "Sheet Format", chart: "Chart Design", help: "Help" };
/** One line on each tab, shown as its tooltip with its KeyTip. */
const TAB_TIPS: Record<string, string> = {
  task: tl("The everyday task commands: new tasks, links, outline, task mode, constraints and progress"), schedule: tl("Paths, schedule checks, Global Change, Schedule Options, scenarios and critical chain"),
  progress: tl("Record progress: Update Project, the status date, reporting periods and baselines"), resource: tl("People, crews and equipment: the resource views, assignments and leveling"),
  report: tl("Dashboards, reports, S-curves, risk and delay, the portfolio, printing and export"), project: tl("The plan's information, calendars, custom fields, codes, linked plans and modules"),
  view: tl("Switch views, sort, filter and group the tasks, zoom the timescale, and the language"),
  format: tl("The look of the task sheet and the Gantt chart: font, alignment, bar and text styles, columns (opens the Gantt)"),
  help: tl("The guide, the tutorial, the glossary, shortcuts and updates"),
};
const tipKey = (t: string, k: string) => `${tx(t)} (Alt, ${k})`;
/** Runs a ribbon entry the way a click would: opens its tab, then clicks the button (or its menu item, or the tick box). */
const runRibbon = (tab: string, group: string, l: string, item: string, kind: string, sh = "") => {
  if (tab === "chart" && !chartCtl()) return toast("Chart Design works on a chart: select a chart on a sheet first.");
  if (sh && view() !== "sheets") C.view("sheets");
  if (tab === "format" || tab === "sheet") openCtx(tab); else setTab(tab);
  if (ribbonMin()) setPeek(true);
  setTimeout(() => {
    const groups = [...document.querySelectorAll<HTMLElement>(".ribbon .grp")].filter(g => g.querySelector(".cap")?.childNodes[0]?.textContent?.trim() === tx(group));
    const find = (g: HTMLElement) => kind === "c" ? [...g.querySelectorAll<HTMLElement>("label.chk")].find(x => x.textContent?.trim() === tx(l))
      : [...g.querySelectorAll<HTMLElement>(".rbw")].find(x => x.querySelector("span")?.textContent?.replace(/ ▾$/, "").trim() === tx(l));
    const g = groups.find(find), el = g && find(g);
    if (!g || !el) return toast(`${tx(l)} is on ${tx(TAB_NAMES[tab] ?? tab)} › ${tx(group)}.`, true);
    const fold = g.querySelector<HTMLElement>(".gfold");
    if (fold && getComputedStyle(fold).display !== "none") fold.click();
    el.classList.add("tmflash"); setTimeout(() => el.classList.remove("tmflash"), 1600);
    if (kind === "c") return el.querySelector("input")?.click();
    const btn = item ? (el.querySelector<HTMLElement>(".rb.bot, .sarr") ?? el.querySelector<HTMLElement>("button.rb")) : (el.querySelector<HTMLElement>(".rb.top") ?? el.querySelector<HTMLElement>("button.rb"));
    if (!btn || (btn as HTMLButtonElement).disabled) return toast(`${tx(l)} is not available here.`);
    btn.click();
    if (item) setTimeout(() => [...document.querySelectorAll<HTMLElement>(".menu button")].find(b => b.querySelector("span")?.textContent?.trim() === tx(item))?.click(), 30);
  }, 30);
};
const hits = (): Hit[] => {
  const cmds: Hit[] = ALL_CMDS.map(c => ({ label: c[0], path: "", keys: c[2], title: "", extra: "", run: c[1] }));
  const known = new Set(cmds.map(c => c.label.toLowerCase()));
  const rib: Hit[] = RIBBON.filter(e => !known.has((e[4] || e[2]).toLowerCase())).map(([tab, group, l, title, item, kind, sh]) => ({ label: item || l, path: [TAB_NAMES[tab] ?? tab, group, ...(item ? [l] : [])].map(x => tx(x)).join(" › "),
    keys: KEYS()[(item || l).toLowerCase()] || undefined, title, extra: "", run: () => runRibbon(tab, group, l, item, kind, sh) }));
  const sideHits: Hit[] = side().map(([v, , l]) => ({ label: l, path: tx("Sidebar"), title: "", extra: "view", run: () => C.view(v) }));
  const filters: Hit[] = fields().filters.filter(f => f.rules.length).map(f => ({ label: `${f.name} (filter)`, path: `${tx("View")} › ${tx("Data")} › ${tx("Filter")}`, title: "", extra: "filter", run: () => setFilter(f) }));
  const help: Hit[] = Object.entries(HELP).map(([k, h]) => ({ label: `${h.t} (help)`, path: tx("What Is This Tool?"), title: "", extra: `${h.what} ${tx(h.what)}`, run: () => helpCard(k) }));
  return [...cmds, ...rib, ...sideHits, ...filters, ...help];
};
/** The entries for query `q`, best first: the name begins with it, has it, has another word for it, then the path, tooltip or help text has it. */
export const tellMe = (q: string, all = hits()): Hit[] => {
  const s = q.trim().toLowerCase();
  if (!s) return all.slice(0, 14);
  const alt = SYNONYMS.filter(([ws]) => ws.some(w => s.includes(w) || (s.length >= 4 && w.startsWith(s)))).map(([, t]) => t).filter(t => t !== s);
  const score = (h: Hit) => {
    const n = `${h.label} ${tx(h.label)}`.toLowerCase(), more = `${h.path} ${h.title} ${tx(h.title)}`.toLowerCase(), x = h.extra.toLowerCase();
    const words = s.split(/\s+/);
    return n.startsWith(s) || tx(h.label).toLowerCase().startsWith(s) ? 0 : n.includes(s) ? 1 : alt.some(a => n.includes(a)) ? 2 : words.length > 1 && words.every(w => n.includes(w)) ? 2
      : more.includes(s) || alt.some(a => more.includes(a)) ? 3 : x.includes(s) || alt.some(a => x.includes(a)) ? 4 : 9;
  };
  const seen = new Set<string>();
  return all.map(h => [score(h), h] as const).filter(([k]) => k < 9).sort((a, b) => a[0] - b[0])
    .filter(([, h]) => { const k = `${h.label}|${h.path}`; if (seen.has(k)) return false; seen.add(k); return true; }).slice(0, 14).map(([, h]) => h);
};
export const palette = () => openDialog(() => {
  const [q, setQ] = createSignal(""), [k, setK] = createSignal(0);
  const all = hits(), list = createMemo(() => tellMe(q(), all));
  const go = (i: number) => { const c = list()[i]; if (c) { closeDialog(); setTimeout(() => c.run()); } else if (q().trim()) { closeDialog(); D.guide(); } };
  let input!: HTMLInputElement;
  onMount(() => input.focus());
  return (
    <div class="ov high" onMouseDown={e => e.target === e.currentTarget && closeDialog()}>
      <div class="pal">
        <input ref={input} placeholder="Tell me what you want to do" value={q()} onInput={e => { setQ(e.currentTarget.value); setK(0); }}
          onKeyDown={e => { if (e.key === "ArrowDown") { e.preventDefault(); setK(Math.min(list().length - 1, k() + 1)); } else if (e.key === "ArrowUp") { e.preventDefault(); setK(Math.max(0, k() - 1)); } else if (e.key === "Enter") { e.preventDefault(); go(k()); } else if (e.key === "Escape") closeDialog(); }} />
        <div class="pl"><For each={list()}>{(c, i) => <button classList={{ on: i() === k() }} title={c.title ? tx(c.title) : undefined} onMouseEnter={() => setK(i())} onClick={() => go(i())}><span>{tx(c.label)}{c.path && <small class="tmpath">{c.path}</small>}</span>{c.keys && <kbd>{c.keys}</kbd>}</button>}</For>
          <Show when={!list().length}><div class="tmnone">{`No command found for “${q().trim()}”.`} <button class="link" onClick={() => { closeDialog(); D.guide(); }}>Search the guide</button></div></Show></div>
      </div>
    </div>
  );
});

// Home serves the task sheet and the Sheets alike; leaving Sheets from its own tabs goes back to Home.
let lastView = "";
const followView = () => { if (tab() === "chart" && !chartCtl()) setTab(view() === "sheets" ? "sheet" : "task"); const v = view(); if (v === lastView) return; const was = lastView; lastView = v; if (v === "sheets" && tab() === "format") setTab("sheet"); else if (was === "sheets" && tab() === "sheet") setTab("task"); };
/** The contextual tabs are always there; opening one takes you to the view it works on. */
const openCtx = (k: "format" | "sheet") => { if (k === "sheet" && view() !== "sheets") { C.view("sheets"); toast("Sheet Tools work on the Sheets: opened Sheets.", true); } else if (k === "format" && view() === "sheets") { C.view("gantt"); toast("Gantt Chart Tools work on the Gantt chart: opened the Gantt.", true); } setTab(k); };
/** The ribbon can be collapsed to its tab names (Ctrl+F1, double-click a tab, or ⌃ at the right) to give the
 *  views more room on a small screen; a tab clicked then shows the ribbon over the view until you click
 *  a command or elsewhere. Kept between sessions. */
export const [ribbonMin, setRibbonMin] = kept("ribbon-min", false);
const [peek, setPeek] = createSignal(false);
export const toggleRibbon = () => { setPeek(false); setRibbonMin(!ribbonMin()); };
const tabBtn = (e: Event) => !!(e.target as Element).closest("button:not(.file):not(.ribmin)");
export const TitleBar = (p: { update: string | null }) => (void createEffect(followView),
  <header class="top">
    <div class="bar">
      <div class="qat">
        <img src="logo.svg" alt="" class="logo" />
        <button class="asw" classList={{ on: !!opts().autoSave }} title={opts().autoSave ? "AutoSave is on: each open plan with a file is saved to it shortly after a change. Click to turn it off." : "AutoSave is off. Click to save each open plan with a file to it shortly after every change."}
          onClick={async () => { const o = { ...opts(), autoSave: !opts().autoSave }; if (await call("set_options", { opts: o })) { setOpts(o); toast(o.autoSave ? "AutoSave on: open plans with a file are saved to it shortly after each change." : "AutoSave off.", true); } }}><span class="k">AutoSave</span><span class="sw"><i /></span></button>
        <button title="Save (Ctrl+S)" onClick={() => C.save()}><Icon n="save" /></button>
        <button title="Save All: every open plan with unsaved changes (Ctrl+Alt+S)" onClick={() => C.saveAll()}><Icon n="saveall" /></button>
        <button title={out()?.undo_names?.[0] ? `Undo: ${tx(out()!.undo_names![0])} (Ctrl+Z)` : "Undo (Ctrl+Z)"} disabled={!out()?.undo} onClick={C.undo}><Icon n="undo" /></button>
        <button class="qdd" title="Undo several steps" disabled={!out()?.undo} onClick={e => histMenu(e, false)}>▾</button>
        <button title={out()?.redo_names?.[0] ? `Redo: ${tx(out()!.redo_names![0])} (Ctrl+Y)` : "Redo (Ctrl+Y)"} disabled={!out()?.redo} onClick={C.redo}><Icon n="redo" /></button>
        <button class="qdd" title="Redo several steps" disabled={!out()?.redo} onClick={e => histMenu(e, true)}>▾</button>
        <button title="Print (Ctrl+P)" onClick={C.print}><Icon n="print" /></button>
      </div>
      <div class="title">{out() ? `${out()!.project.name}${out()!.dirty ? " •" : ""} — Datum Plan` : "Datum Plan"}</div>
      <button class="search" onClick={palette} title="Tell me what you want to do (Alt+Q)"><Icon n="search" /><span>Tell me what you want to do</span><kbd>Ctrl+K</kbd></button>
      <Show when={p.update}><button class="upd" onClick={() => setBackstage("about")}>Update {p.update} available</button></Show>
      <button class="theme" title="Theme: Auto follows Windows" onClick={() => setTheme(theme() === "auto" ? "light" : theme() === "light" ? "dark" : "auto")}>Theme · {tx({ auto: tl("auto"), light: tl("light"), dark: tl("dark") }[theme()])}</button>
    </div>
    <nav class="tabs" onClick={e => { if (ribbonMin() && tabBtn(e)) setPeek(true); }} onDblClick={e => { if (tabBtn(e)) toggleRibbon(); }}>
      <button class="file" data-kt="F" title={tipKey(tl("Open, save, print, share and the options"), "F")} onClick={() => setBackstage("home")}>File</button>
      <For each={[["task", "Home"], ["schedule", "Schedule"], ["progress", "Progress"], ["resource", "Resource"], ["report", "Report"], ["project", "Project"], ["view", "View"], ["format", "Gantt Format"], ["sheet", "Sheet Format"], ["chart", "Chart Design"], ["help", "Help"]]}>{([k, l]) =>
        k === "chart" ? <Show when={chartCtl() && view() === "sheets"}><div class="ctxgrp chartctx"><small>Chart Tools</small><button classList={{ on: tab() === "chart" }} data-kt={TAB_KEYS.chart} title="Elements, layouts, colours, styles, data and type of the selected chart" onClick={() => setTab("chart")}>{tx(l)}</button></div></Show>
        : k === "sheet" ? <div class="ctxgrp sheetctx"><small>Sheet Tools</small><button classList={{ on: tab() === "sheet" }} data-kt={TAB_KEYS.sheet} title="Formatting, page setup and printing of the sheets (opens Sheets)" onClick={() => openCtx("sheet")}>{tx(l)}</button></div>
          : k === "format" ? <Show when={view() !== "sheets"}><div class="ctxgrp"><small>Gantt Chart Tools</small><button classList={{ on: tab() === k }} data-kt={TAB_KEYS.format} title={tipKey(TAB_TIPS.format, TAB_KEYS.format)} onClick={() => openCtx("format")}>{tx(l)}</button></div></Show>
          : <button classList={{ on: tab() === k }} data-kt={TAB_KEYS[k]} title={tipKey(TAB_TIPS[k], TAB_KEYS[k])} onClick={() => setTab(k)}>{tx(l)}</button>}</For>
      <button class="ribmin" title={ribbonMin() ? "Pin the ribbon (Ctrl+F1)" : "Collapse the ribbon to its tab names, for more room (Ctrl+F1)"} onClick={toggleRibbon}><svg viewBox="0 0 12 12" width="12" height="12"><path d={ribbonMin() ? "M2 4.5 6 8.5 10 4.5" : "M2 7.5 6 3.5 10 7.5"} fill="none" stroke="currentColor" stroke-width="1.8" /></svg></button>
    </nav>
    <KeyTips />
  </header>
);

/** Fits the ribbon to the window instead of scrolling sideways: tighter spacing, then groups folded from the right. */
const fitRibbon = (el: HTMLElement) => {
  // Tighten everything first, then fold groups from the right: small-button labels, then big-button labels.
  const fit = () => {
    const gs = [...el.querySelectorAll<HTMLElement>(":scope > .grp")];
    el.dataset.fit = "0"; gs.forEach(g => delete g.dataset.fit);
    const over = () => el.scrollWidth > el.clientWidth + 1;
    if (!over()) return;
    el.dataset.fit = "1";
    if (!over()) return;
    // Then narrower large buttons and group margins (a 1280-px screen keeps every group open).
    el.dataset.fit = "2";
    // Whole groups fold from the right into a button with the group's name, its commands named
    // below it (never a row of icons without names).
    for (let i = gs.length - 1; i >= 0 && over(); i--) gs[i].dataset.fit = "4";
  };
  new ResizeObserver(fit).observe(el);
  new MutationObserver(() => requestAnimationFrame(fit)).observe(el, { childList: true, subtree: false });
};
/** The cell style gallery: every style drawn as it looks, in sections, under the button. */
const styleGallery = (e: MouseEvent, apply: (st: string) => void) => {
  const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
  openDialog(() => {
    let el!: HTMLDivElement;
    const key = (k: KeyboardEvent) => { if (k.key === "Escape") { k.stopPropagation(); closeDialog(); } };
    onMount(() => { document.addEventListener("keydown", key, true); const r = el.getBoundingClientRect(); if (r.right > innerWidth - 4) el.style.left = `${Math.max(4, innerWidth - r.width - 4)}px`; });
    onCleanup(() => document.removeEventListener("keydown", key, true));
    return (
      <div class="cpov" onMouseDown={ev => ev.target === ev.currentTarget && closeDialog()}>
        <div class="sgal" ref={el} style={{ left: `${b.left}px`, top: `${b.bottom + 2}px` }}>
          <For each={STYLE_SECTIONS}>{([title, list]) => <section><small>{tx(title)}</small><div>
            <For each={list}>{([l, st]) => <button class="cst" style={F.css(st)} title={tx(l)} onClick={() => { closeDialog(); apply(st); }}>{tx(l)}</button>}</For></div></section>}</For>
          <section><small>Numbers</small><div>
            <For each={[["Comma", "#,##0.00"], ["Whole", "#,##0"], ["Currency", "money"], ["Percent", '0"%"'], ["Date", "date"]]}>{([l, f]) => <button class="cst num" onClick={() => { closeDialog(); sheetApi()?.setFmt(f); }}>{tx(l)}</button>}</For></div></section>
        </div>
      </div>
    );
  });
};
/** Brings a workbook's sheets in as tabs (one step to undo). */
export const importWorkbook = async () => {
  const r = await call<[Out, string[]]>("import_workbook");
  if (r) { setOut(r[0]); const sh = P().sheets; setSheetK(Math.max(0, sh.length - r[1].length)); toast(`Brought in ${r[1].length} sheet${r[1].length > 1 ? "s" : ""} from the workbook: ${r[1].join(", ")}.`, true); }
};
/** Saves the plan's sheets as a workbook to share. */
export const exportSheets = async () => { const p = await call<string | null>("export_sheets"); if (p) toast(`Saved ${p}`, true); };
/** Sheet Tools › Format, first part: everything for the cells of a sheet. */
/** Task tools act on the Gantt; from another view they open it first and say so. */
const onGantt = (f: () => unknown) => { if (["gantt", "tracking"].includes(view())) return f(); C.view("gantt"); toast("Task tools work on the Gantt: opened the Gantt.", true); };
/** Home on the task sheet: the clipboard and the scheduling verbs, large and named. Each command lives on one tab only. */
const TaskHome = () => {
  const g = (f: () => unknown) => () => onGantt(f);
  const ctype = (t: string) => act({ Batch: C.ids().map(uid => ({ Set: { uid, field: "ctype", value: t } })) });
  return <>
    <G l="Clipboard" h="clipboard"><B big i="paste" l="Paste" run={() => C.paste()} dd={e => openMenu(e, [{ label: "Paste", icon: "paste", run: () => C.paste(), keys: "Ctrl+V" }, { label: "Paste Special…", icon: "paste", run: () => D.pasteSpecial(), keys: "Ctrl+Alt+V" }, "-", { label: "Paste Values", run: () => F.target()?.paste?.("values", false) }, { label: "Paste Formatting", icon: "paint", run: () => F.target()?.paste?.("formats", false) }])} />
      <S><B i="cut" l="Cut" run={() => C.cut()} /><B i="copy" l="Copy" run={() => C.copy()} /><B i="paint" l="Format Painter" run={F.paint} on={F.painter() !== null} /></S></G>
    <G l="Tasks" h="insert"><B big i="task" l="New Task" run={g(() => C.newTask())} dd={e => openMenu(e, [{ label: "Task", run: g(() => C.newTask()) }, { label: "Summary Task", run: g(C.summary) }, { label: "Milestone", run: g(() => C.newTask(true)) }, { label: "Recurring Task…", icon: "repeat", run: g(C.recurring) }])} />
      <S><B i="proj" l="Summary" run={g(C.summary)} /><B i="ms" l="Milestone" run={g(() => C.newTask(true))} /><B i="del" l="Delete" run={g(C.del)} /></S></G>
    <G l="Links" h="links"><S><B i="link" l="Link Tasks" run={g(C.link)} /><B i="unlink" l="Unlink" run={g(C.unlink)} /></S></G>
    <G l="Outline" h="outline"><S><B i="outdent" l="Outdent" run={g(C.outdent)} /><B i="indent" l="Indent" run={g(C.indent)} /><B i="list" l="Outline Level" dd={e => openMenu(e, outlineMenu())} /></S></G>
    <G l="Scheduling" h="tasks"><S><B i="manual" l="Manually Schedule" run={g(() => C.mode(true))} /><B i="auto" l="Auto Schedule" run={g(() => C.mode(false))} />
      <B i="cons" l="Constraint" dd={e => openMenu(e, [{ label: "As Soon As Possible", run: g(() => ctype("As Soon As Possible")) }, { label: "As Late As Possible", run: g(() => ctype("As Late As Possible")) }, "-", { label: "Constraint with a Date…", run: g(() => C.infoTab("general")) }])} /></S></G>
    <G l="Properties" h="properties"><B big i="info" l="Information" run={g(C.info)} /><S><B i="note" l="Notes" run={g(C.notes)} /></S></G>
    <G l="Progress" h="sched"><S><div class="pcts"><For each={[0, 25, 50, 75, 100]}>{v => <button class="rb" title={`${v}% complete`} onClick={g(() => C.pct(v))}><Icon n="pct" /><span>{v}%</span></button>}</For></div>
      <B i="track" l="Mark on Track" title="Records progress as planned up to the status date on the selected tasks and clears their Expected Finish. Without a status date, set it first in Progress › Update Period." run={g(C.onTrack)} /></S></G>
    <G l="Paths" h="paths"><B big i="crit" l="Critical Path" on={critHi()} title={critHi() ? "On: critical tasks show in red in the task sheet and the Gantt, with every task still listed. Click to turn it off. (View › Filter › Critical lists only them.)" : "Highlight the critical path: critical tasks show in red in the task sheet and the Gantt, with every task still listed. (View › Filter › Critical lists only them.)"} run={() => { const on = !critHi(); setCritHi(on); if (on) setShowCrit(true); }} /></G>
    <G l="Editing" h="editing"><S><B i="find" l="Find" dd={e => openMenu(e, [{ label: "Find…", keys: "Ctrl+F", run: () => findApi.open?.() }, { label: "Replace…", keys: "Ctrl+H", run: () => findApi.replace?.() }, { label: "Go To…", keys: "Ctrl+G", run: () => findApi.goTo?.() }, { label: "Find a Task or Command…", keys: "Ctrl+K", run: palette }])} />
      <B i="spell" l="Spelling" run={() => import("./spell").then(m => m.spelling())} title="Check the spelling of task names, notes and sheet text (F7)" />
      <B i="ai" l="AI Link" on={aiOn()} run={() => aiLink()} title={aiOn() ? "AI Link is on: your AI assistant can work on the plan you have open. Click to set up or turn off." : "Let an AI assistant on this computer (Claude Desktop) read and change the plan you have open"} /></S></G>
  </>;
};
const SheetCells = () => {
  const A = () => sheetApi(), run = (n: string) => (e?: MouseEvent) => A()?.[n]?.(e);
  return <>
    <G l="Lines" h="sheetalign"><B big i="bd-bottom" l="Borders" run={() => A()?.border("bottom")} dd={e => openMenu(e, (A()?.borderItems() ?? []) as Item[])} title="Bottom border (the arrow: every border, line colour and style)" />
      <S><B i="bd-all" l="All Borders" run={() => A()?.border("all")} /><B i="bd-outside" l="Outside" run={() => A()?.border("outside")} /><B i="bd-none" l="No Border" run={() => A()?.border("none")} /></S></G>
    <G l="Number" h="sheetnumber"><div class="fontg">
      <div><button class="rb numfmt" title="Number format" onClick={e => openMenu(e, (A()?.fmtItems() ?? []) as Item[])}>{(A()?.fmtLabel() as string) ?? "General"} ▾</button></div>
      <div><button class="rb fb" title="Currency" onClick={() => A()?.setFmt("money")}>$</button><button class="rb fb" title="Percent Style (0.28 → 28%, as in a spreadsheet; type 28% to enter one)" onClick={() => A()?.setFmt("0%")}>%</button><button class="rb fb" title="Comma Style (1,234.50)" onClick={() => A()?.setFmt("#,##0.00")}>,</button>
        <button class="rb fb" title="Increase Decimal" onClick={() => A()?.moreDecimals(1)}>.0+</button><button class="rb fb" title="Decrease Decimal" onClick={() => A()?.moreDecimals(-1)}>.0−</button></div></div></G>
    <G l="Look" h="sheetstyles"><B big i="cond" l="Conditional" title="Conditional formatting: colour cells by their values, data bars, colour scales, icon sets, date bars" dd={e => A()?.condMenu(e)} /><B big i="style" l="Cell Styles" title="Cell Styles: the whole gallery" dd={e => styleGallery(e, st => A()?.cellStyle(st))} /></G>
    <G l="Rows & Columns" h="sheetcells"><S><B i="task" l="Insert" dd={e => openMenu(e, [{ label: "Insert Cells…", keys: "Ctrl++", run: () => A()?.shiftDlg(false) }, { label: "Insert Rows Above", run: () => A()?.insertCells(false, false) }, { label: "Insert Columns Left", run: () => A()?.insertCells(false, true) }, "-", { label: "Insert Sheet", run: run("addSheet") }])} />
      <B i="del" l="Delete" dd={e => openMenu(e, [{ label: "Delete Cells…", keys: "Ctrl+-", run: () => A()?.shiftDlg(true) }, { label: "Delete Rows", run: () => A()?.insertCells(true, false) }, { label: "Delete Columns", run: () => A()?.insertCells(true, true) }, "-", { label: "Delete Sheet", run: run("del") }])} />
      <B i="rowh" l="Size" dd={e => openMenu(e, [{ label: "Format Cells…", keys: "Ctrl+1", run: () => A()?.formatCells() }, "-", { label: "Row Height…", run: run("rowHeight") }, { label: "AutoFit Row Height", run: run("autofitRows") }, { label: "Column Width…", run: run("colWidth") }, { label: "AutoFit Column Width", run: run("autofitCols") }, "-",
        { label: "Hide Rows", run: () => A()?.hideLines(false, true) }, { label: "Hide Columns", run: () => A()?.hideLines(true, true) }, { label: "Unhide Rows", run: () => A()?.hideLines(false, false) }, { label: "Unhide Columns", run: () => A()?.hideLines(true, false) },
        { label: "Unhide All Rows and Columns", run: () => A()?.unhideAll() }, "-", { label: "Group", sub: groupItems(A() as unknown as ReturnType<typeof visApi> | undefined) }, { label: "Checkbox", run: run("checkboxes") }, "-", { label: "Rename Sheet", run: run("rename") }, { label: "Move or Copy Sheet…", run: run("moveCopy") }, { label: "Tab Color, Hide and Unhide", run: run("tabMenu") }])} /></S></G>
    <G l="Data" h="sheetdata"><S><B i="filter" l="Filter" on={!!A()?.filtering()} run={run("toggleFilter")} dd={e => openMenu(e, [{ label: A()?.filtering() ? "Remove Filter" : "Filter", keys: "Ctrl+Shift+L", run: run("toggleFilter") }, { label: "Filter by Selected Cell's Value", run: run("filterByValue") }, { label: "Clear Filter", off: !A()?.filtering(), run: run("clearFilter") }, "-", { label: "Custom Sort…", run: run("customSort") }, { label: "Remove Duplicates…", run: run("dedupe") }])} />
      <B i="list" l="Validation" title="Data validation: a drop-down list, or whole numbers, decimals, dates, times or a text length within bounds" run={run("editList")} dd={e => openMenu(e, [{ label: "Data Validation…", run: run("editList") }, "-", { label: "Circle Invalid Data", run: run("circle") }, { label: "Clear Validation Circles", off: !A()?.circling(), run: run("clearCircles") }])} />
      <B i="note" l="Note" title="A note on the cell (Shift+F2)" run={run("editNote")} dd={e => openMenu(e, [{ label: "New or Edit Note…", keys: "Shift+F2", run: run("editNote") }, { label: "Delete Notes", run: run("deleteNotes") }])} /></S>
      <S><B i="fields" l="Names" title="Defined names: call a range, a value or a formula by name in any sheet's formulas" run={run("nameManager")} dd={e => openMenu(e, [{ label: "Define Name…", run: run("defineName") }, { label: "Name Manager…", run: run("nameManager") }])} />
        <B i="path" l="Auditing" title="Formula auditing: trace the cells a formula reads or the formulas that read a cell, with arrows; show the formulas" dd={e => openMenu(e, [{ label: "Trace Precedents", run: run("tracePrecedents") }, { label: "Trace Dependents", run: run("traceDependents") }, { label: "Remove Arrows", off: !A()?.arrowsOn(), run: run("removeArrows") }, "-", { label: "Show Formulas", keys: "Ctrl+`", on: !!A()?.formulasShown(), run: run("showFormulas") }])} /></S></G>
    <G l="Insert" h="sheets"><S><B i="chart" l="Chart" title="A chart of the selected cells (a column of labels or dates and columns of numbers with their headings): column, bar, line, area, scatter, pie; then Format Chart for every detail" run={() => A()?.chart("column")} dd={e => openMenu(e, ([["column", "Column"], ["bar", "Bar"], ["line", "Line"], ["area", "Area"], ["scatter", "Scatter (X Y)"], ["pie", "Pie"], ["doughnut", "Doughnut"], ["waterfall", "Waterfall"], ["pareto", "Pareto"], ["histogram", "Histogram"], ["box", "Box and Whisker"], ["funnel", "Funnel"], ["treemap", "Treemap"]] as [string, string][]).map(([k, l]) => ({ label: l, run: () => A()?.chart(k) } as Item)).concat(["-", { label: "Sparklines", sub: [{ label: "Line", run: () => A()?.sparklines("line") }, { label: "Column", run: () => A()?.sparklines("column") }, { label: "Win/Loss", run: () => A()?.sparklines("winloss") }, "-", { label: "Clear Sparklines", run: run("clearSparks") }] } as Item]))} /><B i="image" l="Picture" dd={run("picture")} title="Place a logo or picture from the plan's library on the selected cell" /><B i="link" l="Link…" title="A web or mail link in the cell (Ctrl+K); Ctrl+click opens it" run={run("editLink")} /></S><S><B i="fx" l="Function" run={run("insertFn")} /><B i="table" l="Plan Data" title="A live list from the plan at the selected cell (the arrow: ready-made lists)" run={run("planData")} dd={e => openMenu(e, (A()?.planItems() ?? []) as Item[])} /><B i="import" l="Workbook…" title="Bring the sheets of a workbook (.xlsx, .xls, .ods) in as sheet tabs: values, formulas, formats, styles, merged cells, sizes, pictures" run={importWorkbook} /></S></G>
  </>;
};
/** Home while Sheets is open: a spreadsheet's own Home (no task commands; nothing here leaves Sheets). */
const SheetHome = () => {
  const A = () => sheetApi(), s = () => F.current(), run = (n: string) => (e?: MouseEvent) => A()?.[n]?.(e);
  const AL = (p: { k: "a" | "v"; v: string; i: string; t: string }) => <button class="rb fb" classList={{ on: (s()[p.k] || "") === p.v }} title={p.t} onClick={() => F.setProp(p.k, p.v || undefined)}><Icon n={p.i} /></button>;
  return <>
    <G l="Clipboard" h="clipboard"><B big i="paste" l="Paste" run={() => A()?.paste()} dd={e => openMenu(e, [{ label: "Paste", icon: "paste", run: () => A()?.paste(), keys: "Ctrl+V" }, { label: "Paste Special…", icon: "paste", run: () => D.pasteSpecial(), keys: "Ctrl+Alt+V" }, "-", { label: "Paste Values", run: () => F.target()?.paste?.("values", false) }, { label: "Paste Formatting", icon: "paint", run: () => F.target()?.paste?.("formats", false) }, { label: "Transpose", run: () => F.target()?.paste?.("all", true) }])} />
      <S><B i="cut" l="Cut" run={() => A()?.cut()} /><B i="copy" l="Copy" run={() => A()?.copy()} /><B i="paint" l="Format Painter" run={F.paint} on={F.painter() !== null} /></S></G>
    <Font noAlign />
    <G l="Alignment" h="alignment"><div class="fontg">
      <div><AL k="v" v="t" i="vt" t="Top Align" /><AL k="v" v="" i="vm" t="Middle Align" /><AL k="v" v="b" i="vb" t="Bottom Align" /><span class="vsep" />
        <button class="rb fb" title="Decrease Indent" onClick={() => F.setProp("x", Math.max(0, (s().x || 0) - 1) || undefined)}><Icon n="outdent" /></button><button class="rb fb" title="Increase Indent" onClick={() => F.setProp("x", Math.min(15, (s().x || 0) + 1))}><Icon n="indent" /></button></div>
      <div><AL k="a" v="l" i="al" t="Align Left" /><AL k="a" v="c" i="ac" t="Center" /><AL k="a" v="r" i="ar" t="Align Right" /><span class="vsep" />
        <button class="rb fb" title="Clear Formatting" onClick={F.clearFmt}><Icon n="clear" /></button></div></div>
      <S><B i="wrap" l="Wrap Text" on={!!s().w} run={() => F.setProp("w", !s().w || undefined)} />
        <B i={A()?.merged() ? "unmerge" : "merge"} l={A()?.merged() ? "Unmerge Cells" : "Merge & Center"} run={() => A()?.merge(A()?.merged() ? "unmerge" : "center")} dd={e => openMenu(e, [{ label: "Merge & Center", icon: "merge", run: () => A()?.merge("center") }, { label: "Merge Across", icon: "mergeacross", run: () => A()?.merge("across") }, { label: "Merge Cells", icon: "merge", run: () => A()?.merge("cells") }, { label: "Unmerge Cells", icon: "unmerge", run: () => A()?.merge("unmerge") }])} /></S></G>
    <G l="Number" h="sheetnumber"><div class="fontg">
      <div><button class="rb numfmt" title="Number format" onClick={e => openMenu(e, (A()?.fmtItems() ?? []) as Item[])}>{(A()?.fmtLabel() as string) ?? "General"} ▾</button></div>
      <div><button class="rb fb" title="Currency" onClick={() => A()?.setFmt("money")}>$</button><button class="rb fb" title="Percent Style (0.28 → 28%, as in a spreadsheet; type 28% to enter one)" onClick={() => A()?.setFmt("0%")}>%</button><button class="rb fb" title="Comma Style (1,234.50)" onClick={() => A()?.setFmt("#,##0.00")}>,</button>
        <button class="rb fb" title="Increase Decimal" onClick={() => A()?.moreDecimals(1)}>.0+</button><button class="rb fb" title="Decrease Decimal" onClick={() => A()?.moreDecimals(-1)}>.0−</button></div></div></G>
    <G l="Styles" h="sheetstyles"><S><B i="cond" l="Conditional Formatting" title="Conditional formatting: colour cells by their values, data bars, colour scales, icon sets, date bars" dd={e => A()?.condMenu(e)} /><B i="table" l="Format as Table" title="Headings in the accent, banded rows, filter buttons and a total row; the table grows as you type under it" dd={e => A()?.tableMenu(e)} /><B i="style" l="Cell Styles" title="Cell Styles: the whole gallery" dd={e => styleGallery(e, st => A()?.cellStyle(st))} /></S></G>
    <G l="Cells" h="sheetcells"><S><B i="task" l="Insert" dd={e => openMenu(e, [{ label: "Insert Cells…", keys: "Ctrl++", run: () => A()?.shiftDlg(false) }, { label: "Insert Rows Above", run: () => A()?.insertCells(false, false) }, { label: "Insert Columns Left", run: () => A()?.insertCells(false, true) }, "-", { label: "Insert Sheet", run: run("addSheet") }])} />
      <B i="del" l="Delete" dd={e => openMenu(e, [{ label: "Delete Cells…", keys: "Ctrl+-", run: () => A()?.shiftDlg(true) }, { label: "Delete Rows", run: () => A()?.insertCells(true, false) }, { label: "Delete Columns", run: () => A()?.insertCells(true, true) }, "-", { label: "Delete Sheet", run: run("del") }])} />
      <B i="rowh" l="Format" dd={e => openMenu(e, [{ label: "Format Cells…", keys: "Ctrl+1", run: () => A()?.formatCells() }, "-", { label: "Row Height…", run: run("rowHeight") }, { label: "AutoFit Row Height", run: run("autofitRows") }, { label: "Column Width…", run: run("colWidth") }, { label: "AutoFit Column Width", run: run("autofitCols") }, "-",
        { label: "Hide Rows", run: () => A()?.hideLines(false, true) }, { label: "Hide Columns", run: () => A()?.hideLines(true, true) }, { label: "Unhide All Rows and Columns", run: () => A()?.unhideAll() }, "-", { label: "Rename Sheet", run: run("rename") }, { label: "Move or Copy Sheet…", run: run("moveCopy") }, { label: "Tab Color, Hide and Unhide", run: run("tabMenu") }])} /></S></G>
    <G l="Editing" h="editing"><S><B i="sum" l="AutoSum" title="AutoSum (Alt+=): add up the numbers above (the arrow: Average, Count, Max, Min)" run={() => A()?.autoSum("SUM")} dd={e => openMenu(e, (A()?.sumItems() ?? []) as Item[])} />
        <B i="filldown" l="Fill" dd={e => openMenu(e, [{ label: "Down", keys: "Ctrl+D", run: () => A()?.fillDown() }, { label: "Right", keys: "Ctrl+R", run: run("fillRight") }, { label: "Series…", run: run("fillSeries") }])} />
        <B i="clear" l="Clear" dd={e => openMenu(e, [{ label: "Clear All", run: () => A()?.clearKind("all") }, { label: "Clear Formats", run: () => A()?.clearKind("formats") }, { label: "Clear Contents", keys: "Delete", run: () => A()?.clearKind("contents") }])} /></S>
      <S><B i="az" l="Sort & Filter" dd={e => openMenu(e, [{ label: "Sort A to Z", run: () => A()?.sortRows(true) }, { label: "Sort Z to A", run: () => A()?.sortRows(false) }, { label: "Custom Sort…", run: run("customSort") }, "-", { label: "Filter", keys: "Ctrl+Shift+L", on: !!A()?.filtering(), run: run("toggleFilter") }, { label: "Clear Filter", off: !A()?.filtering(), run: run("clearFilter") }])} />
        <B i="find" l="Find" dd={e => openMenu(e, [{ label: "Find…", keys: "Ctrl+F", run: () => A()?.find() }, { label: "Replace…", keys: "Ctrl+H", run: () => A()?.replace() }, { label: "Go To…", keys: "Ctrl+G", run: run("goTo") }])} /></S></G>
    <G l="Plan" h="sheets"><B big i="table" l="Plan Data" title="A live list from the plan at the selected cell (the picture: choose the table, columns and rows; the arrow: ready-made lists)" run={run("planData")} dd={e => openMenu(e, (A()?.planItems() ?? []) as Item[])} /></G>
  </>;
};
/** Chart Tools › Chart Design: for the chart selected on a sheet. */
const ChartDesign = () => {
  const t = () => chartCtl()!, ok = () => !!chartCtl();
  const sw = () => { const c = t(); if (!c.a1 || !c.parse) return; const n = switchRowCol(c.c, c.a1, c.parse); if (n) c.set(n); else toast("Switch Row/Column needs series that each read one column (or one row) of cells, side by side, over the same rows. Select Data shows each series' cells.", false); };
  return <Show when={ok()}>
    <G l="Chart Layouts" h="sheets"><B big i="elements" l="Add Chart Element" dd={e => elementMenu(e, t())} title="Axes, axis titles, chart title, data labels, gridlines, legend and trendlines" /><B big i="qlayout" l="Quick Layout" dd={e => quickLayout(e, t())} title="Where the title, legend, labels and axis titles go, in one click" /></G>
    <G l="Chart Styles" h="sheets"><B big i="palette" l="Change Colours" dd={e => changeColours(e, chartCtl)} title="Colour sets for the series" />
      <div class="chribgal"><For each={CSTYLES.slice(0, 5)}>{([l, f]) => <button title={l} onClick={() => t().set(f(t().c))}>{(() => <Thumb c={f(t().c)} d={t().d} w={66} h={44} />) as unknown as JSX.Element}</button>}</For>
        <button class="more" title="More styles" onClick={e => moreStyles(e, chartCtl)}>▾</button></div></G>
    <G l="Data" h="sheets"><B big i="switchrc" l="Switch Row/Column" run={sw} title="Series become categories and categories series" /><B big i="seldata" l="Select Data" run={() => t().format("data")} title="The cells each series reads, its name, and the categories" /></G>
    <G l="Type" h="sheets"><B big i="ctype" l="Change Chart Type" run={() => changeType(t())} title="Every chart type with a preview, and Combo for a type and axis per series" /><B big i="movechart" l="Move Chart" run={() => t().move?.()} title="Move the chart to a chart sheet of its own, or onto another sheet" /></G>
    <G l="Chart" h="sheets"><S><B i="fmtpane" l="Format Chart" run={() => t().format("")} /><B i="resetstyle" l="Reset to Match Style" run={() => t().set(plainLook(t().c))} /><B i="savepic" l="Save as Picture" dd={e => openMenu(e, [{ label: "PNG…", run: () => savePicture(t().c, t().d, t().c.title || "Chart", false) }, { label: "SVG…", run: () => savePicture(t().c, t().d, t().c.title || "Chart", true) }])} /></S></G>
  </Show>;
};
/** Sheet Tools › Format, second part: the page views, page setup and printing. Each sheet keeps its own page setup. */
const SheetPageTab = () => {
  const A = () => sheetApi(), pg = () => A()?.page() ?? {}, set = (x: Partial<SheetPage>) => A()?.setPage(x);
  const eff = () => sheetPage();
  const MARGINS: [string, number[]][] = [["Normal (19 mm, 18 mm sides)", [19, 18, 19, 18]], ["Narrow (13 mm)", [13, 6, 13, 6]], ["Wide (25 mm)", [25, 25, 25, 25]], ["None (5 mm)", [5, 5, 5, 5]]];
  return <>
    <G l="Views" h="sheetviews"><S><B i="vnormal" l="Normal" on={sheetMode() === "normal"} run={() => setSheetMode("normal")} /><B i="vlayout" l="Page Layout" on={sheetMode() === "layout"} run={() => setSheetMode("layout")} /><B i="vbreaks" l="Page Breaks" on={sheetMode() === "breaks"} run={() => setSheetMode("breaks")} /></S>
      <S><B i="fill" l={A()?.frozen() ? "Unfreeze Panes" : "Freeze Panes"} run={() => A()?.freeze()} /></S></G>
    <G l="Page Setup" h="sheetviews"><S><B i="pagesetup" l={`Size: ${eff()?.paper || P().ui?.page?.paper || "A4"}`} dd={e => openMenu(e, [{ label: "As the plan", on: !pg().paper, run: () => set({ paper: "" }) }, ...PAPERS.map(([n, w, h]) => ({ label: `${n} (${w} × ${h} mm)`, on: pg().paper === n, run: () => set({ paper: n }) }))])} />
      <B i="vlayout" l={pg().orient === "landscape" ? "Landscape" : pg().orient === "portrait" ? "Portrait" : "Orientation"} dd={e => openMenu(e, [{ label: "As the plan", on: !pg().orient, run: () => set({ orient: "" }) }, { label: "Portrait", on: pg().orient === "portrait", run: () => set({ orient: "portrait" }) }, { label: "Landscape", on: pg().orient === "landscape", run: () => set({ orient: "landscape" }) }])} />
      <B i="cols" l="Margins" dd={e => openMenu(e, [{ label: "As the plan", on: !pg().margins, run: () => set({ margins: null }) }, ...MARGINS.map(([l, m]) => ({ label: l, on: JSON.stringify(pg().margins) === JSON.stringify(m), run: () => set({ margins: m }) })), "-", { label: "Custom Margins…", run: async () => { const v = await askText("Margins", "Top, right, bottom, left (mm)", (pg().margins ?? [15, 12, 15, 12]).join(", ")); const m = v?.split(/[ ,;]+/).map(Number); if (m?.length === 4 && m.every(x => x >= 0 && x <= 100)) set({ margins: m }); } }])} /></S>
      <S><B i="table" l="Print Area" dd={e => openMenu(e, [{ label: "Set to the Selection", run: () => A()?.areaFromSel() }, { label: "Clear Print Area", off: !pg().area, run: () => set({ area: "" }) }, ...(pg().area ? ["-" as const, { label: `Now: ${pg().area}`, off: true }] : [])])} />
      <B i="repeat" l="Titles" title="Rows printed at the top of every page" dd={e => openMenu(e, [{ label: "Repeat the Selected Rows on Every Page", run: () => A()?.titlesFromSel() }, { label: "No Title Rows", off: !pg().titles, run: () => set({ titles: "" }) }, ...(pg().titles ? ["-" as const, { label: `Now: rows ${pg().titles}`, off: true }] : [])])} />
      <B i="vbreaks" l="Breaks" dd={e => openMenu(e, [{ label: "Insert Page Break", run: () => A()?.breakHere() }, { label: "New Page at This Row", run: () => A()?.breakHere("row") }, { label: "New Page at This Column", run: () => A()?.breakHere("col") }, { label: "Remove Page Break", run: () => A()?.unbreakHere() }, { label: "Reset All Page Breaks", off: !pg().breaks?.length && !pg().col_breaks?.length, run: () => set({ breaks: [], col_breaks: [] }) }])} /></S>
      <S>
      <B i="fit" l={`Width: ${pg().fit_w ? `${pg().fit_w} page${pg().fit_w! > 1 ? "s" : ""}` : "Automatic"}`} dd={e => openMenu(e, [{ label: "Automatic", on: !pg().fit_w, run: () => set({ fit_w: 0 }) }, ...[1, 2, 3, 4].map(n => ({ label: `${n} page${n > 1 ? "s" : ""}`, on: pg().fit_w === n, run: () => set({ fit_w: n }) }))])} />
      <B i="fit" l={`Height: ${pg().fit_h ? `${pg().fit_h} page${pg().fit_h! > 1 ? "s" : ""}` : "Automatic"}`} dd={e => openMenu(e, [{ label: "Automatic", on: !pg().fit_h, run: () => set({ fit_h: 0 }) }, ...[1, 2, 3, 4].map(n => ({ label: `${n} page${n > 1 ? "s" : ""}`, on: pg().fit_h === n, run: () => set({ fit_h: n }) }))])} />
      <B i="zin" l={`Scale: ${pg().scale || 100} %`} off={!!(pg().fit_w || pg().fit_h)} dd={e => openMenu(e, [50, 70, 80, 90, 100, 110, 125, 150].map(n => ({ label: `${n} %`, on: (pg().scale || 100) === n, run: () => set({ scale: n === 100 ? 0 : n }) })))} /></S></G>
    <G l="Print" h="report"><S><B i="grid" l="Print Options" title="What goes on the paper: header and footer, gridlines, row and column labels, centring" dd={e => openMenu(e, [{ label: "Header & Footer", on: !pg().no_hf, run: () => set({ no_hf: !pg().no_hf }) }, { label: "Gridlines", on: !!pg().grid, run: () => set({ grid: !pg().grid }) }, { label: "Row & Column Labels", on: !!pg().headings, run: () => set({ headings: !pg().headings }) }, { label: "Centre on Page", on: !!pg().center, run: () => set({ center: !pg().center }) }])} /><B i="print" l="Print Preview" run={C.print} /><B i="export" l="Save as Workbook" title="Save the sheets as a workbook (.xlsx) to share; formulas, formats, styles, merged cells, pictures and page setup go with them" run={exportSheets} /></S></G>
  </>;
};
const ribbonRef = (el: HTMLElement) => {
  fitRibbon(el);
  createEffect(() => { if (peek()) el.style.top = `${document.querySelector(".tabs")?.getBoundingClientRect().bottom ?? 0}px`; });
  document.addEventListener("mousedown", e => { if (peek() && !(e.target as Element).closest(".ribbon, .tabs, .menu, .cpov")) setPeek(false); }, true);
};
export const Ribbon = () => (
  <section class="ribbon" classList={{ min: ribbonMin(), peek: ribbonMin() && peek() }} ref={ribbonRef} onClick={e => { if (peek() && (e.target as Element).closest("button")) setPeek(false); }}>
    <Show when={tab() === "task"}><Show when={view() === "sheets"} fallback={<TaskHome />}><SheetHome /></Show></Show>
    <Show when={tab() === "schedule"}>
      <G l="Paths" h="paths"><S><B i="crit" l="Longest Path" run={() => setFilter(fields().filters.find(f => f.name === "Longest Path") ?? ALL)} /><B i="path" l="Task Path" on={pathOn()} run={() => setPathOn(!pathOn())} title="Task Path: select a task to colour what drives it (orange) and what it drives (purple), in the task sheet and the Gantt" /></S></G>
      <G l="Check" h="health"><B big i="v-checks" l="Check Schedule" run={() => C.view("checks")} /><S><B i="search" l="Inspect" run={() => D.inspect(C.ids()[0])} /><B i="v-checks" l="Quality Benchmark" run={() => import("./ledger").then(m => m.qualityBench())} /></S></G>
      <G l="Task Tools" h="change"><B big i="change" l="Global Change" run={C.globalChange} /><S><B i="split" l="Split" run={C.split} /><B i="inact" l="Inactivate" run={C.inactive} /><B i="repeat" l="Recurring" title="Insert a task that repeats every day, week or month" run={C.recurring} /></S><S><B i="up" l="Move Up" run={() => C.move(true)} /><B i="down" l="Move Down" run={() => C.move(false)} /><B i="tl" l="Add to Timeline" run={C.timeline} /></S></G>
      <G l="Options" h="change"><B big i="opts" l="Schedule Options" run={() => D.scheduleOptions()} /></G>
      <G l="Locations" h="lob"><S><B i="v-linear" l="Line of Balance" run={C.lob} /><B i="tree" l="Locations" run={C.locations} /><B i="grid" l="Takt Planner" run={C.takt} /></S><B big i="cube" l="4D Link" run={C.link4d} /></G>
      <G l="What-if" h="scenarios"><B big i="scenario" l="Scenarios" title="Copies of the plan to try another way of working: compare them with the plan and merge back what you keep" run={() => D.scenarios()} /></G>
      <G l="Critical Chain" h="ccpm"><B big i="risk" l="Critical Chain" title="Critical chain: focused durations, the chain over links and people, project and feeding buffers" run={() => import("./ccpm").then(m => m.criticalChain())} /><S><B i="v-buffers" l="Buffer Status" title="Update Buffer Status: take a reading of every buffer on the status date" off={!P().ccpm?.on} run={() => import("./ccpm").then(m => m.bufferStatus())} /><B i="ev" l="Fever Chart" title="The Buffers view: each buffer and the fever chart" run={() => C.view("ccpm")} /></S></G>
    </Show>
    <Show when={tab() === "progress"}>
      <G l="Update" h="update"><B big i="updper" l="Update Period" run={() => C.period()} /><B big i="v-tsheet" l="Timesheet" run={() => C.view("timesheet")} /><S><B i="updproj" l="Update Project" run={C.update} /><B i="tprog" l="Update Tasks" run={() => C.infoTab("status")} /><B i="import" l="From Spreadsheet" title="Update from Spreadsheet: bring in progress measured in a workbook (actual start, % complete, actual finish), matched to tasks by Activity ID" run={() => import("./progin").then(m => m.updateFromSheet())} /></S></G>
      <G l="Period" h="period"><B big i="v-update" l="Update Progress" run={() => C.view("update")} /><B big i="v-look" l="Look-ahead" run={() => C.view("lookahead")} /><S><B i="calendar2" l="Status Date" run={() => D.statusDate()} /><B i="lock" l="Keep Dates" on={D.keepMode() === "keep"} title={D.keepMode() === "keep" ? "Keep Dates on: unfinished work stays on its planned dates when the status date passes it (shown late). Click to see what would move, then switch." : "Keep Dates off: unfinished work moves after the status date (a forecast). Click to see what would move, then switch."} run={() => D.keepDates()} /><B i="periods" l="Reporting Periods" run={() => D.periodSettings()} /></S></G>
      <G l="Baselines" h="baselines"><B big i="base" l="Set Baseline" run={C.baseline} /><S><B i="report" l="Close Period" run={() => D.snapshot()} /><B i="list" l="Closed Periods" run={() => import("./ledger").then(m => m.closedPeriods())} /><B i="base" l="Show Baseline" dd={e => openMenu(e, baselineMenu())} on={showBase()} /><B i="clear" l="Clear Baseline" title="Clear Baseline: remove a baseline (or all of them) from the project or the selected tasks" run={C.clearBaseline} /></S><S><B i={P().baseline_unlocked ? "unlock" : "lock"} l={P().baseline_unlocked ? "Lock Baseline" : "Unlock Baseline"} on={!!P().baseline_unlocked} title={P().baseline_unlocked ? "The baseline dates can be typed in now. Lock them again (a plan always opens locked)." : "The baseline is locked. Unlock it to type new baseline start and finish dates in the task sheet; it locks again when the plan is next opened."} run={() => lockBaseline(!P().baseline_unlocked)} /></S></G>
      <G l="Measure" h="credit"><B big i="list" l="Rules of Credit" run={() => P2.rulesOfCredit()} /></G>
    </Show>
    <Show when={tab() === "resource"}>
      <G l="Resource Views" h="resviews"><B big i="v-res" l="Resource Sheet" run={() => C.view("ressheet")} dd={e => openMenu(e, viewMenu())} /><B big i="v-team" l="Team Planner" run={() => C.view("team")} /><S><B i="v-rusage" l="Resource Usage" run={() => C.view("resusage")} /><B i="load" l="Resource Graph" run={() => C.view("resgraph")} /><B i="folder" l="Resource Pool" run={() => import("./views").then(m => { m.setPortTab("pool"); C.view("portfolio"); })} /></S></G>
      <G l="Assignments" h="assignments"><B big i="res" l="Assign Resources" run={() => C.infoTab("res")} /><B big i="task" l="Add Resource" run={() => act({ ResInsert: { name: `Resource ${P().resources.length + 1}` } }).then(() => C.view("ressheet"))} /></G>
      <G l="Level" h="leveling"><B big i="level" l="Level All" run={() => C.level()} /><S><B i="level" l="Level Selection" run={() => C.level(false)} /><B i="del" l="Clear Leveling" run={C.clearLevel} /><B i="opts" l="Leveling Options" run={() => D.scheduleOptions(true)} /></S><B big i="trend" l="Optimise Resources" run={C.optimise} /></G>
    </Show>
    <Show when={tab() === "report"}>
      <G l="View Reports" h="reports"><B big i="v-dash" l="Dashboard" run={() => C.view("dashboard")} /><B big i="v-prog" l="Progress Report" run={() => C.view("progress")} /><B big i="v-scurve" l="S-Curves" run={() => C.view("scurve")} /><S><B i="v-mpower" l="Manpower" run={() => C.view("manpower")} /><B i="v-reports" l="Reports" run={() => C.view("reports")} /><B i="v-builder" l="Report Builder" run={() => C.view("builder")} /></S></G>
      <G l="Risk & Delay" h="health"><B big i="v-risks" l="Risks" run={() => C.view("risks")} /><B big i="v-simrisk" l="Schedule Risk" run={() => C.view("simrisk")} /><S><B i="v-delay" l="Delay Analysis" title="As-planned against as-built and windows between closed periods, on the data the plan holds" run={() => C.view("delay")} /><B i="trend" l="Milestone Trend" title="How each milestone\u2019s forecast finish moved from update to update (from the closed periods)" run={() => D.milestoneTrend()} /><B i="v-issues" l="Issues" run={() => C.view("issues")} /></S></G>
      <G l="Portfolio" h="portfolio"><B big i="v-portfolio" l="Portfolio" run={() => C.view("portfolio")} /><B big i="compare" l="Compare Projects" run={() => D.compare()} /><S><B i="import" l="Bring in a Revision" title="Bring in a revision of this plan (a vendor's, in any format Datum Plan reads): accept or reject each of its changes; protected dates stay unless you confirm" run={() => import("./revision").then(m => m.bringIn())} /></S></G>
      <G l="Cost" h="budget"><B big i="v-budget" l="Budget" run={() => C.view("budget")} /></G>
      <G l="Report Packs" h="packs"><B big i="v-packs" l="Report Packs" title="Report packs for each period: pick what goes in, then export it as a presentation (.pptx) or a document (.docx) in one click; ▾ lists the plan's packs" run={() => C.view("packs")} dd={e => import("./packs").then(m => openMenu(e, m.packMenu()))} /></G>
      <G l="Export" h="export"><B big i="print" l="Print / PDF" run={C.print} /><B big i="export" l="Export" dd={e => openMenu(e, exportMenu())} /><S><B i="pagesetup" l="Page Setup" run={C.pageSetup} /><B i="savepic" l="Copy Picture" title="Copy the task sheet and the Gantt chart as shown (the rows and dates in view), to paste into a document, slides or a workbook" run={copyGantt} /></S></G>
    </Show>
    <Show when={tab() === "project"}>
      <G l="Properties" h="project"><B big i="proj" l="Project Information" run={() => D.projectInfo()} /><B big i="setup" l="Project Setup" run={C.setup} on={view() === "setup"} /><S><B i="fields" l="Custom Fields" run={() => D.customFields()} /><B i="group" l="Activity Codes" run={() => D.activityCodes()} /><B i="calendar2" l="Change Working Time" run={() => D.calendars()} /></S><S><B i="image" l="Pictures" title="The plan's pictures: logos of the client, your company, vendors and sub-vendors" run={() => import("./pictures").then(m => m.pictureLibrary())} /></S></G>
      <G l="Linked Plans" h="linkedplans"><B big i="link" l="Link to Plan" title="Link the selected task to a task in another plan" run={() => linkSelected()} /><S><B i="list" l="Linked Plans" run={linkedPlans} /><B i="update" l="Update Links" run={() => updateLinks(true)} /><B i="proj" l="Subplans" title="The plans that make up this project: the master and its subplans" run={subplans} /></S><S><B i="dup" l="Apply Setup to Subplans" title="Give the subplans this master's details, logos, print header and footer, calendars, currency, periods or codes; each keeps its own name and code" run={shareSetup} /></S></G>
      <G l="Modules" h="modules"><B big i="list" l="Modules" title="Add registers to this plan: Contract Register, Document Register, Procurement Register, HSE" run={modules} /><S><B i="money" l="Contract" title="Contract dates, delay damages and payments (a module)" run={openContract} on={view() === "contract"} /><B i="docs" l="Documents" title="The vendor document register and transmittal log (a module)" run={openDocuments} on={view() === "documents"} /><B i="proc" l="Procurement" title="Sub-orders, expediting and the vendor's promises (a module)" run={openProcurement} on={view() === "procurement"} /></S><S><B i="hse" l="HSE" title="Health, Safety and Environment (HSE): the monthly safety log and the HSE pyramid (a module)" run={openHse} on={view() === "hse"} /></S></G>
    </Show>
    <Show when={tab() === "view"}>
      <G l="Task Views" h="taskviews"><B big i="gantt" l="Gantt Chart" run={() => C.view("gantt")} dd={e => openMenu(e, viewMenu())} /><S><B i="v-track" l="Tracking Gantt" run={() => C.view("tracking")} /><B i="v-net" l="Network Diagram" run={() => C.view("network")} /><B i="v-cal" l="Calendar" run={() => C.view("calendar")} /></S><S><B i="link" l="Relationship Diagram" run={() => C.view("relations")} /><B i="v-sheets" l="Sheets" run={() => C.view("sheets")} /><B i="v-tusage" l="Task Usage" run={() => C.view("taskusage")} /></S></G>
      <G l="Data" h="data">
        <S><B i="sort" l={`Sort${sort().length ? ": on" : ""}`} dd={e => openMenu(e, sortMenu())} /><B i="table" l={`Tables: ${table()}`} dd={e => openMenu(e, tableMenu())} /><B i="info" l="Indicators" title="Indicators: what each symbol in the Indicators column means, which ones it shows, and a filter for each" run={() => import("./indicators").then(m => m.indicatorLegend())} /></S>
        <S><B i="filter" l={`Filter: ${filter().name || "Custom"}`} dd={e => openMenu(e, filterMenu())} on={filter().rules.length > 0} /><B i="filter" l="Highlight" dd={e => openMenu(e, filterMenu().map(x => x === "-" ? x : { ...x, run: () => { x.run?.(); setFilter({ ...filter(), highlight: true }); } }))} /><B i="group" l={`Group by: ${group().length ? group().join(", ") : "None"}`} dd={e => openMenu(e, groupMenu())} on={group().length > 0} /></S>
      </G>
      <G l="Layouts" h="layouts"><B big i="layouts" l="Layouts" title="Named layouts: the table, filter, group, sort, outline level and zoom saved in the plan, and built-in ones (3-Week Look-ahead, Critical, Late Against Baseline, Milestones, This Period); the Views Library keeps them on this computer for every plan" dd={e => import("./layouts").then(m => m.layoutsMenu(e))} /></G>
      <G l="Zoom" h="zoom"><B big i="zin" l="Timescale" dd={e => openMenu(e, zoomMenu())} /><S><B i="zin" l="Zoom In" run={C.zoomIn} /><B i="zout" l="Zoom Out" run={C.zoomOut} /><B i="fit" l="Entire Project" run={C.fit} /></S><S><B i="cal" l="Today" title="Go to Today: scroll the chart to today" run={C.today} /><B i="scroll" l="Scroll to Task" run={() => onGantt(C.scrollTo)} /></S></G>
      <G l="Split View" h="split"><S><B i="detail" l="Details" run={C.details} on={details()} /><B i="tl" l="Timeline" run={C.timelineBar} on={timeline()} /><B i="tree" l="Project Tree" title="The project tree: the plan, its subplans, sheets, dashboards, reports, registers and layouts in a panel beside the view" run={() => setTreeOn(!treeOn())} on={treeOn()} /></S></G>
      <G l="Language" h="language"><S><LangPick value={opts().lang || "en"} title="The language of the menus, dialogs and messages (also in File › Options)" set={v => setLanguage({ lang: v })} />
        <label class="chk" title="Column names and scheduling terms (Total Float, SNET, SPI…) in this language too"><input type="checkbox" checked={!!opts().langTerms} onChange={e => setLanguage({ langTerms: e.currentTarget.checked })} />Terms too</label>
        <label class="chk" title="Month and day names in this language (Dec or 12月); the date format stays"><input type="checkbox" checked={!!opts().langDates} onChange={e => setLanguage({ langDates: e.currentTarget.checked })} />Month names</label></S></G>
    </Show>
    <Show when={tab() === "sheet"}><SheetCells /><SheetPageTab /></Show>
    <Show when={tab() === "chart"}><ChartDesign /></Show>
    <Show when={tab() === "format"}>
      <Font />
      <G l="Format" h="format"><B big i="style" l="Styles" title="Bar Styles: the colour of each bar type. Text Styles: bold, italic and colours for the project row, summary tasks, critical tasks or milestones" dd={e => openMenu(e, [{ label: "Bar Styles…", icon: "style", run: () => D.barStyles() }, { label: "Text Styles…", icon: "tstyle", run: () => D.textStyles() }])} /><B big i="palette" l="Chart Style" title="Gantt Chart Style: ready-made colour sets for the bars" dd={e => openMenu(e, STYLES.map(st => ({ label: st.name, swatch: st.fill, on: gstyle().name === st.name, run: () => act({ Ui: { key: "gantt", value: { ...st, grid: gstyle().grid } } }) })))} /><S><B i="grid" l="Conditional Formatting" run={() => D.condFormat()} /><B i="rename" l="Bar Label" title="Bar Label: what the text beside each bar says" dd={e => openMenu(e, LABELS.map(([k, n]) => ({ label: n, on: ((gstyle() as { label?: string }).label ?? "res") === k, run: () => { setShowLabels(true); setBarLabel(k); } })))} /><label class="chk"><input type="checkbox" checked={gstyle().grid} onChange={e => act({ Ui: { key: "gantt", value: { ...gstyle(), grid: e.currentTarget.checked } } })} />Gridlines</label></S></G>
      <G l="Columns" h="columns"><B big i="cols" l="Insert Column" dd={e => openMenu(e, fieldMenu(k => saveCols([...cols(), [k, 90]])))} /><S><B i="fx" l="Formula Column" run={() => D.formulaColumn()} /><B i="table" l="Columns…" run={() => D.columnsDialog()} /></S><div class="fontg pctdec">
        <div><span class="rb numfmt" title="Decimal places for every percentage in the task sheet (saved with the plan)">{P().pct_decimals ?? 0} decimal{(P().pct_decimals ?? 0) === 1 ? "" : "s"}</span></div><div>
        <button class="rb fb" title="Increase Decimal: show percentages with one more decimal place (up to 2), so 0.01 % of progress shows" disabled={(P().pct_decimals ?? 0) >= 2} onClick={() => act({ ProjectSet: { field: "pct_decimals", value: Math.min(2, (P().pct_decimals ?? 0) + 1) } })}>.0+</button><button class="rb fb" title="Decrease Decimal" disabled={!(P().pct_decimals ?? 0)} onClick={() => act({ ProjectSet: { field: "pct_decimals", value: Math.max(0, (P().pct_decimals ?? 0) - 1) } })}>.0−</button></div></div></G>
      <G l="Bar Styles" h="barstyles"><S><label class="chk"><input type="checkbox" checked={showCrit()} onChange={e => setShowCrit(e.currentTarget.checked)} />Critical Tasks</label><label class="chk"><input type="checkbox" checked={showSlack()} onChange={e => setShowSlack(e.currentTarget.checked)} />Slack</label><label class="chk"><input type="checkbox" checked={showLate()} onChange={e => setShowLate(e.currentTarget.checked)} />Late Tasks</label></S>
        <B big i="base" l="Baseline" dd={e => openMenu(e, baselineMenu())} on={showBase()} /></G>
      <G l="Show/Hide" h="showhide"><S><label class="chk"><input type="checkbox" checked={projSum()} onChange={e => setProjSum(e.currentTarget.checked)} />Project Summary Task</label><label class="chk"><input type="checkbox" checked={!hideSum()} onChange={e => setHideSum(!e.currentTarget.checked)} />Summary Tasks</label><label class="chk"><input type="checkbox" checked={showLabels()} onChange={e => setShowLabels(e.currentTarget.checked)} />Bar Labels</label><Show when={P().subplans?.length}><label class="chk" title="A master plan: show its subplans under its tasks (read-only; double-click one to open it)"><input type="checkbox" checked={showSubs()} onChange={e => setShowSubs(e.currentTarget.checked)} />Subplans</label></Show></S></G>
    </Show>
    <Show when={tab() === "help"}>
      <G l="Learn"><B big i="pdf" l="Guide" title="The Datum Plan Guide (PDF), in English or 中文" run={() => D.guide()} /><B big i="report" l="Getting Started" run={() => D.gettingStarted()} /><B big i="help" l="Tutorial" title="Open the guided example: a plan that uses every view, with a note on each" run={() => import("./tour").then(m => m.tutorial())} /><B big i="info" l="Tutorial Notes" title="Show or hide the tutorial notes of a plan that has them" run={() => import("./tour").then(m => { m.setTourOff(!m.tourOff()); if (!m.hasTour()) toast("This plan has no tutorial notes. Help › Tutorial opens the guided example.", false); })} /><B big i="info" l="Glossary" title="What FS, SS, float, baseline and other terms mean" run={() => D.glossary()} /><B big i="help" l="What Is This Tool?" title="Every tool explained: click a ? beside a tool, or pick one here" dd={e => openMenu(e, Object.entries(HELP).map(([k, h]) => ({ label: h.t, run: () => helpCard(k) })))} /><B big i="keys" l="Shortcuts" run={() => D.shortcuts()} /><B big i="search" l="Tell Me" run={palette} /></G>
      <G l="Datum Plan on GitHub"><B big i="github" l="GitHub" title="The project and its code" run={() => call("open_url", { url: GH })} /><B big i="tag" l="Releases" title="Every version and its change log" run={() => call("open_url", { url: `${GH}/releases` })} /><B big i="bug" l="Report an Issue" run={() => call("open_url", { url: `${GH}/issues/new` })} /></G>
      <G l="Updates"><B big i="upd" l="Check for Updates" run={() => setBackstage("about")} /></G>
    </Show>
  </section>
);
