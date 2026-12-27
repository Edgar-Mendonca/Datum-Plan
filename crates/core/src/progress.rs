//! Progress history: manpower planned against work done by trade, earned schedule, rules of
//! credit, and the look-ahead with its constraint log.
use crate::{cal::{date_of, DAY}, fields::Calc, load::buckets, model::*, report::{history, progress_at, share, weights}};
use serde::Serialize;
use std::collections::BTreeMap;

/// Built-in rules of credit for common kinds of work (weights in %).
pub fn credit_library() -> Vec<CreditRule> {
    let r = |name: &str, steps: &[(&str, f64)]| CreditRule { name: name.into(), steps: steps.iter().map(|(n, w)| (n.to_string(), *w)).collect() };
    vec![
        r("Concrete", &[("Formwork", 25.0), ("Reinforcement", 25.0), ("Pour", 40.0), ("Strip and cure", 10.0)]),
        r("Steel erection", &[("Delivered", 10.0), ("Erected", 50.0), ("Bolted and aligned", 30.0), ("Inspected", 10.0)]),
        r("Piping", &[("Spools received", 10.0), ("Erected", 40.0), ("Welded", 30.0), ("Tested", 15.0), ("Insulated", 5.0)]),
        r("Cable", &[("Pulled", 60.0), ("Terminated", 30.0), ("Tested", 10.0)]),
        r("Equipment", &[("Set", 40.0), ("Aligned", 25.0), ("Connected", 25.0), ("Commissioned", 10.0)]),
        r("Document", &[("Drafted", 50.0), ("Checked", 25.0), ("Approved and issued", 25.0)]),
        r("Software feature", &[("Designed", 20.0), ("Built", 50.0), ("Reviewed", 15.0), ("Tested", 15.0)]),
    ]
}

#[derive(Serialize, Debug, Default)]
pub struct Trade { pub name: String, pub planned: Vec<f64>, pub actual: Vec<Option<f64>>, pub forecast: Vec<Option<f64>>,
    /// People from the hours booked in the timesheet (empty when the plan has none).
    #[serde(skip_serializing_if = "Vec::is_empty")] pub booked: Vec<f64> }

/// People per period by trade: planned (baseline, or current dates without one), work done
/// (earned hours from progress) and forecast for the rest.
#[derive(Serialize, Debug, Default)]
pub struct Manpower { pub buckets: Vec<i64>, pub unit: String, pub status_day: i64, pub trades: Vec<Trade> }

/// Minutes per period: planned, done, forecast.
type Series = (Vec<f64>, Vec<f64>, Vec<f64>);

pub fn manpower(c: &Calc, unit: &str) -> Manpower {
    let (lo, hi) = span(c);
    let b = buckets(lo, hi.max(lo), unit);
    let ends = ends_of(&b, unit);
    let person = person_minutes(c, &b, &ends);
    let rows = trade_minutes(c, &b, &ends, false);
    let nb = b.len();
    let first_future = first_future(c, &b);
    // Booked hours per trade and period, where the timesheet has any.
    let mut booked: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let p = c.p;
    for ((k, d), m) in crate::timesheet::by_day(p) {
        let Some(j) = b.iter().zip(&ends).position(|(&a, &e)| d >= a && d < e) else { continue };
        let g = p.resources[k].group.trim();
        for name in ["All trades", if g.is_empty() { "No trade" } else { g }] { booked.entry(name.to_string()).or_insert_with(|| vec![0.0; nb])[j] += m }
    }
    let mk = |name: String, v: &Series| Trade {
        planned: (0..nb).map(|j| v.0[j] / person[j]).collect(),
        actual: (0..nb).map(|j| (j < first_future).then(|| v.1[j] / person[j])).collect(),
        forecast: (0..nb).map(|j| (j + 1 >= first_future).then(|| v.2[j] / person[j])).collect(),
        booked: if p.hours.rows.is_empty() { vec![] } else { (0..nb).map(|j| booked.get(&name).map_or(0.0, |v| v[j]) / person[j]).collect() },
        name,
    };
    let mut total = (vec![0.0; nb], vec![0.0; nb], vec![0.0; nb]);
    for v in rows.values() { for j in 0..nb { total.0[j] += v.0[j]; total.1[j] += v.1[j]; total.2[j] += v.2[j] } }
    let mut names: Vec<String> = rows.keys().cloned().collect();
    names.sort_by_key(|x| (x == "No trade", x == UNASSIGNED));
    let mut trades = vec![mk("All trades".into(), &total)];
    trades.extend(names.into_iter().map(|x| { let v = &rows[&x]; mk(x, v) }));
    Manpower { buckets: b, unit: unit.into(), status_day: c.progress_at() / DAY - 1, trades }
}

/// The first and last day of the plan's work, baseline and current dates together.
fn span(c: &Calc) -> (i64, i64) {
    let (p, s) = (c.p, &c.s);
    let bl = |i: usize| p.tasks[i].bls.get(&0).map_or((s.es[i], s.ef[i]), |b| (b.start, b.finish));
    let leaves: Vec<usize> = (0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i]).collect();
    let lo = leaves.iter().map(|&i| bl(i).0.min(s.es[i])).min().unwrap_or(s.start).div_euclid(DAY);
    let hi = leaves.iter().map(|&i| bl(i).1.max(s.ef[i])).max().unwrap_or(s.finish).div_euclid(DAY);
    (lo, hi)
}
/// The day after each period (the start of the next).
fn ends_of(b: &[i64], unit: &str) -> Vec<i64> {
    let mut ends: Vec<i64> = b.iter().skip(1).copied().collect();
    ends.push(b.last().map_or(1, |&x| buckets(x, x + 400, unit).get(1).copied().unwrap_or(x + 1)));
    ends
}
/// One person's working minutes in each period, on the plan's calendar.
fn person_minutes(c: &Calc, b: &[i64], ends: &[i64]) -> Vec<f64> {
    let p = c.p;
    let pc = &c.s.cals[p.calendars.iter().position(|x| x.name == p.calendar).unwrap_or(0)];
    b.iter().zip(ends).map(|(&a, &e)| (a..e).map(|d| pc.day_minutes(date_of(d * DAY)) as f64).sum::<f64>().max(1.0)).collect()
}
/// The first period that starts on or after the status date (work done is shown before it).
fn first_future(c: &Calc, b: &[i64]) -> usize {
    let dd = c.progress_at();
    b.iter().position(|&d| d * DAY >= dd).unwrap_or(b.len())
}
/// The trade of work by people with Group `g`.
fn trade_name(g: &str) -> String { let g = g.trim(); if g.is_empty() { "No trade".into() } else { g.into() } }
/// Baseline work that no one did when it was saved and no one is assigned to now (older files).
pub const UNASSIGNED: &str = "Unassigned";

/// Minutes of work per trade (a work resource's Group) and period: planned over the baseline dates,
/// earned from progress, forecast. With `base_work`, a task's hours are its baseline work as saved:
/// split by the people and trades kept with the baseline (so later changes of people do not change
/// it); for older baselines without them, shared between its trades as their current work is, or
/// "Unassigned" when no one is on the task now.
fn trade_minutes(c: &Calc, b: &[i64], ends: &[i64], base_work: bool) -> BTreeMap<String, Series> {
    let (p, s, l) = (c.p, &c.s, &c.l);
    let bl = |i: usize| p.tasks[i].bls.get(&0).map_or((s.es[i], s.ef[i]), |b| (b.start, b.finish));
    let mut work: BTreeMap<(usize, String), f64> = BTreeMap::new();
    for (&(k, i, _), &m) in &l.assign_daily {
        if p.resources[k].kind == ResKind::Work { *work.entry((i, trade_name(&p.resources[k].group))).or_default() += m }
    }
    if base_work {
        let mut tot: BTreeMap<usize, f64> = BTreeMap::new();
        for ((i, _), m) in &work { *tot.entry(*i).or_default() += m }
        for ((i, _), m) in work.iter_mut() {
            let bw = p.tasks[*i].bls.get(&0).and_then(|x| x.work).unwrap_or(0.0);
            if bw > 0.0 && tot[i] > 0.0 { *m *= bw / tot[i] }
        }
        for (i, t) in p.tasks.iter().enumerate().filter(|&(i, _)| !s.summary[i] && !s.off[i]) {
            let Some(x) = t.bls.get(&0) else { continue };
            if !x.res.is_empty() {
                work.retain(|k, _| k.0 != i);
                for r in &x.res { *work.entry((i, trade_name(&r.group))).or_default() += r.work }
            } else if !tot.contains_key(&i) && x.work.unwrap_or(0.0) > 0.0 {
                work.insert((i, UNASSIGNED.into()), x.work.unwrap_or(0.0));
            }
        }
    }
    let h = history(c);
    let nb = b.len();
    let mut rows: BTreeMap<String, Series> = BTreeMap::new();
    for ((i, t), &m) in &work {
        let (bs, bf) = bl(*i);
        let cal = &s.cals[s.ci[*i]];
        let at = |d: i64| progress_at(c, *i, d * DAY, &h);
        let row = rows.entry(t.clone()).or_insert_with(|| (vec![0.0; nb], vec![0.0; nb], vec![0.0; nb]));
        for j in 0..nb {
            let (a, e) = (b[j], ends[j]);
            row.0[j] += m * (share(cal, bs, bf, e * DAY) - share(cal, bs, bf, a * DAY));
            let (x, y) = (at(a), at(e));
            row.1[j] += m * (y.1 - x.1);
            row.2[j] += m * (y.2 - x.2);
        }
    }
    rows
}

/// Man-hours of one package (plan) and discipline (resource group) per period; an empty package
/// key or discipline is the total over them.
#[derive(Serialize, Debug, Default, Clone)]
pub struct MhRow {
    /// The package's key: its plan's permanent id (made unique); `package` is the name shown.
    pub key: String,
    pub package: String,
    pub discipline: String,
    pub planned: Vec<f64>,
    /// Earned (progress × planned hours) up to the period holding the status date.
    pub earned: Vec<Option<f64>>,
    pub forecast: Vec<Option<f64>>,
    pub planned_cum: Vec<f64>,
    pub earned_cum: Vec<Option<f64>>,
    pub planned_total: f64,
    pub earned_total: f64,
}
/// Planned against earned man-hours by package and discipline, for a master and its subplans.
#[derive(Serialize, Debug, Default)]
pub struct ManHours {
    pub buckets: Vec<i64>,
    pub unit: String,
    pub status_day: i64,
    /// One person's hours in each period (for people = hours ÷ these).
    pub person: Vec<f64>,
    /// The packages' names (unique: a repeated name gets " (2)", " (3)"…) and their keys, in the same order.
    pub packages: Vec<String>,
    pub keys: Vec<String>,
    pub disciplines: Vec<String>,
    /// Per package its disciplines then its total; then each discipline's total; the grand total last.
    pub rows: Vec<MhRow>,
}

/// Man-hours by package (each plan given, by name) and discipline. Planned hours are the baseline
/// work spread over the baseline dates; earned are the planned hours times the progress made in
/// each period. `week_hours` is one person's hours a week (0: the first plan's calendar).
pub fn manhours(plans: &[(String, &Calc)], unit: &str, week_hours: f64) -> ManHours {
    let Some(c0) = plans.first().map(|x| x.1) else { return ManHours { unit: unit.into(), ..Default::default() } };
    let (lo, hi) = plans.iter().map(|x| span(x.1)).fold((i64::MAX, i64::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
    let b = buckets(lo, hi.max(lo), unit);
    let ends = ends_of(&b, unit);
    let nb = b.len();
    let person: Vec<f64> = if week_hours > 0.0 { b.iter().zip(&ends).map(|(&a, &e)| week_hours * (e - a) as f64 / 7.0).collect() } else { person_minutes(c0, &b, &ends).iter().map(|m| m / 60.0).collect() };
    let mut one: Vec<MhRow> = vec![];
    let (mut packages, mut keys): (Vec<String>, Vec<String>) = (vec![], vec![]);
    for (n, (name, c)) in plans.iter().enumerate() {
        let ff = first_future(c, &b);
        let rows = trade_minutes(c, &b, &ends, true);
        if rows.values().all(|v| v.0.iter().all(|&x| x == 0.0)) { continue }
        // Packages are told apart by their plan's id (a plan never saved, or a copy given twice, by its place).
        let id = &c.p.id;
        let key = if id.is_empty() || keys.contains(id) { format!("{id}#{}", n + 1) } else { id.clone() };
        let base = if name.trim().is_empty() { format!("Plan {}", n + 1) } else { name.trim().to_string() };
        let mut label = base.clone();
        let mut k = 2;
        while packages.contains(&label) { label = format!("{base} ({k})"); k += 1 }
        packages.push(label.clone());
        keys.push(key.clone());
        for (t, v) in rows {
            one.push(MhRow { key: key.clone(), package: label.clone(), discipline: t, planned: v.0.iter().map(|m| m / 60.0).collect(),
                earned: (0..nb).map(|j| (j < ff).then(|| v.1[j] / 60.0)).collect(), forecast: (0..nb).map(|j| (j + 1 >= ff).then(|| v.2[j] / 60.0)).collect(), ..Default::default() });
        }
    }
    let mut disciplines: Vec<String> = one.iter().map(|r| r.discipline.clone()).collect();
    disciplines.sort();
    disciplines.dedup();
    disciplines.sort_by_key(|x| (x == "No trade", x == UNASSIGNED));
    let sum = |(key, package): (&str, &str), discipline: &str, rs: &[&MhRow]| {
        let opt = |f: &dyn Fn(&MhRow) -> &Vec<Option<f64>>, j: usize| rs.iter().filter_map(|r| f(r)[j]).fold(None, |a: Option<f64>, x| Some(a.unwrap_or(0.0) + x));
        MhRow { key: key.into(), package: package.into(), discipline: discipline.into(), planned: (0..nb).map(|j| rs.iter().map(|r| r.planned[j]).sum()).collect(),
            earned: (0..nb).map(|j| opt(&|r| &r.earned, j)).collect(), forecast: (0..nb).map(|j| opt(&|r| &r.forecast, j)).collect(), ..Default::default() }
    };
    let mut rows = vec![];
    for (key, pk) in keys.iter().zip(&packages) {
        let mine: Vec<&MhRow> = one.iter().filter(|r| &r.key == key).collect();
        rows.extend(disciplines.iter().filter_map(|d| mine.iter().find(|r| &r.discipline == d).map(|r| (*r).clone())));
        rows.push(sum((key, pk), "", &mine));
    }
    for d in &disciplines { rows.push(sum(("", ""), d, &one.iter().filter(|r| &r.discipline == d).collect::<Vec<_>>())) }
    rows.push(sum(("", ""), "", &one.iter().collect::<Vec<_>>()));
    for r in &mut rows {
        let mut acc = 0.0;
        r.planned_cum = r.planned.iter().map(|x| { acc += x; acc }).collect();
        r.planned_total = acc;
        let mut acc = 0.0;
        r.earned_cum = r.earned.iter().map(|x| x.map(|x| { acc += x; acc })).collect();
        r.earned_total = acc;
    }
    ManHours { buckets: b, unit: unit.into(), status_day: c0.progress_at() / DAY - 1, person, packages, keys, disciplines, rows }
}

/// Earned schedule: the time at which the plan expected the progress made so far.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct EarnedSchedule {
    /// In working days from the planned start: earned schedule, actual time, planned duration.
    pub es: f64,
    pub at: f64,
    pub pd: f64,
    /// SPI(t) = ES / AT; SV(t) = ES − AT (working days); IEAC(t) = PD / SPI(t).
    pub spi_t: f64,
    pub sv_t: f64,
    pub ieac: f64,
    /// Planned and forecast finish (instants).
    pub planned_finish: i64,
    pub forecast_finish: i64,
}

pub fn earned_schedule(c: &Calc) -> Option<EarnedSchedule> { earned_schedule_of(c, None) }

/// Earned schedule at the status date, or at a past instant from each task's share done then
/// (0–1, by uid; a snapshot's progress).
pub(crate) fn earned_schedule_of(c: &Calc, past: Option<(i64, &std::collections::HashMap<u32, f64>)>) -> Option<EarnedSchedule> {
    let (p, s) = (c.p, &c.s);
    let (w, _) = weights(c, &p.periods.weight);
    let tasks: Vec<usize> = (0..p.tasks.len()).filter(|&i| w[i] > 0.0).collect();
    let total: f64 = tasks.iter().map(|&i| w[i]).sum::<f64>();
    if total <= 0.0 { return None }
    let h = history(c);
    let dd = past.map_or_else(|| c.progress_at(), |x| x.0);
    let pct = |t: i64, k: usize| tasks.iter().map(|&i| { let v = progress_at(c, i, t, &h); w[i] * if k == 0 { v.0 } else { v.1 } }).sum::<f64>() / total;
    let ev = match past { Some((_, done)) => tasks.iter().map(|&i| w[i] * done.get(&p.tasks[i].uid).copied().unwrap_or(0.0)).sum::<f64>() / total, None => pct(dd, 1) };
    let bl = |i: usize| p.tasks[i].bls.get(&0).map_or((s.es[i], s.ef[i]), |b| (b.start, b.finish));
    let (start, fin) = (tasks.iter().map(|&i| bl(i).0).min()?, tasks.iter().map(|&i| bl(i).1).max()?);
    if ev <= 0.0 || dd <= start { return None }
    let pc = &s.cals[p.calendars.iter().position(|x| x.name == p.calendar).unwrap_or(0)];
    // The day the planned curve reaches the progress made, interpolated over that day's working time.
    let (mut d, mut prev) = (start.div_euclid(DAY), 0.0);
    let es_t = loop {
        let v = pct((d + 1) * DAY, 0);
        if v >= ev - 1e-9 || (d + 1) * DAY >= fin {
            let frac = ((ev - prev) / (v - prev).max(1e-12)).clamp(0.0, 1.0);
            let work = pc.between(d * DAY, (d + 1) * DAY);
            break if work > 0 { pc.add(pc.next_start(d * DAY), (frac * work as f64) as i64) } else { d * DAY + (frac * DAY as f64) as i64 };
        }
        (prev, d) = (v, d + 1);
    };
    let days = |a: i64, b: i64| pc.between(a, b) as f64 / p.day_min.max(1) as f64;
    // Actual time stops when all the work is done (a plan finished on time stays on time).
    let end = if ev >= 1.0 - 1e-9 { tasks.iter().map(|&i| s.ef[i]).max().unwrap_or(dd).min(dd) } else { dd };
    let (es, at, pd) = (days(start, es_t.max(start)), days(start, end), days(start, fin));
    if at <= 0.0 { return None }
    let spi_t = es / at;
    let ieac = if spi_t > 0.0 { pd / spi_t } else { f64::INFINITY };
    let forecast_finish = if ieac.is_finite() { pc.add(start, (ieac * p.day_min as f64).round() as i64) } else { fin };
    Some(EarnedSchedule { es, at, pd, spi_t, sv_t: es - at, ieac, planned_finish: fin, forecast_finish })
}

#[derive(Serialize, Debug, Default)]
pub struct LookRow { pub uid: u32, pub code: String, pub name: String, pub es: i64, pub ef: i64, pub pct: u8, pub res: String, pub crit: bool, pub open: usize, pub overdue: usize }

/// The tasks to do between the status date and `weeks` weeks later, and whether each is ready
/// (no open constraints in the log).
#[derive(Serialize, Debug, Default)]
pub struct Lookahead { pub from: i64, pub to: i64, pub rows: Vec<LookRow> }

pub fn lookahead(c: &Calc, weeks: u32) -> Lookahead {
    let (p, s) = (c.p, &c.s);
    let from = c.progress_at().div_euclid(DAY);
    let to = from + weeks.clamp(1, 12) as i64 * 7;
    let mut rows: Vec<LookRow> = (0..p.tasks.len())
        .filter(|&i| !s.summary[i] && !s.off[i] && c.pct[i] < 100 && s.es[i] < to * DAY && s.ef[i] > from * DAY)
        .map(|i| {
            let t = &p.tasks[i];
            let open: Vec<&LogItem> = p.log.iter().filter(|x| x.uid == t.uid && x.status != "Cleared").collect();
            LookRow {
                uid: t.uid, code: t.code.clone(), name: t.name.clone(), es: s.es[i], ef: s.ef[i], pct: c.pct[i], res: c.text(i, "res"), crit: s.critical(p, i),
                open: open.len(), overdue: open.iter().filter(|x| x.need.is_some_and(|d| crate::cal::at(d) / DAY < from)).count(),
            }
        })
        .collect();
    rows.sort_by_key(|r| (r.es, r.ef));
    Lookahead { from, to, rows }
}
