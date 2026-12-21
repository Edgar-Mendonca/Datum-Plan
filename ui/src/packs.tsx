// Report Packs (sidebar › Reports, Report › Report Packs): a pack is content items in order, a look
// and the outputs, saved by name in the plan (pack.rs). This page picks and orders the items, sets
// each one's options and previews the slides the engine builds; File types are written by the engine.
import { For, Show, createEffect, createMemo, createResource, createSignal, on } from "solid-js";
import { act, call, out, P, tick, toast, kept, openMenu, Item as MItem } from "./store";
import { Page } from "./views";
import { askText, askYes, Icon } from "./ui";
import { tx, t, tl } from "./i18n";

export type PItem = { kind: string; title?: string; show?: string; unit?: string; base?: number; from?: string | null; to?: string | null; level?: number; src?: string; text?: string; one?: boolean; pair?: boolean };
export type Pack = { name: string; template?: string; look: string; out: string[]; title?: string; logos?: number[]; items: PItem[] };
type Kind = { key: string; group: string; name: string; about: string; opts: string; module: string };
type Look = { key: string; name: string; accent: string; dark: string; band: string; series: string[] };
type Template = { key: string; name: string; about: string; look: string; items: PItem[] };
type Figure = { label: string; value: string; note: string; st: string };
type Table = { head: string[]; rows: string[][]; w: number[]; num: boolean[]; marks: string[]; more: number };
type Chart = { kind: string; cats: string[]; series: { name: string; vals: (number | null)[]; role: string; line: boolean }[]; fmt: string; title: string };
type Block = { t: "Figures"; items: Figure[] } | ({ t: "Table" } & Table) | ({ t: "Chart" } & Chart) | { t: "Picture"; svg: string; w: number; h: number } | { t: "Text"; paras: string[] };
type Slide = { item: number; kind: string; title: string; sub: string; blocks: Block[] };
export type Deck = { title: string; subtitle: string; project: string; status: string; look: string; logos: string[]; slides: Slide[]; notes: string[] };

export const packs = () => (P()?.packs ?? []) as Pack[];
const [cat] = createResource(() => call<{ kinds: Kind[]; looks: Look[]; templates: Template[] }>("pack_catalogue"));
const kindOf = (k: string) => cat()?.kinds.find(x => x.key === k);
const [cur, setCur] = kept("pack-cur", "");
const [draft, setDraft] = createSignal<Pack | null>(null);
const [saved, setSaved] = createSignal("");
const [selIt, setSelIt] = createSignal(-1);

/** The labels of a deck in the window's language, for the file. */
const words = (d: Deck) => {
  const w: Record<string, string> = {}, add = (s: string) => { const v = tx(s); if (s && v !== s) w[s] = v; };
  add(d.subtitle);
  for (const s of d.slides) { add(s.title); for (const b of s.blocks) { if (b.t === "Figures") b.items.forEach(f => add(f.label)); if (b.t === "Table") b.head.forEach(add); if (b.t === "Chart") { add(b.title); b.series.forEach(x => add(x.name)); } } }
  return w;
};

/** Writes a pack as a presentation (.pptx): the engine builds it, the window gives its words. */
export const exportPack = async (k: Pack) => {
  const d = await call<Deck>("pack_build", { pack: k });
  if (!d) return;
  const path = await call<string | null>("pack_export", { pack: k, words: words(d) });
  if (path) toast(t("Saved {0}", path), true);
};

/** The Report Packs button's menu: each saved pack exported in one click. */
export const packMenu = (): MItem[] => [
  ...packs().map((k): MItem => ({ label: t("Export {0}", k.name), run: () => exportPack(k) })),
  ...(packs().length ? ["-" as const] : []),
  { label: "New report pack…", run: () => import("./store").then(s => { s.setView("packs"); newPack(); }) },
  { label: "Report Packs", run: () => import("./store").then(s => s.setView("packs")) },
];

const newPack = async (tpl?: Template) => {
  const base = tpl ? tx(tpl.name) : tx("Report pack");
  let name = base;
  for (let n = 2; packs().some(k => k.name.toLowerCase() === name.toLowerCase()); n++) name = `${base} ${n}`;
  const k: Pack = { name, template: tpl?.key, look: tpl?.look ?? "blue", out: ["pptx"], items: tpl ? tpl.items.map(x => ({ ...x })) : [{ kind: "title" }] };
  setDraft(k); setSaved(""); setSelIt(-1);
};

const save = async () => {
  const k = draft(); if (!k) return;
  if (await act({ Pack: { old: saved() || null, pack: k } })) { setSaved(k.name); setCur(k.name); toast("Report pack saved in the plan.", true); }
};
const dirty = createMemo(() => { const k = draft(); if (!k) return false; const s = packs().find(x => x.name === saved()); return !s || JSON.stringify(s) !== JSON.stringify(k); });

const SHOW: [string, string][] = [["", tl("Chart")], ["table", tl("Table")]];
const UNITS: [string, string][] = [["", tl("The plan's periods")], ["week", tl("Weekly")], ["month", tl("Monthly")]];

/** A small chart for the preview (the file has the real, editable chart). */
const MiniChart = (p: { c: Chart; d: Deck }) => {
  const look = () => cat()?.looks.find(l => l.key === p.d.look) ?? cat()?.looks[0];
  const W = 320, H = 150, vals = () => p.c.series.flatMap(s => s.vals.filter((v): v is number => v !== null));
  const lo = () => Math.min(0, ...vals()), hi = () => Math.max(1, ...vals());
  const n = () => Math.max(1, p.c.cats.length);
  const y = (v: number) => H - 14 - ((v - lo()) / (hi() - lo() || 1)) * (H - 24);
  const col = (role: string, k: number) => { const s = look()?.series ?? ["0B5CAD"]; return "#" + ({ plan: s[0], actual: s[2], earned: s[2], forecast: s[1], cost: s[4] }[role] ?? s[k % s.length]); };
  const bars = () => p.c.series.map((s, k) => [s, k] as const).filter(([s]) => p.c.kind !== "line" && !s.line);
  return <svg class="pkchart" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none">
    <line x1="0" x2={W} y1={y(0)} y2={y(0)} class="pkaxis" />
    <Show when={p.c.kind === "hbar"} fallback={<>
      <For each={bars()}>{([s, k]) => <For each={s.vals}>{(v, i) => v === null ? null : <rect x={(i() + 0.1 + (k * 0.8) / bars().length) * (W / n())} width={(0.8 / bars().length) * (W / n())} y={Math.min(y(v), y(0))} height={Math.abs(y(0) - y(v))} fill={col(s.role, k)} />}</For>}</For>
      <For each={p.c.series.map((s, k) => [s, k] as const).filter(([s]) => p.c.kind === "line" || s.line)}>{([s, k]) => <polyline fill="none" stroke={col(s.role, k)} stroke-width="2" stroke-dasharray={s.role === "forecast" ? "5 3" : undefined} points={s.vals.map((v, i) => (v === null ? "" : `${((i + 0.5) * W) / n()},${y(v)}`)).filter(Boolean).join(" ")} />}</For>
    </>}>
      <For each={p.c.series[0]?.vals ?? []}>{(v, i) => <rect x="0" y={(i() * H) / n() + 2} height={H / n() - 4} width={((v ?? 0) / hi()) * W} fill={col(p.c.series[0].role, 0)} />}</For>
    </Show>
  </svg>;
};

const BlockView = (p: { b: Block; d: Deck }) => {
  const b = p.b;
  switch (b.t) {
    case "Figures": return <div class="pkfigs"><For each={b.items}>{f => <div class={`pkfig ${f.st}`}><small>{tx(f.label)}</small><b>{f.value}</b><small>{f.note}</small></div>}</For></div>;
    case "Table": return <table class="pktbl"><thead><tr><For each={b.head}>{(h, j) => <th classList={{ r: b.num[j()] }}>{tx(h)}</th>}</For></tr></thead>
      <tbody><For each={b.rows.slice(0, 8)}>{(r, i) => <tr class={b.marks[i()]}><For each={r}>{(c, j) => <td classList={{ r: b.num[j()] }}>{c}</td>}</For></tr>}</For>
        <Show when={b.rows.length > 8 || b.more}><tr><td colspan={b.head.length} class="muted">{t("… {0} more rows", b.rows.length - 8 + b.more)}</td></tr></Show></tbody></table>;
    case "Chart": return <div class="pkch"><Show when={b.title}><small class="muted">{tx(b.title)}</small></Show><MiniChart c={b} d={p.d} /><div class="pkleg"><For each={b.series}>{s => <span>{tx(s.name)}</span>}</For></div></div>;
    case "Picture": return <div class="pkpic" innerHTML={b.svg} />;
    case "Text": return <div class="pktext"><For each={b.paras}>{x => <p>{x}</p>}</For></div>;
  }
};

/** One slide of the preview, drawn as the file lays it out. */
const SlideView = (p: { s: Slide; d: Deck; n: number }) => {
  const look = () => cat()?.looks.find(l => l.key === p.d.look);
  return <div class={`pkslide k-${p.s.kind}`} style={{ "--pk-accent": `#${look()?.accent ?? "0B5CAD"}`, "--pk-dark": `#${look()?.dark ?? "0A2540"}`, "--pk-band": `#${look()?.band ?? "EAF2FB"}` }} onClick={() => setSelIt(p.s.item)} classList={{ on: selIt() === p.s.item }}>
    <Show when={p.s.kind === "title"} fallback={<>
      <h3>{tx(p.s.title)}</h3><Show when={p.s.sub}><div class="pksub">{p.s.sub}</div></Show>
      <div class="pkbody" classList={{ two: p.s.blocks.length === 2 && p.s.blocks[0].t !== "Figures" }}><For each={p.s.blocks}>{b => <BlockView b={b} d={p.d} />}</For></div>
      <div class="pkfoot"><span>{p.d.project} · {p.d.title} · {p.d.status}</span><span>{p.n}</span></div>
    </>}>
      <div class="pktitle"><h2>{p.d.project}</h2><p>{tx(p.d.subtitle)}</p><p class="muted">{t("Status date {0}", p.d.status)}</p><div class="pklogos"><For each={p.d.logos}>{l => <img src={l} />}</For></div></div>
    </Show>
  </div>;
};

/** The slides of the pack being edited; printed as they are. */
export const PackSlides = () => {
  const [deck] = createResource(() => { const k = draft(); return k && [tick(), JSON.stringify(k)] as const; }, () => call<Deck>("pack_build", { pack: draft() }));
  return <Show when={deck()}>{d => <>
    <Show when={d().notes.length}><div class="dwarn"><For each={d().notes}>{n => <div>{tx(n)}</div>}</For></div></Show>
    <div class="pkslides"><For each={d().slides}>{(s, i) => <SlideView s={s} d={d()} n={i() + 1} />}</For></div>
  </>}</Show>;
};
export const PacksPrint = () => <section class="page"><PackSlides /></section>;

/** Sources an item can name: layouts, dashboards, sheets, reports and fixed choices. */
const sources = (what: string): [string, string][] => {
  const ui = P()?.ui ?? {};
  switch (what) {
    case "layout": return [["", tl("The whole plan")], ["Critical", tl("Critical path")], ...["3-Week Look-ahead", "Late Against Baseline", "Milestones", "This Period"].map((n): [string, string] => [n, n]), ...(P()?.layouts?.list ?? []).map((l: { name: string }): [string, string] => [l.name, l.name])];
    case "network": return [["", tl("The critical path (the whole plan when small)")], ["all", tl("The whole plan")]];
    case "changes": return [["period", tl("Since the last closed period")], ["baseline", tl("Against the baseline")]];
    case "dashboard": return ((ui.dashboards ?? []) as { name: string }[]).map(d => [d.name, d.name]);
    case "report": return ((ui.reports ?? []) as { name: string }[]).map(d => [d.name, d.name]);
    default: return [];
  }
};

const Options = () => {
  const k = () => draft()!, i = () => selIt(), it = () => k().items[i()];
  const set = (x: Partial<PItem>) => setDraft({ ...k(), items: k().items.map((y, j) => (j === i() ? { ...y, ...x } : y)) });
  const has = (o: string) => (kindOf(it()?.kind)?.opts ?? "").split(",").some(x => x === o || x.startsWith(o + ":"));
  const src = () => (kindOf(it()?.kind)?.opts ?? "").split(",").find(x => x.startsWith("src:"))?.slice(4) ?? "";
  return <Show when={it()} fallback={<p class="muted">Click an item in the pack to set its options.</p>}>
    <div class="pkopts">
      <h4>{tx(kindOf(it().kind)?.name ?? it().kind)}</h4>
      <label>Slide title<input placeholder={tx(kindOf(it().kind)?.name ?? "")} value={it().title ?? ""} onChange={e => set({ title: e.currentTarget.value })} /></label>
      <Show when={has("show")}><label>Show as<select onChange={e => set({ show: e.currentTarget.value })}><For each={SHOW}>{([v, l]) => <option value={v} selected={(it().show ?? "") === v}>{tx(l)}</option>}</For></select></label></Show>
      <Show when={has("unit")}><label>Periods<select onChange={e => set({ unit: e.currentTarget.value })}><For each={UNITS}>{([v, l]) => <option value={v} selected={(it().unit ?? "") === v}>{tx(l)}</option>}</For></select></label></Show>
      <Show when={has("base")}><label>Baseline<select onChange={e => set({ base: +e.currentTarget.value })}><For each={[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]}>{n => <option value={n} selected={(it().base ?? 0) === n}>{n ? t("Baseline {0}", n) : tx("Baseline")}</option>}</For></select></label></Show>
      <Show when={has("level")}><label>{it().kind === "lookahead" ? tx("Weeks") : tx("Outline level")}<input type="number" min="0" max="12" value={it().level ?? 0} onChange={e => set({ level: Math.max(0, Math.min(12, +e.currentTarget.value || 0)) })} /></label></Show>
      <Show when={has("weeks")}><label>Weeks<input type="number" min="1" max="12" value={it().level || 3} onChange={e => set({ level: Math.max(1, Math.min(12, +e.currentTarget.value || 3)) })} /></label></Show>
      <Show when={has("range")}><label>From<input type="date" value={it().from ?? ""} onChange={e => set({ from: e.currentTarget.value || null })} /></label><label>To<input type="date" value={it().to ?? ""} onChange={e => set({ to: e.currentTarget.value || null })} /></label></Show>
      <Show when={src()}>{w => <label>Source<Show when={w() === "sheet"} fallback={<select onChange={e => set({ src: e.currentTarget.value })}><Show when={!sources(w()).length}><option value="">{tx("None in this plan")}</option></Show><For each={sources(w())}>{([v, l]) => <option value={v} selected={(it().src ?? "") === v}>{tx(l)}</option>}</For></select>}>
        <input placeholder={"Sheet1!A1:F20"} value={it().src ?? ""} onChange={e => set({ src: e.currentTarget.value })} /></Show></label>}</Show>
      <Show when={has("text")}><label class="wide">Text<textarea rows="5" value={it().text ?? ""} onChange={e => set({ text: e.currentTarget.value })} /></label></Show>
      <Show when={has("one")}><label class="chk"><input type="checkbox" checked={!!it().one} onChange={e => set({ one: e.currentTarget.checked })} />Keep to one slide</label></Show>
      <Show when={has("pair")}><label class="chk"><input type="checkbox" checked={!!it().pair} onChange={e => set({ pair: e.currentTarget.checked })} />Share a slide with the next item</label></Show>
    </div>
  </Show>;
};

export const PacksView = () => {
  // The pack shown: the one last open, else the first saved; none: the template gallery.
  createEffect(on(() => [out()?.tab, packs().length] as const, () => {
    const k = packs().find(x => x.name === cur()) ?? packs()[0];
    if (k && (!draft() || !packs().some(x => x.name === saved()))) { setDraft(structuredClone(k)); setSaved(k.name); }
    else if (!k && saved()) { setDraft(null); setSaved(""); }
  }));
  const k = () => draft();
  const setK = (x: Partial<Pack>) => setDraft({ ...k()!, ...x });
  const move = (from: number, to: number) => { const its = [...k()!.items]; if (to < 0 || to >= its.length) return; const [x] = its.splice(from, 1); its.splice(to, 0, x); setK({ items: its }); setSelIt(to); };
  const add = (kind: string, at?: number) => { const its = [...k()!.items], n = at ?? its.length; its.splice(n, 0, { kind }); setK({ items: its }); setSelIt(n); };
  const remove = (n: number) => { setK({ items: k()!.items.filter((_, j) => j !== n) }); setSelIt(-1); };
  const [drag, setDrag] = createSignal<{ from?: number; kind?: string } | null>(null);
  const drop = (at: number) => { const d = drag(); setDrag(null); if (!d) return; if (d.kind) add(d.kind, at); else if (d.from !== undefined) move(d.from, at > d.from ? at - 1 : at); };
  const groups = createMemo(() => { const g: [string, Kind[]][] = []; for (const x of cat()?.kinds ?? []) { const e = g.find(y => y[0] === x.group); if (e) e[1].push(x); else g.push([x.group, [x]]); } return g; });
  const modOn = (m: string) => !m || (P()?.modules ?? []).includes(m);
  const open = async (name: string) => { if (dirty() && !(await askYes("Report Packs", "Leave the changes to this pack unsaved?", "Leave"))) return; const x = packs().find(y => y.name === name); if (x) { setDraft(structuredClone(x)); setSaved(x.name); setCur(x.name); setSelIt(-1); } };
  const del = async () => { if (saved() && (await askYes("Delete report pack", t("Delete the report pack “{0}”?", saved()), "Delete"))) { await act({ Pack: { old: saved(), pack: null } }); setDraft(null); setSaved(""); } };
  const rename = async () => { const n = await askText("Rename report pack", "Name", k()!.name); if (n?.trim()) setK({ name: n.trim() }); };
  return (
    <Page title="Report Packs" help="packs" tools={<>
      <select class="pkpick" title="The plan's report packs" onChange={e => open(e.currentTarget.value)}><Show when={!saved()}><option value="" selected>{k() ? tx("Not saved yet") : tx("Choose a pack")}</option></Show><For each={packs()}>{x => <option value={x.name} selected={x.name === saved()}>{x.name}</option>}</For></select>
      <button class="btn" onClick={e => openMenu(e, [{ label: "Empty pack", run: () => newPack() }, "-", ...(cat()?.templates ?? []).map((x): MItem => ({ label: tx(x.name), run: () => newPack(x) }))])}><Icon n="new" size={14} /> New</button>
      <Show when={k()}><button class="btn" onClick={rename}>Rename</button><button class="btn" disabled={!saved()} onClick={del}>Delete</button><button class="btn" classList={{ pri: dirty() }} onClick={save}>Save</button>
        <button class="btn pri pkexport" onClick={() => exportPack(k()!)} title="Write the pack as a presentation (.pptx): native charts and tables, pictures of the Gantt chart, WBS map and network"><Icon n="export" size={14} /> Presentation (.pptx)</button></Show>
    </>}>
      <Show when={k()} fallback={<div class="pkgallery">
        <p class="muted">A report pack gathers what you report each period: pick a template to start, change anything, save it in the plan, and export it again next period in one click.</p>
        <div class="pkcards"><For each={cat()?.templates ?? []}>{x => <button class="pkcard" onClick={() => newPack(x)}><b>{tx(x.name)}</b><span>{tx(x.about)}</span><small>{t("{0} items · {1}", x.items.length, tx(cat()?.looks.find(l => l.key === x.look)?.name ?? ""))}</small></button>}</For>
          <button class="pkcard empty" onClick={() => newPack()}><b>Empty pack</b><span>Start with a title page and add what you need.</span></button></div>
      </div>}>
        <div class="pkwrap">
          <div class="panel pkpicker">
            <div class="pkhead"><label>Look<select onChange={e => setK({ look: e.currentTarget.value })}><For each={cat()?.looks ?? []}>{l => <option value={l.key} selected={l.key === k()!.look}>{tx(l.name)}</option>}</For></select></label>
              <label>Subtitle<input placeholder={k()!.name} value={k()!.title ?? ""} onChange={e => setK({ title: e.currentTarget.value })} /></label></div>
            <div class="pkcols">
              <div class="pkavail"><h4>Available</h4><For each={groups()}>{([g, ks]) => <div class="pkgroup"><h5>{tx(g)}</h5><For each={ks}>{x => <div class="pkav" draggable={modOn(x.module)} classList={{ off: !modOn(x.module) }} title={tx(x.about) + (modOn(x.module) ? "" : "\n" + tx("Switch its module on first (Project › Modules)."))} onDragStart={() => setDrag({ kind: x.key })} onDblClick={() => modOn(x.module) && add(x.key)}>
                <span>{tx(x.name)}</span><button class="ib" disabled={!modOn(x.module)} title="Add to the pack" onClick={() => add(x.key)}>+</button></div>}</For></div>}</For></div>
              <div class="pkin" onDragOver={e => e.preventDefault()} onDrop={() => drop(k()!.items.length)}><h4>In this pack</h4>
                <For each={k()!.items} fallback={<p class="muted">Drag items here.</p>}>{(x, i) => <div class="pkit" draggable={true} classList={{ on: selIt() === i(), paired: !!x.pair }} onDragStart={e => { e.stopPropagation(); setDrag({ from: i() }); }} onDragOver={e => e.preventDefault()} onDrop={e => { e.stopPropagation(); drop(i()); }} onClick={() => setSelIt(i())}>
                  <span class="pkn">{i() + 1}</span><span class="grow">{x.title || tx(kindOf(x.kind)?.name ?? x.kind)}</span>
                  <button class="ib" title="Move up" onClick={e => { e.stopPropagation(); move(i(), i() - 1); }}>↑</button><button class="ib" title="Move down" onClick={e => { e.stopPropagation(); move(i(), i() + 1); }}>↓</button><button class="ib" title="Remove from the pack" onClick={e => { e.stopPropagation(); remove(i()); }}>✕</button></div>}</For>
              </div>
            </div>
            <Options />
          </div>
          <div class="pkprev"><PackSlides /></div>
        </div>
      </Show>
    </Page>
  );
};
