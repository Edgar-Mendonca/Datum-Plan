// The weekly Timesheet (timesheet.rs): a person's week (or everyone's), one row per task, a column per
// day, typed like a spreadsheet (arrows, Enter, Tab, Delete, Ctrl+D, paste a block). Each edit, paste or
// fill is one Undo step; the engine checks every hour and works out the planned hours, totals and who
// is over their working hours. Apply to Progress turns the hours into actual starts, actual work and
// % complete after a preview; Export and Import send the week out as a sheet and read it back.
import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import { act, call, out, tick, toast, kept, openDialog, P, setSel, setView } from "./store";
import { Page } from "./views";
import { Kpi } from "./reports";
import { Dialog, Row, Text, Check, Seg, askYes } from "./ui";
import { dateDay, fmtDate, iso } from "./api";
import { parseTsv, toTsv } from "./cells";
import { t, tx } from "./i18n";
import { ProtectLines } from "./revision";

type TRow = { uid: number; id: string; name: string; h: number[]; plan: number[]; total: number; planned: number; work: number; booked: number; remaining: number; assigned: boolean; state: string; lock?: string; until: string | null; protected: boolean; start: string; finish: string };
type TPerson = { uid: number; name: string; trade: string; cap: number[]; day: number[]; over: boolean[]; total: number; planned: number; rows: TRow[] };
type TWeek = { from: string; days: string[]; status: string | null; people: TPerson[]; day: number[]; total: number; planned: number; more: number; show: string; booked: boolean };
type Line = { p: TPerson; r: TRow };
type Cell = [number, number, string, number];

const dayOf = (s: string) => { const [y, m, d] = s.split("-").map(Number); return dateDay(new Date(y, m - 1, d)); };
const plus = (s: string, n: number) => iso(dayOf(s) + n);
const fd = (s: string | null | undefined) => (s ? fmtDate(dayOf(s)) : "–");
const today = () => iso(dateDay(new Date()));
const h2 = (v: number) => (v ? String(Math.round(v * 100) / 100) : "");
/** Hours as typed: 7.5, 7,5 or 7:30; empty is 0; anything else is null. */
const parseH = (v: string): number | null => {
  const s = v.trim().replace(",", ".").replace(/h$/i, "");
  if (!s) return 0;
  const m = s.match(/^(\d{1,2}):(\d{2})$/);
  const n = m ? +m[1] + +m[2] / 60 : Number(s);
  return Number.isFinite(n) && n >= 0 && n <= 24 ? Math.round(n * 100) / 100 : null;
};

export const [tsPerson, setTsPerson] = kept("ts-person", 0);
const [show, setShow] = kept("ts-show", "assigned");
const [week, setWeek] = createSignal("");
const wk = () => week() || P().status || today();

/** The cells sent to the engine: rows the person is not on ask first (they are added at 0 units). */
const book = async (cells: Cell[], rows: TRow[]) => {
  if (!cells.length) return false;
  const off = new Set(rows.filter(r => !r.assigned).map(r => r.uid));
  const add = cells.some(c => c[3] > 0 && off.has(c[1]));
  if (add && !(await askYes("Book on a task they are not on", "The person is added to the task at 0 units: their hours count, the task's planned work and dates stay. Ctrl+Z takes it back.", "Book hours"))) return false;
  return act({ Hours: { cells, add } });
};

export const TimesheetView = () => {
  const [data] = createResource(() => [tick(), out()?.tab, wk(), tsPerson(), show()] as const, ([, , w, p, s]) => call<TWeek>("timesheet", { week: w, person: p || null, show: s }));
  const people = () => (P().resources ?? []).filter(r => r.kind === "Work" && !r.role);
  const lines = createMemo<Line[]>(() => (data()?.people ?? []).flatMap(p => p.rows.map(r => ({ p, r }))));
  // The active cell and the other corner of the selection (line, day 0–6).
  const [cur, setCur] = createSignal<[number, number]>([0, 0]), [anc, setAnc] = createSignal<[number, number]>([0, 0]);
  const [edit, setEdit] = createSignal<string | null>(null);
  const box = () => { const [a, b] = cur(), [c, d] = anc(); return [Math.min(a, c), Math.min(b, d), Math.max(a, c), Math.max(b, d)]; };
  const inBox = (i: number, j: number) => { const [r0, c0, r1, c1] = box(); return i >= r0 && i <= r1 && j >= c0 && j <= c1; };
  const days = () => data()?.days ?? [];
  const can = (l: Line, j: number) => !l.r.lock && (!l.r.until || days()[j] <= l.r.until);
  const cell = (l: Line, j: number, h: number): Cell => [l.p.uid, l.r.uid, days()[j], h];
  let wrap!: HTMLDivElement;
  const go = (i: number, j: number, extend = false) => {
    const n = lines().length;
    if (!n) return;
    const x: [number, number] = [Math.max(0, Math.min(n - 1, i)), Math.max(0, Math.min(6, j))];
    setCur(x); if (!extend) setAnc(x);
    queueMicrotask(() => wrap?.querySelector(".tsc.at")?.scrollIntoView({ block: "nearest", inline: "nearest" }));
  };
  /** Sets cells (line, day, text); cells that take no hours are left; a bad number stops it. */
  const put = async (list: [number, number, string][]) => {
    const ls = lines(), cells: Cell[] = [];
    for (const [i, j, v] of list) {
      const l = ls[i]; if (!l || j < 0 || j > 6 || !can(l, j)) continue;
      const h = parseH(v);
      if (h === null) { toast(t("“{0}” is not a number of hours (0 to 24, e.g. 7.5 or 7:30).", v)); return false; }
      if (h !== l.r.h[j]) cells.push(cell(l, j, h));
    }
    return book(cells, ls.map(l => l.r));
  };
  const commit = async (dx: number, dy: number) => {
    const v = edit(); setEdit(null);
    const [i, j] = cur();
    if (v !== null) await put([[i, j, v]]);
    go(i + dy, j + dx);
    wrap?.focus();
  };
  const range = (): [number, number][] => { const [r0, c0, r1, c1] = box(), v: [number, number][] = []; for (let i = r0; i <= r1; i++) for (let j = c0; j <= c1; j++) v.push([i, j]); return v; };
  const keys = (e: KeyboardEvent) => {
    if (edit() !== null) return;
    const [i, j] = cur(), ctrl = e.ctrlKey || e.metaKey;
    const mv: Record<string, [number, number]> = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
    if (mv[e.key]) { e.preventDefault(); go(i + mv[e.key][0], j + mv[e.key][1], e.shiftKey); }
    else if (e.key === "Tab") { e.preventDefault(); go(i, j + (e.shiftKey ? -1 : 1)); }
    else if (e.key === "Enter" || e.key === "F2") { e.preventDefault(); const l = lines()[i]; if (l && can(l, j)) setEdit(h2(l.r.h[j])); }
    else if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); put(range().map(([a, b]) => [a, b, ""])); }
    else if (ctrl && e.key.toLowerCase() === "d") {
      e.preventDefault();
      const [r0, c0, r1, c1] = box(), ls = lines(), v: [number, number, string][] = [];
      for (let b = c0; b <= c1; b++) for (let a = r0 + 1; a <= r1; a++) v.push([a, b, h2(ls[r0].r.h[b])]);
      put(v);
    }
    else if (!ctrl && e.key.length === 1 && /[\d.,:]/.test(e.key)) { const l = lines()[i]; if (l && can(l, j)) { e.preventDefault(); setEdit(e.key); } }
  };
  const copy = (e: ClipboardEvent) => {
    if (edit() !== null) return;
    const [r0, c0, r1, c1] = box(), ls = lines(), m: string[][] = [];
    for (let a = r0; a <= r1; a++) { const row: string[] = []; for (let b = c0; b <= c1; b++) row.push(h2(ls[a]?.r.h[b] ?? 0)); m.push(row); }
    e.clipboardData?.setData("text/plain", toTsv(m)); e.preventDefault();
  };
  const paste = (e: ClipboardEvent) => {
    if (edit() !== null) return;
    const m = parseTsv(e.clipboardData?.getData("text/plain") ?? "");
    e.preventDefault();
    const [r0, c0] = box(), v: [number, number, string][] = [];
    m.forEach((row, a) => row.forEach((x, b) => v.push([r0 + a, c0 + b, x])));
    put(v);
  };
  const fill = (what: string) => { const d = data(); if (!d) return; act({ HoursFill: { what, res: tsPerson() ? [tsPerson()] : [], tasks: [], week: d.from } }); };
  const overDays = () => (data()?.people ?? []).reduce((n, p) => n + p.over.filter(Boolean).length, 0);
  const head = (d: string) => { const x = new Date(d + "T00:00"); return <>{x.toLocaleDateString(undefined, { weekday: "short" })}<br />{fmtDate(dayOf(d))}</>; };
  return (
    <Page title="Timesheet" help="timesheet" tools={<>
      <select class="tsperson" value={tsPerson()} onChange={e => setTsPerson(+e.currentTarget.value)} title={tx("Whose week: one person, or everyone grouped by person")}>
        <option value={0} selected={!tsPerson()}>{tx("All people")}</option>
        <For each={people()}>{r => <option value={r.uid} selected={r.uid === tsPerson()}>{r.name}</option>}</For>
      </select>
      <Seg value={show()} set={setShow} options={[["assigned", "Assigned"], ["progress", "In progress"], ["all", "All tasks"]]} />
      <span class="inline tsweek"><button class="btn sm" title={tx("Last week")} onClick={() => setWeek(plus(data()?.from ?? wk(), -7))}>‹</button>
        <input type="date" value={data()?.from ?? wk()} onChange={e => e.currentTarget.value && setWeek(e.currentTarget.value)} title={tx("Any day of the week")} />
        <button class="btn sm" title={tx("Next week")} onClick={() => setWeek(plus(data()?.from ?? wk(), 7))}>›</button>
        <button class="btn sm" onClick={() => setWeek(today())}>Today</button></span>
      <button class="btn" title={tx("Copy last week's hours into the empty days of this week")} onClick={() => fill("last")}>Copy Last Week</button>
      <button class="btn" title={tx("Fill the empty days with the planned hours of each task")} onClick={() => fill("planned")}>Fill Planned</button>
      <button class="btn" onClick={() => applyHours(data()?.from)}>Apply to Progress…</button>
      <button class="btn" onClick={() => exportHours(data()?.from)}>Export…</button>
      <button class="btn" onClick={() => importHours()}>Import…</button>
    </>}>
      <Show when={data()}>{d => <>
        <div class="kpis">
          <Kpi v={`${h2(d().total) || 0} h`} l={t("booked, week from {0}", fd(d().from))} />
          <Kpi v={`${h2(d().planned) || 0} h`} l="planned this week" />
          <Kpi v={`${overDays()}`} l="days over working hours" bad={overDays() > 0} good={overDays() === 0 && d().total > 0} />
        </div>
        <Show when={lines().length} fallback={<p class="empty">{show() === "all" && !tsPerson() ? tx("Choose a person to see every task.") : tx("No tasks this week for these people: choose another week, All tasks, or assign people to tasks in the Resource Sheet.")}</p>}>
          <div class="wlwrap tswrap" ref={wrap} tabindex="0" onKeyDown={keys} onCopy={copy} onPaste={paste}>
            <table class="wl ts">
              <thead><tr><th class="wln">Person · task</th><For each={days()}>{(x, j) => <th classList={{ today: x === today(), stat: x === d().status, off: !!tsPerson() && (d().people[0]?.cap[j()] ?? 1) === 0 }}>{head(x)}</th>}</For><th>Total</th><th title={tx("Planned hours this week, from the assignment")}>Planned</th><th title={tx("The assignment's planned hours less all hours booked to the end of the week")}>Left</th></tr></thead>
              <tbody><For each={d().people}>{p => {
                const first = () => lines().findIndex(l => l.p.uid === p.uid);
                return <>
                  <tr class="wltrade"><td class="wln"><b>{p.name}</b>{p.trade ? <span class="muted"> · {p.trade}</span> : ""}</td><For each={p.day}>{() => <td />}</For><td /><td /><td /></tr>
                  <For each={p.rows}>{(r, k) => { const i = () => first() + k(); return <tr class="tsrow" classList={{ lock: !!r.lock, done: r.state === "done", notme: !r.assigned }}>
                    <td class="wln" title={`${r.id} ${r.name} · ${fd(r.start)} – ${fd(r.finish)}${r.lock ? " · " + tx(r.lock) : ""}${r.until ? " · " + t("finished {0}", fd(r.until)) : ""}${r.assigned ? "" : " · " + tx("not assigned")}`} onDblClick={() => { setSel([r.uid]); setView("gantt"); }}>
                      <span class="muted tsid">{r.id}</span> {r.name}{r.protected ? <span class="lockmark" title={tx("Protected date")}>🔒</span> : ""}</td>
                    <For each={r.h}>{(h, j) => <td class="tsc" classList={{ at: cur()[0] === i() && cur()[1] === j(), in: inBox(i(), j()), ro: !can({ p, r }, j()), off: p.cap[j()] === 0, over: p.over[j()] && h > 0 }}
                      title={r.plan[j()] ? t("Planned {0} h", h2(r.plan[j()])) : undefined}
                      onMouseDown={e => { if (edit() !== null) commit(0, 0); go(i(), j(), e.shiftKey); wrap.focus(); }} onDblClick={() => can({ p, r }, j()) && setEdit(h2(h))}>
                      <Show when={edit() !== null && cur()[0] === i() && cur()[1] === j()} fallback={<>{h2(h)}<Show when={!h && r.plan[j()]}><i class="tsplan">{h2(r.plan[j()])}</i></Show></>}>
                        <input class="wlin" ref={el => queueMicrotask(() => { el.focus(); const n = el.value.length; el.setSelectionRange(n, n); })} value={edit() ?? ""} onInput={e => setEdit(e.currentTarget.value)}
                          onKeyDown={e => { if (e.key === "Enter") { e.preventDefault(); commit(0, e.shiftKey ? -1 : 1); } else if (e.key === "Tab") { e.preventDefault(); commit(e.shiftKey ? -1 : 1, 0); } else if (e.key === "Escape") { setEdit(null); wrap.focus(); } }} onBlur={() => edit() !== null && commit(0, 0)} />
                      </Show></td>}</For>
                    <td class="tst">{h2(r.total)}</td><td class="muted">{h2(r.planned)}</td><td class="muted" title={t("{0} h planned, {1} h booked to date", h2(r.work), h2(r.booked))}>{h2(r.remaining)}</td>
                  </tr>; }}</For>
                  <tr class="tssum"><td class="wln">{t("Total · {0}", p.name)}</td><For each={p.day}>{(x, j) => <td classList={{ over: p.over[j()] }} title={t("{0} h of {1} h working time", h2(x) || 0, h2(p.cap[j()]) || 0)}>{h2(x)}</td>}</For><td class="tst">{h2(p.total)}</td><td class="muted">{h2(p.planned)}</td><td /></tr>
                </>; }}</For></tbody>
            </table>
          </div>
          <Show when={d().more}><p class="muted">{t("{0} more rows are not shown: choose one person.", d().more)}</p></Show>
          <p class="muted wlkey">Type hours like a spreadsheet: arrows, Enter, Tab, Delete clears, Ctrl+D fills down, paste a block from a spreadsheet. <span class="wc over">‎</span> over the person's working hours (allowed: overtime) · shaded days are not working days · grey figures are planned hours.</p>
        </Show>
      </>}</Show>
    </Page>
  );
};

type Change = { uid: number; id: string; name: string; booked: number; planned: number; astart_was: string | null; astart: string | null; pct_was: number; pct: number; protected: boolean; finished: boolean; note: string; take: boolean };
type Preview = { from: string | null; to: string | null; changes: Change[]; count: number; hours: number; result: { finish: number; new_finish: number; days: number; protect?: import("./api").Warn[] } };

/** Apply to Progress: the week shown or everything up to the status date, the method, then a preview with every change (protected tasks left unless ticked). One Undo step. */
export const applyHours = (from?: string) => {
  const st = P().status, w0 = from ?? wk();
  openDialog(() => {
    const [span, setSpan] = createSignal(st ? "status" : "week"), [method, setMethod] = createSignal("ratio"), [cost, setCost] = createSignal(!!P().hours?.cost);
    const [pick, setPick] = createSignal<Set<number> | null>(null), [pv, setPv] = createSignal<Preview | null>(null);
    const a = () => ({ from: span() === "week" ? w0 : null, to: span() === "week" ? plus(w0, 6) : st, method: method(), cost: cost(), tasks: [] as number[] });
    let n = 0;
    const load = () => { const k = ++n; call<Preview>("timesheet_preview", { a: a() }).then(r => { if (k === n && r) { setPv(r); setPick(new Set(r.changes.filter(c => c.take).map(c => c.uid))); } }); };
    load();
    const ok = async () => {
      const s = pick();
      if (!s?.size) { toast("Tick at least one task."); return false; }
      if (!(await act({ HoursApply: { ...a(), tasks: [...s] } }))) return false;
      toast(t("Hours applied to {0} tasks. Undo (Ctrl+Z) takes it back.", s.size), true);
    };
    const toggle = (u: number, on: boolean) => { const s = new Set(pick() ?? []); if (on) s.add(u); else s.delete(u); setPick(s); };
    return <Dialog title="Apply Hours to Progress" help="timesheet" wide ok={ok} okText="Apply">
      <div class="form">
        <Row label="Hours"><Seg options={[["week", t("The week from {0}", fd(w0))], ...(st ? [["status", t("Up to the status date ({0})", fd(st))] as [string, string]] : [])]} value={span()} set={v => { setSpan(v); load(); }} /></Row>
        <Row label="% complete"><Seg options={[["ratio", "Hours booked ÷ planned hours"], ["keep", "Keep % complete, only record hours"]]} value={method()} set={v => { setMethod(v); load(); }} /></Row>
        <Row label=""><Check label="Actual cost = hours booked × the person's rate (else the cost rules stay as they are)" value={cost()} set={v => { setCost(v); load(); }} /></Row>
      </div>
      <p class="muted">Each task gets its actual start where its hours begin, and its actual work becomes the hours booked to the date. % complete stays below 100 until you mark a task finished; a task with a protected date is listed but left unless you tick it.</p>
      <Show when={pv()} fallback={<p class="muted">{tx("Working out the changes…")}</p>}>{x => <>
        <Show when={x().changes.length} fallback={<p class="empty">No hours are booked in these days.</p>}>
          <div class="pinscroll"><table class="tbl pupd"><thead><tr><th /><th>ID</th><th>Task</th><th class="r">Booked h</th><th class="r">Planned h</th><th>Actual start</th><th class="r">% complete</th><th>Note</th></tr></thead>
            <tbody><For each={x().changes}>{c => <tr classList={{ chg: pick()?.has(c.uid) }}>
              <td><input type="checkbox" checked={pick()?.has(c.uid)} onChange={e => toggle(c.uid, e.currentTarget.checked)} /></td>
              <td>{c.id}</td><td>{c.name}{c.protected ? <span class="lockmark">🔒</span> : ""}</td><td class="r">{h2(c.booked)}</td><td class="r">{h2(c.planned)}</td>
              <td class="nowrap">{c.astart_was === c.astart ? fd(c.astart) : `${fd(c.astart_was)} → ${fd(c.astart)}`}</td>
              <td class="r nowrap">{c.pct_was === c.pct ? `${c.pct}%` : `${c.pct_was}% → ${c.pct}%`}</td><td class="muted">{tx(c.note)}</td></tr>}</For></tbody></table></div>
          <p>{t("{0} tasks, {1} hours. Finish {2} → {3}.", x().count, h2(x().hours) || 0, fd(iso(Math.floor((x().result.finish - 1) / 1440))), fd(iso(Math.floor((x().result.new_finish - 1) / 1440))))}</p>
          <ProtectLines list={x().result.protect} />
        </Show>
      </>}</Show>
    </Dialog>;
  });
};

/** Export the week (or several) as a sheet for people to fill in: person, task ID, task name, date, hours. */
export const exportHours = (from?: string) => {
  const w0 = from ?? wk();
  openDialog(() => {
    const [a, setA] = createSignal(w0), [z, setZ] = createSignal(plus(w0, 6)), [all, setAll] = createSignal(!tsPerson());
    const ok = async () => { const f = await call<string | null>("timesheet_export", { from: a(), to: z(), person: all() ? null : tsPerson() || null }); if (f) toast(t("Saved {0}", f), true); };
    return <Dialog title="Export Timesheet" help="timesheet" ok={ok} okText="Export">
      <div class="form"><Row label="From"><Text type="date" value={a()} set={setA} /></Row><Row label="To"><Text type="date" value={z()} set={setZ} /></Row>
        <Row label=""><Check label="Everyone (else the person shown)" value={all()} set={setAll} disabled={!tsPerson()} /></Row></div>
      <p class="muted">One line per person, task and day (Person, Task ID, Task name, Date, Hours), hours booked filled in and the rest blank, as a workbook or CSV. People fill in the Hours column and you bring it back with Import.</p>
    </Dialog>;
  });
};

type Import = { cells: Cell[]; lines: number; hours: number; people: number; tasks: number; unknown_people: string[]; unknown_tasks: string[]; unassigned: string[]; pairs: [number, number][]; problems: string[] };

/** Import a filled-in sheet: a preview of what it books and what it could not use; nothing is booked without OK. */
export const importHours = async () => {
  const r = await call<[string, Import] | null>("timesheet_import", {});
  if (!r) return;
  const [file, im] = r;
  openDialog(() => {
    const [add, setAdd] = createSignal(true);
    const ok = async () => {
      const off = new Set(im.pairs.map(([a, b]) => `${a}:${b}`));
      const cells = add() ? im.cells : im.cells.filter(c => !off.has(`${c[0]}:${c[1]}`));
      if (!cells.length) { toast("Nothing to book."); return false; }
      if (!(await act({ Hours: { cells, add: add() } }))) return false;
      toast(t("Booked {0} hours from {1}. Undo (Ctrl+Z) takes it back.", h2(cells.reduce((s, c) => s + c[3], 0)) || 0, file), true);
    };
    const list = (h: string, v: string[]) => <Show when={v.length}><div class="warnbox"><b>{tx(h)} ({v.length})</b> {v.slice(0, 30).join("; ")}</div></Show>;
    return <Dialog title="Import Timesheet" help="timesheet" wide ok={ok} okText="Book hours">
      <p>{t("{0}: {1} lines, {2} hours for {3} people on {4} tasks.", file, im.lines, h2(im.hours) || 0, im.people, im.tasks)}</p>
      {list("Unknown people (left out)", im.unknown_people)}{list("Unknown tasks (left out)", im.unknown_tasks)}{list("Not used", im.problems)}
      <Show when={im.unassigned.length}><div class="warnbox"><b>{tx("Not assigned yet")} ({im.unassigned.length})</b> {im.unassigned.slice(0, 30).join("; ")}
        <div class="inline"><Check label="Assign them (at 0 units: dates and planned work stay)" value={add()} set={setAdd} /></div></div></Show>
      <p class="muted">A blank Hours cell leaves the day as it is; 0 clears it. Book hours makes the import one step: Undo (Ctrl+Z) takes it back.</p>
    </Dialog>;
  });
};
