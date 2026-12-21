use super::*;
use crate::doc::{Doc, Op};
use std::io::Read as _;

const F: &str = "%Y-%m-%d";
fn d(m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, day).unwrap() }
const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// A plan in progress: a baseline, two closed periods, risks, a logo, a dashboard, a report, a sheet and the registers.
pub(crate) fn plan() -> Doc {
    let mut doc = Doc::new(crate::templates::build(&crate::templates::TEMPLATES[0], d(11, 2)));
    let mut op = |o: Op| doc.apply(o, F).unwrap_or_else(|e| panic!("{e}"));
    op(Op::Baseline { uids: vec![], clear: false, n: 0 });
    op(Op::UpdateProject { through: "2026-11-20".into(), reschedule: false });
    op(Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-11-20") });
    op(Op::Snapshot { label: "Week 1".into(), comment: String::new() });
    op(Op::UpdateProject { through: "2026-12-04".into(), reschedule: false });
    op(Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-12-04") });
    op(Op::Snapshot { label: "Week 2".into(), comment: String::new() });
    op(Op::Picture { id: 0, pic: Some(crate::model::Picture { id: 0, name: "Client".into(), role: "Client".into(), data: PNG.into() }) });
    op(Op::Risk { id: 0, risk: Some(crate::model::Risk { name: "Late parts".into(), prob: 3, impact: 4, owner: "Buyer".into(), response: "Second supplier".into(), status: "Open".into(), ..Default::default() }) });
    op(Op::Modules { on: vec!["procurement".into(), "contract".into(), "documents".into(), "hse".into()] });
    op(Op::Ui { key: "dashboards".into(), value: serde_json::json!([{ "name": "Client", "tiles": [{ "kind": "number", "title": "Done", "formula": "=PercentComplete" }, { "kind": "text", "title": "Note", "text": "All well" }, { "kind": "chart", "title": "Curve", "plan": "scurve" }] }]) });
    op(Op::Ui { key: "reports".into(), value: serde_json::json!([{ "name": "Weekly", "sections": [{ "kind": "kpis", "title": "Key figures" }, { "kind": "table", "title": "Critical", "cols": ["id", "name", "finish"], "filter": "Critical" }, { "kind": "text", "title": "Words", "text": "Hello" }] }]) });
    doc
}

fn calc(doc: &Doc) -> Calc<'_> { Calc::new(&doc.p, F, d(12, 4)) }

/// Every part of a .pptx: (name, bytes).
fn parts(b: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
    (0..z.len()).map(|i| { let mut f = z.by_index(i).unwrap(); let mut v = vec![]; f.read_to_end(&mut v).unwrap(); (f.name().unwrap().to_string(), v) }).collect()
}

fn well_formed(name: &str, b: &[u8]) {
    let mut r = quick_xml::Reader::from_reader(b);
    let mut buf = vec![];
    let mut depth = 0i32;
    loop {
        match r.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(_)) => depth += 1,
            Ok(quick_xml::events::Event::End(_)) => depth -= 1,
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => panic!("{name} is not well-formed: {e}"),
            _ => {}
        }
        buf.clear();
    }
    assert_eq!(depth, 0, "{name}: elements left open");
}

/// Checks a presentation: XML well-formed, the required parts, every relationship's target, a content type for each part, embedded workbooks readable.
pub(crate) fn check_pptx(b: &[u8]) -> usize {
    let ps = parts(b);
    let names: std::collections::HashSet<&str> = ps.iter().map(|p| p.0.as_str()).collect();
    for need in ["[Content_Types].xml", "_rels/.rels", "ppt/presentation.xml", "ppt/_rels/presentation.xml.rels", "ppt/slideMasters/slideMaster1.xml", "ppt/slideLayouts/slideLayout1.xml", "ppt/theme/theme1.xml", "docProps/core.xml", "docProps/app.xml"] {
        assert!(names.contains(need), "{need} missing");
    }
    let types = String::from_utf8(ps.iter().find(|p| p.0 == "[Content_Types].xml").unwrap().1.clone()).unwrap();
    for (name, data) in &ps {
        if name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".svg") { well_formed(name, data) }
        let ext = name.rsplit('.').next().unwrap();
        assert!(types.contains(&format!("PartName=\"/{name}\"")) || types.contains(&format!("Extension=\"{ext}\"")), "{name} has no content type");
        if name.ends_with(".xml") && name.starts_with("ppt/") && !name.contains("_rels") && name != "ppt/presProps.xml" && name != "ppt/viewProps.xml" && name != "ppt/tableStyles.xml" && !name.starts_with("ppt/theme") && !name.starts_with("ppt/charts") {
            assert!(types.contains(&format!("PartName=\"/{name}\"")), "{name} needs its own content type");
        }
        if name.ends_with(".rels") {
            let text = String::from_utf8(data.clone()).unwrap();
            let base = name.replace("_rels/", "").trim_end_matches(".rels").to_string();
            let dir = base.rsplit_once('/').map_or("", |x| x.0);
            for t in text.split("Target=\"").skip(1).map(|x| &x[..x.find('"').unwrap()]) {
                let mut path: Vec<&str> = if dir.is_empty() { vec![] } else { dir.split('/').collect() };
                for seg in t.split('/') { if seg == ".." { path.pop(); } else { path.push(seg) } }
                let full = path.join("/");
                assert!(names.contains(full.as_str()), "{name}: target {full} missing");
            }
        }
        if name.ends_with(".xlsx") {
            use calamine::Reader;
            let mut wb = calamine::Xlsx::new(std::io::Cursor::new(data.clone())).expect("the embedded workbook opens");
            assert!(wb.worksheet_range("Sheet1").is_ok());
        }
    }
    ps.iter().filter(|p| p.0.starts_with("ppt/slides/slide")).count()
}

#[test]
fn every_template_builds_a_valid_presentation_in_every_look() {
    let doc = plan();
    let c = calc(&doc);
    let out = std::env::var("PACK_OUT").ok();
    for t in templates() {
        for lk in LOOKS.iter() {
            let mut k = from_template(t.key, t.name);
            k.look = lk.key.into();
            let deck = build(&c, &k);
            assert!(deck.slides.len() >= t.items.len() - 1, "{}: {} slides", t.key, deck.slides.len());
            assert_eq!(deck.slides[0].kind, "title");
            let b = crate::io::pptx::write(&deck).unwrap();
            assert_eq!(check_pptx(&b), deck.slides.len(), "{}", t.key);
            let charts = deck.slides.iter().flat_map(|s| &s.blocks).filter(|b| matches!(b, Block::Chart(_))).count();
            assert_eq!(parts(&b).iter().filter(|p| p.0.starts_with("ppt/charts/chart")).count(), charts, "{}: a native chart per chart block", t.key);
            if let Some(dir) = &out { std::fs::write(format!("{dir}/{}-{}.pptx", t.key, lk.key), &b).unwrap() }
        }
    }
}

#[test]
fn every_kind_builds_and_writes() {
    let doc = plan();
    let c = calc(&doc);
    let mut k = from_template("", "All");
    k.items = CATALOGUE.iter().map(|x| Item { kind: x.key.into(), text: "Text".into(), ..Item::default() }).collect();
    k.items.iter_mut().find(|i| i.kind == "report").unwrap().src = "Weekly".into();
    k.items.iter_mut().find(|i| i.kind == "sheet").unwrap().src = "Plan!A1:D6".into();
    let deck = build(&c, &k);
    for x in CATALOGUE.iter() {
        assert!(deck.slides.iter().any(|s| s.item == k.items.iter().position(|i| i.kind == x.key).unwrap()), "{} made no slide; notes {:?}", x.key, deck.notes);
    }
    let b = crate::io::pptx::write(&deck).unwrap();
    check_pptx(&b);
    // Pictures carry an SVG and its PNG.
    let ps = parts(&b);
    assert!(ps.iter().any(|p| p.0.ends_with(".svg")) && ps.iter().any(|p| p.0.ends_with(".png") && p.1.starts_with(b"\x89PNG")));
    let slide = ps.iter().find(|p| p.0.starts_with("ppt/slides/slide") && String::from_utf8_lossy(&p.1).contains("svgBlip")).expect("an SVG picture");
    assert!(String::from_utf8_lossy(&slide.1).contains("r:embed"));
    if let Ok(dir) = std::env::var("PACK_OUT") { std::fs::write(format!("{dir}/all-kinds.pptx"), &b).unwrap() }
}

#[test]
fn the_deck_shows_the_engines_own_figures() {
    let doc = plan();
    let c = calc(&doc);
    let k = Pack { name: "P".into(), items: vec![it("figures"), with("scurve", |i| i.unit = "week".into()), it("milestones")], ..Pack::default() };
    let deck = build(&c, &k);
    let Block::Figures { items } = &deck.slides[0].blocks[0] else { panic!() };
    assert_eq!(items[0].value, c.summary().finish);
    let f = crate::controls::dash_figures(&c, "week");
    assert_eq!(items[2].value, format!("{:.1}%", f.actual));
    let Block::Chart(ch) = &deck.slides[1].blocks[0] else { panic!() };
    let s = crate::report::scurve(&c, "week", &c.p.periods.weight, None);
    assert_eq!(ch.cats.len(), s.days.len());
    assert_eq!(ch.series[0].vals.last().unwrap().unwrap(), (s.planned.last().unwrap() * 10.0).round() / 10.0);
    // The chart's workbook holds the same numbers.
    let b = crate::io::pptx::write(&deck).unwrap();
    let book = parts(&b).into_iter().find(|p| p.0 == "ppt/embeddings/Workbook1.xlsx").unwrap().1;
    use calamine::Reader;
    let r = calamine::Xlsx::new(std::io::Cursor::new(book)).unwrap().worksheet_range("Sheet1").unwrap();
    assert_eq!(r.get_value((0, 1)).unwrap().to_string(), "Planned");
    assert_eq!(r.get_value((s.days.len() as u32, 1)).unwrap().to_string().parse::<f64>().unwrap(), ch.series[0].vals.last().unwrap().unwrap());
    // Milestone table rows are the milestones.
    let Block::Table(t) = &deck.slides[2].blocks[0] else { panic!() };
    assert_eq!(t.rows.len() + t.more, crate::milestones::list(&c, 0, 14).rows.len().min(ROWS));
}

#[test]
fn long_tables_go_on_several_slides_or_are_cut() {
    let doc = plan();
    let c = calc(&doc);
    let mut k = Pack { name: "P".into(), items: vec![with("gantt", |i| i.src = "All".into())], ..Pack::default() };
    let n = c.grid(&crate::query::Query::default()).rows.len();
    assert_eq!(build(&c, &k).slides.len(), n.div_ceil(GANTT_ROWS));
    let rows: Vec<Vec<String>> = (0..30).map(|i| vec![i.to_string()]).collect();
    let t = table(&["N"], &[100], &[false], rows);
    let ps = pages(t.clone(), false);
    assert_eq!((ps.len(), ps[0].rows.len(), ps[2].rows.len()), (3, ROWS, 2));
    let one = pages(t, true);
    assert_eq!((one.len(), one[0].more), (1, 30 - ROWS));
    k.items[0].one = true;
    assert_eq!(build(&c, &k).slides.len(), 1);
}

#[test]
fn two_items_share_a_slide_and_registers_need_their_module() {
    let mut doc = plan();
    let k = Pack { name: "P".into(), items: vec![with("figures", |i| i.pair = false), with("phases", |i| i.pair = true), it("ev"), it("procurement")], ..Pack::default() };
    let deck = build(&calc(&doc), &k);
    assert_eq!(deck.slides.len(), 3, "phases and earned value on one slide, procurement on its own");
    assert_eq!(deck.slides[1].blocks.len(), 2);
    assert!(deck.slides[1].title.contains("Progress by phase") && deck.slides[1].title.contains("Earned value"));
    doc.apply(Op::Modules { on: vec![] }, F).unwrap();
    let deck = build(&calc(&doc), &k);
    assert_eq!(deck.slides.len(), 2);
    assert!(deck.notes[0].starts_with("Procurement status"));
}

#[test]
fn packs_are_saved_renamed_and_deleted_in_the_plan() {
    let mut doc = plan();
    let k = from_template("monthly", "Monthly");
    doc.apply(Op::Pack { old: None, pack: Some(k.clone()) }, F).unwrap();
    assert_eq!(doc.p.packs.len(), 1);
    assert_eq!(doc.p.packs[0].items.len(), templates()[0].items.len());
    // Saved under the same name: replaced.
    doc.apply(Op::Pack { old: None, pack: Some(Pack { look: "grey".into(), ..k.clone() }) }, F).unwrap();
    assert_eq!((doc.p.packs.len(), doc.p.packs[0].look.as_str()), (1, "grey"));
    doc.apply(Op::Pack { old: Some("Monthly".into()), pack: Some(Pack { name: "Month end".into(), ..k.clone() }) }, F).unwrap();
    assert_eq!(doc.p.packs[0].name, "Month end");
    assert!(doc.apply(Op::Pack { old: None, pack: Some(Pack { name: " ".into(), ..k.clone() }) }, F).is_err());
    assert!(doc.apply(Op::Pack { old: None, pack: Some(Pack { items: vec![it("nothing")], ..k.clone() }) }, F).is_err());
    // It goes to the file and back.
    let back: Project = serde_json::from_str(&serde_json::to_string(&doc.p).unwrap()).unwrap();
    assert_eq!(back.packs, doc.p.packs);
    doc.apply(Op::Pack { old: Some("month end".into()), pack: None }, F).unwrap();
    assert!(doc.p.packs.is_empty());
    doc.undo();
    assert_eq!(doc.p.packs.len(), 1);
}

#[test]
fn words_of_the_window_replace_labels_not_the_plans_text() {
    let doc = plan();
    let c = calc(&doc);
    let mut deck = build(&c, &Pack { name: "P".into(), items: vec![it("figures"), it("milestones")], ..Pack::default() });
    let task = match &deck.slides[1].blocks[0] { Block::Table(t) => t.rows[0][1].clone(), _ => panic!() };
    let words: HashMap<String, String> = [("Key figures", "关键数据"), ("Milestone", "里程碑"), ("Forecast finish", "预测完成"), (task.as_str(), "X")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    deck.translate(&words);
    assert_eq!(deck.slides[0].title, "关键数据");
    let Block::Table(t) = &deck.slides[1].blocks[0] else { panic!() };
    assert_eq!((t.head[1].as_str(), t.rows[0][1].as_str()), ("里程碑", task.as_str()));
}

#[test]
fn pictures_are_svg_with_a_png_of_the_same_shapes() {
    let doc = plan();
    let c = calc(&doc);
    let s = packsvg::wbs(&crate::wbsmap::map(&c, &crate::wbsmap::MapOpts { depth: Some(2), ..Default::default() }), "blue");
    let svg = s.svg();
    well_formed("wbs.svg", svg.as_bytes());
    assert!(svg.contains(&crate::io::pptx::esc(&doc.p.name)));
    let png = s.png(800.0);
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
    assert_eq!(w, 800.min((s.w * 2.0).ceil() as u32).max((800.0f64).min(s.w * 2.0).ceil() as u32));
    // Text that XML cannot hold is left out.
    assert_eq!(crate::io::pptx::esc("a<b>&\u{1}c"), "a&lt;b&gt;&amp;c");
}
