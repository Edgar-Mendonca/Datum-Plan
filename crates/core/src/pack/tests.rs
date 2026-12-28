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

pub(crate) fn calc(doc: &Doc) -> Calc<'_> { Calc::new(&doc.p, F, d(12, 4)) }

/// Every part of a .pptx: (name, bytes).
pub(crate) fn parts(b: &[u8]) -> Vec<(String, Vec<u8>)> {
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
    let ps = check_package(b, &["ppt/presentation.xml", "ppt/_rels/presentation.xml.rels", "ppt/slideMasters/slideMaster1.xml", "ppt/slideLayouts/slideLayout1.xml", "ppt/theme/theme1.xml"], "ppt/");
    ps.iter().filter(|p| p.0.starts_with("ppt/slides/slide")).count()
}

/// Checks a document the same way; gives its parts.
pub(crate) fn check_docx(b: &[u8]) -> Vec<(String, Vec<u8>)> {
    check_package(b, &["word/document.xml", "word/_rels/document.xml.rels", "word/styles.xml", "word/settings.xml", "word/numbering.xml", "word/footer1.xml"], "word/")
}

pub(crate) fn check_package(b: &[u8], own: &[&str], dir: &str) -> Vec<(String, Vec<u8>)> {
    let ps = parts(b);
    let names: std::collections::HashSet<&str> = ps.iter().map(|p| p.0.as_str()).collect();
    for need in ["[Content_Types].xml", "_rels/.rels", "docProps/core.xml", "docProps/app.xml"].iter().chain(own) {
        assert!(names.contains(need), "{need} missing");
    }
    let types = String::from_utf8(ps.iter().find(|p| p.0 == "[Content_Types].xml").unwrap().1.clone()).unwrap();
    for (name, data) in &ps {
        if name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".svg") { well_formed(name, data) }
        let ext = name.rsplit('.').next().unwrap().to_ascii_lowercase();
        assert!(types.contains(&format!("PartName=\"/{name}\"")) || types.to_ascii_lowercase().contains(&format!("extension=\"{ext}\"")), "{name} has no content type");
        if name.ends_with(".xml") && name.starts_with(dir) && !name.contains("_rels") && name != "ppt/presProps.xml" && name != "ppt/viewProps.xml" && name != "ppt/tableStyles.xml" && !name.starts_with("ppt/theme") && !name.contains("/charts/") {
            assert!(types.contains(&format!("PartName=\"/{name}\"")), "{name} needs its own content type");
        }
        if name.ends_with(".rels") {
            let text = String::from_utf8(data.clone()).unwrap();
            let base = name.replace("_rels/", "").trim_end_matches(".rels").to_string();
            let dir = base.rsplit_once('/').map_or("", |x| x.0);
            for rel in text.split("<Relationship ").skip(1).filter(|r| !r.contains("TargetMode=\"External\"")) {
                let t = rel.split("Target=\"").nth(1).map(|x| &x[..x.find('"').unwrap()]).unwrap();
                let mut path: Vec<&str> = if dir.is_empty() || t.starts_with('/') { vec![] } else { dir.split('/').collect() };
                for seg in t.trim_start_matches('/').split('/') { if seg == ".." { path.pop(); } else { path.push(seg) } }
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
    ps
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

/// The text of the document's paragraphs of a style.
fn styled(doc: &str, style: &str) -> Vec<String> {
    doc.split("<w:p>").filter(|p| p.contains(&format!(r#"<w:pStyle w:val="{style}"/>"#))).map(|p| p.split("<w:t xml:space=\"preserve\">").skip(1).map(|x| &x[..x.find("</w:t>").unwrap()]).collect()).collect()
}

#[test]
fn every_template_builds_a_valid_document_in_every_look() {
    let doc = plan();
    let c = calc(&doc);
    let out = std::env::var("PACK_OUT").ok();
    for t in templates() {
        for lk in LOOKS.iter() {
            let mut k = from_template(t.key, t.name);
            k.look = lk.key.into();
            let deck = build(&c, &k);
            let b = crate::io::docx::write(&deck).unwrap();
            let ps = check_docx(&b);
            let body = String::from_utf8(ps.iter().find(|p| p.0 == "word/document.xml").unwrap().1.clone()).unwrap();
            // One heading per item (pages of one item joined), listed in the contents field.
            let items: std::collections::BTreeSet<usize> = deck.slides.iter().filter(|s| s.kind != "title").map(|s| s.item).collect();
            let heads = styled(&body, "Heading1");
            assert_eq!(heads.len(), items.len(), "{}: {heads:?}", t.key);
            assert_eq!(styled(&body, "TOC1"), heads, "the contents list the headings");
            assert!(body.contains(r#"TOC \o "1-2""#) && body.contains(r#"w:fldCharType="end""#));
            assert_eq!(styled(&body, "Title")[0], doc.p.name);
            let charts = deck.slides.iter().flat_map(|s| &s.blocks).filter(|b| matches!(b, Block::Chart(_))).count();
            assert_eq!(ps.iter().filter(|p| p.0.starts_with("word/charts/chart")).count(), charts, "{}: a native chart per chart block", t.key);
            assert!(String::from_utf8_lossy(&ps.iter().find(|p| p.0 == "word/footer1.xml").unwrap().1).contains(" PAGE "));
            let st = String::from_utf8_lossy(&ps.iter().find(|p| p.0 == "word/styles.xml").unwrap().1).to_string();
            assert!(st.contains(r#"<w:name w:val="heading 1"/>"#) && st.contains(&lk.font.to_string()) && st.contains(lk.accent));
            if let Some(dir) = &out { std::fs::write(format!("{dir}/{}-{}.docx", t.key, lk.key), &b).unwrap() }
        }
    }
}

#[test]
fn every_kind_writes_a_document_with_long_tables_in_one_piece() {
    let doc = plan();
    let c = calc(&doc);
    let mut k = from_template("", "All");
    k.items = CATALOGUE.iter().map(|x| Item { kind: x.key.into(), text: "Text".into(), ..Item::default() }).collect();
    k.items.iter_mut().find(|i| i.kind == "report").unwrap().src = "Weekly".into();
    k.items.iter_mut().find(|i| i.kind == "sheet").unwrap().src = "Plan!A1:D6".into();
    k.items.push(with("heading", |i| i.text = "Annex".into()));
    k.items.push(with("lookahead", |i| { i.level = 12; i.show = "table".into() }));
    let deck = build(&c, &k);
    let pages = deck.slides.iter().filter(|s| s.item == k.items.len() - 1).count();
    let b = crate::io::docx::write(&deck).unwrap();
    let ps = check_docx(&b);
    let body = String::from_utf8(ps.iter().find(|p| p.0 == "word/document.xml").unwrap().1.clone()).unwrap();
    // The look-ahead's slides are one table in the document, its heading row repeated on each page.
    let rows: usize = deck.slides.iter().filter(|s| s.item == k.items.len() - 1).map(|s| match &s.blocks[0] { Block::Table(t) => t.rows.len(), _ => 0 }).sum();
    assert!(pages > 1 && rows > ROWS, "{pages} pages, {rows} rows");
    let after = &body[body.rfind(">Look-ahead<").unwrap()..];
    let tbl = &after[..after.find("</w:tbl>").unwrap()];
    assert_eq!(tbl.matches("<w:tr>").count(), rows + 1);
    assert!(tbl.contains("<w:tblHeader/>"));
    // Headings: the section heading is Heading 1 and the items under it Heading 2.
    assert!(styled(&body, "Heading1").contains(&"Annex".to_string()) && styled(&body, "TOC2").iter().any(|x| x == "Look-ahead"));
    // Pictures are an SVG over a PNG, on landscape pages.
    assert!(ps.iter().any(|p| p.0.ends_with(".svg")) && ps.iter().any(|p| p.0.ends_with(".png") && p.1.starts_with(b"\x89PNG")));
    assert!(body.contains("svgBlip") && body.contains(r#"w:orient="landscape""#) && body.contains("<w:titlePg/>"));
    // Logos on the title page and in the header.
    assert!(ps.iter().any(|p| p.0 == "word/header1.xml") && body.contains(r#"descr="Logo""#));
    if let Ok(dir) = std::env::var("PACK_OUT") { std::fs::write(format!("{dir}/all-kinds.docx"), &b).unwrap() }
}

#[test]
fn narrative_boxes_keep_their_text_per_period() {
    let mut doc = plan();
    let mut k = from_template("monthly", "Monthly");
    k.items.push(it("narrative"));
    k.items.push(it("narrative"));
    doc.apply(Op::Pack { old: None, pack: Some(k.clone()) }, F).unwrap();
    let saved = doc.p.packs[0].clone();
    let keys: Vec<&str> = saved.items.iter().filter(|i| i.kind == "narrative").map(|i| i.key.as_str()).collect();
    assert_eq!(keys, ["summary", "progress", "lookahead", "risks", "actions", "n1", "n2"], "boxes get keys, unique in the pack");
    let c = calc(&doc);
    let n = saved.items.iter().position(|i| i.key == "summary").unwrap();
    let per = narr::period(&c, &saved.items[n]);
    assert_eq!(per, crate::period::next_end(&doc.p, d(12, 3), "week"), "the period holding the status date");
    // Written: one Undo step; the deck carries it into both files.
    doc.apply(Op::Narrative { pack: "monthly".into(), key: "summary".into(), period: per, text: "On plan this week.\n- Foundations complete\n- Steel ordered".into(), draft: false }, F).unwrap();
    assert_eq!(doc.history_names(1).0.first().map(String::as_str), Some("Write report text"));
    let deck = build(&calc(&doc), &doc.p.packs[0]);
    let s = deck.slides.iter().find(|s| s.item == n).unwrap();
    assert_eq!((s.kind.as_str(), s.title.as_str()), ("narrative", "Executive summary"));
    let Block::Text { paras } = &s.blocks[0] else { panic!() };
    assert_eq!(paras.len(), 3);
    assert!(deck.boxes.iter().any(|b| b.key == "summary" && b.period == Some(per) && !b.draft));
    assert!(deck.notes.iter().any(|x| x.starts_with("Progress commentary: nothing written")), "{:?}", deck.notes);
    let b = crate::io::docx::write(&deck).unwrap();
    let body = String::from_utf8(check_docx(&b).into_iter().find(|p| p.0 == "word/document.xml").unwrap().1).unwrap();
    assert_eq!(styled(&body, "ListBullet"), ["Foundations complete", "Steel ordered"]);
    assert!(String::from_utf8_lossy(&parts(&crate::io::pptx::write(&deck).unwrap()).into_iter().find(|p| String::from_utf8_lossy(&p.1).contains("On plan this week.")).map(|p| p.1).unwrap_or_default()).contains("buChar"));
    // A pack saved from the window (an older copy of the text) leaves the text as the plan has it.
    doc.apply(Op::Pack { old: Some("Monthly".into()), pack: Some(Pack { look: "grey".into(), ..k.clone() }) }, F).unwrap();
    assert_eq!(doc.p.packs[0].narr.len(), 1);
    // A deck built from an unsaved copy of the pack still shows the plan's text.
    assert!(build(&calc(&doc), &k).boxes.iter().any(|b| b.key == "summary") && matches!(&build(&calc(&doc), &k).slides.iter().find(|s| s.item == n).unwrap().blocks[0], Block::Text { paras } if paras.len() == 3));
    // The next period starts empty and can copy the last one; last period's text stays.
    doc.apply(Op::ProjectSet { field: "status".into(), value: serde_json::json!("2026-12-11") }, F).unwrap();
    let c = calc(&doc);
    let per2 = narr::period(&c, &doc.p.packs[0].items[n]);
    assert!(per2 > per);
    let deck = build(&c, &doc.p.packs[0]);
    let bx = deck.boxes.iter().find(|b| b.key == "summary").unwrap();
    assert_eq!((bx.period, bx.prev), (Some(per2), Some(per)));
    assert!(matches!(&deck.slides.iter().find(|s| s.item == n).unwrap().blocks[0], Block::Text { paras } if paras.is_empty()));
    // Empty text clears; an unknown box or pack is refused; a removed box takes its text with it.
    doc.apply(Op::Narrative { pack: "Monthly".into(), key: "n1".into(), period: per2, text: "x".into(), draft: true }, F).unwrap();
    assert_eq!(doc.history_names(1).0.first().map(String::as_str), Some("Draft report text"));
    doc.apply(Op::Narrative { pack: "Monthly".into(), key: "n1".into(), period: per2, text: "  ".into(), draft: false }, F).unwrap();
    assert_eq!(doc.p.packs[0].narr.len(), 1);
    assert!(doc.apply(Op::Narrative { pack: "Monthly".into(), key: "zz".into(), period: per2, text: "x".into(), draft: false }, F).is_err());
    assert!(doc.apply(Op::Narrative { pack: "Other".into(), key: "n1".into(), period: per2, text: "x".into(), draft: false }, F).is_err());
    let mut fewer = doc.p.packs[0].clone();
    fewer.items.retain(|i| i.key != "summary");
    doc.apply(Op::Pack { old: Some("Monthly".into()), pack: Some(fewer) }, F).unwrap();
    assert!(doc.p.packs[0].narr.is_empty());
    doc.undo();
    assert_eq!(doc.p.packs[0].narr.len(), 1);
    // A pack saved by 0.14.4 (no keys, no text) still opens.
    let old: Pack = serde_json::from_str(r#"{"name":"Old","look":"blue","out":["pptx"],"items":[{"kind":"title"},{"kind":"text","text":"Hi"}]}"#).unwrap();
    assert!(old.narr.is_empty() && old.items[1].key.is_empty());
    doc.apply(Op::Pack { old: None, pack: Some(Pack { out: vec!["docx".into(), "pptx".into(), "docx".into(), "pdf".into()], ..old }) }, F).unwrap();
    assert_eq!(doc.p.packs[1].out, ["pptx", "docx"]);
}

#[test]
fn an_assistant_drafts_a_box_through_the_ai_link() {
    let mut doc = plan();
    doc.apply(Op::Pack { old: None, pack: Some(from_template("monthly", "Monthly")) }, F).unwrap();
    let run = |doc: &mut Doc, name: &str, a: serde_json::Value| crate::assist::call(doc, F, d(12, 4), name, &a);
    let all = run(&mut doc, "narrative_context", serde_json::json!({})).unwrap();
    assert_eq!(all["boxes"].as_array().unwrap().len(), 5);
    assert_eq!(all["boxes"][0]["written"], false);
    let cx = run(&mut doc, "narrative_context", serde_json::json!({ "pack": "monthly", "box": "Executive summary" })).unwrap();
    assert_eq!(cx["box"]["key"], "summary");
    let c = calc(&doc);
    assert_eq!(cx["key_figures"][0]["value"], c.summary().finish);
    assert_eq!(cx["period"]["end"], narr::period(&c, &doc.p.packs[0].items[2]).to_string());
    assert!(cx["milestones"].as_array().is_some() && cx["change_record"]["finish_now"].is_string() && cx["how_to_write"].as_str().unwrap().contains("draft_narrative"));
    assert!(run(&mut doc, "narrative_context", serde_json::json!({ "pack": "monthly", "box": "nope" })).is_err());
    let r = run(&mut doc, "draft_narrative", serde_json::json!({ "pack": "Monthly", "box": "summary", "text": "Progress is two points behind plan." })).unwrap();
    assert_eq!(r["draft"], true);
    assert!(doc.p.packs[0].narr[0].draft && doc.history_names(1).0.first().map(String::as_str) == Some("Draft report text"));
    assert!(crate::assist::changes("draft_narrative") && !crate::assist::changes("narrative_context"));
    let deck = build(&calc(&doc), &doc.p.packs[0]);
    assert!(deck.boxes.iter().any(|b| b.key == "summary" && b.draft) && deck.notes.iter().any(|n| n.contains("draft")));
    // The user reviews it: the same text, no longer a draft.
    let per = doc.p.packs[0].narr[0].period.unwrap();
    doc.apply(Op::Narrative { pack: "Monthly".into(), key: "summary".into(), period: per, text: "Progress is two points behind plan.".into(), draft: false }, F).unwrap();
    assert!(!doc.p.packs[0].narr[0].draft);
    // Without the link: a request with the facts as text; with it, a short one naming the tools.
    let c = calc(&doc);
    let k = &doc.p.packs[0];
    let n = k.items.iter().position(|i| i.key == "progress").unwrap();
    let long = narr::request(&c, k, n, false);
    assert!(long.contains("Progress commentary") && long.contains(&c.summary().finish) && long.contains("Milestones") && !long.contains("draft_narrative"));
    assert!(narr::request(&c, k, n, true).contains("narrative_context"));
    assert!(crate::assist::prompt("draft_narrative", &serde_json::json!({ "pack": "Monthly" })).unwrap().contains("narrative_context"));
}

#[test]
fn time_charts_draw_the_status_date_line_unless_turned_off() {
    let doc = plan();
    let c = calc(&doc);
    let mut k = from_template("monthly", "M");
    k.items = ["scurve", "ev", "perf", "mstrend", "cashflow", "manhours", "phases"].iter().map(|x| it(x)).collect();
    let deck = build(&c, &k);
    let charts: Vec<&Chart> = deck.slides.iter().flat_map(|s| &s.blocks).filter_map(|b| if let Block::Chart(ch) = b { Some(ch) } else { None }).collect();
    let label = format!("Status date {}", deck.status);
    let s = charts.iter().find(|ch| ch.title.starts_with("Cumulative")).unwrap();
    assert_eq!(s.status, label);
    assert!(s.mark.is_some_and(|m| m < s.cats.len()));
    assert!(charts.iter().any(|ch| ch.kind == "bar" && ch.status.is_empty()), "a chart of phases is not over time: no line");
    // In the files: one more series with a single point at the top of a fixed axis, an error bar down to its foot, labelled, out of the legend.
    let check = |x: &str| {
        let m = s.mark.unwrap();
        assert!(x.contains(&format!("<c:v>{label}</c:v>")) && x.contains(r#"<c:errBarType val="minus"/><c:errValType val="fixedVal"/>"#) && x.contains(&format!(r#"<c:dLbl><c:idx val="{m}"/>"#)), "{x}");
        assert!(x.contains(r#"<c:showSerName val="1"/>"#) && x.contains(&format!(r#"<c:legendEntry><c:idx val="{}"/><c:delete val="1"/></c:legendEntry>"#, s.series.len())) && x.contains("<c:max val="));
    };
    let one = Deck { slides: deck.slides.iter().filter(|x| x.kind == "scurve").cloned().collect(), ..deck.clone() };
    let pp = parts(&crate::io::pptx::write(&one).unwrap());
    let x = pp.iter().find(|p| p.0.starts_with("ppt/charts/chart")).map(|p| String::from_utf8_lossy(&p.1).into_owned()).unwrap();
    check(&x);
    let dp = check_docx(&crate::io::docx::write(&one).unwrap());
    check(&dp.iter().find(|p| p.0.starts_with("word/charts/chart")).map(|p| String::from_utf8_lossy(&p.1).into_owned()).unwrap());
    // Turned off on the item: no line, no extra series.
    k.items[0].no_status = true;
    let off = build(&c, &k);
    let ch = off.slides.iter().flat_map(|s| &s.blocks).find_map(|b| if let Block::Chart(ch) = b { Some(ch) } else { None }).unwrap();
    assert!(ch.status.is_empty());
    let x = crate::io::pptx::chart_xml(ch, look("blue"), None);
    assert!(!x.contains("errBars") && !x.contains("legendEntry") && !x.contains("<c:max "));
    // The window's words name the line too.
    let mut t = deck.clone();
    t.translate(&[("Status date".to_string(), "状态日期".to_string())].into_iter().collect());
    assert!(t.slides.iter().flat_map(|s| &s.blocks).any(|b| matches!(b, Block::Chart(ch) if ch.status.starts_with("状态日期 "))));
    for ch in charts.iter().filter(|ch| ch.kind == "line" || ch.kind == "combo") { assert!(!ch.status.is_empty() || ch.mark.is_none(), "{}", ch.title) }
}
