//! The plan model (file format 3). Instants are minutes since 1970-01-01 00:00 local time;
//! durations and lags are working minutes.
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkType { FS, SS, FF, SF }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Constraint { #[default] ASAP, ALAP, SNET, SNLT, FNET, FNLT, MSO, MFO }

pub const CONSTRAINTS: [(Constraint, &str); 8] = [
    (Constraint::ASAP, "As Soon As Possible"), (Constraint::ALAP, "As Late As Possible"),
    (Constraint::SNET, "Start No Earlier Than"), (Constraint::SNLT, "Start No Later Than"),
    (Constraint::FNET, "Finish No Earlier Than"), (Constraint::FNLT, "Finish No Later Than"),
    (Constraint::MSO, "Must Start On"), (Constraint::MFO, "Must Finish On"),
];

/// How a duration is shown: minutes, hours, days, weeks or months.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit { M, H, #[default] D, W, Mo }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResKind { #[default] Work, Material, Cost }

/// What stays fixed when work, units or duration change (task types).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskType { #[default] FixedDuration, FixedUnits, FixedWork }

/// Activity types: task, resource dependent, level of effort, milestones, WBS summary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActType { #[default] Task, ResourceDep, Loe, StartMs, FinishMs, WbsSummary }

/// How % complete is measured (percent complete types).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PctType { #[default] Duration, Units, Physical }

/// When a fixed cost or expense is charged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accrual { Start, #[default] Prorated, End }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step { pub name: String, pub weight: f64, pub done: bool }

/// A rule of credit: the steps of a kind of work and the share of progress each earns.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CreditRule { pub name: String, pub steps: Vec<(String, f64)> }

/// An entry in the constraint log: something a task needs before it can start.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogItem { pub id: u32, pub uid: u32, pub kind: String, pub text: String, pub owner: String, pub need: Option<NaiveDate>, pub status: String }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteTopic { pub topic: String, pub text: String }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Expense { pub name: String, pub category: String, pub vendor: String, pub planned: f64, pub actual: f64, pub accrual: Accrual }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocRef { pub title: String, pub path: String, pub status: String, pub deliverable: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtLink {
    /// The other plan's file, as last saved (resolved next to this plan when the folder moves).
    pub file: String,
    /// The task in that plan (unique id).
    pub uid: u32,
    pub kind: LinkType,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lag: i64,
    /// Elapsed lag: `lag` is clock minutes, counted round the clock (weekends and nights too).
    #[serde(default, skip_serializing_if = "is_false")]
    pub elapsed: bool,
    /// Last known: the other plan's name, the task's ID and name, and its start and finish (minutes).
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub start: i64,
    #[serde(default)]
    pub finish: i64,
    /// The other plan's identity (`Project::id`), learnt when the link is first followed: two files of
    /// the same name are then never taken for each other.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pid: String,
    /// The last update could not tell which plan it is (or found none): the dates are the last accepted ones.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stale: bool,
}

/// A link from a task in this plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub pred: u32,
    pub kind: LinkType,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lag: i64,
    /// The lag is a percentage of the predecessor's duration (`lag` holds the percent).
    #[serde(default, skip_serializing_if = "is_false")]
    pub pct: bool,
    /// Elapsed lag: `lag` is clock minutes, counted round the clock (weekends and nights too).
    #[serde(default, skip_serializing_if = "is_false")]
    pub elapsed: bool,
}

/// Work resources: units 1.0 = 100%. Material: quantity. Cost: amount.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Assign {
    pub res: u32,
    pub units: f64,
    /// Cost rate table A–E (0–4).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub table: u8,
    /// How the work is spread over the task (flat: evenly).
    #[serde(default, skip_serializing_if = "Contour::is_flat")]
    pub contour: Contour,
    /// The custom curve: relative effort in equal parts of the task (Contour::Custom).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curve: Vec<f64>,
    /// Hours typed per day (Task or Resource Usage): working minutes on each working day of the
    /// task, in order. When set, the work is their sum and the days take them (a longer or shorter
    /// task stretches the pattern); a work contour chosen later clears them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub daily: Vec<f64>,
}

/// A work contour: the shape of an assignment's work over the task's duration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contour { #[default] Flat, BackLoaded, FrontLoaded, DoublePeak, EarlyPeak, LatePeak, Bell, Turtle, Custom }

impl Contour {
    pub const ALL: [Contour; 9] = [Contour::Flat, Contour::BackLoaded, Contour::FrontLoaded, Contour::DoublePeak, Contour::EarlyPeak, Contour::LatePeak, Contour::Bell, Contour::Turtle, Contour::Custom];
    pub fn is_flat(&self) -> bool { *self == Contour::Flat }
    pub fn name(self) -> &'static str {
        match self { Contour::Flat => "Flat", Contour::BackLoaded => "Back Loaded", Contour::FrontLoaded => "Front Loaded", Contour::DoublePeak => "Double Peak", Contour::EarlyPeak => "Early Peak", Contour::LatePeak => "Late Peak", Contour::Bell => "Bell", Contour::Turtle => "Turtle", Contour::Custom => "Custom" }
    }
    /// The contour named `s` (case and spaces ignored).
    pub fn parse(s: &str) -> Option<Contour> {
        let k = |x: &str| x.to_lowercase().replace([' ', '-', '_'], "");
        Contour::ALL.into_iter().find(|c| k(c.name()) == k(s))
    }
    /// Relative effort in ten equal parts of the task; for Custom, `curve` (any number of parts).
    pub fn weights(self, curve: &[f64]) -> Vec<f64> {
        let w: &[f64] = match self {
            Contour::Flat => &[1.0; 10],
            Contour::BackLoaded => &[10.0, 15.0, 25.0, 50.0, 50.0, 75.0, 75.0, 100.0, 100.0, 100.0],
            Contour::FrontLoaded => &[100.0, 100.0, 100.0, 75.0, 75.0, 50.0, 50.0, 25.0, 15.0, 10.0],
            Contour::DoublePeak => &[25.0, 50.0, 100.0, 50.0, 25.0, 25.0, 50.0, 100.0, 50.0, 25.0],
            Contour::EarlyPeak => &[25.0, 50.0, 100.0, 100.0, 75.0, 50.0, 50.0, 25.0, 15.0, 10.0],
            Contour::LatePeak => &[10.0, 15.0, 25.0, 50.0, 50.0, 75.0, 100.0, 100.0, 50.0, 25.0],
            Contour::Bell => &[10.0, 20.0, 40.0, 80.0, 100.0, 100.0, 80.0, 40.0, 20.0, 10.0],
            Contour::Turtle => &[25.0, 50.0, 75.0, 100.0, 100.0, 100.0, 100.0, 75.0, 50.0, 25.0],
            Contour::Custom => curve,
        };
        let w: Vec<f64> = w.iter().map(|x| if x.is_finite() { x.max(0.0) } else { 0.0 }).collect();
        if w.iter().sum::<f64>() > 0.0 { w } else { vec![1.0; 10] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Baseline { pub start: i64, pub finish: i64, pub dur: i64, #[serde(default)] pub cost: f64, /** Work minutes when saved (None in older files). */ #[serde(default, skip_serializing_if = "Option::is_none")] pub work: Option<f64>,
    /** Who did that work when saved, with their trade then (none in older files): man-hours keep it. */ #[serde(default, skip_serializing_if = "Vec::is_empty")] pub res: Vec<BlRes> }

/// One work resource's part of a baseline's work: the person, their Group (trade) when it was saved, and the minutes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlRes { pub res: u32, #[serde(default, skip_serializing_if = "String::is_empty")] pub group: String, pub work: f64 }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub uid: u32,
    pub name: String,
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub level: u8,
    pub dur: i64,
    #[serde(skip_serializing_if = "is_day")]
    pub unit: Unit,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub preds: Vec<Link>,
    /// Predecessors in other plans (links between plans), with their last known dates.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ext: Vec<ExtLink>,
    /// % complete, kept to 2 decimals (8.32); whole numbers in older files read the same.
    #[serde(skip_serializing_if = "is_zero_f64", deserialize_with = "pct2")]
    pub pct: f64,
    #[serde(skip_serializing_if = "is_asap")]
    pub constraint: Constraint,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cdate: Option<NaiveDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<NaiveDate>,
    /// Its contract date (the deadline, and the Contract Register dates that name it) is protected:
    /// only a direct edit, confirmed, changes it (see `protect`).
    #[serde(skip_serializing_if = "is_false")]
    pub protect: bool,
    /// Expected Finish: a task under way finishes at the end of this day; its remaining work
    /// stretches or shrinks to fit (ignored before it starts and once it is finished).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exp_finish: Option<NaiveDate>,
    /// A task that mirrors a task in another plan: the work that task holds (minutes, the sum of its
    /// tasks' durations), its weight in this plan's summaries; and its planned % at its status date.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ext_work: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext_planned: Option<f64>,
    /// Where the work is along a route (time-location view): chainage at its start and at its finish.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc_from: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc_to: Option<f64>,
    /// Its place in the location breakdown (`Project.locations`, 0 = none); tasks under a summary with one take it.
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub location: u32,
    /// A task made by a takt train: (train, wagon, zone) ids; summaries have 0 for what they group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub takt: Option<(u32, u32, u32)>,
    #[serde(skip_serializing_if = "is_false")]
    pub manual: bool,
    /// Start of a manually scheduled task.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mstart: Option<NaiveDate>,
    #[serde(skip_serializing_if = "is_false")]
    pub inactive: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act_start: Option<NaiveDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act_finish: Option<NaiveDate>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub res: Vec<Assign>,
    /// Baselines 0–10.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub bls: BTreeMap<u8, Baseline>,
    #[serde(skip_serializing_if = "is_fixed_dur")]
    pub task_type: TaskType,
    #[serde(skip_serializing_if = "is_false")]
    pub effort: bool,
    #[serde(skip_serializing_if = "is_task_act")]
    pub act_type: ActType,
    #[serde(skip_serializing_if = "is_dur_pct")]
    pub pct_type: PctType,
    /// Physical % complete, used for earned value when the type is Physical.
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub phys: u8,
    /// Elapsed duration: runs around the clock, ignoring calendars.
    #[serde(skip_serializing_if = "is_false")]
    pub elapsed: bool,
    /// With resource calendars on: this task follows its own (or the project) calendar only.
    #[serde(skip_serializing_if = "is_false")]
    pub ignore_rc: bool,
    /// Pauses in the work: (after working minutes, gap working minutes).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub splits: Vec<(i64, i64)>,
    /// Working minutes added by resource leveling.
    #[serde(skip_serializing_if = "is_zero")]
    pub level_delay: i64,
    /// Schedule risk: optimistic and pessimistic durations in working minutes (0 = use the plan's default range).
    #[serde(skip_serializing_if = "is_zero")]
    pub dmin: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub dmax: i64,
    /// Critical chain: the safe (padded) and focused (aggressive) durations, in working minutes
    /// (0 = not set). While critical chain is on, a task's duration is its focused one.
    #[serde(skip_serializing_if = "is_zero")]
    pub safe: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub focused: i64,
    /// This task is a critical-chain buffer (made and removed by Schedule › Critical Chain).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<crate::ccpm::Buffer>,
    /// Installed quantities: planned and installed so far, in `qty_unit` (m, t, m³, each…).
    /// When `qty` is set, the installed share is the task's physical % complete.
    #[serde(skip_serializing_if = "is_zero_f")]
    pub qty: f64,
    #[serde(skip_serializing_if = "is_zero_f")]
    pub qty_done: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub qty_unit: String,
    /// Leveling priority 0–1000 (500 when not set).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u16>,
    #[serde(skip_serializing_if = "is_zero_f")]
    pub fixed_cost: f64,
    #[serde(skip_serializing_if = "is_prorated")]
    pub accrual: Accrual,
    /// Custom field values by key (text1, number3, flag2…).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub custom: BTreeMap<String, Value>,
    /// Activity code values by code name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub codes: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notebook: Vec<NoteTopic>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub expenses: Vec<Expense>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<DocRef>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hyperlink: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cost_account: String,
    /// Responsible person or team (OBS).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub responsible: String,
    /// Text formatting: an object of column key ("*" = the whole row) → `b;i;u;s;c:#hex;f:#hex;z:12;a:c`.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub style: Value,
    #[serde(skip_serializing_if = "is_false")]
    pub timeline: bool,
    /// Its progress was filled in as planned (Update Project or Mark on Track), not entered; typing
    /// any progress field clears it.
    #[serde(skip_serializing_if = "is_false")]
    pub assumed: bool,
    /// Activity ID (as in XER files) or any short code.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

/// Working intervals of one day, in minutes from midnight.
pub type Hours = Vec<(u16, u16)>;

/// Working periods kept tidy: real periods within the day, sorted, overlapping or touching ones joined
/// (08–12 and 10–14 are 08–14, six hours, not eight).
pub fn tidy_hours(h: &mut Hours) {
    h.retain(|(s, e)| s < e && *e <= 1440);
    h.sort_unstable();
    let mut out: Hours = Vec::with_capacity(h.len());
    for &(s, e) in h.iter() { match out.last_mut() { Some(l) if s <= l.1 => l.1 = l.1.max(e), _ => out.push((s, e)) } }
    *h = out;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Exception {
    pub name: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Empty means not working.
    #[serde(default)]
    pub hours: Hours,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calendar {
    pub name: String,
    /// Monday first.
    pub week: [Hours; 7],
    #[serde(default)]
    pub exceptions: Vec<Exception>,
    /// Weather (schedule risk only): the share in percent of working days lost in each month,
    /// January first; empty for none. Each Schedule Risk run loses each working day with its month's chance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weather: Vec<f64>,
}

/// The longest span (duration, lag, delay) a plan may hold: about 80 years of 8-hour days.
pub const MAX_SPAN: i64 = 10_000_000;
/// Minutes in a day.
const DAY_MAX: i64 = 1440;

pub const STD_HOURS: [(u16, u16); 2] = [(480, 720), (780, 1020)];

impl Calendar {
    /// Every period of the week and of the exceptions tidied (`tidy_hours`).
    pub fn tidy(&mut self) { self.week.iter_mut().chain(self.exceptions.iter_mut().map(|e| &mut e.hours)).for_each(tidy_hours) }

    pub fn standard(name: &str) -> Self {
        let d = STD_HOURS.to_vec();
        Self { name: name.into(), week: [d.clone(), d.clone(), d.clone(), d.clone(), d, vec![], vec![]], exceptions: vec![], weather: vec![] }
    }
    pub fn full(name: &str) -> Self {
        let d = vec![(0, 1440)];
        Self { name: name.into(), week: std::array::from_fn(|_| d.clone()), exceptions: vec![], weather: vec![] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Resource {
    pub uid: u32,
    pub name: String,
    pub kind: ResKind,
    pub group: String,
    /// 1.0 = one full-time person.
    pub max: f64,
    /// Per hour for work, per unit for material.
    pub rate: f64,
    pub per_use: f64,
    /// Material unit, such as m3 or t.
    pub label: String,
    pub initials: String,
    pub email: String,
    pub code: String,
    pub notes: String,
    /// Resource calendar; the project calendar when empty.
    pub cal: Option<String>,
    /// Overtime rate per hour.
    pub ovt: f64,
    /// Cost rate tables A–E; table A falls back to `rate`/`per_use` when empty.
    pub tables: Vec<Vec<Rate>>,
    /// Availability over time (max units between dates).
    pub avail: Vec<Avail>,
    pub custom: BTreeMap<String, Value>,
    /// The resource's own working time on top of its base calendar: leave, holidays, part days.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exceptions: Vec<Exception>,
    /// Where the resource (a person, crew or vendor) comes from: an ISO code such as DE, or a name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub country: String,
    /// A role (generic resource) such as "Mechanical Engineer": planned before the names are known,
    /// with Max Units as how many; Assign People hands its work to named people.
    #[serde(skip_serializing_if = "is_false")]
    pub role: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rate { pub from: Option<NaiveDate>, pub std: f64, pub ovt: f64, pub per_use: f64 }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Avail { pub from: Option<NaiveDate>, pub to: Option<NaiveDate>, pub max: f64 }

impl Default for Resource {
    fn default() -> Self {
        Self {
            uid: 0, name: String::new(), kind: ResKind::Work, group: String::new(), max: 1.0, rate: 0.0, per_use: 0.0, label: String::new(),
            initials: String::new(), email: String::new(), code: String::new(), notes: String::new(), cal: None, ovt: 0.0, tables: vec![], avail: vec![], custom: BTreeMap::new(), country: String::new(), exceptions: vec![], role: false,
        }
    }
}

impl Resource {
    /// (standard rate per hour, cost per use) of table `t` on day `d`.
    pub fn rate_on(&self, t: u8, d: NaiveDate) -> (f64, f64) {
        match self.tables.get(t as usize).filter(|v| !v.is_empty()) {
            // The row in force: the latest date on or before `d` (rows may be in any order), else the earliest.
            Some(v) => v.iter().filter(|r| r.from.is_none_or(|f| f <= d)).max_by_key(|r| r.from).or(v.iter().min_by_key(|r| r.from)).map_or((self.rate, self.per_use), |r| (r.std, r.per_use)),
            None => (self.rate, self.per_use),
        }
    }
    /// Max units on day `d`.
    pub fn max_on(&self, d: NaiveDate) -> f64 {
        self.avail.iter().find(|a| a.from.is_none_or(|f| f <= d) && a.to.is_none_or(|t| d <= t)).map_or(self.max, |a| a.max)
    }
}

/// Currency of costs: ISO code, symbol, decimals and whether the symbol follows the number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Currency { pub code: String, pub symbol: String, pub decimals: u8, pub after: bool }

impl Default for Currency {
    fn default() -> Self { Self { code: "USD".into(), symbol: "$".into(), decimals: 2, after: false } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LagCal { #[default] Successor, Predecessor, H24, Project }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LevelOrder { IdOnly, #[default] Standard, Priority }

/// Scheduling policy (Schedule Options). Defaults are the Datum style.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SchedOpts {
    /// Retained logic (true) or progress override (false) for out-of-sequence progress.
    pub retained: bool,
    /// Critical when total float ≤ this many working minutes…
    pub critical_float: i64,
    /// …or when on the longest path.
    pub longest_path: bool,
    pub lag_cal: LagCal,
    /// Number of float paths to calculate (0 = off).
    pub float_paths: u8,
    /// Open-ended tasks are shown as critical (diagnostic).
    pub open_ends_critical: bool,
    pub level_within_slack: bool,
    pub level_split: bool,
    pub level_order: LevelOrder,
    /// New tasks are effort-driven.
    pub effort_default: bool,
    pub task_type_default: TaskType,
    /// Schedule backward from `finish_date`.
    pub from_finish: bool,
    pub finish_date: Option<NaiveDate>,
    /// Resource calendars drive task dates: each assigned person works on their own calendar
    /// (base calendar plus their leave) and the task finishes when the last of them does.
    pub res_cals: bool,
    /// Keep unstarted work where it was planned when the status date passes it (it shows as late);
    /// off: it moves to start after the status date. Dates then change only with actuals and edits.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keep_unstarted: bool,
    /// Multiple critical paths: a task with no successor finishes its own path (its late finish is
    /// its early finish), so each chain that ends in the plan has its own critical path.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub multi_critical: bool,
    /// Keep the remaining work of started tasks where it was planned when the status date passes it
    /// (the task shows late); off: it moves to resume after the status date.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keep_started: bool,
}

impl Default for SchedOpts {
    fn default() -> Self {
        Self {
            retained: true, critical_float: 0, longest_path: false, lag_cal: LagCal::Successor, float_paths: 0, open_ends_critical: false,
            level_within_slack: false, level_split: false, level_order: LevelOrder::Standard, effort_default: false,
            task_type_default: TaskType::FixedDuration, from_finish: false, finish_date: None, res_cals: false, keep_unstarted: false, multi_critical: false, keep_started: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookupItem { pub value: String, pub desc: String }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IndicatorRule {
    /// 0 = tasks, 1 = summary rows, 2 = project summary.
    pub scope: u8,
    pub test: String,
    pub value: String,
    pub icon: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rollup { #[default] None, Max, Min, Sum, Average, Count, Formula }

/// A custom field definition (Custom Fields dialog).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomDef {
    /// Field key, e.g. text1, number3, flag2, rtext1 for resources.
    pub key: String,
    pub alias: String,
    pub lookup: Vec<LookupItem>,
    pub restrict: bool,
    pub default: String,
    pub formula: String,
    pub rollup: Rollup,
    pub indicators: Vec<IndicatorRule>,
    /// Show indicators instead of the value.
    pub show_icons: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CodeValue { pub value: String, pub desc: String, pub color: String }

/// An activity code: a classification with a list of values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CodeDef { pub name: String, pub scope: String, pub values: Vec<CodeValue> }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Risk {
    pub id: u32,
    pub name: String,
    pub cause: String,
    /// 1–5.
    pub prob: u8,
    pub impact: u8,
    pub owner: String,
    pub response: String,
    pub status: String,
    pub tasks: Vec<u32>,
    pub kind: String,
    /// Schedule impact in working days on each linked task when the risk occurs (schedule risk analysis).
    pub days: f64,
    /// Its own chance in percent (0: from the 1–5 probability score).
    #[serde(skip_serializing_if = "is_zero_f64")] pub pct: f64,
    /// A range for the delay: least and most working days (0: always `days`).
    #[serde(skip_serializing_if = "is_zero_f64")] pub days_min: f64,
    #[serde(skip_serializing_if = "is_zero_f64")] pub days_max: f64,
    /// A branch (probabilistic fragnet): activities that happen only when the risk does, one after
    /// another after task `after`, holding up task `before` (0: every successor of `after`).
    #[serde(skip_serializing_if = "Vec::is_empty")] pub branch: Vec<BranchStep>,
    #[serde(skip_serializing_if = "is_zero_u32")] pub after: u32,
    #[serde(skip_serializing_if = "is_zero_u32")] pub before: u32,
}

/// One activity of a risk's branch: its working days (most likely, and a range) and its cost.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BranchStep {
    pub name: String,
    pub days: f64,
    #[serde(skip_serializing_if = "is_zero_f64")] pub days_min: f64,
    #[serde(skip_serializing_if = "is_zero_f64")] pub days_max: f64,
    #[serde(skip_serializing_if = "is_zero_f64")] pub cost: f64,
}

/// A delay event for delay analysis: what happened and what it added to the plan (a fragnet):
/// extra working time on tasks, a task that could not start before a date, new activities.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DelayEvent {
    pub id: u32,
    pub name: String,
    /// When it arose (events are applied in this order).
    pub date: Option<NaiveDate>,
    pub description: String,
    /// Left out of the analyses when false.
    pub on: bool,
    /// Extra working minutes on tasks (uid, minutes).
    pub extend: Vec<(u32, i64)>,
    /// Tasks that could not start before a date (uid, date).
    pub hold: Vec<(u32, NaiveDate)>,
    /// New activities: each after some tasks and before others (finish-to-start).
    pub frag: Vec<FragTask>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FragTask { pub name: String, pub dur: i64, pub after: Vec<u32>, pub before: Vec<u32> }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnapRow { pub uid: u32, pub start: i64, pub finish: i64, pub pct: f64, pub cost: f64,
    /// Critical when the snapshot was taken, and the total float in minutes (for windows analysis; not in older snapshots).
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub crit: bool,
    #[serde(skip_serializing_if = "is_zero_i64")] pub tf: i64,
    /// Since 0.14.14, for the change ledger: remaining duration (working minutes), the task's own
    /// calendar, and its state (0 not started, 1 started, 2 finished).
    #[serde(skip_serializing_if = "is_zero_i64")] pub rem: i64,
    #[serde(skip_serializing_if = "String::is_empty")] pub cal: String,
    #[serde(skip_serializing_if = "is_zero_u8")] pub st: u8 }

/// A spreadsheet tab in the plan: typed cell inputs by A1 address, number formats, column widths.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetData { pub name: String, pub cells: BTreeMap<String, String>, pub fmt: BTreeMap<String, String>, pub widths: BTreeMap<u32, u16>, #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub style: BTreeMap<String, String>,
    /// Pictures placed on the sheet: a library picture, its top-left cell and its size in px.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub images: Vec<SheetImage>,
    /// Merged ranges ("A1:C2"); the top-left cell's value and style show across the range.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub merges: Vec<String>,
    /// Row heights in px (0-based row), where not the default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub heights: BTreeMap<u32, u16>,
    /// The tab's colour ("#RRGGBB", empty for none) and whether the tab is hidden.
    #[serde(default, skip_serializing_if = "String::is_empty")] pub color: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub hidden: bool,
    /// Hidden rows and columns (0-based).
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub hide_rows: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub hide_cols: Vec<u32>,
    /// Conditional formatting: rules over ranges, the first that applies to a cell wins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub cond: Vec<CondRule>,
    /// The sheet's own page setup for printing.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub page: Option<Box<SheetPage>>,
    /// Notes on cells (A1 address → text): a red corner shows them; hover reads them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub notes: BTreeMap<String, String>,
    /// AutoFilter: a range whose first row holds the headings, and the condition on each column.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub filter: Option<SheetFilter>,
    /// Drop-down lists: cells that take one of a list of values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub valid: Vec<Validation>,
    /// Charts over the sheet's cells (or other sheets'), each anchored at a cell like a picture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub charts: Vec<SheetChart>,
    /// A chart sheet: a tab that holds one chart, filling it, and no cells (its ranges name other sheets).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub chartsheet: bool,
    /// Ranges formatted as tables (header style, banded rows, a total row, filter buttons).
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub tables: Vec<SheetTable>,
    /// Sparklines: small charts inside cells.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub sparks: Vec<Sparkline>,
    /// Outline levels of grouped rows and columns (0-based → 1 to 7); a collapsed group's rows are hidden.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub row_levels: BTreeMap<u32, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub col_levels: BTreeMap<u32, u8> }

/// A range formatted as a table: its headings in the first row, a total row as the last when `total`.
/// `style`: the accent ("" blue, green, orange, grey); `plain`: no banded rows; `nofilter`: no filter buttons.
/// Typing in the row just under it (or the column just right of it) makes it grow.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetTable { pub range: String, pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub style: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub total: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub plain: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub nofilter: bool }
pub const TABLE_STYLES: [&str; 4] = ["", "green", "orange", "grey"];

/// Sparklines: each cell of `cell` (a column or row of cells) shows a small chart of one row (or column)
/// of `src`. `kind`: line, column, winloss; `color` "" for the accent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sparkline { pub cell: String, pub src: String, pub kind: String, #[serde(skip_serializing_if = "String::is_empty")] pub color: String }

/// An AutoFilter: the range ("A1:D40", headings in its first row) and the columns filtered.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetFilter { pub range: String, pub cols: Vec<ColFilter> }
/// One filtered column (0-based, on the sheet): the values shown (None: any), and a condition
/// `op` (see `sheetx::FILTER_OPS`; empty for none) with its values `a` and `b`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColFilter { pub col: u32, #[serde(skip_serializing_if = "Option::is_none")] pub values: Option<Vec<String>>, pub op: String, pub a: String, pub b: String,
    /// Filter by colour: only rows whose cell has this fill (#RRGGBB), or "none" for cells with no fill.
    #[serde(skip_serializing_if = "String::is_empty")] pub color: String }
/// Data validation on a range. `kind` "" is a drop-down list: its values typed (`list`) or read from
/// cells (`src`, "Lists!A1:A9"). Otherwise the cells take a whole number, decimal, date, time or text
/// length ("whole", "decimal", "date", "time", "len") compared by `op` (see `sheetx::VALID_OPS`; empty:
/// between) with `a` and `b` (values, or references and formulas: "=B1", "$B$1"), "custom" (the formula
/// in `a`, "=AND(A2>0,A2<=B2)" written for the range's first cell, must be TRUE), or "any" value (only
/// the message). `prompt` shows while a cell is selected; `error` when a value is refused. Other values
/// are refused unless `warn` (then the user may keep them).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Validation { pub range: String, pub list: Vec<String>, pub src: String, #[serde(skip_serializing_if = "std::ops::Not::not")] pub warn: bool,
    #[serde(skip_serializing_if = "String::is_empty")] pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub op: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub a: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub b: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub prompt: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub error: String }

/// A workbook name every sheet formula can use: `Rates` for `=Prices!$B$2:$B$20`, `VAT` for `=0.05`.
/// `sheet` empty: the whole plan; otherwise the name holds on that sheet only, where it wins over a
/// plan-wide name spelt the same.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DefName { pub name: String, pub formula: String, #[serde(skip_serializing_if = "String::is_empty")] pub comment: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub sheet: String }

/// Cuts a text to at most `n` characters.
fn cut(s: &mut String, n: usize) { if s.len() > n { *s = s.chars().take(n).collect() } }

/// A range "A1:C2" as (row0, col0, row1, col1), 0-based and ordered.
pub fn sheet_range(r: &str) -> Option<(u32, u32, u32, u32)> {
    let (a, b) = r.split_once(':').unwrap_or((r, r));
    let (a, b) = (gridcraft_core::CellRef::parse(a.trim())?, gridcraft_core::CellRef::parse(b.trim())?);
    Some((a.row.min(b.row), a.col.min(b.col), a.row.max(b.row), a.col.max(b.col)))
}

/// A chart on a sheet: where it sits (top-left cell and size in px), what it shows (the category
/// range and one range per series, on this sheet or "Data!B2:B20"), and how it looks.
/// `kind`: column, bar, line, area, scatter, pie, doughnut; a series may take its own kind (column,
/// line, area) for a combined chart, and the secondary axis. `stack`: "", "stacked" or "percent".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetChart {
    pub id: u32, pub cell: String, pub w: u16, pub h: u16,
    pub kind: String, pub stack: String, pub cats: String, pub series: Vec<ChartSeries>,
    pub title: String, pub legend: String, pub labels: bool, pub font: f32,
    pub x: ChartAxis, pub y: ChartAxis, pub y2: ChartAxis,
    /// Colours of the background and the plot area ("" for white), and the gap between bars (% of a bar).
    pub bg: String, pub plot: String, pub gap: u16,
    /// Categories left out of the chart by its filter (positions in the category range), the cells unchanged.
    pub skip: Vec<u32>,
    /// A data table under the plot: each series' values under its category.
    pub table: bool,
    /// Empty cells shown as gaps (""), as zero ("zero"), or lines joined over them ("span").
    pub empty: String,
    /// Where the chart sits inside its anchor cell (px from the cell's top-left corner).
    pub dx: u16, pub dy: u16,
    /// A histogram's number of bins (0: automatic) and a waterfall's totals (positions of the bars that stand from zero).
    pub bins: u16, pub totals: Vec<u32>,
}
/// One bar or point with its own colour (its position in the series).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChartPt { pub i: u32, pub color: String }
/// One series: its name (text, or "=B1" read from a cell), its values range, and its look.
/// `dash`: solid, dash, dot; `marker`: none, auto, circle, square, diamond, triangle; `trend`: "", linear,
/// exp (exponential) or avg (moving average of `period` points).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChartSeries { pub name: String, pub vals: String, pub kind: String, pub y2: bool, pub color: String, pub width: f32, pub dash: String, pub marker: String, pub smooth: bool, pub labels: bool, pub trend: String,
    /// Left out of the chart by its filter (the series and its cells stay).
    pub hide: bool,
    /// Bars or points with their own colour.
    pub pts: Vec<ChartPt>,
    /// Data labels: where ("" automatic, outside, inside, center, base, above, below) and what ("" the value, name, cat, catval).
    pub lpos: String, pub lwhat: String,
    pub period: u8 }
/// An axis: its title, bounds and step (None: automatic), number format ("" = the cells'), gridlines and whether it shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChartAxis { pub title: String, pub min: Option<f64>, pub max: Option<f64>, pub major: Option<f64>, pub fmt: String, pub grid: bool, pub hide: bool,
    /// The labels' angle (None: automatic; 0 level, -45, -90) and every how many categories a label shows (0: automatic).
    pub angle: Option<i16>, pub every: u32 }
pub const CHART_KINDS: [&str; 13] = ["column", "bar", "line", "area", "scatter", "pie", "doughnut", "waterfall", "pareto", "histogram", "box", "funnel", "treemap"];

impl SheetChart {
    /// Every range the chart reads (categories, values and cell-read names), to rewrite as references are.
    pub fn ranges_mut(&mut self) -> impl Iterator<Item = &mut String> {
        std::iter::once(&mut self.cats).chain(self.series.iter_mut().flat_map(|s| std::iter::once(&mut s.vals).chain((s.name.starts_with('=')).then_some(&mut s.name))))
    }
    /// Kept within bounds: known kinds and styles, sizes, text lengths, at most 40 series.
    pub fn tidy(&mut self) {
        let pick = |v: &str, ok: &[&str]| if ok.contains(&v) { v.to_string() } else { String::new() };
        if !CHART_KINDS.contains(&self.kind.as_str()) { self.kind = "column".into() }
        self.stack = pick(&self.stack, &["stacked", "percent"]);
        self.legend = pick(&self.legend, &["bottom", "top", "right", "left", "none"]);
        self.empty = pick(&self.empty, &["zero", "span"]);
        (self.w, self.h) = (self.w.clamp(120, 4000), self.h.clamp(80, 4000));
        (self.dx, self.dy) = (self.dx.min(2000), self.dy.min(2000));
        self.font = if self.font.is_finite() && self.font > 0.0 { self.font.clamp(6.0, 36.0) } else { 0.0 };
        self.gap = self.gap.min(500);
        self.series.truncate(40);
        for s in &mut self.series {
            s.lpos = pick(&s.lpos, &["outside", "inside", "center", "base", "above", "below"]);
            s.lwhat = pick(&s.lwhat, &["name", "cat", "catval"]);
            s.pts.retain(|p| p.i < 100_000 && p.color.len() <= 20); s.pts.sort_by_key(|p| p.i); s.pts.dedup_by_key(|p| p.i); s.pts.truncate(1000);
        }
        self.skip.sort_unstable(); self.skip.dedup(); self.skip.truncate(5000);
        self.bins = self.bins.min(200);
        self.totals.sort_unstable(); self.totals.dedup(); self.totals.retain(|i| *i < 100_000); self.totals.truncate(1000);
        let cut = |s: &mut String, n: usize| if s.chars().count() > n { *s = s.chars().take(n).collect() };
        cut(&mut self.title, 300); cut(&mut self.cats, 300); cut(&mut self.bg, 20); cut(&mut self.plot, 20);
        for a in [&mut self.x, &mut self.y, &mut self.y2] {
            cut(&mut a.title, 200); cut(&mut a.fmt, 60);
            for v in [&mut a.min, &mut a.max, &mut a.major] { if v.is_some_and(|x| !x.is_finite()) { *v = None } }
            a.angle = a.angle.map(|x| x.clamp(-90, 90)); a.every = a.every.min(10_000);
            if a.major.is_some_and(|m| m <= 0.0) { a.major = None }
        }
        for s in &mut self.series {
            cut(&mut s.name, 200); cut(&mut s.vals, 300); cut(&mut s.color, 20);
            s.kind = pick(&s.kind, &["column", "line", "area"]);
            s.dash = pick(&s.dash, &["dash", "dot"]);
            s.marker = pick(&s.marker, &["none", "auto", "circle", "square", "diamond", "triangle"]);
            s.trend = pick(&s.trend, &["linear", "exp", "avg"]);
            s.period = s.period.min(100);
            s.width = if s.width.is_finite() && s.width > 0.0 { s.width.clamp(0.25, 12.0) } else { 0.0 };
        }
    }
}

/// A picture on a sheet, anchored at a cell ("B2") like a picture over a spreadsheet's cells.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetImage { pub pic: u32, pub cell: String, pub w: u16, pub h: u16,
    /// Placed in its cell (or the merged range it starts): drawn to fit inside, centred, keeping its shape.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub fit: bool }

/// A conditional formatting rule. `op`: gt, ge, lt, le, eq, ne, between, notbetween (values `a`, `b`);
/// contains, notcontains, begins, ends (text `a`); blank, notblank, dup, unique; top, bottom (`a` items);
/// above, below (the average); date (`a`: yesterday, today, tomorrow, last7, next7, lastweek, thisweek,
/// nextweek, lastmonth, thismonth, nextmonth, past, future); bar (data bars, colour `style`); scale (colour scale from `a` to `b`,
/// through `style` when set); icons (an icon set `a`: arrows, rag, flags, by thirds of the range, or at
/// the percents "lo,hi" in `b`); datebar (a bar from the date in column `a` to the date in column `b`
/// of each row, colour `style`, on a common time scale: a small Gantt chart). `style` is the look a matching cell takes (the window's style string).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CondRule { pub range: String, pub op: String, pub a: String, pub b: String, pub style: String }
pub const COND_OPS: [&str; 25] = ["icons", "datebar", "date", "gt", "ge", "lt", "le", "eq", "ne", "between", "notbetween", "contains", "notcontains", "begins", "ends", "blank", "notblank", "dup", "unique", "top", "bottom", "above", "below", "bar", "scale"];

/// How a sheet prints, where it differs from the plan's page setup. Empty text and None follow the plan.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetPage {
    /// "A4", "A3", "A5", "Letter", "Legal", "Tabloid"; empty: the plan's paper.
    pub paper: String,
    /// "portrait" or "landscape"; empty: the plan's.
    pub orient: String,
    /// Margins in mm: top, right, bottom, left.
    pub margins: Option<[f32; 4]>,
    /// Scale in % (0: 100 %), or fit to so many pages wide / tall (0: no limit).
    pub scale: u16, pub fit_w: u8, pub fit_h: u8,
    /// The print area ("A1:H40", empty: everything used) and the rows printed at the top of every page ("1:2").
    pub area: String, pub titles: String,
    /// Leave out the plan's header and footer; print cell gridlines (off unless chosen, as workbooks do); print row numbers and column letters; centre on the paper.
    pub no_hf: bool, pub grid: bool, pub headings: bool, pub center: bool,
    /// Rows that start a new page (0-based).
    pub breaks: Vec<u32>,
    /// Columns that start a new page (0-based).
    pub col_breaks: Vec<u32>,
}

/// A picture kept in the plan file: a logo of a party to the project (the client, our company, a
/// vendor or sub-vendor) or any image used on dashboards, sheets and printouts. `data` is a data URL.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture { pub id: u32, pub name: String, pub role: String, pub data: String }

/// Pictures a plan may keep, and the size of each (data URL characters, about 4 MB of image).
pub const MAX_PICTURES: usize = 200;
pub const MAX_PICTURE_LEN: usize = 6_000_000;

/// Reporting periods: the weekday a week ends on (0 = Monday … 6 = Sunday), the day of the month
/// the month closes (0 = last day), and how progress is weighted on S-curves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PeriodOpts { pub week_end: u8, pub month_end: u8, pub weight: String }

impl Default for PeriodOpts {
    fn default() -> Self { Self { week_end: 4, month_end: 0, weight: "duration".into() } }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Photo { pub data: String, pub caption: String }

/// The narrative of a progress report for one period.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PeriodNote { pub kind: String, pub end: Option<NaiveDate>, pub summary: String, pub progress: String, pub issues: String, pub actions: String, pub look_ahead: String, pub photos: Vec<Photo> }

/// A frozen copy of the plan at a reporting date (stored period performance).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot { pub date: Option<NaiveDate>, pub label: String, pub comment: String, pub finish: i64, pub pct: f64, pub cost: f64, pub rows: Vec<SnapRow>,
    /// The health score when the snapshot was taken (0–100).
    #[serde(skip_serializing_if = "Option::is_none")] pub health: Option<f64>,
    /// SPI, CPI and SPI(t) when the snapshot was taken (not in snapshots before 0.13.5).
    #[serde(skip_serializing_if = "Option::is_none")] pub spi: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub cpi: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub spi_t: Option<f64>,
    /// The closing record (since 0.14.14, see ledger.rs): the period's figures as every report shows
    /// them, the plan's source hash at close, the report-template version, the quality figures, what
    /// was missing or stale at the status date, the change ledger, and corrections made since.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub figs: Vec<crate::figures::Fig>,
    #[serde(skip_serializing_if = "String::is_empty")] pub hash: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub template: String,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub quality: Vec<(String, f64)>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub ledger: Vec<crate::ledger::Line>,
    /// Since what the ledger compares (the previous closed period, a baseline, or nothing), and how many tasks moved.
    #[serde(skip_serializing_if = "String::is_empty")] pub since: String,
    #[serde(skip_serializing_if = "is_zero_usize")] pub moved: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub corrections: Vec<crate::ledger::Correction> }
fn is_zero_usize(v: &usize) -> bool { *v == 0 }

/// The file format this version writes and the newest it reads.
pub const FORMAT: u32 = 3;
/// The start of the message for a file saved by a newer version (the window and the shell look for it).
pub const NEWER: &str = "This plan was saved by a newer version of Datum Plan";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub format: u32,
    /// A permanent identity, given when the plan is first saved; kept when the file is
    /// moved, renamed or copied as a new revision. Links to this plan remember it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    pub start: NaiveDate,
    /// Status (data) date: progress is reported up to the end of this day.
    pub status: Option<NaiveDate>,
    /// Working minutes in a "day" when durations are typed or shown in days.
    pub day_min: i64,
    /// New tasks are manually scheduled.
    pub manual_default: bool,
    /// Name of the project calendar.
    pub calendar: String,
    pub calendars: Vec<Calendar>,
    pub tasks: Vec<Task>,
    pub resources: Vec<Resource>,
    pub next_uid: u32,
    /// Grid columns: field and width (a negative width is a hidden column).
    pub columns: Vec<(String, i32)>,
    // Project Setup.
    pub code: String,
    pub description: String,
    pub client: String,
    pub manager: String,
    pub location: String,
    pub company: String,
    /// Logo as a data URL, used on reports and printouts.
    pub logo: String,
    pub currency: Currency,
    pub setup_done: bool,
    /// Activity ID numbering: prefix, first number, step.
    pub id_prefix: String,
    pub id_start: u32,
    pub id_step: u32,
    pub opts: SchedOpts,
    /// Check Schedule: limits and weights of the health score.
    #[serde(skip_serializing_if = "crate::check::Health::is_default")]
    pub health: crate::check::Health,
    /// The Project Dashboard's On track / Watch / Behind limits and the near-critical float (Project Information).
    pub limits: crate::controls::Limits,
    pub fields: Vec<CustomDef>,
    pub codes: Vec<CodeDef>,
    pub risks: Vec<Risk>,
    /// Delay events for delay analysis.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub delays: Vec<DelayEvent>,
    pub snapshots: Vec<Snapshot>,
    /// Rules of credit: named sets of weighted steps that measure physical progress.
    pub credit: Vec<CreditRule>,
    /// Constraint log for the look-ahead: what must be in place before a task can start.
    pub log: Vec<LogItem>,
    /// Column titles chosen by the user (field key → title).
    pub titles: BTreeMap<String, String>,
    pub sheets: Vec<SheetData>,
    /// Defined names for the sheets' formulas (Name Manager).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<DefName>,
    /// The plan's picture library (logos of the parties, images for dashboards and sheets).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
    pub periods: PeriodOpts,
    pub notes: Vec<PeriodNote>,
    /// Settings owned by the window: saved views, tables, filters, groups, bar and text styles,
    /// page setup, reports, timeline. The engine stores them but does not read them.
    pub ui: Value,
    /// Named layouts (table, filter, group, sort, outline, zoom) and the one the plan opens with.
    #[serde(skip_serializing_if = "crate::layouts::Layouts::is_empty")]
    pub layouts: crate::layouts::Layouts,
    /// The views library items the plan's layouts, tables, filters, groups and bar style were copied from (see `viewlib`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub library: Vec<crate::viewlib::Origin>,
    /// Report packs saved by name (see `pack`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub packs: Vec<crate::pack::Pack>,
    /// A master plan: its subplans, in order, with their place in the hierarchy. Dates still come
    /// from links between the plans; the list says which plans make up the project.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subplans: Vec<SubPlan>,
    /// A subplan: its master's file (empty for a plan on its own or a master).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub master: String,
    /// A what-if scenario: the file of the plan it was copied from (empty for a plan).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scenario_of: String,
    /// A scenario: the plan's next task and resource unique IDs when it was copied. Below them a
    /// task or resource is one both had; at or above them it was added on one side only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario_mark: Option<[u32; 2]>,
    /// Modules switched on (Project › Modules), such as "contract".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<String>,
    /// Baseline dates may be typed in (Progress › Unlock Baseline). Never saved: a plan always opens
    /// with its baseline locked, so a baseline is changed only on purpose.
    #[serde(skip)]
    pub baseline_unlocked: bool,
    /// Decimal places for percentages in the task sheet (0–2): 0.01 % of progress can show.
    pub pct_decimals: u8,
    /// The day each baseline (0–10) was last saved; files from before 0.13.3 have none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub baseline_dates: BTreeMap<u8, NaiveDate>,
    /// Critical chain settings (Schedule › Critical Chain); none until it is first turned on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ccpm: Option<crate::ccpm::Ccpm>,
    /// Resource optimisation settings (Resource › Optimise Resources); none until first saved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub optimise: Option<crate::optimise::Settings>,
    /// The location breakdown, the line of balance settings and the takt trains (see `lob`, `takt`).
    #[serde(skip_serializing_if = "crate::lob::Locations::is_empty")]
    pub locations: crate::lob::Locations,
    /// The 4D link: the plant model's objects and the tasks that build them (see `link4d`).
    #[serde(skip_serializing_if = "crate::link4d::is_none")]
    pub model4d: crate::carry::Shared<crate::link4d::Link4d>,
    /// The Contract Register (kept when the module is switched off, until deleted).
    #[serde(skip_serializing_if = "Contract::is_empty")]
    pub contract: Contract,
    /// The Document Register (kept when the module is switched off, until deleted).
    #[serde(skip_serializing_if = "DocRegister::is_empty")]
    pub documents: DocRegister,
    /// The Procurement Register (kept when the module is switched off, until deleted).
    #[serde(skip_serializing_if = "ProcRegister::is_empty")]
    pub procurement: ProcRegister,
    /// The HSE log (kept when the module is switched off, until deleted).
    #[serde(skip_serializing_if = "crate::hse::Hse::is_empty")]
    pub hse: crate::hse::Hse,
    /// The Task Board's settings, WIP limits and blocked cards.
    #[serde(skip_serializing_if = "Board::is_empty")]
    pub board: Board,
    /// The import report of a plan that came from another format, kept to read again later.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub import: Option<ImportReport>,
    /// Revisions taken in from another version of the plan (a vendor's): the starting point of the
    /// next one and the record of each (see `merge`).
    #[serde(skip_serializing_if = "crate::merge::Revisions::is_empty")]
    pub revisions: crate::merge::Revisions,
    /// Shared plan mode: on or off, the note of who has it open, and the history of saves (see `shared`).
    #[serde(skip_serializing_if = "crate::shared::Team::is_empty")]
    pub team: crate::shared::Team,
    /// The weekly timesheet: hours booked per person, task and day (see `timesheet`).
    #[serde(skip_serializing_if = "crate::timesheet::Hours::is_empty")]
    pub hours: crate::timesheet::Hours,
    /// The budget by cost account, its change log and the funding (see `budget`).
    #[serde(skip_serializing_if = "crate::budget::Budget::is_empty")]
    pub budget: crate::budget::Budget,
    /// Threshold rules and the issues register they feed (see `issues`).
    #[serde(skip_serializing_if = "crate::issues::Register::is_empty")]
    pub issues: crate::issues::Register,
    /// What the file the plan was imported from holds that Datum Plan does not use, written back on
    /// export to the same format (see `carry`).
    #[serde(skip_serializing_if = "carry_empty")]
    pub carry: crate::carry::Shared<crate::carry::Carry>,
}

fn carry_empty(c: &crate::carry::Shared<crate::carry::Carry>) -> bool { c.is_empty() }

/// What an import noticed: the notes, how Keep Dates was set and why, how many tasks got the file's
/// dates, and the setting under which more of them would.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportReport {
    pub file: String,
    pub notes: Vec<String>,
    /// Keep Dates as set on the way in, and the file's reason ("" when it gave none).
    pub keep_started: bool,
    pub keep_unstarted: bool,
    pub keep_why: String,
    /// Tasks with dates in the file, and how many get the same start and finish here.
    pub checked: usize,
    pub matched: usize,
    pub fix: Option<MatchFix>,
}

/// Keep Dates and out-of-sequence settings under which `matched` tasks get the file's dates.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MatchFix { pub keep_started: bool, pub keep_unstarted: bool, pub retained: bool, pub matched: usize }

/// The Task Board: what it shows (tasks, documents or orders), its columns and lanes, the look-ahead,
/// the WIP limit per column and the cards set aside as blocked ("t:uid", "d:id", "o:id" → reason).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    pub kind: String,
    pub by: String,
    pub lanes: String,
    pub weeks: u32,
    pub wip: BTreeMap<String, u32>,
    pub blocked: BTreeMap<String, String>,
}
impl Board {
    pub fn is_empty(&self) -> bool { *self == Self::default() }
}

/// Sub-orders from enquiry to delivery, and how their progress is weighted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProcRegister {
    /// "balanced", "order", "delivery", or "own" (then `weights`, % of RFQ, PO, manufacturing, IRN, delivery).
    pub preset: String,
    pub weights: Vec<f64>,
    /// How orders weigh against each other: "value" (PO value), "equal" or "manual".
    pub weighting: String,
    /// Planned inspection release this many days before delivery, when not typed.
    pub irn_days: i64,
    /// Float under which an order shows amber.
    pub warn_days: i64,
    /// Orders list the vendor documents they wait for (the Document Register), when the user wants it.
    pub link_docs: bool,
    /// Drop-down lists (sub-vendors, countries, states, the user's own), the register's own columns
    /// and the client's words for each status, as in the Document Register.
    pub lists: Vec<RegList>,
    pub columns: Vec<OwnCol>,
    pub words: BTreeMap<String, String>,
    pub items: Vec<PItem>,
}
impl ProcRegister {
    pub fn is_empty(&self) -> bool { *self == Self::default() }
}
impl Default for ProcRegister {
    fn default() -> Self {
        Self { preset: "balanced".into(), weights: vec![5.0, 15.0, 60.0, 10.0, 10.0], weighting: "value".into(), irn_days: 14, warn_days: 14, link_docs: false, items: vec![], columns: vec![], words: BTreeMap::new(),
            lists: vec![
                RegList { name: "Sub-vendors".into(), field: "vendor".into(), items: vec![] },
                RegList { name: "Countries of origin".into(), field: "origin".into(), items: vec![] },
                RegList { name: "States".into(), field: "state".into(), items: ["Active", "Hold", "Cancelled"].iter().map(|v| ListItem { value: v.to_string(), label: String::new(), off: *v == "Cancelled" }).collect() },
            ] }
    }
}
impl ProcRegister {
    pub fn list(&self, field: &str) -> Option<&RegList> { self.lists.iter().find(|l| l.field.eq_ignore_ascii_case(field)) }
    /// Whether an order counts (its state is not one marked as left out, such as Cancelled).
    pub fn counts(&self, it: &PItem) -> bool {
        !self.list("state").is_some_and(|l| l.items.iter().any(|i| i.off && i.value.eq_ignore_ascii_case(it.state.trim())))
    }
}
/// The standard words of an order's status, by key.
pub const PROC_STATUS: [(&str, &str); 7] = [
    ("not_started", "Not started"), ("rfq", "RFQ issued"), ("po", "PO placed"), ("mfg", "In manufacture"), ("irn", "Inspection released"), ("delivered", "Delivered"), ("off", "Not counted"),
];

/// A sub-order or equipment item.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PItem {
    pub id: u32,
    pub tag: String,
    pub name: String,
    pub vendor: String,
    pub origin: String,
    pub po_no: String,
    pub value: f64,
    pub manual_w: f64,
    pub long_lead: bool,
    /// The task that stands for its manufacture and delivery, and the task that needs it.
    pub task: u32,
    pub need: u32,
    /// A required date of its own (else the needing task's start).
    pub required: Option<NaiveDate>,
    /// RFQ issued, PO placed, manufacturing start, inspection release, delivered.
    pub planned: [Option<NaiveDate>; 5],
    pub actual: [Option<NaiveDate>; 5],
    pub mfg_pct: f64,
    /// The vendor's latest promised delivery.
    pub promised: Option<NaiveDate>,
    pub log: Vec<Expedite>,
    /// Vendor documents (Document Register ids) the order waits for.
    pub docs: Vec<u32>,
    pub remarks: String,
    /// Active, Hold, Cancelled… (the States list says which are left out); "" = active.
    pub state: String,
    /// Values of the register's own columns, by column name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub own: BTreeMap<String, String>,
}

/// A note in an order's expediting log.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Expedite { pub date: Option<NaiveDate>, pub note: String, pub by: String }

/// Vendor documents, their submissions and the rules of their review cycle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocRegister {
    /// The P date (purchase order or kick-off) planned first issues count from; None = the plan's start.
    pub p_date: Option<NaiveDate>,
    /// "weeks" or "days": the unit of each document's P + n.
    pub p_unit: String,
    /// The client's review period and our turnaround, in working days.
    pub review_days: i64,
    pub turnaround_days: i64,
    /// Calendars the review and the turnaround are counted on ("" = the plan's calendar).
    pub review_cal: String,
    pub work_cal: String,
    /// Cumulative progress weights (%) of the six steps, per class 1, 2, 3.
    pub weights: Vec<Vec<f64>>,
    pub codes: Vec<ReturnCode>,
    /// Issue purposes: code and meaning.
    pub purposes: Vec<(String, String)>,
    pub flow: Flow,
    /// The classes of document, each with its own steps (empty in older files: made from `flow` and `weights`).
    pub classes: Vec<DocClass>,
    /// The drop-down lists: vendors, packages, disciplines, document types, states, and the user's own.
    pub lists: Vec<RegList>,
    /// The register's own columns (text, number, date, a list, or a formula per row).
    pub columns: Vec<OwnCol>,
    /// The client's words for each status (key → words; a key left out keeps the standard words).
    pub words: BTreeMap<String, String>,
    pub docs: Vec<VDoc>,
    pub log: Vec<Submission>,
}
impl DocRegister {
    pub fn is_empty(&self) -> bool { *self == Self::default() }
    /// The list that feeds a field ("vendor", "package", "disc", "kind", "state", or an own column's name).
    pub fn list(&self, field: &str) -> Option<&RegList> { self.lists.iter().find(|l| l.field.eq_ignore_ascii_case(field)) }
    /// Whether a document counts (its state is not one marked as left out, such as Deleted).
    pub fn counts(&self, d: &VDoc) -> bool {
        !self.list("state").is_some_and(|l| l.items.iter().any(|i| i.off && i.value.eq_ignore_ascii_case(d.state.trim())))
    }
}
/// The standard status words, by key; the client's own replace them (`DocRegister::words`).
pub const DOC_STATUS: [(&str, &str); 8] = [
    ("not_sub", "Not submitted"), ("not_sub_late", "Not submitted – overdue"), ("review", "Under review"), ("review_late", "Review overdue"),
    ("resubmit", "Resubmit"), ("accepted", "Accepted – next issue"), ("final", "Final issued"), ("off", "Not counted"),
];
/// A drop-down list of the register: its name, the field it feeds and its items.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegList { pub name: String, pub field: String, pub items: Vec<ListItem> }
/// An item of a list: the value written in the register, a longer name (MR = Mechanical) and,
/// for states, whether documents in it are left out of the counts (`off`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListItem { pub value: String, pub label: String, pub off: bool }
/// A column of the register's own: "text", "number", "date", "list" (fed by the list of the same
/// name) or "formula" (`formula` per row, such as `=[Review due]-TODAY()`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnCol { pub name: String, pub kind: String, pub formula: String }
impl Default for DocRegister {
    fn default() -> Self {
        let code = |c: &str, m: &str, accepted: bool, resubmit: bool| ReturnCode { code: c.into(), meaning: m.into(), accepted, resubmit };
        let pur = |c: &str, m: &str| (c.to_string(), m.to_string());
        Self {
            p_date: None, p_unit: "weeks".into(), review_days: 10, turnaround_days: 10, review_cal: String::new(), work_cal: String::new(),
            weights: vec![vec![35.0, 35.0, 60.0], vec![15.0, 15.0, 20.0], vec![10.0, 10.0, 0.0], vec![10.0, 10.0, 0.0], vec![20.0, 20.0, 0.0], vec![10.0, 10.0, 20.0]],
            codes: vec![
                code("Code 1", "Approved – proceed", true, false), code("Code 2", "Approved with comments – proceed with the next revision", true, false),
                code("Code 3", "Revise and resubmit", false, true), code("Code 4", "Retained for information", true, false),
                code("Code 5", "Rejected", false, true), code("No Comment", "No reply within the review period (deemed accepted)", true, false),
            ],
            purposes: vec![pur("ICR", "Issued for client review"), pur("IFA", "Issued for approval"), pur("IFI", "Issued for information"), pur("IFD", "Issued for design"),
                pur("IFP", "Issued for purchase"), pur("IFH", "Issued for HAZOP"), pur("IFC1", "Issued for construction"), pur("IFC2", "Issued final"), pur("RED-LINE", "Red-line mark-up"), pur("AS-BUILT", "As built")],
            flow: Flow::default(), classes: vec![], docs: vec![], log: vec![], columns: vec![], words: BTreeMap::new(),
            lists: vec![
                RegList { name: "Vendors".into(), field: "vendor".into(), items: vec![] },
                RegList { name: "Packages".into(), field: "package".into(), items: vec![] },
                RegList { name: "Disciplines".into(), field: "disc".into(), items: vec![] },
                RegList { name: "Document types".into(), field: "kind".into(), items: vec![] },
                RegList { name: "States".into(), field: "state".into(), items: ["Active", "Hold", "Deleted", "Superseded"].iter().map(|v| ListItem { value: v.to_string(), label: String::new(), off: matches!(*v, "Deleted" | "Superseded") }).collect() },
            ],
        }
    }
}

/// A class of document (its name, such as "1", "A" or "Approval") and the steps of its cycle.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocClass { pub name: String, pub steps: Vec<DocStep> }
/// One step of a document's cycle: an issue with one of `purposes` (comma-separated) is sent, or
/// (`returned`) comes back with a code that accepts it, or with one of `codes` when they are given.
/// `weight` is the % of the document earned at the step; `days`, when given, the planned working
/// days from the step before (else the review period before a return, the turnaround after one).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocStep { pub name: String, pub purposes: String, pub returned: bool, pub codes: String, pub weight: f64, pub days: Option<i64> }
impl DocRegister {
    /// The classes and their steps: the register's own, or (older files) the three classes made
    /// from the issue flow and the six weighted steps.
    pub fn classes(&self) -> Vec<DocClass> {
        if !self.classes.is_empty() { return self.classes.clone() }
        let f = &self.flow;
        let w = |i: usize, k: usize| self.weights.get(i).and_then(|s| s.get(k)).copied().unwrap_or(0.0);
        let st = |name: &str, p: &str, returned: bool, weight: f64| DocStep { name: name.into(), purposes: p.into(), returned, weight, ..Default::default() };
        let full = |k: usize| DocClass { name: (k + 1).to_string(), steps: vec![
            st("First issue submitted", &f.first, false, w(0, k)), st("First issue accepted", &f.first, true, w(1, k)),
            st("Approval issue submitted", &f.approval, false, w(2, k)), st("Approval issue accepted", &f.approval, true, w(3, k)),
            st("Construction issue submitted", &f.construction, false, w(4, k)), st("Final issue submitted", &f.final_, false, w(5, k)),
        ] };
        vec![full(0), full(1), DocClass { name: "3".into(), steps: vec![
            st("Construction issue submitted", &f.construction, false, w(0, 2) + w(2, 2) + w(4, 2)), st("Construction issue accepted", &f.construction, true, w(1, 2) + w(3, 2)),
            st("Final issue submitted", &f.final_, false, w(5, 2)),
        ] }]
    }
}

/// A client return code: whether it accepts the issue, or asks for it again.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReturnCode { pub code: String, pub meaning: String, pub accepted: bool, pub resubmit: bool }

/// The issue purposes of the cycle: classes 1 and 2 go first → approval → construction → final;
/// class 3 goes construction → final.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flow { pub first: String, pub approval: String, pub construction: String, #[serde(rename = "final")] pub final_: String }
impl Default for Flow {
    fn default() -> Self { Self { first: "ICR".into(), approval: "IFA".into(), construction: "IFC1".into(), final_: "IFC2".into() } }
}

/// A vendor document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VDoc {
    pub id: u32,
    pub number: String,
    pub title: String,
    pub vendor: String,
    pub package: String,
    pub disc: String,
    pub kind: String,
    /// 1, 2 or 3.
    pub class: u8,
    pub key: bool,
    /// Marks such as MRB, VDB, IOM, PIM, Native, Eng. review, QA review.
    pub flags: Vec<String>,
    /// First issue at P + n (weeks or days), or on its own date.
    pub offset: Option<f64>,
    pub first: Option<NaiveDate>,
    pub weight: f64,
    /// Counted in progress (a recurring submission never is).
    pub progress: bool,
    pub recurring: bool,
    /// The task that needs the document.
    pub task: u32,
    pub remarks: String,
    /// Active, Hold, Deleted… (the States list says which are left out of the counts); "" = active.
    pub state: String,
    /// Values of the register's own columns, by column name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub own: BTreeMap<String, String>,
}

/// One submission of a document and the client's return.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Submission {
    pub id: u32,
    pub doc: u32,
    pub rev: String,
    pub purpose: String,
    pub transmittal: String,
    pub sent: Option<NaiveDate>,
    pub ret_transmittal: String,
    pub returned: Option<NaiveDate>,
    pub code: String,
    /// Comment sheet reference or remarks.
    pub crs: String,
}

/// The contract: its value, contract dates (with delay damages) and payment milestones.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contract {
    pub number: String,
    pub value: f64,
    /// A contract date with less float than this (calendar days) is "at risk".
    pub warn_days: i64,
    pub dates: Vec<ContractDate>,
    pub payments: Vec<Payment>,
    pub variations: Vec<Variation>,
    pub notices: Vec<Notice>,
    pub guarantees: Vec<Guarantee>,
    pub invoices: Vec<Invoice>,
    pub obligations: Vec<Obligation>,
    /// The kinds of notice the contract names, with the days it allows for each (a time bar).
    pub notice_kinds: Vec<NoticeKind>,
    /// A guarantee expiring within this many days is flagged (0 = 60).
    pub expiry_warn: i64,
    /// Days to pay an invoice when it does not say (0 = 30).
    pub invoice_terms: i64,
}
impl Contract {
    pub fn is_empty(&self) -> bool { *self == Self::default() }
}

/// A date the contract fixes, met by a task's finish; late, it costs delay damages.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ContractDate {
    pub id: u32,
    pub name: String,
    pub task: u32,
    pub date: Option<NaiveDate>,
    /// The value the damages are a share of (the unit's price); 0 = the contract value.
    pub value: f64,
    /// Damages in % of that value per week or part week late, after `grace` days, up to `ld_cap` %.
    pub ld_rate: f64,
    pub ld_cap: f64,
    pub grace: i64,
    pub note: String,
}

/// A variation (change order): claimed and approved money and days.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Variation {
    pub id: u32,
    pub no: String,
    pub desc: String,
    /// Client or Us.
    pub raised_by: String,
    /// Draft, Submitted, Approved, Rejected (or the contract's own words).
    pub status: String,
    pub submitted: Option<NaiveDate>,
    pub decided: Option<NaiveDate>,
    pub claimed: f64,
    pub approved: f64,
    pub days_claimed: i64,
    pub days_granted: i64,
    /// The delay event it comes from (Delay analysis), by name.
    pub delay_event: String,
    pub remarks: String,
}

/// A notice the contract requires within a time bar: due `days` after the event.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notice {
    pub id: u32,
    pub no: String,
    pub event: String,
    pub kind: String,
    pub event_date: Option<NaiveDate>,
    /// Days allowed; 0 takes the kind's days.
    pub days: i64,
    pub sent: Option<NaiveDate>,
    pub our_ref: String,
    /// The variation it supports, by number.
    pub linked: String,
}

/// A kind of notice and the days the contract allows for it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoticeKind { pub name: String, pub days: i64 }

/// A bond, guarantee or insurance: in force from `from` to `expires`, released when its task
/// finishes (plus `after` days).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guarantee {
    pub id: u32,
    pub name: String,
    pub basis: String,
    pub amount: f64,
    pub issuer: String,
    pub number: String,
    pub from: Option<NaiveDate>,
    pub expires: Option<NaiveDate>,
    /// The task whose finish releases it, and days after.
    pub task: u32,
    pub after: i64,
    pub released: Option<NaiveDate>,
}

/// An invoice: raised for a payment milestone (or on its own), certified, paid.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Invoice {
    pub id: u32,
    pub no: String,
    /// The payment milestone it bills (its id), 0 for none.
    pub payment: u32,
    pub amount: f64,
    pub invoiced: Option<NaiveDate>,
    /// Days to pay; 0 takes the contract's.
    pub terms: i64,
    pub certified: f64,
    pub retention: f64,
    pub paid: Option<NaiveDate>,
    pub remarks: String,
}

/// Something the contract makes one party do, once or every week, month or quarter.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Obligation {
    pub id: u32,
    pub clause: String,
    pub what: String,
    /// Us or Client.
    pub party: String,
    pub owner: String,
    pub due: Option<NaiveDate>,
    /// "", "week", "month" or "quarter".
    pub every: String,
    /// When it was last done.
    pub done: Option<NaiveDate>,
    pub remarks: String,
}

/// A payment milestone: a share of the contract value (or an amount), due `terms` days after its task finishes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Payment {
    pub id: u32,
    pub name: String,
    pub pct: f64,
    pub amount: f64,
    pub task: u32,
    pub terms: i64,
    pub invoiced: Option<NaiveDate>,
    pub paid: Option<NaiveDate>,
}

/// One subplan of a master plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SubPlan {
    /// The subplan's file, as last saved (found next to the master when the folder moves).
    pub file: String,
    /// Its name when last seen.
    pub name: String,
    /// Depth under the master: 0 = directly under it, 1 = under the subplan above, …
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub level: u8,
}

impl Default for Project {
    fn default() -> Self {
        Self::new("Project1", NaiveDate::from_ymd_opt(2026, 1, 5).unwrap())
    }
}

/// The Entry table of a new plan; a plan keeps its own (saved with it), so older plans look as they were.
pub const DEFAULT_COLUMNS: [(&str, i32); 9] =
    [("mode", 34), ("name", 260), ("dur", 74), ("start", 92), ("finish", 92), ("preds", 90), ("res", 140), ("pct", 64), ("tf", 70)];

fn is_zero(v: &i64) -> bool { *v == 0 }
fn is_zero_u8(v: &u8) -> bool { *v == 0 }
fn is_zero_i64(v: &i64) -> bool { *v == 0 }
fn is_zero_f64(v: &f64) -> bool { *v == 0.0 }
pub(crate) fn is_zero_u32(v: &u32) -> bool { *v == 0 }
fn is_false(v: &bool) -> bool { !*v }
fn is_day(u: &Unit) -> bool { *u == Unit::D }
fn is_asap(c: &Constraint) -> bool { *c == Constraint::ASAP }
fn is_zero_f(v: &f64) -> bool { *v == 0.0 }
fn is_fixed_dur(v: &TaskType) -> bool { *v == TaskType::FixedDuration }
fn is_task_act(v: &ActType) -> bool { *v == ActType::Task }
fn is_dur_pct(v: &PctType) -> bool { *v == PctType::Duration }
fn is_prorated(v: &Accrual) -> bool { *v == Accrual::Prorated }

impl Project {
    pub fn new(name: &str, start: NaiveDate) -> Self {
        Self {
            id: String::new(),
            format: FORMAT, name: name.into(), start, status: None, day_min: 480, manual_default: false,
            calendar: "Standard".into(), calendars: vec![Calendar::standard("Standard")], tasks: vec![], resources: vec![],
            next_uid: 1, columns: DEFAULT_COLUMNS.iter().map(|(f, w)| (f.to_string(), *w)).collect(),
            code: String::new(), description: String::new(), client: String::new(), manager: String::new(), location: String::new(),
            company: String::new(), logo: String::new(), currency: Currency::default(), setup_done: false,
            id_prefix: "A".into(), id_start: 1000, id_step: 10, opts: SchedOpts::default(), health: Default::default(), limits: Default::default(), delays: vec![],
            fields: vec![], codes: vec![], risks: vec![], snapshots: vec![], credit: vec![], log: vec![], titles: BTreeMap::new(), sheets: vec![], names: vec![], pictures: vec![], periods: PeriodOpts::default(), notes: vec![], ui: Value::Null, layouts: Default::default(), library: vec![], packs: vec![], subplans: vec![], master: String::new(), scenario_of: String::new(), scenario_mark: None, modules: vec![], baseline_unlocked: false, pct_decimals: 0, ccpm: None, optimise: None, locations: Default::default(), model4d: Default::default(), contract: Contract::default(), documents: DocRegister::default(), procurement: ProcRegister::default(), hse: Default::default(), board: Board::default(), import: None, revisions: Default::default(), team: Default::default(), hours: Default::default(), budget: Default::default(), issues: Default::default(), baseline_dates: BTreeMap::new(), carry: Default::default(),
        }
    }

    /// Reads a .dplan file, upgrading 0.1 files (whole working days, one Mon–Fri calendar).
    /// A file from a newer version (a `format` above `FORMAT`) is refused, never opened and saved over.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let mut v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        match &v["format"] {
            Value::Null => {}
            f => match f.as_u64() {
                Some(n) if n > u64::from(FORMAT) => return Err(format!("This plan was saved by a newer version of Datum Plan (file format {n}; this version reads up to {FORMAT}). Update Datum Plan (File › Updates) to open it.")),
                Some(_) => {}
                None => return Err(format!("The file's format number ({f}) is not valid.")),
            },
        }
        if v["format"].as_u64().unwrap_or(1) < 2 {
            let c = v["calendar"].take();
            let day = |on: bool| if on { json!(STD_HOURS) } else { json!([]) };
            let week: Vec<Value> = (0..7).map(|i| day(c["week"][i].as_bool().unwrap_or(i < 5))).collect();
            let exc: Vec<Value> = c["holidays"].as_array().into_iter().flatten().map(|d| json!({"name": "Holiday", "from": d, "to": d})).collect();
            v["calendars"] = json!([{ "name": "Standard", "week": week, "exceptions": exc }]);
            v["calendar"] = json!("Standard");
            for t in v.get_mut("tasks").and_then(Value::as_array_mut).into_iter().flatten() {
                t["dur"] = json!(t["dur"].as_i64().unwrap_or(0) * 480);
                for l in t.get_mut("preds").and_then(Value::as_array_mut).into_iter().flatten() {
                    l["lag"] = json!(l["lag"].as_i64().unwrap_or(0) * 480);
                }
                if let Some(d) = t["snet"].as_str().map(String::from) {
                    t["constraint"] = json!("SNET");
                    t["cdate"] = json!(d);
                }
            }
            v["format"] = json!(2);
        }
        if v["format"].as_u64().unwrap_or(2) < 3 {
            // 0.2 files kept one baseline per task in `bl`.
            for t in v.get_mut("tasks").and_then(Value::as_array_mut).into_iter().flatten() {
                if let Some(b) = t.as_object_mut().and_then(|o| o.remove("bl")) {
                    t["bls"] = json!({ "0": b });
                }
            }
            v["format"] = json!(3);
        }
        let mut p: Project = serde_json::from_value(v).map_err(|e| e.to_string())?;
        p.normalize();
        Ok(p)
    }

    /// Which tasks are inactive in effect: inactive themselves or under an inactive summary. The one
    /// rule the schedule, linked progress, reports and timesheets all use.
    pub fn off(&self) -> Vec<bool> { self.off_in(0..self.tasks.len()) }

    /// `off` for the rows `r` (a subtree), counting only the inactive rows inside it.
    pub fn off_in(&self, r: Range<usize>) -> Vec<bool> {
        let mut cut = u8::MAX;
        self.tasks[r].iter().map(|t| {
            if t.level <= cut { cut = if t.inactive { t.level } else { u8::MAX } }
            cut != u8::MAX
        }).collect()
    }

    /// Is task `i` inactive in effect (itself, or a summary above it)?
    pub fn inactive_at(&self, i: usize) -> bool {
        let Some(t) = self.tasks.get(i) else { return false };
        let mut lv = t.level;
        if t.inactive { return true }
        for u in self.tasks[..i].iter().rev() {
            if lv == 0 { break }
            if u.level < lv { if u.inactive { return true } lv = u.level }
        }
        false
    }

    pub fn is_summary(&self, i: usize) -> bool {
        self.tasks.get(i + 1).is_some_and(|n| n.level > self.tasks[i].level)
    }

    /// Task `i` and all its descendants.
    pub fn subtree(&self, i: usize) -> Range<usize> {
        let l = self.tasks[i].level;
        let mut j = i + 1;
        while j < self.tasks.len() && self.tasks[j].level > l {
            j += 1;
        }
        i..j
    }

    pub fn idx(&self, uid: u32) -> Option<usize> {
        self.tasks.iter().position(|t| t.uid == uid)
    }

    pub fn res_idx(&self, uid: u32) -> Option<usize> {
        self.resources.iter().position(|r| r.uid == uid)
    }

    pub fn new_task(&mut self, name: &str, level: u8, dur: i64) -> Task {
        let uid = self.next_uid;
        self.next_uid += 1;
        let code = self.next_code();
        Task { uid, name: name.into(), level, dur, manual: self.manual_default, code, task_type: self.opts.task_type_default, effort: self.opts.effort_default, ..Default::default() }
    }

    /// The next Activity ID (A1000, A1010…), or empty when numbering is off.
    pub fn next_code(&self) -> String {
        if self.id_prefix.is_empty() && self.id_step == 0 {
            return String::new();
        }
        let n = self.tasks.iter().filter_map(|t| t.code.strip_prefix(self.id_prefix.as_str())?.parse::<u32>().ok()).max();
        // Past the last number there is no ID to give.
        n.map_or(Some(self.id_start), |n| n.checked_add(self.id_step.max(1))).map_or(String::new(), |n| format!("{}{n}", self.id_prefix))
    }

    /// Effective leveling priority.
    pub fn priority(&self, i: usize) -> u16 {
        self.tasks[i].priority.unwrap_or(500)
    }

    /// Finds a resource by name, adding a work resource if there is none.
    pub fn resource(&mut self, name: &str) -> u32 {
        if let Some(r) = self.resources.iter().find(|r| r.name.eq_ignore_ascii_case(name)) {
            return r.uid;
        }
        let uid = self.resources.iter().map(|r| r.uid).max().unwrap_or(0) + 1;
        self.resources.push(Resource { uid, name: name.into(), ..Default::default() });
        uid
    }

    /// The plan without its tasks and with snapshots' rows left out: what the window keeps of it.
    /// (Copying the tasks only to drop them cost a tenth of a second per edit at 100,000 tasks.)
    #[allow(clippy::clone_on_copy)]
    pub fn head(&self) -> Project {
        let snapshots = self.snapshots.iter().map(|s| Snapshot { date: s.date, label: s.label.clone(), comment: s.comment.clone(), finish: s.finish, pct: s.pct, cost: s.cost, rows: vec![], health: s.health, spi: s.spi, cpi: s.cpi, spi_t: s.spi_t,
            figs: s.figs.clone(), hash: s.hash.clone(), template: s.template.clone(), quality: s.quality.clone(), notes: s.notes.clone(), ledger: vec![], since: s.since.clone(), moved: s.moved, corrections: s.corrections.clone() }).collect();
        Project { tasks: vec![], snapshots, id: self.id.clone(), format: self.format.clone(), name: self.name.clone(), start: self.start.clone(), status: self.status.clone(), day_min: self.day_min.clone(), manual_default: self.manual_default.clone(), calendar: self.calendar.clone(), calendars: self.calendars.clone(), resources: self.resources.clone(), next_uid: self.next_uid.clone(), columns: self.columns.clone(), code: self.code.clone(), description: self.description.clone(), client: self.client.clone(), manager: self.manager.clone(), location: self.location.clone(), company: self.company.clone(), logo: self.logo.clone(), currency: self.currency.clone(), setup_done: self.setup_done.clone(), id_prefix: self.id_prefix.clone(), id_start: self.id_start.clone(), id_step: self.id_step.clone(), opts: self.opts.clone(), health: self.health.clone(), limits: self.limits.clone(), delays: self.delays.clone(), fields: self.fields.clone(), codes: self.codes.clone(), risks: self.risks.clone(), credit: self.credit.clone(), log: self.log.clone(), titles: self.titles.clone(), sheets: self.sheets.clone(), names: self.names.clone(), pictures: self.pictures.clone(), periods: self.periods.clone(), notes: self.notes.clone(), ui: self.ui.clone(), layouts: self.layouts.clone(), library: self.library.clone(), packs: self.packs.clone(), subplans: self.subplans.clone(), master: self.master.clone(), scenario_of: self.scenario_of.clone(), scenario_mark: self.scenario_mark, modules: self.modules.clone(), baseline_unlocked: self.baseline_unlocked, pct_decimals: self.pct_decimals, ccpm: self.ccpm.clone(), optimise: self.optimise.clone(), locations: self.locations.clone(), model4d: self.model4d.clone(), contract: self.contract.clone(), documents: self.documents.clone(), procurement: self.procurement.clone(), hse: self.hse.clone(), board: self.board.clone(), import: self.import.clone(), revisions: crate::merge::Revisions { base: None, map: vec![], log: self.revisions.log.clone() }, team: self.team.head(), hours: self.hours.head(), budget: Default::default(), issues: Default::default(), baseline_dates: self.baseline_dates.clone(), carry: crate::carry::Shared::new(self.carry.head()) }
    }

    pub fn cal(&self, name: Option<&str>) -> &Calendar {
        let n = name.unwrap_or(&self.calendar);
        self.calendars.iter().find(|c| c.name == n).or_else(|| self.calendars.iter().find(|c| c.name == self.calendar)).unwrap_or(&self.calendars[0])
    }

    /// Repairs anything an edit or a hand-made file can leave inconsistent.
    pub fn normalize(&mut self) {
        self.calendars.iter_mut().for_each(Calendar::tidy);
        self.resources.iter_mut().flat_map(|r| r.exceptions.iter_mut()).for_each(|e| tidy_hours(&mut e.hours));
        if !self.budget.is_empty() { self.budget.tidy() }
        crate::lob::tidy(self);
        if !self.issues.is_empty() { self.issues.tidy() }
        if !self.library.is_empty() { crate::viewlib::tidy_plan(self) }
        if !self.hours.rows.is_empty() || !self.hours.applied.is_empty() {
            let (t, r) = (self.tasks.iter().map(|t| t.uid).collect(), self.resources.iter().map(|r| r.uid).collect());
            self.hours.tidy(&t, &r);
        }
        // Pictures: images only, within the size limits, unique ids; sheet pictures point at one.
        self.pictures.retain(|x| x.data.starts_with("data:image/") && x.data.len() <= MAX_PICTURE_LEN);
        self.pictures.truncate(MAX_PICTURES);
        let mut seen = std::collections::HashSet::new();
        self.pictures.retain(|x| x.id > 0 && seen.insert(x.id));
        for s in &mut self.sheets {
            s.images.retain(|i| seen.contains(&i.pic));
            s.images.truncate(500);
            s.images.iter_mut().for_each(|i| (i.w, i.h) = (i.w.clamp(8, 4000), i.h.clamp(8, 4000)));
            s.charts.truncate(if s.chartsheet { 1 } else { 100 });
            s.charts.iter_mut().for_each(SheetChart::tidy);
            // Merges: real ranges of more than one cell that do not overlap one another.
            let mut kept: Vec<(u32, u32, u32, u32)> = vec![];
            s.merges = std::mem::take(&mut s.merges).into_iter().filter_map(|m| {
                let g = sheet_range(&m).filter(|g| (g.0, g.1) != (g.2, g.3) && g.2 - g.0 < 10_000 && g.3 - g.1 < 1_000)?;
                if kept.len() >= 5_000 || kept.iter().any(|k| g.0 <= k.2 && k.0 <= g.2 && g.1 <= k.3 && k.1 <= g.3) { return None }
                kept.push(g);
                Some(format!("{}{}:{}{}", crate::sheet::col_name(g.1), g.0 + 1, crate::sheet::col_name(g.3), g.2 + 1))
            }).collect();
            s.heights.retain(|_, h| *h != 0);
            s.heights.values_mut().for_each(|h| *h = (*h).clamp(6, 600));
            for v in [&mut s.hide_rows, &mut s.hide_cols] { v.sort_unstable(); v.dedup(); v.retain(|x| *x < 1_048_576); v.truncate(20_000); }
            s.cond.retain(|c| COND_OPS.contains(&c.op.as_str()) && sheet_range(&c.range).is_some());
            s.cond.truncate(500);
            s.notes.retain(|a, t| !t.trim().is_empty() && gridcraft_core::CellRef::parse(a).is_some());
            if s.notes.len() > 20_000 { s.notes = std::mem::take(&mut s.notes).into_iter().take(20_000).collect(); }
            s.notes.values_mut().for_each(|t| if t.len() > 32_000 { *t = t.chars().take(8_000).collect() });
            if s.filter.as_ref().is_some_and(|f| sheet_range(&f.range).is_none()) { s.filter = None; }
            if let Some(f) = &mut s.filter {
                let (_, c0, _, c1) = sheet_range(&f.range).unwrap_or_default();
                f.cols.retain(|x| x.col >= c0 && x.col <= c1 && (x.op.is_empty() || crate::sheetx::FILTER_OPS.contains(&x.op.as_str())));
                f.cols.truncate(500);
                for x in &mut f.cols { if let Some(v) = &mut x.values { v.truncate(10_000); } x.a.truncate(500); x.b.truncate(500); }
            }
            s.valid.retain(|v| sheet_range(&v.range).is_some() && (v.op.is_empty() || crate::sheetx::VALID_OPS.contains(&v.op.as_str())) && match v.kind.as_str() {
                "" => !v.list.is_empty() || !v.src.trim().is_empty(),
                "any" => !v.prompt.trim().is_empty(),
                k => crate::sheetx::VALID_KINDS.contains(&k) && !v.a.trim().is_empty(),
            });
            s.valid.truncate(500);
            for v in &mut s.valid {
                v.list.truncate(1_000); v.list.iter_mut().for_each(|x| cut(x, 255)); cut(&mut v.src, 200);
                cut(&mut v.a, 255); cut(&mut v.b, 255); cut(&mut v.prompt, 1_000); cut(&mut v.error, 1_000);
            }
            for c in &mut s.cond { c.a.truncate(500); c.b.truncate(500); c.style.truncate(500); }
            // Tables: real ranges of two rows or more that do not overlap; unique names (Table1, Table2…).
            let mut kept: Vec<(u32, u32, u32, u32)> = vec![];
            s.tables.retain(|t| { let Some(g) = sheet_range(&t.range).filter(|g| g.2 > g.0 && g.3 - g.1 < 500 && kept.len() < 200) else { return false }; let ok = !kept.iter().any(|k| g.0 <= k.2 && k.0 <= g.2 && g.1 <= k.3 && k.1 <= g.3); if ok { kept.push(g) } ok });
            let mut names = std::collections::HashSet::new();
            for t in &mut s.tables {
                if !TABLE_STYLES.contains(&t.style.as_str()) { t.style.clear() }
                t.name = t.name.trim().chars().filter(|c| c.is_alphanumeric() || *c == '_').take(60).collect();
                if t.name.is_empty() || t.name.starts_with(|c: char| c.is_ascii_digit()) || !names.insert(t.name.to_lowercase()) { t.name = (1..).map(|i| format!("Table{i}")).find(|n| !names.contains(&n.to_lowercase())).unwrap_or_default(); names.insert(t.name.to_lowercase()); }
            }
            s.sparks.retain(|x| sheet_range(&x.cell).is_some() && !x.src.trim().is_empty());
            s.sparks.truncate(500);
            for x in &mut s.sparks { if !["line", "column", "winloss"].contains(&x.kind.as_str()) { x.kind = "line".into() } cut(&mut x.src, 300); cut(&mut x.color, 20); }
            for m in [&mut s.row_levels, &mut s.col_levels] { m.retain(|_, l| *l > 0); m.values_mut().for_each(|l| *l = (*l).min(7)); if m.len() > 100_000 { *m = std::mem::take(m).into_iter().take(100_000).collect() } }
            if let Some(pg) = &mut s.page {
                pg.scale = if pg.scale == 0 { 0 } else { pg.scale.clamp(10, 400) };
                pg.fit_w = pg.fit_w.min(50); pg.fit_h = pg.fit_h.min(50);
                if let Some(m) = &mut pg.margins { m.iter_mut().for_each(|x| *x = if x.is_finite() { x.clamp(0.0, 100.0) } else { 10.0 }); }
                if sheet_range(&pg.area).is_none() { pg.area.clear() }
                if !pg.titles.is_empty() && !pg.titles.split(':').all(|x| x.trim().parse::<u32>().is_ok_and(|n| n > 0)) { pg.titles.clear() }
                for b in [&mut pg.breaks, &mut pg.col_breaks] { b.sort_unstable(); b.dedup(); b.retain(|r| *r > 0); b.truncate(1000); }
                pg.paper.truncate(20); pg.orient.truncate(20);
            }
            if !(s.color.len() == 7 && s.color.starts_with('#') && s.color[1..].chars().all(|c| c.is_ascii_hexdigit())) { s.color.clear() }
        }
        // Defined names: valid, unique in their scope (the plan, or a sheet it has: spelt as the tab is),
        // at most 1,000, each a formula ("=0.05", "=Prices!$B$2:$B$9").
        let mut seen = std::collections::HashSet::new();
        for n in &mut self.names {
            n.name = n.name.trim().to_string(); n.formula = n.formula.trim().to_string(); if !n.formula.starts_with('=') { n.formula.insert(0, '=') } cut(&mut n.comment, 255);
            if let Some(s) = self.sheets.iter().find(|s| !n.sheet.is_empty() && s.name.eq_ignore_ascii_case(n.sheet.trim())) { n.sheet = s.name.clone() }
        }
        let tabs: Vec<&str> = self.sheets.iter().map(|s| s.name.as_str()).collect();
        self.names.retain(|n| crate::sheetx::name_problem(&n.name).is_none() && n.formula.len() > 1 && n.formula.len() <= 8_000 && (n.sheet.is_empty() || tabs.contains(&n.sheet.as_str())) && seen.insert((n.name.to_lowercase(), n.sheet.to_lowercase())));
        self.names.truncate(1_000);
        // At least one tab stays visible.
        if !self.sheets.is_empty() && self.sheets.iter().all(|s| s.hidden) { self.sheets[0].hidden = false }
        if self.calendars.is_empty() {
            self.calendars.push(Calendar::standard("Standard"));
        }
        if !self.calendars.iter().any(|c| c.name == self.calendar) {
            self.calendar = self.calendars[0].name.clone();
        }
        if !(1..=DAY_MAX).contains(&self.day_min) {
            self.day_min = 480;
        }
        // Damaged or hand-made files: keep every span within MAX_SPAN working minutes and every
        // number finite, so the scheduler never meets values it cannot represent.
        let span = |v: i64| v.clamp(-MAX_SPAN, MAX_SPAN);
        let fin = |v: f64| if v.is_finite() { v } else { 0.0 };
        let mut prev: i32 = -1;
        // People work at most 1000 %; a material quantity or a cost amount can be far larger.
        let work: std::collections::HashSet<u32> = self.resources.iter().filter(|r| r.kind == ResKind::Work).map(|r| r.uid).collect();
        for t in &mut self.tasks {
            t.level = (t.level as i32).min(prev + 1).max(0) as u8;
            prev = t.level as i32;
            t.dur = span(t.dur).max(0);
            t.pct = t.pct.min(100.0);
            t.phys = t.phys.min(100);
            t.level_delay = span(t.level_delay).max(0);
            (t.dmin, t.dmax) = (span(t.dmin).max(0), span(t.dmax).max(0));
            t.splits.retain(|&(a, g)| a > 0 && g > 0);
            t.splits.sort_unstable();
            t.splits.dedup_by_key(|x| x.0);
            t.splits.iter_mut().for_each(|x| *x = (span(x.0), span(x.1)));
            t.splits.truncate(100);
            t.preds.iter_mut().for_each(|l| { l.lag = if l.pct { l.lag.clamp(-10_000, 10_000) } else { span(l.lag) }; l.elapsed &= !l.pct });
            (t.qty, t.qty_done, t.fixed_cost) = (fin(t.qty).max(0.0), fin(t.qty_done).max(0.0), fin(t.fixed_cost));
            t.res.iter_mut().for_each(|a| a.units = fin(a.units).clamp(0.0, if work.contains(&a.res) { 1000.0 } else { 1e12 }));
            // Sums of huge amounts overflow; a NaN or infinity would be saved as null and the file could not be opened.
            t.bls.values_mut().for_each(|b| (b.cost, b.work) = (fin(b.cost), b.work.map(fin)));
            t.expenses.iter_mut().for_each(|e| (e.planned, e.actual) = (fin(e.planned), fin(e.actual)));
            t.steps.iter_mut().for_each(|s| s.weight = fin(s.weight));
        }
        for s in &mut self.snapshots {
            (s.pct, s.cost) = (fin(s.pct), fin(s.cost));
            s.rows.iter_mut().for_each(|r| r.cost = fin(r.cost));
        }
        self.risks.iter_mut().for_each(|r| r.days = fin(r.days));
        self.credit.iter_mut().flat_map(|r| &mut r.steps).for_each(|s| s.1 = fin(s.1));
        self.next_uid = self.next_uid.max(self.tasks.iter().map(|t| t.uid.saturating_add(1)).max().unwrap_or(1));
        let uids: std::collections::HashSet<u32> = self.tasks.iter().map(|t| t.uid).collect();
        let res: std::collections::HashSet<u32> = self.resources.iter().map(|r| r.uid).collect();
        let cals: Vec<String> = self.calendars.iter().map(|c| c.name.clone()).collect();
        // A task cannot be linked to its own summary tasks.
        let mut stack: Vec<(u8, u32)> = vec![];
        let anc: std::collections::HashMap<u32, Vec<u32>> = self.tasks.iter().map(|t| {
            stack.retain(|&(l, _)| l < t.level);
            let a = stack.iter().map(|&(_, u)| u).collect();
            stack.push((t.level, t.uid));
            (t.uid, a)
        }).collect();
        for t in &mut self.tasks {
            let me = t.uid;
            let mut seen = std::collections::HashSet::new();
            t.preds.retain(|l| l.pred != me && uids.contains(&l.pred) && !anc[&me].contains(&l.pred) && !anc[&l.pred].contains(&me) && seen.insert(l.pred));
            t.res.retain(|a| res.contains(&a.res));
            if t.cal.as_ref().is_some_and(|c| !cals.contains(c)) {
                t.cal = None;
            }
        }
        if self.columns.is_empty() {
            self.columns = Project::new("", self.start).columns;
        }
        // Links to other plans: a sensible number, lags and dates inside the calendar's range.
        let (lo, hi) = (crate::cal::at(crate::cal::lo()), crate::cal::at(crate::cal::hi()));
        for t in &mut self.tasks {
            t.ext.truncate(200);
            for x in &mut t.ext {
                x.lag = x.lag.clamp(-MAX_SPAN, MAX_SPAN);
                (x.start, x.finish) = (x.start.clamp(0, hi), x.finish.clamp(0, hi));
                if x.start < lo { x.start = 0 }
                if x.finish < lo { x.finish = 0 }
            }
        }
        // Subplans: a sensible number, each file once, a hierarchy without jumps.
        self.subplans.truncate(500);
        let mut seen = std::collections::HashSet::new();
        self.subplans.retain(|s| !s.file.is_empty() && seen.insert(crate::links::file_name(&s.file).to_lowercase()));
        let mut prev = None::<u8>;
        for s in &mut self.subplans {
            s.level = s.level.min(prev.map_or(0, |p| p + 1)).min(8);
            prev = Some(s.level);
        }
        for r in &mut self.resources {
            (r.max, r.rate, r.per_use, r.ovt) = (fin(r.max).clamp(0.0, 1e6), fin(r.rate), fin(r.per_use), fin(r.ovt));
            r.tables.iter_mut().flatten().for_each(|x| (x.std, x.ovt, x.per_use) = (fin(x.std), fin(x.ovt), fin(x.per_use)));
            r.avail.iter_mut().for_each(|a| a.max = fin(a.max).clamp(0.0, 1e6));
            if r.cal.as_ref().is_some_and(|c| !cals.contains(c)) {
                r.cal = None;
            }
            // A person's leave: whole ranges the right way round, no more than a few hundred of them.
            r.exceptions.retain(|e| e.to >= e.from);
            r.exceptions.truncate(500);
        }
        if self.currency.code.is_empty() {
            self.currency = Currency::default();
        }
    }
}

/// A % complete as stored: 0 to 100, to 2 decimals.
pub fn round_pct(v: f64) -> f64 { (v.clamp(0.0, 100.0) * 100.0).round() / 100.0 }
fn pct2<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> { Ok(round_pct(<f64 as serde::Deserialize>::deserialize(d)?)) }
/// A % complete as a whole number for formats that take one: above 0 stays started, only 100 is complete.
pub fn pct_whole(v: f64) -> u8 { if v <= 0.0 { 0 } else if v >= 100.0 { 100 } else { v.round().clamp(1.0, 99.0) as u8 } }

/// A new plan identity: 32 hex digits from the system's random hashing keys and the clock.
pub fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || { let mut h = std::collections::hash_map::RandomState::new().build_hasher(); h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())); h.finish() };
    format!("{:016x}{:016x}", part(), part())
}

impl Task {
    /// The task's weight in its summaries' % complete: its duration, or for a task that mirrors one in
    /// another plan the work that task holds, so a master adds up as its packages do.
    pub fn weight(&self) -> i64 { if self.ext_work > 0 && crate::sched::mirrored(self).is_some() { self.ext_work } else { self.dur } }
    /// Its planned % as the other plan gives it, for a task that mirrors one in another plan.
    pub fn planned_from_link(&self) -> Option<f64> { self.ext_planned.filter(|_| crate::sched::mirrored(self).is_some()) }
}
