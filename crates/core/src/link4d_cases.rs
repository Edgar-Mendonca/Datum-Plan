//! Hand-worked cases for the 4D link (link4d.rs) and the example plans (samples.rs).
use crate::{doc::{Doc, Op}, fields::Calc, link4d::*, templates::{build, Template}};
use chrono::NaiveDate;

fn d(y: i32, m: u32, dd: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, dd).unwrap() }
const F: &str = "%Y-%m-%d";

/// A small model: a tank (no area), a pump in the pump area, a line with two untagged gates and a
/// tagged check valve, a rack; unknown fields here and there, and no decks or stairs.
const MINI: &str = r#"{"format": 1, "app": "Datum Layout", "name": "Mini", "future": {"x": 1},
  "areas": [{"id": 1, "uid": "a1", "name": "Pump area", "unit": "U100", "min": [0, 0, 0]}],
  "equipment": [{"id": 2, "uid": "u-t", "tag": "T-1", "kind": "tank", "area": 0, "extra": 5}, {"id": 3, "uid": "u-p", "tag": "P-1A", "kind": "pump", "area": 1}],
  "lines": [{"id": 4, "uid": "u-l", "number": "6\"-P-10", "area": 1, "items": [{"id": 5, "uid": "u-g", "kind": "gate", "tag": ""}, {"id": 6, "uid": "u-g2", "kind": "gate"}, {"id": 7, "uid": "u-v", "kind": "check", "tag": "XV-1"}]}],
  "racks": [{"id": 8, "uid": "u-r", "tag": "PR-1", "tiers": [5.0]}]}"#;

/// Tasks: 1 Build (summary), 2 Set tank 2d (2–3 Nov), 3 Set pump 3d (4–6 Nov), 4 Pipe line 10 5d (9–13 Nov),
/// 5 Scaffold 4d (4–9 Nov), 6 Demolish old tank 2d (16–17 Nov), 7 Handover (milestone).
const PLAN: Template = Template { make: None, id: "t", name: "4D", color: "", desc: "",
    rows: "0|Build\n1|Set tank|2d\n1|Set pump|3d|2\n1|Pipe line 10|5d|3\n1|Scaffold|4d|2\n1|Demolish old tank|2d|4\n1|Handover|0|6", people: "", assign: "", costs: "" };

fn model(text: &str) -> Model {
    let (name, objects) = parse(text).unwrap();
    Model { file: "mini.dlayout".into(), name, hash: crate::verify::checksum(text.as_bytes()), read: "2026-11-01 09:00".into(), objects: crate::carry::Shared::new(objects) }
}
fn plan() -> Doc {
    let mut doc = Doc::new(build(&PLAN, d(2026, 11, 2)));
    doc.apply(Op::Link4dModel { model: Some(model(MINI)) }, F).unwrap();
    doc
}
fn uid(doc: &Doc, row: usize) -> u32 { doc.p.tasks[row - 1].uid }
fn obj(tag: &str) -> (String, String) { (String::new(), tag.into()) }
fn at(doc: &Doc, tag: &str) -> usize { doc.p.model4d.model.as_ref().unwrap().objects.iter().position(|o| o.tag == tag).unwrap() }
fn state_of(doc: &Doc, tag: &str, day: NaiveDate, planned: bool) -> (State, f64) {
    let c = Calc::new(&doc.p, F, day);
    states(&c, &resolve(&doc.p), day, planned)[at(doc, tag)]
}

#[test]
fn reading_a_model_with_unknown_fields_and_missing_lists() {
    let (name, o) = parse(MINI).unwrap();
    assert_eq!(name, "Mini");
    let got: Vec<(&str, &str, &str, &str, &str)> = o.iter().map(|x| (x.ty.as_str(), x.kind.as_str(), x.tag.as_str(), x.area.as_str(), x.line.as_str())).collect();
    assert_eq!(got, [("equipment", "tank", "T-1", "", ""), ("equipment", "pump", "P-1A", "Pump area", ""), ("line", "line", "6\"-P-10", "Pump area", ""),
        ("component", "gate", "6\"-P-10/gate1", "Pump area", "6\"-P-10"), ("component", "gate", "6\"-P-10/gate2", "Pump area", "6\"-P-10"), ("component", "check", "XV-1", "Pump area", "6\"-P-10"), ("rack", "rack", "PR-1", "", "")]);
    assert_eq!((o[1].unit.as_str(), o[3].uid.as_str(), o[0].key()), ("U100", "u-g", "equipment:tank:t-1".to_string()));
    // Only equipment: every other list missing.
    assert_eq!(parse(r#"{"equipment": [{"tag": "V-1"}]}"#).unwrap().1, vec![Obj { tag: "V-1".into(), ty: "equipment".into(), kind: "equipment".into(), ..Default::default() }]);
    assert!(parse("not json").unwrap_err().contains("not a Datum Layout model"));
    assert!(parse(r#"{"format": 2, "lines": []}"#).unwrap_err().contains("newer"));
    assert!(parse(r#"{"name": "a plan", "tasks": []}"#).is_err(), "no equipment, lines or steel");
    assert!(parse("[1, 2]").is_err());
    // The sample model of the example: 3 equipment, 5 lines, 9 components, no areas set.
    let (n, s) = parse(crate::samples::SAMPLE).unwrap();
    assert_eq!((n.as_str(), s.len(), s.iter().filter(|x| x.ty == "component").count(), s.iter().filter(|x| !x.area.is_empty()).count()), ("Pump suction and discharge", 17, 9, 0));
    assert!(s.iter().any(|x| x.tag == "4\"-P-1003-CS1/gate1" && x.line == "4\"-P-1003-CS1"));
    // A file: read through the size limit, with its checksum.
    let dir = std::env::temp_dir().join(format!("datum-4d-read-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("mini.dlayout");
    std::fs::write(&f, MINI.replace('\n', "\r\n")).unwrap();
    let m = read(&f, &rel(Some(&dir.join("plan.dplan")), &f), "now").unwrap();
    assert_eq!((m.file.as_str(), m.objects.len(), m.hash.clone()), ("mini.dlayout", 7, crate::verify::checksum(MINI.as_bytes())), "relative to the plan; CRLF reads as LF");
    assert_eq!(locate(Some(&dir.join("plan.dplan")), "mini.dlayout"), f);
    assert!(read(&dir.join("none.dlayout"), "none.dlayout", "").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn links_find_objects_by_uid_then_by_type_kind_and_tag() {
    let mut doc = plan();
    doc.apply(Op::Link4dLink { objects: vec![("u-t".into(), String::new()), obj("equipment:pump:p-1a")], tasks: vec![uid(&doc, 2)], role: Role::Build, remove: false }, F).unwrap();
    assert_eq!(doc.p.model4d.links.iter().map(|k| (k.uid.as_str(), k.key.as_str())).collect::<Vec<_>>(), [("u-t", "equipment:tank:t-1"), ("u-p", "equipment:pump:p-1a")], "the reference is filled in from the model");
    let r = resolve(&doc.p);
    assert_eq!((r.of[0][0].2, r.of[1][0].2, r.by_tag), (How::Uid, How::Uid, 0));
    // A fresh copy of the model: every uid new, the same tags. Both links still find their objects, by tag.
    let fresh = MINI.replace("\"u-", "\"v-");
    doc.apply(Op::Link4dModel { model: Some(model(&fresh)) }, F).unwrap();
    let ch = doc.p.model4d.changes.clone().unwrap();
    assert_eq!((ch.added, ch.removed, ch.renamed, ch.by_tag), (0, 0, 0, 7), "{ch:?}");
    let r = resolve(&doc.p);
    assert_eq!((r.of[0][0].2, r.of[1][0].2, r.by_tag, r.gone.len()), (How::Tag, How::Tag, 2, 0));
    let c = Calc::new(&doc.p, F, d(2026, 11, 2));
    let f = export(&c);
    assert_eq!((f["objects"][0]["uid"].as_str(), f["objects"][0]["how"].as_str()), (Some("v-t"), Some("tag")), "the 4D file names the model's own uid");
    // Renamed as well as a new uid: nothing finds it; the link is listed as gone.
    doc.apply(Op::Link4dModel { model: Some(model(&fresh.replace("\"T-1\"", "\"T-9\""))) }, F).unwrap();
    let r = resolve(&doc.p);
    assert_eq!((r.gone.len(), r.of[0].len()), (1, 0));
    let k = checks(&Calc::new(&doc.p, F, d(2026, 11, 2)), &r);
    assert_eq!((k[2].key.as_str(), k[2].count, k[2].objects[0].tag.as_str()), ("gone", 1, "t-1"));
    // A task deleted: its link is listed too, and ignored.
    let mut doc = plan();
    doc.apply(Op::Link4dLink { objects: vec![obj("equipment:pump:p-1a")], tasks: vec![uid(&doc, 3)], role: Role::Build, remove: false }, F).unwrap();
    doc.apply(Op::Delete { uids: vec![uid(&doc, 3)] }, F).unwrap();
    assert_eq!(resolve(&doc.p).no_task, vec![0]);
    assert!(doc.apply(Op::Link4dLink { objects: vec![obj("equipment:pump:p-1a")], tasks: vec![999], role: Role::Build, remove: false }, F).is_err());
    assert!(doc.apply(Op::Link4dLink { objects: vec![], tasks: vec![uid(&doc, 2)], role: Role::Build, remove: false }, F).is_err());
}

#[test]
fn rules_with_wildcards_in_order_and_links_by_hand_win() {
    assert!(matches("*-P-1?", "6\"-p-10") && matches("gate, check", "CHECK") && !matches("P-1?", "P-100") && matches("", "x") && matches("a*b*c", "aXXbYc") && !matches("a*b*c", "aXXbY"));
    let mut doc = plan();
    let (tank, pump, pipe) = (uid(&doc, 2), uid(&doc, 3), uid(&doc, 4));
    let rule = |kind: &str, area: &str, tag: &str, line: &str, task: u32| Rule { kind: kind.into(), area: area.into(), tag: tag.into(), line: line.into(), task, ..Default::default() };
    // 1 the tank; 2 anything tagged P-*; 3 the line and its components; 4 every gate (shadowed by 3); 5 a kind no object has.
    let rules = vec![rule("tank", "", "", "", tank), rule("", "", "P-*", "", pump), rule("", "", "", "*-P-1?", pipe), rule("gate", "", "", "", tank), rule("compressor", "", "", "", pump)];
    doc.apply(Op::Link4dRules { rules }, F).unwrap();
    assert_eq!(doc.p.model4d.rules.iter().map(|r| r.id).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
    let r = resolve(&doc.p);
    let uids: Vec<u32> = doc.p.tasks.iter().map(|t| t.uid).collect();
    let task_of = |r: &Res, o: usize| r.of[o].first().map(|x| uids[x.0]);
    assert_eq!((0..7).map(|o| task_of(&r, o)).collect::<Vec<_>>(), [Some(tank), Some(pump), Some(pipe), Some(pipe), Some(pipe), Some(pipe), None]);
    assert_eq!((r.rule_hits.clone(), r.rule_any.clone()), (vec![1, 1, 4, 0, 0], vec![true, true, true, true, false]));
    // An area (or unit) condition.
    doc.apply(Op::Link4dRules { rules: vec![rule("", "u100", "", "", pump)] }, F).unwrap();
    assert_eq!(resolve(&doc.p).rule_hits, vec![5], "the pump, the line and its three components are in unit U100");
    // A link by hand wins: the first gate goes to the tank's task, the rule no longer decides for it.
    doc.apply(Op::Link4dRules { rules: vec![rule("", "", "", "*-P-1?", pipe)] }, F).unwrap();
    doc.apply(Op::Link4dLink { objects: vec![("u-g".into(), String::new())], tasks: vec![tank], role: Role::Build, remove: false }, F).unwrap();
    let r = resolve(&doc.p);
    assert_eq!((r.of[3].len(), r.of[3][0].2, task_of(&r, 3), r.rule_hits[0]), (1, How::Uid, Some(tank), 3));
    let k = checks(&Calc::new(&doc.p, F, d(2026, 11, 2)), &r);
    assert_eq!((k[0].count, k[4].count), (3, 0), "tank, pump and rack unlinked; the rule links three");
    doc.apply(Op::Link4dLink { objects: vec![("u-g".into(), String::new())], tasks: vec![], role: Role::Build, remove: true }, F).unwrap();
    assert_eq!(task_of(&resolve(&doc.p), 3), Some(pipe), "unlinked by hand, the rule takes it again");
    assert!(doc.apply(Op::Link4dRules { rules: vec![rule("tank", "", "", "", 999)] }, F).is_err());
    // A rule whose task is deleted links nothing; the next rule takes its objects.
    doc.apply(Op::Link4dRules { rules: vec![rule("pump", "", "", "", uid(&doc, 5)), rule("equipment", "", "", "", tank)] }, F).unwrap();
    doc.apply(Op::Delete { uids: vec![uid(&doc, 5)] }, F).unwrap();
    let r = resolve(&doc.p);
    assert_eq!((r.rule_hits.clone(), r.of[1].first().map(|x| x.0)), (vec![0, 2], Some(1)), "the pump goes to Set tank, with the tank");
}

#[test]
fn roles_temporary_and_remove_and_states_on_dates() {
    let mut doc = plan();
    let (tank, pump, scaffold, demolish) = (uid(&doc, 2), uid(&doc, 3), uid(&doc, 5), uid(&doc, 6));
    let link = |doc: &mut Doc, o: &str, t: u32, role: Role| doc.apply(Op::Link4dLink { objects: vec![(o.into(), String::new())], tasks: vec![t], role, remove: false }, F).unwrap();
    link(&mut doc, "u-t", tank, Role::Build);
    link(&mut doc, "u-t", demolish, Role::Remove);
    link(&mut doc, "u-r", scaffold, Role::Temporary);
    link(&mut doc, "u-p", pump, Role::Build);
    // The tank is built 2–3 Nov and demolished 16–17 Nov.
    for (day, s) in [(d(2026, 11, 1), State::NotStarted), (d(2026, 11, 2), State::InProgress), (d(2026, 11, 3), State::Complete), (d(2026, 11, 13), State::Complete), (d(2026, 11, 16), State::InProgress), (d(2026, 11, 17), State::Removed)] {
        assert_eq!(state_of(&doc, "T-1", day, false).0, s, "{day}");
    }
    assert_eq!(state_of(&doc, "T-1", d(2026, 11, 2), false).1, 50.0, "one of two days at the end of 2 Nov");
    // The scaffold (rack) is up from the scaffold task's start (4 Nov) to its finish (9 Nov).
    for (day, s) in [(d(2026, 11, 3), State::NotStarted), (d(2026, 11, 4), State::Temporary), (d(2026, 11, 6), State::Temporary), (d(2026, 11, 9), State::Removed)] {
        assert_eq!(state_of(&doc, "PR-1", day, false).0, s, "{day}");
    }
    // A removal alone: the object stands until it is taken away.
    link(&mut doc, "u-l", demolish, Role::Remove);
    assert_eq!((state_of(&doc, "6\"-P-10", d(2026, 11, 2), false).0, state_of(&doc, "6\"-P-10", d(2026, 11, 18), false).0), (State::Complete, State::Removed));
    // Set pump 4–6 Nov: two of three working days done at the end of 5 Nov.
    assert_eq!(state_of(&doc, "P-1A", d(2026, 11, 5), false), (State::InProgress, 66.7));
    // Planned (baseline 0) and now: the baseline, then the pump takes 6 days; now it is still in progress
    // on 6 Nov where the plan had it complete; the status date sets its % complete.
    doc.apply(Op::Baseline { uids: vec![], clear: false, n: 0 }, F).unwrap();
    doc.apply(Op::Set { uid: pump, field: "dur".into(), value: "6d".into() }, F).unwrap();
    assert_eq!((state_of(&doc, "P-1A", d(2026, 11, 6), true).0, state_of(&doc, "P-1A", d(2026, 11, 6), false)), (State::Complete, (State::InProgress, 50.0)));
    doc.apply(Op::Set { uid: tank, field: "pct".into(), value: "100".into() }, F).unwrap();
    doc.apply(Op::Set { uid: pump, field: "pct".into(), value: "20".into() }, F).unwrap();
    doc.apply(Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-11-05") }, F).unwrap();
    // 20 % on the status date (after 2 of 6 days): 4.8 days left from 6 Nov, to 12 Nov; a day after the
    // status date it is 20 + 80 × 1/4.8.
    let c = Calc::new(&doc.p, F, d(2026, 11, 5));
    assert_eq!(c.text(2, "finish"), "2026-11-12", "the 80 % left after the status date");
    assert_eq!(state_of(&doc, "P-1A", d(2026, 11, 5), false), (State::InProgress, 20.0));
    assert_eq!(state_of(&doc, "P-1A", d(2026, 11, 4), false), (State::InProgress, 10.0), "half of the 20 % by the end of the first of two days");
    let p6 = state_of(&doc, "P-1A", d(2026, 11, 6), false).1;
    assert_eq!(p6, 36.7);
    // The preview: counts by state per area and kind, what is in progress, the timeline.
    let pv = preview(&c, d(2026, 11, 6), false);
    assert_eq!((pv.counts, pv.unlinked), ([0, 1, 2, 1, 0], 3), "{pv:?}");
    assert_eq!(pv.groups.iter().map(|g| (g.area.as_str(), g.kind.as_str(), g.counts)).collect::<Vec<_>>(), [("", "rack", [0, 0, 0, 1, 0]), ("", "tank", [0, 0, 1, 0, 0]), ("Pump area", "line", [0, 0, 1, 0, 0]), ("Pump area", "pump", [0, 1, 0, 0, 0])],
        "the scaffold is up, the tank in, the line stands until it is demolished, the pump under way");
    assert_eq!(pv.active.iter().map(|a| (a.name.as_str(), a.objects, a.pct)).collect::<Vec<_>>(), [("Set pump", 1, 36.7), ("Scaffold", 1, 25.0)], "the scaffold, not started by the status date, now starts on 6 Nov");
    assert!(pv.timeline.first().is_some_and(|x| x == "2026-11-02") && pv.timeline.contains(&"2026-11-12".to_string()) && pv.timeline.windows(2).all(|w| w[0] < w[1]), "{:?}", pv.timeline);
    let pl = preview(&c, d(2026, 11, 6), true);
    assert_eq!(pl.counts, [0, 0, 3, 1, 0], "as planned the pump was in on 6 Nov");
    // Roles set on objects: a link by hand takes it; an object linked only by a rule gets one by hand.
    doc.apply(Op::Link4dRules { rules: vec![Rule { kind: "gate".into(), task: uid(&doc, 4), ..Default::default() }] }, F).unwrap();
    doc.apply(Op::Link4dRole { objects: vec![("u-g".into(), String::new()), ("u-r".into(), String::new())], role: Role::Remove }, F).unwrap();
    let l = &doc.p.model4d.links;
    assert!(l.iter().any(|k| k.uid == "u-g" && k.role == Role::Remove && k.task == uid(&doc, 4)) && l.iter().any(|k| k.uid == "u-r" && k.role == Role::Remove));
    assert!(doc.apply(Op::Link4dRole { objects: vec![("u-v".into(), String::new())], role: Role::Remove }, F).is_err(), "not linked");
}

#[test]
fn each_check_points_to_its_tasks_and_objects() {
    let mut doc = plan();
    let (tank, pump, pipe, scaffold) = (uid(&doc, 2), uid(&doc, 3), uid(&doc, 4), uid(&doc, 5));
    let ck = |doc: &Doc| checks(&Calc::new(&doc.p, F, d(2026, 11, 2)), &resolve(&doc.p));
    let k = ck(&doc);
    assert_eq!(k.iter().map(|x| (x.key.as_str(), x.count)).collect::<Vec<_>>(), [("unlinked", 7), ("no_objects", 5), ("gone", 0), ("conflict", 0), ("rule_none", 0)]);
    assert!(k[1].tasks.is_empty() && k[1].text.contains("choose a code or WBS"), "only a count when nothing is chosen (the milestone and the summary are not counted)");
    doc.apply(Op::Link4dLink { objects: vec![("u-p".into(), String::new())], tasks: vec![pump], role: Role::Build, remove: false }, F).unwrap();
    doc.apply(Op::Link4dLink { objects: vec![("u-p".into(), String::new())], tasks: vec![scaffold], role: Role::Remove, remove: false }, F).unwrap();
    doc.apply(Op::Link4dLink { objects: vec![("u-t".into(), String::new())], tasks: vec![tank, pipe], role: Role::Build, remove: false }, F).unwrap();
    doc.apply(Op::Link4dRules { rules: vec![Rule { kind: "compressor".into(), task: pipe, ..Default::default() }] }, F).unwrap();
    // Which tasks should have objects: those coded Work=Install, or under the summary Build.
    doc.apply(Op::Set { uid: pipe, field: "code:Work".into(), value: "Install".into() }, F).unwrap();
    doc.apply(Op::Set { uid: uid(&doc, 6), field: "code:Work".into(), value: "Install".into() }, F).unwrap();
    doc.apply(Op::Link4dOpts { opts: Opts { code: "Work=install".into(), ..Default::default() } }, F).unwrap();
    let k = ck(&doc);
    assert_eq!(k.iter().map(|x| (x.key.as_str(), x.count)).collect::<Vec<_>>(), [("unlinked", 5), ("no_objects", 1), ("gone", 0), ("conflict", 1), ("rule_none", 1)]);
    assert_eq!((k[0].objects.iter().map(|o| o.tag.as_str()).collect::<Vec<_>>(), k[1].tasks.clone()), (vec!["6\"-P-10", "6\"-P-10/gate1", "6\"-P-10/gate2", "XV-1", "PR-1"], vec![uid(&doc, 6)]));
    assert_eq!((k[3].objects[0].tag.as_str(), k[3].tasks.clone()), ("P-1A", vec![pump, scaffold]), "built 4–6 Nov and taken away 4–9 Nov: at once; the tank's two builds do not overlap and share a role");
    assert!(k[4].text.contains("kind compressor") && k[4].tasks == vec![pipe]);
    doc.apply(Op::Link4dOpts { opts: Opts { wbs: vec![uid(&doc, 1)], ..Default::default() } }, F).unwrap();
    assert_eq!(ck(&doc)[1].tasks, vec![uid(&doc, 6)], "under Build: Demolish old tank has none (the milestone is not work)");
}

#[test]
fn the_4d_file_round_trip_and_its_contents() {
    let mut doc = plan();
    let (tank, pump) = (uid(&doc, 2), uid(&doc, 3));
    doc.apply(Op::Link4dLink { objects: vec![("u-t".into(), String::new())], tasks: vec![tank], role: Role::Build, remove: false }, F).unwrap();
    doc.apply(Op::Link4dRules { rules: vec![Rule { kind: "pump".into(), task: pump, ..Default::default() }, Rule { kind: "rack".into(), task: pump, role: Role::Temporary, ..Default::default() }] }, F).unwrap();
    doc.apply(Op::Baseline { uids: vec![], clear: false, n: 0 }, F).unwrap();
    doc.apply(Op::Set { uid: tank, field: "pct".into(), value: "100".into() }, F).unwrap();
    doc.apply(Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-11-03") }, F).unwrap();
    let c = Calc::new(&doc.p, F, d(2026, 11, 3));
    let t = export_text(&c);
    assert!(t.ends_with("}\n") && !t.contains('\r'));
    let v = read_file(&t).unwrap();
    assert_eq!((v["app"].as_str(), v["format"].as_u64(), v["plan"].as_str(), v["status_date"].as_str()), (Some("Datum Plan"), Some(1), Some("4D"), Some("2026-11-03")));
    assert_eq!((v["model"]["file"].as_str(), v["model"]["objects"].as_u64(), v["model"]["linked"].as_u64(), v["model"]["hash"].as_str()), (Some("mini.dlayout"), Some(7), Some(3), Some(crate::verify::checksum(MINI.as_bytes()).as_str())));
    assert_eq!(v["tasks"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Set tank", "Set pump"], "only the linked tasks, in plan order");
    let st = &v["tasks"][0];
    assert_eq!((st["planned_start"].as_str(), st["planned_finish"].as_str(), st["start"].as_str(), st["finish"].as_str(), st["pct"].as_u64(), st["critical"].as_bool()), (Some("2026-11-02T08:00"), Some("2026-11-03T17:00"), Some("2026-11-02T08:00"), Some("2026-11-03T17:00"), Some(100), Some(false)));
    assert_eq!((v["tasks"][1]["planned_start"].as_str(), v["tasks"][1]["start"].as_str(), v["tasks"][1]["done"].as_bool()), (Some("2026-11-04T08:00"), Some("2026-11-04T08:00"), Some(false)));
    let o: Vec<(&str, &str, &str, &str)> = v["objects"].as_array().unwrap().iter().map(|x| (x["tag"].as_str().unwrap(), x["kind"].as_str().unwrap(), x["links"][0]["role"].as_str().unwrap(), x["how"].as_str().unwrap())).collect();
    assert_eq!(o, [("T-1", "tank", "build", "uid"), ("P-1A", "pump", "build", "rule"), ("PR-1", "rack", "temporary", "rule")]);
    assert_eq!((v["objects"][1]["area"].as_str(), v["objects"][1]["links"][0]["task"].as_u64()), (Some("Pump area"), Some(pump as u64)));
    // Written beside the plan, and again when asked on save.
    let dir = std::env::temp_dir().join(format!("datum-4d-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plan = dir.join("Pumps.dplan");
    assert_eq!(beside(&plan), dir.join("Pumps.d4d.json"));
    assert!(auto_write(&c, &plan).is_none(), "off unless asked");
    doc.apply(Op::Link4dOpts { opts: Opts { auto: true, ..Default::default() } }, F).unwrap();
    let c = Calc::new(&doc.p, F, d(2026, 11, 3));
    assert_eq!(auto_write(&c, &plan).unwrap().unwrap(), dir.join("Pumps.d4d.json"));
    assert_eq!(std::fs::read_to_string(dir.join("Pumps.d4d.json")).unwrap(), export_text(&c));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(read_file(r#"{"format": 2}"#).is_err() && read_file("x").is_err());
    // The plan file keeps the link, the model's objects included, and reads back the same.
    let back = crate::model::Project::from_json(&serde_json::to_string(&doc.p).unwrap()).unwrap();
    assert_eq!(back.model4d, doc.p.model4d);
    assert!(!serde_json::to_string(&crate::model::Project::new("x", d(2026, 11, 2))).unwrap().contains("model4d"), "nothing written without a link");
}

#[test]
fn rereading_with_added_removed_and_renamed_objects() {
    let mut doc = plan();
    doc.apply(Op::Link4dLink { objects: vec![("u-p".into(), String::new())], tasks: vec![uid(&doc, 3)], role: Role::Build, remove: false }, F).unwrap();
    // P-1A renamed P-1B (same uid); the rack removed; a deck added; the tank gets a new uid (found by tag).
    let next = MINI.replace("\"P-1A\"", "\"P-1B\"").replace(r#""racks": [{"id": 8, "uid": "u-r", "tag": "PR-1", "tiers": [5.0]}]"#, r#""decks": [{"uid": "u-d", "tag": "D-1"}]"#).replace("\"u-t\"", "\"w-t\"");
    doc.apply(Op::Link4dModel { model: Some(model(&next)) }, F).unwrap();
    let ch = doc.p.model4d.changes.clone().unwrap();
    assert_eq!((ch.added, ch.removed, ch.renamed, ch.by_tag), (1, 1, 1, 1));
    assert_eq!(ch.list, ["Renamed: P-1A → P-1B", "Added: D-1 (deck)", "Removed: PR-1 (rack)"]);
    assert_eq!(doc.p.model4d.links[0].key, "equipment:pump:p-1b", "the link follows the rename");
    let r = resolve(&doc.p);
    assert_eq!((r.of[1].len(), r.of[1][0].2), (1, How::Uid));
    let v = view(&Calc::new(&doc.p, F, d(2026, 11, 2)), &Filter { kind: "equipment".into(), ..Default::default() });
    assert_eq!((v.objects, v.matching, v.linked, v.rows.len(), v.rows[1].tag.as_str()), (7, 2, 1, 2, "P-1B"));
    let v = view(&Calc::new(&doc.p, F, d(2026, 11, 2)), &Filter { linked: "no".into(), text: "p-10".into(), ..Default::default() });
    assert_eq!(v.matching, 4, "the line and its three components, none linked");
    // Taken out: the links and rules stay, with nothing to find.
    doc.apply(Op::Link4dModel { model: None }, F).unwrap();
    assert!(doc.p.model4d.model.is_none() && doc.p.model4d.links.len() == 1 && resolve(&doc.p).gone.len() == 1);
}

#[test]
fn every_4d_edit_is_one_undo_step() {
    let mut doc = Doc::new(build(&PLAN, d(2026, 11, 2)));
    let p0 = doc.p.clone();
    let ops = vec![
        Op::Link4dModel { model: Some(model(MINI)) },
        Op::Link4dLink { objects: vec![("u-t".into(), String::new())], tasks: vec![doc.p.tasks[1].uid], role: Role::Build, remove: false },
        Op::Link4dRole { objects: vec![("u-t".into(), String::new())], role: Role::Temporary },
        Op::Link4dRules { rules: vec![Rule { kind: "pump".into(), task: doc.p.tasks[2].uid, ..Default::default() }] },
        Op::Link4dOpts { opts: Opts { auto: true, code: "Trade".into(), wbs: vec![] } },
        Op::Link4dModel { model: Some(model(&MINI.replace("\"T-1\"", "\"T-2\""))) },
    ];
    let mut states = vec![doc.p.clone()];
    for o in ops { doc.apply(o, F).unwrap(); states.push(doc.p.clone()) }
    assert_eq!(doc.p.model4d.links[0].role, Role::Temporary);
    for k in (0..6).rev() { doc.undo(); assert_eq!(doc.p, states[k], "undo step {k}") }
    assert_eq!(doc.p, p0);
    let (undo, _) = doc.history_names(0);
    assert!(undo.is_empty());
    doc.redo();
    assert_eq!(doc.p, states[1]);
}

#[test]
fn the_example_plans_build_and_teach_what_they_say() {
    let today = d(2026, 11, 30);
    // The fit-out: a takt train of five trades through eight zones, a baseline, four weeks in, one catch-up.
    let p = crate::samples::fitout(today);
    let c = Calc::new(&p, F, today);
    assert!(c.error.is_none());
    assert_eq!((p.status, p.locations.trains.len(), p.tasks.iter().filter(|t| t.takt.is_some_and(|k| k.1 != 0 && k.2 != 0)).count()), (Some(d(2026, 11, 27)), 1, 40));
    assert!(p.tasks.iter().all(|t| t.bls.contains_key(&0)));
    let l = crate::lob::lob(&c, &p.locations.opts);
    assert_eq!((l.group.as_str(), l.rows.len(), l.lines.len(), l.baseline), ("code:Trade", 8, 5, true));
    assert_eq!(l.warnings.iter().map(|w| (w.kind.as_str(), l.lines[w.line].name.as_str(), l.rows[w.row].name.as_str())).collect::<Vec<_>>(), [("converge", "MEP first fix", "Zone 2A")], "the one warning the notes explain");
    assert!(p.ui["tour"]["linear"].as_str().unwrap().contains("Zone 2A") && p.ui["tour"].as_object().unwrap().len() == 3);
    let w = crate::lob::whatif(&c, &p.locations.opts, "Partitions", 60.0).unwrap();
    assert!(w.finish < w.finish_now, "a faster partitions crew finishes sooner");
    // As the notes say: a takt of 4 days, Update: the same 40 tasks change, the work done keeps its dates.
    let mut doc = Doc::new(p.clone());
    let mut t = p.locations.trains[0].clone();
    t.takt = 4.0;
    doc.apply(Op::Takt { train: t, delete: false }, F).unwrap();
    let done: Vec<_> = p.tasks.iter().filter(|t| t.act_start.is_some()).map(|t| (t.uid, t.act_start, t.act_finish)).collect();
    assert_eq!((doc.p.tasks.len(), doc.p.tasks.iter().filter(|t| t.act_start.is_some()).map(|t| (t.uid, t.act_start, t.act_finish)).collect::<Vec<_>>()), (p.tasks.len(), done));
    assert!(Calc::new(&doc.p, F, today).s.finish < c.s.finish, "a shorter takt finishes sooner");
    // The plant: every object of the sample model linked (one by hand, the rest by rules), one task
    // listed as having none (as the notes say), nothing else to check.
    let p = crate::samples::plant(today);
    let c = Calc::new(&p, F, today);
    assert!(c.error.is_none());
    let v = view(&c, &Filter::default());
    assert_eq!((v.objects, v.linked, v.by_hand, v.by_rule, v.rules.len()), (17, 17, 1, 16, 6));
    assert_eq!(v.checks.iter().map(|x| (x.key.as_str(), x.count)).collect::<Vec<_>>(), [("unlinked", 0), ("no_objects", 1), ("gone", 0), ("conflict", 0), ("rule_none", 0)]);
    assert_eq!(v.checks[1].tasks, vec![p.tasks.iter().find(|t| t.name == "Align pumps and couplings").unwrap().uid]);
    // A fresh copy of the Layout example (new uids) links the same: the rules by kind and line, the tank by its tag.
    let mut doc = Doc::new(p.clone());
    let fresh = crate::samples::SAMPLE.replace("\"uid\": \"", "\"uid\": \"x");
    doc.apply(Op::Link4dModel { model: Some(model(&fresh)) }, F).unwrap();
    let v = view(&Calc::new(&doc.p, F, today), &Filter::default());
    assert_eq!((v.linked, v.by_tag, v.checks[0].count), (17, 1, 0));
    // On the status date, now: the tank and pumps complete, the first suction line and the header under way.
    let pv = preview(&c, d(2026, 11, 27), false);
    assert_eq!(pv.counts, [9, 5, 3, 0, 0]);
    assert_eq!(pv.active.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Suction line 8\"-P-1001 with tee", "Discharge header 6\"-P-1005"]);
    let pl = preview(&c, d(2026, 11, 27), true);
    assert_eq!((pl.counts, pl.active[0].pct, pv.active[0].pct), ([9, 5, 3, 0, 0], 50.0, 25.0), "as planned the first suction line was half done");
    // The worked example of docs/formats/4d-link.md (and of Datum Layout's brief): made on 11 Jan 2027, status date 8 Jan.
    let q = crate::samples::plant(d(2027, 1, 11));
    let cq = Calc::new(&q, F, d(2027, 1, 11));
    assert_eq!((preview(&cq, d(2027, 1, 8), false).counts, preview(&cq, d(2027, 1, 8), true).active[0].pct, preview(&cq, d(2027, 1, 22), false).counts), ([9, 5, 3, 0, 0], 50.0, [0, 0, 17, 0, 0]));
    // The 4D file in docs/examples is the one the example writes (on the same day).
    let f = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/pumps.d4d.json")).unwrap_or_default();
    let mine = export_text(&Calc::new(&crate::samples::plant(d(2027, 1, 11)), F, d(2027, 1, 11)));
    if std::env::var("WRITE_D4D").is_ok() { std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/pumps.d4d.json"), &mine).unwrap() }
    // the app's version changes with every release, so it is left out of the comparison
    let unversioned = |t: &str| { let mut v: serde_json::Value = serde_json::from_str(t).unwrap_or_default(); v["version"] = "X".into(); v };
    assert_eq!(unversioned(&f), unversioned(&mine), "docs/examples/pumps.d4d.json is stale: run with WRITE_D4D=1");
    // A reader's planned % from the file's calendar: the first suction line at 50 % on 8 January (Thu 7,
    // Fri 8 of Thu 7 – Tue 12: two of its four working days across the weekend).
    let v = read_file(&f).unwrap();
    assert_eq!((v["tasks"][2]["id"].as_str(), v["tasks"][2]["calendar"].as_u64(), v["calendars"].as_array().map(Vec::len)), (Some("A1110"), Some(0), Some(1)));
    assert_eq!(read_pct(&v, 2, d(2027, 1, 8)), 50.0);
}

/// The sheets read the model as the Model4D table (only when a sheet asks for it); the report pack's
/// 4D progress: the objects by state per area on the status date, then the checks.
#[test]
fn the_model4d_table_and_the_report_pack_item() {
    let mut p = crate::samples::plant(d(2026, 11, 30));
    assert!(!crate::regtable::reads_model4d(&p));
    p.sheets.push(crate::model::SheetData { name: "4D".into(), cells: [("A1", "=ROWS(Model4D[Tag])"), ("A2", "=COUNTIF(Model4D[State],\"complete\")"), ("A3", "=INDEX(Model4D[Task],1)"), ("A4", "=COUNTIF(Model4D[Linked by],\"rule\")"), ("A5", "=INDEX(Model4D[% complete],4)")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), ..Default::default() });
    assert!(crate::regtable::reads_model4d(&p));
    let c = Calc::new(&p, F, d(2026, 11, 30));
    let v = crate::sheet::sheet_view(&c, 0).unwrap();
    let cell = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
    assert_eq!((cell("A1"), cell("A2"), cell("A3"), cell("A4"), cell("A5")), ("17".into(), "3".into(), "Set tank T-101".into(), "16".into(), "25%".into()), "the first suction line at 25 % on the status date");
    let k = crate::pack::Pack { name: "4D".into(), items: vec![crate::pack::Item { kind: "link4d".into(), ..Default::default() }], ..Default::default() };
    let deck = crate::pack::build(&c, &k);
    let s: Vec<&crate::pack::Slide> = deck.slides.iter().filter(|s| s.kind == "link4d").collect();
    let crate::pack::Block::Table(t) = &s[0].blocks[0] else { panic!("a table") };
    assert_eq!(t.rows, vec![vec!["(no area)", "9", "5", "3", "0", "0"], vec!["Total", "9", "5", "3", "0", "0"]], "the sample model has no areas set");
    let crate::pack::Block::Table(t) = &s.last().unwrap().blocks[0] else { panic!("a table") };
    assert_eq!((t.rows.len(), t.rows[1][1].as_str()), (5, "1"));
    let blank = crate::templates::build(&crate::templates::TEMPLATES[0], d(2026, 11, 2));
    let deck = crate::pack::build(&Calc::new(&blank, F, d(2026, 11, 2)), &k);
    assert!(format!("{:?}", deck.slides).contains("not linked to a plant model"));
}

/// A reader's planned %: the task's working minutes gone by the end of `day` over all of them, from the
/// file's periods alone (docs/formats/4d-link.md), as Datum Layout computes it.
fn read_pct(f: &serde_json::Value, task: usize, day: NaiveDate) -> f64 {
    let t = &f["tasks"][task];
    let cal = &f["calendars"][t["calendar"].as_u64().unwrap() as usize];
    let inst = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").unwrap();
    let hm = |s: &serde_json::Value| { let s = s.as_str().unwrap(); s[..2].parse::<i64>().unwrap() * 60 + s[3..].parse::<i64>().unwrap() };
    let (s, e) = (inst(t["planned_start"].as_str().unwrap()), inst(t["planned_finish"].as_str().unwrap()));
    let mins = |upto: chrono::NaiveDateTime| -> i64 {
        let mut n = 0;
        for d in s.date().iter_days().take_while(|d| *d <= e.date()) {
            let ds = d.to_string();
            let exc = cal["exceptions"].as_array().unwrap().iter().find(|x| x["from"].as_str().unwrap() <= ds.as_str() && ds.as_str() <= x["to"].as_str().unwrap());
            let work = exc.map_or(&cal["week"][chrono::Datelike::weekday(&d).num_days_from_monday() as usize], |x| &x["work"]);
            for p in work.as_array().unwrap() {
                let (a, b) = (d.and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::minutes(hm(&p[0])), d.and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::minutes(hm(&p[1])));
                let (a, b) = (a.max(s), b.min(e).min(upto));
                if b > a { n += (b - a).num_minutes() }
            }
        }
        n
    };
    let x = 100.0 * mins(day.succ_opt().unwrap().and_hms_opt(0, 0, 0).unwrap()) as f64 / mins(e) as f64;
    (x * 10.0).round() / 10.0
}

/// Working calendars in the 4D file: the project calendar with a holiday and an extra working Saturday,
/// a task on its own six-day calendar, an unused calendar left out; planned % on the task's calendar in
/// the preview and as a reader works it out from the file.
#[test]
fn the_4d_file_carries_the_working_calendars_of_its_tasks() {
    let mut p = build(&PLAN, d(2026, 11, 2));
    let std8 = crate::model::STD_HOURS.to_vec();
    let exc = |name: &str, a: NaiveDate, b: NaiveDate, hours: Vec<(u16, u16)>| crate::model::Exception { name: name.into(), from: a, to: b, hours };
    // Wed 11 Nov a holiday, Sat 14 Nov worked in the morning, and a holiday long before the plan (not written).
    p.calendars[0].exceptions = vec![exc("Old", d(2020, 1, 1), d(2020, 1, 1), vec![]), exc("Holiday", d(2026, 11, 11), d(2026, 11, 11), vec![]), exc("Saturday", d(2026, 11, 14), d(2026, 11, 14), vec![(480, 720)])];
    let mut six = crate::model::Calendar::standard("Six days");
    six.week[5] = std8.clone();
    p.calendars.push(six);
    p.calendars.push(crate::model::Calendar::full("Unused"));
    p.tasks[2].cal = Some("Six days".into());
    let mut doc = Doc::new(p);
    doc.apply(Op::Link4dModel { model: Some(model(MINI)) }, F).unwrap();
    let (pump, pipe) = (uid(&doc, 3), uid(&doc, 4));
    doc.apply(Op::Set { uid: pump, field: "dur".into(), value: "4d".into() }, F).unwrap();
    doc.apply(Op::Link4dLink { objects: vec![("u-p".into(), String::new())], tasks: vec![pump], role: Role::Build, remove: false }, F).unwrap();
    doc.apply(Op::Link4dLink { objects: vec![("u-l".into(), String::new())], tasks: vec![pipe], role: Role::Build, remove: false }, F).unwrap();
    let c = Calc::new(&doc.p, F, d(2026, 11, 2));
    let f = read_file(&export_text(&c)).unwrap();
    // Set pump 4 days on its own calendar: Wed 4 – Sat 7 Nov. Pipe line 10, 5 days (40 h) from Mon 9 Nov:
    // 9, 10, (11 a holiday), 12, 13 Nov (32 h), Sat 14 Nov 08:00–12:00, Mon 16 Nov 08:00–12:00.
    let ts: Vec<(&str, &str, &str, u64)> = f["tasks"].as_array().unwrap().iter().map(|t| (t["name"].as_str().unwrap(), t["planned_start"].as_str().unwrap(), t["planned_finish"].as_str().unwrap(), t["calendar"].as_u64().unwrap())).collect();
    assert_eq!(ts, [("Set pump", "2026-11-04T08:00", "2026-11-07T17:00", 1), ("Pipe line 10", "2026-11-09T08:00", "2026-11-16T12:00", 0)]);
    let cals = f["calendars"].as_array().unwrap();
    assert_eq!(cals.iter().map(|x| x["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Standard", "Six days"], "only the calendars used, the project's first");
    let day = serde_json::json!([["08:00", "12:00"], ["13:00", "17:00"]]);
    assert_eq!(cals[0]["week"], serde_json::json!([day, day, day, day, day, [], []]));
    assert_eq!(cals[0]["exceptions"], serde_json::json!([{ "from": "2026-11-11", "to": "2026-11-11", "work": [] }, { "from": "2026-11-14", "to": "2026-11-14", "work": [["08:00", "12:00"]] }]), "2020 is outside the plan's span and a year either side");
    assert_eq!((cals[1]["week"][5].clone(), cals[1]["week"][6].clone(), cals[1]["exceptions"].as_array().unwrap().len()), (day.clone(), serde_json::json!([]), 0));
    // Planned % on each task's calendar: the preview, and a reader from the file alone, agree.
    let st = |tag: &str, day: NaiveDate| state_of(&doc, tag, day, true);
    for (tag, k, day, want) in [("P-1A", 0, d(2026, 11, 6), 75.0), ("6\"-P-10", 1, d(2026, 11, 9), 20.0), ("6\"-P-10", 1, d(2026, 11, 10), 40.0), ("6\"-P-10", 1, d(2026, 11, 13), 80.0), ("6\"-P-10", 1, d(2026, 11, 11), 40.0), ("6\"-P-10", 1, d(2026, 11, 12), 60.0), ("6\"-P-10", 1, d(2026, 11, 14), 90.0), ("6\"-P-10", 1, d(2026, 11, 15), 90.0)] {
        assert_eq!((st(tag, day), read_pct(&f, k, day)), ((State::InProgress, want), want), "{tag} on {day}");
    }
    assert_eq!((st("P-1A", d(2026, 11, 7)).0, st("6\"-P-10", d(2026, 11, 16)).0), (State::Complete, State::Complete), "finished on the Saturday it works; on Monday at noon");
    // The 24-hour clock for an elapsed task; a reader without calendars has calendar_day_minutes.
    let mut q = doc.p.clone();
    q.tasks[2].elapsed = true;
    let f = export(&Calc::new(&q, F, d(2026, 11, 2)));
    assert_eq!((f["tasks"][0]["calendar"].as_u64(), f["calendars"][1]["name"].as_str(), f["calendars"][1]["week"][6].clone()), (Some(1), Some("24 Hours"), serde_json::json!([["00:00", "24:00"]])));
    assert_eq!(f["calendar_day_minutes"].as_i64(), Some(480));
    // Resource calendars on: the pipe line follows its crew's working time, their leave (12 Nov) included.
    let mut q = doc.p.clone();
    q.opts.res_cals = true;
    q.resources.push(crate::model::Resource { uid: 900, name: "Crew A".into(), exceptions: vec![exc("Leave", d(2026, 11, 12), d(2026, 11, 12), vec![])], ..Default::default() });
    q.tasks[3].res.push(crate::model::Assign { res: 900, units: 1.0, ..Default::default() });
    let f = export(&Calc::new(&q, F, d(2026, 11, 2)));
    let k = f["tasks"][1]["calendar"].as_u64().unwrap() as usize;
    assert_eq!((f["calendars"][k]["name"].as_str(), f["calendars"][k]["exceptions"].as_array().map(|x| x.iter().map(|e| (e["from"].as_str().unwrap(), e["to"].as_str().unwrap())).collect::<Vec<_>>())),
        (Some("Standard: Crew A"), Some(vec![("2026-11-11", "2026-11-12"), ("2026-11-14", "2026-11-14")])), "the holiday and the leave next to it written as one");
    let (c, day) = (Calc::new(&q, F, d(2026, 11, 2)), d(2026, 11, 13));
    assert_eq!(states(&c, &resolve(&q), day, true)[at(&doc, "6\"-P-10")].1, read_pct(&f, 1, day), "the preview and a reader agree on the crew's calendar");
}

/// At size: 2,000 tasks, a model of 21,000 objects (the file on one line) and a calendar with a
/// Christmas holiday in each of 80 years; only the holidays near the tasks are written.
#[test]
fn a_large_4d_file_with_calendars_stays_valid() {
    let mut p = crate::model::Project::new("Big", d(2026, 11, 2));
    for i in 0..2000 { let t = p.new_task(&format!("T{i}"), 0, 480 * (1 + i as i64 % 5)); p.tasks.push(t) }
    p.calendars[0].exceptions = (1990..2070).map(|y| crate::model::Exception { name: "Christmas".into(), from: d(y, 12, 25), to: d(y, 12, 26), hours: vec![] }).collect();
    p.normalize();
    let eq: Vec<serde_json::Value> = (0..21_000).map(|k| serde_json::json!({ "uid": format!("e{k}"), "tag": format!("P-{k}"), "kind": "pump" })).collect();
    let mut doc = Doc::new(p);
    doc.apply(Op::Link4dModel { model: Some(model(&serde_json::json!({ "format": 1, "equipment": eq }).to_string())) }, F).unwrap();
    let task = doc.p.tasks[7].uid;
    doc.apply(Op::Link4dRules { rules: vec![Rule { kind: "pump".into(), task, ..Default::default() }] }, F).unwrap();
    let t = export_text(&Calc::new(&doc.p, F, d(2026, 11, 2)));
    assert_eq!(t.lines().count(), 1, "one line above 20,000 objects");
    let v = read_file(&t).unwrap();
    assert_eq!((v["objects"].as_array().map(Vec::len), v["tasks"].as_array().map(Vec::len)), (Some(21_000), Some(1)));
    let ex: Vec<&str> = v["calendars"][0]["exceptions"].as_array().unwrap().iter().map(|e| e["from"].as_str().unwrap()).collect();
    assert_eq!(ex, ["2025-12-25", "2026-12-25"], "the task's span (2–4 November 2026) and a year either side");
}
