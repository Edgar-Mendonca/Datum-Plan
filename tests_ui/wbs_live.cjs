// Live WBS map tests: the built window (ui/dist) in Chromium, with every change answered by
// the real engine (crates/core/examples/sheetbridge.rs), so each check is what a planner would see.
// Run: npm run test:wbs (builds the window and the bridge first).
const { chromium } = require("playwright");
const fs = require("fs"), http = require("http"), path = require("path"), { spawn } = require("child_process");
const root = path.join(__dirname, "../ui/dist"), fix = JSON.parse(fs.readFileSync(path.join(__dirname, "fixture.json")));
const types = { ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".woff": "font/woff", ".html": "text/html" };
const srv = http.createServer((q, r) => {
  const f = path.join(root, q.url === "/" ? "index.html" : decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f, (e, b) => { if (e) { r.writeHead(404); return r.end(); } r.writeHead(200, { "content-type": types[path.extname(f)] ?? "application/octet-stream" }); r.end(b); });
});
let failed = 0, passed = 0;
const check = (name, ok, info = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok ? "" : "  " + info}`); if (ok) passed++; else failed++; };

(async () => {
  const exe = path.join(__dirname, "../target/debug/examples/sheetbridge");
  const br = spawn(exe, [], { stdio: ["ignore", "pipe", "inherit"] });
  const port = await new Promise(ok => br.stdout.once("data", d => ok(+String(d).trim())));
  const call = async (c, a = {}) => { const r = await fetch(`http://127.0.0.1:${port}/`, { method: "POST", body: JSON.stringify({ c, a }) }); const j = await r.json(); if (j.err) throw new Error(j.err); return j.ok; };
  await new Promise(ok => srv.listen(0, ok));
  const b = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
  const p = await (await b.newContext({ viewport: { width: 1500, height: 950 } })).newPage();
  const errors = [];
  p.on("pageerror", e => errors.push(e.message));
  const start = await call("state");
  fix.state.project = { ...fix.state.project, ...start.project };
  await p.addInitScript(([f, port]) => {
    const opts = { dateFmt: "%d-%b-%y", autosave: 0, beta: false, currency: { code: "USD", symbol: "$", decimals: 2, after: false }, company: "", logo: "", workspace: "", setupPanel: false, theme: "light", docTemplates: {} };
    const m = { ...f, options: opts, startup_file: null, recovery: null, check_update: null, templates: [], recent: [], version: "test", resources: [], checks: { checks: [], score: { score: 100, grade: "Good", parts: [] }, trend: [] }, task_info: null };
    const bridge = async (c, a) => { const r = await fetch(`http://127.0.0.1:${port}/`, { method: "POST", body: JSON.stringify({ c, a }) }); const j = await r.json(); if (j.err) throw j.err; return j.ok; };
    window.__calls = [];
    window.__TAURI__ = { core: { invoke: async (c, a) => {
      window.__calls.push([c, a]);
      if (c === "apply" || c === "history") { const s = await bridge(c, a); f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, ...s.project }, undo: s.undo, redo: s.redo }; return f.state; }
      if (c === "procurement" || c === "documents" || c === "contract" || c === "board" || c === "workload" || c === "usage" || c === "logic_diagram" || c === "wbs_map") return bridge(c, a);
      if (c === "set_options") { m.options = a.opts; return null; }
      if (c in m) return m[c];
      return null;
    } }, event: { listen: async () => () => {} } };
  }, [fix, port]);
  await p.goto(`http://localhost:${srv.address().port}/`); await p.waitForTimeout(700);
  await p.click(".bs aside .back"); await p.waitForTimeout(200);
  const W = ms => p.waitForTimeout(ms);
  const T = async (name, fn) => { try { await fn(); } catch (e) { check(name, false, `threw: ${e.message ?? e}`); } };
  await p.click('.side button[title="WBS Map"]'); await W(900);
  const map = o => call("wbs_map", { o: { filter: { name: "", rules: [], summaries: false, highlight: false }, ...o } });
  const boxes = () => p.$$eval(".wbsmap .wbox", bs => bs.map(b => [b.dataset.uid, b.textContent]));
  await T("the map", async () => {
    const m = await map({});
    check("a box per task under the plan's box", (await boxes()).length === m.nodes.length && m.nodes.length === start.project.next_uid, `${m.nodes.length}`);
    check("no box overlaps another", m.nodes.every((a, i) => m.nodes.slice(i + 1).every(b => a.x + m.bw <= b.x || b.x + m.bw <= a.x || a.y + m.bh <= b.y || b.y + m.bh <= a.y)));
  });
  await T("edits", async () => {
    const m = await map({}), leaf = m.nodes.find(n => n.uid && !n.sum), k = m.nodes.indexOf(leaf);
    await p.click(`.wbsmap .wbox[data-k="${k}"] .wshape`); await p.keyboard.press("Tab"); await W(700);
    const ed = await p.$(".wbsedit");
    if (ed) { await ed.fill("Compressor skid"); await ed.press("Enter"); } await W(700);
    const m2 = await map({}), added = m2.nodes.find(n => n.name === "Compressor skid");
    check("Tab adds a child task and F2-style typing names it", !!added && m2.nodes[added.parent].uid === leaf.uid && (await boxes()).some(b => b[1].includes("Compressor skid")), JSON.stringify(added));
    await p.keyboard.press("Control+z"); await W(500); await p.keyboard.press("Control+z"); await W(700);
    check("two Undo steps take the name and the task back", !(await map({})).nodes.some(n => n.uid === added?.uid), "");
  });
  await T("left to right", async () => {
    await p.locator('.seg button:visible', { hasText: "Left to right" }).click(); await W(800);
    const m = await map({ dir: "lr" }), top = m.nodes[0], kid = m.nodes.find(n => n.parent === 0);
    const at = await p.$eval(`.wbsmap .wbox[data-k="${m.nodes.indexOf(kid)}"]`, e => e.getAttribute("transform"));
    check("left to right: the children are to the right of their summary", kid.x > top.x && at === `translate(${kid.x},${kid.y})`, at);
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT });
    await p.locator('.seg button:visible', { hasText: "Top-down" }).click(); await W(600);
  });
  await T("levels", async () => {
    await p.click(".wlevels button:text-is('1')"); await W(800);
    const m = await map({ depth: 1 });
    check("level 1: only the top level, the summaries folded with their counts", (await boxes()).length === m.nodes.length && m.nodes.every(n => n.depth <= 1) && m.nodes.some(n => n.hidden > 0));
    await p.click(".wlevels button:text-is('All')"); await W(600);
  });
  check("no page errors", errors.length === 0, errors.slice(0, 3).join(" | "));
  console.log(`\n${passed} passed, ${failed} failed`);
  await b.close(); srv.close(); br.kill();
  process.exit(failed ? 1 : 0);
})();
