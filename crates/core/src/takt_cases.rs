//! Checked cases for takt planning (0.14.16): a train of three trades through four zones, worked out
//! by hand on the standard calendar from Monday 2 November 2026 with a takt of one working week.
use crate::{cal::at, doc::{Doc, Op}, fields::Calc, lob::Location, takt::{self, Train, Wagon}, *};
use chrono::NaiveDate;

fn d(m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, day).unwrap_or_default() }
const F: &str = "%Y-%m-%d";
fn h(m: u32, day: u32, hour: i64) -> i64 { at(d(m, day)) + hour * 60 }
fn op(doc: &mut Doc, o: Op) { doc.apply(o, F).unwrap_or_else(|e| panic!("{e}")) }

/// A floor with four zones (locations 2–5) and a task before the train; the train: Formwork (buffer one
/// takt after it), Rebar, Concrete (crew 6 of the Concrete gang), each one takt of five working days.
fn setup() -> (Doc, Train) {
    let mut doc = Doc::new(Project::new("Tower", d(11, 2)));
    op(&mut doc, Op::Insert { at: 0, name: "Site set-up".into(), ms: false });
    op(&mut doc, Op::LocPut { loc: Location { name: "Level 1".into(), ..Default::default() } });
    for z in 1..=4 { op(&mut doc, Op::LocPut { loc: Location { name: format!("Zone {z}"), parent: 1, ..Default::default() } }) }
    let w = |name: &str, buffer, res: &str, crew| Wagon { name: name.into(), takts: 1, buffer, res: res.into(), crew, ..Default::default() };
    let t = Train { name: "Level 1 frame".into(), zones: vec![2, 3, 4, 5], takt: 5.0, start: Some(d(11, 2)), wagons: vec![w("Formwork", 1, "", 1.0), w("Rebar", 0, "", 1.0), w("Concrete", 0, "Concrete gang", 6.0)], ..Default::default() };
    (doc, t)
}
fn task<'a>(p: &'a Project, name: &str) -> &'a Task { p.tasks.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("no task {name}")) }
fn dates(doc: &Doc, name: &str) -> (i64, i64) { let c = Calc::new(&doc.p, F, d(11, 2)); let i = doc.p.idx(task(&doc.p, name).uid).unwrap(); (c.s.es[i], c.s.ef[i]) }

/// Where each trade works, in takts: Formwork 0,1,2,3; Rebar after Formwork and its buffer takt: 2,3,4,5;
/// Concrete right after Rebar: 3,4,5,6. Seven takts in all; a buffer cell after Formwork in each zone.
#[test]
fn the_takt_grid() {
    let (doc, t) = setup();
    let g = takt::grid(&doc.p, &t).unwrap();
    assert_eq!((g.periods, g.tasks, g.links, g.takt_min), (7, 16, 17, 2400));
    assert_eq!(g.cells[0], [0, -2, 1, 2, -1, -1, -1]);
    assert_eq!(g.cells[3], [-1, -1, -1, 0, -2, 1, 2]);
    assert_eq!((g.starts[0], g.starts[6], g.finish), (h(11, 2, 8), h(12, 14, 8), h(12, 18, 17)));
    assert!(takt::grid(&doc.p, &Train { zones: vec![], ..t.clone() }).is_err() && takt::grid(&doc.p, &Train { takt: 0.0, ..t.clone() }).is_err());
    assert!(takt::grid(&doc.p, &Train { zones: vec![2, 9], ..t }).is_err(), "a zone that is not a location");
}

/// 12 tasks, one per trade and zone, under a summary for the train and one per trade; 17 links; the
/// dates as the grid says: Formwork Zone 1 the week of 2 Nov, Rebar Zone 1 the week of 16 Nov (a
/// takt of buffer), Concrete Zone 4 the week of 14 Dec, the train finishing on Fri 18 Dec.
#[test]
fn generating_a_train() {
    let (mut doc, t) = setup();
    let n0 = doc.undo_steps();
    op(&mut doc, Op::Takt { train: t, delete: false });
    assert_eq!(doc.undo_steps(), n0 + 1, "one undo step");
    let p = &doc.p;
    assert_eq!(p.tasks.len(), 17);
    assert_eq!(p.tasks.iter().map(|x| (x.name.as_str(), x.level)).take(4).collect::<Vec<_>>(), [("Site set-up", 0), ("Level 1 frame", 0), ("Formwork", 1), ("Formwork – Zone 1", 2)]);
    let leaves: Vec<&Task> = p.tasks.iter().filter(|x| x.takt.is_some_and(|k| k.2 != 0)).collect();
    assert_eq!(leaves.len(), 12);
    assert_eq!(leaves.iter().map(|x| x.preds.len()).sum::<usize>(), 17);
    let r2 = task(p, "Rebar – Zone 2");
    let (f2, r1) = (task(p, "Rebar – Zone 1").uid, task(p, "Formwork – Zone 2").uid);
    assert_eq!(r2.preds.iter().map(|l| (l.pred, l.lag)).collect::<Vec<_>>(), [(f2, 0), (r1, 2400)], "after itself in zone 1, and after Formwork in zone 2 with a takt of buffer");
    assert_eq!((r2.location, r2.codes.get("Trade").map(String::as_str), r2.dur), (3, Some("Rebar"), 2400));
    let c4 = task(p, "Concrete – Zone 4");
    let gang = p.resources.iter().find(|r| r.name == "Concrete gang").unwrap().uid;
    assert_eq!((c4.res.len(), c4.res[0].res, c4.res[0].units), (1, gang, 6.0));
    assert!(p.codes.iter().any(|c| c.name == "Trade" && c.values.len() == 3));
    assert_eq!(dates(&doc, "Formwork – Zone 1"), (h(11, 2, 8), h(11, 6, 17)));
    assert_eq!(dates(&doc, "Rebar – Zone 1"), (h(11, 16, 8), h(11, 20, 17)));
    assert_eq!(dates(&doc, "Concrete – Zone 1"), (h(11, 23, 8), h(11, 27, 17)));
    assert_eq!(dates(&doc, "Concrete – Zone 4"), (h(12, 14, 8), h(12, 18, 17)));
    assert_eq!(dates(&doc, "Level 1 frame"), (h(11, 2, 8), h(12, 18, 17)));
    // The line of balance of the train: three lines, no trade catching up (the links keep them apart).
    let c = Calc::new(&doc.p, F, d(11, 2));
    let l = lob::lob(&c, &doc.p.locations.opts);
    assert_eq!((l.group.as_str(), l.lines.len(), l.rows.len()), ("code:Trade", 3, 4));
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    doc.undo();
    assert_eq!((doc.p.tasks.len(), doc.p.locations.trains.len()), (1, 0));
}

/// Generating again updates the same tasks: Concrete takes two takts, Zone 4 leaves the train, a fourth
/// trade joins. Formwork in Zone 1 is half done and keeps its actuals; Concrete in Zone 4 has started,
/// so it stays (under the train); the other two Zone 4 tasks go.
#[test]
fn regenerating_updates_without_duplicates_and_keeps_actuals() {
    let (mut doc, mut t) = setup();
    op(&mut doc, Op::Takt { train: t.clone(), delete: false });
    t = doc.p.locations.trains[0].clone();
    assert!(t.id == 1 && t.wagons.iter().map(|w| w.id).collect::<Vec<_>>() == [1, 2, 3], "ids given");
    let f1 = task(&doc.p, "Formwork – Zone 1").uid;
    op(&mut doc, Op::Set { uid: f1, field: "pct".into(), value: "50".into() });
    let c4 = task(&doc.p, "Concrete – Zone 4").uid;
    op(&mut doc, Op::Set { uid: c4, field: "astart".into(), value: "2026-12-14".into() });
    let uids: Vec<u32> = doc.p.tasks.iter().map(|x| x.uid).collect();
    let before = task(&doc.p, "Formwork – Zone 1").clone();
    t.wagons[2].takts = 2;
    t.zones.pop();
    t.wagons.push(Wagon { name: "Strip".into(), ..Default::default() });
    let mut q = doc.p.clone();
    let done = takt::generate(&mut q, t.clone()).unwrap();
    assert_eq!((done.added, done.updated, done.removed, done.kept), (4, 13, 2, 1), "Strip and its three zones added; Formwork and Rebar in Zone 4 removed; Concrete in Zone 4 kept");
    op(&mut doc, Op::Takt { train: t.clone(), delete: false });
    let p = &doc.p;
    assert_eq!(p.tasks.len(), 17 + 4 - 2);
    let f = task(p, "Formwork – Zone 1");
    assert_eq!((f.uid, f.pct, f.act_start, f.dur), (before.uid, 50.0, before.act_start, before.dur), "the same task, its actuals kept");
    assert!(uids.iter().filter(|u| p.idx(**u).is_some()).count() == uids.len() - 2);
    assert_eq!(task(p, "Concrete – Zone 2").dur, 4800);
    let kept = task(p, "Concrete – Zone 4");
    assert_eq!((kept.uid, kept.level, kept.act_start), (c4, 1, Some(d(12, 14))));
    assert!(p.tasks.iter().all(|x| x.preds.iter().all(|l| p.idx(l.pred).is_some())), "no link to a removed task");
    // Once more with nothing changed: nothing added or removed.
    let mut q = doc.p.clone();
    let again = takt::generate(&mut q, doc.p.locations.trains[0].clone()).unwrap();
    assert_eq!((again.added, again.removed, q.tasks.len()), (0, 0, doc.p.tasks.len()));
    // Removing the train leaves its tasks as ordinary ones.
    op(&mut doc, Op::Takt { train: Train { id: 1, ..Default::default() }, delete: true });
    assert!(doc.p.locations.trains.is_empty() && doc.p.tasks.iter().all(|x| x.takt.is_none()) && doc.p.tasks.len() == 19);
}

/// The train starts where the plan puts it: after a task it is linked to (the link is kept when regenerated).
#[test]
fn outside_links_are_kept() {
    let (mut doc, mut t) = setup();
    t.start = None;
    op(&mut doc, Op::Takt { train: t, delete: false });
    let (s0, f1) = (doc.p.tasks[0].uid, task(&doc.p, "Formwork – Zone 1").uid);
    op(&mut doc, Op::Set { uid: f1, field: "preds".into(), value: "1".into() });
    let t = doc.p.locations.trains[0].clone();
    op(&mut doc, Op::Takt { train: t, delete: false });
    let f = task(&doc.p, "Formwork – Zone 1");
    assert_eq!(f.preds.iter().map(|l| l.pred).collect::<Vec<_>>(), [s0]);
    assert_eq!(dates(&doc, "Formwork – Zone 1").0, h(11, 3, 8), "after Site set-up (Mon 2 Nov)");
}
