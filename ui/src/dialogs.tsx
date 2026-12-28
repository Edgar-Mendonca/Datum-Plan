// Dialogs: information, settings and editors.
import { monName, term, tx, tl, t } from "./i18n";
import { For, Show, createSignal, createMemo, createEffect, createResource, Index, JSX, onCleanup } from "solid-js";
import { createStore, produce } from "solid-js/store";
import { Calendar, CustomDef, Filter, Rule, Out, iso, dateDay, invoke, LevelPreview, fmtAt, Changes, Trend, fmtDay, isoLong, DashLimits } from "./api";
import { actGroup, kept, allCols, saveAll, deleteCol, act, call, closeDialog, cols, fields, filter, group, openDialog, out, P, saveCols, setFilter, setGroup, setSort, sort, toast, setOut, useTable, tables, table, opts, setBackstage, grid, query, ghost, setGhost } from "./store";
import { ChartBox, line } from "./charts";
import { Dialog, Row, Text, Pick, Check, Tabs, askText, askYes } from "./ui";
import * as F from "./fmt";
import { TaskTab, useInfo, TABS } from "./details";
import { Impact } from "./moved";
import { series as palette } from "./palette";

const KINDS = ["text", "number", "flag", "date", "cost", "duration", "start", "finish", "outline"];
const COUNT: Record<string, number> = { text: 30, number: 20, flag: 20, date: 10, cost: 10, duration: 10, start: 10, finish: 10, outline: 10 };
const TESTS = ["equals", "does not equal", "is greater than", "is greater than or equal to", "is less than", "is less than or equal to", "is within", "is not within", "contains", "does not contain", "contains exactly"];
const fieldOpts = () => fields().task.map(f => [f.key, term(f.name)] as [string, string]);

// ---------- Task Information ----------
export const taskInfo = (uid: number, start = "general") => openDialog(() => {
  const [tab, setTab] = createSignal(start);
  const [info] = useInfo(() => uid);
  return (
    <Dialog title="Task Information" wide help="taskinfo">
      <Show when={info()}>{i => <>
        <div class="tihead"><b>{i().task.code}</b> {i().task.name}</div>
        <Tabs tabs={TABS.filter(t => t[0] !== "risks")} on={tab()} set={setTab} />
        <div class="dbody tibody"><TaskTab info={i()} tab={tab()} /></div>
      </>}</Show>
    </Dialog>
  );
});

/** Every field of a task (an inspector / task form with all fields). */
export const inspect = (uid?: number) => uid && openDialog(() => {
  const [info] = useInfo(() => uid);
  const [find, setFind] = createSignal("");
  return (
    <Dialog title="Inspect task: all fields" wide>
      <input class="find" placeholder="Find a field" value={find()} onInput={e => setFind(e.currentTarget.value)} />
      <div class="fieldlist"><Show when={info()}>{i => <table class="tbl"><tbody>
        <For each={i().fields.filter(f => (f[3] || find()) && (f[1] + f[2]).toLowerCase().includes(find().toLowerCase()))}>{f => <tr><td class="muted">{tx(f[2])}</td><td>{term(f[1])}</td><td><b>{f[3]}</b></td></tr>}</For>
      </tbody></table>}</Show></div>
    </Dialog>
  );
});

// ---------- Project Information ----------
export const projectInfo = () => openDialog(() => {
  const p = P();
  const [v, setV] = createStore({ name: p.name, start: p.start, status: p.status ?? "", calendar: p.calendar, day_hours: p.day_min / 60, manual_default: p.manual_default,
    code: p.code, description: p.description, client: p.client, manager: p.manager, location: p.location, company: p.company, limits: p.limits ? JSON.parse(JSON.stringify(p.limits)) as DashLimits : null });
  const s = out()!.summary;
  const op = () => ({ Batch: [
    { Project: { name: v.name, start: v.start, status: v.status, calendar: v.calendar, day_hours: +v.day_hours, manual_default: v.manual_default } },
    ...(["code", "description", "client", "manager", "location", "company"] as const).map(k => ({ ProjectSet: { field: k, value: v[k] } })),
    ...(v.limits && JSON.stringify(v.limits) !== JSON.stringify(p.limits) ? [{ ProjectSet: { field: "limits", value: v.limits } }] : []),
  ] });
  // The dashboard's status limits: two numbers a row (on track, behind), and the near-critical float.
  const lim = (k: "idx" | "pts" | "days", i: 0 | 1) => <input class="num" type="number" step={k === "idx" ? 0.01 : 1} min="0" value={v.limits![k][i]} onChange={e => setV("limits", k, i, +e.currentTarget.value)} />;
  return (
    <Dialog title={`Project Information for '${p.name}'`} wide ok={() => act(op())}>
      <div class="cols2">
        <div class="form">
          <Row label="Project name"><Text value={v.name} set={x => setV("name", x)} /></Row>
          <Row label="Project code"><Text value={v.code} set={x => setV("code", x)} /></Row>
          <Row label="Start date"><Text type="date" value={v.start} set={x => setV("start", x)} /></Row>
          <Row label="Status date"><Text type="date" value={v.status} set={x => setV("status", x)} /></Row>
          <Row label="Calendar"><Pick value={v.calendar} set={x => setV("calendar", x)} options={p.calendars.map(c => c.name)} /></Row>
          <Row label="Hours in a day (for durations)"><Text type="number" value={v.day_hours} set={x => setV("day_hours", +x)} /></Row>
          <Row label=""><span class="muted">How many working hours a duration of "1 day" means. It changes how durations read, not the dates: the working hours themselves are in the calendar (Project › Change Working Time).</span></Row>
          <Row label="Unfinished work"><span class="inline">{tx(keepState())} <button class="btn sm" onClick={() => keepDates()}>Change…</button></span></Row>
          <Row label="New tasks"><Pick value={v.manual_default ? "m" : "a"} set={x => setV("manual_default", x === "m")} options={[["a", "Auto scheduled"], ["m", "Manually scheduled"]]} /></Row>
        </div>
        <div class="form">
          <Row label="Client"><Text value={v.client} set={x => setV("client", x)} /></Row>
          <Row label="Manager"><Text value={v.manager} set={x => setV("manager", x)} /></Row>
          <Row label="Company"><Text value={v.company} set={x => setV("company", x)} /></Row>
          <Row label="Location"><Text value={v.location} set={x => setV("location", x)} /></Row>
          <Row label="Description"><textarea value={v.description} onChange={e => setV("description", e.currentTarget.value)} /></Row>
        </div>
      </div>
      <Show when={v.limits}><h4>Dashboard status</h4>
        <table class="tbl dlim"><thead><tr><th /><th>On track</th><th>Behind</th></tr></thead><tbody>
          <tr><td>SPI and CPI</td><td>≥ {lim("idx", 0)}</td><td>&lt; {lim("idx", 1)}</td></tr>
          <tr><td>Progress behind plan (points)</td><td>≤ {lim("pts", 0)}</td><td>&gt; {lim("pts", 1)}</td></tr>
          <tr><td>Finish after the baseline (working days)</td><td>≤ {lim("days", 0)}</td><td>&gt; {lim("days", 1)}</td></tr>
        </tbody></table>
        <div class="form"><Row label="Near-critical: total float up to (days)"><input class="num" type="number" min="0" value={v.limits!.near} onChange={e => setV("limits", "near", +e.currentTarget.value)} /></Row></div>
        <p class="muted">Between the two limits a figure is to Watch. The Project Dashboard and its visuals use these for this plan.</p></Show>
      <Impact op={op} />
      <Show when={p.import}><p><button class="btn sm" onClick={() => importReport()}>Import Report…</button> <span class="muted">What Datum Plan noticed when it imported {p.import!.file}:</span></p></Show>
      <h4>Statistics</h4>
      <table class="tbl stats"><thead><tr><th /><th>Start</th><th>Finish</th></tr></thead><tbody>
        <tr><td>Current</td><td>{s.start}</td><td>{s.finish}</td></tr><tr><td>Baseline</td><td>—</td><td>{s.bl_finish || "—"}</td></tr><tr><td>Variance</td><td /><td>{s.var_finish || "—"}</td></tr>
      </tbody></table>
      <p class="muted blset">{p.baseline_dates?.["0"] ? `Baseline set on ${isoLong(p.baseline_dates["0"])}.` : s.baselines?.includes(0) ? "Baseline set (the date it was saved is not known: it was saved before Datum Plan 0.13.3)." : "No baseline yet: Progress › Set Baseline saves one."}</p>
      <table class="tbl stats"><thead><tr><th>Duration</th><th>Work</th><th>Cost</th><th>Complete</th><th>Tasks</th><th>PV</th><th>EV</th><th>AC</th></tr></thead>
        <tbody><tr><td>{s.dur}</td><td>{s.work}</td><td>{s.cost}</td><td>{Math.round(s.pct)}%</td><td>{s.done} / {s.tasks}</td><td>{s.pv}</td><td>{s.ev}</td><td>{s.ac}</td></tr></tbody></table>
    </Dialog>
  );
});

// ---------- Resource Information ----------
export const resourceInfo = (uid: number) => openDialog(() => {
  const r = () => P().resources.find(x => x.uid === uid)!;
  const [tab, setTab] = createSignal("general");
  const [tables, setTables] = createStore<any[][]>(JSON.parse(JSON.stringify(r().tables.length ? r().tables : [[{ from: null, std: r().rate, ovt: r().ovt, per_use: r().per_use }]])));
  const [avail, setAvail] = createStore<any[]>(JSON.parse(JSON.stringify(r().avail)));
  const [leave, setLeave] = createStore<any[]>(JSON.parse(JSON.stringify(r().exceptions ?? [])));
  const [t, setT] = createSignal(0);
  return (
    <Dialog title={`Resource Information: ${r().name}`} wide ok={() => act({ Batch: [{ ResJson: { uid, field: "tables", value: tables } }, { ResJson: { uid, field: "avail", value: avail } }, { ResJson: { uid, field: "exceptions", value: leave.filter(x => x.from && x.to) } }] })}>
      <Tabs tabs={[["general", "General"], ["work", "Working Time"], ["costs", "Costs"], ["avail", "Availability"], ["notes", "Notes"]]} on={tab()} set={setTab} />
      <div class="dbody tibody">
        <Show when={tab() === "general"}><div class="form">
          <For each={[["name", "Name"], ["initials", "Initials"], ["group", "Group"], ["code", "Code"], ["email", "Email"], ["label", "Material label"]] as [string, string][]}>{([k, l]) =>
            <Row label={l}><Text value={(r() as any)[k]} set={x => act({ ResSet: { uid, field: k, value: x } })} /></Row>}</For>
          <Row label="Type"><Pick value={r().kind} set={x => act({ ResSet: { uid, field: "kind", value: x } })} options={["Work", "Material", "Cost"]} /></Row>
          <Row label="Max units"><Text value={`${Math.round(r().max * 100)}%`} set={x => act({ ResSet: { uid, field: "max", value: x } })} /></Row>
          <Row label="Base calendar"><Pick value={r().cal ?? ""} set={x => act({ ResJson: { uid, field: "cal", value: x || null } })} options={[["", "(project calendar)"], ...P().calendars.map(c => [c.name, c.name] as [string, string])]} /></Row>
        </div></Show>
        <Show when={tab() === "costs"}>
          <div class="ptools">Cost rate table <Index each={["A", "B", "C", "D", "E"]}>{(l, k) => <button class="btn sm" classList={{ pri: t() === k }} onClick={() => { if (!tables[k]) setTables(k, [{ from: null, std: 0, ovt: 0, per_use: 0 }]); setT(k); }}>{l()}</button>}</Index></div>
          <table class="tbl"><thead><tr><th>Effective date</th><th>Standard rate</th><th>Overtime rate</th><th>Per use cost</th><th /></tr></thead><tbody>
            <For each={tables[t()] ?? []}>{(x, k) => <tr>
              <td><input type="date" value={x.from ?? ""} disabled={k() === 0} onChange={e => setTables(t(), k(), "from", e.currentTarget.value || null)} /></td>
              <td><input type="number" value={x.std} onChange={e => setTables(t(), k(), "std", +e.currentTarget.value)} /></td>
              <td><input type="number" value={x.ovt} onChange={e => setTables(t(), k(), "ovt", +e.currentTarget.value)} /></td>
              <td><input type="number" value={x.per_use} onChange={e => setTables(t(), k(), "per_use", +e.currentTarget.value)} /></td>
              <td><button class="x" disabled={k() === 0} onClick={() => setTables(t(), v => v.filter((_, j) => j !== k()))}>×</button></td></tr>}</For>
            <tr class="add"><td colspan="5"><button class="btn sm" onClick={() => setTables(t(), v => [...(v ?? []), { from: iso(dateDay(new Date())), std: 0, ovt: 0, per_use: 0 }])}>+ Rate change</button></td></tr>
          </tbody></table><p class="muted">Assignments use table A unless set otherwise. Rates change on their effective dates.</p>
        </Show>
        <Show when={tab() === "avail"}>
          <table class="tbl"><thead><tr><th>Available from</th><th>Available to</th><th>Units</th><th /></tr></thead><tbody>
            <For each={avail}>{(x, k) => <tr><td><input type="date" value={x.from ?? ""} onChange={e => setAvail(k(), "from", e.currentTarget.value || null)} /></td>
              <td><input type="date" value={x.to ?? ""} onChange={e => setAvail(k(), "to", e.currentTarget.value || null)} /></td>
              <td><input type="number" value={x.max * 100} onChange={e => setAvail(k(), "max", +e.currentTarget.value / 100)} />%</td>
              <td><button class="x" onClick={() => setAvail(v => v.filter((_, j) => j !== k()))}>×</button></td></tr>}</For>
            <tr class="add"><td colspan="4"><button class="btn sm" onClick={() => setAvail(v => [...v, { from: null, to: null, max: 1 }])}>+ Period</button></td></tr>
          </tbody></table>
        </Show>
        <Show when={tab() === "work"}>
          <div class="form"><Row label="Base calendar"><Pick value={r().cal ?? ""} set={x => act({ ResJson: { uid, field: "cal", value: x || null } })} options={[["", "(project calendar)"], ...P().calendars.map(c => [c.name, c.name] as [string, string])]} /></Row></div>
          <table class="tbl"><thead><tr><th>Leave or exception</th><th>From</th><th>To</th><th>Hours</th><th /></tr></thead><tbody>
            <For each={leave}>{(x, k) => <tr><td><input value={x.name} placeholder="Annual leave" onChange={e => setLeave(k(), "name", e.currentTarget.value)} /></td>
              <td><input type="date" value={x.from ?? ""} onChange={e => setLeave(k(), "from", e.currentTarget.value)} /></td>
              <td><input type="date" value={x.to ?? ""} onChange={e => setLeave(k(), "to", e.currentTarget.value)} /></td>
              <td><select onChange={e => setLeave(k(), "hours", e.currentTarget.value === "am" ? [[480, 720]] : e.currentTarget.value === "pm" ? [[780, 1020]] : [])}>
                <option value="off" selected={!x.hours?.length}>Not working</option><option value="am" selected={x.hours?.[0]?.[0] === 480 && x.hours.length === 1}>Mornings only</option><option value="pm" selected={x.hours?.[0]?.[0] === 780}>Afternoons only</option></select></td>
              <td><button class="x" onClick={() => setLeave(v => v.filter((_, j) => j !== k()))}>×</button></td></tr>}</For>
            <tr class="add"><td colspan="5"><button class="btn sm" onClick={() => setLeave(v => [...v, { name: "Leave", from: iso(dateDay(new Date())), to: iso(dateDay(new Date())), hours: [] }])}>+ Leave or exception</button></td></tr>
          </tbody></table>
          <p class="muted">{P().opts.res_cals ? "This person's tasks are scheduled on their base calendar with these days off, and the workload counts only the time they are available." : "Turn on resource calendars in Schedule Options (Project tab) for this person's leave to move their tasks. Until then it is kept but not used."}</p>
        </Show>
        <Show when={tab() === "notes"}><textarea class="dnotes" value={r().notes} onChange={e => act({ ResSet: { uid, field: "notes", value: e.currentTarget.value } })} /></Show>
      </div>
    </Dialog>
  );
});

// ---------- Change Working Time (calendars) ----------
const hm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const parseHours = (s: string): [number, number][] => s.split(",").map(x => x.trim()).filter(Boolean).map(x => { const [a, b] = x.split("-").map(t => { const [h, m] = t.trim().split(":").map(Number); return h * 60 + (m || 0); }); return [a, b] as [number, number]; });
const fmtHours = (h: [number, number][]) => h.map(([a, b]) => `${hm(a)}-${hm(b)}`).join(", ");
export const calendars = (start?: string) => openDialog(() => {
  const [name, setName] = createSignal(start && P().calendars.some(c => c.name === start) ? start : P().calendar);
  const cal = () => P().calendars.find(c => c.name === name()) ?? P().calendars[0];
  const [draft, setDraft] = createStore<Calendar>(JSON.parse(JSON.stringify(cal())));
  const load = (n: string) => { setName(n); setDraft(JSON.parse(JSON.stringify(cal()))); };
  const save = () => act({ CalPut: { old: name(), cal: draft } }).then(ok => { if (ok) setName(draft.name); return ok; });
  return (
    <Dialog title="Change Working Time" wide help="calendars" ok={save}>
      <div class="ptools">
        For calendar <Pick value={name()} set={load} options={P().calendars.map(c => c.name)} />
        <button class="btn sm" onClick={async () => { const n = await askText("Create New Calendar", "Name", "New calendar"); if (n && await act({ CalPut: { old: null, cal: { ...JSON.parse(JSON.stringify(draft)), name: n } } })) load(n); }}>Create New Calendar…</button>
        <button class="btn sm" onClick={async () => { if ((name() === P().calendar || await askYes("Delete Calendar", `Delete the calendar "${name()}"? Tasks and resources that use it go back to the project calendar.`, "Delete")) && await act({ CalDelete: { name: name() } })) load(P().calendar); }}>Delete</button>
        <span class="grow" /><label>Name <input value={draft.name} onChange={e => setDraft("name", e.currentTarget.value)} /></label>
      </div>
      <div class="cols2">
        <div><h4>Work weeks</h4><table class="tbl"><tbody>
          <For each={["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]}>{(d, k) => <tr>
            <td>{d}</td><td><input type="checkbox" checked={draft.week[k()].length > 0} onChange={e => setDraft("week", k(), e.currentTarget.checked ? [[480, 720], [780, 1020]] : [])} /></td>
            <td><input value={fmtHours(draft.week[k()])} placeholder="Nonworking" onChange={e => setDraft("week", k(), parseHours(e.currentTarget.value))} /></td></tr>}</For>
        </tbody></table><p class="muted">Working times like 08:00-12:00, 13:00-17:00. 24 hours: 00:00-24:00.</p></div>
        <div><h4>Exceptions (holidays, special working days)</h4><table class="tbl"><thead><tr><th>Name</th><th>From</th><th>To</th><th>Working times</th><th /></tr></thead><tbody>
          <For each={draft.exceptions}>{(x, k) => <tr>
            <td><input value={x.name} onChange={e => setDraft("exceptions", k(), "name", e.currentTarget.value)} /></td>
            <td><input type="date" value={x.from} onChange={e => setDraft("exceptions", k(), "from", e.currentTarget.value)} /></td>
            <td><input type="date" value={x.to} onChange={e => setDraft("exceptions", k(), "to", e.currentTarget.value)} /></td>
            <td><input value={fmtHours(x.hours)} placeholder="Nonworking" onChange={e => setDraft("exceptions", k(), "hours", parseHours(e.currentTarget.value))} /></td>
            <td><button class="x" onClick={() => setDraft("exceptions", v => v.filter((_, j) => j !== k()))}>×</button></td></tr>}</For>
          <tr class="add"><td colspan="5"><button class="btn sm" onClick={() => { const d = iso(dateDay(new Date())); setDraft("exceptions", v => [...v, { name: "Holiday", from: d, to: d, hours: [] }]); }}>+ Exception</button></td></tr>
        </tbody></table></div>
      </div>
      <Impact op={() => ({ CalPut: { old: name(), cal: JSON.parse(JSON.stringify(draft)) } })} />
      <h4>Weather (Schedule Risk)</h4>
      <p class="muted">The share of working days lost to weather in each month. The plan's dates do not change; in each Schedule Risk run every working day on this calendar is lost with its month's chance.</p>
      <table class="tbl weather"><thead><tr><For each={[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]}>{m => <th class="r">{monName(m)}</th>}</For></tr></thead><tbody><tr>
        <For each={Array.from({ length: 12 }, (_, k) => k)}>{k => <td><input type="number" min="0" max="100" step="5" style={{ width: "52px" }} placeholder="0" value={draft.weather?.[k] || ""}
          onChange={e => { const w = [...(draft.weather?.length === 12 ? draft.weather : Array(12).fill(0))]; w[k] = Math.min(100, Math.max(0, +e.currentTarget.value || 0)); setDraft("weather", w.some(x => x > 0) ? w : []); }} />%</td>}</For>
      </tr></tbody></table>
    </Dialog>
  );
});

// ---------- Schedule Options ----------
/** Schedule Options; Leveling Options (`level`) shows only the leveling settings of the same dialog. */
export const scheduleOptions = (level = false) => openDialog(() => {
  const [o, setO] = createStore({ ...P().opts });
  const op = () => ({ ProjectSet: { field: "opts", value: { ...o, critical_float: Math.round(+o.critical_float) } } });
  return (
    <Dialog title={level ? "Leveling Options" : "Schedule Options"} help={level ? "leveling" : "change"} ok={() => act(op())}>
      <div class="form"><Show when={!level}>
        <Row label="Unfinished work, not started"><Pick value={o.keep_unstarted ? "keep" : "move"} set={x => setO("keep_unstarted", x === "keep")} options={KEEP_OPTS} /></Row>
        <Row label="Unfinished work, started"><Pick value={o.keep_started ? "keep" : "move"} set={x => setO("keep_started", x === "keep")} options={KEEP_OPTS} /></Row>
        <Show when={o.keep_unstarted || o.keep_started}><Row label=""><span class="muted">Work that stays on its planned dates when the status date passes it is shown late and listed in Check Schedule (Invalid dates). Its dates change only when you enter progress or actuals, or edit the plan.</span></Row></Show>
        <Row label="Out-of-sequence progress"><Pick value={o.retained ? "r" : "p"} set={x => setO("retained", x === "r")} options={[["r", "Retained logic"], ["p", "Progress override"]]} /></Row>
        <Row label=""><span class="muted">{o.retained ? "Retained logic: a task started before its predecessors finished still waits for them to finish its remaining work (later, safer dates)." : "Progress override: a task started before its predecessors finished goes on as if the links were met (earlier dates)."}</span></Row>
        <Row label="Critical tasks"><Pick value={o.longest_path ? "lp" : "tf"} set={x => setO("longest_path", x === "lp")} options={[["tf", "Total float ≤ limit"], ["lp", "Longest path"]]} /></Row>
        <Row label="Critical when float ≤ (days)"><Text type="number" value={o.critical_float / P().day_min} set={x => setO("critical_float", +x * P().day_min)} /></Row>
        <Row label="Lag calendar"><Pick value={o.lag_cal} set={x => setO("lag_cal", x)} options={[["Successor", "Successor's calendar"], ["Predecessor", "Predecessor's calendar"], ["H24", "24-hour calendar"], ["Project", "Project calendar"]]} /></Row>
        <Row label="Float paths"><Text type="number" value={o.float_paths} set={x => setO("float_paths", +x)} /></Row>
        <Row label="New tasks"><Pick value={o.task_type_default} set={x => setO("task_type_default", x)} options={[["FixedDuration", "Fixed Duration"], ["FixedUnits", "Fixed Units"], ["FixedWork", "Fixed Work"]]} /></Row>
        <Row label=""><Check label="New tasks are effort driven" value={o.effort_default} set={x => setO("effort_default", x)} /></Row>
        <Row label="Resource calendars"><Check label="People's own calendars and leave drive their tasks' dates" value={!!o.res_cals} set={x => setO("res_cals", x)} /></Row>
        <Row label=""><Check label="Schedule from the project finish date" value={o.from_finish} set={x => setO("from_finish", x)} /></Row>
        <Row label="Finish date"><Text type="date" value={o.finish_date} disabled={!o.from_finish} set={x => setO("finish_date", x || null)} /></Row>
        <Row label=""><Check label="Calculate multiple critical paths" value={!!o.multi_critical} set={x => setO("multi_critical", x)} /></Row>
        <Show when={o.multi_critical}><Row label=""><span class="muted">Each chain of tasks that ends in the plan ends its own critical path: a task with no successor has no float, even when it finishes before the project does.</span></Row></Show>
        <Row label=""><Check label="Show open-ended tasks as critical" value={o.open_ends_critical} set={x => setO("open_ends_critical", x)} /></Row>
        </Show>
        <Row label="Leveling order"><Pick value={o.level_order} set={x => setO("level_order", x)} options={[["Standard", "Standard"], ["Priority", "Priority, Standard"], ["IdOnly", "ID only"]]} /></Row>
        <Row label=""><Check label="Level only within available slack" value={o.level_within_slack} set={x => setO("level_within_slack", x)} /></Row>
      </div>
      <Show when={!level}><Impact op={op} /></Show>
      <Show when={level}><p class="muted">The other scheduling settings are in Schedule › Schedule Options.</p></Show>
    </Dialog>
  );
});

// ---------- Baselines, update, split, snapshot ----------
export const setBaseline = (uids: number[], clear0 = false) => openDialog(() => {
  // The baseline number and Entire project / Selected tasks are as you last chose them.
  const [n, setN] = kept("dlg-bl-n", 0), [all, setAll0] = kept("dlg-bl-all", true), [clear, setClear] = createSignal(clear0);
  const setAll = (v: boolean) => setAll0(uids.length ? v : true);
  // The project's other open plans (master and subplans) can take the same baseline in one go.
  const [gn] = createResource(() => call<number>("group_size")), [subs, setSubs] = kept("dlg-bl-subs", true);
  const many = () => all() && (gn() ?? 1) > 1 && subs();
  // Clearing can take every baseline at once (n = -1).
  const ok = async () => {
    if (!(await ask())) return false;
    const one = (k: number) => ({ Baseline: { uids: all() ? [] : uids, clear: clear(), n: k } });
    const op = clear() && n() < 0 ? { Batch: Array.from({ length: 11 }, (_, k) => one(k)) } : one(Math.max(0, n()));
    const what = clear() ? (n() < 0 ? "Every baseline cleared" : "Baseline cleared") : "Baseline saved";
    if (many()) { const names = await actGroup(op); if (names.length) toast(`${what} in ${names.length} plans: ${names.join(", ")}.`, true); return names.length > 0 || false; }
    const r = await act(op); if (r) toast(`${what}.`, true); return r;
  };
  // Each baseline with the day it was saved, or "not set"; saving over one that is set asks first.
  const isSet = (k: number) => !!out()?.summary.baselines?.includes(k) || !!P().baseline_dates?.[k];
  const saved = (k: number) => { const d = P().baseline_dates?.[k]; return d ? t("saved on {0}", isoLong(d)) : isSet(k) ? t("set (date not known)") : t("not set"); };
  const NS = () => [...(clear() ? [["-1", "All baselines"] as [string, string]] : []), ...Array.from({ length: 11 }, (_, k) => [String(k), `${k ? t("Baseline {0}", k) : tx("Baseline")} (${saved(k)})`] as [string, string])];
  const ask = async () => clear() || !isSet(Math.max(0, n())) || await askYes("Set Baseline", `${n() > 0 ? `Baseline ${n()}` : "The baseline"} is already ${saved(Math.max(0, n()))}. Save over it with today's dates? (Undo brings the old one back.)`, "Save Over It");
  return (
    <Dialog title={clear0 ? "Clear Baseline" : "Set Baseline"} help="baselines" ok={ok}>
      <div class="form">
        <Row label="Action"><Pick value={clear() ? "c" : "s"} set={x => { setClear(x === "c"); if (x !== "c" && n() < 0) setN(0); }} options={[["s", "Set baseline"], ["c", "Clear baseline"]]} /></Row>
        <Row label="Baseline"><Pick value={String(!clear() && n() < 0 ? 0 : n())} set={x => setN(+x)} options={NS()} /></Row>
        <Row label="For"><Pick value={all() ? "a" : "s"} set={x => setAll(x === "a")} options={[["a", "Entire project"], ["s", `Selected tasks (${uids.length})`]]} /></Row>
        <Show when={all() && (gn() ?? 1) > 1}><Row label=""><Check label={`Also the project's other open plans (${(gn() ?? 1) - 1} more: master and subplans)`} value={subs()} set={setSubs} /></Row></Show>
      </div>
      <Show when={clear()}><p class="muted">Clearing removes the baseline's dates, durations, work and costs; Undo brings them back.</p></Show>
    </Dialog>
  );
});
type UpdPreview = { progress: number; starts: number; finishes: number; moved: number; kept: number };
/** Update Project: by default it only moves the status date. Recording progress as planned, or
 * rescheduling unfinished work, is a choice of its own, and the dialog says what it will change. */
export const updateProject = () => openDialog(() => {
  const [d, setD] = createSignal(P().status ?? iso(dateDay(new Date()))), [mode, setMode] = createSignal<"status" | "progress" | "reschedule">("status");
  const [pv, setPv] = createSignal<UpdPreview | null>(null);
  const [gn] = createResource(() => call<number>("group_size")), [subs, setSubs] = kept("dlg-sd-subs", true);
  createEffect(() => { const m = mode(), x = d(); setPv(null); if (m !== "status" && x) call<UpdPreview>("update_preview", { through: x, reschedule: m === "reschedule" }).then(r => r && setPv(r)); });
  const what = () => { const p = pv(); if (mode() === "status") return keepMode() === "keep" ? "Only the status date moves: no progress, no actual dates; unfinished work stays on its planned dates." : "No progress and no actual dates are entered, but unfinished work planned before the new status date moves after it unless Keep Dates is on (Progress › Keep Dates)."; if (!p) return "…";
    return mode() === "progress" ? (p.progress ? `Records progress as planned on ${p.progress} task${p.progress === 1 ? "" : "s"}, fills ${p.starts} actual start${p.starts === 1 ? "" : "s"} and ${p.finishes} actual finish${p.finishes === 1 ? "" : "es"}. These are marked Progress Assumed until you enter the real figures.` : "No task gets progress: none is due by this date beyond what is entered.")
      : p.kept ? `Adds a Start No Earlier Than constraint to ${p.moved} unstarted task${p.moved === 1 ? "" : "s"} due before the date, so they start after it. ${p.kept} with a constraint of their own keep it and are not moved.`
      : `Adds a Start No Earlier Than constraint to ${p.moved} unstarted task${p.moved === 1 ? "" : "s"} due before the date, so they start after it.`; };
  const ok = async () => {
    if (!d()) return false;
    if (mode() === "status") return (await setStatusDate(d(), (gn() ?? 1) > 1 && subs())) ? undefined : false;
    const p = pv();
    if (mode() === "progress" && p && p.progress > 0 && !(await askYes("Record progress as planned", `Mark ${p.progress} task${p.progress === 1 ? "" : "s"} as progressing exactly to plan through ${d()}? This is not measured progress: check them in Check Schedule (Progress not measured). Ctrl+Z takes it back.`, "Record Progress"))) return false;
    const r = await act({ UpdateProject: { through: d(), reschedule: mode() === "reschedule" } });
    if (r && mode() === "progress" && p?.progress) toast(`Progress recorded as planned on ${p.progress} task${p.progress === 1 ? "" : "s"} (marked Progress Assumed).`, true);
    return r ? undefined : false;
  };
  return (
    <Dialog title="Update Project" help="update" ok={ok} okText={mode() === "status" ? "Set Status Date" : mode() === "progress" ? "Record Progress…" : "Reschedule"}>
      <div class="form">
        <Row label="Status date"><Text type="date" value={d()} set={setD} /></Row>
        <Row label="Action"><Pick value={mode()} set={x => setMode(x as "status" | "progress" | "reschedule")} options={[["status", "Only move the status date"], ["progress", "Mark work as complete through the date (as planned)"], ["reschedule", "Reschedule unfinished work to start after the date"]]} /></Row>
      </div>
      <Show when={mode() === "status" && (gn() ?? 1) > 1}><div class="form"><Row label=""><Check label={`Also the project's other open plans (${(gn() ?? 1) - 1} more: master and subplans)`} value={subs()} set={setSubs} /></Row></div></Show>
      <p classList={{ muted: mode() === "status", warn: mode() === "progress" && !!pv()?.progress }}>{tx(what())}</p>
      <Impact op={() => !d() ? null : mode() === "status" ? { StatusDate: { date: d() } } : { UpdateProject: { through: d(), reschedule: mode() === "reschedule" } }} />
    </Dialog>
  );
});
/** Status Date (Progress › Status Date): the reporting day only. */
/** Moves the status date in the plan shown and, when asked, in the project's other open plans. */
const setStatusDate = async (date: string, all: boolean): Promise<boolean> => {
  if (!all) return act({ StatusDate: { date } });
  const names = await actGroup({ StatusDate: { date } });
  if (names.length) toast(`Status date ${date ? `set to ${date}` : "cleared"} in ${names.length} plans: ${names.join(", ")}.`, true);
  return names.length > 0;
};
/** Unfinished work when the status date passes it, in words (status bar, Project Information, import report). */
export const keepState = (m = keepMode()) => ({ keep: tl("Stays on its planned dates"), move: tl("Moves after the status date"), mixed: tl("Mixed: started and unstarted work differ (Schedule Options)") })[m];
/** Is unfinished work kept on its planned dates when the status date passes it: "keep", "move" or "mixed". */
export const keepMode = () => { const o = P()?.opts; return !o ? "move" : o.keep_started && o.keep_unstarted ? "keep" : o.keep_started || o.keep_unstarted ? "mixed" : "move"; };
const KEEP_TEXT = { true: "Unfinished work stays on its planned dates when the status date passes it, shown as late; dates change when you enter progress or actual dates.", false: "Unfinished work moves after the status date: the finish dates forecast when the work left can end." };
/** The two choices for unfinished work when the status date passes it, worded the same everywhere. */
export const KEEP_OPTS: [string, string][] = [["keep", tl("Stays on its planned dates")], ["move", tl("Moves after the status date")]];
/** Switches both kinds of unfinished work (started and not) between kept and moved, after showing what moves;
 *  in a project, in the plan shown or in every open plan. */
export const keepDates = async (keep = keepMode() !== "keep") => {
  const op = { KeepDates: { keep } }, n = (await call<number>("group_size")) ?? 1;
  const done = (k: number) => toast(`${KEEP_TEXT[`${keep}`]}${k > 1 ? ` Set in ${k} plans.` : ""}`, true);
  openDialog(() => (
    <Dialog title={keep ? "Unfinished Work Stays on Its Dates" : "Unfinished Work Moves After the Status Date"} help="period" okText={n > 1 ? `All ${n} open plans` : "Switch"}
      ok={async () => { if (n <= 1) { if (!(await act(op))) return false; done(1); return; } const names = await actGroup(op); if (!names.length) return false; done(names.length); }}
      extra={n > 1 ? <button class="btn" onClick={async () => { closeDialog(); if (await act(op)) done(1); }}>This plan only</button> : undefined}>
      <p>{KEEP_TEXT[`${keep}`]}</p>
      <Impact op={() => op} />
      <Show when={n > 1}><p class="muted">Set it in this plan only, or in the project's {n} open plans (the master and its subplans)?</p></Show>
    </Dialog>));
};
type XerProject = { id: string; code: string; name: string; activities: number; wbs: number };
export const statusDate = () => openDialog(() => {
  const [d, setD] = createSignal(P().status ?? iso(dateDay(new Date())));
  const [gn] = createResource(() => call<number>("group_size")), [subs, setSubs] = kept("dlg-sd-subs", true);
  const all = () => (gn() ?? 1) > 1 && subs();
  return (
    <Dialog title="Status Date" help="update" ok={async () => (await setStatusDate(d(), all())) ? undefined : false} okText="Set Status Date"
      extra={<Show when={P().status}><button class="btn" onClick={async () => { if (await setStatusDate("", all())) closeDialog(); }}>Clear</button></Show>}>
      <div class="form"><Row label="Status date"><Text type="date" value={d()} set={setD} /></Row>
        <Show when={(gn() ?? 1) > 1}><Row label=""><Check label={`Also the project's other open plans (${(gn() ?? 1) - 1} more: master and subplans)`} value={subs()} set={setSubs} /></Row></Show></div>
      <p class="muted">The day progress is reported up to. Moving it records no progress: enter actual dates and % complete for the work done, or use Update Project to record progress as planned.</p>
      <Impact op={() => d() ? { StatusDate: { date: d() } } : null} />
    </Dialog>
  );
});
export const splitTask = (uid: number) => openDialog(() => {
  const [after, setAfter] = kept("dlg-split-after", "1d"), [gap, setGap] = kept("dlg-split-gap", "1d");
  const mins = (s: string) => { const m = s.trim().match(/^([\d.]+)\s*(m|h|d|w)?/i); if (!m) return 0; const v = +m[1]; const u = (m[2] || "d").toLowerCase(); return Math.round(v * (u === "m" ? 1 : u === "h" ? 60 : u === "w" ? 5 * P().day_min : P().day_min)); };
  return (
    <Dialog title="Split Task" ok={() => act({ Split: { uid, after: mins(after()), gap: mins(gap()) } })}>
      <div class="form"><Row label="After working"><Text value={after()} set={setAfter} /></Row><Row label="Pause for"><Text value={gap()} set={setGap} /></Row></div>
      <p class="muted">A pause of 0 removes the split at that point.</p>
    </Dialog>
  );
});
export const snapshot = () => openDialog(() => {
  const [label, setLabel] = createSignal(`Period ending ${P().status ?? iso(dateDay(new Date()))}`), [comment, setComment] = createSignal("");
  return (
    <Dialog title="Close Period" ok={() => act({ Snapshot: { label: label(), comment: comment() } }).then(ok => { if (ok) toast("Period closed: a snapshot of this status is stored for trend reports.", true); return ok; })}>
      <div class="form"><Row label="Label"><Text value={label()} set={setLabel} /></Row><Row label="Comment"><Text value={comment()} set={setComment} /></Row></div>
      <p class="muted">Closes the reporting period: freezes dates, % complete and cost at the status date for trend reports (Milestone Trend, Delay Analysis, S-Curves).</p>
    </Dialog>
  );
});

// ---------- columns, field settings, tables ----------
const nameOf = (k: string) => P().fields.find(f => `c:${f.key}` === k)?.alias || P().titles?.[k] || fields().task.find(f => f.key === k)?.name || k.replace(/^code:/, "");
/** Delete Column: a custom or formula field may go from this table only, or be deleted with its values. */
export const deleteColumn = (key: string) => {
  if (!key.startsWith("c:")) return deleteCol(key);
  openDialog(() => (
    <Dialog title="Delete Column" ok={() => { deleteCol(key, true); }} okText="Delete field and values" extra={<button class="btn" onClick={() => { deleteCol(key); closeDialog(); }}>Remove from this table</button>}>
      <p><b>{nameOf(key)}</b> is a custom field. Remove it from this table only (its values stay and it can be inserted again), or delete the field, its formula and every task's value?</p>
    </Dialog>
  ));
};
/** Columns: the fields available on the left, this table's columns on the right (show, width, order). */
export const columnsDialog = () => openDialog(() => {
  const [list, setList] = createStore<[string, number][]>(allCols().map(c => [c[0], c[1]] as [string, number]));
  const [find, setFind] = createSignal(""), [pick, setPick] = createSignal(0);
  const avail = createMemo(() => fields().task.filter(f => !list.some(c => c[0] === f.key) && (f.name + f.group).toLowerCase().includes(find().toLowerCase())));
  const move = (d: number) => { const i = pick(), j = i + d; if (j < 0 || j >= list.length) return; const v = list.map(x => [...x] as [string, number]); [v[i], v[j]] = [v[j], v[i]]; setList(v); setPick(j); };
  return (
    <Dialog title={`Columns: ${table()} table`} wide help="columns" ok={() => { if (!list.some(c => c[1] > 0)) { toast("Keep at least one column shown."); return false; } saveAll(list.map(c => [c[0], c[1]])); }}>
      <div class="coldlg">
        <div><b>Available fields</b><input class="find" placeholder="Search" value={find()} onInput={e => setFind(e.currentTarget.value)} />
          <div class="fieldlist"><table class="tbl"><tbody><For each={avail().slice(0, 300)}>{f => <tr class="link" onDblClick={() => setList(list.length, [f.key, 90])}><td>{term(nameOf(f.key))}</td><td class="muted">{tx(f.group)}</td><td><button class="btn sm" onClick={() => { setList(list.length, [f.key, 90]); setPick(list.length - 1); }}>Add ›</button></td></tr>}</For></tbody></table></div></div>
        <div><b>Columns in this table</b>
          <div class="fieldlist"><table class="tbl"><thead><tr><th>Show</th><th>Column</th><th>Width</th><th /></tr></thead><tbody>
            <For each={list}>{(c, i) => <tr classList={{ on: pick() === i() }} onClick={() => setPick(i())}>
              <td><input type="checkbox" checked={c[1] > 0} onChange={e => setList(i(), 1, Math.abs(c[1] || 90) * (e.currentTarget.checked ? 1 : -1))} /></td>
              <td>{nameOf(c[0])}</td><td><input type="number" min="20" max="600" style={{ width: "64px" }} value={Math.abs(c[1])} onChange={e => setList(i(), 1, Math.max(20, +e.currentTarget.value) * (c[1] < 0 ? -1 : 1))} /></td>
              <td><button class="x" title="Remove" onClick={() => setList(list.filter((_, j) => j !== i()))}>×</button></td></tr>}</For>
          </tbody></table></div>
          <div class="inline"><button class="btn sm" onClick={() => move(-1)}>↑ Up</button><button class="btn sm" onClick={() => move(1)}>↓ Down</button><span class="muted">Untick Show to hide a column; × removes it from the table.</span></div>
        </div>
      </div>
    </Dialog>
  );
});

export const insertColumn = (run?: (key: string) => void) => openDialog(() => {
  const [find, setFind] = createSignal("");
  const list = createMemo(() => [...fields().task.map(f => [f.key, f.name, f.group] as [string, string, string]), ...P().codes.map(c => [`code:${c.name}`, c.name, "Activity codes"] as [string, string, string])]
    .map(([k, n, g]) => { const a = k.startsWith("c:") && P().fields.find(f => f.key === k.slice(2))?.alias; return [k, a ? `${a} (${n})` : n, g] as [string, string, string]; })
    .filter(x => (x[1] + x[2]).toLowerCase().includes(find().toLowerCase())));
  const add = (k: string) => { (run ?? ((key: string) => saveCols([...cols(), [key, 90]])))(k); closeDialog(); };
  return (
    <Dialog title="Insert Column">
      <input class="find" placeholder={`Search ${fields().task.length} fields`} value={find()} onInput={e => setFind(e.currentTarget.value)} />
      <div class="fieldlist"><table class="tbl"><tbody><For each={list().slice(0, 300)}>{([k, n, g]) => <tr class="link" onClick={() => add(k)}><td>{term(n)}</td><td class="muted">{tx(g)}</td></tr>}</For></tbody></table></div>
    </Dialog>
  );
});
export const fieldSettings = (k: number) => openDialog(() => {
  const c = cols()[k];
  const [key, setKey] = createSignal(c[0]), [w, setW] = createSignal(c[1]);
  return (
    <Dialog title="Field Settings" ok={() => { const v = [...cols()]; v[k] = [key(), +w()]; saveCols(v); }}>
      <div class="form">
        <Row label="Field name"><Pick value={key()} set={setKey} options={fieldOpts()} /></Row>
        <Row label="Width"><Text type="number" value={w()} set={x => setW(+x)} /></Row>
        <Row label="Move"><div><button class="btn sm" onClick={() => { if (k > 0) { const v = [...cols()]; [v[k - 1], v[k]] = [v[k], v[k - 1]]; saveCols(v); closeDialog(); } }}>← Left</button> <button class="btn sm" onClick={() => { const v = [...cols()]; if (k < v.length - 1) { [v[k + 1], v[k]] = [v[k], v[k + 1]]; saveCols(v); closeDialog(); } }}>Right →</button></div></Row>
      </div><p class="muted">Rename a custom field in Custom Fields (its alias is shown as the column title).</p>
    </Dialog>
  );
});
export const tablesDialog = () => openDialog(() => {
  const [name, setName] = createSignal("");
  return (
    <Dialog title="More Tables">
      <table class="tbl"><tbody><For each={Object.keys(tables())}>{t => <tr class="link" classList={{ sel: t === table() }} onClick={() => { useTable(t); closeDialog(); }}><td>{t}</td><td class="muted">{tables()[t].length} columns</td></tr>}</For></tbody></table>
      <div class="ptools"><input placeholder="New table name" value={name()} onInput={e => setName(e.currentTarget.value)} />
        <button class="btn sm" disabled={!name()} onClick={() => { act({ Ui: { key: "tables", value: { ...(P().ui?.tables ?? {}), [name()]: cols() } } }).then(() => useTable(name())); closeDialog(); }}>Copy current table</button></div>
    </Dialog>
  );
});

// ---------- custom fields: values, lookup, formula, rollup, graphical indicators ----------
export const customFields = (start?: string) => openDialog(() => {
  const [kind, setKind] = createSignal(start ? start.replace(/\d+$/, "").replace(/^r/, "") : "text");
  const [key, setKey] = createSignal(start ?? "text1");
  const blank = (k: string): CustomDef => ({ key: k, alias: "", lookup: [], restrict: false, default: "", formula: "", rollup: "None", indicators: [], show_icons: false });
  const [d, setD] = createStore<CustomDef>(JSON.parse(JSON.stringify(P().fields.find(f => f.key === key()) ?? blank(key()))));
  const pick = (k: string) => { setKey(k); setD(JSON.parse(JSON.stringify(P().fields.find(f => f.key === k) ?? blank(k)))); };
  const [mode, setMode] = createSignal<"none" | "lookup" | "formula">(d.formula ? "formula" : d.lookup.length ? "lookup" : "none");
  const [err, setErr] = createSignal("");
  const save = async () => { const def = { ...d, formula: mode() === "formula" ? d.formula : "", lookup: mode() === "lookup" ? d.lookup : [] }; const ok = await act({ FieldDef: { def } }, true); if (!ok) setErr("The formula has an error. Check field names in [brackets] and the function names."); else setErr(""); return ok; };
  const insert = (t: string) => setD("formula", d.formula + t);
  return (
    <Dialog title="Custom Fields" wide ok={save} extra={<button class="btn" onClick={save}>Apply</button>}>
      <div class="cols2">
        <div>
          <div class="ptools">Type <Pick value={kind()} set={k => { setKind(k); pick(`${k}1`); }} options={KINDS.map(k => [k, k[0].toUpperCase() + k.slice(1)] as [string, string])} /></div>
          <div class="fieldlist short"><table class="tbl"><tbody><For each={Array.from({ length: COUNT[kind()] }, (_, k) => `${kind()}${k + 1}`)}>{k => {
            const f = () => P().fields.find(x => x.key === k);
            return <tr class="link" classList={{ sel: k === key() }} onClick={() => pick(k)}><td>{k[0].toUpperCase() + k.slice(1)}</td><td>{f()?.alias}</td><td class="muted">{f()?.formula ? "formula" : f()?.lookup.length ? "lookup" : ""}</td></tr>;
          }}</For></tbody></table></div>
        </div>
        <div class="form">
          <Row label="Field"><b>{key()}</b></Row>
          <Row label="Rename (alias)"><Text value={d.alias} set={x => setD("alias", x)} placeholder="e.g. Discipline" /></Row>
          <Row label="Custom attributes"><Pick value={mode()} set={x => setMode(x as any)} options={[["none", "None (typed values)"], ["lookup", "Lookup table"], ["formula", "Formula"]]} /></Row>
          <Show when={mode() === "lookup"}><Row label="Lookup values"><div>
            <table class="tbl"><tbody><For each={d.lookup}>{(l, k) => <tr><td><input value={l.value} onChange={e => setD("lookup", k(), "value", e.currentTarget.value)} /></td><td><input value={l.desc} placeholder="Description" onChange={e => setD("lookup", k(), "desc", e.currentTarget.value)} /></td><td><button class="x" onClick={() => setD("lookup", v => v.filter((_, j) => j !== k()))}>×</button></td></tr>}</For>
              <tr class="add"><td colspan="3"><button class="btn sm" onClick={() => setD("lookup", v => [...v, { value: "", desc: "" }])}>+ Value</button></td></tr></tbody></table>
            <Check label="Only allow values in the list" value={d.restrict} set={x => setD("restrict", x)} /><div>Default <input value={d.default} onChange={e => setD("default", e.currentTarget.value)} /></div>
          </div></Row></Show>
          <Show when={mode() === "formula"}><Row label="Formula"><div>
            <textarea class="formula" value={d.formula} onInput={e => setD("formula", e.currentTarget.value)} placeholder='IIf([% Complete]=100,"Done",IIf([Finish]<Now(),"Late","On time"))' />
            <div class="ptools">
              <select onChange={e => { insert(`[${e.currentTarget.value}]`); e.currentTarget.value = ""; }}><option value="">Field ▾</option><For each={fields().task.filter(f => !f.key.startsWith("c:"))}>{f => <option>{f.name}</option>}</For></select>
              <select onChange={e => { insert(e.currentTarget.value); e.currentTarget.value = ""; }}><option value="">Function ▾</option><For each={["IIf(, , )", "Switch(, )", "Choose(, )", "Abs()", "Round(, 0)", "Int()", "Len()", "Left(, )", "Mid(, , )", "InStr(, )", "UCase()", "Trim()", "IsNull()", "Nz(, 0)", "Now()", "Date()", "ProjDateDiff(, )", "ProjDateAdd(, )", "DateDiff(\"d\", , )", "DateAdd(\"d\", , )", "Year()", "Month()", "Weekday()", "CStr()", "CDbl()", "Max(, )", "Min(, )"]}>{f => <option>{f}</option>}</For></select>
              <For each={["+", "-", "*", "/", "&", "=", "<>", "<", ">", "And", "Or", "Not"]}>{o => <button class="btn sm" onClick={() => insert(` ${o} `)}>{o}</button>}</For>
            </div>
            <Show when={err()}><div class="late">{err()}</div></Show>
          </div></Row></Show>
          <Row label="Summary rows"><Pick value={d.rollup} set={x => setD("rollup", x)} options={["None", "Max", "Min", "Sum", "Average", "Count"].map(x => [x, x === "None" ? "Same as tasks" : `Rollup: ${x}`] as [string, string])} /></Row>
          <Row label="Graphical indicators"><div>
            <table class="tbl"><thead><tr><th>Rows</th><th>Test</th><th>Value</th><th>Icon</th><th /></tr></thead><tbody>
              <For each={d.indicators}>{(x, k) => <tr>
                <td><select value={x.scope} onChange={e => setD("indicators", k(), "scope", +e.currentTarget.value)}><option value="0">Tasks</option><option value="1">Summary</option></select></td>
                <td><select value={x.test} onChange={e => setD("indicators", k(), "test", e.currentTarget.value)}><For each={[...TESTS, "is any value"]}>{t => <option>{t}</option>}</For></select></td>
                <td><input value={x.value} size="8" onChange={e => setD("indicators", k(), "value", e.currentTarget.value)} /></td>
                <td><select value={x.icon} onChange={e => setD("indicators", k(), "icon", e.currentTarget.value)}><For each={["🟢", "🟡", "🔴", "🔵", "⚪", "✔", "✖", "⚠", "★", "▲", "▼", "◆", "⚑"]}>{i => <option>{i}</option>}</For></select></td>
                <td><button class="x" onClick={() => setD("indicators", v => v.filter((_, j) => j !== k()))}>×</button></td></tr>}</For>
              <tr class="add"><td colspan="5"><button class="btn sm" onClick={() => setD("indicators", v => [...v, { scope: 0, test: "equals", value: "", icon: "🟢" }])}>+ Indicator</button></td></tr>
            </tbody></table><Check label="Show icons instead of values" value={d.show_icons} set={x => setD("show_icons", x)} />
          </div></Row>
        </div>
      </div>
    </Dialog>
  );
});

// ---------- activity codes ----------
export const activityCodes = () => openDialog(() => {
  const [name, setName] = createSignal(P().codes[0]?.name ?? "");
  const code = () => P().codes.find(c => c.name === name());
  const put = (def: any) => act({ CodeDef: { old: name() || null, def } });
  return (
    <Dialog title="Activity Codes" wide>
      <div class="cols2">
        <div><table class="tbl"><tbody><For each={P().codes}>{c => <tr class="link" classList={{ sel: c.name === name() }} onClick={() => setName(c.name)}><td>{c.name}</td><td class="muted">{c.values.length} values</td></tr>}</For></tbody></table>
          <button class="btn sm" onClick={async () => { const n = await askText("New Code", "Code name (e.g. Phase, Area, Discipline)"); if (n && await act({ CodeDef: { old: null, def: { name: n, scope: "Project", values: [] } } })) setName(n); }}>+ New code</button>
          <Show when={code()}><button class="btn sm" onClick={() => act({ CodeDef: { old: name(), def: null } }).then(() => setName(P().codes[0]?.name ?? ""))}>Delete</button></Show></div>
        <Show when={code()} fallback={<p class="empty">Codes classify tasks (activity codes): group, filter and colour by them.</p>}>{c => <div>
          <div class="form"><Row label="Name"><Text value={c().name} set={x => put({ ...c(), name: x }).then(() => setName(x))} /></Row></div>
          <table class="tbl"><thead><tr><th>Value</th><th>Description</th><th>Colour</th><th /></tr></thead><tbody>
            <For each={c().values}>{(v, k) => <tr>
              <td><input value={v.value} onChange={e => put({ ...c(), values: c().values.map((x, j) => (j === k() ? { ...x, value: e.currentTarget.value } : x)) })} /></td>
              <td><input value={v.desc} onChange={e => put({ ...c(), values: c().values.map((x, j) => (j === k() ? { ...x, desc: e.currentTarget.value } : x)) })} /></td>
              <td><input type="color" value={v.color || "#6E9FE6"} onChange={e => put({ ...c(), values: c().values.map((x, j) => (j === k() ? { ...x, color: e.currentTarget.value } : x)) })} /></td>
              <td><button class="x" onClick={() => put({ ...c(), values: c().values.filter((_, j) => j !== k()) })}>×</button></td></tr>}</For>
            <tr class="add"><td colspan="4"><button class="btn sm" onClick={() => put({ ...c(), values: [...c().values, { value: `V${c().values.length + 1}`, desc: "", color: "" }] })}>+ Value</button></td></tr>
          </tbody></table></div>}</Show>
      </div>
    </Dialog>
  );
});

// ---------- filter, group, sort ----------
export const filterEditor = (field?: string) => openDialog(() => {
  const [f, setF] = createStore<Filter>(JSON.parse(JSON.stringify(field ? { name: "Custom filter", rules: [{ field, test: "equals", value: "", value2: "", or: false }], summaries: true, highlight: false } : filter().rules.length ? filter() : lastFilter()?.rules?.length ? lastFilter() : { name: "Custom filter", rules: [{ field: "name", test: "contains", value: "", value2: "", or: false }], summaries: true, highlight: false })));
  const saved = () => (P().ui?.filters ?? []) as Filter[];
  return (
    <Dialog title="Filter Definition" wide ok={() => { setLastFilter(JSON.parse(JSON.stringify(f))); setFilter(JSON.parse(JSON.stringify(f))); }} okText="Apply"
      extra={<button class="btn" onClick={() => act({ Ui: { key: "filters", value: [...saved().filter(x => x.name !== f.name), JSON.parse(JSON.stringify(f))] } }).then(() => toast("Filter saved with the plan.", true))}>Save filter</button>}>
      <div class="form"><Row label="Name"><Text value={f.name} set={x => setF("name", x)} /></Row></div>
      <table class="tbl"><thead><tr><th>And/Or</th><th>Field name</th><th>Test</th><th>Value(s)</th><th /></tr></thead><tbody>
        <For each={f.rules}>{(r: Rule, k) => <tr>
          <td>{k() ? <select value={r.or ? "or" : "and"} onChange={e => setF("rules", k(), "or", e.currentTarget.value === "or")}><option value="and">And</option><option value="or">Or</option></select> : ""}</td>
          <td><Pick value={r.field} set={x => setF("rules", k(), "field", x)} options={fieldOpts()} /></td>
          <td><Pick value={r.test} set={x => setF("rules", k(), "test", x)} options={TESTS} /></td>
          <td><input value={r.value} onChange={e => setF("rules", k(), "value", e.currentTarget.value)} />{r.test.includes("within") && <> and <input value={r.value2} onChange={e => setF("rules", k(), "value2", e.currentTarget.value)} /></>}</td>
          <td><button class="x" onClick={() => setF("rules", v => v.filter((_, j) => j !== k()))}>×</button></td></tr>}</For>
        <tr class="add"><td colspan="5"><button class="btn sm" onClick={() => setF("rules", v => [...v, { field: "name", test: "equals", value: "", value2: "", or: false }])}>+ Condition</button></td></tr>
      </tbody></table>
      <Check label="Show related summary rows" value={f.summaries} set={x => setF("summaries", x)} /><Check label="Highlight instead of hiding" value={f.highlight} set={x => setF("highlight", x)} />
      <p class="muted">Values can be text, numbers, dates or durations. Use [Field name] to compare with another field.</p>
    </Dialog>
  );
});
export const groupEditor = () => openDialog(() => {
  const [g, setG] = createSignal<string[]>(group().length ? [...group()] : lastGroup().length ? [...lastGroup()] : ["critical"]);
  const saved = () => (P().ui?.groups ?? []) as { name: string; fields: string[] }[];
  const [name, setName] = createSignal(saved().find(x => x.fields.join() === g().join())?.name ?? "Custom group");
  return (
    <Dialog title="Group Definition" ok={() => { setLastGroup(g().filter(Boolean)); setGroup(g().filter(Boolean)); }} okText="Apply"
      extra={<button class="btn" disabled={!name().trim() || !g().some(Boolean)} onClick={() => act({ Ui: { key: "groups", value: [...saved().filter(x => x.name.toLowerCase() !== name().trim().toLowerCase()), { name: name().trim(), fields: g().filter(Boolean) }] } }).then(() => toast("Group saved with the plan.", true))}>Save group</button>}>
      <div class="form"><Row label="Name"><Text value={name()} set={setName} /></Row></div>
      <For each={g()}>{(k, j) => <div class="ptools">{j() ? "Then by" : "Group by"} <Pick value={k} set={x => setG(g().map((y, i) => (i === j() ? x : y)))} options={fieldOpts()} /><button class="x" onClick={() => setG(g().filter((_, i) => i !== j()))}>×</button></div>}</For>
      <button class="btn sm" onClick={() => setG([...g(), "res"])}>+ Then by</button>
    </Dialog>
  );
});
export const sortEditor = () => openDialog(() => {
  const [s, setS] = createSignal<[string, boolean][]>(sort().length ? [...sort()] : lastSort().length ? [...lastSort()] : [["start", false]]);
  return (
    <Dialog title="Sort" ok={() => { setLastSort(s()); setSort(s()); }} okText="Sort" extra={<button class="btn" onClick={() => { setSort([]); closeDialog(); }}>Reset</button>}>
      <For each={s()}>{([k, d], j) => <div class="ptools">{j() ? "Then by" : "Sort by"} <Pick value={k} set={x => setS(s().map((y, i) => (i === j() ? [x, y[1]] : y)))} options={fieldOpts()} />
        <Pick value={d ? "d" : "a"} set={x => setS(s().map((y, i) => (i === j() ? [y[0], x === "d"] : y)))} options={[["a", "Ascending"], ["d", "Descending"]]} /></div>}</For>
      <Show when={s().length < 3}><button class="btn sm" onClick={() => setS([...s(), ["name", false]])}>+ Then by</button></Show>
      <p class="muted">Sorting keeps the outline: tasks are sorted within their summary.</p>
    </Dialog>
  );
});

// ---------- files ----------
/** The import report kept in the plan: Keep Dates on a highlighted row of its own (with Change), the dates
 *  against the file's (with the setting that matches more of them, and Apply), then the other notes. */
export const importReport = (fresh?: string[]) => {
  const r = P().import;
  if (!r && !fresh) { toast("This plan was not imported from another format: there is no import report."); return; }
  const mode = (s: boolean, u: boolean) => s && u ? "keep" : s || u ? "mixed" : "move";
  const fixText = (f: { keep_started: boolean; keep_unstarted: boolean; retained: boolean }) => `${tx(keepState(mode(f.keep_started, f.keep_unstarted)))}, ${tx(f.retained ? "Retained logic" : "Progress override")}`;
  const apply = async () => {
    if (!r?.fix) return;
    const f = r.fix;
    const ok = await act({ Batch: [{ ProjectSet: { field: "opts", value: { ...P().opts, keep_started: f.keep_started, keep_unstarted: f.keep_unstarted, retained: f.retained } } }, { ProjectSet: { field: "import", value: { ...r, matched: f.matched, fix: null } } }] });
    if (ok) { closeDialog(); toast(`${f.matched} of ${r.checked} tasks now get the file's dates.`, true); }
  };
  openDialog(() => (
    <Dialog title="Import report" wide help={/\.mpp$/i.test(r?.file ?? "") ? "mpp" : "importReport"}>
      <p>{fresh || !r ? "The plan is open. Save it as a .dplan file to keep it. What Datum Plan noticed on the way in:" : `What Datum Plan noticed when it imported ${r.file}:`}</p>
      <Show when={r}>
      <div class="keeprow"><div><b>Keep Dates set on import, unfinished work: {tx(keepState(mode(r!.keep_started, r!.keep_unstarted)))}.</b>
        <Show when={mode(r!.keep_started, r!.keep_unstarted) !== keepMode()}> <span class="muted">Now: {tx(keepState())}.</span></Show>
        <Show when={r!.keep_why}><div class="muted">{tx(r!.keep_why)}</div></Show></div>
        <button class="btn sm" onClick={() => { closeDialog(); keepDates(); }}>Change…</button></div>
      <Show when={r!.checked > 0}><div class="keeprow" classList={{ ok: r!.matched === r!.checked }}><span>{r!.matched} of {r!.checked} tasks get the same start and finish as in the file.
        <Show when={r!.fix}> <b>With {fixText(r!.fix!)}, {r!.fix!.matched} of {r!.checked} would match.</b></Show></span>
        <Show when={r!.fix}><button class="btn sm pri" onClick={apply}>Apply</button></Show></div></Show>
      </Show>
      <ul class="notes"><For each={r?.notes ?? fresh}>{n => <li classList={{ sub: n.startsWith("  ") }}>{tx(n.trim())}</li>}</For></ul>
    </Dialog>
  ));
};
export const importFile = async () => {
  type Imp = { plan: Out | null; notes: string[]; table: { headers: string[]; rows: string[][]; guess: string[] } | null; fields: [string, string][]; projects?: XerProject[]; path?: string; same?: string | null };
  let r = await call<Imp | null>("import");
  if (!r) return;
  let project: string | null = null;
  // An XER file with several projects: choose the one to import (the others are named in the report).
  if (r.projects?.length) {
    const ps = r.projects, path = r.path;
    r = await new Promise<Imp | null>(done => openDialog(() => {
      const [pick, setPick] = createSignal(ps[0].id);
      onCleanup(() => done(null));
      return (
        <Dialog title="Choose the Project" wide okText="Import" ok={async () => { project = pick(); const x = (await call<Imp>("import_xer", { path, project: pick() })) ?? null; if (!x) return false; done(x); closeDialog(); return false; }}>
          <p>This XER file holds {ps.length} projects. Datum Plan imports one at a time; the report names the others and any links between them.</p>
          <table class="tbl xerpick"><thead><tr><th /><th>Project</th><th>ID</th><th>Activities</th><th>WBS nodes</th></tr></thead><tbody>
            <For each={ps}>{x => <tr classList={{ on: pick() === x.id }} onClick={() => setPick(x.id)}><td><input type="radio" name="xerp" checked={pick() === x.id} onChange={() => setPick(x.id)} /></td><td>{x.name}</td><td>{x.code}</td><td>{x.activities}</td><td>{x.wbs}</td></tr>}</For>
          </tbody></table>
        </Dialog>
      );
    }));
    if (!r) return;
  }
  // A newer file from the source the plan shown came from: compare it with the plan (the vendor's changes,
  // yours and the conflicts, from the file as imported), or open it as a new plan.
  if (r.same) {
    const path = r.path!, from = r.same;
    const how = await new Promise<"compare" | "new" | null>(done => openDialog(() => {
      onCleanup(() => done(null));
      return <Dialog title="A Newer File from the Same Source" help="saveback" okText="Compare" ok={() => done("compare")}
        extra={<button class="btn" onClick={() => { done("new"); closeDialog(); }}>Open as a New Plan</button>}>
        <p>{t("The plan shown came from {0}; this file is a newer version of it.", from)}</p>
        <p class="muted">Compare shows the changes since the file as imported: theirs are ticked, yours stay, and where both changed the same thing you choose mine or theirs. Protected dates stay unless you confirm.</p>
      </Dialog>;
    }));
    if (how === "compare") { import("./revision").then(m => m.bringIn(path, project)); return; }
    if (how !== "new") return;
    r = await call<Imp>("import_new", { path, project });
    if (!r) return;
  }
  if (r.plan) {
    setOut(r.plan); setBackstage(null);
    if (!r.notes.length) { toast("Imported. Save it as a .dplan file to keep it.", true); return; }
    importReport(r.notes);
    return;
  }
  const tb = r.table!;
  openDialog(() => {
    // A column heading mapped before (in any file) is mapped the same way again.
    const [known, setKnown] = kept<Record<string, string>>("import-map", {});
    const [map, setMap] = createSignal(tb.headers.map((h, k) => known()[h.trim().toLowerCase()] ?? tb.guess[k]));
    return (
      <Dialog title="Import Wizard: map columns" wide okText="Import" ok={async () => {
        setKnown({ ...known(), ...Object.fromEntries(tb.headers.map((h, k) => [h.trim().toLowerCase(), map()[k]])) });
        const res = await call<{ plan: Out; skipped: number }>("import_table", { map: map() });
        if (!res) return false;
        setOut(res.plan); setBackstage(null); toast(res.skipped ? `Imported. ${res.skipped} values could not be read and were skipped.` : "Imported.", !res.skipped);
      }}>
        <p class="muted">Choose the Datum Plan field for each column. Columns set to (skip) are left out.</p>
        <div class="mapwrap"><table class="tbl map"><thead><tr><For each={tb.headers}>{(h, k) => <th>{h}<br /><select value={map()[k()]} onChange={e => setMap(map().map((x, j) => (j === k() ? e.currentTarget.value : x)))}><option value="">(skip)</option><For each={r.fields}>{f => <option value={f[0]}>{f[1]}</option>}</For></select></th>}</For></tr></thead>
          <tbody><For each={tb.rows}>{row => <tr><For each={row}>{c => <td>{c}</td>}</For></tr>}</For></tbody></table></div>
      </Dialog>
    );
  });
};
// The last filter, grouping and sort you applied, offered again when a dialog opens with none in use.
const [lastFilter, setLastFilter] = kept<Filter | null>("dlg-last-filter", null);
const [lastGroup, setLastGroup] = kept<string[]>("dlg-last-group", []);
const [lastSort, setLastSort] = kept<[string, boolean][]>("dlg-last-sort", []);
/** XER versions, newest last; a program opens files of its own version and older. */
const XER_VERSIONS = ["8.4", "15.2", "16.2", "18.8", "19.12", "20.12", "21.12", "22.12"];
const XER_KEY = "xer-version";
export const exportAs = async (kind: string) => {
  if (kind === "xer") return exportXer();
  if (["xlsx", "ods", "csv", "html", "json"].includes(kind)) return exportCols(kind);
  const path = await call<string | null>("export", { kind, cols: cols().map(c => c[0]) });
  if (path) toast(`Exported to ${path}`, true);
};
/** A table export says which columns it writes: a table's (the one in view to begin with), each of them ticked or not. */
const exportCols = (kind: string) => openDialog(() => {
  const colsOf = (t: string) => (t === table() ? cols() : t === "Entry" && out()?.project.columns.length ? out()!.project.columns : tables()[t] ?? []).map(c => c[0]);
  const [tb, setTb] = createSignal(table()), [off, setOff] = createSignal<string[]>([]);
  const list = () => colsOf(tb()), chosen = () => list().filter(k => !off().includes(k));
  return (
    <Dialog title={`Export to ${kind === "xlsx" ? "Workbook" : kind === "ods" ? "OpenDocument Spreadsheet" : kind.toUpperCase()}`} okText="Export…" ok={async () => {
      if (!chosen().length) { toast("Tick at least one column to export."); return false; }
      const path = await call<string | null>("export", { kind, cols: chosen() });
      if (path) toast(`Exported to ${path}`, true);
      return !!path;
    }}>
      <div class="form"><Row label="Columns of"><Pick value={tb()} set={x => { setTb(x); setOff([]); }} options={Object.keys(tables()).map(t => [t, t === table() ? `${t} (in view)` : t] as [string, string])} /></Row></div>
      <p class="muted">{`Writes one row per task with the ${chosen().length} ticked column${chosen().length === 1 ? "" : "s"} of the ${tb()} table, as the task sheet shows them.`}</p>
      <div class="expcols"><For each={list()}>{k => <Check label={nameOf(k)} value={!off().includes(k)} set={v => setOff(v ? off().filter(x => x !== k) : [...off(), k])} />}</For></div>
    </Dialog>
  );
});
/** Export to XER: the version to write for, then a report of what went in. */
const exportXer = () => openDialog(() => {
  let saved = "19.12";
  try { saved = localStorage.getItem(XER_KEY) ?? saved; } catch { /* no storage */ }
  const [ver, setVer] = createSignal(XER_VERSIONS.includes(saved) ? saved : "19.12");
  return <Dialog title="Export to XER" okText="Export…" ok={async () => {
    try { localStorage.setItem(XER_KEY, ver()); } catch { /* no storage */ }
    const r = await call<string | null>("export", { kind: "xer", cols: [], version: ver() });
    if (!r) return;
    const [path, ...lines] = r.split("\n");
    closeDialog();
    openDialog(() => <Dialog title="XER exported" cancel="Close">
      <p class="muted">Saved to {path}</p>
      <ul class="report"><For each={lines}>{l => <li>{l}</li>}</For></ul>
      <p class="muted">The receiving program asks how to import it: as a new project, or to update one it already has.</p>
    </Dialog>);
    return false;
  }}>
    <p class="muted">An XER carries the WBS, activities, relationships, calendars, resources and assignments, activity codes, custom fields, steps and notes.</p>
    <div class="form"><Row label="Written for version"><select onChange={e => setVer(e.currentTarget.value)}><For each={XER_VERSIONS}>{v => <option selected={v === ver()}>{v}</option>}</For></select></Row></div>
    <p class="muted">Choose the version the receiving program runs, or an older one: a program cannot open a file written for a newer version. Ask the person you send it to if you are not sure.</p>
  </Dialog>;
});
/** Compare Projects: every change against another version (the logic change log), ghost bars, export. */
/** Compare Projects: the change record against the saved file, the plan as opened, a baseline, a closed period or another file (changes.tsx). */
export const compare = () => import("./changes").then(m => m.compare());
/** A change log between two versions: filter by kind, export, ghost bars of the other version. */
const changesDialog = (title: string, name: string, ch: Changes, legend: string, extra?: () => JSX.Element) => {
  const day = (s: string) => { const [y, m, dd] = s.split("-").map(Number); return fmtDay(dateDay(new Date(y, m - 1, dd))); };
  openDialog(() => {
    const [kind, setKind] = createSignal("");
    const shown = () => ch.items.filter(c => !kind() || c.kind === kind());
    const on = () => ghost()?.name === name;
    const toggle = () => { if (on()) setGhost(null); else { setGhost({ name, bars: new Map(ch.ghost.map(g => [g[0], [g[1], g[2]]])) }); toast(`Ghost bars: ${name}'s bars are drawn faintly behind the Gantt's. Compare again to hide them.`, true); } };
    const exp = async () => { const p = await call<string | null>("export_changes", { items: shown(), title: `Changes against ${name}: project finish ${day(ch.finish[0])} → ${day(ch.finish[1])} (${ch.finish_var})` }); if (p) toast(`Saved to ${p}`, true); };
    return <Dialog title={title} wide cancel="Close" extra={<>{extra?.()}<button class="btn" onClick={toggle}>{on() ? "Hide ghost bars" : "Show ghost bars"}</button><button class="btn" onClick={exp}>Export…</button></>}>
      <p class="muted">Project finish <b>{day(ch.finish[0])}</b> → <b>{day(ch.finish[1])}</b> ({ch.finish_var}). {ch.items.length} changes. {legend}</p>
      <div class="chips"><button class="chip" classList={{ on: !kind() }} onClick={() => setKind("")}>All {ch.items.length}</button><For each={ch.counts}>{([k, n]) => <button class="chip" classList={{ on: kind() === k }} onClick={() => setKind(k)}>{tx(k)} {n}</button>}</For></div>
      <div class="fieldlist"><table class="tbl"><thead><tr><th>Change</th><th>ID</th><th>Task</th><th>Was</th><th>Now</th></tr></thead>
        <tbody><For each={shown().slice(0, 2000)}>{c => <tr><td><span class="pill" classList={{ ok: c.kind === "Added", err: c.kind === "Deleted" || c.kind === "Link deleted", warn: c.kind.startsWith("Link") || c.kind === "Duration" || c.kind === "Constraint" }}>{tx(c.kind)}</span></td>
          <td>{c.id}</td><td>{c.name}</td><td class="muted">{c.was || "—"}</td><td>{c.now || "—"}</td></tr>}</For></tbody></table></div>
      <Show when={shown().length > 2000}><p class="muted">The first 2,000 are shown; Export… writes them all.</p></Show>
    </Dialog>;
  });
};
/** What-if scenarios: copies of the plan saved beside it, compared with it and merged back by kind. */
type ScenarioCard = { path: string; name: string; finish: string; var: number; health: number | null; tasks: number; open: boolean };
const MERGE_KINDS: [string, string][] = [["tasks", "Tasks added and deleted"], ["names", "Names"], ["dur", "Durations"], ["links", "Links"], ["constraints", "Constraints and deadlines"], ["calendars", "Task calendars"], ["resources", "Resource assignments"], ["progress", "Progress (actual dates and % complete)"]];
export const scenarios = async () => {
  const r = await call<[string, string, ScenarioCard[]] | null>("scenarios");
  if (!r) return;
  const [plan, finish, cards] = r;
  const isScen = !!P().scenario_of;
  const day = (s: string) => { const [y, m, dd] = s.split("-").map(Number); return fmtDay(dateDay(new Date(y, m - 1, dd))); };
  const merge = (c: ScenarioCard) => openDialog(() => {
    const [k, setK] = createSignal<string[]>(["dur", "links", "constraints", "tasks", "names"]);
    return <Dialog title={`Merge ${c.name} into ${plan}`} okText="Merge" ok={async () => {
      if (!k().length) { toast("Tick what to take from the scenario."); return false; }
      const o = await call<Out | null>("scenario_merge", { path: c.path, kinds: k() });
      if (o) { setOut(o); toast(`${c.name} merged into ${plan}. Undo takes it back.`, true); }
    }}>
      <p class="muted">Takes the ticked kinds of change from the scenario into the plan, by task. Everything else in the plan stays as it is; Undo takes the merge back.</p>
      <For each={MERGE_KINDS}>{([key, label]) => <label class="chk"><input type="checkbox" checked={k().includes(key)} onChange={e => setK(e.currentTarget.checked ? [...k(), key] : k().filter(x => x !== key))} />{label}</label>}</For>
    </Dialog>;
  });
  const cmp = async (c: ScenarioCard) => {
    const ch = await call<Changes | null>("scenario_compare", { path: c.path });
    if (ch) changesDialog(`${c.name} against ${plan}`, plan, ch, `Was = ${plan}, Now = ${c.name}.`, () => <Show when={!isScen}><button class="btn" onClick={() => merge(c)}>Merge…</button></Show>);
  };
  const open = async (path: string) => { const o = await call<Out | null>("open", { path }); if (o) { setOut(o); closeDialog(); } };
  const fresh = async () => {
    const name = await askText("New scenario", "Name (what it tries)", "", "Create");
    if (!name) return;
    const o = await call<Out | null>("new_scenario", { name });
    if (o) { setOut(o); closeDialog(); toast(`Scenario ${name} is open in its own tab: change it freely, then compare it with the plan (Schedule › Scenarios).`, true); }
  };
  openDialog(() => <Dialog title="What-if Scenarios" wide cancel="Close" extra={<Show when={!isScen}><button class="btn pri" onClick={fresh}>New scenario…</button></Show>}>
    <Show when={isScen}><p class="note">This tab is a scenario of <b>{plan}</b>. Open the plan to merge a scenario into it.</p></Show>
    <p class="muted">A scenario is a copy of <b>{plan}</b> (finish {day(finish)}) saved beside it, to try another way of working: change it freely, compare it with the plan, then merge back what you want to keep.</p>
    <Show when={cards.length} fallback={<p class="empty">No scenarios yet. New scenario… makes one and opens it in its own tab.</p>}>
      <table class="tbl"><thead><tr><th>Scenario</th><th class="r">Finish</th><th class="r">Against the plan</th><th class="r">Health</th><th class="r">Tasks</th><th /></tr></thead>
        <tbody><For each={cards}>{c => <tr><td><b>{c.name}</b>{c.open ? <span class="muted"> · open</span> : ""}</td><td class="r">{day(c.finish)}</td><td class="r" classList={{ late: c.var > 0 }}>{c.var > 0 ? `+${c.var}` : c.var} d</td><td class="r" title={c.health === null ? tx("Not assessed") : ""}>{c.health === null ? "—" : c.health.toFixed(0)}</td><td class="r">{c.tasks}</td>
          <td class="r"><button class="btn sm" onClick={() => open(c.path)}>Open</button> <button class="btn sm" onClick={() => cmp(c)}>Compare</button> <Show when={!isScen}><button class="btn sm" onClick={() => merge(c)}>Merge…</button></Show></td></tr>}</For></tbody></table>
    </Show>
  </Dialog>);
};
/** Milestone trend: each milestone's forecast finish at every snapshot and now. */
export const milestoneTrend = async () => {
  const tr = await call<Trend[]>("milestone_trend");
  if (!tr) return;
  openDialog(() => {
    const [pick, setPick] = createSignal<number[]>(tr.slice(0, 6).map(t => t.uid));
    const days = () => [...new Set(tr.flatMap(t => t.points.map(p => p[0])))].sort((a, b) => a - b);
    const sets = () => tr.filter(t => pick().includes(t.uid)).map((t, k) => line(t.name, days().map(d => t.points.find(p => p[0] === d)?.[1] ?? null), palette()[k % 7]));
    const moved = (t: Trend) => t.points.length ? t.points[t.points.length - 1][1] - t.points[0][1] : 0;
    const flip = (u: number) => setPick(pick().includes(u) ? pick().filter(x => x !== u) : pick().length >= 8 ? pick() : [...pick(), u]);
    return <Dialog title="Milestone Trend" wide cancel="Close">
      <Show when={tr.length} fallback={<p class="empty">This plan has no milestones. A milestone is a task of zero duration.</p>}>
        <p class="muted">Each line is a milestone's forecast finish at each snapshot (Progress › Close Period) and now. A flat line keeps its date; a rising line is slipping. Take a snapshot at each update to build the trend.</p>
        <Show when={pick().length}><ChartBox title="Milestone trend" type="line" fmt="date" y="Forecast finish" x="Reported" labels={days().map(d => fmtDay(d))} datasets={sets()} /></Show>
        <div class="fieldlist"><table class="tbl"><thead><tr><th /><th>Milestone</th><th class="r">First forecast</th><th class="r">Forecast now</th><th class="r">Moved (days)</th><th class="r">Baseline</th></tr></thead>
          <tbody><For each={tr}>{t => <tr><td><input type="checkbox" checked={pick().includes(t.uid)} onChange={() => flip(t.uid)} /></td><td>{t.name}</td>
            <td class="r">{t.points.length ? fmtDay(t.points[0][1]) : "—"}</td><td class="r">{t.points.length ? fmtDay(t.points[t.points.length - 1][1]) : "—"}</td>
            <td class="r" classList={{ late: moved(t) > 0 }}>{moved(t) > 0 ? `+${moved(t)}` : moved(t)}</td><td class="r muted">{t.baseline !== null ? fmtDay(t.baseline) : "—"}</td></tr>}</For></tbody></table></div>
        <p class="muted">Tick up to eight milestones to draw.</p>
      </Show>
    </Dialog>;
  });
};
/** Paste Special (Ctrl+Alt+V): values only, formats only or both, optionally transposed. */
export const pasteSpecial = () => {
  const t = F.target();
  if (!t?.paste) return toast("Click in the task sheet or a sheet first.");
  openDialog(() => {
    const [what, setWhat] = createSignal<"all" | "values" | "formats">("all"), [tr, setTr] = createSignal(false);
    return (
      <Dialog title="Paste Special" okText="Paste" ok={() => { t.paste!(what(), tr()); }}>
        <div class="form">
          <Row label="Paste"><div class="stackr">{([["all", "All (values and formats)"], ["values", "Values only"], ["formats", "Formats only"]] as const).map(([k, l]) => <label class="chk"><input type="radio" name="ps" checked={what() === k} onChange={() => setWhat(k)} />{l}</label>)}</div></Row>
          <Row label=""><Check label="Transpose (rows become columns)" value={tr()} set={setTr} /></Row>
        </div>
        <p class="muted">Pastes what you last copied in Datum Plan. Text copied from another spreadsheet or elsewhere pastes as values.</p>
      </Dialog>
    );
  });
};

/** A one-page guide for people coming from other scheduling or spreadsheet programs. */
// ---------- the guide (PDF, English or Chinese) ----------
/** Help › Guide: downloads the guide for this version from GitHub, checks it, saves it in Downloads and opens it. */
export const guide = () => openDialog(() => {
  const [busy, setBusy] = createSignal("");
  const get = async (lang: string) => {
    setBusy(lang);
    try {
      const path = await call<string>("guide", { lang });
      if (path) { toast(`Saved in Downloads and opened: ${path}`, true); closeDialog(); }
    } finally { setBusy(""); }
  };
  const Card = (p: { lang: string; title: string; sub: string }) => (
    <button class="guidecard" disabled={!!busy()} onClick={() => get(p.lang)}>
      <svg class="ic"><use href="#i-pdf" /></svg><b>{p.title}</b><span>{busy() === p.lang ? "Downloading…" : p.sub}</span>
    </button>
  );
  return (
    <Dialog title="Datum Plan Guide" help="guide">
      <p>A step-by-step guide to Datum Plan, with pictures: from your first plan to progress, reports and risk. Choose a language; it downloads from GitHub, is checked, saved in your Downloads folder and opened.</p>
      <div class="guidecards">
        <Card lang="en" title="English" sub="Datum Plan Guide (PDF)" />
        <Card lang="zh" title="中文" sub="Datum Plan 使用指南 (PDF)" />
      </div>
      <p class="muted">The guide matches this version of Datum Plan. You need an internet connection the first time.</p>
    </Dialog>
  );
});

export const gettingStarted = () => openDialog(() => (
  <Dialog title="Getting started" wide>
    <div class="gloss">
      <h4>If you have used a scheduling program</h4>
      <dl><dt>The layout</dt><dd>Ribbon on top, task sheet on the left, Gantt chart on the right, timeline above. Type a task name, a duration ("5d", "2w", "0" for a milestone) and predecessors ("3", "4SS+2d").</dd>
        <dt>Where things are</dt><dd><b>Task</b>: clipboard, font, insert, % complete, link and indent. <b>Schedule</b>: links, outline, leveling, critical path. <b>Progress</b>: status date, Update Progress, baselines. <b>Report</b>: dashboards, S-curves, print.</dd>
        <dt>Views</dt><dd>The left sidebar switches views: Setup, Gantt, Tracking, Network, Calendar, usage, resources, Sheets, reports.</dd></dl>
      <h4>If you plan with activity IDs and codes</h4>
      <dl><dt>Activity IDs, codes, steps</dt><dd>Activity ID is a column; activity codes, steps, notebook and expenses are tabs in the details pane under the chart.</dd>
        <dt>Longest path and float</dt><dd>Schedule › Longest Path; Total Float and Free Float are columns (right-click a heading › Insert Column › Schedule).</dd></dl>
      <h4>If you know spreadsheets</h4>
      <dl><dt>The sheet works like a spreadsheet</dt><dd>Drag to select, Ctrl+C / Ctrl+V with other spreadsheets, the fill handle (drag the small square; Ctrl copies), Ctrl+D, Ctrl+Alt+V for Paste Special, Ctrl+B/I/U.</dd>
        <dt>Formulas</dt><dd>Right-click a heading › New Formula Column, e.g. =[% Complete]-[Baseline % Complete]. The Sheets view holds free spreadsheets that can read the plan.</dd></dl>
      <h4>Finding things</h4>
      <dl><dt>Tell me (Ctrl+K)</dt><dd>Type what you want to do, e.g. "baseline", "print", "critical".</dd><dt>Glossary</dt><dd>Help › Glossary explains FS, SS, float, baseline and other terms.</dd></dl>
    </div>
  </Dialog>
));

/** Plain-language explanations of planning terms, for people coming from spreadsheets. */
export const GLOSSARY: [string, [string, string][]][] = [
  ["Links (dependencies)", [["FS: Finish-to-Start", "The task starts after its predecessor finishes. The usual link (e.g. pour, then cure)."], ["SS: Start-to-Start", "The task starts when (or after) its predecessor starts. Both can run together."],
    ["FF: Finish-to-Finish", "The task finishes when (or after) its predecessor finishes."], ["SF: Start-to-Finish", "The task finishes when its predecessor starts. Rare: used for hand-overs."],
    ["Lag (+2d) and lead (−2d)", "A wait after the link (+2 days), or an overlap (−2 days or −20%). Written after the type: 4FS+2d. An elapsed lag counts round the clock, weekends included: 4FS+7ed (also eh, ew), on links to other plans too."], ["Driving link", "The link that actually sets the task's date. Shown bold."]]],
  ["Float and the critical path", [["Total float (slack)", "How long a task can slip before it delays the project finish."], ["Free float", "How long a task can slip before it delays its next task."],
    ["Critical task", "A task with no float: if it slips, the finish slips. Shown in red."], ["Critical path", "The chain of critical tasks from start to finish."], ["Longest path", "The chain that drives the finish date, counting calendars and constraints."]]],
  ["Tasks", [["Summary task", "A parent row that rolls up its subtasks' dates, work and cost (the WBS)."], ["Milestone", "A moment with no duration, such as an approval. Shown as a diamond."],
    ["Manual / Auto scheduled", "Auto tasks move with their links and calendars; manual ones stay where you put them."], ["Constraint", "A fixed date rule, e.g. Start No Earlier Than (SNET) or Must Finish On (MFO). As Soon As Possible means none."],
    ["Deadline", "A target date that flags the task when missed without moving it."], ["Activity ID", "A short code for each task (A1010…)."], ["Task type", "Which of duration, work and units stays fixed when you change one of them."], ["Work contour", "How the people’s hours spread over the task: flat, front or back loaded, peaks, bell, turtle or your own curve."]]],
  ["Progress", [["Status date", "The date the progress is reported to. Work before it should be done; after it, still to do."], ["% complete", "How much of the duration is done."], ["Baseline", "A saved copy of the plan, used to compare later (variance)."],
    ["Closed period", "A record of the plan at a reporting period (Close Period), used for trends."], ["SPI / CPI", "Earned value indices: below 1 means behind schedule (SPI) or over budget (CPI)."]]],
];
export const glossary = () => openDialog(() => {
  const [q, setQ] = createSignal("");
  return (
    <Dialog title="Glossary" wide>
      <input class="find" placeholder="Search terms" value={q()} onInput={e => setQ(e.currentTarget.value)} />
      <div class="gloss"><For each={GLOSSARY}>{([h, list]) => { const f = () => list.filter(x => (x[0] + x[1] + tx(x[0]) + tx(x[1])).toLowerCase().includes(q().toLowerCase())); return <Show when={f().length}><h4>{tx(h)}</h4><dl><For each={f()}>{([t, d]) => <><dt>{tx(t) !== t ? `${tx(t)} (${t})` : t}</dt><dd>{tx(d)}</dd></>}</For></dl></Show>; }}</For></div>
    </Dialog>
  );
});
export const shortcuts = () => openDialog(() => (
  <Dialog title="Keyboard Shortcuts">
    <div class="keycols"><For each={SHORTCUTS}>{([h, list]) => <div><h4>{tx(h)}</h4><table class="keys"><tbody><For each={list}>{([k, v]) => <tr><td>{tx(k)}</td><td>{tx(v)}</td></tr>}</For></tbody></table></div>}</For></div>
  </Dialog>
));
const SHORTCUTS: [string, [string, string][]][] = [
  ["Task sheet", [["Insert", "New task"], ["Ctrl+Up / Ctrl+Down (editing)", "Step a duration or number (also ▲▼ on the cell)"], ["Ctrl++ / Ctrl+−", "Insert / delete task"], ["Delete", "Clear cells (whole rows: delete tasks)"], ["Alt+Shift+→ / ←", "Indent / outdent"], ["F2 or Enter", "Edit the cell"], ["Enter / Tab (editing)", "Save and move down / right"],
    ["Ctrl+Enter (editing)", "Put the value in every selected cell"], ["Esc", "Cancel the edit or selection"], ["Ctrl+D", "Fill down"], ["Alt+↓ or F4", "Open a cell's list"], ["Ctrl+F2", "Link selected tasks"], ["Shift+F2", "Task information"],
    ["Ctrl+F, F3", "Find in the task sheet, find next"], ["Ctrl+H", "Replace in the task sheet"], ["Ctrl+G", "Go to a task ID"], ["Drag a selected row's ID", "Move the task (with the tasks under it) to another place"], ["Ctrl+A", "Select all"], ["Ctrl+B / I / U", "Bold, italic, underline"], ["Ctrl+Alt+V", "Paste Special"]]],
  ["Gantt chart", [["Ctrl+wheel", "Zoom the timescale"], ["Ctrl++ / Ctrl+− / Ctrl+0", "Zoom in, out, entire project (click the chart first)"], ["Drag a bar", "Move it; drag its end to resize, its progress line to update"],
    ["Drag down to a task", "Link finish-to-start (Shift: start-to-start, Ctrl: finish-to-finish)"], ["Esc", "Cancel the drag"]]],
  ["Everywhere", [["Ctrl+C / X / V", "Copy, cut, paste"], ["Ctrl+Z / Y", "Undo, redo"], ["Ctrl+S", "Save"], ["Ctrl+O", "Open"], ["Ctrl+N", "New"], ["Ctrl+P", "Print"], ["Ctrl+Tab / Ctrl+W", "Next plan tab, close plan"],
    ["Ctrl+K or Alt+Q", "Tell me what you want to do"], ["Ctrl+Alt+D", "Status date"], ["Ctrl+Alt+B", "Set baseline"], ["Ctrl+Alt+U", "Update period"], ["Ctrl+F1", "Collapse or pin the ribbon"], ["Alt, then letters", "KeyTips: open a tab and run its commands from the keyboard (Esc steps back)"], ["F1", "This list"], ["F7", "Spelling"]]],
];
/** Confirms closing with unsaved changes. */
export const confirmClose = (then: () => void) => openDialog(() => {
  const dirty = (out()?.tabs ?? []).filter(t => t.dirty).map(t => t.name);
  return (
    <Dialog title="Save changes?" okText={dirty.length > 1 ? "Save All" : "Save"} cancel="Cancel" ok={async () => { const o = await call<Out | null>("save_all"); if (o) then(); return !!o; }}
      extra={<button class="btn" onClick={() => { closeDialog(); then(); }}>Don't save</button>}>
      <p>{dirty.length > 1 ? `These plans have unsaved changes: ${dirty.join(", ")}. Save them?` : `Do you want to save the changes to “${dirty[0] ?? P().name}”?`}</p>
    </Dialog>
  );
});
export { produce, opts, grid, query };

// ---------- formula columns (spreadsheet style, by column) ----------
const TYPES: [string, string][] = [["number", "Number"], ["text", "Text"], ["date", "Date"], ["duration", "Duration"], ["cost", "Cost"], ["flag", "Yes/No"]];
const FUNCS: [string, string][] = [
  ["IF(test, then, else)", "IF(, , )"], ["IFS(test1, v1, test2, v2)", "IFS(, , , )"], ["AND / OR / NOT", "AND(, )"], ["ROUND(x, digits)", "ROUND(, 0)"], ["MIN / MAX", "MAX(, )"], ["ABS(x)", "ABS()"],
  ["SUM / AVERAGE", "SUM(, )"], ["IFERROR(x, alt)", "IFERROR(, 0)"], ["TODAY()", "TODAY()"], ["WORKDAY(date, days)", "WORKDAY(, )"], ["NETWORKDAYS(a, b)", "NETWORKDAYS(, )"],
  ["DATEDIF / DAYS(end, start)", "DAYS(, )"], ["EDATE(date, months)", "EDATE(, 1)"], ["YEAR / MONTH / WEEKNUM", "WEEKNUM()"], ["TEXT(x, format)", 'TEXT(, "dd-mmm-yy")'],
  ["LEFT / RIGHT / MID", "LEFT(, 3)"], ["CONCAT(a, b)", "CONCAT(, )"], ["UPPER / LOWER / TRIM", "UPPER()"], ["SWITCH(x, v1, r1, …)", "SWITCH(, , )"],
];
export const formulaColumn = (key?: string, insertAt?: number) => openDialog(() => {
  const existing = key ? P().fields.find(f => f.key === key) : undefined;
  const [kind, setKind] = createSignal(key ? key.replace(/\d+$/, "") : "number");
  const [title, setTitle] = createSignal(existing?.alias ?? "");
  const [f, setF] = createSignal(existing?.formula?.startsWith("=") ? existing.formula : existing?.formula ? `=${existing.formula}` : "=");
  const [err, setErr] = createSignal("");
  let box!: HTMLTextAreaElement;
  const insert = (t: string) => { const a = box.selectionStart ?? f().length, b = box.selectionEnd ?? a; setF(f().slice(0, a) + t + f().slice(b)); setTimeout(() => { box.focus(); box.selectionStart = box.selectionEnd = a + t.length; }); };
  const free = () => { const used = new Set([...P().fields.map(x => x.key), ...cols().map(c => c[0].replace(/^c:/, ""))]); for (let k = 1; k <= 30; k++) { const x = `${kind()}${k}`; if (!used.has(x) && fields().task.some(t => t.key === `c:${x}`)) return x; } return null; };
  const [find, setFind] = createSignal("");
  const list = createMemo(() => fields().task.filter(x => !x.key.startsWith("c:") || P().fields.some(d => `c:${d.key}` === x.key && d.alias)).map(x => [x.key, P().fields.find(d => `c:${d.key}` === x.key)?.alias || P().titles?.[x.key] || x.name] as [string, string]).filter(x => x[1].toLowerCase().includes(find().toLowerCase())).slice(0, 120));
  const save = async () => {
    const k = key ?? free();
    if (!k) { setErr(`All ${kind()} fields are in use.`); return false; }
    if (!title().trim()) { setErr("Give the column a name."); return false; }
    const def = { ...(existing ?? { lookup: [], restrict: false, default: "", rollup: "None", indicators: [], show_icons: false }), key: k, alias: title().trim(), formula: f().trim() === "=" ? "" : f().trim() };
    try { await invoke("apply", { op: { FieldDef: { def } } }).then(o => setOut(o as Out)); } catch (e) { setErr(String(e)); return false; }
    if (!cols().some(c => c[0] === `c:${k}`)) { const v = [...cols()]; v.splice(insertAt ?? v.length, 0, [`c:${k}`, 110]); saveCols(v); }
    toast(`${title()} = ${def.formula || "(no formula)"}`, true);
  };
  return (
    <Dialog title={key ? `Formula for ${existing?.alias || key}` : "New Formula Column"} wide help="formula" ok={save} okText={key ? "Save" : "Add column"}>
      <div class="cols2">
        <div class="form">
          <Row label="Column name"><Text value={title()} set={setTitle} placeholder="e.g. Progress variance" /></Row>
          <Row label="Type"><Pick value={kind()} set={setKind} options={key ? TYPES.filter(t => t[0] === kind()) : TYPES} /></Row>
          <Row label="Formula"><div>
            <textarea class="formula" ref={box} value={f()} onInput={e => { setF(e.currentTarget.value); setErr(""); }} placeholder="=[% Complete]-[Baseline % Complete]" />
            <div class="ptools"><For each={["+", "-", "*", "/", "&", "=", "<>", ">", "<", "(", ")"]}>{o => <button class="btn sm" onClick={() => insert(o)}>{o}</button>}</For></div>
            <Show when={err()}><div class="late">{err()}</div></Show>
            <p class="muted">Spreadsheet formulas, one per column: it is worked out for every task. Refer to other columns by name in square brackets, e.g. <code>=[Cost]-[Baseline Cost]</code>, <code>=IF([Finish]&gt;[Baseline Finish],"Late","On time")</code>. The plan's defined names work too: <code>=[Cost]*(1+VAT)</code>. Dates are spreadsheet dates; durations are in days.</p>
          </div></Row>
          <Row label="Functions"><select onChange={e => { insert(e.currentTarget.value); e.currentTarget.value = ""; }}><option value="">Insert function…</option><For each={FUNCS}>{x => <option value={x[1]}>{x[0]}</option>}</For></select></Row>
        </div>
        <div>
          <input class="find" placeholder="Find a field to insert" value={find()} onInput={e => setFind(e.currentTarget.value)} />
          <div class="fieldlist short"><table class="tbl"><tbody><For each={list()}>{([, n]) => <tr class="link" onClick={() => insert(`[${n}]`)}><td>[{n}]</td></tr>}</For></tbody></table></div>
        </div>
      </div>
    </Dialog>
  );
});

// ---------- reporting periods ----------
export const periodSettings = () => openDialog(() => {
  const [o, setO] = createStore({ ...P().periods });
  return (
    <Dialog title="Reporting Periods" help="period" ok={() => act({ ProjectSet: { field: "periods", value: { ...o } } })}>
      <div class="form">
        <Row label="Week ends on"><Pick value={String(o.week_end)} set={x => setO("week_end", +x)} options={["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"].map((d, k) => [String(k), d] as [string, string])} /></Row>
        <Row label="Month closes on"><Pick value={String(o.month_end)} set={x => setO("month_end", +x)} options={[["0", "Last day of the month"], ...Array.from({ length: 28 }, (_, k) => [String(k + 1), `Day ${k + 1}`] as [string, string])]} /></Row>
        <Row label="Weight progress by"><Pick value={o.weight} set={x => setO("weight", x)} options={[["duration", "Duration"], ["cost", "Cost (baseline)"], ["work", "Hours"], ["physical", "Physical % complete"]]} /></Row>
      </div>
      <p class="muted">Weekly and monthly reports and S-curves use these cut-offs. They are saved with this plan.</p>
    </Dialog>
  );
});

// ---------- bar styles (colours of each bar type) ----------
export const barStyles = () => openDialog(() => {
  const cur = { name: "Custom", fill: "#A9CAF6", edge: "#2F6FCF", cfill: "#F2B0B0", crit: "#C73B3B", sum: "#0C1A2B", grid: false, ...(P().ui?.gantt ?? {}) };
  const [st, setSt] = createStore({ ...cur });
  const rows: ["fill" | "edge" | "cfill" | "crit" | "sum", string][] = [["fill", "Task bar"], ["edge", "Task outline and progress"], ["cfill", "Critical task bar"], ["crit", "Critical outline and progress"], ["sum", "Summary and milestone"]];
  return (
    <Dialog title="Bar Styles" help="format" ok={() => act({ Ui: { key: "gantt", value: { ...st, name: "Custom" } } })}>
      <div class="form"><For each={rows}>{([k, l]) => <Row label={l}><input type="color" value={st[k] as string} onInput={e => setSt(k, e.currentTarget.value)} /></Row>}</For>
        <Row label=""><Check label="Horizontal gridlines in the chart" value={!!st.grid} set={v => setSt("grid", v)} /></Row></div>
      <p class="muted">Pick a ready-made look in Gantt Format › Chart Style, or set each colour here.</p>
    </Dialog>
  );
});

/** Format › Text Styles: bold, italic, font and fill colours for every row of a kind (kept in the plan). */
export const textStyles = () => openDialog(() => {
  const [st, setSt] = createStore(Object.fromEntries(F.ROW_KINDS.map(([k]) => [k, F.parse(F.textStyles()[k])])) as Record<string, F.St>);
  const put = (k: string, v: Partial<F.St>) => setSt(k, x => ({ ...x, ...v }));
  const Colour = (p: { k: string; f: "c" | "f" }) => <span class="inline"><input type="color" value={st[p.k][p.f] || (p.f === "c" ? "#0C1A2B" : "#FFFFFF")} onInput={e => put(p.k, { [p.f]: e.currentTarget.value })} />
    <Show when={st[p.k][p.f]}><button class="btn sm" title="No colour" onClick={() => put(p.k, { [p.f]: undefined })}>×</button></Show></span>;
  return (
    <Dialog title="Text Styles" help="format" ok={() => act({ Ui: { key: "textStyles", value: Object.fromEntries(F.ROW_KINDS.map(([k]) => [k, F.ser(st[k])]).filter(x => x[1])) } })}>
      <table class="tstyles"><thead><tr><th /><th>Bold</th><th>Italic</th><th>Font colour</th><th>Fill</th><th>Sample</th></tr></thead><tbody>
        <For each={F.ROW_KINDS}>{([k, l]) => <tr><td>{l}</td>
          <td><input type="checkbox" checked={!!st[k].b} onChange={e => put(k, { b: e.currentTarget.checked })} /></td>
          <td><input type="checkbox" checked={!!st[k].i} onChange={e => put(k, { i: e.currentTarget.checked })} /></td>
          <td><Colour k={k} f="c" /></td><td><Colour k={k} f="f" /></td>
          <td><span class="tsample" style={F.css(F.ser(st[k]))}>Task name 12d</span></td></tr>}</For>
      </tbody></table>
      <p class="muted">Every row of a kind takes its style in the task sheet and printouts; a row's own formatting (Font group) goes on top. To format only the project row, select it and use the Font group.</p>
    </Dialog>
  );
});

// ---------- recurring task ----------
export const recurring = (at: number) => openDialog(() => {
  const [v, setV] = createStore({ name: "Weekly meeting", dur: "1h", every: "week", interval: 1, count: 10, start: P().start });
  return (
    <Dialog title="Recurring Task Information" ok={() => act({ Recurring: { at, name: v.name, dur: v.dur, every: v.every, interval: +v.interval, count: +v.count, start: v.start } })}>
      <div class="form">
        <Row label="Task name"><Text value={v.name} set={x => setV("name", x)} /></Row>
        <Row label="Duration"><Text value={v.dur} set={x => setV("dur", x)} /></Row>
        <Row label="Recur every"><span class="inline"><input type="number" min="1" style={{ width: "60px" }} value={v.interval} onChange={e => setV("interval", +e.currentTarget.value)} /> <Pick value={v.every} set={x => setV("every", x)} options={[["day", "working day(s)"], ["week", "week(s)"], ["month", "month(s)"]]} /></span></Row>
        <Row label="Start"><Text type="date" value={v.start} set={x => setV("start", x)} /></Row>
        <Row label="Occurrences"><Text type="number" value={v.count} set={x => setV("count", +x)} /></Row>
      </div>
      <p class="muted">Adds a summary task with one task per occurrence, each held to its date (Start No Earlier Than).</p>
    </Dialog>
  );
});

// ---------- global change ----------
export const globalChange = (selected: number[]) => openDialog(() => {
  const editable = () => fields().task.filter(f => f.edit).map(f => [f.key, P().fields.find(d => `c:${d.key}` === f.key)?.alias || P().titles?.[f.key] || f.name] as [string, string]);
  const [key, setKey] = createSignal("pct"), [val, setVal] = createSignal(""), [scope, setScope] = createSignal(selected.length ? "sel" : "view");
  const targets = () => (scope() === "sel" ? selected : grid().rows.filter(r => r.kind === "task").map(r => r.uid));
  return (
    <Dialog title="Global Change" okText="Change" ok={async () => {
      const t = targets();
      if (!t.length) { toast("No tasks to change."); return false; }
      const ok = await act({ Cells: { cells: t.map(uid => [uid, key(), val()]) } });
      if (ok) toast(`${t.length} tasks changed.`, true);
      return ok;
    }}>
      <div class="form">
        <Row label="Field"><Pick value={key()} set={setKey} options={editable()} /></Row>
        <Row label="New value"><Text value={val()} set={setVal} placeholder="e.g. 50, 3d, 15-Nov-26, Engineer[50%]" /></Row>
        <Row label="Apply to"><Pick value={scope()} set={setScope} options={[["sel", `Selected tasks (${selected.length})`], ["view", `All tasks in the view (${grid().rows.filter(r => r.kind === "task").length})`]]} /></Row>
      </div>
      <p class="muted">Use a filter first to change only some tasks. Undo (Ctrl+Z) reverses the whole change in one step.</p>
    </Dialog>
  );
});

// ---------- conditional formatting ----------
export type CfRule = { key: string; test: string; value: string; color: string; bg: string; bold: boolean };
export const cfRules = (): CfRule[] => (P().ui?.cf ?? []) as CfRule[];
export const condFormat = (key?: string) => openDialog(() => {
  const [list, setList] = createStore<CfRule[]>(JSON.parse(JSON.stringify(cfRules().length || !key ? cfRules() : [{ key, test: "<", value: "0", color: "#C0392B", bg: "", bold: true }])));
  const opts = () => fields().task.map(f => [f.key, P().fields.find(d => `c:${d.key}` === f.key)?.alias || P().titles?.[f.key] || f.name] as [string, string]);
  return (
    <Dialog title="Conditional Formatting" wide help="format" ok={() => act({ Ui: { key: "cf", value: JSON.parse(JSON.stringify(list)) } })}>
      <table class="tbl"><thead><tr><th>Column</th><th>When the value</th><th>Value</th><th>Text</th><th>Fill</th><th>Bold</th><th /></tr></thead><tbody>
        <For each={list}>{(x, i) => <tr>
          <td><Pick value={x.key} set={v => setList(i(), "key", v)} options={opts()} /></td>
          <td><Pick value={x.test} set={v => setList(i(), "test", v)} options={[["<", "is less than"], [">", "is greater than"], ["=", "equals"], ["!=", "does not equal"], ["contains", "contains"], ["empty", "is empty"], ["any", "is not empty"]]} /></td>
          <td><input value={x.value} size="10" onChange={e => setList(i(), "value", e.currentTarget.value)} /></td>
          <td><input type="color" value={x.color || "#000000"} onInput={e => setList(i(), "color", e.currentTarget.value)} /></td>
          <td><input type="color" value={x.bg || "#ffffff"} onInput={e => setList(i(), "bg", e.currentTarget.value)} /><button class="x" title="No fill" onClick={() => setList(i(), "bg", "")}>∅</button></td>
          <td><input type="checkbox" checked={x.bold} onChange={e => setList(i(), "bold", e.currentTarget.checked)} /></td>
          <td><button class="x" onClick={() => setList(v => v.filter((_, j) => j !== i()))}>×</button></td></tr>}</For>
        <tr class="add"><td colspan="7"><button class="btn sm" onClick={() => setList(v => [...v, { key: key ?? "tf", test: "<", value: "0", color: "#C0392B", bg: "", bold: true }])}>+ Rule</button></td></tr>
      </tbody></table>
      <p class="muted">Numbers, dates and durations compare as numbers (e.g. Total Slack is less than 0, % Complete Variance is less than -10). The first matching rule wins.</p>
    </Dialog>
  );
});
/** The style a cell gets from the conditional formatting rules. */
export const cfStyle = (key: string, text: string): Record<string, string> | undefined => {
  const n = parseFloat(text.replace(/[^\d.\-]/g, ""));
  for (const r of cfRules()) {
    if (r.key !== key) continue;
    const v = parseFloat(r.value);
    const hit = r.test === "empty" ? !text : r.test === "any" ? !!text : r.test === "contains" ? text.toLowerCase().includes(r.value.toLowerCase())
      : !isNaN(n) && !isNaN(v) ? (r.test === "<" ? n < v : r.test === ">" ? n > v : r.test === "=" ? n === v : n !== v)
      : r.test === "=" ? text.toLowerCase() === r.value.toLowerCase() : r.test === "!=" ? text.toLowerCase() !== r.value.toLowerCase() : false;
    if (hit) return { color: r.color, ...(r.bg ? { background: `${r.bg} !important` } : {}), ...(r.bold ? { "font-weight": "700" } : {}) };
  }
  return undefined;
};

// ---------- levelling preview ----------
/** Shows what levelling would move before it changes anything. */
export const levelPreview = async (uids: number[]) => {
  const v = await call<LevelPreview>("level_preview", { uids });
  if (!v) return;
  if (!v.moved.length) { toast(v.over_before ? "Levelling cannot move anything: the overallocated tasks are started, fixed or manual." : "Nobody is overallocated: nothing to level.", !v.over_before); return; }
  openDialog(() => (
    <Dialog title={`Level ${uids.length ? "selection" : "all"}: preview`} wide help="leveling" okText="Level" ok={async () => {
      const ok = await act({ Level: { uids, clear: false } });
      if (ok) toast(`Resources leveled: ${v.moved.length} tasks moved.`, true);
    }}>
      <div class="kpis small">
        <div class="kpi"><div class="v">{v.moved.length}</div><div class="l">tasks move</div></div>
        <div class="kpi" classList={{ bad: v.new_finish > v.finish }}><div class="v">{fmtAt(v.finish, true)} → {fmtAt(v.new_finish, true)}</div><div class="l">project finish</div></div>
        <div class="kpi" classList={{ good: v.over_after < v.over_before }}><div class="v">{v.over_before} → {v.over_after}</div><div class="l">days with someone overallocated</div></div>
      </div>
      <div class="mapwrap"><table class="tbl"><thead><tr><th>Task</th><th>Start</th><th>New start</th><th>Finish</th><th>New finish</th></tr></thead>
        <tbody><For each={v.moved}>{m => <tr><td>{m.name}</td><td>{fmtAt(m.start)}</td><td><b>{fmtAt(m.new_start)}</b></td><td>{fmtAt(m.finish, true)}</td><td><b>{fmtAt(m.new_finish, true)}</b></td></tr>}</For></tbody></table></div>
      <p class="muted">Nothing changes until you click Level. Clear Leveling takes the delays out again.</p>
    </Dialog>
  ));
};

// ---------- Assign people to a role ----------
type RoleOut = { uid: number; name: string; group: string; needed: number; tasks: { uid: number; id: number; name: string; hours: number; start: string | null; finish: string | null }[]; people: { uid: number; name: string; group: string; same_trade: boolean; cover: number; fits: boolean }[] };
/** A role's tasks and the people who could take them (free hours on the role's days); one click hands the chosen tasks to a person. */
export const assignRole = (role: number) => openDialog(() => {
  const [pick, setPick] = createSignal<number[] | null>(null);
  const [o, setO] = createSignal<RoleOut | null>(null);
  const [err, setErr] = createSignal("");
  const load = () => call<RoleOut>("role_candidates", { role, uids: pick() ?? [] }).then(x => { setO(x ?? null); setErr(""); }, e => setErr(String(e)));
  load();
  const chosen = () => pick() ?? o()?.tasks.map(t => t.uid) ?? [];
  const toggle = (uid: number, on: boolean) => { const all = o()?.tasks.map(t => t.uid) ?? []; const cur = chosen(); setPick(on ? [...new Set([...cur, uid])] : cur.filter(x => x !== uid)); if (pick()!.length === all.length) setPick(null); load(); };
  const give = async (person: number, name: string) => {
    if (!chosen().length) return toast("Choose at least one task.");
    await act({ RoleAssign: { role, person, uids: pick() ?? [] } });
    toast(`${name} takes the role's work on ${chosen().length} task${chosen().length === 1 ? "" : "s"}.`, true);
    closeDialog();
  };
  const h = (x: number) => `${Math.round(x * 10) / 10} h`;
  return (
    <Dialog title={`Assign People: ${o()?.name ?? ""}`} wide okText="Close">
      <div class="dbody">
        <Show when={err()}><p class="dwarn">{err()}</p></Show>
        <Show when={o()}>{x => <>
          <p class="muted">The role's tasks: tick those to hand over ({h(x().needed)} of work). People who can take it all on the role's days come first.</p>
          <table class="tbl"><thead><tr><th /><th>ID</th><th>Task</th><th class="r">Hours</th><th>Start</th><th>Finish</th></tr></thead><tbody>
            <For each={x().tasks} fallback={<tr><td colspan="6" class="muted">The role is on no tasks.</td></tr>}>{t => <tr>
              <td><input type="checkbox" checked={chosen().includes(t.uid)} onChange={e => toggle(t.uid, e.currentTarget.checked)} /></td>
              <td class="muted">{t.id}</td><td>{t.name}</td><td class="r">{h(t.hours)}</td><td>{t.start ?? ""}</td><td>{t.finish ?? ""}</td></tr>}</For></tbody></table>
          <h3>People</h3>
          <table class="tbl"><thead><tr><th>Name</th><th>Group</th><th class="r">Can take</th><th /></tr></thead><tbody>
            <For each={x().people} fallback={<tr><td colspan="4" class="muted">No people yet: add work resources on the Resource Sheet.</td></tr>}>{c => <tr classList={{ muted: !c.same_trade }}>
              <td><b>{c.name}</b></td><td>{c.group}{c.same_trade ? "" : " (other trade)"}</td>
              <td class="r" classList={{ late: !c.fits }} title="Free hours on the role's days, up to what the role needs each day">{h(c.cover)} of {h(x().needed)}</td>
              <td><button class="btn sm" classList={{ pri: c.fits && c.same_trade }} onClick={() => give(c.uid, c.name)}>Give to {c.name}</button></td></tr>}</For></tbody></table>
        </>}</Show>
      </div>
    </Dialog>
  );
});
