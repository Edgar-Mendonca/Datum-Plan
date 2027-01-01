// Screenshots for the guide (docs/guide/img): the built window (ui/dist) with a plan in progress
// (cargo run -p datum-core --example dump guide > tests_ui/guide_fixture.json) behind the mocked
// bridge, with numbered markers drawn on the page. Run: npm run build:ui && node tests_ui/guide_shots.cjs
// README=1 takes the README's pictures instead (docs/images): some of the same views, without markers.
const { chromium } = require("playwright");
const fs = require("fs"), http = require("http"), path = require("path");
const root = path.join(__dirname, "../ui/dist"), out = path.join(__dirname, "../docs/guide/img");
const fix = JSON.parse(fs.readFileSync(path.join(__dirname, "guide_fixture.json")));
const types = { ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".woff": "font/woff", ".html": "text/html" };
const srv = http.createServer((q, r) => {
  const f = path.join(root, q.url === "/" ? "index.html" : decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f, (e, b) => { if (e) { r.writeHead(404); return r.end(); } r.writeHead(200, { "content-type": types[path.extname(f)] ?? "application/octet-stream" }); r.end(b); });
});

(async () => {
  await new Promise(ok => srv.listen(0, ok));
  const b = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
  const page = async fx => { const p = await b.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1.5 });
  // The README's pictures: no first-run tip, and the Gantt without the empty details pane.
  if (process.env.README) await p.addInitScript(() => { localStorage.setItem("guide-hint", "1"); localStorage.setItem("pane-details", "0"); });
  await p.addInitScript(f => {
    const opts = { dateFmt: "%d-%b-%y", autosave: 0, beta: false, currency: { code: "USD", symbol: "$", decimals: 2, after: false }, company: "Northwind Engineering", logo: "", workspace: "", setupPanel: false, theme: "light" };
    const m = { ...f, options: opts, startup_file: null, recovery: null, check_update: null, templates: f.templates ?? [], recent: f.recent ?? [], version: "0.11.23", checks: [], sheet_view: f.sheet_view ?? null, task_info: null };
    window.__TAURI__ = { core: { invoke: async (c, a) => {
      if (c === "query" && JSON.stringify(a).includes('"timeline"')) return m["query:timeline"];
      if (c === "query" && JSON.stringify(a).includes('"astart"')) return m["query:tracking"];
      if (a && a.by && `${c}:${a.by}` in m) return m[`${c}:${a.by}`];
      if (c === "dash_eval") return a.items.map(i => (f.dash_map ?? {})[i[1] + "\u0001" + i[0]] ?? []);
      if (c in m) return m[c];
      if (c === "apply" && a && a.op && a.op.Pack) { f.state = { ...f.state, rev: (f.state.rev ?? 0) + 1, project: { ...f.state.project, packs: a.op.Pack.pack ? [a.op.Pack.pack] : [] } }; return f.state; }
      if (c === "apply") return f.state;
      return null;
    } }, event: { listen: async () => () => {} } };
  }, fx);
  await p.goto(`http://localhost:${srv.address().port}/`);
  await p.waitForTimeout(800);
  await p.click(".bs aside .back");
  await p.waitForTimeout(600);
  return p; };
  let p = await page(fix);

  const wait = ms => p.waitForTimeout(ms);
  const side = async t => { await p.click(`.side button[title="${t}"]`); await wait(700); };
  const tab = async t => { await p.click(`.tabs > button:text-is('${t}')`); await wait(250); };
  /** Numbered markers: [selector or {x,y,w,h}, number, optional nth match]. */
  const mark = marks => p.evaluate(ms => {
    document.querySelectorAll(".gmark").forEach(e => e.remove());
    for (const [s, n, k, pos] of ms) {
      // "grp:Insert" is the ribbon group with that caption; "text:Tell me" the smallest element with that text.
      const find = q => q.startsWith("grp:") ? [...document.querySelectorAll(".ribbon .grp")].find(g => (g.querySelector(".cap")?.textContent ?? "").replace("?", "").trim().toLowerCase() === q.slice(4).toLowerCase())
        : q.startsWith("text:") ? [...document.querySelectorAll("body *")].filter(e => e.textContent.includes(q.slice(5)) && e.getBoundingClientRect().width > 0).sort((a, b) => a.textContent.length - b.textContent.length)[0]
        : document.querySelectorAll(q)[k ?? 0];
      const el = typeof s === "string" ? find(s) : null;
      const r = el ? el.getBoundingClientRect() : s;
      if (!r || !r.width) continue;
      const box = document.createElement("div");
      box.className = "gmark";
      Object.assign(box.style, { position: "fixed", left: `${r.x - 3}px`, top: `${r.y - 3}px`, width: `${r.width + 6}px`, height: `${r.height + 6}px`, border: "3px solid #E4572E", borderRadius: "6px", zIndex: 99999, pointerEvents: "none", boxShadow: "0 0 0 2px rgba(255,255,255,.85)" });
      const dot = document.createElement("div");
      dot.textContent = n;
      // Outside the top-left corner, or beside the right edge where that corner is off the page.
      const where = pos ?? (r.x < 14 || r.y < 14 ? "right" : "corner");
      const at = { corner: ["-14px", "-14px"], right: [`${r.width + 10}px`, `${Math.min(r.height / 2 - 10, 40)}px`], in: ["6px", "6px"], below: ["0px", `${r.height + 10}px`] }[where];
      Object.assign(dot.style, { position: "absolute", left: at[0], top: at[1], width: "26px", height: "26px", borderRadius: "13px", background: "#E4572E", color: "#fff", font: "700 14px/26px 'IBM Plex Sans', sans-serif", textAlign: "center", boxShadow: "0 1px 3px rgba(0,0,0,.35)" });
      box.append(dot);
      document.body.append(box);
    }
  }, marks);
  /** `clip`: only part of the window (x, y, width, height), or a selector to frame with a margin. */
  const README = process.env.README ? { window: "gantt", tracking: "tracking", network: "network", risk: "risk", dashboards: "dashboards", sheets: "sheets", scurve: "scurve", lookahead: "lookahead", "manpower-package": "manpower", hse: "hse", "progress-report": "progress" } : null;
  if (README) await p.addStyleTag({ content: ".toast, .toasts { display: none !important }" });
  const shot = async (name, marks = [], clip) => {
    if (README && !README[name]) return;
    // ONLY=views-library takes just those pictures (the rest of the guide's stay as they are).
    if (process.env.ONLY && !process.env.ONLY.split(",").includes(name)) return;
    if (README) { marks = []; name = README[name]; }
    await mark(marks); await wait(150);
    if (typeof clip === "string") clip = await p.evaluate(s => { const r = document.querySelector(s).getBoundingClientRect(); return { x: Math.max(0, r.x - 24), y: Math.max(0, r.y - 24), width: r.width + 48, height: r.height + 48 }; }, clip);
    await p.screenshot({ path: path.join(README ? path.join(__dirname, "../docs/images") : out, `${name}.png`), clip });
    await mark([]); console.log("shot", name);
  };
  const TOP = { x: 0, y: 0, width: 1440, height: 250 };
  const box = sel => p.evaluate(s => { const r = document.querySelector(s)?.getBoundingClientRect(); return r && { x: r.x, y: r.y, width: r.width, height: r.height }; }, sel);

  // 1. The window.
  const tabsBox = await p.evaluate(() => { const t = [...document.querySelectorAll(".tabs > button")]; const a = t[0].getBoundingClientRect(), z = t[t.length - 1].getBoundingClientRect(); return { x: a.x + 2, y: a.y + 2, width: z.right - a.x - 2, height: a.height - 4 }; });
  await shot("window", [[tabsBox, 1, 0, "right"], [".ribbon", 2], [".side", 3, 0, "in"], [".tlwrap", 4], [".grid", 5], [".chart", 6], [".details", 7], ["text:Tell me what you want", 8]]);
  // 2. The task sheet: duration and predecessors, and the Schedule group.
  const durHead = await p.$$eval(".ghead .hc", hs => { const h = hs.find(x => x.textContent.trim().startsWith("Durati")); const r = h.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: 400 }; });
  const preHead = await p.$$eval(".ghead .hc", hs => { const h = hs.find(x => x.textContent.trim().startsWith("Pre")); const r = h.getBoundingClientRect(); return { x: r.x, y: r.y, width: Math.min(r.width, 60), height: 400 }; });
  await tab("Home");
  await shot("sheet", [[".grid .gbody .row", 1, 9], [durHead, 2], [preHead, 3], ["grp:Tasks", 4]]);
  // 3. Home tab: links, outline, scheduling, properties, paths.
  await shot("schedule-tab", [["grp:Links", 1, 0, "below"], ["grp:Outline", 2], ["grp:Scheduling", 3], ["grp:Properties", 4], ["grp:Paths", 5]], TOP);
  // 4. Progress tab.
  await tab("Progress");
  await shot("progress-tab", [["grp:Update", 1], ["grp:Period", 2], ["grp:Baselines", 3], ["grp:Measure", 4]], TOP);
  await tab("Home");
  // 5. Views.
  await side("Setup"); await p.click(".setup .steps li:nth-child(2)"); await wait(300);
  await shot("setup", [[".setup .steps", 1, 0, "below"], [".setup .sbody > div.opt:nth-of-type(2)", 2, 0, "in"], [".setup footer .btn.pri", 3], ['.side button[title="Setup"]', 4, 0, "right"]], ".setuppage .setup");
  await p.click(".setup .steps li:nth-child(1)"); await wait(150);
  await side("Tracking"); await shot("tracking", [[".chart", 1]]);
  await side("Network"); await shot("network");
  await side("WBS Map"); await shot("wbsmap", [[".wlevels", 1], [".wbsmap .wbox.top", 2, 0, "right"], [".wfold", 3, 0, "right"]]);
  await side("Update"); await shot("update");
  await side("Budget"); await wait(500); await shot("budget", [[".kpis .kpi", 1], [".tbl.budget tbody tr:not(.tot):not(.bline) td.bvar.bad", 2, 0, "right"], [".tbl.budget tr.bline", 3, 0, "in"]]);
  await side("Issues"); await wait(500); await p.selectOption(".ifilt select >> nth=0", ""); await wait(300);
  // The issue the plan cleared in view, and a breached one near it with its measure against the limit.
  await p.evaluate(() => document.querySelector(".tbl.issues .icl")?.scrollIntoView({ block: "center" })); await wait(200);
  const measured = await p.evaluate(() => { const tr = document.querySelector(".tbl.issues .icl")?.closest("tr"); const r = [tr?.nextElementSibling, tr?.previousElementSibling].find(x => x?.children[7]?.textContent.trim()); const b = r?.children[7].getBoundingClientRect(); return b ? { x: b.x, y: b.y, width: b.width, height: b.height } : ".tbl.issues thead th:nth-child(8)"; });
  await shot("issues", [[".kpis .kpi", 1], [measured, 2, 0, "right"], [".tbl.issues .icl", 3, 0, "right"]]);
  await p.selectOption(".ifilt select >> nth=0", "open"); await wait(200);
  // The Views Library (View › Layouts ▾ › Views Library…): Mine with each item's status, a field this plan lacks, Add to new plans.
  await side("Gantt"); await tab("View"); await p.click(".ribbon .rbw[data-l='Layouts'] button"); await wait(250); await p.click(".menu button:has-text('Views Library…')"); await wait(600);
  await p.click(".dlg .tbl.vl tbody tr:has-text('Look-ahead 3 weeks') input[type=checkbox] >> nth=0"); await wait(150);
  await shot("views-library", [[".dlg .vltools .seg", 1, 0, "right"], [".dlg .tbl.vl .pill.warn", 2, 0, "right"], [".dlg .vllacks", 3, 0, "right"], [".dlg .tbl.vl input.vldef", 4, 0, "right"], [".dlg .vlacts .btn.pri", 5]], ".dlg");
  await p.keyboard.press("Escape"); await wait(200);
  // 0.14.14: Progress › Closed Periods (the second period's figures and its ledger with the driver column) and Schedule › Quality Benchmark.
  await tab("Progress"); await p.click(".ribbon button:has(span:text-is('Closed Periods'))"); await wait(600);
  await shot("closed-periods", [[".dlg .ldperiods tbody tr.on", 1, 0, "right"], [".dlg .ldfigs", 2, 0, "right"], [".dlg .ldtbl thead th:nth-child(6)", 3, 0, "below"], ["text:Correct…", 4]], ".dlg");
  await p.keyboard.press("Escape"); await wait(200);
  await tab("Schedule"); await p.click(".ribbon button:has(span:text-is('Quality Benchmark'))"); await wait(700);
  await shot("quality-bench", [[".dlg .qtbl thead th:nth-child(3)", 1, 0, "below"], [".dlg .qtbl thead th:nth-child(4)", 2, 0, "below"], [".dlg .warnline", 3, 0, "right"], [".dlg .qtrend", 4, 0, "in"]], ".dlg");
  await p.keyboard.press("Escape"); await wait(200);
  // 0.14.15: Resource › Optimise Resources after a search: the options against today's levelling, the trade-off and what holds the finish.
  await tab("Resource"); await p.click(".ribbon button:has(span:text-is('Optimise Resources'))"); await wait(400);
  await p.click(".dlg footer .btn.pri"); await wait(700);
  await shot("optimise", [[".dlg .optform .seg", 1], [".dlg .opttab tbody tr:first-child", 2, 0, "right"], [".dlg .optholds", 3, 0, "right"], [".dlg footer .optcmp", 4]], ".dlg");
  await p.keyboard.press("Escape"); await wait(200);
  // 0.14.16: Schedule › Line of Balance (a building of its own, where drywall catches up with services) and the Takt Planner with a saved train.
  await tab("Schedule"); await p.click(".ribbon button:has(span:text-is('Line of Balance'))"); await wait(700);
  await p.click(".page .ptools .seg button:text-is('Days')"); await wait(300); await p.click(".lobwarn li:has-text('catches up')"); await wait(200);
  await shot("lob", [[".page .ptools .loclocs", 1, 0, "below"], [".page .ptools .lobgroup", 2, 0, "below"], [".lobwarn li.on", 3, 0, "in"], [".lobrates tbody tr:first-child td:nth-child(5)", 4, 0, "right"]]);
  await p.click(".page .ptools .seg button:text-is('Weeks')"); await wait(200);
  await p.click(".ribbon button:has(span:text-is('Takt Planner'))"); await wait(500);
  await p.selectOption(".dlg .taktform select", "1"); await wait(600);
  await shot("takt", [[".dlg .taktzones", 1, 0, "right"], [".dlg .takttrain", 2, 0, "right"], [".dlg .taktcells", 3, 0, "right"]], ".dlg");
  await p.keyboard.press("Escape"); await wait(200);
  // 0.14.17: Schedule › 4D Link (the plant example of its own: Datum Layout's pump example, linked by rules) and its date preview.
  await p.click(".ribbon button:has(span:text-is('4D Link'))"); await wait(600);
  await shot("link4d", [[".dlg .l4dhead", 1, 0, "corner"], [".dlg .l4dbar", 2, 0, "right"], [".dlg .l4dlist tbody tr:nth-child(2) td:nth-child(7)", 3, 0, "right"], [".dlg .dtabs button:nth-child(2)", 4, 0, "right"], [".dlg footer .l4dexport", 5]], ".dlg");
  await p.click(".dlg .dtabs button:has-text('Preview')"); await wait(700);
  await shot("link4d-preview", [[".dlg .l4dprev .seg", 1], [".dlg .l4dslide", 2, 0, "corner"], [".dlg .l4dstates", 3, 0, "right"], [".dlg .l4dact", 4, 0, "corner"]], ".dlg");
  await p.keyboard.press("Escape"); await wait(200); await p.click('.side button[title="Gantt"]'); await wait(300); await tab("Home");
  await side("Timesheet"); await wait(400); await shot("timesheet", [[".tsperson", 1, 0, "below"], [".tsweek", 2, 0, "below"], [".ts .tssum td.over", 3, 0, "right"], ["text:Apply to Progress…", 4, 0, "below"]]);
  await side("Report Packs"); await p.click(".pkcards .pkcard"); await wait(700); await p.click(".pkin .pkit:nth-of-type(4)"); await wait(500);
  await shot("packs", [[".pkavail", 1, 0, "in"], [".pkin", 2, 0, "in"], [".pkopts", 3, 0, "in"], [".pkslides", 4, 0, "in"], [".ptools .pkexport", 5]]);
  // Narrative boxes: the pack saved, its executive summary drafted through the AI Link, Output.
  await p.click(".ptools button:text-is('Save')"); await wait(400); await p.click(".pkin .pkit:nth-of-type(3)"); await wait(500);
  await p.click(".pknarr button:has-text('Draft with AI')"); await wait(400);
  await p.evaluate(() => { document.querySelector(".pknarr")?.scrollIntoView({ block: "end" }); document.querySelectorAll(".toast, .toasts").forEach(e => e.remove()); });
  await shot("packs-narrative", [["text:Topic", 1, 0, "right"], [".pknarr textarea", 2, 0, "right"], [".pkai", 3, 0, "right"], [".pkslide.k-narrative", 1, 0, "in"]]);
  // Your own templates: the company style row, Insert placeholder, Save as Template and the gallery button.
  await p.click(".pkin .pkit:nth-of-type(4)"); await wait(400); await p.evaluate(() => { document.querySelector(".pkpicker")?.scrollTo(0, 0); document.querySelectorAll(".toast, .toasts, #toast").forEach(e => e.remove()); });
  await shot("packs-templates", [[".pkstyle", 1, 0, "below"], [".pkopts .pkph", 2, 0, "below"], ["text:Save as Template", 3], ["text:Templates", 4]]);
  await side("Resources"); await shot("resources", [["text:Group", 1], ["text:Std. Rate", 2]], { x: 66, y: 160, width: 1374, height: 320 });
  // Sheets: a weekly report that reads the plan, then a formula being typed.
  await side("Sheets");
  const cells = (r0, c0, r1, c1) => p.evaluate(([r0, c0, r1, c1]) => { const rows = document.querySelectorAll(".sheetgrid .gbody .row"), a = rows[r0].children[c0 + 1].getBoundingClientRect(), z = rows[r1].children[c1 + 1].getBoundingClientRect(); return { x: a.x, y: a.y, width: z.right - a.x, height: z.bottom - a.y }; }, [r0, c0, r1, c1]);
  const toolsBox = await p.evaluate(() => { const r = document.querySelector(".fbar").getBoundingClientRect(); return { x: r.x, y: r.y, width: Math.min(r.width, 520), height: r.height }; });
  await shot("sheets", [[toolsBox, 1], [await cells(2, 0, 6, 1), 2, 0, "right"], [await cells(8, 0, 12, 2), 3, 0, "right"], [await cells(3, 5, 5, 5), 4]], { x: 66, y: 160, width: 1374, height: 470 });
  const g8 = await cells(8, 4, 8, 4); await p.mouse.click(g8.x + 20, g8.y + 10); await p.keyboard.type("=COUNTIF(Tasks[La"); await wait(300);
  await shot("sheet-formula", [["input.edit", 1], [".fhint", 2, 0, "right"]], { x: 66, y: 160, width: 1374, height: 470 });
  await p.keyboard.press("Escape"); await p.keyboard.press("Escape"); await wait(200);
  await side("Dashboard"); await shot("dashboard", [[".kpis", 1]]);
  // Own dashboards: the Client dashboard (tabs, tiles, a rule-coloured number, flags), then the Add tile dialog.
  await p.click(".dashtabs button:text-is('Client dashboard')"); await wait(1500);
  await shot("dashboards", [[".dashtabs", 1, 0, "in"], [".dashbar .btn", 2, 0], [".dtile.k-number", 3, 2], [".dtile.k-ring", 4]]);
  await p.click(".dashbar button:has-text('Edit layout')"); await wait(200);
  await p.click(".dashbar button:has-text('+ Add tile')"); await wait(300);
  await shot("dashboard-tile", [[".dlg select", 1, 0], [".dlg input.mono", 2, 0], [".dlg select", 3, 2]], ".dlg");
  await p.keyboard.press("Escape"); await p.click(".dashbar button:has-text('Done')"); await p.click(".dashtabs button:text-is('Project')"); await wait(300);
  await side("S-Curves"); await shot("scurve", [[".page .kpis", 1]]);
  await side("Progress"); await shot("progress-report");
  await side("Sched. Risk");
  await p.click(".page .ptools .btn.pri"); await wait(900);
  await shot("risk", [[".page .kpis", 1], [".page .riskcharts .panel", 2, 0], [".page .riskcharts .panel", 3, 1]]);
  await side("Look-ahead");
  await shot("lookahead", [[".tbl.look", 1], [".page .panel", 2, 1]], { x: 66, y: 160, width: 1374, height: 560 });
  await side("Manpower"); await shot("manpower", [[".page .ptools select", 1]]);
  await p.click(".page .ptools .seg button:has-text('By package and discipline')"); await wait(600);
  await shot("manpower-package", [[".page .ptools select", 1, 0], [".page .ptools .seg", 2, 2], [".page .ptools button[title^='Save as a workbook']", 3]]);
  await p.click(".page .ptools .seg button:has-text('By trade')"); await wait(200);
  await side("Risks"); await shot("risks", [[".page thead th:nth-child(8)", 1]], { x: 66, y: 160, width: 1374, height: 380 });
  await side("Gantt");
  // 6. Help tab and Report tab.
  await tab("Help"); await shot("help-tab", [["grp:Learn", 1]], TOP);
  await p.click(".ribbon button:has-text('Guide')"); await wait(400);
  await shot("guide-dialog", [[".guidecards", 1]], ".dlg");
  await p.keyboard.press("Escape"); await wait(200);
  await tab("Report"); await shot("report-tab", [["grp:View Reports", 1], ["grp:Risk & Delay", 2], ["grp:Portfolio", 3], ["grp:Cost", 4], ["grp:Report Packs", 5], ["grp:Export", 6]], TOP);
  await tab("Home");
  // 7. Print.
  await p.click(".tabs .file"); await wait(400);
  await p.setViewportSize({ width: 1440, height: 1320 }); await wait(300);
  await shot("home", [[".home > div > .hsec:nth-of-type(1) h2", 1, 0, "right"], [".home > div > .hsec:nth-of-type(2) h2", 2, 0, "right"], [".home > div > .hsec:nth-of-type(3) h2", 3, 0, "right"], [".home > div > .hsec:nth-of-type(4) h2", 4, 0, "right"], [".home > .card", 5, 0, "in"]]);
  await p.setViewportSize({ width: 1440, height: 900 }); await wait(300);
  await p.click(".bs aside button:has-text('Print')"); await wait(1200);
  await shot("print", [[".pbtns", 1], [".pset", 2, 0, "in"], [".pwrap", 3]]);
  // 7b. The HSE module (a copy of the plan with the module on and a sample log).
  if (fix.hse_project) {
    p = await page({ ...fix, state: { ...fix.state, project: { ...fix.state.project, ...fix.hse_project } } });
    await side("HSE");
    await p.evaluate(() => { const t = document.querySelector("#toast"); if (t) t.style.display = "none"; });
    await shot("hse", [[".page .kpis", 1], [".hsepyr", 2], [".page .ptools .hseopt", 3, 0]]);
  }
  // The README: the window in another language (the menus follow it; column names stay English).
  if (README) {
    // File › Options › Language (the ribbon may fold its Language group at this width)
    const lang = async l => { await p.click(".tabs .file"); await wait(400); await p.click(".bs aside >> text=Options"); await wait(400);
      await p.selectOption(".options .langpick", l); await wait(500); await p.click(".bs aside .back"); await wait(500); };
    await side("Gantt"); await lang("zh-CN");
    await p.screenshot({ path: path.join(__dirname, "../docs/images/languages.png") }); console.log("shot languages");
  }
  // 8. The tutorial example with its note (dump tutorial > tests_ui/tutorial_fixture.json).
  const tut = path.join(__dirname, "tutorial_fixture.json");
  if (fs.existsSync(tut)) {
    p = await page(JSON.parse(fs.readFileSync(tut)));
    await side("Gantt"); await shot("tutorial", [[".tour", 1]]);
  }
  await b.close();
  srv.close();
})();
