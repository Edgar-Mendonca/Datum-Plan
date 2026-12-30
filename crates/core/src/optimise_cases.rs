//! Checked cases for resource optimisation (0.14.15): hand-worked plans whose shortest finish is known,
//! capacity, calendars, links and progress kept, the same answer every time, apply and undo.
use crate::{doc::{set, Doc, Op}, optimise::{optimise, Objective, Outcome, Settings}, sched::schedule, *};
use chrono::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, day).unwrap_or_default() }
const F: &str = "%d-%b-%y";

/// Rows "duration | predecessors | field=value; …", as the other cases write them.
fn build(rows: &[&str], tweak: impl FnOnce(&mut Project)) -> Project {
    let mut p = Project::new("Case", d(2026, 11, 2));
    for i in 0..rows.len() { let t = p.new_task(&format!("T{}", i + 1), 0, 0); p.tasks.push(t) }
    for (i, r) in rows.iter().enumerate() {
        let mut parts = r.split('|').map(str::trim);
        let (dur, preds, extra) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        set(&mut p, i, "dur", dur, F).unwrap_or_else(|e| panic!("row {}: {e}", i + 1));
        set(&mut p, i, "preds", preds, F).unwrap_or_else(|e| panic!("row {}: {e}", i + 1));
        for kv in extra.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            set(&mut p, i, k.trim(), v.trim(), F).unwrap_or_else(|e| panic!("row {} {k}: {e}", i + 1));
        }
    }
    tweak(&mut p);
    p.normalize();
    p
}

fn run(p: &Project, st: Settings) -> Outcome { optimise(p, &[], &Settings { iterations: 40, ..st }).unwrap_or_else(|e| panic!("{e}")) }
fn opt<'a>(o: &'a Outcome, key: &str) -> &'a optimise::Choice { o.options.iter().find(|c| c.key == key).unwrap_or_else(|| panic!("no option {key}")) }

/// The plan with an option written, and its work day by day: no resource over capacity on a day
/// where more than one task shares it.
fn assert_within(p: &Project, o: &Outcome) {
    for c in &o.options {
        let mut q = p.clone();
        optimise::apply(&mut q, &[], &c.delays);
        let s = schedule(&q).unwrap();
        let l = load::compute(&q, &s);
        for (&(k, day), &m) in &l.daily {
            let cap = crate::level::cap(&q, &s, day, k);
            let who = l.assign_daily.keys().filter(|x| x.0 == k && x.2 == day).count();
            assert!(m <= cap + 0.5 || who < 2, "{}: {} has {m} min on day {day} (capacity {cap})", c.key, q.resources[k].name);
        }
        assert_eq!(c.over_days, 0, "{}", c.key);
    }
}

// A (5d) and B (2d) share one person; C (5d) follows B. In ID order A goes first and the plan takes
// 12 days; by float B goes first (A has 2 days of float, B none) and the plan stays at 7 days.
#[test]
fn float_order_beats_id_order() {
    let p = build(&["5d | | res=R", "2d | | res=R", "5d | 2"], |p| p.opts.level_order = LevelOrder::IdOnly);
    let o = run(&p, Settings::default());
    let (f, l) = (opt(&o, "finish"), opt(&o, "levelling"));
    assert_eq!((l.days, f.days), (5.0, 0.0), "today's levelling (ID order) loses 5 days; the search none");
    assert!(!l.estimated && !f.repaired);
    assert_eq!(o.pick, 0);
    // Written as delays: A waits 2 days, B and C keep their dates.
    let mut q = p.clone();
    optimise::apply(&mut q, &[], &f.delays);
    assert_eq!(q.tasks.iter().map(|t| t.level_delay / 480).collect::<Vec<_>>(), vec![2, 0, 0]);
    assert_eq!(schedule(&q).unwrap().finish, schedule(&p).unwrap().finish);
    assert_within(&p, &o);
    // What holds the finish: A waited for R, busy on B.
    let h = o.holds.iter().find(|h| h.by == "resource").expect("a resource step");
    assert_eq!((h.name.as_str(), h.resource.as_str(), h.after.as_str()), ("T1", "R", "T2"));
}

/// A seeded plan: chains of work on three people with lags, two calendars and a split task.
fn mixed(seed: u64) -> Project {
    let mut x = seed;
    let mut r = |n: u64| { x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (x >> 33) % n };
    let rows: Vec<String> = (0..30).map(|i| {
        let pred = if i > 3 && r(3) > 0 { format!("{}FS+{}d", 1 + r(i as u64), r(2)) } else { String::new() };
        let who = ["Ann", "Bo", "Cy"][r(3) as usize];
        format!("{}d | {pred} | res={who}", 1 + r(4))
    }).collect();
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    build(&refs, |p| {
        let mut c = p.calendars[0].clone();
        c.name = "Four".into();
        c.week[4].clear();
        p.calendars.push(c);
        for i in (0..30).filter(|i| i % 9 == 4) { p.tasks[i].cal = Some("Four".into()) }
        p.tasks[7].splits = vec![(480, 960)];
        p.tasks[7].dur = p.tasks[7].dur.max(960);
    })
}

// On seeded plans with links and lags, two calendars and a split task, no option leaves anyone over
// capacity, the placement agrees with the real schedule (no repair needed), and the search is never
// worse than today's levelling.
#[test]
fn capacity_calendars_and_links_hold() {
    for seed in 1..6 {
        let p = mixed(seed);
        let o = run(&p, Settings::default());
        assert!(!o.nothing, "seed {seed}");
        assert_within(&p, &o);
        let (f, l) = (opt(&o, "finish"), opt(&o, "levelling"));
        assert!(f.finish <= l.finish, "seed {seed}: {} > {}", f.finish, l.finish);
        assert!(!f.repaired, "seed {seed}: the placement and the schedule agree");
        // Delays only add: every link still holds in the plan as written.
        let mut q = p.clone();
        optimise::apply(&mut q, &[], &f.delays);
        let s = schedule(&q).unwrap();
        for e in &s.edges { if e.kind == LinkType::FS { assert!(s.es[e.s] >= s.ef[e.p], "seed {seed}: link {} -> {}", e.p + 1, e.s + 1) } }
        // A task on the four-day week never starts on its Friday.
        for i in (0..30).filter(|i| i % 9 == 4) { assert_ne!(cal::date_of(s.es[i]).format("%a").to_string(), "Fri", "seed {seed} task {}", i + 1) }
    }
}

// Started and finished work never moves; the others are placed around it.
#[test]
fn started_tasks_keep_their_dates() {
    let p = build(&["4d | | res=R; astart=2-Nov-26; pct=50", "3d | | res=R", "2d | | res=R; astart=2-Nov-26; pct=100"], |p| p.status = Some(d(2026, 11, 3)));
    let before = schedule(&p).unwrap();
    let o = run(&p, Settings::default());
    for c in &o.options {
        let mut q = p.clone();
        optimise::apply(&mut q, &[], &c.delays);
        let s = schedule(&q).unwrap();
        assert_eq!((s.es[0], s.ef[0], s.es[2], s.ef[2]), (before.es[0], before.ef[0], before.es[2], before.ef[2]), "{}", c.key);
        assert!(c.delays.iter().all(|x| x.0 == p.tasks[1].uid), "only the unstarted task takes a delay");
    }
    assert!(opt(&o, "finish").delays[0].1 > 0, "it waits for the started task");
    assert_eq!(opt(&o, "levelling").over_days, 0, "Level All also moves it past the started work");
}

// The same plan and settings give the same answer, the clock aside.
#[test]
fn the_answer_is_the_same_every_time() {
    let p = mixed(3);
    let mut a = run(&p, Settings { seed: 7, ..Default::default() });
    let mut b = run(&p, Settings { seed: 7, ..Default::default() });
    (a.ms, b.ms, a.search_ms, b.search_ms) = (0, 0, 0, 0);
    assert_eq!(a, b);
    assert!(!a.budget_hit && a.candidates == 40);
}

// Six two-day jobs for a crew of three: all at once takes 4 days with three people; held to two people
// 6 days; to one, 12.
fn crew() -> Project { build(&["2d | | res=Crew"; 6], |p| { p.resources[0].max = 3.0 }) }

// The objective picks the option: the shortest finish, the lowest peak, or the balance of the two.
#[test]
fn the_objective_changes_the_pick() {
    let p = crew();
    let f = run(&p, Settings::default());
    assert_eq!((f.options[f.pick].key.as_str(), f.options[f.pick].days, f.options[f.pick].peak), ("finish", 2.0, 3.0));
    let pk = run(&p, Settings { objective: Objective::Peak, ..Default::default() });
    assert_eq!((pk.options[pk.pick].key.as_str(), pk.options[pk.pick].days, pk.options[pk.pick].peak), ("peak", 10.0, 1.0));
    let b = run(&p, Settings { objective: Objective::Balanced, ..Default::default() });
    assert_eq!((b.options[b.pick].key.as_str(), b.options[b.pick].days, b.options[b.pick].peak), ("balanced", 4.0, 2.0));
    assert!(f.points.iter().filter(|x| x.front).count() >= 3, "the trade-off has its front: {:?}", f.points);
    assert_within(&p, &pk);
}

// A finish limit: the lowest peak that still finishes by it; a limit nothing meets says so.
#[test]
fn the_finish_limit_bounds_the_peak() {
    let p = crew();
    let o = run(&p, Settings { objective: Objective::Peak, finish_by: Some(d(2026, 11, 10)), ..Default::default() });
    let c = &o.options[o.pick];
    assert_eq!((c.days, c.peak), (4.0, 2.0), "six days with two people finishes by 10 Nov");
    assert!(!o.limit_missed);
    let o = run(&p, Settings { objective: Objective::Peak, finish_by: Some(d(2026, 11, 3)), ..Default::default() });
    assert!(o.limit_missed && o.options[o.pick].peak == 1.0);
}

// One more person in the crew that holds the finish: 12 days on one, 6 on two.
#[test]
fn one_more_unit_says_what_it_gains() {
    let p = build(&["2d | | res=Crew"; 6], |_| {});
    let o = run(&p, Settings::default());
    assert_eq!(opt(&o, "finish").days, 10.0);
    assert_eq!(o.more.len(), 1);
    assert_eq!((o.more[0].name.as_str(), o.more[0].days), ("Crew", 6.0));
    assert!(o.holds.iter().filter(|h| h.by == "resource").all(|h| h.resource == "Crew"));
    // Two crews, only one of them busy: the chain names the busy one.
    let p = build(&["3d | | res=Fitters", "3d | | res=Fitters", "1d | | res=Painters", "2d | 1,2 | res=Painters"], |_| {});
    let o = run(&p, Settings::default());
    assert!(o.holds.iter().any(|h| h.by == "resource" && h.resource == "Fitters") && !o.holds.iter().any(|h| h.resource == "Painters"), "{:?}", o.holds);
}

// Applied through the document: one undo step, the settings kept in the plan, cleared like levelling.
#[test]
fn apply_then_undo() {
    let p = build(&["5d | | res=R", "2d | | res=R", "5d | 2"], |p| p.opts.level_order = LevelOrder::IdOnly);
    let mut doc = Doc::new(p.clone());
    let st = Settings { iterations: 20, ..Default::default() };
    doc.apply(Op::Optimise { uids: vec![], option: "finish".into(), settings: Some(st.clone()), delays: vec![] }, F).unwrap();
    assert_eq!(doc.p.optimise, Some(st));
    assert_eq!(doc.p.tasks[0].level_delay, 960);
    assert_eq!(schedule(&doc.p).unwrap().finish, schedule(&p).unwrap().finish);
    doc.undo();
    assert_eq!(doc.p.tasks, p.tasks);
    assert_eq!(doc.p.optimise, None);
    // The window sends the delays it was shown.
    let o = run(&p, Settings::default());
    doc.apply(Op::Optimise { uids: vec![], option: "finish".into(), settings: None, delays: opt(&o, "finish").delays.clone() }, F).unwrap();
    assert_eq!(doc.p.tasks[0].level_delay, 960);
    doc.apply(Op::Level { uids: vec![], clear: true }, F).unwrap();
    assert!(doc.p.tasks.iter().all(|t| t.level_delay == 0));
    assert!(doc.apply(Op::Optimise { uids: vec![], option: "fastest".into(), settings: None, delays: vec![] }, F).is_err());
    assert!(doc.apply(Op::Optimise { uids: vec![], option: String::new(), settings: Some(Settings { budget_ms: 5, ..Default::default() }), delays: vec![] }, F).is_err());
}

// Selected tasks only: the others keep their delays and their dates follow the links.
#[test]
fn a_selection_moves_only_its_tasks() {
    let p = build(&["5d | | res=R", "2d | | res=R", "5d | 2", "1d | | res=R; priority=1000"], |p| p.opts.level_order = LevelOrder::IdOnly);
    let o = optimise(&p, &[p.tasks[0].uid, p.tasks[1].uid], &Settings { iterations: 20, ..Default::default() }).unwrap();
    for c in &o.options { assert!(c.delays.iter().all(|x| x.0 == p.tasks[0].uid || x.0 == p.tasks[1].uid), "{}", c.key) }
    // Priority 1000 is never levelled, by Level All either.
    let mut q = p.clone();
    level::level(&mut q, &[]).unwrap();
    assert_eq!(q.tasks[3].level_delay, 0);
}

// Nobody over capacity: nothing to do, and the options write no delay.
#[test]
fn nothing_to_optimise() {
    let p = build(&["2d | | res=A", "3d | | res=B"], |_| {});
    let o = run(&p, Settings::default());
    assert!(o.nothing && o.options.iter().all(|c| c.delays.is_empty()));
}
