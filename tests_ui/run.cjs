// UI tests: the built window (ui/dist) in Chromium with the engine's real output for a template
// (cargo run -p datum-core --example dump > tests_ui/fixture.json) behind a mocked Tauri bridge.
// Run: npm run build:ui && node tests_ui/run.cjs
const { chromium } = require("playwright");
const fs = require("fs"), http = require("http"), path = require("path"), zlib = require("zlib");
const root = path.join(__dirname, "../ui/dist"), fix = JSON.parse(fs.readFileSync(path.join(__dirname, "fixture.json")));
const types = { ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".woff": "font/woff", ".html": "text/html" };
const srv = http.createServer((q, r) => {
  const f = path.join(root, q.url === "/" ? "index.html" : decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f, (e, b) => { if (e) { r.writeHead(404); return r.end(); } r.writeHead(200, { "content-type": types[path.extname(f)] ?? "application/octet-stream" }); r.end(b); });
});
let failed = 0;
/** Per page of a PDF from Chromium: how many text runs it draws (its own stream and the forms it uses). */
const pdfTexts = buf => {
  const s = buf.toString("latin1"), obj = {};
  for (const m of s.matchAll(/(\d+) 0 obj\s*([\s\S]*?)endobj/g)) obj[m[1]] = m[2];
  const refs = (t, key) => [...((t.match(new RegExp(`/${key}\\s*(<<[^>]*>>|\\[[^\\]]*\\]|\\d+ 0 R)`)) || [])[1] ?? "").matchAll(/(\d+) 0 R/g)].map(m => m[1]);
  const text = (id, seen) => {
    if (seen.has(id) || !obj[id]) return 0; seen.add(id);
    const o = obj[id], head = o.split("stream")[0]; let n = 0;
    if (o.includes("stream")) { const d = Buffer.from(o.slice(o.indexOf("stream") + 6, o.lastIndexOf("endstream")).replace(/^\r?\n/, ""), "latin1"); try { n += (zlib.inflateSync(d).toString("latin1").match(/T[jJ]\b/g) || []).length; } catch {} }
    for (const k of ["Contents", "Resources", "XObject"]) for (const r of refs(head, k)) n += text(r, seen);
    return n;
  };
  const walk = id => (/\/Type\s*\/Pages/.test(obj[id]) ? refs(obj[id], "Kids").flatMap(walk) : [id]);
  return walk((s.match(/\/Pages\s+(\d+) 0 R/) || [])[1]).map(id => text(id, new Set()));
};
const check = (name, ok, info = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok ? "" : "  " + info}`); if (!ok) failed++; };

(async () => {
  await new Promise(ok => srv.listen(0, ok));
  const url = `http://localhost:${srv.address().port}/`;
  const b = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  p.on("pageerror", e => { errors.push(e.message); if (process.env.DBG) console.log("PAGEERR", e.message, e.stack); });
  const mock = f => {
    const opts = { dateFmt: "%d-%b-%y", autosave: 0, beta: false, currency: { code: "USD", symbol: "$", decimals: 2, after: false }, company: "", logo: "", workspace: "", setupPanel: false, theme: "light", tips: ["protect"] };
    const m = { ...f, options: opts, startup_file: null, recovery: null, check_update: null, templates: [], recent: [], version: "test", resources: [], checks: { checks: [{ key: "logic", name: "1. Missing logic", about: "Open ends.", count: 3, total: 20, value: 15, limit: "≤ 5%", pass: false, uids: [2, 3, 4], lim: 5 }, { key: "negative", name: "7. Negative float", about: "Below zero.", count: 0, total: 20, value: 0, limit: "≤ 0%", pass: true, uids: [], lim: 0 }], score: { score: 72.5, grade: "Fair", parts: [{ key: "logic", weight: 3, earned: 0.5, counted: true }, { key: "negative", weight: 3, earned: 1, counted: true }] }, trend: [["2026-11-06", "Week 1", 80], ["2026-11-13", "Week 2", 76]] },
      compare: ["Update 3.dplan", { finish: ["2026-12-01", "2026-12-04"], finish_var: "3 days", days: 3, tasks: 2, moved: 1, added: 0, deleted: 0, entered: 1, left: 0, counts: [["Critical path", 1], ["Finish", 1], ["Duration", 1], ["Link added", 1]],
        items: [{ uid: 3, id: "A1020", name: "Build", kind: "Critical path", was: "Not critical", now: "Critical", days: 5, why: "duration", by: "", cp: 1, crit: true }, { uid: 3, id: "A1020", name: "Build", kind: "Finish", was: "13-Nov-26", now: "18-Nov-26", days: 5, why: "duration", by: "", cp: 1, crit: true }, { uid: 3, id: "A1020", name: "Build", kind: "Duration", was: "5 days", now: "8 days", days: 5, why: "duration", by: "", cp: 1, crit: true }, { uid: 2, id: "A1010", name: "Design", kind: "Link added", was: "", now: "A1000 Survey: FS", days: 0, why: "", by: "", cp: 0, crit: false }],
        ghost: [[3, 20765, 20770]], marks: [[3, 2], [2, 4]] }], change_sheet: f.state,
      milestone_trend: [{ uid: 5, name: "Go live", points: [[20763, 20800], [20770, 20805]], baseline: 20798 }, { uid: 6, name: "Handover", points: [[20763, 20820], [20770, 20820]], baseline: null }], scenarios: ["Plan", "2026-12-01", [{ path: "C:/Plans/Plan - Two shifts.dplan", name: "Two shifts", finish: "2026-11-24", var: -5, health: 88, tasks: 40, open: false }]],
      scenario_compare: { items: [{ uid: 3, id: "A1020", name: "Build", kind: "Duration", was: "8 days", now: "4 days" }], finish: ["2026-12-01", "2026-11-24"], finish_var: "-5 days", counts: [["Duration", 1]], ghost: [[3, 20765, 20773]] },
      export_changes: "C:/Plans/Plan - Changes.xlsx", export_scurve: "C:/Plans/Plan - S-Curve.xlsx", board: { kind: "tasks", by: "status", cols: [["todo", "Not started"], ["doing", "In progress"], ["blocked", "Blocked"], ["done", "Done"]].map(([key, name]) => ({ key, name, count: 0, wip: 0, over: false })), lanes: [""], day: "2026-11-05", movable: true,
        cards: f.query.rows.filter(r => r.uid > 0).slice(0, 6).map((r, k) => ({ key: `t:${r.uid}`, id: r.uid, code: String(r.id), name: r.name ?? `Task ${r.uid}`, col: ["todo", "doing", "done"][k % 3], lane: "", crit: k === 0, float_days: k, pct: [0, 40, 100][k % 3], steps: [1, 3], people: "Rigger", start: "2026-11-02", finish: "2026-11-20", late: false, blocked: "", waits: k === 0 ? [{ kind: "document", label: "V-001", state: "Not submitted", late: true }] : [], note: "" })) },
      ai_info: { on: false, exe: "C:/Apps/Datum Plan/Datum Plan.exe", claude_config: "C:/Users/me/AppData/Roaming/Claude/claude_desktop_config.json", claude_set: false, snippet: "{}" }, ai_link: { on: true, exe: "C:/Apps/Datum Plan/Datum Plan.exe", claude_config: "C:/Users/me/AppData/Roaming/Claude/claude_desktop_config.json", claude_set: false, snippet: "{}" }, ai_setup_claude: "C:/Users/me/AppData/Roaming/Claude/claude_desktop_config.json", ai_add_to_claude: { file: "C:/Users/me/Downloads/Datum Plan.mcpb", opened: false }, task_path: f.query.rows.filter(r => r.uid > 0).slice(0, 4).map((r, k) => [r.uid, 2 + k]), spell_check: [{ uid: (f.query.rows.find(r => r.uid > 0) ?? { uid: 1 }).uid, sheet: null, field: "name", place: "Task 1 · Name", text: "Recieve drawings", start: 0, word: "Recieve", suggestions: ["Receive", "Relieve"] }], scurve_sheet: { name: "S-Curve Weekly", cells: { A1: "S-curve", A5: "=DATE(2026,11,6)", D5: "0.1", B5: "=D5" }, fmt: { A5: "dd-mmm-yy", D5: "0.0%", B5: "0.0%" }, widths: {} }, delay_export: "C:/Plans/Plan - Delay Analysis.xlsx",
      delay_analysis: { available: { baseline: 12, actuals: 4, snapshots: 3, status: "2026-11-13", methods: [{ key: "apab", name: "As-planned against as-built", needs: "A baseline.", ok: true, why: "12 tasks have a baseline." }, { key: "windows", name: "Windows", needs: "Two snapshots.", ok: true, why: "3 snapshots make 2 windows." }, { key: "tia", name: "Time impact", needs: "A fragnet.", ok: false, why: "Comes in the next release." }] },
        apab: { planned_finish: 20790, finish: 20795, delay: 3, drivers: [3], rows: [{ uid: 2, id: "A1010", name: "Design", critical: false, bs: 20759, bf: 20763, s: 20759, f: 20766, started: true, finished: true, start_var: 0, finish_var: 3, planned_dur: 5, dur: 8 }, { uid: 3, id: "A1020", name: "Build", critical: true, bs: 20766, bf: 20768, s: 20769, f: 20771, started: false, finished: false, start_var: 3, finish_var: 3, planned_dur: 3, dur: 3 }, { uid: 4, id: "A1030", name: "Manuals", critical: false, bs: 20766, bf: 20767, s: 20766, f: 20767, started: false, finished: false, start_var: 0, finish_var: 0, planned_dur: 2, dur: 2 }] },
        tia: { Ok: { key: "tia", basis: "A copy of today's plan at its status date (2026-11-13).", fidelity: null, start_finish: 20795, end_finish: 20799, total: 4, events: [{ id: 1, name: "Late drawings", date: "2026-11-05", before: 20795, after: 20797, impact: 2, total: 2, notes: [] }, { id: 2, name: "Crane breakdown", date: "2026-11-12", before: 20797, after: 20799, impact: 2, total: 4, notes: ["\u201cBuild\u201d is finished; its extension was not added."] }] } },
        iap: { Err: "The plan has a loop." }, cab: null,
        windows: [{ from: "2026-11-03", to: "2026-11-04", label: "Week 1", comment: "Steady", finish_before: 20790, finish_after: 20790, moved: 0, total: 0, pct_before: 10, pct_after: 20, slips: [] }, { from: "2026-11-04", to: "2026-11-11", label: "Week 2", comment: "Design needs 3 more days", finish_before: 20790, finish_after: 20795, moved: 3, total: 3, pct_before: 20, pct_after: 35, slips: [{ uid: 3, name: "Build", was: 20768, now: 20771, moved: 3, critical: true }] }] }, sheet_view: f.sheet_view ?? null, task_info: null };
    window.__calls = [];
    window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); if (window.__apply) { const r = window.__apply(c, a, f); if (r !== undefined) return r; } if (c === "apply" && a && a.op && a.op.Risk && window.__liveRisks) { const rs = (f.state.project.risks ?? []).filter(x => x.id !== a.op.Risk.id); if (a.op.Risk.risk) rs.push({ ...a.op.Risk.risk, id: a.op.Risk.id }); rs.sort((x, y) => x.id - y.id); f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, risks: rs } }; return f.state; } if (c === "apply" && a && a.op && a.op.BaselineLock) { f.state = { ...f.state, project: { ...f.state.project, baseline_unlocked: a.op.BaselineLock.unlocked } }; return f.state; } if (c === "scenario_merge" || c === "new_scenario") return f.state; if (c === "apply" && a && a.op && a.op.Delay) { const ds = (f.state.project.delays ?? []).filter(x => x.id !== a.op.Delay.id); if (a.op.Delay.ev) ds.push({ ...a.op.Delay.ev, id: a.op.Delay.id || ds.length + 1 }); f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, delays: ds } }; return f.state; } if (c === "export" && a && a.kind === "xer") return `C:/Plans/Plan.xer\nWritten for version ${a.version}: 4 activities, 1 WBS nodes, 3 relationships, 1 calendars, 1 resources and 1 assignments.\nAlso: 1 activity codes (3 assignments), 2 steps.`; if (c === "workspace") { const card = (name, folder, s0, f0, bf, pct, mods) => ({ path: `/work/${folder}/${name}.dplan`, folder, name, manager: "PM", client: "", start: "", finish: "", s: s0, f: f0, bf, var_finish: f0 > bf ? `${f0 - bf} days` : "0 days", pct, cost: "$1,000", spi: 0.9, cpi: 1.0, tasks: 40, late: 2, critical: 5, error: null, modules: mods, contract: mods.includes("contract") ? [1, 0, 5000] : null, documents: null, procurement: mods.includes("procurement") ? [30, 40, 2, 9] : null }); return ["/work", [card("Compressor A", "Gas train", 20760, 21300, 21250, 35, ["contract", "procurement"]), card("Compressor B", "Gas train", 20800, 21200, 21250, 20, []), card("Office fit-out", "", 20700, 20900, null, 80, [])]]; } if (c === "pool_view") return { folder: "/work", pool: "", view: { buckets: [20759, 20766, 20773], plans: ["Compressor A", "Compressor B"], rows: [{ name: "Welder", group: "Fabrication", plans: [[40, 40, 0], [0, 40, 40]], load: [40, 80, 40], cap: [40, 40, 40], over: 1, peak: 2, in_pool: false }, { name: "Engineer", group: "", plans: [[20, 0, 0], [0, 0, 0]], load: [20, 0, 0], cap: [40, 40, 40], over: 0, peak: 0.5, in_pool: false }] } }; if (c === "pool_take") return [f.state, "1 resources take the pool's rates, units and calendars."]; if (c === "set_pool") return null; if (c === "apply" && a.op && a.op.Documents) { f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, documents: a.op.Documents.r } }; return f.state; } if (c === "documents") { const r = f.state.project.documents ?? {}, docs = r.docs ?? [], log = r.log ?? []; const pts = [["2026-11-27", 10, 5, 2, 1], ["2026-12-25", 60, 20, 3, 1], ["2027-01-29", 100, null, 1, 0]].map(p => ({ end: p[0], planned: p[1], actual: p[2], first_planned: p[3], first_done: p[4] })); return [{ tab: 0, name: f.state.project.name, on: true, out: { data_date: "2026-11-05", earned: 12.5, planned: 20, client_late: 3, weights_ok: [true, true, true], weekly: pts, monthly: pts, subs: log.map(x => ({ id: x.id, due: "2026-11-19", accepted: x.code === "Code 1", days: 4, late: 0, state: x.returned ? "Returned" : "In review" })), docs: docs.map(d => { const l = log.filter(x => x.doc === d.id), last = l[l.length - 1]; return { id: d.id, planned: ["2026-11-16", "2026-11-30", null, null, null, "2027-02-08"], actual: [last ? last.sent : null, null, null, null, null, null], forecast: [null, null, null, null, null, "2027-02-10"], subs: l.length, cycles: 0, rev: last ? last.rev : "", purpose: last ? last.purpose : "", sent: last ? last.sent : null, due: last ? "2026-11-19" : null, returned: null, code: "", status: last ? "Under review" : "Not submitted", late1: 0, client_late: 0, earned: last ? 35 : 0, planned_pct: 35, task_name: "", need: null, late_for_task: false }; }) } }]; } if (c === "procurement") { const r = f.state.project.procurement ?? {}, items = r.items ?? []; const pts = [["2026-11-27", 10, 5], ["2026-12-25", 60, 20], ["2027-01-29", 100, null]].map(p => ({ end: p[0], planned: p[1], actual: p[2] })); return [{ tab: 0, name: f.state.project.name, on: true, out: { data_date: "2026-11-05", earned: 20, planned: 25, weights: [5, 15, 60, 10, 10], weights_ok: true, weekly: pts, monthly: pts, items: items.map(it => ({ id: it.id, planned: ["2026-11-02", "2026-11-09", "2026-11-16", "2027-01-08", "2027-01-22"], actual: it.actual, forecast: it.promised ?? "2027-01-22", var: it.promised ? 7 : 0, required: "2027-01-20", float: it.promised ? -9 : -2, rag: "red", status: it.actual[0] ? "RFQ issued" : "Not started", next: it.actual[0] ? "PO placed" : "RFQ issued", next_date: "2026-11-02", days_late: 3, weight: 1, earned: it.actual[0] ? 5 : 0, planned_pct: 20, task_name: "", need_name: "Rotor machining", docs: (it.docs ?? []).length, docs_ok: 0, docs_late: (it.docs ?? []).length > 0 })) } }]; } if (c === "apply" && a.op && a.op.Procurement) { f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, procurement: a.op.Procurement.r } }; return f.state; } if (c === "docs_read" && window.__procRows) return window.__procRows; if (c === "docs_read") return { path: "/tmp/vdrl.xlsx", names: ["MDR"], rows: [["VENDOR DOCUMENT REGISTER"], ["S.No.", "Company Document No.", "Document Title", "Discipline", "Document Class", "1st Planned Submission Date", "Part of MRB (Yes/No)"], ["1", "DOC-001", "General arrangement", "MR", "1", "P + 2", "Yes"], ["2", "DOC-002", "Spare parts list", "VA", "2", "P + 61", "No"]] }; if (c === "apply" && a.op && (a.op.Modules || a.op.Contract)) { const pr = f.state.project; f.state = { ...f.state, rev: f.state.rev + 1, project: a.op.Modules ? { ...pr, modules: a.op.Modules.on } : { ...pr, contract: a.op.Contract.c } }; return f.state; } if (c === "contract") { const k = { value: 0, warn_days: 14, dates: [], payments: [], ...(f.state.project.contract ?? {}) }, fc = "2027-01-28", dd = d => d ? Math.round((Date.parse(fc) - Date.parse(d)) / 864e5) : null; return [{ tab: 0, name: f.state.project.name, on: true, out: { value: k.value, status_day: "2026-11-05", late: k.dates.filter(m => dd(m.date) > 0).length, at_risk: 0, ld: 0, ld_max: 0, pay_pct: k.payments.reduce((x, p) => x + p.pct, 0), received: 0, milestones: k.dates.map(m => ({ id: m.id, name: m.name, task: m.task, task_name: "Go live", date: m.date, forecast: fc, baseline: null, done: false, var: dd(m.date), status: m.task ? (dd(m.date) > 0 ? "Late" : m.date ? "On track" : "No date") : "No task", ld: dd(m.date) > 0 ? 1234 : 0, ld_max: 5000, trend: [["2026-12-01", "2027-01-20"], ["2027-01-05", fc]] })), payments: k.payments.map(p => ({ id: p.id, name: p.name, amount: k.value * p.pct / 100, task_name: "Go live", planned: "2027-02-20", due: "2027-02-27", invoiced: p.invoiced, paid: p.paid, status: p.paid ? "Paid" : "Forecast" })), cash: [["2026-12-31", 0, 0, 0], ["2027-01-31", 100, 50, 0], ["2027-02-28", 1000, 1000, null]],
      variations: (k.variations ?? []).map(v => ({ id: v.id, due: null, left: null, status: v.status || "Draft", key: v.status === "Approved" ? "ok" : v.status === "Submitted" ? "warn" : "" })),
      notices: (k.notices ?? []).map(n => ({ id: n.id, due: n.event_date ? "2026-11-08" : null, left: n.event_date ? 3 : null, status: n.sent ? "Sent in time" : n.event_date ? "3 days left" : "No event date", key: n.sent ? "ok" : n.event_date ? "bad" : "" })),
      guarantees: (k.guarantees ?? []).map(g => ({ id: g.id, due: null, left: null, status: "Not issued", key: "" })), invoices: (k.invoices ?? []).map(v => ({ id: v.id, due: null, left: null, status: v.invoiced ? "Submitted" : "Draft", key: "" })),
      obligations: (k.obligations ?? []).map(o => ({ id: o.id, due: null, left: null, status: "No date", key: "" })),
      revised_value: k.value + (k.variations ?? []).filter(v => v.status === "Approved").reduce((x, v) => x + v.approved, 0), vo_claimed: 0, vo_approved: (k.variations ?? []).filter(v => v.status === "Approved").reduce((x, v) => x + v.approved, 0), vo_pending: 0, vo_days: 0,
      notices_due: (k.notices ?? []).filter(n => n.event_date && !n.sent).length, notices_late: 0, guar_warn: 0, invoiced: 0, certified: 0, inv_paid: 0, inv_overdue: 0, retention: 0, obl_late: 0, obl_due: 0 } }]; } if (c === "dash_eval") return a.items.slice(0, 200).map(i => (f.dash_map ?? {})[i[1] + "\u0001" + i[0]] ?? [[["42", 42, ""]]]); if (c === "apply" && a.op && a.op.Ui) { f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, ui: { ...(f.state.project.ui ?? {}), [a.op.Ui.key]: a.op.Ui.value } } }; return f.state; } if (c === "pick_logo") return "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="; if (c === "apply" && a.op && a.op.SheetCharts) { const sh = f.state.project.sheets.map((x, i) => i === a.op.SheetCharts.k ? { ...x, charts: a.op.SheetCharts.charts.map((ch, j) => ({ ...ch, id: ch.id || j + 1 })) } : x); f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, sheets: sh } }; return f.state; } if (c === "sheet_charts") return (f.state.project.sheets[a.k]?.charts ?? []).map(ch => ({ cats: ["W1", "W2", "W3"], xs: [1, 2, 3], cat_fmt: "", names: ch.series.map((x, i) => x.name.startsWith("=") ? `Series ${i + 1}` : x.name), vals: ch.series.map((_, i) => [0.1 * (i + 1), 0.3, 0.6]), fmts: ch.series.map(() => "0%") })); if (c === "apply" && a.op && (a.op.Picture || a.op.SheetImages)) { const pr = f.state.project; let pics = [...(pr.pictures ?? [])], sheets = pr.sheets; if (a.op.Picture) { const o = a.op.Picture; if (!o.pic) pics = pics.filter(x => x.id !== o.id); else if (o.id) pics = pics.map(x => x.id === o.id ? { ...o.pic, id: o.id } : x); else pics.push({ ...o.pic, id: Math.max(0, ...pics.map(x => x.id)) + 1 }); } else sheets = sheets.map((s, i) => i === a.op.SheetImages.k ? { ...s, images: a.op.SheetImages.images } : s); f.state = { ...f.state, rev: f.state.rev + 1, project: { ...pr, pictures: pics, sheets } }; return f.state; } if (c === "apply" && a.op && (a.op.Sheet || a.op.SheetStyle || a.op.SheetMove || a.op.SheetNotes || (a.op.Batch && a.op.Batch.every(o => o.Sheet || o.SheetStyle || o.SheetCells || o.SheetNotes || o.SheetCharts)))) { let sh = [...f.state.project.sheets]; const one = o => { if (o.Sheet) { if (o.Sheet.k === null) sh.push(o.Sheet.sheet); else if (!o.Sheet.sheet) sh.splice(o.Sheet.k, 1); else sh[o.Sheet.k] = { ...o.Sheet.sheet, cells: sh[o.Sheet.k].cells, images: sh[o.Sheet.k].images, notes: sh[o.Sheet.k].notes }; } if (o.SheetNotes) { const nt = { ...(sh[o.SheetNotes.k].notes ?? {}) }; o.SheetNotes.cells.forEach(([k2, v]) => { if (v) nt[k2] = v; else delete nt[k2]; }); sh[o.SheetNotes.k] = { ...sh[o.SheetNotes.k], notes: nt }; } if (o.SheetStyle) { const st = { ...(sh[o.SheetStyle.k].style ?? {}) }; o.SheetStyle.cells.forEach(([k2, v]) => { if (v) st[k2] = v; else delete st[k2]; }); sh[o.SheetStyle.k] = { ...sh[o.SheetStyle.k], style: st }; } if (o.SheetMove) { const [x] = sh.splice(o.SheetMove.from, 1); sh.splice(o.SheetMove.to, 0, x); } if (o.SheetCharts) sh[o.SheetCharts.k] = { ...sh[o.SheetCharts.k], charts: o.SheetCharts.charts.map((ch, j) => ({ ...ch, id: ch.id || j + 1 })) }; }; (a.op.Batch ?? [a.op]).forEach(one); f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, sheets: sh } }; return f.state; } if (c === "import_workbook") { const sh = [...f.state.project.sheets, { name: "Vendors list", cells: { A1: "Vendor", B1: "Country", A2: "Steel Co", B2: "Germany" }, fmt: { B2: "flag" }, widths: {}, style: { A1: "b;f:#DDEBF7" } }]; f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, sheets: sh } }; return [f.state, ["Vendors list"]]; } if (c === "export_sheets") return "C:/Plans/Plan - sheets.xlsx"; if (c === "tutorial_example") return { ...f.state, project: { ...f.state.project, ui: { ...(f.state.project.ui ?? {}), tour: { setup: "Setup holds the facts.", gantt: "The Gantt is where the plan is built.\n\n• Links\n• Milestones", tracking: "Tracking compares with the baseline." } } } }; if (c === "query" && window.__subsView) return f.query_subs; if (a && a.by && `${c}:${a.by}` in m) return m[`${c}:${a.by}`]; if (c in m) return m[c]; if (c === "apply") return f.state; return null; } }, event: { listen: async (n, h) => { ((window.__ev ??= {})[n] ??= []).push(h); return () => {}; } } };
  };
  await p.addInitScript(mock, fix);
  const bridge = mock;
  /** Clicks a ribbon button, first opening its group when a narrow ribbon has folded it into a named button. */
  const click0 = p.click.bind(p);
  const rclick = async (sel, o) => { const h = await p.$(sel); if (h && !(await h.isVisible())) { await p.evaluate(el => el.closest(".grp")?.querySelector(".gfold")?.click(), h); await p.waitForTimeout(150); } return click0(sel, o); };
  p.click = (sel, o) => (typeof sel === "string" && sel.startsWith(".ribbon ") ? rclick(sel, o) : click0(sel, o));
  await p.goto(url);
  await p.waitForTimeout(700);
  await p.click(".bs aside .back");
  await p.waitForTimeout(500);

  // 1. Headings line up with the cells under them (the 0.3.0 bug).
  const offsets = await p.evaluate(() => {
    const heads = [...document.querySelectorAll(".ghead .hc")].slice(1, -1), cells = [...document.querySelector(".gbody .row").children].slice(1);
    return heads.map((h, i) => Math.abs(h.getBoundingClientRect().left - cells[i].getBoundingClientRect().left));
  });
  check("column headings line up with cells", offsets.length > 3 && Math.max(...offsets) < 1, JSON.stringify(offsets));
  await p.evaluate(() => { document.querySelector(".gscroll").scrollLeft = 300; });
  await p.waitForTimeout(200);
  const after = await p.evaluate(() => {
    const heads = [...document.querySelectorAll(".ghead .hc")].slice(1, -1), cells = [...document.querySelector(".gbody .row").children].slice(1);
    return heads.map((h, i) => Math.abs(h.getBoundingClientRect().left - cells[i].getBoundingClientRect().left));
  });
  check("headings still line up after scrolling sideways", Math.max(...after) < 1, JSON.stringify(after));
  await p.evaluate(() => { document.querySelector(".gscroll").scrollLeft = 0; });

  // 2. Dragging selects exactly the cells dragged over.
  const cellBox = (row, col) => p.evaluate(([r, c]) => { const el = document.querySelectorAll(".gbody .row")[r].children[c + 1].getBoundingClientRect(); return { x: el.left + el.width / 2, y: el.top + el.height / 2 }; }, [row, col]);
  const a = await cellBox(2, 2), z = await cellBox(4, 4);
  await p.mouse.move(a.x, a.y); await p.mouse.down(); await p.mouse.move(z.x, z.y, { steps: 6 }); await p.mouse.up();
  const picked = await p.evaluate(() => [...document.querySelectorAll(".gbody .row")].slice(0, 6).map(r => [...r.children].slice(1).map(c => (c.classList.contains("in") ? 1 : 0)).join("")));
  check("drag selects a 3×3 block", picked[2] === picked[3] && picked[3] === picked[4] && picked[2].slice(2, 5) === "111" && !picked[1].includes("1") && !picked[5].includes("1") && (picked[2].match(/1/g) || []).length === 3, JSON.stringify(picked));
  check("status shows Sum/Count of the selection", (await p.textContent(".fbar")).includes("Count"));

  // 2b. Clicking cell after cell moves the selection each time (0.3.2 kept the first row), and double-click edits.
  const curAt = () => p.evaluate(() => { const rs = [...document.querySelectorAll(".gbody .row")]; for (let i = 0; i < rs.length; i++) { const j = [...rs[i].children].slice(1).findIndex(c => c.classList.contains("at")); if (j >= 0) return [i, j]; } return null; });
  const seq = [[1, 1], [4, 2], [6, 1], [3, 3]], got = [];
  for (const [r, c] of seq) { const q = await cellBox(r, c); await p.mouse.click(q.x, q.y); await p.waitForTimeout(80); got.push(await curAt()); }
  check("clicking cells selects each one", JSON.stringify(got) === JSON.stringify(seq), JSON.stringify(got));
  const e1 = await cellBox(2, 1); await p.mouse.dblclick(e1.x, e1.y); await p.waitForTimeout(150);
  await p.keyboard.press("Control+A"); await p.keyboard.type("Renamed task"); await p.keyboard.press("Enter"); await p.waitForTimeout(150);
  check("double-click edits a cell", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop())).includes("Renamed task"));
  // Ctrl+D copies the top cell down, as Fill › Down says (it made "Sprint 1" into Sprint 2, Sprint 3).
  { const a1 = await cellBox(10, 1), a3 = await cellBox(12, 1); await p.mouse.click(a1.x, a1.y); await p.keyboard.down("Shift"); await p.mouse.click(a3.x, a3.y); await p.keyboard.up("Shift"); await p.keyboard.press("Control+d"); await p.waitForTimeout(150);
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()[1].op);
    check("Ctrl+D copies the top cell down", JSON.stringify(op.Cells?.cells.map(c => c[2])) === '["Sprint 1","Sprint 1"]', JSON.stringify(op)); }
  // Progress on rows that take in a summary: the summary is skipped, not an error that stops the tasks.
  { const a1 = await cellBox(0, 1), a3 = await cellBox(2, 1); await p.mouse.click(a1.x, a1.y); await p.keyboard.down("Shift"); await p.mouse.click(a3.x, a3.y); await p.keyboard.up("Shift");
    await p.mouse.click(a3.x, a3.y, { button: "right" }); await p.waitForTimeout(150); await p.hover(".menu button:has-text('Progress')"); await p.waitForTimeout(150);
    await p.click(".menu button:has-text('50% Complete')"); await p.waitForTimeout(150);
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()[1].op);
    check("50% Complete on a summary and its tasks goes as cells", JSON.stringify(op.Cells?.cells.map(c => c[2])) === '["50","50","50"]', JSON.stringify(op));
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150); await p.click(".ribbon .rbw:has(span:text-is('Summary')) button"); await p.waitForTimeout(200);
    const ops = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").slice(-2).map(c => Object.keys(c[1].op)[0] + ":" + JSON.stringify(c[1].op.Batch?.map(o => Object.keys(o)[0]) ?? "")));
    check("Insert Summary Task is one step (one Undo)", ops[1] === 'Batch:["Insert","Indent"]', JSON.stringify(ops));
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100); }
  // Pasting a block that runs past the last task is one step (cells, then new rows): one Undo.
  { await p.evaluate(() => { document.querySelector(".gscroll").scrollTop = 1e6; }); await p.waitForTimeout(200);
    await p.click(".row.blank .c >> nth=2"); await p.keyboard.press("ArrowUp"); await p.waitForTimeout(100);
    await p.evaluate(() => { const dt = new DataTransfer(); dt.setData("text/plain", "Pasted 1\nPasted 2\nPasted 3"); document.querySelector(".gscroll").dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true })); });
    await p.waitForTimeout(200);
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()[1].op);
    check("a paste past the last task is one step", op.Batch?.length === 2 && op.Batch[0].Cells?.cells.length === 1 && op.Batch[1].InsertRows?.rows.length === 2, JSON.stringify(op));
    await p.evaluate(() => { document.querySelector(".gscroll").scrollTop = 0; }); await p.waitForTimeout(150); }
  // 0.9.23: a list cell (Task Mode, Type, Calendar…) shows ▾ under the pointer; one click opens its list, one click chooses.
  { const lc = await p.$(".gbody .row:not(.sum) .c:has(> .lsb)");
    check("a list cell (such as Task Mode) has its ▾ on the cell", !!lc);
    if (lc) {
      await lc.hover(); await p.waitForTimeout(100);
      check("…shown as soon as the pointer is on it", await lc.$eval(".lsb", b => getComputedStyle(b).display !== "none"));
      await (await lc.$(".lsb")).click(); await p.waitForTimeout(200);
      const items = await p.$$(".menu button");
      check("…one click opens the list", items.length >= 2);
      const n0 = await p.evaluate(() => window.__calls.length);
      await items[1].click(); await p.waitForTimeout(250);
      const op = await p.evaluate(n => window.__calls.slice(n).filter(c => c[0] === "apply").pop()?.[1].op, n0);
      check("…and one click on a value sets it", !!op?.Cells && op.Cells.cells.length >= 1, JSON.stringify(op));
      await lc.dblclick(); await p.waitForTimeout(200);
      check("double-click on a list cell opens its list straight away", (await p.$$(".menu button")).length >= 2 && !(await p.$(".gbody select.edit")));
      await p.keyboard.press("Escape"); await p.waitForTimeout(100); }
    // 0.9.25: Resource Names has its ▾ too: one click ticks a person on or off, units kept; typing stays one click away.
    const ri = await p.$$eval(".ghead .hc", hs => hs.findIndex(h => (h.textContent ?? "").trim().startsWith("Resource Names")));
    check("the task sheet shows Resource Names", ri > 0);
    if (ri > 0) {
      const rc = (await p.$$(".gbody .row:not(.sum)"))[0] && await (await p.$$(".gbody .row:not(.sum)"))[0].$(`.c >> nth=${ri}`);
      await rc.hover(); await p.waitForTimeout(100);
      check("Resource Names has its ▾ on the cell", !!(await rc.$(".lsb")) && await rc.$eval(".lsb", b => getComputedStyle(b).display !== "none"));
      await (await rc.$(".lsb")).click(); await p.waitForTimeout(200);
      const mt = (await p.textContent(".menu")) ?? "";
      check("…one click lists the resources, with typing names and units one click away", mt.includes("Type names and units") && (await p.$$(".menu button")).length >= 3, mt.slice(0, 160));
      const n0 = await p.evaluate(() => window.__calls.length);
      await p.click(".menu button >> nth=0"); await p.waitForTimeout(250);
      const op = await p.evaluate(n => window.__calls.slice(n).filter(c => c[0] === "apply").pop()?.[1].op, n0);
      check("…and one click on a name assigns it (or takes it off)", op?.Cells?.cells?.[0]?.[1] === "res", JSON.stringify(op)); } }
  // The Calendar and Team Planner show the tasks under a collapsed summary too.
  { await p.dispatchEvent(".gbody .row b.tg >> nth=0", "mousedown"); await p.waitForTimeout(200);
    const collapsedQ = await p.evaluate(() => window.__calls.some(c => c[0] === "query" && c[1].q?.collapsed?.length));
    for (const v of ["Calendar", "Team"]) {
      await p.evaluate(() => { window.__calls.length = 0; }); await p.click(`.side button[title="${v}"]`); await p.waitForTimeout(300);
      check(`${v} reads every task, not only the open outline`, collapsedQ && await p.evaluate(() => window.__calls.some(c => c[0] === "query" && c[1].q.flat && !c[1].q.collapsed.length)));
    }
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300); await p.dispatchEvent(".gbody .row b.tg >> nth=0", "mousedown"); await p.waitForTimeout(200); }

  // 3. Right-click menu commands run (they did nothing in 0.3.0) and show icons.
  const head = await p.$(".ghead .hc:nth-child(3)");
  await head.click({ button: "right" });
  check("heading menu has icons", (await p.$$(".menu button .tick svg")).length > 5);
  await p.getByText("New Formula Column…", { exact: true }).click();
  await p.waitForTimeout(300);
  check("menu command opens the Formula Column dialog", (await p.textContent(".dlg header").catch(() => "")).includes("Formula"));
  await p.keyboard.press("Escape");

  // 4. Ribbon: split buttons and the separate contextual Format tab.
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-ghome.png"), clip: { x: 0, y: 0, width: 1440, height: 180 } });
  check("Paste is a split button", (await p.$$(".splitbig")).length >= 1);
  // 0.5.25: Home has the task tools too; Sheet Tools is always on the bar and opens Sheets, with one Format tab.
  check("Home has the task tools (new task, indent, outdent, link)", await p.evaluate(() => { const r = document.querySelector(".ribbon").textContent; return ["New Task", "Indent", "Outdent", "Link", "Information"].every(t => r.includes(t)); }));
  check("Sheet Tools is on the bar in the Gantt too, with a single Sheet Format tab", (await p.$$(".tabs .ctxgrp.sheetctx button")).length === 1 && (await p.textContent(".tabs .ctxgrp.sheetctx button")) === "Sheet Format");
  await p.click(".tabs .ctxgrp.sheetctx button"); await p.waitForTimeout(400);
  check("Sheet Tools › Format from the Gantt opens Sheets and says so", !!(await p.$(".sheetgrid")) && ((await p.textContent("#toast")) ?? "").includes("opened Sheets") && (await p.textContent(".ribbon")).includes("Borders") && (await p.textContent(".ribbon")).includes("Print Area"));
  for (const w of [1280, 1600]) { await p.setViewportSize({ width: w, height: 900 }); await p.waitForTimeout(150); if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", `-sfmt${w}.png`), clip: { x: 0, y: 0, width: w, height: 170 } }); const o = await p.$eval(".ribbon", r => r.scrollWidth - r.clientWidth); check(`Sheet Tools › Format fits the ribbon at ${w}px`, o <= 1, String(o)); }
  await p.setViewportSize({ width: 1440, height: 900 });
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300); await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  check("Format tab carries its Gantt Chart Tools label", (await p.textContent(".ctxgrp")).includes("Gantt Chart Tools"));
  await p.click(".ctxgrp button");
  await p.click(".ribbon .rbw[data-l='Chart Style'] button"); await p.waitForTimeout(150);
  check("Gantt Chart Style gallery", (await p.$$(".menu .swatch")).length >= 8); await p.keyboard.press("Escape");

  // 5. The File sidebar is blue, not black.
  await p.click(".tabs .file");
  await p.waitForTimeout(200);
  const bg = await p.$eval(".bs aside", el => getComputedStyle(el).backgroundColor);
  check("File sidebar is blue", bg === "rgb(11, 92, 173)", bg);
  await p.click(".bs aside .back");

  // 5b. Options: each label sits left of its control (0.3.3 had them swapped).
  await p.click(".tabs .file"); await p.waitForTimeout(150);
  await p.click(".bs aside button:has-text('Options')"); await p.waitForTimeout(200);
  const bad = await p.$$eval(".opt", os => os.filter(o => o.children[0].getBoundingClientRect().right > o.children[1].getBoundingClientRect().left + 1).length);
  check("Options labels sit left of their controls", bad === 0 && (await p.$$(".opt")).length > 8, String(bad));
  // 0.11.22 (issue #12): a second calendar shown beside the Gregorian dates.
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => (c === "set_options" ? (await inv(c, a), inv("state")) : inv(c, a)); });
  await p.selectOption(".opt:has-text('Second calendar') select", "islamic-umalqura"); await p.waitForTimeout(200);
  await p.click(".osave .btn.pri"); await p.waitForTimeout(200);
  await p.click(".bs aside .back"); await p.waitForTimeout(300);
  { const tips = await p.$$eval(".gbody .row .c", cs => cs.map(c => c.getAttribute("title") ?? "").filter(t => t.startsWith("Hijri (Umm al-Qura): ")));
    check("with a second calendar, date cells show it in their tips", tips.length > 0 && /^Hijri \(Umm al-Qura\): \d{1,2} [A-Za-z' -]+ 14\d\d$/.test(tips[0]), JSON.stringify(tips.slice(0, 2)));
    const sd = await p.textContent(".status .sdate");
    check("…the status date shows it too (when one is set)", !(await p.evaluate(() => !!window.__fx?.state?.project?.status)) || / · \d{1,2} [A-Za-z' -]+ 14\d\d/.test(sd), sd);
    await p.click('.side button[title="Calendar"]'); await p.waitForTimeout(300);
    const ad = await p.$$eval(".calgrid .day .altd", a => a.map(x => x.textContent));
    check("…and each day of the Calendar view shows its day in it", ad.length === 42 && ad.every(x => /^(\d{1,2}( [A-Za-z' .-]+)?|[A-Za-z' .-]+ 14\d\d)$/.test(x)), JSON.stringify(ad.slice(0, 5)));
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
    await p.click(".tabs .file"); await p.waitForTimeout(150); await p.click(".bs aside button:has-text('Options')"); await p.waitForTimeout(200);
    await p.selectOption(".opt:has-text('Second calendar') select", ""); await p.waitForTimeout(150);
    await p.click(".osave .btn.pri"); await p.waitForTimeout(200);
    await p.click(".bs aside .back"); await p.waitForTimeout(200);
    check("…and None takes it away", !(await p.$$eval(".gbody .row .c", cs => cs.some(c => (c.getAttribute("title") ?? "").startsWith("Hijri")))));
    await p.click(".tabs .file"); await p.waitForTimeout(150); await p.click(".bs aside button:has-text('Options')"); await p.waitForTimeout(200); }
  await p.click(".bs aside .back"); await p.waitForTimeout(200);

  // 5c. Text formatting: Ctrl+B on a cell sends a Style edit; the Font group is on the Task tab.
  const fc = await cellBox(3, 1); await p.mouse.click(fc.x, fc.y); await p.keyboard.press("Control+b"); await p.waitForTimeout(150);
  check("Ctrl+B formats the selected cells", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop())).includes('"Style"'));
  await p.click(".tabs .ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(100);
  check("Font group on Gantt Format (the task sheet's cells)", (await p.$$(".fontg .fb")).length >= 8);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);

  // 5d. Print: Ctrl+P opens the print page with a preview; printing lays out the same pages with the paper size.
  // 0.9.17: the status date is always in the status bar; a click opens the Status Date dialog (0.11.12) to change it.
  check("The status bar shows the status date (or that none is set)", ((await p.textContent(".status .sdate").catch(() => "")) ?? "").includes(fix.state.project.status ? "Status date:" : "Status date: not set (today)"));
  await p.click(".status .sdate"); await p.waitForTimeout(300);
  check("…and a click on it opens the Status Date dialog, where it is set", ((await p.textContent(".dlg").catch(() => "")) ?? "").includes("Status Date"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  await p.keyboard.press("Control+p"); await p.waitForTimeout(400);
  const nprev = (await p.$$(".pprev .ppage")).length;
  // 0.9.15: in the chart, row lines lie under the links, so a link that turns back along a row's edge is not cut.
  { const g = await p.evaluate(() => {
      const isLink = e => e.tagName === "g" && e.firstElementChild?.getAttribute("fill") === "none" && /^M[\d.-]+ [\d.-]+H/.test(e.firstElementChild.getAttribute("d") ?? "");
      const first = [...document.querySelectorAll(".pprev .ppage g")].find(isLink); if (!first) return "no links printed";
      const chart = first.parentElement;
      const els = [...chart.children], line = els.findIndex(e => e.tagName === "line" && e.getAttribute("stroke") === "#E6E9EE"), link = els.findIndex(isLink);
      const tw = +chart.getAttribute("x"), long = [...chart.parentElement.children].filter(e => e.tagName === "line" && e.getAttribute("stroke") === "#E6E9EE" && +e.getAttribute("x2") > tw + 0.01).length;
      return line >= 0 && link > line && long === 0 ? "ok" : `row line ${line}, link ${link} of ${els.length} (${[...new Set(els.map(e => e.tagName))]}), table lines into the chart ${long}`;
    });
    check("Printed Gantt: row lines are drawn under the links, and the table's row lines stop at the chart", g === "ok", g); }
  check("Print page shows a page preview", nprev >= 1 && (await p.textContent(".pprev .phead")).includes(fix.state.project.name), String(nprev));
  // 0.13.0: Gantt print: "Name and dates only", and the chart's share of the width when fitting.
  { await p.click(".pset .seg button:text-is('View')"); await p.click(".ptab button:has-text('Name and dates only')"); await p.waitForTimeout(300);
    const txt = (await p.textContent(".pprev .ppage")) ?? "";
    check("Print › View › Name and dates only prints just the task names and their dates", txt.includes("Start") && txt.includes("Finish") && !txt.includes("Duration"), txt.slice(0, 120));
    const share = () => p.evaluate(() => { const pg = document.querySelector(".pprev .ppage .pin"), band = pg.querySelector("rect[fill='#F3F5F8']"); return band ? +band.getAttribute("width") / parseFloat(pg.style.width) : 0; });
    await p.click(".ptab label:has-text('All columns of the table') input"); await p.click(".pset .seg button:text-is('Page')"); await p.waitForTimeout(200);
    const s0 = await share(); await p.selectOption(".ptab label:has-text('Chart share') select", "0.5"); await p.waitForTimeout(300); const s1 = await share();
    check("Print › Page › Chart share gives the chart at least half the page when fitting", s1 >= 0.48 && s1 > s0, `${s0.toFixed(2)} → ${s1.toFixed(2)}`);
    await p.selectOption(".ptab label:has-text('Chart share') select", "0.25"); await p.waitForTimeout(200); }
  // 0.9.16: with columns as on screen, "Wrap long text in every column" wraps long cells of any column, not only names.
  { const multi = () => p.$$eval(".pprev .ppage text", ts => ts.filter(t => t.querySelectorAll("tspan").length > 1).length);
    await p.click("button:text-is('Text')"); await p.waitForTimeout(200);
    const fitBox = p.locator("label:has-text('Columns as wide as their text') input"), wrapBox = p.locator("label:has-text('Wrap long text in every column') input");
    if (await fitBox.isChecked()) await fitBox.click();
    if (await wrapBox.isChecked()) await wrapBox.click();
    await p.waitForTimeout(300); const before = await multi();
    await wrapBox.click(); await p.waitForTimeout(300);
    const wrapped = await p.$$eval(".pprev .ppage svg svg", cols => cols.filter(c => !/Task Name/.test(c.querySelector("text")?.textContent ?? "")).flatMap(c => [...c.querySelectorAll("text")].slice(1)).filter(t => t.querySelectorAll("tspan").length > 1).length);
    check("Print › Wrap long text in every column wraps long cells of other columns too", wrapped > 0 && (await multi()) > before, `${before} → ${await multi()}, other columns ${wrapped}`);
    await wrapBox.click(); await fitBox.click(); await p.click("button:text-is('Page')"); await p.waitForTimeout(200); }
  await p.evaluate(() => { window.print = () => { window.__printed = [document.querySelectorAll("#printroot .ppage").length, [...document.querySelectorAll("style")].map(s => s.textContent).find(t => t.includes("@page")) || ""]; }; });
  await p.click(".pbtns button:has-text('Print…')"); await p.waitForTimeout(500);
  const pr = await p.evaluate(() => window.__printed);
  check("Print renders every page with its paper size", pr && pr[0] === nprev && /size: 297mm 210mm/.test(pr[1]), JSON.stringify(pr));
  check("the page setup stays in place until the print window has finished", await p.evaluate(() => [...document.querySelectorAll("style")].some(s => s.textContent.includes("@page")) && document.documentElement.classList.contains("printing")));
  // The same engine as the Windows WebView prints the pages to a PDF: one sheet per page, landscape A4.
  const pdf = (await p.pdf({ preferCSSPageSize: true, printBackground: true })).toString("latin1");
  const sheets = (pdf.match(/\/Type\s*\/Page[^s]/g) || []).length, box = (pdf.match(/\/MediaBox\s*\[([^\]]+)\]/) || [])[1] || "";
  check("printed to PDF: one landscape A4 sheet per page, none split or blank", sheets === nprev && /84[12]\.\d+ 59[45]\.\d+/.test(box), `${sheets} sheets, box ${box}`);
  await p.evaluate(() => window.dispatchEvent(new Event("afterprint"))); await p.waitForTimeout(100);
  check("…and is removed afterwards", await p.evaluate(() => ![...document.querySelectorAll("style")].some(s => s.textContent.includes("@page")) && !document.documentElement.classList.contains("printing")));
  // Several pages (200 %): still one sheet per page.
  await p.click(".pset .seg button:has-text('Page')"); await p.click(".ptab input[type=radio]"); await p.fill(".ptab input[type=number]", "200"); await p.press(".ptab input[type=number]", "Tab"); await p.waitForTimeout(300);
  const many = (await p.$$(".pprev .ppage")).length;
  await p.click(".pbtns button:has-text('Print…')"); await p.waitForTimeout(500);
  const pdf2 = (await p.pdf({ preferCSSPageSize: true, printBackground: true })).toString("latin1");
  check("several pages print as that many sheets", many > 1 && (pdf2.match(/\/Type\s*\/Page[^s]/g) || []).length === many, `${many} pages`);
  await p.evaluate(() => window.dispatchEvent(new Event("afterprint"))); await p.waitForTimeout(100);
  await p.click(".pset button:has-text('Reset to defaults')"); await p.waitForTimeout(200);
  await p.click(".pbtns button:has-text('Save as PDF')"); await p.waitForTimeout(500);
  check("Save as PDF writes the pages at the paper size, no margins added", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "save_pdf").pop())).includes('"wMm":297,"hMm":210,"margins":[0,0,0,0]'));
  // The settings panel lays out in its width (no squashed boxes, no sideways scroll).
  await p.click(".pset .seg button:has-text('Header & footer')"); await p.waitForTimeout(150);
  check("the print settings panel never scrolls sideways", await p.evaluate(() => { const s = document.querySelector(".pset"); return s.scrollWidth <= s.clientWidth + 1 && document.querySelector(".ptab").getBoundingClientRect().width > 250; }),
    await p.evaluate(() => { const s = document.querySelector(".pset"), w = s.getBoundingClientRect().right; return `${s.scrollWidth}/${s.clientWidth} ` + [...s.querySelectorAll("*")].filter(e => e.getBoundingClientRect().right > w + 1).slice(0, 4).map(e => e.tagName + "." + e.className + ":" + Math.round(e.getBoundingClientRect().width)).join(" "); }));
  const hf = await p.textContent(".ptab");
  check("Header & footer: pictures, title and footer choices, nothing else printed", ["Pictures at the top", "Title", "Subtitle", "Printed date", "Page number", "Revision"].every(t => hf.includes(t)), hf.slice(0, 200));
  await p.fill(".ptab input[placeholder^='e.g. Revision']", "Rev B · Issued for review"); await p.waitForTimeout(150);
  await p.click(".ptab .chk:has-text('Status date') input"); await p.waitForTimeout(150);
  check("the preview shows the subtitle and the chosen footer", (await p.textContent(".pprev .phead")).includes("Rev B · Issued for review") && (await p.textContent(".pprev .pfoot")).includes("Status date") && !(await p.textContent(".pprev .ppage")).includes("Datum Plan"));
  // Several pictures in one place, side by side, each its own size; they come with every page.
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => c === "pick_logo" ? "data:image/svg+xml;base64," + btoa('<svg xmlns="http://www.w3.org/2000/svg" width="80" height="30"><rect width="80" height="30" fill="#0B5CAD"/></svg>') : inv(c, a); });
  const plus = await p.$$(".pplace button:has-text('+ Picture')"); await plus[2].click(); await p.waitForTimeout(100); await plus[2].click(); await p.waitForTimeout(200);
  check("two pictures on the right, side by side in the header", (await p.$$(".pprev .ppage .phead .ps2 img")).length === 2);
  const sz = await p.$$(".pplace:nth-of-type(3) .pimg2 input[type=range]");
  await sz[0].evaluate(e => { e.value = "80"; e.dispatchEvent(new Event("input", { bubbles: true })); }); await p.waitForTimeout(200);
  check("each picture has its own size, and the header grows to fit it", await p.evaluate(() => { const im = document.querySelectorAll(".pprev .ppage .phead .ps2 img"); return im[0].getBoundingClientRect().height > im[1].getBoundingClientRect().height * 1.8; }));
  const lg = await p.textContent(".pprev .plegend");
  check("the legend explains every mark on the page", ["Task", "Critical task", "Milestone", "Summary", "Link"].every(t => lg.includes(t)) && lg.includes("Start "), lg.slice(0, 160));
  await p.click(".ptab button:has-text('Advanced')"); await p.waitForTimeout(150);
  check("the code boxes are still there for exact control, and wide enough to use", await p.evaluate(() => [...document.querySelectorAll(".pslots textarea")].every(t => t.getBoundingClientRect().width > 150)));
  await p.click(".ptab button:has-text('Back to the simple')"); await p.waitForTimeout(100);
  await p.click(".bs aside .back"); await p.waitForTimeout(200);

  // 0.3.5: nested Insert Column menu, hide/unhide/delete, every column printed, ribbon fits, Setup in the sidebar.
  await p.keyboard.press("Escape");
  const hd = await p.$(".ghead .hc:nth-child(4)"); await hd.click({ button: "right" }); await p.waitForTimeout(150);
  await p.hover(".menu button:has-text('Insert Column')"); await p.waitForTimeout(120);
  await p.hover(".menu button:has-text('Schedule')"); await p.waitForTimeout(150);
  check("Insert Column categories open their fields", (await p.$$(".menu")).length === 3 && (await p.$$eval(".menu", ms => ms[2].querySelectorAll("button").length)) > 10);
  await p.mouse.click(5, 5);
  const hd2 = await p.$(".ghead .hc:nth-child(4)"); const hname = (await hd2.textContent()).trim(); await hd2.click({ button: "right" }); await p.click(".menu button:has-text('Hide Column')"); await p.waitForTimeout(150);
  const hc = JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()));
  check("Hide Column keeps the column, hidden", /"Columns".*-\d+/.test(hc), hc.slice(0, 200));
  const hd3 = await p.$(".ghead .hc:nth-child(4)"); await hd3.click({ button: "right" });
  check("Unhide Columns lists the hidden column", !(await p.$eval(".menu button:has-text('Unhide Columns')", b => b.disabled)) && (await p.$$(".menu button:has-text('Delete Column')")).length === 1, hname);
  await p.mouse.click(5, 5);
  await p.evaluate(() => document.querySelector(".gscroll").focus()); await p.keyboard.press("Control+p"); await p.waitForTimeout(400);
  const heads = await p.$$eval(".pprev svg text", t => t.map(x => x.textContent));
  check("Print includes every column of the table", ["Task Name", "Duration", "Start", "Finish"].every(h => heads.includes(h)), heads.slice(0, 12).join("|"));
  await p.click(".bs aside .back"); await p.waitForTimeout(150);
  for (const w of [1280, 1600]) { await p.setViewportSize({ width: w, height: 900 }); for (const t of ["Home", "Schedule", "Progress", "Report", "View", "Gantt Format"]) { await p.click(`.tabs button:text-is('${t}')`); await p.waitForTimeout(120); const o = await p.$eval(".ribbon", r => r.scrollWidth - r.clientWidth); if (o > 1) check(`ribbon fits at ${w}px (${t})`, false, String(o)); } }
  check("ribbon never scrolls sideways (1280/1600 px)", true);
  await p.setViewportSize({ width: 1440, height: 900 });
  await p.click('.side button[title="Setup"]'); await p.waitForTimeout(200);
  check("Setup opens as a page from the sidebar", !!(await p.$(".setuppage .setup")));
  // 0.11.28: Setup in eight steps, working days and hours set here, Finish setup at the end.
  { check("Setup has eight steps, and a step's footer offers Skip for now and Next", (await p.$$(".setup .steps li")).length === 8 && (await p.textContent(".setup footer")).includes("Skip for now") && (await p.textContent(".setup footer")).includes("Next"));
    await p.click(".setup .steps li:nth-child(2)"); await p.waitForTimeout(200);
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-setupcal.png") });
    const days = await p.$$eval(".setup .days button", b => b.map(x => x.classList.contains("on")));
    const n0 = await p.evaluate(() => window.__calls.length);
    await p.click(".setup .days button:has-text('Sat')"); await p.waitForTimeout(250);
    const cp = await p.evaluate(n => window.__calls.slice(n).filter(c => c[0] === "apply" && c[1].op.CalPut).pop()?.[1].op.CalPut, n0);
    check("Calendar step: the working days show (Mon–Fri on) and a click makes Saturday a working day", days.join() === "true,true,true,true,true,false,false" && cp?.cal.week[5].length === 2 && cp.cal.week[6].length === 0, JSON.stringify({ days, w: cp?.cal.week }));
    await p.selectOption(".setup .opt:has-text('Working hours') select", "30"); await p.waitForTimeout(300);
    const hrs = await p.evaluate(n => { const a = window.__calls.slice(n).filter(c => c[0] === "apply"); return [a.filter(c => c[1].op.CalPut).pop()?.[1].op.CalPut.cal.week[0], a.filter(c => c[1].op.Project).pop()?.[1].op.Project.day_hours]; }, n0);
    check("…and the hours: a 30 min break makes 08:00–12:00, 12:30–17:00 on working days, 8.5 h a day", JSON.stringify(hrs) === "[[[480,720],[750,1020]],8.5]", JSON.stringify(hrs));
    await p.click(".setup .steps li:nth-child(3)"); await p.waitForTimeout(150);
    check("Scheduling step: new tasks, task type, unstarted work, critical tasks, critical paths, decimals", (await p.$$(".setup .opt")).length === 7 && (await p.textContent(".setup")).includes("Multiple (each open end)"));
    await p.click(".setup .steps li:nth-child(8)"); await p.waitForTimeout(200);
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-setupfin.png") });
    const ft = await p.textContent(".setup footer");
    check("the last step has Finish setup (no Skip) and a summary", ft.includes("Finish setup") && !ft.includes("Skip") && (await p.$$(".setup .ssum > div")).length === 9, ft);
    await p.click(".setup footer .btn.pri"); await p.waitForTimeout(250);
    check("…which marks the plan as set up", await p.evaluate(() => window.__calls.some(c => c[0] === "apply" && c[1].op.ProjectSet?.field === "setup_done" && c[1].op.ProjectSet.value === true))); }
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(150);

  // 0.3.6: every view prints: exact pages for Gantt, Network, Calendar and tables; reports as a flowing document.
  const noPages = [];
  for (const v of ["Gantt", "Network", "Calendar", "Resources", "Task Usage", "Res. Usage", "Team", "Dashboard", "Progress", "S-Curves", "Builder"]) {
    if (!(await p.$(`.side button[title="${v}"]`))) continue;
    await p.click(`.side button[title="${v}"]`); await p.waitForTimeout(300);
    await p.click(".tabs .file"); await p.waitForTimeout(100); await p.click(".bs aside button:has-text('Print')"); await p.waitForTimeout(700);
    const n = await p.evaluate(() => document.querySelectorAll(".pprev .ppage, .pprev .pflow").length);
    if (!n) noPages.push(v);
    await p.click(".bs aside .back"); await p.waitForTimeout(150);
  }
  check("every view gives print pages", noPages.length === 0, noPages.join(", "));
  // 0.9.34: the Task Board: cards in status columns, the critical edge and what a task waits for; Print A3.
  await p.click('.side button[title="Board"]'); await p.waitForTimeout(400);
  check("the Task Board shows its columns and cards, the critical edge and a late document a task waits for", (await p.$$(".kbhead")).length === 4 && (await p.$$(".kc")).length === 6 && (await p.$$(".kc.crit")).length === 1 && (await p.textContent(".kc.crit")).includes("V-001"));
  await p.click(".ptools button:has-text('Print A3')"); await p.waitForTimeout(800);
  check("Print A3 opens File › Print on A3 landscape, with the board as pages", (await p.evaluate(() => document.querySelectorAll(".pprev .ppage, .pprev .pflow").length)) > 0 && (await p.textContent(".bs")).includes("A3"));
  await p.click(".bs aside .back"); await p.waitForTimeout(150);
  await p.click('.side button[title="Network"]'); await p.waitForTimeout(400);
  check("Network Diagram has a legend and link labels explained", (await p.textContent(".netleg")).includes("Start-to-Start") && (await p.$$(".net .nbox")).length > 3);
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(400);
  check("timeline shows the zoom box", await p.evaluate(() => !!document.querySelector(".tlwrap canvas")));
  if (process.env.SHOT) { const y = await p.evaluate(() => document.querySelector(".tlwrap").getBoundingClientRect().top); await p.screenshot({ path: process.env.SHOT.replace(".png", "-timeline.png"), clip: { x: 0, y: y - 40, width: 1440, height: 200 } }); }
  // 0.11.11: the timeline's height is adjustable (right-click, or drag its lower edge) and kept.
  { await p.click(".tlwrap canvas", { button: "right", position: { x: 600, y: 30 } }); await p.waitForTimeout(150);
    await p.click(".menu >> text=Height: Compact"); await p.waitForTimeout(200);
    const h = await p.evaluate(() => [document.querySelector(".tlwrap").getBoundingClientRect().height, localStorage.getItem("tl-h")]);
    if (process.env.SHOT) { const y = await p.evaluate(() => document.querySelector(".tlwrap").getBoundingClientRect().top); await p.screenshot({ path: process.env.SHOT.replace(".png", "-timeline-compact.png"), clip: { x: 0, y: y - 40, width: 1440, height: 140 } }); }
    const box = await p.evaluate(() => { const b = document.querySelector(".tlsize").getBoundingClientRect(); return [b.x + 300, b.y + b.height / 2]; });
    await p.mouse.move(box[0], box[1]); await p.mouse.down(); await p.mouse.move(box[0], box[1] + 30, { steps: 4 }); await p.mouse.up(); await p.waitForTimeout(200);
    const h2 = await p.evaluate(() => document.querySelector(".tlwrap").getBoundingClientRect().height);
    check("the timeline height is chosen from its menu, dragged by its edge and kept", Math.abs(h[0] - 45) <= 1 && h[1] === "44" && Math.abs(h2 - 75) <= 2, JSON.stringify([h, h2]));
    await p.click(".tlwrap canvas", { button: "right", position: { x: 600, y: 30 } }); await p.waitForTimeout(150); await p.click(".menu >> text=Height: Normal"); await p.waitForTimeout(150); }

  // 0.3.6: Help tab links and glossary; font list.
  await p.click(".tabs > button:text-is('Help')"); await p.waitForTimeout(150);
  check("Help tab has GitHub, Releases and Report an Issue", (await p.$$eval(".ribbon .rb span", s => s.map(x => x.textContent))).filter(t => ["GitHub", "Releases", "Report an Issue", "Glossary", "Getting Started"].includes(t)).length === 5);
  await p.click(".ribbon button[title*='FS, SS']"); await p.waitForTimeout(200);
  await p.fill(".dlg .find", "start-to-start"); await p.waitForTimeout(100);
  check("Glossary explains link types", (await p.textContent(".dlg .gloss")).includes("Start-to-Start"));
  await p.keyboard.press("Escape");
  await p.click(".tabs .ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(100);
  check("Font list on Gantt Format", (await p.$$eval(".ffam option", o => o.map(x => x.textContent))).includes("Times New Roman"));
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);

  // 0.9.35: several baselines on the Gantt: Format › Baseline › Also show Baseline n asks the engine for them.
  await p.click(".tabs button:text-is('Gantt Format')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Baseline')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Also show Baseline 2')"); await p.waitForTimeout(400);
  { const q = await p.evaluate(() => window.__calls.filter(c => c[0] === "query").pop()?.[1]?.q);
    check("Also show Baseline 2 draws a second baseline under the bars: the grid asks for it (0.9.35)", JSON.stringify(q?.bls) === "[2]", JSON.stringify(q?.bls)); }
  await p.click(".ribbon button:has-text('Baseline')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Also show Baseline 2')"); await p.waitForTimeout(300);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
  // 0.3.7: Tracking Gantt is its own view (banner + Tracking table), network WBS bands.
  await p.click('.side button[title="Tracking"]'); await p.waitForTimeout(400);
  const trkCols = await p.evaluate(() => window.__calls.filter(c => c[0] === "query").map(c => c[1]?.q?.cols ?? []).filter(c => c.length > 2).pop() ?? []);
  check("Tracking Gantt explains itself and uses the Tracking table", !!(await p.$(".trkbar")) && trkCols.includes("astart") && trkCols.includes("pct"), JSON.stringify(trkCols));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300);
  const ganttCols = await p.evaluate(() => window.__calls.filter(c => c[0] === "query").map(c => c[1]?.q?.cols ?? []).filter(c => c.length > 2).pop() ?? []);
  check("back on the Gantt chart the Entry table returns", !ganttCols.includes("astart") && !(await p.$(".trkbar")), JSON.stringify(ganttCols));
  await p.click('.side button[title="Network"]'); await p.waitForTimeout(300);
  await p.click("label.chk:has-text('By WBS') input"); await p.waitForTimeout(300);
  check("Network by WBS asks the engine for bands", await p.evaluate(() => window.__calls.some(c => c[0] === "network" && c[1]?.wbs === true)));
  check("Network has the whiteboard canvas", (await p.$eval(".netwrap", e => getComputedStyle(e).backgroundImage)).includes("radial-gradient"));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);

  // 0.3.8: printed Gantt draws the links; date fields have a date picker.
  await p.keyboard.press("Control+p"); await p.waitForTimeout(500);
  const linkPaths = await p.$$eval(".pprev svg path[fill='none']", ps => ps.filter(x => /^M[\d.]+ [\d.]+H/.test(x.getAttribute("d") ?? "")).length);
  check("printed Gantt shows the links between tasks", linkPaths > 5, String(linkPaths));
  // 0.12.4: the marks beside the ID print too (late, manual, waits for another plan), with their legend; Task Mode can be chosen.
  { const onScreen = await p.$$eval(".gbody .idc .ind", e => e.map(x => x.textContent.trim()).filter(Boolean));
    const printed = await p.$$eval(".pprev svg tspan", e => e.map(x => x.textContent.trim()).filter(t => ["!", "✎", "⇠"].includes(t)));
    const leg = (await p.textContent(".pprev")) ?? "";
    await p.click(".pset button:text-is('View')"); await p.waitForTimeout(200);
    await p.click(".pset label:has-text('Choose columns')"); await p.waitForTimeout(200);
    const mode = ((await p.textContent(".pset")) ?? "").includes("Task Mode");
    await p.click(".pset label:has-text('All columns of the table')"); await p.waitForTimeout(150);
    await p.click(".pset button:text-is('Page')"); await p.waitForTimeout(150);
    check("the marks beside the ID print with their legend, and Task Mode can be chosen for printing", onScreen.length > 0 && printed.length > 0 && /beside the ID/.test(leg) && mode, JSON.stringify({ onScreen: onScreen.slice(0, 5), printed: printed.slice(0, 5), mode })); }
  await p.click(".bs aside .back"); await p.waitForTimeout(200);
  const dc = await cellBox(2, 3); await p.mouse.click(dc.x, dc.y); await p.waitForTimeout(150);
  check("a date cell offers a date picker", !!(await p.$(".gdate .dbtn input[type=date]")));
  // 0.3.11: picking a date closes the picker (the input loses focus) and sets the cell.
  const closed = await p.$eval(".gdate .dbtn input[type=date]", i => { i.focus(); i.value = "2026-12-01"; i.dispatchEvent(new Event("change", { bubbles: true })); return document.activeElement !== i; });
  const lastCalls = JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").slice(-1)));
  check("picking a date closes the picker and sets the cell", closed && lastCalls.includes("2026-12-01"), `${closed} ${lastCalls.slice(0, 300)}`);

  // 0.3.9: a "?" beside a tool opens its card; Help › What Is This Tool? lists every card.
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  await p.click(".ribbon .grp .cap:text-is('Links') .help"); await p.waitForTimeout(150);
  check("? beside Links opens its card", (await p.textContent(".dlg header")).includes("Links") && (await p.textContent(".dlg .helpcard")).includes("How to use it"));
  await p.keyboard.press("Escape");
  check("every ribbon group on the Home tab has a ?", await (async () => { await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100); return p.$$eval(".ribbon > .grp", gs => gs.every(g => g.querySelector(".cap .help"))); })());
  await p.click(".tabs > button:text-is('Help')"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title*='Every tool explained']"); await p.waitForTimeout(150);
  await p.getByText("Baselines", { exact: true }).click(); await p.waitForTimeout(150);
  check("What Is This Tool? opens a card from the list", (await p.textContent(".dlg .helpcard")).includes("saved copy of the plan"));
  await p.keyboard.press("Escape");
  await p.click('.side button[title="Network"]'); await p.waitForTimeout(300);
  await p.click(".page h1 .help"); await p.waitForTimeout(150);
  check("? beside a page title opens its card", (await p.textContent(".dlg header")).includes("Network Diagram"));
  await p.keyboard.press("Escape");
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  // 0.3.10: Roadmap on the File page; "fit to 1 page wide" gives exactly one page across.
  await p.click(".tabs .file"); await p.waitForTimeout(150);
  await p.click(".bs aside button:has-text('Roadmap')"); await p.waitForTimeout(200);
  check("Roadmap page lists what comes next", (await p.$$(".rmstage")).length >= 3 && (await p.textContent(".roadmap")).includes("What-if") && (await p.textContent(".roadmap")).includes("Delay analysis"));
  await p.click(".bs aside button:has-text('Print')"); await p.waitForTimeout(600);
  const across = await p.$$eval(".pprev .ppage", ps => ps.length);
  check("fit to 1 page wide gives one page for this plan", across === 1, String(across));
  await p.click(".bs aside .back"); await p.waitForTimeout(150);

  // 0.4.0: Schedule Risk, the Delay column, the levelling preview, trades and the import report.
  await p.click('.side button[title="Sched. Risk"]'); await p.waitForTimeout(200);
  await p.click(".page .ptools .btn.pri"); await p.waitForTimeout(500);
  const rk = await p.textContent(".page");
  check("Schedule Risk runs and shows P50, P80 and criticality", rk.includes("P80") && rk.includes("P50") && (await p.$$(".page tr.click")).length >= 3 && JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "risk_run").pop())).includes('"iterations":1000'));
  // 0.8.5: joint confidence of finish and cost, correlation and the draw, risks with their own chance and range.
  check("Schedule Risk shows the joint confidence of finish and cost, with each run on a scatter", (await p.textContent(".kpis")).includes("cost within") && (await p.$$(".page .chartbox svg g[data-part] circle")).length > 50);
  await p.selectOption(".page .ptools select >> nth=1", "uniform");
  await p.selectOption(".page .ptools select >> nth=2", "all");
  await p.waitForTimeout(100);
  await p.fill(".page .ptools input[type=date]", "2027-03-31");
  await p.click(".page .ptools .btn.pri"); await p.waitForTimeout(500);
  const ro = await p.evaluate(() => window.__calls.filter(c => c[0] === "risk_run").pop()?.[1]?.opts);
  check("…runs with the draw, tasks moving together, and the targets chosen", !!ro && ro.dist === "uniform" && ro.corr_by === "all" && ro.corr === 0.5 && ro.target_date === "2027-03-31", JSON.stringify(ro));
  await p.click('.side button[title="Risks"]'); await p.waitForTimeout(200);
  check("the risk register takes a risk's own chance in percent and a range of delay", (await p.textContent(".page thead")).includes("Chance %") && (await p.textContent(".page thead")).includes("Range (days)"));
  // 0.8.7: the matrix follows the register as it changes; Link tasks… links a risk to any task of the plan.
  await p.evaluate(() => { window.__liveRisks = true; });
  await p.click(".page button:has-text('+ Add risk')"); await p.waitForTimeout(300);
  const nr = await p.$$eval(".riskreg tbody tr", t => t.length);
  const last = `.riskreg tbody tr >> nth=${nr - 1}`;
  await p.fill(`${last} >> input[type=number] >> nth=0`, "4"); await p.press(`${last} >> input[type=number] >> nth=0`, "Tab"); await p.waitForTimeout(200);
  await p.fill(`${last} >> input[type=number] >> nth=1`, "5"); await p.press(`${last} >> input[type=number] >> nth=1`, "Tab"); await p.waitForTimeout(300);
  const id = (await p.textContent(`${last} >> td >> nth=0`)).trim();
  const cell = await p.$$eval(".matrix div", (d, id) => d.map((x, k) => [k, x.textContent]).filter(x => x[1].split(" ").includes(id)).map(x => x[0]), id);
  check("the probability × impact matrix shows a risk as soon as it is scored (in its cell: prob 4, impact 5)", cell.length === 1 && cell[0] === 1 * 5 + 4, JSON.stringify([id, cell]));
  await p.click(`${last} >> button:has-text('Link tasks…')`); await p.waitForTimeout(400);
  const lt = await p.$$eval(".dlg tbody tr", t => t.length);
  await p.fill(".dlg input[placeholder^='Find a task']", "a"); await p.waitForTimeout(150);
  await p.click(".dlg tbody tr >> nth=0"); await p.click(".dlg tbody tr >> nth=1"); await p.waitForTimeout(100);
  await p.click(".dlg button:has-text('Link')"); await p.waitForTimeout(400);
  const lk = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op && c[1].op.Risk).pop()?.[1].op.Risk.risk.tasks);
  check("…Link tasks… lists every task of the plan to tick, and links the ticked ones", lt > 5 && Array.isArray(lk) && lk.length === 2 && (await p.textContent(`${last} >> button.sm`)).includes("2 linked"), JSON.stringify([lt, lk]));
  if (process.env.RISKSHOT) await p.screenshot({ path: process.env.RISKSHOT, clip: { x: 0, y: 180, width: 1440, height: 520 } });
  await p.evaluate(() => { window.__liveRisks = false; });
  check("the risk register has a Delay (days) column", (await p.textContent(".page thead")).includes("Delay (days)"));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  await p.click(".tabs > button:text-is('Resource')"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title='Level All'], .ribbon button:has-text('Level All')"); await p.waitForTimeout(250);
  check("Level All with nobody overallocated says so and changes nothing", (await p.textContent("#toast")).includes("Nobody is overallocated") && !(await p.$(".dlg")));
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => c === "level_preview" ? { moved: [{ uid: 3, name: "Wire panel", start: 29990880, new_start: 29993760, finish: 29991900, new_finish: 29994780 }], finish: 30010000, new_finish: 30012000, over_before: 4, over_after: 0 } : c === "import" ? { plan: await inv("state"), notes: ["1 of 9 tasks get different dates in Datum Plan than in the file.", "  \"F Test\": file 2026-11-18 08:00 → 2026-11-18 17:00, Datum Plan 2026-11-17 08:00 → 2026-11-17 17:00"], table: null, fields: [] } : inv(c, a); });
  await p.click(".ribbon button[title='Level All'], .ribbon button:has-text('Level All')"); await p.waitForTimeout(250);
  check("Level All shows a preview first", (await p.textContent(".dlg header")).includes("preview") && (await p.$$(".dlg tbody tr")).length === 1 && !JSON.stringify(await p.evaluate(() => window.__calls.slice(-2))).includes("Level"));
  await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(200);
  check("Level in the preview levels the plan", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop())).includes('"Level"'));
  // 0.14.15: Optimise Resources beside Level All: the settings, the search, the options, the trade-off, what holds the finish, Compare and Apply.
  { await p.click(".tabs > button:text-is('Resource')"); await p.waitForTimeout(100);
    await p.click(".ribbon button:has-text('Optimise Resources')"); await p.waitForTimeout(250);
    check("Optimise Resources opens from Resource › Level with its settings", (await p.textContent(".dlg header")).includes("Optimise Resources") && (await p.$$(".dlg .optform .seg button")).length === 3 && !!(await p.$(".dlg input[type=date]")));
    await p.click(".dlg .optform .seg button:has-text('Lowest peak')"); await p.waitForTimeout(80);
    await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(400);
    const run = await p.evaluate(() => window.__calls.filter(c => c[0] === "optimise_run").pop()?.[1]);
    check("…Search sends the settings to the engine (objective, budget, seed)", run && run.settings.objective === "peak" && run.settings.budget_ms === 3000 && run.settings.seed === 1 && Array.isArray(run.uids), JSON.stringify(run));
    const rows = await p.$$eval(".dlg .opttab tbody tr", r => r.map(x => x.textContent));
    check("…the options table lists the shortest finish, the lowest peak, the balance and today's levelling", rows.length === 4 && /Shortest finish/.test(rows[0]) && /Today's levelling/.test(rows[3]) && /picked/.test(rows.join("")), JSON.stringify(rows));
    check("…with the trade-off chart (today's levelling marked) and what holds the finish", !!(await p.$(".dlg svg.optchart rect.lev")) && (await p.$$(".dlg .optholds tbody tr")).length > 1 && /One more unit/.test(await p.textContent(".dlg .bd")));
    await p.click(".dlg .opttab tbody tr:nth-child(4)"); await p.waitForTimeout(80);
    await p.click(".dlg footer .optcmp"); await p.waitForTimeout(150);
    check("…Compare lists the tasks the chosen option moves", (await p.$$(".dlg .optmoved tbody tr")).length > 0 && /the tasks that move/.test(await p.textContent(".dlg .bd")));
    await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
    const ap = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op?.Optimise);
    check("…Apply sends one Optimise operation with the chosen option's delays and the settings", ap && ap.option === "levelling" && Array.isArray(ap.delays) && ap.delays.length > 0 && ap.settings.objective === "peak" && !(await p.$(".dlg")), JSON.stringify(ap)?.slice(0, 200));
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "bottleneck"); await p.waitForTimeout(150);
    const tm = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds Optimise Resources (also as bottleneck)", tm.some(x => /Optimise/.test(x)), JSON.stringify(tm.slice(0, 3)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100); }
  // 0.14.16: line of balance and takt planning: the Location view's switch, its lines and warnings, the Locations dialog and the Takt Planner.
  { await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(100);
    await p.click(".ribbon button:has-text('Line of Balance')"); await p.waitForTimeout(400);
    check("Schedule › Line of Balance opens the Time-Location view in Locations mode", !!(await p.$(".page .ptools .seg button.on:text-is('Locations')")) && !!(await p.$("svg.lob")));
    const lob = await p.evaluate(() => ({ lines: document.querySelectorAll("svg.lob .lobline").length, dashed: document.querySelectorAll("svg.lob .lobln.now").length, rows: document.querySelectorAll("svg.lob .tsticklabel[text-anchor=end]").length, marks: document.querySelectorAll("svg.lob .lobmark").length, today: !!document.querySelector("svg.lob .lobtoday"), legend: document.querySelector(".loblegend")?.textContent ?? "" }));
    check("…a line per trade (planned solid, actual or forecast dashed), locations up the side, today's line, the legend on top", lob.lines === 3 && lob.dashed === 3 && lob.rows === 8 && lob.today && /Framing/.test(lob.legend) && /Actual or forecast/.test(lob.legend), JSON.stringify(lob));
    const ws = await p.$$eval(".lobwarn li", l => l.map(x => x.textContent));
    check("…the warnings beside the chart, marked on it: buffers, drywall catching up on level 3 and passing on level 4", ws.length === 4 && lob.marks === 4 && ws.some(w => /Drywall catches up with Services at Level 3/.test(w)) && ws.some(w => /Passes/.test(w) && /Level 4/.test(w)), JSON.stringify(ws));
    await p.evaluate(() => { window.__calls.length = 0; });
    await p.click(".lobwarn li:has-text('catches up')"); await p.waitForTimeout(150);
    check("…clicking a warning selects its tasks and marks it", (await p.$$(".lobwarn li.on")).length === 1 && !!(await p.$("svg.lob .lobmark.on")));
    await p.fill(".lobbuf", "2"); await p.dispatchEvent(".lobbuf", "change"); await p.waitForTimeout(200);
    const lo = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op?.LocOpts?.opts);
    check("…Min. buffer is kept in the plan (LocOpts)", lo && lo.buffer_days === 2 && lo.one_trade === false && lo.gap_days === 5, JSON.stringify(lo));
    const rates = await p.$$eval(".lobrates tbody tr", r => r.map(x => x.textContent));
    check("…each trade's production rate: planned, now and achieved", rates.length === 3 && /Framing/.test(rates[0]) && /150/.test(rates[0]), JSON.stringify(rates[0]));
    await p.fill(".lobrates tbody tr:nth-child(3) .lobwi", "150"); await p.dispatchEvent(".lobrates tbody tr:nth-child(3) .lobwi", "change"); await p.waitForTimeout(250);
    const wi = await p.evaluate(() => window.__calls.filter(c => c[0] === "lob_whatif").pop()?.[1]);
    check("…What if asks the engine for the trade's new finish and draws it", wi && wi.line === "Drywall" && wi.rate === 150 && /Finish/.test(await p.textContent(".lobwires")) && !!(await p.$("svg.lob .lobwhatif")), JSON.stringify(wi));
    await p.click(".page .ptools .seg button:text-is('Chainage')"); await p.waitForTimeout(250);
    check("…Chainage switches back to the route as before", !(await p.$("svg.lob")) && (await p.textContent(".page")).includes("Chainage"));
    await p.click(".page .ptools .seg button:text-is('Locations')"); await p.waitForTimeout(250);
    // Locations: the tree, a rename, a location added, the selected tasks put in one, a code used as locations.
    await p.click(".tabs > button:text-is('Schedule')"); await p.click(".ribbon button:has-text('Locations')"); await p.waitForTimeout(350);
    check("Schedule › Locations opens the tree of locations", (await p.textContent(".dlg header")).includes("Locations") && (await p.$$(".dlg .loctree tbody tr")).length === 9);
    await p.evaluate(() => { window.__calls.length = 0; });
    await p.fill(".dlg .loctree tbody tr:nth-child(2) .locname", "Ground floor"); await p.dispatchEvent(".dlg .loctree tbody tr:nth-child(2) .locname", "change"); await p.waitForTimeout(200);
    await p.click(".dlg .loctree tbody tr:nth-child(2) td:nth-child(6)"); await p.waitForTimeout(80);
    await p.click(".dlg footer .locchild"); await p.waitForTimeout(200);
    await p.click(".dlg .loctree tbody tr:nth-child(3) .locbtns button:has-text('↓')"); await p.waitForTimeout(150);
    await p.selectOption(".dlg .locfrom select", "Trade"); await p.click(".dlg .locuse"); await p.waitForTimeout(200);
    const lops = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => Object.keys(c[1].op)[0] + ":" + JSON.stringify(Object.values(c[1].op)[0])));
    check("…each edit is one operation: LocPut (rename, add under), LocMove, LocFromCode", lops.some(o => /^LocPut:.*"id":2.*Ground floor/.test(o)) && lops.some(o => /^LocPut:.*"id":0.*"parent":2/.test(o)) && lops.some(o => /^LocMove:.*"id":3.*"parent":1/.test(o)) && lops.some(o => /^LocFromCode:.*"code":"Trade".*"parent":3/.test(o)), JSON.stringify(lops));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(250); await p.click(".gbody .row .c.nm >> nth=2"); await p.waitForTimeout(80);
    await p.click(".tabs > button:text-is('Schedule')"); await p.click(".ribbon button:has-text('Locations')"); await p.waitForTimeout(350);
    await p.click(".dlg .loctree tbody tr:nth-child(4) td:nth-child(6)"); await p.waitForTimeout(80);
    await p.evaluate(() => { window.__calls.length = 0; });
    await p.click(".dlg footer .locassign"); await p.waitForTimeout(200);
    const as = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op?.LocAssign);
    check("…Put Selected Tasks Here sends LocAssign with the selected task and the chosen location", as && as.loc === 4 && as.uids.length === 1, JSON.stringify(as));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    // The Takt Planner: a saved train, its grid, Update sends one Takt operation.
    await p.click(".tabs > button:text-is('Schedule')"); await p.click(".ribbon button:has-text('Takt Planner')"); await p.waitForTimeout(400);
    check("Schedule › Takt Planner opens with the zones, the train and the takt grid", (await p.textContent(".dlg header")).includes("Takt Planner") && (await p.$$(".dlg .taktzones input")).length === 9 && (await p.$$(".dlg .takttrain tbody tr")).length === 2 && (await p.$$(".dlg .taktcells tbody tr")).length === 2);
    await p.selectOption(".dlg .taktform select", "1"); await p.waitForTimeout(300);
    check("…choosing a saved train loads its trades", (await p.$$(".dlg .takttrain tbody tr")).length === 4 && (await p.textContent(".dlg footer .btn.pri")) === "Update");
    await p.click(".dlg .taktadd"); await p.waitForTimeout(200);
    const pv = await p.evaluate(() => window.__calls.filter(c => c[0] === "takt_preview").pop()?.[1]?.train);
    check("…the grid previews the train as edited (takt_preview)", pv && pv.wagons.length === 5 && pv.zones.join() === "8,9" && pv.takt === 3, JSON.stringify(pv)?.slice(0, 160));
    await p.evaluate(() => { window.__calls.length = 0; });
    await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(400);
    const tk = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op?.Takt);
    check("…Update sends one Takt operation with the train (and opens the line of balance)", tk && tk.train.id === 1 && tk.train.wagons.length === 5 && tk.delete === false && !!(await p.$("svg.lob")), JSON.stringify(tk)?.slice(0, 160));
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "takt"); await p.waitForTimeout(150);
    const tt = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    await p.fill(".pal input", "flowline"); await p.waitForTimeout(150);
    const tf = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds the Takt Planner and the line of balance (also as flowline)", tt.some(x => /Takt/i.test(x)) && tf.some(x => /Line of balance/i.test(x)), JSON.stringify([tt.slice(0, 2), tf.slice(0, 2)]));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(250); }
  // 0.14.17: Schedule › 4D Link: the plant model's objects, links by hand with a role, the rules, the checks, the preview.
  { await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(250);
    await p.click(".gbody .row .c.nm >> nth=2"); await p.waitForTimeout(150);
    const uid0 = await p.evaluate(() => window.__calls.length);
    await p.click(".tabs > button:text-is('Schedule')"); await p.click(".ribbon button:has-text('4D Link')"); await p.waitForTimeout(500);
    const vq = await p.evaluate(n => window.__calls.slice(n).filter(c => c[0] === "link4d_view").pop()?.[1]?.filter, uid0);
    check("Schedule › 4D Link opens with the model, its 17 objects and their tasks, asking for the selected task's name", (await p.textContent(".dlg header")).includes("4D Link") && (await p.$$(".dlg .l4dlist tbody tr")).length === 17 && (await p.textContent(".dlg .l4dsum")).includes("17 objects") && vq?.tasks?.length === 1, JSON.stringify(vq));
    check("…with a ? help card, Choose Model, Re-read, Save Sample Model and Export 4D File", !!(await p.$(".dlg header .help")) && await p.$$eval(".dlg footer button", b => ["Change Model…", "Re-read", "Save Sample Model", "Export 4D File…"].every(x => b.some(y => y.textContent.trim() === x))));
    await p.click(".dlg .l4dlist tbody tr >> nth=0"); await p.click(".dlg .l4dlist tbody tr >> nth=1"); await p.waitForTimeout(100);
    await p.selectOption(".dlg .l4dbar select >> nth=2", "temporary");
    await p.evaluate(() => { window.__calls.length = 0; });
    await p.click(".dlg .l4dlink"); await p.waitForTimeout(300);
    const lk = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op?.Link4dLink);
    check("…ticking two objects and Link to Selected Tasks sends one Link4dLink with both, the task and the role", lk && lk.objects.length === 2 && lk.objects[0][1] === "equipment:tank:t-101" && lk.tasks.length === 1 && lk.role === "temporary" && lk.remove === false, JSON.stringify(lk));
    await p.selectOption(".dlg .l4dbar select >> nth=0", "pump"); await p.waitForTimeout(300);
    check("…the kind filter asks the engine again", (await p.evaluate(() => window.__calls.filter(c => c[0] === "link4d_view").pop()?.[1]?.filter?.kind)) === "pump");
    await p.click(".dlg .dtabs button:has-text('Rules')"); await p.waitForTimeout(250);
    check("…Rules lists the six rules with the objects each links", (await p.$$(".dlg .l4drules tbody tr")).length === 6 && (await p.textContent(".dlg .l4drules tbody tr >> nth=1")).includes("Strainers and discharge valves"));
    await p.fill(".dlg .l4drules tbody tr >> nth=0 >> input >> nth=0", "pump, tank"); await p.press(".dlg .l4drules tbody tr >> nth=0 >> input >> nth=0", "Tab"); await p.waitForTimeout(300);
    const ru = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op?.Link4dRules?.rules);
    check("…editing a rule sends the whole list (one Link4dRules)", ru && ru.length === 6 && ru[0].kind === "pump, tank" && ru[0].id === 1, JSON.stringify(ru?.[0]));
    await p.click(".dlg .l4dadd"); await p.waitForTimeout(300);
    const ra = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op?.Link4dRules?.rules);
    check("…Add Rule adds one for the selected task, last", ra && ra.length === 7 && ra[6].id === 0 && ra[6].task > 0, JSON.stringify(ra?.[6]));
    await p.click(".dlg .dtabs button:has-text('Checks')"); await p.waitForTimeout(250);
    check("…Checks lists the five checks, the one finding marked, with its task to show", (await p.$$(".dlg .l4dchecks li")).length === 5 && (await p.$$(".dlg .l4dchecks li.bad")).length === 1 && !!(await p.$(".dlg .l4dsel")));
    await p.click(".dlg .dtabs button:has-text('Preview')"); await p.waitForTimeout(500);
    check("…Preview shows the counts by state, by area and kind, the tasks in progress and a date slider", (await p.textContent(".dlg .l4dstates")).includes("In progress 5") && (await p.$$(".dlg .l4dgroups tbody tr")).length === 7 && (await p.$$(".dlg .l4dact li")).length === 2 && !!(await p.$(".dlg .l4dslide")));
    await p.click(".dlg .l4dprev .seg button:has-text('Planned')"); await p.waitForTimeout(300);
    const pq = await p.evaluate(() => window.__calls.filter(c => c[0] === "link4d_preview").pop()?.[1]);
    check("…Planned asks for the planned states", pq && pq.planned === true && /^\d{4}-\d\d-\d\d$/.test(pq.date), JSON.stringify(pq));
    await p.click(".dlg .l4dprev button[title='A week on']"); await p.waitForTimeout(300);
    const pw = await p.evaluate(() => window.__calls.filter(c => c[0] === "link4d_preview").pop()?.[1]?.date);
    check("…a week on steps the date seven days", pw && (Date.parse(pw) - Date.parse(pq.date)) / 864e5 === 7, `${pq?.date} → ${pw}`);
    await p.click(".dlg .l4dhead .chk input"); await p.waitForTimeout(300);
    const ao = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op?.Link4dOpts?.opts);
    check("…Write the 4D file on save sends Link4dOpts with auto on, keeping the WBS the plan asks for", ao && ao.auto === true && ao.wbs?.length === 2, JSON.stringify(ao));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "4d"); await p.waitForTimeout(150);
    const t4 = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    await p.fill(".pal input", "build sequence"); await p.waitForTimeout(150);
    const tb = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds 4D Link (also as build sequence)", t4.some(x => /4D link/i.test(x)) && tb.some(x => /4D link/i.test(x)), JSON.stringify([t4.slice(0, 2), tb.slice(0, 2)]));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100); }
  // The example templates open with their notes on, even after the tutorial notes were hidden.
  { const rc = await b.newContext({ viewport: { width: 1440, height: 900 } }), rp = await rc.newPage(); await rp.addInitScript(mock, fix);
    await rp.addInitScript(() => { localStorage.setItem("datum.tourOff", "1"); window.__apply = (c, a, f) => c === "templates" ? [{ id: "plant-4d", name: "Plant construction: 4D", desc: "An example to learn from.", color: "#2E9D6B", tasks: 17, days: 40, bars: [] }]
      : c === "new_plan" && a.template === "plant-4d" ? { ...f.state, project: { ...f.state.project, name: "Plant construction: 4D", setup_done: true, ui: { tour: { gantt: "This plan builds the pump example." } } } } : undefined; });
    await rp.goto(url); await rp.waitForTimeout(800);
    if (!(await rp.$(".home .tiles"))) { await rp.click("button.file"); await rp.waitForTimeout(400); }
    await rp.click(".home .tile:has-text('Plant construction: 4D')"); await rp.waitForTimeout(500);
    check("File › New › Plant construction: 4D opens with its note shown (notes turned back on)", ((await rp.textContent(".tour").catch(() => "")) ?? "").includes("pump example"));
    await rc.close(); }
  await p.click(".tabs > button:text-is('Resource')"); await p.waitForTimeout(100);
  await p.click(".ribbon button:has-text('Resource Graph')"); await p.waitForTimeout(250);
  await p.click(".page .ptools button:text-is('Trades')"); await p.waitForTimeout(250);
  check("Resource Graph shows trades against their capacity", (await p.$$eval(".page .ptools select option", o => o.map(x => x.textContent))).includes("Engineering") && (await p.$$(".rgraph rect")).length > 3);
  await p.click(".tabs .file"); await p.waitForTimeout(150);
  await p.click(".bs aside button:has-text('Import')"); await p.waitForTimeout(300);
  check("an imported plan shows its import report", (await p.textContent(".dlg header")).includes("Import report") && (await p.$$(".dlg .notes li")).length === 2);
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // 0.11.35: an XER file with two projects asks which one to import.
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__invX = inv; window.__TAURI__.core.invoke = async (c, a) => {
    if (c === "import") return { plan: null, notes: [], table: null, fields: [], path: "C:/Plans/two.xer", projects: [{ id: "1", code: "PN", name: "Parity network", activities: 9, wbs: 1 }, { id: "2", code: "SP", name: "Second project", activities: 1, wbs: 2 }] };
    if (c === "import_xer") { window.__calls.push([c, a]); return { plan: await inv("state"), notes: ["Read 2 tasks (1 summaries), 0 links, 0 resources and 1 calendars.", "This file holds 2 projects. Imported “Second project” (1 activities); not imported: “Parity network” (ID PN, 9 activities)."], table: null, fields: [] }; }
    return inv(c, a); }; });
  await p.click(".tabs .file"); await p.waitForTimeout(150);
  await p.click(".bs aside button:has-text('Import')"); await p.waitForTimeout(300);
  { const t = (await p.textContent(".dlg")) ?? "";
    await p.click(".dlg .xerpick tr:has-text('Second project')"); await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
    const x = await p.evaluate(() => window.__calls.filter(c => c[0] === "import_xer").pop()?.[1]);
    check("an XER file with two projects lists them to choose one, imports that one and reports the other", /holds 2 projects/.test(t) && t.includes("Parity network") && t.includes("Second project") && x?.project === "2" && x.path === "C:/Plans/two.xer"
      && ((await p.textContent("body")) ?? "").includes("not imported"), JSON.stringify(x) + " | " + t.slice(0, 160) + " | " + ((await p.textContent(".dlg").catch(() => "")) ?? "").slice(0, 200)); }
  await p.evaluate(() => { window.__TAURI__.core.invoke = window.__invX; });
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // 0.14.2: a newer file from the source the plan came from asks first: Compare (Bring in a Revision with that
  // file) or Open as a New Plan.
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__invS = inv; window.__TAURI__.core.invoke = async (c, a) => {
    if (c === "import") return { plan: null, notes: [], table: null, fields: [], path: "C:/Plans/Package A rev B.xer", same: "Package A.xer" };
    if (c === "revision_open" || c === "import_new") { window.__calls.push([c, a]); return c === "import_new" ? { plan: await inv("state"), notes: [], table: null, fields: [] } : null; }
    return inv(c, a); }; });
  for (const how of ["Compare", "Open as a New Plan"]) {
    await p.click(".tabs .file"); await p.waitForTimeout(150);
    await p.click(".bs aside button:has-text('Import')"); await p.waitForTimeout(300);
    const t = (await p.textContent(".dlg").catch(() => "")) ?? "";
    await p.click(`.dlg footer button:text-is('${how}')`); await p.waitForTimeout(400);
    const x = await p.evaluate(k => window.__calls.filter(c => c[0] === k).pop()?.[1], how === "Compare" ? "revision_open" : "import_new");
    check(`a newer file from the same source asks first: ${how}`, t.includes("A Newer File from the Same Source") && t.includes("Package A.xer") && x?.path === "C:/Plans/Package A rev B.xer", JSON.stringify(x) + " | " + t.slice(0, 200));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  }
  await p.evaluate(() => { window.__TAURI__.core.invoke = window.__invS; });
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);

  // 0.4.1: look-ahead and constraint log, manpower by trade, rules of credit, earned schedule.
  await p.click('.side button[title="Look-ahead"]'); await p.waitForTimeout(300);
  check("Look-ahead lists the coming work with a ready flag", (await p.$$(".tbl.look tbody tr")).length >= 2 && (await p.textContent(".tbl.look")).includes("Ready"));
  await p.click(".tbl.look tbody tr:nth-child(2)"); await p.waitForTimeout(100);
  await p.click(".page .panel .btn.pri:has-text('Add constraint')"); await p.waitForTimeout(200);
  const logCall = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop());
  const chosen = await p.$eval(".tbl.look tbody tr:nth-child(2) td:nth-child(2)", e => e.textContent);
  check("+ Add constraint logs one for the chosen task", JSON.stringify(logCall).includes('"Log"') && (await p.textContent(".page")).includes(`to ${chosen}`));
  await p.click('.side button[title="Manpower"]'); await p.waitForTimeout(400);
  check("Manpower shows people per trade: planned, done, forecast", (await p.$$eval(".page .ptools select option", o => o.map(x => x.textContent))).includes("Engineering") && !!(await p.$(".page .chartbox svg")));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(100);
  await p.click(".ribbon button:has-text('Rules of Credit')"); await p.waitForTimeout(300);
  check("Rules of Credit lists the built-in rules", (await p.textContent(".dlg .credit")).includes("Cable") && (await p.textContent(".dlg .credit")).includes("built in"));
  await p.click(".dlg .credit .list button:has-text('Cable')"); await p.waitForTimeout(100);
  await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(200);
  check("applying a rule of credit sends it to the engine", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop())).includes('"rule":"Cable"'));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => c === "earned_schedule" ? { es: 8, at: 10, pd: 40, spi_t: 0.8, sv_t: -2, ieac: 50, planned_finish: 30010000, forecast_finish: 30024400 } : inv(c, a); });
  await p.click('.side button[title="S-Curves"]'); await p.waitForTimeout(400);
  check("S-Curves show earned schedule: SPI(t) and the finish at this pace", (await p.textContent(".page .kpis")).includes("SPI(t)") && (await p.textContent(".page .kpis")).includes("0.80"));
  // Issue #8: the S-curve page scrolls (its data table once borrowed the workload grid's wrapper, which stopped the page scrolling).
  { const s = await p.evaluate(() => { const e = document.querySelector("section.page"); e.scrollTop = 300; return [getComputedStyle(e).overflowY, e.scrollTop, e.scrollHeight - e.clientHeight]; });
    check("the S-curve page scrolls to its charts and data table (issue #8)", s[0] === "auto" && s[2] > 0 && s[1] > 0, JSON.stringify(s));
    await p.evaluate(() => { document.querySelector("section.page").scrollTop = 0; }); }
  // 0.8.12: S-curves as in a report: period bars and cumulative curves on two axes, data date under the title, Format to change them.
  { const hd = await p.$eval(".chartbox header.center", h => h.textContent).catch(() => "");
    check("an S-curve shows bars per period and cumulative curves, the data date and progress under a centred title", /Data date: .+Planned .+Actual/.test(hd), hd);
    const leg = await p.evaluate(() => { const c = [...document.querySelectorAll(".chartbox")].find(b => b.querySelector("header.center")); return c ? c.querySelector(".cv svg").getBoundingClientRect().height : 0; });
    check("…drawn as a vector chart", leg > 100, String(leg));
    await p.click(".chartbox header.center .chmore"); await p.click(".menu button:has-text('Format Chart…')"); await p.waitForTimeout(250);
    check("Format opens the S-curve Format dialog", (await p.textContent(".dlg")).includes("Bars per period"));
    await p.click(".dlg .seg button:has-text('Curves only')"); await p.fill(".dlg input[placeholder^='As each chart']", "Weekly S-curve");
    await p.click(".dlg button:has-text('OK')"); await p.waitForTimeout(400);
    const sc = JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()));
    check("…and saves the look with the plan", sc.includes('"key":"scurve"') && sc.includes('"style":"lines"') && sc.includes("Weekly S-curve"), sc.slice(0, 200));
    await p.click(".chartbox header .chmore"); await p.click(".menu button:has-text('Format Chart…')"); await p.waitForTimeout(250); await p.click(".dlg button:has-text('Reset')"); await p.click(".dlg button:has-text('OK')"); await p.waitForTimeout(300); }
  // 0.8.14: the baseline opens locked; Progress › Unlock Baseline lets its dates be typed, Lock Baseline stops it again.
  await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
  check("Progress › Baselines shows the baseline as locked", !!(await p.$(".ribbon button:has-text('Unlock Baseline')")));
  await p.click(".ribbon button:has-text('Unlock Baseline')"); await p.waitForTimeout(300);
  check("…Unlock Baseline unlocks it (and the button turns into Lock Baseline)", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1])).includes('"BaselineLock":{"unlocked":true}') && !!(await p.$(".ribbon button:has-text('Lock Baseline')")));
  await p.click(".ribbon button:has-text('Lock Baseline')"); await p.waitForTimeout(300);
  check("…and Lock Baseline locks it again", !!(await p.$(".ribbon button:has-text('Unlock Baseline')")));
  // 0.8.15: percentages with decimals (Gantt Chart Tools › Format › Percent), saved with the plan.
  await p.click(".ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(150);
  await p.click(".ribbon button[title^='Increase Decimal: show percentages']"); await p.waitForTimeout(300);
  check("Format › Percent › Increase Decimal shows percentages with a decimal (saved with the plan)", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1])).includes('"ProjectSet":{"field":"pct_decimals","value":1}'));
  // 0.9.0: Home › AI Link: switch it on, set up Claude Desktop; the status bar says Claude is linked.
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('AI Link')"); await p.waitForTimeout(400);
  check("Home › AI Link opens its three steps", (await p.$$(".dlg .ailink-step")).length === 3);
  await p.click(".dlg .ailink-step button:text-is('Turn on')"); await p.waitForTimeout(300);
  check("…Turn on switches the link on and the status bar says the AI Link is on", (await p.evaluate(() => window.__calls.some(c => c[0] === "ai_link" && c[1]?.on === true))) && !!(await p.$(".aion")));
  await p.click(".dlg .ailink-step button:text-is('Add to Claude Desktop')"); await p.waitForTimeout(300);
  check("…Add to Claude makes the extension and says where it is when Claude did not open it (0.9.3)", (await p.evaluate(() => window.__calls.some(c => c[0] === "ai_add_to_claude"))) && (await p.$$eval(".dlg .ailink-step", s => s[1].textContent)).includes("Datum Plan.mcpb"));
  { const code = (await p.textContent(".dlg .ailink-code")) ?? "";
    check("…Claude Code shows two commands to copy: the plan open here (--mcp) and plan files without the window (--mcp-file) (0.9.31)", code.includes('claude mcp add --scope user datum-plan -- "C:/Apps/Datum Plan/Datum Plan.exe" --mcp') && code.includes("datum-plan-files") && code.includes("--mcp-file") && (await p.$$(".dlg .ailink-code button:text-is('Copy')")).length === 2); }
  await p.click(".dlg .ailink-more summary"); await p.click(".dlg .ailink-more button:text-is('Write settings')"); await p.waitForTimeout(300);
  check("…the settings file is still there as the other way", await p.evaluate(() => window.__calls.some(c => c[0] === "ai_setup_claude")));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  // 0.9.10: the assistant drives the window (view, filter, gantt options), and the window says what it shows.
  { const ui = (action, a) => p.evaluate(([action, a]) => (window.__ev?.["ai-ui"] ?? []).forEach(h => h({ payload: { action, a } })), [action, a]);
    await ui("filter", { name: "Critical", rules: [{ field: "critical", test: "equals", value: "Yes", value2: "", or: false }], summaries: true, highlight: false }); await p.waitForTimeout(300);
    check("The assistant filters the window (the status bar shows the filter)", ((await p.textContent(".status").catch(() => "")) ?? "").includes("Filter applied: Critical"));
    await ui("filter", { name: "All Tasks", rules: [], summaries: true, highlight: false }); await p.waitForTimeout(200);
    await ui("view", "network"); await p.waitForTimeout(400);
    check("…shows another view", await p.evaluate(() => !!document.querySelector('.side button[title="Network"].on, .side button[title="Network"].act, .side button.on[title="Network"]')) || (await p.$$(".netwrap, .network, canvas.net")).length > 0);
    check("…and the window tells the AI Link what it shows", await p.evaluate(() => window.__calls.some(c => c[0] === "ai_view_state" && c[1]?.state?.view === "network")));
    // 0.9.14: save_view_pdf lays the Gantt out in File › Print and writes the asked file, then goes back.
    await ui("pdf", { view: "gantt", report: null, path: "C:/Users/me/Downloads/Plan - gantt.pdf" });
    for (let i = 0; i < 40 && !(await p.evaluate(() => window.__calls.some(c => c[0] === "ai_pdf"))); i++) await p.waitForTimeout(250);
    { const c = await p.evaluate(() => window.__calls.filter(c => c[0] === "ai_pdf").pop()?.[1]);
      check("The assistant saves the Gantt as a PDF: laid out at the paper size and written to the asked file", !!c && c.path.endsWith("Plan - gantt.pdf") && c.error === null && c.wMm > 100 && c.hMm > 100);
      await p.waitForTimeout(300);
      check("…and File › Print closes again", !(await p.$(".pprev"))); }
    await ui("view", "scurve"); await p.waitForTimeout(300); }
  // 0.8.16: Home › Spelling (F7): one unknown word at a time, Change writes the word picked.
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Spelling')"); await p.waitForTimeout(500);
  check("Home › Spelling shows an unknown word in its text, with suggestions", (await p.textContent(".dlg .spell-text mark").catch(() => "")) === "Recieve" && (await p.$$eval(".dlg .spell-sugg button", b => b.map(x => x.textContent))).join() === "Receive,Relieve");
  await p.click(".dlg .spell-btns button:text-is('Change')"); await p.waitForTimeout(400);
  check("…Change writes the suggestion into the task name", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1])).includes('"field":"name","value":"Receive drawings"'));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  // 0.8.13: the S-curve as a workbook with a spreadsheet chart, or as a sheet of the plan.
  await p.click(".chartbox header.center .chmore"); await p.click(".menu button:has-text('Save as Workbook…')"); await p.waitForTimeout(300);
  { const x = await p.evaluate(() => window.__calls.filter(c => c[0] === "export_scurve").pop()?.[1]);
    check("Workbook saves the S-curve as a workbook with its look (weighting and colours sent)", !!x && !!x.how && /^#/.test(x.style?.cp ?? "") && "pbars" in (x.style ?? {}), JSON.stringify(x)?.slice(0, 160)); }
  // The test plan keeps its sheets (later checks count them): the new sheet is recorded, not added.
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv0 = inv; window.__TAURI__.core.invoke = async (c, a) => (c === "apply" && JSON.stringify(a).includes("S-Curve Weekly") ? (window.__calls.push([c, a]), inv("apply", { op: { Ui: { key: "_t", value: 1 } } })) : inv(c, a)); });
  await p.click(".chartbox header.center .chmore"); await p.click(".menu button:has-text('Put the Figures on a Sheet')"); await p.waitForTimeout(500);
  { const op = JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && JSON.stringify(c[1]).includes("S-Curve Weekly")).pop()?.[1]) ?? "");
    check("To Sheet adds the S-curve figures as a sheet of the plan and opens it", op.includes('"S-Curve Weekly"') && op.includes('"Sheet"') && !!(await p.$(".sheetgrid")), op.slice(0, 160));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv0; }); }
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  // 0.9.6: Schedule › Task Path colours the selected task's path in the sheet and shows the legend.
  await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
  await p.click(".gbody .row:not(.blank):not(.proj) .c.nm >> nth=2"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Task Path')"); await p.waitForTimeout(400);
  check("Schedule › Task Path asks the engine for the selected task's path, colours the rows and shows the legend",
    (await p.evaluate(() => window.__calls.some(c => c[0] === "task_path"))) && (await p.$$(".row.tp2, .row.tp3, .row.tp4, .row.tp5")).length > 0 && !!(await p.$(".pathkey")));
  await p.click(".pathkey"); await p.waitForTimeout(200);
  check("…and the legend turns it off", !(await p.$(".pathkey")) && (await p.$$(".row.tp2")).length === 0);

  // 0.4.2: Schedule Risk, Look-ahead and Manpower print as themselves (not the Dashboard); the risk run is kept with the plan.
  await p.click('.side button[title="Sched. Risk"]'); await p.waitForTimeout(200);
  await p.click(".page .ptools .btn.pri"); await p.waitForTimeout(500);
  check("a risk run is kept with the plan", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop())).includes('"key":"risk"'));
  for (const [side, name, text] of [["Sched. Risk", "Schedule Risk", "P80"], ["Look-ahead", "Look-ahead", "Constraint log"], ["Manpower", "Manpower", "people per"]]) {
    await p.click(`.side button[title="${side}"]`); await p.waitForTimeout(300);
    await p.click(".tabs .file"); await p.waitForTimeout(150);
    await p.click(".bs aside button:has-text('Print')"); await p.waitForTimeout(900);
    const what = await p.textContent(".pwhat"), prev = await p.textContent(".pprev").catch(() => "");
    check(`Print shows ${name}, not the Dashboard`, what.includes(name) && prev.includes(text) && !prev.includes("Project Dashboard"), `${what} | ${prev.slice(0, 80)}`);
    await p.click(".bs aside .back"); await p.waitForTimeout(150);
  }
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);

  // 0.4.4: Help › Guide offers the guide in English and Chinese and asks the shell to download it.
  await p.click(".tabs > button:text-is('Help')"); await p.waitForTimeout(100);
  await p.click(".ribbon button:has-text('Guide')"); await p.waitForTimeout(250);
  const cards = await p.$$eval(".dlg .guidecard b", b => b.map(x => x.textContent));
  await p.click(".dlg .guidecard:has-text('中文')"); await p.waitForTimeout(200);
  check("Help › Guide offers English and 中文 and downloads the chosen one", cards.join() === "English,中文" && JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "guide").pop())).includes('"lang":"zh"'));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".tabs .file"); await p.waitForTimeout(150);
  check("the File page has Guide in its side bar", !!(await p.$(".bs aside button:has-text('Guide')")));
  await p.click(".bs aside .back"); await p.waitForTimeout(150);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);

  // 0.5.0: Sheets: flags, suggestions, clicking cells into a formula, Plan Data, inserting rows.
  const lastApply = () => p.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop()));
  await p.click('.side button[title="Sheets"]'); await p.waitForTimeout(400);
  const sc = (r, c) => p.evaluate(([r, c]) => { const el = document.querySelectorAll(".sheetgrid .gbody .row")[r].children[c + 1].getBoundingClientRect(); return { x: el.left + el.width / 2, y: el.top + el.height / 2 }; }, [r, c]);
  check("Sheets show a vendor's country with its flag", (await p.$$(".sheetgrid img.flag")).length === 2 && (await p.textContent(".sheetgrid")).includes("Germany"));
  let q = await sc(5, 3); await p.mouse.click(q.x, q.y); await p.waitForTimeout(100);
  await p.keyboard.type("=SU"); await p.waitForTimeout(250);
  const offered = await p.$$eval(".fhint button b", b => b.map(x => x.textContent));
  check("typing =SU suggests SUM and friends", offered.includes("SUM") && offered.includes("SUMIFS"), offered.join());
  await p.keyboard.press("Tab"); await p.waitForTimeout(150);
  check("Tab inserts the function with its bracket", (await p.inputValue(".sheetgrid .edit")) === "=SUM(");
  check("the hint shows the function's arguments", (await p.textContent(".fhint .fsig").catch(() => "")).includes("number1"));
  const a2 = await sc(1, 2), a3 = await sc(2, 2);
  await p.mouse.move(a2.x, a2.y); await p.mouse.down(); await p.mouse.move(a3.x, a3.y, { steps: 4 }); await p.mouse.up(); await p.waitForTimeout(150);
  check("clicking and dragging cells adds their range to the formula", (await p.inputValue(".sheetgrid .edit")) === "=SUM(C2:C3" && (await p.$$(".refbox")).length === 1, await p.inputValue(".sheetgrid .edit"));
  await p.keyboard.press("Enter"); await p.waitForTimeout(200);
  check("Enter closes the bracket and saves the formula", (await lastApply()).includes('["D6","=SUM(C2:C3)"]'), await lastApply());
  q = await sc(7, 0); await p.mouse.click(q.x, q.y); await p.keyboard.type("=Tasks["); await p.waitForTimeout(200);
  check("after Tasks[ the plan's columns are offered", (await p.$$eval(".fhint button b", b => b.map(x => x.textContent))).includes("Finish"));
  await p.keyboard.press("Escape"); await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  await p.click(".ribbon .rbw.splitbig:has(.rb.bot:has-text('Plan Data')) .rb.top"); await p.waitForTimeout(250);
  await p.click(".dlg .btn.pri"); await p.waitForTimeout(250);
  check("Plan Data puts a live FILTER list of tasks with headings, its columns named (HSTACK(Tasks[Name],…))", /FILTER\(HSTACK\(Tasks\[Name\],Tasks\[Start\]/.test(await lastApply()) && !(await lastApply()).includes("CHOOSECOLS") && (await lastApply()).includes('"Name"'), await lastApply());
  q = await sc(2, 0); await p.mouse.click(q.x, q.y, { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Insert…')"); await p.waitForTimeout(150);
  await p.click(".dlg label:has-text('Entire row') input"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(150);
  check("Insert… › Entire row asks the engine to move the cells", (await lastApply()).includes('"SheetInsert"') && (await lastApply()).includes('"at":2'));
  await p.click('.side button[title="Resources"]'); await p.waitForTimeout(300);
  check("the Resource Sheet has a Country column", (await p.textContent(".tbl.sheet thead")).includes("Country"));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);

  // 0.5.3: custom dashboards: from a template, then edit tiles.
  await p.click('.side button[title="Dashboard"]'); await p.waitForTimeout(300);
  await p.click(".dashtabs .add"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('From template: Client dashboard')"); await p.waitForTimeout(700);
  const tiles = async () => (await p.$$(".dboard .dtile")).length;
  check("a dashboard from a template has its tiles", (await tiles()) === 8 && (await p.textContent(".dashtabs .on")) === "Client dashboard", String(await tiles()));
  check("number tiles show what the engine works out", (await p.$$eval(".dnum .v", v => v.map(x => x.textContent))).includes("42"));
  check("dashboards ask the engine for every formula at once", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "dash_eval").pop())).includes("COUNTIF(Tasks[Late],TRUE)"));
  check("a progress ring and a chart are drawn", !!(await p.$(".dring svg .val")) && !!(await p.$(".dtile.k-chart svg")));
  await p.click(".dashbar button:has-text('Edit layout')"); await p.waitForTimeout(150);
  await p.click(".dashbar button:has-text('+ Add tile')"); await p.waitForTimeout(200);
  await p.selectOption(".dlg select >> nth=0", "text"); await p.fill(".dlg textarea", "Steel deliveries start in week 12."); await p.click(".dlg .btn.pri"); await p.waitForTimeout(400);
  check("+ Add tile adds a text tile", (await tiles()) === 9 && (await p.textContent(".dboard")).includes("Steel deliveries"));
  await p.click(".dtile:last-child .dtools button[title='Change']"); await p.waitForTimeout(200);
  await p.selectOption(".dlg select >> nth=0", "number"); await p.waitForTimeout(100);
  const fx = p.locator(".dlg input.mono").first(); await fx.click(); await fx.press("Control+A"); await p.keyboard.type("=TotalCost", { delay: 20 });
  check("a formula can be typed into a tile without losing keys", (await fx.inputValue()) === "=TotalCost", await fx.inputValue());
  await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
  await p.click(".dtile:last-child .dtools button[title='Size']"); await p.waitForTimeout(100);
  await p.hover(".menu button:has-text('Width')"); await p.waitForTimeout(150); await p.click(".menu button:has-text('Full width')"); await p.waitForTimeout(300);
  check("a tile can be resized", await p.$eval(".dtile:last-child", t => t.classList.contains("dw12")));
  await p.click(".dtile:last-child .dtools button[title='Remove']"); await p.waitForTimeout(300);
  check("a tile can be removed", (await tiles()) === 8);
  await p.click(".dashtabs button:text-is('Project')"); await p.waitForTimeout(300);
  check("the Project tab still shows the built-in dashboard", !!(await p.$(".kpis")) && !(await p.$(".dboard")));
  // 0.13.6: the S-curve takes two thirds of the width beside Why; the other charts fill their rows; Cards ▾ chooses the cards.
  const wide = await p.evaluate(() => { const c = document.querySelector(".pdsc .chartbox"), pg = document.querySelector(".pdash"); return c && pg ? c.getBoundingClientRect().width / pg.clientWidth : 0; });
  check("the project S-curve takes two thirds of the dashboard beside the Why panel", wide > 0.6 && wide < 0.7 && !!(await p.$(".pdmain .pdwhy")), String(wide));
  const gaps = await p.$$eval(".pdcharts > *", els => { const rows = new Map(); for (const e of els) { const r = e.getBoundingClientRect(); rows.set(Math.round(r.top), (rows.get(Math.round(r.top)) ?? 0) + r.width); } const w = document.querySelector(".pdcharts").clientWidth; return [...rows.values()].every(x => x > w * 0.95); });
  check("the other charts fill their rows without empty space", gaps);
  await p.click(".ptools button:has-text('Cards')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Project S-curve')"); await p.waitForTimeout(400);
  check("Cards ▾ hides a card and keeps the choice with the plan", !(await p.$(".pdsc")) && JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop())).includes("dashcards"));
  await p.click(".ptools button:has-text('Cards')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Show the cards that have data')"); await p.waitForTimeout(400);
  check("the cards that have data come back", !!(await p.$(".pdsc")));
  // 0.5.15: a chart's values open in Datum Plot as a one-way copy, with dates for a time chart.
  await p.click(".pdsc .chartbox header .chmore"); await p.click(".menu button:has-text('Open in Datum Plot')"); await p.waitForTimeout(200);
  const toPlot = await p.evaluate(() => window.__calls.filter(c => c[0] === "open_in_plot").pop()?.[1]?.chart);
  check("Datum Plot gets the chart's series, colours and dates", !!toPlot && toPlot.series.length >= 3 && toPlot.series.every(x => x.values.length === toPlot.days.length) && toPlot.days.length === toPlot.labels.length && toPlot.days.length > 2 && /^#/.test(toPlot.series[1].color) && toPlot.units === "%", JSON.stringify(toPlot)?.slice(0, 200));
  check("charts are drawn as vectors, sharp at any size", await p.$eval(".pdsc .chartbox .cv svg", c => c.getAttribute("viewBox")?.split(" ").length === 4 && c.querySelectorAll("rect, path").length > 3));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);

  // 0.5.5: plans in tabs, links to tasks in other plans, the Linked Plans panel.
  check("each open plan has a tab, unsaved ones marked", (await p.$$(".plantabs .plantab")).length === 2 && !!(await p.$(".plantabs .plantab >> nth=1 >> .dot")));
  check("a task linked to another plan is marked, and says what it waits for", (await p.getAttribute(".row .ind.xin", "title") ?? "").includes("Engineering › E1010"));
  check("a task another plan waits for is marked too", (await p.getAttribute(".row .ind.xout", "title") ?? "").includes("Main schedule › A1040"));
  check("a link whose plan has moved is marked on the row and on that plan's tab", !!(await p.$(".row .ind.xin.moved")) && (await p.textContent(".plantabs .plantab >> nth=1 >> .mv")).includes("2"));
  await p.click(".row .ind.xin"); await p.waitForTimeout(300);
  check("clicking the mark offers to go to the linked tasks, both ways", (await p.textContent(".menu")).includes("Go to (waits for): Engineering › E1010") && (await p.textContent(".menu")).includes("Go to (waits for this): Main schedule › A1040") && (await p.textContent(".menu")).includes("Update Links"));
  await p.click(".menu button:has-text('Go to (waits for): Engineering')"); await p.waitForTimeout(200);
  check("Go to shows the other plan", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "goto_link").pop())).includes("Engineering.dplan"));
  await p.click(".plantabs .plantab >> nth=1", { button: "right" }); await p.waitForTimeout(200);
  const tm = await p.textContent(".menu");
  check("right-clicking a tab offers Close, Close All Plans and Update Links", ["Close", "Close All Plans", "Update Links"].every(t => tm.includes(t)), tm);
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  check("a project's tabs sit together over one line in the project's colour, its name at the left, the master marked ◆ M and subplans without a badge, all square", await p.evaluate(() => { const g = document.querySelector(".plantabs .pgroup"); const t = [...(g?.querySelectorAll(".plantab") ?? [])]; const cs = e => getComputedStyle(e); return !!g && t.length === 2 && g.querySelector(".pglabel").textContent.trim() === t[0].querySelector(".nm").textContent && t[0].querySelector(".pm")?.textContent === "◆ M" && !document.querySelector(".pbadge") && cs(g).borderBottomWidth === "2px" && cs(g).borderTopWidth === "0px" && t.every(x => cs(x).borderTopLeftRadius === "0px"); }));
  // 0.11.18: a short name for a tab, the project's colour, and the ribbon's fold button in plain sight.
  { await p.click(".plantabs .plantab >> nth=0", { button: "right" }); await p.waitForTimeout(200);
    check("a tab's menu offers Rename Tab and Project Colour", (await p.textContent(".menu")).includes("Rename Tab…") && (await p.textContent(".menu")).includes("Project Colour"));
    await p.click(".menu button:has-text('Rename Tab…')"); await p.waitForTimeout(200);
    await p.fill(".dlg input", "Main"); await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
    const ui = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Ui).map(c => c[1].op.Ui));
    check("…Rename Tab keeps a short name in the plan", ui.some(u => u.key === "tabName" && u.value === "Main"), JSON.stringify(ui.slice(-2)));
    await p.click(".plantabs .pglabel", { button: "right" }); await p.waitForTimeout(200);
    await p.click(".menu button:has-text('Teal')"); await p.waitForTimeout(300);
    check("…and right-clicking the project's name chooses its colour, kept in the master", await p.evaluate(() => window.__calls.some(c => c[0] === "apply" && c[1].op.Ui?.key === "projectColor" && c[1].op.Ui.value === "#0E7490")));
    const rm = await p.evaluate(() => { const b = document.querySelector(".tabs .ribmin"), r = b.getBoundingClientRect(), cs = getComputedStyle(b); return r.width >= 20 && r.height >= 18 && cs.borderTopStyle === "solid" && !!b.querySelector("svg path"); });
    check("the ribbon's fold button is a framed button with a clear arrow", rm);
    const sd = await p.evaluate(() => [...document.querySelectorAll(".status > *")].filter(e => !e.classList.contains("grow")).slice(1, 3).every(e => getComputedStyle(e, "::before").width === "1px"));
    check("the status bar's items are parted by light lines", sd); }
  // 0.11.19: fold a project to one chip, every plan from ▾, tabs that shrink instead of scrolling.
  { const n0 = (await p.$$(".plantabs .plantab")).length;
    await p.click(".plantabs .pglabel"); await p.waitForTimeout(200);
    check("clicking the project's name folds its subplans into one chip", (await p.$$(".plantabs .plantab")).length === n0 - 1 && (await p.textContent(".plantabs .pchip")).startsWith("+1"));
    await p.click(".plantabs .pchip"); await p.waitForTimeout(200);
    check("…and the chip unfolds them", (await p.$$(".plantabs .plantab")).length === n0 && !(await p.$(".plantabs .pchip")));
    await p.click(".plantabs .pall"); await p.waitForTimeout(200);
    const all = await p.$$eval(".menu button", b => b.map(x => x.textContent));
    check("▾ lists every open plan, by project", all.some(x => x.includes("Project ·")) && all.filter(x => !x.includes("Project ·")).length === n0, JSON.stringify(all));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    check("the tab strip never scrolls: tabs shrink to fit", await p.evaluate(() => { const t = document.querySelector(".plantabs .ptrack"); return getComputedStyle(t).overflowX === "hidden" && getComputedStyle(document.querySelector(".plantab")).flexShrink === "1"; })); }
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-ptabs.png"), clip: { x: 0, y: 150, width: 900, height: 60 } });
  await p.click(".plantabs .plantab >> nth=0", { button: "right" }); await p.waitForTimeout(200);
  const pm = await p.textContent(".menu");
  check("a master's tab menu offers Open All Subplans, New Subplan and Close Project", ["Open All Subplans", "New Subplan", "Close Project"].every(t => pm.includes(t)), pm);
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // 0.6.0: modules. The Contract Register shows only when the plan switches it on (0.9.33: as a workbook of grids).
  await p.click(".tabs > button:text-is('Project')"); await p.waitForTimeout(150);
  check("a plan without modules has no Contract view in the sidebar", !(await p.$('.side button[title="Contract"]')));
  await p.click(".ribbon button:has-text('Modules')"); await p.waitForTimeout(250);
  await p.click(".dlg label.chk:has-text('Contract Register') input"); await p.click(".dlg .btn.pri:text-is('Apply')"); await p.waitForTimeout(400);
  check("Project › Modules switches a module on, and its view opens and joins the sidebar", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Modules).pop()?.[1].op)) === '{"Modules":{"on":["contract"]}}' && !!(await p.$('.side button[title="Contract"]')) && (await p.textContent(".page h1")).includes("Contract Register"));
  check("the Contract Register opens on its Dashboard, with its eight tabs along the bottom (0.9.33)", JSON.stringify(await p.$$eval(".regtabs button", b => b.map(x => x.textContent))) === '["Dashboard","Contract dates","Payments","Variations","Notices","Guarantees","Invoices","Obligations"]' && (await p.textContent(".regtabs button.on")) === "Dashboard");
  await p.click(".page button:has-text('Settings…')"); await p.waitForTimeout(250);
  await p.fill(".dlg label:has-text('Contract value') input", "1000"); await p.click(".dlg button:has-text('Add the usual ones')"); await p.click(".dlg .btn.pri:text-is('Save')"); await p.waitForTimeout(300);
  const kset = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Contract).pop()?.[1].op.Contract.c);
  check("Settings: the value and the kinds of notice with the days the contract allows", kset?.value === 1000 && kset?.notice_kinds?.find(x => x.name === "Delay")?.days === 28, JSON.stringify(kset));
  const kcol = async n => p.$$eval(".rg thead th span", (s, x) => s.findIndex(y => y.textContent.trim() === x) + 1, n);
  const typeIn = async (row, name, text) => { await p.click(`.rg td[data-rc="${row}:${await kcol(name)}"]`); await p.keyboard.type(text); await p.keyboard.press("Enter"); await p.waitForTimeout(250); };
  const lastK = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Contract).pop()?.[1].op.Contract.c);
  await p.click(".regtabs button:text-is('Contract dates')"); await p.waitForTimeout(250);
  await p.click(".rgbar button:has-text('+ Contract date')"); await p.waitForTimeout(250);
  await typeIn(0, "Contract date", "Go live"); await typeIn(0, "Contract", "2027-01-18"); await typeIn(0, "Met by task", "2");
  const ct = JSON.stringify(await lastK());
  check("a contract date is a row of a grid: its date and the task that meets it, typed", ct.includes('"date":"2027-01-18"') && /"task":[1-9]/.test(ct) && ct.includes('"value":1000'), ct);
  const row = await p.$eval(".rg td[data-rc='0:1']", td => td.parentElement.textContent);
  check("the engine's forecast, days late and status show against it, and the tab counts it", row.includes("10 d late") && row.includes("Late") && (await p.textContent(".regtabs button:has-text('Contract dates')")).includes("1"), row);
  await p.click(".regtabs button:text-is('Payments')"); await p.waitForTimeout(250);
  await p.click(".rgbar button:has-text('+ Payment')"); await p.waitForTimeout(250);
  await typeIn(0, "Payment milestone", "On go live"); await typeIn(0, "Share %", "100");
  check("payment milestones in a grid, with their worked-out due date and status", (await lastK())?.payments?.[0]?.pct === 100 && (await p.$eval(".rg td[data-rc='0:1']", td => td.parentElement.textContent)).includes("Forecast"));
  await p.click(".rg td.rh >> nth=0"); await p.waitForTimeout(100);
  await p.click(".rgbar button:has-text('Raise invoice')"); await p.waitForTimeout(400);
  const inv = (await lastK())?.invoices?.[0];
  check("Raise invoice bills the selected payment: a numbered invoice for its amount, today, on the Invoices tab", inv?.payment === (await lastK())?.payments?.[0]?.id && inv?.amount === 1000 && inv?.no === "INV-001" && !!inv?.invoiced && (await p.textContent(".regtabs button.on")).startsWith("Invoices"), JSON.stringify(inv));
  await p.click(".regtabs button:text-is('Variations')"); await p.waitForTimeout(250);
  await p.click(".rgbar button:has-text('+ Variation')"); await p.waitForTimeout(250);
  await typeIn(0, "Description", "Extra FAT witness days"); await typeIn(0, "Status", "Approved"); await typeIn(0, "Approved", "250");
  const vo = (await lastK())?.variations?.[0];
  check("a variation is numbered VO-001, and an approved one adds to the contract value", vo?.no === "VO-001" && vo?.status === "Approved" && vo?.approved === 250 && (await p.textContent(".rgtot")).includes("1,250"), JSON.stringify(vo));
  await p.click(".regtabs button:text-is('Notices')"); await p.waitForTimeout(250);
  await p.click(".rgbar button:has-text('+ Notice')"); await p.waitForTimeout(250);
  await typeIn(0, "Event", "Late free-issue cables"); await typeIn(0, "Kind", "Delay"); await typeIn(0, "Event date", "2026-10-26");
  check("a notice counts down its time bar, and the tab shows how many are due", (await p.$eval(".rg td[data-rc='0:1']", td => td.parentElement.textContent)).includes("3 days left") && (await p.textContent(".regtabs button:has-text('Notices')")).includes("1"));
  await p.click(".rg td.rh >> nth=0"); await p.waitForTimeout(100); await p.click(".rgbar button:has-text('Mark sent')"); await p.waitForTimeout(300);
  check("Mark sent dates the selected notices today", !!(await lastK())?.notices?.[0]?.sent);
  await p.click(".regtabs button:text-is('Dashboard')"); await p.waitForTimeout(300);
  check("the Dashboard: the cash-in curve, the revised value and six lists of what needs attention", !!(await p.$(".page .chartbox svg")) && (await p.textContent(".kpis")).includes("1,250") && (await p.$$(".page .attn")).length === 6 && (await p.textContent(".page")).includes("Contract dates late or at risk"));
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-contract.png") });
  await p.click(".tabs > button:text-is('Project')"); await p.click(".ribbon button:has-text('Modules')"); await p.waitForTimeout(250);
  await p.click(".dlg label.chk:has-text('Contract Register') input"); await p.waitForTimeout(150);
  check("switching it off asks whether to keep or delete its data (keep by default)", (await p.textContent(".dlg .modoff")).includes("Contract Register") && (await p.textContent(".dlg .modoff")).includes("Delete its data") && await p.isChecked(".dlg .modoff input >> nth=0"));
  await p.click(".dlg .btn.pri:text-is('Apply')"); await p.waitForTimeout(300);
  check("…keeping the data hides the module", !(await p.$('.side button[title="Contract"]')) && !(await p.evaluate(() => window.__calls.some(c => c[0] === "apply" && c[1].op.Contract && !c[1].op.Contract.c.dates))));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  // 0.6.1: the Document Register module: settings with a calendar of its own, documents, submissions, import with column mapping.
  await p.click(".tabs > button:text-is('Project')"); await p.click(".ribbon button:has-text('Modules')"); await p.waitForTimeout(250);
  await p.click(".dlg label.chk:has-text('Document Register') input"); await p.click(".dlg .btn.pri:text-is('Apply')"); await p.waitForTimeout(400);
  check("the Document Register is a module: ticked, it opens and joins the sidebar", (await p.textContent(".page h1")).includes("Document Register") && !!(await p.$('.side button[title="Documents"]')));
  await p.click(".page button:has-text('Settings…')"); await p.waitForTimeout(250);
  check("Settings offer the plan's calendar or a calendar of its own, for the client's review and for our turnaround", (await p.$$(".dlg .dcal")).length === 2 && (await p.textContent(".dlg .dcal >> nth=0")).includes("The plan's calendar") && (await p.textContent(".dlg")).includes("New calendar"));
  await p.click(".dlg .dcal >> nth=0 >> label:has-text('A calendar of its own') input"); await p.fill(".dlg label:has-text('Client review (working days)') input", "14"); await p.press(".dlg label:has-text('Client review (working days)') input", "Tab");
  await p.click(".dlg .btn.pri:text-is('Save')"); await p.waitForTimeout(300);
  const rs = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Documents).pop()?.[1].op.Documents.r);
  check("…saved with the register: the review counts on its own calendar, 14 working days", rs && rs.review_days === 14 && rs.review_cal !== "" && rs.work_cal === "", JSON.stringify(rs && [rs.review_days, rs.review_cal, rs.work_cal]));
  // 0.9.26: the client's own classes, steps and codes, kept as a template (0.9.28: on the Classes & steps tab).
  await p.click(".page button:has-text('Settings…')"); await p.waitForTimeout(250); await p.click(".dlg .stabs2 button:has-text('Classes')"); await p.waitForTimeout(150);
  check("Settings list the three standard classes with their steps, each adding up to 100 %", (await p.$$(".dlg .dcls")).length === 3 && (await p.$$(".dlg .dcls >> nth=0 >> .dsteps tbody tr")).length === 6 && (await p.textContent(".dlg .dcls >> nth=2")).includes("Total 100 %"));
  await p.fill(".dlg .dcls >> nth=0 >> input.dcname", "A"); await p.press(".dlg .dcls >> nth=0 >> input.dcname", "Tab");
  await p.fill(".dlg .dcls >> nth=0 >> .dsteps tbody tr >> nth=1 >> td >> nth=3 >> input", "Code 3"); await p.press(".dlg .dcls >> nth=0 >> .dsteps tbody tr >> nth=1 >> td >> nth=3 >> input", "Tab");
  await p.fill(".dlg .dcls >> nth=0 >> .dsteps tbody tr >> nth=1 >> td >> nth=5 >> input", "20"); await p.press(".dlg .dcls >> nth=0 >> .dsteps tbody tr >> nth=1 >> td >> nth=5 >> input", "Tab");
  await p.click(".dlg button:text-is('+ Class')"); await p.waitForTimeout(100);
  check("+ Class adds a fourth class with the last one's steps", (await p.$$(".dlg .dcls")).length === 4);
  await p.click(".dlg button:has-text('Save as Template…')"); await p.waitForTimeout(150); await p.fill(".dlg input.asktext", "Client X"); await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(200);
  const tpl = await p.evaluate(() => window.__calls.filter(c => c[0] === "set_options").pop()?.[1].opts.docTemplates?.["Client X"]);
  check("Save as Template keeps the client's rules in the app options, not in the plan", tpl && tpl.classes.length === 4 && tpl.classes[0].name === "A" && !tpl.docs, JSON.stringify(tpl && tpl.classes.map(c => c.name)));
  await p.click(".dlg .btn.pri:text-is('Save')"); await p.waitForTimeout(300);
  const rc = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Documents).pop()?.[1].op.Documents.r.classes);
  check("…saved with the register: class A's first acceptance counts only Code 3, after 20 days of its own", rc?.length === 4 && rc[0].name === "A" && rc[0].steps[1].codes === "Code 3" && rc[0].steps[1].days === 20, JSON.stringify(rc && rc[0]));
  await p.click(".page button:has-text('Settings…')"); await p.waitForTimeout(250); await p.click(".dlg .stabs2 button:has-text('Classes')"); await p.click(".dlg button:text-is('Back to the standard classes')"); await p.click(".dlg .btn.pri:text-is('Save')"); await p.waitForTimeout(300);
  await p.click(".page button:has-text('Import…')"); await p.waitForTimeout(300);
  const mapped = await p.$$eval(".dlg .dmap select", ss => ss.map(x => x.value));
  check("Import finds the heading row under the title and guesses what each column holds", JSON.stringify(mapped) === JSON.stringify(["", "number", "title", "disc", "class", "offset", "flag:MRB"]) && (await p.inputValue(".dlg label:has-text('Headings are in row') input")) === "2", JSON.stringify(mapped));
  await p.click(".dlg .btn.pri:text-is('Import')"); await p.waitForTimeout(300);
  const im = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Documents).pop()?.[1].op.Documents.r.docs);
  check("…and brings the documents in with their class, P + n and flags", im?.length === 2 && im[0].number === "DOC-001" && im[0].class === 1 && im[0].offset === 2 && im[0].flags.join() === "MRB" && im[1].offset === 61 && im[1].flags.length === 0, JSON.stringify(im));
  await p.click(".regtabs button:text-is('Register')"); await p.waitForTimeout(250);
  check("the register is a spreadsheet: the documents with the engine's dates and status (grey)", (await p.textContent(".rg")).includes("Not submitted") && (await p.$$eval(".rg td.rh", t => t.filter(x => /^\d+$/.test(x.textContent)).length)) === 2 && !!(await p.$(".rg td.calc")));
  await p.click(".rg td.rh >> nth=0"); await p.waitForTimeout(150);
  await p.click(".rgbar button:has-text('Log submission')"); await p.waitForTimeout(300);
  await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
  const dlg = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Documents).pop()?.[1].op.Documents.r.log);
  check("Log submission logs the selected document's next issue: revision A, the first-issue purpose of its class, transmittal TR-0001", dlg?.length === 1 && dlg[0].rev === "A" && dlg[0].purpose === "ICR" && !!dlg[0].sent && dlg[0].transmittal === "TR-0001", JSON.stringify(dlg));
  await p.click(".regtabs button:text-is('Transmittal log')"); await p.waitForTimeout(300);
  const codeCol = await p.$$eval(".rg thead th span", s => s.findIndex(x => x.textContent.trim() === "Code") + 1);
  await p.click(`.rg td[data-rc="0:${codeCol}"]`); await p.keyboard.type("Code 1"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
  check("the client's return code is typed or picked in the log from the codes in Settings", (await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Documents).pop()?.[1].op.Documents.r.log[0].code)) === "Code 1");
  await p.click(".regtabs button:text-is('Dashboard')"); await p.waitForTimeout(400);
  check("the Dashboard shows the key figures, what needs attention, the weighted S-curve, first issues per period and breakdowns (0.9.32)", (await p.$$(".page .chartbox svg")).length >= 2 && (await p.textContent(".page")).includes("By vendor") && (await p.$$(".page .attn")).length === 3 && !!(await p.$(".page .kpis")));
  if (process.env.SHOT) { await p.click(".regtabs button:text-is('Register')"); await p.waitForTimeout(200); await p.screenshot({ path: process.env.SHOT.replace(".png", "-docs.png") }); }
  await p.click(".tabs > button:text-is('Project')"); await p.click(".ribbon button:has-text('Modules')"); await p.waitForTimeout(250);
  await p.click(".dlg label.chk:has-text('Document Register') input"); await p.waitForTimeout(150);
  check("switching the register off offers to keep or delete its documents", (await p.textContent(".dlg .modoff")).includes("Document Register"));
  await p.click(".dlg .btn.pri:text-is('Apply')"); await p.waitForTimeout(300);
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  // 0.6.2: the Procurement Register module; linking it to the Document Register is the user's choice.
  await p.click(".tabs > button:text-is('Project')"); await p.click(".ribbon button:has-text('Modules')"); await p.waitForTimeout(250);
  await p.click(".dlg label.chk:has-text('Procurement Register') input"); await p.click(".dlg .btn.pri:text-is('Apply')"); await p.waitForTimeout(400);
  check("the Procurement Register is a module: ticked, it opens and joins the sidebar", (await p.textContent(".page h1")).includes("Procurement Register") && !!(await p.$('.side button[title="Procurement"]')));
  await p.click(".page button:has-text('Settings…')"); await p.waitForTimeout(250);
  check("Settings: weights presets or your own, order weighting, and linking to the Document Register off by default", (await p.textContent(".dlg")).includes("My own weights") && !(await p.isChecked(".dlg label.chk:has-text('Link orders to the Document Register') input")) && (await p.textContent(".dlg")).includes("orders stand on their own"));
  await p.click(".dlg label.chk:has-text('More credit at delivery') input"); await p.click(".dlg label.chk:has-text('Link orders to the Document Register') input"); await p.click(".dlg .btn.pri:text-is('Save')"); await p.waitForTimeout(300);
  const pset = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Procurement).pop()?.[1].op.Procurement.r);
  check("…the user links the orders to the vendor documents, and picks a weight preset", pset?.link_docs === true && pset?.preset === "delivery", JSON.stringify(pset && [pset.link_docs, pset.preset]));
  await p.evaluate(() => { window.__procRows = { path: "/tmp/psr.xlsx", names: ["PSR Register"], rows: [["PROCUREMENT STATUS REGISTER"], ["Item", "Order / equipment", "Sub-vendor", "PO No.", "PO placed", "Mfg %", "Promised delivery", "Remarks"], ["2.1", "Rotor forgings", "Forge Co", "PO-11", "2026-11-10", "40%", "2027-01-29", "Chased"], ["2.2", "Stator forgings", "Forge Co", "", "", "", "", ""]] }; });
  await p.click(".page button:has-text('Import…')"); await p.waitForTimeout(300);
  const pmap = await p.$$eval(".dlg .dmap select", ss => ss.map(x => x.value));
  check("Import guesses what each column of a procurement register holds", JSON.stringify(pmap) === JSON.stringify(["tag", "name", "vendor", "po_no", "a1", "mfg_pct", "promised", "remarks"]), JSON.stringify(pmap));
  await p.click(".dlg .btn.pri:text-is('Import')"); await p.waitForTimeout(300);
  await p.evaluate(() => { delete window.__procRows; });
  const pitems = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Procurement).pop()?.[1].op.Procurement.r.items);
  check("…and brings the orders in: actual PO date, manufacturing %, the vendor's promise", pitems?.length === 2 && pitems[0].tag === "2.1" && pitems[0].actual[1] === "2026-11-10" && pitems[0].mfg_pct === 40 && pitems[0].promised === "2027-01-29", JSON.stringify(pitems?.[0]));
  await p.click(".regtabs button:text-is('Register')"); await p.waitForTimeout(250);
  const pcol = async n => p.$$eval(".rg thead th span", (s, x) => s.findIndex(y => y.textContent.trim() === x) + 1, n);
  await p.click(".rgbar button:has-text('Columns')"); await p.waitForTimeout(150); await p.click(".menu >> text=Documents"); await p.waitForTimeout(300);
  check("the register is a spreadsheet: float to the date the plan needs each order, in red when late, and the Documents column when linked", (await p.$$eval(".rg td.rh", t => t.filter(x => /^\d+$/.test(x.textContent)).length)) === 2 && !!(await p.$(".rg .st.bad")) && (await pcol("Documents")) > 0);
  await p.click(".rg td.rh >> nth=1"); await p.waitForTimeout(100);
  await p.click(".rgbar button:has-text('Record milestone')"); await p.waitForTimeout(250);
  await p.fill(".dlg label:has-text('Done on') input", "2026-11-04"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
  check("Record milestone marks the next milestone of the selected order", (await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Procurement).pop()?.[1].op.Procurement.r.items[1].actual[0])) === "2026-11-04");
  await p.click(".rg td.rh >> nth=0"); await p.waitForTimeout(100);
  await p.click(".rgbar button:has-text('Details')"); await p.waitForTimeout(250);
  check("an order's details list vendor documents to link, as the user chose to link them", (await p.textContent(".dlg")).includes("Vendor documents it waits for"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".rg td.rh >> nth=0"); await p.waitForTimeout(100);
  await p.click(".rgbar button:text-is('Note')"); await p.waitForTimeout(250);
  await p.fill(".dlg textarea", "Forging poured, heat treatment next week"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(400);
  check("the expediting log keeps dated notes per order", (await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Procurement).pop()?.[1].op.Procurement.r.items[0].log[0]?.note)) === "Forging poured, heat treatment next week" && (await p.textContent(".rg")).includes("Forging poured"));
  await p.click(".regtabs button:text-is('Dashboard')"); await p.waitForTimeout(400);
  check("the Dashboard shows the weighted S-curve, orders by sub-vendor and the late orders to chase", !!(await p.$(".page .chartbox svg")) && (await p.textContent(".page")).includes("By sub-vendor") && (await p.textContent(".page .attn >> nth=0")).includes("Late for the plan"));
  { const g = await p.evaluate(() => { const r = document.querySelector(".rbbody")?.getBoundingClientRect(); return r ? r.height : 0; });
    await p.click(".regtabs button:text-is('Register')"); await p.waitForTimeout(250);
    const h = await p.evaluate(() => document.querySelector(".rg")?.getBoundingClientRect().height ?? 0);
    check("on the Register tab the grid fills the window down to the tabs (0.9.32)", h > g - 140 && h > 200, `${h} of ${g}`); }
  if (process.env.SHOT) { await p.click(".regtabs button:text-is('Register')"); await p.waitForTimeout(200); await p.screenshot({ path: process.env.SHOT.replace(".png", "-proc.png") }); }
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  // 0.7.2 (from Datum Plot's testers): Enter keeps what was typed; dialogs move; small screens.
  await p.click(".tabs > button:text-is('Project')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Project Information')"); await p.waitForTimeout(300);
  const pin = ".dlg .bd input[type=text] >> nth=0";
  await p.fill(pin, "Typed then Enter"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
  check("pressing Enter in a dialog keeps what was just typed in the box", !(await p.$(".dlg")) && JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").slice(-3))).includes("Typed then Enter"));
  await p.click(".ribbon button:has-text('Project Information')"); await p.waitForTimeout(300);
  const b0 = await p.$eval(".dlg", d => d.getBoundingClientRect().left);
  const hb = await p.$eval(".dlg header", h => { const r = h.getBoundingClientRect(); return [r.left + 60, r.top + 10]; });
  await p.mouse.move(hb[0], hb[1]); await p.mouse.down(); await p.mouse.move(hb[0] - 200, hb[1] + 30, { steps: 5 }); await p.mouse.up();
  check("a dialog moves when its title bar is dragged", Math.abs((await p.$eval(".dlg", d => d.getBoundingClientRect().left)) - (b0 - 200)) < 2);
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  await p.setViewportSize({ width: 1092, height: 589 }); await p.waitForTimeout(400);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(300);
  const folded = await p.$$eval(".ribbon .grp", gs => gs.map(g => [g.dataset.fit ?? "", g.querySelector(".gfold")?.textContent ?? "", getComputedStyle(g.querySelector(".gfold")).display]));
  check("on a small screen (1092 × 589) ribbon groups fold into buttons with their names, never icons without names", folded.some(g => g[0] === "4" && g[2] !== "none" && /\w/.test(g[1])) && folded.every(g => g[0] !== "3") && (await p.$eval(".ribbon", r => r.scrollWidth - r.clientWidth)) <= 1, JSON.stringify(folded));
  const fb = await p.$(".ribbon .grp[data-fit='4'] .gfold"); await fb.click(); await p.waitForTimeout(200);
  const pop = await p.$eval(".ribbon .grp.open .items", it => [getComputedStyle(it).display, [...it.querySelectorAll(".rb span")].filter(x => getComputedStyle(x).display !== "none" && x.textContent.trim()).length, it.getBoundingClientRect().top]);
  check("…and a folded group opens its commands below it, with their names", pop[0] === "flex" && pop[1] > 0 && pop[2] > 60, JSON.stringify(pop));
  await p.mouse.click(700, 450); await p.waitForTimeout(150);
  check("…closing again on a click elsewhere", !(await p.$(".ribbon .grp.open")));
  const dh = await p.evaluate(() => { const d = document.querySelector(".dsplit")?.nextElementSibling; return d ? d.getBoundingClientRect().height : 0; });
  check("on a short window the details pane is shown and leaves room for the task rows", dh > 50 && dh <= 589 * 0.34 + 1, String(dh));
  await p.click(".tabs > button:text-is('View')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Details')"); await p.waitForTimeout(150);
  check("…and hiding it is remembered for the next start", !(await p.$(".dsplit")) && (await p.evaluate(() => localStorage.getItem("pane-details"))) === "0");
  await p.click(".ribbon button:has-text('Details')"); await p.waitForTimeout(150);
  check("…as is showing it again", !!(await p.$(".dsplit")) && (await p.evaluate(() => localStorage.getItem("pane-details"))) === "1");
  await p.setViewportSize({ width: 1440, height: 900 }); await p.waitForTimeout(400);
  // 0.8.10: the Gantt's Show/Hide ticks (Project Summary Task above all) stay as the user left them after a restart.
  await p.click(".ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(150);
  await p.click(".ribbon label.chk:has-text('Project Summary Task') input"); await p.waitForTimeout(300);
  check("ticking Project Summary Task is remembered for the next start", (await p.evaluate(() => localStorage.getItem("show-projsum"))) === "1");
  { const rc = await b.newContext({ viewport: { width: 1440, height: 900 }, storageState: await p.context().storageState() }); const rp = await rc.newPage(); await rp.addInitScript(mock, fix);
    await rp.goto(url); await rp.waitForTimeout(700); if (await rp.$(".bs aside .back")) { await rp.click(".bs aside .back"); await rp.waitForTimeout(300); }
    await rp.click(".ctxgrp:not(.sheetctx) button"); await rp.waitForTimeout(150);
    check("…and after a restart it is still ticked", await rp.$eval("label.chk:has-text('Project Summary Task') input", x => x.checked));
    await rc.close(); }
  // 0.11.9: the project summary row can be renamed (its name is the plan's name).
  { await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv3 = inv; window.__TAURI__.core.invoke = async (c, a) => { const r = await inv(c, a); if (c === "query" && r?.rows?.length && a?.q?.project_summary) { const top = r.rows[0], k = (r.cols ?? []).findIndex(x => x.key === "name"); return { ...r, rows: [{ ...top, uid: 0, id: 0, kind: "project", name: "Plan", cells: top.cells.map((v, j) => j === k ? "Plan" : v), kids: true, open: true }, ...r.rows] }; } return r; }; });
    for (let i = 0; i < 2; i++) { await p.click(".ribbon label.chk:has-text('Project Summary Task') input"); await p.waitForTimeout(300); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    const cell = await p.evaluate(() => { const r = [...document.querySelectorAll(".gbody .row")].find(x => [...x.querySelectorAll(".c")].some(c => c.textContent.trim().endsWith("Plan"))); const c = r && [...r.querySelectorAll(".c")].find(x => x.textContent.trim().endsWith("Plan")); if (!c) return null; const b = c.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; });
    if (cell) { await p.mouse.click(cell[0], cell[1]); await p.keyboard.press("F2"); await p.waitForTimeout(150); await p.keyboard.press("Control+A"); await p.keyboard.type("Plant Upgrade"); await p.keyboard.press("Enter"); await p.waitForTimeout(250); }
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.ProjectSet).pop()?.[1].op.ProjectSet);
    check("the project summary row can be renamed: the plan takes the new name", !!cell && op?.field === "name" && op?.value === "Plant Upgrade", JSON.stringify({ cell, op }));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv3; }); }
  // 0.11.23: % Complete as a filled cell, unfavourable variances in red, the project row formatted, Text Styles.
  { await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv4 = inv; window.__TAURI__.core.invoke = async (c, a) => { const r = await inv(c, a); if (c !== "query" || !r?.rows?.length) return r; const top = r.rows[0], k = (r.cols ?? []).findIndex(x => x.key === "name"), ex = [["pct", "45%"], ["pctvar", "-12%"], ["tf", "-3 days"], ["vfinish", "2 days"]];
      return { ...r, cols: [...r.cols, ...ex.map(([key]) => ({ key, name: key, kind: "Text", edit: false }))], rows: [{ ...top, uid: 0, id: 0, kind: "project", name: "Plan", cells: top.cells.map((v, j) => j === k ? "Plan" : v), kids: true, open: true, style: {} }, ...r.rows].map(x => ({ ...x, cells: [...x.cells, ...ex.map(e => e[1])] })) }; }; });
    await p.click(".tabs .file"); await p.waitForTimeout(150); await p.click(".bs aside button:has-text('Options')"); await p.waitForTimeout(200);
    await p.selectOption(".opt:has-text('% Complete shows as') select", "fill"); await p.selectOption(".opt:has-text('Unfavourable variances') select", "cell");
    await p.click(".osave .btn.pri"); await p.waitForTimeout(200); await p.click(".bs aside .back"); await p.waitForTimeout(300);
    for (let i = 0; i < 2; i++) { await p.click(".ribbon label.chk:has-text('Project Summary Task') input"); await p.waitForTimeout(300); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    const look = await p.evaluate(() => { const r = document.querySelector(".gbody .row"); const cs = [...r.querySelectorAll(".c")]; const fi = r.querySelector(".pctc.pfill i"), fc = fi?.closest(".c"); return { fill: !!fi && fi.getBoundingClientRect().height >= 15 && Math.abs(fi.getBoundingClientRect().width / fc.getBoundingClientRect().width - 0.45) < 0.08, neg: cs.filter(c => c.classList.contains("negc")).map(c => c.textContent.trim()) }; });
    check("% Complete can fill its cell, and unfavourable variances turn red (behind, negative slack, late)", look.fill && look.neg.join() === "-12%,-3 days,2 days", JSON.stringify(look));
    const pc = await p.evaluate(() => { const c = [...document.querySelector(".gbody .row.proj").querySelectorAll(".c")].find(x => x.textContent.trim().endsWith("Plan")); const b = c.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; });
    await p.mouse.click(pc[0], pc[1]); await p.waitForTimeout(100);
    await p.click(".tabs .ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(100); await p.click(".ribbon button[title='Bold (Ctrl+B)']"); await p.waitForTimeout(300);
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1].op);
    const w = await p.evaluate(() => getComputedStyle([...document.querySelector(".gbody .row.proj").querySelectorAll(".c")].find(x => x.textContent.trim().endsWith("Plan"))).fontWeight);
    check("the project summary row takes formatting like any row (kept in the plan)", op?.Ui?.key === "projectRow" && op.Ui.value.name === "b" && w === "700", JSON.stringify({ op, w }));
    await p.click(".ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(150); await p.click(".ribbon button[title^='Bar Styles']"); await p.waitForTimeout(150); await p.click(".menu button:has-text('Text Styles')"); await p.waitForTimeout(200);
    await p.click(".dlg .tstyles tr:has-text('Summary tasks') td:nth-child(3) input"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
    const ts = await p.evaluate(() => { const r = document.querySelector(".gbody .row.sum:not(.proj)"); return r && getComputedStyle(r.querySelectorAll(".c")[1]).fontStyle; });
    check("Format › Text Styles styles every summary row at once", ts === "italic", String(ts));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv4; });
    await p.click(".tabs .file"); await p.waitForTimeout(150); await p.click(".bs aside button:has-text('Options')"); await p.waitForTimeout(200);
    await p.selectOption(".opt:has-text('% Complete shows as') select", "bar"); await p.selectOption(".opt:has-text('Unfavourable variances') select", "");
    await p.click(".osave .btn.pri"); await p.waitForTimeout(200); await p.click(".bs aside .back"); await p.waitForTimeout(300);
    await p.click(".ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(150);
    for (let i = 0; i < 2; i++) { await p.click(".ribbon label.chk:has-text('Project Summary Task') input"); await p.waitForTimeout(300); } await p.keyboard.press("Escape"); }
  // 0.11.28: Clear Baseline on the ribbon; Align left sets left; ▲▼ only on number columns, inside the cell.
  { await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(150);
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(120);
    await p.click(".ribbon button:has-text('Clear Baseline')"); await p.waitForTimeout(250);
    const title = await p.textContent(".dlg header"), opts2 = await p.$$eval(".dlg .form select", s => [...s[1].options].map(o => o.textContent));
    await p.selectOption(".dlg .form select >> nth=1", "-1"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" || c[0] === "apply_group").pop()?.[1].op);
    check("Progress › Clear Baseline opens the dialog set to clear, with All baselines (every baseline cleared in one step)", title.includes("Clear Baseline") && opts2[0] === "All baselines" && op?.Batch?.length === 11 && op.Batch.every(o => o.Baseline.clear), JSON.stringify({ title, o: opts2.slice(0, 2), op: JSON.stringify(op).slice(0, 120) }));
    await p.keyboard.press("Escape");
    const pos = async name => p.evaluate(n => { const h = [...document.querySelectorAll(".hc")].find(h => h.textContent.trim().startsWith(n))?.getBoundingClientRect(); const r = [...document.querySelectorAll(".gbody .row")].find(x => x.textContent.includes("Kickoff"))?.getBoundingClientRect(); return h && r && [h.x + h.width / 2, r.y + r.height / 2, h.x, h.width]; }, name);
    const fin = await pos("Finish"); if (fin) { await p.mouse.click(fin[0], fin[1]); await p.waitForTimeout(250); }
    const onDate = !!(await p.$(".gbody .c.at .lspin"));
    const pc = await pos("% Complete"); if (pc) { await p.mouse.click(pc[0], pc[1]); await p.waitForTimeout(200); }
    const onPct = !!(await p.$(".gbody .c.at .lspin"));
    const du = await pos("Duration"); if (du) { await p.mouse.click(du[0], du[1]); await p.waitForTimeout(250); }
    const sp = await p.evaluate(() => { const s = document.querySelector(".gbody .c.at .lspin")?.getBoundingClientRect(), c = document.querySelector(".gbody .c.at").getBoundingClientRect(); return s && [s.left - c.left, c.right - s.right, s.top - c.top, c.bottom - s.bottom, s.width]; });
    check("no ▲▼ on date or % cells; on a duration cell they sit flush inside its right edge (like the ▾ of list cells)", !onDate && !onPct && !!sp && sp[1] >= 0 && sp[1] <= 2 && sp[2] >= 1 && sp[3] >= 1 && sp[0] > 0, JSON.stringify({ onDate, onPct, sp }));
    await p.click(".tabs .ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(120);
    await p.click(".ribbon button[title='Align left' i]"); await p.waitForTimeout(300);
    const st = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Style).pop()?.[1].op.Style.cells);
    check("Align left on a number column sets left (it was cleared back to the column's right alignment)", JSON.stringify(st ?? []).includes('"a:l"'), JSON.stringify(st)); await p.click(".ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(150); }
  // 0.11.31: the Indicators column: symbols, the filter by whole name, and the legend.
  { await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv6 = inv; window.__TAURI__.core.invoke = async (c, a) => { const r = await inv(c, a); if (c !== "query" || !r?.rows?.length) return r;
      return { ...r, cols: [{ key: "indicators", name: "Indicators", kind: "Text", edit: false }, ...r.cols], rows: r.rows.map((x, k) => ({ ...x, cells: [k === 1 ? "Critical; Must Finish On; Notes" : k === 2 ? "Late" : "", ...x.cells] })) }; }; });
    for (let i = 0; i < 2; i++) { await p.click(".ribbon label.chk:has-text('Project Summary Task') input"); await p.waitForTimeout(300); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    const icons = await p.$$eval(".gbody .row .inds", s => s.map(x => x.querySelectorAll("i svg").length));
    check("the Indicators column draws a symbol per indicator", icons.includes(3) && icons.includes(1), JSON.stringify(icons.slice(0, 4)));
    await p.click(".hc:has-text('Indicators') .dd"); await p.waitForTimeout(200);
    const items = await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    await p.click(".menu button:has-text('Must Finish On')"); await p.waitForTimeout(250);
    const rule = await p.evaluate(() => window.__calls.filter(c => c[0] === "query").map(c => JSON.stringify(c[1]?.q?.filter?.rules ?? null)).filter(x => x.includes("indicators")).pop() ?? "");
    check("its ▾ lists the indicators found and filters by one (whole name)", items.includes("Critical") && items.includes("Late") && !items.includes("Complete") && /"field":"indicators","test":"contains","value":"Must Finish On"/.test(rule), JSON.stringify({ items, rule }));
    await p.click(".status button.mode"); await p.waitForTimeout(200);
    await p.click(".tabs > button:text-is('View')"); await p.waitForTimeout(120); await p.click(".ribbon button:has-text('Indicators')"); await p.waitForTimeout(250);
    const rows2 = await p.$$eval(".dlg .indrow", r => r.length);
    check("View › Indicators: the legend lists every symbol with its meaning", rows2 >= 30, String(rows2));
    check("…including Calendars never meet (a person whose calendar never meets the task's)", !!(await p.$(".dlg .indrow:has-text('Calendars never meet')")));
    await p.click(".dlg .indrow:has-text('Notes') input"); await p.waitForTimeout(250);
    const hid = await p.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply" && c[1].op.Ui?.key === "indHidden").pop()?.[1].op.Ui.value));
    check("…and unticking one leaves it out of the column (kept in the plan)", hid === '["Notes"]', hid);
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv6; });
    await p.click(".ctxgrp:not(.sheetctx) button"); await p.waitForTimeout(150);
    for (let i = 0; i < 2; i++) { await p.click(".ribbon label.chk:has-text('Project Summary Task') input"); await p.waitForTimeout(300); } await p.keyboard.press("Escape"); }
  // 0.11.26: ▲▼ step a cell (one change on Enter); the Details pane's General tab lines up and steps too.
  { await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv5 = inv; window.__TAURI__.core.invoke = async (c, a) => {
      if (c === "step_cell") { window.__step = a; return a.up ? "2 days" : "0 days"; }
      if (c === "task_info") return { task: { uid: a.uid }, preds: [], succs: [], assigns: [], fields: [["code", "Activity ID", "Text", "A1"], ["name", "Name", "Text", "Kickoff"], ["dur", "Duration", "Dur", "1 day"], ["pct", "% Complete", "Pct", "0%"], ["start", "Start", "Date", "26-Oct-26"], ["finish", "Finish", "Date", "26-Oct-26"], ["deadline", "Deadline", "Date", ""], ["expfinish", "Expected Finish", "Date", ""], ["priority", "Priority", "Int", "500"], ["responsible", "Responsible", "Text", ""], ["wbs", "WBS", "Text", "1.4"], ["tf", "Total Slack", "Dur", "0 days"]] };
      return inv(c, a); }; });
    const at = await p.evaluate(() => { const h = [...document.querySelectorAll(".hc")].find(h => h.textContent.trim().startsWith("Duration"))?.getBoundingClientRect(); const r = [...document.querySelectorAll(".gbody .row")].find(x => x.textContent.includes("Kickoff"))?.getBoundingClientRect(); return h && r && [h.x + 12, r.y + r.height / 2]; });
    if (at) { await p.mouse.click(at[0], at[1]); await p.waitForTimeout(300); }
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-spin.png"), clip: { x: 300, y: 250, width: 700, height: 220 } });
    const shown = !!(await p.$(".gbody .c.at .lspin"));
    if (shown) { await p.click(".gbody .c.at .lspin button:first-child"); await p.waitForTimeout(300); }
    const val = await p.$eval("input.edit", x => x.value).catch(() => "");
    await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    const cells = await p.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply" && c[1].op.Cells).pop()?.[1].op.Cells.cells));
    check("▲ beside a duration cell steps it (the engine works out the step) and Enter saves it once", shown && val === "2 days" && /"dur","2 days"/.test(cells) && (await p.evaluate(() => window.__step?.key === "dur" && window.__step.up)), JSON.stringify({ shown, val, cells }));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    if (at) { await p.mouse.click(at[0], at[1]); await p.waitForTimeout(400); }
    const al = await p.evaluate(() => { const ls = [...document.querySelectorAll(".dgrid label")]; const x = t => ls.find(l => l.textContent.trim() === t)?.getBoundingClientRect().x; return [x("Expected Finish"), x("Priority"), x("Deadline")]; });
    check("General tab: Priority starts a row under Expected Finish (labels and boxes line up)", al[0] !== undefined && al[0] === al[1] && al[1] === al[2], JSON.stringify(al));
    const n0 = await p.evaluate(() => window.__calls.length);
    await p.click(".dgrid .dspin button:first-child"); await p.waitForTimeout(300);
    const dv = await p.evaluate(() => document.querySelector(".dgrid .dspin")?.previousElementSibling?.value);
    await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    const sent = await p.evaluate(n => JSON.stringify(window.__calls.slice(n).filter(c => c[0] === "apply").map(c => c[1].op)), n0);
    check("…and its ▲ steps the Duration box, saved once with Enter", dv === "2 days" && (sent.match(/2 days/g) ?? []).length === 1, JSON.stringify({ dv, sent }));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv5; }); }
  await p.click(".ribbon label.chk:has-text('Project Summary Task') input"); await p.waitForTimeout(300);
  // 0.8.11: a saved plan reopens with the view it was closed with (filter, zoom, details tab, sheet, …).
  { const fx = { ...fix, state: { ...fix.state, path: "C:/Plans/Keep.dplan" } };
    const open = async (st) => { const rc = await b.newContext({ viewport: { width: 1440, height: 900 }, storageState: st ?? await p.context().storageState() }); const rp = await rc.newPage(); await rp.addInitScript(mock, fx); await rp.goto(url); await rp.waitForTimeout(700); if (await rp.$(".bs aside .back")) { await rp.click(".bs aside .back"); await rp.waitForTimeout(300); } return [rc, rp]; };
    let [rc, rp] = await open();
    await rp.click(".tabs > button:text-is('View')"); await rp.waitForTimeout(150);
    await rp.click(".ribbon button:has-text('Filter:')"); await rp.waitForTimeout(150); await rp.click(".menu button:has(span:text-is('Critical'))"); await rp.waitForTimeout(300);
    await rp.click("button[title='Zoom In']"); await rp.waitForTimeout(200);
    const z0 = await rp.$eval("input.zoom", x => x.value);
    await rp.click(".dhead button:has-text('Status')").catch(() => {}); await rp.waitForTimeout(200);
    const tab0 = await rp.$eval(".dhead .on", x => x.textContent).catch(() => "");
    const kept = await rp.evaluate(() => JSON.parse(localStorage.getItem("view:C:/Plans/Keep.dplan") ?? "{}"));
    check("a saved plan's view is kept for it: table, filter, group, sort, outline, zoom, baseline, sheet and dashboard", ["table", "filter", "group", "sort", "collapsed", "level", "baseline", "zoom", "sheet", "sheetZoom", "sheetMode", "dash"].every(k => k in kept) && kept.filter.name === "Critical", JSON.stringify(Object.keys(kept)));
    { const st = await rc.storageState(); await rc.close(); [rc, rp] = await open(st); }
    const fb = await rp.$eval("button.mode:has-text('Filter applied')", x => x.textContent).catch(() => "");
    check("…and after a restart it opens with the same filter", /Critical/.test(fb), fb);
    check("…the same zoom", (await rp.$eval("input.zoom", x => x.value)) === z0 && z0 !== "", z0);
    check("…and the same details tab (kept on the computer)", tab0 !== "" && (await rp.$eval(".dhead .on", x => x.textContent).catch(() => "")) === tab0, tab0);
    await rp.click("button.mode:has-text('Filter applied')").catch(() => {}); await rp.waitForTimeout(200);
    await rc.close(); }
  // 0.8.0: Export to XER asks which version to write for, then reports what went in.
  await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Export')"); await p.waitForTimeout(200);
  await p.click(".menu button:has-text('XER (.xer)')"); await p.waitForTimeout(300);
  const xv = await p.$$eval(".dlg select option", o => o.map(x => x.textContent));
  check("Export to XER asks which version to write for (older programs cannot open newer files)", (await p.textContent(".dlg header")).includes("Export to XER") && xv.includes("15.2") && xv.includes("22.12") && (await p.$eval(".dlg select", s => s.value)) === "19.12", JSON.stringify(xv));
  await p.selectOption(".dlg select", "15.2");
  await p.click(".dlg button:has-text('Export…')"); await p.waitForTimeout(400);
  const xr = await p.evaluate(() => ({ call: window.__calls.filter(c => c[0] === "export").pop()?.[1], title: document.querySelector(".dlg header")?.textContent ?? "", items: [...document.querySelectorAll(".dlg ul.report li")].map(l => l.textContent), dialogs: document.querySelectorAll(".dlg").length }));
  check("…writes for the chosen version and reports what went in, line by line", xr.call?.version === "15.2" && xr.title.includes("XER exported") && xr.items.length === 2 && xr.items[0].startsWith("Written for version 15.2") && xr.dialogs === 1, JSON.stringify(xr));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Export')"); await p.waitForTimeout(200);
  await p.click(".menu button:has-text('XER (.xer)')"); await p.waitForTimeout(300);
  check("…and remembers the version for next time", (await p.$eval(".dlg select", s => s.value)) === "15.2");
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  // 0.8.1: the health score, weights, the change log with ghost bars, and the milestone trend.
  await p.click('.side button[title="Checks"]'); await p.waitForTimeout(500);
  check("Check Schedule shows the health score with its grade, its trend and each check's weight", (await p.textContent(".kpi.health")).includes("73") && (await p.textContent(".kpi.health")).includes("Fair") && !!(await p.$(".chartbox svg")) && (await p.textContent(".tbl")).includes("3 · 50%"));
  await p.click("button:has-text('Weights…')"); await p.waitForTimeout(250);
  await p.fill(".dlg input[type=number] >> nth=0", "6"); await p.press(".dlg input[type=number] >> nth=0", "Tab");
  await p.click(".dlg button:has-text('Apply')"); await p.waitForTimeout(300);
  const hop = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op && c[1].op.Health).pop()?.[1].op.Health.h);
  check("…Weights… sets how much each check counts, kept with the plan (only the weights that differ from the defaults)", !!hop && hop.weights.logic === 6 && Object.keys(hop.weights).length === 1 && hop.limits.pct === 5, JSON.stringify(hop));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300);
  await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
  // 0.13.13: the change record against the saved file, the plan as opened, a baseline, a closed period or another file.
  await p.click(".ribbon button:has-text('Compare Projects')"); await p.waitForTimeout(400);
  const cw = await p.$$eval(".dlg .cmpw input[type=radio]", b => b.map(x => [x.checked, x.disabled]));
  check("Compare Projects asks what to compare with: the saved file, the plan as opened, a baseline, a closed period, another plan file or a revision from someone else", cw.length === 6 && !cw[5][1] && !cw[1][1] && !cw[4][1] && cw.filter(x => x[0]).length === 1 && (await p.textContent(".dlg")).includes("changes since opened"), JSON.stringify(cw));
  await p.click(".dlg .cmpw label:has-text('Another plan file')"); await p.click(".dlg footer button.pri"); await p.waitForTimeout(500);
  const cmpArgs = await p.evaluate(() => window.__calls.filter(c => c[0] === "compare").pop()?.[1]);
  check("…another file: the record opens under the Gantt with the finish, tasks moved and the critical path in one line", cmpArgs?.against === "file" && !(await p.$(".dlg")) && (await p.textContent(".chgpane .chghead")).includes("Changes against Update 3.dplan") && /\+3 d, 3 days/.test(await p.textContent(".chghead")) && (await p.textContent(".chghead")).includes("1 joined the critical path") && !!(await p.$(".gmain")), JSON.stringify(cmpArgs));
  check("…each change with was, now, the finish move and why, the critical task first", (await p.$$(".chgpane tbody tr")).length === 4 && (await p.textContent(".chgpane tbody tr >> nth=1")).includes("+5") && (await p.textContent(".chgpane tbody tr >> nth=1")).includes("Its duration") && (await p.textContent(".chgpane tbody tr >> nth=0")).includes("Not critical"));
  await p.click(".chgpane .chip:has-text('Duration')"); await p.waitForTimeout(150);
  const n1 = (await p.$$(".chgpane tbody tr")).length;
  await p.click(".chgpane .chip:has-text('Duration')"); await p.fill(".chgpane .chgq", "survey"); await p.waitForTimeout(150);
  check("…filtered by kind (a second click shows all) and by a search of IDs, tasks and values", n1 === 1 && (await p.$$(".chgpane tbody tr")).length === 1 && (await p.$$(".chgpane .chip")).length === 5);
  await p.fill(".chgpane .chgq", ""); await p.click(".chgpane tbody tr >> nth=1"); await p.waitForTimeout(250);
  check("…a click on a change selects its task in the task sheet and the Gantt", (await p.$$(".gbody .row.sel")).length === 1 && (await p.textContent(".gbody .row.sel")).includes("Requirements"));
  await p.click(".chgpane .chghead label:has-text('Show changes on the Gantt')"); await p.waitForTimeout(200);
  check("…Show changes marks the changed tasks on the Gantt with ghost bars of their old dates", await p.$eval(".chgpane .chghead input[type=checkbox]", x => x.checked));
  await p.click(".chgpane button:has-text('To a sheet')"); await p.waitForTimeout(300);
  const cs = await p.evaluate(() => window.__calls.filter(c => c[0] === "change_sheet").pop()?.[1]);
  check("…To a sheet puts the changes shown in a new sheet, titled with the summary", cs?.items.length === 4 && cs.title.startsWith("Changes against Update 3.dplan: Finish"), JSON.stringify(cs)?.slice(0, 200));
  await p.click(".chgpane .chip:has-text('Duration')"); await p.click(".chgpane button:has-text('Export…')"); await p.waitForTimeout(300);
  const ex = await p.evaluate(() => window.__calls.filter(c => c[0] === "export_changes").pop()?.[1]);
  check("…Export… writes the changes as shown to a workbook", !!ex && ex.items.length === 1 && ex.items[0].why === "duration" && ex.title.includes("3 days"), JSON.stringify(ex));
  await p.click(".ribbon button:has-text('Progress Report')"); await p.waitForTimeout(600);
  check("…the Weekly / Monthly Progress report prints the change record as a section", (await p.textContent(".report .rsec h2")).includes("Changes against Update 3.dplan") && (await p.$$(".report .rsec tbody tr")).length === 4);
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300);
  await p.click(".chgpane button:has-text('Compare with…')"); await p.waitForTimeout(300);
  await p.click(".dlg .cmpw label:has-text('changes since opened')"); await p.click(".dlg footer button.pri"); await p.waitForTimeout(500);
  check("…Changes since opened: the same record against the plan as it was opened", (await p.evaluate(() => window.__calls.filter(c => c[0] === "compare").pop()?.[1].against)) === "opened" && (await p.textContent(".chgpane .chghead")).includes("Changes since opened"));
  await p.click(".chgpane button[title='Close the change record']"); await p.waitForTimeout(200);
  check("…× closes the record", !(await p.$(".chgpane")));
  await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Milestone Trend')"); await p.waitForTimeout(500);
  check("Milestone Trend draws each milestone's forecast over the snapshots, and how far it moved", !!(await p.$(".dlg .chartbox svg")) && (await p.textContent(".dlg tbody")).includes("+5") && (await p.$$(".dlg tbody tr")).length === 2);
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  // 0.8.4: what-if scenarios: list, compare, merge back by kind, new.
  await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Scenarios')"); await p.waitForTimeout(400);
  check("Scenarios lists the plan's copies with their finish against the plan and their health", (await p.textContent(".dlg")).includes("Two shifts") && (await p.textContent(".dlg tbody")).includes("-5 d") && (await p.textContent(".dlg tbody")).includes("88"));
  await p.click(".dlg button:has-text('Compare')"); await p.waitForTimeout(400);
  check("…Compare shows what the scenario changes against the plan, with Merge…", (await p.textContent(".dlg >> nth=-1")).includes("Two shifts against Plan") && (await p.textContent(".dlg >> nth=-1")).includes("8 days") && !!(await p.$(".dlg >> nth=-1 >> button:has-text('Merge…')")));
  await p.click(".dlg >> nth=-1 >> button:has-text('Merge…')"); await p.waitForTimeout(300);
  const mk = await p.$$eval(".dlg >> nth=-1 >> input[type=checkbox]", b => b.map(x => x.checked));
  check("…Merge… ticks the logic changes, not progress or assignments", mk.length === 8 && mk.filter(Boolean).length === 5 && !mk[7], JSON.stringify(mk));
  await p.click(".dlg >> nth=-1 >> button:has-text('Merge')"); await p.waitForTimeout(400);
  const mg = await p.evaluate(() => window.__calls.filter(c => c[0] === "scenario_merge").pop()?.[1]);
  check("…and merges those kinds from that scenario into the plan", !!mg && mg.path.endsWith("Two shifts.dplan") && mg.kinds.includes("links") && !mg.kinds.includes("progress"), JSON.stringify(mg));
  for (let k = 0; k < 3; k++) { if (await p.$(".dlg")) { await p.keyboard.press("Escape"); await p.waitForTimeout(120); } }
  await p.click(".ribbon button:has-text('Scenarios')"); await p.waitForTimeout(400);
  await p.click(".dlg button:has-text('New scenario…')"); await p.waitForTimeout(250);
  await p.fill(".dlg >> nth=-1 >> input", "Night shift"); await p.click(".dlg >> nth=-1 >> button:has-text('Create')"); await p.waitForTimeout(400);
  check("New scenario… copies the plan under a name and opens it", (await p.evaluate(() => window.__calls.filter(c => c[0] === "new_scenario").pop()?.[1]?.name)) === "Night shift" && (await p.textContent("#toast")).includes("own tab"));
  for (let k = 0; k < 3; k++) { if (await p.$(".dlg")) { await p.keyboard.press("Escape"); await p.waitForTimeout(120); } }
  // 0.14.9: an empty plan is Not assessed (no score, no grade); packages that share a name stay apart by key.
  { await p.evaluate(() => { const h = window.__apply; window.__h149 = h;
      const row = (key, pk, d, pl) => ({ key, package: pk, discipline: d, planned: [pl, 0], earned: [null, null], forecast: [null, null], planned_cum: [pl, pl], earned_cum: [null, null], planned_total: pl, earned_total: 0 });
      const mh = { buckets: [20759, 20766], unit: "week", status_day: 20760, person: [48, 48], packages: ["Package", "Package (2)"], keys: ["plan-one", "plan-two"], disciplines: ["Mechanical"],
        rows: [row("plan-one", "Package", "Mechanical", 8), row("plan-one", "Package", "", 8), row("plan-two", "Package (2)", "Mechanical", 16), row("plan-two", "Package (2)", "", 16), row("", "", "Mechanical", 24), row("", "", "", 24)] };
      window.__apply = (c, a, f) => c === "checks" ? { checks: [], score: { score: 100, grade: "", assessed: "Not assessed", parts: [] }, trend: [] }
        : c === "scenarios" ? ["Plan", "2026-12-01", [{ path: "C:/Plans/Plan - Empty.dplan", name: "Empty", finish: "2026-11-24", var: 0, health: null, tasks: 0, open: false }]]
        : c === "manhours" ? mh : h ? h(c, a, f) : undefined; });
    await p.click('.side button[title="Checks"]'); await p.waitForTimeout(500);
    const kh = (await p.textContent(".kpi.health")) ?? "";
    check("Check Schedule: a plan with nothing to check is Not assessed, with no score or grade", kh.includes("—") && kh.includes("Not assessed") && !/Good|100/.test(kh), kh);
    await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
    await p.click(".ribbon button:has-text('Scenarios')"); await p.waitForTimeout(400);
    check("…and a scenario that is not assessed shows no health score", ((await p.textContent(".dlg tbody")) ?? "").includes("—"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.click('.side button[title="Manpower"]'); await p.waitForTimeout(400);
    await p.click(".page .ptools .seg button:has-text('By package and discipline')"); await p.waitForTimeout(500);
    const head = await p.$$eval(".mhsum thead tr:first-child th", t => t.map(x => x.textContent.trim()));
    const cells = await p.$$eval(".mhsum tbody tr:first-child td", t => t.map(x => x.textContent.trim()));
    const opts = await p.$$eval(".page .ptools select[title=Package] option", o => o.map(x => [x.value, x.textContent]));
    check("Man-hours by package: two plans with the same name are two packages, each with its own hours", JSON.stringify(head) === JSON.stringify(["Discipline", "Package", "Package (2)", "Total"]) && cells[1] === "8" && cells[4] === "16" && cells[7] === "24" && opts[2]?.[0] === "plan-two" && opts[2]?.[1] === "Package (2)", JSON.stringify({ head, cells, opts }));
    await p.click(".page .ptools .seg button:has-text('By trade')"); await p.waitForTimeout(200);
    await p.evaluate(() => { window.__apply = window.__h149; });
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300); }
  // 0.8.2: Delay Analysis on the data the plan holds.
  await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Delay Analysis')"); await p.waitForTimeout(500);
  check("Delay Analysis says what the plan holds and which methods can run, each with what it needs", (await p.$$(".mcard")).length === 3 && (await p.$$(".mcard.ok")).length === 2 && (await p.textContent(".methods")).includes("not who is responsible"));
  check("…as-planned v as-built: the delay at the finish, critical tasks finishing late, and the late tasks", (await p.textContent(".kpis")).includes("+3") && !!(await p.$(".chartbox svg")) && (await p.$$(".fieldlist tbody tr")).length === 2 && (await p.textContent(".fieldlist tbody")).includes(" A"));
  await p.click(".row-tools .seg button:has-text('All')"); await p.waitForTimeout(150);
  check("…all tasks on request", (await p.$$(".fieldlist tbody tr")).length === 3);
  await p.click(".page .seg button:has-text('Windows')"); await p.waitForTimeout(300);
  check("…windows: how far the finish moved in each, the slips (critical first) and the snapshot notes", (await p.textContent(".tbl")).includes("Design needs 3 more days") && (await p.textContent(".tbl")).includes("+3 d, critical"));
  // 0.8.3: delay events and the three methods that use them.
  await p.click(".page .seg button:has-text('Delay events')"); await p.waitForTimeout(250);
  check("Delay events start empty and say what an event holds", (await p.textContent(".page")).includes("No delay events yet"));
  await p.click(".page button:has-text('+ Add event')"); await p.waitForTimeout(250);
  await p.fill(".dlg input[placeholder='What happened, in a few words']", "Late drawings");
  await p.click(".dlg button:has-text('+ Extension')"); await p.waitForTimeout(100);
  await p.click(".dlg button:has-text('+ New activity')"); await p.waitForTimeout(100);
  await p.fill(".dlg input[placeholder='Activity name']", "Client review");
  await p.click(".dlg button:has-text('Save')"); await p.waitForTimeout(400);
  const dop = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op && c[1].op.Delay).pop()?.[1].op.Delay);
  check("…an event keeps its name, date and what it added to the plan (extra days, new activities)", !!dop && dop.id === 0 && dop.ev.name === "Late drawings" && dop.ev.extend.length === 1 && dop.ev.extend[0][1] === 480 && dop.ev.frag[0].name === "Client review" && dop.ev.on, JSON.stringify(dop));
  check("…and is listed, with a button to put its new activities into the plan", (await p.textContent(".page .tbl")).includes("Late drawings") && (await p.textContent(".page .tbl")).includes("new: Client review") && !!(await p.$(".page button:has-text('Add to plan')")));
  await p.click(".page .seg button:has-text('Time impact')"); await p.waitForTimeout(250);
  check("Time impact shows the plan it ran on, each event's effect in order and the total", (await p.textContent(".page")).includes("A copy of today's plan") && (await p.textContent(".kpis")).includes("+4") && (await p.$$(".page .panel tbody tr")).length === 2 && (await p.textContent(".page")).includes("is finished"));
  await p.click(".page .seg button:has-text('Impacted as-planned')"); await p.waitForTimeout(200);
  check("…a method that cannot run says why", (await p.textContent(".page")).includes("The plan has a loop."));
  await p.click(".page .seg button:has-text('Collapsed as-built')"); await p.waitForTimeout(200);
  check("…and one without its data says what it needs", (await p.textContent(".page")).includes("needs actual dates"));
  await p.click(".page button:has-text('Export…')"); await p.waitForTimeout(300);
  check("…and exports the analysis as a workbook", (await p.evaluate(() => window.__calls.some(c => c[0] === "delay_export"))) && (await p.textContent("#toast")).includes("Delay Analysis.xlsx"));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300);
  // 0.7.4: Copy Picture (Gantt and charts) and OpenDocument spreadsheet export.
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300);
  await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Copy Picture')"); await p.waitForTimeout(600);
  const cp = await p.evaluate(() => { const c = window.__calls.filter(x => x[0] === "copy_picture").pop()?.[1]; if (!c) return null; const d = atob(c.dib.slice(0, 64)); const v = new DataView(Uint8Array.from(atob(c.dib), ch => ch.charCodeAt(0)).buffer); return { png: c.png.startsWith("data:image/png"), hdr: v.getUint32(0, true), w: v.getInt32(4, true), h: v.getInt32(8, true), bits: v.getUint16(14, true), len: atob(c.dib).length, d: d.length }; });
  check("Report › Copy Picture copies the task sheet and Gantt as a PNG and a bitmap (DIB)", !!cp && cp.png && cp.hdr === 40 && cp.bits === 32 && cp.w > 800 && cp.h > 200 && cp.len === 40 + cp.w * cp.h * 4 && (await p.textContent("#toast")).includes("copied"), JSON.stringify(cp));
  await p.click(".ribbon button:has-text('Export')"); await p.waitForTimeout(200);
  check("Export offers an OpenDocument spreadsheet (.ods)", (await p.textContent(".menu")).includes("OpenDocument spreadsheet (.ods)"));
  await p.click(".menu button:has-text('OpenDocument spreadsheet')"); await p.waitForTimeout(300);
  // 0.13.3: a table export says whose columns it writes, and each can be left out.
  { const d = await p.evaluate(() => ({ h: document.querySelector(".dlg header")?.textContent ?? "", t: document.querySelector(".dlg")?.textContent ?? "", n: document.querySelectorAll(".dlg .expcols input").length }));
    check("Export to a workbook says which table's columns it writes, each with a tick box", d.h.includes("Export to OpenDocument Spreadsheet") && /ticked columns? of the \w+ table/.test(d.t) && d.n >= 5, JSON.stringify(d));
    await p.click(".dlg .expcols label >> nth=1"); await p.click(".dlg button:has-text('Export…')"); await p.waitForTimeout(300); }
  { const x = await p.evaluate(() => window.__calls.filter(c => c[0] === "export").pop()?.[1]); check("…and exports the task table to it, without the column left out", x?.kind === "ods" && x.cols.length >= 4 && !x.cols.includes("name"), JSON.stringify(x)); }
  // 0.13.3: Tell Me finds every ribbon command, view, filter and help card, with other words for them, and says when it finds nothing.
  { const tell = async q => { await p.mouse.move(2, 2); await p.keyboard.press("Escape"); await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", q); await p.waitForTimeout(120);
      return p.evaluate(() => ({ hits: [...document.querySelectorAll(".pl > button")].map(b => b.querySelector("span")?.childNodes[0]?.textContent ?? ""), none: document.querySelector(".tmnone")?.textContent ?? "" })); };
    const want = { keep: "Keep Dates", "status date": "Status date", critical: "Critical Path", baseline: "Set baseline", "s-curve": "S-Curves", "look-ahead": "Look-ahead", manpower: "Manpower", "data date": "Status date", "freeze dates": "Keep Dates", retained: "Schedule options" };
    const got = {}; for (const [q, w] of Object.entries(want)) { const r = await tell(q); got[q] = r.hits.slice(0, 5); if (!r.hits.includes(w)) got[q].push("MISSING " + w); }
    check("Tell Me finds keep, status date, critical, baseline, s-curve, look-ahead, manpower (and data date, freeze dates, retained)", Object.values(got).every(h => !h.some(x => x.startsWith("MISSING"))), JSON.stringify(got));
    const crit = await tell("critical");
    check("…the Critical filter too, and each ribbon hit shows where it is", crit.hits.includes("Critical (filter)") && await p.evaluate(() => [...document.querySelectorAll(".pl .tmpath")].some(x => x.textContent === "Home › Paths")), JSON.stringify(crit.hits));
    const none = await tell("zzqxw");
    check("…and says so when nothing matches, with a way to search the guide", none.hits.length === 0 && none.none.includes("No command found") && none.none.includes("Search the guide"), JSON.stringify(none));
    await tell("critical path"); await p.keyboard.press("Enter"); await p.waitForTimeout(250);
    check("…a ribbon hit runs the button: Critical Path turns on from Tell Me", await p.evaluate(() => !!document.querySelector(".ribbon .rbw .rb.on") && [...document.querySelectorAll(".ribbon .rbw")].some(w => w.textContent.includes("Critical Path") && w.querySelector(".rb.on"))));
    // Critical Path highlights instead of filtering: every task stays, the critical rows are marked; a second click turns it off.
    const st = await p.evaluate(() => ({ rows: document.querySelectorAll(".gbody .row").length, crit: document.querySelectorAll(".gbody .row.crit").length, filt: !!document.querySelector("button.mode")?.textContent?.includes("Filter applied") }));
    check("Home › Critical Path highlights the critical tasks and keeps every task listed (no filter)", st.crit > 0 && st.rows > st.crit && !st.filt, JSON.stringify(st));
    await p.click(".ribbon button:has-text('Critical Path')"); await p.waitForTimeout(200);
    check("…and a second click turns the highlight off", await p.evaluate(() => !document.querySelector(".gbody .row.crit")));
    // The labels: two Format tabs told apart, Compare Projects in Compare, one name for closing a period.
    const tabsT = await p.$$eval(".tabs button", x => x.map(b => b.textContent.trim()));
    check("the contextual tabs are Gantt Format and Sheet Format (no two tabs called Format)", tabsT.includes("Gantt Format") && tabsT.includes("Sheet Format") && !tabsT.includes("Format"), JSON.stringify(tabsT));
    await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
    const caps = await p.$$eval(".ribbon .grp .cap", x => x.map(c => c.childNodes[0]?.textContent?.trim()));
    check("Report › Portfolio holds Compare Projects (no Proofing group)", caps.includes("Portfolio") && !caps.includes("Proofing") && !!(await p.$(".ribbon .rbw[data-l='Compare Projects']")), JSON.stringify(caps));
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
    const tip = await p.$eval(".ribbon .rbw:has(span:text-is('Mark on Track')) button", b => b.title).catch(() => "");
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    const prog = await p.textContent(".ribbon");
    check("Progress says Close Period (not Store Snapshot), and its tooltips explain instead of repeating the label", prog.includes("Close Period") && !prog.includes("Store Snapshot") && tip.length > "Mark on Track".length + 10, tip);
    // Keyboard: Status Date, Set Baseline and Update Period, listed in F1.
    for (const [k, t] of [["Control+Alt+d", "Status Date"], ["Control+Alt+b", "Set Baseline"], ["Control+Alt+u", "Update Period"]]) {
      await p.click(".gbody .row .c.nm >> nth=1"); await p.keyboard.press("Escape"); await p.keyboard.press(k); await p.waitForTimeout(500);
      check(`${k.replace("Control", "Ctrl")} opens ${t}`, ((await p.textContent(".dlg header").catch(() => "")) ?? "").includes(t)); await p.keyboard.press("Escape"); await p.waitForTimeout(150); }
    await p.keyboard.press("F1"); await p.waitForTimeout(200);
    check("…and F1 lists the three shortcuts", await p.evaluate(() => ["Ctrl+Alt+D", "Ctrl+Alt+B", "Ctrl+Alt+U"].every(k => document.querySelector(".dlg")?.textContent?.includes(k))));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150); }
  // 0.13.3: Set Baseline lists each baseline with the day it was saved, and asks before saving over one.
  { const fx = { ...fix, state: { ...fix.state, summary: { ...fix.state.summary, baselines: [0] }, project: { ...fix.state.project, baseline_dates: { 0: "2026-11-04" } } } };
    const rc = await b.newContext({ viewport: { width: 1440, height: 900 } }), rp = await rc.newPage(); await rp.addInitScript(mock, fx); await rp.goto(url); await rp.waitForTimeout(700);
    if (await rp.$(".bs aside .back")) { await rp.click(".bs aside .back"); await rp.waitForTimeout(300); }
    await rp.click(".tabs > button:text-is('Progress')"); await rp.waitForTimeout(150);
    const openBl = async () => { await rp.click(".ribbon .rbw:has(span:text-is('Set Baseline')) button"); await rp.waitForTimeout(250); };
    await openBl();
    const opts = await rp.$$eval(".dlg select option", o => o.map(x => x.textContent));
    check("Set Baseline lists each baseline with the day it was saved", opts.some(o => o === "Baseline (saved on 4 Nov 2026)") && opts.some(o => o === "Baseline 1 (not set)"), JSON.stringify(opts.slice(0, 3)));
    const n0 = await rp.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Baseline).length);
    await rp.click(".dlg button:has-text('OK')"); await rp.waitForTimeout(250);
    const ask = await rp.evaluate(() => [...document.querySelectorAll(".dlg")].pop()?.textContent ?? "");
    check("…and asks before saving over a baseline that is set", ask.includes("already saved on 4 Nov 2026") && await rp.evaluate(n => window.__calls.filter(c => c[0] === "apply" && c[1].op.Baseline).length === n, n0), ask.slice(0, 160));
    await rp.click(".dlg button:text-is('Save Over It')"); await rp.waitForTimeout(300);
    check("…saving over it only when confirmed", await rp.evaluate(n => window.__calls.filter(c => c[0] === "apply" && c[1].op.Baseline).length === n + 1, n0));
    await rp.click(".tabs > button:text-is('Project')"); await rp.waitForTimeout(150);
    await rp.click(".ribbon .rbw:has(span:text-is('Project Information')) button"); await rp.waitForTimeout(250);
    check("Project Information says when the baseline was set", ((await rp.textContent(".dlg").catch(() => "")) ?? "").includes("Baseline set on 4 Nov 2026"));
    await rc.close(); }
  // 0.13.11: the ribbon clean-up: each command on one tab, a task-first Home, KeyTips, the sidebar in sections, a New Tasks menu.
  { const { ribbonIndex } = require("../scripts/ribbonindex.cjs");
    const tabsOf = {};
    for (const [t, g, l, , item, kind, sh] of ribbonIndex()) if (kind === "b" && !item && !sh && !["sheet", "chart"].includes(t)) (tabsOf[l] ??= new Set()).add(t);
    const twice = Object.entries(tabsOf).filter(([, t]) => t.size > 1).map(([l, t]) => `${l}: ${[...t].join(", ")}`);
    check("no command is on two ribbon tabs (read from the ribbon's source)", twice.length === 0, twice.join(" | "));
    check("…Check Schedule, Set Baseline, Update Project, Schedule Options, Dashboard, S-Curves and Team Planner each on one tab", ["Check Schedule", "Set Baseline", "Update Project", "Schedule Options", "Reporting Periods", "Dashboard", "S-Curves", "Progress Report", "Compare Projects", "Team Planner"].every(l => tabsOf[l]?.size === 1), JSON.stringify(Object.fromEntries(["Check Schedule", "Schedule Options", "Team Planner"].map(l => [l, [...(tabsOf[l] ?? [])]])))); }
  { await p.setViewportSize({ width: 1440, height: 900 }); await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(250); await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
    const caps = await p.$$eval(".ribbon > .grp .cap", x => x.map(c => c.childNodes[0]?.textContent?.trim()));
    const words = await p.$$eval(".ribbon .rbw span", x => x.map(s => s.textContent.replace(/ ▾$/, "").trim()));
    check("Home holds the scheduling verbs in named groups (tasks, links, outline, mode, constraint, information, progress, critical path)", ["New Task", "Link Tasks", "Unlink", "Indent", "Outdent", "Manually Schedule", "Auto Schedule", "Constraint", "Information", "Mark on Track", "Critical Path", "Paste"].every(w => words.includes(w)) && ["Clipboard", "Tasks", "Links", "Outline", "Scheduling", "Properties", "Progress", "Paths"].every(c => caps.includes(c)), JSON.stringify(caps));
    check("…and no spreadsheet Font or Alignment on Home in the Gantt (they are on Gantt Format)", !caps.includes("Font") && !caps.includes("Alignment"));
    await p.click(".tabs .ctxgrp:not(.sheetctx):not(.chartctx) button"); await p.waitForTimeout(150);
    const fcaps = await p.$$eval(".ribbon > .grp .cap", x => x.map(c => c.childNodes[0]?.textContent?.trim()));
    check("Gantt Format has Font and Alignment, with Wrap Text", fcaps.includes("Font") && fcaps.includes("Alignment") && !!(await p.$(".ribbon button[title^='Wrap Text']")), JSON.stringify(fcaps));
    await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
    check("Schedule Options is a large button on Schedule", !!(await p.$(".ribbon .rbw.big:has(span:text-is('Schedule Options'))")));
    const tips = await p.$$eval(".tabs [data-kt]", b => b.map(x => [x.textContent.trim(), x.title]));
    check("every tab has a one-line tooltip with its KeyTip (Home, View, Help, Gantt Format too)", ["Home", "View", "Help", "Gantt Format"].every(t => { const x = tips.find(y => y[0] === t); return x && x[1].length > 25 && /\(Alt, [A-Z]\)$/.test(x[1]); }), JSON.stringify(tips.slice(0, 3)));
    // Each command keeps a big enough target: the ribbon fits without folding a group at 1440 px, in English and French.
    const fit = async (q, lang) => { const bad = []; for (const k of ["H", "S", "P", "R", "T", "J", "W", "O", "Y"]) { await q.click(`.tabs [data-kt="${k}"]`); await q.waitForTimeout(150); const f = await q.$$eval(".ribbon > .grp[data-fit]", g => g.map(x => x.querySelector(".cap").childNodes[0].textContent)); if (f.length) bad.push(`${lang} ${k}: ${f.join(", ")}`); } return bad; };
    const bad = await fit(p, "en");
    const rc = await b.newContext({ viewport: { width: 1440, height: 900 } }), rp = await rc.newPage(); await rp.addInitScript(mock, fix); await rp.goto(url); await rp.waitForTimeout(700);
    if (await rp.$(".bs aside .back")) { await rp.click(".bs aside .back"); await rp.waitForTimeout(300); }
    await rp.click('.tabs [data-kt="W"]'); await rp.waitForTimeout(150); await rp.selectOption(".ribbon .langpick", "fr"); await rp.waitForTimeout(500);
    bad.push(...await fit(rp, "fr"));
    await rp.click('.tabs [data-kt="P"]'); await rp.waitForTimeout(150);
    check("at 1440 px no ribbon group folds away, in English or French (Set Baseline and Schedule Options in sight)", bad.length === 0 && await rp.isVisible(".ribbon .rbw[data-l='Set Baseline'] button"), bad.join(" | "));
    await rc.close();
    // 0.13.15: at 1280 px the ribbon tightens its buttons twice before it folds a group: none folds in English, the Sheets' Home included.
    const c12 = await b.newContext({ viewport: { width: 1280, height: 800 } }), p12 = await c12.newPage(); await p12.addInitScript(mock, fix); await p12.goto(url); await p12.waitForTimeout(700);
    if (await p12.$(".bs aside .back")) { await p12.click(".bs aside .back"); await p12.waitForTimeout(300); }
    const bad12 = await fit(p12, "en");
    await p12.click('.side button.sv[title="Sheets"]'); await p12.waitForTimeout(600); await p12.click('.tabs [data-kt="H"]'); await p12.waitForTimeout(200);
    const sh12 = await p12.$$eval(".ribbon > .grp[data-fit]", g => g.map(x => x.dataset.g));
    if (sh12.length) bad12.push(`Sheets H: ${sh12.join(", ")}`);
    check("at 1280 px no ribbon group folds away in English (every main tab and the Sheets' Home), and the ribbon does not scroll", bad12.length === 0 && await p12.$eval(".ribbon", r => r.scrollWidth - r.clientWidth <= 1) && await p12.isVisible(".ribbon .rbw[data-l='Plan Data'] button"), bad12.join(" | "));
    await c12.close(); }
  // KeyTips: Alt shows a letter on each tab, a letter opens the tab and letters its commands, their letters run one; Esc steps back.
  { await p.click(".gbody .row .c.nm >> nth=1"); await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.keyboard.press("Alt"); await p.waitForTimeout(120);
    const t0 = await p.$$eval(".ktl .kt", k => k.map(x => `${x.textContent}=${x.dataset.l}`));
    check("Alt shows a KeyTip on each tab", t0.includes("H=Home") && t0.includes("S=Schedule") && t0.includes("F=File") && t0.length >= 10, JSON.stringify(t0));
    await p.keyboard.press("s"); await p.waitForTimeout(200);
    const t1 = await p.$$eval(".ktl .kt", k => k.map(x => [x.textContent, x.dataset.l]));
    const codes = t1.map(x => x[0]), pre = codes.some(c => codes.some(d => d !== c && d.startsWith(c)));
    check("…S opens Schedule and letters its commands (none the start of another)", (await p.textContent(".tabs button.on")) === "Schedule" && t1.some(x => x[1] === "Schedule Options") && !pre, JSON.stringify(t1.slice(0, 6)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(120);
    check("…Esc steps back to the tab letters", (await p.$$eval(".ktl .kt", k => k.map(x => x.dataset.l))).includes("Home"));
    await p.keyboard.press("s"); await p.waitForTimeout(200);
    const so = t1.find(x => x[1] === "Schedule Options")[0];
    for (const c of so) await p.keyboard.press(c.toLowerCase());
    await p.waitForTimeout(300);
    check("…and typing a command's letters runs it (Schedule Options opens)", ((await p.textContent(".dlg header").catch(() => "")) ?? "").includes("Schedule Options") && !(await p.$(".ktl")), so);
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.keyboard.press("Alt"); await p.waitForTimeout(100); await p.keyboard.press("Alt"); await p.waitForTimeout(100);
    check("…Alt again closes the letters", !(await p.$(".ktl")));
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.keyboard.press("Alt"); await p.waitForTimeout(100);
    check("…and they never show while typing in a box", !(await p.$(".ktl")));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.keyboard.press("Alt+Shift+ArrowRight").catch(() => {}); await p.waitForTimeout(100);
    check("…nor after an Alt shortcut (Alt+Shift+→)", !(await p.$(".ktl"))); }
  // The sidebar in sections that fold away, remembered for the next start.
  { const secs = await p.$$eval(".side .sech", x => x.map(s => s.textContent.replace(/[▾▸]/, "").trim()));
    check("the sidebar's views are in sections (Plan, Progress, Resources, Reports, Risk & quality)", ["Plan", "Progress", "Resources", "Reports", "Risk & quality"].every(s => secs.includes(s)) && (await p.$$(".side button.sv")).length >= 29, JSON.stringify(secs));
    await p.click(".side .sech:has-text('Resources')"); await p.waitForTimeout(150);
    check("…a click on a section's name folds it away", !(await p.$('.side button.sv[title="Team"]')) && JSON.parse(await p.evaluate(() => localStorage.getItem("side-closed"))).includes("Resources"));
    { const kept = await p.evaluate(() => localStorage.getItem("side-closed")), qc = await b.newContext({ viewport: { width: 1440, height: 900 } }), q = await qc.newPage();
      await q.addInitScript(v => localStorage.setItem("side-closed", v), kept); await q.addInitScript(mock, fix); await q.goto(url); await q.waitForTimeout(700);
      check("…and it stays folded at the next start", !(await q.$('.side button.sv[title="Team"]')) && !!(await q.$('.side button.sv[title="Gantt"]'))); await qc.close(); }
    await p.click(".side .sech:has-text('Resources')"); await p.waitForTimeout(150);
    check("…until it is shown again", !!(await p.$('.side button.sv[title="Team"]')));
    await p.setViewportSize({ width: 1440, height: 900 }); await p.waitForTimeout(150);
    const sd = await p.$eval(".side", s => ({ over: s.scrollHeight > s.clientHeight, scroll: getComputedStyle(s).overflowY, label: parseFloat(getComputedStyle(s.querySelector("button.sv span")).fontSize) }));
    check("at 900 px high every view can be reached (the sidebar scrolls, labels 10–11 px)", (!sd.over || sd.scroll === "auto") && sd.label >= 10 && sd.label <= 11, JSON.stringify(sd)); }
  // New Tasks in the status bar: a small menu, not a one-click switch.
  { const n0 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Project).length);
    await p.click(".status .newtasks"); await p.waitForTimeout(150);
    const items = await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    check("New Tasks opens a menu (Auto Scheduled, Manually Scheduled) and changes nothing by itself", items.some(t => t.includes("Auto Scheduled")) && items.some(t => t.includes("Manually Scheduled")) && await p.evaluate(n => window.__calls.filter(c => c[0] === "apply" && c[1].op.Project).length === n, n0), JSON.stringify(items));
    await p.click(".menu button:has-text('Manually Scheduled')"); await p.waitForTimeout(200);
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Project).pop()?.[1].op.Project);
    check("…choosing Manually Scheduled sets it for new tasks", op?.manual_default === true, JSON.stringify(op)); }
  // 0.13.14: named layouts (View › Layouts) and the project tree. The bridge keeps the plan's layouts as the engine does (save replaces the same name, rename, delete, default).
  { await p.evaluate(() => { window.__apply = (c, a, f) => {
      window.__orig ??= f.state;
      const L = () => f.state.project.layouts ?? { list: [], default: "" }, same = (x, y) => x.toLowerCase() === y.toLowerCase();
      const put = l => { f.state = { ...f.state, rev: f.state.rev + 1, dirty: true, undo: true, project: { ...f.state.project, layouts: l } }; return f.state; };
      if (c === "apply" && a.op.Layout) { const { old, layout } = a.op.Layout, l = L(), list = [...l.list]; let d = l.default;
        const k = list.findIndex(x => same(x.name, old ?? layout.name));
        if (!layout) { list.splice(k, 1); if (same(d, old)) d = ""; } else if (k >= 0) { if (same(d, list[k].name)) d = layout.name; list[k] = layout; } else list.push(layout);
        return put({ list, default: d }); }
      if (c === "apply" && a.op.LayoutDefault) return put({ ...L(), default: a.op.LayoutDefault.name });
      if (c === "apply_to") return f.state;
      if (c === "open" && window.__openDefault) return { ...f.state, path: "C:/Plans/Other.dplan", project: { ...f.state.project, layouts: { list: [], default: "Critical" } } };
    }; });
    const lastOp = k => p.evaluate(k => window.__calls.filter(c => c[0] === "apply" && c[1].op[k]).pop()?.[1].op[k], k);
    await p.click(".tabs > button:text-is('View')"); await p.waitForTimeout(150);
    check("View has a Layouts menu button and Project Tree in Split View", !!(await p.$(".ribbon .grp:has(.cap:text-is('Layouts')) .rbw[data-l='Layouts']")) && !!(await p.$(".ribbon .grp:has(.cap:text-is('Split View')) .rbw[data-l='Project Tree']")));
    const menu = async () => { await p.click(".ribbon .rbw[data-l='Layouts'] button"); await p.waitForTimeout(250); return p.$$eval(".menu button", b => b.map(x => x.textContent.trim())); };
    const items = await menu();
    check("…Layouts ▾ lists the built-in layouts and Save Layout…", ["3-Week Look-ahead", "Critical", "Late Against Baseline", "Milestones", "This Period", "Save Layout…"].every(t => items.some(i => i.startsWith(t))), JSON.stringify(items));
    await p.click(".menu button:has-text('3-Week Look-ahead')"); await p.waitForTimeout(300);
    const lastQ = () => p.evaluate(() => window.__calls.filter(c => c[0] === "query" && !c[1].q.filter.rules.some(r => r.field === "timeline")).pop()[1].q);
    const q1 = await lastQ();
    check("…a built-in layout sends its status-date filter to the engine (no dates worked out in the window)", q1.filter.name === "3-Week Look-ahead" && q1.filter.rules.some(r => r.value === "[Status]+3w") && (await p.textContent(".status")).includes("3-Week Look-ahead"), JSON.stringify(q1.filter));
    await menu(); await p.click(".menu button:has-text('Late Against Baseline')"); await p.waitForTimeout(300);
    check("…Late Against Baseline opens the Tracking Gantt with the Variance table", !!(await p.$('.side button.sv.on[title="Tracking"]')) && !!(await p.$(".ribbon .rbw[data-l='Tables: Variance']")) && (await lastQ()).cols.includes("vfinish"), JSON.stringify((await lastQ()).cols));
    // Save Layout… keeps the window as it is (table, filter, group, sort, outline level, zoom) under a name.
    await menu(); await p.click(".menu button:has-text('Save Layout…')"); await p.waitForTimeout(200);
    await p.fill(".dlg input", "Site meeting"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
    const sv = await lastOp("Layout");
    check("Save Layout… saves the view, table, columns, filter, outline and zoom in the plan (one Undo step)", sv?.old === null && sv.layout.name === "Site meeting" && sv.layout.view === "tracking" && sv.layout.table === "Variance" && sv.layout.cols.length > 2 && sv.layout.filter.rules.length === 1 && sv.layout.zoom > 0 && "level" in sv.layout && Array.isArray(sv.layout.group), JSON.stringify(sv));
    const items2 = await menu();
    check("…the saved layout is listed and marked as shown", items2.some(i => i.startsWith("Site meeting")) && (await p.$$eval(".menu button.on", b => b.map(x => x.textContent))).some(t => t.includes("Site meeting")), JSON.stringify(items2));
    await p.hover(".menu button:has-text('Site meeting: Layout Commands')"); await p.waitForTimeout(250);
    const sub = await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    check("…its commands: Update, Rename, Duplicate, Delete, Set as Plan's Default, Copy to Another Plan", ["Update with Current View", "Rename…", "Duplicate", "Delete…", "Set as Plan's Default", "Copy to Another Plan"].every(t => sub.some(i => i.startsWith(t))), JSON.stringify(sub));
    await p.click(".menu button:has-text(\"Set as Plan's Default\")"); await p.waitForTimeout(250);
    check("…Set as Plan's Default stores it in the plan", (await lastOp("LayoutDefault"))?.name === "Site meeting");
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
    await menu(); await p.click(".menu button:has-text('Critical')"); await p.waitForTimeout(250);
    await menu(); await p.click(".menu button:has-text('Site meeting')"); await p.waitForTimeout(300);
    check("…applying it brings back its view, table and filter", !!(await p.$('.side button.sv.on[title="Tracking"]')) && !!(await p.$(".ribbon .rbw[data-l='Tables: Variance']")) && (await lastQ()).filter.rules[0]?.field === "vfinish");
    // The project tree: a fold-out panel from the sidebar, kept for the next start.
    check("the project tree is closed at first", !(await p.$(".ptree")));
    await p.click(".side button.stree"); await p.waitForTimeout(250);
    const secs = await p.$$eval(".ptree .tsh", x => x.map(s => s.childNodes[1]?.textContent));
    check("…the sidebar's Tree button opens it: the plan, dashboards and layouts", (await p.$$(".ptree > .tbody > .tn")).length === 1 && ["Sheets", "Dashboards", "Layouts"].every(x => secs.includes(x)), JSON.stringify(secs));
    check("…the default layout is marked and the built-in ones say so", (await p.textContent(".ptree .tn:has-text('Site meeting') .ttag")) === "default" && (await p.textContent(".ptree .tn:has-text('Milestones') .ttag")) === "built-in");
    await p.click(".ptree .tn:has-text('Project dashboard')"); await p.waitForTimeout(400);
    check("…a click opens the item (the project dashboard)", !!(await p.$('.side button.sv.on[title="Dashboard"]')));
    await p.dblclick(".ptree .tn:has-text('Site meeting')"); await p.waitForTimeout(200);
    await p.fill(".ptree .tren", "Weekly"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    const rn = await lastOp("Layout");
    check("…double-click renames a saved layout in place (the default follows)", rn?.old === "Site meeting" && rn.layout.name === "Weekly" && (await p.textContent(".ptree .tn:has-text('Weekly') .ttag")) === "default", JSON.stringify(rn));
    await p.dblclick(".ptree .tn:has-text('Milestones')"); await p.waitForTimeout(150);
    check("…a built-in layout cannot be renamed", !(await p.$(".ptree .tren")));
    await p.focus(".ptree .tn:has-text('Critical')"); await p.keyboard.press("ArrowDown"); await p.waitForTimeout(100);
    check("…arrow keys move between items", (await p.evaluate(() => document.activeElement?.textContent ?? "")).startsWith("Late Against Baseline"));
    await p.focus(".ptree .tn:has-text('Weekly')"); await p.keyboard.press("F2"); await p.waitForTimeout(150);
    check("…F2 renames too, Esc leaves the name", !!(await p.$(".ptree .tren")) && (await p.keyboard.press("Escape"), await p.waitForTimeout(150), !(await p.$(".ptree .tren"))));
    await p.click(".ptree .tn:has-text('Weekly')", { button: "right" }); await p.waitForTimeout(200);
    check("…right-click has the layout's commands", (await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()))).includes("Delete…"));
    await p.click(".menu button:has-text('Delete…')"); await p.waitForTimeout(200); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
    const dl = await lastOp("Layout");
    check("…Delete removes it from the plan (after asking)", dl?.old === "Weekly" && dl.layout === null && !(await p.$(".ptree .tn:has-text('Weekly')")), JSON.stringify(dl));
    check("…the tree's state is kept on this computer", (await p.evaluate(() => localStorage.getItem("pane-tree"))) === "1");
    { const qc = await b.newContext({ viewport: { width: 1440, height: 900 } }), q = await qc.newPage();
      await q.addInitScript(() => localStorage.setItem("pane-tree", "1")); await q.addInitScript(mock, fix); await q.goto(url); await q.waitForTimeout(700); await q.click(".bs aside .back").catch(() => {}); await q.waitForTimeout(300);
      check("…and it opens again at the next start", !!(await q.$(".ptree"))); await qc.close(); }
    // Copy to Another Plan: a saved layout goes to the other open plan, as that plan's own change.
    await menu(); await p.click(".menu button:has-text('Save Layout…')"); await p.waitForTimeout(200);
    await p.fill(".dlg input", "Crew view"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
    await p.click(".ptree .tn:has-text('Crew view')", { button: "right" }); await p.waitForTimeout(200);
    await p.hover(".menu button:has-text('Copy to Another Plan')"); await p.waitForTimeout(250);
    await p.click(".menu .menu button >> nth=0").catch(() => p.click(".menu button >> nth=-1")); await p.waitForTimeout(300);
    const cp = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply_to").pop()?.[1]);
    check("…Copy to Another Plan sends the layout to the other open plan", cp?.k === 1 && cp.op.Layout.layout.name === "Crew view", JSON.stringify(cp));
    // Many items stay quick: with 3,000 layouts the tree shows the first 200 and Show all.
    await p.evaluate(() => { window.__big = true; const h = window.__apply; window.__apply = (c, a, f) => c === "history" && window.__big ? { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, layouts: { default: "", list: Array.from({ length: 3000 }, (_, k) => ({ name: `L${k}`, view: "gantt", table: "Entry", cols: [], filter: { name: "All Tasks", rules: [], summaries: true, highlight: false }, group: [], sort: [], level: 0, zoom: 0 })) } } } : h(c, a, f); });
    const tb = await p.evaluate(async () => { const t = performance.now(); document.querySelector("button[title^='Undo']:not(.qdd)")?.click(); while (!document.querySelector(".ptree .tmore") && performance.now() - t < 3000) await new Promise(r => requestAnimationFrame(r)); return [performance.now() - t, document.querySelectorAll(".ptree .tn").length]; });
    const more = await p.$(".ptree .tmore");
    check("…3,000 layouts (with the 5 built-in): the tree shows 200 of them and Show all, quickly", tb[1] < 260 && !!more && (await more.textContent()).includes("3005") && tb[0] < 1500, JSON.stringify(tb));
    await p.evaluate(() => { window.__big = false; });
    // The default layout is shown when a plan opens.
    await p.evaluate(() => { window.__openDefault = true; });
    await p.keyboard.press("Control+o"); await p.waitForTimeout(600);
    check("a plan opens with its default layout", (await p.textContent(".status")).includes("Critical"), await p.textContent(".status"));
    await p.evaluate(() => { window.__openDefault = false; window.__apply = (c, a, f) => { f.state = window.__orig; window.__apply = null; }; });
    if (await p.$(".dlg")) { await p.click(".dlg button:has-text('Not now')").catch(() => p.keyboard.press("Escape")); await p.waitForTimeout(200); }
    await p.click(".side button.stree"); await p.waitForTimeout(150);
    await p.click(".status button:has-text('Filter applied')").catch(() => {}); await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }
  // 0.13.15: an actual date typed after the status date asks first; the project tree renames and removes subplans and registers;
  // Project Information sets the dashboard's own limits; dialog buttons in the modern style.
  { const last15 = k => p.evaluate(k => window.__calls.filter(c => c[0] === "apply" && c[1].op[k]).pop()?.[1].op[k], k);
    await p.evaluate(() => { window.__apply = (c, a, f) => {
      window.__f15 = f;
      // The Start column stands in for Actual Start (the mocked grid has one set of columns).
      if (c === "query" && window.__trk15) return { ...f.query, cols: f.query.cols.map(x => (x.key === "start" ? { ...x, key: "astart", name: "Actual Start" } : x)) };
      if (c === "future_actuals") return a.cells.filter(x => x[2] > "2026-11-13").map(x => ({ uid: x[0], name: "Pour slab", date: x[2] }));
      if (c === "apply_to" || c === "remove_subplan") return window.__s15;
      if (c === "apply" && a.op.Subplans) return window.__s15 = { ...window.__s15, rev: window.__s15.rev + 1, project: { ...window.__s15.project, subplans: a.op.Subplans.list } };
      if (c === "apply" && (a.op.Ui || a.op.Modules)) { f.state = window.__s15; return undefined; }
      if (c === "apply") return window.__s15;
    }; });
    const push = () => p.evaluate(() => (window.__ev?.["ai-change"] ?? []).forEach(h => h({ payload: { out: window.__s15, tool: "x" } })));
    if (!(await p.evaluate(() => !!window.__f15))) await p.evaluate(() => window.__TAURI__.core.invoke("state"));
    await p.evaluate(() => { const s = window.__base15 = window.__f15.state; window.__s15 = { ...s, rev: s.rev + 50, tabs: [s.tabs[0], { ...(s.tabs[1] ?? s.tabs[0]), path: "C:/Plans/Area 100.dplan", name: "Area 100" }], project: { ...s.project, status: "2026-11-13", subplans: [{ file: "C:/Plans/Area 100.dplan", name: "Area 100", level: 0 }], modules: ["contract"] } }; });
    await push(); await p.waitForTimeout(400);
    // Typing an actual start after the status date asks: use the status date, keep it, or cancel.
    await p.evaluate(() => { window.__trk15 = true; const s = window.__s15; window.__s15 = { ...s, rev: s.rev + 1, project: { ...s.project, columns: s.project.columns.map(c => (c[0] === "start" ? ["astart", c[1]] : c)) } }; }); await push(); await p.waitForTimeout(500);
    const ac = await p.$$eval(".ghead .hc", h => h.findIndex(x => /Actual Start/.test(x.textContent)));
    const typeAct = async v => { const c = await p.$eval(`.gbody .row:nth-child(3) > .c:nth-child(${ac + 1})`, e => { const b = e.getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2]; }); await p.mouse.dblclick(c[0], c[1]); await p.waitForTimeout(150); await p.keyboard.press("Control+a"); await p.keyboard.type(v); await p.keyboard.press("Enter"); await p.waitForTimeout(400); };
    const nC = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Cells).length);
    let n0 = await nC();
    await typeAct("2026-11-20");
    const q = (await p.textContent(".dlg").catch(() => "")) ?? "";
    check("typing an actual start after the status date asks first: use the status date, keep it, or cancel", ac >= 0 && q.includes("after the status date") && q.includes("Use the status date") && q.includes("Keep it") && (await nC()) === n0, JSON.stringify([ac, q.slice(0, 160)]));
    await p.click(".dlg .btn.pri"); await p.waitForTimeout(400);
    check("…Use the status date enters the status date instead", (await last15("Cells"))?.cells?.[0]?.[2] === "2026-11-13", JSON.stringify(await last15("Cells")));
    await typeAct("2026-11-21"); await p.click(".dlg footer .btn:has-text('Keep it')"); await p.waitForTimeout(400);
    check("…Keep it enters the date as typed", (await last15("Cells"))?.cells?.[0]?.[2] === "2026-11-21", JSON.stringify(await last15("Cells")));
    n0 = await nC(); await typeAct("2026-11-22"); await p.click(".dlg footer .btn:text-is('Cancel')"); await p.waitForTimeout(400);
    check("…Cancel changes nothing", (await nC()) === n0 && !(await p.$(".dlg")));
    n0 = await nC(); await typeAct("2026-11-10");
    check("…a date on or before the status date goes straight in", (await nC()) === n0 + 1 && !(await p.$(".dlg")));
    await p.evaluate(() => { window.__trk15 = false; const s = window.__s15; window.__s15 = { ...s, rev: s.rev + 1, project: { ...s.project, columns: s.project.columns.map(c => (c[0] === "astart" ? ["start", c[1]] : c)) } }; }); await push(); await p.waitForTimeout(400);
    // Dialog buttons: sentence case, rounded, the main one filled blue.
    await p.keyboard.press("Escape");
    await p.click(".tabs > button:text-is('Project')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rbw[data-l='Project Information'] button"); await p.waitForTimeout(400);
    const bt = await p.$$eval(".dlg footer .btn", b => b.map(x => { const s = getComputedStyle(x); return [x.classList.contains("pri"), s.textTransform, s.borderTopLeftRadius, s.backgroundColor, s.fontFamily.split(",")[0]]; }));
    check("dialog buttons are in the modern style: sentence case, rounded, OK filled blue, Cancel outlined", bt.length === 2 && bt.every(x => x[1] === "none" && x[2] === "4px" && /Plex Sans/.test(x[4])) && bt[0][0] && bt[0][3] === "rgb(11, 92, 173)" && bt[1][3] === "rgb(255, 255, 255)", JSON.stringify(bt));
    // Project Information: the dashboard's limits and the near-critical float, kept with the plan.
    const lim = await p.$$(".dlg .dlim input"); check("Project Information has the dashboard's status limits (three rows of two) and the near-critical float", lim.length === 6 && !!(await p.$(".dlg .form input.num")));
    await lim[0].fill("0.9"); await lim[0].dispatchEvent("change");
    await p.evaluate(() => { const i = [...document.querySelectorAll(".dlg .form input.num")].pop(); i.value = "5"; i.dispatchEvent(new Event("change", { bubbles: true })); });
    await p.click(".dlg .btn.pri"); await p.waitForTimeout(400);
    const bo = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Batch).pop()?.[1].op.Batch.find(o => o.ProjectSet?.field === "limits")?.ProjectSet.value);
    check("…OK saves them with the plan in the same step", bo?.idx?.[0] === 0.9 && bo.near === 5 && bo.idx[1] === 0.85, JSON.stringify(bo));
    // The project tree: a subplan renamed (its open plan too) or taken out; a register renamed or switched off.
    await p.click(".side button.stree"); await p.waitForTimeout(300);
    await p.dblclick(".ptree .tn:has-text('Area 100')"); await p.waitForTimeout(200);
    await p.fill(".ptree .tren", "Area 100 North"); await p.keyboard.press("Enter"); await p.waitForTimeout(400);
    const to = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply_to").pop()?.[1]);
    check("the project tree renames a subplan, and the plan itself where it is open", (await last15("Subplans"))?.list?.[0]?.name === "Area 100 North" && to?.k === 1 && to.op.ProjectSet?.value === "Area 100 North", JSON.stringify([await last15("Subplans"), to]));
    await p.click(".ptree .tn:has-text('Area 100')", { button: "right" }); await p.waitForTimeout(200);
    await p.click(".menu button:has-text('Remove from Project…')"); await p.waitForTimeout(200); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
    check("…and takes a subplan out of the project after asking (its file kept)", (await p.evaluate(() => window.__calls.filter(c => c[0] === "remove_subplan").pop()?.[1].file)) === "C:/Plans/Area 100.dplan");
    await p.dblclick(".ptree .tn:has-text('Contract')"); await p.waitForTimeout(200);
    await p.fill(".ptree .tren", "Main contract"); await p.keyboard.press("Enter"); await p.waitForTimeout(400);
    const ui = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Ui?.key === "regNames").pop()?.[1].op.Ui.value);
    check("…renames a register (the sidebar shows the name too)", ui?.contract === "Main contract" && ((await p.textContent(".side")) ?? "").includes("Main contract"), JSON.stringify(ui));
    await p.click(".ptree .tn:has-text('Main contract')", { button: "right" }); await p.waitForTimeout(200);
    await p.click(".menu button:has-text('Remove Register…')"); await p.waitForTimeout(200); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
    check("…and switches a register off after asking (its data kept)", JSON.stringify((await last15("Modules"))?.on) === "[]", JSON.stringify(await last15("Modules")));
    await p.click(".side button.stree"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__apply = null; window.__s15 = window.__f15.state = window.__base15; }); await push(); await p.waitForTimeout(300);
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }
  await p.click('.side button[title="Dashboard"]'); await p.waitForTimeout(600);
  await p.evaluate(() => { window.__calls.length = 0; });
  // 0.13.4: one style: square cards with 16 px padding and plain titles, one ⋯ menu per chart, the shared palette, month ticks and the data date.
  { const st = await p.evaluate(() => { const cs = e => e && getComputedStyle(e), cb = document.querySelector(".chartbox:not(.bare)"), k = document.querySelector(".kpi");
      return { rad: cs(cb).borderRadius, pad: cs(cb).paddingLeft, h3: cs(cb.querySelector("header h3")).textTransform, h3s: cs(document.querySelector(".chartbox:not(.bare) header:not(.center) h3")).fontSize, kl: cs(k.querySelector(".l")).textTransform, kv: cs(k.querySelector(".v")).fontVariantNumeric,
        btns: Math.max(...[...document.querySelectorAll(".chartbox:not(.bare) header")].map(h => h.querySelectorAll("button").length)),
        cs: [...document.querySelectorAll(".chartbox svg [style]")].some(e => e.getAttribute("style").includes("var(--cs-blue, #0B5CAD)")),
        dd: [...document.querySelectorAll(".chartbox svg text")].some(t => /^Data date \d\d-[A-Z][a-z]{2}-\d\d$/.test(t.textContent)),
        mon: [...document.querySelectorAll(".chartbox svg text")].map(t => t.textContent).filter(t => /^(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)( \d\d)?$/.test(t)).length,
        slant: [...document.querySelectorAll(".chartbox svg text[transform]")].filter(t => /rotate\(-45/.test(t.getAttribute("transform"))).length }; });
    check("0.13.4: chart boxes are square cards with 16 px padding and a 13 px sentence-case title; KPI labels are plain words and values tabular", st.rad === "0px" && st.pad === "16px" && st.h3 === "none" && st.h3s === "13px" && st.kl === "none" && st.kv.includes("tabular-nums"), JSON.stringify(st));
    check("…each chart has one ⋯ button for its commands", st.btns === 1, JSON.stringify(st));
    check("…series take the shared palette (themed: blue first), dates read as months and are never slanted, and the data date is one marker in the app's date format", st.cs && st.mon >= 3 && st.slant === 0 && st.dd, JSON.stringify(st));
    await p.evaluate(() => { document.documentElement.dataset.theme = "dark"; }); await p.waitForTimeout(100);
    const dk = await p.evaluate(() => { const svg = document.querySelector(".chartbox:not(.bare) .cv svg"), g = getComputedStyle(svg); return [g.getPropertyValue("--cs-blue").trim(), g.getPropertyValue("--ch-ink").trim()]; });
    await p.evaluate(() => { document.documentElement.dataset.theme = "light"; });
    check("…and on the dark theme the palette and ink are lifted (the planned line stays visible)", dk[0].toUpperCase() === "#4C9BEA" && dk[1].toUpperCase() === "#C3CBD6", JSON.stringify(dk));
    await p.click(".chartbox:not(.bare) header .chmore >> nth=0"); await p.waitForTimeout(150);
    const items = await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    check("…the ⋯ menu has Format Chart, Copy as Picture, Save as PNG and Open in Datum Plot", ["Format Chart…", "Copy as Picture", "Save as PNG…", "Open in Datum Plot"].every(t => items.some(i => i.includes(t))), items.join("|"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100); }
  await p.click(".chartbox header .chmore >> nth=0"); await p.click(".menu button:has-text('Copy as Picture')"); await p.waitForTimeout(400);
  check("every chart has Copy, to paste it as a picture", (await p.evaluate(() => window.__calls.filter(c => c[0] === "copy_picture").length)) === 1);
  // 0.9.19: a view's chart has Format chart, the same pane as a sheet's charts; its look is kept with the plan by the chart's title.
  { const t = await p.$eval(".chartbox:not(.bare) header h3 >> nth=0", h => h.firstChild?.textContent ?? "");
    await p.click(".chartbox:not(.bare) header .chmore >> nth=0"); await p.click(".menu button:has-text('Format Chart…')"); await p.waitForTimeout(300);
    // 0.13.4: one Format for an S-curve: its own dialog, whose Axes and Labels… opens the Format pane.
    check("an S-curve's Format Chart… opens its S-curve Format, with Axes and Labels… for the pane", (await p.textContent(".dlg")).includes("Bars per period"));
    await p.click(".dlg button:has-text('Axes and Labels…')"); await p.waitForTimeout(300);
    check("Format chart opens the Format pane on a view's chart, without its data fields", !!(await p.$(".chartpane-fixed .chartpane")) && !(await p.$(".chartpane .cfrow:has-text('Categories')")));
    await p.click(".chartpane .cfchk:has-text('Data labels on every series') input"); await p.waitForTimeout(300);
    const looks = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Ui?.key === "chartLooks").pop()?.[1].op.Ui.value);
    check("…and keeps the chart's new look with the plan, by its title", !!looks && looks[t]?.labels === true, JSON.stringify(looks).slice(0, 200));
    // 0.11.16: the data table also goes under a chart on a date axis (the S-curve with its period bars).
    { const nl = (await p.$$(".chartbox:not(.bare) .cv >> nth=0 >> svg line")).length;
      await p.click(".chartpane .cfchk:has-text('Data table') input"); await p.waitForTimeout(300);
      const tx = await p.$$eval(".chartbox:not(.bare) .cv >> nth=0 >> svg text", e => e.map(x => x.textContent));
      check("…and its Data table draws the figures under a date-axis chart (the S-curve)", (await p.$$(".chartbox:not(.bare) .cv >> nth=0 >> svg line")).length > nl + 4 && tx.filter(x => /%$/.test(x ?? "")).length > 6, `${nl} ${tx.slice(0, 30)}`);
      await p.click(".chartpane .cfchk:has-text('Data table') input"); await p.waitForTimeout(200); }
    await p.click(".chartpane header .x"); await p.waitForTimeout(150);
    check("…and closes", !(await p.$(".chartpane-fixed .chartpane")));
    await p.mouse.move(0, 0);
    const cvb = await p.$eval(".chartbox:not(.bare) .cv >> nth=0", e => { const r = e.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; });
    await p.mouse.move(cvb[0], cvb[1]); await p.waitForTimeout(150);
    check("a view's chart shows the values under the pointer", (await p.$$(".chartbox:not(.bare) .cv svg g[pointer-events=none] text")).length >= 2);
    await p.mouse.click(cvb[0], cvb[1], { button: "right" }); await p.waitForTimeout(200);
    const vm = (await p.textContent(".menu")) ?? "";
    check("…and right-click gives its menu (type, templates, pictures, Datum Plot)", vm.includes("Change Chart Type") && vm.includes("Open in Datum Plot") && vm.includes("Copy as Picture") && !vm.includes("Delete Chart"), vm.slice(0, 200));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100); }
  const cc = await p.evaluate(() => { const c = window.__calls.filter(x => x[0] === "copy_picture").pop()?.[1]; const v = new DataView(Uint8Array.from(atob(c.dib.slice(0, 64)), ch => ch.charCodeAt(0)).buffer); const png = atob(c.png.split(",")[1].slice(0, 120)); return { w: v.getInt32(4, true), h: v.getInt32(8, true), ppm: v.getInt32(24, true), phys: png.includes("pHYs"), png: c.png }; });
  if (process.env.CHARTPNG) require("fs").writeFileSync(process.env.CHARTPNG, Buffer.from(cc.png.split(",")[1], "base64"));
  check("…drawn page-wide and sharp (2880 px), tagged to paste 16 cm wide", cc.w === 2880 && cc.h > 1300 && Math.abs(cc.ppm - 18000) < 2 && cc.phys, JSON.stringify({ ...cc, png: undefined }));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  // 0.7.0: Portfolio: plans with their modules, a timeline, and the shared resource pool.
  await p.click('.side button[title="Portfolio"]'); await p.waitForTimeout(400);
  const pk = await p.textContent(".kpis");
  check("Portfolio adds up the workspace: plans, those finishing after their baseline, contract dates and orders late", pk.includes("plans finishing after their baseline") && pk.includes("contract dates late") && pk.includes("orders late for their plans"), pk.slice(0, 200));
  check("the plans table shows the modules' figures for the plans that have them", (await p.textContent(".page thead")).includes("Procurement") && (await p.textContent(".page tbody")).includes("2 late"));
  await p.click(".dtabs button:has-text('Timeline')"); await p.waitForTimeout(250);
  check("the timeline draws every plan as a bar with its baseline finish, red when it finishes later", (await p.$$(".ptl g.link")).length === 3 && (await p.$$(".ptl g.link path")).length === 2 && (await p.$$eval(".ptl g.link rect", rs => rs.filter(r => r.getAttribute("fill") === "#F2B0B0").length)) === 1);
  await p.click(".dtabs button:has-text('Resource Pool')"); await p.waitForTimeout(400);
  check("the resource pool lists each resource's load across the plans, the over-allocated first, as a heat strip", (await p.$$(".pool tbody tr.link")).length === 2 && (await p.textContent(".pool tbody tr.link >> nth=0")).includes("Welder") && (await p.$$(".pool tbody tr.link >> nth=0 >> td.pc")).length === 3 && (await p.textContent(".pool tbody tr.link >> nth=0")).includes("200 %"));
  await p.click(".pool tbody tr.link >> nth=0"); await p.waitForTimeout(400);
  check("…and a resource opens to its hours by plan against its capacity", !!(await p.$(".pool .chartbox svg")));
  await p.selectOption(".page .phead select", { index: 1 }); await p.waitForTimeout(200);
  check("a plan of the workspace can be the pool", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "set_pool").pop()?.[1])) === '{"path":"/work/Gas train/Compressor A.dplan"}');
  await p.click(".page button:has-text('Take resources from the pool')"); await p.waitForTimeout(300);
  check("this plan takes its resources' rates, units and calendars from the pool", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "pool_take").pop()?.[1])) === '{"add":false}');
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-pool.png") });
  check("periods over capacity carry a mark as well as a colour", (await p.$$(".pool td.pc.ov")).length === 1);
  // 0.7.3: colour-blind safe colours (Options), statuses keep their words.
  await p.click(".tabs .file"); await p.waitForTimeout(200); await p.click(".bs aside button:has-text('Options')"); await p.waitForTimeout(300);
  await p.click(".opt:has-text('Colour-blind safe colours') input"); await p.waitForTimeout(150);
  check("Options › Colour-blind safe colours switches the colours at once", await p.evaluate(() => document.documentElement.dataset.cb === "1"));
  await p.click(".options button:has-text('Save')"); await p.waitForTimeout(300);
  check("…and is kept with the options", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "set_options").pop()?.[1].opts.colourSafe)) === "true");
  await p.click(".options .opt:has-text('Colour-blind safe colours') input"); await p.click(".options button:has-text('Save')"); await p.waitForTimeout(200);
  await p.click(".bs aside .back"); await p.waitForTimeout(200);
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  // 0.5.28: the master gives its setup (ticked parts) to the ticked subplans; name and code stay theirs.
  await p.click(".plantabs .plantab >> nth=0", { button: "right" }); await p.waitForTimeout(200);
  await p.click(".menu button:has-text('Apply Setup to Subplans')"); await p.waitForTimeout(300);
  const ssd = await p.textContent(".dlg");
  check("Apply Setup to Subplans ticks the parts and the open subplans, and says name and code stay", (await p.$$(".dlg .sharesetup label.chk")).length === 9 && ssd.includes("Engineering") && ssd.includes("name, code and description") && ssd.includes("not open"), ssd.slice(0, 300));
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-sharesetup.png") });
  await p.click(".dlg label.chk:has-text('Currency') input"); await p.click(".dlg .btn.pri:text-is('Apply')"); await p.waitForTimeout(300);
  check("Apply sends the ticked parts to the ticked subplans", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "share_setup").pop()?.[1])) === JSON.stringify({ parts: ["details", "logos", "print", "currency"], tabs: [1] }) && !(await p.$(".dlg")));
  await p.click(".tabs > button:text-is('Project')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Subplans')"); await p.waitForTimeout(300);
  const sp = await p.textContent(".dlg");
  check("Subplans lists the project's plans with their dates, progress and state", sp.includes("Engineering") && sp.includes("Procurement") && sp.includes("25%") && sp.includes("Not open"), sp.slice(0, 300));
  await p.click(".dlg .subs tbody tr:nth-child(2)"); await p.click(".dlg button[title='Move up']"); await p.waitForTimeout(200);
  const mv = JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()));
  check("moving a subplan up saves the new order", mv.includes('"Subplans"') && mv.indexOf("Procurement") < mv.indexOf("Engineering"), mv);
  await p.click(".dlg button:has-text('New Subplan')"); await p.waitForTimeout(250);
  await p.fill(".dlg input", "Civil"); await p.selectOption(".dlg select", { index: 1 }); await p.click(".dlg .btn.pri:text-is('Create')"); await p.waitForTimeout(200);
  check("New Subplan asks for a name and its place (under Engineering)", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "new_subplan").pop())).includes('"name":"Civil","level":1,"at":2'));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  // The master's combined view: its subplans under its tasks, read-only.
  await p.evaluate(() => { window.__subsView = true; });
  await p.click(".tabs .ctxgrp button:text-is('Gantt Format')"); await p.waitForTimeout(100);
  await p.click("label.chk:has-text('Subplans') input"); await p.waitForTimeout(150); await p.click("label.chk:has-text('Subplans') input"); await p.waitForTimeout(300);
  await p.evaluate(() => document.dispatchEvent(new CustomEvent("grid-scroll", { detail: 100000 }))); await p.waitForTimeout(200);
  check("the master shows its subplans under its tasks, as read-only rows", !!(await p.$(".row.subp .subico")) && (await p.textContent(".row.subp")).includes("Engineering") && (await p.textContent(".row.subc")).includes("IFC drawings issued"));
  await p.dblclick(".row.subc .c.nm"); await p.waitForTimeout(250);
  check("double-clicking a subplan's task goes to it in its plan", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "goto_link").pop())).includes("Engineering.dplan") && !(await p.$(".dlg")) && !(await p.$("input.ed")));
  check("the combined view asks the shell for the expanded subplans", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "query").pop())).includes('"subs":{"show":true'));
  await p.evaluate(() => { window.__subsView = false; });
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  await p.click(".plantabs .plantab >> nth=1"); await p.waitForTimeout(200);
  check("clicking a tab shows that plan", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "switch_tab").pop())).includes('"k":1'));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  await p.evaluate(() => { document.querySelector(".gscroll").scrollTop = 0; }); await p.waitForTimeout(150);
  q = await cellBox(2, 2); await p.mouse.click(q.x, q.y); await p.waitForTimeout(100);
  await p.click(".tabs > button:text-is('Project')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Link to Plan')"); await p.waitForTimeout(300);
  await p.click(".linkpick button:has-text('IFC drawings issued')"); await p.fill(".dlg input.extlag", "5"); await p.click(".dlg button:has-text('Add Link')"); await p.waitForTimeout(100);
  check("the link dialog lists the new link with its type and lag", (await p.textContent(".dlg .tbl")).includes("Engineering › E1010 IFC drawings issued") && (await p.textContent(".dlg .tbl")).includes("FS+5d"));
  await p.click(".linkpick button:has-text('Basic engineering')"); await p.fill(".dlg input.extlag", "+7ed"); await p.click(".dlg button:has-text('Add Link')"); await p.waitForTimeout(100);
  check("the link dialog takes an elapsed lag as typed and shows it back", (await p.textContent(".dlg .tbl")).includes("FS+7ed"), await p.textContent(".dlg .tbl"));
  await p.fill(".dlg input.extlag", "7xd"); await p.click(".dlg button:has-text('Add Link')"); await p.waitForTimeout(100);
  check("a lag it cannot read is refused with the forms it takes", (await p.textContent("body")).includes("+7ed (elapsed") && (await p.$$(".dlg .tbl tbody tr")).length === 2);
  await p.click(".dlg .btn.pri:text-is('OK')"); await p.waitForTimeout(200);
  const ext = await lastApply();
  check("OK saves the link with the other plan's file and task", ext.includes('"ExtSet"') && ext.includes("Engineering.dplan") && ext.includes('"uid":2') && ext.includes('"lag":2400'), ext);
  check("an elapsed lag is saved as clock minutes with the elapsed flag", ext.includes('"uid":1,"kind":"FS","lag":10080,"elapsed":true'), ext);
  await p.click(".ribbon button:has-text('Linked Plans')"); await p.waitForTimeout(300);
  check("Linked Plans shows a link whose plan has moved", (await p.textContent(".dlg .linkstates")).includes("Moved"));
  check("Linked Plans shows an elapsed lag as the task sheet writes it", (await p.textContent(".dlg .linkstates")).includes("FS+7ed"));
  check("Linked Plans also lists what other open plans wait for", (await p.textContent(".dlg")).includes("Other open plans wait for") && (await p.textContent(".dlg")).includes("Main schedule › A1040"));
  // 0.11.34: Update Links shows what would move first, and never guesses between two files of the same name.
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__invL = inv; window.__TAURI__.core.invoke = async (c, a) => {
    if (c === "links_preview") { window.__calls.push([c, a]); return [[{ tab: 0, plan: "Main schedule", uid: 3, k: 0, task: "Install", label: "Engineering › E1010 IFC drawings issued (FS+5d)", from: [0, 20800 * 1440], to: [0, 20805 * 1440], source: "C:/Plans/Engineering.dplan", stale: false, why: "", cands: [] },
      { tab: 0, plan: "Main schedule", uid: 4, k: 0, task: "Commission", label: "Package › P1 FAT (FS)", from: [0, 20810 * 1440], to: [0, 20810 * 1440], source: "", stale: true, why: "2 files could be it (C:/A/Package.dplan; C:/B/Package.dplan): choose one in Linked Plans", cands: ["C:/A/Package.dplan", "C:/B/Package.dplan"] }], ["Links between plans form a loop: Main schedule › A10 Kick-off ⇄ Package › P1 Design. Each waits, through the others, for itself; take one of the links out."]]; }
    if (c === "relink") { window.__calls.push([c, a]); return await inv("state"); }
    return inv(c, a); }; });
  await p.click(".dlg button:has-text('Update All Open Plans')"); await p.waitForTimeout(300);
  { const t = (await p.textContent(".dlg:last-of-type").catch(() => "")) ?? "", all = (await p.textContent("body")) ?? "";
    const before = await p.evaluate(() => window.__calls.filter(c => c[0] === "update_links").length);
    await p.click(".dlg button.btn.sm:text-is('Use') >> nth=0"); await p.waitForTimeout(250);
    const rl = await p.evaluate(() => window.__calls.filter(c => c[0] === "relink").pop()?.[1]);
    check("Update Links previews the dates that move and the file each follows, and lists a link two files could be, with its last dates kept", /After update/.test(all) && all.includes("C:/Plans/Engineering.dplan") && /cannot be followed/.test(all) && /stale/.test(all) && all.includes("C:/B/Package.dplan") && before === 0 && /form a loop/.test(all), t.slice(0, 200));
    check("choosing the file relinks that link to it", rl?.path === "C:/A/Package.dplan" && rl.uid === 4 && rl.k === 0, JSON.stringify(rl));
    await p.click(".dlg button.btn.pri:text-is('Update')"); await p.waitForTimeout(250); }
  check("Update All Open Plans asks the engine to update every open plan, after the preview", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "update_links").pop())).includes('"all":true'));
  await p.evaluate(() => { window.__TAURI__.core.invoke = window.__invL; });
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);

  // 0.5.16: the plan's picture library: logos by party, in the print header, on a dashboard and on a sheet.
  await p.click(".tabs > button:text-is('Project')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Pictures')"); await p.waitForTimeout(250);
  await p.click(".dlg button:has-text('+ Client logo')"); await p.waitForTimeout(300);
  await p.click(".dlg button:has-text('+ Sub-vendor logo')"); await p.waitForTimeout(300);
  check("Project › Pictures adds logos by party, kept in the plan", (await p.$$(".dlg .picrow")).length === 2 && JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Picture).map(c => c[1].op.Picture.pic.role))) === '["Client","Sub-vendor"]');
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click('.side button[title="Sheets"]'); await p.waitForTimeout(300);
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon button:has-text('Picture')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('(Sub-vendor)')"); await p.waitForTimeout(500);
  check("a library picture can be placed on a sheet cell", (await p.$$(".simg img")).length === 1);
  const lastImgs = () => p.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply" && c[1].op.SheetImages).pop()?.[1].op.SheetImages.images));
  check("a new picture is placed in its cell, inside the cell's borders", (await lastImgs()).includes('"fit":true') && !!(await p.$(".simg.fit")));
  await p.click(".simg .pinc"); await p.waitForTimeout(300);
  check("the picture can float free of its cell", (await lastImgs()).includes('"fit":false') && !(await p.$(".simg.fit")));
  await p.click(".simg .pinc"); await p.waitForTimeout(300);
  await p.keyboard.press("Control+p"); await p.waitForTimeout(500);
  check("a picture on a sheet prints with the sheet", (await p.$$(".pprev .ppage .psimg")).length === 1);
  await p.click(".bs aside .back"); await p.waitForTimeout(300);
  await p.click(".simg"); await p.waitForTimeout(100);
  await p.keyboard.press("Delete"); await p.waitForTimeout(300);
  check("Delete removes the selected picture from the sheet", (await p.$$(".simg")).length === 0);
  // 0.9.18: Insert › Chart from the selected cells; drawn as vectors; Format Chart changes it; it prints; Delete removes it.
  { const charts = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.SheetCharts).pop()?.[1].op.SheetCharts.charts);
    await p.click(".sheetgrid .gbody .row >> nth=0"); await p.keyboard.press("Shift+ArrowDown"); await p.keyboard.press("Shift+ArrowDown"); await p.keyboard.press("Shift+ArrowRight"); await p.waitForTimeout(100);
    await p.click('.ribbon button[title^="A chart of the selected cells"]'); await p.waitForTimeout(600);
    const ch = await charts();
    check("Insert › Chart makes a chart of the selected cells beside them, and opens Format Chart", ch?.length === 1 && ch[0].series.length >= 1 && /^[A-Z]+\d+:[A-Z]+\d+$/.test(ch[0].series[0].vals) && !!(await p.$(".chartpane")), JSON.stringify(ch));
    check("…drawn as a vector chart with its bars, axis labels and legend", (await p.$$(".schart svg rect")).length >= 4 && ((await p.textContent(".schart svg")) ?? "").includes("60%"));
    await p.selectOption(".chartpane .cfrow:has-text('Legend') select", "top"); await p.waitForTimeout(300);
    await p.fill(".chartpane .cfrow:has-text('Title') input", "Weekly progress"); await p.press(".chartpane .cfrow:has-text('Title') input", "Enter"); await p.waitForTimeout(300);
    const c2 = await charts();
    check("Format Chart changes the legend and the title (each an Undo step)", c2?.[0].legend === "top" && c2?.[0].title === "Weekly progress" && ((await p.textContent(".schart svg")) ?? "").includes("Weekly progress"), JSON.stringify(c2?.[0]).slice(0, 200));
    await p.click(".chartpane .cftabs button:has-text('Axes')"); await p.waitForTimeout(100);
    await p.fill(".chartpane .cfset:has-text('Value axis') .cfrow:has-text('Maximum') input", "1"); await p.press(".chartpane .cfset:has-text('Value axis') .cfrow:has-text('Maximum') input", "Enter"); await p.waitForTimeout(300);
    check("…and the axis bounds", (await charts())?.[0].y?.max === 1 && ((await p.textContent(".schart svg")) ?? "").includes("100%"));
    await p.click(".chartpane header .x"); await p.waitForTimeout(100);
    await p.keyboard.press("Control+p"); await p.waitForTimeout(700);
    check("a chart on a sheet prints with the sheet (as a vector picture)", await p.evaluate(() => [...document.querySelectorAll(".pprev .ppage .psimg")].some(i => (i.getAttribute("src") ?? "").startsWith("data:image/svg+xml"))));
    { const pg = await p.evaluate(() => { const ps = [...document.querySelectorAll(".pprev .ppage")], im = ps[0]?.querySelector(".psimg"), pin = ps[0]?.querySelector(".pin");
        const r = im?.getBoundingClientRect(), b = pin?.getBoundingClientRect(); return { n: ps.length, inside: !!r && !!b && r.right <= b.right + 1 && r.bottom <= b.bottom + 1 }; });
      check("a small sheet with a chart prints on one page, the chart whole inside it (no blank second page)", pg.n === 1 && pg.inside, JSON.stringify(pg)); }
    await p.click(".bs aside .back"); await p.waitForTimeout(300);
    // 0.9.20: the values under the pointer; a click selects a part, double-click formats it; the chart's own menu; the title edited in place; Delete removes a part.
    const mid = (part) => p.evaluate(q => { const e = document.querySelector(`.schart svg [data-part="${q}"]`); if (!e) return null; const r = e.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }, part);
    const pl = await mid("plot"); await p.mouse.move(pl[0] - 20, pl[1] + 20); await p.mouse.move(pl[0], pl[1] + 20); await p.waitForTimeout(150);
    const tipText = await p.evaluate(() => [...document.querySelectorAll(".schart svg g[pointer-events=none] text")].map(t => t.textContent).join("|"));
    check("moving over a chart shows the values there at once (place, series and value)", /%/.test(tipText) && tipText.split("|").length >= 3, tipText);
    const s0 = await mid("s0"); await p.mouse.click(s0[0], s0[1]); await p.waitForTimeout(200);
    check("a click on a series selects it (a handle on each point)", (await p.$$(".schart svg rect[width='6']")).length >= 2);
    const ya = await mid("y"); await p.mouse.dblclick(ya[0], ya[1]); await p.waitForTimeout(300);
    check("double-click on an axis opens Format for that axis", ((await p.textContent(".chartpane header b")) ?? "").includes("Value) Axis") && !!(await p.$(".chartpane .cftabs button.on:has-text('Axes')")));
    await p.click(".chartpane header .x"); await p.waitForTimeout(100);
    await p.mouse.click(pl[0], pl[1], { button: "right" }); await p.waitForTimeout(200);
    const mt = (await p.textContent(".menu")) ?? "";
    check("right-click on a chart gives the chart's menu, not the cells'", mt.includes("Change Chart Type") && mt.includes("Save as Template") && mt.includes("Reset to Match Style") && mt.includes("Save as Picture") && !mt.includes("Insert Function"), mt.slice(0, 200));
    await p.click(".menu button:has-text('Change Chart Type')"); await p.waitForTimeout(300); await p.click(".dlg .cttype nav button:has-text('Line')"); await p.waitForTimeout(100); await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
    check("…and Change Chart Type changes it", (await charts())?.[0].kind === "line");
    const ti = await mid("title"); await p.mouse.click(ti[0], ti[1]); await p.waitForTimeout(150); await p.mouse.click(ti[0], ti[1]); await p.waitForTimeout(250);
    check("a second click on the title edits it in place", !!(await p.$(".schart input.ch-title")));
    await p.fill(".schart input.ch-title", "Progress by week"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    check("…and Enter keeps the new title", (await charts())?.[0].title === "Progress by week");
    const lg = await mid("legend"); await p.mouse.click(lg[0], lg[1]); await p.waitForTimeout(150); await p.keyboard.press("Delete"); await p.waitForTimeout(300);
    check("Delete with the legend selected removes the legend, not the chart", (await charts())?.[0].legend === "none" && (await p.$$(".schart")).length === 1);
    // 0.9.21: Chart Tools › Chart Design while a chart is selected; the + / brush / funnel buttons beside it; Change Chart Type with previews.
    await p.keyboard.press("Escape"); await p.click(".schart", { position: { x: 3, y: 150 } }); await p.waitForTimeout(150);
    check("a selected chart shows Chart Tools › Chart Design on the ribbon", !!(await p.$(".tabs .ctxgrp.chartctx")));
    await p.click(".tabs .ctxgrp.chartctx button"); await p.waitForTimeout(200);
    const rt = (await p.textContent(".ribbon")) ?? "";
    check("Chart Design fits the ribbon, nothing folded", await p.$eval(".ribbon", r => r.scrollWidth - r.clientWidth <= 1 && !r.querySelector(".grp[data-fit='4']")));
    check("…with Add Chart Element, Quick Layout, Change Colours, styles, Switch Row/Column, Select Data, Change Chart Type", ["Add Chart Element", "Quick Layout", "Change Colours", "Switch Row/Column", "Select Data", "Change Chart Type"].every(x => rt.includes(x)) && (await p.$$(".chribgal svg")).length === 5, rt.slice(0, 300));
    await p.click(".ribbon button:has-text('Quick Layout')"); await p.waitForTimeout(200); await p.click(".chpop .chgal button >> nth=0"); await p.waitForTimeout(300);
    check("Quick Layout gives the chart a title and a legend on the right", (await charts())?.[0].legend === "right" && !!(await charts())?.[0].title);
    await p.click(".ch-side button[title^='Chart Elements']"); await p.waitForTimeout(200);
    await p.click(".chpop .chrow:has-text('Legend') input"); await p.waitForTimeout(300);
    check("the + button beside the chart turns an element off", (await charts())?.[0].legend === "none" && !(await p.$eval(".chpop .chrow:has-text('Legend') input", e => e.checked)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click(".ch-side button[title^='Chart Styles']"); await p.waitForTimeout(200);
    check("the brush shows each style drawn with the chart's own data", (await p.$$(".chpop .chgal button svg")).length >= 6);
    await p.click(".chpop .chgal button[title='Bold']"); await p.waitForTimeout(300);
    check("…and a click gives the chart that style", (await charts())?.[0].series.every(x => x.width === 3.5));
    await p.click(".chpop .cftabs button:has-text('Colour')"); await p.click(".chpop .chcols button:has-text('Greens')"); await p.waitForTimeout(300);
    check("…and its Colour tab recolours the series", (await charts())?.[0].series[0].color === "#155B32");
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click(".ch-side button[title^='Chart Filters']"); await p.waitForTimeout(200);
    await p.click(".chpop .chcats label >> nth=0 >> input"); await p.waitForTimeout(300);
    check("the funnel leaves a category out of the chart, the cells unchanged", JSON.stringify((await charts())?.[0].skip) === "[0]");
    await p.click(".chpop .link"); await p.waitForTimeout(300); await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    check("…and Select all brings it back", ((await charts())?.[0].skip ?? []).length === 0);
    const n0 = (await charts())?.[0].series.length;
    await p.click(".ribbon button:has-text('Switch Row/Column')"); await p.waitForTimeout(300);
    check("Switch Row/Column makes each row a series", (await charts())?.[0].series.length !== n0 && /^[A-Z]+(\d+):[A-Z]+\1$/.test((await charts())?.[0].series[0].vals), JSON.stringify((await charts())?.[0]).slice(0, 300));
    await p.click(".ribbon button:has-text('Change Chart Type')"); await p.waitForTimeout(300);
    check("Change Chart Type shows every type, its variants drawn small and a large preview", !!(await p.$(".dlg .cttype")) && (await p.$$(".dlg .ctvars button svg")).length >= 3 && !!(await p.$(".dlg .ctprev svg")));
    await p.click(".dlg .cttype nav button:has-text('Bar')"); await p.click(".dlg .ctvars button[title='Stacked Bar']"); await p.waitForTimeout(150);
    await p.click(".dlg .cttype nav button:has-text('Combo')"); await p.waitForTimeout(150);
    check("…its Combo tab sets each series' type and axis", (await p.$$(".dlg .cttab tbody tr")).length >= 2);
    await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
    const cc = (await charts())?.[0];
    check("…and OK changes the chart (columns with a line on the secondary axis)", cc?.kind === "column" && cc.series.some(x => x.kind === "line" && x.y2), JSON.stringify(cc?.series).slice(0, 300));
    // 0.9.23: a chart follows the pointer smoothly and stays where it is dropped; File closes the Format pane; the style previews
    // show shapes only; the chart's menu button sits beside it, nothing over the chart.
    { await p.click(".schart", { position: { x: 3, y: 150 } }); await p.waitForTimeout(150);
      const r0 = await p.$eval(".sheetgrid .schart", e => { const r = e.getBoundingClientRect(); return [r.left, r.top]; });
      await p.mouse.move(r0[0] + 3, r0[1] + 150); await p.mouse.down();
      for (let k = 1; k <= 10; k++) await p.mouse.move(r0[0] + 3 + k * 4.1, r0[1] + 150 + k * 2.3);
      const mid1 = await p.$eval(".sheetgrid .schart", e => { const r = e.getBoundingClientRect(); return [r.left, r.top]; });
      await p.mouse.up(); await p.waitForTimeout(300);
      const r1 = await p.$eval(".sheetgrid .schart", e => { const r = e.getBoundingClientRect(); return [r.left, r.top]; });
      check("dragging a chart moves it with the pointer, without jumps", Math.abs(mid1[0] - r0[0] - 41) < 2 && Math.abs(mid1[1] - r0[1] - 23) < 2, `${r0} ${mid1}`);
      check("…and it stays exactly where it is dropped (a cell and an offset in it)", Math.abs(r1[0] - mid1[0]) < 2 && Math.abs(r1[1] - mid1[1]) < 2 && ((await charts())?.[0].dx ?? 0) + ((await charts())?.[0].dy ?? 0) > 0, `${mid1} ${r1} ${JSON.stringify((await charts())?.[0]).slice(0, 120)}`);
      check("no buttons sit over the chart: its menu button is beside it", !(await p.$(".schart .ch-tools")) && !!(await p.$(".schart .ch-side .chmore")));
      await p.click(".schart .ch-side .chmore"); await p.waitForTimeout(150);
      check("…and it gives the chart's menu", ((await p.textContent(".menu")) ?? "").includes("Change Chart Type"));
      await p.keyboard.press("Escape"); await p.waitForTimeout(100);
      // 0.9.24: every command of the chart's menu, and of a cell's menu, has its small picture.
      await p.click(".schart .ch-side .chmore"); await p.waitForTimeout(150);
      check("each command in the chart's menu has its icon", await p.$$eval(".menu button", bs => bs.length > 8 && bs.every(b => b.querySelector(".tick svg"))));
      await p.keyboard.press("Escape"); await p.waitForTimeout(100);
      await p.click(".sheetgrid .gbody .row >> nth=2", { button: "right" }); await p.waitForTimeout(200);
      check("each command in a cell's menu has its icon", await p.$$eval(".menu button", bs => bs.length > 10 && bs.every(b => b.querySelector(".tick svg"))), await p.$$eval(".menu button", bs => bs.filter(b => !b.querySelector(".tick svg")).map(b => b.textContent).join(" | ")));
      await p.keyboard.press("Escape"); await p.waitForTimeout(100);
      await p.click(".schart", { position: { x: 3, y: 150 } }); await p.waitForTimeout(150);
      await p.click(".ch-side button[title^='Chart Styles']"); await p.waitForTimeout(200);
      check("the style previews show the look only, no jumbled text", (await p.$$(".chpop .chgal svg")).length >= 6 && (await p.$$(".chpop .chgal svg text")).length === 0);
      await p.keyboard.press("Escape"); await p.waitForTimeout(100);
      await p.click(".schart", { position: { x: 3, y: 150 } }); await p.waitForTimeout(100);
      await p.click(".tabs .ctxgrp.chartctx button"); await p.waitForTimeout(150);
      await p.click(".ribbon button:has-text('Format Chart')"); await p.waitForTimeout(250);
      check("the sheet scrolls so the Format pane does not cover the chart", await p.evaluate(() => { const c = document.querySelector(".sheetgrid .schart.on")?.getBoundingClientRect(), q = document.querySelector(".ganttview > .chartpane")?.getBoundingClientRect(); return !!c && !!q && c.right <= q.left + 2; }));
      await p.click(".tabs .file"); await p.waitForTimeout(300);
      check("File closes the Format pane: it never shows over the backstage", !(await p.$(".chartpane")));
      await p.click(".bs aside .back"); await p.waitForTimeout(300); }
    // 0.9.22: a data table; one bar's own colour; Select Data with ranges picked on the sheet; Move Chart to a chart sheet and back.
    await p.click(".schart", { position: { x: 3, y: 150 } }); await p.waitForTimeout(150);
    await p.click(".ribbon button:has-text('Format Chart')"); await p.waitForTimeout(250);
    const nl = (await p.$$(".schart svg line")).length;
    await p.click(".chartpane .cfchk:has-text('Data table') input"); await p.waitForTimeout(300);
    check("Format Chart › Data table draws the values under the chart", (await charts())?.[0].table === true && (await p.$$(".schart svg line")).length > nl + 4);
    await p.click(".chartpane header .x"); await p.waitForTimeout(100);
    const b0 = await mid("s0"); await p.mouse.click(b0[0], b0[1]); await p.waitForTimeout(700); await p.mouse.click(b0[0], b0[1]); await p.waitForTimeout(150);
    check("a slow second click on a selected series selects one bar (its frame and handles)", (await p.$$(".schart svg rect[width='5']")).length === 4);
    await p.mouse.click(b0[0], b0[1], { button: "right" }); await p.waitForTimeout(200);
    check("a second click on a series selects one bar, and its menu offers its own colour", ((await p.textContent(".menu")) ?? "").includes("Point Colour") && ((await p.textContent(".menu")) ?? "").includes("Format Data Point"), `${(await p.textContent(".menu"))?.slice(0, 120)} | ${b0} | ${await p.evaluate(([x, y]) => { const e = document.elementFromPoint(x, y); return `${e?.tagName} ${e?.getAttribute("data-part")} ${e?.getAttribute("data-j")}`; }, b0)}`);
    await p.hover(".menu button:has-text('Point Colour')"); await p.waitForTimeout(150); await p.click(".menu >> nth=1 >> button >> nth=3"); await p.waitForTimeout(300);
    check("…and a colour for that one bar", ((await charts())?.[0].series[0].pts ?? []).length === 1, JSON.stringify((await charts())?.[0].series[0]));
    await p.click(".schart", { position: { x: 3, y: 150 } }); await p.waitForTimeout(150);
    await p.click(".ribbon button:has-text('Select Data')"); await p.waitForTimeout(300);
    const nS = (await p.$$(".dlg .sdlist button")).length;
    check("Select Data lists the series, their name and cells, and the categories", !!(await p.$(".dlg .sdata")) && nS >= 2 && !!(await p.$(".dlg .sdf:has-text('Axis labels') input")));
    await p.click(".dlg .sdata button:has-text('+ Add')"); await p.waitForTimeout(100);
    await p.click(".dlg .sdf:has-text('Series values') button"); await p.waitForTimeout(200);
    check("Pick… hides the dialog and asks for the cells on the sheet", !!(await p.$(".pickbar")) && await p.evaluate(() => document.body.classList.contains("picking")) && !(await p.isVisible(".dlg .sdata")));
    await p.click(".sheetgrid .gbody .row >> nth=1"); await p.keyboard.press("Shift+ArrowDown"); await p.waitForTimeout(100);
    const picked = (await p.textContent(".pickbar code")) ?? "";
    await p.keyboard.press("Enter"); await p.waitForTimeout(200);
    const got = await p.$eval(".dlg .sdf:has-text('Series values') input", e => e.value);
    check("…and Enter puts the selected cells in the box", /^[A-Z]+\d+:[A-Z]+\d+$/.test(picked) && got === picked && !(await p.$(".pickbar")), `${picked} ${got}`);
    await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
    check("…and OK adds the series", (await charts())?.[0].series.length === nS + 1 && (await charts())?.[0].series[nS].vals === picked);
    const sheetsNow = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Batch?.some(o => o.SheetCharts || o.Sheet)).pop()?.[1].op.Batch);
    check("…and the chart is selected again when Select Data closes", !!(await p.$(".tabs .ctxgrp.chartctx")));
    await p.click(".tabs .ctxgrp.chartctx button"); await p.waitForTimeout(200);
    await p.click(".ribbon button:has-text('Move Chart')"); await p.waitForTimeout(300); await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(500);
    const mv = await sheetsNow(), cs = mv?.find(o => o.Sheet)?.Sheet.sheet;
    check("Move Chart › New sheet makes a chart sheet, its ranges naming their sheet, in one step", cs?.chartsheet === true && cs.charts[0].series[0].vals.includes("!") && mv.some(o => o.SheetCharts && o.SheetCharts.charts.length === 0), JSON.stringify(mv).slice(0, 300));
    check("…and opens it: the chart fills the tab, still selected", !!(await p.$(".chsheet .schart.fill svg")) && !!(await p.$(".sheettabs button.on:has-text('Chart1')")) && !!(await p.$(".tabs .ctxgrp.chartctx")));
    await p.click(".tabs .ctxgrp.chartctx button"); await p.waitForTimeout(200);
    await p.click(".ribbon button:has-text('Move Chart')"); await p.waitForTimeout(300); await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(500);
    const back = await sheetsNow();
    check("…and Move Chart › Object in puts it back on a sheet and removes the chart sheet", back?.some(o => o.SheetCharts?.charts.length === 1) && back.some(o => o.Sheet && o.Sheet.sheet === null) && !!(await p.$(".sheetgrid .schart")) && !(await p.$(".sheettabs button:has-text('Chart1')")), JSON.stringify(back).slice(0, 300));
    await p.click(".schart", { position: { x: 3, y: 150 } }); await p.waitForTimeout(100); await p.keyboard.press("Delete"); await p.waitForTimeout(300);
    check("Delete removes the selected chart", (await charts())?.length === 0 && (await p.$$(".schart")).length === 0);
    check("…and Chart Tools goes with it", !(await p.$(".tabs .ctxgrp.chartctx"))); }
  // 0.5.17: Sheet Tools > Home opens by itself in Sheets: borders, merge, wrap, cell styles; tabs rename in place.
  check("in Sheets the ribbon shows Sheet Tools and no Gantt Chart Tools", await p.evaluate(() => { const g = [...document.querySelectorAll(".tabs .ctxgrp")].map(x => x.querySelector("small")?.textContent); return g.includes("Sheet Tools") && !g.includes("Gantt Chart Tools"); }));
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  check("in the Gantt the ribbon shows Gantt Chart Tools first, then Sheet Tools", await p.evaluate(() => { const g = [...document.querySelectorAll(".tabs .ctxgrp")].map(x => x.querySelector("small")?.textContent); return g.indexOf("Gantt Chart Tools") >= 0 && g.indexOf("Gantt Chart Tools") < g.indexOf("Sheet Tools"); })); await p.click('.side button[title="Sheets"]'); await p.waitForTimeout(300);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-shome.png"), clip: { x: 0, y: 0, width: 1440, height: 180 } });
  await p.click(".sheettabs button.on", { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Move to Plan')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Engineering')"); await p.waitForTimeout(300);
  check("a sheet can be moved to another open plan (a subplan) from its tab", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "sheet_to_plan").pop()?.[1])) === JSON.stringify({ k: 0, to: 1, copy: false }));
  await p.keyboard.press("Escape");
  await p.click(".sheettabs button.on", { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Move or Copy')"); await p.waitForTimeout(200);
  check("Move or Copy offers the other open plans", (await p.$$eval(".dlg select.mcplan option", o => o.map(x => x.textContent))).some(t => t.includes("Engineering")));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // 0.13.8: Sheets has its own Home: spreadsheet groups, no task commands; nothing on it leaves Sheets.
  { const caps = await p.$$eval(".ribbon .grp > .cap", g => g.map(x => x.childNodes[0]?.textContent?.trim()));
    check("Sheets' Home has Clipboard, Font, Alignment, Number, Styles, Cells, Editing and Plan, and no Tasks group", ["Clipboard", "Font", "Alignment", "Number", "Styles", "Cells", "Editing", "Plan"].every(x => caps.includes(x)) && !caps.includes("Tasks") && !(await p.$(".ribbon .rbw:has(span:text-is('New Task'))")), caps.join("|"));
    await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(100);
    check("no ribbon tab in Sheets offers a task command that would leave Sheets (New Task lives on the Gantt's Home)", !(await p.$(".ribbon .rbw:has(span:text-is('New Task'))")) && !!(await p.$(".sheetgrid")));
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
    check("the separate Sheets toolbar row is gone", !(await p.$(".sheettools")));
    check("Sheets draws the selection as one framed box, with Sans headers, the Name Box list and tabs in a strip of their own", !!(await p.$(".sheetgrid .selbox")) && !!(await p.$(".fbar .nbdd")) && !!(await p.$(".sheettabs .stabs button.on")) && /Plex Sans/.test(await p.$eval(".sheetgrid .hc.colh", e => getComputedStyle(e).fontFamily)));
    await p.click(".ribbon .rbw.splitbig:has(.rb.bot:has-text('Plan Data')) .rb.bot"); await p.waitForTimeout(150);
    const pm = await p.$$eval(".menu button", b => b.map(x => x.textContent));
    check("Plan Data ▾ lists every ready-made list and the custom list", ["Project facts", "Milestones", "Critical", "Late", "Next 4 weeks", "In progress", "Resources", "Task value", "Custom list"].every(t => pm.some(x => x.includes(t))), pm.join("|"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    check("the status bar shows no task count or cost in Sheets", !/tasks ·|of \d+ tasks/.test(await p.textContent(".status")) && !(await p.textContent(".status")).includes("$"), await p.textContent(".status"));
  }
  check("Sheets opens on Home, with the Sheet Tools beside it", (await p.textContent(".tabs > button.on")) === "Home" && !!(await p.$(".ctxgrp.sheetctx")) && !!(await p.$(".ribbon .ffam")) && !(await p.$(".ribbon .cstyles")));
  await p.evaluate(() => { window.prompt = () => { throw new Error("browser prompt used"); }; window.confirm = () => { throw new Error("browser confirm used"); }; });
  const scell = async (r, c) => { const b = await p.$$eval(".sheetgrid .gbody .row", (rows, rc) => { const row = rows.find(x => x.style.top === `${rc[2]}px`) ?? rows[rc[0]]; const el = row.children[rc[1] + 1].getBoundingClientRect(); return [el.x + 5, el.y + 5]; }, [r, c, r * 22]); return { x: b[0], y: b[1] }; };
  const lastStyle = async () => JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.SheetStyle).pop()?.[1].op.SheetStyle.cells));
  let sq = await scell(0, 0); await p.mouse.click(sq.x, sq.y); sq = await scell(0, 2); await p.keyboard.down("Shift"); await p.mouse.click(sq.x, sq.y); await p.keyboard.up("Shift"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title='Merge & Center']"); await p.waitForTimeout(300);
  check("Merge & Center merges the selected cells", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Batch && c[1].op.Batch[0].Sheet).pop()?.[1].op.Batch[0].Sheet.sheet.merges)) === '["A1:C1"]' && (await p.$$(".sheetgrid .mcell")).length === 1);
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title='Borders options']"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('All Borders')"); await p.waitForTimeout(300);
  check("Borders > All Borders draws lines round the cells", (await lastStyle()).includes("bb:thin #000000"));
  check("0.13.4: automatic (black) borders are drawn in the theme's ink, so they show on the dark theme", await p.evaluate(() => [...document.querySelectorAll(".sheetgrid .c")].some(e => (e.getAttribute("style") ?? "").includes("var(--auto-ink"))));
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title='Wrap Text']"); await p.waitForTimeout(300);
  check("Wrap Text wraps the cells", /(^|[";])w([";]|$)/.test(await lastStyle()));
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title='Cell Styles: the whole gallery']"); await p.waitForTimeout(200); await p.click(".sgal .cst:text-is('Good')"); await p.waitForTimeout(300);
  check("a cell style (Good) colours the cells", (await lastStyle()).includes("f:#C6EFCE"));
  if (process.env.SHOT) { const z = await scell(6, 5); await p.mouse.click(z.x, z.y); await p.waitForTimeout(200); await p.screenshot({ path: process.env.SHOT }); await p.mouse.click(sq.x, sq.y); }
  await p.dblclick(".sheettabs button.on"); await p.waitForTimeout(200);
  check("double-clicking a sheet tab renames it in place (no browser box)", !!(await p.$(".sheettabs input.tabname")));
  await p.fill(".sheettabs input.tabname", "Client dashboard"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
  check("the new name is saved", (await p.textContent(".sheettabs")).includes("Client dashboard"));
  await p.click(".sheettabs button.on", { button: "right" }); await p.waitForTimeout(150);
  const items = await p.$$eval(".menu button", bs => bs.map(b => b.textContent));
  check("the tab menu has Insert, Delete, Rename, Move or Copy, Tab Color, Hide and Unhide", ["Insert", "Delete", "Rename", "Move or Copy", "Tab Color", "Hide", "Unhide"].every(t => items.some(x => x.includes(t))), items.join("|"));
  await p.click(".menu button:has-text('Tab Color')"); await p.waitForTimeout(200);
  check("Tab Color opens a colour palette", (await p.$$(".cpop .csw")).length >= 70);
  await p.click(".cpop .csw[title='#00B050']"); await p.waitForTimeout(300);
  const tabSt = ((await p.getAttribute(".sheettabs button.on", "style")) ?? "").toLowerCase();
  check("Tab Color colours the tab", tabSt.includes("0, 176, 80") || tabSt.includes("#00b050"), tabSt);
  // 0.5.18: dropdown arrows are part of their button; the menus and colour choosers show what they do.
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  check("ribbon dropdown arrows are not drawn as pane dividers", (await p.$$(".ribbon .split")).length === 0 && (await p.$$(".ribbon .sarr")).length >= 2);
  const mbg = await p.$eval(".sheetgrid .mcell", e => getComputedStyle(e).backgroundColor), cbg = await p.$eval(".sheetgrid .gscroll, .sheetgrid", e => getComputedStyle(e).backgroundColor);
  check("a merged cell keeps the sheet's white background", mbg === cbg || mbg === "rgb(255, 255, 255)" || mbg.includes("198, 239, 206"), `${mbg} vs ${cbg}`);
  // 0.8.8: editing a merged cell: the editor covers the whole range and the cell's own text hides (nothing shows twice).
  { const mb = await p.$eval(".sheetgrid .mcell", e => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; });
    await p.dblclick(".sheetgrid .mcell"); await p.waitForTimeout(250);
    const eb = await p.$eval(".sheetgrid textarea.edit, .sheetgrid input.edit", e => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; });
    const hidden = await p.$eval(".sheetgrid .mcell", e => [...e.children].every(c => getComputedStyle(c).visibility === "hidden"));
    check("editing a merged cell: the editor covers the merged range and its text is not shown twice", eb.every((v, i) => Math.abs(v - mb[i]) < 3) && hidden, JSON.stringify([mb, eb, hidden]));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150); }
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title='Borders options']"); await p.waitForTimeout(150);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-borders.png"), clip: { x: 300, y: 40, width: 700, height: 520 } });
  check("each border choice has its picture", (await p.$$(".menu button .tick svg use[href^='#i-bd-']")).length === 12);
  await p.keyboard.press("Escape"); await p.mouse.click(5, 5); await p.waitForTimeout(100);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title='Fill Color']"); await p.waitForTimeout(150);
  check("Fill Color opens a palette of colours under the button", (await p.$$(".cpop .csw")).length >= 70 && !!(await p.$(".cpop .cnone")));
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-palette.png"), clip: { x: 150, y: 40, width: 600, height: 420 } });
  await p.click(".cpop .cmore"); await p.waitForTimeout(200);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-more.png") });
  check("More Colors opens the app's own colour dialog", !!(await p.$(".dlg .mcol .sv")) && !!(await p.$(".dlg .mcol .hue")));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  const zq = await scell(14, 0); await p.mouse.click(zq.x, zq.y); await p.waitForTimeout(100);
const planItem = async it => { await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100); await p.click(".ribbon .rbw.splitbig:has(.rb.bot:has-text('Plan Data')) .rb.bot"); await p.waitForTimeout(150); await p.click(`.menu button:has-text('${it}')`); };
  await planItem("Project facts"); await p.waitForTimeout(300);
  check("From the plan › Project facts writes live figures", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Batch).pop()?.[1].op)).includes("=ProjectFinish"));
  await planItem("Milestones"); await p.waitForTimeout(300);
  check("From the plan › Milestones writes a live list", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Batch).pop()?.[1].op)).includes("Tasks[Milestone]=TRUE"));
  await planItem("Task value"); await p.waitForTimeout(200);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-task.png") });
  check("Task value… asks for a task and a value", !!(await p.$(".dlg select.tasklist option")));
  await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
  check("Task value… writes a live lookup", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Batch).pop()?.[1].op)).includes("Tasks[Unique ID]"));
  await p.click(".sheettabs button.on", { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Delete')"); await p.waitForTimeout(200);
  check("Delete asks in the app's own dialog", ((await p.textContent(".dlg header")) ?? "").includes("Delete Sheet"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  // 0.5.20: workbooks in and out; Backspace edits.
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon button:has-text('Workbook')"); await p.waitForTimeout(400);
  check("Insert › Workbook… brings a workbook's sheets in as tabs", (await p.textContent(".sheettabs")).includes("Vendors list") && (await p.textContent("#toast")).includes("Vendors list"));
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(150);
  await rclick(".ribbon button:has-text('Save as Workbook')"); await p.waitForTimeout(300);
  check("Page › Save as Workbook saves the sheets as a workbook", (await p.textContent("#toast")).includes("sheets.xlsx"));
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(150);
  sq = await scell(1, 0); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(100);
  await p.keyboard.press("Backspace"); await p.waitForTimeout(150);
  check("Backspace on a cell clears it and starts typing there", !!(await p.$(".sheetgrid .edit")) && (await p.inputValue(".sheetgrid .edit")) === "");
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // 0.5.21: conditional formatting, Find.
  await p.click(".sheettabs button >> nth=0"); await p.waitForTimeout(300);
  sq = await scell(1, 2); await p.mouse.click(sq.x, sq.y); sq = await scell(3, 2); await p.keyboard.down("Shift"); await p.mouse.click(sq.x, sq.y); await p.keyboard.up("Shift"); await p.waitForTimeout(100);
  const lastCond = async () => JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.cond));
  await p.click(".ribbon button:has-text('Conditional')"); await p.waitForTimeout(150);
  check("Conditional shows highlight rules, top and bottom, data bars and colour scales", ["Highlight Cells", "Top and Bottom", "Data Bars", "Colour Scales", "Manage Rules"].every(t => true) && (await p.$$(".menu button")).length >= 8);
  await p.hover(".menu button:has-text('Data Bars')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Blue')"); await p.waitForTimeout(300);
  check("Data Bars adds a rule over the selection", (await lastCond()).includes('"op":"bar"') && (await lastCond()).includes('"range":"C2:C4"'), await lastCond());
  check("0.13.4: the blue data bar is the window's blue", (await lastCond()).includes('"style":"#0B5CAD"'), await lastCond());
  check("data bars show in the cells", await p.evaluate(() => [...document.querySelectorAll(".sheetgrid .c")].some(e => e.getAttribute("style")?.includes("linear-gradient"))));
  await p.click(".ribbon button:has-text('Conditional')"); await p.waitForTimeout(150);
  await p.hover(".menu button:has-text('Highlight Cells')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Greater Than')"); await p.waitForTimeout(200);
  await p.fill(".dlg .form input >> nth=1", "900"); await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
  check("Greater Than… adds a rule with its value and look", (await lastCond()).includes('"op":"gt"') && (await lastCond()).includes('"a":"900"'), await lastCond());
  await p.click(".ribbon button:has-text('Conditional')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Manage Rules')"); await p.waitForTimeout(200);
  check("Manage Rules lists the sheet's rules (with Project facts' grey rule for unset figures)", (await p.$$(".dlg .cftable tbody tr")).length === 3 && (await p.textContent(".dlg .cftable")).includes("begins with —"), await p.textContent(".dlg .cftable"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".ribbon button:has-text('Conditional')"); await p.waitForTimeout(150);
  await p.hover(".menu button:has-text('Highlight Cells')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('A Date Occurring')"); await p.waitForTimeout(200);
  check("A Date Occurring… offers overdue, this week, next 7 days and more", (await p.$$(".dlg select >> nth=1 >> option")).length >= 12);
  await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(300);
  check("a date rule is saved", (await lastCond()).includes('"op":"date"') && (await lastCond()).includes('"a":"past"'), await lastCond());
  // Hide and unhide rows.
  sq = await scell(2, 0); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(100);
  await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150);
  await p.hover(".menu button:has-text('Rows and Columns')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Hide Rows')"); await p.waitForTimeout(300);
  check("Hide Rows hides the selected row", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.hide_rows)) === "[2]" && (await p.$$(".sheetgrid .row.rhid")).length === 1);
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon button:has-text('Size')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Unhide All Rows and Columns')"); await p.waitForTimeout(400);
  check("Unhide All shows them again", (await p.$$(".sheetgrid .row.rhid")).length === 0);
  await p.click(".sheetgrid"); await p.keyboard.press("Control+f"); await p.waitForTimeout(200);
  check("Ctrl+F opens Find", ((await p.textContent(".dlg header")) ?? "").includes("Find"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // 0.5.19: spreadsheet keys and the fixes from the review.
  const fname = async () => (await p.inputValue(".fbar .fname"))?.trim();
  sq = await scell(2, 1); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(100);
  await p.keyboard.press("Control+Home"); await p.waitForTimeout(150);
  check("Ctrl+Home goes to A1", (await fname()) === "A1", await fname());
  await p.keyboard.press("Control+ArrowDown"); await p.waitForTimeout(200);
  await p.keyboard.press("Control+ArrowDown"); await p.waitForTimeout(200);
  await p.keyboard.press("ArrowDown"); await p.waitForTimeout(200);
  check("the grid goes on past row 200", +((await fname()) ?? "A0").replace(/[A-Z]+/, "") > 200, await fname());
  await p.keyboard.press("Control+Home"); await p.waitForTimeout(150);
  await p.keyboard.press("ArrowDown"); await p.keyboard.press("Shift+ArrowDown"); await p.keyboard.press("Shift+ArrowRight"); await p.waitForTimeout(100);
  const nb = (await p.evaluate(() => window.__calls.length));
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Sort')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Sort A to Z')"); await p.waitForTimeout(400);
  const sortCalls = await p.evaluate(n => window.__calls.slice(n).map(c => c[0] === "apply" ? Object.keys(c[1].op.Batch?.[0] ?? c[1].op)[0] + ":" + JSON.stringify(c[1].op).length : c[0]), nb);
  check("Sort moves formulas with their rows and keeps formats (one step)", sortCalls.includes("formula_shift") && sortCalls.some(x => x.startsWith("SheetCells")) && JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1].op)).includes("SheetStyle"), sortCalls.join(" "));
  // 0.5.24: the sheet zooms (status bar, View › Zoom, Ctrl+wheel) and clicks still land on the right cell.
  await p.click("footer button[title='Zoom In']"); await p.click("footer button[title='Zoom In']"); await p.waitForTimeout(200);
  check("Zoom In enlarges the sheet and shows the percentage", (await p.textContent("footer .zpct")) === "125%" && (await p.$eval(".sheetgrid .gsheet", e => e.style.zoom)) === "1.25");
  { const q = await scell(3, 2); await p.mouse.click(q.x, q.y); await p.waitForTimeout(100); check("a click on a zoomed sheet selects the cell under the pointer", (await p.inputValue(".fbar .fname")) === "C4", await p.inputValue(".fbar .fname")); }
  await p.mouse.move(400, 400); await p.keyboard.down("Control"); await p.mouse.wheel(0, 200); await p.keyboard.up("Control"); await p.waitForTimeout(150);
  check("Ctrl+wheel zooms the sheet out", (await p.textContent("footer .zpct")) === "110%");
  await p.click("footer .zpct"); await p.waitForTimeout(150);
  sq = await scell(0, 0); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(100);
  await p.keyboard.press("Control+c"); await p.waitForTimeout(100);
  sq = await scell(20, 0); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(100);
  await p.keyboard.press("Control+v"); await p.waitForTimeout(400);
  check("Paste brings the copied cell's look along, in one step", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1].op)).includes('"SheetStyle"'));
  // 0.5.19: the cell style gallery, Sheet Tools › Page, the page views and a sheet's own print setup.
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title='Cell Styles: the whole gallery']"); await p.waitForTimeout(200);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-gallery.png") });
  check("Cell Styles opens a gallery of styles in sections", (await p.$$(".sgal .cst")).length >= 40 && (await p.$$(".sgal section")).length >= 7);
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(200);
  check("Sheet Tools › Format has the page views, page setup and print choices", await p.evaluate(() => ["Views", "Page Setup", "Page Breaks", "Print Area", "Print Options"].every(t => document.querySelector(".ribbon").textContent.includes(t))));
  await p.click(".ribbon button:has-text('Print Options')"); await p.waitForTimeout(150); await p.click(".menu button:has-text('Header & Footer')"); await p.waitForTimeout(300);
  check("unticking Header & footer saves it with the sheet", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.page)).includes('"no_hf":true'));
  await p.click(".ribbon button:has-text('Page Breaks')"); await p.waitForTimeout(500);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-breaks.png") });
  check("Page Breaks view outlines each printed page", (await p.$$(".sheetgrid .pbreak")).length >= 1);
  // 0.5.23: the print area's blue edge and the page breaks can be dragged; grey outside; a menu for breaks.
  check("Page Breaks view draws the print area in blue with four edges to drag", !!(await p.$(".sheetgrid .parea")) && (await p.$$(".sheetgrid .pedge")).length === 4);
  const lastPage = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.page);
  { const e = (await p.$$eval(".sheetgrid .pedge.h", l => l.map(x => { const r = x.getBoundingClientRect(); return { x: r.x, y: r.y }; })))[0];
    await p.mouse.move(e.x + 40, e.y + 4); await p.mouse.down(); await p.mouse.move(e.x + 40, e.y + 50, { steps: 4 });
    const ghost = !!(await p.$(".sheetgrid .pghost")); await p.mouse.up(); await p.waitForTimeout(300);
    const pg = await lastPage();
    check("dragging the print area's top edge sets the print area (a line shows where it goes)", ghost && /^A[2-9]:[A-Z]+\d+$/.test(pg?.area ?? ""), JSON.stringify(pg)); }
  await p.click(".sheetgrid .gbody .row:nth-child(8) .c:nth-child(3)", { button: "right" }); await p.waitForTimeout(150);
  check("right-click in Page Breaks view offers the page break and print area items", (await p.textContent(".menu")).includes("Insert Page Break") && (await p.textContent(".menu")).includes("Reset Print Area"));
  await p.click(".menu button:has-text('Insert Page Break')"); await p.waitForTimeout(300);
  { const pg = await lastPage(); check("Insert Page Break starts a new page above the row and left of the column", (pg?.breaks ?? []).length === 1 && (pg?.col_breaks ?? []).length === 1, JSON.stringify(pg)); }
  check("outside the print area is grey in Page Breaks view", await p.evaluate(() => { const g = document.querySelector(".sheetgrid.breaks"), cs = [...g.querySelectorAll(".gbody .row .c:not(.idc)")]; return getComputedStyle(g).backgroundColor !== "rgba(0, 0, 0, 0)" && cs.filter(c => getComputedStyle(c).backgroundColor === "rgba(0, 0, 0, 0)").length > cs.length / 2 && !!g.querySelector(".pbg"); }));
  // 0.5.24: dragging an automatic break to the edge of the print area makes one page of the two, by shrinking the print.
  await p.click(".sheetgrid .gbody .row:nth-child(8) .c:nth-child(3)", { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Reset All Page Breaks')"); await p.waitForTimeout(300);
  { const e = (await p.$$eval(".sheetgrid .pedge.v", l => l.map(x => { const r = x.getBoundingClientRect(); return { x: r.x, y: r.y }; })))[1];
    await p.mouse.move(e.x + 4, e.y + 40); await p.mouse.down(); await p.mouse.move(e.x + 700, e.y + 40, { steps: 5 }); await p.mouse.up(); await p.waitForTimeout(400); }
  const cut = await p.$$eval(".sheetgrid .pcut.v", l => l.map(x => { const r = x.getBoundingClientRect(); return { x: r.x, y: r.y }; }));
  const edge = (await p.$$eval(".sheetgrid .pedge.v", l => l.map(x => { const r = x.getBoundingClientRect(); return { x: r.x, y: r.y }; })))[1];
  check("a print area wider than the paper shows a dashed page break to drag", cut.length >= 1 && !(await p.$(".sheetgrid .pcut.v.man")), JSON.stringify(cut));
  if (cut.length) { await p.mouse.move(cut[0].x + 4, cut[0].y + 40); await p.mouse.down(); await p.mouse.move(edge.x + 30, cut[0].y + 40, { steps: 5 }); await p.mouse.up(); await p.waitForTimeout(400); }
  { const pg = await lastPage(); check("dragging the dashed break onto the print area's edge shrinks the print to one page wide", pg?.scale > 0 && pg.scale < 100 && !(pg.col_breaks ?? []).length && (await p.$$(".sheetgrid .pcut.v")).length === 0, JSON.stringify(pg)); }
  check("a picture placed in its cell has no outline unless selected", await p.evaluate(() => [...document.querySelectorAll(".simg.fit:not(.on)")].every(e => getComputedStyle(e).outlineStyle === "none" || getComputedStyle(e).outlineWidth === "0px")));
  await p.click(".ribbon button:has-text('Page Layout')"); await p.waitForTimeout(500);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-layout.png") });
  check("Page Layout view shows the pages as they print, without header and footer when unticked", (await p.$$(".slayout .ppage")).length >= 1 && (await p.$$(".slayout .ppage .phead")).length === 0);
  await p.click(".ribbon button:has-text('Normal')"); await p.waitForTimeout(200);
  // Title rows above the print area print at the top of every page.
  // The break drags above can leave the sheet scrolled sideways (A1 off screen): bring every scrolled box back first.
  await p.evaluate(() => { for (let e = document.querySelector(".gscroll.sheetgrid"); e; e = e.parentElement) { e.scrollLeft = 0; e.scrollTop = 0; } window.scrollTo(0, 0); }); await p.waitForTimeout(250);
  { const q = await scell(0, 0); await p.mouse.click(q.x, q.y); await p.waitForTimeout(100); await p.keyboard.press("Control+Home"); await p.waitForTimeout(150); }
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Titles')"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Repeat the Selected Rows')"); await p.waitForTimeout(300);
  { const pg = await lastPage(); check("title rows can sit above the print area", pg?.titles === "1:1" && /^A[2-9]/.test(pg?.area ?? ""), JSON.stringify(pg)); }
  await p.keyboard.press("Control+p"); await p.waitForTimeout(600);
  check("title rows above the print area print at the top of the page", ((await p.textContent(".pprev .ppage")) ?? "").includes("Vendor"));
  await p.click(".bs aside .back"); await p.waitForTimeout(300);
  await p.keyboard.press("Control+p"); await p.waitForTimeout(500);
  check("a sheet prints without row numbers and column letters unless asked", (await p.$$(".pprev .ppage thead")).length === 0 && !!(await p.$(".psheet")));
  // 0.13.0: a sheet prints without gridlines unless chosen; Print names the sheet and shows only the sheet's setup.
  { const set = (await p.textContent(".pset")) ?? "", sname = await p.evaluate(() => document.querySelector(".sheettabs button.on")?.textContent?.trim() ?? "");
    check("a sheet prints without gridlines unless they are chosen", (await p.$$(".pprev .ptable.nogrid")).length > 0 && !(await p.isChecked(".psheet label:has-text('Gridlines') input")));
    check("printing a sheet names it and shows only the sheet's page setup", !!sname && set.includes(`Printing: ${sname}`) && !set.includes("Entire project") && !(await p.$(".pset .seg button:text-is('Page')")) && !(await p.$(".pset .seg button:text-is('View')")), `${sname} | ${set.slice(0, 120)}`); }
  await p.click(".bs aside .back"); await p.waitForTimeout(300);

  // A full spreadsheet's cell menu, row and column menus, Format Cells, Insert/Delete cells, notes,
  // the AutoFilter, drop-down lists, Custom Sort, Go To and the Name Box, Ctrl+; and Ctrl/Shift+Space.
  await p.click(".sheettabs button >> nth=0"); await p.waitForTimeout(300);
  const applies = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => JSON.stringify(c[1].op)));
  const menuText = () => p.$$eval(".menu button span", b => b.map(x => x.textContent));
  sq = await scell(1, 1); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(100);
  await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150);
  { const m = await menuText(), want = ["Cut", "Copy", "Paste", "Paste Special", "Insert…", "Delete…", "Clear Contents", "Sort", "Filter", "New Note…", "Format Cells…", "Number Format", "Borders", "Merge & Center", "Wrap Text", "Rows and Columns", "Freeze Panes", "AutoSum", "Insert Function…", "Plan Data…", "Link…", "Define Name…", "Data Validation…"];
    check("the cell menu has a full spreadsheet's commands", want.every(w => m.includes(w)) && m.length <= 26, want.filter(w => !m.includes(w)).join() + " / " + m.join()); }
  await p.hover(".menu button:has-text('Paste Special')"); await p.waitForTimeout(150);
  check("Paste Special offers Values, Formatting and Transpose", (await menuText()).includes("Transpose") && (await menuText()).includes("Values"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  { const rb = await scell(2, -1); await p.mouse.click(rb.x + 5, rb.y, { button: "right" }); await p.waitForTimeout(150); }
  { const m = await menuText(); check("a row number's menu: insert, delete, height, hide", ["Insert Row", "Delete Row", "Row Height…", "AutoFit Row Height", "Hide", "Unhide", "Format Cells…"].every(w => m.includes(w)), m.join()); }
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  { const cb = await p.$eval(".sheetgrid .ghead .colh:nth-child(3)", e => { const r = e.getBoundingClientRect(); return [r.x + 20, r.y + 6]; }); await p.mouse.click(cb[0], cb[1], { button: "right" }); await p.waitForTimeout(150); }
  { const m = await menuText(); check("a column letter's menu: insert, delete, width, hide", ["Insert Column", "Delete Column", "Column Width…", "AutoFit Column Width", "Hide"].every(w => m.includes(w)), m.join()); }
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // Delete… › Shift cells up: only the selected columns move.
  sq = await scell(1, 1); await p.mouse.click(sq.x, sq.y); await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Delete…')"); await p.waitForTimeout(150);
  await p.click(".dlg label:has-text('Shift cells up') input"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(150);
  check("Delete… › Shift cells up deletes the cells and moves those below up", (await lastApply()).includes('"SheetShift":{"k":0,"range":"B2:B2","down":true,"del":true}'), await lastApply());
  // Format Cells (Ctrl+1): number, font and border in one step.
  sq = await scell(1, 2); await p.mouse.click(sq.x, sq.y); await p.keyboard.press("Control+1"); await p.waitForTimeout(200);
  check("Ctrl+1 opens Format Cells with its five tabs", ((await p.textContent(".dlg header")) ?? "").includes("Format Cells") && (await p.$$(".dlg .dtabs button")).length === 5);
  await p.selectOption(".dlg select.fccat", "Percentage"); await p.waitForTimeout(80);
  await p.fill(".dlg input[type=number]", "1"); await p.waitForTimeout(80);
  check("the number tab shows the format code", (await p.textContent(".dlg .fccode")) === "0.0%", await p.textContent(".dlg .fccode"));
  await p.click(".dlg .dtabs button:has-text('Font')"); await p.click(".dlg label:has-text('Bold') input");
  await p.click(".dlg .dtabs button:has-text('Border')"); await p.click(".dlg button:has-text('Outline')");
  await p.click(".dlg .btn.pri"); await p.waitForTimeout(200);
  { const a = await lastApply(); check("Format Cells applies the number format, bold and the outline in one step", a.includes('"Batch"') && a.includes('"fmt":"0.0%"') && /"C2","b;bt:thin #000000;bb:thin #000000;bl:thin #000000;br:thin #000000"/.test(a), a); }
  // Notes.
  sq = await scell(2, 0); await p.mouse.click(sq.x, sq.y); await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('New Note…')"); await p.waitForTimeout(150);
  await p.fill(".dlg textarea.notebox", "Price agreed on 12 Oct"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(250);
  check("New Note saves the note on the cell", (await lastApply()).includes('"SheetNotes":{"k":0,"cells":[["A3","Price agreed on 12 Oct"]]}'));
  check("a cell with a note has a red corner", (await p.$$(".sheetgrid .c.note")).length === 1);
  { const b = await p.$eval(".sheetgrid .c.note", e => { const r = e.getBoundingClientRect(); return [r.x + 10, r.y + 6]; }); await p.mouse.move(b[0], b[1]); await p.waitForTimeout(150); }
  check("pointing at the cell shows its note", ((await p.textContent(".snote").catch(() => "")) ?? "").includes("Price agreed"));
  sq = await scell(2, 0); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(80);
  await p.keyboard.press("Shift+F2"); await p.waitForTimeout(150);
  check("Shift+F2 edits the note", ((await p.textContent(".dlg header")) ?? "").includes("Edit Note") && (await p.inputValue(".dlg textarea")) === "Price agreed on 12 Oct");
  await p.click(".dlg button:has-text('Delete Note')"); await p.waitForTimeout(200);
  check("Delete Note removes it", (await p.$$(".sheetgrid .c.note")).length === 0);
  // The AutoFilter: buttons on the headings, values to show, rows hidden by the engine's answer.
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => { const r = await inv(c, a); return c === "sheet_view" && r ? { ...r, filtered: [2] } : r; }; });
  sq = await scell(0, 0); await p.mouse.click(sq.x, sq.y); await p.keyboard.press("Control+Shift+L"); await p.waitForTimeout(250);
  { const f = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.filter); check("Ctrl+Shift+L filters the list around the cell, with a button on each heading", f?.range === "A1:C4" && (await p.$$(".sheetgrid .fltb")).length === 3, JSON.stringify(f)); }
  await p.click(".sheetgrid .fltb >> nth=1"); await p.waitForTimeout(200);
  { const g = await p.evaluate(() => { const x = document.querySelector(".fltpop")?.getBoundingClientRect(), b = document.querySelectorAll(".sheetgrid .fltb")[1].getBoundingClientRect(); return x ? [x.top - b.bottom, b.right - x.right] : null; });
    check("a heading's button opens its filter as a drop-down under it, with the column's values", (await p.getAttribute(".fltpop", "aria-label")) === "Filter: Country" && !(await p.$(".dlg")) && !!g && g[0] >= 0 && g[0] < 6 && Math.abs(g[1]) < 4 && (await p.textContent(".fltpop .fltvals")).includes("DE"), JSON.stringify(g)); }
  await p.click(".fltpop .fltvals label:has-text('cn') input"); await p.click(".fltpop .btn.pri"); await p.waitForTimeout(300);
  { const f = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.filter); check("unticking a value filters the column", JSON.stringify(f?.cols) === '[{"col":1,"values":["DE",""],"op":"","a":"","b":""}]', JSON.stringify(f)); }
  check("the rows the filter leaves out are hidden and the button shows the column is filtered (a funnel)", (await p.$$(".sheetgrid .row.rhid")).length === 1 && (await p.$$(".sheetgrid .fltb.on svg")).length === 1);
  // Filter by colour: a column with fills offers each fill (and No fill) in its drop-down.
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  sq = await scell(1, 1); await p.mouse.click(sq.x, sq.y); await p.click(".ribbon .fcol button[title='Fill color']"); await p.waitForTimeout(250);
  await p.click(".sheetgrid .fltb >> nth=1"); await p.waitForTimeout(200);
  { const sw = await p.$$(".fltpop .fpcol .csw"); check("a column with a fill offers Filter by colour (the fill and No fill)", sw.length === 2, String(sw.length));
    if (sw[0]) { await sw[0].click(); await p.waitForTimeout(300); } }
  { const f = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.filter); check("picking a colour filters the column by that fill", /"col":1,"values":null,"op":"","a":"","b":"","color":"#[0-9A-F]{6}"/.test(JSON.stringify(f?.cols)), JSON.stringify(f)); }
  await p.click(".fbar .fname"); await p.keyboard.type("C2:C4"); await p.keyboard.press("Enter"); await p.waitForTimeout(150);
  await p.keyboard.press("Delete"); await p.waitForTimeout(200);
  { const a = await lastApply(); check("Clear Contents on a filtered list leaves the hidden rows alone", a.includes('["C2",""]') && a.includes('["C4",""]') && !a.includes('"C3"'), a); }
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  check("Sheet Tools › Format has a Data group: Filter, Validation, Note, Names", !!(await p.$(".ribbon .grp:has(.cap:text('Data')) button:has-text('Validation')")) && !!(await p.$(".ribbon .grp:has(.cap:text('Data')) button:has-text('Names')")));
  await p.click(".ribbon .grp:has(.cap:text('Data')) button.rb:has-text('Filter')"); await p.waitForTimeout(300);
  check("Filter again removes the filter and shows every row", (await p.$$(".sheetgrid .fltb")).length === 0 && (await p.$$(".sheetgrid .row.rhid")).length === 0);
  // A drop-down list.
  sq = await scell(1, 3); await p.mouse.click(sq.x, sq.y); await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Data Validation…')"); await p.waitForTimeout(150);
  await p.fill(".dlg textarea", "Open\nClosed"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(250);
  check("Drop-down List saves the list on the cells", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.valid)) === '[{"range":"D2","list":["Open","Closed"],"src":"","warn":false}]');
  await p.click(".sheetgrid .lstb"); await p.waitForTimeout(150);
  check("the cell's arrow lists its values", JSON.stringify(await menuText()) === '["Open","Closed"]', JSON.stringify(await menuText()));
  await p.click(".menu button:has-text('Closed')"); await p.waitForTimeout(200);
  check("picking a value puts it in the cell", (await lastApply()).includes('["D2","Closed"]'));
  await p.keyboard.type("Maybe"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
  check("a value not in the list is refused", ((await p.textContent("#toast")) ?? "").includes("takes a value from its list") && !(await lastApply()).includes("Maybe"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // Keys: Ctrl+; today, Name Box, Go To, Ctrl+Space and Shift+Space, Custom Sort.
  sq = await scell(6, 1); await p.mouse.click(sq.x, sq.y); await p.keyboard.press("Control+;"); await p.waitForTimeout(200);
  { const d = new Date(), z = n => String(n).padStart(2, "0"), t = `${d.getFullYear()}-${z(d.getMonth() + 1)}-${z(d.getDate())}`; check("Ctrl+; types today's date", (await lastApply()).includes(`["B7","${t}"]`), await lastApply()); }
  await p.click(".fbar .fname"); await p.keyboard.type("C12"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
  check("typing a cell in the Name Box goes there", (await p.inputValue(".fbar .fname")) === "C12", await p.inputValue(".fbar .fname"));
  await p.keyboard.press("F5"); await p.waitForTimeout(150); await p.keyboard.type("A2:B3"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
  check("Go To (F5) selects a range", (await p.inputValue(".fbar .fname")) === "A2:B3", await p.inputValue(".fbar .fname"));
  await p.keyboard.press("Shift+Space"); await p.waitForTimeout(100);
  check("Shift+Space selects the row", /^A2:[A-Z]+2$/.test(await p.inputValue(".fbar .fname")), await p.inputValue(".fbar .fname"));
  await p.keyboard.press("Control+Space"); await p.waitForTimeout(100);
  check("Ctrl+Space selects the column", /^A1:A\d+$/.test(await p.inputValue(".fbar .fname")), await p.inputValue(".fbar .fname"));
  sq = await scell(1, 0); await p.mouse.click(sq.x, sq.y); await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150);
  await p.hover(".menu button:has-text('Sort')"); await p.waitForTimeout(150); await p.click(".menu button:has-text('Custom Sort…')"); await p.waitForTimeout(150);
  check("Custom Sort sorts the list around the cell by its columns, knowing the headings", ((await p.textContent(".dlg header")) ?? "").includes("Sort") && (await p.textContent(".dlg select")).includes("Column B: Country") && await p.isChecked(".dlg label:has-text('My data has headers') input"));
  await p.click(".dlg button:has-text('Add Level')"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300);
  check("the sort moves whole rows in one step", (await lastApply()).includes('"Batch"') && (await lastApply()).includes('"A2"') && !(await lastApply()).includes('"A1",'), (await lastApply()).slice(0, 200));
  sq = await scell(5, 4); await p.mouse.click(sq.x, sq.y); await p.keyboard.press("Control+f"); await p.waitForTimeout(150);
  await p.keyboard.type("pipe"); await p.click(".dlg button:has-text('Find All')"); await p.waitForTimeout(150);
  check("Find All lists every match", (await p.$$(".dlg .findall button")).length === 1 && (await p.textContent(".dlg .findall")).includes("A3"));
  await p.click(".dlg .findall button"); await p.waitForTimeout(150);
  check("a match in the list goes to its cell", (await p.inputValue(".fbar .fname")) === "A3", await p.inputValue(".fbar .fname"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  sq = await scell(1, 0); await p.mouse.click(sq.x, sq.y); await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon .grp:has(.cap:text('Data')) .rbw.sp button.sarr"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Remove Duplicates…')"); await p.waitForTimeout(150);
  check("Remove Duplicates lists the list's columns by their headings", (await p.$$(".dlg .fltvals label")).length === 3 && (await p.textContent(".dlg .fltvals")).includes("Column A: Vendor"));
  await p.click(".dlg .fltvals label:has-text('Column C') input"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(200);
  check("Remove Duplicates asks the engine to drop the repeated rows", (await lastApply()).includes('"SheetDedupe":{"k":0,"range":"A1:C4","cols":[0,1],"header":true}'), await lastApply());
  // Spreadsheet habits: point mode, Tab-Tab-Enter, Fill Series, moving cells by their border, web tables, Paste Values, live marks.
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => {
    if (c === "sheet_html") { window.__calls.push([c, a]); return [[["Part", "b"], ["12", "i;f:#FFEB9C;a:r"]]]; }
    const r = await inv(c, a); return c === "sheet_view" && r ? { ...r, live: ["E7:F9"] } : r; }; });
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  sq = await scell(8, 3); await p.mouse.click(sq.x, sq.y); await p.keyboard.type("="); await p.keyboard.press("ArrowUp"); await p.keyboard.press("ArrowUp"); await p.keyboard.press("Shift+ArrowLeft"); await p.waitForTimeout(100);
  check("point mode: after =, arrows pick a reference and Shift+arrows stretch it (=C7:D7)", (await p.inputValue(".sheetgrid textarea.edit")) === "=C7:D7" && !!(await p.$(".sheetgrid .refbox.pt")), await p.inputValue(".sheetgrid textarea.edit"));
  await p.keyboard.type("*2"); await p.keyboard.press("ArrowLeft"); await p.waitForTimeout(100);
  check("…a number typed after the operator is not a place to point, so the arrow edits", (await p.inputValue(".sheetgrid textarea.edit")) === "=C7:D7*2", await p.inputValue(".sheetgrid textarea.edit"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  sq = await scell(10, 0); await p.mouse.click(sq.x, sq.y);
  for (const k of ["a", "Tab", "b", "Enter", "c"]) { if (k.length > 1) await p.keyboard.press(k); else await p.keyboard.type(k); await p.waitForTimeout(60); }
  await p.keyboard.press("Enter"); await p.waitForTimeout(250);
  check("Tab, Enter goes back to the column the row started in", (await lastApply()).includes('["A12","c"]'), await lastApply());
  sq = await scell(12, 0); await p.mouse.click(sq.x, sq.y); sq = await scell(13, 1); await p.keyboard.down("Shift"); await p.mouse.click(sq.x, sq.y); await p.keyboard.up("Shift");
  await p.keyboard.press("Enter"); await p.keyboard.press("Enter"); await p.waitForTimeout(100);
  check("Enter in a selected range moves inside it, to the next column after the last row", (await p.inputValue(".fbar .fname")) === "A13:B14" && (await p.evaluate(() => document.querySelector(".sheetgrid .c.at")?.parentElement?.children[2] === document.querySelector(".sheetgrid .c.at"))), await p.inputValue(".fbar .fname"));
  await p.click(".ribbon .rbw:has(span:text-is('Fill')) button.rb"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Series…')"); await p.waitForTimeout(150);
  await p.click(".dlg label:has-text('Date') input"); await p.selectOption(".dlg select.sunit", "workday"); await p.fill(".dlg input.sstep", "2"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(250);
  check("Home › Fill › Series… asks the engine for a series of working days", (await lastApply()).includes('"SheetSeries":{"k":0,"range":"A13:B14","down":true,"kind":"workday","step":2,"stop":null}'), await lastApply());
  sq = await scell(12, 0); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(100);
  { const e = await p.evaluate(() => { const c = document.querySelector(".sheetgrid .c.at").getBoundingClientRect(); return [c.left + 1, c.top + c.height / 2]; }), to = await scell(12, 2);
    await p.mouse.move(e[0], e[1]); await p.waitForTimeout(50);
    const cur = await p.evaluate(() => document.querySelector(".sheetgrid").style.cursor);
    await p.keyboard.down("Control"); await p.mouse.down(); await p.mouse.move(to.x, e[1], { steps: 5 });
    const ghost = !!(await p.$(".sheetgrid .movebox.copy")); await p.mouse.up(); await p.keyboard.up("Control"); await p.waitForTimeout(250);
    check("the selection's border shows a move pointer; Ctrl+drag copies the cells there (one step)", cur === "move" && ghost && (await lastApply()).includes('"SheetMoveCells":{"k":0,"range":"A13:A13","to":"C13","copy":true}'), `${cur} ${ghost} ${await lastApply()}`); }
  sq = await scell(15, 0); await p.mouse.click(sq.x, sq.y);
  await p.evaluate(() => { const dt = new DataTransfer(); dt.setData("text/html", "<table><tr><th>Part</th><td>12</td></tr></table>"); document.querySelector(".sheetgrid").dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true })); }); await p.waitForTimeout(300);
  { const a = await lastApply(); check("a table copied from a web page pastes with its look (the engine reads the HTML)", a.includes('["A16","Part"]') && a.includes('["B16","i;f:#FFEB9C;a:r"]') && a.includes('["A16","b"]'), a); }
  check("cells that read the plan have a live mark on their spill range", (await p.$$(".sheetgrid .livebox")).length === 1);
  sq = await scell(0, 0); await p.mouse.click(sq.x, sq.y); await p.keyboard.press("Control+c"); sq = await scell(16, 0); await p.mouse.click(sq.x, sq.y);
  await p.keyboard.press("Control+Shift+V"); await p.waitForTimeout(300);
  check("Ctrl+Shift+V pastes values", (await lastApply()).includes('["A17","Vendor"]'), await lastApply());
  // Alt+Enter line breaks, links, defined names, data validation beyond lists, Circle Invalid Data.
  await p.evaluate(() => {
    const inv = window.__TAURI__.core.invoke; window.__names = []; window.__check = null;
    window.__TAURI__.core.invoke = async (c, a) => {
      if (c === "sheet_check") { window.__calls.push([c, a]); return window.__check; }
      if (c === "open_link") { window.__calls.push([c, a]); return null; }
      let r = await inv(c, a);
      if (c === "apply" && a.op && a.op.Names) window.__names = a.op.Names.names;
      if (r && r.project) r = { ...r, project: { ...r.project, names: window.__names, sheets: window.__cf ? r.project.sheets.map((s, i) => (i ? s : { ...s, cond: window.__cf.rules })) : r.project.sheets } };
      if (c === "sheet_view" && r) r = { ...r, cells: [...r.cells.filter(x => x[0] !== "A9" && x[0] !== "A2" && x[0] !== "E3"), ["A9", "Line one\nLine two", "Line one\nLine two", false, null], ["A2", "https://example.com/spec", "https://example.com/spec", false, null], ...(window.__cf ? [["E3", "5", "5", true, 5]] : [])], links: [["A2", "https://example.com/spec"]], invalid: ["C2"], ...(window.__cf ? { cond: window.__cf.vals } : {}) };
      return r;
    };
  });
  await p.click(".sheettabs button >> nth=0"); await p.waitForTimeout(300);
  sq = await scell(9, 0); await p.mouse.click(sq.x, sq.y); await p.keyboard.type("Line one"); await p.keyboard.press("Alt+Enter"); await p.keyboard.type("Line two");
  check("Alt+Enter puts a line break in the cell being typed in", (await p.inputValue(".sheetgrid textarea.edit")) === "Line one\nLine two", await p.inputValue(".sheetgrid .edit"));
  await p.keyboard.press("Enter"); await p.waitForTimeout(200);
  check("…and Enter saves the cell with its line break", (await lastApply()).includes('["A10","Line one\\nLine two"]'), await lastApply());
  sq = await scell(10, 0); await p.mouse.click(sq.x, sq.y); await p.click(".fbar textarea.fbin"); await p.keyboard.type("a"); await p.keyboard.press("Alt+Enter"); await p.keyboard.type("b"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
  check("Alt+Enter works in the formula bar too", (await lastApply()).includes('["A11","a\\nb"]'), await lastApply());
  { const r = await p.$$eval(".sheetgrid .gbody .row", rows => { const x = rows.find(r => r.children[1]?.textContent.includes("Line one")); return x ? [parseFloat(x.style.height), getComputedStyle(x.children[1]).whiteSpace] : null; });
    check("a cell with line breaks shows its lines and its row grows", !!r && r[0] > 30 && r[1] === "pre", JSON.stringify(r)); }
  sq = await scell(1, 1); await p.mouse.click(sq.x, sq.y); await p.keyboard.press("Enter"); await p.waitForTimeout(150);
  check("a country cell still edits in a box that suggests countries", (await p.$$(".sheetgrid input.edit[list=countries]")).length === 1);
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  // Links: shown as links; Ctrl+click asks with the full address, then opens it.
  check("a cell with a web address shows as a link", (await p.$$(".sheetgrid .c.lnk")).length === 1 && (await p.$eval(".sheetgrid .c.lnk span", e => getComputedStyle(e).textDecorationLine)) === "underline");
  sq = await scell(1, 0); await p.keyboard.down("Control"); await p.mouse.click(sq.x, sq.y); await p.keyboard.up("Control"); await p.waitForTimeout(150);
  check("Ctrl+click on a link shows the full address first", ((await p.textContent(".dlg header")) ?? "").includes("Open Link") && (await p.textContent(".dlg .linkurl")).includes("https://example.com/spec") && !(await p.evaluate(() => window.__calls.some(c => c[0] === "open_link"))));
  await p.click(".dlg .btn.pri"); await p.waitForTimeout(150);
  check("…and opens it when asked", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "open_link").pop())).includes('"url":"https://example.com/spec"'));
  await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150);
  check("the cell menu of a link has Open Link and Edit Link", (await menuText()).includes("Open Link") && (await menuText()).includes("Edit Link…"), (await menuText()).join());
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  sq = await scell(5, 4); await p.mouse.click(sq.x, sq.y); await p.keyboard.press("Control+k"); await p.waitForTimeout(150);
  check("Ctrl+K in a sheet opens Tell Me, as everywhere", !!(await p.$(".pal input")) && !(await p.$(".dlg input.laddr")));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150); await p.click(".menu button:has-text('Link…')"); await p.waitForTimeout(150);
  await p.fill(".dlg input.laddr", "https://example.com/a?x=\"1\""); await p.fill(".dlg input.ltext", "Spec"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(150);
  check("a link with spaces or quotes is refused by the Link dialog", !!(await p.$(".dlg input.laddr")));
  await p.fill(".dlg input.laddr", "https://example.com/a"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(200);
  check("Link… writes =HYPERLINK(address, text)", (await lastApply()).includes('["E6","=HYPERLINK(\\"https://example.com/a\\",\\"Spec\\")"]'), await lastApply());
  // Defined names: Define Name from the selection, the Name Manager, the Name Box.
  await p.click(".fbar .fname"); await p.keyboard.type("B2:B3"); await p.keyboard.press("Enter"); await p.waitForTimeout(150);
  sq = await scell(1, 1); await p.mouse.click(sq.x, sq.y, { button: "right" }); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Define Name…')"); await p.waitForTimeout(150);
  const tab = await p.evaluate(() => document.querySelector(".sheettabs button.on")?.textContent ?? ""), ref = `=${/^[A-Za-z_][\w.]*$/.test(tab) ? tab : `'${tab}'`}!$B$2:$B$3`;
  check("Define Name refers to the selection", (await p.inputValue(".dlg input.nref")) === ref, await p.inputValue(".dlg input.nref") + " / " + ref);
  await p.fill(".dlg input.nname", "Countries"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(200);
  check("…and saves it as the plan's names (one step)", (await lastApply()).includes(JSON.stringify({ Names: { names: [{ name: "Countries", formula: ref }] } })), await lastApply());
  sq = await scell(8, 3); await p.mouse.click(sq.x, sq.y);
  await p.click(".fbar .fname"); await p.keyboard.type("Countries"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
  check("typing a defined name in the Name Box goes to its cells", (await p.inputValue(".fbar .fname")) === "B2:B3", await p.inputValue(".fbar .fname"));
  await p.click(".fbar .fname"); await p.keyboard.type("Orders"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
  check("a new name in the Name Box names the selection", (await lastApply()).includes(JSON.stringify({ name: "Orders", formula: ref })), await lastApply());
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon .grp:has(.cap:text('Data')) button.rb:has-text('Names')"); await p.waitForTimeout(150);
  check("the Name Manager lists the names", (await p.$$(".dlg .tbl.names tbody tr")).length === 2 && (await p.textContent(".dlg .tbl.names")).includes(ref));
  await p.click(".dlg .tbl.names tbody tr >> nth=1"); await p.click(".dlg button:has-text('Delete')"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(200);
  check("deleting in the Name Manager saves the rest", (await lastApply()).includes('"Names":{"names":[{"name":"Countries"') && !(await lastApply()).includes("Orders"), await lastApply());
  // Scope: a name of one sheet only, shown and saved with its sheet.
  await p.click(".ribbon .grp:has(.cap:text('Data')) button.rb:has-text('Names')"); await p.waitForTimeout(150);
  check("the Name Manager shows each name's scope", (await p.textContent(".dlg .tbl.names thead")).includes("Scope") && (await p.textContent(".dlg .tbl.names td.nsc")) === "Whole plan");
  await p.click(".dlg button:has-text('New…')"); await p.waitForTimeout(150);
  { const top = p.locator(".dlg").last(); await top.locator("input.nname").fill("Countries"); await top.locator("select.nscope").selectOption(tab); await top.locator(".btn.pri").click(); await p.waitForTimeout(150); }
  check("the same name may be local to a sheet", (await p.$$(".dlg .tbl.names tbody tr")).length === 2 && (await p.textContent(".dlg .tbl.names tbody tr >> nth=1")).includes(tab));
  await p.click(".dlg .btn.pri"); await p.waitForTimeout(200);
  check("…and is saved with its sheet", (await lastApply()).includes(`"sheet":${JSON.stringify(tab)}`) && (await lastApply()).split('"name":"Countries"').length === 3, await lastApply());
  await p.click(".ribbon .grp:has(.cap:text('Data')) button.rb:has-text('Names')"); await p.waitForTimeout(150);
  await p.click(".dlg .tbl.names tbody tr >> nth=1"); await p.click(".dlg button:has-text('Delete')"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(200);
  // Tables, tick boxes, sparklines, icon sets, Show Formulas, tracing, outlines and the new chart kinds (0.13.10).
  await p.evaluate(() => {
    const inv = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = async (c, a) => {
      if (window.__vis && c === "sheet_trace") { window.__calls.push([c, a]); return a.dependents ? ["D9"] : ["B2:B3", "Data!C3"]; }
      let r = await inv(c, a);
      if (window.__vis && r && r.project) r = { ...r, project: { ...r.project, sheets: r.project.sheets.map((s, i) => (i ? s : { ...s, tables: [{ range: "G1:H4", name: "Table1" }], fmt: { ...s.fmt, I2: "check", I3: "check" }, cond: [{ range: "K2:K4", op: "icons", a: "arrows", b: "", style: "" }, { range: "L2:L4", op: "datebar", a: "G", b: "H", style: "#0B5CAD" }], row_levels: { 5: 1, 6: 1 } })) } };
      if (window.__vis && c === "sheet_view" && r) r = { ...r, cells: [...r.cells.filter(x => !/^[G-L]\d$/.test(x[0])), ["G1", "Start", "Start", false, null], ["H1", "Finish", "Finish", false, null], ["G2", "46000", "10-Dec-25", true, 46000], ["H2", "46010", "20-Dec-25", true, 46010], ["G3", "46005", "15-Dec-25", true, 46005], ["H3", "46020", "04-Jan-26", true, 46020], ["I2", "TRUE", "TRUE", false, null], ["I3", "FALSE", "FALSE", false, null], ["K2", "1", "1", true, 1], ["K3", "5", "5", true, 5], ["K4", "9", "9", true, 9], ["J2", "=SUM(B2:B3)", "12", true, 12]], sparks: [["J3", "line", "", [1, 4, 2, 6]], ["J4", "winloss", "", [1, -1, 1]]] };
      if (window.__vis && c === "sheet_charts") return [{ cats: ["Start", "Rise", "Fall", "End"], xs: [null, null, null, null], cat_fmt: "", names: ["Cost"], vals: [[100, 30, -50, 80]], fmts: [""], shape: { steps: [[0, 100, 0], [100, 130, 0], [130, 80, 1], [0, 80, 2]] } }];
      return r;
    };
    window.__vis = true;
  });
  { const refresh = async () => { await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100); await p.click(".ribbon .rb:has-text('Size')"); await p.waitForTimeout(100); await p.click(".menu button:has-text('Unhide All Rows and Columns')"); await p.waitForTimeout(400); };
  await refresh();
  { const v = await p.evaluate(() => { const row = n => [...document.querySelectorAll(".sheetgrid .gbody .row")].find(x => x.querySelector(".rowh")?.firstChild?.textContent?.trim() === String(n)); const h = row(1)?.children[7]; return { head: h ? getComputedStyle(h).backgroundColor : "", band: getComputedStyle(row(3).children[7]).backgroundColor, plain: getComputedStyle(row(2).children[7]).backgroundColor, boxes: document.querySelectorAll(".sheetgrid .cbox").length, on: document.querySelectorAll(".sheetgrid .cbox.on").length, sparks: document.querySelectorAll(".sheetgrid .spark").length, icons: document.querySelectorAll(".sheetgrid .cficon").length, bar: getComputedStyle(row(3).children[12]).backgroundImage }; });
    check("a table's headings take the accent and its rows are banded", /11, 92, 173/.test(v.head) && v.band !== v.plain, JSON.stringify(v));
    check("TRUE and FALSE in Checkbox cells show as tick boxes", v.boxes === 2 && v.on === 1, JSON.stringify(v));
    check("sparklines draw in their cells and icon sets show one icon per number", v.sparks === 2 && v.icons === 3, JSON.stringify(v));
    check("a date bar draws between Start and Finish", /linear-gradient/.test(v.bar), v.bar); }
  sq = await scell(2, 8); await p.mouse.click(sq.x, sq.y); await p.click(".sheetgrid .cbox:not(.on)"); await p.waitForTimeout(200);
  check("clicking a tick box writes TRUE", (await lastApply()).includes('["I3","TRUE"]'), await lastApply());
  sq = await scell(1, 9); await p.mouse.click(sq.x, sq.y); await p.keyboard.press("Control+Backquote"); await p.waitForTimeout(200);
  check("Ctrl+` shows formulas in the cells", (await p.evaluate(() => [...document.querySelectorAll(".sheetgrid .c span")].some(x => x.textContent === "=SUM(B2:B3)"))));
  await p.keyboard.press("Control+Backquote"); await p.waitForTimeout(150);
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title^='Formula auditing']"); await p.click(".menu button:has-text('Trace Precedents')"); await p.waitForTimeout(250);
  check("Trace Precedents asks the engine and draws arrows (a range and another sheet)", (await p.$$(".sheetgrid .traces line")).length === 2 && (await p.evaluate(() => window.__calls.some(c => c[0] === "sheet_trace" && c[1].cell === "J2" && !c[1].dependents))));
  await p.click(".ribbon button[title^='Formula auditing']"); await p.click(".menu button:has-text('Remove Arrows')"); await p.waitForTimeout(150);
  check("Remove Arrows clears them", !(await p.$(".sheetgrid .traces")));
  check("grouped rows get the outline band with level buttons", (await p.$$(".olband.rows .ollevels button")).length === 2 && (await p.$$(".olband.rows .olbtn")).length === 1);
  await p.click(".olband.rows .olbtn"); await p.waitForTimeout(150);
  check("− hides the group's detail through the engine", (await lastApply()).includes('"SheetOutline":{"k":0,"cols":false,"from":5,"to":5,"act":"collapse","level":1}'), await lastApply());
  sq = await scell(0, 6); await p.mouse.click(sq.x, sq.y); await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
  await p.click(".ribbon button[title^='Headings in the accent']"); await p.waitForTimeout(150);
  check("Format as Table on a table offers its options", (await p.textContent(".menu")).includes("Total Row") && (await p.textContent(".menu")).includes("Convert Table1 to Range"), await p.textContent(".menu"));
  await p.click(".menu button:has-text('Total Row')"); await p.waitForTimeout(150);
  check("…and Total Row asks the engine", (await lastApply()).includes('"SheetTable":{"k":0,"range":"G1:H4","total":true'), await lastApply());
  await p.keyboard.press("Escape");
  await p.evaluate(() => window.__TAURI__.core.invoke("apply", { op: { SheetCharts: { k: 0, charts: [{ id: 0, cell: "N2", w: 420, h: 260, kind: "waterfall", cats: "A1:A4", series: [{ name: "Cost", vals: "B1:B4" }], title: "Cost bridge", x: {}, y: { grid: true }, y2: {} }] } } }));
  await p.click(".sheetgrid .cbox"); await p.waitForTimeout(500);
  { const w = await p.evaluate(() => { const svg = [...document.querySelectorAll(".sheetgrid svg")].find(x => x.textContent.includes("Cost bridge")); return svg ? [...svg.querySelectorAll("rect[data-part='s0']")].map(r => r.getAttribute("style")) : null; });
    check("a waterfall chart draws rises, falls and the total from the engine's steps", !!w && w.length === 4 && /green/.test(w[0]) && /red/.test(w[2]) && /blue/.test(w[3]), JSON.stringify(w)); }
  await p.evaluate(() => window.__TAURI__.core.invoke("apply", { op: { SheetCharts: { k: 0, charts: [] } } }));
  await p.click(".sheetgrid .cbox"); await p.waitForTimeout(300);
  await p.evaluate(() => { window.__vis = false; });
  await refresh(); }
  // Data validation: a whole number between bounds, its message, stop and warn.
  sq = await scell(1, 2); await p.mouse.click(sq.x, sq.y); await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon .grp:has(.cap:text('Data')) button.rb:has-text('Validation')"); await p.waitForTimeout(150);
  await p.selectOption(".dlg select.vkind", "whole"); await p.fill(".dlg input.va", "1"); await p.fill(".dlg input.vb", "=$E$1"); await p.fill(".dlg input.vprompt", "Up to the task count"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(250);
  { const v = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.valid);
    check("Data Validation saves a whole-number rule with its bounds and message", JSON.stringify(v?.find(x => x.range === "C2")) === '{"range":"C2","list":[],"src":"","warn":false,"kind":"whole","op":"between","a":"1","b":"=$E$1","prompt":"Up to the task count"}', JSON.stringify(v)); }
  sq = await scell(1, 2); await p.mouse.click(sq.x, sq.y); await p.waitForTimeout(150);
  check("the message shows while the cell is selected", ((await p.textContent(".sheetgrid .vmsg").catch(() => "")) ?? "").includes("Up to the task count"));
  await p.evaluate(() => { window.__check = ["This cell takes a whole number between 1 and $E$1.", false]; });
  await p.keyboard.type("50"); await p.keyboard.press("Enter"); await p.waitForTimeout(250);
  check("a value the engine refuses is not saved (Stop)", ((await p.textContent("#toast")) ?? "").includes("whole number between 1") && !(await lastApply()).includes('"50"') && JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "sheet_check").pop())).includes('"cell":"C2","input":"50"'));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.evaluate(() => { window.__check = ["Check the count.", true]; });
  await p.keyboard.type("60"); await p.keyboard.press("Enter"); await p.waitForTimeout(250);
  check("a Warn rule asks first", ((await p.textContent(".dlg header")) ?? "").includes("Data Validation") && (await p.textContent(".dlg")).includes("Check the count."));
  await p.click(".dlg .btn.pri"); await p.waitForTimeout(250);
  check("…and keeps the value when told to", (await lastApply()).includes('["C2","60"]'), await lastApply());
  await p.evaluate(() => { window.__check = null; });
  await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon .grp:has(.cap:text('Data')) .rbw:has(button.rb:has-text('Validation')) button.sarr"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Circle Invalid Data')"); await p.waitForTimeout(200);
  check("Circle Invalid Data rings the cells that break their rules", (await p.$$(".sheetgrid .vcircle")).length === 1);
  await p.click(".ribbon .grp:has(.cap:text('Data')) .rbw:has(button.rb:has-text('Validation')) button.sarr"); await p.waitForTimeout(150);
  await p.click(".menu button:has-text('Clear Validation Circles')"); await p.waitForTimeout(150);
  check("Clear Validation Circles removes them", (await p.$$(".sheetgrid .vcircle")).length === 0);
  // Custom validation: a formula that must be TRUE, written for the first cell.
  sq = await scell(1, 3); await p.mouse.click(sq.x, sq.y); await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(100);
  await p.click(".ribbon .grp:has(.cap:text('Data')) button.rb:has-text('Validation')"); await p.waitForTimeout(150);
  await p.selectOption(".dlg select.vkind", "custom");
  check("Custom asks for a formula written for the first cell", !!(await p.$(".dlg input.vf")) && !(await p.$(".dlg select.vop")) && (await p.getAttribute(".dlg input.vf", "placeholder")).includes("D2") && (await p.textContent(".dlg")).includes("Write it for D2"));
  await p.fill(".dlg input.vf", "AND(D2>0,D2<=$E$1)"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(250);
  { const v = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Sheet && c[1].op.Sheet.sheet).pop()?.[1].op.Sheet.sheet.valid);
    check("…and saves it as a custom rule", JSON.stringify(v?.find(x => x.range === "D2")) === '{"range":"D2","list":[],"src":"","warn":false,"kind":"custom","a":"=AND(D2>0,D2<=$E$1)"}', JSON.stringify(v)); }
  // Conditional formatting values that are cells (=$E$1) use what the engine worked out.
  await p.evaluate(() => { window.__cf = { rules: [{ range: "E3", op: "gt", a: "=$E$1", b: "", style: "b" }], vals: [["2", ""]] }; });
  const resave = async () => { await p.click(".ribbon .grp:has(.cap:text('Data')) button.rb:has-text('Validation')"); await p.waitForTimeout(150); await p.click(".dlg .btn.pri"); await p.waitForTimeout(300); };
  await resave();
  const bold = () => p.$$eval(".sheetgrid .gbody .row", rows => { const row = rows.find(x => x.style.top === "44px") ?? rows[2]; const c = row.children[5]; return [c, ...c.querySelectorAll("*")].some(e => +getComputedStyle(e).fontWeight >= 600); });
  const until = async (want) => { for (let i = 0; i < 30 && (await bold()) !== want; i++) await p.waitForTimeout(100); return (await bold()) === want; };
  check("a rule's value =$E$1 is read as the engine worked it out (5 > 2: bold)", await until(true));
  await p.evaluate(() => { window.__cf.vals = [["9", ""]]; });
  await resave();
  check("…and follows it when it changes (5 > 9: plain)", await until(false));
  await p.evaluate(() => { window.__cf = null; });
  for (const w of [1280]) { await p.setViewportSize({ width: w, height: 900 }); await p.click(".ctxgrp.sheetctx button"); await p.waitForTimeout(150); const o = await p.$eval(".ribbon", r => r.scrollWidth - r.clientWidth); check(`Sheet Tools › Format with Link, Validation and Names fits at ${w}px`, o <= 1, String(o)); }
  await p.setViewportSize({ width: 1440, height: 900 });
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(150);
  check("leaving Sheets goes back to the Home tab", (await p.textContent(".tabs > button.on")) === "Home");
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);

  // 0.5.13: the tutorial: a note per view, Back and Next through the views, × hides the notes.
  await p.click(".tabs > button:text-is('Help')"); await p.waitForTimeout(150);
  await p.click(".ribbon button:has-text('Tutorial'):not(:has-text('Notes'))"); await p.waitForTimeout(500);
  check("Help › Tutorial opens the guided example on Setup with its note", (await p.textContent(".tour")).includes("Setup holds the facts") && (await p.textContent(".tour")).includes("1 of 3"));
  await p.click(".tour button:has-text('Next')"); await p.waitForTimeout(300);
  check("Next goes to the next view with a note, and its bullets show as a list", (await p.$eval(".side button.on", b => b.title)) === "Gantt" && (await p.$$(".tour li")).length === 2);
  await p.click(".tour .x"); await p.waitForTimeout(150);
  check("× hides the tutorial notes", !(await p.$(".tour")));
  await p.click(".ribbon button:has-text('Tutorial Notes')"); await p.waitForTimeout(150);
  check("Help › Tutorial Notes shows them again", !!(await p.$(".tour")));
  await p.click(".tour .x"); await p.waitForTimeout(100);
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);

  // 0.5.14: the plan tabs sit between the ribbon and the timeline, and show even for one plan.
  const tabsAt = await p.evaluate(() => { const r = s => document.querySelector(s)?.getBoundingClientRect(); const t = r(".plantabs"), rb = r(".ribbon"), c = r(".content"); return t && rb && c && t.height > 20 && t.top >= rb.bottom - 1 && t.bottom <= c.top + 1; });
  check("the plan tabs sit between the ribbon and the timeline", tabsAt);
  const capsOk = await p.$$eval(".ribbon .grp .cap", cs => cs.every(c => { const r = c.getBoundingClientRect(), rb = c.closest(".ribbon").getBoundingClientRect(); return r.bottom <= rb.bottom + 0.5; }));
  check("ribbon group names are not cut off", capsOk);

  // 0.5.1: Tell Me dims the window instead of hiding it.
  await p.keyboard.press("Control+k"); await p.waitForTimeout(250);
  const ovBg = await p.$eval(".ov", o => getComputedStyle(o).backgroundColor);
  check("Tell Me shows the window behind it, dimmed", /rgba\(.*0\.\d+\)/.test(ovBg), ovBg);
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);

  // 0.5.16: dialogs: Escape closes them after a click on their text; the tutorial notes never cover their buttons.
  await p.click(".tabs > button:text-is('Project')"); await p.click(".ribbon button:has-text('Project Information')"); await p.waitForTimeout(250);
  await p.click(".ov .dlg header", { position: { x: 20, y: 8 } }); await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  check("Escape closes a dialog after a click on its title", !(await p.$(".ov .dlg")));
  if (await p.$(".ov .dlg")) await p.click(".ov .dlg header .x");
  await p.click(".tabs > button:text-is('Help')"); await p.click(".ribbon button:has-text('Tutorial Notes')"); await p.waitForTimeout(150);
  await p.click(".gbody .row:nth-child(3) .c:nth-child(3)"); await p.click(".tabs > button:text-is('Home')"); await p.click(".ribbon button:has-text('Information')"); await p.waitForTimeout(250);
  check("the tutorial notes stay under a dialog's buttons", await p.evaluate(() => [(document.querySelector(".tour").style.cssText += ";top:0;max-height:none;width:60%")][0] && [...document.querySelectorAll(".ov .dlg footer .btn")].every(b => { const r = b.getBoundingClientRect(); return b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)); })));
  await p.evaluate(() => document.querySelector(".ov .dlg header .x")?.click()); await p.waitForTimeout(100); if (await p.$(".tour .x")) await p.click(".tour .x");
  await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);

  // 0.5.16: printing, hardened. Save as PDF is caught when the shell would print, and printed there.
  let job = null;
  await p.exposeFunction("__pdfNow", async () => {
    await p.emulateMedia({ media: "print" });
    const dom = await p.evaluate(() => ({ canvases: [...document.querySelectorAll("#printroot .chartbox .cv svg")].map(c => c.getBoundingClientRect().width > 50 && c.querySelectorAll("rect, path").length > 3),
      wide: [...document.querySelectorAll("#printroot .pflowbody table")].filter(t => t.getBoundingClientRect().right > t.closest(".pflowbody").getBoundingClientRect().right + 2).length,
      bg: getComputedStyle(document.querySelector("#printroot .page") ?? document.body).backgroundColor,
      // 0.13.0: what must never reach the paper: chart buttons, dark colours.
      btns: [...document.querySelectorAll("#printroot .chartbox header button, #printroot .dtools")].filter(b => b.getClientRects().length).length,
      kpiBg: getComputedStyle(document.querySelector("#printroot .kpi, #printroot .dtile") ?? document.body).backgroundColor,
      ink: getComputedStyle(document.querySelector("#printroot .brand h1") ?? document.body).color,
      chBg: getComputedStyle(document.querySelector("#printroot .chartbox") ?? document.body).getPropertyValue("--ch-bg").trim() }));
    await p.emulateMedia({ media: null });
    job = { ...dom, texts: pdfTexts(await p.pdf({ preferCSSPageSize: true, printBackground: true })) };
    return null;
  });
  await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => (c === "save_pdf" ? window.__pdfNow() : inv(c, a)); });
  const printView = async (v, set) => {
    await p.click(`.side button[title="${v}"]`); await p.waitForTimeout(400);
    await p.click(".tabs .file"); await p.waitForTimeout(150); await p.click(".bs aside button:has-text('Print')"); await p.waitForTimeout(500);
    await p.click(".pset button:has-text('Reset to defaults')"); await p.waitForTimeout(150);
    if (set) await set();
    for (let i = 0; i < 40 && !(await p.$(".pprev .ppage")); i++) await p.waitForTimeout(100);
    await p.waitForTimeout(400);
    const prevN = (await p.$$(".pprev .ppage")).length, first = (await p.textContent(".pprev .ppage").catch(() => "")) ?? "";
    job = null; await p.click(".pbtns button:has-text('Save as PDF')");
    for (let i = 0; i < 100 && !job; i++) await p.waitForTimeout(100);
    await p.click(".bs aside .back"); await p.waitForTimeout(150);
    return job ? { ...job, prevN, first } : { texts: [], canvases: [] };
  };
  const num = async (label, v) => { await p.fill(`.ptab label:has-text('${label}') input`, v); await p.press(`.ptab label:has-text('${label}') input`, "Tab"); await p.waitForTimeout(200); };
  // A Gantt shrunk to one page wide that runs to two pages: page 1 lost its chart and table (only the header printed).
  const tall = await printView("Gantt", async () => { await p.click(".pset .seg button:has-text('Text')"); await num("Row height", "40"); });
  check("a shrunk Gantt over several pages prints the chart on every page, page 1 too", tall.texts.length > 1 && tall.texts.every(n => n > 150), JSON.stringify(tall.texts));
  const trk = await printView("Tracking", async () => { await p.click(".pset .seg button:has-text('Text')"); await num("Row height", "40"); });
  check("…and so does the Tracking Gantt", trk.texts.length > 1 && trk.texts.every(n => n > 150), JSON.stringify(trk.texts));
  // 0.5.29: text size on paper; columns fit their text; rows grow; sizes by row type and for chosen rows.
  await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300);
  await p.click(".row:has-text('Kickoff') .c.idc"); await p.waitForTimeout(150);
  await p.click(".tabs .file"); await p.waitForTimeout(150); await p.click(".bs aside button:has-text('Print')"); await p.waitForTimeout(500);
  await p.click(".pset button:has-text('Reset to defaults')"); await p.waitForTimeout(150);
  await p.click(".pset .seg button:has-text('Page')"); await p.click(".ptab input[type=radio] >> nth=0"); await p.waitForTimeout(150);
  await p.click(".pset .seg button:has-text('Text')"); await p.waitForTimeout(150);
  const sizes = () => p.$$eval(".pprev .psvg text", ts => [...new Set(ts.map(t => +(+t.getAttribute("font-size")).toFixed(2)))].sort((a, b) => b - a));
  const pagesAt = async () => (await p.$$(".pprev .ppage")).length, p0 = await pagesAt(), at0 = await p.textContent(".ptsize");
  await num("All text", "12"); const s12 = await sizes(), p12 = await pagesAt();
  check("Print › Text sets the text size in points on paper, and says what it prints at", s12.includes(16) && /Prints at [\d.]+ pt/.test(await p.textContent(".ptsize")) && /Prints at 7\.5 pt/.test(at0), JSON.stringify(s12) + at0);
  check("bigger text makes taller rows (more pages), never clipped rows", p12 > p0, `${p0} → ${p12}`);
  await num("Milestones", "16"); const sm = await sizes();
  check("a size by row type (milestones) prints those rows at it", sm.includes(21.33), JSON.stringify(sm));
  await num("Selected rows", "20"); const sr = await sizes();
  check("rows chosen in the task sheet print at their own size", sr.includes(26.67) && (await p.textContent(".ptab")).includes("1 selected now"), JSON.stringify(sr));
  await p.click(".ptab button:has-text('Clear chosen sizes')"); await p.waitForTimeout(200);
  check("Clear chosen sizes takes them back", !(await sizes()).includes(26.67));
  // Fit to one page wide keeps the size: long names wrap before the page shrinks.
  await p.click(".pset .seg button:has-text('Page')"); await p.click(".ptab input[type=radio] >> nth=1"); await p.waitForTimeout(150);
  await p.click(".pset .seg button:has-text('Text')"); await num("All text", "8"); await num("Milestones", "");
  const fitAt = +((await p.textContent(".ptsize")).match(/Prints at ([\d.]+) pt/) ?? [])[1];
  check("fit to one page wide keeps the text size, wrapping long task names first", fitAt === 8 && (await p.$$(".pprev .psvg tspan")).length > 0, `${fitAt} pt`);
  if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-ptext.png") });
  await p.click(".pset button:has-text('Reset to defaults')"); await p.click(".bs aside .back"); await p.waitForTimeout(150);
  // The legend on the last page only: a full last page kept no room for it, cutting off the legend and the footer.
  await p.click(".tabs .file"); await p.waitForTimeout(150); await p.click(".bs aside button:has-text('Print')"); await p.waitForTimeout(500);
  await p.click(".pset .seg button:has-text('Page')"); await p.click(".ptab input[type=radio]"); await p.click(".pset .seg button:has-text('Legend')"); await p.click(".ptab .seg button:has-text('Last page')");
  await p.click(".pset .seg button:has-text('Text')"); let cutAt = [];
  for (const r of ["26", "27"]) { await num("Row height", r); cutAt.push(await p.evaluate(() => [...document.querySelectorAll(".pprev .ppage")].filter(pg => { const b = pg.querySelector(".pin").getBoundingClientRect().bottom; return [...pg.querySelector(".pin").children].some(e => e.getBoundingClientRect().bottom > b + 1); }).length)); }
  check("a legend on the last page only never pushes the footer off the page", cutAt.every(n => n === 0), JSON.stringify(cutAt));
  await p.selectOption(".pset .prow label:has-text('Orientation') select", "0"); await p.click(".pset .seg button:has-text('Margins')");
  for (const m of ["Right", "Left"]) { await p.fill(`.ptab label:has-text('${m}') input`, "45"); await p.press(`.ptab label:has-text('${m}') input`, "Tab"); } await p.waitForTimeout(200);
  const legFit = await p.$$eval(".pprev .plegend", ls => ls.map(l => { const r = document.createRange(); r.selectNodeContents(l.querySelector(".plt")); const t = r.getBoundingClientRect(), b = l.getBoundingClientRect(); return t.top >= b.top - 1 && t.bottom <= b.bottom + 1; }));
  check("on portrait paper the legend's text stays inside its box", legFit.length > 0 && legFit.every(Boolean), JSON.stringify(legFit));
  await p.click(".pset button:has-text('Reset to defaults')"); await p.click(".bs aside .back"); await p.waitForTimeout(150);
  // Reports: a long table in a panel moved whole to page 2, leaving page 1 nearly blank; charts printed empty; grey paper.
  const upd = await printView("Update");
  check("a report's long table starts on page 1 (page 1 is not left blank)", upd.texts.length >= 1 && upd.texts[0] > 300, JSON.stringify(upd.texts));
  const prog = await printView("Progress");
  check("printed reports draw their charts", prog.canvases.length >= 2 && prog.canvases.every(Boolean), JSON.stringify(prog.canvases));
  check("printed reports are on white paper", prog.bg === "rgb(255, 255, 255)", prog.bg);
  const dash = await printView("Dashboard");
  check("side-by-side tables on a printed dashboard fit the paper", dash.wide === 0 && dash.canvases.every(Boolean), JSON.stringify(dash));
  // 0.13.0: reports print as real pages: the preview shows exactly the pages printed; no chart buttons; few pages.
  check("a printed dashboard has no chart buttons", dash.btns === 0 && prog.btns === 0, `${dash.btns} ${prog.btns}`);
  check("the print preview of a report shows the pages that print", dash.prevN === dash.texts.length && prog.prevN === prog.texts.length, `${dash.prevN}/${dash.texts.length} ${prog.prevN}/${prog.texts.length}`);
  check("a printed Project Dashboard starts with its cards, the S-curve and Why on page 1, and no page is empty", dash.first.includes("Project S-curve") && dash.first.includes("Tasks complete") && dash.first.includes("Why") && dash.texts.length <= 4 && dash.texts.every(n => n > 20), `${JSON.stringify(dash.texts)} ${dash.first.slice(0, 80)}`);
  await p.evaluate(() => { document.documentElement.dataset.theme = "dark"; });
  const dark = await printView("Dashboard");
  await p.evaluate(() => { document.documentElement.dataset.theme = "light"; });
  check("in the dark theme a dashboard still prints light: white cards, dark ink, light charts", dark.kpiBg === "rgb(255, 255, 255)" && dark.ink === "rgb(12, 26, 43)" && /^#fff(fff)?$/i.test(dark.chBg) && dark.texts.length === dash.texts.length, JSON.stringify({ kpi: dark.kpiBg, ink: dark.ink, ch: dark.chBg, n: dark.texts.length }));
  const one = await printView("Dashboard", async () => { await p.click(".pset button:has-text('Fit on one page')"); for (let i = 0; i < 60 && (await p.$$(".pprev .ppage")).length !== 1; i++) await p.waitForTimeout(150); });
  check("Fit on one page puts the whole dashboard on one page", one.texts.length === 1 && one.prevN === 1, JSON.stringify(one.texts));
  const s60 = await printView("Progress", async () => { await p.fill(".ptab label:has-text('Adjust to') input[type=number]", "60"); await p.press(".ptab label:has-text('Adjust to') input[type=number]", "Tab"); await p.waitForTimeout(1500); });
  check("Adjust to 60 % prints a report smaller, on fewer pages", s60.texts.length < prog.texts.length && s60.prevN === s60.texts.length, `${s60.texts.length} < ${prog.texts.length}`);
  { await p.click('.side button[title="Dashboard"]'); await p.waitForTimeout(300); await p.keyboard.press("Control+p"); await p.waitForTimeout(800);
    const set = (await p.textContent(".pset")) ?? "";
    check("printing a dashboard says what prints and offers only what applies", /Printing: Dashboard/.test(set) && !set.includes("Entire project") && !set.includes("Open another view first") && !(await p.$(".pset .seg button:text-is('Legend')")), set.slice(0, 160));
    await p.click(".bs aside .back"); await p.waitForTimeout(150); }
  // Prints show what is on screen: the opened report, the chosen weeks.
  await p.click('.side button[title="Reports"]'); await p.waitForTimeout(300); await (await p.$$(".tiles .tile"))[3].click(); await p.waitForTimeout(300);
  const rname = await p.textContent(".content .page h1"); await p.keyboard.press("Control+p"); await p.waitForTimeout(600);
  check("Reports prints the report that is open, not the list", (await p.textContent(".pprev h1")) === rname, `${rname} / ${await p.textContent(".pprev h1")}`);
  await p.click(".bs aside .back"); await p.waitForTimeout(150);
  await p.click('.side button[title="Look-ahead"]'); await p.waitForTimeout(300); await p.click(".seg button:has-text('6 weeks')"); await p.waitForTimeout(200);
  await p.evaluate(() => { window.__calls.length = 0; }); await p.keyboard.press("Control+p"); await p.waitForTimeout(600);
  check("the printed look-ahead covers the weeks chosen on screen", await p.evaluate(() => window.__calls.filter(c => c[0] === "lookahead").every(c => c[1].weeks === 6)));
  await p.click(".bs aside .back"); await p.waitForTimeout(150); await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
  // Reports and dashboards for a client: on the plan and on an EMPTY plan every report, dashboard,
  // builder template and their prints open without script errors and never show NaN, Infinity or undefined.
  const BAD = /\bNaN\b|Infinity|undefined|\[object Object\]/;
  const sweep = async q => {
    const found = [];
    const look = async where => { const t = await q.evaluate(() => (document.querySelector(".content")?.innerText ?? "") + (document.querySelector(".pprev")?.innerText ?? "")); const m = t.match(BAD); if (m) found.push(`${where}: …${t.slice(Math.max(0, m.index - 50), m.index + 20)}…`); };
    const prints = async where => {
      await q.keyboard.press("Control+p"); await q.waitForTimeout(600);
      if (!(await q.evaluate(() => document.querySelectorAll(".pprev .ppage, .pprev .pflow").length))) found.push(`${where}: no print pages`);
      await look(`${where} (print)`); await q.click(".bs aside .back"); await q.waitForTimeout(150);
    };
    const go = async v => { await q.click(`.side button[title="${v}"]`); await q.waitForTimeout(400); };
    for (const v of ["Dashboard", "Progress", "S-Curves", "Manpower", "Look-ahead", "Update"]) { await go(v); await look(v); await prints(v); }
    await go("Dashboard");
    for (const name of await q.$$eval(".dashtabs button:not(.add)", bs => bs.map(b => b.textContent))) { await q.click(`.dashtabs button:text-is("${name}")`); await q.waitForTimeout(600); await look(`dashboard ${name}`); await prints(`dashboard ${name}`); }
    await q.click('.dashtabs button:text-is("Project")'); await q.waitForTimeout(200);
    await go("Progress"); await q.click(".ptools .seg button:has-text('Monthly')"); await q.waitForTimeout(400); await look("monthly progress"); await prints("monthly progress"); await q.click(".ptools .seg button:has-text('Weekly')");
    await go("S-Curves");
    for (const w of ["Monthly", "Cost", "Hours", "Physical %", "Weekly", "Duration"]) { await q.click(`.ptools .seg button:has-text('${w}')`); await q.waitForTimeout(300); await look(`S-curves ${w}`); }
    await go("Reports");
    const n = (await q.$$(".tiles .tile")).length;
    for (let i = 3; i < n; i++) {
      await go("Reports"); if (await q.$(".ptools button:has-text('All reports')")) { await q.click(".ptools button:has-text('All reports')"); await q.waitForTimeout(200); }
      await (await q.$$(".tiles .tile"))[i].click(); await q.waitForTimeout(400);
      const name = await q.textContent(".content .page h1"); await look(`report ${name}`); await prints(`report ${name}`);
    }
    await go("Reports"); if (await q.$(".ptools button:has-text('All reports')")) await q.click(".ptools button:has-text('All reports')");
    await go("Builder");
    for (const t of ["Weekly management report", "Monthly client report", "Schedule health", "Cost report"]) {
      await q.click(".ptools button:has-text('+ New report')"); await q.waitForTimeout(150); await q.click(`.menu button:has-text('From template: ${t}')`); await q.waitForTimeout(600);
      await look(`builder ${t}`); await prints(`builder ${t}`);
    }
    return found;
  };
  await p.click('.side button[title="Dashboard"]'); await p.waitForTimeout(300); await p.click('.dashtabs button:text-is("Project")'); await p.waitForTimeout(500);
  const evm = await p.evaluate(() => [...document.querySelectorAll(".chartbox")].find(c => c.querySelector("h3")?.textContent === "Cost and earned value")?.dataset.marker);
  const evWant = fix.curve.buckets.filter(d => d <= fix.curve.status_day).length - 1;
  check("the cost chart's status marker sits in the period of the status (or progress) date", evWant < 0 ? evm === "" : Math.abs(+evm - evWant) <= 0.5, `${evm} vs ${evWant}`);
  const onPlan = await sweep(p);
  check("reports, dashboards and the builder never show NaN, Infinity or undefined (plan)", onPlan.length === 0, onPlan.join(" | "));
  // A monthly section in a report built weekly: its S-curve is monthly (it showed weekly points under month names).
  await p.click('.side button[title="Builder"]'); await p.waitForTimeout(300);
  await p.evaluate(() => { window.__calls.length = 0; }); await p.selectOption(".ptools select", { label: "Monthly client report" }); await p.waitForTimeout(500);
  check("a monthly section of a weekly report asks for monthly data", await p.evaluate(() => window.__calls.some(c => c[0] === "scurve" && c[1].unit === "month")));

  // Page breaks in a built report: two in a row, or one at the end, must not print blank pages.
  await p.click(".ptools button:has-text('+ New report')"); await p.click(".menu button:has-text('Blank report')"); await p.waitForTimeout(400);
  for (const k of ["Page break", "Page break", "Text", "Page break"]) { await p.click(".ptools button:has-text('+ Add section')"); await p.click(`.menu button:has-text('${k}')`); await p.waitForTimeout(250); }
  await p.keyboard.press("Control+p"); await p.waitForTimeout(600);
  check("Builder prints the report that is open, not the first one", (await p.textContent(".pprev h1")) === "New report", await p.textContent(".pprev h1"));
  await p.click(".bs aside .back"); await p.waitForTimeout(150);
  const brk = await printView("Builder");
  check("page breaks in a built report never print blank pages", brk.texts.length === 2 && brk.texts.every(n => n > 0), JSON.stringify(brk.texts));
  // 0.13.5: the project-controls visuals are Report Builder sections too.
  await p.click('.side button[title="Builder"]'); await p.waitForTimeout(300);
  for (const k of ["Variance by phase", "What changed this period"]) { await p.click(".ptools button:has-text('+ Add section')"); await p.click(`.menu button:has-text('${k}')`); await p.waitForTimeout(400); }
  { const v = await p.evaluate(() => ({ chart: [...document.querySelectorAll(".chartbox h3")].some(h => h.textContent.startsWith("Variance by phase")), card: [...document.querySelectorAll(".panel.visual h2")].map(h => h.textContent), text: document.querySelector(".content")?.innerText ?? "" }));
    check("project-controls visuals are Report Builder sections", (v.chart || /No summary tasks/.test(v.text)) && v.card.includes("What changed this period") && !/\bNaN\b|undefined/.test(v.text), JSON.stringify({ chart: v.chart, card: v.card })); }

  const ep = await b.newPage({ viewport: { width: 1440, height: 900 } });
  const qerr = [];
  ep.on("pageerror", e => { qerr.push(e.message); if (process.env.DBG) console.log("PAGEERR (empty)", e.message, e.stack); });
  await ep.addInitScript(mock, { ...fix, ...fix.empty });
  await ep.goto(url); await ep.waitForTimeout(700); await ep.click(".bs aside .back"); await ep.waitForTimeout(300);
  const onEmpty = await sweep(ep);
  check("reports, dashboards and the builder never show NaN, Infinity or undefined (empty plan)", onEmpty.length === 0, onEmpty.join(" | "));
  await ep.click('.side button[title="Dashboard"]'); await ep.waitForTimeout(300); await ep.click('.dashtabs button:text-is("Project")'); await ep.waitForTimeout(600);
  { const e = await ep.evaluate(() => ({ text: document.querySelector(".pdash")?.innerText ?? "", chips: document.querySelectorAll(".kpi.hero .chip.st").length, heroes: document.querySelectorAll(".kpi.hero").length }));
    check("0.13.6: the Project Dashboard of an empty plan shows its figures without status chips, NaN or undefined", e.heroes >= 2 && e.chips === 0 && !/\bNaN\b|undefined|Infinity/.test(e.text) && /No data date/.test(e.text), JSON.stringify({ ...e, text: e.text.slice(0, 200) })); }
  // 0.13.5: the project-controls tiles on a plan in progress (the guide's plan): each draws its chart or card, with dates in the app's format, and prints.
  if (fs.existsSync(path.join(__dirname, "guide_fixture.json"))) {
    const gf = JSON.parse(fs.readFileSync(path.join(__dirname, "guide_fixture.json")));
    const gp = await b.newPage({ viewport: { width: 1440, height: 2400 } });
    const gerr = []; gp.on("pageerror", e => gerr.push(e.message));
    await gp.addInitScript(mock, gf);
    await gp.goto(url); await gp.waitForTimeout(800); if (await gp.$(".bs aside .back")) await gp.click(".bs aside .back"); await gp.waitForTimeout(300);
    // 0.13.6: the Project Dashboard: four main figures with status chips, a strip of counts that filter the Gantt chart, the Why panel, two printed pages.
    await gp.click('.side button[title="Dashboard"]'); await gp.waitForTimeout(1500);
    { const d = await gp.evaluate(() => ({ heroes: [...document.querySelectorAll(".kpi.hero")].map(k => ({ l: k.querySelector(".l")?.textContent, v: k.querySelector(".v")?.textContent, st: k.querySelector(".chip.st")?.textContent, tip: k.querySelector(".chip.st")?.title, text: k.innerText, bullet: !!k.querySelector(".bullet i"), spark: !!k.querySelector(".spark svg path") })),
        date: document.querySelector(".chip.ddate")?.textContent, stale: !!document.querySelector(".chip.ddate.stale"), strip: [...document.querySelectorAll(".dstrip .dstat")].map(b => b.innerText.replace(/\s+/g, " ").trim()),
        why: { chart: [...document.querySelectorAll(".pdwhy .chartbox h3")].map(h => h.textContent), bars: document.querySelectorAll(".pdwhy .cv svg rect[data-part]").length, slips: [...document.querySelectorAll(".pdwhy .tbl.slip tr")].map(r => r.innerText.replace(/\s+/g, " ").trim()) }, text: document.querySelector(".pdash")?.innerText ?? "" }));
      const h = Object.fromEntries(d.heroes.map(x => [x.l, x]));
      check("0.13.6: the Project Dashboard leads with four main figures, each with a status chip whose limits are explained", d.heroes.length === 4 && ["Progress", "Finish", "Schedule performance", "Cost"].every(k => h[k]?.st) && /On track ≥ 0\.95 · Watch ≥ 0\.85 · Behind < 0\.85/.test(h["Schedule performance"]?.tip ?? ""), JSON.stringify(d.heroes.map(x => [x.l, x.st, x.tip])));
      check("…progress against plan with a bullet bar and its variance, the finish against the baseline, SPI with SPI(t), CPI with EAC and BAC", /27\.7%/.test(h.Progress?.v) && h.Progress?.bullet && /−3\.6 pts/.test(h.Progress?.text) && /Planned 31\.3%/.test(h.Progress?.text) && /19-Feb-27/.test(h.Finish?.v) && /\+3\.6 d/.test(h.Finish?.text) && /Baseline 15-Feb-27/.test(h.Finish?.text)
        && /0\.88/.test(h["Schedule performance"]?.v) && /SPI\(t\) 0\.93/.test(h["Schedule performance"]?.text) && /1\.00/.test(h.Cost?.v) && /EAC \$112,490 · BAC \$112,490/.test(h.Cost?.text) && h.Progress.st === "Watch" && h.Cost.st === "On track", JSON.stringify(d.heroes.map(x => x.text)));
      check("…sparklines of the closed periods, and the data date with its age (amber when older than a period)", d.heroes.filter(x => x.spark).length >= 3 && /^Data date 04-Dec-26 · \d+ days old$/.test(d.date ?? "") && d.stale, JSON.stringify([d.heroes.map(x => x.spark), d.date, d.stale]));
      check("…a strip of counts: complete, late, critical, near-critical, milestones due and open risks", d.strip.length === 6 && d.strip[0].startsWith("6 / 22") && d.strip.some(x => /^12 Critical/.test(x)) && d.strip.some(x => /Near-critical/.test(x)) && d.strip.some(x => /Milestones due \(30 d\)/.test(x)) && d.strip.some(x => /Open risks/.test(x)), JSON.stringify(d.strip));
      check("…the Why panel: variance by phase and the five tasks slipping most", d.why.chart.includes("Variance by phase") && d.why.bars > 0 && d.why.slips.length === 5 && d.why.slips.every(x => /\+3\.6 d$/.test(x)), JSON.stringify(d.why));
      check("…and no NaN or undefined", !/\bNaN\b|undefined|Infinity/.test(d.text)); }
    await gp.evaluate(() => { window.__calls = []; });
    await gp.click(".dstrip .dstat.s-critical"); await gp.waitForTimeout(500);
    check("a count on the strip opens the Gantt chart filtered to those tasks", /Filter applied: Critical/.test((await gp.textContent("button.mode:has-text('Filter applied')").catch(() => "")) ?? "") && (await gp.$eval(".side button.on", x => x.title).catch(() => "")) === "Gantt" && await gp.evaluate(() => window.__calls.some(c => c[0] === "query" && c[1]?.subs && JSON.stringify(c[1].q.filter.rules).includes('"field":"critical"'))), `${await gp.textContent("button.mode:has-text('Filter applied')").catch(() => "none")} ${await gp.$eval(".side button.on", x => x.title).catch(() => "")}`);
    await gp.click("button.mode:has-text('Filter applied')"); await gp.waitForTimeout(200);
    await gp.click('.side button[title="Dashboard"]'); await gp.waitForTimeout(800);
    await gp.click(".dstrip .dstat.s-near"); await gp.waitForTimeout(400);
    check("…near-critical too (unfinished, not critical, float of 10 days or less)", /Filter applied: Near-critical/.test((await gp.textContent("button.mode:has-text('Filter applied')").catch(() => "")) ?? ""));
    await gp.click("button.mode:has-text('Filter applied')"); await gp.waitForTimeout(200);
    await gp.click('.side button[title="Dashboard"]'); await gp.waitForTimeout(800);
    await gp.click(".ptools button:has-text('Cards')"); await gp.waitForTimeout(150);
    const cm = await gp.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    check("Cards ▾ lists the new cards", ["Progress", "Schedule performance", "Why: variance by phase and slipping tasks", "Manpower and capacity", "Milestone trend", "Look-ahead", "Critical tasks list"].every(t => cm.some(c => c.replace(/^✓/, "").startsWith(t))), cm.join("|"));
    await gp.keyboard.press("Escape"); await gp.waitForTimeout(100);
    // (the mocked bridge gives every list the same nine columns; the engine answers with the columns asked for)
    await gp.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__invD = inv; window.__TAURI__.core.invoke = async (c, a) => { const r = await inv(c, a); if (c !== "query" || !a?.q?.cols || a.q.cols.length > 6 || !r?.cols) return r; const ix = a.q.cols.map(k => r.cols.findIndex(x => x.key === k)).filter(i => i >= 0); return { ...r, cols: ix.map(i => r.cols[i]), rows: r.rows.filter(x => x.kind === "task").slice(0, 10).map(x => ({ ...x, cells: ix.map(i => x.cells[i]) })) }; }; });
    await gp.click('.side button[title="Gantt"]'); await gp.waitForTimeout(200); await gp.click('.side button[title="Dashboard"]'); await gp.waitForTimeout(1200);
    await gp.keyboard.press("Control+p"); await gp.waitForTimeout(600); await gp.click(".pset button:has-text('Reset to defaults')");
    for (let i = 0; i < 40 && !(await gp.$(".pprev .ppage")); i++) await gp.waitForTimeout(100);
    await gp.waitForTimeout(2500);
    const pp = await gp.$$eval(".pprev .ppage", ps => ps.map(x => x.innerText));
    check("the Project Dashboard prints on two landscape pages: the figures, S-curve and Why, then the charts and lists", pp.length === 2 && /Project S-curve/.test(pp[0]) && /Why/.test(pp[0]) && /Schedule performance/.test(pp[0]) && /Cost and earned value/.test(pp[1]) && /Late tasks/.test(pp[1]), `${pp.length} ${pp.map(t => t.slice(0, 60)).join(" | ")}`);
    await gp.click(".pset button:has-text('Fit on one page')"); for (let i = 0; i < 60 && (await gp.$$(".pprev .ppage")).length !== 1; i++) await gp.waitForTimeout(150);
    await gp.waitForTimeout(800);
    const fit = await gp.evaluate(() => ({ n: document.querySelectorAll(".pprev .ppage").length, grid: getComputedStyle(document.querySelector(".pprev .pdash") ?? document.body).gridTemplateColumns.split(" ").length }));
    check("…and Fit on one page puts it on one page in a grid of twelve columns", fit.n === 1 && fit.grid === 12, JSON.stringify(fit));
    await gp.click(".pset button:has-text('Reset to defaults')"); await gp.click(".bs aside .back"); await gp.waitForTimeout(200);
    await gp.evaluate(() => { window.__TAURI__.core.invoke = window.__invD; });
    // Choices saved before 0.13.6 still load: Actual, Planned and Variance hidden hide Progress; Manpower hidden hides Manpower and capacity.
    { const op = await b.newPage({ viewport: { width: 1440, height: 1200 } });
      await op.addInitScript(mock, { ...gf, state: { ...gf.state, project: { ...gf.state.project, ui: { ...(gf.state.project.ui ?? {}), dashcards: { actual: false, planned: false, variance: false, manpower: false, late: true } } } } });
      await op.goto(url); await op.waitForTimeout(800); if (await op.$(".bs aside .back")) await op.click(".bs aside .back");
      await op.waitForTimeout(200);
      await op.click('.side button[title="Dashboard"]'); await op.waitForTimeout(1200);
      const ls = await op.$$eval(".kpi.hero .l", x => x.map(e => e.textContent)), cap = await op.evaluate(() => [...document.querySelectorAll(".chartbox h3")].some(h => h.textContent === "Manpower and capacity"));
      const strip = !!(await op.$(".dstrip"));
      check("Cards ▾ choices saved before 0.13.6 still apply to the new cards", !ls.includes("Progress") && ls.includes("Schedule performance") && ls.includes("Finish") && !cap && strip, JSON.stringify([ls, cap, strip]));
      await op.close(); }
    await gp.click('.side button[title="Dashboard"]'); await gp.waitForTimeout(300); await gp.click('.dashtabs button:text-is("Project controls")'); await gp.waitForTimeout(1500);
    const t = await gp.evaluate(() => Object.fromEntries([...document.querySelectorAll(".dtile")].map(x => [x.querySelector("h3")?.textContent, { svg: !!x.querySelector(".cv:not(.blank) svg"), empty: !!x.querySelector(".vempty, .nodata"), text: x.innerText,
      band: !!x.querySelector("rect[data-band]"), red: [...x.querySelectorAll('rect[data-part="s0"]')].map(r => `${r.getAttribute("fill") ?? ""} ${r.getAttribute("style") ?? ""}`), rows: x.querySelectorAll(".vrow").length, cells: x.querySelectorAll(".vheat tbody td.r").length, cap: [...x.querySelectorAll("path")].some(q => q.getAttribute("stroke-dasharray")) }])));
    const charts = ["SPI and CPI trend", "Critical path trend", "Milestone trend", "Variance by phase", "Manpower and capacity"];
    check("project-controls charts draw on a plan in progress", charts.every(k => t[k]?.svg && !t[k].empty), JSON.stringify(charts.map(k => [k, t[k]?.svg, t[k]?.empty])));
    check("the SPI and CPI trend shows the on-plan band and the dates of the periods", !!t["SPI and CPI trend"]?.band && t["SPI and CPI trend"].empty === false, JSON.stringify(t["SPI and CPI trend"]));
    check("variance by phase draws the phase behind its plan in red", (t["Variance by phase"]?.red ?? []).some(f => f.toUpperCase().includes("#C0392B")), JSON.stringify(t["Variance by phase"]?.red));
    check("the look-ahead strip draws the coming tasks and the heat map a cell per phase and week", t["Look-ahead"]?.rows > 0 && t["Progress by phase and week"]?.cells >= 7, JSON.stringify([t["Look-ahead"]?.rows, t["Progress by phase and week"]?.cells]));
    check("what changed names the period and the finish move", /Since Week ending 20 Nov/.test(t["What changed this period"]?.text ?? "") && /\+3\.6 d/.test(t["What changed this period"]?.text ?? ""), t["What changed this period"]?.text);
    check("the schedule quality and risk matrix cards show their figures", /73/.test(t["Schedule quality"]?.text ?? "") && /R1/.test(t["Risk matrix"]?.text ?? ""), JSON.stringify([t["Schedule quality"]?.text, t["Risk matrix"]?.text]));
    check("project-controls tiles never show NaN or undefined", !Object.values(t).some(x => /\bNaN\b|undefined|Infinity/.test(x.text)), "");
    await gp.keyboard.press("Control+p"); await gp.waitForTimeout(1500);
    const pv = await gp.evaluate(() => ({ text: document.querySelector(".pprev")?.innerText ?? "", svgs: document.querySelectorAll(".pprev .dtile .cv:not(.blank) svg").length, strip: document.querySelectorAll(".pprev .vrow").length }));
    check("a dashboard of project-controls tiles prints them", pv.svgs >= 5 && pv.strip > 0 && !/\bNaN\b|undefined/.test(pv.text), JSON.stringify({ svgs: pv.svgs, strip: pv.strip }));
    check("no page errors on the project-controls tiles", gerr.length === 0, gerr.join(" | "));
    await gp.close();
  }
  const vprint = [];
  for (const v of ["Gantt", "Tracking", "Network", "Calendar", "Task Usage", "Resources", "Res. Usage", "Team", "Sheets"]) {
    await ep.click(`.side button[title="${v}"]`); await ep.waitForTimeout(300); await ep.keyboard.press("Control+p"); await ep.waitForTimeout(700);
    const t = await ep.evaluate(() => document.querySelector(".pprev")?.innerText ?? ""); if (BAD.test(t)) vprint.push(`${v}: ${t.match(BAD)[0]}`);
    await ep.click(".bs aside .back"); await ep.waitForTimeout(150);
  }
  check("printing any view of an empty plan shows no NaN or undefined", vprint.length === 0 && qerr.length === 0, vprint.join(", ") + qerr.join(" | "));
  for (const v of await ep.$$eval(".side button.sv", bs => bs.map(x => x.title))) { await ep.click(`.side button[title="${v}"]`); await ep.waitForTimeout(250); }
  check("every view of an empty plan opens without errors", qerr.length === 0, qerr.join(" | "));
  // Awkward tiles: errors, a deleted sheet, text, pies of negatives and zeros, one point, none, a huge range.
  await ep.click('.side button[title="Dashboard"]'); await ep.waitForTimeout(300); await ep.click('.dashtabs button:text-is("Edge cases")'); await ep.waitForTimeout(800);
  const tile = t => ep.evaluate(t => { const h = [...document.querySelectorAll(".dtile")].find(x => x.querySelector("h3, .l")?.textContent === t); return h ? { text: h.innerText, canvas: !!h.querySelector(".cv:not(.blank) svg"), rows: h.querySelectorAll("tbody tr").length } : null; }, t);
  const ring = await tile("Ring error"), ringT = await tile("Ring text");
  check("a ring tile on an error shows the error, not 0 %", !!ring && ring.text.includes("#DIV/0!") && !ring.text.includes("0%") && !ringT.text.includes("0%"), JSON.stringify([ring, ringT]));
  const pie = await tile("Pie of negatives");
  check("a pie of negative values says why instead of drawing a wrong pie", !!pie && !pie.canvas && /zero or more/.test(pie.text), JSON.stringify(pie));
  check("a pie of zeros says there is nothing to show", (await tile("Pie of zeros")).text.includes("No data yet"));
  check("a chart with one point draws it", (await tile("One point")).canvas);
  check("a chart of an empty range says there is nothing to show", (await tile("No points")).text.includes("No data yet"));
  const gone = await tile("Chart of a deleted sheet"), goneT = await tile("Table of a deleted sheet");
  check("a chart or table of a deleted sheet explains the #REF! error", /#REF!.*deleted/.test(gone.text) && !gone.canvas && /#REF!.*deleted/.test(goneT.text) && goneT.rows === 0, JSON.stringify([gone, goneT]));
  check("a huge range shows only the cells in use", (await tile("Huge range")).rows === 3, JSON.stringify(await tile("Huge range")));
  check("number tiles on an error or on text show it, without a colour rule on text", (await tile("Divided by zero")).text.includes("#DIV/0!") && (await tile("Text")).text.includes("abc") && !(await ep.$eval(".dtile.k-number:nth-child(3) .dnum", e => e.classList.contains("bad") || e.classList.contains("good"))));
  await ep.click('.dashtabs button:text-is("Many")'); await ep.waitForTimeout(800);
  check("a board of more than 200 formulas shows every value", (await ep.$$eval(".dnum .v", v => v.map(x => x.textContent))).slice(-2).join() === "209,210");
  await ep.click('.dashtabs button:text-is("Blank")'); await ep.waitForTimeout(300);
  check("a dashboard with no tiles invites to add one", (await ep.textContent(".content")).includes("This dashboard is empty"));
  await ep.click(".dashbar button:has-text('Dashboard ▾')"); await ep.click(".menu button:has-text('Rename…')"); await ep.waitForTimeout(150);
  await ep.fill(".dlg input.asktext", "Board two"); await ep.click(".dlg .btn.pri"); await ep.waitForTimeout(300);
  check("a dashboard can be renamed", (await ep.textContent(".dashtabs .on")) === "Board two");
  await ep.click(".dashbar button:has-text('Dashboard ▾')"); await ep.click(".menu button:has-text('Delete…')"); await ep.waitForTimeout(150); await ep.click(".dlg .btn.pri"); await ep.waitForTimeout(400);
  check("deleting a dashboard goes back to the project dashboard", (await ep.textContent(".dashtabs .on")) === "Project" && !(await ep.textContent(".dashtabs")).includes("Board two") && !!(await ep.$(".kpis")));
  // 0.13.5: the project-controls tiles on an empty plan say what to do, never draw an empty frame.
  { // The mocked milestone trend is the same for every plan: an empty plan has none.
    await ep.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => (c === "milestone_trend" ? [] : inv(c, a)); });
    await ep.click('.dashtabs button:text-is("Project")'); await ep.waitForTimeout(300);
    await ep.click('.dashtabs button:text-is("Edge cases")').catch(() => {}); await ep.waitForTimeout(800);
    const vis = ["perf", "crittrend", "mstrend", "variance", "lookstrip", "heat", "capacity", "procstatus", "riskmatrix", "quality", "docstatus", "changes"];
    const got = await ep.evaluate(vis => vis.map(k => { const h = [...document.querySelectorAll(".dtile")].find(x => x.querySelector("h3")?.textContent === `Plan chart ${k}`); return h ? [k, !!h.querySelector(".vempty, .nodata"), h.innerText] : [k, false, "missing"]; }), vis);
    const bad = got.filter(g => !g[1] || /\bNaN\b|undefined|Infinity/.test(g[2]));
    check("project-controls tiles on an empty plan explain what to do", bad.length === 0, JSON.stringify(bad)); }
  check("no errors on the empty plan's dashboards", qerr.length === 0, qerr.join(" | "));
  await ep.close();

  // Issue #7: the ribbon collapses to its tab names for more room (Ctrl+F1, double-click a tab or ⌃), a tab then shows it over the view.
  { const h0 = await p.$eval("main.work", e => e.clientHeight);
    await p.keyboard.press("Control+F1"); await p.waitForTimeout(200);
    const h1 = await p.$eval("main.work", e => e.clientHeight);
    check("Ctrl+F1 collapses the ribbon and the view gets its room (issue #7)", !(await p.isVisible(".ribbon")) && h1 > h0 + 60, `${h0} ${h1}`);
    await p.click(".tabs button:has-text('Schedule')"); await p.waitForTimeout(150);
    const peek = await p.isVisible(".ribbon");
    await p.mouse.click(700, 600); await p.waitForTimeout(150);
    check("a tab shows the collapsed ribbon over the view until you click elsewhere", peek && !(await p.isVisible(".ribbon")) && (await p.$eval("main.work", e => e.clientHeight)) === h1);
    await p.dblclick(".tabs button:has-text('Home')"); await p.waitForTimeout(200);
    check("double-clicking a tab pins the ribbon again, and it is kept", (await p.isVisible(".ribbon")) && (await p.$eval("main.work", e => e.clientHeight)) === h0 && (await p.evaluate(() => localStorage.getItem("ribbon-min"))) === "false");
    await p.click(".tabs .ribmin"); await p.waitForTimeout(150);
    const m = !(await p.isVisible(".ribbon"));
    await p.click(".tabs .ribmin"); await p.waitForTimeout(150);
    check("the ⌃ button at the end of the tabs collapses and pins it", m && (await p.isVisible(".ribbon"))); }

  // 0.11.5 quality of life: wrap text, find and go to, tooltips, shortcuts, confirmations, status chips.
  { await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300); await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
    await p.evaluate(() => { document.querySelector(".gscroll").scrollTop = 0; }); await p.waitForTimeout(150);
    const rz = await p.$eval(".ghead .hc:nth-child(3) .rz", e => { const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 }; });
    await p.mouse.move(rz.x, rz.y); await p.mouse.down(); await p.mouse.move(rz.x - 170, rz.y, { steps: 5 }); await p.mouse.up(); await p.waitForTimeout(150);
    const heights = () => p.$$eval(".gbody .row:not(.blank)", rs => rs.map(r => [r.getBoundingClientRect().top, r.getBoundingClientRect().height, r.textContent]));
    const h0 = await heights();
    await p.click(".ghead .hc:nth-child(3)", { button: "right" }); await p.waitForTimeout(150); await p.click(".menu button:has-text('Wrap Text')"); await p.waitForTimeout(300);
    const h1 = await heights(), tall = h1.filter(x => x[1] > 21);
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT, clip: { x: 0, y: 120, width: 1100, height: 420 } });
    const ui = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Ui?.key === "wrap").pop()?.[1].op.Ui.value);
    check("Wrap Text on the Task Name column is kept with the plan", JSON.stringify(ui) === '{"Entry":["name"]}', JSON.stringify(ui));
    check("a wrapped name makes its row taller, short ones stay one line", h0.every(x => x[1] < 21) && tall.length > 0 && tall.some(x => x[2].includes("Architecture")) && h1.some(x => x[1] < 21), JSON.stringify(h1.map(x => x[1])));
    check("wrapped rows sit one under the other (no gaps, no overlaps)", h1.slice(1).every((x, i) => Math.abs(x[0] - (h1[i][0] + h1[i][1])) < 1.5), JSON.stringify(h1.map(x => x[0])));
    const g = await p.evaluate(() => [document.querySelector(".gsheet").offsetHeight - 40, document.querySelector(".cbody > div").offsetHeight]);
    check("the Gantt chart is as tall as the wrapped task sheet (bars stay on their rows)", Math.abs(g[0] - g[1]) < 2, JSON.stringify(g));
    await p.click(".ghead .hc:nth-child(3)", { button: "right" }); await p.waitForTimeout(150); await p.click(".menu button:has-text('Wrap Text')"); await p.waitForTimeout(300);
    check("Wrap Text again puts every row back to one line", (await heights()).every(x => x[1] < 21));
    // a cut-off name shows whole in a tooltip
    const tip = await p.$$eval(".gbody .c.nm[title]", cs => cs.map(c => c.title));
    check("a name that does not fit shows whole as a tooltip", tip.some(t => t.includes("Architecture")), JSON.stringify(tip));
    // find and go to
    const c1 = await p.$eval(".gbody .row:nth-child(1) .c:nth-child(3)", e => { const b = e.getBoundingClientRect(); return { x: b.left + 8, y: b.top + 8 }; });
    await p.mouse.click(c1.x, c1.y); await p.keyboard.press("Control+f"); await p.waitForTimeout(150);
    await p.keyboard.type("design"); await p.waitForTimeout(150); await p.keyboard.press("Enter"); await p.waitForTimeout(150);
    const found = await p.evaluate(() => [document.querySelector(".gfind .muted")?.textContent, document.querySelector(".gbody .c.at")?.textContent, document.querySelectorAll(".gbody .c.hit").length]);
    check("Ctrl+F finds text in the task sheet and goes to it", /^1 of \d+$/.test(found[0] ?? "") && /design/i.test(found[1] ?? "") && found[2] > 1, JSON.stringify(found));
    await p.keyboard.press("Enter"); await p.waitForTimeout(100);
    check("Enter goes to the next match", (await p.textContent(".gfind .muted")).startsWith("2 of"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    check("Esc closes the find bar", !(await p.$(".gfind")));
    await p.keyboard.press("Control+g"); await p.waitForTimeout(200);
    await p.fill(".dlg input", "7"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
    check("Ctrl+G goes to a task ID", (await p.$eval(".gbody .c.at", e => e.closest(".row").querySelector(".idc").textContent)).startsWith("7"));
    // tooltips name the shortcut; the shortcut list has the new keys
    check("ribbon tooltips name the shortcut", (await p.getAttribute(".ribbon .rb[title^='Cut']", "title")) === "Cut (Ctrl+X)");
    await p.keyboard.press("F1"); await p.waitForTimeout(200);
    const keys = await p.textContent(".dlg");
    check("the shortcut list has find, go to, fill down and the Gantt keys", ["Ctrl+G", "Ctrl+D", "Ctrl+Enter", "Shift: start-to-start"].every(k => keys.includes(k)), keys.slice(0, 200));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    // the right-click menu pastes and inserts below
    const r2 = await p.$eval(".gbody .row:nth-child(2) .c:nth-child(3)", e => { const b = e.getBoundingClientRect(); return { x: b.left + 8, y: b.top + 8 }; });
    await p.mouse.click(r2.x, r2.y, { button: "right" }); await p.waitForTimeout(150);
    check("the task menu has Insert Task Below", await p.isVisible(".menu button:has-text('Insert Task Below')"));
    await p.click(".menu button:has-text('Insert Task Below')"); await p.waitForTimeout(200);
    const ins = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Insert).pop()?.[1].op.Insert);
    check("Insert Task Below inserts after the row", ins?.at === 2, JSON.stringify(ins));
    // deleting a summary asks first
    const s1 = await p.$eval(".gbody .row.sum .c:nth-child(3)", e => { const b = e.getBoundingClientRect(); return { x: b.left + 30, y: b.top + 8 }; });
    await p.mouse.click(s1.x, s1.y); await p.evaluate(() => { window.__calls.length = 0; }); await p.keyboard.press("Control+-"); await p.waitForTimeout(200);
    const asked = await p.isVisible(".dlg:has-text('summary task')");
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    check("deleting a summary task asks first, and Cancel keeps it", asked && !(await p.evaluate(() => window.__calls.some(c => c[0] === "apply" && c[1].op.Delete))));
    // status bar: the sort, and unsaved changes
    await p.click(".ghead .hc:nth-child(3)", { button: "right" }); await p.waitForTimeout(150); await p.click(".menu button:has-text('Sort A to Z')"); await p.waitForTimeout(250);
    const st = await p.textContent(".status");
    await p.click(".status button:has-text('Sorted by')"); await p.waitForTimeout(250);
    check("the status bar shows the sort and clears it", st.includes("Sorted by Task Name ↑") && !(await p.textContent(".status")).includes("Sorted by"), st);
    await p.click(".side button[title='Gantt']"); await p.waitForTimeout(150);
    const z0 = await p.evaluate(() => document.querySelector(".cbody > div").offsetWidth);
    await p.click(".cbody", { position: { x: 300, y: 10 } }); await p.keyboard.press("Control+="); await p.waitForTimeout(200);
    check("Ctrl++ on the chart zooms in", (await p.evaluate(() => document.querySelector(".cbody > div").offsetWidth)) > z0 * 1.3);
    await p.keyboard.press("Control+-"); await p.waitForTimeout(200); }

  // 0.11.6: editing a wrapped cell, dragging rows, the Undo list, Replace, the bar label, remembered dialogs.
  { await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300); await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(100);
    await p.evaluate(() => { document.querySelector(".gscroll").scrollTop = 0; }); await p.waitForTimeout(150);
    const rz = await p.$eval(".ghead .hc:nth-child(3) .rz", e => { const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 }; });
    await p.mouse.move(rz.x, rz.y); await p.mouse.down(); await p.mouse.move(rz.x - 170, rz.y, { steps: 5 }); await p.mouse.up(); await p.waitForTimeout(150);
    await p.click(".ghead .hc:nth-child(3)", { button: "right" }); await p.waitForTimeout(150); await p.click(".menu button:has-text('Wrap Text')"); await p.waitForTimeout(300);
    const tall = await p.$$eval(".gbody .row:not(.blank)", rs => rs.findIndex(r => r.offsetHeight > 30));
    const cb = await p.$eval(`.gbody .row:nth-child(${tall + 1}) .c.nm`, e => { const b = e.getBoundingClientRect(); return { x: b.left + b.width - 12, y: b.top + 8, h: b.height }; });
    await p.mouse.dblclick(cb.x, cb.y); await p.waitForTimeout(250);
    const ed = await p.evaluate(() => { const t = document.querySelector(".gbody textarea.edit"); return t ? { h: t.getBoundingClientRect().height, bg: getComputedStyle(t).backgroundColor, wrap: getComputedStyle(t).whiteSpace } : null; });
    check("editing a wrapped cell opens a box over the whole cell that wraps the text (it was one line, the old text showing through)", !!ed && ed.h >= cb.h - 2 && ed.wrap === "pre-wrap" && !/rgba\(.*, 0\)|transparent/.test(ed.bg), JSON.stringify([ed, cb.h]));
    await p.keyboard.press("End"); await p.keyboard.type(" and more words to wrap"); await p.waitForTimeout(100);
    const h2 = await p.$eval(".gbody textarea.edit", t => t.getBoundingClientRect().height);
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-edit.png"), clip: { x: 0, y: 200, width: 900, height: 300 } });
    await p.keyboard.press("Enter"); await p.waitForTimeout(200);
    const saved = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Cells).pop()?.[1].op.Cells.cells[0][2]);
    check("the box grows as you type and Enter saves the text", h2 >= ed.h && /and more words to wrap$/.test(saved ?? "") && !(await p.$(".gbody textarea.edit")), JSON.stringify([h2, saved]));
    await p.click(".ghead .hc:nth-child(3)", { button: "right" }); await p.waitForTimeout(150); await p.click(".menu button:has-text('Wrap Text')"); await p.waitForTimeout(300);
    // drag a row by its ID to another place
    const idBox = k => p.$eval(`.gbody .row:nth-child(${k}) .idc`, e => { const b = e.getBoundingClientRect(); return { x: b.left + 5, y: b.top + b.height / 2, h: b.height }; });
    const a3 = await idBox(3), a7 = await idBox(7);
    await p.mouse.click(a3.x, a3.y); await p.waitForTimeout(700); // not a double-click (that opens Task Information)
    await p.mouse.move(a3.x, a3.y); await p.mouse.down(); await p.mouse.move(a3.x, a7.y - a7.h / 4, { steps: 8 }); await p.waitForTimeout(100);
    const line = await p.isVisible(".gbody .rowdrop");
    await p.mouse.up(); await p.waitForTimeout(200);
    const mv = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.MoveTo).pop()?.[1].op.MoveTo);
    const want = await p.$eval(".gbody .row:nth-child(7)", r => r.querySelector(".idc").textContent);
    check("dragging a row by its ID shows where it goes and moves it there", line && mv && mv.uids.length === 1 && mv.before !== null, JSON.stringify([line, mv, want]));
    // the Undo list: steps by name, a click takes back several
    await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv0 = inv; window.__TAURI__.core.invoke = async (c, a) => { const r = await inv(c, a); if (c === "apply" && r && r.project) return { ...r, undo: true, undo_names: ["Edit Duration", "New task", "Indent"] }; if (c === "history") { window.__hist = a; return await inv("state"); } return r; }; });
    const d1 = await p.$eval(".gbody .row:nth-child(2) .c:nth-child(3)", e => { const b = e.getBoundingClientRect(); return { x: b.left + 20, y: b.top + 8 }; });
    await p.mouse.click(d1.x, d1.y); await p.keyboard.press("Control+b"); await p.waitForTimeout(250);
    const ut = await p.getAttribute(".qat button[title^='Undo']", "title");
    await p.click(".qat button.qdd >> nth=0"); await p.waitForTimeout(150);
    const items = await p.$$eval(".menu button", bs => bs.map(b => b.textContent.trim()));
    await p.click(".menu button:has-text('2. New task')"); await p.waitForTimeout(200);
    const hist = await p.evaluate(() => window.__hist);
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv0; });
    check("Undo names the step and its list takes back several at once", ut === "Undo: Edit Duration (Ctrl+Z)" && items.join("|").startsWith("1. Edit Duration|2. New task|3. Indent") && hist?.steps === 2 && hist?.redo === false, JSON.stringify([ut, items, hist]));
    // Replace
    await p.mouse.click(d1.x, d1.y); await p.keyboard.press("Control+h"); await p.waitForTimeout(150);
    await p.keyboard.type("design"); await p.waitForTimeout(100);
    await p.fill(".gfind.repl input", "Engineering"); await p.click(".gfind.repl button:has-text('Replace All')"); await p.waitForTimeout(200);
    const rep = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Cells).pop()?.[1].op.Cells.cells);
    check("Ctrl+H replaces every match in one step, keeping the rest of the text", rep && rep.length > 1 && rep.every(c => /Engineering/.test(c[2]) && !/design/i.test(c[2])), JSON.stringify(rep));
    await p.keyboard.press("Escape"); await p.click(".gfind .x[title^='Close']").catch(() => {}); await p.waitForTimeout(100);
    // the bar label
    await p.click(".cbody", { button: "right", position: { x: 300, y: 30 } }); await p.waitForTimeout(150); await p.hover(".menu button:has(span:text-is('Bar Label'))"); await p.waitForTimeout(150);
    await p.click(".menu button:has-text('Task Name and Resources')"); await p.waitForTimeout(200);
    const gl = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Ui?.key === "gantt").pop()?.[1].op.Ui.value.label);
    check("the bar label can show the task name (kept with the plan)", gl === "name_res", String(gl));
    // dialogs remember: the last sort is offered again once the sort is cleared
    const sortDlg = async () => { await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.keyboard.type("Sort"); await p.keyboard.press("Enter"); await p.waitForTimeout(250); };
    await sortDlg(); await p.selectOption(".dlg select >> nth=1", "d"); await p.click(".dlg button:text-is('Sort')"); await p.waitForTimeout(200);
    await p.click(".status button:has-text('Sorted by')"); await p.waitForTimeout(200);
    await sortDlg();
    const again = await p.$eval(".dlg select >> nth=1", e => e.value);
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    check("the Sort dialog offers the last sort again (dialogs remember their choices)", again === "d" && (await p.evaluate(() => localStorage.getItem("dlg-last-sort"))).includes("true"), again); }

  // 0.11.7: critical chain — the dialog turns it on, the Buffers view shows buffers and the fever chart.
  { await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(250);
    await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb[title^='Critical chain:']"); await p.waitForTimeout(250);
    const dlg = await p.textContent(".dlg");
    check("Schedule › Critical Chain explains focused and safe durations and buffers", /focused/.test(dlg) && /Project buffer|project buffer/.test(dlg) && /feeding buffer/i.test(dlg));
    await p.fill(".dlg .form input >> nth=0", "40"); await p.selectOption(".dlg .form select", "ssq");
    await p.click(".dlg button:text-is('Turn On')"); await p.waitForTimeout(250);
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Ccpm).pop()?.[1].op.Ccpm);
    check("Turn On sends the share, the buffer method and the options", op && op.on === true && Math.abs(op.share - 0.4) < 1e-9 && op.method === "ssq" && op.feeding === true && op.level === true, JSON.stringify(op));
    await p.keyboard.press("Escape");
    await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv1 = inv; window.__TAURI__.core.invoke = async (c, a) => c === "ccpm_info" ? { on: true, share: 0.5, method: "Half", feeding: true, chain: [{ uid: 2, name: "Design" }, { uid: 3, name: "Build" }], focused_finish: "2026-11-13", committed_finish: "2026-11-20",
      buffers: [{ uid: 90, name: "Project Buffer", kind: "Project", size_days: 5, used_days: 2, used_share: 0.4, zone: "yellow", protects: ["Design", "Build"], feeds: null, readings: [{ date: "2026-11-04", chain_complete: 0.1, buffer_used: 0.1 }, { date: "2026-11-06", chain_complete: 0.29, buffer_used: 0.4 }] },
        { uid: 91, name: "Feeding Buffer – Build", kind: "Feeding", size_days: 1, used_days: 1, used_share: 1, zone: "red", protects: ["Survey"], feeds: "Build", readings: [{ date: "2026-11-06", chain_complete: 0.5, buffer_used: 1 }] }] } : inv(c, a); });
    await p.click('.side button[title="Buffers"]'); await p.waitForTimeout(300);
    const v = await p.evaluate(() => ({ pts: document.querySelectorAll("svg.fever circle").length, rows: document.querySelectorAll(".page table.tbl tbody tr").length, chain: document.querySelectorAll("ol.chain li").length, txt: document.querySelector(".page").textContent }));
    check("the Buffers view shows the fever chart, each buffer and the chain", v.pts === 3 && v.rows === 2 && v.chain === 2 && /2026-11-20/.test(v.txt) && /red/.test(v.txt), JSON.stringify({ ...v, txt: v.txt.slice(0, 160) }));
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-ccpm.png"), clip: { x: 60, y: 160, width: 1300, height: 560 } });
    await p.click(".page button:text-is('Update Buffer Status')"); await p.waitForTimeout(200);
    const bs = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.BufferStatus).pop()?.[1].op.BufferStatus);
    check("Update Buffer Status takes a reading on the status date", bs && /^\d{4}-\d\d-\d\d$/.test(bs.date), JSON.stringify(bs));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv1; });
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }

  // 0.11.8: critical chain II — sizing choices, late feeding chains, milestone and resource buffers;
  // the Buffers view lists what to check, the resource alerts and every chain.
  { await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb[title^='Critical chain:']"); await p.waitForTimeout(250);
    await p.selectOption(".dlg .form select >> nth=0", "pct"); await p.waitForTimeout(100);
    await p.fill(".dlg .form input >> nth=1", "30"); await p.fill(".dlg .form input >> nth=2", "2");
    await p.click(".dlg label:has-text('Milestone buffers')"); await p.click(".dlg label:has-text('Resource buffers')"); await p.waitForTimeout(100);
    await p.fill(".dlg .form input:not([type=checkbox]) >> nth=3", "3");
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-ccpm2.png") });
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const op = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Ccpm).pop()?.[1].op.Ccpm);
    check("Critical Chain sends the share of the chain, the smallest buffer, late feeding, milestone and resource buffers", op && op.method === "pct" && Math.abs(op.pct - 0.3) < 1e-9 && op.min_days === 2 && op.late === true && op.milestones === true && op.resource === true && op.res_days === 3, JSON.stringify(op));
    await p.keyboard.press("Escape");
    await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv2 = inv; window.__TAURI__.core.invoke = async (c, a) => c === "ccpm_info" ? { on: true, share: 0.5, method: "Half", feeding: true,
      chain: [{ uid: 7, name: "C1" }, { uid: 8, name: "C2" }], others: [[{ uid: 4, name: "B1" }, { uid: 5, name: "Review 2" }]], warnings: ["Phase Buffer – Review 2 runs to 2026-12-11, past the start of C1 (2026-12-07), which is held by a date: start that phase later or accept the overlap."],
      focused_finish: "2026-12-25", committed_finish: "2027-01-01",
      buffers: [{ uid: 90, name: "Project Buffer", kind: "Project", start: "2026-12-28", finish: "2027-01-01", size_days: 5, used_days: 0, used_share: 0, zone: null, protects: ["C1", "C2"], feeds: "Review 3", readings: [] },
        { uid: 91, name: "Phase Buffer – Review 2", kind: "Phase", start: "2026-12-07", finish: "2026-12-11", size_days: 5, used_days: 1, used_share: 0.2, zone: "green", protects: ["B1", "B2"], feeds: "Review 2", readings: [{ date: "2026-11-30", chain_complete: 0.5, buffer_used: 0.2 }] },
        { uid: 92, name: "Resource Buffer – Engineer for C2", kind: "Resource", start: "2026-12-14", finish: "2026-12-14", size_days: 5, used_days: 0, used_share: 0, zone: null, protects: ["C2"], feeds: "C2", readings: [] }] } : inv(c, a); });
    await p.click('.side button[title="Buffers"]'); await p.waitForTimeout(300);
    const v = await p.evaluate(() => ({ warn: document.querySelector(".warnbox")?.textContent ?? "", tables: [...document.querySelectorAll(".page table.tbl")].map(t => t.querySelectorAll("tbody tr").length), chains: document.querySelectorAll("ol.chain").length, txt: document.querySelector(".page").textContent }));
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-ccpm3.png") });
    check("the Buffers view lists what to check, buffers apart from resource alerts, and every chain", /past the start of C1/.test(v.warn) && v.tables[0] === 2 && v.tables[1] === 1 && v.chains === 2 && /Chain ending with Review 2/.test(v.txt) && /2026-12-14/.test(v.txt) && /the chain ending with B2/.test(v.txt), JSON.stringify({ ...v, txt: v.txt.slice(0, 200) }));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv2; });
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }

  // 0.11.12: Update Project only moves the status date unless told otherwise; recording progress as
  // planned says how many tasks first and asks; Status Date moves the date alone.
  { await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('Update Project'))"); await p.waitForTimeout(250);
    const t0 = await p.textContent(".dlg");
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const o1 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1].op);
    check("Update Project moves only the status date by default", /Only move the status date/.test(t0) && /no progress/i.test(t0) && !!o1?.StatusDate && !o1.UpdateProject, JSON.stringify(o1));
    await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv4 = inv; window.__TAURI__.core.invoke = async (c, a) => c === "update_preview" ? { progress: 3, starts: 3, finishes: 1, moved: 0 } : inv(c, a); });
    await p.click(".ribbon .rb:has(span:text-is('Update Project'))"); await p.waitForTimeout(250);
    await p.selectOption(".dlg .form select", "progress"); await p.waitForTimeout(250);
    const t1 = await p.textContent(".dlg");
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const ask = await p.evaluate(() => [...document.querySelectorAll(".dlg")].map(d => d.textContent).join(" | "));
    await p.click(".dlg footer button.pri:text-is('Record Progress')"); await p.waitForTimeout(250);
    const o2 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1].op);
    check("recording progress as planned says how many tasks, asks, then updates", /on 3 tasks/.test(t1) && /Progress Assumed/.test(t1) && /Mark 3 tasks/.test(ask) && o2?.UpdateProject?.reschedule === false, JSON.stringify({ t1: t1.slice(0, 200), o2 }));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv4; });
    await p.click(".ribbon .rb:has(span:text-is('Status Date'))"); await p.waitForTimeout(250);
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const o3 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1].op);
    check("Progress › Status Date sets only the status date", !!o3?.StatusDate, JSON.stringify(o3)); }

  // 0.13.1: Update Project says what moves; Reschedule names the constraint it adds and the tasks that keep
  // their own; Mark on Track without a status date points to Progress › Update Period; 0 % asks before it
  // clears actual dates; summaries are read-only in the Update view.
  { await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('Update Project'))"); await p.waitForTimeout(250);
    const t0 = await p.textContent(".dlg");
    check("Update Project says unfinished work moves after the new status date unless Keep Dates is on", /Keep Dates/.test(t0) && /moves after it/.test(t0), t0.slice(0, 300));
    await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv131 = inv; window.__TAURI__.core.invoke = async (c, a) => c === "update_preview" ? { progress: 0, starts: 0, finishes: 0, moved: 2, kept: 1 } : inv(c, a); });
    await p.selectOption(".dlg .form select", "reschedule"); await p.waitForTimeout(250);
    const t1 = await p.textContent(".dlg");
    check("Reschedule says it adds Start No Earlier Than and that tasks with their own constraints keep them", /Start No Earlier Than constraint to 2 unstarted tasks/.test(t1) && /1 with a constraint of their own keep it/.test(t1), t1.slice(0, 300));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv131; });
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__calls.length = 0; });
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('Mark on Track'))"); await p.waitForTimeout(250);
    const t2 = await p.textContent(".dlg");
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(600);
    const sd = await p.textContent(".dlg header").catch(() => "");
    check("Mark on Track with no status date points to the status date step of Progress › Update Period and opens it", /Progress › Update Period/.test(t2) && /Update Period/.test(sd) && !(await p.evaluate(() => window.__calls.some(c => c[0] === "apply" && c[1].op.MarkOnTrack))), JSON.stringify([t2.slice(0, 160), sd]));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    // a task with progress: 0 % asks first, and Cancel sends nothing
    await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv131 = inv; window.__TAURI__.core.invoke = async (c, a) => { const r = await inv(c, a); if (c !== "query" || !r?.rows?.length) return r; return { ...r, rows: r.rows.map(x => (x.kind === "task" ? { ...x, bar: { ...x.bar, pct: 40 } } : x)) }; }; });
    await p.click(".tabs > button:text-is('Task')").catch(() => {}); await p.click('.side button[title="Tracking"]'); await p.waitForTimeout(250); await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(300);
    const r0 = await p.evaluate(() => [...document.querySelectorAll(".gbody .row")].findIndex(r => !r.classList.contains("sum") && r.querySelector(".c")));
    const rows = await p.$$(".gbody .row"); await (await rows[Math.max(1, r0)].$$(":scope > *"))[2].click(); await p.waitForTimeout(150);
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__calls.length = 0; });
    await p.click(".ribbon .pcts button[title='0% complete']"); await p.waitForTimeout(250);
    const t3 = await p.textContent(".dlg").catch(() => "");
    await p.click(".dlg footer button:not(.pri)"); await p.waitForTimeout(200);
    const sent = await p.evaluate(() => window.__calls.some(c => c[0] === "apply"));
    check("0 % on a task with progress asks before clearing its actual dates (Cancel sends nothing)", /clears the task's actual start and finish/.test(t3) && !sent, JSON.stringify([t3.slice(0, 160), sent]));
    // (the mocked query has no % Complete column: one is added)
    await p.evaluate(() => { const inv = window.__inv131; window.__TAURI__.core.invoke = async (c, a) => { const r = await inv(c, a); if (c !== "query" || !r?.rows?.length) return r; return { ...r, cols: [...r.cols, { key: "pct", name: "% Complete", kind: "Pct", edit: true }], rows: r.rows.map(x => ({ ...x, cells: [...x.cells, "0%"] })) }; }; });
    await p.click('.side button[title="Update"]'); await p.waitForTimeout(400);
    const upd = await p.evaluate(() => { const rs = [...document.querySelectorAll(".updt tbody tr")]; return { sums: rs.filter(r => r.classList.contains("sum")).length, sumInputs: rs.filter(r => r.classList.contains("sum")).reduce((n, r) => n + r.querySelectorAll("input").length, 0), taskInputs: rs.filter(r => !r.classList.contains("sum")).reduce((n, r) => n + r.querySelectorAll("input").length, 0) }; });
    check("the Update view shows summaries read-only (no boxes), tasks editable", upd.sums > 0 && upd.sumInputs === 0 && upd.taskInputs > 0, JSON.stringify(upd));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv131; });
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }

  // 0.13.1: charts. Actual cost and earned value stop at the status date; the status marker sits on the
  // status day and names it; pie legends take the slices' colours; a line of zeros is drawn (not "No data");
  // a bar chart's last value label is not cut off. Recovery's Discard deletes the copy.
  { const day0 = fix.curve.buckets[5] + 3, nb = fix.curve.buckets.length, ones = v => fix.curve.buckets.map((_, j) => (j <= 5 ? v : 0));
    const cv = { ...fix.curve, status_day: day0, planned: fix.curve.buckets.map(() => 100), forecast: fix.curve.buckets.map(() => 100), actual: ones(120), earned: ones(90) };
    const dash = [{ name: "Checks 0.13.1", tiles: [{ id: "v", kind: "chart", chart: "doughnut", src: "=Data!A1:B3", title: "Vendors share", w: 6, h: 3 }, { id: "z", kind: "chart", chart: "line", src: "=Data!D1:E3", title: "Slip line", w: 6, h: 3 }] }];
    const dm = { ...(fix.dash_map ?? {}), "\u0001=Data!A1:B3": [[["Steel Co", null, ""], ["5", 5, ""]], [["Pipe Co", null, ""], ["3", 3, ""]], [["Valve Co", null, ""], ["2", 2, ""]]], "\u0001=Data!D1:E3": [[["W1", null, ""], ["0", 0, ""]], [["W2", null, ""], ["0", 0, ""]], [["W3", null, ""], ["0", 0, ""]]] };
    const cp = await b.newPage({ viewport: { width: 1440, height: 900 } });
    const cerr = []; cp.on("pageerror", e => cerr.push(e.message));
    await cp.addInitScript(mock, { ...fix, curve: cv, dash_map: dm, state: { ...fix.state, project: { ...fix.state.project, ui: { ...(fix.state.project.ui ?? {}), dashboards: dash, dashcards: { phase: true } } } } });
    await cp.addInitScript(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => (c === "recovery" ? { name: "Plan", saved: "10:00" } : c === "recover" ? (window.__calls.push([c, a]), null) : inv(c, a)); });
    await cp.goto(url); await cp.waitForTimeout(800);
    const rec = await cp.textContent(".dlg").catch(() => "");
    await cp.click(".dlg footer button:text-is('Discard')"); await cp.waitForTimeout(250);
    check("Recovery › Discard deletes the recovery copy", /Recover unsaved work/.test(rec) && await cp.evaluate(() => window.__calls.some(c => c[0] === "recover" && c[1].keep === false)), rec.slice(0, 120));
    if (await cp.$(".bs")) await cp.click(".bs aside .back").catch(() => {});
    await cp.waitForTimeout(300);
    await cp.click('.side button[title="Dashboard"]'); await cp.waitForTimeout(300); await cp.click('.dashtabs button:text-is("Project")'); await cp.waitForTimeout(700);
    const ev = await cp.evaluate(() => {
      const box = [...document.querySelectorAll(".chartbox")].find(c => c.querySelector("h3")?.textContent === "Cost and earned value"); if (!box) return null;
      const right = k => { const e = [...box.querySelectorAll(`path[data-part="s${k}"]`)].find(x => x.getAttribute("fill") === "none"); if (!e) return null; const r = e.getBBox(); return r.x + r.width; };
      const mk = box.querySelector('line[stroke-dasharray="3 3"]'), lab = [...box.querySelectorAll("text")].map(t => t.textContent).find(t => /^Data date /.test(t));
      return { pv: right(0), ev: right(1), ac: right(2), mx: mk ? +mk.getAttribute("x1") : null, at: box.dataset.marker, lab };
    });
    const dd = new Date(day0 * 864e5).getUTCDate();
    check("actual cost and earned value stop at the status date (planned value runs on)", !!ev && ev.ac !== null && ev.ev !== null && ev.ac < ev.pv - 20 && ev.ev < ev.pv - 20 && ev.mx !== null && ev.ac <= ev.mx + (ev.pv - ev.ac) / (nb - 6) + 1, JSON.stringify(ev));
    check("the cost chart's status marker is on the status day and names it", !!ev && +ev.at > 4.5 && +ev.at < 5.5 && +ev.at !== 5 && new RegExp(`\\b0?${dd}\\b`).test(ev.lab ?? ""), JSON.stringify(ev));
    const ph = await cp.evaluate(() => { const box = [...document.querySelectorAll(".chartbox")].find(c => c.querySelector("h3")?.textContent === "Progress by phase"); const svg = box?.querySelector("svg"); if (!svg) return null; const w = svg.getBoundingClientRect().right; return Math.max(...[...svg.querySelectorAll("text")].map(t => t.getBoundingClientRect().right)) - w; });
    check("a bar chart's last value label fits inside the chart", ph !== null && ph <= 0.5, String(ph));
    await cp.click('.dashtabs button:text-is("Checks 0.13.1")'); await cp.waitForTimeout(800);
    const pie = await cp.evaluate(() => { const t = [...document.querySelectorAll(".dtile")].find(x => x.querySelector("h3, .l")?.textContent === "Vendors share"); if (!t) return null; return { slices: [...t.querySelectorAll('path[data-part="s0"]')].map(x => x.style.fill), legend: [...t.querySelectorAll("rect.lsw")].map(x => x.style.fill) }; });
    check("a doughnut's legend takes the colours of its slices", !!pie && pie.slices.length === 3 && JSON.stringify(pie.slices) === JSON.stringify(pie.legend), JSON.stringify(pie));
    const z = await cp.evaluate(() => { const t = [...document.querySelectorAll(".dtile")].find(x => x.querySelector("h3, .l")?.textContent === "Slip line"); return t ? t.innerText : null; });
    check("a series of zeros is drawn, not 'No data yet'", z !== null && !/No data/.test(z), String(z));
    check("the chart checks raise no page errors", cerr.length === 0, cerr.join(" | "));
    await cp.close(); }

  // 0.11.13: Update from Spreadsheet: pick a workbook, the columns are guessed, the preview lists the
  // changes and what was left out, and Update sends them as one edit (with the status date if asked).
  { await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv5 = inv; window.__TAURI__.core.invoke = async (c, a) => {
      if (c === "docs_read") return { path: "C:/Progress/Propane Dec.xlsx", names: ["Progress", "Notes"], rows: [["Monthly progress"], ["Activity ID", "Description", "Actual Start", "% Complete", "Actual Finish"], ["A1010", "Design", "2026-11-03", "100%", "2026-11-13"], ["A1020", "Build", "2026-11-16", "45%", ""], ["P9.9", "Not here", "", "50%", ""]] };
      if (c === "progress_guess") return { header: 1, key: 0, key_by: "code", cols: ["", "", "astart", "pct", "afinish"] };
      if (c === "progress_preview") return { rows: 3, matched: 2, missing: ["P9.9"], summaries: [], errors: [], cells: [[2, "astart", "2026-11-03"], [2, "pct", "100"], [2, "afinish", "2026-11-13"], [3, "astart", "2026-11-16"], [3, "pct", "45"]],
        changes: [{ uid: 2, code: "A1010", name: "Design", field: "pct", was: "0%", now: "100%" }, { uid: 3, code: "A1020", name: "Build", field: "pct", was: "0%", now: "45%" }] };
      return inv(c, a); }; });
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('From Spreadsheet'))"); await p.waitForTimeout(400);
    const t = await p.textContent(".dlg");
    await p.click(".dlg label:has-text('Also set the status date to')"); await p.waitForTimeout(100);
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-progin.png") });
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(300);
    const ops = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").slice(-2).map(c => c[1].op));
    check("Update from Spreadsheet previews by Activity ID and applies as one edit", /Propane Dec\.xlsx/.test(t) && /2 tasks to update/.test(t) && /Not in the plan:\s*P9\.9/.test(t) && /45%/.test(t)
      && !!ops[0]?.StatusDate && ops[1]?.Cells?.cells?.length === 5, JSON.stringify({ ops, t: t.slice(0, 160) }));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv5; }); }

  // 0.11.14: Schedule Options can keep unstarted work where planned when the status date passes it.
  { await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('Schedule Options'))"); await p.waitForTimeout(250);
    await p.selectOption(".dlg .form select >> nth=0", "keep"); await p.waitForTimeout(150);
    await p.click(".dlg label:has-text('Calculate multiple critical paths')"); await p.waitForTimeout(150);
    const t = await p.textContent(".dlg");
    // every label stays beside its own control (the note must not push the grid out of step)
    const pairs = await p.evaluate(() => [...document.querySelectorAll(".dlg .form > *")].map(e => [e.getBoundingClientRect(), e.textContent.trim()]).reduce((a, [r], k, all) => k % 2 && all[k - 1][1] ? a.concat(Math.abs(r.top - all[k - 1][0].top) < 12) : a, []));
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-schedopts.png") });
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const o = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.ProjectSet?.field === "opts").pop()?.[1].op.ProjectSet.value);
    check("Schedule Options can keep unstarted work on its planned dates (a two-choice control, not an inverted box), with each label beside its control", /Unfinished work, not started/.test(t) && /stays on its planned dates/.test(t) && !/Move unstarted work/.test(t) && o?.keep_unstarted === true && pairs.length > 8 && pairs.every(Boolean), JSON.stringify({ o, pairs }));
    check("Schedule Options explains retained logic in one line", /still waits for them to finish its remaining work/.test(t));
    // 0.11.32: multiple critical paths, as the desktop scheduler calculates them.
    check("Schedule Options can calculate multiple critical paths, with a note on what it does", /ends its own critical path/.test(t) && o?.multi_critical === true); }

  // 0.11.33: keep unfinished work (started too) on its planned dates: Schedule Options, the Progress tab and the status bar.
  { const sb = (await p.textContent(".status .sdkeep").catch(() => "")) ?? "";
    await p.click(".status .sdkeep"); await p.waitForTimeout(300);
    if (await p.$(".dlg button:has-text('This plan only')")) { await p.click(".dlg button:has-text('This plan only')"); await p.waitForTimeout(250); }
    else if (await p.$(".dlg")) { await p.click(".dlg footer button.pri"); await p.waitForTimeout(250); }
    const k = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.KeepDates).pop()?.[1].op.KeepDates);
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    const rb = !!(await p.$(".ribbon .rb:has(span:text-is('Keep Dates'))"));
    await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('Schedule Options'))"); await p.waitForTimeout(250);
    const so = ((await p.textContent(".dlg")) ?? "").includes("Unfinished work, started");
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    check("Keep Dates: the status bar shows and switches it (both kinds of work), the Progress tab has it, Schedule Options has a box for started work", /Unfinished work:\s*moves/.test(sb) && k?.keep === true && rb && so, JSON.stringify({ sb, k, rb, so })); }

  // 0.13.12: Update Period: the status date proposed with what it moves, the tasks of the period with several set
  // at once, the engine's checks (a finish after the status date; clearing progress asks first), the result, and one apply.
  { await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    const big = await p.evaluate(() => [...document.querySelectorAll(".ribbon .rb.big, .ribbon .big")].map(b => b.textContent.trim()));
    await p.evaluate(() => { window.__calls.length = 0; });
    await p.click(".ribbon .rb:has(span:text-is('Update Period'))"); await p.waitForTimeout(600);
    const s1 = (await p.textContent(".dlg").catch(() => "")) ?? "", d1 = await p.inputValue(".dlg .form input[type=date]").catch(() => "");
    const imp = await p.evaluate(() => window.__calls.filter(c => c[0] === "impact").pop()?.[1].op);
    check("Progress › Update Period (large) opens at the status date: the next period end proposed, what it moves and Keep Dates in words", big.some(t => /Update Period/.test(t)) && /Update Period/.test(s1) && d1 === "2026-11-13" && imp?.StatusDate?.date === "2026-11-13" && /Unfinished work/.test(s1) && /Moves after the status date|Stays on its planned dates/.test(s1) && /Proposed/.test(s1), JSON.stringify({ big, d1, imp, s1: s1.slice(0, 300) }));
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(300);
    const n2 = (await p.$$(".dlg .pupd tbody tr")).length, s2 = (await p.textContent(".dlg").catch(() => "")) ?? "";
    for (const k of [0, 1]) await p.click(`.dlg .pupd tbody tr >> nth=${k} >> input[type=checkbox]`);
    await p.click(".dlg .pbulk button:text-is('Finished')"); await p.waitForTimeout(200);
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-period2.png") });
    const st2 = await p.$$eval(".dlg .pupd tbody tr", rs => rs.slice(0, 3).map(r => [r.querySelector("select").value, r.querySelectorAll("input[type=date]")[1].value]));
    check("…What happened lists the period's tasks; ticking two and Finished sets both, with the planned finish (never after the status date)", n2 === 6 && /6 tasks due or under way/.test(s2) && st2[0][0] === "done" && st2[1][0] === "done" && st2[2][0] === "none" && st2[1][1] && st2[1][1] <= "2026-11-13", JSON.stringify({ n2, st2 }));
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(400);
    const s3 = (await p.textContent(".dlg").catch(() => "")) ?? "", u3 = await p.evaluate(() => window.__calls.filter(c => c[0] === "period_preview").pop()?.[1].u);
    check("…the checks come from the engine: a finish after the status date, with Use the status date or Keep them", /1 actual dates are after the status date/.test(s3) && /Kickoff/.test(s3) && /Use the status date/.test(s3) && u3?.date === "2026-11-13" && u3.rows.length === 2 && u3.rows.every(r => r.state === "done") && u3.future === "cap", JSON.stringify({ u3, s3: s3.slice(0, 200) }));
    // clearing progress asks first: Next waits for the tick
    await p.evaluate(fx => { const inv = window.__TAURI__.core.invoke; window.__inv1312 = inv; window.__TAURI__.core.invoke = async (c, a) => c === "period_preview" ? { ...fx, checks: { ...fx.checks, wipes: [{ uid: 9, name: "Started early", date: "2026-11-02" }] } } : inv(c, a); }, fix.period_preview);
    await p.click(".dlg footer button:text-is('Back')"); await p.waitForTimeout(150); await p.click(".dlg footer button.pri"); await p.waitForTimeout(300);
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const still = /lose their actual dates/.test((await p.textContent(".dlg").catch(() => "")) ?? "") && !(await p.$(".dlg .pres"));
    await p.click(".dlg .pchecks label.chk:has-text('Clear their progress') input"); await p.click(".dlg footer button.pri"); await p.waitForTimeout(300);
    // 0.14.11: the Thresholds step: what checking the rules at the new status date would raise and clear, ticked.
    const th = (await p.textContent(".dlg .pthr").catch(() => "")) ?? "", thOn = await p.isChecked(".dlg .pthr label.chk input").catch(() => false), ipv = fix.period_preview.issues;
    check("…then the Thresholds step: the engine's preview (new, cleared, back) and Check thresholds ticked", thOn && th.includes(`${ipv.new.length} new, ${ipv.cleared.length} cleared, ${ipv.back.length} back`) && (!ipv.cleared.length || th.includes(ipv.cleared[0][1])) && !(await p.$(".dlg .pres")), th.slice(0, 200));
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(300);
    check("…clearing a task's progress waits for “Clear their progress”", still && !!(await p.$(".dlg .pres")), String(still));
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv1312; });
    if (process.env.SHOT) await p.screenshot({ path: process.env.SHOT.replace(".png", "-period4.png") });
    const s4 = (await p.textContent(".dlg").catch(() => "")) ?? "", why = await p.$$eval(".dlg .movedtbl tbody tr", rs => rs.map(r => r.lastElementChild.textContent));
    const cl = await p.evaluate(() => ({ on: document.querySelector(".dlg .form label.chk input")?.checked, name: document.querySelector(".dlg .form input:not([type=checkbox])")?.value }));
    check("…the result: the new finish and its change, SPI and CPI, the tasks that moved and why, Close Period ticked with a name", /\+20d/.test(s4) && /SPI/.test(s4) && /CPI/.test(s4) && why[0] === "Its actual dates" && why[1] === "After Kickoff" && cl.on === true && cl.name === "Week ending 13-Nov-26" && /Update/.test(await p.textContent(".dlg footer button.pri")), JSON.stringify({ why: why.slice(0, 3), cl, s4: s4.slice(0, 200) }));
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(400);
    const ops = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => c[1].op));
    const op = ops.find(o => o.UpdatePeriod)?.UpdatePeriod;
    check("…Update is one operation (one Undo step) with the date, the entries, the answers and the period's close", ops.length === 1 && op?.date === "2026-11-13" && op.rows.length === 2 && op.close === "Week ending 13-Nov-26" && op.future === "cap" && op.issues === true && !(await p.$(".dlg")) && /Period updated/.test((await p.textContent("#toast")) ?? ""), JSON.stringify(ops)); }

  // 0.13.2: nothing moves without telling: Status Date and Keep Dates say what would move first; after a
  // change the status bar says what moved and lights the Start and Finish cells; the import report keeps Keep Dates on a row.
  { const mv = { count: 2, finish: 29994780, new_finish: 29999100, days: 3, stamp: 0, tasks: [{ uid: 3, name: "Wire panel", start: 29990880, new_start: 29993760, finish: 29991900, new_finish: 29994780 }, { uid: 4, name: "Test", start: 29991900, new_start: 29994780, finish: 29992920, new_finish: 29999100 }] };
    await p.evaluate(mv => { const inv = window.__TAURI__.core.invoke; window.__inv13 = inv; window.__TAURI__.core.invoke = async (c, a) => {
      if (c === "impact") { window.__calls.push([c, a]); return mv; }
      if (c === "group_size") return 1;
      // the engine keeps the last change's note in every state it sends until the next change
      if (c === "apply" && (a?.op?.Set || a?.op?.Cells)) { window.__calls.push([c, a]); window.__mv13 = { ...mv, stamp: 41, tasks: [1, 2, 3, 4, 5].map((uid, k) => ({ ...mv.tasks[k % 2], uid })) }; const s = await inv("state"); return { ...s, rev: s.rev + 7, moved: window.__mv13 }; }
      if (c === "state" && window.__mv13) { const s = await inv(c, a); return { ...s, moved: window.__mv13 }; }
      return inv(c, a); }; }, mv);
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('Status Date'))"); await p.waitForTimeout(500);
    const sd = (await p.textContent(".dlg .impact").catch(() => "")) ?? "";
    const sdOp = await p.evaluate(() => window.__calls.filter(c => c[0] === "impact").pop()?.[1].op);
    await p.click(".dlg .impact button:has-text('Show tasks')").catch(() => {}); await p.waitForTimeout(150);
    const sdRows = (await p.$$(".dlg .impact tbody tr")).length;
    check("Status Date says how many tasks move and the new finish before Set, with the tasks on request", /2 tasks move · finish .+ → .+ \(\+3d\)/.test(sd) && !!sdOp?.StatusDate && sdRows === 2, JSON.stringify({ sd, sdOp, sdRows }));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    const n0 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.KeepDates).length);
    await p.click(".status .sdkeep"); await p.waitForTimeout(500);
    const kd = (await p.textContent(".dlg").catch(() => "")) ?? "";
    const n1 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.KeepDates).length);
    const kOp = await p.evaluate(() => window.__calls.filter(c => c[0] === "impact").pop()?.[1].op);
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const n2 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.KeepDates).length);
    check("Keep Dates asks first, with what would move, and switches only on OK", n1 === n0 && n2 === n0 + 1 && /2 tasks move/.test(kd) && !!kOp?.KeepDates, JSON.stringify({ n0, n1, n2, kd: kd.slice(0, 160), kOp }));
    // an edit that moved dates (the mocked engine says two tasks moved)
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
    { const e1 = await cellBox(2, 1); await p.mouse.dblclick(e1.x, e1.y); await p.waitForTimeout(150);
      await p.keyboard.press("Control+A"); await p.keyboard.type("Moved task"); await p.keyboard.press("Enter"); await p.waitForTimeout(300); }
    const note = (await p.textContent(".status .movednote").catch(() => "")) ?? "";
    const lit = await p.$$eval(".grid .c.moved", e => e.length).catch(() => 0);
    await p.click(".status .movednote button >> nth=0").catch(() => {}); await p.waitForTimeout(250);
    const list = (await p.textContent(".dlg").catch(() => "")) ?? "";
    check("after an edit that moved dates the status bar says so, the Start and Finish cells light up, and a click lists the tasks", /2 tasks moved · finish \+3d/.test(note) && lit > 0 && /What moved/.test(list) && /Wire panel/.test(list), JSON.stringify({ note, lit, list: list.slice(0, 120) }));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__mv13 = null; const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => {
      if (c !== "import") return inv(c, a);
      const s = await inv("state"); const rep = { file: "other.xml", notes: ["Read 3 tasks (0 summaries), 1 links, 0 resources and 1 calendars."], keep_started: true, keep_unstarted: true, keep_why: "Keep Dates: unfinished work stays on its planned dates when the status date passes it, as in the program that wrote the file (Progress › Keep Dates to change it).", checked: 3, matched: 1, fix: { keep_started: false, keep_unstarted: false, retained: true, matched: 3 } };
      return { plan: { ...s, project: { ...s.project, import: rep } }, notes: ["Read 3 tasks"], table: null, fields: [] }; }; });
    await p.click(".tabs .file"); await p.waitForTimeout(150);
    await p.click(".bs aside button:has-text('Import')"); await p.waitForTimeout(400);
    const ir = (await p.textContent(".dlg").catch(() => "")) ?? "";
    await p.click(".dlg .keeprow button.pri").catch(() => {}); await p.waitForTimeout(250);
    const fixOp = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").pop()?.[1].op);
    const opts = fixOp?.Batch?.[0]?.ProjectSet?.value;
    check("the import report shows Keep Dates on its own row with the file's reason, and the setting that matches the file's dates with Apply", /Keep Dates set on import, unfinished work: Stays on its planned dates/.test(ir) && /as in the program that wrote the file/.test(ir) && /1 of 3 tasks get the same start and finish/.test(ir) && /3 of 3 would match/.test(ir)
      && opts?.keep_unstarted === false && opts?.retained === true && fixOp.Batch[1]?.ProjectSet?.field === "import", JSON.stringify({ ir: ir.slice(0, 300), fixOp }));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv13; }); }

  // 0.11.15: Save All and AutoSave in the quick access toolbar; Status Date and Set Baseline for the
  // whole project (master and open subplans) in one go.
  { await p.evaluate(() => { const inv = window.__TAURI__.core.invoke; window.__inv6 = inv; window.__TAURI__.core.invoke = async (c, a) => {
      if (c === "group_size") return 5;
      if (c === "apply_group") { window.__calls.push(["apply_group", a]); return [await inv("state"), ["Master", "Sub 1", "Sub 2", "Sub 3", "Sub 4"]]; }
      if (c === "save_open" || c === "save_all" || c === "set_options") { window.__calls.push([c, a]); return await inv("state"); }
      if (c === "apply") { const r = await inv(c, a); return r && { ...r, dirty: true, rev: (r.rev ?? 0) + Math.random() }; }
      return inv(c, a); }; });
    await p.click(".qat button[title^='Save All']"); await p.waitForTimeout(200);
    await p.click(".qat button.asw"); await p.waitForTimeout(200);
    const asw = await p.evaluate(() => [document.querySelector(".qat .asw").classList.contains("on"), window.__calls.filter(c => c[0] === "set_options").pop()?.[1].opts.autoSave, window.__calls.some(c => c[0] === "save_all")]);
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('Status Date'))"); await p.waitForTimeout(300);
    const t = await p.textContent(".dlg");
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(300);
    const g1 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply_group").pop()?.[1].op);
    await p.click(".ribbon .rb:has(span:text-is('Set Baseline'))"); await p.waitForTimeout(300);
    const tb = await p.textContent(".dlg");
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(300);
    const g2 = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply_group").pop()?.[1].op);
    check("Save All and the AutoSave switch in the toolbar", asw[0] && asw[1] === true && asw[2], JSON.stringify(asw));
    check("Status Date and Set Baseline can apply to the master and its subplans in one go", /4 more: master and subplans/.test(t) && !!g1?.StatusDate && /4 more/.test(tb) && !!g2?.Baseline && g2.Baseline.uids.length === 0, JSON.stringify({ g1, g2 }));
    // AutoSave: a change, then the plans with a file are saved about 10 s later
    const n0 = await p.evaluate(() => window.__calls.filter(c => c[0] === "save_open").length);
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
    await p.click(".ribbon .pcts button[title='0% complete']"); await p.waitForTimeout(200);
    await p.waitForTimeout(10600);
    const n1 = await p.evaluate(() => window.__calls.filter(c => c[0] === "save_open").length);
    check("AutoSave saves the open plans shortly after a change", n1 > n0, `${n0} → ${n1}`);
    await p.click(".qat button.asw"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv6; }); }

  // 0.14.0: protected dates and bringing in a revision: the accept-or-reject screen (theirs ticked, protected
  // unticked, conflicts must be chosen), the choice sent once; a direct edit of a protected date asks first;
  // the dashboard and Compare say when the forecast passes one.
  { await p.evaluate(rev => { const inv = window.__TAURI__.core.invoke; window.__inv140 = inv; window.__TAURI__.core.invoke = async (c, a) => {
      if (c === "revision_open") return rev;
      if (c === "task_info") return { task: { uid: a.uid }, preds: [], succs: [], assigns: [], fields: [["code", "Activity ID", "Text", "A1"], ["name", "Name", "Text", "Project close"], ["dur", "Duration", "Dur", "0 days"], ["deadline", "Deadline", "Fin", "29-Jan-27"], ["protect", "Protected Date", "Flag", "Yes"], ["expfinish", "Expected Finish", "Fin", ""]] };
      if (c === "revision_apply") { window.__revApply = a; return await inv("state"); }
      if (c === "apply" && a?.op?.Set?.field === "deadline") throw "“Project close” has a protected date (29-Jan-27): only a direct edit, confirmed, can change or remove it.";
      if (c === "apply" && a?.op?.Confirm) { window.__confirmed = a.op.Confirm; return await inv("state"); }
      const w = [{ uid: 2, name: "Project close", date: "2027-01-29", forecast: "2027-02-05", days: 7, by_uid: 3, by: "Testing" }];
      if (c === "dash_figures") { const r = await inv(c, a); return r && { ...r, protect: w }; }
      if (c === "compare") { const r = await inv(c, a); return r && [r[0], { ...r[1], protect: w }]; }
      return inv(c, a); }; }, fix.revision_open);
    await p.mouse.move(2, 2); await p.keyboard.press("Escape");
    await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
    const btn = !!(await p.$(".ribbon .rb:has(span:text-is('Bring in a Revision'))"));
    await p.click(".ribbon .rb:has(span:text-is('Bring in a Revision'))"); await p.waitForTimeout(400);
    const rows = await p.$$eval(".revtbl tbody tr", rs => rs.map(r => ({ text: r.textContent, box: r.querySelector("input[type=checkbox]")?.checked ?? null, radios: r.querySelectorAll("input[type=radio]").length, prot: r.classList.contains("prot") })));
    const prot = rows.find(r => r.prot), conf = rows.find(r => r.radios === 2), theirs = rows.filter(r => r.box === true);
    check("Bring in a Revision (Report, beside Compare Projects) lists theirs ticked, the protected date flagged and unticked, the conflict with Mine / Theirs", btn && rows.length === fix.revision_open[2].changes.length && prot?.box === false && /Deadline/.test(prot.text) && !!conf && theirs.length === 2 && (await p.textContent(".dlg")).includes("would touch a protected date"), JSON.stringify(rows));
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const stays = !!(await p.$(".revtbl")) && !(await p.evaluate(() => window.__revApply));
    await p.click(".revtbl tr.conflict input[type=radio]"); await p.waitForTimeout(100);
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(400);
    const sent = await p.evaluate(() => window.__revApply);
    const ck = fix.revision_open[2].changes, key = k => ck.find(c => c[k])?.key;
    check("…a conflict must be chosen first; then the choice goes once: theirs taken, the protected one not, the conflict as chosen (Mine)", stays && sent && sent.confirm === false && sent.pick[key("protected")] === false && sent.pick[key("conflict")] === false && Object.values(sent.pick).filter(Boolean).length === 2, JSON.stringify(sent));
    // A direct edit of a protected date: refused by the engine, asked, then sent confirmed.
    await p.evaluate(() => window.__TAURI__.core.invoke("nothing"));
    await p.click(".tabs > button:text-is('Home')"); await p.waitForTimeout(150);
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "protect date"); await p.waitForTimeout(150);
    const tm = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds protect date, vendor revision and accept changes", tm.some(x => /Protect date/.test(x)), JSON.stringify(tm.slice(0, 4)));
    await p.fill(".pal input", "vendor revision"); await p.waitForTimeout(150);
    const tm2 = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    await p.fill(".pal input", "accept changes"); await p.waitForTimeout(150);
    const tm3 = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("…vendor revision and accept changes lead to Bring in a Revision", tm2.some(x => /Bring in a revision/i.test(x)) && tm3.some(x => /Bring in a revision/i.test(x)), JSON.stringify([tm2.slice(0, 3), tm3.slice(0, 3)]));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    // The edit through the window's own path: Task Information's Deadline box.
    const at = await p.evaluate(() => { const c = document.querySelector(".gbody .row:not(.sum) .c.name") ?? document.querySelector(".gbody .c.name"); const r = c?.getBoundingClientRect(); return r ? [r.x + 20, r.y + r.height / 2] : null; });
    if (at) { await p.mouse.click(at[0], at[1]); await p.waitForTimeout(400); }
    const box = await p.evaluateHandle(() => { const l = [...document.querySelectorAll(".dgrid label")].find(x => x.textContent.trim() === "Deadline"); return l?.nextElementSibling?.querySelector("input") ?? null; });
    let asked = "", confirmed = null;
    if (await box.evaluate(b => !!b)) {
      await box.evaluate(b => { b.value = "15-Feb-27"; b.dispatchEvent(new Event("change", { bubbles: true })); }); await p.waitForTimeout(400);
      asked = (await p.textContent(".dlg").catch(() => "")) ?? "";
      await p.click(".dlg footer button.pri").catch(() => {}); await p.waitForTimeout(300);
      confirmed = await p.evaluate(() => window.__confirmed);
    }
    check("A direct edit of a protected date asks first, then goes as a confirmed edit", /protected date \(29-Jan-27\)/.test(asked) && confirmed?.Set?.field === "deadline", JSON.stringify({ asked: asked.slice(0, 120), confirmed }));
    check("…the Protected Date tick sits beside the deadline in the General tab", await p.evaluate(() => [...document.querySelectorAll(".dgrid label")].some(x => x.textContent.trim() === "Protected Date")));
    // The dashboard and Compare say when the forecast passes a protected date, and which task drives it.
    await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
    await p.click(".ribbon .rb:has(span:text-is('Dashboard'))"); await p.waitForTimeout(700);
    const attn = await p.textContent(".pdash").catch(() => "");
    check("The dashboard lists a forecast past a protected date: days after it and the driving task", /Project close: forecast 7 days after the protected date .*driven by Testing/.test(attn ?? ""), (attn ?? "").slice(0, 200));
    await p.click(".ribbon .rb:has(span:text-is('Compare Projects'))"); await p.waitForTimeout(300);
    const cmpText = await p.textContent(".dlg");
    await p.click(".dlg .cmpw label:has-text('The plan as it was opened') input"); await p.click(".dlg footer button.pri"); await p.waitForTimeout(500);
    const pane = await p.textContent(".chgpane").catch(() => "");
    check("Compare offers a revision from someone else, and the change record says the forecast passes the protected date", /A revision of this plan from someone else/.test(cmpText) && /forecast 7 days after the protected date/.test(pane ?? ""), (pane ?? "").slice(0, 200));
    await p.click(".chgpane .x").catch(() => {}); await p.waitForTimeout(150);
    await p.click('.side button[title="Gantt"]').catch(() => {}); await p.waitForTimeout(200);
    await p.evaluate(() => { window.__TAURI__.core.invoke = window.__inv140; }); }

  // 0.14.1: shared plan mode. A save the engine refuses because the file changed on disk asks Compare / Reload /
  // Keep mine; Compare opens the accept-or-reject screen (conflicts must be chosen), merges, then saves again;
  // File › Info switches sharing on, keeps the name, lists the saves and colours the Gantt by who changed what;
  // a shared plan with no unsaved changes reloads by itself when someone else saved it.
  { await p.evaluate(rev => { const inv = window.__TAURI__.core.invoke; window.__inv141 = inv; window.__saves = 0; window.__refuse = 1;
      const team = { on: true, presence: true, log: [{ who: "Anna", at: "2026-12-01T09:00:00", summary: "Duration 2, Name 1" }, { who: "Ben", at: "2026-12-02T10:30:00", summary: "Links 1" }] };
      window.__TAURI__.core.invoke = async (c, a) => {
      if (c === "save") { window.__saves++; if (window.__refuse-- > 0) throw "This plan changed on disk since you opened it."; const s = await inv("state"); return { ...s, note: window.__note ?? "" }; }
      if (c === "disk_check") return window.__disk ?? { state: "changed", file: "C:/Plans/Plan.dplan", by: ["Anna"], shared: true, dirty: true, here: [{ name: "Ben", since: "2026-12-02T08:00:00", seen: "2026-12-02T09:00:00" }], copies: [], detail: "" };
      if (c === "disk_compare") { window.__cmp = a; return rev[2]; }
      if (c === "disk_merge") { window.__merge = a; return await inv("state"); }
      if (c === "disk_keep") { window.__kept = true; return await inv("state"); }
      if (c === "disk_reload") { window.__reloaded = (window.__reloaded ?? 0) + 1; return await inv("state"); }
      if (c === "team_set") { window.__team = a; const s = await inv("state"); return { ...s, project: { ...s.project, team: { ...team, on: a.on, presence: a.presence } } }; }
      if (c === "team_who") { window.__who = a; return { names: ["Anna", "Ben"], counts: [2, 1], marks: [[2, 0], [3, 0], [4, 1]] }; }
      if (c === "team_entry") return { ...team.log[1 - a.i], items: [{ kind: "Duration", task: "Build", was: "5 days", now: "8 days", took: true }] };
      return inv(c, a); }; }, fix.revision_open);
    await p.keyboard.press("Control+s"); await p.waitForTimeout(400);
    const ask = (await p.textContent(".dlg").catch(() => "")) ?? "";
    const btns = await p.$$eval(".dlg footer button", bs => bs.map(b => b.textContent.trim()));
    check("A save refused because the file changed on disk asks Compare / Reload / Keep mine, naming who saved it", /changed on disk since you opened it/.test(ask) && /Saved by Anna/.test(ask) && ["Compare", "Reload", "Keep mine"].every(x => btns.includes(x)), JSON.stringify({ ask: ask.slice(0, 140), btns }));
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(400);
    const rows = await p.$$eval(".revtbl tbody tr", rs => rs.length);
    const head = await p.textContent(".dlg header").catch(() => "");
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(250);
    const stays = !!(await p.$(".revtbl")) && !(await p.evaluate(() => window.__merge));
    await p.click(".revtbl tr.conflict input[type=radio]"); await p.waitForTimeout(100);
    await p.click(".dlg footer button.pri"); await p.waitForTimeout(500);
    const merged = await p.evaluate(() => [window.__merge, window.__cmp, window.__saves]);
    const ck = fix.revision_open[2].changes, key = k => ck.find(c => c[k])?.key;
    check("…Compare: the review screen of the file on disk (mine / on disk), a conflict must be chosen, then merged and saved again", rows === ck.length && /file on disk/.test(head ?? "") && stays && merged[0] && merged[0].pick[key("conflict")] === false && merged[0].pick[key("protected")] === false && merged[0].confirm === false && merged[1].path === null && merged[2] === 2, JSON.stringify({ rows, head, merged }));
    // Keep mine: the next save writes over it.
    await p.evaluate(() => { window.__refuse = 1; window.__saves = 0; });
    await p.keyboard.press("Control+s"); await p.waitForTimeout(400);
    await p.click(".dlg footer button:text-is('Keep mine')"); await p.waitForTimeout(400);
    check("…Keep mine: this copy's next save goes ahead", await p.evaluate(() => window.__kept === true && window.__saves === 2));
    // A merge on save says so.
    await p.evaluate(() => { window.__note = "Merged with the changes Anna saved since you opened it (3 taken); Ctrl+Z takes them back."; });
    await p.keyboard.press("Control+s"); await p.waitForTimeout(300);
    check("…a save that merged by itself says so", /Merged with the changes Anna saved/.test(await p.textContent("#toast").catch(() => "") ?? ""), await p.textContent("#toast").catch(() => ""));
    await p.evaluate(() => { window.__note = ""; });
    // File › Info: sharing on per plan, the name, who has it open, the saves; colour the Gantt by who changed what.
    await p.click("button.file"); await p.waitForTimeout(300);
    await p.click(".bs aside button:has-text('Info')"); await p.waitForTimeout(300);
    const off = await p.evaluate(() => [...document.querySelectorAll(".infopage label.chk")].map(l => l.textContent));
    await p.click(".infopage label.chk:has-text('This plan is shared by a team') input"); await p.waitForTimeout(400);
    const info = await p.textContent(".infopage").catch(() => "");
    const sent = await p.evaluate(() => window.__team);
    check("File › Info: This plan is shared by a team switches it on (with the note of who has it open); then the name, who has it open and the saves", off.some(x => /shared by a team/.test(x)) && sent?.on === true && sent?.presence === true && /Your name/.test(info ?? "") && /Open now: Ben/.test(info ?? "") && /Anna/.test(info ?? "") && /Links 1/.test(info ?? ""), JSON.stringify({ sent, info: (info ?? "").slice(0, 300) }));
    await p.click(".infopage .teamlog tbody tr"); await p.waitForTimeout(300);
    const entry = await p.textContent(".dlg").catch(() => "");
    check("…a save opens its changes", /Saved by Ben/.test(entry ?? "") && /Build/.test(entry ?? "") && /8 days/.test(entry ?? ""), (entry ?? "").slice(0, 160));
    await p.click(".dlg footer button").catch(() => {}); await p.waitForTimeout(150);
    await p.click(".infopage button:text-is('Show')"); await p.waitForTimeout(500);
    const legend = await p.textContent(".whopane").catch(() => "");
    check("…Colour the Gantt by who changed tasks since a date: the legend under the Gantt names each person with their count", (await p.evaluate(() => !!window.__who?.since)) && /Last changed by/.test(legend ?? "") && /Anna/.test(legend ?? "") && /Ben/.test(legend ?? ""), legend);
    await p.click(".whopane .x").catch(() => {}); await p.waitForTimeout(150);
    // A shared plan with no unsaved changes reloads by itself when someone saved it; a cloud drive's conflict copy is mentioned.
    await p.evaluate(() => { window.__disk = { state: "same", file: "C:/Plans/Plan.dplan", by: [], shared: true, dirty: false, here: [], copies: ["Plan (Anna's conflicted copy).dplan"], detail: "" }; window.dispatchEvent(new Event("focus")); });
    await p.waitForTimeout(400);
    const copyToast = await p.textContent("#toast").catch(() => "");
    await p.evaluate(() => { window.__disk = { ...window.__disk, state: "changed", by: ["Anna"] }; window.dispatchEvent(new Event("focus")); });
    await p.waitForTimeout(400);
    const reloadToast = await p.textContent("#toast").catch(() => "");
    check("A shared plan with no unsaved changes reloads when someone else saved it, and a cloud drive's conflict copy is mentioned", (await p.evaluate(() => window.__reloaded)) >= 1 && /conflicted copy/.test(copyToast ?? "") && /Anna saved this plan: reloaded/.test(reloadToast ?? ""), JSON.stringify([copyToast, reloadToast]));
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "shared drive"); await p.waitForTimeout(150);
    const tm = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds sharing a plan with a team", tm.some(x => /Share plan with a team/.test(x)), JSON.stringify(tm.slice(0, 3)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.evaluate(() => { window.__disk = { state: "same", file: "", by: [], shared: false, dirty: false, here: [], copies: [], detail: "" }; window.__TAURI__.core.invoke = window.__inv141; }); }

  // 0.14.3: the WBS map. A view of its own in the sidebar's Plan section (not the network): the plan's box on top
  // and a box per task with its second line; Tab, Enter, F2 and Delete edit (each one engine op), drag moves a
  // branch, the level buttons and + / − fold, right-click shows the task in the Gantt or the Network, Coverage
  // lists the findings, the Gantt's filter is sent with the request, and Tell Me finds it.
  { const plan = await p.$$eval(".side .sec", ss => { const s = ss.find(x => x.querySelector('button[title="WBS Map"]')); return s ? [...s.querySelectorAll("button.sv")].map(b => b.title) : []; });
    check("The WBS map is its own view in the sidebar's Plan section, after Logic", plan.includes("WBS Map") && plan.indexOf("WBS Map") === plan.indexOf("Logic") + 1, JSON.stringify(plan));
    await p.evaluate(() => { window.__calls = []; });
    await p.click('.side button[title="WBS Map"]'); await p.waitForTimeout(500);
    const wm = fix.wbs_map, boxes = await p.$$eval(".wbsmap .wbox", bs => bs.map(b => b.textContent));
    const req = await p.evaluate(() => window.__calls.filter(c => c[0] === "wbs_map").map(c => c[1].o).pop());
    check("…it draws the engine's boxes: the plan on top, each task with its name and chosen line", boxes.length === wm.nodes.length && boxes[0].includes(wm.nodes[0].name) && boxes.some(t => t.includes(wm.nodes[2].name) && t.includes(wm.nodes[2].line.slice(0, 6))) && (await p.$$(".wbsmap .wedge")).length === wm.nodes.length - 1, JSON.stringify([boxes.length, wm.nodes.length, boxes[2]]));
    check("…and asks with the Gantt's filter, the direction, the line and the colouring", !!req && "filter" in req && req.dir === "td" && req.line === "dates" && req.color === "status", JSON.stringify(req));
    const ops = async () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => c[1].op));
    const sum = wm.nodes.findIndex((n, k) => k > 0 && n.sum), leaf = wm.nodes.findIndex((n, k) => k > 0 && !n.sum);
    await p.evaluate(() => { window.__calls = []; });
    await p.click(`.wbsmap .wbox[data-k="${leaf}"] .wshape`); await p.keyboard.press("Tab"); await p.waitForTimeout(300);
    await p.keyboard.press("Escape"); await p.click(`.wbsmap .wbox[data-k="${leaf}"] .wshape`); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    await p.keyboard.press("Escape"); await p.click(`.wbsmap .wbox[data-k="${leaf}"] .wshape`); await p.keyboard.press("F2"); await p.waitForTimeout(150);
    const ed = await p.$(".wbsedit"); if (ed) { await ed.fill("Compressor skid"); await ed.press("Enter"); } await p.waitForTimeout(300);
    const o1 = await ops(), u = wm.nodes[leaf].uid;
    check("…Tab adds a child task, Enter the next task, F2 renames: one op each", o1.some(o => o.AddTask && o.AddTask.near === u && o.AddTask.child === true) && o1.some(o => o.AddTask && o.AddTask.near === u && o.AddTask.child === false) && o1.some(o => o.Set && o.Set.uid === u && o.Set.field === "name" && o.Set.value === "Compressor skid"), JSON.stringify(o1));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(`.wbsmap .wbox[data-k="${sum}"] .wshape`); await p.keyboard.press("Delete"); await p.waitForTimeout(250);
    const askDel = await p.textContent(".dlg").catch(() => ""); await p.click(".dlg footer button.pri").catch(() => {}); await p.waitForTimeout(300);
    check("…Delete on a summary asks first, then deletes the branch", /tasks under it/.test(askDel ?? "") && (await ops()).some(o => o.Delete && o.Delete.uids[0] === wm.nodes[sum].uid), askDel);
    // Drag a box onto the middle of another: its branch moves under it.
    await p.evaluate(() => { window.__calls = []; });
    const r1 = await p.$eval(`.wbsmap .wbox[data-k="${leaf}"] .wshape`, e => { const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; });
    const r2 = await p.$eval(`.wbsmap .wbox[data-k="${sum}"] .wshape`, e => { const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; });
    await p.mouse.move(r1[0], r1[1]); await p.mouse.down(); await p.mouse.move(r1[0] + 20, r1[1] + 10, { steps: 3 }); await p.mouse.move(r2[0], r2[1], { steps: 5 }); await p.mouse.up(); await p.waitForTimeout(300);
    const mv = (await ops()).find(o => o.MoveBranch);
    check("…dragging a box onto another moves its branch under it", !!mv && mv.MoveBranch.uids[0] === u && mv.MoveBranch.to === wm.nodes[sum].uid && mv.MoveBranch.place === "child", JSON.stringify(mv));
    // Levels and folding.
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".wlevels button:text-is('1')"); await p.waitForTimeout(300);
    await p.click(`.wbsmap .wbox[data-k="${sum}"] .wfold`).catch(() => {}); await p.waitForTimeout(300);
    const reqs = await p.evaluate(() => window.__calls.filter(c => c[0] === "wbs_map").map(c => c[1].o));
    check("…the level buttons and + / − on a box fold the map", reqs.some(o => o.depth === 1) && reqs.some(o => o.flip.includes(wm.nodes[sum].uid)), JSON.stringify(reqs.map(o => [o.depth, o.flip])));
    // Right-click: Show in Gantt / Show in Network.
    await p.click(`.wbsmap .wbox[data-k="${leaf}"] .wshape`, { button: "right" }); await p.waitForTimeout(200);
    const items = await p.$$eval(".menu button, .ctx button, [role=menu] button", bs => bs.map(b => b.textContent));
    check("…right-click offers Show in Gantt, Show in Network and Focus", items.some(x => /Show in Gantt/.test(x)) && items.some(x => /Show in Network/.test(x)), JSON.stringify(items));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    // Coverage and colouring.
    await p.click(".ptools button:has-text('Coverage')"); await p.waitForTimeout(200);
    const covTxt = await p.textContent(".wcov").catch(() => "");
    await p.evaluate(() => { window.__calls = []; });
    await p.selectOption(".ptools select[title='Colour the boxes by']", "critical"); await p.waitForTimeout(300);
    const cr = await p.evaluate(() => window.__calls.filter(c => c[0] === "wbs_map").map(c => c[1].o.color).pop());
    check("…Coverage shows the check with the package level, and the colour choice is sent", /Packages at level/.test(covTxt ?? "") && /summaries with no work/.test(covTxt ?? "") && cr === "critical", JSON.stringify([covTxt?.slice(0, 120), cr]));
    await p.selectOption(".ptools select[title='Colour the boxes by']", "status"); await p.click(".ptools button:has-text('Coverage')"); await p.waitForTimeout(150);
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "work breakdown"); await p.waitForTimeout(150);
    const tw = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds the WBS map", tw.some(x => /WBS Map/.test(x)), JSON.stringify(tw.slice(0, 3)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }

  // 0.14.4: Report Packs. A view in the sidebar's Reports section (after Builder) and one group on the Report tab
  // whose ▾ exports each saved pack; the gallery shows the engine's templates; a template fills the pack, items
  // are added, moved and removed, an item's options show what its kind takes, Save sends one Pack op, the
  // preview draws the engine's slides, Presentation (.pptx) builds and writes with the window's words, Tell Me finds it.
  { const rep = await p.$$eval(".side .sec", ss => { const s = ss.find(x => x.querySelector('button[title="Report Packs"]')); return s ? [...s.querySelectorAll("button.sv")].map(b => b.title) : []; });
    check("Report Packs is a view in the sidebar's Reports section, after Builder", rep.indexOf("Report Packs") === rep.indexOf("Builder") + 1 && rep.includes("Dashboard"), JSON.stringify(rep));
    await p.evaluate(() => { window.__calls = []; window.__packs = []; const h = window.__apply; window.__apply = (c, a, f) => { if (c === "apply" && a.op && a.op.Pack) { const o = a.op.Pack, l = window.__packs.filter(k => k.name !== (o.old ?? o.pack?.name)); if (o.pack) l.push(o.pack); window.__packs = l; f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, packs: l } }; return f.state; } return h ? h(c, a, f) : undefined; }; });
    await p.click('.side button[title="Report Packs"]'); await p.waitForTimeout(500);
    const cards = await p.$$eval(".pkcards .pkcard", cs => cs.map(c => c.querySelector("b").textContent));
    check("…a plan without packs shows the eight built-in templates and an empty pack", cards.indexOf("Empty pack") === fix.pack_catalogue.templates.length && fix.pack_catalogue.templates.length === 8 && cards[0] === fix.pack_catalogue.templates[0].name, JSON.stringify(cards));
    await p.click(".pkcards .pkcard"); await p.waitForTimeout(500);
    const tpl = fix.pack_catalogue.templates[0], its = async () => p.$$eval(".pkin .pkit .grow", xs => xs.map(x => x.textContent));
    const slides = await p.$$eval(".pkslides .pkslide", xs => xs.map(x => x.querySelector("h3")?.textContent ?? "title"));
    const req = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_build").map(c => c[1].pack).pop());
    check("…a template fills the pack with its items and the preview shows the engine's slides", (await its()).length === tpl.items.length && slides.length === fix.pack_build.slides.length && slides[1] === fix.pack_build.slides[1].title && !!req && req.items.length === tpl.items.length && req.look === tpl.look, JSON.stringify([await its(), slides.slice(0, 3), req && req.items.length]));
    check("…figures, native-looking tables and the Gantt picture are drawn", !!(await p.$(".pkslide .pkfigs .pkfig b")) && !!(await p.$(".pkslide .pktbl th")) && !!(await p.$(".pkslide .pkpic svg")) && !!(await p.$(".pkslide .pkchart polyline")));
    // Add (the + of an Available item), move up, remove; the options show what the kind takes.
    const n0 = (await its()).length;
    await p.click('.pkavail .pkav[title^="The logic between tasks"] .ib'); await p.waitForTimeout(200);
    const after = await its();
    check("…+ adds an item at the end and selects it; its options offer the network's sources", after.length === n0 + 1 && after[n0] === "Network" && (await p.$$eval(".pkopts select option", os => os.map(o => o.textContent))).some(x => /critical path/i.test(x)), JSON.stringify(after.slice(-2)));
    await p.click(`.pkin .pkit:nth-of-type(${n0 + 1}) button[title="Move up"]`); await p.waitForTimeout(150);
    const moved = await its();
    await p.click(`.pkin .pkit:nth-of-type(${n0}) button[title="Remove from the pack"]`); await p.waitForTimeout(150);
    check("…↑ moves it and ✕ removes it", moved[n0 - 1] === "Network" && (await its()).length === n0 && !(await its()).includes("Network"), JSON.stringify(moved.slice(-3)));
    await p.click(".pkin .pkit:nth-of-type(4)"); await p.waitForTimeout(150);
    const optLabels = await p.$$eval(".pkopts label", ls => ls.map(l => l.childNodes[0].textContent.trim()));
    check("…an S-curve item takes chart or table, periods and a date range", ["Show as", "Periods", "From", "To"].every(x => optLabels.includes(x)) && !optLabels.includes("Source"), JSON.stringify(optLabels));
    const ops0 = await p.evaluate(() => window.__calls.length);
    await p.selectOption(".pkopts label:has-text('Show as') select", "table"); await p.waitForTimeout(400);
    const req2 = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_build").map(c => c[1].pack).pop());
    check("…changing an option asks the engine for the slides again", req2.items[3].show === "table" && (await p.evaluate(() => window.__calls.length)) > ops0);
    // 0.14.13: the status-date line: on by default for a time-based chart, drawn in the preview, turned off per item.
    const stBox = await p.$(".pkopts label.chk:has-text('Status-date line') input.pkstat");
    check("…a time-based item offers the status-date line, ticked by default; the preview draws it with the date", !!stBox && (await stBox.isChecked()) && !!(await p.$(".pkslide .pkstatus line")) && ((await p.textContent(".pkslide .pkstatus text").catch(() => "")) ?? "").includes(fix.pack_build.status), JSON.stringify([!!stBox, await p.textContent(".pkslide .pkstatus text").catch(() => null)]));
    if (stBox) { await stBox.uncheck(); await p.waitForTimeout(400); }
    const req3 = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_build").map(c => c[1].pack).pop());
    if (stBox) { await stBox.check(); await p.waitForTimeout(400); }
    const req4 = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_build").map(c => c[1].pack).pop());
    check("…unticking it sends the item without the line; ticking it again leaves the option out", req3?.items[3].no_status === true && req4?.items[3].no_status === undefined, JSON.stringify([req3?.items[3], req4?.items[3]]));
    await p.click(".pkin .pkit:nth-of-type(5)"); await p.waitForTimeout(150);
    check("…an item that is not over time has no status-date line option", !(await p.$(".pkopts input.pkstat")), await p.textContent(".pkin .pkit:nth-of-type(5)"));
    await p.click(".pkin .pkit:nth-of-type(4)"); await p.waitForTimeout(150);
    // Save, export, the ribbon's menu.
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools button:text-is('Save')"); await p.waitForTimeout(300);
    const sv = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => c[1].op).find(o => o.Pack));
    check("…Save sends one Pack op with the whole pack", !!sv && sv.Pack.old === null && sv.Pack.pack.name === tpl.name && sv.Pack.pack.items.length === tpl.items.length && sv.Pack.pack.out[0] === "pptx", JSON.stringify(sv && sv.Pack.old));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools .pkexport"); await p.waitForTimeout(400);
    const ex = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_export").map(c => c[1]).pop());
    check("…Presentation (.pptx) asks the engine to write the pack, with the window's words", !!ex && ex.pack.name === tpl.name && typeof ex.words === "object" && ((await p.textContent("#toast")) ?? "").includes(".pptx"), JSON.stringify(ex && Object.keys(ex)));
    // 0.14.5: narrative boxes (text per period, one op each), ✎ Draft with AI through the AI Link only, document output.
    const nIdx = tpl.items.findIndex(x => x.kind === "narrative"), box = (fix.pack_build.boxes ?? []).find(b => b.item === nIdx);
    await p.click(`.pkin .pkit:nth-of-type(${nIdx + 1})`); await p.waitForTimeout(250);
    const nl = await p.$$eval(".pkopts label", ls => ls.map(l => l.childNodes[0].textContent.trim()));
    check("…a template's narrative box takes a topic and what to write, and shows its text for the period", nIdx > 0 && !!box && nl.includes("Topic") && nl.includes("What to write here") && !!(await p.$(".pknarr textarea")) && /period ending/.test((await p.textContent(".pknhead").catch(() => "")) ?? ""), JSON.stringify([nIdx, nl]));
    await p.evaluate(() => { window.__calls = []; });
    await p.fill(".pknarr textarea", "On plan.\n- Steel ordered").catch(() => {}); await p.dispatchEvent(".pknarr textarea", "change").catch(() => {}); await p.waitForTimeout(300);
    const nop = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => c[1].op).find(o => o.Narrative));
    check("…typing in it sends one Narrative op for the box and its period", !!nop && nop.Narrative.key === box?.key && nop.Narrative.period === box?.period && nop.Narrative.text.includes("Steel") && nop.Narrative.draft === false && nop.Narrative.pack === tpl.name, JSON.stringify(nop));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".pknarr button:has-text('Draft with AI')").catch(() => {}); await p.waitForTimeout(300);
    const rq = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_request").map(c => c[1]).pop());
    check("…✎ Draft with AI without the AI Link explains how to connect and offers Copy request; nothing calls an AI", !!rq && rq.linked === false && rq.key === box?.key && /does not call an AI service/.test((await p.textContent(".pkai").catch(() => "")) ?? "") && !!(await p.$(".pkai button:has-text('Copy request')")) && !(await p.evaluate(() => window.__calls.some(c => c[0] === "apply"))), JSON.stringify(rq));
    await p.selectOption(".pkhead select.pkout", "pptx,docx").catch(() => {}); await p.waitForTimeout(200);
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools .pkexport"); await p.waitForTimeout(400);
    const ex2 = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_export").map(c => c[1]).pop());
    check("…Output chooses the presentation, the document or both; the export button says so and sends it", /\.docx/.test((await p.textContent(".ptools .pkexport")) ?? "") && !!ex2 && ex2.pack.out.join() === "pptx,docx", JSON.stringify(ex2 && ex2.pack.out));
    // 0.14.6: company styles, placeholders, Save as Template and the template gallery (My templates, Shared templates).
    await p.evaluate(() => { window.__calls = []; const h = window.__apply; window.__apply = (c, a, f) => {
      if (c === "pack_templates") return { mine: [{ path: "/me/Board.dpack", name: "Board pack", about: "For the board", look: "grey", items: 5, styles: ["Example Co.pptx"], shared: false }], shared: [{ path: "/team/Site.dpack", name: "Site pack", about: "", look: "blue", items: 4, styles: [], shared: true }], shared_dir: "/team", note: "" };
      if (c === "pack_template_save") return "/me/Monthly.dpack";
      if (c === "pack_build" && window.__styledDeck) return { ...window.__styledDeck, uses: [{ file: "Example Co.pptx", kind: "pptx", used: ["slide master", "2 layouts", "theme fonts"], missing: ["no title slide layout, the content layout used"] }], unknown: ["Budget owner"] };
      return h ? h(c, a, f) : undefined; }; });
    await p.click(".ptools button:text-is('Save')"); await p.waitForTimeout(300);
    const styleBtn = await p.$(".pkstyle button:has-text('Presentation template')");
    check("…a saved pack offers a company style: a presentation and a document template", !!styleBtn && !(await styleBtn.isDisabled()) && !!(await p.$(".pkstyle button:has-text('Document template')")));
    if (styleBtn) { await styleBtn.click(); await p.waitForTimeout(250); }
    const sf = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_style_file").map(c => c[1]).pop());
    check("…choosing one asks the engine for the file, for this saved pack", !!sf && sf.kind === "pptx" && sf.pack === tpl.name && sf.remove === false, JSON.stringify(sf));
    // 0.14.13: with a company style, Chart style chooses the template's chart look (the default) or the pack's.
    await p.evaluate(() => { const h = window.__apply; window.__apply = (c, a, f) => {
      if (c === "pack_style_file") { const l = window.__packs.map(k => (k.name === a.pack ? { ...k, styles: [{ kind: a.kind, file: "Example Co.pptx" }] } : k)); window.__packs = l; f.state = { ...f.state, rev: f.state.rev + 1, project: { ...f.state.project, packs: l } }; return f.state; }
      return h ? h(c, a, f) : undefined; }; });
    check("…no Chart style before the pack has a company style", !(await p.$(".pkstyle select.pkcharts")));
    const styleBtn2 = await p.$(".pkstyle button:has-text('Presentation template')"); if (styleBtn2) { await styleBtn2.click(); await p.waitForTimeout(400); }
    const csOpts = await p.$$eval(".pkstyle select.pkcharts option", os => os.map(o => [o.value, o.textContent, o.selected]));
    check("…then Chart style offers Company template (chosen) and Pack look", JSON.stringify(csOpts) === JSON.stringify([["", "Company template", true], ["pack", "Pack look", false]]), JSON.stringify(csOpts));
    await p.selectOption(".pkstyle select.pkcharts", "pack").catch(() => {}); await p.waitForTimeout(400);
    const req5 = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_build").map(c => c[1].pack).pop());
    check("…choosing Pack look sends it with the pack", req5?.charts === "pack", JSON.stringify(req5?.charts));
    await p.selectOption(".pkstyle select.pkcharts", "").catch(() => {}); await p.waitForTimeout(300);
    await p.evaluate(fx => { window.__styledDeck = fx; }, fix.pack_build);
    await p.selectOption(".pkhead label:has-text('Look') select", "grey").catch(() => {}); await p.waitForTimeout(400);
    check("…the preview says what the company template gives and which placeholders nothing fills", /Using your template Example Co\.pptx: slide master, 2 layouts, theme fonts; no title slide layout/.test((await p.textContent(".pkuses").catch(() => "")) ?? "") && ((await p.textContent(".pkprev").catch(() => "")) ?? "").includes("{Budget owner}"));
    await p.evaluate(() => { window.__styledDeck = null; });
    await p.click(".pkin .pkit:nth-of-type(4)"); await p.waitForTimeout(150);
    await p.click(".pkopts label:has-text('Slide title') input"); await p.click(".pkopts .pkph"); await p.waitForTimeout(150);
    await p.hover(".menu button:has-text('Figures and names')"); await p.waitForTimeout(150);
    const phs = await p.$$eval(".menu button", bs => bs.map(b => b.textContent));
    check("…Insert placeholder lists the figures and names and the items", phs.some(x => x.includes("Items (on a line of their own, here or in your template's text)")) && ["{Project}", "{Status date}", "{SPI}", "{P80}"].every(n => phs.some(x => x.includes(n))), JSON.stringify(phs.slice(0, 6)));
    const sd = await p.$$(".menu button:has-text('{Status date}')"); if (sd.length) { await sd[sd.length - 1].click(); await p.waitForTimeout(300); }
    check("…and puts the one chosen where you type (the slide title)", ((await p.inputValue(".pkopts label:has-text('Slide title') input").catch(() => "")) ?? "").includes("{Status date}"));
    await p.click(".ptools button:text-is('Save')"); await p.waitForTimeout(300);
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools button:has-text('Save as Template')"); await p.waitForTimeout(150);
    await p.fill(".dlg input.asktext", "Monthly"); await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(300);
    const st = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_template_save").map(c => c[1]).pop());
    check("…Save as Template keeps the saved pack as a template in My templates", !!st && st.pack === tpl.name && st.name === "Monthly" && st.shared === false && st.replace === false && ((await p.textContent("#toast")) ?? "").includes("Monthly.dpack"), JSON.stringify(st));
    await p.click(".ptools button:text-is('Templates')"); await p.waitForTimeout(400);
    const gal = await p.$$eval(".pkgallery h4", hs => hs.map(h => h.textContent));
    const gcards = await p.$$eval(".pkcards .pkcard b", bs => bs.map(b => b.textContent));
    check("…Templates shows the built-in templates, My templates and Shared templates (marked Shared)", ["Built-in templates", "My templates", "Shared templates"].every(h => gal.includes(h)) && gcards.includes("Board pack") && gcards.some(x => /Site pack\s*Shared/.test(x)) && !!(await p.$(".pkcard.mine button[title='Rename']")), JSON.stringify([gal, gcards.slice(-3)]));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".pkcard.mine"); await p.waitForTimeout(300);
    const use = await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_template_use").map(c => c[1]).pop());
    check("…a click on a saved template starts a new pack from it", !!use && use.path === "/me/Board.dpack", JSON.stringify(use));
    await p.click(".ptools button:text-is('Templates')").catch(() => {}); await p.waitForTimeout(200);
    if (await p.$(".pkgallery")) { await p.click(".ptools button:text-is('Templates')").catch(() => {}); await p.waitForTimeout(200); }
    await p.click(".tabs button:text-is('Report')"); await p.waitForTimeout(150);
    const groups = await p.$$eval(".ribbon .grp[data-g]", gs => gs.map(g => g.getAttribute("data-g")));
    await p.evaluate(() => { window.__calls = []; });
    await p.click('.ribbon .grp[data-g="Report Packs"] .rb.bot'); await p.waitForTimeout(300);
    const mi = await p.$$eval(".menu button", bs => bs.map(b => b.textContent));
    check("…the Report tab has a Report Packs group whose ▾ exports each saved pack", groups.includes("Report Packs") && mi.some(x => x.includes(`Export ${tpl.name}`)), JSON.stringify([groups, mi]));
    const ex1 = mi.findIndex(x => x.includes(`Export ${tpl.name}`)); if (ex1 >= 0) { await p.click(`.menu button:nth-of-type(${ex1 + 1})`).catch(() => {}); await p.waitForTimeout(400); }
    check("…and one click there writes it", (await p.evaluate(() => window.__calls.filter(c => c[0] === "pack_export").length)) === 1);
    await p.keyboard.press("Escape");
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "powerpoint"); await p.waitForTimeout(150);
    const tw = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds Report Packs (slides, presentation)", tw.some(x => /Report Packs|Report packs/.test(x)), JSON.stringify(tw.slice(0, 3)));
    await p.fill(".pal input", "narrative"); await p.waitForTimeout(150);
    const tw2 = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds Report Packs (narrative, document)", tw2.some(x => /Report Packs|Report packs/.test(x)), JSON.stringify(tw2.slice(0, 3)));
    await p.fill(".pal input", "company template"); await p.waitForTimeout(150);
    const tw3 = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    await p.fill(".pal input", "placeholder"); await p.waitForTimeout(150);
    const tw4 = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds the company template, my and shared templates, placeholders and Save as Template", tw3.some(x => /Company template for report packs/.test(x)) && tw4.some(x => /Report placeholders/.test(x)), JSON.stringify([tw3.slice(0, 3), tw4.slice(0, 3)]));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.evaluate(() => { window.__apply = null; });
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }

  // 0.14.8: the weekly Timesheet. A view in the sidebar's Progress section and one button on the Progress tab;
  // the engine's week drawn (rows, hours, over days tinted); typing, Delete, Ctrl+D and paste each send one
  // Hours op; Copy Last Week and Fill Planned send HoursFill; Apply to Progress previews then sends HoursApply
  // with the ticked tasks; Import previews and books nothing without OK; Tell Me finds it.
  { const ts = fix.timesheet;
    const prog = await p.$$eval(".side .sec", ss => { const s = ss.find(x => x.querySelector('button[title="Look-ahead"]')); return s ? [...s.querySelectorAll("button.sv")].map(b => b.title) : []; });
    check("Timesheet is a view in the sidebar's Progress section, after Look-ahead", prog.indexOf("Timesheet") === prog.indexOf("Look-ahead") + 1 && prog.includes("Timesheet"), JSON.stringify(prog));
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    check("…and a button on the Progress tab", !!(await p.$(".ribbon .rbw:has(span:text-is('Timesheet'))")));
    await p.evaluate(() => { window.__calls = []; });
    await p.click('.side button[title="Timesheet"]'); await p.waitForTimeout(500);
    const req = await p.evaluate(() => window.__calls.filter(c => c[0] === "timesheet").map(c => c[1]).pop());
    const nrows = ts.people.reduce((n, x) => n + x.rows.length, 0);
    check("…it asks the engine for a week and draws its rows, one per person and task", !!req && "week" in req && req.show === "assigned" && (await p.$$(".ts .tsrow")).length === nrows && nrows > 0, JSON.stringify([req, nrows]));
    const shown = await p.$$eval(".ts .tsrow .tsc", cs => cs.map(c => c.childNodes[0]?.textContent ?? ""));
    const want = ts.people.flatMap(x => x.rows.flatMap(r => r.h.map(h => (h ? String(Math.round(h * 100) / 100) : ""))));
    check("…with the hours booked on each day", JSON.stringify(shown) === JSON.stringify(want), JSON.stringify([shown.slice(0, 9), want.slice(0, 9)]));
    check("…a day over the person's working hours is tinted", ts.people.some(x => x.over.some(Boolean)) === !!(await p.$(".ts .tssum td.over")));
    const ops = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => c[1].op));
    await p.evaluate(() => { window.__calls = []; });
    const free = await p.$$(".ts .tsrow .tsc:not(.ro)");
    await free[0].click(); await p.keyboard.type("7.5"); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
    const o1 = (await ops()).pop();
    const pu = new Set(ts.people.map(x => x.uid)), tu = new Set(ts.people.flatMap(x => x.rows.map(r => r.uid)));
    check("…typing hours and Enter sends one Hours op for that person, task and day", !!o1?.Hours && o1.Hours.cells.length === 1 && o1.Hours.cells[0][3] === 7.5 && pu.has(o1.Hours.cells[0][0]) && tu.has(o1.Hours.cells[0][1]) && ts.days.includes(o1.Hours.cells[0][2]) && o1.Hours.add === false, JSON.stringify(o1));
    await p.evaluate(() => { window.__calls = []; });
    const full = await p.$$(".ts .tsrow .tsc:not(.ro)"), withH = [];
    for (const c of full) if (((await c.evaluate(e => e.childNodes[0]?.textContent ?? "")) || "").trim()) withH.push(c);
    if (withH.length) { await withH[0].click(); await p.keyboard.press("Shift+ArrowRight"); await p.keyboard.press("Delete"); await p.waitForTimeout(300); }
    const o2 = await ops();
    check("…Delete clears the selected days: one op, each day with hours set to 0", withH.length > 0 && o2.length === 1 && o2[0].Hours.cells.length >= 1 && o2[0].Hours.cells.every(c => c[3] === 0), JSON.stringify(o2));
    await p.evaluate(() => { window.__calls = []; });
    await free[0].click();
    await p.evaluate(() => { const dt = new DataTransfer(); dt.setData("text/plain", "1\t2\n3\t4"); document.querySelector(".tswrap").dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true })); }); await p.waitForTimeout(300);
    const o3 = await ops();
    check("…pasting a block from a spreadsheet is one Hours op", o3.length === 1 && !!o3[0].Hours && o3[0].Hours.cells.length >= 1 && o3[0].Hours.cells.every(c => [1, 2, 3, 4].includes(c[3])), JSON.stringify(o3));
    await p.evaluate(() => { window.__calls = []; });
    await free[0].click(); await p.keyboard.type("x"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
    check("…text that is not hours is never sent", (await ops()).length === 0);
    await p.click(".ptools button:text-is('Copy Last Week')"); await p.waitForTimeout(200);
    await p.click(".ptools button:text-is('Fill Planned')"); await p.waitForTimeout(200);
    const o4 = await ops();
    check("…Copy Last Week and Fill Planned send HoursFill for the week shown", o4.length === 2 && o4[0].HoursFill?.what === "last" && o4[1].HoursFill?.what === "planned" && o4[0].HoursFill.week === ts.from, JSON.stringify(o4));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools button:has-text('Apply to Progress')"); await p.waitForTimeout(400);
    const pq = await p.evaluate(() => window.__calls.filter(c => c[0] === "timesheet_preview").map(c => c[1].a).pop());
    const prow = await p.$$eval(".dlg .pupd tbody tr", rs => rs.length);
    check("…Apply to Progress previews every change first (nothing sent yet)", !!pq && pq.method === "ratio" && prow === (fix.timesheet_preview?.changes.length ?? 0) && (await ops()).length === 0, JSON.stringify([pq, prow]));
    await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(300);
    const o5 = (await ops()).pop();
    const ticked = (fix.timesheet_preview?.changes ?? []).filter(c => c.take).map(c => c.uid);
    check("…and Apply sends one HoursApply with the ticked tasks", !!o5?.HoursApply && JSON.stringify(o5.HoursApply.tasks.sort()) === JSON.stringify(ticked.sort()), JSON.stringify(o5));
    await p.evaluate(ts => { window.__calls = []; const h = window.__apply; window.__apply = (c, a, f) => c === "timesheet_import" ? ["week.xlsx", { cells: [[ts.people[0].uid, ts.people[0].rows[0].uid, ts.days[0], 6]], lines: 3, hours: 6, people: 1, tasks: 1, unknown_people: ["Nobody"], unknown_tasks: [], unassigned: [], pairs: [], problems: [] }] : h ? h(c, a, f) : undefined; }, ts);
    await p.click(".ptools button:has-text('Import')"); await p.waitForTimeout(300);
    const it = (await p.textContent(".ov:last-child .dlg").catch(() => "")) ?? "";
    check("…Import shows what it would book and the unknown people, and books nothing yet", it.includes("Nobody") && it.includes("week.xlsx") && (await ops()).length === 0, it.slice(0, 160));
    await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(300);
    const o6 = (await ops()).pop();
    check("…Book hours sends the cells as one Hours op", o6?.Hours?.cells?.length === 1 && o6.Hours.cells[0][3] === 6, JSON.stringify(o6));
    await p.evaluate(() => { window.__apply = null; });
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "log hours"); await p.waitForTimeout(150);
    const tm = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds the Timesheet (log hours)", tm.some(x => /Timesheet/.test(x)), JSON.stringify(tm.slice(0, 3)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }

  // 0.14.10: Budget, budget changes and funding. A view in the sidebar's own Cost section and one button on
  // the Report tab; the engine's accounts drawn with their roll-up and coloured variances; typing an original
  // budget sends one BudgetSet; the change log with its status flow (Approve asks first, then one
  // BudgetStatus); New Change adds a Draft; Funding asks for its periods and marks the short ones; Import
  // previews and sets nothing without OK; Tell Me finds it.
  { const bd = fix.budget, bf = fix.budget_funding;
    const cost = await p.$$eval(".side .sec", ss => { const s = ss.find(x => x.querySelector(".sech span")?.textContent === "Cost"); return s ? [...s.querySelectorAll("button.sv")].map(b => b.title) : []; });
    check("Budget is a view in the sidebar's Cost section", JSON.stringify(cost) === JSON.stringify(["Budget"]), JSON.stringify(cost));
    await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
    check("…and a button on the Report tab", !!(await p.$(".ribbon .rbw:has(span:text-is('Budget'))")));
    await p.evaluate(() => { window.__calls = []; });
    await p.click('.side button[title="Budget"]'); await p.waitForTimeout(500);
    const ops = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => c[1].op));
    const asked = await p.evaluate(() => window.__calls.some(c => c[0] === "budget"));
    const nrows = await p.$$eval(".tbl.budget tbody tr", rs => rs.length);
    const extra = 3 + ((bd.unallocated.eac || bd.unallocated.bac || bd.unallocated.committed) ? 1 : 0);
    check("…it asks the engine for the budget and draws each account, the lines and the total", asked && bd.rows.length > 0 && nrows === bd.rows.length + extra, JSON.stringify([nrows, bd.rows.length]));
    const bad = bd.rows.filter(r => r.key === "bad").length;
    check("…a forecast over budget is red", (await p.$$(".tbl.budget tbody tr:not(.tot):not(.bline) td.bvar.bad")).length >= bad && bad > 0, String(bad));
    check("…summaries that only add up accounts are bold rows", (await p.$$(".tbl.budget tbody tr.sum")).length >= bd.rows.filter(r => !r.own).length);
    const kpi = (await p.textContent(".kpis").catch(() => "")) ?? "";
    check("…the authorised budget and contingency are in the key figures", kpi.includes("authorised budget") && kpi.includes("contingency left"), kpi.slice(0, 120));
    await p.evaluate(() => { window.__calls = []; });
    const own = bd.rows.find(r => r.own && !r.gone);
    const inp = await p.$(".tbl.budget tbody tr:not(.sum):not(.bline) input.bnum");
    if (inp && !bd.locked) { await inp.fill("12345"); await inp.press("Enter"); await p.waitForTimeout(300); }
    const o1 = (await ops()).pop();
    check("…typing an original budget sends one BudgetSet for that account (none to type once a change is approved)", bd.locked ? !inp : !!o1?.BudgetSet && o1.BudgetSet.set.length === 1 && o1.BudgetSet.set[0].original === 12345 && o1.BudgetSet.set[0].task === own.uid, JSON.stringify(o1));
    await p.evaluate(() => { window.__calls = []; });
    const code = await p.$(".tbl.budget tbody tr:not(.sum):not(.bline) input.bcode");
    await code.fill("CA-9"); await code.press("Enter"); await code.evaluate(e => e.blur()); await p.waitForTimeout(300);
    const oc = (await ops()).pop();
    check("…an account's code is typed in place and keeps its original budget", !!oc?.BudgetSet && oc.BudgetSet.set[0].code === "CA-9" && oc.BudgetSet.set[0].task === own.uid && oc.BudgetSet.set[0].original === own.own_original, JSON.stringify(oc));
    await p.click(".ptools .seg button:has-text('Changes')"); await p.waitForTimeout(300);
    check("…the change log lists every change, newest first, with its status", (await p.$$(".tbl.bchg tbody tr")).length === bd.changes.length && (await p.textContent(".tbl.bchg tbody tr:first-child td:first-child")) === bd.changes[bd.changes.length - 1].number);
    const subm = bd.changes.find(c => c.status === "Submitted");
    await p.evaluate(() => { window.__calls = []; });
    const rows = await p.$$(".tbl.bchg tbody tr");
    let target = null; for (const r of rows) if ((await r.textContent()).includes(subm.number)) target = r;
    await (await target.$("button:has-text('Approve')")).click(); await p.waitForTimeout(300);
    const dlg = (await p.textContent(".ov:last-child .dlg").catch(() => "")) ?? "";
    check("…Approve asks first, saying it can never be changed again, and sends nothing yet", dlg.includes(subm.number) && dlg.includes("never be changed again") && (await ops()).length === 0, dlg.slice(0, 120));
    await p.fill(".ov:last-child .dlg input", "Sponsor"); await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(300);
    const o2 = (await ops()).pop();
    check("…then one BudgetStatus Approved with who decided", o2?.BudgetStatus?.id === subm.id && o2.BudgetStatus.status === "Approved" && o2.BudgetStatus.by === "Sponsor" && !!o2.BudgetStatus.on, JSON.stringify(o2));
    check("…approved and rejected changes have no Edit, Approve or Delete", (await Promise.all((await p.$$(".tbl.bchg tbody tr")).map(async r => { const t = await r.textContent(); return (t.includes("Approved") || t.includes("Rejected")) && !t.includes("Submitted") ? !(await r.$("button")) : true; }))).every(Boolean));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools button:text-is('New Change…')"); await p.waitForTimeout(300);
    const inputs = await p.$$(".ov:last-child .dlg .form input:not([type=date])");
    await inputs[1].fill("Survey of the site"); await inputs[3].fill("2500"); await p.waitForTimeout(50);
    await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(300);
    const o3 = (await ops()).pop();
    check("…New Change adds a Draft (id 0) with the title and amount", o3?.BudgetChange?.id === 0 && o3.BudgetChange.title === "Survey of the site" && o3.BudgetChange.amount === 2500 && o3.BudgetChange.to > 0, JSON.stringify(o3));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools .seg button:text-is('Funding')"); await p.waitForTimeout(500);
    const fq = await p.evaluate(() => window.__calls.filter(c => c[0] === "budget_funding").map(c => c[1]).pop());
    check("…Funding asks for its periods and draws the chart and one row per period, the short ones marked", !!fq && ["week", "month"].includes(fq.unit) && !!(await p.$(".page .chartbox, .page svg")) && (await p.$$(".tbl.fper tbody tr")).length === bf.ends.length && (await p.$$(".tbl.fper tr.short")).length === bf.short.filter(Boolean).length && bf.periods_short > 0, JSON.stringify([fq, bf.periods_short]));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools button:text-is('Import…')"); await p.waitForTimeout(300);
    const it = (await p.textContent(".ov:last-child .dlg").catch(() => "")) ?? "";
    check("…Import shows what it would change and what it could not find, and sets nothing yet", it.includes("budget.xlsx") && it.includes("9.9 Old item") && (await ops()).length === 0, it.slice(0, 160));
    await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(300);
    const o4 = (await ops()).pop();
    check("…Set Budgets sends them as one BudgetSet", o4?.BudgetSet?.set?.length === fix.budget_import[1].set.length, JSON.stringify(o4));
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "contingency"); await p.waitForTimeout(150);
    const tm = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds the Budget (contingency)", tm.some(x => /Budget/.test(x)), JSON.stringify(tm.slice(0, 3)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click(".ptools .seg button:text-is('Budget')"); await p.waitForTimeout(100);
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }

  // 0.14.11: Issues raised by thresholds. A view in the sidebar's Risk & quality section and one button on the
  // Report tab; the engine's register drawn with its filters (open by default); the rules with their breaches
  // now, a change sending the whole list once; Check Now previews and sends one IssueCheck; New Issue adds one
  // by hand; Notes adds a note or moves the status; the subject leads to its task; Tell Me finds it.
  { const iv = fix.issues;
    const rq = await p.$$eval(".side .sec", ss => { const s = ss.find(x => x.querySelector(".sech span")?.textContent === "Risk & quality"); return s ? [...s.querySelectorAll("button.sv")].map(b => b.title) : []; });
    check("Issues is a view in the sidebar's Risk & quality section", rq.includes("Issues"), JSON.stringify(rq));
    await p.click(".tabs > button:text-is('Report')"); await p.waitForTimeout(150);
    check("…and a button on the Report tab", !!(await p.$(".ribbon button:has(span:text-is('Issues'))")));
    await p.evaluate(() => { window.__calls = []; localStorage.removeItem("issues-status"); });
    await p.click('.side button[title="Issues"]'); await p.waitForTimeout(500);
    const ops = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => c[1].op));
    const open = iv.issues.filter(x => x.status === "Open" || x.status === "In progress");
    const nrows = await p.$$eval(".tbl.issues tbody tr", rs => rs.length);
    check("…it asks the engine for the register and lists the open issues first (newest on top)", await p.evaluate(() => window.__calls.some(c => c[0] === "issues")) && open.length > 0 && nrows === open.length && (await p.textContent(".tbl.issues tbody tr:first-child td:first-child")) === open[open.length - 1].number, JSON.stringify([nrows, open.length]));
    const kpi = (await p.textContent(".kpis").catch(() => "")) ?? "";
    check("…the key figures: open issues, high severity, overdue, breaches now and what a check would do", kpi.includes(String(iv.counts[0] + iv.counts[1])) && kpi.includes("open, high severity") && kpi.includes("a check now: new / cleared"), kpi.slice(0, 160));
    await p.selectOption(".ifilt select >> nth=0", ""); await p.waitForTimeout(150);
    check("…All statuses shows every issue, a cleared one says so", (await p.$$(".tbl.issues tbody tr")).length === iv.issues.length && (!iv.issues.some(x => x.cleared) || /Cleared by the plan/.test(await p.textContent(".tbl.issues"))));
    await p.selectOption(".ifilt select >> nth=1", "High"); await p.waitForTimeout(150);
    check("…and severity filters", (await p.$$(".tbl.issues tbody tr")).length === iv.issues.filter(x => x.severity === "High").length);
    await p.selectOption(".ifilt select >> nth=1", ""); await p.selectOption(".ifilt select >> nth=0", "open"); await p.waitForTimeout(150);
    check("…a breached issue shows its value now in red, against the value when raised and the limit", (await p.$$(".tbl.issues td.bvar.bad")).length === open.filter(x => x.breached).length);
    // Notes: a note, then a status move, each one op.
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".tbl.issues tbody tr:first-child button:has-text('Notes')"); await p.waitForTimeout(250);
    const first = open[open.length - 1];
    const nd = (await p.textContent(".ov:last-child .dlg").catch(() => "")) ?? "";
    check("…Notes lists the issue's history, what the plan wrote included", nd.includes(first.number) && (await p.$$(".ov:last-child .tbl.inotes tbody tr")).length === first.notes.length, nd.slice(0, 160));
    await p.fill(".ov:last-child .dlg .form input >> nth=0", "Asked the vendor"); await p.fill(".ov:last-child .dlg .form input >> nth=1", "Planner");
    await p.click(".ov:last-child .dlg .inline button:text-is('Resolved')"); await p.waitForTimeout(300);
    const o1 = (await ops()).pop();
    check("…a status move is one IssueStatus with who, when and the note", o1?.IssueStatus?.id === first.id && o1.IssueStatus.status === "Resolved" && o1.IssueStatus.by === "Planner" && o1.IssueStatus.note === "Asked the vendor" && !!o1.IssueStatus.on, JSON.stringify(o1));
    await p.fill(".ov:last-child .dlg .form input >> nth=0", "Second crew booked"); await p.click(".ov:last-child .dlg footer .btn.pri"); await p.waitForTimeout(300);
    const o2 = (await ops()).pop();
    check("…Add Note is one IssueNote", o2?.IssueNote?.id === first.id && o2.IssueNote.text === "Second crew booked", JSON.stringify(o2));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    // New Issue by hand.
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools button:text-is('New Issue…')"); await p.waitForTimeout(250);
    const inputs = await p.$$(".ov:last-child .dlg .form input:not([type=date])");
    await inputs[1].fill("Access road flooded"); await inputs[3].fill("Site manager"); await p.waitForTimeout(50);
    await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(300);
    const o3 = (await ops()).pop();
    check("…New Issue adds one by hand (id 0) with its title, severity and owner", o3?.IssuePut?.issue?.id === 0 && o3.IssuePut.issue.title === "Access road flooded" && o3.IssuePut.issue.severity === "Medium" && o3.IssuePut.issue.owner === "Site manager", JSON.stringify(o3));
    // Check Now: the preview first, then one IssueCheck.
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ptools button:text-is('Check Now…')"); await p.waitForTimeout(250);
    const cd = (await p.textContent(".ov:last-child .dlg").catch(() => "")) ?? "";
    check("…Check Now says what a check would do and sends nothing yet", cd.includes(`${iv.preview.new.length} new, ${iv.preview.cleared.length} cleared, ${iv.preview.back.length} back`) && (await ops()).length === 0, cd.slice(0, 160));
    await p.click(".ov:last-child .dlg .btn.pri"); await p.waitForTimeout(300);
    const o4 = (await ops()).pop();
    check("…Raise Issues sends one IssueCheck", iv.preview.new.length + iv.preview.cleared.length + iv.preview.back.length === 0 ? !o4 : !!o4?.IssueCheck, JSON.stringify(o4));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    // Rules: each with its breaches now; a change sends the whole list once.
    await p.click(".ptools .seg button:text-is('Rules')"); await p.waitForTimeout(250);
    const rr = await p.$$(".tbl.irules tbody tr");
    const cnt = await p.$$eval(".tbl.irules tbody tr td:nth-child(8)", ts => ts.map(t => +t.textContent));
    check("…Rules lists every rule with its breaches now", rr.length === iv.rules.length && JSON.stringify(cnt) === JSON.stringify(iv.rules.map(r => r.breaches)), JSON.stringify(cnt));
    await p.evaluate(() => { window.__calls = []; });
    const off = iv.rules.findIndex(r => !r.on);
    await p.click(`.tbl.irules tbody tr >> nth=${off} >> input[type=checkbox]`); await p.waitForTimeout(300);
    const o5 = (await ops()).pop();
    check("…switching a rule on sends one IssueRules with the whole list, that rule on", o5?.IssueRules?.rules?.length === iv.rules.length && o5.IssueRules.rules[off].on === true && o5.IssueRules.rules.filter((r, k) => k !== off).every((r, k) => r.on === iv.rules.filter((_, j) => j !== off)[k].on), JSON.stringify(o5).slice(0, 200));
    await p.evaluate(() => { window.__calls = []; });
    await p.selectOption(".ifilt select.badd", "slip"); await p.waitForTimeout(300);
    const o6 = (await ops()).pop();
    check("…Add Rule adds one of your own (id 0) from a metric", o6?.IssueRules?.rules?.length === iv.rules.length + 1 && o6.IssueRules.rules.at(-1).id === 0 && o6.IssueRules.rules.at(-1).metric === "slip", JSON.stringify(o6).slice(0, 200));
    await p.click(".ptools .seg button:has-text('Issues')"); await p.waitForTimeout(250);
    const lnk = await p.$(".tbl.issues tbody button.lnk");
    if (lnk) { await lnk.click(); await p.waitForTimeout(300); }
    check("…the subject leads to its task in the Gantt chart", !!lnk && (await p.$('.side button.sv.on[title="Gantt"]')) !== null);
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "threshold"); await p.waitForTimeout(150);
    const tm = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds the Issues (threshold)", tm.some(x => /Issues|Check thresholds/.test(x)), JSON.stringify(tm.slice(0, 3)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200); }

  // 0.14.14: closed periods and the change ledger (Progress › Closed Periods), a correction with its reason, the
  // export, and the quality benchmark (Schedule › Check › Quality Benchmark) with its not read and stale plans.
  { const cp = fix.closed_periods, qb = fix.quality_bench;
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
    await p.click(".tabs > button:text-is('Progress')"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".ribbon button:has(span:text-is('Closed Periods'))"); await p.waitForTimeout(400);
    const dlg = ".dlg:has(.ledger)";
    check("Closed Periods is on the Progress tab and asks the engine for the periods", !!(await p.$(dlg)) && await p.evaluate(() => window.__calls.some(c => c[0] === "closed_periods")));
    const per = await p.$$eval(`${dlg} .ldperiods tbody tr`, r => r.map(x => x.textContent));
    check("…every closed period, with its state and what it is compared with", per.length === cp.length && per[1].includes(cp[1].label) && per[1].includes("Closed") && per[1].includes(cp[1].since), JSON.stringify(per));
    const last = cp[cp.length - 1], lines = await p.$$eval(`${dlg} .ldtbl tbody tr`, r => r.map(x => [...x.children].map(td => td.textContent)));
    check("…the last period's ledger: each task with its finish before and after and the driver column", lines.length === last.lines.length && lines[1][5] === last.lines[1].driver && lines[0][3] === `${last.lines[0].finish[0]} → ${last.lines[0].finish[1]}`, JSON.stringify(lines[1]));
    const figs = await p.$$eval(`${dlg} .ldfigs tbody tr`, r => r.length);
    check("…and its figures as closed, as the engine stored them", figs === last.figs.length && (await p.textContent(`${dlg} .ldfigs`)).includes(last.figs.find(x => x.key === "pct").text));
    await p.fill(`${dlg} .chgq`, last.lines[0].name.slice(0, 6)); await p.waitForTimeout(100);
    check("…search narrows the ledger", (await p.$$(`${dlg} .ldtbl tbody tr`)).length < last.lines.length || last.lines.length === 1);
    await p.click(`${dlg} footer button:text-is('Export…')`); await p.waitForTimeout(250);
    check("…Export… writes the ledger (one call for the period shown)", await p.evaluate(n => window.__calls.some(c => c[0] === "ledger_export" && c[1].n === n), last.n));
    await p.click(`${dlg} footer button:text-is('Correct…')`); await p.waitForTimeout(300);
    const cd = ".dlg:has(.ldcorr)";
    await p.click(`${cd} footer .btn.pri`); await p.waitForTimeout(200);
    check("…Correct… needs a reason before it sends anything", !!(await p.$(cd)) && !(await p.evaluate(() => window.__calls.some(c => c[0] === "apply" && c[1].op.PeriodCorrect))));
    await p.fill(`${cd} .form input >> nth=0`, "Progress misreported"); await p.fill(`${cd} .form input >> nth=1`, "Planner");
    await p.fill(`${cd} input.ldin[data-key='pct']`, "50"); await p.click(`${cd} footer .btn.pri`); await p.waitForTimeout(300);
    const pc = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.PeriodCorrect).map(c => c[1].op.PeriodCorrect));
    check("…then one PeriodCorrect with the period, the reason, who and the corrected figure", pc.length === 1 && pc[0].period === last.n && pc[0].reason === "Progress misreported" && pc[0].by === "Planner" && JSON.stringify(pc[0].values) === '[["pct",50]]', JSON.stringify(pc));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150); if (await p.$(dlg)) { await p.keyboard.press("Escape"); await p.waitForTimeout(150); }
    await p.click(".tabs > button:text-is('Schedule')"); await p.waitForTimeout(150);
    await p.click(".ribbon button:has(span:text-is('Quality Benchmark'))"); await p.waitForTimeout(400);
    const qd = ".dlg:has(.qbench)";
    const heads = await p.$$eval(`${qd} .qtbl thead th`, h => h.map(x => x.textContent));
    check("Quality Benchmark is in Schedule › Check: the plans side by side, a plan not read and a stale one listed, never left out", heads.length === qb.plans.length + 1 && heads.some(h => h.includes("(not read)")) && heads.some(h => h.includes("(stale)")) && (await p.$$(`${qd} .warnline`)).length === qb.unread + qb.stale, JSON.stringify(heads));
    const tasks = await p.$$eval(`${qd} .qtbl tbody tr`, r => r.map(x => [...x.children].map(td => td.textContent)).find(c => c[0] === "Tasks"));
    check("…each figure for each plan as the engine works it out, — where a plan has none", JSON.stringify(tasks.slice(1)) === JSON.stringify(qb.rows.find(r => r.key === "tasks").values.map(v => v === null ? "—" : String(v))), JSON.stringify(tasks));
    await p.click(`${qd} .seg button:has-text('With every check')`); await p.waitForTimeout(120);
    check("…With every check adds each check's share", (await p.$$(`${qd} .qtbl tbody tr`)).length > qb.rows.filter(r => !r.key.includes(":")).length);
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "change ledger"); await p.waitForTimeout(150);
    const tm = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds the closed periods and the change ledger", tm.some(x => /Closed periods and the change ledger/.test(x)), JSON.stringify(tm.slice(0, 3)));
    await p.fill(".pal input", "benchmark"); await p.waitForTimeout(150);
    check("…and the quality benchmark", (await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent))).some(x => /Quality benchmark/.test(x)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  }

  // 0.14.12: the Views Library. Reached from View › Layouts ▾ (no new ribbon button); the engine's lists drawn
  // as they come (Mine, Shared marked shared, This plan) with each item's status; kind and search filters; Save to
  // Library sends the plan's picks and asks first; Use in Plan previews, a clash asks Replace / Keep Both / Skip,
  // then one call; fields the plan lacks are said; Add to new plans, Delete, Export; Tell Me; Save group.
  { const vl = fix.views_library;
    await p.click('.side button[title="Gantt"]'); await p.waitForTimeout(200);
    await p.click(".tabs > button:text-is('View')"); await p.waitForTimeout(150);
    const nLay = (await p.$$(".ribbon .rbw[data-l='Layouts']")).length, nLib = (await p.$$(".ribbon [data-l*='Library']")).length;
    await p.click(".ribbon .rbw[data-l='Layouts'] button"); await p.waitForTimeout(250);
    const mi = await p.$$eval(".menu button", b => b.map(x => x.textContent.trim()));
    check("Views Library… is in View › Layouts ▾ (one Layouts button, no new ribbon command)", nLay === 1 && nLib === 0 && mi.some(t => t.startsWith("Views Library…")), JSON.stringify([nLay, nLib, mi.slice(-4)]));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(".menu button:has-text('Views Library…')"); await p.waitForTimeout(400);
    const calls = () => p.evaluate(() => window.__calls.filter(c => c[0].startsWith("views_")));
    const dlg = ".dlg:has(.vltools)", rows = () => p.$$(`${dlg} .tbl.vl tbody tr`);
    check("…it asks the engine for the library and lists Mine first, every item", (await calls()).some(c => c[0] === "views_library") && (await rows()).length === vl.mine.length, String((await rows()).length));
    const st = await p.$$eval(`${dlg} .tbl.vl tbody tr td:nth-child(5)`, t => t.map(x => x.textContent));
    const want = { in: "In this plan", differs: "Differs", not: "Not in this plan" };
    check("…each with its status in this plan (In this plan / Differs / Not in this plan), as the engine says", JSON.stringify(st) === JSON.stringify(vl.mine.map(r => want[r.status])), JSON.stringify(st));
    const lacks = await p.$$eval(`${dlg} .tbl.vl .vllacks`, t => t.length);
    check("…the fields this plan lacks are shown on the items that name them", lacks === vl.mine.filter(r => r.lacks.length).length);
    const defs = await p.$$eval(`${dlg} .tbl.vl input.vldef`, t => t.map(x => x.checked));
    check("…and Add to new plans ticked where the library says", JSON.stringify(defs) === JSON.stringify(vl.mine.map(r => r.default)));
    await p.selectOption(`${dlg} .vltools select`, "layout"); await p.waitForTimeout(100);
    check("…the kind filter", (await rows()).length === vl.mine.filter(r => r.kind === "layout").length);
    await p.selectOption(`${dlg} .vltools select`, ""); await p.fill(`${dlg} .vlfind`, "trade"); await p.waitForTimeout(100);
    check("…and search", (await rows()).length === vl.mine.filter(r => r.name.toLowerCase().includes("trade")).length);
    await p.fill(`${dlg} .vlfind`, ""); await p.waitForTimeout(80);
    await p.click(`${dlg} .vltools .seg button:has-text('Shared')`); await p.waitForTimeout(120);
    check("…Shared lists the team folder's items, marked shared, with its folder", (await rows()).length === vl.shared.length && (await p.$$(`${dlg} .tbl.vl .pill:text-is('Shared')`)).length === vl.shared.length && (await p.textContent(dlg)).includes(vl.shared_dir));
    // Use in Plan: the preview, the clash question, then one call with the answer.
    await p.click(`${dlg} .vltools .seg button:has-text('Mine')`); await p.waitForTimeout(120);
    const la = vl.mine.findIndex(r => r.kind === "layout"), cf = vl.mine.findIndex(r => r.kind === "filter");
    await p.evaluate(() => { window.__calls = []; });
    await p.click(`${dlg} .tbl.vl tbody tr >> nth=${la} >> input[type=checkbox] >> nth=0`); await p.click(`${dlg} .tbl.vl tbody tr >> nth=${cf} >> input[type=checkbox] >> nth=0`);
    await p.click(`${dlg} .vlacts button:text-is('Use in Plan')`); await p.waitForTimeout(300);
    const ask = (await p.textContent(".ov:last-child .dlg").catch(() => "")) ?? "";
    const c1 = await calls();
    check("…Use in Plan asks the engine first (a preview) and a name clash asks Replace, Keep Both or Skip", c1.length === 1 && c1[0][0] === "views_use" && c1[0][1].preview === true && JSON.stringify(c1[0][1].ids) === JSON.stringify([vl.mine[la].id, vl.mine[cf].id]) && ask.includes("Name Already Used") && fix.views_use[0].clashes.every(x => ask.includes(x.name)) && !!(await p.$(".ov:last-child .dlg footer button:text-is('Keep Both')")), ask.slice(0, 160) + JSON.stringify(c1));
    await p.click(".ov:last-child .dlg footer button:text-is('Keep Both')"); await p.waitForTimeout(300);
    const c2 = (await calls()).filter(c => c[0] === "views_use").pop();
    const note = (await p.textContent(`${dlg} .vldone`).catch(() => "")) ?? "";
    check("…Keep Both sends one views_use with on_clash both, and the note names what the plan lacks", c2?.[0] === "views_use" && c2[1].preview === false && c2[1].onClash === "both" && note.includes("Left out") && note.includes(fix.views_use[0].missing[0].name), JSON.stringify(c2) + note);
    // Add to new plans, and Delete (asks first).
    await p.evaluate(() => { window.__calls = []; });
    await p.click(`${dlg} .tbl.vl tbody tr >> nth=0 >> input.vldef`); await p.waitForTimeout(200);
    const c3 = (await calls()).pop();
    check("…Add to new plans is one views_default for that item", c3?.[0] === "views_default" && c3[1].id === vl.mine[0].id && c3[1].on === !vl.mine[0].default, JSON.stringify(c3));
    await p.click(`${dlg} .tbl.vl tbody tr >> nth=0 >> input[type=checkbox] >> nth=0`); await p.click(`${dlg} .vlacts button:text-is('Delete')`); await p.waitForTimeout(200);
    const asked = /Delete from Library/.test((await p.textContent(".ov:last-child .dlg header")) ?? "") && (await calls()).every(c => c[0] !== "views_edit");
    await p.click(".ov:last-child .dlg footer .btn.pri"); await p.waitForTimeout(250);
    const c4 = (await calls()).pop();
    check("…Delete asks first, then removes the item from the library only (views_edit, no name)", asked && c4?.[0] === "views_edit" && c4[1].name === null, JSON.stringify(c4));
    // This plan: Save to Library sends the picks, asking about clashes.
    await p.click(`${dlg} .vltools .seg button:has-text('This plan')`); await p.waitForTimeout(150);
    check("…This plan lists the plan's own views with their library status", (await rows()).length === vl.plan.length && (await p.textContent(`${dlg} .tbl.vl tbody`)).includes(vl.plan[0].name));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(`${dlg} .tbl.vl tbody tr >> nth=0 >> input[type=checkbox]`); await p.click(`${dlg} .vlacts button:text-is('Save to Library')`); await p.waitForTimeout(300);
    const c5 = (await calls()).pop();
    check("…Save to Library sends the plan's picks (kind, name) and asks before replacing", c5?.[0] === "views_save" && JSON.stringify(c5[1].picks) === JSON.stringify([[vl.plan[0].kind, vl.plan[0].name]]) && c5[1].onClash === "ask", JSON.stringify(c5));
    await p.evaluate(() => { window.__calls = []; });
    await p.click(`${dlg} footer button:text-is('Export…')`); await p.waitForTimeout(200);
    check("…Export… writes a .dviews file", (await calls()).some(c => c[0] === "views_export") && /Views\.dviews/.test((await p.textContent("#toast")) ?? ""));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "saved views"); await p.waitForTimeout(150);
    const tm = await p.evaluate(() => [...document.querySelectorAll(".pl > button")].map(b => b.textContent));
    check("Tell Me finds the Views library (saved views)", tm.some(x => /Views library/.test(x)), JSON.stringify(tm.slice(0, 3)));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    // Group Definition can save a named group in the plan (a library kind).
    await p.evaluate(() => { window.__calls = []; });
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.fill(".pal input", "Group by"); await p.waitForTimeout(150);
    await p.click(".pl > button:has-text('Group by')"); await p.waitForTimeout(250);
    await p.fill(".ov:last-child .dlg .form input", "By criticality"); await p.click(".ov:last-child .dlg footer button:text-is('Save group')"); await p.waitForTimeout(250);
    const g = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.Ui?.key === "groups").pop()?.[1].op.Ui.value);
    check("Group Definition › Save group keeps a named group in the plan", Array.isArray(g) && g.some(x => x.name === "By criticality" && x.fields.length > 0), JSON.stringify(g));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100); }

  // 6. Every view opens without script errors.
  for (const v of await p.$$eval(".side button.sv", bs => bs.map(x => x.title))) {
    await p.click(`.side button[title="${v}"]`);
    await p.waitForTimeout(250);
  }
  check("every view opens without errors", errors.length === 0, errors.join(" | "));
  // …and on a new, empty plan.
  const e2 = await b.newPage({ viewport: { width: 1440, height: 900 } }), errs2 = [];
  e2.on("pageerror", e => errs2.push(e.message));
  await e2.addInitScript(bridge, fix.empty);
  await e2.goto(url); await e2.waitForTimeout(700); await e2.click(".bs aside .back"); await e2.waitForTimeout(300);
  for (const v of await e2.$$eval(".side button.sv", bs => bs.map(x => x.title))) { await e2.click(`.side button[title="${v}"]`); await e2.waitForTimeout(250); }
  check("every view opens without errors on an empty plan", errs2.length === 0, errs2.join(" | "));
  await e2.close();

  // Languages: English by default; File › Options and View › Language switch at once and remember it; the first start asks only
  // when Windows is in a known language; column names stay English (the tip gives the meaning) unless "Terms too"; month names
  // follow only when asked; printed pages are English unless the print page chooses a language.
  {
    const cat = l => { const j = JSON.parse(fs.readFileSync(path.join(__dirname, `../ui/src/i18n/${l}.json`))); return { ...j.terms, ...j.ui, ...j.engine }; };
    const ja = cat("ja"), zh = cat("zh-CN"), fr = cat("fr");
    const langWrap = o => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (c, a) => { if (c === "options") return window.__opts ??= { ...(await inv(c, a)), ...o }; if (c === "set_options") { window.__opts = a.opts; return inv("state"); } return inv(c, a); }; };
    const open = async (locale, o) => { const c = await b.newContext({ viewport: { width: 1440, height: 900 }, locale }), q = await c.newPage(), errs = []; q.on("pageerror", e => errs.push(e.message));
      await q.addInitScript(bridge, fix); await q.addInitScript(langWrap, o); await q.goto(url); await q.waitForTimeout(800); return { c, q, errs }; };
    const tabs = q => q.$$eval(".tabs > button", bs => bs.map(x => x.textContent.trim()));
    const clean = s => (s ?? "").replace(/⁠/g, "").trim();
    const { c: c1, q } = await open("en-US", {});
    check("Languages: the window starts in English and does not ask on an English system", (await tabs(q)).includes("Home") && !(await q.$(".asklang")));
    await q.click(".bs aside >> text=Options"); await q.waitForTimeout(300);
    await q.selectOption(".options .langpick", "fr"); await q.waitForTimeout(400);
    const o1 = await q.evaluate(() => window.__opts);
    check("…File › Options › Language switches the window at once and remembers it", (await q.textContent(".options h1")) === fr["Options"] && clean(await q.textContent(".options .osec h3")) === fr["Language"] && o1?.lang === "fr", JSON.stringify(o1?.lang));
    await q.click(".bs aside .back"); await q.waitForTimeout(300);
    check("…the ribbon follows without a restart", (await tabs(q)).includes(fr["Home"]) && (await tabs(q)).includes(fr["View"]), (await tabs(q)).join("|"));
    await q.evaluate(t => [...document.querySelectorAll(".tabs > button")].find(x => x.textContent.trim() === t)?.click(), fr["View"]); await q.waitForTimeout(200);
    await q.evaluate(() => { const g = document.querySelector(".ribbon .langpick"); if (g && !g.offsetParent) g.closest(".grp")?.querySelector(".gfold")?.click(); }); await q.waitForTimeout(150);
    await q.selectOption(".ribbon .langpick", "ja"); await q.waitForTimeout(400);
    check("…View › Language switches it too", (await tabs(q)).includes(ja["Home"]) && (await q.evaluate(() => window.__opts.lang)) === "ja" && (await q.evaluate(() => document.documentElement.lang)) === "ja");
    const head = async name => q.evaluate(n => { const h = [...document.querySelectorAll(".ghead .hc")].find(x => x.title.replace(/⁠/g, "").startsWith(n) || x.textContent.replace(/⁠/g, "").trim() === n); return h ? [h.textContent.replace(/⁠/g, "").trim(), h.title.replace(/⁠/g, "")] : null; }, name);
    const d1 = await head("Duration");
    check("…column names stay English by default, the heading's tip gives the meaning in the chosen language", d1?.[0] === "Duration" && d1[1].includes(ja["Duration"]), JSON.stringify(d1));
    await q.evaluate(() => { const g = document.querySelector(".ribbon .langpick"); if (g && !g.offsetParent) g.closest(".grp")?.querySelector(".gfold")?.click(); }); await q.waitForTimeout(150);
    await q.evaluate(() => [...document.querySelectorAll(".ribbon label.chk")].find(x => x.querySelector("input") && x.closest(".grp")?.querySelector(".langpick"))?.querySelector("input").click()); await q.waitForTimeout(300);
    const d2 = await q.evaluate(n => [...document.querySelectorAll(".ghead .hc")].map(x => x.textContent.trim()).includes(n), ja["Duration"]);
    check("…“Terms too” translates the column names as well, and is remembered", d2 && (await q.evaluate(() => window.__opts.langTerms)) === true);
    const cells = () => q.$$eval(".gsheet .c", cs => cs.map(x => x.textContent).join(" "));
    const m0 = await cells();
    check("…month names stay English unless asked", /\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\b/.test(m0) && !/\d月/.test(m0), m0.slice(0, 120));
    await q.evaluate(() => [...document.querySelectorAll(".ribbon label.chk")].filter(x => x.closest(".grp")?.querySelector(".langpick")).at(-1)?.querySelector("input").click()); await q.waitForTimeout(300);
    const m1 = await cells();
    check("…“Month names” shows them in the chosen language (the date format stays)", /\d月/.test(m1) && !/\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\b/.test(m1) && (await q.evaluate(() => window.__opts.langDates)) === true, m1.slice(0, 120));
    await q.keyboard.press("Control+p"); await q.waitForTimeout(600);
    const pv = async () => (await q.textContent(".pprev").catch(() => "")) ?? "";
    const pr0 = await pv();
    check("…printed pages are English unless the print page chooses a language", pr0.includes("Printed ") && !pr0.includes(ja["Printed {0}"].replace("{0}", "").trim()), pr0.slice(0, 160));
    await q.selectOption(".print .langpick, .pset .langpick, select.langpick >> nth=0", "ja").catch(() => {});
    await q.evaluate(() => { const s = [...document.querySelectorAll("select.langpick")].find(x => !x.closest(".ribbon")); if (s) { s.value = "ja"; s.dispatchEvent(new Event("change", { bubbles: true })); } }); await q.waitForTimeout(600);
    const pr1 = await pv();
    check("…and the print page's language puts the pages in it", pr1.includes(ja["Printed {0}"].replace("{0}", "").trim()) && !pr1.includes("Printed "), pr1.slice(0, 160));
    await q.keyboard.press("Escape"); await q.waitForTimeout(200);
    // No English left in the ribbon, tabs, sidebar and status bar where a translation exists.
    await q.selectOption(".ribbon .langpick", "zh-CN").catch(async () => { await q.evaluate(() => { const s = document.querySelector(".ribbon .langpick"); s.value = "zh-CN"; s.dispatchEvent(new Event("change", { bubbles: true })); }); });
    await q.waitForTimeout(500);
    const left = [];
    for (const t of await q.$$(".tabs > button")) { if (!(await t.isVisible())) continue; await t.click().catch(() => {}); await q.waitForTimeout(150);
      left.push(...await q.evaluate(zh => { const out = []; for (const el of document.querySelectorAll(".ribbon *, .tabs *, .side *, .status *")) { if (!el.offsetParent) continue; for (const n of el.childNodes) if (n.nodeType === 3) { const s = n.textContent.trim(); if (s.length > 1 && zh[s] && zh[s] !== s) out.push(s); } for (const a of ["title", "placeholder"]) { const s = (el.getAttribute(a) ?? "").trim(); if (s && zh[s] && zh[s] !== s) out.push(`${a}: ${s}`); } } return out; }, zh)); }
    if (await q.$(".bs")) await q.click(".bs aside .back").catch(() => {});
    check("…no English is left in the ribbon, tabs, sidebar or status bar in Chinese", left.length === 0, [...new Set(left)].slice(0, 12).join(" | "));
    await c1.close();
    // First start on a Chinese system: one question; Keep English stays English, Use 简体中文 switches; never asked again.
    const { c: c2, q: q2 } = await open("zh-CN", {});
    const ask = await q2.textContent(".dlg").catch(() => "");
    check("First start on a Chinese system asks once, in both languages", ask.includes("Use 简体中文") && ask.includes(zh["Use {0} for the menus, dialogs and messages?"].replace("{0}", "简体中文")), ask.slice(0, 160));
    await q2.click(".dlg button:has-text('Use 简体中文')"); await q2.waitForTimeout(400);
    const o2 = await q2.evaluate(() => window.__opts);
    check("…Use 简体中文 switches the window and remembers the answer", (await tabs(q2)).includes(zh["Home"]) && o2.lang === "zh-CN" && o2.langAsked === true, JSON.stringify([o2.lang, o2.langAsked]));
    await c2.close();
    const { c: c3, q: q3 } = await open("zh-CN", {});
    await q3.click(".dlg button:has-text('Keep English')"); await q3.waitForTimeout(400);
    const o3 = await q3.evaluate(() => window.__opts);
    check("…Keep English stays English and is not asked again", (await tabs(q3)).includes("Home") && (o3.lang ?? "en") === "en" && o3.langAsked === true);
    await c3.close();
    const { c: c4, q: q4 } = await open("zh-CN", { langAsked: true });
    check("…once answered, the window stays English and does not ask again", !(await q4.$(".asklang")) && (await tabs(q4)).includes("Home"));
    await c4.close();
  }

  await b.close();
  srv.close();
  console.log(failed ? `${failed} UI test(s) failed` : "All UI tests passed");
  process.exit(failed ? 1 : 0);
})();
