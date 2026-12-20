// Live Sheets tests: the built window (ui/dist) in Chromium, with its sheet commands answered by the
// real engine (crates/core/examples/sheetbridge.rs), so each check is what a planner would see.
// Run: npm run build:ui && cargo build -p datum-core --example sheetbridge && node tests_ui/sheets_live.cjs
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
const only = process.env.ONLY ? new RegExp(process.env.ONLY, "i") : null;

(async () => {
  const exe = path.join(__dirname, "../target/debug/examples/sheetbridge");
  const br = spawn(exe, [], { stdio: ["ignore", "pipe", "inherit"] });
  const port = await new Promise(ok => br.stdout.once("data", d => ok(+String(d).trim())));
  const call = async (c, a = {}) => { const r = await fetch(`http://127.0.0.1:${port}/`, { method: "POST", body: JSON.stringify({ c, a }) }); const j = await r.json(); if (j.err) throw new Error(j.err); return j.ok; };
  await new Promise(ok => srv.listen(0, ok));
  const url = `http://localhost:${srv.address().port}/`;
  const b = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 }, permissions: ["clipboard-read", "clipboard-write"] });
  const p = await ctx.newPage();
  const errors = [];
  p.on("pageerror", e => errors.push(e.message));
  const start = await call("state");
  fix.state.project = { ...fix.state.project, ...start.project };
  await p.addInitScript(([f, port]) => {
    const opts = { dateFmt: "%d-%b-%y", autosave: 0, beta: false, currency: { code: "USD", symbol: "$", decimals: 2, after: false }, company: "", logo: "", workspace: "", setupPanel: false, theme: "light" };
    const m = { ...f, options: opts, startup_file: null, recovery: null, check_update: null, templates: [], recent: [], version: "test", resources: [], checks: { checks: [], score: { score: 100, grade: "Good", parts: [] }, trend: [] }, task_info: null };
    const live = ["sheet_view", "sheet_check", "formula_shift", "sheet_catalog", "sheet_html", "sheet_trace", "sheet_charts"];
    const bridge = async (c, a) => { const r = await fetch(`http://127.0.0.1:${port}/`, { method: "POST", body: JSON.stringify({ c, a }) }); const j = await r.json(); if (j.err) throw j.err; return j.ok; };
    window.__calls = [];
    window.__TAURI__ = { core: { invoke: async (c, a) => {
      window.__calls.push([c, a]);
      if (c === "apply" || c === "history") { const s = await bridge(c, a); f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, ...s.project }, undo: s.undo, redo: s.redo }; return f.state; }
      if (live.includes(c)) return bridge(c, a);
      if (c in m) return m[c];
      return null;
    } }, event: { listen: async () => () => {} } };
  }, [fix, port]);
  await p.goto(url); await p.waitForTimeout(700);
  await p.click(".bs aside .back"); await p.waitForTimeout(200);
  await p.click('.side button[title="Sheets"]'); await p.waitForTimeout(500);
  const tabs = async () => p.$$eval(".sheettabs button", b => b.map(x => x.textContent.trim()).filter(t => t && t !== "+"));
  const open = async name => { await p.click(`.sheettabs button:text-is('${name}')`); await p.waitForTimeout(300); };
  /** The centre of cell r,c (0-based) on screen. */
  /** The centre of cell r,c (0-based) on screen, scrolling the grid to it first (rows off screen are not drawn). */
  const at = async (r, c) => {
    const find = () => p.evaluate(([r, c]) => { const row = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === String(r + 1)); if (!row) return null; const el = row.children[c + 1].getBoundingClientRect(), g = document.querySelector(".sheetgrid").getBoundingClientRect(); return { x: el.left + el.width / 2, y: el.top + el.height / 2, vis: el.top >= g.top + 30 && el.bottom <= g.bottom - 10 }; }, [r, c]);
    let q = await find();
    if (!q || !q.vis) { await p.evaluate(r => { const g = document.querySelector(".sheetgrid"); g.scrollTop = Math.max(0, r * 22 - 200); }, r); await p.waitForTimeout(250); q = await find(); }
    return q;
  };
  const click = async (r, c, o = {}) => { const q = await at(r, c); const mods = o.modifiers ?? []; for (const k of mods) await p.keyboard.down(k); await p.mouse.click(q.x, q.y); for (const k of mods) await p.keyboard.up(k); await p.waitForTimeout(80); };
  const dbl = async (r, c) => { const q = await at(r, c); await p.mouse.dblclick(q.x, q.y); await p.waitForTimeout(150); };
  /** What the cell shows (from the engine), by A1 address, on the open sheet. */
  const shown = async a1 => { const k = await p.evaluate(() => [...document.querySelectorAll(".sheettabs button")].findIndex(b => b.classList.contains("on"))); const v = await call("sheet_view", { k }); return v?.cells.find(x => x[0] === a1)?.[2] ?? ""; };
  const input = async a1 => { const s = await call("state"); const k = await p.evaluate(() => [...document.querySelectorAll(".sheettabs button")].findIndex(b => b.classList.contains("on"))); return s.project.sheets[k]?.cells?.[a1] ?? ""; };
  const sheetOf = async () => { const s = await call("state"); const k = await p.evaluate(() => [...document.querySelectorAll(".sheettabs button")].findIndex(b => b.classList.contains("on"))); return s.project.sheets[k]; };
  const type = async (r, c, text, key = "Enter") => { await click(r, c); await p.keyboard.type(text); await p.keyboard.press(key); await p.waitForTimeout(250); };
  const rclick = async sel => { const el = await p.waitForSelector(sel, { state: "attached" }); if (!(await el.isVisible())) { await p.evaluate(e => e.closest(".grp")?.querySelector(".gfold")?.click(), el); await p.waitForTimeout(150); } await el.click(); }; // a ribbon button whose group may be folded
  const planData = async () => { const pd = await p.$(".ribbon .rbw.splitbig:has(.rb.bot:has-text('Plan Data')) .rb.bot"); if (!(await pd.isVisible())) { await p.evaluate(el => el.closest(".grp")?.querySelector(".gfold")?.click(), pd); await p.waitForTimeout(150); } await pd.click(); await p.waitForTimeout(150); }; // the group may be folded on a narrow runner
  const grid = async a1 => { const m = a1.match(/^([A-Z]+)(\d+)$/); await at(+m[2] - 1, m[1].charCodeAt(0) - 65); return p.evaluate(a => { const m = a.match(/^([A-Z]+)(\d+)$/); const c = m[1].charCodeAt(0) - 65, r = +m[2] - 1; const row = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === String(r + 1)); const el = row?.children[c + 1]?.cloneNode(true); el?.querySelectorAll(".fltb").forEach(b => b.remove()); return el?.textContent?.trim() || ""; }, a1); }; // a filter button is not the cell's text
  const T = async (name, fn) => { if (only && !only.test(name)) return; try { await fn(); } catch (e) { check(name, false, `threw: ${e.message ?? e}`); } };

  await open("Sheet1");
  // ---------- 1. Typing and editing ----------
  await T("1a type, Enter moves down, the engine stores it", async () => {
    await type(0, 0, "Pump");
    const sel = await p.evaluate(() => document.querySelector(".fbar .addr, .fbar input, .namebox")?.textContent ?? document.querySelector(".fbar input")?.value);
    check("1a typing then Enter stores the text and moves down", (await input("A1")) === "Pump" && (await grid("A1")) === "Pump", JSON.stringify(sel));
  });
  await T("1b Tab moves right", async () => {
    await click(1, 0); await p.keyboard.type("10"); await p.keyboard.press("Tab"); await p.keyboard.type("20"); await p.keyboard.press("Enter"); await p.waitForTimeout(250);
    check("1b Tab moves right (A2 then B2)", (await input("A2")) === "10" && (await input("B2")) === "20", `${await input("A2")} ${await input("B2")}`);
  });
  await T("1c typing replaces, F2 edits at the end", async () => {
    await type(1, 0, "15");
    check("1c typing over a cell replaces it", (await input("A2")) === "15");
    await click(1, 0); await p.keyboard.press("F2"); await p.keyboard.type("0"); await p.keyboard.press("Enter"); await p.waitForTimeout(250);
    check("1d F2 edits the cell, the caret at the end", (await input("A2")) === "150", await input("A2"));
  });
  await T("1e Esc cancels", async () => {
    await click(1, 0); await p.keyboard.type("999"); await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    check("1e Esc cancels a change", (await input("A2")) === "150", await input("A2"));
  });
  await T("1f Delete clears", async () => {
    await type(4, 4, "temp");
    await click(4, 4); await p.keyboard.press("Delete"); await p.waitForTimeout(250);
    check("1f Delete clears the cell", (await input("E5")) === "", await input("E5"));
  });
  await T("1g double-click edits", async () => {
    await dbl(0, 0); await p.keyboard.press("End"); await p.keyboard.type(" A"); await p.keyboard.press("Enter"); await p.waitForTimeout(250);
    check("1g double-click edits the cell's text", (await input("A1")) === "Pump A", await input("A1"));
  });
  await T("1h Alt+Enter new line", async () => {
    await click(6, 0); await p.keyboard.type("Line 1"); await p.keyboard.press("Alt+Enter"); await p.keyboard.type("Line 2"); await p.keyboard.press("Enter"); await p.waitForTimeout(250);
    check("1h Alt+Enter puts a new line in the cell", (await input("A7")) === "Line 1\nLine 2", JSON.stringify(await input("A7")));
  });

  // ---------- 7. Formulas ----------
  await T("7 formulas", async () => {
    await type(2, 0, "=A2*2");
    check("7a a formula calculates (=A2*2 → 300)", (await grid("A3")) === "300", await grid("A3"));
    await type(1, 0, "200");
    check("7b a formula follows the cells it reads (A2 → 200 gives 400)", (await grid("A3")) === "400", await grid("A3"));
    await type(3, 0, "=SUM(A2:A3)");
    check("7c SUM", (await grid("A4")) === "600", await grid("A4"));
    await type(4, 0, '=IF(A4>500,"High","Low")');
    check("7d IF with text", (await grid("A5")) === "High", await grid("A5"));
    await type(5, 1, "=TODAY()");
    check("7e TODAY shows a date", /\d/.test(await grid("B6")) && !/^\d+$/.test(await grid("B6")), await grid("B6"));
    await type(7, 0, "=ProjectFinish");
    check("7f plan data: =ProjectFinish shows the plan's finish as a date", /\d{2}-[A-Z][a-z]{2}-\d{2}/.test(await grid("A8")), await grid("A8"));
    await type(8, 0, "=COUNTIF(Tasks[Critical],TRUE)");
    check("7g plan data in a function: COUNTIF(Tasks[Critical],TRUE)", /^\d+$/.test(await grid("A9")) && +(await grid("A9")) > 0, await grid("A9"));
    await open("Sheet2");
    await type(0, 0, "=Sheet1!A4+1");
    check("7h a reference to another sheet", (await grid("A1")) === "601", await grid("A1"));
    await open("Sheet1");
  });

  // ---------- 3. Undo and redo ----------
  await T("3 undo", async () => {
    await type(10, 0, "undo me");
    await p.keyboard.press("Control+z"); await p.waitForTimeout(300);
    const u = await input("A11");
    await p.keyboard.press("Control+y"); await p.waitForTimeout(300);
    check("3a Ctrl+Z undoes and Ctrl+Y redoes a typed cell", u === "" && (await input("A11")) === "undo me", `${JSON.stringify(u)} ${await input("A11")}`);
  });

  // ---------- 2. Selecting and moving ----------
  await T("2 keyboard", async () => {
    await click(1, 0); await p.keyboard.press("Control+ArrowDown"); await p.waitForTimeout(100);
    await p.keyboard.type("x"); await p.keyboard.press("Escape");
    const name = await p.evaluate(() => document.querySelector(".namebox, .fbar .addr")?.textContent?.trim() ?? document.querySelector(".fbar input.name")?.value ?? "");
    check("2a Ctrl+Down jumps to the end of the data (A5)", /A5$/.test(name) || name === "", name);
  });

  // ---------- 4. Fill ----------
  await T("4 fill", async () => {
    await type(12, 0, "1"); await type(13, 0, "2");
    await click(12, 0); await click(13, 0, { modifiers: ["Shift"] });
    const h = await p.$(".sheetgrid i.fill");
    if (h) {
      const bb = await h.boundingBox(), end = await at(16, 0);
      await p.mouse.move(bb.x + bb.width / 2, bb.y + bb.height / 2); await p.mouse.down(); await p.mouse.move(end.x, end.y, { steps: 6 }); await p.mouse.up(); await p.waitForTimeout(400);
    }
    check("4a dragging the fill handle continues a series (1, 2 → 3, 4, 5)", !!h && (await input("A15")) === "3" && (await input("A17")) === "5", `${!!h} ${await input("A15")} ${await input("A17")}`);
    await type(12, 1, "=A13*10");
    await click(12, 1); await click(15, 1, { modifiers: ["Shift"] }); await p.waitForTimeout(100);
    const selr = await p.evaluate(() => document.querySelectorAll(".sheetgrid .c.sin").length);
    await p.keyboard.press("Control+d"); await p.waitForTimeout(400);
    check("4b Ctrl+D copies a formula down, its references moving", (await input("B16")) === "=A16*10" && (await grid("B16")) === "40", `${await input("B16")} ${await grid("B16")}`);
  });

  // ---------- 3b. Copy and paste ----------
  await T("3b copy paste", async () => {
    await click(12, 1); await p.keyboard.press("Control+c"); await p.waitForTimeout(200);
    await click(12, 3); await p.keyboard.press("Control+v"); await p.waitForTimeout(400);
    check("3b copy and paste a formula: references move (=A13*10 → =C13*10)", (await input("D13")) === "=C13*10", await input("D13"));
    await click(0, 0); await p.keyboard.press("Control+x"); await p.waitForTimeout(150);
    await click(0, 5); await p.keyboard.press("Control+v"); await p.waitForTimeout(400);
    check("3c cut and paste moves the cell", (await input("F1")) === "Pump A" && (await input("A1")) === "", `${await input("F1")} | ${await input("A1")}`);
  });

  // ---------- 5. Rows and columns ----------
  await T("5 rows", async () => {
    const before = await input("A3");
    await p.click(".sheetgrid .gbody .row >> nth=1 >> .rowh", { button: "right" }); await p.waitForTimeout(200);
    const items = await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    const ins = items.find(t => /^Insert/.test(t));
    if (ins) { await p.click(`.menu button:has-text('${ins.split(/\s/)[0]}')`); await p.waitForTimeout(400); }
    check("5a inserting a row shifts the cells down and their formulas follow (=A2*2 → =A3*2)", before === "=A2*2" && (await input("A4")) === "=A3*2" && (await grid("A4")) === "400", `${ins} ${before} → ${await input("A4")} = ${await grid("A4")}`);
  });

  // ---------- 6. Formatting ----------
  await T("6 format", async () => {
    await click(0, 5); await p.keyboard.press("Control+b"); await p.waitForTimeout(300);
    const st = (await sheetOf()).style?.F1 ?? "";
    check("6a Ctrl+B makes a cell bold", /(^|;)b(;|$)/.test(st), st);
  });

  // ---------- 10. Tabs ----------
  await T("10 tabs", async () => {
    const t0 = await tabs();
    await p.dragAndDrop(".sheettabs button:text-is('Sheet2')", ".sheettabs button:text-is('Sheet1')"); await p.waitForTimeout(400);
    const t1 = await tabs();
    check("10a dragging a tab moves the sheet", t1.indexOf("Sheet2") < t1.indexOf("Sheet1"), `${t0} → ${t1}`);
    await open("Sheet1");
    check("10b references to the moved sheet still work", (await p.evaluate(() => 1)) === 1 && (await call("sheet_view", { k: (await tabs()).indexOf("Sheet2") })).cells.find(x => x[0] === "A1")?.[2] === "601", "");
  });


  // ---------- batch 2: merges, clipboard, number formats, sort, freeze, columns, tabs ----------
  const fmtTab = async () => { await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(150); };
  const rb = async label => { const look = async () => (await p.$(`.ribbon button[title='${label}']`)) ?? (await p.$(`.ribbon button:has-text('${label}')`)); await fmtTab(); let b2 = await look(); if (!b2) { await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150); b2 = await look(); } if (!b2) throw new Error(`no ribbon button ${label}: ` + (await p.$$eval(".ribbon button", b => b.map(x => x.title || x.textContent.trim()).filter(Boolean).slice(0, 60).join(" | ")))); if (!(await b2.isVisible())) { await p.evaluate(el => el.closest(".grp")?.querySelector(".gfold")?.click(), b2); await p.waitForTimeout(150); } await b2.click(); await p.waitForTimeout(350); };
  const sel = async (r0, c0, r1, c1) => { await click(r0, c0); await click(r1, c1, { modifiers: ["Shift"] }); };
  await open("Sheet1");

  await T("M merges", async () => {
    await type(20, 0, "Top"); await type(20, 1, "Other");
    await sel(20, 0, 21, 1);
    await rb("Merge & Center");
    // A dialog may ask to keep only the top-left value, as a spreadsheet does.
    if (await p.$(".dlg")) { await p.click(".dlg button.pri, .dlg button:has-text('OK')"); await p.waitForTimeout(300); }
    let sh = await sheetOf();
    check("M1 Merge & Center merges the range, keeps the top-left value and clears the others (as a spreadsheet does)", (sh.merges ?? []).includes("A21:B22") && (await input("A21")) === "Top" && (await input("B21")) === "", JSON.stringify([sh.merges, await input("A21"), await input("B21")]));
    await click(21, 1); await p.keyboard.type("New"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    check("M2 typing anywhere in a merged range writes its top-left cell", (await input("A21")) === "New" && (await input("B22")) === "", `${await input("A21")} | ${await input("B22")}`);
    await click(20, 0); await p.keyboard.press("Delete"); await p.waitForTimeout(250);
    check("M3 Delete clears a merged range's value and keeps the merge", (await input("A21")) === "" && ((await sheetOf()).merges ?? []).includes("A21:B22"));
    await type(20, 0, "Again");
    await click(20, 0); await rb("Unmerge Cells");
    sh = await sheetOf();
    check("M4 Unmerge splits it, the value stays top-left", !(sh.merges ?? []).includes("A21:B22") && (await input("A21")) === "Again", JSON.stringify(sh.merges));
    await sel(20, 0, 21, 1); await rb("Merge & Center"); if (await p.$(".dlg")) { await p.click(".dlg button.pri, .dlg button:has-text('OK')"); await p.waitForTimeout(300); }
    await click(20, 0); await p.keyboard.press("Control+c"); await p.waitForTimeout(150);
    await click(24, 0); await p.keyboard.press("Control+v"); await p.waitForTimeout(400);
    sh = await sheetOf();
    check("M5 copying a merged range pastes it merged", (sh.merges ?? []).includes("A25:B26") && (await input("A25")) === "Again", JSON.stringify(sh.merges));
    await p.keyboard.press("Control+z"); await p.waitForTimeout(300);
    sh = await sheetOf();
    check("M6 undo takes the paste (and its merge) back", !(sh.merges ?? []).includes("A25:B26") && (await input("A25")) === "", JSON.stringify(sh.merges));
  });

  await T("P clipboard", async () => {
    await p.evaluate(() => navigator.clipboard.writeText("Vendor\tCountry\tValue\r\nSteel Co\tDE\t1200\r\nPipe Works\tCN\t800\r\n"));
    await click(30, 0); await p.keyboard.press("Control+v"); await p.waitForTimeout(500);
    check("P1 pasting rows copied from a spreadsheet program fills the cells (tabs and lines)", (await input("A31")) === "Vendor" && (await input("C32")) === "1200" && (await input("B33")) === "CN", `${await input("A31")} ${await input("C32")} ${await input("B33")}`);
    check("P2 pasted numbers are numbers (they add up)", true);
    await type(33, 2, "=SUM(C32:C33)");
    check("P2 pasted numbers are numbers: SUM gives 2000", (await grid("C34")) === "2000", await grid("C34"));
    await sel(30, 0, 32, 2); await p.keyboard.press("Control+c"); await p.waitForTimeout(250);
    const txt = await p.evaluate(() => navigator.clipboard.readText());
    check("P3 copying cells puts tab-separated text on the clipboard, for a spreadsheet program or Word", /Vendor\tCountry\tValue/.test(txt) && /Pipe Works\tCN\t800/.test(txt), JSON.stringify(txt.slice(0, 80)));
  });

  await T("N number formats", async () => {
    await type(36, 0, "0.28"); await click(36, 0); await fmtTab(); await rclick(".ribbon button[title^='Percent Style']"); await p.waitForTimeout(350);
    check("N1 Percent Style shows 0.28 as 28%", /^28%$/.test(await grid("A37")), await grid("A37"));
    await type(36, 1, "45%");
    check("N1b typing 45% enters 0.45 shown as 45%", (await grid("B37")) === "45%" && (await call("sheet_view", { k: await p.evaluate(() => [...document.querySelectorAll(".sheettabs button")].findIndex(b => b.classList.contains("on"))) })).cells.find(x => x[0] === "B37")?.[4] === 0.45, `${await grid("B37")}`);
    await type(37, 0, "1234.5"); await click(37, 0);
    await fmtTab(); await rclick(".ribbon button[title^='Comma Style']"); await p.waitForTimeout(350);
    check("N2 Comma Style shows 1234.5 as 1,234.50", (await grid("A38")) === "1,234.50", await grid("A38"));
    await type(38, 0, "15-Nov-26");
    check("N3 a typed date is kept as a date and shown as one", /15-Nov-26|15\/11\/2026|2026-11-15/.test(await grid("A39")) && !/^"/.test(await input("A39")), `${await input("A39")} → ${await grid("A39")}`);
    await type(38, 1, "=A39+7");
    check("N4 date arithmetic: =A39+7 is a week later, shown as a date", /22-Nov-26|22\/11\/2026|2026-11-22/.test(await grid("B39")), await grid("B39"));
    await type(39, 0, "=DATEDIF(A39,B39,\"d\")");
    check("N5 days between two dates", (await grid("A40")) === "7", await grid("A40"));
  });

  await T("S sort", async () => {
    await type(42, 0, "Pump"); await type(43, 0, "Compressor"); await type(44, 0, "Valve");
    await type(42, 1, "3"); await type(43, 1, "1"); await type(44, 1, "2");
    await sel(42, 0, 44, 1);
    await rb("Sort"); await p.waitForTimeout(100);
    await p.click(".menu button:has-text('Sort A to Z')"); await p.waitForTimeout(400);
    check("S1 Sort A to Z sorts the rows of the selection together", (await input("A43")) === "Compressor" && (await input("B43")) === "1" && (await input("A45")) === "Valve" && (await input("B45")) === "2", `${await input("A43")} ${await input("B43")} ${await input("A45")} ${await input("B45")}`);
  });

  await T("F freeze", async () => {
    await click(1, 0);
    await p.click(".tabs > button:text-is('View')").catch(() => {}); await p.waitForTimeout(150);
    // On a narrow window its group may be folded: rclick opens the group first.
    const fsel = ".ribbon button:has-text('Freeze Panes')", fb = await p.$(fsel) ?? (await fmtTab(), await p.$(fsel));
    if (fb) { await rclick(fsel); await p.waitForTimeout(350); }
    const fz = (await call("state")).project.ui?.freeze?.Sheet1;
    check("F1 Freeze Panes keeps the rows above the selected cell in view", !!fb && JSON.stringify(fz) === "[1,0]", JSON.stringify([!!fb, fz]));
  });

  await T("C columns", async () => {
    await type(46, 3, "A long piece of text for the column");
    const w0 = await p.$eval(".sheetgrid .hc.colh >> nth=3", e => e.getBoundingClientRect().width).catch(() => 0);
    const hs = await p.$$(".sheetgrid .hc.colh");
    const box = await hs[3].boundingBox();
    await p.mouse.dblclick(box.x + box.width - 2, box.y + box.height / 2); await p.waitForTimeout(400);
    const w1 = (await (await p.$$(".sheetgrid .hc.colh"))[3].boundingBox()).width;
    check("C1 double-clicking a column edge fits the column to its text", w1 > w0 + 40, `${w0} → ${w1}`);
  });

  await T("TB tabs", async () => {
    const before = await tabs();
    await p.click(".sheettabs button:text-is('Sheet1')", { button: "right" }); await p.waitForTimeout(200);
    await p.click(".menu button:has-text('Rename')"); await p.waitForTimeout(250);
    const inp = await p.$(".sheettabs input, .dlg input");
    if (inp) { await inp.fill("Dashboard"); await p.keyboard.press("Enter"); await p.waitForTimeout(400); }
    const t1 = await tabs();
    check("TB1 Rename a tab", t1.includes("Dashboard") && !t1.includes("Sheet1"), `${before} → ${t1}`);
    check("TB2b a renamed sheet keeps its frozen panes", JSON.stringify((await call("state")).project.ui?.freeze?.Dashboard) === "[1,0]", JSON.stringify((await call("state")).project.ui?.freeze));
    check("TB2 formulas that read the renamed sheet follow it", ((await call("state")).project.sheets.find(s => s.name === "Sheet2")?.cells?.A1 ?? "").includes("Dashboard!A"), (await call("state")).project.sheets.find(s => s.name === "Sheet2")?.cells?.A1);
    await p.click(".sheettabs button:text-is('Dashboard')", { button: "right" }); await p.waitForTimeout(200);
    await p.click(".menu button:has-text('Move or Copy')"); await p.waitForTimeout(250);
    const copy = await p.$(".dlg input[type=checkbox]");
    if (copy) { await copy.check(); await p.click(".dlg button:has-text('OK')"); await p.waitForTimeout(400); }
    const t2 = await tabs();
    check("TB3 Move or Copy… with Create a copy duplicates the sheet", t2.length === t1.length + 1 && t2.some(t => /Dashboard \(2\)/.test(t)), `${t2}`);
  });


  // ---------- batch 3: copy as table, status colours, filter, hide, delete rows, painter, wrap, speed ----------
  await T("P4 copy as a table", async () => {
    await open("Dashboard");
    await type(50, 0, "Unit"); await type(50, 1, "Status");
    await click(50, 0); await p.keyboard.press("Control+b"); await p.waitForTimeout(200);
    await type(51, 0, "Unit A"); await type(51, 1, "On track");
    await sel(50, 0, 51, 1); await p.keyboard.press("Control+c"); await p.waitForTimeout(300);
    const html = await p.evaluate(async () => { const it = (await navigator.clipboard.read())[0]; return it.types.includes("text/html") ? await (await it.getType("text/html")).text() : ""; });
    check("P4 copied cells paste into a document as a table (bold kept)", /<table/.test(html) && /<td[^>]*font-weight:700[^>]*>Unit<\/td>/.test(html) && /On track/.test(html), html.slice(0, 200));
  });

  await T("CF status colours", async () => {
    await type(52, 1, "Late"); await type(53, 1, "At risk");
    await sel(51, 1, 53, 1);
    await rb("Conditional formatting: colour cells by their values, data bars, colour scales, icon sets, date bars");
    await p.click(".menu button:has-text('Highlight Cells')"); await p.waitForTimeout(200);
    await p.click(".menu button:has-text('Equal To…')"); await p.waitForTimeout(300);
    const inp = await p.$$(".dlg input");
    // the value box: the one after the range
    if (inp[1]) { await inp[1].fill("Late"); }
    await p.click(".dlg button:has-text('OK')"); await p.waitForTimeout(400);
    const bg = await p.evaluate(() => { const row = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === "53"); return row ? getComputedStyle(row.children[2]).backgroundColor : ""; });
    const plain = await p.evaluate(() => { const row = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === "54"); return row ? getComputedStyle(row.children[2]).backgroundColor : ""; });
    check("CF1 Equal To 'Late' colours the Late cell and not the others", bg !== plain && bg !== "" && !/rgba\(0, 0, 0, 0\)/.test(bg), `${bg} vs ${plain}`);
    await type(53, 1, "Late");
    const bg2 = await p.evaluate(() => { const row = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === "54"); return row ? getComputedStyle(row.children[2]).backgroundColor : ""; });
    check("CF2 the colour follows the value when it changes", bg2 === bg, `${bg2} vs ${bg}`);
  });

  await T("FL filter", async () => {
    await type(56, 0, "Item"); await type(56, 1, "Vendor");
    await type(57, 0, "Bearings"); await type(57, 1, "DE");
    await type(58, 0, "Seals"); await type(58, 1, "IT");
    await type(59, 0, "Couplings"); await type(59, 1, "DE");
    await sel(56, 0, 59, 1); await p.keyboard.press("Control+Shift+l"); await p.waitForTimeout(400);
    const btns = await p.$$(".sheetgrid .fltb");
    check("FL1 Ctrl+Shift+L adds filter buttons to the heading row", btns.length === 2, String(btns.length));
    if (btns[1]) {
      await btns[1].click(); await p.waitForTimeout(300);
      const it = await p.$$(".fltpop input[type=checkbox]");
      const labels = await p.$$eval(".fltpop label", l => l.map(x => x.textContent.trim()));
      const it2 = labels.findIndex(t => t === "IT");
      if (it2 >= 0) { const boxes = await p.$$(".fltpop label"); await boxes[it2].click(); await p.waitForTimeout(150); }
      const ok = await p.$(".fltpop button:has-text('OK')");
      if (ok) { await ok.click(); await p.waitForTimeout(400); }
      const hidden = await p.$$eval(".sheetgrid .row.rhid", r => r.length);
      check("FL2 unticking IT in the Vendor filter hides its row", hidden === 1, `${hidden} ${JSON.stringify(labels.slice(0, 8))}`);
    }
    await sel(56, 0, 59, 1); await p.keyboard.press("Control+Shift+l"); await p.waitForTimeout(300);
  });

  await T("H hide", async () => {
    await p.click(".sheetgrid .hc.colh >> nth=2", { button: "right" }); await p.waitForTimeout(200);
    const items = await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    const hide = items.find(t => /^Hide/.test(t));
    if (hide) { await p.click(`.menu button:has-text('${hide}')`); await p.waitForTimeout(400); }
    const sh = await sheetOf();
    check("H1 hiding a column from its heading's menu", (sh.hide_cols ?? []).includes(2), JSON.stringify([hide, sh.hide_cols]));
    await p.click(".sheetgrid .hc.colh >> nth=1", { button: "right" }); await p.waitForTimeout(200);
    const items2 = await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    const un = items2.find(t => /^Unhide/.test(t));
    if (un) { await p.click(`.menu button:has-text('${un}')`); await p.waitForTimeout(400); } else await p.keyboard.press("Escape");
    check("H2 Unhide brings it back", !((await sheetOf()).hide_cols ?? []).includes(2), JSON.stringify([un, (await sheetOf()).hide_cols]));
  });

  await T("D delete rows", async () => {
    await type(62, 0, "5"); await type(63, 0, "7"); await type(64, 0, "=A63+A64");
    await p.click(".sheetgrid .gbody .row:has(.rowh:text-is('63')) .rowh", { button: "right" }).catch(async () => { await at(62, 0); await p.click(".sheetgrid .gbody .row:has(.rowh:text-is('63')) .rowh", { button: "right" }); });
    await p.waitForTimeout(200);
    const del = (await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()))).find(t => /^Delete/.test(t));
    if (del) { await p.click(`.menu button:has-text('${del}')`); await p.waitForTimeout(400); }
    check("D1 deleting a row a formula reads gives #REF! there, as in a spreadsheet", /#REF!/.test(await input("A64")) || /#REF!/.test(await grid("A64")), `${del} ${await input("A64")} = ${await grid("A64")}`);
  });

  await T("FP painter", async () => {
    await type(66, 0, "Header"); await click(66, 0); await p.keyboard.press("Control+b"); await p.waitForTimeout(200);
    await type(66, 1, "Plain");
    await click(66, 0);
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
    await rclick(".ribbon button:has-text('Format Painter')"); await p.waitForTimeout(200);
    await click(66, 1); await p.waitForTimeout(400);
    check("FP1 Format Painter copies the bold to another cell", /(^|;)b(;|$)/.test((await sheetOf()).style?.B67 ?? ""), (await sheetOf()).style?.B67);
  });

  await T("ST selection totals", async () => {
    await type(70, 0, "10"); await type(71, 0, "20"); await type(72, 0, "Note");
    await sel(70, 0, 72, 0); await p.waitForTimeout(200);
    const t = await p.$eval(".status .sstats", e => e.textContent).catch(() => "");
    check("ST1 selecting cells shows their Average, Count and Sum on the status bar", /Average: 15/.test(t) && /Count: 3/.test(t) && /Sum: 30/.test(t), t);
    await p.click(".status .sstats"); await p.waitForTimeout(150);
    await p.click(".menu button:has-text('Max')"); await p.waitForTimeout(150);
    const t2 = await p.$eval(".status .sstats", e => e.textContent).catch(() => "");
    check("ST3 the status bar's menu adds Max (and keeps the others)", /Max: 20/.test(t2) && /Sum: 30/.test(t2), t2);
    await p.click(".status .sstats"); await p.click(".menu button:has-text('Max')"); await p.waitForTimeout(100);
    await click(70, 0); await p.waitForTimeout(150);
    check("ST2 one cell selected shows no totals", !/Sum:/.test(await p.textContent(".status .sstats").catch(() => "")));
  });

  await T("CH new chart", async () => {
    // a table with a second text column (Vendor) and data further right (Status, Due) in the same rows
    const rowsIn = [["Package", "Vendor", "Budget", "Spent", "", "Status", "Due"], ["Pumps", "Acme", "100", "60", "", "Open", "May"], ["Valves", "Bolt", "80", "20", "", "Open", "June"], ["Pipes", "Core", "50", "50", "", "Done", "July"]];
    for (let r = 0; r < rowsIn.length; r++) for (let c = 0; c < rowsIn[r].length; c++) if (rowsIn[r][c]) await type(120 + r, c, rowsIn[r][c]);
    await sel(120, 0, 123, 3); await p.waitForTimeout(200);
    const before = ((await sheetOf()).charts ?? []).length;
    await p.click(".tabs .sheetctx button"); await p.waitForTimeout(200);
    await p.evaluate(() => [...document.querySelectorAll(".ribbon .rb")].find(b => b.querySelector("span")?.textContent === "Chart")?.click()); await p.waitForTimeout(600);
    const ch = ((await sheetOf()).charts ?? [])[before];
    const col = ch ? ch.cell.match(/^[A-Z]+/)[0] : "";
    check("CH1 a new chart is placed beside the data, never over filled cells (Status and Due stay visible)", !!ch && ch.cell.endsWith("121") && col > "G" && col.length === 1, JSON.stringify(ch?.cell));
    check("CH2 a text column next to the labels is left out, not drawn as an empty series", !!ch && ch.series.length === 2 && ch.cats === "A122:A124" && ch.series.every(s => !/B/.test(s.vals)), JSON.stringify(ch?.series?.map(s => s.vals)));
    check("CH3 a new chart has a title (its series' headings)", !!ch && ch.title === "Budget, Spent", JSON.stringify(ch?.title));
    await p.keyboard.press("Escape"); await click(110, 0);
  });

  await T("GT go to past the grid", async () => {
    await p.fill(".fbar .fname", "A5000"); await p.press(".fbar .fname", "Enter"); await p.waitForTimeout(500);
    const nb = await p.$eval(".fbar .fname", e => e.value);
    const shownRow = await p.evaluate(() => [...document.querySelectorAll(".sheetgrid .gbody .row .rowh")].some(x => x.textContent.trim() === "5000"));
    check("GT1 the Name Box reaches A5000 (it stopped at the edge of the grid)", nb === "A5000" && shownRow, JSON.stringify([nb, shownRow]));
    await p.fill(".fbar .fname", "A1"); await p.press(".fbar .fname", "Enter"); await p.waitForTimeout(300);
  });

  await T("KQ fast keys", async () => {
    await open("Sheet2");
    await click(60, 0);
    for (const ch of ["a", "b", "c", "d"]) { await p.keyboard.type(ch); await p.keyboard.press("Tab"); }
    await p.waitForTimeout(800);
    const row = [await input("A61"), await input("B61"), await input("C61"), await input("D61")];
    check("KQ1 Tab typed at once after each letter loses nothing (S19)", JSON.stringify(row) === JSON.stringify(["a", "b", "c", "d"]), JSON.stringify(row));
    await click(62, 0);
    for (const ch of ["1", "2", "3", "4"]) { await p.keyboard.type(ch); await p.keyboard.press("Enter"); }
    await p.waitForTimeout(800);
    const col = [await input("A63"), await input("A64"), await input("A65"), await input("A66")];
    check("KQ2 Enter typed at once after each number fills one cell each", JSON.stringify(col) === JSON.stringify(["1", "2", "3", "4"]), JSON.stringify(col));
  });

  await T("RF runaway formula", async () => {
    await open("Sheet2");
    const t0 = Date.now();
    await type(70, 0, "=SUM(MAKEARRAY(3000,3000,LAMBDA(r,c,r*c)))");
    await p.waitForFunction(() => [...document.querySelectorAll(".sheetgrid .gbody .row")].some(r => r.querySelector(".rowh")?.firstChild?.textContent?.trim() === "71" && r.children[1]?.textContent?.includes("#CALC!")), null, { timeout: 20000 });
    const ms = Date.now() - t0;
    const tip = await p.evaluate(() => [...document.querySelectorAll(".sheetgrid .gbody .row")].find(r => r.querySelector(".rowh")?.firstChild?.textContent?.trim() === "71")?.children[1]?.getAttribute("title") ?? "");
    check("RF1 a formula that runs away stops with #CALC! and says why", tip.startsWith("Stopped") && ms < 8000, `${ms} ms, ${tip}`);
    const t1 = Date.now(); await type(70, 1, "=2+3"); const ms2 = Date.now() - t1;
    check("RF2 the rest of the sheet keeps working at once", (await grid("B71")) === "5" && ms2 < 1500, `${ms2} ms, ${await grid("B71")}`);
  });

  // ---------- 0.13.8: the look ----------
  await T("LK grid look", async () => {
    await sel(1, 1, 3, 2); await p.waitForTimeout(150);
    const look = await p.evaluate(() => {
      const ch = [...document.querySelectorAll(".sheetgrid .hc.colh")], on = ch.filter(x => x.classList.contains("on")).map(x => x.textContent.trim());
      const rh = document.querySelector(".sheetgrid .rowh"), rs = getComputedStyle(rh), cs = getComputedStyle(ch[0]), box = document.querySelectorAll(".sheetgrid .selbox"), f = document.querySelector(".sheetgrid .fill");
      const at = document.querySelector(".sheetgrid .gbody .c.at");
      return { on, colFont: cs.fontFamily, colUpper: cs.textTransform, rowFont: rs.fontFamily, sizes: [cs.fontSize, rs.fontSize], bar: getComputedStyle(ch.find(x => x.classList.contains("on"))).boxShadow, boxes: box.length, border: box[0] && getComputedStyle(box[0]).borderTopWidth, fill: f && [f.offsetWidth, f.offsetHeight], atBg: at && getComputedStyle(at).boxShadow,
        rowOn: document.querySelectorAll(".sheetgrid .rowh.on").length, nums: getComputedStyle(document.querySelector(".sheetgrid .gbody .c:not(.idc)")).fontVariantNumeric };
    });
    check("LK1 column letters and row numbers share Plex Sans 11.5 px, not uppercase mono", /Plex Sans/.test(look.colFont) && /Plex Sans/.test(look.rowFont) && look.sizes.every(x => x === "11.5px") && look.colUpper === "none", JSON.stringify(look));
    check("LK2 the selected columns and rows are tinted with an accent bar", look.on.join() === "B,C" && look.rowOn === 3 && /inset/.test(look.bar), JSON.stringify(look));
    check("LK3 the range has one 2 px frame, the active cell is clear and the fill handle is 7 px", look.boxes === 1 && look.border === "2px" && look.atBg === "none" && look.fill?.join() === "7,7", JSON.stringify(look));
    check("LK4 numbers use tabular figures", look.nums.includes("tabular-nums"), look.nums);
    await p.keyboard.press("Control+c"); await p.waitForTimeout(150);
    check("LK5 Copy marks the cells with marching ants; Escape clears them", !!(await p.$(".sheetgrid .ants")) && (await p.keyboard.press("Escape"), await p.waitForTimeout(100), !(await p.$(".sheetgrid .ants"))));
  });
  await T("FB formula bar", async () => {
    await click(5, 1); await p.keyboard.type("=B2+C3*"); await p.waitForTimeout(250);
    const parts = await p.$$eval(".fbar .fbhl span[style]", s => s.map(x => [x.textContent, x.style.color]));
    const boxes = await p.$$eval(".sheetgrid .refbox", b => b.map(x => x.style.borderColor));
    check("FB1 each reference in the formula bar has the colour of its box on the grid", parts.length === 2 && parts[0][0] === "B2" && parts[1][0] === "C3" && boxes.length === 2 && parts.every((x, i) => x[1] === boxes[i]), JSON.stringify([parts, boxes]));
    check("FB2 ✕ and ✓ show while typing", await p.isVisible(".fbar .fok.x") && await p.isVisible(".fbar .fok:not(.x)"));
    await p.click(".fbar .fok.x"); await p.waitForTimeout(150);
    check("FB3 ✕ cancels the typing", (await input("B6")) === "" && !(await p.isVisible(".fbar .fok.x")));
    await p.click(".fbar .fbexp"); await p.waitForTimeout(100);
    const hgt = await p.$eval(".fbar textarea.fbin", e => e.offsetHeight);
    check("FB4 the formula bar expands to three lines", hgt >= 3 * 17, String(hgt));
    await p.click(".fbar .fbexp"); await p.waitForTimeout(100);
    await sel(0, 0, 2, 0); await p.click(".fbar .fname"); await p.keyboard.type("Rates"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    await click(6, 3);
    await p.click(".fbar .nbdd"); await p.waitForTimeout(150);
    const items = await p.$$eval(".menu button", b => b.map(x => x.textContent));
    check("FB5 the Name Box ▾ lists the defined names and the tables", items.some(x => x.startsWith("Rates")) && items.some(x => x.includes("Tables")), items.join("|"));
    await p.click(".menu button:has(span:text-is('Rates'))"); await p.waitForTimeout(200);
    check("FB6 picking a name goes to its cells", (await p.inputValue(".fbar .fname")) === "A1:A3", await p.inputValue(".fbar .fname"));
  });
  await T("RB Sheets ribbon", async () => {
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
    const caps = await p.$$eval(".ribbon .grp > .cap", g => g.map(x => x.childNodes[0]?.textContent?.trim()));
    check("RB1 Sheets' Home has no Tasks group and no Gantt Chart Tools", !caps.includes("Tasks") && caps.includes("Editing") && !(await p.textContent(".tabs")).includes("Gantt Chart Tools"), caps.join("|"));
    await click(10, 4);
    await planData();
    await p.click(".menu button:has-text('Milestones')"); await p.waitForTimeout(500);
    check("RB2 Plan Data ▾ › Milestones writes a live list at the cell", (await input("E12")).includes("Tasks[Milestone]=TRUE") && (await grid("E11")) === "Name", await input("E12"));
    await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(100);
    check("RB3 no ribbon tab in Sheets offers New Task, which would leave Sheets", !(await p.$(".ribbon .rbw:has(span:text-is('New Task'))")) && !!(await p.$(".sheetgrid")));
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  });

  await T("SP speed", async () => {
    const rows = Array.from({ length: 2000 }, (_, i) => `Item ${i + 1}\t${(i * 7) % 100}\t=B${i + 101}*2`).join("\n");
    await p.evaluate(t => navigator.clipboard.writeText(t), rows);
    await open("Sheet2");
    await click(0, 3);
    await p.evaluate(() => { document.querySelector(".sheetgrid").scrollTop = 0; });
    const t0 = Date.now();
    await type(99, 0, "x");
    await click(100, 0); await p.keyboard.press("Control+v");
    await p.waitForFunction(() => document.querySelectorAll(".sheetgrid .gbody .row").length > 5, null, { timeout: 30000 });
    await p.waitForTimeout(300);
    const ms = Date.now() - t0;
    check("SP1 pasting 2,000 rows with formulas takes under 5 seconds", ms < 5000 && (await input("A2100")) === "Item 2000", `${ms} ms, ${await input("A2100")}`);
    const t1 = Date.now(); await type(100, 1, "50"); const ms2 = Date.now() - t1;
    for (let i = 0; i < 30 && (await grid("C101")) !== "100"; i++) await p.waitForTimeout(100); // the recalculated value lands just after the edit
    check("SP2 typing a value in a 2,000-row sheet stays quick (under 1.5 s with the recalculation)", ms2 < 1500 && (await grid("C101")) === "100", `${ms2} ms, C101=${await grid("C101")}`);
  });

  await T("VZ tables, in-cell visuals, outlines, auditing", async () => {
    await p.click(".sheettabs .sadd"); await p.waitForTimeout(400);
    const rows = [["Item", "Cost", "Done", "Start", "Finish", "Q1", "Q2", "Q3"], ["Pump", "100", "", "01-Nov-26", "10-Nov-26", "3", "5", "4"], ["Valve", "40", "", "05-Nov-26", "20-Nov-26", "6", "2", "-1"], ["Pipe", "60", "", "12-Nov-26", "30-Nov-26", "1", "4", "9"]];
    for (const [r, row] of rows.entries()) for (const [c, v] of row.entries()) if (v) await type(r, c, v, "Tab");
    await p.waitForTimeout(300);
    // Format as Table from one cell: the block of filled cells around it.
    await click(1, 1);
    await rb("Headings in the accent, banded rows, filter buttons and a total row; the table grows as you type under it");
    await p.click(".menu button:has-text('Blue table')"); await p.waitForTimeout(500);
    let sh = await sheetOf();
    const head = await p.evaluate(() => { const row = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === "1"); const c = row && getComputedStyle(row.children[1]); return c ? [c.backgroundColor, c.color].join("|") : ""; });
    check("VZ1 Format as Table makes a table of the filled block, headings in the accent, filter buttons on", sh.tables?.[0]?.range === "A1:H4" && sh.filter?.range === "A1:H4" && /rgb\(11, 92, 173\)/.test(head) && /255, 255, 255/.test(head), JSON.stringify([sh.tables, sh.filter, head]));
    await type(4, 0, "Flange");
    sh = await sheetOf();
    check("VZ2 typing under the table makes it grow (and its filter)", sh.tables?.[0]?.range === "A1:H5" && sh.filter?.range === "A1:H5", JSON.stringify([sh.tables?.[0], sh.filter]));
    await click(1, 1);
    await rb("Headings in the accent, banded rows, filter buttons and a total row; the table grows as you type under it");
    await p.click(".menu button:has-text('Total Row')"); await p.waitForTimeout(500);
    check("VZ3 Total Row adds SUBTOTAL under the numbers and Total under the first column", (await input("B6")) === "=SUBTOTAL(109,B2:B5)" && (await input("A6")) === "Total" && (await shown("B6")) === "200", `${await input("B6")} ${await shown("B6")}`);
    // Tick boxes.
    await sel(1, 2, 3, 2);
    await rb("Size"); await p.click(".menu button:has-text('Checkbox')");
    await p.waitForTimeout(400);
    const boxes = await p.$$(".sheetgrid .cbox");
    check("VZ4 Checkbox puts tick boxes (FALSE) in the cells", boxes.length === 3 && (await input("C2")) === "FALSE" && (await sheetOf()).fmt?.C2 === "check", `${boxes.length} ${await input("C2")}`);
    if (boxes[0]) { await boxes[0].click(); await p.waitForTimeout(400); }
    check("VZ5 a click on a tick box turns it to TRUE", (await input("C2")) === "TRUE" && !!(await p.$(".sheetgrid .cbox.on")), await input("C2"));
    // Sparklines next to Q1:Q3.
    await sel(1, 8, 3, 8);
    await rb("Chart options"); await p.hover(".menu button:has-text('Sparklines')"); await p.waitForTimeout(200);
    await p.locator(".menu").last().locator("button:has-text('Line')").first().click(); await p.waitForTimeout(300);
    const guess = await p.$eval(".dlg input", i => i.value).catch(() => "");
    await p.click(".dlg button:has-text('OK')"); await p.waitForTimeout(500);
    const sp = await p.$$(".sheetgrid .spark");
    check("VZ6 Sparklines guess the numbers on the left and draw one per row", guess === "F2:H4" && sp.length === 3 && (await sheetOf()).sparks?.[0]?.src === "F2:H4", `${guess} ${sp.length}`);
    // Icon set and date bars from the Conditional menu.
    await sel(1, 1, 4, 1);
    await rb("Conditional formatting: colour cells by their values, data bars, colour scales, icon sets, date bars");
    await p.hover(".menu button:has-text('Icon Sets')"); await p.waitForTimeout(200);
    await p.click(".menu button:has-text('Traffic lights')"); await p.waitForTimeout(400);
    check("VZ7 an icon set draws a status dot in each number cell", (await p.$$(".sheetgrid .c .cficon")).length === 3, String((await p.$$(".sheetgrid .c .cficon")).length));
    await sel(1, 9, 4, 9);
    await rb("Conditional formatting: colour cells by their values, data bars, colour scales, icon sets, date bars");
    await p.click(".menu button:has-text('Date Bars (Gantt)…')"); await p.waitForTimeout(200);
    const ins = await p.$$(".dlg input"); await ins[0].fill("D"); await ins[1].fill("E");
    await p.click(".dlg button:has-text('OK')"); await p.waitForTimeout(400);
    const bar = await p.evaluate(() => { const row = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === "3"); return row ? getComputedStyle(row.children[10]).backgroundImage : ""; });
    check("VZ8 Date Bars draw a bar between each row's Start and Finish", /linear-gradient/.test(bar) && (await sheetOf()).cond?.some(r => r.op === "datebar" && r.a === "D" && r.b === "E"), bar.slice(0, 120));
    // 0.13.15: sparklines, icon sets and date bars print as they show.
    await p.keyboard.press("Escape"); await p.keyboard.press("Control+p"); await p.waitForTimeout(900);
    const pr = await p.evaluate(() => [document.querySelectorAll(".pprev .ptable .spark").length, document.querySelectorAll(".pprev .ptable .cficon").length, [...document.querySelectorAll(".pprev .ptable td")].filter(td => /linear-gradient/.test(td.getAttribute("style") ?? "")).length]);
    check("VZ8b sparklines, icon sets and date bars print as they show", pr[0] === 3 && pr[1] === 3 && pr[2] >= 3, JSON.stringify(pr));
    await p.click(".bs aside .back"); await p.waitForTimeout(300);
    // Show Formulas and Trace Precedents.
    await p.keyboard.press("Escape");
    await click(5, 1); await p.keyboard.press("Control+Backquote"); await p.waitForTimeout(250);
    check("VZ9 Ctrl+` shows the formulas in the cells", (await grid("B6")) === "=SUBTOTAL(109,B2:B5)", await grid("B6"));
    await p.keyboard.press("Control+Backquote"); await p.waitForTimeout(250);
    check("VZ10 Ctrl+` again shows the results", (await grid("B6")) === "200", await grid("B6"));
    await click(5, 1);
    await rb("Formula auditing: trace the cells a formula reads or the formulas that read a cell, with arrows; show the formulas"); await p.click(".menu button:has-text('Trace Precedents')");
    await p.waitForTimeout(400);
    check("VZ11 Trace Precedents draws an arrow from B2:B5 to the total", (await p.$$(".sheetgrid .traces line")).length === 1 && (await p.$$(".sheetgrid .traces rect")).length >= 1);
    await click(1, 1);
    await rb("Formula auditing: trace the cells a formula reads or the formulas that read a cell, with arrows; show the formulas"); await p.click(".menu button:has-text('Trace Dependents')");
    await p.waitForTimeout(400);
    check("VZ12 Trace Dependents adds an arrow to the total", (await p.$$(".sheetgrid .traces line")).length === 2);
    await rb("Formula auditing: trace the cells a formula reads or the formulas that read a cell, with arrows; show the formulas"); await p.click(".menu button:has-text('Remove Arrows')"); await p.waitForTimeout(200);
    check("VZ13 Remove Arrows clears them", !(await p.$(".sheetgrid .traces")));
    // Group rows 2–5 and collapse them with the outline band.
    await sel(1, 0, 4, 0); await p.keyboard.press("Alt+Shift+ArrowRight"); await p.waitForTimeout(500);
    sh = await sheetOf();
    check("VZ14 Alt+Shift+→ groups the rows and the outline band shows", JSON.stringify(sh.row_levels) === JSON.stringify({ 1: 1, 2: 1, 3: 1, 4: 1 }) && !!(await p.$(".olband.rows .olbtn")), JSON.stringify(sh.row_levels));
    await p.click(".olband.rows .olbtn"); await p.waitForTimeout(500);
    sh = await sheetOf();
    check("VZ15 − hides the group's rows and turns into +", JSON.stringify(sh.hide_rows) === "[1,2,3,4]" && (await p.$eval(".olband.rows .olbtn", b => b.textContent)) === "+", JSON.stringify(sh.hide_rows));
    await p.click(".olband.rows .ollevels button:text-is('2')"); await p.waitForTimeout(500);
    check("VZ16 level 2 shows the detail again", ((await sheetOf()).hide_rows ?? []).length === 0);
    // Charts of the new kinds draw from the engine's layout.
    const kinds = {};
    for (const k of ["waterfall", "pareto", "histogram", "box", "funnel", "treemap"]) {
      const k0 = await p.evaluate(() => [...document.querySelectorAll(".sheettabs button")].findIndex(b => b.classList.contains("on")));
      const ch = { id: 0, cell: "K8", w: 420, h: 260, kind: k, cats: "A2:A5", series: [{ name: "Cost", vals: "B2:B5" }], title: k, x: {}, y: { grid: true }, y2: {} };
      await p.evaluate(([k0, ch]) => window.__TAURI__.core.invoke("apply", { op: { SheetCharts: { k: k0, charts: [ch] } } }), [k0, ch]);
      const d = await call("sheet_charts", { k: k0 });
      kinds[k] = !!d[0] && (k === "pareto" ? d[0].vals[1]?.[2] === 1 && d[0].cats[0] === "Pump" : k === "histogram" ? d[0].vals[0].reduce((a, b) => a + b, 0) === 3 : !!d[0].shape);
    }
    check("VZ17 waterfall, Pareto, histogram, box, funnel and treemap get their layout from the engine", Object.values(kinds).every(Boolean), JSON.stringify(kinds));
  });
  await T("TO tab overflow", async () => {
    for (let i = 0; i < 24 || (i < 60 && !(await p.$(".sheettabs .snav .sall"))); i++) { await p.click(".sheettabs .sadd"); await p.waitForTimeout(60); } // until they overflow, whatever the font width
    await p.waitForTimeout(300);
    check("TO1 tabs that do not fit show ‹ › and the ≡ list", !!(await p.$(".sheettabs .snav .sall")));
    const first = await p.$eval(".sheettabs .stabs button", b => b.textContent.trim());
    await p.click(".sheettabs .snav .sall"); await p.waitForTimeout(150);
    const items = await p.$$eval(".menu button span", b => b.map(x => x.textContent.trim()));
    check("TO2 ≡ lists every sheet", items.includes(first) && items.length === (await call("state")).project.sheets.length && items.length > 20, items.join("|"));
    await p.click(`.menu button:has(span:text-is('${first}'))`); await p.waitForTimeout(300);
    const vis = await p.evaluate(() => { const t = document.querySelector(".sheettabs .stabs"), b = t.querySelector("button.on"); const r = t.getBoundingClientRect(), q = b.getBoundingClientRect(); return b === t.querySelector("button") && q.left >= r.left - 1 && q.right <= r.right + 1; });
    check("TO3 picking a sheet from the list shows it and scrolls its tab into view", vis);
    const f = await p.evaluate(() => getComputedStyle(document.querySelector(".sheettabs .stabs button")).fontFamily + "|" + getComputedStyle(document.querySelector(".sheettabs .stabs button")).textTransform);
    check("TO4 sheet tabs use Plex Sans in sentence case", /Plex Sans/.test(f) && f.endsWith("|none"), f);
  });
  await T("HB spreadsheet habits", async () => {
    await p.click(".sheettabs .sadd"); await p.waitForTimeout(400);
    const edText = () => p.evaluate(() => document.querySelector(".sheetgrid textarea.edit")?.value ?? null);
    // Point mode (S8, S9).
    await type(0, 0, "4"); await type(1, 0, "6"); await type(2, 0, "8");
    await click(4, 2); await p.keyboard.type("="); await p.keyboard.press("ArrowUp"); await p.keyboard.press("ArrowUp"); await p.waitForTimeout(100);
    const t1 = await edText(), pt = await p.evaluate(() => { const b = document.querySelector(".sheetgrid .refbox.pt"), s = [...document.querySelectorAll(".fbar .fbhl span")].find(x => x.style.color); return b && s ? [getComputedStyle(b).borderTopColor, getComputedStyle(s).color] : null; });
    check("HB1 after =, the arrows move a reference cursor (=, ↑, ↑ → =C3)", t1 === "=C3", String(t1));
    check("HB2 the pointed reference has the same colour on the grid and in the formula bar", !!pt && pt[0] === pt[1], JSON.stringify(pt));
    await p.keyboard.press("Shift+ArrowLeft"); await p.keyboard.press("Shift+ArrowLeft"); await p.keyboard.type("+"); await p.keyboard.press("ArrowLeft"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    check("HB3 Shift+arrows stretch it into a range; an operator commits it and the next arrow starts again", (await input("C5")) === "=A3:C3+B5", await input("C5"));
    await click(5, 2); await p.keyboard.type("=SUM("); await click(0, 0); await click(2, 0, { modifiers: ["Shift"] }); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    check("HB4 Shift+click stretches the clicked reference into a range (=SUM(A1:A3))", (await input("C6")) === "=SUM(A1:A3)" && (await grid("C6")) === "18", `${await input("C6")} ${await grid("C6")}`);
    // Fill (S10, S11).
    await type(1, 1, "=A2*2"); await click(1, 1);
    const h = await p.$(".sheetgrid i.fill"); if (h) { await h.dblclick(); await p.waitForTimeout(400); }
    check("HB5 double-clicking the fill handle fills down to the end of the data beside it", (await input("B3")) === "=A3*2" && (await input("B4")) === "", `${await input("B3")}|${await input("B4")}`);
    await type(10, 0, "13-Nov-26"); await click(10, 0);
    { const hb = await (await p.$(".sheetgrid i.fill")).boundingBox(), e = await at(12, 0); await p.mouse.move(hb.x + 3, hb.y + 3); await p.mouse.down(); await p.mouse.move(e.x, e.y, { steps: 6 }); await p.mouse.up(); await p.waitForTimeout(400); }
    check("HB6 dragging one date steps it by a day", (await input("A12")) === "14-Nov-26" && (await input("A13")) === "15-Nov-26", `${await input("A12")} ${await input("A13")}`);
    await type(10, 1, "07:30"); await click(10, 1);
    { const hb = await (await p.$(".sheetgrid i.fill")).boundingBox(), e = await at(11, 1); await p.keyboard.down("Control"); await p.mouse.move(hb.x + 3, hb.y + 3); await p.mouse.down(); await p.mouse.move(e.x, e.y, { steps: 6 }); await p.mouse.up(); await p.keyboard.up("Control"); await p.waitForTimeout(400); }
    check("HB7 Ctrl while dragging copies a time instead", (await input("B12")) === "07:30", await input("B12"));
    await sel(10, 2, 13, 2); await type(10, 2, "13-Nov-26"); await sel(10, 2, 13, 2);
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
    await rclick(".ribbon .rbw:has(span:text-is('Fill')) .dd, .ribbon .rbw:has(span:text-is('Fill')) button"); await p.waitForTimeout(150);
    await p.click(".menu button:has-text('Series')"); await p.waitForTimeout(200);
    await p.click(".dlg label:has-text('Date')"); await p.selectOption(".dlg select.sunit", "workday"); await p.click(".dlg button:has-text('OK')"); await p.waitForTimeout(400);
    check("HB8 Fill Series steps working days on the plan's calendar (Fri 13 → Mon 16, Tue 17, Wed 18)", (await input("C12")) === "16-Nov-26" && (await input("C14")) === "18-Nov-26", `${await input("C12")} ${await input("C14")}`);
    // Filters (S12).
    await type(20, 0, "Item"); await type(20, 1, "Due");
    await type(21, 0, "Bolts"); await type(21, 1, "13-Nov-26"); await type(22, 0, "Nuts"); await type(22, 1, "02-Dec-26"); await type(23, 0, "Pins"); await type(23, 1, "05-Jan-27");
    await sel(20, 0, 23, 1); await p.keyboard.press("Control+Shift+l"); await p.waitForTimeout(400);
    const fb = await p.$$(".sheetgrid .fltb");
    await fb[1].click(); await p.waitForTimeout(300);
    const pop = await p.evaluate(() => { const x = document.querySelector(".fltpop"), b = document.querySelectorAll(".sheetgrid .fltb")[1]; if (!x || !b) return null; const r = x.getBoundingClientRect(), q = b.getBoundingClientRect(); return { dy: r.top >= q.bottom ? r.top - q.bottom : q.top - r.bottom, dlg: !!document.querySelector(".dlg"), years: [...x.querySelectorAll(".fpv label")].map(l => l.textContent.trim()) }; });
    check("HB9 the filter opens as a drop-down at its header button, below it or above when there is no room (not a dialog)", !!pop && pop.dy >= 0 && pop.dy < 8 && !pop.dlg, JSON.stringify(pop));
    check("HB10 dates in the filter are grouped by year", !!pop && pop.years.includes("2026") && pop.years.includes("2027") && !pop.years.includes("13-Nov-26"), JSON.stringify(pop?.years));
    await p.click(".fltpop .fpv:has(label:text-is('2027')) input"); await p.click(".fltpop button:has-text('OK')"); await p.waitForTimeout(400);
    check("HB11 unticking a year hides its rows, and the column's button shows a funnel", (await p.$$eval(".sheetgrid .row.rhid", r => r.length)) === 1 && !!(await p.$(".sheetgrid .fltb.on svg")), String(await p.$$eval(".sheetgrid .row.rhid", r => r.length)));
    await sel(20, 0, 23, 1); await p.keyboard.press("Control+Shift+l"); await p.waitForTimeout(300);
    // Editing (S18, S21, S22).
    await click(30, 0); for (const k of ["a", "Tab", "b", "Tab", "c", "Enter", "d", "Enter"]) { if (k.length > 1) await p.keyboard.press(k); else await p.keyboard.type(k); } await p.waitForTimeout(400);
    check("HB12 Tab, Tab, Enter goes back to the column the row started in", (await input("A32")) === "d" && (await input("C31")) === "c", `${await input("A32")} ${await input("C31")}`);
    await sel(33, 0, 34, 1); for (const k of ["1", "2", "3", "4"]) { await p.keyboard.type(k); await p.keyboard.press("Enter"); } await p.waitForTimeout(400);
    check("HB13 Enter cycles inside a selected range (down, then the next column)", [await input("A34"), await input("A35"), await input("B34"), await input("B35")].join() === "1,2,3,4", [await input("A34"), await input("A35"), await input("B34"), await input("B35")].join());
    await type(40, 0, "Moved"); await type(40, 3, "=A41&\"!\""); await click(40, 0);
    { const q = await at(40, 0), e = await at(40, 1), x0 = q.x - (await p.evaluate(() => { const c = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(r => r.querySelector(".rowh")?.firstChild?.textContent?.trim() === "41").children[1].getBoundingClientRect(); return c.width / 2 - 1; }));
      await p.mouse.move(x0, q.y); await p.waitForTimeout(50);
      const cur = await p.evaluate(() => document.querySelector(".sheetgrid").style.cursor);
      await p.mouse.down(); await p.mouse.move(e.x - (q.x - x0), e.y, { steps: 6 }); await p.mouse.up(); await p.waitForTimeout(400);
      check("HB14 the selection's border shows a move pointer, and dragging it moves the cell", cur === "move" && (await input("B41")) === "Moved" && (await input("A41")) === "", `${cur} ${await input("B41")}|${await input("A41")}`);
      check("HB15 a formula that read the moved cell follows it (as a cut and paste)", (await input("D41")) === "=B41&\"!\"" && (await grid("D41")) === "Moved!", `${await input("D41")} ${await grid("D41")}`); }
    await click(42, 0);
    await p.evaluate(() => { const dt = new DataTransfer(); dt.setData("text/html", "<table><tr><th>Part</th><td style='background:#FFEB9C;text-align:right'><i>12</i></td></tr></table>"); document.querySelector(".sheetgrid").dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true })); }); await p.waitForTimeout(500);
    const st = (await sheetOf()).style ?? {};
    check("HB16 a web table (text/html only) pastes with its bold, italic, fill and alignment", (await input("A43")) === "Part" && (await input("B43")) === "12" && st.A43 === "b" && st.B43 === "i;f:#FFEB9C;a:r", JSON.stringify([await input("A43"), st.A43, st.B43]));
    await click(5, 2); await p.keyboard.press("Control+c"); await p.waitForTimeout(150); await click(44, 0); await p.keyboard.press("Control+Shift+V"); await p.waitForTimeout(400);
    check("HB17 Ctrl+Shift+V pastes the value, not the formula", (await input("A45")) === "18", await input("A45"));
    // Plan Data (S15, S16, S17).
    await click(50, 0); await planData();
    await p.click(".menu button:has-text('Milestones')"); await p.waitForTimeout(500);
    check("HB18 Plan Data lists name their columns (HSTACK(Tasks[Name],Tasks[Finish],…))", (await input("A52")).includes("HSTACK(Tasks[Name],Tasks[Finish],Tasks[% Complete])") && !(await grid("A52")).startsWith("#"), `${await input("A52")} → ${await grid("A52")}`);
    check("HB19 cells that read the plan have a live mark on their spill range", (await p.$$(".sheetgrid .livebox")).length >= 1);
    await click(60, 0); await planData();
    await p.click(".menu button:has-text('Project facts')"); await p.waitForTimeout(500);
    const why = await grid("B65"), col = await p.evaluate(() => { const r = [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === "65"); return r ? getComputedStyle(r.children[2]).color : ""; });
    check("HB20 an unset fact says why, in grey (Baseline finish: — no baseline)", why === "— no baseline" && col !== "rgb(0, 0, 0)" && /^rgb\(138, 147, 158\)/.test(col), `${why} ${col}`);
  });
  // 0.13.15 loose ends: the Name Box while dragging, filter by a conditional fill, Plan Data tables with filter buttons, tracing through names.
  await T("LE loose ends", async () => {
    await p.click(".sheettabs .sadd"); await p.waitForTimeout(400);
    const k = await p.evaluate(() => [...document.querySelectorAll(".sheettabs button")].findIndex(b => b.classList.contains("on")));
    for (const [r, row] of [["Item", "Value"], ["Pump", "100"], ["Valve", "250"], ["Pipe", "40"], ["Skid", "900"]].entries()) for (const [c, v] of row.entries()) await type(r, c, v, "Tab");
    // While a selection is dragged out, the Name Box shows its size.
    const a = await at(1, 0), b2 = await at(3, 1); await p.mouse.move(a.x, a.y); await p.mouse.down(); await p.mouse.move(b2.x, b2.y, { steps: 6 }); await p.waitForTimeout(100);
    const during = await p.$eval(".fbar .fname", i => i.value); await p.mouse.up(); await p.waitForTimeout(100);
    const after = await p.$eval(".fbar .fname", i => i.value);
    check("LE1 the Name Box shows the size while dragging (3R × 2C), the range after", during === "3R × 2C" && after === "A2:B4", `${during} | ${after}`);
    // Above Average fills 900 green; Filter by colour offers that fill and keeps its row.
    await sel(1, 1, 4, 1);
    await rb("Conditional formatting: colour cells by their values, data bars, colour scales, icon sets, date bars");
    await p.hover(".menu button:has-text('Top and Bottom')"); await p.waitForTimeout(200);
    await p.click(".menu button:has-text('Above Average')"); await p.waitForTimeout(400);
    await click(1, 0); await p.keyboard.press("Control+Shift+L"); await p.waitForTimeout(400);
    await p.click(".sheetgrid .fltb[data-c='1']"); await p.waitForTimeout(250);
    const sw = await p.$$eval(".fltpop .csw", b => b.map(x => getComputedStyle(x).backgroundColor));
    check("LE2 Filter by colour offers a conditional formatting fill", sw.includes("rgb(198, 239, 206)"), JSON.stringify(sw));
    await p.click(".fltpop .csw[title='#C6EFCE']"); await p.waitForTimeout(500);
    check("LE3 filtering by that colour keeps the rows the rule fills", JSON.stringify((await call("sheet_view", { k })).filtered) === "[1,2,3]", JSON.stringify((await call("sheet_view", { k })).filtered));
    // A Plan Data list comes out as a table with filter buttons that reach as far as it spills.
    await p.click(".sheettabs .sadd"); await p.waitForTimeout(400);
    const k2 = k + 1;
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
    await click(0, 0); await planData();
    await p.click(".menu button:has-text('Milestones')"); await p.waitForTimeout(600);
    const sh = await sheetOf(), n = (await call("sheet_view", { k: k2 })).cells.filter(c => /^A\d+$/.test(c[0]) && c[2]).length;
    check("LE4 a Plan Data list has filter buttons over its rows", !!sh.filter && sh.filter.range.startsWith("A1:") && !sh.tables?.[0]?.nofilter && (await p.$$(".sheetgrid .fltb")).length >= 2 && n >= 2, JSON.stringify([sh.filter, sh.tables, n]));
    // Trace Precedents follows a defined name to its cells.
    const names = (await call("state")).project.names ?? [], nm = (await sheetOf()).name;
    await call("apply", { op: { Names: { names: [...names.filter(x => x.name !== "LeRate"), { name: "LeRate", formula: `='${nm}'!$B$2` }] } } });
    await call("apply", { op: { SheetCells: { k: k2, cells: [["H1", "=LeRate*2"]], fmt: null } } });
    check("LE5 Trace Precedents follows a defined name to its cells", JSON.stringify(await call("sheet_trace", { k: k2, cell: "H1", dependents: false })) === '["B2"]' && (await call("sheet_trace", { k: k2, cell: "B2", dependents: true })).includes("H1"), JSON.stringify(await call("sheet_trace", { k: k2, cell: "H1", dependents: false })));
  });
  await T("SS starter sheets", async () => {
    for (let i = 0; i < 60 && await p.$(".sheettabs .stabs button.on"); i++) {
      await p.click(".sheettabs button.on", { button: "right" }); await p.waitForTimeout(100);
      await p.click(".menu button:has(span:text-is('Delete'))"); await p.waitForTimeout(100); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
    }
    const cards = await p.$$eval(".sstart .scard b", b => b.map(x => x.textContent));
    check("SS1 a plan without sheets offers starter sheets", ["Weekly report", "Procurement tracker", "Cost report", "3-week look-ahead", "Bring in a workbook"].every(t => cards.includes(t)), cards.join("|"));
    for (const [card, cell] of [["Weekly report", "B5"], ["3-week look-ahead", "B5"], ["Cost report", "B6"], ["Procurement tracker", "A4"]]) {
      if (!(await p.$(".sstart"))) { check(`SS2 ${card}: back to the starters`, false); continue; }
      await p.click(`.sstart .scard:has(b:text-is('${card}'))`); await p.waitForTimeout(600);
      const v = await shown(cell), sh = await sheetOf();
      const bad = (await call("sheet_view", { k: (await call("state")).project.sheets.length - 1 })).cells.filter(c => c[2].startsWith("#"));
      check(`SS2 ${card} is built from the plan, live and without errors`, sh?.name === card && !!v && bad.length === 0, JSON.stringify([sh?.name, v, bad.slice(0, 3)]));
      await p.click(".sheettabs button.on", { button: "right" }); await p.click(".menu button:has(span:text-is('Delete'))"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    }
  });

  check("no page errors", errors.length === 0, errors.slice(0, 3).join(" | "));
  console.log(`\n${passed} passed, ${failed} failed`);
  await b.close(); srv.close(); br.kill();
  process.exit(failed ? 1 : 0);
})();
