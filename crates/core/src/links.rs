//! Links between plans: a task's predecessors in other plan files. The scheduler holds a task by
//! each external predecessor's last known dates (see `sched`); `refresh` brings those dates up to
//! date through `find`, which the window answers from its open tabs or from the files on disk.
use crate::model::{ExtLink, Project};
use serde::Serialize;

/// What `find` reports for a task in another plan.
pub struct Found { pub plan: String, pub code: String, pub name: String, pub start: i64, pub finish: i64, /** The plan's identity and where it was found. */ pub id: String, pub path: String,
    /** The task's progress (a summary's weighted %, first actual start, and last actual finish once all is done). */ pub progress: Progress }

/// A task's progress as another plan sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress { pub pct: f64, pub astart: Option<chrono::NaiveDate>, pub afinish: Option<chrono::NaiveDate>,
    /** The work it holds (minutes: the sum of its tasks' weights), and its planned % at its plan's status date. */ pub work: i64, pub planned: f64 }

/// Task `i`'s progress: its own, or for a summary the duration-weighted % of the tasks under it,
/// the first actual start, and the last actual finish once every one is finished.
pub fn progress_of(p: &Project, i: usize) -> Progress {
    if !p.is_summary(i) { let t = &p.tasks[i]; return Progress { pct: t.pct, astart: t.act_start, afinish: t.act_finish.filter(|_| t.pct >= 100.0), work: t.weight(), planned: 0.0 } }
    let (r, off) = (p.subtree(i), p.off_in(p.subtree(i)));
    let kids: Vec<&crate::model::Task> = r.clone().skip(1).filter(|&j| !p.is_summary(j) && !off[j - r.start]).map(|j| &p.tasks[j]).collect();
    let w: i64 = kids.iter().map(|k| k.weight()).sum();
    let pct = if w > 0 { kids.iter().map(|k| k.pct * k.weight() as f64).sum::<f64>() / w as f64 } else { kids.iter().map(|k| k.pct).sum::<f64>() / kids.len().max(1) as f64 };
    let done = !kids.is_empty() && kids.iter().all(|k| k.pct >= 100.0);
    Progress { pct: crate::model::round_pct(pct), astart: kids.iter().filter_map(|k| k.act_start).min(), afinish: if done { kids.iter().filter_map(|k| k.act_finish).max() } else { None }, work: w, planned: 0.0 }
}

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

/// Has the other task's progress moved since this task (which mirrors it) last took it?
pub fn progress_moved(t: &crate::model::Task, g: &Progress) -> bool {
    (t.pct, t.act_start, t.act_finish, t.ext_work) != (g.pct, g.astart, g.afinish, g.work) || t.ext_planned.is_some_and(|x| (x - g.planned).abs() > 0.005)
}

/// Every link of the plan with its state, without changing anything.
pub fn states(p: &Project, find: &mut impl FnMut(&ExtLink) -> Result<Found, String>) -> Vec<LinkState> {
    let mut out = vec![];
    for t in &p.tasks {
        let mirror = crate::sched::mirrored(t).is_some();
        for (k, x) in t.ext.iter().enumerate() {
            let (now, state) = match find(x) {
                // a task that mirrors another also follows its progress: a change there needs an update too
                Ok(f) if (f.start, f.finish) == (x.start, x.finish) && !(mirror && progress_moved(t, &f.progress)) => (Some((f.start, f.finish)), "ok".to_string()),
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
        let mut prog = None;
        for x in &mut t.ext {
            match find(x) {
                Ok(f) => {
                    if x.kind == crate::model::LinkType::SS && x.lag == 0 { prog = Some((x.uid, x.file.clone(), f.progress)) }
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
        // A task that mirrors a task in another plan (start-to-start and finish-to-finish to it, no lag)
        // takes its progress too: the % complete, the actual start, and the actual finish once it is done.
        if let (Some((uid, file, g)), true) = (prog, crate::sched::mirrored(t).is_some()) {
            if t.ext.iter().any(|x| x.kind == crate::model::LinkType::FF && x.lag == 0 && x.uid == uid && x.file == file)
                && (t.pct, t.act_start, t.act_finish, t.ext_work, t.ext_planned) != (g.pct, g.astart, g.afinish, g.work, Some(g.planned)) {
                // and the work it holds (its weight here) and its planned %, so this plan adds up as that one does
                (t.pct, t.act_start, t.act_finish, t.assumed, t.ext_work, t.ext_planned) = (g.pct, g.astart, g.afinish, false, g.work, Some(g.planned));
                changed += 1;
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
type Seen = (u32, String, String, i64, i64, Progress);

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
        let today = chrono::Local::now().date_naive();
        Self { plans: plans.iter().map(|(f, p)| {
            // The plan's own planned % (at its status date) goes with each task's progress.
            let c = crate::fields::Calc::new(p, "%Y-%m-%d", today);
            let seen = c.error.is_none().then(|| p.tasks.iter().enumerate().map(|(i, t)| (t.uid, t.code.clone(), t.name.clone(), c.s.es[i], c.s.ef[i], Progress { planned: crate::model::round_pct(c.planned_share(i)), ..progress_of(p, i) })).collect());
            (f.clone(), p.id.clone(), p.name.clone(), seen)
        }).collect() }
    }
    fn find(&self, x: &ExtLink, here: &str) -> Result<Found, String> {
        let cands: Vec<(&str, &str)> = self.plans.iter().map(|(f, id, _, _)| (f.as_str(), id.as_str())).collect();
        let k = resolve(x, here, &cands).map_err(|v| if v.is_empty() { "the plan was not found".to_string() }
            else { format!("{} files could be it ({}): choose one in Linked Plans", v.len(), v.iter().map(|&i| self.plans[i].0.as_str()).collect::<Vec<_>>().join("; ")) })?;
        let (path, id, plan, tasks) = &self.plans[k];
        let (_, code, name, s, f, g) = tasks.as_ref().ok_or("that plan cannot be scheduled")?.iter().find(|t| t.0 == x.uid).ok_or("the task is no longer in that plan")?;
        Ok(Found { plan: plan.clone(), code: code.clone(), name: name.clone(), start: *s, finish: *f, id: id.clone(), path: path.clone(), progress: *g })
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

/// Loops of links between plans: chains of links (inside the plans and between them) that come back
/// to where they started across two plans or more. Start-to-start links both ways can settle on the
/// same dates, so Update Links finds no moving dates; such a loop is still a logic error. One line per
/// loop, naming its tasks ("Main › A10 Kick-off ⇄ Package › P1 Design …").
pub fn loops(plans: &[(String, Project)]) -> Vec<String> {
    let scheds: Vec<Option<crate::sched::Sched>> = plans.iter().map(|(_, p)| crate::sched::schedule(p).ok()).collect();
    let base: Vec<usize> = plans.iter().scan(0, |n, (_, p)| { let b = *n; *n += p.tasks.len(); Some(b) }).collect();
    let total = plans.iter().map(|(_, p)| p.tasks.len()).sum::<usize>();
    let leaves = |k: usize, i: usize| -> Vec<usize> {
        let p = &plans[k].1;
        if p.is_summary(i) { p.subtree(i).filter(|&j| !p.is_summary(j)).collect() } else { vec![i] }
    };
    let mut out_edges: Vec<Vec<usize>> = vec![vec![]; total];
    for (k, s) in scheds.iter().enumerate() {
        if let Some(s) = s { for e in &s.edges { out_edges[base[k] + e.p].push(base[k] + e.s) } }
    }
    let cands: Vec<(&str, &str)> = plans.iter().map(|(f, p)| (f.as_str(), p.id.as_str())).collect();
    for (k, (here, p)) in plans.iter().enumerate() {
        for (i, t) in p.tasks.iter().enumerate() {
            for x in &t.ext {
                let Ok(j) = resolve(x, here, &cands) else { continue };
                let Some(u) = plans[j].1.idx(x.uid) else { continue };
                for a in leaves(j, u) { for b in leaves(k, i) { out_edges[base[j] + a].push(base[k] + b) } }
            }
        }
    }
    // Strongly connected parts (Tarjan, without recursion); a part spanning two plans is a loop between them.
    let (mut index, mut low, mut on, mut stack, mut next) = (vec![usize::MAX; total], vec![0; total], vec![false; total], vec![], 0);
    let mut found = vec![];
    for root in 0..total {
        if index[root] != usize::MAX { continue }
        let mut work = vec![(root, 0usize)];
        while let Some(&mut (v, ref mut e)) = work.last_mut() {
            if *e == 0 && index[v] == usize::MAX { index[v] = next; low[v] = next; next += 1; stack.push(v); on[v] = true; }
            if let Some(&w) = out_edges[v].get(*e) {
                *e += 1;
                if index[w] == usize::MAX { work.push((w, 0)) } else if on[w] { low[v] = low[v].min(index[w]) }
                continue;
            }
            work.pop();
            if let Some(&(u, _)) = work.last() { low[u] = low[u].min(low[v]) }
            if low[v] == index[v] {
                let mut part = vec![];
                while let Some(w) = stack.pop() { on[w] = false; part.push(w); if w == v { break } }
                if part.len() > 1 { found.push(part) }
            }
        }
    }
    let plan_of = |n: usize| base.iter().rposition(|&b| b <= n).unwrap_or(0);
    found.into_iter().filter(|part| part.iter().any(|&n| plan_of(n) != plan_of(part[0]))).map(|mut part| {
        part.sort_unstable();
        let name = |n: usize| { let k = plan_of(n); let t = &plans[k].1.tasks[n - base[k]]; format!("{} › {}{}", plans[k].1.name, if t.code.is_empty() { String::new() } else { format!("{} ", t.code) }, t.name) };
        let more = if part.len() > 4 { format!(" and {} more", part.len() - 4) } else { String::new() };
        format!("Links between plans form a loop: {}{more}. Each waits, through the others, for itself; take one of the links out.", part.iter().take(4).map(|&n| name(n)).collect::<Vec<_>>().join(" ⇄ "))
    }).collect()
}

/// Plans linked to each other with different status dates: their progress is measured on different
/// days, so a master and its packages cannot agree. One line per pair.
pub fn status_dates(plans: &[(String, Project)]) -> Vec<String> {
    let cands: Vec<(&str, &str)> = plans.iter().map(|(f, p)| (f.as_str(), p.id.as_str())).collect();
    let day = |d: Option<chrono::NaiveDate>| d.map_or("none".to_string(), |d| d.format("%d-%b-%y").to_string());
    let mut seen = std::collections::BTreeSet::new();
    for (k, (here, p)) in plans.iter().enumerate() {
        for x in p.tasks.iter().flat_map(|t| &t.ext) {
            let Ok(j) = resolve(x, here, &cands) else { continue };
            if j != k && plans[j].1.status != p.status { seen.insert((k.min(j), k.max(j))); }
        }
    }
    seen.into_iter().map(|(a, b)| format!("Status dates differ: “{}” {} and “{}” {}. Progress measured on different days cannot be compared; set the same status date in both (Progress › Status Date, with “Also the project's other open plans”).", // i18n
        plans[a].1.name, day(plans[a].1.status), plans[b].1.name, day(plans[b].1.status))).collect()
}
