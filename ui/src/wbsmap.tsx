// The WBS map (sidebar › Plan › WBS Map): the plan's outline as a tree of boxes, every box a real task
// under a box for the plan. The engine (wbsmap.rs) lays the boxes out, folds the levels, works out the
// roll-ups and the coverage check; the window draws them and sends the edits: Tab a child, Enter a
// sibling, F2 rename, Delete, arrows to move about, drag a box onto another to move its branch (its
// middle: under it; its edges: before or after it). Each edit is one Undo step.
import { For, Show, createEffect, createMemo, createResource, createSignal, on } from "solid-js";
import { call, act, out, tick, query, setSel, kept, P, openMenu, toast } from "./store";
import { C, selectUid } from "./cmds";
import { Page } from "./views";
import { Seg, askYes } from "./ui";
import { series, COL, themed } from "./palette";
import { t, tx } from "./i18n";

type MNode = { uid: number; parent: number; id: number; wbs: string; name: string; x: number; y: number; depth: number; sum: boolean; ms: boolean; open: boolean; stack: boolean; hidden: number;
  line: string; dur: string; pct: number; cost: string; hours: number; status: number; crit: boolean; tone: number; hit: boolean; found: boolean; flag: string };
type Finding = { uid: number; id: number; name: string; kind: string };
type WMap = { nodes: MNode[]; w: number; h: number; bw: number; bh: number; depth: number; levels: number; legend: [string, string][]; findings: Finding[]; nowork: number; loose: number; tasks: number; capped: boolean; lost: boolean; found: number };

export const [dir, setDir] = kept("wbs-dir", "td");
export const [line, setLine] = kept("wbs-line", "dates");
export const [colour, setColour] = kept("wbs-colour", "status");
export const [pkg, setPkg] = kept("wbs-pkg", "1");
/** Levels open (null: as the engine chooses, two for a big plan), boxes folded the other way, the branch in focus: per plan shown. */
const [depth, setDepth] = createSignal<number | null>(null);
const [flip, setFlip] = createSignal<number[]>([]);
const [focus, setFocus] = createSignal(0);
const [find, setFind] = createSignal("");
const [reveal, setReveal] = createSignal(0);
const [zoom, setZoom] = kept("wbs-zoom", 1);
const [cur, setCur] = createSignal(0);
const [cov, setCov] = createSignal(false);
const STATUS: [string, keyof typeof COL][] = [["Not started", "grey"], ["In progress", "blue"], ["Complete", "green"], ["Late", "orange"]];
const CRIT: [string, keyof typeof COL][] = [["Not critical", "blue"], ["Critical", "red"]];
const FLAGS: Record<string, string> = { milestones: "Only milestones under it: no work", inactive: "Everything under it is inactive", loose: "Work not under a package at the chosen level" };

export const loadMap = () => call<WMap>("wbs_map", { o: { depth: depth(), flip: flip(), focus: focus(), dir: dir(), line: line(), color: colour(), pkg: +pkg(), filter: query().filter, find: find(), reveal: reveal() } });

export const WbsMapView = () => {
  // A plan of its own: another plan shown starts from its own levels.
  createEffect(on(() => out()?.tab, () => { setDepth(null); setFlip([]); setFocus(0); setReveal(0); }, { defer: true }));
  const [data] = createResource(() => [tick(), out()?.tab, JSON.stringify(query().filter), depth(), flip(), focus(), dir(), line(), colour(), pkg(), find(), reveal()] as const, loadMap);
  const m = () => data();
  const byUid = createMemo(() => new Map((m()?.nodes ?? []).map((n, k) => [n.uid, k])));
  const kids = createMemo(() => { const v: number[][] = (m()?.nodes ?? []).map(() => []); m()?.nodes.forEach((n, k) => { if (n.parent >= 0) v[n.parent].push(k); }); return v; });
  const fill = (n: MNode) => {
    const d = m()!; if (n.tone < 0) return "var(--line)";
    if (colour() === "status") return `var(--cs-${STATUS[n.tone][1]}, ${COL[STATUS[n.tone][1]]})`;
    if (colour() === "critical") return `var(--cs-${CRIT[n.tone][1]}, ${COL[CRIT[n.tone][1]]})`;
    const c = d.legend[n.tone]?.[1]; return c ? themed(c) : series()[n.tone % 6];
  };
  const legend = (): [string, string][] => colour() === "status" ? STATUS.map(([l, r]) => [tx(l), `var(--cs-${r}, ${COL[r]})`]) : colour() === "critical" ? CRIT.map(([l, r]) => [tx(l), `var(--cs-${r}, ${COL[r]})`])
    : (m()?.legend ?? []).slice(0, 24).map(([l, c], k) => [l, c ? themed(c) : series()[k % 6]]);
  // Folding, focus and moving about.
  const toggle = (n: MNode) => { if (!n.uid) return; setFlip(f => f.includes(n.uid) ? f.filter(x => x !== n.uid) : [...f, n.uid]); };
  const level = (d: number) => { setFlip([]); setDepth(d); };
  let wrap: HTMLDivElement | undefined;
  const show = (uid: number) => {
    const k = byUid().get(uid), d = m(); if (k === undefined || !d || !wrap) return;
    const n = d.nodes[k], z = zoom(), bw = d.bw * z, bh = d.bh * z;
    const x = n.x * z, y = n.y * z;
    if (x < wrap.scrollLeft || x + bw > wrap.scrollLeft + wrap.clientWidth) wrap.scrollLeft = x - (wrap.clientWidth - bw) / 2;
    if (y < wrap.scrollTop || y + bh > wrap.scrollTop + wrap.clientHeight) wrap.scrollTop = y - (wrap.clientHeight - bh) / 2;
  };
  const pick = (uid: number) => { setCur(uid); if (uid) setSel([uid]); queueMicrotask(() => show(uid)); };
  // A task asked for (search, a finding, a new task) is selected once it is shown.
  let want = 0, renameNew = 0;
  createEffect(on(data, d => {
    if (d?.lost) { setFocus(0); toast("The branch in focus is gone: the whole plan is shown."); return; }
    if (d && want && byUid().has(want)) { const u = want, r = renameNew === want; pick(u); if (r) queueMicrotask(() => rename(u)); want = renameNew = 0; }
  }));
  const go = (key: string) => {
    const d = m(); if (!d) return; const k = byUid().get(cur()) ?? 0, n = d.nodes[k], lr = dir() === "lr";
    const sib = n.parent >= 0 ? kids()[n.parent] : [0], at = sib.indexOf(k);
    const to = (j: number | undefined) => { if (j !== undefined && d.nodes[j]) pick(d.nodes[j].uid); };
    const [up, down, prev, next] = lr ? ["left", "right", "up", "down"] : ["up", "down", "left", "right"];
    key = key.slice(5).toLowerCase();
    if (key === up) to(n.parent >= 0 ? n.parent : undefined);
    else if (key === down) { if (!n.open && n.hidden) toggle(n); else to(kids()[k][0]); }
    else if (key === prev) to(sib[at - 1]);
    else if (key === next) to(sib[at + 1]);
  };
  // Edits: each one Undo step in the engine.
  const add = async (child: boolean) => {
    const d = m(); if (!d) return; const n = d.nodes[byUid().get(cur()) ?? 0], uid = P().next_uid;
    if (await act({ AddTask: { near: n.uid, child: child || !n.uid, name: tx("New task") } })) { want = renameNew = uid; setReveal(uid); }
  };
  const [edit, setEdit] = createSignal<{ uid: number; name: string } | null>(null);
  const rename = (uid: number) => { const k = byUid().get(uid); if (k === undefined || !uid) return; setEdit({ uid, name: m()!.nodes[k].name }); queueMicrotask(() => { const e = document.querySelector<HTMLInputElement>(".wbsedit"); e?.focus(); e?.select(); }); };
  const done = async (keep: boolean) => { const e = edit(); setEdit(null); wrap?.focus(); if (keep && e && e.name.trim()) await act({ Set: { uid: e.uid, field: "name", value: e.name.trim() } }); };
  const del = async (uid: number) => {
    const k = byUid().get(uid); if (k === undefined || !uid) return; const n = m()!.nodes[k];
    const under = n.open ? kids()[k].length : n.hidden;
    if (under && !(await askYes("Delete Branch", t("Delete “{0}” and the tasks under it? Ctrl+Z takes it back.", n.name), "Delete"))) return;
    const p = n.parent >= 0 ? m()!.nodes[n.parent].uid : 0;
    if (await act({ Delete: { uids: [uid] } })) { if (uid === focus()) setFocus(0); setCur(p); }
  };
  const move = async (uids: number[], to: number, place: string) => { if (await act({ MoveBranch: { uids, to, place } })) { want = uids[0]; setReveal(uids[0]); } };
  const key = (e: KeyboardEvent) => {
    if (edit() || (e.target as Element).closest("input, select")) return;
    const u = cur();
    if (e.key === "Tab") { e.preventDefault(); add(true); }
    else if (e.key === "Enter") { e.preventDefault(); add(false); }
    else if (e.key === "F2") { e.preventDefault(); rename(u); }
    else if (e.key === "Delete") { e.preventDefault(); del(u); }
    else if (e.key.startsWith("Arrow")) { e.preventDefault(); go(e.key); }
    else if (e.key === " " || e.key === "+" || e.key === "-") { e.preventDefault(); const k = byUid().get(u); if (k !== undefined) toggle(m()!.nodes[k]); }
  };
  const menu = (e: MouseEvent, n: MNode) => {
    e.preventDefault(); pick(n.uid);
    openMenu(e, [
      ...(n.uid ? [{ label: "Show in Gantt", run: () => { C.view("gantt"); setTimeout(() => selectUid(n.uid), 80); } }, { label: "Show in Network", run: () => { setSel([n.uid]); C.view("network"); } }, "-" as const] : []),
      { label: "Add Child Task", keys: "Tab", run: () => add(true) }, ...(n.uid ? [{ label: "Add Task After", keys: "Enter", run: () => add(false) }, { label: "Rename", keys: "F2", run: () => rename(n.uid) }, { label: "Delete Branch", keys: "Delete", run: () => del(n.uid) }] : []), "-" as const,
      ...(n.uid && n.sum ? [{ label: n.open ? "Fold" : "Unfold", run: () => toggle(n) }] : []),
      ...(n.uid && n.sum ? [{ label: "Focus on This Branch", run: () => { setFocus(n.uid); setFlip([]); } }] : []), ...(focus() ? [{ label: "Show the Whole Plan", run: () => setFocus(0) }] : []),
    ]);
  };
  // Drag a box onto another to move its branch; drag the background to move the view.
  const [drop, setDrop] = createSignal<{ uid: number; place: string } | null>(null);
  const placeAt = (e: MouseEvent, el: Element, n: MNode) => {
    if (!n.uid) return "child";
    const r = el.getBoundingClientRect(), f = dir() === "lr" ? (e.clientY - r.top) / r.height : (e.clientX - r.left) / r.width;
    return f < 0.25 ? "before" : f > 0.75 ? "after" : "child";
  };
  const down = (e: MouseEvent) => {
    if (e.button !== 0 || !wrap || edit()) return;
    const box = (e.target as Element).closest(".wbox") as SVGGElement | null, w = wrap, x0 = e.clientX, y0 = e.clientY, l0 = w.scrollLeft, t0 = w.scrollTop;
    if ((e.target as Element).closest(".wfold")) return;
    const from = box ? m()!.nodes[+box.dataset.k!] : null;
    if (from) pick(from.uid);
    let moved = false;
    const mv = (ev: MouseEvent) => {
      if (!moved && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 5) return;
      moved = true;
      if (!from) { w.style.cursor = "grabbing"; w.scrollLeft = l0 - (ev.clientX - x0); w.scrollTop = t0 - (ev.clientY - y0); return; }
      if (!from.uid) return;
      const el = (document.elementFromPoint(ev.clientX, ev.clientY) as Element | null)?.closest(".wbox") as SVGGElement | null;
      const n = el ? m()!.nodes[+el.dataset.k!] : null;
      setDrop(n && n.uid !== from.uid ? { uid: n.uid, place: placeAt(ev, el!, n) } : null);
    };
    const up = () => {
      w.style.cursor = ""; removeEventListener("mousemove", mv); removeEventListener("mouseup", up);
      const d = drop(); setDrop(null);
      if (moved && from?.uid && d) move([from.uid], d.uid, d.place);
    };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
    if (!box) e.preventDefault();
  };
  const zoomTo = (v: number) => setZoom(Math.round(Math.min(2, Math.max(0.05, v)) * 100) / 100);
  const fit = () => { const d = m(); if (!d || !wrap) return; zoomTo(Math.min((wrap.clientWidth - 24) / Math.max(1, d.w + 24), (wrap.clientHeight - 24) / Math.max(1, d.h + 24), 1)); wrap.scrollLeft = 0; wrap.scrollTop = 0; };
  const wheel = (e: WheelEvent) => { if (!e.ctrlKey) return; e.preventDefault(); zoomTo(zoom() * (e.deltaY < 0 ? 1.2 : 1 / 1.2)); };
  createEffect(on(data, d => { if (d && find().trim()) { const f = d.nodes.find(n => n.found); if (f && !want) show(f.uid); } }));
  const path = (d: WMap, n: MNode) => {
    const p = d.nodes[n.parent], W = d.bw, H = d.bh;
    if (p.stack) { const x = p.x + 10; return `M${x} ${p.y + H}V${n.y + H / 2}H${n.x}`; }
    if (dir() === "lr") { const mx = p.x + W + (n.x - p.x - W) / 2; return `M${p.x + W} ${p.y + H / 2}H${mx}V${n.y + H / 2}H${n.x}`; }
    const my = p.y + H + (n.y - p.y - H) / 2; return `M${p.x + W / 2} ${p.y + H}V${my}H${n.x + W / 2}V${n.y}`;
  };
  const cut = (s: string, w: number) => (s.length > w ? s.slice(0, w - 1) + "…" : s);
  const tip = (n: MNode) => [`${n.wbs ? n.wbs + " " : ""}${n.name}`, `${tx("Duration")}: ${n.dur}`, `${tx("% Complete")}: ${Math.round(n.pct)}%`, `${tx("Cost")}: ${n.cost}`, `${tx("Man-hours")}: ${Math.round(n.hours * 10) / 10}`, `${tx("Status")}: ${tx(STATUS[n.status][0])}`,
    ...(n.hidden ? [t("{0} tasks folded under it", n.hidden)] : []), ...(n.flag ? [tx(FLAGS[n.flag])] : [])].join("\n");
  return (
    <Page title="WBS Map" help="wbsmap" tools={<>
      <Seg value={dir()} set={setDir} options={[["td", "Top-down"], ["lr", "Left to right"]]} />
      <span class="seg wlevels" title="Show this many levels open"><For each={[1, 2, 3]}>{d => <button classList={{ on: m()?.depth === d && !flip().length }} onClick={() => level(d)}>{d}</button>}</For><button classList={{ on: m()?.depth === 0 && !flip().length }} onClick={() => level(0)}>All</button></span>
      <select title="The second line of each box" value={line()} onChange={e => setLine(e.currentTarget.value)}><option value="dates">Dates</option><option value="pct">% Complete</option><option value="cost">Cost</option><option value="dur">Duration</option><option value="hours">Man-hours</option></select>
      <select title="Colour the boxes by" value={colour()} onChange={e => setColour(e.currentTarget.value)}><option value="status">Colour: Status</option><option value="critical">Colour: Critical</option><option value="package">Colour: Package</option><For each={P().codes}>{c => <option value={`code:${c.name}`}>{t("Colour: {0}", c.name)}</option>}</For></select>
      <input class="wfind" type="search" placeholder="Find a task" value={find()} onChange={e => setFind(e.currentTarget.value)} />
      <button class="btn" title="Zoom out (Ctrl+wheel)" onClick={() => zoomTo(zoom() / 1.2)}>−</button><button class="btn" title="Zoom in (Ctrl+wheel)" onClick={() => zoomTo(zoom() * 1.2)}>+</button>
      <button class="btn" title="The whole map in the window" onClick={fit}>Fit</button>
      <button class="btn" classList={{ on: cov() }} title="Coverage check: summaries with no work under them, and work not under a package" onClick={() => setCov(!cov())}>Coverage<Show when={m() && m()!.nowork + m()!.loose}> ({m()!.nowork + m()!.loose})</Show></button>
    </>}>
      <Show when={m()} fallback={<p class="muted">Working out the map…</p>}>{_ => { const d = () => m()!; return (<>
        <div class="netleg wbsleg">
          <span class="wkeys"><For each={legend()}>{([l, c]) => <span><i style={{ background: c }} />{l}</span>}</For></span>
          <Show when={focus()}><button class="btn sm" onClick={() => setFocus(0)}>Show the Whole Plan</button></Show>
          <Show when={d().capped}><span class="muted">{t("Only the first levels are shown ({0} boxes): unfold a branch, or focus on one, to see more.", d().nodes.length)}</span></Show>
          <Show when={find().trim()}><span class="muted">{t("{0} found", d().found)}</span></Show>
          <span class="muted whint">Tab: child · Enter: next task · F2: rename · Delete · drag a box onto another to move its branch</span>
        </div>
        <Show when={cov()}><div class="wcov">
          <b>Packages at level</b> <select value={pkg()} onChange={e => setPkg(e.currentTarget.value)}><For each={["1", "2", "3", "4"]}>{l => <option value={l}>{l}</option>}</For></select>
          <span>{t("{0} summaries with no work under them · {1} tasks not under a package", d().nowork, d().loose)}</span>
          <Show when={!d().findings.length}><span class="muted">Every package has work, and all work is under a package.</span></Show>
          <ul><For each={d().findings}>{f => <li><button class="link" onClick={() => { want = f.uid; setReveal(f.uid); if (byUid().has(f.uid)) pick(f.uid); }}>{f.id}. {f.name}</button> <span class="muted">{tx(FLAGS[f.kind])}</span></li>}</For></ul>
        </div></Show>
        <div class="wbswrap" ref={wrap} tabIndex={0} onKeyDown={key} onMouseDown={down} onWheel={wheel}>
          <svg class="wbsmap" width={(d().w + 24) * zoom()} height={(d().h + 24) * zoom()} viewBox={`-12 -12 ${d().w + 24} ${d().h + 24}`}>
            <For each={d().nodes}>{n => n.parent >= 0 ? <path class="wedge" d={path(d(), n)} /> : null}</For>
            <For each={d().nodes}>{(n, k) => { const W = d().bw, H = d().bh; const dr = () => drop()?.uid === n.uid ? drop()!.place : "";
              return <g class="wbox" data-k={k()} data-uid={n.uid} transform={`translate(${n.x},${n.y})`} classList={{ sel: cur() === n.uid, sum: n.sum, top: n.parent < 0, ms: n.ms, dim: !!(query().filter.highlight && query().filter.rules.length && !n.hit && n.uid), found: n.found, flag: !!n.flag, [`drop-${dr()}`]: !!dr() }}
                onContextMenu={e => menu(e, n)} onDblClick={() => n.uid && rename(n.uid)}>
                <title>{tip(n)}</title>
                <rect class="wshape" width={W} height={H} rx={n.ms ? 14 : 3} />
                <rect class="wtone" width="5" height={H} style={{ fill: fill(n) }} />
                <text x="12" y="19" class="wname">{cut(`${n.wbs && n.uid ? n.wbs + " " : ""}${n.name}`, 26)}</text>
                <text x="12" y="37" class="wline">{cut(n.line, 30)}</text>
                <rect class="wbar" x="12" y={H - 9} width={W - 24} height="3" /><rect class="wdone" x="12" y={H - 9} width={(W - 24) * Math.min(100, Math.max(0, n.pct)) / 100} height="3" />
                <Show when={n.flag}><path class="wflag" d={`M${W - 14} 0H${W}V14z`}><title>{tx(FLAGS[n.flag])}</title></path></Show>
                <Show when={n.uid && (n.hidden || n.open && n.sum)}><g class="wfold" transform={`translate(${dir() === "lr" ? W : W / 2},${dir() === "lr" ? H / 2 : H})`} onClick={() => toggle(n)}>
                  <circle r="8" /><text y="3.5" text-anchor="middle">{n.open ? "−" : "+"}</text><title>{n.open ? tx("Fold") : t("Unfold: {0} tasks under it", n.hidden)}</title></g></Show>
                <Show when={!n.open && n.hidden}><text x={W - 8} y="37" text-anchor="end" class="wcount">{n.hidden}</text></Show>
              </g>; }}</For>
          </svg>
          <Show when={edit()}>{e => { const k = byUid().get(e().uid); const n = k === undefined ? null : d().nodes[k]; return n && <input class="wbsedit" value={e().name} style={{ left: `${(n.x + 12 + 8) * zoom()}px`, top: `${(n.y + 4 + 12) * zoom()}px`, width: `${(d().bw - 24) * zoom()}px` }}
            onInput={x => setEdit({ uid: e().uid, name: x.currentTarget.value })} onKeyDown={x => { if (x.key === "Enter") { x.preventDefault(); done(true); } else if (x.key === "Escape") { x.preventDefault(); done(false); } x.stopPropagation(); }} onBlur={() => done(true)} />; }}</Show>
        </div>
      </>); }}</Show>
    </Page>
  );
};
