//! Quality benchmark: the schedule-quality figures of many plans side by side (the subplans of a
//! master, the plans of a folder): the health score, each check's count and share, logic density,
//! high and negative float, constraints, missing logic and open issues by severity, and for each plan
//! the trend of every figure over its own closed periods. A plan that cannot be read, or whose status
//! date lags the others, is listed as such, never silently left out.
use crate::check::{self, Check, Score};
use crate::fields::Calc;
use crate::model::Project;
use chrono::NaiveDate;
use serde::Serialize;

/// The benchmark's own figures: key, name, unit ("score", "count", "%", "ratio"). The checks follow
/// as "chk:<key>" (their share or index).
pub const METRICS: [(&str, &str, &str); 11] = [
    ("health", "Health score", "score"), ("tasks", "Tasks", "count"), ("density", "Logic density (links per task)", "ratio"), ("logic", "Missing logic", "count"), // i18n
    ("high_float", "High float", "count"), ("negative", "Negative float", "count"), ("constraints", "Constraints (hard and soft)", "count"), // i18n
    ("issues_high", "Open issues: high", "count"), ("issues_medium", "Open issues: medium", "count"), ("issues_low", "Open issues: low", "count"), ("failing", "Checks failing", "count"), // i18n
];

/// The quality figures of one plan from its checks and score (stored with each closed period).
pub fn metrics(c: &Calc, checks: &[Check], sc: &Score) -> Vec<(String, f64)> {
    let n = |k: &str| checks.iter().find(|x| x.key == k).map_or(0.0, |x| x.count as f64);
    let tasks = crate::figures::leaves(c).len() as f64;
    let links: usize = c.p.tasks.iter().map(|t| t.preds.len()).sum();
    let open = |s: &str| c.p.issues.items.iter().filter(|x| x.open() && x.severity == s).count() as f64;
    let mut v: Vec<(String, f64)> = vec![
        ("health".into(), sc.score), ("tasks".into(), tasks), ("density".into(), if tasks > 0.0 { (links as f64 / tasks * 100.0).round() / 100.0 } else { 0.0 }), ("logic".into(), n("logic")),
        ("high_float".into(), n("float")), ("negative".into(), n("negative")), ("constraints".into(), n("hard") + n("soft")),
        ("issues_high".into(), open("High")), ("issues_medium".into(), open("Medium")), ("issues_low".into(), open("Low")),
        ("failing".into(), checks.iter().filter(|x| !x.pass && (x.total > 0 || matches!(x.key, "cpt" | "cpli"))).count() as f64),
    ];
    if sc.grade.is_empty() { v.retain(|x| x.0 != "health") }
    v.extend(checks.iter().map(|x| (format!("chk:{}", x.key), (x.value * 10.0).round() / 10.0)));
    v.extend(checks.iter().map(|x| (format!("cnt:{}", x.key), x.count as f64)));
    v
}

/// A metric's name and unit (a check's from its own name).
pub fn name_of(key: &str) -> (String, &'static str) {
    if let Some(m) = METRICS.iter().find(|m| m.0 == key) { return (m.1.into(), m.2) }
    let k = key.split(':').nth(1).unwrap_or(key);
    let n = crate::check::WEIGHTS.iter().position(|w| w.0 == k).map(|_| check_name(k)).unwrap_or_else(|| k.to_string());
    let count = |n: &str| format!("{n} (count)"); // i18n
    if key.starts_with("cnt:") { (count(&n), "count") } else if matches!(k, "cpli" | "bei") { (n, "index") } else if k == "cpt" { (n, "pass") } else { (n, "%") }
}

fn check_name(k: &str) -> String {
    let p = Project::new("", NaiveDate::from_ymd_opt(2026, 1, 5).unwrap_or_default());
    let c = Calc::new(&p, "%Y-%m-%d", p.start);
    check::run(&c, &check::Limits::default()).into_iter().find(|x| x.key == k).map_or_else(|| k.to_string(), |x| x.name.to_string())
}

/// One plan of the benchmark.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Col { pub name: String, pub file: String, pub status: Option<NaiveDate>, pub grade: String, pub assessed: String,
    /// Why it is listed apart: "" (read), "unread" (with the problem) or "stale" (its status date lags).
    pub state: String, pub problem: String }

/// One figure across the plans (None where a plan has no value: not read, or not assessed).
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Row { pub key: String, pub name: String, pub unit: String, pub values: Vec<Option<f64>> }

/// One plan's figures at each of its closed periods, then now.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Trend { pub plan: String, pub periods: Vec<String>, pub rows: Vec<Row> }

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Bench { pub plans: Vec<Col>, pub rows: Vec<Row>, pub trends: Vec<Trend>, pub unread: usize, pub stale: usize }

/// One plan to compare: its name, its file, and the plan or why it could not be read.
pub type Input = (String, String, Result<Project, String>);

/// Days a plan's status date may lag the newest one before it reads as stale.
pub const STALE_DAYS: i64 = 14;

/// The benchmark of the plans given (name, file, the plan or why it could not be read).
pub fn bench(plans: &[Input], today: NaiveDate) -> Bench {
    let mut cols = vec![];
    let mut figs: Vec<Option<Vec<(String, f64)>>> = vec![];
    let mut trends = vec![];
    let newest = plans.iter().filter_map(|x| x.2.as_ref().ok().and_then(|p| p.status)).max();
    for (name, file, r) in plans {
        match r {
            Err(e) => { cols.push(Col { name: name.clone(), file: file.clone(), state: "unread".into(), problem: e.clone(), ..Default::default() }); figs.push(None) }
            Ok(p) => {
                let c = Calc::new(p, "%Y-%m-%d", today);
                if let Some(e) = &c.error { cols.push(Col { name: name.clone(), file: file.clone(), state: "unread".into(), problem: e.clone(), ..Default::default() }); figs.push(None); continue }
                let checks = check::run(&c, &p.health.limits);
                let sc = check::score(&checks, &p.health);
                let m = metrics(&c, &checks, &sc);
                let lag = match (p.status, newest) { (Some(s), Some(n)) => (n - s).num_days() > STALE_DAYS, (None, Some(_)) => true, _ => false };
                let lag_why = match (p.status, newest) { (Some(s), Some(n)) if lag => format!("status date {s} is {} days before the newest ({n})", (n - s).num_days()), (None, Some(_)) => "no status date".into(), _ => String::new() }; // i18n
                cols.push(Col { name: if name.is_empty() { p.name.clone() } else { name.clone() }, file: file.clone(), status: p.status, grade: sc.grade.into(), assessed: sc.assessed.into(), state: if lag { "stale".into() } else { String::new() }, problem: lag_why });
                // The trend: each closed period's stored figures (periods closed before 0.14.14 have only the health score), then now.
                let snaps: Vec<&crate::model::Snapshot> = { let mut v: Vec<_> = p.snapshots.iter().filter(|s| s.date.is_some()).collect(); v.sort_by_key(|s| s.date); v };
                if !snaps.is_empty() {
                    let mut periods: Vec<String> = snaps.iter().map(|s| if s.label.is_empty() { s.date.map(|d| d.to_string()).unwrap_or_default() } else { s.label.clone() }).collect();
                    periods.push("Now".into()); // i18n
                    let rows = keys(&[Some(m.clone())]).into_iter().map(|k| {
                        let mut values: Vec<Option<f64>> = snaps.iter().map(|s| s.quality.iter().find(|x| x.0 == k).map(|x| x.1).or(if k == "health" { s.health } else { None })).collect();
                        values.push(m.iter().find(|x| x.0 == k).map(|x| x.1));
                        row(&k, values)
                    }).collect();
                    trends.push(Trend { plan: cols.last().map(|x: &Col| x.name.clone()).unwrap_or_default(), periods, rows });
                }
                figs.push(Some(m));
            }
        }
    }
    let rows = keys(&figs).into_iter().map(|k| row(&k, figs.iter().map(|f| f.as_ref().and_then(|m| m.iter().find(|x| x.0 == k).map(|x| x.1))).collect())).collect();
    Bench { unread: cols.iter().filter(|c| c.state == "unread").count(), stale: cols.iter().filter(|c| c.state == "stale").count(), plans: cols, rows, trends }
}

/// The metrics in order: the benchmark's own, then each check's share, then its count.
fn keys(figs: &[Option<Vec<(String, f64)>>]) -> Vec<String> {
    let mut k: Vec<String> = METRICS.iter().map(|m| m.0.to_string()).collect();
    for m in figs.iter().flatten() { for (x, _) in m { if !k.contains(x) { k.push(x.clone()) } } }
    k
}

fn row(k: &str, values: Vec<Option<f64>>) -> Row { let (name, unit) = name_of(k); Row { key: k.into(), name, unit: unit.into(), values } }

/// A value as the benchmark shows it ("—" when there is none).
pub fn cell(r: &Row, v: Option<f64>) -> String {
    match (v, r.unit.as_str()) { (None, _) => crate::figures::NA.into(), (Some(x), "%") => format!("{x:.1}%"), (Some(x), "index" | "ratio") => format!("{x:.2}"), (Some(x), "pass") => if x >= 100.0 { "Pass".into() } else { "Fail".into() }, (Some(x), "score") => format!("{x:.1}"), (Some(x), _) => format!("{x:.0}") } // i18n
}

/// The benchmark as text (the command line), or as Markdown tables.
pub fn text(b: &Bench, md: bool) -> String {
    let heads: Vec<String> = b.plans.iter().map(|c| format!("{}{}", c.name, match c.state.as_str() { "unread" => " (not read)", "stale" => " (stale)", _ => "" })).collect();
    let mut o = String::new();
    let line = |cells: Vec<String>| if md { format!("| {} |\n", cells.join(" | ")) } else { cells.iter().enumerate().map(|(k, x)| if k == 0 { format!("{x:<38}") } else { format!("{x:>16}") }).collect::<String>() + "\n" };
    o += &line(std::iter::once("Figure".to_string()).chain(heads.iter().cloned()).collect());
    if md { o += &format!("|{}\n", "---|".repeat(heads.len() + 1)) }
    for r in b.rows.iter().filter(|r| !r.key.starts_with("cnt:")) { o += &line(std::iter::once(r.name.clone()).chain(r.values.iter().map(|v| cell(r, *v))).collect()) }
    for c in b.plans.iter().filter(|c| !c.state.is_empty()) { o += &format!("\n{}: {} ({})", c.name, if c.state == "unread" { "not read" } else { "stale" }, c.problem) }
    for t in &b.trends {
        o += &format!("\n\n{}{} over its closed periods\n", if md { "### " } else { "" }, t.plan);
        o += &line(std::iter::once("Figure".to_string()).chain(t.periods.iter().cloned()).collect());
        if md { o += &format!("|{}\n", "---|".repeat(t.periods.len() + 1)) }
        for r in t.rows.iter().filter(|r| !r.key.starts_with("cnt:") && !r.key.starts_with("chk:")) { o += &line(std::iter::once(r.name.clone()).chain(r.values.iter().map(|v| cell(r, *v))).collect()) }
    }
    o.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Doc, Op};
    #[test]
    fn plans_side_by_side_with_unread_and_stale_ones_listed_and_a_trend() {
        let d = |m, day| NaiveDate::from_ymd_opt(2026, m, day).unwrap();
        let mk = |name: &str, n: usize, status| { let mut p = Project::new(name, d(11, 2)); for k in 0..n { let t = p.new_task(&format!("T{k}"), 0, 480); p.tasks.push(t) } p.status = Some(status); p };
        let mut a = Doc::new(mk("A", 3, d(11, 6)));
        a.apply(Op::Snapshot { label: "W45".into(), comment: String::new() }, "%Y-%m-%d").unwrap();
        let b = mk("B", 2, d(10, 2));
        let r = bench(&[("A".into(), "a.dplan".into(), Ok(a.p.clone())), ("B".into(), "b.dplan".into(), Ok(b)), ("C".into(), "c.dplan".into(), Err("Not a plan.".into()))], d(11, 9));
        assert_eq!(r.plans.iter().map(|c| c.state.as_str()).collect::<Vec<_>>(), ["", "stale", "unread"]);
        let tasks = r.rows.iter().find(|x| x.key == "tasks").unwrap();
        assert_eq!(tasks.values, [Some(3.0), Some(2.0), None]);
        let logic = r.rows.iter().find(|x| x.key == "logic").unwrap();
        assert_eq!(logic.values[0], Some(3.0), "three loose tasks: each lacks a predecessor or a successor");
        assert_eq!((r.unread, r.stale), (1, 1));
        assert_eq!(r.trends.len(), 1);
        assert_eq!(r.trends[0].periods, ["W45", "Now"]);
        assert!(text(&r, true).contains("| Tasks | 3 | 2 | — |"), "{}", text(&r, true));
    }
}
