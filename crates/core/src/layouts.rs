//! Named layouts: a way of looking at the task sheet and the Gantt chart saved under a name (the
//! view, table and column widths, filter, group, sort, outline level and zoom), kept in the plan
//! file; and the built-in ones, whose filters use dates relative to the status date.
use crate::model::Project;
use crate::query::{Filter, Rule};
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

/// Saved layouts a plan keeps at most.
pub const MAX_LAYOUTS: usize = 100;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub name: String,
    /// The view it belongs to: "gantt" or "tracking".
    pub view: String,
    pub table: String,
    /// The table's columns and widths (a negative width is a hidden column); empty: the table as it is.
    pub cols: Vec<(String, i32)>,
    pub filter: Filter,
    pub group: Vec<String>,
    pub sort: Vec<(String, bool)>,
    /// Outline levels shown (0 = all).
    pub level: u8,
    /// Gantt zoom in pixels per day (0 = leave it as it is).
    pub zoom: f64,
}

/// The plan's layouts and the one it opens with.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layouts {
    pub list: Vec<Layout>,
    /// The layout the plan opens with: a saved or built-in name, empty for none.
    pub default: String,
}

impl Layouts {
    pub fn is_empty(&self) -> bool { self.list.is_empty() && self.default.is_empty() }
}

/// The built-in layouts' names (the window shows them in its language).
pub const NAMES: [&str; 5] = ["3-Week Look-ahead", "Critical", "Late Against Baseline", "Milestones", "This Period"]; // i18n

/// The built-in layouts. Their filters read [Status] (the status date, or today without one) and
/// [Period] (the first day of the reporting week that holds it): the engine works the dates out.
pub fn builtins() -> Vec<Layout> {
    let l = |name: &str, view: &str, table: &str, zoom: f64, rules: &[(&str, &str, &str)]| Layout {
        name: name.into(), view: view.into(), table: table.into(), zoom,
        filter: Filter { name: name.into(), summaries: true, highlight: false, rules: rules.iter().map(|(f, t, v)| Rule { field: f.to_string(), test: t.to_string(), value: v.to_string(), ..Rule::default() }).collect() },
        ..Layout::default()
    };
    vec![
        l(NAMES[0], "gantt", "Entry", 40.0, &[("start", "is less than or equal to", "[Status]+3w"), ("finish", "is greater than or equal to", "[Status]"), ("pct", "is less than", "100")]),
        l(NAMES[1], "gantt", "Entry", 14.0, &[("critical", "equals", "Yes")]),
        l(NAMES[2], "tracking", "Variance", 14.0, &[("vfinish", "is greater than", "0")]),
        l(NAMES[3], "gantt", "Entry", 4.0, &[("milestone", "equals", "Yes")]),
        l(NAMES[4], "gantt", "Tracking", 40.0, &[("start", "is less than or equal to", "[Status]"), ("finish", "is greater than or equal to", "[Period]")]),
    ]
}

fn same(a: &str, b: &str) -> bool { a.trim().eq_ignore_ascii_case(b.trim()) }

/// A layout by name: the plan's own first, then a built-in one.
pub fn find(p: &Project, name: &str) -> Option<Layout> {
    p.layouts.list.iter().find(|l| same(&l.name, name)).cloned().or_else(|| builtins().into_iter().find(|l| same(&l.name, name)))
}

pub(crate) fn check(l: &Layout) -> Result<(), String> {
    let n = l.name.trim();
    if n.is_empty() || n.chars().count() > 60 { return Err("A layout's name has 1 to 60 characters.".into()) }
    if builtins().iter().any(|b| same(&b.name, n)) { return Err(format!("{n} is a built-in layout: choose another name.")) }
    if l.cols.len() > 400 || l.group.len() > 10 || l.sort.len() > 10 || l.filter.rules.len() > 50 { return Err("That layout is too large to keep.".into()) }
    if !(l.zoom.is_finite() && (0.0..=1000.0).contains(&l.zoom)) { return Err("The layout's zoom is out of range.".into()) }
    Ok(())
}

/// Saves a layout (replacing one of the same name), renames or changes `old`, or removes `old`
/// (layout None). The plan's default follows a rename and is cleared when its layout goes.
pub fn put(p: &mut Project, old: Option<String>, layout: Option<Layout>) -> Result<(), String> {
    let ls = &mut p.layouts;
    let at = |ls: &Layouts, n: &str| ls.list.iter().position(|l| same(&l.name, n));
    match (old, layout) {
        (None, None) => Err("Name the layout to remove.".into()),
        (Some(o), None) => {
            let k = at(ls, &o).ok_or("That layout no longer exists.")?;
            if same(&ls.default, &o) { ls.default.clear() }
            ls.list.remove(k);
            Ok(())
        }
        (old, Some(mut l)) => {
            check(&l)?;
            l.name = l.name.trim().into();
            l.filter.name = if l.filter.rules.is_empty() { "All Tasks".into() } else { l.filter.name.clone() };
            let me = match &old { Some(o) => Some(at(ls, o).ok_or("That layout no longer exists.")?), None => at(ls, &l.name) };
            if let Some(k) = at(ls, &l.name).filter(|&k| Some(k) != me) { return Err(format!("A layout named {} exists already.", ls.list[k].name)) }
            match me {
                Some(k) => {
                    if same(&ls.default, &ls.list[k].name) { ls.default = l.name.clone() }
                    let (was, now) = (ls.list[k].name.clone(), l.name.clone());
                    ls.list[k] = l;
                    // A renamed copy of a views library item keeps its item.
                    for o in p.library.iter_mut().filter(|o| o.kind == "layout" && same(&o.name, &was)) { o.name = now.clone() }
                }
                None if ls.list.len() >= MAX_LAYOUTS => return Err(format!("A plan keeps at most {MAX_LAYOUTS} layouts: delete one first.")),
                None => ls.list.push(l),
            }
            Ok(())
        }
    }
}

/// Sets the layout the plan opens with (empty: none).
pub fn set_default(p: &mut Project, name: &str) -> Result<(), String> {
    p.layouts.default = if name.trim().is_empty() { String::new() } else { find(p, name).ok_or("That layout no longer exists.")?.name };
    Ok(())
}

/// A date written relative to the status date in a filter value: [Status], [Status]+21, [Status]-1w,
/// [Period] (the first day of the reporting week holding the status date), [Today]. Case does not
/// matter; a number counts calendar days, or weeks with w.
pub fn rel_date(text: &str, status: NaiveDate, today: NaiveDate, week_end: u8) -> Option<NaiveDate> {
    let t = text.trim().to_lowercase();
    let (base, rest) = if let Some(r) = t.strip_prefix("[status]") { (status, r) }
        else if let Some(r) = t.strip_prefix("[today]") { (today, r) }
        else {
            let r = t.strip_prefix("[period]")?;
            // Days since the last week end before the status date: 6 when the status date is a week end.
            let k = (status.weekday().num_days_from_monday() as i64 - week_end as i64 - 1).rem_euclid(7);
            (status - Duration::days(k), r)
        };
    let rest = rest.replace(' ', "");
    if rest.is_empty() { return Some(base) }
    let (num, mul) = match rest.strip_suffix('w') { Some(n) => (n, 7), None => (rest.strip_suffix('d').unwrap_or(&rest), 1) };
    let n: i64 = num.parse().ok()?;
    base.checked_add_signed(Duration::days(n.clamp(-36_500, 36_500) * mul))
}
