//! The WBS map (0.14.3): the outline as a tree of boxes with roll-ups, folding, focus, filters, the
//! coverage check, both layouts, and the map's edits (add a child or sibling, move a branch) as one Undo step.
use crate::doc::{Doc, Op};
use crate::fields::Calc;
use crate::model::*;
use crate::query::{Filter, Rule};
use crate::wbsmap::{map, MapOpts, BH, BW, LIMIT};

const F: &str = "%Y-%m-%d";
fn d(y: i32, m: u32, dd: u32) -> chrono::NaiveDate { chrono::NaiveDate::from_ymd_opt(y, m, dd).unwrap() }

/// Package A (Design 5d, Build 10d), Package B (Install 3d, Handover milestone), Milestones (M3 only), Loose work at the top.
fn plan() -> Project {
    let mut p = Project::new("Compressor skid", d(2026, 11, 2));
    for (name, level, dur) in [("Package A", 0, 1), ("Design", 1, 5), ("Build", 1, 10), ("Package B", 0, 1), ("Install", 1, 3), ("Handover", 1, 0), ("Milestones", 0, 1), ("Contract milestone M3", 1, 0), ("Loose work", 0, 2)] {
        let t = p.new_task(name, level, dur * p.day_min);
        p.tasks.push(t);
    }
    p
}
fn uid(p: &Project, name: &str) -> u32 { p.tasks.iter().find(|t| t.name == name).unwrap().uid }
fn names(p: &Project) -> Vec<(String, u8)> { p.tasks.iter().map(|t| (t.name.clone(), t.level)).collect() }
fn calc(p: &Project) -> Calc<'_> { Calc::new(p, F, d(2026, 11, 2)) }

#[test]
fn boxes_rollups_and_coverage() {
    let mut p = plan();
    let b = p.tasks.iter().position(|t| t.name == "Build").unwrap();
    p.tasks[b].pct = 50.0;
    p.tasks[b].fixed_cost = 1000.0;
    let c = calc(&p);
    let m = map(&c, &MapOpts::default());
    // The plan's box, then every task in outline order.
    assert_eq!(m.nodes.len(), 10);
    assert_eq!(m.nodes[0].uid, 0);
    assert_eq!(m.nodes[0].name, "Compressor skid");
    let a = m.nodes.iter().find(|n| n.name == "Package A").unwrap();
    assert!(a.sum && a.open && a.parent == 0 && a.depth == 1);
    assert_eq!(a.dur, c.text(c.id_of[&uid(&p, "Package A")] - 1, "dur"));
    assert!(a.pct > 0.0 && a.pct < 100.0, "{}", a.pct);
    assert!(a.cost.contains("1,000") || a.cost.contains("1000"), "{}", a.cost);
    assert_eq!(a.status, 1);
    let design = m.nodes.iter().find(|n| n.name == "Design").unwrap();
    assert_eq!(m.nodes[design.parent as usize].name, "Package A");
    assert!(design.line.contains(" – "), "{}", design.line);
    // Coverage: the milestones-only summary, and the work at the top level.
    let k = |n: &str| m.nodes.iter().find(|x| x.name == n).unwrap().flag;
    assert_eq!(k("Milestones"), "milestones");
    assert_eq!(k("Loose work"), "loose");
    assert_eq!(k("Package A"), "");
    assert_eq!(k("Design"), "");
    assert_eq!((m.nowork, m.loose), (1, 1));
    // Packages at level 2: Design, Build and Install are not under a level-2 package.
    let m2 = map(&c, &MapOpts { pkg: 2, ..Default::default() });
    assert_eq!(m2.loose, 4);
    // Every box inside the drawing, none overlapping.
    for n in &m.nodes { assert!(n.x >= 0 && n.y >= 0 && n.x + BW <= m.w && n.y + BH <= m.h, "{n:?} {} {}", m.w, m.h) }
    for (i, a) in m.nodes.iter().enumerate() { for b in &m.nodes[i + 1..] { assert!(a.x + BW <= b.x || b.x + BW <= a.x || a.y + BH <= b.y || b.y + BH <= a.y, "{} / {}", a.name, b.name) } }
    // Top-down: children below their summary; left to right: to its right.
    assert!(design.y > a.y);
    let lr = map(&c, &MapOpts { dir: "lr".into(), ..Default::default() });
    let (la, ld) = (lr.nodes.iter().find(|n| n.name == "Package A").unwrap(), lr.nodes.iter().find(|n| n.name == "Design").unwrap());
    assert!(ld.x > la.x && ld.y <= la.y);
    // Lines and colours.
    let pc = map(&c, &MapOpts { line: "pct".into(), color: "package".into(), ..Default::default() });
    let bn = pc.nodes.iter().find(|n| n.name == "Build").unwrap();
    assert_eq!(bn.line, "50%");
    assert_eq!(pc.legend[bn.tone as usize].0, "Package A");
    assert_eq!(pc.nodes.iter().find(|n| n.name == "Loose work").unwrap().tone, -1);
}

#[test]
fn folding_focus_filters_and_codes() {
    let mut p = plan();
    p.codes.push(CodeDef { name: "Area".into(), scope: String::new(), values: vec![CodeValue { value: "North".into(), desc: String::new(), color: "#2E9D57".into() }] });
    let i = p.tasks.iter().position(|t| t.name == "Install").unwrap();
    p.tasks[i].codes.insert("Area".into(), "North".into());
    let c = calc(&p);
    // One level: the summaries are folded and say how many tasks are under them; a box unfolds alone.
    let m = map(&c, &MapOpts { depth: Some(1), ..Default::default() });
    assert_eq!(m.nodes.len(), 5);
    let a = m.nodes.iter().find(|n| n.name == "Package A").unwrap();
    assert!(!a.open && a.hidden == 2);
    let m = map(&c, &MapOpts { depth: Some(1), flip: vec![uid(&p, "Package B")], ..Default::default() });
    assert_eq!(m.nodes.len(), 7);
    assert!(m.nodes.iter().any(|n| n.name == "Install"));
    // Focus on a branch: it is the top box.
    let m = map(&c, &MapOpts { focus: uid(&p, "Package B"), color: "code:Area".into(), ..Default::default() });
    assert_eq!(m.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Package B", "Install", "Handover"]);
    assert_eq!(m.legend, vec![("North".to_string(), "#2E9D57".to_string())]);
    assert_eq!(m.nodes[1].tone, 0);
    assert_eq!(m.nodes[2].tone, -1);
    // Search and reveal unfold the branch above what they find.
    let m = map(&c, &MapOpts { depth: Some(1), find: "instal".into(), ..Default::default() });
    assert_eq!((m.found, m.nodes.iter().filter(|n| n.found).map(|n| n.name.as_str()).collect::<Vec<_>>()), (1, vec!["Install"]));
    let m = map(&c, &MapOpts { depth: Some(1), reveal: uid(&p, "Design"), ..Default::default() });
    assert!(m.nodes.iter().any(|n| n.name == "Design") && !m.nodes.iter().any(|n| n.name == "Install"));
    assert!(map(&c, &MapOpts { focus: 9999, ..Default::default() }).lost);
    // The Gantt's filter: matching tasks with their summaries; highlighting keeps all and marks them.
    let f = Filter { rules: vec![Rule { field: "name".into(), test: "contains".into(), value: "Install".into(), ..Default::default() }], ..Default::default() };
    let m = map(&c, &MapOpts { filter: f.clone(), ..Default::default() });
    assert_eq!(m.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Compressor skid", "Package B", "Install"]);
    let m = map(&c, &MapOpts { filter: Filter { highlight: true, ..f }, ..Default::default() });
    assert_eq!(m.nodes.len(), 10);
    assert_eq!(m.nodes.iter().filter(|n| n.hit).map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Install"]);
}

#[test]
fn a_big_plan_opens_folded_and_never_lays_out_too_many_boxes() {
    let mut p = Project::new("Big", d(2026, 11, 2));
    for a in 0..20 {
        let t = p.new_task(&format!("Area {a}"), 0, p.day_min);
        p.tasks.push(t);
        for b in 0..10 {
            let t = p.new_task(&format!("Unit {a}.{b}"), 1, p.day_min);
            p.tasks.push(t);
            for k in 0..25 { let t = p.new_task(&format!("Work {a}.{b}.{k}"), 2, p.day_min); p.tasks.push(t); }
        }
    }
    let c = calc(&p);
    let m = map(&c, &MapOpts::default());
    assert_eq!(m.depth, 2);
    assert_eq!(m.nodes.len(), 1 + 20 + 200);
    assert!(m.nodes.iter().filter(|n| n.depth == 2).all(|n| !n.open && n.hidden == 25));
    let all = map(&c, &MapOpts { depth: Some(0), ..Default::default() });
    assert!(all.capped && all.nodes.len() <= LIMIT + 1, "{}", all.nodes.len());
    assert!(all.nodes.iter().all(|n| n.depth <= 2));
}

#[test]
fn map_edits_add_and_move_branches_as_one_step() {
    let mut doc = Doc::new(plan());
    let (a, b, build) = (uid(&doc.p, "Package A"), uid(&doc.p, "Package B"), uid(&doc.p, "Build"));
    // Tab: a child at the end of Package A; Enter: a sibling after Package A's branch.
    doc.apply(Op::AddTask { near: a, child: true, name: "Inspect".into() }, F).unwrap();
    doc.apply(Op::AddTask { near: a, child: false, name: "Package C".into() }, F).unwrap();
    doc.apply(Op::AddTask { near: 0, child: true, name: "Closeout".into() }, F).unwrap();
    let n = names(&doc.p);
    assert_eq!(&n[..5], &[("Package A".into(), 0), ("Design".into(), 1), ("Build".into(), 1), ("Inspect".into(), 1), ("Package C".into(), 0)]);
    assert_eq!(n.last().unwrap(), &("Closeout".to_string(), 0));
    // Move Package B's branch under Package A (last child), keeping its own outline.
    doc.apply(Op::MoveBranch { uids: vec![b], to: a, place: "child".into() }, F).unwrap();
    let n = names(&doc.p);
    assert_eq!(&n[..7], &[("Package A".into(), 0), ("Design".into(), 1), ("Build".into(), 1), ("Inspect".into(), 1), ("Package B".into(), 1), ("Install".into(), 2), ("Handover".into(), 2)]);
    // Reorder: Build before Design; then Build after Package B's branch (a sibling of it).
    doc.apply(Op::MoveBranch { uids: vec![build], to: uid(&doc.p, "Design"), place: "before".into() }, F).unwrap();
    assert_eq!(doc.p.tasks[1].name, "Build");
    doc.apply(Op::MoveBranch { uids: vec![build], to: b, place: "after".into() }, F).unwrap();
    let n = names(&doc.p);
    assert_eq!(&n[4..8], &[("Install".into(), 2), ("Handover".into(), 2), ("Build".into(), 1), ("Package C".into(), 0)]);
    // To the top level, and never under itself.
    doc.apply(Op::MoveBranch { uids: vec![b], to: 0, place: "child".into() }, F).unwrap();
    assert_eq!(names(&doc.p).last().unwrap(), &("Handover".to_string(), 1));
    assert!(doc.apply(Op::MoveBranch { uids: vec![a], to: uid(&doc.p, "Design"), place: "child".into() }, F).is_err());
    // Each edit is one Undo step.
    let before = names(&doc.p);
    doc.apply(Op::MoveBranch { uids: vec![b], to: a, place: "before".into() }, F).unwrap();
    assert_ne!(names(&doc.p), before);
    doc.undo();
    assert_eq!(names(&doc.p), before);
}

#[test]
fn a_protected_date_stays_protected_on_the_map() {
    let mut p = plan();
    let k = p.tasks.iter().position(|t| t.name == "Contract milestone M3").unwrap();
    p.tasks[k].deadline = Some(d(2026, 12, 1));
    p.tasks[k].protect = true;
    let mut doc = Doc::new(p);
    let ms = uid(&doc.p, "Milestones");
    // Moving the branch keeps the date; deleting the branch with it is refused unless confirmed.
    doc.apply(Op::MoveBranch { uids: vec![ms], to: uid(&doc.p, "Package A"), place: "child".into() }, F).unwrap();
    assert!(doc.apply(Op::Delete { uids: vec![ms] }, F).unwrap_err().contains("protected date"));
    doc.apply(Op::Confirm(Box::new(Op::Delete { uids: vec![ms] })), F).unwrap();
}
