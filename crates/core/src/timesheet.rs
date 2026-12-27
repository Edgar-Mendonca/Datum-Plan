//! The weekly timesheet: the hours each person books on each task, day by day, kept in the plan
//! (`Project.hours`) and changed only through `Op::Hours`, `Op::HoursFill` and `Op::HoursApply` (one
//! Undo step each). `week` gives one person's week (or everyone's) with the planned hours of the week
//! from the assignments' spread; Apply to Progress (`preview`, `apply`) sets actual starts, actual work
//! from the hours and % complete by hours ÷ planned hours; `by_week` and `by_day` give the hours for
//! reports and Manpower; `export` and `import` the spreadsheet layout (person, task ID, task name,
//! date, hours) to send out and read back.
use crate::{cal::{at, date_of, DAY}, load, model::*, sched::Sched};
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Days one row may span (about ten years), and the hours a day may hold.
const SPAN: i64 = 3700;
const MAX_H: f64 = 24.0;
/// Rows shown for one week (people × tasks); the rest are counted.
pub const ROWS: usize = 3000;
/// Lines one export or import may hold.
pub const LINES: usize = 200_000;

/// The booked hours of the plan.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hours {
    /// One row per person and task (sorted by resource, then task uid).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Booked>,
    /// Tasks whose actual work is their booked hours, up to the date (set by Apply to Progress).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub applied: BTreeMap<u32, NaiveDate>,
    /// The actual cost of those tasks' work is booked hours × the person's rate (chosen in Apply to Progress).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cost: bool,
}

/// One person's hours on one task: the first day and the hours of each day from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Booked { pub res: u32, pub task: u32, pub from: NaiveDate, pub h: Vec<f64> }

/// A cell of the timesheet: person (resource uid), task uid, day, hours.
pub type Cell = (u32, u32, NaiveDate, f64);

fn round2(h: f64) -> f64 { (h * 100.0).round() / 100.0 }

impl Booked {
    pub fn at(&self, d: NaiveDate) -> f64 { usize::try_from((d - self.from).num_days()).ok().and_then(|j| self.h.get(j)).copied().unwrap_or(0.0) }
    /// Hours from `from` (the start when None) to `to`, both included.
    pub fn sum(&self, from: Option<NaiveDate>, to: NaiveDate) -> f64 {
        let a = from.map_or(0, |f| (f - self.from).num_days().max(0)) as usize;
        let b = ((to - self.from).num_days() + 1).clamp(0, self.h.len() as i64) as usize;
        if a >= b { 0.0 } else { self.h[a..b].iter().sum() }
    }
    /// The first day with hours, up to `to`.
    pub fn first(&self, to: NaiveDate) -> Option<NaiveDate> { self.h.iter().position(|&x| x > 0.0).map(|j| self.from + Duration::days(j as i64)).filter(|&d| d <= to) }
    fn trim(&mut self) {
        while self.h.last() == Some(&0.0) { self.h.pop(); }
        let lead = self.h.iter().take_while(|&&x| x == 0.0).count();
        if lead > 0 { self.h.drain(..lead); self.from += Duration::days(lead as i64) }
    }
}

impl Hours {
    pub fn is_empty(&self) -> bool { *self == Self::default() }
    /// What the window keeps with the plan's settings: the options without the hours.
    pub fn head(&self) -> Hours { Hours { rows: vec![], applied: BTreeMap::new(), cost: self.cost } }
    fn pos(&self, res: u32, task: u32) -> Result<usize, usize> { self.rows.binary_search_by_key(&(res, task), |r| (r.res, r.task)) }
    pub fn row(&self, res: u32, task: u32) -> Option<&Booked> { self.pos(res, task).ok().map(|k| &self.rows[k]) }
    pub fn get(&self, res: u32, task: u32, d: NaiveDate) -> f64 { self.row(res, task).map_or(0.0, |r| r.at(d)) }
    /// A person's rows (they are sorted by person).
    pub fn of(&self, res: u32) -> &[Booked] {
        let a = self.rows.partition_point(|r| r.res < res);
        let b = self.rows.partition_point(|r| r.res <= res);
        &self.rows[a..b]
    }
    /// Sets one day's hours (0 clears it).
    pub fn set(&mut self, res: u32, task: u32, d: NaiveDate, h: f64) -> Result<(), String> {
        let h = round2(h);
        match self.pos(res, task) {
            Err(k) => if h > 0.0 { self.rows.insert(k, Booked { res, task, from: d, h: vec![h] }) },
            Ok(k) => {
                let r = &mut self.rows[k];
                if d < r.from {
                    if h == 0.0 { return Ok(()) }
                    let n = (r.from - d).num_days();
                    if n + r.h.len() as i64 > SPAN { return Err("One person's hours on one task can span ten years at most.".into()) }
                    r.h.splice(0..0, std::iter::repeat_n(0.0, n as usize));
                    r.from = d;
                }
                let j = (d - r.from).num_days();
                if j >= SPAN { return Err("One person's hours on one task can span ten years at most.".into()) }
                let j = j as usize;
                if j >= r.h.len() { if h == 0.0 { return Ok(()) } r.h.resize(j + 1, 0.0) }
                r.h[j] = h;
                r.trim();
                if r.h.is_empty() { self.rows.remove(k); }
            }
        }
        Ok(())
    }
    /// Keeps rows of people and tasks still in the plan, in order, one per pair, with sane values.
    pub fn tidy(&mut self, tasks: &HashSet<u32>, res: &HashSet<u32>) {
        self.rows.retain(|r| tasks.contains(&r.task) && res.contains(&r.res));
        self.rows.sort_by_key(|r| (r.res, r.task));
        self.rows.dedup_by_key(|r| (r.res, r.task));
        for r in &mut self.rows {
            r.h.truncate(SPAN as usize);
            r.h.iter_mut().for_each(|x| *x = if x.is_finite() { round2(x.clamp(0.0, MAX_H)) } else { 0.0 });
            r.trim();
        }
        self.rows.retain(|r| !r.h.is_empty());
        self.applied.retain(|u, _| tasks.contains(u));
    }
    /// Hours booked on each task (all people) up to `to`: (hours, first day).
    pub fn per_task(&self, to: NaiveDate) -> HashMap<u32, (f64, Option<NaiveDate>)> {
        let mut m: HashMap<u32, (f64, Option<NaiveDate>)> = HashMap::new();
        for r in &self.rows {
            let e = m.entry(r.task).or_default();
            e.0 += r.sum(None, to);
            if let Some(f) = r.first(to) { e.1 = Some(e.1.map_or(f, |x: NaiveDate| x.min(f))) }
        }
        m
    }
}

/// The first day of the week holding `d`: the day after the plan's reporting week ends (Reporting Periods).
pub fn week_start(p: &Project, d: NaiveDate) -> NaiveDate {
    let first = (i64::from(p.periods.week_end.min(6)) + 1) % 7;
    d - Duration::days((i64::from(d.weekday().num_days_from_monday()) - first).rem_euclid(7))
}

/// Why hours cannot be booked on task `i` on day `d` (None: they can).
pub fn lock(p: &Project, i: usize, d: NaiveDate) -> Option<String> {
    let t = &p.tasks[i];
    if p.is_summary(i) { return Some(format!("“{}” is a summary: book hours on its tasks.", t.name)) }
    if t.inactive { return Some(format!("“{}” is inactive.", t.name)) }
    t.act_finish.filter(|&f| d > f).map(|f| format!("“{}” finished on {f}: hours after that cannot be booked.", t.name))
}

/// Books the cells (`Op::Hours`): each person must be a work resource assigned to the task, unless
/// `add`, which assigns them at 0 units (their hours count; the task's planned work and dates stay).
pub(crate) fn book(p: &mut Project, cells: &[Cell], add: bool) -> Result<(), String> {
    if cells.len() > LINES { return Err(format!("At most {LINES} hours at once.")) }
    let want: HashSet<u32> = cells.iter().map(|c| c.1).collect();
    let at: HashMap<u32, usize> = p.tasks.iter().enumerate().filter(|(_, t)| want.contains(&t.uid)).map(|(i, t)| (t.uid, i)).collect();
    for &(res, task, d, h) in cells {
        if !h.is_finite() || !(0.0..=MAX_H).contains(&h) { return Err("Hours are 0 to 24 a day.".into()) }
        let r = p.resources.iter().find(|r| r.uid == res).ok_or("A person in the timesheet is no longer in the plan.")?;
        if r.kind != ResKind::Work { return Err(format!("“{}” is not a person (a work resource): only people book hours.", r.name)) }
        let name = r.name.clone();
        let i = *at.get(&task).ok_or("A task in the timesheet is no longer in the plan.")?;
        if h > 0.0 {
            if let Some(why) = lock(p, i, d) { return Err(why) }
            if !p.tasks[i].res.iter().any(|a| a.res == res) {
                if !add { return Err(format!("{name} is not assigned to “{}”: show All tasks to book on it (the assignment is added).", p.tasks[i].name)) }
                p.tasks[i].res.push(Assign { res, units: 0.0, ..Default::default() });
            }
        }
        p.hours.set(res, task, d, h)?;
    }
    Ok(())
}

/// The cells Fill gives for the week from `day` (`Op::HoursFill`): "last" copies last week's hours,
/// "planned" the planned hours of each day; only empty days that can take hours are filled, for the
/// people `res` (all when empty) and the tasks `tasks` (all when empty).
pub(crate) fn fill(p: &Project, what: &str, res: &[u32], tasks: &[u32], day: NaiveDate) -> Result<Vec<Cell>, String> {
    let from = week_start(p, day);
    let days: Vec<NaiveDate> = (0..7).map(|k| from + Duration::days(k)).collect();
    let pick = |u: u32| res.is_empty() || res.contains(&u);
    let task_ok = |u: u32| tasks.is_empty() || tasks.contains(&u);
    let idx: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    let open = |r: u32, t: u32, d: NaiveDate| p.hours.get(r, t, d) == 0.0 && idx.get(&t).is_some_and(|&i| lock(p, i, d).is_none());
    let mut out = vec![];
    match what {
        "last" => for b in p.hours.rows.iter().filter(|b| pick(b.res) && task_ok(b.task)) {
            for &d in &days { let h = b.at(d - Duration::days(7)); if h > 0.0 && open(b.res, b.task, d) { out.push((b.res, b.task, d, h)) } }
        },
        "planned" => {
            let s = crate::sched::schedule(p)?;
            let (a, z) = (at(from), at(from) + 7 * DAY);
            let near: Vec<bool> = (0..p.tasks.len()).map(|i| s.es[i] < z && s.ef[i] > a && task_ok(p.tasks[i].uid)).collect();
            let l = load::compute_only(p, &s, &|i, r| near[i] && pick(r));
            for (&(k, i, dn), &m) in &l.assign_daily {
                let d = date_of(dn * DAY);
                let (r, t) = (p.resources[k].uid, p.tasks[i].uid);
                if d >= from && d < from + Duration::days(7) && m > 0.5 && p.resources[k].kind == ResKind::Work && open(r, t, d) { out.push((r, t, d, round2(m / 60.0))) }
            }
        }
        x => return Err(format!("Unknown fill: {x}.")),
    }
    if out.is_empty() { return Err(if what == "last" { "Nothing to copy: last week has no hours on these rows, or the days are filled." } else { "Nothing to fill: no planned hours this week on empty days." }.into()) }
    Ok(out)
}

/// One task of a person's week.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub uid: u32, pub id: String, pub name: String,
    /// Hours booked and planned on each day of the week.
    pub h: Vec<f64>, pub plan: Vec<f64>,
    pub total: f64, pub planned: f64,
    /// The assignment's planned hours, the hours booked up to the end of the week, and what is left.
    pub work: f64, pub booked: f64, pub remaining: f64,
    pub assigned: bool,
    /// "none", "started" or "done".
    pub state: String,
    /// Why the row takes no hours (inactive), or the last day it takes them (finished).
    #[serde(skip_serializing_if = "String::is_empty")] pub lock: String,
    pub until: Option<NaiveDate>,
    pub protected: bool,
    pub start: NaiveDate, pub finish: NaiveDate,
}

/// One person's week: working hours per day (their calendar and units), booked hours per day and
/// whether they are over, the totals and the tasks.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Person { pub uid: u32, pub name: String, pub trade: String, pub cap: Vec<f64>, pub day: Vec<f64>, pub over: Vec<bool>, pub total: f64, pub planned: f64, pub rows: Vec<Row> }

/// The week shown: its days, the status date, the people (one, or everyone), the totals per day and
/// for the week, and how many rows were left out.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Week { pub from: NaiveDate, pub days: Vec<NaiveDate>, pub status: Option<NaiveDate>, pub people: Vec<Person>, pub day: Vec<f64>, pub total: f64, pub planned: f64, pub more: usize, pub show: String, pub booked: bool }

/// The week holding `day` for one person (`person`) or everyone: rows are the person's tasks under
/// way in the week or the next one, the last one, or with hours in the week. `show`: "assigned"
/// (their tasks), "progress" (their tasks started and not finished) or "all" (one person: every task
/// that can take hours in or near the week; the person need not be on it). Work is proportional to the
/// tasks near the week.
pub fn week(p: &Project, s: &Sched, day: NaiveDate, person: Option<u32>, show: &str) -> Week {
    let from = week_start(p, day);
    let days: Vec<NaiveDate> = (0..7).map(|k| from + Duration::days(k)).collect();
    let last = from + Duration::days(6);
    let show = match show { "progress" | "all" if person.is_some() || show == "progress" => show, _ => "assigned" };
    let (a, z) = (at(from) - 7 * DAY, at(from) + 14 * DAY);
    let people: Vec<usize> = p.resources.iter().enumerate().filter(|(_, r)| r.kind == ResKind::Work && person.map_or(!r.role, |u| r.uid == u)).map(|(k, _)| k).collect();
    let uids: HashSet<u32> = people.iter().map(|&k| p.resources[k].uid).collect();
    let near: Vec<bool> = (0..p.tasks.len()).map(|i| !s.summary[i] && !s.off[i] && s.es[i] < z && s.ef[i] > a).collect();
    let l = load::compute_only(p, s, &|i, r| near[i] && uids.contains(&r));
    let idx: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    // Each person's tasks: assigned and near the week, or with hours in it.
    let mut mine: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, t) in p.tasks.iter().enumerate().filter(|&(i, _)| near[i]) {
        for x in t.res.iter().filter(|x| uids.contains(&x.res)) { mine.entry(x.res).or_default().push(i) }
    }
    let mut w = Week { from, days: days.clone(), status: p.status, day: vec![0.0; 7], show: show.into(), booked: !p.hours.rows.is_empty(), ..Default::default() };
    let mut shown = 0;
    for &k in &people {
        let r = &p.resources[k];
        let cal = &s.cals[s.rcal[k]];
        let cap: Vec<f64> = days.iter().map(|&d| r.max_on(d) * cal.day_minutes(d).max(0) as f64 / 60.0).collect();
        let mut list: Vec<usize> = mine.remove(&r.uid).unwrap_or_default();
        list.extend(p.hours.of(r.uid).iter().filter(|b| b.sum(Some(from), last) > 0.0).filter_map(|b| idx.get(&b.task).copied()));
        if show == "all" { list.extend((0..p.tasks.len()).filter(|&i| near[i] && !p.tasks[i].inactive && p.tasks[i].act_finish.is_none_or(|f| f >= from))) }
        list.sort_unstable();
        list.dedup();
        let t_open = |i: usize| { let t = &p.tasks[i]; t.act_start.is_some() && t.act_finish.is_none() };
        let mut x = Person { uid: r.uid, name: r.name.clone(), trade: r.group.clone(), cap, day: vec![0.0; 7], over: vec![false; 7], ..Default::default() };
        for i in list {
            let t = &p.tasks[i];
            let b = p.hours.row(r.uid, t.uid);
            let h: Vec<f64> = days.iter().map(|&d| b.map_or(0.0, |b| b.at(d))).collect();
            let total: f64 = h.iter().sum();
            let assigned = t.res.iter().any(|a| a.res == r.uid);
            if show == "progress" && total == 0.0 && !t_open(i) { continue }
            for j in 0..7 { x.day[j] += h[j] }
            x.total += total;
            if shown >= ROWS { w.more += 1; continue }
            shown += 1;
            let plan: Vec<f64> = days.iter().map(|&d| l.assign_daily.get(&(k, i, at(d) / DAY)).map_or(0.0, |m| round2(m / 60.0))).collect();
            let work = round2(l.assign_daily.range((k, i, i64::MIN)..=(k, i, i64::MAX)).map(|e| e.1).sum::<f64>() / 60.0);
            let booked = b.map_or(0.0, |b| b.sum(None, last));
            let planned: f64 = plan.iter().sum();
            x.planned += planned;
            x.rows.push(Row { uid: t.uid, id: t.code.clone(), name: t.name.clone(), h, plan, total, planned: round2(planned), work, booked: round2(booked), remaining: round2((work - booked).max(0.0)), assigned,
                state: if t.act_finish.is_some() { "done" } else if t.act_start.is_some() { "started" } else { "none" }.into(),
                lock: if t.inactive { "Inactive".into() } else { String::new() }, until: t.act_finish, protected: t.protect, start: date_of(s.es[i]), finish: date_of((s.ef[i] - 1).max(s.es[i])) });
        }
        for j in 0..7 { x.over[j] = x.day[j] > x.cap[j] + 0.005 }
        for j in 0..7 { w.day[j] += x.day[j] }
        w.total += x.total;
        w.planned += x.planned;
        (x.total, x.planned) = (round2(x.total), round2(x.planned));
        if person.is_some() || !x.rows.is_empty() || x.total > 0.0 { w.people.push(x) }
    }
    (w.total, w.planned) = (round2(w.total), round2(w.planned));
    w
}

/// What Apply to Progress does: the hours up to `to` (from `from` when given: only tasks with hours in
/// those days), % complete by "ratio" (hours booked ÷ planned hours, below 100 until the task is marked
/// finished) or "keep", actual cost from the hours when `cost`, for the tasks `tasks` (empty: every task
/// listed whose date is not protected).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Apply { pub from: Option<NaiveDate>, pub to: Option<NaiveDate>, pub method: String, pub cost: bool, pub tasks: Vec<u32> }

/// One task Apply to Progress would change: hours booked to the date and planned, actual start and %
/// complete before and after, and why it is left (protected) or kept as it is.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Change { pub uid: u32, pub id: String, pub name: String, pub booked: f64, pub planned: f64, pub astart_was: Option<NaiveDate>, pub astart: Option<NaiveDate>, pub pct_was: f64, pub pct: f64, pub protected: bool, pub finished: bool, pub note: String, pub take: bool }

/// The changes and what they do to the plan (the finish, tasks moved, protected dates passed).
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Preview { pub from: Option<NaiveDate>, pub to: Option<NaiveDate>, pub changes: Vec<Change>, pub count: usize, pub hours: f64, pub result: crate::period::PeriodResult }

/// A task's planned work in minutes (its people's).
pub(crate) fn planned_work(p: &Project, t: &Task) -> f64 {
    t.res.iter().filter(|a| p.resources.iter().any(|r| r.uid == a.res && r.kind == ResKind::Work)).map(|a| if a.daily.is_empty() { t.dur as f64 * a.units } else { a.daily.iter().sum() }).sum()
}

/// The changes Apply to Progress would make, in plan order.
pub fn changes(p: &Project, a: &Apply) -> Result<Vec<Change>, String> {
    let to = a.to.or(p.status).ok_or("Choose the date to apply the hours to (a week or the status date).")?;
    let per = p.hours.per_task(to);
    let mut inside: HashSet<u32> = HashSet::new();
    for r in &p.hours.rows { if r.sum(a.from, to) > 0.0 { inside.insert(r.task); } }
    let ratio = a.method != "keep";
    let mut out = vec![];
    for (i, t) in p.tasks.iter().enumerate() {
        if !inside.contains(&t.uid) || p.is_summary(i) { continue }
        let (h, first) = per.get(&t.uid).copied().unwrap_or_default();
        let plan = planned_work(p, t) / 60.0;
        let finished = t.act_finish.is_some();
        let astart = match (t.act_start, first) { (Some(x), Some(f)) => Some(x.min(f)), (x, f) => x.or(f) };
        let mut note = String::new();
        let pct = if !ratio || finished { t.pct } else if plan <= 0.0 { note = "No planned hours: % complete kept.".into(); t.pct } else { round_pct(h / plan * 100.0).min(99.0) }; // i18n
        if finished && ratio { note = "Finished: % complete kept.".into() } // i18n
        else if pct < t.pct { note = "Lowers % complete.".into() } // i18n
        if t.protect { note = "Protected date: left unless ticked.".into() } // i18n
        out.push(Change { uid: t.uid, id: t.code.clone(), name: t.name.clone(), booked: round2(h), planned: round2(plan), astart_was: t.act_start, astart, pct_was: t.pct, pct, protected: t.protect, finished, note,
            take: if a.tasks.is_empty() { !t.protect } else { a.tasks.contains(&t.uid) } });
    }
    Ok(out)
}

/// Applies the hours to progress (`Op::HoursApply`): actual starts where the hours begin (earlier only),
/// % complete by the method, the hours as actual work up to the date; never finishes a task.
pub(crate) fn apply(p: &mut Project, a: &Apply) -> Result<(), String> {
    let to = a.to.or(p.status).ok_or("Choose the date to apply the hours to (a week or the status date).")?;
    let ch: Vec<Change> = changes(p, a)?.into_iter().filter(|c| c.take).collect();
    if ch.is_empty() { return Err("No task to update: no hours are booked in these days, or every task with hours is left out.".into()) }
    let idx: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    for c in ch {
        let Some(&i) = idx.get(&c.uid) else { continue };
        let t = &mut p.tasks[i];
        t.act_start = c.astart;
        if !c.finished { t.pct = c.pct.min(99.99) }
        t.assumed = false;
        p.hours.applied.insert(c.uid, to);
    }
    p.hours.cost = a.cost;
    Ok(())
}

/// The changes, and the plan after them compared with now.
pub fn preview(p: &Project, a: &Apply, fmt: &str) -> Result<Preview, String> {
    let to = a.to.or(p.status);
    let changes = changes(p, a)?;
    let mut q = p.clone();
    let result = if changes.iter().any(|c| c.take) { apply(&mut q, a)?; q.normalize(); crate::period::result(p, &q, fmt)? } else { crate::period::result(p, p, fmt)? };
    let hours = round2(changes.iter().map(|c| c.booked).sum());
    let count = changes.len();
    Ok(Preview { from: a.from, to, changes: changes.into_iter().take(crate::period::LIST).collect(), count, hours, result })
}

/// Tasks whose actual work (and, when chosen, actual cost) comes from the hours: called by `load`.
pub(crate) fn actuals(p: &Project, s: &Sched, l: &mut load::Loads, wact: &[f64]) {
    let h = &p.hours;
    if h.applied.is_empty() { return }
    let idx: HashMap<u32, usize> = p.tasks.iter().enumerate().filter(|(_, t)| h.applied.contains_key(&t.uid)).map(|(i, t)| (t.uid, i)).collect();
    let mut work: HashMap<usize, (f64, f64)> = HashMap::new();
    for b in &h.rows {
        let (Some(&to), Some(&i)) = (h.applied.get(&b.task), idx.get(&b.task)) else { continue };
        if s.summary[i] || s.off[i] { continue }
        let e = work.entry(i).or_default();
        e.0 += b.sum(None, to) * 60.0;
        if h.cost {
            let (Some(k), table) = (p.res_idx(b.res), p.tasks[i].res.iter().find(|a| a.res == b.res).map_or(0, |a| a.table)) else { continue };
            e.1 += b.h.iter().enumerate().map(|(j, x)| (b.from + Duration::days(j as i64), x)).filter(|(d, _)| *d <= to).map(|(d, x)| x * p.resources[k].rate_on(table, d).0).sum::<f64>();
        }
    }
    for (i, (m, c)) in work {
        l.awork[i] = m;
        if h.cost { l.acost[i] += c - wact[i] }
    }
}

/// Booked minutes per (resource index, day number), for Manpower.
pub fn by_day(p: &Project) -> BTreeMap<(usize, i64), f64> {
    let mut m = BTreeMap::new();
    for b in &p.hours.rows {
        let Some(k) = p.res_idx(b.res) else { continue };
        let d0 = at(b.from) / DAY;
        for (j, &x) in b.h.iter().enumerate().filter(|x| *x.1 > 0.0) { *m.entry((k, d0 + j as i64)).or_default() += x * 60.0 }
    }
    m
}

/// Hours by person and week from `from` to `to` (week starts), for reports.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct ByWeek { pub weeks: Vec<NaiveDate>, pub people: Vec<(String, Vec<f64>, f64)>, pub total: Vec<f64> }

pub fn by_week(p: &Project, from: NaiveDate, to: NaiveDate) -> ByWeek {
    let (a, z) = (week_start(p, from), week_start(p, to.max(from)));
    let weeks: Vec<NaiveDate> = (0..).map(|k| a + Duration::days(7 * k)).take_while(|&d| d <= z).take(520).collect();
    let n = weeks.len();
    let mut out = ByWeek { weeks, total: vec![0.0; n], ..Default::default() };
    for r in p.resources.iter().filter(|r| r.kind == ResKind::Work) {
        let mut v = vec![0.0; n];
        for b in p.hours.of(r.uid) { for (j, w) in out.weeks.iter().enumerate() { v[j] += b.sum(Some(*w), *w + Duration::days(6)) } }
        let t: f64 = v.iter().sum();
        if t > 0.0 {
            for j in 0..n { out.total[j] += v[j] }
            out.people.push((r.name.clone(), v.into_iter().map(round2).collect(), round2(t)));
        }
    }
    out.total.iter_mut().for_each(|x| *x = round2(*x));
    out
}

/// One line of the spreadsheet layout.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Line { pub person: String, pub id: String, pub task: String, pub date: NaiveDate, pub hours: Option<f64> }

/// The lines for the weeks from `from` to `to` (days outside are left out): every day of each
/// person's rows (`week` with "assigned"), with the hours booked or blank, to be filled in.
pub fn export(p: &Project, s: &Sched, from: NaiveDate, to: NaiveDate, person: Option<u32>) -> Vec<Line> {
    let mut out = vec![];
    let mut w0 = week_start(p, from);
    while w0 <= to && out.len() < LINES {
        let w = week(p, s, w0, person, "assigned");
        for x in &w.people { for r in &x.rows { for (j, &d) in w.days.iter().enumerate().filter(|(_, d)| **d >= from && **d <= to) {
            out.push(Line { person: x.name.clone(), id: r.id.clone(), task: r.name.clone(), date: d, hours: (r.h[j] > 0.0).then_some(r.h[j]) });
        } } }
        w0 += Duration::days(7);
    }
    out.truncate(LINES);
    out
}

pub const HEAD: [&str; 5] = ["Person", "Task ID", "Task name", "Date", "Hours"];

/// Writes the lines as a workbook (.xlsx, .ods) or, for .csv, as comma-separated text.
pub fn write(path: &std::path::Path, lines: &[Line]) -> Result<(), String> {
    use crate::io::book::{Cell as C, Sheet};
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
        let q = |s: &str| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
        let mut t = HEAD.join(",") + "\r\n";
        for l in lines { t += &format!("{},{},{},{},{}\r\n", q(&l.person), q(&l.id), q(&l.task), l.date, l.hours.map(|h| h.to_string()).unwrap_or_default()) }
        return std::fs::write(path, t).map_err(|e| e.to_string());
    }
    let mut rows = vec![HEAD.iter().map(|h| C::from(*h)).collect::<Vec<_>>()];
    rows.extend(lines.iter().map(|l| vec![C::from(l.person.as_str()), C::from(l.id.as_str()), C::from(l.task.as_str()), C::Date(l.date), l.hours.map_or(C::Empty, C::Num)]));
    crate::io::book::write(path, &[Sheet { name: "Timesheet".into(), widths: vec![24.0, 12.0, 40.0, 12.0, 8.0], rows }])
}

/// What an import found: the cells to book, and what could not be used (nothing is booked yet).
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Import {
    pub cells: Vec<Cell>, pub lines: usize, pub hours: f64, pub people: usize, pub tasks: usize,
    pub unknown_people: Vec<String>, pub unknown_tasks: Vec<String>,
    /// Person and task pairs not assigned yet (booked only with Any Task, which assigns them).
    pub unassigned: Vec<String>,
    /// The same pairs as (person, task) uids.
    pub pairs: Vec<(u32, u32)>,
    pub problems: Vec<String>,
}

/// Reads rows of the layout (the first holds the headings; columns found by name, else in order):
/// people by name (or initials or code), tasks by ID, else by a name only one task has. A blank hours
/// cell is left as it is; 0 clears the day.
pub fn import(p: &Project, rows: &[Vec<String>], fmt: &str) -> Result<Import, String> {
    let (head, body) = rows.split_first().ok_or("The file has no rows.")?;
    let h: Vec<String> = head.iter().map(|x| x.trim().to_lowercase()).collect();
    let col = |names: &[&str], k: usize| h.iter().position(|x| names.contains(&x.as_str())).unwrap_or(k);
    let (cp, ci, cn, cd, ch) = (col(&["person", "resource", "name"], 0), col(&["task id", "id", "activity id"], 1), col(&["task name", "task", "activity name"], 2), col(&["date", "day"], 3), col(&["hours", "hrs", "h"], 4));
    let lc = |s: &str| s.trim().to_lowercase();
    let mut by_code: HashMap<String, usize> = HashMap::new();
    let mut by_name: HashMap<String, Option<usize>> = HashMap::new();
    for (i, t) in p.tasks.iter().enumerate().filter(|&(i, _)| !p.is_summary(i)) {
        if !t.code.is_empty() { by_code.entry(lc(&t.code)).or_insert(i); }
        by_name.entry(lc(&t.name)).and_modify(|x| *x = None).or_insert(Some(i));
    }
    let person = |s: &str| p.resources.iter().find(|r| r.kind == ResKind::Work && (lc(&r.name) == lc(s) || (!r.initials.is_empty() && lc(&r.initials) == lc(s)) || (!r.code.is_empty() && lc(&r.code) == lc(s))));
    let mut out = Import::default();
    let (mut ps, mut ts, mut un): (HashSet<u32>, HashSet<u32>, Vec<(u32, u32)>) = Default::default();
    let mut seen: HashMap<(u32, u32, NaiveDate), usize> = HashMap::new();
    for (n, r) in body.iter().enumerate().take(LINES) {
        let get = |k: usize| r.get(k).map(|x| x.trim()).unwrap_or("");
        let hv = get(ch);
        if hv.is_empty() || r.iter().all(|x| x.trim().is_empty()) { continue }
        out.lines += 1;
        let line = n + 2;
        let Ok(hours) = hv.replace(',', ".").trim_end_matches('h').trim().parse::<f64>() else { out.problems.push(format!("Line {line}: “{hv}” is not a number of hours.")); continue }; // i18n
        if !hours.is_finite() || !(0.0..=MAX_H).contains(&hours) { out.problems.push(format!("Line {line}: hours are 0 to 24 a day.")); continue } // i18n
        let Ok(d) = crate::parse::date_in(get(cd), fmt) else { out.problems.push(format!("Line {line}: “{}” is not a date.", get(cd))); continue }; // i18n
        let Some(res) = person(get(cp)) else { let x = get(cp).to_string(); if !out.unknown_people.contains(&x) { out.unknown_people.push(x) } continue };
        let i = by_code.get(&lc(get(ci))).copied().or_else(|| by_name.get(&lc(get(cn))).copied().flatten());
        let Some(i) = i else { let x = if get(ci).is_empty() { get(cn).to_string() } else { format!("{} {}", get(ci), get(cn)).trim().to_string() }; if !out.unknown_tasks.contains(&x) { out.unknown_tasks.push(x) } continue };
        if hours > 0.0 { if let Some(why) = lock(p, i, d) { out.problems.push(format!("Line {line}: {why}")); continue } }
        let t = &p.tasks[i];
        if !t.res.iter().any(|a| a.res == res.uid) && !un.contains(&(res.uid, t.uid)) { un.push((res.uid, t.uid)); out.unassigned.push(format!("{} · {}", res.name, t.name)) }
        ps.insert(res.uid);
        ts.insert(t.uid);
        match seen.get(&(res.uid, t.uid, d)) { Some(&k) => out.cells[k].3 = round2(out.cells[k].3 + hours).min(MAX_H), None => { seen.insert((res.uid, t.uid, d), out.cells.len()); out.cells.push((res.uid, t.uid, d, round2(hours))) } }
    }
    (out.people, out.tasks, out.pairs) = (ps.len(), ts.len(), un);
    out.hours = round2(out.cells.iter().map(|c| c.3).sum());
    out.problems.truncate(200);
    out.unknown_people.truncate(200);
    out.unknown_tasks.truncate(200);
    out.unassigned.truncate(200);
    Ok(out)
}

/// The week as text (the command line): one block per person, a line per task.
pub fn text(w: &Week) -> String {
    let mut s = format!("Week from {} to {}\n", w.from, w.days.last().copied().unwrap_or(w.from));
    let days: String = w.days.iter().map(|d| format!("{:>7}", d.format("%a %d"))).collect();
    let num = |x: f64| if x == 0.0 { format!("{:>7}", "") } else { format!("{x:>7.2}") };
    for x in &w.people {
        s += &format!("\n{}{}\n{:<12} {:<34}{days}{:>8}{:>8}{:>8}\n", x.name, if x.trade.is_empty() { String::new() } else { format!(" ({})", x.trade) }, "ID", "Task", "Total", "Planned", "Left");
        for r in &x.rows { s += &format!("{:<12} {:<34}{}{:>8.2}{:>8.2}{:>8.2}\n", r.id, r.name.chars().take(33).collect::<String>(), r.h.iter().map(|&h| num(h)).collect::<String>(), r.total, r.planned, r.remaining) }
        s += &format!("{:<12} {:<34}{}{:>8.2}{:>8.2}\n", "", "Total", x.day.iter().map(|&h| num(h)).collect::<String>(), x.total, x.planned);
        let over: Vec<String> = x.over.iter().zip(&w.days).filter(|(o, _)| **o).map(|(_, d)| d.format("%a %d").to_string()).collect();
        if !over.is_empty() { s += &format!("Over their working hours on {}\n", over.join(", ")) }
    }
    if w.people.is_empty() { s += "\nNo hours and no work this week.\n" }
    s
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::doc::{Doc, Op};

    const F: &str = "%Y-%m-%d";
    fn d(m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, day).unwrap_or_default() }
    /// A plan of the engineering template, and a person on a task (resource uid, task uid).
    fn plan() -> (Doc, u32, u32) {
        let p = crate::templates::build(&crate::templates::TEMPLATES[0], d(11, 2));
        let (task, res) = p.tasks.iter().enumerate().filter(|(i, t)| !p.is_summary(*i) && t.dur > 0).find_map(|(_, t)| t.res.first().map(|a| (t.uid, a.res))).unwrap_or((2, 1));
        (Doc::new(p), res, task)
    }

    #[test]
    fn hours_are_kept_compact_and_each_edit_is_one_step() {
        let (mut doc, r, t) = plan();
        let n = doc.undo_len();
        doc.apply(Op::Hours { cells: vec![(r, t, d(11, 4), 8.0), (r, t, d(11, 2), 7.5), (r, t, d(11, 3), 0.0)], add: false }, F).unwrap();
        assert_eq!(doc.undo_len(), n + 1, "one Undo step");
        let b = doc.p.hours.row(r, t).cloned().unwrap();
        assert_eq!((b.from, b.h.clone()), (d(11, 2), vec![7.5, 0.0, 8.0]));
        // clearing the ends trims the run; clearing everything removes the row
        doc.apply(Op::Hours { cells: vec![(r, t, d(11, 2), 0.0)], add: false }, F).unwrap();
        assert_eq!(doc.p.hours.row(r, t).map(|b| (b.from, b.h.len())), Some((d(11, 4), 1)));
        doc.apply(Op::Hours { cells: vec![(r, t, d(11, 4), 0.0)], add: false }, F).unwrap();
        assert!(doc.p.hours.is_empty());
        doc.undo();
        assert_eq!(doc.p.hours.get(r, t, d(11, 4)), 8.0);
        // bad hours, a summary, a person not on the task (unless added at 0 units), a material
        assert!(doc.apply(Op::Hours { cells: vec![(r, t, d(11, 5), 25.0)], add: false }, F).is_err());
        let sum = doc.p.tasks.iter().enumerate().find(|(i, _)| doc.p.is_summary(*i)).map(|x| x.1.uid).unwrap();
        assert!(doc.apply(Op::Hours { cells: vec![(r, sum, d(11, 5), 2.0)], add: true }, F).unwrap_err().contains("summary"));
        let other = doc.p.tasks.iter().enumerate().find(|(i, x)| !doc.p.is_summary(*i) && !x.res.iter().any(|a| a.res == r)).map(|x| x.1.uid).unwrap();
        assert!(doc.apply(Op::Hours { cells: vec![(r, other, d(11, 5), 2.0)], add: false }, F).unwrap_err().contains("not assigned"));
        let before = doc.p.tasks.iter().find(|x| x.uid == other).map(|x| x.dur);
        doc.apply(Op::Hours { cells: vec![(r, other, d(11, 5), 2.0)], add: true }, F).unwrap();
        let x = doc.p.tasks.iter().find(|x| x.uid == other).unwrap();
        assert!(x.res.iter().any(|a| a.res == r && a.units == 0.0) && Some(x.dur) == before, "assigned at 0 units, dates kept");
        // a deleted task takes its hours with it
        doc.apply(Op::Delete { uids: vec![other] }, F).unwrap();
        assert!(doc.p.hours.rows.iter().all(|b| b.task != other));
    }

    #[test]
    fn the_week_shows_planned_and_booked_hours_and_who_is_over() {
        let (mut doc, r, t) = plan();
        let s = crate::sched::schedule(&doc.p).unwrap();
        let i = doc.p.idx(t).unwrap();
        let day = date_of(s.es[i]);
        doc.apply(Op::Hours { cells: vec![(r, t, day, 10.0)], add: false }, F).unwrap();
        let s = crate::sched::schedule(&doc.p).unwrap();
        let w = week(&doc.p, &s, day, Some(r), "assigned");
        assert_eq!(w.days.len(), 7);
        assert_eq!(w.from.weekday(), chrono::Weekday::Sat, "the week starts the day after the reporting week ends (Friday)");
        let x = &w.people[0];
        let row = x.rows.iter().find(|x| x.uid == t).unwrap();
        let j = w.days.iter().position(|&x| x == day).unwrap();
        assert_eq!((row.h[j], row.total), (10.0, 10.0));
        assert!(row.planned > 0.0 && row.work >= row.planned && row.remaining == (row.work - 10.0).max(0.0));
        assert!(x.over[j], "10 hours on an 8-hour day is over");
        // another plan week start: Monday when the week ends on Sunday
        doc.p.periods.week_end = 6;
        assert_eq!(week_start(&doc.p, d(11, 5)), d(11, 2));
        // everyone: only people with work or hours that week
        let all = week(&doc.p, &s, day, None, "assigned");
        assert!(all.people.iter().all(|p| !p.rows.is_empty() || p.total > 0.0) && all.people.iter().any(|p| p.uid == r));
    }

    #[test]
    fn fill_copies_last_week_and_the_planned_hours_into_empty_days_only() {
        let (mut doc, r, t) = plan();
        let s = crate::sched::schedule(&doc.p).unwrap();
        let i = doc.p.idx(t).unwrap();
        let day = date_of(s.es[i]);
        let w0 = week_start(&doc.p, day);
        doc.apply(Op::HoursFill { what: "planned".into(), res: vec![r], tasks: vec![], week: day }, F).unwrap();
        let w = week(&doc.p, &crate::sched::schedule(&doc.p).unwrap(), day, Some(r), "assigned");
        let row = w.people[0].rows.iter().find(|x| x.uid == t).unwrap();
        assert_eq!(row.h, row.plan, "planned hours filled");
        let typed = w.days.iter().zip(&row.h).find(|x| *x.1 > 0.0).map(|x| *x.0).unwrap();
        doc.apply(Op::Hours { cells: vec![(r, t, typed, 3.0)], add: false }, F).unwrap();
        doc.apply(Op::HoursFill { what: "last".into(), res: vec![r], tasks: vec![t], week: w0 + Duration::days(7) }, F).unwrap();
        assert_eq!(doc.p.hours.get(r, t, typed + Duration::days(7)), 3.0);
        assert!(doc.apply(Op::HoursFill { what: "last".into(), res: vec![r], tasks: vec![t], week: w0 + Duration::days(7) }, F).is_err(), "nothing left to copy");
    }

    #[test]
    fn apply_to_progress_sets_starts_work_and_percent_but_never_finishes_or_touches_protected_tasks() {
        let (mut doc, r, t) = plan();
        let s = crate::sched::schedule(&doc.p).unwrap();
        let i = doc.p.idx(t).unwrap();
        let day = date_of(s.es[i]);
        let plan = planned_work(&doc.p, &doc.p.tasks[i]) / 60.0;
        let n = doc.undo_len();
        doc.apply(Op::Hours { cells: vec![(r, t, day, 4.0), (r, t, day + Duration::days(1), 4.0)], add: false }, F).unwrap();
        let a = Apply { to: Some(day + Duration::days(6)), method: "ratio".into(), ..Default::default() };
        let pv = preview(&doc.p, &a, F).unwrap();
        assert_eq!(pv.changes.len(), 1);
        assert_eq!(pv.changes[0].pct, round_pct(800.0 / plan).min(99.0));
        doc.apply(Op::HoursApply(a.clone()), F).unwrap();
        assert_eq!(doc.undo_len(), n + 2, "the hours and the apply: two steps");
        let x = &doc.p.tasks[i];
        assert_eq!((x.act_start, x.act_finish.is_none()), (Some(day), true));
        let c = crate::fields::Calc::new(&doc.p, F, day);
        assert!((c.l.awork[i] - 480.0).abs() < 0.01, "actual work is the hours booked: {}", c.l.awork[i]);
        // far more hours than planned: still not finished
        let many: Vec<Cell> = (2..30).map(|k| (r, t, day + Duration::days(k), 12.0)).collect();
        doc.apply(Op::Hours { cells: many, add: false }, F).unwrap();
        doc.apply(Op::HoursApply(Apply { to: Some(day + Duration::days(40)), ..a.clone() }), F).unwrap();
        assert!(doc.p.tasks[i].pct <= 99.0 && doc.p.tasks[i].act_finish.is_none());
        // keep: % stays; cost from the hours when chosen
        let pct = doc.p.tasks[i].pct;
        doc.apply(Op::Set { uid: t, field: "pct".into(), value: "20".into() }, F).unwrap();
        doc.apply(Op::HoursApply(Apply { to: Some(day + Duration::days(40)), method: "keep".into(), cost: true, ..Default::default() }), F).unwrap();
        assert!(doc.p.tasks[i].pct == 20.0 && pct > 20.0 && doc.p.hours.cost);
        // a protected task is listed, left unless named
        doc.apply(Op::Set { uid: t, field: "protect".into(), value: "Yes".into() }, F).unwrap();
        let pv = preview(&doc.p, &a, F).unwrap();
        assert!(pv.changes[0].protected && !pv.changes[0].take);
        assert!(doc.apply(Op::HoursApply(a.clone()), F).is_err(), "nothing else to apply");
        doc.apply(Op::HoursApply(Apply { tasks: vec![t], ..a }), F).unwrap();
    }

    #[test]
    fn the_spreadsheet_layout_goes_out_and_comes_back() {
        let (mut doc, r, t) = plan();
        let s = crate::sched::schedule(&doc.p).unwrap();
        let i = doc.p.idx(t).unwrap();
        let day = date_of(s.es[i]);
        doc.apply(Op::Hours { cells: vec![(r, t, day, 6.0)], add: false }, F).unwrap();
        let s = crate::sched::schedule(&doc.p).unwrap();
        let lines = export(&doc.p, &s, week_start(&doc.p, day), week_start(&doc.p, day) + Duration::days(6), Some(r));
        assert!(lines.len() >= 7 && lines.iter().any(|l| l.hours == Some(6.0)) && lines.iter().any(|l| l.hours.is_none()));
        let dir = std::env::temp_dir().join(format!("datum-ts-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for ext in ["csv", "xlsx"] {
            let f = dir.join(format!("week.{ext}"));
            write(&f, &lines).unwrap();
            let (_, mut rows) = crate::io::table::read_sheet(&f, None).unwrap();
            assert_eq!(rows[0], HEAD.map(String::from).to_vec());
            // someone fills in a day, adds an unknown person and a task that does not exist
            let k = rows.iter().position(|x| x.get(4).is_none_or(|h| h.is_empty()) && x[0] != "Person").unwrap();
            rows[k].resize(5, String::new());
            rows[k][4] = "7.5".into();
            rows.push(vec!["Nobody".into(), "X1".into(), "Task".into(), day.to_string(), "1".into()]);
            rows.push(vec![rows[1][0].clone(), "NOPE".into(), "No such task".into(), day.to_string(), "1".into()]);
            let im = import(&doc.p, &rows, F).unwrap();
            assert!(im.cells.iter().any(|c| c.3 == 7.5) && im.cells.iter().any(|c| c.3 == 6.0), "{im:?}");
            assert_eq!((im.unknown_people.clone(), im.unknown_tasks.len()), (vec!["Nobody".to_string()], 1));
            let mut d2 = Doc::new(doc.p.clone());
            d2.apply(Op::Hours { cells: im.cells, add: false }, F).unwrap();
            assert_eq!(d2.p.hours.of(r).iter().map(|b| b.sum(None, day + Duration::days(400))).sum::<f64>(), 13.5);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn assistants_reports_and_manpower_see_the_hours() {
        let (mut doc, r, t) = plan();
        let s = crate::sched::schedule(&doc.p).unwrap();
        let day = date_of(s.es[doc.p.idx(t).unwrap()]);
        let name = doc.p.resources.iter().find(|x| x.uid == r).unwrap().name.clone();
        let n = doc.undo_len();
        let a = serde_json::json!({ "person": name, "entries": [{ "uid": t, "date": day.to_string(), "hours": 6 }, { "uid": t, "date": (day + Duration::days(1)).to_string(), "hours": "2.5" }] });
        let w = crate::assist::call(&mut doc, F, day, "book_hours", &a).unwrap();
        assert_eq!(doc.undo_len(), n + 1, "one Undo step");
        assert!(w["people"][0]["rows"].as_array().unwrap().iter().any(|x| x["uid"] == t && x["total"] == 8.5), "{w}");
        assert!(crate::assist::changes("book_hours") && !crate::assist::changes("get_timesheet"));
        let w = crate::assist::call(&mut doc, F, day, "get_timesheet", &serde_json::json!({ "week": day.to_string() })).unwrap();
        assert!(w["total"].as_f64() == Some(8.5));
        // a report pack's table by person and week, and Manpower's booked line
        let c = crate::fields::Calc::new(&doc.p, F, day + Duration::days(3));
        let k = crate::pack::Pack { name: "H".into(), items: vec![crate::pack::Item { kind: "hours".into(), ..Default::default() }], ..Default::default() };
        let deck = crate::pack::build(&c, &k);
        assert!(deck.slides.iter().any(|x| x.blocks.iter().any(|b| matches!(b, crate::pack::Block::Table(t) if t.rows.iter().any(|r| r[0] == name)))));
        let m = crate::progress::manpower(&c, "week");
        assert!(m.trades[0].booked.iter().sum::<f64>() > 0.0);
    }

    #[test]
    fn a_big_plan_books_a_week_fast() {
        // 20,000 tasks, 200 people with hours over a year: the week of one person stays quick.
        let mut p = Project::new("Big", d(1, 5));
        for k in 0..200u32 { p.resources.push(Resource { uid: k + 1, name: format!("Person {k}"), kind: ResKind::Work, max: 1.0, ..Default::default() }) }
        for k in 0..20_000u32 {
            let mut t = p.new_task(&format!("T{k}"), 0, 5 * 480);
            t.constraint = Constraint::SNET;
            t.cdate = Some(d(1, 5) + Duration::days((k % 300) as i64));
            t.res.push(Assign { res: k % 200 + 1, units: 1.0, ..Default::default() });
            p.tasks.push(t);
        }
        for k in 0..20_000u32 { let from = d(1, 5) + Duration::days((k % 300) as i64); p.hours.rows.push(Booked { res: k % 200 + 1, task: k + 1, from, h: vec![8.0; 5] }) }
        p.normalize();
        let s = crate::sched::schedule(&p).unwrap();
        let t0 = std::time::Instant::now();
        let w = week(&p, &s, d(1, 5) + Duration::days(107), Some(7), "assigned");
        let el = t0.elapsed();
        assert!(!w.people[0].rows.is_empty());
        assert!(el.as_millis() < if cfg!(debug_assertions) { 1500 } else { 150 }, "{el:?}");
    }
}
