// The window's one set of chart colours. Series take the categorical colours in this order (blue first,
// the family's accent); red, amber and green (the --crit, --amber and --green tokens) are kept for status. Charts draw a palette colour as
// `var(--cs-<role>, <hex>)`: the hex on the light theme, in print and in pictures, and a lifted step of
// the same hue on the dark theme (styles.css sets `--cs-*` there), so every chart follows the theme.

type Roles = { blue: string; green: string; orange: string; purple: string; teal: string; gold: string; grey: string; red: string; sky: string; mint: string; ink: string };
/** Light steps (checked for 3:1 on white and for colour-blind separation of neighbours). */
const STD: Roles = { blue: "#0B5CAD", green: "#2E9D57", orange: "#D9701A", purple: "#6D3FC8", teal: "#1A8FAA", gold: "#B07F0A", grey: "#7D8794", red: "#C0392B", sky: "#A9C7EA", mint: "#A3D6B5", ink: "#1F2937" };
/** Options › Colour-blind safe colours: the Okabe-Ito set, told apart with every common kind of colour-blindness. */
const SAFE: Roles = { blue: "#0072B2", green: "#009E73", orange: "#E69F00", purple: "#CC79A7", teal: "#56B4E9", gold: "#C9B200", grey: "#8C96A3", red: "#D55E00", sky: "#9CCBEA", mint: "#8FD3BD", ink: "#1F2937" };
/** The chart colours by role (switched as a whole by `setColourSafe`). */
export const COL: Roles = { ...STD };
/** The series order: categorical colours first, grey ("other", baseline) last. */
const ORDER: (keyof Roles)[] = ["blue", "green", "orange", "purple", "teal", "gold", "grey"];
export const series = () => ORDER.map(k => COL[k]);
/** The categorical colours as stored with a new chart on a sheet (fixed, not switched). */
export const PALETTE = ORDER.map(k => STD[k]);
/** Switches the chart and status colours (the page's `data-cb`) to the colour-blind safe set or back. */
export const setColourSafe = (on: boolean) => { Object.assign(COL, on ? SAFE : STD); document.documentElement.dataset.cb = on ? "1" : "0"; };

// Every colour a chart may hold by default (this set, the colour-blind set and the earlier defaults saved
// with charts and S-curve formats), by its role; other colours (chosen by hand) are drawn as they are.
const ROLE = new Map<string, string>();
for (const s of [STD, SAFE]) for (const [k, v] of Object.entries(s)) ROLE.set(v, k);
for (const [k, list] of Object.entries({ blue: "#1F5FAD #2F6FCF #1F3864 #5B7FA6", green: "#2E8B3E", orange: "#E07B24", teal: "#1E9BB8", gold: "#B8860B #D4A017", grey: "#8C96A3 #9AA3AF", sky: "#7FB2E5 #9DC3E6", mint: "#A9D18E" })) for (const v of list.split(" ")) ROLE.set(v, k);
/** A chart colour as drawn in the window: a palette colour follows the theme, any other stays. */
export const themed = (c: string) => { const k = ROLE.get(c.toUpperCase()); return k ? `var(--cs-${k}, ${c})` : c; };

/** The chart's own tokens for a chart on a background of its own (a sheet chart's fill): light ink on a
 *  dark fill and dark ink on a light one, whatever the window's theme. */
const LIGHT_INK = { "--ch-ink": "#3A4553", "--ch-title": "#1B2733", "--ch-grid": "#E3E7EC", "--ch-axis": "#8D99A8", "--ch-sub": "#5B6573", "--ch-tip": "#FFFFFF", "--ch-line": "#D3D7D6" };
const DARK_INK = { "--ch-ink": "#C3CBD6", "--ch-title": "#E8EDF3", "--ch-grid": "#273241", "--ch-axis": "#6B7787", "--ch-sub": "#9AA5B1", "--ch-tip": "#1C2430", "--ch-line": "#2F4157" };
const LIFT: Roles = { blue: "#4C9BEA", green: "#3DAE78", orange: "#DB7C30", purple: "#A487F0", teal: "#2AA6C2", gold: "#BD9028", grey: "#8D99A8", red: "#F2766B", sky: "#2F5F92", mint: "#2F6E4E", ink: "#E6EDF5" };
const lum = (c: string) => { const m = /^#?([0-9a-f]{6})$/i.exec(c.trim()); if (!m) return null; const n = parseInt(m[1], 16); return (0.2126 * (n >> 16) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255)) / 255; };
export const inkFor = (bg: string | undefined): Record<string, string> | undefined => {
  const l = bg ? lum(bg) : null;
  if (l === null) return undefined;
  return l > 0.5 ? { ...LIGHT_INK, ...Object.fromEntries(Object.keys(STD).map(k => [`--cs-${k}`, "initial"])) } : { ...DARK_INK, ...Object.fromEntries(Object.entries(LIFT).map(([k, v]) => [`--cs-${k}`, v])) };
};
