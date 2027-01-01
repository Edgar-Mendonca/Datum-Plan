//! Checked cases for locations and the line of balance (0.14.16): hand-worked plans on the standard
//! calendar (08–12, 13–17, Monday to Friday) from Monday 2 November 2026, with the flow lines, rates
//! and warnings worked out by hand.
use crate::{cal::at, doc::{Doc, Op}, fields::Calc, lob::{self, Location, Opts}, *};
use chrono::NaiveDate;

fn d(m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, day).unwrap_or_default() }
const F: &str = "%Y-%m-%d";
fn h(m: u32, day: u32, hour: i64) -> i64 { at(d(m, day)) + hour * 60 }
fn op(doc: &mut Doc, o: Op) { doc.apply(o, F).unwrap_or_else(|e| panic!("{e}")) }

/// A building with three levels (100 m² each) and, per row, a task: (name, location 1–3, duration,
/// predecessors as row numbers with an optional lag, code Trade).
fn building(rows: &[(&str, u32, &str, &str, &str)]) -> Doc {
    let mut doc = Doc::new(Project::new("Building", d(11, 2)));
    op(&mut doc, Op::LocPut { loc: Location { name: "Building A".into(), ..Default::default() } });
    for n in 1..=3 { op(&mut doc, Op::LocPut { loc: Location { name: format!("Level {n}"), parent: 1, qty: 100.0, unit: "m²".into(), ..Default::default() } }) }
    for (k, r) in rows.iter().enumerate() { op(&mut doc, Op::Insert { at: k, name: r.0.into(), ms: false }) }
    let mut vals: Vec<CodeValue> = vec![];
    for r in rows { if !r.4.is_empty() && !vals.iter().any(|v| v.value == r.4) { vals.push(CodeValue { value: r.4.into(), ..Default::default() }) } }
    op(&mut doc, Op::CodeDef { old: None, def: Some(CodeDef { name: "Trade".into(), values: vals, ..Default::default() }) });
    for (k, &(_, loc, dur, preds, trade)) in rows.iter().enumerate() {
        let uid = doc.p.tasks[k].uid;
        op(&mut doc, Op::LocAssign { uids: vec![uid], loc: loc + 1 });
        for (f, v) in [("dur", dur), ("preds", preds), ("code:Trade", trade)] { if !v.is_empty() { op(&mut doc, Op::Set { uid, field: f.into(), value: v.into() }) } }
    }
    doc
}
fn calc(doc: &Doc, today: NaiveDate) -> Calc<'static> { Calc::new(Box::leak(Box::new(doc.p.clone())), F, today) }

/// Framing (2 d a level) and drywall (1 d a level); drywall starts on level 1 a day after framing
/// finishes there, then goes up level by level without waiting for framing:
/// framing 2–3, 4–5, 6–9 Nov; drywall 5, 6, 9 Nov. Drywall is faster, so it catches up on level 3:
/// it starts there on Mon 9 Nov at 08:00 while framing works there until 17:00.
fn catch_up() -> Doc {
    building(&[
        ("Framing L1", 1, "2d", "", "Framing"), ("Framing L2", 2, "2d", "1", "Framing"), ("Framing L3", 3, "2d", "2", "Framing"),
        ("Drywall L1", 1, "1d", "1FS+1d", "Drywall"), ("Drywall L2", 2, "1d", "4", "Drywall"), ("Drywall L3", 3, "1d", "5", "Drywall"),
    ])
}

#[test]
fn flow_lines_through_each_location() {
    let doc = catch_up();
    let l = lob::lob(&calc(&doc, d(11, 2)), &Opts::default());
    assert_eq!((l.level, l.group.as_str(), l.rows.len(), l.lines.len(), l.tasks, l.missing), (2, "code:Trade", 3, 2, 6, 0), "the level most tasks are on; the Trade code groups");
    assert_eq!(l.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Level 1", "Level 2", "Level 3"]);
    assert_eq!(l.rows[2].path, "Building A › Level 3");
    let (fr, dw) = (&l.lines[0], &l.lines[1]);
    assert_eq!((fr.name.as_str(), dw.name.as_str()), ("Framing", "Drywall"), "in the order they start");
    let cells: Vec<(usize, i64, i64)> = fr.cells.iter().map(|c| (c.row, c.start, c.finish)).collect();
    assert_eq!(cells, [(0, h(11, 2, 8), h(11, 3, 17)), (1, h(11, 4, 8), h(11, 5, 17)), (2, h(11, 6, 8), h(11, 9, 17))]);
    assert_eq!(dw.cells.iter().map(|c| c.start).collect::<Vec<_>>(), [h(11, 5, 8), h(11, 6, 8), h(11, 9, 8)]);
    assert!(!l.baseline && fr.cells[0].plan_start == fr.cells[0].start, "no baseline: the plan is the schedule");
}

#[test]
fn a_following_trade_catches_up_at_the_right_level_and_day() {
    let doc = catch_up();
    let l = lob::lob(&calc(&doc, d(11, 2)), &Opts::default());
    assert_eq!(l.warnings.len(), 1, "{:?}", l.warnings);
    let w = &l.warnings[0];
    assert_eq!((w.kind.as_str(), w.line, w.other, w.row, w.at, w.count), ("converge", 1, Some(0), 2, h(11, 9, 8), 1));
    assert_eq!(w.text, "Drywall catches up with Framing at Level 3 on 2026-11-09");
    let (f3, d3) = (doc.p.tasks[2].uid, doc.p.tasks[5].uid);
    assert!(w.uids.contains(&f3) && w.uids.contains(&d3) && w.uids.len() == 2, "it points to both tasks in Level 3");
    // Drywall linked after framing on level 3 too: no catching up (it waits until Tue 10 Nov).
    let mut x = doc;
    let u = x.p.tasks[5].uid;
    op(&mut x, Op::Set { uid: u, field: "preds".into(), value: "5, 3".into() });
    let l = lob::lob(&calc(&x, d(11, 2)), &Opts::default());
    assert!(l.warnings.iter().all(|w| w.kind != "converge"), "{:?}", l.warnings);
    assert_eq!(l.lines[1].cells[2].start, h(11, 10, 8));
}

/// A trade that starts before the one ahead in a location passes it.
#[test]
fn a_trade_that_starts_first_passes() {
    let doc = building(&[("Framing L1", 1, "2d", "", "Framing"), ("Framing L2", 2, "4d", "1", "Framing"), ("Drywall L1", 1, "1d", "1", "Drywall"), ("Drywall L2", 2, "1d", "3", "Drywall")]);
    // Framing L2 4–9 Nov, drywall L1 4 Nov, L2 5 Nov (before framing there has finished: it caught up).
    let l = lob::lob(&calc(&doc, d(11, 2)), &Opts::default());
    assert_eq!(l.warnings.iter().map(|w| (w.kind.as_str(), w.row, w.at)).collect::<Vec<_>>(), [("converge", 1, h(11, 5, 8))]);
    // Drywall on level 2 from Tue 3 Nov (not after level 1): before framing starts there, the lines cross.
    let mut x = doc;
    let u = x.p.tasks[3].uid;
    op(&mut x, Op::Set { uid: u, field: "preds".into(), value: "".into() });
    op(&mut x, Op::Set { uid: u, field: "cdate".into(), value: "2026-11-03".into() });
    let l = lob::lob(&calc(&x, d(11, 2)), &Opts::default());
    let w = l.warnings.iter().find(|w| w.kind == "cross").expect("cross");
    assert_eq!((w.row, w.at, w.value), (1, h(11, 3, 8), 1.0), "drywall in Level 2 on Tue 3 Nov, a working day before framing (Wed 4 Nov)");
    assert!(w.text.starts_with("Drywall passes Framing at Level 2"));
}

/// The buffer between framing and drywall: one working day on level 1 (Wed 4 Nov), none on level 2.
#[test]
fn a_buffer_under_the_minimum() {
    let doc = catch_up();
    let c = calc(&doc, d(11, 2));
    let o = Opts { buffer_days: 1.0, ..Default::default() };
    let b: Vec<_> = lob::lob(&c, &o).warnings.into_iter().filter(|w| w.kind == "buffer").collect();
    assert_eq!(b.iter().map(|w| (w.row, w.at, w.value, w.count)).collect::<Vec<_>>(), [(1, h(11, 6, 8), 0.0, 1)], "level 1 has exactly the minimum; level 2 is under it");
    assert!(b[0].text.starts_with("Buffer between Framing and Drywall under the minimum at Level 2"));
    let o = Opts { buffer_days: 2.0, ..Default::default() };
    let b: Vec<_> = lob::lob(&c, &o).warnings.into_iter().filter(|w| w.kind == "buffer").collect();
    assert_eq!((b[0].row, b[0].count, b[0].value), (0, 2, 1.0), "at two days level 1 is short too: first there, two locations in all");
    // In locations: when drywall reaches level 1 (Thu 5 Nov) framing has started level 2 only, one location ahead.
    let o = Opts { buffer_locs: 2, ..Default::default() };
    let b: Vec<_> = lob::lob(&c, &o).warnings.into_iter().filter(|w| w.kind == "buffer").collect();
    assert_eq!((b[0].row, b[0].value), (0, 1.0));
    assert!(lob::lob(&c, &Opts { buffer_locs: 1, ..Default::default() }).warnings.iter().all(|w| w.kind != "buffer"), "one location ahead meets a minimum of one");
}

/// One trade at a time: on level 3 framing and drywall are both there on Mon 9 Nov (one day).
#[test]
fn one_trade_per_location() {
    let doc = catch_up();
    let c = calc(&doc, d(11, 2));
    assert!(lob::lob(&c, &Opts::default()).warnings.iter().all(|w| w.kind != "shared"), "only when asked");
    let l = lob::lob(&c, &Opts { one_trade: true, ..Default::default() });
    let s: Vec<_> = l.warnings.iter().filter(|w| w.kind == "shared").collect();
    assert_eq!(s.iter().map(|w| (w.row, w.at, w.value, w.count)).collect::<Vec<_>>(), [(2, h(11, 9, 8), 1.0, 1)]);
    assert_eq!(s[0].text, "Framing and Drywall both in Level 3 from 2026-11-09");
}

/// Painting level 1 on Mon 9 Nov and level 2 from Mon 23 Nov (held by a constraint): the crew leaves
/// for nine working days (10–20 Nov). A gap of up to 10 days is allowed.
#[test]
fn discontinuous_work() {
    let mut doc = building(&[("Paint L1", 1, "1d", "", "Paint"), ("Paint L2", 2, "1d", "1", "Paint")]);
    let (a, b) = (doc.p.tasks[0].uid, doc.p.tasks[1].uid);
    op(&mut doc, Op::Set { uid: a, field: "cdate".into(), value: "2026-11-09".into() });
    op(&mut doc, Op::Set { uid: b, field: "cdate".into(), value: "2026-11-23".into() });
    let c = calc(&doc, d(11, 2));
    let g: Vec<_> = lob::lob(&c, &Opts::default()).warnings.into_iter().filter(|w| w.kind == "gap").collect();
    assert_eq!(g.iter().map(|w| (w.line, w.row, w.at, w.value)).collect::<Vec<_>>(), [(0, 1, h(11, 23, 8), 9.0)]);
    assert_eq!(g[0].text, "Paint leaves after Level 1 and comes back at Level 2 9 working days later");
    assert!(g[0].uids == vec![b]);
    assert!(lob::lob(&c, &Opts { gap_days: 10.0, ..Default::default() }).warnings.is_empty());
    assert!(lob::lob(&c, &Opts { gap_days: 0.0, ..Default::default() }).warnings.is_empty(), "0: not checked");
}

/// Framing does 300 m² in six working days (Mon 2 to Mon 9 Nov): 50 m² a day planned. At the status
/// date (Wed 4 Nov) level 1 is done and level 2 half done: 150 m² in three working days, 50 a day.
/// Drywall: 300 m² in three days, 100 a day; not started. Without quantities the rate is in locations.
#[test]
fn production_rates() {
    let mut doc = catch_up();
    let (a, b) = (doc.p.tasks[0].uid, doc.p.tasks[1].uid);
    op(&mut doc, Op::Set { uid: a, field: "pct".into(), value: "100".into() });
    op(&mut doc, Op::Set { uid: b, field: "pct".into(), value: "50".into() });
    op(&mut doc, Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-11-04") });
    let l = lob::lob(&calc(&doc, d(11, 4)), &Opts::default());
    let (fr, dw) = (&l.lines[0], &l.lines[1]);
    assert_eq!((fr.total, fr.unit.as_str(), fr.rate_plan, fr.rate_now, fr.rate_actual), (300.0, "m²", Some(50.0), Some(50.0), Some(50.0)));
    assert_eq!((dw.rate_plan, dw.rate_actual), (Some(100.0), None));
    assert!(fr.cells[0].done && fr.cells[1].started && !fr.cells[1].done && fr.cells[1].pct == 50.0);
    let mut x = doc;
    op(&mut x, Op::LocPut { loc: Location { id: 3, name: "Level 2".into(), qty: 0.0, ..Default::default() } });
    let l = lob::lob(&calc(&x, d(11, 4)), &Opts::default());
    assert_eq!((l.lines[0].total, l.lines[0].unit.as_str(), l.lines[0].rate_plan), (3.0, "locations", Some(0.5)), "a level without a quantity: locations a day");
}

/// What if drywall works at half its rate (50 m² a day): each level takes two days, one after the other
/// (5–6, 9–10, 11–12 Nov): finish Thu 12 Nov, three working days later. At twice its rate it reaches
/// level 2 at noon on Thu 5 Nov, while framing is still there.
#[test]
fn what_if_the_rate_changes() {
    let doc = catch_up();
    let c = calc(&doc, d(11, 2));
    let w = lob::whatif(&c, &Opts::default(), "Drywall", 50.0).unwrap();
    assert_eq!((w.rate_now, w.finish_now, w.finish, w.days), (Some(100.0), h(11, 9, 17), h(11, 12, 17), 3.0));
    assert_eq!(w.cells.iter().map(|x| (x.1, x.2)).collect::<Vec<_>>(), [(h(11, 5, 8), h(11, 6, 17)), (h(11, 9, 8), h(11, 10, 17)), (h(11, 11, 8), h(11, 12, 17))]);
    assert_eq!(w.catches_up, None);
    let w = lob::whatif(&c, &Opts::default(), "Drywall", 200.0).unwrap();
    assert_eq!(w.catches_up, Some((1, h(11, 5, 13))));
    assert!(w.text.contains("catches up with Framing at Level 2"), "{}", w.text);
    assert!(lob::whatif(&c, &Opts::default(), "Drywall", 0.0).is_err() && lob::whatif(&c, &Opts::default(), "Roofing", 1.0).is_err());
    assert_eq!(doc.p, c.p.clone(), "read only");
}

/// Plans that already code their floors: the code's values become locations, tasks are placed.
#[test]
fn use_code_as_locations() {
    let mut doc = Doc::new(Project::new("Coded", d(11, 2)));
    op(&mut doc, Op::CodeDef { old: None, def: Some(CodeDef { name: "Floor".into(), values: ["F1", "F2"].iter().map(|v| CodeValue { value: v.to_string(), ..Default::default() }).collect(), ..Default::default() }) });
    for (k, (name, floor)) in [("Slab F1", "F1"), ("Slab F2", "F2"), ("Walls F1", "F1"), ("Roof", "")].iter().enumerate() {
        op(&mut doc, Op::Insert { at: k, name: name.to_string(), ms: false });
        let u = doc.p.tasks[k].uid;
        if !floor.is_empty() { op(&mut doc, Op::Set { uid: u, field: "code:Floor".into(), value: floor.to_string() }) }
    }
    op(&mut doc, Op::LocFromCode { code: "floor".into(), parent: 0 });
    let l = &doc.p.locations.list;
    assert_eq!(l.iter().map(|x| (x.id, x.name.as_str(), x.parent)).collect::<Vec<_>>(), [(1, "F1", 0), (2, "F2", 0)]);
    assert_eq!(doc.p.tasks.iter().map(|t| t.location).collect::<Vec<_>>(), [1, 2, 1, 0]);
    // Again: nothing added twice.
    op(&mut doc, Op::LocFromCode { code: "Floor".into(), parent: 0 });
    assert_eq!(doc.p.locations.list.len(), 2);
    let c = calc(&doc, d(11, 2));
    assert_eq!(c.text(0, "location"), "F1");
    let v = lob::lob(&c, &Opts::default());
    assert_eq!((v.rows.len(), v.missing, v.group.as_str()), (2, 1, "wbs"), "Roof has no location; top-level tasks have no WBS group");
    assert!(doc.apply(Op::LocFromCode { code: "Zone".into(), parent: 0 }, F).is_err());
}

/// Add, rename, move and delete locations, set one by its path in the task sheet; all one undo step each.
#[test]
fn location_operations_and_undo() {
    let mut doc = building(&[("Framing L1", 1, "2d", "", "")]);
    let before = doc.p.clone();
    op(&mut doc, Op::LocPut { loc: Location { id: 2, name: "Ground floor".into(), qty: 80.0, unit: "m²".into(), ..Default::default() } });
    assert_eq!((doc.p.locations.list[1].name.as_str(), doc.p.locations.list[1].parent), ("Ground floor", 1), "a rename keeps its place");
    // Level 3 to the top, then before Building A.
    op(&mut doc, Op::LocMove { id: 4, parent: 0, before: Some(1) });
    let t = lob::tree(&doc.p.locations.list);
    assert_eq!(t.order.iter().map(|&k| doc.p.locations.list[k].id).collect::<Vec<_>>(), [4, 1, 2, 3]);
    assert!(doc.apply(Op::LocMove { id: 1, parent: 2, before: None }, F).is_err(), "not under its own child");
    let u = doc.p.tasks[0].uid;
    op(&mut doc, Op::Set { uid: u, field: "location".into(), value: "Building A > Level 2".into() });
    assert_eq!(doc.p.tasks[0].location, 3);
    assert!(doc.apply(Op::Set { uid: u, field: "location".into(), value: "Level 9".into() }, F).is_err());
    op(&mut doc, Op::LocDelete { ids: vec![1] });
    assert_eq!((doc.p.locations.list.len(), doc.p.tasks[0].location), (1, 0), "Building A with its levels; the task loses its location");
    for _ in 0..4 { doc.undo() }
    assert!(doc.p == before, "four undo steps give the plan back");
    // The .dplan keeps it all.
    let back = Project::from_json(&serde_json::to_string(&before).unwrap()).unwrap();
    assert_eq!(back.locations, before.locations);
    assert_eq!(back.tasks[0].location, 2);
}

/// The time-location view: a task without a chainage takes its location's; plans without locations
/// draw as before.
#[test]
fn the_chainage_view_uses_location_chainages() {
    let mut doc = building(&[("Trench", 1, "5d", "", ""), ("Crossing", 2, "2d", "", ""), ("Test", 3, "1d", "", "")]);
    let before = linear::linear(&calc(&doc, d(11, 2)));
    assert_eq!((before.items.len(), before.missing), (0, 3), "no chainages anywhere: as before");
    op(&mut doc, Op::LocPut { loc: Location { id: 1, name: "Building A".into(), from: Some(0.0), to: Some(10.0), ..Default::default() } });
    let u = doc.p.tasks[1].uid;
    op(&mut doc, Op::Set { uid: u, field: "locfrom".into(), value: "4".into() });
    let l = linear::linear(&calc(&doc, d(11, 2)));
    assert_eq!(l.items.iter().map(|x| (x.name.as_str(), x.from, x.to)).collect::<Vec<_>>(), [("Trench", 0.0, 10.0), ("Crossing", 4.0, 4.0), ("Test", 0.0, 10.0)], "the level's parent gives its chainage; a task's own wins");
}

/// A big breakdown: 350 zones under 35 levels. Automatic draws the levels (the zones are more than 300);
/// asked for the zones, the first 300 are drawn and the rest counted.
#[test]
fn at_most_300_locations_are_drawn() {
    let mut p = Project::new("Big", d(11, 2));
    for lv in 0..35 { let l = lob::put(&mut p, Location { name: format!("L{lv}"), ..Default::default() }).unwrap(); for z in 0..10 { lob::put(&mut p, Location { name: format!("Z{z}"), parent: l, ..Default::default() }).unwrap(); } }
    for k in 0..350u32 { let mut t = p.new_task(&format!("T{k}"), 0, 480); t.location = 2 + k + k / 10; t.res = vec![]; p.tasks.push(t) }
    let mut top = p.new_task("Works", 0, 0); top.level = 0; p.tasks.insert(0, top);
    for t in p.tasks.iter_mut().skip(1) { t.level = 1 }
    p.normalize();
    let c = Calc::new(&p, F, d(11, 2));
    let l = lob::lob(&c, &Opts::default());
    assert_eq!((l.level, l.rows.len(), l.hidden_rows, l.tasks), (1, 35, 0, 350));
    let l = lob::lob(&c, &Opts { level: 2, ..Default::default() });
    assert_eq!((l.level, l.rows.len(), l.hidden_rows, l.tasks), (2, 300, 50, 300));
}

/// The sheets read the breakdown as the Locations table: one row per location, with its tasks.
#[test]
fn the_locations_table_in_sheets() {
    let mut doc = catch_up();
    doc.p.sheets.push(SheetData { name: "LOB".into(), cells: [("A1", "=ROWS(Locations[Location])"), ("A2", "=INDEX(Locations[Path],3)"), ("A3", "=SUM(Locations[Tasks])"), ("A4", "=INDEX(Locations[Level],4)")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), ..Default::default() });
    let c = calc(&doc, d(11, 2));
    let v = crate::sheet::sheet_view(&c, 0).unwrap();
    let cell = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
    assert_eq!((cell("A1"), cell("A2"), cell("A3"), cell("A4")), ("4".into(), "Building A › Level 2".into(), "12".into(), "2".into()), "Building A counts its levels' six tasks too");
}

/// The report pack's Line of balance: the chart as a picture (a line per trade, the warning marked), then the warnings.
#[test]
fn the_report_pack_item() {
    let doc = catch_up();
    let c = calc(&doc, d(11, 2));
    let k = crate::pack::Pack { name: "LOB".into(), items: vec![crate::pack::Item { kind: "lob".into(), ..Default::default() }], ..Default::default() };
    let deck = crate::pack::build(&c, &k);
    let s: Vec<&crate::pack::Slide> = deck.slides.iter().filter(|s| s.kind == "lob").collect();
    assert_eq!(s.len(), 2, "the chart, then the warnings");
    let crate::pack::Block::Picture(pic) = &s[0].blocks[0] else { panic!("a picture") };
    assert!(pic.svg.contains("Framing") && pic.svg.contains("Level 3") && pic.svg.matches("<polyline").count() >= 2, "a line per trade, the levels named");
    let crate::pack::Block::Table(t) = &s[1].blocks[0] else { panic!("a table") };
    assert_eq!((t.rows.len(), t.rows[0][0].as_str(), t.rows[0][1].as_str()), (1, "Catches up", "Level 3"));
}
