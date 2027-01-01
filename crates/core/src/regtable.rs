//! The registers as spreadsheet tables, for any sheet formula: `Documents[…]` (one row per vendor
//! document) and `Transmittals[…]` (one row per submission) from the Document Register, `Orders[…]`
//! (one row per order) and `Expediting[…]` (one row per note) from the Procurement Register, the
//! registers' own columns included; their own formula columns worked out per row
//! (`=[Review due]-TODAY()`); and the tidying both registers share (lists, own columns, words).
use crate::docreg::RegOut;
use crate::fields::Calc;
use crate::model::*;
use crate::procure::ProcOut;
use crate::sheet::{col_name, formula_cell, table, translate, EPOCH};
use chrono::NaiveDate;
use gridcraft_core::{CellRef, Value};
use gridcraft_model::{Cell, Sheet, Workbook};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The Documents table's columns: key and name (dates are marked with `d:`).
pub const DOC_COLS: [(&str, &str); 26] = [
    ("number", "Document No."), ("title", "Title"), ("vendor", "Vendor"), ("package", "Package"), ("disc", "Discipline"), ("kind", "Type"),
    ("class", "Class"), ("state", "State"), ("key", "Key"), ("offset", "P offset"), ("d:first_planned", "First planned"), ("d:first_sent", "First sent"),
    ("subs", "Submissions"), ("rev", "Rev"), ("purpose", "Purpose"), ("d:sent", "Sent"), ("d:due", "Review due"), ("d:returned", "Returned"),
    ("code", "Code"), ("status", "Status"), ("earned", "Earned %"), ("planned", "Planned %"), ("client_late", "Client late"), ("d:final", "Final"),
    ("task", "Task"), ("remarks", "Remarks"),
];
/// The Transmittals table's columns.
pub const LOG_COLS: [(&str, &str); 17] = [
    ("number", "Document No."), ("title", "Title"), ("class", "Class"), ("vendor", "Vendor"), ("rev", "Rev"), ("purpose", "Purpose"),
    ("transmittal", "Transmittal"), ("d:sent", "Sent"), ("d:due", "Review due"), ("ret_transmittal", "Return transmittal"), ("d:returned", "Returned"),
    ("code", "Code"), ("crs", "Comments ref."), ("days", "Days with client"), ("late", "Days late"), ("state", "State"), ("accepted", "Accepted"),
];
/// The Orders table's columns: the order, each milestone planned and actual, and what the app works out.
pub const ORDER_COLS: [(&str, &str); 35] = [
    ("tag", "Item"), ("name", "Order"), ("vendor", "Sub-vendor"), ("origin", "Origin"), ("po_no", "PO No."), ("value", "Value"), ("state", "State"), ("long_lead", "Long lead"),
    ("d:p0", "RFQ planned"), ("d:a0", "RFQ issued"), ("d:p1", "PO planned"), ("d:a1", "PO placed"), ("d:p2", "Mfg start planned"), ("d:a2", "Mfg start"), ("mfg", "Mfg %"),
    ("d:p3", "IRN planned"), ("d:a3", "IRN"), ("d:p4", "Delivery planned"), ("d:a4", "Delivered"), ("d:promised", "Promised"), ("d:forecast", "Forecast"), ("var", "Variance"),
    ("d:required", "Required"), ("float", "Float"), ("rag", "RAG"), ("status", "Status"), ("next", "Next"), ("d:next_date", "Next due"), ("days_late", "Days late"),
    ("earned", "Earned %"), ("planned", "Planned %"), ("task", "Task"), ("need", "Needed by"), ("docs", "Documents accepted"), ("remarks", "Remarks"),
];
/// The Expediting table's columns.
pub const NOTE_COLS: [(&str, &str); 5] = [("tag", "Item"), ("name", "Order"), ("d:date", "Date"), ("note", "Note"), ("by", "By")];
/// The Contract Register's tables: name, what it holds, its columns (dates marked `d:`).
/// A table: its name, what it holds, its columns (key, name).
pub type RegTable = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
pub const CONTRACT_TABLES: [RegTable; 5] = [
    ("Variations", "Every variation of the Contract Register", &[("no", "VO No."), ("desc", "Description"), ("raised_by", "Raised by"), ("status", "Status"), ("d:submitted", "Submitted"), ("d:decided", "Decided"),
        ("claimed", "Claimed"), ("approved", "Approved"), ("days_claimed", "Days claimed"), ("days_granted", "Days granted"), ("delay_event", "Delay event"), ("remarks", "Remarks")]),
    ("Notices", "Every notice and its time bar", &[("no", "Notice"), ("event", "Event"), ("kind", "Kind"), ("d:event_date", "Event date"), ("days", "Days allowed"), ("d:due", "Due by"), ("d:sent", "Sent"),
        ("our_ref", "Our ref."), ("status", "Status"), ("left", "Days left"), ("linked", "Linked")]),
    ("Guarantees", "Every guarantee and insurance", &[("name", "Guarantee"), ("basis", "Basis"), ("amount", "Amount"), ("issuer", "Issuer"), ("number", "Number"), ("d:from", "From"), ("d:expires", "Expires"),
        ("left", "Days left"), ("d:due", "Release"), ("d:released", "Released"), ("status", "Status")]),
    ("Invoices", "Every invoice", &[("no", "Invoice"), ("payment", "Payment"), ("amount", "Amount"), ("d:invoiced", "Invoiced"), ("d:due", "Due"), ("certified", "Certified"), ("retention", "Retention"),
        ("d:paid", "Paid"), ("status", "Status"), ("left", "Days left"), ("remarks", "Remarks")]),
    ("Obligations", "Every obligation of the contract", &[("clause", "Clause"), ("what", "Obligation"), ("party", "Party"), ("owner", "Owner"), ("every", "Every"), ("d:done", "Last done"), ("d:due", "Next due"),
        ("left", "Days left"), ("status", "Status"), ("remarks", "Remarks")]),
];

/// The budget's tables: each account on its own (so they add up: SUM(BudgetAccounts[Current budget])),
/// the change log, and the funding against spend per reporting period (cumulative).
pub const BUDGET_TABLES: [RegTable; 3] = [
    ("BudgetAccounts", "Every budget account on its own, contingency, management reserve and the unallocated cost", &[("type", "Type"), ("wbs", "WBS"), ("id", "Activity ID"), ("name", "Name"), ("code", "Account"),
        ("original", "Original budget"), ("approved", "Approved changes"), ("current", "Current budget"), ("pending", "Pending changes"), ("bac", "Baseline cost"), ("eac", "Forecast (EAC)"), ("ac", "Actual cost"),
        ("committed", "Committed"), ("var", "Budget less EAC"), ("var_bl", "Budget less baseline")]),
    ("BudgetChanges", "Every budget change", &[("number", "Change"), ("d:date", "Date"), ("title", "Title"), ("reason", "Reason"), ("from", "From"), ("to", "To"), ("amount", "Amount"), ("status", "Status"),
        ("by", "Raised by"), ("d:decided", "Decided"), ("decided_by", "Decided by")]),
    ("Funding", "Funds available against planned and forecast spend, cumulative, per reporting period", &[("d:end", "Period end"), ("funds", "Funds available"), ("planned", "Planned spend"), ("forecast", "Forecast spend"), ("short", "Short")]),
];

/// The issues register (once it has an issue): one row per issue (Issues[…], table id 15).
pub const ISSUE_TABLES: [RegTable; 1] = [
    ("Issues", "Every issue of the issues register", &[("number", "Issue"), ("title", "Title"), ("subject", "Subject"), ("rule", "Rule"), ("severity", "Severity"), ("owner", "Owner"), ("status", "Status"),
        ("d:raised", "Raised"), ("d:due", "Due"), ("value", "Value raised"), ("limit", "Limit"), ("now", "Value at the last check"), ("d:cleared", "Cleared by the plan"), ("notes", "Notes"), ("overdue", "Overdue")]),
];

/// The plan's headline figures (figures.rs), one row each: Figures[Value] where Figures[Key] is "spi" (table id 16).
pub const FIGURE_TABLES: [RegTable; 1] = [("Figures", "The plan's headline figures as every report shows them: key, name, value (a date as a date), text and unit", &[("key", "Key"), ("name", "Figure"), ("value", "Value"), ("text", "Text"), ("unit", "Unit")])];

/// The location breakdown (once the plan has locations): one row per location, in the breakdown's order,
/// with the tasks in it and under it (Locations[…], table id 17).
pub const LOC_TABLES: [RegTable; 1] = [("Locations", "Every location of the breakdown: its path, level, quantity, chainage and the tasks in it and under it", &[("name", "Location"), ("path", "Path"), ("level", "Level"), ("parent", "Parent"),
    ("qty", "Quantity"), ("unit", "Unit"), ("from", "Chainage from"), ("to", "Chainage to"), ("tasks", "Tasks"), ("d:start", "Start"), ("d:finish", "Finish"), ("pct", "% complete")])];

fn loc_tables(c: &Calc, wb: &mut Workbook) {
    let v = crate::lob::view(c);
    let day = |t: Option<i64>| t.map_or(Value::Empty, |t| Value::number(t.div_euclid(crate::cal::DAY) as f64 + EPOCH));
    let o = |x: Option<f64>| x.map_or(Value::Empty, Value::number);
    let name = |id: u32| v.rows.iter().find(|r| r.id == id).map_or(Value::Empty, |r| text(&r.name));
    let rows = v.rows.iter().map(|r| vec![text(&r.name), text(&r.path), Value::number(r.depth as f64), name(r.parent), if r.qty > 0.0 { Value::number(r.qty) } else { Value::Empty }, text(&r.unit), o(r.from), o(r.to),
        Value::number(r.tasks as f64), day(r.start), day(r.finish.map(|f| (f - 1).max(0))), o(r.pct)]).collect();
    let t = &LOC_TABLES[0];
    let r = Rows { names: t.2.iter().map(|x| x.1.to_string()).collect(), dates: vec![], rows };
    let mut sh = sheet(&r, &format!("_{}", t.0));
    sh.tables.push(table(17, t.0, r.names.clone(), r.rows.len() as u32));
    wb.sheets.push(Arc::new(sh));
}

/// The 4D link's objects (once the plan has a plant model): one row per object of the model with its
/// first task, its role and how it was found, and its state on the status date (Model4D[…], table id 18).
pub const MODEL4D_TABLES: [RegTable; 1] = [("Model4D", "Every object of the linked plant model: its tag, type, kind, area and line, the task that builds it, its role, how it was linked and its state on the status date", &[("tag", "Tag"), ("type", "Type"), ("kind", "Kind"),
    ("area", "Area"), ("line", "Line"), ("tasks", "Tasks"), ("task", "Task"), ("role", "Role"), ("how", "Linked by"), ("state", "State"), ("pct", "% complete")])];

/// Whether a sheet of the plan reads the Model4D table (it is worked out only then: a model may have many objects).
pub fn reads_model4d(p: &Project) -> bool { p.model4d.model.is_some() && p.sheets.iter().any(|s| s.cells.values().any(|v| v.starts_with('=') && v.to_ascii_lowercase().contains("model4d["))) }

fn model4d_tables(c: &Calc, wb: &mut Workbook) {
    let r = crate::link4d::resolve(c.p);
    let st = crate::link4d::states(c, &r, c.p.status.unwrap_or(c.today), false);
    let objs = c.p.model4d.model.as_ref().map_or(&[][..], |m| &m.objects[..]);
    let rows = objs.iter().zip(&r.of).zip(&st).map(|((o, ls), (state, pct))| {
        let first = ls.first();
        vec![text(&o.tag), text(&o.ty), text(&o.kind), text(&o.area), text(&o.line), Value::number(ls.len() as f64), first.map_or(Value::Empty, |x| text(&c.p.tasks[x.0].name)),
            first.map_or(Value::Empty, |x| text(x.1.name())), first.map_or(Value::Empty, |x| text(match x.2 { crate::link4d::How::Uid => "uid", crate::link4d::How::Tag => "tag", crate::link4d::How::Rule => "rule" })),
            if ls.is_empty() { Value::Empty } else { text(state.name()) }, if ls.is_empty() { Value::Empty } else { Value::number(*pct) }]
    }).collect();
    let t = &MODEL4D_TABLES[0];
    let r = Rows { names: t.2.iter().map(|x| x.1.to_string()).collect(), dates: vec![], rows };
    let mut sh = sheet(&r, &format!("_{}", t.0));
    sh.tables.push(table(18, t.0, r.names.clone(), r.rows.len() as u32));
    wb.sheets.push(Arc::new(sh));
}

/// Whether a sheet of the plan reads the Figures table (it is worked out only then).
pub fn reads_figures(p: &Project) -> bool { p.sheets.iter().any(|s| s.cells.values().any(|v| v.starts_with('=') && v.to_ascii_lowercase().contains("figures["))) }

fn figure_tables(c: &Calc, wb: &mut Workbook) {
    let rows = crate::figures::of(c).figs.iter().map(|f| {
        let (name, unit, _) = crate::figures::def(&f.key).unwrap_or(("", "", 0));
        let v = match (f.value, unit) { (Some(v), "date") => Value::number(v + EPOCH), (Some(v), _) => Value::number(v), _ => Value::Empty };
        vec![text(&f.key), text(name), v, text(&f.text), text(unit)]
    }).collect();
    let t = &FIGURE_TABLES[0];
    let r = Rows { names: t.2.iter().map(|x| x.1.to_string()).collect(), dates: vec![], rows };
    let mut sh = sheet(&r, &format!("_{}", t.0));
    sh.tables.push(table(16, t.0, r.names.clone(), r.rows.len() as u32));
    wb.sheets.push(Arc::new(sh));
}

fn date(d: Option<NaiveDate>) -> Value {
    d.map_or(Value::Empty, |d| Value::number((d - NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default()).num_days() as f64 + EPOCH))
}
fn text(s: &str) -> Value { if s.is_empty() { Value::Empty } else { Value::text(s) } }
fn num(v: Option<i64>) -> Value { v.map_or(Value::Empty, |x| Value::number(x as f64)) }

/// An own column's value as the sheets read it: a number or a date when the column holds one.
fn own_value(cols: &[OwnCol], own: &BTreeMap<String, String>, name: &str) -> Value {
    let v = own.get(name).map(String::as_str).unwrap_or("");
    match cols.iter().find(|c| c.name == name).map(|c| c.kind.as_str()) {
        Some("number") => v.trim().parse::<f64>().map_or(text(v), Value::number),
        Some("date") => NaiveDate::parse_from_str(v.trim(), "%Y-%m-%d").map_or(text(v), |d| date(Some(d))),
        _ => text(v),
    }
}

/// One document's value in a column.
fn doc_value(c: &Calc, o: &RegOut, k: usize, key: &str) -> Value {
    let (r, d) = (&c.p.documents, &c.p.documents.docs[k]);
    let Some(x) = o.docs.get(k) else { return Value::Empty };
    let cls = o.classes.get((d.class.max(1) as usize).saturating_sub(1)).cloned().unwrap_or_default();
    match key.trim_start_matches("d:") {
        "number" => text(&d.number), "title" => text(&d.title), "vendor" => text(&d.vendor), "package" => text(&d.package), "disc" => text(&d.disc), "kind" => text(&d.kind),
        "class" => text(&cls), "state" => text(if d.state.is_empty() { "Active" } else { &d.state }), "key" => Value::Bool(d.key),
        "offset" => d.offset.map_or(Value::Empty, Value::number), "first_planned" => date(x.planned.first().copied().flatten()), "first_sent" => date(x.actual.first().copied().flatten()),
        "subs" => Value::number(x.subs as f64), "rev" => text(&x.rev), "purpose" => text(&x.purpose), "sent" => date(x.sent), "due" => date(x.due), "returned" => date(x.returned),
        "code" => text(&x.code), "status" => text(&x.status), "earned" => Value::number(x.earned), "planned" => Value::number(x.planned_pct),
        "client_late" => Value::number(x.client_late as f64), "final" => date(x.finish), "task" => text(&x.task_name), "remarks" => text(&d.remarks),
        own => own_value(&r.columns, &d.own, own),
    }
}

/// One order's value in a column.
fn order_value(c: &Calc, o: &ProcOut, k: usize, key: &str) -> Value {
    let (r, it) = (&c.p.procurement, &c.p.procurement.items[k]);
    let Some(x) = o.items.get(k) else { return Value::Empty };
    let k5 = |s: &str| s[1..].parse::<usize>().ok().filter(|i| *i < 5);
    match key.trim_start_matches("d:") {
        "tag" => text(&it.tag), "name" => text(&it.name), "vendor" => text(&it.vendor), "origin" => text(&it.origin), "po_no" => text(&it.po_no), "value" => Value::number(it.value),
        "state" => text(if it.state.is_empty() { "Active" } else { &it.state }), "long_lead" => Value::Bool(it.long_lead), "mfg" => Value::number(it.mfg_pct),
        "promised" => date(it.promised), "forecast" => date(x.forecast), "var" => num(x.var), "required" => date(x.required), "float" => num(x.float), "rag" => text(&x.rag),
        "status" => text(&x.status), "next" => text(&x.next), "next_date" => date(x.next_date), "days_late" => Value::number(x.days_late as f64),
        "earned" => Value::number(x.earned), "planned" => Value::number(x.planned_pct), "task" => text(&x.task_name), "need" => text(&x.need_name),
        "docs" => if x.docs > 0 { text(&format!("{}/{}", x.docs_ok, x.docs)) } else { Value::Empty }, "remarks" => text(&it.remarks),
        s if s.len() == 2 && s.starts_with('p') && k5(s).is_some() => date(x.planned[k5(s).unwrap_or(0)]),
        s if s.len() == 2 && s.starts_with('a') && k5(s).is_some() => date(x.actual[k5(s).unwrap_or(0)]),
        own => own_value(&r.columns, &it.own, own),
    }
}

/// A register as rows of values: the standard columns, then the own ones (formula columns as
/// worked out in `own`, when given).
struct Rows { names: Vec<String>, dates: Vec<bool>, rows: Vec<Vec<Value>> }
fn rows(std: &[(&str, &str)], cols: &[OwnCol], n: usize, value: impl Fn(usize, &str) -> Value, own: impl Fn(usize, usize) -> Option<String>) -> Rows {
    let mut names: Vec<String> = std.iter().map(|x| x.1.to_string()).collect();
    names.extend(cols.iter().map(|c| c.name.clone()));
    let mut dates: Vec<bool> = std.iter().map(|x| x.0.starts_with("d:")).collect();
    dates.extend(cols.iter().map(|c| c.kind == "date"));
    let rows = (0..n).map(|k| {
        let mut v: Vec<Value> = std.iter().map(|(key, _)| value(k, key)).collect();
        v.extend(cols.iter().enumerate().map(|(i, c)| if c.kind == "formula" { own(k, i).map_or(Value::Empty, |s| s.parse::<f64>().map_or_else(|_| text(&s), Value::number)) } else { value(k, &c.name) }));
        v
    }).collect();
    Rows { names, dates, rows }
}
fn sheet(t: &Rows, name: &str) -> Sheet {
    let mut sh = Sheet::new(name);
    for (j, n) in t.names.iter().enumerate() { sh.set_value(CellRef::new(0, j as u32), Value::text(n.as_str())) }
    for (k, r) in t.rows.iter().enumerate() { for (j, v) in r.iter().enumerate() { sh.set_value(CellRef::new(k as u32 + 1, j as u32), v.clone()) } }
    sh
}

/// The register's own formula columns, per row: what each shows. `[Column]` reads that column of
/// the same row; a result that moves with the dates it reads is shown as a date.
fn own_eval(c: &Calc, t: &Rows, cols: &[OwnCol]) -> Vec<Vec<String>> {
    let base = t.names.len() - cols.len();
    let f: Vec<(usize, &OwnCol)> = cols.iter().enumerate().filter(|(_, x)| x.kind == "formula").collect();
    let mut out = vec![vec![String::new(); cols.len()]; t.rows.len()];
    if f.is_empty() || t.rows.is_empty() { return out }
    // Twice: as it is, and with every date column 1000 days later; a result 1000 days later is a date.
    let run = |shift: f64| -> Vec<Vec<Value>> {
        let mut sh = sheet(t, "R");
        if shift != 0.0 {
            for (j, _) in t.dates.iter().enumerate().filter(|(_, d)| **d) {
                for k in 0..t.rows.len() {
                    let at = CellRef::new(k as u32 + 1, j as u32);
                    if let Value::Number(n) = sh.value(at) { sh.set_value(at, Value::number(n + shift)) }
                }
            }
        }
        for &(i, x) in &f {
            let tr = translate(&x.formula, |name| t.names.iter().position(|n| n.eq_ignore_ascii_case(name.trim())).map(|j| format!("{}{{ROW}}", col_name(j as u32))));
            for k in 0..t.rows.len() {
                let cell = match &tr { Ok(s) => formula_cell(&format!("={}", s.replace("{ROW}", &(k + 2).to_string())), &c.fmt), Err(_) => Cell::value(Value::Error(gridcraft_core::CellError::Name)) };
                sh.set_cell(CellRef::new(k as u32 + 1, (base + i) as u32), cell);
            }
        }
        let mut wb = Workbook::new();
        wb.sheets[0] = Arc::new(sh);
        gridcraft_calc::Calc::new().recalc_all(&mut wb);
        let sh = &wb.sheets[0];
        (0..t.rows.len()).map(|k| f.iter().map(|&(i, _)| sh.value(CellRef::new(k as u32 + 1, (base + i) as u32))).collect()).collect()
    };
    let (a, b) = (run(0.0), run(1000.0));
    for k in 0..t.rows.len() {
        for (n, &(i, _)) in f.iter().enumerate() {
            // A date: it moves with the dates it reads and is itself a date serial (a count of days such
            // as [Review due]-TODAY() moves too, but is small); or it reads no date but is built from
            // TODAY() or DATE() and lands in this century.
            let made = f.iter().find(|x| x.0 == i).is_some_and(|x| { let u = x.1.formula.to_uppercase(); u.contains("TODAY(") || u.contains("DATE(") });
            let serial = |x: f64| (36526.0..73051.0).contains(&x);
            out[k][i] = match (&a[k][n], &b[k][n]) {
                (Value::Number(x), Value::Number(y)) if serial(*x) && ((y - x - 1000.0).abs() < 1e-6 || ((y - x).abs() < 1e-6 && made)) => {
                    let d = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default() + chrono::Duration::days((x - EPOCH).floor() as i64);
                    d.format(&c.fmt).to_string()
                }
                (Value::Number(x), _) => { let s = format!("{:.4}", x); s.trim_end_matches('0').trim_end_matches('.').to_string() }
                (v, _) => v.display(),
            };
        }
    }
    out
}

fn doc_rows(c: &Calc, o: &RegOut, own: bool) -> Rows {
    let r = &c.p.documents;
    rows(&DOC_COLS, &r.columns, r.docs.len(), |k, key| doc_value(c, o, k, key), |k, i| own.then(|| o.docs.get(k).and_then(|x| x.own.get(i)).cloned()).flatten())
}
fn order_rows(c: &Calc, o: &ProcOut, own: bool) -> Rows {
    let r = &c.p.procurement;
    rows(&ORDER_COLS, &r.columns, r.items.len(), |k, key| order_value(c, o, k, key), |k, i| own.then(|| o.items.get(k).and_then(|x| x.own.get(i)).cloned()).flatten())
}

/// The Document Register's own formula columns, per document.
pub fn own_formulas(c: &Calc, o: &RegOut) -> Vec<Vec<String>> { own_eval(c, &doc_rows(c, o, false), &c.p.documents.columns) }
/// The Procurement Register's own formula columns, per order.
pub fn order_formulas(c: &Calc, o: &ProcOut) -> Vec<Vec<String>> { own_eval(c, &order_rows(c, o, false), &c.p.procurement.columns) }

/// One row of a Contract Register table: the row's own fields (by its JSON) and what the app works out.
fn contract_row(cols: &[(&str, &str)], item: &serde_json::Value, o: Option<&crate::contract::RowOut>, extra: impl Fn(&str) -> Option<Value>) -> Vec<Value> {
    cols.iter().map(|(key, _)| {
        let k = key.trim_start_matches("d:");
        if let Some(v) = extra(k) { return v }
        match k {
            "due" => date(o.and_then(|x| x.due)), "left" => num(o.and_then(|x| x.left)), "status" if o.is_some() => text(o.map_or("", |x| x.status.as_str())),
            _ => match &item[k] {
                serde_json::Value::String(s) if key.starts_with("d:") => date(NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()),
                serde_json::Value::String(s) => text(s),
                serde_json::Value::Number(n) => n.as_f64().map_or(Value::Empty, Value::number),
                _ => Value::Empty,
            },
        }
    }).collect()
}

/// Adds the registers' sheets and tables to a workbook (for the registers that have rows).
pub fn add_tables(c: &Calc, wb: &mut Workbook) {
    let p = c.p;
    let k = &p.contract;
    if !(k.variations.is_empty() && k.notices.is_empty() && k.guarantees.is_empty() && k.invoices.is_empty() && k.obligations.is_empty()) {
        let o = crate::contract::status(c);
        fn js<T: serde::Serialize>(v: &[T]) -> Vec<serde_json::Value> { v.iter().map(|x| serde_json::to_value(x).unwrap_or_default()).collect() }
        let pay = |id: u32| k.payments.iter().find(|x| x.id == id).map(|x| text(&x.name));
        let lists: [(Vec<serde_json::Value>, &[crate::contract::RowOut]); 5] = [
            (js(&k.variations), &[]), (js(&k.notices), &o.notices), (js(&k.guarantees), &o.guarantees),
            (js(&k.invoices), &o.invoices), (js(&k.obligations), &o.obligations),
        ];
        for (n, ((name, _, cols), (items, outs))) in CONTRACT_TABLES.iter().zip(lists.iter()).enumerate() {
            let t = Rows { names: cols.iter().map(|x| x.1.to_string()).collect(), dates: vec![], rows: items.iter().enumerate().map(|(i, it)| contract_row(cols, it, outs.get(i), |key| match (n, key) {
                (3, "payment") => Some(pay(it["payment"].as_u64().unwrap_or(0) as u32).unwrap_or(Value::Empty)),
                _ => None,
            })).collect() };
            let mut sh = sheet(&t, &format!("_{name}"));
            sh.tables.push(table(7 + n as u32, name, t.names.clone(), items.len() as u32));
            wb.sheets.push(Arc::new(sh));
        }
    }
    if !p.budget.is_empty() { budget_tables(c, wb) }
    if !p.issues.items.is_empty() { issue_tables(c, wb) }
    if reads_figures(p) { figure_tables(c, wb) }
    if !p.locations.list.is_empty() { loc_tables(c, wb) }
    if reads_model4d(p) { model4d_tables(c, wb) }
    if !p.documents.docs.is_empty() {
        let o = crate::docreg::status(c);
        let t = doc_rows(c, &o, true);
        let mut sh = sheet(&t, "_Documents");
        sh.tables.push(table(3, "Documents", t.names.clone(), p.documents.docs.len() as u32));
        wb.sheets.push(Arc::new(sh));
        let r = &p.documents;
        let log = Rows { names: LOG_COLS.iter().map(|x| x.1.to_string()).collect(), dates: vec![], rows: r.log.iter().map(|s| {
            let k = r.docs.iter().position(|d| d.id == s.doc);
            let x = o.subs.iter().find(|x| x.id == s.id);
            LOG_COLS.iter().map(|(key, _)| match key.trim_start_matches("d:") {
                "number" | "title" | "vendor" | "class" => k.map_or(Value::Empty, |k| doc_value(c, &o, k, key)),
                "rev" => text(&s.rev), "purpose" => text(&s.purpose), "transmittal" => text(&s.transmittal), "sent" => date(s.sent),
                "due" => date(x.and_then(|x| x.due)), "ret_transmittal" => text(&s.ret_transmittal), "returned" => date(s.returned), "code" => text(&s.code), "crs" => text(&s.crs),
                "days" => x.map_or(Value::Empty, |x| Value::number(x.days as f64)), "late" => x.map_or(Value::Empty, |x| Value::number(x.late as f64)),
                "state" => x.map_or(Value::Empty, |x| text(&x.state)), _ => Value::Bool(x.is_some_and(|x| x.accepted)),
            }).collect()
        }).collect() };
        let mut lg = sheet(&log, "_Transmittals");
        lg.tables.push(table(4, "Transmittals", log.names.clone(), r.log.len() as u32));
        wb.sheets.push(Arc::new(lg));
    }
    if !p.procurement.items.is_empty() {
        let o = crate::procure::status(c);
        let t = order_rows(c, &o, true);
        let mut sh = sheet(&t, "_Orders");
        sh.tables.push(table(5, "Orders", t.names.clone(), p.procurement.items.len() as u32));
        wb.sheets.push(Arc::new(sh));
        let notes = Rows { names: NOTE_COLS.iter().map(|x| x.1.to_string()).collect(), dates: vec![], rows: p.procurement.items.iter().flat_map(|it| it.log.iter().map(move |n| {
            vec![text(&it.tag), text(&it.name), date(n.date), text(&n.note), text(&n.by)]
        })).collect() };
        let n = notes.rows.len() as u32;
        let mut ns = sheet(&notes, "_Expediting");
        ns.tables.push(table(6, "Expediting", notes.names.clone(), n));
        wb.sheets.push(Arc::new(ns));
    }
}

fn budget_tables(c: &Calc, wb: &mut Workbook) {
    use crate::budget::{funding_view, view, Row};
    let o = view(c);
    let n = |v: f64| Value::number(v);
    let own = |r: &Row, kind: &str| -> Vec<Value> {
        vec![text(kind), text(&r.wbs), text(&r.id), text(&r.name), text(&r.code), n(r.original), n(r.approved), n(r.current), n(r.pending), n(r.bac), n(r.eac), n(r.ac), n(r.committed), n(r.var), n(r.var_bl)]
    };
    let mut rows: Vec<Vec<Value>> = o.own_rows.iter().map(|r| own(r, "Account")).collect(); // i18n
    rows.extend([own(&o.contingency, "Contingency"), own(&o.reserve, "Management reserve"), own(&o.unallocated, "Unallocated")]); // i18n
    let cols = |t: &RegTable| t.2.iter().map(|x| x.1.to_string()).collect::<Vec<String>>();
    let log: Vec<Vec<Value>> = o.changes.iter().map(|x| vec![text(&x.c.number), date(x.c.date), text(&x.c.title), text(&x.c.reason), text(&x.from_name), text(&x.to_name), n(x.c.amount), text(&x.c.status), text(&x.c.by), date(x.decided), text(&x.decided_by)]).collect();
    let f = funding_view(c, crate::period::kind_of(c.p));
    let fund: Vec<Vec<Value>> = (0..f.buckets.len()).map(|j| vec![date(Some(crate::cal::date_of(f.ends[j] * crate::cal::DAY))), n(f.funds[j]), n(f.planned[j]), n(f.forecast[j]), Value::Bool(f.short[j])]).collect();
    for (k, (t, rows)) in BUDGET_TABLES.iter().zip([rows, log, fund]).enumerate() {
        let r = Rows { names: cols(t), dates: vec![], rows };
        let mut sh = sheet(&r, &format!("_{}", t.0));
        sh.tables.push(table(12 + k as u32, t.0, r.names.clone(), r.rows.len() as u32));
        wb.sheets.push(Arc::new(sh));
    }
}

fn issue_tables(c: &Calc, wb: &mut Workbook) {
    // From the register as the last check left it (no rule is evaluated here): the value at that check.
    let (rs, day) = (crate::issues::rules(c.p), c.as_of());
    let o = |x: Option<f64>| x.map_or(Value::Empty, Value::number);
    let rows: Vec<Vec<Value>> = c.p.issues.items.iter().map(|x| { let rule = rs.iter().find(|r| r.id == x.rule && x.rule != 0).map_or("Added by hand".to_string(), crate::issues::rule_name); // i18n
        vec![text(&x.number), text(&x.title), text(&x.subject_name), text(&rule), text(&x.severity), text(&x.owner), text(&x.status),
        date(x.raised), date(x.due), o(x.value), o(x.limit), o(if x.cleared.is_none() { x.last } else { None }), date(x.cleared), Value::number(x.notes.len() as f64), Value::Bool(x.open() && x.due.is_some_and(|d| d < day))] }).collect();
    let t = &ISSUE_TABLES[0];
    let r = Rows { names: t.2.iter().map(|x| x.1.to_string()).collect(), dates: vec![], rows };
    let mut sh = sheet(&r, &format!("_{}", t.0));
    sh.tables.push(table(15, t.0, r.names.clone(), r.rows.len() as u32));
    wb.sheets.push(Arc::new(sh));
}

/// Tidies what both registers share: lists named, without repeats and holding every value the rows
/// use (`used(field)`), own columns of a known kind, and words only for known status keys.
pub fn tidy(lists: &mut Vec<RegList>, columns: &mut Vec<OwnCol>, words: &mut BTreeMap<String, String>, keys: &[(&str, &str)], used: impl Fn(&str) -> Vec<String>) {
    let t = |s: &mut String, n: usize| { if s.chars().count() > n { *s = s.chars().take(n).collect() } };
    lists.truncate(40);
    for l in lists.iter_mut() {
        t(&mut l.name, 60); t(&mut l.field, 60);
        let mut seen = std::collections::HashSet::new();
        l.items.retain(|i| !i.value.trim().is_empty() && seen.insert(i.value.trim().to_lowercase()));
        l.items.truncate(2000);
        for i in &mut l.items { t(&mut i.value, 120); t(&mut i.label, 200); }
        for v in used(&l.field) {
            let v = v.trim();
            if !v.is_empty() && !l.items.iter().any(|i| i.value.trim().eq_ignore_ascii_case(v)) && l.items.len() < 2000 { l.items.push(ListItem { value: v.into(), ..Default::default() }) }
        }
    }
    columns.retain(|c| !c.name.trim().is_empty());
    columns.truncate(40);
    for c in columns.iter_mut() { t(&mut c.name, 60); t(&mut c.formula, 2000); if !["text", "number", "date", "list", "formula"].contains(&c.kind.as_str()) { c.kind = "text".into() } }
    words.retain(|k, v| keys.iter().any(|x| x.0 == k) && !v.trim().is_empty());
    for v in words.values_mut() { t(v, 80) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Doc, Op};

    #[test]
    fn documents_and_transmittals_in_sheet_formulas_and_own_columns() {
        let d = |m, day| NaiveDate::from_ymd_opt(2026, m, day).unwrap();
        let mut doc = Doc::new(crate::templates::build(&crate::templates::TEMPLATES[0], d(11, 2)));
        let mut r = doc.p.documents.clone();
        let vd = |id: u32, n: &str, v: &str, off: f64| VDoc { id, number: n.into(), title: format!("Doc {n}"), vendor: v.into(), class: 1, offset: Some(off), weight: 1.0, progress: true, ..Default::default() };
        r.docs = vec![vd(1, "D-1", "North", 1.0), vd(2, "D-2", "North", 2.0), vd(3, "D-3", "South", 3.0)];
        r.docs[2].state = "Deleted".into();
        r.log = vec![Submission { id: 1, doc: 1, rev: "A".into(), purpose: "ICR".into(), sent: Some(d(11, 9)), returned: Some(d(11, 20)), code: "Code 3".into(), ..Default::default() }];
        r.columns = vec![OwnCol { name: "Area".into(), kind: "text".into(), formula: String::new() }, OwnCol { name: "Chase on".into(), kind: "formula".into(), formula: "=[Review due]+2".into() },
            OwnCol { name: "Left".into(), kind: "formula".into(), formula: "=[Review due]-[Sent]".into() }];
        r.docs[0].own.insert("Area".into(), "Unit 1".into());
        doc.apply(Op::Documents { r: Box::new(r) }, "%Y-%m-%d").unwrap();
        let c = Calc::new(&doc.p, "%Y-%m-%d", d(11, 25));
        let o = crate::docreg::status(&c);
        assert_eq!(o.docs[0].own, ["Unit 1", "2026-11-25", "14"], "a date column plus days is a date; a date minus a date is days");
        assert_eq!(o.docs[2].status, "Not counted", "a deleted document is left out");
        let mut sd = SheetData { name: "S".into(), ..Default::default() };
        for (a, f) in [("A1", "=COUNTIFS(Documents[Vendor],\"North\")"), ("A2", "=COUNTIF(Transmittals[Code],\"Code 3\")"), ("A3", "=INDEX(Documents[Area],1)"), ("A4", "=SUM(Documents[Submissions])")] { sd.cells.insert(a.into(), f.into()); }
        doc.p.sheets.push(sd);
        let c = Calc::new(&doc.p, "%Y-%m-%d", d(11, 25));
        let v = crate::sheet::sheet_view(&c, doc.p.sheets.len() - 1).unwrap();
        let at = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
        assert_eq!((at("A1"), at("A2"), at("A3"), at("A4")), ("2".into(), "1".into(), "Unit 1".into(), "1".into()));
    }

    /// The Procurement Register: states, own columns (a formula per order), the client's words, and
    /// Variations[…], Notices[…], Invoices[…] in sheet formulas.
    #[test]
    fn the_contract_register_in_sheet_formulas() {
        let mut p = Project::new("K", NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        p.contract.variations = vec![Variation { id: 1, no: "VO-1".into(), status: "Approved".into(), approved: 100.0, ..Default::default() }, Variation { id: 2, no: "VO-2".into(), status: "Submitted".into(), claimed: 40.0, ..Default::default() }];
        p.contract.notices = vec![Notice { id: 1, no: "N1".into(), event_date: NaiveDate::from_ymd_opt(2026, 11, 1), days: 10, ..Default::default() }];
        p.contract.payments = vec![Payment { id: 4, name: "Advance".into(), ..Default::default() }];
        p.contract.invoices = vec![Invoice { id: 1, no: "I1".into(), payment: 4, amount: 250.0, ..Default::default() }];
        let mut sd = SheetData { name: "S".into(), ..Default::default() };
        for (a, f) in [("A1", "=SUMIFS(Variations[Approved],Variations[Status],\"Approved\")"), ("A2", "=INDEX(Notices[Due by],1)-DATE(2026,11,11)"), ("A3", "=INDEX(Invoices[Payment],1)"), ("A4", "=COUNTA(Variations[VO No.])")] { sd.cells.insert(a.into(), f.into()); }
        p.sheets.push(sd);
        let c = Calc::new(&p, "%Y-%m-%d", NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());
        let v = crate::sheet::sheet_view(&c, p.sheets.len() - 1).unwrap();
        let at = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
        assert_eq!((at("A1"), at("A2"), at("A3"), at("A4")), ("100".into(), "0".into(), "Advance".into(), "2".into()));
    }

    /// BudgetAccounts[…], BudgetChanges[…] and Funding[…] in sheet formulas: the accounts add up.
    #[test]
    fn the_budget_in_sheet_formulas() {
        use crate::budget::{Account, Change, CONTINGENCY};
        let mut p = Project::new("B", NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        for (n, lv) in [("Phase", 0), ("Work", 1), ("Other", 1)] { let mut t = p.new_task(n, lv, if lv == 1 { 2400 } else { 0 }); t.fixed_cost = 100.0; p.tasks.push(t); }
        let (ph, wk) = (p.tasks[0].uid, p.tasks[1].uid);
        p.budget.accounts = vec![Account { task: ph, original: 300.0, code: "CA".into() }, Account { task: wk, original: 120.0, code: String::new() }, Account { task: CONTINGENCY, original: 50.0, code: String::new() }];
        p.budget.changes = vec![Change { id: 1, number: "BC-001".into(), from: CONTINGENCY, to: wk, amount: 20.0, status: "Approved".into(), ..Default::default() }, Change { id: 2, number: "BC-002".into(), to: ph, amount: 5.0, status: "Draft".into(), ..Default::default() }];
        p.budget.accounts.sort_by_key(|a| a.task);
        let mut sd = SheetData { name: "S".into(), ..Default::default() };
        for (a, f) in [("A1", "=SUMIFS(BudgetAccounts[Current budget],BudgetAccounts[Type],\"Account\")"), ("A2", "=SUM(BudgetAccounts[Forecast (EAC)])"), ("A3", "=COUNTIF(BudgetChanges[Status],\"Approved\")"), ("A4", "=INDEX(BudgetAccounts[Current budget],MATCH(\"Contingency\",BudgetAccounts[Type],0))"), ("A5", "=ROWS(Funding[Short])>0")] { sd.cells.insert(a.into(), f.into()); }
        p.sheets.push(sd);
        let c = Calc::new(&p, "%Y-%m-%d", NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());
        let v = crate::sheet::sheet_view(&c, p.sheets.len() - 1).unwrap();
        let at = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
        assert_eq!((at("A1"), at("A2"), at("A3"), at("A4"), at("A5")), ("440".into(), "200".into(), "1".into(), "30".into(), "TRUE".into()));
    }

    /// Issues[…] in sheet formulas: count the open ones by severity.
    #[test]
    fn the_issues_in_sheet_formulas() {
        use crate::issues::Issue;
        let mut p = Project::new("I", NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        for (t, sev) in [("A", "High"), ("B", "High"), ("C", "Low")] { crate::issues::put(&mut p, Issue { title: t.into(), severity: sev.into(), due: NaiveDate::from_ymd_opt(2026, 11, 10), ..Default::default() }, NaiveDate::from_ymd_opt(2026, 11, 3)).unwrap(); }
        crate::issues::status(&mut p, 2, "Closed", "PM", None, "").unwrap();
        let mut sd = SheetData { name: "S".into(), ..Default::default() };
        for (a, f) in [("A1", "=COUNTIFS(Issues[Severity],\"High\",Issues[Status],\"Open\")"), ("A2", "=ROWS(Issues[Issue])"), ("A3", "=COUNTIF(Issues[Overdue],TRUE)"), ("A4", "=INDEX(Issues[Issue],3)")] { sd.cells.insert(a.into(), f.into()); }
        p.sheets.push(sd);
        let c = Calc::new(&p, "%Y-%m-%d", NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());
        let v = crate::sheet::sheet_view(&c, p.sheets.len() - 1).unwrap();
        let at = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
        assert_eq!((at("A1"), at("A2"), at("A3"), at("A4")), ("1".into(), "3".into(), "2".into(), "IS-003".into()));
        assert!(crate::sheetedit::reads_plan("=COUNT(Issues[Value raised])"));
    }

    /// Orders[…] / Expediting[…] in sheet formulas.
    #[test]
    fn orders_in_sheet_formulas_states_words_and_own_columns() {
        let d = |m, day| NaiveDate::from_ymd_opt(2026, m, day).unwrap();
        let mut doc = Doc::new(crate::templates::build(&crate::templates::TEMPLATES[0], d(11, 2)));
        let mut r = doc.p.procurement.clone();
        let it = |id: u32, tag: &str, v: &str| PItem { id, tag: tag.into(), name: format!("Order {tag}"), vendor: v.into(), value: 100.0, manual_w: 1.0,
            planned: [Some(d(11, 2)), Some(d(11, 16)), Some(d(12, 1)), None, Some(d(12, 31))], ..Default::default() };
        r.items = vec![it(1, "1.1", "Forge Co"), it(2, "1.2", "Forge Co"), it(3, "1.3", "Cast Ltd")];
        r.items[0].actual[0] = Some(d(11, 3));
        r.items[0].actual[1] = Some(d(11, 18));
        r.items[0].log.push(Expedite { date: Some(d(11, 20)), note: "Chased the forgings".into(), by: "EM".into() });
        r.items[2].state = "Cancelled".into();
        r.words.insert("po".into(), "PO issued".into());
        r.columns = vec![OwnCol { name: "Inspector".into(), kind: "list".into(), formula: String::new() }, OwnCol { name: "Chase".into(), kind: "formula".into(), formula: "=[Delivery planned]-14".into() }];
        r.items[0].own.insert("Inspector".into(), "TPI A".into());
        doc.apply(Op::Procurement { r: Box::new(r) }, "%Y-%m-%d").unwrap();
        let p = &doc.p.procurement;
        assert!(p.list("vendor").is_some_and(|l| l.items.len() == 2) && p.list("Inspector").is_none(), "the sub-vendors used join their list (a list column's list comes from the window)");
        let c = Calc::new(&doc.p, "%Y-%m-%d", d(11, 25));
        let o = crate::procure::status(&c);
        assert_eq!((o.items[0].status.as_str(), o.items[0].skey.as_str()), ("PO issued", "po"), "the client's words for a status");
        assert_eq!((o.items[2].skey.as_str(), o.items[2].weight), ("off", 0.0), "a cancelled order is left out of progress");
        assert_eq!(o.items[0].own, ["TPI A", "2026-12-17"], "a formula column per order: a date less 14 days is a date");
        let mut sd = SheetData { name: "S".into(), ..Default::default() };
        for (a, f) in [("A1", "=COUNTIFS(Orders[Sub-vendor],\"Forge Co\")"), ("A2", "=COUNTA(Orders[PO placed])"), ("A3", "=INDEX(Expediting[Note],1)"), ("A4", "=INDEX(Orders[Inspector],1)")] { sd.cells.insert(a.into(), f.into()); }
        doc.p.sheets.push(sd);
        let c = Calc::new(&doc.p, "%Y-%m-%d", d(11, 25));
        let v = crate::sheet::sheet_view(&c, doc.p.sheets.len() - 1).unwrap();
        let at = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
        assert_eq!((at("A1"), at("A2"), at("A3"), at("A4")), ("2".into(), "1".into(), "Chased the forgings".into(), "TPI A".into()));
    }
}
