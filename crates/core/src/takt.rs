//! Takt planning: takt zones (locations), a takt time in working days and a train of trades (wagons),
//! each taking a whole number of takts in every zone, with optional buffer takts after it. Generating
//! the train writes one task per trade and zone, under a summary for the train and one per trade, with
//! links (each trade through the zones in order; the next trade in a zone after this one, plus its
//! buffer), locations, the Trade code and the crew. Generating again updates the same tasks (matched
//! by train, trade and zone), adds and removes what changed, and keeps the actuals of work under way.
use crate::{cal::{at, WorkCal}, model::*};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A trade (wagon) of the train: its duration in takts, crew size and resource, and buffer takts after it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wagon { pub id: u32, pub name: String, pub takts: u32, pub crew: f64, pub res: String, pub buffer: u32 }
impl Default for Wagon { fn default() -> Self { Self { id: 0, name: String::new(), takts: 1, crew: 1.0, res: String::new(), buffer: 0 } } }

/// A takt train: the zones in order (location ids), the takt time (working days), an optional start
/// and the wagons in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Train { pub id: u32, pub name: String, pub zones: Vec<u32>, pub takt: f64, #[serde(skip_serializing_if = "Option::is_none")] pub start: Option<NaiveDate>, pub wagons: Vec<Wagon> }
impl Default for Train { fn default() -> Self { Self { id: 0, name: "Takt train".into(), zones: vec![], takt: 5.0, start: None, wagons: vec![] } } } // i18n

/// The name of the activity code generated tasks carry their trade in.
pub const CODE: &str = "Trade";

pub fn check(p: &Project, t: &Train) -> Result<(), String> {
    if t.name.trim().is_empty() { return Err("A takt train needs a name.".into()) }
    if !(t.takt.is_finite() && t.takt > 0.0 && t.takt <= 365.0) { return Err("The takt time is between 0 and 365 working days.".into()) }
    if t.zones.is_empty() { return Err("Choose the takt zones (locations) the train goes through.".into()) }
    let mut z = HashSet::new();
    for id in &t.zones {
        if !p.locations.list.iter().any(|l| l.id == *id) { return Err(format!("There is no location {id}.")) }
        if !z.insert(id) { return Err("Each zone is in the train once.".into()) }
    }
    if t.wagons.is_empty() || t.wagons.len() > 200 { return Err("A train has 1 to 200 trades.".into()) }
    let (mut names, mut ids) = (HashSet::new(), HashSet::new());
    for w in &t.wagons {
        if w.name.trim().is_empty() { return Err("Each trade needs a name.".into()) }
        if !names.insert(w.name.trim().to_lowercase()) { return Err(format!("Two trades are called {}.", w.name.trim())) }
        if w.id != 0 && !ids.insert(w.id) { return Err("Two trades have the same id.".into()) }
        if w.takts == 0 || w.takts > 100 || w.buffer > 100 { return Err("A trade takes 1 to 100 takts, with 0 to 100 buffer takts.".into()) }
        if !(w.crew.is_finite() && (0.0..=10_000.0).contains(&w.crew)) { return Err("A crew is 0 to 10,000 people.".into()) }
    }
    if t.wagons.len() * t.zones.len() > 200_000 { return Err("A train makes at most 200,000 tasks.".into()) }
    Ok(())
}

/// The takt grid: zones (rows, in order) by takt periods (columns), each cell the wagon working
/// there (its index), -2 a buffer, -1 nothing; when each period starts; the finish; tasks and links made.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Grid { pub zones: Vec<String>, pub wagons: Vec<String>, pub periods: u32, pub cells: Vec<Vec<i32>>, pub starts: Vec<i64>, pub finish: i64, pub tasks: usize, pub links: usize, pub takt_min: i64 }

/// Where each wagon starts in each zone, in takts from the start: after itself in the zone before,
/// and after the wagon before it in this zone and that one's buffer (the links `generate` writes).
fn offsets(t: &Train) -> Vec<Vec<u32>> {
    let (nw, nz) = (t.wagons.len(), t.zones.len());
    let mut o = vec![vec![0u32; nz]; nw];
    for n in 0..nw { for z in 0..nz {
        let a = if z > 0 { o[n][z - 1] + t.wagons[n].takts } else { 0 };
        let b = if n > 0 { o[n - 1][z] + t.wagons[n - 1].takts + t.wagons[n - 1].buffer } else { 0 };
        o[n][z] = a.max(b);
    } }
    o
}

fn takt_min(p: &Project, t: &Train) -> i64 { (t.takt * p.day_min as f64).round().max(1.0) as i64 }

pub fn grid(p: &Project, t: &Train) -> Result<Grid, String> {
    check(p, t)?;
    let o = offsets(t);
    let periods = (0..t.wagons.len()).map(|n| o[n].last().copied().unwrap_or(0) + t.wagons[n].takts).max().unwrap_or(0);
    let mut cells = vec![vec![-1i32; periods as usize]; t.zones.len()];
    for (n, w) in t.wagons.iter().enumerate() { for (z, row) in cells.iter_mut().enumerate() {
        let s = o[n][z] as usize;
        for c in row.iter_mut().skip(s).take(w.takts as usize) { *c = n as i32 }
        for c in row.iter_mut().skip(s + w.takts as usize).take(w.buffer as usize) { if *c == -1 { *c = -2 } }
    } }
    let pc = WorkCal::new(p.cal(None));
    let tm = takt_min(p, t);
    let t0 = pc.next_start(at(t.start.unwrap_or(p.start)));
    let starts: Vec<i64> = (0..periods as i64).map(|k| pc.next_start(pc.add(t0, k * tm))).collect();
    let name = |id: &u32| p.locations.list.iter().find(|l| l.id == *id).map_or(String::new(), |l| l.name.clone());
    let (nw, nz) = (t.wagons.len(), t.zones.len());
    Ok(Grid { zones: t.zones.iter().map(name).collect(), wagons: t.wagons.iter().map(|w| w.name.clone()).collect(), periods, cells, starts, finish: pc.add(t0, periods as i64 * tm), tasks: nw * nz + nw + 1, links: nw * (nz - 1) + (nw - 1) * nz, takt_min: tm })
}

/// What generating did: the train's id, tasks added, updated and removed, started tasks kept although
/// the train no longer has their trade or zone, and links written.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Done { pub train: u32, pub added: usize, pub updated: usize, pub removed: usize, pub kept: usize, pub links: usize }

fn started(t: &Task) -> bool { t.act_start.is_some() || t.act_finish.is_some() || t.pct > 0.0 }

/// Writes (or updates) the train's tasks; the train is kept in the plan.
pub fn generate(p: &mut Project, mut t: Train) -> Result<Done, String> {
    check(p, &t)?;
    t.name = t.name.trim().to_string();
    if t.id == 0 { t.id = p.locations.trains.iter().map(|x| x.id).max().unwrap_or(0) + 1 }
    let mut nw = t.wagons.iter().map(|w| w.id).max().unwrap_or(0);
    for w in &mut t.wagons { w.name = w.name.trim().to_string(); if w.id == 0 { nw += 1; w.id = nw } }
    match p.locations.trains.iter_mut().find(|x| x.id == t.id) { Some(x) => *x = t.clone(), None => p.locations.trains.push(t.clone()) }
    let tm = takt_min(p, &t);
    // New tasks' unique and activity ids, counted on from the plan's.
    let code0 = p.next_code();
    let num0 = code0.strip_prefix(p.id_prefix.as_str()).and_then(|x| x.parse::<u32>().ok());
    let (prefix, step) = (p.id_prefix.clone(), p.id_step.max(1));
    let mut made = 0u32;
    let mut done = Done { train: t.id, ..Default::default() };
    // The train's tasks as they are, out of the plan; where the block goes back.
    let mut old: HashMap<(u32, u32), Task> = HashMap::new();
    let (mut rest, mut first, mut dup) = (Vec::with_capacity(p.tasks.len()), None, vec![]);
    for x in std::mem::take(&mut p.tasks) {
        match x.takt { Some(k) if k.0 == t.id => { first.get_or_insert(rest.len()); if let Some(d) = old.insert((k.1, k.2), x) { dup.push(d) } } _ => rest.push(x) }
    }
    let base = old.get(&(0, 0)).map_or(0, |x| x.level);
    let mut block: Vec<Task> = vec![];
    let mut take = |p: &mut Project, key: (u32, u32), name: String, level: u8| -> Task {
        let mut x = match old.remove(&key) { Some(x) => { done.updated += 1; x } None => {
            done.added += 1;
            let uid = p.next_uid;
            p.next_uid += 1;
            let code = num0.map_or(String::new(), |n| format!("{prefix}{}", n + made * step));
            made += 1;
            Task { uid, code, task_type: p.opts.task_type_default, effort: p.opts.effort_default, ..Default::default() }
        } };
        (x.name, x.level, x.takt) = (name, level, Some((t.id, key.0, key.1)));
        x
    };
    block.push(take(p, (0, 0), t.name.clone(), base));
    let zone_name: HashMap<u32, String> = p.locations.list.iter().map(|l| (l.id, l.name.clone())).collect();
    let mut grid: Vec<Vec<usize>> = vec![];
    for w in &t.wagons {
        block.push(take(p, (w.id, 0), w.name.clone(), base + 1));
        let res = (!w.res.trim().is_empty()).then(|| p.resource(w.res.trim()));
        let mut row = vec![];
        for z in &t.zones {
            let mut x = take(p, (w.id, *z), format!("{} – {}", w.name, zone_name.get(z).map_or("", |s| s.as_str())), base + 2);
            x.location = *z;
            x.codes.insert(CODE.into(), w.name.clone());
            x.manual = false;
            if !started(&x) {
                (x.dur, x.unit, x.elapsed) = (w.takts as i64 * tm, Unit::D, false);
                x.res = res.map_or(vec![], |r| vec![Assign { res: r, units: w.crew, ..Default::default() }]);
            }
            row.push(block.len());
            block.push(x);
        }
        grid.push(row);
    }
    // What the train no longer has: started work stays (under the train), the rest goes.
    let mut gone: HashSet<u32> = HashSet::new();
    let mut left: Vec<Task> = old.into_values().chain(dup).collect();
    left.sort_by_key(|x| x.uid);
    for mut x in left { if started(&x) && x.takt.is_some_and(|k| k.2 != 0) { x.level = base + 1; done.kept += 1; block.push(x) } else { gone.insert(x.uid); done.removed += 1 } }
    // The links: each trade through the zones in order, and each trade after the one before it in a zone (plus its buffer).
    let mine: HashSet<u32> = block.iter().map(|x| x.uid).chain(gone.iter().copied()).collect();
    let link = |pred: u32, lag: i64| Link { pred, kind: LinkType::FS, lag, pct: false, elapsed: false };
    for (n, row) in grid.iter().enumerate() { for (z, &k) in row.iter().enumerate() {
        let mut preds: Vec<Link> = block[k].preds.iter().filter(|l| !mine.contains(&l.pred)).cloned().collect();
        if z > 0 { preds.push(link(block[row[z - 1]].uid, 0)) }
        if n > 0 { preds.push(link(block[grid[n - 1][z]].uid, t.wagons[n - 1].buffer as i64 * tm)) }
        done.links += (z > 0) as usize + (n > 0) as usize;
        block[k].preds = preds;
    } }
    if let (Some(d), Some(&k)) = (t.start, grid.first().and_then(|r| r.first())) { if !started(&block[k]) { (block[k].constraint, block[k].cdate) = (Constraint::SNET, Some(d)) } }
    let at = first.unwrap_or(rest.len());
    rest.splice(at..at, block);
    if !gone.is_empty() { for x in &mut rest { x.preds.retain(|l| !gone.contains(&l.pred)) } }
    p.tasks = rest;
    // The Trade code with a value for each trade.
    let k = match p.codes.iter().position(|c| c.name == CODE) { Some(k) => k, None => { p.codes.push(CodeDef { name: CODE.into(), ..Default::default() }); p.codes.len() - 1 } };
    for w in &t.wagons { if !p.codes[k].values.iter().any(|v| v.value == w.name) { p.codes[k].values.push(CodeValue { value: w.name.clone(), ..Default::default() }) } }
    Ok(done)
}

/// Location ids from a list of ids, names or paths (Level 1 › Zone 2).
pub fn zone_ids(p: &Project, v: &serde_json::Value) -> Result<Vec<u32>, String> {
    let list = &p.locations.list;
    let at: HashMap<u32, usize> = list.iter().enumerate().map(|(k, l)| (l.id, k)).collect();
    v.as_array().ok_or("zones is a list of location ids or names.")?.iter().map(|z| match z.as_u64() {
        Some(n) => Ok(n as u32),
        None => {
            let n = z.as_str().unwrap_or_default().split(['›', '>']).map(str::trim).collect::<Vec<_>>().join(" › ");
            let hit: Vec<u32> = list.iter().filter(|l| l.name.eq_ignore_ascii_case(&n) || crate::lob::path(list, &at, l.id).eq_ignore_ascii_case(&n)).map(|l| l.id).collect();
            match hit.as_slice() { [id] => Ok(*id), [] => Err(format!("There is no location {n}.")), _ => Err(format!("More than one location is called {n}: give its path or id.")) }
        }
    }).collect()
}

/// A train from JSON ({name, zones: ids or names, takt, start, wagons: [{name, takts, crew, res, buffer}]}),
/// an existing one's (by id, or by name) ids kept for its wagons of the same name, so it updates.
pub fn from_json(p: &Project, v: &serde_json::Value) -> Result<Train, String> {
    let mut o = v.clone();
    let zones = zone_ids(p, &v["zones"])?;
    o["zones"] = serde_json::json!(zones);
    let mut t: Train = serde_json::from_value(o).map_err(|e| format!("Not a takt train ({e})."))?;
    let old = p.locations.trains.iter().find(|x| (t.id != 0 && x.id == t.id) || (t.id == 0 && x.name.eq_ignore_ascii_case(t.name.trim())));
    if let Some(old) = old {
        t.id = old.id;
        for w in &mut t.wagons { if w.id == 0 { if let Some(x) = old.wagons.iter().find(|x| x.name.eq_ignore_ascii_case(w.name.trim())) { w.id = x.id } } }
    }
    Ok(t)
}

/// Takes a train out of the plan; its tasks stay as ordinary tasks.
pub fn remove(p: &mut Project, id: u32) -> Result<(), String> {
    let k = p.locations.trains.iter().position(|x| x.id == id).ok_or(format!("There is no takt train {id}."))?;
    p.locations.trains.remove(k);
    for t in &mut p.tasks { if t.takt.is_some_and(|x| x.0 == id) { t.takt = None } }
    Ok(())
}
