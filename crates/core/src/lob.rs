//! Locations and the line of balance: a location breakdown (Site › Building A › Level 1 › Zone 1a)
//! that tasks are placed in, and for one level of it a flow line per trade (grouped by resource,
//! activity code or WBS) through each location's start and finish, planned and actual or forecast,
//! with each trade's production rate and the warnings a planner looks for: a following trade catching
//! up with the one ahead, a buffer under the minimum, two trades in one location, a crew leaving and
//! coming back. Aggregated per location and trade, so the window gets lines, never every task.
use crate::{cal::{at, date_of, WorkCal, DAY}, fields::Calc, model::*};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A place in the breakdown: its parent (0 at the top; order among siblings is the list's order), an
/// optional quantity (units, m², m) and an optional chainage (for the time-location view).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Location {
    pub id: u32,
    pub name: String,
    #[serde(skip_serializing_if = "is0")]
    pub parent: u32,
    #[serde(skip_serializing_if = "f0")]
    pub qty: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
}
fn is0(v: &u32) -> bool { *v == 0 }
fn f0(v: &f64) -> bool { *v == 0.0 }

/// The line of balance settings kept in the plan: the level shown (0: the level most tasks are on),
/// the grouping ("" chooses: a Trade/Crew code, else resources, else WBS; "resource", "wbs" or
/// "code:NAME"), the smallest buffer (working days, and locations; 0: not checked), one trade per
/// location at a time, and the longest gap a crew may leave a location for (working days; 0: not checked).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts { pub level: u8, pub group: String, pub buffer_days: f64, pub buffer_locs: u32, pub one_trade: bool, pub gap_days: f64 }
impl Default for Opts { fn default() -> Self { Self { level: 0, group: String::new(), buffer_days: 0.0, buffer_locs: 0, one_trade: false, gap_days: 5.0 } } }
impl Opts {
    fn is_default(&self) -> bool { *self == Self::default() }
    pub fn check(&self) -> Result<(), String> {
        let ok = |x: f64| x.is_finite() && (0.0..=1000.0).contains(&x);
        if !ok(self.buffer_days) || !ok(self.gap_days) { return Err("Buffers and gaps are between 0 and 1000 working days.".into()) }
        if !(self.group.is_empty() || matches!(self.group.as_str(), "resource" | "wbs") || self.group.starts_with("code:")) { return Err(format!("Group by resource, wbs or code:NAME, not {}.", self.group)) }
        Ok(())
    }
}

/// The plan's locations, takt trains and line of balance settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Locations {
    pub list: Vec<Location>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trains: Vec<crate::takt::Train>,
    #[serde(skip_serializing_if = "Opts::is_default")]
    pub opts: Opts,
}
impl Locations { pub fn is_empty(&self) -> bool { self.list.is_empty() && self.trains.is_empty() && self.opts.is_default() } }

/// The breakdown in order: list indices in pre-order (parents before children, siblings as listed),
/// each location's depth (1 at the top) and where each id is in the list.
pub struct Tree { pub order: Vec<usize>, pub depth: Vec<u8>, pub at: HashMap<u32, usize> }
pub fn tree(list: &[Location]) -> Tree {
    let at: HashMap<u32, usize> = list.iter().enumerate().map(|(k, l)| (l.id, k)).collect();
    let mut kids: HashMap<u32, Vec<usize>> = HashMap::new();
    for (k, l) in list.iter().enumerate() { kids.entry(if at.contains_key(&l.parent) && l.parent != l.id { l.parent } else { 0 }).or_default().push(k) }
    let (mut order, mut depth, mut seen) = (Vec::with_capacity(list.len()), vec![0u8; list.len()], vec![false; list.len()]);
    let mut st: Vec<(usize, u8)> = kids.get(&0).map_or(vec![], |v| v.iter().rev().map(|&k| (k, 1)).collect());
    while let Some((k, d)) = st.pop() {
        if std::mem::replace(&mut seen[k], true) { continue }
        order.push(k);
        depth[k] = d;
        if let Some(v) = kids.get(&list[k].id) { st.extend(v.iter().rev().map(|&c| (c, d.saturating_add(1)))) }
    }
    Tree { order, depth, at }
}

/// A location's names from the top, joined by " › ".
pub fn path(list: &[Location], at: &HashMap<u32, usize>, id: u32) -> String {
    let mut v = vec![];
    let mut k = at.get(&id).copied();
    while let Some(i) = k { if v.len() > 64 { break } v.push(list[i].name.as_str()); k = at.get(&list[i].parent).copied().filter(|&j| j != i) }
    v.reverse();
    v.join(" › ")
}

/// Each task's location: its own, or the nearest summary above it that has one.
pub fn task_locs(p: &Project) -> Vec<u32> {
    let mut st: Vec<(u8, u32)> = vec![];
    p.tasks.iter().map(|t| {
        while st.last().is_some_and(|s| s.0 >= t.level) { st.pop(); }
        let l = if t.location != 0 { t.location } else { st.last().map_or(0, |s| s.1) };
        st.push((t.level, l));
        l
    }).collect()
}

/// Each task's chainage from its location (or the nearest location above it with one), for tasks
/// without their own; None when the plan has no locations.
pub fn chainages(p: &Project) -> Option<Vec<Option<(f64, f64)>>> {
    let list = &p.locations.list;
    if list.is_empty() { return None }
    let tr = tree(list);
    let of = |id: u32| { let mut k = tr.at.get(&id).copied(); for _ in 0..64 { let i = k?; let l = &list[i]; match (l.from, l.to) { (Some(a), Some(b)) => return Some((a, b)), (Some(a), None) | (None, Some(a)) => return Some((a, a)), _ => k = tr.at.get(&l.parent).copied() } } None };
    Some(task_locs(p).into_iter().map(|l| if l == 0 { None } else { of(l) }).collect())
}

/// Keeps the breakdown whole: unique ids, parents that exist (no loops), names, tasks and takt zones
/// pointing at locations that exist.
pub fn tidy(p: &mut Project) {
    let l = &mut p.locations;
    if l.list.is_empty() {
        if !l.trains.is_empty() { l.trains.iter_mut().for_each(|t| t.zones.clear()) }
        if p.tasks.iter().any(|t| t.location != 0) { p.tasks.iter_mut().for_each(|t| t.location = 0) }
        return;
    }
    let mut seen = std::collections::HashSet::new();
    l.list.retain(|x| x.id > 0 && seen.insert(x.id));
    for (k, x) in l.list.iter_mut().enumerate() {
        x.name = x.name.trim().chars().take(200).collect();
        if x.name.is_empty() { x.name = format!("Location {}", k + 1) } // i18n
        if !x.qty.is_finite() || x.qty < 0.0 { x.qty = 0.0 }
        for c in [&mut x.from, &mut x.to] { if c.is_some_and(|v| !v.is_finite()) { *c = None } }
        if !seen.contains(&x.parent) || x.parent == x.id { x.parent = 0 }
    }
    // A loop (a location under its own child) is cut where it closes.
    let t = tree(&l.list);
    if t.order.len() < l.list.len() { for (k, d) in t.depth.iter().enumerate() { if *d == 0 { l.list[k].parent = 0 } } }
    for tr in &mut l.trains { tr.zones.retain(|z| seen.contains(z)) }
    for t in &mut p.tasks { if t.location != 0 && !seen.contains(&t.location) { t.location = 0 } }
}

/// The next free location id.
fn next_id(list: &[Location]) -> u32 { list.iter().map(|l| l.id).max().unwrap_or(0) + 1 }

/// Adds a location (id 0, as the last child of its parent) or changes one's name, quantity, unit and
/// chainage (its place is changed by `mv`). Returns its id.
pub fn put(p: &mut Project, mut loc: Location) -> Result<u32, String> {
    let list = &mut p.locations.list;
    loc.name = loc.name.trim().to_string();
    if loc.name.is_empty() { return Err("A location needs a name.".into()) }
    if !loc.qty.is_finite() || loc.qty < 0.0 { return Err("A quantity is a number of 0 or more.".into()) }
    if loc.id == 0 {
        if loc.parent != 0 && !list.iter().any(|l| l.id == loc.parent) { return Err(format!("There is no location {}.", loc.parent)) }
        if list.len() >= 100_000 { return Err("A plan holds at most 100,000 locations.".into()) }
        loc.id = next_id(list);
        let id = loc.id;
        list.push(loc);
        return Ok(id);
    }
    let x = list.iter_mut().find(|l| l.id == loc.id).ok_or(format!("There is no location {}.", loc.id))?;
    (x.name, x.qty, x.unit, x.from, x.to) = (loc.name, loc.qty, loc.unit.trim().to_string(), loc.from, loc.to);
    Ok(loc.id)
}

/// Moves a location (with what is under it) to be a child of `parent` (0: the top), just before its
/// sibling `before`, or last.
pub fn mv(p: &mut Project, id: u32, parent: u32, before: Option<u32>) -> Result<(), String> {
    let list = &mut p.locations.list;
    let k = list.iter().position(|l| l.id == id).ok_or(format!("There is no location {id}."))?;
    if parent != 0 {
        let at: HashMap<u32, usize> = list.iter().enumerate().map(|(k, l)| (l.id, k)).collect();
        let mut q = at.get(&parent).copied().ok_or(format!("There is no location {parent}."))?;
        for _ in 0..list.len() { if list[q].id == id { return Err("A location cannot go under itself or a location under it.".into()) } match at.get(&list[q].parent) { Some(&j) => q = j, None => break } }
    }
    let mut x = list.remove(k);
    x.parent = parent;
    let to = before.and_then(|b| list.iter().position(|l| l.id == b && l.parent == parent)).or_else(|| list.iter().rposition(|l| l.parent == parent).map(|j| j + 1)).unwrap_or(list.len());
    list.insert(to, x);
    Ok(())
}

/// Deletes locations and everything under them; their tasks lose the location.
pub fn delete(p: &mut Project, ids: &[u32]) {
    let list = &p.locations.list;
    let mut gone: std::collections::HashSet<u32> = ids.iter().copied().collect();
    loop { let n = gone.len(); for l in list { if gone.contains(&l.parent) { gone.insert(l.id); } } if gone.len() == n { break } }
    p.locations.list.retain(|l| !gone.contains(&l.id));
    for t in &mut p.tasks { if gone.contains(&t.location) { t.location = 0 } }
    for tr in &mut p.locations.trains { tr.zones.retain(|z| !gone.contains(z)) }
}

/// Puts tasks in a location (0: none).
pub fn assign(p: &mut Project, uids: &[u32], loc: u32) -> Result<usize, String> {
    if loc != 0 && !p.locations.list.iter().any(|l| l.id == loc) { return Err(format!("There is no location {loc}.")) }
    let set: std::collections::HashSet<u32> = uids.iter().copied().collect();
    let mut n = 0;
    for t in p.tasks.iter_mut().filter(|t| set.contains(&t.uid)) { t.location = loc; n += 1 }
    Ok(n)
}

/// "Use code X as locations": a location for each value of the code (in the code's order, then any
/// value only tasks use), under `parent`, reusing one of the same name there; every task with a
/// value goes in its location. Returns (locations added, tasks placed).
pub fn from_code(p: &mut Project, code: &str, parent: u32) -> Result<(usize, usize), String> {
    let name = p.codes.iter().find(|c| c.name.eq_ignore_ascii_case(code)).map(|c| c.name.clone()).or_else(|| p.tasks.iter().find_map(|t| t.codes.keys().find(|k| k.eq_ignore_ascii_case(code)).cloned())).ok_or(format!("There is no activity code called {code}."))?;
    if parent != 0 && !p.locations.list.iter().any(|l| l.id == parent) { return Err(format!("There is no location {parent}.")) }
    let mut vals: Vec<String> = p.codes.iter().find(|c| c.name == name).map_or(vec![], |c| c.values.iter().map(|v| v.value.clone()).collect());
    for t in &p.tasks { if let Some(v) = t.codes.get(&name) { if !vals.contains(v) { vals.push(v.clone()) } } }
    let mut ids = HashMap::new();
    let mut added = 0;
    for v in vals.iter().filter(|v| !v.trim().is_empty()) {
        let id = match p.locations.list.iter().find(|l| l.parent == parent && l.name == v.trim()) { Some(l) => l.id, None => { added += 1; put(p, Location { name: v.clone(), parent, ..Default::default() })? } };
        ids.insert(v.clone(), id);
    }
    let mut n = 0;
    for t in &mut p.tasks { if let Some(&id) = t.codes.get(&name).and_then(|v| ids.get(v)) { t.location = id; n += 1 } }
    Ok((added, n))
}

/// A location row of the chart (bottom to top), with its quantity.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Row { pub id: u32, pub name: String, pub path: String, pub qty: f64, pub unit: String }

/// A trade's work in one location: planned (baseline 0 when its tasks have one, else the schedule)
/// and now (actual where recorded, forecast for the rest); its progress; the first task (to open).
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Cell { pub row: usize, pub start: i64, pub finish: i64, pub plan_start: i64, pub plan_finish: i64, pub tasks: usize, pub pct: f64, pub started: bool, pub done: bool, pub uid: u32, /** Its tasks (the first 50), for warnings. */ #[serde(skip)] pub uids: Vec<u32> }

/// A flow line: one trade (crew) through the locations, in the order it works them.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Line {
    pub key: String,
    pub name: String,
    /// A code value's colour (hex), else empty (the window picks one).
    pub color: String,
    pub cells: Vec<Cell>,
    pub start: i64,
    pub finish: i64,
    pub plan_start: i64,
    pub plan_finish: i64,
    /// What it produces: the locations' quantity in `unit` when every one it works has one, else locations.
    pub total: f64,
    pub unit: String,
    /// Production rates (per working day): planned, now (actual and forecast), and achieved so far.
    pub rate_plan: Option<f64>,
    pub rate_now: Option<f64>,
    pub rate_actual: Option<f64>,
    pub tasks: usize,
}

/// A warning: kind converge (a following trade catches up with the one ahead), cross (it passes it),
/// buffer (under the minimum), shared (two trades in one location at once), gap (a crew leaves and
/// comes back); the line, the other line, the location row, when, how much (days or locations), how
/// many locations show it, its text and the tasks.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Warn { pub kind: String, pub line: usize, pub other: Option<usize>, pub row: usize, pub at: i64, pub value: f64, pub count: usize, pub text: String, pub uids: Vec<u32> }

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Lob {
    /// The level shown, and each level with how many locations it has.
    pub level: u8,
    pub levels: Vec<(u8, usize)>,
    /// The grouping used, and those the plan offers (key, name).
    pub group: String,
    pub groups: Vec<(String, String)>,
    pub rows: Vec<Row>,
    pub lines: Vec<Line>,
    pub warnings: Vec<Warn>,
    /// Warnings past the first 500, not listed.
    pub more: usize,
    pub start: i64,
    pub finish: i64,
    pub status: Option<i64>,
    pub today: i64,
    /// Whether the planned lines come from a baseline.
    pub baseline: bool,
    /// Tasks (not summaries) in a location at this level or below; without a location; above the
    /// level; without a group (no resource, top-level, no code value); lines past the 40 drawn;
    /// locations past the 300 drawn at the level.
    pub tasks: usize,
    pub missing: usize,
    pub above: usize,
    pub ungrouped: usize,
    pub hidden: usize,
    pub hidden_rows: usize,
    pub opts: Opts,
}

/// The most lines drawn (those with the most tasks), locations drawn at a level (the first in order)
/// and warnings listed: the window gets at most 40 × 300 cells, whatever the plan's size.
pub const MAX_LINES: usize = 40;
pub const MAX_ROWS: usize = 300;
const MAX_WARN: usize = 500;

/// The groupings the plan offers: resource, WBS and each activity code.
pub fn groups(p: &Project) -> Vec<(String, String)> {
    let mut v = vec![("resource".to_string(), "Resource".to_string()), ("wbs".into(), "WBS".into())]; // i18n
    v.extend(p.codes.iter().map(|c| (format!("code:{}", c.name), c.name.clone())));
    v
}

/// The project calendar's working days from `a` to `b` (negative when b is first).
fn wd(pc: &WorkCal, dm: f64, a: i64, b: i64) -> f64 { pc.between(a, b) as f64 / dm }
fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }

/// The line of balance of the plan at the settings `o`.
pub fn lob(c: &Calc, o: &Opts) -> Lob {
    let (p, s) = (c.p, &c.s);
    let list = &p.locations.list;
    let tr = tree(list);
    let pc = WorkCal::new(p.cal(None));
    let dm = p.day_min.max(1) as f64;
    let fmt = |t: i64| date_of(t).format(&c.fmt).to_string();
    let mut out = Lob { status: p.status.map(at), today: at(c.today), groups: groups(p), opts: o.clone(), ..Default::default() };
    let locs = task_locs(p);
    let leaf = |i: usize| !s.summary[i] && !s.off[i] && (p.tasks[i].dur > 0 || s.ef[i] > s.es[i]);
    // The levels, and the one shown: as asked, else the level most tasks are on (the deeper on a tie).
    let maxd = tr.depth.iter().copied().max().unwrap_or(0);
    out.levels = (1..=maxd).map(|d| (d, tr.depth.iter().filter(|&&x| x == d).count())).collect();
    let mut on = vec![0usize; maxd as usize + 1];
    for (i, &l) in locs.iter().enumerate() { if l != 0 && leaf(i) { if let Some(&k) = tr.at.get(&l) { on[tr.depth[k] as usize] += 1 } } }
    // Automatic: the level most tasks are on, or the deepest above it with at most MAX_ROWS locations.
    let count = |d: u8| tr.depth.iter().filter(|&&x| x == d).count();
    let level = if o.level > 0 { o.level.min(maxd) } else {
        let best = (1..=maxd).max_by_key(|&d| (on[d as usize], d)).unwrap_or(0);
        if count(best) <= MAX_ROWS { best } else { (1..best).rev().find(|&d| count(d) <= MAX_ROWS).unwrap_or(1) }
    };
    out.level = level;
    // The rows: the locations at the level, in the breakdown's order; each location's row (its ancestor at the level).
    let mut row_of: HashMap<u32, usize> = HashMap::new();
    for &k in tr.order.iter().filter(|&&k| tr.depth[k] == level) {
        // Past MAX_ROWS a location is counted, not drawn (usize::MAX marks it).
        if out.rows.len() >= MAX_ROWS { out.hidden_rows += 1; row_of.insert(list[k].id, usize::MAX); continue }
        row_of.insert(list[k].id, out.rows.len());
        out.rows.push(Row { id: list[k].id, name: list[k].name.clone(), path: path(list, &tr.at, list[k].id), qty: list[k].qty, unit: list[k].unit.clone() });
    }
    for &k in &tr.order { if tr.depth[k] > level { let mut q = k; while tr.depth[q] > level { match tr.at.get(&list[q].parent) { Some(&j) => q = j, None => break } } if let Some(&r) = row_of.get(&list[q].id) { row_of.insert(list[k].id, r); } } }
    // The grouping: as asked, else a Trade or Crew code, else resources when most tasks have one, else WBS.
    let group = if !o.group.is_empty() { o.group.clone() } else if let Some(cd) = p.codes.iter().find(|c| ["trade", "crew", "discipline"].contains(&c.name.to_lowercase().as_str()) && p.tasks.iter().any(|t| t.codes.contains_key(&c.name))) { format!("code:{}", cd.name) } else {
        let (n, r) = (0..p.tasks.len()).filter(|&i| locs[i] != 0 && leaf(i)).fold((0, 0), |a, i| (a.0 + 1, a.1 + p.tasks[i].res.iter().any(|x| p.res_idx(x.res).is_some_and(|k| p.resources[k].kind == ResKind::Work)) as usize));
        if n > 0 && r * 2 >= n { "resource".into() } else { "wbs".into() }
    };
    out.group = group.clone();
    let code = group.strip_prefix("code:").map(String::from);
    let colors: HashMap<&str, &str> = code.as_ref().and_then(|k| p.codes.iter().find(|c| &c.name == k)).map_or(HashMap::new(), |d| d.values.iter().map(|v| (v.value.as_str(), v.color.as_str())).collect());
    let res_at: HashMap<u32, usize> = p.resources.iter().enumerate().map(|(k, r)| (r.uid, k)).collect();
    // One pass: each leaf task's line and row, gathered per line and row.
    struct Acc { s: i64, f: i64, ps: i64, pf: i64, n: usize, bl: usize, pct: f64, started: bool, done: bool, uids: Vec<u32> }
    let mut keys: HashMap<String, usize> = HashMap::new();
    let mut lines: Vec<(String, String, String)> = vec![];
    let mut cells: HashMap<(usize, usize), Acc> = HashMap::new();
    let mut parent: Vec<(u8, usize)> = vec![];
    for (i, t) in p.tasks.iter().enumerate() {
        while parent.last().is_some_and(|x| x.0 >= t.level) { parent.pop(); }
        if s.summary[i] { parent.push((t.level, i)); continue }
        if !leaf(i) { continue }
        let Some(&k) = tr.at.get(&locs[i]).filter(|_| locs[i] != 0) else { out.missing += 1; continue };
        let Some(&row) = row_of.get(&list[k].id) else { out.above += 1; continue };
        if row == usize::MAX { continue }
        let g = match (group.as_str(), &code) {
            (_, Some(cn)) => t.codes.get(cn).filter(|v| !v.is_empty()).map(|v| (v.clone(), v.clone())),
            ("resource", _) => t.res.iter().filter_map(|a| res_at.get(&a.res).map(|&r| (a, r))).filter(|(_, r)| p.resources[*r].kind == ResKind::Work).max_by(|a, b| a.0.units.total_cmp(&b.0.units)).map(|(_, r)| (format!("r{}", p.resources[r].uid), p.resources[r].name.clone())),
            _ => parent.last().map(|&(_, j)| (format!("w{}", p.tasks[j].uid), p.tasks[j].name.clone())),
        };
        let Some((key, name)) = g else { out.ungrouped += 1; continue };
        out.tasks += 1;
        let li = *keys.entry(key.clone()).or_insert_with(|| { lines.push((key.clone(), name.clone(), colors.get(key.as_str()).map_or(String::new(), |c| c.to_string()))); lines.len() - 1 });
        let (es, ef) = (s.es[i], s.ef[i].max(s.es[i]));
        let (ps, pf) = t.bls.get(&0).map_or((es, ef), |b| (b.start, b.finish.max(b.start)));
        let a = cells.entry((li, row)).or_insert(Acc { s: es, f: ef, ps, pf, n: 0, bl: 0, pct: 0.0, started: false, done: true, uids: vec![] });
        if a.uids.len() < 50 { a.uids.push(t.uid) }
        (a.s, a.f, a.ps, a.pf) = (a.s.min(es), a.f.max(ef), a.ps.min(ps), a.pf.max(pf));
        a.n += 1;
        a.bl += t.bls.contains_key(&0) as usize;
        a.pct += c.pct[i].min(100) as f64;
        a.started |= t.act_start.is_some() || t.pct > 0.0;
        a.done &= t.act_finish.is_some() || t.pct >= 100.0;
    }
    out.baseline = cells.values().any(|a| a.bl > 0);
    // Cells per line; a cell without a baseline on all its tasks plans on the schedule.
    let mut per: Vec<Vec<Cell>> = vec![vec![]; lines.len()];
    for ((li, row), a) in cells {
        let (ps, pf) = if a.bl == a.n { (a.ps, a.pf) } else { (a.s, a.f) };
        per[li].push(Cell { row, start: a.s, finish: a.f, plan_start: ps, plan_finish: pf, tasks: a.n, pct: r2(a.pct / a.n as f64), started: a.started, done: a.done, uid: a.uids[0], uids: a.uids });
    }
    // The lines with the most tasks (at most MAX_LINES), in the order they start work.
    let mut idx: Vec<usize> = (0..lines.len()).collect();
    idx.sort_by_key(|&k| (std::cmp::Reverse(per[k].iter().map(|c| c.tasks).sum::<usize>()), k));
    out.hidden = idx.len().saturating_sub(MAX_LINES);
    idx.truncate(MAX_LINES);
    for k in idx {
        let mut cs = std::mem::take(&mut per[k]);
        cs.sort_by_key(|c| (c.start, c.row));
        let (key, name, color) = lines[k].clone();
        let (start, finish) = (cs.iter().map(|c| c.start).min().unwrap_or(0), cs.iter().map(|c| c.finish).max().unwrap_or(0));
        let (plan_start, plan_finish) = (cs.iter().map(|c| c.plan_start).min().unwrap_or(0), cs.iter().map(|c| c.plan_finish).max().unwrap_or(0));
        let qty = cs.iter().all(|c| out.rows[c.row].qty > 0.0) && cs.iter().all(|c| out.rows[c.row].unit == out.rows[cs[0].row].unit);
        let amount = |c: &Cell| if qty { out.rows[c.row].qty } else { 1.0 };
        let total: f64 = cs.iter().map(amount).sum();
        let rate = |a: i64, b: i64, x: f64| { let d = wd(&pc, dm, a, b); (d > 0.0).then(|| r2(x / d)) };
        let mut rate_actual = None;
        if cs.iter().any(|c| c.started) {
            let done: f64 = cs.iter().map(|c| amount(c) * if c.done { 1.0 } else { c.pct / 100.0 }).sum();
            let first = cs.iter().filter(|c| c.started).map(|c| c.start).min().unwrap_or(start);
            let end = if cs.iter().all(|c| c.done) { finish } else { out.status.map_or(out.today, |x| x + DAY).max(first) };
            rate_actual = rate(first, end, done);
        }
        let n = cs.iter().map(|c| c.tasks).sum();
        out.lines.push(Line { key, name, color, rate_plan: rate(plan_start, plan_finish, total), rate_now: rate(start, finish, total), rate_actual, total, unit: if qty { out.rows[cs[0].row].unit.clone() } else { "locations".into() }, cells: cs, start, finish, plan_start, plan_finish, tasks: n }); // i18n
    }
    out.lines.sort_by_key(|l| (l.start, l.name.clone()));
    out.start = out.lines.iter().map(|l| l.start.min(l.plan_start)).min().unwrap_or(s.start);
    out.finish = out.lines.iter().map(|l| l.finish.max(l.plan_finish)).max().unwrap_or(s.finish);
    out.warnings = warnings(&out, &pc, dm, &fmt);
    if out.warnings.len() > MAX_WARN { out.more = out.warnings.len() - MAX_WARN; out.warnings.truncate(MAX_WARN) }
    out
}


fn warnings(o: &Lob, pc: &WorkCal, dm: f64, fmt: &dyn Fn(i64) -> String) -> Vec<Warn> {
    let mut w: Vec<Warn> = vec![];
    // Each line's cell in each row, found at once.
    let at: Vec<Vec<u32>> = o.lines.iter().map(|l| { let mut v = vec![u32::MAX; o.rows.len()]; for (k, c) in l.cells.iter().enumerate() { v[c.row] = k as u32 } v }).collect();
    let cell = |k: usize, r: usize| at[k].get(r).filter(|&&x| x != u32::MAX).map(|&x| &o.lines[k].cells[x as usize]);
    let name = |r: usize| o.rows[r].name.clone();
    let pt = |w: &mut Warn, lines: &[usize]| { w.uids = lines.iter().filter_map(|&k| cell(k, w.row)).flat_map(|x| x.uids.iter().copied()).take(50).collect(); };
    // Each line against the one that starts before it: where it catches up, passes it, or leaves too small a buffer.
    for b in 1..o.lines.len() {
        let (la, lb) = (&o.lines[b - 1], &o.lines[b]);
        let mut found: [Option<Warn>; 3] = [None, None, None];
        for (pos, ca) in la.cells.iter().enumerate() {
            let Some(cb) = cell(b, ca.row) else { continue };
            let (kind, k, value) = if cb.start < ca.start { ("cross", 1, wd(pc, dm, cb.start, ca.start)) } else if cb.start < ca.finish { ("converge", 0, wd(pc, dm, cb.start, ca.finish)) } else {
                let gap = wd(pc, dm, ca.finish, cb.start);
                // How many locations the trade ahead is ahead by when this one arrives.
                let ahead = la.cells.partition_point(|x| x.start <= cb.start) as f64 - pos as f64 - 1.0;
                if o.opts.buffer_days > 0.0 && gap < o.opts.buffer_days - 1e-9 { ("buffer", 2, gap) } else if o.opts.buffer_locs > 0 && ahead < o.opts.buffer_locs as f64 { ("buffer", 2, ahead) } else { continue }
            };
            match &mut found[k] { Some(x) => x.count += 1, None => found[k] = Some(Warn { kind: kind.into(), line: b, other: Some(b - 1), row: ca.row, at: cb.start, value: r2(value), count: 1, ..Default::default() }) }
        }
        for mut x in found.into_iter().flatten() {
            let more = if x.count > 1 { format!(" ({} locations)", x.count) } else { String::new() }; // i18n
            x.text = match x.kind.as_str() {
                "converge" => format!("{} catches up with {} at {} on {}{more}", lb.name, la.name, name(x.row), fmt(x.at)), // i18n
                "cross" => format!("{} passes {} at {} on {}{more}", lb.name, la.name, name(x.row), fmt(x.at)), // i18n
                _ => format!("Buffer between {} and {} under the minimum at {} on {}{more}", la.name, lb.name, name(x.row), fmt(x.at)), // i18n
            };
            pt(&mut x, &[b - 1, b]);
            w.push(x);
        }
    }
    // One trade at a time: any two lines in a location at once (the first location of each pair, with the count).
    if o.opts.one_trade {
        let mut pairs: HashMap<(usize, usize), usize> = HashMap::new();
        for r in 0..o.rows.len() {
            let mut v: Vec<(i64, i64, usize)> = (0..o.lines.len()).filter_map(|k| cell(k, r).map(|x| (x.start, x.finish, k))).collect();
            v.sort();
            for j in 1..v.len() { for i in 0..j { if v[j].0 < v[i].1 {
                let key = (v[i].2.min(v[j].2), v[i].2.max(v[j].2));
                match pairs.get(&key) { Some(&n) => w[n].count += 1, None => {
                    let (a, b) = (&o.lines[v[i].2], &o.lines[v[j].2]);
                    let mut x = Warn { kind: "shared".into(), line: v[j].2, other: Some(v[i].2), row: r, at: v[j].0, value: r2(wd(pc, dm, v[j].0, v[i].1.min(v[j].1))), count: 1, text: format!("{} and {} both in {} from {}", a.name, b.name, name(r), fmt(v[j].0)), uids: vec![] }; // i18n
                    pt(&mut x, &[v[i].2, v[j].2]);
                    pairs.insert(key, w.len()); w.push(x);
                } }
            } } }
        }
    }
    // A crew leaving and coming back: a gap between two locations in a row of its work longer than allowed.
    if o.opts.gap_days > 0.0 {
        for (k, l) in o.lines.iter().enumerate() {
            for p in l.cells.windows(2) {
                let g = wd(pc, dm, p[0].finish, p[1].start);
                if g > o.opts.gap_days + 1e-9 {
                    let mut x = Warn { kind: "gap".into(), line: k, other: None, row: p[1].row, at: p[1].start, value: r2(g), count: 1, text: format!("{} leaves after {} and comes back at {} {} working days later", l.name, name(p[0].row), name(p[1].row), r2(g)), uids: vec![] }; // i18n
                    pt(&mut x, &[k]);
                    w.push(x);
                }
            }
        }
    }
    w.sort_by_key(|x| (x.at, x.row));
    w
}

/// What if a line's production rate changes: the trade's remaining locations, in its order, each taking
/// its time scaled to the new rate, starting as long after the previous one as now; a read-only estimate.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct WhatIf { pub line: String, pub rate_now: Option<f64>, pub rate: f64, pub finish_now: i64, pub finish: i64, pub days: f64, pub cells: Vec<(usize, i64, i64)>, pub catches_up: Option<(usize, i64)>, pub text: String }

pub fn whatif(c: &Calc, o: &Opts, key: &str, rate: f64) -> Result<WhatIf, String> {
    if !rate.is_finite() || rate <= 0.0 { return Err("A production rate is a number above 0.".into()) }
    let l = lob(c, o);
    let k = l.lines.iter().position(|x| x.key == key || x.name == key).ok_or(format!("No line {key}."))?;
    let line = &l.lines[k];
    let now = line.rate_now.ok_or("This trade has no length of work to change.")?;
    let pc = WorkCal::new(c.p.cal(None));
    let dm = c.p.day_min.max(1) as f64;
    let f = now / rate;
    let status = l.status.map(|x| x + DAY);
    let mut cells = vec![];
    let mut prev: Option<(i64, i64)> = None; // (old finish, new finish)
    for x in &line.cells {
        let (s, e) = if x.done { (x.start, x.finish) } else {
            let s = match prev { Some((of, nf)) if !x.started => pc.next_start(pc.add(nf, pc.between(of, x.start).max(0))), _ => x.start };
            // Work under way keeps what is done by the status date; only the rest changes speed.
            let from = if x.started { status.map_or(x.start, |t| t.max(x.start)).min(x.finish) } else { x.start };
            (s, pc.add(if x.started { from } else { s }, (pc.between(from, x.finish) as f64 * f).round() as i64))
        };
        cells.push((x.row, s, e));
        prev = Some((x.finish, e));
    }
    let finish = cells.iter().map(|c| c.2).max().unwrap_or(line.finish);
    let catches_up = (k > 0).then(|| &l.lines[k - 1]).and_then(|a| cells.iter().find(|(r, s, _)| a.cells.iter().any(|y| y.row == *r && *s < y.finish)).map(|&(r, s, _)| (r, s)));
    let fmt = |t: i64| date_of(t).format(&c.fmt).to_string();
    let days = r2(wd(&pc, dm, line.finish, finish));
    let mut text = format!("{} at {} {} a day: finish {} ({:+} working days)", line.name, r2(rate), line.unit, fmt((finish - 1).max(0)), days);
    if let Some((r, s)) = catches_up { text += &format!("; catches up with {} at {} on {}", l.lines[k - 1].name, l.rows[r].name, fmt(s)) }
    Ok(WhatIf { line: line.key.clone(), rate_now: Some(now), rate, finish_now: line.finish, finish, days, cells, catches_up, text })
}

/// The Locations dialog's view: the breakdown in order with each location's depth, path and tasks
/// (its own and under it), the codes that could become locations, the trains and the settings.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct LocRow { pub id: u32, pub name: String, pub parent: u32, pub depth: u8, pub path: String, pub qty: f64, pub unit: String, pub from: Option<f64>, pub to: Option<f64>, pub tasks: usize, pub start: Option<i64>, pub finish: Option<i64>, pub pct: Option<f64> }
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct View { pub rows: Vec<LocRow>, pub codes: Vec<String>, pub trains: Vec<crate::takt::Train>, pub opts: Opts, pub resources: Vec<String>, pub placed: usize, pub tasks: usize }

pub fn view(c: &Calc) -> View {
    let (p, s) = (c.p, &c.s);
    let list = &p.locations.list;
    let tr = tree(list);
    let locs = task_locs(p);
    let mut agg: Vec<(usize, i64, i64, f64)> = vec![(0, i64::MAX, i64::MIN, 0.0); list.len()];
    let (mut placed, mut tasks) = (0, 0);
    for (i, &l) in locs.iter().enumerate() {
        if s.summary[i] || s.off[i] { continue }
        tasks += 1;
        let Some(&k0) = tr.at.get(&l).filter(|_| l != 0) else { continue };
        placed += 1;
        let mut k = Some(k0);
        for _ in 0..64 { let Some(q) = k else { break }; let a = &mut agg[q]; a.0 += 1; a.1 = a.1.min(s.es[i]); a.2 = a.2.max(s.ef[i]); a.3 += c.pct[i].min(100) as f64; k = tr.at.get(&list[q].parent).copied() }
    }
    let rows = tr.order.iter().map(|&k| { let (l, a) = (&list[k], agg[k]); LocRow { id: l.id, name: l.name.clone(), parent: l.parent, depth: tr.depth[k], path: path(list, &tr.at, l.id), qty: l.qty, unit: l.unit.clone(), from: l.from, to: l.to, tasks: a.0,
        start: (a.0 > 0).then_some(a.1), finish: (a.0 > 0).then_some(a.2), pct: (a.0 > 0).then(|| r2(a.3 / a.0 as f64)) } }).collect();
    let mut codes: Vec<String> = p.codes.iter().map(|c| c.name.clone()).collect();
    for t in p.tasks.iter().take(100_000) { for k in t.codes.keys() { if !codes.contains(k) { codes.push(k.clone()) } } }
    View { rows, codes, trains: p.locations.trains.clone(), opts: p.locations.opts.clone(), resources: p.resources.iter().filter(|r| r.kind == ResKind::Work).map(|r| r.name.clone()).collect(), placed, tasks }
}

/// The line of balance as text (the command line and the report pack's notes).
pub fn text(l: &Lob, fmt: &str) -> String {
    let d = |t: i64| date_of((t - 1).max(0)).format(fmt).to_string();
    let r = |x: Option<f64>| x.map_or("-".to_string(), |v| format!("{v}"));
    let mut o = format!("Line of balance: level {}, {} locations, {} lines (by {}); {} tasks placed, {} without a location.\n", l.level, l.rows.len(), l.lines.len(), l.group, l.tasks, l.missing);
    for x in &l.lines { o += &format!("  {}: {} – {}, rate {} / {} / {} {} a day (planned / now / achieved)\n", x.name, date_of(x.start).format(fmt), d(x.finish), r(x.rate_plan), r(x.rate_now), r(x.rate_actual), x.unit) }
    if l.warnings.is_empty() { o += "No warnings.\n" } else { o += &format!("{} warnings:\n", l.warnings.len() + l.more); for w in &l.warnings { o += &format!("  [{}] {}\n", w.kind, w.text) } }
    o
}
