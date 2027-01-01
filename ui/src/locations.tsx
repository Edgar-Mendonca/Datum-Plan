// Schedule › Locations and Schedule › Takt Planner (lob.rs, takt.rs): the location breakdown as a tree (each edit
// one operation: LocPut, LocMove, LocDelete, LocAssign, LocFromCode) and a takt train (zones, takt time,
// the trades) with its takt grid, generated or updated as one operation (Op::Takt).
import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import { createStore, unwrap } from "solid-js/store";
import { fmtAt, invoke } from "./api";
import { act, call, openDialog, toast } from "./store";
import { Dialog, Row, Text, Pick } from "./ui";
import { t, tx } from "./i18n";
import { LOB_COLOURS, setLinMode } from "./linear";

type LocRow = { id: number; name: string; parent: number; depth: number; path: string; qty: number; unit: string; from: number | null; to: number | null; tasks: number; start: number | null; finish: number | null; pct: number | null };
type Wagon = { id: number; name: string; takts: number; crew: number; res: string; buffer: number };
type Train = { id: number; name: string; zones: number[]; takt: number; start: string | null; wagons: Wagon[] };
type View = { rows: LocRow[]; codes: string[]; trains: Train[]; resources: string[]; placed: number; tasks: number };
type Grid = { zones: string[]; wagons: string[]; periods: number; cells: number[][]; starts: number[]; finish: number; tasks: number; links: number };

const num = (v: string) => (v.trim() === "" ? null : Number(v.replace(",", ".")));

/** Schedule › Locations: the breakdown (Site › Building › Level › Zone), the selected tasks put in one, an activity code used as locations. */
export const locationsDialog = (sel: number[] = []) => openDialog(() => {
  const [v, { refetch }] = createResource(() => call<View>("locations_view"));
  const [cur, setCur] = createSignal(0);
  const [code, setCode] = createSignal("");
  const rows = () => v()?.rows ?? [];
  const run = async (op: object) => { if (await act(op)) await refetch(); };
  const put = (r: LocRow, x: Partial<LocRow>) => run({ LocPut: { loc: { id: r.id, name: r.name, qty: r.qty, unit: r.unit, from: r.from, to: r.to, ...x } } });
  const kids = (parent: number) => rows().filter(r => r.parent === parent);
  const sib = (r: LocRow, d: number) => { const s = kids(r.parent), k = s.findIndex(x => x.id === r.id); return s[k + d]; };
  const add = async (parent: number) => { const n = (parent ? kids(parent) : kids(0)).length + 1; await run({ LocPut: { loc: { id: 0, name: parent ? t("Zone {0}", n) : t("Location {0}", n), parent } } }); const last = rows().filter(r => r.parent === parent).pop(); if (last) setCur(last.id); };
  const up = (r: LocRow) => { const p = sib(r, -1); if (p) run({ LocMove: { id: r.id, parent: r.parent, before: p.id } }); };
  const down = (r: LocRow) => { const n = sib(r, 1); if (n) run({ LocMove: { id: r.id, parent: r.parent, before: sib(n, 1)?.id ?? null } }); };
  const indent = (r: LocRow) => { const p = sib(r, -1); if (p) run({ LocMove: { id: r.id, parent: p.id, before: null } }); };
  const outdent = (r: LocRow) => { const p = rows().find(x => x.id === r.parent); if (p) run({ LocMove: { id: r.id, parent: p.parent, before: sib(p, 1)?.id ?? null } }); };
  const assign = async (loc: number) => { if (!sel.length) { toast(tx("Select the tasks in the task sheet first.")); return; } await run({ LocAssign: { uids: sel, loc } }); toast(loc ? t("{0} tasks put in {1}.", sel.length, rows().find(r => r.id === loc)?.path ?? "") : t("{0} tasks taken out of their location.", sel.length), true); };
  return <Dialog title="Locations" wide help="locations" extra={<>
    <button class="btn locadd" onClick={() => add(0)}>Add Location</button><button class="btn locchild" disabled={!cur()} onClick={() => add(cur())}>Add Under</button>
    <button class="btn locassign" disabled={!cur()} onClick={() => assign(cur())}>{t("Put Selected Tasks Here ({0})", sel.length)}</button>
    <button class="btn" onClick={() => { setLinMode("loc"); import("./store").then(s => s.setView("linear")); }}>Line of Balance</button></>}>
    <p class="muted">A location breakdown: the site, buildings, levels and zones the work moves through. Tasks go in a location (tasks under a summary with one take it); the line of balance draws one level of it. Quantity and chainage are optional: the rates use the quantity, the Chainage view the chainage.</p>
    <div class="form locfrom">
      <Row label="Use an activity code as locations"><div class="rowx"><Pick value={code()} set={setCode} options={[["", "Choose a code…"], ...(v()?.codes ?? []).map(c => [c, c] as [string, string])]} />
        <button class="btn locuse" disabled={!code()} onClick={() => run({ LocFromCode: { code: code(), parent: cur() } })}>{cur() ? t("Use under {0}", rows().find(r => r.id === cur())?.name ?? "") : tx("Use")}</button></div></Row>
    </div>
    <Show when={rows().length} fallback={<p class="empty">No locations yet. Add Location adds one at the top (a site or a building); Add Under adds one under the chosen row (a level, a zone).</p>}>
      <div class="mapwrap"><table class="tbl loctree"><thead><tr><th>Location</th><th class="r">Quantity</th><th>Unit</th><th class="r">Chainage from</th><th class="r">to</th><th class="r">Tasks</th><th>Start</th><th>Finish</th><th /></tr></thead>
        <tbody><For each={rows()}>{r => <tr classList={{ on: cur() === r.id }} onClick={() => setCur(r.id)}>
          <td style={{ "padding-left": `${6 + (r.depth - 1) * 16}px` }}><input class="locname" value={r.name} onChange={e => put(r, { name: e.currentTarget.value })} /></td>
          <td class="r"><input class="num" type="number" min="0" step="any" value={r.qty || ""} style={{ width: "70px" }} onChange={e => put(r, { qty: Math.max(0, +e.currentTarget.value || 0) })} /></td>
          <td><input value={r.unit} style={{ width: "48px" }} onChange={e => put(r, { unit: e.currentTarget.value })} /></td>
          <td class="r"><input type="number" step="any" value={r.from ?? ""} style={{ width: "64px" }} onChange={e => put(r, { from: num(e.currentTarget.value) })} /></td>
          <td class="r"><input type="number" step="any" value={r.to ?? ""} style={{ width: "64px" }} onChange={e => put(r, { to: num(e.currentTarget.value) })} /></td>
          <td class="r">{r.tasks || ""}</td><td>{r.start != null ? fmtAt(r.start) : ""}</td><td>{r.finish != null ? fmtAt(r.finish, true) : ""}</td>
          <td class="locbtns"><button class="ib" title={tx("Move up")} onClick={() => up(r)}>↑</button><button class="ib" title={tx("Move down")} onClick={() => down(r)}>↓</button>
            <button class="ib" title={tx("Under the location above")} onClick={() => indent(r)}>→</button><button class="ib" title={tx("Up a level")} onClick={() => outdent(r)}>←</button>
            <button class="ib locdel" title={tx("Delete (with what is under it)")} onClick={() => run({ LocDelete: { ids: [r.id] } })}>×</button></td></tr>}</For></tbody></table></div>
      <p class="muted">{t("{0} of {1} tasks are in a location.", v()?.placed ?? 0, v()?.tasks ?? 0)} <Show when={sel.length}><button class="btn locclear" onClick={() => assign(0)}>{t("Take the Selected Tasks Out ({0})", sel.length)}</button></Show></p>
    </Show>
  </Dialog>;
});

/** Schedule › Takt Planner: takt zones, the takt time and the train of trades, the takt grid, and Generate (or Update). */
export const taktPlanner = () => openDialog(() => {
  const [v] = createResource(() => call<View>("locations_view"));
  const blank = (): Train => ({ id: 0, name: tx("Takt train"), zones: [], takt: 5, start: null, wagons: [{ id: 0, name: tx("Trade 1"), takts: 1, crew: 1, res: "", buffer: 0 }, { id: 0, name: tx("Trade 2"), takts: 1, crew: 1, res: "", buffer: 0 }] });
  const [tr, setTr] = createStore<Train>(blank());
  const [started, setStarted] = createSignal(false);
  // A new train takes the locations without children (the zones) until some are chosen.
  const leaves = () => (v()?.rows ?? []).filter(r => !(v()?.rows ?? []).some(x => x.parent === r.id)).map(r => r.id);
  const zones = () => (tr.zones.length || started() ? tr.zones : leaves());
  const spec = (): Train => ({ ...unwrap(tr), zones: zones(), wagons: tr.wagons.map(w => ({ ...w })) });
  const load = (id: string) => { const x = v()?.trains.find(y => String(y.id) === id); setStarted(true); setTr(x ? JSON.parse(JSON.stringify(x)) : blank()); if (!x) setStarted(false); };
  const [grid] = createResource(() => JSON.stringify(spec()), async s => { try { return { g: await invoke<Grid>("takt_preview", { train: JSON.parse(s) }), e: "" }; } catch (e) { return { g: null, e: String(e) }; } });
  const wset = (k: number, x: Partial<Wagon>) => setTr("wagons", k, x);
  const wmove = (k: number, d: number) => { const w = [...tr.wagons]; const j = k + d; if (j < 0 || j >= w.length) return; [w[k], w[j]] = [w[j], w[k]]; setTr("wagons", w); };
  const toggle = (id: number, on: boolean) => { setStarted(true); const all = (v()?.rows ?? []).map(r => r.id), now = new Set(zones()); if (on) now.add(id); else now.delete(id); setTr("zones", all.filter(x => now.has(x))); };
  const gen = async () => {
    const ok = await act({ Takt: { train: spec(), delete: false } });
    if (ok) { toast(t("{0}: {1} tasks for {2} trades in {3} zones.", tr.name, (grid()?.g?.tasks ?? 0), tr.wagons.length, zones().length), true); setLinMode("loc"); import("./store").then(s => s.setView("linear")); }
    return ok;
  };
  const cell = (c: number) => (c >= 0 ? LOB_COLOURS[c % LOB_COLOURS.length] : "");
  const rows = createMemo(() => v()?.rows ?? []);
  return <Dialog title="Takt Planner" wide help="takt" okText={tr.id ? "Update" : "Generate"} ok={gen} extra={<Show when={tr.id}><button class="btn taktdel" onClick={async () => { if (await act({ Takt: { train: spec(), delete: true } })) load(""); }}>Remove Train</button></Show>}>
    <Show when={rows().length} fallback={<p class="empty">Takt zones are locations: add the levels and zones first in Schedule › Locations.</p>}>
      <div class="form taktform">
        <Row label="Train"><Pick value={String(tr.id)} set={load} options={[["0", "New train"], ...(v()?.trains ?? []).map(x => [String(x.id), x.name] as [string, string])]} /></Row>
        <Row label="Name"><Text value={tr.name} set={x => setTr("name", x)} /></Row>
        <Row label="Takt time (working days)"><Text type="number" value={tr.takt} set={x => setTr("takt", Math.max(0.25, +x || 5))} /></Row>
        <Row label="Start"><Text type="date" value={tr.start ?? ""} set={x => setTr("start", x || null)} /></Row>
      </div>
      <div class="taktgrid2"><div>
        <h4>Takt zones</h4>
        <div class="taktzones"><For each={rows()}>{r => <label class="chk" style={{ "padding-left": `${(r.depth - 1) * 14}px` }}><input type="checkbox" checked={zones().includes(r.id)} onChange={e => toggle(r.id, e.currentTarget.checked)} />{r.name}</label>}</For></div>
      </div><div>
        <h4>The train</h4>
        <table class="tbl takttrain"><thead><tr><th>Trade</th><th class="r">Takts</th><th class="r">Crew</th><th>Resource</th><th class="r">Buffer takts</th><th /></tr></thead>
          <tbody><For each={tr.wagons}>{(w, k) => <tr><td><span class="tskey" style={{ background: cell(k()) }} /><input value={w.name} onChange={e => wset(k(), { name: e.currentTarget.value })} /></td>
            <td class="r"><input type="number" min="1" value={w.takts} style={{ width: "48px" }} onChange={e => wset(k(), { takts: Math.max(1, Math.round(+e.currentTarget.value || 1)) })} /></td>
            <td class="r"><input type="number" min="0" step="any" value={w.crew} style={{ width: "52px" }} onChange={e => wset(k(), { crew: Math.max(0, +e.currentTarget.value || 0) })} /></td>
            <td><input list="taktres" value={w.res} style={{ width: "120px" }} onChange={e => wset(k(), { res: e.currentTarget.value })} /></td>
            <td class="r"><input type="number" min="0" value={w.buffer} style={{ width: "48px" }} onChange={e => wset(k(), { buffer: Math.max(0, Math.round(+e.currentTarget.value || 0)) })} /></td>
            <td class="locbtns"><button class="ib" onClick={() => wmove(k(), -1)}>↑</button><button class="ib" onClick={() => wmove(k(), 1)}>↓</button><button class="ib" title={tx("Remove")} onClick={() => setTr("wagons", tr.wagons.filter((_, j) => j !== k()))}>×</button></td></tr>}</For></tbody></table>
        <datalist id="taktres"><For each={v()?.resources ?? []}>{r => <option value={r} />}</For></datalist>
        <button class="btn taktadd" onClick={() => setTr("wagons", [...tr.wagons, { id: 0, name: t("Trade {0}", tr.wagons.length + 1), takts: 1, crew: 1, res: "", buffer: 0 }])}>Add Trade</button>
      </div></div>
      <h4>Takt grid</h4>
      <Show when={grid()?.g} fallback={<p class="note">{grid()?.e}</p>}>{g => <>
        <div class="mapwrap"><table class="taktcells"><thead><tr><th /><For each={g().starts}>{(s0, k) => <th title={fmtAt(s0)}>{k() + 1}</th>}</For></tr></thead>
          <tbody><For each={g().zones}>{(z, r) => <tr><th>{z}</th><For each={g().cells[r()]}>{c => <td classList={{ buf: c === -2 }} style={{ background: cell(c) }} title={c >= 0 ? g().wagons[c] : c === -2 ? tx("Buffer") : ""} />}</For></tr>}</For></tbody></table></div>
        <p class="muted">{t("{0} takts of {1} working days: finish {2}. {3} tasks and {4} links; generating again updates them (matched by train, trade and zone) and keeps the actuals of work under way.", g().periods, tr.takt, fmtAt(g().finish, true), g().tasks, g().links)}</p>
      </>}</Show>
    </Show>
  </Dialog>;
});
