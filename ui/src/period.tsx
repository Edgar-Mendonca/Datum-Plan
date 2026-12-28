// Update Period (Progress › Update Period): the reporting period's update in five steps on one page:
// the status date (proposed from Reporting Periods, with what it moves), what happened to the tasks due
// or under way, the checks before applying, the threshold rules (what a check would raise and clear), and the result. The engine (period.rs) proposes the date,
// lists the tasks, checks and works out the result; applying is one Undo step.
import { For, Show, createSignal, createEffect, createMemo, onCleanup } from "solid-js";
import { t, tx } from "./i18n";
import { act, call, toast, openDialog, closeDialog as closeDlg, P } from "./store";
import { Dialog, Row, Text, Check, Seg } from "./ui";
import { Moved, Warn, fmtAt, fmtDate, dateDay } from "./api";
import { ProtectLines } from "./revision";
import { Impact } from "./moved";
import { keepState } from "./dialogs";
import { PreviewLines, type IPreview } from "./issues";

type Row0 = { uid: number; id: string; name: string; start: string; finish: string; astart: string | null; afinish: string | null; pct: number; plan_pct: number; state: string; hours?: [number, string, number] };
type Start = { date: string; kind: string; last: string | null; status: string | null; keep: boolean; count: number; tasks: Row0[] };
type Entry = { uid: number; state: string; start: string | null; finish: string | null; pct: number | null };
type Flag = { uid: number; name: string; date: string | null };
type Checks = { future: Flag[]; wipes: Flag[]; late: Flag[]; adds: number; keeps: number; keep: boolean };
type Closed = { date: string | null; label: string; finish: number; pct: number; spi: number | null; cpi: number | null };
type Result = { date: string | null; prev: string | null; finish: number; new_finish: number; days: number; pct: number; spi: number | null; cpi: number | null; last: Closed | null; started: number; finished: number; moved: Moved; why: { uid: number; kind: string; by: string }[]; closed: boolean; protect?: Warn[] };
type Preview = { checks: Checks; result: Result; issues?: IPreview };

/** A yyyy-mm-dd date in the app's date format. */
const fd = (s: string | null | undefined) => { if (!s) return "–"; const [y, m, d] = s.split("-").map(Number); return fmtDate(dateDay(new Date(y, m - 1, d))); };
/** Actual dates typed in the task sheet after the status date (the engine's check, as in Update Period):
 *  use the status date, keep them as typed, or cancel the edit (null). */
export const futureActuals = async (cells: [number, string, string][]): Promise<[number, string, string][] | null> => {
  const st = P().status;
  if (!st || !cells.some(c => c[1] === "astart" || c[1] === "afinish")) return cells;
  const f = await call<Flag[]>("future_actuals", { cells }).catch(() => null);
  if (!f?.length) return cells;
  const pick = await new Promise<string | null>(res => openDialog(() => {
    let done = false;
    onCleanup(() => { if (!done) res(null); });
    const end = (v: string) => { done = true; res(v); };
    return <Dialog title="Actual date after the status date" okText="Use the status date" ok={() => end("status")} extra={<button class="btn" onClick={() => { end("keep"); closeDlg(); }}>Keep it</button>}>
      <p>{f.length === 1 ? t("{0}: {1} is after the status date ({2}). Work cannot have happened yet.", f[0].name, fd(f[0].date), fd(st)) : t("{0} actual dates are after the status date ({1}).", f.length, fd(st))}</p>
    </Dialog>;
  }));
  if (!pick) return null;
  const late = new Set(f.map(x => x.uid));
  return pick === "keep" ? cells : cells.map(c => (late.has(c[0]) && (c[1] === "astart" || c[1] === "afinish") ? [c[0], c[1], st] : c));
};
const days = (d: number) => `${d > 0 ? "+" : d < 0 ? "−" : "±"}${Math.abs(d)}d`;
const idx = (v: number | null | undefined) => (v == null ? "–" : v.toFixed(2));
const STEPS = ["Status date", "What happened", "Checks", "Thresholds", "Result"];
const STATES: [string, string][] = [["none", "Not started"], ["started", "Started"], ["done", "Finished"]];

/** Opens Update Period, at its first step. */
export const updatePeriod = async () => {
  const first = await call<Start>("period_start", {});
  if (!first) return;
  openDialog(() => {
    const [step, setStep] = createSignal(0), [st, setSt] = createSignal(first), [date, setDate] = createSignal(first.date);
    // The entries, by task: what the user set (a task left as it was is not sent).
    const [ed, setEd] = createSignal<Record<number, Entry>>({}), [sel, setSel] = createSignal<Set<number>>(new Set());
    const [future, setFuture] = createSignal("cap"), [late, setLate] = createSignal("move"), [wipe, setWipe] = createSignal(false);
    const label = (k: string, d: string) => (k === "month" ? t("Month ending {0}", fd(d)) : t("Week ending {0}", fd(d)));
    const [close, setClose] = createSignal(true), [name, setName] = createSignal(label(first.kind, first.date));
    const [pv, setPv] = createSignal<Preview | null>(null), [err, setErr] = createSignal("");
    // The timesheet's hours: % from hours ÷ planned hours, and the hours kept as actual work.
    const [hours, setHours] = createSignal(false);
    // Check the threshold rules at the new status date in the same step (the Issues register).
    const [thr, setThr] = createSignal(true);
    const withHours = () => st().tasks.filter(r => r.hours);
    const takeHours = () => { for (const r of withHours()) { const [, from, pct] = r.hours!; if (r.state !== "done") put(r, { state: "started", start: entry(r).start ?? from, finish: null, pct: Math.min(99, pct) }); } setHours(true); };
    // A new period length proposes a new date; a new date lists that period's tasks (entries for tasks still listed stay).
    const reload = async (kind?: string, d?: string) => { const r = await call<Start>("period_start", { kind: kind ?? st().kind, date: d ?? null }); if (r) { setSt(r); setDate(r.date); setName(label(r.kind, r.date)); } };
    const entry = (r: Row0): Entry => ed()[r.uid] ?? { uid: r.uid, state: r.state, start: r.astart, finish: r.afinish, pct: r.pct };
    const put = (r: Row0, x: Partial<Entry>) => setEd({ ...ed(), [r.uid]: { ...entry(r), ...x } });
    /** A state with sensible dates: the actual ones when recorded, else the planned ones (capped at the status date). */
    const setState = (r: Row0, s: string) => { const e = entry(r);
      put(r, s === "none" ? { state: s, start: null, finish: null, pct: 0 } : s === "started" ? { state: s, start: e.start ?? r.start, finish: null, pct: Math.min(99, Math.max(e.pct ?? 0, Math.round(r.plan_pct))) } : { state: s, start: e.start ?? r.start, finish: e.finish ?? r.finish, pct: 100 }); };
    const rows = () => st().tasks;
    const changed = createMemo(() => rows().filter(r => { const e = ed()[r.uid]; return e && (e.state !== r.state || e.start !== r.astart || e.finish !== r.afinish || (e.state === "started" && e.pct !== r.pct)); }).map(r => ed()[r.uid]!));
    const update = () => ({ date: date(), rows: changed(), future: future(), late: late(), close: close() ? name() : null, hours: hours(), issues: thr() });
    let n = 0;
    createEffect(() => { if (step() < 2) return; const u = update(), k = ++n; setPv(null); setErr(""); call<Preview>("period_preview", { u }).then(r => { if (k === n) r ? setPv(r) : setErr(tx("The update cannot be made as it stands: go back and check the dates and % complete.")); }); });
    const toggle = (uid: number, on: boolean) => { const s = new Set(sel()); if (on) s.add(uid); else s.delete(uid); setSel(s); };
    const setPicked = (s: string) => { for (const r of rows().filter(r => sel().has(r.uid))) setState(r, s); };
    const next = async () => {
      if (step() === 0 && date() !== st().date) await reload(undefined, date());
      if (step() === 2 && pv()?.checks.wipes.length && !wipe()) { toast("Tick “Clear their progress” first, or go back and leave those tasks as they were."); return false; }
      if (step() < 4) { setStep(step() + 1); return false; }
      const p = pv();
      if (!p || !(await act({ UpdatePeriod: update() }))) return false;
      toast(t("Period updated to {0}: {1} started, {2} finished, finish {3}.", fd(date()), p.result.started, p.result.finished, days(p.result.days)) + (p.result.closed ? " " + tx("Period closed.") : "") + (thr() && p.issues ? " " + t("Thresholds: {0} new issues, {1} cleared.", p.issues.new.length, p.issues.cleared.length) : "") + " " + tx("Undo (Ctrl+Z) takes it back."), true);
    };
    const why = (k: { kind: string; by: string } | undefined) => !k ? "" : k.kind === "pred" ? t("After {0}", k.by) : tx({ actual: "Its actual dates", constraint: "Its constraint", status: "The status date", "": "" }[k.kind] ?? "");
    return (
      <Dialog title="Update Period" help="update" wide ok={next} okText={step() < 4 ? "Next" : "Update"}
        extra={<Show when={step() > 0}><button class="btn" onClick={() => setStep(step() - 1)}>Back</button></Show>}>
        <ol class="psteps"><For each={STEPS}>{(s, k) => <li classList={{ on: k() === step(), done: k() < step() }}><button onClick={() => k() < step() && setStep(k())}>{k() + 1}. {tx(s)}</button></li>}</For></ol>
        <Show when={step() === 0}>
          <div class="form">
            <Row label="Period"><Seg options={[["week", "Weekly"], ["month", "Monthly"]]} value={st().kind} set={k => reload(k)} /></Row>
            <Row label="Status date"><Text type="date" value={date()} set={setDate} /></Row>
          </div>
          <p class="muted">{st().last ? t("Proposed: the next period end after {0} (Reporting Periods sets the day a week or month ends).", fd(st().last)) : tx("Proposed: the last period end up to today (Reporting Periods sets the day a week or month ends).")}</p>
          <p class="pkeep">{tx("Unfinished work")}: <b>{keepState()}</b> {tx("when the status date passes it (Keep Dates).")}</p>
          <Impact op={() => (date() ? { StatusDate: { date: date() } } : null)} />
        </Show>
        <Show when={step() === 1}>
          <p class="muted">{t("{0} tasks due or under way by {1}: planned to start by then, or started and not finished. Dates left as proposed are the planned ones, never after the status date.", st().count, fd(date()))}</p>
          <Show when={withHours().length}><div class="inline pbulk"><button class="btn sm" onClick={takeHours}>{t("Take % from the timesheet ({0} tasks)", withHours().length)}</button><Check label="Record the timesheet's hours as actual work" value={hours()} set={setHours} /></div></Show>
          <div class="inline pbulk"><span>{t("{0} selected", sel().size)}</span><For each={STATES}>{([k, l]) => <button class="btn sm" disabled={!sel().size} onClick={() => setPicked(k)}>{tx(l)}</button>}</For></div>
          <div class="pinscroll"><table class="tbl pupd"><thead><tr>
            <th><input type="checkbox" title="Select all" checked={rows().length > 0 && sel().size === rows().length} onChange={e => setSel(new Set(e.currentTarget.checked ? rows().map(r => r.uid) : []))} /></th>
            <th>ID</th><th>Task</th><th>Planned</th><th>Progress</th><th>Actual start</th><th>Actual finish</th><th class="r">% complete</th></tr></thead>
            <tbody><For each={rows()}>{r => { const e = () => entry(r); return <tr classList={{ chg: changed().some(x => x.uid === r.uid) }}>
              <td><input type="checkbox" checked={sel().has(r.uid)} onChange={x => toggle(r.uid, x.currentTarget.checked)} /></td>
              <td>{r.id}</td><td>{r.name}</td><td class="muted nowrap">{fd(r.start)} – {fd(r.finish)}</td>
              <td><select value={e().state} onChange={x => setState(r, x.currentTarget.value)}><For each={STATES}>{([k, l]) => <option value={k}>{tx(l)}</option>}</For></select></td>
              <td><input type="date" value={e().start ?? ""} disabled={e().state === "none"} onChange={x => put(r, { start: x.currentTarget.value || null })} /></td>
              <td><input type="date" value={e().finish ?? ""} disabled={e().state !== "done"} onChange={x => put(r, { finish: x.currentTarget.value || null })} /></td>
              <td class="r"><input type="number" min="0" max="99" size={4} value={e().state === "done" ? 100 : e().pct ?? 0} disabled={e().state !== "started"} onChange={x => put(r, { pct: Math.min(99, Math.max(0, +x.currentTarget.value || 0)) })} /></td>
            </tr>; }}</For></tbody></table>
            <Show when={!rows().length}><p class="empty">No task is due or under way by this date.</p></Show>
            <Show when={st().count > rows().length}><p class="muted">{t("The first {0} of {1} are listed.", rows().length, st().count)}</p></Show></div>
        </Show>
        <Show when={step() === 2}>
          <Show when={pv()} fallback={<p class="muted">{err() || tx("Checking…")}</p>}>{x => { const c = () => x().checks; return <div class="pchecks">
            <Show when={c().future.length}><div class="warnbox"><b>{t("{0} actual dates are after the status date ({1}).", c().future.length, fd(date()))}</b> {c().future.slice(0, 8).map(f => `${f.name} (${fd(f.date)})`).join(", ")}
              <div class="inline"><Seg options={[["cap", "Use the status date"], ["keep", "Keep them"]]} value={future()} set={setFuture} /><button class="btn sm" onClick={() => setStep(1)}>Change them</button></div></div></Show>
            <Show when={c().wipes.length}><div class="warnbox"><b>{t("{0} tasks set to Not started lose their actual dates and progress.", c().wipes.length)}</b> {c().wipes.slice(0, 8).map(f => f.name).join(", ")}
              <div class="inline"><Check label="Clear their progress" value={wipe()} set={setWipe} /><button class="btn sm" onClick={() => setStep(1)}>Change them</button></div></div></Show>
            <Show when={c().late.length}><div class="warnbox"><b>{t("{0} tasks should have started by the status date and have not.", c().late.length)}</b> {c().late.slice(0, 8).map(f => f.name).join(", ")}
              <Show when={c().keep} fallback={<p>Unfinished work moves after the status date (Keep Dates off), so they move by themselves; no constraint is added.</p>}>
                <div class="inline"><Seg options={[["move", "Move to the status date"], ["leave", "Leave them"]]} value={late()} set={setLate} /></div>
                <p class="muted">{late() === "move" ? (c().keeps ? t("Adds Start No Earlier Than to {0} tasks, keeps {1} constraints of their own.", c().adds, c().keeps) : t("Adds Start No Earlier Than to {0} tasks.", c().adds)) : tx("They stay on their planned dates and show as late.")}</p></Show></div></Show>
            <Show when={!c().future.length && !c().wipes.length && !c().late.length}><p class="okbox">Nothing to check: no actual date after the status date, no progress cleared, no work left behind.</p></Show>
          </div>; }}</Show>
        </Show>
        <Show when={step() === 3}>
          <Show when={pv()} fallback={<p class="muted">{err() || tx("Checking…")}</p>}>{x => <div class="pthr">
            <div class="form"><Row label=""><Check label="Check thresholds and update the issues register" value={thr()} set={setThr} /></Row></div>
            <Show when={x().issues}>{i => <PreviewLines pv={i()} />}</Show>
            <p class="muted">{tx("The threshold rules (Issues › Rules) are checked at the new status date: each new breach raises an issue, breaches the plan has cleared mark their issue cleared, and those back reopen it. Nothing changes until Update.")}</p>
          </div>}</Show>
        </Show>
        <Show when={step() === 4}>
          <Show when={pv()} fallback={<p class="muted">{err() || tx("Working out the result…")}</p>}>{x => { const r = () => x().result; return <>
            <div class="kpis pres">
              <div class="kpi"><div class="v">{fd(r().prev)} → {fd(r().date)}</div><div class="l">Status date</div></div>
              <div class="kpi" classList={{ bad: r().days > 0 }}><b>{fmtAt(r().new_finish, true)} ({days(r().days)})</b><span>{t("Finish, was {0}", fmtAt(r().finish, true))}</span></div>
              <div class="kpi"><div class="v">{Math.round(r().pct)}%</div><div class="l">Complete</div></div>
              <div class="kpi" classList={{ bad: (r().spi ?? 1) < 1 }}><div class="v">{idx(r().spi)}</div><div class="l">{r().last ? t("SPI, last period {0}", idx(r().last!.spi)) : tx("SPI")}</div></div>
              <div class="kpi" classList={{ bad: (r().cpi ?? 1) < 1 }}><div class="v">{idx(r().cpi)}</div><div class="l">{r().last ? t("CPI, last period {0}", idx(r().last!.cpi)) : tx("CPI")}</div></div>
            </div>
            <p>{t("{0} tasks started and {1} finished; {2} tasks move.", r().started, r().finished, r().moved.count)} <Show when={r().last}>{t("Compared with the last closed period: {0} ({1}).", r().last!.label, fd(r().last!.date))}</Show></p>
            <ProtectLines list={r().protect} />
            <Show when={r().moved.count}><div class="mapwrap movedtbl"><table class="tbl"><thead><tr><th>Task</th><th>Finish</th><th>New finish</th><th>Why</th></tr></thead>
              <tbody><For each={r().moved.tasks}>{(m, k) => <tr><td>{m.name}</td><td>{fmtAt(m.finish, true)}</td><td classList={{ chg: m.finish !== m.new_finish }}>{fmtAt(m.new_finish, true)}</td><td>{why(r().why[k()])}</td></tr>}</For></tbody></table>
              <Show when={r().moved.count > r().moved.tasks.length}><p class="muted">{t("The first {0} of {1} are listed.", r().moved.tasks.length, r().moved.count)}</p></Show></div></Show>
            <div class="form"><Row label=""><span class="inline"><Check label="Close Period:" value={close()} set={setClose} /> <Text value={name()} set={setName} disabled={!close()} /></span></Row></div>
            <p class="muted">Close Period stores this period's figures (dates, % complete, cost, SPI and CPI) for the trend reports. Update makes the whole update one step: Undo (Ctrl+Z) takes it all back.</p>
          </>; }}</Show>
        </Show>
      </Dialog>
    );
  });
};
