// Datum Plan window: layout, sidebar, status bar, keyboard shortcuts, startup and recovery.
import { tx, tl, locDate } from "./i18n";
import { altAfter } from "./altcal";
import { render } from "solid-js/web";
import { For, Show, Switch, Match, createSignal, createEffect, onMount } from "solid-js";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "@fontsource/ibm-plex-sans/latin-700.css";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "@fontsource/ibm-plex-mono/latin-500.css";
import "@fontsource/ibm-plex-mono/latin-600.css";
import "./styles.css";
import { initAi, aiOn, aiLink } from "./ai";
import { pathOn, setPathOn, PATH } from "./path";
import { MovedNote } from "./moved";
import { invoke, listen, Out, FieldList, Options } from "./api";
import { applyLang, out, setOut, view, backstage, setBackstage, setFields, setOpts, opts, details, timeline, setSetupOpen, gridW, setGridW, dialogs, call, grid, filter, setFilter, ALL, sort, setSort, zoom, setZoom, useTable, table, openDialog, closeDialog, P, View, toast, sel, act, loadOut, setThemeRaw, applyTheme } from "./store";
import { ChartFormat } from "./charts";
import { C } from "./cmds";
import { sheetZoom, setSheetZoom } from "./sheetlayout";
import { TitleBar, Ribbon, palette, toggleRibbon } from "./ribbon";
import { Grid, FormulaBar, fieldName } from "./grid";
import { Gantt, Timeline } from "./gantt";
import { Details } from "./details";
import { Network, CalendarView, UsageView, ResourceSheet, ResourceGraph, TeamPlanner, Risks, Checks, Portfolio } from "./views";
import { Dashboard, Reports, SCurves, Progress } from "./reports";
import { BoardView } from "./board";
import { MilestonesView } from "./milestones";
import { LogicView } from "./logic";
import { LinearView } from "./linear";
import { WorkloadView } from "./workload";
import { Sheets, SheetStats } from "./sheets";
import { UpdateProgress, Relationships, ReportBuilder } from "./tools";
import { Backstage, update, checkUpdate, askLanguage } from "./backstage";
import { Setup } from "./setup";
import { Menu, Toast, Icon, Dialog } from "./ui";
import * as D from "./dialogs";
import { ScheduleRisk } from "./risk";
import { Lookahead, Manpower } from "./progress";
import { TourCard } from "./tour";
import { PlanTabs } from "./plans";
import { ContractView, hasModule } from "./contract";
import { DelayView } from "./delay";
import { setColourSafe } from "./charts";
import { DocumentsView } from "./docreg";
import { ProcurementView } from "./procure";
import { HseView } from "./hse";
import { BuffersView } from "./ccpm";

const SIDE: ([View, string, string] | "-")[] = [
  ["setup", "v-setup", "Setup"], "-", ["gantt", "v-gantt", "Gantt"], ["tracking", "v-track", "Tracking"], ["network", "v-net", "Network"], ["logic", "v-logic", "Logic"], ["linear", "v-linear", "Location"], ["calendar", "v-cal", "Calendar"], ["taskusage", "v-tusage", "Task Usage"], "-",
  ["ressheet", "v-res", "Resources"], ["resusage", "v-rusage", "Res. Usage"], ["workload", "v-wload", "Workload"], ["manpower", "v-mpower", "Manpower"], ["team", "v-team", "Team"], "-",
  ["sheets", "v-sheets", "Sheets"], "-",
  ["update", "v-update", "Update"], ["board", "v-board", "Board"], ["milestones", "v-ms", "Milestones"], ["lookahead", "v-look", "Look-ahead"], ["dashboard", "v-dash", "Dashboard"], ["progress", "v-prog", "Progress"], ["scurve", "v-scurve", "S-Curves"], ["reports", "v-reports", "Reports"], ["builder", "v-builder", "Builder"], ["checks", "v-checks", "Checks"], ["delay", "v-delay", "Delay"], ["risks", "v-risks", "Risks"], ["simrisk", "v-simrisk", "Sched. Risk"], ["ccpm", "v-buffers", "Buffers"], ["portfolio", "v-portfolio", "Portfolio"],
];

/** The sidebar, with a module's view when the plan has the module switched on. */
const side = () => {
  const mods: [View, string, string][] = [...(hasModule("contract") ? [["contract", "v-contract", "Contract"] as [View, string, string]] : []), ...(hasModule("documents") ? [["documents", "v-docs", "Documents"] as [View, string, string]] : []), ...(hasModule("procurement") ? [["procurement", "v-proc", "Procurement"] as [View, string, string]] : []), ...(hasModule("hse") ? [["hse", "v-hse", "HSE"] as [View, string, string]] : [])];
  return [...SIDE, ...(mods.length ? ["-" as const, ...mods] : [])];
};

const GanttView = () => {
  const [detH, setDetH] = createSignal(240);
  const drag = (e: MouseEvent, set: (v: number) => void, v0: number, axis: "x" | "y", sign = 1) => {
    e.preventDefault();
    const a0 = axis === "x" ? e.clientX : e.clientY;
    const mv = (m: MouseEvent) => set(Math.max(120, v0 + sign * ((axis === "x" ? m.clientX : m.clientY) - a0)));
    const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  };
  return (
    <div class="ganttview">
      <Show when={view() === "tracking"}>
        <div class="trkbar"><b>Tracking Gantt</b><span>Grey bars: the baseline (the plan you saved). Coloured bars: today's dates, solid where done. Labels: % complete.</span>
          <Show when={!grid().rows.some(r => r.bar.bs !== null)}><span class="warn">No baseline yet, so there is nothing to compare with.</span><button class="btn sm pri" onClick={C.baseline}>Set Baseline</button></Show>
          <span class="grow" /><button class="btn sm" onClick={() => D.glossary()}>What do these mean?</button></div>
      </Show>
      <Show when={timeline()}><Timeline /></Show>
      <FormulaBar />
      <div class="gmain">
        <Grid width={gridW()} />
        <div class="split" onMouseDown={e => drag(e, setGridW, gridW(), "x")} onDblClick={() => setGridW(gridW() > 300 ? 120 : 620)} />
        <Gantt />
      </div>
      <Show when={details()}><div class="dsplit" onMouseDown={e => drag(e, setDetH, detH(), "y", -1)} /><div style={{ height: `min(${detH()}px, 34vh)`, display: "flex", "flex-direction": "column" }}><Details /></div></Show>
    </div>
  );
};

/** The status date, always in sight: progress, variance and earned value are measured at it.
 *  Amber when it is more than a week behind today; a click changes it. */
export const statusAge = (iso: string | null | undefined, today = new Date()) => {
  if (!iso) return null;
  const [y, m, d] = iso.split("-").map(Number), t = Date.UTC(today.getFullYear(), today.getMonth(), today.getDate());
  return Math.round((t - Date.UTC(y, m - 1, d)) / 864e5);
};
// Mirrors dialogs.keepMode (that module loads on demand).
const keepMode = () => { const o = P()?.opts; return !o ? "move" : o.keep_started && o.keep_unstarted ? "keep" : o.keep_started || o.keep_unstarted ? "mixed" : "move"; };
const StatusDate = () => {
  const age = () => statusAge(P()?.status);
  const old = () => (age() ?? 0) > 7;
  return (
    <Show when={out()}>
      <button class="mode sdate" classList={{ old: old(), unset: !P().status }} onClick={() => import("./dialogs").then(m => m.statusDate())}
        title={P().status ? `Progress, Baseline % Complete, variance and earned value are measured at the status date.${old() ? ` It is ${age()} days old: move it to the end of the last reporting period.` : ""} Click to change it.` : "No status date: progress is measured at today's date. Click to set one."}>
        Status date: <b>{P().status ? out()!.summary.status : "not set (today)"}</b>{P().status && opts().altCal ? <span class="muted">{altAfter(Date.parse(`${P().status}T00:00:00Z`) / 864e5)}</span> : ""}{old() ? ` · ${age()} days old` : ""}</button>
      <Show when={view() !== "sheets"}><button class="mode sdkeep" title={tx({ keep: tl("Keep Dates on: unfinished work stays on its planned dates when the status date passes it (shown late). Click to see what would move, then switch."), move: tl("Keep Dates off: unfinished work moves after the status date (a forecast). Click to see what would move, then switch."), mixed: tl("Keep Dates mixed: started and unstarted work are set differently (Schedule Options). Click to see what would move, then switch.") }[keepMode()])} onClick={() => import("./dialogs").then(m => m.keepDates())}>
        Unfinished work: <b>{tx({ keep: tl("stays"), move: tl("moves"), mixed: tl("mixed") }[keepMode()])}</b></button></Show>
    </Show>
  );
};
const Status = () => {
  const s = () => out()?.summary;
  return (
    <footer class="status">
      <span classList={{ late: !!s()?.error }}>{s()?.error ?? "Ready"}</span>
      <button class="mode" onClick={() => out() && act({ Project: { name: P().name, start: P().start, status: P().status ?? "", calendar: P().calendar, day_hours: P().day_min / 60, manual_default: !P().manual_default } })}>
        New Tasks: {out()?.project.manual_default ? "Manually Scheduled" : "Auto Scheduled"}</button>
      <Show when={out()?.dirty}><span class="mode unsaved" title="This plan has changes that are not saved yet (Ctrl+S)">● Unsaved</span></Show>
      <Show when={filter().rules.length}><button class="mode" onClick={() => setFilter(ALL)}>Filter applied: {filter().name || "custom"} ✕</button></Show>
      <Show when={sort().length}><button class="mode" title="Click to go back to ID order" onClick={() => setSort([])}>Sorted by {sort().map(([k, d]) => `${fieldName(k)}${d ? " ↓" : " ↑"}`).join(", ")} ✕</button></Show>
      <Show when={view() !== "sheets"}><span class="muted">{tx(`${grid().shown} of ${grid().total} tasks`)}{sel().length > 1 ? ` · ${sel().length} selected` : ""}</span>
      <span class="muted">{s() ? `${locDate(s()!.start)} – ${locDate(s()!.finish)} · ${tx(s()!.dur)} · ${(s()!.pct + 0).toFixed(Math.min(2, out()?.project.pct_decimals ?? 0)).replace(/^-(0[.0]*)$/, "$1")}% · ${s()!.cost}` : ""}</span></Show>
      <Show when={pathOn()}><button class="mode pathkey" title="Task Path: select a task to see what drives it and what it drives. Click to turn it off." onClick={() => setPathOn(false)}>Task Path: <For each={PATH}>{p => <span><i style={{ background: p[2] }} />{tx(p[1])}</span>}</For> ✕</button></Show>
      <StatusDate />
      <MovedNote />
      <Show when={aiOn()}><button class="mode aion" title="AI Link is on: your AI assistant can work on the plan you have open" onClick={() => aiLink()}>✦ AI Link on</button></Show>
      <span class="grow" />
      <Show when={view() === "sheets"}><SheetStats /></Show>
      <span class="vsc">
        <button title="Gantt Chart" onClick={() => C.view("gantt")}><Icon n="gantt" /></button><button title="Task Usage" onClick={() => C.view("taskusage")}><Icon n="table" /></button>
        <button title="Team Planner" onClick={() => C.view("team")}><Icon n="team" /></button><button title="Resource Sheet" onClick={() => C.view("ressheet")}><Icon n="res" /></button><button title="Reports" onClick={() => C.view("reports")}><Icon n="report" /></button>
      </span>
      <button onClick={C.zoomOut} title="Zoom Out">−</button><Show when={view() === "sheets"} fallback={<input class="zoom" type="range" min="0" max="100" value={Math.round(Math.log(zoom() / 0.3) / Math.log(400) * 100)} onInput={e => setZoom(0.3 * Math.pow(400, +e.currentTarget.value / 100))} />}>
        <input class="zoom szoom" type="range" min="10" max="400" step="5" title="Zoom the sheet (Ctrl+wheel)" value={Math.round(sheetZoom() * 100)} onInput={e => setSheetZoom(+e.currentTarget.value / 100)} /></Show><button onClick={C.zoomIn} title="Zoom In">+</button><Show when={view() === "sheets"}><button class="zpct" title="Back to 100 %" onClick={() => setSheetZoom(1)}>{Math.round(sheetZoom() * 100)}%</button></Show>
    </footer>
  );
};

const App = () => {
  // The window (and taskbar) title names the open file, with • while it has unsaved changes.
  createEffect(() => { const o = out(), f = o?.path?.split(/[\\/]/).pop(); window.__TAURI__?.window?.getCurrentWindow().setTitle(o ? `${f || o.project.name || "Untitled"}${o.dirty ? " •" : ""} — Datum Plan` : "Datum Plan").catch(() => {}); });
  onMount(async () => {
    try {
      setFields(await invoke<FieldList>("field_list"));
      const o = await invoke<Options>("options"); setOpts(o); setThemeRaw(o.theme || "auto"); setColourSafe(!!o.colourSafe); applyTheme(); await applyLang(o);
      setOut(await invoke<Out>("state"));
      useTable("Entry");
      const start = await invoke<string | null>("startup_file");
      if (start) await loadOut("open", { path: start });
      const rec = await invoke<{ name: string; saved: string } | null>("recovery");
      if (rec) openDialog(() => (
        <Dialog title="Recover unsaved work?" okText="Recover" cancel="Discard" onCancel={() => call("recover", { keep: false })} ok={async () => { const r = await call<Out>("recover", { keep: true }); if (r) { setOut(r); setBackstage(null); useTable("Entry"); } }}>
          <p>Datum Plan closed before “{rec.name}” was saved. A copy from {rec.saved} was kept.</p><p class="muted">Discard deletes the copy; closing this box keeps it for the next start.</p>
        </Dialog>
      ));
      checkUpdate(true);
      askLanguage(o);
      // Once, on the first start: point new users to the guide.
      try { if (!localStorage.getItem("guide-hint")) { localStorage.setItem("guide-hint", "1"); setTimeout(() => toast("New to Datum Plan? Help › Guide has a step-by-step guide (PDF) in English and 中文."), 1500); } } catch { /* no storage: no hint */ }
      setInterval(() => { if (opts().autosave > 0) invoke("autosave").catch(() => {}); }, Math.max(1, opts().autosave) * 60000);
      // AutoSave: 10 seconds after the last change, every open plan that has a file is saved to it.
      let saving: ReturnType<typeof setTimeout> | undefined;
      createEffect(() => { const o = out(); if (!opts().autoSave || !o) return; o.rev; const dirty = o.dirty || o.tabs.some(t => t.dirty); clearTimeout(saving); if (dirty) saving = setTimeout(() => invoke<Out | null>("save_open").then(r => { if (r) setOut(r); }).catch(e => toast(`AutoSave: ${e}`)), 10000); });
      listen("close-requested", () => D.confirmClose(() => invoke("quit")));
      initAi();
      // No browser menu (Back, Reload…) outside text fields: our own menus open where they apply.
      document.addEventListener("contextmenu", e => { if (!(e.target as HTMLElement).closest?.("input, textarea, [contenteditable]")) e.preventDefault(); });
    } catch (e) { toast(String(e)); }
  });
  const keys = (e: KeyboardEvent) => {
    const ctrl = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
    if (dialogs().length) return;
    if ((ctrl && k === "k") || (e.altKey && k === "q")) { e.preventDefault(); palette(); }
    else if (ctrl && e.altKey && k === "s") { e.preventDefault(); C.saveAll(); }
    // Progress: Status Date, Set Baseline, Update Project (not while typing, where Ctrl+Alt can be AltGr).
    else if (ctrl && e.altKey && "dbu".includes(k) && k.length === 1 && out() && !(e.target as HTMLElement).closest?.("input, textarea, select, [contenteditable]")) { e.preventDefault(); (k === "d" ? D.statusDate : k === "b" ? C.baseline : C.update)(); }
    else if (ctrl && k === "s") { e.preventDefault(); C.save(e.shiftKey); }
    else if (ctrl && e.key === "Tab") { e.preventDefault(); import("./plans").then(m => m.nextTab(e.shiftKey ? -1 : 1)); }
    else if (ctrl && k === "w") { e.preventDefault(); import("./plans").then(m => m.closeTab(out()!.tab)); }
    else if (ctrl && k === "o") { e.preventDefault(); C.open(); }
    else if (ctrl && k === "n") { e.preventDefault(); setBackstage("home"); }
    else if (ctrl && k === "p") { e.preventDefault(); C.print(); }
    else if (ctrl && k === "z" && !(e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement)) { e.preventDefault(); C.undo(); }
    else if (ctrl && k === "y" && !(e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement)) { e.preventDefault(); C.redo(); }
    else if (e.key === "F1" && ctrl) { e.preventDefault(); toggleRibbon(); }
    else if (e.key === "F1") { e.preventDefault(); D.shortcuts(); }
    else if (e.key === "F7" && out()) { e.preventDefault(); import("./spell").then(m => m.spelling()); }
    else if (e.key === "Escape" && backstage() && out()) setBackstage(null);
  };
  return (
    <div class="app" ref={() => document.addEventListener("keydown", keys)}>
      <TitleBar update={update()?.available ? update()!.latest : null} />
      <Ribbon />
      <Show when={out()}><PlanTabs /></Show>
      <main class="work">
        <nav class="side"><For each={side()}>{x => x === "-" ? <hr /> : <button classList={{ on: view() === x[0] }} onClick={() => C.view(x[0])} title={tx(x[2])}><Icon n={x[1]} /><span>{tx(x[2])}</span></button>}</For></nav>
        <div class="content">
          <Show when={out()}>
            <Switch fallback={<GanttView />}>
              <Match when={view() === "setup"}><div class="setuppage"><Setup /></div></Match>
              <Match when={view() === "network"}><Network /></Match>
              <Match when={view() === "calendar"}><CalendarView /></Match>
              <Match when={view() === "taskusage"}><UsageView by="task" /></Match>
              <Match when={view() === "resusage"}><UsageView by="resource" /></Match>
              <Match when={view() === "ressheet"}><ResourceSheet /></Match>
              <Match when={view() === "resgraph"}><ResourceGraph /></Match>
              <Match when={view() === "team"}><TeamPlanner /></Match>
              <Match when={view() === "dashboard"}><Dashboard /></Match>
              <Match when={view() === "progress"}><Progress /></Match>
              <Match when={view() === "scurve"}><SCurves /></Match>
              <Match when={view() === "sheets"}><Sheets /></Match>
              <Match when={view() === "update"}><UpdateProgress /></Match>
              <Match when={view() === "relations"}><Relationships /></Match>
              <Match when={view() === "builder"}><ReportBuilder /></Match>
              <Match when={view() === "reports"}><Reports /></Match>
              <Match when={view() === "risks"}><Risks /></Match>
              <Match when={view() === "ccpm"}><BuffersView /></Match>
              <Match when={view() === "simrisk"}><ScheduleRisk /></Match>
              <Match when={view() === "lookahead"}><Lookahead /></Match>
              <Match when={view() === "manpower"}><Manpower /></Match>
              <Match when={view() === "checks"}><Checks /></Match>
              <Match when={view() === "delay"}><DelayView /></Match>
              <Match when={view() === "portfolio"}><Portfolio /></Match>
              <Match when={view() === "board"}><BoardView /></Match>
              <Match when={view() === "milestones"}><MilestonesView /></Match>
              <Match when={view() === "logic"}><LogicView /></Match>
              <Match when={view() === "linear"}><LinearView /></Match>
              <Match when={view() === "workload"}><WorkloadView /></Match>
              <Match when={view() === "contract"}><ContractView /></Match>
              <Match when={view() === "documents"}><DocumentsView /></Match>
              <Match when={view() === "procurement"}><ProcurementView /></Match>
              <Match when={view() === "hse"}><HseView /></Match>
            </Switch>
          </Show>
          <TourCard views={side().filter(x => x !== "-").map(x => [(x as [View, string, string])[0], (x as [View, string, string])[2]] as [View, string])} />
        </div>
      </main>
      <Status />
      <Show when={backstage()}><Backstage /></Show>
      <For each={dialogs()}>{d => d()}</For>
      <Menu /><Toast /><ChartFormat />
    </div>
  );
};

render(() => <App />, document.getElementById("app")!);
export { table, closeDialog, setSetupOpen };
