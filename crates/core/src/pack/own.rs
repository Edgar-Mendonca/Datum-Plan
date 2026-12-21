//! "Your own" items: a dashboard page, a sheet range and a Report Builder report.
use super::*;
use serde_json::Value;

fn named<'a>(p: &'a Project, key: &str, name: &str) -> Option<&'a Value> {
    let l = p.ui.get(key)?.as_array()?;
    if name.trim().is_empty() { return l.first() }
    l.iter().find(|d| d.get("name").and_then(|v| v.as_str()).is_some_and(|n| same(n, name)))
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(|x| x.as_str()).unwrap_or("") }

/// A formula's or range's shown cells as a table (the first row as headings).
fn range(c: &Calc, f: &str, fmt: &str) -> Option<Table> {
    let out = crate::sheet::eval(c, &[(f.to_string(), fmt.to_string())]).into_iter().next()?;
    let mut rows: Vec<Vec<String>> = out.into_iter().take(200).map(|r| r.into_iter().take(12).map(|x| x.0).collect()).collect();
    if rows.is_empty() { return None }
    let head = rows.remove(0);
    let n = head.len().max(1);
    let num = (0..n).map(|j| rows.iter().filter_map(|r| r.get(j)).filter(|x| !x.is_empty()).all(|x| x.trim_end_matches('%').replace(',', "").parse::<f64>().is_ok()) && !rows.is_empty()).collect();
    Some(Table { w: vec![(100 / n) as u8; n], num, marks: vec![String::new(); rows.len()], head, rows: rows.into_iter().map(|mut r| { r.resize(n, String::new()); r }).collect(), more: 0 })
}

/// An item of another kind made from a dashboard tile or a report section.
#[allow(clippy::too_many_arguments)]
fn sub(c: &Calc, lk: &str, kind: &str, title: &str, f: impl FnOnce(&mut Item), n: usize, notes: &mut Vec<String>, risk: &mut Risk) -> Vec<Slide> {
    let mut x = Item { kind: kind.into(), title: title.into(), ..Item::default() };
    f(&mut x);
    item(c, lk, &x, n, notes, risk)
}

/// Plan charts and visuals of dashboards and reports, as the pack's own kinds.
fn kind_of(k: &str) -> Option<&'static str> {
    Some(match k {
        "scurve" => "scurve", "phases" | "variance" | "heat" => "phases", "costev" => "ev", "manpower" | "capacity" => "manhours", "perf" | "crittrend" => "perf", "mstrend" => "mstrend",
        "milestones" => "milestones", "lookahead" | "lookstrip" | "upcoming" => "lookahead", "changes" => "changes", "procstatus" => "procurement", "docstatus" => "documents", "riskmatrix" => "riskreg",
        "kpis" => "figures", "periodbars" | "completed" | "behind" => "period", _ => return None,
    })
}

pub(super) fn dashboard(c: &Calc, lk: &str, it: &Item, title: &str, n: usize, notes: &mut Vec<String>, risk: &mut Risk) -> Vec<Slide> {
    let Some(d) = named(c.p, "dashboards", &it.src) else { notes.push(format!("{title}: the dashboard “{}” was not found.", it.src)); return vec![] }; // i18n
    let dname = s(d, "name").to_string();
    let tiles = d.get("tiles").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let mut figs = vec![];
    let mut paras = vec![];
    let mut out = vec![];
    for t in &tiles {
        match s(t, "kind") {
            "number" | "ring" => {
                let f = s(t, "formula");
                if f.is_empty() { continue }
                let v = crate::sheet::eval(c, &[(f.to_string(), s(t, "fmt").to_string())]).into_iter().next().and_then(|r| r.into_iter().next()).and_then(|r| r.into_iter().next()).map_or(String::new(), |x| x.0);
                let sub = s(t, "sub");
                let note = if let Some(f2) = sub.strip_prefix('=') { crate::sheet::eval(c, &[(format!("={f2}"), String::new())]).into_iter().next().and_then(|r| r.into_iter().next()).and_then(|r| r.into_iter().next()).map_or(String::new(), |x| x.0) } else { sub.to_string() };
                figs.push(Figure { label: s(t, "title").into(), value: v, note, st: String::new() });
            }
            "text" => { if !s(t, "title").is_empty() { paras.push(s(t, "title").to_string()) } paras.extend(s(t, "text").lines().map(String::from)) }
            "table" | "chart" => {
                let plan = s(t, "plan");
                if let Some(k) = kind_of(plan) { out.extend(sub(c, lk, k, s(t, "title"), |_| {}, n, notes, risk)) }
                else if !s(t, "src").is_empty() { if let Some(tb) = range(c, s(t, "src"), "") { out.push(Slide { item: n, kind: it.kind.clone(), title: s(t, "title").into(), sub: dname.clone(), blocks: vec![Block::Table(pages(tb, true).remove(0))] }) } }
            }
            _ => {}
        }
    }
    let mut first = vec![];
    for ch in figs.chunks(6) { first.push(Block::Figures { items: ch.to_vec() }) }
    if !paras.is_empty() { first.push(Block::Text { paras }) }
    let mut head: Vec<Slide> = first.chunks(2).map(|b| Slide { item: n, kind: it.kind.clone(), title: title.into(), sub: dname.clone(), blocks: b.to_vec() }).collect();
    head.extend(out);
    head
}

pub(super) fn sheet(c: &Calc, it: &Item, title: &str, n: usize, notes: &mut Vec<String>) -> Vec<Slide> {
    let src = it.src.trim();
    // A sheet's name alone means its used cells.
    let f = if src.is_empty() { c.p.sheets.first().map(|s| format!("='{}'!A1:H30", s.name)) } else if src.contains('!') { Some(format!("={}", src.trim_start_matches('='))) } else { c.p.sheets.iter().find(|s| same(&s.name, src)).map(|s| format!("='{}'!A1:H30", s.name)) };
    let Some(t) = f.and_then(|f| range(c, &f, "")) else { notes.push(format!("{title}: the sheet range “{src}” was not found.")); return vec![] }; // i18n
    let mut t = t;
    while t.rows.last().is_some_and(|r| r.iter().all(|x| x.is_empty())) { t.rows.pop(); t.marks.pop(); }
    registers::slides(n, it, title, src, vec![], t)
}

pub(super) fn report(c: &Calc, lk: &str, it: &Item, n: usize, notes: &mut Vec<String>, risk: &mut Risk) -> Vec<Slide> {
    let Some(r) = named(c.p, "reports", &it.src) else { notes.push(format!("The report “{}” was not found.", it.src)); return vec![] }; // i18n
    let mut out = vec![];
    for x in r.get("sections").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let (kind, title, unit) = (s(&x, "kind"), s(&x, "title").to_string(), s(&x, "unit").to_string());
        match kind {
            "text" => out.extend(sub(c, lk, "text", &title, |i| i.text = s(&x, "text").into(), n, notes, risk)),
            "notes" => {
                let k = if unit.is_empty() { crate::period::kind_of(c.p) } else { unit.as_str() };
                let ps: Vec<String> = c.p.notes.iter().filter(|p| p.kind == k).max_by_key(|p| p.end).map(|p| [("Summary", &p.summary), ("Progress", &p.progress), ("Issues", &p.issues), ("Actions", &p.actions), ("Look-ahead", &p.look_ahead)].iter().filter(|x| !x.1.trim().is_empty()).map(|x| format!("{}: {}", x.0, x.1.trim())).collect()).unwrap_or_default(); // i18n
                if !ps.is_empty() { out.extend(sub(c, lk, "text", &title, |i| i.text = ps.join("\n"), n, notes, risk)) }
            }
            "table" => {
                let mut q = crate::query::Query { cols: x.get("cols").and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok()).unwrap_or_else(|| vec!["id".into(), "name".into(), "start".into(), "finish".into()]), ..Default::default() };
                if let Some(f) = filter_named(c.p, s(&x, "filter")) { q.filter = f }
                let g = c.grid(&q);
                let head: Vec<String> = g.cols.iter().map(|k| k.name.clone()).collect();
                let m = head.len().max(1);
                let mut t = Table { w: vec![(100 / m) as u8; m], num: g.cols.iter().map(|k| !matches!(format!("{:?}", k.kind).as_str(), "Text" | "Date")).collect(), marks: g.rows.iter().map(|r| if r.kind != "task" { "sum" } else if r.crit { "crit" } else { "" }.to_string()).collect(), head, rows: g.rows.iter().map(|r| r.cells.clone()).collect(), more: 0 };
                if let Some(k) = g.cols.iter().position(|k| k.key == "name") { t.w = (0..m).map(|j| if j == k { 40 } else { (60 / (m - 1).max(1)) as u8 }).collect(); t.num[k] = false }
                out.extend(registers::slides(n, it, &title, "", vec![], t));
            }
            "break" => {}
            k => match kind_of(k) {
                Some(kk) => out.extend(sub(c, lk, kk, &title, |i| i.unit = unit.clone(), n, notes, risk)),
                None => notes.push(format!("{title}: this report section has no slide form and was left out.")), // i18n
            },
        }
    }
    out
}
