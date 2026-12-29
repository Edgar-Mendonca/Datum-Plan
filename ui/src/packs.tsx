// Report Packs (sidebar › Reports, Report › Report Packs): a pack is content items in order, a look
// and the outputs, saved by name in the plan (pack.rs). This page picks and orders the items, sets
// each one's options and previews the slides the engine builds; File types are written by the engine.
// Narrative boxes keep the user's words per reporting period (Op::Narrative); "Draft with AI" works only
// through the AI Link (the assistant reads narrative_context and writes a draft) or a copied request.
// A pack may take a company's own presentation and document as its style (kept in the plan; the window
// sees only the files' names), {placeholders} typed in its text are filled by the engine, and Save as
// Template writes a .dpack file the gallery offers in every plan (My templates, Shared templates).
import { For, Show, createEffect, createMemo, createResource, createSignal, on } from "solid-js";
import { act, call, out, P, tick, toast, kept, openMenu, opts, setOut, Item as MItem } from "./store";
import type { Out } from "./api";
import { Page } from "./views";
import { askText, askYes, Icon } from "./ui";
import { aiOn, aiLink } from "./ai";
import { tx, t, tl } from "./i18n";

export type PItem = { kind: string; title?: string; show?: string; unit?: string; base?: number; from?: string | null; to?: string | null; level?: number; src?: string; text?: string; one?: boolean; pair?: boolean; key?: string; no_status?: boolean };
export type Pack = { name: string; template?: string; look: string; out: string[]; title?: string; logos?: number[]; items: PItem[]; narr?: { key: string; period: string; text: string; draft?: boolean }[]; styles?: { kind: string; file: string }[]; charts?: string; period?: number };
type Uses = { file: string; kind: string; used: string[]; missing: string[]; alone?: string[] };
type Entry = { path: string; name: string; about: string; look: string; items: number; styles: string[]; shared: boolean };
type Gallery = { mine: Entry[]; shared: Entry[]; shared_dir: string; note: string };
type NBox = { item: number; key: string; topic: string; hint: string; period: string; label: string; draft: boolean; prev: string | null; prev_label: string };
type Kind = { key: string; group: string; name: string; about: string; opts: string; module: string };
type Look = { key: string; name: string; accent: string; dark: string; band: string; series: string[] };
type Template = { key: string; name: string; about: string; look: string; items: PItem[] };
type Figure = { label: string; value: string; note: string; st: string };
type Table = { head: string[]; rows: string[][]; w: number[]; num: boolean[]; marks: string[]; more: number };
type Chart = { kind: string; cats: string[]; series: { name: string; vals: (number | null)[]; role: string; line: boolean }[]; fmt: string; title: string; mark?: number | null; status?: string };
type Block = { t: "Figures"; items: Figure[] } | ({ t: "Table" } & Table) | ({ t: "Chart" } & Chart) | { t: "Picture"; svg: string; w: number; h: number } | { t: "Text"; paras: string[] };
type Slide = { item: number; kind: string; title: string; sub: string; blocks: Block[] };
export type Deck = { title: string; subtitle: string; project: string; status: string; look: string; logos: string[]; slides: Slide[]; notes: string[]; boxes?: NBox[]; uses?: Uses[]; own?: Look; unknown?: string[]; chart_own?: boolean };

export const packs = () => (P()?.packs ?? []) as Pack[];
const [cat] = createResource(() => call<{ kinds: Kind[]; looks: Look[]; templates: Template[]; topics: [string, string][]; fields: [string, string][] }>("pack_catalogue"));
/** The saved templates: the user's own and the shared folder's (read when the page asks). */
const [gal, { refetch: regal }] = createResource(() => call<Gallery>("pack_templates"));
const kindOf = (k: string) => cat()?.kinds.find(x => x.key === k);
/** An item's own name: a narrative box by its topic (as the engine titles it). */
const itemName = (x: PItem) => (x.kind === "narrative" ? cat()?.topics.find(t => t[0] === (x.src ?? ""))?.[1] : undefined) ?? kindOf(x.kind)?.name ?? x.kind;
const [cur, setCur] = kept("pack-cur", "");
const [draft, setDraft] = createSignal<Pack | null>(null);
const [saved, setSaved] = createSignal("");
const [selIt, setSelIt] = createSignal(-1);
/** The deck the preview shows (the narrative editor reads its boxes). */
const [shown, setShown] = createSignal<Deck | null>(null);
/** The labels writers add themselves, in the window's language. */
const OWN_WORDS = [tl("Contents"), tl("Status date"), tl("Page")];

/** The labels of a deck in the window's language, for the file. */
const words = (d: Deck) => {
  const w: Record<string, string> = {}, add = (s: string) => { const v = tx(s); if (s && v !== s) w[s] = v; };
  add(d.subtitle); OWN_WORDS.forEach(add);
  for (const s of d.slides) { add(s.title); for (const b of s.blocks) { if (b.t === "Figures") b.items.forEach(f => add(f.label)); if (b.t === "Table") b.head.forEach(add); if (b.t === "Chart") { add(b.title); b.series.forEach(x => add(x.name)); } } }
  return w;
};

/** Writes a pack in its outputs (presentation .pptx, document .docx): the engine builds it, the window gives its words. */
export const exportPack = async (k: Pack) => {
  const d = await call<Deck>("pack_build", { pack: k });
  if (!d) return;
  const paths = await call<string[] | null>("pack_export", { pack: k, words: words(d) });
  if (paths?.length) toast(t("Saved {0}", paths.join(", ")), true);
};
const OUTS: [string, string][] = [["pptx", tl("Presentation (.pptx)")], ["docx", tl("Document (.docx)")], ["pptx,docx", tl("Both")]];
const outLabel = (k: Pack) => (k.out ?? ["pptx"]).length > 1 ? tx("Export (.pptx and .docx)") : (k.out ?? [])[0] === "docx" ? tx("Document (.docx)") : tx("Presentation (.pptx)");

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
  const k: Pack = { name, template: tpl?.key, look: tpl?.look ?? "blue", out: ["pptx"], items: tpl ? tpl.items.map(x => ({ ...x, text: x.kind === "narrative" && x.text ? tx(x.text) : x.text })) : [{ kind: "title" }] };
  setDraft(k); setSaved(""); setSelIt(-1); setGallery(false);
};

const save = async () => {
  const k = draft(); if (!k) return;
  if (await act({ Pack: { old: saved() || null, pack: k } })) {
    // The engine gives new narrative boxes their keys: the pack as saved is the one edited now.
    const s = packs().find(x => x.name.toLowerCase() === k.name.trim().toLowerCase());
    if (s) setDraft(structuredClone(s));
    setSaved(s?.name ?? k.name); setCur(s?.name ?? k.name); toast("Report pack saved in the plan.", true);
  }
};
/** A pack's arrangement (its narrative text is the plan's and changes on its own). */
const shape = (k: Pack) => JSON.stringify({ ...k, narr: undefined });
const dirty = createMemo(() => { const k = draft(); if (!k) return false; const s = packs().find(x => x.name === saved()); return !s || shape(s) !== shape(k); });

/** The title or text field typed in last, where Insert placeholder puts its {name}. */
let lastField: HTMLInputElement | HTMLTextAreaElement | null = null;
const track = (e: FocusEvent) => { const el = e.target; if (el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && el.type === "text")) lastField = el; };
const insert = (name: string) => {
  const el = lastField;
  if (!el?.isConnected) { toast("Click in a title or a text first, then insert the placeholder there."); return; }
  const a = el.selectionStart ?? el.value.length, b = el.selectionEnd ?? a, x = `{${name}}`;
  el.value = el.value.slice(0, a) + x + el.value.slice(b);
  el.dispatchEvent(new Event("change", { bubbles: true }));
  el.focus(); el.setSelectionRange(a + x.length, a + x.length);
};
/** The placeholders: figures and names filled where typed, and items that take a paragraph of their own. */
const phMenu = (e: MouseEvent) => openMenu(e, [
  { label: tl("Figures and names"), sub: (cat()?.fields ?? []).map(([n]): MItem => ({ label: `{${n}}`, run: () => insert(n) })) },
  { label: tl("Items (on a line of their own, here or in your template's text)"), sub: (cat()?.kinds ?? []).filter(k => !["title", "heading", "text", "narrative", "dashboard", "sheet", "report"].includes(k.key)).map((k): MItem => ({ label: `{${tx(k.name)}}`, run: () => insert(k.name) })) },
]);

/** Chooses (or removes) the saved pack's company style of a kind: a presentation or a document file. */
const pickStyle = async (kind: string, remove = false) => {
  const o = await call<Out | null>("pack_style_file", { pack: saved(), kind, remove });
  if (!o) return;
  setOut(o);
  const s = packs().find(x => x.name === saved());
  if (s && draft()) setDraft({ ...draft()!, styles: s.styles });
};

/** A new pack in the plan from a saved template (with its company style), opened at once. */
const useTemplate = async (e: Entry) => {
  const r = await call<[Out, string]>("pack_template_use", { path: e.path });
  if (!r) return;
  setOut(r[0]);
  const k = packs().find(x => x.name === r[1]);
  if (k) { setDraft(structuredClone(k)); setSaved(k.name); setCur(k.name); setSelIt(-1); setGallery(false); toast(t("New pack “{0}” from the template.", k.name), true); }
};
/** Saves the pack as a template in My templates or the shared folder (asking before replacing one). */
const saveTemplate = async (shared: boolean) => {
  if (!saved() || dirty()) { toast("Save the pack first: a template is made from the pack as saved."); return; }
  const name = await askText("Save as Template", "Template name", draft()!.name);
  if (!name?.trim()) return;
  const args = { pack: saved(), name: name.trim(), about: draft()!.title ?? "", shared };
  let f = await call<string | null>("pack_template_save", { ...args, replace: false });
  if (f === null && (await askYes("Save as Template", t("A template is already called “{0}”. Replace it?", name.trim()), "Replace"))) f = await call<string | null>("pack_template_save", { ...args, replace: true });
  if (f) { toast(t("Template saved: {0}", f), true); regal(); }
};
const renameTemplate = async (e: Entry) => { const n = await askText("Rename template", "Template name", e.name); if (n?.trim() && n.trim() !== e.name) { await call("pack_template_edit", { path: e.path, name: n.trim() }); regal(); } };
const deleteTemplate = async (e: Entry) => { if (await askYes("Delete template", t("Delete the template “{0}”? Plans that used it keep their packs.", e.name), "Delete")) { await call("pack_template_edit", { path: e.path, name: null }); regal(); } };
const [gallery, setGallery] = createSignal(false);
/** Opens Report Packs on its template gallery (Tell Me: my templates, shared templates). */
export const openGallery = () => import("./store").then(m => { m.setView("packs"); regal(); setGallery(true); });

/** The template gallery: built-in templates, the user's own and the shared folder's; any starts a new pack. */
const GalleryView = () => <div class="pkgallery">
  <p class="muted">A report pack gathers what you report each period: pick a template to start, change anything, save it in the plan, and export it again next period in one click.</p>
  <h4>Built-in templates</h4>
  <div class="pkcards"><For each={cat()?.templates ?? []}>{x => <button class="pkcard" onClick={() => newPack(x)}><b>{tx(x.name)}</b><span>{tx(x.about)}</span><small>{t("{0} items · {1}", x.items.length, tx(cat()?.looks.find(l => l.key === x.look)?.name ?? ""))}</small></button>}</For>
    <button class="pkcard empty" onClick={() => newPack()}><b>Empty pack</b><span>Start with a title page and add what you need.</span></button></div>
  <h4>My templates</h4>
  <div class="pkcards"><For each={gal()?.mine ?? []} fallback={<p class="muted">Packs you keep with Save as Template appear here, in every plan.</p>}>{x => <div class="pkcard mine" role="button" tabindex="0" onClick={() => useTemplate(x)}><b>{x.name}</b><span>{x.about}</span><small>{t("{0} items", x.items)}{x.styles.length ? " · " + x.styles.join(", ") : ""}</small>
    <span class="pkcardbtns"><button class="ib" title="Rename" onClick={e => { e.stopPropagation(); renameTemplate(x); }}>✎</button><button class="ib" title="Delete" onClick={e => { e.stopPropagation(); deleteTemplate(x); }}>✕</button></span></div>}</For></div>
  <h4>Shared templates</h4>
  <Show when={gal()?.note}><p class="muted">{tx(gal()!.note)}</p></Show>
  <div class="pkcards"><For each={gal()?.shared ?? []} fallback={<Show when={!gal()?.note}><p class="muted">{gal()?.shared_dir ? tx("No templates in the shared folder yet.") : tx("Choose a shared template folder in File › Options (a network or synced folder) to see your team's templates here.")}</p></Show>}>{x => <button class="pkcard" onClick={() => useTemplate(x)}><b>{x.name} <span class="pkshared">{tx("Shared")}</span></b><span>{x.about}</span><small>{t("{0} items", x.items)}{x.styles.length ? " · " + x.styles.join(", ") : ""}</small></button>}</For></div>
</div>;

const SHOW: [string, string][] = [["", tl("Chart")], ["table", tl("Table")]];
const CHART_STYLES: [string, string][] = [["", tl("Company template")], ["pack", tl("Pack look")]];
const UNITS: [string, string][] = [["", tl("The plan's periods")], ["week", tl("Weekly")], ["month", tl("Monthly")]];

/** A small chart for the preview (the file has the real, editable chart): in the company template's
 *  chart look (its colours in order) or the pack's, with the status-date line where the engine puts it. */
const MiniChart = (p: { c: Chart; d: Deck }) => {
  const look = () => (p.d.chart_own ? p.d.own : undefined) ?? cat()?.looks.find(l => l.key === p.d.look) ?? cat()?.looks[0];
  const W = 320, H = 150, vals = () => p.c.series.flatMap(s => s.vals.filter((v): v is number => v !== null));
  const lo = () => Math.min(0, ...vals()), hi = () => Math.max(1, ...vals());
  const n = () => Math.max(1, p.c.cats.length);
  const y = (v: number) => H - 14 - ((v - lo()) / (hi() - lo() || 1)) * (H - 24);
  const col = (role: string, k: number) => { const s = look()?.series ?? ["0B5CAD"]; return "#" + ((p.d.chart_own ? undefined : { plan: s[0], actual: s[2], earned: s[2], forecast: s[1], cost: s[4] }[role]) ?? s[k % s.length]); };
  const sx = () => (((p.c.mark ?? 0) + 0.5) * W) / n();
  const bars = () => p.c.series.map((s, k) => [s, k] as const).filter(([s]) => p.c.kind !== "line" && !s.line);
  return <svg class="pkchart" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none">
    <line x1="0" x2={W} y1={y(0)} y2={y(0)} class="pkaxis" />
    <Show when={p.c.kind === "hbar"} fallback={<>
      <For each={bars()}>{([s, k]) => <For each={s.vals}>{(v, i) => v === null ? null : <rect x={(i() + 0.1 + (k * 0.8) / bars().length) * (W / n())} width={(0.8 / bars().length) * (W / n())} y={Math.min(y(v), y(0))} height={Math.abs(y(0) - y(v))} fill={col(s.role, k)} />}</For>}</For>
      <For each={p.c.series.map((s, k) => [s, k] as const).filter(([s]) => p.c.kind === "line" || s.line)}>{([s, k]) => <polyline fill="none" stroke={col(s.role, k)} stroke-width="2" stroke-dasharray={s.role === "forecast" ? "5 3" : undefined} points={s.vals.map((v, i) => (v === null ? "" : `${((i + 0.5) * W) / n()},${y(v)}`)).filter(Boolean).join(" ")} />}</For>
    </>}>
      <For each={p.c.series[0]?.vals ?? []}>{(v, i) => <rect x="0" y={(i() * H) / n() + 2} height={H / n() - 4} width={((v ?? 0) / hi()) * W} fill={col(p.c.series[0].role, 0)} />}</For>
    </Show>
    <Show when={p.c.status && p.c.mark != null}><g class="pkstatus"><line x1={sx()} x2={sx()} y1="4" y2={H - 14} /><text x={sx() + 3} y="11">{t("Status date {0}", p.c.status!.replace(/^Status date /, ""))}</text></g></Show>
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
    case "Text": return <div class="pktext"><For each={b.paras} fallback={<p class="muted pkempty">{tx("Nothing written for this period yet.")}</p>}>{x => <p classList={{ pkbul: /^[-•] /.test(x) }}>{x.replace(/^[-•] /, "")}</p>}</For></div>;
  }
};

/** One slide of the preview, drawn as the file lays it out. */
const SlideView = (p: { s: Slide; d: Deck; n: number }) => {
  const look = () => p.d.own ?? cat()?.looks.find(l => l.key === p.d.look);
  return <div class={`pkslide k-${p.s.kind}`} style={{ "--pk-accent": `#${look()?.accent ?? "0B5CAD"}`, "--pk-dark": `#${look()?.dark ?? "0A2540"}`, "--pk-band": `#${look()?.band ?? "EAF2FB"}` }} onClick={() => setSelIt(p.s.item)} classList={{ on: selIt() === p.s.item }}>
    <Show when={p.s.kind === "title"} fallback={<>
      <h3>{tx(p.s.title)}<Show when={p.d.boxes?.some(b => b.item === p.s.item && b.draft)}><span class="pkdraft">{tx("Draft")}</span></Show></h3><Show when={p.s.sub}><div class="pksub">{p.s.sub}</div></Show>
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
  createEffect(() => setShown(deck() ?? null));
  return <Show when={deck()}>{d => <>
    <Show when={d().uses?.length}><div class="pkuses"><For each={d().uses}>{u => <div>{t("Using your template {0}: {1}", u.file, u.used.map(tx).join(", "))}{u.missing.length ? "; " + u.missing.map(tx).join("; ") : ""}{u.alone?.length ? "; " + t("items placed in its text: {0}", u.alone.map(n => `{${n}}`).join(" ")) : ""}</div>}</For></div></Show>
    <Show when={d().notes.length}><div class="dwarn"><For each={d().notes}>{n => <div>{tx(n)}</div>}</For></div></Show>
    <Show when={d().unknown?.length}><div class="dwarn">{t("Placeholders nothing fills (left as typed): {0}", d().unknown!.map(n => `{${n}}`).join(" "))}</div></Show>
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

/** A narrative box's text for the period the status date is in: typed here (one Undo step each time
 *  it is kept), copied from the last period, or drafted by an assistant through the AI Link. */
const Narrative = (p: { it: PItem; n: number }) => {
  const box = () => shown()?.boxes?.find(b => b.item === p.n);
  const text = () => { const s = shown()?.slides.find(x => x.item === p.n && x.kind === "narrative"); const b = s?.blocks.find(b => b.t === "Text"); return b && b.t === "Text" ? b.paras.join("\n") : ""; };
  const savedBox = () => !dirty() && !!saved() && packs().some(k => k.name === saved() && k.items.some(x => x.kind === "narrative" && x.key === p.it.key));
  const [ask, setAsk] = createSignal(false);
  const [req, setReq] = createSignal("");
  const write = (t: string, draft = false) => { const b = box(); if (b) act({ Narrative: { pack: saved(), key: b.key, period: b.period, text: t, draft } }); };
  const copyPrev = () => { const b = box(); const prev = packs().find(k => k.name === saved())?.narr?.find(x => x.key === b?.key && x.period === b?.prev); if (prev) write(prev.text); };
  const draftAi = async () => { setAsk(!ask()); if (ask()) setReq((await call<string>("pack_request", { pack: saved(), key: p.it.key, linked: aiOn() })) ?? ""); };
  const copy = () => navigator.clipboard?.writeText(req()).then(() => toast("Request copied: paste it into your assistant.", true));
  return <div class="pknarr wide">
    <Show when={savedBox() && box()} fallback={<p class="muted">Save the pack to write this box's text.</p>}>{b => <>
      <div class="pknhead"><b>{t("Text for the period ending {0}", b().label)}</b><Show when={b().draft}><span class="pkdraft" title="Written by your assistant: read it, change what you like, then keep it">{tx("Draft")}</span></Show></div>
      <textarea rows="7" value={text()} placeholder={p.it.text || tx("Plain paragraphs; start a line with “- ” for a bullet.")} onChange={e => write(e.currentTarget.value)} />
      <div class="pknbtns">
        <Show when={b().draft}><button class="btn" onClick={() => write(text())} title="Keep the assistant's text as yours">Mark as reviewed</button></Show>
        <Show when={!text() && b().prev}><button class="btn" onClick={copyPrev}>{t("Copy from {0}", b().prev_label)}</button></Show>
        <button class="btn" classList={{ on: ask() }} onClick={draftAi} title="Your AI assistant drafts this box from the period's figures, through the AI Link; Datum Plan never calls an AI service itself">✎ Draft with AI</button>
      </div>
      <Show when={ask()}><div class="pkai">
        <Show when={aiOn()} fallback={<>
          <p>Datum Plan does not call an AI service itself. Connect your AI assistant through <b>Home › AI Link</b> and ask it to draft this box, or copy a ready request with this period's figures, paste it into any assistant, and paste its answer here.</p>
          <div class="pknbtns"><button class="btn pri" onClick={copy}>Copy request</button><button class="btn" onClick={() => aiLink()}>Set up the AI Link…</button></div>
        </>}>
          <p>The AI Link is on. Ask your assistant in its chat (it reads this period's figures and writes a draft here, one Undo step; nothing is exported):</p>
          <textarea class="pkreq" rows="3" readonly value={req()} />
          <div class="pknbtns"><button class="btn pri" onClick={copy}>Copy request</button></div>
        </Show>
      </div></Show>
    </>}</Show>
  </div>;
};

const Options = () => {
  const k = () => draft()!, i = () => selIt(), it = () => k().items[i()];
  const set = (x: Partial<PItem>) => setDraft({ ...k(), items: k().items.map((y, j) => (j === i() ? { ...y, ...x } : y)) });
  const has = (o: string) => (kindOf(it()?.kind)?.opts ?? "").split(",").some(x => x === o || x.startsWith(o + ":"));
  const src = () => (kindOf(it()?.kind)?.opts ?? "").split(",").find(x => x.startsWith("src:"))?.slice(4) ?? "";
  return <Show when={it()} fallback={<p class="muted">Click an item in the pack to set its options.</p>}>
    <div class="pkopts" onFocusIn={track}>
      <h4>{tx(kindOf(it().kind)?.name ?? it().kind)}<button class="btn sm pkph" title="Put a placeholder such as {Project}, {Status date} or {SPI} where you type, filled when the pack is written; {S-Curve} on a line of its own puts the item there" onClick={phMenu}>{"{ }"} Insert placeholder</button></h4>
      <label>Slide title<input placeholder={tx(itemName(it()))} value={it().title ?? ""} onChange={e => set({ title: e.currentTarget.value })} /></label>
      <Show when={has("show")}><label>Show as<select onChange={e => set({ show: e.currentTarget.value })}><For each={SHOW}>{([v, l]) => <option value={v} selected={(it().show ?? "") === v}>{tx(l)}</option>}</For></select></label></Show>
      <Show when={has("unit")}><label>Periods<select onChange={e => set({ unit: e.currentTarget.value })}><For each={UNITS}>{([v, l]) => <option value={v} selected={(it().unit ?? "") === v}>{tx(l)}</option>}</For></select></label></Show>
      <Show when={has("base")}><label>Baseline<select onChange={e => set({ base: +e.currentTarget.value })}><For each={[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]}>{n => <option value={n} selected={(it().base ?? 0) === n}>{n ? t("Baseline {0}", n) : tx("Baseline")}</option>}</For></select></label></Show>
      <Show when={has("level")}><label>{it().kind === "lookahead" ? tx("Weeks") : tx("Outline level")}<input type="number" min="0" max="12" value={it().level ?? 0} onChange={e => set({ level: Math.max(0, Math.min(12, +e.currentTarget.value || 0)) })} /></label></Show>
      <Show when={has("weeks")}><label>Weeks<input type="number" min="1" max="12" value={it().level || 3} onChange={e => set({ level: Math.max(1, Math.min(12, +e.currentTarget.value || 3)) })} /></label></Show>
      <Show when={has("range")}><label>From<input type="date" value={it().from ?? ""} onChange={e => set({ from: e.currentTarget.value || null })} /></label><label>To<input type="date" value={it().to ?? ""} onChange={e => set({ to: e.currentTarget.value || null })} /></label></Show>
      <Show when={src()}>{w => <label>Source<Show when={w() === "sheet"} fallback={<select onChange={e => set({ src: e.currentTarget.value })}><Show when={!sources(w()).length}><option value="">{tx("None in this plan")}</option></Show><For each={sources(w())}>{([v, l]) => <option value={v} selected={(it().src ?? "") === v}>{tx(l)}</option>}</For></select>}>
        <input placeholder={"Sheet1!A1:F20"} value={it().src ?? ""} onChange={e => set({ src: e.currentTarget.value })} /></Show></label>}</Show>
      <Show when={has("topic")}><label>Topic<select onChange={e => set({ src: e.currentTarget.value })}><For each={cat()?.topics ?? []}>{([v, l]) => <option value={v} selected={(it().src ?? "") === v}>{tx(l)}</option>}</For></select></label></Show>
      <Show when={has("text")}><label class="wide">Text<textarea rows="5" value={it().text ?? ""} onChange={e => set({ text: e.currentTarget.value })} /></label></Show>
      <Show when={has("hint")}><label class="wide">What to write here<input value={it().text ?? ""} placeholder={tx("A note for you and your assistant, not printed")} onChange={e => set({ text: e.currentTarget.value })} /></label></Show>
      <Show when={has("one")}><label class="chk"><input type="checkbox" checked={!!it().one} onChange={e => set({ one: e.currentTarget.checked })} />Keep to one slide</label></Show>
      <Show when={has("status")}><label class="chk" title="A dashed line at the status date, labelled with the date, on the chart in the files and here"><input type="checkbox" class="pkstat" checked={!it().no_status} onChange={e => set({ no_status: !e.currentTarget.checked || undefined })} />Status-date line</label></Show>
      <Show when={has("pair")}><label class="chk"><input type="checkbox" checked={!!it().pair} onChange={e => set({ pair: e.currentTarget.checked })} />Share a slide with the next item</label></Show>
      <Show when={it().kind === "narrative"}><Narrative it={it()} n={i()} /></Show>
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
  const add = (kind: string, at?: number) => {
    const its = [...k()!.items], n = at ?? its.length;
    let key: string | undefined; for (let j = 1; kind === "narrative" && !key; j++) if (!its.some(x => x.key === `n${j}`)) key = `n${j}`;
    its.splice(n, 0, key ? { kind, key } : { kind }); setK({ items: its }); setSelIt(n);
  };
  const remove = (n: number) => { setK({ items: k()!.items.filter((_, j) => j !== n) }); setSelIt(-1); };
  const [drag, setDrag] = createSignal<{ from?: number; kind?: string } | null>(null);
  const drop = (at: number) => { const d = drag(); setDrag(null); if (!d) return; if (d.kind) add(d.kind, at); else if (d.from !== undefined) move(d.from, at > d.from ? at - 1 : at); };
  const groups = createMemo(() => { const g: [string, Kind[]][] = []; for (const x of cat()?.kinds ?? []) { const e = g.find(y => y[0] === x.group); if (e) e[1].push(x); else g.push([x.group, [x]]); } return g; });
  const modOn = (m: string) => !m || (P()?.modules ?? []).includes(m);
  const open = async (name: string) => { if (dirty() && !(await askYes("Report Packs", "Leave the changes to this pack unsaved?", "Leave"))) return; const x = packs().find(y => y.name === name); if (x) { setDraft(structuredClone(x)); setSaved(x.name); setCur(x.name); setSelIt(-1); setGallery(false); } };
  const del = async () => { if (saved() && (await askYes("Delete report pack", t("Delete the report pack “{0}”?", saved()), "Delete"))) { await act({ Pack: { old: saved(), pack: null } }); setDraft(null); setSaved(""); } };
  const rename = async () => { const n = await askText("Rename report pack", "Name", k()!.name); if (n?.trim()) setK({ name: n.trim() }); };
  return (
    <Page title="Report Packs" help="packs" tools={<>
      <select class="pkpick" title="The plan's report packs" onChange={e => open(e.currentTarget.value)}><Show when={!saved()}><option value="" selected>{k() ? tx("Not saved yet") : tx("Choose a pack")}</option></Show><For each={packs()}>{x => <option value={x.name} selected={x.name === saved()}>{x.name}</option>}</For></select>
      <button class="btn" onClick={e => openMenu(e, [{ label: "Empty pack", run: () => newPack() }, "-", ...(cat()?.templates ?? []).map((x): MItem => ({ label: tx(x.name), run: () => newPack(x) })),
        ...(gal()?.mine.length ? ["-" as const, { label: tl("My templates"), sub: gal()!.mine.map((x): MItem => ({ label: x.name, run: () => useTemplate(x) })) }] : []),
        ...(gal()?.shared.length ? [{ label: tl("Shared templates"), sub: gal()!.shared.map((x): MItem => ({ label: x.name, run: () => useTemplate(x) })) }] : [])])}><Icon n="new" size={14} /> New</button>
      <button class="btn" classList={{ on: gallery() || !k() }} title="Built-in templates, your own and your team's shared ones" onClick={() => { regal(); setGallery(!gallery()); }}>Templates</button>
      <Show when={k()}><button class="btn" onClick={rename}>Rename</button><button class="btn" disabled={!saved()} onClick={del}>Delete</button><button class="btn" classList={{ pri: dirty() }} onClick={save}>Save</button>
        <button class="btn" disabled={!saved()} title="Keep this pack (its items, options, narrative boxes and company style, not its text) as a template for every plan" onClick={e => opts().packShared ? openMenu(e, [{ label: tl("In My templates…"), run: () => saveTemplate(false) }, { label: tl("In the shared folder…"), run: () => saveTemplate(true) }]) : saveTemplate(false)}>Save as Template</button>
        <button class="btn pri pkexport" onClick={() => exportPack(k()!)} title="Write the pack as a presentation (.pptx), a document (.docx) or both (Output): native charts and tables, pictures of the Gantt chart, WBS map and network"><Icon n="export" size={14} /> {outLabel(k()!)}</button></Show>
    </>}>
      <Show when={k() && !gallery()} fallback={<GalleryView />}>
        <div class="pkwrap">
          <div class="panel pkpicker">
            <div class="pkhead"><label>Look<select onChange={e => setK({ look: e.currentTarget.value })}><For each={cat()?.looks ?? []}>{l => <option value={l.key} selected={l.key === k()!.look}>{tx(l.name)}</option>}</For></select></label>
              <label>Subtitle<input placeholder={k()!.name} value={k()!.title ?? ""} onFocus={track} onChange={e => setK({ title: e.currentTarget.value })} /></label>
              <label>Output<select class="pkout" onChange={e => setK({ out: e.currentTarget.value.split(",") })}><For each={OUTS}>{([v, l]) => <option value={v} selected={(k()!.out ?? ["pptx"]).join(",") === v}>{tx(l)}</option>}</For></select></label>
              <label title="Report the plan as it is now, or a closed period: its key figures and change ledger as stored at the close, the same every time">Period<select class="pkperiod" onChange={e => setK({ period: +e.currentTarget.value || undefined })}><option value="0" selected={!k()!.period}>{tx("Now")}</option><For each={P().snapshots}>{(x, i) => <option value={i() + 1} selected={k()!.period === i() + 1}>{x.label || x.date || ""}</option>}</For></select></label></div>
            <div class="pkstyle"><span title="Your company's own presentation (.pptx, .potx) and document (.docx, .dotx): their master, layouts, styles, fonts, colours, header, footer and logo; the look above fills in what they lack">Company style</span>
              <For each={["pptx", "docx"]}>{kind => { const f = () => k()!.styles?.find(x => x.kind === kind); return <Show when={f()} fallback={<button class="btn sm" disabled={!saved() || dirty()} title={!saved() || dirty() ? tx("Save the pack first") : kind === "pptx" ? tx("Choose a presentation (.pptx or .potx) as this pack's style") : tx("Choose a document (.docx or .dotx) as this pack's style")} onClick={() => pickStyle(kind)}>{kind === "pptx" ? tx("Presentation template…") : tx("Document template…")}</button>}>
                <span class="pkfile" title={kind === "pptx" ? tx("Presentation style") : tx("Document style")}>{f()!.file}<button class="ib" title="Remove this company style" disabled={dirty()} onClick={() => pickStyle(kind, true)}>✕</button></span></Show>; }}</For>
              <Show when={k()!.styles?.length}><label title="Charts in your template's theme colours (in order), fonts and the style of its first chart, or in the pack's look">Chart style<select class="pkcharts" onChange={e => setK({ charts: e.currentTarget.value || undefined })}><For each={CHART_STYLES}>{([v, l]) => <option value={v} selected={(k()!.charts ?? "") === v}>{tx(l)}</option>}</For></select></label></Show></div>
            <div class="pkcols">
              <div class="pkavail"><h4>Available</h4><For each={groups()}>{([g, ks]) => <div class="pkgroup"><h5>{tx(g)}</h5><For each={ks}>{x => <div class="pkav" draggable={modOn(x.module)} classList={{ off: !modOn(x.module) }} title={tx(x.about) + (modOn(x.module) ? "" : "\n" + tx("Switch its module on first (Project › Modules)."))} onDragStart={() => setDrag({ kind: x.key })} onDblClick={() => modOn(x.module) && add(x.key)}>
                <span>{tx(x.name)}</span><button class="ib" disabled={!modOn(x.module)} title="Add to the pack" onClick={() => add(x.key)}>+</button></div>}</For></div>}</For></div>
              <div class="pkin" onDragOver={e => e.preventDefault()} onDrop={() => drop(k()!.items.length)}><h4>In this pack</h4>
                <For each={k()!.items} fallback={<p class="muted">Drag items here.</p>}>{(x, i) => <div class="pkit" draggable={true} classList={{ on: selIt() === i(), paired: !!x.pair }} onDragStart={e => { e.stopPropagation(); setDrag({ from: i() }); }} onDragOver={e => e.preventDefault()} onDrop={e => { e.stopPropagation(); drop(i()); }} onClick={() => setSelIt(i())}>
                  <span class="pkn">{i() + 1}</span><span class="grow">{x.title || tx(itemName(x))}</span>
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
