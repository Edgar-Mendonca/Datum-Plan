//! Document (.docx) writer for report packs: our own Office Open XML, zipped, from the same `Deck` as
//! the presentation. Slide titles become real Heading 1/2 paragraphs (a table of contents field lists
//! them; the reader updates its page numbers), tables are native tables (long ones in one piece, the
//! header row repeated on each page), charts are native charts with their data in an embedded
//! workbook, and the Gantt chart, WBS map and network are SVG pictures with a PNG beside them, on
//! landscape pages. A title page, page numbers in the footer and the pack's look (colours, font).
// Pictures and tables are placed by size, so the helpers take them as arguments.
#![allow(clippy::too_many_arguments)]
use super::pptx::{chart_xml, esc, img_size, svg_size, workbook, REL, XML};
use crate::pack::{look, Block, Chart, Deck, Figure, Look, Pic, Slide, Table};
use std::fmt::Write as _;
use std::io::Write as _;

/// Page size and margins (A4, twentieths of a point), and EMU per twip.
const PW: i64 = 11_906;
const PH: i64 = 16_838;
const MG: i64 = 1_134;
const EMU: i64 = 635;
const IN: f64 = 914_400.0;

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture""#;
const WML: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

/// The package being written: its parts, content types, the document's relationships and ids.
#[derive(Default)]
struct Pkg { parts: Vec<(String, Vec<u8>)>, types: Vec<(String, String)>, rels: Vec<(String, String)>, media: usize, charts: usize, id: u32 }

impl Pkg {
    fn add(&mut self, name: impl Into<String>, data: impl Into<Vec<u8>>) { self.parts.push((name.into(), data.into())) }
    fn rel(&mut self, kind: &str, target: String) -> String { self.rels.push((format!("{REL}/{kind}"), target)); format!("rId{}", self.rels.len()) }
    fn nid(&mut self) -> u32 { self.id += 1; self.id }
    fn media(&mut self, ext: &str, data: Vec<u8>) -> String { self.media += 1; let n = format!("image{}.{ext}", self.media); self.add(format!("word/media/{n}"), data); self.rel("image", format!("media/{n}")) }

    /// An inline picture `w` × `h` EMU: raster bytes, with an SVG over it when given.
    fn pic(&mut self, w: i64, h: i64, raster: (&str, Vec<u8>), svg: Option<Vec<u8>>, name: &str) -> String {
        let rid = self.media(raster.0, raster.1);
        let ext = svg.map(|v| { let r2 = self.media("svg", v); format!(r#"<a:extLst><a:ext uri="{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="{r2}"/></a:ext></a:extLst>"#) }).unwrap_or_default();
        let id = self.nid();
        format!(r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{id}" name="{n} {id}" descr="{n}"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{id}" name="{n} {id}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}">{ext}</a:blip><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#, n = esc(name))
    }

    /// A logo from a data URL (PNG, JPEG, GIF or SVG) fitted in `w` × `h` EMU; empty when unreadable.
    fn logo(&mut self, data: &str, w: i64, h: i64) -> String {
        let Some((head, b64)) = data.split_once(";base64,") else { return String::new() };
        let Some(b) = crate::io::table::unbase64(b64) else { return String::new() };
        let fit = |(pw, ph): (f64, f64)| { let k = (w as f64 / pw.max(1.0)).min(h as f64 / ph.max(1.0)); ((pw * k) as i64, (ph * k) as i64) };
        if head.contains("svg") {
            let Some(sz) = std::str::from_utf8(&b).ok().and_then(svg_size) else { return String::new() };
            let (cw, ch) = fit(sz);
            self.pic(cw, ch, ("png", crate::packsvg::png(1, 1, &[255, 255, 255])), Some(b), "Logo")
        } else if let Some(sz) = img_size(&b) {
            let ext = if head.contains("jpeg") || head.contains("jpg") { "jpeg" } else if head.contains("gif") { "gif" } else { "png" };
            let (cw, ch) = fit(sz);
            self.pic(cw, ch, (ext, b), None, "Logo")
        } else { String::new() }
    }

    fn chart(&mut self, ch: &Chart, l: &Look, w: i64, h: i64) -> Result<String, String> {
        self.charts += 1;
        let n = self.charts;
        self.add(format!("word/embeddings/Workbook{n}.xlsx"), workbook(ch)?);
        self.add(format!("word/charts/chart{n}.xml"), chart_xml(ch, l));
        self.add(format!("word/charts/_rels/chart{n}.xml.rels"), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/package" Target="../embeddings/Workbook{n}.xlsx"/></Relationships>"#));
        self.types.push((format!("/word/charts/chart{n}.xml"), "application/vnd.openxmlformats-officedocument.drawingml.chart+xml".into()));
        let rid = self.rel("chart", format!("charts/chart{n}.xml"));
        let id = self.nid();
        Ok(format!(r#"<w:p><w:pPr><w:pStyle w:val="Figure"/></w:pPr><w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{id}" name="Chart {id}"/><wp:cNvGraphicFramePr/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="{rid}"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#))
    }
}

/// A run of text: size in points (0: the style's), bold, italic, colour (empty: the style's).
fn run(t: &str, sz: f64, bold: bool, italic: bool, color: &str) -> String {
    let mut pr = String::new();
    if bold { pr += "<w:b/>" }
    if italic { pr += "<w:i/>" }
    if !color.is_empty() { let _ = write!(pr, r#"<w:color w:val="{color}"/>"#); }
    if sz > 0.0 { let _ = write!(pr, r#"<w:sz w:val="{0}"/><w:szCs w:val="{0}"/>"#, (sz * 2.0).round() as i64); }
    format!(r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#, if pr.is_empty() { String::new() } else { format!("<w:rPr>{pr}</w:rPr>") }, esc(t))
}
fn para(style: &str, extra: &str, runs: &str) -> String { format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{extra}</w:pPr>{runs}</w:p>"#) }
const BREAK: &str = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;

/// The line under a heading without the "2 / 3" of a slide that a document does not cut.
fn unpaged(s: &str) -> String {
    let page = |x: &str| x.split_once(" / ").is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit()));
    s.split(" · ").filter(|x| !page(x)).collect::<Vec<_>>().join(" · ")
}

/// The slides as a document reads them: the pages of one item joined (a long table in one piece).
fn joined(slides: &[Slide]) -> Vec<Slide> {
    let mut out: Vec<Slide> = vec![];
    for s in slides {
        if let Some(prev) = out.last_mut().filter(|p| p.item == s.item && p.kind == s.kind && !matches!(s.kind.as_str(), "title" | "heading")) {
            if let ([Block::Table(t)], Some(Block::Table(pt))) = (s.blocks.as_slice(), prev.blocks.last_mut()) {
                if pt.head == t.head { pt.rows.extend(t.rows.iter().cloned()); pt.marks.extend(t.marks.iter().cloned()); pt.more = t.more; continue }
            }
            prev.blocks.extend(s.blocks.iter().cloned());
            continue;
        }
        let mut s = s.clone();
        s.sub = unpaged(&s.sub);
        out.push(s);
    }
    out
}

/// The section properties: page size and orientation, header and footer, and the first page without them.
fn sect(land: bool, first: bool, hdr: &str, ftr: &str) -> String {
    let (w, h) = if land { (PH, PW) } else { (PW, PH) };
    format!(r#"<w:sectPr>{}<w:footerReference w:type="default" r:id="{ftr}"/><w:pgSz w:w="{w}" w:h="{h}"{}/><w:pgMar w:top="{MG}" w:right="{MG}" w:bottom="{MG}" w:left="{MG}" w:header="567" w:footer="567" w:gutter="0"/>{}</w:sectPr>"#,
        if hdr.is_empty() { String::new() } else { format!(r#"<w:headerReference w:type="default" r:id="{hdr}"/>"#) }, if land { r#" w:orient="landscape""# } else { "" }, if first { "<w:titlePg/>" } else { "" })
}

/// The text width of a page, in EMU.
fn text_w(land: bool) -> i64 { ((if land { PH } else { PW }) - 2 * MG) * EMU }

fn table(t: &Table, l: &Look, land: bool) -> String {
    let n = t.head.len().max(1);
    let tw: f64 = t.w.iter().take(n).map(|&v| v.max(1) as f64).sum::<f64>().max(1.0);
    let full = text_w(land) / EMU;
    let ws: Vec<i64> = (0..n).map(|j| (full as f64 * t.w.get(j).copied().unwrap_or(10).max(1) as f64 / tw) as i64).collect();
    let sz = if n > 7 || t.rows.len() > 40 { 8.0 } else { 9.0 };
    let mut o = format!(r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblBorders><w:bottom w:val="single" w:sz="4" w:space="0" w:color="{c}"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="{c}"/></w:tblBorders><w:tblCellMar><w:top w:w="30" w:type="dxa"/><w:left w:w="80" w:type="dxa"/><w:bottom w:w="30" w:type="dxa"/><w:right w:w="80" w:type="dxa"/></w:tblCellMar><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>"#, ws.iter().sum::<i64>(), c = l.line);
    for w in &ws { let _ = write!(o, r#"<w:gridCol w:w="{w}"/>"#); }
    o += "</w:tblGrid>";
    let cell = |o: &mut String, w: i64, text: &str, right: bool, bold: bool, color: &str, bg: &str, span: usize, italic: bool| {
        let _ = write!(o, r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/>{}<w:shd w:val="clear" w:color="auto" w:fill="{bg}"/><w:vAlign w:val="center"/></w:tcPr>{}</w:tc>"#,
            if span > 1 { format!(r#"<w:gridSpan w:val="{span}"/>"#) } else { String::new() }, para("TableText", if right { r#"<w:jc w:val="right"/>"# } else { "" }, &if text.is_empty() { String::new() } else { run(text, sz, bold, italic, color) }));
    };
    o += r#"<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>"#;
    for (j, hd) in t.head.iter().enumerate() { cell(&mut o, ws[j.min(n - 1)], hd, t.num.get(j).copied().unwrap_or(false), true, "FFFFFF", l.accent, 1, false) }
    o += "</w:tr>";
    for (i, r) in t.rows.iter().enumerate() {
        let mark = t.marks.get(i).map_or("", |m| m.as_str());
        let color = match mark { "crit" | "late" | "behind" => l.bad, "watch" => l.watch, _ => l.text };
        let bg = if mark == "sum" { l.band } else if i % 2 == 1 { "F7F9FB" } else { "FFFFFF" };
        o += r#"<w:tr><w:trPr><w:cantSplit/></w:trPr>"#;
        for (j, w) in ws.iter().enumerate() { cell(&mut o, *w, r.get(j).map_or("", |s| s.as_str()), t.num.get(j).copied().unwrap_or(false), mark == "sum", color, bg, 1, false) }
        o += "</w:tr>";
    }
    if t.more > 0 {
        o += "<w:tr>";
        cell(&mut o, ws.iter().sum(), &format!("… {} more rows", t.more), false, false, l.muted, "FFFFFF", n, true); // i18n
        o += "</w:tr>";
    }
    o + "</w:tbl>" + &para("Normal", r#"<w:spacing w:after="0"/>"#, "")
}

/// Key figures as a table of cards: three across, a bar in the figure's status colour on the left.
fn figures(f: &[Figure], l: &Look, land: bool) -> String {
    let per = if land { 6.min(f.len().max(1)) } else { 3.min(f.len().max(1)) };
    let full = text_w(land) / EMU;
    let cw = full / per as i64;
    let mut o = format!(r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblCellSpacing w:w="40" w:type="dxa"/><w:tblCellMar><w:top w:w="60" w:type="dxa"/><w:left w:w="140" w:type="dxa"/><w:bottom w:w="60" w:type="dxa"/><w:right w:w="100" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#, cw * per as i64);
    for _ in 0..per { let _ = write!(o, r#"<w:gridCol w:w="{cw}"/>"#); }
    o += "</w:tblGrid>";
    for row in f.chunks(per) {
        o += r#"<w:tr><w:trPr><w:cantSplit/></w:trPr>"#;
        for k in 0..per {
            let Some(x) = row.get(k) else { let _ = write!(o, r#"<w:tc><w:tcPr><w:tcW w:w="{cw}" w:type="dxa"/></w:tcPr><w:p/></w:tc>"#); continue };
            let st = match x.st.as_str() { "ok" => l.ok, "watch" => l.watch, "behind" => l.bad, _ => l.line };
            let vs = match x.value.chars().count() { 0..=8 => 18.0, 9..=12 => 14.0, _ => 12.0 };
            let _ = write!(o, r#"<w:tc><w:tcPr><w:tcW w:w="{cw}" w:type="dxa"/><w:tcBorders><w:left w:val="single" w:sz="36" w:space="0" w:color="{st}"/></w:tcBorders><w:shd w:val="clear" w:color="auto" w:fill="{}"/></w:tcPr>{}{}{}</w:tc>"#, l.band,
                para("TableText", "", &run(&x.label, 8.5, false, false, l.muted)), para("TableText", "", &run(&x.value, vs, true, false, l.dark)), para("TableText", "", &if x.note.is_empty() { String::new() } else { run(&x.note, 8.0, false, false, l.muted) }));
        }
        o += "</w:tr>";
    }
    o + "</w:tbl>" + &para("Normal", r#"<w:spacing w:after="0"/>"#, "")
}

/// Text paragraphs: a line starting with "- " or "• " is a bullet; blank lines only part paragraphs.
fn text(paras: &[String]) -> String {
    let mut o = String::new();
    for p in paras {
        let t = p.trim_end();
        if t.trim().is_empty() { continue }
        match t.strip_prefix("- ").or_else(|| t.strip_prefix("• ")) {
            Some(b) => o += &para("ListBullet", "", &run(b.trim(), 0.0, false, false, "")),
            None => o += &para("Normal", "", &run(t, 0.0, false, false, "")),
        }
    }
    if o.is_empty() { o = para("Normal", "", "") }
    o
}

fn picture(pk: &mut Pkg, p: &Pic, land: bool) -> String {
    let maxw = text_w(land) as f64;
    let maxh = if land { 5.3 * IN } else { 8.4 * IN };
    let k = (maxw / p.w.max(1.0)).min(maxh / p.h.max(1.0));
    let (w, h) = ((p.w * k) as i64, (p.h * k) as i64);
    let png = p.scene.png(2000.0);
    para("Figure", "", &pk.pic(w, h, ("png", png), Some(p.svg.clone().into_bytes()), "Picture"))
}

fn blocks(pk: &mut Pkg, bs: &[Block], l: &Look, land: bool) -> Result<String, String> {
    let mut o = String::new();
    for b in bs {
        o += &match b {
            Block::Figures { items } => figures(items, l, land),
            Block::Table(t) => table(t, l, land),
            Block::Chart(c) => { let w = text_w(land).min((6.6 * IN) as i64); pk.chart(c, l, w, (w as f64 * 0.52) as i64)? }
            Block::Picture(p) => picture(pk, p, land),
            Block::Text { paras } => text(paras),
        };
    }
    Ok(o)
}

/// The styles: the look's font and colours, real Heading 1 and 2 (outline levels for the contents).
fn styles(l: &Look) -> String {
    let f = esc(l.font);
    let st = |id: &str, name: &str, ppr: &str, rpr: &str, extra: &str| format!(r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/>{extra}<w:qFormat/><w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>"#);
    let c = |v: &str| format!(r#"<w:color w:val="{v}"/>"#);
    let sz = |pt: f64| format!(r#"<w:sz w:val="{0}"/><w:szCs w:val="{0}"/>"#, (pt * 2.0) as i64);
    let mut o = format!(r#"{XML}<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/>{}{}<w:lang w:val="en-GB"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#, sz(10.5), c(l.text));
    o += r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>"#;
    o += &st("Title", "Title", r#"<w:pBdr><w:left w:val="single" w:sz="48" w:space="12" w:color="ACC"/></w:pBdr><w:spacing w:before="2400" w:after="240"/><w:ind w:left="240"/>"#.replace("ACC", l.accent).as_str(), &format!("<w:b/>{}{}", c(l.dark), sz(30.0)), "");
    o += &st("Subtitle", "Subtitle", r#"<w:spacing w:after="160"/><w:ind w:left="240"/>"#, &format!("{}{}", c(l.accent), sz(18.0)), "");
    o += &st("Heading1", "heading 1", &format!(r#"<w:keepNext/><w:keepLines/><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:color="{}"/></w:pBdr><w:spacing w:before="360" w:after="160"/><w:outlineLvl w:val="0"/>"#, l.accent), &format!("<w:b/>{}{}", c(l.dark), sz(16.0)), r#"<w:next w:val="Normal"/>"#);
    o += &st("Heading2", "heading 2", r#"<w:keepNext/><w:keepLines/><w:spacing w:before="280" w:after="100"/><w:outlineLvl w:val="1"/>"#, &format!("<w:b/>{}{}", c(l.dark), sz(13.0)), r#"<w:next w:val="Normal"/>"#);
    o += &st("Caption", "caption", r#"<w:keepNext/><w:spacing w:after="100"/>"#, &format!("{}{}", c(l.muted), sz(9.0)), "");
    o += &st("TOCHeading", "TOC Heading", r#"<w:spacing w:before="240" w:after="240"/>"#, &format!("<w:b/>{}{}", c(l.dark), sz(16.0)), "");
    o += &st("TOC1", "toc 1", r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="9628"/></w:tabs><w:spacing w:before="120" w:after="40"/>"#, "<w:b/>", "");
    o += &st("TOC2", "toc 2", r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="9628"/></w:tabs><w:spacing w:after="40"/><w:ind w:left="240"/>"#, "", "");
    o += &st("ListBullet", "List Bullet", r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr><w:spacing w:after="60"/>"#, "", "");
    o += &st("TableText", "Table Text", r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#, &sz(9.0), "");
    o += &st("Figure", "Figure", r#"<w:keepLines/><w:jc w:val="center"/><w:spacing w:before="60" w:after="160"/>"#, "", "");
    o += &st("Footer", "footer", &format!(r#"<w:tabs><w:tab w:val="right" w:pos="{}"/></w:tabs><w:spacing w:after="0"/>"#, PW - 2 * MG), &format!("{}{}", c(l.muted), sz(8.0)), "");
    o += &st("Header", "header", r#"<w:jc w:val="right"/><w:spacing w:after="0"/>"#, "", "");
    o + "</w:styles>"
}

/// The deck as a document (.docx) file's bytes.
pub fn write(d: &Deck) -> Result<Vec<u8>, String> {
    let l = look(&d.look);
    let slides = joined(&d.slides);
    if slides.is_empty() { return Err("The report pack has nothing to show.".into()) }
    let mut pk = Pkg::default();
    for t in ["styles", "settings", "numbering", "fontTable"] { pk.rel(t, format!("{t}.xml")); }
    let ftr = pk.rel("footer", "footer1.xml".into());
    let hdr = if d.logos.is_empty() { String::new() } else { pk.rel("header", "header1.xml".into()) };
    // The body after the contents: each item under its heading, pictures on landscape pages.
    let mut body = String::new();
    let mut heads: Vec<(u8, String)> = vec![];
    let any_heading = slides.iter().any(|s| s.kind == "heading");
    let mut land = false;
    let mut first = true; // the open section is the first: the title page and the contents
    for s in slides.iter().filter(|s| s.kind != "title") {
        let wide = s.blocks.iter().any(|b| matches!(b, Block::Picture(_)));
        if wide != land {
            // Ends the section so far (with its own page size); the next one is turned the other way.
            body += &format!("<w:p><w:pPr>{}</w:pPr></w:p>", sect(land, first, &hdr, &ftr));
            (first, land) = (false, wide);
        }
        if s.kind == "heading" {
            body += &para("Heading1", "", &run(&s.title, 0.0, false, false, ""));
            heads.push((1, s.title.clone()));
            if !s.sub.is_empty() { body += &para("Normal", "", &run(&s.sub, 0.0, false, false, l.muted)) }
            continue;
        }
        let lvl = if any_heading { 2 } else { 1 };
        body += &para(if lvl == 1 { "Heading1" } else { "Heading2" }, "", &run(&s.title, 0.0, false, false, ""));
        heads.push((lvl, s.title.clone()));
        if !s.sub.is_empty() { body += &para("Caption", "", &run(&s.sub, 0.0, false, false, "")) }
        body += &blocks(&mut pk, &s.blocks, l, land)?;
    }
    // The title page.
    let mut o = format!(r#"{XML}<w:document {NS}><w:body>"#);
    o += &para("Title", "", &run(&d.project, 0.0, false, false, ""));
    o += &para("Subtitle", "", &run(&d.subtitle, 0.0, false, false, ""));
    o += &para("Normal", r#"<w:ind w:left="240"/><w:spacing w:after="80"/>"#, &run(&format!("{} {}", d.word("Status date"), d.status), 13.0, false, false, ""));
    let who = [d.code.as_str(), d.client.as_str(), d.company.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  ");
    if !who.is_empty() { o += &para("Normal", r#"<w:ind w:left="240"/>"#, &run(&who, 11.0, false, false, l.muted)) }
    if !d.logos.is_empty() {
        let logos: Vec<String> = d.logos.iter().map(|x| pk.logo(x, (1.9 * IN) as i64, (0.85 * IN) as i64)).filter(|x| !x.is_empty()).collect();
        o += &para("Normal", r#"<w:ind w:left="240"/><w:spacing w:before="1200"/>"#, &logos.join(r#"<w:r><w:t xml:space="preserve">      </w:t></w:r>"#));
    }
    o += BREAK;
    // The contents: a field the reader updates (page numbers), filled with the headings meanwhile.
    o += &para("TOCHeading", "", &run(d.word("Contents"), 0.0, false, false, ""));
    let fld = r#"<w:r><w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-2" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
    for (i, (lv, t)) in heads.iter().enumerate() {
        let tail = if i + 1 == heads.len() { r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"# } else { "" };
        o += &para(if *lv == 1 { "TOC1" } else { "TOC2" }, "", &format!("{}{}{tail}", if i == 0 { fld } else { "" }, run(t, 0.0, false, false, "")));
    }
    if heads.is_empty() { o += &para("TOC1", "", &format!(r#"{fld}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#)) }
    if !body.starts_with("<w:p><w:pPr><w:sectPr") { o += BREAK }
    // The body's own section properties are the last section's.
    o += &body;
    o += &sect(land, first, &hdr, &ftr);
    o += "</w:body></w:document>";
    pk.add("word/document.xml", o);
    let foot = format!(r#"{XML}<w:ftr {NS}>{}</w:ftr>"#, para("Footer", "", &format!("{}<w:r><w:tab/></w:r>{}<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>{}<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> NUMPAGES </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
        run(&[d.project.as_str(), d.title.as_str(), d.status.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  "), 0.0, false, false, ""), run(&format!("{} ", d.word("Page")), 0.0, false, false, ""), run(" / ", 0.0, false, false, ""))));
    pk.add("word/footer1.xml", foot);
    pk.types.push(("/word/footer1.xml".into(), format!("{WML}.footer+xml")));
    if !hdr.is_empty() {
        // The header's logo is a part of its own, with its own relationships.
        let mut hp = Pkg { media: pk.media, id: pk.id + 1000, ..Pkg::default() };
        let lg = hp.logo(&d.logos[0], (1.3 * IN) as i64, (0.4 * IN) as i64);
        pk.media = hp.media;
        pk.add("word/header1.xml", format!(r#"{XML}<w:hdr {NS}>{}</w:hdr>"#, para("Header", "", &lg)));
        let rels: String = hp.rels.iter().enumerate().map(|(k, (t, g))| format!(r#"<Relationship Id="rId{}" Type="{t}" Target="{g}"/>"#, k + 1)).collect();
        pk.add("word/_rels/header1.xml.rels", format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#));
        pk.parts.extend(hp.parts);
        pk.types.push(("/word/header1.xml".into(), format!("{WML}.header+xml")));
    }
    pk.add("word/styles.xml", styles(l));
    pk.add("word/settings.xml", format!(r#"{XML}<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:updateFields w:val="true"/><w:defaultTabStop w:val="709"/><w:characterSpacingControl w:val="doNotCompress"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#));
    pk.add("word/numbering.xml", format!(r#"{XML}<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="singleLevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr><w:rPr><w:color w:val="{}"/></w:rPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#, l.accent));
    pk.add("word/fontTable.xml", format!(r#"{XML}<w:fonts xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:font w:name="{}"/></w:fonts>"#, esc(l.font)));
    let rels: String = pk.rels.iter().enumerate().map(|(k, (t, g))| format!(r#"<Relationship Id="rId{}" Type="{t}" Target="{g}"/>"#, k + 1)).collect();
    pk.add("word/_rels/document.xml.rels", format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#));
    pk.add("docProps/app.xml", format!(r#"{XML}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Datum Plan</Application></Properties>"#));
    pk.add("docProps/core.xml", format!(r#"{XML}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>Datum Plan</dc:creator></cp:coreProperties>"#, esc(&format!("{} - {}", d.project, d.title))));
    pk.add("_rels/.rels", format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="{REL}/extended-properties" Target="docProps/app.xml"/></Relationships>"#));
    let mut ty = format!(r#"{XML}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Default Extension="gif" ContentType="image/gif"/><Default Extension="svg" ContentType="image/svg+xml"/><Default Extension="xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"/>"#);
    let mut over: Vec<(String, String)> = vec![("/word/document.xml".into(), format!("{WML}.document.main+xml")), ("/word/styles.xml".into(), format!("{WML}.styles+xml")), ("/word/settings.xml".into(), format!("{WML}.settings+xml")),
        ("/word/numbering.xml".into(), format!("{WML}.numbering+xml")), ("/word/fontTable.xml".into(), format!("{WML}.fontTable+xml")),
        ("/docProps/core.xml".into(), "application/vnd.openxmlformats-package.core-properties+xml".into()), ("/docProps/app.xml".into(), "application/vnd.openxmlformats-officedocument.extended-properties+xml".into())];
    over.extend(pk.types.iter().cloned());
    for (a, b) in over { let _ = write!(ty, r#"<Override PartName="{a}" ContentType="{b}"/>"#); }
    ty += "</Types>";
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let er = |x: zip::result::ZipError| x.to_string();
    z.start_file("[Content_Types].xml", opt).map_err(er)?;
    z.write_all(ty.as_bytes()).map_err(|x| x.to_string())?;
    for (name, data) in &pk.parts {
        z.start_file(name.as_str(), opt).map_err(er)?;
        z.write_all(data).map_err(|x| x.to_string())?;
    }
    Ok(z.finish().map_err(er)?.into_inner())
}

/// Writes the deck to `path` (through a temporary file, so a failed write leaves no half file).
pub fn save(path: &std::path::Path, d: &Deck) -> Result<(), String> {
    let b = write(d)?;
    let tmp = path.with_extension("docx.part");
    std::fs::write(&tmp, b).map_err(|x| x.to_string())?;
    std::fs::rename(&tmp, path).map_err(|x| x.to_string())
}
