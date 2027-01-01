//! Report Packs: a set of content items in order, a template's look and the outputs, saved by name
//! in the plan (`Project.packs`) and exported in one click. The engine builds a pack into a `Deck`
//! (slides of figures, tables, charts, pictures and text, every value worked out here); writers turn
//! a deck into a file (io/pptx.rs, io/docx.rs). Narrative boxes keep the user's text per reporting
//! period in the pack (`Pack.narr`, changed only by `Op::Narrative`; see pack/narr.rs). The window
//! only arranges the items and previews the deck. A pack may take a company's own style (a
//! presentation .pptx/.potx and a document .docx/.dotx, kept in the pack, see `StyleFile` and
//! io/ooxml.rs), and {placeholders} typed in its text are filled from the engine (pack/ph.rs);
//! a pack saved as a template is a .dpack file for every plan (pack/tpl.rs).
use crate::cal::{date_of, DAY};
use crate::fields::Calc;
use crate::model::Project;
use crate::packsvg::{self, Scene};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Packs a plan keeps, items a pack holds, and the text a text item holds.
pub const MAX_PACKS: usize = 50;
pub const MAX_ITEMS: usize = 80;
const MAX_TEXT: usize = 4000;
/// Table rows on one slide, and Gantt rows on one picture.
pub const ROWS: usize = 14;
const GANTT_ROWS: usize = 24;
/// Slides one item may make (a long table or Gantt is cut after this many).
const MAX_SLIDES: usize = 12;

/// A saved pack.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pack {
    pub name: String,
    /// The built-in template it started from (empty: built by hand).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub template: String,
    /// The look: "blue", "mono" or "grey" (a company style file can name its own later).
    pub look: String,
    /// The files written: "pptx", "docx" or both.
    pub out: Vec<String>,
    /// The title page's subtitle (empty: the pack's name).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Pictures of the plan's library on the title page (empty: the company logo and the client's).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub logos: Vec<u32>,
    pub items: Vec<Item>,
    /// The narrative boxes' text, per box and period (kept by `put`; only `Op::Narrative` changes it).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub narr: Vec<Narr>,
    /// The company's own style files (one presentation, one document); the window sees them without their bytes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<StyleFile>,
    /// The charts' look with a company style: "company" (its theme and chart style, the default when
    /// empty) or "pack" (the pack's look).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub charts: String,
    /// A closed period (1 the first) the pack reports: its key figures and change ledger are the
    /// period's as stored at the close, the status date is the period's (none: the plan as it is now).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<u32>,
}

/// A company style: a presentation (.pptx, .potx) or document (.docx, .dotx) file, its name and its bytes (base64).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleFile {
    /// "pptx" or "docx".
    pub kind: String,
    pub file: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub data: String,
}

/// The size of a style file (base64 characters, about 12 MB of file).
pub const MAX_STYLE: usize = 16_000_000;

/// The text of one narrative box for one reporting period (the period's last day).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Narr {
    pub key: String,
    pub period: Option<NaiveDate>,
    pub text: String,
    /// Written by an assistant and not yet reviewed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub draft: bool,
}

/// One content item and its options (each kind reads the options it has; see `CATALOGUE`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub kind: String,
    /// The slide title (empty: the item's own name).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// "chart" (default) or "table", for items that can be either.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub show: String,
    /// "week" or "month" (empty: the plan's reporting period).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// The baseline compared with (0–10).
    #[serde(skip_serializing_if = "is_zero")]
    pub base: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<NaiveDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<NaiveDate>,
    /// Outline level (phases, cost report, WBS map), or the weeks of a look-ahead.
    #[serde(skip_serializing_if = "is_zero")]
    pub level: u8,
    /// A source: a layout, dashboard, sheet range or Report Builder report by name, or a choice ("critical", "period").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub src: String,
    /// The text of a heading or text item.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Keep to one slide (a long table is cut, with how many rows were left out).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub one: bool,
    /// Share a slide with the next item (two per slide).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pair: bool,
    /// A narrative box's key in the pack (its text per period is in `Pack.narr`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// No status-date line on a time-based chart (it is drawn by default).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_status: bool,
}

fn is_zero(v: &u8) -> bool { *v == 0 }

// ---------- the catalogue, the looks and the templates ----------

/// One kind of content: key, group, name, what it shows, and the options it takes
/// (show, unit, base, range, level, weeks, src:<what>, text, status (the status-date line), one, pair), and the module it needs.
#[derive(Serialize, Clone, Debug)]
pub struct Kind { pub key: &'static str, pub group: &'static str, pub name: &'static str, pub about: &'static str, pub opts: &'static str, pub module: &'static str }

const fn k(key: &'static str, group: &'static str, name: &'static str, about: &'static str, opts: &'static str, module: &'static str) -> Kind { Kind { key, group, name, about, opts, module } }

/// Everything a pack can hold, in the order the picker lists it.
pub const CATALOGUE: [Kind; 43] = [
    k("title", "Summary", "Title page", "Project name, status date, the pack's title and logos", // i18n
        "", ""),
    k("figures", "Summary", "Key figures", "Forecast finish, finish against baseline, % complete, SPI, CPI, float and the status date", // i18n
        "pair", ""),
    k("scurve", "Progress", "S-curve", "Planned, actual and forecast cumulative progress", // i18n
        "show,unit,range,status,pair", ""),
    k("phases", "Progress", "Progress by phase", "Planned and actual % of each phase at the status date", // i18n
        "show,level,pair", ""),
    k("ev", "Progress", "Earned value", "Planned value, earned value and actual cost over time", // i18n
        "show,unit,status,pair", ""),
    k("perf", "Progress", "SPI and CPI trend", "The performance indices at each closed period and now", // i18n
        "show,status,pair", ""),
    k("period", "Progress", "Period result", "This period against the last: progress, finish, completed and slipped work", // i18n
        "unit,one", ""),
    k("milestones", "Milestones", "Milestone table", "Each milestone's forecast, baseline, variance and status", // i18n
        "base,one,pair", ""),
    k("protect", "Milestones", "Protected dates", "Protected dates the forecast passes, and what drives them", // i18n
        "one,pair", ""),
    k("mstrend", "Milestones", "Milestone trend", "How each milestone's forecast moved from period to period", // i18n
        "show,status,pair", ""),
    k("gantt", "Schedule", "Gantt chart", "The bars of the whole plan, the critical path or a saved layout", // i18n
        "src:layout,base,range,level,one", ""),
    k("lookahead", "Schedule", "Look-ahead", "The work of the next weeks", // i18n
        "show,weeks,one", ""),
    k("wbsmap", "Schedule", "WBS Map", "The plan's outline as a tree of boxes", // i18n
        "level", ""),
    k("network", "Schedule", "Network", "The logic between tasks: the critical path, or the whole plan when small", // i18n
        "src:network", ""),
    k("lob", "Schedule", "Line of balance", "Each trade's flow line through the locations, and the warnings: trades catching up, small buffers, shared locations, crews leaving", // i18n
        "level,one", ""),
    k("link4d", "Schedule", "4D progress", "The plant model's objects by state on the status date (not started, in progress, complete, temporary, removed) for each area, and the 4D checks", // i18n
        "", ""),
    k("changes", "Changes", "Change record", "What changed since the last closed period or the baseline", // i18n
        "src:changes,one,pair", ""),
    k("ledger", "Changes", "Change ledger", "The tasks whose dates moved in a closed period: before and after, what drove them, the revision they came from", // i18n
        "one", ""),
    k("revisions", "Changes", "Accepted revisions", "Revisions brought in, and the changes taken and left", // i18n
        "one,pair", ""),
    k("cost", "Cost and resources", "Cost report", "Budget, forecast, actual and variance by phase", // i18n
        "level,one,pair", ""),
    k("cashflow", "Cost and resources", "Cash flow", "Planned and forecast cost per period, and cumulative", // i18n
        "show,unit,status,pair", ""),
    k("manhours", "Cost and resources", "Man-hours", "Planned and earned man-hours per period", // i18n
        "show,unit,status,pair", ""),
    k("workload", "Cost and resources", "Workload", "Each person's peak share of capacity, and who is over", // i18n
        "unit,one,pair", ""),
    k("optimise", "Cost and resources", "Resource optimisation", "The ways to resolve the resources (shortest finish, lowest peak, balance, today's levelling) and what holds the finish", // i18n
        "one", ""),
    k("hours", "Cost and resources", "Timesheet hours", "Hours booked by each person in each week", // i18n
        "range,one,pair", ""),
    k("budget", "Cost and resources", "Budget summary", "Each account's current budget against baseline, forecast, actual and committed cost, with contingency and reserve", // i18n
        "level,one,pair", ""),
    k("budgetchanges", "Cost and resources", "Budget changes", "The budget-change log: what each change moved and its decision", // i18n
        "one,pair", ""),
    k("funding", "Cost and resources", "Funding vs spend", "Funds available against planned and forecast spend, cumulative, with the short periods", // i18n
        "show,unit,status,pair", ""),
    k("riskp", "Risk", "Finish confidence", "P50, P80 and P90 finish from the schedule risk analysis", // i18n
        "pair", ""),
    k("tornado", "Risk", "Tornado", "The tasks that drive the finish most", // i18n
        "pair", ""),
    k("riskreg", "Risk", "Risk register", "Open risks with score, owner and response", // i18n
        "one,pair", ""),
    k("issues", "Risk", "Open issues", "The issues register's open issues: severity, owner, due date and the measure against its limit", // i18n
        "one,pair", ""),
    k("issuesperiod", "Risk", "Issues raised and cleared this period", "Issues raised, and cleared or closed, since the last closed period", // i18n
        "one,pair", ""),
    k("procurement", "Registers", "Procurement status", "Orders, forecast delivery, the date needed and float", // i18n
        "show,status,one", "procurement"),
    k("documents", "Registers", "Vendor documents", "Documents by status, and those late", // i18n
        "show,status,one", "documents"),
    k("contract", "Registers", "Contract dates", "Contract milestones against the forecast, and delay damages", // i18n
        "one,pair", "contract"),
    k("hse", "Registers", "HSE", "Man-hours, incidents and rates per month", // i18n
        "show,status,pair", "hse"),
    k("dashboard", "Your own", "Dashboard page", "The figures, texts and tables of one of your dashboards", // i18n
        "src:dashboard", ""),
    k("sheet", "Your own", "Sheet range", "A range of one of your sheets as a table", // i18n
        "src:sheet,one,pair", ""),
    k("report", "Your own", "Report Builder report", "Each section of one of your reports", // i18n
        "src:report", ""),
    k("heading", "Text", "Section heading", "A divider slide with a heading", // i18n
        "text", ""),
    k("text", "Text", "Text", "A slide of your own text", // i18n
        "text,pair", ""),
    k("narrative", "Text", "Narrative box", "Your commentary for each period: written here or drafted by your AI assistant, kept with its period", // i18n
        "topic,hint,unit,pair", ""),
];

/// What a narrative box is about: the figures an assistant is given to draft it, and the default title.
pub const TOPICS: [(&str, &str); 7] = [("", "Commentary"), ("summary", "Executive summary"), ("progress", "Progress commentary"), ("lookahead", "Look-ahead notes"), // i18n
    ("risks", "Risks and issues"), ("changes", "Changes and revisions"), ("actions", "Next steps")]; // i18n

/// A look: its colours (hex without #) and font.
#[derive(Serialize, Clone, Debug)]
pub struct Look { pub key: &'static str, pub name: &'static str, pub accent: &'static str, pub dark: &'static str, pub text: &'static str, pub muted: &'static str, pub band: &'static str, pub line: &'static str, pub series: [&'static str; 6], pub ok: &'static str, pub watch: &'static str, pub bad: &'static str, pub font: &'static str }

pub const LOOKS: [Look; 3] = [
    Look { key: "blue", name: "Datum blue", // i18n
        accent: "0B5CAD", dark: "0A2540", text: "1F2933", muted: "6B7785", band: "EAF2FB", line: "C9D6E3", series: ["0B5CAD", "E08A1E", "2E8B57", "8E44AD", "C0392B", "5D6D7E"], ok: "2E8B57", watch: "E08A1E", bad: "C0392B", font: "Segoe UI" },
    Look { key: "mono", name: "Black and white", // i18n
        accent: "000000", dark: "000000", text: "000000", muted: "555555", band: "F0F0F0", line: "BBBBBB", series: ["000000", "777777", "444444", "AAAAAA", "222222", "999999"], ok: "000000", watch: "666666", bad: "000000", font: "Arial" },
    Look { key: "grey", name: "Neutral grey", // i18n
        accent: "4A5561", dark: "2B3138", text: "2B3138", muted: "7A8590", band: "EEF0F2", line: "CDD2D7", series: ["4A5561", "C48A3A", "6E8B74", "8A6F9E", "A65A5A", "9AA5B0"], ok: "5E8C6A", watch: "C48A3A", bad: "A65A5A", font: "Segoe UI" },
];

pub fn look(key: &str) -> &'static Look { LOOKS.iter().find(|l| l.key == key).unwrap_or(&LOOKS[0]) }

/// The look a company template's theme gives: its accents as the series, its dark colours for text
/// and titles, its body font; status colours stay the built-in ones. Kept once per theme (a few
/// strings each), so the writers can use it like the built-in looks.
pub(crate) fn own_look(t: Option<&crate::io::ooxml::Theme>) -> &'static Look {
    use std::sync::Mutex;
    static OWN: Mutex<Vec<(String, &'static Look)>> = Mutex::new(Vec::new());
    let Some(t) = t else { return &LOOKS[0] };
    let b = &LOOKS[0];
    let c = |k: &str, d: &str| t.colour(k).unwrap_or(d).to_string();
    let mix = |a: &str, k: f64| {
        let v = |i: usize| u8::from_str_radix(a.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f64;
        format!("{:02X}{:02X}{:02X}", (v(0) + (255.0 - v(0)) * k) as u8, (v(2) + (255.0 - v(2)) * k) as u8, (v(4) + (255.0 - v(4)) * k) as u8)
    };
    let (accent, text) = (c("accent1", b.accent), c("dk1", b.text));
    let dark = c("dk2", &text);
    let series: Vec<String> = (0..6).map(|i| c(&format!("accent{}", i + 1), b.series[i])).collect();
    let font = if t.minor.is_empty() || t.minor.starts_with('+') { b.font.to_string() } else { t.minor.clone() };
    let (muted, band, line) = (mix(&text, 0.45), mix(&accent, 0.9), mix(&text, 0.78));
    let key = format!("{accent}{dark}{text}{}{font}", series.concat());
    let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = own.iter().find(|x| x.0 == key) { return l.1 }
    let s = |v: String| -> &'static str { Box::leak(v.into_boxed_str()) };
    let l: &'static Look = Box::leak(Box::new(Look { key: "own", name: "Company template", accent: s(accent), dark: s(dark), text: s(text), muted: s(muted), band: s(band), line: s(line), // i18n
        series: [s(series[0].clone()), s(series[1].clone()), s(series[2].clone()), s(series[3].clone()), s(series[4].clone()), s(series[5].clone())], ok: b.ok, watch: b.watch, bad: b.bad, font: s(font) }));
    own.push((key, l));
    l
}

/// A built-in template: a content set with its look.
#[derive(Serialize, Clone, Debug)]
pub struct Template { pub key: &'static str, pub name: &'static str, pub about: &'static str, pub look: &'static str, pub items: Vec<Item> }

fn it(kind: &str) -> Item { Item { kind: kind.into(), ..Item::default() } }
fn with(kind: &str, f: impl FnOnce(&mut Item)) -> Item { let mut i = it(kind); f(&mut i); i }

/// A narrative box about `topic` (its key in the template), with what to write in it.
fn nb(topic: &str, hint: &str) -> Item { Item { kind: "narrative".into(), src: topic.into(), key: topic.into(), text: hint.into(), ..Item::default() } }

/// The eight built-in templates (generic content sets; the user changes anything after choosing one).
/// Narrative boxes sit where a report normally has words.
pub fn templates() -> Vec<Template> {
    let t = |key, name, about, look, items: Vec<Item>| Template { key, name, about, look, items };
    let summary = |h: &str| nb("summary", h);
    vec![
        t("monthly", "Monthly progress report", "The month's progress, milestones, changes and the critical path for the project team and the client", "blue", vec![ // i18n
            it("title"), it("figures"), summary("The month in a few sentences: progress against plan, the forecast finish, and what needs a decision."), // i18n
            with("scurve", |i| i.unit = "month".into()), it("phases"), it("ev"), nb("progress", "What was done this month, what slipped and why."), it("milestones"), it("protect"), // i18n
            with("gantt", |i| i.src = "Critical".into()), with("changes", |i| i.src = "period".into()), with("lookahead", |i| i.level = 4), nb("lookahead", "The main work of the coming weeks and what it depends on."), // i18n
            it("riskreg"), nb("risks", "The risks and issues that matter now, and what is being done about them."), nb("actions", "The actions for the next period, with who and when.")]), // i18n
        t("weekly", "Weekly progress report", "One week's result and the work of the next three weeks", "blue", vec![ // i18n
            it("title"), it("figures"), summary("The week in two or three sentences."), with("scurve", |i| i.unit = "week".into()), with("period", |i| i.unit = "week".into()), // i18n
            with("lookahead", |i| i.level = 3), nb("lookahead", "What the next three weeks need: access, materials, people, decisions."), it("milestones"), with("changes", |i| i.src = "period".into())]), // i18n
        t("executive", "Executive summary", "A few slides for management: the figures, the curve, milestones and the finish confidence", "grey", vec![ // i18n
            it("title"), with("figures", |i| i.pair = true), summary("Where the project stands, the finish and its confidence, and the decisions management is asked for."), // i18n
            with("scurve", |i| i.unit = "month".into()), it("milestones"), it("mstrend"), it("riskp"), nb("actions", "The decisions and support needed from management.")]), // i18n
        t("milestones", "Client milestone report", "Milestones against the baseline and the contract, their trend and the protected dates", "blue", vec![ // i18n
            it("title"), it("figures"), it("milestones"), nb("progress", "Milestones reached, those at risk and why, and what is done to recover."), it("mstrend"), it("protect"), with("gantt", |i| i.src = "Milestones".into())]), // i18n
        t("lookahead", "Look-ahead pack", "The next weeks' work as bars and as a list, for site meetings", "mono", vec![ // i18n
            it("title"), with("gantt", |i| i.src = "3-Week Look-ahead".into()), with("lookahead", |i| { i.level = 3; i.show = "table".into() }), nb("lookahead", "Points for the meeting: constraints to clear, interfaces, safety."), it("milestones")]), // i18n
        t("risk", "Risk review", "The finish confidence, the tasks that drive it and the risk register", "grey", vec![ // i18n
            it("title"), it("figures"), it("riskp"), it("tornado"), it("riskreg"), nb("risks", "What changed in the risk picture, the top risks and their responses."), it("protect")]), // i18n
        t("revision", "Revision report", "What changed in this revision, the revisions accepted, and the critical path now", "blue", vec![ // i18n
            it("title"), nb("changes", "What this revision changes and why, and its effect on the finish."), with("changes", |i| i.src = "baseline".into()), it("revisions"), with("gantt", |i| i.src = "Critical".into()), it("mstrend")]), // i18n
        t("procurement", "Procurement status", "Orders and vendor documents against the dates the plan needs them", "grey", vec![ // i18n
            it("title"), it("figures"), it("procurement"), it("documents"), nb("progress", "Orders and documents at risk of holding up the work, and the actions with vendors."), it("milestones")]), // i18n
    ]
}

/// A new pack from a template (or empty), named `name`.
pub fn from_template(key: &str, name: &str) -> Pack {
    let t = templates().into_iter().find(|t| t.key == key);
    Pack { name: name.into(), template: t.as_ref().map_or(String::new(), |t| t.key.into()), look: t.as_ref().map_or("blue", |t| t.look).into(), out: vec!["pptx".into()], items: t.map_or_else(|| vec![it("title")], |t| t.items), ..Pack::default() }
}

/// What the window needs to build packs: the catalogue, the looks, the templates and the narrative topics.
#[derive(Serialize)]
pub struct Catalogue { pub kinds: Vec<Kind>, pub looks: Vec<Look>, pub templates: Vec<Template>, pub topics: Vec<(&'static str, &'static str)>, pub fields: Vec<(&'static str, &'static str)> }
pub fn catalogue() -> Catalogue { Catalogue { kinds: CATALOGUE.to_vec(), looks: LOOKS.to_vec(), templates: templates(), topics: TOPICS.to_vec(), fields: ph::FIELDS.to_vec() } }

// ---------- saving ----------

fn same(a: &str, b: &str) -> bool { a.trim().eq_ignore_ascii_case(b.trim()) }

fn check(k: &Pack) -> Result<(), String> {
    let n = k.name.trim();
    if n.is_empty() || n.chars().count() > 80 { return Err("A report pack's name has 1 to 80 characters.".into()) }
    if k.items.len() > MAX_ITEMS { return Err(format!("A report pack holds at most {MAX_ITEMS} items.")) }
    if let Some(x) = k.items.iter().find(|i| !CATALOGUE.iter().any(|c| c.key == i.kind)) { return Err(format!("“{}” is not something a report pack can hold.", x.kind)) }
    if k.narr.len() > 2000 || k.narr.iter().any(|n| n.text.chars().count() > narr::MAX_NARR) || k.items.iter().any(|i| i.key.chars().count() > 40) { return Err("That report pack is too large to keep.".into()) }
    if k.items.iter().any(|i| i.text.chars().count() > MAX_TEXT || i.title.chars().count() > 200 || i.src.chars().count() > 200 || i.base > 10) || k.title.chars().count() > 200 || k.logos.len() > 8 {
        return Err("That report pack is too large to keep.".into())
    }
    if k.styles.len() > 2 || k.styles.iter().any(|s| !matches!(s.kind.as_str(), "pptx" | "docx") || s.data.len() > MAX_STYLE || s.file.chars().count() > 200) { return Err("A report pack takes one presentation and one document as its style, each under 12 MB.".into()) }
    Ok(())
}

/// Saves a pack (replacing one of the same name), renames or changes `old`, or removes `old` (pack None).
pub fn put(p: &mut Project, old: Option<String>, pack: Option<Pack>) -> Result<(), String> {
    let at = old.as_deref().and_then(|o| p.packs.iter().position(|x| same(&x.name, o)));
    let Some(mut k) = pack else {
        let Some(i) = at else { return Err("That report pack no longer exists.".into()) };
        p.packs.remove(i);
        return Ok(());
    };
    check(&k)?;
    k.name = k.name.trim().into();
    k.out = ["pptx", "docx"].iter().filter(|f| k.out.iter().any(|o| o == *f)).map(|f| f.to_string()).collect();
    if k.out.is_empty() { k.out.push("pptx".into()) }
    if !LOOKS.iter().any(|l| l.key == k.look) { k.look = "blue".into() }
    if !matches!(k.charts.as_str(), "pack" | "company") { k.charts.clear() }
    narr::keys(&mut k);
    let clash = p.packs.iter().position(|x| same(&x.name, &k.name));
    // The narrative text stays as the plan has it (a pack saved from the window never overwrites it), less the boxes taken out.
    // So do the style files' bytes (the window holds only their names).
    if let Some(old) = at.or(clash).map(|i| &p.packs[i]) { k.narr = old.narr.clone(); style::with_data(&mut k.styles, &old.styles) } else { k.styles.retain(|s| !s.data.is_empty()) }
    let mut seen = vec![];
    k.styles.retain(|s| if seen.contains(&s.kind) { false } else { seen.push(s.kind.clone()); true });
    k.narr.retain(|n| k.items.iter().any(|i| i.kind == "narrative" && i.key == n.key));
    match (at, clash) {
        (Some(i), Some(j)) if i != j => return Err(format!("A report pack is already called {}.", k.name)),
        (Some(i), _) => p.packs[i] = k,
        (None, Some(j)) => p.packs[j] = k,
        (None, None) => {
            if p.packs.len() >= MAX_PACKS { return Err(format!("A plan keeps at most {MAX_PACKS} report packs.")) }
            p.packs.push(k)
        }
    }
    Ok(())
}

// ---------- the deck ----------

/// A pack built: what each slide shows. Writers lay it out on paper or slides.
#[derive(Serialize, Debug, Default, Clone)]
pub struct Deck {
    pub title: String,
    pub subtitle: String,
    pub project: String,
    pub code: String,
    pub client: String,
    pub company: String,
    /// The status date (or the day progress is measured at), as the plan writes dates.
    pub status: String,
    pub look: String,
    /// Logos (data URLs) for the title page; the first also goes in the corner of each slide.
    pub logos: Vec<String>,
    pub slides: Vec<Slide>,
    /// Items left out and why (a module not switched on, a source that no longer exists).
    pub notes: Vec<String>,
    /// The narrative boxes: each one's period and state, for the window's editor.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub boxes: Vec<narr::NarrBox>,
    /// The window's words for the labels writers add themselves ("Contents", "Status date", "Page").
    #[serde(skip)]
    pub words: HashMap<String, String>,
    /// The company style files that can be read (kind, bytes), for the writers.
    #[serde(skip)]
    pub styles: Vec<(String, Vec<u8>)>,
    /// What each company style gives ("Using your template …: master, 2 layouts, fonts, colours; …").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<style::Uses>,
    /// The company look (the presentation's theme, else the document's) for the preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<&'static Look>,
    /// The {placeholder} values (field, value) for the template's own text, and the placeholders nothing fills.
    #[serde(skip)]
    pub vals: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
    /// Items whose placeholder stands alone in a paragraph of the company template's own text
    /// ({S-Curve} on the title page or a layout's text box): the item's blocks, put there by the writers.
    #[serde(skip)]
    pub placed: Vec<(String, Vec<Block>)>,
    /// Charts in the company template's look (its theme colours in order, fonts and chart style), not the pack's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub chart_own: bool,
}

#[derive(Serialize, Debug, Default, Clone)]
pub struct Slide {
    /// The item it comes from (index into the pack), and its kind ("title" and "heading" are drawn as such).
    pub item: usize,
    pub kind: String,
    pub title: String,
    /// A line under the title: "2 of 3", a period, a source.
    pub sub: String,
    pub blocks: Vec<Block>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(tag = "t")]
pub enum Block {
    Figures { items: Vec<Figure> },
    Table(Table),
    Chart(Chart),
    Picture(Pic),
    Text { paras: Vec<String> },
}

/// A key figure: its label, value, a note under it and a status ("ok", "watch", "behind" or "").
#[derive(Serialize, Debug, Default, Clone)]
pub struct Figure { pub label: String, pub value: String, pub note: String, pub st: String }

/// A table: headings, rows of text, relative column widths, right-aligned columns and a mark per
/// row ("crit", "late", "ok", "watch", "behind", "sum" or "").
#[derive(Serialize, Debug, Default, Clone)]
pub struct Table { pub head: Vec<String>, pub rows: Vec<Vec<String>>, pub w: Vec<u8>, pub num: Vec<bool>, pub marks: Vec<String>, pub more: usize }

/// A chart: "line", "bar" (columns), "stacked", "hbar" or "combo" (columns with lines over them).
/// Values are numbers in `fmt` (a workbook number format); dates are day serials (1900 system).
/// A time-based chart marks the category that holds the status date (`mark`); `status` is the label
/// of the status-date line drawn there ("Status date 30-11-2026"; empty: no line).
#[derive(Serialize, Debug, Default, Clone)]
pub struct Chart { pub kind: String, pub cats: Vec<String>, pub series: Vec<Series>, pub fmt: String, pub title: String, pub mark: Option<usize>,
    #[serde(skip_serializing_if = "String::is_empty")] pub status: String }

/// A series: name, values, and its role for colour ("plan", "actual", "forecast", "earned", "cost", or "" for the look's next colour); `line` draws it as a line in a combo.
#[derive(Serialize, Debug, Default, Clone)]
pub struct Series { pub name: String, pub vals: Vec<Option<f64>>, pub role: String, pub line: bool }

/// A vector picture (Gantt, WBS Map, network): its SVG and size; the scene draws the fallback picture.
#[derive(Serialize, Debug, Default, Clone)]
pub struct Pic { pub svg: String, pub w: f64, pub h: f64, #[serde(skip)] pub scene: Scene }

impl Pic { fn of(s: Scene) -> Block { Block::Picture(Pic { svg: s.svg(), w: s.w, h: s.h, scene: s }) } }

impl Deck {
    /// Puts the window's words (its language) in place of the engine's for titles, headings,
    /// labels and series names; the plan's own text (task names, values) is left as it is.
    pub fn translate(&mut self, words: &HashMap<String, String>) {
        let tr = |s: &mut String| if let Some(v) = words.get(s.as_str()) { *s = v.clone() };
        for sl in &mut self.slides {
            tr(&mut sl.title);
            for b in &mut sl.blocks {
                match b {
                    Block::Figures { items } => for f in items { tr(&mut f.label) },
                    Block::Table(t) => t.head.iter_mut().for_each(tr),
                    Block::Chart(ch) => {
                        tr(&mut ch.title);
                        ch.series.iter_mut().for_each(|s| tr(&mut s.name));
                        if let (Some(w), Some(rest)) = (words.get("Status date"), ch.status.strip_prefix("Status date")) { ch.status = format!("{w}{rest}") }
                    }
                    _ => {}
                }
            }
        }
        tr(&mut self.subtitle);
        self.words = words.clone();
    }

    /// A writer's own label in the window's language.
    pub fn word<'a>(&'a self, s: &'a str) -> &'a str { self.words.get(s).map_or(s, |v| v.as_str()) }

    /// The bytes of the company style of `kind` ("pptx", "docx"), when the pack has one that can be read.
    pub fn style(&self, kind: &str) -> Option<&[u8]> { self.styles.iter().find(|s| s.0 == kind).map(|s| s.1.as_slice()) }
}

// ---------- building ----------

fn dn(c: &Calc, d: NaiveDate) -> String { d.format(&c.fmt).to_string() }
fn dd(c: &Calc, day: i64) -> String { dn(c, date_of(day * DAY)) }
fn od(c: &Calc, d: Option<NaiveDate>) -> String { d.map_or(String::new(), |d| dn(c, d)) }
fn pc(v: f64) -> String { format!("{v:.1}%") }
fn money(c: &Calc, v: f64) -> String { crate::fields::money(v, &c.p.currency) }
/// A date as the day serial workbooks and charts read (days since 30 Dec 1899).
fn serial(day: i64) -> f64 { (day + 25569) as f64 }

fn table(head: &[&str], w: &[u8], num: &[bool], rows: Vec<Vec<String>>) -> Table {
    Table { head: head.iter().map(|s| s.to_string()).collect(), marks: vec![String::new(); rows.len()], rows, w: w.to_vec(), num: num.to_vec(), more: 0 }
}

fn chart(kind: &str, cats: Vec<String>, fmt: &str, series: Vec<Series>) -> Chart { Chart { kind: kind.into(), cats, series, fmt: fmt.into(), ..Chart::default() } }
fn ser(name: &str, role: &str, vals: Vec<Option<f64>>) -> Series { Series { name: name.into(), vals, role: role.into(), line: false } }

/// The reporting unit of an item: its own, else the plan's periods (monthly when the plan reports monthly).
fn unit(c: &Calc, i: &Item) -> &'static str {
    match i.unit.as_str() { "week" => "week", "month" => "month", _ => if crate::period::kind_of(c.p) == "month" { "month" } else { "week" } }
}

/// A filter by name: a built-in one, one the plan saved, or a layout's.
pub(crate) fn filter_named(p: &Project, name: &str) -> Option<crate::query::Filter> {
    crate::query::builtin_filters().into_iter().find(|f| same(&f.name, name))
        .or_else(|| p.ui.get("filters").and_then(|v| serde_json::from_value::<Vec<crate::query::Filter>>(v.clone()).ok()).and_then(|l| l.into_iter().find(|f| same(&f.name, name))))
        .or_else(|| crate::layouts::find(p, name).map(|l| l.filter))
}

/// Cuts a table into slides of `ROWS` rows (or keeps one, noting the rows left out).
fn pages(t: Table, one: bool) -> Vec<Table> {
    if t.rows.len() <= ROWS { return vec![t] }
    if one {
        let mut t = t;
        t.more = t.rows.len() - ROWS;
        t.rows.truncate(ROWS);
        t.marks.truncate(ROWS);
        return vec![t];
    }
    let n = t.rows.len().div_ceil(ROWS).min(MAX_SLIDES);
    (0..n).map(|k| {
        let (a, b) = (k * ROWS, ((k + 1) * ROWS).min(t.rows.len()));
        Table { rows: t.rows[a..b].to_vec(), marks: t.marks[a..b].to_vec(), more: if k + 1 == n { t.rows.len() - b } else { 0 }, ..t.clone() }
    }).collect()
}

/// Builds a pack into a deck.
pub fn build(c: &Calc, k: &Pack) -> Deck {
    let p = c.p;
    let mut d = Deck {
        title: k.name.clone(), subtitle: if k.title.is_empty() { k.name.clone() } else { k.title.clone() }, project: p.name.clone(), code: p.code.clone(), client: p.client.clone(), company: p.company.clone(),
        status: dn(c, c.progress_date()), look: look(&k.look).key.into(), ..Deck::default()
    };
    // The narrative text and the style files are the plan's own (the pack the window sends may hold an older copy, without the files' bytes).
    let mut k = k.clone();
    // A past period: its figures and ledger as stored, its status date.
    if let Some(sn) = k.period.and_then(|n| p.snapshots.get((n as usize).wrapping_sub(1))) {
        let n = k.period.unwrap_or(1);
        for it in k.items.iter_mut().filter(|x| matches!(x.kind.as_str(), "figures" | "ledger") && x.src.is_empty()) { it.src = format!("#{n}") }
        if let Some(day) = sn.date { d.status = dn(c, day) }
        d.notes.push(format!("Reported for closed period {n} ({}): its key figures and change ledger are those stored at the close; other items show the plan as it is now.", if sn.label.is_empty() { d.status.clone() } else { sn.label.clone() })); // i18n
    } else if k.period.is_some() { d.notes.push("The pack's closed period no longer exists: the plan is reported as it is now.".into()) } // i18n
    if let Some(saved) = p.packs.iter().find(|x| same(&x.name, &k.name)) { k.narr = saved.narr.clone(); style::with_data(&mut k.styles, &saved.styles) }
    let k = &k;
    let tpl = style::load(k, &mut d);
    d.chart_own = !d.styles.is_empty() && k.charts != "pack";
    // A company style carries the company's own logo: then only the client's, unless the pack names its pictures.
    let own = !d.styles.is_empty();
    d.logos = if k.logos.is_empty() {
        std::iter::once(p.logo.clone()).filter(|_| !own).chain(p.pictures.iter().filter(|x| x.role == "Client" || x.role == "Our company" && !own).map(|x| x.data.clone())).filter(|s| s.starts_with("data:image/")).take(3).collect()
    } else { k.logos.iter().filter_map(|id| p.pictures.iter().find(|x| x.id == *id)).map(|x| x.data.clone()).collect() };
    let mut i = 0;
    let mut risk: Risk = None;
    let slides_of = |i: usize, d: &mut Deck, risk: &mut Risk| if k.items[i].kind == "narrative" { narr::slides(c, k, i, &mut d.notes, &mut d.boxes) } else { item(c, &k.look, &k.items[i], i, &mut d.notes, risk) };
    while i < k.items.len() {
        let mut slides = slides_of(i, &mut d, &mut risk);
        // Two per slide: this item's (last) slide takes the next item's first slide's blocks.
        if k.items[i].pair && i + 1 < k.items.len() && slides.last().is_some_and(|s| s.blocks.len() == 1) {
            let mut next = slides_of(i + 1, &mut d, &mut risk);
            if next.first().is_some_and(|s| s.blocks.len() == 1 && !matches!(s.kind.as_str(), "title" | "heading")) {
                let n0 = next.remove(0);
                let last = slides.last_mut().unwrap();
                last.title = format!("{} · {}", last.title, n0.title);
                last.blocks.extend(n0.blocks);
            }
            slides.extend(next);
            i += 1;
        }
        d.slides.extend(slides);
        i += 1;
    }
    ph::fill(c, k, &mut d, tpl, &mut risk);
    d
}

/// The slides of item `n` of the pack.
pub(crate) type Risk = Option<Option<crate::risk::SimResult>>;

/// The slides of one item (item `n` of the pack), drawn in look `lk`; its time-based charts get the
/// status-date line unless the item turns it off.
pub(crate) fn item(c: &Calc, lk: &str, it: &Item, n: usize, notes: &mut Vec<String>, risk: &mut Risk) -> Vec<Slide> {
    let mut v = item_of(c, lk, it, n, notes, risk);
    if !it.no_status {
        let label = format!("Status date {}", dn(c, c.progress_date())); // i18n
        for b in v.iter_mut().flat_map(|s| s.blocks.iter_mut()) {
            if let Block::Chart(ch) = b { if ch.mark.is_some() && matches!(ch.kind.as_str(), "line" | "combo") { ch.status = label.clone() } }
        }
    }
    v
}

/// The day number (days since 1970) of the status date, as the charts' buckets count.
fn status_day(c: &Calc) -> i64 { crate::cal::at(c.progress_date()) / DAY }

fn item_of(c: &Calc, lk: &str, it: &Item, n: usize, notes: &mut Vec<String>, risk: &mut Risk) -> Vec<Slide> {
    let Some(kind) = CATALOGUE.iter().find(|x| x.key == it.kind) else { return vec![] };
    let title = if it.title.trim().is_empty() { kind.name.to_string() } else { it.title.trim().to_string() };
    if !kind.module.is_empty() && !c.p.modules.iter().any(|m| m == kind.module) {
        notes.push(format!("{}: left out, its module is not switched on in this plan.", kind.name)); // i18n
        return vec![];
    }
    let one = |blocks: Vec<Block>| vec![Slide { item: n, kind: it.kind.clone(), title: title.clone(), sub: String::new(), blocks }];
    let tables = |t: Table, sub: &str| {
        let ps = pages(t, it.one);
        let m = ps.len();
        ps.into_iter().enumerate().map(|(j, t)| Slide { item: n, kind: it.kind.clone(), title: title.clone(), sub: if m > 1 { format!("{sub}{}{} / {m}", if sub.is_empty() { "" } else { " · " }, j + 1) } else { sub.to_string() }, blocks: vec![Block::Table(t)] }).collect::<Vec<_>>()
    };
    let as_table = it.show == "table";
    match it.kind.as_str() {
        "title" => one(vec![]),
        "heading" => vec![Slide { item: n, kind: "heading".into(), title: if it.title.trim().is_empty() && !it.text.trim().is_empty() { it.text.trim().into() } else { title.clone() }, sub: if it.title.trim().is_empty() { String::new() } else { it.text.trim().into() }, blocks: vec![] }],
        "text" => one(vec![Block::Text { paras: it.text.lines().map(|l| l.trim_end().to_string()).collect() }]),
        "figures" => one(figures(c, it)),
        "ledger" => ledger(c, it, &title, n),
        "optimise" => {
            let Ok(o) = crate::optimise::optimise(c.p, &[], &c.p.optimise.clone().unwrap_or_default()) else { return vec![] };
            if o.nothing { return one(vec![Block::Text { paras: vec!["Nobody is over capacity: nothing to resolve.".into()] }]) } // i18n
            let names = [("finish", "Shortest finish"), ("peak", "Lowest peak"), ("balanced", "Best balance"), ("levelling", "Today's levelling")]; // i18n
            let mut t = table(&["Option", "Finish", "Days later", "Peak", "Delay (days)", "Tasks moved"], &[24, 16, 14, 12, 18, 16], &[false, false, true, true, true, true], // i18n
                o.options.iter().map(|x| vec![names.iter().find(|n| n.0 == x.key).map_or(x.key.clone(), |n| n.1.to_string()), dd(c, (x.finish - 1).max(0) / DAY), format!("{:+.1}", x.days), format!("{:.1}", x.peak), format!("{:.1}", x.delay_days), x.moved.to_string()]).collect());
            t.marks = (0..o.options.len()).map(|k| if k == o.pick { "sum" } else { "" }.to_string()).collect();
            let mut v = tables(t, "");
            let chain: Vec<&crate::optimise::Hold> = o.holds.iter().filter(|h| h.by != "start").collect();
            if !chain.is_empty() {
                let t = table(&["Task", "Start", "Finish", "Waits for", "Busy on"], &[30, 14, 14, 20, 22], &[false; 5], // i18n
                    chain.iter().map(|h| vec![h.name.clone(), dd(c, h.start / DAY), dd(c, (h.finish - 1).max(h.start) / DAY), if h.by == "resource" { h.resource.clone() } else { "Its predecessor".into() }, h.after.clone()]).collect()); // i18n
                let more = o.more.iter().map(|m| format!("{} +1: {:.1} days sooner", m.name, m.days)).collect::<Vec<_>>().join(" · "); // i18n
                v.extend(tables(t, &if more.is_empty() { "What holds the finish".to_string() } else { format!("What holds the finish · {more}") })); // i18n
            }
            v
        }
        "lob" => {
            if c.p.locations.list.is_empty() { return one(vec![Block::Text { paras: vec!["The plan has no locations: nothing to draw.".into()] }]) } // i18n
            let o = crate::lob::Opts { level: if it.level > 0 { it.level } else { c.p.locations.opts.level }, ..c.p.locations.opts.clone() };
            let l = crate::lob::lob(c, &o);
            let mut v = one(vec![Pic::of(packsvg::lob(&l, lk))]);
            let names = [("converge", "Catches up"), ("cross", "Passes"), ("buffer", "Small buffer"), ("shared", "Shared location"), ("gap", "Crew leaves")]; // i18n
            let t = table(&["Warning", "Location", "Date", "What"], &[16, 22, 12, 50], &[false; 4], // i18n
                l.warnings.iter().map(|w| vec![names.iter().find(|n| n.0 == w.kind).map_or(w.kind.clone(), |n| n.1.to_string()), l.rows[w.row].name.clone(), dd(c, w.at / DAY), w.text.clone()]).collect());
            if l.warnings.is_empty() { v[0].blocks.push(Block::Text { paras: vec!["No warnings: no trade catches up with another, buffers and locations are as set.".into()] }) } else { v.extend(tables(t, "Warnings")) } // i18n
            v
        }
        "link4d" => {
            if c.p.model4d.model.is_none() { return one(vec![Block::Text { paras: vec!["The plan is not linked to a plant model (Schedule › 4D Link): nothing to count.".into()] }]) } // i18n
            let day = c.p.status.unwrap_or(c.today);
            let rows = crate::link4d::by_area(c, day);
            let total = rows.iter().fold([0usize; 5], |mut a, r| { for k in 0..5 { a[k] += r.1[k] } a });
            let n = |x: usize| x.to_string();
            let mut body: Vec<Vec<String>> = rows.iter().map(|(a, k)| vec![a.clone(), n(k[0]), n(k[1]), n(k[2]), n(k[3]), n(k[4])]).collect();
            body.push(vec!["Total".into(), n(total[0]), n(total[1]), n(total[2]), n(total[3]), n(total[4])]); // i18n
            let t = table(&["Area", "Not started", "In progress", "Complete", "Temporary", "Removed"], &[30, 14, 14, 14, 14, 14], &[false, true, true, true, true, true], body); // i18n
            let mut v = tables(t, &format!("Objects on {}", dd(c, crate::cal::at(day) / DAY))); // i18n
            let r = crate::link4d::resolve(c.p);
            let ck = table(&["Check", "Found", "What"], &[28, 10, 62], &[false, true, false], crate::link4d::checks(c, &r).iter().map(|k| vec![k.name.clone(), n(k.count), k.text.clone()]).collect()); // i18n
            v.extend(tables(ck, "4D checks")); // i18n
            v
        }
        "scurve" => one(vec![scurve(c, it, as_table)]),
        "phases" => one(vec![phases(c, it, as_table)]),
        "ev" => one(vec![ev(c, it, as_table)]),
        "perf" => one(vec![perf(c, as_table)]),
        "period" => period(c, it, &title, n),
        "milestones" => tables(milestones(c, it.base), ""),
        "protect" => {
            let w = crate::protect::warnings(c);
            if w.is_empty() { return one(vec![Block::Text { paras: vec!["No forecast passes a protected date.".into()] }]) } // i18n
            let rows = w.iter().map(|x| vec![x.name.clone(), dn(c, x.date), dn(c, x.forecast), format!("+{}", x.days), x.by.clone()]).collect();
            let mut t = table(&["Task", "Protected date", "Forecast", "Days over", "Driven by"], &[30, 14, 14, 10, 30], &[false, false, false, true, false], rows); // i18n
            t.marks = vec!["behind".into(); t.rows.len()];
            tables(t, "")
        }
        "mstrend" => one(vec![mstrend(c, as_table)]),
        "gantt" => gantt(c, it, &title, n, lk, notes),
        "lookahead" => {
            let l = crate::progress::lookahead(c, if it.level == 0 { 3 } else { it.level.min(12) as u32 });
            let sub = format!("{} – {}", dd(c, l.from), dd(c, l.to));
            if !as_table {
                let uids: Vec<u32> = l.rows.iter().map(|r| r.uid).collect();
                let scene = packsvg::gantt(c, &gantt_rows(c, &uids), Some(l.from), Some(l.to + 1), 0, lk);
                return vec![Slide { item: n, kind: it.kind.clone(), title: title.clone(), sub, blocks: vec![if uids.is_empty() { Block::Text { paras: vec!["No work in these weeks.".into()] } } else { Pic::of(scene) }] }]; // i18n
            }
            let mut t = table(&["ID", "Task", "Start", "Finish", "%", "Resources"], &[10, 34, 12, 12, 7, 25], &[false, false, false, false, true, false], // i18n
                l.rows.iter().map(|r| vec![r.code.clone(), r.name.clone(), dd(c, r.es / DAY), dd(c, (r.ef - 1).max(r.es) / DAY), format!("{}%", r.pct), r.res.clone()]).collect());
            t.marks = l.rows.iter().map(|r| if r.overdue > 0 { "late" } else if r.crit { "crit" } else { "" }.to_string()).collect();
            tables(t, &sub)
        }
        "wbsmap" => {
            let o = crate::wbsmap::MapOpts { depth: Some(if it.level == 0 { 2 } else { it.level.min(6) }), ..Default::default() };
            one(vec![Pic::of(packsvg::wbs(&crate::wbsmap::map(c, &o), lk))])
        }
        "network" => {
            let ps = network(c, it, lk);
            let m = ps.len();
            ps.into_iter().enumerate().map(|(j, b)| Slide { item: n, kind: it.kind.clone(), title: title.clone(), sub: if m > 1 { format!("{} / {m}", j + 1) } else { String::new() }, blocks: vec![b] }).collect()
        }
        "changes" => {
            let snap = c.p.snapshots.iter().filter(|s| s.date.is_some()).max_by_key(|s| s.date);
            let (was, sub) = match (it.src.as_str(), snap) {
                ("baseline", _) | (_, None) => (crate::record::Was::Baseline(it.base), format!("Against baseline {}", it.base)), // i18n
                (_, Some(s)) => (crate::record::Was::Period(s), format!("Since {}", if s.label.is_empty() { od(c, s.date) } else { s.label.clone() })), // i18n
            };
            let r = crate::record::record(was, c);
            if r.items.is_empty() { return vec![Slide { item: n, kind: it.kind.clone(), title, sub, blocks: vec![Block::Text { paras: vec!["Nothing changed.".into()] }] }] } // i18n
            let mut t = table(&["Change", "ID", "Task", "Was", "Now", "Days"], &[14, 9, 29, 17, 17, 7], &[false, false, false, false, false, true], // i18n
                r.items.iter().map(|e| vec![e.kind.clone(), e.id.clone(), e.name.clone(), e.was.clone(), e.now.clone(), if e.days == 0 { String::new() } else { format!("{:+}", e.days) }]).collect());
            t.marks = r.items.iter().map(|e| if e.crit { "crit" } else { "" }.to_string()).collect();
            let mut s = tables(t, &sub);
            if let Some(f) = s.first_mut() { f.sub = format!("{} · {}: {} → {} ({})", f.sub, "Finish", r.finish[0], r.finish[1], r.finish_var) } // i18n
            s
        }
        "revisions" => {
            let log = &c.p.revisions.log;
            if log.is_empty() { return one(vec![Block::Text { paras: vec!["No revision has been brought in yet.".into()] }]) } // i18n
            let mut rows = vec![];
            for a in log.iter().rev() {
                rows.push(vec![od(c, a.date), a.source.clone(), format!("{} taken, {} left", a.taken, a.left), String::new()]);
                rows.extend(a.items.iter().take(20).map(|x| vec![String::new(), x.task.clone(), x.kind.clone(), format!("{} → {}{}", x.was, x.now, if x.took { "" } else { " (left)" })])); // i18n
            }
            let mut t = table(&["Date", "Source / task", "Change", "Was → now"], &[14, 36, 20, 30], &[false; 4], rows); // i18n
            t.marks = t.rows.iter().map(|r| if r[0].is_empty() { "" } else { "sum" }.to_string()).collect();
            tables(t, "")
        }
        "cost" => tables(cost(c, it.level.max(1)), ""),
        "cashflow" => one(vec![cashflow(c, it, as_table)]),
        "manhours" => one(vec![manhours(c, it, as_table)]),
        "workload" => {
            let w = crate::workload::workload(c, unit(c, it));
            let mut rows: Vec<(f64, Vec<String>)> = w.trades.iter().flat_map(|t| t.people.iter().map(move |x| (x.peak, vec![x.name.clone(), t.name.clone(), format!("{:.0}%", x.peak), x.over.iter().filter(|o| **o).count().to_string(), format!("{:.0}", x.booked.iter().sum::<f64>())]))).collect();
            rows.sort_by(|a, b| b.0.total_cmp(&a.0));
            if rows.is_empty() { return one(vec![Block::Text { paras: vec!["The plan has no work resources.".into()] }]) } // i18n
            let mut t = table(&["Person", "Trade", "Peak load", "Periods over", "Hours booked"], &[30, 24, 14, 14, 18], &[false, false, true, true, true], rows.iter().map(|r| r.1.clone()).collect()); // i18n
            t.marks = rows.iter().map(|r| if r.0 > 100.0 { "behind" } else { "" }.to_string()).collect();
            tables(t, &format!("{} people over capacity", w.over_people)) // i18n
        }
        "hours" => {
            // The last eight weeks to the status date (or the range chosen, at most twelve weeks).
            let to = it.to.unwrap_or_else(|| c.as_of());
            let from = it.from.unwrap_or(to - chrono::Duration::days(49)).max(to - chrono::Duration::days(83));
            let h = crate::timesheet::by_week(c.p, from, to);
            if h.people.is_empty() { return one(vec![Block::Text { paras: vec!["No hours booked in these weeks.".into()] }]) } // i18n
            let n = h.weeks.len();
            let wk: Vec<String> = h.weeks.iter().map(|d| dd(c, crate::cal::at(*d) / DAY)).collect();
            let mut head: Vec<&str> = vec!["Person"]; // i18n
            head.extend(wk.iter().map(String::as_str));
            head.push("Total"); // i18n
            let cw = (70 / (n + 1)).max(4) as u8;
            let mut w = vec![100u8.saturating_sub(cw * (n as u8 + 1))];
            w.extend(std::iter::repeat_n(cw, n + 1));
            let num: Vec<bool> = (0..n + 2).map(|j| j > 0).collect();
            let f = |x: f64| if x == 0.0 { String::new() } else { format!("{x:.1}") };
            let mut rows: Vec<Vec<String>> = h.people.iter().map(|(name, v, t)| std::iter::once(name.clone()).chain(v.iter().map(|x| f(*x))).chain([f(*t)]).collect()).collect();
            rows.push(std::iter::once("Total".to_string()).chain(h.total.iter().map(|x| f(*x))).chain([f(h.total.iter().sum())]).collect()); // i18n
            let mut t = table(&head, &w, &num, rows);
            if let Some(m) = t.marks.last_mut() { *m = "sum".into() }
            tables(t, &format!("{} – {}", dd(c, crate::cal::at(from) / DAY), dd(c, crate::cal::at(to) / DAY)))
        }
        "budget" => {
            let o = crate::budget::view(c);
            if o.accounts == 0 && o.authorised == 0.0 { return one(vec![Block::Text { paras: vec!["The plan has no budget yet (Report › Budget).".into()] }]) } // i18n
            let lv = if it.level == 0 { 2 } else { it.level.min(9) };
            let m = |v: f64| money(c, v);
            let rs: Vec<&crate::budget::Row> = o.rows.iter().filter(|r| r.level < lv || r.gone).chain([&o.unallocated, &o.contingency, &o.reserve, &o.total]).filter(|r| !std::ptr::eq(*r, &o.unallocated) || r.eac != 0.0 || r.committed != 0.0).collect();
            let mut t = table(&["Account", "Current budget", "Baseline", "Forecast (EAC)", "Actual", "Committed", "Budget − EAC"], &[31, 12, 11, 12, 11, 11, 12], &[false, true, true, true, true, true, true], // i18n
                rs.iter().map(|r| vec![format!("{}{}", "  ".repeat(r.level as usize), if r.id.is_empty() { r.name.clone() } else { format!("{} {}", r.id, r.name) }), m(r.current), m(r.bac), m(r.eac), m(r.ac), m(r.committed), m(r.var)]).collect());
            t.marks = rs.iter().map(|r| if std::ptr::eq(*r, &o.total) { "sum" } else if r.key == "bad" { "behind" } else if r.key == "warn" { "watch" } else { "" }.to_string()).collect();
            tables(t, &format!("{} authorised · {} in contingency · {} in reserve", m(o.authorised), m(o.contingency.current), m(o.reserve.current))) // i18n
        }
        "budgetchanges" => {
            let o = crate::budget::view(c);
            if o.changes.is_empty() { return one(vec![Block::Text { paras: vec!["No budget changes yet.".into()] }]) } // i18n
            let mut t = table(&["Change", "Date", "Title", "From", "To", "Amount", "Status"], &[10, 11, 27, 17, 17, 10, 8], &[false, false, false, false, false, true, false], // i18n
                o.changes.iter().rev().map(|x| vec![x.c.number.clone(), od(c, x.c.date), x.c.title.clone(), x.from_name.clone(), x.to_name.clone(), money(c, x.c.amount), x.c.status.clone()]).collect());
            t.marks = o.changes.iter().rev().map(|x| if x.c.status == "Submitted" { "watch" } else { "" }.to_string()).collect();
            tables(t, &format!("{} approved, {} waiting for a decision", o.counts[2], o.counts[1])) // i18n
        }
        "funding" => {
            let f = crate::budget::funding_view(c, unit(c, it));
            if f.sources.is_empty() { return one(vec![Block::Text { paras: vec!["The plan has no funding sources yet (Report › Budget › Funding).".into()] }]) } // i18n
            let cats: Vec<String> = f.ends.iter().map(|&b| dd(c, b)).collect();
            let sub = match f.first_short { Some(d) => format!("Short in {} periods from {} (at most {})", f.periods_short, dd(c, d), money(c, f.max_gap)), None => "Funds cover the forecast spend in every period".into() }; // i18n
            if as_table {
                let mut t = table(&["Period", "Funds available", "Planned spend", "Forecast spend", "Short by"], &[20, 20, 20, 20, 20], &[false, true, true, true, true], // i18n
                    (0..cats.len()).map(|j| vec![cats[j].clone(), money(c, f.funds[j]), money(c, f.planned[j]), money(c, f.forecast[j]), if f.short[j] { money(c, f.gap[j]) } else { String::new() }]).collect());
                t.marks = f.short.iter().map(|s| if *s { "behind" } else { "" }.to_string()).collect();
                return tables(t, &sub);
            }
            let r = |v: &[f64]| v.iter().map(|x| Some(x.round())).collect::<Vec<_>>();
            let mut ch = chart("line", cats, "#,##0", vec![ser("Funds available", "", r(&f.funds)), ser("Planned spend", "plan", r(&f.planned)), ser("Forecast spend", "forecast", r(&f.forecast))]); // i18n
            ch.mark = f.buckets.iter().position(|&b| b >= f.status_day);
            vec![Slide { item: n, kind: it.kind.clone(), title: title.clone(), sub, blocks: vec![Block::Chart(ch)] }]
        }
        "riskp" | "tornado" => {
            let sim = risk.get_or_insert_with(|| crate::risk::simulate(c.p, &crate::risk::SimOpts { iterations: 500, ..Default::default() }).ok());
            let Some(r) = sim.as_ref() else { return one(vec![Block::Text { paras: vec!["The schedule risk analysis could not run on this plan.".into()] }]) }; // i18n
            one(if it.kind == "riskp" { riskp(c, r) } else { vec![tornado(r)] })
        }
        "riskreg" => {
            let mut rs: Vec<&crate::model::Risk> = c.p.risks.iter().filter(|r| r.status != "Closed").collect();
            if rs.is_empty() { return one(vec![Block::Text { paras: vec!["No open risks.".into()] }]) } // i18n
            rs.sort_by_key(|r| std::cmp::Reverse(r.prob as u32 * r.impact as u32));
            let mut t = table(&["Risk", "Score", "Owner", "Response", "Status"], &[32, 8, 15, 33, 12], &[false, true, false, false, false], // i18n
                rs.iter().map(|r| vec![r.name.clone(), (r.prob as u32 * r.impact as u32).to_string(), r.owner.clone(), r.response.clone(), r.status.clone()]).collect());
            t.marks = rs.iter().map(|r| { let s = r.prob as u32 * r.impact as u32; if s >= 15 { "behind" } else if s >= 8 { "watch" } else { "" }.to_string() }).collect();
            tables(t, "")
        }
        "issues" | "issuesperiod" => {
            use crate::issues::{num, Issue};
            let row = |x: &Issue| vec![x.number.clone(), x.title.clone(), x.severity.clone(), x.owner.clone(), x.status.clone(), od(c, x.raised), od(c, x.due), x.last.or(x.value).map_or(String::new(), |v| format!("{} / {}", num(v, &x.unit), x.limit.map_or(String::new(), |l| num(l, &x.unit))))];
            let mark = |x: &Issue| if x.severity == "High" { "behind" } else if x.severity == "Medium" { "watch" } else { "" }.to_string();
            let head = ["Issue", "Title", "Severity", "Owner", "Status", "Raised", "Due", "Value / limit"]; // i18n
            let (w, nums) = ([8, 34, 8, 12, 10, 9, 9, 10], [false, false, false, false, false, false, false, true]);
            if it.kind == "issues" {
                let mut xs: Vec<&Issue> = c.p.issues.items.iter().filter(|x| x.open()).collect();
                if xs.is_empty() { return one(vec![Block::Text { paras: vec!["No open issues.".into()] }]) } // i18n
                xs.sort_by_key(|x| (std::cmp::Reverse(crate::issues::SEVERITIES.iter().position(|s| *s == x.severity)), x.due, x.id));
                let mut t = table(&head, &w, &nums, xs.iter().map(|x| row(x)).collect());
                t.marks = xs.iter().map(|x| mark(x)).collect();
                let n = |s: &str| xs.iter().filter(|x| x.severity == s).count();
                return tables(t, &format!("{} open: {} high, {} medium, {} low", xs.len(), n("High"), n("Medium"), n("Low"))) // i18n
            }
            let (from, to) = crate::issues::period(c);
            let (raised, cleared) = crate::issues::in_period(c.p, from, to);
            if raised.is_empty() && cleared.is_empty() { return one(vec![Block::Text { paras: vec!["No issues raised or cleared this period.".into()] }]) } // i18n
            let xs: Vec<&Issue> = raised.iter().chain(cleared.iter().filter(|x| !raised.iter().any(|r| r.id == x.id))).copied().collect();
            let mut t = table(&head, &w, &nums, xs.iter().map(|x| row(x)).collect());
            t.marks = xs.iter().map(|x| mark(x)).collect();
            tables(t, &format!("{} – {}: {} raised, {} cleared or closed", od(c, from), dn(c, to), raised.len(), cleared.len())) // i18n
        }
        "procurement" => registers::procurement(c, it, &title, n, as_table),
        "documents" => registers::documents(c, it, &title, n, as_table),
        "contract" => registers::contract(c, it, &title, n),
        "hse" => one(vec![registers::hse(c, as_table)]),
        "dashboard" => own::dashboard(c, lk, it, &title, n, notes, risk),
        "sheet" => own::sheet(c, it, &title, n, notes),
        "report" => own::report(c, lk, it, n, notes, risk),
        _ => vec![],
    }
}

/// The closed period an item reads: "#N" (the pack's period) or, for the ledger, the last closed one.
fn snap_of<'a>(c: &'a Calc, it: &Item, last: bool) -> Option<(usize, &'a crate::model::Snapshot)> {
    let p = c.p;
    match it.src.strip_prefix('#').and_then(|n| n.parse::<usize>().ok()) {
        Some(n) => p.snapshots.get(n.wrapping_sub(1)).map(|s| (n - 1, s)),
        None if last => p.snapshots.iter().enumerate().filter(|(_, s)| s.date.is_some()).max_by_key(|(_, s)| s.date),
        None => None,
    }
}

/// The key figures: the plan's now (figures.rs), or a closed period's as stored at the close (with
/// its corrections, unless the item shows the original figures).
fn figures(c: &Calc, it: &Item) -> Vec<Block> {
    let p = c.p;
    let sn = snap_of(c, it, false);
    let f = match sn {
        Some((_, s)) => crate::figures::Figures { as_of: s.date, figs: crate::ledger::figs(s, it.show != "original", &c.fmt, &p.currency), notes: s.notes.clone() },
        None => crate::figures::of(c),
    };
    let l = &p.limits;
    let v = |k: &str| f.get(k);
    let finish_st = v("variance").map_or(String::new(), |d| crate::controls::rag(-d, -l.days.0, -l.days.1));
    let pr = v("progress").or(v("pct"));
    let items = vec![
        Figure { label: "Forecast finish".into(), value: f.text("finish"), note: if v("bl_finish").is_none() { String::new() } else { format!("Baseline {}", f.text("bl_finish")) }, st: finish_st.clone() }, // i18n
        Figure { label: "Finish against baseline".into(), value: f.text("variance"), note: "working days, + later".into(), st: finish_st }, // i18n
        Figure { label: "% complete".into(), value: if v("progress").is_some() { f.text("progress") } else { f.text("pct") }, note: v("planned").map_or(String::new(), |_| format!("Planned {}", f.text("planned"))), // i18n
            st: match (pr, v("planned")) { (Some(a), Some(b)) => crate::controls::rag(a - b, -l.pts.0, -l.pts.1), _ => String::new() } },
        Figure { label: "SPI".into(), value: f.text("spi"), note: if sn.is_none() && crate::figures::indices(c).1 { "from % complete".into() } else { "earned ÷ planned value".into() }, st: v("spi").map_or(String::new(), |x| crate::controls::rag(x, l.idx.0, l.idx.1)) }, // i18n
        Figure { label: "CPI".into(), value: f.text("cpi"), note: v("eac").map_or(String::new(), |_| format!("EAC {}", f.text("eac"))), st: v("cpi").map_or(String::new(), |x| crate::controls::rag(x, l.idx.0, l.idx.1)) }, // i18n
        Figure { label: "Float of the critical path".into(), value: f.text("float"), note: if sn.is_none() { format!("{} critical tasks", c.summary().critical) } else { String::new() }, st: match v("float") { Some(x) if x < 0.0 => "behind", Some(x) if x < l.near => "watch", Some(_) => "ok", None => "" }.into() }, // i18n
    ];
    let mut paras = vec![];
    match sn {
        Some((n, s)) => {
            paras.push(format!("Closed period {}: {}, status date {}{}.", n + 1, if s.label.is_empty() { "" } else { s.label.as_str() }, od(c, s.date), if s.hash.is_empty() { String::new() } else { format!(", source {}", s.hash) })); // i18n
            if it.show != "original" { for x in &s.corrections { paras.push(format!("Corrected {} by {}: {}", od(c, x.on), x.by, x.reason)) } } // i18n
        }
        None => {
            let sm = c.summary();
            paras.push(format!("{} {}{}.", "Status date", c.p.status.map_or_else(|| dn(c, c.progress_date()), |d| dn(c, d)), if c.p.status.is_none() { " (no status date set: progress as recorded)" } else { "" })); // i18n
            paras.push(format!("{} of {} tasks complete, {} late, {} critical.", sm.done, sm.tasks, sm.late, sm.critical)); // i18n
            let w = crate::protect::warnings(c);
            if !w.is_empty() { paras.push(format!("{} protected dates are passed by the forecast.", w.len())) } // i18n
        }
    }
    paras.extend(f.notes.iter().cloned());
    vec![Block::Figures { items }, Block::Text { paras }]
}

/// The change ledger of a closed period (the pack's, else the last).
fn ledger(c: &Calc, it: &Item, title: &str, n: usize) -> Vec<Slide> {
    let one = |sub: String, b: Block| vec![Slide { item: n, kind: it.kind.clone(), title: title.into(), sub, blocks: vec![b] }];
    let Some((k, s)) = snap_of(c, it, true) else { return one(String::new(), Block::Text { paras: vec!["No closed period yet: close one at each update (Progress › Close Period).".into()] }) }; // i18n
    let sub = format!("{} · {} tasks moved{}", if s.label.is_empty() { format!("Period {}", k + 1) } else { s.label.clone() }, s.moved, if s.since.is_empty() { String::new() } else { format!(" since {}", s.since) }); // i18n
    if s.ledger.is_empty() { return one(sub, Block::Text { paras: vec![if s.hash.is_empty() { "This period was closed before change ledgers were kept.".into() } else { "No task moved in this period.".into() }] }) } // i18n
    let mut t = table(&["ID", "Task", "Finish before", "Finish after", "Days", "Driver", "Source"], &[8, 24, 12, 12, 6, 24, 14], &[false, false, false, false, true, false, false], // i18n
        s.ledger.iter().map(|l| vec![l.id.clone(), if l.scope.is_empty() { l.name.clone() } else { format!("{} ({})", l.name, l.scope) }, l.finish[0].clone(), l.finish[1].clone(), if l.days == 0 { String::new() } else { format!("{:+}", l.days) }, l.driver.clone(), [l.source.as_str(), l.by.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(", ")]).collect());
    t.marks = s.ledger.iter().map(|l| if l.crit { "crit" } else if l.days > 0 { "late" } else { "" }.to_string()).collect();
    let ps = pages(t, it.one);
    let m = ps.len();
    ps.into_iter().enumerate().map(|(j, t)| Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: if m > 1 { format!("{sub} · {} / {m}", j + 1) } else { sub.clone() }, blocks: vec![Block::Table(t)] }).collect()
}

fn scurve(c: &Calc, it: &Item, as_table: bool) -> Block {
    let u = unit(c, it);
    let s = crate::report::scurve(c, u, &c.p.periods.weight, None);
    let keep: Vec<usize> = (0..s.days.len()).filter(|&j| it.from.is_none_or(|f| s.days[j] >= crate::cal::at(f) / DAY) && it.to.is_none_or(|t| s.days[j] <= crate::cal::at(t) / DAY)).collect();
    let cats: Vec<String> = keep.iter().map(|&j| dd(c, s.days[j])).collect();
    if as_table {
        let mut t = table(&["Period end", "Planned", "Actual", "Forecast"], &[25, 25, 25, 25], &[false, true, true, true], keep.iter().map(|&j| vec![dd(c, s.days[j]), pc(s.planned[j]), s.actual[j].map_or(String::new(), pc), pc(s.forecast[j])]).collect()); // i18n
        t.marks = keep.iter().map(|&j| if s.days[j] == s.status_day { "sum" } else { "" }.to_string()).collect();
        return Block::Table(t);
    }
    let pick = |v: &[f64]| keep.iter().map(|&j| Some((v[j] * 10.0).round() / 10.0)).collect::<Vec<_>>();
    let mut ch = chart("line", cats, "0\"%\"", vec![ser("Planned", "plan", pick(&s.planned)), ser("Actual", "actual", keep.iter().map(|&j| s.actual[j].map(|v| (v * 10.0).round() / 10.0)).collect()), ser("Forecast", "forecast", pick(&s.forecast))]); // i18n
    ch.mark = keep.iter().position(|&j| s.days[j] >= s.status_day);
    ch.title = format!("Cumulative progress, weighted by {}", s.weight); // i18n
    Block::Chart(ch)
}

fn phases(c: &Calc, it: &Item, as_table: bool) -> Block {
    let v = crate::controls::wbs_variance(c, it.level.max(1));
    if v.is_empty() { return Block::Text { paras: vec!["The plan has no phases at this outline level.".into()] } } // i18n
    if as_table {
        let mut t = table(&["Phase", "Planned", "Actual", "Variance", "Finish (days)"], &[40, 15, 15, 15, 15], &[false, true, true, true, true], v.iter().map(|r| vec![r.name.clone(), pc(r.planned), pc(r.actual), format!("{:+.1}", r.var), r.days.map_or(String::new(), |d| format!("{d:+.0}"))]).collect()); // i18n
        t.marks = v.iter().map(|r| if r.var < -5.0 { "behind" } else if r.var < 0.0 { "watch" } else { "" }.to_string()).collect();
        return Block::Table(t);
    }
    Block::Chart(chart("bar", v.iter().map(|r| r.name.clone()).collect(), "0\"%\"", vec![ser("Planned", "plan", v.iter().map(|r| Some((r.planned * 10.0).round() / 10.0)).collect()), ser("Actual", "actual", v.iter().map(|r| Some((r.actual * 10.0).round() / 10.0)).collect())])) // i18n
}

/// Running totals of per-period values.
fn cum(v: &[f64]) -> Vec<f64> { v.iter().scan(0.0, |a, x| { *a += x; Some(*a) }).collect() }

/// The cost curve with cumulative values (the engine gives them per period).
fn cost_curve(c: &Calc, it: &Item) -> crate::report::Curve {
    let mut k = crate::report::curve(c, unit(c, it));
    (k.planned, k.forecast, k.actual, k.earned) = (cum(&k.planned), cum(&k.forecast), cum(&k.actual), cum(&k.earned));
    k
}

fn ev(c: &Calc, it: &Item, as_table: bool) -> Block {
    let k = cost_curve(c, it);
    let upto = |j: usize| k.buckets[j] <= k.status_day;
    let cats: Vec<String> = k.buckets.iter().map(|&b| dd(c, b)).collect();
    if k.planned.iter().all(|v| *v == 0.0) { return Block::Text { paras: vec!["The plan has no costs to earn value from.".into()] } } // i18n
    if as_table {
        return Block::Table(table(&["Period", "Planned value", "Earned value", "Actual cost"], &[25, 25, 25, 25], &[false, true, true, true], (0..cats.len()).map(|j| vec![cats[j].clone(), money(c, k.planned[j]), if upto(j) { money(c, k.earned[j]) } else { String::new() }, if upto(j) { money(c, k.actual[j]) } else { String::new() }]).collect())); // i18n
    }
    let cut = |v: &[f64]| (0..v.len()).map(|j| upto(j).then(|| v[j].round())).collect();
    let mut ch = chart("line", cats, "#,##0", vec![ser("Planned value", "plan", k.planned.iter().map(|v| Some(v.round())).collect()), ser("Earned value", "earned", cut(&k.earned)), ser("Actual cost", "cost", cut(&k.actual))]); // i18n
    ch.mark = k.buckets.iter().position(|&b| b >= k.status_day);
    Block::Chart(ch)
}

fn perf(c: &Calc, as_table: bool) -> Block {
    let t = crate::controls::perf_trend(c);
    let cats: Vec<String> = t.points.iter().map(|x| if x.now { "Now".into() } else if x.label.is_empty() { dd(c, x.day) } else { x.label.clone() }).collect(); // i18n
    if as_table { return Block::Table(table(&["Period", "SPI", "CPI", "Float (days)"], &[40, 20, 20, 20], &[false, true, true, true], t.points.iter().zip(&cats).map(|(x, l)| vec![l.clone(), x.spi.map_or(String::new(), |v| format!("{v:.2}")), x.cpi.map_or(String::new(), |v| format!("{v:.2}")), x.float.map_or(String::new(), |v| format!("{v:.0}"))]).collect())) } // i18n
    let mut ch = chart("line", cats, "0.00", vec![ser("SPI", "actual", t.points.iter().map(|x| x.spi.map(|v| (v * 100.0).round() / 100.0)).collect()), ser("CPI", "cost", t.points.iter().map(|x| x.cpi.map(|v| (v * 100.0).round() / 100.0)).collect())]); // i18n
    ch.mark = t.points.iter().position(|x| x.now);
    Block::Chart(ch)
}

fn period(c: &Calc, it: &Item, title: &str, n: usize) -> Vec<Slide> {
    let u = unit(c, it);
    let r = crate::report::period_report(c, u, None);
    let sub = format!("{} – {}", dd(c, r.from), dd(c, r.to));
    let items = vec![
        Figure { label: "Progress this period".into(), value: format!("{:+.1} pts", r.actual - r.actual_prev), note: format!("Planned {:+.1} pts", r.planned - r.planned_prev), st: crate::controls::rag(r.actual - r.actual_prev - (r.planned - r.planned_prev), -c.p.limits.pts.0, -c.p.limits.pts.1) }, // i18n
        Figure { label: "% complete".into(), value: pc(r.actual), note: format!("Planned {}", pc(r.planned)), st: String::new() }, // i18n
        Figure { label: "Forecast finish".into(), value: r.finish.clone(), note: if r.finish_var.is_empty() { String::new() } else { format!("{} against baseline", r.finish_var) }, st: String::new() }, // i18n
        Figure { label: "Late tasks".into(), value: r.late.to_string(), note: format!("{} critical", r.critical), st: if r.late > 0 { "watch".into() } else { "ok".into() } }, // i18n
    ];
    let rows = |l: &[crate::report::PRow], what: &str| l.iter().map(|x| vec![what.to_string(), x.code.clone(), x.name.clone(), x.finish.clone(), format!("{}%", x.pct)]).collect::<Vec<_>>();
    let mut all = rows(&r.completed, "Completed"); // i18n
    all.extend(rows(&r.slipped, "Slipped")); // i18n
    all.extend(rows(&r.started, "Started")); // i18n
    let mut t = table(&["This period", "ID", "Task", "Finish", "%"], &[14, 10, 50, 16, 10], &[false, false, false, false, true], all); // i18n
    t.marks = t.rows.iter().map(|x| if x[0] == "Slipped" { "behind" } else if x[0] == "Completed" { "ok" } else { "" }.to_string()).collect();
    let mut out = vec![Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: sub.clone(), blocks: vec![Block::Figures { items }] }];
    if !t.rows.is_empty() {
        out[0].blocks.push(Block::Table(pages(t.clone(), true).remove(0)));
        if t.rows.len() > ROWS && !it.one { out.extend(pages(t, false).into_iter().skip(1).map(|t| Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: sub.clone(), blocks: vec![Block::Table(t)] })) }
    }
    out
}

fn milestones(c: &Calc, base: u8) -> Table {
    let m = crate::milestones::list(c, base, 14);
    let mut t = table(&["ID", "Milestone", "Forecast", "Baseline", "Variance", "Status"], &[10, 36, 14, 14, 10, 16], &[false, false, false, false, true, false], // i18n
        m.rows.iter().map(|r| vec![r.code.clone(), r.name.clone(), od(c, r.actual.or(r.forecast)), od(c, r.baselines.iter().find(|b| b.0 == base).map(|b| b.1)), r.var.map_or(String::new(), |v| format!("{v:+}")), r.status.clone()]).collect());
    t.marks = m.rows.iter().map(|r| match r.key.as_str() { "ok" => "ok", "warn" => "watch", "bad" => "behind", _ => "" }.to_string()).collect();
    t
}

fn mstrend(c: &Calc, as_table: bool) -> Block {
    let tr = crate::report::milestone_trend(c);
    let tr: Vec<_> = tr.into_iter().filter(|t| t.points.len() > 1 || t.baseline.is_some()).take(8).collect();
    if tr.is_empty() { return Block::Text { paras: vec!["No milestones to show.".into()] } } // i18n
    let mut days: Vec<i64> = tr.iter().flat_map(|t| t.points.iter().map(|p| p.0)).collect();
    days.sort();
    days.dedup();
    if as_table {
        let head: Vec<String> = std::iter::once("Milestone".to_string()).chain(days.iter().map(|&d| dd(c, d))).collect(); // i18n
        let rows = tr.iter().map(|t| std::iter::once(t.name.clone()).chain(days.iter().map(|&d| t.points.iter().find(|p| p.0 == d).map_or(String::new(), |p| dd(c, p.1)))).collect()).collect();
        let n = head.len();
        return Block::Table(Table { w: std::iter::once(30).chain(std::iter::repeat_n((70 / (n - 1).max(1)) as u8, n - 1)).collect(), num: vec![false; n], marks: vec![String::new(); tr.len()], head, rows, more: 0 });
    }
    let series = tr.iter().map(|t| Series { name: t.name.clone(), vals: days.iter().map(|&d| t.points.iter().find(|p| p.0 == d).map(|p| serial(p.1))).collect(), role: String::new(), line: false }).collect();
    let mut ch = chart("line", days.iter().map(|&d| dd(c, d)).collect(), "dd-mmm-yy", series);
    ch.mark = days.iter().position(|&d| d >= status_day(c));
    ch.title = "Forecast finish at each closed period".into(); // i18n
    Block::Chart(ch)
}

/// The Gantt's rows (in plan order, summaries kept) for a set of tasks, or all (`uids` empty).
fn gantt_rows(c: &Calc, uids: &[u32]) -> Vec<crate::query::GRow> {
    let q = crate::query::Query { cols: vec!["id".into(), "name".into(), "start".into(), "finish".into()], ..Default::default() };
    let g = c.grid(&q);
    if uids.is_empty() { return g.rows }
    let want: std::collections::HashSet<u32> = uids.iter().copied().collect();
    g.rows.into_iter().filter(|r| want.contains(&r.uid)).collect()
}

fn gantt(c: &Calc, it: &Item, title: &str, n: usize, lk: &str, notes: &mut Vec<String>) -> Vec<Slide> {
    let mut q = crate::query::Query { cols: vec!["id".into(), "name".into(), "start".into(), "finish".into()], level: it.level, baseline: it.base, ..Default::default() };
    let mut sub = String::new();
    if !it.src.trim().is_empty() && !same(&it.src, "all") {
        match filter_named(c.p, &it.src) {
            Some(f) => { sub = it.src.trim().to_string(); q.filter = f; }
            None => notes.push(format!("{}: “{}” was not found, the whole plan is shown.", title, it.src)), // i18n
        }
        if let Some(l) = crate::layouts::find(c.p, &it.src) { if q.level == 0 { q.level = l.level } }
    }
    let rows = c.grid(&q).rows;
    let (from, to) = (it.from.map(|d| crate::cal::at(d) / DAY), it.to.map(|d| crate::cal::at(d) / DAY + 1));
    let rows: Vec<_> = rows.into_iter().filter(|r| r.kind != "group" && from.is_none_or(|f| r.bar.f >= f as f64) && to.is_none_or(|t| r.bar.s <= t as f64)).collect();
    if rows.is_empty() { return vec![Slide { item: n, kind: it.kind.clone(), title: title.into(), sub, blocks: vec![Block::Text { paras: vec!["No tasks to show.".into()] }] }] } // i18n
    let lo = from.or_else(|| rows.iter().map(|r| r.bar.s.min(r.bar.bs.unwrap_or(f64::MAX)) as i64).min());
    let hi = to.or_else(|| rows.iter().map(|r| r.bar.f.max(r.bar.bf.unwrap_or(0.0)).ceil() as i64).max());
    let chunks: Vec<&[crate::query::GRow]> = if it.one { vec![&rows[..rows.len().min(GANTT_ROWS * 2)]] } else { rows.chunks(GANTT_ROWS).take(MAX_SLIDES).collect() };
    let m = chunks.len();
    let left = if it.one { rows.len().saturating_sub(GANTT_ROWS * 2) } else { rows.len().saturating_sub(GANTT_ROWS * MAX_SLIDES) };
    if left > 0 { notes.push(format!("{}: {} more rows were left out.", title, left)) } // i18n
    chunks.into_iter().enumerate().map(|(j, ch)| Slide {
        item: n, kind: it.kind.clone(), title: title.into(), sub: if m > 1 { format!("{}{}{} / {m}", sub, if sub.is_empty() { "" } else { " · " }, j + 1) } else { sub.clone() },
        blocks: vec![Pic::of(packsvg::gantt(c, ch, lo, hi, it.base, lk))],
    }).collect()
}

/// The network of the critical path (or the whole plan when small or asked), cut into slides of eight columns.
fn network(c: &Calc, it: &Item, lk: &str) -> Vec<Block> {
    let (p, s) = (c.p, &c.s);
    let all: Vec<usize> = (0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i]).collect();
    let rows: Vec<usize> = if it.src == "all" || all.len() <= 40 { all } else { all.into_iter().filter(|&i| s.critical(p, i)).collect() };
    if rows.is_empty() { return vec![Block::Text { paras: vec!["No tasks on the critical path.".into()] }] } // i18n
    let rows: Vec<usize> = rows.into_iter().take(160).collect();
    let net = crate::network::layout(c, &rows);
    const COLS: usize = 8;
    (0..net.cols.div_ceil(COLS).clamp(1, MAX_SLIDES)).map(|k| {
        let (a, b) = (k * COLS, (k + 1) * COLS);
        let lo = net.nodes.iter().filter(|x| x.col >= a && x.col < b).map(|x| x.row).min().unwrap_or(0);
        let nodes: Vec<(u32, usize, usize)> = net.nodes.iter().filter(|x| x.col >= a && x.col < b).map(|x| (x.uid, x.col - a, x.row - lo)).collect();
        Pic::of(packsvg::network(c, &nodes, &net.links, lk))
    }).collect()
}

fn cost(c: &Calc, level: u8) -> Table {
    let (p, s) = (c.p, &c.s);
    let lv = level.clamp(1, 9) - 1;
    let mut idx: Vec<usize> = (0..p.tasks.len()).filter(|&i| !s.off[i] && p.tasks[i].level == lv && (s.summary[i] || lv == 0)).collect();
    if idx.is_empty() { idx = (0..p.tasks.len()).filter(|&i| !s.off[i] && p.tasks[i].level == 0).collect() }
    let num = |i: usize, k: &str| c.val(i, k).num();
    let mut tot = [0.0; 5];
    let mut rows: Vec<Vec<String>> = idx.iter().map(|&i| {
        let v = [num(i, "b0cost"), num(i, "cost"), num(i, "acost"), num(i, "rcost"), num(i, "vcost")];
        for k in 0..5 { tot[k] += v[k] }
        std::iter::once(p.tasks[i].name.clone()).chain(v.iter().map(|&x| money(c, x))).collect()
    }).collect();
    let mut marks: Vec<String> = idx.iter().map(|&i| if num(i, "vcost") > 0.5 { "behind" } else { "" }.to_string()).collect();
    rows.push(std::iter::once("Total".to_string()).chain(tot.iter().map(|&x| money(c, x))).collect()); // i18n
    marks.push("sum".into());
    let mut t = table(&["Phase", "Budget", "Forecast", "Actual", "Remaining", "Variance"], &[30, 14, 14, 14, 14, 14], &[false, true, true, true, true, true], rows); // i18n
    t.marks = marks;
    t
}

fn cashflow(c: &Calc, it: &Item, as_table: bool) -> Block {
    let k = cost_curve(c, it);
    if k.planned.iter().all(|v| *v == 0.0) && k.forecast.iter().all(|v| *v == 0.0) { return Block::Text { paras: vec!["The plan has no costs.".into()] } } // i18n
    let per = |v: &[f64]| (0..v.len()).map(|j| v[j] - if j > 0 { v[j - 1] } else { 0.0 }).collect::<Vec<f64>>();
    let cats: Vec<String> = k.buckets.iter().map(|&b| dd(c, b)).collect();
    let (pp, fp) = (per(&k.planned), per(&k.forecast));
    if as_table { return Block::Table(table(&["Period", "Planned", "Forecast", "Planned, cumulative", "Forecast, cumulative"], &[20, 20, 20, 20, 20], &[false, true, true, true, true], (0..cats.len()).map(|j| vec![cats[j].clone(), money(c, pp[j]), money(c, fp[j]), money(c, k.planned[j]), money(c, k.forecast[j])]).collect())) } // i18n
    let r = |v: &[f64]| v.iter().map(|x| Some(x.round())).collect::<Vec<_>>();
    let mut ch = chart("combo", cats, "#,##0", vec![ser("Planned", "plan", r(&pp)), ser("Forecast", "forecast", r(&fp)), Series { line: true, ..ser("Planned, cumulative", "plan", r(&k.planned)) }, Series { line: true, ..ser("Forecast, cumulative", "forecast", r(&k.forecast)) }]); // i18n
    ch.mark = k.buckets.iter().position(|&b| b >= k.status_day);
    Block::Chart(ch)
}

fn manhours(c: &Calc, it: &Item, as_table: bool) -> Block {
    let m = crate::progress::manhours(&[(c.p.name.clone(), c)], unit(c, it), 0.0);
    let Some(tot) = m.rows.last().filter(|r| r.planned_total > 0.0) else { return Block::Text { paras: vec!["The plan has no man-hours in a baseline.".into()] } }; // i18n
    let cats: Vec<String> = m.buckets.iter().map(|&b| dd(c, b)).collect();
    if as_table { return Block::Table(table(&["Period", "Planned", "Earned", "Planned, cumulative", "Earned, cumulative"], &[20, 20, 20, 20, 20], &[false, true, true, true, true], (0..cats.len()).map(|j| vec![cats[j].clone(), format!("{:.0}", tot.planned[j]), tot.earned[j].map_or(String::new(), |v| format!("{v:.0}")), format!("{:.0}", tot.planned_cum[j]), tot.earned_cum[j].map_or(String::new(), |v| format!("{v:.0}"))]).collect())) } // i18n
    let r = |v: &[f64]| v.iter().map(|x| Some(x.round())).collect::<Vec<_>>();
    let ro = |v: &[Option<f64>]| v.iter().map(|x| x.map(|x| x.round())).collect::<Vec<_>>();
    let mut ch = chart("combo", cats, "#,##0", vec![ser("Planned", "plan", r(&tot.planned)), ser("Earned", "earned", ro(&tot.earned)), Series { line: true, ..ser("Planned, cumulative", "plan", r(&tot.planned_cum)) }, Series { line: true, ..ser("Earned, cumulative", "earned", ro(&tot.earned_cum)) }]); // i18n
    ch.mark = m.buckets.iter().position(|&b| b >= m.status_day);
    Block::Chart(ch)
}

fn riskp(c: &Calc, r: &crate::risk::SimResult) -> Vec<Block> {
    let f = |t: i64| dn(c, date_of((t - 1).max(0)));
    let items = vec![
        Figure { label: "Planned finish".into(), value: f(r.planned), note: format!("{:.0}% chance to meet it", r.planned_chance * 100.0), st: if r.planned_chance >= 0.8 { "ok" } else if r.planned_chance >= 0.5 { "watch" } else { "behind" }.into() }, // i18n
        Figure { label: "P50 finish".into(), value: f(r.p50), note: "half the runs finish by then".into(), st: String::new() }, // i18n
        Figure { label: "P80 finish".into(), value: f(r.p80), note: "four in five runs".into(), st: String::new() }, // i18n
        Figure { label: "P90 finish".into(), value: f(r.p90), note: format!("{} runs", r.runs), st: String::new() }, // i18n
    ];
    let cats: Vec<String> = r.days.iter().map(|d| dd(c, d.0)).collect();
    let mut ch = chart("bar", cats, "0", vec![ser("Runs finishing that day", "plan", r.days.iter().map(|d| Some(d.1 as f64)).collect())]); // i18n
    ch.title = "Finish dates of the runs".into(); // i18n
    vec![Block::Figures { items }, Block::Chart(ch)]
}

fn tornado(r: &crate::risk::SimResult) -> Block {
    let d: Vec<_> = r.drivers.iter().filter(|x| x.value.abs() > 0.01).take(10).collect();
    if d.is_empty() { return Block::Text { paras: vec!["No task drives the finish: give tasks a duration range in the risk analysis.".into()] } } // i18n
    let mut ch = chart("hbar", d.iter().map(|x| x.name.clone()).collect(), "0.00", vec![ser("Correlation with the finish", "plan", d.iter().map(|x| Some((x.value * 100.0).round() / 100.0)).collect())]); // i18n
    ch.title = "The tasks whose durations move the finish most".into(); // i18n
    Block::Chart(ch)
}

mod registers;
mod own;
pub mod narr;
pub mod ph;
pub mod style;
pub mod tpl;

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod style_tests;
