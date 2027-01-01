//! The reference corpus runner (`datum-cli verify`): every case folder under the corpus holds an
//! input plan, `case.json` (id, suite, title, source, the settings it depends on, the input's
//! checksum, operations to apply first) and `expected.json` (values worked out by hand, each with a
//! `why` line showing the arithmetic). The runner opens the input, applies the operations, reads each
//! value with its probe and compares it with the expected one at its tolerance. A value with no
//! expected answer is "not run", never "pass". Self-authored and independent cases are counted apart.
use crate::cal::{at, DAY};
use crate::doc::{Doc, Op};
use crate::fields::Calc;
use crate::model::*;
use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FMT: &str = "%Y-%m-%d";

/// FNV-1a 64 of a file's bytes, as "fnv1a64:<hex>" (an integrity check of the input, not a signature).
pub fn checksum(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    // CRLF read as LF, so a checkout on Windows (or an edit there) is the same input
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\r' && bytes.get(i + 1) == Some(&b'\n') { continue }
        h = (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)
    }
    format!("fnv1a64:{h:016x}")
}

/// One value of a case: what it is, its probe, the expected and the actual answer, and the result
/// (None: not run, no reference was supplied).
#[derive(Serialize, Debug, Clone, Default)]
pub struct ValueResult { pub what: String, pub probe: Value, pub expect: Value, pub got: Value, pub pass: Option<bool>, pub why: String }

/// One case: its identity and source, its state ("pass", "fail", "not run") and its values.
#[derive(Serialize, Debug, Clone, Default)]
pub struct CaseResult { pub id: String, pub suite: String, pub title: String, pub source: String, pub by: String, pub on: String, pub dir: String, pub state: String, pub error: String, pub values: Vec<ValueResult> }

/// The counts of one suite for one source ("self-authored" or "independent"; never added together).
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Total { pub source: String, pub suite: String, pub cases: usize, pub pass: usize, pub fail: usize, pub not_run: usize, pub values: usize, pub values_pass: usize, pub values_fail: usize, pub values_not_run: usize }

#[derive(Serialize, Debug, Clone, Default)]
pub struct Report { pub version: String, pub dir: String, pub cases: Vec<CaseResult>, pub totals: Vec<Total> }

impl Report {
    /// 0 when nothing failed, 1 when a value or case failed.
    pub fn code(&self) -> i32 { i32::from(self.cases.iter().any(|c| c.state == "fail")) }
}

/// The suites, in the order the results list them.
pub const SUITES: [&str; 11] = ["cpm", "calendars", "resources", "evm", "multiplan", "exchange", "risk", "period", "reporting", "linear", "link4d"];

/// Runs every case under `dir` (one folder per case, at any depth), or only one suite's.
pub fn run(dir: &Path, suite: Option<&str>) -> Result<Report, String> {
    if !dir.is_dir() { return Err(format!("{}: no such corpus folder.", dir.display())) }
    let mut found = vec![];
    find(dir, &mut found);
    found.sort();
    let mut cases = vec![];
    for f in found {
        let r = one(&f);
        if suite.is_none_or(|s| r.suite.eq_ignore_ascii_case(s)) { cases.push(r) }
    }
    cases.sort_by_key(|c| (SUITES.iter().position(|s| *s == c.suite).unwrap_or(99), c.id.clone()));
    let mut totals: Vec<Total> = vec![];
    for c in &cases {
        let t = match totals.iter_mut().position(|t| t.source == c.source && t.suite == c.suite) { Some(k) => &mut totals[k], None => { totals.push(Total { source: c.source.clone(), suite: c.suite.clone(), ..Default::default() }); totals.last_mut().unwrap() } };
        t.cases += 1;
        match c.state.as_str() { "pass" => t.pass += 1, "fail" => t.fail += 1, _ => t.not_run += 1 }
        for v in &c.values { t.values += 1; match v.pass { Some(true) => t.values_pass += 1, Some(false) => t.values_fail += 1, None => t.values_not_run += 1 } }
    }
    totals.sort_by_key(|t| (t.source != "self-authored", SUITES.iter().position(|s| *s == t.suite).unwrap_or(99)));
    Ok(Report { version: env!("CARGO_PKG_VERSION").into(), dir: dir.display().to_string(), cases, totals })
}

fn find(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() { if p.join("case.json").is_file() { out.push(p) } else { find(&p, out) } }
    }
}

/// Runs one case folder.
pub fn one(dir: &Path) -> CaseResult {
    let mut r = CaseResult { dir: dir.display().to_string(), state: "fail".into(), ..Default::default() };
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).map_err(|e| format!("{f}: {e}")).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| format!("{f}: {e}")));
    let case = match read("case.json") { Ok(v) => v, Err(e) => { r.error = e; return r } };
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    (r.id, r.suite, r.title) = (s(&case, "id"), s(&case, "suite"), s(&case, "title"));
    (r.source, r.by, r.on) = (s(&case["source"], "kind"), s(&case["source"], "by"), s(&case["source"], "on"));
    if !matches!(r.source.as_str(), "self-authored" | "independent") { r.error = "case.json: source.kind is self-authored or independent.".into(); return r }
    let exp = match read("expected.json") { Ok(v) => v, Err(_) => { r.state = "not run".into(); r.error = "No expected.json: the reference was not supplied.".into(); return r } };
    match run_case(dir, &case, &exp) {
        Ok(values) => {
            r.state = if values.iter().any(|v| v.pass == Some(false)) { "fail" } else if values.iter().all(|v| v.pass.is_none()) { "not run" } else { "pass" }.into();
            r.values = values;
        }
        Err(e) => r.error = e,
    }
    r
}

/// The plans of a case: the input, then (a master) its subplans from the same folder, each once.
struct Plans { main: Doc, more: Vec<(String, Project)>, file: PathBuf, notes: Vec<String> }

fn open(path: &Path) -> Result<(Project, Vec<String>), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if ext == "dplan" { return Ok((Doc::open(path)?.p, vec![])) }
    match crate::io::import_project(path, None)? { crate::io::Imported::Plan(p, n) => Ok((*p, n)), _ => Err("A table needs its columns mapped.".into()) }
}

fn run_case(dir: &Path, case: &Value, exp: &Value) -> Result<Vec<ValueResult>, String> {
    let input = case["input"].as_str().ok_or("case.json: no input.")?;
    let file = dir.join(input);
    let bytes = std::fs::read(&file).map_err(|e| format!("{input}: {e}"))?;
    let sum = checksum(&bytes);
    if case["checksum"].as_str() != Some(sum.as_str()) { return Err(format!("{input}: checksum {sum} differs from case.json ({}): the input changed.", case["checksum"].as_str().unwrap_or("none"))) }
    let (p, notes) = open(&file)?;
    let mut main = Doc::new(p);
    let mut more: Vec<(String, Project)> = vec![];
    let mut ids: Vec<String> = vec![main.p.id.clone()];
    for sp in main.p.subplans.clone() {
        let f = dir.join(crate::links::file_name(&sp.file));
        let (q, _) = open(&f)?;
        // A plan named twice (or a copy with the same identity) is counted once.
        if !q.id.is_empty() && ids.contains(&q.id) { continue }
        ids.push(q.id.clone());
        more.push((crate::links::file_name(&sp.file).to_string(), q));
    }
    if !more.is_empty() {
        let mut set: Vec<(String, Project)> = std::iter::once((input.to_string(), main.p.clone())).chain(more.iter().cloned()).collect();
        crate::links::update_all(&mut set).map_err(|e| format!("links: {e}"))?;
        main.p = set.remove(0).1;
        more = set;
    }
    for (k, o) in case["ops"].as_array().into_iter().flatten().enumerate() {
        let op: Op = serde_json::from_value(o.clone()).map_err(|e| format!("operation {}: {e}", k + 1))?;
        main.apply(op, FMT).map_err(|e| format!("operation {}: {e}", k + 1))?;
    }
    let today = case["today"].as_str().and_then(|d| NaiveDate::parse_from_str(d, FMT).ok()).or(main.p.status).unwrap_or(main.p.start);
    let x = Plans { main, more, file, notes };
    let c = Calc::new(&x.main.p, FMT, today);
    if let Some(e) = &c.error { return Err(e.clone()) }
    let mut out = vec![];
    for v in exp["values"].as_array().ok_or("expected.json: no values.")? {
        let probe = v["probe"].clone();
        let expect = v.get("expect").cloned().unwrap_or(Value::Null);
        let mut r = ValueResult { what: v["what"].as_str().unwrap_or("").into(), why: v["why"].as_str().unwrap_or("").into(), probe: probe.clone(), expect: expect.clone(), ..Default::default() };
        if v.get("expect").is_none() { out.push(r); continue }
        match read(&x, &c, &probe, today) {
            Ok(got) => { r.pass = Some(same(&got, &expect, v["tol"].as_f64().unwrap_or(1e-9))); r.got = got }
            Err(e) => { r.got = json!(format!("error: {e}")); r.pass = Some(false) }
        }
        out.push(r);
    }
    Ok(out)
}

fn same(a: &Value, b: &Value, tol: f64) -> bool {
    match (a, b) { (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap_or(f64::NAN) - y.as_f64().unwrap_or(f64::NAN)).abs() <= tol, _ => a == b }
}

/// An instant as "YYYY-MM-DD HH:MM".
fn inst(t: i64) -> String { (NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default().and_hms_opt(0, 0, 0).unwrap_or_default() + chrono::Duration::minutes(t)).format("%Y-%m-%d %H:%M").to_string() }
fn parse_inst(s: &str) -> Result<i64, String> {
    let t = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").map_err(|_| format!("{s}: an instant is YYYY-MM-DD HH:MM."))?;
    Ok(at(t.date()) + (t - t.date().and_hms_opt(0, 0, 0).unwrap_or_default()).num_minutes())
}
fn num(v: f64) -> Value { json!((v * 1e6).round() / 1e6) }
fn opt(v: Option<f64>) -> Value { v.map_or(Value::Null, num) }

/// Reads one value by its probe.
fn read(x: &Plans, c: &Calc, pr: &Value, today: NaiveDate) -> Result<Value, String> {
    let s = |k: &str| pr[k].as_str();
    // A task of the main plan, or of a subplan ("plan": its file).
    if let Some(name) = s("task") {
        let (p, cc);
        let c = match s("plan") { Some(f) => { p = &x.more.iter().find(|m| m.0 == f).ok_or(format!("No subplan {f}."))?.1; cc = Calc::new(p, FMT, today); &cc } None => c };
        let i = c.p.tasks.iter().position(|t| t.name == name || (!t.code.is_empty() && t.code == name)).ok_or(format!("No task {name}."))?;
        let (sc, dm) = (&c.s, c.p.day_min.max(1) as f64);
        return Ok(match s("f").unwrap_or("finish") {
            "es" => json!(inst(sc.es[i])), "ef" => json!(inst(sc.ef[i])), "ls" => json!(inst(sc.ls[i])), "lf" => json!(inst(sc.lf[i])),
            "tf" => num(sc.tf[i] as f64 / dm), "ff" => num(sc.ff[i] as f64 / dm), "work" => num(c.l.work[i] / 60.0), "cost" => num(c.l.cost[i]), "awork" => num(c.l.awork[i] / 60.0),
            "pv" => num(c.ev.pv[i]), "ev" => num(c.ev.ev[i]), "ac" => num(c.ev.ac[i]), "critical" => json!(sc.critical(c.p, i)),
            f => json!(c.text(i, f)),
        });
    }
    if let Some(k) = s("fig") { let f = crate::figures::of(c); return Ok(if pr["text"].as_bool() == Some(true) { json!(f.text(k)) } else { opt(f.get(k)) }) }
    if let Some(k) = s("summary") { return Ok(serde_json::to_value(c.summary()).map_err(|e| e.to_string())?[k].clone()) }
    if let Some(name) = s("cal") {
        let k = c.p.calendars.iter().position(|x| x.name == name).ok_or(format!("No calendar {name}."))?;
        let w = &c.s.cals[k];
        let from = parse_inst(s("at").ok_or("A calendar probe needs at.")?)?;
        let m = pr["min"].as_i64().unwrap_or(0);
        return Ok(match s("op").unwrap_or("add") {
            "add" => json!(inst(w.add(from, m))), "sub" => json!(inst(w.sub(from, m))), "next" => json!(inst(w.next_start(from))),
            "between" => json!(w.between(from, parse_inst(s("to").ok_or("between needs to.")?)?)),
            o => return Err(format!("Unknown calendar operation {o}.")),
        });
    }
    if let Some(k) = s("risk") {
        let o = crate::risk::SimOpts { iterations: pr["runs"].as_u64().unwrap_or(1000) as u32, low: pr["low"].as_f64().unwrap_or(0.0), high: pr["high"].as_f64().unwrap_or(0.0), seed: pr["seed"].as_u64().unwrap_or(1), dist: s("dist").unwrap_or("").into(), ..Default::default() };
        let r = crate::risk::simulate(&x.main.p, &o)?;
        let start = c.s.start.div_euclid(DAY);
        return Ok(match k {
            "p10" => json!(inst(r.p10)), "p50" => json!(inst(r.p50)), "p90" => json!(inst(r.p90)), "planned" => json!(inst(r.planned)),
            "mean_day" => { let n: usize = r.days.iter().map(|d| d.1).sum(); num(r.days.iter().map(|d| (d.0 - start) as f64 * d.1 as f64).sum::<f64>() / n.max(1) as f64) }
            k => return Err(format!("Unknown risk value {k}.")),
        });
    }
    if let Some(k) = s("mh") {
        let cs: Vec<Calc> = std::iter::once(&x.main.p).chain(x.more.iter().map(|m| &m.1)).map(|p| Calc::new(p, FMT, today)).collect();
        let named: Vec<(String, &Calc)> = cs.iter().map(|c| (c.p.name.clone(), c)).collect();
        let m = crate::progress::manhours(&named, s("unit").unwrap_or("month"), 0.0);
        let pk = s("package").unwrap_or("");
        let row = m.rows.iter().find(|r| r.package == pk && r.discipline == s("discipline").unwrap_or("")).ok_or(format!("No man-hours row {pk:?}."))?;
        return Ok(match k { "planned" => num(row.planned_total), "earned" => num(row.earned_total), "packages" => json!(m.packages), _ => return Err(format!("Unknown man-hours value {k}.")) });
    }
    if let Some(n) = pr["period"].as_u64() {
        let sn = x.main.p.snapshots.get((n as usize).wrapping_sub(1)).ok_or(format!("No closed period {n}."))?;
        if let Some(k) = s("pfig") { let f = crate::ledger::figs(sn, pr["corrected"].as_bool() == Some(true), FMT, &x.main.p.currency); return Ok(f.iter().find(|f| f.key == k).map_or(Value::Null, |f| if pr["text"].as_bool() == Some(true) { json!(f.text) } else { opt(f.value) })) }
        if let Some(t) = s("line") {
            let l = sn.ledger.iter().find(|l| l.name == t || l.id == t);
            let Some(l) = l else { return Ok(Value::Null) };
            let v = serde_json::to_value(l).map_err(|e| e.to_string())?;
            return Ok(v[s("f").unwrap_or("finish")].clone());
        }
        return Ok(match s("of").unwrap_or("") { "moved" => json!(sn.moved), "since" => json!(sn.since), "state" => json!(crate::ledger::state(sn)), "lines" => json!(sn.ledger.len()), "notes" => json!(sn.notes), o => return Err(format!("Unknown period value {o}.")) });
    }
    if let Some(k) = s("lob") {
        let o: crate::lob::Opts = if pr["opts"].is_object() { serde_json::from_value(pr["opts"].clone()).map_err(|e| e.to_string())? } else { c.p.locations.opts.clone() };
        let l = crate::lob::lob(c, &o);
        let day = |t: i64| json!(crate::cal::date_of(t).to_string());
        return Ok(match k {
            "lines" => json!(l.lines.iter().map(|x| x.name.clone()).collect::<Vec<_>>()),
            "rate" => { let x = l.lines.iter().find(|x| Some(x.name.as_str()) == s("line")).ok_or("No such line.")?; opt(match s("f").unwrap_or("plan") { "now" => x.rate_now, "actual" => x.rate_actual, _ => x.rate_plan }) }
            "warning" => {
                let Some(w) = l.warnings.iter().filter(|w| s("kind").is_none_or(|k| w.kind == k)).nth(pr["n"].as_u64().unwrap_or(0) as usize) else { return Ok(Value::Null) };
                match s("f").unwrap_or("text") { "location" => json!(l.rows[w.row].name), "date" => day(w.at), "at" => json!(inst(w.at)), "line" => json!(l.lines[w.line].name), "count" => json!(w.count), "value" => num(w.value), _ => json!(w.text) }
            }
            "warnings" => json!(l.warnings.len()),
            k => return Err(format!("Unknown line of balance value {k}.")),
        });
    }
    if let Some(k) = s("link4d") {
        let r = crate::link4d::resolve(c.p);
        let objs: &[crate::link4d::Obj] = c.p.model4d.model.as_ref().map_or(&[], |m| &m.objects[..]);
        let obj = || s("tag").and_then(|t| objs.iter().position(|o| o.tag == t)).ok_or("No object with that tag.");
        let day = || s("date").map_or(Ok(c.p.status.unwrap_or(today)), |d| NaiveDate::parse_from_str(d, FMT).map_err(|_| format!("{d} is not a day.")));
        let planned = pr["planned"].as_bool() == Some(true);
        return Ok(match k {
            "state" => { let (st, pct) = crate::link4d::states(c, &r, day()?, planned)[obj()?]; if s("f") == Some("pct") { num(pct) } else { json!(st.name()) } }
            "task" => json!(r.of[obj()?].first().map(|x| c.p.tasks[x.0].name.clone())),
            "how" => json!(r.of[obj()?].first().map(|x| match x.2 { crate::link4d::How::Uid => "uid", crate::link4d::How::Tag => "tag", crate::link4d::How::Rule => "rule" })),
            "counts" => json!(crate::link4d::preview(c, day()?, planned).counts),
            "check" => json!(crate::link4d::checks(c, &r).iter().find(|x| Some(x.key.as_str()) == s("key")).ok_or("No such 4D check.")?.count),
            "rule_hits" => json!(r.rule_hits),
            "linked" => json!(r.of.iter().filter(|x| !x.is_empty()).count()),
            "changes" => c.p.model4d.changes.as_ref().map_or(Value::Null, |ch| json!([ch.added, ch.removed, ch.renamed, ch.by_tag])),
            k => return Err(format!("Unknown 4D value {k}.")),
        });
    }
    if let Some(k) = s("check") { return crate::check::run(c, &c.p.health.limits).iter().find(|x| x.key == k).map(|x| json!(x.count)).ok_or(format!("No check {k}.")) }
    if let Some(k) = s("earned_schedule") {
        let Some(e) = crate::progress::earned_schedule(c) else { return Ok(Value::Null) };
        return Ok(match k { "es" => num(e.es), "at" => num(e.at), "spi_t" => num(e.spi_t), "sv_t" => num(e.sv_t), _ => return Err(format!("Unknown earned schedule value {k}.")) });
    }
    if let Some(ext) = s("roundtrip") { return roundtrip(x, today, ext) }
    if let Some(ext) = s("left_out") { return Ok(json!(crate::cli::left_out(&x.main.p, ext))) }
    if let Some(k) = s("parity") { return Ok(parity(&x.main.p, &x.file, today, &[k])?.remove(0).1) }
    if s("notes").is_some() { return Ok(json!(x.notes)) }
    Err(format!("Unknown probe {pr}."))
}

/// Writes the plan as XML or XER, reads it back, and compares every task's dates, duration and links:
/// "equal", or the differences.
fn roundtrip(x: &Plans, today: NaiveDate, ext: &str) -> Result<Value, String> {
    let p = &x.main.p;
    let dir = std::env::temp_dir().join(format!("datum-verify-{}-{}", std::process::id(), checksum(p.name.as_bytes()).trim_start_matches("fnv1a64:")));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let f = dir.join(format!("roundtrip.{ext}"));
    if ext == "xer" { crate::io::export_xer(p, &f, today, crate::io::xer::DEFAULT_VERSION)?; } else { crate::io::export(p, &f, FMT, today, &[])? }
    let (q, _) = open(&f)?;
    let _ = std::fs::remove_dir_all(&dir);
    let (a, b) = (crate::sched::schedule(p)?, crate::sched::schedule(&q)?);
    let mut diff = vec![];
    for (i, t) in p.tasks.iter().enumerate() {
        let Some(j) = q.tasks.iter().position(|u| u.name == t.name) else { diff.push(format!("{}: missing", t.name)); continue };
        if (a.es[i], a.ef[i]) != (b.es[j], b.ef[j]) { diff.push(format!("{}: {} – {} became {} – {}", t.name, inst(a.es[i]), inst(a.ef[i]), inst(b.es[j]), inst(b.ef[j]))) }
        if t.dur != q.tasks[j].dur { diff.push(format!("{}: duration {} became {}", t.name, t.dur, q.tasks[j].dur)) }
        if t.preds.len() != q.tasks[j].preds.len() { diff.push(format!("{}: {} links became {}", t.name, t.preds.len(), q.tasks[j].preds.len())) }
    }
    if q.tasks.len() != p.tasks.len() { diff.push(format!("{} tasks became {}", p.tasks.len(), q.tasks.len())) }
    Ok(if diff.is_empty() { json!("equal") } else { json!(diff) })
}

/// Where a figure is shown, in the order compared.
pub const OUTPUTS: [&str; 6] = ["window", "summary", "sheets", "xlsx", "deck", "cli"];

/// Each figure (or those named) as each output shows it: the window's figures, the per-edit summary,
/// a sheet formula on Figures[…], the exported workbook read back, the report pack's key figures and
/// placeholders, and the command line's --json. The value is the common text, or the list of what each output says.
pub fn parity(p: &Project, file: &Path, today: NaiveDate, keys: &[&str]) -> Result<Vec<(String, Value)>, String> {
    let all = outputs(p, file, today)?;
    let want: Vec<&str> = if keys.is_empty() { crate::figures::FIGS.iter().map(|f| f.0).collect() } else { keys.to_vec() };
    Ok(want.into_iter().map(|k| {
        let row = all.get(k).cloned().unwrap_or_default();
        let shown: Vec<&(String, String)> = row.iter().filter(|x| !x.1.is_empty()).collect();
        let v = match shown.first() { Some(f) if shown.iter().all(|x| x.1 == f.1) => json!(f.1), _ => json!(row.iter().map(|(o, t)| format!("{o}={t}")).collect::<Vec<_>>()) };
        (k.to_string(), v)
    }).collect())
}

/// Every output's text of every figure: key → [(output, text)] (an output that does not show a figure gives none).
pub fn outputs(p: &Project, file: &Path, today: NaiveDate) -> Result<BTreeMap<String, Vec<(String, String)>>, String> {
    let c = Calc::new(p, FMT, today);
    let mut m: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut put = |k: &str, o: &str, t: String| m.entry(k.to_string()).or_default().push((o.to_string(), t));
    let f = crate::figures::of(&c);
    for x in &f.figs { put(&x.key, "window", x.text.clone()) }
    for x in c.summary().figs { put(&x.key, "summary", x.text) }
    // Sheets: Figures[Text] looked up by key in a sheet formula.
    let mut q = p.clone();
    let mut sd = SheetData { name: "Parity".into(), ..Default::default() };
    for (k, x) in f.figs.iter().enumerate() { sd.cells.insert(format!("A{}", k + 1), format!("=INDEX(Figures[Text],MATCH(\"{}\",Figures[Key],0))", x.key)); }
    q.sheets.push(sd);
    let cq = Calc::new(&q, FMT, today);
    let v = crate::sheet::sheet_view(&cq, q.sheets.len() - 1).ok_or("The parity sheet could not be read.")?;
    for (k, x) in f.figs.iter().enumerate() { let a = format!("A{}", k + 1); put(&x.key, "sheets", v.cells.iter().find(|y| y.0 == a).map(|y| y.2.clone()).unwrap_or_default()) }
    // The workbook export, read back with the engine's own reader.
    let dir = std::env::temp_dir().join(format!("datum-parity-{}-{}", std::process::id(), checksum(file.display().to_string().as_bytes()).trim_start_matches("fnv1a64:")));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let xl = dir.join("plan.xlsx");
    crate::io::export(p, &xl, FMT, today, &[])?;
    let (_, rows) = crate::io::table::read_sheet(&xl, Some("Figures"))?;
    for r in rows.iter().skip(1) { if let (Some(k), Some(t)) = (r.first(), r.get(3)) { put(k, "xlsx", t.clone()) } }
    // The report pack: the key figures and the placeholders, from the deck the writers write.
    let pack = crate::pack::Pack { name: "Parity".into(), look: "blue".into(), items: vec![crate::pack::Item { kind: "figures".into(), ..Default::default() }], ..Default::default() };
    let deck = crate::pack::build(&c, &pack);
    let labels = [("Forecast finish", "finish"), ("Finish against baseline", "variance"), ("SPI", "spi"), ("CPI", "cpi"), ("Float of the critical path", "float")];
    for b in deck.slides.iter().flat_map(|s| &s.blocks) { if let crate::pack::Block::Figures { items } = b { for it in items {
        if let Some((_, k)) = labels.iter().find(|l| l.0 == it.label) { put(k, "deck", it.value.clone()) }
        if it.label == "% complete" { put(if f.get("progress").is_some() { "progress" } else { "pct" }, "deck", it.value.clone()) }
    } } }
    let ph = ["Finish", "Baseline finish", "Variance", "% complete", "Planned %", "SPI", "CPI", "EAC", "Float"].map(String::from);
    let keys = ["finish", "bl_finish", "variance", "progress", "planned", "spi", "cpi", "eac", "float"];
    for (n, v) in crate::pack::ph::values(&c, &pack, &deck, &ph, &mut None) { if let Some(k) = ph.iter().position(|x| *x == n) { put(keys[k], "deck", v) } }
    // The presentation itself holds the same text.
    let pp = dir.join("pack.pptx");
    crate::io::pptx::save(&pp, &deck)?;
    let xml = slides_text(&pp);
    for x in &f.figs { if ["finish", "variance", "spi", "cpi", "float"].contains(&x.key.as_str()) && !xml.contains(&esc(&x.text)) { put(&x.key, "deck", format!("(not in the presentation: {})", x.text)) } }
    // The command line.
    let dp = dir.join("plan.dplan");
    Doc::new(p.clone()).save(&dp)?;
    let out = crate::cli::run(&["info".into(), dp.display().to_string()], today).map_err(|e| e.msg)?;
    let j: Value = serde_json::from_str(&out.text).map_err(|e| e.to_string())?;
    if let Some(o) = j["figures"].as_object() { for (k, v) in o { put(k, "cli", v["text"].as_str().unwrap_or("").to_string()) } }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(m)
}

fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

/// The text of a presentation's slides.
fn slides_text(path: &Path) -> String {
    use std::io::Read;
    let Ok(f) = std::fs::File::open(path) else { return String::new() };
    let Ok(mut z) = zip::ZipArchive::new(f) else { return String::new() };
    let mut out = String::new();
    for k in 0..z.len() {
        let Ok(mut e) = z.by_index(k) else { continue };
        if e.name().is_ok_and(|n| n.starts_with("ppt/slides/slide")) { let _ = e.read_to_string(&mut out); }
    }
    out
}

/// The results as Markdown (docs/quality/RESULTS.md): when, which version, where, the commands, a
/// table per source and suite, then every value that did not pass.
pub fn markdown(r: &Report, date: NaiveDate, env: &str, cmd: &str) -> String {
    let mut o = format!("# Reference corpus results\n\nGenerated by `{cmd}`; do not edit by hand.\n\n| | |\n|---|---|\n| Date | {date} |\n| Version | Datum Plan {} |\n| Environment | {env} |\n| Corpus | `crates/core/tests/corpus` ({} cases) |\n\n", r.version, r.cases.len());
    o += "Self-authored cases were written by the project; independent cases were supplied by someone else. Their results are reported apart and never added together. A value without a supplied reference is \"not run\", never \"pass\".\n";
    for src in ["self-authored", "independent"] {
        let ts: Vec<&Total> = r.totals.iter().filter(|t| t.source == src).collect();
        o += &format!("\n## {} cases\n\n", if src == "self-authored" { "Self-authored" } else { "Independent" });
        if ts.is_empty() { o += "None yet.\n"; continue }
        o += "| Suite | Cases | Pass | Fail | Not run | Values | Values pass | Values fail | Values not run |\n|---|---|---|---|---|---|---|---|---|\n";
        for t in &ts { o += &format!("| {} | {} | {} | {} | {} | {} | {} | {} | {} |\n", t.suite, t.cases, t.pass, t.fail, t.not_run, t.values, t.values_pass, t.values_fail, t.values_not_run) }
        for t in &ts {
            o += &format!("\n### {src} · {}\n\n| Case | Title | Source | Result | Values |\n|---|---|---|---|---|\n", t.suite);
            for c in r.cases.iter().filter(|c| c.source == src && c.suite == t.suite) {
                let pass = c.values.iter().filter(|v| v.pass == Some(true)).count();
                o += &format!("| {} | {} | {}{} | {} | {pass} of {} |\n", c.id, c.title, c.by, if c.on.is_empty() { String::new() } else { format!(", {}", c.on) }, c.state, c.values.len());
            }
        }
    }
    let bad: Vec<String> = r.cases.iter().flat_map(|c| { let mut v: Vec<String> = c.values.iter().filter(|v| v.pass != Some(true)).map(|v| format!("| {} | {} | {} | {} | {} |", c.id, v.what, v.expect, v.got, if v.pass.is_none() { "not run" } else { "fail" })).collect(); if !c.error.is_empty() { v.push(format!("| {} | (case) | | {} | {} |", c.id, c.error, c.state)) } v }).collect();
    if !bad.is_empty() { o += &format!("\n## Values not passing\n\n| Case | Value | Expected | Got | Result |\n|---|---|---|---|---|\n{}\n", bad.join("\n")) }
    o
}

/// The results in words (the command line).
pub fn text(r: &Report) -> String {
    let mut o = String::new();
    for c in &r.cases {
        o += &format!("{:<8} {:<10} {:<13} {:<34} {}\n", c.state, c.suite, c.source, c.id, c.title);
        for v in c.values.iter().filter(|v| v.pass != Some(true)) { o += &format!("    {} {}: expected {}, got {}\n", if v.pass.is_none() { "not run" } else { "FAIL" }, v.what, v.expect, v.got) }
        if !c.error.is_empty() { o += &format!("    {}\n", c.error) }
    }
    for t in &r.totals { o += &format!("\n{} · {}: {} cases ({} pass, {} fail, {} not run); {} values ({} pass, {} fail, {} not run)", t.source, t.suite, t.cases, t.pass, t.fail, t.not_run, t.values, t.values_pass, t.values_fail, t.values_not_run) }
    o.trim().to_string()
}
