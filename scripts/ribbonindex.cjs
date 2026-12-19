// Tell Me's index of the ribbon, read from the ribbon's own source (ui/src/ribbon.tsx) at build time, so
// every button, tick box and menu item the ribbon has can be found without a list kept by hand.
// Each entry: [tab, group, label, title, menu item ("" for the button itself), kind ("b" button, "c" tick box),
// "s" when it shows only on the Sheets (inside <Show when={view() === "sheets"}>), else ""].
const fs = require("fs"), path = require("path"), ts = require("typescript");
const FILE = path.join(__dirname, "../ui/src/ribbon.tsx");

/** The entries of ribbon source `src` (defaults to the file). */
function ribbonIndex(src = fs.readFileSync(FILE, "utf8")) {
  const sf = ts.createSourceFile(FILE, src, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const out = [], seen = new Set(), compTab = {}, compSh = {}, comps = {};
  const tagOf = n => (ts.isJsxElement(n) ? n.openingElement : n).tagName.getText(sf);
  const attr = (n, k) => (ts.isJsxElement(n) ? n.openingElement : n).attributes.properties.find(a => ts.isJsxAttribute(a) && a.name.getText(sf) === k);
  /** A text attribute's value: a string, or the first string of a condition (a title that changes with a state). */
  const text = a => {
    if (!a?.initializer) return "";
    let e = ts.isStringLiteral(a.initializer) ? a.initializer : a.initializer.expression;
    while (e && ts.isConditionalExpression(e)) e = ts.isStringLiteral(e.whenTrue) || ts.isNoSubstitutionTemplateLiteral(e.whenTrue) ? e.whenTrue : e.whenFalse;
    return e && (ts.isStringLiteral(e) || ts.isNoSubstitutionTemplateLiteral(e)) ? e.text : "";
  };
  const add = (...e) => { const k = e.join("|"); if (e[2] && !seen.has(k)) { seen.add(k); out.push(e); } };
  // The function components of the file, and the tab each one is shown on.
  for (const st of sf.statements) if (ts.isVariableStatement(st)) for (const d of st.declarationList.declarations) if (d.initializer && ts.isArrowFunction(d.initializer)) comps[d.name.getText(sf)] = d.initializer;
  const visit = (n, tab, group, sh = "") => {
    if (ts.isJsxElement(n) || ts.isJsxSelfClosingElement(n)) {
      const tag = tagOf(n), when = tag === "Show" && attr(n, "when")?.initializer?.expression?.getText(sf);
      const w = when && when.match(/^tab\(\) === "(\w+)"$/);
      if (w) tab = w[1];
      // The children of <Show when={view() === "sheets"}> show only on the Sheets (its fallback does not).
      if (when === 'view() === "sheets"' && ts.isJsxElement(n)) { visit(n.openingElement, tab, group, sh); n.children.forEach(c => visit(c, tab, group, "s")); return; }
      if (comps[tag] && tab && !compTab[tag]) { compTab[tag] = tab; compSh[tag] = sh; }
      if (tag === "G" && text(attr(n, "l"))) group = text(attr(n, "l"));
      if (tag === "B" && tab && group) {
        const l = text(attr(n, "l")), dd = attr(n, "dd");
        if (l && !/[{}]/.test(l)) {
          add(tab, group, l, text(attr(n, "title")), "", "b", sh);
          // The items of its menu, written out as { label: "…" }.
          if (dd) dd.forEachChild(function m(x) { if (ts.isPropertyAssignment(x) && x.name.getText(sf) === "label" && ts.isStringLiteral(x.initializer)) add(tab, group, l, "", x.initializer.text, "b", sh); x.forEachChild(m); });
        }
      }
      if (tag === "label" && tab && group && ts.isJsxElement(n) && /chk/.test(text(attr(n, "class")))) {
        const t = n.children.filter(ts.isJsxText).map(c => c.text.trim()).join(" ").trim();
        if (t) add(tab, group, t, text(attr(n, "title")), "", "c", sh);
      }
    }
    n.forEachChild(c => visit(c, tab, group, sh));
  };
  visit(sf, "", "");
  // The components (Home, Sheet Tools…) on the tab they were found on.
  const done = new Set(["B", "G", "S"]);
  for (let more = true; more;) { more = false; for (const [name, f] of Object.entries(comps)) if (compTab[name] && !done.has(name)) { done.add(name); more = true; visit(f, compTab[name], "", compSh[name]); } }
  return out;
}
module.exports = { ribbonIndex, FILE };
