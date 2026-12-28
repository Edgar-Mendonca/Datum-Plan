// The Views Library (View › Layouts ▾ › Views Library…): layouts, tables, filters, groups and bar styles kept on
// this computer for every plan (viewlib.rs; the shell keeps the file and reads the shared team folder). Mine,
// Shared (read-only) and This plan lists, each item's status in the open plan (In this plan / Differs / Not in
// this plan), Save to Library, Use in Plan (one Undo step; a name clash asks Replace, Keep both or Skip; fields
// the plan lacks are listed and left out), the updates both ways, rename, delete, "Add to new plans", export and import.
import { For, Show, createMemo, createSignal, onCleanup } from "solid-js";
import type { Out } from "./api";
import { call, closeDialog, openDialog, opts, setOpts, setOut, toast } from "./store";
import { Dialog, Seg, askText, askYes } from "./ui";
import { tx } from "./i18n";

export type VRef = { kind: string; name: string; to?: string };
export type VDone = { added: VRef[]; replaced: VRef[]; renamed: VRef[]; same: VRef[]; skipped: VRef[]; kept: VRef[]; clashes: VRef[]; missing: { kind: string; item: string; key: string; name: string }[]; notes: string[] };
export type VRow = { id: string; kind: string; name: string; about?: string; shared?: boolean; saved: string | null; uses?: string[]; needs?: { key: string; name: string }[]; default: boolean; status: "in" | "differs" | "not"; side: string; in_plan: string; lacks: string[]; holds: string };
export type VPlan = { kind: string; name: string; status: "in" | "differs" | "not"; id: string; shared: boolean; summary: string };
export type VLib = { mine: VRow[]; shared: VRow[]; plan: VPlan[]; file: string; shared_dir: string; note: string };

export const KINDS: [string, string][] = [["layout", "Layout"], ["table", "Table"], ["filter", "Filter"], ["group", "Group"], ["bars", "Bar style"]];
const kindName = (k: string) => tx(KINDS.find(x => x[0] === k)?.[1] ?? k);
const STATUS: Record<string, string> = { in: "In this plan", differs: "Differs", not: "Not in this plan" };
const PSTATUS: Record<string, string> = { in: "In the library", differs: "Differs", not: "Not in the library" };
const SIDE: Record<string, string> = { plan: "changed in the plan", library: "changed in the library", both: "changed in both" };

/** Asks what to do with names the plan (or the library) already uses for something different. */
const askClash = (where: string, names: VRef[]) => new Promise<"replace" | "both" | "skip" | null>(res => openDialog(() => {
  let done = false;
  onCleanup(() => { if (!done) res(null); });
  const pick = (v: "replace" | "both" | "skip") => { done = true; res(v); closeDialog(); };
  return <Dialog title="Name Already Used" extra={<><button class="btn pri" onClick={() => pick("replace")}>Replace</button><button class="btn" onClick={() => pick("both")}>Keep Both</button><button class="btn" onClick={() => pick("skip")}>Skip</button></>}>
    <p>{where === "plan" ? tx("This plan already has something different under these names:") : tx("Your library already has something different under these names:")}</p>
    <ul class="vlclash"><For each={names}>{n => <li>{kindName(n.kind)}: <b>{n.name}</b></li>}</For></ul>
    <p class="muted">Replace puts the new one in its place; Keep Both adds it as “Name (2)”; Skip leaves those as they are.</p>
  </Dialog>;
}));

/** One line on what saving or using did. */
export const doneText = (d: VDone, plan: boolean) => {
  const n = d.added.length + d.replaced.length + d.renamed.length;
  const parts = [n ? (plan ? `${n} copied into the plan` : `${n} saved in the library`) : "", d.same.length ? `${d.same.length} already the same` : "", d.skipped.length ? `${d.skipped.length} skipped` : "", d.kept.length ? `the plan's own ${d.kept.map(x => x.name).join(", ")} kept` : ""].filter(Boolean);
  const miss = [...new Set(d.missing.map(m => m.name))];
  return `${parts.join(", ") || "Nothing to do"}.${miss.length ? ` ${tx("Left out (this plan lacks them):")} ${miss.join(", ")}.` : ""}${d.notes.length ? " " + d.notes.join(" ") : ""}`;
};

/** Saves the plan's views in the library (a layout with the table, filter and group it uses); a clash asks. */
export const saveViews = async (picks: [string, string][], replace = false) => {
  if (!picks.length) { toast("Choose items in the list first."); return; }
  let r = await call<[VDone, VLib]>("views_save", { picks, onClash: replace ? "replace" : "ask" });
  if (r && r[0].clashes.length && !replace) { const c = await askClash("library", r[0].clashes); if (!c) return; r = await call<[VDone, VLib]>("views_save", { picks, onClash: c }); }
  if (r) toast(doneText(r[0], false), true);
  return r;
};

/** View › Layouts ▾ › Views Library…: the library on this computer, the shared folder's items and this plan's views. */
export const viewsLibrary = () => openDialog(() => {
  const [lib, setLib] = createSignal<VLib | null>(null);
  const [src, setSrc] = createSignal<"mine" | "shared" | "plan">("mine");
  const [kind, setKind] = createSignal(""), [find, setFind] = createSignal("");
  const [sel, setSel] = createSignal<string[]>([]), [note, setNote] = createSignal("");
  const load = async () => { const l = await call<VLib>("views_library"); if (l) setLib(l); };
  load();
  const key = (r: VRow | VPlan) => "id" in r && src() !== "plan" ? (r as VRow).id : `${r.kind}\u0001${r.name}`;
  const match = (r: { kind: string; name: string }) => (!kind() || r.kind === kind()) && (!find().trim() || r.name.toLowerCase().includes(find().trim().toLowerCase()));
  const rows = createMemo(() => { const l = lib(); if (!l) return []; return (src() === "plan" ? l.plan : src() === "shared" ? l.shared : l.mine).filter(match); });
  const chosen = () => rows().filter(r => sel().includes(key(r)));
  const setSrcClear = (s: "mine" | "shared" | "plan") => { setSrc(s); setSel([]); };
  const toggle = (k: string, on: boolean) => setSel(v => on ? [...v.filter(x => x !== k), k] : v.filter(x => x !== k));

  /** Copies library items into the plan: the preview first, a clash asks, then one operation. */
  const use = async (ids: string[], replace = false) => {
    if (!ids.length) return toast("Choose items in the list first.");
    const pv = await call<[VDone, null]>("views_use", { ids, onClash: "replace", preview: true });
    if (!pv) return;
    let on: string = "ask";
    if (replace) on = "replace";
    else if (pv[0].clashes.length) { const c = await askClash("plan", pv[0].clashes); if (!c) return; on = c; }
    const r = await call<[VDone, Out]>("views_use", { ids, onClash: on, preview: false });
    if (r) { setOut(r[1]); setNote(doneText(r[0], true)); toast(doneText(r[0], true), true); setSel([]); load(); }
  };
  const save = async (picks: [string, string][], replace = false) => { const r = await saveViews(picks, replace); if (r) { setLib(r[1]); setNote(doneText(r[0], false)); setSel([]); } };
  const one = () => chosen()[0] as VRow | undefined;
  const rename = async () => {
    const r = one(); if (!r || r.shared) return;
    const n = (await askText("Rename", "Name", r.name))?.trim();
    if (n && n !== r.name) { const l = await call<VLib>("views_edit", { id: r.id, name: n }); if (l) setLib(l); }
  };
  const del = async () => {
    const rs = (chosen() as VRow[]).filter(r => !r.shared); if (!rs.length) return;
    if (!(await askYes("Delete from Library", `Delete ${rs.length === 1 ? rs[0].name : `${rs.length} items`} from your library? Plans that use them keep their own copies.`, "Delete"))) return;
    for (const r of rs) { const l = await call<VLib>("views_edit", { id: r.id, name: null }); if (l) setLib(l); }
    setSel([]);
  };
  const setDefault = async (r: VRow, on: boolean) => { const l = await call<VLib>("views_default", { id: r.id, on }); if (l) setLib(l); };
  const exportLib = async () => { const f = await call<string | null>("views_export", { ids: src() === "plan" ? [] : sel() }); if (f) toast(`Saved ${f}`, true); };
  const importLib = async () => { const r = await call<[VDone, VLib] | null>("views_import", { path: null }); if (r) { setLib(r[1]); setNote(doneText(r[0], false)); } };
  const folder = async (clear: boolean) => { const f = await call<string>("views_shared_folder", { clear }); if (f !== undefined) { setOpts({ ...opts(), viewsShared: f }); load(); } };
  const count = (s: "mine" | "shared" | "plan") => lib()?.[s].length ?? 0;
  const pill = (s: string) => s === "in" ? "ok" : s === "differs" ? "warn" : "";

  return (
    <Dialog title="Views Library" wide help="viewlib"
      extra={<><button class="btn" onClick={importLib}>Import…</button><button class="btn" disabled={!count("mine") && !count("shared")} onClick={exportLib}>Export…</button></>}>
      <div class="ptools vltools">
        <Seg value={src()} set={v => setSrcClear(v as "mine")} options={[["mine", `${tx("Mine")} (${count("mine")})`], ["shared", `${tx("Shared")} (${count("shared")})`], ["plan", `${tx("This plan")} (${count("plan")})`]]} />
        <select value={kind()} onChange={e => setKind(e.currentTarget.value)}><option value="">All kinds</option><For each={KINDS}>{([k, l]) => <option value={k}>{tx(l)}</option>}</For></select>
        <input class="vlfind" placeholder="Search" value={find()} onInput={e => setFind(e.currentTarget.value)} />
      </div>
      <Show when={lib()?.note}><p class="muted vlnote">{lib()!.note}</p></Show>
      <div class="vllist"><table class="tbl vl"><thead><tr><th /><th>Name</th><th>Kind</th><th>Holds</th><th>Status</th><Show when={src() !== "plan"}><th title="New blank plans and plans made from templates get it">Add to new plans</th></Show></tr></thead>
        <tbody><For each={rows()} fallback={<tr><td colspan="6" class="empty">{src() === "plan" ? tx("This plan has no layouts, tables, filters, groups or bar style of its own yet.") : src() === "shared" ? (lib()?.shared_dir ? tx("The shared folder has no views library files (.dviews).") : tx("No shared folder chosen: choose the folder where your team keeps .dviews files.")) : tx("Your library is empty: open This plan, tick views and press Save to Library.")}</td></tr>}>{r => {
          const lr = r as VRow, pr = r as VPlan;
          return <tr classList={{ sel: sel().includes(key(r)) }} onDblClick={() => src() === "plan" ? save([[r.kind, r.name]]) : use([lr.id])}>
            <td><input type="checkbox" checked={sel().includes(key(r))} onChange={e => toggle(key(r), e.currentTarget.checked)} /></td>
            <td><b>{r.name}</b><Show when={lr.shared}> <span class="pill">Shared</span></Show><Show when={src() !== "plan" && lr.in_plan && lr.in_plan !== lr.name}> <span class="muted">({tx("in this plan as")} {lr.in_plan})</span></Show></td>
            <td>{kindName(r.kind)}</td>
            <td class="muted">{src() === "plan" ? pr.summary : lr.holds}<Show when={src() !== "plan" && lr.lacks.length}> <span class="vllacks" title="Left out when used here: this plan lacks them">· {tx("lacks")} {lr.lacks.join(", ")}</span></Show></td>
            <td><span class={`pill ${pill(r.status)}`} title={lr.side ? tx(SIDE[lr.side]) : ""}>{tx((src() === "plan" ? PSTATUS : STATUS)[r.status])}</span></td>
            <Show when={src() !== "plan"}><td><input type="checkbox" class="vldef" checked={lr.default} onChange={e => setDefault(lr, e.currentTarget.checked)} /></td></Show>
          </tr>;
        }}</For></tbody></table></div>
      <div class="ptools vlacts">
        <Show when={src() === "plan"} fallback={<>
          <button class="btn pri" disabled={!sel().length} onClick={() => use(sel())}>Use in Plan</button>
          <button class="btn" disabled={!(chosen() as VRow[]).some(r => r.status === "differs")} title="Put the library's version in place of the plan's copy" onClick={() => use((chosen() as VRow[]).filter(r => r.status === "differs").map(r => r.id), true)}>Update from Library</button>
          <Show when={src() === "mine"}><button class="btn" disabled={chosen().length !== 1} onClick={rename}>Rename…</button><button class="btn" disabled={!sel().length} onClick={del}>Delete</button></Show>
        </>}>
          <button class="btn pri" disabled={!sel().length} onClick={() => save(chosen().map(r => [r.kind, r.name] as [string, string]))}>Save to Library</button>
          <button class="btn" disabled={!(chosen() as VPlan[]).some(r => r.status === "differs" && !r.shared)} title="Put the plan's version in place of the library item it came from" onClick={() => save((chosen() as VPlan[]).filter(r => r.status === "differs" && !r.shared).map(r => [r.kind, r.name] as [string, string]), true)}>Update Library from Plan</button>
        </Show>
        <span class="grow" />
        <Show when={src() === "shared"}><span class="muted">{lib()?.shared_dir || tx("No shared folder")}</span><button class="btn sm" onClick={() => folder(false)}>Choose Folder…</button><Show when={lib()?.shared_dir}><button class="btn sm" onClick={() => folder(true)}>Clear</button></Show></Show>
      </div>
      <Show when={note()}><p class="vldone">{note()}</p></Show>
    </Dialog>
  );
});
