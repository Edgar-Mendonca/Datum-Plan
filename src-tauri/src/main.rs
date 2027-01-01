//! Datum Plan desktop shell: owns the open plan, files, options and recovery, and talks to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod ai;
mod clip;
mod pdf;
mod update;
mod views;

use datum_core::{carry, check, doc::{self, Doc, Op}, fields::{self, Calc}, io, links, merge, network, query::{self, Query}, record, report, shared, templates, Project, Task};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Options {
    /// chrono format for dates, such as %d-%b-%y.
    date_fmt: String,
    /// Minutes between recovery saves; 0 turns them off.
    autosave: u32,
    /// AutoSave: every open plan with a .dplan file is saved to it shortly after each change.
    auto_save: bool,
    /// Offer beta (pre-release) versions in Check for updates.
    beta: bool,
    /// Defaults for new plans: currency, company and logo for reports.
    currency: datum_core::Currency,
    company: String,
    logo: String,
    /// The folder whose plans make up the workspace (portfolio).
    workspace: String,
    /// The plan whose resources are the shared pool ("" = none: the most any plan gives).
    pool: String,
    /// Ask for project details when a plan is created.
    setup_panel: bool,
    /// auto, light or dark.
    theme: String,
    /// Colours told apart with every common kind of colour-blindness (charts, statuses).
    colour_safe: bool,
    /// Reopen the last plan at start, and the view a plan opens in.
    open_last: bool,
    start_view: String,
    /// Defaults for new plans: manual scheduling, week end day (0 = Mon … 6 = Sun), month close day (0 = last).
    manual_default: bool,
    week_end: u8,
    month_end: u8,
    /// Default paper and orientation for printing.
    paper: String,
    landscape: bool,
    /// Spelling: the English used (en-GB or en-US) and the words added to the dictionary.
    spell_lang: String,
    dictionary: Vec<String>,
    /// AI Link: Claude may work on the open plan (switched on in Home › AI Link; off at first).
    ai_link: bool,
    /// Chart styles saved in Format Chart, by name (the looks of a chart, for any plan).
    chart_styles: serde_json::Value,
    /// Document register templates by name: a client's codes, purposes, classes, steps and review days.
    doc_templates: serde_json::Value,
    /// Procurement register templates by name: a client's weights, lists, columns and words.
    proc_templates: serde_json::Value,
    /// A second calendar shown beside the Gregorian dates (display only): "" none, or a calendar
    /// such as islamic-umalqura, persian, hebrew, chinese.
    alt_cal: String,
    /// How the task sheet shows % Complete: "bar" (a thin bar under the value), "fill" (the cell
    /// filled up to the value) or "num" (the number only).
    pct_style: String,
    /// Unfavourable variances in the task sheet: "" as other values, "text" in red, "cell" in red on a light red cell.
    neg_red: String,
    /// The window's language (en, zh-CN, ja, fr, es; English by default), whether column names and scheduling
    /// terms are translated too, whether month and day names are, and whether the first-start question was asked.
    lang: String,
    lang_terms: bool,
    lang_dates: bool,
    lang_asked: bool,
    /// The one-time tips already shown (e.g. "protect" for protected dates).
    tips: Vec<String>,
    /// The name this computer's saves of a shared plan go under (typed by the user; never taken from
    /// the computer), and the "Planner N" names given to it per plan (plan id → name) while it is empty.
    who: String,
    planners: std::collections::BTreeMap<String, String>,
    /// A folder of report templates shared with others (a network or synced folder); "" none.
    pack_shared: String,
    /// The shared views library folder (read-only `.dviews` files of the team).
    views_shared: String,
}

impl Default for Options {
    fn default() -> Self {
        Self { date_fmt: "%d-%b-%y".into(), autosave: 5, auto_save: false, beta: false, currency: Default::default(), company: String::new(), logo: String::new(), workspace: String::new(), pool: String::new(), setup_panel: true, theme: "auto".into(), colour_safe: false, open_last: false, start_view: "gantt".into(), manual_default: false, week_end: 4, month_end: 0, paper: "A4".into(), landscape: true, spell_lang: "en-GB".into(), dictionary: vec![], ai_link: false, chart_styles: serde_json::json!({}), doc_templates: serde_json::json!({}), proc_templates: serde_json::json!({}), alt_cal: String::new(), pct_style: "bar".into(), neg_red: String::new(), lang: "en".into(), lang_terms: false, lang_dates: false, lang_asked: false, tips: vec![], who: String::new(), planners: Default::default(), pack_shared: String::new(), views_shared: String::new() }
    }
}

struct App {
    /// The plan in the tab shown; the other tabs' plans wait in `others` (slot `cur` is empty).
    doc: Doc,
    others: Vec<Option<Doc>>,
    cur: usize,
    opts: Options,
    clip: Vec<Task>,
    table: Option<(io::table::Table, String)>,
    /// Subplan files read for the master's combined view, with their modified time.
    files: HashMap<PathBuf, (std::time::SystemTime, Project)>,
    /// A revision being brought in: the tab, the file, the starting point, theirs and how theirs maps to ours.
    rev: Option<Pending>,
    /// Shared plans: the version on disk being compared, and the notes of who has a plan open.
    team: TeamState,
}

/// The version on disk of the plan in tab `tab` that changed since it was read (Compare / Reload /
/// Keep mine), this run's token for its notes and when each note was written (plan file → since, seen).
#[derive(Default)]
struct TeamState { disk: Option<(usize, Project)>, token: String, notes: HashMap<PathBuf, (chrono::NaiveDateTime, chrono::NaiveDateTime)> }

struct Pending { tab: usize, source: String, base: Project, theirs: Project, map: Vec<(u32, u32)> }

struct St(Mutex<App>);

impl St {
    /// The open plan. A command that panicked must not lock every later one out, so a poisoned lock is reused.
    fn lock(&self) -> std::sync::MutexGuard<'_, App> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
}
type R<T> = Result<T, String>;

/// Runs an action so that an internal error (a panic) becomes an error message instead of
/// closing the app. Edits work on a copy of the plan, so the plan is left as it was.
fn guard<T>(f: impl FnOnce() -> R<T>) -> R<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
        Err("Datum Plan met an internal error and stopped that action; your plan is as it was. Details are in crash.log; please report it (Help › Report an Issue).".into())
    })
}

/// What the window needs after every change: the project settings (everything except tasks),
/// its overall figures and the file state. Rows come separately through `query`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Out {
    /// The open plans, one per tab, and which one is shown.
    tabs: Vec<TabInfo>,
    tab: usize,
    project: serde_json::Value,
    summary: query::Summary,
    path: Option<String>,
    dirty: bool,
    undo: bool,
    redo: bool,
    /// What Undo and Redo would take back, the next step first (for their lists).
    undo_names: Vec<String>,
    redo_names: Vec<String>,
    clip: usize,
    rev: u64,
    /// What the last change in this plan moved (tasks, the project finish); its stamp tells changes apart.
    moved: Option<datum_core::impact::Moved>,
    /// What a save did beyond writing the file (merged with the file on disk, saved as a copy).
    #[serde(skip_serializing_if = "String::is_empty")]
    note: String,
}

#[derive(Serialize)]
struct TabInfo {
    name: String, path: Option<String>, dirty: bool, moved: usize,
    /// "master", "sub" or "" (a plan on its own); the master's tab (-1 when it is not open), the
    /// depth under the master, and the project's (master's) name.
    role: &'static str, group: i64, level: u8, project: String,
    /// The tab's short name (kept in the plan; empty: the plan's name) and the project's colour
    /// (kept in the master; empty: chosen from the project's name).
    short: String, color: String,
}

/// Every open plan in tab order (the shown one is `a.doc`).
fn docs(a: &App) -> Vec<&Doc> {
    (0..a.others.len()).map(|k| if k == a.cur { &a.doc } else { a.others[k].as_ref().unwrap_or(&a.doc) }).collect()
}

fn tab_list(a: &App) -> Vec<TabInfo> {
    let moved = link_status(a);
    let ds = docs(a);
    ds.iter().enumerate().zip(moved).map(|((k, d), moved)| {
        let (role, group, level, project) = match place(&ds, k) {
            Place::Master => ("master", k as i64, 0, d.p.name.clone()),
            Place::Sub(m, level) => ("sub", m as i64, level, ds[m].p.name.clone()),
            Place::Orphan => ("sub", -1, 0, Path::new(links::file_name(&d.p.master)).file_stem().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()),
            Place::Alone => ("", -1, 0, String::new()),
        };
        let ui = |p: &Project, key: &str| p.ui.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let color = if group >= 0 { ui(&ds[group as usize].p, "projectColor") } else { String::new() };
        TabInfo { name: d.p.name.clone(), path: d.path.as_ref().map(|p| p.display().to_string()), dirty: d.dirty, moved: moved.len(), role, group, level, project, short: ui(&d.p, "tabName"), color }
    }).collect()
}

/// A tab's place in a project: a master, a subplan of the open master in tab `m` (at a depth),
/// a subplan whose master is not open, or a plan on its own.
enum Place { Master, Sub(usize, u8), Orphan, Alone }

fn file_key(d: &Doc) -> Option<String> {
    d.path.as_ref().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().to_lowercase())
}

fn place(ds: &[&Doc], k: usize) -> Place {
    if !ds[k].p.subplans.is_empty() { return Place::Master }
    if let Some(me) = file_key(ds[k]) {
        for (m, d) in ds.iter().enumerate().filter(|(m, _)| *m != k) {
            if let Some(sp) = d.p.subplans.iter().find(|s| links::file_name(&s.file).to_lowercase() == me) { return Place::Sub(m, sp.level) }
        }
    }
    if ds[k].p.master.is_empty() { Place::Alone } else { Place::Orphan }
}

/// Keeps each project's tabs together: the master, then its open subplans in the master's order.
fn regroup(a: &mut App) {
    let ds = docs(a);
    let mut key: Vec<(usize, usize, usize)> = (0..ds.len()).map(|k| match place(&ds, k) {
        Place::Sub(m, _) => {
            let me = file_key(ds[k]).unwrap_or_default();
            (m, 1 + ds[m].p.subplans.iter().position(|s| links::file_name(&s.file).to_lowercase() == me).unwrap_or(0), k)
        }
        _ => (k, 0, k),
    }).collect();
    key.sort();
    let order: Vec<usize> = key.into_iter().map(|x| x.2).collect();
    if order.iter().enumerate().all(|(i, &k)| i == k) { return }
    let cur = a.cur;
    let mut slots: Vec<Option<Doc>> = std::mem::take(&mut a.others);
    a.others = order.iter().map(|&k| slots[k].take()).collect();
    a.cur = order.iter().position(|&k| k == cur).unwrap_or(0);
}

/// For each open plan, its tasks whose links point at a task in another open plan that has
/// moved since the link last saw it (they need Update Links). Only open plans are scheduled.
fn link_status(a: &App) -> Vec<std::collections::HashSet<u32>> {
    let ds = docs(a);
    let paths = open_paths(&ds);
    let cands: Vec<(&str, &str)> = paths.iter().zip(&ds).map(|(f, d)| (f.as_str(), d.p.id.as_str())).collect();
    let mut now: HashMap<usize, HashMap<u32, (i64, i64)>> = HashMap::new();
    let mut out = vec![std::collections::HashSet::new(); ds.len()];
    for (k, d) in ds.iter().enumerate() {
        for t in &d.p.tasks {
            for x in &t.ext {
                let Ok(j) = links::resolve(x, &paths[k], &cands) else { continue };
                let dates = now.entry(j).or_insert_with(|| datum_core::sched::schedule(&ds[j].p).map(|s| ds[j].p.tasks.iter().enumerate().map(|(i, t)| (t.uid, (s.es[i], s.ef[i]))).collect()).unwrap_or_default());
                if dates.get(&x.uid).is_some_and(|&d2| d2 != (x.start, x.finish)) { out[k].insert(t.uid); }
                // a task that mirrors another follows its progress too (planned % aside: it moves with the date)
                if datum_core::sched::mirrored(t).is_some() && x.kind == datum_core::LinkType::SS {
                    if let Some(i) = ds[j].p.idx(x.uid) {
                        let g = links::progress_of(&ds[j].p, i);
                        if (t.pct, t.act_start, t.act_finish, t.ext_work) != (g.pct, g.astart, g.afinish, g.work) { out[k].insert(t.uid); }
                    }
                }
            }
        }
    }
    out
}

/// The open plans' full paths ("" for a plan never saved), as links are resolved against them.
fn open_paths(ds: &[&Doc]) -> Vec<String> { ds.iter().map(|d| d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()).collect() }

/// Shows a plan in a new tab, or in place of an empty untouched one.
fn add_tab(a: &mut App, d: Doc) {
    if a.doc.path.is_none() && !a.doc.dirty && a.doc.p.tasks.is_empty() {
        a.doc = d;
        return;
    }
    let old = std::mem::replace(&mut a.doc, d);
    a.others[a.cur] = Some(old);
    a.others.push(None);
    a.cur = a.others.len() - 1;
    regroup(a);
}

fn show_tab(a: &mut App, k: usize) {
    if k == a.cur || k >= a.others.len() { return }
    let Some(d) = a.others[k].take() else { return };
    let old = std::mem::replace(&mut a.doc, d);
    a.others[a.cur] = Some(old);
    a.cur = k;
}

#[tauri::command]
fn switch_tab(st: State<St>, k: usize) -> Out {
    let mut a = st.lock();
    show_tab(&mut a, k);
    out(&a)
}

/// Closes a tab (the window asks about unsaved changes first). The last tab becomes a new plan.
#[tauri::command]
fn close_tab(app: AppHandle, st: State<St>, k: usize) -> Out {
    let mut a = st.lock();
    close_at(&app, &mut a, k);
    notes_tidy(&mut a, false);
    out(&a)
}

/// Closes tab `k`; the last tab becomes a new plan.
fn close_at(app: &AppHandle, a: &mut App, k: usize) {
    if k >= a.others.len() { return }
    if a.others.len() == 1 {
        a.doc = Doc::new(Project::new("Project1", today()));
        write_recovery(app, a);
        return;
    }
    if k == a.cur {
        let next = if k + 1 < a.others.len() { k + 1 } else { k - 1 };
        show_tab(a, next);
    }
    a.others.remove(k);
    if a.cur > k { a.cur -= 1 }
    write_recovery(app, a);
}

/// Closes every plan (the window asks about unsaved changes first) and leaves one new plan.
#[tauri::command]
fn close_all(app: AppHandle, st: State<St>) -> Out {
    let mut a = st.lock();
    a.doc = Doc::new(Project::new("Project1", today()));
    a.others = vec![None];
    a.cur = 0;
    notes_tidy(&mut a, true);
    write_recovery(&app, &a);
    out(&a)
}

fn out(a: &App) -> Out {
    let d = &a.doc;
    let mut h = d.p.head();
    // The 4D link's objects, links and rules stay in the engine: the window asks for them (link4d_view).
    if h.model4d.model.is_some() || !h.model4d.is_empty() { h.model4d = datum_core::link4d::light(&h.model4d) }
    let mut project = serde_json::to_value(h).unwrap_or_default();
    if let Some(m) = project.as_object_mut() {
        m.remove("tasks");
        m.insert("baseline_unlocked".into(), d.p.baseline_unlocked.into());
        if let Some(snaps) = m.get_mut("snapshots").and_then(|v| v.as_array_mut()) {
            snaps.iter_mut().filter_map(|x| x.as_object_mut()).for_each(|x| { x.remove("rows"); });
        }
        // Report packs' company style files: their names only (the bytes stay in the plan).
        if let Some(packs) = m.get_mut("packs").and_then(|v| v.as_array_mut()) {
            packs.iter_mut().filter_map(|k| k.get_mut("styles").and_then(|s| s.as_array_mut())).flatten().filter_map(|s| s.as_object_mut()).for_each(|s| { s.remove("data"); });
        }
    }
    Out {
        tabs: tab_list(a),
        tab: a.cur,
        project,
        summary: calc(a).summary(),
        path: d.path.as_ref().map(|p| p.display().to_string()),
        dirty: d.dirty,
        undo: d.can_undo(),
        redo: d.can_redo(),
        undo_names: d.history_names(20).0,
        redo_names: d.history_names(20).1,
        clip: a.clip.len(),
        rev: d.undo_len() as u64 * 1_000_003 + d.p.next_uid as u64,
        moved: d.moved.clone(),
        note: String::new(),
    }
}

fn calc(a: &App) -> Calc<'_> {
    Calc::new(&a.doc.p, &a.opts.date_fmt, today())
}

/// A new plan gets the user's defaults for currency and branding.
fn fresh(a: &App, mut p: Project) -> Project {
    p.currency = a.opts.currency.clone();
    if p.company.is_empty() {
        p.company = a.opts.company.clone();
    }
    if p.logo.is_empty() {
        p.logo = a.opts.logo.clone();
    }
    p.setup_done = !a.opts.setup_panel;
    p.manual_default = a.opts.manual_default;
    p.periods.week_end = a.opts.week_end;
    p.periods.month_end = a.opts.month_end;
    p
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

fn dir(app: &AppHandle, data: bool) -> Option<PathBuf> {
    let d = if data { app.path().app_data_dir() } else { app.path().app_config_dir() }.ok()?;
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

#[tauri::command]
fn state(st: State<St>) -> Out {
    out(&st.lock())
}

#[tauri::command]
fn apply(st: State<St>, op: Op) -> R<Out> {
    guard(|| {
        let mut a = st.lock();
        let fmt = a.opts.date_fmt.clone();
        let period = matches!(op, Op::UpdatePeriod(_));
        a.doc.apply(op, &fmt)?;
        regroup(&mut a);
        let mut o = out(&a);
        // Update Period writes the 4D file beside a saved plan when the plan asks for it.
        if period { if let Some(p) = a.doc.path.clone() { o.note = join_note(o.note, auto4d(&a, &p)) } }
        Ok(o)
    })
}

/// The 4D file written beside the plan after a save or Update Period (when its 4D settings ask): a note saying so.
fn auto4d(a: &App, plan: &Path) -> String {
    match datum_core::link4d::auto_write(&calc(a), plan) {
        Some(Ok(f)) => format!("The 4D file {} was written beside the plan.", f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()), // i18n
        Some(Err(e)) => e,
        None => String::new(),
    }
}
fn join_note(a: String, b: String) -> String { if a.is_empty() { b } else if b.is_empty() { a } else { format!("{a} {b}") } }

/// The tabs of the project shown: its master and the master's open subplans (only the shown tab
/// for a plan on its own).
fn group_tabs(a: &App) -> Vec<usize> {
    let tabs = tab_list(a);
    let me = &tabs[a.cur];
    let g = match me.role { "master" => a.cur as i64, "sub" => me.group, _ => -1 };
    (0..tabs.len()).filter(|&k| k == a.cur || (g >= 0 && ((tabs[k].role == "master" && k as i64 == g) || (tabs[k].role == "sub" && tabs[k].group == g)))).collect()
}

/// Applies one change to every plan of the project shown (the master and its open subplans), each
/// as its own Undo step; all or nothing: when one plan refuses it, none is changed. Returns the
/// window's state and the names of the plans changed.
#[tauri::command]
fn apply_group(st: State<St>, op: Op) -> R<(Out, Vec<String>)> {
    guard(|| { let mut a = st.lock(); let names = apply_group_in(&mut a, op)?; Ok((out(&a), names)) })
}

/// `apply_group` on the app: all or nothing, the names of the plans changed.
fn apply_group_in(a: &mut App, op: Op) -> R<Vec<String>> {
    let fmt = a.opts.date_fmt.clone();
    let ks = group_tabs(a);
    // First on copies, so that a plan refusing it leaves every plan as it was.
    let mut names = vec![];
    for &k in &ks {
        let p = if k == a.cur { &a.doc.p } else { &a.others.get(k).and_then(Option::as_ref).ok_or("That plan is not open.")?.p };
        Doc::new(p.clone()).apply(op.clone(), &fmt).map_err(|e| format!("{}: {e}", p.name))?;
        names.push(p.name.clone());
    }
    for &k in &ks { apply_at(a, k, op.clone())? }
    regroup(a);
    Ok(names)
}

/// Applies one change to the open plan in tab `k` (Copy to Another Plan): its own Undo step there.
#[tauri::command]
fn apply_to(st: State<St>, k: usize, op: Op) -> R<Out> {
    guard(|| { let mut a = st.lock(); apply_at(&mut a, k, op)?; regroup(&mut a); Ok(out(&a)) })
}

/// How many plans `apply_group` would change: the shown one and its project's other open plans.
#[tauri::command]
fn group_size(st: State<St>) -> usize { group_tabs(&st.lock()).len() }

/// Saves the open plans that have a .dplan file and unsaved changes (AutoSave); plans never saved
/// are left to File › Save As. Returns the window's state when something was saved.
#[tauri::command]
fn save_open(app: AppHandle, st: State<St>) -> R<Option<Out>> {
    let mut a = st.lock();
    let given = a.opts.planners.len();
    let (n, notes) = save_open_in(&mut a)?;
    if a.opts.planners.len() != given { keep_opts(&app, &a) }
    if n == 0 { return Ok(None) }
    write_recovery(&app, &a);
    let mut o = out(&a);
    o.note = notes.join(" ");
    Ok(Some(o))
}

/// Saves the open plans with a .dplan file and unsaved changes; how many were saved, and what the
/// saves did beyond writing (see `save_doc`).
fn save_open_in(a: &mut App) -> R<(usize, Vec<String>)> {
    let (mut n, mut notes) = (0, vec![]);
    for k in 0..a.others.len() {
        let Some(d) = docs(a).get(k).copied() else { continue };
        let Some(p) = d.path.clone().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dplan"))) else { continue };
        if !d.dirty { continue }
        let note = save_doc(a, k, &p)?;
        if !note.is_empty() { notes.push(note) }
        n += 1;
    }
    Ok((n, notes))
}

#[tauri::command]
fn history(st: State<St>, redo: bool, steps: Option<usize>) -> Out {
    let mut a = st.lock();
    // Several steps at once from the Undo or Redo list.
    a.doc.history(redo, steps.unwrap_or(1).clamp(1, 200));
    out(&a)
}

/// Templates start next Monday so the first week is a full one.
fn next_monday() -> chrono::NaiveDate {
    use chrono::Datelike;
    let t = today();
    t + chrono::Days::new(7 - t.weekday().num_days_from_monday() as u64)
}

#[derive(Serialize)]
struct Tpl { id: &'static str, name: &'static str, desc: &'static str, color: &'static str, tasks: usize, days: i64, bars: Vec<(u8, f64, f64)> }

/// A miniature Gantt of a plan's first `n` rows: (0 task / 1 summary / 2 milestone, start, end) as 0–1 fractions.
fn mini(p: &Project, c: &Calc, n: usize) -> Vec<(u8, f64, f64)> {
    let (s0, f0) = (c.s.start as f64 / 1440.0, c.s.finish as f64 / 1440.0);
    let span = (f0 - s0).max(1.0);
    (0..p.tasks.len()).filter(|&i| !c.s.off[i]).take(n).map(|i| {
        let kind = if c.s.summary[i] { 1 } else if p.tasks[i].dur == 0 { 2 } else { 0 };
        (kind, (c.s.es[i] as f64 / 1440.0 - s0) / span, (c.s.ef[i] as f64 / 1440.0 - s0) / span)
    }).collect()
}

/// Template cards with a miniature Gantt: (0 task / 1 summary / 2 milestone, start, end) as 0–1 fractions.
#[tauri::command]
fn templates() -> Vec<Tpl> {
    templates::TEMPLATES
        .iter()
        .map(|t| {
            let p = templates::build(t, next_monday());
            let c = Calc::new(&p, "%d-%b-%y", today());
            let days = ((c.s.finish - c.s.start) as f64 / 1440.0).ceil() as i64;
            Tpl { id: t.id, name: t.name, desc: t.desc, color: t.color, tasks: (0..p.tasks.len()).filter(|&i| !c.s.summary[i]).count(), days, bars: mini(&p, &c, usize::MAX) }
        })
        .collect()
}

#[tauri::command]
fn new_plan(st: State<St>, template: Option<String>) -> Out {
    let p = match templates::TEMPLATES.iter().find(|t| Some(t.id) == template.as_deref()) {
        Some(t) => templates::build(t, next_monday()),
        None => Project::new("Project1", today()),
    };
    let mut a = st.lock();
    let p = views::seed(&a, fresh(&a, p));
    add_tab(&mut a, Doc::new(p));
    out(&a)
}

fn pick(app: &AppHandle, name: &str, exts: &[&str]) -> Option<PathBuf> {
    app.dialog().file().add_filter(name, exts).blocking_pick_file().and_then(|f| f.into_path().ok())
}

#[tauri::command]
async fn open(app: AppHandle, st: State<'_, St>, path: Option<String>) -> R<Option<Out>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Datum Plan", &["dplan"])) else { return Ok(None) };
    backup_old(&path);
    // A plan that is already open is shown, not opened twice.
    {
        let mut a = st.lock();
        let same = |d: &Doc| d.path.as_ref().is_some_and(|x| x == &path || x.canonicalize().ok() == path.canonicalize().ok());
        if let Some(k) = docs(&a).iter().position(|d| same(d)) {
            show_tab(&mut a, k);
            return Ok(Some(out(&a)));
        }
    }
    let d = guard(|| Doc::open(&path))?;
    remember(&app, &path);
    let mut a = st.lock();
    add_tab(&mut a, d);
    let k = a.cur;
    presence(&mut a, k, true);
    Ok(Some(out(&a)))
}

/// Plans saved by an older version are copied to name.backup.dplan before they are opened,
/// because saving them again writes the newer format.
fn backup_old(path: &Path) {
    let old = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["format"].as_u64()).is_some_and(|f| f < 3);
    let backup = path.with_extension("backup.dplan");
    if old && !backup.exists() {
        let _ = std::fs::copy(path, backup);
    }
}

#[tauri::command]
async fn save(app: AppHandle, st: State<'_, St>, as_new: bool) -> R<Option<Out>> {
    let (known, name) = {
        let a = st.lock();
        (a.doc.path.clone().filter(|_| !as_new), a.doc.p.name.clone())
    };
    let path = match known {
        Some(p) => p,
        None => match app.dialog().file().add_filter("Datum Plan", &["dplan"]).set_file_name(format!("{name}.dplan")).blocking_save_file() {
            Some(f) => f.into_path().map_err(|e| e.to_string())?,
            None => return Ok(None),
        },
    };
    let mut a = st.lock();
    let (k, given) = (a.cur, a.opts.planners.len());
    let note = save_doc(&mut a, k, &path)?;
    let note = join_note(note, auto4d(&a, &path));
    if a.opts.planners.len() != given { keep_opts(&app, &a) }
    remember(&app, &path);
    write_recovery(&app, &a);
    let mut o = out(&a);
    o.note = note;
    Ok(Some(o))
}

/// Writes the options file (after something the shell set itself, such as a "Planner N" name).
fn keep_opts(app: &AppHandle, a: &App) {
    if let Some(f) = options_file(app) { let _ = doc::write_atomic(&f, serde_json::to_string(&a.opts).unwrap_or_default().as_bytes()); }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Imported {
    plan: Option<Out>,
    /// The import report: what was changed or left out, and how the dates compare with the file.
    notes: Vec<String>,
    table: Option<io::table::Table>,
    fields: Vec<(&'static str, &'static str)>,
    /// An XER file with several projects: they come back to choose one (then `import_xer`).
    projects: Vec<io::xer::XerProject>,
    path: String,
    /// The file is a newer version of the plan shown (from the same source, named here): nothing was
    /// imported; the window asks whether to compare it with the plan or open it as a new plan.
    same: Option<String>,
}

/// Opens an exchange file. Plans load straight away; spreadsheets come back for column mapping;
/// an XER file with several projects comes back with them listed, to choose one.
#[tauri::command]
async fn import(app: AppHandle, st: State<'_, St>) -> R<Option<Imported>> {
    let Some(path) = pick(&app, "Project files (.xml, .xer, .mpp, …)", &["xml", "xer", "mpp", "pmxml", "mpx", "xlsx", "xls", "csv", "json"]) else { return Ok(None) };
    let projects = io::xer_projects(&path)?;
    if projects.len() > 1 {
        return Ok(Some(Imported { plan: None, notes: vec![], table: None, fields: vec![], projects, path: path.display().to_string(), same: None }));
    }
    import_in(&mut st.lock(), &path, None, false).map(Some)
}

/// Imports the project chosen (its ID) from an XER file that holds several.
#[tauri::command]
fn import_xer(st: State<St>, path: String, project: String) -> R<Imported> { import_in(&mut st.lock(), Path::new(&path), Some(&project), false) }

/// Imports a file as a new plan even when it is a newer version of the plan shown.
#[tauri::command]
fn import_new(st: State<St>, path: String, project: Option<String>) -> R<Imported> { import_in(&mut st.lock(), Path::new(&path), project.as_deref(), true) }

/// `new`: import as a new plan without asking when the file comes from the source of the plan shown.
fn import_in(a: &mut App, path: &Path, project: Option<&str>, new: bool) -> R<Imported> {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let fields = io::table::FIELDS.iter().map(|f| (f.0, f.1)).collect();
    let a = &mut *a;
    match guard(|| io::import_project(path, project))? {
        // A newer file from the source the plan shown came from: the window asks first.
        io::Imported::Plan(p, _) if !new && carry::same_source(&a.doc.p.carry, &p.carry) => {
            Ok(Imported { plan: None, notes: vec![], table: None, fields, projects: vec![], path: path.display().to_string(), same: Some(a.doc.p.carry.file.clone()) })
        }
        io::Imported::Plan(p, notes) => {
            let p = fresh(a, *p);
            let mut d = Doc::new(p);
            d.dirty = true;
            add_tab(a, d);
            Ok(Imported { plan: Some(out(a)), notes, table: None, fields, projects: vec![], path: String::new(), same: None })
        }
        io::Imported::Table(t) => {
            let shown = io::table::Table { headers: t.headers.clone(), rows: t.rows.iter().take(8).cloned().collect(), guess: t.guess.clone() };
            a.table = Some((t, name));
            Ok(Imported { plan: None, notes: vec![], table: Some(shown), fields, projects: vec![], path: String::new(), same: None })
        }
    }
}

#[derive(Serialize)]
struct TableResult { plan: Out, skipped: usize }

#[tauri::command]
fn import_table(st: State<St>, map: Vec<String>) -> R<TableResult> {
    let mut a = st.lock();
    let (t, name) = a.table.take().ok_or("Choose a file to import first.")?;
    let (p, skipped) = io::table::to_project(&t, &map, &name, today(), &a.opts.date_fmt).inspect_err(|_| a.table = Some((io::table::Table { headers: t.headers.clone(), rows: t.rows.clone(), guess: t.guess.clone() }, name.clone())))?;
    let p = fresh(&a, p);
    let mut d = Doc::new(p);
    d.dirty = true;
    add_tab(&mut a, d);
    Ok(TableResult { plan: out(&a), skipped })
}

#[tauri::command]
async fn export(app: AppHandle, st: State<'_, St>, kind: String, cols: Vec<String>, version: Option<String>) -> R<Option<String>> {
    let (label, ext) = match kind.as_str() {
        "xlsx" => ("Workbook", "xlsx"),
        "ods" => ("OpenDocument spreadsheet", "ods"),
        "csv" => ("CSV", "csv"),
        "xml" => ("Project XML", "xml"),
        "xer" => ("XER", "xer"),
        "pmxml" => ("PMXML", "pmxml"),
        "mpx" => ("MPX", "mpx"),
        "json" => ("JSON", "json"),
        "html" => ("Web page", "html"),
        "ics" => ("iCalendar", "ics"),
        k => return Err(format!("Unknown export type {k}.")),
    };
    let name = st.lock().doc.p.name.clone();
    let Some(path) = app.dialog().file().add_filter(label, &[ext]).set_file_name(format!("{name}.{ext}")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let a = st.lock();
    // An XER says what went in, line by line, for the report shown after the export.
    if kind == "xer" {
        let report = io::export_xer(&a.doc.p, &path, today(), version.as_deref().unwrap_or(io::xer::DEFAULT_VERSION))?;
        return Ok(Some(std::iter::once(path.display().to_string()).chain(report).collect::<Vec<_>>().join("\n")));
    }
    io::export(&a.doc.p, &path, &a.opts.date_fmt, today(), &cols)?;
    Ok(Some(std::iter::once(path.display().to_string()).chain(io::export_notes(&a.doc.p, &path)).collect::<Vec<_>>().join(". ")))
}

/// Brings the sheets of a workbook (.xlsx, .xlsm, .xls, .xlsb, .ods) in as sheet tabs: one step to undo.
#[tauri::command]
async fn import_workbook(app: AppHandle, st: State<'_, St>) -> R<Option<(Out, Vec<String>)>> {
    let Some(path) = pick(&app, "Workbooks", &["xlsx", "xlsm", "xls", "xlsb", "ods"]) else { return Ok(None) };
    if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 100_000_000 { return Err("That workbook is larger than 100 MB.".into()) }
    let got = guard(|| io::sheetbook::import(&path))?;
    let names: Vec<String> = got.sheets.iter().map(|s| s.name.clone()).collect();
    let mut a = st.lock();
    let fmt = a.opts.date_fmt.clone();
    // A sheet's own names come with it while it keeps its name (one that has to change name leaves them).
    let kept: Vec<String> = names.iter().filter(|n| !a.doc.p.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n))).cloned().collect();
    let add = Op::AddSheets { sheets: got.sheets, pictures: got.pictures, freeze: got.freeze };
    // The workbook's defined names join the plan's (a name the plan has keeps its own meaning).
    let op = if got.names.is_empty() { add } else { Op::Batch(vec![add, Op::Names { names: datum_core::sheetx::merge_names(&a.doc.p.names, got.names, &kept) }]) };
    a.doc.apply(op, &fmt)?;
    regroup(&mut a);
    Ok(Some((out(&a), names)))
}

/// The ticked parts of the shown plan's setup (a master's) given to the open plans in `tabs`
/// (its subplans): each keeps its own name, code, description and pictures, and undoes it on its own.
#[tauri::command]
fn share_setup(st: State<St>, parts: Vec<String>, tabs: Vec<usize>) -> R<(Out, String)> { share_setup_in(&mut st.lock(), parts, tabs) }
fn share_setup_in(a: &mut App, parts: Vec<String>, tabs: Vec<usize>) -> R<(Out, String)> {
    if parts.is_empty() || tabs.is_empty() { return Err("Tick at least one part and one subplan.".into()) }
    let from = Box::new(a.doc.p.clone());
    let cur = a.cur as i64;
    // Only this master's own subplans take its setup.
    let subs: Vec<usize> = tab_list(a).iter().enumerate().filter(|(_, t)| t.role == "sub" && t.group == cur).map(|(k, _)| k).collect();
    let mut names = vec![];
    for &k in tabs.iter().filter(|k| subs.contains(k)) {
        apply_at(a, k, Op::AdoptSetup { from: from.clone(), parts: parts.clone() })?;
        names.push(docs(a)[k].p.name.clone());
    }
    if names.is_empty() { return Err("Open the subplans first (Project › Subplans › Open All).".into()) }
    Ok((out(a), format!("Setup given to {}: {}. Save them to keep it; each can undo it on its own.", if names.len() == 1 { "1 plan".into() } else { format!("{} plans", names.len()) }, names.join(", "))))
}

/// Moves or copies sheet `k` of the plan shown into the open plan in tab `to` (a master's sheet into
/// one of its subplans): it lands as that plan's last sheet, with its pictures and panes. Each plan
/// undoes its own part. Says how many formulas read other sheets of this plan.
#[tauri::command]
fn sheet_to_plan(st: State<St>, k: usize, to: usize, copy: bool) -> R<(Out, String)> {
    let mut a = st.lock();
    if to == a.cur || to >= a.others.len() { return Err("Choose another open plan.".into()) }
    let (op, reads) = datum_core::sheetmove::package(&a.doc.p, k).ok_or("That sheet does not exist.")?;
    let (name, dest) = (a.doc.p.sheets[k].name.clone(), docs(&a)[to].p.name.clone());
    apply_at(&mut a, to, op)?;
    if let Some(n) = datum_core::sheetmove::names_op(&a.doc.p, k, &docs(&a)[to].p) { apply_at(&mut a, to, n)?; }
    if !copy { let fmt = a.opts.date_fmt.clone(); a.doc.apply(Op::Sheet { k: Some(k), sheet: None }, &fmt)?; }
    let note = if reads > 0 { format!(" {reads} formula{} read other sheets of this plan: in {dest} they read its sheets of the same name, or show #REF!.", if reads > 1 { "s" } else { "" }) } else { String::new() };
    Ok((out(&a), format!("{name} {} {dest}; open its tab to see it.{note}", if copy { "copied to" } else { "moved to" })))
}

/// Saves the plan's sheets as a workbook to share (the plan data their formulas read on hidden sheets).
#[tauri::command]
async fn export_sheets(app: AppHandle, st: State<'_, St>) -> R<Option<String>> {
    let name = st.lock().doc.p.name.clone();
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).set_file_name(format!("{name} - sheets.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let a = st.lock();
    let c = datum_core::fields::Calc::new(&a.doc.p, &a.opts.date_fmt, today());
    io::table::write_sheets_xlsx(&c, &path)?;
    Ok(Some(path.display().to_string()))
}

/// Saves a picture or a report the window made (SVG, PNG data URL or HTML text).
#[tauri::command]
async fn save_file(app: AppHandle, name: String, data: String) -> R<Option<String>> {
    let ext = name.rsplit('.').next().unwrap_or("txt").to_string();
    let Some(path) = app.dialog().file().add_filter(ext.to_uppercase(), &[&ext]).set_file_name(&name).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let bytes = match data.strip_prefix("data:").and_then(|d| d.split_once(";base64,")) {
        Some((_, b64)) => base64_decode(b64)?,
        None => data.into_bytes(),
    };
    doc::write_atomic(&path, &bytes)?;
    Ok(Some(path.display().to_string()))
}

fn base64_decode(s: &str) -> R<Vec<u8>> {
    let val = |c: u8| match c { b'A'..=b'Z' => Some(c - b'A'), b'a'..=b'z' => Some(c - b'a' + 26), b'0'..=b'9' => Some(c - b'0' + 52), b'+' => Some(62), b'/' => Some(63), _ => None };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = acc << 6 | val(c).ok_or("The picture data is damaged.")? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

/// Reads a picture for the report logo and returns it as a data URL.
#[tauri::command]
async fn pick_logo(app: AppHandle) -> R<Option<String>> {
    let Some(path) = pick(&app, "Pictures", &["png", "jpg", "jpeg", "svg", "gif"]) else { return Ok(None) };
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.len() > 1_500_000 {
        return Err("Choose a picture smaller than 1.5 MB.".into());
    }
    let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() { "svg" => "image/svg+xml", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", _ => "image/png" };
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut b64 = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for ch in bytes.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            b64.push(if k <= ch.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    Ok(Some(format!("data:{mime};base64,{b64}")))
}

#[tauri::command]
fn copy(st: State<St>, uids: Vec<u32>) -> usize {
    let mut a = st.lock();
    a.clip = doc::copy(&a.doc.p, &uids);
    a.clip.len()
}

#[tauri::command]
fn paste(st: State<St>, at: usize) -> R<Out> {
    let mut a = st.lock();
    let (tasks, fmt) = (a.clip.clone(), a.opts.date_fmt.clone());
    a.doc.apply(Op::Paste { at, tasks }, &fmt)?;
    Ok(out(&a))
}

/// The rows a view shows: filtered, grouped, sorted, with cells and bars.
#[tauri::command]
fn query(st: State<St>, q: Query, subs: Option<SubView>) -> query::Grid {
    let mut a = st.lock();
    let mut g = calc(&a).grid(&q);
    if let Some(v) = subs.filter(|v| v.show && !a.doc.p.subplans.is_empty()) { combined(&mut a, &q, &v, &mut g) }
    let by = waited_on(&a);
    let moved = link_status(&a).swap_remove(a.cur);
    for r in &mut g.rows {
        if let Some(v) = by.get(&r.uid) { r.ext_out = v.iter().map(|x| x.1.clone()).collect() }
        r.ext_moved = moved.contains(&r.uid);
    }
    g
}

/// The master's combined view: which subplans to show and which are expanded (their files).
#[derive(Deserialize, Default)]
struct SubView { show: bool, open: Vec<String> }

/// Adds the master's subplans under its own rows: each as a summary row (dates, progress, the
/// columns shown) and, when expanded, its tasks, read-only and without links drawn.
fn combined(a: &mut App, q: &Query, v: &SubView, g: &mut query::Grid) {
    let here = a.doc.path.clone();
    let list = a.doc.p.subplans.clone();
    let opened: std::collections::HashSet<String> = v.open.iter().map(|f| links::file_name(f).to_lowercase()).collect();
    for sp in &list {
        let key = links::file_name(&sp.file).to_lowercase();
        let p = match tab_of(a, &sp.file) {
            Some(k) => Some(docs(a)[k].p.clone()),
            None => sub_path(here.as_deref(), &sp.file).and_then(|path| read_cached(a, &path)),
        };
        let Some(p) = p else {
            g.rows.push(query::GRow { kind: "subplan", lvl: sp.level, name: format!("{} (file not found)", sp.name), sub: sp.file.clone(), ..Default::default() });
            continue;
        };
        let c = Calc::new(&p, &a.opts.date_fmt, today());
        let sq = Query { cols: q.cols.clone(), project_summary: true, baseline: q.baseline, ..Query::default() };
        let mut rows = c.grid(&sq).rows.into_iter();
        let Some(mut head) = rows.next() else { continue };
        let open = opened.contains(&key);
        (head.kind, head.lvl, head.name, head.sub, head.open, head.kids) = ("subplan", sp.level, p.name.clone(), sp.file.clone(), open, true);
        g.rows.push(head);
        if !open { continue }
        for mut r in rows {
            (r.suid, r.uid, r.sub) = (r.uid, 0, sp.file.clone());
            r.lvl = r.lvl.saturating_add(sp.level + 1);
            r.bar.links.clear();
            r.ext_out.clear();
            g.rows.push(r);
        }
    }
}

/// A plan file read for the combined view, kept until the file changes.
fn read_cached(a: &mut App, path: &Path) -> Option<Project> {
    let when = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    if let Some((t, p)) = a.files.get(path) { if *t == when { return Some(p.clone()) } }
    let p = Doc::open(path).ok()?.p;
    a.files.insert(path.to_path_buf(), (when, p.clone()));
    Some(p)
}

/// Tasks of the shown plan that tasks in the other open plans wait for: uid → (the other plan's
/// tab, "Main schedule › A1040 Engineering complete (FS)").
fn waited_on(a: &App) -> HashMap<u32, Vec<(usize, String, u32)>> {
    let mut by: HashMap<u32, Vec<(usize, String, u32)>> = HashMap::new();
    let ds = docs(a);
    let paths = open_paths(&ds);
    let cands: Vec<(&str, &str)> = paths.iter().zip(&ds).map(|(f, d)| (f.as_str(), d.p.id.as_str())).collect();
    for (k, d) in ds.iter().enumerate().filter(|&(k, _)| k != a.cur) {
        for t in &d.p.tasks {
            for x in t.ext.iter().filter(|x| links::resolve(x, &paths[k], &cands) == Ok(a.cur)) {
                let code = if t.code.is_empty() { String::new() } else { format!("{} ", t.code) };
                by.entry(x.uid).or_default().push((k, format!("{} › {code}{} ({})", d.p.name, t.name, links::kind_lag(x, d.p.day_min)), t.uid));
            }
        }
    }
    by
}

#[derive(Serialize)]
struct LinkUser { uid: u32, task: String, tab: usize, by: String }

/// For the Linked Plans panel: which tasks of this plan other open plans wait for.
#[tauri::command]
fn link_users(st: State<St>) -> Vec<LinkUser> {
    let a = st.lock();
    let mut v: Vec<LinkUser> = waited_on(&a).into_iter().flat_map(|(uid, xs)| {
        let task = a.doc.p.idx(uid).map(|i| { let t = &a.doc.p.tasks[i]; if t.code.is_empty() { t.name.clone() } else { format!("{} {}", t.code, t.name) } }).unwrap_or_default();
        xs.into_iter().map(move |(tab, by, _)| LinkUser { uid, task: task.clone(), tab, by })
    }).collect();
    v.sort_by_key(|x| (a.doc.p.idx(x.uid), x.tab));
    v
}

#[tauri::command]
fn resources(st: State<St>, cols: Vec<String>) -> Vec<(u32, bool, Vec<String>)> {
    calc(&st.lock()).res_grid(&cols)
}

#[derive(Serialize)]
struct FieldList { task: &'static [fields::FieldDef], resource: &'static [fields::FieldDef], filters: Vec<query::Filter>, layouts: Vec<datum_core::layouts::Layout> }

#[tauri::command]
fn field_list() -> FieldList {
    FieldList { task: fields::task_fields(), resource: fields::resource_fields(), filters: query::builtin_filters(), layouts: datum_core::layouts::builtins() }
}

#[derive(Serialize)]
struct TaskInfo { task: Task, fields: Vec<(String, String, &'static str, String)>, preds: Vec<Rel>, succs: Vec<Rel>, assigns: Vec<AssignRow> }

#[derive(Serialize)]
struct Rel { uid: u32, id: usize, code: String, name: String, kind: datum_core::LinkType, lag: String, driving: bool, tf: String }

#[derive(Serialize)]
struct AssignRow { res: u32, name: String, kind: String, units: String, work: String, cost: String }

/// Everything about one task, for Task Information, Inspect and the details tabs.
/// The ▲▼ beside a cell: `text` one step up or down in column `key` of task `uid`, worked out by the engine.
#[tauri::command]
fn step_cell(st: State<St>, uid: u32, key: String, text: String, up: bool) -> Option<String> {
    let a = st.lock();
    let c = calc(&a);
    c.step(c.p.idx(uid)?, &key, &text, up)
}

#[tauri::command]
fn task_info(st: State<St>, uid: u32) -> Option<TaskInfo> {
    let a = st.lock();
    let c = calc(&a);
    let p = c.p;
    let i = p.idx(uid)?;
    let t = &p.tasks[i];
    let rel = |k: usize, l: &datum_core::Link, driving: bool| Rel {
        uid: p.tasks[k].uid, id: k + 1, code: p.tasks[k].code.clone(), name: p.tasks[k].name.clone(), kind: l.kind,
        lag: if l.pct { format!("{}%", l.lag) } else { datum_core::parse::fmt_lag_el(l.lag, p.day_min, l.elapsed) }, driving, tf: c.text(k, "tf"),
    };
    let drives = |a: usize, b: usize| c.s.edges.iter().enumerate().any(|(e, x)| x.p == a && x.s == b && c.s.drive[e]);
    let preds = t.preds.iter().filter_map(|l| p.idx(l.pred).map(|k| rel(k, l, drives(k, i)))).collect();
    let succs = p.tasks.iter().enumerate().flat_map(|(k, s)| s.preds.iter().filter(|l| l.pred == uid).map(move |l| (k, l))).map(|(k, l)| rel(k, l, drives(i, k))).collect();
    let assigns = t.res.iter().filter_map(|x| {
        let k = p.res_idx(x.res)?;
        let r = &p.resources[k];
        let w: f64 = c.l.assign_daily.range((k, i, i64::MIN)..=(k, i, i64::MAX)).map(|(_, m)| m).sum();
        let cost = match r.kind {
            datum_core::ResKind::Work => w / 60.0 * r.rate_on(x.table, p.start).0 + r.per_use,
            datum_core::ResKind::Material => x.units * r.rate + r.per_use,
            datum_core::ResKind::Cost => x.units + r.per_use,
        };
        let units = if r.kind == datum_core::ResKind::Work { format!("{}%", (x.units * 100.0).round()) } else { format!("{}", x.units) };
        Some(AssignRow { res: r.uid, name: r.name.clone(), kind: format!("{:?}", r.kind), units, work: format!("{} hrs", (w / 6.0).round() / 10.0), cost: fields::money(cost, &p.currency) })
    }).collect();
    Some(TaskInfo { task: t.clone(), fields: c.all_fields(i), preds, succs, assigns })
}

#[tauri::command]
fn usage(st: State<St>, by: String, what: String, unit: String) -> report::Usage {
    report::usage(&calc(&st.lock()), &by, &what, &unit)
}

#[tauri::command]
fn curve(st: State<St>, unit: String) -> report::Curve {
    report::curve(&calc(&st.lock()), &unit)
}

#[tauri::command]
/// Runs off the window's thread: a big plan takes a few seconds.
async fn risk_run(st: State<'_, St>, opts: datum_core::risk::SimOpts) -> R<datum_core::risk::SimResult> {
    let p = st.lock().doc.p.clone();
    guard(|| datum_core::risk::simulate(&p, &opts))
}

#[tauri::command]
fn manpower(st: State<St>, unit: String) -> datum_core::progress::Manpower {
    datum_core::progress::manpower(&calc(&st.lock()), &unit)
}

/// The packages of the project shown: the master first, then each subplan (open, or read from its
/// file); a plan on its own is its only package.
fn project_plans(a: &App) -> Vec<Project> {
    let tabs = tab_list(a);
    let m = match tabs[a.cur].role { "master" => Some(a.cur), "sub" if tabs[a.cur].group >= 0 => Some(tabs[a.cur].group as usize), _ => None };
    let ds = docs(a);
    let Some(m) = m else { return vec![a.doc.p.clone()] };
    let md = ds[m];
    let mut v = vec![md.p.clone()];
    for sp in &md.p.subplans {
        let p = match tab_of(a, &sp.file) { Some(k) => Some(ds[k].p.clone()), None => sub_path(md.path.as_deref(), &sp.file).and_then(|p| Doc::open(&p).ok()).map(|d| d.p) };
        v.extend(p);
    }
    v
}
fn manhours_of(a: &App, unit: &str, week_hours: f64) -> (String, datum_core::progress::ManHours) {
    let ps = project_plans(a);
    let cs: Vec<Calc> = ps.iter().map(|p| Calc::new(p, &a.opts.date_fmt, today())).collect();
    let named: Vec<(String, &Calc)> = ps.iter().zip(&cs).map(|(p, c)| (p.name.clone(), c)).collect();
    (ps[0].name.clone(), datum_core::progress::manhours(&named, unit, week_hours))
}

/// HSE (a module): the plan's log and figures. In a master, its months also count the man-hours of
/// the subplans that keep no log, and each subplan with the module on adds its own log.
fn hse_of(a: &App) -> (String, datum_core::hse::HseOut) {
    let ps = if tab_list(a)[a.cur].role == "master" { project_plans(a) } else { vec![a.doc.p.clone()] };
    let cs: Vec<Calc> = ps.iter().map(|p| Calc::new(p, &a.opts.date_fmt, today())).collect();
    let on = |p: &Project| p.modules.iter().any(|m| m == "hse");
    let own: Vec<(String, &Calc)> = ps.iter().zip(&cs).enumerate().filter(|(i, (p, _))| *i == 0 || !on(p)).map(|(_, (p, c))| (p.name.clone(), c)).collect();
    let others: Vec<(String, &datum_core::hse::Hse, &Calc)> = ps.iter().zip(&cs).skip(1).filter(|(p, _)| on(p)).map(|(p, c)| (p.name.clone(), &p.hse, c)).collect();
    (ps[0].name.clone(), datum_core::hse::view((&ps[0].hse, &own), &others, today()))
}
#[tauri::command]
fn hse(st: State<St>) -> datum_core::hse::HseOut { hse_of(&st.lock()).1 }
#[tauri::command]
async fn export_hse(app: AppHandle, st: State<'_, St>) -> R<Option<String>> {
    let (name, h) = hse_of(&st.lock());
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).set_file_name(format!("{name} - HSE.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    io::hse_book::write(&path, &name, &h)?;
    Ok(Some(path.display().to_string()))
}

/// Man-hours by package and discipline: planned (baseline) against earned, per week or month.
#[tauri::command]
fn manhours(st: State<St>, unit: String, week_hours: f64) -> datum_core::progress::ManHours {
    manhours_of(&st.lock(), &unit, week_hours).1
}

/// The same as a workbook: Summary, Monthly, Weekly, By package and Detail sheets.
#[tauri::command]
async fn export_manhours(app: AppHandle, st: State<'_, St>, week_hours: f64) -> R<Option<String>> {
    let (name, sheets) = {
        let a = st.lock();
        let (name, m) = manhours_of(&a, "month", week_hours);
        (name, vec![("Monthly".to_string(), m), ("Weekly".to_string(), manhours_of(&a, "week", week_hours).1)])
    };
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).set_file_name(format!("{name} - Man-hours.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    io::mh_book::write(&path, &name, &sheets)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
fn earned_schedule(st: State<St>) -> Option<datum_core::progress::EarnedSchedule> {
    datum_core::progress::earned_schedule(&calc(&st.lock()))
}

#[tauri::command]
fn lookahead(st: State<St>, weeks: u32) -> datum_core::progress::Lookahead {
    datum_core::progress::lookahead(&calc(&st.lock()), weeks)
}

#[tauri::command]
fn credit_library() -> Vec<datum_core::CreditRule> {
    datum_core::progress::credit_library()
}

/// Update from Spreadsheet: the likely header row, key column and fields of a sheet's rows.
#[tauri::command]
fn progress_guess(rows: Vec<Vec<String>>) -> datum_core::progin::Mapping { datum_core::progin::guess(&rows) }

/// Update from Spreadsheet: what the rows would change (nothing is changed).
#[tauri::command]
fn progress_preview(st: State<St>, rows: Vec<Vec<String>>, map: datum_core::progin::Mapping) -> datum_core::progin::Preview {
    let a = st.lock();
    datum_core::progin::preview(&a.doc.p, &a.opts.date_fmt, today(), &rows, &map)
}

/// What Update Project would change, before it does (tasks given progress, actual dates, tasks moved).
#[tauri::command]
fn update_preview(st: State<St>, through: String, reschedule: bool) -> R<datum_core::doc::UpdatePreview> {
    let a = st.lock();
    datum_core::doc::update_preview(&a.doc.p, &through, reschedule, &a.opts.date_fmt)
}

/// Update Period: the status date proposed (or `date`) for a week or month, and the tasks due or under way by it.
#[tauri::command]
fn period_start(st: State<St>, kind: Option<String>, date: Option<chrono::NaiveDate>) -> R<datum_core::period::Start> {
    datum_core::period::start(&st.lock().doc.p, today(), kind.as_deref(), date)
}

/// Update Period: the checks and the result of the update, before it is made; nothing changes.
#[tauri::command]
fn period_preview(st: State<St>, u: datum_core::period::PeriodUpdate) -> R<datum_core::period::Preview> {
    guard(|| { let a = st.lock(); datum_core::period::preview(&a.doc.p, &u, &a.opts.date_fmt) })
}

/// The timesheet's week (any day of it) for one person or everyone; see `timesheet::week`.
#[tauri::command]
fn timesheet(st: State<St>, week: chrono::NaiveDate, person: Option<u32>, show: String) -> R<datum_core::timesheet::Week> {
    guard(|| { let a = st.lock(); let s = datum_core::sched::schedule(&a.doc.p)?; Ok(datum_core::timesheet::week(&a.doc.p, &s, week, person, &show)) })
}

/// Apply to Progress: what it would change, before it is made; nothing changes.
#[tauri::command]
fn timesheet_preview(st: State<St>, a: datum_core::timesheet::Apply) -> R<datum_core::timesheet::Preview> {
    guard(|| { let s = st.lock(); datum_core::timesheet::preview(&s.doc.p, &a, &s.opts.date_fmt) })
}

/// Writes the weeks from `from` to `to` as a sheet to fill in (person, task ID, task name, date, hours).
#[tauri::command]
async fn timesheet_export(app: AppHandle, st: State<'_, St>, from: chrono::NaiveDate, to: chrono::NaiveDate, person: Option<u32>) -> R<Option<String>> {
    let (name, lines) = { let a = st.lock(); let s = datum_core::sched::schedule(&a.doc.p)?; (a.doc.p.name.clone(), datum_core::timesheet::export(&a.doc.p, &s, from, to, person)) };
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).add_filter("Comma-separated values", &["csv"]).add_filter("OpenDocument spreadsheet", &["ods"]).set_file_name(format!("{name} - Timesheet {from}.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    guard(|| datum_core::timesheet::write(&path, &lines))?;
    Ok(Some(path.display().to_string()))
}

/// Reads a filled-in timesheet sheet: what it would book and what it could not use (nothing is booked).
#[tauri::command]
async fn timesheet_import(app: AppHandle, st: State<'_, St>, path: Option<String>) -> R<Option<(String, datum_core::timesheet::Import)>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Spreadsheets", &["xlsx", "xlsm", "xls", "ods", "csv"])) else { return Ok(None) };
    let (_, rows) = guard(|| io::table::read_sheet(&path, None))?;
    let a = st.lock();
    let im = guard(|| datum_core::timesheet::import(&a.doc.p, &rows, &a.opts.date_fmt))?;
    Ok(Some((path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), im)))
}

/// The budget by account against the plan's costs, and its change log; see `budget::view`.
#[tauri::command(async)]
fn budget(st: State<St>) -> datum_core::budget::Out {
    let a = st.lock();
    let o = datum_core::budget::view(&calc(&a));
    o
}

/// Funds available against the planned and forecast spend per week or month.
#[tauri::command(async)]
fn budget_funding(st: State<St>, unit: String) -> datum_core::budget::Funding {
    let a = st.lock();
    let f = datum_core::budget::funding_view(&calc(&a), &unit);
    f
}

/// Writes the accounts and the change log as a workbook (both sheets) or one of them as CSV.
#[tauri::command]
async fn budget_export(app: AppHandle, st: State<'_, St>, what: String) -> R<Option<String>> {
    let (name, o) = { let a = st.lock(); (a.doc.p.name.clone(), datum_core::budget::view(&calc(&a))) };
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).add_filter("Comma-separated values", &["csv"]).add_filter("OpenDocument spreadsheet", &["ods"]).set_file_name(format!("{name} - {}.xlsx", if what == "changes" { "Budget changes" } else { "Budget" })).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    guard(|| datum_core::budget::write(&path, &o, &what))?;
    Ok(Some(path.display().to_string()))
}

/// Reads original budgets from a sheet: what it would set and what it could not use (nothing is set).
#[tauri::command]
async fn budget_import(app: AppHandle, st: State<'_, St>, path: Option<String>) -> R<Option<(String, datum_core::budget::Import)>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Spreadsheets", &["xlsx", "xlsm", "xls", "ods", "csv"])) else { return Ok(None) };
    let (_, rows) = guard(|| io::table::read_sheet(&path, None))?;
    let a = st.lock();
    let im = guard(|| datum_core::budget::import(&a.doc.p, &rows))?;
    Ok(Some((path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), im)))
}

/// The issues register and the threshold rules with their breaches now, and what Check Now would do; see `issues::view`.
#[tauri::command(async)]
fn issues(st: State<St>) -> datum_core::issues::View {
    let a = st.lock();
    let v = datum_core::issues::view(&calc(&a));
    v
}

/// Writes the issues register as a workbook or CSV.
#[tauri::command]
async fn issues_export(app: AppHandle, st: State<'_, St>) -> R<Option<String>> {
    let (name, v) = { let a = st.lock(); (a.doc.p.name.clone(), datum_core::issues::view(&calc(&a))) };
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).add_filter("Comma-separated values", &["csv"]).add_filter("OpenDocument spreadsheet", &["ods"]).set_file_name(format!("{name} - Issues.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    guard(|| datum_core::issues::write(&path, &v))?;
    Ok(Some(path.display().to_string()))
}

/// The plan's headline figures, as every output shows them (figures.rs).
#[tauri::command]
fn figures(st: State<St>) -> datum_core::figures::Figures { datum_core::figures::of(&calc(&st.lock())) }

/// The closed periods and the change ledger of period `n` (the last when none).
#[tauri::command]
fn closed_periods(st: State<St>, n: Option<usize>) -> Vec<datum_core::ledger::Period> {
    let a = st.lock();
    datum_core::ledger::view(&a.doc.p, n, &a.opts.date_fmt, 2000)
}

/// The change ledger of a closed period as a workbook or CSV.
#[tauri::command]
async fn ledger_export(app: AppHandle, st: State<'_, St>, n: usize) -> R<Option<String>> {
    let (name, p, fmt) = { let a = st.lock(); (a.doc.p.name.clone(), a.doc.p.clone(), a.opts.date_fmt.clone()) };
    let label = p.snapshots.get(n).map(|s| s.label.clone()).unwrap_or_default();
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).add_filter("Comma-separated values", &["csv"]).add_filter("OpenDocument spreadsheet", &["ods"]).set_file_name(format!("{name} - Change ledger {}.xlsx", label.replace(['/', '\\', ':'], "-"))).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    guard(|| datum_core::ledger::write(&path, &p, n, &fmt))?;
    Ok(Some(path.display().to_string()))
}

/// Quality benchmark: this plan with its subplans (a master's or a subplan's project), or the plans of a folder picked.
#[tauri::command]
async fn quality_bench(app: AppHandle, st: State<'_, St>, folder: bool) -> R<Option<datum_core::quality::Bench>> {
    let plans = if folder {
        let Some(d) = app.dialog().file().blocking_pick_folder().and_then(|f| f.into_path().ok()) else { return Ok(None) };
        datum_core::cli::quality_plans(&[d.display().to_string()], None, today()).map_err(|e| e.msg)?
    } else {
        let a = st.lock();
        let tabs = tab_list(&a);
        let m = match tabs[a.cur].role { "master" => Some(a.cur), "sub" if tabs[a.cur].group >= 0 => Some(tabs[a.cur].group as usize), _ => None };
        let ds = docs(&a);
        let me = m.map_or(&a.doc, |m| ds[m]);
        let mut v = vec![(me.p.name.clone(), me.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default(), Ok(me.p.clone()))];
        for sp in m.map_or(&[][..], |_| &me.p.subplans[..]) {
            // A subplan that cannot be opened is listed, not left out.
            let p = match tab_of(&a, &sp.file) { Some(k) => Ok(ds[k].p.clone()), None => sub_path(me.path.as_deref(), &sp.file).ok_or_else(|| "Not found next to the master.".to_string()).and_then(|p| Doc::open(&p).map(|d| d.p)) };
            v.push((if sp.name.is_empty() { sp.file.clone() } else { sp.name.clone() }, sp.file.clone(), p));
        }
        v
    };
    Ok(Some(datum_core::quality::bench(&plans, today())))
}

/// Actual dates typed in the task sheet that fall after the status date (the window asks before the edit).
#[tauri::command]
fn future_actuals(st: State<St>, cells: Vec<(u32, String, String)>) -> Vec<datum_core::period::Flag> {
    let a = st.lock();
    datum_core::period::future_actuals(&a.doc.p, &cells, &a.opts.date_fmt)
}

/// What a change would move (tasks, the project finish), before it is made; nothing changes.
#[tauri::command]
fn impact(st: State<St>, op: Op) -> R<datum_core::impact::Moved> {
    guard(|| { let mut a = st.lock(); let fmt = a.opts.date_fmt.clone(); a.doc.impact(op, &fmt) })
}

#[tauri::command]
fn ccpm_info(st: State<St>) -> serde_json::Value {
    datum_core::assist::ccpm_info(&st.lock().doc.p)
}

#[tauri::command]
/// Resource optimisation, off the window's thread (the search takes up to its time budget).
async fn optimise_run(st: State<'_, St>, uids: Vec<u32>, settings: datum_core::optimise::Settings) -> R<datum_core::optimise::Outcome> {
    let p = st.lock().doc.p.clone();
    guard(|| datum_core::optimise::optimise(&p, &uids, &settings))
}

#[tauri::command]
fn level_preview(st: State<St>, uids: Vec<u32>) -> R<datum_core::level::Preview> {
    guard(|| datum_core::level::preview(&st.lock().doc.p, &uids))
}

/// The Contract Register of the plan shown, and (on a master) of its open subplans.
#[derive(serde::Serialize)]
struct PlanContract { tab: usize, name: String, on: bool, out: datum_core::contract::Out }

/// The Workload view of the plan shown: people against weeks or months, by trade.
#[tauri::command]
fn workload(st: State<St>, unit: String) -> datum_core::workload::WOut {
    let a = st.lock();
    datum_core::workload::workload(&calc(&a), &unit)
}

/// The time-location (linear) view of the plan shown.
#[tauri::command]
fn linear_view(st: State<St>) -> datum_core::linear::Linear {
    let a = st.lock();
    datum_core::linear::linear(&calc(&a))
}

/// The 4D Link dialog: the model, the objects matching the filter, the rules, the checks.
#[tauri::command]
fn link4d_view(st: State<St>, filter: Option<datum_core::link4d::Filter>) -> datum_core::link4d::View {
    let a = st.lock();
    datum_core::link4d::view(&calc(&a), &filter.unwrap_or_default())
}

/// The 4D preview on a day: counts by state per area and kind, the tasks in progress, the timeline.
#[tauri::command]
fn link4d_preview(st: State<St>, date: String, planned: bool) -> R<datum_core::link4d::Preview> {
    let a = st.lock();
    let day = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d").map_err(|_| format!("{date} is not a day."))?;
    guard(|| Ok(datum_core::link4d::preview(&calc(&a), day, planned)))
}

/// Links the plan to a Datum Layout model (a .dlayout file picked, or `path`), or re-reads the one it
/// is linked to (`again`): one Undo step; the message says what the re-read changed.
#[tauri::command]
async fn link4d_model(app: AppHandle, st: State<'_, St>, again: bool) -> R<Option<(Out, String)>> {
    let (plan, file) = { let a = st.lock(); (a.doc.path.clone(), a.doc.p.model4d.model.as_ref().map(|m| m.file.clone())) };
    let path = match (again, file) {
        (true, Some(f)) => datum_core::link4d::locate(plan.as_deref(), &f),
        _ => match pick(&app, "Datum Layout model", &["dlayout"]) { Some(p) => p, None => return Ok(None) },
    };
    if !path.exists() { return Err(format!("{} is not there: save the sample model or choose the model file again.", path.display())) } // i18n
    let rel = datum_core::link4d::rel(plan.as_deref(), &path);
    let m = datum_core::link4d::read(&path, &rel, &now().format("%Y-%m-%d %H:%M").to_string())?;
    let mut a = st.lock();
    let fmt = a.opts.date_fmt.clone();
    let n = m.objects.len();
    a.doc.apply(Op::Link4dModel { model: Some(m) }, &fmt)?;
    let msg = match &a.doc.p.model4d.changes {
        Some(c) => format!("Re-read {rel}: {n} objects; {} added, {} removed, {} renamed, {} found by tag.", c.added, c.removed, c.renamed, c.by_tag), // i18n
        None => format!("Linked to {rel}: {n} objects."), // i18n
    };
    Ok(Some((out(&a), msg)))
}

/// Writes the 4D file (a path picked, beside the plan by default).
#[tauri::command]
async fn link4d_export(app: AppHandle, st: State<'_, St>) -> R<Option<String>> {
    let (dir, name) = { let a = st.lock(); (a.doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)), a.doc.path.as_deref().map_or(format!("{}.d4d.json", a.doc.p.name), |p| datum_core::link4d::beside(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())) };
    let mut dlg = app.dialog().file().add_filter("4D file", &["json"]).set_file_name(&name);
    if let Some(d) = dir { dlg = dlg.set_directory(d) }
    let Some(path) = dlg.blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let a = st.lock();
    datum_core::link4d::write(&calc(&a), &path)?;
    Ok(Some(path.display().to_string()))
}

/// Saves the sample model (the example plant of Plant construction: 4D) where the user picks, beside the plan by default.
#[tauri::command]
async fn link4d_sample(app: AppHandle, st: State<'_, St>) -> R<Option<String>> {
    let dir = { let a = st.lock(); a.doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)) };
    let mut dlg = app.dialog().file().add_filter("Datum Layout model", &["dlayout"]).set_file_name(datum_core::samples::SAMPLE_FILE);
    if let Some(d) = dir { dlg = dlg.set_directory(d) }
    let Some(path) = dlg.blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    std::fs::write(&path, datum_core::samples::SAMPLE).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

/// The line of balance of the plan shown, at its settings (or `opts`, a preview of other settings).
#[tauri::command]
fn lob_view(st: State<St>, opts: Option<datum_core::lob::Opts>) -> datum_core::lob::Lob {
    let a = st.lock();
    let o = opts.unwrap_or_else(|| a.doc.p.locations.opts.clone());
    datum_core::lob::lob(&calc(&a), &o)
}

/// What if a trade's production rate changes: its new finish (read only).
#[tauri::command]
fn lob_whatif(st: State<St>, line: String, rate: f64) -> R<datum_core::lob::WhatIf> {
    let a = st.lock();
    guard(|| datum_core::lob::whatif(&calc(&a), &a.doc.p.locations.opts, &line, rate))
}

/// The Locations dialog: the breakdown with its tasks, the codes, the trains.
#[tauri::command]
fn locations_view(st: State<St>) -> datum_core::lob::View {
    let a = st.lock();
    datum_core::lob::view(&calc(&a))
}

/// The Takt Planner's preview: the takt grid of a train as it would be generated.
#[tauri::command]
fn takt_preview(st: State<St>, train: datum_core::takt::Train) -> R<datum_core::takt::Grid> {
    guard(|| datum_core::takt::grid(&st.lock().doc.p, &train))
}

/// The time-scaled logic diagram of the plan shown.
#[tauri::command]
fn logic_diagram(st: State<St>, phase: bool, gap: i64, per: i64) -> datum_core::tsld::Tsld {
    let a = st.lock();
    datum_core::tsld::diagram(&calc(&a), phase, gap.clamp(0, 10 * 1440), per.clamp(0, 10 * 1440))
}

/// The WBS map of the plan shown (wbsmap.rs): boxes laid out, roll-ups and the coverage check.
#[tauri::command]
fn wbs_map(st: State<St>, o: datum_core::wbsmap::MapOpts) -> datum_core::wbsmap::WMap {
    let a = st.lock();
    datum_core::wbsmap::map(&calc(&a), &o)
}

/// A role's tasks and the people who could take them (Resource Sheet › Assign people).
#[tauri::command]
fn role_candidates(st: State<St>, role: u32, uids: Vec<u32>) -> Result<datum_core::roles::RoleOut, String> {
    let a = st.lock();
    datum_core::roles::candidates(&calc(&a), role, &uids)
}

/// The milestones of the plan shown, against baseline `base`.
#[tauri::command]
fn milestones(st: State<St>, base: u8) -> datum_core::milestones::MsOut {
    let a = st.lock();
    datum_core::milestones::list(&calc(&a), base, 5)
}

/// The Task Board of the plan shown, as its settings say.
#[tauri::command]
fn board(st: State<St>) -> datum_core::board::BoardOut {
    let a = st.lock();
    datum_core::board::board(&calc(&a))
}

#[tauri::command]
fn contract(st: State<St>) -> Vec<PlanContract> {
    let a = st.lock();
    let (ds, tabs, cur) = (docs(&a), tab_list(&a), a.cur);
    tabs.iter().enumerate().filter(|(k, t)| *k == cur || (t.role == "sub" && t.group == cur as i64)).map(|(k, _)| {
        let d = ds[k];
        PlanContract { tab: k, name: d.p.name.clone(), on: d.p.modules.iter().any(|m| m == "contract"), out: datum_core::contract::status(&Calc::new(&d.p, &a.opts.date_fmt, today())) }
    }).collect()
}

/// The Document Register of the plan shown, and (on a master) of its open subplans.
#[derive(serde::Serialize)]
struct PlanDocs { tab: usize, name: String, on: bool, out: datum_core::docreg::RegOut }

#[tauri::command]
fn documents(st: State<St>) -> Vec<PlanDocs> {
    let a = st.lock();
    let (ds, tabs, cur) = (docs(&a), tab_list(&a), a.cur);
    tabs.iter().enumerate().filter(|(k, t)| *k == cur || (t.role == "sub" && t.group == cur as i64)).map(|(k, _)| {
        let d = ds[k];
        PlanDocs { tab: k, name: d.p.name.clone(), on: d.p.modules.iter().any(|m| m == "documents"), out: datum_core::docreg::status(&Calc::new(&d.p, &a.opts.date_fmt, today())) }
    }).collect()
}

/// A spreadsheet to bring documents or submissions in from: its sheets and the rows of one
/// (asks for the file when `path` is empty).
#[derive(serde::Serialize)]
struct SheetRows { path: String, names: Vec<String>, rows: Vec<Vec<String>> }

#[tauri::command]
async fn docs_read(app: AppHandle, path: Option<String>, sheet: Option<String>) -> R<Option<SheetRows>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Spreadsheets", &["xlsx", "xlsm", "xls", "xlsb", "ods", "csv"])) else { return Ok(None) };
    let (names, mut rows) = guard(|| io::table::read_sheet(&path, sheet.as_deref()))?;
    rows.truncate(10_000);
    for r in &mut rows { r.truncate(120) }
    Ok(Some(SheetRows { path: path.display().to_string(), names, rows }))
}

/// Writes the register and the transmittal log to a workbook (.xlsx).
#[tauri::command]
async fn docs_export(app: AppHandle, st: State<'_, St>) -> R<Option<String>> {
    let name = st.lock().doc.p.name.clone();
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).add_filter("OpenDocument spreadsheet", &["ods"]).set_file_name(format!("{name} - Document Register.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let a = st.lock();
    let o = datum_core::docreg::status(&calc(&a));
    datum_core::docreg::write_book(&a.doc.p, &o, &path)?;
    Ok(Some(path.display().to_string()))
}

/// The Procurement Register of the plan shown, and (on a master) of its open subplans.
#[derive(serde::Serialize)]
struct PlanProc { tab: usize, name: String, on: bool, out: datum_core::procure::ProcOut }

#[tauri::command]
fn procurement(st: State<St>) -> Vec<PlanProc> {
    let a = st.lock();
    let (ds, tabs, cur) = (docs(&a), tab_list(&a), a.cur);
    tabs.iter().enumerate().filter(|(k, t)| *k == cur || (t.role == "sub" && t.group == cur as i64)).map(|(k, _)| {
        let d = ds[k];
        PlanProc { tab: k, name: d.p.name.clone(), on: d.p.modules.iter().any(|m| m == "procurement"), out: datum_core::procure::status(&Calc::new(&d.p, &a.opts.date_fmt, today())) }
    }).collect()
}

/// Writes the Procurement Register and its expediting log to a workbook (.xlsx).
#[tauri::command]
async fn proc_export(app: AppHandle, st: State<'_, St>) -> R<Option<String>> {
    let name = st.lock().doc.p.name.clone();
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).add_filter("OpenDocument spreadsheet", &["ods"]).set_file_name(format!("{name} - Procurement Register.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let a = st.lock();
    let o = datum_core::procure::status(&calc(&a));
    datum_core::procure::write_book(&a.doc.p, &o, &path)?;
    Ok(Some(path.display().to_string()))
}

/// Check Schedule: the checks with the plan's limits, the health score, and the score at each snapshot.
#[derive(serde::Serialize)]
struct CheckOut { checks: Vec<check::Check>, score: check::Score, trend: Vec<(Option<chrono::NaiveDate>, String, f64)> }

#[tauri::command]
fn checks(st: State<St>) -> CheckOut {
    let a = st.lock();
    let c = calc(&a);
    let checks = check::run(&c, &c.p.health.limits);
    let score = check::score(&checks, &c.p.health);
    let trend = c.p.snapshots.iter().filter_map(|x| x.health.map(|h| (x.date, x.label.clone(), h))).collect();
    CheckOut { checks, score, trend }
}

/// Delay analysis: what the plan allows, as-planned against as-built, and the windows between snapshots.
#[derive(serde::Serialize)]
struct DelayOut { available: datum_core::delay::Available, apab: Option<datum_core::delay::Apab>, windows: Vec<datum_core::delay::Window>,
    tia: Option<Result<datum_core::delay::Impact, String>>, iap: Option<Result<datum_core::delay::Impact, String>>, cab: Option<Result<datum_core::delay::Impact, String>> }

#[tauri::command]
fn delay_analysis(st: State<St>) -> DelayOut {
    let a = st.lock();
    let c = calc(&a);
    let available = datum_core::delay::available(&c);
    let apab = available.methods.iter().any(|m| m.key == "apab" && m.ok).then(|| datum_core::delay::apab(&c));
    let windows = if available.methods.iter().any(|m| m.key == "windows" && m.ok) { datum_core::delay::windows(&c) } else { vec![] };
    let run = |k: &str, f: fn(&Calc) -> Result<datum_core::delay::Impact, String>| available.methods.iter().any(|m| m.key == k && m.ok).then(|| f(&c));
    let (tia, iap, cab) = (run("tia", datum_core::delay::tia), run("iap", datum_core::delay::iap), run("cab", datum_core::delay::cab));
    DelayOut { available, apab, windows, tia, iap, cab }
}

/// Saves the delay analysis as a workbook (.xlsx) or OpenDocument spreadsheet.
#[tauri::command]
async fn delay_export(app: AppHandle, st: State<'_, St>) -> R<Option<String>> {
    let name = st.lock().doc.p.name.clone();
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).add_filter("OpenDocument spreadsheet", &["ods"]).set_file_name(format!("{name} - Delay Analysis.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let a = st.lock();
    datum_core::delay::write_book(&calc(&a), &path)?;
    Ok(Some(path.display().to_string()))
}

/// Milestone trend: each milestone's forecast finish at every snapshot and now.
#[tauri::command]
fn milestone_trend(st: State<St>) -> Vec<report::Trend> { report::milestone_trend(&calc(&st.lock())) }

/// The project-controls visuals of dashboards and reports (datum_core::controls).
#[tauri::command]
fn perf_trend(st: State<St>) -> datum_core::controls::PerfTrend { datum_core::controls::perf_trend(&calc(&st.lock())) }
#[tauri::command]
fn dash_figures(st: State<St>, unit: String) -> datum_core::controls::DashFigures { datum_core::controls::dash_figures(&calc(&st.lock()), &unit) }
#[tauri::command]
fn period_delta(st: State<St>) -> datum_core::controls::Delta { datum_core::controls::period_delta(&calc(&st.lock())) }
#[tauri::command]
fn wbs_variance(st: State<St>, level: u8) -> Vec<datum_core::controls::VarRow> { datum_core::controls::wbs_variance(&calc(&st.lock()), level) }
#[tauri::command]
fn progress_heat(st: State<St>, unit: String, level: u8, n: usize) -> datum_core::controls::Heat { datum_core::controls::progress_heat(&calc(&st.lock()), &unit, level, n) }

/// Saves the change record as shown as a workbook (.xlsx) or OpenDocument spreadsheet.
#[tauri::command]
async fn export_changes(app: AppHandle, st: State<'_, St>, items: Vec<record::Entry>, title: String) -> R<Option<String>> {
    let name = st.lock().doc.p.name.clone();
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).add_filter("OpenDocument spreadsheet", &["ods"]).set_file_name(format!("{name} - Changes.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    use datum_core::io::book::{Cell, Sheet};
    let mut rows = vec![vec![Cell::from(title)], vec![], ["Change", "Activity ID", "Name", "Was", "Now", "Finish moved (days)", "Why", "Critical now"].map(Cell::from).to_vec()];
    rows.extend(items.into_iter().map(|c| { let why = record::why_text(&c); vec![Cell::from(c.kind), Cell::from(c.id), Cell::from(c.name), Cell::from(c.was), Cell::from(c.now), Cell::Num(c.days as f64), Cell::from(why), Cell::from(if c.crit { "Yes" } else { "No" })] }));
    datum_core::io::book::write(&path, &[Sheet { name: "Changes".into(), widths: vec![16.0, 14.0, 44.0, 36.0, 36.0, 12.0, 30.0, 10.0], rows }])?;
    Ok(Some(path.display().to_string()))
}

/// The change record as shown, put in a new sheet as a table (one Undo step).
#[tauri::command]
fn change_sheet(st: State<St>, items: Vec<record::Entry>, title: String) -> R<Out> { change_sheet_in(&mut st.lock(), items, title) }
fn change_sheet_in(a: &mut App, items: Vec<record::Entry>, title: String) -> R<Out> {
    if items.is_empty() { return Err("There are no changes to put in a sheet.".into()) }
    let sheet = record::sheet(&items, &title, &a.doc.p);
    let (k, cur) = (a.doc.p.sheets.len(), a.cur);
    let range = format!("A3:H{}", items.len() + 3);
    apply_at(a, cur, Op::Batch(vec![Op::Sheet { k: None, sheet: Some(sheet) }, Op::SheetTable { k, range, total: false, style: String::new(), remove: false, nofilter: false }]))?;
    Ok(out(a))
}

/// Network Diagram of the tasks the query shows (summaries left out).
#[tauri::command]
fn network(st: State<St>, q: Query, summaries: Option<bool>, wbs: Option<bool>) -> network::Net {
    let a = st.lock();
    let c = calc(&a);
    let g = c.grid(&q);
    let pick = |k: &str| g.rows.iter().filter(|r| r.kind == k).filter_map(|r| c.p.idx(r.uid)).collect::<Vec<usize>>();
    let sums = if summaries.unwrap_or(false) { pick("summary") } else { vec![] };
    network::layout_with(&c, &pick("task"), &sums, wbs.unwrap_or(false))
}

/// A what-if scenario of the shown plan: a copy saved beside it, with its finish and health.
#[derive(serde::Serialize)]
struct ScenarioCard { path: String, name: String, finish: String, var: f64, health: Option<f64>, tasks: usize, open: bool }

/// The plan a scenario belongs to: the shown plan's file, or the plan the shown scenario came from.
fn scenario_base(a: &App) -> R<PathBuf> {
    let here = a.doc.path.clone().ok_or("Save the plan first: its scenarios are saved next to it.")?;
    Ok(if a.doc.p.scenario_of.is_empty() { here } else { here.with_file_name(&a.doc.p.scenario_of) })
}

/// A plan file as it is now: the open tab's plan (with its unsaved edits) when it is open, else as saved.
fn plan_now(a: &App, path: &Path) -> R<Project> {
    if let Some(d) = docs(a).into_iter().find(|d| d.path.as_deref() == Some(path)) { return Ok(d.p.clone()) }
    match io::import(path)? { io::Imported::Plan(p, _) => Ok(*p), _ => Err("Not a plan.".into()) }
}

/// The scenarios of the shown plan (or of the plan the shown scenario belongs to), beside it in its folder.
#[tauri::command]
fn scenarios(st: State<St>) -> R<(String, String, Vec<ScenarioCard>)> { scenarios_in(&st.lock()) }
fn scenarios_in(a: &App) -> R<(String, String, Vec<ScenarioCard>)> {
    let base = scenario_base(a)?;
    let file = links::file_name(&base.display().to_string()).to_string();
    let open: Vec<PathBuf> = docs(a).iter().filter_map(|d| d.path.clone()).collect();
    let bp = plan_now(a, &base)?;
    let bc = Calc::new(&bp, &a.opts.date_fmt, today());
    let pc = &bc.s.cals[bp.calendars.iter().position(|c| c.name == bp.calendar).unwrap_or(0)];
    let wd = |x: i64, y: i64| { let m = if y >= x { pc.between(x, y) } else { -pc.between(y, x) }; (m as f64 / bp.day_min.max(1) as f64 * 10.0).round() / 10.0 };
    let mut cards = vec![];
    for e in std::fs::read_dir(base.parent().ok_or("The plan's folder was not found.")?).map_err(|e| e.to_string())?.flatten() {
        let path = e.path();
        if path.extension().and_then(|x| x.to_str()) != Some("dplan") || path == base { continue }
        let Ok(p) = plan_now(a, &path) else { continue };
        if p.scenario_of != file { continue }
        let c = Calc::new(&p, &a.opts.date_fmt, today());
        cards.push(ScenarioCard { path: path.display().to_string(), name: p.name.clone(), finish: datum_core::cal::date_of(c.s.finish - 1).to_string(), var: wd(bc.s.finish, c.s.finish), health: Some(check::health(&c)).filter(|h| !h.grade.is_empty()).map(|h| h.score), tasks: p.tasks.len(), open: open.contains(&path) });
    }
    cards.sort_by(|x, y| x.name.cmp(&y.name));
    Ok((bp.name.clone(), datum_core::cal::date_of(bc.s.finish - 1).to_string(), cards))
}

/// A new scenario: a copy of the shown plan saved beside it as "Plan - Name.dplan", opened in a tab.
#[tauri::command]
fn new_scenario(app: AppHandle, st: State<St>, name: String) -> R<Out> { new_scenario_in(&app, &mut st.lock(), name) }
fn new_scenario_in(app: &AppHandle, a: &mut App, name: String) -> R<Out> {
    if !a.doc.p.scenario_of.is_empty() { return Err("This is a scenario: open its plan to make another.".into()) }
    let here = a.doc.path.clone().ok_or("Save the plan first: its scenarios are saved next to it.")?;
    let name = name.trim().chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect::<String>();
    let name = if name.is_empty() { "Scenario".to_string() } else { name };
    let stem = here.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = here.parent().ok_or("The plan's folder was not found.")?.to_path_buf();
    let mut path = folder.join(format!("{stem} - {name}.dplan"));
    let mut n = 2;
    while path.exists() { path = folder.join(format!("{stem} - {name} ({n}).dplan")); n += 1; }
    let p = datum_core::scenario::make(&a.doc.p, &name, links::file_name(&here.display().to_string()));
    let mut d = Doc::new(p);
    d.save(&path)?;
    remember(app, &path);
    add_tab(a, d);
    Ok(out(a))
}

/// What a scenario changes against its plan (Was = the plan, Now = the scenario), with ghost bars of the plan.
#[tauri::command]
fn scenario_compare(st: State<St>, path: String) -> R<record::Record> { scenario_compare_in(&st.lock(), path) }
fn scenario_compare_in(a: &App, path: String) -> R<record::Record> {
    let base = scenario_base(a)?;
    let (bp, sp) = (plan_now(a, &base)?, plan_now(a, Path::new(&path))?);
    Ok(record::record(record::Was::Plan(&Calc::new(&bp, &a.opts.date_fmt, today())), &Calc::new(&sp, &a.opts.date_fmt, today())))
}

/// Takes the chosen kinds of change from a scenario into its plan (the shown tab must be the plan).
#[tauri::command]
fn scenario_merge(st: State<St>, path: String, kinds: Vec<String>) -> R<Out> { scenario_merge_in(&mut st.lock(), path, kinds) }
fn scenario_merge_in(a: &mut App, path: String, kinds: Vec<String>) -> R<Out> {
    if !a.doc.p.scenario_of.is_empty() { return Err("Open the plan (not the scenario) to merge into it.".into()) }
    let sp = plan_now(a, Path::new(&path))?;
    let k = a.cur;
    apply_at(a, k, Op::Merge { from: Box::new(sp), kinds })?;
    Ok(out(a))
}

/// The change record of the open plan against `against`: "saved" (its file as last saved), "opened"
/// (as it was opened), "baseline" n, "period" n (a closed period), or "file" (another plan file, picked
/// when `path` is not given). Gives what it was compared with, in words, and the record.
#[tauri::command]
async fn compare(app: AppHandle, st: State<'_, St>, against: Option<String>, n: Option<usize>, path: Option<String>) -> R<Option<(String, record::Record)>> {
    let against = against.unwrap_or_else(|| "file".into());
    let file = if against == "file" {
        match path.map(PathBuf::from).or_else(|| pick(&app, "Plans", &["dplan", "xml", "xer", "mpp"])) { Some(p) => Some(p), None => return Ok(None) }
    } else { None };
    compare_in(&st.lock(), &against, n.unwrap_or(0), file).map(Some)
}
fn compare_in(a: &App, against: &str, n: usize, file: Option<PathBuf>) -> R<(String, record::Record)> {
    let now = calc(a);
    let read = |path: &Path| match io::import(path)? {
        io::Imported::Plan(p, _) => Ok(*p),
        io::Imported::Table(_) => Err::<Project, String>("Compare needs a plan file (.dplan, .xml or .xer).".into()),
    };
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(match against {
        "saved" => {
            let path = a.doc.path.clone().ok_or("The plan is not saved yet: save it first, then compare with the saved file.")?;
            let old = read(&path)?;
            (name(&path), record::record(record::Was::Plan(&Calc::new(&old, &a.opts.date_fmt, today())), &now))
        }
        "opened" => ("opened".into(), record::record(record::Was::Plan(&Calc::new(a.doc.opened(), &a.opts.date_fmt, today())), &now)),
        "baseline" => {
            let b = n.min(10) as u8;
            if !a.doc.p.tasks.iter().any(|t| t.bls.contains_key(&b)) { return Err("That baseline has not been set.".into()) }
            (format!("baseline {b}"), record::record(record::Was::Baseline(b), &now))
        }
        "period" => {
            let sn = a.doc.p.snapshots.get(n).ok_or("That closed period does not exist.")?;
            (sn.label.clone(), record::record(record::Was::Period(sn), &now))
        }
        _ => {
            let path = file.ok_or("Choose a plan file to compare with.")?;
            let old = read(&path)?;
            (name(&path), record::record(record::Was::Plan(&Calc::new(&old, &a.opts.date_fmt, today())), &now))
        }
    })
}

/// Bring in a Revision: reads another version of the plan shown (a vendor's revision, in any format
/// Datum Plan reads; a spreadsheet with its columns as guessed) and gives the three-way change set
/// against the version last accepted (or, the first time, the plan as opened): the file's name,
/// "accepted" or "opened", and the changes.
#[tauri::command]
async fn revision_open(app: AppHandle, st: State<'_, St>, path: Option<String>, project: Option<String>) -> R<Option<(String, String, merge::ChangeSet)>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Plans", &["dplan", "xml", "xer", "mpp", "pmxml", "mpx", "json", "xlsx", "xls", "csv"])) else { return Ok(None) };
    guard(|| revision_open_in(&mut st.lock(), &path, project.as_deref())).map(Some)
}
fn revision_open_in(a: &mut App, path: &Path, project: Option<&str>) -> R<(String, String, merge::ChangeSet)> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let theirs = match io::import_project(path, project)? {
        io::Imported::Plan(p, _) => *p,
        io::Imported::Table(t) => io::table::to_project(&t, &t.guess, &name, today(), &a.opts.date_fmt)?.0,
    };
    if theirs.tasks.is_empty() { return Err(format!("{name} holds no tasks.")) }
    let r = &a.doc.p.revisions;
    // The starting point: the revision last accepted, else the file as imported, else the plan as opened.
    let (base, map, from) = match &r.base { Some(b) => ((**b).clone(), r.map.clone(), if r.log.is_empty() { "imported" } else { "accepted" }), None => (a.doc.opened().clone(), vec![], "opened") };
    let set = merge::changes(&base, &a.doc.p, &theirs, &map, &a.opts.date_fmt);
    a.rev = Some(Pending { tab: a.cur, source: name.clone(), base, theirs, map });
    Ok((name, from.into(), set))
}

/// Takes the chosen changes of the revision brought in (key → true for theirs) as one Undo step;
/// `confirm`: the user confirmed changes to protected dates.
#[tauri::command]
fn revision_apply(st: State<St>, pick: std::collections::BTreeMap<String, bool>, confirm: bool) -> R<Out> { guard(|| { let mut a = st.lock(); revision_apply_in(&mut a, pick, confirm)?; regroup(&mut a); Ok(out(&a)) }) }
fn revision_apply_in(a: &mut App, pick: std::collections::BTreeMap<String, bool>, confirm: bool) -> R<()> {
    let r = a.rev.take().ok_or("Bring in a revision first.")?;
    if r.tab != a.cur { return Err("Another plan is shown now: bring in the revision again.".into()) }
    let op = Op::Revision(Box::new(merge::Take { base: r.base.clone(), theirs: r.theirs.clone(), map: r.map.clone(), pick, source: r.source.clone(), date: Some(today()), keep: true, extra: false }));
    let op = if confirm { Op::Confirm(Box::new(op)) } else { op };
    let k = a.cur;
    apply_at(a, k, op).inspect_err(|_| a.rev = Some(r))
}

// ---------- shared plans: safe save, the file changed on disk, who has it open ----------

fn now() -> chrono::NaiveDateTime { chrono::Local::now().naive_local() }

fn doc_at(a: &mut App, k: usize) -> R<&mut Doc> { Ok(doc_opts(a, k)?.0) }

/// The plan in tab `k` and the options, both to change.
fn doc_opts(a: &mut App, k: usize) -> R<(&mut Doc, &mut Options)> {
    let d = if k == a.cur { &mut a.doc } else { a.others.get_mut(k).and_then(Option::as_mut).ok_or("That plan is not open.")? };
    Ok((d, &mut a.opts))
}

/// The name this computer's saves of plan `p` go under: the name typed in File › Info, else the
/// "Planner N" given to this plan here before (kept in the options), else a new one.
fn planner(o: &mut Options, p: &Project) -> String {
    let given = o.planners.get(&p.id).cloned();
    let n = shared::planner(&o.who, p, given.as_deref());
    if o.who.trim().is_empty() && given.is_none() && !p.id.is_empty() { o.planners.insert(p.id.clone(), n.clone()); }
    n
}

/// Saves the plan in tab `k` to `path` safely. When the plan's file changed on disk since it was read
/// or written: a shared plan takes the other changes in by itself (one Undo step) when nothing conflicts,
/// else the save is refused (`DISK_CHANGED`: the window asks Compare / Reload / Keep mine); a file that
/// cannot be read or holds another plan is left alone and this plan is saved as a copy beside it. A
/// shared plan's save adds an entry to its history. Gives what was done beyond writing ("" for nothing).
fn save_doc(a: &mut App, k: usize, path: &Path) -> R<String> {
    let fmt = a.opts.date_fmt.clone();
    let at = now();
    let (d, o) = doc_opts(a, k)?;
    let who = if d.p.team.on { planner(o, &d.p) } else { String::new() };
    let mut note = String::new();
    let mut target = path.to_path_buf();
    if d.path.as_deref() == Some(path) {
        match d.disk() {
            shared::Disk::Same | shared::Disk::Gone => {}
            shared::Disk::Unreadable(_) | shared::Disk::Other(_) => {
                let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                target = path.with_file_name(shared::copy_name(&stem, at));
                note = format!("{} on disk could not be read as this plan, so it was left as it is; this plan is saved as {}.", path.display(), target.display()); // i18n
            }
            shared::Disk::Changed(theirs) => {
                let base = d.synced().clone();
                let set = shared::changes(&base, &d.p, &theirs, &fmt);
                let shared::Save::Merge(pick) = shared::decide(&shared::Disk::Changed(theirs.clone()), d.p.team.on, Some(&set)) else { return Err(doc::DISK_CHANGED.into()) };
                let entry = shared::entry(&base, &d.p, &who, at, &fmt);
                let by = shared::saved_by(&base, &theirs);
                d.apply(Op::Revision(Box::new(merge::Take { base, theirs: (*theirs).clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true })), &fmt)?;
                d.took(*theirs);
                if let Some(e) = entry { shared::record(&mut d.p, e) }
                d.write(path)?;
                note = if by.is_empty() { format!("Merged with changes saved elsewhere since you opened it ({} taken); Ctrl+Z takes them back.", set.theirs) } else { format!("Merged with the changes {} saved since you opened it ({} taken); Ctrl+Z takes them back.", by.join(", "), set.theirs) }; // i18n
                presence(a, k, true);
                return Ok(note);
            }
        }
    }
    if d.p.team.on {
        let base = d.synced().clone();
        if let Some(e) = shared::entry(&base, &d.p, &who, at, &fmt) { shared::record(&mut d.p, e) }
    }
    let old = d.path.clone();
    d.write(&target)?;
    if old.as_deref() != Some(target.as_path()) { if let Some(o) = old { note_remove(a, &o) } }
    presence(a, k, true);
    Ok(note)
}

/// Writes (or, with the plan not shared or its notes off, removes) this copy's note of who has the plan
/// in tab `k` open; `fresh`: write it even when it was written within the hour.
fn presence(a: &mut App, k: usize, fresh: bool) {
    let Some(d) = docs(a).get(k).copied() else { return };
    let Some(path) = d.path.clone() else { return };
    if !(d.p.team.on && d.p.team.presence) { note_remove(a, &path); return }
    let t = now();
    let (since, seen) = a.team.notes.get(&path).copied().unwrap_or((t, t - chrono::Duration::hours(2)));
    if !fresh && (t - seen).num_minutes() < 60 { return }
    if a.team.token.is_empty() { a.team.token = datum_core::model::new_id()[..12].to_string() }
    let Ok((d, o)) = doc_opts(a, k) else { return };
    let name = planner(o, &d.p);
    let file = path.with_file_name(shared::note_file(&path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(), &a.team.token));
    let note = shared::Note { name, since: Some(since), seen: Some(t) };
    if doc::write_atomic(&file, serde_json::to_string(&note).unwrap_or_default().as_bytes()).is_ok() { a.team.notes.insert(path, (since, t)); }
}

/// Removes this copy's note beside plan file `path`.
fn note_remove(a: &mut App, path: &Path) {
    if a.team.notes.remove(path).is_none() { return }
    let name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let _ = std::fs::remove_file(path.with_file_name(shared::note_file(&name, &a.team.token)));
}

/// Removes the notes of plans no longer open (closed tabs), or of every plan (`all`, when quitting).
fn notes_tidy(a: &mut App, all: bool) {
    let open: Vec<PathBuf> = if all { vec![] } else { docs(a).iter().filter_map(|d| d.path.clone()).collect() };
    let gone: Vec<PathBuf> = a.team.notes.keys().filter(|p| !open.contains(p)).cloned().collect();
    for p in gone { note_remove(a, &p) }
}

/// The other copies of plan file `path` open now (their notes; left-over notes are ignored), and the
/// copies a cloud drive made of it when two computers saved at once.
fn beside(path: &Path, token: &str) -> (Vec<shared::Note>, Vec<String>) {
    let name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let (mut notes, mut copies) = (vec![], vec![]);
    let Ok(rd) = std::fs::read_dir(path.parent().unwrap_or(Path::new("."))) else { return (vec![], vec![]) };
    for e in rd.flatten().take(5000) {
        let f = e.file_name().to_string_lossy().into_owned();
        if let Some(t) = shared::note_token(&name, &f) {
            if e.metadata().is_ok_and(|m| m.len() < 4096) { if let Ok(s) = std::fs::read_to_string(e.path()) { notes.push((t.to_string(), s)) } }
        } else if shared::sync_copy(&name, &f) { copies.push(f) }
    }
    copies.sort();
    (shared::others(&notes, token, now()), copies)
}

/// The shown plan's file against this copy, for the window: "same", "gone", "unreadable", "other" or
/// "changed" (with who saved it since, from its history), whether it is shared, the other copies open
/// now and the cloud drive's conflict copies beside it.
#[derive(Serialize)]
struct DiskInfo { state: &'static str, file: String, by: Vec<String>, shared: bool, dirty: bool, here: Vec<shared::Note>, copies: Vec<String>, detail: String }

#[tauri::command]
fn disk_check(st: State<St>) -> DiskInfo { disk_check_in(&mut st.lock()) }
fn disk_check_in(a: &mut App) -> DiskInfo {
    let k = a.cur;
    presence(a, k, false);
    let token = a.team.token.clone();
    let d = &mut a.doc;
    let file = d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
    let (here, copies) = match &d.path { Some(p) if d.p.team.on => beside(p, &token), Some(p) => (vec![], beside(p, &token).1), None => (vec![], vec![]) };
    let (state, by, detail) = match d.disk() {
        shared::Disk::Same => ("same", vec![], String::new()),
        shared::Disk::Gone => ("gone", vec![], String::new()),
        shared::Disk::Unreadable(e) => ("unreadable", vec![], e),
        shared::Disk::Other(n) => ("other", vec![], n),
        shared::Disk::Changed(t) => { let by = shared::saved_by(d.synced(), &t); a.team.disk = Some((k, *t)); ("changed", by, String::new()) }
    };
    let d = &a.doc;
    DiskInfo { state, file, by, shared: d.p.team.on, dirty: d.dirty, here, copies, detail }
}

/// Compare: the changes between the plan as last read or written, this copy and the file on disk (or,
/// with `path`, a cloud drive's conflict copy beside it).
#[tauri::command]
fn disk_compare(st: State<St>, path: Option<String>) -> R<merge::ChangeSet> { guard(|| disk_compare_in(&mut st.lock(), path)) }
fn disk_compare_in(a: &mut App, path: Option<String>) -> R<merge::ChangeSet> {
    let k = a.cur;
    let theirs = match path {
        Some(f) => { let f = a.doc.path.as_ref().and_then(|p| p.parent()).ok_or("Save the plan first.")?.join(links::file_name(&f)); Doc::open(&f)?.p }
        None => match a.doc.disk() { shared::Disk::Changed(t) => *t, _ => return Err("The file on disk has not changed since this plan was read or saved.".into()) },
    };
    let set = shared::changes(a.doc.synced(), &a.doc.p, &theirs, &a.opts.date_fmt);
    a.team.disk = Some((k, theirs));
    Ok(set)
}

/// Takes the chosen changes of the version compared (key → true for theirs) as one Undo step; it is then
/// the starting point of the next comparison. `confirm`: the user confirmed changes to protected dates.
#[tauri::command]
fn disk_merge(st: State<St>, pick: std::collections::BTreeMap<String, bool>, confirm: bool) -> R<Out> { guard(|| { let mut a = st.lock(); disk_merge_in(&mut a, pick, confirm)?; Ok(out(&a)) }) }
fn disk_merge_in(a: &mut App, pick: std::collections::BTreeMap<String, bool>, confirm: bool) -> R<()> {
    let (k, theirs) = a.team.disk.take().ok_or("Compare the plan with the file on disk first.")?;
    if k != a.cur { return Err("Another plan is shown now: compare again.".into()) }
    let fmt = a.opts.date_fmt.clone();
    let base = a.doc.synced().clone();
    let op = Op::Revision(Box::new(merge::Take { base, theirs: theirs.clone(), map: vec![], pick, source: String::new(), date: None, keep: false, extra: true }));
    let op = if confirm { Op::Confirm(Box::new(op)) } else { op };
    if let Err(e) = a.doc.apply(op, &fmt) { a.team.disk = Some((k, theirs)); return Err(e) }
    // The file on disk now is what was compared, unless it changed again since: then the next save asks again.
    if matches!(a.doc.disk(), shared::Disk::Changed(ref t) if **t == theirs) { a.doc.took(theirs) }
    Ok(())
}

/// Reload: the version on disk replaces this copy (one Undo step brings this one back).
#[tauri::command]
fn disk_reload(st: State<St>) -> R<Out> {
    let mut a = st.lock();
    match a.doc.disk() {
        shared::Disk::Changed(t) => a.doc.reload(*t),
        shared::Disk::Same => {}
        _ => return Err("The file on disk cannot be read as this plan.".into()),
    }
    a.team.disk = None;
    Ok(out(&a))
}

/// Keep mine: the next save writes this copy over the version on disk.
#[tauri::command]
fn disk_keep(st: State<St>) -> R<Out> {
    let mut a = st.lock();
    if let shared::Disk::Unreadable(_) | shared::Disk::Other(_) = a.doc.disk() { return Err("The file on disk cannot be read as this plan: save this plan as a copy (File › Save As).".into()) }
    a.doc.stamp = a.doc.path.as_deref().and_then(doc::Stamp::of);
    a.team.disk = None;
    Ok(out(&a))
}

/// File › Info: shared plan mode on or off for the shown plan, and its note of who has it open.
#[tauri::command]
fn team_set(st: State<St>, on: bool, presence: bool) -> R<Out> {
    let mut a = st.lock();
    let fmt = a.opts.date_fmt.clone();
    a.doc.apply(Op::Team { on, presence }, &fmt)?;
    let k = a.cur;
    self::presence(&mut a, k, true);
    Ok(out(&a))
}

/// Who last changed each task of the shown plan since a day (yyyy-mm-dd), from its history.
#[tauri::command]
fn team_who(st: State<St>, since: String) -> R<shared::Who> {
    let d = chrono::NaiveDate::parse_from_str(&since, "%Y-%m-%d").map_err(|_| "Choose a date.")?;
    Ok(shared::who(&st.lock().doc.p, d))
}

/// One save in the shown plan's history with what it changed (`i` counts from the newest).
#[tauri::command]
fn team_entry(st: State<St>, i: usize) -> R<shared::Entry> {
    let a = st.lock();
    a.doc.p.team.log.iter().rev().nth(i).cloned().ok_or_else(|| "That save is not in the history.".into())
}

/// What changed from `old` (Was) to the plan shown (Now).
fn compare_with(a: &App, old: Project) -> record::Record {
    record::record(record::Was::Plan(&Calc::new(&old, &a.opts.date_fmt, today())), &calc(a))
}

/// Every plan in the workspace folder with its headline figures (portfolio view).
#[tauri::command]
async fn workspace(app: AppHandle, st: State<'_, St>, choose: bool) -> R<(String, Vec<datum_core::portfolio::Card>)> {
    let mut folder = st.lock().opts.workspace.clone();
    if choose || folder.is_empty() {
        let Some(d) = app.dialog().file().blocking_pick_folder().and_then(|f| f.into_path().ok()) else { return Ok((folder, vec![])) };
        folder = d.display().to_string();
        let mut a = st.lock();
        a.opts.workspace = folder.clone();
        if let Some(f) = options_file(&app) {
            let _ = doc::write_atomic(&f, serde_json::to_string(&a.opts).unwrap_or_default().as_bytes());
        }
    }
    let cards = workspace_cards(&st.lock(), &folder)?;
    Ok((folder, cards))
}

/// The portfolio's cards: every plan of a folder with its headline figures.
fn workspace_cards(a: &App, folder: &str) -> R<Vec<datum_core::portfolio::Card>> {
    let fmt = a.opts.date_fmt.clone();
    std::fs::read_dir(folder).map_err(|e| format!("Could not read {folder}: {e}"))?;
    let rel = |f: &Path| f.parent().and_then(|d| d.strip_prefix(folder).ok()).map(|d| d.display().to_string().replace(['\\', '/'], " › ")).unwrap_or_default();
    let cards = workspace_plans(a, folder).into_iter().map(|(f, d)| {
        let path = f.display().to_string();
        match d {
            Ok(p) => datum_core::portfolio::card(&p, &fmt, today(), path, rel(&f)),
            Err(e) => datum_core::portfolio::Card { path, folder: rel(&f), name: f.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), error: Some(e), ..Default::default() },
        }
    }).collect();
    Ok(cards)
}

/// The plans of the workspace folder (subfolders are the EPS levels), as open in a tab when they
/// are (with their unsaved changes), else as saved. At most 200.
fn workspace_plans(a: &App, folder: &str) -> Vec<(PathBuf, Result<Project, String>)> {
    fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for p in rd.filter_map(|e| e.ok().map(|e| e.path())) {
            if p.is_dir() && depth < 4 { walk(&p, depth + 1, out) }
            else if p.extension().is_some_and(|x| x == "dplan") && !p.to_string_lossy().ends_with(".backup.dplan") { out.push(p) }
        }
    }
    let mut files = vec![];
    walk(Path::new(folder), 0, &mut files);
    files.sort();
    files.truncate(200);
    let open = docs(a);
    files.into_iter().map(|f| {
        let mine = open.iter().find(|d| d.path.as_deref().is_some_and(|x| x == f));
        let p = match mine { Some(d) => Ok(d.p.clone()), None => Doc::open(&f).map(|d| d.p) };
        (f, p)
    }).collect()
}

/// The shared resource pool: every resource's work across the workspace's plans against its capacity.
#[derive(Serialize)]
struct PoolView { folder: String, pool: String, view: datum_core::portfolio::Pool }

#[tauri::command]
fn pool_view(st: State<St>, unit: String) -> R<PoolView> { pool_view_in(&st.lock(), unit) }
fn pool_view_in(a: &App, unit: String) -> R<PoolView> {
    let folder = a.opts.workspace.clone();
    if folder.is_empty() { return Err("Choose the workspace folder first (Portfolio › Choose folder…).".into()) }
    let plans: Vec<(PathBuf, Project)> = workspace_plans(a, &folder).into_iter().filter_map(|(f, p)| p.ok().map(|p| (f, p))).collect();
    let pool = plans.iter().find(|(f, _)| f.display().to_string() == a.opts.pool).map(|(_, p)| p);
    let list: Vec<(String, &Project)> = plans.iter().filter(|(f, _)| f.display().to_string() != a.opts.pool).map(|(_, p)| (p.name.clone(), p)).collect();
    let unit = if ["day", "week", "month"].contains(&unit.as_str()) { unit } else { "week".into() };
    Ok(PoolView { folder, pool: pool.map(|p| p.name.clone()).unwrap_or_default(), view: datum_core::portfolio::pool(&list, pool, &a.opts.date_fmt, today(), &unit) })
}

/// Chooses the plan whose resources are the pool (empty: none).
#[tauri::command]
fn set_pool(app: AppHandle, st: State<St>, path: String) -> R<()> { set_pool_in(&app, &mut st.lock(), path) }
fn set_pool_in(app: &AppHandle, a: &mut App, path: String) -> R<()> {
    a.opts.pool = path;
    if let Some(f) = options_file(app) { let _ = doc::write_atomic(&f, serde_json::to_string(&a.opts).unwrap_or_default().as_bytes()); }
    Ok(())
}

/// The plan shown takes the pool plan's resources (same names; `add` brings the others too).
#[tauri::command]
fn pool_take(st: State<St>, add: bool) -> R<(Out, String)> { pool_take_in(&mut st.lock(), add) }
fn pool_take_in(a: &mut App, add: bool) -> R<(Out, String)> {
    if a.opts.pool.is_empty() { return Err("Choose the pool plan first (Portfolio › Resource Pool).".into()) }
    let path = PathBuf::from(&a.opts.pool);
    if a.doc.path.as_deref() == Some(path.as_path()) { return Err("This plan is the pool.".into()) }
    let pool = docs(a).into_iter().find(|d| d.path.as_deref() == Some(path.as_path())).map(|d| d.p.clone()).map_or_else(|| Doc::open(&path).map(|d| d.p), Ok)?;
    let before = a.doc.p.resources.len();
    let fmt = a.opts.date_fmt.clone();
    let mut probe = a.doc.p.clone();
    let (up, _) = datum_core::portfolio::take(&mut probe, &pool.resources, &pool.calendars, add);
    a.doc.apply(Op::PoolTake { from: pool.resources.clone(), cals: pool.calendars.clone(), add }, &fmt)?;
    let added = a.doc.p.resources.len() - before;
    let who = if up == 1 { "1 resource takes".to_string() } else { format!("{up} resources take") };
    Ok((out(a), format!("{who} the pool's rates, units and calendars{}.", if added > 0 { format!("; {added} added from the pool") } else { String::new() })))
}

// The sheet commands work on the plan's live workbook (worked out only where something changed, with
// a time budget per recalculation) and run off the window's thread, so a long one never freezes it.

/// Trace Precedents (or Dependents) of a cell on sheet `k`: the ranges it reads (or the cells that read it).
#[tauri::command]
fn sheet_trace(st: State<St>, k: usize, cell: String, dependents: bool) -> Vec<String> {
    datum_core::sheetvis::trace(&st.lock().doc.p, k, &cell, dependents)
}

/// The data of every chart on sheet `k`, read from its ranges.
#[tauri::command(async)]
fn sheet_charts(st: State<St>, k: usize) -> Vec<datum_core::sheet::ChartData> {
    let a = st.lock();
    let out = a.doc.sheets().charts(&calc(&a), k);
    out
}

#[tauri::command(async)]
fn sheet_view(st: State<St>, k: usize) -> Option<datum_core::sheet::SheetOut> {
    let a = st.lock();
    let out = a.doc.sheets().view(&calc(&a), k);
    out
}

/// A value typed into a sheet cell against the cell's data validation: None when it may go in,
/// otherwise the message and whether it is only a warning.
#[tauri::command(async)]
fn sheet_check(st: State<St>, k: usize, cell: String, input: String) -> Option<(String, bool)> {
    let a = st.lock();
    let out = a.doc.sheets().check(&calc(&a), k, &cell, &input);
    out
}

/// What a sheet formula can name: functions (with signatures), the plan's names and table columns.
#[derive(serde::Serialize)]
struct SheetCatalog { functions: Vec<(&'static str, &'static str, &'static str, String)>, names: Vec<(String, String)>, tasks: Vec<String>, resources: Vec<&'static str>, documents: Vec<String>, transmittals: Vec<&'static str>, orders: Vec<String>, expediting: Vec<&'static str>, more: Vec<(&'static str, &'static str, Vec<&'static str>)> }

#[tauri::command]
fn sheet_catalog(st: State<St>) -> SheetCatalog {
    let a = st.lock();
    let c = calc(&a);
    SheetCatalog {
        functions: datum_core::sheet::functions(),
        names: datum_core::sheet::project_names(&c).into_iter().map(|(n, _, d)| (n.to_string(), d.to_string()))
            .chain(a.doc.p.names.iter().map(|n| (n.name.clone(), format!("{}{}", if n.comment.is_empty() { n.formula.clone() } else { format!("{} ({})", n.comment, n.formula) }, if n.sheet.is_empty() { String::new() } else { format!(" · {} only", n.sheet) })))).collect(),
        tasks: datum_core::sheet::task_columns(&c).into_iter().map(|x| x.1).collect(),
        resources: datum_core::sheet::RES_COLS.iter().map(|x| x.1).collect(),
        // The Document Register's tables, once it has documents.
        documents: if a.doc.p.documents.docs.is_empty() { vec![] } else { datum_core::regtable::DOC_COLS.iter().map(|x| x.1.to_string()).chain(a.doc.p.documents.columns.iter().map(|c| c.name.clone())).collect() },
        transmittals: if a.doc.p.documents.docs.is_empty() { vec![] } else { datum_core::regtable::LOG_COLS.iter().map(|x| x.1).collect() },
        orders: if a.doc.p.procurement.items.is_empty() { vec![] } else { datum_core::regtable::ORDER_COLS.iter().map(|x| x.1.to_string()).chain(a.doc.p.procurement.columns.iter().map(|c| c.name.clone())).collect() },
        expediting: if a.doc.p.procurement.items.is_empty() { vec![] } else { datum_core::regtable::NOTE_COLS.iter().map(|x| x.1).collect() },
        // The Contract Register's tables, once it has variations, notices, guarantees, invoices or obligations.
        more: { let k = &a.doc.p.contract; let mut v: Vec<(&'static str, &'static str, Vec<&'static str>)> = if k.variations.is_empty() && k.notices.is_empty() && k.guarantees.is_empty() && k.invoices.is_empty() && k.obligations.is_empty() { vec![] } else {
            datum_core::regtable::CONTRACT_TABLES.iter().map(|(n, about, cols)| (*n, *about, cols.iter().map(|x| x.1).collect())).collect() };
            // The budget's tables, once the plan has a budget.
            if !a.doc.p.budget.is_empty() { v.extend(datum_core::regtable::BUDGET_TABLES.iter().map(|(n, about, cols)| (*n, *about, cols.iter().map(|x| x.1).collect()))) }
            if !a.doc.p.issues.items.is_empty() { v.extend(datum_core::regtable::ISSUE_TABLES.iter().map(|(n, about, cols)| (*n, *about, cols.iter().map(|x| x.1).collect()))) }
            v.extend(datum_core::regtable::FIGURE_TABLES.iter().map(|(n, about, cols)| (*n, *about, cols.iter().map(|x| x.1).collect())));
            if !a.doc.p.locations.list.is_empty() { v.extend(datum_core::regtable::LOC_TABLES.iter().map(|(n, about, cols)| (*n, *about, cols.iter().map(|x| x.1).collect()))) }
            if a.doc.p.model4d.model.is_some() { v.extend(datum_core::regtable::MODEL4D_TABLES.iter().map(|(n, about, cols)| (*n, *about, cols.iter().map(|x| x.1).collect()))) }
            v },
    }
}

/// Dashboard tiles: each formula's result as a table of shown values (see `sheet::eval`).
#[tauri::command(async)]
fn dash_eval(st: State<St>, items: Vec<(String, String)>) -> Vec<Vec<Vec<datum_core::sheet::Shown>>> {
    let a = st.lock();
    let out = a.doc.sheets().eval(&calc(&a), &items[..items.len().min(200)]);
    out
}

/// A table copied from a web page (text/html) as cells: each one's text and sheet style.
#[tauri::command]
fn sheet_html(html: String) -> Vec<Vec<(String, String)>> {
    datum_core::sheetedit::html_table(&html)
}

/// Formulas moved by rows and columns, for fill and paste (relative references follow).
#[tauri::command]
fn formula_shift(items: Vec<(String, i64, i64)>) -> Vec<String> {
    items.iter().take(200_000).map(|(f, dr, dc)| datum_core::sheet::shift(f, *dr, *dc)).collect()
}

/// Saves every tab with unsaved changes (asking for a file name where a plan has none).
/// Returns None when a file name was not given.
#[tauri::command]
async fn save_all(app: AppHandle, st: State<'_, St>) -> R<Option<Out>> {
    let (n, back) = { let a = st.lock(); (a.others.len(), a.cur) };
    let r = save_each(&app, &st, n).await;
    // The window stays on the plan it showed.
    let mut a = st.lock();
    show_tab(&mut a, back);
    r.map(|done| done.then(|| out(&a)))
}

/// Saves every tab with unsaved changes; false when a file name was not given.
async fn save_each(app: &AppHandle, st: &State<'_, St>, n: usize) -> R<bool> {
    for k in 0..n {
        let (dirty, path, name) = {
            let mut a = st.lock();
            show_tab(&mut a, k);
            (a.doc.dirty, a.doc.path.clone(), a.doc.p.name.clone())
        };
        if !dirty { continue }
        let path = match path {
            Some(p) => p,
            None => match app.dialog().file().add_filter("Datum Plan", &["dplan"]).set_file_name(format!("{name}.dplan")).blocking_save_file() {
                Some(f) => f.into_path().map_err(|e| e.to_string())?,
                None => return Ok(false),
            },
        };
        { let mut a = st.lock(); let k = a.cur; save_doc(&mut a, k, &path)?; }
        remember(app, &path);
    }
    write_recovery(app, &st.lock());
    Ok(true)
}

/// The plans the open plans' links may point at: every open tab (with its unsaved changes) first,
/// then the files their links name next to each plan (read, not opened). Full paths; `links::resolve`
/// chooses among them (never by order).
fn link_set(a: &App) -> Vec<(String, Project)> {
    let ds = docs(a);
    let mut set: Vec<(String, Project)> = open_paths(&ds).into_iter().zip(ds.iter().map(|d| d.p.clone())).collect();
    for d in &ds {
        for x in d.p.tasks.iter().flat_map(|t| &t.ext) {
            let Some(f) = sub_path(d.path.as_deref(), &x.file).map(|f| f.display().to_string()) else { continue };
            if set.iter().any(|(g, _)| links::key(g) == links::key(&f)) { continue }
            if let Ok(o) = Doc::open(Path::new(&f)) { set.push((f, o.p)) }
        }
    }
    set
}

// ---------- a project: a master plan and its subplans ----------

/// Applies an edit to the plan in tab `k` (shown or not).
fn apply_at(a: &mut App, k: usize, op: Op) -> R<()> {
    let fmt = a.opts.date_fmt.clone();
    let d = if k == a.cur { &mut a.doc } else { a.others.get_mut(k).and_then(Option::as_mut).ok_or("That plan is not open.")? };
    d.apply(op, &fmt)
}

/// Saves the plan in tab `k` after a project change when it had no other unsaved changes, so the
/// master's list and a subplan's note of its master are not lost (other edits are never saved unasked).
fn save_if_clean(a: &mut App, k: usize, was_clean: bool) -> R<()> {
    let p = doc_at(a, k)?.path.clone();
    match (was_clean, p) { (true, Some(p)) => save_doc(a, k, &p).map(|_| ()), _ => Ok(()) }
}

/// The tab showing a file, if it is open.
fn tab_of(a: &App, file: &str) -> Option<usize> {
    let name = links::file_name(file).to_lowercase();
    docs(a).iter().position(|d| file_key(d).as_deref() == Some(name.as_str()))
}

/// A plan file another plan names: next to the master first (a copied project folder opens its own
/// files, in the same subfolders), else where it was saved. A network path (\\server\share) is only tried on the master's own server: a plan from someone
/// else must not make Windows connect, and sign in, to a server it names.
fn sub_path(master: Option<&Path>, file: &str) -> Option<PathBuf> {
    use std::path::{Component, Prefix};
    let server = |p: &Path| match p.components().next() { Some(Component::Prefix(x)) => match x.kind() { Prefix::UNC(s, _) | Prefix::VerbatimUNC(s, _) => Some(s.to_ascii_lowercase()), Prefix::Disk(_) | Prefix::VerbatimDisk(_) => None, _ => Some(Default::default()) }, _ => None };
    let saved = PathBuf::from(file);
    let saved = (server(&saved).is_none() || server(&saved) == master.and_then(server)).then_some(saved);
    // The saved path's last folders under the master's folder, the longest first: subs/X.dplan, then X.dplan.
    let parts: Vec<&str> = file.split(['/', '\\']).filter(|s| !s.is_empty() && !s.ends_with(':') && !matches!(*s, "." | "..")).collect();
    let parts = &parts;
    let near = master.and_then(Path::parent).into_iter().flat_map(|d| (0..parts.len()).map(move |k| d.join(parts[k..].iter().collect::<PathBuf>())));
    near.chain(saved).find(|p| p.is_file())
}

/// Project › Subplans › New Subplan: a new plan saved next to the master (same calendars and
/// currency), added to the master's list at position `at` and depth `level`, and shown in a tab.
#[tauri::command]
fn new_subplan(app: AppHandle, st: State<St>, name: String, level: u8, at: usize) -> R<Out> { new_subplan_in(&app, &mut st.lock(), name, level, at) }
fn new_subplan_in(app: &AppHandle, a: &mut App, name: String, level: u8, at: usize) -> R<Out> {
    if !a.doc.p.master.is_empty() { return Err(format!("“{}” is a subplan: show its master to add subplans.", a.doc.p.name)) }
    let here = a.doc.path.clone().ok_or("Save the master plan first, so its subplans can be saved next to it.")?;
    let clean = !a.doc.dirty;
    let folder = here.parent().ok_or("The master plan's folder was not found.")?.to_path_buf();
    let name = name.trim().chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect::<String>();
    let name = if name.is_empty() { "Subplan".to_string() } else { name };
    let mut path = folder.join(format!("{name}.dplan"));
    let mut n = 2;
    while path.exists() { path = folder.join(format!("{name} ({n}).dplan")); n += 1; }
    let m = &a.doc.p;
    let mut p = fresh(a, Project::new(&name, m.start));
    (p.calendars, p.calendar, p.currency, p.day_min) = (m.calendars.clone(), m.calendar.clone(), m.currency.clone(), m.day_min);
    p.master = links::file_name(&here.display().to_string()).to_string();
    p.setup_done = true;
    p.normalize();
    let mut d = Doc::new(p);
    d.save(&path)?;
    remember(app, &path);
    let mut list = a.doc.p.subplans.clone();
    list.insert(at.min(list.len()), datum_core::SubPlan { file: path.display().to_string(), name, level });
    let k = a.cur;
    apply_at(a, k, Op::Subplans { list })?;
    save_if_clean(a, k, clean)?;
    add_tab(a, d);
    Ok(out(a))
}

/// Project › Subplans › Add Existing: a saved plan becomes a subplan of the shown master.
#[tauri::command]
async fn add_subplan(app: AppHandle, st: State<'_, St>) -> R<Option<Out>> {
    if st.lock().doc.path.is_none() { return Err("Save the master plan first.".into()) }
    let Some(path) = pick(&app, "Datum Plan", &["dplan"]) else { return Ok(None) };
    Ok(Some(add_subplan_in(&app, &mut st.lock(), path)?))
}

/// A tab's right-click › Add to Project: the open plan in tab `k` becomes a subplan of the master in tab `master`.
#[tauri::command]
fn join_project(app: AppHandle, st: State<St>, master: usize, k: usize) -> R<Out> {
    let mut a = st.lock();
    let path = docs(&a).get(k).and_then(|d| d.path.clone()).ok_or("Save this plan first: a subplan is kept as its own file.")?;
    if master >= docs(&a).len() { return Err("That master plan is not open.".into()) }
    show_tab(&mut a, master);
    add_subplan_in(&app, &mut a, path)
}

/// A saved plan becomes a subplan of the shown master (the window's picker or the AI Link).
fn add_subplan_in(app: &AppHandle, a: &mut App, path: PathBuf) -> R<Out> {
    let here = a.doc.path.clone().ok_or("Save the master plan first.")?;
    if !a.doc.p.master.is_empty() { return Err(format!("“{}” is a subplan: show its master to add subplans.", a.doc.p.name)) }
    if path == here { return Err("A plan cannot be its own subplan.".into()) }
    let master = links::file_name(&here.display().to_string()).to_string();
    let k = match tab_of(a, &path.display().to_string()) {
        Some(k) => k,
        None => {
            let d = Doc::open(&path)?;
            add_tab(a, d);
            let k = a.cur;
            if let Some(m) = tab_of(a, &here.display().to_string()) { show_tab(a, m) }
            k
        }
    };
    let sub = docs(a)[k];
    if !sub.p.subplans.is_empty() { return Err(format!("“{}” is a master plan itself; a project has one master.", sub.p.name)) }
    // One master per subplan: take it out of its own master's project first.
    if !sub.p.master.is_empty() && !sub.p.master.eq_ignore_ascii_case(&master) { return Err(format!("“{}” is already a subplan of {}; remove it from that project first.", sub.p.name, sub.p.master)) }
    let item = datum_core::SubPlan { file: path.display().to_string(), name: sub.p.name.clone(), level: 0 };
    let sub_clean = !sub.dirty;
    apply_at(a, k, Op::Master { file: master })?;
    save_if_clean(a, k, sub_clean)?;
    let mut list = a.doc.p.subplans.clone();
    list.push(item);
    let m = a.cur;
    let clean = !a.doc.dirty;
    apply_at(a, m, Op::Subplans { list })?;
    save_if_clean(a, m, clean)?;
    regroup(a);
    remember(app, &path);
    Ok(out(a))
}

/// Takes a plan out of the shown master's project (its file stays as it is; an open one forgets its master).
#[tauri::command]
fn remove_subplan(st: State<St>, file: String) -> R<Out> { remove_subplan_in(&mut st.lock(), file) }
fn remove_subplan_in(a: &mut App, file: String) -> R<Out> {
    let key = links::file_name(&file).to_lowercase();
    let list: Vec<_> = a.doc.p.subplans.iter().filter(|s| links::file_name(&s.file).to_lowercase() != key).cloned().collect();
    let m = a.cur;
    apply_at(a, m, Op::Subplans { list })?;
    if let Some(k) = tab_of(a, &file).filter(|&k| k != m) { apply_at(a, k, Op::Master { file: String::new() })? }
    regroup(a);
    Ok(out(a))
}

/// Opens every subplan of the shown master that is not open yet (the master stays shown); says which were not found.
#[tauri::command]
fn open_subplans(app: AppHandle, st: State<St>) -> (Out, Vec<String>) { open_subplans_in(&app, &mut st.lock()) }
fn open_subplans_in(app: &AppHandle, a: &mut App) -> (Out, Vec<String>) {
    let here = a.doc.path.clone();
    let list = a.doc.p.subplans.clone();
    let mut missing = vec![];
    for sp in &list {
        if tab_of(a, &sp.file).is_some() { continue }
        match sub_path(here.as_deref(), &sp.file).map(|p| Doc::open(&p).map(|d| (p, d))) {
            Some(Ok((p, d))) => { remember(app, &p); add_tab(a, d) }
            _ => missing.push(sp.name.clone()),
        }
    }
    if let Some(m) = here.as_ref().and_then(|h| tab_of(a, &h.display().to_string())) { show_tab(a, m) }
    (out(a), missing)
}

/// Closes several tabs at once (the window asks about unsaved changes first): a project's tabs.
#[tauri::command]
fn close_tabs(app: AppHandle, st: State<St>, ks: Vec<usize>) -> Out {
    let mut a = st.lock();
    let mut ks = ks;
    ks.sort_unstable();
    ks.dedup();
    for &k in ks.iter().rev() {
        if k >= a.others.len() { continue }
        if a.others.len() == 1 { a.doc = Doc::new(Project::new("Project1", today())); break }
        if k == a.cur { let next = if k + 1 < a.others.len() { k + 1 } else { k - 1 }; show_tab(&mut a, next) }
        a.others.remove(k);
        if a.cur > k { a.cur -= 1 }
    }
    notes_tidy(&mut a, false);
    write_recovery(&app, &a);
    out(&a)
}

/// The shown master's subplans with what their files say now: found, open, dates and progress.
#[derive(Serialize)]
struct SubRow { file: String, name: String, level: u8, found: bool, open: bool, tab: i64, start: i64, finish: i64, pct: f64, tasks: usize }

#[tauri::command]
fn subplan_rows(st: State<St>) -> Vec<SubRow> { subplan_rows_in(&st.lock()) }
fn subplan_rows_in(a: &App) -> Vec<SubRow> {
    let here = a.doc.path.clone();
    a.doc.p.subplans.iter().map(|sp| {
        let tab = tab_of(a, &sp.file);
        let p = match tab { Some(k) => Some(docs(a)[k].p.clone()), None => sub_path(here.as_deref(), &sp.file).and_then(|p| Doc::open(&p).ok()).map(|d| d.p) };
        let mut row = SubRow { file: sp.file.clone(), name: sp.name.clone(), level: sp.level, found: p.is_some(), open: tab.is_some(), tab: tab.map_or(-1, |k| k as i64), start: 0, finish: 0, pct: 0.0, tasks: 0 };
        if let Some(p) = p {
            row.name = p.name.clone();
            // The subplan's own project figure (as its project row and the combined view show it).
            let c = Calc::new(&p, &a.opts.date_fmt, today());
            if c.error.is_none() {
                let s = &c.s;
                (row.start, row.finish, row.tasks) = (s.start, s.finish, (0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i]).count());
                row.pct = c.summary().pct;
            }
        }
        row
    }).collect()
}

/// Where a task's links lead: the tasks it waits for in other plans ("in") and the tasks in other
/// open plans that wait for it ("out"), for "Go to" in the window.
#[derive(Serialize)]
struct LinkGo { dir: &'static str, label: String, file: String, uid: u32, moved: bool }

#[tauri::command]
fn link_go(st: State<St>, uid: u32) -> Vec<LinkGo> {
    let a = st.lock();
    let Some(i) = a.doc.p.idx(uid) else { return vec![] };
    let moved = link_status(&a).swap_remove(a.cur).contains(&uid);
    let ds = docs(&a);
    // a link to an open plan goes to that very tab (by its full path), never to another file of the same name
    let paths = open_paths(&ds);
    let cands: Vec<(&str, &str)> = paths.iter().zip(&ds).map(|(f, d)| (f.as_str(), d.p.id.as_str())).collect();
    let mut v: Vec<LinkGo> = a.doc.p.tasks[i].ext.iter().map(|x| {
        let file = links::resolve(x, &paths[a.cur], &cands).ok().filter(|&j| !paths[j].is_empty()).map_or_else(|| x.file.clone(), |j| paths[j].clone());
        LinkGo { dir: "in", label: links::label(x, a.doc.p.day_min), file, uid: x.uid, moved }
    }).collect();
    for (k, label, other) in waited_on(&a).remove(&uid).unwrap_or_default() {
        let file = ds[k].path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        v.push(LinkGo { dir: "out", label, file, uid: other, moved: false });
    }
    v
}

/// File › Print › Save as PDF: asks where, then writes the pages the window has laid out for
/// printing straight to that file (Windows); returns the path, None when cancelled.
#[tauri::command]
async fn save_pdf(app: AppHandle, window: tauri::WebviewWindow, name: String, w_mm: f64, h_mm: f64, margins: [f64; 4]) -> R<Option<String>> {
    if cfg!(not(windows)) { return Err("native-pdf-unavailable".into()) }
    let name: String = name.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
    let Some(path) = app.dialog().file().add_filter("PDF", &["pdf"]).set_file_name(format!("{}.pdf", name.trim())).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    pdf::write(&window, &path, w_mm, h_mm, margins.map(|m| m.clamp(0.0, 60.0))).await?;
    Ok(Some(path.display().to_string()))
}

/// Shows the plan a link points at (its tab, or opened from its file next to this plan); the
/// window then selects the task.
#[tauri::command]
fn goto_link(app: AppHandle, st: State<St>, file: String) -> R<Out> {
    let mut a = st.lock();
    let name = links::file_name(&file).to_lowercase();
    let exact = |d: &&Doc| d.path.as_ref().is_some_and(|p| links::key(&p.display().to_string()) == links::key(&file));
    let same = |d: &&Doc| d.path.as_ref().is_some_and(|p| p.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase() == name));
    // the exact file's tab; else the one tab of that name (never a choice between several)
    let ds = docs(&a);
    let named: Vec<usize> = (0..ds.len()).filter(|&k| same(&ds[k])).collect();
    let pick = (0..ds.len()).find(|&k| exact(&ds[k])).or(if named.len() == 1 { Some(named[0]) } else { None });
    drop(ds);
    if let Some(k) = pick {
        show_tab(&mut a, k);
        return Ok(out(&a));
    }
    let path = sub_path(a.doc.path.as_deref(), &file).ok_or_else(|| format!("“{}” was not found, where it was or next to this plan.", links::file_name(&file)))?;
    let d = Doc::open(&path)?;
    remember(&app, &path);
    add_tab(&mut a, d);
    Ok(out(&a))
}

/// Link to Plan › Browse: a saved plan that is not open, read (not opened) to pick a task.
#[tauri::command]
async fn link_target_file(app: AppHandle) -> R<Option<Target>> {
    let Some(path) = pick(&app, "Datum Plan", &["dplan"]) else { return Ok(None) };
    let d = Doc::open(&path)?;
    Ok(Some(target(-1, &d)))
}

fn target(tab: i64, d: &Doc) -> Target {
    let s = datum_core::sched::schedule(&d.p).ok();
    let tasks = d.p.tasks.iter().enumerate().map(|(i, t)| (t.uid, t.code.clone(), t.name.clone(), t.level, s.as_ref().is_some_and(|s| s.summary[i]), s.as_ref().map_or(0, |s| s.es[i]), s.as_ref().map_or(0, |s| s.ef[i]))).collect();
    Target { tab, name: d.p.name.clone(), path: d.path.as_ref().map(|p| p.display().to_string()), tasks }
}

/// The other open plans and their tasks, to link to (plans must be saved, so the link knows the file).
#[derive(Serialize)]
struct Target { tab: i64, name: String, path: Option<String>, tasks: Vec<(u32, String, String, u8, bool, i64, i64)> }

#[tauri::command]
fn link_targets(st: State<St>) -> Vec<Target> {
    let a = st.lock();
    docs(&a).into_iter().enumerate().filter(|(k, _)| *k != a.cur).map(|(tab, d)| target(tab as i64, d)).collect()
}

/// Every link of the shown plan to other plans, and whether the other plan has moved since.
#[tauri::command]
fn link_states(st: State<St>) -> Vec<links::LinkState> { link_states_in(&st.lock()) }
fn link_states_in(a: &App) -> Vec<links::LinkState> {
    let here = a.doc.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
    links::states_in(&a.doc.p, &here, &link_set(a))
}

/// One link that Update Links would change, or cannot follow: the dates before and after, the file
/// it follows, and (when it cannot tell) the files that could be it.
#[derive(Serialize)]
struct LinkChange { tab: usize, plan: String, uid: u32, k: usize, task: String, label: String, from: (i64, i64), to: (i64, i64), source: String, stale: bool, why: String, cands: Vec<String>,
    /// % complete before and after, for a task that takes its progress from the other plan.
    pct: Option<(f64, f64)> }

/// What Update Links would do, without changing anything: every link whose dates would move, and
/// every link it cannot follow (kept on its last dates, marked stale).
#[tauri::command]
fn links_preview(st: State<St>, all: bool) -> R<(Vec<LinkChange>, Vec<String>)> { let a = st.lock(); let set = link_set(&a); Ok((links_preview_in(&a, all)?, links::loops(&set).into_iter().chain(links::status_dates(&set)).collect())) }
fn links_preview_in(a: &App, all: bool) -> R<Vec<LinkChange>> {
    let ds = docs(a);
    let mut set = link_set(a);
    let (_, missing) = links::update_all(&mut set)?;
    let cands: Vec<(&str, &str)> = set.iter().map(|(f, p)| (f.as_str(), p.id.as_str())).collect();
    let mut out = vec![];
    for k in (0..ds.len()).filter(|&k| all || k == a.cur) {
        for (t, n) in ds[k].p.tasks.iter().zip(&set[k].1.tasks) {
            let pct = (t.pct != n.pct).then_some((t.pct, n.pct));
            for (j, (o, x)) in t.ext.iter().zip(&n.ext).enumerate() {
                if o == x && !x.stale && (pct.is_none() || j > 0) { continue }
                let r = links::resolve(x, &set[k].0, &cands);
                let why = if x.stale { missing.iter().find(|m| m.starts_with(&format!("{}: ", t.name))).map_or_else(String::new, |m| m[t.name.len() + 2..].to_string()) } else { String::new() };
                out.push(LinkChange { tab: k, plan: ds[k].p.name.clone(), uid: t.uid, k: j, task: t.name.clone(), label: links::label(o, ds[k].p.day_min), from: (o.start, o.finish), to: (x.start, x.finish),
                    source: r.as_ref().map_or_else(|_| String::new(), |&i| set[i].0.clone()), stale: x.stale, why, cands: r.err().unwrap_or_default().iter().map(|&i| set[i].0.clone()).collect(), pct: if j == 0 { pct } else { None } });
            }
        }
    }
    Ok(out)
}

/// Points link `k` of task `uid` in tab `tab` at the plan in `path` (chosen among the files that could
/// be it): the link remembers that file and that plan's identity.
#[tauri::command]
fn relink(st: State<St>, tab: usize, uid: u32, k: usize, path: String) -> R<Out> {
    let mut a = st.lock();
    let id = match docs(&a).iter().find(|d| d.path.as_ref().is_some_and(|p| links::key(&p.display().to_string()) == links::key(&path))) {
        Some(d) => d.p.id.clone(),
        None => Doc::open(Path::new(&path))?.p.id,
    };
    let d = *docs(&a).get(tab).ok_or("That plan is not open.")?;
    let i = d.p.idx(uid).ok_or("That task is no longer in the plan.")?;
    let mut list = d.p.tasks[i].ext.clone();
    let x = list.get_mut(k).ok_or("That link is no longer there.")?;
    (x.file, x.pid) = (path, id);
    apply_at(&mut a, tab, Op::ExtSet { uid, links: list })?;
    Ok(out(&a))
}

/// Brings links up to date: the shown plan (`all` false) or every open plan. Plans that are not
/// open are read from their files (and left unchanged). Plans may link both ways; the dates are
/// passed round until they settle.
#[tauri::command]
fn update_links(st: State<St>, all: bool) -> R<(Out, String)> { update_links_in(&mut st.lock(), all) }
fn update_links_in(a: &mut App, all: bool) -> R<(Out, String)> {
    // Plans are told apart by their full path (two folders may hold plans of the same name).
    let open: Vec<(String, Project)> = docs(a).iter().map(|d| (String::new(), d.p.clone())).collect();
    // The open plans first (in tab order), then the closed plans they link to.
    let mut set = link_set(a);
    let (passes, missing) = links::update_all(&mut set)?;
    let mut changed = 0;
    for k in 0..open.len() {
        if !all && k != a.cur { continue }
        let new = &set[k].1;
        // The links' dates, and the progress a task that mirrors another took from it.
        let ops: Vec<Op> = new.tasks.iter().zip(&open[k].1.tasks).flat_map(|(n, o)| {
            let ext = (n.ext != o.ext).then(|| Op::ExtSet { uid: n.uid, links: n.ext.clone() });
            let prog = ((n.pct, n.act_start, n.act_finish, n.ext_work, n.ext_planned) != (o.pct, o.act_start, o.act_finish, o.ext_work, o.ext_planned))
                .then_some(Op::LinkProgress { uid: n.uid, pct: n.pct, astart: n.act_start, afinish: n.act_finish, work: n.ext_work, planned: n.ext_planned });
            ext.into_iter().chain(prog)
        }).collect();
        if ops.is_empty() { continue }
        changed += ops.len();
        let fmt = a.opts.date_fmt.clone();
        let d = if k == a.cur { &mut a.doc } else { match a.others[k].as_mut() { Some(d) => d, None => continue } };
        d.apply(Op::Batch(ops), &fmt)?;
    }
    let total: usize = open.iter().enumerate().filter(|(k, _)| all || *k == a.cur).map(|(_, (_, p))| p.tasks.iter().map(|t| t.ext.len()).sum::<usize>()).sum();
    let msg = if total == 0 { "This plan has no links to other plans yet.".to_string() }
        else if changed == 0 { format!("All {total} links are up to date.") }
        else { format!("Updated {changed} {} ({passes} {}).", if changed == 1 { "task's links" } else { "tasks' links" }, if passes == 1 { "pass" } else { "passes" }) };
    let msg = if missing.is_empty() { msg } else { format!("{msg} Not found: {}.", missing.join("; ")) };
    let loops: Vec<String> = links::loops(&set).into_iter().chain(links::status_dates(&set)).collect();
    let msg = if loops.is_empty() { msg } else { format!("{msg} {}", loops.join(" ")) };
    Ok((out(a), msg))
}

/// File › New › Tutorial: a small fit-out that uses every view, with a note on each (unsaved, in a new tab).
#[tauri::command]
fn tutorial_example(st: State<St>) -> Out {
    let mut a = st.lock();
    let mut p = fresh(&a, datum_core::tutorial::tutorial(today()));
    p.setup_done = true;
    add_tab(&mut a, Doc::new(p));
    out(&a)
}

/// File › New › Example: a main schedule and three linked subplans, saved in a new folder and opened in tabs.
#[tauri::command]
async fn linked_example(app: AppHandle, st: State<'_, St>) -> R<Option<Out>> {
    let Some(base) = app.dialog().file().blocking_pick_folder().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let mut folder = base.join("Compressor Station Expansion");
    let mut n = 2;
    while folder.exists() { folder = base.join(format!("Compressor Station Expansion ({n})")); n += 1; }
    std::fs::create_dir_all(&folder).map_err(|e| format!("Could not make the folder: {e}"))?;
    let plans = datum_core::templates::linked_example(next_monday());
    let mut a = st.lock();
    let mut first = None;
    for (f, p) in plans {
        let path = folder.join(&f);
        let p = fresh(&a, p);
        let mut d = Doc::new(p);
        d.save(&path)?;
        remember(&app, &path);
        add_tab(&mut a, d);
        first.get_or_insert(a.cur);
    }
    if let Some(k) = first { show_tab(&mut a, k) }
    Ok(Some(out(&a)))
}

/// Report packs (datum_core::pack): the catalogue, looks and templates; a pack built for the preview; and a pack written as a presentation.
#[tauri::command]
fn pack_catalogue() -> datum_core::pack::Catalogue { datum_core::pack::catalogue() }
#[tauri::command]
fn pack_build(st: State<St>, pack: datum_core::pack::Pack) -> datum_core::pack::Deck { datum_core::pack::build(&calc(&st.lock()), &pack) }
/// Writes the pack in each of its outputs (presentation .pptx, document .docx): one save dialog for the
/// first, the others beside it under the same name; `words` are the window's words for titles and labels.
#[tauri::command]
async fn pack_export(app: AppHandle, st: State<'_, St>, pack: datum_core::pack::Pack, words: std::collections::HashMap<String, String>) -> R<Option<Vec<String>>> {
    let mut deck = datum_core::pack::build(&calc(&st.lock()), &pack);
    deck.translate(&words);
    let name = format!("{} - {}", deck.project, pack.name).replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
    let outs: Vec<&str> = if pack.out.is_empty() { vec!["pptx"] } else { pack.out.iter().map(String::as_str).collect() };
    let first = outs[0];
    let Some(path) = app.dialog().file().add_filter(if first == "docx" { "Document" } else { "Presentation" }, &[first]).set_file_name(format!("{name}.{first}")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let mut saved = vec![];
    for o in outs {
        let p = path.with_extension(o);
        if o == "docx" { io::docx::save(&p, &deck)? } else { io::pptx::save(&p, &deck)? }
        saved.push(p.display().to_string());
    }
    Ok(Some(saved))
}
/// A ready request to draft a narrative box: the facts as text for any assistant, or (`linked`, the AI Link on) a short one naming its tools.
#[tauri::command]
fn pack_request(st: State<St>, pack: String, key: String, linked: bool) -> R<String> {
    let a = st.lock();
    let (k, n) = datum_core::pack::narr::find(&a.doc.p, &pack, &key)?;
    Ok(datum_core::pack::narr::request(&calc(&a), k, n, linked))
}

// ---------- report templates (datum_core::pack::tpl): .dpack files in the user's folder and a shared one ----------

/// The user's own template folder (local app data), made when first needed.
fn my_templates(app: &AppHandle) -> Option<PathBuf> { let d = dir(app, true)?.join("templates"); std::fs::create_dir_all(&d).ok()?; Some(d) }

/// The template gallery: the user's own templates, the shared folder's (marked shared), and a quiet
/// note when the shared folder cannot be read (never an error).
#[derive(Serialize)]
struct Gallery { mine: Vec<datum_core::pack::tpl::Entry>, shared: Vec<datum_core::pack::tpl::Entry>, shared_dir: String, note: String }

fn entries(folder: &Path, shared: bool) -> std::io::Result<Vec<datum_core::pack::tpl::Entry>> {
    let mut out = vec![];
    for f in std::fs::read_dir(folder)?.flatten().map(|e| e.path()).filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case(datum_core::pack::tpl::EXT))).take(500) {
        let Ok(t) = std::fs::File::open(&f).map_err(|e| e.to_string()).and_then(|r| datum_core::pack::tpl::read(std::io::BufReader::new(r), false)) else { continue };
        out.push(datum_core::pack::tpl::Entry { path: f.display().to_string(), name: t.name, about: t.about, look: t.pack.look, items: t.pack.items.len(), styles: t.pack.styles.into_iter().map(|s| s.file).collect(), shared });
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    Ok(out)
}

#[tauri::command]
async fn pack_templates(app: AppHandle, st: State<'_, St>) -> R<Gallery> {
    let shared_dir = st.lock().opts.pack_shared.clone();
    let mine = my_templates(&app).and_then(|d| entries(&d, false).ok()).unwrap_or_default();
    let (shared, note) = if shared_dir.is_empty() { (vec![], String::new()) } else {
        match entries(Path::new(&shared_dir), true) { Ok(v) => (v, String::new()), Err(_) => (vec![], format!("The shared template folder cannot be reached now: {shared_dir}")) } // i18n
    };
    Ok(Gallery { mine, shared, shared_dir, note })
}

/// Saves the plan's pack `pack` as a template named `name` in the user's folder (or the shared one).
/// An existing file is replaced only with `replace` (else None: the window asks first).
#[tauri::command]
async fn pack_template_save(app: AppHandle, st: State<'_, St>, pack: String, name: String, about: String, shared: bool, replace: bool) -> R<Option<String>> {
    let (k, shared_dir) = { let a = st.lock(); (a.doc.p.packs.iter().find(|k| k.name.eq_ignore_ascii_case(&pack)).cloned().ok_or("Save the report pack first.")?, a.opts.pack_shared.clone()) };
    let folder = if shared { if shared_dir.is_empty() { return Err("Choose a shared template folder in Options first.".into()) } PathBuf::from(shared_dir) } else { my_templates(&app).ok_or("The template folder cannot be made.")? };
    let f = folder.join(datum_core::pack::tpl::file_name(&name));
    if f.exists() && !replace { return Ok(None) }
    let b = datum_core::pack::tpl::write(&name, &about, &k)?;
    doc::write_atomic(&f, &b).map_err(|e| format!("Could not save {}: {e}", f.display()))?;
    Ok(Some(f.display().to_string()))
}

/// A new pack in the plan from a template file (its style files with it), one Undo step; gives its name.
#[tauri::command]
fn pack_template_use(st: State<St>, path: String) -> R<(Out, String)> {
    let t = datum_core::pack::tpl::read(std::fs::File::open(&path).map_err(|e| format!("Could not open {path}: {e}"))?, true)?;
    let mut a = st.lock();
    let mut name = t.name.clone();
    for n in 2.. { if !a.doc.p.packs.iter().any(|k| k.name.eq_ignore_ascii_case(&name)) { break } name = format!("{} {n}", t.name) }
    let fmt = a.opts.date_fmt.clone();
    a.doc.apply(Op::Pack { old: None, pack: Some(datum_core::pack::tpl::pack_of(&t, &name)) }, &fmt)?;
    Ok((out(&a), name))
}

/// Renames (with `name`) or deletes one of the user's own templates; shared ones are not changed here.
#[tauri::command]
fn pack_template_edit(app: AppHandle, path: String, name: Option<String>) -> R<()> {
    let mine = my_templates(&app).ok_or("The template folder cannot be found.")?;
    let f = PathBuf::from(&path);
    if f.parent().and_then(|p| p.canonicalize().ok()) != mine.canonicalize().ok() { return Err("Only your own templates can be renamed or deleted here.".into()) }
    let Some(name) = name else { return std::fs::remove_file(&f).map_err(|e| e.to_string()) };
    let mut t = datum_core::pack::tpl::read(std::fs::File::open(&f).map_err(|e| e.to_string())?, true)?;
    t.name = name.trim().into();
    let to = mine.join(datum_core::pack::tpl::file_name(&t.name));
    if to != f && to.exists() { return Err(format!("A template is already called {}.", t.name)) }
    doc::write_atomic(&to, &datum_core::pack::tpl::write(&t.name, &t.about, &t.pack)?).map_err(|e| e.to_string())?;
    if to != f { let _ = std::fs::remove_file(&f); }
    Ok(())
}

/// Chooses a company style file (a presentation .pptx/.potx or a document .docx/.dotx) for the saved
/// pack `pack` (one Undo step); `remove` takes that kind away instead.
#[tauri::command]
async fn pack_style_file(app: AppHandle, st: State<'_, St>, pack: String, kind: String, remove: bool) -> R<Option<Out>> {
    let (file, data) = if remove { (String::new(), String::new()) } else {
        let exts: &[&str] = if kind == "docx" { &["docx", "dotx"] } else { &["pptx", "potx"] };
        let Some(f) = app.dialog().file().add_filter(if kind == "docx" { "Document" } else { "Presentation" }, exts).blocking_pick_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
        let b = std::fs::read(&f).map_err(|e| format!("Could not read {}: {e}", f.display()))?;
        if b.len() > 12 << 20 { return Err("That template is too large; choose one under 12 MB.".into()) }
        (f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), datum_core::io::sheetbook::base64(&b))
    };
    let mut a = st.lock();
    let fmt = a.opts.date_fmt.clone();
    a.doc.apply(Op::PackStyle { pack, kind, file, data }, &fmt)?;
    Ok(Some(out(&a)))
}

/// Chooses (or with `clear`, forgets) the shared template folder.
#[tauri::command]
async fn pack_shared_folder(app: AppHandle, st: State<'_, St>, clear: bool) -> R<String> {
    let folder = if clear { String::new() } else {
        let Some(d) = app.dialog().file().blocking_pick_folder().and_then(|f| f.into_path().ok()) else { return Ok(st.lock().opts.pack_shared.clone()) };
        d.display().to_string()
    };
    let mut a = st.lock();
    a.opts.pack_shared = folder.clone();
    if let Some(f) = options_file(&app) { let _ = doc::write_atomic(&f, serde_json::to_string(&a.opts).unwrap_or_default().as_bytes()); }
    Ok(folder)
}

#[tauri::command]
fn scurve(st: State<St>, unit: String, how: String, scope: Option<u32>) -> report::SCurve {
    report::scurve(&calc(&st.lock()), &unit, &how, scope)
}

/// The S-curve as a workbook: a Weekly and a Monthly sheet, each with its table and a native chart.
#[tauri::command]
async fn export_scurve(app: AppHandle, st: State<'_, St>, how: String, scope: Option<u32>, style: io::scurve_book::ScStyle) -> R<Option<String>> {
    let curves: Vec<(String, report::SCurve, String)> = {
        let a = st.lock();
        let c = calc(&a);
        vec![("Weekly".into(), report::scurve(&c, "week", &how, scope), "week".into()), ("Monthly".into(), report::scurve(&c, "month", &how, scope), "month".into())]
    };
    let name = curves[0].1.name.clone();
    let Some(path) = app.dialog().file().add_filter("Workbook", &["xlsx"]).set_file_name(format!("{name} - S-Curve.xlsx")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    io::scurve_book::write(&path, &curves, &style)?;
    Ok(Some(path.display().to_string()))
}

/// The S-curve's table as a sheet for the plan (the window adds it, or refreshes the one already there).
#[tauri::command]
fn scurve_sheet(st: State<St>, unit: String, how: String, scope: Option<u32>, style: io::scurve_book::ScStyle) -> datum_core::SheetData {
    let c = report::scurve(&calc(&st.lock()), &unit, &how, scope);
    io::scurve_book::sheet(if unit == "month" { "S-Curve Monthly" } else { "S-Curve Weekly" }, &c, &style)
}

/// The words of the plan (tasks and sheets) the dictionary does not know, with suggestions.
#[tauri::command]
fn spell_check(st: State<St>, lang: String, own: Vec<String>) -> Vec<datum_core::spell::Issue> {
    datum_core::spell::check(&st.lock().doc.p, &lang, &own)
}

/// AI Link › save_view_pdf: the window has laid the pages out; writes them to the file the assistant
/// asked for (and to no other), or passes on why it could not.
#[tauri::command]
async fn ai_pdf(window: tauri::WebviewWindow, path: String, w_mm: f64, h_mm: f64, margins: [f64; 4], error: Option<String>) -> R<()> {
    let p = PathBuf::from(&path);
    if !ai::pdf_asked(&p) { return Err("No PDF was asked for.".into()) }
    let r = match error { Some(e) => Err(e), None => pdf::write(&window, &p, w_mm, h_mm, margins.map(|m| m.clamp(0.0, 60.0))).await };
    ai::pdf_done(&p, r.clone());
    r
}

/// AI Link: its state, the path Claude needs and whether Claude Desktop knows Datum Plan.
#[tauri::command]
fn ai_info() -> serde_json::Value { ai::info() }

/// Switches the AI Link on or off (remembered for the next start).
#[tauri::command]
fn ai_link(app: AppHandle, st: State<St>, on: bool) -> R<serde_json::Value> {
    if on { ai::start(&app)? } else { ai::stop() }
    let mut a = st.lock();
    a.opts.ai_link = on;
    if let Some(f) = options_file(&app) { let _ = doc::write_atomic(&f, serde_json::to_string(&a.opts).unwrap_or_default().as_bytes()); }
    Ok(ai::info())
}

/// Adds Datum Plan to Claude Desktop's settings.
#[tauri::command]
fn ai_setup_claude() -> R<String> { ai::setup_claude() }

/// The window says what it shows (view, table, filter…), for the assistant's get_view.
#[tauri::command]
fn ai_view_state(state: serde_json::Value) { ai::view_state(state) }

/// Task Path: where each task stands to the selected one (2 driving predecessor, 3 predecessor,
/// 4 driven successor, 5 successor), for the tasks on its path only.
#[tauri::command]
fn task_path(st: State<St>, uid: u32) -> R<Vec<(u32, u8)>> {
    let a = st.lock();
    let p = &a.doc.p;
    let i = p.idx(uid).ok_or("That task no longer exists.")?;
    let s = datum_core::sched::schedule(p)?;
    Ok(datum_core::sched::task_path(&s, i).into_iter().enumerate().filter(|x| x.1 > 1).map(|(j, k)| (p.tasks[j].uid, k)).collect())
}

/// Add to Claude: makes `Datum Plan.mcpb` in Downloads and opens it, so Claude Desktop shows Install.
/// Without a program for .mcpb files, shows the file in its folder to drag onto Claude instead.
#[tauri::command]
fn ai_add_to_claude(app: AppHandle) -> R<serde_json::Value> {
    let dir = app.path().download_dir().ok().or_else(ai::settings_dir).ok_or("No folder for the extension file.")?;
    let f = ai::extension(&dir)?;
    #[cfg(windows)]
    let opened = {
        use std::os::windows::process::CommandExt;
        let known = std::process::Command::new("reg").args(["query", "HKCR\\.mcpb"]).creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success());
        known && std::process::Command::new("explorer").arg(&f).spawn().is_ok()
            // Explorer reads /select,"path" itself: passed as one argument, a path with spaces (C:\Users\First Last) would be
            // quoted whole and Explorer would open Documents instead.
            || { let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", f.display())).spawn(); false }
    };
    #[cfg(not(windows))]
    let opened = std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(&f).spawn().is_ok();
    Ok(serde_json::json!({ "file": f.display().to_string(), "opened": opened }))
}

#[tauri::command]
fn periods(st: State<St>, kind: String) -> Vec<i64> {
    report::period_ends(&calc(&st.lock()), &kind)
}

#[tauri::command]
fn period_report(st: State<St>, kind: String, end: Option<i64>) -> report::PeriodReport {
    report::period_report(&calc(&st.lock()), &kind, end)
}

/// The full plan of a snapshot, for trend charts (rows are left out of `state`).
#[tauri::command]
fn snapshot_rows(st: State<St>, k: usize) -> Option<datum_core::Snapshot> {
    st.lock().doc.p.snapshots.get(k).cloned()
}

fn options_file(app: &AppHandle) -> Option<PathBuf> {
    dir(app, false).map(|d| d.join("options.json"))
}

#[tauri::command]
fn options(st: State<St>) -> Options {
    st.lock().opts.clone()
}

#[tauri::command]
fn set_options(app: AppHandle, st: State<St>, opts: Options) -> Out {
    if let Some(f) = options_file(&app) {
        let _ = doc::write_atomic(&f, serde_json::to_string(&opts).unwrap_or_default().as_bytes());
    }
    let mut a = st.lock();
    a.opts = opts;
    out(&a)
}

// ---------- recovery: a copy of unsaved work, kept until it is saved or discarded ----------
#[derive(Serialize, Deserialize)]
struct Recovery {
    name: String, path: Option<String>, saved: String,
    /// Every unsaved tab: its recovery file and the plan's own file (if it had one).
    #[serde(default)]
    items: Vec<(String, Option<String>)>,
}

fn recovery_files(app: &AppHandle) -> Option<(PathBuf, PathBuf)> {
    dir(app, true).map(|d| (d.join("recovery.dplan"), d.join("recovery.json")))
}

fn clear_recovery(app: &AppHandle) {
    if let Some((a, b)) = recovery_files(app) {
        let _ = std::fs::remove_file(a);
        let _ = std::fs::remove_file(b);
    }
    if let Some(d) = dir(app, true) {
        for k in 1..64 { let _ = std::fs::remove_file(d.join(format!("recovery-{k}.dplan"))); }
    }
}

#[tauri::command]
fn autosave(app: AppHandle, st: State<St>) {
    write_recovery(&app, &st.lock());
}

/// Keeps the recovery copies true to the open plans: one per tab with unsaved changes (so saving
/// one tab never drops the others' copies), none when everything is saved.
fn write_recovery(app: &AppHandle, a: &App) {
    // Every unsaved tab: recovery.dplan, recovery-1.dplan, … The new copies are written before the
    // old extras are removed, so a crash in between never leaves no recovery at all.
    let dirty: Vec<&Doc> = docs(a).into_iter().filter(|d| d.dirty).collect();
    if dirty.is_empty() { return clear_recovery(app) }
    if let Some(d) = dir(app, true) {
        for k in dirty.len().min(63)..64 { let _ = std::fs::remove_file(d.join(format!("recovery-{k}.dplan"))); }
    }
    if let Some((plan, meta)) = recovery_files(app) {
        let mut items = vec![];
        for (k, d) in dirty.iter().enumerate().take(63) {
            let f = if k == 0 { plan.clone() } else { plan.with_file_name(format!("recovery-{k}.dplan")) };
            let _ = doc::write_atomic(&f, d.json().as_bytes());
            items.push((f.display().to_string(), d.path.as_ref().map(|p| p.display().to_string())));
        }
        let info = Recovery { name: dirty.iter().map(|d| d.p.name.as_str()).collect::<Vec<_>>().join(", "), path: dirty[0].path.as_ref().map(|p| p.display().to_string()), saved: chrono::Local::now().format("%d-%b-%y %H:%M").to_string(), items };
        let _ = doc::write_atomic(&meta, serde_json::to_string(&info).unwrap_or_default().as_bytes());
    }
}

#[tauri::command]
fn recovery(app: AppHandle) -> Option<Recovery> {
    let (plan, meta) = recovery_files(&app)?;
    plan.exists().then_some(())?;
    serde_json::from_str(&std::fs::read_to_string(meta).ok()?).ok()
}

#[tauri::command]
fn recover(app: AppHandle, st: State<St>, keep: bool) -> R<Option<Out>> {
    let info = recovery(app.clone());
    let files = recovery_files(&app);
    if !keep {
        clear_recovery(&app);
        return Ok(None);
    }
    let (plan, _) = files.ok_or("No recovered plan was found.")?;
    let info = info.unwrap_or(Recovery { name: String::new(), path: None, saved: String::new(), items: vec![] });
    let items = if info.items.is_empty() { vec![(plan.display().to_string(), info.path.clone())] } else { info.items };
    let mut a = st.lock();
    for (f, path) in items {
        let Ok(mut d) = Doc::open(Path::new(&f)) else { continue };
        d.path = path.map(PathBuf::from);
        d.dirty = true;
        add_tab(&mut a, d);
    }
    Ok(Some(out(&a)))
}

#[derive(Serialize)]
struct Recent { path: String, name: String, modified: String, #[serde(flatten)] info: Option<PlanCard> }
/// What a recent plan's card shows, kept per file and worked out again only when the file changes.
#[derive(Serialize, Deserialize, Clone, Default)]
struct PlanCard { stamp: String, title: String, project: String, master: bool, color: String, finish: String, pct: f64, tasks: usize, bars: Vec<(u8, f64, f64)> }
fn plan_card(path: &str, stamp: String, fmt: &str) -> Option<PlanCard> {
    let p = Doc::open(Path::new(path)).ok()?.p;
    let c = Calc::new(&p, fmt, today());
    let (finish, pct) = if c.error.is_none() { let sm = c.summary(); (sm.finish, sm.pct) } else { (String::new(), 0.0) };
    // A project is named after its master's file, so a master and its subplans group together.
    let stem = |f: &str| links::file_name(f).trim_end_matches(".dplan").to_string();
    let project = if !p.subplans.is_empty() { stem(path) } else if !p.master.is_empty() { stem(&p.master) } else { String::new() };
    let master = !p.subplans.is_empty();
    let color = p.ui.get("projectColor").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let tasks = (0..p.tasks.len()).filter(|&i| !c.s.summary[i] && !c.s.off[i]).count();
    Some(PlanCard { stamp, title: p.name.clone(), project, master, color, finish, pct, tasks, bars: mini(&p, &c, 14) })
}

fn recent_paths(app: &AppHandle) -> Vec<String> {
    options_file(app).map(|f| f.with_file_name("recent.json")).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn remember(app: &AppHandle, path: &Path) {
    let p = path.display().to_string();
    let mut v = recent_paths(app);
    v.retain(|x| *x != p);
    v.insert(0, p);
    v.truncate(15);
    if let Some(f) = options_file(app).map(|f| f.with_file_name("recent.json")) {
        let _ = doc::write_atomic(&f, serde_json::to_string(&v).unwrap_or_default().as_bytes());
    }
}

#[tauri::command]
fn recent(app: AppHandle, st: State<St>) -> Vec<Recent> {
    let fmt = st.lock().opts.date_fmt.clone();
    let file = options_file(&app).map(|f| f.with_file_name("recent_cards.json"));
    let mut cache: HashMap<String, PlanCard> = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let v: Vec<Recent> = recent_paths(&app)
        .into_iter()
        .filter_map(|p| {
            let m = std::fs::metadata(&p).ok()?.modified().ok()?;
            let modified = chrono::DateTime::<chrono::Local>::from(m).format("%d-%b-%y %H:%M").to_string();
            let name = Path::new(&p).file_stem()?.to_string_lossy().into_owned();
            let stamp = format!("{m:?}{fmt}{}", today());
            let info = match cache.get(&p) { Some(c) if c.stamp == stamp => Some(c.clone()), _ => plan_card(&p, stamp, &fmt) };
            Some(Recent { path: p, name, modified, info })
        })
        .collect();
    cache = v.iter().filter_map(|r| Some((r.path.clone(), r.info.clone()?))).collect();
    if let Some(f) = file { let _ = doc::write_atomic(&f, serde_json::to_string(&cache).unwrap_or_default().as_bytes()); }
    v
}

/// A .dplan path passed on the command line (double-clicked in Explorer).
#[tauri::command]
fn startup_file(app: AppHandle, st: State<St>) -> Option<String> {
    let last = || if st.lock().opts.open_last { recent_paths(&app).into_iter().find(|p| Path::new(p).exists()) } else { None };
    std::env::args().skip(1).find(|a| a.to_lowercase().ends_with(".dplan")).or_else(last)
}

/// Only the project's own GitHub pages, with plain URL characters.
fn allowed_url(url: &str) -> bool {
    const HOME: &str = "https://github.com/Edgar-Mendonca/Datum-Plan";
    let rest = url.strip_prefix(HOME).unwrap_or("x");
    (rest.is_empty() || rest.starts_with(['/', '?', '#'])) && rest.len() < 300 && rest.chars().all(|c| c.is_ascii_alphanumeric() || "-._~/?#&=%+".contains(c))
}

/// Chart › Open in Datum Plot: the chart's values saved as a Datum Plot project in
/// Documents\Datum Plan\To Datum Plot and opened there. A one-way copy: nothing comes back to the plan.
#[tauri::command]
fn open_in_plot(app: AppHandle, st: State<St>, chart: datum_core::io::dplot::ChartData) -> R<String> {
    let (plan, company) = { let a = st.lock(); (a.doc.p.name.clone(), a.doc.p.company.clone()) };
    let json = datum_core::io::dplot::project(&chart, &plan, &company, &today().format("%Y-%m-%d").to_string());
    let dir = app.path().document_dir().map_err(|e| e.to_string())?.join("Datum Plan").join("To Datum Plot");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make the folder {}: {e}", dir.display()))?;
    let clean = |s: &str| s.chars().map(|c| if c.is_alphanumeric() || " -_().".contains(c) { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let base = clean(&format!("{plan} - {}", chart.title)).chars().take(120).collect::<String>();
    let mut path = dir.join(format!("{base}.dplot"));
    for n in 2..1000 { if !path.exists() { break } path = dir.join(format!("{base} ({n}).dplot")) }
    doc::write_atomic(&path, json.to_string().as_bytes())?;
    if !plot_installed() {
        return Ok(format!("Datum Plot is not installed, so the chart's values were saved as {}. Install Datum Plot (Datum Home or the Datum website) and open that file.", path.display()));
    }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(&path).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&path).spawn();
    r.map_err(|e| e.to_string())?;
    Ok("Opening a copy in Datum Plot. Changes made there do not change this plan.".into())
}

/// Whether Datum Plot is installed: Windows knows which program opens .dplot files.
fn plot_installed() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        ["HKCU\\Software\\Classes\\.dplot", "HKLM\\Software\\Classes\\.dplot"].iter().any(|k| std::process::Command::new("reg").args(["query", k]).creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success()))
    }
    #[cfg(not(windows))]
    { true }
}

/// Opens one of the project's GitHub pages in the browser (only those, so the window cannot open anything else).
#[tauri::command]
fn open_url(url: String) -> R<()> {
    if !allowed_url(&url) {
        return Err("Only the Datum Plan GitHub pages can be opened.".into());
    }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(&url).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// Opens a link from a sheet cell in the browser, after the window has shown the address and asked:
/// only web and mail addresses (http, https, mailto), never files, scripts or other programs.
#[tauri::command]
fn open_link(url: String) -> R<()> {
    let Some(url) = datum_core::sheetx::link(&url) else { return Err("Only web (http, https) and mail (mailto) links can be opened.".into()) };
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command]
fn quit(app: AppHandle) {
    notes_tidy(&mut app.state::<St>().lock(), true);
    clear_recovery(&app);
    ai::stop();
    app.exit(0);
}

#[tauri::command]
async fn check_update(st: State<'_, St>) -> R<update::Info> {
    let beta = st.lock().opts.beta;
    tauri::async_runtime::spawn_blocking(move || update::check(beta)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn guide(app: AppHandle, lang: String) -> R<String> {
    tauri::async_runtime::spawn_blocking(move || update::guide(&app, &lang).map(|p| p.display().to_string())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_update(app: AppHandle, url: String, sums: Option<String>) -> R<()> {
    tauri::async_runtime::spawn_blocking(move || update::install(&app, &url, sums.as_deref())).await.map_err(|e| e.to_string())?
}

/// The console of the program that started us (a Command Prompt, PowerShell, a scheduled task), so
/// the command line's output and exit code reach it: a Windows app has no console of its own. Output
/// already sent elsewhere (a file, a pipe) stays there.
#[cfg(windows)]
fn console() {
    use std::os::windows::io::IntoRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(pid: u32) -> i32;
        fn GetStdHandle(which: u32) -> isize;
        fn SetStdHandle(which: u32, h: isize) -> i32;
    }
    const OUT: u32 = -11i32 as u32;
    const ERR: u32 = -12i32 as u32;
    // SAFETY: plain Win32 calls with constant arguments; a handle we set is a console file we opened and keep.
    unsafe {
        let none = |w: u32| { let h = GetStdHandle(w); h == 0 || h == -1 };
        if !(none(OUT) || none(ERR)) || AttachConsole(u32::MAX) == 0 { return }
        for w in [OUT, ERR] {
            if none(w) { if let Ok(f) = std::fs::OpenOptions::new().write(true).open("CONOUT$") { SetStdHandle(w, f.into_raw_handle() as isize); } }
        }
    }
}
#[cfg(not(windows))]
fn console() {}

fn main() {
    // Started by Claude as `Datum Plan.exe --mcp`: be the bridge to the open window, no window of our own.
    if std::env::args().any(|a| a == "--mcp") { ai::bridge(); return }
    // `Datum Plan.exe --mcp-file [FILE]`: the plan tools on files, no window (Claude Code and other assistants).
    let args: Vec<String> = std::env::args().collect();
    // `Datum Plan.exe --cli COMMAND …`: the command line (the same commands as datum-cli), no window.
    if let Some(k) = args.iter().position(|a| a == "--cli") {
        console();
        std::process::exit(datum_core::cli::main(args[k + 1..].to_vec()));
    }
    if let Some(k) = args.iter().position(|a| a == "--mcp-file") {
        datum_core::mcpfile::serve(std::io::stdin().lock(), std::io::stdout().lock(), args.get(k + 1).map(String::as_str), chrono::Local::now().date_naive());
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Anything that ever panics is written to crash.log (version, place, message) for an issue report.
            if let Some(log) = dir(app.handle(), true).map(|d| d.join("crash.log")) {
                let default = std::panic::take_hook();
                std::panic::set_hook(Box::new(move |info| {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
                        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
                        let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
                        let _ = writeln!(f, "{} Datum Plan {} panicked at {at}: {what}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"));
                    }
                    default(info);
                }));
            }
            views::init(app.handle());
            let opts = options_file(app.handle()).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let opts: Options = opts;
            let link = opts.ai_link;
            app.manage(St(Mutex::new(App { doc: Doc::new(Project::new("Project1", today())), others: vec![None], cur: 0, opts, clip: vec![], table: None, files: HashMap::new(), rev: None, team: Default::default() })));
            if link { let _ = ai::start(app.handle()); }
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                if docs(&w.state::<St>().lock()).iter().any(|d| d.dirty) {
                    api.prevent_close();
                    let _ = w.emit("close-requested", ());
                } else {
                    notes_tidy(&mut w.state::<St>().lock(), true);
                    clear_recovery(w.app_handle());
                    ai::stop();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            state, apply, history, revision_open, revision_apply, disk_check, disk_compare, disk_merge, disk_reload, disk_keep, team_set, team_who, team_entry, new_plan, templates, open, save, import, import_table, export, save_file, pick_logo, import_workbook, export_sheets, export_scurve, scurve_sheet, spell_check, ai_info, ai_link, ai_setup_claude, ai_add_to_claude, task_path, ai_view_state, ai_pdf, sheet_to_plan, share_setup, copy, paste,
            query, resources, field_list, optimise_run, task_info, usage, curve, checks, milestone_trend, perf_trend, dash_figures, period_delta, wbs_variance, progress_heat, export_changes, change_sheet, delay_analysis, delay_export, scenarios, new_scenario, scenario_compare, scenario_merge, contract, board, milestones, workload, role_candidates, logic_diagram, wbs_map, linear_view, link4d_view, link4d_preview, link4d_model, link4d_export, link4d_sample, lob_view, lob_whatif, locations_view, takt_preview, documents, docs_read, docs_export, procurement, proc_export, pool_view, set_pool, pool_take, clip::copy_picture, risk_run, ccpm_info, update_preview, period_start, period_preview, timesheet, timesheet_preview, timesheet_export, timesheet_import, budget, budget_funding, budget_export, budget_import, issues, issues_export, figures, closed_periods, ledger_export, quality_bench, future_actuals, impact, apply_group, apply_to, group_size, save_open, progress_guess, progress_preview, level_preview, manpower, manhours, export_manhours, hse, export_hse, earned_schedule, lookahead, credit_library, network, compare, workspace, snapshot_rows, sheet_charts, sheet_view, sheet_check, sheet_catalog, formula_shift, sheet_html, sheet_trace, dash_eval, switch_tab, close_tab, close_all, save_pdf, close_tabs, new_subplan, add_subplan, join_project, remove_subplan, open_subplans, subplan_rows, link_go, goto_link, link_target_file, save_all, link_targets, link_states, link_users, update_links, links_preview, relink, import_xer, import_new, linked_example, tutorial_example, open_in_plot, pack_catalogue, pack_build, pack_export, pack_request, pack_templates, pack_template_save, pack_template_use, pack_template_edit, pack_style_file, pack_shared_folder, views::views_library, views::views_save, views::views_use, views::views_edit, views::views_default, views::views_export, views::views_import, views::views_shared_folder, scurve, periods, period_report,
            options, set_options, step_cell, autosave, recovery, recover, recent, startup_file, version, open_url, open_link, quit, check_update, install_update, guide
        ])
        .run(tauri::generate_context!())
        .expect("Datum Plan failed to start");
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The many-plans commands the AI Link shares with the window: links, subplans, scenarios,
    /// compare and the portfolio, on the linked example saved in a folder.
    /// The status date and the baseline for the whole project: the master and its open subplans
    /// take the change (each its own Undo step), a plan of another project does not; AutoSave saves
    /// the plans with a file and unsaved changes.
    #[test]
    fn a_change_for_the_whole_project_and_autosave() {
        let dir = std::env::temp_dir().join(format!("dp-group-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut ds = vec![];
        for (f, p) in templates::linked_example(chrono::NaiveDate::from_ymd_opt(2027, 1, 4).unwrap()) { let mut d = Doc::new(p); d.save(&dir.join(&f)).unwrap(); ds.push(d) }
        let mut other = Doc::new(Project::new("Elsewhere", chrono::NaiveDate::from_ymd_opt(2027, 1, 4).unwrap()));
        other.save(&dir.join("Elsewhere.dplan")).unwrap();
        ds.push(other);
        let n = ds.len();
        let mut it = ds.into_iter();
        let mut a = App { doc: it.next().unwrap(), others: std::iter::once(None).chain(it.map(Some)).collect(), cur: 0, opts: Options::default(), clip: vec![], table: None, files: HashMap::new(), rev: None, team: Default::default() };
        regroup(&mut a);
        // from a subplan's tab: the master and every subplan, not the other project
        let sub = (0..n).find(|&k| tab_list(&a)[k].role == "sub").unwrap();
        show_tab(&mut a, sub);
        let names = apply_group_in(&mut a, Op::StatusDate { date: "2027-02-05".into() }).unwrap();
        assert_eq!(names.len(), n - 1, "{names:?}");
        let ds = docs(&a);
        assert!(ds.iter().filter(|d| d.p.name != "Elsewhere").all(|d| d.p.status == chrono::NaiveDate::from_ymd_opt(2027, 2, 5) && d.dirty));
        assert!(ds.iter().any(|d| d.p.name == "Elsewhere" && d.p.status.is_none() && !d.dirty));
        apply_group_in(&mut a, Op::Baseline { uids: vec![], clear: false, n: 0 }).unwrap();
        assert!(docs(&a).iter().filter(|d| d.p.name != "Elsewhere").all(|d| d.p.tasks.iter().all(|t| t.bls.contains_key(&0))));
        // A tab's short name comes from its own plan; the project's colour from the master, for every subplan.
        let m = (0..n).find(|&k| tab_list(&a)[k].role == "master").unwrap();
        fn mk(a: &mut App, k: usize) -> &mut Doc { if k == a.cur { &mut a.doc } else { a.others[k].as_mut().unwrap() } }
        mk(&mut a, sub).p.ui["tabName"] = "Short".into();
        mk(&mut a, m).p.ui["projectColor"] = "#0E7490".into();
        let tl = tab_list(&a);
        assert_eq!((tl[sub].short.as_str(), tl[sub].color.as_str(), tl[m].color.as_str()), ("Short", "#0E7490", "#0E7490"));
        assert!(tl.iter().filter(|t| t.role.is_empty()).all(|t| t.color.is_empty() && t.short.is_empty()));
        // Man-hours by package: the master first, then its subplans, never the other project.
        let ps = project_plans(&a);
        assert!(ps.len() == n - 1 && ps[0].subplans.len() == n - 2 && ps.iter().all(|p| p.name != "Elsewhere"), "{:?}", ps.iter().map(|p| &p.name).collect::<Vec<_>>());
        let (name, mh) = manhours_of(&a, "month", 0.0);
        // HSE: the master's log counts the man-hours of the subplans without the module; one with it adds its own log.
        let shown0 = a.cur;
        show_tab(&mut a, m);
        mk(&mut a, sub).p.modules = vec!["hse".into()];
        let sub_name = docs(&a)[sub].p.name.clone();
        let (_, h0) = hse_of(&a);
        assert_eq!(h0.sources, vec![sub_name]);
        show_tab(&mut a, shown0);
        assert!(name == ps[0].name && mh.packages.iter().all(|x| ps.iter().any(|p| &p.name == x)));
        // AutoSave: the changed plans saved, the window stays where it was
        let shown = a.cur;
        assert_eq!(save_open_in(&mut a).unwrap().0, n - 1);
        assert!(docs(&a).iter().all(|d| !d.dirty) && a.cur == shown);
        assert_eq!(save_open_in(&mut a).unwrap().0, 0, "nothing left to save");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Update Links in the window applies the progress a master's mirrored row takes from its package
    /// (0.12.1 computed it but applied only the links' dates: "All links are up to date" and no change).
    #[test]
    fn update_links_in_the_window_brings_the_packages_progress() {
        use datum_core::{ExtLink, LinkType};
        let dir = std::env::temp_dir().join(format!("dp-mirror-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let d0 = chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
        let mut pk = datum_core::Project::new("Package", d0);
        let mut eng = pk.new_task("ENGINEERING", 0, 0); eng.code = "P1.1".into(); pk.tasks.push(eng);
        for pct in [60.0, 0.0] { let mut t = pk.new_task("Design", 1, 4800); t.pct = pct; if pct > 0.0 { t.act_start = Some(d0) } pk.tasks.push(t); }
        let ue = pk.tasks[0].uid;
        let mut m = datum_core::Project::new("Master", d0);
        let mut row = m.new_task("Engineering", 0, 480);
        let x = |kind| ExtLink { pid: String::new(), stale: false, file: "Package.dplan".into(), uid: ue, kind, lag: 0, elapsed: false, plan: String::new(), code: String::new(), name: String::new(), start: 0, finish: 0 };
        row.ext = vec![x(LinkType::SS), x(LinkType::FF)];
        m.tasks.push(row);
        let (mut dm, mut dp) = (Doc::new(m), Doc::new(pk));
        dm.save(&dir.join("Master.dplan")).unwrap();
        dp.save(&dir.join("Package.dplan")).unwrap();
        let mut a = App { doc: dm, others: vec![None, Some(dp)], cur: 0, opts: Options::default(), clip: vec![], table: None, files: HashMap::new(), rev: None, team: Default::default() };
        let (_, msg) = update_links_in(&mut a, true).unwrap();
        assert_eq!(a.doc.p.tasks[0].pct, 30.0, "{msg}");
        assert!(a.doc.p.tasks[0].ext_work > 0 && a.doc.p.tasks[0].act_start == Some(d0));
        // the package moves on (progress only): the tab says so, and Update Links brings it
        if let Some(Some(d)) = a.others.get_mut(1) { d.p.tasks[2].pct = 50.0; d.p.tasks[2].act_start = Some(d0); }
        assert!(link_status(&a)[0].contains(&a.doc.p.tasks[0].uid), "the master's tab shows the update mark");
        let (_, msg) = update_links_in(&mut a, true).unwrap();
        assert_eq!(a.doc.p.tasks[0].pct, 55.0, "{msg}");
        assert!(!msg.contains("up to date"), "{msg}");
        assert!(link_status(&a)[0].is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_revision_is_brought_in_three_ways_and_kept() {
        let dir = std::env::temp_dir().join(format!("dp-rev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = templates::build(&templates::TEMPLATES[0], chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        let mut a = App { doc: Doc::new(p.clone()), others: vec![None], cur: 0, opts: Options::default(), clip: vec![], table: None, files: HashMap::new(), rev: None, team: Default::default() };
        let leaf = p.tasks.iter().position(|t| t.dur > 0 && !p.tasks.iter().any(|x| x.level > t.level)).unwrap();
        // Their revision (Project XML): one duration changed.
        let mut theirs = p.clone();
        theirs.tasks[leaf].dur += 480;
        let f = dir.join("Package A rev B.xml");
        io::export(&theirs, &f, "%d-%b-%y", today(), &[]).unwrap();
        let (name, from, set) = revision_open_in(&mut a, &f, None).unwrap();
        assert_eq!((name.as_str(), from.as_str()), ("Package A rev B.xml", "opened"));
        let c = set.changes.iter().find(|c| c.uid == p.tasks[leaf].uid && c.kind == "Duration").unwrap_or_else(|| panic!("{:#?}", set.changes));
        assert!(c.by == "theirs" && c.take);
        let pick = set.changes.iter().map(|c| (c.key.clone(), c.take)).collect();
        revision_apply_in(&mut a, pick, false).unwrap();
        assert_eq!(a.doc.p.tasks[leaf].dur, theirs.tasks[leaf].dur);
        assert_eq!(a.doc.p.revisions.log.len(), 1);
        assert!(revision_apply_in(&mut a, Default::default(), false).is_err(), "taken once");
        // The next one starts from the version accepted: nothing new.
        let (_, from, set) = revision_open_in(&mut a, &f, None).unwrap();
        assert_eq!(from, "accepted");
        assert!(set.changes.iter().all(|c| c.by != "theirs"), "{:#?}", set.changes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_file_from_the_same_source_asks_first_and_compares_from_the_import() {
        let dir = std::env::temp_dir().join(format!("dp-same-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = templates::build(&templates::TEMPLATES[0], chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        let f = dir.join("Package A.xml");
        io::export(&p, &f, "%d-%b-%y", today(), &[]).unwrap();
        let mut a = App { doc: Doc::new(Project::new("Blank", p.start)), others: vec![None], cur: 0, opts: Options::default(), clip: vec![], table: None, files: HashMap::new(), rev: None, team: Default::default() };
        let r = import_in(&mut a, &f, None, false).unwrap();
        assert!(r.plan.is_some() && r.same.is_none(), "another plan shown: imported");
        assert!(a.doc.p.revisions.base.is_some() && a.doc.p.carry.fmt == "xml");
        // Their next file (another name, the same project): asked, not imported.
        let mut theirs = p.clone();
        let leaf = p.tasks.iter().position(|t| t.dur > 0 && !p.tasks.iter().any(|x| x.level > t.level)).unwrap();
        theirs.tasks[leaf].dur += 480;
        let g = dir.join("Package A rev B.xml");
        io::export(&theirs, &g, "%d-%b-%y", today(), &[]).unwrap();
        let tabs = docs(&a).len();
        let r = import_in(&mut a, &g, None, false).unwrap();
        assert_eq!((r.same.as_deref(), docs(&a).len()), (Some("Package A.xml"), tabs));
        // Compare: from the file as imported, their change offered.
        let (_, from, set) = revision_open_in(&mut a, &g, None).unwrap();
        assert_eq!(from, "imported");
        assert!(set.changes.iter().any(|c| c.by == "theirs" && c.kind == "Duration"), "{:#?}", set.changes);
        // Or open it as a new plan.
        assert!(import_in(&mut a, &g, None, true).unwrap().plan.is_some());
        assert_eq!(docs(&a).len(), tabs + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two planners save one shared plan: different parts merge on save, with the history and the notes
    /// of who has it open; the same item changed by both is refused (the window asks) and merged as chosen;
    /// a plan not shared asks too; a file that is not this plan is never overwritten.
    #[test]
    fn a_shared_plan_merges_on_save_and_asks_when_both_changed_the_same() {
        let dir = std::env::temp_dir().join(format!("dp-shared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("Plan.dplan");
        let p = templates::build(&templates::TEMPLATES[0], chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        let app = |name: &str, d: Doc| App { doc: d, others: vec![None], cur: 0, opts: Options { who: name.into(), ..Options::default() }, clip: vec![], table: None, files: HashMap::new(), rev: None, team: Default::default() };
        let mut first = Doc::new(p.clone());
        first.apply(Op::Team { on: true, presence: true }, "%d-%b-%y").unwrap();
        first.write(&f).unwrap();
        let (mut a, mut b) = (app("Anna", Doc::open(&f).unwrap()), app("", Doc::open(&f).unwrap()));
        presence(&mut a, 0, true);
        presence(&mut b, 0, true);
        let leaves: Vec<u32> = p.tasks.iter().filter(|t| t.dur > 0 && !p.tasks.iter().any(|x| x.level > t.level)).map(|t| t.uid).collect();
        let set = |x: &mut App, u: u32, v: &str| { x.doc.apply(Op::Set { uid: u, field: "dur".into(), value: v.into() }, "%d-%b-%y").unwrap() };
        // Each sees the other open; B has no name typed: "Planner 1" for this plan.
        let info = disk_check_in(&mut a);
        assert_eq!((info.state, info.here.iter().map(|n| n.name.as_str()).collect::<Vec<_>>()), ("same", vec!["Planner 1"]));
        set(&mut b, leaves[0], "9d");
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert_eq!(save_doc(&mut b, 0, &f).unwrap(), "");
        // A changed another task: the save merges by itself and says so.
        set(&mut a, leaves[1], "8d");
        assert_eq!(disk_check_in(&mut a).by, ["Planner 1"]);
        let note = save_doc(&mut a, 0, &f).unwrap();
        assert!(note.starts_with("Merged with the changes Planner 1 saved"), "{note}");
        let back = Doc::open(&f).unwrap().p;
        let dur = |q: &Project, u: u32| q.tasks[q.idx(u).unwrap()].dur / q.day_min;
        assert_eq!((dur(&back, leaves[0]), dur(&back, leaves[1])), (9, 8));
        assert_eq!(back.team.log.iter().map(|e| e.who.as_str()).collect::<Vec<_>>(), ["Planner 1", "Anna"]);
        // Both change the same task: B's save is refused; Compare, B keeps "mine", saves.
        set(&mut a, leaves[2], "11d");
        std::thread::sleep(std::time::Duration::from_millis(30));
        save_doc(&mut a, 0, &f).unwrap();
        set(&mut b, leaves[2], "12d");
        assert_eq!(save_doc(&mut b, 0, &f).unwrap_err(), doc::DISK_CHANGED);
        let cs = disk_compare_in(&mut b, None).unwrap();
        let c = cs.changes.iter().find(|c| c.conflict).unwrap();
        assert!(c.ours.contains("12") && c.theirs.contains("11"), "{c:?}");
        let mut pick = shared::all_theirs(&cs);
        pick.insert(c.key.clone(), false);
        disk_merge_in(&mut b, pick, false).unwrap();
        save_doc(&mut b, 0, &f).unwrap();
        let back = Doc::open(&f).unwrap().p;
        assert_eq!((dur(&back, leaves[0]), dur(&back, leaves[1]), dur(&back, leaves[2])), (9, 8, 12));
        // Closing removes the note; a plan not shared asks; another plan in its place is never overwritten.
        notes_tidy(&mut b, true);
        assert!(disk_check_in(&mut a).here.is_empty());
        let mut solo = app("", Doc::open(&f).unwrap());
        solo.doc.apply(Op::Team { on: false, presence: false }, "%d-%b-%y").unwrap();
        save_doc(&mut solo, 0, &f).unwrap();
        set(&mut a, leaves[0], "3d");
        std::thread::sleep(std::time::Duration::from_millis(30));
        a.doc.apply(Op::Team { on: false, presence: false }, "%d-%b-%y").unwrap();
        assert_eq!(save_doc(&mut a, 0, &f).unwrap_err(), doc::DISK_CHANGED, "not shared: asks");
        let mut other = p.clone();
        other.id = "another plan".into();
        std::fs::write(&f, serde_json::to_string(&other).unwrap()).unwrap();
        let note = save_doc(&mut a, 0, &f).unwrap();
        assert!(note.contains("left as it is") && a.doc.path.as_deref() != Some(f.as_path()), "{note}");
        assert_eq!(Doc::open(&f).unwrap().p.id, "another plan");
        // A cloud drive's conflict copy beside it is mentioned.
        std::fs::write(dir.join("Plan (Ben's conflicted copy).dplan"), "{}").unwrap();
        a.doc.path = Some(f.clone());
        assert_eq!(disk_check_in(&mut a).copies, ["Plan (Ben's conflicted copy).dplan"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn many_plans_links_subplans_scenarios_compare_and_portfolio() {
        let dir = std::env::temp_dir().join(format!("dp-many-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut ds = vec![];
        for (f, p) in templates::linked_example(chrono::NaiveDate::from_ymd_opt(2027, 1, 4).unwrap()) { let mut d = Doc::new(p); d.save(&dir.join(&f)).unwrap(); ds.push(d) }
        let n = ds.len();
        let mut it = ds.into_iter();
        let doc = it.next().unwrap();
        let mut a = App { doc, others: std::iter::once(None).chain(it.map(Some)).collect(), cur: 0, opts: Options::default(), clip: vec![], table: None, files: HashMap::new(), rev: None, team: Default::default() };
        let rows = subplan_rows_in(&a);
        assert_eq!(rows.len(), n - 1);
        assert!(rows.iter().all(|r| r.found && r.open && r.finish > r.start), "every subplan found and scheduled");
        // Links between plans: brought up to date, then all ok.
        update_links_in(&mut a, true).unwrap();
        let ext: usize = docs(&a).iter().map(|d| d.p.tasks.iter().map(|t| t.ext.len()).sum::<usize>()).sum();
        assert!(ext > 0, "the example links its plans");
        for k in 0..n { show_tab(&mut a, k); assert!(link_states_in(&a).iter().all(|x| x.state == "ok"), "tab {k}") }
        // The AI Link names a plan by tab, name or file.
        show_tab(&mut a, 0);
        let (f1, p1) = ai::plan_ref(&a, &serde_json::json!(1)).unwrap();
        assert_eq!((ai::plan_ref(&a, &serde_json::json!(p1.name.to_uppercase())).unwrap().0, p1.name.clone()), (f1.clone(), docs(&a)[1].p.name.clone()));
        assert!(ai::plan_ref(&a, &serde_json::json!("nowhere.dplan")).is_err());
        // A scenario next to the plan: listed, compared and merged back.
        let base = a.doc.path.clone().unwrap();
        let mut sp = datum_core::scenario::make(&a.doc.p, "Faster", links::file_name(&base.display().to_string()));
        let uid = sp.tasks.iter().find(|t| t.dur > 0).unwrap().uid;
        let i = sp.idx(uid).unwrap();
        sp.tasks[i].dur *= 2;
        let sfile = dir.join("scenario - Faster.dplan");
        Doc::new(sp).save(&sfile).unwrap();
        let (_, _, cards) = scenarios_in(&a).unwrap();
        assert_eq!(cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Faster"]);
        let ch = scenario_compare_in(&a, cards[0].path.clone()).unwrap();
        assert!(ch.items.iter().any(|c| c.uid == uid && c.kind == "Duration"));
        let was = a.doc.p.tasks[a.doc.p.idx(uid).unwrap()].dur;
        scenario_merge_in(&mut a, cards[0].path.clone(), vec!["dur".into()]).unwrap();
        assert_eq!(a.doc.p.tasks[a.doc.p.idx(uid).unwrap()].dur, was * 2);
        // Compare with the saved file: the merged duration shows.
        let old = Doc::open(&base).unwrap().p;
        assert!(compare_with(&a, old).items.iter().any(|c| c.uid == uid && c.kind == "Duration"));
        // The change record against the saved file and against the plan as opened says the same; as a sheet, a table.
        for w in ["saved", "opened"] { assert!(compare_in(&a, w, 0, None).unwrap().1.items.iter().any(|c| c.uid == uid && c.kind == "Duration"), "{w}") }
        assert!(compare_in(&a, "baseline", 3, None).is_err() && compare_in(&a, "period", 99, None).is_err());
        let items = compare_in(&a, "opened", 0, None).unwrap().1.items;
        let k = a.doc.p.sheets.len();
        change_sheet_in(&mut a, items, "Changes since opened".into()).unwrap();
        assert_eq!((a.doc.p.sheets.len(), a.doc.p.sheets[k].tables.len()), (k + 1, 1));
        // The portfolio reads every plan in the folder.
        let cards = workspace_cards(&a, &dir.display().to_string()).unwrap();
        assert_eq!(cards.len(), n + 1);
        assert!(cards.iter().all(|c| c.error.is_none()));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn only_the_projects_own_pages_open() {
        for ok in ["https://github.com/Edgar-Mendonca/Datum-Plan", "https://github.com/Edgar-Mendonca/Datum-Plan/issues/new", "https://github.com/Edgar-Mendonca/Datum-Plan/releases"] {
            assert!(super::allowed_url(ok), "{ok}");
        }
        for bad in ["https://github.com/Edgar-Mendonca/Datum-PlanX", "https://evil.com/Edgar-Mendonca/Datum-Plan", "https://github.com/Edgar-Mendonca/Datum-Plan/\"&calc.exe", "https://github.com/Edgar-Mendonca/Datum-Plan/ x", "file:///C:/Windows", "javascript:alert(1)"] {
            assert!(!super::allowed_url(bad), "{bad}");
        }
    }

    /// The window must send each command's arguments under their names in camelCase (as_new as
    /// asNew): sent as written in Rust (by_phase), the call fails with "invalid args".
    #[test]
    fn the_window_names_command_arguments_in_camel_case() {
        let src = include_str!("main.rs");
        let mut snake = vec![];
        let mut lines = src.lines();
        while let Some(l) = lines.next() {
            if !l.trim_start().starts_with("#[tauri::command") { continue }
            let Some(sig) = lines.next() else { break };
            let Some(args) = sig.split_once('(').map(|x| x.1) else { continue };
            for part in args.split(", ") {
                let Some((n, _)) = part.split_once(": ") else { continue };
                let n = n.trim();
                if n.contains('_') && !n.starts_with('_') && n.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit()) { snake.push(n.to_string()) }
            }
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src");
        let mut bad = vec![];
        for e in std::fs::read_dir(&dir).expect("ui/src").flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            for n in &snake {
                for pre in ["{ ", ", ", "{"] { if text.contains(&format!("{pre}{n}: ")) { bad.push(format!("{}: {n}", e.path().display())) } }
            }
        }
        assert!(!snake.is_empty(), "some commands do take two-word arguments");
        assert!(bad.is_empty(), "the window sends these command arguments with underscores: {bad:#?}");
    }
}
