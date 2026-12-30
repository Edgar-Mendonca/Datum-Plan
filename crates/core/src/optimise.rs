//! Resource-constrained optimisation: the shortest finish (or the lowest peak) that keeps every work
//! resource within its capacity. Serial schedule generation over many priority rules and seeded random
//! variants, each improved by forward-backward justification, then a short local search on the chain
//! that holds the finish. Work is placed day by day as `load` books it (so the result matches Manpower
//! and the usage views), on incremental resource profiles. The options are written as levelling delays
//! (logic untouched, undone and cleared like levelling) and each is checked on the real schedule and loads.
use crate::cal::{date_of, DAY};
use crate::model::{ActType, Constraint, LinkType, Project, ResKind};
use crate::sched::{schedule, Sched};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Objective { #[default] Finish, Peak, Balanced }

/// The optimiser's settings, kept in the plan so the window and the command line agree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub objective: Objective,
    /// A cap on the search time (ms). The answer depends on the candidates tried, not on the clock;
    /// when the cap stops the search first the result says so (and may then differ between computers).
    pub budget_ms: u64,
    /// Candidate schedules to try (0: by the plan's size).
    pub iterations: u32,
    pub seed: u64,
    /// No later than: the lowest peak and the balance are picked among options finishing by this day.
    pub finish_by: Option<NaiveDate>,
}

impl Default for Settings { fn default() -> Self { Self { objective: Objective::Finish, budget_ms: 3000, iterations: 0, seed: 1, finish_by: None } } }

impl Settings {
    pub fn check(&self) -> Result<(), String> {
        if !(100..=600_000).contains(&self.budget_ms) { return Err("The time budget is from 100 ms to 10 minutes.".into()) }
        if self.iterations > 100_000 { return Err("Iterations are at most 100,000.".into()) }
        Ok(())
    }
}

/// A resource's busiest day in the option: people (units) at once, and its capacity then.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Peak { pub uid: u32, pub name: String, pub peak: f64, pub max: f64 }

/// One way to resolve the resources: its finish, peaks, the delay it adds and the tasks it moves.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Choice {
    /// finish, peak, balanced or levelling (today's Level All, the reference).
    pub key: String,
    pub finish: i64,
    /// Working days after the finish with no levelling at all.
    pub days: f64,
    /// The peaks of every resource added up (people at once), and each resource's.
    pub peak: f64,
    pub peaks: Vec<Peak>,
    /// Levelling delay added, in working days, and the tasks whose dates change from the plan as it is.
    pub delay_days: f64,
    pub moved: usize,
    /// Days on which a resource stays over capacity with more than one task on it (0 for a found option).
    pub over_days: usize,
    /// The reference was worked out by the same placement as the search (the plan is too big to level pass by pass here).
    pub estimated: bool,
    /// The checked schedule needed a levelling pass on top (the placement and the plan differed).
    pub repaired: bool,
    /// The delays to write (task uid, working minutes).
    pub delays: Vec<(u32, i64)>,
    /// The tasks that move, the furthest first (at most 500).
    pub tasks: Vec<crate::level::Moved>,
}

/// A candidate on the trade-off chart; `front` when no other finishes sooner with a lower peak.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Point { pub finish: i64, pub peak: f64, pub front: bool }

/// A step of the chain that holds the finish: the task, and what it waits for.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Hold {
    pub uid: u32, pub id: usize, pub name: String, pub start: i64, pub finish: i64,
    /// resource (waits for a person or crew busy on `after`), link (waits for its predecessor `after`) or start (its own date).
    pub by: String, pub resource: String, pub after: String, pub after_uid: u32,
}

/// One more unit of a resource on the chain: how many working days sooner the shortest finish would be.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct More { pub uid: u32, pub name: String, pub steps: usize, pub days: f64 }

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub objective: Objective,
    pub finish_by: Option<NaiveDate>,
    pub options: Vec<Choice>,
    /// The option the objective picks.
    pub pick: usize,
    pub points: Vec<Point>,
    pub start: i64,
    /// The finish with no levelling, and as the plan is now.
    pub base_finish: i64,
    pub finish_now: i64,
    pub holds: Vec<Hold>,
    pub more: Vec<More>,
    /// Tasks the search may move, candidates tried and planned, whether the time cap stopped it, and how long it took.
    pub tasks: usize,
    pub candidates: usize,
    pub iterations: u32,
    pub budget_hit: bool,
    /// Milliseconds: the whole run, and the search alone (the candidates, without checking the options).
    pub ms: u64,
    pub search_ms: u64,
    /// Nobody is over capacity: nothing to optimise.
    pub nothing: bool,
    /// No option finishes by `finish_by`.
    pub limit_missed: bool,
    /// The search found nothing better than today's levelling.
    pub fallback: bool,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Skip, Fixed, Follow, Move }

/// One run of the placement: dates per task, why a task waited (resource, day) and the result.
struct Run { es: Vec<i64>, ef: Vec<i64>, why: Vec<Option<(usize, i64)>>, delay: Vec<i64>, finish: i64, peaks: Vec<f64> }

/// The best candidate so far, why each task waited in it, and its starts.
type Best = (Cand, Vec<Option<(usize, i64)>>, Vec<i64>);

#[derive(Clone)]
struct Cand { keys: Rc<Vec<i64>>, lim: Rc<Vec<f64>>, finish: i64, peak: f64, peaks: Vec<f64>, delay: i64 }

/// The plan prepared for the search: links, kinds, work and capacities by day.
struct M<'a> {
    p: &'a Project,
    s: Sched,
    kind: Vec<Kind>,
    inc: Vec<Vec<usize>>,
    out: Vec<Vec<usize>>,
    lc: Vec<usize>,
    span: Vec<i64>,
    delay0: Vec<i64>,
    asg: Vec<Vec<(usize, usize)>>,
    by_res: Vec<Vec<usize>>,
    /// Work of tasks that do not move (started, fixed dates, level of effort), per resource from day `d0`.
    base: Vec<Vec<f64>>,
    d0: i64,
    /// Per resource from day `d0`: units available and working minutes (at least 1), filled as needed.
    units: Vec<Vec<f64>>,
    mins: Vec<Vec<f64>>,
    /// The largest single assignment per resource (units).
    big: Vec<f64>,
    buf: Vec<(usize, i64, f64)>,
}

fn grow(v: &mut Vec<f64>, at: usize) { if v.len() <= at { v.resize(at + 1, 0.0) } }

impl M<'_> {
    fn cap(&mut self, k: usize, d: i64) -> (f64, f64) {
        let j = (d - self.d0) as usize;
        if self.units[k].len() <= j {
            let from = self.units[k].len();
            for x in from..=j {
                let day = date_of((self.d0 + x as i64) * DAY);
                self.units[k].push(self.p.resources[k].max_on(day));
                self.mins[k].push(self.s.cals[self.s.rcal[k]].day_minutes(day).max(1) as f64);
            }
        }
        (self.units[k][j], self.mins[k][j])
    }

    /// Where a link-driven task may start, from its floor (no levelling) and its placed predecessors.
    fn earliest(&self, i: usize, es: &[i64], ef: &[i64]) -> i64 {
        let (s, c, sp) = (&self.s, &self.s.cals[self.s.ci[i]], self.span[i]);
        let t = &self.p.tasks[i];
        if t.manual && t.mstart.is_some() || matches!(t.constraint, Constraint::MSO | Constraint::MFO) && t.cdate.is_some() { return s.es[i] }
        let mut v = s.es[i];
        for &e in &self.inc[i] {
            let ed = &s.edges[e];
            if s.loe[ed.p] { continue }
            let l = &s.cals[self.lc[e]];
            let x = match ed.kind { LinkType::FS | LinkType::FF => l.add(ef[ed.p], ed.lag), LinkType::SS | LinkType::SF => l.add(es[ed.p], ed.lag) };
            v = v.max(match ed.kind { LinkType::FS | LinkType::SS => x, _ => c.sub(x, sp) });
        }
        if sp > 0 || t.act_type == ActType::StartMs || !c.in_or_end(v) { c.next_start(v) } else { v }
    }

    /// The task's work by (resource, day) when placed at `x`, into `buf`; returns its finish.
    fn fill(&mut self, i: usize, x: i64) -> i64 {
        let c = &self.s.cals[self.s.ci[i]];
        let ef = c.add(x, self.span[i]);
        self.buf.clear();
        let t = &self.p.tasks[i];
        for &(k, a) in &self.asg[i] { crate::load::placed(c, (x, ef), t, &t.res[a], |d, m| self.buf.push((k, d, m))) }
        ef
    }

    /// The first (or, backwards, the last) day of `buf` on which a resource would be over its capacity.
    fn clash(&mut self, prof: &[Vec<f64>], lim: &[f64], add: &[f64], last: bool) -> Option<(usize, i64)> {
        let mut bad: Option<(usize, i64)> = None;
        for n in 0..self.buf.len() {
            let (k, d, m) = self.buf[n];
            if d < self.d0 { continue }
            let used = prof[k].get((d - self.d0) as usize).copied().unwrap_or(0.0);
            if used <= 0.5 { continue }
            let (u, mins) = self.cap(k, d);
            if used + m > (u + add[k]).min(lim[k]) * mins + 0.5 && bad.is_none_or(|(_, b)| if last { d > b } else { d < b }) { bad = Some((k, d)) }
        }
        bad
    }

    /// Is resource `k` full on day `d` (no room for a minute more)? Placement skips such days.
    fn full(&mut self, prof: &[Vec<f64>], lim: &[f64], add: &[f64], k: usize, d: i64) -> bool {
        if d < self.d0 { return false }
        let used = prof[k].get((d - self.d0) as usize).copied().unwrap_or(0.0);
        let (u, mins) = self.cap(k, d);
        used > 0.5 && used + 1.0 > (u + add[k]).min(lim[k]) * mins + 0.5
    }

    fn book(&self, prof: &mut [Vec<f64>]) {
        for &(k, d, m) in &self.buf { if d >= self.d0 { let j = (d - self.d0) as usize; grow(&mut prof[k], j); prof[k][j] += m } }
    }

    fn peaks(&mut self, prof: &[Vec<f64>]) -> Vec<f64> {
        (0..prof.len()).map(|k| (0..prof[k].len()).filter(|&j| prof[k][j] > 0.0).map(|j| prof[k][j] / self.cap(k, self.d0 + j as i64).1).fold(0.0, f64::max)).collect()
    }

    /// Serial placement in priority order (`keys`, lowest first, among tasks whose predecessors are
    /// placed), each task at the first start where its work fits; `lim` caps a resource's units, `add` adds some.
    fn forward(&mut self, keys: &[i64], lim: &[f64], add: &[f64]) -> Run {
        let n = self.p.tasks.len();
        let (mut es, mut ef, mut why, mut delay) = (self.s.es.clone(), self.s.ef.clone(), vec![None; n], vec![0i64; n]);
        let mut prof = self.base.clone();
        let mut left: Vec<usize> = self.inc.iter().map(Vec::len).collect();
        let mut heap: BinaryHeap<Reverse<(i64, usize)>> = (0..n).filter(|&i| self.kind[i] != Kind::Skip && left[i] == 0).map(|i| Reverse((self.key(i, keys), i))).collect();
        let horizon = self.d0 + 40 * 366;
        while let Some(Reverse((_, i))) = heap.pop() {
            match self.kind[i] {
                Kind::Fixed | Kind::Skip => {}
                Kind::Follow => {
                    let c = &self.s.cals[self.s.ci[i]];
                    let mut x = self.earliest(i, &es, &ef);
                    if self.delay0[i] > 0 { x = c.next_start(c.add(x, self.delay0[i])) }
                    es[i] = x;
                    ef[i] = self.fill(i, x);
                    self.book(&mut prof);
                }
                Kind::Move => {
                    let x0 = self.earliest(i, &es, &ef);
                    let mut x = x0;
                    let mut f = self.fill(i, x);
                    while let Some((k, mut d)) = self.clash(&prof, lim, add, false) {
                        if d > horizon { break }
                        while d < horizon && self.full(&prof, lim, add, k, d + 1) { d += 1 }
                        why[i] = Some((k, d));
                        x = self.s.cals[self.s.ci[i]].next_start((d + 1) * DAY);
                        f = self.fill(i, x);
                    }
                    self.book(&mut prof);
                    (es[i], ef[i]) = (x, f);
                    if x > x0 { delay[i] = self.s.cals[self.s.ci[i]].between(x0, x) }
                }
            }
            for &e in &self.out[i] {
                let j = self.s.edges[e].s;
                left[j] -= 1;
                if left[j] == 0 { heap.push(Reverse((self.key(j, keys), j))) }
            }
        }
        let finish = (0..n).filter(|&i| self.kind[i] != Kind::Skip).map(|i| ef[i]).max().unwrap_or(self.s.finish);
        let peaks = self.peaks(&prof);
        Run { es, ef, why, delay, finish, peaks }
    }

    /// Tasks that do not move are placed first, as soon as their predecessors are.
    fn key(&self, i: usize, keys: &[i64]) -> i64 { if self.kind[i] == Kind::Move { keys[i] } else { i64::MIN } }

    /// The backward half of forward-backward justification: from the run's finish, each task as late as
    /// its successors and the resources allow (the latest finishers first). Returns the late starts,
    /// the order for the next forward placement.
    fn backward(&mut self, r: &Run, lim: &[f64], add: &[f64]) -> Vec<i64> {
        let n = self.p.tasks.len();
        let mv = |m: &Self, i: usize| m.kind[i] == Kind::Move;
        let (mut bs, mut bf) = (r.es.clone(), r.ef.clone());
        let mut prof = self.base.clone();
        for i in 0..n { if self.kind[i] == Kind::Follow { self.fill(i, r.es[i]); self.book(&mut prof) } }
        let mut left: Vec<usize> = (0..n).map(|i| self.out[i].iter().filter(|&&e| mv(self, self.s.edges[e].s)).count()).collect();
        let mut heap: BinaryHeap<(i64, Reverse<usize>)> = (0..n).filter(|&i| mv(self, i) && left[i] == 0).map(|i| (r.ef[i], Reverse(i))).collect();
        while let Some((_, Reverse(i))) = heap.pop() {
            let (c, sp) = (&self.s.cals[self.s.ci[i]], self.span[i]);
            let mut lf = r.finish;
            for &e in &self.out[i] {
                let ed = &self.s.edges[e];
                if self.kind[ed.s] == Kind::Fixed || self.s.loe[ed.s] { continue }
                let l = &self.s.cals[self.lc[e]];
                lf = lf.min(match ed.kind {
                    LinkType::FS => l.sub(bs[ed.s], ed.lag),
                    LinkType::SS => c.add(l.sub(bs[ed.s], ed.lag), sp),
                    LinkType::FF => l.sub(bf[ed.s], ed.lag),
                    LinkType::SF => c.add(l.sub(bf[ed.s], ed.lag), sp),
                });
            }
            if sp > 0 { lf = c.prev_end(lf) }
            let mut x = c.sub(lf, sp);
            if sp > 0 {
                self.fill(i, x);
                for _ in 0..20_000 {
                    let Some((k, mut d)) = self.clash(&prof, lim, add, true) else { break };
                    while d > self.d0 && self.full(&prof, lim, add, k, d - 1) { d -= 1 }
                    lf = self.s.cals[self.s.ci[i]].prev_end(d * DAY);
                    x = self.s.cals[self.s.ci[i]].sub(lf, sp);
                    if x < self.d0 * DAY { break }
                    self.fill(i, x);
                }
                self.fill(i, x);
                self.book(&mut prof);
            }
            (bs[i], bf[i]) = (x, lf.max(x));
            for &e in &self.inc[i] {
                let q = self.s.edges[e].p;
                if mv(self, q) { left[q] -= 1; if left[q] == 0 { heap.push((r.ef[q], Reverse(q))) } }
            }
        }
        bs
    }

    /// A candidate from an order: placed forward, then justified (backward, forward) while it helps.
    fn candidate(&mut self, keys: Vec<i64>, lim: &Rc<Vec<f64>>) -> (Cand, Run) {
        let none = vec![0.0; self.p.resources.len()];
        let mut keys = Rc::new(keys);
        let mut r = self.forward(&keys, lim, &none);
        for _ in 0..2 {
            let k2 = Rc::new(self.backward(&r, lim, &none));
            let r2 = self.forward(&k2, lim, &none);
            if (r2.finish, total(&r2.peaks)) >= (r.finish, total(&r.peaks)) { break }
            (keys, r) = (k2, r2);
        }
        (Cand { keys, lim: lim.clone(), finish: r.finish, peak: total(&r.peaks), peaks: r.peaks.clone(), delay: r.delay.iter().sum() }, r)
    }
}

fn total(v: &[f64]) -> f64 { (v.iter().sum::<f64>() * 100.0).round() / 100.0 }
fn r1(x: f64) -> f64 { (x * 10.0).round() / 10.0 }
fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }

/// Positions (spaced by 4) in the order given by `f` (lowest first; ties by row).
fn order<K: Ord>(n: usize, f: impl Fn(usize) -> K) -> Vec<i64> {
    let mut v: Vec<usize> = (0..n).collect();
    v.sort_by_key(|&i| (f(i), i));
    let mut k = vec![0i64; n];
    for (pos, &i) in v.iter().enumerate() { k[i] = pos as i64 * 4 }
    k
}

/// A seeded generator (splitmix64): the same seed gives the same draws everywhere.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); z ^ (z >> 31) }
    fn below(&mut self, n: u64) -> u64 { if n == 0 { 0 } else { self.next() % n } }
}

fn prepare<'a>(p: &'a Project, q: &Project, scope: &[bool]) -> Result<M<'a>, String> {
    let s = schedule(q)?;
    let n = p.tasks.len();
    let work: Vec<bool> = p.resources.iter().map(|r| r.kind == ResKind::Work).collect();
    let fixed = |i: usize| { let t = &p.tasks[i]; t.act_start.is_some() || s.loe[i] || s.mirror[i] || t.manual && t.mstart.is_some() || matches!(t.constraint, Constraint::MSO | Constraint::MFO) && t.cdate.is_some() };
    let kind: Vec<Kind> = (0..n).map(|i| if s.summary[i] || s.off[i] { Kind::Skip } else if fixed(i) { Kind::Fixed } else if scope[i] && crate::level::movable(p, &s, i) { Kind::Move } else { Kind::Follow }).collect();
    let (mut inc, mut out) = (vec![vec![]; n], vec![vec![]; n]);
    for (k, e) in s.edges.iter().enumerate() { inc[e.s].push(k); out[e.p].push(k) }
    let lc = s.edges.iter().map(|e| s.lag_cal(p, e)).collect();
    let span = (0..n).map(|i| s.cals[s.ci[i]].between(s.es[i], s.ef[i]).max(0)).collect();
    let delay0 = (0..n).map(|i| if scope[i] { 0 } else { p.tasks[i].level_delay }).collect();
    let ri: HashMap<u32, usize> = p.resources.iter().enumerate().map(|(k, r)| (r.uid, k)).collect();
    let mut by_res = vec![vec![]; p.resources.len()];
    let mut big = vec![0.0f64; p.resources.len()];
    let asg: Vec<Vec<(usize, usize)>> = p.tasks.iter().enumerate().map(|(i, t)| {
        if kind[i] == Kind::Skip { return vec![] }
        let v: Vec<(usize, usize)> = t.res.iter().enumerate().filter_map(|(a, x)| ri.get(&x.res).filter(|&&k| work[k] && (x.units > 0.0 || !x.daily.is_empty())).map(|&k| (k, a))).collect();
        for &(k, a) in &v { by_res[k].push(i); big[k] = big[k].max(t.res[a].units) }
        if kind[i] == Kind::Fixed { vec![] } else { v }
    }).collect();
    // The work of tasks that keep their dates, as the views book it (progress included).
    let l = crate::load::compute_only(p, &s, &|i, r| kind[i] == Kind::Fixed && ri.get(&r).is_some_and(|&k| work[k]));
    let d0 = l.assign_daily.keys().map(|x| x.2).min().unwrap_or(i64::MAX).min(s.start.div_euclid(DAY)).min((0..n).filter(|&i| kind[i] != Kind::Skip).map(|i| s.es[i].div_euclid(DAY)).min().unwrap_or(i64::MAX)) - 1;
    let mut base = vec![vec![]; p.resources.len()];
    for (&(k, _, d), &m) in &l.assign_daily { if m > 0.0 { let j = (d - d0) as usize; grow(&mut base[k], j); base[k][j] += m } }
    let rn = p.resources.len();
    Ok(M { p, s, kind, inc, out, lc, span, delay0, asg, by_res, base, d0, units: vec![vec![]; rn], mins: vec![vec![]; rn], big, buf: vec![] })
}

/// The tasks in scope (all when `only` is empty).
fn scope_of(p: &Project, only: &[u32]) -> Vec<bool> {
    if only.is_empty() { return vec![true; p.tasks.len()] }
    let set: HashSet<u32> = only.iter().copied().collect();
    p.tasks.iter().map(|t| set.contains(&t.uid)).collect()
}

/// Writes an option's delays: the tasks in scope lose theirs, then take the option's.
pub fn apply(p: &mut Project, only: &[u32], delays: &[(u32, i64)]) {
    let scope = scope_of(p, only);
    p.tasks.iter_mut().zip(&scope).filter(|x| *x.1).for_each(|(t, _)| t.level_delay = 0);
    let ix: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    for &(u, d) in delays { if let Some(&i) = ix.get(&u) { if scope[i] { p.tasks[i].level_delay = d.max(0) } } }
}

/// The plan with delays written, checked on the real schedule and loads: days over capacity that a move
/// could help, and each resource's peak in units.
struct Checked { q: Project, s: Sched, over: usize, peaks: Vec<f64> }

fn checked(q: Project, scope: &[bool]) -> Result<Checked, String> {
    let s = schedule(&q)?;
    let mut over = HashSet::new();
    let mut peaks = vec![0.0f64; q.resources.len()];
    for ((d, k), (m, tasks)) in crate::level::loads(&q, &s) {
        let mins = s.cals[s.rcal[k]].day_minutes(date_of(d * DAY)).max(1) as f64;
        peaks[k] = peaks[k].max(m / mins);
        let mut who: Vec<usize> = tasks.iter().map(|x| x.0).collect();
        who.sort_unstable();
        who.dedup();
        if m > crate::level::cap(&q, &s, d, k) + 0.5 && who.len() > 1 && who.iter().any(|&i| scope[i] && crate::level::movable(&q, &s, i)) { over.insert(d); }
    }
    Ok(Checked { q, s, over: over.len(), peaks })
}

/// The search: options for the shortest finish, the lowest peak and a balance, today's levelling as
/// the reference, the trade-off points, the chain that holds the finish and what one more unit of
/// the resources on it would gain. Nothing in `p` changes.
pub fn optimise(p: &Project, only: &[u32], st: &Settings) -> Result<Outcome, String> {
    st.check()?;
    let t0 = Instant::now();
    let scope = scope_of(p, only);
    let rn = p.resources.len();
    let mut q = p.clone();
    q.tasks.iter_mut().for_each(|t| t.level_delay = 0);
    let now = schedule(p)?;
    let m0 = prepare(p, &q, &scope)?;
    let n = p.tasks.len();
    let movable = (0..n).filter(|&i| m0.kind[i] == Kind::Move && !m0.asg[i].is_empty()).count();
    let pc = crate::cal::WorkCal::new(p.calendars.get(p.calendars.iter().position(|c| c.name == p.calendar).unwrap_or(0)).ok_or("The plan has no calendar.")?);
    let wd = |a: i64, b: i64| r1(pc.between(a, b) as f64 / p.day_min.max(1) as f64);
    let mut out = Outcome { objective: st.objective, finish_by: st.finish_by, start: m0.s.start, base_finish: m0.s.finish, finish_now: now.finish, tasks: movable, ..Default::default() };
    let iterations = if st.iterations > 0 { st.iterations } else { (300_000 / movable.max(1)).clamp(12, 150) as u32 };
    out.iterations = iterations;
    let stop = |k: usize| k > 0 && t0.elapsed().as_millis() as u64 >= st.budget_ms;
    let mut m = m0;
    // The levelling order of today (Leveling Options), from the plan without levelling delays.
    let lrank = crate::level::rank(&q, &m.s);
    let es0 = m.s.es.clone();
    let none = Rc::new(vec![f64::INFINITY; rn]);
    let zero = vec![0.0; rn];
    let lkeys = order(n, |i| lrank[i]);
    let reference = m.forward(&lkeys, &none, &zero);
    let busy = (0..n).any(|i| reference.why[i].is_some()) || checked(q.clone(), &scope)?.over > 0;
    // Today's levelling: Level All itself on a plan small enough to level pass by pass here, else the
    // same placement in the levelling order (marked estimated).
    let small = n <= 5000 && !p.opts.from_finish;
    let lev = if busy && small {
        let mut lev = p.clone();
        let sc: HashSet<usize> = (0..n).filter(|&i| scope[i]).collect();
        sc.iter().for_each(|&i| lev.tasks[i].level_delay = 0);
        crate::level::run(&mut lev, &sc, &lrank, 2000)?.1.then_some(lev)
    } else { None };
    let estimated = busy && lev.is_none();
    drop(q);
    let mut cands: Vec<Cand> = vec![];
    let mut tried = 0usize;
    if !busy {
        out.nothing = true;
        out.notes.push("Nobody is over capacity: nothing to optimise.".into());
    } else if p.opts.from_finish && p.opts.finish_date.is_some() {
        out.notes.push("The plan is scheduled back from its finish date: only today's levelling is offered.".into());
    } else {
        let nsucc: Vec<i64> = m.out.iter().map(|v| v.len() as i64).collect();
        let demand: Vec<i64> = (0..n).map(|i| m.asg[i].iter().map(|&(_, a)| { let x = &p.tasks[i].res[a]; if x.daily.is_empty() { x.units * p.tasks[i].dur as f64 } else { x.daily.iter().sum() } }).sum::<f64>() as i64).collect();
        // Longest path to the end, in working minutes (links as finish-to-start, lags added).
        let mut tail = vec![0i64; n];
        let mut topo: Vec<usize> = (0..n).filter(|&i| m.kind[i] != Kind::Skip).collect();
        topo.sort_by_key(|&i| (es0[i], i));
        for &i in topo.iter().rev() { tail[i] = m.span[i] + m.out[i].iter().map(|&e| (m.s.edges[e].lag.max(0) + tail[m.s.edges[e].s]).max(0)).max().unwrap_or(0) }
        let s = &m.s;
        let rules: Vec<Vec<i64>> = vec![
            lkeys.clone(),
            order(n, |i| (s.tf[i], es0[i])),
            order(n, |i| (s.lf[i], es0[i])),
            order(n, |i| (s.ls[i], es0[i])),
            order(n, |i| (-tail[i], es0[i])),
            order(n, |i| (-demand[i], es0[i])),
            order(n, |i| (-nsucc[i], es0[i])),
        ];
        let mut rng = Rng(st.seed ^ 0x5EED_0FDA_7A00);
        let it = iterations as usize;
        let peak_runs = (it / 5).max(4);
        let better = |a: &Cand, b: &Cand| (a.finish, (a.peak * 100.0) as i64, a.delay) < (b.finish, (b.peak * 100.0) as i64, b.delay);
        let mut best: Option<Best> = None;
        let keep = |c: Cand, r: &Run, cands: &mut Vec<Cand>, best: &mut Option<Best>| {
            if best.as_ref().is_none_or(|b| better(&c, &b.0)) { *best = Some((c.clone(), r.why.clone(), r.es.clone())) }
            cands.push(c);
        };
        // Priority rules, then random-biased variants of the best orders, then a local search on the chain.
        for keys in rules.iter().take(it.saturating_sub(peak_runs).max(1)) {
            if stop(tried) { out.budget_hit = true; break }
            let (c, r) = m.candidate(keys.clone(), &none);
            keep(c, &r, &mut cands, &mut best);
            tried += 1;
        }
        let local = if movable <= 5000 { it.saturating_sub(peak_runs) / 3 } else { 0 };
        while tried + peak_runs + local < it && !out.budget_hit {
            if stop(tried) { out.budget_hit = true; break }
            let b = &best.as_ref().unwrap().0;
            let spread = (4 * n as u64 / 6).max(8);
            let keys: Vec<i64> = b.keys.iter().map(|&k| k + rng.below(spread) as i64).collect();
            let (c, r) = m.candidate(keys, &none);
            keep(c, &r, &mut cands, &mut best);
            tried += 1;
        }
        while tried + peak_runs < it && !out.budget_hit && movable <= 5000 {
            if stop(tried) { out.budget_hit = true; break }
            let (b, why, bes) = best.clone().unwrap();
            // A task on a resource that waited: it goes before the task it waited for.
            let waited: Vec<usize> = (0..n).filter(|&i| why[i].is_some()).collect();
            if waited.is_empty() { break }
            let i = waited[rng.below(waited.len() as u64) as usize];
            let (k, d) = why[i].unwrap();
            let mut keys = (*b.keys).clone();
            if let Some(j) = m.by_res[k].iter().copied().filter(|&j| j != i && bes[j] < (d + 1) * DAY).max_by_key(|&j| (bes[j], Reverse(j))) { keys[i] = keys[j] - 1 } else { keys[i] -= 4 * n as i64 / 10 + 1 }
            let (c, r) = m.candidate(keys, &none);
            keep(c, &r, &mut cands, &mut best);
            tried += 1;
        }
        // Lower peaks: the best order again with each resource held below its peak.
        if let Some((b, _, _)) = best.clone() {
            for step in 1..=peak_runs {
                if stop(tried) { out.budget_hit = true; break }
                let f = 1.0 - 0.6 * step as f64 / peak_runs as f64;
                let lim: Vec<f64> = (0..rn).map(|k| { let x = ((b.peaks[k] * f * 2.0).floor() / 2.0).max(m.big[k]).max(0.5); if b.peaks[k] > 0.0 { x } else { f64::INFINITY } }).collect();
                let keys = if step % 2 == 0 { rules[1].clone() } else { (*b.keys).clone() };
                let (c, r) = m.candidate(keys, &Rc::new(lim));
                keep(c, &r, &mut cands, &mut best);
                tried += 1;
            }
        }
        out.candidates = tried;
        out.search_ms = t0.elapsed().as_millis() as u64;
        if out.budget_hit { out.notes.push(format!("Stopped at the time budget after {tried} of {iterations} candidates: a longer budget may find a better order, and the answer may then differ between computers.")) }
    }
    // The picks.
    let limit = st.finish_by.map(|d| pc.end_of(d));
    let fits = |c: &Cand| limit.is_none_or(|l| c.finish <= l);
    let by_finish = cands.iter().min_by_key(|c| (c.finish, (c.peak * 100.0) as i64, c.delay)).cloned();
    let peak_pick = cands.iter().filter(|c| fits(c)).min_by_key(|c| ((c.peak * 100.0) as i64, c.finish, c.delay)).cloned();
    let (f_star, p_star) = (by_finish.as_ref().map_or(1, |c| pc.between(m.s.start, c.finish).max(1)), cands.iter().map(|c| c.peak).fold(f64::INFINITY, f64::min).max(0.01));
    let score = |c: &Cand| pc.between(m.s.start, c.finish).max(1) as f64 / f_star as f64 + c.peak / p_star;
    let bal_pick = cands.iter().filter(|c| fits(c)).min_by(|a, b| score(a).total_cmp(&score(b)).then(a.finish.cmp(&b.finish))).cloned();
    if limit.is_some() && !cands.is_empty() && peak_pick.is_none() { out.limit_missed = true; out.notes.push("No option finishes by the limit: the lowest peak and the balance are picked without it.".into()) }
    let peak_pick = peak_pick.or_else(|| cands.iter().min_by_key(|c| ((c.peak * 100.0) as i64, c.finish)).cloned());
    let bal_pick = bal_pick.or_else(|| cands.iter().min_by(|a, b| score(a).total_cmp(&score(b))).cloned());
    // Each option checked on the real schedule; a levelling pass repairs it where the placement and the plan differ.
    let sc: HashSet<usize> = (0..n).filter(|&i| scope[i]).collect();
    let passes = (500_000 / n.max(1)).clamp(5, 500);
    let base_finish = m.s.finish;
    let mut seen: Vec<(Vec<(u32, i64)>, Choice)> = vec![];
    let mut make = |key: &str, plan: Project, est: bool, rep_ok: bool| -> Result<Choice, String> {
        let delays: Vec<(u32, i64)> = plan.tasks.iter().zip(&scope).filter(|(t, s)| **s && t.level_delay > 0).map(|(t, _)| (t.uid, t.level_delay)).collect();
        if let Some((_, c)) = seen.iter().find(|x| x.0 == delays) { return Ok(Choice { key: key.into(), ..c.clone() }) }
        let mut ck = checked(plan, &scope)?;
        let mut repaired = false;
        if ck.over > 0 && rep_ok {
            let mut q2 = ck.q;
            crate::level::run(&mut q2, &sc, &lrank, passes)?;
            ck = checked(q2, &scope)?;
            repaired = true;
        }
        let delays: Vec<(u32, i64)> = ck.q.tasks.iter().zip(&scope).filter(|(t, s)| **s && t.level_delay > 0).map(|(t, _)| (t.uid, t.level_delay)).collect();
        let s = &ck.s;
        let mut tasks: Vec<crate::level::Moved> = (0..n).filter(|&i| !s.summary[i] && !s.off[i] && (now.es[i] != s.es[i] || now.ef[i] != s.ef[i]))
            .map(|i| crate::level::Moved { uid: p.tasks[i].uid, name: p.tasks[i].name.clone(), start: now.es[i], new_start: s.es[i], finish: now.ef[i], new_finish: s.ef[i] }).collect();
        let moved = tasks.len();
        tasks.sort_by_key(|x| (Reverse((x.new_start - x.start).abs()), x.uid));
        tasks.truncate(500);
        let peaks = (0..rn).filter(|&k| ck.peaks[k] > 0.0).map(|k| Peak { uid: p.resources[k].uid, name: p.resources[k].name.clone(), peak: r2(ck.peaks[k]), max: r2(p.resources[k].max) }).collect();
        let dsum: i64 = delays.iter().map(|x| x.1).sum();
        let c = Choice { key: key.into(), finish: s.finish, days: wd(base_finish, s.finish), peak: total(&ck.peaks), peaks, delay_days: r1(dsum as f64 / p.day_min.max(1) as f64), moved, over_days: ck.over, estimated: est, repaired, delays: delays.clone(), tasks };
        seen.push((delays, c.clone()));
        Ok(c)
    };
    let zero_d = vec![0i64; n];
    let with = |d: &[i64]| { let mut x = p.clone(); apply(&mut x, only, &delays_of(p, &scope, d)); x };
    let mut opts = vec![];
    let rerun = |m: &mut M, c: &Cand| m.forward(&c.keys, &c.lim, &zero);
    let fin_run = by_finish.as_ref().map(|c| rerun(&mut m, c));
    let reference = make("levelling", lev.unwrap_or_else(|| with(if busy { &reference.delay } else { &zero_d })), estimated, false)?;
    if let Some(r) = &fin_run {
        let mut f = make("finish", with(&r.delay), false, true)?;
        if reference.over_days <= f.over_days && (f.finish > reference.finish || f.finish == reference.finish && f.over_days > reference.over_days) { f = Choice { key: "finish".into(), ..reference.clone() }; out.fallback = true; out.notes.push("Nothing found finishes sooner than today's levelling: it is the shortest option.".into()) }
        opts.push(f);
        for (key, pick) in [("peak", &peak_pick), ("balanced", &bal_pick)] {
            if let Some(c) = pick { let r = rerun(&mut m, c); let mut o = make(key, with(&r.delay), false, true)?; if o.over_days > 0 && reference.over_days == 0 { o = Choice { key: key.into(), ..reference.clone() } } opts.push(o) }
        }
    }
    opts.push(reference);
    out.pick = match st.objective { Objective::Finish => 0, Objective::Peak => 1, Objective::Balanced => 2 }.min(opts.len() - 1);
    out.options = opts;
    // The trade-off: every candidate, the front marked.
    let mut pts: Vec<(i64, f64)> = cands.iter().map(|c| (c.finish, c.peak)).collect();
    pts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    pts.dedup();
    let mut low = f64::INFINITY;
    out.points = pts.iter().map(|&(f, pk)| { let front = pk < low - 1e-9; if front { low = pk } Point { finish: f, peak: pk, front } }).collect();
    if out.points.len() > 200 { let step = out.points.len().div_ceil(200); out.points = out.points.iter().enumerate().filter(|(k, x)| x.front || k % step == 0).map(|x| x.1.clone()).collect() }
    // What holds the shortest finish: back from the task that ends last, through the resource it waited
    // for (and the task using it) or its driving link.
    if let (Some(r), Some(c)) = (&fin_run, &by_finish) {
        out.holds = holds(&m, r);
        let mut count = vec![0usize; rn];
        for h in out.holds.iter().filter(|h| h.by == "resource") { if let Some(k) = p.resources.iter().position(|x| x.name == h.resource) { count[k] += 1 } }
        let mut top: Vec<usize> = (0..rn).filter(|&k| count[k] > 0).collect();
        top.sort_by_key(|&k| (Reverse(count[k]), k));
        for k in top.into_iter().take(3) {
            let mut add = zero.clone();
            add[k] = 1.0;
            let r2 = m.forward(&c.keys, &c.lim, &add);
            out.more.push(More { uid: p.resources[k].uid, name: p.resources[k].name.clone(), steps: count[k], days: wd(r2.finish.min(r.finish), r.finish) });
        }
    }
    out.ms = t0.elapsed().as_millis() as u64;
    Ok(out)
}

fn delays_of(p: &Project, scope: &[bool], d: &[i64]) -> Vec<(u32, i64)> {
    (0..p.tasks.len()).filter(|&i| scope[i] && d[i] > 0).map(|i| (p.tasks[i].uid, d[i])).collect()
}

fn holds(m: &M, r: &Run) -> Vec<Hold> {
    let (p, s) = (m.p, &m.s);
    let n = p.tasks.len();
    let Some(mut i) = (0..n).filter(|&i| m.kind[i] != Kind::Skip).max_by_key(|&i| (r.ef[i], Reverse(i))) else { return vec![] };
    let mut seen = HashSet::new();
    let mut v = vec![];
    while seen.insert(i) && v.len() < 300 {
        let t = &p.tasks[i];
        let mut h = Hold { uid: t.uid, id: i + 1, name: t.name.clone(), start: r.es[i], finish: r.ef[i], by: "start".into(), resource: String::new(), after: String::new(), after_uid: 0 };
        let mut next = None;
        if let Some((k, d)) = r.why[i].filter(|_| m.kind[i] == Kind::Move) {
            h.by = "resource".into();
            h.resource = p.resources[k].name.clone();
            next = m.by_res[k].iter().copied().filter(|&j| j != i && r.es[j] < (d + 1) * DAY && r.ef[j] > d * DAY).max_by_key(|&j| (r.ef[j], Reverse(j)));
        } else if m.kind[i] != Kind::Fixed {
            // The link that puts the task where it is (when it is later than the task's own date).
            let c = &s.cals[s.ci[i]];
            next = m.inc[i].iter().filter(|&&e| !s.loe[s.edges[e].p]).map(|&e| {
                let ed = &s.edges[e];
                let l = &s.cals[m.lc[e]];
                let x = match ed.kind { LinkType::FS | LinkType::FF => l.add(r.ef[ed.p], ed.lag), _ => l.add(r.es[ed.p], ed.lag) };
                (match ed.kind { LinkType::FS | LinkType::SS => x, _ => c.sub(x, m.span[i]) }, ed.p)
            }).filter(|&(x, _)| c.next_start(x) >= s.es[i]).max_by_key(|&(x, q)| (x, Reverse(q))).map(|x| x.1);
            if next.is_some() { h.by = "link".into() }
        }
        if let Some(j) = next { (h.after, h.after_uid) = (p.tasks[j].name.clone(), p.tasks[j].uid) }
        v.push(h);
        match next { Some(j) => i = j, None => break }
    }
    v.reverse();
    v
}

/// The options as plain text (the command line).
pub fn text(o: &Outcome, fmt: &str) -> String {
    let day = |t: i64| crate::cal::date_of(t).format(fmt).to_string();
    let mut s = format!("{:<10} {:>11} {:>7} {:>6} {:>7} {:>6}\n", "Option", "Finish", "Days", "Peak", "Delay", "Moved");
    for (k, c) in o.options.iter().enumerate() {
        s += &format!("{:<10} {:>11} {:>+7.1} {:>6.1} {:>7.1} {:>6}{}{}\n", c.key, day(c.finish - 1), c.days, c.peak, c.delay_days, c.moved, if k == o.pick { "  <- picked" } else { "" }, if c.estimated { "  (estimated)" } else { "" });
    }
    let res: Vec<String> = o.holds.iter().filter(|h| h.by == "resource").map(|h| format!("{} waits for {} ({})", h.name, h.resource, h.after)).take(8).collect();
    if !res.is_empty() { s += &format!("\nWhat holds the finish: {}\n", res.join("; ")) }
    for x in &o.more { s += &format!("One more {}: {:.1} days sooner\n", x.name, x.days) }
    for n in &o.notes { s += &format!("{n}\n") }
    s += &format!("{} candidates of {} in {} ms{}", o.candidates, o.iterations, o.ms, if o.budget_hit { " (time budget reached)" } else { "" });
    s
}
