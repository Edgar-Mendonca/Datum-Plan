//! Task lists in spreadsheets: CSV and workbook (.xlsx) in, with a column mapping step; CSV and workbook (.xlsx) out.
use crate::{doc, fields::{Calc, Kind}, formula::F, model::Project};
use calamine::{open_workbook_auto, Data, Reader};
use chrono::NaiveDate;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// The field each column most likely holds ("" = skip).
    pub guess: Vec<String>,
}

/// Fields a column can map to: key, label, header words that suggest it.
pub const FIELDS: [(&str, &str, &[&str]); 15] = [
    ("id", "ID (for predecessors)", &["id", "unique id", "#", "activity", "ref"]),
    ("level", "Outline level", &["outline level", "level", "indent"]),
    ("wbs", "WBS / outline number", &["wbs", "outline number"]),
    ("code", "Activity ID", &["activity id", "task code", "code"]),
    ("name", "Task name", &["name", "task", "activity name", "description", "title"]),
    ("dur", "Duration", &["duration", "dur", "days"]),
    ("start", "Start", &["start", "begin"]),
    ("finish", "Finish", &["finish", "end", "due"]),
    ("preds", "Predecessors", &["predecessor", "depends", "after"]),
    ("res", "Resources", &["resource", "assigned", "owner", "who"]),
    ("pct", "% complete", &["%", "complete", "progress", "done"]),
    ("deadline", "Deadline", &["deadline"]),
    ("astart", "Actual start", &["actual start"]),
    ("afinish", "Actual finish", &["actual finish"]),
    ("notes", "Notes", &["note", "comment", "remark"]),
];

/// The likely field of a header and how sure we are (longer matches win).
fn guess(h: &str) -> (String, usize) {
    let h = h.trim().to_lowercase();
    if let Some(f) = FIELDS.iter().find(|(k, l, _)| h == *k || h == l.to_lowercase()) {
        return (f.0.to_string(), 100);
    }
    FIELDS.iter().filter_map(|f| f.2.iter().filter(|w| h.contains(*w)).map(|w| w.len()).max().map(|n| (f.0.to_string(), n))).max_by_key(|x| x.1).unwrap_or_default()
}

/// One field per column: when two columns look alike, the better match keeps the field.
fn guesses(headers: &[String]) -> Vec<String> {
    let g: Vec<(String, usize)> = headers.iter().map(|h| guess(h)).collect();
    g.iter().enumerate().map(|(i, (f, n))| {
        let better = g.iter().enumerate().any(|(j, (f2, n2))| j != i && f2 == f && (n2 > n || (n2 == n && j < i)));
        if f.is_empty() || better { String::new() } else { f.clone() }
    }).collect()
}

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    // The separator used most in the first lines (a title line above the table may have none).
    let head: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(10).collect();
    let sep = [',', ';', '\t'].into_iter().rev().max_by_key(|c| head.iter().map(|l| l.matches(*c).count()).sum::<usize>()).unwrap_or(',');
    let (mut rows, mut row, mut cell, mut q) = (vec![], vec![], String::new(), false);
    let mut it = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if q && it.peek() == Some(&'"') => { cell.push('"'); it.next(); }
            '"' => q = !q,
            c if c == sep && !q => row.push(std::mem::take(&mut cell)),
            '\n' if !q => { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)); }
            '\r' if !q => {}
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

fn cell(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
        Data::Float(f) => f.to_string(),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(x) => {
            let v = x.as_f64();
            NaiveDate::from_ymd_opt(1899, 12, 30).and_then(|d| d.checked_add_days(chrono::Days::new(v.max(0.0) as u64))).map(|d| d.to_string()).unwrap_or_default()
        }
        Data::Error(_) => String::new(),
    }
}

/// The most cells a sheet may span: calamine builds the whole box around the used cells (and an
/// .xls reserves its stated size), so two far-apart cells in a tiny file would ask for hundreds
/// of gigabytes, an abort rather than an error.
const MAX_CELLS: u64 = 10_000_000;

/// Measures every sheet of an .xls or .ods file without building it, and refuses absurd sizes.
pub(super) fn sheet_size(path: &Path, ext: &str) -> Result<(), String> {
    use std::io::Read;
    let bad = |e: &dyn std::fmt::Display| format!("Could not read the workbook: {e}");
    let too_big = || Err::<(), String>("This sheet spans more than 1,048,576 rows, 1,024 columns or 10 million cells. Copy the plan's rows to a new sheet, save it as .xlsx or .csv and import that.".into());
    // Each sheet's box: (first row, last row, first column, last column).
    let mut boxes: Vec<(u64, u64, u64, u64)> = vec![];
    let grow = |b: &mut Option<(u64, u64, u64, u64)>, r0: u64, r1: u64, c0: u64, c1: u64| {
        let o = b.get_or_insert((r0, r1, c0, c1));
        *o = (o.0.min(r0), o.1.max(r1), o.2.min(c0), o.3.max(c1));
    };
    let ok = |b: (u64, u64, u64, u64)| b.1 < 1_048_576 && b.3 < 1024 && (b.1 - b.0 + 1).saturating_mul(b.3 - b.2 + 1) <= MAX_CELLS;
    if ext == "xls" {
        let mut cf = cfb::open(path).map_err(|e| bad(&e))?;
        let mut st = cf.open_stream("/Workbook").or_else(|_| cf.open_stream("/Book")).map_err(|e| bad(&e))?;
        let mut s = vec![];
        st.by_ref().take(crate::doc::MAX_FILE).read_to_end(&mut s).map_err(|e| bad(&e))?;
        let u16_at = |d: &[u8], i: usize| d.get(i..i + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]) as u64);
        let u32_at = |d: &[u8], i: usize| d.get(i..i + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as u64);
        let (mut i, mut cur) = (0, None);
        while i + 4 <= s.len() {
            let (ty, len) = (u16_at(&s, i), u16_at(&s, i + 2) as usize);
            let d = &s[i + 4..(i + 4 + len).min(s.len())];
            i += 4 + len;
            match ty {
                0x0809 => boxes.extend(cur.take()), // BOF: a new sheet
                // Number, Label, RString, BoolErr, Rk, LabelSst, Formula: row and column first.
                0x0203 | 0x0204 | 0x00D6 | 0x0205 | 0x027E | 0x00FD | 0x0006 => { let (r, c) = (u16_at(d, 0), u16_at(d, 2)); grow(&mut cur, r, r, c, c) }
                0x00BD if d.len() >= 6 => { let r = u16_at(d, 0); grow(&mut cur, r, r, u16_at(d, 2), u16_at(d, d.len() - 2)) }
                // Dimensions: calamine reserves room for all of it.
                0x0200 => {
                    let (rf, rl, cf, cl) = match d.len() { 10 => (u16_at(d, 0), u16_at(d, 2), u16_at(d, 4), u16_at(d, 6)), 14 | 16 => (u32_at(d, 0), u32_at(d, 4), u16_at(d, 8), u16_at(d, 10)), _ => continue };
                    let cf = if cf > 0xFF || cl < cf { 0 } else { cf };
                    if rl >= 1 && cl >= 1 { if rl - 1 < rf || cl - 1 < cf { return too_big() } boxes.push((rf, rl - 1, cf, cl - 1)) }
                }
                _ => {}
            }
        }
        boxes.extend(cur);
    } else {
        // content.xml, every table: rows and cells repeat by count, and only cells with content count.
        use quick_xml::events::Event;
        let file = std::fs::File::open(path).map_err(|e| bad(&e))?;
        let mut z = zip::ZipArchive::new(file).map_err(|e| bad(&e))?;
        let content = z.by_name("content.xml").map_err(|e| bad(&e))?;
        let mut rd = quick_xml::Reader::from_reader(std::io::BufReader::new(content));
        // As calamine reads it: <row/> is a row too.
        (rd.config_mut().expand_empty_elements, rd.config_mut().check_end_names) = (true, false);
        let (mut buf, mut cur, mut row, mut col, mut row_rep, mut end, mut raw) = (vec![], None, 0u64, 0u64, 1u64, 0u64, 0u64);
        let num = |e: &quick_xml::events::BytesStart, k: &str| e.attributes().flatten().find(|a| a.key.as_ref() == k).and_then(|a| a.value.trim().parse::<u64>().ok()).unwrap_or(1).max(1);
        loop {
            match rd.read_event_into(&mut buf).map_err(|e| bad(&e))? {
                Event::Start(e) => match e.name().as_ref() {
                    "table:table" => { boxes.extend(cur.take()); row = 0 }
                    "table:table-row" => { (col, row_rep, end) = (0, num(&e, "table:number-rows-repeated"), 0) }
                    "table:table-cell" | "table:covered-table-cell" => {
                        let n = num(&e, "table:number-columns-repeated");
                        if e.attributes().flatten().any(|a| a.key.as_ref().starts_with("office:") || a.key.as_ref() == "table:formula") {
                            grow(&mut cur, row, row.saturating_add(row_rep - 1), col, col.saturating_add(n - 1));
                            end = col.saturating_add(n);
                        }
                        col = col.saturating_add(n);
                    }
                    _ => {}
                },
                Event::End(e) if e.name().as_ref() == "table:table-row" => {
                    // Calamine first keeps each row up to its last cell with content.
                    raw = raw.saturating_add(end.min(16_384));
                    if raw > MAX_CELLS { return too_big() }
                    row = row.saturating_add(row_rep);
                }
                Event::Eof => break,
                _ => {}
            }
            buf.clear();
        }
        boxes.extend(cur);
    }
    if boxes.into_iter().all(ok) { Ok(()) } else { too_big() }
}

pub fn read(path: &Path) -> Result<Table, String> {
    let (_, mut rows) = read_sheet(path, None)?;
    if rows.is_empty() {
        return Err("The file has no rows.".into());
    }
    let headers: Vec<String> = rows.remove(0).into_iter().map(|h| h.trim().to_string()).collect();
    let guess = guesses(&headers);
    Ok(Table { headers, rows, guess })
}

/// The non-empty rows of one sheet (the first when `sheet` is None or not found), and the
/// workbook's sheet names (none for CSV).
pub fn read_sheet(path: &Path, sheet: Option<&str>) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mut names = vec![];
    let mut rows = if ext == "csv" || ext == "txt" {
        csv_rows(&crate::doc::decode_text(std::fs::read(path).map_err(|e| e.to_string())?))
    } else if ext == "xlsx" || ext == "xlsm" {
        // Cell by cell: a range is the box around every cell, so two far-apart cells in a tiny
        // file would ask for hundreds of gigabytes (an abort, not an error).
        let mut wb: calamine::Xlsx<_> = calamine::open_workbook(path).map_err(|e| format!("Could not read the workbook: {e}"))?;
        names = wb.sheet_names().to_vec();
        let name = sheet.filter(|s| names.iter().any(|n| n == s)).map(String::from).or_else(|| names.first().cloned()).ok_or("The workbook has no sheets.")?;
        let mut rd = wb.worksheet_cells_reader(&name).map_err(|e| e.to_string())?;
        let mut got = vec![];
        while let Some((c, st)) = rd.next_cell_with_style_id().map_err(|e| e.to_string())? {
            // A number in a percent format (50 % is stored as 0.5) reads as the percentage it shows.
            let pct = rd.styles().get(st).and_then(|s| s.number_format.as_ref()).is_some_and(|f| f.format_code.split('"').step_by(2).any(|x| x.contains('%')));
            let v = match Data::from(c.get_value().clone()) { Data::Float(f) if pct => format!("{}%", (f * 1e8).round() / 1e6), Data::Int(i) if pct => format!("{}%", i * 100), d => cell(&d) };
            let (y, x) = c.get_position();
            if y < 1_048_576 && x < 1024 && !v.is_empty() { got.push((y, x, v)) }
        }
        let (y0, x0) = got.iter().fold((u32::MAX, u32::MAX), |(a, b), c| (a.min(c.0), b.min(c.1)));
        let mut rows: Vec<Vec<String>> = vec![];
        for (y, x, v) in got {
            let (y, x) = ((y - y0) as usize, (x - x0) as usize);
            if rows.len() <= y { rows.resize(y + 1, vec![]) }
            if rows[y].len() <= x { rows[y].resize(x + 1, String::new()) }
            rows[y][x] = v;
        }
        rows
    } else {
        sheet_size(path, &ext)?;
        let mut wb = open_workbook_auto(path).map_err(|e| format!("Could not read the workbook: {e}"))?;
        names = wb.sheet_names().to_vec();
        let at = sheet.and_then(|s| names.iter().position(|n| n == s)).unwrap_or(0);
        let range = wb.worksheet_range_at(at).ok_or("The workbook has no sheets.")?.map_err(|e| e.to_string())?;
        range.rows().map(|r| r.iter().map(cell).collect()).collect()
    };
    rows.retain(|r: &Vec<String>| r.iter().any(|c| !c.trim().is_empty()));
    Ok((names, rows))
}

/// Builds a plan from table rows, `map[c]` naming the field of column c. Returns the plan and
/// how many cells could not be used.
pub fn to_project(t: &Table, map: &[String], name: &str, today: NaiveDate, fmt: &str) -> Result<(Project, usize), String> {
    let col = |f: &str| map.iter().position(|m| m == f);
    let name_col = col("name").ok_or("Choose which column holds the task names.")?;
    let rows: Vec<&Vec<String>> = t.rows.iter().filter(|r| r.get(name_col).is_some_and(|c| !c.trim().is_empty())).collect();
    let get = |r: &Vec<String>, f: &str| col(f).and_then(|c| r.get(c)).map(|s| s.trim().to_string()).unwrap_or_default();
    let start = rows.iter().filter_map(|r| crate::parse::date_in(&get(r, "start"), fmt).ok()).min().unwrap_or(today);
    let mut p = Project::new(name, start);
    for r in &rows {
        let level = if col("level").is_some() {
            get(r, "level").parse::<i32>().map(|l| (l - 1).max(0)).unwrap_or(0)
        } else if col("wbs").is_some() {
            get(r, "wbs").matches('.').count() as i32
        } else { 0 };
        let task = p.new_task("", level.min(30) as u8, p.day_min);
        p.tasks.push(task);
    }
    p.normalize();
    // Predecessors refer to source IDs (or row numbers when there is no ID column).
    let ids: Vec<String> = rows.iter().enumerate().map(|(k, r)| if col("id").is_some() { get(r, "id") } else { (k + 1).to_string() }).collect();
    let mut bad = 0;
    for (i, r) in rows.iter().enumerate() {
        let has_preds = !get(r, "preds").is_empty();
        for f in ["name", "code", "dur", "start", "finish", "res", "deadline", "notes"] {
            let v = get(r, f);
            if v.is_empty() || (f == "start" && has_preds) || (f == "finish" && col("dur").is_some()) {
                continue;
            }
            if doc::set(&mut p, i, f, &v, fmt).is_err() && !p.is_summary(i) {
                bad += 1;
            }
        }
    }
    for (i, r) in rows.iter().enumerate() {
        let v = get(r, "preds");
        if v.is_empty() || p.is_summary(i) {
            continue;
        }
        // IDs can be codes like A10, so match the longest ID the token starts with: "A10SS+2d".
        let mapped: Vec<String> = v.split([',', ';']).filter_map(|tok| {
            let up = tok.trim().to_uppercase();
            let (k, id) = ids.iter().enumerate().filter(|(_, x)| !x.is_empty() && up.starts_with(&x.to_uppercase())).max_by_key(|(_, x)| x.len())?;
            Some(format!("{}{}", k + 1, &up[id.len()..]))
        }).collect();
        if doc::set(&mut p, i, "preds", &mapped.join(","), fmt).is_err() {
            bad += 1;
        }
    }
    // Progress last: a % complete without an actual start takes the start the links give.
    for (i, r) in rows.iter().enumerate() {
        for f in ["astart", "afinish", "pct"] {
            let v = get(r, f);
            if !v.is_empty() && !p.is_summary(i) && (f != "pct" || p.tasks[i].act_finish.is_none()) && doc::set(&mut p, i, f, &v, fmt).is_err() {
                bad += 1;
            }
        }
    }
    p.normalize();
    if crate::sched::schedule(&p).is_err() {
        p.tasks.iter_mut().for_each(|t| t.preds.clear());
        bad += 1;
    }
    // Columns not mapped are kept by task, to be written back by a table export (see `carry`).
    let skip: Vec<usize> = (0..t.headers.len()).filter(|&c| map.get(c).is_none_or(|m| m.is_empty()) && !t.headers[c].trim().is_empty()).collect();
    let mut cy = crate::carry::Carry { fmt: "table".into(), ..Default::default() };
    for (i, r) in rows.iter().enumerate() {
        let v: Vec<String> = skip.iter().map(|&c| r.get(c).cloned().unwrap_or_default()).collect();
        if v.iter().any(|x| !x.trim().is_empty()) { cy.put(format!("t:{}", p.tasks[i].uid), v) }
    }
    if !cy.objs.is_empty() { cy.head.insert("cols".into(), skip.iter().map(|&c| t.headers[c].clone()).collect()); }
    p.carry = crate::carry::Shared::new(cy);
    crate::carry::start(&mut p, "table", name, name);
    Ok((p, bad))
}

/// Columns written when the caller does not choose: the current table's columns are used normally.
pub const OUT: [&str; 13] = ["id", "wbs", "level", "code", "name", "dur", "start", "finish", "preds", "res", "pct", "tf", "cost"];

fn cells(c: &Calc, cols: &[String]) -> (Vec<String>, Vec<(usize, Vec<String>)>) {
    let cols: Vec<String> = cols.iter().filter_map(|k| c.key_of(k)).collect();
    let mut head: Vec<String> = cols.iter().map(|k| c.name(k)).collect();
    let more = kept_cols(c, &head);
    head.extend(more.iter().map(|&j| c.p.carry.top("cols")[j].clone()));
    (head, (0..c.p.tasks.len()).map(|i| (i, cols.iter().map(|k| c.text(i, k)).chain(more.iter().map(|&j| kept(c, i, j).to_string())).collect())).collect())
}

/// The columns of the spreadsheet the plan came from that it did not use (by their place in the kept
/// list), unless a column written has the same heading: the plan's own data wins.
fn kept_cols(c: &Calc, ours: &[String]) -> Vec<usize> {
    if c.p.carry.fmt != "table" { return vec![] }
    c.p.carry.top("cols").iter().enumerate().filter(|(_, h)| !ours.iter().any(|o| o.trim().eq_ignore_ascii_case(h.trim()))).map(|(j, _)| j).collect()
}
/// A task's value of kept column `j` ("" for a task the file did not have).
fn kept<'a>(c: &Calc<'a>, i: usize, j: usize) -> &'a str { c.p.carry.of(&format!("t:{}", c.p.tasks[i].uid)).get(j).map_or("", String::as_str) }
/// A kept value as a number when it is one (not "007" or "1e3"), for the workbook.
fn kept_num(v: &str) -> Option<f64> { (!v.starts_with('0') || v.starts_with("0.") || v == "0").then(|| v.parse::<f64>().ok()).flatten().filter(|_| v.chars().all(|ch| ch.is_ascii_digit() || ".-".contains(ch))) }

pub fn write_csv(c: &Calc, cols: &[String], path: &Path) -> Result<(), String> {
    // Text that a spreadsheet would run as a formula (starting with = + - @, unless it is a plain
    // number) gets a leading apostrophe, which spreadsheets hide, so opening the CSV runs nothing.
    let safe = |s: &str| {
        let risky = s.starts_with(['=', '+', '-', '@', '\t', '\r']) && s.replace(',', "").trim().parse::<f64>().is_err();
        if risky { format!("'{s}") } else { s.to_string() }
    };
    let q = |s: &str| { let s = safe(s); if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s } };
    let (head, rows) = cells(c, cols);
    let mut out = String::from("\u{feff}");
    out.push_str(&head.iter().map(|h| q(h)).collect::<Vec<_>>().join(","));
    out.push('\n');
    for (_, r) in rows {
        out.push_str(&r.iter().map(|c| q(c)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    crate::doc::write_atomic(path, out.as_bytes())
}

/// Workbook (.xlsx): the table with real numbers and dates, formula columns as live workbook formulas,
/// the plan's sheet tabs, and a Plan sheet those tabs can read.
/// Applies a cell style (`b;i;u;s;c:#hex;f:#hex;z:12;a:c;n:Font`, see the UI's fmt.ts) to a workbook number format.
fn styled(mut f: rust_xlsxwriter::Format, st: &str) -> rust_xlsxwriter::Format {
    use rust_xlsxwriter::{FormatAlign, FormatUnderline};
    let hex = |v: &str| u32::from_str_radix(v.trim_start_matches('#'), 16).ok();
    for t in st.split(';').filter(|t| !t.is_empty()) {
        let (k, v) = t.split_once(':').unwrap_or((t, ""));
        f = match k {
            "b" => f.set_bold(),
            "i" => f.set_italic(),
            "u" => f.set_underline(FormatUnderline::Single),
            "s" => f.set_font_strikethrough(),
            "c" => match hex(v) { Some(x) => f.set_font_color(x), None => f },
            "f" => match hex(v) { Some(x) => f.set_background_color(x), None => f },
            "z" => match v.parse::<f64>() { Ok(z) => f.set_font_size(z * 0.75), Err(_) => f },
            "a" => f.set_align(match v { "c" => FormatAlign::Center, "r" => FormatAlign::Right, _ => FormatAlign::Left }),
            "n" if !v.is_empty() => f.set_font_name(v),
            "w" => f.set_text_wrap(),
            "v" => f.set_align(match v { "t" => FormatAlign::Top, "b" => FormatAlign::Bottom, _ => FormatAlign::VerticalCenter }),
            "x" => match v.parse::<u8>() { Ok(n) => f.set_indent(n.min(15)), Err(_) => f },
            "bt" | "bb" | "bl" | "br" => {
                use rust_xlsxwriter::FormatBorder as Bd;
                let (kind, col) = v.split_once(' ').unwrap_or((v, ""));
                let b = match kind { "med" => Bd::Medium, "thick" => Bd::Thick, "dbl" => Bd::Double, "dash" => Bd::Dashed, "dot" => Bd::Dotted, "none" => Bd::None, _ => Bd::Thin };
                let c = hex(col).unwrap_or(0);
                match k { "bt" => f.set_border_top(b).set_border_top_color(c), "bb" => f.set_border_bottom(b).set_border_bottom_color(c), "bl" => f.set_border_left(b).set_border_left_color(c), _ => f.set_border_right(b).set_border_right_color(c) }
            }
            _ => f,
        };
    }
    f
}

/// A picture placed in its cell: the size that fits inside the cell (or the merged range it starts), keeping its shape.
fn fit_in_cell(s: &crate::model::SheetData, cell: &str, iw: f64, ih: f64) -> (f64, f64) {
    let Some((r0, c0, ..)) = crate::model::sheet_range(cell) else { return (iw, ih) };
    let (r1, c1) = s.merges.iter().filter_map(|m| crate::model::sheet_range(m)).find(|m| m.0 == r0 && m.1 == c0).map_or((r0, c0), |m| (m.2, m.3));
    let bw: f64 = (c0..=c1).map(|c| *s.widths.get(&c).unwrap_or(&96) as f64).sum::<f64>() - 4.0;
    let bh: f64 = (r0..=r1).map(|r| *s.heights.get(&r).unwrap_or(&22) as f64).sum::<f64>() - 4.0;
    let k = (bw / iw).min(bh / ih).max(0.01);
    (iw * k, ih * k)
}

/// The style of one task cell: the row's style, then the column's.
fn task_style(t: &crate::model::Task, key: &str) -> String {
    let get = |k: &str| t.style.get(k).and_then(|v| v.as_str()).unwrap_or("");
    [get("*"), get(key)].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(";")
}

pub fn write_xlsx(c: &Calc, cols: &[String], path: &Path) -> Result<(), String> { write_book(c, cols, path, false) }

/// The task table as an OpenDocument spreadsheet (.ods): typed cells (dates, durations in days,
/// numbers), the outline as indented names. Formulas and formatting are kept by the workbook only.
pub fn write_ods(c: &Calc, cols: &[String], path: &Path) -> Result<(), String> {
    use super::book::{Cell, Sheet};
    let keys: Vec<String> = cols.iter().filter_map(|k| c.key_of(k)).collect();
    let mut rows = vec![keys.iter().map(|k| Cell::from(c.name(k))).collect::<Vec<_>>()];
    let base = NaiveDate::from_ymd_opt(1899, 12, 30).unwrap_or_default();
    for i in 0..c.p.tasks.len() {
        rows.push(keys.iter().map(|key| match (c.val(i, key), c.kind(key)) {
            (F::Null, _) => Cell::Empty,
            (F::Date(_), _) => crate::sheet::cell_value(c, i, key).as_f64().and_then(|n| base.checked_add_days(chrono::Days::new(n.max(0.0) as u64))).map_or(Cell::Empty, Cell::Date),
            (F::Num(n), Kind::Dur) => Cell::Num(n / crate::sheet::day_len(c, i, key) as f64),
            (F::Num(n), _) => Cell::Num(n),
            _ if key == "name" => Cell::Text(format!("{}{}", "    ".repeat(c.p.tasks[i].level as usize), c.text(i, key))),
            _ => Cell::from(c.text(i, key)),
        }).collect());
    }
    let more = kept_cols(c, &keys.iter().map(|k| c.name(k)).collect::<Vec<_>>());
    for (r, row) in rows.iter_mut().enumerate() {
        row.extend(more.iter().map(|&j| if r == 0 { Cell::from(c.p.carry.top("cols")[j].clone()) } else { let v = kept(c, r - 1, j); kept_num(v).map_or_else(|| Cell::from(v.to_string()), Cell::Num) }));
    }
    let widths = keys.iter().map(|k| if k == "name" { 44.0 } else if k == "res" { 28.0 } else { 13.0 }).chain(more.iter().map(|_| 13.0)).collect();
    super::book::write(path, &[Sheet { name: "Tasks".into(), widths, rows }])
}
/// The plan's sheets only, as a workbook to share: the sheet tabs, with the plan data their formulas
/// read on hidden sheets.
pub fn write_sheets_xlsx(c: &Calc, path: &Path) -> Result<(), String> { write_book(c, &[], path, true) }

/// The plan's currency as a workbook number format: "$"#,##0.00, or #,##0 "€" with no decimals and the
/// symbol after, as the plan shows money.
fn money_code(c: &crate::model::Currency) -> String {
    let num = format!("#,##0{}{}", if c.decimals > 0 { "." } else { "" }, "0".repeat(c.decimals.min(10) as usize));
    let sym = format!("\"{}\"", c.symbol.replace('"', ""));
    if c.after { format!("{num} {sym}") } else { format!("{sym}{num}") }
}

/// A sheet number format as a workbook number format (None: General).
fn xl_numfmt(c: &Calc, fm: &str) -> Option<String> {
    match fm {
        "" | "flag" => None,
        "money" => Some(money_code(&c.p.currency)),
        "date" => Some(crate::sheet::excel_date(&c.fmt)),
        "pct" => Some("0.0%".into()),
        f => Some(f.to_string()),
    }
}

fn write_book(c: &Calc, cols: &[String], path: &Path, sheets_only: bool) -> Result<(), String> {
    use rust_xlsxwriter::{Format, Workbook, Worksheet};
    let e = |x: rust_xlsxwriter::XlsxError| x.to_string();
    let mut wb = Workbook::new();
    let head_fmt = Format::new().set_bold().set_background_color(0xE6F0FC);
    let date_fmt = Format::new().set_num_format("dd-mmm-yy");
    let days_fmt = Format::new().set_num_format("0.0# \"d\"");
    let money_fmt = Format::new().set_num_format(money_code(&c.p.currency));
    // One typed cell: dates as workbook dates, durations in days, money as numbers.
    let put = |ws: &mut Worksheet, r: u32, k: u16, i: usize, key: &str, bold: bool, st: &str| -> Result<(), String> {
        let kind = c.kind(key);
        let v = c.val(i, key);
        let fx = |f: &Format| styled(if bold { f.clone().set_bold() } else { f.clone() }, st);
        match (&v, kind) {
            (F::Null, _) => Ok(()),
            // The day the task sheet shows, as the sheets read it (no time of day).
            (F::Date(_), _) => ws.write_number_with_format(r, k, crate::sheet::cell_value(c, i, key).as_f64().unwrap_or_default(), &fx(&date_fmt)).map(|_| ()).map_err(e),
            (F::Num(n), Kind::Dur) => ws.write_number_with_format(r, k, n / crate::sheet::day_len(c, i, key) as f64, &fx(&days_fmt)).map(|_| ()).map_err(e),
            (F::Num(n), Kind::Cost) => ws.write_number_with_format(r, k, *n, &fx(&money_fmt)).map(|_| ()).map_err(e),
            (F::Num(n), _) => ws.write_number_with_format(r, k, *n, &fx(&Format::new())).map(|_| ()).map_err(e),
            (F::Bool(b), _) => ws.write_boolean(r, k, *b).map(|_| ()).map_err(e),
            _ => ws.write_string_with_format(r, k, c.text(i, key), &fx(&Format::new())).map(|_| ()).map_err(e),
        }
    };
    let keys: Vec<String> = cols.iter().filter_map(|k| c.key_of(k)).collect();
    if !sheets_only {
    let ws = wb.add_worksheet();
    ws.set_name("Tasks").map_err(e)?;
    for (k, key) in keys.iter().enumerate() {
        ws.write_string_with_format(0, k as u16, c.name(key), &head_fmt).map_err(e)?;
        ws.set_column_width(k as u16, if key == "name" { 44.0 } else if key == "res" { 28.0 } else { 13.0 }).map_err(e)?;
    }
    for i in 0..c.p.tasks.len() {
        let r = i as u32 + 1;
        for (k, key) in keys.iter().enumerate() {
            let formula = key.strip_prefix("c:").and_then(|f| c.p.fields.iter().find(|d| d.key == f)).map(|d| d.formula.clone()).filter(|f| crate::sheet::is_excel(f));
            let live = formula.and_then(|f| crate::sheet::translate(&f, |n| c.key_of(n).and_then(|kk| keys.iter().position(|x| *x == kk)).map(|j| format!("{}{}", crate::sheet::col_name(j as u32), r + 1))).ok());
            let st = task_style(&c.p.tasks[i], key);
            match live {
                Some(f) => { ws.write_formula_with_format(r, k as u16, format!("={f}").as_str(), &styled(Format::new(), &st)).map_err(e)?; }
                None if key == "name" => { ws.write_string_with_format(r, k as u16, c.text(i, key), &styled({ let f = Format::new().set_indent(c.p.tasks[i].level); if c.s.summary[i] { f.set_bold() } else { f } }, &st)).map_err(e)?; }
                None => put(ws, r, k as u16, i, key, c.s.summary[i], &st)?,
            }
        }
    }
    // The columns of the spreadsheet the plan came from that it did not use, after the plan's.
    let more = kept_cols(c, &keys.iter().map(|k| c.name(k)).collect::<Vec<_>>());
    for (n, &j) in more.iter().enumerate() {
        let k = (keys.len() + n) as u16;
        ws.write_string_with_format(0, k, &c.p.carry.top("cols")[j], &head_fmt).map_err(e)?;
        for i in 0..c.p.tasks.len() {
            let v = kept(c, i, j);
            match kept_num(v) { Some(x) => { ws.write_number(i as u32 + 1, k, x).map_err(e)?; } None if !v.is_empty() => { ws.write_string(i as u32 + 1, k, v).map_err(e)?; } None => {} }
        }
    }
    ws.set_freeze_panes(1, 0).map_err(e)?;
    // The headline figures, as every output shows them (figures.rs): key, name, value, text.
    let ws = wb.add_worksheet();
    ws.set_name("Figures").map_err(e)?;
    for (k, h) in ["Key", "Figure", "Value", "Text"].iter().enumerate() { ws.write_string_with_format(0, k as u16, *h, &head_fmt).map_err(e)?; } // i18n
    ws.set_column_width(1, 30.0).map_err(e)?;
    ws.set_column_width(3, 20.0).map_err(e)?;
    for (r, f) in crate::figures::of(c).figs.iter().enumerate() {
        let r = r as u32 + 1;
        let (name, unit, _) = crate::figures::def(&f.key).unwrap_or(("", "", 0));
        ws.write_string(r, 0, &f.key).map_err(e)?;
        ws.write_string(r, 1, name).map_err(e)?;
        match (f.value, unit) { (Some(v), "date") => { ws.write_number_with_format(r, 2, v + 25569.0, &date_fmt).map_err(e)?; } (Some(v), _) => { ws.write_number(r, 2, v).map_err(e)?; } _ => {} }
        ws.write_string(r, 3, &f.text).map_err(e)?;
    }
    }
    // The sheet tabs: values as the plan shows them (real numbers and dates), formulas with their last
    // results, number formats, styles, merges, sizes, frozen panes, tab colours, page setup, pictures.
    let book = crate::sheet::book(c);
    let auto = crate::sheet::Dates::new(c);
    let mut meta = serde_json::Map::new();
    let mut used_tables: Vec<String> = vec!["tasks".into(), "resources".into()];
    let names = xl_names(&c.p.sheets, !sheets_only);
    // Formulas follow a tab whose name had to change in the workbook.
    let renamed: Vec<(&str, &str)> = c.p.sheets.iter().zip(&names).filter(|(s, n)| s.name != **n).map(|(s, n)| (s.name.as_str(), n.as_str())).collect();
    for (k, s) in c.p.sheets.iter().enumerate() {
        // A chart sheet: the workbook's own chart sheet with its one chart.
        if s.chartsheet {
            let ws = wb.add_chartsheet();
            ws.set_name(&names[k]).map_err(e)?;
            if let Some(x) = s.charts.first().and_then(|ch| xl_chart(ch, &c.p.sheets, &names, k)) { ws.insert_chart(0, 0, &x).map_err(e)?; }
            continue;
        }
        let ws = wb.add_worksheet();
        ws.set_name(&names[k]).map_err(e)?;
        let sh = book.sheet(k + crate::sheet::BUILT_IN);
        let mut flags: Vec<String> = vec![];
        // Merged ranges first; the top-left cell's value is written over it below.
        for m in &s.merges {
            let Some((r0, c0, r1, c1)) = crate::model::sheet_range(m) else { continue };
            let a1 = format!("{}{}", crate::sheet::col_name(c0), r0 + 1);
            ws.merge_range(r0, c0 as u16, r1, c1 as u16, "", &styled(Format::new(), s.style.get(&a1).map(String::as_str).unwrap_or(""))).map_err(e)?;
        }
        for (r, h) in &s.heights { ws.set_row_height_pixels(*r, *h as u32).map_err(e)?; }
        for (a1, input) in &s.cells {
            let Some((r, col)) = a1_index(a1) else { continue };
            let v = sh.map_or(gridcraft_core::Value::Empty, |x| x.value(gridcraft_core::CellRef::new(r, col as u32)));
            let fm = s.fmt.get(a1).map(String::as_str).unwrap_or("");
            let mut f = styled(Format::new(), s.style.get(a1).map(String::as_str).unwrap_or(""));
            // Without a format of its own, the look the sheet gives it: a date, 12%, $1,200, €12, a plan percentage.
            if let Some(code) = if fm.is_empty() { auto.code(Some(k), input) } else { xl_numfmt(c, fm) } { f = f.set_num_format(code); }
            // Text with line breaks (Alt+Enter) shows on its lines, as here.
            if input.contains('\n') { f = f.set_text_wrap(); }
            if input.starts_with('=') {
                let input = renamed.iter().fold(crate::sheet::excel_formula(c, input), |f, (o, n)| crate::sheet::rename(&f, o, n, &[]));
                let res = match &v { gridcraft_core::Value::Number(n) => n.to_string(), gridcraft_core::Value::Bool(b) => (if *b { "TRUE" } else { "FALSE" }).into(), x => x.display() };
                ws.write_formula_with_format(r, col, rust_xlsxwriter::Formula::new(input.as_str()).set_result(res), &f).map_err(e)?;
            } else if fm == "flag" || fm == "@" {
                if fm == "flag" { flags.push(a1.clone()); }
                ws.write_string_with_format(r, col, input, &f).map_err(e)?;
            } else if let Some(url) = crate::sheetx::link(input) {
                // A typed web or mail address goes as the workbook's own hyperlink.
                ws.write_url_with_format(r, col, rust_xlsxwriter::Url::new(url.as_str()), &f).map_err(e)?;
            } else {
                match v {
                    gridcraft_core::Value::Number(n) => { ws.write_number_with_format(r, col, n, &f).map_err(e)?; }
                    gridcraft_core::Value::Bool(b) => { ws.write_boolean_with_format(r, col, b, &f).map_err(e)?; }
                    _ => { ws.write_string_with_format(r, col, input.strip_prefix('\'').unwrap_or(input), &f).map_err(e)?; }
                }
            }
        }
        for (a1, st) in s.style.iter().filter(|(a1, _)| !s.cells.contains_key(*a1)) {
            if let Some((r, k)) = a1_index(a1) { ws.write_blank(r, k, &styled(Format::new(), st)).map_err(e)?; }
        }
        for (k, w) in &s.widths { ws.set_column_width_pixels(*k as u16, *w as u32).map_err(e)?; }
        // Conditional formatting as the workbook's own rules (the first that applies wins, as here).
        for cf in &s.cond {
            use rust_xlsxwriter::{ConditionalFormat2ColorScale as S2, ConditionalFormat3ColorScale as S3, ConditionalFormatAverage as Av, ConditionalFormatAverageRule as AvR, ConditionalFormatBlank as Bl, ConditionalFormatCell as Ce, ConditionalFormatCellRule as CR, ConditionalFormatDataBar as Bar, ConditionalFormatDuplicate as Du, ConditionalFormatText as Tx, ConditionalFormatTextRule as TR, ConditionalFormatTop as Tp, ConditionalFormatTopRule as TpR};
            let Some((r0, c0, r1, c1)) = crate::model::sheet_range(&cf.range) else { continue };
            let (c0, c1) = (c0 as u16, c1 as u16);
            let fm = styled(Format::new(), &cf.style);
            // Numbers as numbers, references and formulas (=$B$1) as formulas; anything else as text (the workbook quotes it).
            let v = |x: &str| -> rust_xlsxwriter::ConditionalFormatValue {
                let x = x.trim();
                if x.starts_with('=') && x.len() > 1 { return rust_xlsxwriter::Formula::new(renamed.iter().fold(crate::sheet::excel_formula(c, x), |f, (o, n)| crate::sheet::rename(&f, o, n, &[]))).into() }
                match x.parse::<f64>() { Ok(n) => n.into(), Err(_) => x.into() }
            };
            let col = |x: &str| u32::from_str_radix(x.trim_start_matches('#'), 16).unwrap_or(0x63BE7B);
            // A value rule with no value is no rule (the file would need repair).
            let cell_rule = matches!(cf.op.as_str(), "gt" | "ge" | "lt" | "le" | "eq" | "ne" | "between" | "notbetween");
            if cell_rule && (cf.a.trim().is_empty() || cf.op.ends_with("between") && cf.b.trim().is_empty()) { continue }
            let r = match cf.op.as_str() {
                "gt" => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::GreaterThan(v(&cf.a))).set_format(fm)),
                "ge" => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::GreaterThanOrEqualTo(v(&cf.a))).set_format(fm)),
                "lt" => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::LessThan(v(&cf.a))).set_format(fm)),
                "le" => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::LessThanOrEqualTo(v(&cf.a))).set_format(fm)),
                "eq" => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::EqualTo(v(&cf.a))).set_format(fm)),
                "ne" => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::NotEqualTo(v(&cf.a))).set_format(fm)),
                "between" => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::Between(v(&cf.a), v(&cf.b))).set_format(fm)),
                "notbetween" => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::NotBetween(v(&cf.a), v(&cf.b))).set_format(fm)),
                "contains" => ws.add_conditional_format(r0, c0, r1, c1, &Tx::new().set_rule(TR::Contains(cf.a.clone())).set_format(fm)),
                "notcontains" => ws.add_conditional_format(r0, c0, r1, c1, &Tx::new().set_rule(TR::DoesNotContain(cf.a.clone())).set_format(fm)),
                "begins" => ws.add_conditional_format(r0, c0, r1, c1, &Tx::new().set_rule(TR::BeginsWith(cf.a.clone())).set_format(fm)),
                "ends" => ws.add_conditional_format(r0, c0, r1, c1, &Tx::new().set_rule(TR::EndsWith(cf.a.clone())).set_format(fm)),
                "blank" => ws.add_conditional_format(r0, c0, r1, c1, &Bl::new().set_format(fm)),
                "notblank" => ws.add_conditional_format(r0, c0, r1, c1, &Bl::new().invert().set_format(fm)),
                "dup" => ws.add_conditional_format(r0, c0, r1, c1, &Du::new().set_format(fm)),
                "unique" => ws.add_conditional_format(r0, c0, r1, c1, &Du::new().invert().set_format(fm)),
                "top" => ws.add_conditional_format(r0, c0, r1, c1, &Tp::new().set_rule(TpR::Top(top_n(&cf.a))).set_format(fm)),
                "bottom" => ws.add_conditional_format(r0, c0, r1, c1, &Tp::new().set_rule(TpR::Bottom(top_n(&cf.a))).set_format(fm)),
                "above" => ws.add_conditional_format(r0, c0, r1, c1, &Av::new().set_rule(AvR::AboveAverage).set_format(fm)),
                "below" => ws.add_conditional_format(r0, c0, r1, c1, &Av::new().set_rule(AvR::BelowAverage).set_format(fm)),
                "date" => {
                    use rust_xlsxwriter::{ConditionalFormatDate as Dt, ConditionalFormatDateRule as DR};
                    let rule = match cf.a.as_str() { "yesterday" => Some(DR::Yesterday), "today" => Some(DR::Today), "tomorrow" => Some(DR::Tomorrow), "last7" => Some(DR::Last7Days), "lastweek" => Some(DR::LastWeek), "thisweek" => Some(DR::ThisWeek), "nextweek" => Some(DR::NextWeek), "lastmonth" => Some(DR::LastMonth), "thismonth" => Some(DR::ThisMonth), "nextmonth" => Some(DR::NextMonth), _ => None };
                    match (rule, cf.a.as_str()) {
                        (Some(r), _) => ws.add_conditional_format(r0, c0, r1, c1, &Dt::new().set_rule(r).set_format(fm)),
                        (None, "past") => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::LessThan(rust_xlsxwriter::Formula::new("TODAY()"))).set_format(fm)),
                        (None, "future") => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::GreaterThan(rust_xlsxwriter::Formula::new("TODAY()"))).set_format(fm)),
                        (None, _) => ws.add_conditional_format(r0, c0, r1, c1, &Ce::new().set_rule(CR::Between(rust_xlsxwriter::Formula::new("TODAY()"), rust_xlsxwriter::Formula::new("TODAY()+7"))).set_format(fm)),
                    }
                }
                "bar" => ws.add_conditional_format(r0, c0, r1, c1, &Bar::new().set_fill_color(col(&cf.style))),
                "icons" => { use rust_xlsxwriter::ConditionalFormatIconType as IT; ws.add_conditional_format(r0, c0, r1, c1, &rust_xlsxwriter::ConditionalFormatIconSet::new().set_icon_type(match cf.a.as_str() { "flags" => IT::ThreeFlags, "rag" => IT::ThreeTrafficLights, _ => IT::ThreeArrows })) }
                // Date bars: a workbook cannot fill part of a cell, so each column of the range is an equal slice of the
                // rows' dates (Start to Finish over the range's rows) and a formula fills it where a row's bar crosses it.
                "datebar" => {
                    let (n, (a, b), top) = ((c1 - c0 + 1).min(200), (cf.a.as_str(), cf.b.as_str()), r0 + 1);
                    let rng = format!("${a}${top}:${a}${},${b}${top}:${b}${}", r1 + 1, r1 + 1);
                    let (lo, hi) = (format!("MIN({rng})"), format!("MAX({rng})"));
                    let fill = Format::new().set_background_color(col(if cf.style.is_empty() { "#0B5CAD" } else { &cf.style }));
                    for j in 0..n {
                        let f = format!("=AND(ISNUMBER(${a}{top}),ISNUMBER(${b}{top}),MIN(${a}{top},${b}{top})<={lo}+({hi}-{lo})*{}/{n},MAX(${a}{top},${b}{top})>={lo}+({hi}-{lo})*{j}/{n})", j + 1);
                        ws.add_conditional_format(r0, c0 + j, r1, c0 + j, &rust_xlsxwriter::ConditionalFormatFormula::new().set_rule(f.as_str()).set_format(&fill)).map_err(e)?;
                    }
                    continue
                }
                "scale" if !cf.style.is_empty() => ws.add_conditional_format(r0, c0, r1, c1, &S3::new().set_minimum_color(col(&cf.a)).set_midpoint_color(col(&cf.style)).set_maximum_color(col(&cf.b))),
                "scale" => ws.add_conditional_format(r0, c0, r1, c1, &S2::new().set_minimum_color(col(&cf.a)).set_maximum_color(col(&cf.b))),
                _ => continue,
            };
            r.map_err(e)?;
        }
        if let Ok(rgb) = u32::from_str_radix(s.color.trim_start_matches('#'), 16) { if s.color.len() == 7 { ws.set_tab_color(rgb); } }
        if let Some([fr, fc]) = c.p.ui.get("freeze").and_then(|f| f.get(&s.name)).and_then(|v| serde_json::from_value::<[u32; 2]>(v.clone()).ok()) { if fr > 0 || fc > 0 { ws.set_freeze_panes(fr, fc.min(16_000) as u16).map_err(e)?; } }
        if s.hidden && k > 0 { ws.set_hidden(true); }
        for r in &s.hide_rows { ws.set_row_hidden(*r).map_err(e)?; }
        for c2 in &s.hide_cols { if *c2 < 16_384 { ws.set_column_hidden(*c2 as u16).map_err(e)?; } }
        // Notes, drop-down lists and the AutoFilter (its hidden rows as Datum Plan worked them out).
        for (a1, t) in &s.notes { if let Some((r, k)) = a1_index(a1) { ws.insert_note(r, k, &rust_xlsxwriter::Note::new(t).add_author_prefix(false)).map_err(e)?; } }
        for v in &s.valid {
            use rust_xlsxwriter::{DataValidationRule as DR, Formula as Fx};
            let Some((r0, c0, r1, c1)) = crate::model::sheet_range(&v.range) else { continue };
            let dv = rust_xlsxwriter::DataValidation::new();
            // Bounds, custom formulas and list sources name the tabs as the workbook does.
            let xl = |f: String| renamed.iter().fold(f, |f, (o, n)| crate::sheet::rename(&format!("={}", f.trim_start_matches('=')), o, n, &[]).trim_start_matches('=').to_string());
            let (a, b) = (Fx::new(xl(crate::sheet::bound_text(c, k, &v.a))), Fx::new(xl(crate::sheet::bound_text(c, k, &v.b))));
            let rule = match v.op.as_str() { "notbetween" => DR::NotBetween(a, b), "eq" => DR::EqualTo(a), "ne" => DR::NotEqualTo(a), "gt" => DR::GreaterThan(a), "lt" => DR::LessThan(a), "ge" => DR::GreaterThanOrEqualTo(a), "le" => DR::LessThanOrEqualTo(a), _ => DR::Between(a, b) };
            let dv = match v.kind.as_str() {
                "" if v.src.trim().is_empty() => match dv.allow_list_strings(&v.list.iter().map(String::as_str).collect::<Vec<_>>()) { Ok(x) => x, Err(_) => continue },
                "" => dv.allow_list_formula(Fx::new(format!("={}", xl(v.src.trim().to_string())))),
                "custom" => dv.allow_custom(Fx::new(xl(crate::sheet::bound_text(c, k, &format!("={}", v.a.trim().trim_start_matches('=')))))),
                "whole" => dv.allow_whole_number_formula(rule),
                "decimal" => dv.allow_decimal_number_formula(rule),
                "date" => dv.allow_date_formula(rule),
                "time" => dv.allow_time_formula(rule),
                "len" => dv.allow_text_length_formula(rule),
                _ => dv.allow_any_value(),
            };
            let short = |t: &str| t.chars().take(250).collect::<String>();
            let dv = if v.prompt.trim().is_empty() { dv } else { dv.clone().set_input_message(short(&v.prompt)).unwrap_or(dv) };
            let dv = if v.error.trim().is_empty() { dv } else { dv.clone().set_error_message(short(&v.error)).unwrap_or(dv) };
            let dv = if v.warn { dv.set_error_style(rust_xlsxwriter::DataValidationErrorStyle::Warning) } else { dv };
            ws.add_data_validation(r0, c0 as u16, r1, c1 as u16, &dv).map_err(e)?;
        }
        if let Some((f, (r0, c0, r1, c1))) = s.filter.as_ref().and_then(|f| Some((f, crate::model::sheet_range(&f.range)?))) {
            use rust_xlsxwriter::{FilterCondition as FC, FilterCriteria as FCr};
            // A table's own filter buttons stand for it (the workbook takes one or the other); the rows stay hidden.
            let in_table = s.tables.iter().any(|t| !t.nofilter && crate::model::sheet_range(&t.range).is_some_and(|g| g.0 <= r1 && r0 <= g.2 && g.1 <= c1 && c0 <= g.3));
            if !in_table { ws.autofilter(r0, c0 as u16, r1, c1 as u16).map_err(e)?; }
            for cf in f.cols.iter().filter(|_| !in_table) {
                let crit = match cf.op.as_str() { "eq" => Some(FCr::EqualTo), "ne" => Some(FCr::NotEqualTo), "gt" => Some(FCr::GreaterThan), "ge" => Some(FCr::GreaterThanOrEqualTo), "lt" => Some(FCr::LessThan), "le" => Some(FCr::LessThanOrEqualTo),
                    "contains" => Some(FCr::Contains), "notcontains" => Some(FCr::DoesNotContain), "begins" => Some(FCr::BeginsWith), "ends" => Some(FCr::EndsWith), _ => None };
                let mut fc = FC::new();
                for x in cf.values.iter().flatten() { fc = if x.is_empty() { fc.add_list_blanks_filter() } else { fc.add_list_filter(x.as_str()) }; }
                if let Some(cr) = crit { fc = match cf.a.trim().parse::<f64>() { Ok(n) => fc.add_custom_filter(cr, n), Err(_) => fc.add_custom_filter(cr, cf.a.as_str()) }; }
                if cf.op == "between" { if let (Ok(a), Ok(b)) = (cf.a.trim().parse::<f64>(), cf.b.trim().parse::<f64>()) { fc = fc.add_custom_filter(FCr::GreaterThanOrEqualTo, a).add_custom_filter(FCr::LessThanOrEqualTo, b); } }
                if cf.values.is_some() || crit.is_some() || cf.op == "between" { let _ = ws.filter_column(cf.col as u16, &fc); }
            }
            if !in_table { ws.filter_automatic_off(); }
            if let Some(view) = crate::sheet::sheet_view(c, k) { for r in view.filtered { ws.set_row_hidden(r).map_err(e)?; } }
        }
        // Tables as the workbook's own tables (style, bands, filter buttons, total row), named once in the workbook.
        for t in &s.tables {
            use rust_xlsxwriter::{TableColumn as TC, TableFunction as TF, TableStyle as TS};
            let Some((r0, c0, r1, c1)) = crate::model::sheet_range(&t.range) else { continue };
            let mut heads: Vec<String> = vec![];
            let cols: Vec<TC> = (c0..=c1).map(|c| {
                let a = |r: u32| format!("{}{}", crate::sheet::col_name(c), r + 1);
                let h = sh.map(|x| x.value(gridcraft_core::CellRef::new(r0, c)).display()).filter(|h| !h.trim().is_empty() && !heads.iter().any(|x| x.eq_ignore_ascii_case(h))).unwrap_or_else(|| format!("Column{}", c - c0 + 1));
                heads.push(h.clone());
                let col = TC::new().set_header(h);
                if !t.total { col } else if s.cells.get(&a(r1)).is_some_and(|f| f.to_uppercase().starts_with("=SUBTOTAL(")) { col.set_total_function(TF::Sum) } else { col.set_total_label(s.cells.get(&a(r1)).map(String::as_str).unwrap_or("")) }
            }).collect();
            let style = match t.style.as_str() { "green" => TS::Medium7, "orange" => TS::Medium3, "grey" => TS::Medium1, _ => TS::Medium2 };
            let mut name = t.name.clone();
            while used_tables.contains(&name.to_lowercase()) { name.push('_'); }
            used_tables.push(name.to_lowercase());
            let tb = rust_xlsxwriter::Table::new().set_name(&name).set_columns(&cols).set_style(style).set_banded_rows(!t.plain).set_autofilter(!t.nofilter).set_total_row(t.total);
            // A table the workbook refuses (over merged cells) stays plain cells rather than lose the file.
            let _ = ws.add_table(r0, c0 as u16, r1, c1 as u16, &tb);
        }
        // Sparklines: one per cell, reading its row (or column) of the source.
        for x in &s.sparks {
            use rust_xlsxwriter::SparklineType as ST;
            let (Some(loc), Some(src)) = (crate::model::sheet_range(&x.cell), xl_range(&x.src, &c.p.sheets, &names, k)) else { continue };
            for ((r, col), list) in crate::sheetvis::spark_cells(loc, (src.1, src.2 as u32, src.3, src.4 as u32)) {
                let (Some(a), Some(b)) = (list.first(), list.last()) else { continue };
                let mut sp = rust_xlsxwriter::Sparkline::new().set_range((src.0.as_str(), a.0, a.1 as u16, b.0, b.1 as u16)).set_type(match x.kind.as_str() { "column" => ST::Column, "winloss" => ST::WinLose, _ => ST::Line });
                if let Ok(rgb) = u32::from_str_radix(x.color.trim_start_matches('#'), 16) { sp = sp.set_sparkline_color(rgb); }
                let _ = ws.add_sparkline(r, col as u16, &sp);
            }
        }
        // Tick boxes: the workbook's own checkboxes over TRUE and FALSE.
        for (a1, f) in &s.fmt {
            if f != "check" { continue }
            let Some((r, col)) = a1_index(a1) else { continue };
            if s.cells.get(a1).is_some_and(|v| v.starts_with('=')) { continue }
            let on = sh.is_some_and(|x| matches!(x.value(gridcraft_core::CellRef::new(r, col as u32)), gridcraft_core::Value::Bool(true)));
            ws.insert_checkbox(r, col, on).map_err(e)?;
        }
        // Row and column outlines: one group per run of lines at each level.
        for (cols, lv) in [(false, &s.row_levels), (true, &s.col_levels)] {
            for l in 1..=lv.values().copied().max().unwrap_or(0) {
                let mut run: Option<(u32, u32)> = None;
                let flush = |g: Option<(u32, u32)>, ws: &mut Worksheet| if let Some((a, b)) = g { let _ = if cols { ws.group_columns(a.min(16_383) as u16, b.min(16_383) as u16) } else { ws.group_rows(a, b) }; };
                for (&x, _) in lv.iter().filter(|(_, v)| **v >= l) {
                    run = match run { Some((a, b)) if b + 1 == x => Some((a, x)), g => { flush(g, ws); Some((x, x)) } };
                }
                flush(run, ws);
            }
        }
        let fits: Vec<&str> = s.images.iter().filter(|i| i.fit).map(|i| i.cell.as_str()).collect();
        meta.insert(names[k].clone(), serde_json::json!({ "flags": flags, "fit": fits, "cond": s.cond, "no_hf": s.page.as_ref().is_some_and(|p| p.no_hf), "page": s.page.is_some(), "filter": s.filter, "valid": s.valid,
            "tables": s.tables, "sparks": s.sparks, "row_levels": s.row_levels, "col_levels": s.col_levels, "checks": s.fmt.iter().filter(|x| x.1 == "check").map(|x| x.0).collect::<Vec<_>>() }));
        // The sheet's page setup.
        if let Some(pg) = &s.page {
            let paper = match pg.paper.as_str() { "Letter" => 1, "Legal" => 5, "A3" => 8, "A5" => 11, "Tabloid" => 3, "A4" => 9, _ => 0 };
            if paper > 0 { ws.set_paper_size(paper); }
            if pg.orient == "landscape" { ws.set_landscape(); }
            if let Some([t, r, b, l]) = pg.margins { let i = |mm: f32| (mm / 25.4) as f64; ws.set_margins(i(l), i(r), i(t), i(b), 0.3, 0.3); }
            if pg.fit_w > 0 || pg.fit_h > 0 { ws.set_print_fit_to_pages(pg.fit_w as u16, pg.fit_h as u16); } else if pg.scale > 0 { ws.set_print_scale(pg.scale); }
            if let Some((r0, c0, r1, c1)) = crate::model::sheet_range(&pg.area) { ws.set_print_area(r0, c0 as u16, r1, c1 as u16).map_err(e)?; }
            if let Some((a, b)) = pg.titles.split_once(':').or(Some((pg.titles.as_str(), pg.titles.as_str()))).and_then(|(a, b)| Some((a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?))) { if a > 0 && b >= a { ws.set_repeat_rows(a - 1, b - 1).map_err(e)?; } }
            ws.set_print_gridlines(pg.grid).set_print_headings(pg.headings).set_print_center_horizontally(pg.center);
            if !pg.breaks.is_empty() { ws.set_page_breaks(&pg.breaks).map_err(e)?; }
            if !pg.col_breaks.is_empty() { ws.set_vertical_page_breaks(&pg.col_breaks).map_err(e)?; }
        }
        // Pictures placed on the sheet, at their cell and size (SVG pictures cannot go into a workbook).
        for im in &s.images {
            let (Some((r, k)), Some(x)) = (a1_index(&im.cell), c.p.pictures.iter().find(|x| x.id == im.pic)) else { continue };
            let Some(bytes) = x.data.split_once(";base64,").filter(|(m, _)| !m.contains("svg")).and_then(|(_, b)| unbase64(b)) else { continue };
            let Ok(img) = rust_xlsxwriter::Image::new_from_buffer(&bytes) else { continue };
            let (iw, ih) = (img.width().max(1.0), img.height().max(1.0));
            let (w, h) = if im.fit { fit_in_cell(s, &im.cell, iw, ih) } else { (im.w as f64, im.h as f64) };
            let img = img.set_scale_width(w / iw).set_scale_height(h / ih).set_alt_text(&x.name);
            ws.insert_image(r, k, &img).map_err(e)?;
        }
        // Charts, as native charts of the workbook (they keep reading the same cells there).
        for ch in &s.charts {
            let Some((r, k)) = a1_index(&ch.cell) else { continue };
            if let Some(x) = xl_chart(ch, &c.p.sheets, &names, k_of(&c.p.sheets, &s.name)) { ws.insert_chart_with_offset(r, k, &x, ch.dx as u32, ch.dy as u32).map_err(e)?; }
        }
    }
    // Formula columns may read the plan's names and tables too: then they go in without sheet tabs.
    let read = !sheets_only && keys.iter().filter_map(|k| k.strip_prefix("c:")).filter_map(|f| c.p.fields.iter().find(|d| d.key == f)).any(|d| crate::sheet::is_excel(&d.formula) && crate::sheet::reads_plan(c.p, &d.formula));
    if !c.p.sheets.is_empty() || read {
        // The sheets' formulas read the plan as tables (Tasks[Finish]) and names (=ProjectFinish).
        let table = |cols: &[String]| rust_xlsxwriter::Table::new().set_columns(&cols.iter().map(|n| rust_xlsxwriter::TableColumn::new().set_header(n)).collect::<Vec<_>>());
        let ws = wb.add_worksheet();
        ws.set_name("Plan").map_err(e)?;
        if sheets_only { ws.set_hidden(true); }
        let cols = crate::sheet::task_columns(c);
        for (k, (key, _)) in cols.iter().enumerate() {
            for i in 0..c.p.tasks.len() {
                put(ws, i as u32 + 1, k as u16, i, key, false, "")?;
            }
        }
        let heads: Vec<String> = cols.iter().map(|x| x.1.clone()).collect();
        ws.add_table(0, 0, c.p.tasks.len().max(1) as u32, heads.len() as u16 - 1, &table(&heads).set_name("Tasks")).map_err(e)?;
        let ws = wb.add_worksheet();
        ws.set_name("Resources").map_err(e)?;
        if sheets_only { ws.set_hidden(true); }
        let book = crate::sheet::book(c);
        if let Some(rs) = book.sheet(1) {
            for r in 1..=c.p.resources.len() as u32 {
                for k in 0..crate::sheet::RES_COLS.len() as u32 {
                    match rs.value(gridcraft_core::CellRef::new(r, k)) {
                        gridcraft_core::Value::Number(n) => { ws.write_number(r, k as u16, n).map_err(e)?; }
                        v => { ws.write_string(r, k as u16, v.display()).map_err(e)?; }
                    }
                }
            }
        }
        let heads: Vec<String> = crate::sheet::RES_COLS.iter().map(|x| x.1.to_string()).collect();
        ws.add_table(0, 0, c.p.resources.len().max(1) as u32, heads.len() as u16 - 1, &table(&heads).set_name("Resources")).map_err(e)?;
        for (name, v, _) in crate::sheet::project_names(c) {
            let f = match v { gridcraft_core::Value::Number(n) => format!("={n}"), v => format!("=\"{}\"", v.display().replace('"', "\"\"")) };
            wb.define_name(name, &f).map_err(e)?;
        }
        // The plan's own defined names (one the workbook refuses is left out rather than lose the file).
        // A sheet's own names are local to its tab (localSheetId).
        for n in &c.p.names {
            let f = renamed.iter().fold(crate::sheet::excel_formula(c, &n.formula), |f, (o, nw)| crate::sheet::rename(&f, o, nw, &[]));
            let tab = c.p.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(&n.sheet)).map(|i| names[i].clone());
            let _ = match tab { Some(t) => wb.define_name(format!("'{}'!{}", t.replace('\'', "''"), n.name), &f), None if n.sheet.is_empty() => wb.define_name(n.name.as_str(), &f), None => continue };
        }
    }
    if !meta.is_empty() {
        let ws = wb.add_worksheet();
        ws.set_name(super::sheetbook::META_SHEET).map_err(e)?;
        ws.write_string(0, 0, serde_json::json!({ "format": 1, "tabs": names, "sheets": meta }).to_string()).map_err(e)?;
        ws.write_string(1, 0, "Datum Plan keeps here what only it shows (country flags, pictures placed in cells), so the workbook opens in Datum Plan as it was.").map_err(e)?;
        ws.set_hidden(true);
    }
    if sheets_only && c.p.sheets.is_empty() { return Err("This plan has no sheets to save.".into()) }
    wb.save(path).map_err(|x| format!("Could not save {}: {x}", path.display()))
}

/// The names the tabs get in a workbook: as a workbook allows them (31 characters, none of []:*?/\\,
/// no apostrophe at either end), unique, and not the name of a sheet the export adds.
fn xl_names(sheets: &[crate::model::SheetData], full: bool) -> Vec<String> {
    let mut taken: Vec<String> = ["plan", "resources", "datumplan"].into_iter().chain(full.then_some("tasks")).chain(full.then_some("figures")).map(String::from).collect();
    sheets.iter().map(|s| {
        let base = s.name.chars().filter(|ch| !"[]:*?/\\".contains(*ch)).collect::<String>().trim().trim_matches('\'').to_string();
        let base = if base.is_empty() { "Sheet".to_string() } else { base };
        (1..).map(|k| { let tail = if k == 1 { String::new() } else { format!(" ({k})") }; base.chars().take(31 - tail.len()).collect::<String>().trim_end_matches('\'').to_string() + &tail })
            .find(|n| !taken.contains(&n.to_lowercase())).inspect(|n| taken.push(n.to_lowercase())).unwrap_or_default()
    }).collect()
}

/// How many items a top or bottom rule takes, as the window reads it (1 to 1000).
fn top_n(a: &str) -> u16 { a.trim().parse::<f64>().ok().filter(|n| *n >= 1.0).map_or(10, |n| n.round().min(1000.0) as u16) }

fn k_of(sheets: &[crate::model::SheetData], name: &str) -> usize { sheets.iter().position(|s| s.name == name).unwrap_or(0) }

/// A range of a chart ("B2:B20" on its own sheet, or "Data!B2:B20") as the workbook's sheet and cells.
fn xl_range(r: &str, sheets: &[crate::model::SheetData], names: &[String], host: usize) -> Option<(String, u32, u16, u32, u16)> {
    let r = r.trim().trim_start_matches('=');
    let (tab, cells) = match r.rsplit_once('!') { Some((t, c)) => (t.trim_matches('\'').replace("''", "'"), c), None => (sheets.get(host)?.name.clone(), r) };
    let k = sheets.iter().position(|s| s.name.eq_ignore_ascii_case(&tab))?;
    let (r0, c0, r1, c1) = crate::model::sheet_range(&cells.replace('$', "")).or_else(|| { let (r, c) = a1_index(&cells.replace('$', ""))?; Some((r, c as u32, r, c as u32)) })?;
    Some((names.get(k)?.clone(), r0, c0 as u16, r1, c1 as u16))
}

/// A chart of a sheet as a native workbook chart: kinds and stacking, a combined chart where series
/// take their own kind, the secondary axis, colours, lines, markers, labels, trend lines, axes and legend.
fn xl_chart(ch: &crate::model::SheetChart, sheets: &[crate::model::SheetData], names: &[String], host: usize) -> Option<rust_xlsxwriter::Chart> {
    use rust_xlsxwriter::{Chart, ChartDataLabel, ChartDataLabelPosition as LP, ChartDataTable, ChartPoint, ChartFormat, ChartLegendPosition, ChartLine, ChartLineDashType, ChartMarker, ChartMarkerType, ChartSolidFill, ChartTrendline, ChartTrendlineType, ChartType as T};
    let rgb = |c: &str| u32::from_str_radix(c.trim_start_matches('#'), 16).ok();
    let kind_of = |k: &str| -> T {
        let (st, pc) = (ch.stack == "stacked", ch.stack == "percent");
        match k {
            "bar" => if pc { T::BarPercentStacked } else if st { T::BarStacked } else { T::Bar },
            "line" => if pc { T::LinePercentStacked } else if st { T::LineStacked } else { T::Line },
            "area" => if pc { T::AreaPercentStacked } else if st { T::AreaStacked } else { T::Area },
            "scatter" => T::ScatterStraightWithMarkers,
            "pie" => T::Pie,
            // Kinds a workbook chart does not have go as columns (a funnel as bars) over the same cells.
            "funnel" => T::Bar,
            "doughnut" => T::Doughnut,
            _ => if pc { T::ColumnPercentStacked } else if st { T::ColumnStacked } else { T::Column },
        }
    };
    let base = ch.kind.as_str();
    let own = |s: &crate::model::ChartSeries| if s.kind.is_empty() || matches!(base, "bar" | "scatter" | "pie" | "doughnut") { base.to_string() } else { s.kind.clone() };
    let cats = xl_range(&ch.cats, sheets, names, host);
    let mut main = Chart::new(kind_of(base));
    let mut extra: Vec<(String, Chart)> = vec![];
    for s in ch.series.iter().filter(|s| !s.hide) {
        let Some(v) = xl_range(&s.vals, sheets, names, host) else { continue };
        let k = own(s);
        let chart = if k == base || (k == "column" && base == "column") { &mut main } else {
            let i = match extra.iter().position(|(x, _)| *x == k) { Some(i) => i, None => { extra.push((k.clone(), Chart::new(kind_of(&k)))); extra.len() - 1 } };
            &mut extra[i].1
        };
        let se = chart.add_series();
        se.set_values((v.0.as_str(), v.1, v.2, v.3, v.4));
        if let Some(c) = &cats { se.set_categories((c.0.as_str(), c.1, c.2, c.3, c.4)); }
        if let Some(n) = s.name.strip_prefix('=') { if let Some(n) = xl_range(n, sheets, names, host) { se.set_name((n.0.as_str(), n.1, n.2)); } } else if !s.name.is_empty() { se.set_name(s.name.as_str()); }
        let mut f = ChartFormat::new();
        if let Some(c) = rgb(&s.color) {
            if matches!(k.as_str(), "line" | "scatter") { let mut l = ChartLine::new(); l.set_color(c); if s.width > 0.0 { l.set_width(s.width as f64); } f.set_line(&l); } else { f.set_solid_fill(ChartSolidFill::new().set_color(c)); }
        }
        if !s.dash.is_empty() || (s.width > 0.0 && rgb(&s.color).is_none() && k == "line") {
            let mut l = ChartLine::new();
            if let Some(c) = rgb(&s.color) { l.set_color(c); }
            if s.width > 0.0 { l.set_width(s.width as f64); }
            if s.dash == "dash" { l.set_dash_type(ChartLineDashType::Dash); } else if s.dash == "dot" { l.set_dash_type(ChartLineDashType::RoundDot); }
            f.set_line(&l);
        }
        se.set_format(&mut f);
        if matches!(k.as_str(), "line" | "scatter") {
            match s.marker.as_str() {
                "none" => { se.set_marker(ChartMarker::new().set_none()); }
                "circle" | "square" | "diamond" | "triangle" => { let t = match s.marker.as_str() { "circle" => ChartMarkerType::Circle, "square" => ChartMarkerType::Square, "diamond" => ChartMarkerType::Diamond, _ => ChartMarkerType::Triangle }; se.set_marker(ChartMarker::new().set_type(t)); }
                _ => {}
            }
            if s.smooth { se.set_smooth(true); }
        }
        if s.labels || ch.labels {
            let mut l = ChartDataLabel::new();
            match s.lwhat.as_str() { "name" => { l.show_series_name(); } "cat" => { l.show_category_name(); } "catval" => { l.show_category_name().show_value(); } _ => { l.show_value(); } }
            let line = matches!(k.as_str(), "line" | "scatter");
            match s.lpos.as_str() { "inside" if !line => { l.set_position(LP::InsideEnd); } "center" => { l.set_position(LP::Center); } "base" if !line => { l.set_position(LP::InsideBase); } "above" if line => { l.set_position(LP::Above); } "below" if line => { l.set_position(LP::Below); } "outside" if !line && k != "area" => { l.set_position(LP::OutsideEnd); } _ => {} }
            se.set_data_label(&l);
        }
        // Bars or points with their own colour.
        if let Some(n) = s.pts.iter().map(|p| p.i as usize + 1).max() {
            let pts: Vec<ChartPoint> = (0..n).map(|i| match s.pts.iter().find(|p| p.i as usize == i).and_then(|p| rgb(&p.color)) { Some(c) => ChartPoint::new().set_format(ChartFormat::new().set_solid_fill(ChartSolidFill::new().set_color(c))), None => ChartPoint::new() }).collect();
            se.set_points(&pts);
        }
        match s.trend.as_str() {
            "linear" => { se.set_trendline(ChartTrendline::new().set_type(ChartTrendlineType::Linear)); }
            "exp" => { se.set_trendline(ChartTrendline::new().set_type(ChartTrendlineType::Exponential)); }
            "avg" => { se.set_trendline(ChartTrendline::new().set_type(ChartTrendlineType::MovingAverage(s.period.max(2)))); }
            _ => {}
        }
        if s.y2 { se.set_secondary_axis(true); }
    }
    for (_, x) in &extra { main.combine(x); }
    if !ch.title.is_empty() { main.title().set_name(&ch.title); }
    match ch.legend.as_str() { "none" => { main.legend().set_hidden(); } "top" => { main.legend().set_position(ChartLegendPosition::Top); } "right" => { main.legend().set_position(ChartLegendPosition::Right); } "left" => { main.legend().set_position(ChartLegendPosition::Left); } _ => { main.legend().set_position(ChartLegendPosition::Bottom); } }
    let axis = |a: &mut rust_xlsxwriter::ChartAxis, d: &crate::model::ChartAxis, grid: bool| {
        if !d.title.is_empty() { a.set_name(&d.title); }
        if let Some(v) = d.min { a.set_min(v); }
        if let Some(v) = d.max { a.set_max(v); }
        if let Some(v) = d.major { a.set_major_unit(v); }
        if !d.fmt.is_empty() { a.set_num_format(&d.fmt); }
        a.set_major_gridlines(grid);
        if d.hide { a.set_hidden(true); }
        if let Some(r) = d.angle { a.set_font(rust_xlsxwriter::ChartFont::new().set_rotation(r)); }
        if d.every > 1 { a.set_label_interval(d.every.min(u16::MAX as u32) as u16); }
    };
    if !matches!(base, "pie" | "doughnut") {
        axis(main.x_axis(), &ch.x, ch.x.grid);
        axis(main.y_axis(), &ch.y, ch.y.grid);
        if ch.series.iter().any(|s| s.y2) { axis(main.y2_axis(), &ch.y2, ch.y2.grid); }
    }
    match ch.empty.as_str() { "zero" => { main.show_empty_cells_as(rust_xlsxwriter::ChartEmptyCells::Zero); } "span" => { main.show_empty_cells_as(rust_xlsxwriter::ChartEmptyCells::Connected); } _ => {} }
    if ch.table && matches!(base, "column" | "line" | "area") { main.set_data_table(&ChartDataTable::new().show_legend_keys(true)); }
    main.set_width(ch.w as u32).set_height(ch.h as u32);
    Some(main)
}

/// "B12" → (row 11, column 1), 0-based.
fn a1_index(a1: &str) -> Option<(u32, u16)> {
    let split = a1.find(|ch: char| ch.is_ascii_digit())?;
    let col = a1[..split].bytes().try_fold(0u32, |acc, b| b.is_ascii_uppercase().then(|| acc * 26 + (b - b'A' + 1) as u32))?;
    Some((a1[split..].parse::<u32>().ok()?.checked_sub(1)?, col.checked_sub(1)? as u16))
}

/// Standard base64 (a picture's data URL) to bytes; None when it is not valid.
pub(crate) fn unbase64(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| match c { b'A'..=b'Z' => Some(c - b'A'), b'a'..=b'z' => Some(c - b'a' + 26), b'0'..=b'9' => Some(c - b'0' + 52), b'+' => Some(62), b'/' => Some(63), _ => None };
    let v: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').map(val).collect::<Option<_>>()?;
    Some(v.chunks(4).flat_map(|c| { let n = c.iter().enumerate().fold(0u32, |n, (k, &x)| n | (x as u32) << (18 - 6 * k)); (0..c.len().saturating_sub(1)).map(move |k| (n >> (16 - 8 * k)) as u8) }).collect())
}
