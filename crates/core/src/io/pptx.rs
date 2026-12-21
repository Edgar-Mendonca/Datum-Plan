//! Presentation (.pptx) writer for report packs: our own Office Open XML, zipped. Charts are native
//! charts with their data in an embedded workbook, tables are native tables, pictures are SVG with
//! a PNG beside them for programs that do not read SVG. Slides use a title placeholder, so the
//! titles show in the outline and a company's own masters can take them later.
// Shapes are placed by position and size, so the drawing helpers take them as arguments.
#![allow(clippy::too_many_arguments)]
use crate::pack::{look, Block, Chart, Deck, Figure, Look, Pic, Slide, Table};
use std::fmt::Write as _;
use std::io::Write as _;

const W: i64 = 12_192_000;
const H: i64 = 6_858_000;
const IN: f64 = 914_400.0;
const M: i64 = 457_200;
const BODY_Y: i64 = 1_280_160;
const FOOT_Y: i64 = H - 420_000;

fn e(v: f64) -> i64 { (v * IN).round() as i64 }

/// Text for XML: escaped, without the control characters XML cannot hold.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"), '"' => o.push_str("&quot;"), '\'' => o.push_str("&apos;"),
            '\t' | '\n' | '\r' => o.push(' '),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => o.push(c),
        }
    }
    o
}

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
pub(crate) const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
pub(crate) const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The package being written: its parts, and content types for the parts that need one.
#[derive(Default)]
struct Pkg { parts: Vec<(String, Vec<u8>)>, types: Vec<(String, &'static str)>, media: usize, charts: usize }

/// One slide being written: its shapes, relationships and the next shape id.
struct Sl { xml: String, rels: Vec<(String, String)>, id: u32 }

impl Sl {
    fn new(layout: u8) -> Self { Sl { xml: String::new(), rels: vec![(format!("{REL}/slideLayout"), format!("../slideLayouts/slideLayout{layout}.xml"))], id: 2 } }
    fn rel(&mut self, kind: &str, target: String) -> String { self.rels.push((format!("{REL}/{kind}"), target)); format!("rId{}", self.rels.len()) }
    fn nid(&mut self) -> u32 { self.id += 1; self.id }
}

fn xfrm(x: i64, y: i64, w: i64, h: i64) -> String { format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#, w.max(1), h.max(1)) }
fn fill(c: &str) -> String { if c.is_empty() { "<a:noFill/>".into() } else { format!(r#"<a:solidFill><a:srgbClr val="{c}"/></a:solidFill>"#) } }
fn rpr(sz: f64, bold: bool, color: &str, font: &str) -> String { format!(r#"<a:rPr lang="en-US" sz="{}"{} dirty="0">{}<a:latin typeface="{}"/><a:cs typeface="{}"/></a:rPr>"#, (sz * 100.0) as i64, if bold { r#" b="1""# } else { "" }, fill(color), esc(font), esc(font)) }
fn run(t: &str, sz: f64, bold: bool, color: &str, font: &str) -> String { format!("<a:r>{}<a:t>{}</a:t></a:r>", rpr(sz, bold, color, font), esc(t)) }
fn para(algn: &str, runs: &str, sz: f64) -> String { format!(r#"<a:p><a:pPr algn="{algn}"/>{runs}<a:endParaRPr lang="en-US" sz="{}" dirty="0"/></a:p>"#, (sz * 100.0) as i64) }

/// A text box (or a filled rectangle with text).
fn sp(s: &mut Sl, name: &str, x: i64, y: i64, w: i64, h: i64, bg: &str, line: &str, anchor: &str, paras: &str) {
    let id = s.nid();
    let ln = if line.is_empty() { "<a:ln><a:noFill/></a:ln>".to_string() } else { format!(r#"<a:ln w="9525">{}</a:ln>"#, fill(line)) };
    let _ = write!(s.xml, r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{} {id}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{}{ln}</p:spPr><p:txBody><a:bodyPr wrap="square" lIns="91440" tIns="45720" rIns="91440" bIns="45720" anchor="{anchor}"><a:normAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>"#,
        esc(name), xfrm(x, y, w, h), fill(bg), if paras.is_empty() { r#"<a:p><a:endParaRPr lang="en-US" dirty="0"/></a:p>"# } else { paras });
}

fn rect(s: &mut Sl, x: i64, y: i64, w: i64, h: i64, bg: &str) {
    let id = s.nid();
    let _ = write!(s.xml, r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Shape {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{}<a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#, xfrm(x, y, w, h), fill(bg));
}

/// The slide's title in its placeholder (type "title" or "ctrTitle"), placed and styled here.
fn title(s: &mut Sl, kind: &str, t: &str, x: i64, y: i64, w: i64, h: i64, sz: f64, color: &str, font: &str) {
    let id = s.nid();
    let _ = write!(s.xml, r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Title {id}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="{kind}"/></p:nvPr></p:nvSpPr><p:spPr>{}</p:spPr><p:txBody><a:bodyPr wrap="square" anchor="b"><a:normAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>"#,
        xfrm(x, y, w, h), para("l", &run(t, sz, true, color, font), sz));
}

/// Pixel size of a PNG, JPEG or GIF.
pub(crate) fn img_size(b: &[u8]) -> Option<(f64, f64)> {
    if b.starts_with(b"\x89PNG") && b.len() > 24 { return Some((u32::from_be_bytes(b[16..20].try_into().ok()?) as f64, u32::from_be_bytes(b[20..24].try_into().ok()?) as f64)) }
    if b.starts_with(b"GIF") && b.len() > 10 { return Some((u16::from_le_bytes([b[6], b[7]]) as f64, u16::from_le_bytes([b[8], b[9]]) as f64)) }
    if b.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xFF { i += 1; continue }
            let m = b[i + 1];
            let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
            if (0xC0..=0xCF).contains(&m) && m != 0xC4 && m != 0xC8 && m != 0xCC { return Some((u16::from_be_bytes([b[i + 7], b[i + 8]]) as f64, u16::from_be_bytes([b[i + 5], b[i + 6]]) as f64)) }
            i += 2 + len;
        }
    }
    None
}

/// Width and height an SVG declares (its viewBox, else width and height).
pub(crate) fn svg_size(s: &str) -> Option<(f64, f64)> {
    let attr = |k: &str| { let i = s.find(&format!("{k}=\""))? + k.len() + 2; Some(&s[i..i + s[i..].find('"')?]) };
    if let Some(v) = attr("viewBox") { let n: Vec<f64> = v.split([' ', ',']).filter_map(|x| x.parse().ok()).collect(); if n.len() == 4 && n[2] > 0.0 && n[3] > 0.0 { return Some((n[2], n[3])) } }
    let num = |k: &str| attr(k)?.trim_end_matches("px").parse::<f64>().ok();
    Some((num("width")?, num("height")?))
}

impl Pkg {
    fn add(&mut self, name: impl Into<String>, data: impl Into<Vec<u8>>) { self.parts.push((name.into(), data.into())) }
    fn media(&mut self, ext: &str, data: Vec<u8>) -> String { self.media += 1; let n = format!("image{}.{ext}", self.media); self.add(format!("ppt/media/{n}"), data); format!("../media/{n}") }

    /// A picture in the box, keeping its shape: PNG/JPEG/GIF bytes, or an SVG with its PNG fallback.
        fn pic(&mut self, s: &mut Sl, x: i64, y: i64, w: i64, h: i64, (pw, ph): (f64, f64), raster: (&str, Vec<u8>), svg: Option<Vec<u8>>, name: &str, top: bool) {
        let k = (w as f64 / pw.max(1.0)).min(h as f64 / ph.max(1.0));
        let (cw, ch) = ((pw * k) as i64, (ph * k) as i64);
        let (ox, oy) = (x + (w - cw) / 2, if top { y } else { y + (h - ch) / 2 });
        let t = self.media(raster.0, raster.1);
        let rid = s.rel("image", t);
        let ext = match svg {
            Some(v) => { let t2 = self.media("svg", v); let r2 = s.rel("image", t2); format!(r#"<a:extLst><a:ext uri="{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="{r2}"/></a:ext></a:extLst>"#) }
            None => String::new(),
        };
        let id = s.nid();
        let _ = write!(s.xml, r#"<p:pic><p:nvPicPr><p:cNvPr id="{id}" name="{} {id}" descr="{}"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{rid}">{ext}</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#, esc(name), esc(name), xfrm(ox, oy, cw, ch));
    }

    /// A logo from a data URL (PNG, JPEG, GIF or SVG); None when it cannot be read.
    fn logo(&mut self, s: &mut Sl, data: &str, x: i64, y: i64, w: i64, h: i64) {
        let Some((head, b64)) = data.split_once(";base64,") else { return };
        let Some(b) = crate::io::table::unbase64(b64) else { return };
        if head.contains("svg") {
            let Some(sz) = std::str::from_utf8(&b).ok().and_then(svg_size) else { return };
            self.pic(s, x, y, w, h, sz, ("png", crate::packsvg::png(1, 1, &[255, 255, 255])), Some(b), "Logo", false);
        } else if let Some(sz) = img_size(&b) {
            let ext = if head.contains("jpeg") || head.contains("jpg") { "jpeg" } else if head.contains("gif") { "gif" } else { "png" };
            self.pic(s, x, y, w, h, sz, (ext, b), None, "Logo", false);
        }
    }

    fn chart(&mut self, s: &mut Sl, ch: &Chart, l: &Look, x: i64, y: i64, w: i64, h: i64) -> Result<(), String> {
        self.charts += 1;
        let n = self.charts;
        let book = workbook(ch)?;
        self.add(format!("ppt/embeddings/Workbook{n}.xlsx"), book);
        self.add(format!("ppt/charts/chart{n}.xml"), chart_xml(ch, l));
        self.add(format!("ppt/charts/_rels/chart{n}.xml.rels"), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/package" Target="../embeddings/Workbook{n}.xlsx"/></Relationships>"#));
        self.types.push((format!("/ppt/charts/chart{n}.xml"), "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"));
        let rid = s.rel("chart", format!("../charts/chart{n}.xml"));
        let id = s.nid();
        let _ = write!(s.xml, r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Chart {id}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="{rid}"/></a:graphicData></a:graphic></p:graphicFrame>"#);
        Ok(())
    }
}

/// The chart's data as a workbook: categories in column A, a series per column after it.
pub(crate) fn workbook(ch: &Chart) -> Result<Vec<u8>, String> {
    let er = |x: rust_xlsxwriter::XlsxError| x.to_string();
    let mut wb = rust_xlsxwriter::Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Sheet1").map_err(er)?;
    let fmt = rust_xlsxwriter::Format::new().set_num_format(if ch.fmt.is_empty() { "General" } else { &ch.fmt });
    for (j, sr) in ch.series.iter().enumerate() {
        ws.write_string(0, j as u16 + 1, &sr.name).map_err(er)?;
        for (r, v) in sr.vals.iter().enumerate() { if let Some(v) = v { ws.write_number_with_format(r as u32 + 1, j as u16 + 1, *v, &fmt).map_err(er)?; } }
    }
    for (r, cat) in ch.cats.iter().enumerate() { ws.write_string(r as u32 + 1, 0, cat).map_err(er)?; }
    ws.set_column_width(0, 18).map_err(er)?;
    wb.save_to_buffer().map_err(er)
}

fn col(j: usize) -> String { if j < 26 { ((b'A' + j as u8) as char).to_string() } else { format!("{}{}", (b'A' + (j / 26 - 1) as u8) as char, (b'A' + (j % 26) as u8) as char) } }

/// A series' colour and dash from its role.
fn colour(l: &Look, role: &str, k: usize) -> (&'static str, bool) {
    match role { "plan" => (l.series[0], false), "actual" | "earned" => (l.series[2], false), "forecast" => (l.series[1], true), "cost" => (l.series[4], false), _ => (l.series[k % 6], false) }
}

pub(crate) fn chart_xml(ch: &Chart, l: &Look) -> String {
    let n = ch.cats.len();
    let font = l.font;
    let cats = {
        let mut o = format!(r#"<c:cat><c:strRef><c:f>Sheet1!$A$2:$A${}</c:f><c:strCache><c:ptCount val="{n}"/>"#, n + 1);
        for (i, c) in ch.cats.iter().enumerate() { let _ = write!(o, r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, esc(c)); }
        o + "</c:strCache></c:strRef></c:cat>"
    };
    let fmt = if ch.fmt.is_empty() { "General".to_string() } else { ch.fmt.clone() };
    let ser = |j: usize, line: bool| {
        let s = &ch.series[j];
        let (c, dash) = colour(l, &s.role, j);
        let mut o = format!(r#"<c:ser><c:idx val="{j}"/><c:order val="{j}"/><c:tx><c:strRef><c:f>Sheet1!${}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>"#, col(j + 1), esc(&s.name));
        if line {
            let _ = write!(o, r#"<c:spPr><a:ln w="28575" cap="rnd"><a:solidFill><a:srgbClr val="{c}"/></a:solidFill>{}<a:round/></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker>"#, if dash { r#"<a:prstDash val="dash"/>"# } else { "" });
        } else {
            let _ = write!(o, r#"<c:spPr><a:solidFill><a:srgbClr val="{c}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr><c:invertIfNegative val="0"/>"#);
        }
        o += &cats;
        let _ = write!(o, r#"<c:val><c:numRef><c:f>Sheet1!${c0}$2:${c0}${}</c:f><c:numCache><c:formatCode>{}</c:formatCode><c:ptCount val="{n}"/>"#, n + 1, esc(&fmt), c0 = col(j + 1));
        for (i, v) in s.vals.iter().enumerate() { if let Some(v) = v { let _ = write!(o, r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#); } }
        o += "</c:numCache></c:numRef></c:val>";
        if line { o += r#"<c:smooth val="0"/>"# }
        o + "</c:ser>"
    };
    let txt = |sz: i64| format!(r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{sz}"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="{}"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#, l.text, esc(font));
    let grid = format!(r#"<c:majorGridlines><c:spPr><a:ln w="6350"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"#, l.line);
    let axl = format!(r#"<c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln></c:spPr>"#, l.line);
    let cat_ax = |id: u32, cross: u32, pos: &str, del: bool, rev: bool| format!(r#"<c:catAx><c:axId val="{id}"/><c:scaling><c:orientation val="{}"/></c:scaling><c:delete val="{}"/><c:axPos val="{pos}"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="{}"/>{axl}<c:crossAx val="{cross}"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#,
        if rev { "maxMin" } else { "minMax" }, del as u8, if rev { "low" } else { "nextTo" });
    let val_ax = |id: u32, cross: u32, pos: &str, gridl: bool, crosses: &str| format!(r#"<c:valAx><c:axId val="{id}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>{}<c:numFmt formatCode="{}" sourceLinked="0"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:spPr><a:ln><a:noFill/></a:ln></c:spPr><c:crossAx val="{cross}"/><c:crosses val="{crosses}"/><c:crossBetween val="between"/></c:valAx>"#,
        if gridl { grid.as_str() } else { "" }, esc(&fmt));
    let bars = |js: &[usize], dir: &str, group: &str, a: u32, b: u32| {
        let mut o = format!(r#"<c:barChart><c:barDir val="{dir}"/><c:grouping val="{group}"/><c:varyColors val="0"/>"#);
        for &j in js { o += &ser(j, false) }
        let _ = write!(o, r#"<c:gapWidth val="60"/>{}<c:axId val="{a}"/><c:axId val="{b}"/></c:barChart>"#, if group == "stacked" { r#"<c:overlap val="100"/>"# } else { r#"<c:overlap val="-10"/>"# });
        o
    };
    let lines = |js: &[usize], a: u32, b: u32| {
        let mut o = r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>"#.to_string();
        for &j in js { o += &ser(j, true) }
        let _ = write!(o, r#"<c:marker val="1"/><c:axId val="{a}"/><c:axId val="{b}"/></c:lineChart>"#);
        o
    };
    let all: Vec<usize> = (0..ch.series.len()).collect();
    let plot = match ch.kind.as_str() {
        "bar" | "stacked" => bars(&all, "col", if ch.kind == "stacked" { "stacked" } else { "clustered" }, 1, 2) + &cat_ax(1, 2, "b", false, false) + &val_ax(2, 1, "l", true, "autoZero"),
        "hbar" => bars(&all, "bar", "clustered", 1, 2) + &cat_ax(1, 2, "l", false, true) + &val_ax(2, 1, "b", true, "autoZero"),
        "combo" => {
            let (b, li): (Vec<usize>, Vec<usize>) = all.iter().partition(|&&j| !ch.series[j].line);
            bars(&b, "col", "clustered", 1, 2) + &lines(&li, 3, 4) + &cat_ax(1, 2, "b", false, false) + &val_ax(2, 1, "l", true, "autoZero") + &cat_ax(3, 4, "b", true, false) + &val_ax(4, 3, "r", false, "max")
        }
        _ => lines(&all, 1, 2) + &cat_ax(1, 2, "b", false, false) + &val_ax(2, 1, "l", true, "autoZero"),
    };
    let head = if ch.title.is_empty() { r#"<c:autoTitleDeleted val="1"/>"#.to_string() } else {
        format!(r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1100" b="0"/></a:pPr><a:r><a:rPr lang="en-US" sz="1100" b="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>"#, l.muted, esc(&ch.title))
    };
    format!(r#"{XML}<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{REL}"><c:date1904 val="0"/><c:roundedCorners val="0"/><c:chart>{head}<c:plotArea><c:layout/>{plot}</c:plotArea><c:legend><c:legendPos val="b"/><c:overlay val="0"/></c:legend><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}<c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData></c:chartSpace>"#, txt(1000))
}

fn table(s: &mut Sl, t: &Table, l: &Look, x: i64, y: i64, w: i64, h: i64) {
    let n = t.head.len().max(1);
    let tw: f64 = t.w.iter().take(n).map(|&v| v.max(1) as f64).sum::<f64>().max(1.0);
    let ws: Vec<i64> = (0..n).map(|j| (w as f64 * t.w.get(j).copied().unwrap_or(10).max(1) as f64 / tw) as i64).collect();
    let rows = t.rows.len() + 1 + (t.more > 0) as usize;
    let rh = (h / rows as i64).min(e(0.34));
    let sz = if rows > 12 || n > 7 { 9.0 } else { 10.5 };
    let id = s.nid();
    let mut o = format!(r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Table {id}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{}" cy="{}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1" bandRow="1"/><a:tblGrid>"#, ws.iter().sum::<i64>(), rh * rows as i64);
    for w in &ws { let _ = write!(o, r#"<a:gridCol w="{w}"/>"#); }
    o += "</a:tblGrid>";
    let cell = |o: &mut String, text: &str, right: bool, bold: bool, color: &str, bg: &str, italic: bool| {
        let r = if text.is_empty() { String::new() } else { run(text, sz, bold, color, l.font).replacen("<a:rPr ", if italic { r#"<a:rPr i="1" "# } else { "<a:rPr " }, 1) };
        let _ = write!(o, r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr marL="64008" marR="64008" marT="27432" marB="27432" anchor="ctr"><a:lnL><a:noFill/></a:lnL><a:lnR><a:noFill/></a:lnR><a:lnT><a:noFill/></a:lnT><a:lnB w="6350"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:lnB>{}</a:tcPr></a:tc>"#,
            para(if right { "r" } else { "l" }, &r, sz), l.line, fill(bg));
    };
    let _ = write!(o, r#"<a:tr h="{rh}">"#);
    for (j, hd) in t.head.iter().enumerate() { cell(&mut o, hd, t.num.get(j).copied().unwrap_or(false), true, "FFFFFF", l.accent, false) }
    o += "</a:tr>";
    for (i, r) in t.rows.iter().enumerate() {
        let mark = t.marks.get(i).map_or("", |m| m.as_str());
        let color = match mark { "crit" | "late" | "behind" => l.bad, "watch" => l.watch, _ => l.text };
        let bg = if mark == "sum" { l.band } else if i % 2 == 1 { "F7F9FB" } else { "FFFFFF" };
        let _ = write!(o, r#"<a:tr h="{rh}">"#);
        for j in 0..n { cell(&mut o, r.get(j).map_or("", |s| s.as_str()), t.num.get(j).copied().unwrap_or(false), mark == "sum", color, bg, false) }
        o += "</a:tr>";
    }
    if t.more > 0 {
        let _ = write!(o, r#"<a:tr h="{rh}">"#);
        for j in 0..n { cell(&mut o, if j == 0 { "…" } else { "" }, false, false, l.muted, "FFFFFF", true) }
        o += "</a:tr>";
        o = o.replacen("<a:t>…</a:t>", &format!("<a:t>… {} more rows</a:t>", t.more), 1);
    }
    o += "</a:tbl></a:graphicData></a:graphic></p:graphicFrame>";
    s.xml += &o;
}

fn figures(s: &mut Sl, f: &[Figure], l: &Look, x: i64, y: i64, w: i64, h: i64) {
    let n = f.len().max(1);
    let per = if n > 3 && h > e(2.6) { n.div_ceil(2) } else { n };
    let lines = n.div_ceil(per) as i64;
    let gap = e(0.15);
    let cw = (w - gap * (per as i64 - 1)) / per as i64;
    let chh = ((h - gap * (lines - 1)) / lines).min(e(1.45));
    for (k, x0) in f.iter().enumerate() {
        let (cx, cy) = (x + (k % per) as i64 * (cw + gap), y + (k / per) as i64 * (chh + gap));
        rect(s, cx, cy, cw, chh, l.band);
        let st = match x0.st.as_str() { "ok" => l.ok, "watch" => l.watch, "behind" => l.bad, _ => l.line };
        rect(s, cx, cy, e(0.07), chh, st);
        let vs = match x0.value.chars().count() { 0..=8 => 24.0, 9..=12 => 18.0, _ => 15.0 };
        let p = para("l", &run(&x0.label, 10.0, false, l.muted, l.font), 10.0) + &para("l", &run(&x0.value, vs, true, l.dark, l.font), vs) + &if x0.note.is_empty() { String::new() } else { para("l", &run(&x0.note, 9.0, false, l.muted, l.font), 9.0) };
        sp(s, "Figure", cx + e(0.1), cy, cw - e(0.1), chh, "", "", "ctr", &p);
    }
}

fn text(s: &mut Sl, paras: &[String], l: &Look, x: i64, y: i64, w: i64, h: i64) {
    let total: usize = paras.iter().map(|p| p.len()).sum();
    let sz = if total > 900 { 12.0 } else if total > 400 { 14.0 } else { 16.0 };
    let mut o = String::new();
    for p in paras {
        let t = p.trim_end();
        if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("• ")) {
            let _ = write!(o, r#"<a:p><a:pPr marL="285750" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="•"/></a:pPr>{}</a:p>"#, run(b, sz, false, l.text, l.font));
        } else { o += &para("l", &if t.is_empty() { String::new() } else { run(t, sz, false, l.text, l.font) }, sz) }
    }
    sp(s, "Text", x, y, w, h, "", "", "t", &o);
}

/// The slide body: blocks laid out in the area (figures in a band above what follows; two others side by side).
fn body(pk: &mut Pkg, s: &mut Sl, blocks: &[Block], l: &Look, x: i64, y: i64, w: i64, h: i64) -> Result<(), String> {
    let one = |pk: &mut Pkg, s: &mut Sl, b: &Block, x: i64, y: i64, w: i64, h: i64| -> Result<(), String> {
        match b {
            Block::Figures { items } => figures(s, items, l, x, y, w, h),
            Block::Table(t) => table(s, t, l, x, y, w, h),
            Block::Chart(c) => pk.chart(s, c, l, x, y, w, h)?,
            Block::Picture(p) => picture(pk, s, p, x, y, w, h),
            Block::Text { paras } => text(s, paras, l, x, y, w, h),
        }
        Ok(())
    };
    match blocks {
        [] => {}
        [b] => one(pk, s, b, x, y, w, h)?,
        [f @ Block::Figures { .. }, rest @ ..] => {
            let fh = e(1.45);
            one(pk, s, f, x, y, w, fh)?;
            body(pk, s, rest, l, x, y + fh + e(0.25), w, h - fh - e(0.25))?;
        }
        [a, b] => {
            let gap = e(0.3);
            let wa = if matches!(a, Block::Text { .. }) { (w - gap) * 2 / 5 } else { (w - gap) / 2 };
            one(pk, s, a, x, y, wa, h)?;
            one(pk, s, b, x + wa + gap, y, w - wa - gap, h)?;
        }
        many => { let k = many.len() as i64; for (i, b) in many.iter().enumerate() { one(pk, s, b, x, y + i as i64 * h / k, w, h / k - e(0.1))? } }
    }
    Ok(())
}

fn picture(pk: &mut Pkg, s: &mut Sl, p: &Pic, x: i64, y: i64, w: i64, h: i64) {
    let png = p.scene.png(2000.0);
    pk.pic(s, x, y, w, h, (p.w, p.h), ("png", png), Some(p.svg.clone().into_bytes()), "Picture", true);
}

/// The footer: a rule, the project and status date, and the slide number.
fn footer(s: &mut Sl, d: &Deck, l: &Look) {
    rect(s, M, FOOT_Y, W - 2 * M, 9525, l.line);
    let left = [d.project.as_str(), d.title.as_str(), d.status.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  ");
    sp(s, "Footer", M, FOOT_Y + e(0.04), W - 2 * M - e(1.0), e(0.3), "", "", "t", &para("l", &run(&left, 9.0, false, l.muted, l.font), 9.0));
    let num = format!(r#"<a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="slidenum">{}<a:t>‹#›</a:t></a:fld>"#, rpr(9.0, false, l.muted, l.font));
    sp(s, "Slide number", W - M - e(1.0), FOOT_Y + e(0.04), e(1.0), e(0.3), "", "", "t", &para("r", &num, 9.0));
}

fn slide(pk: &mut Pkg, d: &Deck, sl: &Slide, l: &Look) -> Result<Sl, String> {
    match sl.kind.as_str() {
        "title" => {
            let mut s = Sl::new(1);
            rect(&mut s, 0, 0, e(0.32), H, l.accent);
            rect(&mut s, e(0.32), 0, W - e(0.32), e(0.08), l.accent);
            title(&mut s, "ctrTitle", &d.project, e(0.9), e(1.9), W - e(1.8), e(1.3), 36.0, l.dark, l.font);
            let mut p = para("l", &run(&d.subtitle, 22.0, false, l.accent, l.font), 22.0);
            p += &para("l", &run(&format!("Status date {}", d.status), 16.0, false, l.text, l.font), 16.0); // i18n
            let who = [d.code.as_str(), d.client.as_str(), d.company.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  ");
            if !who.is_empty() { p += &para("l", &run(&who, 14.0, false, l.muted, l.font), 14.0) }
            sp(&mut s, "Subtitle", e(0.9), e(3.3), W - e(1.8), e(1.6), "", "", "t", &p);
            let k = d.logos.len().max(1) as i64;
            for (i, lg) in d.logos.iter().enumerate() { pk.logo(&mut s, lg, e(0.9) + i as i64 * e(2.4), e(5.4), e(2.0), e(0.9)) }
            let _ = k;
            Ok(s)
        }
        "heading" => {
            let mut s = Sl::new(2);
            rect(&mut s, 0, 0, W, H, l.band);
            rect(&mut s, M, e(3.55), e(1.2), e(0.06), l.accent);
            title(&mut s, "title", &sl.title, M, e(2.2), W - 2 * M, e(1.3), 34.0, l.dark, l.font);
            if !sl.sub.is_empty() { sp(&mut s, "Subtitle", M, e(3.75), W - 2 * M, e(1.2), "", "", "t", &para("l", &run(&sl.sub, 18.0, false, l.muted, l.font), 18.0)) }
            footer(&mut s, d, l);
            Ok(s)
        }
        _ => {
            let mut s = Sl::new(2);
            let logo = !d.logos.is_empty();
            title(&mut s, "title", &sl.title, M, e(0.25), W - 2 * M - if logo { e(1.8) } else { 0 }, e(0.6), 24.0, l.dark, l.font);
            rect(&mut s, M, e(0.9), e(0.8), e(0.04), l.accent);
            if !sl.sub.is_empty() { sp(&mut s, "Subtitle", M + e(0.9), e(0.78), W - 2 * M - e(0.9), e(0.3), "", "", "ctr", &para("l", &run(&sl.sub, 11.0, false, l.muted, l.font), 11.0)) }
            if let Some(lg) = d.logos.first() { pk.logo(&mut s, lg, W - M - e(1.6), e(0.22), e(1.6), e(0.55)) }
            body(pk, &mut s, &sl.blocks, l, M, BODY_Y, W - 2 * M, FOOT_Y - BODY_Y - e(0.15))?;
            footer(&mut s, d, l);
            Ok(s)
        }
    }
}

fn theme(l: &Look) -> String {
    let c = |n: &str, v: &str| format!(r#"<a:{n}><a:srgbClr val="{v}"/></a:{n}>"#);
    let f = esc(l.font);
    let fills = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let lns = r#"<a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#;
    format!(r#"{XML}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Datum Plan"><a:themeElements><a:clrScheme name="Datum Plan">{}{}{}{}{}{}{}{}{}{}{}{}</a:clrScheme><a:fontScheme name="Datum Plan"><a:majorFont><a:latin typeface="{f}"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="{f}"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Datum Plan"><a:fillStyleLst>{fills}{fills}{fills}</a:fillStyleLst><a:lnStyleLst>{lns}{lns}{lns}</a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst>{fills}{fills}{fills}</a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"#,
        c("dk1", "000000"), c("lt1", "FFFFFF"), c("dk2", l.dark), c("lt2", l.band), c("accent1", l.series[0]), c("accent2", l.series[1]), c("accent3", l.series[2]), c("accent4", l.series[3]), c("accent5", l.series[4]), c("accent6", l.series[5]), c("hlink", l.accent), c("folHlink", l.muted))
}

const EMPTY_TREE: &str = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;

fn ph(kind: &str, x: i64, y: i64, w: i64, h: i64) -> String {
    format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title Placeholder 1"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="{kind}"/></p:nvPr></p:nvSpPr><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr anchor="b"><a:normAutofit/></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Title</a:t></a:r></a:p></p:txBody></p:sp>"#, xfrm(x, y, w, h))
}

/// The deck as a presentation (.pptx) file's bytes.
pub fn write(d: &Deck) -> Result<Vec<u8>, String> {
    let l = look(&d.look);
    let mut pk = Pkg::default();
    let mut slides = vec![];
    for sl in &d.slides { slides.push(slide(&mut pk, d, sl, l)?) }
    if slides.is_empty() { return Err("The report pack has nothing to show.".into()) }
    let n = slides.len();
    for (i, s) in slides.into_iter().enumerate() {
        pk.add(format!("ppt/slides/slide{}.xml", i + 1), format!(r#"{XML}<p:sld {NS}><p:cSld><p:spTree>{EMPTY_TREE}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#, s.xml));
        let rels: String = s.rels.iter().enumerate().map(|(k, (t, g))| format!(r#"<Relationship Id="rId{}" Type="{t}" Target="{g}"/>"#, k + 1)).collect();
        pk.add(format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#));
        pk.types.push((format!("/ppt/slides/slide{}.xml", i + 1), "application/vnd.openxmlformats-officedocument.presentationml.slide+xml"));
    }
    let f = esc(l.font);
    let lvl = format!(r#"<a:lvl1pPr><a:defRPr sz="1800"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="{f}"/></a:defRPr></a:lvl1pPr>"#, l.text);
    pk.add("ppt/slideMasters/slideMaster1.xml", format!(r#"{XML}<p:sldMaster {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{EMPTY_TREE}{}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/><p:sldLayoutId id="2147483650" r:id="rId2"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="2400" b="1"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="{f}"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle>{lvl}</p:bodyStyle><p:otherStyle>{lvl}</p:otherStyle></p:txStyles></p:sldMaster>"#,
        ph("title", M, e(0.25), W - 2 * M, e(0.6)), l.dark));
    pk.add("ppt/slideMasters/_rels/slideMaster1.xml.rels", format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="{REL}/slideLayout" Target="../slideLayouts/slideLayout2.xml"/><Relationship Id="rId3" Type="{REL}/theme" Target="../theme/theme1.xml"/></Relationships>"#));
    for (k, (kind, name, phk)) in [("title", "Title Slide", "ctrTitle"), ("titleOnly", "Title Only", "title")].iter().enumerate() {
        let (y, h) = if k == 0 { (e(1.9), e(1.3)) } else { (e(0.25), e(0.6)) };
        pk.add(format!("ppt/slideLayouts/slideLayout{}.xml", k + 1), format!(r#"{XML}<p:sldLayout {NS} type="{kind}" preserve="1"><p:cSld name="{name}"><p:spTree>{EMPTY_TREE}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#, ph(phk, M, y, W - 2 * M, h)));
        pk.add(format!("ppt/slideLayouts/_rels/slideLayout{}.xml.rels", k + 1), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#));
    }
    pk.add("ppt/theme/theme1.xml", theme(l));
    let ids: String = (0..n).map(|i| format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 256 + i, i + 2)).collect();
    pk.add("ppt/presentation.xml", format!(r#"{XML}<p:presentation {NS} saveSubsetFonts="1"><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{W}" cy="{H}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#));
    let mut rels = format!(r#"<Relationship Id="rId1" Type="{REL}/slideMaster" Target="slideMasters/slideMaster1.xml"/>"#);
    for i in 0..n { let _ = write!(rels, r#"<Relationship Id="rId{}" Type="{REL}/slide" Target="slides/slide{}.xml"/>"#, i + 2, i + 1); }
    for (k, (t, g)) in [("presProps", "presProps.xml"), ("viewProps", "viewProps.xml"), ("theme", "theme/theme1.xml"), ("tableStyles", "tableStyles.xml")].iter().enumerate() { let _ = write!(rels, r#"<Relationship Id="rId{}" Type="{REL}/{t}" Target="{g}"/>"#, n + 2 + k); }
    pk.add("ppt/_rels/presentation.xml.rels", format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#));
    pk.add("ppt/presProps.xml", format!(r#"{XML}<p:presentationPr {NS}/>"#));
    pk.add("ppt/viewProps.xml", format!(r#"{XML}<p:viewPr {NS}/>"#));
    pk.add("ppt/tableStyles.xml", format!(r#"{XML}<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}"/>"#));
    pk.add("docProps/app.xml", format!(r#"{XML}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Datum Plan</Application><Slides>{n}</Slides></Properties>"#));
    pk.add("docProps/core.xml", format!(r#"{XML}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>Datum Plan</dc:creator></cp:coreProperties>"#, esc(&format!("{} - {}", d.project, d.title))));
    pk.add("_rels/.rels", format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="ppt/presentation.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="{REL}/extended-properties" Target="docProps/app.xml"/></Relationships>"#));
    let p = "application/vnd.openxmlformats-officedocument.presentationml";
    let mut ty = format!(r#"{XML}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Default Extension="gif" ContentType="image/gif"/><Default Extension="svg" ContentType="image/svg+xml"/><Default Extension="xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"/>"#);
    let mut over: Vec<(String, String)> = vec![("/ppt/presentation.xml".into(), format!("{p}.presentation.main+xml")), ("/ppt/slideMasters/slideMaster1.xml".into(), format!("{p}.slideMaster+xml")), ("/ppt/slideLayouts/slideLayout1.xml".into(), format!("{p}.slideLayout+xml")), ("/ppt/slideLayouts/slideLayout2.xml".into(), format!("{p}.slideLayout+xml")),
        ("/ppt/theme/theme1.xml".into(), "application/vnd.openxmlformats-officedocument.theme+xml".into()), ("/ppt/presProps.xml".into(), format!("{p}.presProps+xml")), ("/ppt/viewProps.xml".into(), format!("{p}.viewProps+xml")), ("/ppt/tableStyles.xml".into(), format!("{p}.tableStyles+xml")),
        ("/docProps/core.xml".into(), "application/vnd.openxmlformats-package.core-properties+xml".into()), ("/docProps/app.xml".into(), "application/vnd.openxmlformats-officedocument.extended-properties+xml".into())];
    over.extend(pk.types.iter().map(|(a, b)| (a.clone(), b.to_string())));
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
    let tmp = path.with_extension("pptx.part");
    std::fs::write(&tmp, b).map_err(|x| x.to_string())?;
    std::fs::rename(&tmp, path).map_err(|x| x.to_string())
}
