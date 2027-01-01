//! An open plan: edit operations, undo/redo and .dplan files.
use crate::{cal::{at, date_of, DAY}, impact::{self, Dates, Moved}, load, model::*, parse, sched};
use chrono::NaiveDate;
use serde::Deserialize;
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

#[derive(Debug, Clone, Deserialize)]
// A sheet tab travels whole in `Sheet` (it carries its tables, sparklines and outlines too); edits are rare enough not to box it.
#[allow(clippy::large_enum_variant)]
pub enum Op {
    Insert { at: usize, name: String, ms: bool },
    /// New tasks from (field, value) pairs, such as pasted spreadsheet rows.
    InsertRows { at: usize, rows: Vec<Vec<(String, String)>> },
    QuickAdd { at: usize, text: String },
    Paste { at: usize, tasks: Vec<Task> },
    Delete { uids: Vec<u32> },
    Set { uid: u32, field: String, value: String },
    Indent { uids: Vec<u32> },
    Outdent { uids: Vec<u32> },
    Move { uids: Vec<u32>, up: bool },
    /// Move tasks (each with the tasks under it) to just before task `before`, or to the end with
    /// none; they take that row's outline level, keeping their own outline below it.
    MoveTo { uids: Vec<u32>, before: Option<u32> },
    /// A new task next to task `near` (WBS map): its last child (`child`), else its next sibling;
    /// `near` 0 adds a task at the end of the top level.
    AddTask { near: u32, child: bool, name: String },
    /// Moves branches (each task with the tasks under it) to be the last child of `to` ("child"; `to`
    /// 0: the top level) or its sibling just "before" or "after" it, keeping their own outline.
    MoveBranch { uids: Vec<u32>, to: u32, place: String },
    Link { uids: Vec<u32> },
    /// Resource leveling of the given tasks (all when empty), or clearing it.
    Level { uids: Vec<u32>, clear: bool },
    /// Resource optimisation: writes an option as levelling delays on the tasks `uids` (all when empty).
    /// With `delays` (task uid, working minutes) those are written; else the search runs with the
    /// settings and `option` (finish, peak, balanced or levelling) is written. `settings` are kept in the plan.
    Optimise { #[serde(default)] uids: Vec<u32>, #[serde(default)] option: String, #[serde(default)] settings: Option<crate::optimise::Settings>, #[serde(default)] delays: Vec<(u32, i64)> },
    /// Locations: add one (id 0, last under its parent) or change its name, quantity, unit and chainage.
    LocPut { loc: crate::lob::Location },
    /// Move a location (with what is under it) under `parent` (0: the top), before its sibling `before`, or last.
    LocMove { id: u32, #[serde(default)] parent: u32, #[serde(default)] before: Option<u32> },
    /// Delete locations and what is under them; their tasks lose the location.
    LocDelete { ids: Vec<u32> },
    /// Put tasks in a location (0: none).
    LocAssign { uids: Vec<u32>, loc: u32 },
    /// Use an activity code as locations: one per value (under `parent`), each task with a value placed in it.
    LocFromCode { code: String, #[serde(default)] parent: u32 },
    /// The line of balance settings (level, grouping, buffers, one trade per location, gaps).
    LocOpts { opts: crate::lob::Opts },
    /// Generate or update a takt train's tasks (one undo step); `delete` takes the train out and leaves its tasks.
    Takt { train: crate::takt::Train, #[serde(default)] delete: bool },
    /// The 4D link: the plant model read from a .dlayout file (re-read: what changed is noted), or None to take it out.
    Link4dModel { #[serde(default)] model: Option<crate::link4d::Model> },
    /// Link objects ([uid, key] each; either may be empty) to tasks with a role, or take those links out.
    Link4dLink { objects: Vec<(String, String)>, #[serde(default)] tasks: Vec<u32>, #[serde(default)] role: crate::link4d::Role, #[serde(default)] remove: bool },
    /// Set the role (build, temporary, remove) of objects' links.
    Link4dRole { objects: Vec<(String, String)>, role: crate::link4d::Role },
    /// The 4D rules, in order (new ones with id 0).
    Link4dRules { rules: Vec<crate::link4d::Rule> },
    /// The 4D settings: write the 4D file on save, which tasks should have objects.
    Link4dOpts { opts: crate::link4d::Opts },
    /// Critical chain on (or its buffers rebuilt) or off; settings left out keep their values.
    Ccpm { on: bool, #[serde(default)] share: Option<f64>, #[serde(default)] method: Option<String>, #[serde(default)] feeding: Option<bool>, #[serde(default)] level: Option<bool>, #[serde(default)] reset: bool, #[serde(default, flatten)] more: CcpmMore },
    /// Critical chain buffer status on a date (empty: the status date).
    BufferStatus { #[serde(default)] date: String },
    /// Splits a task: a pause of `gap` working minutes after `after` working minutes of work.
    Split { uid: u32, after: i64, gap: i64 },
    /// Hours typed for one person on one working day of a task (Task or Resource Usage by day).
    DayWork { uid: u32, res: u32, day: String, hours: String },
    /// Saves current start/finish into interim plan n (custom start/finish n).
    Interim { n: u8 },
    /// Marks work complete through a date (Update Project).
    UpdateProject { through: String, reschedule: bool },
    /// Moves the status date only (no progress, no actual dates); empty clears it.
    StatusDate { date: String },
    /// Update Period: the status date, what happened to each task, the checks' answers and the period close, as one step.
    UpdatePeriod(crate::period::PeriodUpdate),
    /// When the status date passes unfinished work: keep it on its planned dates (true) or move it after the date.
    KeepDates { keep: bool },
    /// Closes the period: freezes the plan at the status date with its figures and change ledger (ledger.rs).
    Snapshot { label: String, comment: String },
    /// Corrects closed period `period` (0 the first): the corrected figures beside the original ones,
    /// with the reason, who made it and when; the only way to reopen a closed period.
    PeriodCorrect { period: usize, reason: String, by: String, on: NaiveDate, values: Vec<(String, Option<f64>)> },
    /// Check Schedule settings: limits and weights of the health score.
    Health { h: crate::check::Health },
    /// Sets a project-level value (setup, currency, branding, options) from JSON.
    ProjectSet { field: String, value: serde_json::Value },
    /// Takes the ticked parts of another plan's setup (a master's, for its subplans): details, logos, print, calendars, currency, periods, codes.
    AdoptSetup { from: Box<Project>, parts: Vec<String> },
    /// Sets the modules switched on (Project › Modules).
    Modules { on: Vec<String> },
    /// Replaces the contract (the Contract Register).
    Contract { c: Box<Contract> },
    /// Replaces the Document Register.
    Documents { r: Box<DocRegister> },
    /// Replaces the Procurement Register.
    Procurement { r: Box<ProcRegister> },
    /// The HSE log, replaced whole.
    Hse { h: Box<crate::hse::Hse> },
    /// The Task Board's settings (what it shows, columns, lanes, look-ahead, WIP limits, blocks).
    Board { b: Board },
    /// Moves a card on the Task Board (see `board::move_card`): a task's actual dates or field, a
    /// document's next submission or return, an order's milestones, or a block with its reason.
    BoardMove { kind: String, id: u32, to: String, date: String, reason: String },
    /// Moves a task's work from one person to another (`to`, 0 = keep) and/or to start no earlier than `start` (Workload view).
    WorkMove { uid: u32, from: u32, to: u32, start: String },
    /// Timesheet hours: (person, task, day, hours) cells, 0 clears a day; `add` assigns a person to a
    /// task they are not on (at 0 units) so they can book on it. See `timesheet`.
    Hours { cells: Vec<crate::timesheet::Cell>, #[serde(default)] add: bool },
    /// Fills the empty days of the week holding `week` for people `res` and tasks `tasks` (all when
    /// empty): "last" copies last week's hours, "planned" the planned hours.
    HoursFill { what: String, #[serde(default)] res: Vec<u32>, #[serde(default)] tasks: Vec<u32>, week: NaiveDate },
    /// Apply to Progress: the timesheet's hours as actual starts, actual work and % complete.
    HoursApply(crate::timesheet::Apply),
    /// Budget accounts (see `budget`): sets each one's original budget and code (task uid, or the
    /// contingency / management reserve line), removes the accounts `remove`.
    BudgetSet { #[serde(default)] set: Vec<crate::budget::Account>, #[serde(default)] remove: Vec<u32> },
    /// Adds a budget change (id 0: a Draft) or edits a Draft or Submitted one.
    BudgetChange(crate::budget::Change),
    /// Moves a budget change on (Submitted, back to Draft, Approved, Rejected), with who and when.
    BudgetStatus { id: u32, status: String, #[serde(default)] by: String, #[serde(default)] on: Option<NaiveDate> },
    /// Deletes a Draft budget change.
    BudgetDelete { id: u32 },
    /// The funding sources, replaced whole.
    Funding { funds: Vec<crate::budget::Fund> },
    /// The threshold rules (see `issues`): the built-in ones as changed and the plan's own (id 0 adds one).
    IssueRules { rules: Vec<crate::issues::Rule> },
    /// Checks the rules at the status date (else `on`) and updates the issues register.
    IssueCheck { #[serde(default)] on: Option<NaiveDate> },
    /// Adds an issue by hand (id 0) or edits one's title, subject, severity, owner and due date.
    IssuePut { issue: crate::issues::Issue, #[serde(default)] on: Option<NaiveDate> },
    /// Moves an issue to Open, In progress, Resolved or Closed, with who, when and a note.
    IssueStatus { id: u32, status: String, #[serde(default)] by: String, #[serde(default)] on: Option<NaiveDate>, #[serde(default)] note: String },
    /// Adds a note (an action, a decision) to an issue.
    IssueNote { id: u32, text: String, #[serde(default)] by: String, #[serde(default)] on: Option<NaiveDate> },
    /// Gives a role's work on tasks `uids` (all its tasks when empty) to a named person.
    RoleAssign { role: u32, person: u32, uids: Vec<u32> },
    /// Takes the pool's resources (same names): rates, units, availability, calendars; `add` brings the others too.
    PoolTake { from: Vec<Resource>, cals: Vec<Calendar>, add: bool },
    /// Replaces a custom field definition (empty alias and formula with no values removes it).
    FieldDef { def: CustomDef },
    /// Deletes a custom field: its definition and every task's value.
    DeleteField { key: String },
    CodeDef { old: Option<String>, def: Option<CodeDef> },
    /// Adds, changes or (when `risk` is None) removes a risk by id.
    Risk { id: u32, risk: Option<Risk> },
    /// Add (id 0), change or delete (None) a delay event.
    Delay { id: u32, ev: Option<DelayEvent> },
    /// Put a delay event's new activities into the plan.
    DelayFrag { id: u32 },
    /// Take the chosen kinds of change from a what-if scenario (see `scenario::KINDS`).
    Merge { from: Box<Project>, kinds: Vec<String> },
    /// Takes the chosen changes of another version of the plan (a vendor's revision), three ways
    /// against a starting point (see `merge`), as one step.
    Revision(Box<crate::merge::Take>),
    /// A change the user confirmed: it may change protected dates (see `protect`). Only the window
    /// sends it; scripts and assistants cannot.
    Confirm(Box<Op>),
    /// Sets a task list (steps, notebook, expenses, docs) from JSON.
    TaskList { uid: u32, field: String, value: serde_json::Value },
    /// Sets a resource list or value (rate tables, availability, custom) from JSON.
    ResJson { uid: u32, field: String, value: serde_json::Value },
    /// Stores window settings (views, tables, filters, styles, reports) under a key.
    Ui { key: String, value: serde_json::Value },
    /// Saves a named layout (replacing one of the same name), changes or renames `old`, or removes
    /// `old` (layout None). See `layouts`.
    Layout { old: Option<String>, layout: Option<crate::layouts::Layout> },
    /// The layout the plan opens with (a saved or built-in name; empty for none).
    LayoutDefault { name: String },
    /// Copies views library items into the plan (see `viewlib`): `with` holds the tables, filters and
    /// groups its layouts use (taken only where the plan lacks them); a name taken by something
    /// different is replaced, kept both ("Name (2)") or skipped, as `on_clash` says.
    LibraryUse { items: Vec<crate::viewlib::Item>, #[serde(default)] with: Vec<crate::viewlib::Item>, #[serde(default)] on_clash: crate::viewlib::Clash },
    /// Saves a report pack (replacing one of the same name), changes or renames `old`, or deletes `old` (pack None). See `pack`.
    Pack { old: Option<String>, pack: Option<crate::pack::Pack> },
    /// Writes the text of a report pack's narrative box for one period (its last day); empty text
    /// clears it. `draft` marks an assistant's text the user has not reviewed. See `pack::narr`.
    Narrative { pack: String, key: String, period: NaiveDate, text: String, draft: bool },
    /// Sets the company style of `kind` ("pptx" or "docx") of a saved report pack: the file's name and
    /// bytes (base64); empty `data` removes it. See `pack::style`.
    PackStyle { pack: String, kind: String, file: String, data: String },
    /// Adds, changes or (with no kind) removes the link from `pred` to `succ`.
    LinkSet { pred: u32, succ: u32, kind: Option<LinkType>, lag: String },
    Unlink { uids: Vec<u32> },
    MarkOnTrack { uids: Vec<u32> },
    /// Saves (or clears) the baseline of the given tasks, or of all tasks when empty.
    Baseline { uids: Vec<u32>, clear: bool, #[serde(default)] n: u8 },
    /// Locks or unlocks the baseline dates for typing (the plan opens locked).
    BaselineLock { unlocked: bool },
    Project { name: String, start: String, status: String, calendar: String, day_hours: f64, manual_default: bool },
    CalPut { old: Option<String>, cal: Calendar },
    CalDelete { name: String },
    ResInsert { name: String },
    ResSet { uid: u32, field: String, value: String },
    ResDelete { uids: Vec<u32> },
    Columns { cols: Vec<(String, i32)> },
    /// Many cell edits as one step (paste, fill, clear a range). Cells that cannot take the value
    /// are skipped; it fails only when none could be set.
    Cells { cells: Vec<(u32, String, String)> },
    /// Inserts a recurring task: a summary with one occurrence every `interval` working days, weeks or
    /// months from `start`, each held to its date by a Start No Earlier Than constraint.
    Recurring { at: usize, name: String, dur: String, every: String, interval: u32, count: u32, start: String },
    /// Renames a column (empty title restores the field's name).
    Title { key: String, title: String },
    /// Adds (k = None), replaces or (sheet = None) removes a spreadsheet tab.
    Sheet { k: Option<usize>, sheet: Option<SheetData> },
    /// Sets cell inputs on a spreadsheet tab (empty input clears the cell).
    SheetCells { k: usize, cells: Vec<(String, String)>, fmt: Option<String> },
    /// Sets the text formatting of task cells (column key, or "*" for the row); empty clears it.
    Style { cells: Vec<(u32, String, String)> },
    /// Sets the text formatting of spreadsheet cells.
    SheetStyle { k: usize, cells: Vec<(String, String)> },
    /// Sets a task's predecessors in other plans (links between plans).
    ExtSet { uid: u32, links: Vec<ExtLink> },
    /// Update Links: the progress a task that mirrors a task in another plan takes from it (% complete,
    /// actual start and finish, the work it holds and its planned %).
    LinkProgress { uid: u32, pct: f64, astart: Option<NaiveDate>, afinish: Option<NaiveDate>, work: i64, planned: Option<f64> },
    /// Sets a master plan's subplans (order and hierarchy).
    Subplans { list: Vec<SubPlan> },
    /// Sets the master a subplan belongs to (its file; empty for none).
    Master { file: String },
    /// Inserts (`count` > 0) or deletes (`count` < 0) whole rows or columns of a spreadsheet tab
    /// at `at` (0-based); formulas on every tab follow, as in a spreadsheet.
    SheetInsert { k: usize, cols: bool, at: u32, count: i32 },
    /// Adds sheet tabs brought in from a workbook, with the pictures they use (ids within the import,
    /// renumbered here) and each tab's frozen rows and columns; names that are taken get " (2)".
    AddSheets { sheets: Vec<SheetData>, pictures: Vec<Picture>, freeze: Vec<(String, u32, u32)> },
    /// Moves a spreadsheet tab from position `from` to `to`.
    SheetMove { from: usize, to: usize },
    /// Adds, replaces (`old`) or (rule None) removes a rule of credit.
    Credit { old: Option<String>, rule: Option<CreditRule> },
    /// Gives the tasks the steps of a rule of credit (from the plan or the built-in library).
    ApplyCredit { uids: Vec<u32>, rule: String },
    /// Adds, changes or (item None) removes a constraint-log entry by id (0 = new).
    Log { id: u32, item: Option<LogItem> },
    /// Saves the notes of a reporting period (replacing the same kind and end date).
    Note { note: PeriodNote },
    /// Adds (id 0), changes or removes (None) a picture in the plan's library.
    Picture { id: u32, pic: Option<Picture> },
    /// Replaces the pictures placed on sheet k.
    SheetImages { k: usize, images: Vec<SheetImage> },
    /// The charts on sheet `k` (the whole list).
    SheetCharts { k: usize, charts: Vec<SheetChart> },
    /// Adds a starter sheet built from the plan (`sheetstart::STARTERS`: weekly, procurement, cost, lookahead).
    SheetStarter { kind: String },
    /// Formats `range` of tab k as a table (`total`: with a total row; `style`: its accent), or changes the
    /// table that starts there (adds or takes off its total row, its style), or (`remove`) turns it back
    /// into plain cells.
    /// `nofilter`: a new table without filter buttons (a live list from the plan).
    SheetTable { k: usize, range: String, #[serde(default)] total: bool, #[serde(default)] style: String, #[serde(default)] remove: bool, #[serde(default)] nofilter: bool },
    /// Outlines rows (or `cols`) from..=to of tab k: act "group", "ungroup", "collapse", "expand" or "level"
    /// (show the lines above `level`, as a level button does).
    SheetOutline { k: usize, #[serde(default)] cols: bool, from: u32, #[serde(default)] to: u32, act: String, #[serde(default)] level: u8 },
    /// Sets notes on cells of tab k (empty text deletes the note).
    SheetNotes { k: usize, cells: Vec<(String, String)> },
    /// Inserts (or with `del` deletes) the cells of `range` on tab k: the cells below (`down`) or to the
    /// right move to make room (or close the gap), within the range's columns (rows); formulas follow.
    SheetShift { k: usize, range: String, down: bool, del: bool },
    /// Fill Series on tab k: the first cell of each column of `range` (each row, when not `down`) goes on
    /// by `step` (`kind`: linear, day, workday on the plan's calendar, month, year), up to `stop`.
    SheetSeries { k: usize, range: String, down: bool, kind: String, step: f64, stop: Option<f64> },
    /// Moves (or with `copy` copies) the cells of `range` on tab k so its top-left cell is at `to`, with
    /// their formats, styles, notes and merged cells. A move is a cut and paste: references to the moved
    /// cells follow them; a copy's formulas shift their relative references.
    SheetMoveCells { k: usize, range: String, to: String, copy: bool },
    /// Removes duplicate rows of a range on tab k: a row whose values in `cols` (0-based on the sheet;
    /// empty: every column) match an earlier row's goes, and the rows below move up within the range's
    /// columns. `header`: the first row is headings and stays.
    SheetDedupe { k: usize, range: String, cols: Vec<u32>, header: bool },
    /// Sets the plan's defined names (the whole list, as the Name Manager edits it).
    Names { names: Vec<DefName> },
    /// Shared plan mode on or off, and whether open copies leave a note of who has it open (see `shared`).
    Team { on: bool, presence: bool },
    Batch(Vec<Op>),
}

pub struct Doc {
    pub p: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    /// Earlier and later states, each with its scheduled dates (to tell what Undo and Redo move).
    undo: Vec<(Project, Option<Dates>)>,
    redo: Vec<(Project, Option<Dates>)>,
    /// What each step did, for the Undo and Redo lists (same order as `undo` and `redo`).
    undo_names: Vec<String>,
    redo_names: Vec<String>,
    /// The plan's scheduled dates (None until first needed).
    dates: Option<Dates>,
    /// What the last change (an edit, Undo or Redo) moved; None when it moved nothing.
    pub moved: Option<Moved>,
    /// The sheets' workbook kept between views (see `sheetlive`).
    pub live: std::sync::Mutex<crate::sheetlive::Live>,
    /// The plan as it was opened, kept at the first change (Changes since opened).
    opened: Option<std::sync::Arc<Project>>,
    /// The plan as last read from or written to its file (None: as opened): the starting point when
    /// the file changed on disk since (see `shared`).
    synced: Option<std::sync::Arc<Project>>,
    /// The file's size and time as last read or written.
    pub stamp: Option<Stamp>,
}

/// A file's size and modified time: when they differ from the last read or write, the file is read
/// again to tell whether someone else saved it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamp { pub len: u64, pub modified: Option<std::time::SystemTime> }
impl Stamp {
    pub fn of(path: &Path) -> Option<Stamp> { std::fs::metadata(path).ok().map(|m| Stamp { len: m.len(), modified: m.modified().ok() }) }
}

/// Saving is refused because the file changed on disk since it was read or written (the window asks).
pub const DISK_CHANGED: &str = "This plan changed on disk since you opened it."; // i18n

/// Tells one change's `Moved` from the next, across every open plan.
static STAMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// What a change from dates `a` to `b` (of plan `q`) moved, stamped; None when nothing moved.
fn noted(a: Option<&Dates>, b: &Dates, q: &Project) -> Option<Moved> {
    a.map(|a| impact::diff(a, b, q)).filter(|m| m.count > 0).map(|mut m| { m.stamp = STAMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed); m })
}

const UNDO_LIMIT: usize = 200;
/// Undo steps kept: 200, fewer for a very large plan (each step is a copy of the plan, about
/// 330 bytes a task), so the copies hold about a million tasks (some 330 MB) in all: 10 steps at
/// 100,000 tasks, never fewer.
pub fn undo_keep(tasks: usize) -> usize { (1_000_000 / tasks.max(1)).clamp(10, UNDO_LIMIT) }
/// The sheets a workbook export adds: no tab may take their names.
const RESERVED: [&str; 4] = ["plan", "resources", "tasks", "datumplan"];
/// A tab name a workbook can hold: 1 to 31 characters, none of []:*?/\, no apostrophe at either end.
fn sheet_name_ok(n: &str) -> Result<(), String> {
    if n.trim().is_empty() || n.chars().count() > 31 || n.contains(['[', ']', ':', '*', '?', '/', '\\']) || n.starts_with('\'') || n.ends_with('\'') {
        return Err("A sheet name has 1 to 31 characters, none of : \\ / ? * [ ], and does not start or end with an apostrophe.".into())
    }
    Ok(())
}

impl Doc {
    pub fn new(p: Project) -> Self {
        Self { p, path: None, dirty: false, undo: vec![], redo: vec![], undo_names: vec![], redo_names: vec![], dates: None, moved: None, live: Default::default(), opened: None, synced: None, stamp: None }
    }

    /// The sheets' live workbook (a command that panicked must not lock it out).
    pub fn sheets(&self) -> std::sync::MutexGuard<'_, crate::sheetlive::Live> { self.live.lock().unwrap_or_else(|e| e.into_inner()) }

    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    pub fn undo_len(&self) -> usize { self.undo.len() + self.redo.len() * 7919 }

    /// Applies `op` to a copy and keeps it only if the plan still schedules.
    /// `fmt` is the date format the user types in.
    pub fn apply(&mut self, op: Op, fmt: &str) -> Result<(), String> {
        // Locking is how the window is used, not an edit of the plan: no Undo step, nothing to save.
        if let Op::BaselineLock { unlocked } = op { self.p.baseline_unlocked = unlocked; return Ok(()) }
        let mut q = self.p.clone();
        let name = op_name(&op, &self.p);
        let confirmed = matches!(op, Op::Confirm(_));
        let correcting = if let Op::PeriodCorrect { period, .. } = op { Some(period) } else { None };
        exec(&mut q, op, fmt)?;
        q.normalize();
        crate::ledger::kept(&self.p, &q, correcting)?;
        if !confirmed { crate::protect::check(&self.p, &q, fmt)? }
        let s = sched::schedule(&q)?;
        if q == self.p {
            return Ok(());
        }
        let now = Dates::of(&q, &s);
        if self.opened.is_none() { self.opened = Some(std::sync::Arc::new(self.p.clone())) }
        if self.dates.is_none() { self.dates = Dates::schedule(&self.p).ok() }
        let before = self.dates.take();
        self.moved = noted(before.as_ref(), &now, &q);
        self.undo.push((std::mem::replace(&mut self.p, q), before));
        self.dates = Some(now);
        self.undo_names.push(name);
        let keep = undo_keep(self.p.tasks.len());
        if self.undo.len() > keep {
            self.undo.drain(..self.undo.len() - keep);
            self.undo_names.drain(..self.undo_names.len() - keep);
        }
        self.redo.clear();
        self.redo_names.clear();
        self.dirty = true;
        Ok(())
    }

    pub fn undo(&mut self) { self.history(false, 1) }

    /// The plan as it was opened (or made), before the first change since.
    pub fn opened(&self) -> &Project { self.opened.as_deref().unwrap_or(&self.p) }

    /// The plan as last read from or written to its file.
    pub fn synced(&self) -> &Project { self.synced.as_deref().unwrap_or_else(|| self.opened()) }

    /// The file on disk against this copy (unchanged when only its time changed).
    pub fn disk(&mut self) -> crate::shared::Disk {
        use crate::shared::Disk;
        let Some(path) = self.path.clone() else { return Disk::Same };
        let Some(now) = Stamp::of(&path) else { return Disk::Gone };
        if self.stamp.as_ref() == Some(&now) { return Disk::Same }
        let text = match read_limited(&path) { Ok(t) => t, Err(e) => return Disk::Unreadable(e) };
        let theirs = match Project::from_json(&text) { Ok(p) => p, Err(e) => return Disk::Unreadable(e) };
        let base = self.synced();
        if !base.id.is_empty() && !theirs.id.is_empty() && base.id != theirs.id { return Disk::Other(theirs.name) }
        if theirs == *base || serde_json::to_string_pretty(base).is_ok_and(|s| s == text) { self.stamp = Some(now); return Disk::Same }
        Disk::Changed(Box::new(theirs))
    }

    /// The version on disk taken in (merged): it is the starting point of the next comparison.
    pub fn took(&mut self, theirs: Project) {
        self.stamp = self.path.as_deref().and_then(Stamp::of);
        self.synced = Some(std::sync::Arc::new(theirs));
    }

    /// Reload: the version on disk replaces this one as one Undo step (Undo brings this one back).
    pub fn reload(&mut self, theirs: Project) {
        if self.opened.is_none() { self.opened = Some(std::sync::Arc::new(self.p.clone())) }
        let before = self.dates.take();
        let mut q = theirs.clone();
        q.baseline_unlocked = self.p.baseline_unlocked;
        self.undo.push((std::mem::replace(&mut self.p, q), before));
        self.undo_names.push("Reload from disk".into());
        self.redo.clear();
        self.redo_names.clear();
        self.moved = None;
        self.took(theirs);
        self.dirty = false;
    }

    /// Takes `steps` steps back (or forward with `redo`); `moved` says what they moved in all.
    pub fn history(&mut self, redo: bool, steps: usize) {
        let before = self.now();
        let mut done = false;
        for _ in 0..steps {
            let (from, to, nf, nt) = if redo { (&mut self.redo, &mut self.undo, &mut self.redo_names, &mut self.undo_names) } else { (&mut self.undo, &mut self.redo, &mut self.undo_names, &mut self.redo_names) };
            let Some((mut p, d)) = from.pop() else { break };
            p.baseline_unlocked = self.p.baseline_unlocked;
            // The history of saves is not undone (it is what the file holds).
            if p.team.log != self.p.team.log { p.team.log = std::mem::take(&mut self.p.team.log) }
            to.push((std::mem::replace(&mut self.p, p), self.dates.take()));
            nt.push(nf.pop().unwrap_or_default());
            self.dates = d;
            self.dirty = true;
            done = true;
        }
        if done {
            let now = self.now();
            self.moved = now.and_then(|now| noted(before.as_ref(), &now, &self.p));
        }
    }

    /// The plan's scheduled dates, scheduling it when they are not known yet.
    fn now(&mut self) -> Option<Dates> {
        if self.dates.is_none() { self.dates = Dates::schedule(&self.p).ok() }
        self.dates.clone()
    }


    /// What `op` would move, without changing anything.
    pub fn impact(&mut self, op: Op, fmt: &str) -> Result<Moved, String> {
        let now = self.now();
        impact::preview(&self.p, now.as_ref(), op, fmt)
    }

    pub fn undo_steps(&self) -> usize { self.undo.len() }
    /// The names of the steps Undo and Redo would take, the next one first (at most `n` of each).
    pub fn history_names(&self, n: usize) -> (Vec<String>, Vec<String>) {
        (self.undo_names.iter().rev().take(n).cloned().collect(), self.redo_names.iter().rev().take(n).cloned().collect())
    }

    pub fn redo(&mut self) { self.history(true, 1) }

    pub fn open(path: &Path) -> Result<Self, String> {
        let text = read_limited(path)?;
        let p = Project::from_json(&text).map_err(|e| if e.starts_with(crate::model::NEWER) { e } else { format!("This is not a Datum Plan file ({e}).") })?;
        let mut d = Self::new(p);
        d.path = Some(path.into());
        d.stamp = Stamp::of(path);
        Ok(d)
    }

    /// Saves to `path`; refused (`DISK_CHANGED`) when it is this plan's file and someone else saved it,
    /// or it cannot be read, since it was read or written: their work is never overwritten unasked.
    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        if self.path.as_deref() == Some(path) && !matches!(self.disk(), crate::shared::Disk::Same | crate::shared::Disk::Gone) { return Err(DISK_CHANGED.into()) }
        self.write(path)
    }

    /// Writes the plan to `path` whatever was there when it was last read (Keep mine takes the file as it
    /// is then). Should the plan's own file change on disk while this write is under way (someone else
    /// saved it), it is left as it is: this copy goes beside it (`shared::copy_name`) and the write is
    /// refused (`DISK_CHANGED`), so the window asks Compare / Reload / Keep mine.
    pub fn write(&mut self, path: &Path) -> Result<(), String> {
        if self.p.id.is_empty() { self.p.id = crate::model::new_id() }
        let expect = self.stamp.clone().filter(|_| self.path.as_deref() == Some(path));
        let base = self.synced();
        // Unchanged, gone, or only its time changed (the same plan as last read or written).
        let unchanged = || match (&expect, Stamp::of(path)) {
            (None, _) | (_, None) => true,
            (Some(a), Some(b)) => *a == b || read_limited(path).ok().and_then(|t| Project::from_json(&t).ok()).is_some_and(|q| q == *base),
        };
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let now = chrono::Local::now().naive_local();
        let mut aside = path.with_file_name(crate::shared::copy_name(&stem, now));
        for k in 2.. { if !aside.exists() { break } aside = path.with_file_name(format!("{} ({k}).dplan", crate::shared::copy_name(&stem, now).trim_end_matches(".dplan"))) }
        if !write_atomic_if(path, self.json().as_bytes(), &unchanged, &aside)? {
            let name = aside.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let note = format!("Nothing was overwritten: this copy was saved beside it as {name}."); // i18n
            return Err(format!("{DISK_CHANGED} {note}"));
        }
        self.path = Some(path.into());
        self.dirty = false;
        self.stamp = Stamp::of(path);
        self.synced = Some(std::sync::Arc::new(self.p.clone()));
        Ok(())
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(&self.p).unwrap_or_default()
    }
}

/// Tasks (with their subtasks) to put on the clipboard; levels start at 0.
/// The largest file Datum Plan opens or imports (a 100,000-task plan is about 60 MB).
pub const MAX_FILE: u64 = 300 * 1024 * 1024;

/// Reads a text file of at most `MAX_FILE` bytes (invalid UTF-8 is replaced, not fatal).
pub fn read_limited(path: &Path) -> Result<String, String> {
    let len = std::fs::metadata(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?.len();
    if len > MAX_FILE {
        return Err(format!("{} is {} MB; Datum Plan opens files up to {} MB.", path.display(), len / 1_048_576, MAX_FILE / 1_048_576));
    }
    std::fs::read(path).map(decode_text).map_err(|e| format!("Could not open {}: {e}", path.display()))
}

/// Text bytes as UTF-8, or else as Windows-1252 (the ANSI code page P6 and spreadsheets write on Windows).
pub fn decode_text(b: Vec<u8>) -> String {
    const HI: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|&c| if (0x80..0xa0).contains(&c) { HI.chars().nth(c as usize - 0x80).unwrap_or('?') } else { c as char }).collect())
}

/// Writes a file so that a crash or a full disk never leaves it half-written: the new content
/// goes to a temporary file next to it, which then replaces the old one in one step.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> { write_atomic_if(path, bytes, &|| true, path).map(|_| ()) }

/// Temporary files of this run are told apart by a counter (with the process id, across copies of the app).
static TMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `write_atomic`, asking `ok()` just before the new file replaces `path`: when it says no, the new file
/// is put at `aside` instead and `path` is left as it is (Ok(false)). Each write has its own temporary
/// file (never shared by two saves at once), removed when anything fails.
pub fn write_atomic_if(path: &Path, bytes: &[u8], ok: &dyn Fn() -> bool, aside: &Path) -> Result<bool, String> {
    use std::io::Write;
    let fail = |e: std::io::Error| format!("Could not save {}: {e}", path.display());
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "plan".into());
    let tmp = path.with_file_name(format!("{name}.{}-{}.saving", std::process::id(), TMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(fail)?;
    if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = std::fs::remove_file(&tmp);
        return Err(fail(e));
    }
    drop(f);
    let keep = ok();
    std::fs::rename(&tmp, if keep { path } else { aside }).map_err(|e| { let _ = std::fs::remove_file(&tmp); fail(e) })?;
    Ok(keep)
}

pub fn copy(p: &Project, uids: &[u32]) -> Vec<Task> {
    let mut keep = vec![false; p.tasks.len()];
    for i in idxs(p, uids) {
        p.subtree(i).for_each(|j| keep[j] = true);
    }
    let mut v: Vec<Task> = p.tasks.iter().zip(&keep).filter(|(_, k)| **k).map(|(t, _)| t.clone()).collect();
    let min = v.iter().map(|t| t.level).min().unwrap_or(0);
    v.iter_mut().for_each(|t| t.level -= min);
    // Resources travel by name: in another plan the same unique ID may be someone else.
    for t in v.iter_mut().filter(|t| !t.res.is_empty()) {
        let names: Vec<serde_json::Value> = t.res.iter().map(|a| p.res_idx(a.res).map_or(serde_json::Value::Null, |r| p.resources[r].name.clone().into())).collect();
        t.custom.insert(CLIP_RES.into(), names.into());
    }
    v
}

/// The key `copy` keeps the assigned resources' names under (taken off again by `Op::Paste`).
const CLIP_RES: &str = "@res";

fn idxs(p: &Project, uids: &[u32]) -> Vec<usize> {
    let mut v: Vec<usize> = uids.iter().filter_map(|&u| p.idx(u)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn shift(p: &mut Project, uids: &[u32], by: i8) {
    let mut done = HashSet::new();
    for i in idxs(p, uids) {
        let t = &p.tasks[i];
        let ok = if by > 0 { i > 0 && t.level <= p.tasks[i - 1].level } else { t.level > 0 };
        if done.contains(&i) || !ok {
            continue;
        }
        for j in p.subtree(i) {
            done.insert(j);
            p.tasks[j].level = (p.tasks[j].level as i8 + by) as u8;
        }
    }
}

fn move_rows(p: &mut Project, uids: &[u32], up: bool) {
    // Rows under a selected summary move with it; a row next to a selected row that cannot move stays too.
    let mut v: Vec<usize> = vec![];
    for i in idxs(p, uids) {
        if !v.last().is_some_and(|&j| p.subtree(j).contains(&i)) { v.push(i) }
    }
    if !up {
        v.reverse();
    }
    let sel: HashSet<u32> = v.iter().map(|&i| p.tasks[i].uid).collect();
    for uid in v.iter().map(|&i| p.tasks[i].uid).collect::<Vec<_>>() {
        let i = p.idx(uid).unwrap();
        let (r, lvl) = (p.subtree(i), p.tasks[i].level);
        if up {
            let mut k = i;
            while k > 0 && p.tasks[k - 1].level > lvl {
                k -= 1;
            }
            if k > 0 && p.tasks[k - 1].level == lvl {
                let k = p.subtree(k - 1).start;
                if sel.contains(&p.tasks[k].uid) { continue }
                p.tasks[k..r.end].rotate_right(r.len());
            }
        } else if r.end < p.tasks.len() && p.tasks[r.end].level == lvl {
            if sel.contains(&p.tasks[r.end].uid) { continue }
            let s = p.subtree(r.end);
            p.tasks[i..s.end].rotate_left(r.len());
        }
    }
}

/// Drag rows: the selected blocks (a summary with its tasks) go before `before` in their order.
fn move_to(p: &mut Project, uids: &[u32], before: Option<u32>) -> Result<(), String> {
    let mut blocks: Vec<std::ops::Range<usize>> = vec![];
    for i in idxs(p, uids) {
        if !blocks.last().is_some_and(|r| r.contains(&i)) { blocks.push(p.subtree(i)) }
    }
    if blocks.is_empty() { return Ok(()) }
    let moving: HashSet<usize> = blocks.iter().flat_map(|r| r.clone()).collect();
    if let Some(b) = before {
        let k = p.idx(b).ok_or("That task no longer exists.")?;
        if moving.contains(&k) { return Ok(()) } // dropped on itself: nothing moves
    }
    let mut taken: Vec<Task> = vec![];
    let mut rest: Vec<Task> = vec![];
    for (i, t) in std::mem::take(&mut p.tasks).into_iter().enumerate() {
        if moving.contains(&i) { taken.push(t) } else { rest.push(t) }
    }
    let at = before.and_then(|b| rest.iter().position(|t| t.uid == b)).unwrap_or(rest.len());
    // The rows take the level of the row they land before (at the end: the top level), never deeper
    // than one under the row above them.
    let want = rest.get(at).map_or(0, |t| t.level);
    let above = if at > 0 { rest[at - 1].level as i32 + 1 } else { 0 };
    let top = taken.iter().map(|t| t.level).min().unwrap_or(0) as i32;
    let d = (want as i32).min(above) - top;
    for t in taken.iter_mut() { t.level = (t.level as i32 + d).max(0) as u8; }
    rest.splice(at..at, taken);
    p.tasks = rest;
    Ok(())
}

/// WBS map: the branches of `uids` become the last children of `to` (0: the top level), or go just
/// before or after it as its siblings; each keeps its own outline below its top task.
fn move_branch(p: &mut Project, uids: &[u32], to: u32, place: &str) -> Result<(), String> {
    let mut blocks: Vec<std::ops::Range<usize>> = vec![];
    for i in idxs(p, uids) {
        if !blocks.last().is_some_and(|r| r.contains(&i)) { blocks.push(p.subtree(i)) }
    }
    if blocks.is_empty() { return Ok(()) }
    let moving: HashMap<usize, u8> = blocks.iter().flat_map(|r| r.clone().map(|i| (i, p.tasks[r.start].level))).collect();
    let tgt = if to == 0 { None } else { Some(p.idx(to).ok_or("That task no longer exists.")?) };
    if tgt.is_some_and(|k| moving.contains_key(&k)) { return Err("A branch cannot move under itself.".into()) }
    let (mut taken, mut rest): (Vec<(Task, u8)>, Vec<Task>) = (vec![], vec![]);
    for (i, t) in std::mem::take(&mut p.tasks).into_iter().enumerate() {
        match moving.get(&i) { Some(&top) => taken.push((t, top)), None => rest.push(t) }
    }
    let end = |v: &[Task], k: usize| { let l = v[k].level; let mut j = k + 1; while j < v.len() && v[j].level > l { j += 1 } j };
    let (at, level) = match tgt.map(|_| rest.iter().position(|t| t.uid == to).unwrap()) {
        None => (rest.len(), 0),
        Some(k) => match place { "before" => (k, rest[k].level), "after" => (end(&rest, k), rest[k].level), _ => (end(&rest, k), rest[k].level + 1) },
    };
    let moved: Vec<Task> = taken.into_iter().map(|(mut t, top)| { t.level = (t.level as i32 - top as i32 + level as i32).max(0) as u8; t }).collect();
    rest.splice(at..at, moved);
    p.tasks = rest;
    Ok(())
}

/// A short name for what an operation does, for the Undo list ("Edit Duration", "Move tasks").
/// Critical chain settings beyond the first ones (left out: kept as they are).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CcpmMore {
    pub pct: Option<f64>,
    pub min_days: Option<f64>,
    pub conf: Option<u8>,
    pub milestones: Option<bool>,
    pub late: Option<bool>,
    pub resource: Option<bool>,
    pub res_days: Option<f64>,
}

pub fn op_name(op: &Op, p: &Project) -> String {
    let field = |k: &str| crate::fields::task_fields().iter().find(|f| f.key == k).map(|f| f.name.clone())
        .or_else(|| k.strip_prefix("c:").and_then(|c| p.fields.iter().find(|f| f.key == c)).map(|f| if f.alias.is_empty() { f.key.clone() } else { f.alias.clone() }))
        .unwrap_or_else(|| k.to_string());
    let n = |v: usize, one: &str, many: &str| if v == 1 { one.to_string() } else { format!("{many} ({v})") };
    match op {
        Op::Insert { ms, .. } => if *ms { "New milestone".into() } else { "New task".into() },
        Op::InsertRows { rows, .. } => n(rows.len(), "New task", "New tasks"),
        Op::QuickAdd { .. } => "Quick add".into(),
        Op::Set { field: f, .. } => format!("Edit {}", field(f)),
        Op::Cells { cells } => {
            let mut keys: Vec<&str> = cells.iter().map(|c| c.1.as_str()).collect();
            keys.dedup();
            if keys.len() == 1 { format!("Edit {}{}", field(keys[0]), if cells.len() > 1 { format!(" ({} cells)", cells.len()) } else { String::new() }) } else { format!("Edit {} cells", cells.len()) }
        }
        Op::Delete { uids } => n(uids.len(), "Delete task", "Delete tasks"),
        Op::Indent { .. } => "Indent".into(),
        Op::Outdent { .. } => "Outdent".into(),
        Op::Move { .. } | Op::MoveTo { .. } | Op::MoveBranch { .. } => "Move tasks".into(),
        Op::AddTask { .. } => "New task".into(),
        Op::Link { .. } | Op::LinkSet { .. } => "Link tasks".into(),
        Op::Unlink { .. } => "Unlink tasks".into(),
        Op::Paste { tasks, .. } => n(tasks.len(), "Paste task", "Paste tasks"),
        Op::Batch(v) => v.first().map_or_else(|| "Change".into(), |o| op_name(o, p)),
        Op::Columns { .. } => "Columns".into(),
        Op::Style { .. } => "Format cells".into(),
        Op::Title { .. } => "Rename column".into(),
        Op::Project { .. } => "Project information".into(),
        Op::CalPut { .. } => "Change calendar".into(),
        Op::CalDelete { .. } => "Delete calendar".into(),
        Op::Ccpm { on, .. } => if *on { "Critical chain".into() } else { "Critical chain off".into() },
        Op::BufferStatus { .. } => "Buffer status".into(),
        Op::StatusDate { .. } => "Status date".into(),
        Op::UpdatePeriod(_) => "Update period".into(),
        Op::Hours { .. } => "Book hours".into(), // i18n
        Op::HoursFill { what, .. } => if what == "last" { "Copy last week" } else { "Fill planned hours" }.into(), // i18n
        Op::HoursApply(_) => "Apply hours to progress".into(), // i18n
        Op::BudgetSet { .. } => "Set budget".into(), // i18n
        Op::BudgetChange(c) => if c.id == 0 { "Add budget change" } else { "Edit budget change" }.into(), // i18n
        Op::BudgetStatus { status, .. } => match status.to_lowercase().as_str() { "approved" => "Approve budget change", "rejected" => "Reject budget change", "submitted" => "Submit budget change", _ => "Budget change back to draft" }.into(), // i18n
        Op::BudgetDelete { .. } => "Delete budget change".into(), // i18n
        Op::Funding { .. } => "Funding".into(), // i18n
        Op::IssueRules { .. } => "Threshold rules".into(), // i18n
        Op::IssueCheck { .. } => "Check thresholds".into(), // i18n
        Op::IssuePut { issue, .. } => if issue.id == 0 { "Add issue" } else { "Edit issue" }.into(), // i18n
        Op::IssueStatus { status, .. } => match status.to_lowercase().as_str() { "closed" => "Close issue", "resolved" => "Resolve issue", "in progress" => "Issue in progress", _ => "Reopen issue" }.into(), // i18n
        Op::IssueNote { .. } => "Add issue note".into(), // i18n
        Op::KeepDates { keep } => if *keep { "Keep work on its planned dates".into() } else { "Move unfinished work after the status date".into() },
        Op::UpdateProject { reschedule, .. } => if *reschedule { "Reschedule uncompleted work".into() } else { "Update work as complete".into() },
        Op::Baseline { clear, .. } => if *clear { "Clear baseline".into() } else { "Set baseline".into() },
        Op::Sheet { .. } | Op::SheetCells { .. } => "Edit sheet".into(),
        // Readable names for the rest (never an internal one such as "Project set").
        Op::ProjectSet { field: f, .. } => match f.as_str() {
            "opts" => "Schedule options", "periods" => "Reporting periods", "pct_decimals" => "Percent decimals", "name" => "Rename project",
            "status" => "Status date", "logo" | "pictures" => "Pictures", "currency" => "Currency", "company" | "client" | "manager" | "location" | "code" | "description" => "Project information",
            "health" => "Schedule check settings", "limits" => "Dashboard limits", "calendar" | "calendars" => "Change calendar", _ => "Project settings",
        }.into(),
        Op::Ui { key, .. } => match key.as_str() {
            "wrap" => "Wrap Text", "tables" | "rgw" => "Column widths",
            "gantt" => "Gantt style", "textStyles" => "Text styles", "cf" => "Conditional formatting", "filters" => "Filters", "dashboards" | "dashcards" => "Dashboard",
            "reports" => "Reports", "page" => "Page setup", "scurve" => "S-curve settings", "risk" => "Risk settings", "freeze" => "Freeze panes", "projectColor" | "projectRow" => "Project row",
            "chartLooks" => "Chart look", "tabName" => "Rename tab", "regNames" => "Rename register", _ => "View settings",
        }.into(),
        Op::Layout { old, layout } => match (old, layout) { (_, None) => "Delete layout", (Some(o), Some(l)) if o != &l.name => "Rename layout", _ => "Save layout" }.into(),
        Op::LayoutDefault { .. } => "Default layout".into(),
        Op::LibraryUse { .. } => "Use from views library".into(), // i18n
        Op::Pack { old, pack } => match (old, pack) { (_, None) => "Delete report pack", (Some(o), Some(k)) if o != &k.name => "Rename report pack", _ => "Save report pack" }.into(), // i18n
        Op::Narrative { draft, .. } => if *draft { "Draft report text" } else { "Write report text" }.into(), // i18n
        Op::PackStyle { data, .. } => if data.is_empty() { "Remove company style" } else { "Set company style" }.into(), // i18n
        Op::Level { .. } => "Level resources".into(),
        Op::Optimise { .. } => "Optimise resources".into(),
        Op::LocPut { loc } => if loc.id == 0 { "Add location" } else { "Change location" }.into(), // i18n
        Op::LocMove { .. } => "Move location".into(), // i18n
        Op::LocDelete { .. } => "Delete location".into(), // i18n
        Op::LocAssign { .. } => "Set location".into(), // i18n
        Op::LocFromCode { .. } => "Use code as locations".into(), // i18n
        Op::LocOpts { .. } => "Line of balance settings".into(), // i18n
        Op::Link4dModel { model } => if model.is_none() { "Remove 4D model" } else if p.model4d.model.is_some() { "Re-read 4D model" } else { "Link 4D model" }.into(), // i18n
        Op::Link4dLink { remove, .. } => if *remove { "Unlink objects" } else { "Link objects to tasks" }.into(), // i18n
        Op::Link4dRole { .. } => "Set 4D role".into(), // i18n
        Op::Link4dRules { .. } => "Change 4D rules".into(), // i18n
        Op::Link4dOpts { .. } => "4D link settings".into(), // i18n
        Op::Takt { delete, .. } => if *delete { "Remove takt train" } else { "Generate takt plan" }.into(), // i18n
        Op::Split { .. } => "Split task".into(),
        Op::Snapshot { .. } => "Close period".into(),
        Op::PeriodCorrect { .. } => "Correct closed period".into(), // i18n
        Op::MarkOnTrack { .. } => "Mark on track".into(),
        Op::BaselineLock { unlocked } => if *unlocked { "Unlock baseline".into() } else { "Lock baseline".into() },
        Op::ResInsert { .. } => "Add resource".into(),
        Op::ResSet { .. } | Op::ResJson { .. } => "Edit resource".into(),
        Op::ResDelete { .. } => "Delete resources".into(),
        Op::FieldDef { .. } => "Custom field".into(),
        Op::DeleteField { .. } => "Delete custom field".into(),
        Op::CodeDef { .. } => "Activity code".into(),
        Op::TaskList { .. } => "Edit task details".into(),
        Op::Recurring { .. } => "Recurring task".into(),
        Op::ExtSet { .. } => "Links to other plans".into(),
        Op::LinkProgress { .. } => "Update links".into(),
        Op::SheetStyle { .. } => "Format sheet cells".into(),
        Op::SheetInsert { .. } | Op::SheetShift { .. } => "Insert or delete cells".into(),
        Op::SheetSeries { .. } => "Fill series".into(),
        Op::SheetMoveCells { copy, .. } => if *copy { "Copy cells".into() } else { "Move cells".into() },
        Op::AddSheets { .. } => "Add sheets".into(),
        Op::SheetMove { .. } => "Move sheet".into(),
        Op::SheetCharts { .. } => "Edit chart".into(),
        Op::SheetImages { .. } => "Edit picture".into(),
        Op::SheetNotes { .. } => "Edit note".into(),
        Op::SheetStarter { .. } => "Starter sheet".into(),
        Op::SheetTable { remove, .. } => if *remove { "Convert to range".into() } else { "Format as table".into() },
        Op::SheetOutline { act, .. } => if act == "group" || act == "ungroup" { "Group".into() } else { "Show or hide detail".into() },
        Op::Names { .. } => "Defined names".into(),
        Op::Credit { .. } | Op::ApplyCredit { .. } => "Rules of credit".into(),
        Op::PoolTake { .. } => "Resource pool".into(),
        Op::RoleAssign { .. } | Op::WorkMove { .. } => "Reassign work".into(),
        Op::BoardMove { .. } => "Move card".into(),
        Op::Merge { .. } => "Merge scenario".into(),
        Op::Revision(t) => if t.keep { "Bring in revision".into() } else { "Merge with the saved file".into() },
        Op::Team { .. } => "Shared plan".into(),
        Op::Confirm(op) => op_name(op, p),
        Op::AdoptSetup { .. } => "Apply setup".into(),
        Op::DayWork { .. } | Op::Interim { .. } => "Record progress".into(),
        _ => {
            // Otherwise the operation's own name in words: CalPut → "Cal put".
            let d = format!("{op:?}");
            let k = d.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("Change");
            let mut w = String::new();
            for (i, c) in k.chars().enumerate() { if i > 0 && c.is_uppercase() { w.push(' '); w.extend(c.to_lowercase()) } else { w.push(c) } }
            w
        }
    }
}

fn level_at(p: &Project, at: usize) -> u8 {
    p.tasks.get(at).or_else(|| p.tasks.last()).map_or(0, |t| t.level)
}

fn yes(v: &str) -> bool {
    matches!(v.trim().to_lowercase().as_str(), "yes" | "y" | "true" | "1" | "on")
}

fn set_pct(p: &mut Project, i: usize, n: f64) -> Result<(), String> { set_pct_by(p, i, n, None) }

/// Like `set_pct`, with the actual dates from schedule `s` (one schedule for many tasks, not one each).
/// Task `i`'s % complete by time `dd` as scheduled in `s`: its work done by then (leaving out the
/// pauses of a split task), to the nearest % so the remaining work keeps the planned finish; under
/// What Update Project would do through `through`: tasks given progress, actual starts and finishes
/// filled in, and (rescheduling) unstarted tasks moved after the date; nothing is changed.
#[derive(serde::Serialize, Debug, PartialEq, Default)]
/// `kept`: unstarted tasks due before the date that keep a constraint of their own (rescheduling never replaces one).
pub struct UpdatePreview { pub progress: usize, pub starts: usize, pub finishes: usize, pub moved: usize, pub kept: usize }

pub fn update_preview(p: &Project, through: &str, reschedule: bool, fmt: &str) -> Result<UpdatePreview, String> {
    let mut q = p.clone();
    exec(&mut q, Op::UpdateProject { through: through.into(), reschedule }, fmt)?;
    let mut r = UpdatePreview::default();
    let due = if reschedule { reschedule_due(p, parse::date_in(through, fmt)?)? } else { vec![] };
    r.kept = due.iter().filter(|&&i| !can_hold(&p.tasks[i])).count();
    for (a, b) in p.tasks.iter().zip(&q.tasks) {
        r.progress += usize::from(b.pct > a.pct);
        r.starts += usize::from(a.act_start.is_none() && b.act_start.is_some());
        r.finishes += usize::from(a.act_finish.is_none() && b.act_finish.is_some());
        r.moved += usize::from(a.cdate != b.cdate || a.constraint != b.constraint);
    }
    Ok(r)
}

/// Unstarted tasks planned to start before the day after `d` (as planned, without the status date; a start
/// at the end of a day's work counts as the next working morning).
pub(crate) fn reschedule_due(p: &Project, d: NaiveDate) -> Result<Vec<usize>, String> {
    let s = sched::schedule(&Project { status: None, ..p.clone() })?;
    let dd = at(d) + DAY;
    Ok((0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i] && sched::mirrored(&p.tasks[i]).is_none()
        && p.tasks[i].act_start.is_none() && p.tasks[i].pct == 0.0 && (if p.tasks[i].dur > 0 { s.cals[s.ci[i]].next_start(s.es[i]) } else { s.es[i] }) < dd).collect())
}

/// Can rescheduling hold the task back with a Start No Earlier Than without losing a constraint of its own?
pub(crate) fn can_hold(t: &Task) -> bool { matches!(t.constraint, Constraint::ASAP | Constraint::SNET) }

/// 100 % until it is finished.
pub(crate) fn planned_pct(p: &Project, s: &sched::Sched, i: usize, dd: i64) -> f64 {
    let c = &s.cals[s.ci[i]];
    let gaps = load::pauses(c, s.es[i], &p.tasks[i].splits, p.tasks[i].dur, 0);
    if dd <= s.es[i] { 0.0 } else if dd >= s.ef[i] { 100.0 } else { round_pct(load::worked(c, s.es[i], dd, &gaps) as f64 * 100.0 / load::worked(c, s.es[i], s.ef[i], &gaps).max(1) as f64).min(99.99) }
}

fn set_pct_by(p: &mut Project, i: usize, n: f64, s: Option<&sched::Sched>) -> Result<(), String> {
    let n = round_pct(n);
    let needs = (n > 0.0 && p.tasks[i].act_start.is_none()) || (n >= 100.0 && p.tasks[i].act_finish.is_none());
    let (es, ef) = match (needs, s) { (false, _) => (0, 0), (true, Some(s)) => (s.es[i], s.ef[i]), (true, None) => { let s = sched::schedule(p)?; (s.es[i], s.ef[i]) } };
    // Actual dates filled in from the plan are never after the status date: work planned for later
    // that is reported done (or started) now happened by the status date.
    let cap = |d: NaiveDate| p.status.map_or(d, |st| d.min(st));
    let (st, fin) = (cap(date_of(es)), cap(date_of((ef - 1).max(es))));
    let t = &mut p.tasks[i];
    t.pct = n;
    if n <= 0.0 {
        (t.act_start, t.act_finish) = (None, None);
    } else {
        let a = *t.act_start.get_or_insert(st);
        t.act_finish = if n >= 100.0 { Some(t.act_finish.unwrap_or(fin.max(a))) } else { None };
    }
    Ok(())
}

pub(crate) fn set(p: &mut Project, i: usize, field: &str, value: &str, fmt: &str) -> Result<(), String> { set_by(p, i, field, value, fmt, None) }

/// "b3start" → (3, false), "b0finish" → (0, true): the baseline date fields that can be typed in.
pub(crate) fn baseline_field(f: &str) -> Option<(u8, bool)> {
    let r = f.strip_prefix('b')?;
    let (n, end) = if let Some(n) = r.strip_suffix("start") { (n, false) } else { (r.strip_suffix("finish")?, true) };
    n.parse::<u8>().ok().filter(|&n| n <= 10).map(|n| (n, end))
}

/// A baseline date typed in (only while the baseline is unlocked): the time of day stays, and the
/// baseline duration follows the task's calendar between the two dates.
fn set_baseline(p: &mut Project, i: usize, n: u8, end: bool, v: &str, fmt: &str) -> Result<(), String> {
    let name = if n == 0 { "baseline".to_string() } else { format!("baseline {n}") };
    if !p.baseline_unlocked { return Err(format!("The {name} is locked. Unlock it in Progress › Unlock Baseline to change its dates.")) }
    let Some(b) = p.tasks[i].bls.get(&n).cloned() else { return Err(format!("This task has no {name} yet: save one with Progress › Set Baseline first.")) };
    let d = parse::date_in(v, fmt)?;
    let mut b2 = b.clone();
    if end { b2.finish = crate::cal::at(d) + b.finish.rem_euclid(crate::cal::DAY) } else { b2.start = crate::cal::at(d) + b.start.rem_euclid(crate::cal::DAY) }
    if b2.finish < b2.start { return Err(if end { "That baseline finish is before the baseline start.".into() } else { "That baseline start is after the baseline finish.".into() }) }
    let cn = p.tasks[i].cal.clone().unwrap_or_else(|| p.calendar.clone());
    if let Some(c) = p.calendars.iter().find(|c| c.name == cn) { b2.dur = if b.dur == 0 && b.start == b.finish && b2.start == b2.finish { 0 } else { crate::cal::WorkCal::new(c).between(b2.start, b2.finish) } }
    p.tasks[i].bls.insert(n, b2);
    Ok(())
}

/// `set`, with % complete and task mode taking their dates from schedule `s` when given.
fn set_by(p: &mut Project, i: usize, field: &str, value: &str, fmt: &str, s: Option<&sched::Sched>) -> Result<(), String> {
    let v = value.trim();
    if let Some((n, end)) = baseline_field(field) { return set_baseline(p, i, n, end, v, fmt) }
    // A task that mirrors a task in another plan takes its progress from there (Update Links).
    if matches!(field, "pct" | "phys" | "astart" | "afinish" | "adur" | "rem" | "qtydone" | "expfinish") {
        if let Some(x) = sched::mirrored(&p.tasks[i]).and(p.tasks[i].ext.first()) {
            return Err(format!("This task's progress comes from “{}” in {}: update it there, then Project › Update Links.", x.name, x.plan));
        }
    }
    // Progress typed in is measured progress.
    if matches!(field, "pct" | "phys" | "astart" | "afinish" | "adur" | "rem" | "qtydone") { p.tasks[i].assumed = false }
    let any_row = field.starts_with("c:") || field.starts_with("code:") || matches!(field, "name" | "notes" | "code" | "preds" | "active" | "timeline" | "deadline" | "protect" | "priority" | "costaccount" | "responsible" | "hyperlink" | "style" | "fixedcost" | "location");
    if p.is_summary(i) && !any_row {
        return Err(format!("A summary task's {field} comes from the tasks under it."));
    }
    let date = |s: &str| -> Result<Option<NaiveDate>, String> { if s.is_empty() { Ok(None) } else { parse::date_in(s, fmt).map(Some) } };
    let day = p.day_min;
    let uid = p.tasks[i].uid;
    if let Some(key) = field.strip_prefix("c:") {
        let val = custom_value(p, key, value, fmt)?;
        match val { serde_json::Value::Null => { p.tasks[i].custom.remove(key); } v => { p.tasks[i].custom.insert(key.into(), v); } }
        return Ok(());
    }
    if let Some(code) = field.strip_prefix("code:") {
        if let Some(def) = p.codes.iter().find(|c| c.name == code) {
            if !v.is_empty() && !def.values.iter().any(|x| x.value == v) {
                return Err(format!("\"{v}\" is not a value of the {code} code. Add it in Project › Activity Codes."));
            }
        }
        if v.is_empty() { p.tasks[i].codes.remove(code); } else { p.tasks[i].codes.insert(code.into(), v.into()); }
        return Ok(());
    }
    match field {
        "name" => p.tasks[i].name = v.into(),
        "notes" => p.tasks[i].notes = value.into(),
        "code" => p.tasks[i].code = v.into(),
        "dur" => {
            let (m, u, e) = parse::dur_any(v, day)?;
            // Fixed work: the work stays, so the units follow the new duration.
            let old = p.tasks[i].dur;
            if p.tasks[i].task_type == TaskType::FixedWork && old > 0 && m > 0 { scale_work_units(p, i, old as f64 / m as f64) }
            let t = &mut p.tasks[i];
            (t.dur, t.unit, t.elapsed) = (m, u, e);
        }
        "work" => {
            let (m, _) = parse::dur(if v.chars().all(|c| c.is_ascii_digit() || c == '.') { format!("{v}h") } else { v.to_string() }.as_str(), day)?;
            let units: f64 = work_units(p, i);
            if units <= 0.0 {
                return Err("Assign a work resource before entering work.".into());
            }
            let t = &mut p.tasks[i];
            // Work typed for the task replaces hours typed per day (they would otherwise keep setting it).
            for a in &mut t.res { a.daily.clear() }
            if t.task_type == TaskType::FixedDuration && t.dur > 0 {
                let f = m as f64 / (t.dur as f64 * units);
                for a in &mut t.res { a.units *= f; }
            } else {
                t.dur = (m as f64 / units).round() as i64;
            }
        }
        "type" => p.tasks[i].task_type = match v.to_lowercase().replace(' ', "").as_str() {
            "fixedunits" => TaskType::FixedUnits, "fixedwork" => TaskType::FixedWork, "fixedduration" => TaskType::FixedDuration,
            _ => return Err("Task type is Fixed Duration, Fixed Units or Fixed Work.".into()),
        },
        "effort" => p.tasks[i].effort = yes(v),
        // The work contour of every person on the task: a name, or "Custom: 10, 40, 100, 40, 10".
        "contour" => {
            let (name, parts) = v.split_once(':').unwrap_or((v, ""));
            let c = if v.trim().is_empty() { Contour::Flat } else {
                Contour::parse(name.trim()).ok_or("Work contour is Flat, Back Loaded, Front Loaded, Double Peak, Early Peak, Late Peak, Bell, Turtle or Custom: 10, 40, 100 …")?
            };
            let curve: Vec<f64> = if c == Contour::Custom {
                let w: Result<Vec<f64>, _> = parts.split([',', ';', ' ']).map(str::trim).filter(|x| !x.is_empty()).map(|x| x.trim_end_matches('%').parse::<f64>()).collect();
                let w = w.map_err(|_| "Write a custom contour as Custom: 10, 40, 100, 40, 10 (the effort in equal parts of the task).")?;
                if w.len() < 2 || w.len() > 100 || w.iter().any(|x| !x.is_finite() || *x < 0.0) || w.iter().sum::<f64>() <= 0.0 {
                    return Err("A custom contour needs 2 to 100 parts, none negative and not all zero.".into());
                }
                w
            } else { vec![] };
            if p.tasks[i].res.is_empty() { return Err("Assign people to the task before choosing a work contour.".into()) }
            for a in &mut p.tasks[i].res { (a.contour, a.curve, a.daily) = (c, curve.clone(), vec![]) }
        }
        "ignore_rc" => p.tasks[i].ignore_rc = yes(v),
        "acttype" => {
            let t = &mut p.tasks[i];
            t.act_type = match v.to_lowercase().replace([' ', '-'], "").as_str() {
                "task" | "taskdependent" => ActType::Task, "resourcedependent" => ActType::ResourceDep, "levelofeffort" | "loe" => ActType::Loe,
                "startmilestone" => ActType::StartMs, "finishmilestone" => ActType::FinishMs, "wbssummary" => ActType::WbsSummary,
                _ => return Err("Activity type is Task Dependent, Resource Dependent, Level of Effort, Start Milestone, Finish Milestone or WBS Summary.".into()),
            };
            if matches!(t.act_type, ActType::StartMs | ActType::FinishMs) { t.dur = 0; }
        }
        "pcttype" => p.tasks[i].pct_type = match v.to_lowercase().as_str() { "units" => PctType::Units, "physical" => PctType::Physical, _ => PctType::Duration },
        "phys" => p.tasks[i].phys = v.trim_end_matches('%').trim().parse::<u8>().map_err(|_| "Enter a number from 0 to 100.")?.min(100),
        "priority" => p.tasks[i].priority = if v.is_empty() { None } else { Some(v.parse::<u16>().map_err(|_| "Priority is a number from 0 to 1000.")?.min(1000)) },
        "fixedcost" => { let unit = 10f64.powi(p.currency.decimals.min(4) as i32); p.tasks[i].fixed_cost = (money(v)? * unit).round() / unit }
        "accrual" => p.tasks[i].accrual = match v.to_lowercase().chars().next() { Some('s') => Accrual::Start, Some('e') => Accrual::End, _ => Accrual::Prorated },
        "costaccount" => p.tasks[i].cost_account = v.into(),
        "responsible" => p.tasks[i].responsible = v.into(),
        "hyperlink" => p.tasks[i].hyperlink = v.into(),
        "leveldelay" => p.tasks[i].level_delay = if v.is_empty() { 0 } else { parse::dur(v, day)?.0 },
        "qty" | "qtydone" => {
            let n: f64 = if v.is_empty() { 0.0 } else { v.replace(',', "").parse().map_err(|_| "Enter a quantity, like 120 or 37.5.")? };
            if !(0.0..1e12).contains(&n) { return Err("Enter a quantity of 0 or more.".into()) }
            let t = &mut p.tasks[i];
            if field == "qty" { t.qty = n } else { t.qty_done = n }
            // Installed quantities measure physical progress.
            if t.qty > 0.0 { (t.pct_type, t.phys) = (PctType::Physical, (t.qty_done / t.qty * 100.0).clamp(0.0, 100.0).round() as u8) }
        }
        "qtyunit" => p.tasks[i].qty_unit = v.into(),
        "safe" | "focused" => {
            let m = if v.is_empty() { 0 } else { parse::dur(v, day)?.0 };
            let on = p.ccpm.as_ref().is_some_and(|c| c.on);
            let t = &mut p.tasks[i];
            if t.buffer.is_some() { return Err("A buffer's size comes from its chain: rebuild the buffers instead (Schedule › Critical Chain).".into()) }
            if field == "safe" { t.safe = m; if !on && m > 0 { t.dur = m } } else { t.focused = m; if on && m > 0 { t.dur = m } }
        }
        "dmin" | "dmax" => {
            let m = if v.is_empty() { 0 } else { parse::dur(v, day)?.0 };
            if field == "dmin" { p.tasks[i].dmin = m } else { p.tasks[i].dmax = m }
        }
        "style" => p.tasks[i].style = serde_json::from_str(value).unwrap_or(serde_json::Value::Null),
        "pct" => set_pct_by(p, i, v.trim_end_matches('%').trim().parse::<f64>().ok().filter(|n| (0.0..=100.0).contains(n)).ok_or("Enter a number from 0 to 100 (up to 2 decimals, e.g. 8.32).")?, s)?,
        "adur" => {
            let m = parse::dur_for(v, day, p.tasks[i].elapsed)?;
            // More actual work than planned: the task took that long.
            if m > p.tasks[i].dur && p.tasks[i].dur > 0 { p.tasks[i].dur = m }
            let d = p.tasks[i].dur.max(1);
            set_pct(p, i, if m >= d { 100.0 } else { round_pct(m as f64 * 100.0 / d as f64).min(99.99) })?;
        }
        "rem" => {
            // Within the duration it sets the progress; more remaining work than that never undoes the
            // work done: the duration grows (a task not started just takes the new duration).
            let m = parse::dur_for(v, day, p.tasks[i].elapsed)?;
            let t = &p.tasks[i];
            let d = t.dur.max(1);
            let pct = if m <= 0 { 100.0 } else { round_pct(100.0 - m.min(d) as f64 * 100.0 / d as f64).min(99.99) };
            if m <= d && (pct >= t.pct || t.act_start.is_none()) {
                return set_pct(p, i, pct);
            }
            let done = if t.act_start.is_some() { (t.dur as f64 * t.pct / 100.0).round() as i64 } else { 0 };
            let t = &mut p.tasks[i];
            t.dur = done + m;
            if t.act_start.is_some() { (t.pct, t.act_finish) = (round_pct(done as f64 * 100.0 / (done + m) as f64).min(99.99), None) }
        }
        "start" => {
            let d = date(v)?;
            let t = &mut p.tasks[i];
            // A task under way started when it did: its start is the actual start.
            if let (Some(_), Some(n)) = (t.act_start, d) {
                if t.act_finish.is_some_and(|f| f < n) { return Err("That start is after the task's actual finish.".into()) }
                t.act_start = d;
            } else if t.manual {
                t.mstart = d;
            } else if d.is_some() {
                (t.constraint, t.cdate) = (Constraint::SNET, d);
            } else if t.constraint == Constraint::SNET {
                (t.constraint, t.cdate) = (Constraint::ASAP, None);
            }
        }
        "finish" => {
            let d = date(v)?.ok_or("Type a finish date.")?;
            // A finished task's finish is its actual finish (and its duration follows).
            if p.tasks[i].act_finish.is_some() {
                if p.tasks[i].act_start.is_some_and(|a| d < a) { return Err("That finish is before the task's actual start.".into()) }
                p.tasks[i].act_finish = Some(d);
            }
            // A milestone stays one: it moves to the end of that day.
            let t = &mut p.tasks[i];
            if t.dur == 0 && t.act_start.is_none() {
                if t.manual { t.mstart = Some(d) } else { (t.constraint, t.cdate) = (Constraint::FNET, Some(d)) }
                return Ok(());
            }
            let s = sched::schedule(p)?;
            let c = &s.cals[s.ci[i]];
            // The typed finish wins over an expected finish.
            p.tasks[i].exp_finish = None;
            let t = &p.tasks[i];
            if t.act_start.is_some() && t.act_finish.is_none() && t.pct > 0.0 && t.pct < 100.0 && s.rs[i] > s.es[i] {
                // A task under way: its remaining work runs from where it resumes (after the status date) to
                // the typed day; the % complete stays, so the duration grows or shrinks with the work left.
                let rem = c.between(s.rs[i], c.end_of(d));
                if rem <= 0 { return Err(format!("The work left on this task resumes on {}: type a finish on or after it, or mark the task complete.", crate::cal::date_of(s.rs[i]))) }
                let pct = t.pct as i64;
                p.tasks[i].dur = rem * 100 / (100 - pct);
                return Ok(());
            }
            p.tasks[i].dur = c.between(s.es[i], c.end_of(d)).max(0);
        }
        "preds" => {
            let ids: Vec<u32> = p.tasks.iter().map(|t| t.uid).collect();
            let links = parse::preds(v, &ids, day)?;
            if links.iter().any(|l| l.pred == uid) {
                return Err("A task cannot be its own predecessor.".into());
            }
            p.tasks[i].preds = links;
        }
        "res" => {
            let before = work_units(p, i);
            let mut res = parse::res(v, p)?;
            // People already on the task keep their rate table and work contour.
            for a in &mut res {
                if let Some(o) = p.tasks[i].res.iter().find(|o| o.res == a.res) { (a.table, a.contour, a.curve, a.daily) = (o.table, o.contour, o.curve.clone(), o.daily.clone()) }
            }
            p.tasks[i].res = res;
            let after = work_units(p, i);
            // Fixed work, or effort-driven fixed units: the work stays and the duration changes.
            let t = &mut p.tasks[i];
            if before > 0.0 && after > 0.0 && (t.task_type == TaskType::FixedWork || (t.effort && t.task_type == TaskType::FixedUnits)) {
                t.dur = (t.dur as f64 * before / after).round() as i64;
            } else if before > 0.0 && after > 0.0 && t.effort && t.task_type == TaskType::FixedDuration {
                // Effort-driven fixed duration: the work stays, shared out by lower units.
                scale_work_units(p, i, before / after);
            }
        }
        "ctype" => {
            let c = parse::constraint(v)?;
            if matches!(c, Constraint::ASAP | Constraint::ALAP) {
                p.tasks[i].cdate = None;
            } else if p.tasks[i].cdate.is_none() {
                let s = sched::schedule(p)?;
                let ends = matches!(c, Constraint::FNET | Constraint::FNLT | Constraint::MFO);
                p.tasks[i].cdate = Some(date_of(if ends { (s.ef[i] - 1).max(s.es[i]) } else { s.es[i] }));
            }
            p.tasks[i].constraint = c;
        }
        "cdate" => {
            let t = &mut p.tasks[i];
            t.cdate = date(v)?;
            if t.cdate.is_some() && matches!(t.constraint, Constraint::ASAP | Constraint::ALAP) {
                t.constraint = Constraint::SNET;
            } else if t.cdate.is_none() {
                t.constraint = Constraint::ASAP;
            }
        }
        "deadline" => p.tasks[i].deadline = date(v)?,
        "protect" => p.tasks[i].protect = yes(v),
        "expfinish" => p.tasks[i].exp_finish = date(v)?,
        // A chainage: a number (km, m or any unit), "12+500" read as 12.5, or empty for none.
        "locfrom" | "locto" => {
            let v = v.trim();
            let x = if v.is_empty() { None } else {
                // Station form: kilometres + metres (12+500 is 12.5, 12+50 is 12.05).
                let n = match v.split_once('+') {
                    Some((a, b)) if !a.is_empty() && !b.is_empty() && b.chars().all(|c| c.is_ascii_digit() || c == '.') => a.trim().parse::<f64>().ok().zip(b.parse::<f64>().ok()).map(|(k, m)| k + m.copysign(if a.trim().starts_with('-') { -1.0 } else { 1.0 }) / 1000.0),
                    _ => v.replace(',', "").parse::<f64>().ok(),
                };
                Some(n.filter(|x| x.is_finite() && x.abs() < 1e9).ok_or("Type a chainage as a number, such as 12.5 or 12+500.")?)
            };
            if field == "locfrom" { p.tasks[i].loc_from = x } else { p.tasks[i].loc_to = x }
        }
        // A location: its path (Building A › Level 1), its name when only one has it, or empty for none.
        "location" => {
            let l = &p.locations.list;
            let at: HashMap<u32, usize> = l.iter().enumerate().map(|(k, x)| (x.id, k)).collect();
            let key = |s: &str| s.split(['›', '>']).map(str::trim).collect::<Vec<_>>().join(" › ").to_lowercase();
            let id = if v.is_empty() { 0 } else {
                let want = key(v);
                let by_path: Vec<u32> = l.iter().filter(|x| crate::lob::path(l, &at, x.id).to_lowercase() == want).map(|x| x.id).collect();
                let by_name: Vec<u32> = l.iter().filter(|x| x.name.to_lowercase() == want).map(|x| x.id).collect();
                match (by_path.as_slice(), by_name.as_slice()) {
                    ([id], _) | ([], [id]) => *id,
                    ([], []) => return Err(format!("There is no location \"{v}\". Add it in Locations (Schedule › Locations).")),
                    _ => return Err(format!("More than one location is called \"{v}\": type its path, such as Building A › Level 1.")),
                }
            };
            p.tasks[i].location = id;
        }
        "cal" => {
            if !v.is_empty() && !p.calendars.iter().any(|c| c.name == v) {
                return Err(format!("There is no calendar called \"{v}\". Add it in Project › Change Working Time."));
            }
            p.tasks[i].cal = Some(v.to_string()).filter(|c| !c.is_empty());
        }
        "mode" => {
            let manual = v.to_lowercase().starts_with('m');
            if manual && p.tasks[i].mstart.is_none() {
                let es = match s { Some(s) => s.es[i], None => sched::schedule(p)?.es[i] };
                p.tasks[i].mstart = Some(date_of(es));
            }
            p.tasks[i].manual = manual;
        }
        "active" => p.tasks[i].inactive = !yes(v),
        "timeline" => p.tasks[i].timeline = yes(v),
        "astart" => {
            let d = date(v)?;
            let t = &mut p.tasks[i];
            t.act_start = d;
            if d.is_none() {
                (t.act_finish, t.pct) = (None, 0.0);
            }
        }
        "afinish" => {
            let d = date(v)?;
            if d.is_some() {
                if p.tasks[i].act_start.is_none() {
                    set_pct(p, i, 1.0)?;
                }
                p.tasks[i].pct = 100.0;
            } else if p.tasks[i].pct == 100.0 {
                p.tasks[i].pct = 99.0;
            }
            p.tasks[i].act_finish = d;
        }
        f => return Err(format!("{f} is calculated and cannot be edited.")),
    }
    Ok(())
}

/// Total units of work resources on task `i`.
fn work_units(p: &Project, i: usize) -> f64 {
    p.tasks[i].res.iter().filter(|a| p.res_idx(a.res).is_some_and(|k| p.resources[k].kind == ResKind::Work)).map(|a| a.units).sum()
}

/// Multiplies the units of task `i`'s work resources by `f`.
fn scale_work_units(p: &mut Project, i: usize, f: f64) {
    let work: Vec<bool> = p.tasks[i].res.iter().map(|a| p.res_idx(a.res).is_some_and(|k| p.resources[k].kind == ResKind::Work)).collect();
    for (a, w) in p.tasks[i].res.iter_mut().zip(work) { if w { a.units *= f } }
}

fn money(v: &str) -> Result<f64, String> {
    let t: String = v.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
    if t.is_empty() { Ok(0.0) } else { t.parse::<f64>().ok().filter(|x| x.abs() < 1e15).ok_or_else(|| format!("\"{v}\" is not an amount.")) }
}

/// Checks and converts a custom field value for key `key` (text1, number2, flag3, date1, cost1,
/// duration1, start1, finish1, outline1). Empty clears it.
pub(crate) fn custom_value(p: &Project, key: &str, value: &str, fmt: &str) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let v = value.trim();
    let def = p.fields.iter().find(|d| d.key == key);
    if let Some(d) = def {
        if !d.formula.is_empty() {
            return Err(format!("{} is calculated by a formula and cannot be typed in.", if d.alias.is_empty() { key } else { &d.alias }));
        }
        if d.restrict && !v.is_empty() && !d.lookup.iter().any(|x| x.value.eq_ignore_ascii_case(v)) {
            return Err(format!("\"{v}\" is not in the list for this field."));
        }
    }
    if v.is_empty() {
        return Ok(serde_json::Value::Null);
    }
    let kind = key.trim_start_matches('r').trim_end_matches(|c: char| c.is_ascii_digit());
    Ok(match kind {
        "number" => json!(v.replace(',', "").parse::<f64>().map_err(|_| format!("\"{v}\" is not a number."))?),
        "cost" => json!(money(v)?),
        "flag" => json!(yes(v)),
        "duration" => json!(parse::dur(v, p.day_min)?.0),
        "date" | "start" | "finish" => json!(parse::date_in(v, fmt)?.to_string()),
        _ => json!(v),
    })
}

fn insert_rows(p: &mut Project, at: usize, rows: Vec<Vec<(String, String)>>, fmt: &str) -> Result<(), String> {
    let at = at.min(p.tasks.len());
    let level = level_at(p, at);
    let mut later = vec![];
    let n = rows.len();
    for (k, row) in rows.into_iter().enumerate() {
        let t = p.new_task("", level, p.day_min);
        p.tasks.insert(at + k, t);
        for (f, v) in row {
            if f == "preds" { later.push((at + k, v)) } else if !v.trim().is_empty() || f == "name" { set(p, at + k, &f, &v, fmt)? }
        }
    }
    // Predecessor IDs are the ones the user saw before the rows went in.
    let shift_ids = |v: &str, n: usize| v.split([',', ';']).map(|tok| {
        let tok = tok.trim();
        let cut = tok.find(|c: char| !c.is_ascii_digit()).unwrap_or(tok.len());
        match tok[..cut].parse::<usize>() { Ok(id) if id > at => format!("{}{}", id + n, &tok[cut..]), _ => tok.to_string() }
    }).collect::<Vec<_>>().join(",");
    later.into_iter().try_for_each(|(i, v)| set(p, i, "preds", &shift_ids(&v, n), fmt))
}

fn res_set(p: &mut Project, uid: u32, field: &str, v: &str) -> Result<(), String> {
    let i = p.res_idx(uid).ok_or("That resource no longer exists.")?;
    let v = v.trim();
    let num = |s: &str| -> Result<f64, String> { s.trim_end_matches('%').replace(',', "").trim().parse::<f64>().ok().filter(|x| x.abs() < 1e12).ok_or_else(|| format!("\"{s}\" is not a number (up to a trillion).")) };
    let r = &mut p.resources[i];
    match field {
        "name" if v.is_empty() => return Err("A resource needs a name.".into()),
        "name" => r.name = v.into(),
        "kind" => r.kind = match v.to_lowercase().chars().next() { Some('m') => ResKind::Material, Some('c') => ResKind::Cost, _ => ResKind::Work },
        "group" => r.group = v.into(),
        "max" => r.max = num(v)? / if v.ends_with('%') || num(v)? > 10.0 { 100.0 } else { 1.0 },
        "rate" | "per_use" | "ovt" => {
            let x = num(v)?;
            // Table A's undated (else earliest) row prices the work: keep it in step.
            let a = r.tables.first_mut().and_then(|t| t.iter_mut().min_by_key(|x| x.from));
            match field {
                "rate" => { r.rate = x; if let Some(a) = a { a.std = x } }
                "per_use" => { r.per_use = x; if let Some(a) = a { a.per_use = x } }
                _ => { r.ovt = x; if let Some(a) = a { a.ovt = x } }
            }
        }
        "label" => r.label = v.into(),
        "initials" => r.initials = v.into(),
        "email" => r.email = v.into(),
        "country" => r.country = v.chars().take(60).collect(),
        "role" => r.role = yes(v),
        "code" => r.code = v.into(),
        "notes" => r.notes = v.into(),
        f => return Err(format!("{f} cannot be edited.")),
    }
    let name = p.resources[i].name.clone();
    if p.resources.iter().filter(|r| r.name.eq_ignore_ascii_case(&name)).count() > 1 {
        return Err(format!("There is already a resource called \"{name}\"."));
    }
    Ok(())
}

pub(crate) fn exec(p: &mut Project, op: Op, fmt: &str) -> Result<(), String> {
    match op {
        Op::Insert { at, name, ms } => {
            let at = at.min(p.tasks.len());
            let t = p.new_task(name.trim(), level_at(p, at), if ms { 0 } else { p.day_min });
            p.tasks.insert(at, t);
        }
        Op::InsertRows { at, rows } => insert_rows(p, at, rows, fmt)?,
        Op::QuickAdd { at, text } => {
            let row = parse::quick(&text);
            if row[0].1.is_empty() {
                return Err("Start with the task name, like: Pour slab 5d after 4 @Crew.".into());
            }
            insert_rows(p, at, vec![row], fmt)?;
        }
        Op::Paste { at, mut tasks } => {
            let at = at.min(p.tasks.len());
            let base = level_at(p, at);
            let map: HashMap<u32, u32> = tasks.iter().enumerate().map(|(k, t)| (t.uid, p.next_uid + k as u32)).collect();
            p.next_uid += tasks.len() as u32;
            for t in &mut tasks {
                t.uid = map[&t.uid];
                t.level += base;
                t.preds.retain_mut(|l| map.get(&l.pred).map(|&u| l.pred = u).is_some());
                // Assignments go to this plan's resource of the same name, or are dropped.
                if let Some(serde_json::Value::Array(names)) = t.custom.remove(CLIP_RES) {
                    let key = |n: &str| n.trim().to_lowercase();
                    t.res = t.res.iter().zip(&names).filter_map(|(a, n)| { let n = key(n.as_str()?); Some(Assign { res: p.resources.iter().find(|r| key(&r.name) == n)?.uid, ..a.clone() }) }).collect();
                }
            }
            // Pasted copies get fresh Activity IDs.
            let mut taken: HashSet<String> = p.tasks.iter().map(|t| t.code.clone()).collect();
            let mut next = p.next_code();
            for t in tasks.iter_mut().filter(|t| !t.code.is_empty()) {
                if taken.contains(&t.code) {
                    while taken.contains(&next) {
                        let n: u32 = next.trim_start_matches(p.id_prefix.as_str()).parse().unwrap_or(p.id_start);
                        // The numbers ran out: the copy keeps no Activity ID.
                        let Some(m) = n.checked_add(p.id_step.max(1)) else { next.clear(); break };
                        next = format!("{}{}", p.id_prefix, m);
                    }
                    t.code = next.clone();
                }
                taken.insert(t.code.clone());
            }
            p.tasks.splice(at..at, tasks);
        }
        Op::Delete { uids } => {
            let gone: HashSet<usize> = idxs(p, &uids).into_iter().flat_map(|i| p.subtree(i)).collect();
            let mut i = 0;
            p.tasks.retain(|_| (!gone.contains(&i), i += 1).0);
        }
        Op::Set { uid, field, value } => {
            let i = p.idx(uid).ok_or("That task no longer exists.")?;
            set(p, i, &field, &value, fmt)?;
        }
        Op::Indent { uids } => shift(p, &uids, 1),
        Op::Outdent { uids } => shift(p, &uids, -1),
        Op::Move { uids, up } => move_rows(p, &uids, up),
        Op::MoveTo { uids, before } => move_to(p, &uids, before)?,
        Op::AddTask { near, child, name } => {
            let (at, level) = if near == 0 { (p.tasks.len(), 0) } else {
                let i = p.idx(near).ok_or("That task no longer exists.")?;
                (p.subtree(i).end, p.tasks[i].level + child as u8)
            };
            let t = p.new_task(name.trim(), level, p.day_min);
            p.tasks.insert(at, t);
        }
        Op::MoveBranch { uids, to, place } => move_branch(p, &uids, to, &place)?,
        Op::Link { uids } => {
            let v = idxs(p, &uids);
            if v.len() < 2 {
                return Err("Select two or more tasks to link.".into());
            }
            for w in v.windows(2) {
                let pred = p.tasks[w[0]].uid;
                let t = &mut p.tasks[w[1]];
                if !t.preds.iter().any(|l| l.pred == pred) {
                    t.preds.push(Link { pred, kind: LinkType::FS, lag: 0, pct: false, elapsed: false });
                }
            }
        }
        Op::LinkSet { pred, succ, kind, lag } => {
            let i = p.idx(succ).ok_or("That task no longer exists.")?;
            p.idx(pred).ok_or("There is no such predecessor.")?;
            if pred == succ {
                return Err("A task cannot be its own predecessor.".into());
            }
            let (lag, pct, elapsed) = parse::lag(&lag, p.day_min)?;
            let t = &mut p.tasks[i];
            let at = t.preds.iter().position(|l| l.pred == pred);
            match (kind, at) {
                (Some(kind), Some(k)) => t.preds[k] = Link { pred, kind, lag, pct, elapsed },
                (Some(kind), None) => t.preds.push(Link { pred, kind, lag, pct, elapsed }),
                (None, Some(k)) => { t.preds.remove(k); }
                (None, None) => {}
            }
        }
        Op::Level { uids, clear } => {
            if clear { crate::level::clear(p, &uids) } else { crate::level::level(p, &uids)?; }
        }
        Op::Optimise { uids, option, settings, delays } => {
            if let Some(x) = settings { x.check()?; p.optimise = Some(x) }
            if !delays.is_empty() { crate::optimise::apply(p, &uids, &delays) } else if !option.is_empty() {
                let o = crate::optimise::optimise(p, &uids, &p.optimise.clone().unwrap_or_default())?;
                let c = o.options.iter().find(|c| c.key == option).ok_or_else(|| format!("No option {option}: finish, peak, balanced or levelling."))?;
                crate::optimise::apply(p, &uids, &c.delays.clone());
            }
        }
        Op::LocPut { loc } => { crate::lob::put(p, loc)?; }
        Op::LocMove { id, parent, before } => crate::lob::mv(p, id, parent, before)?,
        Op::LocDelete { ids } => crate::lob::delete(p, &ids),
        Op::LocAssign { uids, loc } => { crate::lob::assign(p, &uids, loc)?; }
        Op::LocFromCode { code, parent } => { crate::lob::from_code(p, &code, parent)?; }
        Op::LocOpts { opts } => { opts.check()?; p.locations.opts = opts }
        Op::Link4dModel { model } => crate::link4d::set_model(p, model),
        Op::Link4dLink { objects, tasks, role, remove } => { crate::link4d::link(p, &objects, &tasks, role, remove)?; }
        Op::Link4dRole { objects, role } => { crate::link4d::set_role(p, &objects, role)?; }
        Op::Link4dRules { rules } => crate::link4d::set_rules(p, rules)?,
        Op::Link4dOpts { opts } => { let mut l = (*p.model4d).clone(); l.opts = opts; p.model4d = crate::carry::Shared::new(l) }
        Op::Takt { train, delete } => if delete { crate::takt::remove(p, train.id)? } else { crate::takt::generate(p, train)?; },
        Op::Ccpm { on, share, method, feeding, level, reset, more } => {
            if !on { crate::ccpm::turn_off(p); return Ok(()) }
            let mut c = p.ccpm.clone().unwrap_or_default();
            if let Some(x) = share { if !(0.05..=1.0).contains(&x) { return Err("The focused share is between 5 % and 100 % of the safe duration.".into()) } c.share = x }
            if let Some(m) = method {
                use crate::ccpm::BufMethod as M;
                c.method = match m.to_lowercase().as_str() { "half" | "50%" | "cut" => M::Half, "ssq" | "rsss" | "root" => M::Ssq, "pct" | "percent" => M::Pct, "risk" => M::Risk,
                    _ => return Err("Buffer sizing is half (50 % of the safety removed), ssq (root of the sum of squares), pct (a share of the chain) or risk (from the risk analysis).".into()) }
            }
            if let Some(f) = feeding { c.feeding = f }
            if let Some(l) = level { c.level = l }
            let m = more;
            if let Some(x) = m.pct { if !(0.05..=2.0).contains(&x) { return Err("The buffer share is between 5 % and 200 % of the chain.".into()) } c.pct = x }
            if let Some(x) = m.min_days { if !(0.0..=1000.0).contains(&x) { return Err("The smallest buffer is from 0 to 1000 days.".into()) } c.min_days = x }
            if let Some(x) = m.conf { if ![50, 80, 90].contains(&x) { return Err("The confidence is 50, 80 or 90 %.".into()) } c.conf = x }
            if let Some(x) = m.res_days { if !(0.0..=100.0).contains(&x) { return Err("The resource alert is from 0 to 100 days ahead.".into()) } c.res_days = x }
            if let Some(x) = m.milestones { c.milestones = x }
            if let Some(x) = m.late { c.late = x }
            if let Some(x) = m.resource { c.resource = x }
            // Rebuilding: durations typed while it was on are the focused ones.
            if p.ccpm.as_ref().is_some_and(|x| x.on) { for t in p.tasks.iter_mut().filter(|t| t.safe > 0 && t.buffer.is_none() && t.pct < 100.0) { t.focused = t.dur } }
            crate::ccpm::turn_on(p, c, reset)?;
        }
        Op::BufferStatus { date } => {
            let d = if date.trim().is_empty() { p.status.ok_or("Set a status date first, or give a date.")? } else { parse::date(&date)? };
            crate::ccpm::status(p, d)?;
        }
        Op::Split { uid, after, gap } => {
            let i = p.idx(uid).ok_or("That task no longer exists.")?;
            let t = &mut p.tasks[i];
            if after <= 0 || after >= t.dur || gap <= 0 {
                return Err("Split inside the task's work, with a pause of at least a minute.".into());
            }
            t.splits.retain(|(a, _)| *a != after);
            t.splits.push((after, gap));
            t.splits.sort_unstable();
        }
        Op::DayWork { uid, res, day, hours } => {
            let i = p.idx(uid).ok_or("That task no longer exists.")?;
            let k = p.res_idx(res).ok_or("That resource no longer exists.")?;
            if p.resources[k].kind != ResKind::Work { return Err("Hours per day are for people and equipment (work resources).".into()) }
            let ai = p.tasks[i].res.iter().position(|a| a.res == res).ok_or("That person is not on the task.")?;
            let h: f64 = hours.trim().trim_end_matches(['h', 'H']).trim().replace(',', ".").parse().ok().filter(|h: &f64| h.is_finite() && *h >= 0.0 && *h <= 24.0)
                .ok_or("Type the hours for that day, 0 to 24.")?;
            let day = NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d").map_err(|_| "That is not a date.")?;
            let s = sched::schedule(p)?;
            if s.summary[i] { return Err("Type hours on the tasks under a summary.".into()) }
            // The task's working days, and each one's minutes for this person as the plan has them now.
            let (c, t) = (&s.cals[s.ci[i]], &p.tasks[i]);
            let gaps = crate::load::pauses(c, s.es[i], &t.splits, t.dur, 0);
            let days = crate::load::working_days(c, s.es[i], s.ef[i], &gaps);
            let at = days.iter().position(|&d| d == crate::cal::at(day).div_euclid(DAY)).ok_or("That day is not a working day of the task.")?;
            let l = crate::load::compute(p, &s);
            let mut v: Vec<f64> = days.iter().map(|&d| l.assign_daily.get(&(k, i, d)).copied().unwrap_or(0.0)).collect();
            v[at] = (h * 60.0).round();
            if v.iter().sum::<f64>() <= 0.0 { return Err("At least one day needs hours; to take the person off, remove them from Resource Names.".into()) }
            p.tasks[i].res[ai].daily = v;
        }
        Op::Interim { n } => {
            let s = sched::schedule(p)?;
            let n = n.clamp(1, 10);
            for (i, t) in p.tasks.iter_mut().enumerate() {
                t.custom.insert(format!("start{n}"), serde_json::json!(date_of(s.es[i]).to_string()));
                t.custom.insert(format!("finish{n}"), serde_json::json!(date_of((s.ef[i] - 1).max(s.es[i])).to_string()));
            }
        }
        Op::StatusDate { date } => p.status = if date.trim().is_empty() { None } else { Some(parse::date_in(&date, fmt)?) },
        Op::UpdatePeriod(u) => crate::period::apply(p, u, fmt)?,
        Op::Hours { cells, add } => crate::timesheet::book(p, &cells, add)?,
        Op::HoursFill { what, res, tasks, week } => { let c = crate::timesheet::fill(p, &what, &res, &tasks, week)?; crate::timesheet::book(p, &c, false)? }
        Op::HoursApply(a) => crate::timesheet::apply(p, &a)?,
        Op::BudgetSet { set, remove } => crate::budget::set(p, &set, &remove)?,
        Op::BudgetChange(c) => { crate::budget::put(p, c)?; }
        Op::BudgetStatus { id, status, by, on } => crate::budget::status(p, id, &status, &by, on)?,
        Op::BudgetDelete { id } => crate::budget::delete(p, id)?,
        Op::Funding { funds } => crate::budget::funding(p, funds)?,
        Op::IssueRules { rules } => crate::issues::set_rules(p, rules)?,
        Op::IssueCheck { on } => { crate::issues::check(p, fmt, on)?; }
        Op::IssuePut { issue, on } => { crate::issues::put(p, issue, on)?; }
        Op::IssueStatus { id, status, by, on, note } => crate::issues::status(p, id, &status, &by, on, &note)?,
        Op::IssueNote { id, text, by, on } => crate::issues::note(p, id, &text, &by, on)?,
        Op::KeepDates { keep } => (p.opts.keep_unstarted, p.opts.keep_started) = (keep, keep),
        Op::UpdateProject { through, reschedule } => {
            let d = parse::date_in(&through, fmt)?;
            if reschedule {
                // A Start No Earlier Than the next day; a constraint of the task's own (a deadline, a
                // fixed start) is never replaced, and a later Start No Earlier Than stays as it is.
                let next = d.succ_opt().ok_or("Date out of range.")?;
                for i in reschedule_due(p, d)? {
                    let t = &mut p.tasks[i];
                    if can_hold(t) && !(t.constraint == Constraint::SNET && t.cdate.is_some_and(|c| c >= next)) { (t.constraint, t.cdate) = (Constraint::SNET, Some(next)) }
                }
                p.status = Some(d);
                return Ok(());
            }
            // As planned: the dates without the status date, which holds unstarted work after it.
            let s = sched::schedule(&Project { status: None, ..p.clone() })?;
            let dd = at(d) + DAY;
            let mirror: Vec<bool> = p.tasks.iter().map(|t| sched::mirrored(t).is_some()).collect();
            // The new status date first: actual dates are never after it.
            p.status = Some(d);
            for i in (0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i] && !mirror[i]) {
                let done = planned_pct(p, &s, i, dd);
                if done > p.tasks[i].pct {
                    set_pct_by(p, i, done, Some(&s))?;
                    p.tasks[i].assumed = true;
                }
            }
        }
        Op::Snapshot { label, comment } => { let sn = crate::ledger::close(p, label, comment, fmt)?; p.snapshots.push(sn) }
        Op::PeriodCorrect { period, reason, by, on, values } => crate::ledger::correct(p, period, &reason, &by, on, &values, fmt)?,
        Op::Health { h } => {
            let l = &h.limits;
            if ![l.pct, l.high_float, l.high_dur, l.long_lag, l.index].iter().all(|x| x.is_finite() && (0.0..=10_000.0).contains(x)) || h.weights.values().any(|w| !w.is_finite() || !(0.0..=100.0).contains(w)) {
                return Err("Limits and weights must be numbers from 0 up (weights up to 100).".into());
            }
            p.health = h;
        }
        Op::AdoptSetup { from, parts } => crate::setupshare::adopt(p, &from, &parts)?,
        Op::Modules { on } => {
            if let Some(x) = on.iter().find(|x| !crate::contract::MODULES.iter().any(|m| m.0 == x.as_str())) { return Err(format!("Unknown module: {x}.")) }
            p.modules = crate::contract::MODULES.iter().map(|m| m.0.to_string()).filter(|k| on.contains(k)).collect();
        }
        // Blocks change only by moving cards (BoardMove), so settings sent from a stale copy cannot bring one back.
        Op::Board { b } => { let mut b = b; b.blocked = std::mem::take(&mut p.board.blocked); crate::board::clean(&mut b); p.board = b; }
        Op::RoleAssign { role, person, uids } => { crate::roles::assign(p, role, person, &uids)?; }
        Op::WorkMove { uid, from, to, start } => { for o in crate::workload::move_ops(p, uid, from, to, &start, fmt)? { exec(p, o, fmt)?; } }
        Op::BoardMove { kind, id, to, date, reason } => {
            let (ops, blocked) = crate::board::move_ops(p, &kind, id, &to, &date, &reason, fmt)?;
            for o in ops { exec(p, o, fmt)?; }
            p.board.blocked = blocked;
        }
        Op::Contract { c } => { let mut c = *c; crate::contract::clean(&mut c); p.contract = c; }
        Op::Documents { r } => { let mut r = *r; crate::docreg::clean(&mut r); p.documents = r; }
        Op::Procurement { r } => { let mut r = *r; crate::procure::clean(&mut r); p.procurement = r; }
        Op::Hse { h } => { let mut h = *h; crate::hse::clean(&mut h); p.hse = h; }
        Op::PoolTake { from, cals, add } => { crate::portfolio::take(p, &from, &cals, add); }
        Op::ProjectSet { field, value } => {
            let mut v = serde_json::to_value(&*p).map_err(|e| e.to_string())?;
            if v.get(&field).is_none() || matches!(field.as_str(), "tasks" | "resources" | "format" | "next_uid") {
                return Err(format!("{field} cannot be set here."));
            }
            v[&field] = value;
            let unlocked = p.baseline_unlocked;
            *p = serde_json::from_value(v).map_err(|e| format!("That value does not fit {field}: {e}"))?;
            p.baseline_unlocked = unlocked;
            p.pct_decimals = p.pct_decimals.min(2);
            p.limits.clean();
        }
        Op::FieldDef { def } => {
            if crate::sheet::is_excel(&def.formula) {
                let c = crate::fields::Calc::new(p, fmt, p.start);
                crate::sheet::check(&def.formula, |n| c.key_of(n).is_some())?;
                crate::sheet::check_column_names(p, &def.formula)?;
            } else if !def.formula.trim().is_empty() {
                crate::formula::parse(&def.formula).map_err(|e| format!("Formula: {e}"))?;
            }
            p.fields.retain(|d| d.key != def.key);
            if !(def.alias.is_empty() && def.formula.is_empty() && def.lookup.is_empty() && def.indicators.is_empty()) {
                p.fields.push(def);
            }
        }
        Op::DeleteField { key } => {
            p.fields.retain(|d| d.key != key);
            p.tasks.iter_mut().for_each(|t| { t.custom.remove(&key); });
        }
        Op::CodeDef { old, def } => {
            if let Some(o) = &old {
                p.codes.retain(|c| &c.name != o);
            }
            if let Some(d) = def {
                if d.name.trim().is_empty() {
                    return Err("An activity code needs a name.".into());
                }
                if let Some(o) = old.filter(|o| *o != d.name) {
                    for t in &mut p.tasks {
                        if let Some(v) = t.codes.remove(&o) { t.codes.insert(d.name.clone(), v); }
                    }
                }
                p.codes.retain(|c| c.name != d.name);
                p.codes.push(d);
            }
        }
        Op::Credit { old, rule } => {
            if let Some(o) = &old { p.credit.retain(|r| &r.name != o) }
            if let Some(r) = rule {
                if r.name.trim().is_empty() || r.steps.iter().map(|x| x.1).sum::<f64>() <= 0.0 { return Err("A rule needs a name and steps whose weights add up to more than 0.".into()) }
                p.credit.retain(|x| x.name != r.name);
                p.credit.push(r);
            }
        }
        Op::ApplyCredit { uids, rule } => {
            let r = p.credit.iter().find(|r| r.name == rule).cloned().or_else(|| crate::progress::credit_library().into_iter().find(|r| r.name == rule)).ok_or(format!("There is no rule of credit called \"{rule}\"."))?;
            let idx: Vec<usize> = uids.iter().filter_map(|u| p.idx(*u)).filter(|&i| !p.is_summary(i)).collect();
            if idx.is_empty() { return Err("Select the tasks to apply the rule to.".into()) }
            for i in idx {
                let t = &mut p.tasks[i];
                t.steps = r.steps.iter().map(|(n, w)| Step { name: n.clone(), weight: *w, done: false }).collect();
                (t.pct_type, t.phys) = (PctType::Physical, 0);
            }
        }
        Op::Log { id, item } => {
            p.log.retain(|x| x.id != id || id == 0);
            if let Some(mut x) = item {
                if p.idx(x.uid).is_none() { return Err("Choose the task this constraint holds up.".into()) }
                x.id = if id == 0 { p.log.iter().map(|x| x.id).max().unwrap_or(0) + 1 } else { id };
                if x.status.is_empty() { x.status = "Open".into() }
                p.log.push(x);
                p.log.sort_by_key(|x| x.id);
            }
        }
        Op::Revision(t) => crate::merge::take_in(p, *t, fmt)?,
        Op::Team { on, presence } => { p.team.on = on; p.team.presence = presence }
        Op::Confirm(op) => exec(p, *op, fmt)?,
        Op::Merge { from, kinds } => {
            if let Some(k) = kinds.iter().find(|k| !crate::scenario::KINDS.iter().any(|x| x.0 == k.as_str())) { return Err(format!("Unknown kind of change: {k}.")) }
            let q = crate::scenario::merge(p, &from, &kinds);
            crate::sched::schedule(&q)?;
            *p = q;
        }
        Op::DelayFrag { id } => {
            let e = p.delays.iter().find(|e| e.id == id).cloned().ok_or("That delay event no longer exists.")?;
            if e.frag.is_empty() { return Err("This event has no new activities.".into()) }
            crate::delay::add_fragnet(p, &e);
        }
        Op::Delay { id, ev } => {
            p.delays.retain(|r| r.id != id);
            if let Some(mut e) = ev {
                if e.extend.iter().any(|x| !(0..=crate::model::MAX_SPAN).contains(&x.1)) || e.frag.iter().any(|f| !(0..=crate::model::MAX_SPAN).contains(&f.dur)) { return Err("Durations must be from 0 up.".into()) }
                e.id = if id == 0 { p.delays.iter().map(|r| r.id).max().unwrap_or(0) + 1 } else { id };
                p.delays.push(e);
                p.delays.sort_by_key(|r| r.id);
            }
        }
        Op::Risk { id, risk } => {
            p.risks.retain(|r| r.id != id);
            if let Some(mut r) = risk {
                r.id = if id == 0 { p.risks.iter().map(|r| r.id).max().unwrap_or(0) + 1 } else { id };
                p.risks.push(r);
                p.risks.sort_by_key(|r| r.id);
            }
        }
        Op::TaskList { uid, field, value } => {
            let i = p.idx(uid).ok_or("That task no longer exists.")?;
            let t = &mut p.tasks[i];
            let e = |x: serde_json::Error| x.to_string();
            match field.as_str() {
                "steps" => t.steps = serde_json::from_value(value).map_err(e)?,
                "notebook" => t.notebook = serde_json::from_value(value).map_err(e)?,
                "expenses" => t.expenses = serde_json::from_value(value).map_err(e)?,
                "docs" => t.docs = serde_json::from_value(value).map_err(e)?,
                "splits" => t.splits = serde_json::from_value(value).map_err(e)?,
                f => return Err(format!("{f} is not a task list.")),
            }
            // Weighted steps measure physical progress.
            let w: f64 = t.steps.iter().map(|s| s.weight.max(0.0)).sum();
            if field == "steps" && w > 0.0 {
                t.phys = (t.steps.iter().filter(|s| s.done).map(|s| s.weight.max(0.0)).sum::<f64>() * 100.0 / w).round() as u8;
            }
        }
        Op::ResJson { uid, field, value } => {
            let k = p.res_idx(uid).ok_or("That resource no longer exists.")?;
            let r = &mut p.resources[k];
            let e = |x: serde_json::Error| x.to_string();
            match field.as_str() {
                "tables" => r.tables = serde_json::from_value(value).map_err(e)?,
                "avail" => r.avail = serde_json::from_value(value).map_err(e)?,
                "custom" => r.custom = serde_json::from_value(value).map_err(e)?,
                "cal" => r.cal = value.as_str().filter(|s| !s.is_empty()).map(String::from),
                "exceptions" => r.exceptions = serde_json::from_value(value).map_err(e)?,
                f => return Err(format!("{f} cannot be set here.")),
            }
        }
        Op::Layout { old, layout } => crate::layouts::put(p, old, layout)?,
        Op::LayoutDefault { name } => crate::layouts::set_default(p, &name)?,
        Op::LibraryUse { items, with, on_clash } => crate::viewlib::apply(p, items, with, on_clash)?,
        Op::Pack { old, pack } => crate::pack::put(p, old, pack)?,
        Op::Narrative { pack, key, period, text, draft } => crate::pack::narr::write(p, &pack, &key, period, &text, draft)?,
        Op::PackStyle { pack, kind, file, data } => crate::pack::style::set(p, &pack, &kind, &file, &data)?,
        Op::Ui { key, value } => {
            if !p.ui.is_object() {
                p.ui = serde_json::json!({});
            }
            p.ui[&key] = value;
        }
        Op::Unlink { uids } => {
            let set: HashSet<u32> = uids.iter().copied().collect();
            for t in &mut p.tasks {
                let me = set.contains(&t.uid);
                t.preds.retain(|l| if set.len() == 1 { !me && !set.contains(&l.pred) } else { !(me && set.contains(&l.pred)) });
            }
        }
        Op::MarkOnTrack { uids } => {
            let dd = at(p.status.ok_or("Set a status date first: Progress › Update Period (its first step), or Progress › Status Date.")?) + DAY;
            // On track means as planned: the dates before the status date holds unstarted work back.
            let s = sched::schedule(&Project { status: None, ..p.clone() })?;
            // (a task that mirrors one in another plan takes its progress from there)
            let mirror: Vec<bool> = p.tasks.iter().map(|t| sched::mirrored(t).is_some()).collect();
            for i in idxs(p, &uids).into_iter().filter(|&i| !s.summary[i] && !mirror[i]) {
                let n = planned_pct(p, &s, i, dd);
                if n != p.tasks[i].pct { p.tasks[i].assumed = n > 0.0 }
                // On track: it ends when planned, so an expected finish no longer applies.
                p.tasks[i].exp_finish = None;
                set_pct_by(p, i, n, Some(&s))?;
            }
        }
        Op::BaselineLock { unlocked } => p.baseline_unlocked = unlocked,
        Op::Baseline { uids, clear, n } => {
            let s = sched::schedule(p)?;
            let l = load::compute(p, &s);
            let all = uids.is_empty();
            let pick: HashSet<u32> = uids.into_iter().collect();
            // Each work resource's part of the work, with their trade now (kept if people change later).
            let mut parts: HashMap<usize, Vec<crate::model::BlRes>> = HashMap::new();
            for (&(k, i, _), &m) in &l.assign_daily {
                let r = &p.resources[k];
                if r.kind != crate::model::ResKind::Work { continue }
                let v = parts.entry(i).or_default();
                match v.iter_mut().find(|x| x.res == r.uid) { Some(x) => x.work += m, None => v.push(crate::model::BlRes { res: r.uid, group: r.group.trim().into(), work: m }) }
            }
            for (i, t) in p.tasks.iter_mut().enumerate().filter(|(_, t)| all || pick.contains(&t.uid)) {
                if clear { t.bls.remove(&n); } else {
                    let mut res = parts.remove(&i).unwrap_or_default();
                    res.iter_mut().for_each(|x| x.work = (x.work * 100.0).round() / 100.0);
                    t.bls.insert(n.min(10), Baseline { start: s.es[i], finish: s.ef[i], dur: if s.summary[i] { s.cals[s.ci[i]].between(s.es[i], s.ef[i]) } else { t.dur }, cost: l.cost[i], work: Some(l.work[i]), res });
                }
            }
            // The day it was saved (shown in Set Baseline and Project Information); clearing it from every task forgets it.
            if !clear { p.baseline_dates.insert(n.min(10), chrono::Local::now().date_naive()); } else if all || !p.tasks.iter().any(|t| t.bls.contains_key(&n)) { p.baseline_dates.remove(&n); }
        }
        Op::Project { name, start, status, calendar, day_hours, manual_default } => {
            if !(0.5..=24.0).contains(&day_hours) {
                return Err("Hours per day must be between 0.5 and 24.".into());
            }
            p.name = name.trim().into();
            p.start = parse::date_in(&start, fmt)?;
            p.status = if status.trim().is_empty() { None } else { Some(parse::date_in(&status, fmt)?) };
            if !p.calendars.iter().any(|c| c.name == calendar) {
                return Err(format!("There is no calendar called \"{calendar}\"."));
            }
            p.calendar = calendar;
            p.day_min = (day_hours * 60.0).round() as i64;
            p.manual_default = manual_default;
        }
        Op::CalPut { old, mut cal } => {
            cal.name = cal.name.trim().into();
            if cal.name.is_empty() {
                return Err("A calendar needs a name.".into());
            }
            cal.tidy();
            if cal.week.iter().all(Vec::is_empty) {
                return Err("A calendar needs at least one working day.".into());
            }
            if cal.exceptions.iter().any(|e| e.to < e.from) {
                return Err("An exception ends before it starts.".into());
            }
            let old = old.unwrap_or_else(|| cal.name.clone());
            if cal.name != old && p.calendars.iter().any(|c| c.name == cal.name) {
                return Err(format!("There is already a calendar called \"{}\".", cal.name));
            }
            if p.calendar == old {
                p.calendar = cal.name.clone();
            }
            for c in p.tasks.iter_mut().map(|t| &mut t.cal).chain(p.resources.iter_mut().map(|r| &mut r.cal)).filter(|c| c.as_deref() == Some(old.as_str())) {
                *c = Some(cal.name.clone());
            }
            match p.calendars.iter().position(|c| c.name == old) {
                Some(k) => p.calendars[k] = cal,
                None => p.calendars.push(cal),
            }
        }
        Op::CalDelete { name } => {
            if name == p.calendar {
                return Err("The project calendar cannot be deleted. Choose another project calendar first.".into());
            }
            p.calendars.retain(|c| c.name != name);
        }
        Op::ResInsert { name } => {
            let name = name.trim();
            if p.resources.iter().any(|r| r.name.eq_ignore_ascii_case(name)) {
                return Err(format!("There is already a resource called \"{name}\"."));
            }
            p.resource(if name.is_empty() { "New resource" } else { name });
        }
        Op::ResSet { uid, field, value } => res_set(p, uid, &field, &value)?,
        Op::ResDelete { uids } => p.resources.retain(|r| !uids.contains(&r.uid)),
        Op::Columns { cols } => p.columns = cols,
        Op::Batch(ops) => ops.into_iter().try_for_each(|o| exec(p, o, fmt))?,
        Op::Cells { cells } => {
            let (mut done, mut first, mut s) = (0, None, None);
            for (uid, field, value) in cells {
                let Some(i) = p.idx(uid) else { continue };
                // A range of % complete or task mode takes its dates from one schedule, not one per cell.
                if !matches!(field.as_str(), "pct" | "mode") { s = None } else if s.is_none() { s = sched::schedule(p).ok() }
                match set_by(p, i, &field, &value, fmt, s.as_ref()) {
                    Ok(()) => done += 1,
                    Err(e) => { first.get_or_insert(e); }
                }
            }
            if done == 0 {
                if let Some(e) = first {
                    return Err(e);
                }
            }
        }
        Op::Recurring { at, name, dur, every, interval, count, start } => {
            if count == 0 || count > 500 {
                return Err("Choose between 1 and 500 occurrences.".into());
            }
            let at = at.min(p.tasks.len());
            let lv = level_at(p, at);
            let (d, unit) = parse::dur(&dur, p.day_min)?;
            let first = parse::date_in(&start, fmt).or_else(|_| parse::date(&start))?;
            let t = p.new_task(name.trim(), lv, d);
            p.tasks.insert(at, t);
            // Daily occurrences fall on working days of the project calendar (not two on a Monday after a weekend).
            let pc = crate::cal::WorkCal::new(p.calendars.iter().find(|c| c.name == p.calendar).unwrap_or(&p.calendars[0]));
            let mut workday = first;
            for k in 0..count {
                let n = interval.max(1) as u64 * k as u64;
                let day = match every.as_str() {
                    "month" => u32::try_from(n).ok().and_then(|n| first.checked_add_months(chrono::Months::new(n))),
                    "week" => first.checked_add_days(chrono::Days::new(7 * n)),
                    _ => {
                        let work = |mut d: NaiveDate| { while !pc.is_work_day(d) && d < crate::cal::hi() { d = d.succ_opt().unwrap_or(d) } d };
                        if k == 0 { workday = work(first) }
                        for _ in 0..if k == 0 { 0 } else { interval.max(1) } { workday = work(workday.succ_opt().filter(|d| *d <= crate::cal::hi()).ok_or("The occurrences run past the dates a plan can hold (to 2600).")?) }
                        Some(workday)
                    }
                }.filter(|d| *d <= crate::cal::hi()).ok_or("The occurrences run past the dates a plan can hold (to 2600).")?;
                let mut t = p.new_task(&format!("{} {}", name.trim(), k + 1), lv + 1, d);
                t.unit = unit;
                (t.constraint, t.cdate) = (Constraint::SNET, Some(day));
                p.tasks.insert(at + 1 + k as usize, t);
            }
        }
        Op::Title { key, title } => {
            if title.trim().is_empty() { p.titles.remove(&key); } else { p.titles.insert(key, title.trim().into()); }
        }
        Op::Sheet { k, sheet } => match (k, sheet) {
            (None, Some(s)) => {
                sheet_name_ok(&s.name)?;
                if p.sheets.iter().any(|x| x.name.eq_ignore_ascii_case(&s.name)) || RESERVED.contains(&s.name.to_lowercase().as_str()) { return Err(format!("There is already a sheet called {}.", s.name)); }
                rules_ok(&s)?;
                p.sheets.push(s);
                p.normalize();
            }
            (Some(k), Some(s)) if k < p.sheets.len() => {
                let old = p.sheets[k].name.clone();
                if !old.eq_ignore_ascii_case(&s.name) {
                    sheet_name_ok(&s.name)?;
                    if p.sheets.iter().any(|x| x.name.eq_ignore_ascii_case(&s.name)) || RESERVED.contains(&s.name.to_lowercase().as_str()) { return Err(format!("There is already a sheet called {}.", s.name)); }
                    rewrite_sheets(p, |f, _| crate::sheet::rename(f, &old, &s.name, &[]));
                    // The sheet's own names go with it.
                    p.names.iter_mut().filter(|n| n.sheet.eq_ignore_ascii_case(&old)).for_each(|n| n.sheet = s.name.clone());
                }
                rules_ok(&s)?;
                // Cells, formats, styles and pictures have their own edits: a change to the tab's layout never
                // overwrites them (a copy from the window a moment old would undo an edit just made).
                let o = &mut p.sheets[k];
                let (cells, fmt, style, images, notes) = (std::mem::take(&mut o.cells), std::mem::take(&mut o.fmt), std::mem::take(&mut o.style), std::mem::take(&mut o.images), std::mem::take(&mut o.notes));
                p.sheets[k] = SheetData { cells, fmt, style, images, notes, ..s };
                p.normalize();
            }
            (Some(k), None) if k < p.sheets.len() => {
                let order: Vec<String> = ["Plan", "Resources"].iter().map(|x| x.to_string()).chain(p.sheets.iter().map(|x| x.name.clone())).collect();
                let old = p.sheets.remove(k).name;
                p.names.retain(|n| !n.sheet.eq_ignore_ascii_case(&old));
                rewrite_sheets(p, |f, _| crate::sheet::rename(f, &old, "", &order));
            }
            _ => return Err("That sheet does not exist.".into()),
        },
        Op::LinkProgress { uid, pct, astart, afinish, work, planned } => {
            let i = p.idx(uid).ok_or("That task no longer exists.")?;
            if sched::mirrored(&p.tasks[i]).is_none() { return Err("Only a task that mirrors a task in another plan takes its progress from there.".into()) }
            let t = &mut p.tasks[i];
            (t.pct, t.act_start, t.act_finish, t.ext_work, t.ext_planned, t.assumed) = (round_pct(pct.clamp(0.0, 100.0)), astart, afinish, work.max(0), planned.map(|x| x.clamp(0.0, 100.0)), false);
        }
        Op::ExtSet { uid, links } => {
            let i = p.idx(uid).ok_or("That task no longer exists.")?;
            if links.len() > 200 { return Err("A task can have at most 200 links to other plans.".into()) }
            p.tasks[i].ext = links;
            p.normalize();
        }
        Op::Subplans { list } => {
            if list.len() > 500 { return Err("A master plan can have at most 500 subplans.".into()) }
            p.subplans = list;
            p.normalize();
        }
        Op::Master { file } => p.master = file.chars().take(1000).collect(),
        Op::SheetInsert { k, cols, at, count } => {
            use gridcraft_formula::adjust::{Axis, Edit};
            let target = p.sheets.get(k).ok_or("That sheet does not exist.")?.name.clone();
            let n = count.unsigned_abs().min(100_000);
            let axis = if cols { Axis::Cols } else { Axis::Rows };
            let edit = if count > 0 { Edit::Insert { axis, at, count: n } } else { Edit::Delete { axis, at, count: n } };
            // An insert must not push anything past the last row or column: it would be lost.
            let last = if cols { 16_383 } else { 1_048_575 };
            let s = &p.sheets[k];
            let used = s.cells.keys().chain(s.fmt.keys()).chain(s.style.keys()).filter_map(|a| gridcraft_core::CellRef::parse(a)).map(|r| if cols { r.col } else { r.row });
            if count > 0 && used.chain(s.widths.keys().copied().filter(|_| cols)).any(|pos| pos >= at && pos.saturating_add(n) > last) {
                return Err(if cols { "Inserting these columns would push cells past the last column (XFD). Clear the cells at the right first." } else { "Inserting these rows would push cells past the last row (1,048,576). Clear the cells at the bottom first." }.into());
            }
            if count < 0 { rebase_rules(&mut p.sheets[k], |r0, c0, r1, c1| { let (pos, last, end) = if cols { (c0, c1, at.saturating_add(n)) } else { (r0, r1, at.saturating_add(n)) }; (pos >= at && pos < end && last >= end).then(|| end - pos).map(|d| if cols { (0, d) } else { (d, 0) }) }); }
            rewrite_sheets(p, |f, host| crate::sheet::adjust(f, host, &target, &edit));
            let s = &mut p.sheets[k];
            // Moves every keyed map of the tab: cells, formats, styles (and column widths).
            let shift = |a1: &str| -> Option<String> {
                let r = gridcraft_core::CellRef::parse(a1)?;
                let (pos, other) = if cols { (r.col, r.row) } else { (r.row, r.col) };
                let pos = if pos < at { pos } else if count > 0 { pos.saturating_add(n) } else if pos < at.saturating_add(n) { return None } else { pos - n };
                let (row, col) = if cols { (other, pos) } else { (pos, other) };
                Some(format!("{}{}", crate::sheet::col_name(col), row + 1))
            };
            for m in [&mut s.cells, &mut s.fmt, &mut s.style, &mut s.notes] {
                *m = std::mem::take(m).into_iter().filter_map(|(a1, v)| shift(&a1).map(|x| (x, v))).collect();
            }
            // A picture whose row (column) goes moves to where the deleted rows (columns) were.
            let to_at = |a1: &str| gridcraft_core::CellRef::parse(a1).map(|r| if cols { format!("{}{}", crate::sheet::col_name(at), r.row + 1) } else { format!("{}{}", crate::sheet::col_name(r.col), at + 1) });
            for im in &mut s.images { if let Some(x) = shift(&im.cell).or_else(|| to_at(&im.cell)) { im.cell = x } }
            for ch in &mut s.charts { if let Some(x) = shift(&ch.cell).or_else(|| to_at(&ch.cell)) { ch.cell = x } }
            // A merge moves with its cells and shrinks when some of its rows (columns) go; it goes when one cell is left.
            let edge = |x: u32, last: bool| if x < at { Some(x) } else if count > 0 { Some(x.saturating_add(n)) } else if x >= at.saturating_add(n) { Some(x - n) } else if last { at.checked_sub(1) } else { Some(at) };
            s.merges = std::mem::take(&mut s.merges).into_iter().filter_map(|m| {
                let (r0, c0, r1, c1) = crate::model::sheet_range(&m)?;
                let (r0, c0, r1, c1) = if cols { (r0, edge(c0, false)?, r1, edge(c1, true)?) } else { (edge(r0, false)?, c0, edge(r1, true)?, c1) };
                (r1 >= r0 && c1 >= c0 && (r1 > r0 || c1 > c0)).then(|| format!("{}{}:{}{}", crate::sheet::col_name(c0), r0 + 1, crate::sheet::col_name(c1), r1 + 1))
            }).collect();
            // Hidden rows (columns) move with the others; deleted ones go.
            let moved = |v: Vec<u32>| -> Vec<u32> { v.into_iter().filter_map(|x| if x < at { Some(x) } else if count > 0 { Some(x.saturating_add(n)) } else if x >= at.saturating_add(n) { Some(x - n) } else { None }).collect() };
            if cols { s.hide_cols = moved(std::mem::take(&mut s.hide_cols)); } else { s.hide_rows = moved(std::mem::take(&mut s.hide_rows)); }
            // Conditional formatting ranges follow their cells too.
            let moved_range = |g: &str| -> Option<String> {
                let (r0, c0, r1, c1) = crate::model::sheet_range(g)?;
                let (r0, c0, r1, c1) = if cols { (r0, edge(c0, false)?, r1, edge(c1, true)?) } else { (edge(r0, false)?, c0, edge(r1, true)?, c1) };
                (r1 >= r0 && c1 >= c0).then(|| format!("{}{}:{}{}", crate::sheet::col_name(c0), r0 + 1, crate::sheet::col_name(c1), r1 + 1))
            };
            s.cond = std::mem::take(&mut s.cond).into_iter().filter_map(|mut c| { c.range = moved_range(&c.range)?; Some(c) }).collect();
            // Drop-down lists and the AutoFilter too (a filtered column moves with its cells; a deleted one goes).
            s.valid = std::mem::take(&mut s.valid).into_iter().filter_map(|mut v| { v.range = moved_range(&v.range)?; Some(v) }).collect();
            // Tables, sparklines (and a source on this tab), outline levels and date bars' columns follow too.
            s.tables = std::mem::take(&mut s.tables).into_iter().filter_map(|mut t| { t.range = moved_range(&t.range)?; Some(t) }).collect();
            s.sparks = std::mem::take(&mut s.sparks).into_iter().filter_map(|mut x| { x.cell = moved_range(&x.cell)?; if !x.src.contains('!') { x.src = moved_range(&x.src)?; } Some(x) }).collect();
            let lv = if cols { &mut s.col_levels } else { &mut s.row_levels };
            *lv = std::mem::take(lv).into_iter().filter_map(|(x, l)| if x < at { Some((x, l)) } else if count > 0 { Some((x.saturating_add(n), l)) } else if x >= at.saturating_add(n) { Some((x - n, l)) } else { None }).collect();
            if cols {
                let letter = |x: &str| gridcraft_core::CellRef::parse(&format!("{x}1")).and_then(|r| edge(r.col, false)).map(crate::sheet::col_name);
                for c in s.cond.iter_mut().filter(|c| c.op == "datebar") { if let (Some(a), Some(b)) = (letter(&c.a), letter(&c.b)) { (c.a, c.b) = (a, b) } }
            }
            s.filter = s.filter.take().and_then(|mut f| {
                f.range = moved_range(&f.range)?;
                if cols { f.cols.retain_mut(|x| match x.col { c if c < at => true, c if count > 0 => { x.col = c.saturating_add(n); true } c if c >= at.saturating_add(n) => { x.col = c - n; true } _ => false }); }
                Some(f)
            });
            if let Some(pg) = &mut s.page {
                if !cols { pg.breaks = pg.breaks.iter().filter_map(|&b| edge(b, false)).filter(|&b| b > 0).collect(); }
                else { pg.col_breaks = pg.col_breaks.iter().filter_map(|&b| edge(b, false)).filter(|&b| b > 0).collect(); }
                // The print area and the title rows follow their cells too (they go when all their cells go).
                pg.area = crate::model::sheet_range(&pg.area).and_then(|(r0, c0, r1, c1)| {
                    let (r0, c0, r1, c1) = if cols { (r0, edge(c0, false)?, r1, edge(c1, true)?) } else { (edge(r0, false)?, c0, edge(r1, true)?, c1) };
                    (r1 >= r0 && c1 >= c0).then(|| format!("{}{}:{}{}", crate::sheet::col_name(c0), r0 + 1, crate::sheet::col_name(c1), r1 + 1))
                }).unwrap_or_default();
                if !cols {
                    let t = pg.titles.split_once(':').unwrap_or((&pg.titles, &pg.titles));
                    pg.titles = (|| { let (a, b) = (t.0.trim().parse::<u32>().ok()?.checked_sub(1)?, t.1.trim().parse::<u32>().ok()?.checked_sub(1)?); let (a, b) = (edge(a, false)?, edge(b, true)?); (b >= a).then(|| format!("{}:{}", a + 1, b + 1)) })().unwrap_or_default();
                }
            }
            if !cols {
                s.heights = std::mem::take(&mut s.heights).into_iter().filter_map(|(r, h)| if r < at { Some((r, h)) } else if count > 0 { Some((r.saturating_add(n), h)) } else if r < at.saturating_add(n) { None } else { Some((r - n, h)) }).collect();
            }
            if cols {
                s.widths = std::mem::take(&mut s.widths).into_iter().filter_map(|(c, w)| if c < at { Some((c, w)) } else if count > 0 { Some((c.saturating_add(n), w)) } else if c < at.saturating_add(n) { None } else { Some((c - n, w)) }).collect();
            }
        }
        Op::SheetCells { k, cells, fmt } => {
            let s = p.sheets.get_mut(k).ok_or("That sheet does not exist.")?;
            let typed: Vec<(String, String)> = if fmt.is_none() && !s.tables.is_empty() { cells.iter().map(|(a, v)| (a.to_uppercase(), v.clone())).collect() } else { vec![] };
            for (a1, v) in cells {
                let a1 = a1.to_uppercase();
                if let Some(f) = &fmt {
                    if f.is_empty() { s.fmt.remove(&a1); } else { s.fmt.insert(a1.clone(), f.clone()); }
                    continue;
                }
                if v.is_empty() { s.cells.remove(&a1); } else { s.cells.insert(a1, v); }
            }
            if fmt.is_none() && !s.tables.is_empty() { crate::sheetvis::grow_tables(s, &typed); }
        }
        Op::Style { cells } => for (uid, key, v) in cells {
            let i = p.idx(uid).ok_or("That task no longer exists.")?;
            let st = &mut p.tasks[i].style;
            if !st.is_object() { *st = serde_json::json!({}); }
            let m = st.as_object_mut().unwrap();
            if v.is_empty() { m.remove(&key); } else { m.insert(key, v.into()); }
            if m.is_empty() { *st = serde_json::Value::Null; }
        },
        Op::SheetStyle { k, cells } => {
            let s = p.sheets.get_mut(k).ok_or("That sheet does not exist.")?;
            for (a1, v) in cells { if v.is_empty() { s.style.remove(&a1.to_uppercase()); } else { s.style.insert(a1.to_uppercase(), v); } }
        }
        Op::Note { note } => {
            p.notes.retain(|n| !(n.kind == note.kind && n.end == note.end));
            p.notes.push(note);
        }
        Op::Picture { id, pic } => match pic {
            None => {
                p.pictures.retain(|x| x.id != id);
                p.sheets.iter_mut().for_each(|s| s.images.retain(|i| i.pic != id));
            }
            Some(mut x) => {
                if !x.data.starts_with("data:image/") { return Err("Choose a picture (PNG, JPEG, GIF or SVG).".into()) }
                if x.data.len() > MAX_PICTURE_LEN { return Err("That picture is too large; choose one under 4 MB.".into()) }
                x.name = x.name.trim().chars().take(120).collect();
                x.role = x.role.trim().chars().take(60).collect();
                match p.pictures.iter_mut().find(|y| y.id == id && id > 0) {
                    Some(y) => { x.id = id; *y = x }
                    None => {
                        if p.pictures.len() >= MAX_PICTURES { return Err(format!("A plan keeps up to {MAX_PICTURES} pictures.")) }
                        x.id = p.pictures.iter().map(|y| y.id).max().unwrap_or(0) + 1;
                        p.pictures.push(x);
                    }
                }
            }
        },
        Op::AddSheets { mut sheets, pictures, freeze } => {
            if p.sheets.len() + sheets.len() > 200 { return Err("A plan can have at most 200 sheets.".into()) }
            let mut next = p.pictures.iter().map(|x| x.id).max().unwrap_or(0);
            let mut ids = std::collections::HashMap::new();
            for mut x in pictures.into_iter().filter(|x| x.data.starts_with("data:image/") && x.data.len() <= MAX_PICTURE_LEN) {
                if p.pictures.len() >= MAX_PICTURES { break }
                next += 1;
                ids.insert(x.id, next);
                x.id = next;
                p.pictures.push(x);
            }
            let (mut renamed, first) = (std::collections::HashMap::new(), p.sheets.len());
            for s in &mut sheets {
                let base: String = s.name.chars().filter(|ch| !"[]:*?/\\".contains(*ch)).collect::<String>().trim().trim_matches('\'').to_string();
                let base = if base.is_empty() { "Sheet".to_string() } else { base };
                let taken = |n: &str, p: &Project| p.sheets.iter().any(|x| x.name.eq_ignore_ascii_case(n)) || RESERVED.contains(&n.to_lowercase().as_str());
                // At most 31 characters with the " (2)" that makes it free.
                let fit = |tail: String| base.chars().take(31 - tail.len()).collect::<String>().trim_end().trim_end_matches('\'').to_string() + &tail;
                let mut name = fit(String::new());
                let mut k = 2;
                while taken(&name, p) { name = fit(format!(" ({k})")); k += 1; }
                renamed.insert(s.name.clone(), name.clone());
                s.name = name;
                s.images.retain_mut(|im| ids.get(&im.pic).map(|n| im.pic = *n).is_some());
                p.sheets.push(std::mem::take(s));
            }
            // Their formulas follow the tabs that had to take another name (through stand-in names, so
            // Sheet1 → Sheet1 (2) and Sheet1 (2) → Sheet1 (2) (2) do not run into each other).
            let moved: Vec<(&String, &String)> = renamed.iter().filter(|(o, n)| o != n).collect();
            let follow = |v: &str| {
                let tmp = moved.iter().enumerate().fold(v.to_string(), |f, (i, (o, _))| crate::sheet::rename(&f, o, &format!("DatumRenamed{i}"), &[]));
                moved.iter().enumerate().fold(tmp, |f, (i, (_, n))| crate::sheet::rename(&f, &format!("DatumRenamed{i}"), n, &[]))
            };
            for s in p.sheets[first..].iter_mut().filter(|_| !moved.is_empty()) {
                for v in s.cells.values_mut().filter(|v| v.starts_with('=')) { *v = follow(v) }
                crate::sheetx::rule_formulas(s, &mut |_, v| follow(v));
            }
            if !freeze.is_empty() {
                if !p.ui.is_object() { p.ui = serde_json::json!({}); }
                let fz = p.ui.as_object_mut().unwrap().entry("freeze").or_insert_with(|| serde_json::json!({}));
                if !fz.is_object() { *fz = serde_json::json!({}); }
                for (n, r, c) in freeze { if let Some(n) = renamed.get(&n) { fz[n.as_str()] = serde_json::json!([r.min(1000), c.min(100)]); } }
            }
            p.normalize();
        }
        Op::SheetMove { from, to } => {
            if from >= p.sheets.len() || to >= p.sheets.len() { return Err("That sheet does not exist.".into()) }
            let s = p.sheets.remove(from);
            p.sheets.insert(to, s);
        }
        Op::SheetTable { k, range, total, style, remove, nofilter } => {
            let s = p.sheets.get_mut(k).ok_or("That sheet does not exist.")?;
            let (r0, c0, _, _) = crate::model::sheet_range(&range).ok_or("Choose the cells of the table.")?;
            let a1 = |r: u32, c: u32| format!("{}{}", crate::sheet::col_name(c), r + 1);
            match s.tables.iter().position(|t| crate::model::sheet_range(&t.range).is_some_and(|g| (g.0, g.1) == (r0, c0))) {
                Some(i) if remove => {
                    s.tables.remove(i);
                    if s.filter.as_ref().and_then(|f| crate::model::sheet_range(&f.range)).is_some_and(|g| (g.0, g.1) == (r0, c0)) { s.filter = None }
                }
                Some(i) => {
                    let (_, _, r1, c1) = crate::model::sheet_range(&s.tables[i].range).unwrap_or_default();
                    s.tables[i].style = style;
                    if total != s.tables[i].total {
                        if total {
                            // The total row goes under the table: SUBTOTAL under each column of numbers.
                            let num = (c0..=c1).map(|c| (r0 + 1..=r1).any(|r| s.cells.get(&a1(r, c)).is_some_and(|v| v.starts_with('=') || v.trim().trim_end_matches('%').replace([',', '$'], "").parse::<f64>().is_ok()))).collect::<Vec<_>>();
                            if (c0..=c1).any(|c| s.cells.contains_key(&a1(r1 + 1, c))) { return Err("The row under the table has cells in it: clear it for the total row.".into()) }
                            let mut t = s.tables[i].clone();
                            t.range = format!("{}:{}", a1(r0, c0), a1(r1, c1));
                            let (nt, cells) = crate::sheetvis::new_table(&SheetData { tables: vec![], ..Default::default() }, &t.range, true, &num, &t.style)?;
                            for (a, v) in cells { s.cells.insert(a, v); }
                            s.tables[i].range = nt.range;
                        } else {
                            for c in c0..=c1 { s.cells.remove(&a1(r1, c)); }
                            s.tables[i].range = format!("{}:{}", a1(r0, c0), a1(r1 - 1, c1));
                        }
                        s.tables[i].total = total;
                    }
                }
                None if remove => return Err("There is no table here.".into()),
                None => {
                    let (_, _, r1, c1) = crate::model::sheet_range(&range).unwrap_or_default();
                    let num = (c0..=c1).map(|c| (r0 + 1..=r1).any(|r| s.cells.get(&a1(r, c)).is_some_and(|v| v.starts_with('=') || v.trim().trim_end_matches('%').replace([',', '$'], "").parse::<f64>().is_ok()))).collect::<Vec<_>>();
                    if total && (c0..=c1).any(|c| s.cells.contains_key(&a1(r1 + 1, c))) { return Err("The row under the table has cells in it: clear it for the total row.".into()) }
                    let (mut t, cells) = crate::sheetvis::new_table(s, &range, total, &num, &style)?;
                    for (a, v) in cells { s.cells.insert(a, v); }
                    // Its filter buttons are the sheet's AutoFilter (over its rows, not the total).
                    if nofilter { t.nofilter = true } else { s.filter = Some(crate::model::SheetFilter { range: format!("{}:{}", a1(r0, c0), a1(r1, c1)), cols: vec![] }); }
                    s.tables.push(t);
                }
            }
            p.normalize();
        }
        Op::SheetOutline { k, cols, from, to, act, level } => {
            let s = p.sheets.get_mut(k).ok_or("That sheet does not exist.")?;
            let (levels, hidden) = if cols { (&mut s.col_levels, &mut s.hide_cols) } else { (&mut s.row_levels, &mut s.hide_rows) };
            crate::sheetvis::outline(levels, hidden, &act, from, to.max(from), level)?;
        }
        Op::SheetStarter { kind } => {
            let s = crate::sheetstart::starter(&kind, p).ok_or("There is no such starter sheet.")?;
            rules_ok(&s)?;
            p.sheets.push(s);
            p.normalize();
        }
        Op::SheetNotes { k, cells } => {
            let s = p.sheets.get_mut(k).ok_or("That sheet does not exist.")?;
            for (a1, v) in cells {
                let a1 = a1.to_uppercase();
                if gridcraft_core::CellRef::parse(&a1).is_none() { return Err(format!("{a1} is not a cell.")) }
                if v.trim().is_empty() { s.notes.remove(&a1); } else { s.notes.insert(a1, v.chars().take(8_000).collect()); }
            }
        }
        Op::SheetShift { k, range, down, del } => {
            use gridcraft_formula::adjust::{Axis, Edit};
            let target = p.sheets.get(k).ok_or("That sheet does not exist.")?.name.clone();
            let (r0, c0, r1, c1) = crate::model::sheet_range(&range).ok_or("Choose a range of cells.")?;
            // Along the shift: where it starts and ends; across it: the band of rows (columns) that moves.
            let (start, end, lo, hi) = if down { (r0, r1, c0, c1) } else { (c0, c1, r0, r1) };
            let n = end - start + 1;
            let moves = |r: u32, c: u32| { let (pos, across) = if down { (r, c) } else { (c, r) }; across >= lo && across <= hi && pos >= start };
            let mv = |r: u32, c: u32| -> Option<(u32, u32)> {
                if !moves(r, c) { return Some((r, c)) }
                let pos = if down { r } else { c };
                let pos = if !del { pos.saturating_add(n) } else if pos <= end { return None } else { pos - n };
                Some(if down { (pos, c) } else { (r, pos) })
            };
            let s = &p.sheets[k];
            for m in &s.merges {
                let Some((a, b, cc, d)) = crate::model::sheet_range(m) else { continue };
                let corners = [moves(a, b), moves(a, d), moves(cc, b), moves(cc, d)];
                // A merge across the shifted band's edge, or (deleting) partly inside the cells that go.
                let part = del && [(a, b), (cc, d)].iter().filter(|(r, c)| moves(*r, *c) && (if down { *r } else { *c }) <= end).count() == 1;
                if part || (corners.iter().any(|x| *x) && !corners.iter().all(|x| *x)) { return Err("This would move part of a merged cell. Unmerge it first.".into()) }
            }
            let last = if down { 1_048_575 } else { 16_383 };
            let mut used = s.cells.keys().chain(s.fmt.keys()).chain(s.style.keys()).filter_map(|a| gridcraft_core::CellRef::parse(a));
            if !del && used.any(|x| moves(x.row, x.col) && (if down { x.row } else { x.col }).saturating_add(n) > last) {
                return Err("Inserting these cells would push cells off the sheet. Clear the far cells first.".into());
            }
            let range = gridcraft_core::RangeRef::new(gridcraft_core::CellRef::new(r0, c0), gridcraft_core::CellRef::new(r1, c1));
            let axis = if down { Axis::Rows } else { Axis::Cols };
            let edit = if del { Edit::DeleteCells { axis, range } } else { Edit::InsertCells { axis, range } };
            if del {
                rebase_rules(&mut p.sheets[k], |r0, c0, r1, c1| {
                    let (p0, p1, a0, a1) = if down { (r0, r1, c0, c1) } else { (c0, c1, r0, r1) };
                    (a0 >= lo && a1 <= hi && p0 >= start && p0 <= end && p1 > end).then(|| end + 1 - p0).map(|d| if down { (d, 0) } else { (0, d) })
                });
            }
            rewrite_sheets(p, |f, host| crate::sheet::adjust(f, host, &target, &edit));
            let s = &mut p.sheets[k];
            let shift = |x: &str| gridcraft_core::CellRef::parse(x).and_then(|x| mv(x.row, x.col)).map(|(r, c)| format!("{}{}", crate::sheet::col_name(c), r + 1));
            for m in [&mut s.cells, &mut s.fmt, &mut s.style, &mut s.notes] {
                *m = std::mem::take(m).into_iter().filter_map(|(x, v)| shift(&x).map(|y| (y, v))).collect();
            }
            s.merges = std::mem::take(&mut s.merges).into_iter().filter_map(|m| { let (a, b) = m.split_once(':')?; Some(format!("{}:{}", shift(a)?, shift(b)?)) }).collect();
            s.images.retain_mut(|im| shift(&im.cell).map(|x| im.cell = x).is_some());
            for ch in &mut s.charts { if let Some(x) = shift(&ch.cell) { ch.cell = x } }
            // Ranges follow as references do: conditional formatting, validation and the filter move or
            // shrink when they lie within the shifted band, and go when all their cells go.
            let moved = |g: &str| {
                let (r0, c0, r1, c1) = crate::model::sheet_range(crate::sheet::adjust(&format!("={g}"), &target, &target, &edit).trim_start_matches('='))?;
                let (a, b) = (format!("{}{}", crate::sheet::col_name(c0), r0 + 1), format!("{}{}", crate::sheet::col_name(c1), r1 + 1));
                Some(if a == b { a } else { format!("{a}:{b}") })
            };
            s.cond = std::mem::take(&mut s.cond).into_iter().filter_map(|mut c| { c.range = moved(&c.range)?; Some(c) }).collect();
            s.valid = std::mem::take(&mut s.valid).into_iter().filter_map(|mut v| { v.range = moved(&v.range)?; Some(v) }).collect();
            s.tables = std::mem::take(&mut s.tables).into_iter().filter_map(|mut t| { t.range = moved(&t.range)?; Some(t) }).collect();
            s.sparks = std::mem::take(&mut s.sparks).into_iter().filter_map(|mut x| { x.cell = moved(&x.cell)?; if !x.src.contains('!') { x.src = moved(&x.src)?; } Some(x) }).collect();
            s.filter = s.filter.take().and_then(|mut f| {
                let (old, new) = (crate::model::sheet_range(&f.range)?, moved(&f.range)?);
                if old != crate::model::sheet_range(&new)? {
                    // A filtered column goes where its heading went (and goes with it).
                    let col = |c: u32| crate::model::sheet_range(&moved(&format!("{}{}", crate::sheet::col_name(c), old.0 + 1))?).map(|g| g.1);
                    f.cols.retain_mut(|x| col(x.col).map(|c| x.col = c).is_some());
                }
                f.range = new;
                Some(f)
            });
        }
        Op::SheetSeries { k, range, down, kind, step, stop } => {
            let pc = p.calendars.iter().position(|c| c.name == p.calendar).unwrap_or(0);
            let cal = p.calendars.get(pc).map_or_else(|| crate::cal::WorkCal::new(&Calendar::standard("Standard")), crate::cal::WorkCal::new);
            let s = p.sheets.get_mut(k).ok_or("That sheet does not exist.")?;
            crate::sheetedit::fill_series(s, &range, down, &kind, step, stop, fmt, &cal)?;
        }
        Op::SheetMoveCells { k, range, to, copy } => {
            use gridcraft_core::{CellRef, RangeRef};
            let s = p.sheets.get(k).ok_or("That sheet does not exist.")?;
            let target = s.name.clone();
            let (r0, c0, r1, c1) = crate::model::sheet_range(&range).ok_or("Choose a range of cells.")?;
            let t = CellRef::parse(&to.to_uppercase()).ok_or("Say where the cells go, like B2.")?;
            let (dr, dc) = (t.row as i64 - r0 as i64, t.col as i64 - c0 as i64);
            if (dr, dc) == (0, 0) { return Ok(()) }
            if t.row as u64 + (r1 - r0) as u64 > 1_048_575 || t.col as u64 + (c1 - c0) as u64 > 16_383 { return Err("The cells would go past the edge of the sheet.".into()) }
            let (t0, u0, t1, u1) = (t.row, t.col, t.row + r1 - r0, t.col + c1 - c0);
            let inside = |a: u32, b: u32, x: u32, y: u32| a >= r0 && x <= r1 && b >= c0 && y <= c1;
            let meets = |a: u32, b: u32, x: u32, y: u32, (p0, q0, p1, q1): (u32, u32, u32, u32)| a <= p1 && p0 <= x && b <= q1 && q0 <= y;
            let mut moved_merges = vec![];
            for m in &s.merges {
                let Some(g) = crate::model::sheet_range(m) else { continue };
                if inside(g.0, g.1, g.2, g.3) { moved_merges.push(g) }
                else if meets(g.0, g.1, g.2, g.3, (r0, c0, r1, c1)) || meets(g.0, g.1, g.2, g.3, (t0, u0, t1, u1)) { return Err("This would move part of a merged cell. Unmerge it first.".into()) }
            }
            if !copy {
                let edit = gridcraft_formula::adjust::Edit::Move { from: RangeRef::new(CellRef::new(r0, c0), CellRef::new(r1, c1)), to_row: t.row, to_col: t.col };
                rewrite_sheets(p, |f, host| crate::sheet::adjust(f, host, &target, &edit));
            }
            let s = &mut p.sheets[k];
            let name = |r: i64, c: i64| format!("{}{}", crate::sheet::col_name(c as u32), r + 1);
            let at = |a: &str| CellRef::parse(a).filter(|x| inside(x.row, x.col, x.row, x.col));
            for (i, m) in [&mut s.cells, &mut s.fmt, &mut s.style, &mut s.notes].into_iter().enumerate() {
                let src: Vec<(CellRef, String)> = m.iter().filter_map(|(a, v)| Some((at(a)?, v.clone()))).collect();
                if !copy { for (x, _) in &src { m.remove(&name(x.row as i64, x.col as i64)); } }
                m.retain(|a, _| CellRef::parse(a).is_none_or(|x| !(x.row >= t0 && x.row <= t1 && x.col >= u0 && x.col <= u1)));
                for (x, v) in src {
                    let v = if i == 0 && copy && v.starts_with('=') { crate::sheet::shift(&v, dr, dc) } else { v };
                    m.insert(name(x.row as i64 + dr, x.col as i64 + dc), v);
                }
            }
            let mv = |g: (u32, u32, u32, u32)| format!("{}:{}", name(g.0 as i64 + dr, g.1 as i64 + dc), name(g.2 as i64 + dr, g.3 as i64 + dc));
            if !copy { s.merges.retain(|m| crate::model::sheet_range(m).is_none_or(|g| !inside(g.0, g.1, g.2, g.3))) }
            s.merges.extend(moved_merges.into_iter().map(mv));
        }
        Op::SheetDedupe { k, range, cols, header } => {
            let s = p.sheets.get(k).ok_or("That sheet does not exist.")?;
            let (r0, c0, r1, c1) = crate::model::sheet_range(&range).ok_or("Choose a range of cells.")?;
            let cols: Vec<u32> = if cols.is_empty() { (c0..=c1).collect() } else { cols.into_iter().filter(|c| (c0..=c1).contains(c)).collect() };
            let mut seen = std::collections::HashSet::new();
            let cell = |r: u32, c: u32| s.cells.get(&format!("{}{}", crate::sheet::col_name(c), r + 1)).map_or(String::new(), |v| v.trim().to_lowercase());
            let dups: Vec<u32> = (r0 + header as u32..=r1.min(r0 + 100_000)).filter(|&r| !seen.insert(cols.iter().map(|&c| cell(r, c)).collect::<Vec<_>>())).collect();
            // From the bottom up, so each row is still where it was found.
            for r in dups.into_iter().rev() {
                exec(p, Op::SheetShift { k, range: format!("{}{}:{}{}", crate::sheet::col_name(c0), r + 1, crate::sheet::col_name(c1), r + 1), down: true, del: true }, fmt)?;
            }
        }
        Op::Names { names } => {
            if names.len() > 1_000 { return Err("A plan can have at most 1,000 names.".into()) }
            let mut seen = std::collections::HashSet::new();
            for n in &names {
                if let Some(e) = crate::sheetx::name_problem(&n.name) { return Err(e) }
                let sheet = n.sheet.trim();
                if !sheet.is_empty() && !p.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(sheet)) { return Err(format!("There is no sheet called {sheet} for the name {}.", n.name.trim())) }
                if !seen.insert((n.name.trim().to_lowercase(), sheet.to_lowercase())) { return Err(format!("There is already a name {}{}.", n.name.trim(), if sheet.is_empty() { String::new() } else { format!(" on the sheet {sheet}") })) }
                let body = n.formula.trim().trim_start_matches('=');
                if body.is_empty() { return Err(format!("Say what {} refers to: a range (=Prices!$B$2:$B$20), a value (=0.05) or a formula.", n.name.trim())) }
                if body.len() > 8_000 || gridcraft_formula::parse(body).is_err() { return Err(format!("What {} refers to does not read as a formula: {body}", n.name.trim())) }
            }
            p.names = names;
            p.normalize();
        }
        Op::SheetCharts { k, mut charts } => {
            let s = p.sheets.get_mut(k).ok_or("There is no such sheet.")?;
            if charts.len() > 100 { return Err("A sheet can hold at most 100 charts.".into()) }
            if charts.iter().any(|c| gridcraft_core::CellRef::parse(&c.cell).is_none()) { return Err("A chart is placed at a cell, like B2.".into()) }
            charts.iter_mut().for_each(SheetChart::tidy);
            let mut next = charts.iter().map(|c| c.id).max().unwrap_or(0);
            let mut seen = std::collections::HashSet::new();
            for c in &mut charts { if c.id == 0 || !seen.insert(c.id) { next += 1; c.id = next; seen.insert(next); } }
            s.charts = charts;
        }
        Op::SheetImages { k, images } => {
            let ids: Vec<u32> = p.pictures.iter().map(|x| x.id).collect();
            let s = p.sheets.get_mut(k).ok_or("There is no such sheet.")?;
            s.images = images.into_iter().filter(|i| ids.contains(&i.pic)).take(500).map(|mut i| { (i.w, i.h) = (i.w.clamp(8, 4000), i.h.clamp(8, 4000)); i }).collect();
        }
    }
    Ok(())
}

/// Before the first cells of a rule's range are deleted: its formulas are written for its first cell,
/// so they are first moved to the cell that becomes first (`by(range)` gives how far, rows and columns,
/// when the first cell goes and others stay).
fn rebase_rules(s: &mut SheetData, by: impl Fn(u32, u32, u32, u32) -> Option<(u32, u32)>) {
    crate::sheetx::rule_formulas(s, &mut |g, f| match g.and_then(crate::model::sheet_range).and_then(|(r0, c0, r1, c1)| by(r0, c0, r1, c1)) {
        Some((dr, dc)) => crate::sheet::shift(f, dr as i64, dc as i64),
        None => f.to_string(),
    });
}

/// A sheet's custom validation formulas must read as formulas.
fn rules_ok(s: &SheetData) -> Result<(), String> {
    for v in s.valid.iter().filter(|v| v.kind == "custom") {
        let body = v.a.trim().trim_start_matches('=');
        if body.is_empty() || crate::sheet::too_deep(body) || gridcraft_formula::parse(body).is_err() { return Err(format!("The validation formula for {} does not read as a formula: ={body}", v.range)) }
    }
    Ok(())
}

/// Rewrites every formula on every spreadsheet tab: `f(formula, host sheet name)`.
fn rewrite_sheets(p: &mut Project, f: impl Fn(&str, &str) -> String) {
    for s in &mut p.sheets {
        let host = s.name.clone();
        for v in s.cells.values_mut().filter(|v| v.starts_with('=')) { *v = f(v, &host); }
        // The references inside its rules too (validation bounds, list sources, conditional formatting values).
        crate::sheetx::rule_formulas(s, &mut |_, x| f(x, &host));
        for r in s.charts.iter_mut().flat_map(SheetChart::ranges_mut).filter(|r| !r.is_empty()) {
            let (eq, body) = match r.strip_prefix('=') { Some(b) => ("=", b.to_string()), None => ("", r.clone()) };
            *r = format!("{eq}{}", f(&format!("={body}"), &host).trim_start_matches('='));
        }
    }
    // Plan-wide names live on no sheet (their references name theirs); a sheet's own names read their sheet.
    for n in &mut p.names { n.formula = f(&n.formula, if n.sheet.is_empty() { "__names" } else { &n.sheet }); }
    // Dashboard tiles hold formulas too (ui.dashboards[].tiles[]); they live on no sheet of their own.
    let tiles = p.ui.get_mut("dashboards").and_then(|d| d.as_array_mut()).into_iter().flatten().filter_map(|d| d.get_mut("tiles")?.as_array_mut()).flatten();
    for t in tiles.filter_map(|t| t.as_object_mut()) {
        for key in ["formula", "sub", "src"] {
            if let Some(serde_json::Value::String(v)) = t.get_mut(key).filter(|v| v.as_str().is_some_and(|x| x.starts_with('='))) { *v = f(v, "__dashboard") }
        }
    }
}
