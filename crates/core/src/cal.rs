//! Working-time arithmetic on one calendar. Instants are minutes since 1970-01-01 00:00.
use crate::model::{Calendar, STD_HOURS};
use chrono::{Datelike, NaiveDate};

pub const DAY: i64 = 1440;
/// Days from 0001-01-01 (day 1) to 1970-01-01.
const CE: i64 = 719_163;

/// The calendar's horizon: working-time arithmetic stops (saturates) at these days, so damaged
/// values (a duration of a million years) cannot walk off the end of the date range.
pub fn lo() -> NaiveDate { NaiveDate::from_ymd_opt(1800, 1, 1).unwrap_or_default() }
pub fn hi() -> NaiveDate { NaiveDate::from_ymd_opt(2600, 12, 31).unwrap_or_default() }
/// `lo()` and `hi()` as day numbers.
const LO: i64 = -62_091;
const HI: i64 = 230_467;
fn next(d: NaiveDate) -> Option<NaiveDate> { d.succ_opt().filter(|x| dn(*x) <= HI) }

/// Midnight at the start of `d`.
pub fn at(d: NaiveDate) -> i64 { dn(d) * DAY }

pub fn date_of(t: i64) -> NaiveDate {
    let n = t.div_euclid(DAY);
    i32::try_from(n + CE).ok().and_then(NaiveDate::from_num_days_from_ce_opt).unwrap_or(if n >= 0 { NaiveDate::MAX } else { NaiveDate::MIN })
}

type Iv = Vec<(i64, i64)>;
/// One day's working periods; a dated run of days that share them (first, last, periods).
pub type Day<'a> = &'a [(i64, i64)];
pub type Dated<'a> = (NaiveDate, NaiveDate, Day<'a>);

/// An exception: days `from..=to` (days since 1970-01-01) and the working time on each weekday
/// (Monday first; the same every day for a plain exception, by weekday where two calendars meet).
#[derive(Clone, PartialEq)]
struct Exc { from: i64, to: i64, wk: [Iv; 7] }

pub struct WorkCal {
    week: [Iv; 7],
    /// Sorted, never overlapping: looked up by binary search.
    exc: Vec<Exc>,
    /// No working time in the week (two calendars that meet only on exception days).
    idle: bool,
}

/// Working periods as minutes of the day: sorted, and overlapping or touching periods merged into one.
fn iv(h: &[(u16, u16)]) -> Iv {
    let mut v: Iv = h.iter().filter(|(s, e)| e > s).map(|&(s, e)| (s as i64, (e as i64).min(DAY))).filter(|(s, e)| e > s).collect();
    union(&mut v);
    v
}

fn union(v: &mut Iv) {
    v.sort_unstable();
    let mut out: Iv = Vec::with_capacity(v.len());
    for &(s, e) in v.iter() {
        match out.last_mut() { Some(l) if s <= l.1 => l.1 = l.1.max(e), _ => out.push((s, e)) }
    }
    *v = out;
}

fn mins(v: &[(i64, i64)]) -> i64 { v.iter().map(|(s, e)| e - s).sum() }
fn dn(d: NaiveDate) -> i64 { i64::from(d.num_days_from_ce()) - CE }
/// Weekday of day number `n` (0 = Monday; 1970-01-01 was a Thursday).
fn wd(n: i64) -> usize { (n + 3).rem_euclid(7) as usize }
/// How many of each weekday the days `a..b` hold.
fn weekdays(a: i64, b: i64) -> [i64; 7] {
    let (n, mut c) = ((b - a).max(0), [0i64; 7]);
    for (k, x) in c.iter_mut().enumerate() { *x = n / 7 + i64::from(((k as i64 - wd(a) as i64).rem_euclid(7)) < n % 7) }
    c
}

/// Ranges in list order made disjoint, a later one winning where they overlap; touching ranges with
/// the same hours merged.
fn disjoint(list: Vec<Exc>) -> Vec<Exc> {
    let mut pts: Vec<i64> = list.iter().flat_map(|e| [e.from, e.to + 1]).collect();
    pts.sort_unstable();
    pts.dedup();
    let mut out: Vec<Exc> = vec![];
    if pts.len() < 2 { return out }
    // A sweep over the boundaries: the latest exception open on each piece holds it.
    let mut by_from: Vec<usize> = (0..list.len()).collect();
    by_from.sort_by_key(|&k| list[k].from);
    let (mut heap, mut next) = (std::collections::BinaryHeap::new(), 0);
    for w in pts.windows(2) {
        while next < by_from.len() && list[by_from[next]].from <= w[0] { heap.push(by_from[next]); next += 1 }
        while heap.peek().is_some_and(|&k| list[k].to < w[0]) { heap.pop(); }
        let Some(&k) = heap.peek() else { continue };
        match out.last_mut() {
            Some(l) if l.to + 1 == w[0] && l.wk == list[k].wk => l.to = w[1] - 1,
            _ => out.push(Exc { from: w[0], to: w[1] - 1, wk: list[k].wk.clone() }),
        }
    }
    out
}

impl WorkCal {
    pub fn new(c: &Calendar) -> Self {
        let mut week: [Iv; 7] = std::array::from_fn(|i| iv(&c.week[i]));
        if week.iter().all(Vec::is_empty) {
            week = std::array::from_fn(|i| if i < 5 { iv(&STD_HOURS) } else { vec![] });
        }
        let list: Vec<Exc> = c.exceptions.iter().filter(|e| e.to >= e.from).map(|e| { let h = iv(&e.hours); Exc { from: dn(e.from), to: dn(e.to), wk: std::array::from_fn(|_| h.clone()) } }).collect();
        let sorted = list.windows(2).all(|w| w[0].to < w[1].from);
        Self { week, exc: if sorted { list } else { disjoint(list) }, idle: false }
    }

    /// The day after `d` that may hold working time: a stretch with none (a long shutdown, the weeks
    /// between exception days of an idle calendar) is crossed in one step. None past the horizon.
    /// `busy`: `d` has working time (so it is in no such stretch; the next day is looked at as it comes).
    fn fwd(&self, d: NaiveDate, busy: bool) -> Option<NaiveDate> {
        if busy || self.exc.is_empty() && !self.idle { return next(d) }
        let mut n = dn(d) + 1;
        loop {
            let k = self.exc.partition_point(|e| e.to < n);
            match self.exc.get(k) {
                Some(e) if e.from <= n => if e.wk.iter().all(Vec::is_empty) { n = e.to + 1; continue },
                after => if self.idle { n = after?.from; continue },
            }
            break;
        }
        (n <= HI).then(|| date_of(n * DAY))
    }

    /// The day before `d` that may hold working time (as `fwd`, backwards).
    fn back(&self, d: NaiveDate, busy: bool) -> Option<NaiveDate> {
        if busy || self.exc.is_empty() && !self.idle { return d.pred_opt().filter(|x| dn(*x) >= LO) }
        let mut n = dn(d) - 1;
        loop {
            let k = self.exc.partition_point(|e| e.to < n);
            match self.exc.get(k).filter(|e| e.from <= n) {
                Some(e) => if e.wk.iter().all(Vec::is_empty) { n = e.from - 1; continue },
                None => if self.idle { n = self.exc[k.checked_sub(1)?].to; continue },
            }
            break;
        }
        (n >= LO).then(|| date_of(n * DAY))
    }

    fn exc_at(&self, n: i64) -> Option<&Exc> {
        let k = self.exc.partition_point(|e| e.to < n);
        self.exc.get(k).filter(|e| e.from <= n)
    }

    /// Working only when both calendars work (a task calendar and a person's calendar). It may have
    /// no working time at all (see `works_for`); the scheduler then keeps the task's own calendar and flags it.
    pub fn intersect(&self, o: &WorkCal) -> WorkCal {
        let both = |a: &[(i64, i64)], b: &[(i64, i64)]| -> Iv {
            let mut v = vec![];
            for &(s1, e1) in a { for &(s2, e2) in b { let (s, e) = (s1.max(s2), e1.min(e2)); if e > s { v.push((s, e)) } } }
            union(&mut v);
            v
        };
        let week: [Iv; 7] = std::array::from_fn(|i| both(&self.week[i], &o.week[i]));
        let mut pts: Vec<i64> = self.exc.iter().chain(&o.exc).flat_map(|e| [e.from, e.to + 1]).collect();
        pts.sort_unstable();
        pts.dedup();
        let mut exc: Vec<Exc> = vec![];
        for w in pts.windows(2) {
            let (a, b) = (self.exc_at(w[0]), o.exc_at(w[0]));
            if a.is_none() && b.is_none() { continue }
            let wk: [Iv; 7] = std::array::from_fn(|k| both(a.map_or(&self.week[k], |e| &e.wk[k]), b.map_or(&o.week[k], |e| &e.wk[k])));
            match exc.last_mut() {
                Some(l) if l.to + 1 == w[0] && l.wk == wk => l.to = w[1] - 1,
                _ => exc.push(Exc { from: w[0], to: w[1] - 1, wk }),
            }
        }
        let idle = week.iter().all(Vec::is_empty);
        WorkCal { week, exc, idle }
    }

    /// Does the calendar hold at least `need` working minutes (at least one) between `a` and `b`?
    pub fn works_for(&self, a: i64, b: i64, need: i64) -> bool { self.between(a, b) >= need.max(1) }

    pub fn day(&self, d: NaiveDate) -> &[(i64, i64)] {
        let n = dn(d);
        let w = wd(n);
        if self.exc.is_empty() { return &self.week[w] }
        self.exc_at(n).map_or(&self.week[w], |e| &e.wk[w])
    }

    pub fn is_work_day(&self, d: NaiveDate) -> bool {
        !self.day(d).is_empty()
    }

    /// Moves forward `w` working minutes from `t`. A positive move can end exactly at the end of a shift.
    pub fn add(&self, t: i64, mut w: i64) -> i64 {
        if w <= 0 {
            return if w == 0 { t } else { self.sub(t, -w) };
        }
        let (mut d, mut m) = (date_of(t), t.rem_euclid(DAY));
        loop {
            let iv = self.day(d);
            for &(s, e) in iv {
                if e <= m {
                    continue;
                }
                let st = s.max(m);
                if w <= e - st {
                    return at(d) + st + w;
                }
                w -= e - st;
            }
            let Some(x) = self.fwd(d, !iv.is_empty()) else { return (at(hi()) + DAY).max(t) };
            (d, m) = (x, 0);
        }
    }

    /// Moves back `w` working minutes from `t`.
    pub fn sub(&self, t: i64, mut w: i64) -> i64 {
        if w <= 0 {
            return if w == 0 { t } else { self.add(t, -w) };
        }
        let (mut d, mut m) = (date_of(t), t.rem_euclid(DAY));
        loop {
            let iv = self.day(d);
            for &(s, e) in iv.iter().rev() {
                if s >= m {
                    continue;
                }
                let en = e.min(m);
                if w <= en - s {
                    return at(d) + en - w;
                }
                w -= en - s;
            }
            let Some(x) = self.back(d, !iv.is_empty()) else { return at(lo()).min(t) };
            (d, m) = (x, DAY);
        }
    }

    /// Working minutes in [a, b); negative when b is before a. Long spans count whole weeks at
    /// once and then correct for the exception days inside them.
    pub fn between(&self, a: i64, b: i64) -> i64 {
        if b < a {
            return -self.between(b, a);
        }
        let (a, b) = (a.clamp(LO * DAY, (HI + 1) * DAY), b.clamp(LO * DAY, (HI + 1) * DAY));
        if b - a > 28 * DAY {
            // [a, w0) and [w1, b) day by day; [w0, w1) as whole weeks starting on a Monday.
            let first = a.div_euclid(DAY) + 1;
            let w0 = (first + (7 - (first + 3).rem_euclid(7)) % 7) * DAY;
            let w1 = w0 + (b - w0).div_euclid(7 * DAY) * 7 * DAY;
            let week: i64 = self.week.iter().map(|iv| mins(iv)).sum();
            // Exception days inside: their own hours instead of the usual ones, weekday by weekday.
            let (d0, d1) = (w0 / DAY, w1 / DAY);
            let k = self.exc.partition_point(|e| e.to < d0);
            let fix: i64 = self.exc[k..].iter().take_while(|e| e.from < d1).map(|e| {
                let n = weekdays(e.from.max(d0), (e.to + 1).min(d1));
                (0..7).map(|w| n[w] * (mins(&e.wk[w]) - mins(&self.week[w]))).sum::<i64>()
            }).sum();
            return self.between(a, w0) + (w1 - w0) / (7 * DAY) * week + fix + self.between(w1, b);
        }
        let (mut d, last) = (date_of(a), date_of(b));
        let mut n = 0;
        while d <= last {
            let base = at(d);
            for &(s, e) in self.day(d) {
                n += ((base + e).min(b) - (base + s).max(a)).max(0);
            }
            let Some(x) = next(d) else { break };
            d = x;
        }
        n
    }

    /// The next instant at or after `t` that is working time.
    pub fn next_start(&self, t: i64) -> i64 {
        let (mut d, mut m) = (date_of(t), t.rem_euclid(DAY));
        loop {
            let iv = self.day(d);
            if let Some(&(s, _)) = iv.iter().find(|&&(_, e)| m < e) {
                return at(d) + s.max(m);
            }
            let Some(x) = self.fwd(d, !iv.is_empty()) else { return (at(hi()) + DAY).max(t) };
            (d, m) = (x, 0);
        }
    }

    /// The last instant at or before `t` that ends working time.
    pub fn prev_end(&self, t: i64) -> i64 {
        let (mut d, mut m) = (date_of(t), t.rem_euclid(DAY));
        if m == 0 {
            let Some(x) = self.back(d, false) else { return at(lo()).min(t) };
            (d, m) = (x, DAY);
        }
        loop {
            let iv = self.day(d);
            if let Some(&(_, e)) = iv.iter().rev().find(|&&(s, _)| m > s) {
                return at(d) + e.min(m);
            }
            let Some(x) = self.back(d, !iv.is_empty()) else { return at(lo()).min(t) };
            (d, m) = (x, DAY);
        }
    }

    /// Is `t` inside working time or exactly at the end of a shift?
    pub fn in_or_end(&self, t: i64) -> bool {
        let (d, m) = (date_of(t), t.rem_euclid(DAY));
        self.day(d).iter().any(|&(s, e)| m >= s && m <= e) || (m == 0 && d.pred_opt().is_some_and(|x| self.day(x).last().is_some_and(|&(_, e)| e == DAY)))
    }

    /// End of the working day `d` (or of the last working day before it).
    pub fn end_of(&self, d: NaiveDate) -> i64 {
        self.prev_end(at(d) + DAY)
    }

    /// End of the working day `d`, or of the next working day when `d` is a day off (a finish no
    /// earlier than a Saturday is a finish on Monday, as a start no earlier than it starts Monday).
    pub fn end_on_or_after(&self, d: NaiveDate) -> i64 {
        let next = d.iter_days().take(400).find(|&x| self.day_minutes(x) > 0).unwrap_or(d);
        self.end_of(next)
    }

    /// The working time as the 4D file writes it: the week (Monday first), and the exception days that
    /// fall in `from..=to` as (first, last, periods), sorted, never overlapping and clipped to the range;
    /// an exception whose hours differ by weekday (where two calendars meet) is written a day at a time.
    pub fn listed(&self, from: NaiveDate, to: NaiveDate) -> (&[Iv; 7], Vec<Dated<'_>>) {
        let (a, b) = (dn(from), dn(to));
        let mut out: Vec<(i64, i64, Day<'_>)> = vec![];
        let k = self.exc.partition_point(|e| e.to < a);
        for e in self.exc[k..].iter().take_while(|e| e.from <= b) {
            let (s, f) = (e.from.max(a), e.to.min(b));
            let same = e.wk.iter().all(|w| *w == e.wk[0]);
            for n in if same { s..=s } else { s..=f } {
                let (h, last) = (&e.wk[wd(n)][..], if same { f } else { n });
                match out.last_mut() { Some(l) if l.1 + 1 == n && l.2 == h => l.1 = last, _ => out.push((n, last, h)) }
            }
        }
        (&self.week, out.into_iter().map(|(s, f, h)| (date_of(s * DAY), date_of(f * DAY), h)).collect())
    }

    /// Working minutes on day `d`.
    pub fn day_minutes(&self, d: NaiveDate) -> i64 { mins(self.day(d)) }
}
