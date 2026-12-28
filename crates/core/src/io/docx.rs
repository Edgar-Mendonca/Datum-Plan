//! Document (.docx) writer for report packs: our own Office Open XML, zipped, from the same `Deck` as
//! the presentation. Slide titles become real Heading 1/2 paragraphs (a table of contents field lists
//! them; the reader updates its page numbers), tables are native tables (long ones in one piece, the
//! header row repeated on each page), charts are native charts with their data in an embedded
//! workbook, and the Gantt chart, WBS map and network are SVG pictures with a PNG beside them, on
//! landscape pages. A title page, page numbers in the footer and the pack's look (colours, font).
//! With a company template (.docx, .dotx) the document takes the company's styles (headings, normal
//! text, title, table style), theme, page size and margins, header and footer, and its title page
//! (see `Company`); what the template lacks comes from the built-in look.
// Pictures and tables are placed by size, so the helpers take them as arguments.
#![allow(clippy::too_many_arguments)]
use super::ooxml::{self, inside, tags, Package, Rel};
use super::pptx::{chart_look, chart_xml, content_types, copy_parts, defaults, esc, free_prefix, img_size, lookup, props, rels_xml, svg_size, workbook, zipped, DEFAULTS, REL, XML};
use crate::pack::{look, Block, Chart, Deck, Figure, Look, Pic, Slide, Table};
use std::fmt::Write as _;

/// Page size and margins (A4, twentieths of a point), and EMU per twip.
const PW: i64 = 11_906;
const PH: i64 = 16_838;
const MG: i64 = 1_134;
const EMU: i64 = 635;
const IN: f64 = 914_400.0;

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture""#;
const WML: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
/// The bullet list's numbering (a high number beside a company's own lists).
const NUM: u32 = 9001;

/// The page: size and margins (twips), the header and footer references of each section, and the
/// first page's own header (a company's title page); the table style to use ("" none).
#[derive(Clone, Debug)]
struct Geo { pw: i64, ph: i64, top: i64, right: i64, bottom: i64, left: i64, hdr: i64, ftr: i64, refs: String, title_pg: bool, tbl: String }

impl Default for Geo { fn default() -> Self { Geo { pw: PW, ph: PH, top: MG, right: MG, bottom: MG, left: MG, hdr: 567, ftr: 567, refs: String::new(), title_pg: true, tbl: String::new() } } }

/// The package being written: its parts, content types, the document's relationships and ids.
#[derive(Default)]
struct Pkg { parts: Vec<(String, Vec<u8>)>, types: Vec<(String, String)>, rels: Vec<(String, String)>, media: usize, charts: usize, id: u32, pre: &'static str,
    /// The charts' look when it is not the text's (`chart_look`).
    cl: Option<(&'static Look, Option<ooxml::ChartLook>)> }

impl Pkg {
    fn add(&mut self, name: impl Into<String>, data: impl Into<Vec<u8>>) { self.parts.push((name.into(), data.into())) }
    fn rel(&mut self, kind: &str, target: String) -> String { self.rels.push((format!("{REL}/{kind}"), target)); format!("rId{}{}", self.pre, self.rels.len()) }
    fn nid(&mut self) -> u32 { self.id += 1; self.id }
    fn media(&mut self, ext: &str, data: Vec<u8>) -> String { self.media += 1; let n = format!("{}image{}.{ext}", self.pre, self.media); self.add(format!("word/media/{n}"), data); self.rel("image", format!("media/{n}")) }
    fn rels_xml(&self) -> String { self.rels.iter().enumerate().map(|(k, (t, g))| format!(r#"<Relationship Id="rId{}{}" Type="{t}" Target="{g}"/>"#, self.pre, k + 1)).collect() }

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
        let n = format!("{}{}", self.pre, self.charts);
        self.add(format!("word/embeddings/Workbook{n}.xlsx"), workbook(ch)?);
        let xml = match &self.cl { Some((cl, cs)) => chart_xml(ch, cl, cs.as_ref()), None => chart_xml(ch, l, None) };
        self.add(format!("word/charts/chart{n}.xml"), xml);
        self.add(format!("word/charts/_rels/chart{n}.xml.rels"), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/package" Target="../embeddings/Workbook{n}.xlsx"/></Relationships>"#));
        self.types.push((format!("word/charts/chart{n}.xml"), "application/vnd.openxmlformats-officedocument.drawingml.chart+xml".into()));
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
fn sect(g: &Geo, land: bool, first: bool) -> String {
    let (w, h) = if land { (g.ph, g.pw) } else { (g.pw, g.ph) };
    format!(r#"<w:sectPr>{}<w:pgSz w:w="{w}" w:h="{h}"{}/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/>{}</w:sectPr>"#,
        g.refs, if land { r#" w:orient="landscape""# } else { "" }, g.top, g.right, g.bottom, g.left, g.hdr, g.ftr, if first && g.title_pg { "<w:titlePg/>" } else { "" })
}

/// The text width of a page, in EMU.
fn text_w(g: &Geo, land: bool) -> i64 { ((if land { g.ph } else { g.pw }) - g.left - g.right).max(2000) * EMU }

fn table(t: &Table, l: &Look, g: &Geo, land: bool) -> String {
    let n = t.head.len().max(1);
    let tw: f64 = t.w.iter().take(n).map(|&v| v.max(1) as f64).sum::<f64>().max(1.0);
    let full = text_w(g, land) / EMU;
    let ws: Vec<i64> = (0..n).map(|j| (full as f64 * t.w.get(j).copied().unwrap_or(10).max(1) as f64 / tw) as i64).collect();
    let sz = if n > 7 || t.rows.len() > 40 { 8.0 } else { 9.0 };
    // A company table style draws the table; else our own borders and fills.
    let own = g.tbl.is_empty();
    let pr = if own { format!(r#"<w:tblBorders><w:bottom w:val="single" w:sz="4" w:space="0" w:color="{c}"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="{c}"/></w:tblBorders>"#, c = l.line) } else { String::new() };
    let mut o = format!(r#"<w:tbl><w:tblPr>{}<w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/>{pr}<w:tblCellMar><w:top w:w="30" w:type="dxa"/><w:left w:w="80" w:type="dxa"/><w:bottom w:w="30" w:type="dxa"/><w:right w:w="80" w:type="dxa"/></w:tblCellMar><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>"#,
        if own { String::new() } else { format!(r#"<w:tblStyle w:val="{}"/>"#, esc(&g.tbl)) }, ws.iter().sum::<i64>());
    for w in &ws { let _ = write!(o, r#"<w:gridCol w:w="{w}"/>"#); }
    o += "</w:tblGrid>";
    let cell = |o: &mut String, w: i64, text: &str, right: bool, bold: bool, color: &str, bg: &str, span: usize, italic: bool| {
        let shd = if own { format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{bg}"/>"#) } else { String::new() };
        let _ = write!(o, r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/>{}{shd}<w:vAlign w:val="center"/></w:tcPr>{}</w:tc>"#,
            if span > 1 { format!(r#"<w:gridSpan w:val="{span}"/>"#) } else { String::new() }, para("TableText", if right { r#"<w:jc w:val="right"/>"# } else { "" }, &if text.is_empty() { String::new() } else { run(text, sz, bold, italic, color) }));
    };
    o += r#"<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>"#;
    for (j, hd) in t.head.iter().enumerate() { cell(&mut o, ws[j.min(n - 1)], hd, t.num.get(j).copied().unwrap_or(false), own, if own { "FFFFFF" } else { "" }, l.accent, 1, false) }
    o += "</w:tr>";
    for (i, r) in t.rows.iter().enumerate() {
        let mark = t.marks.get(i).map_or("", |m| m.as_str());
        let color = match mark { "crit" | "late" | "behind" => l.bad, "watch" => l.watch, _ if own => l.text, _ => "" };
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
fn figures(f: &[Figure], l: &Look, g: &Geo, land: bool) -> String {
    let per = if land { 6.min(f.len().max(1)) } else { 3.min(f.len().max(1)) };
    let full = text_w(g, land) / EMU;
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

fn picture(pk: &mut Pkg, p: &Pic, g: &Geo, land: bool) -> String {
    let maxw = text_w(g, land) as f64;
    let page_h = (if land { g.pw } else { g.ph }) - g.top - g.bottom;
    let maxh = (page_h * EMU) as f64 * if land { 0.8 } else { 0.85 };
    let k = (maxw / p.w.max(1.0)).min(maxh.max(IN) / p.h.max(1.0));
    let (w, h) = ((p.w * k) as i64, (p.h * k) as i64);
    let png = p.scene.png(2000.0);
    para("Figure", "", &pk.pic(w, h, ("png", png), Some(p.svg.clone().into_bytes()), "Picture"))
}

fn blocks(pk: &mut Pkg, bs: &[Block], l: &Look, g: &Geo, land: bool) -> Result<String, String> {
    let mut o = String::new();
    for b in bs {
        o += &match b {
            Block::Figures { items } => figures(items, l, g, land),
            Block::Table(t) => table(t, l, g, land),
            Block::Chart(c) => { let w = text_w(g, land).min((6.6 * IN) as i64); pk.chart(c, l, w, (w as f64 * 0.52) as i64)? }
            Block::Picture(p) => picture(pk, p, g, land),
            Block::Text { paras } => text(paras),
        };
    }
    Ok(o)
}

/// Our styles: (id, name) of each, in the order `styles` writes them.
const STYLES: [(&str, &str); 14] = [("Normal", "Normal"), ("Title", "Title"), ("Subtitle", "Subtitle"), ("Heading1", "heading 1"), ("Heading2", "heading 2"), ("Caption", "caption"), ("TOCHeading", "TOC Heading"),
    ("TOC1", "toc 1"), ("TOC2", "toc 2"), ("ListBullet", "List Bullet"), ("TableText", "Table Text"), ("Figure", "Figure"), ("Footer", "footer"), ("Header", "header")];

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
    o += &st("ListBullet", "List Bullet", &format!(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{NUM}"/></w:numPr><w:spacing w:after="60"/>"#), "", "");
    o += &st("TableText", "Table Text", r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#, &sz(9.0), "");
    o += &st("Figure", "Figure", r#"<w:keepLines/><w:jc w:val="center"/><w:spacing w:before="60" w:after="160"/>"#, "", "");
    o += &st("Footer", "footer", &format!(r#"<w:tabs><w:tab w:val="right" w:pos="{}"/></w:tabs><w:spacing w:after="0"/>"#, PW - 2 * MG), &format!("{}{}", c(l.muted), sz(8.0)), "");
    o += &st("Header", "header", r#"<w:jc w:val="right"/><w:spacing w:after="0"/>"#, "", "");
    o + "</w:styles>"
}

fn numbering(l: &Look) -> String {
    format!(r#"<w:abstractNum w:abstractNumId="{NUM}"><w:multiLevelType w:val="singleLevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr><w:rPr><w:color w:val="{}"/></w:rPr></w:lvl></w:abstractNum>"#, l.accent)
}
const NUM_REF: &str = r#"<w:num w:numId="9001"><w:abstractNumId w:val="9001"/></w:num>"#;

// ---------- a company template ----------

/// A company document template read for writing: the parts copied from it (styles, theme,
/// settings, numbering, fonts, header and footer with their pictures), its main part and
/// relationships, the start tag of its document, its title page (the body's content, when it has
/// any), the page, our styles mapped to its own (by name), what was used and what the built-in look supplies.
pub(crate) struct Company {
    pkg: Package,
    doc: String,
    keep: Vec<String>,
    rels: Vec<Rel>,
    root: String,
    title: String,
    g: Geo,
    /// Our style ids → the template's (a style it lacks is added as "Dp…").
    ids: Vec<(&'static str, String)>,
    styles: Option<String>,
    has_ftr: bool,
    pub look: &'static Look,
    pub used: Vec<String>,
    pub missing: Vec<String>,
    pub names: Vec<String>,
    /// Item placeholders alone in a paragraph of the title page ({S-Curve}), and the template's chart style.
    pub alone: Vec<String>,
    pub chart: Option<ooxml::ChartLook>,
}

impl Company {
    pub(crate) fn read(b: &[u8]) -> Result<Company, String> {
        let pkg = Package::read(b)?;
        let doc = pkg.main().ok_or(ooxml::DAMAGED)?;
        let x = pkg.text(&doc).unwrap_or_default();
        let ts = tags(&x)?;
        if !ts.first().is_some_and(|t| t.name == "w:document") { return Err("That file is not a document (.docx, .dotx).".into()) }
        let root = x[ts[0].at..ts[0].head].to_string();
        let bi = ts.iter().position(|t| t.name == "w:body").ok_or(ooxml::DAMAGED)?;
        // The body's last section properties (a direct child of the body), and what comes before them.
        let kids = inside(&ts, bi);
        let mut last: Option<&ooxml::Tag> = None;
        let mut end = 0;
        for t in kids { if t.at >= end { last = Some(t); end = t.end } }
        let sp = last.filter(|t| t.name == "w:sectPr");
        let inner = &x[ts[bi].head..sp.map_or_else(|| ts[bi].end.saturating_sub("</w:body>".len()).max(ts[bi].head), |t| t.at)];
        let has_title = inner.contains("<w:drawing") || inner.contains("<w:pict") || strip_tags(inner).trim().chars().count() > 1;
        let mut g = Geo { title_pg: false, ..Geo::default() };
        let (mut hdr, mut ftr) = (false, false);
        if let Some(s) = sp {
            let sts = inside(&ts, ts.iter().position(|t| t.at == s.at).unwrap_or(0));
            let num = |t: Option<&ooxml::Tag>, k: &str| t.and_then(|t| t.attr(k)).and_then(|v| v.parse::<i64>().ok());
            let sz = sts.iter().find(|t| t.name == "w:pgSz");
            let mar = sts.iter().find(|t| t.name == "w:pgMar");
            let (w, h) = (num(sz, "w").filter(|v| (2880..=31680).contains(v)), num(sz, "h").filter(|v| (2880..=31680).contains(v)));
            if let (Some(w), Some(h)) = (w, h) { (g.pw, g.ph) = if sz.and_then(|t| t.attr("orient")) == Some("landscape") || w > h { (w.min(h), w.max(h)) } else { (w, h) } }
            let m = |k: &str, d: i64| num(mar, k).map(i64::abs).filter(|v| *v < g.pw / 3).unwrap_or(d);
            (g.top, g.right, g.bottom, g.left, g.hdr, g.ftr) = (m("top", MG), m("right", MG), m("bottom", MG), m("left", MG), m("header", 567), m("footer", 567));
            for t in sts.iter().filter(|t| t.name == "w:headerReference" || t.name == "w:footerReference") {
                if t.name == "w:headerReference" { hdr = true } else { ftr = true }
                g.refs += &x[t.at..t.end];
            }
            g.title_pg = sts.iter().any(|t| t.name == "w:titlePg" && t.attr("val").is_none_or(|v| v != "0" && v != "false"));
        }
        let rels: Vec<Rel> = pkg.rels(&doc);
        let keep = pkg.reach(&doc, &[]);
        let part = |k: &str| rels.iter().find(|r| r.kind() == k && !r.external && pkg.get(&r.target).is_some()).map(|r| r.target.clone());
        let theme = part("theme").and_then(|t| pkg.text(&t)).and_then(|t| ooxml::Theme::read(&t));
        let look = crate::pack::own_look(theme.as_ref());
        let styles = part("styles").and_then(|s| pkg.text(&s));
        // Our styles found in the template by name; table style: the template's first own one.
        let mut ids: Vec<(&'static str, String)> = vec![];
        let mut used = vec![];
        let mut missing = vec![];
        if let Some(sx) = &styles {
            let sts = tags(sx).unwrap_or_default();
            let mut found: Vec<(String, String, String, bool)> = vec![];
            for (i, t) in sts.iter().enumerate().filter(|(_, t)| t.name == "w:style") {
                let name = inside(&sts, i).iter().find(|n| n.name == "w:name").and_then(|n| n.attr("val")).unwrap_or("").to_ascii_lowercase();
                found.push((name, t.attr("styleId").unwrap_or("").to_string(), t.attr("type").unwrap_or("").to_string(), t.attr("default").is_some_and(|d| d == "1" || d == "true")));
            }
            for (id, name) in STYLES {
                let hit = found.iter().find(|f| f.2 == "paragraph" && f.0 == name.to_ascii_lowercase() && !f.1.is_empty()).map(|f| f.1.clone());
                ids.push((id, hit.unwrap_or_else(|| format!("Dp{id}"))));
            }
            if let Some(f) = found.iter().find(|f| f.2 == "paragraph" && f.3) { if let Some(n) = ids.iter_mut().find(|i| i.0 == "Normal") { n.1 = f.1.clone() } }
            let have = |id: &str| ids.iter().any(|i| i.0 == id && !i.1.starts_with("Dp"));
            let all = have("Heading1") && have("Heading2");
            used.push(if all { "styles (headings, text, title)" } else { "its styles" }.to_string()); // i18n
            if !all { missing.push("no heading styles, built-in headings used".into()) } // i18n
            match found.iter().find(|f| f.2 == "table" && !f.3 && !f.1.is_empty() && f.0 != "normal table" && f.0 != "table normal") {
                Some(f) => { g.tbl = f.1.clone(); used.push(format!("table style {}", if f.0.is_empty() { &f.1 } else { &f.0 })) } // i18n
                None => missing.push("no table style, built-in used".into()), // i18n
            }
        } else {
            missing.push("no styles, built-in used".into()); // i18n
        }
        if let Some(t) = &theme { if !t.minor.is_empty() { used.push("theme fonts".into()) }; if !t.colours.is_empty() { used.push("theme colours".into()) } } // i18n
        used.push("page size and margins".into()); // i18n
        match (hdr, ftr) { (true, true) => used.push("header and footer".into()), (true, false) => { used.push("its header".into()); missing.push("no footer, built-in page numbers used".into()) } (false, true) => used.push("its footer".into()), (false, false) => missing.push("no header or footer, built-in page numbers used".into()) } // i18n
        if has_title { used.push("title page".into()) } // i18n
        let mut names: Vec<String> = ooxml::xml_names(inner);
        for r in rels.iter().filter(|r| matches!(r.kind(), "header" | "footer")) { names.extend(ooxml::xml_names(&pkg.text(&r.target).unwrap_or_default())) }
        let alone = ooxml::alone(inner).into_iter().map(|a| a.2).filter(|n| crate::pack::ph::kind_of(n).is_some()).collect();
        let chart = ooxml::ChartLook::read(&pkg, theme.as_ref());
        if chart.is_some() { used.push("chart style".into()) } // i18n
        Ok(Company { title: if has_title { inner.to_string() } else { String::new() }, pkg, doc, keep, rels, root, g, ids, styles, has_ftr: ftr, look, used, missing, names, alone, chart })
    }

    fn id<'a>(&'a self, ours: &'a str) -> &'a str { self.ids.iter().find(|i| i.0 == ours).map_or(ours, |i| i.1.as_str()) }
}

/// The text of some XML without its tags.
fn strip_tags(x: &str) -> String {
    let mut o = String::new();
    let mut inside = false;
    for c in x.chars() { match c { '<' => inside = true, '>' => inside = false, c if !inside => o.push(c), _ => {} } }
    o
}

/// The template's styles with ours added for the styles it lacks (as "Dp…", based on its own Normal).
fn merged_styles(co: &Company, l: &Look) -> String {
    let ours = styles(l);
    let Some(theirs) = &co.styles else { return ours };
    let mut add = String::new();
    let normal = co.id("Normal").to_string();
    for (id, _) in STYLES.iter().filter(|(id, _)| co.id(id).starts_with("Dp")) {
        let Some(a) = ours.find(&format!(r#"w:styleId="{id}""#)).and_then(|a| ours[..a].rfind("<w:style ")) else { continue };
        let Some(b) = ours[a..].find("</w:style>").map(|b| a + b + "</w:style>".len()) else { continue };
        let s = ours[a..b].replace(&format!(r#"w:styleId="{id}""#), &format!(r#"w:styleId="Dp{id}""#)).replace(r#"<w:basedOn w:val="Normal"/>"#, &format!(r#"<w:basedOn w:val="{}"/>"#, esc(&normal))).replace(r#"<w:next w:val="Normal"/>"#, &format!(r#"<w:next w:val="{}"/>"#, esc(&normal)));
        add += &if *id == "Normal" { s.replace(r#" w:default="1""#, "") } else { s };
    }
    match theirs.rfind("</w:styles>") { Some(i) => format!("{}{add}{}", &theirs[..i], &theirs[i..]), None => ours }
}

/// The document's paragraphs with our style ids replaced by the template's.
fn mapped(co: &Company, x: &str) -> String {
    let mut o = x.to_string();
    for (id, to) in &co.ids { if id != to { o = o.replace(&format!(r#"<w:pStyle w:val="{id}"/>"#), &format!(r#"<w:pStyle w:val="{}"/>"#, esc(to))) } }
    o
}

/// Inserts `what` before the first of `before` (start tags) in `x`, else before `close`.
fn insert_before(x: &str, before: &[&str], close: &str, what: &str) -> String {
    let at = before.iter().filter_map(|b| x.find(b)).min().or_else(|| x.rfind(close));
    match at { Some(i) => format!("{}{what}{}", &x[..i], &x[i..]), None => x.to_string() }
}

/// The deck as a document (.docx) file's bytes: in the company's styles and page when the pack has
/// a document style that can be read (else, and for what it lacks, the built-in look).
pub fn write(d: &Deck) -> Result<Vec<u8>, String> {
    let co = d.style("docx").and_then(|b| Company::read(b).ok());
    let l = co.as_ref().map_or_else(|| look(&d.look), |c| c.look);
    let slides = joined(&d.slides);
    if slides.is_empty() { return Err("The report pack has nothing to show.".into()) }
    let mut pk = Pkg::default();
    let mut g = co.as_ref().map_or_else(Geo::default, |c| c.g.clone());
    let has = |k: &str| co.as_ref().is_some_and(|c| c.rels.iter().any(|r| r.kind() == k && !r.external && c.pkg.get(&r.target).is_some()));
    if let Some(c) = &co { (pk.pre, pk.id) = (free_prefix(&c.pkg, &c.rels), 5000); pk.cl = Some(chart_look(d, c.look, &c.chart)) }
    for t in ["styles", "settings", "numbering", "fontTable"] { if !has(t) { pk.rel(t, format!("{}{t}.xml", pk.pre)); } }
    let own_ftr = !co.as_ref().is_some_and(|c| c.has_ftr);
    let ftr = if own_ftr { pk.rel("footer", format!("{}footer1.xml", pk.pre)) } else { String::new() };
    let hdr = if co.is_none() && !d.logos.is_empty() { pk.rel("header", "header1.xml".into()) } else { String::new() };
    if !hdr.is_empty() { g.refs += &format!(r#"<w:headerReference w:type="default" r:id="{hdr}"/>"#) }
    if own_ftr { g.refs += &format!(r#"<w:footerReference w:type="default" r:id="{ftr}"/>"#) }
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
            body += &format!("<w:p><w:pPr>{}</w:pPr></w:p>", sect(&g, land, first));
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
        body += &blocks(&mut pk, &s.blocks, l, &g, land)?;
    }
    // The title page: the company's own (its placeholders filled), else ours.
    let mut o = String::new();
    let theirs = co.as_ref().is_some_and(|c| !c.title.is_empty());
    if let Some(c) = co.as_ref().filter(|_| theirs) {
        // An item placeholder alone in a paragraph of the title page: that item there.
        let mut t = c.title.clone();
        for (a, b, n) in ooxml::alone(&c.title).into_iter().rev() {
            if let Some((_, bl)) = d.placed.iter().find(|p| p.0 == n) { let x = blocks(&mut pk, bl, l, &g, false)?; t.replace_range(a..b, &mapped(c, &x)) }
        }
        o += &ooxml::fill_xml(&t, &mut lookup(d));
    } else {
        o += &para("Title", "", &run(&d.project, 0.0, false, false, ""));
        o += &para("Subtitle", "", &run(&d.subtitle, 0.0, false, false, ""));
        o += &para("Normal", r#"<w:ind w:left="240"/><w:spacing w:after="80"/>"#, &run(&format!("{} {}", d.word("Status date"), d.status), 13.0, false, false, ""));
        let who = [d.code.as_str(), d.client.as_str(), d.company.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  ");
        if !who.is_empty() { o += &para("Normal", r#"<w:ind w:left="240"/>"#, &run(&who, 11.0, false, false, l.muted)) }
        if !d.logos.is_empty() {
            let logos: Vec<String> = d.logos.iter().map(|x| pk.logo(x, (1.9 * IN) as i64, (0.85 * IN) as i64)).filter(|x| !x.is_empty()).collect();
            o += &para("Normal", r#"<w:ind w:left="240"/><w:spacing w:before="1200"/>"#, &logos.join(r#"<w:r><w:t xml:space="preserve">      </w:t></w:r>"#));
        }
    }
    let mut rest = String::from(BREAK);
    // The contents: a field the reader updates (page numbers), filled with the headings meanwhile.
    rest += &para("TOCHeading", "", &run(d.word("Contents"), 0.0, false, false, ""));
    let fld = r#"<w:r><w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-2" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
    for (i, (lv, t)) in heads.iter().enumerate() {
        let tail = if i + 1 == heads.len() { r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"# } else { "" };
        rest += &para(if *lv == 1 { "TOC1" } else { "TOC2" }, "", &format!("{}{}{tail}", if i == 0 { fld } else { "" }, run(t, 0.0, false, false, "")));
    }
    if heads.is_empty() { rest += &para("TOC1", "", &format!(r#"{fld}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#)) }
    if !body.starts_with("<w:p><w:pPr><w:sectPr") { rest += BREAK }
    // The body's own section properties are the last section's.
    rest += &body;
    rest += &sect(&g, land, first);
    if !theirs { rest = o + &rest; o = String::new() }
    let main = co.as_ref().map_or("word/document.xml".to_string(), |c| c.doc.clone());
    let x = match &co {
        Some(c) => {
            let mut root = c.root.clone();
            for (p, u) in [("w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main"), ("r", REL), ("wp", "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"), ("a", "http://schemas.openxmlformats.org/drawingml/2006/main"), ("pic", "http://schemas.openxmlformats.org/drawingml/2006/picture")] {
                if !root.contains(&format!("xmlns:{p}=")) { root = root.replacen("<w:document", &format!(r#"<w:document xmlns:{p}="{u}""#), 1) }
            }
            format!("{XML}{root}<w:body>{o}{}</w:body></w:document>", mapped(c, &rest))
        }
        None => format!(r#"{XML}<w:document {NS}><w:body>{rest}</w:body></w:document>"#),
    };
    let foot = format!(r#"{XML}<w:ftr {NS}>{}</w:ftr>"#, para("Footer", "", &format!("{}<w:r><w:tab/></w:r>{}<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>{}<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> NUMPAGES </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
        run(&[d.project.as_str(), d.title.as_str(), d.status.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  "), 0.0, false, false, ""), run(&format!("{} ", d.word("Page")), 0.0, false, false, ""), run(" / ", 0.0, false, false, ""))));
    if own_ftr {
        let name = format!("word/{}footer1.xml", pk.pre);
        pk.add(name.clone(), co.as_ref().map_or_else(|| foot.clone(), |c| mapped(c, &foot)));
        pk.types.push((name, format!("{WML}.footer+xml")));
    }
    if !hdr.is_empty() {
        // The header's logo is a part of its own, with its own relationships.
        let mut hp = Pkg { media: pk.media, id: pk.id + 1000, ..Pkg::default() };
        let lg = hp.logo(&d.logos[0], (1.3 * IN) as i64, (0.4 * IN) as i64);
        pk.media = hp.media;
        pk.add("word/header1.xml", format!(r#"{XML}<w:hdr {NS}>{}</w:hdr>"#, para("Header", "", &lg)));
        pk.add("word/_rels/header1.xml.rels", format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#, hp.rels_xml()));
        pk.parts.extend(hp.parts);
        pk.types.push(("word/header1.xml".into(), format!("{WML}.header+xml")));
    }
    let settings = |extra: &str| format!(r#"{XML}<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:updateFields w:val="true"/><w:defaultTabStop w:val="709"/><w:characterSpacingControl w:val="doNotCompress"/>{extra}<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#);
    let own_numbering = format!(r#"{XML}<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{}{NUM_REF}</w:numbering>"#, numbering(l));
    let fonts = format!(r#"{XML}<w:fonts xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:font w:name="{}"/></w:fonts>"#, esc(l.font));
    let own: [(&str, String, &str); 4] = [("styles", String::new(), "styles"), ("settings", settings(""), "settings"), ("numbering", own_numbering, "numbering"), ("fontTable", fonts, "fontTable")];
    let mut parts: Vec<(String, Vec<u8>)> = vec![];
    let mut types: Vec<(String, String)> = vec![];
    match &co {
        Some(c) => {
            copy_parts(&c.pkg, &c.keep, &|k: &str| c.rels.iter().any(|r| matches!(r.kind(), "header" | "footer") && r.target.eq_ignore_ascii_case(k)), &mut lookup(d), &mut parts, &mut types);
            let target = |k: &str| c.rels.iter().find(|r| r.kind() == k && !r.external && c.pkg.get(&r.target).is_some()).map(|r| r.target.clone());
            // The template's styles, settings and numbering with what we need added.
            let swap = |parts: &mut Vec<(String, Vec<u8>)>, name: &str, f: &dyn Fn(&str) -> String| if let Some(p) = parts.iter_mut().find(|p| p.0.eq_ignore_ascii_case(name)) { p.1 = f(&String::from_utf8_lossy(&p.1)).into_bytes() };
            if let Some(s) = target("styles") { swap(&mut parts, &s, &|_| merged_styles(c, l)) }
            if let Some(s) = target("settings") { swap(&mut parts, &s, &|x| if x.contains("<w:updateFields") { x.into() } else { insert_before(x, &["<w:hdrShapeDefaults", "<w:footnotePr", "<w:endnotePr", "<w:compat", "<w:docVars", "<w:rsids", "<m:mathPr", "<w:attachedSchema", "<w:themeFontLang", "<w:clrSchemeMapping", "<w:doNotIncludeSubdocsInStats", "<w:doNotAutoCompressPictures", "<w:forceUpgrade", "<w:captions", "<w:readModeInkLockDown", "<w:smartTagType", "<sl:schemaLibrary", "<w:shapeDefaults", "<w:doNotEmbedSmartTags", "<w:decimalSymbol", "<w:listSeparator"], "</w:settings>", r#"<w:updateFields w:val="true"/>"#) }) }
            if let Some(s) = target("numbering") { swap(&mut parts, &s, &|x| { let y = insert_before(x, &["<w:num ", "<w:num>", "<w:numIdMacAtCleanup"], "</w:numbering>", &numbering(l)); insert_before(&y, &["<w:numIdMacAtCleanup"], "</w:numbering>", NUM_REF) }) }
            for (k, data, t) in own { if !has(k) { let name = format!("word/{}{k}.xml", pk.pre); parts.push((name.clone(), if k == "styles" { styles(l).into_bytes() } else { data.into_bytes() })); types.push((name, format!("{WML}.{t}+xml"))) } }
            let dir = c.doc.rsplit_once('/').map_or("", |d| d.0);
            let mut rels: Vec<Rel> = c.rels.iter().filter(|r| r.external || c.keep.iter().any(|k| k.eq_ignore_ascii_case(&r.target))).cloned().collect();
            let up = if dir == "word" { String::new() } else { format!("{}word/", if dir.is_empty() { String::new() } else { dir.split('/').map(|_| "../").collect::<String>() }) };
            rels.extend(pk.rels.iter().enumerate().map(|(k, (t, g))| Rel { id: format!("rId{}{}", pk.pre, k + 1), ty: t.clone(), target: String::new(), raw: format!("{up}{g}"), external: false }));
            parts.push((ooxml::rels_name(&c.doc), rels_xml(&rels).into_bytes()));
            types.retain(|t| !t.0.eq_ignore_ascii_case(&c.doc));
            types.push((c.doc.clone(), format!("{WML}.document.main+xml")));
            parts.push((main.clone(), x.into_bytes()));
        }
        None => {
            for (k, data, t) in own { parts.push((format!("word/{k}.xml"), if k == "styles" { styles(l).into_bytes() } else { data.into_bytes() })); types.push((format!("word/{k}.xml"), format!("{WML}.{t}+xml"))) }
            parts.push(("word/_rels/document.xml.rels".into(), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#, pk.rels_xml()).into_bytes()));
            types.push(("word/document.xml".into(), format!("{WML}.document.main+xml")));
            parts.push((main.clone(), x.into_bytes()));
        }
    }
    types.extend(pk.types.iter().cloned());
    types.extend([("docProps/core.xml".to_string(), "application/vnd.openxmlformats-package.core-properties+xml".to_string()), ("docProps/app.xml".into(), "application/vnd.openxmlformats-officedocument.extended-properties+xml".into())]);
    parts.extend(pk.parts);
    parts.extend(props(d, &main, ""));
    let defs = co.as_ref().map_or_else(|| DEFAULTS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), |c| defaults(&c.pkg));
    zipped(&content_types(&defs, &types), &parts)
}

/// Writes the deck to `path` (through a temporary file, so a failed write leaves no half file).
pub fn save(path: &std::path::Path, d: &Deck) -> Result<(), String> {
    let b = write(d)?;
    let tmp = path.with_extension("docx.part");
    std::fs::write(&tmp, b).map_err(|x| x.to_string())?;
    std::fs::rename(&tmp, path).map_err(|x| x.to_string())
}
