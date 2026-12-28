// The sidebar: the views in sections that fold away (kept on this computer), with the plan's registers when it has any.
import { For } from "solid-js";
import { View, view, kept } from "./store";
import { hasModule } from "./contract";
import { regName } from "./tree";
import { C } from "./cmds";
import { Icon } from "./ui";
import { tx, tl } from "./i18n";
import { treeOn, setTreeOn } from "./tree";

type SideView = [View, string, string];
/** The sidebar's views in sections; each section folds away with a click on its name (kept on this computer). */
const SECTIONS: [string, SideView[]][] = [
  [tl("Plan"), [["setup", "v-setup", "Setup"], ["gantt", "v-gantt", "Gantt"], ["network", "v-net", "Network"], ["logic", "v-logic", "Logic"], ["wbs", "v-wbs", "WBS Map"], ["linear", "v-linear", "Location"], ["calendar", "v-cal", "Calendar"], ["taskusage", "v-tusage", "Task Usage"], ["sheets", "v-sheets", "Sheets"]]],
  [tl("Progress"), [["update", "v-update", "Update"], ["tracking", "v-track", "Tracking"], ["board", "v-board", "Board"], ["milestones", "v-ms", "Milestones"], ["lookahead", "v-look", "Look-ahead"], ["timesheet", "v-tsheet", "Timesheet"]]],
  [tl("Resources"), [["ressheet", "v-res", "Resources"], ["resusage", "v-rusage", "Res. Usage"], ["workload", "v-wload", "Workload"], ["manpower", "v-mpower", "Manpower"], ["team", "v-team", "Team"]]],
  [tl("Cost"), [["budget", "v-budget", "Budget"]]],
  [tl("Reports"), [["dashboard", "v-dash", "Dashboard"], ["progress", "v-prog", "Progress"], ["scurve", "v-scurve", "S-Curves"], ["reports", "v-reports", "Reports"], ["builder", "v-builder", "Builder"], ["packs", "v-packs", "Report Packs"], ["portfolio", "v-portfolio", "Portfolio"]]],
  [tl("Risk & quality"), [["checks", "v-checks", "Checks"], ["issues", "v-issues", "Issues"], ["delay", "v-delay", "Delay"], ["risks", "v-risks", "Risks"], ["simrisk", "v-simrisk", "Sched. Risk"], ["ccpm", "v-buffers", "Buffers"]]],
];
const [sideShut, setSideShut] = kept<string[]>("side-closed", []);
/** The sidebar's sections, with Registers when the plan has a module switched on. */
const sections = (): [string, SideView[]][] => {
  // A register renamed in the project tree shows its own name.
  const mods: SideView[] = ([["contract", "v-contract", "Contract"], ["documents", "v-docs", "Documents"], ["procurement", "v-proc", "Procurement"], ["hse", "v-hse", "HSE"]] as SideView[]).filter(m => hasModule(m[0])).map(m => [m[0], m[1], regName(m[0], m[2])] as SideView);
  return [...SECTIONS, ...(mods.length ? [[tl("Registers"), mods] as [string, SideView[]]] : [])];
};
export const side = () => sections().flatMap(s => s[1]);
/** A folded section still shows the view in use, so the sidebar always says where you are. */
export const Side = () => (
  <nav class="side"><button class="stree" classList={{ on: treeOn() }} aria-pressed={treeOn()} title={tx("Project tree: the plan, its subplans, sheets, dashboards, reports, registers and layouts")} onClick={() => setTreeOn(!treeOn())}><Icon n="tree" /><span>{tx("Tree")}</span></button><For each={sections()}>{([h, vs]) => {
    const shut = () => sideShut().includes(h);
    return <div class="sec" classList={{ shut: shut() }}>
      <button class="sech" aria-expanded={!shut()} title={shut() ? tx("Show these views") : tx("Fold these views away")} onClick={() => setSideShut(shut() ? sideShut().filter(x => x !== h) : [...sideShut(), h])}><span>{tx(h)}</span><b>{shut() ? "▸" : "▾"}</b></button>
      <For each={vs.filter(x => !shut() || view() === x[0])}>{x => <button class="sv" classList={{ on: view() === x[0] }} onClick={() => C.view(x[0])} title={tx(x[2])}><Icon n={x[1]} /><span>{tx(x[2])}</span></button>}</For>
    </div>;
  }}</For></nav>
);

