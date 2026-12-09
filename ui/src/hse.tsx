// HSE (a module): a monthly log of the safety pyramid and the man-hours worked. The engine works out
// every figure (crates/core/src/hse.rs): man-hours left empty are the plan's earned man-hours, LTIFR
// and TRIR per 1,000,000 (or 200,000) hours, and days and man-hours since the last lost time injury.
import { For, Show, createResource, createSignal } from "solid-js";
import { Hse, HseMonth, HseOut } from "./api";
import { act, call, P, tick, toast, setView } from "./store";
import { Page } from "./views";
import { Seg } from "./ui";
import { ChartBox, bar, line, COL } from "./charts";
import { hasModule, modules } from "./contract";

/** The levels' colours, from the top (fatality, dark red) to the base (unsafe acts, green). */
export const HSE_COL = ["#7F1D1D", "#C0392B", "#E07B24", "#D4A017", "#2F6FCF", "#2E9D57"];
export const openHse = () => (hasModule("hse") ? setView("hse") : (toast("HSE is a module: tick it in Project › Modules."), modules()));
export const hseData = () => call<HseOut>("hse");

/** The pyramid: one square step per level, the widest at the base, each with its count. */
export const Pyramid = (p: { h: HseOut; latest?: boolean }) => {
  const W = 560, H = 300, n = 6, sh = H / n;
  const v = () => (p.latest ? p.h.latest : p.h.totals);
  return (
    <svg class="hsepyr" viewBox={`0 0 ${W + 320} ${H}`} role="img" aria-label="HSE pyramid">
      <For each={p.h.levels}>{(l, k) => {
        const w = () => 90 + ((W - 90) * k()) / (n - 1), x = () => (W - w()) / 2, y = () => k() * sh;
        return <g>
          <rect x={x()} y={y() + 1} width={w()} height={sh - 3} fill={HSE_COL[k()]} />
          <text x={W / 2} y={y() + sh / 2 + 6} text-anchor="middle" fill="#fff" font-weight="700" font-size="19">{v()[k()].toLocaleString()}</text>
          <line x1={x() + w()} x2={W + 14} y1={y() + sh / 2} y2={y() + sh / 2} stroke="var(--line3)" stroke-dasharray="2 3" />
          <text x={W + 20} y={y() + sh / 2 + 5} font-size="16" fill="var(--text)">{l}</text>
        </g>;
      }}</For>
    </svg>
  );
};

const [scope, setScope] = createSignal("all");
export const HseView = () => {
  const [h] = createResource(() => tick(), hseData);
  const log = (): Hse => ({ months: [], ...(P().hse ?? {}) });
  const save = (x: Partial<Hse>) => act({ Hse: { h: { ...log(), ...x } } });
  const setMonths = (months: HseMonth[]) => save({ months });
  const row = (m: string): HseMonth => log().months.find(x => x.month === m) ?? { month: m, hours: null, counts: [0, 0, 0, 0, 0, 0] };
  const put = (m: string, f: (r: HseMonth) => HseMonth) => setMonths([...log().months.filter(x => x.month !== m), f(row(m))]);
  const setCount = (m: string, k: number, v: string) => put(m, r => ({ ...r, counts: r.counts.map((c, i) => (i === k ? Math.max(0, Math.round(+v || 0)) : c)) }));
  const setHours = (m: string, v: string) => put(m, r => ({ ...r, hours: v.trim() === "" ? null : Math.max(0, +v.replace(/,/g, "") || 0) }));
  /** The next month after the last row (or this month). */
  const addMonth = () => {
    const ms = (h()?.rows ?? []).map(r => r.month).concat(log().months.map(x => x.month)).sort();
    const last = ms[ms.length - 1], d = last ? new Date(`${last}-01T00:00:00`) : new Date();
    if (last) d.setMonth(d.getMonth() + 1);
    const m = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
    setMonths([...log().months.filter(x => x.month !== m), row(m)]);
  };
  // Rows pasted from a workbook: month, man-hours, then the six levels from the top.
  const paste = (e: ClipboardEvent) => {
    const t = e.clipboardData?.getData("text/plain") ?? "";
    if (!t.includes("\t")) return;
    e.preventDefault();
    const months = [...log().months];
    let n = 0;
    for (const ln of t.split(/\r?\n/)) {
      const c = ln.split("\t").map(x => x.trim());
      const mm = /^(\d{4})[-/.](\d{1,2})/.exec(c[0] ?? "");
      if (!mm) continue;
      const m = `${mm[1]}-${mm[2].padStart(2, "0")}`, hrs = (c[1] ?? "").replace(/,/g, "");
      const r: HseMonth = { month: m, hours: hrs === "" ? null : +hrs || 0, counts: [0, 1, 2, 3, 4, 5].map(k => Math.max(0, Math.round(+(c[2 + k] ?? "") || 0))) };
      const i = months.findIndex(x => x.month === m);
      if (i >= 0) months[i] = r; else months.push(r);
      n++;
    }
    if (n) { setMonths(months); toast(`${n} month${n > 1 ? "s" : ""} pasted into the HSE log.`, true); }
  };
  const book = async () => { const path = await call<string | null>("export_hse"); if (path) toast(`Saved ${path}: the Summary with the pyramid, and the Monthly log with its chart.`, true); };
  const f2 = (v: number) => (v ? v.toFixed(2) : "0");
  const per = () => ((h()?.base ?? 1e6) >= 1e6 ? "1,000,000" : "200,000");
  return (
    <Page title="HSE" help="hse" tools={<>
      <Seg options={[["all", "Whole log"], ["latest", "Latest month"]]} value={scope()} set={setScope} />
      <label class="muted hseopt">Rates per <select value={String(log().base || 1000000)} onChange={e => save({ base: +e.currentTarget.value === 1000000 ? 0 : +e.currentTarget.value })}><option value="1000000">1,000,000 h</option><option value="200000">200,000 h</option></select></label>
      <label class="muted hseopt" title="The date of the last lost time injury; empty: the end of the last month that logged one">Last LTI <input type="date" value={log().last_lti ?? ""} onChange={e => save({ last_lti: e.currentTarget.value || null })} /></label>
      <button class="btn" onClick={book} title="Save as a workbook: the Summary with the pyramid, and the Monthly log with its chart">Workbook</button>
    </>}>
      <Show when={h()}>{x => <>
        <div class="kpis">
          <div class="kpi"><div class="v">{Math.round(x().hours).toLocaleString()}</div><div class="l">man-hours worked</div></div>
          <div class="kpi" classList={{ bad: x().ltifr > 0 }}><div class="v">{f2(x().ltifr)}</div><div class="l">LTIFR per {per()} h</div></div>
          <div class="kpi" classList={{ bad: x().trir > 0 }}><div class="v">{f2(x().trir)}</div><div class="l">TRIR per {per()} h</div></div>
          <div class="kpi"><div class="v">{x().days_since_lti ?? "–"}</div><div class="l">{x().days_since_lti === null ? "no LTI logged" : "days without LTI"}</div></div>
          <div class="kpi"><div class="v">{Math.round(x().hours_since_lti).toLocaleString()}</div><div class="l">safe man-hours since the last LTI</div></div>
        </div>
        <div class="hsegrid">
          <div class="panel"><h2>HSE pyramid · {scope() === "latest" ? (x().latest_month || "latest month") : "whole log"}</h2><Pyramid h={x()} latest={scope() === "latest"} /></div>
          <div class="panel"><ChartBox title="Incidents and man-hours per month" type="bar" stacked fmt="num" y="Count" y2="Man-hours" ends={false} labels={x().rows.map(r => r.month)}
            datasets={[...x().levels.map((l, k) => bar(l, x().rows.map(r => r.counts[k]), HSE_COL[k], "c")), { ...line("Man-hours", x().rows.map(r => r.hours), COL.black), yAxisID: "y2" }]} /></div>
        </div>
        <div class="panel"><h2>Monthly log</h2>
          <p class="muted">Type the man-hours and counts of each month, or paste rows from a workbook (month, man-hours, then the six levels from fatalities down). Empty man-hours are the plan's earned man-hours (shown in grey).{x().sources.length ? ` Also added: the logs of ${x().sources.join(", ")}.` : ""}</p>
          <div class="dscroll" onPaste={paste}><table class="tbl hselog"><thead><tr><th>Month</th><th class="r">Man-hours</th><For each={x().levels}>{(l, k) => <th class="r" title={l}><i class="hsedot" style={{ background: HSE_COL[k()] }} />{l}</th>}</For><th class="r">Recordable</th><th /></tr></thead>
            <tbody><For each={x().rows}>{r => <tr>
              <td>{r.month}</td>
              <td class="r"><input class="num" classList={{ plan: r.typed === null }} value={r.typed === null ? "" : String(r.typed)} placeholder={Math.round(r.hours).toLocaleString()} onChange={e => setHours(r.month, e.currentTarget.value)} /></td>
              <For each={r.counts}>{(c, k) => <td class="r"><input class="num" value={String(row(r.month).counts[k()] ?? 0)} title={`${x().levels[k()]}${x().sources.length ? ` (this plan's log; with the subplans: ${c})` : ""}`} onChange={e => setCount(r.month, k(), e.currentTarget.value)} /></td>}</For>
              <td class="r">{r.recordable}</td>
              <td><Show when={log().months.some(m => m.month === r.month)}><button class="x" title="Clear this month's row" onClick={() => setMonths(log().months.filter(m => m.month !== r.month))}>×</button></Show></td>
            </tr>}</For></tbody></table></div>
          <button class="btn" onClick={addMonth}>+ Add month</button>
        </div>
      </>}</Show>
    </Page>
  );
};
