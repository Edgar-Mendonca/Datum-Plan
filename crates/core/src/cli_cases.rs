//! The command line: the commands of `COMMANDS` on real files in a temporary folder.
use super::*;

fn today() -> NaiveDate { NaiveDate::from_ymd_opt(2026, 12, 28).unwrap() }
/// A command line: Ok(text) for exit 0, Err((code, text)) otherwise.
fn cl(v: &[&str]) -> Result<String, (i32, String)> {
    match run(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>(), today()) { Ok(d) if d.code == 0 => Ok(d.text), Ok(d) => Err((d.code, d.text)), Err(e) => Err((e.code, e.msg)) }
}
fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("datum-cli-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
fn s(p: &Path) -> String { p.display().to_string() }
/// A plan from the first template, saved in `d` as `name`.
fn plan(d: &Path, name: &str) -> String {
    let f = s(&d.join(name));
    let mut doc = Doc::new(new_plan("T", "2026-11-02", Some(templates::TEMPLATES[0].id)).unwrap());
    write(&mut doc, Path::new(&f), today()).unwrap();
    f
}

#[test]
fn every_command_has_help_from_the_table_and_runs() {
    let top = cl(&["--help"]).unwrap();
    for c in &COMMANDS {
        assert!(top.contains(&format!("{} {}", c.name, c.args)), "{} missing from the help", c.name);
        let h = cl(&[c.name, "--help"]).unwrap();
        assert!(h.starts_with(&format!("datum-cli {} {}", c.name, c.args)) && h.contains("--quiet") && h.contains("Exit codes"), "{h}");
        for (f, _) in c.flags { assert!(h.contains(f), "{}: {f} not in its help", c.name) }
        if !c.json.is_empty() { assert!(h.contains(&format!("JSON fields: {}", c.json))) }
        assert_eq!(cl(&["help", c.name]).unwrap(), h);
        // Every command in the table is one the command line runs (without its arguments: a usage error, never "unknown").
        if c.name != "ops" && c.name != "templates" && c.name != "mcp" { let e = cl(&[c.name]).unwrap_err(); assert!(e.0 == 2 && !e.1.contains("Unknown command"), "{}: {e:?}", c.name) }
    }
    assert!(top.contains("Exit codes: 0 ok"));
    // An option the command does not take is a usage error naming it; so is a missing value.
    let d = dir("help");
    let f = plan(&d, "p.dplan");
    assert_eq!(cl(&["info", &f, "--nope"]).unwrap_err(), (2, "info has no option --nope; see `datum-cli info --help`.".into()));
    assert!(cl(&["update", &f, "--status-date"]).is_err_and(|e| e.0 == 2 && e.1.contains("needs a value")));
    assert!(cl(&["nonsense"]).is_err_and(|e| e.0 == 2 && e.1.contains("Unknown command")));
    assert!(cl(&["info", &f, "--quiet"]).is_ok(), "--quiet is common");
}

#[test]
fn the_command_line_reads_changes_and_exports() {
    let d = dir("cmds");
    let f = plan(&d, "t.dplan");
    let j = |n: &str| s(&d.join(n));
    assert!(cl(&["info", &f]).is_ok_and(|t| t.contains("\"critical_tasks\"")));
    assert!(cl(&["schedule", &f, "--csv"]).is_ok_and(|t| t.starts_with("id,code,name")));
    // text with a line break, a comma and quotes stays one field of one row
    let ml = j("ml.dplan");
    assert!(cl(&["apply", &f, "--op", r#"{"Set":{"uid":2,"field":"name","value":"Line A\nLine B, \"x\" 中文"}}"#, "--save", &ml]).is_ok());
    let csv = cl(&["schedule", &ml, "--csv"]).unwrap();
    assert!(csv.contains("\"Line A\nLine B, \"\"x\"\" 中文\""), "{csv}");
    let rows = csv.split('\n').filter(|l| !l.starts_with("Line B")).count() - 1;
    assert_eq!(rows, cl(&["schedule", &f, "--csv"]).unwrap().lines().count() - 1, "one row per task");
    let out = j("u.dplan");
    assert!(cl(&["apply", &f, "--op", r#"{"Set":{"uid":2,"field":"dur","value":"9d"}}"#, "--save", &out]).is_ok());
    assert!(cl(&["apply", &f, "--op", "{bad"]).is_err_and(|e| e.0 == 2));
    assert!(cl(&["export", &out, &j("u.xer")]).is_ok());
    assert!(cl(&["export", &out, &j("u.sh")]).is_err());
    assert!(cl(&["export", &out, &out]).is_err_and(|e| e.1.contains("--in-place")), "an export never writes over its own plan unasked");
    assert!(cl(&["risk", &f, "--runs", "50"]).is_ok_and(|t| t.contains("p80")));
    assert!(cl(&["risk", &f, "--runs", "many"]).is_err_and(|e| e.0 == 2));
    assert!(cl(&["ops"]).is_ok_and(|t| t.contains("ApplyCredit") && t.contains("Narrative")));
    // a report pack as a document or a presentation, by the extension
    for ext in ["docx", "pptx"] {
        let o = d.join(format!("r.{ext}"));
        assert!(cl(&["pack", &f, &s(&o), "--template", "weekly"]).is_ok());
        assert!(std::fs::read(&o).is_ok_and(|b| b.starts_with(b"PK")));
    }
    // a saved template file, and a company style that is not one
    let k = crate::pack::from_template("executive", "Board");
    let t = d.join("Board.dpack");
    std::fs::write(&t, crate::pack::tpl::write("Board", "", &k).unwrap()).unwrap();
    let o = j("b.pptx");
    assert!(cl(&["pack", &f, &o, "--template", &s(&t)]).is_ok());
    assert!(cl(&["pack", &f, &o, "--template", "no such template"]).is_err());
    assert!(cl(&["pack", &f, &o, "--style", &f]).is_err());
    // timesheet hours: booked from a sheet, then the week printed
    let sh = d.join("week.csv");
    let p0 = open(&f, None, today(), Path::new("")).unwrap().d.p;
    let (t, r) = p0.tasks.iter().find_map(|t| t.res.first().map(|x| (t, x.res))).unwrap();
    let rn = p0.resources.iter().find(|x| x.uid == r).unwrap().name.clone();
    std::fs::write(&sh, format!("Person,Task ID,Task name,Date,Hours\n{rn},{},{},2026-11-03,6.5\n", t.code, t.name)).unwrap();
    let hp = j("h.dplan");
    assert!(cl(&["hours-import", &f, &s(&sh), "--assign", "--save", &hp]).is_ok_and(|x| x.contains("6.5 hours") && x.contains("Saved")));
    assert!(cl(&["hours", &hp, "--week", "2026-11-03", "--person", &rn]).is_ok_and(|x| x.contains("6.50")));
    // the budget: accounts set by an operation, then printed
    let bp = j("b.dplan");
    assert!(cl(&["apply", &f, "--op", r#"{"BudgetSet":{"set":[{"task":1,"original":125000},{"task":4294967295,"original":5000}]}}"#, "--save", &bp]).is_ok());
    assert!(cl(&["budget", &bp]).is_ok_and(|x| x.contains("$130,000.00 authorised") && x.contains("Contingency")));
    assert!(cl(&["budget", &bp, "--json"]).is_ok_and(|x| x.contains("\"authorised\": 130000.0")));
    // the issues register: one added by hand, a rule that always breaks, checked and saved
    let ip = j("i.dplan");
    assert!(cl(&["apply", &f, "--op", r#"{"Batch":[{"IssuePut":{"issue":{"id":0,"title":"Crane access","severity":"High"}}},{"IssueRules":{"rules":[{"id":12,"metric":"health","op":"<","limit":101,"severity":"Low","on":true}]}}]}"#, "--save", &ip]).is_ok());
    assert!(cl(&["issues", &ip]).is_ok_and(|x| x.contains("1 open") && x.contains("IS-001") && x.contains("Crane access")));
    assert!(cl(&["issues", &ip, "--check"]).is_ok_and(|x| x.contains(": 1 new") && x.contains("new: Health score")));
    assert!(cl(&["issues", &ip, "--check", "--in-place"]).is_ok());
    assert!(cl(&["issues", &ip, "--json"]).is_ok_and(|x| x.contains("\"number\": \"IS-002\"") && x.contains("\"breaches\": 1")));
    // the plan's views, and with a library whether each is in it
    let lp = j("v.dplan");
    assert!(cl(&["apply", &f, "--op", r#"{"Layout":{"old":null,"layout":{"name":"Site meeting","view":"gantt","table":"Entry","level":2}}}"#, "--save", &lp]).is_ok());
    let lf = d.join("lib.dviews");
    std::fs::write(&lf, r#"{"format":1,"items":[{"id":"a","kind":"layout","name":"Site meeting","body":{"view":"gantt","table":"Entry","level":2}},{"id":"b","kind":"group","name":"By resource","body":{"fields":["res"]}}]}"#).unwrap();
    assert!(cl(&["views", &lp]).is_ok_and(|x| x.contains("Site meeting") && x.contains("Layout")));
    assert!(cl(&["views", &lp, "--library", &s(&lf)]).is_ok_and(|x| x.contains("in the library") && x.contains("2 items (0 shared): 1 in this plan, 0 differ, 1 not in this plan")));
    assert!(cl(&["views", &lp, "--library", &s(&lf), "--json"]).is_ok_and(|x| x.contains("\"status\": \"in\"")));
    // the import report of a file Datum Plan wrote: everything read, the dates the same
    assert!(cl(&["report", &j("u.xer"), "--strict"]).is_ok_and(|t| t.contains("\"dates_match\": true") && t.contains("Read ")));
    // a new plan is never written over an existing one
    assert!(cl(&["new", "Pump", "2026-11-02", "--save", &j("pump.dplan")]).is_ok());
    assert!(cl(&["new", "Pump", "2026-11-02", "--save", &j("pump.dplan")]).is_ok(), "--save names it");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_plan_is_saved_only_where_save_or_in_place_says() {
    let d = dir("keep");
    let f = plan(&d, "p.dplan");
    let before = std::fs::read(&f).unwrap();
    let op = r#"{"Set":{"uid":2,"field":"dur","value":"9d"}}"#;
    for cmd in [vec!["apply", &f, "--op", op], vec!["baseline", &f], vec!["level", &f], vec!["update", &f, "--status-date", "2026-11-13"], vec!["issues", &f, "--check"]] {
        let t = cl(&cmd).unwrap_or_else(|e| panic!("{cmd:?}: {e:?}"));
        assert_eq!(std::fs::read(&f).unwrap(), before, "{cmd:?} changed the file");
        if matches!(cmd[0], "baseline" | "level" | "update") { assert!(t.contains("Not saved"), "{t}") }
    }
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "nothing written beside it either");
    assert!(cl(&["baseline", &f, "--save", &f, "--in-place"]).is_err_and(|e| e.1.contains("not both")));
    // --in-place goes through the window's save: when someone else saved the file meanwhile, it is not overwritten.
    let mut x = open(&f, None, today(), Path::new("")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut other = Doc::open(Path::new(&f)).unwrap();
    other.apply(Op::Set { uid: 3, field: "name".into(), value: "Theirs".into() }, FMT).unwrap();
    other.save(Path::new(&f)).unwrap();
    let a = parse(&COMMANDS[5], &[f.clone(), "--in-place".into()]).unwrap();
    assert_eq!(COMMANDS[5].name, "baseline");
    let e = on_plan(&COMMANDS[5], &mut x, &a).unwrap_err();
    assert!(e.msg.starts_with(crate::doc::DISK_CHANGED), "{e:?}");
    assert!(Doc::open(Path::new(&f)).unwrap().p.tasks.iter().any(|t| t.name == "Theirs"));
    assert!(cl(&["baseline", &f, "--in-place"]).is_ok_and(|t| t.contains("Saved")));
    assert!(cl(&["baseline", &f, "--in-place"]).is_err_and(|e| e.0 == 2 && e.1.contains("--replace")), "an existing baseline is replaced only when asked");
    assert!(cl(&["baseline", &f, "--n", "2", "--json"]).is_ok_and(|t| t.contains("\"baseline\":2") && t.contains("\"saved\":null")));
    // A file from a newer version is refused with the window's message, never opened or saved over.
    let newer = d.join("new.dplan");
    let mut v: Value = serde_json::from_slice(&before).unwrap();
    v["format"] = json!(99);
    std::fs::write(&newer, v.to_string()).unwrap();
    let e = cl(&["baseline", &s(&newer), "--in-place"]).unwrap_err();
    assert!(e.0 == 2 && e.1.starts_with(crate::model::NEWER), "{e:?}");
    assert!(cl(&["info", &s(&d.join("missing.dplan"))]).is_err_and(|e| e.0 == 2));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn update_takes_progress_from_a_sheet_and_a_dry_run_saves_nothing() {
    let d = dir("update");
    let f = plan(&d, "p.dplan");
    let p0 = open(&f, None, today(), Path::new("")).unwrap().d.p;
    let leaf: Vec<&crate::model::Task> = p0.tasks.iter().enumerate().filter(|(i, t)| !p0.is_summary(*i) && t.dur > 0).map(|x| x.1).take(3).collect();
    let (a, b) = (leaf[0], leaf[1]);
    // In the window's progress columns: the first finished, the second half done; and a row the plan does not have.
    let csv = d.join("progress.csv");
    std::fs::write(&csv, format!("Activity ID,Actual start,% complete,Actual finish\n{},2026-11-02,100,2026-11-06\n{},2026-11-09,50,\nZZ-404,,10,\n", a.code, b.code)).unwrap();
    let args = ["update", &f, "--status-date", "2026-11-13", "--progress", &s(&csv), "--close"];
    let dry = cl(&[&args[..], &["--dry-run", "--in-place"]].concat()).unwrap();
    assert!(dry.contains("dry run") && dry.contains("2 tasks matched") && dry.contains("ZZ-404") && dry.contains("1 finished") && dry.contains("Period closed: Week ending 2026-11-13") && !dry.contains("Saved"), "{dry}");
    assert_eq!(open(&f, None, today(), Path::new("")).unwrap().d.p, p0, "a dry run saves nothing, even with --in-place");
    let out = s(&d.join("after.dplan"));
    let j: Value = serde_json::from_str(&cl(&[&args[..], &["--save", &out, "--json"]].concat()).unwrap()).unwrap();
    assert_eq!((j["started"].as_u64(), j["finished"].as_u64(), j["dry_run"].as_bool(), j["closed"].as_str()), (Some(2), Some(1), Some(false), Some("Week ending 2026-11-13")));
    assert_eq!((j["progress"]["matched"].as_u64(), j["progress"]["missing"][0].as_str(), j["saved"].as_str()), (Some(2), Some("ZZ-404"), Some(out.as_str())));
    for k in ["file", "status_date", "previous_status_date", "finish_before", "finish_after", "finish_days", "moved", "issues_new", "issues_cleared", "hours"] { assert!(j.get(k).is_some(), "{k}") }
    let q = Doc::open(Path::new(&out)).unwrap().p;
    let t = |u: u32| q.tasks.iter().find(|t| t.uid == u).unwrap();
    assert_eq!((q.status, q.snapshots.len()), (NaiveDate::from_ymd_opt(2026, 11, 13), p0.snapshots.len() + 1));
    assert_eq!((t(a.uid).pct, t(a.uid).act_finish, t(b.uid).pct, t(b.uid).act_start), (100.0, NaiveDate::from_ymd_opt(2026, 11, 6), 50.0, NaiveDate::from_ymd_opt(2026, 11, 9)));
    // One operation: one Undo step in the window.
    let mut x = open(&f, None, today(), Path::new("")).unwrap();
    let a2 = parse(&COMMANDS[2], &args[1..].iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
    on_plan(&COMMANDS[2], &mut x, &a2).unwrap();
    assert_eq!(x.d.undo_steps(), 1);
    // A row that would clear recorded progress is refused unless asked.
    std::fs::write(&csv, format!("Activity ID,% complete\n{},0\n", a.code)).unwrap();
    let e = cl(&["update", &out, "--status-date", "2026-11-20", "--progress", &s(&csv)]).unwrap_err();
    assert!(e.0 == 2 && e.1.contains("--clear-progress"), "{e:?}");
    assert!(cl(&["update", &out, "--status-date", "2026-11-20", "--progress", &s(&csv), "--clear-progress"]).is_ok());
    // Hours booked in the same step give the % of tasks with no row.
    let (tk, r) = p0.tasks.iter().find_map(|t| t.res.first().map(|x| (t, x.res))).unwrap();
    let rn = p0.resources.iter().find(|x| x.uid == r).unwrap().name.clone();
    let sh = d.join("hours.csv");
    std::fs::write(&sh, format!("Person,Task ID,Task name,Date,Hours\n{rn},{},{},2026-11-03,8\n", tk.code, tk.name)).unwrap();
    let h = cl(&["update", &f, "--status-date", "2026-11-06", "--hours", &s(&sh), "--assign", "--json"]).unwrap();
    let h: Value = serde_json::from_str(&h).unwrap();
    assert_eq!((h["hours"]["hours"].as_f64(), h["started"].as_u64().is_some_and(|n| n >= 1)), (Some(8.0), true), "{h}");
    assert!(cl(&["update", &f]).is_err_and(|e| e.0 == 2 && e.1.contains("--status-date")));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn check_exits_by_the_level_of_what_it_finds() {
    let d = dir("check");
    let f = plan(&d, "p.dplan");
    // A rule that always breaks, Medium.
    let m = s(&d.join("m.dplan"));
    assert!(cl(&["apply", &f, "--op", r#"{"IssueRules":{"rules":[{"id":101,"metric":"health","op":"<","limit":101,"severity":"Medium","on":true}]}}"#, "--save", &m]).is_ok());
    let base = cl(&["check", &f, "--fail-on", "any", "--json"]);
    let clean = match &base { Ok(t) => t.clone(), Err((_, t)) => t.clone() };
    let j: Value = serde_json::from_str(&clean).unwrap();
    for k in ["file", "status_date", "health", "checks", "breaches", "counts", "fail_on", "min_health", "failed", "reasons"] { assert!(j.get(k).is_some(), "{k}") }
    let n = j["counts"]["medium"].as_u64().unwrap();
    let r = |args: &[&str]| run(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>(), today()).map(|d| d.code).unwrap_or_else(|e| e.code);
    assert_eq!(r(&["check", &m, "--fail-on", "high"]), if j["counts"]["high"] == 0 { 0 } else { 1 });
    assert_eq!(r(&["check", &m, "--fail-on", "medium"]), 1, "the medium rule breaks");
    assert_eq!(r(&["check", &m, "--fail-on", "none"]), 0);
    assert_eq!(r(&["check", &m, "--fail-on", "none", "--min-health", "101"]), 1, "no plan scores above 100");
    assert_eq!(r(&["check", &m, "--fail-on", "none", "--min-health", "0"]), 0);
    assert_eq!(r(&["check", &m, "--fail-on", "sometimes"]), 2);
    assert_eq!(r(&["check", &s(&d.join("none.dplan"))]), 2);
    let t = cl(&["check", &m, "--fail-on", "medium"]).unwrap_err();
    assert!(t.1.contains("FAIL") && t.1.contains("health") && t.1.contains("Thresholds:"), "{t:?}");
    let jm: Value = serde_json::from_str(&cl(&["check", &m, "--fail-on", "medium", "--json"]).unwrap_err().1).unwrap();
    assert_eq!((jm["counts"]["medium"].as_u64(), jm["failed"].as_bool()), (Some(n + 1), Some(true)));
    assert_eq!(main(vec!["check".into(), m.clone(), "--fail-on".into(), "medium".into(), "--quiet".into()]), 1, "the program's exit code");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn convert_goes_between_formats_and_says_what_is_left_out() {
    let d = dir("convert");
    let f = plan(&d, "p.dplan");
    let j = |n: &str| s(&d.join(n));
    // A plan with what exchange files cannot hold.
    let rich = j("rich.dplan");
    assert!(cl(&["apply", &f, "--op", r#"{"Risk":{"id":0,"risk":{"name":"Late parts","prob":3,"impact":4}}}"#, "--save", &rich]).is_ok());
    assert!(cl(&["baseline", &rich, "--in-place"]).is_ok());
    let n0 = open(&rich, None, today(), Path::new("")).unwrap().d.p.tasks.len();
    for ext in ["xml", "xer", "pmxml", "mpx"] {
        let o = j(&format!("p.{ext}"));
        let t = cl(&["convert", &rich, &o]).unwrap();
        assert!(t.contains("Left out") && t.contains("1 risks"), "{ext}: {t}");
        assert_eq!(cl(&["convert", &o, &j(&format!("back-{ext}.dplan"))]).map(|t| t.contains("Read ")), Ok(true), "{ext}");
        assert_eq!(open(&j(&format!("back-{ext}.dplan")), None, today(), Path::new("")).unwrap().d.p.tasks.len(), n0, "{ext}: the tasks come back");
    }
    let x: Value = serde_json::from_str(&cl(&["convert", &rich, &j("p.csv"), "--json"]).unwrap()).unwrap();
    let lost: Vec<&str> = x["left_out"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert!(lost.iter().any(|l| l.ends_with("tasks' baselines")) && lost.iter().any(|l| l.ends_with("calendars")) && lost.contains(&"1 risks"), "{lost:?}");
    assert!(cl(&["convert", &rich, &j("again.dplan"), "--json"]).is_ok_and(|t| t.contains("\"left_out\": []")), "a .dplan keeps everything");
    // A task list in CSV: its columns guessed, as the window's import guesses them.
    let csv = d.join("list.csv");
    std::fs::write(&csv, "Task name,Duration,Predecessors,Colour\nDig,5d,,red\nPour,3d,1,blue\n").unwrap();
    let t = cl(&["convert", &s(&csv), &j("list.xml")]).unwrap();
    assert!(t.contains("Read 2 tasks") && t.contains("Columns not read: Colour"), "{t}");
    assert!(cl(&["convert", &f, &j("p.mpp")]).is_err_and(|e| e.1.contains(".mpp files are read only")));
    assert!(cl(&["convert", &f, &f]).is_err_and(|e| e.0 == 2));
    // The .mpp reader's own synthetic file reads and converts.
    let mpp = d.join("s.mpp");
    std::fs::write(&mpp, crate::io::mpp::t::sample()).unwrap();
    assert!(cl(&["convert", &s(&mpp), &j("s.xml")]).is_ok_and(|t| t.contains("Read ")));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn baseline_level_and_compare() {
    let d = dir("cmp");
    let f = plan(&d, "a.dplan");
    let b = s(&d.join("b.dplan"));
    assert!(cl(&["apply", &f, "--op", r#"{"Set":{"uid":2,"field":"dur","value":"30d"}}"#, "--save", &b]).is_ok());
    let t = cl(&["compare", &f, &b]).unwrap();
    assert!(t.contains("Finish:") && t.contains("Duration"), "{t}");
    let j: Value = serde_json::from_str(&cl(&["compare", &f, &b, "--json"]).unwrap()).unwrap();
    assert!(j["items"].as_array().is_some_and(|v| v.iter().any(|e| e["kind"] == "Duration" && e["uid"] == 2)) && j["days"].as_i64().is_some_and(|x| x > 0));
    assert!(cl(&["level", &b, "--json"]).is_ok_and(|t| t.contains("\"finish_before\"") && t.contains("\"moved\"")));
    assert!(cl(&["compare", &f]).is_err_and(|e| e.0 == 2));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_run_script_works_over_several_plans_and_stops_unless_keep_going() {
    let d = dir("run");
    std::fs::create_dir_all(d.join("plans")).unwrap();
    let (a, _) = (plan(&d.join("plans"), "a.dplan"), plan(&d.join("plans"), "b.dplan"));
    std::fs::create_dir_all(d.join("out")).unwrap();
    let script = |keep: bool, steps: Value| { let f = d.join("week.json"); std::fs::write(&f, json!({ "plans": ["plans/*.dplan"], "keep_going": keep, "steps": steps }).to_string()).unwrap(); s(&f) };
    let ok_steps = json!([{"update": {"status_date": "2026-11-13", "close": true}}, {"check": {"fail_on": "none"}}, {"export": "out/{name}.xlsx"}, {"pack": {"out": "out/{name}.pptx", "template": "weekly"}}, {"save": "out/{name}.dplan"}]);
    let t = cl(&["run", &script(false, ok_steps)]).unwrap();
    assert!(t.contains("a.dplan: ok") && t.contains("b.dplan: ok") && t.contains("✓ update") && t.contains("✓ save"), "{t}");
    for n in ["a.xlsx", "a.pptx", "a.dplan", "b.xlsx", "b.pptx", "b.dplan"] { assert!(d.join("out").join(n).is_file(), "{n}") }
    assert!(Doc::open(&d.join("out/a.dplan")).unwrap().p.status == NaiveDate::from_ymd_opt(2026, 11, 13));
    assert!(Doc::open(Path::new(&a)).unwrap().p.status.is_none(), "the plans themselves untouched");
    // A step that fails stops the run at the first plan; with keep_going the next plan still runs.
    let bad = json!([{"apply": {"Set": {"uid": 999999, "field": "dur", "value": "1d"}}}, {"save": true}]);
    let e = cl(&["run", &script(false, bad.clone())]).unwrap_err();
    assert!(e.0 == 2 && e.1.contains("a.dplan: error") && !e.1.contains("b.dplan"), "{e:?}");
    let e = cl(&["run", &script(true, bad), "--json"]).unwrap_err();
    let j: Value = serde_json::from_str(&e.1).unwrap();
    assert_eq!((j["files"].as_array().map(Vec::len), j["code"].as_i64(), j["files"][1]["steps"][0]["step"].as_str()), (Some(2), Some(2), Some("apply")));
    // A check that fails is exit 1 and stops its plan's later steps.
    let gate = json!([{"apply": {"IssueRules": {"rules": [{"id": 101, "metric": "health", "op": "<", "limit": 101, "severity": "High", "on": true}]}}}, {"check": {}}, {"save": "out/{name}-gated.dplan"}]);
    let e = cl(&["run", &script(true, gate)]).unwrap_err();
    assert!(e.0 == 1 && e.1.matches("check failed").count() == 2 && !d.join("out/a-gated.dplan").exists(), "{e:?}");
    // Steps never save on their own; unknown steps and keys are named.
    assert!(cl(&["run", &script(false, json!([{"baseline": {"in_place": true}}]))]).is_err_and(|e| e.1.contains("a save step saves")));
    assert!(cl(&["run", &script(false, json!([{"dance": {}}]))]).is_err_and(|e| e.1.contains("dance is not a step")));
    std::fs::write(d.join("odd.json"), r#"{"plans": [], "steps": [], "mode": 1}"#).unwrap();
    assert!(cl(&["run", &s(&d.join("odd.json"))]).is_err_and(|e| e.1.contains("unknown key mode")));
    assert!(glob(&d, "plans/*.xer").is_err() && glob(&d, "plans/?.dplan").unwrap().len() == 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_command_line_asks_which_xer_project() {
    let d = dir("xer");
    let two = format!("{}\n%T\tPROJECT\n%F\tproj_id\tproj_short_name\tplan_start_date\tclndr_id\n%R\t2\tSecond\t2026-11-02 00:00\t\n%T\tPROJWBS\n%F\twbs_id\tproj_id\tparent_wbs_id\twbs_short_name\twbs_name\tseq_num\tproj_node_flag\n%R\t20\t2\t\tSP\tSecond project\t0\tY\n%T\tTASK\n%F\ttask_id\tproj_id\twbs_id\ttask_code\ttask_name\ttask_type\ttarget_drtn_hr_cnt\n%R\t900\t2\t20\tS10\tWeld skid\tTT_Task\t16\n",
        include_str!("../tests/parity/network.xer"));
    let f = d.join("two.xer");
    std::fs::write(&f, two).unwrap();
    let f = s(&f);
    assert!(cl(&["projects", &f]).is_ok_and(|t| t.contains("Second project") && t.contains("\"activities\": 9")));
    assert!(cl(&["info", &f]).is_err_and(|e| e.1.contains("holds 2 projects") && e.1.contains("--project")));
    assert!(cl(&["info", &f, "--project", "Second"]).is_ok_and(|t| t.contains("\"tasks\":1")));
    assert!(cl(&["report", &f, "--project", "2"]).is_ok_and(|t| t.contains("not imported")));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ledger_quality_verify_and_the_figures_in_info() {
    let d = dir("ledger");
    let f = plan(&d, "p.dplan");
    assert!(cl(&["ledger", &f]).is_err_and(|e| e.0 == 2 && e.1.contains("no closed period")));
    let a = s(&d.join("a.dplan"));
    cl(&["update", &f, "--status-date", "2026-11-13", "--close", "--save", &a]).unwrap();
    cl(&["update", &a, "--status-date", "2026-11-20", "--close", "--in-place"]).unwrap();
    let j: Value = serde_json::from_str(&cl(&["ledger", &a, "--json"]).unwrap()).unwrap();
    let ps = j["periods"].as_array().unwrap();
    assert_eq!((ps.len(), ps[1]["since"].as_str(), ps[1]["state"].as_str()), (2, Some("Closed period Week ending 2026-11-13"), Some("Closed")));
    assert!(ps[1]["figs"].as_array().unwrap().iter().any(|f| f["key"] == "finish"));
    let x = s(&d.join("ledger.csv"));
    let t = cl(&["ledger", &a, "--period", "1", "--export", &x]).unwrap();
    assert!(t.contains("Week ending 2026-11-13") && std::fs::read_to_string(&x).unwrap().starts_with("Activity ID,Task,Scope"));
    assert!(cl(&["ledger", &a, "--period", "3"]).is_err_and(|e| e.0 == 2));
    // a pack for a past period
    let o = s(&d.join("w.pptx"));
    assert!(cl(&["pack", &a, &o, "--template", "weekly", "--period", "1"]).unwrap().contains("Reported for closed period 1"));
    // info carries the figures, the same text as every other output
    let i: Value = serde_json::from_str(&cl(&["info", &a]).unwrap()).unwrap();
    assert_eq!(i["figures"]["tasks"]["text"].as_str().map(|s| s.parse::<usize>().is_ok()), Some(true));
    // quality: the folder's plans side by side, a file that is not a plan listed as not read
    std::fs::write(d.join("broken.dplan"), "not json").unwrap();
    let q: Value = serde_json::from_str(&cl(&["quality", &s(&d), "--json"]).unwrap()).unwrap();
    let states: Vec<&str> = q["plans"].as_array().unwrap().iter().map(|p| p["state"].as_str().unwrap()).collect();
    assert_eq!(states.len(), 3);
    assert_eq!(q["unread"], 1);
    assert!(q["trends"].as_array().unwrap().iter().any(|t| t["periods"].as_array().unwrap().len() == 3), "a's two closed periods and now");
    // verify: the corpus folder given; a missing folder is a usage error
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/cpm");
    let md = s(&d.join("r.md"));
    assert!(cl(&["verify", &s(&corpus), "--md", &md]).unwrap().contains("self-authored · cpm"));
    assert!(std::fs::read_to_string(&md).unwrap().contains("| cpm |"));
    assert!(cl(&["verify", &s(&d.join("none"))]).is_err_and(|e| e.0 == 2));
}

// optimise: the options against today's levelling, the pick by --objective, written only when saved.
#[test]
fn optimise_finds_the_shortest_finish_and_saves_the_pick() {
    let d = dir("optimise");
    let mut p = Project::new("Crew", NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
    p.opts.level_order = crate::LevelOrder::IdOnly;
    for (i, days) in [5, 2, 5].into_iter().enumerate() { let mut t = p.new_task(&format!("T{}", i + 1), 0, days * 480); if i < 2 { t.res.push(crate::Assign { res: 1, units: 1.0, ..Default::default() }) } p.tasks.push(t) }
    let b = p.tasks[1].uid;
    p.tasks[2].preds.push(crate::Link { pred: b, kind: crate::LinkType::FS, lag: 0, pct: false, elapsed: false });
    p.resources.push(crate::Resource { uid: 1, name: "R".into(), ..Default::default() });
    let f = s(&d.join("crew.dplan"));
    write(&mut Doc::new(p), Path::new(&f), today()).unwrap();
    let j: Value = serde_json::from_str(&cl(&["optimise", &f, "--json", "--iterations", "20"]).unwrap()).unwrap();
    let opts = j["options"].as_array().unwrap();
    assert_eq!(opts.iter().map(|o| o["key"].as_str().unwrap()).collect::<Vec<_>>(), ["finish", "peak", "balanced", "levelling"]);
    assert_eq!((opts[0]["days"].as_f64(), opts[3]["days"].as_f64(), j["picked"].as_str()), (Some(0.0), Some(5.0), Some("finish")));
    assert!(j["holds"].as_array().unwrap().iter().any(|h| h["by"] == "resource" && h["resource"] == "R") && j["saved"].is_null());
    let t = cl(&["optimise", &f, "--iterations", "20"]).unwrap();
    assert!(t.contains("<- picked") && t.contains("Not saved"), "{t}");
    let out = s(&d.join("out.dplan"));
    assert!(cl(&["optimise", &f, "--objective", "balanced", "--seed", "3", "--save", &out]).unwrap().contains("Saved"));
    let q = Doc::open(Path::new(&out)).unwrap().p;
    assert_eq!((q.tasks[0].level_delay, q.optimise.as_ref().map(|o| (o.objective, o.seed))), (960, Some((crate::optimise::Objective::Balanced, 3))));
    // The settings kept in the plan are the defaults next time; bad values are usage errors.
    assert!(cl(&["optimise", &out, "--json"]).is_ok_and(|t| t.contains("\"objective\":\"balanced\"")));
    assert!(cl(&["optimise", &f, "--objective", "fastest"]).is_err_and(|e| e.0 == 2));
    assert!(cl(&["optimise", &f, "--budget", "5"]).is_err_and(|e| e.0 == 2));
}

// lob and takt: a takt train written from a spec (zones by name), then its line of balance; nothing saved unasked.
#[test]
fn takt_from_a_spec_then_the_line_of_balance() {
    let d = dir("takt");
    let mut p = Project::new("Tower", NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
    for (n, parent) in [("Level 1", 0), ("Zone A", 1), ("Zone B", 1), ("Zone C", 1)] { crate::lob::put(&mut p, crate::lob::Location { name: n.into(), parent, ..Default::default() }).unwrap(); }
    let f = s(&d.join("tower.dplan"));
    write(&mut Doc::new(p), Path::new(&f), today()).unwrap();
    assert!(cl(&["lob", &f]).unwrap().contains("No warnings"), "no tasks yet");
    let spec = s(&d.join("train.json"));
    std::fs::write(&spec, r#"{"name": "Frame", "zones": ["Zone A", "Level 1 > Zone B", 4], "takt": 5, "start": "2026-11-02", "wagons": [{"name": "Formwork", "buffer": 1}, {"name": "Rebar"}, {"name": "Concrete", "res": "Gang", "crew": 6}]}"#).unwrap();
    let j: Value = serde_json::from_str(&cl(&["takt", &f, "--spec", &spec, "--json"]).unwrap()).unwrap();
    assert_eq!((j["periods"].as_u64(), j["tasks"].as_u64(), j["links"].as_u64(), j["added"].as_u64(), j["finish"].as_str()), (Some(6), Some(13), Some(12), Some(13), Some("2026-12-11")));
    assert_eq!(j["grid"][0], json!([0, -2, 1, 2, -1, -1]));
    assert!(j["saved"].is_null());
    let t = cl(&["takt", &f, "--spec", &spec]).unwrap();
    assert!(t.contains("Zone A AbBC..\n  Zone B .AbBC.") && t.contains("Not saved"), "{t}");
    let out = s(&d.join("out.dplan"));
    assert!(cl(&["takt", &f, "--spec", &spec, "--save", &out]).unwrap().contains("Saved"));
    // Again on the saved plan: the same train (by name) is updated, nothing added.
    let j: Value = serde_json::from_str(&cl(&["takt", &out, "--spec", &spec, "--json"]).unwrap()).unwrap();
    assert_eq!((j["added"].as_u64(), j["updated"].as_u64(), j["train"].as_u64()), (Some(0), Some(13), Some(1)));
    let l: Value = serde_json::from_str(&cl(&["lob", &out, "--json", "--group", "code:Trade", "--level", "2"]).unwrap()).unwrap();
    assert_eq!(l["lines"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Formwork", "Rebar", "Concrete"]);
    assert_eq!((l["lines"][0]["rate_plan"].as_f64(), l["warnings"].as_array().unwrap().len()), (Some(0.2), 0), "three zones in 15 working days");
    let b: Value = serde_json::from_str(&cl(&["lob", &out, "--json", "--buffer", "6"]).unwrap()).unwrap();
    let w = &b["warnings"][0];
    assert_eq!((w["kind"].as_str(), w["line"].as_str(), w["location"].as_str(), w["date"].as_str()), (Some("buffer"), Some("Rebar"), Some("Level 1 › Zone A"), Some("2026-11-16")), "a takt of buffer is five days, under six");
    assert_eq!(b["warnings"].as_array().unwrap().len(), 2, "Concrete right after Rebar too");
    assert!(cl(&["lob", &out, "--group", "colour"]).is_err_and(|e| e.0 == 2));
    assert!(cl(&["takt", &f, "--spec", &s(&d.join("none.json"))]).is_err_and(|e| e.0 == 2));
    std::fs::write(&spec, r#"{"name": "Frame", "zones": ["Zone Z"], "wagons": [{"name": "X"}]}"#).unwrap();
    assert!(cl(&["takt", &f, "--spec", &spec]).is_err_and(|e| e.0 == 2 && e.1.contains("Zone Z")));
}

// link4d: the example plant's links and checks, the 4D file, and a fresh copy of the model read in (new uids).
#[test]
fn link4d_checks_exports_and_rereads_the_model() {
    let d = dir("link4d");
    let f = s(&d.join("pumps.dplan"));
    write(&mut Doc::new(crate::samples::plant(today())), Path::new(&f), today()).unwrap();
    let t = cl(&["link4d", &f]).unwrap();
    assert!(t.contains("17 objects: 17 linked (1 by hand, 16 by rules, 0 found by tag), 6 rules") && t.contains("!   Tasks with no objects: 1 tasks"), "{t}");
    let e = cl(&["link4d", &f, "--check"]).unwrap_err();
    assert_eq!(e.0, 1, "the example lists one task under Mechanical with no objects: {}", e.1);
    let out = s(&d.join("pumps.d4d.json"));
    let j: Value = serde_json::from_str(&cl(&["link4d", &f, "--json", "--export", &out]).unwrap()).unwrap();
    assert_eq!((j["linked"].as_u64(), j["rules"].as_array().map(|r| r.len()), j["exported"].as_str(), j["failed"].as_bool(), j["saved"].as_str()), (Some(17), Some(6), Some(out.as_str()), Some(false), None));
    let v = crate::link4d::read_file(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!((v["objects"].as_array().unwrap().len(), v["model"]["file"].as_str(), v["plan"].as_str()), (17, Some("pumps.dlayout"), Some("Plant construction: 4D")));
    // A fresh copy of the model beside the plan: new uids; the rules and the tank's link still find everything.
    let m = d.join("pumps.dlayout");
    std::fs::write(&m, crate::samples::SAMPLE.replace("\"uid\": \"", "\"uid\": \"n").replace("\"P-101B\"", "\"P-101C\"")).unwrap();
    let j: Value = serde_json::from_str(&cl(&["link4d", &f, "--model", &s(&m), "--json", "--save", &s(&d.join("again.dplan"))]).unwrap_or_else(|e| e.1)).unwrap();
    assert_eq!((j["linked"].as_u64(), j["found_by_tag"].as_u64(), j["changes"]["by_tag"].as_u64(), j["changes"]["added"].as_u64(), j["changes"]["removed"].as_u64(), j["model"]["file"].as_str()), (Some(17), Some(1), Some(16), Some(1), Some(1), Some("pumps.dlayout")), "P-101B became P-101C with a new uid: one added, one removed; relative to the plan");
    assert!(j["saved"].as_str().is_some_and(|x| x.ends_with("again.dplan")));
    let t = cl(&["link4d", &s(&d.join("again.dplan"))]).unwrap();
    assert!(t.contains("1 found by tag"), "{t}");
    assert!(cl(&["link4d", &f, "--model", &s(&d.join("none.dlayout"))]).is_err_and(|e| e.0 == 2));
    let blank = plan(&d, "blank.dplan");
    assert!(cl(&["link4d", &blank]).unwrap().contains("not linked to a model"));
    assert!(cl(&["link4d", &blank, "--export", &out]).is_err_and(|e| e.0 == 2 && e.1.contains("not linked")));
}
