//! Resource leveling: delay lower-ranked tasks until no work resource is over its daily capacity.
use crate::cal::{date_of, DAY};
use crate::model::{Constraint, LevelOrder, Project, ResKind};
use crate::sched::{schedule, Sched};
use std::collections::{BTreeMap, HashSet};

/// A task levelling may delay: not started, not manual, not fixed on its dates, and not marked "do not
/// level" (priority 1000).
pub fn movable(p: &Project, s: &Sched, i: usize) -> bool {
    let t = &p.tasks[i];
    !s.summary[i] && !s.off[i] && !t.manual && t.act_start.is_none() && !matches!(t.constraint, Constraint::MSO | Constraint::MFO) && p.priority(i) < 1000
}

/// Daily minutes per (resource index, day) and the tasks behind them, with each assignment's minutes
/// on that day: the time-phased work of `load` (pauses of split tasks free, contours and typed hours
/// as they are), so levelling sees what Manpower and the usage views show.
pub(crate) type Tasks = Vec<(usize, f64)>;
pub(crate) type Day = (f64, Tasks);
pub(crate) fn loads(p: &Project, s: &Sched) -> BTreeMap<(i64, usize), Day> {
    let mut m: BTreeMap<(i64, usize), Day> = BTreeMap::new();
    let work: HashSet<u32> = p.resources.iter().filter(|r| r.kind == ResKind::Work).map(|r| r.uid).collect();
    for (&(k, i, d), &mins) in &crate::load::compute_only(p, s, &|_, r| work.contains(&r)).assign_daily {
        if mins <= 0.0 { continue }
        let e = m.entry((d, k)).or_default();
        e.0 += mins;
        e.1.push((i, mins));
    }
    m
}

/// A work resource's capacity on day `d` (minutes): its units then times its working minutes.
pub(crate) fn cap(p: &Project, s: &Sched, d: i64, k: usize) -> f64 { p.resources[k].max_on(date_of(d * DAY)) * s.cals[s.rcal[k]].day_minutes(date_of(d * DAY)).max(1) as f64 }

/// The levelling order of every task, from the unleveled schedule `s0` (lowest first).
pub(crate) fn rank(p: &Project, s0: &Sched) -> Vec<(i64, i64, i64, i64)> {
    (0..p.tasks.len()).map(|i| {
        let pr = 1000 - p.priority(i) as i64;
        match p.opts.level_order {
            LevelOrder::IdOnly => (i as i64, 0, 0, 0),
            LevelOrder::Standard => (s0.tf[i], s0.es[i], pr, i as i64),
            LevelOrder::Priority => (pr, s0.tf[i], s0.es[i], i as i64),
        }
    }).collect()
}

/// Levels the given tasks (all tasks when empty). Returns how many delays were added.
pub fn level(p: &mut Project, only: &[u32]) -> Result<usize, String> {
    let scope: HashSet<usize> = if only.is_empty() { (0..p.tasks.len()).collect() } else { only.iter().filter_map(|&u| p.idx(u)).collect() };
    scope.iter().for_each(|&i| p.tasks[i].level_delay = 0);
    // Rank once, from the unleveled schedule, so tasks do not take turns being delayed.
    let rank = rank(p, &schedule(p)?);
    Ok(run(p, &scope, &rank, 5000)?.0)
}

/// Levelling passes from the delays the plan has: at most `passes` of them. Returns the delays
/// added and whether it finished (no resource over capacity that a move could help).
pub(crate) fn run(p: &mut Project, scope: &HashSet<usize>, rank: &[(i64, i64, i64, i64)], passes: usize) -> Result<(usize, bool), String> {
    let mut stuck: HashSet<(i64, usize)> = HashSet::new();
    let mut moves = 0;
    for _ in 0..passes {
        let s = schedule(p)?;
        let over: Vec<((i64, usize), Tasks)> = loads(p, &s).into_iter().filter(|((d, k), (mins, _))| *mins > cap(p, &s, *d, *k) + 0.5 && !stuck.contains(&(*d, *k))).map(|(x, (_, v))| (x, v)).collect();
        // Days in order, every resource on a day in one pass (a task moved for one is gone for the
        // rest); moves change only later days, so a pass ends after the first day with a move.
        if over.is_empty() { return Ok((moves, true)) }
        let (mut moved, mut done) = (HashSet::new(), None);
        for ((day, k), tasks) in over {
            if done.is_some_and(|d| d < day) { break }
            let mut cands: Vec<usize> = tasks.iter().map(|x| x.0).filter(|&i| scope.contains(&i) && movable(p, &s, i) && !moved.contains(&i)).collect();
            cands.sort_by_key(|&i| rank[i]);
            cands.dedup();
            // The highest-ranked task keeps its place (unless work that cannot move already fills the
            // day), and so do the next ones while the day has room; the rest move past this day, all in one go.
            let cap = cap(p, &s, day, k);
            let on_day = |i: usize| tasks.iter().filter(|x| x.0 == i).map(|x| x.1).sum::<f64>();
            let mut used: f64 = tasks.iter().filter(|x| !cands.contains(&x.0) && !moved.contains(&x.0)).map(|x| x.1).sum();
            let mut delay = vec![];
            for (n, &i) in cands.iter().enumerate() {
                let c = &s.cals[s.ci[i]];
                let add = c.between(s.es[i], c.next_start((day + 1) * DAY)).max(60);
                if n == 0 && used <= 0.5 || used + on_day(i) <= cap + 0.5 || (p.opts.level_within_slack && s.tf[i] < add) {
                    used += on_day(i);
                } else {
                    delay.push((i, add));
                }
            }
            if delay.is_empty() {
                stuck.insert((day, k));
            } else {
                done = Some(day);
            }
            moves += delay.len();
            for (i, add) in delay {
                p.tasks[i].level_delay += add;
                moved.insert(i);
            }
        }
    }
    Ok((moves, false))
}

/// Removes leveling delays from the given tasks (all when empty).
pub fn clear(p: &mut Project, only: &[u32]) {
    for t in p.tasks.iter_mut().filter(|t| only.is_empty() || only.contains(&t.uid)) {
        t.level_delay = 0;
    }
}

/// A task that levelling would move.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Moved { pub uid: u32, pub name: String, pub start: i64, pub new_start: i64, pub finish: i64, pub new_finish: i64 }

#[derive(serde::Serialize, Debug, Default)]
pub struct Preview { pub moved: Vec<Moved>, pub finish: i64, pub new_finish: i64, pub over_before: usize, pub over_after: usize }

/// What levelling the given tasks (all when empty) would do, without changing the plan.
pub fn preview(p: &Project, only: &[u32]) -> Result<Preview, String> {
    let mut q = p.clone();
    level(&mut q, only)?;
    let (a, b) = (schedule(p)?, schedule(&q)?);
    // Days on which some work resource is booked over its capacity.
    let over = |p: &Project, s: &Sched| loads(p, s).iter()
        .filter(|((d, k), (m, _))| *m > cap(p, s, *d, *k) + 0.5)
        .map(|((d, _), _)| *d).collect::<HashSet<_>>().len();
    let moved = (0..p.tasks.len()).filter(|&i| !a.summary[i] && (a.es[i] != b.es[i] || a.ef[i] != b.ef[i]))
        .map(|i| Moved { uid: p.tasks[i].uid, name: p.tasks[i].name.clone(), start: a.es[i], new_start: b.es[i], finish: a.ef[i], new_finish: b.ef[i] }).collect();
    Ok(Preview { moved, finish: a.finish, new_finish: b.finish, over_before: over(p, &a), over_after: over(&q, &b) })
}
