//! cargo run --release -p datum-core --example bench -- 20000
use datum_core::{fields::Calc, query::Query, *};
use std::time::Instant;

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(20000);
    let mut p = Project::new("Bench", chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
    for i in 0..n {
        let lvl = if i % 50 == 0 { 0 } else { 1 };
        let mut t = p.new_task(&format!("Task {i}"), lvl, if lvl == 0 { 0 } else { 480 * (1 + i as i64 % 5) });
        if lvl == 1 && i % 50 > 1 {
            t.preds.push(Link { pred: t.uid - 1, kind: LinkType::FS, lag: 0, pct: false, elapsed: false });
        }
        p.tasks.push(t);
    }
    p.normalize();
    let t0 = Instant::now();
    let s = sched::schedule(&p).unwrap();
    let t1 = Instant::now();
    let c = Calc::new(&p, "%d-%b-%y", chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
    let t2 = Instant::now();
    let g = c.grid(&Query { cols: ["id", "name", "dur", "start", "finish", "preds", "res", "pct", "cost"].map(String::from).to_vec(), ..Query::default() });
    let t3 = Instant::now();
    let json = serde_json::to_string(&g).unwrap();
    let t4 = Instant::now();
    if std::env::var("ROW").is_ok() { println!("{}", serde_json::to_string(&g.rows[5]).unwrap()); }
    let checks = check::run(&c, &Default::default());
    let t5 = Instant::now();
    let size = serde_json::to_vec(&p).map(|v| v.len() / 1024).unwrap_or(0);
    let tv = Instant::now();
    let v = serde_json::to_value(&p).unwrap();
    println!("plan as JSON: {size} KB; to_value {:?}", tv.elapsed());
    drop(v);
    println!("{n} tasks, {} edges: schedule {:?}, calc {:?}, grid {:?}, json {:?} ({} KB), checks {:?} ({})", s.edges.len(), t1 - t0, t2 - t1, t3 - t2, t4 - t3, json.len() / 1024, t5 - t4, checks.len());
    wbs_case(&c);
    carry_case(&p);
    edit_cycle(p);
    sheets_case();
}

/// The WBS map at size: the map as it opens (folded), unfolded as far as it lays out, and left to right.
fn wbs_case(c: &Calc) {
    use datum_core::wbsmap::{map, MapOpts};
    for (k, o) in [("opens", MapOpts::default()), ("all levels", MapOpts { depth: Some(0), ..Default::default() }), ("left to right", MapOpts { dir: "lr".into(), ..Default::default() })] {
        let t = Instant::now();
        let m = map(c, &o);
        let tm = t.elapsed();
        let json = serde_json::to_string(&m).unwrap();
        println!("wbs map {k}: {} boxes (depth {}, capped {}), {:?} + json {:?} ({} KB)", m.nodes.len(), m.depth, m.capped, tm, t.elapsed() - tm, json.len() / 1024);
    }
}

/// Save back at size: the plan written as XER and Project XML with a field / an element per task and
/// a table / project parts the plan does not use, then imported, an edit, saved and written back.
fn carry_case(p: &Project) {
    let dir = std::env::temp_dir().join(format!("datum-bench-carry-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    for ext in ["xer", "xml"] {
        let f = dir.join(format!("plain.{ext}"));
        io::export(p, &f, "%d-%b-%y", today, &[]).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        let rich = if ext == "xer" {
            let mut out = String::new();
            let mut task = false;
            for l in text.lines() {
                if l.starts_with("%T\t") { task = l == "%T\tTASK"; if l == "%T\t%E" {} }
                if l == "%E" { out.push_str("%T\tLOCATION\n%F\tlocation_id\tlocation_name\n%R\t1\tSite A\n"); }
                out.push_str(l);
                if task && l.starts_with("%F\t") { out.push_str("\tlocation_id\tpriority_type2") }
                if task && l.starts_with("%R\t") { out.push_str("\t1\tPT_High") }
                out.push('\n');
            }
            out
        } else {
            text.replace("</Task>\n", "<GUID>{00000000-0000-0000-0000-000000000000}</GUID><Hyperlink>http://vendor/doc</Hyperlink></Task>\n").replacen("<SaveVersion>", "<Author>Vendor</Author><SaveVersion>", 1)
        };
        let g = dir.join(format!("rich.{ext}"));
        std::fs::write(&g, &rich).unwrap();
        let time = |path: &std::path::Path| { let t = Instant::now(); let io::Imported::Plan(q, _) = io::import(path).unwrap() else { panic!() }; (*q, t.elapsed()) };
        let (a, ta) = time(&f);
        let (b, tb) = time(&g);
        let size = |q: &Project| serde_json::to_vec(q).unwrap().len() / 1024;
        let mut bare = b.clone();
        bare.carry = Default::default();
        bare.revisions = Default::default();
        let mut doc = doc::Doc::new(b.clone());
        let uid = doc.p.tasks[5].uid;
        let te = Instant::now();
        doc.apply(doc::Op::Set { uid, field: "name".into(), value: "Edited".into() }, "%d-%b-%y").unwrap();
        let te = te.elapsed();
        let h = dir.join(format!("back.{ext}"));
        let tw = Instant::now();
        io::export(&doc.p, &h, "%d-%b-%y", today, &[]).unwrap();
        let tw = tw.elapsed();
        let tp = Instant::now();
        io::export(&a, &f, "%d-%b-%y", today, &[]).unwrap();
        let tp = tp.elapsed();
        println!("save back {ext}: file {} KB (+{} KB kept parts); import {ta:?} plain, {tb:?} with {} parts; .dplan {} KB, without kept parts or starting point {} KB, with kept parts only {} KB; edit {te:?}; export {tp:?} plain, {tw:?} written back ({} KB)",
            text.len() / 1024, (rich.len() - text.len()) / 1024, b.carry.count(), size(&b), size(&bare), size(&{ let mut x = b.clone(); x.revisions = Default::default(); x }), std::fs::metadata(&h).unwrap().len() / 1024);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sheets at size: a 5,000-row sheet with 5 formula columns and a report sheet of Tasks[…] lists, on a
/// plan of 2,000 tasks. Times a cell edit, a paste of 1,000 cells and a plan edit, each with the view
/// that follows (as the window asks for it): once rebuilding the workbook, once with the live one.
fn sheets_case() {
    let mut p = Project::new("Sheets", chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
    for i in 0..2000 {
        let lvl = if i % 50 == 0 { 0 } else { 1 };
        let mut t = p.new_task(&format!("Task {i}"), lvl, if lvl == 0 { 0 } else { 480 * (1 + i as i64 % 5) });
        if lvl == 1 && i % 50 > 1 { t.preds.push(Link { pred: t.uid - 1, kind: LinkType::FS, lag: 0, pct: false, elapsed: false }); }
        p.tasks.push(t);
    }
    let mut data = SheetData { name: "Data".into(), ..Default::default() };
    for r in 1..=5000 {
        data.cells.insert(format!("A{r}"), (r % 97).to_string());
        data.cells.insert(format!("B{r}"), format!("Item {r}"));
        for (col, f) in [("C", format!("=A{r}*2")), ("D", format!("=C{r}+A{r}")), ("E", format!("=IF(D{r}>100,\"big\",\"small\")")), ("F", format!("=D{r}/MAX(1,A{r})")), ("G", format!("=ROUND(F{r}*1.1,2)&\" \"&E{r}"))] {
            data.cells.insert(format!("{col}{r}"), f);
        }
    }
    let mut rep = SheetData { name: "Report".into(), ..Default::default() };
    for (a1, f) in [("A1", "=FILTER(Tasks[Name],Tasks[Critical])"), ("B1", "=SUM(Tasks[Cost])"), ("C1", "=COUNTIF(Tasks[Late],TRUE)"), ("D1", "=MAX(Tasks[Finish])"), ("E1", "=ProjectFinish"), ("F1", "=SUM(Data!C1:C5000)"), ("G1", "=SUMIFS(Tasks[Duration],Tasks[Level],1)")] {
        rep.cells.insert(a1.into(), f.into());
    }
    p.sheets = vec![data, rep];
    p.normalize();
    let mut d = doc::Doc::new(p);
    let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    let fmt = "%d-%b-%y";
    let uid = d.p.tasks[1001].uid;
    let edit = |i: usize, v: usize| match i {
        0 => doc::Op::SheetCells { k: 0, cells: vec![("A2500".into(), (v + 7).to_string())], fmt: None },
        1 => doc::Op::SheetCells { k: 0, cells: (1000..2000).map(|r| (format!("A{r}"), ((r + v) % 89).to_string())).collect(), fmt: None },
        _ => doc::Op::Set { uid, field: "dur".into(), value: format!("{}d", 3 + v % 4) },
    };
    let t = Instant::now();
    let c = Calc::new(&d.p, fmt, today);
    let first = Instant::now();
    let _ = sheet::sheet_view(&c, 0);
    let t2 = Instant::now();
    let _ = d.sheets().view(&c, 0);
    println!("sheets: plan calc {:?}, first view: rebuild {:?}, live {:?}", first - t, t2 - first, t2.elapsed());
    for (i, (name, k)) in [("cell edit", 0), ("paste 1,000 cells", 0), ("plan edit, report open", 1)].into_iter().enumerate() {
        let (mut full, mut live) = (vec![], vec![]);
        for v in 0..3 {
            d.apply(edit(i, v), fmt).unwrap();
            let c = Calc::new(&d.p, fmt, today);
            let t = Instant::now();
            let _ = sheet::sheet_view(&c, k);
            full.push(format!("{:?}", t.elapsed()));
            let t = Instant::now();
            d.sheets().book(&c);
            let (t1, n) = (Instant::now(), d.sheets().last_cells);
            let _ = d.sheets().view(&c, k);
            live.push(format!("{:?} (update {:?}, {n} formulas)", t.elapsed(), t1 - t));
        }
        println!("sheets {name}: rebuild {}; live {}", full.join(", "), live.join(", "));
    }
}

/// The edit cycle at size: an edit through `Doc::apply` (copy, normalize, schedule, undo step),
/// saving and opening the file.
fn rss() -> usize { std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split_whitespace().nth(1)?.parse::<usize>().ok()).unwrap_or(0) * 4096 / 1024 / 1024 }
fn edit_cycle(p: Project) {
    let before = rss();
    let copies: Vec<Project> = (0..5).map(|_| p.clone()).collect();
    println!("memory per copy of the plan: {} MB", (rss() - before) / 5);
    drop(copies);
    let mut d = doc::Doc::new(p);
    let uid = d.p.tasks[d.p.tasks.len() / 2 + 1].uid;
    for k in 0..3 {
        let t = Instant::now();
        d.apply(doc::Op::Set { uid, field: "dur".into(), value: format!("{}d", 3 + k) }, "%d-%b-%y").unwrap();
        println!("edit {k}: {:?}", t.elapsed());
    }
    let dir = std::env::temp_dir().join("datum-bench.dplan");
    let t = Instant::now();
    d.save(&dir).unwrap();
    let t1 = Instant::now();
    let e = doc::Doc::open(&dir).unwrap();
    println!("save {:?} ({} KB), open {:?} ({} tasks)", t1 - t, std::fs::metadata(&dir).map(|m| m.len() / 1024).unwrap_or(0), t1.elapsed(), e.p.tasks.len());
}
