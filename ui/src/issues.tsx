// The Issues view (issues.rs): the issues register (raised by threshold rules or added by hand) with its
// filters, notes and status steps, and the threshold rules with how many breaches each finds now. Check Now
// previews what a check would raise and clear before anything changes. The engine evaluates every rule and
// keeps the register; this page shows it and sends ops (one Undo step each).
import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import { act, call, out, tick, toast, kept, openDialog, P, setView, sel } from "./store";
import { selectUid } from "./cmds";
import { Page } from "./views";
import { Kpi } from "./reports";
import { Dialog, Row, Text, Seg, Pick } from "./ui";
import { fmtDate } from "./api";
import { t, tx } from "./i18n";

export type IRule = { id: number; metric: string; name?: string; op: string; limit: number; wbs?: number; filter?: string; severity: string; owner?: string; on: boolean };
type RuleRow = IRule & { title: string; about: string; unit: string; subject: string; scoped: boolean; builtin: boolean; breaches: number; problem: string; wbs_name: string };
type Note = { on: string | null; by?: string; text: string; kind?: string };
export type Issue = { id: number; number: string; title: string; rule?: number; key?: string; subject?: string; subject_name?: string; severity: string; owner?: string; status: string; raised: string | null; due: string | null; value: number | null; limit: number | null; unit?: string; last: number | null; cleared: string | null; notes: Note[] };
type IssueRow = Issue & { rule_name: string; now: number | null; breached: boolean; go: number; kind: string; overdue: boolean };
type Breach = { key: string; rule: number; subject: string; name: string; uid: number; value: number; limit: number; unit: string; severity: string; owner: string; title: string };
export type IPreview = { day: string | null; new: Breach[]; cleared: [number, string, string][]; back: [number, string, string][]; still: number; breaches: number };
type Metric = { key: string; name: string; about: string; unit: string; subject: string; scoped: boolean; op: string; limit: number; severity: string; on: boolean };
export type IView = { day: string | null; rules: RuleRow[]; issues: IssueRow[]; counts: number[]; open_by: number[]; owners: string[]; preview: IPreview; metrics: Metric[]; wbs: [number, string, string, number][] };

const SEV = ["Low", "Medium", "High"], STATUS = ["Open", "In progress", "Resolved", "Closed"];
const SEVC: Record<string, string> = { High: "bad", Medium: "warn", Low: "grey" };
const STC: Record<string, string> = { Open: "warn", "In progress": "grey", Resolved: "good", Closed: "" };
const today = () => new Date().toISOString().slice(0, 10);
const fd = (s: string | null | undefined) => (s ? fmtDate(Math.round(Date.parse(s + "T00:00Z") / 864e5)) : "");
/** A measure in its unit (days, an index, money, a score or a rate). */
export const num = (v: number | null | undefined, unit = "") => (v == null ? "" : unit === "money" ? Math.round(v).toLocaleString() : unit === "index" ? v.toFixed(2) : `${+v.toFixed(2)}${unit === "days" ? " d" : ""}`);
const [pane, setPane] = kept("issues-pane", "issues");
const [fStatus, setFStatus] = kept("issues-status", "open"), [fSev, setFSev] = kept("issues-sev", ""), [fOwner, setFOwner] = kept("issues-owner", "");
/** Who is named on a note or a status step: the name typed last time (kept on this computer). */
const [who, setWho] = kept("issues-who", "");
const go = (uid: number) => { if (uid) { setView("gantt"); selectUid(uid); } };

export const IssuesView = () => {
  const [d] = createResource(() => [tick(), out()?.tab] as const, () => call<IView>("issues"));
  return (
    <Page title="Issues" help="issues" tools={<>
      <Seg value={pane()} set={setPane} options={[["issues", t("Issues ({0})", d()?.issues.length ?? 0)], ["rules", "Rules"]]} />
      <button class="btn pri" onClick={() => checkNow(d()?.preview)}>Check Now…</button>
      <button class="btn" onClick={() => issueDialog(d())}>New Issue…</button>
      <button class="btn" onClick={() => exportIssues()}>Export…</button>
    </>}>
      <Show when={d()}>{v => <>
        <div class="kpis">
          <Kpi v={`${v().counts[0] + v().counts[1]}`} l="open issues (open and in progress)" bad={v().open_by[2] > 0} />
          <Kpi v={`${v().open_by[2]}`} l="open, high severity" bad={v().open_by[2] > 0} />
          <Kpi v={`${v().issues.filter(x => x.overdue).length}`} l="open past their due date" bad={v().issues.some(x => x.overdue)} />
          <Kpi v={`${v().preview.breaches}`} l={t("breaches now, rules on ({0})", v().rules.filter(r => r.on).length)} />
          <Kpi v={`${v().preview.new.length} / ${v().preview.cleared.length}`} l="a check now: new / cleared" status={v().preview.new.length ? "watch" : "ok"} />
        </div>
        <Show when={pane() === "issues"}><Register v={v()} /></Show>
        <Show when={pane() === "rules"}><Rules v={v()} /></Show>
      </>}</Show>
    </Page>
  );
};

const Register = (p: { v: IView }) => {
  const rows = createMemo(() => p.v.issues.filter(x => (fStatus() === "" || (fStatus() === "open" ? x.status === "Open" || x.status === "In progress" : x.status === fStatus())) && (!fSev() || x.severity === fSev()) && (!fOwner() || (x.owner ?? "") === fOwner())).reverse());
  return <>
    <div class="inline ifilt">
      <Pick value={fStatus()} set={setFStatus} options={[["open", "Open and in progress"], ["", "All statuses"], ...STATUS.map(s => [s, s] as [string, string])]} />
      <Pick value={fSev()} set={setFSev} options={[["", "All severities"], ...SEV.map(s => [s, s] as [string, string])]} />
      <Pick value={fOwner()} set={setFOwner} options={[["", "All owners"], ...p.v.owners.map(s => [s, s] as [string, string])]} />
      <span class="muted">{t("{0} of {1} issues", rows().length, p.v.issues.length)}</span>
    </div>
    <div class="pinscroll"><table class="tbl issues">
      <thead><tr><th>Issue</th><th>Title</th><th>Severity</th><th>Owner</th><th>Status</th><th>Raised</th><th>Due</th><th class="r" title={tx("The measure when raised, against the limit, and now")}>Raised / limit</th><th class="r">Now</th><th /></tr></thead>
      <tbody><Show when={rows().length} fallback={<tr><td colspan="10" class="empty">{tx(p.v.issues.length ? "No issue matches the filters." : "No issues yet. Check Now raises one for each breach of a rule that is on; New Issue adds one by hand.")}</td></tr>}>
        <For each={rows()}>{x => <tr classList={{ done: !(x.status === "Open" || x.status === "In progress") }}>
          <td class="nowrap"><b>{x.number}</b></td>
          <td>{x.title}<div class="muted">{x.rule ? tx(x.rule_name) : tx("Added by hand")}{x.go ? <> · <button class="lnk" title={tx("Show it in the Gantt chart")} onClick={() => go(x.go)}>{x.subject_name || tx("Go to the task")}</button></> : ""}</div></td>
          <td><span class={`st ${SEVC[x.severity] ?? ""}`}>{tx(x.severity)}</span></td><td>{x.owner}</td>
          <td><span class={`st ${STC[x.status] ?? ""}`}>{tx(x.status)}</span><Show when={x.cleared}><div class="muted icl">{t("Cleared by the plan {0}", fd(x.cleared))}</div></Show></td>
          <td class="nowrap">{fd(x.raised)}</td><td class="nowrap" classList={{ late: x.overdue }}>{fd(x.due)}</td>
          <td class="r nowrap">{x.value != null ? `${num(x.value, x.unit)} / ${num(x.limit, x.unit)}` : ""}</td>
          <td class="r nowrap" classList={{ bvar: true, bad: x.breached }}>{x.breached ? num(x.now, x.unit) : x.rule ? tx("within the limit") : ""}</td>
          <td class="nowrap bact"><button class="btn sm" onClick={() => notesDialog(x)}>{t("Notes ({0})", x.notes.length)}</button><Show when={x.status !== "Closed"}><button class="btn sm" onClick={() => issueDialog(p.v, x)}>Edit</button></Show></td>
        </tr>}</For></Show></tbody></table></div>
  </>;
};

const Rules = (p: { v: IView }) => {
  const plain = (r: RuleRow): IRule => ({ id: r.id, metric: r.metric, name: r.name, op: r.op, limit: r.limit, wbs: r.wbs, filter: r.filter, severity: r.severity, owner: r.owner, on: r.on });
  const send = (rs: IRule[]) => act({ IssueRules: { rules: rs } });
  const put = (r: RuleRow, x: Partial<IRule>) => send(p.v.rules.map(y => (y.id === r.id ? { ...plain(y), ...x } : plain(y))));
  const add = (k: string) => { const m = p.v.metrics.find(x => x.key === k); if (m) send([...p.v.rules.map(plain), { id: 0, metric: m.key, name: t("{0} (own)", tx(m.name)), op: m.op, limit: m.limit, severity: m.severity, on: true }]); };
  const wbs = (): [string, string][] => [["0", "Whole plan"], ...p.v.wbs.map(w => [String(w[0]), `${"\u00a0".repeat(w[3] * 2)}${w[1]} ${w[2]}`] as [string, string])];
  return <>
    <div class="inline ifilt"><select class="badd" value="" onChange={e => { const v = e.currentTarget.value; e.currentTarget.value = ""; if (v) add(v); }} title={tx("A rule of your own: a metric with another limit, scope or severity")}>
      <option value="">{tx("Add Rule…")}</option><For each={p.v.metrics}>{m => <option value={m.key}>{tx(m.name)}</option>}</For></select>
      <span class="muted">{tx("Rules are checked at the status date: by Check Now, and in Update Period. Each count is what the rule finds now, on or off.")}</span></div>
    <div class="pinscroll"><table class="tbl irules">
      <thead><tr><th>On</th><th>Rule</th><th>Comparison</th><th class="r">Limit</th><th>Scope</th><th>Severity</th><th>Owner</th><th class="r">Breaches now</th><th /></tr></thead>
      <tbody><For each={p.v.rules}>{r => <tr classList={{ off: !r.on }}>
        <td><input type="checkbox" checked={r.on} title={tx(r.on ? "Switch the rule off" : "Switch the rule on")} onChange={e => put(r, { on: e.currentTarget.checked })} /></td>
        <td title={tx(r.about)}><b>{tx(r.title)}</b><div class="muted">{tx(r.about)}</div><Show when={r.problem}><div class="warnbox">{tx(r.problem)}</div></Show></td>
        <td><Show when={r.metric !== "check"} fallback={<span class="muted">{tx("its own limit")}</span>}><select value={r.op} onChange={e => put(r, { op: e.currentTarget.value })}><For each={["<", "<=", ">", ">="]}>{o => <option value={o}>{o}</option>}</For></select></Show></td>
        <td class="r"><Show when={r.metric !== "check"}><input class="bnum ilim" value={String(r.limit)} onChange={e => { const v = Number(e.currentTarget.value.replace(/[, ]/g, "")); if (!Number.isFinite(v)) { toast("A limit is a number."); e.currentTarget.value = String(r.limit); return; } put(r, { limit: v }); }} /> <span class="muted">{tx({ days: "days", money: P().currency.code, index: "", score: "points", rate: "" }[r.unit] ?? "")}</span></Show></td>
        <td><Show when={r.scoped} fallback={<span class="muted">{tx("Whole plan")}</span>}>
          <select value={String(r.wbs ?? 0)} onChange={e => put(r, { wbs: +e.currentTarget.value })}><For each={wbs()}>{w => <option value={w[0]}>{tx(w[1])}</option>}</For></select>
          <input class="ifil" value={r.filter ?? ""} placeholder={tx("and a filter (name)")} onChange={e => put(r, { filter: e.currentTarget.value.trim() })} /></Show></td>
        <td><select value={r.severity} onChange={e => put(r, { severity: e.currentTarget.value })}><For each={SEV}>{s => <option value={s}>{tx(s)}</option>}</For></select></td>
        <td><input class="iown" value={r.owner ?? ""} placeholder={tx("Owner")} onChange={e => put(r, { owner: e.currentTarget.value })} /></td>
        <td class="r"><b classList={{ bad: r.on && r.breaches > 0 }}>{r.breaches}</b></td>
        <td><Show when={!r.builtin}><button class="x" title={tx("Remove rule")} onClick={() => send(p.v.rules.filter(y => y.id !== r.id).map(plain))}>×</button></Show></td>
      </tr>}</For></tbody></table></div>
  </>;
};

/** What a check would do, shown first: N new, M cleared, K back; Raise Issues makes it (one Undo step). */
export const PreviewLines = (p: { pv: IPreview }) => <>
  <p><b>{t("{0} new, {1} cleared, {2} back", p.pv.new.length, p.pv.cleared.length, p.pv.back.length)}</b> {t("({0} still breached) at {1}.", p.pv.still, fd(p.pv.day))}</p>
  <Show when={p.pv.new.length}><div class="warnbox ipv"><b>{t("New issues ({0})", p.pv.new.length)}</b><ul><For each={p.pv.new.slice(0, 40)}>{b => <li>{b.title} <span class="muted">{num(b.value, b.unit)} / {num(b.limit, b.unit)} · {tx(b.severity)}</span></li>}</For></ul>
    <Show when={p.pv.new.length > 40}><p class="muted">{t("The first {0} of {1} are listed.", 40, p.pv.new.length)}</p></Show></div></Show>
  <Show when={p.pv.cleared.length}><div class="okbox ipv"><b>{t("Cleared by the plan ({0})", p.pv.cleared.length)}</b> {p.pv.cleared.slice(0, 30).map(c => `${c[1]} ${c[2]}`).join("; ")}</div></Show>
  <Show when={p.pv.back.length}><div class="warnbox ipv"><b>{t("Back again ({0})", p.pv.back.length)}</b> {p.pv.back.slice(0, 30).map(c => `${c[1]} ${c[2]}`).join("; ")}</div></Show>
</>;

export const checkNow = async (pv0?: IPreview) => {
  const pv = pv0 ?? (await call<IView>("issues"))?.preview;
  if (!pv) return;
  openDialog(() => {
    const ok = async () => {
      if (!pv.new.length && !pv.cleared.length && !pv.back.length) { toast("Nothing to change: every issue is as the rules find it."); return; }
      if (!(await act({ IssueCheck: { on: today() } }))) return false;
      toast(t("Thresholds checked: {0} new, {1} cleared, {2} back. Undo (Ctrl+Z) takes it back.", pv.new.length, pv.cleared.length, pv.back.length), true);
    };
    return <Dialog title="Check Thresholds" help="issues" wide ok={ok} okText="Raise Issues">
      <PreviewLines pv={pv} />
      <p class="muted">{tx("A new breach raises an Open issue; a breach the plan has cleared marks its issue Cleared by the plan (resolved, with the date), and closing it stays with you; a breach that comes back reopens the same issue with a note.")}</p>
    </Dialog>;
  });
};

/** New Issue or Edit: title, the task it is about, severity, owner and due date (status and notes stay). */
export const issueDialog = (v?: IView, x?: IssueRow) => openDialog(() => {
  const [title, setTitle] = createSignal(x?.title ?? ""), [sev, setSev] = createSignal(x?.severity ?? "Medium"), [owner, setOwner] = createSignal(x?.owner ?? "");
  const [due, setDue] = createSignal(x?.due ?? ""), [note, setNote] = createSignal(""), [num0, setNum] = createSignal(x?.number ?? "");
  const [task, setTask] = createSignal(x?.subject?.startsWith("t:") ? x.subject.slice(2) : String(sel()[0] ?? ""));
  const ok = async () => {
    if (!title().trim()) { toast("An issue needs a title."); return false; }
    const subject = x?.rule ? x.subject : task() ? `t:${task()}` : "";
    const issue = { ...(x ?? {}), id: x?.id ?? 0, number: num0(), title: title(), severity: sev(), owner: owner(), due: due() || null, subject, subject_name: x?.rule ? x.subject_name : "", notes: x ? [] : note().trim() ? [{ on: today(), by: who(), text: note() }] : [] };
    if (!(await act({ IssuePut: { issue, on: today() } }))) return false;
    toast(x ? t("{0} saved.", x.number) : "Issue added as Open.", true);
  };
  return <Dialog title={x ? t("Edit {0}", x.number) : "New Issue"} help="issues" ok={ok} okText={x ? "Save" : "Add Issue"}>
    <div class="form">
      <Row label="Number"><Text value={num0()} set={setNum} placeholder={tx("IS-001 when empty")} /></Row>
      <Row label="Title"><Text value={title()} set={setTitle} /></Row>
      <Show when={!x?.rule} fallback={<Row label="About"><span>{x!.subject_name} <span class="muted">({tx(x!.rule_name)})</span></span></Row>}>
        <Row label="Task (unique ID)"><Text value={task()} set={setTask} placeholder={tx("None")} /></Row></Show>
      <Row label="Severity"><Pick value={sev()} set={setSev} options={SEV} /></Row>
      <Row label="Owner"><Text value={owner()} set={setOwner} list="iowners" /></Row>
      <Row label="Due"><Text type="date" value={due()} set={setDue} /></Row>
      <Show when={!x}><Row label="First note"><Text value={note()} set={setNote} /></Row></Show>
    </div>
    <datalist id="iowners"><For each={v?.owners ?? []}>{o => <option value={o} />}</For></datalist>
  </Dialog>;
});

/** An issue's notes and status steps (only ever added), a new note, and the status moves. */
export const notesDialog = (x: IssueRow) => openDialog(() => {
  const [text, setText] = createSignal(""), [by, setBy] = createSignal(who());
  const step = async (status: string) => { if (by().trim()) setWho(by().trim()); if (await act({ IssueStatus: { id: x.id, status, by: by(), on: today(), note: text() } })) { setText(""); toast(t("{0}: {1}.", x.number, tx(status)), true); } };
  const ok = async () => { if (!text().trim()) return; if (by().trim()) setWho(by().trim()); if (!(await act({ IssueNote: { id: x.id, text: text(), by: by(), on: today() } }))) return false; };
  return <Dialog title={t("{0} {1}", x.number, x.title)} help="issues" wide ok={ok} okText="Add Note">
    <p><span class={`st ${STC[x.status] ?? ""}`}>{tx(x.status)}</span> {x.rule ? tx(x.rule_name) : tx("Added by hand")} · {tx(x.severity)} · {x.owner || tx("No owner")} {x.cleared ? `· ${t("Cleared by the plan {0}", fd(x.cleared))}` : ""}</p>
    <div class="pinscroll"><table class="tbl inotes"><thead><tr><th>Date</th><th>By</th><th>Note</th></tr></thead>
      <tbody><For each={x.notes}>{n => <tr classList={{ auto: n.kind === "plan", stat: n.kind === "status" }}><td class="nowrap">{fd(n.on)}</td><td>{n.kind === "plan" ? tx("The plan") : n.by}</td><td>{n.kind === "plan" ? tx(n.text) : n.text}</td></tr>}</For></tbody></table></div>
    <div class="form"><Row label="Note"><Text value={text()} set={setText} placeholder={tx("An action, a decision, what was done")} /></Row><Row label="By"><Text value={by()} set={setBy} placeholder="Name" /></Row></div>
    <div class="inline">{tx("Move to")}: <For each={STATUS.filter(s => s !== x.status)}>{s => <button class="btn sm" onClick={() => step(s)}>{tx(s)}</button>}</For></div>
    <p class="muted">{tx("Notes and status steps are only ever added: the history of an issue is never rewritten. Closing an issue is your decision; the plan only marks it cleared.")}</p>
  </Dialog>;
});

/** Export the register as a workbook (.xlsx, .ods) or CSV. */
export const exportIssues = async () => { const f = await call<string | null>("issues_export"); if (f) toast(t("Saved {0}", f), true); };

/** Open issues by severity, for a dashboard tile. */
export const IssueBars = (p: { v: IView }) => <div class="ibars">
  <For each={[2, 1, 0]}>{k => <div class={`ibar ${["low", "med", "high"][k]}`}><b>{p.v.open_by[k]}</b><span>{tx(SEV[k])}</span><i style={{ width: `${Math.round((100 * p.v.open_by[k]) / Math.max(1, ...p.v.open_by))}%` }} /></div>}</For>
  <p class="muted">{t("{0} open of {1}", p.v.counts[0] + p.v.counts[1], p.v.issues.length)}</p>
</div>;
