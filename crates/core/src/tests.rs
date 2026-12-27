use crate::{cal::{at, date_of, WorkCal, DAY}, doc::{self, copy, Doc, Op}, progin, fields::Calc, load, parse, sched::schedule, *};
use chrono::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}
const H: i64 = 60;
const D: i64 = 480;

/// Leaf tasks with (working days, preds) on the standard calendar starting Monday 2 Nov 2026.
fn plan(rows: &[(i64, &str)]) -> Project {
    let mut p = Project::new("T", d(2026, 11, 2));
    for (i, &(dur, _)) in rows.iter().enumerate() {
        let t = p.new_task(&format!("T{}", i + 1), 0, dur * D);
        p.tasks.push(t);
    }
    let ids: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
    for (t, &(_, pr)) in p.tasks.iter_mut().zip(rows) {
        t.preds = parse::preds(pr, &ids, D).unwrap();
    }
    p
}

/// "dd hh:mm" of an instant, for readable assertions.
fn when(t: i64) -> String {
    format!("{} {:02}:{:02}", date_of(t).format("%d"), t.rem_euclid(DAY) / 60, t.rem_euclid(60))
}

fn op(doc: &mut Doc, o: Op) -> Result<(), String> {
    doc.apply(o, "%d-%b-%y")
}

#[test]
fn calendar_arithmetic() {
    let c = WorkCal::new(&Calendar::standard("S"));
    let mon = at(d(2026, 11, 2));
    assert_eq!(when(c.next_start(mon)), "02 08:00");
    assert_eq!(when(c.add(mon + 8 * H, 5 * H)), "02 14:00"); // lunch skipped
    assert_eq!(when(c.add(mon + 8 * H, 5 * D)), "06 17:00");
    assert_eq!(when(c.add(at(d(2026, 11, 6)) + 17 * H, 1)), "09 08:01"); // over the weekend
    assert_eq!(when(c.sub(at(d(2026, 11, 9)) + 8 * H, H)), "06 16:00");
    assert_eq!(c.between(mon, mon + 7 * DAY), 5 * D);
    assert_eq!(when(c.prev_end(at(d(2026, 11, 9)))), "06 17:00");
    let mut hol = Calendar::standard("H");
    hol.exceptions.push(Exception { name: "Holiday".into(), from: d(2026, 11, 3), to: d(2026, 11, 4), hours: vec![] });
    let c = WorkCal::new(&hol);
    assert_eq!(when(c.add(mon + 8 * H, 2 * D)), "05 17:00");
}

#[test]
fn forward_backward_and_float() {
    // 1 → 2 → 4 and 1 → 3 → 4; 3 is shorter so it has float.
    let p = plan(&[(2, ""), (5, "1"), (2, "1"), (1, "2,3")]);
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.es[1]), "04 08:00");
    assert_eq!(when(s.ef[1]), "10 17:00");
    assert_eq!(when(s.es[3]), "11 08:00");
    assert_eq!(s.tf, vec![0, 0, 3 * D, 0]);
    assert_eq!(s.ff[2], 3 * D);
}

#[test]
fn link_types_lags_and_hours() {
    let mut p = plan(&[(4, ""), (3, "1SS+2d"), (3, "1FF"), (2, "1FS-1d"), (0, "1")]);
    p.tasks[1].preds[0].lag = 4 * H; // SS+4h
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.es[1]), "02 13:00");
    assert_eq!(when(s.ef[2]), "05 17:00");
    assert_eq!(when(s.es[3]), "05 08:00");
    assert_eq!(when(s.es[4]), "05 17:00"); // a milestone sits at its predecessor's finish
}

#[test]
fn constraints_deadlines_and_alap() {
    let mut p = plan(&[(2, ""), (2, "1"), (1, "")]);
    p.tasks[0].constraint = Constraint::SNET;
    p.tasks[0].cdate = Some(d(2026, 11, 4));
    p.tasks[1].deadline = Some(d(2026, 11, 6));
    p.tasks[2].constraint = Constraint::ALAP;
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.es[0]), "04 08:00");
    assert_eq!(when(s.ef[1]), "09 17:00");
    assert_eq!(s.tf[1], -D); // a missed deadline gives negative float
    assert_eq!(when(s.es[2]), "09 08:00"); // as late as possible
    p.tasks[0].constraint = Constraint::MFO;
    p.tasks[0].cdate = Some(d(2026, 11, 3));
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.ef[0]), "03 17:00");
}

#[test]
fn task_calendars_summary_links_and_inactive() {
    let mut p = plan(&[(0, ""), (2, ""), (2, "2"), (1, "1"), (3, "")]);
    p.calendars.push(Calendar::full("24 Hours"));
    p.tasks[1].level = 1;
    p.tasks[2].level = 1;
    p.tasks[2].cal = Some("24 Hours".into());
    p.tasks[4].inactive = true;
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.ef[2]), "04 09:00"); // 16 working hours on a 24-hour calendar
    assert_eq!(when(s.es[3]), "04 09:00"); // the link from the summary waits for all its tasks
    assert_eq!(s.finish, s.ef[3]); // the inactive task does not extend the project
    p.tasks[1].preds = vec![Link { pred: p.tasks[0].uid, kind: LinkType::FS, lag: 0, pct: false, elapsed: false }];
    assert!(schedule(&p).err().unwrap().contains("own summary"));
}

#[test]
fn progress_against_the_status_date() {
    let mut p = plan(&[(4, ""), (4, "1"), (2, "")]);
    p.status = Some(d(2026, 11, 4));
    p.tasks[0].act_start = Some(d(2026, 11, 2));
    p.tasks[0].pct = 50.0;
    p.tasks[2].act_start = Some(d(2026, 11, 2));
    p.tasks[2].act_finish = Some(d(2026, 11, 3));
    p.tasks[2].pct = 100.0;
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.ef[0]), "06 17:00"); // 2 days remain after the status date
    assert_eq!(when(s.ef[2]), "03 17:00");
    let mut doc = Doc::new(p);
    let uid = doc.p.tasks[1].uid;
    op(&mut doc, Op::Set { uid, field: "pct".into(), value: "100".into() }).unwrap();
    assert!(doc.p.tasks[1].act_start.is_some() && doc.p.tasks[1].act_finish.is_some());
    op(&mut doc, Op::Set { uid, field: "pct".into(), value: "0".into() }).unwrap();
    assert!(doc.p.tasks[1].act_start.is_none());
    let u0 = doc.p.tasks[0].uid;
    op(&mut doc, Op::MarkOnTrack { uids: vec![u0, uid] }).unwrap();
    assert_eq!(doc.p.tasks[1].pct, 0.0);
}

#[test]
fn edits_undo_and_cycles() {
    let mut doc = Doc::new(plan(&[(1, ""), (1, "1"), (1, ""), (1, "")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    assert!(op(&mut doc, Op::Set { uid: u[0], field: "preds".into(), value: "2".into() }).unwrap_err().contains("Circular"));
    op(&mut doc, Op::Set { uid: u[0], field: "dur".into(), value: "2w".into() }).unwrap();
    assert_eq!((doc.p.tasks[0].dur, doc.p.tasks[0].unit), (10 * D, Unit::W));
    doc.undo();
    assert_eq!(doc.p.tasks[0].dur, D);
    doc.redo();
    op(&mut doc, Op::Indent { uids: vec![u[1], u[2]] }).unwrap();
    assert!(doc.p.is_summary(0));
    assert!(doc.p.tasks[1].preds.is_empty()); // a link to its own new summary is dropped
    assert!(doc.p.tasks[0].preds.is_empty());
    op(&mut doc, Op::Outdent { uids: vec![u[1], u[2]] }).unwrap();
    op(&mut doc, Op::Move { uids: vec![u[3]], up: true }).unwrap();
    assert_eq!(doc.p.tasks[2].uid, u[3]);
    op(&mut doc, Op::Move { uids: vec![u[3]], up: false }).unwrap();
    assert_eq!(doc.p.tasks[3].uid, u[3]);
    op(&mut doc, Op::Set { uid: u[1], field: "preds".into(), value: "1".into() }).unwrap();
    let clip = copy(&doc.p, &[u[0], u[1]]);
    op(&mut doc, Op::Paste { at: 4, tasks: clip }).unwrap();
    assert_eq!(doc.p.tasks.len(), 6);
    assert_eq!(doc.p.tasks[5].preds[0].pred, doc.p.tasks[4].uid); // links inside the copy follow it
    op(&mut doc, Op::Set { uid: u[2], field: "finish".into(), value: "2026-11-06".into() }).unwrap();
    assert_eq!(doc.p.tasks[2].dur, 5 * D);
    op(&mut doc, Op::Delete { uids: vec![u[0]] }).unwrap();
    assert!(doc.p.tasks.iter().all(|t| t.preds.iter().all(|l| l.pred != u[0])));
}

#[test]
fn resources_costs_and_baseline() {
    let mut doc = Doc::new(plan(&[(2, ""), (3, "")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::ResInsert { name: "Concrete".into() }).unwrap();
    let m = doc.p.resources[0].uid;
    op(&mut doc, Op::ResSet { uid: m, field: "kind".into(), value: "Material".into() }).unwrap();
    op(&mut doc, Op::ResSet { uid: m, field: "rate".into(), value: "50".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[0], field: "res".into(), value: "Engineer[50%], Concrete[12]".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[1], field: "res".into(), value: "Engineer".into() }).unwrap();
    let e = doc.p.resources[1].uid;
    op(&mut doc, Op::ResSet { uid: e, field: "rate".into(), value: "100".into() }).unwrap();
    let s = schedule(&doc.p).unwrap();
    let l = load::compute(&doc.p, &s);
    assert_eq!(l.work[0], 8.0 * H as f64); // 2 days at 50%
    assert_eq!(l.cost[0], 800.0 + 600.0);
    assert!(l.over[1]); // both tasks run on the same days
    assert_eq!(parse::fmt_res(&doc.p.tasks[0].res, &doc.p), "Engineer[50%], Concrete[12]");
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    op(&mut doc, Op::Set { uid: u[0], field: "dur".into(), value: "4d".into() }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 1));
    assert_eq!(c.text(0, "vfinish"), "2 days");
    assert_eq!(c.text(0, "cost"), "$2,200.00");
    let w = load::workload(&doc.p, &schedule(&doc.p).unwrap(), true);
    assert_eq!(w.rows[0].load[0], 16.0 + 24.0);
}

#[test]
fn calendars_and_project_settings() {
    let mut doc = Doc::new(plan(&[(1, "")]));
    let mut c = Calendar::standard("Site");
    c.week[5] = vec![(480, 720)];
    op(&mut doc, Op::CalPut { old: None, cal: c.clone() }).unwrap();
    let u0 = doc.p.tasks[0].uid;
    op(&mut doc, Op::Set { uid: u0, field: "cal".into(), value: "Site".into() }).unwrap();
    c.name = "Site 6-day".into();
    op(&mut doc, Op::CalPut { old: Some("Site".into()), cal: c }).unwrap();
    assert_eq!(doc.p.tasks[0].cal.as_deref(), Some("Site 6-day"));
    assert!(op(&mut doc, Op::CalDelete { name: "Standard".into() }).is_err());
    op(&mut doc, Op::Project { name: "P".into(), start: "2026-11-02".into(), status: "".into(), calendar: "Site 6-day".into(), day_hours: 10.0, manual_default: true }).unwrap();
    assert_eq!(doc.p.day_min, 600);
    op(&mut doc, Op::Insert { at: 1, name: "M".into(), ms: false }).unwrap();
    assert!(doc.p.tasks[1].manual);
}

#[test]
fn quick_add_and_rows() {
    let mut doc = Doc::new(plan(&[(1, "")]));
    op(&mut doc, Op::QuickAdd { at: 1, text: "Pour slab 5d after 1 @Site Crew[50%] by 20-Nov-26".into() }).unwrap();
    let t = &doc.p.tasks[1];
    assert_eq!((t.name.as_str(), t.dur, t.preds.len(), t.deadline), ("Pour slab", 5 * D, 1, Some(d(2026, 11, 20))));
    assert_eq!(doc.p.resources[0].name, "Site Crew");
    let rows = vec![vec![("name".into(), "A".into()), ("dur".into(), "3h".into())], vec![("name".into(), "B".into()), ("preds".into(), "1, 2".into())]];
    op(&mut doc, Op::InsertRows { at: 1, rows }).unwrap();
    assert_eq!(doc.p.tasks[1].dur, 3 * H);
    // IDs typed with new rows are the ones shown before the insert: 2 was "Pour slab", now row 4.
    assert_eq!(doc.p.tasks[2].preds.iter().map(|l| l.pred).collect::<Vec<_>>(), vec![doc.p.tasks[0].uid, doc.p.tasks[3].uid]);
}

#[test]
fn parsing() {
    assert_eq!(parse::dur("3", D), Ok((3 * D, Unit::D)));
    assert_eq!(parse::dur("2 wks", D), Ok((10 * D, Unit::W)));
    assert_eq!(parse::dur("4h", D), Ok((4 * H, Unit::H)));
    assert!(parse::dur("x", D).is_err());
    assert_eq!(parse::fmt_dur(12 * H, Unit::D, D), "1.5 days");
    assert_eq!(parse::date("24-Oct-26"), Ok(d(2026, 10, 24)));
    assert_eq!(parse::date_in("10/24/2026", "%m/%d/%Y"), Ok(d(2026, 10, 24)));
    let ls = parse::preds("2SS+3d, 1; 3ff-4h", &[10, 20, 30], D).unwrap();
    assert_eq!((ls[0].pred, ls[0].kind, ls[0].lag), (20, LinkType::SS, 3 * D));
    assert_eq!((ls[2].kind, ls[2].lag), (LinkType::FF, -4 * H));
    assert!(parse::preds("9", &[1], D).is_err());
    let ids = [(10, 1), (20, 2), (30, 3)].into_iter().collect();
    assert_eq!(parse::fmt_preds(&ls, &ids, D), "2SS+3d, 1, 3FF-4h");
    assert_eq!(parse::constraint("start no earlier than"), Ok(Constraint::SNET));
    let eur = Currency { code: "EUR".into(), symbol: "€".into(), decimals: 2, after: true };
    assert_eq!(fields::money(1234567.5, &eur), "1,234,567.50 €");
    assert_eq!(fields::money(-12.0, &Currency { decimals: 0, ..Currency::default() }), "-$12");
}

#[test]
fn templates_and_old_files() {
    for t in crate::templates::TEMPLATES {
        let p = crate::templates::build(t, d(2026, 11, 2));
        assert!(Calc::new(&p, "%d-%b-%y", d(2026, 11, 1)).error.is_none(), "{}", t.id);
        let back = Project::from_json(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }
    let v1 = r#"{"format":1,"name":"Old","start":"2026-11-02","calendar":{"name":"Standard","week":[true,true,true,true,true,false,false],"holidays":["2026-11-03"]},
        "tasks":[{"uid":1,"name":"A","dur":2,"snet":"2026-11-02"},{"uid":2,"name":"B","dur":1,"preds":[{"pred":1,"kind":"FS","lag":1}]}],"next_uid":3}"#;
    let p = Project::from_json(v1).map_err(|e| e.to_string()).unwrap();
    assert_eq!((p.tasks[0].dur, p.tasks[0].constraint, p.tasks[1].preds[0].lag), (2 * D, Constraint::SNET, D));
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.ef[0]), "04 17:00"); // the holiday carried over
}

fn rich() -> Project {
    let mut p = crate::templates::build(&crate::templates::TEMPLATES[0], d(2026, 11, 2));
    p.calendars[0].exceptions.push(Exception { name: "Holiday".into(), from: d(2026, 12, 24), to: d(2026, 12, 25), hours: vec![] });
    p.calendars.push(Calendar::full("24 Hours"));
    p.tasks[16].cal = Some("24 Hours".into());
    p.tasks[2].constraint = Constraint::SNET;
    p.tasks[2].cdate = Some(d(2026, 11, 5));
    p.tasks[1].pct = 100.0;
    p.tasks[1].act_start = Some(d(2026, 11, 2));
    p.tasks[1].act_finish = Some(d(2026, 11, 3));
    let mut doc = Doc::new(p);
    let u = doc.p.tasks[9].uid;
    op(&mut doc, Op::Set { uid: u, field: "res".into(), value: "CAD Designer, Design Engineer[50%]".into() }).unwrap();
    doc.p
}

fn same_schedule(a: &Project, b: &Project) {
    let (sa, sb) = (schedule(a).unwrap(), schedule(b).unwrap());
    assert_eq!(a.tasks.len(), b.tasks.len());
    assert_eq!(when(sa.finish), when(sb.finish));
    assert_eq!(a.tasks.iter().map(|t| t.preds.len()).sum::<usize>(), b.tasks.iter().map(|t| t.preds.len()).sum::<usize>());
    assert_eq!(a.resources.len(), b.resources.len());
}

#[test]
fn exchange_round_trips() {
    let p = rich();
    let dir = std::env::temp_dir().join(format!("datum-io-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["xml", "xer"] {
        let f = dir.join(format!("plan.{ext}"));
        crate::io::export(&p, &f, "%d-%b-%y", d(2026, 11, 1), &[]).unwrap();
        let crate::io::Imported::Plan(q, _) = crate::io::import(&f).unwrap() else { panic!("{ext} should import as a plan") };
        same_schedule(&p, &q);
        assert_eq!(q.tasks[1].act_finish, Some(d(2026, 11, 3)), "{ext}");
        assert!(q.calendars.iter().any(|c| c.exceptions.iter().any(|e| e.from == d(2026, 12, 24))), "{ext}");
    }
    for ext in ["csv", "xlsx"] {
        let f = dir.join(format!("plan.{ext}"));
        crate::io::export(&p, &f, "%d-%b-%y", d(2026, 11, 1), &[]).unwrap();
        let crate::io::Imported::Table(t) = crate::io::import(&f).unwrap() else { panic!("{ext} should import as a table") };
        assert!(t.guess.contains(&"name".to_string()) && t.guess.contains(&"preds".to_string()), "{ext}: {:?}", t.guess);
        let (q, bad) = crate::io::table::to_project(&t, &t.guess, "Q", d(2026, 11, 2), "%d-%b-%y").unwrap();
        assert_eq!(bad, 0, "{ext}");
        assert_eq!(q.tasks.len(), p.tasks.len());
        assert!(q.is_summary(0) && q.tasks[3].dur == 0);
        assert_eq!(q.tasks[10].preds[0].kind, LinkType::SS);
    }
    // Codes as IDs, and headers that look alike.
    let f = dir.join("codes.csv");
    std::fs::write(&f, "Activity,Description,Days,Depends on,Who\nA1,Survey,3,,Surveyor\nA2,Design,5,A1,Engineer\nA10,Build,8,\"A2SS+2d, A1\",Crew[200%]\n").unwrap();
    let crate::io::Imported::Table(t) = crate::io::import(&f).unwrap() else { panic!() };
    assert_eq!(t.guess, ["id", "name", "dur", "preds", "res"]);
    let (q, bad) = crate::io::table::to_project(&t, &t.guess, "Q", d(2026, 11, 2), "%d-%b-%y").unwrap();
    assert_eq!((bad, q.tasks[2].preds.len(), q.tasks[2].preds[0].kind), (0, 2, LinkType::SS));
    std::fs::remove_dir_all(dir).ok();
}

// ---------- 0.3 engine ----------

#[test]
fn elapsed_pct_lags_splits_and_from_finish() {
    let mut p = plan(&[(10, ""), (2, "1SS+50%"), (2, "")]);
    let (m, _, e) = parse::dur_any("2ed", D).unwrap();
    (p.tasks[2].dur, p.tasks[2].elapsed) = (m, e);
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.es[1]), "09 08:00"); // half of task 1's ten days later
    assert_eq!(when(s.ef[2]), "04 08:00"); // two days around the clock
    p.tasks[1].splits = vec![(D, D)];
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.ef[1]), "11 17:00"); // a one-day pause inside the work
    assert_eq!(parse::fmt_preds(&p.tasks[1].preds, &[(p.tasks[0].uid, 1)].into_iter().collect(), D), "1SS+50%");
    p.opts.from_finish = true;
    p.opts.finish_date = Some(d(2026, 11, 30));
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.ef[0]), "30 17:00");
}

#[test]
fn level_of_effort_progress_logic_and_longest_path() {
    let mut p = plan(&[(5, ""), (3, "1"), (0, "1SS"), (2, "")]);
    p.tasks[3].preds = parse::preds("2FF", &p.tasks.iter().map(|t| t.uid).collect::<Vec<_>>(), D).unwrap();
    p.tasks[2].act_type = ActType::Loe;
    p.tasks[2].preds = vec![Link { pred: p.tasks[0].uid, kind: LinkType::SS, lag: 0, pct: false, elapsed: false }];
    p.tasks[3].preds.clear();
    let ids: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
    p.tasks[2].dur = 0;
    p.tasks.push(Task { uid: 99, name: "after LOE".into(), dur: D, preds: parse::preds("3", &ids, D).unwrap(), ..Default::default() });
    let s = schedule(&p).unwrap();
    assert_eq!(when(s.es[2]), "02 08:00");
    assert_eq!(when(s.ef[2]), "02 08:00"); // a level of effort only reaches its successors' needs…
    assert_eq!(when(s.es[4]), "02 08:00"); // …and never drives them
    assert!(s.lp[0] && s.lp[1] && !s.lp[3]);

    // Out-of-sequence progress: task 2 started before task 1 finished.
    let mut p = plan(&[(4, ""), (4, "1")]);
    p.status = Some(d(2026, 11, 3));
    p.tasks[1].act_start = Some(d(2026, 11, 2));
    p.tasks[1].pct = 50.0;
    assert_eq!(when(schedule(&p).unwrap().ef[1]), "11 17:00"); // retained logic waits for task 1 (which cannot start before the status date)
    p.opts.retained = false;
    assert_eq!(when(schedule(&p).unwrap().ef[1]), "05 17:00"); // progress override does not
}

#[test]
fn leveling_and_task_types() {
    let mut doc = Doc::new(plan(&[(2, ""), (3, ""), (1, "")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    for &uid in &u[..2] {
        op(&mut doc, Op::Set { uid, field: "res".into(), value: "Welder".into() }).unwrap();
    }
    op(&mut doc, Op::Level { uids: vec![], clear: false }).unwrap();
    let s = schedule(&doc.p).unwrap();
    assert!(!load::compute(&doc.p, &s).over.iter().any(|&o| o));
    assert!(s.es[1] >= s.ef[0] || s.es[0] >= s.ef[1]);
    op(&mut doc, Op::Level { uids: vec![], clear: true }).unwrap();
    assert!(doc.p.tasks.iter().all(|t| t.level_delay == 0));

    // Fixed work: two people halve the duration; fixed duration keeps it.
    op(&mut doc, Op::Set { uid: u[1], field: "type".into(), value: "Fixed Work".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[1], field: "res".into(), value: "Welder, Fitter".into() }).unwrap();
    assert_eq!(doc.p.tasks[1].dur, 3 * D / 2);
    op(&mut doc, Op::Set { uid: u[0], field: "res".into(), value: "Welder, Fitter".into() }).unwrap();
    assert_eq!(doc.p.tasks[0].dur, 2 * D);
    op(&mut doc, Op::Set { uid: u[0], field: "work".into(), value: "8".into() }).unwrap();
    assert_eq!(doc.p.tasks[0].res[0].units, 0.25); // 8h over 2 days with two people
    // Custom fields, codes, risks and steps.
    op(&mut doc, Op::Set { uid: u[2], field: "c:number1".into(), value: "12.5".into() }).unwrap();
    assert_eq!(doc.p.tasks[2].custom["number1"], serde_json::json!(12.5));
    op(&mut doc, Op::CodeDef { old: None, def: Some(CodeDef { name: "Discipline".into(), scope: String::new(), values: vec![CodeValue { value: "MECH".into(), ..Default::default() }] }) }).unwrap();
    assert!(op(&mut doc, Op::Set { uid: u[2], field: "code:Discipline".into(), value: "CIVIL".into() }).is_err());
    op(&mut doc, Op::Set { uid: u[2], field: "code:Discipline".into(), value: "MECH".into() }).unwrap();
    op(&mut doc, Op::TaskList { uid: u[2], field: "steps".into(), value: serde_json::json!([{"name": "a", "weight": 3, "done": true}, {"name": "b", "weight": 1}]) }).unwrap();
    assert_eq!(doc.p.tasks[2].phys, 75);
    op(&mut doc, Op::Risk { id: 0, risk: Some(Risk { name: "Late steel".into(), prob: 3, impact: 4, ..Default::default() }) }).unwrap();
    assert_eq!(doc.p.risks[0].id, 1);
    assert!(doc.p.tasks.iter().all(|t| t.code.starts_with('A') || t.code.is_empty()));
}

struct Row1(std::collections::HashMap<&'static str, crate::formula::F>);
impl crate::formula::Ctx for Row1 {
    fn field(&self, n: &str) -> Option<crate::formula::F> { self.0.get(n.to_lowercase().as_str()).cloned() }
    fn now(&self) -> i64 { at(d(2026, 11, 2)) }
    fn work_between(&self, a: i64, b: i64) -> i64 { WorkCal::new(&Calendar::standard("S")).between(a, b) }
    fn work_add(&self, a: i64, m: i64) -> i64 { WorkCal::new(&Calendar::standard("S")).add(a, m) }
}

#[test]
fn formulas() {
    use crate::formula::{eval, parse as fp, F};
    let row = Row1([("duration", F::Num(960.0)), ("finish", F::Date(at(d(2026, 11, 6)))), ("baseline finish", F::Date(at(d(2026, 11, 4)))), ("name", F::Str("Pump".into()))].into_iter().collect());
    let ev = |s: &str| eval(&fp(s).unwrap(), &row).unwrap();
    assert_eq!(ev("[Duration] / 480"), F::Num(2.0));
    assert_eq!(ev(r#"IIf([Finish] > [Baseline Finish], "Late", "On time")"#), F::Str("Late".into()));
    assert_eq!(ev("[Finish] - [Baseline Finish]"), F::Num(2.0));
    assert_eq!(ev("ProjDateDiff([Baseline Finish], [Finish]) / 60"), F::Num(16.0));
    assert_eq!(ev(r#"Switch([Duration] > 1000, "Long", [Duration] > 100, "Medium")"#), F::Str("Medium".into()));
    assert_eq!(ev(r#"UCase(Left([Name], 2)) & "-" & 7 Mod 4"#), F::Str("PU-3".into()));
    assert_eq!(ev("Not (1 > 2) And 3 >= 3"), F::Bool(true));
    assert!(fp("IIf(1, 2").is_err() && fp("Foo(1)").is_err());
    assert!(eval(&fp("1 / 0").unwrap(), &row).is_err());
}

#[test]
fn fields_earned_value_queries_and_checks() {
    use crate::query::{Filter, Query, Rule};
    let mut doc = Doc::new(plan(&[(0, ""), (2, ""), (4, "2"), (0, "3")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::Indent { uids: vec![u[1], u[2]] }).unwrap();
    op(&mut doc, Op::Set { uid: u[0], field: "name".into(), value: "Phase".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[1], field: "fixedcost".into(), value: "1000".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[2], field: "fixedcost".into(), value: "2000".into() }).unwrap();
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    op(&mut doc, Op::Set { uid: u[1], field: "pct".into(), value: "100".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[2], field: "pct".into(), value: "25".into() }).unwrap();
    // Status at the end of Wednesday: task 2 (Mon–Tue) done, task 3 one day in of four.
    op(&mut doc, Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-11-04") }).unwrap();
    let def = CustomDef { key: "number1".into(), alias: "Double cost".into(), formula: "[Cost] * 2".into(), ..CustomDef::default() };
    op(&mut doc, Op::FieldDef { def }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 1));
    assert_eq!((c.val(1, "bcws").num(), c.val(2, "bcws").num()), (1000.0, 500.0));
    assert_eq!((c.val(0, "bcwp").num(), c.val(0, "bac").num()), (1500.0, 3000.0));
    assert_eq!(c.text(0, "spi"), "1");
    assert_eq!(c.text(1, "c:number1"), "2000");
    assert_eq!(c.key_of("Double cost").as_deref(), Some("c:number1"));
    assert_eq!(c.text(0, "pct"), "50%"); // weighted by duration: (2×100 + 4×25) / 6
    // Filters keep the summary of matching tasks; sorting keeps the outline.
    let q = |f: Filter, sort: Vec<(String, bool)>| c.grid(&Query { cols: vec!["name".into(), "Duration".into()], filter: f, sort, ..Query::default() });
    let crit = Filter { rules: vec![Rule { field: "Milestone".into(), test: "equals".into(), value: "Yes".into(), ..Rule::default() }], summaries: true, ..Filter::default() };
    let g = q(crit, vec![]);
    assert_eq!(g.rows.iter().map(|r| r.cells[0].as_str()).collect::<Vec<_>>(), ["T4"]);
    let g = q(Filter::default(), vec![("dur".into(), true)]);
    assert_eq!(g.rows.iter().map(|r| r.cells[0].as_str()).collect::<Vec<_>>(), ["Phase", "T3", "T2", "T4"]);
    assert_eq!(g.cols[1].name, "Duration");
    let grouped = c.grid(&Query { cols: vec!["name".into()], group: vec!["milestone".into()], ..Query::default() });
    assert_eq!(grouped.rows.iter().map(|r| (r.kind, r.cells[0].as_str())).collect::<Vec<_>>(), [("group", "Milestone: No"), ("task", "T2"), ("task", "T3"), ("group", "Milestone: Yes"), ("task", "T4")]);
    let checks = crate::check::run(&c, &Default::default());
    let logic = checks.iter().find(|k| k.key == "logic").unwrap();
    assert_eq!((logic.count, logic.pass), (0, true));
    assert!(checks.iter().find(|k| k.key == "resources").is_some_and(|k| k.count == 0 && k.pass));
    let net = crate::network::layout(&c, &[1, 2, 3]);
    assert_eq!(net.nodes.iter().map(|n| n.col).collect::<Vec<_>>(), [0, 1, 2]);
    let curve = crate::report::curve(&c, "week");
    assert_eq!(curve.planned.iter().sum::<f64>().round(), 3000.0);
    assert_eq!(c.summary().tasks, 3);
    let html = crate::io::formats::html(&c, &["name".into(), "cost".into()]);
    assert!(html.contains("$3,000.00") && html.contains("T3"));
    assert!(crate::io::formats::pmxml(&c).contains("<Relationship>"));
}

#[test]
fn excel_formula_columns_sheets_and_periods() {
    let mut doc = Doc::new(plan(&[(5, ""), (5, "1"), (0, "2")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    op(&mut doc, Op::Cells { cells: vec![(u[0], "pct".into(), "100".into()), (u[1], "pct".into(), "40".into()), (u[1], "dur".into(), "oops".into())] }).unwrap();
    let def = |key: &str, alias: &str, f: &str| Op::FieldDef { def: CustomDef { key: key.into(), alias: alias.into(), formula: f.into(), ..CustomDef::default() } };
    op(&mut doc, def("number1", "Days left", "=[Duration]*(100-[% Complete])/100")).unwrap();
    op(&mut doc, def("text1", "Health", r#"=IF([Days left]>2,"Watch","OK")"#)).unwrap();
    op(&mut doc, def("date1", "Due", "=WORKDAY([Finish],2)")).unwrap();
    assert!(op(&mut doc, def("number2", "", "=[No such field]+1")).is_err());
    op(&mut doc, Op::Title { key: "dur".into(), title: "Days".into() }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 1));
    assert_eq!((c.text(0, "c:number1"), c.text(1, "c:number1")), ("0".to_string(), "3".to_string()));
    assert_eq!((c.text(0, "c:text1"), c.text(1, "c:text1")), ("OK".to_string(), "Watch".to_string()));
    assert_eq!(c.text(0, "c:date1"), "10-Nov-26"); // Fri 6 Nov + 2 working days
    assert_eq!(c.name("dur"), "Days");
    op(&mut doc, def("number3", "Progress variance", "=[% Complete]-[Baseline % Complete]")).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 1));
    assert_eq!(c.text(0, "c:number3"), "0"); // no status date: measured when the progress was made, as the dashboard does
    // A spreadsheet tab reading the Plan sheet.
    let sheet = SheetData { name: "Calc".into(), ..Default::default() };
    op(&mut doc, Op::Sheet { k: None, sheet: Some(sheet) }).unwrap();
    op(&mut doc, Op::SheetCells { k: 0, cells: vec![("A1".into(), "=SUM(Plan!F2:F4)".into()), ("b1".into(), "=A1*2".into()), ("C1".into(), "hello".into())], fmt: None }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 1));
    let v = crate::sheet::sheet_view(&c, 0).unwrap();
    assert_eq!(v.cells.iter().map(|x| x.2.as_str()).collect::<Vec<_>>(), ["10", "20", "hello"]);
    // Weekly periods end on Fridays; the S-curve reaches 100% planned.
    op(&mut doc, Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-11-10") }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 1));
    let ends = crate::report::period_ends(&c, "week");
    assert_eq!(date_of(ends[0] * DAY), d(2026, 11, 6));
    let sc = crate::report::scurve(&c, "week", "duration", None);
    assert!((sc.planned.last().unwrap() - 100.0).abs() < 1e-6);
    let r = crate::report::period_report(&c, "week", None);
    assert_eq!(r.to, ends[1]);
    assert!(r.actual > 50.0 && r.actual < 80.0, "{}", r.actual);
    assert_eq!(r.milestones.len(), 1);
}

#[test]
fn recurring_tasks_and_excel_export_with_formulas() {
    let mut doc = Doc::new(plan(&[(2, "")]));
    op(&mut doc, Op::Recurring { at: 1, name: "Site meeting".into(), dur: "2h".into(), every: "week".into(), interval: 1, count: 4, start: "2026-11-04".into() }).unwrap();
    let p = &doc.p;
    assert_eq!(p.tasks.len(), 6);
    assert_eq!((p.tasks[1].name.as_str(), p.tasks[5].name.as_str(), p.tasks[5].level), ("Site meeting", "Site meeting 4", 1));
    let s = schedule(p).unwrap();
    assert_eq!(date_of(s.es[5]), d(2026, 11, 25));
    let codes: std::collections::HashSet<&str> = p.tasks.iter().map(|t| t.code.as_str()).collect();
    assert_eq!(codes.len(), 6, "Activity IDs stay unique");
    let def = CustomDef { key: "number1".into(), alias: "Double".into(), formula: "=[Duration]*2".into(), ..CustomDef::default() };
    op(&mut doc, Op::FieldDef { def }).unwrap();
    op(&mut doc, Op::Sheet { k: None, sheet: Some(SheetData { name: "Calc".into(), ..Default::default() }) }).unwrap();
    op(&mut doc, Op::SheetCells { k: 0, cells: vec![("A1".into(), "=SUM(Plan!F2:F7)".into())], fmt: None }).unwrap();
    let f = std::env::temp_dir().join(format!("dp-fx-{}.xlsx", std::process::id()));
    crate::io::export(&doc.p, &f, "%d-%b-%y", d(2026, 11, 1), &["name".into(), "dur".into(), "c:number1".into()]).unwrap();
    let bytes = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_file(&f);
    let mut formulas = Vec::new();
    // The sheet XML is deflated inside the zip; check through calamine that the formula is there.
    use calamine::{open_workbook_auto, Reader};
    let tmp = std::env::temp_dir().join(format!("dp-fx2-{}.xlsx", std::process::id()));
    std::fs::write(&tmp, &bytes).unwrap();
    let mut wb = open_workbook_auto(&tmp).unwrap();
    let fx = wb.worksheet_formula("Tasks").unwrap();
    formulas.extend(fx.used_cells().map(|(_, _, f)| f.clone()));
    assert!(formulas.iter().any(|f| f.contains("B2*2")), "{formulas:?}");
    assert!(wb.sheet_names().contains(&"Plan".to_string()) && wb.sheet_names().contains(&"Calc".to_string()));
    let _ = std::fs::remove_file(&tmp);
}

// Typed dates follow the plan's date format; Text keeps what was typed; a merge shrinks with deleted
// rows; a change to the tab's layout never undoes a cell edit.
#[test]
fn sheet_cells_keep_what_was_typed() {
    let mut doc = Doc::new(plan(&[(2, "")]));
    op(&mut doc, Op::Sheet { k: None, sheet: Some(SheetData { name: "S".into(), merges: vec!["B2:C4".into()], ..Default::default() }) }).unwrap();
    op(&mut doc, Op::SheetCells { k: 0, cells: vec![("A1".into(), "13/01/2026".into()), ("A2".into(), "=A1+1".into()), ("A3".into(), "001".into())], fmt: None }).unwrap();
    op(&mut doc, Op::SheetCells { k: 0, cells: vec![("A3".into(), String::new())], fmt: Some("@".into()) }).unwrap();
    let c = Calc::new(&doc.p, "%d/%m/%Y", d(2026, 11, 2));
    let v = crate::sheet::sheet_view(&c, 0).unwrap();
    let at = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
    assert_eq!((at("A1"), at("A2"), at("A3")), ("13/01/2026".to_string(), "14/01/2026".to_string(), "001".to_string()));
    // A layout change made from an older copy of the tab keeps the cells typed since.
    let mut old = doc.p.sheets[0].clone();
    old.cells.clear();
    old.widths.insert(0, 150);
    op(&mut doc, Op::Sheet { k: Some(0), sheet: Some(old) }).unwrap();
    assert_eq!((doc.p.sheets[0].cells.len(), doc.p.sheets[0].widths.get(&0)), (3, Some(&150)));
    op(&mut doc, Op::SheetInsert { k: 0, cols: false, at: 1, count: -1 }).unwrap();
    assert_eq!(doc.p.sheets[0].merges, vec!["B2:C3".to_string()], "deleting the top row of a merge shrinks it");
}

#[test]
fn sheets_read_the_plan_by_name_and_behave_like_excel() {
    let mut doc = Doc::new(plan(&[(2, ""), (3, "1"), (0, "2")]));
    op(&mut doc, Op::Sheet { k: None, sheet: Some(SheetData { name: "Dash".into(), ..Default::default() }) }).unwrap();
    let cells = [
        ("A1", "=SUM(Tasks[Duration])"), ("A2", "=ROWS(Tasks)"), ("A3", "=ProjectFinish"), ("A4", "=XLOOKUP(\"T3\",Tasks[Name],Tasks[Finish])"),
        ("A5", "=COUNTIF(Tasks[Milestone],TRUE)"), ("A6", "=TODAY()-TODAY()"), ("A7", "1234.5"), ("A8", "=MAX(Tasks[% Complete])"), ("A9", "=SEQUENCE(3)"),
        ("B1", "=A1*2"), ("C1", "=Dash!A1+1"), ("D1", "=XLOOKUP(\"T3\",Tasks[Task Name],Tasks[Finish])"), ("D2", "=SUM(Tasks[Total Slack])=SUM(Tasks[Total Float])"),
    ];
    op(&mut doc, Op::SheetCells { k: 0, cells: cells.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), fmt: None }).unwrap();
    op(&mut doc, Op::SheetCells { k: 0, cells: vec![("A7".into(), String::new())], fmt: Some("#,##0.00".into()) }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 2));
    let v = crate::sheet::sheet_view(&c, 0).unwrap();
    let at = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
    assert_eq!((at("A1"), at("A2"), at("A5")), ("5".to_string(), "3".to_string(), "1".to_string()));
    assert_eq!(at("A3"), "06-Nov-26", "a date name shows as a date");
    assert_eq!(at("A4"), at("A3"), "lookups of plan dates show as dates");
    assert_eq!((at("D1"), at("D2")), (at("A3"), "TRUE".to_string()), "columns named as on the task sheet work too");
    assert_eq!(at("A6"), "0", "date arithmetic stays a number");
    assert_eq!(at("A7"), "1,234.50", "spreadsheet number formats");
    assert_eq!(at("A8"), "0%", "plan percentages (0–100) get a % sign");
    assert_eq!((at("A10"), at("A11")), ("2".to_string(), "3".to_string()), "spilled results are shown");
    assert_eq!(v.cells.iter().find(|x| x.0 == "A10").map(|x| x.1.as_str()), Some(""), "a spilled cell has no input of its own");
    // Fill and paste move relative references; absolute ones stay.
    assert_eq!(crate::sheet::shift("=A1*$B$1+Tasks[Cost]", 2, 1), "=B3*$B$1+Tasks[Cost]");
    assert_eq!(crate::sheet::shift("12", 2, 1), "12");
    // Inserting a row above A1 moves the cells and the references to them.
    op(&mut doc, Op::SheetInsert { k: 0, cols: false, at: 0, count: 1 }).unwrap();
    let s = &doc.p.sheets[0];
    assert_eq!((s.cells.get("B2").map(String::as_str), s.cells.get("C2").map(String::as_str)), (Some("=A2*2"), Some("=Dash!A2+1")));
    assert!(s.fmt.contains_key("A8") && !s.cells.contains_key("A1"));
    // Deleting a column turns references into it into #REF!.
    op(&mut doc, Op::SheetInsert { k: 0, cols: true, at: 0, count: -1 }).unwrap();
    assert_eq!(doc.p.sheets[0].cells.get("A2").map(String::as_str), Some("=#REF!*2"));
    // Renaming a sheet updates formulas that name it; names must stay unique.
    op(&mut doc, Op::Sheet { k: None, sheet: Some(SheetData { name: "Other".into(), cells: [("A1".to_string(), "=Dash!B2".to_string())].into(), ..Default::default() }) }).unwrap();
    let mut s = doc.p.sheets[0].clone();
    s.name = "Board".into();
    s.cells.clear();
    op(&mut doc, Op::Sheet { k: Some(0), sheet: Some(s) }).unwrap();
    assert_eq!(doc.p.sheets[1].cells.get("A1").map(String::as_str), Some("=Board!B2"));
    assert!(!doc.p.sheets[0].cells.is_empty(), "a rename keeps the cells");
    assert!(op(&mut doc, Op::Sheet { k: None, sheet: Some(SheetData { name: "board".into(), ..Default::default() }) }).is_err());
    assert!(op(&mut doc, Op::Sheet { k: None, sheet: Some(SheetData { name: "Plan".into(), ..Default::default() }) }).is_err());
    op(&mut doc, Op::Sheet { k: Some(0), sheet: None }).unwrap();
    assert_eq!(doc.p.sheets[0].cells.get("A1").map(String::as_str), Some("=#REF!"));
    assert!(crate::sheet::functions().iter().any(|f| f.0 == "SUMIFS" && f.1.contains("criteria")));
}

#[test]
fn dashboard_tiles_evaluate_formulas_spills_and_sheet_ranges() {
    let mut doc = Doc::new(plan(&[(2, ""), (3, "1"), (0, "2")]));
    op(&mut doc, Op::Sheet { k: None, sheet: Some(SheetData { name: "Vendors".into(), ..Default::default() }) }).unwrap();
    op(&mut doc, Op::SheetCells { k: 0, cells: vec![("A1".into(), "Vendor".into()), ("B1".into(), "Country".into()), ("A2".into(), "Steel Co".into()), ("B2".into(), "DE".into()), ("C2".into(), "1500".into())], fmt: None }).unwrap();
    op(&mut doc, Op::SheetCells { k: 0, cells: vec![("B2".into(), String::new())], fmt: Some("flag".into()) }).unwrap();
    op(&mut doc, Op::SheetCells { k: 0, cells: vec![("C2".into(), String::new())], fmt: Some("#,##0".into()) }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 2));
    let items: Vec<(String, String)> = [("=ROWS(Tasks)", ""), ("=ProjectFinish", ""), ("=Tasks[Name]", ""), ("=Vendors!A1:C2", ""), ("=1/2", "0%"), ("=NOSUCH()", ""), ("=PlannedPercent", "")]
        .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let r = crate::sheet::eval(&c, &items);
    assert_eq!((r[0][0][0].0.as_str(), r[0][0][0].1), ("3", Some(3.0)));
    assert_eq!(r[1][0][0].0, "06-Nov-26", "a plan date shows as a date");
    assert_eq!(r[2].iter().map(|row| row[0].0.as_str()).collect::<Vec<_>>(), ["T1", "T2", "T3"], "a spilled column becomes rows");
    assert_eq!(r[3].len(), 2);
    assert_eq!((r[3][1][1].0.as_str(), r[3][1][1].2.as_str()), ("DE", "flag"), "a sheet range keeps the sheet's formats");
    assert_eq!(r[3][1][2].0, "1,500");
    assert_eq!(r[4][0][0].0, "50%", "the tile's own format");
    assert!(r[5][0][0].0.starts_with('#'), "an error shows as an error");
    assert!(r[6][0][0].0.ends_with('%'));
}

#[test]
fn plans_linked_to_each_other_move_together() {
    let mut plans = crate::templates::linked_example(d(2026, 11, 2));
    assert_eq!(plans.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Main schedule.dplan", "Engineering.dplan", "Procurement.dplan", "Construction.dplan"]);
    assert_eq!(plans.iter().map(|x| x.1.tasks.iter().map(|t| t.ext.len()).sum::<usize>()).sum::<usize>(), 13);
    let date = |plans: &[(String, Project)], k: usize, name: &str| {
        let p = &plans[k].1;
        let s = schedule(p).unwrap();
        let i = p.tasks.iter().position(|t| t.name == name).unwrap_or_else(|| panic!("{name}"));
        s.ef[i]
    };
    // A link carries the other plan's dates: the main schedule's mechanical completion is construction's.
    assert_eq!(date(&plans, 0, "Mechanical completion"), date(&plans, 3, "Mechanical completion"));
    assert!(plans.iter().all(|x| x.1.tasks.iter().flat_map(|t| &t.ext).all(|e| e.finish > 0 && !e.name.is_empty())), "every link knows its dates");
    // The grid marks a linked task with what it waits for, as people read it.
    let c = crate::fields::Calc::new(&plans[0].1, "%d-%b-%y", d(2026, 11, 2));
    let g = c.grid(&crate::query::Query::default());
    let row = g.rows.iter().find(|r| r.name == "Engineering complete").unwrap();
    assert!(row.ext.len() == 1 && row.ext[0].starts_with("Engineering › ") && row.ext[0].ends_with("(FS)"), "{:?}", row.ext);
    // One project: the master lists its subplans in order, and each subplan knows its master.
    assert_eq!(plans[0].1.subplans.iter().map(|s| s.file.as_str()).collect::<Vec<_>>(), ["Engineering.dplan", "Procurement.dplan", "Construction.dplan"]);
    assert!(plans[1..].iter().all(|x| x.1.master == "Main schedule.dplan"));
    // The hierarchy has no jumps and each file is listed once.
    let mut m = plans[0].1.clone();
    m.subplans.push(crate::model::SubPlan { file: "Civil.dplan".into(), name: "Civil".into(), level: 4 });
    m.subplans.push(crate::model::SubPlan { file: "./engineering.DPLAN".into(), name: "Again".into(), level: 0 });
    m.normalize();
    assert_eq!(m.subplans.iter().map(|s| (s.name.as_str(), s.level)).collect::<Vec<_>>(), [("Engineering", 0), ("Procurement", 0), ("Construction", 0), ("Civil", 1)]);
    // No work over Christmas: every calendar in the example closes from 24 December to 1 January.
    assert!(plans.iter().all(|x| x.1.calendars.iter().all(|c| c.exceptions.iter().any(|e| e.name.starts_with("Christmas")))));
    // Three weeks more for the compressor's manufacture moves the handover by about as much.
    let before = date(&plans, 0, "Handover to operations");
    let i = plans[2].1.tasks.iter().position(|t| t.name == "Manufacture and factory acceptance test").unwrap();
    plans[2].1.tasks[i].dur += 15 * 480;
    assert_eq!(date(&plans, 0, "Handover to operations"), before, "not until the links are updated");
    let passes = crate::links::update_all(&mut plans).unwrap().0;
    assert!(passes >= 3, "the change travels procurement → construction → main ({passes} passes)");
    let after = date(&plans, 0, "Handover to operations");
    assert!(after - before >= 18 * DAY && after - before <= 24 * DAY, "{}", (after - before) / DAY);
    // A loop between plans is refused.
    let uid = plans[1].1.tasks[1].uid;
    let back = plans[0].1.tasks[1].ext.len();
    plans[0].1.tasks[1].ext.push(crate::model::ExtLink { pid: String::new(), stale: false, file: "Engineering.dplan".into(), uid, kind: LinkType::FS, lag: 0, elapsed: false, plan: String::new(), code: String::new(), name: String::new(), start: 0, finish: 0 });
    assert!(crate::links::update_all(&mut plans).is_err(), "contract award ← engineering kick-off ← contract award");
    plans[0].1.tasks[1].ext.truncate(back);
    // The links survive saving and opening a plan.
    let q: Project = serde_json::from_str(&serde_json::to_string(&plans[3].1).unwrap()).unwrap();
    assert_eq!(q.tasks.iter().map(|t| t.ext.len()).sum::<usize>(), 5);
    assert_eq!(crate::links::states(&q, &mut |_| Err("closed".into())).len(), 5);
}

#[test]
fn text_formatting_on_tasks_and_sheets() {
    let mut doc = Doc::new(plan(&[(2, ""), (3, "1")]));
    let u = doc.p.tasks[0].uid;
    op(&mut doc, Op::Style { cells: vec![(u, "name".into(), "b;c:#C0392B".into()), (u, "*".into(), "f:#FFF2CC".into())] }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 2));
    let g = c.grid(&crate::query::Query { cols: vec!["name".into()], ..Default::default() });
    assert_eq!(g.rows[0].style.get("name").map(String::as_str), Some("b;c:#C0392B"));
    assert_eq!(g.rows[0].style.get("*").map(String::as_str), Some("f:#FFF2CC"));
    op(&mut doc, Op::Style { cells: vec![(u, "name".into(), String::new()), (u, "*".into(), String::new())] }).unwrap();
    assert!(doc.p.tasks[0].style.is_null(), "clearing the last style leaves nothing in the file");
    op(&mut doc, Op::Sheet { k: None, sheet: Some(SheetData { name: "Q".into(), ..Default::default() }) }).unwrap();
    op(&mut doc, Op::SheetStyle { k: 0, cells: vec![("b2".into(), "i;a:r".into())] }).unwrap();
    assert_eq!(doc.p.sheets[0].style.get("B2").map(String::as_str), Some("i;a:r"));
}

#[test]
fn delete_custom_field_removes_values() {
    let mut doc = Doc::new(plan(&[(2, "")]));
    let u = doc.p.tasks[0].uid;
    op(&mut doc, Op::FieldDef { def: CustomDef { key: "text1".into(), alias: "Area".into(), ..CustomDef::default() } }).unwrap();
    op(&mut doc, Op::Cells { cells: vec![(u, "c:text1".into(), "North".into())] }).unwrap();
    assert!(doc.p.tasks[0].custom.contains_key("text1"));
    op(&mut doc, Op::DeleteField { key: "text1".into() }).unwrap();
    assert!(doc.p.fields.is_empty() && doc.p.tasks[0].custom.is_empty());
}

#[test]
fn excel_export_keeps_cell_formatting() {
    let mut doc = Doc::new(plan(&[(2, ""), (3, "1")]));
    let u = doc.p.tasks[0].uid;
    op(&mut doc, Op::Style { cells: vec![(u, "name".into(), "b;c:#C0392B;f:#FFF2CC;n:Georgia".into())] }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 2));
    let f = std::env::temp_dir().join(format!("dp-style-{}.xlsx", std::process::id()));
    crate::io::table::write_xlsx(&c, &["name".into(), "dur".into()], &f).unwrap();
    // The styles part of the workbook carries the colours and font (checked with unzip where available).
    if let Ok(out) = std::process::Command::new("unzip").arg("-p").arg(&f).arg("xl/styles.xml").output() {
        let x = String::from_utf8_lossy(&out.stdout);
        if !x.is_empty() { assert!(x.contains("FFC0392B") && x.contains("FFFFF2CC") && x.contains("Georgia"), "{x}"); }
    }
    let _ = std::fs::remove_file(f);
}

#[test]
fn templates_come_with_people_man_hours_and_costs() {
    for t in crate::templates::TEMPLATES {
        let p = crate::templates::build(t, d(2026, 11, 2));
        let c = Calc::new(&p, "%d-%b-%y", d(2026, 11, 2));
        let num = |i: usize, k: &str| if let crate::formula::F::Num(n) = c.val(i, k) { n } else { 0.0 };
        let work: f64 = (0..p.tasks.len()).filter(|&i| !c.s.summary[i]).map(|i| num(i, "work")).sum();
        let cost: f64 = (0..p.tasks.len()).filter(|&i| !c.s.summary[i]).map(|i| num(i, "cost")).sum();
        assert!(p.resources.len() >= 4 && work > 100.0 && cost > 1000.0, "{}: {} people, {work} h, {cost}", t.name, p.resources.len());
        assert_eq!(p.titles.get("work").map(String::as_str), Some("Man-hours"));
    }
}

#[test]
fn network_by_wbs_bands_and_summaries() {
    let p = crate::templates::build(&crate::templates::TEMPLATES[0], d(2026, 11, 2));
    let c = Calc::new(&p, "%d-%b-%y", d(2026, 11, 2));
    let tasks: Vec<usize> = (0..p.tasks.len()).filter(|&i| !c.s.summary[i]).collect();
    let sums: Vec<usize> = (0..p.tasks.len()).filter(|&i| c.s.summary[i]).collect();
    let n = crate::network::layout_with(&c, &tasks, &sums, true);
    assert_eq!(n.bands.len(), sums.len(), "one band per phase");
    assert_eq!(n.nodes.len(), p.tasks.len());
    // Every task sits inside its phase's band, below the phase's own box.
    for (b, &sm) in n.bands.iter().zip(&sums) {
        assert_eq!(b.name, p.tasks[sm].name);
        let at = |i: usize| n.nodes.iter().find(|x| x.uid == p.tasks[i].uid).unwrap().row;
        assert_eq!(at(sm), b.row);
        (sm + 1..p.tasks.len()).take_while(|&k| p.tasks[k].level > 0).for_each(|k| assert!(at(k) > b.row && at(k) < b.row + b.rows));
    }
}

#[test]
fn progress_without_a_status_date() {
    // A plan in the future with finished work: progress is measured at the latest progress, not today (0 %).
    let mut p = plan(&[(5, ""), (5, "1")]);
    p.tasks[0].pct = 100.0;
    let today = d(2026, 10, 1);
    let c = Calc::new(&p, "%d-%b-%y", today);
    assert_eq!(c.progress_date(), d(2026, 11, 6));
    assert_eq!(c.summary().measured_at, "06-Nov-26");
    let r = report::period_report(&c, "week", None);
    assert!(r.actual > 40.0, "actual progress {}", r.actual);
    p.status = Some(d(2026, 11, 3));
    let c = Calc::new(&p, "%d-%b-%y", today);
    assert_eq!((c.progress_date(), c.summary().measured_at.as_str()), (d(2026, 11, 3), ""));
}

#[test]
fn workload_by_trade_with_capacity() {
    let mut p = plan(&[(5, ""), (5, ""), (5, "")]);
    for (uid, name, group) in [(1, "Alice", "Electrical"), (2, "Bob", "Electrical"), (3, "Carl", "Civil"), (4, "Dan", "")] {
        p.resources.push(Resource { uid, name: name.into(), group: group.into(), max: 1.0, ..Default::default() });
    }
    p.tasks[0].res = vec![Assign { res: 1, units: 1.0, table: 0, ..Default::default() }, Assign { res: 2, units: 1.0, table: 0, ..Default::default() }];
    p.tasks[1].res = vec![Assign { res: 2, units: 1.0, table: 0, ..Default::default() }];
    p.tasks[2].res = vec![Assign { res: 3, units: 0.5, table: 0, ..Default::default() }];
    let c = Calc::new(&p, "%d-%b-%y", d(2026, 11, 1));
    let u = report::usage(&c, "group", "work", "week");
    let row = |n: &str| u.rows.iter().find(|r| r.name == n && r.of.is_none()).unwrap_or_else(|| panic!("{n}"));
    let names: Vec<&str> = u.rows.iter().filter(|r| r.of.is_none()).map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Civil", "Electrical", "No trade"]);
    let e = row("Electrical");
    let k = e.vals.iter().position(|&v| v > 0.0).unwrap_or(0);
    // Alice 40 h + Bob 80 h (two tasks at once) against 2 people × 40 h: over capacity.
    assert_eq!((e.vals[k], e.cap[k], e.over[k]), (120.0, 80.0, true));
    assert_eq!((row("Civil").vals[k], row("Civil").over[k]), (20.0, false));
    assert_eq!(u.person[k], 40.0);
    assert_eq!(u.rows.iter().filter(|r| r.of == Some(e.uid)).count(), 2);
    // By resource, rows now carry their capacity too.
    let r = report::usage(&c, "resource", "work", "week");
    assert_eq!(r.rows.iter().find(|x| x.name == "Bob").map(|x| (x.vals[k], x.cap[k])), Some((80.0, 40.0)));
}

#[test]
fn levelling_preview_changes_nothing() {
    let mut p = plan(&[(5, ""), (5, ""), (2, "2")]);
    p.resources.push(Resource { uid: 1, name: "Alice".into(), max: 1.0, ..Default::default() });
    p.tasks[0].res = vec![Assign { res: 1, units: 1.0, table: 0, ..Default::default() }];
    p.tasks[1].res = vec![Assign { res: 1, units: 1.0, table: 0, ..Default::default() }];
    let before = p.clone();
    let v = crate::level::preview(&p, &[]).unwrap_or_default();
    assert_eq!(p, before);
    // Task 1 has the float (tasks 2 and 3 are the longer path), so it is the one that waits for Alice.
    assert_eq!(v.moved.iter().map(|m| (m.name.as_str(), when(m.new_start))).collect::<Vec<_>>(), [("T1", "09 08:00".to_string())]);
    assert_eq!((when(v.finish), when(v.new_finish)), ("10 17:00".to_string(), "13 17:00".to_string()));
    assert_eq!((v.over_before, v.over_after), (5, 0));
}

#[test]
fn import_report_lists_changes_and_compares_dates() {
    let dir = std::env::temp_dir().join(format!("datum-import-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let src = |f: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/parity").join(f)).unwrap_or_default().replace("\r\n", "\n");
    let notes = |name: &str, text: &str| {
        let f = dir.join(name);
        let _ = std::fs::write(&f, text);
        match crate::io::import(&f) { Ok(crate::io::Imported::Plan(_, n)) => n, _ => panic!("{name} did not import as a plan") }
    };
    let n = notes("a.xml", &src("network.xml"));
    assert!(n[0].starts_with("Read 9 tasks (0 summaries)"), "{n:?}");
    assert_eq!(n[1], "All 9 tasks get the same start and finish as in the file.");
    assert!(n[2..].iter().all(|x| x.starts_with("Kept what the file holds")), "{n:?}");
    // A relationship to an activity that is not there, a secondary constraint, and one date moved in the file.
    let xer = src("network.xer").replace("%E", "").replace("cstr_type\n", "cstr_type\tcstr_type2\n")
        .replace("2026-11-17 08:00\t2026-11-17 17:00\t", "2026-11-18 08:00\t2026-11-18 17:00\t\tCS_MSO")
        + "%R\t99\t6\t777\t1\t1\tPR_FS\t0\n%E\n";
    let n = notes("b.xer", &xer);
    assert!(n.iter().any(|x| x.starts_with("1 relationships point to activities that are not in this project")), "{n:?}");
    assert!(n.iter().any(|x| x.starts_with("1 activities have a secondary constraint")), "{n:?}");
    assert!(n.iter().any(|x| x.starts_with("1 of 9 tasks get different dates")), "{n:?}");
    assert!(n.iter().any(|x| x.contains("\"F Test\": file 2026-11-18 08:00")), "{n:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn actual_progress_follows_the_stored_periods() {
    // One 10-day task, baselined. On Wed 4 Nov the period closed at 50 %; on Mon 9 Nov it is 60 %.
    let mut doc = Doc::new(plan(&[(10, "")]));
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    doc.p.tasks[0].act_start = Some(d(2026, 11, 2));
    (doc.p.tasks[0].pct, doc.p.status) = (50.0, Some(d(2026, 11, 4)));
    op(&mut doc, Op::Snapshot { label: "Week 1".into(), comment: String::new() }).unwrap();
    (doc.p.tasks[0].pct, doc.p.status) = (60.0, Some(d(2026, 11, 9)));
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 9));
    let sc = report::scurve(&c, "day", "duration", None);
    let at = |day: u32| sc.days.iter().position(|&x| x == at(d(2026, 11, day)) / DAY).and_then(|k| sc.actual[k]).unwrap_or(-1.0);
    // Not a straight line from 0 to 60 %: 50 % at the stored period, then on to 60 % at the status date.
    assert_eq!((at(4).round(), at(9).round()), (50.0, 60.0));
    assert!(at(3) > 30.0 && at(6) > 50.0 && at(6) < 60.0, "{} {}", at(3), at(6));
    // Earned schedule: 60 % done is where the plan was after 6 of 10 days; 6 days have passed.
    let es = crate::progress::earned_schedule(&c).unwrap();
    assert_eq!((es.es.round(), es.at, es.pd), (6.0, 6.0, 10.0));
    assert!((es.spi_t - 1.0).abs() < 0.02, "{}", es.spi_t);
}

#[test]
fn earned_schedule_when_behind() {
    // 25 % of a 10-day task done after 5 days: ES 2.5 days, SPI(t) 0.5, finish forecast at 20 days.
    let mut doc = Doc::new(plan(&[(10, "")]));
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    doc.p.tasks[0].act_start = Some(d(2026, 11, 2));
    (doc.p.tasks[0].pct, doc.p.status) = (25.0, Some(d(2026, 11, 6)));
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 6));
    let es = crate::progress::earned_schedule(&c).unwrap();
    assert_eq!((es.es, es.at, es.spi_t, es.sv_t, es.ieac), (2.5, 5.0, 0.5, -2.5, 20.0));
    assert_eq!(when(es.forecast_finish), "27 17:00");
}

#[test]
fn manpower_by_trade_planned_done_and_forecast() {
    let mut p = plan(&[(5, ""), (5, "")]);
    for (uid, name, group) in [(1, "Ann", "Civil"), (2, "Ben", "Electrical")] {
        p.resources.push(Resource { uid, name: name.into(), group: group.into(), max: 1.0, ..Default::default() });
    }
    p.tasks[0].res = vec![Assign { res: 1, units: 1.0, table: 0, ..Default::default() }];
    p.tasks[1].res = vec![Assign { res: 2, units: 2.0, table: 0, ..Default::default() }];
    let mut doc = Doc::new(p);
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    doc.p.tasks[0].act_start = Some(d(2026, 11, 2));
    (doc.p.tasks[0].pct, doc.p.status) = (40.0, Some(d(2026, 11, 3)));
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 3));
    let m = crate::progress::manpower(&c, "week");
    let t = |n: &str| m.trades.iter().find(|t| t.name == n).unwrap_or_else(|| panic!("{n}"));
    assert_eq!(m.trades.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["All trades", "Civil", "Electrical"]);
    let k = m.buckets.iter().position(|&b| b <= at(d(2026, 11, 2)) / DAY && b + 7 > at(d(2026, 11, 2)) / DAY).unwrap();
    // Planned: Ann alone, Ben's task needs two people; done so far: 40 % of Ann's 40 h = 16 h = 0.4 people-weeks.
    assert_eq!((t("Civil").planned[k], t("Electrical").planned[k], t("All trades").planned[k]), (1.0, 2.0, 3.0));
    assert_eq!(t("Civil").actual[k].map(|x| (x * 100.0).round() / 100.0), Some(0.4));
    assert!(t("Civil").forecast[k].is_some_and(|x| x > 0.4) && t("Civil").actual.get(k + 1).is_none_or(|x| x.is_none()));
}

#[test]
fn hse_pyramid_rates_and_time_since_the_last_lti() {
    use crate::hse::{Hse, HseMonth};
    // A plan with one person on a 5-day task, half done in November: 20 earned man-hours.
    let mut p = plan(&[(5, "")]);
    p.resources.push(Resource { uid: 1, name: "R1".into(), group: "Civil".into(), max: 1.0, ..Default::default() });
    p.tasks[0].res = vec![Assign { res: 1, units: 1.0, table: 0, ..Default::default() }];
    let mut doc = Doc::new(p);
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    op(&mut doc, Op::Modules { on: vec!["hse".into()] }).unwrap();
    doc.p.tasks[0].act_start = Some(d(2026, 11, 2));
    (doc.p.tasks[0].pct, doc.p.status) = (50.0, Some(d(2026, 12, 15)));
    let m = |month: &str, hours: Option<f64>, counts: [u32; 6]| HseMonth { month: month.into(), hours, counts };
    // Months out of order and a bad one: cleaned and sorted.
    let h = Hse { months: vec![m("2026-11", None, [0, 1, 0, 1, 3, 15]), m("2026-10", Some(99_980.0), [0, 0, 1, 2, 5, 20]), m("bad", None, [1; 6])], ..Default::default() };
    op(&mut doc, Op::Hse { h: Box::new(h) }).unwrap();
    assert_eq!(doc.p.hse.months.iter().map(|x| x.month.as_str()).collect::<Vec<_>>(), ["2026-10", "2026-11"]);
    assert!(doc.p.modules.contains(&"hse".to_string()));
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 12, 15));
    let v = crate::hse::view((&doc.p.hse, &[("P".into(), &c)]), &[], d(2026, 12, 15));
    // Empty months take the plan's earned man-hours (20 h, from the start in November to the status
    // date in December); 100,000 h in all. The latest month is December, without incidents.
    let (nov, dec) = (v.rows.iter().find(|r| r.month == "2026-11").unwrap(), v.rows.iter().find(|r| r.month == "2026-12").unwrap());
    assert!(nov.from_plan && dec.from_plan && nov.hours + dec.hours == 20.0 && nov.hours > 10.0 && !v.rows[0].from_plan, "{:?}", v.rows);
    assert_eq!((v.hours, v.totals, v.latest_month.as_str(), v.latest), (100_000.0, [0, 1, 1, 3, 8, 35], "2026-12", [0; 6]));
    // Per 1,000,000 h: one LTI is 10, two recordables 20.
    assert_eq!((v.base, v.ltifr, v.trir), (1_000_000.0, 10.0, 20.0));
    // The last LTI: the end of November from the log; 15 days and December's hours since.
    assert_eq!((v.last_lti, v.days_since_lti, v.hours_since_lti), (Some(d(2026, 11, 30)), Some(15), dec.hours.round()));
    let (nh, dh) = (nov.hours, dec.hours);
    // A typed date: 30 days, and December's hours with the part of November after it (15 of 30 days).
    let mut h = doc.p.hse.clone();
    (h.last_lti, h.base) = (Some(d(2026, 11, 15)), 200_000);
    op(&mut doc, Op::Hse { h: Box::new(h) }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 12, 15));
    let v = crate::hse::view((&doc.p.hse, &[("P".into(), &c)]), &[], d(2026, 12, 15));
    assert_eq!((v.days_since_lti, v.hours_since_lti, v.ltifr), (Some(30), (dh + nh * 15.0 / 30.0).round(), 2.0));
    // A master adds a subplan's own log; its empty months take that subplan's earned hours.
    let sub = Hse { months: vec![m("2026-11", None, [0, 0, 0, 1, 0, 4])], ..Default::default() };
    let v = crate::hse::view((&doc.p.hse, &[("P".into(), &c)]), &[("S".into(), &sub, &c)], d(2026, 12, 15));
    let nov = v.rows.iter().find(|r| r.month == "2026-11").unwrap();
    assert!((nov.hours - nh * 2.0).abs() < 0.11, "{} {nh}", nov.hours);
    assert_eq!((nov.counts, v.sources.clone()), ([0, 1, 0, 2, 3, 19], vec!["S".to_string()]));
    // In a master, each plan's share: the master's own log and the subplan's.
    assert_eq!(v.packages.iter().map(|p| (p.name.as_str(), p.counts[3])).collect::<Vec<_>>(), [("P", 3), ("S", 1)]);
    // The month holding the status date is so far; rolling rates over twelve months; the pyramid against LTIs.
    let v1 = crate::hse::view((&doc.p.hse, &[("P".into(), &c)]), &[], d(2026, 12, 15));
    let (n1, d1) = (v1.rows.iter().find(|r| r.month == "2026-11").unwrap(), v1.rows.iter().find(|r| r.month == "2026-12").unwrap());
    assert_eq!((n1.to_date, d1.to_date), (None, Some(d(2026, 12, 15))));
    assert!((n1.ltifr12 - 200_000.0 / (99_980.0 + n1.hours)).abs() < 1e-6, "{}", n1.ltifr12);
    assert_eq!(v1.ratios, [Some(0.0), Some(1.0), Some(1.0), Some(3.0), Some(8.0), Some(35.0)]);
    assert!(v1.packages.is_empty());
    // Targets kept (a bad one dropped).
    let mut h = doc.p.hse.clone();
    (h.target_ltifr, h.target_trir) = (Some(0.5), Some(-1.0));
    op(&mut doc, Op::Hse { h: Box::new(h) }).unwrap();
    assert_eq!((doc.p.hse.target_ltifr, doc.p.hse.target_trir), (Some(0.5), None));
    // The workbook: Summary and Monthly log; the pyramid's total and every month.
    let f = std::env::temp_dir().join(format!("dp-hse-{}.xlsx", std::process::id()));
    crate::io::hse_book::write(&f, "Project", &v).unwrap();
    use calamine::{open_workbook_auto, Data, Reader};
    let mut wb = open_workbook_auto(&f).unwrap();
    assert_eq!(wb.sheet_names(), ["Summary", "Monthly log", "By package"]);
    let sm = wb.worksheet_range("Summary").unwrap();
    let total = sm.rows().find(|r| r.first() == Some(&Data::String("Total".into()))).unwrap();
    assert_eq!(total[1], Data::Float(v.totals.iter().sum::<u32>() as f64));
    assert_eq!(wb.worksheet_range("Monthly log").unwrap().rows().count(), 1 + v.rows.len());
    let _ = std::fs::remove_file(&f);
}

#[test]
fn project_xml_opens_in_other_programs_with_the_same_dates() {
    // T1 started, with work left after the status date; T2 has a crew; T3 waits for a task in another plan;
    // T4 is a level of effort over T1 and T2.
    let mut p = plan(&[(10, ""), (5, "1"), (4, ""), (1, "")]);
    p.resources.push(Resource { uid: 1, name: "Fitter".into(), max: 2.0, ..Default::default() });
    p.tasks[1].res = vec![Assign { res: 1, units: 1.0, table: 0, ..Default::default() }];
    (p.tasks[0].act_start, p.tasks[0].pct, p.status) = (Some(d(2026, 11, 2)), 20.0, Some(d(2026, 11, 9)));
    p.tasks[2].ext = vec![ExtLink { pid: String::new(), stale: false, file: "Other.dplan".into(), uid: 9, kind: LinkType::FS, lag: 0, elapsed: false, plan: "Other".into(), code: "X1".into(), name: "Other task".into(), start: at(d(2026, 11, 10)), finish: at(d(2026, 11, 12)) + 9 * 60 }];
    let (u1, u2) = (p.tasks[0].uid, p.tasks[1].uid);
    p.tasks[3].act_type = ActType::Loe;
    p.tasks[3].preds = vec![Link { pred: u1, kind: LinkType::SS, lag: 0, elapsed: false, pct: false }, Link { pred: u2, kind: LinkType::FF, lag: 0, elapsed: false, pct: false }];
    let s = schedule(&p).unwrap();
    let x = crate::io::mspdi::write(&p, &s, &vec![0.0; p.tasks.len()]);
    let task = |n: &str| x.split("<Task>").find(|t| t.contains(&format!("<Name>{n}</Name>"))).unwrap().to_string();
    let field = |t: &str, f: &str| t.split(&format!("<{f}>")).nth(1).and_then(|r| r.split(&format!("</{f}>")).next()).unwrap_or("").to_string();
    // A five-day calendar: 2,400 minutes a week, 20-day months.
    assert!(x.contains("<MinutesPerWeek>2400</MinutesPerWeek><DaysPerMonth>20</DaysPerMonth>"));
    // The crew's assignment carries its task's dates, and the task keeps its duration (Fixed Duration).
    let (t2, asg) = (task("T2"), x.split("<Assignment>").nth(1).unwrap().to_string());
    assert_eq!((field(&asg, "Start"), field(&asg, "Finish"), field(&t2, "Type")), (field(&t2, "Start"), field(&t2, "Finish"), "1".to_string()));
    // The started task's duration runs from its actual start to its finish; its own duration travels as Plan Duration.
    let t1 = task("T1");
    assert_eq!(field(&t1, "Start"), "2026-11-02T08:00:00");
    assert!(field(&t1, "Duration") != "PT80H0M0S" && t1.contains("<Value>PT80H0M0S</Value>"), "{t1}");
    // Held by another plan: Start No Earlier Than its exact start.
    let t3 = task("T3");
    assert_eq!((field(&t3, "ConstraintType"), field(&t3, "ConstraintDate")), ("4".to_string(), field(&t3, "Start")));
    // The level of effort: a fixed bar from its start to its finish, with no links in or out.
    let t4 = task("T4");
    assert!(!t4.contains("<PredecessorLink>") && field(&t4, "ConstraintType") == "4" && field(&t4, "ConstraintDate") == field(&t4, "Start") && field(&t4, "Finish") == field(&t1, "Finish").max(field(&t2, "Finish")), "{t4}");
    // Read back, the started task has its own duration again.
    let back = crate::io::mspdi::read(&x).unwrap();
    assert_eq!(back.tasks[0].dur, 10 * D);
    // A seven-day calendar: 3,360 minutes a week and 30-day months.
    let mon = p.calendars[0].week[0].clone();
    for d in p.calendars[0].week.iter_mut() { *d = mon.clone() }
    let s = schedule(&p).unwrap();
    assert!(crate::io::mspdi::write(&p, &s, &vec![0.0; p.tasks.len()]).contains("<MinutesPerWeek>3360</MinutesPerWeek><DaysPerMonth>30</DaysPerMonth>"));
}

#[test]
fn manhours_by_package_and_discipline_planned_against_earned() {
    // Two packages: A has Civil (1 person × 5 days) and Electrical (2 × 5 days); B has Civil (1 × 10 days).
    let pkg = |tasks: &[(i64, &str)], who: &[(u32, &str, f64)]| {
        let mut p = plan(tasks);
        for (k, &(uid, group, units)) in who.iter().enumerate() {
            p.resources.push(Resource { uid, name: format!("R{uid}"), group: group.into(), max: 5.0, ..Default::default() });
            p.tasks[k].res = vec![Assign { res: uid, units, table: 0, ..Default::default() }];
        }
        let mut doc = Doc::new(p);
        op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
        doc.p.status = Some(d(2026, 11, 3));
        doc
    };
    let mut a = pkg(&[(5, ""), (5, "")], &[(1, "Civil", 1.0), (2, "Electrical", 2.0)]);
    let b = pkg(&[(10, "")], &[(1, "Civil", 1.0)]);
    a.p.tasks[0].act_start = Some(d(2026, 11, 2));
    a.p.tasks[0].pct = 50.0;
    // Doubling the crew after the baseline leaves the planned hours as baselined.
    a.p.tasks[1].res[0].units = 4.0;
    let (ca, cb) = (Calc::new(&a.p, "%d-%b-%y", d(2026, 11, 3)), Calc::new(&b.p, "%d-%b-%y", d(2026, 11, 3)));
    let m = crate::progress::manhours(&[("A".into(), &ca), ("B".into(), &cb)], "month", 48.0);
    assert_eq!((m.packages.clone(), m.disciplines.clone()), (vec!["A".to_string(), "B".into()], vec!["Civil".to_string(), "Electrical".into()]));
    let r = |p: &str, d: &str| m.rows.iter().find(|r| r.package == p && r.discipline == d).unwrap_or_else(|| panic!("{p}/{d}"));
    let keys: Vec<(&str, &str)> = m.rows.iter().map(|r| (r.package.as_str(), r.discipline.as_str())).collect();
    assert_eq!(keys, [("A", "Civil"), ("A", "Electrical"), ("A", ""), ("B", "Civil"), ("B", ""), ("", "Civil"), ("", "Electrical"), ("", "")]);
    assert_eq!((r("A", "Civil").planned_total, r("A", "Electrical").planned_total, r("B", "Civil").planned_total), (40.0, 80.0, 80.0));
    assert_eq!((r("", "Civil").planned_total, r("", "").planned_total), (120.0, 200.0));
    // Earned: half of A's civil task (20 h); nothing else has progress.
    assert_eq!((r("A", "Civil").earned_total, r("", "").earned_total), (20.0, 20.0));
    let last = m.buckets.len() - 1;
    assert_eq!(r("", "").planned_cum[last], 200.0);
    assert!(r("", "").earned.iter().skip(1).all(|x| x.is_none()) && r("", "").earned[0] == Some(20.0));
    // A person works 48 h a week: a 30-day month holds 48 × 30 / 7 hours.
    let k = m.buckets.iter().position(|&x| x == at(d(2026, 11, 1)) / DAY).unwrap();
    assert!((m.person[k] - 48.0 * 30.0 / 7.0).abs() < 1e-9);
    // The workbook: Summary, Monthly, By package, Detail; the summary's grand total is the planned total.
    let w = crate::progress::manhours(&[("A".into(), &ca), ("B".into(), &cb)], "week", 48.0);
    let f = std::env::temp_dir().join(format!("dp-mh-{}.xlsx", std::process::id()));
    crate::io::mh_book::write(&f, "Project", &[("Monthly".into(), m), ("Weekly".into(), w)]).unwrap();
    use calamine::{open_workbook_auto, Data, Reader};
    let mut wb = open_workbook_auto(&f).unwrap();
    assert_eq!(wb.sheet_names(), ["Summary", "Monthly", "Weekly", "By package", "Detail"]);
    let sm = wb.worksheet_range("Summary").unwrap();
    let total = sm.rows().find(|r| r.first() == Some(&Data::String("Total".into()))).unwrap();
    assert_eq!((total[7].clone(), total[8].clone()), (Data::Float(200.0), Data::Float(20.0)));
    let _ = std::fs::remove_file(&f);
}

#[test]
fn rules_of_credit_and_installed_quantities() {
    let mut doc = Doc::new(plan(&[(5, ""), (5, ""), (5, "")]));
    let (a, b) = (doc.p.tasks[0].uid, doc.p.tasks[1].uid);
    op(&mut doc, Op::ApplyCredit { uids: vec![a], rule: "Cable".into() }).unwrap();
    let t = &doc.p.tasks[0];
    assert_eq!((t.steps.len(), t.pct_type), (3, PctType::Physical));
    let mut steps = t.steps.clone();
    steps[0].done = true; // pulled: 60 %
    op(&mut doc, Op::TaskList { uid: a, field: "steps".into(), value: serde_json::to_value(&steps).unwrap() }).unwrap();
    assert_eq!(doc.p.tasks[0].phys, 60);
    // A plan's own rule replaces the built-in one of the same name.
    op(&mut doc, Op::Credit { old: None, rule: Some(CreditRule { name: "Cable".into(), steps: vec![("Pulled".into(), 1.0), ("Done".into(), 1.0)] }) }).unwrap();
    op(&mut doc, Op::ApplyCredit { uids: vec![b], rule: "Cable".into() }).unwrap();
    assert_eq!(doc.p.tasks[1].steps.len(), 2);
    assert!(op(&mut doc, Op::ApplyCredit { uids: vec![b], rule: "No such rule".into() }).is_err());
    // Installed quantities: 50 of 200 m is 25 % physical progress, and earned value uses it.
    let c = doc.p.tasks[2].uid;
    op(&mut doc, Op::Set { uid: c, field: "qty".into(), value: "200".into() }).unwrap();
    op(&mut doc, Op::Set { uid: c, field: "qtydone".into(), value: "50".into() }).unwrap();
    op(&mut doc, Op::Set { uid: c, field: "qtyunit".into(), value: "m".into() }).unwrap();
    let t = &doc.p.tasks[2];
    assert_eq!((t.phys, t.pct_type, t.qty_unit.as_str()), (25, PctType::Physical, "m"));
    assert!(op(&mut doc, Op::Set { uid: c, field: "qty".into(), value: "lots".into() }).is_err());
}

#[test]
fn lookahead_and_constraint_log() {
    let mut doc = Doc::new(plan(&[(5, ""), (10, "1"), (5, "2"), (5, "3")]));
    doc.p.status = Some(d(2026, 11, 6));
    let t = &mut doc.p.tasks[0];
    (t.act_start, t.act_finish, t.pct) = (Some(d(2026, 11, 2)), Some(d(2026, 11, 6)), 100.0);
    let (b, c3) = (doc.p.tasks[1].uid, doc.p.tasks[2].uid);
    op(&mut doc, Op::Log { id: 0, item: Some(LogItem { uid: b, kind: "Material".into(), text: "Cable drums on site".into(), need: Some(d(2026, 11, 5)), ..Default::default() }) }).unwrap();
    op(&mut doc, Op::Log { id: 0, item: Some(LogItem { uid: c3, kind: "Permit".into(), text: "Hot work permit".into(), status: "Cleared".into(), ..Default::default() }) }).unwrap();
    assert!(op(&mut doc, Op::Log { id: 0, item: Some(LogItem { uid: 999, ..Default::default() }) }).is_err());
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 6));
    let la = crate::progress::lookahead(&c, 3);
    // From Sat 7 Nov for three weeks: tasks 2 (9–20 Nov) and 3 (23–27 Nov); task 1 ends before, task 4 starts after.
    assert_eq!(la.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["T2", "T3"]);
    assert_eq!((la.rows[0].open, la.rows[0].overdue, la.rows[1].open), (1, 1, 0));
    assert_eq!(doc.p.log.iter().map(|x| (x.id, x.status.as_str())).collect::<Vec<_>>(), [(1, "Open"), (2, "Cleared")]);
    op(&mut doc, Op::Log { id: 1, item: None }).unwrap();
    assert_eq!(doc.p.log.len(), 1);
}

#[test]
fn long_spans_count_working_time_fast_and_right() {
    // The whole-week shortcut must agree with counting day by day, holidays included.
    let mut cal = Calendar::standard("S");
    cal.exceptions.push(Exception { name: "Xmas".into(), from: d(2026, 12, 24), to: d(2027, 1, 1), hours: vec![] });
    cal.exceptions.push(Exception { name: "Sat shift".into(), from: d(2027, 2, 6), to: d(2027, 2, 6), hours: vec![(480, 720)] });
    let c = WorkCal::new(&cal);
    let slow = |a: i64, b: i64| { let mut n = 0; let mut t = a; while t < b { n += c.between(t, (t + 20 * DAY).min(b)); t += 20 * DAY; } n };
    for (a, b) in [(at(d(2026, 11, 2)) + 9 * H, at(d(2027, 3, 17)) + 15 * H), (at(d(2026, 12, 20)), at(d(2027, 2, 9))), (at(d(2026, 1, 1)) + 1, at(d(2030, 6, 30)) + 777)] {
        assert_eq!(c.between(a, b), slow(a, b));
    }
    let t = std::time::Instant::now();
    assert!(c.between(at(d(1900, 1, 1)), at(d(2500, 1, 1))) > 0);
    assert!(t.elapsed().as_millis() < 200);
}

#[test]
fn exports_cannot_run_formulas_and_saves_are_atomic() {
    let dir = std::env::temp_dir().join(format!("datum-safe-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mut p = plan(&[(5, ""), (3, "1")]);
    p.tasks[0].name = "=HYPERLINK(\"http://x\",\"click\")".into();
    p.tasks[1].name = "-2+3".into();
    let c = Calc::new(&p, "%d-%b-%y", d(2026, 11, 1));
    let f = dir.join("a.csv");
    crate::io::table::write_csv(&c, &["name".to_string(), "tf".to_string()], &f).unwrap();
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.contains("\"'=HYPERLINK(") && text.contains("'-2+3"), "{text}");
    assert!(!std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with(".saving")));
    // A file that is too large is refused before it is read.
    let big = dir.join("big.dplan");
    let fh = std::fs::File::create(&big).unwrap();
    fh.set_len(crate::doc::MAX_FILE + 1).unwrap();
    assert!(Doc::open(&big).is_err_and(|e| e.contains("MB")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn money_is_exact_to_the_cent() {
    // 3 tasks at $33.333/h for 3 h: each costs $99.999 → $100.00, and the project $300.00, not $299.997.
    let mut p = plan(&[(0, ""), (0, ""), (0, "")]);
    p.resources.push(Resource { uid: 1, name: "Tech".into(), rate: 33.333, max: 1.0, ..Default::default() });
    for t in &mut p.tasks { t.dur = 180; t.res = vec![Assign { res: 1, units: 1.0, table: 0, ..Default::default() }] }
    let all = p.new_task("All", 0, 0);
    p.tasks.insert(0, all);
    for t in &mut p.tasks[1..] { t.level = 1 }
    let s = schedule(&p).unwrap();
    let l = load::compute(&p, &s);
    assert_eq!((l.cost[1], l.cost[0]), (100.0, 300.0));
    // A typed fixed cost keeps whole cents.
    let mut doc = Doc::new(p);
    let uid = doc.p.tasks[1].uid;
    op(&mut doc, Op::Set { uid, field: "fixedcost".into(), value: "$1,234.5678".into() }).unwrap();
    assert_eq!(doc.p.tasks[1].fixed_cost, 1234.57);
}

#[test]
fn a_long_hand_back_chain_between_two_plans_settles() {
    // Two plans hand work back and forth 15 times (a0 → b0 → a1 → … → b7): no loop, so it must settle.
    let mut a = Project::new("A", d(2026, 11, 2));
    let mut b = Project::new("B", d(2026, 11, 2));
    for k in 0..8 {
        let t = a.new_task(&format!("a{k}"), 0, 480); a.tasks.push(t);
        let t = b.new_task(&format!("b{k}"), 0, 480); b.tasks.push(t);
    }
    let x = |file: &str, uid: u32| crate::model::ExtLink { pid: String::new(), stale: false, file: file.into(), uid, kind: LinkType::FS, lag: 0, elapsed: false, plan: String::new(), code: String::new(), name: String::new(), start: 0, finish: 0 };
    for k in 0..8 {
        let (ua, ub) = (a.tasks[k].uid, b.tasks[k].uid);
        b.tasks[k].ext.push(x("A.dplan", ua));
        if k + 1 < 8 { a.tasks[k + 1].ext.push(x("B.dplan", ub)); }
    }
    let mut plans = vec![("A.dplan".to_string(), a), ("B.dplan".to_string(), b)];
    crate::links::update_all(&mut plans).expect("no loop");
    let s = schedule(&plans[1].1).unwrap();
    assert_eq!(crate::cal::date_of(s.ef[7] - 1), d(2026, 11, 23), "b7 is the 16th one-day task in a row");
}

#[test]
fn baseline_dates_change_only_when_unlocked() {
    let mut doc = Doc::new(plan(&[(5, ""), (3, "1")]));
    let u = doc.p.tasks[1].uid;
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    let b = doc.p.tasks[1].bls[&0].clone();
    // Locked (as every plan opens): typing a baseline date is refused, and the column is read-only.
    let e = op(&mut doc, Op::Set { uid: u, field: "b0start".into(), value: "16-Nov-26".into() }).unwrap_err();
    assert!(e.contains("locked"), "{e}");
    let col = |doc: &Doc| Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 2)).grid(&crate::query::Query { cols: vec!["b0start".into()], ..Default::default() }).cols[0].edit;
    assert!(!col(&doc));
    // Unlocking adds no Undo step and nothing to save.
    let undo = doc.can_undo();
    op(&mut doc, Op::BaselineLock { unlocked: true }).unwrap();
    assert_eq!(doc.can_undo(), undo);
    assert!(col(&doc));
    assert!(!doc.json().contains("baseline_unlocked"));
    // Unlocked: the dates move, keep their time of day, and the duration follows the calendar.
    op(&mut doc, Op::Set { uid: u, field: "b0finish".into(), value: "20-Nov-26".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u, field: "b0start".into(), value: "16-Nov-26".into() }).unwrap();
    let n = &doc.p.tasks[1].bls[&0];
    assert_eq!((n.start, n.finish), (at(d(2026, 11, 16)) + b.start.rem_euclid(DAY), at(d(2026, 11, 20)) + b.finish.rem_euclid(DAY)));
    assert_eq!(n.dur, 5 * D);
    assert!(op(&mut doc, Op::Set { uid: u, field: "b0start".into(), value: "23-Nov-26".into() }).is_err(), "start after finish");
    assert!(op(&mut doc, Op::Set { uid: u, field: "b4start".into(), value: "16-Nov-26".into() }).unwrap_err().contains("no baseline 4"));
    // Undo takes the edit back and leaves the lock as it is.
    doc.undo();
    assert_eq!(doc.p.tasks[1].bls[&0].start, b.start);
    assert!(doc.p.baseline_unlocked);
}

#[test]
fn project_row_baseline_pct_and_decimals() {
    let mut doc = Doc::new(plan(&[(3, ""), (7, "1")]));
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    let u0 = doc.p.tasks[0].uid;
    op(&mut doc, Op::Set { uid: u0, field: "pct".into(), value: "1".into() }).unwrap();
    doc.p.status = Some(d(2026, 11, 2));
    let q = crate::query::Query { cols: vec!["pct".into(), "plannedpct".into(), "pctvar".into()], project_summary: true, ..Default::default() };
    let row = |doc: &Doc| Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 2)).grid(&q).rows[0].cells.clone();
    // The project row has its Baseline % Complete (one day of ten planned by the end of 2 Nov) and the variance.
    assert_eq!(row(&doc), vec!["0%", "10%", "-10%"]);
    op(&mut doc, Op::ProjectSet { field: "pct_decimals".into(), value: serde_json::json!(2) }).unwrap();
    assert_eq!(row(&doc), vec!["0.30%", "10.00%", "-9.70%"]);
    assert_eq!(crate::fields::pct_text(-0.001, 1), "0.0%");
}

#[test]
fn move_to_takes_a_summary_with_its_tasks_and_the_level_of_its_new_place() {
    let mut doc = Doc::new(Project::new("T", d(2026, 11, 2)));
    for (k, n) in ["A", "B", "B1", "B2", "C", "C1"].into_iter().enumerate() { op(&mut doc, Op::Insert { at: k, name: n.into(), ms: false }).unwrap(); }
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::Indent { uids: vec![u[2], u[3]] }).unwrap();
    op(&mut doc, Op::Indent { uids: vec![u[5]] }).unwrap();
    let names = |d: &Doc| d.p.tasks.iter().map(|t| format!("{}{}", t.level, t.name)).collect::<Vec<_>>().join(" ");
    // B with B1 and B2 dropped before A
    op(&mut doc, Op::MoveTo { uids: vec![u[1]], before: Some(u[0]) }).unwrap();
    assert_eq!(names(&doc), "0B 1B1 1B2 0A 0C 1C1");
    // A dropped before C1: it goes under C, at C1's level
    op(&mut doc, Op::MoveTo { uids: vec![u[0]], before: Some(u[5]) }).unwrap();
    assert_eq!(names(&doc), "0B 1B1 1B2 0C 1A 1C1");
    // B2 and C1 to the end: top level, in their order
    op(&mut doc, Op::MoveTo { uids: vec![u[5], u[3]], before: None }).unwrap();
    assert_eq!(names(&doc), "0B 1B1 0C 1A 0B2 0C1");
    // dropped on itself or inside its own block: nothing moves; one Undo takes a move back
    op(&mut doc, Op::MoveTo { uids: vec![u[1]], before: Some(u[2]) }).unwrap();
    assert_eq!(names(&doc), "0B 1B1 0C 1A 0B2 0C1");
    assert_eq!(doc.history_names(2).0, ["Move tasks", "Move tasks"]);
    doc.undo();
    assert_eq!(names(&doc), "0B 1B1 1B2 0C 1A 1C1");
    assert_eq!(doc.history_names(9).1, ["Move tasks"]);
    op(&mut doc, Op::Set { uid: u[0], field: "dur".into(), value: "3d".into() }).unwrap();
    op(&mut doc, Op::Cells { cells: vec![(u[0], "name".into(), "A2".into()), (u[5], "name".into(), "C2".into())] }).unwrap();
    assert_eq!(doc.history_names(3).0, ["Edit Task Name (2 cells)", "Edit Duration", "Move tasks"]);
    assert!(doc.history_names(9).1.is_empty()); // a new step clears Redo
}

/// Critical chain, worked by hand. T1 10d → T2 10d, T3 4d → T2. Focused = half: 5, 5, 2 days.
/// The chain is T1, T2 (2–13 Nov); the project buffer is half the safety removed from it, 5 days
/// (16–20 Nov, the date to promise); T3 gets a feeding buffer of 1 day before T2.
#[test]
fn critical_chain_buffers_and_back() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1"), (4, "")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::Set { uid: u[1], field: "preds".into(), value: "1,3".into() }).unwrap();
    op(&mut doc, Op::Ccpm { on: true, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    let durs = |doc: &Doc| doc.p.tasks.iter().filter(|t| t.buffer.is_none()).map(|t| t.dur / D).collect::<Vec<_>>();
    assert_eq!(durs(&doc), [5, 5, 2]);
    let c = doc.p.ccpm.clone().unwrap();
    assert_eq!(c.chain, [u[0], u[1]]);
    assert_eq!((c.focused_finish, c.committed), (Some(d(2026, 11, 13)), Some(d(2026, 11, 20))));
    let bufs: Vec<(String, i64)> = doc.p.tasks.iter().filter(|t| t.buffer.is_some()).map(|t| (t.name.clone(), t.dur / D)).collect();
    assert_eq!(bufs, [("Project Buffer".to_string(), 5), ("Feeding Buffer – T2".to_string(), 1)]);
    let s = schedule(&doc.p).unwrap();
    let pb = doc.p.tasks.iter().position(|t| t.name == "Project Buffer").unwrap();
    assert_eq!((date_of(s.es[pb]), date_of(s.ef[pb] - 1)), (d(2026, 11, 16), d(2026, 11, 20)));
    // the critical chain shows as critical; columns say what each row is
    let c2 = Calc::new(&doc.p, "%Y-%m-%d", d(2026, 11, 2));
    assert_eq!((c2.text(0, "chain"), c2.text(2, "chain"), c2.text(pb, "buftype")), ("Yes".into(), "No".into(), "Project".into()));
    // ssq sizing: root of 5² + 5² days = 7.07, rounded up to 8 days
    op(&mut doc, Op::Ccpm { on: true, share: None, method: Some("ssq".into()), feeding: Some(false), level: None, reset: false, more: Default::default() }).unwrap();
    let bufs: Vec<i64> = doc.p.tasks.iter().filter(|t| t.buffer.is_some()).map(|t| t.dur / D).collect();
    assert_eq!(bufs, [8]);
    // off: safe durations back, no buffers, focused ones kept for next time
    op(&mut doc, Op::Ccpm { on: false, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    assert_eq!(durs(&doc), [10, 10, 4]);
    assert_eq!(doc.p.tasks.len(), 3);
    assert_eq!(doc.p.tasks.iter().map(|t| t.focused / D).collect::<Vec<_>>(), [5, 5, 2]);
    assert!(doc.p.tasks[1].preds.iter().all(|l| u.contains(&l.pred)));
}

/// The chain follows people too: T1 and T3 share an engineer and have no link. On focused
/// durations (T1 5d, T3 7d, T2 5d after T1) levelling puts T3 after T1, so T3 ends last and the
/// chain is T1 → T3 through the engineer, not T1 → T2.
#[test]
fn critical_chain_follows_a_shared_person() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1"), (14, "")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::ResInsert { name: "Engineer".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[0], field: "res".into(), value: "Engineer".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[2], field: "res".into(), value: "Engineer".into() }).unwrap();
    op(&mut doc, Op::Ccpm { on: true, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    let c = doc.p.ccpm.clone().unwrap();
    assert_eq!(c.chain, [u[0], u[2]]);
    assert_eq!(c.focused_finish, Some(d(2026, 11, 17))); // T1 2–6 Nov, then T3 for 7 working days, 9–17 Nov
    // project buffer: half of (5 + 7) days = 6 days
    assert_eq!(doc.p.tasks.iter().find(|t| t.name == "Project Buffer").unwrap().dur / D, 6);
    // off clears the levelling it added
    op(&mut doc, Op::Ccpm { on: false, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    assert!(doc.p.tasks.iter().all(|t| t.level_delay == 0));
}

/// Buffer status: when the chain slips 2 days, the project buffer gives up 2 of its 5 days, the
/// date to promise holds, and the reading (40 % used) goes on the fever chart.
#[test]
fn buffer_status_uses_up_the_buffer_and_holds_the_promise() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::Ccpm { on: true, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    op(&mut doc, Op::Set { uid: u[0], field: "dur".into(), value: "7d".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[0], field: "pct".into(), value: "50".into() }).unwrap();
    op(&mut doc, Op::BufferStatus { date: "2026-11-06".into() }).unwrap();
    let pb = doc.p.tasks.iter().position(|t| t.name == "Project Buffer").unwrap();
    let b = doc.p.tasks[pb].buffer.clone().unwrap();
    assert_eq!((b.used / D, doc.p.tasks[pb].dur / D), (2, 3));
    let pt = b.history.last().unwrap();
    assert_eq!((pt.date, (pt.used * 100.0).round(), (pt.complete * 100.0).round()), (d(2026, 11, 6), 40.0, 29.0)); // 3.5 of 12 days done
    assert_eq!(ccpm::zone(pt.complete, pt.used), "yellow");
    let s = schedule(&doc.p).unwrap();
    assert_eq!(date_of(s.ef[pb] - 1), d(2026, 11, 20));
    // a status on the same day replaces its reading
    op(&mut doc, Op::BufferStatus { date: "2026-11-06".into() }).unwrap();
    assert_eq!(doc.p.tasks[pb].buffer.as_ref().unwrap().history.len(), 1);
    // buffer status needs critical chain on
    op(&mut doc, Op::Ccpm { on: false, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    assert!(op(&mut doc, Op::BufferStatus { date: "2026-11-06".into() }).is_err());
}

/// Critical chain with the settings left as they are.
fn cc_on(doc: &mut Doc, method: Option<&str>, more: doc::CcpmMore) {
    op(doc, Op::Ccpm { on: true, share: None, method: method.map(String::from), feeding: None, level: None, reset: false, more }).unwrap();
}
fn bufs(doc: &Doc) -> Vec<(String, i64)> { doc.p.tasks.iter().filter(|t| t.buffer.is_some()).map(|t| (t.name.clone(), t.dur / D)).collect() }

/// Three phases, each two 10-day tasks and a design review; phases 2 and 3 are held by dates and
/// not linked. Every chain end gets its own buffer before its review (5 days: half of 2 × 5), so
/// each review shows the date to promise; nothing is left unprotected. A phase held too early is
/// warned about: its buffer runs past the next phase's start.
#[test]
fn critical_chain_buffers_every_phase() {
    let mut p = plan(&[(10, ""), (10, "1"), (0, "2"), (10, ""), (10, "4"), (0, "5"), (10, ""), (10, "7"), (0, "8")]);
    for (i, n) in ["A1", "A2", "Review 1", "B1", "B2", "Review 2", "C1", "C2", "Review 3"].iter().enumerate() { p.tasks[i].name = n.to_string() }
    (p.tasks[3].constraint, p.tasks[3].cdate) = (Constraint::SNET, Some(d(2026, 11, 23)));
    (p.tasks[6].constraint, p.tasks[6].cdate) = (Constraint::SNET, Some(d(2026, 12, 14)));
    let mut doc = Doc::new(p);
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    cc_on(&mut doc, None, Default::default());
    assert_eq!(bufs(&doc), [("Project Buffer".into(), 5), ("Phase Buffer – Review 2".into(), 5), ("Phase Buffer – Review 1".into(), 5)]);
    let c = doc.p.ccpm.clone().unwrap();
    assert_eq!((c.chain.clone(), c.others.clone()), (vec![u[6], u[7], u[8]], vec![vec![u[3], u[4], u[5]], vec![u[0], u[1], u[2]]]));
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    let s = schedule(&doc.p).unwrap();
    let fin = |i: usize| date_of(s.ef[i] - 1);
    // A1 2–6 Nov, A2 9–13 Nov, buffer 16–20 Nov: review 1 on 20 Nov; B 23 Nov–4 Dec, review 2 on 11 Dec
    assert_eq!((fin(2), fin(5), fin(8)), (d(2026, 11, 20), d(2026, 12, 11), d(2027, 1, 1)));
    assert_eq!((c.focused_finish, c.committed), (Some(d(2026, 12, 25)), Some(d(2027, 1, 1))));
    let calc = Calc::new(&doc.p, "%Y-%m-%d", d(2026, 11, 2));
    assert_eq!((calc.text(0, "chain"), calc.text(9, "buftype"), calc.text(10, "buftype")), ("Yes".into(), "Project".into(), "Phase".into()));
    // rebuilt, the same buffers
    cc_on(&mut doc, None, Default::default());
    assert_eq!(bufs(&doc).len(), 3);
    // phase 3 held to start 7 Dec: phase 2's buffer (to 11 Dec) runs past it
    let c1 = doc.p.idx(u[6]).unwrap();
    doc.p.tasks[c1].cdate = Some(d(2026, 12, 7));
    cc_on(&mut doc, None, Default::default());
    let w = doc.p.ccpm.clone().unwrap().warnings;
    assert!(w.len() == 1 && w[0].contains("Phase Buffer – Review 2") && w[0].contains("C1"), "{w:?}");
    // off: everything back
    op(&mut doc, Op::Ccpm { on: false, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    assert_eq!(doc.p.tasks.len(), 9);
}

/// Milestone buffers: one chain with a gate halfway. Before the gate, half of its 5 days of safety
/// (2.5, rounded up to 3); after it, the project buffer (3 days). Without: one buffer of 5 days.
#[test]
fn critical_chain_milestone_buffers() {
    let mut doc = Doc::new(plan(&[(10, ""), (0, "1"), (10, "2"), (0, "3")]));
    cc_on(&mut doc, None, doc::CcpmMore { milestones: Some(true), ..Default::default() });
    assert_eq!(bufs(&doc), [("Milestone Buffer – T2".into(), 3), ("Project Buffer".into(), 3)]);
    let s = schedule(&doc.p).unwrap();
    // T1 2–6 Nov, gate buffer 9–11 Nov, gate 11 Nov, T3 12–18 Nov, project buffer 19–23 Nov, finish 23 Nov
    assert_eq!((date_of(s.ef[1] - 1), date_of(s.ef[3] - 1)), (d(2026, 11, 11), d(2026, 11, 23)));
    // without: one project buffer, the gate on the focused date
    cc_on(&mut doc, None, doc::CcpmMore { milestones: Some(false), ..Default::default() });
    assert_eq!(bufs(&doc), [("Project Buffer".into(), 5)]);
    let s = schedule(&doc.p).unwrap();
    assert_eq!(date_of(s.ef[1] - 1), d(2026, 11, 6));
}

/// Sizing: a share of the chain (pct) and the smallest buffer; and from the risk analysis.
#[test]
fn critical_chain_buffer_sizing_choices() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1")]));
    // 25 % of the 10 focused days: 2.5, rounded up to 3
    cc_on(&mut doc, Some("pct"), doc::CcpmMore { pct: Some(0.25), ..Default::default() });
    assert_eq!(bufs(&doc), [("Project Buffer".into(), 3)]);
    // at least 8 days
    cc_on(&mut doc, Some("half"), doc::CcpmMore { min_days: Some(8.0), ..Default::default() });
    assert_eq!(bufs(&doc), [("Project Buffer".into(), 8)]);
    // risk: the 80 % finish less the focused one, between nothing and all the safety (10 days)
    cc_on(&mut doc, Some("risk"), doc::CcpmMore { min_days: Some(0.0), conf: Some(80), ..Default::default() });
    let b = bufs(&doc)[0].1;
    assert!(b > 2 && b < 10, "{b}");
    cc_on(&mut doc, Some("risk"), doc::CcpmMore { conf: Some(50), ..Default::default() });
    assert!(bufs(&doc)[0].1 < b);
    assert!(op(&mut doc, Op::Ccpm { on: true, share: None, method: Some("risk".into()), feeding: None, level: None, reset: false, more: doc::CcpmMore { conf: Some(70), ..Default::default() } }).is_err());
}

/// Feeding chains start as late as their buffers allow (T3 waits until just before its buffer),
/// unless asked otherwise; off puts them back to as soon as possible.
#[test]
fn critical_chain_feeding_chains_start_late() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1,3"), (4, "")]));
    cc_on(&mut doc, None, Default::default());
    let s = schedule(&doc.p).unwrap();
    // chain T1 2–6 Nov then T2; T3 (2 days) and its 1-day buffer end on 6 Nov: T3 4–5 Nov
    assert_eq!((date_of(s.es[2]), date_of(s.ef[2] - 1)), (d(2026, 11, 4), d(2026, 11, 5)));
    assert_eq!(doc.p.tasks[2].constraint, Constraint::ALAP);
    cc_on(&mut doc, None, doc::CcpmMore { late: Some(false), ..Default::default() });
    let s = schedule(&doc.p).unwrap();
    assert_eq!((date_of(s.es[2]), doc.p.tasks[2].constraint), (d(2026, 11, 2), Constraint::ASAP));
    cc_on(&mut doc, None, doc::CcpmMore { late: Some(true), ..Default::default() });
    op(&mut doc, Op::Ccpm { on: false, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    assert_eq!(doc.p.tasks[2].constraint, Constraint::ASAP);
}

/// A late feeding chain that would put its person on two tasks at once stays early: T3 feeds T4
/// and shares the engineer with T2, which runs right where T3 would move to.
#[test]
fn critical_chain_late_feeding_keeps_people_apart() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1"), (4, ""), (2, "2,3")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::ResInsert { name: "Engineer".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[1], field: "res".into(), value: "Engineer".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[2], field: "res".into(), value: "Engineer".into() }).unwrap();
    cc_on(&mut doc, None, Default::default());
    let s = schedule(&doc.p).unwrap();
    let busy = |a: usize, b: usize| s.es[a] < s.ef[b] && s.es[b] < s.ef[a];
    assert!(!busy(1, 2), "{} {} / {} {}", date_of(s.es[1]), date_of(s.ef[1]), date_of(s.es[2]), date_of(s.ef[2]));
    assert_eq!((doc.p.tasks[2].constraint, date_of(s.es[2])), (Constraint::ASAP, d(2026, 11, 2)));
    assert!(doc.p.ccpm.as_ref().unwrap().alap.is_empty());
}

/// Resource buffers: an alert 5 working days before the engineer joins the chain at T2.
#[test]
fn critical_chain_resource_buffers() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::ResInsert { name: "Engineer".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[1], field: "res".into(), value: "Engineer".into() }).unwrap();
    cc_on(&mut doc, None, doc::CcpmMore { resource: Some(true), ..Default::default() });
    let i = doc.p.tasks.iter().position(|t| t.name == "Resource Buffer – Engineer for T2").unwrap();
    let s = schedule(&doc.p).unwrap();
    // T2 starts 9 Nov: the alert on 2 Nov; the finish to promise is unchanged
    assert_eq!((date_of(s.es[i]), doc.p.ccpm.as_ref().unwrap().committed), (d(2026, 11, 2), Some(d(2026, 11, 20))));
    // buffer status leaves it alone
    op(&mut doc, Op::BufferStatus { date: "2026-11-04".into() }).unwrap();
    assert!(doc.p.tasks[i].buffer.as_ref().unwrap().history.is_empty());
}

/// A milestone with nothing before it is reported, not buffered.
#[test]
fn critical_chain_reports_what_it_cannot_protect() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1"), (0, "")]));
    doc.p.tasks[2].name = "Kick-off".into();
    cc_on(&mut doc, None, Default::default());
    let w = doc.p.ccpm.clone().unwrap().warnings;
    assert!(w.iter().any(|x| x.starts_with("Kick-off: a milestone with no predecessors")), "{w:?}");
    assert_eq!(bufs(&doc).len(), 1);
}

/// Project XML keeps the safe and focused durations and the buffers, and opens with critical chain on.
#[test]
fn critical_chain_survives_project_xml() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1,3"), (4, "")]));
    cc_on(&mut doc, None, Default::default());
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::Set { uid: u[0], field: "pct".into(), value: "100".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u[0], field: "dur".into(), value: "7d".into() }).unwrap();
    op(&mut doc, Op::BufferStatus { date: "2026-11-09".into() }).unwrap();
    let s = schedule(&doc.p).unwrap();
    let xml = io::mspdi::write(&doc.p, &s, &vec![0.0; doc.p.tasks.len()]);
    assert!(xml.contains("<Alias>Focused Duration</Alias>") && xml.contains("<Value>Feeding</Value>"));
    let (q, notes) = io::mspdi::read_notes(&xml).unwrap();
    assert!(notes.iter().any(|n| n.starts_with("Critical chain is on")));
    let c = q.ccpm.clone().unwrap();
    let before = doc.p.ccpm.clone().unwrap();
    assert_eq!((c.on, c.chain.clone(), c.committed, c.focused_finish), (true, before.chain.clone(), before.committed, before.focused_finish));
    assert_eq!(q.tasks.iter().map(|t| (t.safe, t.focused)).collect::<Vec<_>>(), doc.p.tasks.iter().map(|t| (t.safe, t.focused)).collect::<Vec<_>>());
    let key = |p: &Project| p.tasks.iter().filter_map(|t| t.buffer.as_ref().map(|b| (t.name.clone(), b.kind, b.size, b.used, b.planned, b.chain.clone(), b.feeds))).collect::<Vec<_>>();
    assert_eq!(key(&q), key(&doc.p));
    assert_eq!(c.alap, before.alap);
}

/// Moving the status date records no progress; Update Project's "as planned" does, says so first
/// (the preview), and marks it assumed until real progress is typed; Check Schedule lists it.
#[test]
fn status_date_alone_records_no_progress_and_assumed_progress_is_marked() {
    // T1 2–13 Nov (10d), T2 16–27 Nov after it, T3 30 Nov–4 Dec after T2
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1"), (5, "2")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    op(&mut doc, Op::StatusDate { date: "2026-11-20".into() }).unwrap();
    assert_eq!(doc.p.status, Some(d(2026, 11, 20)));
    assert!(doc.p.tasks.iter().all(|t| t.pct == 0.0 && t.act_start.is_none() && !t.assumed));
    // what Update Project would do through 20 Nov: T1 done (start and finish), T2 half (a start)
    let pv = doc::update_preview(&doc.p, "2026-11-20", false, "%Y-%m-%d").unwrap();
    assert_eq!(pv, doc::UpdatePreview { progress: 2, starts: 2, finishes: 1, moved: 0, kept: 0 });
    assert!(doc.p.tasks.iter().all(|t| t.pct == 0.0), "the preview changes nothing");
    op(&mut doc, Op::UpdateProject { through: "2026-11-20".into(), reschedule: false }).unwrap();
    assert_eq!(doc.p.tasks.iter().map(|t| (t.pct, t.assumed)).collect::<Vec<_>>(), [(100.0, true), (50.0, true), (0.0, false)]);
    let c = Calc::new(&doc.p, "%Y-%m-%d", d(2026, 11, 20));
    let ck = check::run(&c, &Default::default());
    let a = ck.iter().find(|x| x.key == "assumed").unwrap();
    assert_eq!((a.pass, a.uids.clone()), (false, vec![u[0], u[1]]));
    assert_eq!(c.text(1, "assumed"), "Yes");
    // typing the real figure makes it measured
    op(&mut doc, Op::Set { uid: u[1], field: "pct".into(), value: "40".into() }).unwrap();
    assert!(!doc.p.tasks[1].assumed && doc.p.tasks[0].assumed);
    // Mark on Track marks too; clearing the status date with an empty one
    op(&mut doc, Op::MarkOnTrack { uids: vec![u[1]] }).unwrap();
    assert!(doc.p.tasks[1].assumed && doc.p.tasks[1].pct == 50.0);
    op(&mut doc, Op::StatusDate { date: "".into() }).unwrap();
    assert_eq!(doc.p.status, None);
    // rescheduling: the preview counts the unstarted tasks it would move
    let mut d2 = Doc::new(plan(&[(10, ""), (10, "1")]));
    let pv = doc::update_preview(&d2.p, "2026-11-04", true, "%Y-%m-%d").unwrap();
    assert_eq!((pv.progress, pv.moved), (0, 1));
    op(&mut d2, Op::UpdateProject { through: "2026-11-04".into(), reschedule: true }).unwrap();
    assert!(d2.p.tasks.iter().all(|t| !t.assumed));
}

/// Rescheduling holds unstarted work back with a Start No Earlier Than but never replaces a
/// constraint of the task's own (a deadline, a fixed start), and the preview says how many keep theirs.
#[test]
fn rescheduling_keeps_the_tasks_own_constraints() {
    // T1..T4 all due by 4 Nov; T2 has a deadline (kept), T3 and T4 an earlier SNET (raised)
    let mut doc = Doc::new(plan(&[(5, ""), (5, ""), (5, ""), (5, "")]));
    (doc.p.tasks[1].constraint, doc.p.tasks[1].cdate) = (Constraint::FNLT, Some(d(2026, 11, 20)));
    (doc.p.tasks[2].constraint, doc.p.tasks[2].cdate) = (Constraint::SNET, Some(d(2026, 11, 3)));
    (doc.p.tasks[3].constraint, doc.p.tasks[3].cdate) = (Constraint::SNET, Some(d(2026, 11, 4)));
    let pv = doc::update_preview(&doc.p, "2026-11-04", true, "%Y-%m-%d").unwrap();
    assert_eq!((pv.moved, pv.kept), (3, 1));
    op(&mut doc, Op::UpdateProject { through: "04-Nov-26".into(), reschedule: true }).unwrap();
    let c: Vec<_> = doc.p.tasks.iter().map(|t| (t.constraint, t.cdate)).collect();
    assert_eq!(c, [(Constraint::SNET, Some(d(2026, 11, 5))), (Constraint::FNLT, Some(d(2026, 11, 20))), (Constraint::SNET, Some(d(2026, 11, 5))), (Constraint::SNET, Some(d(2026, 11, 5)))]);
    assert_eq!(doc.p.status, Some(d(2026, 11, 4)));
}

/// Progress typed for work planned after the status date never writes actual dates after it:
/// 100 % finishes it (and 50 % starts it) by the status date; with no status date the plan's dates are used.
#[test]
fn progress_never_writes_actual_dates_after_the_status_date() {
    // T1 2–6 Nov, T2 9–13 Nov after it; status 4 Nov (unstarted work moves after it)
    let mut doc = Doc::new(plan(&[(5, ""), (5, "1")]));
    let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    doc.p.status = Some(d(2026, 11, 4));
    op(&mut doc, Op::Set { uid: u[1], field: "pct".into(), value: "100".into() }).unwrap();
    assert_eq!((doc.p.tasks[1].act_start, doc.p.tasks[1].act_finish), (Some(d(2026, 11, 4)), Some(d(2026, 11, 4))));
    op(&mut doc, Op::Set { uid: u[0], field: "pct".into(), value: "100".into() }).unwrap();
    assert_eq!((doc.p.tasks[0].act_start, doc.p.tasks[0].act_finish), (Some(d(2026, 11, 4)), Some(d(2026, 11, 4))));
    // a task started earlier keeps its start; 0 % clears the actual dates
    op(&mut doc, Op::Set { uid: u[1], field: "pct".into(), value: "0".into() }).unwrap();
    assert_eq!((doc.p.tasks[1].act_start, doc.p.tasks[1].act_finish), (None, None));
    op(&mut doc, Op::Set { uid: u[1], field: "pct".into(), value: "50".into() }).unwrap();
    assert_eq!((doc.p.tasks[1].act_start, doc.p.tasks[1].act_finish), (Some(d(2026, 11, 4)), None));
    // no status date: the planned dates
    let mut d2 = Doc::new(plan(&[(5, ""), (5, "1")]));
    let u2 = d2.p.tasks[1].uid;
    op(&mut d2, Op::Set { uid: u2, field: "pct".into(), value: "100".into() }).unwrap();
    assert_eq!((d2.p.tasks[1].act_start, d2.p.tasks[1].act_finish), (Some(d(2026, 11, 9)), Some(d(2026, 11, 13))));
    // Update Project through a later date fills dates up to that date, not the old status date
    let mut d3 = Doc::new(plan(&[(5, ""), (5, "1")]));
    d3.p.status = Some(d(2026, 11, 3));
    op(&mut d3, Op::UpdateProject { through: "13-Nov-26".into(), reschedule: false }).unwrap();
    assert_eq!(d3.p.tasks[1].act_finish, Some(d(2026, 11, 13)));
}

/// Calculated durations (summaries, remaining work) show one decimal; a task's own duration as typed.
#[test]
fn calculated_durations_show_one_decimal() {
    let mut p = plan(&[(0, ""), (5, ""), (5, "2")]);
    p.tasks[0].name = "Phase".into();
    for t in p.tasks.iter_mut().skip(1) { t.level = 1 }
    p.tasks[1].dur = 5 * D + 53; // 5.11 days
    p.tasks[1].pct = 10.0;
    p.tasks[1].act_start = Some(d(2026, 11, 2));
    let c = Calc::new(&p, "%Y-%m-%d", d(2026, 11, 2));
    assert_eq!(c.text(1, "dur"), "5.11 days");
    assert_eq!(c.text(1, "rem"), "4.6 days");
    assert!(!c.text(0, "dur").contains(".11"), "{}", c.text(0, "dur"));
    assert_eq!(parse::fmt_dur_dp(13 * D + 53, Unit::D, D, 1), "13.1 days");
}

/// Update from Spreadsheet: rows matched by Activity ID (not position), the header found under a
/// title row, shares read as percentages, actual dates kept, unknown IDs, summaries and bad values
/// reported, and the edits applied as measured progress in one step.
#[test]
fn progress_from_a_spreadsheet_by_activity_id() {
    let mut p = plan(&[(0, ""), (10, ""), (10, "2"), (5, "3")]);
    p.tasks[0].name = "Phase".into();
    for (t, c) in p.tasks.iter_mut().zip(["P1", "P1.1", "P1.2", "P1.3"]) { t.code = c.into() }
    for t in p.tasks.iter_mut().skip(1) { t.level = 1 }
    p.status = Some(d(2026, 11, 20));
    let rows: Vec<Vec<String>> = [
        vec!["Monthly progress – Propane", "", "", "", ""],
        vec!["Activity ID", "Description", "Actual Start", "% Complete", "Actual Finish"],
        vec!["P1.3", "Testing", "", "", ""],
        vec!["p1.1", "Design", "2026-11-03", "1", "2026-11-13"],
        vec!["P1.2", "Build", "2026-11-16", "0.45", ""],
        vec!["P9.9", "Not in the plan", "", "0.5", ""],
        vec!["P1", "Phase", "", "0.3", ""],
    ].iter().map(|r| r.iter().map(|x| x.to_string()).collect()).collect();
    let m = progin::guess(&rows);
    assert_eq!((m.header, m.key, m.key_by.as_str()), (1, 0, "code"));
    assert_eq!(m.cols, ["", "", "astart", "pct", "afinish"]);
    let pv = progin::preview(&p, "%Y-%m-%d", d(2026, 11, 20), &rows, &m);
    assert_eq!((pv.rows, pv.matched, pv.missing.clone(), pv.summaries.clone()), (5, 3, vec!["P9.9".to_string()], vec!["P1".to_string()]));
    // P1.1 done 3–13 Nov, P1.2 started 16 Nov at 45 %
    let ch: Vec<(String, String, String)> = pv.changes.iter().map(|c| (c.code.clone(), c.field.clone(), c.now.clone())).collect();
    assert!(ch.contains(&("P1.1".into(), "pct".into(), "100%".into())) && ch.contains(&("P1.2".into(), "pct".into(), "45%".into())), "{ch:?}");
    assert!(ch.iter().any(|c| c.0 == "P1.1" && c.1 == "afinish") && ch.iter().any(|c| c.0 == "P1.2" && c.1 == "astart"), "{ch:?}");
    assert!(p.tasks.iter().all(|t| t.pct == 0.0), "the preview changes nothing");
    // applied as one step: measured progress, the actual dates as given
    let mut doc = Doc::new(p);
    op(&mut doc, Op::Cells { cells: pv.cells.clone() }).unwrap();
    let t = |k: usize| (doc.p.tasks[k].pct, doc.p.tasks[k].act_start, doc.p.tasks[k].act_finish, doc.p.tasks[k].assumed);
    assert_eq!(t(1), (100.0, Some(d(2026, 11, 3)), Some(d(2026, 11, 13)), false));
    assert_eq!(t(2), (45.0, Some(d(2026, 11, 16)), None, false));
    assert_eq!(doc.p.tasks[3].pct, 0.0);
    assert_eq!(doc.history_names(1).0, ["Edit 5 cells"]);
    // a value that is not a percentage is reported, the rest still read
    let mut bad = rows.clone();
    bad[4][3] = "half".into();
    let pv = progin::preview(&doc.p, "%Y-%m-%d", d(2026, 11, 20), &bad, &m);
    assert!(pv.errors.iter().any(|e| e.contains("half")), "{:?}", pv.errors);
}

/// A CSV with a title line above the table (no separator in it) is still split into columns.
#[test]
fn csv_with_a_title_line_is_split() {
    let f = std::env::temp_dir().join(format!("dp-title-{}.csv", std::process::id()));
    std::fs::write(&f, "Propane progress 04-Dec\nActivity ID,% Complete\nP1.1,0.4\n").unwrap();
    let (_, rows) = io::table::read_sheet(&f, None).unwrap();
    assert_eq!(rows[1], ["Activity ID", "% Complete"]);
    assert_eq!(rows[2], ["P1.1", "0.4"]);
    std::fs::write(&f, "A;B\n1;2\n").unwrap();
    assert_eq!(io::table::read_sheet(&f, None).unwrap().1[1], ["1", "2"]);
    let _ = std::fs::remove_file(&f);
}

/// Keep unstarted work in place: with the status date past a task that has not started, the task
/// stays on its planned dates (late, and listed by the checks) instead of moving after the date;
/// entering progress is what moves the plan.
#[test]
fn unstarted_work_can_stay_where_planned() {
    // T1 2–13 Nov, T2 16–27 Nov; status date 10 Nov, nothing started
    let mut p = plan(&[(10, ""), (10, "1")]);
    p.status = Some(d(2026, 11, 10));
    let s = schedule(&p).unwrap();
    assert_eq!(date_of(s.es[0]), d(2026, 11, 11), "by default unstarted work moves after the status date");
    p.opts.keep_unstarted = true;
    let s = schedule(&p).unwrap();
    assert_eq!((date_of(s.es[0]), date_of(s.ef[1] - 1)), (d(2026, 11, 2), d(2026, 11, 27)), "kept where planned");
    let c = Calc::new(&p, "%Y-%m-%d", d(2026, 11, 10));
    assert_eq!((c.text(0, "late"), c.text(1, "late")), ("Yes".into(), "No".into()));
    let ck = check::run(&c, &Default::default());
    assert_eq!(ck.iter().find(|x| x.key == "dates").unwrap().uids, vec![p.tasks[0].uid]);
    // progress entered: the remaining work goes after the status date, and its successor follows
    let mut doc = Doc::new(p);
    let u = doc.p.tasks[0].uid;
    op(&mut doc, Op::Set { uid: u, field: "astart".into(), value: "2026-11-04".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u, field: "pct".into(), value: "40".into() }).unwrap();
    let s = schedule(&doc.p).unwrap();
    assert_eq!(date_of(s.es[0]), d(2026, 11, 4));
    assert!(date_of(s.ef[0] - 1) > d(2026, 11, 13) && date_of(s.es[1]) > d(2026, 11, 16), "{} {}", date_of(s.ef[0] - 1), date_of(s.es[1]));
    // the option is kept with the plan only when on
    assert!(serde_json::to_string(&SchedOpts::default()).unwrap().find("keep_unstarted").is_none());
}

/// Finish date odds with critical chain on: each task runs from its focused to its safe duration
/// and the buffers count for nothing, so every run finishes between the focused finish (13 Nov) and
/// the all-safe finish (27 Nov), and the chance of the committed date (20 Nov) is shown.
#[test]
fn critical_chain_finish_odds() {
    let mut doc = Doc::new(plan(&[(10, ""), (10, "1")]));
    op(&mut doc, Op::Ccpm { on: true, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }).unwrap();
    let r = risk::simulate(&doc.p, &risk::SimOpts { iterations: 400, ..Default::default() }).unwrap();
    assert!(date_of(r.p10 - 1) >= d(2026, 11, 13) && date_of(r.p90 - 1) <= d(2026, 11, 27), "{} {}", date_of(r.p10), date_of(r.p90));
    assert_eq!(date_of(r.planned - 1), d(2026, 11, 20));
    assert!(r.planned_chance > 0.4 && r.planned_chance < 1.0, "{}", r.planned_chance);
}

/// 0.11.26: the ▲▼ beside a cell steps durations by their unit, dates by working days, percentages by 5.
#[test]
fn cells_step_up_and_down() {
    let p = plan(&[(5, "")]);
    let c = Calc::new(&p, "%d-%b-%y", d(2026, 11, 1));
    let st = |k: &str, t: &str, up: bool| c.step(0, k, t, up).unwrap_or_default();
    assert_eq!(st("dur", "7 days", true), "8 days");
    assert_eq!(st("dur", "1 day", false), "0 days");
    assert_eq!(st("dur", "0 days", false), "0 days");
    assert_eq!(st("dur", "6 hrs", true), "7 hrs");
    assert_eq!(st("pct", "47%", true), "50%");
    assert_eq!(st("pct", "50.00%", true), "55%");
    assert_eq!(st("pct", "100%", true), "100%");
    assert_eq!(st("pct", "3%", false), "0%");
    // Friday 06-Nov-26 and Monday 09-Nov-26: the weekend is skipped both ways.
    assert_eq!(st("start", "06-Nov-26", true), "09-Nov-26");
    assert_eq!(st("finish", "09-Nov-26", false), "06-Nov-26");
    assert_eq!(st("start", "04-Nov-26", true), "05-Nov-26");
    assert!(c.step(0, "name", "Task", true).is_none());
    assert!(c.step(0, "start", "not a date", true).is_none());
}

/// 0.11.27: typing the finish of a task under way (after the status date) lands it on that day; the % stays.
#[test]
fn typed_finish_of_a_task_under_way_holds() {
    let mut doc = Doc::new(plan(&[(10, "")]));
    let u = doc.p.tasks[0].uid;
    doc.p.status = Some(d(2026, 11, 6));
    op(&mut doc, Op::Set { uid: u, field: "astart".into(), value: "2026-11-02".into() }).unwrap();
    op(&mut doc, Op::Set { uid: u, field: "pct".into(), value: "50".into() }).unwrap();
    for want in ["2026-11-19", "2026-11-23", "2026-11-12"] {
        op(&mut doc, Op::Set { uid: u, field: "finish".into(), value: want.into() }).unwrap();
        let c = Calc::new(&doc.p, "%Y-%m-%d", d(2026, 11, 6));
        assert_eq!(date_of(c.s.ef[0] - 1).to_string(), want, "typed {want}");
        assert_eq!(doc.p.tasks[0].pct, 50.0);
    }
    // Before the work left can resume: refused, with the day it resumes.
    let e = op(&mut doc, Op::Set { uid: u, field: "finish".into(), value: "2026-11-04".into() }).unwrap_err();
    assert!(e.contains("resumes on"), "{e}");
}

/// 0.11.30: Mark on Track keeps a task's planned finish: an old Expected Finish is cleared.
#[test]
fn mark_on_track_clears_an_expected_finish() {
    let mut doc = Doc::new(plan(&[(20, "")]));
    let u = doc.p.tasks[0].uid;
    let planned = Calc::new(&doc.p, "%Y-%m-%d", d(2026, 11, 13)).s.ef[0];
    doc.p.status = Some(d(2026, 11, 13));
    doc.p.tasks[0].exp_finish = Some(d(2027, 1, 29));
    op(&mut doc, Op::MarkOnTrack { uids: vec![u] }).unwrap();
    let c = Calc::new(&doc.p, "%Y-%m-%d", d(2026, 11, 13));
    assert!(doc.p.tasks[0].pct > 0.0 && doc.p.tasks[0].exp_finish.is_none());
    assert_eq!(c.s.ef[0], planned, "pct {} planned {} got {}", doc.p.tasks[0].pct, date_of(planned), date_of(c.s.ef[0]));
}

/// 0.11.30: % Complete keeps 2 decimals: typed (8.32) and Mark on Track claim the exact planned share, so
/// a task on track shows no variance; whole numbers in older files read as before.
#[test]
fn percent_complete_keeps_two_decimals() {
    let mut doc = Doc::new(plan(&[(30, "")]));
    let u = doc.p.tasks[0].uid;
    op(&mut doc, Op::Set { uid: u, field: "pct".into(), value: "8.32".into() }).unwrap();
    assert_eq!(doc.p.tasks[0].pct, 8.32);
    op(&mut doc, Op::Set { uid: u, field: "pct".into(), value: "8.326%".into() }).unwrap();
    assert_eq!(doc.p.tasks[0].pct, 8.33);
    op(&mut doc, Op::Set { uid: u, field: "pct".into(), value: "0".into() }).unwrap();
    // 7 of 30 working days by the status date: 23.33 %, not 23 %.
    doc.p.status = Some(d(2026, 11, 10));
    op(&mut doc, Op::MarkOnTrack { uids: vec![u] }).unwrap();
    assert_eq!(doc.p.tasks[0].pct, 23.33);
    let t: Task = serde_json::from_str(r#"{"uid":9,"name":"Old","dur":480,"pct":45}"#).unwrap();
    assert_eq!(t.pct, 45.0);
    assert_eq!(crate::model::pct_whole(99.6), 99);
    assert_eq!(crate::model::pct_whole(0.2), 1);
}

/// 0.11.31: the Indicators column names each task's states, most important first, and a filter on it
/// matches whole names.
#[test]
fn indicators_name_each_tasks_state() {
    let mut p = plan(&[(5, ""), (5, "1"), (3, ""), (2, "")]);
    p.status = Some(d(2026, 11, 13));
    p.opts.keep_unstarted = true;
    p.tasks[1].constraint = Constraint::MFO;
    p.tasks[1].cdate = Some(d(2026, 11, 20));
    p.tasks[2].constraint = Constraint::ALAP;
    p.tasks[2].notes = "Ask the client".into();
    p.tasks[0].act_start = Some(d(2026, 11, 2));
    p.tasks[0].pct = 100.0;
    p.tasks[0].act_finish = Some(d(2026, 11, 6));
    let c = Calc::new(&p, "%Y-%m-%d", d(2026, 11, 13));
    assert_eq!(c.indicators(0)[0], "Complete");
    assert!(c.indicators(1).contains(&"Must Finish On") && c.indicators(1).contains(&"Critical"), "{:?}", c.indicators(1));
    assert!(c.indicators(2).contains(&"As Late As Possible") && c.indicators(2).contains(&"Notes") && !c.indicators(2).contains(&"Late"), "{:?}", c.indicators(2));
    assert_eq!(c.indicators(3)[0], "Late", "{:?}", c.indicators(3));
    let late = crate::query::Filter { name: "Late".into(), rules: vec![crate::query::Rule { field: "indicators".into(), test: "contains".into(), value: "Late".into(), value2: String::new(), or: false }], summaries: false, highlight: false };
    let hit: Vec<usize> = (0..4).filter(|&i| c.matches(i, &late)).collect();
    assert_eq!(hit, vec![3], "As Late As Possible is not Late");
}

/// Multiple critical paths: a chain that ends before the project finish ends its own path, so it
/// shows no float and is critical; the option is read back from a Project XML file whose open ends
/// show no float, and float and late dates are written to the file.
#[test]
fn multiple_critical_paths() {
    // T1 → T2 (5 days, then nothing), T3 10 days alone: the project ends with T3
    let mut p = plan(&[(3, ""), (2, "1"), (10, "")]);
    let s = schedule(&p).unwrap();
    assert_eq!((s.tf[0] / D, s.tf[1] / D, s.tf[2] / D), (5, 5, 0), "standard: float up to the project finish");
    p.opts.multi_critical = true;
    let s = schedule(&p).unwrap();
    assert_eq!((s.tf[0], s.tf[1], s.tf[2]), (0, 0, 0), "each open end finishes its own path");
    assert!((0..3).all(|i| s.critical(&p, i)) && s.ff[1] == 0);
    // written with its float, read back with the option on
    let xml = io::mspdi::write(&p, &s, &[0.0; 3]);
    assert!(xml.contains("<TotalSlack>0</TotalSlack>") && xml.contains("<LateFinish>"));
    let (q, notes) = io::mspdi::read_notes(&xml).unwrap();
    assert!(q.opts.multi_critical && notes.iter().any(|n| n.contains("Multiple critical paths")), "{notes:?}");
    // a standard plan stays standard, and its float is in the file (5 days of 480 min, in tenths of a minute)
    p.opts.multi_critical = false;
    let s = schedule(&p).unwrap();
    let xml = io::mspdi::write(&p, &s, &[0.0; 3]);
    assert!(xml.contains("<TotalSlack>24000</TotalSlack>"));
    assert!(!io::mspdi::read(&xml).unwrap().opts.multi_critical);
    assert!(serde_json::to_string(&SchedOpts::default()).unwrap().find("multi_critical").is_none());
}

/// A start no earlier than a date before the project start holds the task on that date (as other
/// schedulers do), and Check Schedule lists it, since it is usually a mistyped year.
#[test]
fn constraint_before_the_project_start_holds() {
    let mut p = plan(&[(2, ""), (2, "")]);
    p.tasks[1].constraint = Constraint::SNET;
    p.tasks[1].cdate = Some(d(2025, 11, 3));
    let s = schedule(&p).unwrap();
    assert_eq!((date_of(s.es[0]), date_of(s.es[1])), (d(2026, 11, 2), d(2025, 11, 3)));
    let c = Calc::new(&p, "%Y-%m-%d", d(2026, 11, 2));
    let ck = check::run(&c, &Default::default());
    assert_eq!(ck.iter().find(|x| x.key == "early").unwrap().uids, vec![p.tasks[1].uid]);
    // a date after the project start works as before
    p.tasks[1].cdate = Some(d(2026, 11, 10));
    assert_eq!(date_of(schedule(&p).unwrap().es[1]), d(2026, 11, 10));
}

/// Keep started work where planned: a task 13 % done whose status date moves a week on keeps its
/// finish (it shows late and the checks list it) instead of moving its remaining work after the date;
/// one edit switches both kinds of unfinished work.
#[test]
fn started_work_can_stay_where_planned() {
    // T1 2–13 Nov (10 days), started 2 Nov, 10 % done (1 day); status date moved to 6 Nov
    let mut p = plan(&[(10, ""), (5, "1")]);
    p.tasks[0].act_start = Some(d(2026, 11, 2));
    p.tasks[0].pct = 10.0;
    p.status = Some(d(2026, 11, 6));
    let s = schedule(&p).unwrap();
    assert!(date_of(s.ef[0] - 1) > d(2026, 11, 13), "by default the 9 days left resume after the status date");
    let mut doc = Doc::new(p);
    op(&mut doc, Op::KeepDates { keep: true }).unwrap();
    assert!(doc.p.opts.keep_started && doc.p.opts.keep_unstarted);
    let p = &doc.p;
    let s = schedule(p).unwrap();
    assert_eq!((date_of(s.ef[0] - 1), date_of(s.es[1])), (d(2026, 11, 13), d(2026, 11, 16)), "kept where planned, successor too");
    let c = Calc::new(p, "%Y-%m-%d", d(2026, 11, 6));
    assert_eq!((c.text(0, "late"), c.text(1, "late")), ("Yes".into(), "No".into()));
    let ck = check::run(&c, &Default::default());
    assert_eq!(ck.iter().find(|x| x.key == "dates").unwrap().uids, vec![p.tasks[0].uid]);
    // progress caught up: not late any more
    let mut q = p.clone();
    q.tasks[0].pct = 50.0;
    assert_eq!(Calc::new(&q, "%Y-%m-%d", d(2026, 11, 6)).text(0, "late"), "No");
    // and back
    op(&mut doc, Op::KeepDates { keep: false }).unwrap();
    assert!(!doc.p.opts.keep_started && !doc.p.opts.keep_unstarted);
    assert!(serde_json::to_string(&SchedOpts::default()).unwrap().find("keep_started").is_none());
}

/// A link the last update could not follow shows on its task (Indicators › Stale link).
#[test]
fn a_stale_link_shows_on_its_task() {
    let mut p = plan(&[(2, "")]);
    p.tasks[0].ext.push(ExtLink { pid: String::new(), stale: true, file: "Other.dplan".into(), uid: 1, kind: LinkType::FS, lag: 0, elapsed: false, plan: "Other".into(), code: String::new(), name: "X".into(), start: 0, finish: 0 });
    let c = Calc::new(&p, "%Y-%m-%d", d(2026, 11, 2));
    assert!(c.indicators(0).contains(&"Stale link") && c.indicators(0).contains(&"Driven by another plan"));
}

#[test]
fn baseline_save_dates() {
    let mut doc = Doc::new(plan(&[(2, ""), (3, "1")]));
    let u0 = doc.p.tasks[0].uid;
    op(&mut doc, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
    op(&mut doc, Op::Baseline { uids: vec![u0], clear: false, n: 2 }).unwrap();
    let today = chrono::Local::now().date_naive();
    assert_eq!(doc.p.baseline_dates.get(&0), Some(&today));
    assert_eq!(doc.p.baseline_dates.get(&2), Some(&today));
    assert_eq!(Calc::new(&doc.p, "%d-%b-%y", today).summary().baselines, [0, 2]);
    // Kept in the file; a file from before has none and still loads.
    let back: Project = serde_json::from_str(&serde_json::to_string(&doc.p).unwrap()).unwrap();
    assert_eq!(back.baseline_dates, doc.p.baseline_dates);
    let mut v = serde_json::to_value(&doc.p).unwrap();
    v.as_object_mut().unwrap().remove("baseline_dates");
    assert!(serde_json::from_value::<Project>(v).unwrap().baseline_dates.is_empty());
    // Clearing it from one task of two keeps the date; from every task forgets it.
    op(&mut doc, Op::Baseline { uids: vec![u0], clear: true, n: 0 }).unwrap();
    assert!(doc.p.baseline_dates.contains_key(&0));
    op(&mut doc, Op::Baseline { uids: vec![], clear: true, n: 0 }).unwrap();
    assert!(!doc.p.baseline_dates.contains_key(&0));
    op(&mut doc, Op::Baseline { uids: vec![u0], clear: true, n: 2 }).unwrap();
    assert!(!doc.p.baseline_dates.contains_key(&2));
    // Undo brings the date back with the baseline.
    doc.undo();
    assert!(doc.p.baseline_dates.contains_key(&2));
}

#[test]
fn undo_names_are_readable() {
    let mut doc = Doc::new(plan(&[(2, "")]));
    assert_eq!(doc::op_name(&Op::ProjectSet { field: "opts".into(), value: serde_json::json!({}) }, &doc.p), "Schedule options");
    op(&mut doc, Op::Ui { key: "gantt".into(), value: serde_json::json!({ "name": "x" }) }).unwrap();
    op(&mut doc, Op::ProjectSet { field: "pct_decimals".into(), value: serde_json::json!(1) }).unwrap();
    op(&mut doc, Op::Snapshot { label: String::new(), comment: String::new() }).unwrap();
    op(&mut doc, Op::ResInsert { name: "R".into() }).unwrap();
    let (u, _) = doc.history_names(10);
    assert_eq!(u, ["Add resource", "Close period", "Percent decimals", "Gantt style"]);
    assert!(u.iter().all(|n| !n.contains(" set") && n != "Ui"));
}

#[test]
fn layouts_save_rename_default_delete_and_undo() {
    use crate::layouts::{self, Layout};
    let mut doc = Doc::new(plan(&[(2, "")]));
    let l = |n: &str| Layout { name: n.into(), view: "gantt".into(), table: "Entry".into(), level: 2, zoom: 40.0, group: vec!["res".into()], ..Layout::default() };
    op(&mut doc, Op::Layout { old: None, layout: Some(l(" Site meeting ")) }).unwrap();
    assert_eq!(doc.p.layouts.list[0].name, "Site meeting");
    // Saving under the same name replaces it (Update with current); a built-in name is refused.
    op(&mut doc, Op::Layout { old: None, layout: Some(Layout { level: 3, ..l("site MEETING") }) }).unwrap();
    assert_eq!((doc.p.layouts.list.len(), doc.p.layouts.list[0].level), (1, 3));
    assert!(op(&mut doc, Op::Layout { old: None, layout: Some(l("Critical")) }).unwrap_err().contains("built-in"));
    assert!(op(&mut doc, Op::Layout { old: None, layout: Some(l("")) }).is_err());
    op(&mut doc, Op::Layout { old: None, layout: Some(l("Night shift")) }).unwrap();
    // The default follows a rename; a rename onto another layout's name is refused.
    op(&mut doc, Op::LayoutDefault { name: "site meeting".into() }).unwrap();
    assert_eq!(doc.p.layouts.default, "site MEETING");
    assert!(op(&mut doc, Op::Layout { old: Some("Site meeting".into()), layout: Some(l("Night shift")) }).unwrap_err().contains("exists already"));
    op(&mut doc, Op::Layout { old: Some("Site meeting".into()), layout: Some(l("Weekly")) }).unwrap();
    assert_eq!(doc.p.layouts.default, "Weekly");
    assert_eq!(doc.history_names(1).0, ["Rename layout"]);
    // A built-in layout can be the default; an unknown one cannot.
    op(&mut doc, Op::LayoutDefault { name: "3-week look-ahead".into() }).unwrap();
    assert_eq!(doc.p.layouts.default, "3-Week Look-ahead");
    assert!(op(&mut doc, Op::LayoutDefault { name: "Nope".into() }).is_err());
    op(&mut doc, Op::LayoutDefault { name: "Weekly".into() }).unwrap();
    // Deleting the default layout clears the default; Undo brings both back.
    op(&mut doc, Op::Layout { old: Some("weekly".into()), layout: None }).unwrap();
    assert_eq!((doc.p.layouts.list.len(), doc.p.layouts.default.as_str()), (1, ""));
    assert_eq!(doc.history_names(1).0, ["Delete layout"]);
    doc.undo();
    assert_eq!((doc.p.layouts.list.len(), doc.p.layouts.default.as_str()), (2, "Weekly"));
    // Kept in the file; a file without layouts (older versions) opens with none, and writes none.
    let back = Project::from_json(&doc.json()).unwrap();
    assert_eq!(back.layouts, doc.p.layouts);
    assert_eq!(layouts::find(&back, "WEEKLY").map(|l| l.level), Some(2));
    let old = Project::from_json(&Doc::new(plan(&[(2, "")])).json()).unwrap();
    assert!(old.layouts.is_empty() && !Doc::new(old).json().contains("\"layouts\""));
    // At most MAX_LAYOUTS.
    let mut p = plan(&[(1, "")]);
    for k in 0..layouts::MAX_LAYOUTS { layouts::put(&mut p, None, Some(l(&format!("L{k}")))).unwrap() }
    assert!(layouts::put(&mut p, None, Some(l("One more"))).is_err());
    assert!(layouts::put(&mut p, None, Some(l("L5"))).is_ok());
}

#[test]
fn layout_filters_read_dates_from_the_status_date() {
    use crate::layouts::{builtins, rel_date};
    // Week ends on Friday (4): the period holding Wednesday 4 Nov starts on Saturday 31 Oct.
    let (st, today) = (d(2026, 11, 4), d(2026, 12, 1));
    assert_eq!(rel_date("[Period]", st, today, 4), Some(d(2026, 10, 31)));
    assert_eq!(rel_date("[period]", d(2026, 11, 6), today, 4), Some(d(2026, 10, 31)));
    assert_eq!(rel_date("[Status]+3w", st, today, 4), Some(d(2026, 11, 25)));
    assert_eq!(rel_date("[STATUS] - 2", st, today, 4), Some(d(2026, 11, 2)));
    assert_eq!(rel_date("[Today]", st, today, 4), Some(today));
    assert_eq!(rel_date("[Status]+x", st, today, 4), None);
    assert_eq!(rel_date("04-Nov-26", st, today, 4), None);
    // Five 5-day tasks in a chain from Monday 2 Nov; the first is done; status date Friday 6 Nov.
    let mut p = plan(&[(5, ""), (5, "1"), (5, "2"), (5, "3"), (5, "4")]);
    p.status = Some(d(2026, 11, 6));
    let mut doc = Doc::new(p);
    let u1 = doc.p.tasks[0].uid;
    op(&mut doc, Op::Set { uid: u1, field: "pct".into(), value: "100".into() }).unwrap();
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 12, 1));
    let hits = |name: &str| { let l = builtins().into_iter().find(|l| l.name == name).unwrap(); (0..5).filter(|&i| c.matches(i, &l.filter)).map(|i| i + 1).collect::<Vec<_>>() };
    // Unfinished work starting by 27 Nov (three weeks on) that has not finished before the status date.
    assert_eq!(hits("3-Week Look-ahead"), [2, 3, 4]);
    // Work in the reporting week up to the status date (31 Oct – 6 Nov).
    assert_eq!(hits("This Period"), [1]);
    assert_eq!(hits("Milestones"), Vec::<usize>::new());
    // Without a status date [Status] is the day progress is measured at (today here).
    doc.p.status = None;
    let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 16));
    let l = builtins().into_iter().find(|l| l.name == "This Period").unwrap();
    assert_eq!((0..5).filter(|&i| c.matches(i, &l.filter)).map(|i| i + 1).collect::<Vec<_>>(), [3]);
}
