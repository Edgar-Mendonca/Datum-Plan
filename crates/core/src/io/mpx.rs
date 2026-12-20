//! MPX 4.0, the old record-per-line exchange format many tools still read and write. What a file holds
//! that Datum Plan does not use (more fields of its tasks and resources, records it does not read) is
//! kept with the plan and written back (see `carry`).
use crate::cal::date_of;
use crate::carry::{Carry, Shared};
use crate::fields::Calc;
use crate::model::*;
use chrono::NaiveDate;
use std::collections::HashMap;
use std::fmt::Write;

fn mpx_date(t: i64) -> String { date_of(t).format("%m/%d/%Y").to_string() }
fn q(x: &str) -> String { if x.contains([',', '"']) { format!("\"{}\"", x.replace('"', "\"\"")) } else { x.to_string() } }
fn hm(m: u16) -> String { format!("{:02}:{:02}", m / 60 % 24, m % 60) }

/// Task fields written (Unique ID, ID, Name, Outline Level, Duration, Start, Finish, % Complete,
/// Predecessors, Text1, Actual Start, Actual Finish) and fields other programs compute from the dates,
/// durations and progress (costs, work, actual and remaining durations, early and late dates,
/// successors, resource names, critical, earned value, slack, outline number): neither is kept.
const TASK_FIELDS: [u16; 12] = [98, 90, 1, 3, 40, 50, 51, 44, 70, 4, 56, 57];
const TASK_COMPUTED: [u16; 27] = [20, 22, 23, 24, 30, 32, 33, 34, 35, 42, 43, 45, 52, 53, 54, 55, 71, 72, 73, 82, 85, 86, 87, 88, 93, 94, 99];
/// Resource fields written: ID, Unique ID, Name, Standard Rate, Cost Per Use.
const RES_FIELDS: [u16; 5] = [40, 49, 1, 42, 44];

/// MPX 4.0 of the plan (and, from a file the plan came from, all it held that the plan does not use).
pub fn write(c: &Calc) -> String {
    let (p, s) = (c.p, &c.s);
    let none = Carry::default();
    let cy: &Carry = if p.carry.fmt == "mpx" { &p.carry } else { &none };
    let line = |o: &mut String, v: &[String]| v.iter().for_each(|x| { o.push_str(x); o.push_str("\r\n") });
    // Kept fields of an object after ours, then the records that followed it in the file.
    let more = |key: &str, n: usize| -> (String, &[String]) {
        let v = cy.of(key);
        let vals: Vec<&str> = v.first().map_or(vec![], |x| x.split('\t').collect());
        ((0..n).map(|j| format!(",{}", q(vals.get(j).copied().unwrap_or("")))).collect(), v.get(1..).unwrap_or(&[]))
    };
    let mut o = String::from("MPX,Datum Plan,4.0,ANSI\r\n");
    // 10 currency: symbol, position, digits, thousands and decimal separators; 11 defaults: duration
    // units (2 = days), fixed, work units (1 = hours), hours per day and week; 12 date and time:
    // month first, 24-hour, default start 480 min, separators, am/pm, date format 20 (4-digit year).
    let h = p.day_min as f64 / 60.0;
    let _ = writeln!(o, "10,$,0,2,\",\",.\r\n11,2,0,1,{h},{}\r\n12,0,1,480,/,:,am,pm,20,20\r", h * 5.0);
    line(&mut o, cy.top("pre"));
    for cal in &p.calendars {
        let days: Vec<&str> = (0..7).map(|k| if cal.week[(k + 6) % 7].is_empty() { "0" } else { "1" }).collect();
        let _ = writeln!(o, "20,{},{}\r", q(&cal.name), days.join(","));
        // 25 working hours of each working day (1 = Sunday); 26 exceptions: from, to, working, hours.
        for k in 0..7 {
            let w = &cal.week[(k + 6) % 7];
            if !w.is_empty() { let _ = writeln!(o, "25,{},{}\r", k + 1, w.iter().map(|(a, b)| format!("{},{}", hm(*a), hm(*b))).collect::<Vec<_>>().join(",")); }
        }
        for e in &cal.exceptions {
            let _ = writeln!(o, "26,{},{},{}{}\r", e.from.format("%m/%d/%Y"), e.to.format("%m/%d/%Y"), !e.hours.is_empty() as u8, e.hours.iter().map(|(a, b)| format!(",{},{}", hm(*a), hm(*b))).collect::<String>());
        }
    }
    // 30 project header: title, company, manager, calendar, start, finish (the file's other fields kept).
    let mut head: Vec<String> = cy.top("30").to_vec();
    head.resize(head.len().max(7), String::new());
    for (k, v) in [(1, p.name.clone()), (4, p.calendar.clone()), (5, mpx_date(s.start)), (6, mpx_date(s.finish))] { head[k] = v }
    head[0] = "30".into();
    let _ = writeln!(o, "{}\r", head.iter().map(|x| q(x)).collect::<Vec<_>>().join(","));
    // Field numbers as MPX defines them: 40 ID, 49 Unique ID, 1 Name, 42 Standard Rate, 44 Cost Per Use.
    let (rf, rn) = (cy.top("f:50"), cy.top("n:50"));
    let _ = writeln!(o, "40,ID,Unique ID,Name,Standard Rate,Cost Per Use{}\r\n41,40,49,1,42,44{}\r", rn.iter().map(|x| format!(",{}", q(x))).collect::<String>(), rf.iter().map(|x| format!(",{x}")).collect::<String>());
    for (k, r) in p.resources.iter().enumerate() {
        let (m, after) = more(&format!("r:{}", r.uid), rf.len());
        let _ = writeln!(o, "50,{},{},{},{}/h,{}{m}\r", k + 1, r.uid, q(&r.name), r.rate, r.per_use);
        line(&mut o, after);
    }
    let (tf, tn) = (cy.top("f:70"), cy.top("n:70"));
    let _ = writeln!(o, "60,Unique ID,ID,Name,Outline Level,Duration,Start,Finish,% Complete,Predecessors,Text1,Actual Start,Actual Finish{}\r\n61,98,90,1,3,40,50,51,44,70,4,56,57{}\r",
        tn.iter().map(|x| format!(",{}", q(x))).collect::<String>(), tf.iter().map(|x| format!(",{x}")).collect::<String>());
    let id_of: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i + 1)).collect();
    for (i, t) in p.tasks.iter().enumerate() {
        // "3", "3SS", "3FS+1.5d" or "3FS+7ed": a lag needs the type; a percent lag becomes days of the predecessor.
        let preds: Vec<String> = t.preds.iter().filter_map(|l| {
            let k = id_of.get(&l.pred)?;
            let j = k - 1;
            let lag = if l.pct { p.tasks[j].dur * l.lag / 100 } else { l.lag };
            let (day, e) = if l.elapsed && !l.pct { (1440, "e") } else { (p.day_min, "") };
            Some(match (l.kind, lag) {
                (LinkType::FS, 0) => k.to_string(),
                (kind, 0) => format!("{k}{kind:?}"),
                (kind, m) => format!("{k}{kind:?}{}{}{e}d", if m > 0 { "+" } else { "" }, (m as f64 / day as f64 * 100.0).round() / 100.0),
            })
        }).collect();
        let (m, after) = more(&format!("t:{}", t.uid), tf.len());
        let d = |x: Option<NaiveDate>| x.map_or(String::new(), |d| d.format("%m/%d/%Y").to_string());
        let _ = writeln!(o, "70,{},{},{},{},{}d,{},{},{},{},{},{},{}{m}\r", t.uid, i + 1, q(&t.name), t.level + 1, (s.cals[s.ci[i]].between(s.es[i], s.ef[i]) as f64 / p.day_min as f64 * 100.0).round() / 100.0,
            mpx_date(s.es[i]), mpx_date((s.ef[i] - 1).max(s.es[i])), c.pct[i], q(&preds.join(",")), q(&t.code), d(t.act_start), d(t.act_finish));
        line(&mut o, after);
        // Record 75 names the resource by ID (field 1) and Unique ID (field 13); units are 1 = 100 %.
        for a in &t.res {
            let Some(k) = p.res_idx(a.res) else { continue };
            let _ = writeln!(o, "75,{},{}{}{}\r", k + 1, a.units, ",".repeat(11), a.res);
            line(&mut o, cy.of(&format!("a:{}:{}", t.uid, a.res)));
        }
    }
    o
}

/// Splits one record at the separator; quoted fields may hold it ("" is a quote).
fn fields(l: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut q, mut it) = (vec![], String::new(), false, l.chars().peekable());
    while let Some(ch) = it.next() {
        match ch {
            '"' if q && it.peek() == Some(&'"') => { cur.push('"'); it.next(); }
            '"' => q = !q,
            c if c == sep && !q => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Reads an MPX file and notes what was changed or left out on the way in.
pub fn read(text: &str, file: &str) -> Result<(Project, Vec<String>), String> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    let first = lines.next().unwrap_or("");
    if !first.starts_with("MPX") { return Err("This file is not an MPX file.".into()) }
    let sep = first.chars().nth(3).unwrap_or(',');
    let mut p = Project::new("Imported project", chrono::Local::now().date_naive());
    p.calendars.clear();
    let mut c = Carry { fmt: "mpx".into(), file: file.into(), ..Default::default() };
    let (mut order, mut tfields, mut rfields): (u8, Vec<u16>, Vec<u16>) = (0, vec![], vec![]);
    // Where the next unknown record goes: the object read last.
    let mut last = String::new();
    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut res_ids: HashMap<String, u32> = HashMap::new();
    let mut preds: Vec<(usize, String)> = vec![];
    let mut notes = vec![];
    let date = |s: &str, order: u8| -> Option<NaiveDate> {
        let d = s.split_whitespace().next()?;
        let v: Vec<i32> = d.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
        let [a, b, y] = v.get(..3)?.try_into().ok()?;
        let (y, m, dd) = match order { 1 => (y, b, a), 2 => (a, b, y), _ => (y, a, b) };
        NaiveDate::from_ymd_opt(if y < 100 { 2000 + y } else { y }, m as u32, dd as u32)
    };
    let hours = |v: &[String]| -> Hours {
        let m = |s: &str| -> Option<u16> { let (h, mm) = s.trim().split_once(':')?; Some(h.parse::<u16>().ok()? * 60 + mm.get(..2)?.parse::<u16>().ok()?) };
        v.chunks(2).filter_map(|x| { let (a, b) = (m(x.first()?)?, m(x.get(1)?)?); Some((a, if b == 0 { 1440 } else { b })) }).filter(|(a, b)| b > a).collect()
    };
    for l in lines {
        if l.trim().is_empty() { continue }
        let f = fields(l, sep);
        let g = |k: usize| f.get(k).map_or("", |x| x.trim());
        match g(0) {
            "10" | "40" | "60" => {}
            "11" => if let Ok(h) = g(4).parse::<f64>() { if h > 0.0 { p.day_min = (h * 60.0).round() as i64 } },
            "12" => order = g(1).parse().unwrap_or(0),
            "20" => {
                let mut cal = Calendar::standard(g(1));
                for k in 0..7 { cal.week[(k + 6) % 7] = if g(k + 2) == "0" { vec![] } else { STD_HOURS.to_vec() } }
                last = format!("c:{}", cal.name);
                p.calendars.push(cal);
            }
            "25" => if let (Some(cal), Ok(k)) = (p.calendars.last_mut(), g(1).parse::<usize>()) { if (1..=7).contains(&k) { let h = hours(f.get(2..).unwrap_or(&[])); if !h.is_empty() { cal.week[(k + 5) % 7] = h } } },
            "26" => if let (Some(cal), Some(a)) = (p.calendars.last_mut(), date(g(1), order)) {
                cal.exceptions.push(Exception { name: "Exception".into(), from: a, to: date(g(2), order).unwrap_or(a), hours: if g(3) == "1" { hours(f.get(4..).unwrap_or(&[])) } else { vec![] } });
            },
            "30" => {
                if !g(1).is_empty() { p.name = g(1).into() }
                if !g(4).is_empty() { p.calendar = g(4).into() }
                if let Some(d) = date(g(5), order) { p.start = d }
                c.head.insert("30".into(), f.clone());
                last = "p".into();
            }
            "41" => rfields = f[1..].iter().filter_map(|x| x.trim().parse().ok()).collect(),
            "61" => tfields = f[1..].iter().filter_map(|x| x.trim().parse().ok()).collect(),
            "50" => {
                let v = |n: u16| rfields.iter().position(|x| *x == n).and_then(|k| f.get(k + 1)).map_or("", |x| x.trim());
                let num = |s: &str| s.trim_start_matches(|c: char| !c.is_ascii_digit() && c != '-' && c != '.').split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
                let uid = v(49).parse().unwrap_or(p.resources.len() as u32 + 1);
                res_ids.insert(v(40).to_string(), uid);
                p.resources.push(Resource { uid, name: v(1).into(), rate: num(v(42)), per_use: num(v(44)), ..Default::default() });
                let extra: Vec<String> = rfields.iter().enumerate().filter(|(_, n)| !RES_FIELDS.contains(n)).map(|(k, _)| f.get(k + 1).cloned().unwrap_or_default()).collect();
                last = format!("r:{uid}");
                if extra.iter().any(|x| !x.is_empty()) { c.objs.insert(last.clone(), vec![extra.join("\t")]); }
            }
            "70" => {
                let v = |n: u16| tfields.iter().position(|x| *x == n).and_then(|k| f.get(k + 1)).map_or("", |x| x.trim());
                let uid = v(98).parse().unwrap_or(p.tasks.len() as u32 + 1);
                ids.insert(v(90).to_string(), uid);
                let (dur, unit, elapsed) = duration(v(40), p.day_min);
                let pct = round_pct(v(44).trim_end_matches('%').parse().unwrap_or(0.0));
                p.tasks.push(Task { uid, name: v(1).into(), level: v(3).parse::<u8>().unwrap_or(1).saturating_sub(1), dur, unit, elapsed, pct, code: v(4).into(), act_start: date(v(56), order), act_finish: date(v(57), order), ..Default::default() });
                if !v(70).is_empty() { preds.push((p.tasks.len() - 1, v(70).to_string())) }
                let extra: Vec<String> = tfields.iter().enumerate().filter(|(_, n)| !TASK_FIELDS.contains(n) && !TASK_COMPUTED.contains(n)).map(|(k, _)| f.get(k + 1).cloned().unwrap_or_default()).collect();
                last = format!("t:{uid}");
                if extra.iter().any(|x| !x.is_empty()) { c.objs.insert(last.clone(), vec![extra.join("\t")]); }
            }
            "75" => {
                let r = res_ids.get(g(1)).copied().or_else(|| g(13).parse::<u32>().ok().filter(|u| p.resources.iter().any(|x| x.uid == *u)));
                let (Some(t), Some(r)) = (p.tasks.last_mut(), r) else { continue };
                // Units are a fraction (1 = 100 %) here, a percentage in most files.
                let u = g(2).trim_end_matches('%').parse::<f64>().unwrap_or(1.0);
                t.res.push(Assign { res: r, units: if u > 10.0 { u / 100.0 } else { u }, table: 0, ..Default::default() });
                last = format!("a:{}:{r}", t.uid);
            }
            // Records Datum Plan does not read follow their object (notes, recurring tasks, …).
            _ if last.is_empty() || last.starts_with("c:") || last == "p" => c.head.entry("pre".into()).or_default().push(l.to_string()),
            _ => {
                let v = c.objs.entry(last.clone()).or_default();
                if v.is_empty() { v.push(String::new()) }
                v.push(l.to_string());
            }
        }
    }
    // Names of the fields kept (from the 40 and 60 records), for the field lines written back.
    let names = |rec: &str, nums: &[u16], skip: &dyn Fn(u16) -> bool| -> (Vec<String>, Vec<String>) {
        let line = text.lines().find(|l| l.starts_with(&format!("{rec}{sep}"))).map(|l| fields(l.trim_end_matches('\r'), sep)).unwrap_or_default();
        nums.iter().enumerate().filter(|(_, n)| !skip(**n)).map(|(k, n)| (n.to_string(), line.get(k + 1).cloned().unwrap_or_else(|| n.to_string()))).unzip()
    };
    let (n, l) = names("40", &rfields, &|n| RES_FIELDS.contains(&n));
    if !n.is_empty() { c.head.insert("f:50".into(), n); c.head.insert("n:50".into(), l); }
    let (n, l) = names("60", &tfields, &|n| TASK_FIELDS.contains(&n) || TASK_COMPUTED.contains(&n));
    if !n.is_empty() { c.head.insert("f:70".into(), n); c.head.insert("n:70".into(), l); }
    if p.calendars.is_empty() { p.calendars.push(Calendar::standard("Standard")) }
    if !p.calendars.iter().any(|x| x.name == p.calendar) { p.calendar = p.calendars[0].name.clone() }
    // Predecessors name tasks by ID: "3", "3SS", "3FS+1.5d", "3SS-2ed".
    let mut bad = 0;
    for (i, v) in preds {
        for tok in fields(&v, sep).iter().flat_map(|x| x.split([',', ';'])).map(str::trim).filter(|x| !x.is_empty()) {
            let k = tok.find(|c: char| !c.is_ascii_digit()).unwrap_or(tok.len());
            let Some(&pred) = ids.get(&tok[..k]) else { bad += 1; continue };
            let rest = &tok[k..];
            let kind = match rest.get(..2) { Some("SS") => LinkType::SS, Some("FF") => LinkType::FF, Some("SF") => LinkType::SF, _ => LinkType::FS };
            let lag = rest.find(['+', '-']).map_or((0, false), |j| { let (m, _, e) = duration(&rest[j..], p.day_min); (m, e) });
            p.tasks[i].preds.push(Link { pred, kind, lag: lag.0, pct: false, elapsed: lag.1 });
        }
    }
    if bad > 0 { notes.push(format!("{bad} links point to tasks that are not in the file; they were left out.")) } // i18n
    if let Some(h) = c.head.get("30") { c.id = h.get(1).cloned().unwrap_or_default() }
    c.head.retain(|_, v| !v.is_empty());
    p.carry = Shared::new(c);
    p.normalize();
    Ok((p, notes))
}

/// "5d", "40h", "2w", "1.5mo", "3ed", "+2.5d", "-1ed" → minutes, the unit and whether it is elapsed.
fn duration(s: &str, day: i64) -> (i64, Unit, bool) {
    let s = s.trim().trim_end_matches('?');
    let k = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(s.len());
    let n = s[..k].parse::<f64>().unwrap_or(0.0);
    let u = s[k..].trim().to_lowercase();
    let (e, u) = match u.strip_prefix('e') { Some(x) => (true, x.to_string()), None => (false, u) };
    let d = if e { 1440 } else { day };
    let (m, unit) = match u.as_str() { "m" => (n, Unit::M), "h" => (n * 60.0, Unit::H), "w" => (n * d as f64 * if e { 7.0 } else { 5.0 }, Unit::W), "mo" | "mon" => (n * d as f64 * if e { 30.0 } else { 20.0 }, Unit::Mo), _ => (n * d as f64, Unit::D) };
    (m.round() as i64, unit, e)
}
