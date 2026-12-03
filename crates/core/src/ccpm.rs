//! Critical chain (CCPM). Each task has a safe duration (with the usual padding) and a focused one
//! (no padding, about even odds). Turned on, the plan runs on the focused durations, people are
//! levelled, and the critical chain is found: the longest chain of tasks counting both the links
//! and who waits for whom. The safety taken out of the tasks is pooled into buffers, real tasks of
//! the plan: a project buffer after the chain, a phase buffer after every other chain that ends on
//! its own (a phase held by a date), a feeding buffer where another chain joins one, and, if asked,
//! a milestone buffer before each milestone on a chain and a resource buffer (an alert) before a
//! person joins one. Feeding chains start as late as their buffers allow.
//! Buffer status measures how much of each buffer the work has used against how far its chain is,
//! for the fever chart. Turned off, the buffers go and every task gets its safe duration back.
use crate::cal::date_of;
use crate::model::{Constraint, Link, LinkType, Project, ResKind};
use crate::sched::{schedule, Sched};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// How a buffer is sized from the safety its chain gave up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BufMethod {
    /// Half of the safety removed (cut and paste).
    #[default]
    Half,
    /// Square root of the sum of the squares of the safety removed (for long chains).
    Ssq,
    /// A fixed share (`pct`) of the chain's focused length.
    Pct,
    /// The project buffer from the risk analysis: the finish at the chosen confidence less the
    /// focused finish (other buffers by the root of the sum of squares).
    Risk,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BufKind { #[default] Project, Feeding, Milestone, Phase, Resource }

impl BufKind {
    pub fn label(self) -> &'static str { match self { BufKind::Project => "Project", BufKind::Feeding => "Feeding", BufKind::Milestone => "Milestone", BufKind::Phase => "Phase", BufKind::Resource => "Resource" } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ccpm {
    pub on: bool,
    /// Focused duration as a share of the safe one, for tasks with no focused duration typed.
    pub share: f64,
    pub method: BufMethod,
    /// Feeding buffers where other chains join the critical chain.
    pub feeding: bool,
    /// Level people when turning on (critical chain counts who waits for whom).
    pub level: bool,
    /// The levelling delays were added by critical chain (cleared when it is turned off).
    pub leveled: bool,
    /// The critical chain, in order (unique IDs).
    pub chain: Vec<u32>,
    /// The end of the chain on focused durations (the aggressive date) and of the project buffer
    /// (the date to promise), when the buffers were made.
    pub focused_finish: Option<NaiveDate>,
    pub committed: Option<NaiveDate>,
    /// Method Pct: the buffer as a share of its chain's focused length.
    pub pct: f64,
    /// The smallest buffer, in working days (0: none).
    pub min_days: f64,
    /// Method Risk: the confidence of the date to promise (50, 80 or 90 %).
    pub conf: u8,
    /// A milestone buffer before each milestone on a chain (a phase gate).
    pub milestones: bool,
    /// Feeding chains as late as their buffers allow.
    pub late: bool,
    /// Resource buffers: an alert milestone `res_days` working days before a person joins a chain.
    pub resource: bool,
    pub res_days: f64,
    /// The other chains that end on their own (each with a phase buffer), in order (unique IDs).
    pub others: Vec<Vec<u32>>,
    /// Tasks critical chain set as late as possible (as soon as possible again when it is rebuilt or turned off).
    pub alap: Vec<u32>,
    /// What the last build found: chain ends left without a buffer, buffers that run past a later phase's start.
    pub warnings: Vec<String>,
}

impl Default for Ccpm {
    fn default() -> Self {
        Ccpm { on: false, share: 0.5, method: BufMethod::Half, feeding: true, level: true, leveled: false, chain: vec![], focused_finish: None, committed: None,
            pct: 0.5, min_days: 0.0, conf: 80, milestones: false, late: true, resource: false, res_days: 5.0, others: vec![], alap: vec![], warnings: vec![] }
    }
}

impl Ccpm {
    /// Whether a task is on the critical chain or on another chain with a buffer of its own.
    pub fn on_chain(&self, uid: u32) -> bool { self.on && (self.chain.contains(&uid) || self.others.iter().any(|c| c.contains(&uid))) }
}

/// One reading of a buffer: how much of its chain is done and how much of the buffer is used (0–1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BufPoint { pub date: NaiveDate, pub complete: f64, pub used: f64 }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Buffer {
    pub kind: BufKind,
    /// Size in working minutes.
    pub size: i64,
    /// The tasks of the chain it protects (unique IDs).
    pub chain: Vec<u32>,
    /// A feeding buffer: the chain task it protects; a milestone buffer: its milestone; a resource
    /// buffer: the task the person joins.
    #[serde(skip_serializing_if = "crate::model::is_zero_u32")]
    pub feeds: u32,
    /// Where its chain ended when the buffer was made (minutes since 1970): the chain is late by
    /// what its end has moved since.
    pub planned: i64,
    /// Working minutes used at the last buffer status.
    pub used: i64,
    pub history: Vec<BufPoint>,
}

/// The fever chart's zones: green below a line from 15 % used at the start to 75 % at the end of the
/// chain, red above one from 30 % to 90 %, yellow between.
pub fn zone(complete: f64, used: f64) -> &'static str {
    let c = complete.clamp(0.0, 1.0);
    if used > 0.30 + 0.60 * c { "red" } else if used > 0.15 + 0.60 * c { "yellow" } else { "green" }
}

fn leaves(p: &Project, s: &Sched) -> Vec<usize> {
    (0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i] && !s.loe[i] && p.tasks[i].buffer.is_none()).collect()
}

fn people(p: &Project, i: usize) -> HashSet<usize> {
    p.tasks[i].res.iter().filter(|x| x.units > 0.0).filter_map(|x| p.res_idx(x.res)).filter(|&k| p.resources[k].kind == ResKind::Work).collect()
}

fn shares_work_resource(p: &Project, a: usize, b: usize) -> bool {
    let wa = people(p, a);
    !wa.is_empty() && people(p, b).iter().any(|k| wa.contains(k))
}

/// The task that holds `cur` back: a driving link, else a task of the same person that ends just
/// before it starts (the person is busy until then).
fn driver(p: &Project, s: &Sched, cur: usize, cand: &[usize], skip: &HashSet<usize>) -> Option<usize> {
    let ok = |j: usize| cand.contains(&j) && !skip.contains(&j);
    let logic = s.edges.iter().enumerate().filter(|(k, e)| e.s == cur && s.drive[*k] && ok(e.p)).map(|(_, e)| e.p).max_by_key(|&j| (s.ef[j], j));
    if logic.is_some() { return logic }
    let c = &s.cals[s.ci[cur]];
    cand.iter().copied().filter(|&j| ok(j) && j != cur && s.ef[j] <= s.es[cur] && c.next_start(s.ef[j]) >= s.es[cur] && shares_work_resource(p, j, cur)).max_by_key(|&j| (s.ef[j], j))
}

/// The chain that ends with `end`: back through what holds each task back, leaving out `skip`.
fn walk(p: &Project, s: &Sched, end: usize, cand: &[usize], skip: &HashSet<usize>) -> Vec<usize> {
    let mut seen = skip.clone();
    seen.insert(end);
    let mut chain = vec![end];
    while let Some(j) = driver(p, s, *chain.last().unwrap(), cand, &seen) {
        seen.insert(j);
        chain.push(j);
    }
    chain.reverse();
    chain
}

/// Where chains end: tasks nothing else waits for, the one that ends last first.
fn ends(s: &Sched, cand: &[usize]) -> Vec<usize> {
    let all: HashSet<usize> = cand.iter().copied().collect();
    let held: HashSet<usize> = s.edges.iter().filter(|e| all.contains(&e.p) && all.contains(&e.s)).map(|e| e.p).collect();
    let mut v: Vec<usize> = cand.iter().copied().filter(|i| !held.contains(i)).collect();
    v.sort_by_key(|&i| (std::cmp::Reverse(s.ef[i]), std::cmp::Reverse(i)));
    v
}

/// The critical chain: back from the task that ends last, through what holds each task back.
pub fn find_chain(p: &Project, s: &Sched) -> Vec<usize> {
    let cand = leaves(p, s);
    ends(s, &cand).first().map_or(vec![], |&e| walk(p, s, e, &cand, &HashSet::new()))
}

/// The safety a set of tasks gave up, pooled by the method and rounded up to whole days, and at
/// least the smallest buffer (none when there is nothing to pool).
pub fn size(p: &Project, tasks: &[usize], c: &Ccpm) -> i64 {
    let gaps: Vec<f64> = tasks.iter().map(|&i| (p.tasks[i].safe - p.tasks[i].dur).max(0) as f64).collect();
    let raw = match c.method {
        BufMethod::Half => gaps.iter().sum::<f64>() * 0.5,
        BufMethod::Ssq | BufMethod::Risk => gaps.iter().map(|g| g * g).sum::<f64>().sqrt(),
        BufMethod::Pct => tasks.iter().map(|&i| p.tasks[i].dur as f64).sum::<f64>() * c.pct,
    };
    if raw <= 0.0 { return 0 }
    let day = p.day_min.max(1) as f64;
    ((raw.max(c.min_days * day) / day - 1e-9).ceil() * day) as i64
}

fn remove_buffers(p: &mut Project) {
    let gone: HashSet<u32> = p.tasks.iter().filter(|t| t.buffer.is_some()).map(|t| t.uid).collect();
    if gone.is_empty() { return }
    p.tasks.retain(|t| !gone.contains(&t.uid));
    for t in &mut p.tasks { t.preds.retain(|l| !gone.contains(&l.pred)) }
}

/// Feeding-chain tasks critical chain set as late as possible go back to as soon as possible.
fn free_late(p: &mut Project, alap: &[u32]) {
    for u in alap {
        if let Some(i) = p.idx(*u) { if p.tasks[i].constraint == Constraint::ALAP { p.tasks[i].constraint = Constraint::ASAP } }
    }
}

fn fs(pred: u32) -> Link { Link { pred, kind: LinkType::FS, lag: 0, pct: false, elapsed: false } }

/// A buffer task (its name and note) after `after`, protecting `chain`.
fn buffer(p: &mut Project, kind: BufKind, (name, notes): (&str, String), size: i64, after: usize, chain: &[usize], feeds: Option<usize>) -> crate::model::Task {
    let mut t = p.new_task(name, 0, size);
    t.manual = false;
    t.preds = vec![fs(p.tasks[after].uid)];
    t.buffer = Some(Buffer { kind, size, chain: chain.iter().map(|&x| p.tasks[x].uid).collect(), feeds: feeds.map_or(0, |k| p.tasks[k].uid), ..Default::default() });
    t.notes = notes;
    t
}

/// Turns critical chain on (or rebuilds its buffers): focused durations, levelling, the chains, the buffers.
/// `reset` recalculates every focused duration from the share; otherwise typed ones are kept.
pub fn turn_on(p: &mut Project, set: Ccpm, reset: bool) -> Result<(), String> {
    let old = p.ccpm.clone().unwrap_or_default();
    let mut c = Ccpm {
        on: true, share: set.share.clamp(0.05, 1.0), pct: set.pct.clamp(0.05, 2.0), min_days: set.min_days.max(0.0), res_days: set.res_days.max(0.0),
        conf: if matches!(set.conf, 50 | 80 | 90) { set.conf } else { 80 }, chain: vec![], others: vec![], alap: vec![], warnings: vec![],
        focused_finish: None, committed: None, leveled: old.leveled, ..set
    };
    remove_buffers(p);
    free_late(p, &old.alap);
    if c.leveled { crate::level::clear(p, &[]); c.leveled = false }
    let s = schedule(p)?;
    let n = p.tasks.len();
    for i in 0..n {
        let t = &mut p.tasks[i];
        if s.summary[i] || s.loe[i] || t.pct >= 100 || (t.dur == 0 && t.safe == 0) || t.elapsed { continue }
        if t.safe == 0 { t.safe = t.dur }
        if reset || t.focused == 0 || t.focused > t.safe {
            let f = (t.safe as f64 * c.share / 60.0).round() as i64 * 60;
            t.focused = f.clamp(60.min(t.safe), t.safe);
        }
        t.dur = t.focused;
    }
    if c.level { crate::level::level(p, &[])?; c.leveled = true }
    let s = schedule(p)?;
    let cand = leaves(p, &s);
    // Every chain end gets a chain: the one that ends last is the critical chain, each other one
    // (a phase held by a date, or work nothing else waits for) gets a buffer of its own.
    let mut on_chain = HashSet::new();
    let mut chains: Vec<Vec<usize>> = vec![];
    for e in ends(&s, &cand) {
        if on_chain.contains(&e) { continue }
        let ch = walk(p, &s, e, &cand, &on_chain);
        on_chain.extend(ch.iter().copied());
        chains.push(ch);
    }
    if chains.is_empty() { return Err("Critical chain needs at least one task.".into()) }
    let ms = |p: &Project, i: usize| p.tasks[i].dur == 0;
    let name = |p: &Project, i: usize| p.tasks[i].name.clone();
    let mut warn = vec![];
    // Buffers to add, each with the task it holds back (a link from the buffer), if any.
    let mut add: Vec<(crate::model::Task, Option<usize>)> = vec![];
    let mut kept: Vec<usize> = vec![];
    // The task each chain-end buffer follows and the buffers on the critical chain before its end.
    let (mut ends_at, mut main_ms) = (vec![], 0i64);
    for (ci, ch) in chains.iter().enumerate() {
        let (main, end, len) = (ci == 0, *ch.last().unwrap(), ch.len());
        if len == 1 && ms(p, end) {
            if !main || p.tasks[end].preds.is_empty() { warn.push(format!("{}: a milestone with no predecessors, so there is nothing to protect.", name(p, end))) }
            if !main { continue }
        }
        let mut from = 0;
        if c.milestones {
            for q in 1..len.saturating_sub(1) {
                let m = ch[q];
                if !ms(p, m) { continue }
                let seg = &ch[from..q];
                from = q + 1;
                let sz = size(p, seg, &c);
                if sz == 0 { continue }
                if main { main_ms += sz }
                let t = buffer(p, BufKind::Milestone, (&format!("Milestone Buffer – {}", name(p, m)), format!("Milestone buffer: the safety of the chain up to {} pooled before it, so its date holds.", name(p, m))), sz, ch[q - 1], seg, Some(m));
                add.push((t, Some(m)));
            }
        }
        // A chain that ends with a milestone gets its buffer before it (the milestone shows the date to promise).
        let gate = len > 1 && ms(p, end);
        let seg = &ch[from.min(len - 1)..if gate { len - 1 } else { len }];
        let after = if gate { ch[len - 2] } else { end };
        let sz = size(p, seg, &c);
        if main {
            let t = buffer(p, BufKind::Project, ("Project Buffer", "Project buffer: the safety taken out of the critical chain, pooled at its end. Its end is the date to promise.".into()), sz, after, seg, gate.then_some(end));
            add.push((t, gate.then_some(end)));
        } else if sz == 0 {
            warn.push(format!("{}: its chain has no safety to pool (focused = safe), so it has no buffer.", name(p, end)));
            continue;
        } else {
            let t = buffer(p, BufKind::Phase, (&format!("Phase Buffer – {}", name(p, end)), format!("Phase buffer: the chain ending with {} ends on its own; its safety is pooled here.", name(p, end))), sz, after, seg, gate.then_some(end));
            add.push((t, gate.then_some(end)));
        }
        ends_at.push((ci, add.len() - 1, after));
        kept.push(ci);
    }
    // Feeding buffers where another chain joins a chain; feeding chains start as late as they can.
    let mut late: Vec<usize> = vec![];
    if c.feeding {
        for &ci in &kept {
            for &k in &chains[ci] {
                let mut feeders: Vec<usize> = s.edges.iter().filter(|e| e.s == k && cand.contains(&e.p) && !on_chain.contains(&e.p)).map(|e| e.p).collect::<HashSet<_>>().into_iter().collect();
                feeders.sort();
                for j in feeders {
                    let path = walk(p, &s, j, &cand, &on_chain);
                    let sz = size(p, &path, &c);
                    if sz == 0 { continue }
                    let mut t = buffer(p, BufKind::Feeding, (&format!("Feeding Buffer – {}", name(p, k)), format!("Feeding buffer: protects {} from the chain ending with {}.", name(p, k), name(p, j))), sz, j, &path, Some(k));
                    if c.late { t.constraint = Constraint::ALAP; late.extend(path.iter().copied()) }
                    add.push((t, Some(k)));
                }
            }
        }
    }
    // Resource buffers: an alert before each person joins a chain (they finish other work first).
    if c.resource && c.res_days > 0.0 {
        let lead = (c.res_days * p.day_min as f64).round() as i64;
        for &ci in &kept {
            let ch = &chains[ci];
            for q in 1..ch.len() {
                let (k, prev) = (ch[q], people(p, ch[q - 1]));
                let mut who: Vec<usize> = people(p, k).into_iter().filter(|r| !prev.contains(r)).collect();
                if who.is_empty() || ms(p, k) { continue }
                who.sort();
                let names = who.iter().map(|&r| p.resources[r].name.clone()).collect::<Vec<_>>().join(", ");
                let mut t = p.new_task(&format!("Resource Buffer – {names} for {}", name(p, k)), 0, 0);
                t.manual = false;
                t.preds = vec![Link { pred: p.tasks[k].uid, kind: LinkType::SS, lag: -lead, pct: false, elapsed: false }];
                t.buffer = Some(Buffer { kind: BufKind::Resource, size: lead, chain: vec![p.tasks[k].uid], feeds: p.tasks[k].uid, ..Default::default() });
                t.notes = format!("Resource buffer: tell {names} that {} needs them from its start; this alert comes {} working days before.", name(p, k), c.res_days);
                add.push((t, None));
            }
        }
    }
    let first = p.tasks.len();
    for (t, into) in add {
        if let Some(k) = into { let u = t.uid; p.tasks[k].preds.push(fs(u)) }
        p.tasks.push(t);
    }
    // Feeding chains as late as possible, unless that puts a person on two tasks at once.
    let s0 = schedule(p)?;
    late.sort();
    late.dedup();
    late.retain(|&i| { let t = &p.tasks[i]; t.constraint == Constraint::ASAP && !t.manual && t.act_start.is_none() && t.pct == 0 });
    let who: Vec<HashSet<usize>> = (0..p.tasks.len()).map(|i| people(p, i)).collect();
    let clash = |s: &Sched, i: usize, j: usize| s.es[i] < s.ef[j] && s.es[j] < s.ef[i];
    for &i in &late { p.tasks[i].constraint = Constraint::ALAP }
    let mut s = schedule(p)?;
    for _ in 0..5 {
        let back: Vec<usize> = late.iter().copied().filter(|&i| p.tasks[i].constraint == Constraint::ALAP && !who[i].is_empty()
            && (0..first).any(|j| j != i && !s.summary[j] && who[j].iter().any(|r| who[i].contains(r)) && clash(&s, i, j) && !clash(&s0, i, j))).collect();
        if back.is_empty() { break }
        for i in back { p.tasks[i].constraint = Constraint::ASAP }
        s = schedule(p)?;
    }
    c.alap = late.iter().filter(|&&i| p.tasks[i].constraint == Constraint::ALAP).map(|&i| p.tasks[i].uid).collect();
    let pbi = first + ends_at[0].1;
    let (_, _, last) = ends_at[0];
    // Risk sizing: the project buffer is what the chain needs to finish at the chosen confidence.
    if c.method == BufMethod::Risk {
        p.ccpm = Some(c.clone());
        let r = crate::risk::simulate(p, &crate::risk::SimOpts { iterations: 1000, ..Default::default() })?;
        let at = match c.conf { 50 => r.p50, 90 => r.p90, _ => r.p80 };
        let cal = &s.cals[s.ci[pbi]];
        let need = if at > s.ef[last] { cal.between(s.ef[last], at) - main_ms } else { 0 };
        let day = p.day_min.max(1);
        let sz = (((need.max(0) as f64).max(c.min_days * day as f64) / day as f64 - 1e-9).ceil() as i64).max(0) * day;
        p.tasks[pbi].dur = sz;
        p.tasks[pbi].buffer.as_mut().unwrap().size = sz;
        s = schedule(p)?;
    }
    for i in first..p.tasks.len() {
        let end = p.tasks[i].preds.first().and_then(|l| p.idx(l.pred)).map_or(s.es[i], |j| s.ef[j]);
        if let Some(b) = p.tasks[i].buffer.as_mut() { b.planned = end; b.used = 0 }
    }
    // A phase buffer that runs past the start of the next phase held by a date.
    let heads: Vec<(usize, usize)> = kept.iter().map(|&ci| (ci, chains[ci][0])).filter(|&(_, h)| matches!(p.tasks[h].constraint, Constraint::SNET | Constraint::MSO)).collect();
    for &(ci, bi, after) in &ends_at {
        let b = first + bi;
        if let Some(&(_, h)) = heads.iter().filter(|&&(cj, h)| cj != ci && s.es[h] >= s.ef[after]).min_by_key(|&&(_, h)| s.es[h]) {
            if s.ef[b] > s.es[h] {
                warn.push(format!("{} runs to {}, past the start of {} ({}), which is held by a date: start that phase later or accept the overlap.", p.tasks[b].name, date_of(s.ef[b] - 1), p.tasks[h].name, date_of(s.es[h])));
            }
        }
    }
    c.chain = chains[0].iter().map(|&x| p.tasks[x].uid).collect();
    c.others = kept.iter().filter(|&&ci| ci > 0).map(|&ci| chains[ci].iter().map(|&x| p.tasks[x].uid).collect()).collect();
    c.focused_finish = Some(date_of(s.ef[last] - 1));
    c.committed = Some(date_of(s.ef[pbi] - 1));
    c.warnings = warn;
    p.ccpm = Some(c);
    Ok(())
}

/// Turns critical chain off: the buffers go, every task gets its safe duration back (its focused one
/// is kept for next time), and the levelling and late starts critical chain added are cleared.
pub fn turn_off(p: &mut Project) {
    remove_buffers(p);
    let (on, leveled, alap) = p.ccpm.as_ref().map_or((false, false, vec![]), |c| (c.on, c.leveled, c.alap.clone()));
    free_late(p, &alap);
    for t in p.tasks.iter_mut().filter(|t| t.safe > 0) {
        if on && t.pct < 100 { t.focused = t.dur }
        t.dur = t.safe;
    }
    if leveled { crate::level::clear(p, &[]) }
    if let Some(c) = p.ccpm.as_mut() { c.on = false; c.leveled = false; c.chain.clear(); c.others.clear(); c.alap.clear(); c.warnings.clear() }
}

/// Buffer status on `date`: each buffer gives up what its chain has used, so the dates it protects
/// hold until it runs out, and the reading is kept for the fever chart.
pub fn status(p: &mut Project, date: NaiveDate) -> Result<usize, String> {
    if !p.ccpm.as_ref().is_some_and(|c| c.on) { return Err("Turn critical chain on first (Project › Critical Chain).".into()) }
    let s = schedule(p)?;
    let mut n = 0;
    for i in 0..p.tasks.len() {
        let Some(b) = p.tasks[i].buffer.clone() else { continue };
        if b.kind == BufKind::Resource { continue }
        let cal = &s.cals[s.ci[i]];
        // How far the chain's end has moved past where it was planned.
        let end = p.tasks[i].preds.first().and_then(|l| p.idx(l.pred)).map_or(s.es[i], |j| s.ef[j]);
        let used = if end > b.planned { cal.between(b.planned, end) } else { 0 };
        let (mut done, mut all) = (0.0, 0.0);
        for u in &b.chain {
            if let Some(k) = p.idx(*u) { let d = p.tasks[k].dur.max(1) as f64; all += d; done += d * p.tasks[k].pct as f64 / 100.0 }
        }
        let complete = if all > 0.0 { done / all } else { 0.0 };
        let share = if b.size > 0 { used as f64 / b.size as f64 } else { 0.0 };
        let t = &mut p.tasks[i];
        t.dur = (b.size - used).max(0);
        let b = t.buffer.as_mut().unwrap();
        b.used = used;
        b.history.retain(|x| x.date != date);
        b.history.push(BufPoint { date, complete, used: share });
        b.history.sort_by_key(|x| x.date);
        n += 1;
    }
    Ok(n)
}
