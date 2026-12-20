//! Export-only formats: JSON, HTML and iCalendar (MPX and PMXML, read and written, in their own modules).
use super::xml::esc;
use crate::cal::date_of;
use crate::fields::Calc;
use std::fmt::Write;

/// Plain JSON of every task with its main calculated fields, for scripts and other tools.
pub fn json(c: &Calc, cols: &[String]) -> String {
    let keys: Vec<String> = cols.iter().filter_map(|k| c.key_of(k)).collect();
    let tasks: Vec<serde_json::Value> = (0..c.p.tasks.len()).map(|i| {
        let mut m = serde_json::Map::new();
        m.insert("uid".into(), c.p.tasks[i].uid.into());
        m.insert("summary".into(), c.s.summary[i].into());
        m.insert("level".into(), (c.p.tasks[i].level + 1).into());
        for k in &keys {
            m.insert(c.name(k), c.text(i, k).into());
        }
        serde_json::Value::Object(m)
    }).collect();
    let s = c.summary();
    serde_json::to_string_pretty(&serde_json::json!({ "project": c.p.name, "start": s.start, "finish": s.finish, "currency": c.p.currency.code, "tasks": tasks })).unwrap_or_default()
}

/// A self-contained HTML report: header with logo, project facts and the task table.
pub fn html(c: &Calc, cols: &[String]) -> String {
    let p = c.p;
    let keys: Vec<String> = cols.iter().filter_map(|k| c.key_of(k)).collect();
    let s = c.summary();
    let mut o = String::from("<!doctype html><html><head><meta charset=\"utf-8\"><title>");
    o.push_str(&esc(&p.name));
    o.push_str("</title><style>body{font:13px Segoe UI,Arial,sans-serif;color:#1f2933;margin:24px}header{display:flex;gap:16px;align-items:center;border-bottom:2px solid #2563eb;padding-bottom:10px}\
header img{max-height:48px}h1{font-size:20px;margin:0}.facts{display:flex;gap:28px;margin:14px 0;color:#52606d}.facts b{display:block;color:#1f2933;font-size:15px}\
table{border-collapse:collapse;width:100%}th{background:#eaf1fd;text-align:left;font-weight:600}th,td{border:1px solid #d9e2ec;padding:3px 6px;white-space:nowrap}\
tr.sum td{font-weight:600;background:#f5f8fc}tr.crit td{color:#c81e1e}footer{margin-top:12px;color:#829ab1;font-size:11px}</style></head><body><header>");
    if !p.logo.is_empty() {
        let _ = write!(o, "<img src=\"{}\" alt=\"\">", esc(&p.logo));
    }
    let _ = write!(o, "<div><h1>{}</h1><div>{}</div></div></header><div class=\"facts\">", esc(&p.name), esc(&[p.company.as_str(), p.client.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ")));
    for (k, v) in [("Start", &s.start), ("Finish", &s.finish), ("Duration", &s.dur), ("Cost", &s.cost), ("Status date", &s.status)] {
        if !v.is_empty() {
            let _ = write!(o, "<div>{k}<b>{}</b></div>", esc(v));
        }
    }
    let _ = write!(o, "<div>Complete<b>{:.0}%</b></div></div><table><tr>", s.pct);
    keys.iter().for_each(|k| { let _ = write!(o, "<th>{}</th>", esc(&c.name(k))); });
    o.push_str("</tr>");
    for i in 0..p.tasks.len() {
        let cls = if c.s.summary[i] { " class=\"sum\"" } else if c.s.critical(p, i) { " class=\"crit\"" } else { "" };
        let _ = write!(o, "<tr{cls}>");
        for k in &keys {
            let pad = if k == "name" { format!(" style=\"padding-left:{}px\"", 6 + p.tasks[i].level as usize * 16) } else { String::new() };
            let _ = write!(o, "<td{pad}>{}</td>", esc(&c.text(i, k)));
        }
        o.push_str("</tr>");
    }
    let _ = write!(o, "</table><footer>Made with Datum Plan · {}</footer></body></html>", c.today);
    o
}

/// iCalendar: tasks and milestones as all-day events.
pub fn ics(c: &Calc) -> String {
    let p = c.p;
    let mut o = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Datum Plan//EN\r\nCALSCALE:GREGORIAN\r\n");
    let fold = |s: &str| s.replace('\\', "\\\\").replace(',', "\\,").replace(';', "\\;").replace('\r', "").replace('\n', "\\n");
    for (i, t) in p.tasks.iter().enumerate().filter(|&(i, _)| !c.s.summary[i] && !c.s.off[i]) {
        let a = date_of(c.s.es[i]);
        let b = date_of((c.s.ef[i] - 1).max(c.s.es[i])).succ_opt().unwrap_or(a);
        let _ = writeln!(o, "BEGIN:VEVENT\r\nUID:task-{}@datumplan\r\nDTSTAMP:{}T000000Z\r\nDTSTART;VALUE=DATE:{}\r\nDTEND;VALUE=DATE:{}\r\nSUMMARY:{}\r\nDESCRIPTION:{}\r\nEND:VEVENT\r",
            t.uid, c.today.format("%Y%m%d"), a.format("%Y%m%d"), b.format("%Y%m%d"), fold(&format!("{}{}", if t.dur == 0 { "◆ " } else { "" }, t.name)), fold(&format!("{} · {}% complete · {}", p.name, t.pct, c.text(i, "res"))));
    }
    o.push_str("END:VCALENDAR\r\n");
    o
}

/// MPX 4.0, the old exchange format many tools still read (see `mpx`).
pub fn mpx(c: &Calc) -> String { super::mpx::write(c) }

/// PMXML (APIBusinessObjects): WBS, activities, relationships and resources (see `pmxml`).
pub fn pmxml(c: &Calc) -> String { super::pmxml::write(c) }
