//! Reading a company's own template, a presentation (.pptx, .potx) or a document (.docx, .dotx):
//! its parts, relationships and content types, its tags and attributes, its theme, and the
//! {placeholders} typed in its own text. A damaged or odd file gives a clear message, never a
//! panic; sizes are capped so a hostile file cannot fill the memory.
use std::io::Read as _;

const MAX_PARTS: usize = 4000;
const MAX_PART: u64 = 64 << 20;
const MAX_TOTAL: u64 = 256 << 20;

pub const DAMAGED: &str = "The file cannot be read as a presentation (.pptx, .potx) or a document (.docx, .dotx): it may be damaged.";

/// A package's parts (name without the leading "/", bytes) and its content types.
#[derive(Default)]
pub struct Package { pub parts: Vec<(String, Vec<u8>)>, pub defaults: Vec<(String, String)>, pub overrides: Vec<(String, String)> }

/// A relationship: its id, type, the part it points at (resolved) and the target as written.
#[derive(Clone, Debug)]
pub struct Rel { pub id: String, pub ty: String, pub target: String, pub raw: String, pub external: bool }

impl Rel {
    /// The type's last word: "slideLayout", "theme", "image", "header"…
    pub fn kind(&self) -> &str { self.ty.rsplit('/').next().unwrap_or("") }
    /// The relationship as written in a .rels part.
    pub fn xml(&self) -> String {
        format!(r#"<Relationship Id="{}" Type="{}" Target="{}"{}/>"#, esc(&self.id), esc(&self.ty), esc(&self.raw), if self.external { r#" TargetMode="External""# } else { "" })
    }
}

fn esc(s: &str) -> String { super::pptx::esc(s) }

/// A part's relationships file ("ppt/slides/slide1.xml" → "ppt/slides/_rels/slide1.xml.rels").
pub fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') { Some((d, f)) => format!("{d}/_rels/{f}.rels"), None => format!("_rels/{part}.rels") }
}

/// A target resolved against the folder of the part that names it.
fn resolve(part: &str, target: &str) -> String {
    let target = target.replace("%20", " ");
    let mut segs: Vec<&str> = if target.starts_with('/') { vec![] } else { part.rsplit_once('/').map_or(vec![], |(d, _)| d.split('/').collect()) };
    for s in target.trim_start_matches('/').split('/') {
        match s { "" | "." => {} ".." => { segs.pop(); } s => segs.push(s) }
    }
    segs.join("/")
}

impl Package {
    pub fn read(b: &[u8]) -> Result<Package, String> {
        let bad = |_| DAMAGED.to_string();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(bad)?;
        if z.len() > MAX_PARTS { return Err(DAMAGED.into()) }
        let mut pk = Package::default();
        let mut total = 0u64;
        for i in 0..z.len() {
            let f = z.by_index(i).map_err(bad)?;
            if f.is_dir() { continue }
            let name = f.name().map_err(bad)?.trim_start_matches('/').to_string();
            let mut v = Vec::with_capacity(f.size().min(1 << 20) as usize);
            f.take(MAX_PART + 1).read_to_end(&mut v).map_err(|_| DAMAGED.to_string())?;
            total += v.len() as u64;
            if v.len() as u64 > MAX_PART || total > MAX_TOTAL { return Err("The template is too large.".into()) }
            pk.parts.push((name, v));
        }
        let ty = pk.text("[Content_Types].xml").ok_or(DAMAGED)?;
        for t in tags(&ty)? {
            match local(&t.name) {
                "Default" => if let (Some(e), Some(c)) = (t.attr("Extension"), t.attr("ContentType")) { pk.defaults.push((e.into(), c.into())) },
                "Override" => if let (Some(p), Some(c)) = (t.attr("PartName"), t.attr("ContentType")) { pk.overrides.push((p.trim_start_matches('/').into(), c.into())) },
                _ => {}
            }
        }
        Ok(pk)
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> { self.parts.iter().find(|p| p.0.eq_ignore_ascii_case(name)).map(|p| p.1.as_slice()) }

    /// A part as text (UTF-8, without a byte order mark).
    pub fn text(&self, name: &str) -> Option<String> {
        let b = self.get(name)?;
        let s = String::from_utf8_lossy(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b)).into_owned();
        Some(s)
    }

    /// The relationships of a part (the package's own for "").
    pub fn rels(&self, part: &str) -> Vec<Rel> {
        let Some(x) = self.text(&rels_name(part)) else { return vec![] };
        let Ok(ts) = tags(&x) else { return vec![] };
        ts.iter().filter(|t| local(&t.name) == "Relationship").filter_map(|t| {
            let (id, ty, raw) = (t.attr("Id")?, t.attr("Type")?, t.attr("Target")?);
            let external = t.attr("TargetMode").is_some_and(|m| m.eq_ignore_ascii_case("External"));
            Some(Rel { id: id.into(), ty: ty.into(), target: if external { raw.into() } else { resolve(part, raw) }, raw: raw.into(), external })
        }).collect()
    }

    /// The main part (the presentation or the document).
    pub fn main(&self) -> Option<String> {
        self.rels("").into_iter().find(|r| r.kind() == "officeDocument" && !r.external).map(|r| r.target).filter(|t| self.get(t).is_some())
    }

    /// Parts reached from `root` through relationships (not `root` itself), leaving out relationships of the `skip` kinds.
    pub fn reach(&self, root: &str, skip: &[&str]) -> Vec<String> {
        let mut seen: Vec<String> = vec![root.to_string()];
        let mut todo = vec![root.to_string()];
        while let Some(p) = todo.pop() {
            for r in self.rels(&p) {
                if r.external || skip.contains(&r.kind()) || seen.iter().any(|s| s.eq_ignore_ascii_case(&r.target)) || self.get(&r.target).is_none() { continue }
                seen.push(r.target.clone());
                todo.push(r.target);
            }
        }
        seen.remove(0);
        seen
    }

    /// A part's content type: its own, else its extension's.
    pub fn content_type(&self, part: &str) -> Option<&str> {
        self.overrides.iter().find(|o| o.0.eq_ignore_ascii_case(part)).map(|o| o.1.as_str())
            .or_else(|| { let ext = part.rsplit('.').next()?.to_ascii_lowercase(); self.defaults.iter().find(|d| d.0.eq_ignore_ascii_case(&ext)).map(|d| d.1.as_str()) })
    }
}

/// A start (or empty) tag: its qualified name, attributes, where it starts, where the start tag ends
/// and where the whole element ends in the text.
#[derive(Debug, Clone, Default)]
pub struct Tag { pub name: String, pub attrs: Vec<(String, String)>, pub at: usize, pub head: usize, pub end: usize }

impl Tag {
    pub fn attr(&self, k: &str) -> Option<&str> { self.attrs.iter().find(|a| a.0 == k).or_else(|| self.attrs.iter().find(|a| local(&a.0) == k && !a.0.starts_with("xmlns"))).map(|a| a.1.as_str()) }
    pub fn is(&self, local_name: &str) -> bool { local(&self.name) == local_name }
}

/// A name without its prefix.
pub fn local(n: &str) -> &str { n.rsplit(':').next().unwrap_or(n) }

/// Every element of an XML text, in order (a damaged text gives an error).
pub fn tags(xml: &str) -> Result<Vec<Tag>, String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let mut out: Vec<Tag> = vec![];
    let mut open: Vec<usize> = vec![];
    let tag = |e: &quick_xml::events::BytesStart, at: usize, head: usize| Tag {
        name: e.name().as_ref().to_string(),
        attrs: e.attributes().flatten().map(|a| (a.key.as_ref().to_string(), a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map(|v| v.into_owned()).unwrap_or_default())).collect(),
        at, head, end: head,
    };
    loop {
        let at = r.buffer_position() as usize;
        match r.read_event() {
            Ok(Event::Start(e)) => { let p = r.buffer_position() as usize; out.push(tag(&e, at, p)); open.push(out.len() - 1) }
            Ok(Event::Empty(e)) => { let p = r.buffer_position() as usize; out.push(tag(&e, at, p)) }
            Ok(Event::End(_)) => { let p = r.buffer_position() as usize; if let Some(i) = open.pop() { out[i].end = p } }
            Ok(Event::Eof) => break,
            Err(_) => return Err(DAMAGED.into()),
            _ => {}
        }
        if out.len() > 4_000_000 { return Err("The template is too large.".into()) }
    }
    if !open.is_empty() { return Err(DAMAGED.into()) }
    Ok(out)
}

/// The elements inside element `i` (in order).
pub fn inside(ts: &[Tag], i: usize) -> &[Tag] {
    let end = ts[i].end;
    let n = ts[i + 1..].iter().take_while(|t| t.at < end).count();
    &ts[i + 1..i + 1 + n]
}

/// A theme's colours (dk1, lt1, dk2, lt2, accent1…6, hlink, folHlink as hex) and its body and heading fonts.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Theme { pub colours: Vec<(String, String)>, pub minor: String, pub major: String }

impl Theme {
    pub fn read(xml: &str) -> Option<Theme> {
        let ts = tags(xml).ok()?;
        let mut th = Theme::default();
        for (i, t) in ts.iter().enumerate() {
            if t.is("clrScheme") {
                for c in inside(&ts, i).iter().filter(|c| c.name.starts_with("a:") && (c.is("dk1") || c.is("lt1") || c.is("dk2") || c.is("lt2") || c.name.starts_with("a:accent") || c.is("hlink") || c.is("folHlink"))) {
                    let v = ts.iter().find(|x| x.at > c.at && x.at < c.end && (x.is("srgbClr") || x.is("sysClr"))).and_then(|x| x.attr("val").filter(|_| x.is("srgbClr")).or(x.attr("lastClr")));
                    if let Some(v) = v.filter(|v| v.len() == 6 && v.chars().all(|ch| ch.is_ascii_hexdigit())) { th.colours.push((local(&c.name).into(), v.to_ascii_uppercase())) }
                }
                break;
            }
        }
        for (i, t) in ts.iter().enumerate() {
            if t.is("minorFont") || t.is("majorFont") {
                let f = inside(&ts, i).iter().find(|x| x.is("latin")).and_then(|x| x.attr("typeface")).unwrap_or("").to_string();
                if t.is("minorFont") { th.minor = f } else { th.major = f }
            }
        }
        (!th.colours.is_empty() || !th.minor.is_empty()).then_some(th)
    }
    pub fn colour(&self, k: &str) -> Option<&str> { self.colours.iter().find(|c| c.0 == k).map(|c| c.1.as_str()) }
}

// ---------- {placeholders} ----------

/// The placeholder starting at byte `i` of `s` ("{name}": 1 to 40 characters, no braces or line breaks): its name and end.
fn ph_at(s: &str, i: usize) -> Option<(&str, usize)> {
    let rest = s.get(i..)?.strip_prefix('{')?;
    let j = rest.char_indices().take(41).find(|c| matches!(c.1, '}' | '{' | '\n' | '<'))?;
    (j.1 == '}' && j.0 > 0 && !rest[..j.0].trim().is_empty()).then(|| (&rest[..j.0], i + j.0 + 2))
}

/// The placeholder names typed in a text, in order.
pub fn names(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut i = 0;
    while let Some(k) = s.get(i..).and_then(|r| r.find('{')) {
        match ph_at(s, i + k) { Some((n, e)) => { out.push(n.to_string()); i = e } None => i += k + 1 }
    }
    out
}

/// `s` with each {name} that `f` knows filled in; the others stay as typed.
pub fn fill(s: &str, f: &mut dyn FnMut(&str) -> Option<String>) -> String {
    if !s.contains('{') { return s.to_string() }
    let mut o = String::with_capacity(s.len());
    let mut i = 0;
    while let Some(k) = s.get(i..).and_then(|r| r.find('{')) {
        o.push_str(&s[i..i + k]);
        match ph_at(s, i + k).and_then(|(n, e)| Some((f(n)?, e))) {
            Some((v, e)) => { o.push_str(&v); i = e }
            None => { o.push('{'); i += k + 1 }
        }
    }
    o.push_str(&s[i..]);
    o
}

/// The text runs (`a:t`, `w:t`) of a part's XML, grouped by paragraph: the byte span of each run's text.
fn runs(xml: &str) -> Vec<Vec<(usize, usize)>> {
    let is = |r: &str, name: &str| ["<a:", "<w:"].iter().any(|p| r.starts_with(p)) && r[3..].starts_with(name) && r[3 + name.len()..].starts_with(['>', ' ', '/']);
    let mut groups: Vec<Vec<(usize, usize)>> = vec![vec![]];
    let mut i = 0;
    while let Some(k) = xml.get(i..).and_then(|r| r.find('<')) {
        let p = i + k;
        let r = &xml[p..];
        if is(r, "t") {
            let Some(gt) = r.find('>') else { break };
            if r[..gt].ends_with('/') { i = p + gt; continue }
            let s = p + gt + 1;
            let Some(e) = xml[s..].find("</").map(|e| s + e) else { break };
            if let Some(g) = groups.last_mut() { g.push((s, e)) }
            i = e;
            continue;
        }
        if (r.starts_with("</a:p>") || r.starts_with("</w:p>") || is(r, "p")) && groups.last().is_some_and(|g| !g.is_empty()) { groups.push(vec![]) }
        i = p + 1;
    }
    groups.retain(|g| !g.is_empty());
    groups
}

/// The placeholder names in a part's text (a paragraph's runs read together).
pub fn xml_names(xml: &str) -> Vec<String> {
    runs(xml).iter().flat_map(|g| names(&g.iter().map(|&(a, b)| &xml[a..b]).collect::<String>())).collect()
}

/// Fills the placeholders in a part's text runs; a placeholder split over several runs of one
/// paragraph is filled into the first of them. Values are escaped for XML.
pub fn fill_xml(xml: &str, f: &mut dyn FnMut(&str) -> Option<String>) -> String {
    if !xml.contains('{') { return xml.to_string() }
    let mut edits: Vec<((usize, usize), String)> = vec![];
    for g in runs(xml) {
        let joined: String = g.iter().map(|&(a, b)| &xml[a..b]).collect();
        if !joined.contains('{') { continue }
        // Which run each byte of the joined text came from.
        let owner: Vec<usize> = g.iter().enumerate().flat_map(|(k, &(a, b))| std::iter::repeat_n(k, b - a)).collect();
        let mut texts = vec![String::new(); g.len()];
        let mut i = 0;
        while i < joined.len() {
            if let Some((v, e)) = ph_at(&joined, i).and_then(|(n, e)| Some((f(n)?, e))) { texts[owner[i]].push_str(&esc(&v)); i = e; continue }
            let ch = joined[i..].chars().next().map_or(1, char::len_utf8);
            texts[owner[i]].push_str(&joined[i..i + ch]);
            i += ch;
        }
        for (k, t) in texts.into_iter().enumerate() { if t != xml[g[k].0..g[k].1] { edits.push((g[k], t)) } }
    }
    let mut o = xml.to_string();
    for ((a, b), t) in edits.into_iter().rev() { o.replace_range(a..b, &t) }
    o
}

/// The paragraphs (`a:p`, `w:p`) whose whole text is one {placeholder}: the paragraph's byte span
/// and the name. A paragraph holding another (a text box in a paragraph) is not one.
pub fn alone(xml: &str) -> Vec<(usize, usize, String)> {
    if !xml.contains('{') { return vec![] }
    let Ok(ts) = tags(xml) else { return vec![] };
    let mut out = vec![];
    for (i, t) in ts.iter().enumerate().filter(|(_, t)| t.name == "a:p" || t.name == "w:p") {
        let ins = inside(&ts, i);
        if ins.iter().any(|x| x.name == "a:p" || x.name == "w:p") { continue }
        let text: String = ins.iter().filter(|x| (x.name == "a:t" || x.name == "w:t") && x.end > x.head + x.name.len() + 3).map(|x| &xml[x.head..x.end - x.name.len() - 3]).collect();
        let text = text.trim();
        if let Some((n, e)) = ph_at(text, 0).filter(|_| text.starts_with('{')) { if e == text.len() { out.push((t.at, t.end, n.trim().to_string())) } }
    }
    out
}

/// `xml` with the paragraphs that are only one of the placeholders `names` left empty (the item goes there instead).
pub fn clear_alone(xml: &str, names: &[String]) -> String {
    let mut o = xml.to_string();
    for (a, b, n) in alone(xml).into_iter().rev() { if names.iter().any(|x| x == &n) { o.replace_range(a..b, if xml[a..].starts_with("<w:") { "<w:p/>" } else { "<a:p/>" }) } }
    o
}

/// The largest chart part read for its style.
const MAX_CHART: usize = 4 << 20;

/// A company template's chart style, from its first chart part: each series' colour (hex) and line
/// width (EMU) in order, whether the value axis has gridlines, and the legend's place ("b", "t", "r",
/// "l", "tr", or "none" when the chart has no legend).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ChartLook { pub colours: Vec<String>, pub widths: Vec<Option<i64>>, pub grid: Option<bool>, pub legend: Option<String> }

impl ChartLook {
    /// The style of the first chart part with series (at most 20 chart parts are looked at); theme colours resolved by `theme`.
    pub fn read(pkg: &Package, theme: Option<&Theme>) -> Option<ChartLook> {
        let mut charts: Vec<&str> = pkg.parts.iter().map(|p| p.0.as_str()).filter(|n| pkg.content_type(n).is_some_and(|t| t.ends_with("drawingml.chart+xml")) || (n.contains("charts/chart") && n.ends_with(".xml") && !n.contains("_rels"))).collect();
        charts.sort();
        charts.into_iter().take(20).find_map(|n| pkg.get(n).filter(|b| b.len() <= MAX_CHART).and_then(|_| pkg.text(n)).and_then(|x| Self::of(&x, theme)))
    }

    /// The style of one chart part (None when it has no series).
    pub fn of(xml: &str, theme: Option<&Theme>) -> Option<ChartLook> {
        let ts = tags(xml).ok()?;
        let scheme = |v: &str| -> Option<String> {
            let k = match v { "tx1" => "dk1", "tx2" => "dk2", "bg1" => "lt1", "bg2" => "lt2", k => k };
            theme?.colour(k).map(str::to_string)
        };
        let mut cl = ChartLook::default();
        for i in (0..ts.len()).filter(|&i| ts[i].is("ser")) {
            let ins = inside(&ts, i);
            // The series' own shape properties (not those of a data point, label or trendline inside it).
            let Some(k) = ins.iter().position(|x| x.is("spPr")) else { cl.colours.push(String::new()); cl.widths.push(None); continue };
            let sp = &ins[k];
            let within: Vec<&Tag> = ins.iter().filter(|x| x.at > sp.at && x.at < sp.end).collect();
            let col = within.iter().find_map(|x| if x.is("srgbClr") { x.attr("val").filter(|v| v.len() == 6 && v.chars().all(|c| c.is_ascii_hexdigit())).map(|v| v.to_ascii_uppercase()) } else if x.is("schemeClr") { x.attr("val").and_then(scheme) } else { None });
            cl.colours.push(col.unwrap_or_default());
            cl.widths.push(within.iter().find(|x| x.is("ln")).and_then(|x| x.attr("w")).and_then(|w| w.parse::<i64>().ok()).filter(|w| (0..=203_200).contains(w)));
        }
        if cl.colours.is_empty() { return None }
        if cl.colours.iter().all(String::is_empty) { cl.colours.clear() } else {
            // A series without its own colour takes the theme's accent of its place.
            let fill: Vec<String> = cl.colours.iter().enumerate().map(|(j, c)| if c.is_empty() { scheme(&format!("accent{}", j % 6 + 1)).unwrap_or_else(|| "777777".into()) } else { c.clone() }).collect();
            cl.colours = fill;
        }
        let axes: Vec<usize> = ts.iter().enumerate().filter(|(_, t)| t.is("valAx")).map(|(i, _)| i).collect();
        if !axes.is_empty() { cl.grid = Some(axes.iter().any(|&i| inside(&ts, i).iter().any(|x| x.is("majorGridlines")))) }
        cl.legend = Some(match ts.iter().position(|t| t.is("legend")) {
            Some(i) => inside(&ts, i).iter().find(|x| x.is("legendPos")).and_then(|x| x.attr("val")).filter(|v| matches!(*v, "b" | "t" | "r" | "l" | "tr")).unwrap_or("r").to_string(),
            None => "none".into(),
        });
        Some(cl)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_split_over_runs_are_filled() {
        let mut f = |n: &str| (n == "Project").then(|| "A & B".to_string());
        let x = r#"<w:p><w:r><w:t>Report: {Pro</w:t></w:r><w:r><w:t xml:space="preserve">ject} and {Other}</w:t></w:r></w:p><w:p><w:r><w:t>{Project}</w:t></w:r><w:tab/></w:p>"#;
        let y = fill_xml(x, &mut f);
        assert_eq!(y, r#"<w:p><w:r><w:t>Report: A &amp; B</w:t></w:r><w:r><w:t xml:space="preserve"> and {Other}</w:t></w:r></w:p><w:p><w:r><w:t>A &amp; B</w:t></w:r><w:tab/></w:p>"#);
        assert_eq!(xml_names(x), ["Project", "Other", "Project"]);
        assert_eq!(fill("{a} {b} {} { } {x\n} {Project}", &mut f), "{a} {b} {} { } {x\n} A & B");
        assert_eq!(names("{S-Curve} and {% complete}"), ["S-Curve", "% complete"]);
        assert_eq!(resolve("ppt/slideLayouts/slideLayout1.xml", "../slideMasters/slideMaster1.xml"), "ppt/slideMasters/slideMaster1.xml");
        assert_eq!(resolve("word/document.xml", "/word/media/a%20b.png"), "word/media/a b.png");
    }

    #[test]
    fn damaged_packages_give_a_message() {
        assert!(Package::read(b"not a zip").is_err());
        assert!(tags("<a><b></a>").is_err());
        let ts = tags(r#"<a x="1"><b y="&amp;"/><c>t</c></a>"#).unwrap();
        assert_eq!((ts.len(), ts[1].attr("y"), inside(&ts, 0).len()), (3, Some("&"), 2));
    }
}
