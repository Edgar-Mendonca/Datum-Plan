// Health, Safety and Environment (HSE), a module: a monthly log of the safety pyramid and the man-hours
// worked. The engine works out every figure (crates/core/src/hse.rs): man-hours left empty are the plan's
// earned man-hours, LTIFR and TRIR per 1,000,000 (or 200,000) hours and over twelve rolling months, days
// and man-hours since the last lost time injury, the pyramid's ratios and, in a master, each plan's share.
import { For, Show, createResource, createSignal } from "solid-js";
import { Hse, HseMonth, HseOut } from "./api";
import { act, call, P, tick, toast, setView } from "./store";
import { Page } from "./views";
import { Seg } from "./ui";
import { ChartBox, bar, line, COL } from "./charts";
import { hasModule, modules } from "./contract";

export const HSE_NAME = "Health, Safety and Environment (HSE)";
/** The levels' colours, from the top (fatality, dark red) to the base (unsafe acts, green). */
export const HSE_COL = ["#7F1D1D", "#C0392B", "#E07B24", "#D4A017", "#2F6FCF", "#2E9D57"];
export const openHse = () => (hasModule("hse") ? setView("hse") : (toast(`${HSE_NAME} is a module: tick it in Project › Modules.`), modules()));
export const hseData = () => call<HseOut>("hse");
const MON = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** "2026-11" as "Nov 2026"; the month holding the status date says how far it goes. */
export const monthName = (m: string, to?: string | null) => {
  const [y, mo] = m.split("-");
  const t = to ? ` (to ${to.slice(8, 10)} ${MON[+to.slice(5, 7) - 1]})` : "";
  return `${MON[+mo - 1] ?? mo} ${y}${t}`;
};
const ratio = (r: number | null | undefined) => (r === null || r === undefined ? "" : `1 : ${r % 1 ? r.toFixed(1) : r}`);

/** The pyramid as a picture of its own (fixed colours, on white), for Copy and PNG. */
const pyramidSvg = (h: HseOut, latest: boolean, title: string) => {
  const W = 960, top = 64, PW = 560, n = 6, sh = 62, H = top + n * sh + 24, v = latest ? h.latest : h.totals;
  const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
  let s = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" font-family="IBM Plex Sans, Segoe UI, Arial, sans-serif"><rect width="${W}" height="${H}" fill="#fff"/>`;
  s += `<text x="24" y="34" font-size="20" font-weight="700" fill="#1F3864">${esc(title)}</text>`;
  h.levels.forEach((l, k) => {
    const w = 90 + ((PW - 90) * k) / (n - 1), x = 24 + (PW - w) / 2, y = top + k * sh;
    s += `<rect x="${x}" y="${y + 1}" width="${w}" height="${sh - 4}" fill="${HSE_COL[k]}"/>`;
    s += `<text x="${24 + PW / 2}" y="${y + sh / 2 + 7}" text-anchor="middle" fill="#fff" font-weight="700" font-size="21">${v[k].toLocaleString()}</text>`;
    s += `<line x1="${x + w}" x2="${24 + PW + 14}" y1="${y + sh / 2}" y2="${y + sh / 2}" stroke="#B0B7C3" stroke-dasharray="2 3"/>`;
    s += `<text x="${24 + PW + 22}" y="${y + sh / 2 + 6}" font-size="17" fill="#1F2937">${esc(l)}${!latest && h.ratios[k] ? `  <tspan fill="#6B7280" font-size="14">${ratio(h.ratios[k])}</tspan>` : ""}</text>`;
  });
  return s + "</svg>";
};
const pyramidCanvas = (svg: string) => new Promise<HTMLCanvasElement | null>(ok => {
  const img = new Image(), scale = 3;
  img.onload = () => { const cv = document.createElement("canvas"); cv.width = img.width * scale; cv.height = img.height * scale; const c = cv.getContext("2d")!; c.scale(scale, scale); c.drawImage(img, 0, 0); ok(cv); };
  img.onerror = () => ok(null);
  img.src = `data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(svg)))}`;
});

/** The pyramid: one square step per level, the widest at the base, each with its count and, for the
 *  whole log, its ratio to lost time injuries. */
export const Pyramid = (p: { h: HseOut; latest?: boolean }) => {
  const W = 500, H = 300, n = 6, sh = H / n;
  const v = () => (p.latest ? p.h.latest : p.h.totals);
  return (
    <svg class="hsepyr" viewBox={`0 0 ${W + 400} ${H}`} role="img" aria-label="HSE pyramid">
      <For each={p.h.levels}>{(l, k) => {
        const w = () => 90 + ((W - 90) * k()) / (n - 1), x = () => (W - w()) / 2, y = () => k() * sh;
        return <g>
          <rect x={x()} y={y() + 1} width={w()} height={sh - 3} fill={HSE_COL[k()]} />
          <text x={W / 2} y={y() + sh / 2 + 6} text-anchor="middle" fill="#fff" font-weight="700" font-size="22">{v()[k()].toLocaleString()}</text>
          <line x1={x() + w()} x2={W + 14} y1={y() + sh / 2} y2={y() + sh / 2} stroke="var(--line3)" stroke-dasharray="2 3" />
          <text x={W + 20} y={y() + sh / 2 + 6} font-size="19" fill="var(--text)">{l}<Show when={!p.latest && !!p.h.ratios[k()]}><tspan class="hseratio" dx="10" font-size="16">{ratio(p.h.ratios[k()])}</tspan></Show></text>
        </g>;
      }}</For>
    </svg>
  );
};
/** The pyramid in a box with Copy and PNG, like the charts. */
export const PyramidBox = (p: { h: HseOut; latest?: boolean; title: string }) => {
  const pic = () => pyramidCanvas(pyramidSvg(p.h, !!p.latest, p.title));
  const copy = async () => { const cv = await pic(); if (cv) (await import("./picture")).copyCanvas(cv, p.title, 16); };
  const png = async () => {
    const cv = await pic(); if (!cv) return;
    const path = await call<string | null>("save_file", { name: `${p.title.replace(/[\\/:*?"<>|]/g, "-")}.png`, data: (await import("./picture")).pngAt(cv, 16) });
    if (path) toast(`Saved ${path}`, true);
  };
  return (
    <div class="chartbox hsebox"><header><h3>{p.title}</h3>
      <button onClick={copy} title="Copy the pyramid as a picture, to paste into a document, slides or a workbook">Copy</button><button onClick={png} title="Save as PNG">PNG</button></header>
      <Pyramid h={p.h} latest={p.latest} /></div>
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
  const num = (v: string) => (v.trim() === "" ? null : Math.max(0, +v.replace(",", ".") || 0));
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
  const book = async () => { const path = await call<string | null>("export_hse"); if (path) toast(`Saved ${path}: the Summary with the pyramid, the Monthly log with its chart${h()?.packages.length ? " and By package" : ""}.`, true); };
  const f2 = (v: number) => (v ? v.toFixed(2) : "0");
  const per = () => ((h()?.base ?? 1e6) >= 1e6 ? "1,000,000" : "200,000");
  /** Against a target: green when at or under it, red when over; no colour without a target. */
  const vs = (v: number, t: number | null | undefined) => (t === null || t === undefined ? {} : { good: v <= t, bad: v > t });
  const labels = () => h()!.rows.map(r => monthName(r.month, r.to_date));
  const quiet = () => h()!.totals.every(c => c === 0);
  return (
    <Page title={HSE_NAME} help="hse" tools={<>
      <Seg options={[["all", "Whole log"], ["latest", "Latest month"]]} value={scope()} set={setScope} />
      <label class="muted hseopt">Rates per <select value={String(log().base || 1000000)} onChange={e => save({ base: +e.currentTarget.value === 1000000 ? 0 : +e.currentTarget.value })}><option value="1000000">1,000,000 h</option><option value="200000">200,000 h</option></select></label>
      <label class="muted hseopt" title="Targets for the rates, at the same base: the figures turn green at or under them, red over them. Empty: no target.">Targets LTIFR <input class="tgt" type="number" min="0" step="0.01" value={log().target_ltifr ?? ""} onChange={e => save({ target_ltifr: num(e.currentTarget.value) })} /> TRIR <input class="tgt" type="number" min="0" step="0.01" value={log().target_trir ?? ""} onChange={e => save({ target_trir: num(e.currentTarget.value) })} /></label>
      <label class="muted hseopt" title="The date of the last lost time injury; empty: the end of the last month that logged one">Last LTI <input type="date" value={log().last_lti ?? ""} onChange={e => save({ last_lti: e.currentTarget.value || null })} /></label>
      <button class="btn" onClick={book} title="Save as a workbook: the Summary with the pyramid, and the Monthly log with its chart">Workbook</button>
    </>}>
      <Show when={h()}>{x => <>
        <div class="kpis">
          <div class="kpi"><div class="v">{Math.round(x().hours).toLocaleString()}</div><div class="l">man-hours worked</div></div>
          <div class="kpi" classList={vs(x().ltifr, x().target_ltifr)}><div class="v">{f2(x().ltifr)}</div><div class="l">LTIFR per {per()} h{x().target_ltifr !== null ? ` · target ${x().target_ltifr}` : ""}</div></div>
          <div class="kpi" classList={vs(x().trir, x().target_trir)}><div class="v">{f2(x().trir)}</div><div class="l">TRIR per {per()} h{x().target_trir !== null ? ` · target ${x().target_trir}` : ""}</div></div>
          <div class="kpi"><div class="v">{x().days_since_lti ?? "–"}</div><div class="l">{x().days_since_lti === null ? "no LTI logged" : "days without LTI"}</div></div>
          <div class="kpi"><div class="v">{Math.round(x().hours_since_lti).toLocaleString()}</div><div class="l">safe man-hours since the last LTI</div></div>
        </div>
        <div class="hsegrid">
          <PyramidBox h={x()} latest={scope() === "latest"} title={`HSE pyramid · ${scope() === "latest" ? (x().latest_month ? monthName(x().latest_month, x().rows.find(r => r.month === x().latest_month)?.to_date) : "latest month") : "whole log"}`} />
          <Show when={!quiet()} fallback={
            <ChartBox title="Man-hours per month · no incidents logged" type="bar" fmt="num" y="Man-hours" labels={labels()}
              datasets={[bar("Man-hours", x().rows.map(r => (r.to_date ? null : r.hours)), COL.sky, "h"), bar("Man-hours, month so far", x().rows.map(r => (r.to_date ? r.hours : null)), "#C9DDF2", "h")]} />}>
            <ChartBox title="Incidents and man-hours per month" type="bar" stacked fmt="num" y="Count" y2="Man-hours" ends={false} labels={labels()}
              datasets={[...x().levels.map((l, k) => bar(l, x().rows.map(r => r.counts[k]), HSE_COL[k], "c")), { ...line("Man-hours", x().rows.map(r => r.hours), COL.black), yAxisID: "y2" }]} />
          </Show>
        </div>
        <Show when={x().rows.length > 1}>
          <ChartBox title={`LTIFR and TRIR over twelve rolling months (per ${per()} h)`} type="line" fmt="num" y="Rate" labels={labels()} ends={false}
            datasets={[line("LTIFR, 12 months", x().rows.map(r => +r.ltifr12.toFixed(2)), HSE_COL[1]), line("TRIR, 12 months", x().rows.map(r => +r.trir12.toFixed(2)), HSE_COL[2]),
              ...(x().target_ltifr !== null ? [line("LTIFR target", x().rows.map(() => x().target_ltifr!), HSE_COL[1], [6, 4])] : []), ...(x().target_trir !== null ? [line("TRIR target", x().rows.map(() => x().target_trir!), HSE_COL[2], [6, 4])] : [])]} />
        </Show>
        <Show when={x().packages.length}>
          <div class="panel"><h2>By plan</h2>
            <table class="tbl hsepk"><thead><tr><th>Plan</th><th class="r">Man-hours</th><For each={x().levels}>{(l, k) => <th class="r"><i class="hsedot" style={{ background: HSE_COL[k()] }} />{l}</th>}</For><th class="r">Recordable</th></tr></thead>
              <tbody><For each={x().packages}>{p => <tr><td>{p.name}</td><td class="r">{Math.round(p.hours).toLocaleString()}</td><For each={p.counts}>{c => <td class="r">{c}</td>}</For><td class="r">{p.recordable}</td></tr>}</For></tbody></table>
          </div>
        </Show>
        <div class="panel"><h2>Monthly log</h2>
          <p class="muted">Type the man-hours and counts of each month, or paste rows from a workbook (month, man-hours, then the six levels from fatalities down). Empty man-hours are the plan's earned man-hours (shown in grey). The month holding the status date counts its hours so far.{x().sources.length ? ` Also added: the logs of ${x().sources.join(", ")}.` : ""}</p>
          <div class="dscroll" onPaste={paste}><table class="tbl hselog"><thead><tr><th>Month</th><th class="r">Man-hours</th><For each={x().levels}>{(l, k) => <th class="r" title={l}><i class="hsedot" style={{ background: HSE_COL[k()] }} />{l}</th>}</For><th class="r">Recordable</th><th /></tr></thead>
            <tbody><For each={x().rows}>{r => <tr classList={{ part: !!r.to_date }}>
              <td>{monthName(r.month, r.to_date)}</td>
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
