//! Company styles, placeholders and saved templates (made-up "Example Co." templates from pack/fixtures.rs).
use super::fixtures;
use super::tests::{calc, check_package, check_pptx, parts, plan};
use super::*;
use crate::doc::Op;

const F: &str = "%Y-%m-%d";
fn b64(b: &[u8]) -> String { crate::io::sheetbook::base64(b) }
fn text(ps: &[(String, Vec<u8>)], name: &str) -> String { String::from_utf8_lossy(&ps.iter().find(|p| p.0 == name).unwrap_or_else(|| panic!("{name} missing")).1).into_owned() }

/// A pack saved in the plan with both company styles.
fn styled_pack(doc: &mut crate::doc::Doc, potx: bool) -> Pack {
    let mut k = from_template("monthly", "Example");
    k.items.insert(2, Item { kind: "heading".into(), text: "Progress".into(), ..Item::default() });
    doc.apply(Op::Pack { old: None, pack: Some(k) }, F).unwrap();
    doc.apply(Op::PackStyle { pack: "Example".into(), kind: "pptx".into(), file: if potx { "Example Co.potx" } else { "Example Co.pptx" }.into(), data: b64(&fixtures::pptx(potx)) }, F).unwrap();
    doc.apply(Op::PackStyle { pack: "Example".into(), kind: "docx".into(), file: "C:\\Templates\\Example Co.dotx".into(), data: b64(&fixtures::docx(potx)) }, F).unwrap();
    doc.p.packs[0].clone()
}

#[test]
fn a_company_presentation_gives_the_master_layouts_theme_and_artwork() {
    let mut doc = plan();
    for potx in [false, true] {
        let k = styled_pack(&mut doc, potx);
        assert_eq!(k.styles.iter().map(|s| (s.kind.as_str(), s.file.as_str())).collect::<Vec<_>>(), [("pptx", if potx { "Example Co.potx" } else { "Example Co.pptx" }), ("docx", "Example Co.dotx")]);
        let c = calc(&doc);
        // The window's copy has no bytes: the plan's are used.
        let window = Pack { styles: k.styles.iter().map(|s| StyleFile { data: String::new(), ..s.clone() }).collect(), ..k.clone() };
        let deck = build(&c, &window);
        let u = &deck.uses[0];
        assert_eq!(u.used, ["slide master", "3 layouts", "theme fonts", "theme colours", "logo and artwork"], "{u:?}");
        assert!(u.missing.is_empty());
        assert_eq!(deck.own.map(|l| l.accent), Some("7A1F5C"));
        let b = crate::io::pptx::write(&deck).unwrap();
        assert_eq!(check_pptx(&b), deck.slides.len());
        let ps = parts(&b);
        assert!(!ps.iter().any(|p| String::from_utf8_lossy(&p.1).contains("TEMPLATE SLIDE TEXT")), "the template's own slide is left out");
        assert!(ps.iter().any(|p| p.0 == "ppt/media/logo.PNG"), "the master's logo is kept");
        let pres = text(&ps, "ppt/presentation.xml");
        assert!(pres.contains(r#"cx="9144000" cy="6858000""#) && !pres.contains("custShowLst") && pres.matches("<p:sldId ").count() == deck.slides.len());
        let types = text(&ps, "[Content_Types].xml");
        assert!(types.contains("presentationml.presentation.main+xml") && !types.contains("template.main") && types.matches("/ppt/slides/slide1.xml").count() == 1);
        // The master's own text gets the project's name and status date.
        let master = text(&ps, "ppt/slideMasters/slideMaster1.xml");
        assert!(master.contains(&format!("Example Co. · {}", crate::io::pptx::esc(&doc.p.name))) && master.contains(&deck.status), "{master}");
        // Slides sit on the company's layouts, titles in their placeholders; charts in its colours.
        let rels = |n: usize| text(&ps, &format!("ppt/slides/_rels/slide{n}.xml.rels"));
        assert!(rels(1).contains("../slideLayouts/slideLayout1.xml") && rels(2).contains("../slideLayouts/slideLayout2.xml"));
        let head = deck.slides.iter().position(|s| s.kind == "heading").unwrap() + 1;
        assert!(rels(head).contains("slideLayout3.xml"));
        let s2 = text(&ps, "ppt/slides/slide2.xml");
        assert!(s2.contains(r#"<p:ph type="title"/>"#) && s2.contains(r#"<p:ph type="sldNum" idx="12"/>"#) && !s2.contains("Footer"));
        let s1 = text(&ps, "ppt/slides/slide1.xml");
        assert!(s1.contains(r#"<p:ph type="ctrTitle"/>"#) && s1.contains(r#"<p:ph type="subTitle" idx="1"/>"#));
        assert!(ps.iter().any(|p| p.0.starts_with("ppt/charts/chartdp") && String::from_utf8_lossy(&p.1).contains("7A1F5C")));
        if let Ok(dir) = std::env::var("PACK_OUT") { std::fs::write(format!("{dir}/company{}.pptx", if potx { "-potx" } else { "" }), &b).unwrap() }
        doc.apply(Op::Pack { old: Some("Example".into()), pack: None }, F).unwrap();
    }
}

#[test]
fn a_company_document_gives_its_styles_page_header_and_title_page() {
    let mut doc = plan();
    let k = styled_pack(&mut doc, true);
    let c = calc(&doc);
    let deck = build(&c, &k);
    let u = deck.uses.iter().find(|u| u.kind == "docx").unwrap();
    assert_eq!(u.used, ["styles (headings, text, title)", "table style example table", "theme fonts", "theme colours", "page size and margins", "header and footer", "title page"], "{u:?}");
    let b = crate::io::docx::write(&deck).unwrap();
    let ps = check_docx_company(&b);
    let body = text(&ps, "word/document.xml");
    // The template's title page with its placeholders filled; our headings in its styles (its own ids).
    assert!(body.contains("Example Co. report") && body.contains(&crate::io::pptx::esc(&doc.p.name)) && !body.contains("{Pro"));
    assert!(body.contains(r#"<w:pStyle w:val="Kop2"/>"#) && !body.contains(r#"<w:pStyle w:val="Heading2"/>"#) && body.contains(r#"<w:pStyle w:val="DpTableText"/>"#));
    assert!(body.contains(r#"<w:tblStyle w:val="ExampleTable"/>"#) && body.contains(r#"<w:pgSz w:w="12240" w:h="15840"/>"#) && body.contains(r#"r:id="rId3""#));
    assert!(body.contains("xmlns:w14=") && body.contains(r#"mc:Ignorable="w14""#));
    let styles = text(&ps, "word/styles.xml");
    assert!(styles.contains(r#"w:styleId="DpTableText""#) && styles.contains(r#"w:styleId="Kop2""#) && !styles.contains(r#"w:styleId="DpHeading2""#));
    assert!(text(&ps, "word/settings.xml").contains("<w:updateFields"));
    let hdr = text(&ps, "word/header1.xml");
    assert!(hdr.contains(&crate::io::pptx::esc(&doc.p.company)) && hdr.contains(&crate::io::pptx::esc(&doc.p.name)) && !hdr.contains("{Comp"), "{hdr}");
    assert!(ps.iter().any(|p| p.0 == "word/dpnumbering.xml") && !ps.iter().any(|p| p.0.contains("footer") && p.0 != "word/footer1.xml"), "the template's footer, our numbering");
    let types = text(&ps, "[Content_Types].xml");
    assert!(types.contains("document.main+xml") && !types.contains("template.main"));
    if let Ok(dir) = std::env::var("PACK_OUT") { std::fs::write(format!("{dir}/company.docx"), &b).unwrap() }
    // A document Datum Plan wrote with a company style can be the company style in turn (its own "dp" parts kept apart).
    let again = Pack { styles: vec![StyleFile { kind: "docx".into(), file: "again.docx".into(), data: b64(&b) }, StyleFile { kind: "pptx".into(), file: "again.pptx".into(), data: b64(&crate::io::pptx::write(&deck).unwrap()) }], ..from_template("weekly", "W") };
    let d2 = build(&c, &again);
    assert_eq!(d2.uses.len(), 2, "{:?}", d2.notes);
    check_docx_company(&crate::io::docx::write(&d2).unwrap());
    check_pptx(&crate::io::pptx::write(&d2).unwrap());
}

/// A document checked as `check_docx`, less the parts a company template names its own way.
fn check_docx_company(b: &[u8]) -> Vec<(String, Vec<u8>)> {
    let ps = parts(b);
    let mut names: Vec<&str> = ps.iter().map(|p| p.0.as_str()).collect();
    names.sort();
    assert!(names.contains(&"word/numbering.xml") || names.contains(&"word/dpnumbering.xml"));
    check_package(b, &["word/document.xml", "word/_rels/document.xml.rels", "word/styles.xml", "word/settings.xml"], "word/")
}

#[test]
fn damaged_or_wrong_style_files_are_refused_with_a_message() {
    let mut doc = plan();
    doc.apply(Op::Pack { old: None, pack: Some(from_template("weekly", "W")) }, F).unwrap();
    let set = |doc: &mut crate::doc::Doc, kind: &str, b: &[u8]| doc.apply(Op::PackStyle { pack: "W".into(), kind: kind.into(), file: "x".into(), data: b64(b) }, F);
    assert!(set(&mut doc, "pptx", b"not a zip").unwrap_err().contains("damaged"));
    assert!(set(&mut doc, "pptx", &fixtures::docx(false)).is_err(), "a document is not a presentation");
    assert!(set(&mut doc, "docx", &fixtures::pptx(false)).is_err());
    let good = fixtures::pptx(false);
    assert!(set(&mut doc, "pptx", &good[..good.len() / 2]).is_err());
    assert!(set(&mut doc, "xlsx", &good).is_err());
    assert!(doc.p.packs[0].styles.is_empty());
    // Every byte flip of a good template: refused or used, never a panic; the deck still writes.
    let c = calc(&doc);
    for (n, good) in [fixtures::pptx(true), fixtures::docx(false)].iter().enumerate() {
        let mut r = 7u64;
        for _ in 0..60 {
            let mut b = good.clone();
            for _ in 0..4 { r ^= r << 13; r ^= r >> 7; r ^= r << 17; let i = (r % b.len() as u64) as usize; b[i] = (r >> 8) as u8 }
            let kind = if n == 0 { "pptx" } else { "docx" };
            let _ = style::inspect(kind, "x", &b);
            let k = Pack { styles: vec![StyleFile { kind: kind.into(), file: "x".into(), data: b64(&b) }], ..from_template("executive", "E") };
            let d = build(&c, &k);
            assert!(crate::io::pptx::write(&d).is_ok() && crate::io::docx::write(&d).is_ok());
        }
    }
    // A plain unstyled template still makes a file when its parts are odd: a master with no layouts.
    let odd = fixtures::zip(&[("[Content_Types].xml", b"<Types/>".to_vec()), ("_rels/.rels", b"<Relationships/>".to_vec())]);
    assert!(style::inspect("pptx", "odd.pptx", &odd).is_err());
}

#[test]
fn placeholders_are_filled_from_the_engine_and_items_put_in_place() {
    let doc = plan();
    let c = calc(&doc);
    let k = Pack { name: "P".into(), title: "{Project} · {Period}".into(), items: vec![
        Item { kind: "heading".into(), title: "{Code} status at {status date}".into(), ..Item::default() },
        Item { kind: "text".into(), text: "SPI {SPI}, CPI {CPI}, {% complete} done, finish {Finish} ({Variance}).\n{S-Curve}\nRisk: P80 {P80}. {Nothing here}".into(), ..Item::default() },
        Item { kind: "text".into(), text: "{Milestones}".into(), ..Item::default() },
    ], ..Pack::default() };
    let d = build(&c, &k);
    let sm = c.summary();
    assert!(d.subtitle.starts_with(&format!("{} · ", doc.p.name)) && !d.subtitle.contains('{'), "{}", d.subtitle);
    assert_eq!(d.slides[0].title, format!("{} status at {}", doc.p.code, d.status));
    let blocks = &d.slides[1].blocks;
    assert_eq!(blocks.len(), 3, "text, the S-curve in its place, text");
    let (Block::Text { paras: a }, Block::Chart(_), Block::Text { paras: b }) = (&blocks[0], &blocks[1], &blocks[2]) else { panic!("{blocks:?}") };
    let spi = sm.spi.map_or("—".into(), |v| format!("{v:.2}"));
    assert!(a[0].starts_with(&format!("SPI {spi}, ")) && a[0].contains(&sm.finish), "{}", a[0]);
    assert!(b[0].starts_with("Risk: P80 ") && !b[0].contains("{P80}") && b[0].ends_with("{Nothing here}"));
    assert!(matches!(d.slides[2].blocks.as_slice(), [Block::Table(_)]));
    assert_eq!(d.unknown, ["Nothing here"]);
    assert_eq!(ph::field_of("status DATE"), Some("Status date"));
    assert_eq!((ph::kind_of("Look-ahead"), ph::kind_of("S-Curve"), ph::kind_of("Text")), (Some("lookahead"), Some("scurve"), None));
}

#[test]
fn a_pack_saved_as_a_template_starts_a_pack_in_any_plan() {
    let mut doc = plan();
    let mut k = styled_pack(&mut doc, false);
    k.items.push(Item { kind: "dashboard".into(), src: "Client".into(), ..Item::default() });
    k.items.push(Item { kind: "gantt".into(), src: "Critical".into(), from: chrono::NaiveDate::from_ymd_opt(2026, 11, 1), ..Item::default() });
    k.narr.push(Narr { key: "summary".into(), period: chrono::NaiveDate::from_ymd_opt(2026, 12, 31), text: "Private words".into(), draft: false });
    k.logos = vec![1];
    let b = tpl::write("Example Co. monthly", "Our monthly report", &k).unwrap();
    let t = tpl::read(std::io::Cursor::new(&b), false).unwrap();
    assert_eq!((t.name.as_str(), t.about.as_str(), t.pack.items.len()), ("Example Co. monthly", "Our monthly report", k.items.len()));
    assert!(t.pack.narr.is_empty() && t.pack.logos.is_empty() && t.pack.styles.iter().all(|s| s.data.is_empty()) && t.pack.styles.len() == 2);
    let dash = t.pack.items.iter().find(|i| i.kind == "dashboard").unwrap();
    let gantt = t.pack.items.iter().rev().find(|i| i.kind == "gantt").unwrap();
    assert!(dash.src.is_empty() && gantt.src == "Critical" && gantt.from.is_none());
    assert!(t.pack.items.iter().any(|i| i.kind == "narrative" && i.key == "summary" && !i.text.is_empty()), "boxes keep their place and hint");
    assert!(!String::from_utf8_lossy(&b).contains("Private words"));
    // With the style files: a new pack in another plan keeps them.
    let t = tpl::read(std::io::Cursor::new(&b), true).unwrap();
    let mut other = crate::doc::Doc::new(crate::templates::build(&crate::templates::TEMPLATES[1], chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()));
    other.apply(Op::Pack { old: None, pack: Some(tpl::pack_of(&t, "Monthly")) }, F).unwrap();
    assert_eq!(other.p.packs[0].styles, k.styles);
    // The window saves the pack again without the bytes: they stay; it removes one: gone.
    let mut w = other.p.packs[0].clone();
    w.styles.iter_mut().for_each(|s| s.data.clear());
    other.apply(Op::Pack { old: Some("Monthly".into()), pack: Some(w.clone()) }, F).unwrap();
    assert_eq!(other.p.packs[0].styles, k.styles);
    w.styles.remove(1);
    other.apply(Op::Pack { old: Some("Monthly".into()), pack: Some(w) }, F).unwrap();
    assert_eq!(other.p.packs[0].styles.len(), 1);
    assert_eq!(tpl::file_name(" a/b:c? "), "a-b-c-.dpack");
    assert!(tpl::read(std::io::Cursor::new(b"junk".to_vec()), true).is_err());
}
