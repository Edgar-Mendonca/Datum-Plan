//! The change record: what changed between two versions of a plan (the last saved file, the plan as
//! opened, a baseline, a closed period, a scenario or another plan file), task by task: tasks added
//! and deleted, dates, durations, links, constraints, progress, resources and cost, each with its old
//! and new value, why a task's dates moved, and the tasks that joined or left the critical path.
//! Tasks are matched by unique ID, then by WBS and name, then by name alone. The record is sorted by
//! effect on the project finish: critical tasks first, then by how far a task's finish moved.
use crate::{cal::{at, date_of, DAY}, fields::Calc, formula::F, model::*, parse, period};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The kinds of change, in the order one task's changes are listed.
pub const KINDS: [&str; 19] = ["Added", "Deleted", "Critical path", "Start", "Finish", "Duration", "Name", "Link added", "Link deleted", "Link changed", "Constraint", "Calendar", "Deadline", "Actual start", "Actual finish", "% complete", "Remaining duration", "Resources", "Cost"]; // i18n

/// The version a plan is compared with: another plan (scheduled), one of its baselines, or one of its
/// closed periods (snapshots).
pub enum Was<'a> { Plan(&'a Calc<'a>), Baseline(u8), Period(&'a Snapshot) }

/// One change of one task. Every change of a task carries the task's finish move (`days`, calendar
/// days, + later), why its dates moved (`why`: "added", "duration", "constraint", "links", "actual",
/// "pred" after task `by`, "status", or ""), whether it joined (1) or left (−1) the critical path, and
/// whether it is critical now.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Entry { pub uid: u32, pub id: String, pub name: String, pub kind: String, pub was: String, pub now: String, pub days: i64, pub why: String, pub by: String, pub cp: i8, pub crit: bool }

/// The whole record: the project finish before and after (yyyy-mm-dd) and the change in working days
/// and calendar days, how many tasks changed, moved, were added or deleted, joined or left the
/// critical path, the count of each kind, every change, the old bars of the tasks that moved (ghost
/// bars: uid, start, finish in days) and a mark per changed task for the Gantt (1 added, 2 later,
/// 3 earlier, 4 changed in place).
#[derive(Clone, Debug, Serialize, PartialEq, Default)]
pub struct Record {
    pub finish: [String; 2], pub finish_var: String, pub days: i64,
    pub tasks: usize, pub moved: usize, pub added: usize, pub deleted: usize, pub entered: usize, pub left: usize,
    pub counts: Vec<(String, usize)>, pub items: Vec<Entry>,
    pub ghost: Vec<(u32, f64, f64)>, pub marks: Vec<(u32, u8)>,
    /// Forecasts past a protected date now.
    pub protect: Vec<crate::protect::Warn>,
}

/// One task of the version compared with: what that version knows of it.
/// A closed period's own calendar, remaining duration and state (0 not started, 1 started, 2
/// finished) are known for periods closed since 0.14.14.
struct Old { uid: u32, j: Option<usize>, name: String, id: String, wbs: String, es: i64, ef: i64, dur: Option<i64>, pct: Option<f64>, cost: Option<f64>, crit: Option<bool>, leaf: bool, more: Option<(String, i64, u8)> }

/// A task's ID as the window shows it: its activity ID, else its row number.
fn id_of(c: &Calc, i: usize) -> String { let t = &c.p.tasks[i]; if t.code.is_empty() { c.text(i, "id") } else { t.code.clone() } }

/// A start (or finish) as the plan's dates read: a finish at midnight is the day before.
fn day_text(c: &Calc, t: i64, fin: bool) -> String { date_of(if fin && t.rem_euclid(DAY) == 0 { t - 1 } else { t }).format(&c.fmt).to_string() }

/// The calendar day of a finish.
fn fday(t: i64) -> i64 { (t - 1).div_euclid(DAY) }

/// The record of what changed from `was` to `now`.
pub fn record(was: Was, now: &Calc) -> Record {
    let (p, s) = (now.p, &now.s);
    let n = p.tasks.len();
    // The version compared with, task by task.
    let olds: Vec<Old> = match &was {
        Was::Plan(o) => (0..o.p.tasks.len()).map(|j| { let t = &o.p.tasks[j]; Old { uid: t.uid, j: Some(j), name: t.name.clone(), id: id_of(o, j), wbs: o.wbs[j].clone(), es: o.s.es[j], ef: o.s.ef[j], dur: Some(t.dur), pct: Some(t.pct), cost: Some(o.l.cost[j]), crit: Some(o.s.critical(o.p, j)), leaf: !o.s.summary[j], more: None } }).collect(),
        Was::Baseline(b) => (0..n).filter_map(|i| { let t = &p.tasks[i]; let x = t.bls.get(b)?; Some(Old { uid: t.uid, j: None, name: t.name.clone(), id: id_of(now, i), wbs: String::new(), es: x.start, ef: x.finish, dur: Some(x.dur), pct: None, cost: Some(x.cost), crit: None, leaf: !s.summary[i], more: None }) }).collect(),
        Was::Period(sn) => {
            let known = sn.rows.iter().any(|r| r.crit);
            let full = !sn.hash.is_empty();
            let at = |uid: u32| now.id_of.get(&uid).map(|k| k - 1);
            sn.rows.iter().map(|r| { let k = at(r.uid); Old { more: full.then(|| (r.cal.clone(), r.rem, r.st)), uid: r.uid, j: None, name: k.map_or(format!("#{}", r.uid), |k| p.tasks[k].name.clone()), id: k.map_or(String::new(), |k| id_of(now, k)), wbs: String::new(), es: r.start, ef: r.finish, dur: None, pct: Some(r.pct), cost: Some(r.cost), crit: known.then_some(r.crit), leaf: k.is_none_or(|k| !s.summary[k]) } }).collect()
        }
    };
    let old_plan = match &was { Was::Plan(o) => Some(*o), _ => None };
    // Matching: by unique ID; then, for another plan, by WBS and name, then by name alone (one each side).
    let by_uid: HashMap<u32, usize> = olds.iter().enumerate().map(|(k, o)| (o.uid, k)).collect();
    let mut of: Vec<Option<usize>> = p.tasks.iter().map(|t| by_uid.get(&t.uid).copied()).collect();
    let mut used = vec![false; olds.len()];
    for k in of.iter().flatten() { used[*k] = true }
    if old_plan.is_some() {
        for wbs in [true, false] {
            let key = |w: &str, name: &str| format!("{}\u{1}{}", if wbs { w } else { "" }, name.trim().to_lowercase());
            let mut free: HashMap<String, Vec<usize>> = HashMap::new();
            for (k, o) in olds.iter().enumerate().filter(|(k, _)| !used[*k]) { free.entry(key(&o.wbs, &o.name)).or_default().push(k) }
            let mut want: HashMap<String, Vec<usize>> = HashMap::new();
            for i in (0..n).filter(|&i| of[i].is_none()) { want.entry(key(&now.wbs[i], &p.tasks[i].name)).or_default().push(i) }
            for (k, is) in want {
                if let (Some(ks), [i]) = (free.get(&k), is.as_slice()) { if let [o] = ks.as_slice() { of[*i] = Some(*o); used[*o] = true } }
            }
        }
    }
    // An old task's uid as the plan has it now (for links).
    let remap: HashMap<u32, u32> = (0..n).filter_map(|i| of[i].map(|k| (olds[k].uid, p.tasks[i].uid))).collect();
    let hold = p.status.map_or(i64::MAX, |d| at(d) + DAY);
    let drv = std::cell::OnceCell::new();
    let money = |i: usize, v: f64| now.format(i, "cost", &F::Num(v));
    let link_text = |c: &Calc, l: &Link, pred: Option<usize>| {
        let who = pred.map_or(format!("#{}", l.pred), |k| format!("{} {}", id_of(c, k), c.p.tasks[k].name));
        let lag = if l.lag == 0 { String::new() } else if l.pct { format!(" {:+}%", l.lag) } else { format!(" {}{}", if l.lag > 0 { "+" } else { "" }, parse::fmt_dur(l.lag, Unit::D, c.p.day_min)) };
        format!("{who}: {:?}{lag}{}", l.kind, if l.elapsed { " (elapsed)" } else { "" })
    };
    let rank = |k: &str| KINDS.iter().position(|x| *x == k).unwrap_or(99);
    // Each task's changes, with the key it is sorted by: (critical, −|days|, plan order).
    let mut groups: Vec<((u8, i64, usize), Vec<Entry>)> = vec![];
    let (mut ghost, mut marks) = (vec![], vec![]);
    let (mut moved, mut added, mut entered, mut left) = (0, 0, 0, 0);
    for i in 0..n {
        let t = &p.tasks[i];
        let (leaf, crit) = (!s.summary[i], s.critical(p, i));
        let mut es: Vec<(&str, String, String)> = vec![];
        let Some(k) = of[i] else {
            es.push(("Added", String::new(), format!("{} → {}", now.text(i, "start"), now.text(i, "finish"))));
            added += 1;
            marks.push((t.uid, 1));
            let e = Entry { uid: t.uid, id: id_of(now, i), name: t.name.clone(), kind: "Added".into(), was: String::new(), now: es[0].2.clone(), days: 0, why: "added".into(), by: String::new(), cp: 0, crit };
            groups.push(((if crit { 0 } else { 2 }, 0, i), vec![e]));
            continue;
        };
        let o = &olds[k];
        if o.name != t.name { es.push(("Name", o.name.clone(), t.name.clone())) }
        let both = leaf && o.leaf;
        let (dates, days) = (both && (o.es, o.ef) != (s.es[i], s.ef[i]), if both { fday(s.ef[i]) - fday(o.ef) } else { 0 });
        if both && o.es != s.es[i] { es.push(("Start", day_text(now, o.es, false), now.text(i, "start"))) }
        if both && o.ef != s.ef[i] { es.push(("Finish", day_text(now, o.ef, true), now.text(i, "finish"))) }
        if both && o.dur.is_some_and(|d| d != t.dur) {
            let was = match (old_plan, o.j) { (Some(c), Some(j)) => c.text(j, "dur"), _ => now.format(i, "dur", &F::Num(o.dur.unwrap_or(0) as f64)) };
            es.push(("Duration", was, now.text(i, "dur")));
        }
        if let (Some(c), Some(j)) = (old_plan, o.j) {
            let ot = &c.p.tasks[j];
            let preds: Vec<Link> = ot.preds.iter().map(|l| Link { pred: remap.get(&l.pred).copied().unwrap_or(l.pred), ..l.clone() }).collect();
            for (l, x) in t.preds.iter().map(|l| (l, preds.iter().zip(&ot.preds).find(|(x, _)| x.pred == l.pred))) {
                match x {
                    None => es.push(("Link added", String::new(), link_text(now, l, p.idx(l.pred)))),
                    Some((x, xo)) if x != l => es.push(("Link changed", link_text(c, xo, c.p.idx(xo.pred)), link_text(now, l, p.idx(l.pred)))),
                    _ => {}
                }
            }
            for (_, xo) in preds.iter().zip(&ot.preds).filter(|(x, _)| !t.preds.iter().any(|l| l.pred == x.pred)) { es.push(("Link deleted", link_text(c, xo, c.p.idx(xo.pred)), String::new())) }
            let cons = |c: &Calc, k: usize| { let d = c.text(k, "cdate"); format!("{}{}", c.text(k, "ctype"), if d.is_empty() { String::new() } else { format!(" {d}") }) };
            if (ot.constraint, ot.cdate) != (t.constraint, t.cdate) { es.push(("Constraint", cons(c, j), cons(now, i))) }
            if ot.cal != t.cal { es.push(("Calendar", c.text(j, "cal"), now.text(i, "cal"))) }
            if ot.deadline != t.deadline { es.push(("Deadline", c.text(j, "deadline"), now.text(i, "deadline"))) }
            if ot.act_start != t.act_start { es.push(("Actual start", c.text(j, "astart"), now.text(i, "astart"))) }
            if ot.act_finish != t.act_finish { es.push(("Actual finish", c.text(j, "afinish"), now.text(i, "afinish"))) }
            let (a, b) = (parse::fmt_res(&ot.res, c.p), parse::fmt_res(&t.res, p));
            if leaf && a != b { es.push(("Resources", a, b)) }
        }
        if leaf && o.pct.is_some_and(|x| (x - t.pct).abs() > 1e-9) { es.push(("% complete", format!("{}%", o.pct.unwrap_or(0.0)), format!("{}%", t.pct))) }
        if let (Some((cal, rem, st)), true) = (&o.more, leaf) {
            let mine = t.cal.clone().unwrap_or_default();
            if *cal != mine { es.push(("Calendar", if cal.is_empty() { p.calendar.clone() } else { cal.clone() }, now.text(i, "cal"))) }
            let r = remaining(now, i);
            if *rem != r { es.push(("Remaining duration", parse::fmt_dur(*rem, Unit::D, p.day_min), parse::fmt_dur(r, Unit::D, p.day_min))) }
            if *st == 0 && t.act_start.is_some() { es.push(("Actual start", String::new(), now.text(i, "astart"))) }
            if *st < 2 && t.act_finish.is_some() { es.push(("Actual finish", String::new(), now.text(i, "afinish"))) }
            if *st > 0 && t.act_start.is_none() { es.push(("Actual start", "Started".into(), String::new())) } // i18n
        }
        if leaf && o.cost.is_some_and(|x| (x - now.l.cost[i]).abs() >= 0.005) { es.push(("Cost", money(i, o.cost.unwrap_or(0.0)), money(i, now.l.cost[i]))) }
        let cp = match o.crit { Some(c) if leaf && c != crit => if crit { 1 } else { -1 }, _ => 0 };
        if cp != 0 { es.push(("Critical path", (if cp > 0 { "Not critical" } else { "Critical" }).into(), (if cp > 0 { "Critical" } else { "Not critical" }).into())) } // i18n
        if es.is_empty() { continue }
        entered += usize::from(cp > 0);
        left += usize::from(cp < 0);
        let has = |k: &str| es.iter().any(|e| e.0 == k);
        let (why, by) = if !dates { ("", String::new()) } else if has("Duration") { ("duration", String::new()) } else if has("Constraint") { ("constraint", String::new()) }
            else if has("Link added") || has("Link changed") || has("Link deleted") { ("links", String::new()) } else { period::why_by(p, s, i, hold, drv.get_or_init(|| period::driving(s))) };
        if dates {
            moved += 1;
            ghost.push((t.uid, o.es as f64 / DAY as f64, o.ef as f64 / DAY as f64));
        }
        marks.push((t.uid, if !dates { 4 } else if days > 0 || (days == 0 && s.es[i] > o.es) { 2 } else { 3 }));
        es.sort_by_key(|e| rank(e.0));
        let (id, name) = (id_of(now, i), t.name.clone());
        let list = es.into_iter().map(|(kind, was, nw)| Entry { uid: t.uid, id: id.clone(), name: name.clone(), kind: kind.into(), was, now: nw, days, why: why.into(), by: by.clone(), cp, crit }).collect();
        groups.push(((if crit || cp != 0 { 0 } else { 1 }, -days.abs(), i), list));
    }
    // Deleted: in the version compared with, not in the plan (after the plan's own tasks).
    let deleted: Vec<usize> = (0..olds.len()).filter(|&k| !used[k] && !of.contains(&Some(k))).collect();
    for (m, &k) in deleted.iter().enumerate() {
        let o = &olds[k];
        let was = match (old_plan, o.j) { (Some(c), Some(j)) => format!("{} → {}", c.text(j, "start"), c.text(j, "finish")), _ => format!("{} → {}", day_text(now, o.es, false), day_text(now, o.ef, true)) };
        groups.push(((2, 0, n + m), vec![Entry { uid: o.uid, id: o.id.clone(), name: o.name.clone(), kind: "Deleted".into(), was, now: String::new(), days: 0, why: String::new(), by: String::new(), cp: 0, crit: false }]));
    }
    groups.sort_by_key(|g| g.0);
    let tasks = groups.len();
    let items: Vec<Entry> = groups.into_iter().flat_map(|g| g.1).collect();
    let counts = KINDS.iter().map(|k| (k.to_string(), items.iter().filter(|c| c.kind == *k).count())).filter(|x| x.1 > 0).collect();
    // The project finish before and after.
    let a = match &was {
        Was::Plan(o) => o.s.finish,
        Was::Baseline(_) => olds.iter().filter(|o| o.leaf).map(|o| o.ef).max().unwrap_or(s.finish),
        Was::Period(sn) => sn.finish,
    };
    let b = s.finish;
    let pc = &s.cals[p.calendars.iter().position(|c| c.name == p.calendar).unwrap_or(0)];
    let var = if b >= a { pc.between(a, b) } else { -pc.between(b, a) };
    Record { finish: [date_of(a - 1).to_string(), date_of(b - 1).to_string()], finish_var: parse::fmt_dur(var, Unit::D, p.day_min), days: fday(b) - fday(a),
        tasks, moved, added, deleted: deleted.len(), entered, left, counts, items, ghost, marks, protect: crate::protect::warnings(now) }
}

/// A task's remaining duration, working minutes (as the Remaining Duration column).
pub fn remaining(c: &Calc, i: usize) -> i64 { match c.val(i, "rem") { F::Num(n) => n as i64, _ => 0 } }

/// A task's state: 0 not started, 1 started, 2 finished.
pub fn state(t: &Task) -> u8 { if t.act_finish.is_some() { 2 } else { u8::from(t.act_start.is_some()) } }

/// Why a task's dates moved, in words (for a sheet or a workbook).
pub fn why_text(e: &Entry) -> String {
    match e.why.as_str() {
        "added" => "New task".into(), "duration" => "Its duration".into(), "constraint" => "Its constraint".into(), "links" => "Its links".into(), // i18n
        "actual" => "Its actual dates".into(), "pred" => format!("After {}", e.by), "status" => "Held at the status date".into(), _ => String::new(), // i18n
    }
}

/// The record as a new sheet: a title, a line with the finish, then a table (heading row with filter
/// buttons) of every change, named so it does not clash with the plan's sheets.
pub fn sheet(items: &[Entry], title: &str, p: &Project) -> SheetData {
    let taken = |n: &str| p.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n));
    let name = (1..).map(|i| if i == 1 { "Changes".to_string() } else { format!("Changes {i}") }).find(|n| !taken(n)).unwrap_or_default();
    let mut s = SheetData { name, ..Default::default() };
    s.cells.insert("A1".into(), title.into());
    s.style.insert("A1".into(), "b;z:14;c:#0C1A2B".into());
    let heads = ["Change", "Activity ID", "Task", "Was", "Now", "Finish moved (days)", "Why", "Critical now"];
    let col = |c: usize| (b'A' + c as u8) as char;
    for (c, h) in heads.iter().enumerate() { s.cells.insert(format!("{}3", col(c)), (*h).into()); }
    for (r, e) in items.iter().enumerate() {
        let row = r + 4;
        // Text that reads as a number or a formula stays text.
        let txt = |v: &str| if v.starts_with(['=', '+', '-', '@']) || v.trim().parse::<f64>().is_ok() { format!("'{v}") } else { v.to_string() };
        let vals = [txt(&e.kind), txt(&e.id), txt(&e.name), txt(&e.was), txt(&e.now), e.days.to_string(), why_text(e), (if e.crit { "Yes" } else { "No" }).into()];
        for (c, v) in vals.into_iter().enumerate() { if !v.is_empty() { s.cells.insert(format!("{}{row}", col(c)), v); } }
    }
    s.widths.extend([(0, 110), (1, 90), (2, 260), (3, 200), (4, 200), (5, 110), (6, 200), (7, 90)]);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    fn d(y: i32, m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, day).unwrap() }
    const D: i64 = 480;
    /// Tasks of (working days, predecessors by ID) from Monday 2 Nov 2026.
    fn plan(rows: &[(i64, &str)]) -> Project {
        let mut p = Project::new("T", d(2026, 11, 2));
        for (i, &(dur, _)) in rows.iter().enumerate() { let t = p.new_task(&format!("T{}", i + 1), 0, dur * D); p.tasks.push(t) }
        let ids: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
        for (t, &(_, pr)) in p.tasks.iter_mut().zip(rows) { t.preds = parse::preds(pr, &ids, D).unwrap() }
        p
    }
    fn calc(p: &Project) -> Calc<'_> { Calc::new(p, "%Y-%m-%d", d(2026, 11, 2)) }
    fn kinds(r: &Record, uid: u32) -> Vec<&str> { r.items.iter().filter(|e| e.uid == uid).map(|e| e.kind.as_str()).collect() }

    #[test]
    fn the_record_lists_every_kind_with_old_and_new_and_why() {
        // T1 5d → T2 3d → T3 2d (critical); T4 1d on its own
        let old = plan(&[(5, ""), (3, "1"), (2, "2"), (1, "")]);
        let mut new = old.clone();
        let u: Vec<u32> = new.tasks.iter().map(|t| t.uid).collect();
        new.tasks[0].dur = 8 * D;
        new.tasks[0].act_start = Some(d(2026, 11, 2));
        new.tasks[0].pct = 20.0;
        new.tasks[3].preds = parse::preds("1SS", &u, D).unwrap();
        new.tasks[3].constraint = Constraint::SNET;
        new.tasks[3].cdate = Some(d(2026, 11, 30));
        new.resources.push(Resource { uid: 1, name: "Crew".into(), ..Default::default() });
        new.tasks[1].res = vec![Assign { res: 1, units: 1.0, ..Default::default() }];
        let gone = new.tasks.remove(2).uid;
        let extra = new.new_task("Extra", 0, D);
        let xu = extra.uid;
        new.tasks.push(extra);
        let r = record(Was::Plan(&calc(&old)), &calc(&new));
        assert_eq!(kinds(&r, u[0]), ["Critical path", "Finish", "Duration", "Actual start", "% complete"]);
        let f = r.items.iter().find(|e| e.uid == u[0] && e.kind == "Finish").unwrap();
        assert_eq!((f.was.as_str(), f.now.as_str(), f.days, f.why.as_str()), ("2026-11-06", "2026-11-11", 5, "duration"));
        // T2 moves after T1 (its driving predecessor) and gets a resource; T4 gets a link and a constraint
        let t2 = r.items.iter().find(|e| e.uid == u[1] && e.kind == "Finish").unwrap();
        assert_eq!((t2.why.as_str(), t2.by.as_str()), ("pred", "T1"));
        assert!(kinds(&r, u[1]).contains(&"Resources"));
        assert!(kinds(&r, u[3]).contains(&"Link added") && kinds(&r, u[3]).contains(&"Constraint"), "{:?}", kinds(&r, u[3]));
        assert_eq!(r.items.iter().find(|e| e.uid == u[3] && e.kind == "Finish").unwrap().why, "constraint");
        // added and deleted, counted; the finish before and after
        assert_eq!((kinds(&r, xu), kinds(&r, gone)), (vec!["Added"], vec!["Deleted"]));
        assert_eq!((r.added, r.deleted), (1, 1));
        assert_eq!(r.finish, ["2026-11-13".to_string(), "2026-11-30".to_string()]);
        assert_eq!(r.days, 17);
        // T4 joined the critical path (its constraint now drives the finish); T3 is gone
        let cp = r.items.iter().find(|e| e.kind == "Critical path" && e.cp > 0).unwrap();
        assert_eq!((cp.uid, cp.was.as_str(), cp.now.as_str()), (u[3], "Not critical", "Critical"));
        // T1 and T2 no longer drive the finish
        assert_eq!((r.entered, r.left), (1, 2));
        // ghost bars for the tasks that moved, marks for the Gantt
        assert!(r.ghost.iter().any(|g| g.0 == u[0]) && !r.ghost.iter().any(|g| g.0 == xu));
        assert!(r.marks.contains(&(xu, 1)) && r.marks.contains(&(u[1], 2)));
        // the same plan: nothing
        let same = record(Was::Plan(&calc(&old)), &calc(&old));
        assert!(same.items.is_empty() && same.tasks == 0 && same.days == 0);
    }

    #[test]
    fn sorted_by_effect_on_the_finish_critical_first() {
        // T1 → T2 critical; T3 short with lots of float
        let old = plan(&[(5, ""), (5, "1"), (1, "")]);
        let mut new = old.clone();
        new.tasks[2].dur = 4 * D; // moves 3 days, not critical
        new.tasks[1].dur = 6 * D; // moves 1 day, critical
        let r = record(Was::Plan(&calc(&old)), &calc(&new));
        let order: Vec<u32> = r.items.iter().map(|e| e.uid).collect();
        assert_eq!(order.first(), Some(&new.tasks[1].uid), "the critical task first: {:?}", r.items);
        assert_eq!(order.last(), Some(&new.tasks[2].uid));
        // a task's changes stay together, in the order of KINDS
        assert_eq!(kinds(&r, new.tasks[1].uid), ["Finish", "Duration"]);
    }

    #[test]
    fn another_file_is_matched_by_wbs_and_name_when_ids_differ() {
        let old = plan(&[(5, ""), (3, "1")]);
        let mut new = plan(&[(5, ""), (4, "1")]);
        // the same tasks under other unique IDs (another program's export)
        for t in new.tasks.iter_mut() { t.uid += 100 }
        let u: Vec<u32> = new.tasks.iter().map(|t| t.uid).collect();
        new.tasks[1].preds[0].pred = u[0];
        new.next_uid = 200;
        let r = record(Was::Plan(&calc(&old)), &calc(&new));
        assert_eq!((r.added, r.deleted), (0, 0), "{:?}", r.items);
        // the link reads as the same link; only T2's duration and finish changed
        assert_eq!(kinds(&r, u[1]), ["Finish", "Duration"]);
        assert!(kinds(&r, u[0]).is_empty());
        // a renamed task in another WBS place is still found by name alone, when the name is unique
        let mut moved = new.clone();
        moved.tasks[1].name = "T2".into();
        let r = record(Was::Plan(&calc(&old)), &calc(&moved));
        assert_eq!(r.added, 0);
    }

    #[test]
    fn against_a_baseline_and_a_closed_period() {
        let mut doc = crate::doc::Doc::new(plan(&[(5, ""), (3, "1")]));
        doc.apply(crate::doc::Op::Baseline { uids: vec![], clear: false, n: 0 }, "%Y-%m-%d").unwrap();
        doc.apply(crate::doc::Op::Snapshot { label: "Week 1".into(), comment: String::new() }, "%Y-%m-%d").unwrap();
        let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
        doc.apply(crate::doc::Op::Set { uid: u[0], field: "dur".into(), value: "7d".into() }, "%Y-%m-%d").unwrap();
        doc.apply(crate::doc::Op::Set { uid: u[1], field: "pct".into(), value: "0".into() }, "%Y-%m-%d").unwrap();
        // the plan as opened stays as it was before the first change, whatever came after
        assert!(doc.opened().tasks[0].bls.is_empty() && doc.opened().tasks[0].dur == 5 * D && doc.opened().snapshots.is_empty());
        assert_eq!(record(Was::Plan(&calc(doc.opened())), &calc(&doc.p)).items.iter().filter(|e| e.kind == "Duration").count(), 1);
        let mut p = doc.p.clone();
        let t = p.new_task("Late add", 0, D);
        p.tasks.push(t);
        let c = calc(&p);
        let b = record(Was::Baseline(0), &c);
        // durations against the baseline's, the new task added since, nothing deleted (a baseline lives on the tasks)
        assert_eq!(kinds(&b, u[0]), ["Finish", "Duration"]);
        assert_eq!(b.items.iter().find(|e| e.kind == "Duration").map(|e| (e.was.as_str(), e.now.as_str())), Some(("5 days", "7 days")));
        assert_eq!((b.added, b.deleted, b.days), (1, 0, 2));
        // the closed period: dates, % complete and critical path as they were; a task gone since is deleted
        p.tasks.retain(|t| t.uid != u[1]);
        let c = calc(&p);
        let w = record(Was::Period(&doc.p.snapshots[0]), &c);
        assert_eq!(w.deleted, 1);
        assert!(w.items.iter().any(|e| e.uid == u[1] && e.kind == "Deleted" && e.name == "#".to_string() + &u[1].to_string()));
        // its remaining work grew with its duration (periods closed since 0.14.14 keep it)
        assert_eq!(kinds(&w, u[0]), ["Finish", "Remaining duration"]);
        assert_eq!(w.finish[0], "2026-11-11");
    }

    #[test]
    fn the_sheet_holds_the_record_as_a_table() {
        let old = plan(&[(5, ""), (3, "1")]);
        let mut new = old.clone();
        new.tasks[0].dur = 6 * D;
        new.tasks[1].name = "=Danger".into();
        let r = record(Was::Plan(&calc(&old)), &calc(&new));
        let s = sheet(&r.items, "Changes against Plan.dplan", &new);
        assert_eq!((s.name.as_str(), s.cells["A1"].as_str(), s.cells["C3"].as_str()), ("Changes", "Changes against Plan.dplan", "Task"));
        assert_eq!(s.cells["A4"], r.items[0].kind);
        // text that would read as a formula stays text
        assert!(s.cells.values().any(|v| v == "'=Danger"));
        let mut q = new.clone();
        q.sheets.push(s);
        assert_eq!(sheet(&[], "", &q).name, "Changes 2");
    }
}
