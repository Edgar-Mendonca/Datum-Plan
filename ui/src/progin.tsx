// Update from Spreadsheet (Progress › Update › From Spreadsheet): progress measured in a workbook,
// one row per activity, brought into the plan by Activity ID. The engine (progin.rs) matches the rows
// and previews every change; applying is one Undo step, as measured progress.
import { For, Show, createSignal, createEffect } from "solid-js";
import { act, call, toast, P, openDialog } from "./store";
import { Dialog, Row, Pick, Check, Text } from "./ui";
import { iso, dateDay } from "./api";

type Mapping = { header: number; key: number; key_by: string; cols: string[] };
type Change = { uid: number; code: string; name: string; field: string; was: string; now: string };
type Preview = { changes: Change[]; cells: [number, string, string][]; rows: number; matched: number; missing: string[]; summaries: string[]; errors: string[] };
type Sheet = { path: string; names: string[]; rows: string[][] };

const KEYS: [string, string][] = [["code", "Activity ID"], ["uid", "Unique ID"], ["wbs", "WBS"], ["name", "Task name"]];
const FIELDS: [string, string][] = [["", "(not read)"], ["astart", "Actual start"], ["pct", "% complete"], ["phys", "Physical % complete"], ["rem", "Remaining duration"], ["adur", "Actual duration"], ["afinish", "Actual finish"]];
const LABEL: Record<string, string> = { astart: "Actual start", pct: "% complete", phys: "Physical %", rem: "Remaining", afinish: "Actual finish" };
const s = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export const updateFromSheet = async () => {
  const first = await call<Sheet | null>("docs_read", {});
  if (!first) return;
  openDialog(() => {
    const [sh, setSh] = createSignal(first), [sheet, setSheet] = createSignal(first.names[0] ?? "");
    const [map, setMap] = createSignal<Mapping>({ header: 0, key: 0, key_by: "code", cols: [] });
    const [pv, setPv] = createSignal<Preview | null>(null);
    const [setStatus, setSetStatus] = createSignal(false), [sd, setSd] = createSignal(P().status ?? iso(dateDay(new Date())));
    const guess = async (rows: string[][]) => { const m = await call<Mapping>("progress_guess", { rows }); if (m) setMap(m); };
    guess(first.rows);
    let n = 0;
    createEffect(() => { const m = map(), rows = sh().rows, k = ++n; setPv(null); call<Preview>("progress_preview", { rows, map: m }).then(r => { if (r && k === n) setPv(r); }); });
    const pickSheet = async (name: string) => { setSheet(name); const d = await call<Sheet | null>("docs_read", { path: sh().path, sheet: name }); if (d) { setSh(d); guess(d.rows); } };
    const head = () => sh().rows[map().header] ?? [];
    const sample = (c: number) => sh().rows.slice(map().header + 1).map(r => r[c] ?? "").find(v => v.trim()) ?? "";
    const setCol = (c: number, f: string) => { const cols = [...map().cols]; while (cols.length <= c) cols.push(""); cols[c] = f; setMap({ ...map(), cols }); };
    const ok = async () => {
      const p = pv();
      if (!p || !p.cells.length) { toast("Nothing to bring in: no value differs from the plan."); return false; }
      if (setStatus() && sd() && !(await act({ StatusDate: { date: sd() } }))) return false;
      if (!(await act({ Cells: { cells: p.cells } }))) return false;
      toast(`Progress brought in from ${sh().path.split(/[\\/]/).pop()}: ${s(new Set(p.cells.map(c => c[0])).size, "task")} updated. Undo (Ctrl+Z) takes it back.`, true);
    };
    return (
      <Dialog title="Update from Spreadsheet" help="update" wide okText={pv()?.cells.length ? `Update ${s(new Set(pv()!.cells.map(c => c[0])).size, "Task")}` : "Update"} ok={ok}>
        <p class="muted">Rows are matched to tasks by the key column (Activity ID, unique ID, WBS or name), never by their position. Empty cells leave the plan as it is. The progress counts as measured.</p>
        <div class="form">
          <Row label="File"><span class="mono">{sh().path.split(/[\\/]/).pop()}</span></Row>
          <Show when={sh().names.length > 1}><Row label="Sheet"><Pick value={sheet()} set={pickSheet} options={sh().names} /></Row></Show>
          <Row label="Titles on row"><Pick value={String(map().header)} set={x => setMap({ ...map(), header: +x })} options={sh().rows.slice(0, 20).map((r, k) => [String(k), `${k + 1}: ${r.filter(Boolean).slice(0, 4).join(" · ").slice(0, 70)}`] as [string, string])} /></Row>
          <Row label="Task key"><span class="inline"><Pick value={String(map().key)} set={x => setMap({ ...map(), key: +x })} options={head().map((h, c) => [String(c), h || `Column ${c + 1}`] as [string, string])} /> is the <Pick value={map().key_by} set={x => setMap({ ...map(), key_by: x })} options={KEYS} /></span></Row>
        </div>
        <table class="tbl pinmap"><thead><tr><th>Column</th><th>Example</th><th>Brings in</th></tr></thead>
          <tbody><For each={head()}>{(h, c) => <Show when={c() !== map().key}><tr><td>{h || `Column ${c() + 1}`}</td><td class="muted">{sample(c())}</td>
            <td><Pick value={map().cols[c()] ?? ""} set={f => setCol(c(), f)} options={FIELDS} /></td></tr></Show>}</For></tbody></table>
        <Show when={pv()} fallback={<p class="muted">Reading…</p>}>{q => <>
          <p><b>{s(q().rows, "row")}</b> · {s(q().matched, "task")} matched · <b>{s(new Set(q().cells.map(c => c[0])).size, "task")} to update</b>
            {q().missing.length ? ` · ${q().missing.length} not in the plan` : ""}{q().summaries.length ? ` · ${s(q().summaries.length, "summary", "summaries")} left out (they roll up)` : ""}</p>
          <Show when={q().missing.length || q().errors.length}><div class="warnbox"><Show when={q().missing.length}><div><b>Not in the plan:</b> {q().missing.slice(0, 30).join(", ")}{q().missing.length > 30 ? "…" : ""}</div></Show>
            <Show when={q().errors.length}><ul><For each={q().errors.slice(0, 20)}>{e => <li>{e}</li>}</For></ul></Show></div></Show>
          <Show when={q().changes.length}><div class="pinscroll"><table class="tbl"><thead><tr><th>ID</th><th>Task</th><th>Field</th><th class="r">Was</th><th class="r">Now</th></tr></thead>
            <tbody><For each={q().changes.slice(0, 400)}>{x => <tr><td>{x.code}</td><td>{x.name}</td><td>{LABEL[x.field] ?? x.field}</td><td class="r muted">{x.was || "–"}</td><td class="r"><b>{x.now || "–"}</b></td></tr>}</For></tbody></table></div></Show>
        </>}</Show>
        <div class="form"><Row label=""><span class="inline"><Check label="Also set the status date to" value={setStatus()} set={setSetStatus} /> <Text type="date" value={sd()} set={setSd} disabled={!setStatus()} /></span></Row></div>
      </Dialog>
    );
  });
};
