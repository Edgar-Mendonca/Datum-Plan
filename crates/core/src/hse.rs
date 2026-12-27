//! HSE (a module): a monthly log of the safety pyramid's six levels and the man-hours worked, with
//! the usual figures: lost time injury frequency (LTIFR), total recordable rate (TRIR), days and safe
//! man-hours since the last lost time injury. A month's man-hours left empty are the plan's earned
//! man-hours (progress::manhours); in a master, the master and the subplans that keep no log of their
//! own count in the master's months, and each subplan with the module on adds its own log.
use crate::{cal::DAY, fields::Calc};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

/// The pyramid's levels, from the top (most severe) to the base.
pub const LEVELS: [&str; 6] = ["Fatalities", "Lost time injuries", "Restricted work / medical treatment", "First aid cases", "Near misses", "Unsafe acts & conditions"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HseMonth {
    /// The month, "YYYY-MM".
    pub month: String,
    /// Man-hours worked; None: the plan's earned man-hours for the month.
    pub hours: Option<f64>,
    /// Counts at each level, top to base (LEVELS).
    pub counts: [u32; 6],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Hse {
    pub months: Vec<HseMonth>,
    /// The rates' base in hours: 1,000,000 (0 or absent) or 200,000.
    #[serde(skip_serializing_if = "is_zero")]
    pub base: u32,
    /// The date of the last lost time injury (for days without LTI); None: from the log.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_lti: Option<NaiveDate>,
    /// Targets for the rates (same base); None: no target.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_ltifr: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_trir: Option<f64>,
}
fn is_zero(x: &u32) -> bool { *x == 0 }
impl Hse {
    pub fn is_empty(&self) -> bool { self.months.is_empty() && self.base == 0 && self.last_lti.is_none() && self.target_ltifr.is_none() && self.target_trir.is_none() }
    pub fn base(&self) -> f64 { if self.base == 0 { 1_000_000.0 } else { self.base as f64 } }
}

/// Months sorted, one row per month, valid months only, counts kept.
pub fn clean(h: &mut Hse) {
    h.months.retain(|m| month_day(&m.month).is_some());
    for m in &mut h.months { if let Some(x) = m.hours { if !(x.is_finite() && x >= 0.0) { m.hours = None } } }
    h.months.sort_by(|a, b| a.month.cmp(&b.month));
    h.months.dedup_by(|b, a| a.month == b.month);
    if h.base != 0 && h.base != 200_000 && h.base != 1_000_000 { h.base = 0 }
    for t in [&mut h.target_ltifr, &mut h.target_trir] { if t.is_some_and(|x| !(x.is_finite() && x >= 0.0)) { *t = None } }
}
fn month_day(m: &str) -> Option<NaiveDate> { NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d").ok() }
fn next_month(d: NaiveDate) -> NaiveDate { (if d.month() == 12 { NaiveDate::from_ymd_opt(d.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(d.year(), d.month() + 1, 1) }).unwrap_or(d) }
fn month_of(d: NaiveDate) -> String { format!("{:04}-{:02}", d.year(), d.month()) }

/// One month of the project: the man-hours (and whether they came from the plan) and the counts.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct HseRow {
    pub month: String, pub hours: f64, pub from_plan: bool, pub typed: Option<f64>, pub counts: [u32; 6], pub recordable: u32, pub cum_hours: f64,
    /// The month holding the status date, up to that day (its hours are so far).
    pub to_date: Option<NaiveDate>,
    /// The rates over the twelve months to the end of this one.
    pub ltifr12: f64, pub trir12: f64,
}
/// One plan's share: a master's own log (with the subplans that keep none) or a subplan's log.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct HsePackage { pub name: String, pub hours: f64, pub counts: [u32; 6], pub recordable: u32 }

#[derive(Serialize, Debug, Default)]
pub struct HseOut {
    pub levels: Vec<String>,
    pub base: f64,
    pub rows: Vec<HseRow>,
    /// Over the whole log, and in the latest month with data.
    pub totals: [u32; 6],
    pub latest: [u32; 6],
    pub latest_month: String,
    pub hours: f64,
    pub ltifr: f64,
    pub trir: f64,
    /// Since the last lost time injury (or fatality): days to the status date, and man-hours.
    pub days_since_lti: Option<i64>,
    pub hours_since_lti: f64,
    pub last_lti: Option<NaiveDate>,
    /// The plans whose logs are added (a master's subplans with the module on).
    pub sources: Vec<String>,
    /// Each level against lost time injuries (1 : n), when any is logged.
    pub ratios: Vec<Option<f64>>,
    pub target_ltifr: Option<f64>,
    pub target_trir: Option<f64>,
    /// By plan, when a master adds its subplans' logs.
    pub packages: Vec<HsePackage>,
}

/// The HSE figures for a plan, or a master and its subplans: `own` is the plan shown (its log, and
/// the earned man-hours of the plans in `own` fill its empty months), `others` the subplans that
/// keep their own log (each with the plans whose earned man-hours fill it: itself).
pub fn view(own: (&Hse, &[(String, &Calc)]), others: &[(String, &Hse, &Calc)], today: NaiveDate) -> HseOut {
    let (h, plans) = own;
    let earned = |cs: &[(String, &Calc)]| -> Vec<(String, f64)> {
        if cs.is_empty() { return vec![] }
        let m = crate::progress::manhours(cs, "month", 0.0);
        let Some(t) = m.rows.iter().find(|r| r.package.is_empty() && r.discipline.is_empty()) else { return vec![] };
        m.buckets.iter().zip(&t.earned).filter_map(|(&b, e)| e.map(|e| (month_of(crate::cal::date_of(b * DAY)), e))).filter(|x| x.1 > 0.0).collect()
    };
    // The status month: the latest month shown.
    let status = plans.first().map(|x| x.1.progress_date()).unwrap_or(today);
    let end = month_of(status);
    let mut logs: Vec<(&Hse, Vec<(String, f64)>)> = vec![(h, earned(plans))];
    for (_, oh, c) in others { logs.push((oh, earned(&[(String::new(), *c)]))) }
    // Every month logged, and the months with earned man-hours up to the status month.
    let mut months: Vec<String> = logs.iter().flat_map(|(l, e)| l.months.iter().map(|m| m.month.clone()).chain(e.iter().map(|x| x.0.clone()).filter(|m| *m <= end))).collect();
    months.sort();
    months.dedup();
    let mut rows = vec![];
    let mut cum = 0.0;
    let mut pk: Vec<HsePackage> = std::iter::once(plans.first().map_or(String::new(), |x| x.0.clone())).chain(others.iter().map(|x| x.0.clone())).map(|name| HsePackage { name, ..Default::default() }).collect();
    for m in months {
        let mut r = HseRow { month: m.clone(), ..Default::default() };
        let mut any_typed = false;
        for (n, (l, e)) in logs.iter().enumerate() {
            let row = l.months.iter().find(|x| x.month == m);
            let hrs = match row.and_then(|x| x.hours) {
                Some(x) => { any_typed = true; x }
                None => { r.from_plan = true; e.iter().find(|x| x.0 == m).map_or(0.0, |x| x.1) }
            };
            r.hours += hrs;
            pk[n].hours += hrs;
            if let Some(x) = row { for k in 0..6 { r.counts[k] += x.counts[k]; pk[n].counts[k] += x.counts[k] } }
        }
        if m == end && next_month(month_day(&m).unwrap_or(status)).pred_opt() != Some(status) { r.to_date = Some(status) }
        if logs.len() == 1 { r.typed = h.months.iter().find(|x| x.month == m).and_then(|x| x.hours); r.from_plan = !any_typed; }
        r.hours = (r.hours * 10.0).round() / 10.0;
        r.recordable = r.counts[0] + r.counts[1] + r.counts[2];
        cum += r.hours;
        r.cum_hours = cum;
        rows.push(r);
    }
    let base = h.base();
    // Rolling rates: the twelve months to the end of each one.
    for i in 0..rows.len() {
        let end_m = month_day(&rows[i].month).unwrap_or(status);
        let from = (0..12).fold(end_m, |d, _| (d - chrono::Duration::days(1)).with_day(1).unwrap_or(d));
        let w: Vec<&HseRow> = rows[..=i].iter().filter(|r| month_day(&r.month).is_some_and(|d| d > from)).collect();
        let hrs: f64 = w.iter().map(|r| r.hours).sum();
        let (lti, rec): (u32, u32) = (w.iter().map(|r| r.counts[0] + r.counts[1]).sum(), w.iter().map(|r| r.recordable).sum());
        if hrs > 0.0 { rows[i].ltifr12 = lti as f64 * base / hrs; rows[i].trir12 = rec as f64 * base / hrs; }
    }
    for p in &mut pk { p.recordable = p.counts[0] + p.counts[1] + p.counts[2]; p.hours = p.hours.round(); }
    let mut out = HseOut { levels: LEVELS.iter().map(|x| x.to_string()).collect(), base, hours: cum, sources: others.iter().map(|x| x.0.clone()).collect(),
        target_ltifr: h.target_ltifr, target_trir: h.target_trir, packages: if others.is_empty() { vec![] } else { pk }, ..Default::default() };
    for r in &rows { for k in 0..6 { out.totals[k] += r.counts[k] } }
    let lti = out.totals[1];
    out.ratios = out.totals.iter().map(|&c| (lti > 0).then_some(c as f64 / lti as f64)).collect();
    if let Some(r) = rows.iter().rev().find(|r| r.counts.iter().any(|&c| c > 0) || r.hours > 0.0) { out.latest = r.counts; out.latest_month = r.month.clone(); }
    if cum > 0.0 {
        out.ltifr = (out.totals[0] + out.totals[1]) as f64 * out.base / cum;
        out.trir = (out.totals[0] + out.totals[1] + out.totals[2]) as f64 * out.base / cum;
    }
    // The last LTI: the date typed, or the end of the last month that logged one.
    let logged = rows.iter().rev().find(|r| r.counts[0] + r.counts[1] > 0).and_then(|r| month_day(&r.month)).map(|d| next_month(d).pred_opt().unwrap_or(d));
    let last = h.last_lti.or(logged);
    out.last_lti = last;
    match last {
        Some(d) => {
            out.days_since_lti = Some((status - d).num_days().max(0));
            let lm = month_of(d);
            out.hours_since_lti = rows.iter().filter(|r| r.month > lm).map(|r| r.hours).sum();
            // The month of the LTI counts the part of its hours after that day.
            if let Some(r) = rows.iter().find(|r| r.month == lm) {
                let first = month_day(&lm).unwrap_or(d);
                let len = (next_month(first) - first).num_days().max(1);
                out.hours_since_lti += r.hours * ((len - (d - first).num_days() - 1).max(0) as f64 / len as f64);
            }
        }
        None => out.hours_since_lti = cum,
    }
    out.hours_since_lti = out.hours_since_lti.round();
    out.rows = rows;
    out
}
