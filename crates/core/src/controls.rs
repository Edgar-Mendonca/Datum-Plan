//! Project-controls visuals for dashboards and reports: SPI, CPI and SPI(t) over the closed periods,
//! critical and near-critical counts and the float of the driving path per period, what changed
//! since the last period, variance by phase, and progress by phase and period (a heat grid).
use crate::{cal::{at, DAY}, fields::Calc, model::Snapshot, progress, report::{history, period_ends, progress_at, share, weights}};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Total float (working days) up to which an unfinished task that is not critical counts as near-critical,
/// unless the plan sets its own (`Limits::near`).
pub const NEAR_DAYS: f64 = 10.0;

/// One closed period (a snapshot) or the status date now.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct PerfPoint {
    /// The day (days since 1970-01-01) and the snapshot's label ("" for now).
    pub day: i64,
    pub label: String,
    pub now: bool,
    pub spi: Option<f64>,
    pub cpi: Option<f64>,
    pub spi_t: Option<f64>,
    /// Unfinished critical and near-critical tasks, and the float of the driving path (the least
    /// total float of the unfinished tasks, working days). None where an old snapshot did not record float.
    pub crit: Option<usize>,
    pub near: Option<usize>,
    pub float: Option<f64>,
}

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct PerfTrend { pub points: Vec<PerfPoint>, pub near_days: f64 }

fn dated<'a>(c: &Calc<'a>) -> Vec<&'a Snapshot> {
    let mut v: Vec<&Snapshot> = c.p.snapshots.iter().filter(|x| x.date.is_some()).collect();
    v.sort_by_key(|x| x.date);
    v
}
/// The day of the status (or progress) date, as days since 1970.
fn now_day(c: &Calc) -> i64 { (c.progress_at() - 1).div_euclid(DAY) }
fn leaf(c: &Calc, i: usize) -> bool { !c.s.summary[i] && !c.s.off[i] }

/// SPI at instant `t` from each task's share done (0–1, by uid): earned value over planned value
/// against baseline 0, or, in a plan without baseline costs, % complete over planned % (by duration).
fn spi_at(c: &Calc, t: i64, done: &HashMap<u32, f64>) -> Option<f64> {
    let (p, s) = (c.p, &c.s);
    let (mut pv, mut ev, mut pw, mut aw) = (0.0, 0.0, 0.0, 0.0);
    for i in (0..p.tasks.len()).filter(|&i| leaf(c, i)) {
        let task = &p.tasks[i];
        let Some(&d) = done.get(&task.uid) else { continue };
        let (bs, bf, cost) = task.bls.get(&0).map_or((s.es[i], s.ef[i], 0.0), |b| (b.start, b.finish, b.cost));
        let (sh, w) = (share(&s.cals[s.ci[i]], bs, bf, t), task.weight().max(0) as f64);
        (pv, ev, pw, aw) = (pv + cost * sh, ev + cost * d, pw + w * sh, aw + w * d);
    }
    if pv > 0.0 { Some(ev / pv) } else { (pw > 1e-9).then_some(aw / pw) }
}

/// Counts and float from task rows: (uid, critical, total float in minutes, finished).
fn float_of(c: &Calc, rows: impl Iterator<Item = (u32, bool, i64, bool)>) -> (usize, usize, Option<f64>) {
    let dm = c.p.day_min.max(1) as f64;
    let (mut crit, mut near, mut least) = (0, 0, None::<i64>);
    for (uid, cr, tf, finished) in rows {
        if finished || !c.p.idx(uid).is_some_and(|i| leaf(c, i)) { continue }
        if cr { crit += 1 } else if tf as f64 <= c.p.limits.near * dm { near += 1 }
        least = Some(least.map_or(tf, |l| l.min(tf)));
    }
    (crit, near, least.map(|m| m as f64 / dm))
}

/// SPI, CPI and SPI(t), the critical and near-critical counts and the driving path's float at each
/// snapshot, then now (in place of a snapshot of the status date). Snapshots taken before 0.13.5 did not store the indices: SPI and SPI(t) are
/// worked out from their progress against today's baseline, and CPI is left out.
pub fn perf_trend(c: &Calc) -> PerfTrend {
    let (p, s) = (c.p, &c.s);
    let mut points: Vec<PerfPoint> = dated(c).into_iter().map(|x| {
        let d = x.date.unwrap_or_default();
        let t = at(d) + DAY;
        let done: HashMap<u32, f64> = x.rows.iter().map(|r| (r.uid, r.pct / 100.0)).collect();
        let spi = x.spi.or_else(|| if x.rows.is_empty() { None } else { spi_at(c, t, &done) });
        let spi_t = x.spi_t.or_else(|| if x.rows.is_empty() { None } else { progress::earned_schedule_of(c, Some((t, &done))).map(|e| e.spi_t).filter(|v| v.is_finite()) });
        // Rows of snapshots before float was recorded carry no critical flag and no float.
        let has = x.rows.iter().any(|r| r.crit || r.tf != 0);
        let (crit, near, float) = if has { let (a, b, f) = float_of(c, x.rows.iter().map(|r| (r.uid, r.crit, r.tf, r.pct >= 100.0))); (Some(a), Some(b), f) } else { (None, None, None) };
        PerfPoint { day: at(d) / DAY, label: x.label.clone(), now: false, spi, cpi: x.cpi, spi_t, crit, near, float }
    }).collect();
    let today = now_day(c);
    // Now: after the last snapshot, or in place of one taken on the status date (the plan may have changed since).
    if points.last().is_some_and(|l| l.day >= today) { points.pop(); }
    if !p.tasks.is_empty() {
        let sm = c.summary();
        let (crit, near, float) = float_of(c, (0..p.tasks.len()).map(|i| (p.tasks[i].uid, s.critical(p, i), s.tf[i], c.pct[i] >= 100)));
        let spi_t = progress::earned_schedule(c).map(|e| e.spi_t).filter(|v| v.is_finite());
        points.push(PerfPoint { day: today, label: String::new(), now: true, spi: sm.spi, cpi: sm.cpi, spi_t, crit: Some(crit), near: Some(near), float });
    }
    PerfTrend { points, near_days: p.limits.near }
}

/// A task named in the period's changes, with the working days it moved (finish, + later).
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Moved { pub uid: u32, pub name: String, pub days: f64 }

/// What changed since the last closed period: the finish, progress, tasks finished and started,
/// tasks late now that were not, newly critical tasks and the tasks whose finish moved most.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Delta {
    /// The last snapshot before now (its day and label); None when no period was closed.
    pub since: Option<i64>,
    pub label: String,
    /// Project finish then and now (days since 1970), and the move in working days (+ later).
    pub finish_was: i64,
    pub finish_now: i64,
    pub finish_moved: f64,
    pub pct_was: f64,
    pub pct_now: f64,
    pub finished: usize,
    pub started: usize,
    pub new_late: Vec<Moved>,
    pub new_critical: usize,
    pub added: usize,
    pub slipped: Vec<Moved>,
}

pub fn period_delta(c: &Calc) -> Delta {
    let (p, s) = (c.p, &c.s);
    let today = now_day(c);
    // The last snapshot before today (one taken today is today's own record: the one before it).
    let snaps = dated(c);
    let Some(x) = snaps.iter().rev().find(|x| x.date.is_some_and(|d| at(d) / DAY < today)).or(snaps.last()) else { return Delta::default() };
    let d = x.date.unwrap_or_default();
    let pc = &s.cals[p.calendars.iter().position(|k| k.name == p.calendar).unwrap_or(0)];
    let dm = p.day_min.max(1) as f64;
    let wd = |a: i64, b: i64| if b >= a { pc.between(a, b) as f64 / dm } else { -(pc.between(b, a) as f64) / dm };
    let rows: HashMap<u32, &crate::model::SnapRow> = x.rows.iter().map(|r| (r.uid, r)).collect();
    let cut = at(d) + DAY;
    let mut o = Delta { since: Some(at(d) / DAY), label: x.label.clone(), finish_was: (x.finish - 1).div_euclid(DAY), finish_now: (s.finish - 1).div_euclid(DAY), finish_moved: wd(x.finish, s.finish), pct_was: x.pct, ..Default::default() };
    let (mut w, mut done) = (0.0, 0.0);
    for i in (0..p.tasks.len()).filter(|&i| leaf(c, i)) {
        let t = &p.tasks[i];
        (w, done) = (w + t.dur as f64, done + t.dur as f64 * t.pct);
        let Some(r) = rows.get(&t.uid) else { o.added += 1; continue };
        if r.pct < 100.0 && t.pct >= 100.0 { o.finished += 1 }
        if r.pct <= 0.0 && t.pct > 0.0 { o.started += 1 }
        if s.critical(p, i) && !r.crit && x.rows.iter().any(|q| q.crit || q.tf != 0) { o.new_critical += 1 }
        let was_late = r.pct < 100.0 && r.finish <= cut;
        if c.val(i, "late").truth() && !was_late { o.new_late.push(Moved { uid: t.uid, name: t.name.clone(), days: wd(r.finish, s.ef[i]) }) }
        let mv = wd(r.finish, s.ef[i]);
        if t.pct < 100.0 && mv > 0.0 { o.slipped.push(Moved { uid: t.uid, name: t.name.clone(), days: mv }) }
    }
    o.pct_now = if w > 0.0 { done / w } else { 0.0 };
    o.slipped.sort_by(|a, b| b.days.total_cmp(&a.days).then(a.uid.cmp(&b.uid)));
    o.slipped.truncate(5);
    o.new_late.truncate(20);
    o
}

/// One phase (a summary task) at the status date: planned and actual % (weighted as the plan's
/// periods), actual − planned, and its forecast finish against baseline 0 (working days, + late).
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct VarRow { pub uid: u32, pub name: String, pub planned: f64, pub actual: f64, pub var: f64, pub days: Option<f64> }

/// The summary tasks at outline `level` (1 = top), or each one's own top summaries when deeper
/// levels are missing, in plan order.
fn phases(c: &Calc, level: u8) -> Vec<usize> {
    let (p, s) = (c.p, &c.s);
    let lv = level.clamp(1, 9) - 1;
    (0..p.tasks.len()).filter(|&i| s.summary[i] && !s.off[i] && p.tasks[i].level == lv).collect()
}

pub fn wbs_variance(c: &Calc, level: u8) -> Vec<VarRow> {
    let (p, s) = (c.p, &c.s);
    let (w, _) = weights(c, &p.periods.weight);
    let h = history(c);
    let t = c.progress_at();
    let pc = &s.cals[p.calendars.iter().position(|k| k.name == p.calendar).unwrap_or(0)];
    let dm = p.day_min.max(1) as f64;
    phases(c, level).into_iter().filter_map(|i| {
        let sub: Vec<usize> = p.subtree(i).filter(|&j| w[j] > 0.0).collect();
        let tw: f64 = sub.iter().map(|&j| w[j]).sum();
        if tw <= 0.0 { return None }
        let (mut a, mut b) = (0.0, 0.0);
        for &j in &sub { let v = progress_at(c, j, t, &h); (a, b) = (a + w[j] * v.0, b + w[j] * v.1) }
        let (planned, actual) = (a / tw * 100.0, b / tw * 100.0);
        let days = p.tasks[i].bls.get(&0).map(|bl| if s.ef[i] >= bl.finish { pc.between(bl.finish, s.ef[i]) as f64 / dm } else { -(pc.between(s.ef[i], bl.finish) as f64) / dm });
        Some(VarRow { uid: p.tasks[i].uid, name: p.tasks[i].name.clone(), planned, actual, var: actual - planned, days })
    }).collect()
}

/// Progress by phase and period: the last `n` period ends up to the one holding the status date,
/// and per row (the whole plan, then each phase) the cumulative planned and actual % at each.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Heat { pub days: Vec<i64>, pub rows: Vec<HeatRow> }
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct HeatRow { pub uid: u32, pub name: String, pub planned: Vec<f64>, pub actual: Vec<f64> }

pub fn progress_heat(c: &Calc, unit: &str, level: u8, n: usize) -> Heat {
    let p = c.p;
    if p.tasks.is_empty() { return Heat::default() }
    let (w, _) = weights(c, &p.periods.weight);
    let h = history(c);
    let dd = c.progress_at();
    let sd = dd / DAY - 1;
    let ends = period_ends(c, if unit == "month" { "month" } else { "week" });
    let k = ends.iter().position(|&e| e >= sd).unwrap_or(ends.len().saturating_sub(1));
    let days: Vec<i64> = ends[k.saturating_sub(n.clamp(1, 52) - 1)..ends.len().min(k + 1)].to_vec();
    let row = |uid: u32, name: String, tasks: Vec<usize>| {
        let tw: f64 = tasks.iter().map(|&j| w[j]).sum::<f64>().max(1e-9);
        let at_ = |d: i64, which: usize| tasks.iter().map(|&j| { let v = progress_at(c, j, ((d + 1) * DAY).min(if which == 1 { dd } else { i64::MAX }), &h); w[j] * if which == 0 { v.0 } else { v.1 } }).sum::<f64>() / tw * 100.0;
        HeatRow { uid, name, planned: days.iter().map(|&d| at_(d, 0)).collect(), actual: days.iter().map(|&d| at_(d, 1)).collect() }
    };
    let mut rows = vec![row(0, p.name.clone(), (0..p.tasks.len()).filter(|&i| w[i] > 0.0).collect())];
    for i in phases(c, level) { rows.push(row(p.tasks[i].uid, p.tasks[i].name.clone(), p.subtree(i).filter(|&j| w[j] > 0.0).collect())) }
    Heat { days, rows }
}

/// When a key figure is on track, to watch, or behind: indices (SPI, CPI) at or above `idx.0` are on
/// track and below `idx.1` behind; progress (actual − planned, points) and the finish (working days
/// late against baseline 0) the same way, the other way round. The window explains these in a tooltip.
/// `near`: the total float (working days) up to which unfinished work that is not critical is near-critical.
/// Kept with the plan (Project Information); a plan saved before 0.13.15 takes `LIMITS`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Limits { pub idx: (f64, f64), pub pts: (f64, f64), pub days: (f64, f64), pub near: f64 }
pub const LIMITS: Limits = Limits { idx: (0.95, 0.85), pts: (2.0, 5.0), days: (0.0, 10.0), near: NEAR_DAYS };
impl Default for Limits { fn default() -> Self { LIMITS } }
impl Limits {
    /// Limits that make sense: numbers, the "on track" limit on the right side of the "behind" one,
    /// SPI and CPI from 0 to 5, points from 0 to 100, days and the near-critical float from 0 to 1000.
    pub fn clean(&mut self) {
        let fix = |v: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(0.0, hi) } else { d };
        let (good, bad) = (fix(self.idx.0, 5.0, 0.95), fix(self.idx.1, 5.0, 0.85));
        self.idx = (good.max(bad), good.min(bad));
        for (x, hi, d) in [(&mut self.pts, 100.0, LIMITS.pts), (&mut self.days, 1000.0, LIMITS.days)] {
            let (a, b) = (fix(x.0, hi, d.0), fix(x.1, hi, d.1));
            *x = (a.min(b), a.max(b));
        }
        self.near = fix(self.near, 1000.0, NEAR_DAYS);
    }
}

/// "ok", "watch" or "behind" for a value where more is better, against the limits (good, bad).
pub fn rag(v: f64, good: f64, bad: f64) -> String { (if v >= good { "ok" } else if v >= bad { "watch" } else { "behind" }).into() }

/// One figure of the dashboard's strip: a count (of `of`), and the filter that lists those tasks
/// in the Gantt chart (None: the figure opens its own view, as open risks do).
#[derive(Serialize, Debug, Default, Clone)]
pub struct DashStat { pub key: String, pub n: usize, pub of: Option<usize>, pub filter: Option<crate::query::Filter> }

/// A task finishing later than in baseline 0, by working days.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Slip { pub uid: u32, pub code: String, pub name: String, pub days: f64, pub crit: bool }

/// The Project Dashboard's figures: progress against plan, the finish against the baseline, the
/// cost at completion, a status for each (the plan's `Limits`), the strip of counts and the tasks slipping most.
#[derive(Serialize, Debug, Default, Clone)]
pub struct DashFigures {
    /// Actual and planned % at the status date (weighted as the plan's periods).
    pub actual: f64,
    pub planned: f64,
    /// Forecast finish against baseline 0 in working days (+ later); None without a baseline.
    pub finish_days: Option<f64>,
    /// Budget at completion and the estimate at completion (BAC ÷ CPI); None without costs.
    pub bac: Option<f64>,
    pub eac: Option<f64>,
    /// "ok", "watch", "behind" or "" (no figure) for progress, the finish, SPI and CPI.
    pub progress_st: String,
    pub finish_st: String,
    pub spi_st: String,
    pub cpi_st: String,
    pub limits: Option<Limits>,
    pub stats: Vec<DashStat>,
    pub slipping: Vec<Slip>,
    /// The days the "milestones due" figure looks ahead.
    pub due_days: i64,
    /// Forecasts past a protected date.
    pub protect: Vec<crate::protect::Warn>,
}

pub fn dash_figures(c: &Calc, unit: &str) -> DashFigures {
    use crate::query::{Filter, Rule};
    let (p, s) = (c.p, &c.s);
    let sm = c.summary();
    let rep = crate::report::period_report(c, if unit == "month" { "month" } else { "week" }, None);
    let pc = &s.cals[p.calendars.iter().position(|k| k.name == p.calendar).unwrap_or(0)];
    let dm = p.day_min.max(1) as f64;
    let wd = |a: i64, b: i64| if b >= a { pc.between(a, b) as f64 / dm } else { -(pc.between(b, a) as f64) / dm };
    let bl_end = p.tasks.iter().filter_map(|t| t.bls.get(&0).map(|b| b.finish)).max();
    let finish_days = bl_end.map(|b| wd(b, s.finish));
    let top = |v: &[f64]| (0..p.tasks.len()).filter(|&i| p.tasks[i].level == 0 && !s.off[i]).map(|i| v[i]).sum::<f64>();
    let bac = Some(top(&c.ev.bac)).filter(|v| *v > 0.0);
    let eac = bac.zip(sm.cpi).filter(|(_, k)| *k > 0.0).map(|(b, k)| b / k);
    let leaves: Vec<usize> = (0..p.tasks.len()).filter(|&i| leaf(c, i)).collect();
    let rule = |f: &str, t: &str, v: &str, v2: &str| Rule { field: f.into(), test: t.into(), value: v.into(), value2: v2.into(), or: false };
    let filter = |name: &str, rules: Vec<Rule>| Filter { name: name.into(), rules, summaries: true, highlight: false };
    let fmt = |d: i64| crate::cal::date_of(d * DAY).format(&c.fmt).to_string();
    const DUE: i64 = 30;
    let today = now_day(c);
    let open = |f: Filter| leaves.iter().filter(|&&i| c.matches(i, &f)).count();
    let stat = |key: &str, of: Option<usize>, f: Filter| DashStat { key: key.into(), n: open(f.clone()), of, filter: Some(f) };
    let stats = vec![
        stat("done", Some(leaves.len()), filter("Completed Tasks", vec![rule("pct", "equals", "100", "")])),
        stat("late", None, filter("Late Tasks", vec![rule("late", "equals", "Yes", "")])),
        stat("critical", None, filter("Critical", vec![rule("critical", "equals", "Yes", ""), rule("pct", "is less than", "100", "")])),
        stat("near", None, filter("Near-critical", vec![rule("critical", "equals", "No", ""), rule("pct", "is less than", "100", ""), rule("tf", "is less than or equal to", &format!("{}d", p.limits.near), "")])),
        stat("msdue", None, filter("Milestones due", vec![rule("milestone", "equals", "Yes", ""), rule("pct", "is less than", "100", ""), rule("finish", "is within", &fmt(today), &fmt(today + DUE))])),
        DashStat { key: "risks".into(), n: p.risks.iter().filter(|r| r.status != "Closed").count(), of: None, filter: None },
    ];
    let mut slipping: Vec<Slip> = leaves.iter().filter(|&&i| c.pct[i] < 100).filter_map(|&i| {
        let bl = p.tasks[i].bls.get(&0)?;
        let days = wd(bl.finish, s.ef[i]);
        (days > 0.05).then(|| Slip { uid: p.tasks[i].uid, code: p.tasks[i].code.clone(), name: p.tasks[i].name.clone(), days, crit: s.critical(p, i) })
    }).collect();
    slipping.sort_by(|a, b| b.days.total_cmp(&a.days));
    slipping.truncate(5);
    let (l, has) = (p.limits.clone(), !p.tasks.is_empty());
    DashFigures {
        actual: rep.actual, planned: rep.planned, finish_days, bac, eac,
        progress_st: if has { rag(rep.actual - rep.planned, -l.pts.0, -l.pts.1) } else { String::new() },
        finish_st: finish_days.map_or(String::new(), |d| rag(-d, -l.days.0, -l.days.1)),
        spi_st: sm.spi.map_or(String::new(), |v| rag(v, l.idx.0, l.idx.1)),
        cpi_st: sm.cpi.map_or(String::new(), |v| rag(v, l.idx.0, l.idx.1)),
        limits: Some(l), stats, slipping, due_days: DUE, protect: crate::protect::warnings(c),
    }
}
