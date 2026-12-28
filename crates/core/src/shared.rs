//! Shared plan mode: a plan on a shared drive used by a few planners, with no server and no accounts.
//! Off by default; switched on per plan (`Team.on`). Saving checks the file on disk first: when someone
//! else saved it since this copy was read, the three versions (as last read or written, ours, the file
//! on disk) are merged with `merge` (plus the parts of the plan its task fields leave out); different
//! parts merge by themselves, the same item changed by both always asks (`decide`). Each save of a
//! shared plan adds an `Entry` to the plan's history (who, when, what). "Who has it open" is a small
//! note file next to the plan with only the chosen name and times: a heads-up, never a lock.
use crate::merge::{self, Change, ChangeSet, Item};
use crate::model::*;
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A plan's sharing: whether it is shared by a team, whether open copies leave a note next to the file,
/// and the history of saves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    pub on: bool,
    pub presence: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<Entry>,
}
impl Team {
    pub fn is_empty(&self) -> bool { !self.on && !self.presence && self.log.is_empty() }
    /// What the window keeps: the setting and the last 100 saves without their lists.
    pub fn head(&self) -> Team {
        let log = self.log[self.log.len().saturating_sub(100)..].iter().map(|e| Entry { who: e.who.clone(), at: e.at, summary: e.summary.clone(), uids: vec![], items: vec![] }).collect();
        Team { on: self.on, presence: self.presence, log }
    }
}

/// One save of a shared plan: by whom (the name typed on that computer), when, a one-line summary,
/// the tasks it changed and what changed (at most `KEEP_ITEMS`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry { pub who: String, pub at: Option<NaiveDateTime>, pub summary: String, pub uids: Vec<u32>, pub items: Vec<Item> }

/// Saves kept in the history, and changes kept per save.
pub const KEEP_LOG: usize = 1000;
const KEEP_ITEMS: usize = 200;

/// Window parts of the plan (columns, views): each copy keeps its own, never asked about.
const VIEW: [&str; 4] = ["ui", "columns", "layouts", "library"];
/// Plan parts handled elsewhere: the tasks (by `merge`), the identity, the next unique ID (the larger
/// one), the team (histories joined) and the parts kept of an imported file (ours stay).
const SKIP: [&str; 6] = ["tasks", "id", "format", "next_uid", "team", "carry"];
/// Task fields `merge` compares itself.
const DONE: [&str; 16] = ["uid", "name", "dur", "unit", "elapsed", "constraint", "cdate", "deadline", "cal", "act_start", "act_finish", "pct", "phys", "res", "preds", "notes"];

/// A plan part's name in the review.
fn label(k: &str) -> String {
    match k {
        "resources" => "Resources", "calendars" | "calendar" => "Calendars", "sheets" => "Sheets", "codes" => "Activity codes", "fields" => "Custom fields", "risks" => "Risks", // i18n
        "contract" => "Contract Register", "documents" => "Document Register", "procurement" => "Procurement Register", "status" => "Status date", "snapshots" => "Closed periods", // i18n
        "opts" => "Schedule options", "name" => "Project name", "start" => "Project start", "revisions" => "Revisions brought in", "hse" => "HSE log", "board" => "Task Board", "packs" => "Report packs", // i18n
        k => return k.to_string(),
    }.to_string()
}

/// A value, short, for the review.
fn short(v: &Value) -> String {
    let s = match v { Value::Null => String::new(), Value::String(s) => s.clone(), v => v.to_string() };
    if s.chars().count() > 80 { format!("{}…", s.chars().take(79).collect::<String>()) } else { s }
}

/// The plan's parts outside the tasks, each as a value (the window's own parts and those handled elsewhere left out).
fn top(p: &Project) -> Map<String, Value> {
    let mut head = p.head();
    head.revisions = p.revisions.clone();
    let mut m = obj(serde_json::to_value(&head));
    m.retain(|k, _| !SKIP.contains(&k.as_str()) && !VIEW.contains(&k.as_str()));
    m
}

/// A task's fields outside those `merge` compares.
fn rest(t: &Task) -> Map<String, Value> {
    let mut m = obj(serde_json::to_value(t));
    m.retain(|k, _| !DONE.contains(&k.as_str()));
    m
}

/// Tasks by unique ID.
fn index(p: &Project) -> HashMap<u32, usize> { p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect() }

fn obj(v: Result<Value, serde_json::Error>) -> Map<String, Value> { match v { Ok(Value::Object(m)) => m, _ => Map::new() } }

/// The changes `merge` leaves out: plan parts (resources, calendars, sheets, registers, settings…) and
/// the other fields of tasks the three versions share (codes, custom fields, outline level…). Changed by
/// them: taken; by us: kept; by both differently: a conflict (always asked).
fn extras(base: &Project, ours: &Project, theirs: &Project) -> Vec<Change> {
    let (b, o, t) = (top(base), top(ours), top(theirs));
    let mut out = vec![];
    let mut one = |key: String, kind: &str, uid: u32, name: String, f: &str, bv: Option<&Value>, ov: Option<&Value>, tv: Option<&Value>| {
        let n = Value::Null;
        let (bv, ov, tv) = (bv.unwrap_or(&n), ov.unwrap_or(&n), tv.unwrap_or(&n));
        let (oc, tc) = (ov != bv, tv != bv);
        if (!oc && !tc) || (oc && tc && ov == tv) { return }
        let by = if oc && tc { "both" } else if tc { "theirs" } else { "ours" };
        let show = |v: &Value| if f.is_empty() { short(v) } else { format!("{f}: {}", short(v)) };
        out.push(Change { key, kind: kind.into(), uid, id: String::new(), name, base: show(bv), ours: show(ov), theirs: show(tv), by: by.into(), conflict: by == "both", protected: false, take: by == "theirs" });
    };
    let keys: BTreeSet<&String> = b.keys().chain(o.keys()).chain(t.keys()).collect();
    for k in keys { one(format!("p:{k}"), "Plan setting", 0, label(k), "", b.get(k), o.get(k), t.get(k)) } // i18n
    // Timesheet hours: one change per person and task (each side can book its own people's hours).
    let rows = |p: &Project| -> BTreeMap<(u32, u32), Value> { p.hours.rows.iter().map(|r| ((r.res, r.task), serde_json::to_value(r).unwrap_or_default())).collect() };
    let (bh, oh, th) = (rows(base), rows(ours), rows(theirs));
    let pairs: BTreeSet<&(u32, u32)> = bh.keys().chain(oh.keys()).chain(th.keys()).collect();
    let who = |p: &Project, (r, t): (u32, u32)| format!("{} · {}", p.resources.iter().find(|x| x.uid == r).map_or(String::new(), |x| x.name.clone()), p.tasks.iter().find(|x| x.uid == t).map_or(String::new(), |x| x.name.clone()));
    for &&(r, t) in &pairs { one(format!("h:{r}:{t}"), "Booked hours", t, who(if oh.contains_key(&(r, t)) { ours } else { theirs }, (r, t)), "", bh.get(&(r, t)), oh.get(&(r, t)), th.get(&(r, t))) } // i18n
    // The budget: accounts, changes and funding sources one by one. A change both sides added under the
    // same id is two changes: ours stays, theirs comes in under a new id (no change is ever lost).
    let (bb, ob, tb) = (budget_items(base), budget_items(ours), budget_items(theirs));
    let keys: BTreeSet<&String> = bb.keys().chain(ob.keys()).chain(tb.keys()).collect();
    for k in keys {
        let (b0, o0, t0) = (bb.get(k), ob.get(k), tb.get(k));
        let (kind, name) = budget_label(k, o0.or(t0).or(b0));
        // Two issues raised for the same breach are one issue, asked about like any other.
        let same = k.starts_with("g:i:") && o0.zip(t0).is_some_and(|(o, t)| o["key"].as_str().is_some_and(|x| !x.is_empty() && Some(x) == t["key"].as_str()));
        if (k.starts_with("g:c:") || k.starts_with("g:i:")) && !same && b0.is_none() && o0.is_some() && t0.is_some() && o0 != t0 {
            one(format!("{}{}", if k.starts_with("g:c:") { "g:n:" } else { "g:j:" }, &k[4..]), kind, 0, name, "", None, None, t0);
            continue
        }
        one(k.clone(), kind, 0, name, "", b0, o0, t0)
    }
    // Tasks the three share; only those that differ somewhere are looked at field by field.
    let (oi, ti) = (index(ours), index(theirs));
    for bt in &base.tasks {
        let (Some(ot), Some(tt)) = (oi.get(&bt.uid).map(|&i| &ours.tasks[i]), ti.get(&bt.uid).map(|&i| &theirs.tasks[i])) else { continue };
        if ot == bt && tt == bt { continue }
        let (bm, om, tm) = (rest(bt), rest(ot), rest(tt));
        let keys: BTreeSet<&String> = bm.keys().chain(om.keys()).chain(tm.keys()).collect();
        for k in keys { one(format!("b{}:x:{k}", bt.uid), "Other field", bt.uid, ot.name.clone(), k, bm.get(k), om.get(k), tm.get(k)) } // i18n
    }
    out
}

/// The budget's accounts ("g:a:<line>"), changes ("g:c:<id>") and funding sources ("g:f:<id>"), and the
/// issues register's rules ("g:r:<id>") and issues ("g:i:<id>"), as values.
fn budget_items(p: &Project) -> BTreeMap<String, Value> {
    let b = &p.budget;
    fn js<T: Serialize>(x: &T) -> Value { serde_json::to_value(x).unwrap_or_default() }
    b.accounts.iter().map(|a| (format!("g:a:{}", a.task), js(a))).chain(b.changes.iter().map(|c| (format!("g:c:{}", c.id), js(c)))).chain(b.funds.iter().map(|f| (format!("g:f:{}", f.id), js(f))))
        .chain(p.issues.rules.iter().map(|r| (format!("g:r:{}", r.id), js(r)))).chain(p.issues.items.iter().map(|x| (format!("g:i:{}", x.id), js(x)))).collect()
}

/// What a budget item is called in the review.
fn budget_label(k: &str, v: Option<&Value>) -> (&'static str, String) {
    let v = v.cloned().unwrap_or_default();
    let t = |f: &str| v[f].as_str().unwrap_or("").to_string();
    match &k[..4] {
        "g:a:" => ("Budget account", format!("{} {}", t("code"), v["task"]).trim().to_string()), // i18n
        "g:c:" => ("Budget change", format!("{} {}", t("number"), t("title")).trim().to_string()), // i18n
        "g:r:" => ("Threshold rule", format!("{} {}", t("metric"), t("name")).trim().to_string()), // i18n
        "g:i:" => ("Issue", format!("{} {}", t("number"), t("title")).trim().to_string()), // i18n
        _ => ("Funding source", t("name")), // i18n
    }
}

/// Takes the chosen budget items of theirs into `q`.
fn take_budget(q: &mut Project, theirs: &Project, keys: &[&str]) {
    let tb = &theirs.budget;
    for k in keys {
        let Some(id) = k.get(4..).and_then(|x| x.parse::<u32>().ok()) else { continue };
        match &k[..4] {
            "g:a:" => { q.budget.accounts.retain(|a| a.task != id); q.budget.accounts.extend(tb.accounts.iter().filter(|a| a.task == id).cloned()) }
            "g:c:" => { q.budget.changes.retain(|c| c.id != id); q.budget.changes.extend(tb.changes.iter().filter(|c| c.id == id).cloned()) }
            "g:f:" => { q.budget.funds.retain(|f| f.id != id); q.budget.funds.extend(tb.funds.iter().filter(|f| f.id == id).cloned()) }
            "g:r:" => { q.issues.rules.retain(|r| r.id != id); q.issues.rules.extend(theirs.issues.rules.iter().filter(|r| r.id == id).cloned()) }
            "g:i:" => { q.issues.items.retain(|x| x.id != id); q.issues.items.extend(theirs.issues.items.iter().filter(|x| x.id == id).cloned()) }
            _ => {}
        }
    }
    // Their changes added under an id ours used: a new id, and a new number when ours has theirs.
    for k in keys.iter().filter(|k| k.starts_with("g:n:")) {
        let Some(c) = k[4..].parse::<u32>().ok().and_then(|id| tb.changes.iter().find(|c| c.id == id)) else { continue };
        let mut c = c.clone();
        c.id = q.budget.changes.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        if q.budget.changes.iter().any(|x| x.number.eq_ignore_ascii_case(&c.number)) { c.number = format!("{} ({})", c.number, c.id) }
        q.budget.changes.push(c);
    }
    // Their issues added under an id ours used: a new id, and a new number when ours has theirs.
    for k in keys.iter().filter(|k| k.starts_with("g:j:")) {
        let Some(x) = k[4..].parse::<u32>().ok().and_then(|id| theirs.issues.items.iter().find(|x| x.id == id)) else { continue };
        let mut x = x.clone();
        x.id = q.issues.items.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        if q.issues.items.iter().any(|y| y.number.eq_ignore_ascii_case(&x.number)) { x.number = format!("{} ({})", x.number, x.id) }
        q.issues.items.push(x);
    }
    q.budget.accounts.sort_by_key(|a| a.task);
    q.budget.changes.sort_by_key(|c| c.id);
    q.issues.items.sort_by_key(|x| x.id);
    q.issues.rules.sort_by_key(|r| r.id);
}

fn count(s: &mut ChangeSet) {
    (s.theirs, s.ours, s.conflicts) = (0, 0, 0);
    for c in &s.changes { match c.by.as_str() { "theirs" => s.theirs += 1, "ours" => s.ours += 1, _ => s.conflicts += 1 } }
    s.protected = s.changes.iter().filter(|c| c.protected).count();
}

/// Every change between the plan as last read or written (`base`), ours and the file on disk: the task
/// fields `merge` compares, then everything else.
pub fn changes(base: &Project, ours: &Project, theirs: &Project, fmt: &str) -> ChangeSet {
    let mut s = merge::changes(base, ours, theirs, &[], fmt);
    s.changes.extend(extras(base, ours, theirs));
    count(&mut s);
    s
}

/// Takes the chosen changes of the parts `merge` leaves out into `q` (ours with the task changes taken),
/// joins the two histories and keeps the larger next unique ID. Every conflict must be chosen.
pub fn apply_extras(base: &Project, ours: &Project, theirs: &Project, q: &mut Project, pick: &BTreeMap<String, bool>) -> Result<(), String> {
    let xs = extras(base, ours, theirs);
    let open = xs.iter().filter(|c| c.conflict && !pick.contains_key(&c.key)).count();
    if open > 0 { return Err(format!("Choose mine or theirs for every conflict ({open} left).")) }
    let took: Vec<&Change> = xs.iter().filter(|c| c.by != "ours" && pick.get(&c.key).copied().unwrap_or(false)).collect();
    if !took.is_empty() {
        let (top, ti) = (top(theirs), index(theirs));
        let mut v = serde_json::to_value(&*q).map_err(|e| e.to_string())?;
        for c in took {
            if let Some(k) = c.key.strip_prefix("p:") {
                match top.get(k) { Some(x) => { v[k] = x.clone() } None => { if let Some(m) = v.as_object_mut() { m.remove(k); } } }
            } else if let Some((u, k)) = c.key.strip_prefix('b').and_then(|r| r.split_once(":x:")) {
                let Ok(u) = u.parse::<u32>() else { continue };
                let x = ti.get(&u).and_then(|&i| rest(&theirs.tasks[i]).get(k).cloned());
                let Some(t) = v["tasks"].as_array_mut().and_then(|a| a.iter_mut().find(|t| t["uid"].as_u64() == Some(u as u64))) else { continue };
                match x { Some(x) => t[k] = x, None => { if let Some(m) = t.as_object_mut() { m.remove(k); } } }
            }
        }
        let (keep, rows, mut applied) = (q.baseline_unlocked, std::mem::take(&mut q.hours.rows), std::mem::take(&mut q.hours.applied));
        *q = serde_json::from_value(v).map_err(|e| format!("Could not merge the plan: {e}"))?;
        q.baseline_unlocked = keep;
        // The hours' settings may come from theirs; the hours themselves go person and task by person and task.
        q.hours.rows = rows;
        applied.extend(theirs.hours.applied.iter().filter(|(u, _)| !applied.contains_key(*u)).map(|(u, d)| (*u, *d)).collect::<Vec<_>>());
        q.hours.applied = applied;
        for c in xs.iter().filter(|c| c.by != "ours" && pick.get(&c.key).copied().unwrap_or(false)) {
            let Some((r, t)) = c.key.strip_prefix("h:").and_then(|x| x.split_once(':')).and_then(|(r, t)| Some((r.parse::<u32>().ok()?, t.parse::<u32>().ok()?))) else { continue };
            q.hours.rows.retain(|b| (b.res, b.task) != (r, t));
            if let Some(b) = theirs.hours.row(r, t) { q.hours.rows.push(b.clone()) }
        }
        q.hours.rows.sort_by_key(|b| (b.res, b.task));
        let g: Vec<&str> = xs.iter().filter(|c| c.by != "ours" && c.key.starts_with("g:") && pick.get(&c.key).copied().unwrap_or(false)).map(|c| c.key.as_str()).collect();
        take_budget(q, theirs, &g);
    }
    q.team.log = join(&ours.team.log, &theirs.team.log);
    q.next_uid = q.next_uid.max(theirs.next_uid).max(ours.next_uid);
    q.normalize();
    Ok(())
}

/// Two histories as one, in time order, each save once.
pub fn join(a: &[Entry], b: &[Entry]) -> Vec<Entry> {
    let mut v: Vec<Entry> = a.to_vec();
    for e in b { if !v.iter().any(|x| x.who == e.who && x.at == e.at) { v.push(e.clone()) } }
    v.sort_by_key(|e| e.at);
    if v.len() > KEEP_LOG { v.drain(..v.len() - KEEP_LOG); }
    v
}

/// The people who saved the file on disk since this copy read it (from its history), in order.
pub fn saved_by(base: &Project, theirs: &Project) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for e in theirs.team.log.iter().filter(|e| !base.team.log.iter().any(|x| x.who == e.who && x.at == e.at)) { if !v.contains(&e.who) { v.push(e.who.clone()) } }
    v
}

/// Whether the changes can be merged without asking: nothing changed by both, nothing touching a protected date.
pub fn auto(s: &ChangeSet) -> bool { s.conflicts == 0 && s.protected == 0 }

/// Every change of theirs taken (the choice when nothing has to be asked).
pub fn all_theirs(s: &ChangeSet) -> BTreeMap<String, bool> { s.changes.iter().filter(|c| c.by == "theirs").map(|c| (c.key.clone(), true)).collect() }

/// The file on disk against this copy: unchanged, gone (moved or deleted), unreadable, another plan,
/// or changed (the version on disk).
#[derive(Debug, Clone, PartialEq)]
pub enum Disk { Same, Gone, Unreadable(String), Other(String), Changed(Box<Project>) }

/// What saving does.
#[derive(Debug, Clone, PartialEq)]
pub enum Save {
    /// Write the plan to its file.
    Write,
    /// Take their changes (the choice) in as one Undo step, then write.
    Merge(BTreeMap<String, bool>),
    /// Ask: Compare (review the changes, conflicts mine or theirs) / Reload / Keep mine.
    Ask,
    /// Leave the file alone and save this plan as a copy beside it.
    Copy,
}

/// The merge-on-save decision. A shared plan merges by itself when nothing conflicts and no protected
/// date is touched; a plan not shared, or one with a conflict, asks; a file that cannot be read or holds
/// another plan is never overwritten.
pub fn decide(disk: &Disk, shared: bool, set: Option<&ChangeSet>) -> Save {
    match disk {
        Disk::Same | Disk::Gone => Save::Write,
        Disk::Unreadable(_) | Disk::Other(_) => Save::Copy,
        Disk::Changed(_) => match set { Some(s) if shared && auto(s) => Save::Merge(all_theirs(s)), _ => Save::Ask },
    }
}

/// The name of the copy saved beside a file that could not be overwritten.
pub fn copy_name(stem: &str, at: NaiveDateTime) -> String { format!("{stem} (saved {}).dplan", at.format("%Y-%m-%d %H%M")) }

/// What this copy changed since it was last read or written: the history entry of a save (None when
/// nothing a planner sees changed).
pub fn entry(base: &Project, ours: &Project, who: &str, at: NaiveDateTime, fmt: &str) -> Option<Entry> {
    let s = changes(base, ours, base, fmt);
    if s.changes.is_empty() { return None }
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &s.changes { *by.entry(c.kind.as_str()).or_default() += 1 }
    let mut kinds: Vec<(&str, usize)> = by.into_iter().collect();
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let summary = kinds.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ");
    let mut uids: Vec<u32> = s.changes.iter().map(|c| c.uid).filter(|u| *u != 0).collect();
    uids.dedup();
    let items = s.changes.iter().take(KEEP_ITEMS).map(|c| Item { kind: c.kind.clone(), task: c.name.clone(), was: c.base.clone(), now: c.ours.clone(), took: true }).collect();
    Some(Entry { who: who.into(), at: Some(at), summary, uids, items })
}

/// Adds a save to the plan's history.
pub fn record(p: &mut Project, e: Entry) {
    p.team.log.push(e);
    if p.team.log.len() > KEEP_LOG { let n = p.team.log.len() - KEEP_LOG; p.team.log.drain(..n); }
}

/// The name a save is recorded under: the name typed on this computer, else the one this computer was
/// given for the plan before, else the first "Planner N" its history does not use.
pub fn planner(typed: &str, p: &Project, given: Option<&str>) -> String {
    let typed = typed.trim();
    if !typed.is_empty() { return typed.chars().take(60).collect() }
    if let Some(g) = given.filter(|g| !g.is_empty()) { return g.into() }
    (1..).map(|n| format!("Planner {n}")).find(|n| !p.team.log.iter().any(|e| &e.who == n)).unwrap_or_default()
}

/// Who last changed each task since a day: the names (in order of first appearance) and, per task, the
/// index of its name.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Who { pub names: Vec<String>, pub counts: Vec<usize>, pub marks: Vec<(u32, u8)> }

pub fn who(p: &Project, since: NaiveDate) -> Who {
    let mut w = Who::default();
    let mut last: BTreeMap<u32, u8> = BTreeMap::new();
    let here = index(p);
    for e in p.team.log.iter().filter(|e| e.at.is_some_and(|a| a.date() >= since)) {
        let k = match w.names.iter().position(|n| n == &e.who) { Some(k) => k, None => { w.names.push(e.who.clone()); w.names.len() - 1 } };
        for u in &e.uids { if here.contains_key(u) { last.insert(*u, k.min(250) as u8); } }
    }
    w.counts = vec![0; w.names.len()];
    for k in last.values() { w.counts[*k as usize] += 1 }
    w.marks = last.into_iter().collect();
    w
}

// ---------- who has it open: a note file next to the plan ----------

/// A note that someone has the plan open: only the chosen name, when it was opened and when the note
/// was last written.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note { pub name: String, pub since: Option<NaiveDateTime>, pub seen: Option<NaiveDateTime> }

/// A note not written for this many hours is left over (Datum Plan stopped without closing the plan): ignored.
pub const STALE_HOURS: i64 = 12;

/// The note file of one open copy of plan file `plan` ("Plan.dplan" → "Plan.dplan~open-<token>.json").
pub fn note_file(plan: &str, token: &str) -> String { format!("{plan}~open-{token}.json") }

/// The token of a note file of plan file `plan`, if `file` is one.
pub fn note_token<'a>(plan: &str, file: &'a str) -> Option<&'a str> {
    let rest = file.get(plan.len()..).filter(|_| file.get(..plan.len()).is_some_and(|h| h.eq_ignore_ascii_case(plan)))?;
    rest.strip_prefix("~open-")?.strip_suffix(".json").filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// A note's text read back (None when it is not one).
pub fn read_note(text: &str) -> Option<Note> { serde_json::from_str::<Note>(text).ok().filter(|n| !n.name.trim().is_empty() && n.since.is_some()) }

/// Whether a note is current (written within `STALE_HOURS`).
pub fn live(n: &Note, now: NaiveDateTime) -> bool { n.seen.or(n.since).is_some_and(|s| (now - s).num_hours() < STALE_HOURS && s <= now + chrono::Duration::hours(1)) }

/// The other copies open now, from the notes beside the plan ((token, text) pairs): not ours, not left over.
pub fn others(notes: &[(String, String)], me: &str, now: NaiveDateTime) -> Vec<Note> {
    let mut v: Vec<Note> = notes.iter().filter(|(t, _)| t != me).filter_map(|(_, s)| read_note(s)).filter(|n| live(n, now)).collect();
    v.sort_by_key(|n| n.since);
    v
}

/// Whether `file` looks like a copy a cloud drive made of plan file `plan` when two computers saved it
/// at once ("Plan (Anna's conflicted copy 2026-12-01).dplan", "Plan-conflict-….dplan").
pub fn sync_copy(plan: &str, file: &str) -> bool {
    let (Some(ps), Some(fs)) = (plan.strip_suffix(".dplan"), file.strip_suffix(".dplan")) else { return false };
    file != plan && fs.to_lowercase().starts_with(&ps.to_lowercase()) && fs[ps.len()..].to_lowercase().contains("conflict")
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::doc::{Doc, Op};
    const F: &str = "%Y-%m-%d";
    fn d(m: u32, dd: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, dd).unwrap() }
    fn at(h: u32) -> NaiveDateTime { d(12, 1).and_hms_opt(h, 0, 0).unwrap() }
    fn plan() -> Project {
        let mut doc = Doc::new(Project::new("Package A", d(11, 2)));
        for (k, n) in ["Design", "Fabricate", "Test", "Contract milestone M3"].iter().enumerate() { doc.apply(Op::Insert { at: k, name: n.to_string(), ms: k == 3 }, F).unwrap() }
        let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
        doc.apply(Op::Link { uids: u.clone() }, F).unwrap();
        for (k, dur) in ["5d", "10d", "3d"].iter().enumerate() { doc.apply(Op::Set { uid: u[k], field: "dur".into(), value: dur.to_string() }, F).unwrap() }
        doc.apply(Op::Set { uid: u[3], field: "deadline".into(), value: "2026-12-15".into() }, F).unwrap();
        doc.apply(Op::Team { on: true, presence: true }, F).unwrap();
        doc.p
    }
    fn set(p: &mut Project, name: &str, f: &str, v: &str) {
        let uid = p.tasks.iter().find(|t| t.name == name).unwrap().uid;
        crate::doc::exec(p, Op::Set { uid, field: f.into(), value: v.into() }, F).unwrap();
        p.normalize();
    }
    fn uid(p: &Project, n: &str) -> u32 { p.tasks.iter().find(|t| t.name == n).unwrap().uid }

    #[test]
    fn different_parts_merge_by_themselves_and_the_same_item_asks() {
        let base = plan();
        let (mut ours, mut theirs) = (base.clone(), base.clone());
        set(&mut ours, "Design", "dur", "6d");
        set(&mut theirs, "Fabricate", "dur", "12d");
        // Parts the task fields leave out: a resource added by them, a task's activity code set by them, our view settings.
        theirs.resources.push(Resource { uid: 9, name: "Welder".into(), ..Default::default() });
        theirs.tasks[2].codes.insert("Area".into(), "North".into());
        ours.ui = serde_json::json!({ "zoom": 3 });
        // Where each copy's views came from in the views library: a window part too, each copy keeps its own.
        theirs.library.push(crate::viewlib::Origin { kind: "filter".into(), name: "Late".into(), id: "v1".into(), hash: "00ff".into() });
        let s = changes(&base, &ours, &theirs, F);
        assert!(s.conflicts == 0 && s.protected == 0, "{:#?}", s.changes);
        assert!(s.changes.iter().any(|c| c.key == "p:resources" && c.by == "theirs" && c.name == "Resources"));
        assert!(s.changes.iter().any(|c| c.key.ends_with(":x:codes") && c.by == "theirs"));
        assert!(!s.changes.iter().any(|c| c.key == "p:ui" || c.key == "p:library"), "view settings and library origins are never asked about");
        let Save::Merge(pick) = decide(&Disk::Changed(Box::new(theirs.clone())), true, Some(&s)) else { panic!("merges by itself") };
        assert_eq!(decide(&Disk::Changed(Box::new(theirs.clone())), false, Some(&s)), Save::Ask, "a plan not shared asks");
        // Merged as one Undo step: both sides' work is there.
        let mut doc = Doc::new(ours.clone());
        doc.apply(Op::Revision(Box::new(merge::Take { base: base.clone(), theirs: theirs.clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true })), F).unwrap();
        let dur = |n: &str| doc.p.tasks.iter().find(|t| t.name == n).unwrap().dur / doc.p.day_min;
        assert_eq!((dur("Design"), dur("Fabricate")), (6, 12));
        assert!(doc.p.resources.iter().any(|r| r.name == "Welder") && doc.p.tasks[2].codes.get("Area").map(String::as_str) == Some("North"));
        assert_eq!(doc.p.ui, serde_json::json!({ "zoom": 3 }));
        assert!(doc.p.revisions.is_empty() && doc.undo_steps() == 1);
        // The same item changed by both: always asks, and must be chosen.
        set(&mut theirs, "Design", "dur", "7d");
        let s = changes(&base, &ours, &theirs, F);
        assert_eq!(s.conflicts, 1);
        assert_eq!(decide(&Disk::Changed(Box::new(theirs.clone())), true, Some(&s)), Save::Ask);
        let take = |pick: BTreeMap<String, bool>| Op::Revision(Box::new(merge::Take { base: base.clone(), theirs: theirs.clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true }));
        let mut doc = Doc::new(ours.clone());
        assert!(doc.apply(take(all_theirs(&s)), F).is_err(), "a conflict must be chosen");
        let mut pick = all_theirs(&s);
        pick.insert(s.changes.iter().find(|c| c.conflict).unwrap().key.clone(), false);
        doc.apply(take(pick), F).unwrap();
        assert_eq!(doc.p.tasks.iter().find(|t| t.name == "Design").unwrap().dur / doc.p.day_min, 6, "mine kept");
        // A conflict in a plan part asks too.
        let (mut o2, mut t2) = (base.clone(), base.clone());
        o2.client = "Client A".into();
        t2.client = "Client B".into();
        let s = changes(&base, &o2, &t2, F);
        assert!(s.conflicts == 1 && s.changes[0].key == "p:client", "{:?}", s.changes);
    }

    #[test]
    fn timesheet_hours_merge_person_by_person() {
        let mut base = plan();
        for (u, n) in [(1, "Ana"), (2, "Ben")] { base.resources.push(Resource { uid: u, name: n.into(), kind: ResKind::Work, max: 1.0, ..Default::default() }) }
        let t = uid(&base, "Design");
        let k = base.idx(t).unwrap();
        base.tasks[k].res = vec![Assign { res: 1, units: 1.0, ..Default::default() }, Assign { res: 2, units: 1.0, ..Default::default() }];
        let (mut ours, mut theirs) = (base.clone(), base.clone());
        ours.hours.set(1, t, d(11, 3), 8.0).unwrap();
        theirs.hours.set(2, t, d(11, 3), 6.0).unwrap();
        let s = changes(&base, &ours, &theirs, F);
        assert_eq!((s.conflicts, s.changes.iter().filter(|c| c.key.starts_with("h:")).count()), (0, 2), "{:?}", s.changes);
        let Save::Merge(pick) = decide(&Disk::Changed(Box::new(theirs.clone())), true, Some(&s)) else { panic!("merges by itself") };
        let mut doc = Doc::new(ours.clone());
        doc.apply(Op::Revision(Box::new(merge::Take { base: base.clone(), theirs: theirs.clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true })), F).unwrap();
        assert_eq!((doc.p.hours.get(1, t, d(11, 3)), doc.p.hours.get(2, t, d(11, 3))), (8.0, 6.0), "both people's hours kept");
        // the same person and task booked on both sides: asked
        theirs.hours.set(1, t, d(11, 3), 5.0).unwrap();
        assert_eq!(changes(&base, &ours, &theirs, F).conflicts, 1);
    }

    #[test]
    fn budget_changes_merge_change_by_change_and_none_is_lost() {
        use crate::budget::{Account, Change, CONTINGENCY};
        let mut base = plan();
        let t = uid(&base, "Design");
        base.budget.accounts = vec![Account { task: t, original: 1000.0, code: String::new() }, Account { task: CONTINGENCY, original: 500.0, code: String::new() }];
        let ch = |n: &str, amount: f64| Change { from: CONTINGENCY, to: t, amount, title: n.into(), by: "PM".into(), ..Default::default() };
        let (mut ours, mut theirs) = (base.clone(), base.clone());
        // Both add a change (each gets id 1 on its side), ours sets an account code, theirs adds funding.
        crate::budget::put(&mut ours, ch("Ours: extra review", 100.0)).unwrap();
        crate::budget::put(&mut theirs, ch("Theirs: site survey", 50.0)).unwrap();
        ours.budget.accounts[0].code = "CA-10".into();
        theirs.budget.funds = vec![crate::budget::Fund { id: 1, name: "Owner equity".into(), ..Default::default() }];
        let s = changes(&base, &ours, &theirs, F);
        assert_eq!(s.conflicts, 0, "{:?}", s.changes);
        let Save::Merge(pick) = decide(&Disk::Changed(Box::new(theirs.clone())), true, Some(&s)) else { panic!("merges by itself") };
        let mut doc = Doc::new(ours.clone());
        doc.apply(Op::Revision(Box::new(merge::Take { base: base.clone(), theirs: theirs.clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true })), F).unwrap();
        let b = &doc.p.budget;
        assert_eq!(b.changes.iter().map(|c| (c.id, c.title.as_str(), c.number.as_str())).collect::<Vec<_>>(), [(1, "Ours: extra review", "BC-001"), (2, "Theirs: site survey", "BC-001 (2)")]);
        assert_eq!((b.accounts[0].code.as_str(), b.funds.len()), ("CA-10", 1));
        // The same change decided differently on both sides: asked.
        let (mut o2, mut t2) = (doc.p.clone(), doc.p.clone());
        crate::budget::status(&mut o2, 2, "Approved", "PM", None).unwrap();
        crate::budget::status(&mut t2, 2, "Rejected", "Sponsor", None).unwrap();
        let s = changes(&doc.p, &o2, &t2, F);
        assert!(s.conflicts == 1 && s.changes.iter().any(|c| c.key == "g:c:2" && c.conflict), "{:?}", s.changes);
    }

    #[test]
    fn issues_merge_issue_by_issue_and_none_is_lost() {
        use crate::issues::Issue;
        let base = plan();
        let (mut ours, mut theirs) = (base.clone(), base.clone());
        // Both add an issue by hand (each gets id 1 and IS-001 on its side); ours changes a rule, theirs adds a note later.
        crate::issues::put(&mut ours, Issue { title: "Ours: crane access".into(), ..Default::default() }, None).unwrap();
        crate::issues::put(&mut theirs, Issue { title: "Theirs: late permit".into(), ..Default::default() }, None).unwrap();
        let mut rs = crate::issues::rules(&ours);
        rs[1].on = true;
        crate::issues::set_rules(&mut ours, rs).unwrap();
        let s = changes(&base, &ours, &theirs, F);
        assert_eq!(s.conflicts, 0, "{:?}", s.changes);
        let Save::Merge(pick) = decide(&Disk::Changed(Box::new(theirs.clone())), true, Some(&s)) else { panic!("merges by itself") };
        let mut doc = Doc::new(ours.clone());
        doc.apply(Op::Revision(Box::new(merge::Take { base: base.clone(), theirs: theirs.clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true })), F).unwrap();
        let r = &doc.p.issues;
        assert_eq!(r.items.iter().map(|x| (x.id, x.title.as_str(), x.number.as_str())).collect::<Vec<_>>(), [(1, "Ours: crane access", "IS-001"), (2, "Theirs: late permit", "IS-001 (2)")]);
        assert_eq!(r.rules.iter().map(|x| x.id).collect::<Vec<_>>(), [2]);
        // A note added on their side is taken; the same issue closed and noted differently is asked.
        let (mut o2, mut t2) = (doc.p.clone(), doc.p.clone());
        crate::issues::note(&mut t2, 2, "Chased the council", "PM", None).unwrap();
        let s = changes(&doc.p, &o2, &t2, F);
        assert!(s.conflicts == 0 && s.changes.iter().any(|c| c.key == "g:i:2" && c.by == "theirs"), "{:?}", s.changes);
        crate::issues::status(&mut o2, 2, "Closed", "PM", None, "").unwrap();
        let s = changes(&doc.p, &o2, &t2, F);
        assert!(s.conflicts == 1 && s.changes.iter().any(|c| c.key == "g:i:2" && c.conflict), "{:?}", s.changes);
    }

    #[test]
    fn protected_dates_hold_on_a_merged_save() {
        let mut base = plan();
        let m = uid(&base, "Contract milestone M3");
        base.tasks.iter_mut().find(|t| t.uid == m).unwrap().protect = true;
        let ours = base.clone();
        let mut theirs = base.clone();
        set(&mut theirs, "Contract milestone M3", "deadline", "2027-01-20");
        let s = changes(&base, &ours, &theirs, F);
        assert_eq!(decide(&Disk::Changed(Box::new(theirs.clone())), true, Some(&s)), Save::Ask, "a protected date is never merged unasked");
        let take = |pick| Op::Revision(Box::new(merge::Take { base: base.clone(), theirs: theirs.clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true }));
        let mut doc = Doc::new(ours.clone());
        assert!(doc.apply(take(all_theirs(&s)), F).unwrap_err().contains("protected date"));
        doc.apply(Op::Confirm(Box::new(take(all_theirs(&s)))), F).unwrap();
        assert_eq!(doc.p.tasks.iter().find(|t| t.uid == m).unwrap().deadline, NaiveDate::from_ymd_opt(2027, 1, 20));
    }

    #[test]
    fn unreadable_or_another_plan_is_never_overwritten() {
        assert_eq!(decide(&Disk::Unreadable("bad".into()), true, None), Save::Copy);
        assert_eq!(decide(&Disk::Other("Other plan".into()), false, None), Save::Copy);
        assert_eq!(decide(&Disk::Same, false, None), Save::Write);
        assert_eq!(decide(&Disk::Gone, true, None), Save::Write);
        assert_eq!(copy_name("Plan", at(14)), "Plan (saved 2026-12-01 1400).dplan");
    }

    #[test]
    fn history_entries_names_and_who_changed_what() {
        let base = plan();
        let mut ours = base.clone();
        set(&mut ours, "Design", "dur", "6d");
        set(&mut ours, "Test", "name", "Test and inspect");
        ours.client = "Client A".into();
        let e = entry(&base, &ours, "Anna", at(9), F).unwrap();
        assert_eq!(e.summary, "Duration 1, Name 1, Plan setting 1");
        assert_eq!(e.uids.len(), 2);
        assert!(entry(&base, &base, "Anna", at(9), F).is_none(), "nothing changed: no entry");
        let mut p = ours.clone();
        record(&mut p, e);
        let mut q = base.clone();
        set(&mut q, "Fabricate", "dur", "11d");
        let e2 = entry(&base, &q, "Ben", at(11), F).unwrap();
        record(&mut p, e2.clone());
        // A later save of Design by Ben: Design is his now.
        let du = uid(&p, "Design");
        record(&mut p, Entry { who: "Ben".into(), at: Some(at(12)), uids: vec![du], ..Default::default() });
        let w = who(&p, d(12, 1));
        assert_eq!(w.names, ["Anna", "Ben"]);
        let of = |n: &str| w.marks.iter().find(|m| m.0 == uid(&p, n)).map(|m| m.1);
        assert_eq!((of("Design"), of("Test and inspect"), of("Fabricate")), (Some(1), Some(0), Some(1)));
        assert_eq!(w.counts, [1, 2]);
        assert!(who(&p, d(12, 2)).marks.is_empty(), "nothing since the next day");
        // Histories join (each save once) and say who saved since.
        let mut theirs = base.clone();
        theirs.team.log = vec![e2.clone()];
        assert_eq!(join(&p.team.log, &theirs.team.log).len(), 3);
        assert_eq!(saved_by(&base, &theirs), ["Ben"]);
        // Names: typed, else the one given, else the first free Planner N.
        assert_eq!(planner("  Anna ", &p, None), "Anna");
        assert_eq!(planner("", &p, Some("Planner 4")), "Planner 4");
        record(&mut p, Entry { who: "Planner 1".into(), at: Some(at(13)), ..Default::default() });
        assert_eq!(planner("", &p, None), "Planner 2");
    }

    #[test]
    fn a_file_saved_by_someone_else_is_never_overwritten_unasked() {
        let dir = std::env::temp_dir().join(format!("datum-shared-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("Plan.dplan");
        let mut a = Doc::new(plan());
        a.write(&f).unwrap();
        let mut b = Doc::open(&f).unwrap();
        assert_eq!(a.disk(), Disk::Same);
        // B saves first; A's save is refused, and A sees B's version.
        let u = uid(&b.p, "Test");
        b.apply(Op::Set { uid: u, field: "dur".into(), value: "4d".into() }, F).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30)); // a later modified time
        b.save(&f).unwrap();
        let u = uid(&a.p, "Design");
        a.apply(Op::Set { uid: u, field: "dur".into(), value: "6d".into() }, F).unwrap();
        assert_eq!(a.save(&f).unwrap_err(), crate::doc::DISK_CHANGED);
        let Disk::Changed(theirs) = a.disk() else { panic!("changed") };
        let s = changes(a.synced(), &a.p, &theirs, F);
        let Save::Merge(pick) = decide(&Disk::Changed(theirs.clone()), true, Some(&s)) else { panic!("merges") };
        let base = a.synced().clone();
        a.apply(Op::Revision(Box::new(merge::Take { base, theirs: (*theirs).clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true })), F).unwrap();
        a.took(*theirs);
        a.save(&f).unwrap();
        let back = Doc::open(&f).unwrap().p;
        let dur = |n: &str| back.tasks.iter().find(|t| t.name == n).unwrap().dur / back.day_min;
        assert_eq!((dur("Design"), dur("Test")), (6, 4), "both sides' work is in the file");
        // Only the time changed (a sync touched it): the same. Another plan or a broken file: never overwritten.
        let text = std::fs::read_to_string(&f).unwrap();
        std::fs::write(&f, &text).unwrap();
        a.stamp = Some(crate::doc::Stamp { len: 0, modified: None });
        assert_eq!(a.disk(), Disk::Same);
        std::fs::write(&f, "{ broken").unwrap();
        assert!(matches!(a.disk(), Disk::Unreadable(_)) && a.save(&f).is_err());
        let mut other = plan();
        other.id = "another".into();
        std::fs::write(&f, serde_json::to_string(&other).unwrap()).unwrap();
        assert!(matches!(a.disk(), Disk::Other(_)));
        // Reload is one Undo step.
        let mut next = back.clone();
        set(&mut next, "Fabricate", "dur", "20d");
        std::fs::write(&f, serde_json::to_string(&next).unwrap()).unwrap();
        let mine = a.p.clone();
        let Disk::Changed(t) = a.disk() else { panic!("changed") };
        a.reload(*t);
        assert!(!a.dirty && a.disk() == Disk::Same && a.p.tasks[1].dur == 20 * a.p.day_min);
        a.undo();
        assert_eq!(a.p, mine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn notes_of_who_has_it_open_and_sync_copies() {
        let f = note_file("Plan.dplan", "ab12");
        assert_eq!(f, "Plan.dplan~open-ab12.json");
        assert_eq!(note_token("Plan.dplan", &f), Some("ab12"));
        assert_eq!(note_token("Plan.dplan", "Plan.dplan~open-.json"), None);
        assert_eq!(note_token("Other.dplan", &f), None);
        let note = |n: &str, h: u32| serde_json::to_string(&Note { name: n.into(), since: Some(at(8)), seen: Some(at(h)) }).unwrap();
        let notes = vec![("me".into(), note("Anna", 9)), ("x1".into(), note("Ben", 9)), ("x2".into(), note("Old", 0).replace("2026-12-01T00", "2026-11-28T00")), ("x3".into(), "not a note".into())];
        let o = others(&notes, "me", at(10));
        assert_eq!(o.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Ben"], "ours, left-over and broken notes are ignored");
        assert!(!live(&read_note(&note("Ben", 9)).unwrap(), at(23)), "stale after {STALE_HOURS} hours");
        assert!(sync_copy("Plan.dplan", "Plan (Anna's conflicted copy 2026-12-01).dplan"));
        assert!(sync_copy("Plan.dplan", "plan-conflict-20261201.dplan"));
        assert!(!sync_copy("Plan.dplan", "Plan v2.dplan") && !sync_copy("Plan.dplan", "Plan.dplan"));
    }
}
