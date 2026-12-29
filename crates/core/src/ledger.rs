//! Closed periods: what closing a period stores, and the change ledger. Closing (`Op::Snapshot`, also
//! the last step of Update Period) keeps an unchangeable record: the period's figures as every report
//! shows them (figures.rs), the plan's source hash at the close, the report-template version, the
//! quality figures, what was missing or stale at the status date, and the change ledger: the tasks
//! whose dates moved since the previous closed period (or the baseline, for the first), each with its
//! dates before and after, what drove it (the driving predecessor and link, or a tie), its calendar,
//! state, remaining work and scope changes, and the revision it came from with its author and
//! acceptance (the change record of record.rs does the comparing). Later edits never rewrite a closed
//! period (`kept`, checked by every operation); a period is reopened only by a correction
//! (`Op::PeriodCorrect`), which keeps the original figures and records the corrected ones beside
//! them with the reason, the author and the date.
use crate::cal::{date_of, DAY};
use crate::fields::Calc;
use crate::figures::Fig;
use crate::model::*;
use crate::record::{self, Was};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The report-template version a closed period is reported with (raised when the pack items that
/// read a closed period change what they show).
pub const TEMPLATE: &str = "report-template 1";
/// At most this many tasks are kept in a period's ledger (all moved tasks are counted).
pub const MAX_LINES: usize = 10_000;

/// One task of the ledger. Pairs are [before, after]; an empty pair did not change.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub uid: u32, pub id: String, pub name: String,
    /// "Added", "Deleted" or "" (in both).
    #[serde(skip_serializing_if = "String::is_empty")] pub scope: String,
    pub start: [String; 2], pub finish: [String; 2],
    /// The finish moved, calendar days (+ later).
    pub days: i64,
    /// What holds the task where it is: "After A20 Dig (FS +2d)", a tie of two or more, its constraint, its actual dates, the status date.
    pub driver: String,
    #[serde(skip_serializing_if = "is_empty2")] pub cal: [String; 2],
    #[serde(skip_serializing_if = "is_empty2")] pub status: [String; 2],
    #[serde(skip_serializing_if = "is_empty2")] pub rem: [String; 2],
    #[serde(skip_serializing_if = "is_empty2")] pub pct: [String; 2],
    /// The revision it came from (a shared plan's save or a revision brought in), who made it and how it was accepted.
    #[serde(skip_serializing_if = "String::is_empty")] pub source: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub by: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub accepted: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub crit: bool,
}
fn is_empty2(v: &[String; 2]) -> bool { v[0].is_empty() && v[1].is_empty() }

/// A correction of a closed period: when, by whom, why, and the corrected figures (the others stand).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Correction { pub on: Option<NaiveDate>, pub by: String, pub reason: String, pub figs: Vec<Fig> }

/// The plan's source hash: FNV-1a 64 of what decides its dates and figures (tasks, calendars,
/// resources, status date, settings), as hex.
pub fn source_hash(p: &Project) -> String {
    let v = serde_json::to_vec(&(&p.tasks, &p.calendars, &p.calendar, &p.resources, &p.status, &p.start, &p.opts, &p.day_min, &p.currency)).unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in v { h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3) }
    format!("{h:016x}")
}

/// What holds task `i` where it is: its driving predecessors with the link (two or more are a tie),
/// else its actual dates, its constraint, or the status date.
pub fn driver(c: &Calc, i: usize) -> String { driver_by(c, i, &drivers(&c.s)) }

/// Each task's driving links (indices into `s.edges`), worked out once for the whole ledger.
pub fn drivers(s: &crate::sched::Sched) -> Vec<Vec<usize>> {
    let mut v = vec![vec![]; s.es.len()];
    for (k, (e, d)) in s.edges.iter().zip(&s.drive).enumerate() { if *d { v[e.s].push(k) } }
    v
}

fn driver_by(c: &Calc, i: usize, dv: &[Vec<usize>]) -> String {
    let (p, s) = (c.p, &c.s);
    let t = &p.tasks[i];
    let drv: Vec<String> = dv.get(i).into_iter().flatten().map(|&k| (&s.edges[k], ())).map(|(e, _)| {
        let lag = if e.lag == 0 { String::new() } else { format!(" {}{}", if e.lag > 0 { "+" } else { "" }, crate::parse::fmt_dur(e.lag, Unit::D, p.day_min)) };
        let pt = &p.tasks[e.p];
        format!("{}{} ({:?}{lag})", if pt.code.is_empty() { String::new() } else { format!("{} ", pt.code) }, pt.name, e.kind)
    }).collect();
    if t.act_start.is_some() { return "Its actual dates".into() } // i18n
    match drv.len() {
        0 if t.constraint != Constraint::ASAP && t.cdate.is_some() => "Its constraint".into(), // i18n
        0 if p.status.is_some_and(|d| s.es[i] >= crate::cal::at(d) + DAY) => "Held at the status date".into(), // i18n
        0 => String::new(),
        1 => format!("After {}", drv[0]), // i18n
        _ => format!("Tie: after {}", drv.join(" and ")), // i18n
    }
}

/// The record a close stores (everything but the label and comment).
pub fn close(p: &Project, label: String, comment: String, fmt: &str) -> Result<Snapshot, String> {
    let c = Calc::new(p, fmt, p.status.unwrap_or(p.start));
    if let Some(e) = &c.error { return Err(e.clone()) }
    let s = &c.s;
    let day = p.status.unwrap_or_else(|| date_of(s.start));
    let rows = p.tasks.iter().enumerate().map(|(i, t)| SnapRow { uid: t.uid, start: s.es[i], finish: s.ef[i], pct: t.pct, cost: c.l.cost[i], crit: s.critical(p, i), tf: s.tf[i],
        rem: record::remaining(&c, i), cal: t.cal.clone().unwrap_or_default(), st: record::state(t) }).collect();
    let checks = crate::check::run(&c, &p.health.limits);
    let sc = crate::check::score(&checks, &p.health);
    let f = crate::figures::of_checked(&c, &sc);
    let es = crate::progress::earned_schedule(&c);
    let (spi, _, cpi) = crate::figures::indices(&c);
    // The ledger: against the previous closed period on or before this one, else the baseline.
    let prev = p.snapshots.iter().filter(|x| x.date.is_some_and(|d| d <= day)).max_by_key(|x| x.date);
    let has_bl = p.tasks.iter().any(|t| t.bls.contains_key(&0));
    let (rec, since) = match prev {
        Some(x) => (Some(record::record(Was::Period(x), &c)), format!("Closed period {}", if x.label.is_empty() { x.date.map(|d| d.to_string()).unwrap_or_default() } else { x.label.clone() })), // i18n
        None if has_bl => (Some(record::record(Was::Baseline(0), &c)), "Baseline".into()), // i18n
        None => (None, String::new()),
    };
    let from = prev.and_then(|x| x.date);
    let (ledger, moved) = rec.map_or((vec![], 0), |r| lines(&c, &r, from, day));
    Ok(Snapshot { date: Some(day), label, comment, finish: s.finish, pct: crate::figures::pct(&c).unwrap_or(0.0), cost: crate::figures::leaves(&c).iter().map(|&i| c.l.cost[i]).sum(), rows,
        health: (!sc.grade.is_empty()).then_some(sc.score), spi, cpi, spi_t: es.map(|e| e.spi_t).filter(|v| v.is_finite()),
        quality: crate::quality::metrics(&c, &checks, &sc), notes: f.notes.clone(), figs: f.figs, hash: source_hash(p), template: TEMPLATE.into(), ledger, since, moved, corrections: vec![] })
}

/// The ledger's lines from a change record: the tasks whose dates moved, and those added or deleted.
fn lines(c: &Calc, r: &record::Record, from: Option<NaiveDate>, to: NaiveDate) -> (Vec<Line>, usize) {
    let p = c.p;
    // Shared plan saves and revisions brought in during the period, by task.
    let within = |d: Option<NaiveDate>| d.is_some_and(|d| from.is_none_or(|f| d > f) && d <= to);
    let mut src: HashMap<u32, (String, String, String)> = HashMap::new();
    for e in p.team.log.iter().filter(|e| within(e.at.map(|a| a.date()))) {
        for &u in &e.uids { src.insert(u, (format!("Shared save {}", e.at.map(|a| a.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()), e.who.clone(), "Saved to the shared plan".into())); } // i18n
    }
    let names: HashMap<&str, u32> = p.tasks.iter().map(|t| (t.name.as_str(), t.uid)).collect();
    for a in p.revisions.log.iter().filter(|a| within(a.date)) {
        for it in a.items.iter().filter(|x| x.took) {
            if let Some(&u) = names.get(it.task.as_str()) { src.insert(u, (format!("Revision {}", a.source), String::new(), format!("Accepted {}", a.date.map(|d| d.to_string()).unwrap_or_default()))); } // i18n
        }
    }
    let mut out: Vec<Line> = vec![];
    let mut at: HashMap<u32, usize> = HashMap::new();
    for e in &r.items {
        let k = match at.get(&e.uid) { Some(&k) => k, None => {
            out.push(Line { uid: e.uid, id: e.id.clone(), name: e.name.clone(), days: e.days, crit: e.crit, ..Default::default() });
            at.insert(e.uid, out.len() - 1);
            out.len() - 1
        } };
        let l = &mut out[k];
        let pair = |x: &mut [String; 2]| *x = [e.was.clone(), e.now.clone()];
        match e.kind.as_str() {
            "Added" | "Deleted" => { l.scope = e.kind.clone(); if e.kind == "Added" { l.finish[1] = e.now.clone() } else { l.finish[0] = e.was.clone() } }
            "Start" => pair(&mut l.start), "Finish" => pair(&mut l.finish), "Calendar" => pair(&mut l.cal), "Remaining duration" => pair(&mut l.rem), "% complete" => pair(&mut l.pct),
            "Actual start" => l.status = [if e.was.is_empty() { "Not started".into() } else { e.was.clone() }, if e.now.is_empty() { "Not started".into() } else { "Started".into() }], // i18n
            "Actual finish" => l.status = [if l.status[0].is_empty() { "Started".into() } else { l.status[0].clone() }, "Finished".into()], // i18n
            _ => {}
        }
    }
    let (ix, dv) = (&c.id_of, drivers(&c.s));
    out.retain(|l| !l.scope.is_empty() || !is_empty2(&l.start) || !is_empty2(&l.finish));
    // Moved tasks are counted; the first MAX_LINES (critical first, then by how far they moved) are kept.
    let moved = out.iter().filter(|l| l.scope.is_empty()).count();
    out.truncate(MAX_LINES);
    for l in &mut out {
        if l.scope != "Deleted" { if let Some(i) = ix.get(&l.uid).map(|k| k - 1) {
            l.driver = driver_by(c, i, &dv);
        } }
        if let Some((s, b, a)) = src.get(&l.uid) { (l.source, l.by, l.accepted) = (s.clone(), b.clone(), a.clone()) }
    }
    (out, moved)
}

/// A closed period's figures: as closed, or with its corrections laid over them. Periods closed
/// before 0.14.14 give what they stored (finish, % complete, cost, SPI, CPI, health).
pub fn figs(sn: &Snapshot, corrected: bool, fmt: &str, cur: &Currency) -> Vec<Fig> {
    let mut v = if sn.figs.is_empty() {
        let fin = Some(((sn.finish - 1).max(0)).div_euclid(DAY) as f64);
        [("finish", fin), ("pct", Some(sn.pct)), ("cost", Some(sn.cost)), ("spi", sn.spi), ("cpi", sn.cpi), ("health", sn.health)].into_iter()
            .map(|(k, v)| { let v = v.map(|v| round(k, v, cur)); Fig { key: k.into(), value: v, text: text_in(fmt, cur, k, v) } }).collect()
    } else { sn.figs.clone() };
    if corrected { for c in &sn.corrections { for f in &c.figs { match v.iter_mut().find(|x| x.key == f.key) { Some(x) => *x = f.clone(), None => v.push(f.clone()) } } } }
    v
}

fn round(k: &str, v: f64, cur: &Currency) -> f64 {
    let dp = crate::figures::def(k).map_or(2, |d| if d.1 == "money" { cur.decimals.min(10) } else { d.2 });
    let m = 10f64.powi(dp as i32);
    (v * m * (1.0 + 1e-15)).round() / m + 0.0
}

/// A figure's text in a date format and currency (as `figures::text`).
pub fn text_in(fmt: &str, cur: &Currency, key: &str, v: Option<f64>) -> String { crate::figures::text_with(fmt, cur, key, v) }

/// "Closed" or "Corrected".
pub fn state(sn: &Snapshot) -> &'static str { if sn.corrections.is_empty() { "Closed" } else { "Corrected" } } // i18n

/// Corrects closed period `n`: the corrected figures (key, value; None reads "—") beside the
/// original ones, with the reason, author and date. The original figures and ledger stay.
pub fn correct(p: &mut Project, n: usize, reason: &str, by: &str, on: NaiveDate, values: &[(String, Option<f64>)], fmt: &str) -> Result<(), String> {
    let cur = p.currency.clone();
    let sn = p.snapshots.get_mut(n).ok_or("That closed period does not exist.")?;
    if reason.trim().is_empty() { return Err("A correction needs its reason.".into()) }
    if by.trim().is_empty() { return Err("A correction needs the name of who makes it.".into()) }
    if values.is_empty() { return Err("A correction changes at least one figure.".into()) }
    let mut figs = vec![];
    for (k, v) in values {
        if crate::figures::def(k).is_none() { return Err(format!("Unknown figure: {k}.")) }
        if v.is_some_and(|x| !x.is_finite()) { return Err(format!("{k}: not a number.")) }
        let v = v.map(|x| round(k, x, &cur));
        figs.push(Fig { key: k.clone(), value: v, text: text_in(fmt, &cur, k, v) });
    }
    if sn.figs.is_empty() { sn.figs = figs_of_old(sn, fmt, &cur) }
    sn.corrections.push(Correction { on: Some(on), by: by.trim().chars().take(80).collect(), reason: reason.trim().chars().take(1000).collect(), figs });
    Ok(())
}
fn figs_of_old(sn: &Snapshot, fmt: &str, cur: &Currency) -> Vec<Fig> { figs(sn, false, fmt, cur) }

/// Closed periods stay as they were: every operation but a correction keeps them (more may be added).
/// A correction adds one correction to one period and nothing else.
pub fn kept(before: &Project, after: &Project, correcting: Option<usize>) -> Result<(), String> {
    const MSG: &str = "A closed period cannot be changed: correct it (Progress › Closed Periods › Correct…), with the reason."; // i18n
    if after.snapshots.len() < before.snapshots.len() { return Err(MSG.into()) }
    for (k, (a, b)) in before.snapshots.iter().zip(&after.snapshots).enumerate() {
        if a == b { continue }
        let one = correcting == Some(k) && b.corrections.len() == a.corrections.len() + 1 && b.corrections[..a.corrections.len()] == a.corrections[..]
            && Snapshot { corrections: vec![], figs: vec![], ..b.clone() } == Snapshot { corrections: vec![], figs: vec![], ..a.clone() } && (a.figs.is_empty() || a.figs == b.figs);
        if !one { return Err(MSG.into()) }
    }
    Ok(())
}

/// One closed period for the window: its record without the rows, its state and its figures
/// (original and corrected).
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Period { pub n: usize, pub label: String, pub date: Option<NaiveDate>, pub state: String, pub hash: String, pub template: String, pub since: String, pub moved: usize,
    pub figs: Vec<Fig>, pub corrected: Vec<Fig>, pub corrections: Vec<Correction>, pub notes: Vec<String>, pub lines: Vec<Line>, pub shown: usize, pub old: bool }

/// The closed periods (newest last), and the ledger of `n` (or of the last).
pub fn view(p: &Project, n: Option<usize>, fmt: &str, max: usize) -> Vec<Period> {
    let last = p.snapshots.len().saturating_sub(1);
    p.snapshots.iter().enumerate().map(|(k, sn)| {
        let full = n.unwrap_or(last) == k;
        Period { n: k, label: sn.label.clone(), date: sn.date, state: state(sn).into(), hash: sn.hash.clone(), template: sn.template.clone(), since: sn.since.clone(), moved: sn.moved,
            figs: figs(sn, false, fmt, &p.currency), corrected: if sn.corrections.is_empty() { vec![] } else { figs(sn, true, fmt, &p.currency) }, corrections: sn.corrections.clone(), notes: sn.notes.clone(),
            lines: if full { sn.ledger.iter().take(max).cloned().collect() } else { vec![] }, shown: if full { sn.ledger.len().min(max) } else { 0 }, old: sn.hash.is_empty() }
    }).collect()
}

const HEAD: [&str; 18] = ["Activity ID", "Task", "Scope", "Start before", "Start after", "Finish before", "Finish after", "Finish moved (days)", "Driver", "Calendar before", "Calendar after",
    "Status before", "Status after", "Remaining before", "Remaining after", "Source revision", "Author", "Acceptance"]; // i18n

/// The ledger of one closed period as sheets: the ledger, then the period's figures (original and corrected).
pub fn sheets(p: &Project, n: usize, fmt: &str) -> Result<Vec<crate::io::book::Sheet>, String> {
    use crate::io::book::{Cell as C, Sheet};
    let sn = p.snapshots.get(n).ok_or("That closed period does not exist.")?;
    let mut rows = vec![HEAD.iter().map(|h| C::from(*h)).collect::<Vec<_>>()];
    rows.extend(sn.ledger.iter().map(|l| [l.id.as_str(), &l.name, &l.scope, &l.start[0], &l.start[1], &l.finish[0], &l.finish[1]].iter().map(|x| C::from(*x))
        .chain(std::iter::once(C::Num(l.days as f64)))
        .chain([&l.driver, &l.cal[0], &l.cal[1], &l.status[0], &l.status[1], &l.rem[0], &l.rem[1], &l.source, &l.by, &l.accepted].iter().map(|x| C::from(x.as_str()))).collect()));
    let (orig, cor) = (figs(sn, false, fmt, &p.currency), figs(sn, true, fmt, &p.currency));
    let mut f = vec![["Key", "Figure", "Value", "Text", "Corrected value", "Corrected text"].iter().map(|h| C::from(*h)).collect::<Vec<_>>()]; // i18n
    for x in &orig {
        let y = cor.iter().find(|y| y.key == x.key).filter(|y| !sn.corrections.is_empty() && *y != x);
        f.push(vec![C::from(x.key.as_str()), C::from(crate::figures::def(&x.key).map_or("", |d| d.0)), x.value.map_or(C::Empty, C::Num), C::from(x.text.as_str()), y.and_then(|y| y.value).map_or(C::Empty, C::Num), C::from(y.map_or("", |y| y.text.as_str()))]);
    }
    for c in &sn.corrections { f.push(vec![C::from("correction"), C::from(c.reason.as_str()), C::Empty, C::from(c.by.as_str()), C::Empty, C::from(c.on)]) } // i18n
    Ok(vec![Sheet { name: "Change ledger".into(), widths: vec![11.0, 36.0, 9.0, 12.0, 12.0, 12.0, 12.0, 10.0, 40.0, 14.0, 14.0, 12.0, 12.0, 12.0, 12.0, 28.0, 16.0, 20.0], rows }, // i18n
        Sheet { name: "Period figures".into(), widths: vec![12.0, 30.0, 12.0, 18.0, 14.0, 18.0], rows: f }]) // i18n
}

/// Writes the ledger as a workbook (.xlsx, .ods) or, as .csv, the ledger sheet alone.
pub fn write(path: &std::path::Path, p: &Project, n: usize, fmt: &str) -> Result<(), String> {
    use crate::io::book::Cell as C;
    let sh = sheets(p, n, fmt)?;
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
        let q = |s: &str| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
        let cell = |c: &C| match c { C::Empty => String::new(), C::Text(s) => q(s), C::Num(v) => v.to_string(), C::Date(d) => d.to_string() };
        return std::fs::write(path, sh[0].rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(",") + "\r\n").collect::<String>()).map_err(|e| e.to_string());
    }
    crate::io::book::write(path, &sh)
}

/// The ledger in words (the command line).
pub fn text(p: &Project, v: &[Period]) -> String {
    let mut o = format!("Closed periods of {}: {}\n", p.name, v.len());
    for x in v {
        o += &format!("{:>3}. {:<24} {} {:<9} {} tasks moved{}{}\n", x.n + 1, x.label, x.date.map(|d| d.to_string()).unwrap_or_default(), x.state, x.moved, if x.since.is_empty() { String::new() } else { format!(" since {}", x.since) }, if x.old { " (closed before ledgers were kept)" } else { "" });
        if x.lines.is_empty() && x.shown == 0 { continue }
        let show = |f: &[Fig]| f.iter().filter(|f| matches!(f.key.as_str(), "finish" | "variance" | "pct" | "spi" | "cpi" | "health")).map(|f| format!("{} {}", crate::figures::def(&f.key).map_or("", |d| d.0), f.text)).collect::<Vec<_>>().join("; ");
        o += &format!("     Figures: {}\n", show(&x.figs));
        if !x.corrected.is_empty() { o += &format!("     Corrected: {}\n", show(&x.corrected)); for c in &x.corrections { o += &format!("       {} by {}: {}\n", c.on.map(|d| d.to_string()).unwrap_or_default(), c.by, c.reason) } }
        for n in &x.notes { o += &format!("     {n}\n") }
        o += &format!("     Source hash {} · {}\n", x.hash, x.template);
        for l in &x.lines {
            o += &format!("     {:<8} {:<30} {:<8} {} → {} ({:+}d) {}{}\n", l.id, l.name.chars().take(30).collect::<String>(), l.scope, l.finish[0], l.finish[1], l.days, l.driver, if l.source.is_empty() { String::new() } else { format!(" [{}{}]", l.source, if l.by.is_empty() { String::new() } else { format!(", {}", l.by) }) });
        }
        if x.moved + x.lines.iter().filter(|l| !l.scope.is_empty()).count() > x.lines.len() { o += &format!("     … {} lines in all\n", x.moved) }
    }
    o.trim_end().to_string()
}

#[cfg(test)]
#[path = "ledger_cases.rs"]
mod cases;
