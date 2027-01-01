//! Spreadsheet editing done by the engine: Fill Series (numbers, days, working days on the plan's
//! calendar, months, years), moving or copying a block of cells (references follow, as a cut and
//! paste), a table copied from a web page (text/html) read into cells with its basic look, and which
//! cells read the plan live.
use crate::cal::WorkCal;
use crate::model::{sheet_range, SheetData};
use crate::sheet::{col_name, EPOCH};
use chrono::{Datelike, Duration, NaiveDate};

fn day0() -> NaiveDate { NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default() }
/// A spreadsheet date serial's day (from 1 March 1900, before which the 1900 system counts a day that never was).
pub fn date_of(n: f64) -> Option<NaiveDate> {
    if !(61.0..2_958_466.0).contains(&n) { return None }
    day0().checked_add_signed(Duration::days((n.floor() - EPOCH) as i64))
}
pub fn serial(d: NaiveDate) -> f64 { (d - day0()).num_days() as f64 + EPOCH }

fn add_months(d: NaiveDate, m: i64) -> Option<NaiveDate> {
    let t = d.year() as i64 * 12 + d.month0() as i64 + m;
    let (y, mo) = (t.div_euclid(12) as i32, t.rem_euclid(12) as u32 + 1);
    // The 31st in a shorter month is its last day.
    (0..4).find_map(|k| NaiveDate::from_ymd_opt(y, mo, d.day().saturating_sub(k)))
}

/// The kinds of Fill Series: a number step, days, working days (the plan's calendar), months, years.
pub const SERIES: [&str; 5] = ["linear", "day", "workday", "month", "year"];

/// Up to `n` values after `start`, each `step` on from the one before (for dates: days, working days,
/// months or years), stopping before one would pass `stop`. Months count from the start, so 31 January
/// goes on 28 February, 31 March.
pub fn series(start: f64, kind: &str, step: f64, stop: Option<f64>, n: usize, cal: &WorkCal) -> Vec<f64> {
    let past = |v: f64| stop.is_some_and(|s| if step >= 0.0 { v > s + 1e-9 } else { v < s - 1e-9 });
    let (mut out, mut x) = (vec![], start);
    for i in 1..=n.min(10_000) as i64 {
        let next = match kind {
            "day" => Some(x + step),
            "workday" => date_of(x).and_then(|mut d| {
                let (dir, mut left) = (if step < 0.0 { -1 } else { 1 }, step.abs().round().max(1.0) as i64);
                for _ in 0..20_000 { d = d.checked_add_signed(Duration::days(dir))?; if cal.is_work_day(d) { left -= 1; if left == 0 { return Some(serial(d) + x.fract()) } } }
                None
            }),
            "month" | "year" => date_of(start).and_then(|d| add_months(d, step.round() as i64 * i * if kind == "year" { 12 } else { 1 })).map(|d| serial(d) + start.fract()),
            _ => Some(((start + step * i as f64) * 1e10).round() / 1e10),
        };
        let Some(v) = next.filter(|v| v.is_finite() && !past(*v)) else { break };
        out.push(v);
        x = v;
    }
    out
}

/// Fill Series on a sheet: in each column of `range` (each row, when not `down`), the first cell's number
/// or date goes on down (across) the range; a single cell goes on until `stop`. The new cells take the
/// first cell's number format and style. `fmt` is the plan's date format (dates are written in it).
#[allow(clippy::too_many_arguments)]
pub fn fill_series(s: &mut SheetData, range: &str, down: bool, kind: &str, step: f64, stop: Option<f64>, fmt: &str, cal: &WorkCal) -> Result<usize, String> {
    if !SERIES.contains(&kind) { return Err(format!("{kind} is not a kind of series.")) }
    if !step.is_finite() || step == 0.0 { return Err("The step must be a number other than 0.".into()) }
    let (r0, c0, r1, c1) = sheet_range(range).ok_or("Choose a range of cells.")?;
    let lines: Vec<u32> = if down { (c0..=c1.min(c0 + 500)).collect() } else { (r0..=r1.min(r0 + 5_000)).collect() };
    let len = if down { r1 - r0 } else { c1 - c0 } as usize;
    let n = if len > 0 { len } else if stop.is_some() { 10_000 } else { return Err("Give a stop value, or select the cells to fill.".into()) };
    let a1 = |r: u32, c: u32| format!("{}{}", col_name(c), r + 1);
    let mut done = 0;
    for l in lines {
        let first = if down { a1(r0, l) } else { a1(l, c0) };
        let input = s.cells.get(&first).cloned().unwrap_or_default();
        let (start, date) = match crate::sheet::typed_date(&input, fmt) {
            Some(d) => (d, true),
            None => match gridcraft_core::parse::parse_input(input.trim(), gridcraft_core::DateSystem::default()).value { gridcraft_core::Value::Number(x) if !input.starts_with('=') => (x, false), _ => continue },
        };
        if !date && kind != "linear" { return Err(format!("{first} holds no date: days, working days, months and years step dates.")) }
        let (f0, st0) = (s.fmt.get(&first).cloned(), s.style.get(&first).cloned());
        for (i, v) in series(start, kind, step, stop, n, cal).into_iter().enumerate() {
            let at = if down { a1(r0 + 1 + i as u32, l) } else { a1(l, c0 + 1 + i as u32) };
            let text = match date_of(v).filter(|_| date) {
                Some(d) => { let m = (v.fract() * 1440.0).round() as u32; if m > 0 { format!("{} {:02}:{:02}", d.format(fmt), m / 60, m % 60) } else { d.format(fmt).to_string() } }
                None => format!("{v}"),
            };
            s.cells.insert(at.clone(), text);
            if let Some(f) = &f0 { s.fmt.insert(at.clone(), f.clone()); }
            if let Some(x) = &st0 { s.style.insert(at, x.clone()); }
            done += 1;
        }
    }
    if done == 0 { return Err("Put a start value (a number or a date) in the first cell of the range.".into()) }
    Ok(done)
}

/// One row of a pasted table: each cell's text and style.
pub type Row = Vec<(String, String)>;

/// A table copied from a web page or a document (`text/html`): each cell's text and its look as a sheet
/// style ("b", "i", "f:#RRGGBB" fill, "a:l|c|r" alignment). The first table; merged cells leave blanks.
pub fn html_table(html: &str) -> Vec<Row> {
    let mut n = html.len().min(8 << 20);
    while !html.is_char_boundary(n) { n -= 1 }
    let h = &html[..n];
    let low = h.to_ascii_lowercase();
    let (mut rows, mut row): (Vec<Row>, Row) = (vec![], vec![]);
    let mut cell: Option<(String, String, u32)> = None; // text, style so far, colspan
    let (mut depth, mut bold, mut ital, mut spans, mut tr_style, mut down) = (0usize, 0u32, 0u32, Vec::<(bool, bool)>::new(), String::new(), Vec::<u32>::new());
    let (mut has_b, mut has_i) = (false, false);
    let mut i = 0;
    let close = |row: &mut Row, cell: &mut Option<(String, String, u32)>, has_b: &mut bool, has_i: &mut bool, down: &mut Vec<u32>, rowspan: u32| {
        let Some((t, st, span)) = cell.take() else { return };
        let mut st: Vec<String> = st.split(';').filter(|x| !x.is_empty()).map(String::from).collect();
        if *has_b && !st.iter().any(|x| x == "b") { st.insert(0, "b".into()) }
        if *has_i && !st.iter().any(|x| x == "i") { st.insert(st.iter().position(|x| x == "b").map_or(0, |p| p + 1), "i".into()) }
        let text = t.split('\n').map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n").trim().to_string();
        for k in 0..span.max(1) {
            let at = row.len();
            if down.len() <= at { down.resize(at + 1, 0) }
            down[at] = rowspan.saturating_sub(1);
            row.push(if k == 0 { (text.clone(), st.join(";")) } else { (String::new(), String::new()) });
        }
        (*has_b, *has_i) = (false, false);
    };
    let mut pending_rowspan = 1;
    while i < h.len() && rows.len() < 5_000 {
        let Some(lt) = h[i..].find('<').map(|x| x + i) else { if let Some(c) = &mut cell { c.0.push_str(&h[i..]) } break };
        if let Some(c) = &mut cell { let t = &h[i..lt]; if !t.trim().is_empty() { has_b |= bold > 0; has_i |= ital > 0; } c.0.push_str(t) }
        if low[lt..].starts_with("<!--") { i = low[lt..].find("-->").map_or(h.len(), |x| lt + x + 3); continue }
        let Some(gt) = h[lt..].find('>').map(|x| x + lt) else { break };
        let tag = &h[lt + 1..gt];
        let (end, body) = match tag.strip_prefix('/') { Some(b) => (true, b), None => (false, tag) };
        let name = body.split(|ch: char| ch.is_whitespace() || ch == '/').next().unwrap_or("").to_ascii_lowercase();
        i = gt + 1;
        if !end && (name == "style" || name == "script") { i = low[i..].find(&format!("</{name}")).map_or(h.len(), |x| i + x); continue }
        let attr = |a: &str| attr(body, a);
        let css = |p: &str| attr("style").and_then(|s| css_prop(&s, p));
        match (name.as_str(), end) {
            ("table", false) => depth += 1,
            ("table", true) => { if depth == 1 { close(&mut row, &mut cell, &mut has_b, &mut has_i, &mut down, pending_rowspan); if !row.is_empty() { rows.push(std::mem::take(&mut row)) } break } depth = depth.saturating_sub(1) }
            _ if depth != 1 => {}
            ("tr", false) => {
                close(&mut row, &mut cell, &mut has_b, &mut has_i, &mut down, pending_rowspan);
                if !row.is_empty() { rows.push(std::mem::take(&mut row)) }
                tr_style = look(css("background-color").or_else(|| css("background")).or_else(|| attr("bgcolor")), css("text-align").or_else(|| attr("align")), false, false);
            }
            ("tr", true) => { close(&mut row, &mut cell, &mut has_b, &mut has_i, &mut down, pending_rowspan); rows.push(std::mem::take(&mut row)) }
            ("td" | "th", false) => {
                close(&mut row, &mut cell, &mut has_b, &mut has_i, &mut down, pending_rowspan);
                // Cells a row above still cover (rowspan) are left blank.
                while down.get(row.len()).is_some_and(|x| *x > 0) { let at = row.len(); down[at] -= 1; row.push(Default::default()) }
                let w = css("font-weight").is_some_and(|w| w == "bold" || w == "bolder" || w.parse::<u32>().is_ok_and(|n| n >= 600));
                let it = css("font-style").is_some_and(|s| s == "italic");
                let own = look(css("background-color").or_else(|| css("background")).or_else(|| attr("bgcolor")), css("text-align").or_else(|| attr("align")), w || name == "th", it);
                let mut st: Vec<&str> = own.split(';').filter(|x| !x.is_empty()).collect();
                for x in tr_style.split(';').filter(|x| !x.is_empty()) { if !st.iter().any(|y| y.split(':').next() == x.split(':').next()) { st.push(x) } }
                pending_rowspan = attr("rowspan").and_then(|x| x.parse().ok()).unwrap_or(1u32).clamp(1, 5_000);
                cell = Some((String::new(), st.join(";"), attr("colspan").and_then(|x| x.parse().ok()).unwrap_or(1u32).clamp(1, 200)));
            }
            ("td" | "th", true) => close(&mut row, &mut cell, &mut has_b, &mut has_i, &mut down, pending_rowspan),
            ("br", _) | ("p" | "div" | "li", true) => if let Some(c) = &mut cell { c.0.push('\n') },
            ("b" | "strong", false) => bold += 1,
            ("b" | "strong", true) => bold = bold.saturating_sub(1),
            ("i" | "em", false) => ital += 1,
            ("i" | "em", true) => ital = ital.saturating_sub(1),
            ("span" | "font", false) => {
                let (b, it) = (css("font-weight").is_some_and(|w| w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600)), css("font-style").is_some_and(|s| s == "italic"));
                bold += b as u32; ital += it as u32; spans.push((b, it));
            }
            ("span" | "font", true) => if let Some((b, it)) = spans.pop() { bold -= b as u32; ital -= it as u32 },
            _ => {}
        }
    }
    while rows.last().is_some_and(|r| r.iter().all(|c| c.0.is_empty())) { rows.pop(); }
    if rows.first().is_some_and(|r| r.is_empty()) { rows.remove(0); }
    for r in &mut rows { r.truncate(200); for c in r.iter_mut() { c.0 = entities(&c.0) } }
    rows
}

/// An attribute's value in a tag's text (`colspan="2"`, `align=center`), lower case for names.
fn attr(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = low[from..].find(name).map(|x| x + from) {
        from = p + name.len();
        if p > 0 && !low.as_bytes()[p - 1].is_ascii_whitespace() { continue }
        let rest = tag[from..].trim_start();
        let Some(v) = rest.strip_prefix('=') else { continue };
        let v = v.trim_start();
        return Some(match v.chars().next() { Some(q @ ('"' | '\'')) => v[1..].split(q).next().unwrap_or("").to_string(), _ => v.split(|ch: char| ch.is_whitespace() || ch == '>').next().unwrap_or("").to_string() });
    }
    None
}
fn css_prop(style: &str, p: &str) -> Option<String> {
    style.split(';').filter_map(|d| d.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(p)).map(|(_, v)| v.trim().trim_end_matches("!important").trim().to_ascii_lowercase())
}
/// A colour as #RRGGBB: #rgb, #rrggbb, rgb(r, g, b) or a few names; white and transparent are no fill.
fn colour(v: &str) -> Option<String> {
    let v = v.trim();
    let hex = |s: &str| s.chars().all(|c| c.is_ascii_hexdigit());
    let out = if let Some(h) = v.strip_prefix('#') {
        match h.len() { 3 if hex(h) => h.chars().flat_map(|c| [c, c]).collect(), 6 if hex(h) => h.to_string(), _ => return None }
    } else if let Some(b) = v.strip_prefix("rgb(").or_else(|| v.strip_prefix("rgba(")) {
        let n: Vec<f64> = b.split(')').next().unwrap_or("").split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if n.len() < 3 || n.get(3).is_some_and(|a| *a == 0.0) { return None }
        format!("{:02x}{:02x}{:02x}", n[0].clamp(0.0, 255.0) as u8, n[1].clamp(0.0, 255.0) as u8, n[2].clamp(0.0, 255.0) as u8)
    } else {
        match v { "yellow" => "ffff00", "red" => "ff0000", "green" => "008000", "blue" => "0000ff", "lightgray" | "lightgrey" => "d3d3d3", "gray" | "grey" => "808080", "orange" => "ffa500", "black" => "000000", _ => return None }.into()
    };
    let out = out.to_ascii_uppercase();
    (out != "FFFFFF").then(|| format!("#{out}"))
}
/// A cell's look as a sheet style.
fn look(fill: Option<String>, align: Option<String>, b: bool, i: bool) -> String {
    let f = fill.and_then(|x| colour(&x).or_else(|| colour(x.split_whitespace().next()?))).map(|c| format!("f:{c}"));
    let a = align.and_then(|a| match a.as_str() { "center" | "middle" => Some("a:c"), "right" | "end" => Some("a:r"), "left" | "start" => Some("a:l"), _ => None }).map(String::from);
    [b.then(|| "b".to_string()), i.then(|| "i".to_string()), f, a].into_iter().flatten().collect::<Vec<_>>().join(";")
}
fn entities(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let Some(semi) = rest[..rest.len().min(12)].find(';') else { out.push('&'); rest = &rest[1..]; continue };
        let name = &rest[1..semi];
        let ch = match name { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '),
            _ => name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")).map_or_else(|| name.strip_prefix('#').and_then(|n| n.parse().ok()), |h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) };
        match ch { Some(c) => { out.push(c); rest = &rest[semi + 1..] } None => { out.push('&'); rest = &rest[1..] } }
    }
    out.push_str(rest);
    out
}

/// Whether a typed formula reads the plan: its tables (Tasks[…], Orders[…]) or names (ProjectFinish, SPI).
pub fn reads_plan(input: &str) -> bool {
    if !input.starts_with('=') { return false }
    let (b, mut q) = (input.as_bytes(), false);
    let mut i = 1;
    while i < b.len() {
        if b[i] == b'"' { q = !q; i += 1; continue }
        if q || !(b[i].is_ascii_alphabetic() || b[i] == b'_') || (i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'.')) { i += 1; continue }
        let s = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') { i += 1 }
        let w = &input[s..i];
        let next = b.get(i).copied();
        if next == Some(b'[') && (["Tasks", "Resources", "Documents", "Transmittals", "Orders", "Expediting"].iter().any(|t| t.eq_ignore_ascii_case(w)) || crate::regtable::CONTRACT_TABLES.iter().chain(&crate::regtable::BUDGET_TABLES).chain(&crate::regtable::ISSUE_TABLES).chain(&crate::regtable::FIGURE_TABLES).chain(&crate::regtable::LOC_TABLES).chain(&crate::regtable::MODEL4D_TABLES).any(|t| t.0.eq_ignore_ascii_case(w))) { return true }
        if next != Some(b'(') && next != Some(b'!') && crate::sheetx::PLAN_NAMES.iter().any(|n| n.eq_ignore_ascii_case(w)) { return true }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Calendar;

    fn cal() -> WorkCal { WorkCal::new(&Calendar::standard("Standard")) }
    fn d(y: i32, m: u32, day: u32) -> f64 { serial(NaiveDate::from_ymd_opt(y, m, day).unwrap()) }

    #[test]
    fn series_steps_numbers_days_workdays_and_months() {
        let c = cal();
        assert_eq!(series(1.0, "linear", 2.5, None, 3, &c), vec![3.5, 6.0, 8.5]);
        assert_eq!(series(10.0, "linear", -3.0, Some(0.0), 99, &c), vec![7.0, 4.0, 1.0], "a stop value ends it (going down too)");
        assert_eq!(series(0.1, "linear", 0.1, None, 3, &c), vec![0.2, 0.3, 0.4], "no float noise");
        // Friday 13 November 2026: the next working days skip the weekend.
        assert_eq!(series(d(2026, 11, 13), "workday", 1.0, None, 3, &c), vec![d(2026, 11, 16), d(2026, 11, 17), d(2026, 11, 18)]);
        assert_eq!(series(d(2026, 11, 13), "day", 1.0, Some(d(2026, 11, 15)), 99, &c), vec![d(2026, 11, 14), d(2026, 11, 15)]);
        assert_eq!(series(d(2026, 1, 31), "month", 1.0, None, 3, &c), vec![d(2026, 2, 28), d(2026, 3, 31), d(2026, 4, 30)], "months count from the start day");
        assert_eq!(series(d(2024, 2, 29), "year", 1.0, None, 1, &c), vec![d(2025, 2, 28)]);
        assert_eq!(series(d(2026, 11, 16), "workday", -1.0, None, 1, &c), vec![d(2026, 11, 13)]);
    }

    #[test]
    fn workdays_follow_the_plans_calendar() {
        let mut k = Calendar::standard("Standard");
        let day = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
        k.exceptions.push(crate::model::Exception { name: "Holiday".into(), from: day, to: day, hours: vec![] });
        assert_eq!(series(d(2026, 11, 13), "workday", 1.0, None, 1, &WorkCal::new(&k)), vec![d(2026, 11, 17)], "a holiday is stepped over");
    }

    #[test]
    fn fill_series_writes_the_plans_dates_and_keeps_the_look() {
        let mut s = SheetData { name: "S".into(), ..Default::default() };
        s.cells.insert("A1".into(), "13-Nov-26".into());
        s.cells.insert("B1".into(), "5".into());
        s.fmt.insert("B1".into(), "0.0".into());
        assert_eq!(fill_series(&mut s, "A1:B4", true, "workday", 1.0, None, "%d-%b-%y", &cal()), Err("B1 holds no date: days, working days, months and years step dates.".into()));
        assert_eq!(fill_series(&mut s, "A1:A4", true, "workday", 1.0, None, "%d-%b-%y", &cal()), Ok(3));
        assert_eq!((s.cells["A2"].as_str(), s.cells["A4"].as_str()), ("16-Nov-26", "18-Nov-26"));
        fill_series(&mut s, "B1", true, "linear", 5.0, Some(20.0), "%d-%b-%y", &cal()).unwrap();
        assert_eq!((s.cells["B4"].as_str(), s.fmt["B4"].as_str()), ("20", "0.0"));
        assert!(!s.cells.contains_key("B5"));
        fill_series(&mut s, "B1:D1", false, "linear", 1.0, None, "%d-%b-%y", &cal()).unwrap();
        assert_eq!(s.cells["D1"], "7");
        assert!(fill_series(&mut s, "C9", true, "linear", 1.0, None, "%d-%b-%y", &cal()).is_err(), "one cell needs a stop value");
        assert!(fill_series(&mut s, "A1:A3", true, "linear", 0.0, None, "%d-%b-%y", &cal()).is_err());
    }

    #[test]
    fn web_tables_paste_with_their_look() {
        let h = r##"<html><style>td{color:red}</style><body><!-- x --><table border=1><thead><tr><th>Item</th><th align="right">Qty</th></tr></thead>
            <tr style="background-color: rgb(255, 235, 156)"><td><b>Pump</b> &amp; motor</td><td style="text-align:center">2</td></tr>
            <tr><td colspan="2" bgcolor="#ccc"><i>Note</i><br>two&nbsp;lines</td></tr><tr><td rowspan=2>A</td><td>1</td></tr><tr><td>2</td></tr></table></body></html>"##;
        let t = html_table(h);
        assert_eq!(t[0], vec![("Item".into(), "b".into()), ("Qty".into(), "b;a:r".into())]);
        assert_eq!(t[1], vec![("Pump & motor".into(), "b;f:#FFEB9C".into()), ("2".into(), "a:c;f:#FFEB9C".into())]);
        assert_eq!(t[2], vec![("Note\ntwo lines".into(), "i;f:#CCCCCC".into()), (String::new(), String::new())]);
        assert_eq!(t[4], vec![(String::new(), String::new()), ("2".into(), String::new())], "a cell spanning two rows leaves the one below blank");
        assert!(html_table("<p>no table</p>").is_empty());
        assert_eq!(html_table("<table><tr><td>&#65;&#x42;&bogus; &lt;b&gt;</td></tr></table>")[0][0].0, "AB&bogus; <b>");
    }

    #[test]
    fn formulas_that_read_the_plan_are_found() {
        for yes in ["=Tasks[Finish]", "=FILTER(HSTACK(Tasks[Name],Tasks[Finish]),Tasks[Milestone])", "=ProjectFinish", "=spi*2", "=COUNTA(Orders[Item])"] { assert!(reads_plan(yes), "{yes}"); }
        for no in ["=A1+B2", "Tasks[Finish]", "=\"ProjectFinish\"", "=SUM(MyTasks[x])", "=Sheet2!A1", "=XSPI"] { assert!(!reads_plan(no), "{no}"); }
    }
}
