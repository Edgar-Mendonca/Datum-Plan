//! Presentation (.pptx) writer for report packs: our own Office Open XML, zipped. Charts are native
//! charts with their data in an embedded workbook, tables are native tables, pictures are SVG with
//! a PNG beside them for programs that do not read SVG. Slides use a title placeholder, so the
//! titles show in the outline. With a company template (.pptx, .potx) the slides go on the company's
//! own master and layouts: its title placeholders, its theme colours and fonts, its artwork, our
//! content in the layout's body area (see `Company`).
// Shapes are placed by position and size, so the drawing helpers take them as arguments.
#![allow(clippy::too_many_arguments)]
use super::ooxml::{self, inside, tags, Package, Rel};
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
struct Pkg { parts: Vec<(String, Vec<u8>)>, types: Vec<(String, &'static str)>, media: usize, charts: usize, pre: &'static str, g: Geo,
    /// The charts' look when it is not the slides' (`chart_look`).
    cl: Option<(&'static Look, Option<ooxml::ChartLook>)> }

/// A rectangle: x, y, width, height (EMU).
type R4 = (i64, i64, i64, i64);

/// The slide's size and the footer's line.
struct Geo { w: i64, h: i64, foot_y: i64 }

impl Default for Geo { fn default() -> Self { Geo { w: W, h: H, foot_y: FOOT_Y } } }

/// One slide being written: its shapes, relationships and the next shape id.
struct Sl { xml: String, rels: Vec<(String, String)>, id: u32 }

impl Sl {
    fn new(layout: u8) -> Self { Self::on(format!("../slideLayouts/slideLayout{layout}.xml")) }
    fn on(layout: String) -> Self { Sl { xml: String::new(), rels: vec![(format!("{REL}/slideLayout"), layout)], id: 2 } }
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
    fn media(&mut self, ext: &str, data: Vec<u8>) -> String { self.media += 1; let n = format!("{}image{}.{ext}", self.pre, self.media); self.add(format!("ppt/media/{n}"), data); format!("../media/{n}") }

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
        let n = format!("{}{}", self.pre, self.charts);
        let book = workbook(ch)?;
        self.add(format!("ppt/embeddings/Workbook{n}.xlsx"), book);
        let xml = match &self.cl { Some((cl, cs)) => chart_xml(ch, cl, cs.as_ref()), None => chart_xml(ch, l, None) };
        self.add(format!("ppt/charts/chart{n}.xml"), xml);
        self.add(format!("ppt/charts/_rels/chart{n}.xml.rels"), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/package" Target="../embeddings/Workbook{n}.xlsx"/></Relationships>"#));
        self.types.push((format!("/ppt/charts/chart{n}.xml"), "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"));
        let rid = s.rel("chart", format!("../charts/chart{n}.xml"));
        let id = s.nid();
        let _ = write!(s.xml, r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Chart {id}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="{rid}"/></a:graphicData></a:graphic></p:graphicFrame>"#);
        Ok(())
    }
}

/// The chart's data as a workbook: categories in column A, a series per column after it (and the
/// status-date line's one value after them).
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
    if let Some((m, _, hi, _)) = status_line(ch) {
        let j = ch.series.len() as u16 + 1;
        ws.write_string(0, j, &ch.status).map_err(er)?;
        ws.write_number_with_format(m as u32 + 1, j, hi, &fmt).map_err(er)?;
    }
    for (r, cat) in ch.cats.iter().enumerate() { ws.write_string(r as u32 + 1, 0, cat).map_err(er)?; }
    ws.set_column_width(0, 18).map_err(er)?;
    wb.save_to_buffer().map_err(er)
}

fn col(j: usize) -> String { if j < 26 { ((b'A' + j as u8) as char).to_string() } else { format!("{}{}", (b'A' + (j / 26 - 1) as u8) as char, (b'A' + (j % 26) as u8) as char) } }

/// A series' colour and dash: by its role in the pack's look; in order from the company's chart style
/// (`cs`: its chart's series colours, then its theme's accents), the forecast still dashed.
fn colour(l: &Look, cs: Option<&ooxml::ChartLook>, role: &str, k: usize) -> (String, bool) {
    if let Some(cs) = cs { return (cs.colours.get(k).cloned().unwrap_or_else(|| l.series[k % 6].to_string()), role == "forecast") }
    let (c, d) = match role { "plan" => (l.series[0], false), "actual" | "earned" => (l.series[2], false), "forecast" => (l.series[1], true), "cost" => (l.series[4], false), _ => (l.series[k % 6], false) };
    (c.to_string(), d)
}

/// A value axis from `lo` to `hi` in round steps (from 0 when `zero` and the values allow).
fn nice(lo: f64, hi: f64, zero: bool) -> (f64, f64) {
    let (lo, hi) = if zero { (lo.min(0.0), hi.max(0.0)) } else { (lo, hi) };
    let raw = ((hi - lo) / 5.0).max(hi.abs().max(1.0) * 1e-6);
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw * 0.999).unwrap_or(10.0 * mag);
    let (a, b) = ((lo / step).floor() * step, (hi / step).ceil() * step);
    (a, if b > a { b } else { a + step })
}

/// The status-date line of a time-based chart: the category it stands at, the line group's value axis
/// (fixed so the line spans it) and the series on that axis. None when the chart has no line.
fn status_line(ch: &Chart) -> Option<(usize, f64, f64, Vec<usize>)> {
    let m = ch.mark.filter(|&m| !ch.status.is_empty() && m < ch.cats.len())?;
    let on: Vec<usize> = (0..ch.series.len()).filter(|&j| ch.kind == "line" || (ch.kind == "combo" && ch.series[j].line)).collect();
    if on.is_empty() { return None }
    let vals: Vec<f64> = on.iter().flat_map(|&j| ch.series[j].vals.iter().flatten().copied()).filter(|v| v.is_finite()).collect();
    let (lo, hi) = vals.iter().fold((f64::MAX, f64::MIN), |a, &v| (a.0.min(v), a.1.max(v)));
    let (lo, hi) = if vals.is_empty() { (0.0, 1.0) } else { (lo, hi) };
    let (a, b) = nice(lo, hi, !ch.fmt.contains("yy"));
    Some((m, a, b, on))
}

/// A chart part. `cs`: the company template's chart style (series colours in order, line widths,
/// gridlines, legend place); without it the pack's look. A time-based chart gets the status-date
/// line: one more line series with a single point at the top of its axis and an error bar down to the
/// axis' foot, labelled with its name and left out of the legend (it draws the same in every program
/// that reads charts, not only in one).
pub(crate) fn chart_xml(ch: &Chart, l: &Look, cs: Option<&ooxml::ChartLook>) -> String {
    let n = ch.cats.len();
    let font = l.font;
    let cats = {
        let mut o = format!(r#"<c:cat><c:strRef><c:f>Sheet1!$A$2:$A${}</c:f><c:strCache><c:ptCount val="{n}"/>"#, n + 1);
        for (i, c) in ch.cats.iter().enumerate() { let _ = write!(o, r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, esc(c)); }
        o + "</c:strCache></c:strRef></c:cat>"
    };
    let fmt = if ch.fmt.is_empty() { "General".to_string() } else { ch.fmt.clone() };
    let st = status_line(ch);
    let txt = |sz: i64, c: &str| format!(r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{sz}"><a:solidFill><a:srgbClr val="{c}"/></a:solidFill><a:latin typeface="{}"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#, esc(font));
    let ser = |j: usize, line: bool| {
        let s = &ch.series[j];
        let (c, dash) = colour(l, cs, &s.role, j);
        let mut o = format!(r#"<c:ser><c:idx val="{j}"/><c:order val="{j}"/><c:tx><c:strRef><c:f>Sheet1!${}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>"#, col(j + 1), esc(&s.name));
        if line {
            let w = cs.and_then(|cs| cs.widths.get(j).or(cs.widths.first()).copied().flatten()).unwrap_or(28575);
            let _ = write!(o, r#"<c:spPr><a:ln w="{w}" cap="rnd"><a:solidFill><a:srgbClr val="{c}"/></a:solidFill>{}<a:round/></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker>"#, if dash { r#"<a:prstDash val="dash"/>"# } else { "" });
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
    // The status-date line as a series of its own (see above).
    let status = || {
        let Some((m, lo, hi, _)) = &st else { return String::new() };
        let j = ch.series.len();
        let flag = |v: u8| format!(r#"<c:showLegendKey val="0"/><c:showVal val="0"/><c:showCatName val="0"/><c:showSerName val="{v}"/><c:showPercent val="0"/><c:showBubbleSize val="0"/>"#);
        format!(r#"<c:ser><c:idx val="{j}"/><c:order val="{j}"/><c:tx><c:strRef><c:f>Sheet1!${c0}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:spPr><a:ln><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker><c:dLbls><c:dLbl><c:idx val="{m}"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}<c:dLblPos val="r"/>{}</c:dLbl>{}</c:dLbls><c:errBars><c:errDir val="y"/><c:errBarType val="minus"/><c:errValType val="fixedVal"/><c:noEndCap val="1"/><c:val val="{}"/><c:spPr><a:ln w="15875"><a:solidFill><a:srgbClr val="{bad}"/></a:solidFill><a:prstDash val="dash"/></a:ln></c:spPr></c:errBars>{cats}<c:val><c:numRef><c:f>Sheet1!${c0}$2:${c0}${}</c:f><c:numCache><c:formatCode>{}</c:formatCode><c:ptCount val="{n}"/><c:pt idx="{m}"><c:v>{hi}</c:v></c:pt></c:numCache></c:numRef></c:val><c:smooth val="0"/></c:ser>"#,
            esc(&ch.status), txt(900, l.bad), flag(1), flag(0), hi - lo, n + 1, esc(&fmt), c0 = col(j + 1), bad = l.bad)
    };
    let grid = format!(r#"<c:majorGridlines><c:spPr><a:ln w="6350"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"#, l.line);
    let gridl = cs.and_then(|c| c.grid).unwrap_or(true);
    let axl = format!(r#"<c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln></c:spPr>"#, l.line);
    let cat_ax = |id: u32, cross: u32, pos: &str, del: bool, rev: bool| format!(r#"<c:catAx><c:axId val="{id}"/><c:scaling><c:orientation val="{}"/></c:scaling><c:delete val="{}"/><c:axPos val="{pos}"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="{}"/>{axl}<c:crossAx val="{cross}"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#,
        if rev { "maxMin" } else { "minMax" }, del as u8, if rev { "low" } else { "nextTo" });
    // The value axis the status line stands on is fixed (from its foot to its top), so the line spans it.
    let val_ax = |id: u32, cross: u32, pos: &str, g: bool, crosses: &str, fixed: bool| {
        let scale = match (&st, fixed) { (Some((_, lo, hi, _)), true) => format!(r#"<c:max val="{hi}"/><c:min val="{lo}"/>"#), _ => String::new() };
        format!(r#"<c:valAx><c:axId val="{id}"/><c:scaling><c:orientation val="minMax"/>{scale}</c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>{}<c:numFmt formatCode="{}" sourceLinked="0"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:spPr><a:ln><a:noFill/></a:ln></c:spPr><c:crossAx val="{cross}"/><c:crosses val="{crosses}"/><c:crossBetween val="between"/></c:valAx>"#,
            if g && gridl { grid.as_str() } else { "" }, esc(&fmt))
    };
    let bars = |js: &[usize], dir: &str, group: &str, a: u32, b: u32| {
        let mut o = format!(r#"<c:barChart><c:barDir val="{dir}"/><c:grouping val="{group}"/><c:varyColors val="0"/>"#);
        for &j in js { o += &ser(j, false) }
        let _ = write!(o, r#"<c:gapWidth val="60"/>{}<c:axId val="{a}"/><c:axId val="{b}"/></c:barChart>"#, if group == "stacked" { r#"<c:overlap val="100"/>"# } else { r#"<c:overlap val="-10"/>"# });
        o
    };
    let lines = |js: &[usize], a: u32, b: u32| {
        let mut o = r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>"#.to_string();
        for &j in js { o += &ser(j, true) }
        o += &status();
        let _ = write!(o, r#"<c:marker val="1"/><c:axId val="{a}"/><c:axId val="{b}"/></c:lineChart>"#);
        o
    };
    let all: Vec<usize> = (0..ch.series.len()).collect();
    let plot = match ch.kind.as_str() {
        "bar" | "stacked" => bars(&all, "col", if ch.kind == "stacked" { "stacked" } else { "clustered" }, 1, 2) + &cat_ax(1, 2, "b", false, false) + &val_ax(2, 1, "l", true, "autoZero", false),
        "hbar" => bars(&all, "bar", "clustered", 1, 2) + &cat_ax(1, 2, "l", false, true) + &val_ax(2, 1, "b", true, "autoZero", false),
        "combo" => {
            let (b, li): (Vec<usize>, Vec<usize>) = all.iter().partition(|&&j| !ch.series[j].line);
            bars(&b, "col", "clustered", 1, 2) + &lines(&li, 3, 4) + &cat_ax(1, 2, "b", false, false) + &val_ax(2, 1, "l", true, "autoZero", false) + &cat_ax(3, 4, "b", true, false) + &val_ax(4, 3, "r", false, "max", true)
        }
        _ => lines(&all, 1, 2) + &cat_ax(1, 2, "b", false, false) + &val_ax(2, 1, "l", true, "autoZero", true),
    };
    let head = if ch.title.is_empty() { r#"<c:autoTitleDeleted val="1"/>"#.to_string() } else {
        format!(r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1100" b="0"/></a:pPr><a:r><a:rPr lang="en-US" sz="1100" b="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>"#, l.muted, esc(&ch.title))
    };
    let pos = cs.and_then(|c| c.legend.clone()).unwrap_or_else(|| "b".into());
    let legend = if pos == "none" { String::new() } else {
        let hide = if st.is_some() { format!(r#"<c:legendEntry><c:idx val="{}"/><c:delete val="1"/></c:legendEntry>"#, ch.series.len()) } else { String::new() };
        format!(r#"<c:legend><c:legendPos val="{pos}"/>{hide}<c:overlay val="0"/></c:legend>"#)
    };
    format!(r#"{XML}<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{REL}"><c:date1904 val="0"/><c:roundedCorners val="0"/><c:chart>{head}<c:plotArea><c:layout/>{plot}</c:plotArea>{legend}<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}<c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData></c:chartSpace>"#, txt(1000, l.text))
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
fn footer(s: &mut Sl, d: &Deck, l: &Look, g: &Geo) {
    let (w, y) = (g.w, g.foot_y);
    rect(s, M, y, w - 2 * M, 9525, l.line);
    sp(s, "Footer", M, y + e(0.04), w - 2 * M - e(1.0), e(0.3), "", "", "t", &para("l", &run(&foot_text(d), 9.0, false, l.muted, l.font), 9.0));
    let num = format!(r#"<a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="slidenum">{}<a:t>‹#›</a:t></a:fld>"#, rpr(9.0, false, l.muted, l.font));
    sp(s, "Slide number", w - M - e(1.0), y + e(0.04), e(1.0), e(0.3), "", "", "t", &para("r", &num, 9.0));
}

fn foot_text(d: &Deck) -> String { [d.project.as_str(), d.title.as_str(), d.status.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  ") }
fn who(d: &Deck) -> String { [d.code.as_str(), d.client.as_str(), d.company.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  ") }

/// Plain paragraphs that take the placeholder's own formatting (a company layout's).
fn plain(lines: &[&str]) -> String { lines.iter().map(|t| format!(r#"<a:p><a:r><a:rPr lang="en-US" dirty="0"/><a:t>{}</a:t></a:r></a:p>"#, esc(t))).collect() }

/// A shape on one of the layout's placeholders (its position and look come from the layout unless `at` is given).
fn ph_sp(s: &mut Sl, ty: &str, idx: &str, at: Option<R4>, paras: &str) {
    let id = s.nid();
    let idx = if idx.is_empty() || idx == "0" { String::new() } else { format!(r#" idx="{idx}""#) };
    let _ = write!(s.xml, r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{ty} {id}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="{ty}"{idx}/></p:nvPr></p:nvSpPr><p:spPr>{}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{}</p:txBody></p:sp>"#,
        at.map_or(String::new(), |(x, y, w, h)| xfrm(x, y, w, h)), if paras.is_empty() { r#"<a:p><a:endParaRPr lang="en-US" dirty="0"/></a:p>"# } else { paras });
}

/// A slide on a company layout: its title placeholder, the line under it, the content in the body area, and the footer placeholders.
fn company_slide(pk: &mut Pkg, d: &Deck, sl: &Slide, l: &Look, co: &Company) -> Result<Sl, String> {
    match sl.kind.as_str() {
        "title" => {
            let lay = co.title.as_ref().unwrap_or(&co.content);
            let mut s = Sl::on(co.target(lay));
            ph_sp(&mut s, if lay.ty == "title" { "ctrTitle" } else { "title" }, "", lay.title.is_none().then(|| co.title_rect(lay)), &plain(&[&d.project]));
            let status = format!("{} {}", d.word("Status date"), d.status);
            let w = who(d);
            let lines: Vec<&str> = [d.subtitle.as_str(), status.as_str(), w.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
            match &lay.sub {
                Some((ty, idx)) => ph_sp(&mut s, ty, idx, None, &plain(&lines)),
                None => { let (x, y, w, _) = co.title_rect(lay); sp(&mut s, "Subtitle", x, y + co.title_rect(lay).3 + e(0.1), w, e(1.4), "", "", "t", &lines.iter().map(|t| para("l", &run(t, 16.0, false, l.text, l.font), 16.0)).collect::<String>()) }
            }
            for (i, lg) in d.logos.iter().enumerate() { pk.logo(&mut s, lg, e(0.6) + i as i64 * e(2.2), pk.g.h - e(1.3), e(1.8), e(0.8)) }
            place(pk, d, &mut s, l, co, lay)?;
            Ok(s)
        }
        kind => {
            let lay = if kind == "heading" { co.section.as_ref().unwrap_or(&co.content) } else { &co.content };
            let mut s = Sl::on(co.target(lay));
            ph_sp(&mut s, "title", "", lay.title.is_none().then(|| co.title_rect(lay)), &plain(&[&sl.title]));
            let (x, mut y, w, mut h) = co.body_rect(lay);
            if kind == "heading" {
                match (&lay.sub, sl.sub.is_empty()) {
                    (_, true) => {}
                    (Some((ty, idx)), _) => ph_sp(&mut s, ty, idx, None, &plain(&[&sl.sub])),
                    (None, _) => sp(&mut s, "Subtitle", x, y, w, e(1.0), "", "", "t", &para("l", &run(&sl.sub, 18.0, false, l.muted, l.font), 18.0)),
                }
            } else {
                if !sl.sub.is_empty() {
                    sp(&mut s, "Subtitle", x, y, w, e(0.3), "", "", "ctr", &para("l", &run(&sl.sub, 11.0, false, l.muted, l.font), 11.0));
                    (y, h) = (y + e(0.35), h - e(0.35));
                }
                body(pk, &mut s, &sl.blocks, l, x, y, w, h)?;
            }
            if lay.num.is_none() && lay.ftr.is_none() { footer(&mut s, d, l, &pk.g) }
            if let Some(i) = &lay.ftr { ph_sp(&mut s, "ftr", i, None, &plain(&[&foot_text(d)])) }
            if let Some(i) = &lay.num { ph_sp(&mut s, "sldNum", i, None, r#"<a:p><a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:rPr lang="en-US"/><a:t>‹#›</a:t></a:fld></a:p>"#) }
            place(pk, d, &mut s, l, co, lay)?;
            Ok(s)
        }
    }
}

/// The items whose placeholder stands alone in the layout's text boxes, drawn where the box is (else in the body area).
fn place(pk: &mut Pkg, d: &Deck, s: &mut Sl, l: &Look, co: &Company, lay: &Lay) -> Result<(), String> {
    for (name, at) in &lay.items {
        let Some((_, bl)) = d.placed.iter().find(|p| p.0 == *name) else { continue };
        let (x, y, w, h) = at.unwrap_or_else(|| co.body_rect(lay));
        body(pk, s, bl, l, x, y, w, h)?;
    }
    Ok(())
}

fn slide(pk: &mut Pkg, d: &Deck, sl: &Slide, l: &Look, co: Option<&Company>) -> Result<Sl, String> {
    if let Some(co) = co { return company_slide(pk, d, sl, l, co) }
    match sl.kind.as_str() {
        "title" => {
            let mut s = Sl::new(1);
            rect(&mut s, 0, 0, e(0.32), H, l.accent);
            rect(&mut s, e(0.32), 0, W - e(0.32), e(0.08), l.accent);
            title(&mut s, "ctrTitle", &d.project, e(0.9), e(1.9), W - e(1.8), e(1.3), 36.0, l.dark, l.font);
            let mut p = para("l", &run(&d.subtitle, 22.0, false, l.accent, l.font), 22.0);
            p += &para("l", &run(&format!("{} {}", d.word("Status date"), d.status), 16.0, false, l.text, l.font), 16.0);
            let who = who(d);
            if !who.is_empty() { p += &para("l", &run(&who, 14.0, false, l.muted, l.font), 14.0) }
            sp(&mut s, "Subtitle", e(0.9), e(3.3), W - e(1.8), e(1.6), "", "", "t", &p);
            for (i, lg) in d.logos.iter().enumerate() { pk.logo(&mut s, lg, e(0.9) + i as i64 * e(2.4), e(5.4), e(2.0), e(0.9)) }
            Ok(s)
        }
        "heading" => {
            let mut s = Sl::new(2);
            rect(&mut s, 0, 0, W, H, l.band);
            rect(&mut s, M, e(3.55), e(1.2), e(0.06), l.accent);
            title(&mut s, "title", &sl.title, M, e(2.2), W - 2 * M, e(1.3), 34.0, l.dark, l.font);
            if !sl.sub.is_empty() { sp(&mut s, "Subtitle", M, e(3.75), W - 2 * M, e(1.2), "", "", "t", &para("l", &run(&sl.sub, 18.0, false, l.muted, l.font), 18.0)) }
            footer(&mut s, d, l, &Geo::default());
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
            footer(&mut s, d, l, &Geo::default());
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

// ---------- a company template ----------

/// One of the company's layouts: its part, its title and body placeholders (position when the
/// layout or the master gives one), the subtitle placeholder (type, idx), the footer and slide number placeholders.
#[derive(Clone, Debug, Default)]
struct Lay { part: String, ty: String, title: Option<R4>, body: Option<R4>, sub: Option<(String, String)>, num: Option<String>, ftr: Option<String>,
    /// Items whose placeholder ({S-Curve}) is alone in one of the layout's text boxes, with the box's place.
    items: Vec<(String, Option<R4>)> }

/// The item placeholders that stand alone in a paragraph of a layout's text, each with the place of its shape.
fn alone_items(xml: &str) -> Vec<(String, Option<R4>)> {
    let found: Vec<(usize, usize, String)> = ooxml::alone(xml).into_iter().filter(|a| crate::pack::ph::kind_of(&a.2).is_some()).collect();
    if found.is_empty() { return vec![] }
    let ts = tags(xml).unwrap_or_default();
    found.into_iter().map(|(a, b, n)| {
        let at = ts.iter().enumerate().rfind(|(_, t)| t.name == "p:sp" && t.at < a && t.end >= b).and_then(|(i, _)| {
            let ins = inside(&ts, i);
            let num = |x: Option<&str>| x.and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            let (o, x) = (ins.iter().find(|x| x.name == "a:off")?, ins.iter().find(|x| x.name == "a:ext" && x.attr("cx").is_some())?);
            Some((num(o.attr("x")), num(o.attr("y")), num(x.attr("cx")), num(x.attr("cy")))).filter(|r| r.2 > 0 && r.3 > 0)
        });
        (n, at)
    }).collect()
}

/// A company presentation template read for writing: the parts copied from it (master, layouts,
/// theme, their pictures; never its own slides), the slide size, the layouts the slides go on,
/// the look its theme gives, what was used and what the built-in look supplies.
pub(crate) struct Company {
    pkg: Package,
    pres: String,
    keep: Vec<String>,
    w: i64,
    h: i64,
    master_title: Option<R4>,
    master_body: Option<R4>,
    title: Option<Lay>,
    content: Lay,
    section: Option<Lay>,
    pub look: &'static Look,
    pub used: Vec<String>,
    pub missing: Vec<String>,
    /// The {placeholders} typed in the master's and layouts' own text, and the item placeholders alone in a layout's text box.
    pub names: Vec<String>,
    pub alone: Vec<String>,
    /// The style of the template's first chart, when it has one.
    pub chart: Option<ooxml::ChartLook>,
}

/// The placeholders of a master or layout: type, idx and position (when the part gives one).
fn placeholders(xml: &str) -> Vec<(String, String, Option<R4>)> {
    let Ok(ts) = tags(xml) else { return vec![] };
    let mut out = vec![];
    for (i, t) in ts.iter().enumerate() {
        if t.name != "p:sp" { continue }
        let ins = inside(&ts, i);
        let Some(ph) = ins.iter().find(|x| x.name == "p:ph") else { continue };
        let num = |x: Option<&str>| x.and_then(|v| v.parse::<i64>().ok());
        let off = ins.iter().find(|x| x.name == "a:off");
        let ext = ins.iter().find(|x| x.name == "a:ext" && x.attr("cx").is_some());
        let at = match (off, ext) { (Some(o), Some(x)) => Some((num(o.attr("x")).unwrap_or(0), num(o.attr("y")).unwrap_or(0), num(x.attr("cx")).unwrap_or(0), num(x.attr("cy")).unwrap_or(0))).filter(|r| r.2 > 0 && r.3 > 0), _ => None };
        out.push((ph.attr("type").unwrap_or("obj").to_string(), ph.attr("idx").unwrap_or("0").to_string(), at));
    }
    out
}

impl Company {
    /// Reads a .pptx or .potx; an error says why it cannot be used.
    pub(crate) fn read(b: &[u8]) -> Result<Company, String> {
        let pkg = Package::read(b)?;
        let pres = pkg.main().ok_or(ooxml::DAMAGED)?;
        let px = pkg.text(&pres).unwrap_or_default();
        let ts = tags(&px)?;
        if !ts.first().is_some_and(|t| t.name == "p:presentation") || !px.contains("<p:sldSz") { return Err("That file is not a presentation (.pptx, .potx).".into()) }
        let sz = ts.iter().find(|t| t.name == "p:sldSz");
        let dim = |k: &str, d: i64| sz.and_then(|t| t.attr(k)).and_then(|v| v.parse::<i64>().ok()).filter(|v| (914_400..=51_206_400).contains(v)).unwrap_or(d);
        let (w, h) = (dim("cx", W), dim("cy", H));
        let master = pkg.rels(&pres).into_iter().find(|r| r.kind() == "slideMaster" && pkg.get(&r.target).is_some()).ok_or("The presentation has no slide master.")?.target;
        let mx = pkg.text(&master).unwrap_or_default();
        let mph = placeholders(&mx);
        let find = |ph: &[(String, String, Option<R4>)], tys: &[&str]| ph.iter().filter(|p| tys.contains(&p.0.as_str())).filter_map(|p| p.2).max_by_key(|r| r.2 * r.3);
        let master_title = find(&mph, &["title", "ctrTitle"]);
        let master_body = find(&mph, &["body", "obj"]);
        let mut lays = vec![];
        for r in pkg.rels(&master).into_iter().filter(|r| r.kind() == "slideLayout") {
            let Some(x) = pkg.text(&r.target) else { continue };
            let ty = tags(&x).ok().and_then(|t| t.first().and_then(|t| t.attr("type")).map(str::to_string)).unwrap_or_else(|| "cust".into());
            let ph = placeholders(&x);
            let first = |tys: &[&str]| ph.iter().find(|p| tys.contains(&p.0.as_str())).map(|p| p.1.clone());
            lays.push(Lay {
                part: r.target.clone(), title: find(&ph, &["title", "ctrTitle"]), body: find(&ph, &["body", "obj"]),
                sub: ph.iter().find(|p| p.0 == "subTitle").or_else(|| ph.iter().filter(|p| matches!(p.0.as_str(), "body" | "obj")).max_by_key(|p| p.2.map_or(0, |r| r.2 * r.3))).map(|p| (p.0.clone(), p.1.clone())),
                num: first(&["sldNum"]), ftr: first(&["ftr"]), items: alone_items(&x), ty,
            });
        }
        let has_title = |l: &&Lay| ph_title(&pkg, l);
        let by = |t: &str| lays.iter().filter(has_title).find(|l| l.ty == t).cloned();
        let content = by("titleOnly").or_else(|| by("obj")).or_else(|| by("tx")).or_else(|| lays.iter().filter(has_title).find(|l| l.ty != "title").cloned()).or_else(|| lays.first().cloned()).ok_or("The presentation's master has no layouts.")?;
        let (title, section) = (by("title"), by("secHead"));
        let theme = pkg.rels(&master).into_iter().find(|r| r.kind() == "theme").and_then(|r| pkg.text(&r.target)).and_then(|x| ooxml::Theme::read(&x));
        let keep = pkg.reach(&pres, &["slide"]);
        let mut used = vec!["slide master".to_string()]; // i18n
        let n = 1 + title.is_some() as usize + section.as_ref().is_some_and(|s| s.part != content.part) as usize;
        used.push(if n == 1 { "1 layout".into() } else { format!("{n} layouts") }); // i18n
        let mut missing = vec![];
        match &theme {
            Some(t) => { if !t.minor.is_empty() { used.push("theme fonts".into()) }; if !t.colours.is_empty() { used.push("theme colours".into()) } } // i18n
            None => missing.push("no theme, built-in colours and font used".into()), // i18n
        }
        let art = std::iter::once(&master).chain(lays.iter().map(|l| &l.part)).any(|p| pkg.text(p).is_some_and(|x| x.contains("<a:blip ") || x.contains("<p:pic>")));
        if art { used.push("logo and artwork".into()) } // i18n
        if title.is_none() { missing.push("no title slide layout, the content layout used".into()) } // i18n
        let names = std::iter::once(&master).chain(lays.iter().map(|l| &l.part)).flat_map(|p| ooxml::xml_names(&pkg.text(p).unwrap_or_default())).collect();
        let mut alone: Vec<String> = vec![];
        for l in std::iter::once(&content).chain(title.iter()).chain(section.iter()) { for (n, _) in &l.items { if !alone.contains(n) { alone.push(n.clone()) } } }
        let chart = ooxml::ChartLook::read(&pkg, theme.as_ref());
        if chart.is_some() { used.push("chart style".into()) } // i18n
        Ok(Company { look: crate::pack::own_look(theme.as_ref()), pkg, pres, keep, w, h, master_title, master_body, title, content, section, used, missing, names, alone, chart })
    }

    /// The layout as a slide's relationship target.
    fn target(&self, l: &Lay) -> String { l.part.strip_prefix("ppt/").map_or_else(|| format!("/{}", l.part), |p| format!("../{p}")) }
    fn fallback_title(&self) -> R4 { (M, e(0.3), self.w - 2 * M, e(0.8)) }
    fn title_rect(&self, l: &Lay) -> R4 { l.title.or(self.master_title).unwrap_or_else(|| self.fallback_title()) }
    /// The area our content goes in: the layout's body placeholder, else the master's, else under the title.
    fn body_rect(&self, l: &Lay) -> R4 {
        if let Some(r) = l.body.or(self.master_body) { return r }
        let t = self.title_rect(l);
        let y = t.1 + t.3 + e(0.2);
        (t.0, y, t.2, (self.h - y - e(0.7)).max(e(1.0)))
    }
}

/// Whether a layout (or its master) has a title placeholder for the slide's title.
fn ph_title(pkg: &Package, l: &Lay) -> bool { l.title.is_some() || pkg.text(&l.part).is_some_and(|x| x.contains(r#"type="title""#) || x.contains(r#"type="ctrTitle""#)) }

/// A prefix for the parts and relationship ids we add beside a company template's, one it uses
/// nowhere (a template written by Datum Plan itself already has "dp" parts).
pub(crate) fn free_prefix(pkg: &Package, rels: &[Rel]) -> &'static str {
    ["dp", "dq", "dr", "dv", "dw", "dx", "dy", "dz"].into_iter().find(|p| !pkg.parts.iter().any(|x| x.0.to_ascii_lowercase().contains(p)) && !rels.iter().any(|r| r.id.to_ascii_lowercase().starts_with(&format!("rid{p}")))).unwrap_or("dpdatum")
}

/// The XML of a package's [Content_Types].xml from its defaults and overrides.
pub(crate) fn content_types(defaults: &[(String, String)], overrides: &[(String, String)]) -> String {
    let mut ty = format!(r#"{XML}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#);
    for (a, b) in defaults { let _ = write!(ty, r#"<Default Extension="{}" ContentType="{}"/>"#, esc(a), esc(b)); }
    for (a, b) in overrides { let _ = write!(ty, r#"<Override PartName="/{}" ContentType="{}"/>"#, esc(a.trim_start_matches('/')), esc(b)); }
    ty + "</Types>"
}

/// Our own defaults (by extension) added to a template's, without repeating an extension.
pub(crate) const DEFAULTS: [(&str, &str); 7] = [("rels", "application/vnd.openxmlformats-package.relationships+xml"), ("xml", "application/xml"), ("png", "image/png"), ("jpeg", "image/jpeg"), ("gif", "image/gif"), ("svg", "image/svg+xml"), ("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")];

/// A relationships part from its relationships.
pub(crate) fn rels_xml(rels: &[Rel]) -> String { format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#, rels.iter().map(Rel::xml).collect::<String>()) }

/// The parts copied from a company template (each with its relationships, less those to parts not
/// copied), the {placeholders} in `fill_in` parts filled; with the template's content types for them.
pub(crate) fn copy_parts(pkg: &Package, keep: &[String], fill_in: &dyn Fn(&str) -> bool, vals: &mut dyn FnMut(&str) -> Option<String>, out: &mut Vec<(String, Vec<u8>)>, types: &mut Vec<(String, String)>) {
    for k in keep {
        let Some(b) = pkg.get(k) else { continue };
        if fill_in(k) { out.push((k.clone(), ooxml::fill_xml(&pkg.text(k).unwrap_or_default(), vals).into_bytes())) } else { out.push((k.clone(), b.to_vec())) }
        let rels: Vec<Rel> = pkg.rels(k).into_iter().filter(|r| r.external || keep.iter().any(|x| x.eq_ignore_ascii_case(&r.target))).collect();
        if pkg.get(&ooxml::rels_name(k)).is_some() { out.push((ooxml::rels_name(k), rels_xml(&rels).into_bytes())) }
        if let Some(o) = pkg.overrides.iter().find(|o| o.0.eq_ignore_ascii_case(k)) { types.push(o.clone()) }
    }
}

/// The charts' look with a company template (its look, `own`, and chart style, `cs`): the company's
/// (theme colours in order, its fonts, its chart part's style) unless the pack asks for its own look.
pub(crate) fn chart_look(d: &Deck, own: &'static Look, cs: &Option<ooxml::ChartLook>) -> (&'static Look, Option<ooxml::ChartLook>) {
    if d.chart_own { (own, Some(cs.clone().unwrap_or_default())) } else { (look(&d.look), None) }
}

/// The deck's {placeholder} values as a lookup for the template's own text.
pub(crate) fn lookup(d: &Deck) -> impl FnMut(&str) -> Option<String> + '_ { move |n: &str| crate::pack::ph::value_of(&d.vals, n) }

/// Zips the parts with their content types first.
pub(crate) fn zipped(types: &str, parts: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let er = |x: zip::result::ZipError| x.to_string();
    z.start_file("[Content_Types].xml", opt).map_err(er)?;
    z.write_all(types.as_bytes()).map_err(|x| x.to_string())?;
    for (name, data) in parts {
        z.start_file(name.as_str(), opt).map_err(er)?;
        z.write_all(data).map_err(|x| x.to_string())?;
    }
    Ok(z.finish().map_err(er)?.into_inner())
}

const CORE_TYPE: &str = "application/vnd.openxmlformats-package.core-properties+xml";
const APP_TYPE: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";

/// The package's own relationships and properties (title, creator), shared by both writers.
pub(crate) fn props(d: &Deck, main: &str, app_extra: &str) -> Vec<(String, Vec<u8>)> {
    vec![
        ("docProps/app.xml".into(), format!(r#"{XML}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Datum Plan</Application>{app_extra}</Properties>"#).into_bytes()),
        ("docProps/core.xml".into(), format!(r#"{XML}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>Datum Plan</dc:creator></cp:coreProperties>"#, esc(&format!("{} - {}", d.project, d.title))).into_bytes()),
        ("_rels/.rels".into(), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="{main}"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="{REL}/extended-properties" Target="docProps/app.xml"/></Relationships>"#).into_bytes()),
    ]
}

/// The template's defaults with ours added for extensions it has no type for.
pub(crate) fn defaults(pkg: &Package) -> Vec<(String, String)> {
    let mut d = pkg.defaults.clone();
    for (e, t) in DEFAULTS { if !d.iter().any(|x| x.0.eq_ignore_ascii_case(e)) { d.push((e.into(), t.into())) } }
    d
}

/// The deck as a presentation (.pptx) file's bytes: on the company's master when the pack has a
/// presentation style that can be read (else, and for what it lacks, the built-in look).
pub fn write(d: &Deck) -> Result<Vec<u8>, String> {
    let co = d.style("pptx").and_then(|b| Company::read(b).ok());
    let l = co.as_ref().map_or_else(|| look(&d.look), |c| c.look);
    let mut pk = Pkg::default();
    if let Some(c) = &co { pk.pre = free_prefix(&c.pkg, &c.pkg.rels(&c.pres)); pk.g = Geo { w: c.w, h: c.h, foot_y: c.h - 420_000 }; pk.cl = Some(chart_look(d, c.look, &c.chart)) }
    let mut slides = vec![];
    for sl in &d.slides { slides.push(slide(&mut pk, d, sl, l, co.as_ref())?) }
    if slides.is_empty() { return Err("The report pack has nothing to show.".into()) }
    let n = slides.len();
    let p = "application/vnd.openxmlformats-officedocument.presentationml";
    for (i, s) in slides.into_iter().enumerate() {
        pk.add(format!("ppt/slides/slide{}.xml", i + 1), format!(r#"{XML}<p:sld {NS}><p:cSld><p:spTree>{EMPTY_TREE}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#, s.xml));
        let rels: String = s.rels.iter().enumerate().map(|(k, (t, g))| format!(r#"<Relationship Id="rId{}" Type="{t}" Target="{g}"/>"#, k + 1)).collect();
        pk.add(format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#));
        pk.types.push((format!("/ppt/slides/slide{}.xml", i + 1), "application/vnd.openxmlformats-officedocument.presentationml.slide+xml"));
    }
    if let Some(c) = &co {
        // The company's parts (its own slides left out), its presentation part with our slides in its list.
        let mut parts = vec![];
        let mut types = vec![];
        let mut vals = lookup(d);
        copy_parts(&c.pkg, &c.keep, &|k: &str| k.contains("slideMasters/") || k.contains("slideLayouts/"), &mut vals, &mut parts, &mut types);
        // An item placeholder alone in a layout's text box: the box is left empty, the item drawn on the slides there.
        let placed: Vec<String> = d.placed.iter().map(|p| p.0.clone()).collect();
        if !placed.is_empty() { for p in parts.iter_mut().filter(|p| p.0.contains("slideLayouts/") && !p.0.ends_with(".rels")) { p.1 = ooxml::clear_alone(&String::from_utf8_lossy(&p.1), &placed).into_bytes() } }
        let px = c.pkg.text(&c.pres).unwrap_or_default();
        let ts = tags(&px)?;
        let mut cut: Vec<(usize, usize)> = ts.iter().enumerate().filter(|(i, t)| matches!(t.name.as_str(), "p:sldIdLst" | "p:custShowLst") || t.name == "p:ext" && inside(&ts, *i).iter().any(|x| x.is("sectionLst"))).map(|(_, t)| (t.at, t.end)).collect();
        cut.sort();
        cut.dedup_by(|b, a| b.0 < a.1);
        let mut x = px.clone();
        for (a, b) in cut.into_iter().rev() { x.replace_range(a..b, "") }
        let ids: String = (0..n).map(|i| format!(r#"<p:sldId id="{}" r:id="rId{}{}"/>"#, 256 + i, pk.pre, i + 1)).collect();
        let at = x.find("<p:sldSz").ok_or(ooxml::DAMAGED)?;
        x.insert_str(at, &format!("<p:sldIdLst>{ids}</p:sldIdLst>"));
        if !x[..at].contains("xmlns:r=") { x = x.replacen("<p:presentation ", &format!(r#"<p:presentation xmlns:r="{REL}" "#), 1) }
        parts.push((c.pres.clone(), x.into_bytes()));
        let dir = c.pres.rsplit_once('/').map_or("", |d| d.0);
        let mut rels: Vec<Rel> = c.pkg.rels(&c.pres).into_iter().filter(|r| r.kind() != "slide" && (r.external || c.keep.iter().any(|k| k.eq_ignore_ascii_case(&r.target)))).collect();
        let up = if dir.is_empty() { String::new() } else { dir.split('/').map(|_| "../").collect() };
        rels.extend((0..n).map(|i| Rel { id: format!("rId{}{}", pk.pre, i + 1), ty: format!("{REL}/slide"), target: String::new(), raw: format!("{up}ppt/slides/slide{}.xml", i + 1), external: false }));
        parts.push((ooxml::rels_name(&c.pres), rels_xml(&rels).into_bytes()));
        types.retain(|t| !t.0.eq_ignore_ascii_case(&c.pres));
        types.push((c.pres.clone(), format!("{p}.presentation.main+xml")));
        types.extend(pk.types.iter().map(|(a, b)| (a.trim_start_matches('/').to_string(), b.to_string())));
        types.extend([("docProps/core.xml".to_string(), CORE_TYPE.to_string()), ("docProps/app.xml".into(), APP_TYPE.into())]);
        parts.extend(pk.parts);
        parts.extend(props(d, &c.pres, &format!("<Slides>{n}</Slides>")));
        return zipped(&content_types(&defaults(&c.pkg), &types), &parts);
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
    pk.parts.extend(props(d, "ppt/presentation.xml", &format!("<Slides>{n}</Slides>")));
    let mut over: Vec<(String, String)> = vec![("ppt/presentation.xml".into(), format!("{p}.presentation.main+xml")), ("ppt/slideMasters/slideMaster1.xml".into(), format!("{p}.slideMaster+xml")), ("ppt/slideLayouts/slideLayout1.xml".into(), format!("{p}.slideLayout+xml")), ("ppt/slideLayouts/slideLayout2.xml".into(), format!("{p}.slideLayout+xml")),
        ("ppt/theme/theme1.xml".into(), "application/vnd.openxmlformats-officedocument.theme+xml".into()), ("ppt/presProps.xml".into(), format!("{p}.presProps+xml")), ("ppt/viewProps.xml".into(), format!("{p}.viewProps+xml")), ("ppt/tableStyles.xml".into(), format!("{p}.tableStyles+xml")),
        ("docProps/core.xml".into(), CORE_TYPE.into()), ("docProps/app.xml".into(), APP_TYPE.into())];
    over.extend(pk.types.iter().map(|(a, b)| (a.trim_start_matches('/').to_string(), b.to_string())));
    let defs: Vec<(String, String)> = DEFAULTS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    zipped(&content_types(&defs, &over), &pk.parts)
}

/// Writes the deck to `path` (through a temporary file, so a failed write leaves no half file).
pub fn save(path: &std::path::Path, d: &Deck) -> Result<(), String> {
    let b = write(d)?;
    let tmp = path.with_extension("pptx.part");
    std::fs::write(&tmp, b).map_err(|x| x.to_string())?;
    std::fs::rename(&tmp, path).map_err(|x| x.to_string())
}
