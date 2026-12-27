// The Budget view (budget.rs): the approved budget by cost account (WBS items, rolled up through the
// WBS) against baseline, forecast, actual and committed cost; the budget-change log with its status flow
// (only Approved changes move the budget, and approving asks first); and the funding sources against the
// planned and forecast spend. The engine works every figure out; this page shows them and sends ops.
import { For, Show, createResource, createSignal, onCleanup } from "solid-js";
import { act, call, out, tick, toast, kept, openDialog, P, sel } from "./store";
import { Page } from "./views";
import { Kpi, label, statusMark } from "./reports";
import { ChartBox, COL, bar, line } from "./charts";
import { Dialog, Row, Text, Seg, Pick, Check, askYes } from "./ui";
import { money, fmtDate } from "./api";
import { t, tx } from "./i18n";

export const CONT = 4294967295, RES = 4294967294;
type BRow = { uid: number; id: string; wbs: string; name: string; level: number; own: boolean; code: string; gone: boolean; original: number; own_original: number; approved: number; current: number; pending: number; bac: number; eac: number; ac: number; committed: number; var: number; var_bl: number; key: string };
type Step = { status: string; by: string; on: string | null };
export type BChange = { id: number; number: string; date: string | null; title: string; reason?: string; from: number; to: number; amount: number; status: string; by?: string; log: Step[]; tasks?: number[]; variation?: number };
type CRow = BChange & { from_name: string; to_name: string; after_from: number | null; after_to: number | null; decided: string | null; decided_by: string };
type BOut = { rows: BRow[]; unallocated: BRow; contingency: BRow; reserve: BRow; total: BRow; authorised: number; locked: boolean; changes: CRow[]; counts: number[]; accounts: number; committed_from: boolean; free: [number, string, string, string, number][] };
type Tranche = { from: string | null; amount: number };
type Fund = { id: number; name: string; tranches: Tranche[]; note?: string };
export type Funding = { unit: string; buckets: number[]; ends: number[]; funds: number[]; planned: number[]; forecast: number[]; actual: (number | null)[]; short: boolean[]; gap: number[]; first_short: number | null; max_gap: number; periods_short: number; total_funds: number; total_forecast: number; total_planned: number; status_day: number; sources: Fund[]; source_totals: number[] };

const m$ = (v: number) => money(v, P().currency);
const m0 = (v: number) => money(v, { ...P().currency, decimals: 0 });
const today = () => new Date().toISOString().slice(0, 10);
const ST: Record<string, string> = { Draft: "grey", Submitted: "warn", Approved: "good", Rejected: "bad" };
const [pane, setPane] = kept("budget-pane", "budget");
const [unit, setUnit] = kept("budget-unit", "month");
/** Who is named on a decision: the name typed last time (kept on this computer). */
const [who, setWho] = kept("budget-who", "");

/** Funds available against planned and forecast spend, cumulative; short periods as red bars. */
export const FundingChart = (p: { f: Funding; title: string; unit: string; fill?: boolean }) => (
  <ChartBox title={p.title} type="line" fmt="money" size={p.fill ? "fill" : undefined} bare={p.fill} days={p.f.ends} labels={p.f.ends.map(d => label(d, p.unit))} {...statusMark(p.f.buckets, p.f.status_day)}
    datasets={[line("Funds available", p.f.funds, COL.green), line("Planned spend", p.f.planned, COL.blue, [6, 4]), line("Forecast spend", p.f.forecast, COL.orange), bar("Short by", p.f.gap.map(g => (g > 0 ? g : null)), COL.red)]} />
);

export const BudgetView = () => {
  const [d] = createResource(() => [tick(), out()?.tab] as const, () => call<BOut>("budget"));
  const [f] = createResource(() => pane() === "funding" && ([tick(), out()?.tab, unit()] as const), ([, , u]) => call<Funding>("budget_funding", { unit: u }));
  return (
    <Page title="Budget" help="budget" tools={<>
      <Seg value={pane()} set={setPane} options={[["budget", "Budget"], ["changes", t("Changes ({0})", d()?.changes.length ?? 0)], ["funding", "Funding"]]} />
      <button class="btn" onClick={() => changeDialog(d())}>New Change…</button>
      <button class="btn" onClick={() => exportBudget()}>Export…</button>
      <button class="btn" onClick={() => importBudget()}>Import…</button>
    </>}>
      <Show when={d()}>{o => <>
        <div class="kpis">
          <Kpi v={m0(o().authorised)} l="authorised budget (accounts, contingency and reserve)" />
          <Kpi v={m0(o().total.current)} l={t("current budget of {0} accounts", o().accounts)} />
          <Kpi v={m0(o().total.eac)} l="forecast at completion (EAC)" />
          <Kpi v={m0(o().total.var)} l="budget less forecast" bad={o().total.var < 0} good={o().total.var >= 0 && o().total.current > 0} />
          <Kpi v={m0(o().contingency.current)} l="contingency left" bad={o().contingency.current < 0} />
          <Kpi v={`${o().counts[1]}`} l="changes waiting for a decision" />
        </div>
        <Show when={pane() === "budget"}><Accounts o={o()} /></Show>
        <Show when={pane() === "changes"}><Changes o={o()} /></Show>
        <Show when={pane() === "funding"}><Show when={f()} fallback={<p class="muted">{tx("Working out the funding…")}</p>}>{x => <FundingPane f={x()} />}</Show></Show>
      </>}</Show>
    </Page>
  );
};

/** A money cell typed in place (Enter or leaving the cell sets it). */
const Amount = (p: { value: number; set: (v: number) => void; title?: string }) => (
  <input class="bnum" value={p.value ? String(p.value) : ""} placeholder="0" title={p.title ? tx(p.title) : undefined}
    onKeyDown={e => { if (e.key === "Enter") e.currentTarget.blur(); }}
    onChange={e => { const v = Number(e.currentTarget.value.replace(/[, ]/g, "") || 0); if (!Number.isFinite(v) || v < 0) { toast("An original budget is an amount of 0 or more."); e.currentTarget.value = String(p.value || ""); return; } if (v !== p.value) p.set(v); }} />
);

const Accounts = (p: { o: BOut }) => {
  const setOrig = (r: BRow, v: number) => act({ BudgetSet: { set: [{ task: r.uid, original: v, code: r.code }], remove: [] } });
  const setCode = (r: BRow, code: string) => act({ BudgetSet: { set: [{ task: r.uid, original: r.own_original, code }], remove: [] } });
  const add = (uids: number[]) => uids.length && act({ BudgetSet: { set: uids.map(task => ({ task, original: 0 })), remove: [] } });
  const remove = async (r: BRow) => { if (await askYes("Remove account", t("Remove the account {0}? Its tasks' cost goes to the account above it, or to Unallocated.", r.name), "Remove")) act({ BudgetSet: { set: [], remove: [r.uid] } }); };
  const cells = (r: BRow, edit: boolean) => <>
    <td class="r">{edit && !p.o.locked ? <Amount value={r.own_original} set={v => setOrig(r, v)} title="This account's own original budget (the accounts under it add to it)" /> : m$(r.original)}</td>
    <td class="r">{r.approved ? m$(r.approved) : ""}</td><td class="r"><b>{m$(r.current)}</b></td><td class="r muted">{r.pending ? m$(r.pending) : ""}</td>
    <td class="r">{m$(r.bac)}</td><td class="r">{m$(r.eac)}</td><td class="r">{m$(r.ac)}</td><td class="r">{p.o.committed_from ? m$(r.committed) : "–"}</td>
    <td class="r bvar" classList={{ bad: r.key === "bad", warn: r.key === "warn", good: r.key === "ok" }}>{m$(r.var)}</td><td class="r bvar" classList={{ bad: r.var_bl < 0 }}>{m$(r.var_bl)}</td>
  </>;
  return <>
    <div class="inline bacts">
      <Show when={p.o.free.length}><select class="badd" value="" onChange={e => { const v = +e.currentTarget.value; e.currentTarget.value = ""; if (v) add([v]); }} title={tx("Make a WBS item a cost account")}>
        <option value="">{tx("Add account…")}</option><For each={p.o.free}>{x => <option value={x[0]}>{"\u00a0".repeat(x[4] * 3)}{x[1]} {x[2]} {x[3]}</option>}</For></select></Show>
      <button class="btn sm" disabled={!sel().length} title={tx("Make the tasks selected in the task sheet cost accounts")} onClick={() => add(sel())}>Add Selected</button>
      <Show when={!p.o.accounts && p.o.free.some(x => x[4] === 0)}><button class="btn sm" onClick={() => add(p.o.free.filter(x => x[4] === 0).map(x => x[0]))}>Add Top-level WBS</button></Show>
      <Show when={p.o.locked}><span class="muted">🔒 {tx("Original budgets are fixed: a change is approved. The budget moves by changes from now on.")}</span></Show>
    </div>
    <div class="pinscroll"><table class="tbl budget">
      <thead><tr><th>WBS</th><th>Account</th><th>Code</th><th class="r">Original</th><th class="r">Approved changes</th><th class="r">Current budget</th><th class="r" title={tx("Submitted changes waiting for a decision")}>Pending</th>
        <th class="r" title={tx("Baseline cost (BAC)")}>Baseline</th><th class="r" title={tx("Estimate at completion: actual cost + remaining work at the cost performance so far")}>Forecast (EAC)</th><th class="r">Actual</th><th class="r" title={tx("Orders placed in the Procurement Register (switched on), by the task they are for")}>Committed</th><th class="r">Budget − EAC</th><th class="r">Budget − baseline</th><th /></tr></thead>
      <tbody>
        <Show when={p.o.rows.length} fallback={<tr><td colspan="14" class="empty">{tx("No accounts yet: add the WBS items that carry a budget (Add account, Add Selected), then type their original budget.")}</td></tr>}>
          <For each={p.o.rows}>{r => <tr classList={{ sum: !r.own, gone: r.gone }}>
            <td class="muted">{r.wbs}</td><td style={{ "padding-left": `${6 + r.level * 14}px` }} title={r.gone ? tx("The WBS item was deleted: move its budget to another account with a transfer") : undefined}>{r.id ? <span class="muted">{r.id} </span> : ""}{r.name}</td>
            <td>{r.own ? <input class="bcode" value={r.code} placeholder="—" onChange={e => setCode(r, e.currentTarget.value)} /> : ""}</td>
            {cells(r, r.own && !r.gone)}<td>{r.own ? <button class="x" title={tx("Remove account")} onClick={() => remove(r)}>×</button> : ""}</td></tr>}</For>
        </Show>
        <Show when={p.o.unallocated.eac || p.o.unallocated.bac || p.o.unallocated.committed}><tr class="sum"><td /><td>{tx(p.o.unallocated.name)}</td><td />{cells(p.o.unallocated, false)}<td /></tr></Show>
        <For each={[p.o.contingency, p.o.reserve]}>{r => <tr class="bline"><td /><td>{tx(r.name)}</td><td><input class="bcode" value={r.code} placeholder="—" onChange={e => setCode(r, e.currentTarget.value)} /></td>{cells(r, true)}<td /></tr>}</For>
        <tr class="tot"><td /><td>{tx("Total of the accounts")}</td><td />{cells(p.o.total, false)}<td /></tr>
      </tbody></table></div>
    <p class="muted">{t("Authorised budget {0}: the accounts, contingency and management reserve. Only approved changes move the current budget; draw contingency or reserve down with a transfer (New Change).", m$(p.o.authorised))}</p>
  </>;
};

const Changes = (p: { o: BOut }) => {
  const step = async (c: CRow, status: string) => {
    if (status === "Approved" || status === "Rejected") {
      const by = await askWho(status === "Approved" ? t("Approve {0}", c.number) : t("Reject {0}", c.number), status === "Approved"
        ? t("{0}: {1} {2}. Approved changes move the current budget and can never be changed again; a correction is a new change.", c.number, m$(c.amount), c.from ? t("from {0} to {1}", tx(c.from_name), tx(c.to_name)) : t("on {0}", tx(c.to_name)))
        : t("{0} stays in the log as rejected and can never be changed again.", c.number), status === "Approved" ? "Approve" : "Reject");
      if (by === null) return;
      return act({ BudgetStatus: { id: c.id, status, by, on: today() } });
    }
    act({ BudgetStatus: { id: c.id, status, by: who(), on: today() } });
  };
  const del = async (c: CRow) => { if (await askYes("Delete change", t("Delete the draft {0}?", c.number), "Delete")) act({ BudgetDelete: { id: c.id } }); };
  return <div class="pinscroll"><table class="tbl bchg">
    <thead><tr><th>Change</th><th>Date</th><th>Title</th><th>From</th><th>To</th><th class="r">Amount</th><th>Status</th><th>Decided</th><th class="r" title={tx("The account's current budget after this approved change")}>Budget after</th><th /></tr></thead>
    <tbody><Show when={p.o.changes.length} fallback={<tr><td colspan="10" class="empty">{tx("No budget changes yet. New Change raises one as a Draft.")}</td></tr>}>
      <For each={[...p.o.changes].reverse()}>{c => <tr>
        <td class="nowrap"><b>{c.number}</b></td><td class="nowrap">{c.date ? fmtDate(Math.round(Date.parse(c.date + "T00:00Z") / 864e5)) : ""}</td>
        <td title={c.reason || undefined}>{c.title}{c.reason ? <div class="muted">{c.reason}</div> : ""}</td><td>{tx(c.from_name)}</td><td>{tx(c.to_name)}</td>
        <td class="r nowrap">{m$(c.amount)}</td><td><span class={`st ${ST[c.status] ?? ""}`}>{tx(c.status)}</span></td>
        <td class="nowrap muted">{c.decided ? `${fmtDate(Math.round(Date.parse(c.decided + "T00:00Z") / 864e5))}${c.decided_by ? " · " + c.decided_by : ""}` : ""}</td>
        <td class="r nowrap muted">{c.after_to !== null ? m$(c.after_to) : ""}</td>
        <td class="nowrap bact">
          <Show when={c.status === "Draft" || c.status === "Submitted"}><button class="btn sm" onClick={() => changeDialog(p.o, c)}>Edit</button></Show>
          <Show when={c.status === "Draft"}><button class="btn sm" onClick={() => step(c, "Submitted")}>Submit</button><button class="btn sm" onClick={() => del(c)}>Delete</button></Show>
          <Show when={c.status === "Submitted"}><button class="btn sm" onClick={() => step(c, "Draft")}>Back to Draft</button></Show>
          <Show when={c.status === "Draft" || c.status === "Submitted"}><button class="btn sm pri" onClick={() => step(c, "Approved")}>Approve…</button><button class="btn sm" onClick={() => step(c, "Rejected")}>Reject…</button></Show>
        </td></tr>}</For></Show></tbody></table></div>;
};

/** Asks before a decision, with who decides; null when cancelled. */
const askWho = (title: string, text: string, okText: string) => new Promise<string | null>(res => openDialog(() => {
  const [by, setBy] = createSignal(who());
  let done = false;
  onCleanup(() => { if (!done) res(null); });
  return <Dialog title={title} help="budget" okText={okText} ok={() => { done = true; setWho(by()); res(by()); }}>
    <p>{text}</p><div class="form"><Row label="Decided by"><Text value={by()} set={setBy} placeholder="Name" /></Row></div>
  </Dialog>;
}));

/** New Change or Edit: an increase or decrease of one account, or a transfer (contingency and reserve draw-downs too). Always saved as a Draft when new. */
export const changeDialog = (o?: BOut, c?: CRow) => openDialog(() => {
  const lines = (): [string, string][] => [[String(CONT), tx("Contingency")], [String(RES), tx("Management reserve")],
    ...(o?.rows ?? []).filter(r => r.own).map(r => [String(r.uid), `${r.wbs} ${r.id} ${r.name}`.trim()] as [string, string]),
    ...(o?.free ?? []).map(x => [String(x[0]), `${x[1]} ${x[2]} ${x[3]}`.trim()] as [string, string])];
  const [kind, setKind] = createSignal(c?.from ? "transfer" : "change");
  const [num, setNum] = createSignal(c?.number ?? ""), [date, setDate] = createSignal(c?.date ?? today()), [title, setTitle] = createSignal(c?.title ?? ""), [reason, setReason] = createSignal(c?.reason ?? "");
  const [from, setFrom] = createSignal(String(c?.from || CONT)), [to, setTo] = createSignal(String(c?.to || (o?.rows.find(r => r.own)?.uid ?? ""))), [amount, setAmount] = createSignal(c ? String(c.amount) : "");
  const [by, setBy] = createSignal(c?.by ?? who()), [vo, setVo] = createSignal(String(c?.variation ?? 0)), [link, setLink] = createSignal(!!c?.tasks?.length);
  const vos = (): [string, string][] => [["0", tx("None")], ...(P().contract?.variations ?? []).map(v => [String(v.id), `${v.no} ${v.desc ?? ""}`.trim()] as [string, string])];
  const ok = async () => {
    const a = Number(amount().replace(/[, ]/g, ""));
    if (!title().trim()) { toast("Give the change a title."); return false; }
    if (!Number.isFinite(a) || !a) { toast("A budget change needs an amount."); return false; }
    if (by().trim()) setWho(by().trim());
    const ch: BChange = { id: c?.id ?? 0, number: num(), date: date() || null, title: title(), reason: reason(), from: kind() === "transfer" ? +from() : 0, to: +to(), amount: a, status: c?.status ?? "Draft", by: by(), log: c?.log ?? [], tasks: link() ? (c?.tasks?.length ? c.tasks : sel()) : [], variation: +vo() };
    if (!(await act({ BudgetChange: ch }))) return false;
    toast(c ? t("{0} saved.", c.number) : "Budget change added as a Draft: submit it, then approve it.", true);
  };
  return <Dialog title={c ? t("Edit {0}", c.number) : "New Budget Change"} help="budget" ok={ok} okText={c ? "Save" : "Add as Draft"}>
    <div class="form">
      <Row label="Kind"><Seg options={[["change", "Increase or decrease"], ["transfer", "Transfer between accounts"]]} value={kind()} set={setKind} /></Row>
      <Row label="Number"><Text value={num()} set={setNum} placeholder={tx("BC-001 when empty")} /></Row>
      <Row label="Date"><Text type="date" value={date()} set={setDate} /></Row>
      <Row label="Title"><Text value={title()} set={setTitle} /></Row>
      <Row label="Reason"><Text value={reason()} set={setReason} /></Row>
      <Show when={kind() === "transfer"}><Row label="From"><Pick value={from()} set={setFrom} options={lines()} /></Row></Show>
      <Row label={kind() === "transfer" ? "To" : "Account"}><Pick value={to()} set={setTo} options={lines()} /></Row>
      <Row label="Amount"><Text value={amount()} set={setAmount} placeholder={kind() === "transfer" ? tx("A positive amount") : tx("+ to increase, − to decrease")} /></Row>
      <Row label="Raised by"><Text value={by()} set={setBy} /></Row>
      <Show when={(P().contract?.variations ?? []).length}><Row label="Variation"><Pick value={vo()} set={setVo} options={vos()} /></Row></Show>
      <Row label=""><Check label={c?.tasks?.length ? t("Linked to {0} tasks", c.tasks.length) : t("Link the {0} tasks selected in the task sheet", sel().length)} value={link()} set={setLink} disabled={!c?.tasks?.length && !sel().length} /></Row>
    </div>
    <p class="muted">{tx("A new change is a Draft. Submit it, then Approve: only approved changes move the current budget. Approved and rejected changes stay in the log as they are; a correction is a new change.")}</p>
  </Dialog>;
});

const FundingPane = (p: { f: Funding }) => {
  const short = () => p.f.first_short !== null;
  return <>
    <div class="inline"><Seg value={unit()} set={setUnit} options={[["week", "Weeks"], ["month", "Months"]]} /><button class="btn" onClick={() => fundDialog(p.f.sources)}>Add Source…</button>
      <Show when={p.f.sources.length}>{<span class={`st ${short() ? "bad" : "good"}`}>{short() ? t("Short in {0} periods from {1}, by up to {2}", p.f.periods_short, fmtDate(p.f.first_short!), m0(p.f.max_gap)) : tx("Funds cover the forecast spend in every period")}</span>}</Show></div>
    <Show when={p.f.sources.length} fallback={<p class="empty">{tx("No funding sources yet. Add Source: its name and the amounts available from each date; each period is then checked against the planned and forecast spend.")}</p>}>
      <FundingChart f={p.f} title="Funding vs spend" unit={p.f.unit} />
      <table class="tbl"><thead><tr><th>Source</th><th>Available</th><th class="r">Total</th><th /></tr></thead><tbody>
        <For each={p.f.sources}>{(s, k) => <tr><td><b>{s.name}</b>{s.note ? <div class="muted">{s.note}</div> : ""}</td><td>{s.tranches.map(x => `${m0(x.amount)} ${tx("from")} ${x.from ? fmtDate(Math.round(Date.parse(x.from + "T00:00Z") / 864e5)) : "–"}`).join(" · ")}</td>
          <td class="r">{m$(p.f.source_totals[k()] ?? 0)}</td><td class="nowrap"><button class="btn sm" onClick={() => fundDialog(p.f.sources, s)}>Edit</button><button class="x" title={tx("Remove source")} onClick={async () => { if (await askYes("Remove funding source", t("Remove {0}?", s.name), "Remove")) act({ Funding: { funds: p.f.sources.filter(x => x.id !== s.id) } }); }}>×</button></td></tr>}</For>
        <tr class="tot"><td>{tx("Total")}</td><td /><td class="r">{m$(p.f.total_funds)}</td><td /></tr></tbody></table>
      <div class="pinscroll"><table class="tbl fper"><thead><tr><th>Period ending</th><th class="r">Funds available</th><th class="r">Planned spend</th><th class="r">Forecast spend</th><th class="r">Short by</th></tr></thead><tbody>
        <For each={p.f.ends}>{(e, j) => <tr classList={{ short: p.f.short[j()] }}><td>{fmtDate(e)}</td><td class="r">{m0(p.f.funds[j()])}</td><td class="r">{m0(p.f.planned[j()])}</td><td class="r">{m0(p.f.forecast[j()])}</td><td class="r bvar bad">{p.f.short[j()] ? m0(p.f.gap[j()]) : ""}</td></tr>}</For>
      </tbody></table></div>
    </Show>
  </>;
};

/** Add or edit a funding source: name, note and the amounts available from each date. */
const fundDialog = (all: Fund[], f?: Fund) => openDialog(() => {
  const [name, setName] = createSignal(f?.name ?? ""), [note, setNote] = createSignal(f?.note ?? "");
  const [tr, setTr] = createSignal<{ from: string; amount: string }[]>(f?.tranches.map(x => ({ from: x.from ?? "", amount: String(x.amount) })) ?? [{ from: today(), amount: "" }]);
  const put = (k: number, v: Partial<{ from: string; amount: string }>) => setTr(tr().map((x, i) => (i === k ? { ...x, ...v } : x)));
  const ok = async () => {
    if (!name().trim()) { toast("A funding source needs a name."); return false; }
    const tranches = tr().filter(x => x.amount.trim()).map(x => ({ from: x.from || null, amount: Number(x.amount.replace(/[, ]/g, "")) }));
    if (tranches.some(x => !Number.isFinite(x.amount) || !x.from)) { toast("Each amount of a funding source needs a date it is available from."); return false; }
    const me: Fund = { id: f?.id ?? 0, name: name().trim(), note: note(), tranches };
    return act({ Funding: { funds: f ? all.map(x => (x.id === f.id ? me : x)) : [...all, me] } }).then(r => r || false);
  };
  return <Dialog title={f ? t("Edit {0}", f.name) : "Add Funding Source"} help="budget" ok={ok}>
    <div class="form"><Row label="Name"><Text value={name()} set={setName} placeholder={tx("Owner equity, bank loan, grant…")} /></Row><Row label="Note"><Text value={note()} set={setNote} /></Row></div>
    <table class="tbl"><thead><tr><th>Available from</th><th class="r">Amount</th><th /></tr></thead><tbody>
      <For each={tr()}>{(x, k) => <tr><td><input type="date" value={x.from} onChange={e => put(k(), { from: e.currentTarget.value })} /></td><td class="r"><input class="bnum" value={x.amount} onChange={e => put(k(), { amount: e.currentTarget.value })} /></td>
        <td><button class="x" onClick={() => setTr(tr().filter((_, i) => i !== k()))}>×</button></td></tr>}</For></tbody></table>
    <button class="btn sm" onClick={() => setTr([...tr(), { from: "", amount: "" }])}>Add Amount</button>
  </Dialog>;
});

/** Export the accounts and the change log (a workbook holds both; CSV holds the one chosen). */
export const exportBudget = () => openDialog(() => {
  const [what, setWhat] = createSignal(pane() === "changes" ? "changes" : "accounts");
  const ok = async () => { const f = await call<string | null>("budget_export", { what: what() }); if (f) toast(t("Saved {0}", f), true); };
  return <Dialog title="Export Budget" help="budget" ok={ok} okText="Export">
    <div class="form"><Row label="For CSV"><Seg options={[["accounts", "The accounts"], ["changes", "The change log"]]} value={what()} set={setWhat} /></Row></div>
    <p class="muted">{tx("A workbook (.xlsx, .ods) holds two sheets: the accounts as the view shows them and the change log. CSV holds one. The Original budget column holds each account's own figure, so the sheet can be filled in and imported back.")}</p>
  </Dialog>;
});

type Import = { set: { task: number; original: number; code?: string }[]; changes: [string, number, number][]; lines: number; same: number; total: number; unknown: string[]; problems: string[] };

/** Import original budgets by account: a preview of what changes; nothing is set without OK. */
export const importBudget = async () => {
  const r = await call<[string, Import] | null>("budget_import", {});
  if (!r) return;
  const [file, im] = r;
  openDialog(() => {
    const ok = async () => {
      if (!im.set.length) { toast("Nothing to change."); return false; }
      if (!(await act({ BudgetSet: { set: im.set, remove: [] } }))) return false;
      toast(t("Original budgets set for {0} accounts from {1}. Undo (Ctrl+Z) takes it back.", im.set.length, file), true);
    };
    const list = (h: string, v: string[]) => <Show when={v.length}><div class="warnbox"><b>{tx(h)} ({v.length})</b> {v.slice(0, 30).join("; ")}</div></Show>;
    return <Dialog title="Import Budget" help="budget" wide ok={ok} okText="Set Budgets">
      <p>{t("{0}: {1} lines, {2} in all; {3} accounts as they are.", file, im.lines, m$(im.total), im.same)}</p>
      <Show when={im.changes.length} fallback={<p class="empty">{tx("Every account already has these budgets.")}</p>}>
        <div class="pinscroll"><table class="tbl"><thead><tr><th>Account</th><th class="r">Original now</th><th class="r">From the sheet</th></tr></thead>
          <tbody><For each={im.changes}>{x => <tr class="chg"><td>{tx(x[0])}</td><td class="r">{m$(x[1])}</td><td class="r"><b>{m$(x[2])}</b></td></tr>}</For></tbody></table></div>
      </Show>
      {list("Not found in the plan (left out)", im.unknown)}{list("Not used", im.problems)}
      <p class="muted">{tx("Accounts are found by Activity ID, then WBS number, then a name only one task has; Contingency and Management reserve by name. A blank amount is left as it is. One Undo step.")}</p>
    </Dialog>;
  });
};
