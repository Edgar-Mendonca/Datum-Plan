// Progress history views: Manpower (people planned against work done, by trade), the Look-ahead
// with its constraint log, and the Rules of Credit dialog. The engine works out every value
// (crates/core/src/progress.rs); these pages only show them.
import { tx } from "./i18n";
import { For, Index, Show, createSignal, createResource, createMemo, createEffect } from "solid-js";
import { Manpower as MP, ManHours as MH, MhRow, Lookahead as LA, LogItem, CreditRule, fmtDay } from "./api";
import { call, P, act, tick, selRows, curRow, openDialog, toast, setView, grid } from "./store";
import { selectUid } from "./cmds";
import { Page } from "./views";
import { ChartBox, bar, line, COL } from "./charts";
import { label, bucketAt, statusMark } from "./reports";
import { Seg, Dialog } from "./ui";
import { series as palette } from "./palette";

// ---------- Manpower ----------
// The choices live outside the pages so that their printed copies show the same.
const [unit, setUnit] = createSignal("week"), [trade, setTrade] = createSignal("All trades");
const [mode, setMode] = createSignal("trade");
const store = (k: string, v?: string) => { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch { /* private window */ } return null; };
export const Manpower = () => (
  <Show when={mode() === "package"} fallback={<ByTrade />}><ByPackage /></Show>
);
const modeSeg = () => <Seg options={[["trade", "By trade"], ["package", "By package and discipline"]]} value={mode()} set={setMode} />;
const ByTrade = () => {
  const [m] = createResource(() => [tick(), unit()], () => call<MP>("manpower", { unit: unit() }));
  const t = () => m()?.trades.find(x => x.name === trade()) ?? m()?.trades[0];
  const r1 = (v: number | null) => (v === null ? null : Math.round(v * 10) / 10);
  return (
    <Page title="Manpower" help="manpower" tools={<>
      {modeSeg()}
      <select onChange={e => setTrade(e.currentTarget.value)}><For each={m()?.trades ?? []}>{x => <option value={x.name} selected={x.name === trade()}>{tx(x.name)}</option>}</For></select>
      <Seg options={[["week", "Weeks"], ["month", "Months"]]} value={unit()} set={setUnit} />
    </>}>
      <Show when={t() && (m()?.trades.length ?? 0) > 1} fallback={<p class="empty">Assign work resources to tasks to see the people each trade needs. A resource's Group is its trade.</p>}>
        <div class="panel">
          <ChartBox title={`${t()!.name}: people per ${unit()}`} type="bar" fmt="num" y="People" size="tall" days={m()!.buckets} labels={m()!.buckets.map(b => label(b, unit()))}
            {...statusMark(m()!.buckets, m()!.status_day)}
            datasets={[bar("Planned", t()!.planned.map(r1), COL.sky), bar("Done (earned from progress)", t()!.actual.map(r1), COL.green), { ...line("Forecast", t()!.forecast.map(r1), COL.orange, [5, 4]), tension: 0, cubicInterpolationMode: "default" as const }, ...(t()!.booked?.length ? [{ ...line("Booked (timesheet)", t()!.booked!.map(r1), COL.blue), tension: 0, cubicInterpolationMode: "default" as const }] : [])]} />
          <p class="muted">Planned spreads each task's hours over its baseline dates (current dates without a baseline). Done is the work earned from progress (% complete × planned hours) in each period, as stored at each period close. Booked, when the plan has timesheet hours, is the hours people booked. People = hours ÷ one person's working hours in the period.</p>
        </div>
      </Show>
    </Page>
  );
};

// Man-hours by package (the master and its subplans) and discipline (a resource's Group): planned
// from the baseline against earned from progress, per week or month. The engine works out every
// figure (progress::manhours); this page only shows them.
const [pkg, setPkg] = createSignal(""), [disc, setDisc] = createSignal(""), [people, setPeople] = createSignal("hours");
const [weekH, setWeekH] = createSignal(store("mh-week") ?? "48");
const ByPackage = () => {
  const wh = () => Math.max(0, +weekH() || 0);
  const [m] = createResource(() => [tick(), unit(), wh()] as const, ([, u, w]) => call<MH>("manhours", { unit: u, weekHours: w }));
  // Packages by key (their plan's id: two plans may share a name); the label is what is shown.
  const row = (k: string, d: string) => m()?.rows.find(r => r.key === k && r.discipline === d);
  const pkgName = (k: string) => { const i = m()?.keys.indexOf(k) ?? -1; return i >= 0 ? m()!.packages[i] : ""; };
  const sel = () => row(pkg(), disc()) ?? row("", "");
  const h = (v: number | null | undefined) => (v === null || v === undefined ? "" : Math.round(v).toLocaleString());
  const per = (v: (number | null)[]) => (people() === "people" ? v.map((x, j) => (x === null ? null : Math.round((x / Math.max(1e-9, m()!.person[j])) * 10) / 10)) : v.map(x => (x === null ? null : Math.round(x))));
  const labs = () => m()!.buckets.map(b => label(b, unit()));
  const pc = (r?: MhRow) => (r && r.planned_total > 0 ? `${((r.earned_total / r.planned_total) * 100).toFixed(1)}%` : "");
  const book = async () => { const path = await call<string | null>("export_manhours", { weekHours: wh() }); if (path) toast(`Saved ${path}: Summary, Monthly, Weekly, By package and Detail sheets, with a histogram to edit in your spreadsheet program.`, true); };
  const setW = (v: string) => { setWeekH(v); store("mh-week", v); };
  const what = () => `${pkgName(pkg()) || "All packages"} · ${disc() || "All disciplines"}`;
  const unitName = () => (unit() === "month" ? "month" : "week");
  return (
    <Page title="Manpower" help="manpower" tools={<>
      {modeSeg()}
      <select title="Package" onChange={e => setPkg(e.currentTarget.value)}><option value="">All packages</option><For each={m()?.keys ?? []}>{x => <option value={x} selected={x === pkg()}>{pkgName(x)}</option>}</For></select>
      <select title="Discipline" onChange={e => setDisc(e.currentTarget.value)}><option value="">All disciplines</option><For each={m()?.disciplines ?? []}>{x => <option value={x} selected={x === disc()}>{x}</option>}</For></select>
      <Seg options={[["week", "Weeks"], ["month", "Months"]]} value={unit()} set={setUnit} />
      <Seg options={[["hours", "Hours"], ["people", "People"]]} value={people()} set={setPeople} />
      <label class="muted mhweek" title="One person's working hours a week, for People = hours ÷ a person's hours in the period">A person works <input type="number" min="1" max="168" value={weekH()} onChange={e => setW(e.currentTarget.value)} /> h a week</label>
      <button class="btn" onClick={book} title="Save as a workbook: Summary, Monthly, Weekly, By package and Detail sheets, with a histogram">Workbook</button>
    </>}>
      <Show when={m() && m()!.rows.length > 1} fallback={<p class="empty">Assign work resources to tasks and set a baseline to see man-hours. A resource's Group is its discipline; in a master, each subplan is a package.</p>}>
        <div class="panel">
          <ChartBox title={`${what()}: planned against earned ${people() === "people" ? "people" : "man-hours"} per ${unitName()}`} type="bar" fmt={people() === "people" ? "num" : "hours"} y={people() === "people" ? "People" : "Hours"} size="tall"
            days={m()!.buckets} labels={labs()} {...statusMark(m()!.buckets, m()!.status_day)} y2={people() === "people" ? undefined : "Cumulative hours"} ends={false}
            datasets={[bar("Planned", per(sel()!.planned), COL.sky), bar("Earned", per(sel()!.earned), COL.green),
              ...(people() === "people" ? [] : [{ ...line("Planned cum.", sel()!.planned_cum.map(Math.round), COL.blue), yAxisID: "y2" }, { ...line("Earned cum.", sel()!.earned_cum.map(x => (x === null ? null : Math.round(x))), COL.green), yAxisID: "y2" }])]} />
          <p class="muted">Planned spreads each task's baseline work over its baseline dates. Earned is planned hours × the progress made in each period, to the status date; it is not hours booked. People = hours ÷ one person's hours in the period ({weekH()} h a week).</p>
        </div>
        <div class="panel">
          <ChartBox title={`${pkgName(pkg()) || "All packages"}: planned ${people() === "people" ? "people" : "man-hours"} by discipline (histogram)`} type="bar" stacked fmt={people() === "people" ? "num" : "hours"} y={people() === "people" ? "People" : "Hours"} size="tall"
            days={m()!.buckets} labels={labs()} {...statusMark(m()!.buckets, m()!.status_day)}
            datasets={m()!.disciplines.map((d, i) => bar(d, per(row(pkg(), d)?.planned ?? m()!.buckets.map(() => 0)), palette()[i % 7], "h"))} />
        </div>
        <div class="panel"><h2>Man-hours by discipline and package</h2>
          <div class="dscroll"><table class="tbl mhsum"><thead>
            <tr><th rowspan="2">Discipline</th><For each={[...m()!.keys, ""]}>{k => <th colspan="3" class="c">{pkgName(k) || "Total"}</th>}</For></tr>
            <tr><For each={[...m()!.keys, ""]}>{() => <><th class="r">Planned</th><th class="r">Earned</th><th class="r">%</th></>}</For></tr></thead>
            <tbody><For each={[...m()!.disciplines, ""]}>{d => <tr classList={{ sumr: !d, hl: !!d && d === disc() }} onClick={() => setDisc(d)}><td>{d || "Total"}</td>
              <For each={[...m()!.keys, ""]}>{k => { const r = row(k, d); return <><td class="r">{h(r?.planned_total)}</td><td class="r">{h(r?.earned_total)}</td><td class="r muted">{pc(r)}</td></>; }}</For></tr>}</For></tbody></table></div>
        </div>
        <div class="panel"><h2>{what()} per {unitName()}</h2>
          <div class="dscroll"><table class="tbl"><thead><tr><th>{unit() === "month" ? "Month" : "Week of"}</th><th class="r">Planned h</th><th class="r">Earned h</th><th class="r">Planned cum.</th><th class="r">Earned cum.</th><th class="r">Planned people</th><th class="r">Earned people</th></tr></thead>
            <tbody><For each={m()!.buckets}>{(b, j) => { const r = () => sel()!, pp = () => m()!.person[j()], e = () => r().earned[j()]; return <tr classList={{ hl: bucketAt(m()!.buckets, m()!.status_day) === j() }}><td>{label(b, unit())}</td>
              <td class="r">{h(r().planned[j()])}</td><td class="r">{h(e())}</td><td class="r">{h(r().planned_cum[j()])}</td><td class="r">{h(r().earned_cum[j()])}</td>
              <td class="r">{(r().planned[j()] / pp()).toFixed(1)}</td><td class="r">{e() === null ? "" : (e()! / pp()).toFixed(1)}</td></tr>; }}</For></tbody></table></div>
        </div>
      </Show>
    </Page>
  );
};

// ---------- Look-ahead and constraint log ----------
const KINDS = ["Material", "Drawing or information", "Permit", "Access", "Labour", "Equipment", "Previous work", "Other"];

const [weeks, setWeeks] = createSignal("3");
export const Lookahead = () => {
  const [pick, setPick] = createSignal(0);
  const [la] = createResource(() => [tick(), weeks()], () => call<LA>("lookahead", { weeks: +weeks() }));
  const name = (uid: number) => grid().rows.find(r => r.uid === uid)?.name ?? la()?.rows.find(r => r.uid === uid)?.name ?? `Task ${uid}`;
  const days = () => (la() ? la()!.to - la()!.from : 21);
  const X = (t: number) => Math.max(0, Math.min(1, (t / 1440 - la()!.from) / days())) * 360;
  const put = (x: LogItem) => act({ Log: { id: x.id, item: x } });
  const add = () => {
    const uid = pick() || la()?.rows[0]?.uid;
    if (!uid) { toast("No tasks in the look-ahead to add a constraint to."); return; }
    act({ Log: { id: 0, item: { id: 0, uid, kind: "Material", text: "", owner: "", need: null, status: "Open" } } });
  };
  const shown = createMemo(() => { const ids = new Set((la()?.rows ?? []).map(r => r.uid)); return [...P().log].sort((a, b) => +ids.has(b.uid) - +ids.has(a.uid) || a.id - b.id); });
  return (
    <Page title="Look-ahead" help="lookahead" tools={<>
      <span class="muted">From the status date</span><Seg options={[["2", "2 weeks"], ["3", "3 weeks"], ["4", "4 weeks"], ["6", "6 weeks"]]} value={weeks()} set={setWeeks} />
    </>}>
      <Show when={la()}>{l => <>
        <div class="panel">
          <h2>Work from {fmtDay(l().from, "long")} to {fmtDay(l().to - 1, "long")}</h2>
          <Show when={l().rows.length} fallback={<p class="empty">No unfinished work in these weeks.</p>}>
            <table class="tbl look"><thead><tr><th>ID</th><th>Task</th><th>Start</th><th>Finish</th><th class="r">%</th><th>Resources</th><th>Ready?</th><th class="lbar"><svg width="360" height="14"><Index each={Array.from({ length: Math.ceil(days() / 7) })}>{(_, k) => <><line x1={k * 7 / days() * 360} x2={k * 7 / days() * 360} y1="0" y2="14" stroke="#C9D3E0" /><text x={k * 7 / days() * 360 + 3} y="11" class="ax">{fmtDay(l().from + k * 7)}</text></>}</Index></svg></th></tr></thead>
              <tbody><For each={l().rows}>{r => (
                <tr class="click" classList={{ on: pick() === r.uid }} onClick={() => setPick(r.uid)} onDblClick={() => { setView("gantt"); selectUid(r.uid); }}>
                  <td>{r.code}</td><td>{r.name}</td><td>{fmtDay(Math.floor(r.es / 1440))}</td><td>{fmtDay(Math.floor((r.ef - 1) / 1440))}</td><td class="r">{r.pct}%</td><td class="muted">{r.res}</td>
                  <td><span class="badge" classList={{ ok: !r.open, warn: r.open > 0 && !r.overdue, bad: r.overdue > 0 }}>{!r.open ? "Ready" : r.overdue ? `${r.overdue} overdue` : `${r.open} open`}</span></td>
                  <td class="lbar"><svg width="360" height="14"><rect x={X(r.es)} y="3" width={Math.max(3, X(r.ef) - X(r.es))} height="8" rx="2" fill={r.crit ? "#D64545" : "#6E9FE6"} /></svg></td>
                </tr>
              )}</For></tbody></table>
          </Show>
        </div>
        <div class="panel">
          <h2>Constraint log</h2>
          <p class="muted">What each task needs before it can start: materials, drawings, permits, access, people. A task is ready when all its constraints are cleared; overdue means the need-by date has passed.</p>
          <table class="tbl"><thead><tr><th>#</th><th>Task</th><th>Type</th><th>What is needed</th><th>Owner</th><th>Need by</th><th>Status</th><th /></tr></thead>
            <tbody><For each={shown()}>{x => (
              <tr>
                <td>C{x.id}</td>
                <td><select onChange={e => put({ ...x, uid: +e.currentTarget.value })}><Show when={!l().rows.some(r => r.uid === x.uid)}><option value={x.uid} selected>{name(x.uid)}</option></Show><For each={l().rows}>{r => <option value={r.uid} selected={r.uid === x.uid}>{r.name}</option>}</For></select></td>
                <td><select onChange={e => put({ ...x, kind: e.currentTarget.value })}><For each={KINDS}>{k => <option selected={k === x.kind}>{k}</option>}</For></select></td>
                <td><input value={x.text} placeholder="e.g. cable drums on site" onChange={e => put({ ...x, text: e.currentTarget.value })} /></td>
                <td><input value={x.owner} onChange={e => put({ ...x, owner: e.currentTarget.value })} /></td>
                <td><input type="date" value={x.need ?? ""} onChange={e => put({ ...x, need: e.currentTarget.value || null })} /></td>
                <td><select onChange={e => put({ ...x, status: e.currentTarget.value })}><option selected={x.status !== "Cleared"}>Open</option><option selected={x.status === "Cleared"}>Cleared</option></select></td>
                <td><button class="x" title="Delete" onClick={() => act({ Log: { id: x.id, item: null } })}>×</button></td>
              </tr>
            )}</For></tbody></table>
          <p><button class="btn pri" onClick={add}>+ Add constraint{pick() ? ` to ${name(pick())}` : ""}</button></p>
        </div>
      </>}</Show>
    </Page>
  );
};

// ---------- Rules of Credit ----------
export const rulesOfCredit = async () => {
  const lib = (await call<CreditRule[]>("credit_library")) ?? [];
  const uids = () => { const s = selRows().map(r => r.uid); return s.length ? s : curRow()?.uid > 0 ? [curRow()!.uid] : []; };
  openDialog(() => {
    const all = () => [...P().credit.map(r => ({ ...r, own: true })), ...lib.filter(r => !P().credit.some(x => x.name === r.name)).map(r => ({ ...r, own: false }))];
    const [cur, setCur] = createSignal(all()[0]?.name ?? "");
    const rule = () => all().find(r => r.name === cur());
    const [draft, setDraft] = createSignal<CreditRule | null>(null);
    createEffect(() => { const r = rule(); setDraft(r ? { name: r.name, steps: r.steps.map(s => [...s] as [string, number]) } : null); });
    const total = () => (draft()?.steps ?? []).reduce((a, s) => a + (+s[1] || 0), 0);
    const save = () => { const d = draft(); if (d) act({ Credit: { old: rule()?.own ? rule()!.name : null, rule: d } }).then(ok => ok && (setCur(d.name), toast("Rule saved in this plan.", true))); };
    const step = (k: number, i: 0 | 1, v: string) => setDraft({ ...draft()!, steps: draft()!.steps.map((s, j) => (j === k ? (i === 0 ? [v, s[1]] : [s[0], +v || 0]) : s)) as [string, number][] });
    return (
      <Dialog title="Rules of Credit" wide help="credit" okText={`Apply to ${uids().length} selected task${uids().length === 1 ? "" : "s"}`} ok={async () => {
        if (!uids().length) { toast("Select the tasks first."); return false; }
        const ok = await act({ ApplyCredit: { uids: uids(), rule: cur() } });
        if (ok) toast(`"${cur()}" applied: open a task's Steps tab to tick steps off.`, true);
        return ok;
      }}>
        <div class="credit">
          <div class="list"><For each={all()}>{r => <button classList={{ on: cur() === r.name }} onClick={() => setCur(r.name)}>{tx(r.name)}<span class="muted">{r.own ? "this plan" : "built in"}</span></button>}</For>
            <button class="btn" onClick={() => { setDraft({ name: "New rule", steps: [["First step", 50], ["Second step", 50]] }); setCur(""); }}>+ New rule</button></div>
          <Show when={draft()}>{d => <div>
            <label>Name <input value={d().name} onChange={e => setDraft({ ...d(), name: e.currentTarget.value })} /></label>
            <table class="tbl"><thead><tr><th>Step</th><th class="r">Weight %</th><th /></tr></thead>
              <tbody><Index each={d().steps}>{(s, k) => <tr><td><input value={s()[0]} onChange={e => step(k, 0, e.currentTarget.value)} /></td><td class="r"><input class="num" type="number" min="0" value={s()[1]} onChange={e => step(k, 1, e.currentTarget.value)} /></td>
                <td><button class="x" onClick={() => setDraft({ ...d(), steps: d().steps.filter((_, j) => j !== k) })}>×</button></td></tr>}</Index></tbody></table>
            <p><button class="btn" onClick={() => setDraft({ ...d(), steps: [...d().steps, ["New step", 0]] })}>+ Step</button> <span class="muted" classList={{ late: Math.abs(total() - 100) > 0.01 }}>Total {total()}%</span></p>
            <p><button class="btn" onClick={save}>Save in this plan</button><Show when={rule()?.own}> <button class="btn" onClick={() => act({ Credit: { old: rule()!.name, rule: null } })}>Delete</button></Show></p>
          </div>}</Show>
        </div>
        <p class="muted">A rule of credit splits a kind of work into steps, each worth a share of the progress. Applying it gives the selected tasks those steps and measures them by physical % complete; tick steps off in the task's Steps tab. Installed quantities (the Quantity and Installed Quantity columns) measure progress the same way.</p>
      </Dialog>
    );
  });
};
