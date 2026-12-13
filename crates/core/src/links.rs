//! Links between plans: a task's predecessors in other plan files. The scheduler holds a task by
//! each external predecessor's last known dates (see `sched`); `refresh` brings those dates up to
//! date through `find`, which the window answers from its open tabs or from the files on disk.
use crate::model::{ExtLink, Project};
use serde::Serialize;

/// What `find` reports for a task in another plan.
pub struct Found { pub plan: String, pub code: String, pub name: String, pub start: i64, pub finish: i64, /** The plan's identity and where it was found. */ pub id: String, pub path: String }

/// One link as the Linked Plans panel shows it.
#[derive(Serialize)]
pub struct LinkState {
    pub uid: u32,
    pub task: String,
    /// Position in the task's `ext` list.
    pub k: usize,
    pub link: ExtLink,
    /// The other task's finish now (when the file could be read).
    pub now_start: Option<i64>,
    pub now_finish: Option<i64>,
    /// "ok", "changed" (the other plan moved since the last update) or the reason it was not found.
    pub state: String,
}

/// Every link of the plan with its state, without changing anything.
pub fn states(p: &Project, find: &mut impl FnMut(&ExtLink) -> Result<Found, String>) -> Vec<LinkState> {
    let mut out = vec![];
    for t in &p.tasks {
        for (k, x) in t.ext.iter().enumerate() {
            let (now, state) = match find(x) {
                Ok(f) if (f.start, f.finish) == (x.start, x.finish) => (Some((f.start, f.finish)), "ok".to_string()),
                Ok(f) => (Some((f.start, f.finish)), "changed".to_string()),
                Err(e) => (None, e),
            };
            out.push(LinkState { uid: t.uid, task: t.name.clone(), k, link: x.clone(), now_start: now.map(|n| n.0), now_finish: now.map(|n| n.1), state });
        }
    }
    out
}

/// Copies the other plans' current dates into every link; returns how many changed and what could not be found.
pub fn refresh(p: &mut Project, find: &mut impl FnMut(&ExtLink) -> Result<Found, String>) -> (usize, Vec<String>) {
    let (mut changed, mut missing) = (0, vec![]);
    for t in &mut p.tasks {
        for x in &mut t.ext {
            match find(x) {
                Ok(f) => {
                    if (f.start, f.finish) != (x.start, x.finish) || f.name != x.name || f.code != x.code || f.plan != x.plan || x.stale {
                        changed += 1;
                    }
                    (x.plan, x.code, x.name, x.start, x.finish, x.stale) = (f.plan, f.code, f.name, f.start, f.finish, false);
                    // the link learns which plan it is (an older link, or a plan given its identity since)
                    if !f.id.is_empty() { x.pid = f.id }
                }
                Err(e) => {
                    // the last accepted dates stay, marked stale
                    x.stale = true;
                    missing.push(format!("{}: {e}", t.name));
                }
            }
        }
    }
    (changed, missing)
}

/// A link as people read it: "Engineering › E1180 Final documentation issued (FS+5d)", or (FS+7ed) elapsed.
pub fn label(x: &ExtLink, day_min: i64) -> String {
    format!("{} › {}{} ({})", x.plan, if x.code.is_empty() { String::new() } else { format!("{} ", x.code) }, x.name, kind_lag(x, day_min))
}

/// The type and lag as the task sheet writes them: "FS", "SS+2d", "FS+7ed".
pub fn kind_lag(x: &ExtLink, day_min: i64) -> String { format!("{:?}{}", x.kind, crate::parse::fmt_lag_el(x.lag, day_min, x.elapsed)) }

/// The file name a link points at (for finding it next to this plan when the folder moved).
pub fn file_name(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or(file)
}

/// A task as seen from another plan: uid, ID, name, start and finish.
type Seen = (u32, String, String, i64, i64);

/// A path as compared: forward slashes, lower case.
pub fn key(f: &str) -> String { f.replace('\\', "/").to_lowercase() }

/// Which of the plans at hand (`cands`: full path and identity) a link of the plan at `here` points
/// to. In order: the file at the link's place next to this plan (a project's folder copied or moved
/// keeps it), the saved path itself, then the plan's identity anywhere, then (older links, which
/// have none) the file name. Two candidates are never chosen between: the link is ambiguous and the
/// planner picks. The order of `cands` never changes the answer.
pub fn resolve(x: &ExtLink, here: &str, cands: &[(&str, &str)]) -> Result<usize, Vec<usize>> {
    let ok = |i: &usize| x.pid.is_empty() || cands[*i].1.is_empty() || cands[*i].1 == x.pid;
    let at = |f: &str| -> Vec<usize> { (0..cands.len()).filter(|&i| key(cands[i].0) == f).filter(ok).collect() };
    let one = |v: Vec<usize>| -> Option<Result<usize, Vec<usize>>> { match v.len() { 0 => None, 1 => Some(Ok(v[0])), _ => Some(Err(v)) } };
    // Next to this plan: the saved path's last folders under this plan's folder, the longest first.
    let dir = key(here).rsplit_once('/').map(|(d, _)| d.to_string());
    let parts: Vec<String> = key(&x.file).split('/').filter(|s| !s.is_empty() && !s.ends_with(':') && !matches!(*s, "." | "..")).map(String::from).collect();
    if let Some(d) = &dir {
        for k in 0..parts.len() {
            if let Some(r) = one(at(&format!("{d}/{}", parts[k..].join("/")))) { return r }
        }
    }
    if let Some(r) = one(at(&key(&x.file))) { return r }
    if !x.pid.is_empty() {
        if let Some(r) = one((0..cands.len()).filter(|&i| cands[i].1 == x.pid).collect()) { return r }
    }
    // By file name: for links that do not know their plan yet, or a plan that is not the one remembered.
    let name = file_name(&x.file).to_lowercase();
    let named: Vec<usize> = (0..cands.len()).filter(|&i| file_name(cands[i].0).to_lowercase() == name).collect();
    match (named.len(), x.pid.is_empty()) {
        (0, _) => Err(vec![]),
        (1, true) => Ok(named[0]),
        // a file of that name that is another plan (or several): the planner decides
        _ => Err(named),
    }
}

/// The plans at hand, scheduled once: path, identity, name and their tasks as seen from outside.
struct Book { plans: Vec<(String, String, String, Option<Vec<Seen>>)> }
impl Book {
    fn new(plans: &[(String, Project)]) -> Self {
        Self { plans: plans.iter().map(|(f, p)| {
            let s = crate::sched::schedule(p).ok();
            (f.clone(), p.id.clone(), p.name.clone(), s.map(|s| p.tasks.iter().enumerate().map(|(i, t)| (t.uid, t.code.clone(), t.name.clone(), s.es[i], s.ef[i])).collect()))
        }).collect() }
    }
    fn find(&self, x: &ExtLink, here: &str) -> Result<Found, String> {
        let cands: Vec<(&str, &str)> = self.plans.iter().map(|(f, id, _, _)| (f.as_str(), id.as_str())).collect();
        let k = resolve(x, here, &cands).map_err(|v| if v.is_empty() { "the plan was not found".to_string() }
            else { format!("{} files could be it ({}): choose one in Linked Plans", v.len(), v.iter().map(|&i| self.plans[i].0.as_str()).collect::<Vec<_>>().join("; ")) })?;
        let (path, id, plan, tasks) = &self.plans[k];
        let (_, code, name, s, f) = tasks.as_ref().ok_or("that plan cannot be scheduled")?.iter().find(|t| t.0 == x.uid).ok_or("the task is no longer in that plan")?;
        Ok(Found { plan: plan.clone(), code: code.clone(), name: name.clone(), start: *s, finish: *f, id: id.clone(), path: path.clone() })
    }
}

/// Every link of the plan at `here` with its state, read from the plans at hand, without changing anything.
pub fn states_in(p: &Project, here: &str, plans: &[(String, Project)]) -> Vec<LinkState> {
    let book = Book::new(plans);
    states(p, &mut |x| book.find(x, here))
}

/// Brings the links of several plans (full path, plan) up to date from each other, pass after
/// pass until no date moves. Plans may link both ways (main → subplan → main); returns the passes
/// needed and the links that could not be followed (they keep their last dates, marked stale), or
/// an error when the dates never settle (links that loop through the plans).
pub fn update_all(plans: &mut [(String, Project)]) -> Result<(usize, Vec<String>), String> {
    // A pass moves a date across one link between plans; a chain without a loop crosses each link
    // at most once, so more passes than links means the dates loop.
    let links: usize = plans.iter().map(|(_, p)| p.tasks.iter().map(|t| t.ext.len()).sum::<usize>()).sum();
    for pass in 1..=links + 2 {
        // A plan that cannot be scheduled gives no dates: its links keep their last ones and are reported.
        let book = Book::new(plans);
        let (mut moved, mut missing) = (0, vec![]);
        for (f, p) in plans.iter_mut() {
            let (m, miss) = refresh(p, &mut |x| book.find(x, f));
            moved += m;
            missing.extend(miss);
        }
        if moved == 0 { return Ok((pass, missing)) }
    }
    Err("The dates keep moving: some links between the plans form a loop. Check the links in the Linked Plans panel.".into())
}
