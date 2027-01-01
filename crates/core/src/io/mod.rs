//! File exchange: project XML, XER and PMXML, workbook (.xlsx), CSV, MPX, JSON, HTML and iCalendar;
//! .mpp files are read (never written).
pub mod book;
pub mod cfb;
pub mod mpp;
pub mod scurve_book;
pub mod mh_book;
pub mod hse_book;
pub mod sheetbook;
pub mod formats;
pub mod mspdi;
pub mod mpx;
pub mod pmxml;
pub mod pptx;
pub mod docx;
pub mod dplot;
pub mod table;
pub mod xer;
pub(crate) mod xml;
pub mod ooxml;

use crate::{fields::Calc, load, model::{ImportReport, MatchFix, Project}, sched};
use chrono::NaiveDate;
use std::path::Path;

pub enum Imported {
    /// A plan and the import report: what was changed or left out, and how its dates compare.
    Plan(Box<Project>, Vec<String>),
    /// A spreadsheet that needs its columns mapped first.
    Table(table::Table),
}

/// Tasks held by links to other plans, through their own links or a summary's above them.
pub(crate) fn ext_held(p: &Project) -> Vec<bool> {
    let mut stack: Vec<(u8, bool)> = vec![];
    p.tasks.iter().map(|t| {
        stack.retain(|x| x.0 < t.level);
        let h = !t.ext.is_empty() || stack.last().is_some_and(|x| x.1);
        stack.push((t.level, h));
        h
    }).collect()
}

/// The duration, constraint type and date a task is written with. A file cannot hold links to
/// other plans, so a task they hold (`ext`, from [`ext_held`]) keeps its scheduled start as
/// Start No Earlier Than (a milestone at the end of a day: Finish No Earlier Than), and a task that
/// mirrors one in another plan keeps its scheduled length.
pub(crate) fn held(p: &Project, s: &sched::Sched, i: usize, ext: bool) -> (i64, crate::model::Constraint, Option<NaiveDate>) {
    use crate::model::Constraint::{ASAP, FNET, SNET};
    let (t, c) = (&p.tasks[i], &s.cals[s.ci[i]]);
    let dur = if s.mirror[i] { c.between(s.es[i], s.ef[i]) } else { t.dur };
    match t.constraint {
        ASAP | SNET if ext && t.act_start.is_none() && !s.summary[i] => (dur, if dur == 0 && c.next_start(s.es[i]) != s.es[i] { FNET } else { SNET }, Some(crate::cal::date_of(s.es[i]))),
        k => (dur, k, t.cdate),
    }
}

/// A link's lag in working minutes, for formats without percent or elapsed lags (XER, PMXML): a
/// percent lag is that share of the predecessor's duration `pdur`; an elapsed lag the same share of
/// the project calendar's working week (7 elapsed days are 5 working days on a five-day week).
pub(crate) fn work_lag(p: &Project, l: &crate::model::Link, pdur: i64) -> i64 {
    if l.pct { return pdur * l.lag / 100 }
    if !l.elapsed { return l.lag }
    let week: i64 = p.calendars.iter().find(|c| c.name == p.calendar).map_or(2400, |c| c.week.iter().flatten().map(|&(a, b)| b.saturating_sub(a) as i64).sum::<i64>()).max(1);
    (l.lag as i128 * week as i128 / (7 * 1440)) as i64
}

/// Writes an XER for the given version (see `xer::VERSIONS`) and says what went in and what could not.
pub fn export_xer(p: &Project, path: &Path, today: NaiveDate, version: &str) -> Result<Vec<String>, String> {
    let s = sched::schedule(p)?;
    let (text, mut report) = xer::write_report(p, &s, today, version);
    crate::doc::write_atomic(path, text.as_bytes())?;
    report.extend(keep_note(p, "xer"));
    report.extend(saved_back(p, "xer"));
    Ok(report)
}

/// What a format cannot hold of the plan, said after an export.
pub fn export_notes(p: &Project, path: &Path) -> Vec<String> {
    let n = p.tasks.iter().flat_map(|t| &t.preds).filter(|l| l.elapsed && l.lag != 0).count();
    let mut v = match ext(path).as_str() {
        "xer" | "pmxml" if n > 0 => vec![format!("{n} elapsed lags were written as working time of the same share of a week (7 elapsed days are 5 working days on a five-day week): the format has no elapsed lags.")],
        _ => vec![],
    };
    v.extend(keep_note(p, &ext(path)));
    v.extend(saved_back(p, &ext(path)));
    let n = p.locations.list.len();
    if n > 0 && ext(path) != "dplan" { v.push(format!("The location breakdown ({n} locations) and the takt trains are kept in the Datum Plan file only: the format has no place for them (a Location column can be exported in a table).")) } // i18n
    if !p.model4d.is_empty() && ext(path) != "dplan" { v.push("The 4D link (the plant model's objects, the links and the rules) is kept in the Datum Plan file only; Schedule › 4D Link › Export 4D File writes the file Datum Layout reads.".into()) } // i18n
    v
}

/// The format a file extension is exported as, as the parts kept of an imported file name it.
pub fn carry_fmt(ext: &str) -> &str { match ext { "csv" | "xlsx" | "ods" => "table", e => e } }

/// After an export to the format the plan came from: what was written back of that file.
fn saved_back(p: &Project, ext: &str) -> Option<String> {
    let n = p.carry.count();
    (n > 0 && p.carry.fmt == carry_fmt(ext)).then(|| format!("Written back with what {} held that Datum Plan does not use ({n} parts).", p.carry.file)) // i18n
}

/// How many tasks get other dates when unfinished work is kept on its planned dates (or moved after the
/// status date) as `started` and `unstarted` say, instead of as the plan says.
pub fn keep_impact(p: &Project, started: bool, unstarted: bool) -> usize {
    let mut q = p.clone();
    (q.opts.keep_started, q.opts.keep_unstarted) = (started, unstarted);
    match (sched::schedule(p), sched::schedule(&q)) {
        (Ok(a), Ok(b)) => (0..p.tasks.len()).filter(|&i| !a.summary[i] && (a.es[i], a.ef[i]) != (b.es[i], b.ef[i])).count(),
        _ => 0,
    }
}

/// When the program reading the format schedules unfinished work at the status date otherwise than
/// the plan's Keep Dates: what changes there. XER readers move it after the data date; Project XML
/// readers keep it where planned (and Datum Plan reads its own setting back from the file).
fn keep_note(p: &Project, ext: &str) -> Option<String> {
    p.status?;
    let (s, u, who) = match ext { "xer" => (false, false, "The program that reads XER moves unfinished work after the data date"), "xml" => (true, true, "The program that reads Project XML keeps unfinished work on its planned dates"), _ => return None };
    let n = keep_impact(p, s, u);
    (n > 0 && (p.opts.keep_started, p.opts.keep_unstarted) != (s, u)).then(|| format!("Keep Dates: {who}, unlike this plan: {n} tasks will show other dates there{}.",
        if ext == "xer" { "; Datum Plan opens the file the same way (Keep Dates off)" } else { "; Datum Plan opens the file with this plan's setting" })) // i18n
}

fn ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

pub fn import(path: &Path) -> Result<Imported, String> { import_project(path, None) }

/// The projects of an XER file (empty for other files), to choose one before importing.
pub fn xer_projects(path: &Path) -> Result<Vec<xer::XerProject>, String> {
    if ext(path) != "xer" { return Ok(vec![]) }
    Ok(xer::projects(&crate::doc::read_limited(path)?))
}

/// `import`, choosing the project of an XER file that holds several (`project`: its ID or short name).
pub fn import_project(path: &Path, project: Option<&str>) -> Result<Imported, String> {
    let read = || crate::doc::read_limited(path);
    let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    match ext(path).as_str() {
        "xml" | "xer" | "pmxml" | "mpx" => {
            let text = read()?;
            // A PMXML file may be named .xml.
            let kind = match ext(path).as_str() { "xml" if pmxml::is_pmxml(&text) => "pmxml".to_string(), e => e.to_string() };
            let xml = kind == "xml";
            let (p, notes) = match kind.as_str() { "xml" => mspdi::read_notes(&text)?, "xer" => xer::read_project(&text, project)?, "pmxml" => pmxml::read(&text, &file)?, _ => mpx::read(&text, &file)? };
            let want = if xml || kind == "xer" { stated_dates(&text, xml) } else { Default::default() };
            Ok(imported(p, notes, &want, &kind, &file))
        }
        "mpp" => {
            let len = std::fs::metadata(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?.len();
            if len > crate::doc::MAX_FILE { return Err(format!("{} is too large to import.", path.display())) }
            let bytes = std::fs::read(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
            let (p, notes, want) = mpp::read(&bytes, &file)?;
            Ok(imported(p, notes, &want, "mpp", &file))
        }
        "json" | "dplan" => Project::from_json(&read()?).map(|p| Imported::Plan(Box::new(p), vec![])),
        "csv" | "txt" | "xlsx" | "xlsm" | "xls" | "ods" => {
            let len = std::fs::metadata(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?.len();
            if len > crate::doc::MAX_FILE { return Err(format!("{} is too large to import.", path.display())) }
            table::read(path).map(Imported::Table)
        }
        e => Err(format!("Datum Plan cannot import .{e} files. Use XML, XER, PMXML, MPX, MPP, XLSX, CSV or JSON.")),
    }
}

/// A plan read from an exchange file, with its report: what was read, then what changed on the
/// way in, then how the dates compare with the file's (`want`); marked as imported from `kind`.
fn imported(mut p: Project, notes: Vec<String>, want: &std::collections::HashMap<u32, (String, String)>, kind: &str, file: &str) -> Imported {
    let links: usize = p.tasks.iter().map(|t| t.preds.len()).sum();
    let sums = (0..p.tasks.len()).filter(|&i| p.is_summary(i)).count();
    let mut all = vec![format!("Read {} tasks ({} summaries), {links} links, {} resources and {} calendars.", p.tasks.len(), sums, p.resources.len(), p.calendars.len())];
    let dd = date_diffs(&p, want);
    all.extend(notes);
    all.extend(compare_dates(dd.as_ref()));
    let n = p.carry.count();
    if n > 0 { all.push(format!("Kept what the file holds that Datum Plan does not use ({n} parts): exporting to the same format writes it back.")) } // i18n
    keep_report(&mut p, file, &all, dd.as_ref(), want);
    let id = p.carry.id.clone();
    crate::carry::start(&mut p, kind, file, &id);
    Imported::Plan(Box::new(p), all)
}

/// Task uid → (start, finish) as a Project XML or XER file states them, "YYYY-MM-DD HH:MM".
pub(crate) fn stated_dates(text: &str, is_xml: bool) -> std::collections::HashMap<u32, (String, String)> {
    let cut = |s: &str| s.replace('T', " ").chars().take(16).collect::<String>();
    if is_xml {
        let Ok(root) = xml::parse(text) else { return Default::default() };
        return root.get("Tasks").into_iter().flat_map(|t| t.all("Task"))
            .filter(|t| t.val("OutlineLevel") != "0" && t.val("Start").len() >= 16)
            .filter_map(|t| Some((t.val("UID").parse().ok()?, (cut(t.val("Start")), cut(t.val("Finish"))))))
            .collect();
    }
    let (mut fields, mut table, mut out) = (vec![], "", std::collections::HashMap::new());
    for line in text.lines() {
        let v: Vec<&str> = line.split('\t').collect();
        match v[0] {
            "%T" => table = v.get(1).copied().unwrap_or(""),
            "%F" => fields = v[1..].to_vec(),
            "%R" if table == "TASK" => {
                let f = |k: &str| fields.iter().position(|x| *x == k).and_then(|i| v.get(i + 1)).map_or(String::new(), |s| cut(s));
                if let (Ok(uid), true) = (f("task_id").parse(), f("early_start_date").len() >= 16) { out.insert(uid, (f("early_start_date"), f("early_end_date"))); }
            }
            _ => {}
        }
    }
    out
}

/// Datum Plan's start and finish against the file's: tasks with dates in the file and those that differ
/// ("name": file … , Datum Plan …); None when the plan does not schedule.
fn date_diffs(p: &Project, want: &std::collections::HashMap<u32, (String, String)>) -> Option<(usize, Vec<String>)> {
    let s = sched::schedule(p).ok()?;
    let fmt = |t: i64| crate::cal::date_of(t).format("%Y-%m-%d").to_string() + &format!(" {:02}:{:02}", t.rem_euclid(1440) / 60, t.rem_euclid(60));
    let (mut n, mut diff) = (0, vec![]);
    for (i, t) in p.tasks.iter().enumerate() {
        let Some((ws, wf)) = want.get(&t.uid) else { continue };
        n += 1;
        let (gs, gf) = (fmt(s.es[i]), fmt(s.ef[i]));
        if (&gs, &gf) != (ws, wf) { diff.push(format!("\"{}\": file {ws} → {wf}, Datum Plan {gs} → {gf}", t.name)) }
    }
    Some((n, diff))
}

/// Datum Plan's start and finish against the file's, as notes for the import report.
fn compare_dates(d: Option<&(usize, Vec<String>)>) -> Vec<String> {
    let Some((n, diff)) = d else { return vec!["The plan does not schedule yet (see the message in the window).".into()] };
    match (*n, diff.len()) {
        (0, _) => vec![],
        (n, 0) => vec![format!("All {n} tasks get the same start and finish as in the file.")],
        (n, d) => {
            let mut v = vec![format!("{d} of {n} tasks get different dates in Datum Plan than in the file. Calendars, progress or scheduling options that work differently are the usual reasons. The first ones:")];
            v.extend(diff.iter().take(5).map(|x| format!("  {x}")));
            v
        }
    }
}

/// When some tasks do not get the file's dates: the Keep Dates and out-of-sequence settings (of the
/// eight) under which the most do, if that is more than now.
pub fn match_fix(p: &Project, want: &std::collections::HashMap<u32, (String, String)>, matched: usize) -> Option<MatchFix> {
    let mut best: Option<MatchFix> = None;
    for k in 0..8 {
        let (ks, ku, r) = (k & 1 == 1, k & 2 == 2, k & 4 == 0);
        if (ks, ku, r) == (p.opts.keep_started, p.opts.keep_unstarted, p.opts.retained) { continue }
        let mut q = p.clone();
        (q.opts.keep_started, q.opts.keep_unstarted, q.opts.retained) = (ks, ku, r);
        let Some((n, diff)) = date_diffs(&q, want) else { continue };
        let m = n - diff.len();
        if m > best.as_ref().map_or(matched, |b| b.matched) { best = Some(MatchFix { keep_started: ks, keep_unstarted: ku, retained: r, matched: m }) }
    }
    best
}

/// The import report kept in the plan: the notes (Keep Dates on a row of its own), and how the dates
/// compare with the file's, with a better setting when one exists.
fn keep_report(p: &mut Project, file: &str, notes: &[String], dd: Option<&(usize, Vec<String>)>, want: &std::collections::HashMap<u32, (String, String)>) {
    let (keep, rest): (Vec<_>, Vec<_>) = notes.iter().cloned().partition(|n| n.starts_with("Keep Dates"));
    let (checked, matched) = dd.map_or((0, 0), |(n, d)| (*n, n - d.len()));
    // Keep Dates and out-of-sequence progress only change dates once there is a status date or progress.
    let progress = p.status.is_some() || p.tasks.iter().any(|t| t.act_start.is_some());
    let fix = if matched < checked && progress { match_fix(p, want, matched) } else { None };
    p.import = Some(ImportReport { file: file.into(), notes: rest, keep_started: p.opts.keep_started, keep_unstarted: p.opts.keep_unstarted, keep_why: keep.join(" "), checked, matched, fix });
}

/// Writes the plan to `path` in the format its extension names. `cols` chooses the columns of
/// table-like formats (CSV, workbooks (.xlsx), JSON, HTML); empty means the standard set.
pub fn export(p: &Project, path: &Path, fmt: &str, today: NaiveDate, cols: &[String]) -> Result<(), String> {
    let s = sched::schedule(p)?;
    let write = |text: String| crate::doc::write_atomic(path, text.as_bytes());
    let std_cols: Vec<String> = table::OUT.iter().map(|c| c.to_string()).collect();
    let cols = if cols.is_empty() { &std_cols[..] } else { cols };
    let calc = || Calc::new(p, fmt, today);
    match ext(path).as_str() {
        "xml" => write(mspdi::write(p, &s, &load::compute(p, &s).cost)),
        "xer" => write(xer::write(p, &s, today)),
        "csv" => table::write_csv(&calc(), cols, path),
        "xlsx" => table::write_xlsx(&calc(), cols, path),
        "ods" => table::write_ods(&calc(), cols, path),
        "json" => write(formats::json(&calc(), cols)),
        "html" | "htm" => write(formats::html(&calc(), cols)),
        "ics" => write(formats::ics(&calc())),
        "mpx" => write(formats::mpx(&calc())),
        "pmxml" => write(formats::pmxml(&calc())),
        e => Err(format!("Datum Plan cannot export .{e} files.")),
    }
}
