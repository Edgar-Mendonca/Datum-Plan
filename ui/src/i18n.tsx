// Languages. The window is written in English; ui/src/i18n/<lang>.json give the other languages, loaded when chosen.
// A build step (scripts/i18n.cjs, through ui/vite.config.ts) wraps JSX text and text attributes in t(); text kept in
// lists or variables is translated where it is drawn (t), and text that arrives from the engine by matching (tx).
// Column and field names and the scheduling codes ("terms") stay English unless Options › Language says otherwise.
import { createSignal, createContext, useContext, JSX } from "solid-js";

export const LANGS: [string, string][] = [["en", "English"], ["zh-CN", "简体中文"], ["ja", "日本語"], ["fr", "Français"], ["es", "Español"]];
type Cat = { terms: Record<string, string>; ui: Record<string, string>; engine: Record<string, string> };
type Book = { text: Map<string, string>; terms: Map<string, string>; pats: [RegExp, string, boolean][]; memo: Map<string, string> };
const files = import.meta.glob<Cat>(["./i18n/*.json", "!./i18n/en.json"], { import: "default" });

const [lang, setLangRaw] = createSignal("en");
const [books, setBooks] = createSignal<Record<string, Book>>({});
/** The window's language, and whether column names and scheduling terms are translated too. */
export { lang };
export const [termsOn, setTermsOn] = createSignal(false);
/** Month and day names in the chosen language (the date format itself never changes). */
export const [datesOn, setDatesOn] = createSignal(false);

const esc = (s: string) => s.replace(/[.*+?^$()|[\]\\]/g, "\\$&");
/** A key with {0}, {1}… as a pattern that finds the values in a finished text. */
const pat = (k: string): RegExp => new RegExp("^" + k.split(/(\{\d+\})/).map(p => (/^\{\d+\}$/.test(p) ? "([\\s\\S]+?)" : esc(p))).join("") + "$");
const book = (c: Cat): Book => {
  const text = new Map<string, string>(), terms = new Map<string, string>(), pats: [RegExp, string, boolean][] = [];
  // An empty translation is a real one (an English plural ending that the language does without).
  for (const [k, v] of Object.entries(c.ui ?? {})) text.set(k, v);
  for (const [k, v] of Object.entries(c.engine ?? {})) if (!text.has(k)) text.set(k, v);
  for (const [k, v] of Object.entries(c.terms ?? {})) terms.set(k, v);
  // A pattern needs words of its own ("{0} days"), so that "{0} {1}" never rewrites a user's text.
  for (const [m, term] of [[text, false], [terms, true]] as const) for (const [k, v] of m) if (/\{\d+\}/.test(k) && (k.replace(/\{\d+\}/g, "").match(/[A-Za-z]/g)?.length ?? 0) >= 3) pats.push([pat(k), v, term]);
  return { text, terms, pats, memo: new Map() };
};
/** Loads a language (English needs nothing). */
export const loadLang = async (l: string) => {
  if (l === "en" || books()[l]) return;
  const f = files[`./i18n/${l}.json`];
  if (f) { const c = await f(); setBooks(b => ({ ...b, [l]: book(c) })); }
};
/** Shows the window in a language at once (no restart). */
export const setLang = async (l: string) => {
  if (!LANGS.some(x => x[0] === l)) l = "en";
  await loadLang(l);
  setLangRaw(l);
  document.documentElement.lang = l;
};

/** Printed pages can use their own language (Page Setup › Language): the pages inside take it, and follow when it changes. */
const Scope = createContext<() => string>();
export const LangScope = (p: { lang?: string; children: JSX.Element }) => <Scope.Provider value={() => p.lang || "en"}>{p.children}</Scope.Provider>;
let over: string | undefined;
/** Runs `f` with another language for every t() it calls (a print or an export written in one go). */
export const inLang = <T,>(l: string | undefined, f: () => T): T => { const o = over; over = l || "en"; try { return f(); } finally { over = o; } };
const cur = () => over ?? useContext(Scope)?.() ?? lang();
const fill = (s: string, a: unknown[]) => (a.length ? s.replace(/\{(\d+)\}/g, (m, i) => (+i < a.length ? String(a[+i]) : m)) : s);

/** The text in the chosen language: `t("Found {0} tasks", n)`. */
export const t = (s: string, ...a: unknown[]): string => {
  const l = cur();
  if (l === "en") return fill(s, a);
  const b = books()[l];
  return fill(b ? b.text.get(s) ?? b.terms.get(s) ?? s : s, a);
};
/** Like t(), for a run of JSX text whose values may be elements: then the parts come back as a list. */
export const tj = (s: string, ...a: unknown[]): JSX.Element => {
  if (a.every(x => x == null || typeof x !== "object" && typeof x !== "function")) return t(s, ...a.map(x => x ?? ""));
  const r = t(s, ...a.map((_, i) => `\u0000${i}\u0000`));
  return r.split(/\u0000(\d+)\u0000/).map((p, i) => (i % 2 ? (a[+p] as JSX.Element) : p));
};
/** A key only: marks text kept in a list or a constant, translated where it is drawn with t(). */
export const tl = <T extends string>(s: T): T => s;

/** Marks a column name kept in English, so a menu or a message that translates its text leaves it. */
const KEEP = "\u2060";
/** Text that arrives as it is (engine messages, menu labels, names kept in lists): the exact text, else a pattern
 *  ("Could not open {0}: {1}"), with each value translated in turn when it is itself known text (a column
 *  name in it stays English unless terms are translated). */
export const tx = (s: string | null | undefined): string => {
  if (s == null) return "";
  const l = cur();
  if (l === "en" || !s || s[0] === KEEP) return s;
  const b = books()[l];
  if (!b) return s;
  const v = b.text.get(s) ?? b.terms.get(s);
  if (v !== undefined) return v;
  const key = (termsOn() ? "1" : "0") + s, m0 = b.memo.get(key);
  if (m0 !== undefined) return m0;
  let r = s;
  for (const [re, tr, isTerm] of b.pats) {
    const m = re.exec(s);
    if (m) { r = fill(tr, m.slice(1).map(x => (b.terms.has(x) ? term(x) : b.text.has(x) ? tx(x) : x))); if (isTerm && !termsOn()) r = s; break; }
  }
  // Two sentences joined (an engine error with a hint after it).
  if (r === s && /[.:] /.test(s) && s.length < 600) {
    const parts = s.split(/(?<=[.:]) (?=[A-Z"“(])/);
    if (parts.length > 1) { const tr = parts.map(p => tx(p)); if (tr.some((p, i) => p !== parts[i])) r = tr.join(l === "zh-CN" || l === "ja" ? "" : " "); }
  }
  if (b.memo.size > 5000) b.memo.clear();
  b.memo.set(key, r);
  return r;
};
/** A column or field name (Total Float, Baseline Start, % Complete) or a scheduling code: English unless terms are
 *  translated too (Options › Language). */
export const term = (s: string): string => {
  const l = cur();
  if (l === "en" || !s) return s;
  if (!termsOn()) return books()[l] ? KEEP + s : s;
  const b = books()[l];
  if (!b) return s;
  const v = b.terms.get(s) ?? b.text.get(s);
  if (v !== undefined) return v;
  for (const [re, tr, isTerm] of b.pats) { const m = isTerm ? re.exec(s) : null; if (m) return fill(tr, m.slice(1)); }
  return s;
};
/** What a term means in the chosen language, for the tooltip of an English column name ("" when not needed). */
export const meaning = (s: string): string => {
  const l = cur();
  if (l === "en" || termsOn()) return "";
  const b = books()[l];
  if (!b) return "";
  const v = b.terms.get(s) ?? b.text.get(s);
  if (v !== undefined) return v !== s ? v : "";
  for (const [re, tr, isTerm] of b.pats) { const m = isTerm ? re.exec(s) : null; if (m) return fill(tr, m.slice(1)); }
  return "";
};

// ---------- month and day names ----------
const EN_MON = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const EN_DAY = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const NAMES: Record<string, [string[], string[]]> = {
  "zh-CN": [["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"], ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]],
  ja: [["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"], ["月", "火", "水", "木", "金", "土", "日"]],
  fr: [["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."], ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."]],
  es: [["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"], ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"]],
};
const names = (): [string[], string[]] | null => { const l = cur(); return datesOn() && l !== "en" ? NAMES[l] ?? null : null; };
/** A month's short name (0 = January), in the chosen language when month names are translated. */
export const monName = (m: number) => names()?.[0][m] ?? EN_MON[m];
/** A weekday's letter on the Gantt timescale (0 = Monday), in the window's language. */
const LETTERS: Record<string, string> = { en: "MTWTFSS", fr: "LMMJVSD", es: "LMXJVSD", ja: "月火水木金土日", "zh-CN": "一二三四五六日" };
export const dayLetter = (d: number) => [...(LETTERS[cur()] ?? LETTERS.en)][d];
/** A weekday's short name (0 = Monday). */
export const dayName = (d: number) => names()?.[1][d] ?? EN_DAY[d];
const MON_RE = /\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\b/g, DAY_RE = /\b(Mon|Tue|Wed|Thu|Fri|Sat|Sun)\b/g;
/** A date as the engine wrote it ("13-Dec-26", "Mon 13-Dec-26"), with its month and day names translated. */
export const locDate = (s: string): string => {
  const n = names();
  if (!n || !s) return s;
  return s.replace(MON_RE, m => n[0][EN_MON.indexOf(m)]).replace(DAY_RE, d => n[1][EN_DAY.indexOf(d)]);
};

/** The system's language, when the window has a translation for it ("" for English or another language). */
export const systemLang = (): string => {
  const l = (navigator.languages?.[0] ?? navigator.language ?? "").toLowerCase();
  return l.startsWith("zh") ? "zh-CN" : l.startsWith("ja") ? "ja" : l.startsWith("fr") ? "fr" : l.startsWith("es") ? "es" : "";
};
