//! Three-way merge of plans: a starting point (`base`), our version (`ours`) and another version
//! (`theirs`: a vendor's revision of a package plan, or the same file saved by someone else). Every
//! task is matched across the three; each difference becomes a `Change`: changed by them, by us, or
//! by both (a conflict when the values differ). A change that would touch a protected date is flagged
//! and not taken unless chosen. `apply` takes the chosen changes into ours as one new plan (one Undo
//! step through `Op::Revision`); what we changed ourselves always stays.
use crate::{model::*, parse};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The revisions a plan has taken in: the version last accepted (their unique IDs; the starting point
/// of the next comparison), how its tasks map to the plan's (their uid → ours), and a record of each.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Revisions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<crate::carry::Shared<Project>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub map: Vec<(u32, u32)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<Accepted>,
}
impl Revisions {
    pub fn is_empty(&self) -> bool { self.base.is_none() && self.map.is_empty() && self.log.is_empty() }
}

/// One revision taken in: when, from which file, how many changes were taken and left, and each one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accepted { pub date: Option<NaiveDate>, pub source: String, pub taken: usize, pub left: usize, pub items: Vec<Item> }

/// One change decided: its kind, the task, our value, theirs, and whether theirs was taken.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item { pub kind: String, pub task: String, pub was: String, pub now: String, pub took: bool }

/// At most this many changes are kept in the record of one revision.
const KEEP_ITEMS: usize = 500;

/// One difference. `key` names it across calls (the selection refers to it); `kind` is a record kind
/// ("Added", "Deleted", "Name", "Duration", …); `uid` our task (0 when only theirs has it); `by` is
/// "theirs", "ours" or "both"; `take` the suggested choice (theirs changes not touching a protected
/// date); a conflict has no suggestion: the user picks mine or theirs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change { pub key: String, pub kind: String, pub uid: u32, pub id: String, pub name: String, pub base: String, pub ours: String, pub theirs: String, pub by: String, pub conflict: bool, pub protected: bool, pub take: bool }

/// Every change, with counts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChangeSet { pub changes: Vec<Change>, pub theirs: usize, pub ours: usize, pub conflicts: usize, pub protected: usize, pub matched: usize, pub tasks: usize }

/// The task fields compared, with their kind of change (the words of the change record).
pub const FIELDS: [(&str, &str); 11] = [("name", "Name"), ("dur", "Duration"), ("cons", "Constraint"), ("deadline", "Deadline"), ("cal", "Calendar"), ("astart", "Actual start"), ("afinish", "Actual finish"), ("pct", "% complete"), ("res", "Resources"), ("links", "Links"), ("notes", "Notes")]; // i18n

/// A taken-in revision as an operation's data: the three versions (ours is the plan the operation is
/// applied to), the choices by key (true = theirs), where it came from, and whether to keep theirs as
/// the starting point of the next revision (with a line in the record), and whether the parts of the
/// plan the task fields leave out are merged too (a shared plan's save, see `shared`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Take { pub base: Project, pub theirs: Project, pub map: Vec<(u32, u32)>, pub pick: BTreeMap<String, bool>, pub source: String, pub date: Option<NaiveDate>, pub keep: bool, pub extra: bool }

/// Outline numbers (1, 1.1, 1.2, 2…) from the tasks' levels.
fn outline(p: &Project) -> Vec<String> {
    let mut n: Vec<usize> = vec![];
    p.tasks.iter().map(|t| {
        let l = t.level as usize;
        n.truncate(l + 1);
        while n.len() < l + 1 { n.push(0) }
        n[l] += 1;
        n.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(".")
    }).collect()
}

/// For each task of `b`, the task of `a` it is (index). `hint` maps a's uids to b's first; then the same
/// unique ID with the same name or Activity ID; then the same Activity ID; then, for versions of one
/// plan (half the tasks matched so far), the same unique ID; then outline number and name; then name.
/// Every match is one task each side.
pub fn pair(a: &Project, b: &Project, hint: &[(u32, u32)]) -> Vec<Option<usize>> {
    let (na, nb) = (a.tasks.len(), b.tasks.len());
    let mut of: Vec<Option<usize>> = vec![None; nb];
    let mut used = vec![false; na];
    let ai: HashMap<u32, usize> = a.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    let bi: HashMap<u32, usize> = b.tasks.iter().enumerate().map(|(j, t)| (t.uid, j)).collect();
    for (x, y) in hint { if let (Some(&i), Some(&j)) = (ai.get(x), bi.get(y)) { if !used[i] && of[j].is_none() { of[j] = Some(i); used[i] = true } } }
    let name = |t: &Task| t.name.trim().to_lowercase();
    for (j, t) in b.tasks.iter().enumerate() {
        if of[j].is_some() { continue }
        if let Some(&i) = ai.get(&t.uid) { let u = &a.tasks[i]; if !used[i] && (name(u) == name(t) || (!t.code.is_empty() && u.code == t.code)) { of[j] = Some(i); used[i] = true } }
    }
    let unique = |of: &mut Vec<Option<usize>>, used: &mut Vec<bool>, ka: &dyn Fn(usize) -> Option<String>, kb: &dyn Fn(usize) -> Option<String>| {
        let mut fa: HashMap<String, Vec<usize>> = HashMap::new();
        for i in (0..na).filter(|&i| !used[i]) { if let Some(k) = ka(i) { fa.entry(k).or_default().push(i) } }
        let mut fb: HashMap<String, Vec<usize>> = HashMap::new();
        for j in (0..nb).filter(|&j| of[j].is_none()) { if let Some(k) = kb(j) { fb.entry(k).or_default().push(j) } }
        for (k, js) in fb { if let (Some([i]), [j]) = (fa.get(&k).map(|v| v.as_slice()), js.as_slice()) { of[*j] = Some(*i); used[*i] = true } }
    };
    let code = |p: &Project, i: usize| Some(p.tasks[i].code.trim().to_lowercase()).filter(|c| !c.is_empty());
    unique(&mut of, &mut used, &|i| code(a, i), &|j| code(b, j));
    if of.iter().flatten().count() * 2 >= na.min(nb) && na.min(nb) > 0 {
        for (j, t) in b.tasks.iter().enumerate() { if let Some(&i) = ai.get(&t.uid) { if of[j].is_none() && !used[i] { of[j] = Some(i); used[i] = true } } }
    }
    let (wa, wb) = (outline(a), outline(b));
    unique(&mut of, &mut used, &|i| Some(format!("{}\u{1}{}", wa[i], name(&a.tasks[i]))), &|j| Some(format!("{}\u{1}{}", wb[j], name(&b.tasks[j]))));
    unique(&mut of, &mut used, &|i| Some(name(&a.tasks[i])), &|j| Some(name(&b.tasks[j])));
    of
}

/// A field's value as text (also what is compared). Links are named by `key` (a task the three share).
fn val(p: &Project, t: &Task, f: &str, fmt: &str, key: &dyn Fn(u32) -> (String, String)) -> (String, String) {
    let d = |x: Option<NaiveDate>| x.map_or(String::new(), |d| d.format(fmt).to_string());
    let s = match f {
        "name" => t.name.clone(),
        "dur" => format!("{}{}", parse::fmt_dur(t.dur, t.unit, p.day_min), if t.elapsed { " elapsed" } else { "" }),
        "cons" => if t.constraint == Constraint::ASAP && t.cdate.is_none() { String::new() } else { format!("{:?} {}", t.constraint, d(t.cdate)).trim().to_string() },
        "deadline" => d(t.deadline),
        "cal" => t.cal.clone().unwrap_or_default(),
        "astart" => d(t.act_start),
        "afinish" => d(t.act_finish),
        "pct" => if t.pct == 0.0 { String::new() } else { format!("{}%", t.pct) },
        "res" => parse::fmt_res(&t.res, p),
        "notes" => t.notes.clone(),
        "links" => {
            let mut v: Vec<(String, String)> = t.preds.iter().map(|l| {
                let (k, n) = key(l.pred);
                let lag = if l.lag == 0 { String::new() } else if l.pct { format!("{:+}%", l.lag) } else { format!("{}{}", if l.lag > 0 { "+" } else { "" }, parse::fmt_dur(l.lag, Unit::D, p.day_min)) };
                (format!("{k}|{:?}|{lag}|{}", l.kind, l.elapsed), format!("{n} {:?}{lag}", l.kind))
            }).collect();
            v.sort();
            return (v.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(";"), v.iter().map(|x| x.1.clone()).collect::<Vec<_>>().join("; "));
        }
        _ => String::new(),
    };
    (s.clone(), s)
}

/// The three versions matched: for every task of base, ours and theirs, the base task it is.
struct Three<'a> { base: &'a Project, ours: &'a Project, theirs: &'a Project, o_of: Vec<Option<usize>>, t_of: Vec<Option<usize>>, ob: Vec<Option<usize>>, tb: Vec<Option<usize>>, at: [HashMap<u32, usize>; 3] }

impl<'a> Three<'a> {
    fn new(base: &'a Project, ours: &'a Project, theirs: &'a Project, map: &[(u32, u32)]) -> Self {
        // base is either ours as opened (same unique IDs) or theirs as last accepted (`map`: their uid → ours).
        let o_of = pair(base, ours, map);
        let t_of = pair(base, theirs, &[]);
        let mut ob = vec![None; base.tasks.len()];
        for (j, i) in o_of.iter().enumerate() { if let Some(i) = i { ob[*i] = Some(j) } }
        let mut tb = vec![None; base.tasks.len()];
        for (j, i) in t_of.iter().enumerate() { if let Some(i) = i { tb[*i] = Some(j) } }
        let at = [base, ours, theirs].map(|p| p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect());
        Self { base, ours, theirs, o_of, t_of, ob, tb, at }
    }
    /// A task's shared key and name, by version (0 base, 1 ours, 2 theirs) and uid.
    fn key(&self, v: u8, uid: u32) -> (String, String) {
        let (p, of): (&Project, Option<&Vec<Option<usize>>>) = match v { 0 => (self.base, None), 1 => (self.ours, Some(&self.o_of)), _ => (self.theirs, Some(&self.t_of)) };
        let Some(&j) = self.at[v.min(2) as usize].get(&uid) else { return (format!("?{uid}"), format!("#{uid}")) };
        let b = match of { None => Some(j), Some(of) => of[j] };
        let name = p.tasks[j].name.clone();
        match b { Some(i) => (format!("b{}", self.base.tasks[i].uid), name), None => (format!("{}{uid}", if v == 1 { "o" } else { "t" }), name) }
    }
}

fn id_of(t: &Task) -> String { t.code.clone() }

/// Every change between the three versions.
pub fn changes(base: &Project, ours: &Project, theirs: &Project, map: &[(u32, u32)], fmt: &str) -> ChangeSet {
    let x = Three::new(base, ours, theirs, map);
    let mut out = ChangeSet { tasks: theirs.tasks.len(), matched: x.t_of.iter().filter(|m| m.is_some()).count(), ..Default::default() };
    let mut push = |c: Change| out.changes.push(c);
    let vals = |p: &Project, v: u8, t: &Task| -> Vec<(String, String)> { FIELDS.iter().map(|(f, _)| val(p, t, f, fmt, &|u| x.key(v, u))).collect() };
    let mk = |key: String, kind: &str, t: &Task, uid: u32, b: String, o: String, th: String, by: &str, conflict: bool, protected: bool| Change {
        key, kind: kind.into(), uid, id: id_of(t), name: t.name.clone(), base: b, ours: o, theirs: th, by: by.into(), conflict, protected, take: by == "theirs" && !protected };
    let span = |p: &Project, t: &Task| format!("{} {}", t.name, val(p, t, "dur", fmt, &|_| Default::default()).1);
    for (i, bt) in base.tasks.iter().enumerate() {
        let (o, t) = (x.ob[i].map(|j| &ours.tasks[j]), x.tb[i].map(|j| &theirs.tasks[j]));
        let bk = format!("b{}", bt.uid);
        // The same task, unchanged on both sides (most tasks of a large plan): nothing to compare.
        if matches!((o, t), (Some(o), Some(t)) if o == bt && t == bt) { continue }
        let bv = vals(base, 0, bt);
        match (o, t) {
            (Some(o), Some(t)) => {
                let (ov, tv) = (vals(ours, 1, o), vals(theirs, 2, t));
                for (k, (f, kind)) in FIELDS.iter().enumerate() {
                    let (oc, tc) = (ov[k].0 != bv[k].0, tv[k].0 != bv[k].0);
                    if !oc && !tc { continue }
                    if oc && tc && ov[k].0 == tv[k].0 { continue }
                    let by = if oc && tc { "both" } else if tc { "theirs" } else { "ours" };
                    let prot = o.protect && *f == "deadline" && by != "ours";
                    push(mk(format!("{bk}:{f}"), kind, o, o.uid, bv[k].1.clone(), ov[k].1.clone(), tv[k].1.clone(), by, by == "both", prot));
                }
            }
            (Some(o), None) => {
                // They deleted it: a conflict when we changed it since.
                let ov = vals(ours, 1, o);
                let changed = ov.iter().zip(&bv).any(|(a, b)| a.0 != b.0);
                push(mk(format!("{bk}:del"), "Deleted", o, o.uid, span(base, bt), span(ours, o), String::new(), if changed { "both" } else { "theirs" }, changed, o.protect));
            }
            (None, Some(t)) => {
                // We deleted it: a conflict when they changed it since (theirs brings it back).
                let tv = vals(theirs, 2, t);
                let changed = tv.iter().zip(&bv).any(|(a, b)| a.0 != b.0);
                push(mk(format!("{bk}:del"), "Deleted", bt, 0, span(base, bt), String::new(), span(theirs, t), if changed { "both" } else { "ours" }, changed, false));
            }
            (None, None) => {}
        }
    }
    for (_, t) in theirs.tasks.iter().enumerate().filter(|(j, _)| x.t_of[*j].is_none()) { push(mk(format!("t{}:add", t.uid), "Added", t, 0, String::new(), String::new(), span(theirs, t), "theirs", false, false)) }
    for (_, o) in ours.tasks.iter().enumerate().filter(|(j, _)| x.o_of[*j].is_none()) { push(mk(format!("o{}:add", o.uid), "Added", o, o.uid, String::new(), span(ours, o), String::new(), "ours", false, false)) }
    for c in &out.changes { match c.by.as_str() { "theirs" => out.theirs += 1, "ours" => out.ours += 1, _ => out.conflicts += 1 } }
    out.protected = out.changes.iter().filter(|c| c.protected).count();
    out
}

/// Whether the choices take a change that touches a protected date (the edit then needs confirming).
pub fn takes_protected(set: &ChangeSet, pick: &BTreeMap<String, bool>) -> bool {
    set.changes.iter().any(|c| c.protected && pick.get(&c.key).copied().unwrap_or(false))
}

/// The merged plan, the record of the decisions and how theirs' tasks map to the plan's.
pub type Merged = (Project, Vec<Item>, Vec<(u32, u32)>);

/// Ours with the chosen changes of theirs taken in (`pick`: key → true for theirs; every conflict must
/// be chosen). Gives the new plan, the record of the decisions and how theirs' tasks map to the plan's.
pub fn apply(base: &Project, ours: &Project, theirs: &Project, map: &[(u32, u32)], pick: &BTreeMap<String, bool>, fmt: &str) -> Result<Merged, String> {
    let set = changes(base, ours, theirs, map, fmt);
    let open = set.changes.iter().filter(|c| c.conflict && !pick.contains_key(&c.key)).count();
    if open > 0 { return Err(format!("Choose mine or theirs for every conflict ({open} left).")) }
    let x = Three::new(base, ours, theirs, map);
    let take = |k: &str| pick.get(k).copied().unwrap_or(false);
    let mut q = ours.clone();
    // Their task (uid) → the plan's task (uid), for links and the next revision.
    let mut tmap: HashMap<u32, u32> = HashMap::new();
    for (j, t) in theirs.tasks.iter().enumerate() { if let Some(o) = x.t_of[j].and_then(|i| x.ob[i]) { tmap.insert(t.uid, ours.tasks[o].uid); } }
    // Tasks they added (or brought back), in their order, after the task before them there.
    let mut items: Vec<Item> = vec![];
    let mut adds: Vec<usize> = vec![];
    for (j, t) in theirs.tasks.iter().enumerate() {
        let back = x.t_of[j].is_some_and(|i| x.ob[i].is_none() && take(&format!("b{}:del", base.tasks[i].uid)));
        if (x.t_of[j].is_none() && take(&format!("t{}:add", t.uid))) || back { adds.push(j) }
    }
    let mut used: HashSet<u32> = q.tasks.iter().map(|t| t.uid).collect();
    let mut new_res: Vec<Resource> = vec![];
    for &j in &adds {
        let t = &theirs.tasks[j];
        let uid = if used.contains(&t.uid) { let u = q.next_uid.max(used.iter().max().copied().unwrap_or(0) + 1); q.next_uid = u + 1; u } else { t.uid };
        used.insert(uid);
        q.next_uid = q.next_uid.max(uid + 1);
        tmap.insert(t.uid, uid);
        let at = (0..j).rev().find_map(|k| tmap.get(&theirs.tasks[k].uid).and_then(|u| q.idx(*u))).map_or(0, |k| k + 1);
        let mut n = Task { uid, preds: vec![], bls: Default::default(), protect: false, ..t.clone() };
        n.res = res_of(&mut q, theirs, &t.res, &mut new_res);
        if let Some(c) = &t.cal { cal_of(&mut q, theirs, c) }
        q.tasks.insert(at, n);
    }
    // Fields they changed (or that conflict and were given to them).
    for c in set.changes.iter().filter(|c| c.uid != 0 && !matches!(c.kind.as_str(), "Added" | "Deleted")) {
        if c.by == "ours" { continue }
        let took = take(&c.key);
        items.push(Item { kind: c.kind.clone(), task: c.name.clone(), was: c.ours.clone(), now: c.theirs.clone(), took });
        if !took { continue }
        let Some(bu) = c.key.strip_prefix('b').and_then(|k| k.split(':').next()).and_then(|k| k.parse::<u32>().ok()) else { continue };
        let Some(bi) = base.idx(bu) else { continue };
        let (Some(tj), Some(qi)) = (x.tb[bi], q.idx(c.uid)) else { continue };
        let t = &theirs.tasks[tj];
        let f = c.key.rsplit(':').next().unwrap_or("");
        match f {
            "name" => q.tasks[qi].name = t.name.clone(),
            "dur" => { let r = &mut q.tasks[qi]; (r.dur, r.unit, r.elapsed) = (t.dur, t.unit, t.elapsed) }
            "cons" => { let r = &mut q.tasks[qi]; (r.constraint, r.cdate) = (t.constraint, t.cdate) }
            "deadline" => q.tasks[qi].deadline = t.deadline,
            "cal" => { if let Some(n) = &t.cal { cal_of(&mut q, theirs, n) } q.tasks[qi].cal = t.cal.clone() }
            "astart" => q.tasks[qi].act_start = t.act_start,
            "afinish" => q.tasks[qi].act_finish = t.act_finish,
            "pct" => { let r = &mut q.tasks[qi]; (r.pct, r.phys) = (t.pct, t.phys) }
            "res" => { let r = res_of(&mut q, theirs, &t.res, &mut new_res); q.tasks[qi].res = r }
            "notes" => q.tasks[qi].notes = t.notes.clone(),
            "links" => { let l = t.preds.iter().filter_map(|l| Some(Link { pred: *tmap.get(&l.pred)?, ..l.clone() })).collect(); q.tasks[qi].preds = l }
            _ => {}
        }
    }
    // Links of the tasks they added.
    for &j in &adds {
        let t = &theirs.tasks[j];
        let Some(k) = tmap.get(&t.uid).and_then(|u| q.idx(*u)) else { continue };
        q.tasks[k].preds = t.preds.iter().filter_map(|l| Some(Link { pred: *tmap.get(&l.pred)?, ..l.clone() })).collect();
    }
    // Deleted by them, where taken.
    let mut gone: HashSet<u32> = HashSet::new();
    for c in set.changes.iter().filter(|c| matches!(c.kind.as_str(), "Added" | "Deleted") && c.by != "ours") {
        let took = take(&c.key);
        items.push(Item { kind: c.kind.clone(), task: c.name.clone(), was: c.ours.clone(), now: c.theirs.clone(), took });
        if took && c.kind == "Deleted" && c.uid != 0 { gone.insert(c.uid); }
    }
    if !gone.is_empty() {
        q.tasks.retain(|t| !gone.contains(&t.uid));
        for t in q.tasks.iter_mut() { t.preds.retain(|l| !gone.contains(&l.pred)) }
        tmap.retain(|_, v| !gone.contains(v));
    }
    q.resources.extend(new_res);
    q.normalize();
    let mut m: Vec<(u32, u32)> = tmap.into_iter().collect();
    m.sort();
    Ok((q, items, m))
}

/// Their assignments in the plan: the plan's resource of the same name, else a new one.
fn res_of(q: &mut Project, theirs: &Project, a: &[Assign], fresh: &mut Vec<Resource>) -> Vec<Assign> {
    let key = |n: &str| n.trim().to_lowercase();
    a.iter().filter_map(|x| {
        let r = theirs.resources.iter().find(|r| r.uid == x.res)?;
        let uid = match q.resources.iter().chain(fresh.iter()).find(|y| key(&y.name) == key(&r.name)) {
            Some(y) => y.uid,
            None => { let u = q.resources.iter().chain(fresh.iter()).map(|y| y.uid).max().unwrap_or(0) + 1; fresh.push(Resource { uid: u, ..r.clone() }); u }
        };
        Some(Assign { res: uid, ..x.clone() })
    }).collect()
}

/// Brings their calendar of that name along when the plan has none of it.
fn cal_of(q: &mut Project, theirs: &Project, name: &str) {
    if q.calendars.iter().any(|c| c.name == name) { return }
    if let Some(c) = theirs.calendars.iter().find(|c| c.name == name) { q.calendars.push(c.clone()) }
}

/// What a revision keeps of a version as the starting point of the next one: its tasks (without their
/// baselines, notebooks and other lists), resources and calendars.
pub fn strip(p: &Project) -> Project {
    let mut q = Project::new(&p.name, p.start);
    (q.status, q.day_min, q.calendar, q.calendars, q.next_uid) = (p.status, p.day_min, p.calendar.clone(), p.calendars.clone(), p.next_uid);
    q.resources = p.resources.clone();
    q.tasks = p.tasks.iter().map(|t| Task { bls: Default::default(), notebook: vec![], steps: vec![], expenses: vec![], docs: vec![], style: serde_json::Value::Null, custom: Default::default(), ..t.clone() }).collect();
    q
}

/// Applies a revision taken in to `p` (see `Op::Revision`).
pub fn take_in(p: &mut Project, t: Take, fmt: &str) -> Result<(), String> {
    let (mut q, items, map) = apply(&t.base, p, &t.theirs, &t.map, &t.pick, fmt)?;
    if t.extra { crate::shared::apply_extras(&t.base, p, &t.theirs, &mut q, &t.pick)? }
    *p = q;
    if t.keep {
        let taken = items.iter().filter(|i| i.took).count();
        p.revisions.base = Some(crate::carry::Shared::new(strip(&t.theirs)));
        // The parts of their file the plan does not use come with it (to be written back), on our tasks,
        // unless the plan came from a file of another format (its parts stay).
        if !t.theirs.carry.is_empty() && (p.carry.fmt.is_empty() || p.carry.fmt == t.theirs.carry.fmt) {
            let tasks: HashMap<u32, u32> = map.iter().copied().collect();
            let key = |n: &str| n.trim().to_lowercase();
            let res: HashMap<u32, u32> = t.theirs.resources.iter().filter_map(|r| Some((r.uid, p.resources.iter().find(|x| key(&x.name) == key(&r.name))?.uid))).collect();
            p.carry = crate::carry::Shared::new(t.theirs.carry.remap(&tasks, &res));
        }
        p.revisions.map = map;
        let left = items.len() - taken;
        p.revisions.log.push(Accepted { date: t.date, source: t.source, taken, left, items: items.into_iter().take(KEEP_ITEMS).collect() });
    }
    Ok(())
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::doc::{Doc, Op};
    const F: &str = "%Y-%m-%d";
    fn d(m: u32, dd: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, dd).unwrap() }
    fn plan() -> Project {
        let mut doc = Doc::new(Project::new("Package A", d(11, 2)));
        for (k, n) in ["Design", "Fabricate", "Test", "Contract milestone M3"].iter().enumerate() { doc.apply(Op::Insert { at: k, name: n.to_string(), ms: k == 3 }, F).unwrap() }
        let u: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
        doc.apply(Op::Link { uids: u.clone() }, F).unwrap();
        for (k, dur) in ["5d", "10d", "3d"].iter().enumerate() { doc.apply(Op::Set { uid: u[k], field: "dur".into(), value: dur.to_string() }, F).unwrap() }
        doc.apply(Op::Set { uid: u[3], field: "deadline".into(), value: "2026-12-15".into() }, F).unwrap();
        doc.p
    }
    fn set(p: &mut Project, name: &str, f: &str, v: &str) {
        let uid = p.tasks.iter().find(|t| t.name == name).unwrap().uid;
        crate::doc::exec(p, Op::Set { uid, field: f.into(), value: v.into() }, F).unwrap();
        p.normalize();
    }
    fn by(s: &ChangeSet, key: &str) -> Change { s.changes.iter().find(|c| c.key.ends_with(key) || c.name == key).cloned().unwrap_or_else(|| panic!("no {key} in {:#?}", s.changes)) }

    #[test]
    fn three_way_changes_theirs_ours_and_conflicts() {
        let base = plan();
        let (mut ours, mut theirs) = (base.clone(), base.clone());
        set(&mut theirs, "Fabricate", "dur", "12d");
        set(&mut ours, "Design", "dur", "6d");
        set(&mut ours, "Test", "dur", "4d");
        set(&mut theirs, "Test", "dur", "5d");
        set(&mut ours, "Fabricate", "notes", "Same");
        set(&mut theirs, "Fabricate", "notes", "Same");
        let s = changes(&base, &ours, &theirs, &[], F);
        let fab = s.changes.iter().find(|c| c.name == "Fabricate" && c.kind == "Duration").unwrap();
        assert!(fab.by == "theirs" && fab.take && !fab.conflict && fab.ours == "10 days" && fab.theirs == "12 days", "{fab:?}");
        let des = s.changes.iter().find(|c| c.name == "Design").unwrap();
        assert!(des.by == "ours" && !des.take);
        let test = s.changes.iter().find(|c| c.name == "Test").unwrap();
        assert!(test.conflict && test.by == "both" && test.base == "3 days" && test.ours == "4 days" && test.theirs == "5 days");
        assert!(!s.changes.iter().any(|c| c.kind == "Notes"), "the same change on both sides is not a change");
        assert_eq!((s.theirs, s.ours, s.conflicts), (1, 1, 1));
        // A conflict must be chosen; then theirs where taken, ours kept.
        let mut pick: BTreeMap<String, bool> = BTreeMap::new();
        pick.insert(fab.key.clone(), true);
        assert!(apply(&base, &ours, &theirs, &[], &pick, F).is_err());
        pick.insert(test.key.clone(), false);
        let (q, items, _) = apply(&base, &ours, &theirs, &[], &pick, F).unwrap();
        let dur = |n: &str| q.tasks.iter().find(|t| t.name == n).unwrap().dur / q.day_min;
        assert_eq!((dur("Design"), dur("Fabricate"), dur("Test")), (6, 12, 4));
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn added_deleted_links_and_another_numbering() {
        let base = plan();
        let ours = base.clone();
        // Their file numbers tasks otherwise (another program), adds a task and deletes one.
        let mut theirs = base.clone();
        let old: Vec<u32> = theirs.tasks.iter().map(|t| t.uid).collect();
        for t in theirs.tasks.iter_mut() { t.uid += 100; for l in t.preds.iter_mut() { l.pred += 100 } }
        theirs.next_uid += 100;
        crate::doc::exec(&mut theirs, Op::Insert { at: 2, name: "Inspect".into(), ms: false }, F).unwrap();
        theirs.normalize();
        set(&mut theirs, "Inspect", "preds", "2");
        let test = theirs.tasks.iter().find(|t| t.name == "Test").unwrap().uid;
        crate::doc::exec(&mut theirs, Op::Delete { uids: vec![test] }, F).unwrap();
        theirs.normalize();
        let s = changes(&base, &ours, &theirs, &[], F);
        assert_eq!(s.matched, 3, "matched by name across numberings: {:?}", s.changes);
        let add = by(&s, "Inspect");
        let del = s.changes.iter().find(|c| c.kind == "Deleted").unwrap();
        assert!(add.kind == "Added" && add.take && del.name == "Test" && del.by == "theirs");
        let pick: BTreeMap<String, bool> = s.changes.iter().map(|c| (c.key.clone(), c.take)).collect();
        let (q, _, map) = apply(&base, &ours, &theirs, &[], &pick, F).unwrap();
        let names: Vec<&str> = q.tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Design", "Fabricate", "Inspect", "Contract milestone M3"]);
        let ins = q.tasks.iter().find(|t| t.name == "Inspect").unwrap();
        assert_eq!(ins.preds.iter().map(|l| l.pred).collect::<Vec<_>>(), vec![old[1]], "its link points at our Fabricate");
        assert!(map.iter().any(|(t, o)| *t == old[0] + 100 && *o == old[0]), "their uid maps to ours");
        assert!(crate::sched::schedule(&q).is_ok());
    }

    #[test]
    fn protected_deadline_is_flagged_unticked_and_needs_confirming() {
        let mut base = plan();
        let m = base.tasks.iter().find(|t| t.name.starts_with("Contract")).unwrap().uid;
        base.tasks.iter_mut().find(|t| t.uid == m).unwrap().protect = true;
        let ours = base.clone();
        let mut theirs = base.clone();
        set(&mut theirs, "Contract milestone M3", "deadline", "2027-01-20");
        set(&mut theirs, "Fabricate", "dur", "12d");
        let s = changes(&base, &ours, &theirs, &[], F);
        let dl = by(&s, ":deadline");
        assert!(dl.protected && !dl.take && s.protected == 1, "{dl:?}");
        // Taken as suggested: the protected date stays. Ticked anyway: the plan refuses it unless confirmed.
        let take = |all: bool| -> Op { Op::Revision(Box::new(Take { base: base.clone(), theirs: theirs.clone(), map: vec![], pick: s.changes.iter().map(|c| (c.key.clone(), c.take || all)).collect(), source: "Package A rev B.xml".into(), date: Some(d(12, 1)), keep: true, extra: false })) };
        let mut doc = Doc::new(ours.clone());
        doc.apply(take(false), F).unwrap();
        assert_eq!(doc.p.tasks.iter().find(|t| t.uid == m).unwrap().deadline, Some(d(12, 15)));
        assert_eq!(doc.p.revisions.log.len(), 1);
        assert!(doc.p.revisions.base.is_some() && doc.undo_steps() == 1, "one Undo step");
        let mut doc = Doc::new(ours.clone());
        let e = doc.apply(take(true), F).unwrap_err();
        assert!(e.contains("protected date"), "{e}");
        assert_eq!(doc.p, ours, "refused: nothing changed");
        doc.apply(Op::Confirm(Box::new(take(true))), F).unwrap();
        assert_eq!(doc.p.tasks.iter().find(|t| t.uid == m).unwrap().deadline, Some(NaiveDate::from_ymd_opt(2027, 1, 20).unwrap()));
        doc.undo();
        assert_eq!(doc.p, ours, "Undo takes the whole revision back");
    }

    #[test]
    fn the_next_revision_starts_from_the_last_accepted() {
        let base = plan();
        let mut theirs = base.clone();
        for t in theirs.tasks.iter_mut() { t.uid += 100; for l in t.preds.iter_mut() { l.pred += 100 } }
        set(&mut theirs, "Fabricate", "dur", "12d");
        let s = changes(&base, &base, &theirs, &[], F);
        let mut doc = Doc::new(base.clone());
        let pick: BTreeMap<String, bool> = s.changes.iter().map(|c| (c.key.clone(), false)).collect();
        doc.apply(Op::Revision(Box::new(Take { base: base.clone(), theirs: theirs.clone(), map: vec![], pick, source: "rev B".into(), date: None, keep: true, extra: false })), F).unwrap();
        // Rejected: we keep 10 days. Their next revision renames a task only: the rejected duration is not offered again.
        let mut next = theirs.clone();
        set(&mut next, "Design", "name", "Detail design");
        let r = &doc.p.revisions;
        let s2 = changes(r.base.as_deref().unwrap(), &doc.p, &next, &r.map, F);
        let offered: Vec<&Change> = s2.changes.iter().filter(|c| c.by != "ours").collect();
        assert!(offered.len() == 1 && offered[0].kind == "Name" && offered[0].theirs == "Detail design", "{:?}", s2.changes);
        assert!(s2.changes.iter().any(|c| c.kind == "Duration" && c.by == "ours" && !c.take), "our rejection stands as our own change");
        // The record round-trips through the file.
        let back = Project::from_json(&serde_json::to_string(&doc.p).unwrap()).unwrap();
        assert_eq!(back.revisions, doc.p.revisions);
    }
}
