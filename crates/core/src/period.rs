//! Update Period: the guided update of one reporting period. The next status date (`propose`), the
//! tasks due or under way by it (`start`), the checks before applying (`check`), the update itself as
//! one operation (`apply`, behind `Op::UpdatePeriod`, so one Undo step) and what it did (`result`, a
//! `PeriodResult` that a compare view can reuse).
use crate::{cal::{at, date_of, DAY}, doc::{self, Op}, impact::{self, Dates, Moved}, model::*, sched};
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

/// At most this many tasks are listed for a period (all are counted).
pub const LIST: usize = 1000;

/// The period's length: a month when the last two closed periods are 25 days or more apart, else a week.
pub fn kind_of(p: &Project) -> &'static str {
    let mut d: Vec<NaiveDate> = p.snapshots.iter().filter_map(|s| s.date).collect();
    d.sort_unstable();
    match d.as_slice() { [.., a, b] if (*b - *a).num_days() >= 25 => "month", _ => "week" }
}

/// The last period end: the later of the last closed period and the status date.
pub fn last_end(p: &Project) -> Option<NaiveDate> { p.snapshots.iter().filter_map(|s| s.date).chain(p.status).max() }

/// The first period end after `from`, by the plan's Reporting Periods (the week's last day, the month's close day).
pub fn next_end(p: &Project, from: NaiveDate, kind: &str) -> NaiveDate {
    if kind == "month" {
        let close = |y: i32, m: u32| {
            let len = NaiveDate::from_ymd_opt(y + i32::from(m == 12), m % 12 + 1, 1).and_then(|d| d.pred_opt()).map_or(28, |d| d.day());
            NaiveDate::from_ymd_opt(y, m, if p.periods.month_end == 0 { len } else { u32::from(p.periods.month_end).min(len) }).unwrap_or(from)
        };
        let here = close(from.year(), from.month());
        if here > from { return here }
        return if from.month() == 12 { close(from.year() + 1, 1) } else { close(from.year(), from.month() + 1) };
    }
    let ahead = (i64::from(p.periods.week_end.min(6)) - i64::from(from.weekday().num_days_from_monday()) + 6).rem_euclid(7) + 1;
    from + Duration::days(ahead)
}

/// The status date to propose: the next period end after the last one; with none yet, the last period
/// end on or before `today` (and not before the project's first one).
pub fn propose(p: &Project, kind: &str, today: NaiveDate) -> NaiveDate {
    if let Some(last) = last_end(p) { return next_end(p, last, kind) }
    let mut d = next_end(p, p.start.pred_opt().unwrap_or(p.start), kind);
    for _ in 0..5000 { let n = next_end(p, d, kind); if n > today { break } d = n }
    d
}

/// A task due or under way in the period: its planned dates as the plan has them without a status date
/// (capped at the new status date, as the dates to propose), what is recorded now and the % planned by then.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Row { pub uid: u32, pub id: String, pub name: String, pub start: NaiveDate, pub finish: NaiveDate, pub astart: Option<NaiveDate>, pub afinish: Option<NaiveDate>, pub pct: f64, pub plan_pct: f64,
    /// "none", "started" or "done": as recorded now.
    pub state: String,
    /// Timesheet hours booked up to the date, the first day with hours and the % they give (hours ÷
    /// planned hours, below 100), when the task has hours.
    #[serde(skip_serializing_if = "Option::is_none")] pub hours: Option<(f64, NaiveDate, f64)> }

/// The guided update's first page: the date proposed (or chosen), the period's length, the last period
/// end and the current status date, whether unstarted work stays on its dates (Keep Dates), and the tasks.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Start { pub date: NaiveDate, pub kind: String, pub last: Option<NaiveDate>, pub status: Option<NaiveDate>, pub keep: bool, pub count: usize, pub tasks: Vec<Row> }

/// The tasks to update by `date`: planned to start by then and not finished before the current status
/// date, or started and not finished; in plan order. A task that mirrors another plan's is left out.
pub fn start(p: &Project, today: NaiveDate, kind: Option<&str>, date: Option<NaiveDate>) -> Result<Start, String> {
    let kind = match kind { Some("month") => "month", Some("week") => "week", _ => kind_of(p) };
    let date = date.unwrap_or_else(|| propose(p, kind, today));
    let s = sched::schedule(&Project { status: None, ..p.clone() })?;
    let dd = at(date) + DAY;
    let mut tasks = vec![];
    let mut count = 0;
    let booked = if p.hours.rows.is_empty() { Default::default() } else { p.hours.per_task(date) };
    let hours = |t: &Task| booked.get(&t.uid).and_then(|&(h, f)| { let plan = crate::timesheet::planned_work(p, t) / 60.0; Some((h, f?, if plan > 0.0 { round_pct(h / plan * 100.0).min(99.0) } else { t.pct })) }).filter(|x| x.0 > 0.0);
    for (i, t) in p.tasks.iter().enumerate() {
        if s.summary[i] || s.off[i] || sched::mirrored(t).is_some() { continue }
        let open = t.act_finish.is_none_or(|f| p.status.is_some_and(|st| f > st));
        // (a start at the end of a day's work is the next working morning)
        let es = if t.dur > 0 { s.cals[s.ci[i]].next_start(s.es[i]) } else { s.es[i] };
        if !open || !(es < dd || t.act_start.is_some()) { continue }
        count += 1;
        if tasks.len() >= LIST { continue }
        let st = date_of(es).min(date);
        tasks.push(Row { uid: t.uid, id: t.code.clone(), name: t.name.clone(), start: st, finish: date_of((s.ef[i] - 1).max(s.es[i])).min(date).max(st), astart: t.act_start, afinish: t.act_finish,
            pct: t.pct, plan_pct: doc::planned_pct(p, &s, i, dd), state: state(t).into(), hours: hours(t) });
    }
    Ok(Start { date, kind: kind.into(), last: last_end(p), status: p.status, keep: p.opts.keep_unstarted, count, tasks })
}

fn state(t: &Task) -> &'static str { if t.act_finish.is_some() { "done" } else if t.act_start.is_some() { "started" } else { "none" } }

/// What happened to one task: "none" (not started), "started" (with its start and %) or "done" (with
/// its start and finish). Dates left out take the planned ones, capped at the status date.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Entry { pub uid: u32, pub state: String, pub start: Option<NaiveDate>, pub finish: Option<NaiveDate>, pub pct: Option<f64> }

/// The whole update: the new status date, the tasks' entries, and the answers to the checks.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct PeriodUpdate {
    pub date: NaiveDate,
    pub rows: Vec<Entry>,
    /// Actual dates after the status date: "cap" (use the status date) or "keep".
    pub future: String,
    /// Unstarted work that should have started by the date: "move" (to start after the status date) or "leave".
    pub late: String,
    /// Close the period with this label; none leaves it open.
    pub close: Option<String>,
    /// The timesheet's hours up to the date become the actual work of the tasks in the update that have hours.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hours: bool,
    /// Check the threshold rules at the new status date (see `issues`), before the period is closed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub issues: bool,
}

/// A task a check names, with the date in question.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Flag { pub uid: u32, pub name: String, pub date: Option<NaiveDate> }

/// The checks before applying: actual dates after the status date, actual dates an entry would wipe,
/// unstarted work that should have started (and, moving it, how many tasks take a Start No Earlier
/// Than and how many keep a constraint of their own), and whether unstarted work stays on its dates.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Checks { pub future: Vec<Flag>, pub wipes: Vec<Flag>, pub late: Vec<Flag>, pub adds: usize, pub keeps: usize, pub keep: bool }

pub fn check(p: &Project, u: &PeriodUpdate) -> Result<Checks, String> {
    let mut c = Checks { keep: p.opts.keep_unstarted, ..Default::default() };
    let at = index(p);
    for e in &u.rows {
        let i = at(e.uid).ok_or("A task in the update is no longer in the plan.")?;
        let t = &p.tasks[i];
        let flag = |date| Flag { uid: t.uid, name: t.name.clone(), date };
        match e.state.as_str() {
            "none" => if t.act_start.is_some() || t.pct > 0.0 { c.wipes.push(flag(t.act_start)) },
            _ => if let Some(d) = after(e.start.into_iter().chain(if e.state == "done" { e.finish } else { None }), u.date) { c.future.push(flag(Some(d))) },
        }
    }
    // The plan as the entries leave it: which unstarted work should have started by the date.
    let mut q = p.clone();
    entries(&mut q, &Project { status: None, ..p.clone() }, u)?;
    let next = u.date.succ_opt().ok_or("Date out of range.")?;
    let due = doc::reschedule_due(&q, u.date)?;
    // Their planned starts, from one schedule of the plan without a status date.
    let planned = if due.is_empty() { None } else { sched::schedule(&Project { status: None, ..q.clone() }).ok() };
    for i in due {
        let t = &q.tasks[i];
        let es = planned.as_ref().map(|s| date_of(s.es[i]));
        c.late.push(Flag { uid: t.uid, name: t.name.clone(), date: es });
        if !doc::can_hold(t) { c.keeps += 1 } else if !(t.constraint == Constraint::SNET && t.cdate.is_some_and(|d| d >= next)) { c.adds += 1 }
    }
    Ok(c)
}

/// Task index by uid (one map for all the update's rows, not a search per row).
fn index(p: &Project) -> impl Fn(u32) -> Option<usize> {
    let map: std::collections::HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    move |uid| map.get(&uid).copied()
}

/// The latest of `dates` after the status date `date`: an actual date in the future.
fn after(dates: impl IntoIterator<Item = NaiveDate>, date: NaiveDate) -> Option<NaiveDate> { dates.into_iter().filter(|&d| d > date).max() }

/// Actual starts and finishes typed in the task sheet (uid, "astart" or "afinish", text) that fall after
/// the status date, by the same test as Update Period's check: the window asks whether to use the status
/// date, keep the date or cancel. Nothing without a status date; text that is not a date is left to the edit.
pub fn future_actuals(p: &Project, cells: &[(u32, String, String)], fmt: &str) -> Vec<Flag> {
    let Some(sd) = p.status else { return vec![] };
    cells.iter().filter(|c| matches!(c.1.as_str(), "astart" | "afinish")).filter_map(|(uid, _, v)| {
        let t = &p.tasks[p.idx(*uid)?];
        after(crate::parse::date_in(v.trim(), fmt).ok(), sd).map(|d| Flag { uid: *uid, name: t.name.clone(), date: Some(d) })
    }).take(1000).collect()
}

/// The entries alone: actual dates, % complete and Progress Assumed cleared, with the planned dates
/// of `planned` (the plan without a status date) where a date is left out.
fn entries(p: &mut Project, planned: &Project, u: &PeriodUpdate) -> Result<(), String> {
    if u.rows.is_empty() { return Ok(()) }
    let s = sched::schedule(planned)?;
    let at = index(p);
    let cap = |d: NaiveDate| if u.future == "keep" { d } else { d.min(u.date) };
    for e in &u.rows {
        let i = at(e.uid).ok_or("A task in the update is no longer in the plan.")?;
        if s.summary[i] { return Err(format!("“{}” is a summary: its progress rolls up from its tasks.", p.tasks[i].name)) }
        if let Some(x) = sched::mirrored(&p.tasks[i]).and(p.tasks[i].ext.first()) { return Err(format!("This task's progress comes from “{}” in {}: update it there, then Project › Update Links.", x.name, x.plan)) }
        let es = if p.tasks[i].dur > 0 { s.cals[s.ci[i]].next_start(s.es[i]) } else { s.es[i] };
        let (ps, pf) = (date_of(es).min(u.date), date_of((s.ef[i] - 1).max(s.es[i])).min(u.date));
        let t = &mut p.tasks[i];
        match e.state.as_str() {
            "none" => (t.act_start, t.act_finish, t.pct) = (None, None, 0.0),
            "started" => {
                let pct = e.pct.unwrap_or(t.pct);
                if !(0.0..100.0).contains(&pct) { return Err(format!("“{}”: a task under way is 0 to 99.99 % complete; mark it Finished at 100 %.", t.name)) }
                (t.act_start, t.act_finish, t.pct) = (Some(cap(e.start.or(t.act_start).unwrap_or(ps))), None, round_pct(pct).min(99.99));
            }
            "done" => {
                let st = cap(e.start.or(t.act_start).unwrap_or(ps));
                (t.act_start, t.act_finish, t.pct) = (Some(st), Some(cap(e.finish.or(t.act_finish).unwrap_or(pf)).max(st)), 100.0);
            }
            x => return Err(format!("Unknown progress state: {x}.")),
        }
        t.assumed = false;
    }
    Ok(())
}

/// Applies the update (one operation): the status date, the entries, unstarted work that should have
/// started moved after the status date when asked (a Start No Earlier Than; a constraint of the task's own
/// is kept, and with Keep Dates off such work moves anyway, so nothing is added), then the period closed when asked.
pub(crate) fn apply(p: &mut Project, u: PeriodUpdate, fmt: &str) -> Result<(), String> {
    if !(1900..=2200).contains(&u.date.year()) { return Err("Date out of range.".into()) }
    let planned = Project { status: None, ..p.clone() };
    p.status = Some(u.date);
    entries(p, &planned, &u)?;
    if u.hours {
        let booked = p.hours.per_task(u.date);
        for e in &u.rows { if booked.get(&e.uid).is_some_and(|b| b.0 > 0.0) { p.hours.applied.insert(e.uid, u.date); } }
    }
    if u.late == "move" && p.opts.keep_unstarted {
        let next = u.date.succ_opt().ok_or("Date out of range.")?;
        for i in doc::reschedule_due(p, u.date)? {
            let t = &mut p.tasks[i];
            if doc::can_hold(t) && !(t.constraint == Constraint::SNET && t.cdate.is_some_and(|c| c >= next)) { (t.constraint, t.cdate) = (Constraint::SNET, Some(next)) }
        }
    }
    if u.issues { crate::issues::check(p, fmt, Some(u.date))?; }
    if let Some(label) = u.close { doc::exec(p, Op::Snapshot { label, comment: String::new() }, fmt)? }
    Ok(())
}

/// A closed period's figures.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Closed { pub date: Option<NaiveDate>, pub label: String, pub finish: i64, pub pct: f64, pub spi: Option<f64>, pub cpi: Option<f64> }

/// Why a task moved: "actual" (its actual dates), "pred" (driven by task `by`), "constraint", "status"
/// (held after the status date) or "" (none of these).
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Why { pub uid: u32, pub kind: String, pub by: String }

/// What a period update did (or would do): the status date before and after, the finish before and
/// after with the change in calendar days, % complete, SPI and CPI at the new status date and the last
/// closed period's to compare with, tasks started and finished, the tasks that moved and why, and
/// whether the period was closed.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct PeriodResult {
    pub date: Option<NaiveDate>, pub prev: Option<NaiveDate>,
    pub finish: i64, pub new_finish: i64, pub days: i64,
    pub pct: f64, pub spi: Option<f64>, pub cpi: Option<f64>,
    pub last: Option<Closed>,
    pub started: usize, pub finished: usize,
    pub moved: Moved, pub why: Vec<Why>,
    pub closed: bool,
    /// Forecasts past a protected date after the update.
    pub protect: Vec<crate::protect::Warn>,
}

/// Why task `i` of `p` (scheduled as `s`) is where it is: its actual dates, its driving predecessor
/// (by name), its constraint, or held after the status date (`hold`: the day after it); else "".
pub fn why(p: &Project, s: &sched::Sched, i: usize, hold: i64) -> (&'static str, String) { why_by(p, s, i, hold, &driving(s)) }

/// Each task's first driving link (an index into `s.edges`), worked out once for many tasks (a
/// search of every link per task took minutes at 100,000 tasks).
pub fn driving(s: &sched::Sched) -> Vec<Option<usize>> {
    let mut v = vec![None; s.es.len()];
    for (k, (e, d)) in s.edges.iter().zip(&s.drive).enumerate() { if *d && v[e.s].is_none() { v[e.s] = Some(k) } }
    v
}

/// `why` with the driving links worked out (`driving`).
pub fn why_by(p: &Project, s: &sched::Sched, i: usize, hold: i64, drv: &[Option<usize>]) -> (&'static str, String) {
    let t = &p.tasks[i];
    let drv = drv.get(i).copied().flatten().map(|k| p.tasks[s.edges[k].p].name.clone());
    if t.act_start.is_some() { ("actual", String::new()) } else if let Some(n) = drv { ("pred", n) }
    else if t.constraint != Constraint::ASAP && t.cdate.is_some() { ("constraint", String::new()) } else if s.es[i] >= hold { ("status", String::new()) } else { ("", String::new()) }
}

/// What `after` is compared with `before` (the plan before the update).
pub fn result(before: &Project, after: &Project, fmt: &str) -> Result<PeriodResult, String> {
    let (sb, sa) = (sched::schedule(before)?, sched::schedule(after)?);
    let moved = impact::diff(&Dates::of(before, &sb), &Dates::of(after, &sa), after);
    let day = |t: i64| (t - 1).div_euclid(DAY);
    let date = after.status;
    let c = crate::fields::Calc::new(after, fmt, date.unwrap_or_else(|| date_of(sa.start)));
    let sm = c.summary();
    let mut snaps: Vec<&Snapshot> = before.snapshots.iter().filter(|s| s.date.is_some() && s.date <= date).collect();
    snaps.sort_by_key(|s| s.date);
    let last = snaps.last().map(|s| Closed { date: s.date, label: s.label.clone(), finish: s.finish, pct: s.pct, spi: s.spi, cpi: s.cpi });
    let (mut started, mut finished) = (0, 0);
    let was: std::collections::HashMap<u32, &Task> = before.tasks.iter().map(|t| (t.uid, t)).collect();
    for t in &after.tasks {
        let b = was.get(&t.uid);
        started += usize::from(t.act_start.is_some() && b.is_some_and(|b| b.act_start.is_none()));
        finished += usize::from(t.act_finish.is_some() && b.is_some_and(|b| b.act_finish.is_none()));
    }
    let hold = date.map_or(i64::MAX, |d| at(d) + DAY);
    let (drv, at_uid) = (driving(&sa), index(after));
    let why = moved.tasks.iter().filter_map(|m| {
        let (kind, by) = why_by(after, &sa, at_uid(m.uid)?, hold, &drv);
        Some(Why { uid: m.uid, kind: kind.into(), by })
    }).collect();
    Ok(PeriodResult { date, prev: before.status, finish: sb.finish, new_finish: sa.finish, days: day(sa.finish) - day(sb.finish), pct: sm.pct, spi: sm.spi, cpi: sm.cpi, last,
        started, finished, moved, why, closed: after.snapshots.len() > before.snapshots.len(), protect: crate::protect::warnings(&c) })
}

/// The checks and the result of an update, before it is made; nothing is changed.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Preview { pub checks: Checks, pub result: PeriodResult, pub issues: crate::issues::Preview }

pub fn preview(p: &Project, u: &PeriodUpdate, fmt: &str) -> Result<Preview, String> {
    let checks = check(p, u)?;
    let mut q = p.clone();
    apply(&mut q, PeriodUpdate { issues: false, ..u.clone() }, fmt)?;
    q.normalize();
    // What checking the thresholds at the new status date would raise and clear.
    let issues = crate::issues::preview(&crate::fields::Calc::new(&q, fmt, u.date), Some(u.date));
    Ok(Preview { checks, result: result(p, &q, fmt)?, issues })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{doc::Doc, parse};
    fn d(y: i32, m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, day).unwrap() }
    const F: &str = "%Y-%m-%d";
    /// Tasks of (working days, predecessors by ID) from Monday 2 Nov 2026.
    fn plan(rows: &[(i64, &str)]) -> Project {
        let mut p = Project::new("T", d(2026, 11, 2));
        for (i, &(dur, _)) in rows.iter().enumerate() { let t = p.new_task(&format!("T{}", i + 1), 0, dur * 480); p.tasks.push(t) }
        let ids: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
        for (t, &(_, pr)) in p.tasks.iter_mut().zip(rows) { t.preds = parse::preds(pr, &ids, 480).unwrap() }
        p
    }
    fn upd(date: NaiveDate, rows: Vec<Entry>) -> PeriodUpdate { PeriodUpdate { date, rows, future: "cap".into(), late: "leave".into(), close: None, hours: false, issues: false } }
    fn e(uid: u32, state: &str, start: Option<NaiveDate>, finish: Option<NaiveDate>, pct: Option<f64>) -> Entry { Entry { uid, state: state.into(), start, finish, pct } }

    #[test]
    fn the_period_takes_the_timesheet_hours() {
        let mut p = plan(&[(5, "")]);
        p.resources.push(Resource { uid: 1, name: "Fitter".into(), kind: ResKind::Work, max: 1.0, ..Default::default() });
        p.tasks[0].res.push(Assign { res: 1, units: 1.0, ..Default::default() });
        let mut doc = Doc::new(p);
        doc.apply(Op::Hours { cells: vec![(1, 1, d(2026, 11, 3), 8.0), (1, 1, d(2026, 11, 4), 4.0)], add: false }, F).unwrap();
        let st = start(&doc.p, d(2026, 11, 6), Some("week"), Some(d(2026, 11, 6))).unwrap();
        assert_eq!(st.tasks[0].hours, Some((12.0, d(2026, 11, 3), 30.0)), "12 of 40 planned hours");
        let mut u = upd(d(2026, 11, 6), vec![e(1, "started", Some(d(2026, 11, 3)), None, Some(30.0))]);
        u.hours = true;
        doc.apply(Op::UpdatePeriod(u), F).unwrap();
        let c = crate::fields::Calc::new(&doc.p, F, d(2026, 11, 6));
        assert_eq!((doc.p.tasks[0].pct, c.l.awork[0]), (30.0, 720.0));
    }

    #[test]
    fn the_next_status_date_follows_the_reporting_periods() {
        let mut p = plan(&[(5, "")]);
        // weeks end on Friday (the default); no status date yet: the last Friday on or before today
        assert_eq!(propose(&p, "week", d(2026, 11, 18)), d(2026, 11, 13));
        // before the plan's first period end: that end
        assert_eq!(propose(&p, "week", d(2026, 10, 1)), d(2026, 11, 6));
        // a status date: the next week end after it, whatever the day it fell on
        p.status = Some(d(2026, 11, 13));
        assert_eq!(propose(&p, "week", d(2027, 1, 1)), d(2026, 11, 20));
        p.status = Some(d(2026, 11, 11));
        assert_eq!(propose(&p, "week", d(2027, 1, 1)), d(2026, 11, 13));
        // weeks ending on Sunday
        p.periods.week_end = 6;
        assert_eq!(propose(&p, "week", d(2027, 1, 1)), d(2026, 11, 15));
        // months: the close day, or the month's last day; a 31st becomes the 30th or the 28th
        p.status = Some(d(2026, 11, 30));
        assert_eq!(propose(&p, "month", d(2027, 1, 1)), d(2026, 12, 31));
        p.periods.month_end = 25;
        assert_eq!(propose(&p, "month", d(2027, 1, 1)), d(2026, 12, 25));
        p.status = Some(d(2026, 11, 20));
        assert_eq!(propose(&p, "month", d(2027, 1, 1)), d(2026, 11, 25));
        p.periods.month_end = 31;
        p.status = Some(d(2027, 1, 31));
        assert_eq!(propose(&p, "month", d(2027, 3, 1)), d(2027, 2, 28));
        // a closed period after the status date counts as the last period end; its spacing gives the length
        p.status = Some(d(2026, 11, 13));
        p.snapshots = [d(2026, 10, 31), d(2026, 11, 30)].map(|x| Snapshot { date: Some(x), ..Default::default() }).to_vec();
        assert_eq!((last_end(&p), kind_of(&p)), (Some(d(2026, 11, 30)), "month"));
        p.snapshots[0].date = Some(d(2026, 11, 23));
        assert_eq!(kind_of(&p), "week");
    }

    #[test]
    fn the_period_lists_work_due_or_under_way() {
        // T1 5d (2–6 Nov), T2 5d after it (9–13 Nov), T3 10d from the start (2–13 Nov), T4 3d after T2 (16–18 Nov)
        let mut p = plan(&[(5, ""), (5, "1"), (10, ""), (3, "2")]);
        p.tasks[0].act_start = Some(d(2026, 11, 2));
        p.tasks[0].act_finish = Some(d(2026, 11, 6));
        p.tasks[0].pct = 100.0;
        p.status = Some(d(2026, 11, 6));
        let s = start(&p, d(2026, 11, 9), None, None).unwrap();
        assert_eq!((s.date, s.kind.as_str(), s.last), (d(2026, 11, 13), "week", Some(d(2026, 11, 6))));
        // T1 finished before the status date: not listed; T4 is due after the 13th: not listed
        assert_eq!(s.tasks.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["T2", "T3"]);
        let t2 = &s.tasks[0];
        assert_eq!((t2.state.as_str(), t2.start, t2.finish, t2.plan_pct), ("none", d(2026, 11, 9), d(2026, 11, 13), 100.0));
        // a week earlier: T2 is not due; the planned finish of T3 is capped at the date, and its planned % is half
        let s = start(&p, d(2026, 11, 9), Some("week"), Some(d(2026, 11, 6))).unwrap();
        assert_eq!(s.tasks.iter().map(|r| (r.name.as_str(), r.finish, r.plan_pct)).collect::<Vec<_>>(), [("T3", d(2026, 11, 6), 50.0)]);
        // a task started early (after the date) is listed while it is under way
        p.tasks[3].act_start = Some(d(2026, 11, 4));
        assert!(start(&p, d(2026, 11, 9), None, Some(d(2026, 11, 6))).unwrap().tasks.iter().any(|r| r.name == "T4" && r.state == "started"));
    }

    #[test]
    fn the_checks_name_future_actuals_wiped_progress_and_late_work() {
        let mut p = plan(&[(5, ""), (5, ""), (5, ""), (20, "")]);
        let u: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
        p.tasks[1].act_start = Some(d(2026, 11, 2));
        p.tasks[1].pct = 40.0;
        // T3 holds a deadline-style constraint of its own; T4 already starts no earlier than after the date
        (p.tasks[2].constraint, p.tasks[2].cdate) = (Constraint::FNLT, Some(d(2026, 11, 30)));
        (p.tasks[3].constraint, p.tasks[3].cdate) = (Constraint::SNET, Some(d(2026, 11, 2)));
        p.opts.keep_unstarted = true;
        let date = d(2026, 11, 6);
        let c = check(&p, &upd(date, vec![e(u[0], "done", None, Some(d(2026, 11, 20)), None), e(u[1], "none", None, None, None)])).unwrap();
        // T1's finish is after the status date; T2's progress would be wiped
        assert_eq!(c.future, vec![Flag { uid: u[0], name: "T1".into(), date: Some(d(2026, 11, 20)) }]);
        assert_eq!(c.wipes.iter().map(|f| (f.name.as_str(), f.date)).collect::<Vec<_>>(), [("T2", Some(d(2026, 11, 2)))]);
        // late: T2 (now not started), T3 and T4; T3 keeps its constraint, T2 and T4 take a Start No Earlier Than
        assert_eq!(c.late.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["T2", "T3", "T4"]);
        assert_eq!((c.adds, c.keeps, c.keep), (2, 1, true));
        // nothing to say: T1 finished on the date, T2 left as it is
        let c = check(&p, &upd(date, vec![e(u[0], "done", None, Some(date), None)])).unwrap();
        assert!(c.future.is_empty() && c.wipes.is_empty() && c.late.len() == 2);
        assert!(check(&p, &upd(date, vec![e(9999, "none", None, None, None)])).is_err());
        // Typed in the task sheet: only actual dates after the status date, and only with one.
        let cells = |v: &[(u32, &str, &str)]| v.iter().map(|(u, k, x)| (*u, k.to_string(), x.to_string())).collect::<Vec<_>>();
        let typed = cells(&[(u[0], "astart", "2026-11-09"), (u[1], "afinish", "2026-11-06"), (u[2], "start", "2026-12-01"), (u[3], "astart", "soon"), (9999, "astart", "2027-01-01")]);
        assert!(future_actuals(&p, &typed, F).is_empty(), "no status date");
        p.status = Some(date);
        assert_eq!(future_actuals(&p, &typed, F), vec![Flag { uid: u[0], name: "T1".into(), date: Some(d(2026, 11, 9)) }]);
    }

    #[test]
    fn the_update_is_one_step_and_says_what_it_did() {
        // T1 5d, T2 5d after T1, T3 3d after T2, T4 15d alone (2–20 Nov)
        let mut p = plan(&[(5, ""), (5, "1"), (3, "2"), (15, "")]);
        let u: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
        p.status = Some(d(2026, 11, 6));
        p.opts.keep_unstarted = true;
        p.snapshots.push(Snapshot { date: Some(d(2026, 11, 6)), label: "Week 45".into(), spi: Some(1.0), cpi: Some(0.9), ..Default::default() });
        let mut doc = Doc::new(p);
        doc.apply(Op::Set { uid: u[0], field: "name".into(), value: "Dig".into() }, F).unwrap();
        let before = doc.p.clone();
        let date = d(2026, 11, 13);
        // Dig finished on time; T2 not started (late, moved); T4 under way at 30 %, its start typed past the date (capped)
        let mut up = upd(date, vec![e(u[0], "done", Some(d(2026, 11, 2)), Some(d(2026, 11, 6)), None), e(u[1], "none", None, None, None), e(u[3], "started", Some(d(2026, 11, 16)), None, Some(30.0))]);
        up.late = "move".into();
        up.close = Some("Week 46".into());
        let pv = preview(&doc.p, &up, F).unwrap();
        assert_eq!(doc.p, before);
        assert_eq!((pv.checks.future.len(), pv.checks.late.len(), pv.checks.adds), (1, 1, 1));
        let n = doc.undo_steps();
        doc.apply(Op::UpdatePeriod(up.clone()), F).unwrap();
        assert_eq!(doc.undo_steps(), n + 1);
        let p = &doc.p;
        assert_eq!(p.status, Some(date));
        let t = |k: usize| &p.tasks[k];
        assert_eq!((t(0).act_start, t(0).act_finish, t(0).pct), (Some(d(2026, 11, 2)), Some(d(2026, 11, 6)), 100.0));
        assert_eq!((t(1).constraint, t(1).cdate), (Constraint::SNET, Some(d(2026, 11, 14))));
        assert_eq!((t(3).act_start, t(3).pct, t(3).act_finish), (Some(date), 30.0, None));
        assert_eq!((p.snapshots.len(), p.snapshots[1].label.as_str()), (2, "Week 46"));
        // the result matches the preview: finish later, T2 and T3 moved (T2 by the status date, T3 driven by T2)
        let r = result(&before, p, F).unwrap();
        assert_eq!(r, pv.result);
        assert_eq!((r.prev, r.date, r.started, r.finished, r.closed), (Some(d(2026, 11, 6)), Some(date), 2, 1, true));
        assert!(r.days > 0 && r.new_finish > r.finish);
        assert_eq!(r.last.as_ref().map(|l| (l.label.as_str(), l.spi, l.cpi)), Some(("Week 45", Some(1.0), Some(0.9))));
        let why: Vec<(&str, &str, &str)> = r.why.iter().zip(&r.moved.tasks).map(|(w, m)| (m.name.as_str(), w.kind.as_str(), w.by.as_str())).collect();
        assert!(why.contains(&("T2", "constraint", "")) && why.contains(&("T3", "pred", "T2")), "{why:?}");
        // one Undo takes the whole update back
        doc.history(false, 1);
        assert_eq!(doc.p, before);
        // the cancel answer for future actuals: keep leaves the typed date
        up.future = "keep".into();
        up.close = None;
        doc.apply(Op::UpdatePeriod(up), F).unwrap();
        assert_eq!(doc.p.tasks[3].act_start, Some(d(2026, 11, 16)));
    }

    #[test]
    fn keep_dates_off_adds_no_constraints_and_bad_entries_change_nothing() {
        let p = plan(&[(5, ""), (5, "")]);
        let u: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
        let mut doc = Doc::new(p);
        let mut up = upd(d(2026, 11, 6), vec![e(u[0], "started", None, None, Some(50.0))]);
        up.late = "move".into();
        assert!(!check(&doc.p, &up).unwrap().keep);
        doc.apply(Op::UpdatePeriod(up.clone()), F).unwrap();
        // T2 is not held by a constraint: with Keep Dates off it moves after the status date by itself
        assert_eq!(doc.p.tasks[1].constraint, Constraint::ASAP);
        assert_eq!((doc.p.tasks[0].act_start, doc.p.tasks[0].pct), (Some(d(2026, 11, 2)), 50.0));
        let r = result(&Doc::new(plan(&[(5, ""), (5, "")])).p, &doc.p, F).unwrap();
        assert!(r.why.iter().any(|w| w.kind == "status"), "{r:?}");
        let now = doc.p.clone();
        for bad in [e(u[0], "started", None, None, Some(100.0)), e(u[0], "maybe", None, None, None), e(4242, "done", None, None, None)] {
            assert!(doc.apply(Op::UpdatePeriod(upd(d(2026, 11, 13), vec![bad])), F).is_err());
        }
        assert!(doc.apply(Op::UpdatePeriod(upd(d(9999, 12, 31), vec![])), F).is_err());
        assert_eq!(doc.p, now);
    }
}
