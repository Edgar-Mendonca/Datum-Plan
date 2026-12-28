// Named layouts (View › Layouts): the view, table and columns, filter, group, sort, outline level and zoom saved
// under a name in the plan, the built-in ones (their dates follow the status date: the engine works them out),
// the plan's default layout (it opens with it), and copying a layout to another open plan.
import { batch, createSignal } from "solid-js";
import type { Layout, Out } from "./api";
import { allCols, setCols, table, useTable, filter, setFilter, ALL, group, setGroup, sort, setSort, level, setLevel, setCollapsed, zoom, setZoom, view, View, act, out, call, setOut, toast, openMenu, Item, fields, keepView } from "./store";
import { C } from "./cmds";
import { askText, askYes } from "./ui";
import { tx } from "./i18n";

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
export const saved = (): Layout[] => out()?.project.layouts?.list ?? [];
export const builtins = (): Layout[] => fields()?.layouts ?? [];
export const defaultLayout = () => out()?.project.layouts?.default ?? "";
export const isBuiltin = (n: string) => builtins().some(l => same(l.name, n));
export const findLayout = (n: string) => saved().find(l => same(l.name, n)) ?? builtins().find(l => same(l.name, n));
/** The layout last applied or saved in this plan's view (kept per plan, like its filter). */
export const [active, setActive] = createSignal("");
keepView("layout", active, setActive);

/** The window as it is now, as a layout. */
export const current = (name: string): Layout => ({ name, view: view() === "tracking" ? "tracking" : "gantt", table: table(), cols: allCols(), filter: filter(), group: group(), sort: sort(), level: level(), zoom: Math.round(zoom() * 1000) / 1000 });
/** Does the window show this layout (same table, filter, group, sort and outline)? */
const key = (l: Layout) => JSON.stringify([l.table, l.filter?.rules ?? [], l.group ?? [], l.sort ?? [], l.level ?? 0]);
export const showing = (l: Layout) => ["gantt", "tracking"].includes(view()) && key(l) === key(current(""));

/** Shows a layout: its view, table and columns, filter, group, sort, outline level and zoom. */
export const applyLayout = (l: Layout) => batch(() => {
  if (l.view && view() !== l.view) C.view(l.view as View);
  useTable(l.table || "Entry");
  if (l.cols?.length) setCols(l.cols);
  setFilter(l.filter?.rules?.length ? { ...l.filter, name: l.filter.name || l.name } : ALL);
  setGroup(l.group ?? []); setSort(l.sort ?? []); setCollapsed([]); setLevel(l.level ?? 0);
  if (l.zoom > 0) setZoom(l.zoom);
  setActive(l.name);
});
/** After a plan opens: its default layout, if it has one. */
export const openDefault = () => { const l = defaultLayout() && findLayout(defaultLayout()); if (l) applyLayout(l); };

/** Save Layout…: the window as it is, under a name (a saved name is replaced after asking). */
export const saveLayout = async () => {
  const n = (await askText("Save Layout", "Name", saved().some(l => same(l.name, active())) ? active() : ""))?.trim();
  if (!n) return;
  if (isBuiltin(n)) return toast(`${n} is a built-in layout: choose another name.`);
  const was = saved().find(l => same(l.name, n));
  if (was && !(await askYes("Save Layout", `Replace the layout ${was.name} with what the window shows now?`, "Replace"))) return;
  if (await act({ Layout: { old: null, layout: current(n) } })) { setActive(n); toast(`Layout ${n} saved in the plan.`, true); }
};
export const updateLayout = async (n: string) => { const l = findLayout(n); if (l && (await act({ Layout: { old: l.name, layout: current(l.name) } }))) { setActive(l.name); toast(`Layout ${l.name} updated.`, true); } };
export const renameLayout = async (n: string, to?: string) => {
  const l = saved().find(x => same(x.name, n));
  const name = (to ?? (await askText("Rename Layout", "Name", n)))?.trim();
  if (!l || !name || name === l.name) return;
  if (await act({ Layout: { old: l.name, layout: { ...l, name } } }) && same(active(), n)) setActive(name);
};
export const duplicateLayout = (n: string) => {
  const l = findLayout(n);
  if (!l) return;
  let k = 2, name = `${l.name} (copy)`;
  while (findLayout(name)) name = `${l.name} (copy ${k++})`;
  return act({ Layout: { old: null, layout: { ...l, name } } });
};
export const deleteLayout = async (n: string) => {
  if (await askYes("Delete Layout", `Delete the layout ${n}? The tasks and the plan's tables and filters stay as they are.`, "Delete") && await act({ Layout: { old: n, layout: null } }) && same(active(), n)) setActive("");
};
export const defaultTo = (n: string) => act({ LayoutDefault: { name: same(defaultLayout(), n) ? "" : n } });
/** Copies a saved layout into another open plan (its own Undo step there). */
export const copyLayout = async (n: string, k: number) => {
  const l = saved().find(x => same(x.name, n)), to = out()?.tabs[k]?.name ?? "";
  const o = l && await call<Out>("apply_to", { k, op: { Layout: { old: null, layout: l } } });
  if (o) { setOut(o); toast(`Layout ${l!.name} copied to ${to}. Save that plan to keep it.`, true); }
};

/** The commands for one layout (the Layouts menu and the project tree's right-click). */
export const layoutItems = (n: string): Item[] => {
  const own = saved().some(l => same(l.name, n)), others = (out()?.tabs ?? []).map((t, k) => [k, t.name] as [number, string]).filter(([k]) => k !== out()?.tab);
  return [
    { label: "Apply", run: () => { const l = findLayout(n); if (l) applyLayout(l); } },
    { label: "Update with Current View", off: !own, run: () => updateLayout(n) },
    { label: "Rename…", off: !own, run: () => renameLayout(n) },
    { label: "Duplicate", run: () => duplicateLayout(n) },
    { label: "Delete…", off: !own, run: () => deleteLayout(n) },
    "-",
    { label: same(defaultLayout(), n) ? "Clear Plan's Default" : "Set as Plan's Default", on: same(defaultLayout(), n), run: () => defaultTo(n) },
    { label: "Save to Views Library", off: !own, run: () => import("./viewlib").then(m => m.saveViews([["layout", n]])) },
    { label: "Copy to Another Plan", off: !own || !others.length, sub: own && others.length ? others.map(([k, t]) => ({ label: t, run: () => copyLayout(n, k) })) : undefined },
  ];
};
const entry = (l: Layout, builtin: boolean): Item => ({ label: `${builtin ? tx(l.name) : l.name}${same(defaultLayout(), l.name) ? ` (${tx("default")})` : ""}`, on: showing(l), run: () => applyLayout(l) });
/** View › Layouts ▾: the built-in and saved layouts, Save Layout…, and the commands for the layout in use. */
export const layoutsMenu = (e: MouseEvent) => {
  const n = active() && findLayout(active()) ? findLayout(active())!.name : "";
  openMenu(e, [
    ...builtins().map(l => entry(l, true)), ...(saved().length ? ["-" as const, ...saved().map(l => entry(l, false))] : []),
    "-", { label: "Save Layout…", icon: "layouts", run: saveLayout }, { label: "Views Library…", icon: "viewlib", run: () => import("./viewlib").then(m => m.viewsLibrary()) },
    ...(n ? [{ label: `${isBuiltin(n) ? tx(n) : n}: Layout Commands`, sub: layoutItems(n).filter(x => x === "-" || x.label !== "Apply") }] : []),
  ]);
};
