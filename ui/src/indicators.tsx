// The Indicators column: one symbol per indicator the engine reports for a task (names from
// `Calc::indicators`, most important first), the legend, and which indicators the plan shows.
import { tx } from "./i18n";
import { For, Show } from "solid-js";
import { out, act, openDialog, setFilter, cols, saveCols, toast } from "./store";
import { Dialog } from "./ui";

/** [name, group, meaning, SVG body in a 16 × 16 box]. */
export const INDICATORS: [string, string, string, string][] = [
  ["Complete", "Status", "100% complete.", `<circle cx="8" cy="8" r="6.5" fill="#2E9D57"/><path d="M5 8.2l2 2 4-4.4" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>`],
  ["Late", "Status", "Due by the status date and not finished (or due to start and not started).", `<circle cx="8" cy="8" r="6.3" fill="#FBE3E0" stroke="#D64545" stroke-width="1.4"/><path d="M8 4.5V8l2.4 1.6" fill="none" stroke="#D64545" stroke-width="1.5" stroke-linecap="round"/>`],
  ["Deadline missed", "Status", "Forecast to finish after its deadline.", `<path d="M8 13.5L3 6.5h10z" fill="#D64545"/><path d="M8 2v4.5" stroke="#D64545" stroke-width="1.6"/><path d="M3 15h10" stroke="#D64545" stroke-width="1.4"/>`],
  ["Critical", "Logic", "On the critical path: a delay moves the finish.", `<path d="M9.5 1.5L3.5 9h4l-1 5.5 6-7.5h-4z" fill="#D64545" stroke="#9B2C2C" stroke-width=".6" stroke-linejoin="round"/>`],
  ["Negative float", "Logic", "Total float below zero: the plan cannot meet a date it is held to.", `<rect x="1.5" y="3.5" width="13" height="9" rx="1" fill="#FBE3E0" stroke="#D64545" stroke-width="1.3"/><path d="M5 8h6" stroke="#D64545" stroke-width="1.8" stroke-linecap="round"/>`],
  ["Behind plan", "Status", "Under way or due, with less % complete than planned at the status date.", `<path d="M8 13.5L1.8 3h12.4z" fill="#FBEFD5" stroke="#B7791F" stroke-width="1.3" stroke-linejoin="round"/><path d="M8 5.5v3.5" stroke="#B7791F" stroke-width="1.5" stroke-linecap="round"/>`],
  ["On time", "Status", "Under way with at least the planned % complete.", `<circle cx="8" cy="8" r="6.3" fill="#DDF2E5" stroke="#2E9D57" stroke-width="1.4"/><circle cx="8" cy="8" r="2.4" fill="#2E9D57"/>`],
  ["Must Start On", "Constraints", "A fixed start date (inflexible constraint).", cal("#D64545", "#FBE3E0", "S")],
  ["Must Finish On", "Constraints", "A fixed finish date (inflexible constraint).", cal("#D64545", "#FBE3E0", "F")],
  ["Start No Earlier Than", "Constraints", "Held to start on or after a date (flexible constraint).", cal("#2F6FD0", "#CFE0FA", "S")],
  ["Finish No Earlier Than", "Constraints", "Held to finish on or after a date (flexible constraint).", cal("#2F6FD0", "#CFE0FA", "F")],
  ["Start No Later Than", "Constraints", "Must start on or before a date.", cal("#B7791F", "#FBEFD5", "S")],
  ["Finish No Later Than", "Constraints", "Must finish on or before a date.", cal("#B7791F", "#FBEFD5", "F")],
  ["As Late As Possible", "Constraints", "Scheduled as late as its successors allow.", cal("#5B6878", "#ECEDE8", "L")],
  ["Expected Finish", "Constraints", "Has an Expected Finish: once started, its remaining work ends on that date.", `<path d="M3 2v12" stroke="#7A4FC4" stroke-width="1.5" stroke-linecap="round"/><path d="M3.5 2.5h9l-2 3 2 3h-9z" fill="#E4D9F7" stroke="#7A4FC4" stroke-width="1.2" stroke-linejoin="round"/>`],
  ["Deadline", "Constraints", "Has a deadline it is forecast to meet.", `<path d="M8 13.5L3 6.5h10z" fill="#2E9D57"/><path d="M8 2v4.5" stroke="#2E9D57" stroke-width="1.6"/><path d="M3 15h10" stroke="#2E9D57" stroke-width="1.4"/>`],
  ["Out of sequence", "Logic", "Started before a finish-to-start predecessor finished.", `<path d="M2 5.5h9M8.5 3l2.5 2.5L8.5 8" fill="none" stroke="#E07A1F" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/><path d="M14 10.5H5M7.5 8L5 10.5 7.5 13" fill="none" stroke="#E07A1F" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`],
  ["Open end", "Logic", "No predecessor or no successor: a delay may not show where it should.", `<rect x="1.5" y="6" width="7" height="4" rx="1" fill="#ECEDE8" stroke="#5B6878" stroke-width="1.2"/><path d="M9 8h3" stroke="#5B6878" stroke-width="1.4" stroke-dasharray="1.4 1.2"/><circle cx="13.5" cy="8" r="1.3" fill="none" stroke="#5B6878" stroke-width="1.2"/>`],
  ["Progress from another plan", "Logic", "Mirrors a task in another plan (start-to-start and finish-to-finish to it): its dates and its progress come from there with Update Links.", `<rect x="1.5" y="3" width="9" height="4" rx="1" fill="#7A4FC4"/><rect x="5.5" y="9" width="9" height="4" rx="1" fill="none" stroke="#7A4FC4" stroke-width="1.4"/><path d="M12 7.5V5H9" fill="none" stroke="#7A4FC4" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>`],
  ["Stale link", "Logic", "A link to another plan that the last update could not follow (the plan was not found, or two files could be it): it keeps its last dates until you choose the file in Linked Plans.", `<path d="M14 8H4.5M7.5 5L4.5 8l3 3" fill="none" stroke="#C0392B" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/><path d="M2 4v8" stroke="#C0392B" stroke-width="1.6" stroke-linecap="round"/><circle cx="12.5" cy="12.5" r="2.6" fill="#C0392B"/><path d="M12.5 11.2v1.6" stroke="#fff" stroke-width="1.1" stroke-linecap="round"/>`],
  ["Driven by another plan", "Logic", "Waits for a task in another plan (a link between plans).", `<path d="M14 8H4.5M7.5 5L4.5 8l3 3" fill="none" stroke="#7A4FC4" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/><path d="M2 4v8" stroke="#7A4FC4" stroke-width="1.6" stroke-linecap="round"/>`],
  ["Manually scheduled", "Task type", "Stays where you put it: links do not move it.", `<path d="M10.5 1.8l3.7 3.7-2 .6-2.6 2.6.3 2.7-1.4 1.4-2.3-2.3L3 13.4l-.4-.4 2.9-3.2-2.3-2.3 1.4-1.4 2.7.3 2.6-2.6z" fill="#ECEDE8" stroke="#5B6878" stroke-width="1.1" stroke-linejoin="round"/>`],
  ["Inactive", "Task type", "Inactive: kept in the plan but not scheduled or counted.", `<circle cx="8" cy="8" r="6.2" fill="none" stroke="#8A94A3" stroke-width="1.4"/><path d="M3.6 12.4l8.8-8.8" stroke="#8A94A3" stroke-width="1.4"/>`],
  ["Milestone", "Task type", "A milestone (no duration).", `<path d="M8 2l6 6-6 6-6-6z" fill="#0C1A2B"/>`],
  ["Level of effort", "Task type", "Level of effort: spans the tasks it hangs between.", `<path d="M1.5 6.5h13v3h-13z" fill="#CFE0FA" stroke="#2F6FD0" stroke-width="1.1"/><path d="M1.5 4v8M14.5 4v8" stroke="#2F6FD0" stroke-width="1.4"/>`],
  ["Split", "Task type", "Split: its work has a gap.", `<rect x="1" y="6" width="5" height="4" fill="#2F6FD0"/><rect x="10" y="6" width="5" height="4" fill="#2F6FD0"/><path d="M6.5 8h3" stroke="#2F6FD0" stroke-width="1" stroke-dasharray="1 1"/>`],
  ["Notes", "Content", "Has notes.", `<path d="M3 1.8h7l3 3v9.4H3z" fill="#FFF6D6" stroke="#B7791F" stroke-width="1.2" stroke-linejoin="round"/><path d="M5.3 7h5.4M5.3 9.5h5.4M5.3 12h3.4" stroke="#B7791F" stroke-width="1"/>`],
  ["Documents", "Content", "Has documents or a link.", `<path d="M10.5 4.5L5.7 9.3a1.6 1.6 0 0 0 2.3 2.3l5-5a3 3 0 0 0-4.3-4.3l-5.2 5.2a4.4 4.4 0 0 0 6.2 6.2l3.8-3.8" fill="none" stroke="#2F6FD0" stroke-width="1.3" stroke-linecap="round"/>`],
  ["Steps", "Content", "Has steps (a checklist that measures progress).", `<path d="M2 4l1.3 1.3L5.6 3M2 9l1.3 1.3L5.6 8" fill="none" stroke="#2E9D57" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/><path d="M7.5 4.3h6.5M7.5 9.3h6.5M7.5 13.3h6.5" stroke="#5B6878" stroke-width="1.3" stroke-linecap="round"/><rect x="2" y="12" width="2.6" height="2.6" fill="none" stroke="#5B6878" stroke-width="1"/>`],
  ["Risks", "Content", "Linked to a risk in the risk register.", `<path d="M8 1.8L1.3 14h13.4z" fill="#FFF6D6" stroke="#E07A1F" stroke-width="1.3" stroke-linejoin="round"/><path d="M8 6.3v3.6" stroke="#E07A1F" stroke-width="1.5" stroke-linecap="round"/><circle cx="8" cy="11.9" r=".9" fill="#E07A1F"/>`],
  ["Flag", "Content", "One of your flag fields is ticked.", `<path d="M3.5 1.5v13" stroke="#0C1A2B" stroke-width="1.4" stroke-linecap="round"/><path d="M4 2h9l-2.2 3.2L13 8.4H4z" fill="#D64545"/>`],
  ["Calendars never meet", "Resources", "A person on it works at times its own calendar never does: its own calendar was used for them. Change the task's or the person's calendar.", `<rect x="1.5" y="2.8" width="13" height="11.7" rx="1" fill="#FBE3E0" stroke="#D64545" stroke-width="1.2"/><path d="M1.5 5.8h13" stroke="#D64545" stroke-width="1.2"/><path d="M5 8.5l5 4M10 8.5l-5 4" stroke="#D64545" stroke-width="1.5" stroke-linecap="round"/>`],
  ["Over-allocated resource", "Resources", "A person on it has more work than time somewhere.", `<circle cx="7" cy="5" r="2.6" fill="#FBE3E0" stroke="#D64545" stroke-width="1.2"/><path d="M2.3 14a4.7 4.7 0 0 1 9.4 0z" fill="#FBE3E0" stroke="#D64545" stroke-width="1.2" stroke-linejoin="round"/><path d="M13.5 3v5.5" stroke="#D64545" stroke-width="1.6" stroke-linecap="round"/><circle cx="13.5" cy="11" r=".95" fill="#D64545"/>`],
];
function cal(c: string, fill: string, letter: string) {
  return `<rect x="1.5" y="2.8" width="13" height="11.7" rx="1" fill="${fill}" stroke="${c}" stroke-width="1.2"/><path d="M1.5 5.8h13" stroke="${c}" stroke-width="1.2"/><path d="M4.8 1.5v2.6M11.2 1.5v2.6" stroke="${c}" stroke-width="1.3" stroke-linecap="round"/><text x="8" y="12.9" text-anchor="middle" font-family="IBM Plex Sans, Segoe UI, sans-serif" font-size="6.6" font-weight="700" fill="${c}">${letter}</text>`;
}
const BY = new Map(INDICATORS.map(x => [x[0], x]));
export const indSvg = (name: string, size = 14) => { const x = BY.get(name); return x ? `<svg width="${size}" height="${size}" viewBox="0 0 16 16" aria-hidden="true">${x[3]}</svg>` : ""; };
export const indMeaning = (name: string) => BY.get(name)?.[2] ?? name;
/** Indicators the plan hides (File-level choice kept in the plan's window settings). */
export const hiddenInd = (): string[] => ((out()?.project.ui as { indHidden?: string[] } | undefined)?.indHidden ?? []);
export const setHiddenInd = (v: string[]) => act({ Ui: { key: "indHidden", value: v } });
/** The names a cell shows: the engine's list without the hidden ones, at most four. */
export const shownInd = (text: string, max = 4) => { const h = new Set(hiddenInd()); return text.split("; ").filter(n => n && BY.has(n) && !h.has(n)).slice(0, max); };

/** The symbols of a cell's indicators (the Indicators column). */
export const IndCell = (p: { text: string; max?: number }) => (
  <span class="inds">{shownInd(p.text, p.max ?? 4).map(n => <i title={`${n}: ${indMeaning(n)}`} innerHTML={indSvg(n)} />)}</span>
);

/** View › Indicators: what each symbol means, which ones the column shows, and a filter for each. */
export const indicatorLegend = () => openDialog(() => {
  const hidden = () => new Set(hiddenInd());
  const groups = [...new Set(INDICATORS.map(x => x[1]))];
  const has = () => cols().some(c => c[0] === "indicators" && c[1] > 0);
  return (
    <Dialog title="Indicators" help="indicators" ok={() => true} okText="Close">
      <p class="muted">Each task shows up to four symbols in the Indicators column, the most important first. Untick one to leave it out; Show finds every task that has it.</p>
      <Show when={!has()}><p><button class="btn sm" onClick={() => { saveCols([["indicators", 92], ...cols()]); toast("The Indicators column is now first in this table.", true); }}>Add the Indicators column</button></p></Show>
      <div class="indlegend">
        <For each={groups}>{g => <><h4>{tx(g)}</h4>
          <For each={INDICATORS.filter(x => x[1] === g)}>{([n, , m]) => <label class="indrow">
            <input type="checkbox" checked={!hidden().has(n)} onChange={e => setHiddenInd(e.currentTarget.checked ? hiddenInd().filter(x => x !== n) : [...hiddenInd(), n])} />
            <i innerHTML={indSvg(n, 16)} /><b>{tx(n)}</b><span class="muted">{tx(m)}</span>
            <button class="btn sm" onClick={ev => { ev.preventDefault(); setFilter({ name: n, rules: [{ field: "indicators", test: "contains", value: n, value2: "", or: false }], summaries: true, highlight: false }); }}>Show</button>
          </label>}</For></>}</For>
      </div>
    </Dialog>
  );
});
