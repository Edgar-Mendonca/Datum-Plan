//! Checked cases for the project-controls visuals (0.13.5): the SPI/CPI and float trend over the
//! snapshots (and old snapshots without the new fields), what changed this period, variance by
//! phase, the progress heat grid and the capacity line of the manpower chart.
use crate::{controls, doc::{Doc, Op}, fields::Calc, report, *};
use chrono::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, day).unwrap() }
const F: &str = "%d-%b-%y";
fn op(doc: &mut Doc, o: Op) { doc.apply(o, F).unwrap_or_else(|e| panic!("{e}")) }
fn set(doc: &mut Doc, k: usize, f: &str, v: &str) { let uid = doc.p.tasks[k].uid; op(doc, Op::Set { uid, field: f.into(), value: v.into() }) }
fn status(doc: &mut Doc, s: &str) { op(doc, Op::ProjectSet { field: "status".into(), value: serde_json::json!(s) }) }
fn calc(doc: &Doc, today: NaiveDate) -> Calc<'static> { Calc::new(Box::leak(Box::new(doc.p.clone())), F, today) }
fn close(a: f64, b: f64) -> bool { (a - b).abs() < 1e-6 }

/// A phase "Fit" (T1 5d, T2 5d after T1) and a phase "Weld" (T3 3d), fitter $10/h and welder $20/h,
/// baselined, at Tuesday 10 Nov: T1 done, T2 20 %, T3 not started; a snapshot taken then.
fn plan() -> Doc {
    let mut p = Project::new("C", d(2026, 11, 2));
    for (k, n) in ["Fit", "T1", "T2", "Weld", "T3"].iter().enumerate() { let mut t = p.new_task(n, 0, 0); t.level = if [0, 3].contains(&k) { 0 } else { 1 }; p.tasks.push(t) }
    p.resources.push(Resource { uid: 1, name: "Fitter".into(), max: 1.0, rate: 10.0, ..Default::default() });
    p.resources.push(Resource { uid: 2, name: "Welder".into(), max: 1.0, rate: 20.0, ..Default::default() });
    let mut x = Doc::new(p);
    let t1 = x.p.tasks[1].uid.to_string();
    for (k, f, v) in [(1, "dur", "5d"), (2, "dur", "5d"), (2, "preds", t1.as_str()), (4, "dur", "3d"), (1, "res", "Fitter"), (2, "res", "Fitter,Welder"), (4, "res", "Welder")] { set(&mut x, k, f, v) }
    op(&mut x, Op::Baseline { uids: vec![], clear: false, n: 0 });
    set(&mut x, 1, "pct", "100"); set(&mut x, 2, "pct", "20"); status(&mut x, "2026-11-10");
    op(&mut x, Op::Snapshot { label: "Week 1".into(), comment: String::new() });
    x
}

#[test]
fn snapshots_store_the_indices_and_the_trend_adds_now() {
    let mut x = plan();
    let sn = &x.p.snapshots[0];
    // PV at the end of 10 Nov: T1 400 + T3 480 + 2/5 of T2's 1,200 = 1,360; EV 640; AC 640.
    assert!(close(sn.spi.unwrap(), 640.0 / 1360.0) && close(sn.cpi.unwrap(), 1.0) && sn.spi_t.is_some_and(|v| v > 0.0 && v < 1.0), "{sn:?}");
    let c = calc(&x, d(2026, 11, 10));
    let t = controls::perf_trend(&c);
    // A snapshot of the status date is shown as now (the plan may have changed since it was taken).
    assert_eq!(t.points.len(), 1, "{t:?}");
    let p0 = &t.points[0];
    assert!(close(p0.spi.unwrap(), 640.0 / 1360.0) && p0.now);
    // T2 is critical (no float); T3, beside it with a few days of float, is near-critical; the driving path has no float.
    assert_eq!((p0.crit, p0.near), (Some(1), Some(1)));
    assert!(close(p0.float.unwrap(), 0.0));
    // A week on: T2 done, T3 half done, a later status date gives a point for now.
    set(&mut x, 2, "pct", "100"); set(&mut x, 4, "pct", "50"); status(&mut x, "2026-11-17");
    let c = calc(&x, d(2026, 11, 17));
    let t = controls::perf_trend(&c);
    assert!(t.points.len() == 2 && !t.points[0].now && close(t.points[0].spi.unwrap(), 640.0 / 1360.0) && t.points[0].label == "Week 1");
    let n = &t.points[1];
    assert!(n.now && n.day == (cal::at(d(2026, 11, 17)) / cal::DAY) && n.spi.is_some_and(|v| v.is_finite()) && n.cpi.is_some(), "{n:?}");
    assert!(t.points.iter().all(|p| [p.spi, p.cpi, p.spi_t, p.float].iter().flatten().all(|v| v.is_finite())));
}

#[test]
fn old_snapshots_without_the_new_fields_load_and_give_spi_from_their_progress() {
    let x = plan();
    // A snapshot as files before 0.13.5 (and before float) wrote it: no indices, rows without crit or tf.
    let mut v = serde_json::to_value(&x.p).unwrap();
    for s in v["snapshots"].as_array_mut().unwrap() {
        for k in ["spi", "cpi", "spi_t"] { s.as_object_mut().unwrap().remove(k); }
        for r in s["rows"].as_array_mut().unwrap() { for k in ["crit", "tf"] { r.as_object_mut().unwrap().remove(k); } }
    }
    let p: Project = serde_json::from_value(v).unwrap();
    assert!(p.snapshots[0].spi.is_none() && p.snapshots[0].cpi.is_none());
    let mut p = p;
    p.status = Some(d(2026, 11, 12));
    let c = Calc::new(Box::leak(Box::new(p)), F, d(2026, 11, 12));
    let t = controls::perf_trend(&c);
    let p0 = &t.points[0];
    assert!(!p0.now && t.points[1].now);
    // SPI from the snapshot's progress against the baseline: the same 640 / 1,360; CPI unknown; no float recorded.
    assert!(close(p0.spi.unwrap(), 640.0 / 1360.0), "{p0:?}");
    assert!(p0.cpi.is_none() && p0.crit.is_none() && p0.near.is_none() && p0.float.is_none());
    assert!(p0.spi_t.is_some_and(|v| v > 0.0 && v < 1.0));
    // An empty plan: no points, nothing to compare.
    let e = Project::new("E", d(2026, 11, 2));
    let ce = Calc::new(&e, F, d(2026, 11, 6));
    assert!(controls::perf_trend(&ce).points.is_empty() && controls::period_delta(&ce).since.is_none());
    assert!(controls::wbs_variance(&ce, 1).is_empty() && controls::progress_heat(&ce, "week", 1, 8).rows.is_empty());
}

#[test]
fn what_changed_since_the_last_period() {
    let mut x = plan();
    // A week on: T2 finished, T3 started but two days longer, and a new task.
    set(&mut x, 2, "pct", "100"); set(&mut x, 4, "pct", "10"); set(&mut x, 4, "dur", "5d"); status(&mut x, "2026-11-17");
    let t = x.p.new_task("T4", 1, 0); x.p.tasks.push(t);
    let c = calc(&x, d(2026, 11, 17));
    let dl = controls::period_delta(&c);
    assert_eq!(dl.since, Some(cal::at(d(2026, 11, 10)) / cal::DAY));
    assert_eq!((dl.finished, dl.started, dl.added, dl.label.as_str()), (1, 1, 1, "Week 1"));
    assert!(dl.pct_now > dl.pct_was, "{dl:?}");
    assert!(dl.slipped.first().is_some_and(|m| m.name == "T3" && m.days > 0.0), "{dl:?}");
    assert!(dl.finish_moved.is_finite());
}

#[test]
fn variance_by_phase_and_the_heat_grid() {
    let x = plan();
    let c = calc(&x, d(2026, 11, 10));
    let v = controls::wbs_variance(&c, 1);
    assert_eq!(v.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Fit", "Weld"]);
    // Fit (5 + 5 days): planned (5 + 2) / 10, actual (5 + 1) / 10; Weld: planned 100 %, actual 0.
    assert!(close(v[0].planned, 70.0) && close(v[0].actual, 60.0) && close(v[0].var, -10.0), "{v:?}");
    assert!(close(v[1].var, -100.0) && v[1].days.is_some_and(|d| d > 0.0), "{v:?}");
    // Level 2 has no summaries: nothing to compare.
    assert!(controls::wbs_variance(&c, 2).is_empty());
    let h = controls::progress_heat(&c, "week", 1, 4);
    assert_eq!(h.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["C", "Fit", "Weld"]);
    assert!(!h.days.is_empty() && h.days.len() <= 4 && h.rows.iter().all(|r| r.planned.len() == h.days.len() && r.actual.len() == h.days.len()));
    // The last column holds the status date: the whole plan's actual there is the % complete by duration (6 of 13 days).
    let last = h.rows[0].actual.last().unwrap();
    assert!(close(*last, 600.0 / 13.0), "{last}");
    assert!(h.rows.iter().all(|r| r.planned.iter().chain(&r.actual).all(|v| v.is_finite() && (0.0..=100.0 + 1e-9).contains(v))));
}

#[test]
fn manpower_capacity_is_the_hours_the_work_resources_have() {
    let x = plan();
    let c = calc(&x, d(2026, 11, 10));
    let u = report::usage(&c, "resource", "work", "week");
    // Two people full time: 2 × 40 h in a full working week.
    assert_eq!(u.capacity.len(), u.buckets.len());
    assert!(u.capacity.iter().any(|&h| close(h, 80.0)), "{:?}", u.capacity);
    assert!(report::usage(&c, "resource", "cost", "week").capacity.is_empty());
}

#[test]
fn dashboard_figures_status_strip_and_slipping_tasks() {
    let mut x = plan();
    // A milestone after T3 (due within 30 days of the status date), and a risk open and one closed.
    let mut m = x.p.new_task("Handover", 0, 0); m.dur = 0; x.p.tasks.push(m);
    let t3 = x.p.tasks[4].uid.to_string();
    set(&mut x, 5, "preds", &t3);
    x.p.risks.push(Risk { id: 1, name: "Late steel".into(), status: "Open".into(), prob: 3, impact: 3, ..Default::default() });
    x.p.risks.push(Risk { id: 2, name: "Rain".into(), status: "Closed".into(), prob: 2, impact: 2, ..Default::default() });
    let c = calc(&x, d(2026, 11, 10));
    let f = controls::dash_figures(&c, "week");
    let st = |k: &str| f.stats.iter().find(|s| s.key == k).unwrap().clone();
    // Progress at 10 Nov (as the period report weighs it): well behind the plan.
    assert!(f.planned - f.actual > controls::LIMITS.pts.1 && f.progress_st == "behind", "{f:?}");
    // SPI 640 / 1,360 is behind; CPI 1.0 on track; EAC = BAC at CPI 1.
    assert_eq!((f.spi_st.as_str(), f.cpi_st.as_str()), ("behind", "ok"));
    assert!(f.bac.is_some_and(|b| close(b, 400.0 + 1200.0 + 480.0)) && close(f.eac.unwrap(), f.bac.unwrap()), "{f:?}");
    // T3 was to finish on 4 Nov and has not started: the finish is late, the slipping list starts with it.
    assert!(f.finish_days.is_some_and(|d| d > 0.0) && f.finish_st != "ok" && !f.finish_st.is_empty());
    assert_eq!(f.slipping.first().map(|s| s.name.as_str()), Some("T3"));
    assert!(f.slipping.windows(2).all(|w| w[0].days >= w[1].days) && f.slipping.len() <= 5);
    // The strip: each count is what its filter lists (leaf tasks only).
    assert_eq!((st("done").n, st("done").of), (1, Some(4)));
    assert_eq!(st("risks").n, 1);
    assert!(st("risks").filter.is_none());
    assert_eq!(st("msdue").n, 1);
    for s in f.stats.iter().filter(|s| s.filter.is_some()) {
        let fl = s.filter.as_ref().unwrap();
        let n = (0..x.p.tasks.len()).filter(|&i| !c.s.summary[i] && c.matches(i, fl)).count();
        assert_eq!(n, s.n, "{}", s.key);
    }
    // Near-critical and critical agree with the critical path trend (unfinished tasks).
    let now = controls::perf_trend(&c).points.pop().unwrap();
    assert_eq!((Some(st("critical").n), Some(st("near").n)), (now.crit, now.near));
    // Thresholds: an index of 0.95 is on track, 0.9 to watch, 0.8 behind.
    let l = controls::LIMITS;
    assert_eq!([0.95, 0.9, 0.8].map(|v| controls::rag(v, l.idx.0, l.idx.1)), ["ok", "watch", "behind"]);
    // An empty plan: no status, no NaN.
    let e = Project::new("E", d(2026, 11, 2));
    let fe = controls::dash_figures(&Calc::new(&e, F, d(2026, 11, 6)), "week");
    assert!(fe.progress_st.is_empty() && fe.spi_st.is_empty() && fe.finish_days.is_none() && fe.bac.is_none() && fe.slipping.is_empty());
    assert!(fe.actual.is_finite() && fe.planned.is_finite() && fe.stats.iter().all(|s| s.n == 0));
}

#[test]
fn dashboard_limits_are_the_plans_own() {
    let mut x = plan();
    // A plan saved before 0.13.15 has none: it takes today's limits.
    let mut v = serde_json::to_value(&x.p).unwrap();
    v.as_object_mut().unwrap().remove("limits");
    let old: Project = serde_json::from_value(v).unwrap();
    assert_eq!(old.limits, controls::LIMITS);
    let c = calc(&x, d(2026, 11, 10));
    let (f, near) = (controls::dash_figures(&c, "week"), controls::perf_trend(&c).points.pop().unwrap().near);
    assert_eq!((f.spi_st.as_str(), f.limits.clone(), near), ("behind", Some(controls::LIMITS), Some(1)));
    // Looser limits on track; no float counts as near-critical at 0 days; one Undo step.
    let l = controls::Limits { idx: (0.4, 0.3), pts: (90.0, 95.0), days: (20.0, 30.0), near: 0.0 };
    op(&mut x, Op::ProjectSet { field: "limits".into(), value: serde_json::to_value(&l).unwrap() });
    assert_eq!(x.history_names(1).0.first().map(String::as_str), Some("Dashboard limits"));
    let c = calc(&x, d(2026, 11, 10));
    let f = controls::dash_figures(&c, "week");
    assert_eq!((f.spi_st.as_str(), f.progress_st.as_str(), f.finish_st.as_str()), ("ok", "ok", "ok"), "{f:?}");
    assert_eq!((controls::perf_trend(&c).points.pop().unwrap().near, controls::perf_trend(&c).near_days), (Some(0), 0.0));
    assert_eq!(f.stats.iter().find(|s| s.key == "near").map(|s| s.n), Some(0));
    // Kept in the file; limits the wrong way round or out of range are put right.
    let back: Project = serde_json::from_str(&serde_json::to_string(&x.p).unwrap()).unwrap();
    assert_eq!(back.limits, l);
    op(&mut x, Op::ProjectSet { field: "limits".into(), value: serde_json::json!({ "idx": [0.8, 0.9], "pts": [7, 3], "days": [-5, 4000], "near": -2 }) });
    assert_eq!(x.p.limits, controls::Limits { idx: (0.9, 0.8), pts: (3.0, 7.0), days: (0.0, 1000.0), near: 0.0 });
}
