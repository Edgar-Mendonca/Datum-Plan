// The time-location (linear) view: chainage across, time down. Each task with a Chainage From/To is
// drawn from where it starts at its start to where it ends at its finish (linear.rs): a crew moving
// along the route is a sloped line, work at one place a vertical bar. Double-click to show it in the Gantt chart.
// Locations mode (0.14.16): the line of balance (lob.rs), locations up the side and time along the bottom.
import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import { act, call, out, tick, setSel, setView, kept, sel } from "./store";
import { Page } from "./views";
import { Seg } from "./ui";
import { dayDate, fmtAt, fmtDay } from "./api";
import { t, tx } from "./i18n";

type Item = { uid: number; id: number; code: string; name: string; from: number; to: number; start: number; finish: number; critical: boolean; pct: number };
type Linear = { items: Item[]; lo: number; hi: number; start: number; finish: number; status: number | null; missing: number };
const [unit, setUnit] = kept("lin-unit", "km");
const [scale, setScale] = kept("lin-scale", "8");
/** Chainage (the route) or Locations (the line of balance). */
export const [linMode, setLinMode] = kept("lin-mode", "chain");
const MODES: [string, string][] = [["chain", "Chainage"], ["loc", "Locations"]];
const W = 980, LEFT = 70, TOP = 34;

/** A round step for about `n` ticks across `span`. */
const niceStep = (span: number, n: number) => { const raw = span / n, p = 10 ** Math.floor(Math.log10(raw || 1)); return [1, 2, 5, 10].map(m => m * p).find(s => s >= raw) ?? raw; };

export const LinearView = () => <Show when={linMode() === "loc"} fallback={<ChainageView />}><LobView /></Show>;

const ChainageView = () => {
  const [data] = createResource(() => [tick(), out()?.tab] as const, () => call<Linear>("linear_view", {}));
  const geo = createMemo(() => {
    const d = data(); if (!d || !d.items.length) return null;
    const pad = Math.max((d.hi - d.lo) * 0.04, 0.5), lo = d.lo - pad, hi = d.hi + pad;
    const a = Math.floor(d.start / 1440) - 2, b = Math.ceil(d.finish / 1440) + 3, ppd = +scale();
    const x = (c: number) => LEFT + ((c - lo) / (hi - lo)) * (W - LEFT - 20), y = (t: number) => TOP + (t / 1440 - a) * ppd;
    const step = niceStep(hi - lo, 10), cticks: number[] = [];
    for (let c = Math.ceil(lo / step) * step; c <= hi; c += step) cticks.push(+c.toFixed(6));
    const tticks: { y: number; l: string; major: boolean }[] = [];
    for (let day = a; day <= b; day++) {
      const dt = dayDate(day);
      if (dt.getDate() === 1) tticks.push({ y: y(day * 1440), l: fmtDay(day, "month"), major: true });
      else if (ppd >= 6 && dt.getDay() === 1 && dt.getDate() > 2) tticks.push({ y: y(day * 1440), l: fmtDay(day), major: false });
    }
    return { h: TOP + (b - a) * ppd + 20, x, y, cticks, tticks };
  });
  const open = (uid: number) => { setSel([uid]); setView("gantt"); };
  return (
    <Page title="Time-Location" help="network" tools={<>
      <Seg value={linMode()} set={setLinMode} options={MODES} />
      <label class="muted">Unit <input value={unit()} style={{ width: "48px" }} onChange={e => setUnit(e.currentTarget.value.trim() || "km")} /></label>
      <Seg value={scale()} set={setScale} options={[["3", "Months"], ["8", "Weeks"], ["24", "Days"]]} />
    </>}>
      <Show when={data()}>{d => <Show when={geo()} keyed fallback={<p class="empty">No task has a chainage yet. Add the <b>Chainage From</b> and <b>Chainage To</b> columns (right-click a column heading › Insert Column) and type where each task starts and ends along the route, such as 12.5 or 12+500.</p>}>{g => (<>
        <div class="netleg tslegend"><b>Legend</b><span><span class="tskey crit" /> Critical <span class="tskey" /> Other work</span><span class="muted">A sloped line moves along the route, a bar stays in one place.{d().missing ? ` ${d().missing} tasks without a chainage are not shown.` : ""} Double-click to show a task in the Gantt chart.</span></div>
        <div class="tsldwrap">
          <svg class="linear" width={W} height={g.h} viewBox={`0 0 ${W} ${g.h}`}>
            <For each={g.cticks}>{c => <g><line x1={g.x(c)} x2={g.x(c)} y1={TOP - 4} y2={g.h} class="tstick" /><text x={g.x(c)} y={TOP - 10} class="tsticklabel" text-anchor="middle">{c}</text></g>}</For>
            <text x={LEFT} y={10} class="tsticklabel">Chainage ({unit()})</text>
            <For each={g.tticks}>{t => <g><line x1={LEFT} x2={W - 20} y1={t.y} y2={t.y} class={t.major ? "tstick major" : "tstick"} /><text x={LEFT - 6} y={t.y + 4} class="tsticklabel" text-anchor="end">{t.l}</text></g>}</For>
            <Show when={d().status !== null}><line x1={LEFT} x2={W - 20} y1={g.y(d().status! + 1440)} y2={g.y(d().status! + 1440)} class="tsstatus" /></Show>
            <For each={d().items}>{it => { const x1 = g.x(it.from), x2 = g.x(it.to), y1 = g.y(it.start), y2 = g.y(it.finish), place = Math.abs(x2 - x1) < 2; return (
              <g class="tsbar" onDblClick={() => open(it.uid)}><title>{`${it.code ? it.code + " " : ""}${it.name}\n${it.from} – ${it.to} ${unit()}\n${fmtDay(Math.floor(it.start / 1440))} – ${fmtDay(Math.floor((it.finish - 1) / 1440))}${it.critical ? "\nCritical" : ""}`}</title>
                {place ? <rect x={x1 - 4} y={y1} width="8" height={Math.max(2, y2 - y1)} class="tsrect" classList={{ crit: it.critical }} />
                  : <line x1={x1} y1={y1} x2={x2} y2={y2} class="linline" classList={{ crit: it.critical }} />}
                <text x={Math.min(x1, x2) + (place ? 8 : 4)} y={(y1 + y2) / 2} class="tsname" classList={{ crit: it.critical }}>{it.code ? `${it.code} ` : ""}{it.name}</text>
              </g>); }}</For>
          </svg>
        </div></>)}</Show>}</Show>
    </Page>
  );
};

// ---------- Locations: the line of balance ----------
type Cell = { row: number; start: number; finish: number; plan_start: number; plan_finish: number; tasks: number; pct: number; started: boolean; done: boolean; uid: number };
type Line = { key: string; name: string; color: string; cells: Cell[]; start: number; finish: number; plan_start: number; plan_finish: number; total: number; unit: string; rate_plan: number | null; rate_now: number | null; rate_actual: number | null; tasks: number };
type Warn = { kind: string; line: number; other: number | null; row: number; at: number; value: number; count: number; text: string; uids: number[] };
export type Opts = { level: number; group: string; buffer_days: number; buffer_locs: number; one_trade: boolean; gap_days: number };
type Lob = { level: number; levels: [number, number][]; group: string; groups: [string, string][]; rows: { id: number; name: string; path: string; qty: number; unit: string }[]; lines: Line[]; warnings: Warn[]; more: number;
  start: number; finish: number; status: number | null; today: number; baseline: boolean; tasks: number; missing: number; above: number; ungrouped: number; hidden: number; hidden_rows: number; opts: Opts };
type WhatIf = { line: string; finish_now: number; finish: number; days: number; cells: [number, number, number][]; catches_up: [number, number] | null; text: string };
/** The lines' colours when no code value gives one. */
export const LOB_COLOURS = ["#0B5CAD", "#E08A1E", "#2E8B57", "#8E44AD", "#C0392B", "#17A2B8", "#B8860B", "#D63384", "#5D6D7E", "#6F42C1"];
const lcol = (l: Line, k: number) => l.color || LOB_COLOURS[k % LOB_COLOURS.length];
const KIND: Record<string, string> = { converge: "Catches up", cross: "Passes", buffer: "Small buffer", shared: "Shared location", gap: "Crew leaves" };
const LL = 160, TT = 16;

const LobView = () => {
  const [data] = createResource(() => [tick(), out()?.tab] as const, () => call<Lob>("lob_view", {}));
  const [hl, setHl] = createSignal(-1);
  const [wi, setWi] = createSignal<WhatIf | null>(null);
  const setOpt = (x: Partial<Opts>) => { const d = data(); if (d) act({ LocOpts: { opts: { ...d.opts, ...x } } }); };
  const geo = createMemo(() => {
    const d = data(); if (!d || !d.rows.length) return null;
    const a = Math.floor(d.start / 1440) - 2, b = Math.ceil(d.finish / 1440) + 3, ppd = +scale();
    const rh = Math.max(22, Math.min(36, 380 / d.rows.length));
    const h = TT + d.rows.length * rh;
    const x = (t0: number) => LL + (t0 / 1440 - a) * ppd, y = (r: number, up = false) => h - (r + (up ? 1 : 0)) * rh;
    const ticks: { x: number; l: string; major: boolean }[] = [];
    for (let day = a; day <= b; day++) {
      const dt = dayDate(day);
      if (dt.getDate() === 1) ticks.push({ x: x(day * 1440), l: fmtDay(day, "month"), major: true });
      else if (ppd >= 6 && dt.getDay() === 1 && dt.getDate() > 3) ticks.push({ x: x(day * 1440), l: fmtDay(day), major: false });
    }
    return { w: LL + (b - a) * ppd + 20, h, rh, x, y, ticks };
  });
  const pts = (l: Line, plan: boolean, g: NonNullable<ReturnType<typeof geo>>) => l.cells.map(c => `${g.x(plan ? c.plan_start : c.start)},${g.y(c.row)} ${g.x(plan ? c.plan_finish : c.finish)},${g.y(c.row, true)}`).join(" ");
  const moved = (l: Line) => l.cells.some(c => c.start !== c.plan_start || c.finish !== c.plan_finish || c.started);
  const pick = (w: Warn, k: number) => { setHl(k); setSel(w.uids); };
  const open = (uid: number) => { setSel([uid]); setView("gantt"); };
  const whatIf = async (l: Line, v: string) => { const r = +v; if (!(r > 0)) { setWi(null); return; } setWi((await call<WhatIf>("lob_whatif", { line: l.key, rate: r })) ?? null); };
  const wtext = (w: Warn, d: Lob) => { const a = d.lines[w.line]?.name ?? "", b = w.other != null ? d.lines[w.other]?.name ?? "" : "", at = d.rows[w.row]?.name ?? "", on = fmtAt(w.at);
    return w.kind === "converge" ? t("{0} catches up with {1} at {2} on {3}", a, b, at, on) : w.kind === "cross" ? t("{0} passes {1} at {2} on {3}", a, b, at, on) : w.kind === "buffer" ? t("Buffer between {0} and {1} under the minimum at {2} on {3}", b, a, at, on)
      : w.kind === "shared" ? t("{0} and {1} both in {2} from {3}", b, a, at, on) : t("{0} leaves and comes back at {1} {2} working days later", a, at, w.value); };
  const rate = (x: number | null) => (x == null ? "–" : String(x));
  return (
    <Page title="Time-Location" help="lob" tools={<Show when={data()}>{d => <>
      <Seg value={linMode()} set={setLinMode} options={MODES} />
      <label class="muted">Level <select class="loblevel" value={d().opts.level} onChange={e => setOpt({ level: +e.currentTarget.value })}><option value="0">{t("Automatic ({0})", d().level)}</option><For each={d().levels}>{([n, c]) => <option value={n}>{t("Level {0} ({1} locations)", n, c)}</option>}</For></select></label>
      <label class="muted">Lines by <select class="lobgroup" value={d().opts.group} onChange={e => setOpt({ group: e.currentTarget.value })}><option value="">{t("Automatic ({0})", tx(d().groups.find(g => g[0] === d().group)?.[1] ?? d().group))}</option><For each={d().groups}>{([k, n]) => <option value={k}>{tx(n)}</option>}</For></select></label>
      <label class="muted" title={tx("The smallest buffer between a trade and the one ahead, in working days (0: not checked)")}>Min. buffer <input class="lobbuf" type="number" min="0" step="0.5" value={d().opts.buffer_days} style={{ width: "52px" }} onChange={e => setOpt({ buffer_days: Math.max(0, +e.currentTarget.value || 0) })} /></label>
      <label class="muted" title={tx("A crew away from the work longer than this (working days) is a warning (0: not checked)")}>Max. gap <input class="lobgap" type="number" min="0" value={d().opts.gap_days} style={{ width: "48px" }} onChange={e => setOpt({ gap_days: Math.max(0, +e.currentTarget.value || 0) })} /></label>
      <label class="chk" title={tx("A location takes one trade at a time: two trades in it at once is a warning")}><input class="lobone" type="checkbox" checked={d().opts.one_trade} onChange={e => setOpt({ one_trade: e.currentTarget.checked })} />One trade per location</label>
      <Seg value={scale()} set={setScale} options={[["3", "Months"], ["8", "Weeks"], ["24", "Days"]]} />
      <button class="btn loclocs" onClick={() => import("./locations").then(m => m.locationsDialog(sel()))}>Locations…</button>
      <button class="btn" onClick={() => import("./locations").then(m => m.taktPlanner())}>Takt Planner…</button>
    </>}</Show>}>
      <Show when={data()}>{d => <Show when={geo()} keyed fallback={<div class="empty"><p>{d().rows.length ? "" : tx("The plan has no locations yet, or no tasks in them. Add a location breakdown (Site › Building › Level › Zone) in Locations, put tasks in them (or use an activity code such as Floor as locations), or make a takt plan with the Takt Planner.")}</p>
        <p><button class="btn pri" onClick={() => import("./locations").then(m => m.locationsDialog(sel()))}>Locations…</button> <button class="btn" onClick={() => import("./locations").then(m => m.taktPlanner())}>Takt Planner…</button></p></div>}>{g => (<>
        <div class="netleg tslegend loblegend"><b>Legend</b>
          <For each={d().lines}>{(l, k) => <span class="lobkey"><span class="tskey" style={{ background: lcol(l, k()) }} />{l.name}</span>}</For>
          <span><svg width="26" height="8"><line x1="0" y1="4" x2="26" y2="4" class="lobln" /></svg> {tx(d().baseline ? "Planned (baseline)" : "Planned")}</span>
          <span><svg width="26" height="8"><line x1="0" y1="4" x2="26" y2="4" class="lobln now" /></svg> Actual or forecast</span>
          <span><svg width="12" height="12"><path d="M6 0 L12 6 L6 12 L0 6 Z" class="lobmark" /></svg> Warning</span>
          <span class="muted">{t("Level {0}: {1} locations, {2} lines, {3} tasks.", d().level, d().rows.length, d().lines.length, d().tasks)}{d().missing ? ` ${t("{0} tasks without a location are not shown.", d().missing)}` : ""}{d().hidden ? ` ${t("{0} more lines (the fewest tasks) are not drawn.", d().hidden)}` : ""}{d().hidden_rows ? ` ${t("{0} more locations at this level are not drawn: choose a higher level.", d().hidden_rows)}` : ""}</span></div>
        <div class="lobbody">
          <div class="tsldwrap">
            <svg class="lob" width={g.w} height={g.h + 30} viewBox={`0 0 ${g.w} ${g.h + 30}`}>
              <For each={d().rows}>{(r, k) => <g><Show when={k() % 2 === 1}><rect x={LL} y={g.y(k(), true)} width={g.w - LL - 20} height={g.rh} class="lobband" /></Show>
                <line x1={LL} x2={g.w - 20} y1={g.y(k())} y2={g.y(k())} class="tstick" /><text x={LL - 6} y={g.y(k()) - g.rh / 2 + 4} class="tsticklabel" text-anchor="end"><title>{r.path}</title>{r.name}</text></g>}</For>
              <For each={g.ticks}>{tk => <g><line x1={tk.x} x2={tk.x} y1={TT} y2={g.h + 4} class={tk.major ? "tstick major" : "tstick"} /><text x={tk.x} y={g.h + 18} class="tsticklabel" text-anchor="middle">{tk.l}</text></g>}</For>
              <line x1={g.x(d().today)} x2={g.x(d().today)} y1={TT - 6} y2={g.h} class="lobtoday"><title>{tx("Today")}</title></line>
              <Show when={d().status !== null}><line x1={g.x(d().status! + 1440)} x2={g.x(d().status! + 1440)} y1={TT - 6} y2={g.h} class="tsstatus"><title>{tx("Status date")}</title></line></Show>
              <For each={d().lines}>{(l, k) => <g class="lobline" style={{ color: lcol(l, k()) }}>
                <polyline points={pts(l, true, g)} class="lobln" /><Show when={d().baseline || moved(l)}><polyline points={pts(l, false, g)} class="lobln now" /></Show>
                <For each={l.cells}>{c => <line x1={g.x(c.start)} y1={g.y(c.row)} x2={g.x(c.finish)} y2={g.y(c.row, true)} class="lobhit" onDblClick={() => open(c.uid)}><title>{`${l.name} · ${d().rows[c.row]?.path}\n${fmtAt(c.start)} – ${fmtAt(c.finish, true)} · ${c.tasks} · ${c.pct}%`}</title></line>}</For></g>}</For>
              <Show when={wi()}>{w => <polyline class="lobwhatif" points={w().cells.map(([r, s0, f0]) => `${g.x(s0)},${g.y(r)} ${g.x(f0)},${g.y(r, true)}`).join(" ")} />}</Show>
              <For each={d().warnings}>{(w, k) => { const cx = g.x(w.at), cy = g.y(w.row) - g.rh / 2; return <path d={`M${cx} ${cy - 7} L${cx + 7} ${cy} L${cx} ${cy + 7} L${cx - 7} ${cy} Z`} class="lobmark" classList={{ on: hl() === k() }} onClick={() => pick(w, k())}><title>{wtext(w, d())}</title></path>; }}</For>
            </svg>
          </div>
          <aside class="lobwarn"><h4>{t("Warnings ({0})", d().warnings.length + d().more)}</h4>
            <Show when={d().warnings.length} fallback={<p class="muted">No warnings: no trade catches up with the one ahead, and buffers, locations and gaps are within the settings.</p>}>
              <ul><For each={d().warnings}>{(w, k) => <li classList={{ on: hl() === k() }} onClick={() => pick(w, k())} onDblClick={() => { setSel(w.uids); setView("gantt"); }} title={tx("Click to select its tasks; double-click to show them in the Gantt chart")}>
                <b class={`lobk ${w.kind}`}>{tx(KIND[w.kind] ?? w.kind)}</b> {wtext(w, d())}{w.count > 1 ? ` ${t("({0} locations)", w.count)}` : ""}</li>}</For></ul>
              <Show when={d().more}><p class="muted">{t("{0} more not listed.", d().more)}</p></Show>
            </Show>
          </aside>
        </div>
        <table class="tbl lobrates"><thead><tr><th>Trade</th><th class="r">Locations</th><th>Start</th><th>Finish</th><th class="r">Planned rate</th><th class="r">Rate now</th><th class="r">Achieved</th><th>What if the rate were</th></tr></thead>
          <tbody><For each={d().lines}>{(l, k) => <tr><td><span class="tskey" style={{ background: lcol(l, k()) }} />{l.name}</td><td class="r">{l.cells.length}</td><td>{fmtAt(l.start)}</td><td>{fmtAt(l.finish, true)}</td>
            <td class="r">{rate(l.rate_plan)}</td><td class="r">{rate(l.rate_now)}</td><td class="r">{rate(l.rate_actual)}</td>
            <td><input class="lobwi" type="number" min="0" step="any" placeholder={rate(l.rate_now)} style={{ width: "70px" }} onChange={e => whatIf(l, e.currentTarget.value)} /> <span class="muted">{t("{0} a working day", tx(l.unit))}</span>
              <Show when={wi()?.line === l.key}><div class="lobwires">{t("Finish {0} ({1} working days)", fmtAt(wi()!.finish, true), (wi()!.days > 0 ? "+" : "") + wi()!.days)}{wi()!.catches_up ? ` · ${t("catches up with the trade ahead at {0} on {1}", d().rows[wi()!.catches_up![0]]?.name ?? "", fmtAt(wi()!.catches_up![1]))}` : ""}</div></Show></td></tr>}</For></tbody></table>
      </>)}</Show>}</Show>
    </Page>
  );
};
