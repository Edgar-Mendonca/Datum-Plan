//! Starter sheets: a ready-made sheet built from the plan, offered when a plan has no sheets yet
//! (Weekly report, Procurement tracker, Cost report, 3-week look-ahead). Every figure is a formula
//! that reads the plan by name (`Tasks[Finish]`, `ProjectFinish`, `Orders[…]`), so the sheet stays
//! live: nothing is copied out of the plan.
use crate::model::{CondRule, Project, SheetData, SheetPage, Validation};

/// The starters: key and the sheet's name.
pub const STARTERS: [(&str, &str); 4] = [("weekly", "Weekly report"), ("procurement", "Procurement tracker"), ("cost", "Cost report"), ("lookahead", "3-week look-ahead")];

/// The style of the sheet title, of section headings and of a table's heading row.
const TITLE: &str = "b;z:16;c:#0C1A2B";
const SECTION: &str = "b;c:#0B5CAD;bb:thin #0B5CAD";
const HEAD: &str = "b;c:#FFFFFF;f:#0B5CAD";
/// The reporting day: the status date, or today when none is set.
/// A section of the weekly report: title, the rows' condition, headings, the columns and their formats.
type Section<'a> = (&'a str, &'a str, &'a [&'a str], &'a str, &'a [&'a str]);
const DAY: &str = "=IF(ISNUMBER(StatusDate),StatusDate,TODAY())";

/// A sheet being written: cells, formats, styles and column widths.
struct W(SheetData);
impl W {
    fn new(name: String) -> Self { W(SheetData { name, ..Default::default() }) }
    fn put(&mut self, a1: &str, v: &str) -> &mut Self { self.0.cells.insert(a1.into(), v.into()); self }
    fn fmt(&mut self, a1: &str, f: &str) -> &mut Self { self.0.fmt.insert(a1.into(), f.into()); self }
    fn style(&mut self, a1: &str, s: &str) -> &mut Self { self.0.style.insert(a1.into(), s.into()); self }
    /// Label in column `l`, value in the next column (formatted `f`), on row `r` (1-based).
    fn fact(&mut self, r: usize, l: char, label: &str, v: &str, f: &str) {
        let v_col = (l as u8 + 1) as char;
        self.put(&format!("{l}{r}"), label).put(&format!("{v_col}{r}"), v);
        if !f.is_empty() { self.fmt(&format!("{v_col}{r}"), f); }
    }
    /// A heading row: one heading per column from column A, in the table style.
    fn heads(&mut self, r: usize, from: char, hs: &[&str]) {
        for (j, h) in hs.iter().enumerate() { let a = format!("{}{r}", (from as u8 + j as u8) as char); self.put(&a, h).style(&a, HEAD); }
    }
    /// Formats `f` down column `c` for `n` rows from row `r`.
    fn fmt_down(&mut self, c: char, r: usize, n: usize, f: &str) { for i in 0..n { self.fmt(&format!("{c}{}", r + i), f); } }
    fn widths(&mut self, w: &[(u32, u16)]) { self.0.widths.extend(w.iter().copied()); }
}

/// A starter sheet of kind `kind` for plan `p`, named so it does not clash with the plan's sheets.
pub fn starter(kind: &str, p: &Project) -> Option<SheetData> {
    let base = STARTERS.iter().find(|s| s.0 == kind)?.1;
    let taken = |n: &str| p.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n));
    let name = (1..).map(|i| if i == 1 { base.to_string() } else { format!("{base} {i}") }).find(|n| !taken(n))?;
    let mut w = W::new(name);
    match kind {
        "weekly" => weekly(&mut w),
        "procurement" => procurement(&mut w, !p.procurement.items.is_empty()),
        "cost" => cost(&mut w),
        _ => lookahead(&mut w),
    }
    Some(w.0)
}

/// Weekly report: the key figures at the status date, then what finished this week, what starts
/// next week and what is late (each list up to 15 rows, with its full count in the heading).
fn weekly(w: &mut W) {
    w.put("A1", "=ProjectName&\" — weekly report\"").style("A1", TITLE);
    w.fact(2, 'A', "Week ending", DAY, "date");
    w.put("A4", "Key figures").style("A4", SECTION).style("B4", SECTION);
    for (i, (l, v, f)) in [("Start", "=ProjectStart", "date"), ("Finish", "=ProjectFinish", "date"), ("Baseline finish", "=BaselineFinish", "date"),
        ("Finish variance (working days)", "=FinishVariance", "0.0"), ("% complete", "=PercentComplete", "0.0\"%\""), ("Planned % complete", "=PlannedPercent", "0.0\"%\""),
        ("SPI", "=SPI", "0.00"), ("CPI", "=CPI", "0.00"), ("Tasks done", "=TasksDone&\" of \"&TaskCount", ""), ("Late tasks", "=TasksLate", "0")].iter().enumerate() {
        w.fact(5 + i, 'A', l, v, f);
    }
    let leaf = "(Tasks[Summary]=FALSE)";
    let sections: [Section; 3] = [
        ("Finished this week", "(Tasks[Actual Finish]>$B$2-7)*(Tasks[Actual Finish]<=$B$2)", &["Task", "Finished", "Resources"], "Tasks[Name],Tasks[Actual Finish],Tasks[Resources]", &["", "date", ""]),
        ("Starting next week", "(Tasks[Start]>$B$2)*(Tasks[Start]<=$B$2+7)", &["Task", "Start", "Finish", "Resources"], "Tasks[Name],Tasks[Start],Tasks[Finish],Tasks[Resources]", &["", "date", "date", ""]),
        ("Late", "(Tasks[Late]=TRUE)", &["Task", "Finish", "% complete"], "Tasks[Name],Tasks[Finish],Tasks[% Complete]", &["", "date", "0\"%\""]),
    ];
    let mut r = 16;
    for (title, cond, heads, cols, fmts) in sections {
        w.put(&format!("A{r}"), &format!("=\"{title} (\"&SUM({cond}*{leaf})&\")\"")).style(&format!("A{r}"), SECTION);
        for c in ['B', 'C', 'D'] { w.style(&format!("{c}{r}"), SECTION); }
        w.heads(r + 1, 'A', heads);
        w.put(&format!("A{}", r + 2), &format!("=TAKE(FILTER(HSTACK({cols}),{cond}*{leaf},\"None\"),15)"));
        for (j, f) in fmts.iter().enumerate() { if !f.is_empty() { w.fmt_down((b'A' + j as u8) as char, r + 2, 15, f); } }
        r += 19;
    }
    w.widths(&[(0, 260), (1, 110), (2, 110), (3, 160)]);
}

/// Procurement tracker: with a Procurement Register, its orders live from `Orders[…]`; without one,
/// a table to fill in, where "Required on site" is the start of the task named in its row.
fn procurement(w: &mut W, register: bool) {
    w.put("A1", "=ProjectName&\" — procurement tracker\"").style("A1", TITLE);
    if register {
        w.put("A2", "Live from the Procurement Register: edit the orders there.");
        w.heads(4, 'A', &["Item", "Order", "Sub-vendor", "PO placed", "Required", "Forecast", "Float", "Status"]);
        w.put("A5", "=FILTER(HSTACK(Orders[Item],Orders[Order],Orders[Sub-vendor],Orders[PO placed],Orders[Required],Orders[Forecast],Orders[Float],Orders[Status]),Orders[Item]<>\"\",\"None\")");
        for c in ['D', 'E', 'F'] { w.fmt_down(c, 5, 60, "date"); }
        w.0.cond.push(CondRule { range: "G5:G64".into(), op: "lt".into(), a: "0".into(), b: String::new(), style: "c:#9C0006;f:#FFC7CE".into() });
        w.widths(&[(0, 90), (1, 220), (2, 150), (3, 100), (4, 100), (5, 100), (6, 70), (7, 120)]);
        return;
    }
    w.put("A2", "Type each order in a row. Name the task that needs it: Required on site is that task's start, read from the plan.");
    w.heads(4, 'A', &["Item", "Description", "Vendor", "Task", "Required on site", "PO date", "Promised", "Delivered", "Status", "Days late"]);
    let n = 40;
    for r in 5..5 + n {
        w.put(&format!("E{r}"), &format!("=IF(D{r}=\"\",\"\",XLOOKUP(D{r},Tasks[Name],Tasks[Start],\"not in the plan\"))"));
        w.put(&format!("J{r}"), &format!("=IF(OR(A{r}=\"\",E{r}=\"\",NOT(ISNUMBER(E{r}))),\"\",MAX(0,IF(H{r}<>\"\",H{r},IF(G{r}<>\"\",G{r},TODAY()))-E{r}))"));
    }
    for c in ['E', 'F', 'G', 'H'] { w.fmt_down(c, 5, n, "date"); }
    w.fmt_down('J', 5, n, "0");
    let last = 4 + n;
    w.0.valid.push(Validation { range: format!("I5:I{last}"), list: ["Not ordered", "Enquiry", "Ordered", "In production", "Shipped", "Delivered"].map(String::from).to_vec(), ..Default::default() });
    w.0.valid.push(Validation { range: format!("D5:D{last}"), src: "=Tasks[Name]".into(), warn: true, ..Default::default() });
    w.0.cond.push(CondRule { range: format!("J5:J{last}"), op: "gt".into(), a: "0".into(), b: String::new(), style: "c:#9C0006;f:#FFC7CE".into() });
    w.0.cond.push(CondRule { range: format!("I5:I{last}"), op: "eq".into(), a: "Delivered".into(), b: String::new(), style: "c:#006100;f:#C6EFCE".into() });
    w.widths(&[(0, 80), (1, 220), (2, 140), (3, 200), (4, 110), (5, 90), (6, 90), (7, 90), (8, 110), (9, 80)]);
    w.0.page = Some(Box::new(SheetPage { orient: "landscape".into(), ..Default::default() }));
}

/// Cost report: budget, earned value and the forecast at completion, then the top-level tasks.
fn cost(w: &mut W) {
    w.put("A1", "=ProjectName&\" — cost report\"").style("A1", TITLE);
    w.fact(2, 'A', "Status date", DAY, "date");
    w.put("A4", "Project").style("A4", SECTION).style("B4", SECTION);
    for (i, (l, v)) in [("Budget at completion (BAC)", "=SUMIFS(Tasks[Baseline Cost],Tasks[Summary],FALSE)"), ("Current cost", "=TotalCost"), ("Planned value (PV)", "=PlannedValue"),
        ("Earned value (EV)", "=EarnedValue"), ("Actual cost (AC)", "=ActualCost"), ("Cost variance (EV − AC)", "=B8-B9"), ("Schedule variance (EV − PV)", "=B8-B7"),
        ("Estimate at completion (BAC / CPI)", "=IFERROR(B5/CPI,B6)"), ("Variance at completion (BAC − EAC)", "=B5-B12")].iter().enumerate() {
        w.fact(5 + i, 'A', l, v, "money");
    }
    w.fact(14, 'A', "CPI", "=CPI", "0.00");
    w.fact(15, 'A', "SPI", "=SPI", "0.00");
    w.put("A17", "By top-level task").style("A17", SECTION);
    for c in ['B', 'C', 'D', 'E', 'F'] { w.style(&format!("{c}17"), SECTION); }
    w.heads(18, 'A', &["Task", "Budget", "Current cost", "Over (+) / under (−)", "Earned value", "Actual cost"]);
    w.put("A19", "=FILTER(HSTACK(Tasks[Name],Tasks[Baseline Cost],Tasks[Cost],Tasks[Cost]-Tasks[Baseline Cost],Tasks[Earned Value],Tasks[Actual Cost]),Tasks[Level]=MIN(Tasks[Level]),\"None\")");
    for c in ['B', 'C', 'D', 'E', 'F'] { w.fmt_down(c, 19, 60, "money"); }
    w.0.cond.push(CondRule { range: "D19:D78".into(), op: "gt".into(), a: "0".into(), b: String::new(), style: "c:#9C0006".into() });
    w.widths(&[(0, 260), (1, 120), (2, 120), (3, 140), (4, 120), (5, 120)]);
}

/// 3-week look-ahead: unfinished work that touches the next three weeks, by start, with a mark in
/// each week it runs.
fn lookahead(w: &mut W) {
    w.put("A1", "=ProjectName&\" — 3-week look-ahead\"").style("A1", TITLE);
    w.fact(2, 'A', "From", DAY, "date");
    w.heads(4, 'A', &["Activity ID", "Task", "Start", "Finish", "% complete", "Resources", "Total float", "Week 1", "Week 2", "Week 3"]);
    let wk = |i: u32| format!("IF((Tasks[Start]<$B$2+{})*(Tasks[Finish]>=$B$2+{}),\"■\",\"\")", 7 * (i + 1), 7 * i);
    w.put("A5", &format!("=SORT(FILTER(HSTACK(Tasks[Activity ID],Tasks[Name],Tasks[Start],Tasks[Finish],Tasks[% Complete],Tasks[Resources],Tasks[Total Float],{},{},{}),(Tasks[Summary]=FALSE)*(Tasks[% Complete]<100)*(Tasks[Start]<$B$2+21)*(Tasks[Finish]>=$B$2),\"Nothing due in the next three weeks\"),3,1)", wk(0), wk(1), wk(2)));
    for c in ['C', 'D'] { w.fmt_down(c, 5, 200, "date"); }
    w.fmt_down('E', 5, 200, "0\"%\"");
    for c in ['H', 'I', 'J'] { for r in 5..205 { w.style(&format!("{c}{r}"), "a:c;c:#0B5CAD"); } }
    w.widths(&[(0, 90), (1, 260), (2, 100), (3, 100), (4, 80), (5, 160), (6, 80), (7, 64), (8, 64), (9, 64)]);
    w.0.page = Some(Box::new(SheetPage { orient: "landscape".into(), ..Default::default() }));
}

#[cfg(test)]
mod tests {
    use crate::{doc::{Doc, Op}, fields::Calc, templates};
    use chrono::NaiveDate;

    fn plan() -> Doc { Doc::new(templates::build(&templates::TEMPLATES[0], NaiveDate::from_ymd_opt(2026, 11, 2).unwrap())) }

    #[test]
    fn every_starter_works_out_without_errors() {
        let mut d = plan();
        for (k, name) in super::STARTERS {
            d.apply(Op::SheetStarter { kind: k.into() }, "%Y-%m-%d").unwrap();
            let i = d.p.sheets.len() - 1;
            assert_eq!(d.p.sheets[i].name, name);
            let c = Calc::new(&d.p, "%Y-%m-%d", NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());
            let v = crate::sheet::sheet_view(&c, i).unwrap();
            let bad: Vec<_> = v.cells.iter().filter(|x| x.2.starts_with('#')).map(|x| format!("{} {} → {}", x.0, d.p.sheets[i].cells.get(&x.0).cloned().unwrap_or_default(), x.2)).collect();
            assert!(bad.is_empty(), "{name}: {bad:?}");
            // The title reads the plan's name.
            assert!(v.cells.iter().any(|x| x.0 == "A1" && x.2.starts_with(&d.p.name)), "{name}: title");
        }
    }

    #[test]
    fn starters_read_the_plan_live() {
        let mut d = plan();
        d.apply(Op::SheetStarter { kind: "lookahead".into() }, "%Y-%m-%d").unwrap();
        let c = Calc::new(&d.p, "%Y-%m-%d", NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        let v = crate::sheet::sheet_view(&c, 0).unwrap();
        // The plan starts on the day the look-ahead starts: its first tasks are listed, with a mark in week 1.
        let at = |a: &str| v.cells.iter().find(|x| x.0 == a).map(|x| x.2.clone()).unwrap_or_default();
        assert!(!at("B5").is_empty() && at("B5") != "Nothing due in the next three weeks", "{:?}", at("B5"));
        assert_eq!(at("H5"), "■");
    }

    #[test]
    fn a_second_starter_gets_its_own_name_and_unknown_kinds_fail() {
        let mut d = plan();
        d.apply(Op::SheetStarter { kind: "weekly".into() }, "%Y-%m-%d").unwrap();
        d.apply(Op::SheetStarter { kind: "weekly".into() }, "%Y-%m-%d").unwrap();
        assert_eq!(d.p.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Weekly report", "Weekly report 2"]);
        assert!(d.apply(Op::SheetStarter { kind: "nope".into() }, "%Y-%m-%d").is_err());
        // One step to undo.
        d.undo();
        assert_eq!(d.p.sheets.len(), 1);
    }

    #[test]
    fn the_procurement_tracker_reads_the_register_when_there_is_one() {
        let d = plan();
        let s = super::starter("procurement", &d.p).unwrap();
        assert!(s.cells["E5"].contains("XLOOKUP(D5,Tasks[Name],Tasks[Start]"));
        let mut p = d.p.clone();
        p.procurement.items.push(Default::default());
        let s = super::starter("procurement", &p).unwrap();
        assert!(s.cells["A5"].starts_with("=FILTER(HSTACK(Orders[Item]"));
    }
}
