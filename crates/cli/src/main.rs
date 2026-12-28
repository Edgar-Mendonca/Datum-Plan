//! datum-cli: Datum Plan without the window. Every change is one of the engine's named
//! operations (`datum-cli ops`), the same ones the window sends. `datum-cli mcp` serves the same
//! tools to AI assistants over the Model Context Protocol (JSON-RPC on stdin/stdout).
use datum_core::{doc::Doc, fields::Calc, io, ops, progress, risk, templates, Project};
use serde_json::{json, Value};
use std::path::Path;

const HELP: &str = "datum-cli: Datum Plan on the command line

  datum-cli info FILE                     plan facts: dates, tasks, cost, critical tasks
  datum-cli schedule FILE [--csv]         every task with its dates and float
  datum-cli report FILE [--strict]        the import report of an XML, XER or .mpp file: what was read, changed or
                                          left out, and whether the dates match the file (--strict: fail if not)
  datum-cli projects FILE                 the projects of an XER file (ID, name, activities)
  datum-cli ops                           the named operations, with an example of each
  datum-cli apply FILE --op JSON [--op JSON…] [--save OUT.dplan]
                                          change a plan, e.g. --op '{\"Set\":{\"uid\":2,\"field\":\"dur\",\"value\":\"4d\"}}'
  datum-cli export FILE OUT               save as .dplan .xml .xer .csv .xlsx .json .html .ics .mpx .pmxml
  datum-cli risk FILE [--runs N]          schedule risk: P50, P80, P90 finish
  datum-cli lookahead FILE [--weeks N]    the next weeks' work and open constraints
  datum-cli pack FILE OUT.pptx|OUT.docx [--pack NAME | --template KEY|PATH|NAME] [--look blue|mono|grey]
                [--style COMPANY.pptx|.potx|.docx|.dotx]
                                          write a report pack as a presentation or a document (by the
                                          extension): one the plan saved, a built-in template (monthly,
                                          weekly, executive, milestones, lookahead, risk, revision,
                                          procurement), a saved template (.dpack) by its file or by its
                                          name in your template folder; --style adds a company style
  datum-cli hours FILE [--week YYYY-MM-DD] [--person NAME] [--show assigned|progress|all]
                                          a timesheet week: each task's hours per day, planned and left
  datum-cli hours-import FILE SHEET.csv|.xlsx [--assign] --save OUT.dplan
                                          book the hours of a timesheet sheet (Person, Task ID, Task name,
                                          Date, Hours); --assign adds people to tasks they are not on
  datum-cli budget FILE [--unit week|month] [--json]
                                          the budget by account against baseline, forecast, actual and
                                          committed cost, the change log's counts and the funding check
  datum-cli issues FILE [--check [--save OUT.dplan]] [--json]
                                          the issues register and its threshold rules; --check shows what
                                          checking the rules at the status date would raise and clear
                                          (and does it with --save)
  datum-cli views FILE [--library PATH] [--json]
                                          the plan's layouts, tables, filters, groups and bar style; with
                                          --library (a views library or .dviews file), whether each is in it
  datum-cli new NAME START [TEMPLATE]     start a plan (START like 2026-11-02; templates: see `datum-cli templates`)
  datum-cli templates                     the plan templates
  datum-cli mcp [FILE]                    serve every plan tool to an AI assistant (Model Context Protocol, stdio),
                                          e.g. claude mcp add datum-plan -- datum-cli mcp plan.dplan

FILE is a .dplan, Project XML or XER file. An XER file with several projects needs --project ID
(see `datum-cli projects FILE`). Nothing is saved unless you say --save or export.";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(&args) {
        Ok(text) => { println!("{text}"); 0 }
        Err(e) => { eprintln!("datum-cli: {e}"); 1 }
    };
    std::process::exit(code);
}

fn today() -> chrono::NaiveDate { chrono::Local::now().date_naive() }
const FMT: &str = "%Y-%m-%d";

/// Reads a plan; `--project ID` chooses the project of an XER file that holds several.
fn load(path: &str, args: &[String]) -> Result<Project, String> {
    match io::import_project(Path::new(path), flag(args, "--project"))? {
        io::Imported::Plan(p, _) => Ok(*p),
        io::Imported::Table(_) => Err("Spreadsheets need their columns mapped: import them in the app.".into()),
    }
}

/// A saved report template: a .dpack file, or one of that name in the user's template folder (where Datum Plan keeps them).
fn saved_template(t: &str) -> Option<std::path::PathBuf> {
    let p = Path::new(t);
    if p.is_file() { return Some(p.into()) }
    let env = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
    let data = if cfg!(windows) { env("APPDATA") } else if cfg!(target_os = "macos") { env("HOME").map(|h| h.join("Library/Application Support")) } else { env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share"))) }?;
    let f = data.join("com.edgarmendonca.datumplan/templates").join(datum_core::pack::tpl::file_name(t));
    f.is_file().then_some(f)
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|k| args.get(k + 1)).map(String::as_str)
}

fn run(args: &[String]) -> Result<String, String> {
    let file = || args.get(1).map(String::as_str).ok_or_else(|| "Give the plan file.".to_string());
    match args.first().map(String::as_str) {
        None | Some("help" | "-h" | "--help") => Ok(HELP.into()),
        Some("--version" | "version") => Ok(format!("datum-cli {}", env!("CARGO_PKG_VERSION"))),
        Some("info") => Ok(info(&load(file()?, args)?)?.to_string()),
        Some("schedule") => table(&load(file()?, args)?, args.iter().any(|a| a == "--csv")),
        Some("projects") => Ok(serde_json::to_string_pretty(&io::xer_projects(Path::new(file()?))?).unwrap_or_default()),
        Some("report") => {
            // The import report: what was read, changed or left out, and how the dates compare with the file.
            let path = file()?;
            let notes = match io::import_project(Path::new(path), flag(args, "--project"))? { io::Imported::Plan(_, n) => n, io::Imported::Table(_) => return Err("Spreadsheets need their columns mapped: import them in the app.".into()) };
            let differ = notes.iter().any(|n| n.contains(" tasks get different dates"));
            let out = serde_json::to_string_pretty(&json!({ "file": path, "projects": io::xer_projects(Path::new(path))?, "notes": notes, "dates_match": !differ })).unwrap_or_default();
            if differ && args.iter().any(|a| a == "--strict") { return Err(format!("dates differ from the file (--strict)\n{out}")) }
            Ok(out)
        }
        Some("ops") => Ok(ops::catalog().iter().map(|o| format!("{}\n  {}\n  {}\n", o.name, o.about, o.example)).collect::<Vec<_>>().join("\n")),
        Some("templates") => Ok(templates::TEMPLATES.iter().map(|t| format!("{:<14} {}", t.id, t.name)).collect::<Vec<_>>().join("\n")),
        Some("apply") => {
            let mut d = Doc::new(load(file()?, args)?);
            let list: Vec<&String> = args.windows(2).filter(|w| w[0] == "--op").map(|w| &w[1]).collect();
            if list.is_empty() { return Err("Give at least one --op JSON (see `datum-cli ops`).".into()) }
            for (k, j) in list.iter().enumerate() {
                let op = serde_json::from_str(j).map_err(|e| format!("--op {}: not an operation ({e})", k + 1))?;
                if datum_core::protect::confirms(&op) { return Err(format!("--op {}: {}", k + 1, datum_core::protect::REFUSED)) }
                d.apply(op, FMT).map_err(|e| format!("--op {}: {e}", k + 1))?;
            }
            if let Some(out) = flag(args, "--save") { save(&mut d, out)? }
            Ok(info(&d.p)?.to_string())
        }
        Some("export") => {
            let out = args.get(2).ok_or("Give the file to write.")?;
            let mut d = Doc::new(load(file()?, args)?);
            save(&mut d, out)?;
            Ok(format!("Saved {out}"))
        }
        Some("risk") => {
            let runs = flag(args, "--runs").and_then(|n| n.parse().ok()).unwrap_or(1000);
            Ok(sim(&load(file()?, args)?, runs)?.to_string())
        }
        Some("lookahead") => {
            let p = load(file()?, args)?;
            let weeks = flag(args, "--weeks").and_then(|n| n.parse().ok()).unwrap_or(3);
            Ok(serde_json::to_string_pretty(&progress::lookahead(&Calc::new(&p, FMT, today()), weeks)).unwrap_or_default())
        }
        Some("pack") => {
            let p = load(file()?, args)?;
            let out = args.get(2).filter(|a| !a.starts_with("--")).ok_or("Give the file to write: a presentation (.pptx) or a document (.docx).")?;
            let mut k = match (flag(args, "--pack"), flag(args, "--template")) {
                (Some(n), _) => p.packs.iter().find(|k| k.name.eq_ignore_ascii_case(n)).cloned().ok_or_else(|| format!("The plan has no report pack called {n}."))?,
                (None, t) => {
                    let t = t.unwrap_or("monthly");
                    match datum_core::pack::templates().into_iter().find(|x| x.key == t) {
                        Some(x) => datum_core::pack::from_template(t, x.name),
                        None => {
                            let f = saved_template(t).ok_or_else(|| format!("{t} is not a template: monthly, weekly, executive, milestones, lookahead, risk, revision, procurement, a .dpack file or the name of a template you saved."))?;
                            let s = datum_core::pack::tpl::read(std::fs::File::open(&f).map_err(|e| e.to_string())?, true)?;
                            datum_core::pack::tpl::pack_of(&s, &s.name)
                        }
                    }
                }
            };
            if let Some(l) = flag(args, "--look") { k.look = l.into() }
            if let Some(f) = flag(args, "--style") {
                let kind = datum_core::pack::style::kind_of(f).ok_or("A company style is a presentation (.pptx, .potx) or a document (.docx, .dotx).")?;
                let b = std::fs::read(f).map_err(|e| format!("Could not read {f}: {e}"))?;
                datum_core::pack::style::inspect(kind, f, &b)?;
                k.styles.retain(|s| s.kind != kind);
                k.styles.push(datum_core::pack::StyleFile { kind: kind.into(), file: f.into(), data: io::sheetbook::base64(&b) });
            }
            let deck = datum_core::pack::build(&Calc::new(&p, FMT, today()), &k);
            if out.to_lowercase().ends_with(".docx") { io::docx::save(Path::new(out), &deck)? } else { io::pptx::save(Path::new(out), &deck)? }
            Ok(format!("Saved {out}: {} {}{}", deck.slides.len(), if out.to_lowercase().ends_with(".docx") { "parts" } else { "slides" }, deck.notes.iter().map(|n| format!("\n{n}")).collect::<String>()))
        }
        Some("hours") => {
            let p = load(file()?, args)?;
            let day = match flag(args, "--week") { Some(w) => chrono::NaiveDate::parse_from_str(w, FMT).map_err(|_| "The week is a day like 2026-11-02.")?, None => p.status.unwrap_or_else(today) };
            let person = match flag(args, "--person") { Some(n) => Some(p.resources.iter().find(|r| r.name.eq_ignore_ascii_case(n) || r.uid.to_string() == n).ok_or_else(|| format!("No person called {n}."))?.uid), None => None };
            let s = datum_core::sched::schedule(&p)?;
            Ok(datum_core::timesheet::text(&datum_core::timesheet::week(&p, &s, day, person, flag(args, "--show").unwrap_or("assigned"))))
        }
        Some("hours-import") => {
            let mut d = Doc::new(load(file()?, args)?);
            let sheet = args.get(2).filter(|a| !a.starts_with("--")).ok_or("Give the timesheet sheet (.csv or .xlsx).")?;
            let (_, rows) = io::table::read_sheet(Path::new(sheet), None)?;
            let im = datum_core::timesheet::import(&d.p, &rows, FMT)?;
            let mut out = format!("{} lines: {} hours for {} people on {} tasks", im.lines, im.hours, im.people, im.tasks);
            for (what, v) in [("Unknown people", &im.unknown_people), ("Unknown tasks", &im.unknown_tasks), ("Not assigned", &im.unassigned), ("Not used", &im.problems)] { if !v.is_empty() { out += &format!("\n{what}: {}", v.join("; ")) } }
            if im.cells.is_empty() { return Err(format!("nothing to book\n{out}")) }
            d.apply(datum_core::doc::Op::Hours { cells: im.cells, add: args.iter().any(|a| a == "--assign") }, FMT)?;
            let save_to = flag(args, "--save").ok_or("Give --save OUT.dplan to keep the hours.")?;
            save(&mut d, save_to)?;
            Ok(format!("{out}\nSaved {save_to}"))
        }
        Some("budget") => {
            let p = load(file()?, args)?;
            let c = Calc::new(&p, FMT, today());
            let (o, f) = (datum_core::budget::view(&c), datum_core::budget::funding_view(&c, flag(args, "--unit").unwrap_or("month")));
            if args.iter().any(|a| a == "--json") { return Ok(serde_json::to_string_pretty(&serde_json::json!({ "budget": o, "funding": f })).unwrap_or_default()) }
            Ok(datum_core::budget::text(&p, &o, Some(&f)))
        }
        Some("issues") => {
            let mut d = Doc::new(load(file()?, args)?);
            let check = args.iter().any(|a| a == "--check");
            let pv = check.then(|| datum_core::issues::preview(&Calc::new(&d.p, FMT, today()), Some(today())));
            let mut saved = String::new();
            if let (true, Some(out)) = (check, flag(args, "--save")) {
                d.apply(datum_core::doc::Op::IssueCheck { on: Some(today()) }, FMT)?;
                save(&mut d, out)?;
                saved = format!("Saved {out}\n");
            }
            let v = datum_core::issues::view(&Calc::new(&d.p, FMT, today()));
            if args.iter().any(|a| a == "--json") { return Ok(serde_json::to_string_pretty(&serde_json::json!({ "issues": v.issues, "rules": v.rules, "counts": v.counts, "check": pv })).unwrap_or_default()) }
            Ok(format!("{}{saved}", datum_core::issues::text(&d.p, &v, pv.as_ref())))
        }
        Some("views") => {
            let p = load(file()?, args)?;
            let lib = flag(args, "--library").map(|f| std::fs::read_to_string(f).map_err(|e| format!("Could not read {f}: {e}")).and_then(|t| datum_core::viewlib::read(&t))).transpose()?;
            let v = lib.as_ref().map(|l| datum_core::viewlib::view(&p, l, &[]));
            if args.iter().any(|a| a == "--json") { return Ok(serde_json::to_string_pretty(&serde_json::json!({ "views": datum_core::viewlib::plan_views(&p), "library": v })).unwrap_or_default()) }
            Ok(datum_core::viewlib::text(&p, v.as_ref()))
        }
        Some("new") => {
            let mut d = Doc::new(new_plan(args.get(1).ok_or("Give a name.")?, args.get(2).ok_or("Give a start date.")?, args.get(3).map(String::as_str))?);
            let out = format!("{}.dplan", d.p.name.replace(['/', '\\', ':'], "-"));
            save(&mut d, &out)?;
            Ok(format!("Saved {out}"))
        }
        Some("mcp") => { datum_core::mcpfile::serve(std::io::stdin().lock(), std::io::stdout().lock(), args.get(1).map(String::as_str), today()); Ok(String::new()) }
        Some(x) => Err(format!("Unknown command {x}.\n\n{HELP}")),
    }
}

fn new_plan(name: &str, start: &str, template: Option<&str>) -> Result<Project, String> {
    let start = chrono::NaiveDate::parse_from_str(start, FMT).map_err(|_| "The start date is like 2026-11-02.")?;
    let mut p = match template {
        Some(id) => templates::build(templates::TEMPLATES.iter().find(|t| t.id == id).ok_or(format!("No template {id}; see `datum-cli templates`."))?, start),
        None => Project::new(name, start),
    };
    p.name = name.into();
    Ok(p)
}

/// Writes a .dplan or any export format, by extension. Other extensions are refused.
fn save(d: &mut Doc, out: &str) -> Result<(), String> {
    let path = Path::new(out);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "dplan" => d.save(path),
        "xml" | "xer" | "csv" | "xlsx" | "json" | "html" | "ics" | "mpx" | "pmxml" => io::export(&d.p, path, FMT, today(), &[]),
        _ => Err(format!("Datum Plan writes .dplan, .xml, .xer, .csv, .xlsx, .json, .html, .ics, .mpx or .pmxml, not \"{out}\".")),
    }
}

fn info(p: &Project) -> Result<Value, String> {
    let c = Calc::new(p, FMT, today());
    if let Some(e) = &c.error { return Err(e.clone()) }
    let s = c.summary();
    let crit: Vec<String> = (0..p.tasks.len()).filter(|&i| !c.s.summary[i] && !c.s.off[i] && c.s.critical(p, i)).map(|i| p.tasks[i].name.clone()).take(30).collect();
    Ok(json!({ "name": s.name, "start": s.start, "finish": s.finish, "duration": s.dur, "status_date": s.status, "tasks": s.tasks, "done": s.done, "late": s.late,
        "complete_pct": (s.pct * 10.0).round() / 10.0, "work": s.work, "cost": s.cost, "spi": s.spi, "cpi": s.cpi, "critical_tasks": crit, "error": s.error }))
}

fn rows(p: &Project) -> Result<Vec<Value>, String> {
    let c = Calc::new(p, FMT, today());
    if let Some(e) = &c.error { return Err(e.clone()) }
    Ok((0..p.tasks.len()).map(|i| json!({ "uid": p.tasks[i].uid, "id": i + 1, "code": p.tasks[i].code, "name": p.tasks[i].name, "level": p.tasks[i].level, "summary": c.s.summary[i],
        "dur": c.text(i, "dur"), "start": c.text(i, "start"), "finish": c.text(i, "finish"), "preds": c.text(i, "preds"), "res": c.text(i, "res"), "pct": c.pct[i],
        "total_float": c.text(i, "tf"), "critical": c.s.critical(p, i) })).collect())
}

fn table(p: &Project, csv: bool) -> Result<String, String> {
    let r = rows(p)?;
    let cols = ["id", "code", "name", "dur", "start", "finish", "total_float", "pct", "critical"];
    let cell = |v: &Value| match v { Value::String(s) => s.clone(), Value::Null => String::new(), x => x.to_string() };
    if csv {
        // a field with a comma, quote or line break goes in quotes (RFC 4180), so a CSV reader gets one row per task
        let q = |s: String| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s };
        return Ok(std::iter::once(cols.join(",")).chain(r.iter().map(|x| cols.iter().map(|k| q(cell(&x[k]))).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join("\n"));
    }
    let lines: Vec<String> = r.iter().map(|x| {
        let name = format!("{}{}", "  ".repeat(x["level"].as_u64().unwrap_or(0) as usize), cell(&x["name"]));
        format!("{:>4} {:<8} {:<40} {:>10} {:>10} {:>10} {:>9} {:>4}% {}", cell(&x["id"]), cell(&x["code"]), name.chars().take(40).collect::<String>(), cell(&x["dur"]), cell(&x["start"]), cell(&x["finish"]), cell(&x["total_float"]), cell(&x["pct"]), if x["critical"].as_bool() == Some(true) { "critical" } else { "" })
    }).collect();
    Ok(format!("{:>4} {:<8} {:<40} {:>10} {:>10} {:>10} {:>9} {:>5}\n{}", "ID", "Code", "Task", "Duration", "Start", "Finish", "Float", "Done", lines.join("\n")))
}

fn sim(p: &Project, runs: u32) -> Result<Value, String> {
    let r = risk::simulate(p, &risk::SimOpts { iterations: runs, ..Default::default() })?;
    let d = |t: i64| datum_core::cal::date_of((t - 1).max(0)).format(FMT).to_string();
    Ok(json!({ "runs": r.runs, "planned_finish": d(r.planned), "chance_of_planned": (r.planned_chance * 100.0).round(), "p50": d(r.p50), "p80": d(r.p80), "p90": d(r.p90),
        "cost_p50": r.cost_p50, "cost_p80": r.cost_p80, "drivers": r.drivers.iter().map(|x| json!({"task": x.name, "correlation": (x.value * 100.0).round() / 100.0})).collect::<Vec<_>>(), "notes": r.notes }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(lines: &[Value]) -> Vec<Value> {
        let input: String = lines.iter().map(|l| l.to_string() + "\n").collect::<String>() + "not json at all\n";
        let mut out = vec![];
        datum_core::mcpfile::serve(input.as_bytes(), &mut out, None, today());
        String::from_utf8_lossy(&out).lines().map(|l| serde_json::from_str(l).unwrap_or(Value::Null)).collect()
    }
    fn tool(id: u64, name: &str, args: Value) -> Value { json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}}) }

    #[test]
    fn an_assistant_can_build_change_and_save_a_plan() {
        let dir = std::env::temp_dir().join(format!("datum-cli-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("p.dplan").display().to_string();
        let r = session(&[
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            tool(3, "get_schedule", json!({})),
            tool(4, "new_plan", json!({"name": "Pump house", "start": "2026-11-02"})),
            tool(5, "apply_operation", json!({"operation": {"InsertRows": {"at": 0, "rows": [[["name", "Dig"], ["dur", "5d"]], [["name", "Pour"], ["dur", "3d"]]]}}})),
            tool(51, "apply_operation", json!({"operation": {"LinkSet": {"pred": 1, "succ": 2, "kind": "FS", "lag": ""}}})),
            tool(6, "apply_operation", json!({"operation": {"Set": {"uid": 999, "field": "dur", "value": "1d"}}})),
            tool(7, "save_plan", json!({"path": path})),
            tool(8, "save_plan", json!({"path": dir.join("x.exe").display().to_string()})),
            json!({"jsonrpc": "2.0", "id": 9, "method": "nope"}),
        ]);
        assert_eq!(r[0]["result"]["serverInfo"]["name"], "datum-plan");
        assert_eq!(r.len(), 11, "the notification gets no answer");
        assert!(r[1]["result"]["tools"].as_array().is_some_and(|t| t.len() > 100));
        assert_eq!(r[2]["result"]["isError"], true);
        assert_eq!(r.iter().find(|x| x["id"] == 4).map(|x| x["result"]["isError"].clone()), Some(json!(false)));
        let facts: Value = serde_json::from_str(r[5]["result"]["content"][0]["text"].as_str().unwrap_or("")).unwrap_or_default();
        assert_eq!((facts["tasks"].as_u64(), facts["finish"].as_str()), (Some(2), Some("2026-11-11")));
        assert_eq!(r[6]["result"]["isError"], true);
        assert_eq!(r[7]["result"]["isError"], false);
        assert!(Doc::open(Path::new(&path)).is_ok_and(|d| d.p.tasks.len() == 2));
        assert_eq!(r[8]["result"]["isError"], true);
        assert_eq!(r[9]["error"]["code"], -32601);
        assert_eq!(r[10]["error"]["code"], -32700);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_command_line_reads_changes_and_exports() {
        let dir = std::env::temp_dir().join(format!("datum-cli2-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("t.dplan").display().to_string();
        let mut d = Doc::new(new_plan("T", "2026-11-02", Some(templates::TEMPLATES[0].id)).unwrap_or_default());
        save(&mut d, &f).unwrap_or_else(|e| panic!("{e}"));
        let a = |v: &[&str]| run(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(a(&["info", &f]).is_ok_and(|t| t.contains("\"critical_tasks\"")));
        assert!(a(&["schedule", &f, "--csv"]).is_ok_and(|t| t.starts_with("id,code,name")));
        // text with a line break, a comma and quotes stays one field of one row
        let ml = dir.join("ml.dplan").display().to_string();
        assert!(a(&["apply", &f, "--op", r#"{"Set":{"uid":2,"field":"name","value":"Line A\nLine B, \"x\" 中文"}}"#, "--save", &ml]).is_ok());
        let csv = a(&["schedule", &ml, "--csv"]).unwrap();
        assert!(csv.contains("\"Line A\nLine B, \"\"x\"\" 中文\""), "{csv}");
        let rows = csv.split('\n').filter(|l| !l.starts_with("Line B")).count() - 1;
        assert_eq!(rows, a(&["schedule", &f, "--csv"]).unwrap().lines().count() - 1, "one row per task");
        let out = dir.join("u.dplan").display().to_string();
        assert!(a(&["apply", &f, "--op", r#"{"Set":{"uid":2,"field":"dur","value":"9d"}}"#, "--save", &out]).is_ok());
        assert!(a(&["apply", &f, "--op", "{bad"]).is_err());
        assert!(a(&["export", &out, &dir.join("u.xer").display().to_string()]).is_ok());
        assert!(a(&["export", &out, &dir.join("u.sh").display().to_string()]).is_err());
        assert!(a(&["risk", &f, "--runs", "50"]).is_ok_and(|t| t.contains("p80")));
        assert!(a(&["ops"]).is_ok_and(|t| t.contains("ApplyCredit") && t.contains("Narrative")));
        // a report pack as a document or a presentation, by the extension
        for ext in ["docx", "pptx"] {
            let o = dir.join(format!("r.{ext}"));
            assert!(a(&["pack", &f, &o.display().to_string(), "--template", "weekly"]).is_ok());
            assert!(std::fs::read(&o).is_ok_and(|b| b.starts_with(b"PK")));
        }
        // a saved template file, and a company style that is not one
        let k = datum_core::pack::from_template("executive", "Board");
        let t = dir.join("Board.dpack");
        std::fs::write(&t, datum_core::pack::tpl::write("Board", "", &k).unwrap()).unwrap();
        let o = dir.join("b.pptx").display().to_string();
        assert!(a(&["pack", &f, &o, "--template", &t.display().to_string()]).is_ok());
        assert!(a(&["pack", &f, &o, "--template", "no such template"]).is_err());
        assert!(a(&["pack", &f, &o, "--style", &f]).is_err());
        assert!(a(&["nonsense"]).is_err());
        // timesheet hours: booked from a sheet, then the week printed
        let sh = dir.join("week.csv");
        let p0 = load(&f, &[]).unwrap();
        let (t, r) = p0.tasks.iter().find_map(|t| t.res.first().map(|x| (t, x.res))).unwrap();
        let rn = p0.resources.iter().find(|x| x.uid == r).unwrap().name.clone();
        std::fs::write(&sh, format!("Person,Task ID,Task name,Date,Hours\n{rn},{},{},2026-11-03,6.5\n", t.code, t.name)).unwrap();
        let hp = dir.join("h.dplan").display().to_string();
        assert!(a(&["hours-import", &f, &sh.display().to_string(), "--assign", "--save", &hp]).is_ok_and(|x| x.contains("6.5 hours")), "{:?}", a(&["hours-import", &f, &sh.display().to_string(), "--assign", "--save", &hp]));
        assert!(a(&["hours", &hp, "--week", "2026-11-03", "--person", &rn]).is_ok_and(|x| x.contains("6.50")), "{:?}", a(&["hours", &hp, "--week", "2026-11-03", "--person", &rn]));
        // the budget: accounts set by an operation, then printed
        let bp = dir.join("b.dplan").display().to_string();
        assert!(a(&["apply", &f, "--op", r#"{"BudgetSet":{"set":[{"task":1,"original":125000},{"task":4294967295,"original":5000}]}}"#, "--save", &bp]).is_ok());
        assert!(a(&["budget", &bp]).is_ok_and(|x| x.contains("$130,000.00 authorised") && x.contains("Contingency")), "{:?}", a(&["budget", &bp]));
        assert!(a(&["budget", &bp, "--json"]).is_ok_and(|x| x.contains("\"authorised\": 130000.0")));
        // the issues register: one added by hand, a rule that always breaks, checked and saved
        let ip = dir.join("i.dplan").display().to_string();
        assert!(a(&["apply", &f, "--op", r#"{"Batch":[{"IssuePut":{"issue":{"id":0,"title":"Crane access","severity":"High"}}},{"IssueRules":{"rules":[{"id":12,"metric":"health","op":"<","limit":101,"severity":"Low","on":true}]}}]}"#, "--save", &ip]).is_ok());
        assert!(a(&["issues", &ip]).is_ok_and(|x| x.contains("1 open") && x.contains("IS-001") && x.contains("Crane access")), "{:?}", a(&["issues", &ip]));
        assert!(a(&["issues", &ip, "--check"]).is_ok_and(|x| x.contains(": 1 new") && x.contains("new: Health score")), "{:?}", a(&["issues", &ip, "--check"]));
        assert!(a(&["issues", &ip, "--check", "--save", &ip]).is_ok());
        assert!(a(&["issues", &ip, "--json"]).is_ok_and(|x| x.contains("\"number\": \"IS-002\"") && x.contains("\"breaches\": 1")), "{:?}", a(&["issues", &ip, "--json"]));
        // the plan's views, and with a library whether each is in it
        let lp = dir.join("v.dplan").display().to_string();
        assert!(a(&["apply", &f, "--op", r#"{"Layout":{"old":null,"layout":{"name":"Site meeting","view":"gantt","table":"Entry","level":2}}}"#, "--save", &lp]).is_ok());
        let lf = dir.join("lib.dviews");
        std::fs::write(&lf, r#"{"format":1,"items":[{"id":"a","kind":"layout","name":"Site meeting","body":{"view":"gantt","table":"Entry","level":2}},{"id":"b","kind":"group","name":"By resource","body":{"fields":["res"]}}]}"#).unwrap();
        assert!(a(&["views", &lp]).is_ok_and(|x| x.contains("Site meeting") && x.contains("Layout")), "{:?}", a(&["views", &lp]));
        assert!(a(&["views", &lp, "--library", &lf.display().to_string()]).is_ok_and(|x| x.contains("Site meeting") && x.contains("in the library") && x.contains("2 items (0 shared): 1 in this plan, 0 differ, 1 not in this plan")), "{:?}", a(&["views", &lp, "--library", &lf.display().to_string()]));
        assert!(a(&["views", &lp, "--library", &lf.display().to_string(), "--json"]).is_ok_and(|x| x.contains("\"status\": \"in\"")));
        // the import report of a file Datum Plan wrote: everything read, the dates the same
        assert!(a(&["report", &dir.join("u.xer").display().to_string(), "--strict"]).is_ok_and(|t| t.contains("\"dates_match\": true") && t.contains("Read ")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An XER file with two projects: listed, refused without a choice (naming both), imported by
    /// --project; never one of them silently.
    #[test]
    fn the_command_line_asks_which_xer_project() {
        let dir = std::env::temp_dir().join(format!("datum-cli3-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let two = format!("{}\n%T\tPROJECT\n%F\tproj_id\tproj_short_name\tplan_start_date\tclndr_id\n%R\t2\tSecond\t2026-11-02 00:00\t\n%T\tPROJWBS\n%F\twbs_id\tproj_id\tparent_wbs_id\twbs_short_name\twbs_name\tseq_num\tproj_node_flag\n%R\t20\t2\t\tSP\tSecond project\t0\tY\n%T\tTASK\n%F\ttask_id\tproj_id\twbs_id\ttask_code\ttask_name\ttask_type\ttarget_drtn_hr_cnt\n%R\t900\t2\t20\tS10\tWeld skid\tTT_Task\t16\n",
            include_str!("../../core/tests/parity/network.xer"));
        let f = dir.join("two.xer");
        std::fs::write(&f, two).unwrap();
        let f = f.display().to_string();
        let a = |v: &[&str]| run(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(a(&["projects", &f]).is_ok_and(|t| t.contains("Second project") && t.contains("\"activities\": 9")));
        assert!(a(&["info", &f]).is_err_and(|e| e.contains("holds 2 projects") && e.contains("--project")));
        assert!(a(&["info", &f, "--project", "Second"]).is_ok_and(|t| t.contains("\"tasks\":1")), "{:?}", a(&["info", &f, "--project", "Second"]));
        assert!(a(&["report", &f, "--project", "2"]).is_ok_and(|t| t.contains("not imported")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
