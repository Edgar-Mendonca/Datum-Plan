//! Check Schedule: the DCMA 14-point assessment plus further schedule checks, each with its
//! threshold and the tasks behind it.
use crate::cal::{at, DAY};
use crate::fields::Calc;
use crate::model::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    /// Percent of tasks allowed to fail a ratio check.
    pub pct: f64,
    /// Float, duration and lag considered large, in working days.
    pub high_float: f64,
    pub high_dur: f64,
    pub long_lag: f64,
    /// Minimum index (BEI, CPLI).
    pub index: f64,
}

impl Default for Limits {
    fn default() -> Self { Self { pct: 5.0, high_float: 44.0, high_dur: 44.0, long_lag: 20.0, index: 0.95 } }
}

#[derive(Serialize)]
pub struct Check {
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub count: usize,
    pub total: usize,
    /// The measured value: a percent of tasks, or an index.
    pub value: f64,
    pub limit: String,
    pub pass: bool,
    pub uids: Vec<u32>,
    /// The limit as a number (a percent, or the index), for the health score.
    pub lim: f64,
}

pub fn run(c: &Calc, lim: &Limits) -> Vec<Check> {
    let (p, s) = (c.p, &c.s);
    let n = p.tasks.len();
    let day = p.day_min as f64;
    let dd = c.status_at();
    // Incomplete, active, normal tasks are what the DCMA counts.
    let all: Vec<usize> = (0..n).filter(|&i| !s.summary[i] && !s.off[i] && !matches!(p.tasks[i].act_type, ActType::Loe | ActType::WbsSummary)).collect();
    let open: Vec<usize> = all.iter().copied().filter(|&i| c.pct[i] < 100).collect();
    let (mut has_succ, mut has_pred) = (vec![false; n], vec![false; n]);
    for e in &s.edges {
        has_succ[e.p] = true;
        has_pred[e.s] = true;
    }
    // A link to a task in another plan is logic too.
    for (i, t) in p.tasks.iter().enumerate() { if !t.ext.is_empty() { has_pred[i] = true } }
    let links: Vec<&crate::sched::Edge> = s.edges.iter().filter(|e| c.pct[e.s] < 100).collect();
    let uid = |v: &[usize]| v.iter().map(|&i| p.tasks[i].uid).collect::<Vec<u32>>();
    let mut out = vec![];
    // One open start and one open finish are the project's own (the first task with no predecessor
    // that starts with the project, the last with no successor that finishes it); every other open end counts.
    let start_ok = all.iter().copied().find(|&i| !has_pred[i] && s.es[i] <= s.start);
    let finish_ok = all.iter().copied().rev().find(|&i| !has_succ[i] && s.ef[i] >= s.finish);
    let ends = |i: usize| (!has_pred[i] && Some(i) != start_ok) || (!has_succ[i] && Some(i) != finish_ok);
    ratio(&mut out, p, "logic", "1. Missing logic", "Incomplete tasks without a predecessor or a successor (one project start and one finish excepted).", &open,
        open.iter().copied().filter(|&i| ends(i)).collect(), lim.pct);
    // Leads and lags are shares of the links (not of the tasks); the tasks they lead to are highlighted.
    let share = |out: &mut Vec<Check>, key: &'static str, name: &'static str, about: &'static str, f: &dyn Fn(&&crate::sched::Edge) -> bool, limit: f64| {
        let bad: Vec<&&crate::sched::Edge> = links.iter().filter(|e| f(e)).collect();
        let value = if links.is_empty() { 0.0 } else { bad.len() as f64 * 100.0 / links.len() as f64 };
        out.push(Check { key, name, about, count: bad.len(), total: links.len(), value, limit: format!("≤ {limit}%"), pass: value <= limit + 1e-9, uids: uid(&dedup(bad.iter().map(|e| e.s).collect())), lim: limit });
    };
    share(&mut out, "leads", "2. Leads", "Links with a negative lag, as a share of all links. None are allowed.", &|e| e.lag < 0, 0.0);
    share(&mut out, "lags", "3. Lags", "Links with a positive lag, as a share of all links.", &|e| e.lag > 0, lim.pct);
    let fs = links.iter().filter(|e| e.kind == LinkType::FS).count();
    let non_fs = dedup(links.iter().filter(|e| e.kind != LinkType::FS).map(|e| e.s).collect());
    let v = if links.is_empty() { 100.0 } else { fs as f64 * 100.0 / links.len() as f64 };
    out.push(Check { key: "rel", name: "4. Relationship types", about: "Finish-to-start links as a share of all links. At least 90% should be FS.", count: links.len() - fs, total: links.len(), value: v, limit: "≥ 90% FS".into(), pass: v >= 90.0, uids: uid(&non_fs), lim: 90.0 });
    ratio(&mut out, p, "hard", "5. Hard constraints", "Must Start On, Must Finish On, Start No Later Than and Finish No Later Than.", &open,
        open.iter().copied().filter(|&i| matches!(p.tasks[i].constraint, Constraint::MSO | Constraint::MFO | Constraint::SNLT | Constraint::FNLT)).collect(), lim.pct);
    ratio(&mut out, p, "float", "6. High float", "Total float above the limit.", &open, open.iter().copied().filter(|&i| s.tf[i] as f64 > lim.high_float * day).collect(), lim.pct);
    ratio(&mut out, p, "negative", "7. Negative float", "Total float below zero. None are allowed.", &open, open.iter().copied().filter(|&i| s.tf[i] < 0).collect(), 0.0);
    ratio(&mut out, p, "duration", "8. High duration", "Remaining durations above the limit.", &open, open.iter().copied().filter(|&i| p.tasks[i].dur as f64 * (100 - c.pct[i]) as f64 / 100.0 > lim.high_dur * day).collect(), lim.pct);
    let invalid: Vec<usize> = all.iter().copied().filter(|&i| {
        let t = &p.tasks[i];
        let future = |d: Option<chrono::NaiveDate>| d.is_some_and(|d| at(d) >= dd);
        future(t.act_start) || future(t.act_finish) || (p.status.is_some() && c.pct[i] == 0 && t.act_start.is_none() && !t.manual && s.es[i] < dd)
            || (p.status.is_some() && p.opts.keep_started && t.act_start.is_some() && c.pct[i] < 100 && t.act_finish.is_none() && s.rs[i] < dd)
    }).collect();
    ratio(&mut out, p, "dates", "9. Invalid dates", "Actual dates after the status date, unstarted work due to start before it, or started work kept where planned with work due before it.", &all, invalid, 0.0);
    ratio(&mut out, p, "resources", "10. Resources", "Tasks with duration but no resource or cost assigned.", &open,
        open.iter().copied().filter(|&i| p.tasks[i].dur > 0 && p.tasks[i].res.is_empty() && p.tasks[i].fixed_cost == 0.0).collect(), lim.pct);
    let base: Vec<usize> = all.iter().copied().filter(|&i| p.tasks[i].bls.get(&0).is_some_and(|b| b.finish <= dd)).collect();
    ratio(&mut out, p, "missed", "11. Missed tasks", "Tasks due by the status date in the baseline that finished late or are not finished.", &base,
        base.iter().copied().filter(|&i| c.pct[i] < 100 || s.ef[i] > p.tasks[i].bls[&0].finish).collect(), lim.pct);
    // 12: the critical path test. Adding a delay to the critical path must move the finish.
    let crit: Vec<usize> = open.iter().copied().filter(|&i| s.critical(p, i)).collect();
    let cp_ok = crit.first().is_none_or(|&i| {
        let mut q = p.clone();
        q.tasks[i].dur += 600 * p.day_min;
        crate::sched::schedule(&q).is_ok_and(|s2| s2.finish > s.finish)
    });
    out.push(Check { key: "cpt", name: "12. Critical path test", about: "A 600-day delay on the first critical task must push the project finish by the same amount.", count: usize::from(!cp_ok), total: 1, value: if cp_ok { 100.0 } else { 0.0 }, limit: "Pass".into(), pass: cp_ok, uids: crit.first().map(|&i| vec![p.tasks[i].uid]).unwrap_or_default(), lim: 0.0 });
    // 13: CPLI = (critical path length + total float) / critical path length.
    let pc = &s.cals[p.calendars.iter().position(|c| c.name == p.calendar).unwrap_or(0)];
    let cpl = pc.between(dd.max(s.start), s.finish) as f64;
    let ptf = crit.iter().map(|&i| s.tf[i]).min().unwrap_or(0) as f64;
    let cpli = if cpl > 0.0 { (cpl + ptf) / cpl } else { 1.0 };
    out.push(Check { key: "cpli", name: "13. CPLI", about: "Critical path length index: (remaining critical path + total float) ÷ remaining critical path.", count: 0, total: 0, value: cpli, limit: format!("≥ {}", lim.index), pass: cpli >= lim.index, uids: vec![], lim: lim.index });
    // 14: BEI = tasks finished ÷ tasks the baseline says should have finished.
    let due = base.len();
    let done = all.iter().filter(|&&i| c.pct[i] == 100).count();
    let bei = if due > 0 { done as f64 / due as f64 } else { 1.0 };
    out.push(Check { key: "bei", name: "14. BEI", about: "Baseline execution index: tasks finished ÷ tasks due by the status date in the baseline.", count: done, total: due, value: bei, limit: format!("≥ {}", lim.index), pass: bei >= lim.index, uids: vec![], lim: lim.index });
    // Checks that the DCMA list does not cover. An elapsed lag counts as its share of a working week (7 elapsed days are 5 days).
    ratio(&mut out, p, "longlag", "Long lags", "Lags longer than the limit.", &open, dedup(links.iter().filter(|e| e.lag as f64 * if e.el { 5.0 * day / (7.0 * 1440.0) } else { 1.0 } > lim.long_lag * day).map(|e| e.s).collect()), 0.0);
    ratio(&mut out, p, "sf", "Start-to-finish links", "SF links are rarely right.", &open, dedup(links.iter().filter(|e| e.kind == LinkType::SF).map(|e| e.s).collect()), 0.0);
    ratio(&mut out, p, "soft", "Soft constraints", "Start/Finish No Earlier Than and As Late As Possible.", &open,
        open.iter().copied().filter(|&i| matches!(p.tasks[i].constraint, Constraint::SNET | Constraint::FNET | Constraint::ALAP)).collect(), lim.pct);
    // A start or finish constraint dated before the project start holds the task there: usually a mistyped year.
    ratio(&mut out, p, "early", "Before the project start", "Tasks held before the project start by their constraint date (often a mistyped year).", &all,
        all.iter().copied().filter(|&i| s.es[i] < s.start && p.tasks[i].act_start.is_none()).collect(), 0.0);
    ratio(&mut out, p, "manual", "Manually scheduled", "Tasks that the scheduler does not move.", &open, open.iter().copied().filter(|&i| p.tasks[i].manual).collect(), 0.0);
    ratio(&mut out, p, "sumlinks", "Summary links", "Links on summary tasks hide the real logic.", &all,
        (0..n).filter(|&i| s.summary[i] && !p.tasks[i].preds.is_empty()).collect(), 0.0);
    ratio(&mut out, p, "oos", "Out of sequence", "Started before a finish-to-start predecessor finished.", &all,
        dedup(s.edges.iter().filter(|e| e.kind == LinkType::FS && c.pct[e.s] > 0 && c.pct[e.p] < 100).map(|e| e.s).collect()), 0.0);
    ratio(&mut out, p, "assumed", "Progress not measured", "Progress filled in as planned by Update Project or Mark on Track, not entered since. Type the real % complete (or confirm it) to clear.", &all,
        all.iter().copied().filter(|&i| p.tasks[i].assumed && c.pct[i] > 0).collect(), 0.0);
    ratio(&mut out, p, "deadline", "Missed deadlines", "Tasks forecast to finish after their deadline.", &all,
        all.iter().copied().filter(|&i| p.tasks[i].deadline.is_some_and(|d| s.ef[i] > at(d) + DAY)).collect(), 0.0);
    ratio(&mut out, p, "calendars", "Calendars that never meet", "Tasks with a person whose calendar never meets the task's calendar: the task's own calendar was used for that person.", &all,
        all.iter().copied().filter(|&i| s.nocal[i]).collect(), 0.0);
    out
}

#[allow(clippy::too_many_arguments)]
fn ratio(out: &mut Vec<Check>, p: &Project, key: &'static str, name: &'static str, about: &'static str, base: &[usize], bad: Vec<usize>, limit: f64) {
    let value = if base.is_empty() { 0.0 } else { bad.len() as f64 * 100.0 / base.len() as f64 };
    let uids = bad.iter().map(|&i| p.tasks[i].uid).collect();
    out.push(Check { key, name, about, count: bad.len(), total: base.len(), value, limit: format!("≤ {limit}%"), pass: value <= limit + 1e-9, uids, lim: limit });
}

fn dedup(mut v: Vec<usize>) -> Vec<usize> {
    v.sort_unstable();
    v.dedup();
    v
}

// ---------- the health score ----------

/// Health settings kept with the plan: the check limits and each check's weight (0 leaves it out).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Health { pub limits: Limits, pub weights: std::collections::BTreeMap<String, f64> }

impl Health { pub fn is_default(&self) -> bool { *self == Health::default() } }

/// Each check's weight unless the plan sets its own: logic, negative float, invalid dates and the
/// critical path test count most; resources count nothing (many plans have none on purpose).
pub const WEIGHTS: [(&str, f64); 22] = [
    ("logic", 3.0), ("leads", 1.0), ("lags", 1.0), ("rel", 1.0), ("hard", 2.0), ("float", 1.0), ("negative", 3.0), ("duration", 1.0), ("dates", 3.0),
    ("resources", 0.0), ("missed", 2.0), ("cpt", 3.0), ("cpli", 2.0), ("bei", 2.0), ("longlag", 0.5), ("sf", 0.5), ("soft", 0.5), ("manual", 1.0),
    ("sumlinks", 1.0), ("oos", 1.0), ("deadline", 2.0), ("calendars", 0.0),
];

pub fn weight(h: &Health, key: &str) -> f64 {
    h.weights.get(key).copied().unwrap_or_else(|| WEIGHTS.iter().find(|w| w.0 == key).map_or(1.0, |w| w.1)).clamp(0.0, 100.0)
}

/// One check's part of the score: its weight, the share of it earned (0–1), and whether it counts
/// (a check with nothing to look at, such as missed tasks without a baseline, is left out).
#[derive(Serialize)]
pub struct Part { pub key: &'static str, pub weight: f64, pub earned: f64, pub counted: bool }

/// `assessed`: "Assessed", "Partly assessed" (checks left out: no baseline, no status date, nothing to
/// look at) or "Not assessed" (no task to check, or no check counted): then there is no `grade` ("").
#[derive(Serialize)]
pub struct Score { pub score: f64, pub grade: &'static str, pub assessed: &'static str, pub parts: Vec<Part> }

/// The health score, 0–100: the weighted share of the checks passed. A failed check keeps part of
/// its weight by how near it is: a percent check loses it all 20 points past its limit, an index
/// (CPLI, BEI) at three quarters of its limit, the critical path test at once.
pub fn score(checks: &[Check], h: &Health) -> Score {
    let parts: Vec<Part> = checks.iter().map(|c| {
        let w = weight(h, c.key);
        let counted = w > 0.0 && (matches!(c.key, "cpt" | "cpli") || c.total > 0);
        let earned = if c.pass { 1.0 } else {
            match c.key {
                "cpt" => 0.0,
                "cpli" | "bei" => ((c.value - 0.75 * c.lim) / (0.25 * c.lim).max(1e-9)).clamp(0.0, 1.0),
                "rel" => (1.0 - (c.lim - c.value) / 20.0).clamp(0.0, 1.0),
                _ => (1.0 - (c.value - c.lim) / 20.0).clamp(0.0, 1.0),
            }
        };
        Part { key: c.key, weight: w, earned, counted }
    }).collect();
    let (got, of) = parts.iter().filter(|x| x.counted).fold((0.0, 0.0), |(g, o), x| (g + x.weight * x.earned, o + x.weight));
    let score = if of > 0.0 { (got / of * 1000.0).round() / 10.0 } else { 0.0 };
    // Nothing to look at: no task, or no check counted. Some checks left out: only partly assessed.
    let tasks = checks.iter().find(|c| c.key == "dates").map_or(checks.iter().any(|c| c.total > 0), |c| c.total > 0);
    let assessed = if of <= 0.0 || !tasks { "Not assessed" } else if parts.iter().any(|x| x.weight > 0.0 && !x.counted) { "Partly assessed" } else { "Assessed" };
    let grade = if assessed == "Not assessed" { "" } else if score >= 85.0 { "Good" } else if score >= 70.0 { "Fair" } else { "Poor" };
    Score { score, grade, assessed, parts }
}

/// The plan's health with its own settings.
pub fn health(c: &Calc) -> Score { score(&run(c, &c.p.health.limits), &c.p.health) }
