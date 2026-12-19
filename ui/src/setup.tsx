// Project Setup: a step-by-step page (sidebar › Setup), shown first for new plans. Each step holds the
// settings of one part of the plan, laid out like File › Options; the last step finishes the setup.
import { dayName, tx } from "./i18n";
import { For, Show, createSignal, JSX } from "solid-js";
import { act, call, grid, P, refresh, setSetupOpen, toast, opts } from "./store";
import { Calendar } from "./api";
import * as D from "./dialogs";
import { CurrencyPick } from "./backstage";
import { Help } from "./help";
import { Library } from "./pictures";

const STEPS = ["Project", "Calendar", "Scheduling", "Currency", "WBS", "Resources", "Logos", "Finish"];
const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const hm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const mins = (t: string) => { const [h, m] = t.split(":").map(Number); return (h || 0) * 60 + (m || 0); };

/** One setting: name and a line of help on the left, the control on the right (as in File › Options). */
const Opt = (p: { l: string; hint?: string; children: JSX.Element }) => <div class="opt"><div><b>{p.l}</b>{p.hint && <small>{p.hint}</small>}</div><div class="ctl">{p.children}</div></div>;

export const Setup = () => {
  const [step, setStep] = createSignal(0);
  const p = () => P();
  const last = STEPS.length - 1;
  const put = (field: string, value: unknown) => act({ ProjectSet: { field, value } });
  const proj = (x: Partial<{ name: string; start: string; status: string; calendar: string; day_hours: number; manual_default: boolean }>) =>
    act({ Project: { name: p().name, start: p().start, status: p().status ?? "", calendar: p().calendar, day_hours: p().day_min / 60, manual_default: p().manual_default, ...x } });
  const sopt = (x: object) => put("opts", { ...p().opts, ...x });
  const [wbs, setWbs] = createSignal("Phase 1\n  Design\n  Approvals\nPhase 2\n  Build\n  Test\nHandover");
  const [res, setRes] = createSignal("");
  const finish = (done = true) => { if (done) put("setup_done", true); setSetupOpen(false); if (done) toast("Project set up. Add tasks in the Gantt chart.", true); };
  // ---- the project calendar: working days and hours, edited here ----
  const cal = (): Calendar | undefined => p().calendars.find(c => c.name === p().calendar);
  const shifts = () => cal()?.week.find(d => d.length) ?? [[480, 720], [780, 1020]];
  const span = () => { const s = shifts(); return { from: s[0][0], to: s[s.length - 1][1], lunch: s.length > 1 ? s[1][0] - s[0][1] : 0 }; };
  const putCal = (week: [number, number][][]) => { const c = cal(); if (c) return act({ CalPut: { old: c.name, cal: { ...c, week } } }); };
  const toggleDay = (k: number) => { const c = cal(); if (!c) return; const w = c.week.map(d => [...d]); w[k] = w[k].length ? [] : shifts().map(x => [...x] as [number, number]); if (w.every(d => !d.length)) return toast("Keep at least one working day."); putCal(w); };
  const setHours = async (from: number, to: number, lunch: number) => {
    const c = cal(); if (!c || to <= from) return toast("The day must end after it starts.");
    const mid = Math.min(Math.max(720, from), to);
    const s: [number, number][] = lunch > 0 && mid > from && mid + lunch < to ? [[from, mid], [mid + lunch, to]] : [[from, to]];
    if (await putCal(c.week.map(d => (d.length ? s.map(x => [...x] as [number, number]) : []))))
      await proj({ day_hours: Math.round(((to - from - (s.length > 1 ? lunch : 0)) / 60) * 100) / 100 });
  };
  const addWbs = async () => {
    const lines = wbs().split("\n").filter(l => l.trim());
    if (!lines.length) return;
    const lv = lines.map(l => Math.floor((l.match(/^\s*/)![0].replace(/\t/g, "  ").length) / 2));
    const at = grid().total;
    if (!(await act({ InsertRows: { at, rows: lines.map(l => [["name", l.trim()]]) } }))) return;
    await refresh();
    const rows = grid().rows.filter(r => r.uid > 0 && r.id > at).sort((a, b) => a.id - b.id);
    for (let L = 1; L <= Math.max(...lv); L++) {
      const u = rows.filter((_, k) => lv[k] >= L).map(r => r.uid);
      if (u.length) await act({ Indent: { uids: u } }, true);
    }
    toast(`${lines.length} WBS rows added.`, true);
    setStep(step() + 1);
  };
  const addRes = async () => {
    const names = res().split(/[\n,]/).map(x => x.trim()).filter(Boolean);
    for (const n of names) await act({ ResInsert: { name: n } }, true);
    if (names.length) toast(`${names.length} resources added.`, true);
    setRes(""); setStep(step() + 1);
  };
  const workDays = () => (cal()?.week ?? []).map((d, k) => (d.length ? dayName(k) : "")).filter(Boolean);
  return (
    <aside class="setup">
      <header><b>Project Setup</b><Help k="setup" /><span class="muted small">Step {step() + 1} of {STEPS.length}</span><button class="x" title="Close (reopen it from the Setup icon in the sidebar)" onClick={() => setSetupOpen(false)}>×</button></header>
      <ol class="steps"><For each={STEPS}>{(s, k) => <li classList={{ on: k() === step(), done: k() < step() }} onClick={() => setStep(k())}>{tx(s)}</li>}</For></ol>
      <div class="sbody">
        <Show when={step() === 0}>
          <h3>Project</h3><p class="muted">What the project is. Everything can be changed later in Project › Project Information.</p>
          <Opt l="Project name" hint="Also the name of the project row and of reports."><input value={p().name} onChange={e => proj({ name: e.currentTarget.value })} /></Opt>
          <Opt l="Project code"><input value={p().code} onChange={e => put("code", e.currentTarget.value)} /></Opt>
          <Opt l="Description"><input value={p().description} onChange={e => put("description", e.currentTarget.value)} /></Opt>
          <Opt l="Start date" hint="Tasks without links start here."><input type="date" value={p().start} onChange={e => proj({ start: e.currentTarget.value })} /></Opt>
          <Opt l="Status date" hint="The day progress is measured to; leave empty until you report progress."><input type="date" value={p().status ?? ""} onChange={e => proj({ status: e.currentTarget.value })} /></Opt>
          <Opt l="Client"><input value={p().client} onChange={e => put("client", e.currentTarget.value)} /></Opt>
          <Opt l="Project manager"><input value={p().manager} onChange={e => put("manager", e.currentTarget.value)} /></Opt>
          <Opt l="Location"><input value={p().location} onChange={e => put("location", e.currentTarget.value)} /></Opt>
          <Opt l="Activity IDs" hint="Prefix, first number and step, e.g. A1000, A1010…"><span class="inline"><input value={p().id_prefix} style={{ width: "60px" }} onChange={e => put("id_prefix", e.currentTarget.value)} /> from <input type="number" value={p().id_start} style={{ width: "80px" }} onChange={e => put("id_start", +e.currentTarget.value)} /> step <input type="number" value={p().id_step} style={{ width: "60px" }} onChange={e => put("id_step", +e.currentTarget.value)} /></span></Opt>
        </Show>
        <Show when={step() === 1}>
          <h3>Calendar</h3><p class="muted">When work happens. Choose the working days and hours here; holidays and shutdowns are exceptions.</p>
          <Opt l="Project calendar" hint="Tasks follow it unless they have their own."><select value={p().calendar} onChange={e => proj({ calendar: e.currentTarget.value })}><For each={p().calendars}>{c => <option>{c.name}</option>}</For></select></Opt>
          <Opt l="Working days" hint={`${workDays().length} days a week: ${workDays().join(", ")}.`}><span class="days"><For each={DAYS}>{(_, k) => <button classList={{ on: !!cal()?.week[k()]?.length }} onClick={() => toggleDay(k())}>{dayName(k())}</button>}</For></span></Opt>
          <Opt l="Working hours" hint={`${hm(span().from)} to ${hm(span().to)}${span().lunch ? `, ${span().lunch} min break` : ""}: ${p().day_min / 60} hours a day.`}>
            <span class="inline"><input type="time" value={hm(span().from)} onChange={e => setHours(mins(e.currentTarget.value), span().to, span().lunch)} /> to <input type="time" value={hm(span().to)} onChange={e => setHours(span().from, mins(e.currentTarget.value), span().lunch)} />
              <select value={String(span().lunch)} onChange={e => setHours(span().from, span().to, +e.currentTarget.value)}><option value="0">No break</option><option value="30">30 min break</option><option value="60">1 hour break</option></select></span></Opt>
          <Opt l="Holidays and exceptions" hint={`${cal()?.exceptions.length ?? 0} on this calendar.`}><button class="btn" onClick={() => D.calendars()}>Change Working Time…</button></Opt>
          <h3>Reporting periods</h3><p class="muted">Weekly and monthly cut-offs for progress reports and S-curves.</p>
          <Opt l="Week ends on"><select value={p().periods.week_end} onChange={e => put("periods", { ...p().periods, week_end: +e.currentTarget.value })}><For each={["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]}>{(d, k) => <option value={k()}>{d}</option>}</For></select></Opt>
          <Opt l="Month closes on"><select value={p().periods.month_end} onChange={e => put("periods", { ...p().periods, month_end: +e.currentTarget.value })}><option value="0">Last day of the month</option><For each={Array.from({ length: 28 }, (_, k) => k + 1)}>{d => <option value={d}>Day {d}</option>}</For></select></Opt>
          <Opt l="Weight progress by" hint="How tasks add up to the project's % complete."><select value={p().periods.weight} onChange={e => put("periods", { ...p().periods, weight: e.currentTarget.value })}><option value="duration">Duration</option><option value="cost">Cost</option><option value="work">Hours</option><option value="physical">Physical %</option></select></Opt>
        </Show>
        <Show when={step() === 2}>
          <h3>Scheduling</h3><p class="muted">How dates are worked out. More in Schedule › Schedule Options.</p>
          <Opt l="New tasks are" hint="Auto scheduled tasks move with their links; manual ones stay where you put them."><select value={p().manual_default ? "1" : "0"} onChange={e => proj({ manual_default: e.currentTarget.value === "1" })}><option value="0">Auto Scheduled</option><option value="1">Manually Scheduled</option></select></Opt>
          <Opt l="Task type for new tasks"><select value={p().opts.task_type_default} onChange={e => sopt({ task_type_default: e.currentTarget.value })}><option value="FixedDuration">Fixed Duration</option><option value="FixedUnits">Fixed Units</option><option value="FixedWork">Fixed Work</option></select></Opt>
          <Opt l="Unfinished work" hint="When the status date passes work not done: it stays on its planned dates (marked late; dates change when you enter progress) or moves after the status date (a forecast). This is Keep Dates: switch any time in Progress › Keep Dates or the status bar, which show what moves first."><select value={D.keepMode()} onChange={e => e.currentTarget.value !== "mixed" && act({ KeepDates: { keep: e.currentTarget.value === "keep" } })}><option value="keep">Stays on its planned dates</option><option value="move">Moves after the status date</option><Show when={D.keepMode() === "mixed"}><option value="mixed">Mixed (see Schedule Options)</option></Show></select></Opt>
          <Opt l="Critical tasks" hint="Total float at or under the limit, or the longest path."><span class="inline"><select value={p().opts.longest_path ? "lp" : "tf"} onChange={e => sopt({ longest_path: e.currentTarget.value === "lp" })}><option value="tf">Total float ≤</option><option value="lp">Longest path</option></select>
            <Show when={!p().opts.longest_path}><input type="number" min="0" style={{ width: "70px" }} value={p().opts.critical_float / p().day_min} onChange={e => sopt({ critical_float: Math.round(+e.currentTarget.value * p().day_min) })} /> days</Show></span></Opt>
          <Opt l="Critical paths" hint="One path to the project finish, or one for each chain that ends in the plan (a task with no successor then has no float)."><select value={p().opts.multi_critical ? "m" : "1"} onChange={e => sopt({ multi_critical: e.currentTarget.value === "m" })}><option value="1">One, to the project finish</option><option value="m">Multiple (each open end)</option></select></Opt>
          <Opt l="Out-of-sequence progress" hint="A task started before its predecessors finished: with retained logic its remaining work still waits for them (later, safer dates); with progress override it goes on as if the links were met (earlier dates)."><select value={p().opts.retained ? "r" : "p"} onChange={e => sopt({ retained: e.currentTarget.value === "r" })}><option value="r">Retained logic</option><option value="p">Progress override</option></select></Opt>
          <Opt l="% Complete decimals" hint="Every percentage in this plan."><select value={String(p().pct_decimals ?? 0)} onChange={e => put("pct_decimals", +e.currentTarget.value)}><option value="0">0 (45%)</option><option value="1">1 (45.0%)</option><option value="2">2 (45.00%)</option></select></Opt>
        </Show>
        <Show when={step() === 3}>
          <h3>Currency</h3><p class="muted">Costs, reports and exports use this currency. Any ISO 4217 code works.</p>
          <Opt l="Currency"><span class="inline"><CurrencyPick value={p().currency} set={c => put("currency", c)} /></span></Opt>
        </Show>
        <Show when={step() === 4}>
          <h3>Work breakdown</h3><p class="muted">Type the work breakdown, one item per line. Indent with two spaces for each level.</p>
          <textarea class="wbs" value={wbs()} onInput={e => setWbs(e.currentTarget.value)} />
          <div class="inline"><button class="btn pri" onClick={addWbs}>Add to plan</button><span class="muted">Or skip this step: add tasks in the Gantt chart later.</span></div>
        </Show>
        <Show when={step() === 5}>
          <h3>Resources</h3><p class="muted">People, equipment or materials, one per line. Rates and types are set in the Resource Sheet.</p>
          <textarea class="wbs" value={res()} placeholder={"Project Manager\nSite Engineer\nCrane"} onInput={e => setRes(e.currentTarget.value)} />
          <div class="inline"><button class="btn pri" onClick={addRes}>Add resources</button><span class="muted">{p().resources.length} in the plan now.</span></div>
        </Show>
        <Show when={step() === 6}>
          <h3>Logos</h3><p class="muted">Your company name and logo appear on reports and printouts.</p>
          <Opt l="Company"><input value={p().company} onChange={e => put("company", e.currentTarget.value)} /></Opt>
          <Opt l="Company logo"><span class="inline"><Show when={p().logo}><img src={p().logo} class="logoprev" /></Show><button class="btn" onClick={async () => { const l = await call<string | null>("pick_logo"); if (l) put("logo", l); }}>Choose logo…</button>
            <Show when={!p().logo && opts().logo}><button class="btn" onClick={() => put("logo", opts().logo)}>Use my default logo</button></Show></span></Opt>
          <p class="muted">The logos of the other parties (the client above you, vendors and sub-vendors below you) and any other pictures for dashboards and sheets. They are kept in the plan file.</p>
          <Library />
        </Show>
        <Show when={step() === last}>
          <h3>Finish</h3><p class="muted">The project is set up. Check the summary, then finish; Setup in the sidebar brings this page back.</p>
          <div class="ssum">
            <For each={[["Project", `${p().name}${p().code ? ` (${p().code})` : ""}`], ["Client", p().client || "—"], ["Start", p().start], ["Status date", p().status || "Not set"],
              ["Calendar", `${p().calendar}: ${workDays().join(", ")}, ${hm(span().from)}–${hm(span().to)}`], ["Currency", p().currency.code], ["New tasks", p().manual_default ? "Manually Scheduled" : "Auto Scheduled"],
              ["Tasks", String(grid().total)], ["Resources", String(p().resources.length)]] as [string, string][]}>{([k, v]) => <div><span>{k}</span><b>{v}</b></div>}</For>
          </div>
          <p>Next: add tasks in the Gantt chart, link them, assign resources and set a baseline.</p>
        </Show>
      </div>
      <footer>
        <button class="btn" disabled={step() === 0} onClick={() => setStep(step() - 1)}>Back</button><span class="grow" />
        <Show when={step() < last} fallback={<button class="btn pri" onClick={() => finish()}>Finish setup</button>}>
          <button class="btn" title="Close Setup without finishing it (Setup in the sidebar brings it back)" onClick={() => finish(false)}>Skip for now</button>
          <button class="btn pri" onClick={() => setStep(step() + 1)}>Next</button>
        </Show>
      </footer>
    </aside>
  );
};
