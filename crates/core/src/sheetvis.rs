//! Sheets beyond values: tables that grow with their data, sparklines (which cells each one reads),
//! row and column outlines (group, collapse, show a level), and tracing a cell's precedents and
//! dependents. The window draws what these give.
use crate::model::{sheet_range, Project, SheetData, SheetTable};
use crate::sheet::col_name;
use gridcraft_core::CellRef;
use gridcraft_formula::ast::{Expr, SheetSel};
use std::collections::BTreeMap;

type Rect = (u32, u32, u32, u32);
/// A cell and the cells it reads.
type Reads = ((u32, u32), Vec<(u32, u32)>);
fn a1(r: u32, c: u32) -> String { format!("{}{}", col_name(c), r + 1) }
fn range_text((r0, c0, r1, c1): Rect) -> String { if (r0, c0) == (r1, c1) { a1(r0, c0) } else { format!("{}:{}", a1(r0, c0), a1(r1, c1)) } }

/// The cells a sparkline group reads: each cell of `loc` (a column or row of cells) and the cells of
/// its row (or column) of `src`. A single cell reads the whole source. At most 500 values each.
pub fn spark_cells(loc: Rect, src: Rect) -> Vec<Reads> {
    let (h, w) = (src.2 - src.0 + 1, src.3 - src.1 + 1);
    let cells: Vec<(u32, u32)> = (loc.0..=loc.2.min(loc.0 + 5000)).flat_map(|r| (loc.1..=loc.3.min(loc.1 + 500)).map(move |c| (r, c))).collect();
    let n = cells.len() as u32;
    let row = |i: u32| (src.1..=src.3).map(|c| (src.0 + i, c)).take(500).collect::<Vec<_>>();
    let col = |i: u32| (src.0..=src.2).map(|r| (r, src.1 + i)).take(500).collect::<Vec<_>>();
    cells.into_iter().enumerate().map(|(i, at)| {
        let i = i as u32;
        let list = if n == 1 { (src.0..=src.2).flat_map(|r| (src.1..=src.3).map(move |c| (r, c))).take(500).collect() }
            else if h == n && (loc.1 == loc.3 || w != n) { row(i) } else if w == n { col(i) } else { vec![] };
        (at, list)
    }).collect()
}

/// Typing in the row just under a table (within its columns) or the column just right of it (within
/// its rows) makes the table take it in; a table with a total row does not grow down. The sheet's
/// AutoFilter on a table grows with it.
pub fn grow_tables(s: &mut SheetData, set: &[(String, String)]) {
    let typed: Vec<(u32, u32)> = set.iter().filter(|x| !x.1.is_empty()).filter_map(|x| CellRef::parse(&x.0)).map(|r| (r.row, r.col)).collect();
    if typed.is_empty() { return }
    for i in 0..s.tables.len() {
        let Some((r0, c0, mut r1, mut c1)) = sheet_range(&s.tables[i].range) else { continue };
        let old = s.tables[i].range.clone();
        while !s.tables[i].total && typed.iter().any(|&(r, c)| r == r1 + 1 && c >= c0 && c <= c1) { r1 += 1 }
        while typed.iter().any(|&(r, c)| c == c1 + 1 && r >= r0 && r <= r1) && c1 - c0 < 499 { c1 += 1 }
        let new = range_text((r0, c0, r1, c1));
        // Not over another table.
        if new == old || s.tables.iter().enumerate().any(|(j, t)| j != i && sheet_range(&t.range).is_some_and(|g| g.0 <= r1 && r0 <= g.2 && g.1 <= c1 && c0 <= g.3)) { continue }
        if let Some(f) = s.filter.as_mut().filter(|f| sheet_range(&f.range) == sheet_range(&old).map(|g| (g.0, g.1, g.2 - u32::from(s.tables[i].total), g.3))) { f.range = range_text((r0, c0, r1 - u32::from(s.tables[i].total), c1)); }
        s.tables[i].range = new;
    }
}

/// Formats `range` as a table (its first row the headings): a total row adds SUBTOTAL formulas under the
/// numeric columns (`numeric`: which columns, from the left) and "Total" under the first. Returns the
/// table and the cells to write.
pub fn new_table(s: &SheetData, range: &str, total: bool, numeric: &[bool], style: &str) -> Result<(SheetTable, Vec<(String, String)>), String> {
    let (r0, c0, r1, c1) = sheet_range(range).ok_or("Choose the cells of the table.")?;
    if r1 == r0 { return Err("A table needs a row of headings and at least one row under it.".into()) }
    if s.tables.iter().any(|t| sheet_range(&t.range).is_some_and(|g| g.0 <= r1 + u32::from(total) && r0 <= g.2 && g.1 <= c1 && c0 <= g.3)) { return Err("These cells are already part of a table.".into()) }
    let mut cells = vec![];
    if total {
        for c in c0..=c1 {
            let i = (c - c0) as usize;
            let v = if numeric.get(i).copied().unwrap_or(false) { format!("=SUBTOTAL(109,{}:{})", a1(r0 + 1, c), a1(r1, c)) } else if c == c0 { "Total".into() } else { continue }; // i18n
            cells.push((a1(r1 + 1, c), v));
        }
    }
    let name = (1..).map(|i| format!("Table{i}")).find(|n| !s.tables.iter().any(|t| t.name.eq_ignore_ascii_case(n))).unwrap_or_default();
    Ok((SheetTable { range: range_text((r0, c0, r1 + u32::from(total), c1)), name, style: style.into(), total, ..Default::default() }, cells))
}

/// One outline change on rows (or columns) `from..=to` of `levels`, hiding and showing lines in `hidden`:
/// "group" and "ungroup" raise or lower their level (1 to 7); "collapse" and "expand" hide or show the
/// group at `from` (the run of lines around it at its level or deeper, or at `level` when given);
/// "level" shows the lines above `level` and hides the rest, as the level buttons do.
pub fn outline(levels: &mut BTreeMap<u32, u8>, hidden: &mut Vec<u32>, act: &str, from: u32, to: u32, level: u8) -> Result<(), String> {
    let (from, to) = (from.min(to), from.max(to).min(from.min(to) + 100_000));
    let lv = |l: &BTreeMap<u32, u8>, x: u32| l.get(&x).copied().unwrap_or(0);
    match act {
        "group" => {
            if (from..=to).any(|x| lv(levels, x) >= 7) { return Err("Groups go seven levels deep at most.".into()) }
            for x in from..=to { *levels.entry(x).or_insert(0) += 1; }
        }
        "ungroup" => {
            if (from..=to).all(|x| lv(levels, x) == 0) { return Err("These lines are not grouped.".into()) }
            for x in from..=to { if let Some(l) = levels.get_mut(&x) { *l -= 1; if *l == 0 { levels.remove(&x); hidden.retain(|h| *h != x); } } }
        }
        "collapse" | "expand" => {
            let l = if level > 0 { level } else { lv(levels, from) };
            if l == 0 { return Err("This line is not in a group.".into()) }
            let (mut a, mut b) = (from, from);
            while a > 0 && lv(levels, a - 1) >= l { a -= 1 }
            while lv(levels, b + 1) >= l { b += 1 }
            if act == "collapse" { hidden.extend(a..=b) } else { hidden.retain(|h| *h < a || *h > b) }
        }
        "level" => {
            let l = level.max(1);
            let hide: Vec<u32> = levels.iter().filter(|x| *x.1 >= l).map(|x| *x.0).collect();
            let show: Vec<u32> = levels.iter().filter(|x| *x.1 < l).map(|x| *x.0).collect();
            hidden.retain(|h| !show.contains(h));
            hidden.extend(hide);
        }
        _ => return Err(format!("Unknown outline change: {act}")),
    }
    hidden.sort_unstable();
    hidden.dedup();
    Ok(())
}

/// The ranges a formula reads (on its own sheet as "B2:C4", on another as "Sheet!B2"), and the tables
/// it reads by name; a defined name is followed to the ranges it stands for (a name kept for the host
/// sheet first, then a workbook name; names inside names up to four deep).
fn reads(f: &str, host: &str, names: &[crate::model::DefName], depth: u8) -> Vec<(String, Rect)> {
    let body = f.trim_start_matches('=');
    if crate::sheet::too_deep(body) { return vec![] }
    let Ok(e) = gridcraft_formula::parse(body) else { return vec![] };
    let mut out = vec![];
    let mut named = vec![];
    e.walk(&mut |x| match x {
        Expr::Name(n) => {
            let d = names.iter().find(|d| d.sheet.eq_ignore_ascii_case(host) && d.name.eq_ignore_ascii_case(n)).or_else(|| names.iter().find(|d| d.sheet.is_empty() && d.name.eq_ignore_ascii_case(n)));
            if let Some(d) = d.filter(|_| depth < 4) { named.push(d.formula.clone()) }
        }
        Expr::Ref(r) => {
            let g = r.range();
            let sheet = match &r.sheet { SheetSel::Named(n) => n.clone(), SheetSel::Span(a, _) => a.clone(), _ => host.to_string() };
            out.push((sheet, (g.start.row, g.start.col, g.end.row, g.end.col)));
        }
        Expr::Struct(s) if !s.table.is_empty() => out.push((s.table.clone(), (0, 0, 0, 0))),
        _ => {}
    });
    for f in named { out.extend(reads(&f, host, names, depth + 1)) }
    out
}

/// Trace Precedents (`dependents` false) or Dependents of cell `at` on tab `k`: the ranges on this tab
/// ("B2:B9"), and the cells on other tabs or the tables read ("Sheet2!C4", "Tasks").
pub fn trace(p: &Project, k: usize, at: &str, dependents: bool) -> Vec<String> {
    let (Some(s), Some(c)) = (p.sheets.get(k), CellRef::parse(at)) else { return vec![] };
    let here = |n: &str| n.eq_ignore_ascii_case(&s.name);
    let mut out: Vec<String> = vec![];
    if !dependents {
        for (sheet, g) in s.cells.get(at).filter(|f| f.starts_with('=')).map(|f| reads(f, &s.name, &p.names, 0)).unwrap_or_default() {
            let t = if here(&sheet) { range_text(g) } else if g == (0, 0, 0, 0) && !p.sheets.iter().any(|x| x.name.eq_ignore_ascii_case(&sheet)) { sheet } else { format!("{sheet}!{}", range_text(g)) };
            if !out.contains(&t) { out.push(t) }
        }
        return out;
    }
    for t in &p.sheets {
        for (a, f) in t.cells.iter().filter(|x| x.1.starts_with('=')) {
            if reads(f, &t.name, &p.names, 0).iter().any(|(n, g)| here(n) && c.row >= g.0 && c.row <= g.2 && c.col >= g.1 && c.col <= g.3) {
                let x = if t.name == s.name { a.clone() } else { format!("{}!{a}", t.name) };
                if out.len() < 2000 { out.push(x) }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparklines_read_rows_or_columns() {
        let r = spark_cells((1, 5, 3, 5), (1, 1, 3, 4));
        assert_eq!(r[0], ((1, 5), vec![(1, 1), (1, 2), (1, 3), (1, 4)]), "a column of sparklines reads the source row by row");
        assert_eq!(r[2].1[0], (3, 1));
        let r = spark_cells((5, 1, 5, 2), (0, 1, 3, 2));
        assert_eq!(r[1], ((5, 2), vec![(0, 2), (1, 2), (2, 2), (3, 2)]), "a row of sparklines reads it column by column");
        assert_eq!(spark_cells((0, 0, 0, 0), (0, 1, 1, 2))[0].1.len(), 4, "one cell reads it all");
    }

    #[test]
    fn tables_grow_with_typing() {
        let mut s = SheetData { tables: vec![SheetTable { range: "A1:C3".into(), name: "Table1".into(), ..Default::default() }], filter: Some(crate::model::SheetFilter { range: "A1:C3".into(), cols: vec![] }), ..Default::default() };
        grow_tables(&mut s, &[("B4".into(), "x".into()), ("A5".into(), "y".into())]);
        assert_eq!((s.tables[0].range.as_str(), s.filter.as_ref().unwrap().range.as_str()), ("A1:C5", "A1:C5"), "rows typed under it join it, with the filter");
        grow_tables(&mut s, &[("D1".into(), "New".into())]);
        assert_eq!(s.tables[0].range, "A1:D5");
        grow_tables(&mut s, &[("F9".into(), "far".into()), ("A6".into(), String::new())]);
        assert_eq!(s.tables[0].range, "A1:D5", "far cells and clearing do not");
        s.tables[0].total = true;
        grow_tables(&mut s, &[("A6".into(), "x".into())]);
        assert_eq!(s.tables[0].range, "A1:D5", "a total row stays last");
    }

    #[test]
    fn a_table_with_a_total_row() {
        let s = SheetData::default();
        let (t, cells) = new_table(&s, "B2:D5", true, &[false, true, true], "green").unwrap();
        assert_eq!((t.range.as_str(), t.name.as_str(), t.style.as_str()), ("B2:D6", "Table1", "green"));
        assert_eq!(cells, vec![("B6".to_string(), "Total".to_string()), ("C6".into(), "=SUBTOTAL(109,C3:C5)".into()), ("D6".into(), "=SUBTOTAL(109,D3:D5)".into())]);
        let s = SheetData { tables: vec![t], ..Default::default() };
        assert!(new_table(&s, "D4:E9", false, &[], "").is_err(), "no overlap");
        assert!(new_table(&s, "F1:F1", false, &[], "").is_err(), "headings and rows");
        assert_eq!(new_table(&s, "F1:G3", false, &[], "").unwrap().0.name, "Table2");
    }

    #[test]
    fn outlines_group_collapse_and_show_levels() {
        let (mut l, mut h) = (BTreeMap::new(), vec![]);
        outline(&mut l, &mut h, "group", 2, 6, 0).unwrap();
        outline(&mut l, &mut h, "group", 3, 4, 0).unwrap();
        assert_eq!(l, BTreeMap::from([(2, 1), (3, 2), (4, 2), (5, 1), (6, 1)]));
        outline(&mut l, &mut h, "collapse", 3, 3, 0).unwrap();
        assert_eq!(h, vec![3, 4], "the inner group");
        outline(&mut l, &mut h, "collapse", 5, 5, 0).unwrap();
        assert_eq!(h, vec![2, 3, 4, 5, 6], "the outer group, inner rows too");
        outline(&mut l, &mut h, "expand", 2, 2, 1).unwrap();
        assert!(h.is_empty());
        outline(&mut l, &mut h, "level", 0, 0, 2).unwrap();
        assert_eq!(h, vec![3, 4], "level 2 shows level-1 rows");
        outline(&mut l, &mut h, "level", 0, 0, 1).unwrap();
        assert_eq!(h, vec![2, 3, 4, 5, 6]);
        outline(&mut l, &mut h, "ungroup", 2, 6, 0).unwrap();
        assert_eq!((l.clone(), h.clone()), (BTreeMap::from([(3, 1), (4, 1)]), vec![3, 4]), "lines back at level 0 show");
        for _ in 0..6 { outline(&mut l, &mut h, "group", 3, 3, 0).unwrap(); }
        assert!(outline(&mut l, &mut h, "group", 3, 3, 0).is_err(), "seven levels at most");
        assert!(outline(&mut l, &mut h, "ungroup", 9, 9, 0).is_err() && outline(&mut l, &mut h, "collapse", 9, 9, 0).is_err());
    }

    #[test]
    fn trace_precedents_and_dependents() {
        let cells = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let p = Project { sheets: vec![SheetData { name: "Cost".into(), cells: cells(&[("A1", "5"), ("A2", "=A1*2"), ("B1", "=SUM(A1:A2)+Data!C3+SUM(Tasks[Cost])"), ("C1", "=$A$1")]), ..Default::default() },
            SheetData { name: "Data".into(), cells: cells(&[("C3", "1"), ("D1", "=Cost!A1")]), ..Default::default() }], ..Default::default() };
        assert_eq!(trace(&p, 0, "B1", false), vec!["A1:A2", "Data!C3", "Tasks"]);
        assert!(trace(&p, 0, "A1", false).is_empty(), "a value reads nothing");
        assert_eq!(trace(&p, 0, "A1", true), vec!["A2", "B1", "C1", "Data!D1"]);
        assert_eq!(trace(&p, 1, "C3", true), vec!["Cost!B1"]);
        // Defined names lead to their cells, both ways; a name kept for one sheet wins there.
        let mut p = p;
        p.names = vec![crate::model::DefName { name: "Rate".into(), formula: "=Data!$C$3".into(), ..Default::default() }, crate::model::DefName { name: "Both".into(), formula: "=Rate+Cost!A1".into(), ..Default::default() },
            crate::model::DefName { name: "Rate".into(), formula: "=Cost!A2".into(), sheet: "Data".into(), ..Default::default() }];
        p.sheets[0].cells.insert("E1".into(), "=Rate*2".into());
        p.sheets[1].cells.insert("E2".into(), "=Rate+Both".into());
        assert_eq!(trace(&p, 0, "E1", false), vec!["Data!C3"]);
        assert_eq!(trace(&p, 1, "E2", false), vec!["Cost!A2", "Cost!A1"], "the sheet's own Rate, inside Both too");
        assert_eq!(trace(&p, 1, "C3", true), vec!["Cost!B1", "Cost!E1"], "Data's own Rate does not read C3");
        assert_eq!(trace(&p, 0, "A1", true), vec!["A2", "B1", "C1", "Data!D1", "Data!E2"], "through Both");
    }
}
