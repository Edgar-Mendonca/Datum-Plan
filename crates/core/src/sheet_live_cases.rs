//! The live workbook: worked out only where something changed, it shows exactly what a workbook
//! built and worked out from scratch shows; a formula that runs away stops with #CALC!.
use crate::{doc::{Doc, Op}, fields::Calc, *};
use chrono::NaiveDate;
use std::time::{Duration, Instant};

const FMT: &str = "%d-%b-%y";
fn today() -> NaiveDate { NaiveDate::from_ymd_opt(2026, 11, 10).unwrap() }
fn plan(sheets: &[(&str, &[(&str, &str)])]) -> Doc {
    let mut p = templates::build(&templates::TEMPLATES[2], NaiveDate::from_ymd_opt(2026, 10, 26).unwrap());
    for (name, cells) in sheets { p.sheets.push(SheetData { name: name.to_string(), cells: cells.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), ..Default::default() }) }
    p.names.push(DefName { name: "VAT".into(), formula: "0.2".into(), comment: String::new(), sheet: String::new() });
    Doc::new(p)
}
fn json<T: serde::Serialize>(v: &T) -> String { serde_json::to_string(v).unwrap() }

/// Every tab, and a few dashboard formulas, as the live workbook shows them against a workbook built from scratch.
fn same(doc: &Doc, step: &str) {
    let c = Calc::new(&doc.p, FMT, today());
    for k in 0..doc.p.sheets.len() {
        assert_eq!(json(&doc.sheets().view(&c, k)), json(&sheet::sheet_view(&c, k)), "tab {k} after {step}");
    }
    let items: Vec<(String, String)> = ["=SUM(S1!A1:E30)", "=S2!A1", "=FILTER(Tasks[Name],Tasks[Critical])", "=ProjectFinish", "=COUNT(S1!C:C)"].iter().map(|f| (f.to_string(), String::new())).collect();
    assert_eq!(json(&doc.sheets().eval(&c, &items)), json(&sheet::eval(&c, &items)), "dashboard after {step}");
}

/// xorshift, for repeatable cases.
fn rnd(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }

#[test]
fn incremental_equals_full_on_random_edits() {
    let mut doc = plan(&[("S1", &[("A1", "5"), ("B1", "=A1*2")]), ("S2", &[("A1", "=SUM(S1!A1:A30)"), ("B1", "=S1!B1+1")])]);
    same(&doc, "start");
    let forms = [
        "=A{r}+B{q}", "=SUM(A1:A20)", "=S2!B{r}*2", "=SEQUENCE(3)", "=FILTER(Tasks[Name],Tasks[Critical])", "=SUM(Tasks[Cost])+A1",
        "=ProjectFinish-ProjectStart", "=VAT*A{q}", "=COUNTA(Resources[Name])", "=IFERROR(INDEX(S1!A1:A30,3),0)", "=UNIQUE(A1:A10)",
        "=Plan!H2", "=COUNTIF(Tasks[Duration],\">2\")", "=MAX(Tasks[Finish])", "=S1!C{r}&\"x\"", "=ROWS(Tasks[Name])", "=TaskCount*2",
    ];
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    for step in 0..120 {
        let k = rnd(&mut s, 2);
        let cell = |s: &mut u64| format!("{}{}", ["A", "B", "C", "D", "E"][rnd(s, 5)], 1 + rnd(s, 30));
        let o = match rnd(&mut s, 10) {
            0..=3 => {
                let r = 1 + rnd(&mut s, 30);
                let v = match rnd(&mut s, 3) { 0 => (rnd(&mut s, 100)).to_string(), 1 => format!("t{}", rnd(&mut s, 9)), _ => forms[rnd(&mut s, forms.len())].replace("{r}", &r.to_string()).replace("{q}", &(1 + rnd(&mut s, 30)).to_string()) };
                Op::SheetCells { k, cells: vec![(cell(&mut s), v)], fmt: None }
            }
            4 => Op::SheetCells { k, cells: (0..20).map(|_| (cell(&mut s), String::new())).collect(), fmt: None },
            5 => Op::SheetCells { k, cells: (1..=30).map(|r| (format!("A{r}"), ((r * 7 + step) % 11).to_string())).collect(), fmt: None },
            6 => { let i = 1 + rnd(&mut s, doc.p.tasks.len() - 1); Op::Set { uid: doc.p.tasks[i].uid, field: "dur".into(), value: format!("{}d", 1 + rnd(&mut s, 9)) } }
            7 => Op::Insert { at: 1 + rnd(&mut s, doc.p.tasks.len() - 1), name: format!("New {step}"), ms: false },
            8 => Op::SheetInsert { k, cols: rnd(&mut s, 3) == 0, at: rnd(&mut s, 20) as u32, count: if rnd(&mut s, 2) == 0 { 1 } else { -1 } },
            _ => Op::Names { names: vec![DefName { name: "VAT".into(), formula: format!("0.{}", 1 + rnd(&mut s, 8)), comment: String::new(), sheet: String::new() }] },
        };
        let what = format!("step {step}: {o:?}");
        if doc.apply(o, FMT).is_ok() { same(&doc, &what) }
        if step % 40 == 39 { doc.undo(); same(&doc, &format!("undo at {step}")) }
    }
}

#[test]
fn a_cell_edit_works_out_only_what_reads_it() {
    let mut cells: Vec<(String, String)> = (1..=500).flat_map(|r| [(format!("A{r}"), r.to_string()), (format!("B{r}"), format!("=A{r}*2")), (format!("C{r}"), format!("=SUM(Tasks[Cost])+B{r}"))]).collect();
    cells.push(("D1".into(), "=ProjectFinish".into()));
    let refs: Vec<(&str, &str)> = cells.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let mut doc = plan(&[("S1", &refs)]);
    same(&doc, "start");
    doc.apply(Op::SheetCells { k: 0, cells: vec![("A7".into(), "70".into())], fmt: None }, FMT).unwrap();
    same(&doc, "edit");
    // A7, then B7 and C7 (D1 reads a name, so it is always worked out again).
    assert!(doc.sheets().last_cells <= 4, "{}", doc.sheets().last_cells);
    // A plan edit: the 500 cells that read Tasks[Cost] (and the name), not the 500 that read only the sheet.
    let uid = doc.p.tasks[3].uid;
    doc.apply(Op::Set { uid, field: "dur".into(), value: "9d".into() }, FMT).unwrap();
    same(&doc, "plan edit");
    assert!(doc.sheets().last_cells <= 502, "{}", doc.sheets().last_cells);
    // Nothing changed: nothing is worked out.
    let c = Calc::new(&doc.p, FMT, today());
    doc.sheets().view(&c, 0);
    assert_eq!(doc.sheets().last_cells, 0);
}

#[test]
fn cross_sheet_spills_and_inserted_rows_follow() {
    let mut doc = plan(&[("S1", &[("A1", "=SEQUENCE(4)"), ("C1", "=SUM(A1:A4)")]), ("S2", &[("A1", "=S1!C1*10"), ("B1", "=COUNT(S1!A:A)")])]);
    same(&doc, "start");
    for o in [
        Op::SheetCells { k: 0, cells: vec![("A1".into(), "=SEQUENCE(6)".into())], fmt: None },
        Op::SheetCells { k: 0, cells: vec![("A3".into(), "x".into())], fmt: None },
        Op::SheetCells { k: 0, cells: vec![("A3".into(), String::new())], fmt: None },
        Op::SheetInsert { k: 0, cols: false, at: 0, count: 2 },
        Op::SheetInsert { k: 0, cols: false, at: 0, count: -1 },
        Op::SheetInsert { k: 0, cols: true, at: 1, count: 1 },
    ] {
        let what = format!("{o:?}");
        doc.apply(o, FMT).unwrap();
        same(&doc, &what);
    }
    let c = Calc::new(&doc.p, FMT, today());
    let v = doc.sheets().view(&c, 1).unwrap();
    assert!(v.cells.iter().any(|x| x.0 == "A1" && x.2 == "100"), "{:?}", v.cells);
}

#[test]
fn a_runaway_formula_stops_quickly_and_the_rest_stays() {
    let mut doc = plan(&[("S1", &[("A1", "2"), ("B1", "=A1*3")])]);
    doc.sheets().budget = Duration::from_millis(150);
    let slow = "=SUM(MAKEARRAY(3000,3000,LAMBDA(r,c,r*c)))";
    // The same formula filled down: found once, all stopped.
    let mut cells: Vec<(String, String)> = (2..=6).map(|r| (format!("C{r}"), slow.to_string())).collect();
    cells.push(("A2".into(), "=A1+1".into()));
    doc.apply(Op::SheetCells { k: 0, cells, fmt: None }, FMT).unwrap();
    let c = Calc::new(&doc.p, FMT, today());
    let t = Instant::now();
    let v = doc.sheets().view(&c, 0).unwrap();
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    let shown = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
    assert_eq!((shown("B1"), shown("A2"), shown("C2"), shown("C6")), ("6".into(), "3".into(), "#CALC!".into(), "#CALC!".into()));
    assert_eq!(v.stopped, ["C2", "C3", "C4", "C5", "C6"]);
    // Later edits work out at once, and stay stopped until the formula changes.
    doc.apply(Op::SheetCells { k: 0, cells: vec![("A1".into(), "5".into()), ("C6".into(), "=A1".into())], fmt: None }, FMT).unwrap();
    let c = Calc::new(&doc.p, FMT, today());
    let t = Instant::now();
    let v = doc.sheets().view(&c, 0).unwrap();
    // Under 400 ms: re-running the four stopped formulas would take at least 4 × 150 ms (CI runners are slow).
    assert!(t.elapsed() < Duration::from_millis(400), "{:?}", t.elapsed());
    assert!(v.cells.iter().any(|x| x.0 == "B1" && x.2 == "15") && v.cells.iter().any(|x| x.0 == "C6" && x.2 == "5"));
    assert_eq!(v.stopped, ["C2", "C3", "C4", "C5"]);
    // A dashboard formula that runs away shows #CALC!; the others their values.
    // A budget of its own: formulas stopped above may still be finishing in the background, and on a slow runner they
    // can starve a quick one of a 75 ms share (the runaway one still needs seconds).
    doc.sheets().budget = Duration::from_millis(600);
    let got = doc.sheets().eval(&c, &[(slow.into(), String::new()), ("=S1!B1".into(), String::new())]);
    assert_eq!((got[0][0][0].0.as_str(), got[1][0][0].0.as_str()), ("#CALC!", "15"));
}
