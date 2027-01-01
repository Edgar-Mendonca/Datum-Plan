//! The command line: Datum Plan without the window, for scripts, scheduled jobs and CI. Both
//! `datum-cli` and `Datum Plan.exe --cli …` run these commands (`main`). Every change is one of the
//! engine's named operations, the same ones the window sends; the commands, their options, their
//! help and their JSON fields come from one table (`COMMANDS`), so the help cannot drift from the code.
//! A plan is saved only where `--save` names a file or `--in-place` is given, through the same atomic
//! `Doc` save as the window. Exit codes: 0 ok, 1 a check found something at or above its level
//! (`check`, `report --strict`, a `run` step), 2 a usage, file or plan error.
use crate::{doc::{Doc, Op}, fields::Calc, io, ops, period, progin, progress, risk, templates, Project};
use chrono::NaiveDate;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const FMT: &str = "%Y-%m-%d";

/// One command: its name, what follows the name, what it does, its options ("--name VALUE" takes a
/// value; "--name" is a switch), the JSON fields it writes with --json, and whether it opens a plan.
pub struct Cmd { pub name: &'static str, pub args: &'static str, pub about: &'static str, pub flags: &'static [(&'static str, &'static str)], pub json: &'static str, pub plan: bool }

const SAVE: (&str, &str) = ("--save OUT", "save the changed plan to OUT (.dplan or an export format)");
const IN_PLACE: (&str, &str) = ("--in-place", "save the changed plan over the file it was read from");
const JSON: (&str, &str) = ("--json", "write the result as JSON (the fields below)");

/// Options every command takes.
pub const COMMON: [(&str, &str); 3] = [("--quiet", "print nothing but errors; the exit code tells the result"), ("--help", "this help"), ("--project ID", "the project of an XER file that holds several (see `projects`)")];

/// Every command, in the order the help lists them.
pub const COMMANDS: [Cmd; 32] = [
    Cmd { name: "info", args: "FILE", about: "plan facts: dates, tasks, cost, critical tasks (JSON)", flags: &[], json: "name, start, finish, duration, status_date, tasks, done, late, complete_pct, work, cost, spi, cpi, critical_tasks, error, figures {KEY: {value, text}} (finish, bl_finish, variance, pct, pct_work, pct_phys, progress, planned, spi, cpi, eac, float, bac, cost, ac, budget, issues, mh_planned, mh_earned, health, tasks)", plan: true },
    Cmd { name: "schedule", args: "FILE", about: "every task with its dates and float", flags: &[("--csv", "as CSV (RFC 4180)")], json: "", plan: true },
    Cmd { name: "update", args: "FILE --status-date D", about: "Update Period without the window: progress from a sheet, timesheet hours, the new status date, the threshold check and, with --close, the period closed, as one operation", flags: &[
        ("--status-date D", "the new status date (YYYY-MM-DD)"), ("--progress SHEET", "progress by Activity ID from a .csv or .xlsx in the columns the window's Update from Spreadsheet reads (Activity ID, Actual start, % complete, Actual finish, Remaining duration…)"),
        ("--hours SHEET", "timesheet hours to book (Person, Task ID, Task name, Date, Hours); tasks with hours take their % from them"), ("--assign", "with --hours: add people to tasks they are not on"),
        ("--close", "close the period after the update"), ("--label TEXT", "the closed period's name (default: Week ending D / Month ending D)"), ("--clear-progress", "allow rows that clear progress already recorded"),
        ("--dry-run", "show what the update would do; save nothing"), SAVE, IN_PLACE, JSON],
        json: "file, status_date, previous_status_date, dry_run, finish_before, finish_after, finish_days, started, finished, moved, issues_new, issues_cleared, closed, progress {rows, matched, missing, errors}, hours {lines, hours, people, tasks, problems}, saved", plan: true },
    Cmd { name: "check", args: "FILE", about: "the health checks and the threshold rules at the status date, with an exit code a script or CI can act on", flags: &[
        ("--fail-on LEVEL", "high (default), medium, low or any, or none: exit 1 when a threshold is breached at or above it"), ("--min-health N", "exit 1 when the health score is below N (0-100)"), JSON],
        json: "file, status_date, health {score, grade, assessed}, checks [{key, name, value, limit, pass, count, total}], breaches [{rule, severity, subject, name, value, limit, unit, title}], counts {high, medium, low}, fail_on, min_health, failed, reasons", plan: true },
    Cmd { name: "convert", args: "IN OUT", about: "convert a plan between formats by extension: reads .dplan .xml .xer .pmxml .mpx .mpp .csv .xlsx .json; writes .dplan .xml .xer .pmxml .mpx .csv .xlsx .json .html .ics; lists what the output leaves out", flags: &[JSON],
        json: "in, out, read, left_out", plan: false },
    Cmd { name: "baseline", args: "FILE", about: "save the current dates of every task as a baseline", flags: &[("--n N", "the baseline, 0 (default) to 10"), ("--replace", "replace a baseline the plan already has"), SAVE, IN_PLACE, JSON], json: "file, baseline, tasks, replaced, saved", plan: true },
    Cmd { name: "level", args: "FILE", about: "level resources (delay tasks so no one is over capacity)", flags: &[SAVE, IN_PLACE, JSON], json: "file, finish_before, finish_after, finish_days, moved, saved", plan: true },
    Cmd { name: "optimise", args: "FILE", about: "resource-constrained optimisation: the shortest finish (or the lowest peak) within the resources' capacity, against today's levelling, and what holds the finish; with --save or --in-place the picked option is written as levelling delays", flags: &[
        ("--objective O", "finish (default), peak or balanced: the option picked"), ("--budget MS", "a cap on the search time in ms (default 3000)"), ("--iterations N", "candidate schedules to try (default: by the plan's size)"),
        ("--seed N", "the seed of the random variants (default 1)"), ("--finish-by D", "no later than (YYYY-MM-DD): the lowest peak and the balance among options finishing by D"), SAVE, IN_PLACE, JSON],
        json: "file, objective, picked, options [{key, finish, days, peak, peaks [{uid, name, peak, max}], delay_days, moved, over_days, estimated, repaired}], holds [{uid, id, name, start, finish, by, resource, after}], more [{uid, name, steps, days}], candidates, iterations, budget_hit, nothing, limit_missed, fallback, notes, saved", plan: true },
    Cmd { name: "lob", args: "FILE", about: "line of balance: a flow line per trade through the locations of one level, each trade's production rate, and the warnings (a trade catching up with the one ahead, buffers under the minimum, two trades in a location, crews leaving and coming back)", flags: &[
        ("--level N", "the location level (1 at the top; default: the level most tasks are on)"), ("--group G", "resource, wbs or code:NAME (default: a Trade or Crew code, else resources, else WBS)"),
        ("--buffer DAYS", "the smallest buffer between trades, in working days"), ("--buffer-locs N", "the smallest buffer, in locations"), ("--one-trade", "one trade per location at a time"), ("--gap DAYS", "the longest a crew may leave (working days; 0 not checked)"), JSON],
        json: "file, level, group, locations [{id, name, path, qty, unit}], lines [{key, name, start, finish, plan_finish, total, unit, rate_plan, rate_now, rate_actual, tasks, cells [{location, start, finish, pct}]}], warnings [{kind, line, other, location, date, value, count, text, uids}], more, tasks, missing, above, ungrouped, hidden", plan: true },
    Cmd { name: "takt", args: "FILE --spec SPEC.json", about: "takt planning: generate (or update, by its name or id) a takt train from a JSON spec ({name, zones, takt, start, wagons [{name, takts, crew, res, buffer}]}); with --save or --in-place the tasks are written", flags: &[
        ("--spec SPEC.json", "the train: zones as location ids or names, takt in working days"), SAVE, IN_PLACE, JSON],
        json: "file, train, name, periods, finish, tasks, links, added, updated, removed, kept, grid [[wagon index, -1 empty, -2 buffer] per zone], zones, wagons, saved", plan: true },
    Cmd { name: "link4d", args: "FILE", about: "the 4D link with Datum Layout: the plant model's objects linked to tasks (by hand and by rules), the checks, and the 4D file Datum Layout reads to play the build sequence", flags: &[
        ("--model M.dlayout", "read (or re-read) the plant model: what was added, removed or renamed is listed; with --save or --in-place the plan keeps it"),
        ("--export OUT.d4d.json", "write the 4D file (the linked tasks with their planned and now dates, the objects with their tasks and roles)"),
        ("--check", "exit 1 when a check finds something (objects linked to no task, links to objects that have gone, objects in two tasks at once, rules that match nothing, and tasks with no objects when the plan says which should have them)"),
        SAVE, IN_PLACE, JSON],
        json: "file, model {file, name, hash, read}, objects, linked, by_hand, by_rule, found_by_tag, rules [{id, rule, task, task_name, role, objects}], checks [{key, name, count, text, tasks, objects [{uid, tag, kind}]}], changes {added, removed, renamed, by_tag, list}, exported, failed, saved", plan: true },
    Cmd { name: "compare", args: "A B", about: "the change record from plan A to plan B: dates, durations, links, progress, the critical path", flags: &[JSON], json: "finish, finish_var, days, tasks, moved, added, deleted, entered, left, counts, items [{uid, id, name, kind, was, now, days, why, by, cp, crit}]", plan: false },
    Cmd { name: "run", args: "SCRIPT.json", about: "run a batch of steps over one or more plans (see the guide's Command line section)", flags: &[JSON], json: "files [{file, code, steps [{step, code, text}]}], code", plan: false },
    Cmd { name: "ledger", args: "FILE", about: "the closed periods and the change ledger of one: the period's figures (original and corrected), what was missing or stale, and the tasks that moved with what drove them", flags: &[
        ("--period N", "a closed period, 1 the first (default: the last)"), ("--export OUT", "write the ledger to OUT (.xlsx, .ods or .csv)"), JSON],
        json: "periods [{n, label, date, state, hash, template, since, moved, figs [{key, value, text}], corrected, corrections [{on, by, reason, figs}], notes, lines [{uid, id, name, scope, start, finish, days, driver, cal, status, rem, pct, source, by, accepted, crit}], shown, old}]", plan: true },
    Cmd { name: "quality", args: "FILES|DIR", about: "the schedule-quality figures of several plans side by side (a folder's plans, or a master and its subplans), and each plan's trend over its closed periods; plans not read or stale are listed", flags: &[
        ("--md OUT", "also write the benchmark as Markdown to OUT"), JSON],
        json: "plans [{name, file, status, grade, assessed, state, problem}], rows [{key, name, unit, values}], trends [{plan, periods, rows}], unread, stale", plan: false },
    Cmd { name: "verify", args: "[DIR]", about: "run the reference corpus (default crates/core/tests/corpus): each case's values against the hand-worked ones, self-authored and independent cases apart; exit 1 when one fails", flags: &[
        ("--suite S", "one suite: cpm, calendars, resources, evm, multiplan, exchange, risk, period, reporting, linear or link4d"), ("--md OUT", "write the results as Markdown to OUT (docs/quality/RESULTS.md)"), JSON],
        json: "version, dir, cases [{id, suite, title, source, by, on, dir, state, error, values [{what, probe, expect, got, pass, why}]}], totals [{source, suite, cases, pass, fail, not_run, values, values_pass, values_fail, values_not_run}]", plan: false },
    Cmd { name: "report", args: "FILE", about: "the import report of an XML, XER or .mpp file: what was read, changed or left out, and whether the dates match the file", flags: &[("--strict", "exit 1 when the dates differ from the file")], json: "", plan: false },
    Cmd { name: "projects", args: "FILE", about: "the projects of an XER file (ID, name, activities)", flags: &[], json: "", plan: false },
    Cmd { name: "ops", args: "", about: "the named operations, with an example of each", flags: &[], json: "", plan: false },
    Cmd { name: "apply", args: "FILE --op JSON…", about: "change a plan by operations, e.g. --op '{\"Set\":{\"uid\":2,\"field\":\"dur\",\"value\":\"4d\"}}'", flags: &[("--op JSON", "an operation (repeat for more; see `ops`)"), SAVE, IN_PLACE], json: "", plan: true },
    Cmd { name: "export", args: "FILE OUT", about: "save as .dplan .xml .xer .csv .xlsx .json .html .ics .mpx .pmxml", flags: &[IN_PLACE], json: "", plan: true },
    Cmd { name: "risk", args: "FILE", about: "schedule risk: P50, P80, P90 finish", flags: &[("--runs N", "simulation runs (default 1000)")], json: "", plan: true },
    Cmd { name: "lookahead", args: "FILE", about: "the next weeks' work and open constraints", flags: &[("--weeks N", "weeks ahead (default 3)")], json: "", plan: true },
    Cmd { name: "pack", args: "FILE OUT.pptx|OUT.docx", about: "write a report pack as a presentation or a document (by the extension)", flags: &[("--pack NAME", "a pack the plan saved"), ("--template KEY", "a built-in template (monthly, weekly, executive, milestones, lookahead, risk, revision, procurement), a .dpack file or the name of a template you saved"), ("--look LOOK", "blue, mono or grey"), ("--style FILE", "a company style (.pptx .potx .docx .dotx)"), ("--charts STYLE", "company (default with a style) or pack: the charts' look"), ("--period N", "report closed period N (1 the first): its key figures and change ledger as stored at the close"), ("--original", "with --period: the period's original figures, not the corrected ones")], json: "", plan: true },
    Cmd { name: "hours", args: "FILE", about: "a timesheet week: each task's hours per day, planned and left", flags: &[("--week D", "a day of the week (default: the status date)"), ("--person NAME", "one person"), ("--show WHAT", "assigned, progress or all")], json: "", plan: true },
    Cmd { name: "hours-import", args: "FILE SHEET", about: "book the hours of a timesheet sheet (Person, Task ID, Task name, Date, Hours)", flags: &[("--assign", "add people to tasks they are not on"), SAVE, IN_PLACE], json: "", plan: true },
    Cmd { name: "budget", args: "FILE", about: "the budget by account against baseline, forecast, actual and committed cost, and the funding check", flags: &[("--unit U", "week or month"), JSON], json: "budget, funding", plan: true },
    Cmd { name: "issues", args: "FILE", about: "the issues register and its threshold rules; --check shows what checking the rules at the status date would raise and clear (and does it when saved)", flags: &[("--check", "check the rules now"), SAVE, IN_PLACE, JSON], json: "issues, rules, counts, check", plan: true },
    Cmd { name: "views", args: "FILE", about: "the plan's layouts, tables, filters, groups and bar style", flags: &[("--library PATH", "a views library or .dviews file: whether each is in it"), JSON], json: "views, library", plan: true },
    Cmd { name: "new", args: "NAME START [TEMPLATE]", about: "start a plan (START like 2026-11-02; templates: see `templates`); saved as NAME.dplan unless --save names a file", flags: &[SAVE], json: "", plan: false },
    Cmd { name: "templates", args: "", about: "the plan templates", flags: &[], json: "", plan: false },
    Cmd { name: "mcp", args: "[FILE]", about: "serve every plan tool to an AI assistant (Model Context Protocol, stdio), e.g. claude mcp add datum-plan -- datum-cli mcp plan.dplan", flags: &[], json: "", plan: false },
];

pub const EXIT: &str = "Exit codes: 0 ok; 1 a check found something at or above its level (check, report --strict, a run step);\n2 a usage, file or plan error (the message says which).";

/// The help of every command, or of one.
pub fn help(cmd: Option<&Cmd>) -> String {
    let flags = |f: &[(&str, &str)]| f.iter().map(|(n, a)| format!("  {n:<20} {a}\n")).collect::<String>();
    match cmd {
        None => {
            let mut o = String::from("datum-cli: Datum Plan on the command line (also `Datum Plan.exe --cli COMMAND …`)\n\n");
            for c in &COMMANDS { o += &format!("  {:<40} {}\n", format!("{} {}", c.name, c.args), c.about) }
            o + &format!("\nFILE is a .dplan, Project XML, XER, PMXML, MPX or .mpp file. A plan is saved only with --save OUT or --in-place.\n`datum-cli COMMAND --help` shows a command's options and JSON fields. Every command takes:\n{}\n{EXIT}", flags(&COMMON))
        }
        Some(c) => {
            let mut o = format!("datum-cli {} {}\n\n{}\n", c.name, c.args, c.about);
            if !c.flags.is_empty() { o += &format!("\nOptions:\n{}", flags(c.flags)) }
            o += &format!("\nEvery command takes:\n{}", flags(&COMMON));
            if !c.json.is_empty() { o += &format!("\nJSON fields: {}\n", c.json) }
            o + "\n" + EXIT
        }
    }
}

/// A failure: its exit code (1 a check found something, 2 usage, file or plan) and message.
#[derive(Debug, Clone, PartialEq)]
pub struct Fail { pub code: i32, pub msg: String }
fn usage(m: impl Into<String>) -> Fail { Fail { code: 2, msg: m.into() } }
impl From<String> for Fail { fn from(m: String) -> Self { usage(m) } }
impl From<&str> for Fail { fn from(m: &str) -> Self { usage(m) } }

/// What a command printed and its exit code (0, or 1 when a check found something).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Done { pub code: i32, pub text: String }
fn ok(text: impl Into<String>) -> Result<Done, Fail> { Ok(Done { code: 0, text: text.into() }) }
type R = Result<Done, Fail>;

/// A command's arguments, read against its options: the words, the options with values, the switches.
#[derive(Default, Debug, Clone)]
pub struct Args { pub pos: Vec<String>, pub vals: Vec<(String, String)>, pub on: Vec<String> }

impl Args {
    pub fn val(&self, k: &str) -> Option<&str> { self.vals.iter().find(|v| v.0 == k).map(|v| v.1.as_str()) }
    pub fn all(&self, k: &str) -> Vec<&str> { self.vals.iter().filter(|v| v.0 == k).map(|v| v.1.as_str()).collect() }
    pub fn on(&self, k: &str) -> bool { self.on.iter().any(|x| x == k) }
    fn num<T: std::str::FromStr>(&self, k: &str) -> Result<Option<T>, Fail> { self.val(k).map(|v| v.parse().map_err(|_| usage(format!("{k} takes a number, not {v}.")))).transpose() }
    fn date(&self, k: &str) -> Result<Option<NaiveDate>, Fail> { self.val(k).map(|v| NaiveDate::parse_from_str(v, FMT).map_err(|_| usage(format!("{k} is a day like 2026-11-02, not {v}.")))).transpose() }
}

/// An option of the command (or a common one): its name and whether it takes a value.
fn spec(c: &Cmd, name: &str) -> Option<bool> { c.flags.iter().chain(&COMMON).find(|f| f.0.split(' ').next() == Some(name)).map(|f| f.0.contains(' ')) }

/// Reads the words after the command's name against its options; an unknown option is a usage error.
pub fn parse(c: &Cmd, words: &[String]) -> Result<Args, Fail> {
    let mut a = Args::default();
    let mut it = words.iter();
    while let Some(w) = it.next() {
        if !w.starts_with("--") || w == "--" { a.pos.push(w.clone()); continue }
        match spec(c, w) {
            Some(true) => { let v = it.next().ok_or_else(|| usage(format!("{w} needs a value; see `datum-cli {} --help`.", c.name)))?; a.vals.push((w.clone(), v.clone())) }
            Some(false) => a.on.push(w.clone()),
            None => return Err(usage(format!("{} has no option {w}; see `datum-cli {} --help`.", c.name, c.name))),
        }
    }
    Ok(a)
}

/// A plan being worked on: the document, the file it came from, what reading it said, and whether a
/// `run` script holds it (then its steps never save; a save step does).
pub struct Ctx { pub d: Doc, pub file: String, pub notes: Vec<String>, pub today: NaiveDate, pub script: bool, pub base: PathBuf }

impl Ctx {
    /// A path as given, or under the script's folder.
    fn path(&self, p: &str) -> PathBuf { let q = Path::new(p); if q.is_absolute() { q.into() } else { self.base.join(q) } }
}

/// Opens a plan: a .dplan as the window opens it (a newer file format is refused with its message),
/// an exchange file through its import (with the import's report).
pub fn open(file: &str, project: Option<&str>, today: NaiveDate, base: &Path) -> Result<Ctx, Fail> {
    let path = if Path::new(file).is_absolute() { PathBuf::from(file) } else { base.join(file) };
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let (d, notes) = if ext == "dplan" { (Doc::open(&path)?, vec![]) } else {
        match io::import_project(&path, project)? {
            io::Imported::Plan(p, n) => (Doc::new(*p), n),
            io::Imported::Table(_) => return Err(usage("A spreadsheet needs its columns mapped: use `convert` (it guesses them) or import it in the app.")),
        }
    };
    Ok(Ctx { d, file: path.display().to_string(), notes, today, script: false, base: base.into() })
}

/// The formats a plan is written as, by extension.
const WRITES: [&str; 10] = ["dplan", "xml", "xer", "csv", "xlsx", "json", "html", "ics", "mpx", "pmxml"];

/// Writes a .dplan (the window's atomic save; refused when someone else changed the file since it was
/// read) or an export format, by extension; other extensions are refused.
pub fn write(d: &mut Doc, out: &Path, today: NaiveDate) -> Result<(), String> {
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "dplan" => d.save(out),
        "xer" => io::export_xer(&d.p, out, today, io::xer::DEFAULT_VERSION).map(|_| ()),
        e if WRITES.contains(&e) => io::export(&d.p, out, FMT, today, &[]),
        _ => Err(format!("Datum Plan writes .dplan, .xml, .xer, .csv, .xlsx, .json, .html, .ics, .mpx or .pmxml, not \"{}\".", out.display())),
    }
}

/// Whether two paths name the same file.
fn same_file(a: &Path, b: &Path) -> bool { a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y) }

/// Saves where the command was told to (--save OUT, or --in-place over its own file); nothing otherwise.
fn keep(x: &mut Ctx, a: &Args) -> Result<Option<String>, Fail> {
    let out = match (a.val("--save"), a.on("--in-place")) {
        (Some(_), true) => return Err(usage("Give --save OUT or --in-place, not both.")),
        (Some(o), _) => x.path(o),
        (None, true) => PathBuf::from(&x.file),
        (None, false) => return Ok(None),
    };
    if x.script { return Err(usage("In a run script a save step saves the plan; leave out --save and --in-place.")) }
    write(&mut x.d, &out, x.today)?;
    Ok(Some(out.display().to_string()))
}

fn saved_line(s: &Option<String>) -> String { match s { Some(f) => format!("\nSaved {f}"), None => "\nNot saved (give --save OUT or --in-place to keep it).".into() } }

/// Runs the words of a command line (without the program's name).
pub fn run(words: &[String], today: NaiveDate) -> R {
    let Some(first) = words.first() else { return ok(help(None)) };
    match first.as_str() {
        "help" | "-h" | "--help" => return ok(words.get(1).and_then(|n| COMMANDS.iter().find(|c| c.name == n)).map_or_else(|| help(None), |c| help(Some(c)))),
        "--version" | "version" => return ok(format!("datum-cli {}", env!("CARGO_PKG_VERSION"))),
        _ => {}
    }
    let c = COMMANDS.iter().find(|c| c.name == first).ok_or_else(|| usage(format!("Unknown command {first}.\n\n{}", help(None))))?;
    let a = parse(c, &words[1..])?;
    if a.on("--help") { return ok(help(Some(c))) }
    let base = PathBuf::new();
    if c.plan {
        let file = a.pos.first().ok_or_else(|| usage(format!("Give the plan file: datum-cli {} {}", c.name, c.args)))?;
        let mut x = open(file, a.val("--project"), today, &base)?;
        return on_plan(c, &mut x, &a);
    }
    match c.name {
        "convert" => convert(&a, today),
        "quality" => quality(&a, today),
        "verify" => verify(&a, words, today),
        "compare" => compare(&a, today),
        "run" => run_script(&a, today),
        "report" => report(&a),
        "projects" => ok(serde_json::to_string_pretty(&io::xer_projects(Path::new(a.pos.first().ok_or("Give the XER file.")?))?).unwrap_or_default()),
        "ops" => ok(ops::catalog().iter().map(|o| format!("{}\n  {}\n  {}\n", o.name, o.about, o.example)).collect::<Vec<_>>().join("\n")),
        "templates" => ok(templates::TEMPLATES.iter().map(|t| format!("{:<14} {}", t.id, t.name)).collect::<Vec<_>>().join("\n")),
        "new" => {
            let mut d = Doc::new(new_plan(a.pos.first().ok_or("Give a name.")?, a.pos.get(1).ok_or("Give a start date.")?, a.pos.get(2).map(String::as_str))?);
            let out = match a.val("--save") { Some(o) => o.to_string(), None => {
                let o = format!("{}.dplan", d.p.name.replace(['/', '\\', ':'], "-"));
                if Path::new(&o).exists() { return Err(usage(format!("{o} already exists; give --save OUT to choose the file."))) }
                o
            } };
            write(&mut d, Path::new(&out), today)?;
            ok(format!("Saved {out}"))
        }
        "mcp" => Err(usage("mcp serves on stdin and stdout: run it as `datum-cli mcp [FILE]`.")),
        x => Err(usage(format!("Unknown command {x}."))),
    }
}

/// The commands that work on an open plan (from the command line, or a step of a run script).
pub fn on_plan(c: &Cmd, x: &mut Ctx, a: &Args) -> R {
    let today = x.today;
    let json_out = a.on("--json");
    match c.name {
        "info" => ok(info(&x.d.p, today)?.to_string()),
        "schedule" => ok(table(&x.d.p, a.on("--csv"), today)?),
        "update" => update(x, a),
        "check" => check(x, a),
        "baseline" => {
            let n: u8 = a.num("--n")?.unwrap_or(0);
            if n > 10 { return Err(usage("--n is a baseline from 0 to 10.")) }
            let had = x.d.p.tasks.iter().filter(|t| t.bls.contains_key(&n)).count();
            if had > 0 && !a.on("--replace") { return Err(usage(format!("{had} tasks already have baseline {n}; give --replace to replace it."))) }
            x.d.apply(Op::Baseline { uids: vec![], clear: false, n }, FMT)?;
            let tasks = x.d.p.tasks.iter().filter(|t| t.bls.contains_key(&n)).count();
            let s = keep(x, a)?;
            if json_out { return ok(json!({ "file": x.file, "baseline": n, "tasks": tasks, "replaced": had > 0, "saved": s }).to_string()) }
            ok(format!("Baseline {n} set for {tasks} tasks{}.{}", if had > 0 { " (replaced)" } else { "" }, saved_line(&s)))
        }
        "level" => {
            let before = x.d.p.clone();
            x.d.apply(Op::Level { uids: vec![], clear: false }, FMT)?;
            let r = period::result(&before, &x.d.p, FMT)?;
            let s = keep(x, a)?;
            let (f0, f1) = (finish_text(r.finish), finish_text(r.new_finish));
            if json_out { return ok(json!({ "file": x.file, "finish_before": f0, "finish_after": f1, "finish_days": r.days, "moved": r.moved.count, "saved": s }).to_string()) }
            ok(format!("Levelled: {} tasks moved; finish {f0} → {f1} ({}).{}", r.moved.count, days(r.days), saved_line(&s)))
        }
        "optimise" => {
            let mut st = x.d.p.optimise.clone().unwrap_or_default();
            if let Some(o) = a.val("--objective") { st.objective = serde_json::from_value(json!(o)).map_err(|_| usage(format!("--objective is finish, peak or balanced, not {o}.")))? }
            if let Some(v) = a.num("--budget")? { st.budget_ms = v }
            if let Some(v) = a.num("--iterations")? { st.iterations = v }
            if let Some(v) = a.num("--seed")? { st.seed = v }
            if let Some(v) = a.date("--finish-by")? { st.finish_by = Some(v) }
            st.check().map_err(usage)?;
            let o = crate::optimise::optimise(&x.d.p, &[], &st)?;
            let c = &o.options[o.pick];
            let save = a.val("--save").is_some() || a.on("--in-place");
            if save { x.d.apply(Op::Optimise { uids: vec![], option: c.key.clone(), settings: Some(st.clone()), delays: c.delays.clone() }, FMT)? }
            let s = keep(x, a)?;
            if json_out {
                let opts: Vec<Value> = o.options.iter().map(|c| json!({ "key": c.key, "finish": finish_text(c.finish), "days": c.days, "peak": c.peak, "peaks": c.peaks, "delay_days": c.delay_days, "moved": c.moved, "over_days": c.over_days, "estimated": c.estimated, "repaired": c.repaired })).collect();
                let holds: Vec<Value> = o.holds.iter().map(|h| json!({ "uid": h.uid, "id": h.id, "name": h.name, "start": crate::cal::date_of(h.start).format(FMT).to_string(), "finish": finish_text(h.finish), "by": h.by, "resource": h.resource, "after": h.after })).collect();
                return ok(json!({ "file": x.file, "objective": st.objective, "picked": c.key, "options": opts, "holds": holds, "more": o.more, "candidates": o.candidates, "iterations": o.iterations, "budget_hit": o.budget_hit, "nothing": o.nothing, "limit_missed": o.limit_missed, "fallback": o.fallback, "notes": o.notes, "saved": s }).to_string())
            }
            ok(format!("{}{}", crate::optimise::text(&o, FMT), if save { saved_line(&s) } else { "\nNot saved (give --save OUT or --in-place to write the picked option).".into() }))
        }
        "lob" => {
            let mut o = x.d.p.locations.opts.clone();
            if let Some(v) = a.num("--level")? { o.level = v }
            if let Some(v) = a.val("--group") { o.group = v.trim().to_string() }
            if let Some(v) = a.num("--buffer")? { o.buffer_days = v }
            if let Some(v) = a.num("--buffer-locs")? { o.buffer_locs = v }
            if let Some(v) = a.num("--gap")? { o.gap_days = v }
            if a.on("--one-trade") { o.one_trade = true }
            o.check().map_err(usage)?;
            if x.d.p.locations.list.is_empty() { return Err(usage("The plan has no locations: add them in the window (Schedule › Locations) or with the LocPut operation.")) }
            let c = Calc::new(&x.d.p, FMT, x.today);
            let l = crate::lob::lob(&c, &o);
            if !json_out { return ok(crate::lob::text(&l, FMT)) }
            let day = |t: i64| crate::cal::date_of(t).format(FMT).to_string();
            ok(json!({ "file": x.file, "level": l.level, "group": l.group, "locations": l.rows.iter().map(|r| json!({ "id": r.id, "name": r.name, "path": r.path, "qty": r.qty, "unit": r.unit })).collect::<Vec<_>>(),
                "lines": l.lines.iter().map(|k| json!({ "key": k.key, "name": k.name, "start": day(k.start), "finish": finish_text(k.finish), "plan_finish": finish_text(k.plan_finish), "total": k.total, "unit": k.unit, "rate_plan": k.rate_plan, "rate_now": k.rate_now, "rate_actual": k.rate_actual, "tasks": k.tasks,
                    "cells": k.cells.iter().map(|c| json!({ "location": l.rows[c.row].name, "start": day(c.start), "finish": finish_text(c.finish), "pct": c.pct })).collect::<Vec<_>>() })).collect::<Vec<_>>(),
                "warnings": l.warnings.iter().map(|w| json!({ "kind": w.kind, "line": l.lines[w.line].name, "other": w.other.map(|k| l.lines[k].name.clone()), "location": l.rows[w.row].path, "date": day(w.at), "value": w.value, "count": w.count, "text": w.text, "uids": w.uids })).collect::<Vec<_>>(),
                "more": l.more, "tasks": l.tasks, "missing": l.missing, "above": l.above, "ungrouped": l.ungrouped, "hidden": l.hidden }).to_string())
        }
        "takt" => {
            let f = a.val("--spec").ok_or_else(|| usage("Give the train with --spec SPEC.json."))?;
            let v: Value = serde_json::from_str(&std::fs::read_to_string(f).map_err(|e| usage(format!("{f}: {e}")))?).map_err(|e| usage(format!("{f} is not JSON: {e}")))?;
            let t = crate::takt::from_json(&x.d.p, &v).map_err(usage)?;
            let g = crate::takt::grid(&x.d.p, &t).map_err(usage)?;
            let mut q = x.d.p.clone();
            let done = crate::takt::generate(&mut q, t.clone())?;
            let save = a.val("--save").is_some() || a.on("--in-place");
            if save { x.d.apply(Op::Takt { train: t.clone(), delete: false }, FMT)? }
            let s = keep(x, a)?;
            let id = q.locations.trains.iter().find(|y| y.name == t.name.trim()).map_or(done.train, |y| y.id);
            if json_out { return ok(json!({ "file": x.file, "train": id, "name": t.name.trim(), "periods": g.periods, "finish": finish_text(g.finish), "tasks": g.tasks, "links": g.links, "added": done.added, "updated": done.updated, "removed": done.removed, "kept": done.kept, "grid": g.cells, "zones": g.zones, "wagons": g.wagons, "saved": s }).to_string()) }
            let mut o = format!("Takt train {} ({} trades × {} zones, takt {} working days): {} takts, finish {}.\n", t.name.trim(), g.wagons.len(), g.zones.len(), t.takt, g.periods, finish_text(g.finish));
            let w = g.zones.iter().map(|z| z.chars().count()).max().unwrap_or(4).max(4);
            for (z, row) in g.zones.iter().zip(&g.cells) { o += &format!("  {z:w$} {}\n", row.iter().map(|&c| match c { -1 => ".".to_string(), -2 => "b".into(), k => ((b'A' + (k as u8 % 26)) as char).to_string() }).collect::<String>()) }
            o += &format!("  {}\n", g.wagons.iter().enumerate().map(|(k, n)| format!("{} {n}", (b'A' + (k as u8 % 26)) as char)).collect::<Vec<_>>().join(" · "));
            o += &format!("Tasks: {} added, {} updated, {} removed, {} kept (started).", done.added, done.updated, done.removed, done.kept);
            ok(format!("{o}{}", if save { saved_line(&s) } else { "\nNot saved (give --save OUT or --in-place to write the tasks).".into() }))
        }
        "link4d" => {
            if let Some(m) = a.val("--model") {
                let path = x.path(m);
                let file = crate::link4d::rel(Some(Path::new(&x.file)), &path);
                let read = chrono::Local::now().naive_local().format("%Y-%m-%d %H:%M").to_string();
                let model = crate::link4d::read(&path, &file, &read).map_err(usage)?;
                x.d.apply(Op::Link4dModel { model: Some(model) }, FMT)?;
            }
            let c = Calc::new(&x.d.p, FMT, x.today);
            if let Some(e) = &c.error { return Err(usage(e.clone())) }
            let v = crate::link4d::view(&c, &crate::link4d::Filter { limit: 1, ..Default::default() });
            let exported = match a.val("--export") { Some(o) => { let out = x.path(o); crate::link4d::write(&c, &out).map_err(usage)?; Some(out.display().to_string()) } None => None };
            let chosen = !v.opts.code.is_empty() || !v.opts.wbs.is_empty();
            let failed = a.on("--check") && v.checks.iter().any(|k| k.count > 0 && (k.key != "no_objects" || chosen));
            drop(c);
            let s = keep(x, a)?;
            let code = i32::from(failed);
            if json_out {
                let j = json!({ "file": x.file, "model": if v.file.is_empty() { Value::Null } else { json!({ "file": v.file, "name": v.name, "hash": v.hash, "read": v.read }) }, "objects": v.objects, "linked": v.linked, "by_hand": v.by_hand, "by_rule": v.by_rule, "found_by_tag": v.by_tag,
                    "rules": v.rules.iter().map(|r| json!({ "id": r.rule.id, "rule": r.text, "task": r.rule.task, "task_name": r.task_name, "role": r.rule.role.name(), "objects": r.objects })).collect::<Vec<_>>(), "checks": v.checks, "changes": v.changes, "exported": exported, "failed": failed, "saved": s });
                return Ok(Done { code, text: j.to_string() });
            }
            let mut o = crate::link4d::text(&Calc::new(&x.d.p, FMT, x.today));
            if let Some(ch) = &v.changes { o += &format!("\nRe-read: {} added, {} removed, {} renamed, {} found by tag{}", ch.added, ch.removed, ch.renamed, ch.by_tag, ch.list.iter().take(10).map(|l| format!("\n  {l}")).collect::<String>()) }
            if let Some(e) = &exported { o += &format!("\nWrote {e}") }
            if a.val("--model").is_some() { o += &saved_line(&s) }
            Ok(Done { code, text: o })
        }
        "apply" => {
            let list = a.all("--op");
            if list.is_empty() { return Err(usage("Give at least one --op JSON (see `datum-cli ops`).")) }
            for (k, j) in list.iter().enumerate() {
                let op: Op = serde_json::from_str(j).map_err(|e| usage(format!("--op {}: not an operation ({e})", k + 1)))?;
                if crate::protect::confirms(&op) { return Err(usage(format!("--op {}: {}", k + 1, crate::protect::REFUSED))) }
                x.d.apply(op, FMT).map_err(|e| usage(format!("--op {}: {e}", k + 1)))?;
            }
            let s = keep(x, a)?;
            ok(format!("{}{}", info(&x.d.p, today)?, s.map_or(String::new(), |f| format!("\nSaved {f}"))))
        }
        "export" => {
            let out = x.path(a.pos.get(1).ok_or("Give the file to write.")?);
            if same_file(&out, Path::new(&x.file)) && !a.on("--in-place") { return Err(usage("That is the plan's own file: give --in-place to write over it.")) }
            write(&mut x.d, &out, today)?;
            ok(format!("Saved {}", out.display()))
        }
        "risk" => ok(sim(&x.d.p, a.num("--runs")?.unwrap_or(1000))?.to_string()),
        "lookahead" => ok(serde_json::to_string_pretty(&progress::lookahead(&Calc::new(&x.d.p, FMT, today), a.num("--weeks")?.unwrap_or(3))).unwrap_or_default()),
        "pack" => pack(x, a),
        "hours" => {
            let p = &x.d.p;
            let day = a.date("--week")?.unwrap_or_else(|| p.status.unwrap_or(today));
            let person = match a.val("--person") { Some(n) => Some(p.resources.iter().find(|r| r.name.eq_ignore_ascii_case(n) || r.uid.to_string() == n).ok_or_else(|| usage(format!("No person called {n}.")))?.uid), None => None };
            let s = crate::sched::schedule(p)?;
            ok(crate::timesheet::text(&crate::timesheet::week(p, &s, day, person, a.val("--show").unwrap_or("assigned"))))
        }
        "hours-import" => {
            let sheet = x.path(a.pos.get(1).ok_or("Give the timesheet sheet (.csv or .xlsx).")?);
            let (_, rows) = io::table::read_sheet(&sheet, None)?;
            let im = crate::timesheet::import(&x.d.p, &rows, FMT)?;
            let mut out = format!("{} lines: {} hours for {} people on {} tasks", im.lines, im.hours, im.people, im.tasks);
            for (what, v) in [("Unknown people", &im.unknown_people), ("Unknown tasks", &im.unknown_tasks), ("Not assigned", &im.unassigned), ("Not used", &im.problems)] { if !v.is_empty() { out += &format!("\n{what}: {}", v.join("; ")) } }
            if im.cells.is_empty() { return Err(usage(format!("nothing to book\n{out}"))) }
            x.d.apply(Op::Hours { cells: im.cells, add: a.on("--assign") }, FMT)?;
            let s = keep(x, a)?;
            ok(out + &saved_line(&s))
        }
        "budget" => {
            let c = Calc::new(&x.d.p, FMT, today);
            let (o, f) = (crate::budget::view(&c), crate::budget::funding_view(&c, a.val("--unit").unwrap_or("month")));
            if json_out { return ok(serde_json::to_string_pretty(&json!({ "budget": o, "funding": f })).unwrap_or_default()) }
            ok(crate::budget::text(&x.d.p, &o, Some(&f)))
        }
        "issues" => {
            let chk = a.on("--check");
            let pv = chk.then(|| crate::issues::preview(&Calc::new(&x.d.p, FMT, today), Some(today)));
            let mut saved = String::new();
            if chk && (a.val("--save").is_some() || a.on("--in-place") || x.script) {
                x.d.apply(Op::IssueCheck { on: Some(today) }, FMT)?;
                if let Some(f) = keep(x, a)? { saved = format!("Saved {f}\n") }
            }
            let v = crate::issues::view(&Calc::new(&x.d.p, FMT, today));
            if json_out { return ok(serde_json::to_string_pretty(&json!({ "issues": v.issues, "rules": v.rules, "counts": v.counts, "check": pv })).unwrap_or_default()) }
            ok(format!("{}{saved}", crate::issues::text(&x.d.p, &v, pv.as_ref())))
        }
        "ledger" => {
            let p = &x.d.p;
            if p.snapshots.is_empty() { return Err(usage("The plan has no closed period yet (close one with update --close).")) }
            let n = match a.num::<usize>("--period")? { Some(n) if (1..=p.snapshots.len()).contains(&n) => n - 1, Some(_) => return Err(usage(format!("--period is a closed period from 1 to {}.", p.snapshots.len()))), None => p.snapshots.len() - 1 };
            if let Some(o) = a.val("--export") { crate::ledger::write(&x.path(o), p, n, FMT)? }
            let v = crate::ledger::view(p, Some(n), FMT, crate::ledger::MAX_LINES);
            if json_out { return ok(serde_json::to_string_pretty(&json!({ "periods": v })).unwrap_or_default()) }
            ok(crate::ledger::text(p, &v) + &a.val("--export").map_or(String::new(), |o| format!("\nSaved {o}")))
        }
        "views" => {
            let lib = a.val("--library").map(|f| std::fs::read_to_string(x.path(f)).map_err(|e| format!("Could not read {f}: {e}")).and_then(|t| crate::viewlib::read(&t))).transpose()?;
            let v = lib.as_ref().map(|l| crate::viewlib::view(&x.d.p, l, &[]));
            if json_out { return ok(serde_json::to_string_pretty(&json!({ "views": crate::viewlib::plan_views(&x.d.p), "library": v })).unwrap_or_default()) }
            ok(crate::viewlib::text(&x.d.p, v.as_ref()))
        }
        n => Err(usage(format!("{n} does not work on an open plan."))),
    }
}

fn finish_text(t: i64) -> String { crate::cal::date_of((t - 1).max(0)).format(FMT).to_string() }
fn days(d: i64) -> String { format!("{}{}d", if d > 0 { "+" } else if d < 0 { "-" } else { "±" }, d.abs()) }

/// A sheet's rows (the first sheet of a workbook).
fn rows_of(x: &Ctx, f: &str) -> Result<Vec<Vec<String>>, Fail> { Ok(io::table::read_sheet(&x.path(f), None).map_err(|e| usage(format!("{f}: {e}")))?.1) }

/// What a progress row records of a task: actual start, % complete, actual finish.
type Row = (Option<NaiveDate>, Option<f64>, Option<NaiveDate>);

/// Update Period from the command line: the same operation as the window's (`Op::UpdatePeriod`), in one
/// step with the hours booked and progress the window's period step does not take (remaining or
/// actual duration, physical %).
fn update(x: &mut Ctx, a: &Args) -> R {
    let date = a.date("--status-date")?.ok_or("Give --status-date YYYY-MM-DD.")?;
    let today = x.today;
    let mut q = Doc::new(x.d.p.clone());
    let mut ops: Vec<Op> = vec![];
    let mut out = format!("Period update to {date}{}", if a.on("--dry-run") { " (dry run: nothing is saved)" } else { "" });
    // Timesheet hours: booked first, so the tasks' % can come from them.
    let mut hours = Value::Null;
    if let Some(f) = a.val("--hours") {
        let im = crate::timesheet::import(&q.p, &rows_of(x, f)?, FMT)?;
        out += &format!("\nHours: {} lines, {} hours for {} people on {} tasks", im.lines, im.hours, im.people, im.tasks);
        let problems: Vec<String> = [&im.unknown_people, &im.unknown_tasks, &im.unassigned, &im.problems].iter().flat_map(|v| v.iter().cloned()).collect();
        if !problems.is_empty() { out += &format!("; not used: {}", problems.join("; ")) }
        hours = json!({ "lines": im.lines, "hours": im.hours, "people": im.people, "tasks": im.tasks, "problems": problems });
        if !im.cells.is_empty() { let op = Op::Hours { cells: im.cells, add: a.on("--assign") }; q.apply(op.clone(), FMT)?; ops.push(op) }
    }
    // Progress by Activity ID: what each row records, as the period's entries (actual start, %, actual finish).
    let mut by: std::collections::BTreeMap<u32, Row> = Default::default();
    let mut sets: Vec<Op> = vec![];
    let mut prog = Value::Null;
    if let Some(f) = a.val("--progress") {
        let rows = rows_of(x, f)?;
        // The rows matched by key (as Update from Spreadsheet matches them); their values are checked by the period's operation itself.
        let (pv, cells) = progin::read(&Calc::new(&q.p, FMT, today), &rows, &progin::guess(&rows));
        out += &format!("\nProgress: {} rows, {} tasks matched{}{}", pv.rows, pv.matched, if pv.missing.is_empty() { String::new() } else { format!("; not in the plan: {}", pv.missing.join(", ")) }, if pv.errors.is_empty() { String::new() } else { format!("; not used: {}", pv.errors.join("; ")) });
        prog = json!({ "rows": pv.rows, "matched": pv.matched, "missing": pv.missing, "errors": pv.errors });
        let mut bad = vec![];
        for (_, uid, field, v) in cells {
            if !matches!(field.as_str(), "astart" | "pct" | "afinish") { sets.push(Op::Set { uid, field, value: v }); continue }
            let e = by.entry(uid).or_default();
            match (field.as_str(), crate::parse::date_in(&v, FMT)) {
                ("pct", _) => e.1 = v.parse().ok(),
                (_, Err(m)) => bad.push(format!("{v}: {m}")),
                ("astart", Ok(x)) => e.0 = Some(x),
                (_, Ok(x)) => e.2 = Some(x),
            }
        }
        if !bad.is_empty() { return Err(usage(format!("{f}: dates not read: {}", bad.join("; ")))) }
    }
    let mut rows: Vec<period::Entry> = by.iter().map(|(&uid, &(s, p, f))| {
        let state = if f.is_some() || p.is_some_and(|p| p >= 100.0) { "done" } else if s.is_some() || p.is_some_and(|p| p > 0.0) { "started" } else { "none" };
        period::Entry { uid, state: state.into(), start: s, finish: f, pct: p.filter(|_| state == "started") }
    }).collect();
    // Tasks with hours and no row: started from their first hours, at the % the hours give (as the window's Take % from the timesheet).
    let mut with_hours = false;
    if a.val("--hours").is_some() {
        let st = period::start(&q.p, today, None, Some(date))?;
        for r in st.tasks.iter().filter(|r| r.hours.is_some()) {
            with_hours = true;
            if let (Some((_, from, pct)), false) = (r.hours, by.contains_key(&r.uid) || r.state == "done") { rows.push(period::Entry { uid: r.uid, state: "started".into(), start: r.astart.or(Some(from)), finish: None, pct: Some(pct.min(99.0)) }) }
        }
    }
    let close = a.on("--close").then(|| a.val("--label").map(String::from).unwrap_or_else(|| format!("{} ending {date}", if period::kind_of(&q.p) == "month" { "Month" } else { "Week" })));
    let u = period::PeriodUpdate { date, rows, future: "cap".into(), late: "move".into(), close, hours: with_hours, issues: true };
    let pv = period::preview(&q.p, &u, FMT)?;
    if !pv.checks.wipes.is_empty() && !a.on("--clear-progress") {
        return Err(usage(format!("{} tasks would lose the progress they have ({}); give --clear-progress to clear it.", pv.checks.wipes.len(), pv.checks.wipes.iter().take(10).map(|f| f.name.as_str()).collect::<Vec<_>>().join(", "))))
    }
    let r = &pv.result;
    let (f0, f1) = (finish_text(r.finish), finish_text(r.new_finish));
    out += &format!("\n{} started, {} finished; finish {f0} → {f1} ({}); {} tasks moved", r.started, r.finished, days(r.days), r.moved.count);
    out += &format!("\nThresholds: {} new issues, {} cleared", pv.issues.new.len(), pv.issues.cleared.len());
    for b in pv.issues.new.iter().take(10) { out += &format!("\n  new {}: {}", b.severity, b.title) }
    if let Some(l) = &u.close { out += &format!("\nPeriod closed: {l}") }
    let mut saved = None;
    if !a.on("--dry-run") {
        ops.push(Op::UpdatePeriod(u.clone()));
        ops.extend(sets);
        x.d.apply(if ops.len() == 1 { ops.remove(0) } else { Op::Batch(ops) }, FMT)?;
        saved = keep(x, a)?;
        out += &saved_line(&saved);
    }
    if a.on("--json") {
        return ok(json!({ "file": x.file, "status_date": date, "previous_status_date": r.prev, "dry_run": a.on("--dry-run"), "finish_before": f0, "finish_after": f1, "finish_days": r.days, "started": r.started, "finished": r.finished, "moved": r.moved.count,
            "issues_new": pv.issues.new.len(), "issues_cleared": pv.issues.cleared.len(), "closed": u.close, "progress": prog, "hours": hours, "saved": saved }).to_string())
    }
    ok(out)
}

/// The severities a --fail-on level counts.
fn level_of(v: &str) -> Result<&'static [&'static str], Fail> {
    Ok(match v.to_lowercase().as_str() { "high" => &["High"], "medium" => &["High", "Medium"], "low" | "any" => &["High", "Medium", "Low"], "none" => &[], _ => return Err(usage(format!("--fail-on is high, medium, low, any or none, not {v}."))) })
}

/// The health checks and the threshold rules: exit 1 when a breach is at or above the level, or the score below the minimum.
fn check(x: &mut Ctx, a: &Args) -> R {
    let lvl = a.val("--fail-on").unwrap_or("high");
    let sev = level_of(lvl)?;
    let min: Option<f64> = a.num("--min-health")?;
    let c = Calc::new(&x.d.p, FMT, x.today);
    if let Some(e) = &c.error { return Err(usage(e.clone())) }
    let checks = crate::check::run(&c, &x.d.p.health.limits);
    let h = crate::check::score(&checks, &x.d.p.health);
    let b = crate::issues::evaluate(&c, &crate::issues::rules(&x.d.p), false).breaches;
    let n = |s: &str| b.iter().filter(|x| x.severity == s).count();
    let counts = json!({ "high": n("High"), "medium": n("Medium"), "low": n("Low") });
    let mut reasons = vec![];
    let hit = b.iter().filter(|x| sev.contains(&x.severity.as_str())).count();
    if hit > 0 { reasons.push(format!("{hit} threshold breaches at or above {}", lvl.to_lowercase())) }
    if let Some(m) = min { if h.score < m { reasons.push(format!("health {} is below {m}", h.score)) } }
    let failed = !reasons.is_empty();
    let code = i32::from(failed);
    if a.on("--json") {
        let cks: Vec<Value> = checks.iter().map(|k| json!({ "key": k.key, "name": k.name, "value": k.value, "limit": k.limit, "pass": k.pass, "count": k.count, "total": k.total })).collect();
        let bs: Vec<Value> = b.iter().map(|x| json!({ "rule": x.rule, "severity": x.severity, "subject": x.subject, "name": x.name, "value": x.value, "limit": x.limit, "unit": x.unit, "title": x.title })).collect();
        let j = json!({ "file": x.file, "status_date": c.progress_date(), "health": { "score": h.score, "grade": h.grade, "assessed": h.assessed }, "checks": cks, "breaches": bs, "counts": counts, "fail_on": lvl.to_lowercase(), "min_health": min, "failed": failed, "reasons": reasons });
        return Ok(Done { code, text: serde_json::to_string_pretty(&j).unwrap_or_default() });
    }
    let fails: Vec<String> = checks.iter().filter(|k| !k.pass && k.total > 0).map(|k| format!("{} ({:.1} against {})", k.name, k.value, k.limit)).collect();
    let mut o = format!("{}: health {} ({}{}), status date {}", x.file, h.score, if h.grade.is_empty() { "-" } else { h.grade }, if h.assessed == "Assessed" { String::new() } else { format!(", {}", h.assessed.to_lowercase()) }, c.progress_date());
    o += &format!("\nChecks: {} of {} pass{}", checks.len() - fails.len(), checks.len(), if fails.is_empty() { String::new() } else { format!("; failing: {}", fails.join("; ")) });
    o += &format!("\nThresholds: {} breaches ({} high, {} medium, {} low)", b.len(), n("High"), n("Medium"), n("Low"));
    for x in b.iter().take(20) { o += &format!("\n  {:<6} {}", x.severity, x.title) }
    if b.len() > 20 { o += &format!("\n  … {} more", b.len() - 20) }
    o += &if failed { format!("\nFAIL: {}", reasons.join("; ")) } else { "\nOK".into() };
    Ok(Done { code, text: o })
}

/// The parts of a plan a format cannot hold, said after a conversion (as an import's notes say what was left out).
pub fn left_out(p: &Project, ext: &str) -> Vec<String> {
    if ext == "dplan" { return vec![] }
    let ui = |k: &str| p.ui.get(k).and_then(|v| v.as_array()).map_or(0, Vec::len);
    let bls = p.tasks.iter().filter(|t| !t.bls.is_empty()).count();
    let table = matches!(ext, "csv" | "xlsx" | "json" | "html" | "ics");
    let mut v: Vec<(usize, &str)> = vec![
        (p.sheets.len(), "sheets"), (ui("dashboards"), "dashboards"), (ui("reports"), "Report Builder reports"), (p.packs.len(), "report packs"), (p.layouts.list.len(), "saved layouts"),
        (p.snapshots.len(), "closed periods"), (p.notes.len(), "period notes"), (p.risks.len(), "risks"), (p.issues.items.len(), "issues"), (p.budget.accounts.len(), "budget accounts"),
        (p.hours.rows.len(), "timesheet lines"), (p.documents.docs.len(), "vendor documents"), (p.procurement.items.len(), "procurement items"), (p.hse.months.len(), "HSE months"), (p.pictures.len(), "pictures"),
        (p.locations.list.len(), "locations"), (p.locations.trains.len(), "takt trains"), (p.model4d.links.len() + p.model4d.rules.len(), "4D links and rules"),
    ];
    if table || ext == "pmxml" || ext == "mpx" || ext == "xer" { v.push((bls, "tasks' baselines")) }
    if table { v.extend([(p.calendars.len(), "calendars"), (p.codes.len(), "activity codes"), (p.fields.len(), "custom fields"), (p.resources.len(), "resources' details (rates, calendars)")]) }
    if ext == "ics" { v.push((p.tasks.iter().map(|t| t.preds.len()).sum(), "links")) }
    v.into_iter().filter(|x| x.0 > 0).map(|(n, w)| format!("{n} {w}")).collect()
}

/// Any format the engine reads to any it writes, by extension, with what the output leaves out.
fn convert(a: &Args, today: NaiveDate) -> R {
    let (Some(inp), Some(out)) = (a.pos.first(), a.pos.get(1)) else { return Err(usage("Give the file to read and the file to write: datum-cli convert IN OUT")) };
    if same_file(Path::new(inp), Path::new(out)) { return Err(usage("Give an output file other than the input.")) }
    let ext = |f: &str| Path::new(f).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !WRITES.contains(&ext(out).as_str()) { return Err(usage(format!("Datum Plan writes .dplan, .xml, .xer, .csv, .xlsx, .json, .html, .ics, .mpx or .pmxml, not \"{out}\" (.mpp files are read only)."))) }
    let (mut d, mut read) = match io::import_project(Path::new(inp), a.val("--project"))? {
        io::Imported::Plan(p, n) => (Doc::new(*p), n),
        io::Imported::Table(t) => {
            // A task list: its columns as their headings suggest (the window's import offers the same guess).
            let name = Path::new(inp).file_stem().map_or("Project".into(), |s| s.to_string_lossy().into_owned());
            let (p, bad) = io::table::to_project(&t, &t.guess, &name, today, FMT)?;
            let cols: Vec<String> = t.headers.iter().zip(&t.guess).filter(|(_, g)| g.is_empty()).map(|(h, _)| h.clone()).collect();
            let mut n = vec![format!("Read {} tasks from the columns: {}.", p.tasks.len(), t.headers.iter().zip(&t.guess).filter(|(_, g)| !g.is_empty()).map(|(h, g)| format!("{h} → {g}")).collect::<Vec<_>>().join(", "))];
            if !cols.is_empty() { n.push(format!("Columns not read: {}.", cols.join(", "))) }
            if bad > 0 { n.push(format!("{bad} cells could not be used.")) }
            (Doc::new(p), n)
        }
    };
    if ext(inp) == "dplan" { read.clear() }
    let o = Path::new(out);
    let mut lost = left_out(&d.p, &ext(out));
    if ext(out) == "xer" { lost.extend(io::export_xer(&d.p, o, today, io::xer::DEFAULT_VERSION)?.into_iter().filter(|n| !n.starts_with("Written") && !n.starts_with("Also"))) } else {
        write(&mut d, o, today)?;
        lost.extend(io::export_notes(&d.p, o));
    }
    if a.on("--json") { return ok(serde_json::to_string_pretty(&json!({ "in": inp, "out": out, "read": read, "left_out": lost })).unwrap_or_default()) }
    let mut t = format!("Converted {inp} → {out}");
    for n in &read { t += &format!("\n  {n}") }
    if !lost.is_empty() { t += &format!("\nLeft out ({} cannot hold them): {}", ext(out).to_uppercase(), lost.join("; ")) }
    ok(t)
}

/// The plans a quality benchmark compares: each file named (a master brings its subplans), each plan of a folder.
fn quality(a: &Args, today: NaiveDate) -> R {
    if a.pos.is_empty() { return Err(usage("Give the plans or a folder: datum-cli quality FILES|DIR")) }
    let plans = quality_plans(&a.pos, a.val("--project"), today)?;
    let b = crate::quality::bench(&plans, today);
    if let Some(o) = a.val("--md") { std::fs::write(o, format!("# Quality benchmark\n\n{} plans, {today}\n\n{}\n", b.plans.len(), crate::quality::text(&b, true))).map_err(|e| usage(format!("{o}: {e}")))? }
    if a.on("--json") { return ok(serde_json::to_string_pretty(&b).unwrap_or_default()) }
    ok(crate::quality::text(&b, false))
}

/// The plans of a quality benchmark: (name, file, the plan or why it was not read), each file once.
pub fn quality_plans(pos: &[String], project: Option<&str>, today: NaiveDate) -> Result<Vec<crate::quality::Input>, Fail> {
    let mut files: Vec<PathBuf> = vec![];
    for x in pos {
        let p = Path::new(x);
        if p.is_dir() {
            let mut v: Vec<PathBuf> = std::fs::read_dir(p).map_err(|e| usage(format!("{x}: {e}")))?.flatten().map(|e| e.path())
                .filter(|f| f.is_file() && f.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_lowercase().as_str(), "dplan" | "xml" | "xer" | "pmxml" | "mpx" | "mpp"))).collect();
            v.sort();
            files.extend(v);
        } else { files.push(p.into()) }
    }
    let mut plans: Vec<crate::quality::Input> = vec![];
    let mut seen: Vec<String> = vec![];
    for f in files {
        let name = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let key = crate::links::key(&f.display().to_string());
        if seen.contains(&key) { continue }
        seen.push(key);
        match open(&f.display().to_string(), project, today, Path::new("")) {
            Ok(x) => {
                let subs = x.d.p.subplans.clone();
                plans.push((name, f.display().to_string(), Ok(x.d.p)));
                // A master: its subplans, from beside it.
                for sp in subs {
                    let g = f.parent().unwrap_or(Path::new("")).join(crate::links::file_name(&sp.file));
                    let key = crate::links::key(&g.display().to_string());
                    if seen.contains(&key) { continue }
                    seen.push(key);
                    let r = open(&g.display().to_string(), None, today, Path::new("")).map(|x| x.d.p).map_err(|e| e.msg);
                    plans.push((if sp.name.is_empty() { crate::links::file_name(&sp.file).to_string() } else { sp.name.clone() }, g.display().to_string(), r));
                }
            }
            Err(e) => plans.push((name, f.display().to_string(), Err(e.msg))),
        }
    }
    Ok(plans)
}

/// The reference corpus: every case against its hand-worked values.
fn verify(a: &Args, words: &[String], today: NaiveDate) -> R {
    let dir = PathBuf::from(a.pos.first().map_or("crates/core/tests/corpus", String::as_str));
    let r = crate::verify::run(&dir, a.val("--suite"))?;
    if let Some(o) = a.val("--md") {
        let env = format!("{} {}, {} threads", std::env::consts::OS, std::env::consts::ARCH, std::thread::available_parallelism().map_or(1, |n| n.get()));
        std::fs::write(o, crate::verify::markdown(&r, today, &env, &format!("datum-cli {}", words.join(" ")))).map_err(|e| usage(format!("{o}: {e}")))?;
    }
    let code = r.code();
    if a.on("--json") { return Ok(Done { code, text: serde_json::to_string_pretty(&r).unwrap_or_default() }) }
    Ok(Done { code, text: crate::verify::text(&r) })
}

fn compare(a: &Args, today: NaiveDate) -> R {
    let (Some(fa), Some(fb)) = (a.pos.first(), a.pos.get(1)) else { return Err(usage("Give two plans: datum-cli compare A B")) };
    let (x, y) = (open(fa, a.val("--project"), today, Path::new(""))?, open(fb, a.val("--project"), today, Path::new(""))?);
    let (ca, cb) = (Calc::new(&x.d.p, FMT, today), Calc::new(&y.d.p, FMT, today));
    if let Some(e) = ca.error.as_ref().or(cb.error.as_ref()) { return Err(usage(e.clone())) }
    let r = crate::record::record(crate::record::Was::Plan(&ca), &cb);
    if a.on("--json") {
        return ok(serde_json::to_string_pretty(&json!({ "finish": r.finish, "finish_var": r.finish_var, "days": r.days, "tasks": r.tasks, "moved": r.moved, "added": r.added, "deleted": r.deleted, "entered": r.entered, "left": r.left, "counts": r.counts, "items": r.items })).unwrap_or_default())
    }
    let mut o = format!("{fa} → {fb}\nFinish: {} → {} ({}); {} tasks changed, {} moved, {} added, {} deleted; {} joined and {} left the critical path", r.finish[0], r.finish[1], r.finish_var, r.tasks, r.moved, r.added, r.deleted, r.entered, r.left);
    for e in r.items.iter().take(40) { o += &format!("\n  {:<14} {:<8} {:<30} {} → {}{}", e.kind, e.id, e.name.chars().take(30).collect::<String>(), e.was, e.now, if e.days == 0 { String::new() } else { format!(" ({})", days(e.days)) }) }
    if r.items.len() > 40 { o += &format!("\n  … {} more", r.items.len() - 40) }
    ok(o)
}

fn report(a: &Args) -> R {
    let path = a.pos.first().ok_or("Give the file.")?;
    let notes = match io::import_project(Path::new(path), a.val("--project"))? { io::Imported::Plan(_, n) => n, io::Imported::Table(_) => return Err(usage("Spreadsheets need their columns mapped: import them in the app.")) };
    let differ = notes.iter().any(|n| n.contains(" tasks get different dates"));
    let out = serde_json::to_string_pretty(&json!({ "file": path, "projects": io::xer_projects(Path::new(path))?, "notes": notes, "dates_match": !differ })).unwrap_or_default();
    if differ && a.on("--strict") { return Ok(Done { code: 1, text: format!("dates differ from the file (--strict)\n{out}") }) }
    ok(out)
}

/// A saved report template: a .dpack file, or one of that name in the user's template folder (where Datum Plan keeps them).
fn saved_template(t: &str) -> Option<PathBuf> {
    let p = Path::new(t);
    if p.is_file() { return Some(p.into()) }
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let data = if cfg!(windows) { env("APPDATA") } else if cfg!(target_os = "macos") { env("HOME").map(|h| h.join("Library/Application Support")) } else { env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share"))) }?;
    let f = data.join("com.edgarmendonca.datumplan/templates").join(crate::pack::tpl::file_name(t));
    f.is_file().then_some(f)
}

fn pack(x: &mut Ctx, a: &Args) -> R {
    let p = &x.d.p;
    let out = x.path(a.pos.get(1).ok_or("Give the file to write: a presentation (.pptx) or a document (.docx).")?);
    let mut k = match (a.val("--pack"), a.val("--template")) {
        (Some(n), _) => p.packs.iter().find(|k| k.name.eq_ignore_ascii_case(n)).cloned().ok_or_else(|| usage(format!("The plan has no report pack called {n}.")))?,
        (None, t) => {
            let t = t.unwrap_or("monthly");
            match crate::pack::templates().into_iter().find(|x| x.key == t) {
                Some(tp) => crate::pack::from_template(t, tp.name),
                None => {
                    let f = saved_template(&x.path(t).display().to_string()).or_else(|| saved_template(t)).ok_or_else(|| usage(format!("{t} is not a template: monthly, weekly, executive, milestones, lookahead, risk, revision, procurement, a .dpack file or the name of a template you saved.")))?;
                    let s = crate::pack::tpl::read(std::fs::File::open(&f).map_err(|e| e.to_string())?, true)?;
                    crate::pack::tpl::pack_of(&s, &s.name)
                }
            }
        }
    };
    if let Some(l) = a.val("--look") { k.look = l.into() }
    if let Some(n) = a.num::<u32>("--period")? {
        if n == 0 || n as usize > p.snapshots.len() { return Err(usage(format!("--period is a closed period from 1 to {}.", p.snapshots.len()))) }
        k.period = Some(n);
        if a.on("--original") { for it in k.items.iter_mut().filter(|x| x.kind == "figures") { it.show = "original".into() } }
    }
    if let Some(cs) = a.val("--charts") { if !matches!(cs, "company" | "pack") { return Err(usage("--charts is company or pack.")) } k.charts = cs.into() }
    if let Some(f) = a.val("--style") {
        let kind = crate::pack::style::kind_of(f).ok_or("A company style is a presentation (.pptx, .potx) or a document (.docx, .dotx).")?;
        let b = std::fs::read(x.path(f)).map_err(|e| usage(format!("Could not read {f}: {e}")))?;
        crate::pack::style::inspect(kind, f, &b)?;
        k.styles.retain(|s| s.kind != kind);
        k.styles.push(crate::pack::StyleFile { kind: kind.into(), file: f.into(), data: io::sheetbook::base64(&b) });
    }
    let deck = crate::pack::build(&Calc::new(p, FMT, x.today), &k);
    let docx = out.extension().is_some_and(|e| e.eq_ignore_ascii_case("docx"));
    if docx { io::docx::save(&out, &deck)? } else { io::pptx::save(&out, &deck)? }
    ok(format!("Saved {}: {} {}{}", out.display(), deck.slides.len(), if docx { "parts" } else { "slides" }, deck.notes.iter().map(|n| format!("\n{n}")).collect::<String>()))
}

// ---------- run scripts ----------

/// The files a pattern names: a path, or a file name with * and ? in it (in one folder), sorted.
pub fn glob(base: &Path, pat: &str) -> Result<Vec<PathBuf>, String> {
    let p = if Path::new(pat).is_absolute() { PathBuf::from(pat) } else { base.join(pat) };
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !name.contains(['*', '?']) { return if p.is_file() { Ok(vec![p]) } else { Err(format!("{pat}: no such file.")) } }
    let dir = p.parent().map(PathBuf::from).unwrap_or_default();
    let dir = if dir.as_os_str().is_empty() { PathBuf::from(".") } else { dir };
    fn wild(p: &[char], s: &[char]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some('*'), _) => wild(&p[1..], s) || (!s.is_empty() && wild(p, &s[1..])),
            (Some('?'), Some(_)) => wild(&p[1..], &s[1..]),
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b) && wild(&p[1..], &s[1..]),
            _ => false,
        }
    }
    let pc: Vec<char> = name.chars().collect();
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()).filter(|f| f.is_file() && f.file_name().is_some_and(|n| wild(&pc, &n.to_string_lossy().chars().collect::<Vec<_>>()))).collect();
    v.sort();
    if v.is_empty() { return Err(format!("{pat}: no files match.")) }
    Ok(v)
}

/// A step's options (an object of option names without "--", a value, true for a switch, a list to repeat) as words.
fn step_words(v: &Value) -> Result<Vec<String>, String> {
    let mut w = vec![];
    match v {
        Value::Null => {}
        Value::Object(m) => for (k, x) in m {
            let f = format!("--{}", k.trim_start_matches('-').replace('_', "-"));
            match x {
                Value::Bool(true) => w.push(f),
                Value::Bool(false) | Value::Null => {}
                Value::Array(a) => for y in a { w.push(f.clone()); w.push(if let Value::String(s) = y { s.clone() } else { y.to_string() }) },
                Value::String(s) => { w.push(f); w.push(s.clone()) }
                y => { w.push(f); w.push(y.to_string()) }
            }
        },
        Value::String(s) => w.push(s.clone()),
        Value::Array(a) => for y in a { w.push(if let Value::String(s) = y { s.clone() } else { y.to_string() }) },
        y => return Err(format!("A step's options are an object, not {y}.")),
    }
    Ok(w)
}

/// {name} (the plan file's name without its extension) and {dir} (its folder) in an output path.
fn named(t: &str, file: &str) -> String {
    let p = Path::new(file);
    t.replace("{name}", &p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()).replace("{dir}", &p.parent().map(|s| s.display().to_string()).unwrap_or_default())
}

/// One step on an open plan: save (in place, or to a file), export, apply operations, or any command that works on a plan.
fn step(x: &mut Ctx, name: &str, v: &Value) -> R {
    match name {
        "save" => {
            let out = match v { Value::String(s) => x.path(&named(s, &x.file)), Value::Bool(true) | Value::Null => PathBuf::from(&x.file), _ => return Err(usage("save is true (the plan's own file) or a file name.")) };
            write(&mut x.d, &out, x.today)?;
            ok(format!("saved {}", out.display()))
        }
        "export" => {
            let out = x.path(&named(v.as_str().ok_or("export names the file to write.")?, &x.file));
            if same_file(&out, Path::new(&x.file)) { return Err(usage("export writes another file; a save step writes the plan's own.")) }
            write(&mut x.d, &out, x.today)?;
            ok(format!("wrote {}", out.display()))
        }
        "apply" => {
            let list: Vec<Value> = match v { Value::Array(a) => a.clone(), o => vec![o.clone()] };
            for (k, o) in list.into_iter().enumerate() {
                let op: Op = serde_json::from_value(o).map_err(|e| usage(format!("operation {}: {e}", k + 1)))?;
                if crate::protect::confirms(&op) { return Err(usage(crate::protect::REFUSED)) }
                x.d.apply(op, FMT).map_err(|e| usage(format!("operation {}: {e}", k + 1)))?;
            }
            ok("applied")
        }
        n => {
            let c = COMMANDS.iter().find(|c| c.name == n && c.plan).ok_or_else(|| usage(format!("{n} is not a step: open, save, export, apply, or a command on a plan ({}).", COMMANDS.iter().filter(|c| c.plan).map(|c| c.name).collect::<Vec<_>>().join(", "))))?;
            let mut w: Vec<String> = vec![x.file.clone()];
            // A command's second word (an output file) may be given as "out".
            let mut v = v.clone();
            if let Some(o) = v.as_object_mut().and_then(|m| m.remove("out")) { w.push(named(o.as_str().unwrap_or_default(), &x.file)) }
            for s in step_words(&v)? { w.push(if s.contains('{') { named(&s, &x.file) } else { s }) }
            let a = parse(c, &w)?;
            on_plan(c, x, &a)
        }
    }
}

/// A batch script: `{"plans": ["plans/*.dplan"], "keep_going": false, "steps": [{"update": {"status_date": "2026-12-11", "progress": "progress.csv", "close": true}}, {"check": {"fail_on": "high"}}, {"pack": {"out": "out/{name}.pptx", "template": "weekly"}}, {"save": true}]}`.
/// Paths are taken from the script's folder. A step `{"open": "file"}` starts on another plan. The
/// first step that fails stops the run, unless `keep_going` (then the next plan goes on).
fn run_script(a: &Args, today: NaiveDate) -> R {
    let f = a.pos.first().ok_or("Give the script: datum-cli run SCRIPT.json")?;
    let text = std::fs::read_to_string(f).map_err(|e| usage(format!("Could not read {f}: {e}")))?;
    let s: Value = serde_json::from_str(&text).map_err(|e| usage(format!("{f} is not a run script ({e}).")))?;
    let base = Path::new(f).parent().map(PathBuf::from).unwrap_or_default();
    let keep_going = s["keep_going"].as_bool().unwrap_or(false);
    let steps = s["steps"].as_array().cloned().ok_or("A run script lists its steps: {\"plans\": [...], \"steps\": [...]}.")?;
    if let Some(k) = s.as_object().and_then(|m| m.keys().find(|k| !matches!(k.as_str(), "plans" | "steps" | "keep_going"))) { return Err(usage(format!("{f}: unknown key {k} (plans, steps, keep_going)."))) }
    let pats: Vec<String> = match &s["plans"] { Value::String(p) => vec![p.clone()], Value::Array(v) => v.iter().filter_map(|x| x.as_str().map(String::from)).collect(), _ => vec![] };
    let mut files: Vec<Option<PathBuf>> = vec![];
    for p in &pats { files.extend(glob(&base, p)?.into_iter().map(Some)) }
    if files.is_empty() { files.push(None) }
    let (mut log, mut out, mut worst) = (String::new(), vec![], 0);
    'files: for file in files {
        let mut x: Option<Ctx> = None;
        let mut rec = vec![];
        let name = file.as_ref().map_or_else(|| f.clone(), |p| p.display().to_string());
        let mut code = 0;
        let fail = |what: String, c: i32, rec: &mut Vec<Value>, t: String| { rec.push(json!({ "step": what, "code": c, "text": t })); };
        if let Some(p) = &file {
            match open(&p.display().to_string(), None, today, Path::new("")) { Ok(mut c) => { c.script = true; c.base = base.clone(); x = Some(c) } Err(e) => { fail("open".into(), e.code, &mut rec, e.msg.clone()); code = e.code } }
        }
        if code == 0 {
            for st in &steps {
                let Some((k, v)) = st.as_object().and_then(|m| (m.len() == 1).then(|| m.iter().next()).flatten()) else { fail("?".into(), 2, &mut rec, format!("A step is one command and its options, not {st}.")); code = 2; break };
                let r = if k == "open" {
                    match v.as_str().map(|p| open(&named(p, &name), None, today, &base)) { Some(Ok(mut c)) => { c.script = true; c.base = base.clone(); let t = format!("opened {}", c.file); x = Some(c); Ok(Done { code: 0, text: t }) } Some(Err(e)) => Err(e), None => Err(usage("open names a plan file.")) }
                } else {
                    match x.as_mut() { Some(c) => step(c, k, v), None => Err(usage("No plan is open: give plans, or a first open step.")) }
                };
                let (c, t) = match r { Ok(d) => (d.code, d.text), Err(e) => (e.code, e.msg) };
                rec.push(json!({ "step": k, "code": c, "text": t }));
                if c != 0 { code = c; break }
            }
        }
        worst = worst.max(code);
        if !a.on("--json") {
            log += &format!("{name}: {}\n", if code == 0 { "ok" } else if code == 1 { "check failed" } else { "error" });
            for r in &rec { log += &format!("  {} {}: {}\n", if r["code"] == 0 { "✓" } else { "✗" }, r["step"].as_str().unwrap_or(""), r["text"].as_str().unwrap_or("").lines().next().unwrap_or("")) }
        }
        out.push(json!({ "file": name, "code": code, "steps": rec }));
        if code != 0 && !keep_going { break 'files }
    }
    if a.on("--json") { return Ok(Done { code: worst, text: serde_json::to_string_pretty(&json!({ "files": out, "code": worst })).unwrap_or_default() }) }
    Ok(Done { code: worst, text: log.trim_end().to_string() })
}

// ---------- the plan's facts ----------

pub fn new_plan(name: &str, start: &str, template: Option<&str>) -> Result<Project, String> {
    let start = NaiveDate::parse_from_str(start, FMT).map_err(|_| "The start date is like 2026-11-02.")?;
    let mut p = match template {
        Some(id) => templates::build(templates::TEMPLATES.iter().find(|t| t.id == id).ok_or(format!("No template {id}; see `datum-cli templates`."))?, start),
        None => Project::new(name, start),
    };
    p.name = name.into();
    Ok(p)
}

fn info(p: &Project, today: NaiveDate) -> Result<Value, String> {
    let c = Calc::new(p, FMT, today);
    if let Some(e) = &c.error { return Err(e.clone()) }
    let s = c.summary();
    let crit: Vec<String> = (0..p.tasks.len()).filter(|&i| !c.s.summary[i] && !c.s.off[i] && c.s.critical(p, i)).map(|i| p.tasks[i].name.clone()).take(30).collect();
    Ok(json!({ "name": s.name, "start": s.start, "finish": s.finish, "duration": s.dur, "status_date": s.status, "tasks": s.tasks, "done": s.done, "late": s.late,
        "complete_pct": (s.pct * 10.0).round() / 10.0, "work": s.work, "cost": s.cost, "spi": s.spi, "cpi": s.cpi, "critical_tasks": crit, "error": s.error,
        "figures": figures_json(&crate::figures::of(&c)) }))
}

/// The headline figures as JSON: key → {value, text} (the same as every other output; figures.rs).
fn figures_json(f: &crate::figures::Figures) -> Value { Value::Object(f.figs.iter().map(|x| (x.key.clone(), json!({ "value": x.value, "text": x.text }))).collect()) }

fn table(p: &Project, csv: bool, today: NaiveDate) -> Result<String, String> {
    let c = Calc::new(p, FMT, today);
    if let Some(e) = &c.error { return Err(e.clone()) }
    let r: Vec<Value> = (0..p.tasks.len()).map(|i| json!({ "uid": p.tasks[i].uid, "id": i + 1, "code": p.tasks[i].code, "name": p.tasks[i].name, "level": p.tasks[i].level, "summary": c.s.summary[i],
        "dur": c.text(i, "dur"), "start": c.text(i, "start"), "finish": c.text(i, "finish"), "preds": c.text(i, "preds"), "res": c.text(i, "res"), "pct": c.pct[i],
        "total_float": c.text(i, "tf"), "critical": c.s.critical(p, i) })).collect();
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
    let d = |t: i64| crate::cal::date_of((t - 1).max(0)).format(FMT).to_string();
    Ok(json!({ "runs": r.runs, "planned_finish": d(r.planned), "chance_of_planned": (r.planned_chance * 100.0).round(), "p50": d(r.p50), "p80": d(r.p80), "p90": d(r.p90),
        "cost_p50": r.cost_p50, "cost_p80": r.cost_p80, "drivers": r.drivers.iter().map(|x| json!({"task": x.name, "correlation": (x.value * 100.0).round() / 100.0})).collect::<Vec<_>>(), "notes": r.notes }))
}

/// The whole command line of a program: prints what a command gives (errors to stderr; nothing but
/// errors with --quiet) and returns the exit code. `mcp` serves on stdin and stdout.
pub fn main(words: Vec<String>) -> i32 {
    let today = chrono::Local::now().date_naive();
    if words.first().map(String::as_str) == Some("mcp") && !words.iter().any(|w| w == "--help") {
        crate::mcpfile::serve(std::io::stdin().lock(), std::io::stdout().lock(), words.get(1).map(String::as_str), today);
        return 0;
    }
    let quiet = words.iter().any(|w| w == "--quiet");
    match run(&words, today) {
        Ok(d) => { if !quiet && !d.text.is_empty() { println!("{}", d.text) } d.code }
        Err(e) => { eprintln!("datum-cli: {}", e.msg); e.code }
    }
}

#[cfg(test)]
#[path = "cli_cases.rs"]
mod cases;
