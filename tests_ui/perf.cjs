// How the window copes with a very large plan: the fixture's task rows copied up to N rows
// (100,000 by default) behind the same mocked bridge as run.cjs. Prints the times; fails when
// the first paint or scrolling is far slower than the budget.
// Run: npm run build:ui && node tests_ui/perf.cjs [rows]
const { chromium } = require("playwright");
const fs = require("fs"), http = require("http"), path = require("path");
const N = +(process.argv[2] || 100000);
const root = path.join(__dirname, "../ui/dist"), fix = JSON.parse(fs.readFileSync(path.join(__dirname, "fixture.json")));
const base = fix.query.rows.filter(r => r.uid > 0), rows = [];
// With "wrap" (second argument) the Task Name column wraps and every third name is long (rows of two to four lines).
const WRAP = process.argv[3] === "wrap";
for (let i = 0; i < N; i++) { const r = base[i % base.length], nm = `${r.name} ${i + 1}${WRAP && i % 3 === 0 ? " – supply, fabrication, inspection and delivery to site of the item" : ""}`; rows.push({ ...r, uid: i + 1, id: i + 1, name: nm, cells: r.cells.map((c, k) => (c === r.name ? nm : c)), bar: { ...r.bar, links: i % 50 ? [[i, "FS"]] : [] } }); }
if (WRAP) fix.state = { ...fix.state, project: { ...fix.state.project, ui: { ...(fix.state.project.ui ?? {}), wrap: { Entry: ["name"] } } } };
fix.query = { ...fix.query, rows, shown: N, total: N };
// The change record against another file: every task moved a day later, with its mark and ghost bar (Show changes).
fix.compare = ["Older.dplan", { finish: ["2027-01-28", "2027-01-29"], finish_var: "1 day", days: 1, tasks: N, moved: N, added: 0, deleted: 0, entered: 0, left: 0, counts: [["Finish", N]],
  items: rows.map(r => ({ uid: r.uid, id: String(r.id), name: r.name, kind: "Finish", was: "", now: "", days: 1, why: "pred", by: "", cp: 0, crit: false })), ghost: rows.map(r => [r.uid, r.bar.s - 1, r.bar.f - 1]), marks: rows.map(r => [r.uid, 2]) }];
// The WBS map of such a plan as it opens folded: the engine lays out at most 3,000 boxes (wbsmap.rs LIMIT); the
// fixture's map copied side by side up to that many.
if (fix.wbs_map) {
  const w0 = fix.wbs_map, kids = w0.nodes.slice(1), nodes = [w0.nodes[0]];
  for (let r = 0; nodes.length + kids.length <= 3000; r++) { const off = nodes.length - 1; for (const n of kids) nodes.push({ ...n, uid: n.uid + r * 100000, x: n.x + r * (w0.w + 22), parent: n.parent === 0 ? 0 : n.parent + off }); }
  fix.wbs_map = { ...w0, nodes, w: (Math.floor((nodes.length - 1) / kids.length)) * (w0.w + 22), capped: true };
}
const types = { ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".html": "text/html" };
const srv = http.createServer((q, r) => {
  const f = path.join(root, q.url === "/" ? "index.html" : decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f, (e, b) => { if (e) { r.writeHead(404); return r.end(); } r.writeHead(200, { "content-type": types[path.extname(f)] ?? "application/octet-stream" }); r.end(b); });
});
(async () => {
  await new Promise(ok => srv.listen(0, ok));
  const b = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } });
  await p.addInitScript(f => {
    const opts = { dateFmt: "%d-%b-%y", autosave: 0, beta: false, currency: { code: "USD", symbol: "$", decimals: 2, after: false }, company: "", logo: "", workspace: "", setupPanel: false, theme: "light" };
    const m = { ...f, options: opts, startup_file: null, recovery: null, check_update: null, templates: [], recent: [], version: "test", resources: [], checks: [], task_info: null };
    window.__TAURI__ = { core: { invoke: async (c, a) => (c === "query" ? (a?.q?.filter?.rules?.some(r => r.field === "timeline") ? { ...f.query, rows: [] } : f.query) : m[c] ?? null) }, event: { listen: async () => () => {} }, window: { getCurrentWindow: () => ({ onCloseRequested: async () => () => {}, setTitle: async () => {} }) } };
  }, fix);
  await p.goto(`http://localhost:${srv.address().port}/`);
  await p.waitForTimeout(500);
  const t0 = Date.now();
  await p.click(".bs aside .back");
  await p.waitForFunction(n => document.querySelectorAll(".gbody .row").length > 10 && document.querySelector(".gbody")?.textContent?.includes(" 1"), N, { timeout: 60000 });
  const first = Date.now() - t0;
  const scroll = await p.evaluate(async () => {
    const g = document.querySelector(".gscroll"), times = [];
    for (let k = 1; k <= 30; k++) {
      const t = performance.now();
      g.scrollTop = (g.scrollHeight - g.clientHeight) * k / 30;
      g.dispatchEvent(new Event("scroll"));
      await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
      times.push(performance.now() - t);
    }
    times.sort((a, b) => a - b);
    return { median: times[15], worst: times[29], last: document.querySelector(".gbody .row:last-child")?.textContent?.slice(0, 40) };
  });
  console.log(`${N} rows${WRAP ? " (Task Name wrapped)" : ""}: first paint ${first} ms; scroll frame median ${scroll.median.toFixed(1)} ms, worst ${scroll.worst.toFixed(1)} ms`);
  // With the change record open under the Gantt and its marks and ghost bars on every row.
  let marks = { median: 0, worst: 0 };
  if (!WRAP) {
    await p.click(".tabs > button:text-is('Report')"); await p.click(".ribbon button:has-text('Compare Projects')"); await p.waitForTimeout(300);
    await p.click(".dlg .cmpw label:has-text('Another plan file')"); await p.click(".dlg footer button.pri"); await p.waitForSelector(".chgpane tbody tr");
    await p.click(".chgpane .chghead label:has-text('Show changes on the Gantt')"); await p.waitForTimeout(300);
    marks = await p.evaluate(async () => {
      const g = document.querySelector(".gscroll"), times = [];
      for (let k = 1; k <= 30; k++) { const t = performance.now(); g.scrollTop = (g.scrollHeight - g.clientHeight) * (30 - k) / 30; g.dispatchEvent(new Event("scroll")); await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))); times.push(performance.now() - t); }
      times.sort((a, b) => a - b);
      return { median: times[15], worst: times[29] };
    });
    console.log(`with the change record and its marks: scroll frame median ${marks.median.toFixed(1)} ms, worst ${marks.worst.toFixed(1)} ms`);
  }
  // The WBS map: opening it with its boxes drawn, and Fit.
  let wbs = 0, fit = 0;
  if (!WRAP && fix.wbs_map) {
    const t1 = Date.now();
    await p.click('.side button[title="WBS Map"]');
    await p.waitForFunction(n => document.querySelectorAll(".wbsmap .wbox").length === n, fix.wbs_map.nodes.length, { timeout: 60000 });
    wbs = Date.now() - t1;
    fit = await p.evaluate(async () => { const t = performance.now(); [...document.querySelectorAll(".ptools button")].find(b => b.textContent === "Fit").click(); await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))); return performance.now() - t; });
    console.log(`WBS map: ${fix.wbs_map.nodes.length} boxes drawn in ${wbs} ms; Fit ${fit.toFixed(1)} ms`);
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300);
  }
  const tall = await p.$$eval(".gbody .row", rs => rs.filter(r => r.offsetHeight > 21).length);
  if (WRAP) console.log(`wrapped rows on screen: ${tall}`);
  const ok = first < 15000 && wbs < 5000 && fit < 1000 && scroll.median < 120 && marks.median < 120 && (!WRAP || tall > 0);
  console.log(ok ? "Within budget" : "TOO SLOW");
  await b.close(); srv.close();
  process.exit(ok ? 0 : 1);
})();
