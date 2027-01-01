// Commands shared by the ribbon, menus, keys and Tell Me.
import { table, useTable, act, call, cur, curRow, grid, loadOut, out, refresh, selRows, setBackstage, setCollapsed, setCur, setLevel, setOut, setSel, setView, setZoom, toast, zoom, view, View, setDetails, details, setTimeline, timeline, setupOpen, setSetupOpen, openDialog, collapsed } from "./store";
import { Out } from "./api";
import { zoomSheet } from "./sheetlayout";
import * as D from "./dialogs";
import { askYes } from "./ui";

const uids = () => { const s = selRows().map(r => r.uid); return s.length ? s : curRow()?.uid > 0 ? [curRow()!.uid] : []; };
const leafIdx = () => grid().rows[cur().row]?.id ?? (grid().rows.filter(r => r.uid > 0).length + 1);
/** Row position (0-based, in plan order) where a new task goes: above the cursor row. */
const insertAt = () => { const r = curRow(); return r && r.uid > 0 ? r.id - 1 : grid().total; };

export const selectUid = (uid: number) => {
  const k = grid().rows.findIndex(r => r.uid === uid);
  if (k >= 0) { setCur({ row: k, col: cur().col }); setSel([uid]); }
};

export const C = {
  newTask: async (ms = false) => { const at = insertAt(); if (await act({ Insert: { at, name: ms ? "New milestone" : "New task", ms } })) { await refresh(); const u = grid().rows.find(r => r.id === at + 1); if (u) selectUid(u.uid); } },
  summary: async () => {
    const u = uids();
    if (!u.length) return C.newTask();
    const first = grid().rows.find(r => r.uid === u[0])!;
    // One step, so one Undo takes it all back.
    await act({ Batch: [{ Insert: { at: first.id - 1, name: "New summary task", ms: false } }, { Indent: { uids: u } }] });
  },
  // A summary goes with every task under it: asked first (Undo still brings it back).
  del: async () => {
    const u = uids(); if (!u.length) return;
    const sums = grid().rows.filter(r => r.kids && u.includes(r.uid));
    if (sums.length && !(await askYes("Delete Tasks", sums.length === 1 ? `"${sums[0].name}" is a summary task: deleting it deletes every task under it too.` : `${sums.length} of the selected tasks are summary tasks: deleting them deletes every task under them too.`, "Delete"))) return;
    act({ Delete: { uids: u } });
  },
  indent: () => act({ Indent: { uids: uids() } }),
  outdent: () => act({ Outdent: { uids: uids() } }),
  link: () => { const u = uids(); if (u.length > 1) act({ Link: { uids: u } }); else toast("Select two or more tasks to link."); },
  unlink: () => act({ Unlink: { uids: uids() } }),
  move: (up: boolean) => act({ Move: { uids: uids(), up } }),
  // Progress as planned up to the status date: without one it offers to set it first.
  onTrack: async () => {
    if (!out()?.project.status) { if (await askYes("Mark on Track", "Mark on Track records progress as planned up to the status date, and this plan has none yet. Set it first: the status date is the first step of Progress › Update Period.", "Update Period…")) setTimeout(C.period); return; }
    act({ MarkOnTrack: { uids: uids() } });
  },
  // As cells: a summary in the selection is skipped (its progress comes from its tasks), not an error that stops the rest.
  pct: (v: number) => act({ Cells: { cells: uids().map(uid => [uid, "pct", String(v)] as [number, string, string]) } }),
  mode: (manual: boolean) => act({ Cells: { cells: uids().map(uid => [uid, "mode", manual ? "manual" : "auto"] as [number, string, string]) } }),
  inactive: () => { const r = selRows(); const on = r.some(x => x.off); act({ Batch: uids().map(uid => ({ Set: { uid, field: "active", value: on ? "yes" : "no" } })) }); },
  timeline: () => act({ Batch: uids().map(uid => ({ Set: { uid, field: "timeline", value: "yes" } })) }),
  split: () => { const r = curRow(); if (r?.kind === "task") D.splitTask(r.uid); },
  copy: async () => { const n = await call<number>("copy", { uids: uids() }); if (n) toast(`${n} task${n > 1 ? "s" : ""} copied.`, true); },
  cut: async () => { await C.copy(); C.del(); },
  paste: async () => setOut(await call<Out>("paste", { at: insertAt() })),
  undo: async () => setOut(await call<Out>("history", { redo: false })),
  redo: async () => setOut(await call<Out>("history", { redo: true })),
  history: async (redo: boolean, steps: number) => setOut(await call<Out>("history", { redo, steps })),
  /** Save All: every open plan with unsaved changes (asking for a name where a plan has none). */
  saveAll: async () => { const o = await call<Out | null>("save_all"); if (o) { setOut(o); toast("Every open plan is saved.", true); } },
  save: async (asNew = false) => { const o = await call<Out | null>("save", { asNew }); if (o) { setOut(o); if (o.note) toast(o.note, true); else toast("Saved.", true); } },
  open: () => loadOut("open", { path: null }),
  importFile: () => D.importFile(),
  /** Task Information at one tab (Update Tasks: Status; Assign Resources: Resources). */
  infoTab: (tab: string) => { const r = curRow(); if (r?.uid > 0) D.taskInfo(r.uid, tab); else toast("Select a task first: this opens its Task Information."); },
  info: () => { const r = curRow(); if (r?.uid) D.taskInfo(r.uid); else D.projectInfo(); },
  notes: () => { const r = curRow(); if (r?.uid) D.taskInfo(r.uid, "notes"); },
  recurring: () => D.recurring(insertAt()),
  globalChange: () => D.globalChange(uids()),
  scrollTo: () => { const r = curRow(); if (r) document.dispatchEvent(new CustomEvent("gantt-scroll", { detail: r.bar.s })); },
  view: (v: View) => {
    setBackstage(null);
    // The Tracking Gantt shows the Tracking table; leaving it brings the Entry table back.
    if (v === "tracking" && table() !== "Tracking") useTable("Tracking");
    else if (v !== "tracking" && table() === "Tracking" && ["gantt", "timeline"].includes(v)) useTable("Entry");
    setView(v);
  },
  zoomIn: () => (view() === "sheets" ? zoomSheet(1) : setZoom(Math.min(400, zoom() * 1.5))),
  zoomOut: () => (view() === "sheets" ? zoomSheet(-1) : setZoom(Math.max(0.6, zoom() / 1.5))),
  fit: () => document.dispatchEvent(new CustomEvent("gantt-fit")),
  today: () => document.dispatchEvent(new CustomEvent("gantt-today")),
  outline: (n: number) => { setCollapsed([]); setLevel(n); },
  expandAll: () => { setLevel(0); setCollapsed([]); },
  collapseAll: () => setCollapsed(grid().rows.filter(r => r.kids && r.uid > 0).map(r => r.uid)),
  toggle: (uid: number) => setCollapsed(collapsed().includes(uid) ? collapsed().filter(x => x !== uid) : [...collapsed(), uid]),
  details: () => setDetails(!details()),
  timelineBar: () => setTimeline(!timeline()),
  setup: () => setSetupOpen(!setupOpen()),
  level: (all = true) => D.levelPreview(all ? [] : uids()),
  clearLevel: () => act({ Level: { uids: [], clear: true } }),
  optimise: () => import("./optimise").then(m => m.optimiseResources(uids())),
  lob: () => import("./linear").then(m => { m.setLinMode("loc"); C.view("linear"); }),
  locations: () => import("./locations").then(m => m.locationsDialog(uids())),
  takt: () => import("./locations").then(m => m.taktPlanner()),
  link4d: () => import("./link4d").then(m => m.link4dDialog(uids())),
  baseline: () => D.setBaseline(uids()),
  clearBaseline: () => D.setBaseline(uids(), true),
  update: () => D.updateProject(),
  // The guided update of a reporting period (Progress › Update Period).
  period: () => import("./period").then(m => m.updatePeriod()),
  print: () => setBackstage("print"),
  pageSetup: () => setBackstage("print"),
  exportAs: (kind: string) => D.exportAs(kind),
  file: (page: string) => setBackstage(page),
  options: () => setBackstage("options"),
  ids: () => uids(),
  leafIdx,
};

/** Every command with a name, for Tell Me and the shortcut list. */
export const ALL_CMDS: [string, () => void, string?][] = [
  ["New task", () => C.newTask(), "Insert"], ["New milestone", () => C.newTask(true)], ["New summary task", C.summary], ["Delete tasks", C.del, "Delete"],
  ["Indent", C.indent, "Alt+Shift+→"], ["Outdent", C.outdent, "Alt+Shift+←"], ["Link tasks", C.link, "Ctrl+F2"], ["Unlink tasks", C.unlink],
  ["Move up", () => C.move(true)], ["Move down", () => C.move(false)], ["Mark on track", C.onTrack], ["Split task", C.split], ["Inactivate task", C.inactive],
  ["Link to another plan", () => import("./plans").then(m => m.linkSelected())], ["Linked plans", () => import("./plans").then(m => m.linkedPlans())], ["Update links between plans", () => import("./plans").then(m => m.updateLinks(true))],
  ["Next plan tab", () => import("./plans").then(m => m.nextTab(1)), "Ctrl+Tab"], ["Close plan", () => import("./plans").then(m => m.closeTab(out()!.tab)), "Ctrl+W"], ["Close all plans", () => import("./plans").then(m => m.closeAll())], ["Subplans of this project", () => import("./plans").then(m => m.subplans())], ["New subplan", () => import("./plans").then(m => m.newSubplan())], ["Open all subplans", () => import("./plans").then(m => m.openAll())], ["Go to linked task", () => { const r = curRow(); if (r) import("./plans").then(m => m.linkMenu(new MouseEvent("click", { clientX: 400, clientY: 300 }), r.uid)); }], ["Linked plans example", () => import("./plans").then(m => m.example())],
  ["Manually schedule", () => C.mode(true)], ["Auto schedule", () => C.mode(false)], ["Add to timeline", C.timeline], ["Task information", C.info, "Shift+F2"],
  ["Notes", C.notes], ["Copy", C.copy, "Ctrl+C"], ["Cut", C.cut, "Ctrl+X"], ["Paste", C.paste, "Ctrl+V"], ["Undo", C.undo, "Ctrl+Z"], ["Redo", C.redo, "Ctrl+Y"],
  ["Save", () => C.save(), "Ctrl+S"], ["Save as", () => C.save(true)], ["Open", C.open, "Ctrl+O"], ["Import", C.importFile], ["Import an .mpp file", C.importFile], ["Print", C.print, "Ctrl+P"], ["Page Setup", C.pageSetup], ["Getting started", () => D.gettingStarted()], ["Glossary", () => D.glossary()], ["Paste Special", () => D.pasteSpecial(), "Ctrl+Alt+V"], ["GitHub page", () => call("open_url", { url: "https://github.com/Edgar-Mendonca/Datum-Plan" })], ["Report an issue", () => call("open_url", { url: "https://github.com/Edgar-Mendonca/Datum-Plan/issues/new" })], ["Bold", () => import("./fmt").then(f => f.toggle("b")), "Ctrl+B"], ["Italic", () => import("./fmt").then(f => f.toggle("i")), "Ctrl+I"], ["Underline", () => import("./fmt").then(f => f.toggle("u")), "Ctrl+U"], ["Clear Formatting", () => import("./fmt").then(f => f.clearFmt())], ["Format Painter", () => import("./fmt").then(f => f.paint())],
  ["Gantt Chart", () => C.view("gantt")], ["Tracking Gantt", () => C.view("tracking")], ["Network Diagram", () => C.view("network")], ["Calendar view", () => C.view("calendar")],
  ["Task Usage", () => C.view("taskusage")], ["Resource Sheet", () => C.view("ressheet")], ["Resource Usage", () => C.view("resusage")], ["Resource Graph", () => C.view("resgraph")],
  ["Team Planner", () => C.view("team")], ["Dashboard", () => C.view("dashboard")], ["Reports", () => C.view("reports")], ["Portfolio", () => C.view("portfolio")],
  ["Risks", () => C.view("risks")], ["Check schedule", () => C.view("checks")], ["Zoom in", C.zoomIn], ["Zoom out", C.zoomOut], ["Entire project", C.fit], ["Go to today", C.today],
  ["Expand all", C.expandAll], ["Collapse all", C.collapseAll], ["Show details pane", C.details], ["Show timeline", C.timelineBar], ["Project setup", C.setup],
  ["Open the guide (PDF, English or 中文)", () => D.guide()], ["Level resources", () => C.level()], ["Clear leveling", C.clearLevel], ["Optimise resources (shortest finish within capacity)", C.optimise], ["What holds the finish (resources)", C.optimise], ["Line of balance (flow lines per trade)", C.lob], ["Locations (location breakdown)", C.locations], ["Takt planner", C.takt], ["4D link (plant model objects linked to tasks)", C.link4d], ["Export the 4D file for Datum Layout", C.link4d], ["Status date", () => D.statusDate(), "Ctrl+Alt+D"], ["Set baseline", C.baseline, "Ctrl+Alt+B"], ["Update period", () => C.period(), "Ctrl+Alt+U"], ["Update project", C.update], ["Timesheet", () => C.view("timesheet")], ["Budget", () => C.view("budget")], ["New budget change", () => import("./budget").then(m => call<object>("budget").then(o => m.changeDialog(o as never)))], ["Export budget", () => import("./budget").then(m => m.exportBudget())], ["Import budget", () => import("./budget").then(m => m.importBudget())], ["Issues", () => C.view("issues")], ["Check thresholds", () => import("./issues").then(m => m.checkNow())], ["New issue", () => import("./issues").then(m => m.issueDialog())], ["Export issues", () => import("./issues").then(m => m.exportIssues())], ["Apply timesheet hours to progress", () => import("./timesheet").then(m => m.applyHours())], ["Export timesheet", () => import("./timesheet").then(m => m.exportHours())], ["Import timesheet", () => import("./timesheet").then(m => m.importHours())],
  ["Project information", () => D.projectInfo()], ["Change working time", () => D.calendars()], ["Schedule options", () => D.scheduleOptions()],
  ["Custom fields", () => D.customFields()], ["Activity codes", () => D.activityCodes()], ["Filter", () => D.filterEditor()], ["Group by", () => D.groupEditor()],
  ["Sort", () => D.sortEditor()], ["Insert column", () => D.insertColumn()], ["Tables", () => D.tablesDialog()], ["Compare projects", () => D.compare()], ["Bring in a revision", () => import("./revision").then(m => m.bringIn())], ["Save back to the same format", () => import("./store").then(s => { const f = s.P().carry?.fmt; if (f) D.exportAs(f === "table" ? "xlsx" : f); else s.setBackstage("export"); })], ["Share plan with a team", () => import("./store").then(s => s.setBackstage("info"))], ["Who changed what", () => import("./store").then(s => s.setBackstage("info"))], ["Check the file on disk", () => import("./shared").then(m => m.onDisk())], ["Protect date", () => C.infoTab("general")], ["Changes since opened", () => import("./changes").then(m => m.run("opened"))], ["Milestone trend", () => D.milestoneTrend()], ["Report packs", () => C.view("packs")], ["Company template for report packs", () => C.view("packs")], ["My report templates", () => import("./packs").then(m => m.openGallery())], ["Shared report templates", () => import("./packs").then(m => m.openGallery())], ["Report placeholders", () => C.view("packs")], ["Save report pack as template", () => C.view("packs")], ["Delay analysis", () => C.view("delay")], ["What-if scenarios", () => D.scenarios()], ["Hide ghost bars", () => import("./store").then(s => s.setGhost(null))],
  ["Close period (store a snapshot)", () => D.snapshot()], ["Closed periods and the change ledger", () => import("./ledger").then(m => m.closedPeriods())], ["Correct a closed period", () => import("./ledger").then(m => m.closedPeriods())], ["Quality benchmark", () => import("./ledger").then(m => m.qualityBench())], ["Options", C.options], ["Check for updates", () => C.file("about")], ["Keyboard shortcuts", () => D.shortcuts()],
  ["Export to Workbook", () => C.exportAs("xlsx")], ["Export to OpenDocument Spreadsheet", () => C.exportAs("ods")], ["Copy Picture of the Gantt", () => import("./gantt").then(g => { const cv = g.ganttPicture(); if (cv) import("./picture").then(p => p.copyCanvas(cv, "The Gantt chart")); })], ["Export to Project XML", () => C.exportAs("xml")], ["Export to XER", () => C.exportAs("xer")],
  ["Export to PMXML", () => C.exportAs("pmxml")], ["Export to CSV", () => C.exportAs("csv")], ["Export to HTML", () => C.exportAs("html")], ["Export to iCalendar", () => C.exportAs("ics")],
  ["Export to MPX", () => C.exportAs("mpx")], ["Recurring task", () => C.recurring()], ["Global change", () => C.globalChange()],
  ["Update progress", () => C.view("update")], ["Report builder", () => C.view("builder")], ["Relationship diagram", () => C.view("relations")],
  ["Save layout", () => import("./layouts").then(m => m.saveLayout())], ["Views library", () => import("./viewlib").then(m => m.viewsLibrary())], ["Export views library", () => import("./viewlib").then(m => m.viewsLibrary())], ["Project tree", () => import("./tree").then(m => m.setTreeOn(!m.treeOn()))],
  ["Conditional formatting", () => D.condFormat()], ["Bar styles", () => D.barStyles()], ["Reporting periods", () => D.periodSettings()], ["Formula column", () => D.formulaColumn()], ["Export to JSON", () => C.exportAs("json")],
];
/** Other words for a command: [what people type, what the command is called] (Tell Me). */
export const SYNONYMS: [string[], string][] = ("view library|saved views|views library|layout library|reuse layout|reuse filter|share layout|share filter|share views|team views|standard views|company views|copy layout to every plan|every plan|default layouts|dviews>views library;issue|issue log|issues log|issue register|issues register|threshold|thresholds|tolerance|tolerances|trigger|alert|alarm|exception|early warning|raise an issue|action log>issues;cost account|control account|cost budget|budget change|change request|change log|contingency|management reserve|reserve|funding|funds|cash available|financing|commitment|committed>budget;hours|book time|book hours|log hours|log time|actual hours|time sheet|timesheets|time card|hours worked>timesheet;data date|as of|time now|report date|reporting date>status date;freeze|keep|hold dates|don't move|do not move>keep dates;retained|progress override|out of sequence|out-of-sequence>schedule options;critical|driving|longest>critical;float|slack>slack;s curve|s-curve|scurve|cumulative>s-curves;lookahead|look ahead|3 week|three week|short term>look-ahead;manpower|histogram|headcount|labour|labor|crew>manpower;snapshot|period close|cut-off|cutoff|close the period>close period;change ledger|period ledger|what moved|reopen period|correct period|period correction|closed period|frozen period|locked period>closed periods and the change ledger;resource constrained|resource-constrained|rcpsp|shortest finish|optimize|optimise|optimization|optimisation|resource optimization|resource optimisation|crew size|peak resource|resource peak|trade-off|tradeoff|holds the finish|bottleneck|one more person|extra crew>optimise resources;line of balance|lob|flowline|flow line|flowlines|location based|location-based|lbs|repetitive work|floors|storeys|apartments|units|trade flow|crew flow|production rate|catch up|converge>line of balance;location breakdown|locations|zones|levels|use code as locations|floor code>locations;takt|takt time|takt plan|takt train|wagons|takt zones|train of trades>takt planner;4d|4-d|4d link|4d model|4d simulation|4d sequence|build sequence|construction sequence|bim|3d model|plant model|model objects|link to model|dlayout|datum layout|d4d>4d link;quality benchmark|compare quality|schedule quality|benchmark|compare plans|plans side by side|health of every plan|dcma of several>quality benchmark;progress|actual|% complete|percent>update;dependency|dependencies|predecessor|successor|relationship>link;levelling|leveling|overallocat|over-allocat>level;holiday|working time|work week|shift>change working time;excel|spreadsheet|xlsx|csv>export;pdf|printer|paper>print;wbs|hierarchy>outline;target|rebaseline|re-baseline>baseline;eot|extension of time|windows analysis>delay analysis;monte carlo|probability|p80|p50|risk analysis>schedule risk;kpi|spi|cpi|earned value>dashboard;vendor revision|vendor update|accept changes|reject changes|merge changes|incoming revision>bring in a revision;protect date|protected date|contract date|lock date|locked date>protect date;shared plan|share plan|team plan|shared drive|onedrive|several planners|multi user|multi-user>share plan with a team;who changed|last changed by|history of saves|who saved>who changed what;changed on disk|reload|conflicted copy|conflict copy|sync conflict>check the file on disk;save back|write back|round trip|round-trip|keep unknown|keep fields>save back to the same format;newer file|new version from vendor|updated file>bring in a revision;wbs chart|work breakdown|breakdown structure|scope tree|scope picture|mind map|org chart|coverage>wbs map;powerpoint|pptx|slides|slide deck|deck|presentation|monthly report|weekly report|report pack|word report|docx|word|document|narrative|commentary|draft with ai|executive summary text|report text>report packs;company template|corporate template|house style|brand template|potx|dotx|slide master|our template|letterhead>company template for report packs;saved templates|template gallery|reuse a pack|my templates>my report templates;shared templates|team templates|template folder|network templates>shared report templates;placeholder|placeholders|merge field|mail merge|{project}|{status date}>report placeholders;save as template|save template>save report pack as template").split(";").map(x => { const [w, c] = x.split(">"); return [w.split("|"), c]; });
export const ready = () => !!out();
export const openDlg = openDialog;
