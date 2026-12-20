// The project tree (View › Project Tree, or the sidebar's button): a fold-out panel listing the plan, its subplans,
// sheets, dashboards, reports, registers and layouts. A click opens an item; double-click or F2 renames it where
// it can be renamed; right-click offers the commands that item already has (rename, duplicate, delete).
import { Index, Show, createSignal } from "solid-js";
import { P, act, view, View, openMenu, Item, pane, kept, out, setOut, call } from "./store";
import { C } from "./cmds";
import { Icon, askYes } from "./ui";
import { tx, tl } from "./i18n";
import { setSheetK, sheetK } from "./sheetlayout";
import { dashboards, dashK, setDashK } from "./dashboards";
import { showReport } from "./tools";
import { goToLink } from "./plans";
import { hasModule } from "./contract";
import { saved, builtins, defaultLayout, applyLayout, showing, renameLayout, layoutItems } from "./layouts";
import type { SheetData, Out } from "./api";

/** Shown or not, kept on this computer. */
export const [treeOn, setTreeOn] = pane("pane-tree", false);
type Node = { key: string; label: string; icon: string; muted?: boolean; on?: boolean; tag?: string; open: () => void; rename?: (n: string) => unknown; dup?: () => unknown; del?: () => unknown; delLabel?: string; menu?: () => Item[] };
const [shut, setShut] = kept<string[]>("tree-closed", []);
const [all, setAll] = createSignal<string[]>([]);
const [editing, setEditing] = createSignal("");
/** Rows shown per section before "Show all": the panel stays quick with thousands of items. */
const CAP = 200;
const fname = (f: string) => f.split(/[\\/]/).pop()!.replace(/\.dplan$/i, "");

/** A list kept in the plan's window settings (dashboards, reports): rename, duplicate and delete as their own pages do. */
const uiList = (key: string, k: number, ask: (name: string) => Promise<boolean>) => {
  const list = () => ((P().ui?.[key] ?? []) as { name: string }[]), save = (v: unknown[]) => act({ Ui: { key, value: v } });
  return {
    rename: (n: string) => save(list().map((x, i) => (i === k ? { ...x, name: n } : x))),
    dup: () => save([...list(), JSON.parse(JSON.stringify({ ...list()[k], name: `${list()[k].name} (copy)` }))]),
    del: async () => { if (await ask(list()[k].name)) save(list().filter((_, i) => i !== k)); },
  };
};
const sheetName = (base: string) => { let j = 2, n = `${base.slice(0, 26)} (2)`; while (P().sheets.some(s => s.name.toLowerCase() === n.toLowerCase())) n = `${base.slice(0, 26)} (${++j})`; return n; };
const sheetOps = (k: number) => ({
  rename: (n: string) => {
    if (/[:\\/?*[\]]/.test(n) || n.length > 31) return import("./store").then(m => m.toast("A sheet name has at most 31 characters and none of : \\ / ? * [ ]."));
    const old = P().sheets[k].name, fz = { ...(P().ui?.freeze ?? {}) } as Record<string, unknown>, ops: unknown[] = [{ Sheet: { k, sheet: { ...P().sheets[k], name: n } } }];
    if (fz[old]) { fz[n] = fz[old]; delete fz[old]; ops.push({ Ui: { key: "freeze", value: fz } }); }
    return act({ Batch: ops });
  },
  dup: () => act({ Sheet: { k: null, sheet: { ...JSON.parse(JSON.stringify(P().sheets[k])), name: sheetName(P().sheets[k].name) } } }),
  del: async () => { if (await askYes("Delete Sheet", `Delete the sheet ${P().sheets[k].name}? Formulas on other sheets that read it will show #REF!.`, "Delete")) act({ Sheet: { k, sheet: null } }).then(() => setSheetK(Math.max(0, Math.min(k, P().sheets.length - 1)))); },
});
/** A subplan of the master shown: rename its entry (and the plan itself when it is open in a tab); take it out
 *  of the project (Project › Subplans' ×: the file is kept). */
const subOps = (k: number, label: string) => ({
  delLabel: "Remove from Project…",
  rename: async (n: string) => {
    const file = fname(P().subplans![k].file).toLowerCase(), tab = (out()?.tabs ?? []).findIndex(t => !!t.path && fname(t.path).toLowerCase() === file);
    if (await act({ Subplans: { list: P().subplans!.map((x, i) => (i === k ? { ...x, name: n } : x)) } }) && tab >= 0) setOut(await call<Out>("apply_to", { k: tab, op: { ProjectSet: { field: "name", value: n } } }));
  },
  del: async () => { if (await askYes("Remove Subplan", `Take ${label.trim()} out of this project? Its file is kept.`, "Remove")) setOut(await call<Out>("remove_subplan", { file: P().subplans![k].file })); },
});
/** A register's own name (kept in the plan's window settings) and switching it off (Project › Modules: its data stays in the plan, hidden). */
export const regName = (k: string, l: string) => (P().ui?.regNames?.[k] as string | undefined) || tx(l);
const regOps = (k: string, l: string) => ({
  delLabel: "Remove Register…",
  rename: (n: string) => act({ Ui: { key: "regNames", value: { ...(P().ui?.regNames ?? {}), [k]: n === tx(l) ? undefined : n } } }),
  del: async () => { if (await askYes("Remove Register", `Switch the ${regName(k, l)} register off? Its data stays in the plan, hidden: Project › Modules switches it back on.`, "Remove")) act({ Modules: { on: (P().modules ?? []).filter(m => m !== k) } }); },
});
const REGS: [string, View, string, string][] = [["contract", "contract", "v-contract", "Contract"], ["documents", "documents", "v-docs", "Documents"], ["procurement", "procurement", "v-proc", "Procurement"], ["hse", "hse", "v-hse", "HSE"]];

/** The tree's sections and their items, read from the plan shown. */
const sections = (): [string, Node[]][] => {
  const p = P(), go = (v: View) => () => C.view(v);
  const subs: Node[] = [
    ...(p.master ? [{ key: "m", label: fname(p.master), icon: "proj", tag: tx("master"), open: () => goToLink(p.master!, 0) }] : []),
    ...(p.subplans ?? []).map((s, k) => { const label = "\u00a0\u00a0".repeat(s.level ?? 0) + (s.name || fname(s.file)); return { key: `p${k}`, label, icon: "proj", open: () => goToLink(s.file, 0), ...(p.master ? {} : subOps(k, label)) }; }),
  ];
  return [
    [tl("Subplans"), subs],
    [tl("Sheets"), p.sheets.map((s: SheetData, k) => ({ key: `s${k}`, label: s.name, icon: "v-sheets", muted: s.hidden, on: view() === "sheets" && sheetK() === k, open: () => { C.view("sheets"); setSheetK(k); }, ...sheetOps(k) }))],
    [tl("Dashboards"), [{ key: "d-", label: tx("Project dashboard"), icon: "v-dash", on: view() === "dashboard" && dashK() < 0, open: () => { setDashK(-1); C.view("dashboard"); } },
      ...dashboards().map((d, k) => ({ key: `d${k}`, label: d.name, icon: "v-dash", on: view() === "dashboard" && dashK() === k, open: () => { setDashK(k); C.view("dashboard"); }, ...uiList("dashboards", k, n => askYes("Delete Dashboard", `Delete the dashboard ${n}?`, "Delete")) }))]],
    [tl("Reports"), ((p.ui?.reports ?? []) as { name: string }[]).map((r, k) => ({ key: `r${k}`, label: r.name, icon: "v-builder", open: () => { showReport(k); C.view("builder"); }, ...uiList("reports", k, n => askYes("Delete Report", `Delete ${n}?`, "Delete")) }))],
    [tl("Registers"), REGS.filter(r => hasModule(r[0])).map(([k, v, i, l]) => ({ key: `g${k}`, label: regName(k, l), icon: i, on: view() === v, open: go(v), ...regOps(k, l) }))],
    [tl("Layouts"), [...builtins(), ...saved()].map((l, k) => {
      const own = k >= builtins().length;
      return { key: `l${l.name}`, label: own ? l.name : tx(l.name), icon: "layouts", on: showing(l), tag: defaultLayout().toLowerCase() === l.name.toLowerCase() ? tx("default") : own ? "" : tx("built-in"),
        open: () => applyLayout(l), rename: own ? (n: string) => renameLayout(l.name, n) : undefined, menu: () => layoutItems(l.name) };
    })],
  ];
};

/** Right-click (or the menu key): the commands this item has. */
const nodeMenu = (e: MouseEvent | { x: number; y: number }, n: Node) => openMenu(e, n.menu ? n.menu() : [
  { label: "Open", run: n.open },
  ...(n.rename ? [{ label: "Rename", keys: "F2", run: () => setEditing(n.key) }] : []),
  ...(n.dup ? [{ label: "Duplicate", run: () => n.dup!() }] : []),
  ...(n.del ? [{ label: n.delLabel ?? "Delete…", run: () => n.del!() }] : []),
]);
const keys = (e: KeyboardEvent, n: Node) => {
  if (editing()) return;
  const rows = [...document.querySelectorAll<HTMLElement>(".ptree .tn")], i = rows.indexOf(e.currentTarget as HTMLElement);
  const k = e.key;
  if (k === "ArrowDown" || k === "ArrowUp") { e.preventDefault(); rows[Math.max(0, Math.min(rows.length - 1, i + (k === "ArrowDown" ? 1 : -1)))]?.focus(); }
  else if (k === "Home" || k === "End") { e.preventDefault(); rows[k === "Home" ? 0 : rows.length - 1]?.focus(); }
  else if (k === "Enter" || k === " ") { e.preventDefault(); n.open(); }
  else if (k === "F2" && n.rename) { e.preventDefault(); setEditing(n.key); }
  else if (k === "Delete" && n.del) { e.preventDefault(); n.del(); }
  else if (k === "ContextMenu" || (k === "F10" && e.shiftKey)) { e.preventDefault(); const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); nodeMenu({ x: r.left + 20, y: r.bottom }, n); }
};
const Row = (p: { n: Node }) => {
  const done = (el: HTMLInputElement, keep: boolean) => { if (editing() !== p.n.key) return; setEditing(""); const v = el.value.trim(); if (keep && v && v !== p.n.label) p.n.rename?.(v); };
  return (
    <div class="tn" role="treeitem" tabindex="0" classList={{ on: !!p.n.on, muted: !!p.n.muted }} title={p.n.label} onClick={() => !editing() && p.n.open()}
      onDblClick={() => p.n.rename && setEditing(p.n.key)} onContextMenu={e => { e.preventDefault(); nodeMenu(e, p.n); }} onKeyDown={e => keys(e, p.n)}>
      <Icon n={p.n.icon} />
      <Show when={editing() === p.n.key} fallback={<span class="tl">{p.n.label}</span>}>
        <input class="tren" value={p.n.label} ref={el => setTimeout(() => { el.focus(); el.select(); })} onClick={e => e.stopPropagation()}
          onKeyDown={e => { e.stopPropagation(); if (e.key === "Enter") done(e.currentTarget, true); else if (e.key === "Escape") done(e.currentTarget, false); }} onBlur={e => done(e.currentTarget, true)} />
      </Show>
      <Show when={p.n.tag}><i class="ttag">{p.n.tag}</i></Show>
    </div>
  );
};
/** The project tree panel. */
export const ProjectTree = () => {
  const plan: () => Node = () => ({ key: "plan", label: P().name || tx("Untitled"), icon: "proj", on: ["gantt", "tracking"].includes(view()), open: () => C.view("gantt"),
    rename: (n: string) => act({ ProjectSet: { field: "name", value: n } }) });
  return (
    <aside class="ptree" role="tree" aria-label={tx("Project tree")}>
      <header><b>Project</b><span class="grow" /><button class="x" title="Close the project tree" onClick={() => setTreeOn(false)}>×</button></header>
      <div class="tbody">
        <Row n={plan()} />
        <Index each={sections()}>{sec => {
          const h = () => sec()[0], items = () => sec()[1];
          const closed = () => shut().includes(h()), many = () => items().length > CAP && !all().includes(h());
          return <Show when={items().length}><div class="tsec">
            <button class="tsh" aria-expanded={!closed()} onClick={() => setShut(closed() ? shut().filter(x => x !== h()) : [...shut(), h()])}><b>{closed() ? "▸" : "▾"}</b>{tx(h())}<span class="muted">{items().length}</span></button>
            <Show when={!closed()}>
              <Index each={many() ? items().slice(0, CAP) : items()}>{n => <Row n={n()} />}</Index>
              <Show when={many()}><button class="tmore" onClick={() => setAll([...all(), h()])}>{tx(`Show all ${items().length}`)}</button></Show>
            </Show>
          </div></Show>;
        }}</Index>
      </div>
    </aside>
  );
};
