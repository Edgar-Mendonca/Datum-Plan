//! Register items of a report pack (each needs its module switched on).
use super::*;

/// A table cut into slides after a first slide of `head` blocks (when any).
pub(super) fn slides(n: usize, it: &Item, title: &str, sub: &str, head: Vec<Block>, t: Table) -> Vec<Slide> {
    let mut out = vec![];
    if !head.is_empty() { out.push(Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: sub.into(), blocks: head }) }
    if t.rows.is_empty() { return out }
    let ps = pages(t, it.one);
    let m = ps.len();
    out.extend(ps.into_iter().enumerate().map(|(j, t)| Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: if m > 1 { format!("{}{}{} / {m}", sub, if sub.is_empty() { "" } else { " · " }, j + 1) } else { sub.into() }, blocks: vec![Block::Table(t)] }));
    out
}

/// Planned against actual % of a register over its periods.
fn progress(c: &Calc, it: &Item, pts: &[(NaiveDate, f64, Option<f64>)], earned: f64, planned: f64) -> Vec<Block> {
    let items = vec![
        Figure { label: "Progress".into(), value: pc(earned), note: format!("Planned {}", pc(planned)), st: crate::controls::rag(earned - planned, -c.p.limits.pts.0, -c.p.limits.pts.1) }, // i18n
        Figure { label: "Variance".into(), value: format!("{:+.1} pts", earned - planned), note: String::new(), st: String::new() }, // i18n
    ];
    if it.show == "table" || pts.is_empty() { return vec![Block::Figures { items }] }
    let mut ch = chart("line", pts.iter().map(|p| dn(c, p.0)).collect(), "0\"%\"", vec![ser("Planned", "plan", pts.iter().map(|p| Some((p.1 * 10.0).round() / 10.0)).collect()), ser("Actual", "actual", pts.iter().map(|p| p.2.map(|v| (v * 10.0).round() / 10.0)).collect())]); // i18n
    ch.mark = pts.iter().position(|p| p.0 >= c.progress_date());
    vec![Block::Figures { items }, Block::Chart(ch)]
}

pub(super) fn procurement(c: &Calc, it: &Item, title: &str, n: usize, _as_table: bool) -> Vec<Slide> {
    let o = crate::procure::status(c);
    let pts: Vec<_> = if unit(c, it) == "month" { &o.monthly } else { &o.weekly }.iter().map(|p| (p.end, p.planned, p.actual)).collect();
    let r = &c.p.procurement;
    let rows: Vec<Vec<String>> = r.items.iter().zip(&o.items).map(|(i, x)| vec![i.tag.clone(), i.name.clone(), i.vendor.clone(), od(c, x.forecast), od(c, x.required), x.float.map_or(String::new(), |v| format!("{v:+}")), x.status.clone()]).collect();
    let mut t = table(&["Item", "Order / equipment", "Vendor", "Forecast delivery", "Required", "Float (d)", "Status"], &[8, 26, 16, 13, 13, 9, 15], &[false, false, false, false, false, true, false], rows); // i18n
    t.marks = o.items.iter().map(|x| match x.rag.as_str() { "red" => "behind", "amber" => "watch", "green" => "ok", _ => "" }.to_string()).collect();
    if r.items.is_empty() { return vec![Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: String::new(), blocks: vec![Block::Text { paras: vec!["The register has no orders yet.".into()] }] }] } // i18n
    slides(n, it, title, &od(c, o.data_date), progress(c, it, &pts, o.earned, o.planned), t)
}

pub(super) fn documents(c: &Calc, it: &Item, title: &str, n: usize, _as_table: bool) -> Vec<Slide> {
    let o = crate::docreg::status(c);
    let pts: Vec<_> = if unit(c, it) == "month" { &o.monthly } else { &o.weekly }.iter().map(|p| (p.end, p.planned, p.actual)).collect();
    let r = &c.p.documents;
    if r.docs.is_empty() { return vec![Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: String::new(), blocks: vec![Block::Text { paras: vec!["The register has no documents yet.".into()] }] }] } // i18n
    let rows: Vec<Vec<String>> = r.docs.iter().zip(&o.docs).map(|(d, x)| vec![d.number.clone(), d.title.clone(), d.vendor.clone(), x.rev.clone(), x.status.clone(), od(c, x.finish), if x.late1 > 0 { x.late1.to_string() } else { String::new() }]).collect();
    let mut t = table(&["Document No.", "Title", "Vendor", "Rev.", "Status", "Final issue", "Days late"], &[15, 28, 14, 7, 16, 12, 8], &[false, false, false, false, false, false, true], rows); // i18n
    t.marks = o.docs.iter().map(|x| if x.late1 > 0 { "behind" } else if x.done { "ok" } else { "" }.to_string()).collect();
    slides(n, it, title, &od(c, o.data_date), progress(c, it, &pts, o.earned, o.planned), t)
}

pub(super) fn contract(c: &Calc, it: &Item, title: &str, n: usize) -> Vec<Slide> {
    let o = crate::contract::status(c);
    if o.milestones.is_empty() { return vec![Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: String::new(), blocks: vec![Block::Text { paras: vec!["The contract has no dates yet.".into()] }] }] } // i18n
    let rows: Vec<Vec<String>> = o.milestones.iter().map(|m| vec![m.name.clone(), m.task_name.clone(), od(c, m.date), od(c, m.forecast), m.var.map_or(String::new(), |v| format!("{v:+}")), m.status.clone(), if m.ld > 0.0 { money(c, m.ld) } else { String::new() }]).collect();
    let mut t = table(&["Contract date", "Task", "Date", "Forecast", "Days", "Status", "Delay damages"], &[22, 22, 12, 12, 7, 12, 13], &[false, false, false, false, true, false, true], rows); // i18n
    t.marks = o.milestones.iter().map(|m| match m.status.as_str() { "Late" | "Met late" => "behind", "At risk" => "watch", "Met" | "On track" => "ok", _ => "" }.to_string()).collect();
    slides(n, it, title, &format!("{} late, {} at risk", o.late, o.at_risk), vec![], t) // i18n
}

pub(super) fn hse(c: &Calc, as_table: bool) -> Block {
    let h = crate::hse::view((&c.p.hse, &[(c.p.name.clone(), c)]), &[], c.today);
    if h.rows.is_empty() { return Block::Text { paras: vec!["The HSE log is empty.".into()] } } // i18n
    if as_table {
        return Block::Table(table(&["Month", "Man-hours", "Incidents", "Recordable", "LTIFR (12 months)", "TRIR (12 months)"], &[20, 16, 16, 16, 16, 16], &[false, true, true, true, true, true], // i18n
            h.rows.iter().map(|r| vec![r.month.clone(), format!("{:.0}", r.hours), r.counts.iter().sum::<u32>().to_string(), r.recordable.to_string(), format!("{:.2}", r.ltifr12), format!("{:.2}", r.trir12)]).collect()));
    }
    let mut ch = chart("combo", h.rows.iter().map(|r| r.month.clone()).collect(), "#,##0", vec![ser("Man-hours", "plan", h.rows.iter().map(|r| Some(r.hours.round())).collect()), Series { line: true, ..ser("Recordable incidents", "forecast", h.rows.iter().map(|r| Some(r.recordable as f64)).collect()) }]); // i18n
    ch.title = format!("LTIFR {:.2} · TRIR {:.2}", h.ltifr, h.trir);
    let month = c.progress_date().format("%Y-%m").to_string();
    ch.mark = h.rows.iter().position(|r| r.month >= month);
    Block::Chart(ch)
}
