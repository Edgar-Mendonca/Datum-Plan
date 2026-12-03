//! Critical chain (CCPM). Each task has a safe duration (with the usual padding) and a focused one
//! (no padding, about even odds). Turned on, the plan runs on the focused durations, people are
//! levelled, and the critical chain is found: the longest chain of tasks counting both the links
//! and who waits for whom. The safety taken out of the tasks is pooled into buffers, real tasks of
//! the plan: a project buffer after the chain, and a feeding buffer where another chain joins it.
//! Buffer status measures how much of each buffer the work has used against how far its chain is,
//! for the fever chart. Turned off, the buffers go and every task gets its safe duration back.
use crate::cal::date_of;
use crate::model::{Link, LinkType, Project, ResKind};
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
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BufKind { #[default] Project, Feeding }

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
}

impl Default for Ccpm {
    fn default() -> Self { Ccpm { on: false, share: 0.5, method: BufMethod::Half, feeding: true, level: true, leveled: false, chain: vec![], focused_finish: None, committed: None } }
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
    /// A feeding buffer: the critical-chain task it protects.
    #[serde(skip_serializing_if = "crate::model::is_zero_u32")]
    pub feeds: u32,
    /// Where the buffer started when it was made (minutes since 1970): its chain is late by what
    /// the buffer's start has moved since.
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

fn shares_work_resource(p: &Project, a: usize, b: usize) -> bool {
    let work = |i: usize| p.tasks[i].res.iter().filter(|x| x.units > 0.0).filter_map(|x| p.res_idx(x.res)).filter(|&k| p.resources[k].kind == ResKind::Work).collect::<HashSet<_>>();
    let wa = work(a);
    !wa.is_empty() && work(b).iter().any(|k| wa.contains(k))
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

/// The critical chain: back from the task that ends last, through what holds each task back.
pub fn find_chain(p: &Project, s: &Sched) -> Vec<usize> {
    let cand = leaves(p, s);
    let Some(&end) = cand.iter().max_by_key(|&&i| (s.ef[i], i)) else { return vec![] };
    let (mut chain, mut seen) = (vec![end], HashSet::from([end]));
    while let Some(j) = driver(p, s, *chain.last().unwrap(), &cand, &seen) {
        seen.insert(j);
        chain.push(j);
    }
    chain.reverse();
    chain
}

/// The safety a set of tasks gave up, pooled by the method and rounded up to whole days.
pub fn size(p: &Project, tasks: &[usize], m: BufMethod) -> i64 {
    let gaps: Vec<f64> = tasks.iter().map(|&i| (p.tasks[i].safe - p.tasks[i].dur).max(0) as f64).collect();
    let raw = match m { BufMethod::Half => gaps.iter().sum::<f64>() * 0.5, BufMethod::Ssq => gaps.iter().map(|g| g * g).sum::<f64>().sqrt() };
    let day = p.day_min.max(1) as f64;
    ((raw / day).ceil() * day) as i64
}

fn remove_buffers(p: &mut Project) {
    let gone: HashSet<u32> = p.tasks.iter().filter(|t| t.buffer.is_some()).map(|t| t.uid).collect();
    if gone.is_empty() { return }
    p.tasks.retain(|t| !gone.contains(&t.uid));
    for t in &mut p.tasks { t.preds.retain(|l| !gone.contains(&l.pred)) }
}

/// Turns critical chain on (or rebuilds its buffers): focused durations, levelling, the chain, the buffers.
/// `reset` recalculates every focused duration from the share; otherwise typed ones are kept.
pub fn turn_on(p: &mut Project, set: Ccpm, reset: bool) -> Result<(), String> {
    let mut c = Ccpm { on: true, share: set.share.clamp(0.05, 1.0), chain: vec![], focused_finish: None, committed: None, leveled: p.ccpm.as_ref().is_some_and(|x| x.leveled), ..set };
    remove_buffers(p);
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
    let chain = find_chain(p, &s);
    if chain.is_empty() { return Err("Critical chain needs at least one task.".into()) }
    let on_chain: HashSet<usize> = chain.iter().copied().collect();
    let cand = leaves(p, &s);
    let mut add: Vec<(crate::model::Task, Option<usize>)> = vec![];
    if c.feeding {
        for &k in &chain {
            let feeders: Vec<usize> = s.edges.iter().filter(|e| e.s == k && cand.contains(&e.p) && !on_chain.contains(&e.p)).map(|e| e.p).collect::<HashSet<_>>().into_iter().collect();
            let mut feeders = feeders; feeders.sort();
            for j in feeders {
                let mut path = vec![j];
                let mut seen: HashSet<usize> = on_chain.clone(); seen.insert(j);
                while let Some(x) = driver(p, &s, *path.last().unwrap(), &cand, &seen) { seen.insert(x); path.push(x) }
                let sz = size(p, &path, c.method);
                if sz == 0 { continue }
                let name = format!("Feeding Buffer – {}", p.tasks[k].name);
                let mut t = p.new_task(&name, 0, sz);
                t.manual = false;
                t.preds = vec![Link { pred: p.tasks[j].uid, kind: LinkType::FS, lag: 0, pct: false, elapsed: false }];
                t.buffer = Some(Buffer { kind: BufKind::Feeding, size: sz, chain: path.iter().map(|&x| p.tasks[x].uid).collect(), feeds: p.tasks[k].uid, ..Default::default() });
                t.notes = format!("Feeding buffer: protects {} from the chain ending with {}.", p.tasks[k].name, p.tasks[j].name);
                add.push((t, Some(k)));
            }
        }
    }
    let last = *chain.last().unwrap();
    let pb = size(p, &chain, c.method);
    let mut t = p.new_task("Project Buffer", 0, pb);
    t.manual = false;
    t.preds = vec![Link { pred: p.tasks[last].uid, kind: LinkType::FS, lag: 0, pct: false, elapsed: false }];
    t.buffer = Some(Buffer { kind: BufKind::Project, size: pb, chain: chain.iter().map(|&x| p.tasks[x].uid).collect(), ..Default::default() });
    t.notes = "Project buffer: the safety taken out of the critical chain, pooled at its end. Its end is the date to promise.".into();
    add.push((t, None));
    for (t, feeds) in add {
        if let Some(k) = feeds { let u = t.uid; p.tasks[k].preds.push(Link { pred: u, kind: LinkType::FS, lag: 0, pct: false, elapsed: false }) }
        p.tasks.push(t);
    }
    let s = schedule(p)?;
    for i in 0..p.tasks.len() {
        if let Some(b) = p.tasks[i].buffer.as_mut() { b.planned = s.es[i]; b.used = 0 }
    }
    let pbi = p.tasks.iter().position(|t| t.buffer.as_ref().is_some_and(|b| b.kind == BufKind::Project)).unwrap();
    c.chain = chain.iter().map(|&x| p.tasks[x].uid).collect();
    c.focused_finish = Some(date_of(s.ef[last] - 1));
    c.committed = Some(date_of(s.ef[pbi] - 1));
    p.ccpm = Some(c);
    Ok(())
}

/// Turns critical chain off: the buffers go, every task gets its safe duration back (its focused one
/// is kept for next time), and the levelling critical chain added is cleared.
pub fn turn_off(p: &mut Project) {
    remove_buffers(p);
    let (on, leveled) = p.ccpm.as_ref().map_or((false, false), |c| (c.on, c.leveled));
    for t in p.tasks.iter_mut().filter(|t| t.safe > 0) {
        if on && t.pct < 100 { t.focused = t.dur }
        t.dur = t.safe;
    }
    if leveled { crate::level::clear(p, &[]) }
    if let Some(c) = p.ccpm.as_mut() { c.on = false; c.leveled = false; c.chain.clear() }
}

/// Buffer status on `date`: each buffer gives up what its chain has used, so the dates it protects
/// hold until it runs out, and the reading is kept for the fever chart.
pub fn status(p: &mut Project, date: NaiveDate) -> Result<usize, String> {
    if !p.ccpm.as_ref().is_some_and(|c| c.on) { return Err("Turn critical chain on first (Project › Critical Chain).".into()) }
    let s = schedule(p)?;
    let mut n = 0;
    for i in 0..p.tasks.len() {
        let Some(b) = p.tasks[i].buffer.clone() else { continue };
        let cal = &s.cals[s.ci[i]];
        let used = if s.es[i] > b.planned { cal.between(b.planned, s.es[i]) } else { 0 };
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
