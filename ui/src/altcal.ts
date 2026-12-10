// A second calendar beside the Gregorian dates (Options › General): display only. The plan, its
// scheduling and its files stay Gregorian; dates are shown in the chosen calendar as well.
import { opts } from "./store";
import { parseDate } from "./regrid";

/** The calendars offered (Unicode calendar ids, drawn by the system's own calendar support). */
export const ALT_CALS: [string, string][] = [
  ["", "None"], ["islamic-umalqura", "Hijri (Umm al-Qura)"], ["islamic-civil", "Hijri (tabular)"], ["persian", "Persian (Solar Hijri)"],
  ["hebrew", "Hebrew"], ["chinese", "Chinese"], ["buddhist", "Buddhist"], ["japanese", "Japanese"], ["indian", "Indian national"],
  ["ethiopic", "Ethiopian"], ["coptic", "Coptic"],
];
export const altName = () => ALT_CALS.find(c => c[0] === (opts().altCal ?? ""))?.[1] ?? "";
const fmts = new Map<string, Intl.DateTimeFormat>();
const fmt = (cal: string, month: "long" | "short") => {
  const k = `${cal}|${month}`;
  let f = fmts.get(k);
  if (!f) {
    try { f = new Intl.DateTimeFormat(`en-u-ca-${cal}`, { day: "numeric", month, year: "numeric", era: "short", timeZone: "UTC" }); }
    catch { f = new Intl.DateTimeFormat("en", { day: "numeric", month, year: "numeric", timeZone: "UTC" }); }
    fmts.set(k, f);
  }
  return f;
};
/** A day (days since 1970) in the second calendar, day first: "full" (22 Safar 1450), "day" (22),
 *  "month" (Saf. 1450), "monthonly" (Saf.). Empty when no second calendar is chosen. */
export const alt = (day: number, kind: "full" | "day" | "month" | "monthonly" = "full", cal = opts().altCal ?? "") => {
  if (!cal) return "";
  const parts = fmt(cal, kind === "full" ? "long" : "short").formatToParts(new Date(Math.floor(day) * 864e5));
  const get = (t: string) => parts.find(p => p.type === t)?.value ?? "";
  // The year: the calendar's own number (a Chinese year by its Gregorian year), and the era only where it names the year (Japanese).
  const year = (get("year") || get("relatedYear")) + (cal === "japanese" ? ` ${get("era")}` : "");
  const month = get("month").replace(/bis$/, " (leap)");
  return kind === "day" ? get("day") : kind === "monthonly" ? month : kind === "month" ? `${month} ${year}` : `${get("day")} ${month} ${year}`;
};
/** " · 22 Safar 1450" to put after a Gregorian date, or "". */
export const altAfter = (day: number) => { const a = alt(day); return a ? ` · ${a}` : ""; };
/** The tip of a date cell: the date in the second calendar (the cell's text parsed as the sheet shows it). */
export const altTip = (text: string | undefined) => {
  if (!opts().altCal || !text) return undefined;
  const d = parseDate(text.split(" ").filter(w => !/^\d{1,2}:\d\d$/.test(w)).join(" "));
  return d ? `${altName()}: ${alt(Date.parse(d + "T00:00:00Z") / 864e5)}` : undefined;
};
