//! cargo run --release -p datum-core --example bench -- 20000
use datum_core::{fields::Calc, query::Query, *};
use std::time::Instant;

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(20000);
    // ONLY=optimise runs the optimiser's sizes alone.
    if std::env::var("ONLY").as_deref() == Ok("optimise") { return optimise_case() }
    // ONLY=lob runs the line of balance and takt generation sizes alone.
    if std::env::var("ONLY").as_deref() == Ok("lob") { return lob_case() }
    // ONLY=4d runs the 4D link at 100,000 tasks and 200,000 objects alone.
    if std::env::var("ONLY").as_deref() == Ok("4d") { return link4d_case(n.max(1000)) }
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
    let q = p.clone();
    ledger_case(&p);
    cli_case(&p);
    edit_cycle(p);
    sheets_case();
    cal_case(q);
    level_case();
    optimise_case();
    lob_case();
    link4d_case(n);
    let hwm = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmHWM")).map(|l| l.split_whitespace().nth(1).unwrap_or("0").parse::<usize>().unwrap_or(0) / 1024));
    if let Some(m) = hwm { println!("peak memory of the whole run: {m} MB") }
}

/// The command line at size: the plan saved, then `update` (a period with progress for 2,000 tasks from a
/// CSV, the threshold check and the period closed; a dry run, then saved to another file) and `check`, as
/// `datum-cli` runs them (`cli::run`, so the times include reading and writing the files).
fn cli_case(p: &Project) {
    let dir = std::env::temp_dir().join("datum-bench-cli");
    let _ = std::fs::create_dir_all(&dir);
    let f = dir.join("plan.dplan");
    doc::Doc::new(p.clone()).save(&f).unwrap();
    let rows: String = p.tasks.iter().filter(|t| t.dur > 0).take(2000).enumerate().map(|(k, t)| format!("{},2026-11-0{},{}\n", t.code, 2 + k % 3, 10 + k % 80)).collect();
    std::fs::write(dir.join("progress.csv"), format!("Activity ID,Actual start,% complete\n{rows}")).unwrap();
    let run = |w: &[&str]| { let t = Instant::now(); let r = cli::run(&w.iter().map(|x| x.to_string()).collect::<Vec<_>>(), chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()); (t.elapsed(), r.map(|d| (d.code, d.text)).unwrap_or_else(|e| (e.code, e.msg))) };
    let (fs, csv, out) = (f.display().to_string(), dir.join("progress.csv").display().to_string(), dir.join("after.dplan").display().to_string());
    let (td, d) = run(&["update", &fs, "--status-date", "2026-11-13", "--progress", &csv, "--close", "--dry-run"]);
    let (tu, u) = run(&["update", &fs, "--status-date", "2026-11-13", "--progress", &csv, "--close", "--save", &out]);
    let (tc, c) = run(&["check", &out, "--fail-on", "none"]);
    let (tj, j) = run(&["check", &out, "--json", "--fail-on", "none"]);
    println!("command line on {} tasks: update --dry-run {td:?} (exit {}), update --save {tu:?} (exit {}; {}), check {tc:?} (exit {}; {}), check --json {tj:?} ({} KB)", p.tasks.len(), d.0, u.0, u.1.lines().skip(1).take(3).collect::<Vec<_>>().join(" | "), c.0, c.1.lines().next().unwrap_or("").chars().take(90).collect::<String>(), j.1.len() / 1024);
}

/// Closed periods at size: the headline figures, a period closed with its ledger (every task moved: the
/// second period after a status date that pushes all work), an edit after the close (the closed periods
/// checked unchanged), a pack for the past period, the ledger exported, and the whole reference corpus.
fn ledger_case(p: &Project) {
    let f = "%d-%b-%y";
    let mut d = doc::Doc::new(p.clone());
    let c = Calc::new(&d.p, f, chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
    let t = Instant::now();
    let fg = figures::of(&c);
    let tf = t.elapsed();
    let t = Instant::now();
    let _ = figures::quick(&c);
    let tq = t.elapsed();
    drop(c);
    d.apply(doc::Op::StatusDate { date: "2026-11-06".into() }, f).unwrap();
    let t = Instant::now();
    d.apply(doc::Op::Snapshot { label: "W45".into(), comment: String::new() }, f).unwrap();
    let t1 = t.elapsed();
    d.apply(doc::Op::StatusDate { date: "2026-11-13".into() }, f).unwrap();
    let t = Instant::now();
    d.apply(doc::Op::Snapshot { label: "W46".into(), comment: String::new() }, f).unwrap();
    let t2 = t.elapsed();
    let sn = &d.p.snapshots[1];
    let (moved, lines) = (sn.moved, sn.ledger.len());
    let uid = d.p.tasks[d.p.tasks.len() / 2 + 1].uid;
    let t = Instant::now();
    d.apply(doc::Op::Set { uid, field: "dur".into(), value: "4d".into() }, f).unwrap();
    let te = t.elapsed();
    let k = pack::Pack { name: "Weekly".into(), look: "blue".into(), period: Some(2), items: ["title", "figures", "ledger"].iter().map(|x| pack::Item { kind: x.to_string(), ..Default::default() }).collect(), ..Default::default() };
    let t = Instant::now();
    let deck = pack::build(&Calc::new(&d.p, f, chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()), &k);
    let tp = t.elapsed();
    let dir = std::env::temp_dir().join("datum-bench-ledger");
    let _ = std::fs::create_dir_all(&dir);
    let t = Instant::now();
    ledger::write(&dir.join("ledger.xlsx"), &d.p, 1, f).unwrap();
    let tx = t.elapsed();
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let t = Instant::now();
    let r = verify::run(&corpus, None).unwrap();
    let tv = t.elapsed();
    println!("closed periods on {} tasks: figures {tf:?} (quick {tq:?}, {} figures); close the first period {t1:?}; close the second with its ledger {t2:?} ({moved} tasks moved, {lines} kept); an edit after {te:?}; pack for the past period {tp:?} ({} slides); ledger to a workbook {tx:?}",
        p.tasks.len(), fg.figs.len(), deck.slides.len());
    println!("verify: the reference corpus, {} cases, {} values, {} failing: {tv:?}", r.cases.len(), r.cases.iter().map(|c| c.values.len()).sum::<usize>(), r.cases.iter().filter(|c| c.state == "fail").count());
}

/// Calendars at size: a project calendar with ten years of holidays and a yearly shutdown, a day-shift
/// task calendar, 200 people with their own leave (resource calendars on, every task on a person and the
/// task calendar), then working-time lookups on one calendar.
fn cal_case(mut p: Project) {
    let day = |y: i32, m: u32, d: u32| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap();
    let ex = |name: &str, from, to| Exception { name: name.into(), from, to, hours: vec![] };
    for y in 2026..2036 {
        for (m, d) in [(1, 1), (4, 3), (5, 1), (8, 15), (11, 11), (12, 25), (12, 26)] { p.calendars[0].exceptions.push(ex("Holiday", day(y, m, d), day(y, m, d))) }
        p.calendars[0].exceptions.push(ex("Shutdown", day(y, 7, 20), day(y, 8, 7)));
    }
    let mut dc = p.calendars[0].clone();
    dc.name = "Day".into();
    p.calendars.push(dc);
    let first = p.resources.iter().map(|r| r.uid).max().unwrap_or(0) + 1;
    for k in 0..200u32 {
        let leave = (0..20).map(|j| { let d = day(2026 + (j % 10) as i32, 1 + (k + j) % 12, 1 + (k * 7 + j) % 27); ex("Leave", d, d + chrono::Duration::days(4)) }).collect();
        p.resources.push(Resource { uid: first + k, name: format!("Person {k}"), kind: ResKind::Work, max: 1.0, exceptions: leave, ..Default::default() });
    }
    for (n, t) in p.tasks.iter_mut().enumerate() { t.cal = Some("Day".into()); t.res.push(Assign { res: first + (n % 200) as u32, units: 1.0, ..Default::default() }) }
    p.opts.res_cals = true;
    p.normalize();
    let t = Instant::now();
    let s = sched::schedule(&p).unwrap();
    let ts = t.elapsed();
    let w = cal::WorkCal::new(&p.calendars[0]);
    let a = cal::at(p.start);
    let t = Instant::now();
    let mut x = 0i64;
    for k in 0..1_000_000i64 { x += w.day_minutes(cal::date_of(a + (k % 3650) * cal::DAY)) }
    let tday = t.elapsed();
    let t = Instant::now();
    for k in 0..100_000i64 { x += w.add(a + (k % 3000) * cal::DAY, 480 * (1 + k % 40)) }
    let tadd = t.elapsed();
    let t = Instant::now();
    for k in 0..100_000i64 { x += w.between(a + (k % 1000) * cal::DAY, a + (k % 1000 + 700) * cal::DAY) }
    let tbetween = t.elapsed();
    println!("calendars: {} tasks on 200 people's calendars ({} calendars): schedule {ts:?}; 1,000,000 day lookups {tday:?}, 100,000 adds {tadd:?}, 100,000 two-year spans {tbetween:?} ({})", p.tasks.len(), s.cals.len(), x % 7);
}

/// Levelling at size: 2,000 tasks in 40 parallel chains on 10 people, each person booked on four
/// tasks at once, some of them split.
fn level_case() {
    let mut p = Project::new("Level", chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
    for k in 0..10u32 { p.resources.push(Resource { uid: k + 1, name: format!("Person {k}"), kind: ResKind::Work, max: 1.0, ..Default::default() }) }
    for i in 0..2000usize {
        let mut t = p.new_task(&format!("Task {i}"), 0, 480 * (1 + i as i64 % 4));
        if i >= 40 { t.preds.push(Link { pred: t.uid - 40, kind: LinkType::FS, lag: 0, pct: false, elapsed: false }) }
        if i % 7 == 0 { t.splits = vec![(480, 480)]; t.dur = t.dur.max(960) }
        t.res.push(Assign { res: (i % 10) as u32 + 1, units: 1.0, ..Default::default() });
        p.tasks.push(t);
    }
    p.normalize();
    let t = Instant::now();
    let v = level::preview(&p, &[]).unwrap();
    let tp = t.elapsed();
    let mut q = p.clone();
    let t = Instant::now();
    let n = level::level(&mut q, &[]).unwrap();
    println!("levelling: 2000 tasks on 10 people: preview {tp:?} ({} moved, overbooked days {} -> {}), level {:?} ({n} delays)", v.moved.len(), v.over_before, v.over_after, t.elapsed());
}

/// Resource optimisation at 1,000, 10,000 and 100,000 tasks: chains of 50 tasks, two chains per
/// person (so everyone is overbooked), the default settings (3 s budget, iterations by size): time per
/// candidate, the shortest finish against today's levelling, and the memory at the end of each size.
fn optimise_case() {
    let hwm = || std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmHWM")).map(|l| l.split_whitespace().nth(1).unwrap_or("0").parse::<usize>().unwrap_or(0) / 1024)).unwrap_or(0);
    for n in std::env::var("SIZES").map(|s| s.split(",").map(|x| x.parse().unwrap()).collect::<Vec<usize>>()).unwrap_or(vec![1000usize, 10_000, 100_000]) {
        let mut p = Project::new("Optimise", chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        let chains = n / 50;
        let people = (chains / 2).max(2) as u32;
        for k in 0..people { p.resources.push(Resource { uid: k + 1, name: format!("Person {k}"), kind: ResKind::Work, max: 1.0, ..Default::default() }) }
        for i in 0..n {
            let mut t = p.new_task(&format!("Task {i}"), 0, 480 * (1 + i as i64 % 4));
            if i >= chains { t.preds.push(Link { pred: t.uid - chains as u32, kind: LinkType::FS, lag: if i % 11 == 0 { 480 } else { 0 }, pct: false, elapsed: false }) }
            t.res.push(Assign { res: (i as u32 * 7 + i as u32 / chains as u32) % people + 1, units: 1.0, ..Default::default() });
            p.tasks.push(t);
        }
        p.normalize();
        let t = Instant::now();
        let o = optimise::optimise(&p, &[], &optimise::Settings::default()).unwrap();
        let el = t.elapsed();
        let (f, l) = (&o.options[0], o.options.last().unwrap());
        println!("optimise: {n} tasks on {people} people: {el:?} ({} of {} candidates, {:.1} ms per candidate, search {} ms{}); shortest finish +{} days ({}{}) against today's levelling +{} days{} (no levelling: {} days); peak {} -> {}; memory {} MB",
            o.candidates, o.iterations, o.search_ms as f64 / o.candidates.max(1) as f64, o.search_ms, if o.budget_hit { ", budget reached" } else { "" },
            f.days, f.moved, if f.repaired { ", repaired" } else { "" }, l.days, if l.estimated { " (estimated)" } else { "" }, (o.base_finish - o.start) / 1440, l.peak, f.peak, hwm());
    }
}

/// Line of balance and takt planning at 1,000, 10,000 and 100,000 tasks: 20 trades through n / 20 zones
/// (10 zones a level), generated as a takt train (one operation: generate and schedule), generated again
/// (nothing added), then the line of balance of it with every check on (the window's payload and its size).
fn lob_case() {
    for n in std::env::var("SIZES").map(|s| s.split(",").map(|x| x.parse().unwrap()).collect::<Vec<usize>>()).unwrap_or(vec![1000usize, 10_000, 100_000]) {
        let mut p = Project::new("Takt", chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        let zones = n / 20;
        let mut ids = vec![];
        for lv in 0..zones.div_ceil(10) {
            let l = lob::put(&mut p, lob::Location { name: format!("Level {}", lv + 1), ..Default::default() }).unwrap();
            for z in 0..10.min(zones - lv * 10) { ids.push(lob::put(&mut p, lob::Location { name: format!("L{} zone {}", lv + 1, z + 1), parent: l, qty: 120.0, unit: "m²".into(), ..Default::default() }).unwrap()) }
        }
        let t = takt::Train { name: "Fit-out".into(), zones: ids, takt: 2.0, start: None, wagons: (0..20).map(|k| takt::Wagon { name: format!("Trade {k}"), takts: 1 + (k % 3) as u32, buffer: (k % 4 == 0) as u32, ..Default::default() }).collect(), ..Default::default() };
        let mut d = doc::Doc::new(p);
        let t0 = Instant::now();
        d.apply(doc::Op::Takt { train: t, delete: false }, "%Y-%m-%d").unwrap();
        let gen = t0.elapsed();
        let t = d.p.locations.trains[0].clone();
        let t1 = Instant::now();
        let mut q = d.p.clone();
        let again = takt::generate(&mut q, t).unwrap();
        let regen = t1.elapsed();
        let c = Calc::new(&d.p, "%d-%b-%y", chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
        let o = lob::Opts { buffer_days: 1.0, one_trade: true, ..Default::default() };
        let t2 = Instant::now();
        let l = lob::lob(&c, &o);
        let lt = t2.elapsed();
        let js = serde_json::to_string(&l).unwrap();
        println!("lob: {} tasks ({zones} zones, 20 trades): takt generate + schedule {gen:?} (again {regen:?}: {} added, {} updated); line of balance {lt:?} ({} lines, {} cells, {} warnings, payload {} KB)",
            d.p.tasks.len(), again.added, again.updated, l.lines.len(), l.lines.iter().map(|x| x.cells.len()).sum::<usize>(), l.warnings.len() + l.more, js.len() / 1024);
    }
}

/// The 4D link at size: a model of two objects per task (equipment, lines, and components on the lines)
/// written as a .dlayout and read, linked by rules on line numbers (one per 100 lines, literal), rules on
/// kind, and a link by hand for every tenth piece of equipment; then the checks, the dialog's view, a
/// date's preview, the 4D file, an edit with the model in the plan, and the plan saved and opened.
fn link4d_case(n: usize) {
    use datum_core::link4d;
    let mut p = Project::new("4D", chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
    for i in 0..n {
        let lvl = if i % 50 == 0 { 0 } else { 1 };
        let mut t = p.new_task(&format!("Task {i}"), lvl, if lvl == 0 { 0 } else { 480 * (1 + i as i64 % 5) });
        if lvl == 1 && i % 50 > 1 { t.preds.push(Link { pred: t.uid - 1, kind: LinkType::FS, lag: 0, pct: false, elapsed: false }); }
        p.tasks.push(t);
    }
    p.normalize();
    let uids: Vec<u32> = p.tasks.iter().filter(|t| t.level == 1).map(|t| t.uid).collect();
    // The model: n/5 equipment, n/5 lines with 8 components each (2n objects for n tasks).
    let (ne, nl) = (n / 5, n / 5);
    let mut eq = Vec::with_capacity(ne);
    for k in 0..ne { eq.push(serde_json::json!({ "id": k, "uid": format!("e{k}"), "tag": format!("P-{k:06}"), "kind": if k % 3 == 0 { "pump" } else { "vertical_vessel" }, "area": 1 + k % 20 })) }
    let kinds = ["gate", "check", "tee", "strainer", "globe", "reducer", "flange_pair", "support"];
    let mut ls = Vec::with_capacity(nl);
    for k in 0..nl { ls.push(serde_json::json!({ "id": k, "uid": format!("l{k}"), "number": format!("6\"-P-{k:06}-CS1"), "area": 1 + k % 20, "items": (0..8).map(|j| serde_json::json!({ "uid": format!("i{k}-{j}"), "kind": kinds[j], "tag": if j == 0 { format!("XV-{k}") } else { String::new() } })).collect::<Vec<_>>() })) }
    let areas: Vec<serde_json::Value> = (1..=20).map(|a| serde_json::json!({ "id": a, "name": format!("Area {a}"), "unit": "Unit 100" })).collect();
    let text = serde_json::json!({ "format": 1, "app": "Datum Layout", "name": "Bench", "areas": areas, "equipment": eq, "lines": ls }).to_string();
    let dir = std::env::temp_dir().join("datum-bench-4d");
    let _ = std::fs::create_dir_all(&dir);
    let mf = dir.join("model.dlayout");
    std::fs::write(&mf, &text).unwrap();
    let t0 = Instant::now();
    let m = link4d::read(&mf, "model.dlayout", "now").unwrap();
    let read = t0.elapsed();
    let objects = m.objects.len();
    let mut d = doc::Doc::new(p);
    let u = uids[uids.len() / 2];
    let te = Instant::now();
    d.apply(doc::Op::Set { uid: u, field: "dur".into(), value: "2d".into() }, "%Y-%m-%d").unwrap();
    let edit0 = te.elapsed();
    let t1 = Instant::now();
    d.apply(doc::Op::Link4dModel { model: Some(m.clone()) }, "%Y-%m-%d").unwrap();
    let put = t1.elapsed();
    // Rules: a literal line number for every 100th line (to a task each), pumps and vessels by kind, the rest by a wildcard.
    let mut rules: Vec<link4d::Rule> = (0..nl).step_by(100).map(|k| link4d::Rule { line: format!("6\"-P-{k:06}-CS1"), task: uids[k % uids.len()], ..Default::default() }).collect();
    rules.push(link4d::Rule { kind: "pump".into(), task: uids[1], ..Default::default() });
    rules.push(link4d::Rule { kind: "vertical_vessel".into(), task: uids[2], ..Default::default() });
    rules.push(link4d::Rule { line: "*-P-0*".into(), task: uids[3], ..Default::default() });
    let nr = rules.len();
    d.apply(doc::Op::Link4dRules { rules }, "%Y-%m-%d").unwrap();
    let objs: Vec<(String, String)> = (0..ne).step_by(10).map(|k| (format!("e{k}"), String::new())).collect();
    let t2 = Instant::now();
    for (k, ch) in objs.chunks(ne / 10 / 10 + 1).enumerate() { d.apply(doc::Op::Link4dLink { objects: ch.to_vec(), tasks: vec![uids[(k * 7919) % uids.len()]], role: link4d::Role::Build, remove: false }, "%Y-%m-%d").unwrap(); }
    let link = t2.elapsed();
    let c = Calc::new(&d.p, "%d-%b-%y", chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
    let t3 = Instant::now();
    let r = link4d::resolve(&d.p);
    let res = t3.elapsed();
    let t4 = Instant::now();
    let k = link4d::checks(&c, &r);
    let ck = t4.elapsed();
    let t5 = Instant::now();
    let v = link4d::view(&c, &link4d::Filter { kind: "gate".into(), ..Default::default() });
    let vt = t5.elapsed();
    let vjs = serde_json::to_string(&v).unwrap().len() / 1024;
    let day = chrono::NaiveDate::from_ymd_opt(2027, 3, 1).unwrap();
    let t6 = Instant::now();
    let pv = link4d::preview(&c, day, false);
    let pt = t6.elapsed();
    let pjs = serde_json::to_string(&pv).unwrap().len() / 1024;
    let t7 = Instant::now();
    let f = link4d::export_text(&c);
    let et = t7.elapsed();
    drop(c);
    // An edit with the model in the plan (copied by reference for Undo), and the plan saved and opened.
    let t8 = Instant::now();
    d.apply(doc::Op::Set { uid: u, field: "dur".into(), value: "3d".into() }, "%Y-%m-%d").unwrap();
    let edit = t8.elapsed();
    let pf = dir.join("plan.dplan");
    let t9 = Instant::now();
    d.save(&pf).unwrap();
    let save = t9.elapsed();
    let size = std::fs::metadata(&pf).map(|m| m.len() / 1024).unwrap_or(0);
    let t10 = Instant::now();
    let back = doc::Doc::open(&pf).unwrap();
    let open = t10.elapsed();
    assert_eq!(back.p.model4d.model.as_ref().map(|m| m.objects.len()), Some(objects));
    println!("4d: {} tasks, {objects} objects ({} linked, {nr} rules, {} by hand): read {read:?}; into the plan {put:?}; {} links by hand in 10 edits {link:?}; resolve {res:?}; checks {ck:?} ({} unlinked); view (gates) {vt:?} ({} of {}, {vjs} KB); preview {pt:?} ({} groups, {} in progress, {pjs} KB); 4D file {et:?} ({} KB); an edit {edit:?} (before the model {edit0:?}); save {save:?} ({size} KB), open {open:?}",
        d.p.tasks.len(), v.linked, d.p.model4d.links.len(), objs.len(), k[0].count, v.rows.len(), v.matching, pv.groups.len(), pv.active.len() + pv.more, f.len() / 1024);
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
    timesheet_cycle(&mut d);
    budget_cycle(&mut d);
    issues_cycle(&mut d);
    viewlib_cycle(&mut d);
    let dir = std::env::temp_dir().join("datum-bench.dplan");
    let t = Instant::now();
    d.save(&dir).unwrap();
    let t1 = Instant::now();
    let e = doc::Doc::open(&dir).unwrap();
    println!("save {:?} ({} KB), open {:?} ({} tasks)", t1 - t, std::fs::metadata(&dir).map(|m| m.len() / 1024).unwrap_or(0), t1.elapsed(), e.p.tasks.len());
}

/// The views library at size: a plan with 100 layouts (each with columns, a filter, a group and a sort)
/// and 50 saved filters; a library of 50 items (25 of the plan's layouts changed, 25 new filters) used
/// in the plan as one operation (Replace), a task edit with 100 layouts and their origins in the plan,
/// saving 100 views to the library, and the status of every item.
fn viewlib_cycle(d: &mut doc::Doc) {
    use datum_core::{layouts::Layout, query::{Filter, Rule}, viewlib};
    let f = "%d-%b-%y";
    let rule = |k: usize| Rule { field: "critical".into(), test: "equals".into(), value: if k % 2 == 0 { "Yes".into() } else { "No".into() }, ..Rule::default() };
    let filt = |k: usize| Filter { name: format!("Filter {k}"), rules: vec![rule(k), Rule { field: "pct".into(), test: "is less than".into(), value: format!("{}", k % 100), ..Rule::default() }], summaries: true, highlight: false };
    let lay = |k: usize, zoom: f64| Layout { name: format!("Layout {k:03}"), view: "gantt".into(), table: "Entry".into(), cols: d.p.columns.clone(), filter: filt(k), group: vec!["res".into()], sort: vec![("start".into(), false)], level: 2, zoom };
    d.p.layouts.list = (0..100).map(|k| lay(k, 14.0)).collect();
    d.p.ui["filters"] = serde_json::to_value((0..50).map(filt).collect::<Vec<_>>()).unwrap();
    let uid = d.p.tasks[d.p.tasks.len() / 2 + 5].uid;
    let mut tb = vec![];
    for k in 0..3 { let t = Instant::now(); d.apply(doc::Op::Set { uid, field: "dur".into(), value: format!("{}d", 7 + k) }, f).unwrap(); tb.push(t.elapsed()); }
    let mut lib = viewlib::Library::default();
    let t = Instant::now();
    viewlib::save(&mut lib, &d.p, &(0..100).map(|k| ("layout".to_string(), format!("Layout {k:03}"))).collect::<Vec<_>>(), viewlib::Clash::Replace, chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap().and_hms_opt(9, 0, 0).unwrap()).unwrap();
    let ts = t.elapsed();
    let saved = lib.items.len();
    // 50 items: 25 of the layouts with another zoom (clashes, replaced), 25 filters the plan lacks.
    let mut items: Vec<viewlib::Item> = lib.items.iter().filter(|i| i.kind == "layout").take(25).cloned().map(|mut i| { i.body["zoom"] = serde_json::json!(40.0); i }).collect();
    items.extend((100..125).map(|k| viewlib::Item { id: format!("f{k}"), kind: "filter".into(), name: format!("Filter {k}"), body: serde_json::to_value(filt(k)).unwrap(), ..Default::default() }));
    let mut l2 = viewlib::Library { items: items.clone(), ..Default::default() };
    viewlib::tidy(&mut l2);
    let t = Instant::now();
    let pv = viewlib::preview(&d.p, &l2.items, &[]).unwrap();
    let tp = t.elapsed();
    let t = Instant::now();
    d.apply(doc::Op::LibraryUse { items: l2.items.clone(), with: vec![], on_clash: viewlib::Clash::Replace }, f).unwrap();
    let tu = t.elapsed();
    let mut te = vec![];
    for k in 0..3 { let t = Instant::now(); d.apply(doc::Op::Set { uid, field: "dur".into(), value: format!("{}d", 4 + k) }, f).unwrap(); te.push(t.elapsed()); }
    let t = Instant::now();
    let v = viewlib::view(&d.p, &l2, &[]);
    let tv = t.elapsed();
    println!("views library: save 100 layouts with what they use {ts:?} ({saved} items); 50 items into a plan with 100 layouts: preview {tp:?} ({} clashes), use (one edit) {tu:?}; task edits with 100 layouts before {tb:?}, after the use (with {} layouts and {} origins) {te:?}; status of {} items {tv:?} ({} in this plan)",
        pv.clashes.len(), d.p.layouts.list.len(), d.p.library.len(), v.mine.len(), v.mine.iter().filter(|r| r.status == "in").count());
}

/// The budget at size: an account on every WBS summary, contingency and reserve, 2,000 approved
/// changes and a funding source; then an edit of one account, a task edit with the budget in the plan,
/// a new change, and the Budget view and the funding check worked out.
fn budget_cycle(d: &mut doc::Doc) {
    use datum_core::budget::{Account, Change, Fund, Tranche, CONTINGENCY, RESERVE};
    let p = &mut d.p;
    let sums: Vec<u32> = (0..p.tasks.len()).filter(|&i| p.is_summary(i)).map(|i| p.tasks[i].uid).collect();
    p.budget.accounts = sums.iter().map(|&task| Account { task, original: 1000.0, code: String::new() }).chain([Account { task: CONTINGENCY, original: 1e7, code: String::new() }, Account { task: RESERVE, original: 5e6, code: String::new() }]).collect();
    p.budget.changes = (1..=2000u32).map(|id| Change { id, number: format!("BC-{id:04}"), from: CONTINGENCY, to: sums[id as usize % sums.len()], amount: 100.0, status: "Approved".into(), title: "Draw down".into(), ..Default::default() }).collect();
    p.budget.funds = vec![Fund { id: 1, name: "Equity".into(), tranches: vec![Tranche { from: Some(p.start), amount: 5e7 }], note: String::new() }];
    p.normalize();
    let f = "%d-%b-%y";
    let t = Instant::now();
    d.apply(doc::Op::BudgetChange(Change { from: CONTINGENCY, to: sums[0], amount: 50.0, title: "One more".into(), ..Default::default() }), f).unwrap();
    let tc = t.elapsed();
    let uid = d.p.tasks[d.p.tasks.len() / 2 + 1].uid;
    let t = Instant::now();
    d.apply(doc::Op::Set { uid, field: "dur".into(), value: "4d".into() }, f).unwrap();
    let te = t.elapsed();
    let c = Calc::new(&d.p, f, d.p.start);
    let t = Instant::now();
    let o = datum_core::budget::view(&c);
    let tv = t.elapsed();
    let t = Instant::now();
    let fu = datum_core::budget::funding_view(&c, "month");
    println!("budget: {} accounts, {} changes; add a change {tc:?}; a task edit with the budget {te:?}; the Budget view {tv:?} ({} rows); the funding check {:?} ({} months)", d.p.budget.accounts.len(), d.p.budget.changes.len(), o.rows.len(), t.elapsed(), fu.ends.len());
}

/// The threshold rules at size: every built-in rule on (the budget above in the plan; every task breaking
/// the float rule), worked out at
/// the status date, a check that raises the issues (one edit), a task edit with the register in the plan,
/// a second check (nothing new), and the Issues view.
fn issues_cycle(d: &mut doc::Doc) {
    let f = "%d-%b-%y";
    let mut rs = datum_core::issues::rules(&d.p);
    // Every rule on; the float rule set so every unfinished task breaks it (the worst case: capped per rule).
    for r in rs.iter_mut() {
        r.on = true;
        match r.metric.as_str() { "health" => r.limit = 101.0, "float" => r.limit = 1e6, _ => {} }
    }
    d.apply(doc::Op::IssueRules { rules: rs.clone() }, f).unwrap();
    let c = Calc::new(&d.p, f, d.p.start);
    let t = Instant::now();
    let found = datum_core::issues::evaluate(&c, &rs, false);
    let te = t.elapsed();
    let mut per: Vec<(String, std::time::Duration)> = vec![];
    for r in &rs { let one = [r.clone()]; let t = Instant::now(); let _ = datum_core::issues::evaluate(&c, &one, false); per.push((r.metric.clone(), t.elapsed())); }
    per.sort_by_key(|x| std::cmp::Reverse(x.1));
    drop(c);
    let t = Instant::now();
    d.apply(doc::Op::IssueCheck { on: Some(d.p.start) }, f).unwrap();
    let tc = t.elapsed();
    let uid = d.p.tasks[d.p.tasks.len() / 2 + 3].uid;
    let t = Instant::now();
    d.apply(doc::Op::Set { uid, field: "dur".into(), value: "3d".into() }, f).unwrap();
    let ted = t.elapsed();
    let t = Instant::now();
    d.apply(doc::Op::IssueCheck { on: Some(d.p.start) }, f).unwrap();
    let tc2 = t.elapsed();
    let c = Calc::new(&d.p, f, d.p.start);
    let t = Instant::now();
    let v = datum_core::issues::view(&c);
    println!("issues: {} rules on, {} breaches (at most {} a rule); evaluated in {te:?} (slowest: {}); a check (an edit) {tc:?}, again {tc2:?}; a task edit with {} issues in the plan {ted:?}; the Issues view {:?}",
        rs.len(), found.breaches.len(), datum_core::issues::MAX_BREACHES, per.iter().take(3).map(|(k, t)| format!("{k} {t:?}")).collect::<Vec<_>>().join(", "), d.p.issues.items.len(), t.elapsed());
    let _ = v;
}

/// The timesheet at size: 200 people with hours over a year (50 tasks each, a month of hours on each),
/// then a booked cell (an edit), one person's week and everyone's.
fn timesheet_cycle(d: &mut doc::Doc) {
    let p = &mut d.p;
    let first = p.resources.iter().map(|r| r.uid).max().unwrap_or(0) + 1;
    for k in 0..200u32 { p.resources.push(Resource { uid: first + k, name: format!("Person {k}"), kind: ResKind::Work, max: 1.0, ..Default::default() }) }
    let leaves: Vec<usize> = (0..p.tasks.len()).filter(|&i| !p.is_summary(i)).collect();
    let start = p.start;
    for (n, &i) in leaves.iter().enumerate().take(10_000) {
        let res = first + (n % 200) as u32;
        p.tasks[i].res.push(Assign { res, units: 1.0, ..Default::default() });
        p.hours.rows.push(timesheet::Booked { res, task: p.tasks[i].uid, from: start + chrono::Duration::days(((n / 200) * 7) as i64 % 330), h: vec![8.0; 30] });
    }
    p.normalize();
    let rows: usize = p.hours.rows.iter().map(|b| b.h.len()).sum();
    let (res, task, day) = { let b = &d.p.hours.rows[d.p.hours.rows.len() / 2]; (b.res, b.task, b.from) };
    let t = Instant::now();
    d.apply(doc::Op::Hours { cells: vec![(res, task, day, 6.5)], add: false }, "%d-%b-%y").unwrap();
    let te = t.elapsed();
    let s = sched::schedule(&d.p).unwrap();
    let t = Instant::now();
    let w = timesheet::week(&d.p, &s, day, Some(res), "assigned");
    let t1 = t.elapsed();
    let t = Instant::now();
    let all = timesheet::week(&d.p, &s, day, None, "assigned");
    println!("timesheet: {} rows, {rows} days of hours; book a cell {te:?}; one person's week {t1:?} ({} rows); everyone's week {:?} ({} people)", d.p.hours.rows.len(), w.people.iter().map(|x| x.rows.len()).sum::<usize>(), t.elapsed(), all.people.len());
}
