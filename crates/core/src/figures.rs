//! The plan's headline figures, worked out in one place: the finish and the baseline finish, the
//! finish variance, % complete (by duration, work and physical), progress against plan, SPI, CPI,
//! EAC, the float of the critical path, the budget totals, open issues, the man-hours planned and
//! earned, and the health score. Every output reads them from here (the window's report figures,
//! the Sheets `Figures[…]` table and the `=SPI`-style names, the workbook export, report packs, the
//! command line's --json, closed periods), each at its documented precision (`FIGS`). A figure that
//! cannot be worked out (no baseline, no costs, nothing assessed, an empty plan) is `None` and reads
//! "—" in every output, never 0 in one place and blank in another.
use crate::cal::{date_of, DAY};
use crate::fields::Calc;
use serde::{Deserialize, Serialize};

/// Every figure: key, name, unit (date, days (signed: + later), workdays, %, index, money, count, hours, score) and decimals
/// (money takes the plan's currency decimals).
pub const FIGS: [(&str, &str, &str, u8); 21] = [
    ("finish", "Forecast finish", "date", 0), ("bl_finish", "Baseline finish", "date", 0), ("variance", "Finish variance", "days", 1), // i18n
    ("pct", "% complete (duration)", "%", 1), ("pct_work", "% complete (work)", "%", 1), ("pct_phys", "% complete (physical)", "%", 1), // i18n
    ("progress", "Progress", "%", 1), ("planned", "Planned progress", "%", 1), ("spi", "SPI", "index", 2), ("cpi", "CPI", "index", 2), // i18n
    ("eac", "EAC", "money", 2), ("float", "Float of the critical path", "workdays", 1), ("bac", "Budget at completion (BAC)", "money", 2), // i18n
    ("cost", "Forecast cost", "money", 2), ("ac", "Actual cost", "money", 2), ("budget", "Current budget", "money", 2), ("issues", "Open issues", "count", 0), // i18n
    ("mh_planned", "Man-hours planned", "hours", 1), ("mh_earned", "Man-hours earned", "hours", 1), ("health", "Health score", "score", 1), ("tasks", "Tasks", "count", 0), // i18n
];

/// The text of a figure that cannot be worked out.
pub const NA: &str = "—";

/// One figure: its key, its value rounded to its precision (a date as days since 1970-01-01) and
/// the text every output shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fig { pub key: String, pub value: Option<f64>, pub text: String }

/// The figures at the day progress is measured at, and what the reports must say about missing or
/// stale data (document and procurement registers) at that day.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Figures { pub as_of: Option<chrono::NaiveDate>, pub figs: Vec<Fig>, pub notes: Vec<String> }

impl Figures {
    pub fn get(&self, key: &str) -> Option<f64> { self.figs.iter().find(|f| f.key == key).and_then(|f| f.value) }
    pub fn text(&self, key: &str) -> String { self.figs.iter().find(|f| f.key == key).map_or_else(|| NA.into(), |f| f.text.clone()) }
}

/// A figure's name, unit and decimals.
pub fn def(key: &str) -> Option<(&'static str, &'static str, u8)> { FIGS.iter().find(|f| f.0 == key).map(|f| (f.1, f.2, f.3)) }

fn round(v: f64, dp: u8) -> f64 { let k = 10f64.powi(dp as i32); (v * k * (1.0 + 1e-15)).round() / k + 0.0 }

/// A value as its figure shows it.
pub fn text(c: &Calc, key: &str, v: Option<f64>) -> String { text_with(&c.fmt, &c.p.currency, key, v) }

/// A value as its figure shows it, in a date format and currency.
pub fn text_with(fmt: &str, cur: &crate::model::Currency, key: &str, v: Option<f64>) -> String {
    let Some(v) = v.filter(|v| v.is_finite()) else { return NA.into() };
    let (_, unit, dp) = def(key).unwrap_or(("", "", 2));
    match unit {
        "date" => date_of(v as i64 * DAY).format(fmt).to_string(),
        // Later is positive; a value that rounds to 0 has no sign.
        "days" => { let r = round(v, dp); format!("{}{:.*} days", if r > 0.0 { "+" } else { "" }, dp as usize, r) } // i18n
        "workdays" => format!("{:.*} days", dp as usize, v), // i18n
        "%" => format!("{:.*}%", dp as usize, v),
        "money" => crate::fields::money(v, cur),
        "hours" => format!("{:.*} h", dp as usize, v),
        "count" => format!("{v:.0}"),
        _ => format!("{:.*}", dp as usize, v),
    }
}

/// Leaf tasks that count (no summaries, nothing inactive).
pub(crate) fn leaves(c: &Calc) -> Vec<usize> { (0..c.p.tasks.len()).filter(|&i| !c.s.summary[i] && !c.s.off[i]).collect() }
fn top(c: &Calc, v: &[f64]) -> f64 { (0..c.p.tasks.len()).filter(|&i| c.p.tasks[i].level == 0 && !c.s.off[i]).map(|i| v[i]).sum() }

/// The baseline 0 finish of the plan (its latest task finish), as an instant.
pub fn bl_finish(p: &crate::Project) -> Option<i64> { p.tasks.iter().filter_map(|t| t.bls.get(&0).map(|b| b.finish)).max() }

/// Working days from `a` to `b` on the project calendar (negative when `b` is earlier).
pub fn work_days(c: &Calc, a: i64, b: i64) -> f64 {
    let pc = &c.s.cals[c.p.calendars.iter().position(|k| k.name == c.p.calendar).unwrap_or(0)];
    let m = if b >= a { pc.between(a, b) } else { -pc.between(b, a) };
    m as f64 / c.p.day_min.max(1) as f64
}

/// The finish against baseline 0, working days (+ later).
pub fn variance(c: &Calc) -> Option<f64> { bl_finish(c.p).map(|b| work_days(c, b, c.s.finish)) }

/// % complete weighted by duration; a plan of milestones only takes the plain average; None with no task.
pub fn pct(c: &Calc) -> Option<f64> {
    let (p, l) = (c.p, leaves(c));
    if l.is_empty() { return None }
    let w: f64 = l.iter().map(|&i| p.tasks[i].weight() as f64).sum();
    Some(if w > 0.0 { l.iter().map(|&i| p.tasks[i].pct * p.tasks[i].weight() as f64).sum::<f64>() / w } else { l.iter().map(|&i| p.tasks[i].pct).sum::<f64>() / l.len() as f64 })
}

/// SPI (earned ÷ planned value; without costs, % complete ÷ planned % at a status date), whether it
/// comes from % complete, and CPI (earned value ÷ actual cost).
pub fn indices(c: &Calc) -> (Option<f64>, bool, Option<f64>) {
    let (pv, ev, ac) = (top(c, &c.ev.pv), top(c, &c.ev.ev), top(c, &c.ev.ac));
    let planned = if pv > 0.0 || c.p.status.is_none() { 0.0 } else { crate::sheet::planned_pct(c) };
    let spi = if pv > 0.0 { Some(ev / pv) } else { (planned > 0.0).then(|| pct(c).unwrap_or(0.0) / planned) };
    (spi, pv <= 0.0 && planned > 0.0, (ac > 0.0).then_some(ev / ac))
}

/// The estimate at completion: BAC ÷ CPI.
pub fn eac(c: &Calc) -> Option<f64> { let bac = top(c, &c.ev.bac); indices(c).2.filter(|k| *k > 0.0 && bac > 0.0).map(|k| bac / k) }

/// The least total float of the unfinished tasks, working days.
pub fn float(c: &Calc) -> Option<f64> {
    let (p, s) = (c.p, &c.s);
    (0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i] && c.pct[i] < 100).map(|i| s.tf[i]).min().map(|m| m as f64 / p.day_min.max(1) as f64)
}

/// The figures that cost little (shown with every edit): dates, variance, % complete, SPI, CPI, EAC, float, cost.
pub fn quick(c: &Calc) -> Figures { build(c, false, None) }
/// Every figure, the progress against plan, budget, man-hours and health score included.
pub fn of(c: &Calc) -> Figures { build(c, true, None) }
/// Every figure, with the health score already worked out.
pub fn of_checked(c: &Calc, sc: &crate::check::Score) -> Figures { build(c, true, Some(sc)) }

fn build(c: &Calc, full: bool, sc: Option<&crate::check::Score>) -> Figures {
    let (p, s) = (c.p, &c.s);
    if c.error.is_some() { return Figures { as_of: Some(c.progress_date()), figs: FIGS.iter().filter(|f| full || QUICK.contains(&f.0)).map(|f| Fig { key: f.0.into(), value: None, text: NA.into() }).collect(), notes: vec![] } }
    let l = leaves(c);
    let day = |t: i64| Some(((t - 1).max(s.start)).div_euclid(DAY) as f64);
    let (spi, _, cpi) = indices(c);
    let sum = |v: &[f64]| l.iter().map(|&i| v[i]).sum::<f64>();
    let (work, awork) = (sum(&c.l.work), sum(&c.l.awork));
    let w: f64 = l.iter().map(|&i| p.tasks[i].weight() as f64).sum();
    let phys = l.iter().any(|&i| p.tasks[i].pct_type == crate::model::PctType::Physical);
    let money = |v: f64| (!l.is_empty()).then_some(v);
    let mut v: Vec<(&str, Option<f64>)> = vec![
        ("finish", if l.is_empty() { None } else { day(s.finish) }), ("bl_finish", bl_finish(p).and_then(day)), ("variance", variance(c).filter(|_| !l.is_empty())),
        ("pct", pct(c)), ("pct_work", (work > 0.0).then_some(awork / work.max(1e-9) * 100.0)),
        ("pct_phys", phys.then(|| if w > 0.0 { l.iter().map(|&i| crate::fields::earned_share(&p.tasks[i]) * p.tasks[i].weight() as f64).sum::<f64>() / w * 100.0 } else { 0.0 })),
        ("spi", spi), ("cpi", cpi), ("eac", eac(c)), ("float", float(c)), ("bac", money(top(c, &c.ev.bac)).filter(|v| *v > 0.0)), ("cost", money(top(c, &c.l.cost))), ("ac", money(top(c, &c.ev.ac))),
        ("tasks", Some(l.len() as f64)), ("issues", Some(p.issues.items.iter().filter(|x| x.open()).count() as f64)),
    ];
    let mut notes = vec![];
    if full {
        let kind = if crate::period::kind_of(p) == "month" { "month" } else { "week" };
        let rep = (!l.is_empty()).then(|| crate::report::period_report(c, kind, None));
        v.push(("progress", rep.as_ref().map(|r| r.actual)));
        v.push(("planned", rep.as_ref().map(|r| r.planned)));
        v.push(("budget", (!p.budget.is_empty()).then(|| crate::budget::view(c).authorised)));
        let mh = crate::progress::manhours(&[(p.name.clone(), c)], kind, 0.0);
        let g = mh.rows.last().filter(|r| r.planned_total > 0.0);
        v.push(("mh_planned", g.map(|r| r.planned_total)));
        v.push(("mh_earned", g.map(|r| r.earned_total)));
        let h = match sc { Some(h) => (h.grade, h.score), None => { let h = crate::check::health(c); (h.grade, h.score) } };
        v.push(("health", (!h.0.is_empty()).then_some(h.1)));
        notes = data_notes(c);
    }
    let figs = FIGS.iter().filter_map(|f| {
        let x = v.iter().find(|x| x.0 == f.0)?.1.filter(|x| x.is_finite());
        let dp = if f.2 == "money" { p.currency.decimals.min(10) } else { f.3 };
        let x = x.map(|x| round(x, dp));
        Some(Fig { key: f.0.into(), value: x, text: text(c, f.0, x) })
    }).collect();
    Figures { as_of: Some(c.progress_date()), figs, notes }
}

/// The keys `quick` works out.
pub const QUICK: [&str; 15] = ["finish", "bl_finish", "variance", "pct", "pct_work", "pct_phys", "spi", "cpi", "eac", "float", "bac", "cost", "ac", "issues", "tasks"];

/// What the reports must say about the registers at the day progress is measured at: a register the
/// plan switched on with nothing in it is missing (its progress is not counted as 0), and one whose
/// last recorded event is more than two reporting periods before that day is stale.
pub fn data_notes(c: &Calc) -> Vec<String> {
    let (p, day) = (c.p, c.progress_date());
    let on = |m: &str| p.modules.iter().any(|x| x == m);
    let gap = if crate::period::kind_of(p) == "month" { 62 } else { 14 };
    let mut out = vec![];
    let mut one = |name: &str, has: bool, last: Option<chrono::NaiveDate>| {
        if !has { out.push(format!("{name}: no data at the status date {}; its progress is not counted (not taken as 0).", day.format(&c.fmt))) } // i18n
        else if let Some(l) = last.filter(|l| (day - *l).num_days() > gap) { out.push(format!("{name}: stale, the last entry is {} ({} days before the status date).", l.format(&c.fmt), (day - l).num_days())) } // i18n
        else if last.is_none() { out.push(format!("{name}: nothing recorded yet by the status date {}.", day.format(&c.fmt))) } // i18n
    };
    if on("documents") {
        let r = &p.documents;
        let last = r.log.iter().flat_map(|s| [s.sent, s.returned]).flatten().filter(|d| *d <= day).max();
        one("Document Register", !r.docs.is_empty(), last); // i18n
    }
    if on("procurement") {
        let r = &p.procurement;
        let last = r.items.iter().flat_map(|it| it.actual.iter().copied().chain(it.log.iter().map(|n| n.date))).flatten().filter(|d| *d <= day).max();
        one("Procurement Register", !r.items.is_empty(), last); // i18n
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use chrono::NaiveDate;
    fn d(y: i32, m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, day).unwrap() }

    /// The edge cases: an empty plan, milestones only, everything inactive, no baseline, nothing
    /// assessed. What cannot be worked out reads "—", never 0.
    #[test]
    fn what_cannot_be_worked_out_reads_the_same_dash_everywhere() {
        let p = Project::new("E", d(2026, 11, 2));
        let c = Calc::new(&p, "%Y-%m-%d", d(2026, 11, 2));
        let f = of(&c);
        for k in ["finish", "variance", "pct", "spi", "cpi", "eac", "float", "health", "mh_planned", "cost", "progress"] { assert_eq!((f.get(k), f.text(k).as_str()), (None, NA), "{k}") }
        assert_eq!((f.get("tasks"), f.get("issues")), (Some(0.0), Some(0.0)), "counts are 0");
        // milestones only: the plain average; no baseline: no variance
        let mut p = Project::new("M", d(2026, 11, 2));
        for n in ["A", "B"] { let t = p.new_task(n, 0, 0); p.tasks.push(t) }
        p.tasks[0].pct = 100.0;
        let c = Calc::new(&p, "%Y-%m-%d", d(2026, 11, 2));
        let f = of(&c);
        assert_eq!((f.get("pct"), f.text("pct").as_str(), f.get("variance"), f.text("bl_finish").as_str()), (Some(50.0), "50.0%", None, NA));
        // everything inactive: as an empty plan
        for t in &mut p.tasks { t.inactive = true }
        let c = Calc::new(&p, "%Y-%m-%d", d(2026, 11, 2));
        let f = of(&c);
        assert_eq!((f.get("pct"), f.get("finish"), f.get("tasks")), (None, None, Some(0.0)));
        assert_eq!(quick(&c).figs.len(), QUICK.len());
    }
}
