//! The 4D link with Datum Layout: the plant model's objects (equipment, lines and the valves and
//! fittings on them, steel, racks, decks, stairs) read from a `.dlayout` file and kept in the plan, linked
//! to the tasks that build, put up for a while (temporary) or take away (remove) each one, by hand or by
//! rules on kind, area, tag and line number. From the links: each object's state on any date, planned
//! (baseline 0) and now (actual and forecast), the checks a planner looks for, and the 4D file
//! (`*.d4d.json`, docs/formats/4d-link.md) that Datum Layout reads to play the build sequence.
//! Objects are found by uid first, then by type, kind and tag, so a fresh copy of a model (new uids)
//! still links. Everything is indexed: a pass over the objects and one over the links, never per task.
use crate::{cal::{at, date_of, WorkCal, DAY}, carry::Shared, fields::Calc, model::*};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// What a task does to an object: builds it (it appears when the task finishes), puts it up for a while
/// (there from the task's start to its finish) or takes it away (gone when the task finishes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role { #[default] Build, Temporary, Remove }
impl Role { pub fn name(self) -> &'static str { match self { Role::Build => "build", Role::Temporary => "temporary", Role::Remove => "remove" } } }
fn is_build(r: &Role) -> bool { *r == Role::Build }

/// One object of the model: its uid, tag (a line's number; an untagged valve or fitting gets
/// "<line number>/<kind><n>", n counting that kind on the line), type (equipment, line, component,
/// member, rack, deck, stair), kind (pump, tank, gate, tee, column…; a line's, rack's, deck's or stair's
/// kind is its type), area name and unit, and for a component the line it is on. The plan keeps each as
/// one line of text (the fields between tabs, so a large model stays small); JSON objects read too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obj { pub uid: String, pub tag: String, pub ty: String, pub kind: String, pub area: String, pub unit: String, pub line: String }
impl Serialize for Obj {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let f = [&self.uid, &self.tag, &self.ty, &self.kind, &self.area, &self.unit, &self.line];
        let n = f.iter().rposition(|x| !x.is_empty()).map_or(0, |k| k + 1);
        s.serialize_str(&f[..n].iter().map(|x| x.as_str()).collect::<Vec<_>>().join("\t"))
    }
}
impl<'de> Deserialize<'de> for Obj {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Full { uid: String, tag: String, #[serde(rename = "type")] ty: String, kind: String, area: String, unit: String, line: String }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Either { Text(String), Full(Full) }
        Ok(match Either::deserialize(d)? {
            Either::Text(t) => { let mut f = t.split('\t').map(String::from); let mut g = || f.next().unwrap_or_default(); Obj { uid: g(), tag: g(), ty: g(), kind: g(), area: g(), unit: g(), line: g() } }
            Either::Full(x) => Obj { uid: x.uid, tag: x.tag, ty: x.ty, kind: x.kind, area: x.area, unit: x.unit, line: x.line },
        })
    }
}
impl Obj {
    /// How an object is found when its uid changed: type, kind and tag (tag without case).
    pub fn key(&self) -> String { key(&self.ty, &self.kind, &self.tag) }
}
pub fn key(ty: &str, kind: &str, tag: &str) -> String { format!("{ty}:{kind}:{}", tag.trim().to_lowercase()) }

/// The model the plan is linked to: the file (relative to the plan when it can be), the plant's name,
/// the file's checksum and when it was read, and its objects (kept, so the checks work without the file).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Model { pub file: String, pub name: String, pub hash: String, pub read: String, pub objects: Shared<Vec<Obj>> }

/// A link made by hand: the object (its uid, and its key for when the uid changed), the task, the role.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link { pub uid: String, pub key: String, pub task: u32, #[serde(skip_serializing_if = "is_build")] pub role: Role }

/// A rule: objects whose kind (or type), area (or unit), tag and line number match the patterns (`*` any
/// text, `?` one character, `,` between alternatives, no case; empty matches all) go to the task.
/// Rules are read top to bottom and the first that matches an object links it; links made by hand win.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub id: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub area: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tag: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub line: String,
    pub task: u32,
    #[serde(skip_serializing_if = "is_build")]
    pub role: Role,
}

/// The settings: write the 4D file beside the plan on save and on Update Period; which tasks should have
/// objects (those with the activity code `code`, "Name" or "Name=Value", or under the summaries `wbs`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wbs: Vec<u32>,
}

/// What the last re-read changed: objects added, removed, renamed (same uid, new tag) and found by
/// tag (same type, kind and tag, a new uid), with the first 50 of each by name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changes { pub added: usize, pub removed: usize, pub renamed: usize, pub by_tag: usize, pub list: Vec<String> }

/// The plan's 4D link (`Project.model4d`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link4d {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<Model>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    #[serde(skip_serializing_if = "is_default")]
    pub opts: Opts,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changes: Option<Changes>,
}
fn is_default(o: &Opts) -> bool { *o == Opts::default() }
impl Link4d { pub fn is_empty(&self) -> bool { self.model.is_none() && self.links.is_empty() && self.rules.is_empty() && is_default(&self.opts) } }
pub fn is_none(x: &Shared<Link4d>) -> bool { x.is_empty() }

/// What the window is sent with every change: the model's name, file, checksum and when it was read, the
/// settings and the last re-read, without the objects, the links or the rules (the dialog asks for those).
pub fn light(l: &Shared<Link4d>) -> Shared<Link4d> {
    Shared::new(Link4d { model: l.model.as_ref().map(|m| Model { objects: Shared::new(vec![]), ..m.clone() }), links: vec![], rules: vec![], opts: l.opts.clone(), changes: l.changes.clone() })
}

/// The most objects a model may have.
pub const MAX_OBJECTS: usize = 2_000_000;

// ---------------------------------------------------------------------------------------------
// Reading a model

/// The objects of a `.dlayout` file (Datum Layout's plant model, format 1): unknown fields are ignored,
/// missing lists are empty. Returns the plant's name and the objects.
pub fn parse(text: &str) -> Result<(String, Vec<Obj>), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("This is not a Datum Layout model ({e}).").replace("..", "."))?;
    if !v.is_object() { return Err("This is not a Datum Layout model (no plant in it).".into()) }
    if v["format"].as_u64().is_some_and(|f| f > 1) { return Err(format!("This model was written by a newer Datum Layout (file format {}); Datum Plan reads format 1.", v["format"])) }
    if v.get("equipment").is_none() && v.get("lines").is_none() && v.get("steel").is_none() { return Err("This is not a Datum Layout model: it has no equipment, lines or steel.".into()) }
    let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").trim().replace(['\t', '\n', '\r'], " ");
    let list = |k: &str| v[k].as_array().map_or(&[][..], |a| a.as_slice());
    let areas: HashMap<u64, (String, String)> = list("areas").iter().filter_map(|a| Some((a["id"].as_u64()?, (s(a, "name"), s(a, "unit"))))).collect();
    let area = |x: &Value| x["area"].as_u64().and_then(|k| areas.get(&k)).cloned().unwrap_or_default();
    let mut out = vec![];
    let mut push = |o: Obj| -> Result<(), String> { if out.len() >= MAX_OBJECTS { return Err(format!("The model has more than {MAX_OBJECTS} objects.")) } out.push(o); Ok(()) };
    for e in list("equipment") {
        let (a, u) = area(e);
        push(Obj { uid: s(e, "uid"), tag: s(e, "tag"), ty: "equipment".into(), kind: nz(s(e, "kind"), "equipment"), area: a, unit: u, line: String::new() })?;
    }
    for l in list("lines") {
        let (a, u) = area(l);
        let num = s(l, "number");
        push(Obj { uid: s(l, "uid"), tag: num.clone(), ty: "line".into(), kind: "line".into(), area: a.clone(), unit: u.clone(), line: String::new() })?;
        let mut n: HashMap<String, usize> = HashMap::new();
        for it in l["items"].as_array().map_or(&[][..], |a| a.as_slice()) {
            let kind = nz(s(it, "kind"), "component");
            let c = n.entry(kind.clone()).or_default();
            *c += 1;
            let tag = match s(it, "tag") { t if t.is_empty() => format!("{num}/{kind}{c}"), t => t };
            push(Obj { uid: s(it, "uid"), tag, ty: "component".into(), kind, area: a.clone(), unit: u.clone(), line: num.clone() })?;
        }
    }
    for (k, ty) in [("steel", "member"), ("racks", "rack"), ("decks", "deck"), ("stairs", "stair")] {
        for x in list(k) {
            let (a, u) = area(x);
            let kind = if ty == "member" { nz(s(x, "role"), "column") } else { ty.to_string() };
            push(Obj { uid: s(x, "uid"), tag: s(x, "tag"), ty: ty.into(), kind, area: a, unit: u, line: String::new() })?;
        }
    }
    Ok((s(&v, "name"), out))
}
fn nz(s: String, or: &str) -> String { if s.is_empty() { or.into() } else { s.to_lowercase() } }

/// Reads a model file (size-limited like a plan); `file` is how the plan names it (relative to the plan
/// when it is beside it), `read` when it was read.
pub fn read(path: &Path, file: &str, read: &str) -> Result<Model, String> {
    let text = crate::doc::read_limited(path)?;
    let (name, objects) = parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Model { file: file.into(), name, hash: crate::verify::checksum(text.as_bytes()), read: read.into(), objects: Shared::new(objects) })
}

/// The model file's name as the plan keeps it: relative to the plan's folder when it is in it or below.
pub fn rel(plan: Option<&Path>, model: &Path) -> String {
    let dir = plan.and_then(|p| p.parent());
    let r = dir.and_then(|d| model.strip_prefix(d).ok()).map_or(model.to_path_buf(), |r| r.to_path_buf());
    r.to_string_lossy().replace('\\', "/")
}

/// Where the model file is: its name taken from the plan's folder when relative.
pub fn locate(plan: Option<&Path>, file: &str) -> std::path::PathBuf {
    let f = Path::new(file);
    if f.is_absolute() { return f.into() }
    plan.and_then(|p| p.parent()).map_or(f.to_path_buf(), |d| d.join(f))
}

/// What changes from the objects `old` to `new`.
pub fn diff(old: &[Obj], new: &[Obj]) -> Changes {
    let by_uid: HashMap<&str, usize> = old.iter().enumerate().filter(|(_, o)| !o.uid.is_empty()).map(|(k, o)| (o.uid.as_str(), k)).collect();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (k, o) in old.iter().enumerate() { by_key.entry(o.key()).or_insert(k); }
    let mut seen = vec![false; old.len()];
    let mut c = Changes::default();
    let note = |c: &mut Changes, s: String| if c.list.len() < 50 { c.list.push(s) };
    for o in new {
        if let Some(&k) = by_uid.get(o.uid.as_str()).filter(|_| !o.uid.is_empty()) {
            seen[k] = true;
            if old[k].tag != o.tag { c.renamed += 1; note(&mut c, format!("Renamed: {} → {}", old[k].tag, o.tag)) } // i18n
        } else if let Some(&k) = by_key.get(&o.key()).filter(|&&k| !seen[k]) {
            seen[k] = true;
            c.by_tag += 1;
        } else { c.added += 1; note(&mut c, format!("Added: {} ({})", o.tag, o.kind)) } // i18n
    }
    for (k, o) in old.iter().enumerate() { if !seen[k] { c.removed += 1; note(&mut c, format!("Removed: {} ({})", o.tag, o.kind)) } } // i18n
    c
}

/// Links the model in (or takes it out, with None): on a re-read, what changed is kept, and links made
/// by hand to a renamed object (same uid, new tag) follow it.
pub fn set_model(p: &mut Project, model: Option<Model>) {
    let mut l = (*p.model4d).clone();
    if let Some(m) = &model {
        if let Some(old) = &l.model {
            l.changes = Some(diff(&old.objects, &m.objects));
            let by_uid: HashMap<&str, &Obj> = m.objects.iter().filter(|o| !o.uid.is_empty()).map(|o| (o.uid.as_str(), o)).collect();
            for k in &mut l.links { if let Some(o) = by_uid.get(k.uid.as_str()) { k.key = o.key() } }
        } else { l.changes = None }
    } else { l.changes = None }
    l.model = model;
    p.model4d = Shared::new(l);
}

// ---------------------------------------------------------------------------------------------
// Patterns and rules

/// A compiled pattern: alternatives (split at commas), each lowercase; None matches everything.
struct Pat(Option<Vec<Vec<char>>>);
impl Pat {
    fn new(s: &str) -> Pat {
        let v: Vec<Vec<char>> = s.split(',').map(|a| a.trim().to_lowercase().chars().collect::<Vec<_>>()).filter(|a| !a.is_empty()).collect();
        Pat(if v.is_empty() || v.iter().any(|a| a.iter().all(|&c| c == '*')) { None } else { Some(v) })
    }
    /// The one literal text it matches, when it has no wildcard and one alternative.
    fn literal(&self) -> Option<String> { match &self.0 { Some(v) if v.len() == 1 && !v[0].iter().any(|&c| c == '*' || c == '?') => Some(v[0].iter().collect()), _ => None } }
    fn hit(&self, s: &str) -> bool {
        let Some(v) = &self.0 else { return true };
        let t: Vec<char> = s.to_lowercase().chars().collect();
        v.iter().any(|p| glob(p, &t))
    }
}
/// `*` and `?` wildcards, iteratively (no recursion, linear in practice).
fn glob(p: &[char], t: &[char]) -> bool {
    let (mut i, mut j, mut star, mut mark) = (0, 0, None, 0);
    while j < t.len() {
        if i < p.len() && (p[i] == '?' || p[i] == t[j]) { i += 1; j += 1 }
        else if i < p.len() && p[i] == '*' { star = Some(i); mark = j; i += 1 }
        else if let Some(s) = star { i = s + 1; mark += 1; j = mark }
        else { return false }
    }
    while i < p.len() && p[i] == '*' { i += 1 }
    i == p.len()
}
/// Whether `s` is matched by the pattern (for the window's filters).
pub fn matches(pattern: &str, s: &str) -> bool { Pat::new(pattern).hit(s) }

struct Compiled { kind: Pat, area: Pat, tag: Pat, line: Pat }
impl Compiled {
    fn new(r: &Rule) -> Compiled { Compiled { kind: Pat::new(&r.kind), area: Pat::new(&r.area), tag: Pat::new(&r.tag), line: Pat::new(&r.line) } }
    fn hit(&self, o: &Obj) -> bool {
        (self.kind.hit(&o.kind) || self.kind.hit(&o.ty)) && (self.area.hit(&o.area) || self.area.0.is_some() && self.area.hit(&o.unit))
            && self.tag.hit(&o.tag) && self.line.hit(if o.ty == "line" { &o.tag } else { &o.line })
    }
}

// ---------------------------------------------------------------------------------------------
// Resolving the links

/// How an object's link was found: by hand, by uid or by tag (the uid changed), or by a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum How { Uid, Tag, Rule }

/// The links worked out on the model: per object its (task index, role, how); manual links whose
/// object has gone or whose task was deleted; each rule's objects.
pub struct Res { pub of: Vec<Vec<(usize, Role, How)>>, pub gone: Vec<usize>, pub no_task: Vec<usize>, pub rule_hits: Vec<usize>, pub rule_any: Vec<bool>, pub by_tag: usize }

pub fn resolve(p: &Project) -> Res {
    let l = &p.model4d;
    let objs: &[Obj] = l.model.as_ref().map_or(&[], |m| &m.objects[..]);
    let task: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    let mut r = Res { of: vec![vec![]; objs.len()], gone: vec![], no_task: vec![], rule_hits: vec![0; l.rules.len()], rule_any: vec![false; l.rules.len()], by_tag: 0 };
    if !l.links.is_empty() {
        let by_uid: HashMap<&str, usize> = objs.iter().enumerate().filter(|(_, o)| !o.uid.is_empty()).map(|(k, o)| (o.uid.as_str(), k)).collect();
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for (k, o) in objs.iter().enumerate() { by_key.entry(o.key()).or_insert(k); }
        for (n, k) in l.links.iter().enumerate() {
            let hit = by_uid.get(k.uid.as_str()).filter(|_| !k.uid.is_empty()).map(|&o| (o, How::Uid)).or_else(|| by_key.get(&k.key).map(|&o| (o, How::Tag)));
            let Some((o, how)) = hit else { r.gone.push(n); continue };
            let Some(&i) = task.get(&k.task) else { r.no_task.push(n); continue };
            if how == How::Tag { r.by_tag += 1 }
            if !r.of[o].iter().any(|x| x.0 == i && x.1 == k.role) { r.of[o].push((i, k.role, how)) }
        }
    }
    if !l.rules.is_empty() {
        // Each rule is indexed by its most telling literal (tag, line, kind); the others are tried on every object.
        let c: Vec<Compiled> = l.rules.iter().map(Compiled::new).collect();
        type Index = HashMap<String, Vec<usize>>;
        let (mut by_tag, mut by_line, mut by_kind, mut wild): (Index, Index, Index, Vec<usize>) = Default::default();
        for (k, x) in c.iter().enumerate() {
            if let Some(t) = x.tag.literal() { by_tag.entry(t).or_default().push(k) } else if let Some(t) = x.line.literal() { by_line.entry(t).or_default().push(k) } else if let Some(t) = x.kind.literal() { by_kind.entry(t).or_default().push(k) } else { wild.push(k) }
        }
        let none = vec![];
        let mut cand: Vec<usize> = vec![];
        for (o, ob) in objs.iter().enumerate() {
            let lo = |s: &str| s.to_lowercase();
            cand.clear();
            cand.extend(by_tag.get(&lo(&ob.tag)).unwrap_or(&none));
            cand.extend(by_line.get(&lo(if ob.ty == "line" { &ob.tag } else { &ob.line })).unwrap_or(&none));
            cand.extend(by_kind.get(&lo(&ob.kind)).unwrap_or(&none));
            if ob.kind != ob.ty { cand.extend(by_kind.get(&lo(&ob.ty)).unwrap_or(&none)) }
            cand.extend(&wild);
            cand.sort_unstable();
            cand.dedup();
            let mut first = true;
            for &k in &cand {
                if !c[k].hit(ob) { continue }
                r.rule_any[k] = true;
                if !first || !r.of[o].is_empty() { continue }
                // A rule whose task was deleted links nothing and leaves the object to the rules after it.
                if let Some(&i) = task.get(&l.rules[k].task) { r.of[o].push((i, l.rules[k].role, How::Rule)); r.rule_hits[k] += 1; first = false }
            }
        }
    }
    r
}

// ---------------------------------------------------------------------------------------------
// States over time

/// An object's state on a date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State { NotStarted, InProgress, Complete, Temporary, Removed }
pub const STATES: [State; 5] = [State::NotStarted, State::InProgress, State::Complete, State::Temporary, State::Removed];
impl State { pub fn name(self) -> &'static str { match self { State::NotStarted => "not_started", State::InProgress => "in_progress", State::Complete => "complete", State::Temporary => "temporary", State::Removed => "removed" } } }

/// Each task's start and finish, planned (baseline 0, else the schedule) or now (actual and forecast).
pub fn dates(c: &Calc, planned: bool) -> Vec<(i64, i64)> {
    (0..c.p.tasks.len()).map(|i| {
        let (s, f) = (c.s.es[i], c.s.ef[i].max(c.s.es[i]));
        if planned { c.p.tasks[i].bls.get(&0).map_or((s, f), |b| (b.start, b.finish.max(b.start))) } else { (s, f) }
    }).collect()
}

/// The calendar each task was scheduled on, as an index into `c.s.cals` (the project calendar's when
/// the schedule has none): its own, else the project's; elapsed tasks the 24-hour clock; resource-dependent
/// tasks their resource's; with resource calendars on, the first assigned person's working time.
pub fn task_cal(c: &Calc, i: usize) -> Option<usize> { c.s.ci.get(i).copied().filter(|&k| k < c.s.cals.len()) }

/// A task's share done at instant `t` (0–100): working time through its span on the task's calendar;
/// now, a task under way is at its % complete on the status date and goes on from there.
fn share(pc: &WorkCal, (s, f): (i64, i64), t: i64, now: Option<(f64, i64)>) -> f64 {
    let frac = |a: i64, b: i64| { let w = pc.between(a, b).max(1) as f64; (pc.between(a, t.clamp(a, b)) as f64 / w).clamp(0.0, 1.0) };
    let x = match now {
        Some((pct, st)) if st > s && st < f => if t <= st { pct * frac(s, st) } else { pct + (100.0 - pct) * frac(st, f) },
        _ => 100.0 * frac(s, f),
    };
    (x * 10.0).round() / 10.0
}

/// The state of an object with links `ls` at instant `t` (the end of a day), and its % when in progress:
/// the link that started last by then decides; before any, the first link's state before it starts.
fn state(ls: &[(usize, Role, How)], d: &[(i64, i64)], t: i64, pct: &dyn Fn(usize) -> f64) -> (State, f64) {
    let Some(&(i, role, _)) = ls.iter().filter(|x| d[x.0].0 < t).max_by_key(|x| d[x.0].0) else {
        let first = ls.iter().min_by_key(|x| d[x.0].0);
        return (if first.is_some_and(|x| x.1 == Role::Remove) { State::Complete } else { State::NotStarted }, 0.0);
    };
    let done = d[i].1 <= t;
    match (role, done) {
        (Role::Build, false) => (State::InProgress, pct(i)),
        (Role::Build, true) => (State::Complete, 100.0),
        (Role::Temporary, false) => (State::Temporary, pct(i)),
        (Role::Remove, false) => (State::InProgress, pct(i)),
        (_, true) => (State::Removed, 100.0),
    }
}

/// Counts by state for one area and kind.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Group { pub area: String, pub kind: String, pub counts: [usize; 5] }
/// A task in progress on the date: its objects and its % then.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Active { pub uid: u32, pub id: String, pub name: String, pub start: i64, pub finish: i64, pub pct: f64, pub objects: usize, pub critical: bool }

/// The preview on a date: counts by state (all, and per area and kind), the tasks in progress, and
/// the timeline (every day a linked task starts or finishes, planned and now).
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Preview { pub date: String, pub planned: bool, pub counts: [usize; 5], pub unlinked: usize, pub groups: Vec<Group>, pub active: Vec<Active>, pub more: usize, pub timeline: Vec<String>, pub start: Option<String>, pub finish: Option<String>, pub status: Option<String> }

/// Each object's state on `day` (at its end), planned or now, and its % when in progress.
pub fn states(c: &Calc, r: &Res, day: NaiveDate, planned: bool) -> Vec<(State, f64)> {
    let d = dates(c, planned);
    let pc = WorkCal::new(c.p.cal(None));
    let cal = |i: usize| task_cal(c, i).map_or(&pc, |k| &c.s.cals[k]);
    let t = at(day) + DAY;
    let st = c.p.status.map(|s| at(s) + DAY);
    let memo: std::cell::RefCell<HashMap<usize, f64>> = Default::default();
    let pct = |i: usize| -> f64 {
        if let Some(&x) = memo.borrow().get(&i) { return x }
        let now = if planned { None } else { st.map(|s| (c.p.tasks[i].pct.min(100.0), s)) };
        let x = share(cal(i), d[i], t, now);
        memo.borrow_mut().insert(i, x);
        x
    };
    let mut out = Vec::with_capacity(r.of.len());
    for ls in &r.of { out.push(if ls.is_empty() { (State::NotStarted, 0.0) } else { state(ls, &d, t, &pct) }) }
    out
}

pub fn preview(c: &Calc, day: NaiveDate, planned: bool) -> Preview {
    let r = resolve(c.p);
    let objs: &[Obj] = c.p.model4d.model.as_ref().map_or(&[], |m| &m.objects[..]);
    let s = states(c, &r, day, planned);
    let iso = |t: i64| date_of(t).to_string();
    let mut v = Preview { date: day.to_string(), planned, status: c.p.status.map(|d| d.to_string()), ..Default::default() };
    let mut g: HashMap<(&str, &str), usize> = HashMap::new();
    let mut act: HashMap<usize, (usize, f64)> = HashMap::new();
    let t = at(day) + DAY;
    let d = dates(c, planned);
    for (o, (st, pct)) in s.iter().enumerate() {
        if r.of[o].is_empty() { v.unlinked += 1; continue }
        let k = STATES.iter().position(|x| x == st).unwrap_or(0);
        v.counts[k] += 1;
        let gi = *g.entry((objs[o].area.as_str(), objs[o].kind.as_str())).or_insert_with(|| { v.groups.push(Group { area: objs[o].area.clone(), kind: objs[o].kind.clone(), counts: [0; 5] }); v.groups.len() - 1 });
        v.groups[gi].counts[k] += 1;
        if matches!(st, State::InProgress | State::Temporary) {
            if let Some(&(i, ..)) = r.of[o].iter().filter(|x| d[x.0].0 < t && d[x.0].1 > t).max_by_key(|x| d[x.0].0) { let a = act.entry(i).or_insert((0, *pct)); a.0 += 1 }
        }
    }
    v.groups.sort_by(|a, b| a.area.cmp(&b.area).then(a.kind.cmp(&b.kind)));
    let mut a: Vec<Active> = act.into_iter().map(|(i, (n, pct))| Active { uid: c.p.tasks[i].uid, id: act_id(c, i), name: c.p.tasks[i].name.clone(), start: d[i].0, finish: d[i].1, pct, objects: n, critical: c.s.critical(c.p, i) }).collect();
    a.sort_by_key(|x| (x.start, x.uid));
    v.more = a.len().saturating_sub(200);
    a.truncate(200);
    v.active = a;
    let (tl, s0, f0) = timeline(c, &r);
    v.timeline = tl.into_iter().map(|d| d.to_string()).collect();
    (v.start, v.finish) = (s0.map(iso), f0.map(|f| iso(f - 1)));
    v
}

/// Every day a linked task starts or finishes (planned and now), in order; and the first start and last finish.
pub fn timeline(c: &Calc, r: &Res) -> (Vec<NaiveDate>, Option<i64>, Option<i64>) {
    let used: HashSet<usize> = r.of.iter().flatten().map(|x| x.0).collect();
    let mut days: Vec<NaiveDate> = vec![];
    let (mut s0, mut f0) = (None::<i64>, None::<i64>);
    for planned in [true, false] {
        let d = dates(c, planned);
        for &i in &used {
            let (s, f) = d[i];
            days.push(date_of(s));
            days.push(date_of((f - 1).max(s)));
            s0 = Some(s0.map_or(s, |x| x.min(s)));
            f0 = Some(f0.map_or(f, |x| x.max(f)));
        }
    }
    days.sort_unstable();
    days.dedup();
    (days, s0, f0)
}

fn act_id(c: &Calc, i: usize) -> String { let t = &c.p.tasks[i]; if t.code.is_empty() { (i + 1).to_string() } else { t.code.clone() } }

// ---------------------------------------------------------------------------------------------
// Checks

/// An object named in a check.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct ObjRef { pub uid: String, pub tag: String, pub kind: String }
/// A check: its key, what it found, and the tasks and objects (the first 50 of each).
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Check { pub key: String, pub name: String, pub count: usize, pub text: String, pub tasks: Vec<u32>, pub objects: Vec<ObjRef> }

fn oref(o: &Obj) -> ObjRef { ObjRef { uid: o.uid.clone(), tag: o.tag.clone(), kind: o.kind.clone() } }

/// The checks: objects linked to no task; tasks that should have objects and have none (or, with no
/// code or WBS chosen, how many work tasks have none); links whose object has gone (or whose task was
/// deleted); objects linked to two tasks at once with different roles (overlapping now); rules that match nothing.
pub fn checks(c: &Calc, r: &Res) -> Vec<Check> {
    let (p, s) = (c.p, &c.s);
    let l = &p.model4d;
    let objs: &[Obj] = l.model.as_ref().map_or(&[], |m| &m.objects[..]);
    let mut v = vec![];
    // 1. Objects linked to no task.
    let un: Vec<usize> = (0..objs.len()).filter(|&o| r.of[o].is_empty()).collect();
    v.push(Check { key: "unlinked".into(), name: "Objects linked to no task".into(), count: un.len(), // i18n
        text: if un.is_empty() { "Every object of the model is linked to a task.".into() } else { format!("{} of {} objects are linked to no task: link them by hand or add a rule.", un.len(), objs.len()) }, // i18n
        tasks: vec![], objects: un.iter().take(50).map(|&o| oref(&objs[o])).collect() });
    // 2. Work tasks with no objects: those chosen by code or WBS, else a count.
    let mut has = vec![false; p.tasks.len()];
    for x in r.of.iter().flatten() { has[x.0] = true }
    let work = |i: usize| !s.summary[i] && !s.off[i] && !s.loe[i] && !crate::milestones::is_milestone(c, i);
    let (code, val) = l.opts.code.split_once('=').map_or((l.opts.code.trim(), None), |(a, b)| (a.trim(), Some(b.trim())));
    let chosen = !code.is_empty() || !l.opts.wbs.is_empty();
    let wbs: HashSet<u32> = l.opts.wbs.iter().copied().collect();
    let mut under = vec![false; p.tasks.len()];
    if !wbs.is_empty() {
        let mut st: Vec<(u8, bool)> = vec![];
        for (i, t) in p.tasks.iter().enumerate() {
            while st.last().is_some_and(|x| x.0 >= t.level) { st.pop(); }
            let inside = st.last().is_some_and(|x| x.1);
            under[i] = inside;
            st.push((t.level, inside || wbs.contains(&t.uid)));
        }
    }
    let want = |i: usize| !chosen || (!code.is_empty() && p.tasks[i].codes.get(code).is_some_and(|x| !x.is_empty() && val.is_none_or(|v| x.eq_ignore_ascii_case(v)))) || under[i];
    let none: Vec<usize> = (0..p.tasks.len()).filter(|&i| work(i) && want(i) && !has[i]).collect();
    v.push(Check { key: "no_objects".into(), name: "Tasks with no objects".into(), count: none.len(), // i18n
        text: match (chosen, none.len()) {
            (_, 0) => "Every task that should build something has objects.".into(), // i18n
            (true, n) => format!("{n} tasks that should have objects (by the chosen code or WBS) have none."), // i18n
            (false, n) => format!("{n} work tasks have no objects (choose a code or WBS in the settings to list the ones that should)."), // i18n
        }, tasks: if chosen { none.iter().take(50).map(|&i| p.tasks[i].uid).collect() } else { vec![] }, objects: vec![] });
    // 3. Links whose object has gone, or whose task was deleted.
    let gone: Vec<&Link> = r.gone.iter().chain(&r.no_task).map(|&n| &l.links[n]).collect();
    v.push(Check { key: "gone".into(), name: "Links to objects that have gone".into(), count: gone.len(), // i18n
        text: if gone.is_empty() { "Every link finds its object and its task.".into() } else { format!("{} links find no object in the model ({} more find no task): re-read the model, link again or remove them.", r.gone.len(), r.no_task.len()) }, // i18n
        tasks: gone.iter().map(|k| k.task).filter(|t| *t != 0).take(50).collect(), objects: gone.iter().take(50).map(|k| ObjRef { uid: k.uid.clone(), tag: k.key.rsplit(':').next().unwrap_or("").into(), kind: k.key.split(':').nth(1).unwrap_or("").into() }).collect() });
    // 4. Objects linked to tasks that overlap now with different roles.
    let d = dates(c, false);
    let (mut n, mut tasks, mut ob) = (0, vec![], vec![]);
    for (o, ls) in r.of.iter().enumerate() {
        if ls.len() < 2 { continue }
        let hit = ls.iter().enumerate().find_map(|(a, x)| ls[a + 1..].iter().find(|y| y.0 != x.0 && y.1 != x.1 && d[x.0].0 < d[y.0].1 && d[y.0].0 < d[x.0].1).map(|y| (x.0, y.0)));
        if let Some((a, b)) = hit { n += 1; if ob.len() < 50 { ob.push(oref(&objs[o])) } for i in [a, b] { if tasks.len() < 50 && !tasks.contains(&p.tasks[i].uid) { tasks.push(p.tasks[i].uid) } } }
    }
    v.push(Check { key: "conflict".into(), name: "Objects in two tasks at once".into(), count: n, // i18n
        text: if n == 0 { "No object is built, put up or taken away by two tasks at the same time.".into() } else { format!("{n} objects are linked to two tasks that overlap, with different roles (build, temporary, remove): one should follow the other.") }, tasks, objects: ob }); // i18n
    // 5. Rules that match nothing (or only objects linked before them).
    let idle: Vec<usize> = (0..l.rules.len()).filter(|&k| r.rule_hits[k] == 0).collect();
    v.push(Check { key: "rule_none".into(), name: "Rules that match nothing".into(), count: idle.len(), // i18n
        text: if idle.is_empty() { "Every rule links at least one object.".into() } else { format!("{} rules link no object: {}.", idle.len(), idle.iter().take(10).map(|&k| rule_text(&l.rules[k]) + if r.rule_any[k] { " (its objects are taken by an earlier rule or by hand)" } else { "" }).collect::<Vec<_>>().join("; ")) }, // i18n
        tasks: idle.iter().map(|&k| l.rules[k].task).filter(|t| *t != 0).take(50).collect(), objects: vec![] });
    v
}

/// A rule as text: "kind pump, tag P-*".
pub fn rule_text(r: &Rule) -> String {
    let v: Vec<String> = [("kind", &r.kind), ("area", &r.area), ("tag", &r.tag), ("line", &r.line)].iter().filter(|x| !x.1.trim().is_empty()).map(|(k, x)| format!("{k} {}", x.trim())).collect();
    if v.is_empty() { "every object".into() } else { v.join(", ") } // i18n
}

// ---------------------------------------------------------------------------------------------
// The window's view

/// An object row: its links as (task uid, role), how they were found.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct ObjRow { pub n: usize, pub uid: String, pub tag: String, #[serde(rename = "type")] pub ty: String, pub kind: String, pub area: String, pub line: String, pub tasks: Vec<(u32, String, Role)>, pub how: Option<How> }
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct RuleRow { #[serde(flatten)] pub rule: Rule, pub task_name: String, pub objects: usize, pub text: String }
/// The filter of the object list: kind (or type), area, linked ("yes", "no" or "" for all), text in the tag.
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct Filter { pub kind: String, pub area: String, pub linked: String, pub text: String, pub limit: usize, /** Tasks to name (the window's selection). */ pub tasks: Vec<u32> }

/// The 4D Link dialog: the model, the filtered objects (the first `limit`, 500 by default), the kinds
/// and areas to filter by, the rules with what each links, the checks and the totals.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct View {
    pub file: String, pub name: String, pub hash: String, pub read: String,
    pub objects: usize, pub linked: usize, pub by_hand: usize, pub by_rule: usize, pub by_tag: usize,
    pub rows: Vec<ObjRow>, pub matching: usize, pub kinds: Vec<(String, usize)>, pub areas: Vec<(String, usize)>,
    pub rules: Vec<RuleRow>, pub checks: Vec<Check>, pub changes: Option<Changes>, pub opts: Opts, pub links: usize,
    /// The tasks asked for by uid (at most 200), with their names and whether each is a summary.
    pub picked: Vec<(u32, String, bool)>,
}

pub fn view(c: &Calc, f: &Filter) -> View {
    let p = c.p;
    let l = &p.model4d;
    let r = resolve(p);
    let objs: &[Obj] = l.model.as_ref().map_or(&[], |m| &m.objects[..]);
    let mut v = View { objects: objs.len(), rules: vec![], opts: l.opts.clone(), changes: l.changes.clone(), links: l.links.len(), by_tag: r.by_tag, ..Default::default() };
    if let Some(m) = &l.model { (v.file, v.name, v.hash, v.read) = (m.file.clone(), m.name.clone(), m.hash.clone(), m.read.clone()) }
    let (mut kinds, mut areas): (HashMap<&str, usize>, HashMap<&str, usize>) = Default::default();
    let text = f.text.trim().to_lowercase();
    let limit = if f.limit == 0 { 500 } else { f.limit.min(5000) };
    let (kp, ap) = (Pat::new(&f.kind), Pat::new(&f.area));
    for (o, ob) in objs.iter().enumerate() {
        let ls = &r.of[o];
        if !ls.is_empty() { v.linked += 1; if ls[0].2 == How::Rule { v.by_rule += 1 } else { v.by_hand += 1 } }
        *kinds.entry(&ob.kind).or_default() += 1;
        *areas.entry(&ob.area).or_default() += 1;
        let ok = (kp.hit(&ob.kind) || kp.hit(&ob.ty)) && ap.hit(&ob.area) && match f.linked.as_str() { "yes" => !ls.is_empty(), "no" => ls.is_empty(), _ => true }
            && (text.is_empty() || ob.tag.to_lowercase().contains(&text) || ob.line.to_lowercase().contains(&text));
        if !ok { continue }
        v.matching += 1;
        if v.rows.len() < limit { v.rows.push(ObjRow { n: o, uid: ob.uid.clone(), tag: ob.tag.clone(), ty: ob.ty.clone(), kind: ob.kind.clone(), area: ob.area.clone(), line: ob.line.clone(), tasks: ls.iter().map(|x| (p.tasks[x.0].uid, p.tasks[x.0].name.clone(), x.1)).collect(), how: ls.first().map(|x| x.2) }) }
    }
    let sorted = |m: HashMap<&str, usize>| { let mut x: Vec<(String, usize)> = m.into_iter().map(|(k, n)| (k.to_string(), n)).collect(); x.sort(); x };
    (v.kinds, v.areas) = (sorted(kinds), sorted(areas));
    let name: HashMap<u32, &str> = p.tasks.iter().map(|t| (t.uid, t.name.as_str())).collect();
    v.rules = l.rules.iter().zip(&r.rule_hits).map(|(x, &n)| RuleRow { rule: x.clone(), task_name: name.get(&x.task).map_or(String::new(), |s| s.to_string()), objects: n, text: rule_text(x) }).collect();
    v.checks = checks(c, &r);
    let at: HashMap<u32, usize> = if f.tasks.is_empty() { HashMap::new() } else { p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect() };
    v.picked = f.tasks.iter().filter_map(|u| at.get(u)).take(200).map(|&i| (p.tasks[i].uid, p.tasks[i].name.clone(), c.s.summary[i])).collect();
    v
}

// ---------------------------------------------------------------------------------------------
// Edits (through doc.rs operations)

/// Links each object (uid, key) to each task with `role`; with `remove`, takes those links out
/// (with no tasks: every link the objects have by hand).
pub fn link(p: &mut Project, objects: &[(String, String)], tasks: &[u32], role: Role, remove: bool) -> Result<usize, String> {
    if objects.is_empty() { return Err("Choose the objects first.".into()) }
    let objects = &ident(p, objects);
    let uids: HashSet<u32> = p.tasks.iter().map(|t| t.uid).collect();
    if let Some(t) = tasks.iter().find(|t| !uids.contains(t)) { return Err(format!("There is no task {t}.")) }
    if !remove && tasks.is_empty() { return Err("Choose the tasks to link the objects to.".into()) }
    let mut l = (*p.model4d).clone();
    let same = |k: &Link, (u, key): &(String, String)| if !u.is_empty() && !k.uid.is_empty() { k.uid == *u } else { k.key == *key };
    let n0 = l.links.len();
    if remove {
        l.links.retain(|k| !objects.iter().any(|o| same(k, o) && (tasks.is_empty() || tasks.contains(&k.task))));
        let n = n0 - l.links.len();
        p.model4d = Shared::new(l);
        return Ok(n);
    }
    let mut have: HashSet<(String, u32)> = l.links.iter().map(|k| (if k.uid.is_empty() { k.key.clone() } else { k.uid.clone() }, k.task)).collect();
    for (u, key) in objects {
        for &t in tasks {
            let id = if u.is_empty() { key.clone() } else { u.clone() };
            if have.insert((id.clone(), t)) { l.links.push(Link { uid: u.clone(), key: key.clone(), task: t, role }) }
            else if let Some(k) = l.links.iter_mut().find(|k| same(k, &(u.clone(), key.clone())) && k.task == t) { k.role = role }
        }
    }
    let n = l.links.len() - n0;
    p.model4d = Shared::new(l);
    Ok(n)
}

/// Fills in what an object reference leaves out from the model: the key of a uid, the uid of a key.
fn ident(p: &Project, objects: &[(String, String)]) -> Vec<(String, String)> {
    let objs: &[Obj] = p.model4d.model.as_ref().map_or(&[], |m| &m.objects[..]);
    let by_uid: HashMap<&str, &Obj> = if objects.iter().any(|(u, k)| !u.is_empty() && k.is_empty()) { objs.iter().filter(|o| !o.uid.is_empty()).map(|o| (o.uid.as_str(), o)).collect() } else { HashMap::new() };
    let by_key: HashMap<String, &Obj> = if objects.iter().any(|(u, k)| u.is_empty() && !k.is_empty()) { objs.iter().map(|o| (o.key(), o)).collect() } else { HashMap::new() };
    objects.iter().map(|(u, k)| match (u.is_empty(), k.is_empty()) {
        (false, true) => (u.clone(), by_uid.get(u.as_str()).map_or(String::new(), |o| o.key())),
        (true, false) => (by_key.get(k).map_or(String::new(), |o| o.uid.clone()), k.clone()),
        _ => (u.clone(), k.clone()),
    }).filter(|(u, k)| !u.is_empty() || !k.is_empty()).collect()
}

/// Sets the role of objects: their links by hand take it; an object linked only by a rule gets a link by
/// hand to the rule's task with the role (so the rule no longer decides for it).
pub fn set_role(p: &mut Project, objects: &[(String, String)], role: Role) -> Result<usize, String> {
    let objects = &ident(p, objects);
    let r = resolve(p);
    let objs: Vec<Obj> = p.model4d.model.as_ref().map_or(vec![], |m| m.objects.to_vec());
    let at: HashMap<&str, usize> = objs.iter().enumerate().filter(|(_, o)| !o.uid.is_empty()).map(|(k, o)| (o.uid.as_str(), k)).collect();
    let kat: HashMap<String, usize> = objs.iter().enumerate().map(|(k, o)| (o.key(), k)).collect();
    let mut l = (*p.model4d).clone();
    let mut n = 0;
    for (u, key) in objects {
        let by_hand: Vec<&mut Link> = l.links.iter_mut().filter(|k| if !u.is_empty() && !k.uid.is_empty() { k.uid == *u } else { k.key == *key }).collect();
        if !by_hand.is_empty() { for k in by_hand { k.role = role; n += 1 } continue }
        let Some(&o) = at.get(u.as_str()).or_else(|| kat.get(key)) else { continue };
        for &(i, _, _) in &r.of[o] { l.links.push(Link { uid: objs[o].uid.clone(), key: objs[o].key(), task: p.tasks[i].uid, role }); n += 1 }
    }
    if n == 0 { return Err("These objects are not linked to a task yet: link them first.".into()) }
    p.model4d = Shared::new(l);
    Ok(n)
}

/// Replaces the rules (in order); new ones (id 0) get ids.
pub fn set_rules(p: &mut Project, mut rules: Vec<Rule>) -> Result<(), String> {
    if rules.len() > 10_000 { return Err("A plan has at most 10,000 rules.".into()) }
    let uids: HashSet<u32> = p.tasks.iter().map(|t| t.uid).collect();
    let mut next = rules.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    let mut seen = HashSet::new();
    for r in &mut rules {
        if r.task != 0 && !uids.contains(&r.task) { return Err(format!("There is no task {} for the rule {}.", r.task, rule_text(r))) }
        for s in [&mut r.kind, &mut r.area, &mut r.tag, &mut r.line] { *s = s.trim().chars().take(500).collect() }
        if r.id == 0 || !seen.insert(r.id) { r.id = next; next += 1; seen.insert(r.id); }
    }
    let mut l = (*p.model4d).clone();
    l.rules = rules;
    p.model4d = Shared::new(l);
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// The 4D file

/// The 4D file's name beside the plan: "Plan.dplan" → "Plan.d4d.json".
pub fn beside(plan: &Path) -> std::path::PathBuf {
    let stem = plan.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "plan".into());
    plan.with_file_name(format!("{stem}.d4d.json"))
}

/// The 4D file (docs/formats/4d-link.md): the plan, the model it links to, the linked tasks with their
/// planned and now dates, and the linked objects with their tasks, roles and how they were found.
#[derive(Serialize)]
pub struct D4d<'a> { pub app: &'static str, pub version: &'static str, pub format: u32, pub plan: String, pub status_date: Option<String>, pub calendar_day_minutes: i64, pub calendars: Vec<D4dCal>, pub model: D4dModel, pub tasks: Vec<D4dTask>, pub objects: Vec<D4dObj<'a>> }
#[derive(Serialize)]
pub struct D4dModel { pub file: String, pub name: String, pub hash: String, pub objects: usize, pub linked: usize }
#[derive(Serialize)]
pub struct D4dTask { pub uid: u32, pub id: String, pub name: String, pub planned_start: String, pub planned_finish: String, pub start: String, pub finish: String, pub pct: u8, pub critical: bool, pub started: bool, pub done: bool, pub calendar: usize }
#[derive(Serialize)]
pub struct D4dObj<'a> { pub uid: &'a str, pub tag: &'a str, #[serde(rename = "type")] pub ty: &'a str, pub kind: &'a str, #[serde(skip_serializing_if = "str::is_empty")] pub area: &'a str, #[serde(skip_serializing_if = "str::is_empty")] pub line: &'a str, pub links: Vec<D4dLink>, pub how: How }
#[derive(Serialize)]
pub struct D4dLink { pub task: u32, pub role: Role }
/// A calendar: each weekday's working periods (Monday first) and the dated exceptions over the tasks' span.
#[derive(Serialize)]
pub struct D4dCal { pub name: String, pub week: Vec<Vec<[String; 2]>>, pub exceptions: Vec<D4dExc> }
#[derive(Serialize)]
pub struct D4dExc { pub from: String, pub to: String, pub work: Vec<[String; 2]> }

fn hm(m: i64) -> String { format!("{:02}:{:02}", m / 60, m % 60) }
fn periods(v: &[(i64, i64)]) -> Vec<[String; 2]> { v.iter().map(|&(s, e)| [hm(s), hm(e)]).collect() }

/// The calendars of the tasks `used` (the project calendar first, then in the schedule's order) and each
/// task's index among them; exceptions listed from a year before the first date to a year after the last.
fn d4d_cals(c: &Calc, used: &[usize], span: (i64, i64)) -> (Vec<D4dCal>, Vec<usize>) {
    let p = c.p;
    let def = p.calendars.iter().position(|x| x.name == p.calendar).unwrap_or(0);
    let pc = WorkCal::new(p.cal(None));
    let of: Vec<usize> = used.iter().map(|&i| task_cal(c, i).unwrap_or(usize::MAX)).collect();
    let mut ks: Vec<usize> = of.clone();
    ks.sort_unstable_by_key(|&k| (k != def, k));
    ks.dedup();
    let name = |k: usize| -> String {
        let n = p.calendars.len();
        if k == usize::MAX { return p.cal(None).name.clone() }
        if k < n { return p.calendars[k].name.clone() }
        if k == n { return "24 Hours".into() }
        if let Some(r) = c.s.rcal.iter().position(|&x| x == k) { return format!("{}: {}", p.cal(p.resources[r].cal.as_deref()).name, p.resources[r].name) }
        // Where a task's own calendar meets a person's: named by both.
        let i = c.s.ci.iter().position(|&x| x == k).unwrap_or(0);
        let who = p.tasks.get(i).and_then(|t| t.res.iter().find_map(|a| p.res_idx(a.res))).map_or(String::new(), |r| format!(" + {}", p.resources[r].name));
        format!("{}{who}", p.cal(p.tasks.get(i).and_then(|t| t.cal.as_deref())).name)
    };
    let (a, b, y) = (date_of(span.0), date_of(span.1), chrono::Days::new(366));
    let (from, to) = (a.checked_sub_days(y).unwrap_or(a), b.checked_add_days(y).unwrap_or(b));
    let cals = ks.iter().map(|&k| {
        let (week, exc) = (if k == usize::MAX { &pc } else { &c.s.cals[k] }).listed(from, to);
        D4dCal { name: name(k), week: week.iter().map(|w| periods(w)).collect(),
            exceptions: exc.into_iter().map(|(a, b, h)| D4dExc { from: a.to_string(), to: b.to_string(), work: periods(h) }).collect() }
    }).collect();
    (cals, of.iter().map(|k| ks.iter().position(|x| x == k).unwrap_or(0)).collect())
}

fn d4d<'a>(c: &Calc, r: &Res, objs: &'a [Obj]) -> D4d<'a> {
    let p = c.p;
    let (pd, nd) = (dates(c, true), dates(c, false));
    let mut used: Vec<usize> = r.of.iter().flatten().map(|x| x.0).collect();
    used.sort_unstable();
    used.dedup();
    let inst = |t: i64| date_of(t).and_hms_opt(((t.rem_euclid(DAY)) / 60) as u32, (t.rem_euclid(60)) as u32, 0).map_or(String::new(), |d| d.format("%Y-%m-%dT%H:%M").to_string());
    let span = used.iter().flat_map(|&i| [pd[i], nd[i]]).fold(None, |a: Option<(i64, i64)>, (s, f)| Some(a.map_or((s, f), |a| (a.0.min(s), a.1.max(f))))).unwrap_or((at(p.start), at(p.start)));
    let (calendars, cal_of) = d4d_cals(c, &used, span);
    let tasks = used.iter().zip(&cal_of).map(|(&i, &calendar)| { let t = &p.tasks[i]; D4dTask { uid: t.uid, id: act_id(c, i), name: t.name.clone(), planned_start: inst(pd[i].0), planned_finish: inst(pd[i].1), start: inst(nd[i].0), finish: inst(nd[i].1),
        pct: c.pct[i].min(100), critical: c.s.critical(p, i), started: t.act_start.is_some() || t.pct > 0.0, done: t.act_finish.is_some() || t.pct >= 100.0, calendar } }).collect();
    let objects: Vec<D4dObj> = objs.iter().zip(&r.of).filter(|(_, ls)| !ls.is_empty()).map(|(o, ls)| D4dObj { uid: &o.uid, tag: &o.tag, ty: &o.ty, kind: &o.kind, area: &o.area, line: &o.line,
        links: ls.iter().map(|x| D4dLink { task: p.tasks[x.0].uid, role: x.1 }).collect(), how: ls[0].2 }).collect();
    let m = p.model4d.model.as_ref();
    let file = m.map_or(String::new(), |m| Path::new(&m.file).file_name().map_or(m.file.clone(), |f| f.to_string_lossy().into_owned()));
    D4d { app: "Datum Plan", version: env!("CARGO_PKG_VERSION"), format: 1, plan: p.name.clone(), status_date: p.status.map(|d| d.to_string()), calendar_day_minutes: p.day_min, calendars,
        model: D4dModel { file, name: m.map_or(String::new(), |m| m.name.clone()), hash: m.map_or(String::new(), |m| m.hash.clone()), objects: objs.len(), linked: objects.len() }, tasks, objects }
}

/// The 4D file as JSON.
pub fn export(c: &Calc) -> Value { serde_json::from_str(&export_text(c)).unwrap_or_default() }

/// The 4D file as text (LF line ends): pretty for a model of up to 20,000 objects, on one line above (a third of the size).
pub fn export_text(c: &Calc) -> String {
    let r = resolve(c.p);
    let objs: &[Obj] = c.p.model4d.model.as_ref().map_or(&[], |m| &m.objects[..]);
    let v = d4d(c, &r, objs);
    (if objs.len() > 20_000 { serde_json::to_string(&v) } else { serde_json::to_string_pretty(&v) }).unwrap_or_default() + "\n"
}

/// Writes the 4D file to `path`.
pub fn write(c: &Calc, path: &Path) -> Result<(), String> {
    if c.p.model4d.model.is_none() { return Err("The plan is not linked to a model: choose the model in Schedule › 4D Link first.".into()) }
    std::fs::write(path, export_text(c)).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

/// After a save or Update Period: writes the 4D file beside the plan when the plan asks for it.
pub fn auto_write(c: &Calc, plan: &Path) -> Option<Result<std::path::PathBuf, String>> {
    if !c.p.model4d.opts.auto || c.p.model4d.model.is_none() { return None }
    let out = beside(plan);
    Some(write(c, &out).map(|_| out))
}

/// Reads a 4D file back (for tests and tools): its tasks and objects as JSON.
pub fn read_file(text: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("This is not a 4D file ({e})."))?;
    if v["format"].as_u64() != Some(1) || v["app"].as_str().is_none() { return Err("This is not a 4D file of format 1.".into()) }
    Ok(v)
}

/// The text summary (the command line): the model, the totals and the checks.
pub fn text(c: &Calc) -> String {
    let v = view(c, &Filter { limit: 1, ..Default::default() });
    if v.file.is_empty() && v.rules.is_empty() && v.links == 0 { return "The plan is not linked to a model (give --model M.dlayout).".into() }
    let mut o = format!("4D link: {} ({}), {} objects: {} linked ({} by hand, {} by rules, {} found by tag), {} rules.\n", v.file, v.name, v.objects, v.linked, v.by_hand, v.by_rule, v.by_tag, v.rules.len());
    for k in &v.checks { o += &format!("  {} {}: {}\n", if k.count == 0 { "ok " } else { "!  " }, k.name, k.text) }
    o.trim_end().to_string()
}

/// Counts by state per area on a day (the report pack's item): (area, counts).
pub fn by_area(c: &Calc, day: NaiveDate) -> Vec<(String, [usize; 5])> {
    let pv = preview(c, day, false);
    let mut m: Vec<(String, [usize; 5])> = vec![];
    for g in &pv.groups {
        let a = if g.area.is_empty() { "(no area)".to_string() } else { g.area.clone() }; // i18n
        match m.iter_mut().find(|x| x.0 == a) { Some(x) => for k in 0..5 { x.1[k] += g.counts[k] }, None => m.push((a, g.counts)) }
    }
    m
}
