//! Regressions from the independent audit of 0.14.7/0.14.8: each test failed before 0.14.9.
use chrono::NaiveDate;
use datum_core::{cal::{at, date_of, WorkCal}, doc::{Doc, Op}, fields::Calc, *};

fn d(n: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, 11, n).unwrap() }
fn plan(name: &str) -> Project { Project::new(name, d(2)) }
fn task(p: &mut Project, name: &str, level: u8, dur: i64) -> u32 { let t = p.new_task(name, level, dur); let uid = t.uid; p.tasks.push(t); uid }
fn assign(p: &mut Project, i: usize, group: &str) {
    p.resources.push(Resource { uid: 1, name: "Engineer".into(), group: group.into(), max: 1., ..Default::default() });
    p.tasks[i].res.push(Assign { res: 1, units: 1., ..Default::default() });
}
fn night() -> Calendar { let mut c = Calendar::standard("Night"); for x in &mut c.week[..5] { *x = vec![(0, 480)] } c }
/// A day-shift task worked by a person on the night shift (the two never meet), resource calendars on.
fn day_task_night_crew() -> Project {
    let mut p = plan("P");
    p.opts.res_cals = true;
    p.calendars.push(Calendar::standard("Day"));
    p.calendars.push(night());
    task(&mut p, "Weld", 0, 480);
    p.tasks[0].cal = Some("Day".into());
    p.resources.push(Resource { uid: 1, name: "Night crew".into(), cal: Some("Night".into()), max: 1., ..Default::default() });
    p.tasks[0].res.push(Assign { res: 1, units: 1., ..Default::default() });
    p
}

// ---------- A01 calendars that never meet ----------

#[test]
fn disjoint_calendars_intersect_to_no_working_time() {
    let c = WorkCal::new(&Calendar::standard("Day")).intersect(&WorkCal::new(&night()));
    assert_eq!(c.day_minutes(d(2)), 0, "Day 08-17 and night 00-08 overlap zero minutes");
}

#[test]
fn a_task_whose_calendars_never_meet_is_flagged_not_silently_scheduled() {
    let p = day_task_night_crew();
    let s = sched::schedule(&p).unwrap();
    // Falls back to the task's own calendar (so dates can still be worked out) and says so.
    assert_eq!((date_of(s.es[0]), s.es[0].rem_euclid(1440), s.ef[0].rem_euclid(1440)), (d(2), 480, 1020));
    assert!(s.nocal[0], "the task is flagged");
    let c = Calc::new(&p, "%Y-%m-%d", d(2));
    assert!(c.indicators(0).contains(&"Calendars never meet"));
    let k = check::run(&c, &p.health.limits).into_iter().find(|k| k.key == "calendars").unwrap();
    assert!(!k.pass && k.uids == vec![p.tasks[0].uid], "Check Schedule lists it");
    // A plan where they meet has no finding.
    let mut q = p.clone();
    q.resources[0].cal = None;
    let s = sched::schedule(&q).unwrap();
    assert!(!s.nocal[0]);
}

#[test]
fn calendars_that_meet_only_on_an_exception_day_schedule_there() {
    let mut p = day_task_night_crew();
    // One Saturday both work 10:00-14:00 (the night crew 08:00-16:00): the only common time.
    let sat = d(7);
    p.calendars[1].exceptions.push(Exception { name: "Day shift".into(), from: sat, to: sat, hours: vec![(480, 1020)] });
    p.calendars[2].exceptions.push(Exception { name: "Overtime".into(), from: sat, to: sat, hours: vec![(600, 840)] });
    p.tasks[0].dur = 240;
    let s = sched::schedule(&p).unwrap();
    assert!(!s.nocal[0]);
    assert_eq!((s.es[0], s.ef[0]), (at(sat) + 600, at(sat) + 840));
}

// ---------- A10 overlapping working periods ----------

#[test]
fn overlapping_working_periods_count_once() {
    let mut c = Calendar::standard("O");
    c.week[0] = vec![(480, 720), (600, 840)];
    c.week[1] = vec![(480, 720), (720, 840)];
    let w = WorkCal::new(&c);
    assert_eq!(w.day_minutes(d(2)), 360, "08-12 + 10-14 is 08-14");
    assert_eq!(w.day(d(2)), &[(480, 840)]);
    assert_eq!(w.day(d(3)), &[(480, 840)], "adjacent periods merge");
    // Edits and imports keep the union too.
    let mut doc = Doc::new(plan("P"));
    doc.apply(Op::CalPut { old: None, cal: c.clone() }, "%Y-%m-%d").unwrap();
    let kept = doc.p.calendars.iter().find(|x| x.name == "O").unwrap();
    assert_eq!((kept.week[0].clone(), kept.week[1].clone()), (vec![(480, 840)], vec![(480, 840)]));
    let mut q = plan("Q");
    q.calendars[0].week[2] = vec![(600, 840), (480, 720)];
    q.calendars[0].exceptions.push(Exception { name: "x".into(), from: d(9), to: d(9), hours: vec![(480, 600), (540, 660)] });
    let back = Project::from_json(&serde_json::to_string(&q).unwrap()).unwrap();
    assert_eq!((back.calendars[0].week[2].clone(), back.calendars[0].exceptions[0].hours.clone()), (vec![(480, 840)], vec![(480, 660)]));
    // A file from another tool with overlapping periods comes in tidy too (every import normalises).
    task(&mut q, "A", 0, 480);
    let s = sched::schedule(&q).unwrap();
    let xml = io::mspdi::write(&q, &s, &[0.0]);
    let xer = io::xer::write(&q, &s, d(2));
    for (what, r) in [("xml", io::mspdi::read(&xml).unwrap()), ("xer", io::xer::read(&xer).unwrap())] {
        let c = r.calendars.iter().find(|c| c.week[2].len() == 1 && c.week[2][0].0 == 480).unwrap_or_else(|| panic!("{what}: {:?}", r.calendars.iter().map(|c| &c.week[2]).collect::<Vec<_>>()));
        assert_eq!(c.week[2], vec![(480, 840)], "{what}");
    }
}

// ---------- A08 long exceptions ----------

#[test]
fn a_long_exception_closes_every_day_it_covers() {
    let mut c = Calendar::standard("Shutdown");
    let (from, to) = (NaiveDate::from_ymd_opt(2020, 1, 1).unwrap(), NaiveDate::from_ymd_opt(2035, 1, 1).unwrap());
    c.exceptions.push(Exception { name: "Long shutdown".into(), from, to, hours: vec![] });
    let w = WorkCal::new(&c);
    assert_eq!(w.day_minutes(NaiveDate::from_ymd_opt(2034, 1, 2).unwrap()), 0, "All dates inside the declared exception must remain closed");
    assert_eq!(w.between(at(from), at(to)), 0);
    assert_eq!(w.next_start(at(from)), at(NaiveDate::from_ymd_opt(2035, 1, 2).unwrap()) + 480);
}

#[test]
fn a_later_exception_wins_where_two_overlap() {
    let mut c = Calendar::standard("C");
    c.exceptions.push(Exception { name: "Shutdown".into(), from: d(2), to: d(13), hours: vec![] });
    c.exceptions.push(Exception { name: "Short day".into(), from: d(4), to: d(5), hours: vec![(480, 720)] });
    let w = WorkCal::new(&c);
    assert_eq!([2, 3, 4, 5, 6, 9].map(|n| w.day_minutes(d(n))), [0, 0, 240, 240, 0, 0]);
    assert_eq!(w.between(at(d(1)), at(d(30))), 240 * 2 + 480 * 10, "two short days, then work from the 16th");
}

// ---------- A07 levelling and split pauses ----------

#[test]
fn levelling_lets_other_work_into_a_split_pause() {
    let mut p = plan("P");
    task(&mut p, "Split work", 0, 960);
    assign(&mut p, 0, "Mech");
    task(&mut p, "Work during pause", 0, 480);
    p.tasks[0].splits = vec![(480, 480)];
    p.tasks[1].res.push(Assign { res: 1, units: 1., ..Default::default() });
    p.tasks[1].constraint = Constraint::SNET;
    p.tasks[1].cdate = Some(d(3));
    let s = sched::schedule(&p).unwrap();
    assert_eq!(s.es[1], at(d(3)) + 480);
    let v = level::preview(&p, &[]).unwrap();
    assert_eq!(v.over_before, 0, "No overbooking: A works Monday and Wednesday, B Tuesday");
    let mut q = p.clone();
    assert_eq!(level::level(&mut q, &[]).unwrap(), 0, "nothing to delay");
    assert_eq!(sched::schedule(&q).unwrap().es[1], s.es[1]);
}

// ---------- A02 baseline man-hours ----------

#[test]
fn baseline_man_hours_survive_assignment_removal() {
    let mut p = plan("Package A");
    task(&mut p, "Design", 0, 480);
    assign(&mut p, 0, "Mechanical");
    let mut doc = Doc::new(p);
    doc.apply(Op::Baseline { uids: vec![], clear: false, n: 0 }, "%Y-%m-%d").unwrap();
    assert_eq!(doc.p.tasks[0].bls[&0].work, Some(480.));
    // A later change of people does not change the baseline's hours or their trade.
    doc.p.tasks[0].res.clear();
    doc.p.resources.push(Resource { uid: 2, name: "Welder".into(), group: "Piping".into(), max: 1., ..Default::default() });
    doc.p.tasks[0].res.push(Assign { res: 2, units: 2., ..Default::default() });
    let c = Calc::new(&doc.p, "%Y-%m-%d", d(2));
    let mh = progress::manhours(&[("Package A".into(), &c)], "week", 0.);
    assert_eq!(mh.rows.last().unwrap().planned_total, 8., "Locked baseline must retain original 8 planned hours");
    assert_eq!(mh.disciplines, vec!["Mechanical".to_string()], "the trade as baselined");
    // The stored split survives the file.
    let back = Project::from_json(&doc.json()).unwrap();
    assert_eq!(back.tasks[0].bls[&0].res.len(), 1);
}

#[test]
fn baseline_work_with_no_one_assigned_shows_as_unassigned() {
    // An older file: baseline work but no stored split, and nobody on the task now.
    let mut p = plan("Package A");
    task(&mut p, "Design", 0, 480);
    let s = sched::schedule(&p).unwrap();
    p.tasks[0].bls.insert(0, Baseline { start: s.es[0], finish: s.ef[0], dur: 480, cost: 0., work: Some(480.), res: vec![] });
    let c = Calc::new(&p, "%Y-%m-%d", d(2));
    let mh = progress::manhours(&[("Package A".into(), &c)], "week", 0.);
    assert_eq!(mh.rows.last().unwrap().planned_total, 8.);
    assert_eq!(mh.disciplines, vec!["Unassigned".to_string()]);
}

// ---------- A03 packages with the same name ----------

#[test]
fn same_name_packages_do_not_double_count() {
    let mut p = plan("Package");
    task(&mut p, "Design", 0, 480);
    assign(&mut p, 0, "Mechanical");
    p.id = "plan-one".into();
    let mut q = plan("Package");
    task(&mut q, "Design", 0, 960);
    assign(&mut q, 0, "Mechanical");
    q.id = "plan-two".into();
    let a = Calc::new(&p, "%Y-%m-%d", d(2));
    let b = Calc::new(&q, "%Y-%m-%d", d(2));
    let mh = progress::manhours(&[("Package".into(), &a), ("Package".into(), &b)], "week", 0.);
    let subtotals: Vec<(String, String, f64)> = mh.rows.iter().filter(|r| !r.key.is_empty() && r.discipline.is_empty()).map(|r| (r.key.clone(), r.package.clone(), r.planned_total)).collect();
    assert_eq!(subtotals, vec![("plan-one".into(), "Package".into(), 8.), ("plan-two".into(), "Package (2)".into(), 16.)], "Each package subtotal must correspond to its own distinct plan");
    assert_eq!(mh.keys, vec!["plan-one".to_string(), "plan-two".into()]);
    assert_eq!(mh.packages, vec!["Package".to_string(), "Package (2)".into()]);
    let leaves: f64 = mh.rows.iter().filter(|r| !r.key.is_empty() && !r.discipline.is_empty()).map(|r| r.planned_total).sum();
    assert_eq!(mh.rows.last().unwrap().planned_total, leaves, "the total is the sum of the leaves");
    // The same plan given twice (a copy keeps its id) still makes two packages.
    let mh = progress::manhours(&[("Package".into(), &a), ("Package".into(), &a)], "week", 0.);
    assert_eq!(mh.keys.len(), 2);
    assert_ne!(mh.keys[0], mh.keys[1]);
}

// ---------- A04 inherited inactivity ----------

#[test]
fn inactive_summary_descendants_do_not_contribute_to_linked_progress() {
    let mut p = plan("Package");
    task(&mut p, "Package", 0, 0);
    task(&mut p, "Active", 1, 480);
    task(&mut p, "Inactive phase", 1, 0);
    p.tasks[2].inactive = true;
    task(&mut p, "Inactive child", 2, 480);
    p.tasks[1].pct = 100.;
    let s = sched::schedule(&p).unwrap();
    assert!(s.off[3]);
    assert_eq!(p.off(), s.off, "one rule for what is inactive");
    let g = links::progress_of(&p, 0);
    assert_eq!(g.pct, 100., "Only active leaf is fully complete");
    assert_eq!(g.work, 480);
}

// ---------- A05 calendar export ----------

#[test]
fn calendar_export_ids_are_globally_distinct_and_lines_are_valid() {
    let mut p = plan("P1");
    task(&mut p, "A, B; C\\D\nE ".repeat(8).trim(), 0, 480);
    p.id = "plan-one".into();
    let mut q = plan("P2");
    task(&mut q, "B", 0, 480);
    q.id = "plan-two".into();
    let a = io::formats::ics(&Calc::new(&p, "%Y-%m-%d", d(2)));
    let b = io::formats::ics(&Calc::new(&q, "%Y-%m-%d", d(2)));
    let id = |s: &str| s.lines().find(|x| x.starts_with("UID:")).unwrap().to_owned();
    assert_ne!(id(&a), id(&b), "Two unrelated projects must not share calendar event IDs");
    assert!(id(&a).contains("plan-one"));
    // The same plan renamed keeps its ids (calendars update the events).
    p.name = "Renamed".into();
    assert_eq!(id(&io::formats::ics(&Calc::new(&p, "%Y-%m-%d", d(2)))), id(&a));
    // Lines end in CRLF, are at most 75 octets, and folded lines start with a space.
    assert!(a.ends_with("\r\n") && !a.replace("\r\n", "").contains('\n'));
    for l in a.split("\r\n") { assert!(l.len() <= 75, "{l:?}") }
    let unfolded = a.replace("\r\n ", "");
    let summary = unfolded.lines().find(|l| l.starts_with("SUMMARY:")).unwrap();
    assert!(summary.starts_with("SUMMARY:A\\, B\\; C\\\\D\\nE"), "{summary}");
}

// ---------- A06 files from a newer version ----------

#[test]
fn a_file_from_a_newer_version_is_refused_with_a_clear_message() {
    let p = plan("Future");
    let mut v = serde_json::to_value(&p).unwrap();
    v["format"] = serde_json::json!(999);
    v["future_data"] = serde_json::json!({"must_keep": true});
    let e = Project::from_json(&v.to_string()).unwrap_err();
    assert!(e.contains("newer version of Datum Plan") && e.contains("Update"), "{e}");
    for bad in [serde_json::json!(-1), serde_json::json!(2.5), serde_json::json!("3")] {
        v["format"] = bad.clone();
        assert!(Project::from_json(&v.to_string()).is_err(), "{bad}");
    }
    // Opening it says so and never writes over it.
    let dir = std::env::temp_dir().join(format!("datum-newer-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("Future.dplan");
    v["format"] = serde_json::json!(999);
    std::fs::write(&f, v.to_string()).unwrap();
    let e = Doc::open(&f).err().unwrap();
    assert!(e.contains("newer version of Datum Plan") && !e.contains("not a Datum Plan file"), "{e}");
    assert!(io::import_project(&f, None).is_err());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), v.to_string());
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- A09 an empty plan has no grade ----------

#[test]
fn an_empty_plan_is_not_assessed() {
    let p = plan("Empty");
    let c = Calc::new(&p, "%Y-%m-%d", d(2));
    let h = check::health(&c);
    assert_ne!(h.grade, "Good", "Empty schedule cannot be certified as good");
    assert_eq!((h.grade, h.assessed), ("", "Not assessed"));
    // Tasks without a baseline or a status date: graded, but only partly assessed.
    let mut q = plan("Some");
    task(&mut q, "A", 0, 480);
    let c = Calc::new(&q, "%Y-%m-%d", d(2));
    let h = check::health(&c);
    assert!(!h.grade.is_empty());
    assert_eq!(h.assessed, "Partly assessed");
}

// ---------- A11 saving to a shared folder ----------

#[test]
fn a_save_never_overwrites_a_file_changed_under_it() {
    let dir = std::env::temp_dir().join(format!("datum-race-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("Shared.dplan");
    let mut a = Doc::new(plan("Shared"));
    a.write(&f).unwrap();
    // Someone else saves the file after we last read it; our write must not replace it.
    let mut b = Doc::open(&f).unwrap();
    b.p.name = "Theirs".into();
    std::thread::sleep(std::time::Duration::from_millis(20));
    b.write(&f).unwrap();
    a.p.name = "Mine".into();
    let e = a.write(&f).unwrap_err();
    assert!(e.contains(doc::DISK_CHANGED), "{e}");
    assert!(Project::from_json(&std::fs::read_to_string(&f).unwrap()).unwrap().name == "Theirs", "theirs kept");
    // Both are kept: ours as a copy beside it; no temporary files are left behind.
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let copy = names.iter().find(|n| n.starts_with("Shared (saved ")).unwrap_or_else(|| panic!("{names:?}"));
    assert_eq!(Project::from_json(&std::fs::read_to_string(dir.join(copy)).unwrap()).unwrap().name, "Mine");
    assert!(!names.iter().any(|n| n.contains(".saving")), "{names:?}");
    // Two writers at once never share a temporary file.
    let g = dir.join("Two.dplan");
    let hs: Vec<_> = (0..8).map(|k| { let g = g.clone(); std::thread::spawn(move || doc::write_atomic(&g, format!("{{\"n\":{k}}}").repeat(2000).as_bytes())) }).collect();
    for h in hs { h.join().unwrap().unwrap() }
    let text = std::fs::read_to_string(&g).unwrap();
    assert!(text.len() == 7 * 2000 && text.starts_with("{\"n\":") && text == text[..7].repeat(2000), "one whole write wins");
    let _ = std::fs::remove_dir_all(&dir);
}
