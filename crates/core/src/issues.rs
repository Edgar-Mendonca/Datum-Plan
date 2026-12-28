//! Issues raised by thresholds: a plan-level list of rules (a metric the engine already works out, a
//! comparison, a limit, a scope, a severity and an owner), evaluated at the status date, and the issues
//! register they feed. Each breach is keyed by its rule and subject ("3:t:120"), so checking again
//! updates the same issue: a new breach raises an Open issue, a breach that clears marks its issue
//! "Cleared by the plan" (resolved, with the date; closing stays a person's call), and a breach that
//! returns reopens the same issue with a note. Issues can be added by hand too. Notes and status steps
//! are only ever added, never rewritten. Kept in `Project.issues`, changed only through
//! `Op::IssueRules`, `Op::IssueCheck`, `Op::IssuePut`, `Op::IssueStatus` and `Op::IssueNote` (one Undo step each).
use crate::{cal::date_of, fields::Calc, model::*};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const SEVERITIES: [&str; 3] = ["Low", "Medium", "High"];
pub const STATUSES: [&str; 4] = ["Open", "In progress", "Resolved", "Closed"];
pub const OPS: [&str; 4] = ["<", "<=", ">", ">="];
const MAX_ISSUES: usize = 100_000;
const MAX_RULES: usize = 200;
const MAX_NOTES: usize = 500;
/// Breaches one rule raises at most (the worst first), so a plan far off its limits stays readable.
pub const MAX_BREACHES: usize = 500;
/// Built-in rules have the ids 1…METRICS.len(); rules added by the user start here.
pub const OWN_RULES: u32 = 101;

/// A metric a rule can watch: what it measures, in what unit, on what subject, and its built-in rule.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
pub struct Metric {
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// "days", "index", "money", "score", "rate".
    pub unit: &'static str,
    /// "task", "plan", "account", "document", "order", "check".
    pub subject: &'static str,
    /// A WBS branch or a filter narrows it (else it looks at the whole plan).
    pub scoped: bool,
    pub op: &'static str,
    pub limit: f64,
    pub severity: &'static str,
    pub on: bool,
}
#[allow(clippy::too_many_arguments)]
const fn m(key: &'static str, name: &'static str, about: &'static str, unit: &'static str, subject: &'static str, scoped: bool, op: &'static str, limit: f64, severity: &'static str, on: bool) -> Metric {
    Metric { key, name, about, unit, subject, scoped, op, limit, severity, on }
}

/// The metrics, in the order the Rules pane lists them; each one's built-in rule has its position + 1 as id.
pub const METRICS: [Metric; 14] = [
    m("float", "Total float", "Unfinished tasks whose total float (working days) is below the limit: negative float, or near-critical with a higher limit", "days", "task", true, "<", 0.0, "High", true), // i18n
    m("slip", "Finish slip against baseline", "Unfinished tasks finishing later than their baseline finish by more than the limit (working days)", "days", "task", true, ">", 10.0, "Medium", false), // i18n
    m("protected", "Protected date at risk", "Milestones whose forecast passes their protected (contract) date by more than the limit (calendar days)", "days", "task", true, ">", 0.0, "High", true), // i18n
    m("milestone", "Milestone slip", "Unfinished milestones forecast later than their baseline by more than the limit (calendar days)", "days", "task", true, ">", 5.0, "Medium", true), // i18n
    m("spi", "SPI", "The schedule performance index of the scope (earned ÷ planned value) below the limit", "index", "plan", true, "<", 0.9, "Medium", true), // i18n
    m("cpi", "CPI", "The cost performance index of the scope (earned value ÷ actual cost) below the limit", "index", "plan", true, "<", 0.9, "Medium", false), // i18n
    m("eac", "Forecast over budget", "Budget accounts whose forecast at completion (EAC) passes the current budget by more than the limit", "money", "account", true, ">", 0.0, "High", true), // i18n
    m("funding", "Funding shortfall", "The forecast spend passes the funds available in some period, by more than the limit", "money", "plan", false, ">", 0.0, "High", true), // i18n
    m("document", "Document overdue", "Documents in the Document Register not sent, or kept in review, more than the limit (days) past their date", "days", "document", true, ">", 0.0, "Medium", false), // i18n
    m("procurement", "Order late for its need date", "Orders in the Procurement Register forecast to arrive more than the limit (days) after the plan needs them", "days", "order", true, ">", 0.0, "Medium", false), // i18n
    m("hse", "HSE incident rate", "The total recordable incident rate (TRIR, last 12 months) of the HSE log over the limit", "rate", "plan", false, ">", 1.0, "High", false), // i18n
    m("health", "Health score", "The schedule's health score (Check Schedule) below the limit", "score", "plan", false, "<", 70.0, "Low", false), // i18n
    m("check", "Health check failing", "Each schedule check (Check Schedule) that fails its own limit", "index", "check", false, ">", 0.0, "Low", false), // i18n
    m("noprogress", "No progress past its start", "Tasks with no progress whose (baseline) start is more than the limit (calendar days) before the status date", "days", "task", true, ">", 0.0, "Medium", false), // i18n
];

pub fn metric(key: &str) -> Option<&'static Metric> { METRICS.iter().find(|x| x.key == key) }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Register {
    /// The rules that differ from their built-in one, and the user's own (id ≥ `OWN_RULES`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    /// The register, by id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Issue>,
}

/// A threshold rule: metric `metric` compared (`op`) with `limit`, in a scope (a WBS branch `wbs`, a
/// task uid; tasks passing the filter named `filter`; both empty: the whole plan).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub id: u32,
    pub metric: String,
    /// Its own name (empty: the metric's).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub op: String,
    pub limit: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub wbs: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub filter: String,
    pub severity: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub owner: String,
    pub on: bool,
}
fn is_zero(v: &u32) -> bool { *v == 0 }

/// An issue: raised by rule `rule` for its breach `key` (0 and "": added by hand), about `subject`
/// ("t:<uid>", "a:<uid>", "d:<id>", "o:<id>", "c:<check>", "w:<uid>", "plan" or "").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Issue {
    pub id: u32,
    pub number: String,
    pub title: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub rule: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subject: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subject_name: String,
    pub severity: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub owner: String,
    pub status: String,
    pub raised: Option<NaiveDate>,
    pub due: Option<NaiveDate>,
    /// The measured value and the limit when raised, and the value at the last check.
    pub value: Option<f64>,
    pub limit: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    pub last: Option<f64>,
    /// The day the plan cleared the breach ("Cleared by the plan"), while it stays clear.
    pub cleared: Option<NaiveDate>,
    pub notes: Vec<Note>,
}

/// A note on an issue: when, who, what; `kind` "status" for a status step, "plan" for what a check
/// wrote (raised, cleared, back), "" for a person's note.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub on: Option<NaiveDate>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
}

impl Register {
    pub fn is_empty(&self) -> bool { self.rules.is_empty() && self.items.is_empty() }
    pub fn tidy(&mut self) {
        self.items.truncate(MAX_ISSUES);
        let mut next = self.items.iter().map(|x| x.id).max().unwrap_or(0);
        let mut seen = std::collections::HashSet::new();
        for x in &mut self.items {
            if x.id == 0 || !seen.insert(x.id) { next += 1; x.id = next; seen.insert(x.id); }
            if !STATUSES.contains(&x.status.as_str()) { x.status = "Open".into() }
            if !SEVERITIES.contains(&x.severity.as_str()) { x.severity = "Medium".into() }
        }
        self.items.sort_by_key(|x| x.id);
        self.rules.retain(|r| r.id != 0);
        self.rules.sort_by_key(|r| r.id);
        self.rules.dedup_by_key(|r| r.id);
    }
    pub fn get(&self, id: u32) -> Option<&Issue> { self.items.binary_search_by_key(&id, |x| x.id).ok().map(|k| &self.items[k]) }
}

impl Issue {
    /// Open or in progress: still to deal with.
    pub fn open(&self) -> bool { matches!(self.status.as_str(), "Open" | "In progress") }
}

/// The built-in rule of metric `k`.
fn builtin(k: usize) -> Rule {
    let x = &METRICS[k];
    Rule { id: k as u32 + 1, metric: x.key.into(), op: x.op.into(), limit: x.limit, severity: x.severity.into(), on: x.on, ..Default::default() }
}

/// The plan's rules: every built-in one (as the plan changed it), then the user's own, by id.
pub fn rules(p: &Project) -> Vec<Rule> {
    let own = &p.issues.rules;
    let mut v: Vec<Rule> = (0..METRICS.len()).map(|k| own.iter().find(|r| r.id == k as u32 + 1).cloned().unwrap_or_else(|| builtin(k))).collect();
    v.extend(own.iter().filter(|r| r.id >= OWN_RULES).cloned());
    v
}

/// A rule's name: its own, else its metric's.
pub fn rule_name(r: &Rule) -> String { if r.name.trim().is_empty() { metric(&r.metric).map_or(r.metric.clone(), |m| m.name.to_string()) } else { r.name.clone() } }

fn r2(v: f64) -> f64 { if v.is_finite() { (v * 100.0).round() / 100.0 } else { 0.0 } }

fn hit(v: f64, op: &str, lim: f64) -> bool {
    let (v, lim) = (r2(v), r2(lim));
    match op { "<" => v < lim, "<=" => v <= lim, ">=" => v >= lim, _ => v > lim }
}

// ---------- evaluation ----------

/// A rule broken by one subject: the stable key (rule id + subject), the subject, the task to go to,
/// the measured value against the limit, and a title for the issue it raises.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Breach {
    pub key: String,
    pub rule: u32,
    pub subject: String,
    pub name: String,
    /// The task to show (0: none).
    pub uid: u32,
    pub value: f64,
    pub limit: f64,
    pub unit: String,
    pub severity: String,
    pub owner: String,
    pub title: String,
}

/// What evaluating each rule found: breaches by rule, and the rules that could not be evaluated (why).
#[derive(Default)]
pub struct Found { pub breaches: Vec<Breach>, pub counts: HashMap<u32, usize>, pub problems: HashMap<u32, String> }

/// What every metric reads, worked out once per evaluation and only when a rule needs it.
#[derive(Default)]
struct Cache {
    ms: Option<crate::milestones::MsOut>,
    prot: Option<Vec<crate::protect::Warn>>,
    checks: Option<Vec<crate::check::Check>>,
}

/// The task rows a rule looks at: all (None), or those under its WBS item and passing its filter.
fn scope(c: &Calc, r: &Rule) -> Result<Option<Vec<bool>>, String> {
    let p = c.p;
    if r.wbs == 0 && r.filter.trim().is_empty() { return Ok(None) }
    let mut v = vec![true; p.tasks.len()];
    if r.wbs != 0 {
        let i = p.idx(r.wbs).ok_or("Its WBS item is no longer in the plan.")?; // i18n
        let lv = p.tasks[i].level;
        let mut j = i + 1;
        while j < p.tasks.len() && p.tasks[j].level > lv { j += 1 }
        for (k, x) in v.iter_mut().enumerate() { *x = k >= i && k < j }
    }
    if !r.filter.trim().is_empty() {
        let f = crate::pack::filter_named(p, r.filter.trim()).ok_or_else(|| format!("There is no filter called {}.", r.filter.trim()))?; // i18n
        for (i, x) in v.iter_mut().enumerate() { if *x { *x = c.matches(i, &f) } }
    }
    Ok(Some(v))
}

/// Every breach of the rules `rules` (switched off ones too when `all`) at the status date.
pub fn evaluate(c: &Calc, rules: &[Rule], all: bool) -> Found {
    let (p, s) = (c.p, &c.s);
    let day = p.day_min.max(1) as f64;
    let today = c.as_of();
    let mut cache = Cache::default();
    let mut out = Found::default();
    let leaves: Vec<usize> = (0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i]).collect();
    let tname = |i: usize| { let t = &p.tasks[i]; if t.code.is_empty() { t.name.clone() } else { format!("{} {}", t.code, t.name) } };
    let tsub = |i: usize| format!("t:{}", p.tasks[i].uid);
    for r in rules.iter().filter(|r| all || r.on) {
        let Some(mt) = metric(&r.metric) else { out.problems.insert(r.id, format!("No metric called {}.", r.metric)); continue }; // i18n
        let sc = match if mt.scoped { scope(c, r) } else { Ok(None) } { Ok(x) => x, Err(e) => { out.problems.insert(r.id, e); continue } };
        let ins = |i: usize| sc.as_ref().is_none_or(|v| v[i]);
        let ins_uid = |u: u32| sc.is_none() || (u != 0 && c.id_of.get(&u).is_some_and(|&k| ins(k - 1)));
        // (subject, name, task to show, value)
        let mut got: Vec<(String, String, u32, f64)> = vec![];
        match mt.key {
            "float" => for &i in leaves.iter().filter(|&&i| ins(i) && c.pct[i] < 100) { got.push((tsub(i), tname(i), p.tasks[i].uid, s.tf[i] as f64 / day)) },
            "slip" => for &i in leaves.iter().filter(|&&i| ins(i) && c.pct[i] < 100 && p.tasks[i].bls.contains_key(&0)) { got.push((tsub(i), tname(i), p.tasks[i].uid, c.val(i, "vfinish").num() / day)) },
            "protected" => for w in cache.prot.get_or_insert_with(|| crate::protect::warnings(c)).iter().filter(|w| ins_uid(w.uid)) { got.push((format!("t:{}", w.uid), p.idx(w.uid).map_or(w.name.clone(), tname), w.uid, w.days as f64)) },
            "milestone" => for x in cache.ms.get_or_insert_with(|| crate::milestones::list(c, 0, 5)).rows.iter().filter(|x| !x.done && ins_uid(x.uid)) { if let Some(v) = x.var { got.push((format!("t:{}", x.uid), p.idx(x.uid).map_or(x.name.clone(), tname), x.uid, v as f64)) } },
            "spi" | "cpi" => {
                let (mut pv, mut ev, mut ac) = (0.0, 0.0, 0.0);
                for &i in leaves.iter().filter(|&&i| ins(i)) { (pv, ev, ac) = (pv + c.ev.pv[i], ev + c.ev.ev[i], ac + c.ev.ac[i]) }
                let v = if mt.key == "spi" { (pv > 0.0).then_some(ev / pv) } else { (ac > 0.0).then_some(ev / ac) };
                let (sub, name, uid) = if r.wbs != 0 { (format!("w:{}", r.wbs), p.idx(r.wbs).map_or(String::new(), tname), r.wbs) } else if !r.filter.trim().is_empty() { ("plan".into(), format!("Tasks in the filter {}", r.filter.trim()), 0) } else { ("plan".into(), p.name.clone(), 0) }; // i18n
                if let Some(v) = v { got.push((sub, name, uid, v)) }
            }
            "eac" => if !p.budget.accounts.is_empty() {
                let o = crate::budget::view(c);
                for x in o.own_rows.iter().filter(|x| ins_uid(x.uid) && (x.current != 0.0 || x.eac != 0.0)) { got.push((format!("a:{}", x.uid), if x.id.is_empty() { x.name.clone() } else { format!("{} {}", x.id, x.name) }, x.uid, x.eac - x.current)) }
            },
            "funding" => if !p.budget.funds.is_empty() {
                let f = crate::budget::funding_view(c, crate::period::kind_of(p));
                got.push(("plan".into(), match f.first_short { Some(d) => format!("Funding, short from {}", date_of(d * crate::cal::DAY).format(&c.fmt)), None => "Funding".into() }, 0, if f.first_short.is_some() { f.max_gap } else { 0.0 })); // i18n
            },
            "document" => if !p.documents.docs.is_empty() {
                let o = crate::docreg::status(c);
                let at = o.data_date.unwrap_or(today);
                for (x, d) in o.docs.iter().zip(&p.documents.docs).filter(|(x, d)| !x.done && x.id == d.id && ins_uid(d.task)) {
                    let late = match x.skey.as_str() { "not_sub_late" => x.late1, "review_late" => x.due.map_or(0, |d| (at - d).num_days()), _ => continue };
                    got.push((format!("d:{}", d.id), format!("{} {}", d.number, d.title).trim().into(), d.task, late as f64));
                }
            },
            "procurement" => if !p.procurement.items.is_empty() {
                let o = crate::procure::status(c);
                for (x, it) in o.items.iter().zip(&p.procurement.items).filter(|(x, it)| x.id == it.id && x.actual[4].is_none() && x.skey != "off" && ins_uid(it.task)) {
                    if let Some(f) = x.float { got.push((format!("o:{}", it.id), format!("{} {}", it.tag, it.name).trim().into(), it.need.max(it.task), -f as f64)) }
                }
            },
            "hse" => if p.modules.iter().any(|m| m == "hse") {
                let o = crate::hse::view((&p.hse, &[(p.name.clone(), c)]), &[], today);
                if let Some(x) = o.rows.last().filter(|x| x.cum_hours > 0.0) { got.push(("plan".into(), format!("HSE log ({})", x.month), 0, x.trir12)) } // i18n
            },
            "health" => {
                let ch = cache.checks.get_or_insert_with(|| crate::check::run(c, &p.health.limits));
                let h = crate::check::score(ch, &p.health);
                if h.assessed != "Not assessed" { got.push(("plan".into(), "Schedule health".into(), 0, h.score)) } // i18n
            }
            "check" => {
                let ch = cache.checks.get_or_insert_with(|| crate::check::run(c, &p.health.limits));
                for x in ch.iter().filter(|x| !x.pass && crate::check::weight(&p.health, x.key) > 0.0 && (x.total > 0 || matches!(x.key, "cpt" | "cpli"))) {
                    // Each check has its own limit and direction: the breach is the check failing.
                    got.push((format!("c:{}", x.key), x.name.to_string(), x.uids.first().copied().unwrap_or(0), r2(x.value)));
                }
            }
            _ => { // noprogress
                let st = c.status_at();
                for &i in leaves.iter().filter(|&&i| ins(i) && p.tasks[i].dur > 0 && c.pct[i] == 0 && p.tasks[i].act_start.is_none()) {
                    let start = p.tasks[i].bls.get(&0).map_or(s.es[i], |b| b.start);
                    if start < st { got.push((tsub(i), tname(i), p.tasks[i].uid, (crate::cal::at(today) - crate::cal::at(date_of(start))) as f64 / crate::cal::DAY as f64)) }
                }
            }
        }
        let checks = mt.key == "check";
        let mut b: Vec<Breach> = got.into_iter().filter(|g| checks || hit(g.3, &r.op, r.limit)).map(|(subject, name, uid, value)| {
            let limit = if checks { cache.checks.as_ref().and_then(|ch| ch.iter().find(|x| format!("c:{}", x.key) == subject)).map_or(0.0, |x| x.lim) } else { r.limit };
            Breach { key: format!("{}:{subject}", r.id), rule: r.id, title: format!("{}: {name}", rule_name(r)), subject, name, uid, value: r2(value), limit, unit: mt.unit.into(), severity: r.severity.clone(), owner: r.owner.clone() }
        }).collect();
        // The worst first: the furthest past the limit.
        let less = r.op.starts_with('<');
        b.sort_by(|x, y| { let o = x.value.partial_cmp(&y.value).unwrap_or(std::cmp::Ordering::Equal); if less { o } else { o.reverse() } });
        out.counts.insert(r.id, b.len());
        b.truncate(MAX_BREACHES);
        out.breaches.extend(b);
    }
    out
}

// ---------- the check: new, cleared and back ----------

/// What checking the rules now would do: issues raised (the breaches with no issue yet), issues the
/// plan has cleared, issues that come back, and those still breached.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Preview {
    pub day: Option<NaiveDate>,
    pub new: Vec<Breach>,
    /// (id, number, title)
    pub cleared: Vec<(u32, String, String)>,
    pub back: Vec<(u32, String, String)>,
    pub still: usize,
    /// Breaches of switched-on rules.
    pub breaches: usize,
}

/// The day a check is made: the status date, else `on`, else the plan's progress date.
fn check_day(c: &Calc, on: Option<NaiveDate>) -> NaiveDate { c.p.status.or(on).unwrap_or_else(|| c.as_of()) }

/// Issues a rule that is switched off, or no longer there, raised: left as they are by a check.
fn live(rs: &[Rule], x: &Issue) -> bool { x.rule != 0 && !x.key.is_empty() && rs.iter().any(|r| r.id == x.rule && r.on) }

pub fn preview(c: &Calc, on: Option<NaiveDate>) -> Preview {
    let rs = rules(c.p);
    preview_of(c, &rs, &evaluate(c, &rs, false).breaches, on)
}

fn preview_of(c: &Calc, rs: &[Rule], b: &[Breach], on: Option<NaiveDate>) -> Preview {
    let items = &c.p.issues.items;
    let by: HashMap<&str, &Issue> = items.iter().filter(|x| !x.key.is_empty()).map(|x| (x.key.as_str(), x)).collect();
    let mut o = Preview { day: Some(check_day(c, on)), breaches: b.len(), ..Default::default() };
    let now: std::collections::HashSet<&str> = b.iter().map(|x| x.key.as_str()).collect();
    for x in b {
        match by.get(x.key.as_str()) {
            None => o.new.push(x.clone()),
            // Back once the plan had cleared it; resolved or closed by a person while breached, it stays so.
            Some(i) if i.cleared.is_some() => o.back.push((i.id, i.number.clone(), i.title.clone())),
            Some(_) => o.still += 1,
        }
    }
    for i in items.iter().filter(|i| live(rs, i) && i.cleared.is_none() && i.status != "Closed" && !now.contains(i.key.as_str())) { o.cleared.push((i.id, i.number.clone(), i.title.clone())) }
    o
}

/// Days to deal with an issue of a severity: High 7, Medium 14, Low 28.
pub fn due_days(sev: &str) -> u64 { match sev { "High" => 7, "Low" => 28, _ => 14 } }

fn next_number(r: &Register) -> String {
    (r.items.len() + 1..).map(|n| format!("IS-{n:03}")).find(|x| !r.items.iter().any(|i| i.number.eq_ignore_ascii_case(x))).unwrap_or_default()
}

/// Checks the rules at the status date and updates the register: new breaches raise Open issues,
/// cleared ones are marked "Cleared by the plan" (resolved), returning ones reopen their issue.
pub fn check(p: &mut Project, fmt: &str, on: Option<NaiveDate>) -> Result<Preview, String> {
    let (o, b) = {
        let c = Calc::new(p, fmt, on.or(p.status).unwrap_or(p.start));
        let rs = rules(p);
        let b = evaluate(&c, &rs, false).breaches;
        (preview_of(&c, &rs, &b, on), b)
    };
    let day = o.day;
    let r = &mut p.issues;
    if r.items.len() + o.new.len() > MAX_ISSUES { return Err("The issues register is full.".into()) } // i18n
    let fmtv = |v: f64, x: &Breach| format!("{} (limit {})", num(v, &x.unit), num(x.limit, &x.unit)); // i18n
    let by: HashMap<String, usize> = r.items.iter().enumerate().filter(|(_, x)| !x.key.is_empty()).map(|(k, x)| (x.key.clone(), k)).collect();
    for x in &b {
        match by.get(&x.key) {
            Some(&k) => {
                let i = &mut r.items[k];
                if i.cleared.is_some() {
                    let was = i.status.clone();
                    (i.status, i.cleared) = ("Open".into(), None);
                    i.notes.push(Note { on: day, text: format!("Breached again: {} (was {was})", fmtv(x.value, x)), kind: "plan".into(), ..Default::default() }); // i18n
                }
                i.last = Some(x.value);
            }
            None => {
                let id = r.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
                let number = next_number(r);
                r.items.push(Issue {
                    id, number, title: x.title.clone(), rule: x.rule, key: x.key.clone(), subject: x.subject.clone(), subject_name: x.name.clone(), severity: x.severity.clone(), owner: x.owner.clone(),
                    status: "Open".into(), raised: day, due: day.map(|d| d + chrono::Days::new(due_days(&x.severity))), value: Some(x.value), limit: Some(x.limit), unit: x.unit.clone(), last: Some(x.value), cleared: None,
                    notes: vec![Note { on: day, text: format!("Raised by the rule: {}", fmtv(x.value, x)), kind: "plan".into(), ..Default::default() }], // i18n
                });
            }
        }
    }
    let gone: std::collections::HashSet<u32> = o.cleared.iter().map(|x| x.0).collect();
    for i in r.items.iter_mut().filter(|i| gone.contains(&i.id)) {
        i.cleared = day;
        if i.open() { i.status = "Resolved".into() }
        i.notes.push(Note { on: day, text: "Cleared by the plan".into(), kind: "plan".into(), ..Default::default() }); // i18n
    }
    Ok(o)
}

/// A value in its unit, as notes and reports write it.
pub fn num(v: f64, unit: &str) -> String {
    let s = format!("{:.2}", if v.abs() < 0.005 { 0.0 } else { v });
    let s = if unit == "index" { s } else { s.trim_end_matches('0').trim_end_matches('.').to_string() };
    match unit { "days" => format!("{s} d"), _ => s }
}

// ---------- the edits ----------

/// Sets the rules: each built-in one kept only when it differs from its default; a rule of id 0 is
/// added with the next own id; own rules not in `set` are removed.
pub fn set_rules(p: &mut Project, set: Vec<Rule>) -> Result<(), String> {
    if set.len() > MAX_RULES { return Err("Too many rules.".into()) } // i18n
    let mut next = p.issues.rules.iter().chain(&set).map(|r| r.id).max().unwrap_or(0).max(OWN_RULES - 1);
    let mut v = vec![];
    for mut r in set {
        let mt = metric(&r.metric).ok_or_else(|| format!("No metric called {}.", r.metric))?; // i18n
        if !OPS.contains(&r.op.as_str()) { r.op = mt.op.into() }
        if !r.limit.is_finite() { return Err("A limit is a number.".into()) } // i18n
        if !SEVERITIES.contains(&r.severity.as_str()) { return Err("Severity is Low, Medium or High.".into()) } // i18n
        if r.wbs != 0 && p.idx(r.wbs).is_none() { return Err("There is no such WBS item in the plan.".into()) } // i18n
        if !r.filter.trim().is_empty() && crate::pack::filter_named(p, r.filter.trim()).is_none() { return Err(format!("There is no filter called {}.", r.filter.trim())) } // i18n
        (r.name, r.owner, r.filter, r.limit) = (r.name.trim().chars().take(120).collect(), r.owner.trim().chars().take(80).collect(), r.filter.trim().into(), r2(r.limit));
        if !mt.scoped { (r.wbs, r.filter) = (0, String::new()) }
        if r.id == 0 { next += 1; r.id = next }
        let k = r.id as usize;
        if (1..=METRICS.len()).contains(&k) {
            if METRICS[k - 1].key != r.metric { return Err("A built-in rule keeps its metric: add a rule of your own instead.".into()) } // i18n
            if r == builtin(k - 1) { continue }
        } else if r.id < OWN_RULES { return Err("There is no such rule.".into()) } // i18n
        v.push(r);
    }
    v.sort_by_key(|r| r.id);
    v.dedup_by_key(|r| r.id);
    p.issues.rules = v;
    Ok(())
}

/// Adds an issue by hand (id 0: Open, numbered IS-001… when no number, raised `on` unless given) or
/// edits one's title, subject, severity, owner and due date (its status, notes and measures stay).
pub fn put(p: &mut Project, x: Issue, on: Option<NaiveDate>) -> Result<u32, String> {
    let mut x = x;
    (x.title, x.number, x.owner) = (x.title.trim().chars().take(300).collect(), x.number.trim().chars().take(40).collect(), x.owner.trim().chars().take(80).collect());
    if x.title.is_empty() { return Err("An issue needs a title.".into()) } // i18n
    if x.severity.is_empty() { x.severity = "Medium".into() }
    if !SEVERITIES.contains(&x.severity.as_str()) { return Err("Severity is Low, Medium or High.".into()) } // i18n
    if let Some(u) = x.subject.strip_prefix("t:").and_then(|u| u.parse::<u32>().ok()) {
        let i = p.idx(u).ok_or("The task the issue is about is not in the plan.")?; // i18n
        if x.subject_name.is_empty() { x.subject_name = p.tasks[i].name.clone() }
    }
    let r = &mut p.issues;
    if x.id == 0 {
        if r.items.len() >= MAX_ISSUES { return Err("The issues register is full.".into()) } // i18n
        x.id = r.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        if x.number.is_empty() { x.number = next_number(r) }
        if r.items.iter().any(|i| i.number.eq_ignore_ascii_case(&x.number)) { return Err(format!("{} is already in the issues register.", x.number)) } // i18n
        let day = x.raised.or(on);
        (x.status, x.rule, x.key, x.value, x.limit, x.last, x.cleared, x.raised) = ("Open".into(), 0, String::new(), None, None, None, None, day);
        x.notes.retain(|n| !n.text.trim().is_empty());
        x.notes.truncate(1);
        for n in &mut x.notes { (n.kind, n.on) = (String::new(), n.on.or(day)) }
        let id = x.id;
        r.items.push(x);
        return Ok(id);
    }
    let k = r.items.iter().position(|i| i.id == x.id).ok_or("There is no such issue.")?; // i18n
    let i = &mut r.items[k];
    if i.status == "Closed" { return Err("A closed issue stays as it was closed: reopen it first.".into()) } // i18n
    if x.number.is_empty() { x.number = i.number.clone() }
    let num = x.number.clone();
    if r.items.iter().any(|i| i.id != x.id && i.number.eq_ignore_ascii_case(&num)) { return Err(format!("{num} is already in the issues register.")) } // i18n
    let i = &mut r.items[k];
    // A raised issue keeps what raised it; a manual one can be pointed at another subject.
    if i.rule == 0 { (i.subject, i.subject_name) = (x.subject, x.subject_name) }
    (i.number, i.title, i.severity, i.owner, i.due) = (x.number, x.title, x.severity, x.owner, x.due);
    Ok(i.id)
}

/// Moves an issue to a status (Open, In progress, Resolved, Closed), logged as a note with who and when.
pub fn status(p: &mut Project, id: u32, to: &str, by: &str, on: Option<NaiveDate>, note: &str) -> Result<(), String> {
    let to = STATUSES.iter().find(|s| s.eq_ignore_ascii_case(to.trim())).ok_or("An issue is Open, In progress, Resolved or Closed.")?; // i18n
    let i = p.issues.items.iter_mut().find(|i| i.id == id).ok_or("There is no such issue.")?; // i18n
    if i.status == *to { return Ok(()) }
    if i.notes.len() >= MAX_NOTES { return Err("This issue has too many notes.".into()) } // i18n
    let text = format!("{} → {to}{}", i.status, if note.trim().is_empty() { String::new() } else { format!(": {}", note.trim()) });
    i.status = to.to_string();
    i.notes.push(Note { on, by: by.trim().into(), text, kind: "status".into() });
    Ok(())
}

/// Adds a note (an action, a decision) to an issue.
pub fn note(p: &mut Project, id: u32, text: &str, by: &str, on: Option<NaiveDate>) -> Result<(), String> {
    let text: String = text.trim().chars().take(2000).collect();
    if text.is_empty() { return Err("A note needs some text.".into()) } // i18n
    let i = p.issues.items.iter_mut().find(|i| i.id == id).ok_or("There is no such issue.")?; // i18n
    if i.notes.len() >= MAX_NOTES { return Err("This issue has too many notes.".into()) } // i18n
    i.notes.push(Note { on, by: by.trim().into(), text, kind: String::new() });
    Ok(())
}

// ---------- what the window shows ----------

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct RuleRow {
    #[serde(flatten)]
    pub rule: Rule,
    pub title: String,
    pub about: String,
    pub unit: String,
    pub subject: String,
    pub scoped: bool,
    pub builtin: bool,
    /// Its breaches now (whether it is on or not), and why it could not be evaluated.
    pub breaches: usize,
    pub problem: String,
    pub wbs_name: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct IssueRow {
    #[serde(flatten)]
    pub issue: Issue,
    /// The rule's name ("" for an issue added by hand).
    pub rule_name: String,
    /// The value now while its rule still finds the breach.
    pub now: Option<f64>,
    pub breached: bool,
    /// The task to go to (0: none) and the kind of subject ("task", "account", "document", "order", "check", "plan").
    pub go: u32,
    pub kind: String,
    /// Open past its due date.
    pub overdue: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct View {
    pub day: Option<NaiveDate>,
    pub rules: Vec<RuleRow>,
    pub issues: Vec<IssueRow>,
    /// Issues per status (Open, In progress, Resolved, Closed) and open ones per severity (Low, Medium, High).
    pub counts: [usize; 4],
    pub open_by: [usize; 3],
    pub owners: Vec<String>,
    pub preview: Preview,
    pub metrics: Vec<Metric>,
    /// WBS items a rule can be narrowed to: summaries in the top three levels (uid, WBS, ID and name, level).
    pub wbs: Vec<(u32, String, String, u8)>,
}

/// The kind of a subject key.
pub fn kind(subject: &str) -> &'static str {
    match subject.split(':').next().unwrap_or("") { "t" => "task", "a" => "account", "d" => "document", "o" => "order", "c" => "check", "w" => "wbs", "plan" => "plan", _ => "" }
}

/// The task a subject leads to.
fn go(p: &Project, x: &Issue, b: Option<&Breach>) -> u32 {
    if let Some(b) = b { return b.uid }
    let n = x.subject.split(':').nth(1).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    match kind(&x.subject) {
        "task" | "account" | "wbs" => n,
        "document" => p.documents.docs.iter().find(|d| d.id == n).map_or(0, |d| d.task),
        "order" => p.procurement.items.iter().find(|d| d.id == n).map_or(0, |d| d.need.max(d.task)),
        _ => 0,
    }
}

/// The register and the rules with their breaches now, and what Check Now would do.
pub fn view(c: &Calc) -> View {
    let p = c.p;
    let rs = rules(p);
    let f = evaluate(c, &rs, true);
    let on: Vec<Breach> = f.breaches.iter().filter(|b| rs.iter().any(|r| r.id == b.rule && r.on)).cloned().collect();
    let preview = preview_of(c, &rs, &on, None);
    let by: HashMap<&str, &Breach> = on.iter().map(|b| (b.key.as_str(), b)).collect();
    let day = check_day(c, None);
    let mut v = View { day: Some(day), preview, metrics: METRICS.to_vec(), ..Default::default() };
    v.rules = rs.iter().map(|r| {
        let mt = metric(&r.metric);
        RuleRow { rule: r.clone(), title: rule_name(r), about: mt.map_or("", |m| m.about).into(), unit: mt.map_or("", |m| m.unit).into(), subject: mt.map_or("", |m| m.subject).into(), scoped: mt.is_some_and(|m| m.scoped),
            builtin: r.id < OWN_RULES, breaches: f.counts.get(&r.id).copied().unwrap_or(0), problem: f.problems.get(&r.id).cloned().unwrap_or_default(), wbs_name: if r.wbs == 0 { String::new() } else { crate::budget::line_name(p, r.wbs) } }
    }).collect();
    v.issues = p.issues.items.iter().map(|x| {
        let b = by.get(x.key.as_str()).copied().filter(|_| !x.key.is_empty());
        if let Some(k) = STATUSES.iter().position(|s| *s == x.status) { v.counts[k] += 1 }
        if x.open() { if let Some(k) = SEVERITIES.iter().position(|s| *s == x.severity) { v.open_by[k] += 1 } }
        IssueRow { issue: x.clone(), rule_name: rs.iter().find(|r| r.id == x.rule && x.rule != 0).map_or(String::new(), rule_name), now: b.map(|b| b.value), breached: b.is_some(), go: go(p, x, b), kind: kind(&x.subject).into(), overdue: x.open() && x.due.is_some_and(|d| d < day) }
    }).collect();
    let mut owners: Vec<String> = p.issues.items.iter().map(|x| x.owner.clone()).chain(rs.iter().map(|r| r.owner.clone())).filter(|o| !o.is_empty()).collect();
    owners.sort();
    owners.dedup();
    v.owners = owners;
    v.wbs = (0..p.tasks.len()).filter(|&i| c.s.summary[i] && p.tasks[i].level < 3).take(1000).map(|i| { let t = &p.tasks[i]; (t.uid, c.wbs[i].clone(), if t.code.is_empty() { t.name.clone() } else { format!("{} {}", t.code, t.name) }, t.level) }).collect();
    v
}

/// Issues raised, and cleared or closed, between two days (after `from`, up to `to`), for reports.
pub fn in_period(p: &Project, from: Option<NaiveDate>, to: NaiveDate) -> (Vec<&Issue>, Vec<&Issue>) {
    let inn = |d: Option<NaiveDate>| d.is_some_and(|d| d <= to && from.is_none_or(|f| d > f));
    let raised = p.issues.items.iter().filter(|x| inn(x.raised)).collect();
    let cleared = p.issues.items.iter().filter(|x| inn(x.cleared) || (x.status == "Closed" && x.notes.iter().rev().find(|n| n.kind == "status").is_some_and(|n| inn(n.on)))).collect();
    (raised, cleared)
}

/// The period a report covers: after the last closed period before the status date, up to it.
pub fn period(c: &Calc) -> (Option<NaiveDate>, NaiveDate) {
    let to = c.as_of();
    (c.p.snapshots.iter().filter_map(|s| s.date).filter(|d| *d < to).max(), to)
}

// ---------- out: sheets, CSV, the command line ----------

const HEAD: [&str; 16] = ["Issue", "Title", "Subject", "Rule", "Severity", "Owner", "Status", "Raised", "Due", "Value raised", "Limit", "Value now", "Unit", "Cleared by the plan", "Notes", "Last note"]; // i18n

pub fn sheets(v: &View) -> Vec<crate::io::book::Sheet> {
    use crate::io::book::{Cell as C, Sheet};
    let o = |x: Option<f64>| x.map_or(C::Empty, C::Num);
    let mut rows = vec![HEAD.iter().map(|h| C::from(*h)).collect::<Vec<_>>()];
    rows.extend(v.issues.iter().map(|r| { let x = &r.issue; vec![C::from(x.number.as_str()), C::from(x.title.as_str()), C::from(x.subject_name.as_str()), C::from(if x.rule == 0 { "Added by hand" } else { r.rule_name.as_str() }), C::from(x.severity.as_str()), C::from(x.owner.as_str()), C::from(x.status.as_str()), C::from(x.raised), C::from(x.due), o(x.value), o(x.limit), o(r.now.or(if r.breached { x.last } else { None })), C::from(x.unit.as_str()), C::from(x.cleared), C::Num(x.notes.len() as f64), C::from(x.notes.last().map_or("", |n| n.text.as_str()))] })); // i18n
    vec![Sheet { name: "Issues".into(), widths: vec![9.0, 44.0, 30.0, 24.0, 9.0, 16.0, 11.0, 11.0, 11.0, 12.0, 10.0, 12.0, 7.0, 12.0, 7.0, 40.0], rows }] // i18n
}

pub fn write(path: &std::path::Path, v: &View) -> Result<(), String> {
    use crate::io::book::Cell as C;
    let sh = sheets(v);
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
        let q = |s: &str| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
        let cell = |c: &C| match c { C::Empty => String::new(), C::Text(s) => q(s), C::Num(v) => v.to_string(), C::Date(d) => d.to_string() };
        return std::fs::write(path, sh[0].rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(",") + "\r\n").collect::<String>()).map_err(|e| e.to_string());
    }
    crate::io::book::write(path, &sh)
}

/// The register in words (the command line); with the preview of a check when given.
pub fn text(p: &Project, v: &View, pv: Option<&Preview>) -> String {
    let mut s = format!("Issues of {}: {} open, {} in progress, {} resolved, {} closed (open: {} high, {} medium, {} low)\n", p.name, v.counts[0], v.counts[1], v.counts[2], v.counts[3], v.open_by[2], v.open_by[1], v.open_by[0]);
    for r in &v.issues {
        let x = &r.issue;
        let now = r.now.map_or(if x.cleared.is_some() { "cleared".to_string() } else { String::new() }, |n| num(n, &x.unit));
        s += &format!("{:<8} {:<11} {:<7} {:<44} {:<14} {}\n", x.number, x.status, x.severity, x.title.chars().take(44).collect::<String>(), x.owner.chars().take(14).collect::<String>(), now);
    }
    let on: Vec<&RuleRow> = v.rules.iter().filter(|r| r.rule.on).collect();
    s += &format!("Rules on: {} ({} breaches now)\n", on.len(), on.iter().map(|r| r.breaches).sum::<usize>());
    if let Some(x) = pv {
        s += &format!("Check at {}: {} new, {} cleared, {} back, {} still breached\n", x.day.map_or(String::new(), |d| d.to_string()), x.new.len(), x.cleared.len(), x.back.len(), x.still);
        for b in &x.new { s += &format!("  new: {} ({} against {})\n", b.title, num(b.value, &b.unit), num(b.limit, &b.unit)) }
        for c in &x.cleared { s += &format!("  cleared: {} {}\n", c.1, c.2) }
        for c in &x.back { s += &format!("  back: {} {}\n", c.1, c.2) }
    }
    s
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::doc::{Doc, Op};
    const F: &str = "%Y-%m-%d";
    fn d(m: u32, dd: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, dd).unwrap() }
    fn uid(p: &Project, n: &str) -> u32 { p.tasks.iter().find(|t| t.name == n).unwrap().uid }

    /// Phase › Design 5d → Build 10d → Handover (milestone, deadline on its baseline date, protected),
    /// each task 1,000 of fixed cost, baselined; then Design takes 10 days and is half done at 13 Nov.
    fn plan() -> Doc {
        let mut p = Project::new("Issues test", d(11, 2));
        for (n, lv, days) in [("Phase", 0, 0), ("Design", 1, 5), ("Build", 1, 10), ("Handover", 1, 0)] {
            let mut t = p.new_task(n, lv, days * 480);
            if lv == 1 && days > 0 { t.fixed_cost = 1000.0 }
            p.tasks.push(t);
        }
        let ids: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
        p.tasks[2].preds = crate::parse::preds("2", &ids, 480).unwrap();
        p.tasks[3].preds = crate::parse::preds("3", &ids, 480).unwrap();
        let mut doc = Doc::new(p);
        doc.apply(Op::Baseline { uids: vec![], clear: false, n: 0 }, F).unwrap();
        let ho = uid(&doc.p, "Handover");
        let bl = crate::cal::date_of(doc.p.tasks[3].bls[&0].finish - 1);
        doc.apply(Op::Set { uid: ho, field: "deadline".into(), value: bl.to_string() }, F).unwrap();
        doc.apply(Op::Set { uid: ho, field: "protect".into(), value: "yes".into() }, F).unwrap();
        let de = uid(&doc.p, "Design");
        doc.apply(Op::Set { uid: de, field: "dur".into(), value: "10d".into() }, F).unwrap();
        doc.apply(Op::Set { uid: de, field: "pct".into(), value: "50".into() }, F).unwrap();
        doc.apply(Op::StatusDate { date: "2026-11-13".into() }, F).unwrap();
        doc
    }
    /// Only rule `id` on (with `op` and `limit`).
    fn only(id: u32, op: &str, limit: f64) -> Vec<Rule> {
        (0..METRICS.len()).map(|k| { let mut r = builtin(k); r.on = r.id == id; if r.on { (r.op, r.limit) = (op.into(), limit) } r }).collect()
    }
    fn found(p: &Project, id: u32, op: &str, limit: f64) -> Vec<Breach> { evaluate(&Calc::new(p, F, d(11, 13)), &only(id, op, limit), false).breaches }
    fn id_of(k: &str) -> u32 { METRICS.iter().position(|m| m.key == k).unwrap() as u32 + 1 }

    #[test]
    fn every_schedule_metric_finds_its_breaches() {
        let doc = plan();
        let p = &doc.p;
        let (de, bu, ho) = (uid(p, "Design"), uid(p, "Build"), uid(p, "Handover"));
        // Negative float: half of Design is left after the status date, so the protected deadline is 10 working days behind.
        let b = found(p, id_of("float"), "<", 0.0);
        assert_eq!(b.iter().map(|x| x.uid).collect::<Vec<_>>(), [de, bu, ho], "{b:?}");
        assert!(b.iter().all(|x| x.value == -10.0 && x.unit == "days" && x.key == format!("1:t:{}", x.uid)), "{b:?}");
        // Finish slip against the baseline (working days): 10 for each.
        assert_eq!(found(p, id_of("slip"), ">", 9.0).len(), 3);
        assert!(found(p, id_of("slip"), ">", 10.0).is_empty(), "10 is not over a limit of 10");
        // The protected date is passed by two weeks; the milestone slips two weeks against its baseline.
        let b = found(p, id_of("protected"), ">", 0.0);
        assert_eq!((b.len(), b[0].uid, b[0].value), (1, ho, 14.0));
        let b = found(p, id_of("milestone"), ">", 5.0);
        assert_eq!((b.len(), b[0].subject.clone(), b[0].value), (1, format!("t:{ho}"), 14.0));
        // SPI: 500 earned against 1,500 planned; CPI measured from the actual cost.
        let b = found(p, id_of("spi"), "<", 0.9);
        assert_eq!((b.len(), b[0].subject.as_str(), b[0].value), (1, "plan", 0.33));
        assert_eq!(found(p, id_of("cpi"), "<", 9.0).len(), 1);
        assert!(found(p, id_of("cpi"), "<", 0.0).is_empty());
        // No progress past its start: Build was to start on 9 Nov.
        let b = found(p, id_of("noprogress"), ">", 0.0);
        assert_eq!((b.len(), b[0].uid, b[0].value), (1, bu, 4.0));
        // Health: the score below 101 always; failing checks one by one, negative float among them.
        assert_eq!(found(p, id_of("health"), "<", 101.0).len(), 1);
        assert!(found(p, id_of("health"), "<", 0.0).is_empty());
        let b = found(p, id_of("check"), ">", 0.0);
        assert!(b.iter().any(|x| x.subject == "c:negative"), "{b:?}");
        // A scope narrows a rule: a WBS branch, a filter.
        let mut rs = only(id_of("float"), "<", 0.0);
        rs[0].filter = "Milestones".into();
        assert_eq!(evaluate(&Calc::new(p, F, d(11, 13)), &rs, false).breaches.len(), 1);
        rs[0].filter = "No such filter".into();
        let f = evaluate(&Calc::new(p, F, d(11, 13)), &rs, false);
        assert!(f.breaches.is_empty() && f.problems[&1].contains("No such filter"));
        let mut rs = only(id_of("spi"), "<", 0.9);
        rs[id_of("spi") as usize - 1].wbs = de;
        let b = evaluate(&Calc::new(p, F, d(11, 13)), &rs, false).breaches;
        assert_eq!((b[0].subject.clone(), b[0].value), (format!("w:{de}"), 0.5), "Design alone: 500 of 1,000");
    }

    #[test]
    fn every_register_metric_finds_its_breaches() {
        use crate::budget::{Account, Fund, Tranche};
        let mut doc = plan();
        let (ph, bu) = (uid(&doc.p, "Phase"), uid(&doc.p, "Build"));
        // Budget: 100 on the phase against a forecast of 2,000; funds of 10 against the spend.
        doc.apply(Op::BudgetSet { set: vec![Account { task: ph, original: 100.0, code: String::new() }], remove: vec![] }, F).unwrap();
        doc.apply(Op::Funding { funds: vec![Fund { id: 1, name: "Equity".into(), tranches: vec![Tranche { from: Some(d(11, 2)), amount: 10.0 }], note: String::new() }] }, F).unwrap();
        // A document whose first issue was due on 2 Nov, an order promised after the date it is needed.
        doc.apply(Op::Modules { on: vec!["documents".into(), "procurement".into(), "hse".into()] }, F).unwrap();
        let r = DocRegister { p_date: Some(d(11, 2)), docs: vec![VDoc { id: 1, number: "DOC-001".into(), title: "General arrangement".into(), class: 1, offset: Some(0.0), weight: 1.0, progress: true, task: bu, ..Default::default() }], ..Default::default() };
        doc.apply(Op::Documents { r: Box::new(r) }, F).unwrap();
        let r = ProcRegister { items: vec![PItem { id: 1, tag: "1.1".into(), name: "Pump".into(), value: 10.0, task: bu, required: Some(d(11, 20)), promised: Some(d(12, 1)), ..Default::default() }], ..Default::default() };
        doc.apply(Op::Procurement { r: Box::new(r) }, F).unwrap();
        let h = crate::hse::Hse { months: vec![crate::hse::HseMonth { month: "2026-11".into(), hours: Some(100_000.0), counts: [0, 1, 1, 0, 2, 5] }], base: 200_000, ..Default::default() };
        doc.apply(Op::Hse { h: Box::new(h) }, F).unwrap();
        let p = &doc.p;
        let b = found(p, id_of("eac"), ">", 0.0);
        assert_eq!((b.len(), b[0].subject.clone(), b[0].value, b[0].unit.as_str()), (1, format!("a:{ph}"), 1900.0, "money"), "{b:?}");
        let b = found(p, id_of("funding"), ">", 0.0);
        assert!(b.len() == 1 && b[0].subject == "plan" && b[0].value > 0.0 && b[0].name.starts_with("Funding, short from"), "{b:?}");
        let b = found(p, id_of("document"), ">", 0.0);
        assert_eq!((b.len(), b[0].subject.as_str(), b[0].uid, b[0].value), (1, "d:1", bu, 11.0), "{b:?}");
        let b = found(p, id_of("procurement"), ">", 0.0);
        assert_eq!((b.len(), b[0].subject.as_str(), b[0].value), (1, "o:1", 11.0), "{b:?}");
        let b = found(p, id_of("hse"), ">", 1.0);
        assert_eq!((b.len(), b[0].value), (1, 4.0), "2 recordables in 100,000 h, per 200,000 h");
        assert!(found(p, id_of("hse"), ">", 4.0).is_empty());
        // The default set: a few obvious rules on, the rest off.
        let rs = rules(p);
        let on: Vec<&str> = rs.iter().filter(|r| r.on).map(|r| r.metric.as_str()).collect();
        assert_eq!(on, ["float", "protected", "milestone", "spi", "eac", "funding"]);
    }

    #[test]
    fn a_check_raises_once_clears_and_reopens_the_same_issue() {
        let mut doc = plan();
        let ho = uid(&doc.p, "Handover");
        let steps = doc.undo_steps();
        // The default rules: negative float (3 tasks), the protected date, the milestone slip, SPI.
        let pv = preview(&Calc::new(&doc.p, F, d(11, 13)), None);
        assert_eq!((pv.new.len(), pv.cleared.len(), pv.day), (6, 0, Some(d(11, 13))), "{pv:?}");
        doc.apply(Op::IssueCheck { on: None }, F).unwrap();
        assert_eq!(doc.undo_steps(), steps + 1, "one Undo step");
        let it = &doc.p.issues.items;
        assert_eq!(it.iter().map(|x| x.number.as_str()).collect::<Vec<_>>(), ["IS-001", "IS-002", "IS-003", "IS-004", "IS-005", "IS-006"]);
        let prot = it.iter().find(|x| x.rule == id_of("protected")).unwrap().clone();
        assert_eq!((prot.status.as_str(), prot.severity.as_str(), prot.raised, prot.due, prot.value, prot.limit, prot.subject.clone()), ("Open", "High", Some(d(11, 13)), Some(d(11, 20)), Some(14.0), Some(0.0), format!("t:{ho}")));
        // Checking again changes nothing: the same keys, no new issues.
        let before = doc.p.issues.clone();
        let pv = preview(&Calc::new(&doc.p, F, d(11, 13)), None);
        assert_eq!((pv.new.len(), pv.cleared.len(), pv.back.len(), pv.still), (0, 0, 0, 6));
        doc.apply(Op::IssueCheck { on: None }, F).unwrap();
        assert_eq!(doc.p.issues, before, "no duplicates on a second check");
        // The plan recovers: Design took 5 days after all, done on 6 Nov, the status date. Every issue clears by itself.
        let (de, bu) = (uid(&doc.p, "Design"), uid(&doc.p, "Build"));
        doc.apply(Op::StatusDate { date: "2026-11-06".into() }, F).unwrap();
        doc.apply(Op::Set { uid: de, field: "dur".into(), value: "5d".into() }, F).unwrap();
        doc.apply(Op::Set { uid: de, field: "afinish".into(), value: "2026-11-06".into() }, F).unwrap();
        doc.apply(Op::IssueCheck { on: None }, F).unwrap();
        let cl: Vec<&Issue> = doc.p.issues.items.iter().filter(|x| x.cleared.is_some()).collect();
        assert!(cl.len() == 6 && cl.iter().all(|x| x.status == "Resolved" && x.cleared == Some(d(11, 6)) && x.notes.last().unwrap().text == "Cleared by the plan"), "{:?}", doc.p.issues.items);
        let id = prot.id;
        assert!(doc.p.issues.get(id).unwrap().cleared.is_some());
        // Closing stays a person's call; a cleared issue the plan breaches again comes back, with a note.
        doc.apply(Op::IssueStatus { id, status: "Closed".into(), by: "PM".into(), on: Some(d(11, 14)), note: "Recovered".into() }, F).unwrap();
        doc.apply(Op::Set { uid: bu, field: "dur".into(), value: "15d".into() }, F).unwrap();
        doc.apply(Op::IssueCheck { on: None }, F).unwrap();
        let x = doc.p.issues.get(id).unwrap();
        assert_eq!((x.status.as_str(), x.cleared, doc.p.issues.items.len()), ("Open", None, 6), "the same issue, reopened");
        assert!(x.notes.last().unwrap().text.starts_with("Breached again: 7 d (limit 0 d) (was Closed)"), "{:?}", x.notes);
        assert_eq!(x.notes.iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(), ["plan", "plan", "status", "plan"], "notes are only ever added");
        // A rule switched off leaves its issues as they are.
        let mut rs = rules(&doc.p);
        for r in rs.iter_mut() { r.on = false }
        doc.apply(Op::IssueRules { rules: rs }, F).unwrap();
        let before = doc.p.issues.items.clone();
        doc.apply(Op::IssueCheck { on: None }, F).unwrap();
        assert_eq!(doc.p.issues.items, before);
    }

    #[test]
    fn update_period_previews_and_checks_the_thresholds() {
        let mut doc = plan();
        let u = crate::period::PeriodUpdate { date: d(11, 20), future: "cap".into(), late: "leave".into(), close: Some("Week 47".into()), issues: true, ..Default::default() };
        let pv = crate::period::preview(&doc.p, &u, F).unwrap();
        assert_eq!((pv.issues.day, pv.issues.new.len()), (Some(d(11, 20)), 6), "{:?}", pv.issues);
        assert!(doc.p.issues.items.is_empty(), "a preview changes nothing");
        let steps = doc.undo_steps();
        doc.apply(Op::UpdatePeriod(u.clone()), F).unwrap();
        assert_eq!((doc.undo_steps(), doc.p.issues.items.len(), doc.p.issues.items[0].raised), (steps + 1, 6, Some(d(11, 20))), "raised at the new status date, in the same step");
        doc.undo();
        doc.apply(Op::UpdatePeriod(crate::period::PeriodUpdate { issues: false, ..u }), F).unwrap();
        assert!(doc.p.issues.items.is_empty(), "only when asked");
    }

    #[test]
    fn manual_issues_status_and_notes_never_rewrite_history() {
        let mut doc = plan();
        let bu = uid(&doc.p, "Build");
        let x = Issue { title: "Crane access not agreed".into(), subject: format!("t:{bu}"), severity: "High".into(), owner: "Site manager".into(), due: Some(d(11, 27)), notes: vec![Note { text: "Raised at the site meeting".into(), ..Default::default() }], status: "Closed".into(), rule: 3, ..Default::default() };
        let steps = doc.undo_steps();
        doc.apply(Op::IssuePut { issue: x, on: Some(d(11, 13)) }, F).unwrap();
        assert_eq!(doc.undo_steps(), steps + 1);
        let i = doc.p.issues.items[0].clone();
        assert_eq!((i.number.as_str(), i.status.as_str(), i.rule, i.raised, i.subject_name.as_str(), i.notes[0].on), ("IS-001", "Open", 0, Some(d(11, 13)), "Build", Some(d(11, 13))), "a new issue is Open and by hand");
        // Edits change the title, severity, owner and due date only.
        let mut e = i.clone();
        (e.title, e.severity, e.status, e.notes) = ("Crane access".into(), "Medium".into(), "Resolved".into(), vec![]);
        doc.apply(Op::IssuePut { issue: e, on: None }, F).unwrap();
        let i = &doc.p.issues.items[0];
        assert_eq!((i.title.as_str(), i.severity.as_str(), i.status.as_str(), i.notes.len()), ("Crane access", "Medium", "Open", 1));
        doc.apply(Op::IssueNote { id: i.id, text: "Asked the client".into(), by: "PM".into(), on: Some(d(11, 14)) }, F).unwrap();
        doc.apply(Op::IssueStatus { id: 1, status: "in progress".into(), by: "PM".into(), on: Some(d(11, 15)), note: String::new() }, F).unwrap();
        doc.apply(Op::IssueStatus { id: 1, status: "Closed".into(), by: "PM".into(), on: Some(d(11, 16)), note: "Agreed".into() }, F).unwrap();
        let i = doc.p.issues.items[0].clone();
        assert_eq!(i.notes.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["Raised at the site meeting", "Asked the client", "Open → In progress", "In progress → Closed: Agreed"]);
        // A closed issue is not edited; reopening is a step of its own, logged.
        let mut e = i.clone();
        e.title = "Changed".into();
        assert!(doc.apply(Op::IssuePut { issue: e, on: None }, F).is_err());
        assert!(doc.apply(Op::IssueStatus { id: 1, status: "Done".into(), by: String::new(), on: None, note: String::new() }, F).is_err());
        assert!(doc.apply(Op::IssueNote { id: 9, text: "x".into(), by: String::new(), on: None }, F).is_err());
        assert!(doc.apply(Op::IssuePut { issue: Issue { title: "Dup".into(), number: "is-001".into(), ..Default::default() }, on: None }, F).is_err(), "numbers are unique");
        // A check never touches an issue added by hand; Undo takes back one step.
        doc.apply(Op::IssueCheck { on: None }, F).unwrap();
        assert_eq!(doc.p.issues.items[0], i);
        doc.undo();
        doc.undo();
        assert_eq!(doc.p.issues.items[0].status, "In progress");
    }

    #[test]
    fn rules_keep_only_what_differs_and_own_rules_get_their_ids() {
        let mut doc = plan();
        let mut rs = rules(&doc.p);
        assert_eq!(rs.len(), METRICS.len());
        (rs[1].on, rs[1].limit) = (true, 5.0);
        rs.push(Rule { metric: "float".into(), name: "Near-critical".into(), op: "<".into(), limit: 10.0, severity: "Low".into(), on: true, ..Default::default() });
        doc.apply(Op::IssueRules { rules: rs.clone() }, F).unwrap();
        assert_eq!(doc.p.issues.rules.iter().map(|r| r.id).collect::<Vec<_>>(), [2, OWN_RULES], "only the changed built-in rule is stored");
        assert_eq!(rules(&doc.p).len(), METRICS.len() + 1);
        let mut bad = rs.clone();
        bad[0].metric = "spi".into();
        assert!(doc.apply(Op::IssueRules { rules: bad }, F).is_err(), "a built-in rule keeps its metric");
        let mut bad = rs.clone();
        bad[0].severity = "Huge".into();
        assert!(doc.apply(Op::IssueRules { rules: bad }, F).is_err());
        // The view counts each rule's breaches now, on or off, and previews the check.
        let v = view(&Calc::new(&doc.p, F, d(11, 13)));
        let near = v.rules.iter().find(|r| r.rule.id == OWN_RULES).unwrap();
        assert_eq!((near.breaches, near.title.as_str(), near.builtin), (3, "Near-critical", false));
        assert!(v.rules.iter().find(|r| r.rule.metric == "noprogress").unwrap().breaches == 1, "off, still counted");
        assert_eq!(v.preview.new.len(), 6 + 3 + 3, "the defaults, slip (on now) and near-critical");
    }

    #[test]
    fn the_register_goes_out_as_a_sheet_and_comes_back() {
        let mut doc = plan();
        doc.apply(Op::IssueCheck { on: None }, F).unwrap();
        let v = view(&Calc::new(&doc.p, F, d(11, 13)));
        let dir = std::env::temp_dir().join(format!("datum-issues-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["xlsx", "csv"] {
            let f = dir.join(format!("issues.{ext}"));
            write(&f, &v).unwrap();
            let (_, rows) = crate::io::table::read_sheet(&f, None).unwrap();
            assert_eq!(rows[0], HEAD.iter().map(|h| h.to_string()).collect::<Vec<_>>(), "{ext}");
            assert_eq!(rows.len(), v.issues.len() + 1);
            for (r, x) in rows[1..].iter().zip(&v.issues) {
                assert_eq!((r[0].as_str(), r[1].as_str(), r[4].as_str(), r[6].as_str()), (x.issue.number.as_str(), x.issue.title.as_str(), x.issue.severity.as_str(), x.issue.status.as_str()), "{ext}");
                assert_eq!(r[9].parse::<f64>().ok(), x.issue.value, "{ext}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        let t = text(&doc.p, &v, Some(&v.preview));
        assert!(t.contains("6 open") && t.contains("IS-006") && t.contains("Check at 2026-11-13: 0 new"), "{t}");
    }

    #[test]
    fn assistants_and_report_packs_see_the_register_but_never_close_an_issue() {
        let mut doc = plan();
        let today = d(11, 13);
        let pv = crate::assist::call(&mut doc, F, today, "check_thresholds", &serde_json::json!({})).unwrap();
        assert_eq!((pv["new"].as_array().unwrap().len(), doc.p.issues.items.len()), (6, 0), "a preview only");
        let x = crate::assist::call(&mut doc, F, today, "add_issue", &serde_json::json!({ "title": "Late permit", "severity": "High", "note": "From the client" })).unwrap();
        assert_eq!((x["number"].as_str(), x["status"].as_str()), (Some("IS-001"), Some("Open")));
        crate::assist::call(&mut doc, F, today, "add_issue_note", &serde_json::json!({ "issue": "IS-001", "text": "Chased" })).unwrap();
        assert_eq!(doc.p.issues.items[0].notes.len(), 2);
        let op = serde_json::json!({ "operation": { "IssueStatus": { "id": 1, "status": "Closed" } } });
        assert!(crate::assist::call(&mut doc, F, today, "apply_operation", &op).is_err_and(|e| e.contains("Closing an issue is for the user")));
        let op = serde_json::json!({ "operation": { "IssueStatus": { "id": 1, "status": "In progress" } } });
        crate::assist::call(&mut doc, F, today, "apply_operation", &op).unwrap();
        doc.apply(Op::IssueCheck { on: None }, F).unwrap();
        let l = crate::assist::call(&mut doc, F, today, "list_issues", &serde_json::json!({ "severity": "High" })).unwrap();
        assert!(l["issues"].as_array().unwrap().iter().all(|x| x["severity"] == "High") && l["counts"]["open"] == 6, "{l}");
        // Report packs: the open issues, and what this period raised and cleared.
        let c = Calc::new(&doc.p, F, today);
        let mut notes = vec![];
        for kind in ["issues", "issuesperiod"] {
            let s = crate::pack::item(&c, "", &crate::pack::Item { kind: kind.into(), ..Default::default() }, 0, &mut notes, &mut None);
            let crate::pack::Block::Table(t) = &s[0].blocks[0] else { panic!("{kind}: a table") };
            assert_eq!(t.rows.len(), 7, "{kind}");
            assert!(s[0].sub.contains(if kind == "issues" { "7 open" } else { "7 raised" }), "{}", s[0].sub);
        }
    }
}
