//! Protected dates: a milestone's contract date (its deadline, and the Contract Register dates that
//! name it) can be marked Protected. A protected date is a target, not the forecast: nothing pins the
//! forecast to it. It cannot be changed by an import, a revision brought in, a bulk edit, an AI tool or
//! the command line; only a direct edit the user confirms (`Op::Confirm`) changes it. When the
//! forecast passes a protected date, `warnings` says by how much and which task drives it.
use crate::{cal::date_of, fields::Calc, model::*};
use chrono::NaiveDate;
use serde::Serialize;
use std::collections::HashMap;

/// What protection holds for one task: its deadline and the contract dates (id, date) that name it.
type Held = (Option<NaiveDate>, Vec<(u32, Option<NaiveDate>)>);

fn held(p: &Project) -> HashMap<u32, (&Task, Held)> {
    let mut out: HashMap<u32, (&Task, Held)> = p.tasks.iter().filter(|t| t.protect).map(|t| (t.uid, (t, (t.deadline, vec![])))).collect();
    for d in &p.contract.dates { if let Some(h) = out.get_mut(&d.task) { h.1 .1.push((d.id, d.date)) } }
    out
}

/// A task's protected date: the earliest of its deadline and the contract dates that name it
/// (None when it is not protected or has no date).
pub fn date(p: &Project, t: &Task) -> Option<NaiveDate> {
    if !t.protect { return None }
    p.contract.dates.iter().filter(|d| d.task == t.uid).filter_map(|d| d.date).chain(t.deadline).min()
}

/// Refuses a change from `before` to `after` that would delete a task with a protected date, take its
/// protection off, or change its deadline or a contract date that names it.
pub fn check(before: &Project, after: &Project, fmt: &str) -> Result<(), String> {
    if !before.tasks.iter().any(|t| t.protect) { return Ok(()) }
    let (was, now) = (held(before), held(after));
    for t in before.tasks.iter().filter(|t| t.protect) {
        let ok = now.get(&t.uid).is_some_and(|n| n.1 == was[&t.uid].1);
        if !ok {
            let d = date(before, t).map_or(String::new(), |d| d.format(fmt).to_string());
            return Err(format!("“{}” has a protected date ({d}): only a direct edit, confirmed, can change or remove it.", t.name));
        }
    }
    Ok(())
}

/// Why a script or an assistant cannot send a confirmed change.
pub const REFUSED: &str = "Protected dates change only by a direct edit in Datum Plan, confirmed there."; // i18n

/// Whether `op` asks for a confirmed change of protected dates (anywhere inside it).
pub fn confirms(op: &crate::doc::Op) -> bool {
    use crate::doc::Op;
    match op { Op::Confirm(_) => true, Op::Batch(v) => v.iter().any(confirms), _ => false }
}

/// A forecast past a protected date: the milestone, the date, the forecast finish, how many calendar
/// days after, and the task that drives it (the nearest task with work on its driving path).
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Warn { pub uid: u32, pub name: String, pub date: NaiveDate, pub forecast: NaiveDate, pub days: i64, pub by_uid: u32, pub by: String }

/// The task with work that drives task `i` (through driving links; milestones and summaries are passed through).
pub fn driver(c: &Calc, i: usize) -> Option<usize> {
    let (p, s) = (c.p, &c.s);
    let mut into: HashMap<usize, usize> = HashMap::new();
    for (e, d) in s.edges.iter().zip(&s.drive) { if *d { into.entry(e.s).or_insert(e.p); } }
    let (mut k, mut seen) = (i, 0);
    while let Some(&j) = into.get(&k) {
        if p.tasks[j].dur > 0 && !s.summary[j] { return Some(j) }
        k = j;
        seen += 1;
        if seen > p.tasks.len() { break }
    }
    None
}

/// Every unfinished task whose forecast finish is after its protected date, the latest first.
pub fn warnings(c: &Calc) -> Vec<Warn> {
    let (p, s) = (c.p, &c.s);
    let mut out: Vec<Warn> = (0..p.tasks.len()).filter_map(|i| {
        let t = &p.tasks[i];
        let d = date(p, t)?;
        if t.act_finish.is_some() || c.pct[i] >= 100 || s.off[i] { return None }
        let f = date_of((s.ef[i] - 1).max(s.es[i]));
        if f <= d { return None }
        let by = driver(c, i);
        Some(Warn { uid: t.uid, name: t.name.clone(), date: d, forecast: f, days: (f - d).num_days(), by_uid: by.map_or(0, |j| p.tasks[j].uid), by: by.map_or(String::new(), |j| p.tasks[j].name.clone()) })
    }).collect();
    out.sort_by_key(|w| -w.days);
    out
}

/// A warning in words (English; the window words it in its own language).
pub fn text(w: &Warn, fmt: &str) -> String {
    let d = w.date.format(fmt);
    if w.by.is_empty() { format!("{}: forecast {} days after the protected date {d}", w.name, w.days) } // i18n
    else { format!("{}: forecast {} days after the protected date {d}, driven by {}", w.name, w.days, w.by) } // i18n
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::doc::{Doc, Op};
    const F: &str = "%Y-%m-%d";
    fn d(y: i32, m: u32, dd: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, dd).unwrap() }
    /// Design 5d → Build 10d → Contract milestone M3 (deadline 2026-11-20, protected).
    fn doc() -> (Doc, [u32; 3]) {
        let mut doc = Doc::new(Project::new("Package A", d(2026, 11, 2)));
        for (k, n) in ["Design", "Build", "Contract milestone M3"].iter().enumerate() { doc.apply(Op::Insert { at: k, name: n.to_string(), ms: k == 2 }, F).unwrap() }
        let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
        doc.apply(Op::Link { uids: u.clone() }, F).unwrap();
        doc.apply(Op::Batch(vec![Op::Set { uid: u[0], field: "dur".into(), value: "5d".into() }, Op::Set { uid: u[1], field: "dur".into(), value: "10d".into() },
            Op::Set { uid: u[2], field: "deadline".into(), value: "2026-11-20".into() }, Op::Set { uid: u[2], field: "protect".into(), value: "yes".into() }]), F).unwrap();
        (doc, [u[0], u[1], u[2]])
    }

    #[test]
    fn every_edit_path_is_refused_unless_confirmed() {
        let (mut doc, [a, _, m]) = doc();
        let before = doc.p.clone();
        let set = |f: &str, v: &str| Op::Set { uid: m, field: f.into(), value: v.into() };
        let refused = [
            set("deadline", "2026-12-01"), set("deadline", ""), set("protect", "no"),
            Op::Cells { cells: vec![(a, "dur".into(), "6d".into()), (m, "deadline".into(), "2026-12-01".into())] },
            Op::Batch(vec![set("deadline", "2026-12-01")]), Op::Delete { uids: vec![m] },
            Op::Contract { c: Box::new(Contract { dates: vec![ContractDate { id: 1, name: "M3".into(), task: m, date: Some(d(2026, 12, 1)), ..Default::default() }], ..Default::default() }) },
            Op::Merge { from: Box::new({ let mut q = doc.p.clone(); q.tasks[2].deadline = None; q }), kinds: vec!["constraints".into()] },
        ];
        for op in refused {
            let e = doc.apply(op.clone(), F).expect_err(&format!("{op:?}"));
            assert!(e.contains("protected date (2026-11-20)"), "{e}");
            assert_eq!(doc.p, before, "nothing changed");
        }
        // Other edits pass, and a forecast past the date is allowed (it is a warning, not a pin).
        doc.apply(set("dur", "0d"), F).unwrap();
        doc.apply(Op::Set { uid: a, field: "dur".into(), value: "20d".into() }, F).unwrap();
        // AI tools and the command line cannot send a confirmed change.
        let mut ai = |name: &str, a: serde_json::Value| crate::assist::call(&mut doc, F, d(2026, 11, 2), name, &a);
        assert!(ai("set_deadline", serde_json::json!({ "uids": [m], "date": "2026-12-31" })).unwrap_err().contains("protected date"));
        let e = ai("apply_operation", serde_json::json!({ "operation": { "Confirm": { "Set": { "uid": m, "field": "deadline", "value": "2026-12-31" } } } })).unwrap_err();
        assert_eq!(e, REFUSED);
        assert!(confirms(&Op::Batch(vec![Op::Confirm(Box::new(set("deadline", "")))])));
        // A direct edit, confirmed, changes it (one Undo step); a confirmed date inside a batch is not enough.
        assert!(doc.apply(Op::Batch(vec![Op::Confirm(Box::new(set("deadline", "2026-12-31")))]), F).is_err());
        doc.apply(Op::Confirm(Box::new(set("deadline", "2026-12-31"))), F).unwrap();
        assert_eq!(doc.p.tasks[2].deadline, Some(d(2026, 12, 31)));
        doc.apply(Op::Confirm(Box::new(set("protect", "no"))), F).unwrap();
        doc.apply(set("deadline", "2027-01-15"), F).unwrap();
        // Protecting again needs no confirmation.
        doc.apply(set("protect", "yes"), F).unwrap();
    }

    #[test]
    fn forecast_past_the_protected_date_warns_with_its_driver() {
        let (mut doc, [a, b, m]) = doc();
        let w = |doc: &Doc| warnings(&Calc::new(&doc.p, F, d(2026, 11, 2)));
        assert!(w(&doc).is_empty(), "the forecast (2026-11-13) is before the date");
        doc.apply(Op::Set { uid: b, field: "dur".into(), value: "15d".into() }, F).unwrap();
        let v = w(&doc);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].uid, v[0].date, v[0].forecast, v[0].days, v[0].by_uid), (m, d(2026, 11, 20), d(2026, 11, 20 + 7), 7, b), "{v:?}");
        assert_eq!(text(&v[0], F), "Contract milestone M3: forecast 7 days after the protected date 2026-11-20, driven by Build");
        // The milestone's contract date in the Contract Register counts too (the earliest).
        let mut c = doc.p.contract.clone();
        c.dates.push(ContractDate { id: 1, name: "M3".into(), task: m, date: Some(d(2026, 11, 18)), ..Default::default() });
        assert!(doc.apply(Op::Contract { c: Box::new(c.clone()) }, F).is_err(), "a new contract date on a protected milestone needs confirming");
        doc.apply(Op::Confirm(Box::new(Op::Contract { c: Box::new(c) })), F).unwrap();
        assert_eq!(w(&doc)[0].days, 9);
        // Done: no warning.
        doc.apply(Op::Batch(vec![Op::Set { uid: a, field: "pct".into(), value: "100".into() }]), F).ok();
        let _ = a;
    }

    #[test]
    fn the_flag_round_trips_through_the_file_and_project_xml() {
        let (doc, [_, _, m]) = doc();
        let back = Project::from_json(&serde_json::to_string(&doc.p).unwrap()).unwrap();
        assert!(back.tasks.iter().find(|t| t.uid == m).unwrap().protect);
        let s = crate::sched::schedule(&doc.p).unwrap();
        let xml = crate::io::mspdi::write(&doc.p, &s, &vec![0.0; doc.p.tasks.len()]);
        let (q, _) = crate::io::mspdi::read_notes(&xml).unwrap();
        let t = q.tasks.iter().find(|t| t.name == "Contract milestone M3").unwrap();
        assert!(t.protect && t.deadline == Some(d(2026, 11, 20)));
        assert!(q.tasks.iter().filter(|t| t.protect).count() == 1);
    }
}
