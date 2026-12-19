// KeyTips: press and release Alt to show a letter on each ribbon tab; the letter opens the tab and shows letters on
// its commands; the command's letters run it. Esc steps back a level; Alt again, a click or another key closes them.
// Letters stay A–Z in every language; a command's letters come from its English name.
import { For, Show, createSignal, onMount, onCleanup } from "solid-js";
import { dialogs } from "./store";

/** The tabs' letters (File and the contextual tabs included). */
export const TAB_KEYS: Record<string, string> = { task: "H", schedule: "S", progress: "P", resource: "R", report: "T", project: "J", view: "W", format: "O", sheet: "E", chart: "C", help: "Y" };
type Tip = { k: string; el: HTMLElement; l: string; x: number; y: number };
const [tips, setTips] = createSignal<Tip[]>([]);
const [typed, setTyped] = createSignal("");
let level = 0;
const shown = (el: HTMLElement) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && getComputedStyle(el).visibility !== "hidden"; };
const at = (el: HTMLElement, l: string, k: string, big = false): Tip => { const r = el.getBoundingClientRect(); return { k, el, l, x: big ? r.left + r.width / 2 : r.left + Math.min(12, r.width / 2), y: r.bottom - 7 }; };
/** Letters for each command, none the start of another: one letter where it is the only name starting with it, else two. */
export const codes = (names: string[]) => {
  const ab = (n: string) => n.toUpperCase().replace(/[^A-Z0-9]/g, "");
  const first = names.map(n => ab(n)[0] ?? ""), out: string[] = [], used = new Set<string>();
  const free = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("").filter(c => !first.includes(c));
  names.forEach((_, i) => { if (!first[i]) first[i] = free.shift() ?? "Z"; });
  names.forEach((n, i) => {
    const f = first[i];
    if (first.filter(x => x === f).length === 1) { out.push(f); return; }
    const k = [...ab(n).slice(1), ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ123456789"].map(c => f + c).find(c => !used.has(c)) ?? f;
    used.add(k); out.push(k);
  });
  return out;
};
const scanTabs = () => setTips([...document.querySelectorAll<HTMLElement>(".tabs [data-kt]")].filter(shown).map(el => at(el, el.textContent ?? "", el.dataset.kt!, true)));
/** The commands in sight on the ribbon: buttons (one per split button), tick boxes, the small format buttons and folded groups. */
const scanRibbon = () => {
  const els: [HTMLElement, string, boolean][] = [];
  const open = document.querySelector<HTMLElement>(".ribbon .grp.open .items");
  for (const el of (open ?? document.querySelector<HTMLElement>(".ribbon"))?.querySelectorAll<HTMLElement>(".rbw, label.chk, .fontg button, .fontg select, .pcts button, .swatch, .gfold") ?? []) {
    if (el.closest(".rbw") && !el.classList.contains("rbw")) continue;
    const t = el.classList.contains("rbw") ? el.querySelector<HTMLElement>(".rb.top") ?? el.querySelector<HTMLElement>("button.rb") : el;
    if (!t || !shown(t) || (t as HTMLButtonElement).disabled) continue;
    els.push([t, el.dataset.l || (el.classList.contains("gfold") ? el.title : "") || el.title || el.textContent?.trim() || "", el.classList.contains("big")]);
  }
  const ks = codes(els.map(e => e[1]));
  setTips(els.map(([el, l, big], i) => at(el, l, ks[i], big)));
};
const stop = () => { level = 0; setTyped(""); setTips([]); };
const start = () => { level = 1; setTyped(""); scanTabs(); };
const back = () => (level === 2 ? start() : stop());
const run = (t: Tip) => {
  setTyped("");
  if (level === 1) {
    if (t.el.classList.contains("file")) { stop(); t.el.click(); return; }
    t.el.click(); level = 2; setTips([]); setTimeout(scanRibbon, 60); return;
  }
  if (t.el.classList.contains("gfold")) { t.el.click(); setTips([]); setTimeout(scanRibbon, 60); return; }
  stop();
  if (t.el instanceof HTMLSelectElement) { t.el.focus(); t.el.showPicker?.(); } else t.el.click();
};
const typing = (t: EventTarget | null) => !!(t as HTMLElement | null)?.closest?.("input, textarea, select, [contenteditable]");
export const keyTipsOn = () => level > 0;
export const KeyTips = () => {
  let alone = false;
  const down = (e: KeyboardEvent) => {
    if (e.key === "Alt") { alone = !e.ctrlKey && !e.metaKey && !e.shiftKey; if (level) { e.preventDefault(); e.stopImmediatePropagation(); stop(); alone = false; } return; }
    alone = false;
    if (!level) return;
    e.preventDefault(); e.stopImmediatePropagation();
    if (e.key === "Escape") return back();
    const c = e.key.length === 1 && !e.ctrlKey && !e.metaKey ? e.key.toUpperCase() : "";
    if (!/^[A-Z0-9]$/.test(c)) { if (!["Shift", "CapsLock"].includes(e.key)) stop(); return; }
    const k = typed() + c, m = tips().filter(t => t.k.startsWith(k));
    if (!m.length) return;
    const hit = m.find(t => t.k === k);
    if (hit) run(hit); else setTyped(k);
  };
  const up = (e: KeyboardEvent) => {
    if (e.key !== "Alt" || !alone) return;
    alone = false;
    if (dialogs().length || typing(document.activeElement) || document.querySelector(".menu, .bs")) return;
    e.preventDefault(); start();
  };
  const off = () => { alone = false; if (level) stop(); };
  onMount(() => { document.addEventListener("keydown", down, true); document.addEventListener("keyup", up, true); document.addEventListener("mousedown", off, true); addEventListener("blur", off); addEventListener("resize", off); });
  onCleanup(() => { document.removeEventListener("keydown", down, true); document.removeEventListener("keyup", up, true); document.removeEventListener("mousedown", off, true); removeEventListener("blur", off); removeEventListener("resize", off); });
  return <Show when={tips().length}><div class="ktl"><For each={tips()}>{t => <span class="kt" classList={{ dim: !t.k.startsWith(typed()) }} data-l={t.l} style={{ left: `${t.x}px`, top: `${t.y}px` }}>{t.k}</span>}</For></div></Show>;
};
