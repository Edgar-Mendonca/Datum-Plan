//! The WBS map: the plan's outline as a tree of boxes, one box per task under a box for the plan
//! (or the branch in focus). Summary boxes carry roll-ups (duration, % complete, cost, man-hours,
//! status); the coverage check finds summaries with no work under them and work not under a package
//! at the chosen outline level. Branches fold: `depth` levels open, `flip` boxes the other way; a big
//! plan opens at two levels, and never more than `LIMIT` boxes are laid out at once. The engine lays
//! the boxes out (top-down or left to right); the window only draws them.
use crate::{fields::Calc, query::Filter};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A box's size and the gaps between boxes (px at 100 %).
pub const BW: i32 = 184;
pub const BH: i32 = 54;
const GX: i32 = 22;
const GY: i32 = 38;
/// Boxes listed under their summary: indent and gap.
const SI: i32 = 22;
const SG: i32 = 10;
/// The most boxes laid out at once; deeper levels stay folded past it.
pub const LIMIT: usize = 3000;
/// A plan with more tasks than this opens at two levels.
pub const BIG: usize = 300;

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct MapOpts {
    /// Levels open under the top box (0: all; None: all, or two for a big plan).
    pub depth: Option<u8>,
    /// Boxes folded or unfolded against what `depth` gives.
    pub flip: Vec<u32>,
    /// The branch shown (0: the whole plan).
    pub focus: u32,
    /// "lr": left to right; else top-down.
    pub dir: String,
    /// The box's second line: "dates" (default), "pct", "cost", "dur", "hours".
    pub line: String,
    /// Colour by "status" (default), "critical", "package" or "code:<name>".
    pub color: String,
    /// The outline level of work packages (1 = top level), for the coverage check.
    pub pkg: u8,
    /// The Gantt's filter: tasks that do not match are left out (their summaries stay), or dimmed when it highlights.
    pub filter: Filter,
    /// Search: boxes whose name, WBS or Activity ID contains it are marked, and their branches unfold.
    pub find: String,
    /// A task whose branch unfolds so it shows (a coverage finding chosen).
    pub reveal: u32,
}

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct MNode {
    /// 0 for the plan's box.
    pub uid: u32,
    /// The parent box (index into `nodes`), -1 for the top box.
    pub parent: i32,
    /// Row number in the plan (0 for the plan's box).
    pub id: usize,
    pub wbs: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    /// Outline level under the top box (0 = the top box).
    pub depth: u8,
    pub sum: bool,
    pub ms: bool,
    /// Its children are shown.
    pub open: bool,
    /// Its children are listed under it (not spread out).
    pub stack: bool,
    /// Tasks under it that are folded away.
    pub hidden: usize,
    pub line: String,
    pub dur: String,
    pub pct: f64,
    pub cost: String,
    pub hours: f64,
    /// 0 not started, 1 in progress, 2 complete, 3 late.
    pub status: u8,
    pub crit: bool,
    /// Index into `legend` (-1: no colour).
    pub tone: i32,
    /// Matches a highlighting filter.
    pub hit: bool,
    /// Matches the search.
    pub found: bool,
    /// The coverage finding on it: "nowork", "milestones", "inactive" or "loose" (empty: none).
    pub flag: &'static str,
}

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Finding { pub uid: u32, pub id: usize, pub name: String, pub kind: &'static str }

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct WMap {
    pub nodes: Vec<MNode>,
    pub w: i32,
    pub h: i32,
    pub bw: i32,
    pub bh: i32,
    pub depth: u8,
    /// The deepest outline level in the plan.
    pub levels: u8,
    /// Colours for package and code colouring: (label, colour; empty: the window's series).
    pub legend: Vec<(String, String)>,
    /// Coverage: the first findings, and how many of each.
    pub findings: Vec<Finding>,
    pub nowork: usize,
    pub loose: usize,
    pub tasks: usize,
    /// More boxes would be open than `LIMIT`: deeper levels were left folded.
    pub capped: bool,
    /// The branch in focus no longer exists.
    pub lost: bool,
    /// Tasks matching the search (in the branch shown and the filter).
    pub found: usize,
}

/// Each task's parent (usize::MAX at the top level) and children, from the outline levels.
pub fn tree(p: &crate::model::Project) -> (Vec<usize>, Vec<Vec<usize>>, Vec<usize>) {
    let n = p.tasks.len();
    let (mut parent, mut kids, mut top) = (vec![usize::MAX; n], vec![vec![]; n], vec![]);
    let mut stack: Vec<usize> = vec![];
    for i in 0..n {
        let l = p.tasks[i].level as usize;
        while stack.len() > l || stack.last().is_some_and(|&j| p.tasks[j].level as usize >= l) { stack.pop(); }
        match stack.last() { Some(&j) => { parent[i] = j; kids[j].push(i) } None => top.push(i) }
        stack.push(i);
    }
    (parent, kids, top)
}

/// The coverage check: summaries with no active work under them (only milestones, or only inactive
/// tasks) and active work not under a summary at outline level `pkg` (1-based).
pub fn coverage(c: &Calc, parent: &[usize], kids: &[Vec<usize>], pkg: u8) -> Vec<(usize, &'static str)> {
    let (p, s) = (c.p, &c.s);
    let n = p.tasks.len();
    let work = |i: usize| !s.summary[i] && !s.off[i] && p.tasks[i].dur > 0;
    // Per task: has active work under it, has an active task under it (reverse order: children first).
    let (mut w, mut act) = (vec![false; n], vec![false; n]);
    for i in (0..n).rev() {
        if kids[i].is_empty() { w[i] = work(i); act[i] = !s.off[i] } else { w[i] = kids[i].iter().any(|&k| w[k]); act[i] = kids[i].iter().any(|&k| act[k]) }
    }
    let mut out = vec![];
    let pkg = pkg.max(1) as usize;
    for i in 0..n {
        if s.off[i] { continue }
        if !kids[i].is_empty() && !w[i] { out.push((i, if act[i] { "milestones" } else { "inactive" })) }
        else if work(i) {
            let mut a = parent[i];
            while a != usize::MAX && p.tasks[a].level as usize + 1 > pkg { a = parent[a] }
            if a == usize::MAX || p.tasks[a].level as usize + 1 != pkg { out.push((i, "loose")) }
        }
    }
    out
}

/// The map of the plan shown, as `o` asks.
pub fn map(c: &Calc, o: &MapOpts) -> WMap {
    let (p, s) = (c.p, &c.s);
    let n = p.tasks.len();
    let (parent, kids, top) = tree(p);
    let mut out = WMap { bw: BW, bh: BH, tasks: n, levels: p.tasks.iter().map(|t| t.level + 1).max().unwrap_or(0), ..Default::default() };
    // The Gantt's filter: matching tasks and their summaries are shown (all of them when it highlights).
    let rules = !o.filter.rules.is_empty();
    let hit: Vec<bool> = if rules { (0..n).map(|i| c.matches(i, &o.filter)).collect() } else { vec![true; n] };
    let mut vis = hit.clone();
    if rules && !o.filter.highlight { for i in (0..n).rev() { if kids[i].iter().any(|&k| vis[k]) { vis[i] = true } } } else { vis = vec![true; n] }
    // Tasks shown under each (for the count on a folded box).
    let mut under = vec![0usize; n];
    for i in (0..n).rev() { under[i] = kids[i].iter().filter(|&&k| vis[k]).map(|&k| 1 + under[k]).sum() }
    // Coverage over the whole plan.
    let cov = coverage(c, &parent, &kids, if o.pkg == 0 { 1 } else { o.pkg });
    let flag: HashMap<usize, &'static str> = cov.iter().copied().collect();
    out.nowork = cov.iter().filter(|x| x.1 != "loose").count();
    out.loose = cov.len() - out.nowork;
    out.findings = cov.iter().take(200).map(|&(i, k)| Finding { uid: p.tasks[i].uid, id: i + 1, name: p.tasks[i].name.clone(), kind: k }).collect();
    // The top box: the plan, or the branch in focus.
    let root: Option<usize> = if o.focus == 0 { None } else { c.id_of.get(&o.focus).map(|&k| k - 1) };
    out.lost = o.focus != 0 && root.is_none();
    let top_kids: Vec<usize> = match root { Some(r) => kids[r].clone(), None => top.clone() }.into_iter().filter(|&k| vis[k]).collect();
    let depth = o.depth.unwrap_or(if n > BIG { 2 } else { 0 });
    out.depth = depth;
    let flip: HashSet<u32> = o.flip.iter().copied().collect();
    // Search and reveal unfold the summaries above what they find.
    let q = o.find.trim().to_lowercase();
    let found: Vec<bool> = if q.is_empty() { vec![] } else { (0..n).map(|i| vis[i] && [&p.tasks[i].name, &c.wbs[i], &p.tasks[i].code].iter().any(|x| x.to_lowercase().contains(&q))).collect() };
    out.found = found.iter().filter(|&&x| x).count();
    let mut force: HashSet<usize> = HashSet::new();
    let reveal = if o.reveal == 0 { None } else { c.id_of.get(&o.reveal).map(|&k| k - 1) };
    for i in found.iter().enumerate().filter(|x| *x.1).map(|x| x.0).take(200).chain(reveal) {
        let mut a = parent[i];
        while a != usize::MAX && Some(a) != root && force.insert(a) { a = parent[a] }
    }
    let opened = |i: usize, d: usize| ((depth == 0 || d < depth as usize) != flip.contains(&p.tasks[i].uid) || force.contains(&i)) && kids[i].iter().any(|&k| vis[k]);
    // The boxes shown, in outline order with their depth, cut at the deepest level that fits `LIMIT`.
    let walk = |cut: usize| {
        let mut v: Vec<(usize, usize)> = vec![];
        let mut st: Vec<(usize, usize)> = top_kids.iter().rev().map(|&k| (k, 1)).collect();
        while let Some((i, d)) = st.pop() {
            v.push((i, d));
            if d < cut && opened(i, d) { st.extend(kids[i].iter().rev().filter(|&&k| vis[k]).map(|&k| (k, d + 1))) }
        }
        v
    };
    let mut cut = usize::MAX;
    let mut shown = walk(cut);
    if shown.len() > LIMIT {
        let mut per: Vec<usize> = vec![];
        for &(_, d) in &shown { if per.len() <= d { per.resize(d + 1, 0) } per[d] += 1 }
        let mut sum = 1;
        cut = 1;
        for (d, &k) in per.iter().enumerate().skip(1) { sum += k; if sum > LIMIT { break } cut = d }
        shown = walk(cut);
        shown.truncate(LIMIT);
        out.capped = true;
    }
    // Colours.
    let colour = if o.color.is_empty() { "status" } else { o.color.as_str() };
    let pkg = if o.pkg == 0 { 1 } else { o.pkg as usize };
    let package = |mut i: usize| { while parent[i] != usize::MAX && p.tasks[i].level as usize + 1 > pkg { i = parent[i] } (p.tasks[i].level as usize + 1 == pkg && s.summary[i]).then_some(i) };
    let mut tones: HashMap<String, i32> = HashMap::new();
    if let Some(code) = colour.strip_prefix("code:") {
        if let Some(d) = p.codes.iter().find(|d| d.name == code) {
            for v in &d.values { tones.insert(v.value.clone(), out.legend.len() as i32); out.legend.push((v.value.clone(), v.color.clone())) }
        }
    }
    // Late: late itself, or (a summary) late work under it.
    let mut late: Vec<bool> = (0..n).map(|i| !s.summary[i] && c.val(i, "late").truth()).collect();
    for i in (0..n).rev() { if kids[i].iter().any(|&k| late[k]) { late[i] = true } }
    let status = |i: usize| -> u8 { if c.pct[i] >= 100 { 2 } else if late[i] { 3 } else if c.pct[i] > 0 { 1 } else { 0 } };
    let line_of = |i: usize| match o.line.as_str() {
        "pct" => crate::fields::pct_text(c.pctf[i], 0),
        "cost" => c.text(i, "cost"),
        "dur" => c.text(i, "dur"),
        "hours" => c.text(i, "work"),
        _ => format!("{} – {}", c.text(i, "start"), c.text(i, "finish")),
    };
    // The top box.
    let mut nodes: Vec<MNode> = Vec::with_capacity(shown.len() + 1);
    match root {
        Some(r) => nodes.push(node(c, r, -1, 0, true, &line_of, status(r))),
        None => {
            let sm = c.summary();
            let line = match o.line.as_str() { "pct" => crate::fields::pct_text(sm.pct, 0), "cost" => sm.cost.clone(), "dur" => sm.dur.clone(), "hours" => sm.work.clone(), _ => format!("{} – {}", sm.start, sm.finish) };
            let tops: Vec<usize> = top.iter().copied().filter(|&i| !s.off[i]).collect();
            let st = if sm.pct >= 100.0 { 2 } else if sm.late > 0 { 3 } else if sm.pct > 0.0 { 1 } else { 0 };
            nodes.push(MNode { name: if p.name.is_empty() { "Plan".into() } else { p.name.clone() }, parent: -1, sum: true, open: true, line, dur: sm.dur, pct: sm.pct, cost: sm.cost,
                hours: tops.iter().map(|&i| c.val(i, "work").num()).sum(), status: st, crit: false, tone: -1, ..Default::default() });
        }
    }
    let mut idx_of: HashMap<usize, usize> = HashMap::new();
    let mut at: Vec<usize> = vec![0]; // the box at each depth on the way down
    for &(i, d) in &shown {
        at.truncate(d);
        let par = at[d - 1];
        let open = d < cut && opened(i, d);
        let mut m = node(c, i, par as i32, d as u8, open, &line_of, status(i));
        m.hidden = if open { 0 } else { under[i] };
        m.hit = rules && o.filter.highlight && hit[i];
        m.found = found.get(i) == Some(&true);
        m.flag = flag.get(&i).copied().unwrap_or("");
        m.tone = match colour {
            "status" => m.status as i32,
            "critical" => m.crit as i32,
            "package" => package(i).map_or(-1, |k| *tones.entry(p.tasks[k].uid.to_string()).or_insert_with(|| { out.legend.push((p.tasks[k].name.clone(), String::new())); out.legend.len() as i32 - 1 })),
            x => x.strip_prefix("code:").and_then(|k| p.tasks[i].codes.get(k)).and_then(|v| tones.get(v).copied()).unwrap_or(-1),
        };
        idx_of.insert(i, nodes.len());
        at.push(nodes.len());
        nodes.push(m);
    }
    if let Some(r) = root { nodes[0].flag = flag.get(&r).copied().unwrap_or("") }
    // Children of each box, in order.
    let mut ch: Vec<Vec<usize>> = vec![vec![]; nodes.len()];
    for k in 1..nodes.len() { ch[nodes[k].parent as usize].push(k) }
    let (w, h) = if o.dir == "lr" { lay_lr(&mut nodes, &ch) } else { lay_td(&mut nodes, &ch) };
    out.w = w;
    out.h = h;
    out.nodes = nodes;
    out
}

fn node(c: &Calc, i: usize, parent: i32, depth: u8, open: bool, line: &dyn Fn(usize) -> String, status: u8) -> MNode {
    let t = &c.p.tasks[i];
    MNode {
        uid: t.uid, parent, id: i + 1, wbs: c.wbs[i].clone(), name: t.name.clone(), depth, sum: c.s.summary[i], ms: !c.s.summary[i] && t.dur == 0, open, line: line(i),
        dur: c.text(i, "dur"), pct: c.pctf[i], cost: c.text(i, "cost"), hours: c.val(i, "work").num(), status, crit: c.s.critical(c.p, i), tone: -1, ..Default::default()
    }
}

/// Top-down: the top two levels spread out under their summary; deeper boxes (and the children of a
/// box whose children have none shown) are listed under it. Returns the size.
fn lay_td(nodes: &mut [MNode], ch: &[Vec<usize>]) -> (i32, i32) {
    fn listed(nodes: &mut [MNode], ch: &[Vec<usize>], v: usize, x: i32, y: i32) -> (i32, i32) {
        nodes[v].x = x;
        nodes[v].y = y;
        let (mut w, mut b) = (BW, y + BH);
        if !ch[v].is_empty() { nodes[v].stack = true }
        for &k in &ch[v] {
            let (kw, kb) = listed(nodes, ch, k, x + SI, b + SG);
            w = w.max(SI + kw);
            b = kb;
        }
        (w, b)
    }
    fn spread(nodes: &mut [MNode], ch: &[Vec<usize>], v: usize, x: i32, y: i32) -> (i32, i32) {
        let leafy = ch[v].iter().all(|&k| ch[k].is_empty());
        if ch[v].is_empty() || nodes[v].depth >= 2 || (leafy && v != 0) { return listed(nodes, ch, v, x, y) }
        let (mut cx, mut b) = (x, y + BH);
        let mut mids = vec![];
        for &k in &ch[v] {
            let (kw, kb) = spread(nodes, ch, k, cx, y + BH + GY);
            mids.push(nodes[k].x + BW / 2);
            cx += kw + GX;
            b = b.max(kb);
        }
        let total = cx - GX - x;
        let mid = (mids[0] + mids[mids.len() - 1]) / 2;
        if total < BW {
            // Narrower than the box: the children move under its middle.
            let d = (BW - total) / 2;
            for &k in &ch[v] { shift(nodes, ch, k, d) }
            nodes[v].x = x;
        } else { nodes[v].x = (mid - BW / 2).max(x) }
        nodes[v].y = y;
        (total.max(BW), b)
    }
    fn shift(nodes: &mut [MNode], ch: &[Vec<usize>], v: usize, d: i32) { nodes[v].x += d; for &k in &ch[v] { shift(nodes, ch, k, d) } }
    if nodes.is_empty() { return (0, 0) }
    let (w, b) = spread(nodes, ch, 0, 0, 0);
    (w, b)
}

/// Left to right: one column per level, one row per box at the end of a branch; a summary sits level
/// with the middle of its children.
fn lay_lr(nodes: &mut [MNode], ch: &[Vec<usize>]) -> (i32, i32) {
    fn go(nodes: &mut [MNode], ch: &[Vec<usize>], v: usize, row: &mut i32) -> i32 {
        nodes[v].x = nodes[v].depth as i32 * (BW + 2 * GY);
        nodes[v].y = if ch[v].is_empty() { let y = *row; *row += BH + SG + 4; y } else {
            let ys: Vec<i32> = ch[v].clone().into_iter().map(|k| go(nodes, ch, k, row)).collect();
            (ys[0] + ys[ys.len() - 1]) / 2
        };
        nodes[v].y
    }
    if nodes.is_empty() { return (0, 0) }
    let mut row = 0;
    go(nodes, ch, 0, &mut row);
    let w = nodes.iter().map(|m| m.x + BW).max().unwrap_or(BW);
    (w, (row - SG - 4).max(BH))
}
