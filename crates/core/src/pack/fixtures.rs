//! Small company templates for the tests, made here for a made-up "Example Co.": a presentation
//! (4:3, a master with a logo and a {Project} text, title / title-only / section layouts, its own
//! theme, one slide of its own) and a document (Letter page, its own styles with a heading id that
//! is not the usual one, a table style, a header with a logo and placeholders, a footer, a title page).
use std::io::Write as _;

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const X: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NSP: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const NSW: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" mc:Ignorable="w14""#;

pub(crate) fn zip(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    for (n, b) in parts { z.start_file(*n, opt).unwrap(); z.write_all(b).unwrap(); }
    z.finish().unwrap().into_inner()
}

fn rels(list: &[(&str, &str, &str)]) -> Vec<u8> {
    format!(r#"{X}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#, list.iter().map(|(i, t, g)| format!(r#"<Relationship Id="{i}" Type="{R}/{t}" Target="{g}"/>"#)).collect::<String>()).into_bytes()
}

pub(crate) fn theme() -> Vec<u8> {
    let c = |n: &str, v: &str| format!(r#"<a:{n}><a:srgbClr val="{v}"/></a:{n}>"#);
    format!(r#"{X}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Example Co."><a:themeElements><a:clrScheme name="Example Co."><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>{}{}{}{}{}{}{}{}{}{}</a:clrScheme><a:fontScheme name="Example Co."><a:majorFont><a:latin typeface="Georgia"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Verdana"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Example Co."><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"#,
        c("dk2", "1F2A44"), c("lt2", "EEECE1"), c("accent1", "7A1F5C"), c("accent2", "D98E04"), c("accent3", "2F6B4F"), c("accent4", "3B5BA5"), c("accent5", "B03A2E"), c("accent6", "6C6C6C"), c("hlink", "3B5BA5"), c("folHlink", "6C6C6C")).into_bytes()
}

fn png() -> Vec<u8> { crate::io::table::unbase64(PNG).unwrap() }

fn ph(id: u32, ty: &str, idx: &str, at: Option<(i64, i64, i64, i64)>, text: &str) -> String {
    let idx = if idx.is_empty() { String::new() } else { format!(r#" idx="{idx}""#) };
    let xf = at.map_or(String::new(), |(x, y, w, h)| format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>"#));
    format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{ty} {id}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="{ty}"{idx}/></p:nvPr></p:nvSpPr><p:spPr>{xf}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"#)
}

const TREE: &str = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;

/// The presentation template (`potx`: saved as a template, with that content type).
pub(crate) fn pptx(potx: bool) -> Vec<u8> {
    let p = "application/vnd.openxmlformats-officedocument.presentationml";
    let main = if potx { "template.main+xml" } else { "presentation.main+xml" };
    let types = format!(r#"{X}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="PNG" ContentType="image/png"/><Override PartName="/ppt/presentation.xml" ContentType="{p}.{main}"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{p}.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{p}.slideLayout+xml"/><Override PartName="/ppt/slideLayouts/slideLayout2.xml" ContentType="{p}.slideLayout+xml"/><Override PartName="/ppt/slideLayouts/slideLayout3.xml" ContentType="{p}.slideLayout+xml"/><Override PartName="/ppt/slides/slide1.xml" ContentType="{p}.slide+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#);
    let pres = format!(r#"{X}<p:presentation {NSP}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst><p:sldSz cx="9144000" cy="6858000" type="screen4x3"/><p:notesSz cx="6858000" cy="9144000"/><p:custShowLst><p:custShow name="Short" id="0"><p:sldLst><p:sld r:id="rId2"/></p:sldLst></p:custShow></p:custShowLst></p:presentation>"#);
    let logo = r#"<p:pic><p:nvPicPr><p:cNvPr id="9" name="Example Co. logo"/><p:cNvPicPr/><p:nvPr userDrawn="1"/></p:nvPicPr><p:blipFill><a:blip r:embed="rId5"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="7772400" y="152400"/><a:ext cx="1143000" cy="381000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#;
    let band = r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="Band"/><p:cNvSpPr/><p:nvPr userDrawn="1"/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="6553200"/><a:ext cx="9144000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1000"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr><a:t>Example Co. · {Pro</a:t></a:r><a:r><a:rPr lang="en-US" sz="1000"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr><a:t>ject} · {Status date}</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let master = format!(r#"{X}<p:sldMaster {NSP}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{TREE}{}{}{}{}{logo}{band}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/><p:sldLayoutId id="2147483650" r:id="rId2"/><p:sldLayoutId id="2147483651" r:id="rId3"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="2800"><a:solidFill><a:schemeClr val="tx2"/></a:solidFill><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="1800"><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>"#,
        ph(2, "title", "", Some((457200, 228600, 7162800, 762000)), "Title"), ph(3, "body", "1", Some((457200, 1143000, 8229600, 5181600)), "Text"), ph(4, "ftr", "11", Some((457200, 6248400, 5000000, 300000)), ""), ph(5, "sldNum", "12", Some((7848600, 6248400, 838200, 300000)), "‹#›"));
    let layout = |ty: &str, name: &str, body: String| format!(r#"{X}<p:sldLayout {NSP} type="{ty}" preserve="1"><p:cSld name="{name}"><p:spTree>{TREE}{body}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#).into_bytes();
    let lr = rels(&[("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]);
    zip(&[
        ("[Content_Types].xml", types.into_bytes()),
        ("_rels/.rels", rels(&[("rId1", "officeDocument", "ppt/presentation.xml")])),
        ("docProps/core.xml", format!(r#"{X}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Example Co. template</dc:title></cp:coreProperties>"#).into_bytes()),
        ("ppt/presentation.xml", pres.into_bytes()),
        ("ppt/_rels/presentation.xml.rels", rels(&[("rId1", "slideMaster", "slideMasters/slideMaster1.xml"), ("rId2", "slide", "slides/slide1.xml"), ("rId3", "theme", "theme/theme1.xml")])),
        ("ppt/slideMasters/slideMaster1.xml", master.into_bytes()),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels", rels(&[("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"), ("rId2", "slideLayout", "../slideLayouts/slideLayout2.xml"), ("rId3", "slideLayout", "../slideLayouts/slideLayout3.xml"), ("rId4", "theme", "../theme/theme1.xml"), ("rId5", "image", "../media/logo.PNG")])),
        ("ppt/slideLayouts/slideLayout1.xml", layout("title", "Title Slide", ph(2, "ctrTitle", "", Some((685800, 2130425, 7772400, 1470025)), "Title") + &ph(3, "subTitle", "1", Some((1371600, 3886200, 6400800, 1752600)), "Subtitle"))),
        ("ppt/slideLayouts/slideLayout2.xml", layout("titleOnly", "Title Only", ph(2, "title", "", None, "Title") + &ph(4, "ftr", "11", None, "") + &ph(5, "sldNum", "12", None, ""))),
        ("ppt/slideLayouts/slideLayout3.xml", layout("secHead", "Section Header", ph(2, "title", "", Some((722313, 4406900, 7772400, 1362075)), "Title") + &ph(3, "body", "1", Some((722313, 2906713, 7772400, 1500187)), "Text"))),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", lr.clone()), ("ppt/slideLayouts/_rels/slideLayout2.xml.rels", lr.clone()), ("ppt/slideLayouts/_rels/slideLayout3.xml.rels", lr),
        ("ppt/slides/slide1.xml", format!(r#"{X}<p:sld {NSP}><p:cSld><p:spTree>{TREE}{}</p:spTree></p:cSld></p:sld>"#, ph(2, "title", "", None, "TEMPLATE SLIDE TEXT")).into_bytes()),
        ("ppt/slides/_rels/slide1.xml.rels", rels(&[("rId1", "slideLayout", "../slideLayouts/slideLayout2.xml")])),
        ("ppt/theme/theme1.xml", theme()),
        ("ppt/media/logo.PNG", png()),
    ])
}

/// The document template (`dotx`: saved as a template, with that content type).
pub(crate) fn docx(dotx: bool) -> Vec<u8> {
    let w = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let main = if dotx { "template.main+xml" } else { "document.main+xml" };
    let types = format!(r#"{X}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="{w}.{main}"/><Override PartName="/word/styles.xml" ContentType="{w}.styles+xml"/><Override PartName="/word/settings.xml" ContentType="{w}.settings+xml"/><Override PartName="/word/header1.xml" ContentType="{w}.header+xml"/><Override PartName="/word/footer1.xml" ContentType="{w}.footer+xml"/><Override PartName="/word/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/></Types>"#);
    let p = |style: &str, runs: &[&str]| format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{}</w:p>"#, runs.iter().map(|t| format!(r#"<w:r><w:t xml:space="preserve">{t}</w:t></w:r>"#)).collect::<String>());
    let body = p("Title", &["Example Co. report"]) + &p("Normal", &["{Pro", "ject}"]) + &p("Normal", &["Status date {Status date}, prepared by {Company}"]);
    let doc = format!(r#"{X}<w:document {NSW}><w:body>{body}<w:sectPr><w:headerReference w:type="default" r:id="rId3"/><w:footerReference w:type="default" r:id="rId4"/><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1080" w:bottom="1440" w:left="1080" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#);
    let st = |id: &str, name: &str, extra: &str| format!(r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/><w:qFormat/>{extra}</w:style>"#);
    let styles = format!(r#"{X}<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/><w:sz w:val="20"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>{}{}{}<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/></w:style><w:style w:type="table" w:styleId="ExampleTable"><w:name w:val="Example Table"/><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="8" w:color="7A1F5C"/><w:bottom w:val="single" w:sz="8" w:color="7A1F5C"/><w:insideH w:val="single" w:sz="4" w:color="CCCCCC"/></w:tblBorders></w:tblPr><w:tblStylePr w:type="firstRow"><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="7A1F5C"/></w:tcPr></w:tblStylePr></w:style></w:styles>"#,
        st("Heading1", "heading 1", r#"<w:pPr><w:keepNext/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi"/><w:color w:val="7A1F5C"/><w:sz w:val="32"/></w:rPr>"#),
        st("Kop2", "heading 2", r#"<w:pPr><w:keepNext/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:color w:val="1F2A44"/><w:sz w:val="26"/></w:rPr>"#),
        st("Title", "Title", r#"<w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi"/><w:color w:val="7A1F5C"/><w:sz w:val="52"/></w:rPr>"#));
    let hdr = format!(r#"{X}<w:hdr {NSW}><w:p><w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="304800"/><wp:docPr id="1" name="Example Co. logo"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="logo"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="304800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r><w:r><w:t xml:space="preserve">  {{Comp</w:t></w:r><w:r><w:t>any}} – {{Project}}</w:t></w:r></w:p></w:hdr>"#);
    let ftr = format!(r#"{X}<w:ftr {NSW}><w:p><w:r><w:t xml:space="preserve">Example Co. · Page </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:ftr>"#);
    zip(&[
        ("[Content_Types].xml", types.into_bytes()),
        ("_rels/.rels", rels(&[("rId1", "officeDocument", "word/document.xml")])),
        ("word/document.xml", doc.into_bytes()),
        ("word/_rels/document.xml.rels", rels(&[("rId1", "styles", "styles.xml"), ("rId2", "settings", "settings.xml"), ("rId3", "header", "header1.xml"), ("rId4", "footer", "footer1.xml"), ("rId5", "theme", "theme/theme1.xml")])),
        ("word/styles.xml", styles.into_bytes()),
        ("word/settings.xml", format!(r#"{X}<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:zoom w:percent="100"/><w:defaultTabStop w:val="720"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#).into_bytes()),
        ("word/header1.xml", hdr.into_bytes()),
        ("word/_rels/header1.xml.rels", rels(&[("rId1", "image", "media/logo.png")])),
        ("word/footer1.xml", ftr.into_bytes()),
        ("word/theme/theme1.xml", theme()),
        ("word/media/logo.png", png()),
    ])
}
