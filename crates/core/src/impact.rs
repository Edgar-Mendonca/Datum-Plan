//! What moves: the tasks whose start or finish a change moves, and the project finish before and
//! after. Used before a change (a preview in a dialog) and after one (the note in the status bar).
use crate::{doc::{self, Op}, model::Project, sched::{self, Sched}};
use serde::Serialize;

/// At most this many moved tasks are listed (all are counted).
pub const LIST: usize = 200;

/// Every task's scheduled start and finish, by uid (summaries left out: they follow their tasks).
#[derive(Clone, Default, Debug)]
pub struct Dates { rows: Vec<(u32, u32, i64, i64)>, finish: i64 }

impl Dates {
    pub fn of(p: &Project, s: &Sched) -> Self {
        let mut rows: Vec<_> = p.tasks.iter().enumerate().filter(|&(i, _)| !s.summary[i]).map(|(i, t)| (t.uid, i as u32, s.es[i], s.ef[i])).collect();
        rows.sort_unstable_by_key(|r| r.0);
        Self { rows, finish: s.finish }
    }
    pub fn schedule(p: &Project) -> Result<Self, String> { sched::schedule(p).map(|s| Self::of(p, &s)) }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MovedTask { pub uid: u32, pub name: String, pub start: i64, pub new_start: i64, pub finish: i64, pub new_finish: i64 }

/// The tasks a change moved (or would move): how many, the first `LIST` of them in plan order, and the
/// project finish before and after with the change in calendar days. `stamp` tells one change from the next.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Moved { pub count: usize, pub finish: i64, pub new_finish: i64, pub days: i64, pub tasks: Vec<MovedTask>, pub stamp: u64 }

/// What moved from `a` to `b`; `q` is the plan `b` belongs to (for the names). Tasks added or deleted are not counted.
pub fn diff(a: &Dates, b: &Dates, q: &Project) -> Moved {
    let (mut i, mut j, mut hit) = (0, 0, vec![]);
    let mut count = 0;
    while i < a.rows.len() && j < b.rows.len() {
        let (x, y) = (a.rows[i], b.rows[j]);
        match x.0.cmp(&y.0) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                if (x.2, x.3) != (y.2, y.3) { count += 1; hit.push((y.1, x.2, y.2, x.3, y.3)) }
                i += 1; j += 1;
            }
        }
    }
    // The list in plan order, so it reads as the task sheet does.
    hit.sort_unstable_by_key(|h| h.0);
    let tasks = hit.into_iter().take(LIST).map(|(k, s0, s1, f0, f1)| MovedTask { uid: q.tasks[k as usize].uid, name: q.tasks[k as usize].name.clone(), start: s0, new_start: s1, finish: f0, new_finish: f1 }).collect();
    let day = |t: i64| (t - 1).div_euclid(crate::cal::DAY);
    Moved { count, finish: a.finish, new_finish: b.finish, days: if count == 0 { 0 } else { day(b.finish) - day(a.finish) }, tasks, stamp: 0 }
}

/// What `q` moves compared with `p` (both scheduled).
pub fn between(p: &Project, q: &Project) -> Result<Moved, String> {
    Ok(diff(&Dates::schedule(p)?, &Dates::schedule(q)?, q))
}

/// What `op` would move in `p` (whose dates are `now`, when known), without changing it.
pub fn preview(p: &Project, now: Option<&Dates>, op: Op, fmt: &str) -> Result<Moved, String> {
    let mut q = p.clone();
    doc::exec(&mut q, op, fmt)?;
    q.normalize();
    let b = Dates::schedule(&q)?;
    Ok(match now { Some(a) => diff(a, &b, &q), None => diff(&Dates::schedule(p)?, &b, &q) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{doc::Doc, model::*, parse};
    use chrono::NaiveDate;
    fn d(y: i32, m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, day).unwrap() }
    /// Tasks of (working days, predecessors by ID) from Monday 2 Nov 2026.
    fn plan(rows: &[(i64, &str)]) -> Project {
        let mut p = Project::new("T", d(2026, 11, 2));
        for (i, &(dur, _)) in rows.iter().enumerate() { let t = p.new_task(&format!("T{}", i + 1), 0, dur * 480); p.tasks.push(t) }
        let ids: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
        for (t, &(_, pr)) in p.tasks.iter_mut().zip(rows) { t.preds = parse::preds(pr, &ids, 480).unwrap() }
        p
    }
    const F: &str = "%Y-%m-%d";

    #[test]
    fn an_edit_says_what_it_moved_and_undo_and_redo_too() {
        let mut doc = Doc::new(plan(&[(2, ""), (3, "1"), (1, "2"), (4, "")]));
        let uid = doc.p.tasks[0].uid;
        doc.apply(Op::Set { uid, field: "dur".into(), value: "4d".into() }, F).unwrap();
        let m = doc.moved.clone().unwrap();
        // T1's finish, T2 and T3 move; T4 does not; the finish goes from Mon 9 Nov (6 days) to Wed 11 Nov
        assert_eq!((m.count, m.tasks.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), m.days), (3, vec!["T1", "T2", "T3"], 2));
        assert_eq!((m.tasks[0].start, m.tasks[0].new_start), (m.tasks[0].start, m.tasks[0].start));
        assert!(m.new_finish > m.finish && m.stamp > 0);
        // a change that moves nothing leaves no note
        doc.apply(Op::Set { uid, field: "name".into(), value: "First".into() }, F).unwrap();
        assert!(doc.moved.is_none());
        // Undo two steps at once: the dates go back, and the note says so
        doc.history(false, 2);
        let u = doc.moved.clone().unwrap();
        assert_eq!((u.count, u.days, u.tasks[0].name.as_str()), (3, -2, "T1"));
        assert!(u.stamp > m.stamp);
        doc.redo();
        assert_eq!(doc.moved.as_ref().map(|m| m.days), Some(2));
        doc.redo();
        assert!(doc.moved.is_none());
    }

    #[test]
    fn a_preview_changes_nothing_and_matches_the_change() {
        let mut p = plan(&[(10, ""), (3, ""), (2, "2")]);
        p.tasks[0].act_start = Some(d(2026, 11, 2));
        p.tasks[0].pct = 50.0;
        p.status = Some(d(2026, 11, 18));
        (p.opts.keep_started, p.opts.keep_unstarted) = (true, true);
        let mut doc = Doc::new(p);
        let before = doc.p.clone();
        let pv = doc.impact(Op::KeepDates { keep: false }, F).unwrap();
        assert_eq!(doc.p, before);
        // every unfinished task moves after the status date, as keep_impact counts them
        assert_eq!(pv.count, crate::io::keep_impact(&doc.p, false, false));
        assert_eq!(pv.count, 3);
        assert!(pv.days > 0);
        doc.apply(Op::KeepDates { keep: false }, F).unwrap();
        let m = doc.moved.clone().unwrap();
        assert_eq!((m.count, m.finish, m.new_finish, m.tasks.clone()), (pv.count, pv.finish, pv.new_finish, pv.tasks.clone()));
        // switching back: the same tasks move back; and doing what is already set moves nothing
        assert_eq!(doc.impact(Op::KeepDates { keep: true }, F).unwrap().days, -pv.days);
        assert_eq!(doc.impact(Op::KeepDates { keep: false }, F).unwrap().count, 0);
        // a status date moved later moves the unstarted work again (Keep Dates off)
        let sd = doc.impact(Op::StatusDate { date: "2026-11-25".into() }, F).unwrap();
        assert!(sd.count >= 2 && sd.days > 0, "{sd:?}");
    }

    #[test]
    fn mirrored_tasks_and_summaries() {
        let mut p = plan(&[(0, ""), (2, ""), (3, "2")]);
        p.tasks[0].name = "Phase".into();
        for t in &mut p.tasks[1..] { t.level = 1 }
        let ext = |kind, s: i64, f: i64| ExtLink { file: "other.dplan".into(), uid: 7, kind, lag: 0, elapsed: false, plan: "Other".into(), code: String::new(), name: "Theirs".into(), start: s, finish: f, pid: String::new(), stale: false };
        let s0 = crate::cal::at(d(2026, 11, 2)) + 480;
        p.tasks[1].ext = vec![ext(LinkType::SS, s0, s0 + 2 * 1440 + 540), ext(LinkType::FF, s0, s0 + 2 * 1440 + 540)];
        p.normalize();
        let mut q = p.clone();
        // the other plan's task now ends two days later: the mirroring task and its successor move, the summary is not listed
        for x in &mut q.tasks[1].ext { x.finish += 2 * 1440 }
        let m = between(&p, &q).unwrap();
        assert_eq!((m.count, m.tasks.iter().map(|t| t.name.as_str()).collect::<Vec<_>>()), (2, vec!["T2", "T3"]));
        assert_eq!(m.tasks[0].start, m.tasks[0].new_start);
        assert_eq!(m.days, 2);
    }

    #[test]
    fn the_list_is_capped_but_all_are_counted() {
        let rows: Vec<(i64, String)> = (0..LIST + 50).map(|i| (1, if i == 0 { String::new() } else { i.to_string() })).collect();
        let r: Vec<(i64, &str)> = rows.iter().map(|(a, b)| (*a, b.as_str())).collect();
        let p = plan(&r);
        let mut q = p.clone();
        q.tasks[0].dur = 2 * 480;
        let m = between(&p, &q).unwrap();
        assert_eq!((m.count, m.tasks.len(), m.tasks[0].name.as_str()), (LIST + 50, LIST, "T1"));
    }
}
