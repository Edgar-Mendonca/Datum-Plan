//! {Placeholders}: typed in any title, heading, text item or narrative box, or in a company
//! template's own text (a title slide's text box, a document's header). Fields such as {Project},
//! {Status date}, {Finish} or {SPI} are filled from the engine, in the plan's date and number
//! formats; a paragraph that is only an item's placeholder ({S-Curve}, {Milestones}, {Look-ahead})
//! becomes that item there, in the pack's own text and in the company template's (a paragraph of a
//! document's title page, a text box of a presentation layout). A placeholder nothing fills stays as
//! typed and the preview lists it.
use super::*;
use crate::io::ooxml;

/// The fields a placeholder can name, and what each gives.
pub const FIELDS: [(&str, &str); 24] = [
    ("Project", "The project's name"), ("Code", "The project's code"), ("Client", "The client"), ("Company", "Your company"), // i18n
    ("Manager", "The project manager"), ("Location", "The project's location"), ("Pack", "The report pack's name"), ("Status date", "The status date"), // i18n
    ("Period", "The reporting period that holds the status date"), ("Today", "Today's date"), ("Start", "The project's start"), ("Finish", "The forecast finish"), // i18n
    ("Baseline finish", "The baseline's finish"), ("Variance", "The finish against the baseline, in working days"), ("% complete", "Actual % complete"), ("Planned %", "Planned % complete at the status date"), // i18n
    ("SPI", "Schedule performance index"), ("CPI", "Cost performance index"), ("EAC", "Estimate at completion"), ("Float", "Float of the critical path"), // i18n
    ("Critical tasks", "How many tasks are critical"), ("P50", "P50 finish (schedule risk analysis)"), ("P80", "P80 finish (schedule risk analysis)"), ("P90", "P90 finish (schedule risk analysis)"), // i18n
];

/// A name compared without case, spaces or signs ("S-Curve" = "scurve").
fn norm(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }

/// The field a placeholder names.
pub fn field_of(name: &str) -> Option<&'static str> { let n = norm(name); FIELDS.iter().find(|f| norm(f.0) == n).map(|f| f.0).filter(|_| !n.is_empty()) }

/// The item a placeholder names, for items that can stand in a text ({S-Curve}, {Milestones}, {Gantt chart}…).
pub fn kind_of(name: &str) -> Option<&'static str> {
    let n = norm(name);
    CATALOGUE.iter().filter(|k| !matches!(k.key, "title" | "heading" | "text" | "narrative" | "dashboard" | "sheet" | "report")).find(|k| !n.is_empty() && (norm(k.key) == n || norm(k.name) == n)).map(|k| k.key)
}

/// A field's value among those worked out.
pub fn value_of(vals: &[(String, String)], name: &str) -> Option<String> { let f = field_of(name)?; vals.iter().find(|v| v.0 == f).map(|v| v.1.clone()) }

/// The values of the fields `want` names (only those: the risk analysis runs only for P50/P80/P90).
pub fn values(c: &Calc, k: &Pack, d: &Deck, want: &[String], risk: &mut Risk) -> Vec<(String, String)> {
    let fields: Vec<&str> = FIELDS.iter().map(|f| f.0).filter(|f| want.iter().any(|w| field_of(w) == Some(f))).collect();
    if fields.is_empty() { return vec![] }
    let p = c.p;
    let kind = if crate::period::kind_of(p) == "month" { "month" } else { "week" };
    let sm = c.summary();
    let f = crate::controls::dash_figures(c, kind);
    let ix = |v: Option<f64>| v.map_or("—".into(), |v| format!("{v:.2}"));
    let pct = |v: f64| format!("{}%", crate::fields::pct_text(v, p.pct_decimals));
    fields.into_iter().map(|name| {
        let v = match name {
            "Project" => p.name.clone(), "Code" => p.code.clone(), "Client" => p.client.clone(), "Company" => p.company.clone(), "Manager" => p.manager.clone(), "Location" => p.location.clone(),
            "Pack" => k.name.clone(), "Status date" => d.status.clone(), "Today" => dn(c, c.today), "Start" => sm.start.clone(), "Finish" => sm.finish.clone(), "Baseline finish" => sm.bl_finish.clone(),
            "Period" => {
                let s = c.progress_date();
                let end = crate::period::next_end(p, s.pred_opt().unwrap_or(s), kind);
                let start = if kind == "month" { crate::period::next_end(p, end - chrono::Duration::days(35), kind) + chrono::Duration::days(1) } else { end - chrono::Duration::days(6) };
                format!("{} – {}", dn(c, start), dn(c, end))
            }
            "Variance" => f.finish_days.map_or("—".into(), |v| sgn(v, "days")), // i18n
            "% complete" => pct(f.actual), "Planned %" => pct(f.planned), "SPI" => ix(sm.spi), "CPI" => ix(sm.cpi),
            "EAC" => f.eac.map_or("—".into(), |e| money(c, e)),
            "Float" => {
                let dm = p.day_min.max(1) as f64;
                (0..p.tasks.len()).filter(|&i| !c.s.summary[i] && !c.s.off[i] && c.pct[i] < 100).map(|i| c.s.tf[i]).min().map_or("—".into(), |m| format!("{:.0} days", m as f64 / dm)) // i18n
            }
            "Critical tasks" => sm.critical.to_string(),
            _ => {
                let sim = risk.get_or_insert_with(|| crate::risk::simulate(p, &crate::risk::SimOpts { iterations: 500, ..Default::default() }).ok());
                sim.as_ref().map_or("—".into(), |r| dn(c, date_of((match name { "P50" => r.p50, "P80" => r.p80, _ => r.p90 } - 1).max(0))))
            }
        };
        (name.to_string(), v)
    }).collect()
}

/// Fills the deck's placeholders: item placeholders standing alone in a text become the item; then
/// fields in titles, lines and texts. `tpl` are those in the company template's own text.
pub(super) fn fill(c: &Calc, k: &Pack, d: &mut Deck, tpl: Vec<String>, risk: &mut Risk) {
    for si in 0..d.slides.len() {
        if !d.slides[si].blocks.iter().any(|b| matches!(b, Block::Text { paras } if paras.iter().any(|p| p.contains('{')))) { continue }
        let mut out = vec![];
        for b in std::mem::take(&mut d.slides[si].blocks) {
            let Block::Text { paras } = b else { out.push(b); continue };
            let (mut cur, mut placed) = (vec![], false);
            for x in paras {
                let Some(kind) = x.trim().strip_prefix('{').and_then(|t| t.strip_suffix('}')).and_then(kind_of) else { cur.push(x); continue };
                if !cur.is_empty() { out.push(Block::Text { paras: std::mem::take(&mut cur) }) }
                let it = Item { kind: kind.into(), one: true, ..Item::default() };
                out.extend(item(c, &k.look, &it, d.slides[si].item, &mut d.notes, risk).into_iter().next().map_or(vec![], |s| s.blocks));
                placed = true;
            }
            if !cur.is_empty() || !placed { out.push(Block::Text { paras: cur }) }
        }
        d.slides[si].blocks = out;
    }
    // An item's placeholder alone in a paragraph of the company template's own text: the item, put there by the writers.
    let alone: Vec<String> = d.uses.iter().flat_map(|u| u.alone.iter().cloned()).collect();
    for n in &alone {
        let Some(kind) = kind_of(n) else { continue };
        if d.placed.iter().any(|p| p.0 == *n) { continue }
        let it = Item { kind: kind.into(), one: true, ..Item::default() };
        let blocks = item(c, &k.look, &it, usize::MAX, &mut d.notes, risk).into_iter().next().map_or(vec![], |s| s.blocks);
        d.placed.push((n.clone(), blocks));
    }
    let mut strs: Vec<&String> = vec![&d.subtitle];
    for s in &d.slides {
        strs.extend([&s.title, &s.sub]);
        for b in &s.blocks { if let Block::Text { paras } = b { strs.extend(paras) } }
    }
    let mut want: Vec<String> = strs.iter().filter(|s| s.contains('{')).flat_map(|s| ooxml::names(s)).collect();
    want.extend(tpl);
    if want.is_empty() { return }
    let vals = values(c, k, d, &want, risk);
    let mut f = |n: &str| value_of(&vals, n);
    let mut fl = |s: &mut String| if s.contains('{') { *s = ooxml::fill(s, &mut f) };
    fl(&mut d.subtitle);
    for s in &mut d.slides {
        fl(&mut s.title);
        fl(&mut s.sub);
        for b in &mut s.blocks { if let Block::Text { paras } = b { paras.iter_mut().for_each(&mut fl) } }
    }
    for n in want { if field_of(&n).is_none() && !alone.contains(&n) && !d.unknown.contains(&n) { d.unknown.push(n) } }
    d.vals = vals;
}
