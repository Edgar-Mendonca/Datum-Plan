//! Update from Spreadsheet: progress measured in a workbook (one row per activity) brought into the
//! plan, matched by Activity ID (or unique ID, WBS or name), never by row position. The preview lists
//! every change before anything is applied; applying is one Undo step through the task fields, so
//! the progress counts as measured, not assumed.
use crate::{doc, fields::Calc, model::Project};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The fields a column can bring in, in the order they are applied (an actual start before the
/// % complete that would otherwise fill it in, the finish last).
pub const FIELDS: [(&str, &str, &[&str]); 6] = [
    ("astart", "Actual start", &["actual start", "act start", "started", "a. start"]),
    ("pct", "% complete", &["% complete", "%complete", "percent complete", "progress", "% done", "complete", "%"]),
    ("phys", "Physical % complete", &["physical"]),
    ("rem", "Remaining duration", &["remaining"]),
    ("adur", "Actual duration", &["actual duration", "act dur"]),
    ("afinish", "Actual finish", &["actual finish", "act finish", "finished", "a. finish"]),
];
/// What identifies the task on a row.
pub const KEYS: [(&str, &str, &[&str]); 4] = [
    ("code", "Activity ID", &["activity id", "activity", "act id", "task code", "code"]),
    ("uid", "Unique ID", &["unique id", "uid"]),
    ("wbs", "WBS", &["wbs", "outline"]),
    ("name", "Task name", &["task name", "name", "description", "activity name"]),
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mapping {
    /// The row holding the column titles (0-based); the rows after it are read.
    pub header: usize,
    /// The column with the task's key, and which key it is (code, uid, wbs, name).
    pub key: usize,
    pub key_by: String,
    /// Column → field (astart, pct, phys, rem, adur, afinish); "" or absent: not read.
    pub cols: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Change { pub uid: u32, pub code: String, pub name: String, pub field: String, pub was: String, pub now: String }

#[derive(Debug, Default, Serialize)]
pub struct Preview {
    pub changes: Vec<Change>,
    /// The edits to apply (uid, field, value), only those that change something.
    pub cells: Vec<(u32, String, String)>,
    /// Rows read, tasks matched, and what was left out.
    pub rows: usize,
    pub matched: usize,
    pub missing: Vec<String>,
    pub summaries: Vec<String>,
    pub errors: Vec<String>,
}

/// The column titles' best guesses: (header row, key column, key kind, field per column).
pub fn guess(rows: &[Vec<String>]) -> Mapping {
    let hit = |h: &str, words: &[&str]| { let h = h.trim().to_lowercase(); words.iter().filter(|w| if w.len() <= 2 { h == **w } else { h.contains(*w) }).map(|w| w.len()).max() };
    // The header is the first of the first 20 rows naming a key and a field.
    let score = |r: &Vec<String>| r.iter().filter(|c| KEYS.iter().any(|k| hit(c, k.2).is_some()) || FIELDS.iter().any(|f| hit(c, f.2).is_some())).count();
    let header = (0..rows.len().min(20)).max_by_key(|&k| (score(&rows[k]), std::cmp::Reverse(k))).unwrap_or(0);
    let head = rows.get(header).cloned().unwrap_or_default();
    let (key, key_by) = KEYS.iter().find_map(|k| head.iter().position(|c| hit(c, k.2).is_some()).map(|c| (c, k.0.to_string()))).unwrap_or((0, "code".into()));
    let mut cols = vec![String::new(); head.len()];
    for f in FIELDS {
        // The column naming it most closely (longest matching words), not the key column.
        if let Some(c) = head.iter().enumerate().filter(|&(c, _)| c != key && cols[c].is_empty()).filter_map(|(c, h)| hit(h, f.2).map(|n| (n, c))).max_by_key(|&(n, c)| (n, std::cmp::Reverse(c))).map(|x| x.1) {
            cols[c] = f.0.to_string();
        }
    }
    Mapping { header, key, key_by, cols }
}

/// A % complete as typed: "45", "45 %", or a share (0.45) when the whole column is shares.
fn pct(v: &str, shares: bool) -> Option<String> {
    let n: f64 = v.trim().trim_end_matches('%').trim().replace(',', ".").parse().ok()?;
    let n = if shares && !v.contains('%') { n * 100.0 } else { n };
    (0.0..=100.0).contains(&n).then(|| format!("{}", n.round() as i64))
}

/// The rows read against the plan, before any value is tried: rows, tasks matched, keys not in the
/// plan, summaries and problems, and the values wanted (field order, uid, field, value; a % as a
/// whole number), in row order. The command line's `update` takes these as the period's entries.
pub fn read(c0: &Calc, rows: &[Vec<String>], m: &Mapping) -> (Preview, Vec<(usize, u32, String, String)>) {
    let mut out = Preview::default();
    let (p, s) = (c0.p, &c0.s);
    let norm = |x: &str| x.trim().to_lowercase();
    let key_of = |i: usize| match m.key_by.as_str() { "uid" => p.tasks[i].uid.to_string(), "wbs" => c0.text(i, "wbs"), "name" => p.tasks[i].name.clone(), _ => p.tasks[i].code.clone() };
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    for i in 0..p.tasks.len() { let k = norm(&key_of(i)); if !k.is_empty() { index.entry(k).or_default().push(i) } }
    let data: Vec<&Vec<String>> = rows.iter().skip(m.header + 1).filter(|r| r.iter().any(|c| !c.trim().is_empty())).collect();
    // A % column of shares (0.45 for 45 %): every value at most 1 and one of them not whole.
    let shares: Vec<bool> = (0..m.cols.len()).map(|c| {
        let vs: Vec<f64> = data.iter().filter_map(|r| r.get(c)).filter(|v| !v.contains('%')).filter_map(|v| v.trim().parse::<f64>().ok()).collect();
        !vs.is_empty() && vs.iter().all(|&x| (0.0..=1.0).contains(&x)) && vs.iter().any(|x| x.fract() != 0.0)
    }).collect();
    let mut wanted: Vec<(usize, u32, String, String)> = vec![];
    for r in &data {
        let k = r.get(m.key).map(|x| x.trim()).unwrap_or("");
        if k.is_empty() { continue }
        out.rows += 1;
        let hits = index.get(&norm(k)).cloned().unwrap_or_default();
        let Some(&i) = hits.first() else { out.missing.push(k.to_string()); continue };
        if hits.len() > 1 { out.errors.push(format!("{k}: {} tasks have this {}; the first is used.", hits.len(), KEYS.iter().find(|x| x.0 == m.key_by).map_or("key", |x| x.1))) }
        if s.summary[i] { out.summaries.push(k.to_string()); continue }
        out.matched += 1;
        for (c, f) in m.cols.iter().enumerate() {
            let Some(order) = FIELDS.iter().position(|x| x.0 == f) else { continue };
            let v = r.get(c).map(|x| x.trim()).unwrap_or("");
            if v.is_empty() { continue }
            let v = if matches!(f.as_str(), "pct" | "phys") { match pct(v, shares[c]) { Some(x) => x, None => { out.errors.push(format!("{k}: {v} is not a percentage.")); continue } } } else { v.to_string() };
            wanted.push((order, p.tasks[i].uid, f.clone(), v));
        }
    }
    (out, wanted)
}

/// What applying `m` to `rows` would change in the plan, without changing it.
pub fn preview(p: &Project, fmt: &str, today: NaiveDate, rows: &[Vec<String>], m: &Mapping) -> Preview {
    let c0 = Calc::new(p, fmt, today);
    let (mut out, mut wanted) = read(&c0, rows, m);
    // Applied in field order, each on its own, so one bad value leaves the rest.
    wanted.sort_by_key(|x| x.0);
    let mut d = doc::Doc::new(p.clone());
    for (_, uid, f, v) in wanted {
        let was = d.p.clone();
        match d.apply(doc::Op::Set { uid, field: f.clone(), value: v.clone() }, fmt) {
            Ok(_) if d.p.tasks != was.tasks => out.cells.push((uid, f, v)),
            Ok(_) => {}
            Err(e) => { let t = &d.p.tasks[d.p.idx(uid).unwrap_or(0)]; out.errors.push(format!("{}: {v} for {} — {e}", if t.code.is_empty() { &t.name } else { &t.code }, FIELDS.iter().find(|x| x.0 == f).map_or("", |x| x.1))) }
        }
    }
    // What changed, field by field, as the task sheet shows it.
    let c1 = Calc::new(&d.p, fmt, today);
    let mut seen = std::collections::HashSet::new();
    for (uid, ..) in &out.cells {
        if !seen.insert(*uid) { continue }
        let (Some(i0), Some(i1)) = (p.idx(*uid), d.p.idx(*uid)) else { continue };
        for f in ["astart", "pct", "phys", "rem", "afinish"] {
            let (a, b) = (c0.text(i0, f), c1.text(i1, f));
            if a != b { out.changes.push(Change { uid: *uid, code: p.tasks[i0].code.clone(), name: p.tasks[i0].name.clone(), field: f.into(), was: a, now: b }) }
        }
    }
    out
}
