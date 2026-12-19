/** The ribbon's buttons, tick boxes and menu items, read from ribbon.tsx at build time (scripts/ribbonindex.cjs):
 *  [tab, group, label, title, menu item, kind ("b" button, "c" tick box), "s" when shown only on the Sheets]. */
declare module "virtual:ribbon-index" { const index: [string, string, string, string, string, string, string][]; export default index; }
