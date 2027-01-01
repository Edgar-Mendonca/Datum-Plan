//! Prints engine output for a template as JSON fixtures for the UI tests (tests_ui/run.cjs).
//! `dump guide` prints a plan in progress (baseline, two closed periods, risks, constraints) for
//! the guide's screenshots (tests_ui/guide_shots.cjs); `dump tutorial` the tutorial example
//! (tests_ui/tutorial_fixture.json, for the guide's picture of the tutorial notes).
use datum_core::{doc::{Doc, Op}, fields::Calc, query::Query, *};
use chrono::NaiveDate;

fn guide_plan() -> (Project, NaiveDate) {
    let d = |m, day| NaiveDate::from_ymd_opt(2026, m, day).unwrap();
    let mut doc = Doc::new(templates::build(&templates::TEMPLATES[0], d(11, 2)));
    let f = "%Y-%m-%d";
    let mut op = |o: Op| doc.apply(o, f).unwrap_or_else(|e| panic!("{e}"));
    op(Op::Baseline { uids: vec![], clear: false, n: 0 });
    op(Op::UpdateProject { through: "2026-11-20".into(), reschedule: false });
    op(Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-11-20") });
    op(Op::Snapshot { label: "Week ending 20 Nov".into(), comment: String::new() });
    op(Op::UpdateProject { through: "2026-12-04".into(), reschedule: false });
    op(Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-12-04") });
    let uid = |name: &str, p: &Project| p.tasks.iter().find(|t| t.name.contains(name)).map(|t| t.uid).unwrap_or(1);
    // The 3D CAD model is running late: less done than planned (the second period's ledger shows what it moved).
    let cad = uid("3D CAD", &doc.p);
    doc.apply(Op::Set { uid: cad, field: "pct".into(), value: "45".into() }, f).unwrap_or_else(|e| panic!("{e}"));
    doc.apply(Op::Snapshot { label: "Week ending 4 Dec".into(), comment: String::new() }, f).unwrap_or_else(|e| panic!("{e}"));
    let (parts, tests) = (uid("Parts lead", &doc.p), uid("Environmental", &doc.p));
    for o in [
        Op::Risk { id: 0, risk: Some(Risk { name: "Supplier delivers parts late".into(), cause: "Single supplier".into(), prob: 3, impact: 4, owner: "Buyer".into(), response: "Qualify a second supplier".into(), status: "Open".into(), tasks: vec![parts], kind: "Threat".into(), days: 10.0, ..Default::default() }) },
        Op::Risk { id: 0, risk: Some(Risk { name: "Test lab not available".into(), cause: "Shared lab".into(), prob: 2, impact: 3, owner: "Test lead".into(), response: "Book the lab now".into(), status: "Open".into(), tasks: vec![tests], kind: "Threat".into(), days: 5.0, ..Default::default() }) },
        Op::Log { id: 0, item: Some(LogItem { uid: uid("Calculations", &doc.p), kind: "Drawing or information".into(), text: "Load cases from the client".into(), owner: "Client".into(), need: Some(d(12, 3)), status: "Open".into(), ..Default::default() }) },
        Op::Log { id: 0, item: Some(LogItem { uid: uid("Drawings", &doc.p), kind: "Labour".into(), text: "Second CAD designer".into(), owner: "Engineering manager".into(), need: Some(d(12, 9)), status: "Open".into(), ..Default::default() }) },
    ] { doc.apply(o, f).unwrap_or_else(|e| panic!("{e}")) }
    // Three milestones on the timeline.
    let on: Vec<(u32, bool)> = doc.p.tasks.iter().map(|t| (t.uid, ["Requirements signed off", "Critical design review", "Released to manufacturing"].contains(&t.name.as_str()))).collect();
    for (uid, yes) in on { doc.apply(Op::Set { uid, field: "timeline".into(), value: if yes { "Yes" } else { "No" }.into() }, f).unwrap_or_else(|e| panic!("{e}")) }
    // A weekly report on a sheet: plan numbers by name, a live milestone list and the vendors with their flags.
    let cells = [
        ("A1", "Weekly report"), ("A3", "Project finish"), ("B3", "=ProjectFinish"), ("A4", "Baseline finish"), ("B4", "=BaselineFinish"), ("A5", "% complete"), ("B5", "=PercentComplete"),
        ("A6", "Late tasks"), ("B6", "=COUNTIF(Tasks[Late],TRUE)"), ("A7", "SPI"), ("B7", "=SPI"),
        ("A9", "Milestone"), ("B9", "Finish"), ("C9", "% Complete"), ("A10", "=FILTER(CHOOSECOLS(Tasks,3,8,9),Tasks[Milestone]=TRUE,\"None\")"),
        ("E3", "Vendor"), ("F3", "Country"), ("G3", "Scope"), ("E4", "Northwind Castings"), ("F4", "DE"), ("G4", "Housings"), ("E5", "Pacific Circuits"), ("F5", "TW"), ("G5", "Control boards"),
        ("E6", "Kestrel Test Labs"), ("F6", "GB"), ("G6", "Environmental tests"), ("H3", "Order ($k)"), ("H4", "120"), ("H5", "85"), ("H6", "40"), ("E7", "Total orders"), ("G7", "=COUNTA(G4:G6)"),
    ];
    let mut fmt: Vec<(String, String)> = [("B7", "0.00"), ("F4", "flag"), ("F5", "flag"), ("F6", "flag")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    for r in 10..20 { fmt.push((format!("B{r}"), "date".into())); fmt.push((format!("C{r}"), "0\"%\"".into())); }
    let style = ["A1", "A9", "B9", "C9", "E3", "F3", "G3", "H3"].iter().map(|a| (a.to_string(), "b".to_string())).collect();
    // Where the people come from (flags on dashboards), and two dashboards like the app's templates.
    let res: Vec<u32> = doc.p.resources.iter().map(|r| r.uid).collect();
    for (uid, c) in res.iter().zip(["DE", "IN", "GB", "DE", "CN", "AE", "IN", "US"]) { doc.apply(Op::ResSet { uid: *uid, field: "country".into(), value: c.into() }, f).unwrap_or_else(|e| panic!("{e}")) }
    let tile = |kind: &str, title: &str, w: u8, h: u8, extra: serde_json::Value| { let mut t = serde_json::json!({ "id": title, "kind": kind, "title": title, "w": w, "h": h }); t.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone()); t };
    let dashes = serde_json::json!([
        { "name": "Client dashboard", "tiles": [
            tile("number", "Actual progress", 3, 1, serde_json::json!({ "formula": "=PercentComplete", "sub": "=\"Planned \"&TEXT(PlannedPercent,\"0\")&\"%\"" })),
            tile("number", "Forecast finish", 3, 1, serde_json::json!({ "formula": "=ProjectFinish", "sub": "=IF(BaselineFinish=\"\",\"No baseline yet\",\"Baseline \"&TEXT(BaselineFinish,\"dd-mmm-yy\"))" })),
            tile("number", "SPI", 3, 1, serde_json::json!({ "formula": "=SPI", "fmt": "0.00", "good": [">=", 1], "sub": "Schedule performance index" })),
            tile("number", "Late tasks", 3, 1, serde_json::json!({ "formula": "=COUNTIF(Tasks[Late],TRUE)", "good": ["<=", 0], "sub": "=\"of \"&TaskCount&\" tasks\"" })),
            tile("chart", "Progress S-curve", 8, 3, serde_json::json!({ "plan": "scurve" })),
            tile("ring", "Complete", 4, 3, serde_json::json!({ "formula": "=PercentComplete", "sub": "=\"Planned \"&TEXT(PlannedPercent,\"0\")&\"%\"" })),
            tile("table", "Milestones", 6, 3, serde_json::json!({ "plan": "milestones" })),
            tile("countries", "Where the team comes from", 6, 3, serde_json::json!({ "formula": "=Resources[Country]" })),
        ] },
        { "name": "Project controls", "tiles": CONTROLS.iter().zip(CONTROL_TITLES).map(|(k, n)| tile("chart", n, if matches!(*k, "lookstrip" | "heat" | "perf") { 12 } else { 6 }, 3, serde_json::json!({ "plan": k }))).collect::<Vec<_>>() },
        { "name": "Vendors", "tiles": [
            tile("table", "Vendors", 6, 3, serde_json::json!({ "src": "=IFNA(VSTACK({\"Name\",\"Group\",\"Country\"},FILTER(CHOOSECOLS(Resources,1,3,9),Resources[Country]<>\"\",\"None yet\")),\"\")" })),
            tile("chart", "Orders by vendor", 6, 3, serde_json::json!({ "src": "=HSTACK('Weekly report'!E4:E6,'Weekly report'!H4:H6)", "chart": "doughnut" })),
        ] },
    ]);
    doc.apply(Op::Ui { key: "dashboards".into(), value: dashes.clone() }, f).unwrap_or_else(|e| panic!("{e}"));
    doc.p.sheets.push(SheetData { name: "Weekly report".into(), cells: cells.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), fmt: fmt.into_iter().collect(), widths: [(0, 230), (4, 170), (5, 150), (6, 160)].into_iter().collect(), style, ..Default::default() });
    // Timesheet hours for the last three weeks: the planned hours, with a long day of overtime.
    let p = with_hours(doc.p, &[d(11, 18), d(11, 25), d(12, 2)]);
    (with_issues(with_budget(p, d(11, 2)), d(12, 4)), d(12, 4))
}

/// The issues register: owners on some rules, a near-critical rule of the plan's own, a check at the
/// status date, a rule tightened so one issue clears, two issues added by hand (one closed), notes.
fn with_issues(p: Project, on: NaiveDate) -> Project {
    use datum_core::issues::{rules, Issue, Note, Rule};
    let mut doc = Doc::new(p);
    let f = "%Y-%m-%d";
    let mut rs = rules(&doc.p);
    for r in rs.iter_mut() {
        match r.metric.as_str() { "float" | "protected" | "milestone" => r.owner = "Planner".into(), "spi" | "cpi" => r.owner = "Project controls".into(), "eac" | "funding" => r.owner = "Cost engineer".into(), "noprogress" => { r.on = true; r.owner = "Planner".into() } "health" => { r.on = true; r.limit = 101.0 } _ => {} }
    }
    rs.push(Rule { metric: "float".into(), name: "Near-critical float".into(), op: "<".into(), limit: 5.0, severity: "Low".into(), owner: "Planner".into(), on: true, ..Default::default() });
    doc.apply(Op::IssueRules { rules: rs.clone() }, f).unwrap_or_else(|e| panic!("{e}"));
    doc.apply(Op::IssueCheck { on: Some(on - chrono::Days::new(7)) }, f).unwrap_or_else(|e| panic!("{e}"));
    let mut rs = rules(&doc.p);
    if let Some(r) = rs.iter_mut().find(|r| r.metric == "health") { r.limit = 1.0 }
    doc.apply(Op::IssueRules { rules: rs }, f).unwrap_or_else(|e| panic!("{e}"));
    doc.apply(Op::IssueCheck { on: Some(on) }, f).unwrap_or_else(|e| panic!("{e}"));
    let t = doc.p.tasks.iter().find(|t| t.level > 0 && t.dur > 0).map_or(0, |t| t.uid);
    for (title, sev, owner, note) in [("Crane access to the site not agreed", "High", "Site manager", "Raised at the site meeting"), ("Client comments on the layout drawings late", "Medium", "Engineering lead", "Two weeks over the review period")] {
        let x = Issue { title: title.into(), severity: sev.into(), owner: owner.into(), subject: format!("t:{t}"), due: Some(on + chrono::Days::new(10)), notes: vec![Note { text: note.into(), by: "Project manager".into(), ..Default::default() }], ..Default::default() };
        doc.apply(Op::IssuePut { issue: x, on: Some(on - chrono::Days::new(3)) }, f).unwrap_or_else(|e| panic!("{e}"));
    }
    let n = doc.p.issues.items.len() as u32;
    doc.apply(Op::IssueStatus { id: n, status: "Closed".into(), by: "Project manager".into(), on: Some(on), note: "Comments received".into() }, f).unwrap_or_else(|e| panic!("{e}"));
    doc.apply(Op::IssueStatus { id: 1, status: "In progress".into(), by: "Planner".into(), on: Some(on), note: "Recovery plan in hand".into() }, f).unwrap_or_else(|e| panic!("{e}"));
    doc.apply(Op::IssueNote { id: 1, text: "Second crew from Monday".into(), by: "Planner".into(), on: Some(on) }, f).unwrap_or_else(|e| panic!("{e}"));
    doc.p
}

/// Books the planned hours of everyone in the weeks holding `weeks`, then makes the last day booked a long one.
fn with_hours(p: Project, weeks: &[NaiveDate]) -> Project {
    let mut doc = Doc::new(p);
    for w in weeks { let _ = doc.apply(Op::HoursFill { what: "planned".into(), res: vec![], tasks: vec![], week: *w }, "%Y-%m-%d"); }
    if let Some(b) = doc.p.hours.rows.iter().max_by_key(|b| b.from + chrono::Duration::days(b.h.len() as i64)).cloned() {
        let day = b.from + chrono::Duration::days(b.h.len() as i64 - 1);
        let _ = doc.apply(Op::Hours { cells: vec![(b.res, b.task, day, 10.5)], add: false }, "%Y-%m-%d");
    }
    doc.p
}

/// A budget on the top-level WBS items (their cost and a little more), contingency and reserve, a
/// change of each status, and two funding sources whose second tranche comes a little late.
fn with_budget(p: Project, from: NaiveDate) -> Project {
    use datum_core::budget::{Account, Change, Fund, Tranche, CONTINGENCY, RESERVE};
    let c = Calc::new(&p, "%Y-%m-%d", from);
    let tops: Vec<usize> = (0..p.tasks.len()).filter(|&i| p.tasks[i].level == 0 && c.s.summary[i]).collect();
    let cost = |i: usize| if c.ev.bac[i] > 0.0 { c.ev.bac[i] } else { c.l.cost[i] };
    let round = |v: f64| (v / 100.0).round() * 100.0;
    let mut set: Vec<Account> = tops.iter().enumerate().map(|(k, &i)| Account { task: p.tasks[i].uid, original: round(cost(i) * [1.04, 0.97, 1.02, 0.95][k % 4]), code: format!("CA-{}", (k + 1) * 100) }).collect();
    let total: f64 = set.iter().map(|a| a.original).sum();
    set.extend([Account { task: CONTINGENCY, original: round(total * 0.06), code: String::new() }, Account { task: RESERVE, original: round(total * 0.03), code: String::new() }]);
    let mut doc = Doc::new(p);
    let f = "%Y-%m-%d";
    doc.apply(Op::BudgetSet { set: set.clone(), remove: vec![] }, f).unwrap_or_else(|e| panic!("{e}"));
    let (a, b) = (set[0].task, set.get(1).filter(|x| x.task < RESERVE).map_or(set[0].task, |x| x.task));
    let day = |n: u64| from + chrono::Days::new(n);
    let ch = |from_: u32, to: u32, amount: f64, title: &str, reason: &str, d: u64| Change { from: from_, to, amount: round(amount), title: title.into(), reason: reason.into(), by: "Project manager".into(), date: Some(day(d)), ..Default::default() };
    for (c0, steps) in [
        (ch(CONTINGENCY, a, total * 0.02, "Extra design review", "Second design review asked by the client", 5), vec![("Submitted", 6), ("Approved", 8)]),
        (ch(0, b, total * 0.04, "Client variation VO-01", "Added scope: a second test bench", 12), vec![("Submitted", 13), ("Approved", 16)]),
        (ch(a, b, total * 0.01, "Move testing budget", "Testing moved to the second phase", 20), vec![("Submitted", 21)]),
        (ch(0, a, total * 0.05, "Spare parts allowance", "Not in the contract", 22), vec![("Submitted", 23), ("Rejected", 24)]),
        (ch(RESERVE, CONTINGENCY, total * 0.01, "Top up contingency", "Risk review", 28), vec![]),
    ] {
        doc.apply(Op::BudgetChange(c0), f).unwrap_or_else(|e| panic!("{e}"));
        let id = doc.p.budget.changes.last().map_or(0, |x| x.id);
        for (st, d) in steps { doc.apply(Op::BudgetStatus { id, status: st.into(), by: if st == "Submitted" { "Project manager" } else { "Sponsor" }.into(), on: Some(day(d)) }, f).unwrap_or_else(|e| panic!("{e}")) }
    }
    let funds = vec![
        Fund { id: 1, name: "Owner equity".into(), tranches: vec![Tranche { from: Some(from), amount: round(total * 0.35) }, Tranche { from: Some(day(60)), amount: round(total * 0.25) }], note: String::new() },
        Fund { id: 2, name: "Bank loan".into(), tranches: vec![Tranche { from: Some(day(100)), amount: round(total * 0.5) }], note: "Drawn on financial close".into() },
    ];
    doc.apply(Op::Funding { funds }, f).unwrap_or_else(|e| panic!("{e}"));
    doc.p
}

/// The project-controls tiles (0.13.5), as dashboards name them.
const CONTROLS: [&str; 12] = ["perf", "crittrend", "mstrend", "variance", "lookstrip", "heat", "capacity", "procstatus", "riskmatrix", "quality", "docstatus", "changes"];
const CONTROL_TITLES: [&str; 12] = ["SPI and CPI trend", "Critical path trend", "Milestone trend", "Variance by phase", "Look-ahead", "Progress by phase and week", "Manpower and capacity", "Procurement status", "Risk matrix", "Schedule quality", "Documents status", "What changed this period"];

/// Every dashboard formula's result by "format\u{1}formula", for the window tests' mocked dash_eval.
fn dash_map(c: &Calc) -> serde_json::Value {
    let mut items: Vec<(String, String)> = vec![];
    for d in c.p.ui.get("dashboards").and_then(|v| v.as_array()).into_iter().flatten() {
        for t in d["tiles"].as_array().into_iter().flatten() {
            let fmt = t["fmt"].as_str().unwrap_or("").to_string();
            for k in ["formula", "sub", "src"] { if let Some(f) = t[k].as_str().filter(|f| f.starts_with('=')) { items.push((f.into(), if k == "formula" { fmt.clone() } else { String::new() })) } }
        }
    }
    let r = sheet::eval(c, &items);
    serde_json::Value::Object(items.iter().zip(r).map(|((f, fmt), v)| (format!("{fmt}\u{1}{f}"), serde_json::to_value(v).unwrap())).collect())
}

/// An empty plan (no tasks) with a sheet and a dashboard of awkward tiles: errors, a deleted
/// sheet, text where a number goes, pies of negatives and zeros, one point, none, a huge range;
/// and a dashboard with no tiles. The window tests open every report on it.
fn empty_plan() -> serde_json::Value {
    let mut p = Project::new("Empty plan", NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
    let cells = [("A1", "Item"), ("B1", "Value"), ("A2", "Up"), ("B2", "5"), ("A3", "Down"), ("B3", "-3"), ("D1", "Zero"), ("E1", "0"), ("D2", "Nil"), ("E2", "0"), ("G1", "Only"), ("H1", "7")];
    p.sheets.push(SheetData { name: "Data".into(), cells: cells.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), ..Default::default() });
    let t = |kind: &str, title: &str, extra: serde_json::Value| { let mut t = serde_json::json!({ "id": title, "kind": kind, "title": title, "w": 4, "h": 2 }); t.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone()); t };
    use serde_json::json as j;
    let mut tiles = vec![
        t("number", "Divided by zero", j!({ "formula": "=1/0" })), t("number", "Deleted sheet", j!({ "formula": "=Gone!A1" })), t("number", "Text", j!({ "formula": "=\"abc\"", "fmt": "money", "good": [">=", 1] })),
        t("ring", "Ring error", j!({ "formula": "=1/0" })), t("ring", "Ring text", j!({ "formula": "=\"abc\"" })),
        t("chart", "Pie of negatives", j!({ "src": "=Data!A2:B3", "chart": "pie" })), t("chart", "Pie of zeros", j!({ "src": "=Data!D1:E2", "chart": "doughnut" })),
        t("chart", "One point", j!({ "src": "=Data!G1:H1", "chart": "line" })), t("chart", "No points", j!({ "src": "=Data!K40:L50" })), t("chart", "Chart of a deleted sheet", j!({ "src": "=Gone!A1:B3" })),
        t("table", "Table of a deleted sheet", j!({ "src": "=Gone!A1:B3" })), t("table", "Huge range", j!({ "src": "=Data!A1:Z5000" })),
        t("countries", "Countries", j!({ "formula": "=Resources[Country]" })), t("text", "Note", j!({ "text": "" })), t("image", "No picture", j!({})),
    ];
    for k in ["scurve", "periodbars", "phases", "costev", "manpower"].into_iter().chain(CONTROLS) { tiles.push(t("chart", &format!("Plan chart {k}"), j!({ "plan": k }))) }
    for k in ["milestones", "late", "critical", "upcoming", "completed"] { tiles.push(t("table", &format!("Plan list {k}"), j!({ "plan": k }))) }
    let many: Vec<_> = (1..=210).map(|k| t("number", &format!("N{k}"), j!({ "formula": format!("={k}") }))).collect();
    p.ui["dashboards"] = j!([{ "name": "Edge cases", "tiles": tiles }, { "name": "Blank", "tiles": [] }, { "name": "Many", "tiles": many }]);
    let c = Calc::new(&p, "%d-%b-%y", NaiveDate::from_ymd_opt(2026, 11, 6).unwrap());
    let q = Query { cols: p.columns.iter().filter(|c| c.1 > 0).map(|c| c.0.clone()).collect(), ..Query::default() };
    let mut proj = serde_json::to_value(&p).unwrap();
    proj.as_object_mut().unwrap().remove("tasks");
    j!({
        "state": { "tabs": [{ "name": p.name, "path": null, "dirty": false, "moved": 0, "role": "", "group": -1, "level": 0, "project": "" }], "tab": 0, "project": proj, "summary": c.summary(), "path": null, "dirty": false, "undo": false, "redo": false, "clip": 0, "rev": 1 },
        "query": c.grid(&q), "query:timeline": c.grid(&q), "query:tracking": c.grid(&q), "scurve": report::scurve(&c, "week", "duration", None), "period_report": report::period_report(&c, "week", None),
        "periods": report::period_ends(&c, "week"), "curve": report::curve(&c, "week"), "usage": report::usage(&c, "resource", "work", "week"), "usage:group": report::usage(&c, "group", "work", "week"),
        "manpower": progress::manpower(&c, "week"), "earned_schedule": progress::earned_schedule(&c), "lookahead": progress::lookahead(&c, 3), "risk_run": null, "perf_trend": controls::perf_trend(&c), "dash_figures": controls::dash_figures(&c, "week"), "period_delta": controls::period_delta(&c), "wbs_variance": controls::wbs_variance(&c, 1), "progress_heat": controls::progress_heat(&c, "week", 1, 8), "level_preview": level::preview(&p, &[]).ok(),
        "sheet_view": sheet::sheet_view(&c, 0), "dash_map": dash_map(&c), "network": network::layout(&c, &[]), "wbs_map": datum_core::wbsmap::map(&c, &Default::default()), "pack_catalogue": datum_core::pack::catalogue(), "pack_build": datum_core::pack::build(&c, &datum_core::pack::from_template("monthly", "Monthly progress report")), "pack_export": ["C:/Plans/Plan - Monthly progress report.pptx"], "pack_request": "In Datum Plan, draft the narrative box.", "link_targets": [], "link_go": [], "subplan_rows": [], "link_users": [], "link_states": [], "query_subs": c.grid(&q),
        "resources": c.res_grid(&["name", "kind", "label", "initials", "group", "max", "rate", "ovt", "per_use", "cal", "code", "country", "email", "work", "cost"].map(String::from)),
    })
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    let tday = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
    let (p, today) = if arg == "guide" { guide_plan() } else if arg == "tutorial" { (tutorial::tutorial(tday), tday) } else {
        let t = &templates::TEMPLATES[2];
        let mut p = templates::build(t, NaiveDate::from_ymd_opt(2026, 10, 26).unwrap());
        // A vendor list on a sheet: flags, a total and a live count from the plan.
        let cells = [("A1", "Vendor"), ("B1", "Country"), ("C1", "Order"), ("A2", "Steel Co"), ("B2", "DE"), ("C2", "1200"), ("A3", "Pipe Works"), ("B3", "cn"), ("C3", "800"), ("C4", "=SUM(C2:C3)"), ("E1", "=ROWS(Tasks)")];
        let fmt = [("B2", "flag"), ("B3", "flag")];
        p.sheets.push(SheetData { name: "Vendors".into(), cells: cells.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), fmt: fmt.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), ..Default::default() });
        let p = with_hours(p, &[NaiveDate::from_ymd_opt(2026, 10, 28).unwrap()]);
        let p = with_budget(p, NaiveDate::from_ymd_opt(2026, 10, 26).unwrap());
        (with_issues(p, NaiveDate::from_ymd_opt(2026, 11, 13).unwrap()), NaiveDate::from_ymd_opt(2026, 10, 24).unwrap())
    };
    let v = fixture(&p, today, arg == "guide" || arg == "tutorial");
    println!("{v}");
}

/// Optimise Resources for the guide: a crew of three fitters and one inspector shared by a pump package,
/// in ID order for levelling, so the search finishes sooner than Level All and a lower peak costs days.
fn optimise_demo(start: NaiveDate) -> Project {
    let mut p = Project::new("Pump package", start);
    p.opts.level_order = LevelOrder::IdOnly;
    p.resources.push(Resource { uid: 1, name: "Fitters".into(), kind: ResKind::Work, max: 3.0, ..Default::default() });
    p.resources.push(Resource { uid: 2, name: "Inspector".into(), kind: ResKind::Work, max: 1.0, ..Default::default() });
    // Name, days, (resource, units), predecessors (row numbers).
    type Row<'a> = (&'a str, i64, &'a [(u32, f64)], &'a [usize]);
    let rows: [Row; 9] = [
        ("Install pipe rack", 5, &[(1, 2.0)], &[]), ("Set pumps on foundations", 2, &[(1, 2.0)], &[]), ("Align and grout pumps", 12, &[], &[2]),
        ("Cable trays", 14, &[(1, 1.0)], &[]), ("Hydrotest preparation", 3, &[(1, 1.0)], &[1]), ("Hydrotest", 2, &[(1, 1.0), (2, 1.0)], &[5]),
        ("Inspect pump alignment", 1, &[(2, 1.0)], &[3]), ("Insulation", 4, &[(1, 2.0)], &[6]), ("Mechanical completion", 0, &[], &[4, 7, 8]),
    ];
    for (name, days, res, preds) in rows {
        let mut t = p.new_task(name, 0, days * 480);
        t.res = res.iter().map(|&(r, u)| Assign { res: r, units: u, ..Default::default() }).collect();
        t.preds = preds.iter().map(|&k| Link { pred: k as u32, kind: LinkType::FS, lag: 0, pct: false, elapsed: false }).collect();
        p.tasks.push(t);
    }
    p.normalize();
    p
}

/// The line of balance for the guide and the UI tests: a building of six levels (450 m² each) and three
/// trades coded by Trade. Framing (3 days a level) sets the pace; services (2 days) follow framing level
/// by level; drywall (1 day) starts two days after services on level 1 and then goes up on its own, so it
/// catches up with services on level 3 and passes it on level 4. A baseline, then framing on level 3 takes a day longer,
/// and progress to the status date (Wed 11 Nov).
fn lob_demo(start: NaiveDate) -> Project {
    let f = "%Y-%m-%d";
    let mut doc = Doc::new(Project::new("Residential block", start));
    let op = |d: &mut Doc, o: Op| d.apply(o, f).unwrap_or_else(|e| panic!("{e}"));
    op(&mut doc, Op::LocPut { loc: lob::Location { name: "Block A".into(), ..Default::default() } });
    for n in 1..=6 { op(&mut doc, Op::LocPut { loc: lob::Location { name: format!("Level {n}"), parent: 1, qty: 450.0, unit: "m²".into(), ..Default::default() } }) }
    let vals = [("Framing", "#0B5CAD"), ("Services", "#E08A1E"), ("Drywall", "#2E8B57")].iter().map(|(v, c)| CodeValue { value: v.to_string(), color: c.to_string(), ..Default::default() }).collect();
    op(&mut doc, Op::CodeDef { old: None, def: Some(CodeDef { name: "Trade".into(), values: vals, ..Default::default() }) });
    // Rows: trade, days a level, predecessors of level n (1-based rows: framing 1–6, services 7–12, drywall 13–18).
    let mut at = 0;
    for (trade, days) in [("Framing", 3), ("Services", 2), ("Drywall", 1)] {
        op(&mut doc, Op::Insert { at, name: trade.into(), ms: false });
        for n in 1..=6 {
            op(&mut doc, Op::Insert { at: at + n, name: format!("{trade} – Level {n}"), ms: false });
        }
        let kids: Vec<u32> = doc.p.tasks[at + 1..at + 7].iter().map(|t| t.uid).collect();
        op(&mut doc, Op::Indent { uids: kids.clone() });
        for (k, uid) in kids.iter().enumerate() {
            let n = k + 1;
            let row = |r: usize| r.to_string();
            // Framing rows 2–7, services 9–14, drywall 16–21 (each trade's summary first).
            let preds = match trade {
                "Framing" => if n == 1 { String::new() } else { row(at + n) },
                "Services" => if n == 1 { "2FS+1d".into() } else { format!("{}, {}", row(at + n), row(1 + n)) },
                _ => if n == 1 { "9FS+2d".into() } else { row(at + n) },
            };
            for (fd, v) in [("dur", format!("{days}d")), ("preds", preds), ("code:Trade", trade.to_string())] { if !v.is_empty() { op(&mut doc, Op::Set { uid: *uid, field: fd.into(), value: v }) } }
            op(&mut doc, Op::LocAssign { uids: vec![*uid], loc: n as u32 + 1 });
        }
        at += 7;
    }
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 });
    let uid = |d: &Doc, name: &str| d.p.tasks.iter().find(|t| t.name == name).map(|t| t.uid).unwrap_or(0);
    let f3 = uid(&doc, "Framing – Level 3");
    op(&mut doc, Op::Set { uid: f3, field: "dur".into(), value: "4d".into() });
    for (name, pct) in [("Framing – Level 1", "100"), ("Framing – Level 2", "100"), ("Framing – Level 3", "50"), ("Services – Level 1", "100"), ("Services – Level 2", "50")] { let u = uid(&doc, name); op(&mut doc, Op::Set { uid: u, field: "pct".into(), value: pct.into() }) }
    op(&mut doc, Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-11-11") });
    op(&mut doc, Op::LocOpts { opts: lob::Opts { buffer_days: 1.0, ..Default::default() } });
    // A takt train for the two levels above, not generated yet (the Takt Planner's picture).
    for n in 7..=8 { op(&mut doc, Op::LocPut { loc: lob::Location { name: format!("Level {n}"), parent: 1, qty: 450.0, unit: "m²".into(), ..Default::default() } }) }
    doc.p.locations.trains.push(takt::Train { id: 1, name: "Levels 7–8 fit-out".into(), zones: vec![8, 9], takt: 3.0, start: Some(NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()),
        wagons: [("Framing", 1, 0, 4.0, "Carpenters"), ("Services", 1, 1, 2.0, "Electricians"), ("Drywall", 1, 0, 3.0, "Dryliners"), ("Paint", 1, 0, 2.0, "Painters")].iter().enumerate().map(|(k, &(n, t, b, c, r))| takt::Wagon { id: k as u32 + 1, name: n.into(), takts: t, buffer: b, crew: c, res: r.into() }).collect() });
    doc.p
}

/// File › Home: the template cards and recent plans (the linked example) as the shell gives them.
fn home_cards(today: NaiveDate) -> (serde_json::Value, serde_json::Value) {
    let mini = |p: &Project, c: &Calc, n: usize| -> Vec<(u8, f64, f64)> {
        let (s0, f0) = (c.s.start as f64 / 1440.0, c.s.finish as f64 / 1440.0);
        let span = (f0 - s0).max(1.0);
        (0..p.tasks.len()).filter(|&i| !c.s.off[i]).take(n).map(|i| (if c.s.summary[i] { 1 } else if p.tasks[i].dur == 0 { 2 } else { 0 }, (c.s.es[i] as f64 / 1440.0 - s0) / span, (c.s.ef[i] as f64 / 1440.0 - s0) / span)).collect()
    };
    let tpls = templates::TEMPLATES.iter().map(|t| {
        let p = templates::build(t, today);
        let c = Calc::new(&p, "%d-%b-%y", today);
        serde_json::json!({ "id": t.id, "name": t.name, "desc": t.desc, "color": t.color, "tasks": (0..p.tasks.len()).filter(|&i| !c.s.summary[i]).count(), "days": ((c.s.finish - c.s.start) as f64 / 1440.0).ceil(), "bars": mini(&p, &c, usize::MAX) })
    }).collect::<Vec<_>>();
    const PCTS: [f64; 4] = [38.0, 72.0, 45.0, 12.0];
    let start = today - chrono::Days::new(40);
    let recent = templates::linked_example(start).into_iter().enumerate().map(|(k, (f, mut p))| {
        if k == 0 { p.subplans = vec![SubPlan { file: "Engineering.dplan".into(), name: "Engineering".into(), level: 0 }] } else { p.master = "Main schedule.dplan".into() }
        let c = Calc::new(&p, "%d-%b-%y", today);
        let sm = c.summary();
        serde_json::json!({ "path": format!("C:/Plans/Compressor station/{f}"), "name": f.trim_end_matches(".dplan"), "modified": format!("{} 1{k}:2{k}", today.format("%d-%b-%y")), "title": p.name, "project": "Main schedule", "master": k == 0, "color": "", "finish": sm.finish, "pct": PCTS[k % 4], "tasks": (0..p.tasks.len()).filter(|&i| !c.s.summary[i]).count(), "bars": mini(&p, &c, 14) })
    }).chain([serde_json::json!({ "path": "C:/Plans/Office fit-out.dplan", "name": "Office fit-out", "modified": "02-Dec-26 09:12", "title": "Office fit-out", "project": "", "finish": "29-Jan-27", "pct": 64.0, "tasks": 24, "bars": [] })]).collect::<Vec<_>>();
    (tpls.into(), recent.into())
}

/// The engine's answers the mocked window reads for plan `p`.
/// Man-hours by package: the linked example (a master and its subplans) baselined, or the plan alone.
/// Bring in a Revision: a vendor's revision against the plan, with a change of theirs, one of ours, a
/// conflict, a protected date they moved and a task they added.
fn revision(p: &Project) -> serde_json::Value {
    let leaves: Vec<usize> = (0..p.tasks.len()).filter(|&i| p.tasks[i].dur > 0 && !p.is_summary(i)).collect();
    let Some(ms) = p.tasks.iter().rposition(|t| t.dur == 0) else { return serde_json::Value::Null };
    if leaves.len() < 3 { return serde_json::Value::Null }
    let mut base = p.clone();
    (base.tasks[ms].protect, base.tasks[ms].deadline) = (true, NaiveDate::from_ymd_opt(2027, 1, 29));
    let (mut ours, mut theirs) = (base.clone(), base.clone());
    ours.tasks[leaves[0]].dur += 480;
    theirs.tasks[leaves[0]].dur += 960;
    theirs.tasks[leaves[1]].dur += 1440;
    ours.tasks[leaves[2]].notes = "Crane booked".into();
    theirs.tasks[ms].deadline = NaiveDate::from_ymd_opt(2027, 2, 12);
    let mut t = theirs.new_task("Factory acceptance test", theirs.tasks[leaves[1]].level, 960);
    t.uid = 9000;
    theirs.tasks.insert(leaves[1] + 1, t);
    serde_json::json!(["Package A rev B.xml", "opened", merge::changes(&base, &ours, &theirs, &[], "%d-%b-%y")])
}

fn manhours(p: &Project, today: NaiveDate) -> progress::ManHours {
    let mut ps: Vec<Project> = templates::linked_example(today).into_iter().map(|(_, q)| { let mut d = Doc::new(q); let _ = d.apply(Op::Baseline { uids: vec![], clear: false, n: 0 }, "%d-%b-%y"); d.p }).collect();
    let cs: Vec<Calc> = ps.iter().map(|q| Calc::new(q, "%d-%b-%y", today)).collect();
    let m = progress::manhours(&ps.iter().zip(&cs).map(|(q, c)| (q.name.clone(), c)).collect::<Vec<_>>(), "week", 48.0);
    if m.packages.len() > 1 { return m }
    ps = vec![p.clone()];
    let c = Calc::new(&ps[0], "%d-%b-%y", today);
    progress::manhours(&[(ps[0].name.clone(), &c)], "week", 48.0)
}

/// A views library made from a copy of the plan with a few views of its own (a look-ahead layout using a
/// trade table, a critical filter and a group by trade; a cost table; a bar style), its Entry table, and a
/// shared folder's two items; against the plan as it is (its Entry columns changed in the copy: Differs).
fn views_fixture(p: &Project) -> (serde_json::Value, viewlib::Done, viewlib::Done) {
    use viewlib::{Clash, Item};
    let now = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap().and_hms_opt(9, 0, 0).unwrap();
    let mut q = p.clone();
    if !q.codes.iter().any(|c| c.name == "Trade") { q.codes.push(model::CodeDef { name: "Trade".into(), ..Default::default() }) }
    q.ui = serde_json::json!({
        "tables": { "By trade": [["name", 240], ["code:Trade", 90], ["dur", 70], ["start", 92], ["finish", 92], ["tf", 66]], "Cost check": [["name", 240], ["cost", 100], ["b0cost", 100], ["vcost", 90], ["acost", 92]] },
        "filters": [{ "name": "Critical by trade", "rules": [{ "field": "critical", "test": "equals", "value": "Yes" }, { "field": "code:Trade", "test": "equals", "value": "Civil" }], "summaries": true }],
        "groups": [{ "name": "By trade", "fields": ["code:Trade"] }],
        "gantt": { "name": "Site look", "fill": "#9FD3E8", "edge": "#0072B2", "cfill": "#F5C2A0", "crit": "#D55E00", "sum": "#123A54", "grid": true },
    });
    let f: query::Filter = serde_json::from_value(q.ui["filters"][0].clone()).unwrap();
    layouts::put(&mut q, None, Some(layouts::Layout { name: "Look-ahead 3 weeks".into(), view: "gantt".into(), table: "By trade".into(), filter: f, group: vec!["code:Trade".into()], level: 3, zoom: 40.0, ..Default::default() })).unwrap();
    layouts::put(&mut q, None, Some(layouts::Layout { name: "Site meeting".into(), view: "gantt".into(), table: "Entry".into(), level: 2, zoom: 14.0, sort: vec![("start".into(), false)], ..Default::default() })).unwrap();
    let mut lib = viewlib::Library::default();
    viewlib::save(&mut lib, p, &[("table".into(), "Entry".into())], Clash::Ask, now).unwrap();
    let saved = viewlib::save(&mut lib, &q, &[("layout".into(), "Look-ahead 3 weeks".into()), ("layout".into(), "Site meeting".into()), ("table".into(), "Cost check".into()), ("bars".into(), "Site look".into())], Clash::Ask, now).unwrap();
    if let Some(e) = lib.items.iter_mut().find(|i| i.kind == "table" && i.name == "Entry") { e.body["cols"].as_array_mut().unwrap().truncate(4) }
    viewlib::tidy(&mut lib);
    let la = lib.items.iter().find(|i| i.name == "Look-ahead 3 weeks").map(|i| i.id.clone()).unwrap();
    viewlib::set_default(&mut lib, &la, true);
    let shared = vec![
        Item { id: "team-standard".into(), kind: "layout".into(), name: "Company standard".into(), about: "The layout every report starts from".into(), body: serde_json::json!({ "view": "gantt", "table": "Schedule", "level": 2, "zoom": 14.0 }), shared: true, ..Default::default() },
        Item { id: "team-ms".into(), kind: "filter".into(), name: "Milestones only".into(), body: serde_json::json!({ "rules": [{ "field": "milestone", "test": "equals", "value": "Yes" }], "summaries": false }), shared: true, ..Default::default() },
    ];
    let mut sh = viewlib::Library { items: shared, ..Default::default() };
    viewlib::tidy(&mut sh);
    let shared: Vec<Item> = sh.items.into_iter().map(|i| Item { shared: true, ..i }).collect();
    let view = viewlib::view(p, &lib, &shared);
    // Using the look-ahead in a plan with its own (different) "Critical by trade" and no Trade code.
    let mut r = p.clone();
    r.codes.retain(|c| c.name != "Trade");
    r.ui = serde_json::json!({ "filters": [{ "name": "Critical by trade", "rules": [{ "field": "critical", "test": "equals", "value": "Yes" }] }] });
    let ids = vec![la, lib.items.iter().find(|i| i.name == "Critical by trade").map(|i| i.id.clone()).unwrap()];
    let (items, with) = viewlib::pick(&lib.items, &ids);
    let used = viewlib::preview(&r, &items, &with).unwrap();
    let v = serde_json::json!({ "mine": view.mine, "shared": view.shared, "plan": view.plan, "file": "C:/Users/me/AppData/Roaming/Datum Plan/views.json", "shared_dir": "S:/Planning/Views", "note": "" });
    (v, saved, used)
}

fn fixture(p: &Project, today: NaiveDate, guide: bool) -> serde_json::Value {
    let p = p.clone();
    let c = Calc::new(&p, "%d-%b-%y", today);
    let q = Query { cols: p.columns.iter().filter(|c| c.1 > 0).map(|c| c.0.clone()).collect(), ..Query::default() };
    let mut g = c.grid(&q);
    if !guide {
        // One task waits for a task in another plan, and another plan waits for one.
        let k = g.rows.iter().position(|r| r.kind == "task").unwrap_or(0);
        g.rows[k].ext = vec!["Engineering › E1010 IFC drawings issued (FS+5d)".into()];
        g.rows[k].ext_moved = true;
        g.rows[k + 1].ext_out = vec!["Main schedule › A1040 Engineering complete (FS)".into()];
    }
    let rows: Vec<usize> = g.rows.iter().filter(|r| r.kind == "task").filter_map(|r| p.idx(r.uid)).collect();
    let mut tl = serde_json::to_value(&g).unwrap();
    if let Some(r) = tl["rows"].as_array_mut() { r.retain(|x| x["uid"].as_u64().and_then(|u| p.idx(u as u32)).is_some_and(|i| p.tasks[i].timeline)) }
    let tq = Query { cols: ["name", "astart", "afinish", "pct", "phys", "adur", "rem", "acost", "awork"].map(String::from).to_vec(), ..Query::default() };
    let tracking = c.grid(&tq);
    let mut proj = serde_json::to_value(&p).unwrap();
    proj.as_object_mut().unwrap().remove("tasks");
    if !guide {
        // A project: this plan is the master of two subplans, Engineering (open) and Procurement.
        proj["subplans"] = serde_json::json!([{ "file": "C:/Plans/Engineering.dplan", "name": "Engineering" }, { "file": "C:/Plans/Procurement.dplan", "name": "Procurement", "level": 1 }]);
    }
    // Update Period: the week to 13 Nov, and the preview of the first task listed reported finished on the 20th (after the date).
    let pd = NaiveDate::from_ymd_opt(2026, 11, 13).unwrap();
    let pstart = period::start(&p, today, Some("week"), Some(pd)).ok();
    let ppv = pstart.as_ref().and_then(|s| {
        let rows = s.tasks.first().map(|r| period::Entry { uid: r.uid, state: "done".into(), start: Some(r.start), finish: NaiveDate::from_ymd_opt(2026, 11, 20), pct: None });
        period::preview(&p, &period::PeriodUpdate { date: pd, rows: rows.into_iter().collect(), future: "cap".into(), late: "move".into(), close: Some("Week ending 13-Nov-26".into()), hours: false, issues: true }, "%d-%b-%y").ok()
    });
    // A master's combined view: a subplan's row and one of its tasks after the plan's rows.
    let query_subs = if p.tasks.is_empty() { serde_json::Value::Null } else {
            let mut v = serde_json::to_value(&g).unwrap();
            let t = v["rows"].as_array().unwrap().iter().find(|r| r["kind"] == "task").cloned().unwrap();
            let mut head = t.clone();
            for (k, x) in [("kind", serde_json::json!("subplan")), ("name", "Engineering".into()), ("uid", 0.into()), ("kids", true.into()), ("open", true.into()), ("sub", "C:/Plans/Engineering.dplan".into())] { head[k] = x }
            let mut child = t;
            for (k, x) in [("name", "IFC drawings issued".into()), ("uid", 0.into()), ("suid", 7.into()), ("lvl", 1.into()), ("sub", serde_json::json!("C:/Plans/Engineering.dplan"))] { child[k] = x }
            let nc = g.cols.iter().position(|c| c.key == "name").unwrap_or(0);
            for (r, n) in [(&mut head, "Engineering"), (&mut child, "IFC drawings issued")] {
                r["cells"][nc] = n.into();
                for k in ["ext", "ext_moved", "ext_out"] { r.as_object_mut().unwrap().remove(k); }
            }
            v["rows"].as_array_mut().unwrap().extend([head, child]);
            v
        };
    let t2 = |k: usize| p.tasks.get(k).map_or((0, String::new()), |t| (t.uid, t.name.clone()));
    let mut v = serde_json::json!({
        "state": { "tabs": if guide { serde_json::json!([{ "name": p.name, "path": null, "dirty": false, "moved": 0, "role": "", "group": -1, "level": 0, "project": "" }]) } else { serde_json::json!([{ "name": p.name, "path": "C:/Plans/Main.dplan", "dirty": false, "moved": 0, "role": "master", "group": 0, "level": 0, "project": p.name }, { "name": "Engineering", "path": "C:/Plans/Engineering.dplan", "dirty": true, "moved": 2, "role": "sub", "group": 0, "level": 0, "project": p.name }]) }, "tab": 0, "project": proj, "summary": c.summary(), "path": if guide { None } else { Some("C:/Plans/Main.dplan") }, "dirty": false, "undo": false, "redo": false, "clip": 0, "rev": 1 },
        "query": g, "query:timeline": tl, "query:tracking": tracking, "scurve": report::scurve(&c, "week", "duration", None), "period_report": report::period_report(&c, "week", None),
        "periods": report::period_ends(&c, "week"), "curve": report::curve(&c, "week"), "usage": report::usage(&c, "resource", "work", "week"), "usage:group": report::usage(&c, "group", "work", "week"),
        "risk_run": risk::simulate(&p, &risk::SimOpts { iterations: 300, ..Default::default() }).unwrap(), "level_preview": level::preview(&p, &[]).unwrap(),
        "manpower": progress::manpower(&c, "week"), "earned_schedule": progress::earned_schedule(&c), "lookahead": progress::lookahead(&c, 3), "credit_library": progress::credit_library(),
        "sheet_view": sheet::sheet_view(&c, 0), "formula_shift": ["=C3*2"], "dash_map": dash_map(&c),
        "link_targets": [{ "tab": 1, "name": "Engineering", "path": "C:/Plans/Engineering.dplan", "tasks": [[1, "E1000", "Basic engineering", 0, true, c.s.start, c.s.start + 20 * cal::DAY], [2, "E1010", "IFC drawings issued", 1, false, c.s.start + 20 * cal::DAY, c.s.start + 20 * cal::DAY]] }],
        "link_go": [{ "dir": "in", "label": "Engineering › E1010 IFC drawings issued (FS+5d)", "file": "C:/Plans/Engineering.dplan", "uid": 2, "moved": true }, { "dir": "out", "label": "Main schedule › A1040 Engineering complete (FS)", "file": "C:/Plans/Main schedule.dplan", "uid": 5, "moved": false }],
        "subplan_rows": [{ "file": "C:/Plans/Engineering.dplan", "name": "Engineering", "level": 0, "found": true, "open": true, "tab": 1, "start": c.s.start, "finish": c.s.start + 40 * cal::DAY, "pct": 25.0, "tasks": 19 }, { "file": "C:/Plans/Procurement.dplan", "name": "Procurement", "level": 1, "found": true, "open": false, "tab": -1, "start": c.s.start, "finish": c.s.start + 90 * cal::DAY, "pct": 0.0, "tasks": 15 }],
        "query_subs": query_subs,
        "link_users": [{ "uid": t2(2).0, "task": t2(2).1, "tab": 1, "by": "Main schedule › A1040 Engineering complete (FS)" }],
        "link_states": [{ "uid": t2(1).0, "task": t2(1).1, "k": 0, "link": { "file": "C:/Plans/Engineering.dplan", "uid": 2, "kind": "FS", "lag": 10080, "elapsed": true, "plan": "Engineering", "code": "E1010", "name": "IFC drawings issued", "start": c.s.start, "finish": c.s.start + 10 * cal::DAY }, "now_start": c.s.start, "now_finish": c.s.start + 15 * cal::DAY, "state": "changed" }],
        "sheet_catalog": { "functions": sheet::functions(), "names": sheet::project_names(&c).into_iter().map(|(n, _, d)| (n, d)).collect::<Vec<_>>(), "tasks": sheet::task_columns(&c).into_iter().map(|x| x.1).collect::<Vec<_>>(), "resources": sheet::RES_COLS.iter().map(|x| x.1).collect::<Vec<_>>() },
        "resources": c.res_grid(&["name", "kind", "label", "initials", "group", "max", "rate", "ovt", "per_use", "cal", "code", "country", "email", "work", "cost"].map(String::from)), "network": network::layout(&c, &rows), "empty": if guide { serde_json::Value::Null } else { empty_plan() }, "field_list": { "task": fields::task_fields(), "resource": fields::resource_fields(), "filters": query::builtin_filters(), "layouts": datum_core::layouts::builtins() },
    });
    v["revision_open"] = revision(&p);
    v["wbs_map"] = serde_json::to_value(datum_core::wbsmap::map(&c, &Default::default())).unwrap();
    (v["pack_catalogue"], v["pack_export"]) = (serde_json::to_value(datum_core::pack::catalogue()).unwrap(), serde_json::json!(["C:/Plans/Plan - Monthly progress report.pptx"]));
    // The monthly pack with its executive summary drafted by an assistant (the guide shows the box).
    let mut k = datum_core::pack::from_template("monthly", "Monthly progress report");
    let per = datum_core::pack::narr::period(&c, &k.items[2]);
    k.narr = vec![datum_core::pack::Narr { key: "summary".into(), period: Some(per), text: "Design work is close to plan and the forecast finish holds.\n- The concept design review is passed\n- Detailed design continues on the critical path\n- Decision needed: approve the prototype budget".into(), draft: true }];
    v["pack_build"] = serde_json::to_value(datum_core::pack::build(&c, &k)).unwrap();
    // 0.14.6: what a company style gives (shown in the preview) and the template gallery.
    v["pack_build"]["uses"] = serde_json::json!([{ "file": "Example Co.potx", "kind": "pptx", "used": ["slide master", "2 layouts", "theme fonts", "theme colours", "logo and artwork"], "missing": [] }]);
    v["pack_templates"] = serde_json::json!({ "mine": [{ "path": "templates/Board pack.dpack", "name": "Board pack", "about": "The quarterly board report", "look": "grey", "items": 7, "styles": ["Example Co.potx"], "shared": false }], "shared": [{ "path": "shared/Site meeting.dpack", "name": "Site meeting", "about": "", "look": "mono", "items": 5, "styles": [], "shared": true }], "shared_dir": "shared", "note": "" });
    v["pack_request"] = serde_json::json!(datum_core::pack::narr::request(&c, &k, 2, true));
    v["manhours"] = serde_json::to_value(manhours(&p, today)).unwrap();
    // The Timesheet: everyone's week holding the last booked day, and Apply to Progress for that week.
    let last = p.hours.rows.iter().map(|b| b.from + chrono::Duration::days(b.h.len() as i64 - 1)).max().unwrap_or(today);
    let wk = timesheet::week_start(&p, last);
    v["timesheet"] = serde_json::to_value(timesheet::week(&p, &c.s, wk, None, "assigned")).unwrap();
    v["timesheet_preview"] = serde_json::to_value(timesheet::preview(&p, &timesheet::Apply { from: Some(wk), to: Some(wk + chrono::Duration::days(6)), method: "ratio".into(), ..Default::default() }, "%d-%b-%y").ok()).unwrap();
    // The Budget view: the accounts and log, the funding per month, and an import of original budgets.
    v["budget"] = serde_json::to_value(budget::view(&c)).unwrap();
    v["budget_funding"] = serde_json::to_value(budget::funding_view(&c, "month")).unwrap();
    // The Issues view: the register, the rules with their breaches now, and what Check Now would do.
    v["issues"] = serde_json::to_value(issues::view(&c)).unwrap();
    // 0.14.14: the headline figures, the closed periods with their change ledgers, and a quality benchmark
    // of this plan, a copy whose status date lags (stale) and a file that is not a plan (not read).
    v["figures"] = serde_json::to_value(datum_core::figures::of(&c)).unwrap();
    // Optimise Resources: the plan's own people over capacity (two crews held to fewer people when nobody is).
    let st = datum_core::optimise::Settings { iterations: 30, ..Default::default() };
    // The guide's picture: a small site package of its own, where the options differ (the shared guide plan stays as it is).
    let mut op = if guide { optimise_demo(p.start) } else { p.clone() };
    if !guide && datum_core::optimise::optimise(&op, &[], &st).is_ok_and(|o| o.nothing) {
        let who = op.resources.iter().find(|r| r.kind == ResKind::Work).map(|r| r.uid);
        let free: Vec<usize> = (0..op.tasks.len()).filter(|&i| !op.is_summary(i) && op.tasks[i].dur > 0 && op.tasks[i].act_start.is_none()).collect();
        for i in free { if let Some(u) = who { if !op.tasks[i].res.iter().any(|a| a.res == u) { op.tasks[i].res.push(Assign { res: u, units: 1.0, ..Default::default() }) } } }
    }
    let oo = datum_core::optimise::optimise(&op, &[], &st).unwrap();
    v["optimise_run"] = serde_json::to_value(oo).unwrap();
    // 0.14.16: the line of balance, the Locations dialog and the Takt Planner, from a building of their own.
    let lp = lob_demo(p.start.max(NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()));
    let lc = Calc::new(&lp, "%d-%b-%y", NaiveDate::from_ymd_opt(2026, 11, 11).unwrap());
    v["lob_view"] = serde_json::to_value(lob::lob(&lc, &lp.locations.opts)).unwrap();
    v["locations_view"] = serde_json::to_value(lob::view(&lc)).unwrap();
    v["takt_preview"] = serde_json::to_value(takt::grid(&lp, &lp.locations.trains[0]).unwrap()).unwrap();
    v["lob_whatif"] = serde_json::to_value(lob::whatif(&lc, &lp.locations.opts, "Drywall", 150.0).unwrap()).unwrap();
    // 0.14.17: the 4D Link dialog and its preview, from the plant example (a plan of its own).
    let fp = datum_core::samples::plant(NaiveDate::from_ymd_opt(2026, 11, 30).unwrap());
    let fc = Calc::new(&fp, "%d-%b-%y", NaiveDate::from_ymd_opt(2026, 11, 27).unwrap());
    let picked: Vec<u32> = fp.tasks.iter().filter(|t| t.name.starts_with("Hydrotest") || t.name == "Piping").map(|t| t.uid).collect();
    v["link4d_view"] = serde_json::to_value(datum_core::link4d::view(&fc, &datum_core::link4d::Filter { tasks: picked, ..Default::default() })).unwrap();
    v["link4d_preview"] = serde_json::to_value(datum_core::link4d::preview(&fc, NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(), false)).unwrap();
    // (the plan in progress of the guide, with its two closed periods, when this plan has none)
    let gp = if p.snapshots.is_empty() { guide_plan().0 } else { p.clone() };
    v["closed_periods"] = serde_json::to_value(datum_core::ledger::view(&gp, None, "%d-%b-%y", 2000)).unwrap();
    v["ledger_export"] = "C:/Plans/Plan - Change ledger.xlsx".into();
    let (mut now, mut lag) = (p.clone(), p.clone());
    now.status = Some(today + chrono::Duration::days(14));
    lag.name = "Second package".into();
    lag.status = Some(today - chrono::Duration::days(14));
    v["quality_bench"] = serde_json::to_value(datum_core::quality::bench(&[(p.name.clone(), "Plan.dplan".into(), Ok(now)), ("Second package".into(), "Second.dplan".into(), Ok(lag)), ("Old package".into(), "Old.dplan".into(), Err("Not a Datum Plan file.".into()))], today)).unwrap();
    // The Views Library: own and shared items against this plan, a save, and a use that meets a clash.
    let (lib, save, used) = views_fixture(&p);
    (v["views_library"], v["views_save"], v["views_use"]) = (lib.clone(), serde_json::json!([save, lib]), serde_json::json!([used, v["state"].clone()]));
    (v["views_edit"], v["views_default"], v["views_import"], v["views_export"]) = (lib.clone(), lib.clone(), serde_json::json!([viewlib::Done { added: vec![viewlib::Ref { kind: "filter".into(), name: "Milestones only".into(), to: String::new() }], ..Default::default() }, lib]), "C:/Plans/Views.dviews".into());
    v["budget_import"] = serde_json::json!(["budget.xlsx", { "set": p.budget.accounts.iter().take(1).map(|a| budget::Account { original: a.original + 500.0, ..a.clone() }).collect::<Vec<_>>(), "changes": p.budget.accounts.iter().take(1).map(|a| (budget::line_name(&p, a.task), a.original, a.original + 500.0)).collect::<Vec<_>>(), "lines": 4, "same": 3, "total": 1000.0, "unknown": ["9.9 Old item"], "problems": [] }]);
    (v["period_start"], v["period_preview"]) = (serde_json::to_value(pstart).unwrap(), serde_json::to_value(ppv).unwrap());
    for (k, x) in [("perf_trend", serde_json::to_value(controls::perf_trend(&c))), ("dash_figures", serde_json::to_value(controls::dash_figures(&c, "week"))), ("period_delta", serde_json::to_value(controls::period_delta(&c))), ("wbs_variance", serde_json::to_value(controls::wbs_variance(&c, 1))), ("progress_heat", serde_json::to_value(controls::progress_heat(&c, "week", 1, 8)))] { v[k] = x.unwrap() }
    if guide { (v["templates"], v["recent"]) = home_cards(today) }
    // HSE (guide only): a sample log over the plan's months, on a copy with the module on.
    if guide {
        let mut q = p.clone();
        q.modules = vec!["hse".into()];
        let c0 = Calc::new(&q, "%d-%b-%y", today);
        let m0 = hse::view((&q.hse, &[(q.name.clone(), &c0)]), &[], today);
        let sample: [[u32; 6]; 4] = [[0, 1, 1, 3, 6, 25], [0, 0, 0, 2, 4, 18], [0, 0, 0, 1, 5, 22], [0, 0, 1, 2, 7, 30]];
        q.hse.months = m0.rows.iter().zip(sample.iter().cycle()).zip([8_400.0, 11_800.0, 12_600.0, 13_100.0].iter().cycle()).map(|((r, s), h)| hse::HseMonth { month: r.month.clone(), hours: Some(*h), counts: *s }).collect();
        if q.hse.months.is_empty() { q.hse.months = vec![hse::HseMonth { month: "2026-11".into(), hours: Some(12_000.0), counts: sample[1] }] }
        let c1 = Calc::new(&q, "%d-%b-%y", today);
        v["hse"] = serde_json::to_value(hse::view((&q.hse, &[(q.name.clone(), &c1)]), &[], today)).unwrap();
        v["hse_project"] = serde_json::json!({ "modules": q.modules, "hse": q.hse });
    }
    v
}
