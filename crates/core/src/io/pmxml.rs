//! PMXML (APIBusinessObjects), the XML exchange format of enterprise planning tools: calendars,
//! resources, the project with its WBS, activities, relationships and resource assignments. What a file
//! holds that Datum Plan does not use is kept with the plan and written back (see `carry`).
use super::xml::{esc, parse, Node};
use crate::cal::{at, date_of, DAY};
use crate::carry::{Carry, Shared};
use crate::fields::Calc;
use crate::model::*;
use chrono::NaiveDate;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

fn pdt(t: i64) -> String { format!("{}T{:02}:{:02}:00", date_of(t), t.rem_euclid(DAY) / 60, t.rem_euclid(60)) }
fn date(s: &str) -> Option<NaiveDate> { s.get(..10).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) }

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const CONS: [(Constraint, &str); 9] = [(Constraint::MSO, "Start On"), (Constraint::MFO, "Finish On"), (Constraint::SNET, "Start On or After"), (Constraint::SNLT, "Start On or Before"),
    (Constraint::FNET, "Finish On or After"), (Constraint::FNLT, "Finish On or Before"), (Constraint::ALAP, "As Late As Possible"), (Constraint::MSO, "Mandatory Start"), (Constraint::MFO, "Mandatory Finish")];

/// Elements read or written, by object; and values the reading program computes (never kept: they would contradict the plan).
const CAL_READ: [&str; 7] = ["ObjectId", "Name", "Type", "HoursPerDay", "IsDefault", "StandardWorkWeek", "HolidayOrExceptions"];
const RES_READ: [&str; 5] = ["ObjectId", "Id", "Name", "ResourceType", "PricePerUnit"];
const PROJ_READ: [&str; 10] = ["ObjectId", "Id", "Name", "PlannedStartDate", "DataDate", "WBS", "Activity", "Relationship", "ResourceAssignment", "Calendar"];
const WBS_READ: [&str; 6] = ["ObjectId", "Code", "Name", "ParentObjectId", "ProjectObjectId", "SequenceNumber"];
const ACT_READ: [&str; 20] = ["ObjectId", "Id", "Name", "Type", "Status", "WBSObjectId", "PlannedDuration", "RemainingDuration", "StartDate", "FinishDate", "PhysicalPercentComplete", "PercentCompleteType",
    "CalendarObjectId", "ActualStartDate", "ActualFinishDate", "PrimaryConstraintType", "PrimaryConstraintDate", "SecondaryConstraintType", "SecondaryConstraintDate", "ExpectedFinishDate"];
const REL_READ: [&str; 5] = ["ObjectId", "PredecessorActivityObjectId", "SuccessorActivityObjectId", "Type", "Lag"];
const ASN_READ: [&str; 4] = ["ObjectId", "ActivityObjectId", "ResourceObjectId", "PlannedUnitsPerTime"];
fn computed(n: &str) -> bool {
    n.ends_with("Cost") || n.ends_with("Units") || n.ends_with("Float") || n.starts_with("Remaining") || n.starts_with("Actual") || n.contains("Early") || n.contains("Late")
        || matches!(n, "StartDate" | "FinishDate" | "PlannedStartDate" | "PlannedFinishDate" | "AtCompletionDuration" | "DurationPercentComplete" | "IsCritical" | "IsLongestPath" | "FloatPath" | "FloatPathOrder" | "DrivingPathFlag")
}

/// Work hours of a day: "08:00:00"–"11:59:00" blocks (the finish is the last minute worked).
fn work_xml(o: &mut String, h: &Hours) {
    if h.is_empty() { o.push_str("<WorkTime/>"); return }
    for (a, b) in h {
        let e = b.saturating_sub(1);
        let _ = write!(o, "<WorkTime><Start>{:02}:{:02}:00</Start><Finish>{:02}:{:02}:00</Finish></WorkTime>", a / 60, a % 60, e / 60, e % 60);
    }
}
fn read_work(n: &Node) -> Hours {
    let m = |s: &str| -> Option<u16> { Some(s.get(..2)?.parse::<u16>().ok()? * 60 + s.get(3..5)?.parse::<u16>().ok()?) };
    n.all("WorkTime").filter_map(|w| {
        let (a, b) = (m(w.val("Start"))?, m(w.val("Finish"))?);
        // The finish is the last minute worked (11:59 ends at 12:00); 00:00 is midnight.
        let b = if b == 0 { 1440 } else if b % 60 == 59 { b + 1 } else { b };
        (b > a).then_some((a, b))
    }).collect()
}

/// IDs for objects: the file's own where kept (`ids[key]`), else `new` unless the file used it, else the next free one.
fn alloc(cy: &Carry, keys: &[String], new: impl Fn(usize) -> u64) -> Vec<u64> {
    let kept: Vec<Option<u64>> = keys.iter().map(|k| cy.ids.get(k).and_then(|x| x.parse().ok())).collect();
    let mut used: HashSet<u64> = kept.iter().flatten().copied().collect();
    let mut next = used.iter().max().map_or(1, |m| m + 1);
    kept.iter().enumerate().map(|(k, x)| x.unwrap_or_else(|| {
        let mut v = new(k);
        if used.contains(&v) { v = next; next += 1 }
        used.insert(v);
        next = next.max(v + 1);
        v
    })).collect()
}

/// PMXML: WBS, activities, relationships and resources (and, from a file the plan came from, all it held that the plan does not use).
pub fn write(c: &Calc) -> String {
    let (p, s) = (c.p, &c.s);
    let none = Carry::default();
    let cy: &Carry = if p.carry.fmt == "pmxml" { &p.carry } else { &none };
    let put = |o: &mut String, v: &[String]| v.iter().for_each(|x| o.push_str(x));
    let root = cy.top("root").first().cloned().unwrap_or_else(|| "<APIBusinessObjects xmlns=\"http://xmlns.oracle.com/Primavera/P6/V19.12/API/BusinessObjects\">".into());
    let mut o = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{root}\n");
    put(&mut o, cy.top("top"));
    let cal_ids = alloc(cy, &p.calendars.iter().map(|k| format!("c:{}", k.name)).collect::<Vec<_>>(), |k| k as u64 + 1);
    for (k, cal) in p.calendars.iter().enumerate() {
        let _ = write!(o, "<Calendar><ObjectId>{}</ObjectId><Name>{}</Name><Type>Global</Type><HoursPerDay>{}</HoursPerDay><IsDefault>{}</IsDefault><StandardWorkWeek>", cal_ids[k], esc(&cal.name), p.day_min as f64 / 60.0, cal.name == p.calendar);
        for d in [6, 0, 1, 2, 3, 4, 5] {
            let _ = write!(o, "<StandardWorkHours><DayOfWeek>{}</DayOfWeek>", DAYS[d]);
            work_xml(&mut o, &cal.week[d]);
            o.push_str("</StandardWorkHours>");
        }
        o.push_str("</StandardWorkWeek>");
        if !cal.exceptions.is_empty() {
            o.push_str("<HolidayOrExceptions>");
            let mut n = 0;
            for e in &cal.exceptions {
                let mut d = e.from;
                while d <= e.to && n < 5000 {
                    let _ = write!(o, "<HolidayOrException><Date>{d}T00:00:00</Date>");
                    work_xml(&mut o, &e.hours);
                    o.push_str("</HolidayOrException>");
                    n += 1;
                    match d.succ_opt() { Some(x) => d = x, None => break }
                }
            }
            o.push_str("</HolidayOrExceptions>");
        }
        put(&mut o, cy.of(&format!("c:{}", cal.name)));
        o.push_str("</Calendar>\n");
    }
    for r in &p.resources {
        let ty = match r.kind { ResKind::Work => "Labor", ResKind::Material => "Material", ResKind::Cost => "Nonlabor" };
        let _ = write!(o, "<Resource><ObjectId>{}</ObjectId><Id>{}</Id><Name>{}</Name><ResourceType>{ty}</ResourceType><PricePerUnit>{}</PricePerUnit>", r.uid, esc(if r.code.is_empty() { &r.name } else { &r.code }), esc(&r.name), r.rate);
        put(&mut o, cy.of(&format!("r:{}", r.uid)));
        o.push_str("</Resource>\n");
    }
    let pid = cy.ids.get("p").cloned().unwrap_or_else(|| "1".into());
    let data = p.status.map_or(s.start, |d| at(d) + DAY);
    let _ = write!(o, "<Project><ObjectId>{pid}</ObjectId><Id>{}</Id><Name>{}</Name><PlannedStartDate>{}</PlannedStartDate><DataDate>{}</DataDate>",
        esc(if p.code.is_empty() { "DATUM" } else { &p.code }), esc(&p.name), pdt(s.start), pdt(data));
    put(&mut o, cy.of("p"));
    o.push('\n');
    let mut parent = vec![None::<usize>; p.tasks.len()];
    let mut stack: Vec<usize> = vec![];
    let sums: Vec<usize> = (0..p.tasks.len()).filter(|&i| s.summary[i]).collect();
    let wbs = alloc(cy, &sums.iter().map(|&i| format!("w:{}", p.tasks[i].uid)).collect::<Vec<_>>(), |k| 100000 + p.tasks[sums[k]].uid as u64);
    let wbs_of: HashMap<usize, u64> = sums.iter().copied().zip(wbs.iter().copied()).collect();
    for (i, t) in p.tasks.iter().enumerate() {
        stack.retain(|&j| p.tasks[j].level < t.level);
        parent[i] = stack.last().copied();
        if s.summary[i] {
            let _ = write!(o, "<WBS><ObjectId>{}</ObjectId><Code>{}</Code><Name>{}</Name><ParentObjectId>{}</ParentObjectId><ProjectObjectId>{pid}</ProjectObjectId><SequenceNumber>{}</SequenceNumber>",
                wbs_of[&i], esc(&c.wbs[i]), esc(&t.name), parent[i].map_or(String::new(), |j| wbs_of[&j].to_string()), i + 1);
            put(&mut o, cy.of(&format!("w:{}", t.uid)));
            o.push_str("</WBS>\n");
            stack.push(i);
        }
    }
    for (i, t) in p.tasks.iter().enumerate().filter(|&(i, _)| !s.summary[i]) {
        let ty = match t.act_type { ActType::Loe => "Level of Effort", ActType::StartMs => "Start Milestone", ActType::FinishMs => "Finish Milestone", ActType::ResourceDep => "Resource Dependent", ActType::WbsSummary => "WBS Summary", ActType::Task if t.dur == 0 => "Finish Milestone", ActType::Task => "Task Dependent" };
        // PMXML holds percentages as fractions (0.5 = 50 %).
        let status = if c.pct[i] == 100 { "Completed" } else if c.pct[i] > 0 { "In Progress" } else { "Not Started" };
        let (pc, pt) = match t.pct_type { PctType::Physical => (t.phys as f64, "Physical"), PctType::Units => (c.pct[i] as f64, "Units"), PctType::Duration => (c.pct[i] as f64, "Duration") };
        let _ = write!(o, "<Activity><ObjectId>{}</ObjectId><Id>{}</Id><Name>{}</Name><Type>{ty}</Type><Status>{status}</Status><WBSObjectId>{}</WBSObjectId><PlannedDuration>{}</PlannedDuration>\
<RemainingDuration>{}</RemainingDuration><StartDate>{}</StartDate><FinishDate>{}</FinishDate><PhysicalPercentComplete>{}</PhysicalPercentComplete><PercentCompleteType>{pt}</PercentCompleteType>\
<CalendarObjectId>{}</CalendarObjectId>",
            t.uid, esc(if t.code.is_empty() { &t.name } else { &t.code }), esc(&t.name), parent[i].map_or(String::new(), |j| wbs_of[&j].to_string()),
            t.dur as f64 / 60.0, t.dur as f64 * (100 - c.pct[i] as i64) as f64 / 6000.0, pdt(s.es[i]), pdt(s.ef[i]), pc / 100.0, cal_ids[s.ci[i].min(p.calendars.len() - 1)]);
        if let Some(d) = t.act_start { let _ = write!(o, "<ActualStartDate>{d}T08:00:00</ActualStartDate>"); }
        if let Some(d) = t.act_finish { let _ = write!(o, "<ActualFinishDate>{d}T17:00:00</ActualFinishDate>"); }
        if let Some((_, n)) = CONS.iter().find(|(k, _)| *k == t.constraint) {
            let _ = write!(o, "<PrimaryConstraintType>{n}</PrimaryConstraintType>");
            if let Some(d) = t.cdate.filter(|_| t.constraint != Constraint::ALAP) {
                // A finish constraint holds the end of the working day.
                let e = if matches!(t.constraint, Constraint::MFO | Constraint::FNET | Constraint::FNLT) { s.cals[s.ci[i]].day(d).last().map_or(17 * 60, |x| x.1).min(DAY - 1) } else { 0 };
                let _ = write!(o, "<PrimaryConstraintDate>{d}T{:02}:{:02}:00</PrimaryConstraintDate>", e / 60, e % 60);
            }
        }
        // A deadline goes as a secondary "finish on or before" constraint, as in XER.
        if let Some(d) = t.deadline { let _ = write!(o, "<SecondaryConstraintType>Finish On or Before</SecondaryConstraintType><SecondaryConstraintDate>{d}T23:59:00</SecondaryConstraintDate>"); }
        put(&mut o, cy.of(&format!("t:{}", t.uid)));
        o.push_str("</Activity>\n");
    }
    // As in XER: a link to or from a summary applies to every activity under it; a percent lag becomes hours.
    let under = |i: usize| -> Vec<usize> { if s.summary[i] { p.subtree(i).filter(|&j| !s.summary[j]).collect() } else { vec![i] } };
    let mut n = 0;
    let idx: HashMap<u32, usize> = p.tasks.iter().enumerate().rev().map(|(i, t)| (t.uid, i)).collect();
    for (i, t) in p.tasks.iter().enumerate() {
        for l in &t.preds {
            let Some(&k) = idx.get(&l.pred) else { continue };
            let lag = super::work_lag(p, l, p.tasks[k].dur);
            let kind = match l.kind { LinkType::FS => "Finish to Start", LinkType::SS => "Start to Start", LinkType::FF => "Finish to Finish", LinkType::SF => "Start to Finish" };
            for b in under(i) { for a in under(k) {
                n += 1;
                let _ = write!(o, "<Relationship><ObjectId>{n}</ObjectId><PredecessorActivityObjectId>{}</PredecessorActivityObjectId><SuccessorActivityObjectId>{}</SuccessorActivityObjectId><Type>{kind}</Type><Lag>{}</Lag>", p.tasks[a].uid, p.tasks[b].uid, lag as f64 / 60.0);
                put(&mut o, cy.of(&format!("l:{}:{}", p.tasks[b].uid, p.tasks[a].uid)));
                o.push_str("</Relationship>\n");
            } }
        }
    }
    let leaf: HashSet<u32> = (0..p.tasks.len()).filter(|&i| !s.summary[i]).map(|i| p.tasks[i].uid).collect();
    let mut n = 0;
    for t in p.tasks.iter().filter(|t| leaf.contains(&t.uid)) {
        for a in &t.res {
            n += 1;
            let _ = write!(o, "<ResourceAssignment><ObjectId>{n}</ObjectId><ActivityObjectId>{}</ActivityObjectId><ResourceObjectId>{}</ResourceObjectId><PlannedUnitsPerTime>{}</PlannedUnitsPerTime>", t.uid, a.res, a.units);
            put(&mut o, cy.of(&format!("a:{}:{}", t.uid, a.res)));
            o.push_str("</ResourceAssignment>\n");
        }
    }
    // Project parts that belong to one activity (its notes, codes, …), while it is in the plan.
    for t in p.tasks.iter().filter(|t| leaf.contains(&t.uid)) { put(&mut o, cy.of(&format!("n:{}", t.uid))) }
    o.push_str("</Project>\n");
    put(&mut o, cy.top("end"));
    o.push_str("</APIBusinessObjects>\n");
    o
}

/// Whether a text is a PMXML file (its root element).
pub fn is_pmxml(text: &str) -> bool { text.get(..4096.min(text.len())).or(Some(text)).is_some_and(|h| h.contains("APIBusinessObjects")) }

/// Reads the first project of a PMXML file and notes what was changed or left out on the way in.
pub fn read(text: &str, file: &str) -> Result<(Project, Vec<String>), String> {
    let root = parse(text)?;
    if root.name != "APIBusinessObjects" { return Err("This XML file is not a PMXML file.".into()) }
    let projects: Vec<&Node> = root.all("Project").collect();
    let pr = *projects.first().ok_or("This PMXML file has no project.")?;
    let mut notes = vec![];
    if projects.len() > 1 { notes.push(format!("This file holds {} projects; the first, “{}”, was imported.", projects.len(), pr.val("Name"))) } // i18n
    let start = date(pr.val("PlannedStartDate")).unwrap_or_else(|| chrono::Local::now().date_naive());
    let name = [pr.val("Name"), pr.val("Id")].into_iter().find(|s| !s.is_empty()).unwrap_or("Imported project");
    let mut p = Project::new(name, start);
    if pr.val("Id") != "DATUM" { p.code = pr.val("Id").to_string() }
    p.status = date(pr.val("DataDate")).and_then(|d| d.pred_opt()).filter(|d| *d >= start);
    (p.opts.keep_started, p.opts.keep_unstarted) = (false, false);
    // Calendars: the file's and the project's own, by ObjectId.
    let cals: Vec<&Node> = root.all("Calendar").chain(pr.all("Calendar")).collect();
    let mut cal_names: HashMap<String, String> = HashMap::new();
    if !cals.is_empty() {
        p.calendars = vec![];
        let hd = cals.iter().find(|c| c.val("IsDefault") == "true").or(cals.first()).and_then(|c| c.val("HoursPerDay").parse::<f64>().ok()).unwrap_or(8.0);
        p.day_min = (hd * 60.0).round() as i64;
        for c in &cals {
            let mut name = c.val("Name").to_string();
            if name.is_empty() || p.calendars.iter().any(|x| x.name == name) { name = format!("{name} {}", c.val("ObjectId")).trim().to_string() }
            let mut cal = Calendar::standard(&name);
            if let Some(w) = c.get("StandardWorkWeek") {
                for d in w.all("StandardWorkHours") { if let Some(k) = DAYS.iter().position(|x| x.eq_ignore_ascii_case(d.val("DayOfWeek"))) { cal.week[k] = read_work(d) } }
            } else {
                let h = c.val("HoursPerDay").parse::<f64>().unwrap_or(hd);
                cal.week = std::array::from_fn(|k| if k < 5 { vec![(480, 480 + (h * 60.0) as u16)] } else { vec![] });
            }
            for e in c.get("HolidayOrExceptions").into_iter().flat_map(|x| x.all("HolidayOrException")) {
                if let Some(d) = date(e.val("Date")) { cal.exceptions.push(Exception { name: "Exception".into(), from: d, to: d, hours: read_work(e) }) }
            }
            cal_names.insert(c.val("ObjectId").to_string(), name.clone());
            if c.val("IsDefault") == "true" { p.calendar = name.clone() }
            p.calendars.push(cal);
        }
        if !p.calendars.iter().any(|c| c.name == p.calendar) { p.calendar = p.calendars[0].name.clone() }
    }
    // WBS tree; under each node its activities, then its child nodes (by sequence number).
    let wbs: Vec<&Node> = pr.all("WBS").collect();
    let acts: Vec<&Node> = pr.all("Activity").collect();
    let act_ids: HashSet<&str> = acts.iter().map(|a| a.val("ObjectId")).collect();
    let wbs_ids: HashSet<&str> = wbs.iter().map(|w| w.val("ObjectId")).collect();
    let mut kids: HashMap<&str, Vec<&Node>> = HashMap::new();
    for w in &wbs { kids.entry(Some(w.val("ParentObjectId")).filter(|x| wbs_ids.contains(x)).unwrap_or("")).or_default().push(w) }
    kids.values_mut().for_each(|v| v.sort_by_key(|w| w.val("SequenceNumber").parse::<i64>().unwrap_or(0)));
    let mut under: HashMap<&str, Vec<&Node>> = HashMap::new();
    for a in &acts { under.entry(Some(a.val("WBSObjectId")).filter(|x| wbs_ids.contains(x)).unwrap_or("")).or_default().push(a) }
    let cons = |s: &str| CONS.iter().find(|(_, n)| n.eq_ignore_ascii_case(s)).map(|(c, _)| *c);
    let mk = |a: &Node, level: u8| -> Task {
        let ty = a.val("Type");
        let num = |k: &str| a.val(k).parse::<f64>().ok();
        let dur = if ty.contains("Milestone") { 0 } else { (num("PlannedDuration").unwrap_or(0.0) * 60.0).round() as i64 };
        let ppc = round_pct(num("PhysicalPercentComplete").unwrap_or(0.0) * 100.0);
        let pt = match a.val("PercentCompleteType") { "Physical" => PctType::Physical, "Units" => PctType::Units, _ => PctType::Duration };
        let (target, remain) = (num("PlannedDuration").unwrap_or(0.0), num("RemainingDuration"));
        let pct = match remain { Some(r) if target > 0.0 && pt != PctType::Units => round_pct((1.0 - r / target) * 100.0), _ => ppc };
        let ct = cons(a.val("PrimaryConstraintType")).unwrap_or_default();
        let cd = a.val("PrimaryConstraintDate");
        Task {
            uid: a.val("ObjectId").parse().unwrap_or(0), name: a.val("Name").into(), code: a.val("Id").into(), level, dur,
            act_type: match ty { "Level of Effort" => ActType::Loe, "WBS Summary" => ActType::WbsSummary, "Resource Dependent" => ActType::ResourceDep, "Start Milestone" => ActType::StartMs, "Finish Milestone" => ActType::FinishMs, _ => ActType::Task },
            pct, phys: if pt == PctType::Physical { ppc.round() as u8 } else { 0 }, pct_type: pt,
            constraint: ct, cdate: if matches!(ct, Constraint::ASAP | Constraint::ALAP) { None } else { date(cd).map(|d| if matches!(ct, Constraint::MFO | Constraint::FNET | Constraint::FNLT) && cd.get(11..16) == Some("00:00") { d.pred_opt().unwrap_or(d) } else { d }) },
            deadline: if a.val("SecondaryConstraintType") == "Finish On or Before" { date(a.val("SecondaryConstraintDate")) } else { None },
            cal: cal_names.get(a.val("CalendarObjectId")).cloned(), act_start: date(a.val("ActualStartDate")), act_finish: date(a.val("ActualFinishDate")),
            ..Default::default()
        }
    };
    // Summary tasks take their WBS node's ObjectId as unique ID when no activity has it.
    let mut fresh = 1_000_000u32;
    let mut wbs_uid: HashMap<String, u32> = HashMap::new();
    #[allow(clippy::too_many_arguments)]
    fn walk<'a>(id: &'a str, level: u8, seen: &mut HashSet<&'a str>, p: &mut Project, kids: &HashMap<&str, Vec<&'a Node>>, under: &HashMap<&str, Vec<&'a Node>>, mk: &dyn Fn(&Node, u8) -> Task, sum: &mut dyn FnMut(&Node, u8) -> Task) {
        if !seen.insert(id) { return }
        for a in under.get(id).into_iter().flatten() { p.tasks.push(mk(a, level)) }
        for w in kids.get(id).into_iter().flatten() {
            let at = p.tasks.len();
            let s = sum(w, level);
            p.tasks.push(s);
            walk(w.val("ObjectId"), level.saturating_add(1), seen, p, kids, under, mk, sum);
            if p.tasks.len() == at + 1 { p.tasks.pop(); } // an empty WBS node
        }
    }
    let mut sum = |w: &Node, level: u8| {
        let uid = w.val("ObjectId").parse::<u32>().ok().filter(|u| !act_ids.contains(u.to_string().as_str()) && *u > 0).unwrap_or_else(|| { fresh += 1; fresh });
        wbs_uid.insert(w.val("ObjectId").to_string(), uid);
        Task { uid, name: w.val("Name").into(), code: w.val("Code").into(), level, ..Default::default() }
    };
    walk("", 0, &mut HashSet::new(), &mut p, &kids, &under, &mk, &mut sum);
    let pc = p.calendar.clone();
    p.tasks.iter_mut().filter(|t| t.cal.as_ref() == Some(&pc)).for_each(|t| t.cal = None);
    let idx: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    let mut dropped = 0;
    for r in pr.all("Relationship") {
        let (s, q): (u32, u32) = (r.val("SuccessorActivityObjectId").parse().unwrap_or(0), r.val("PredecessorActivityObjectId").parse().unwrap_or(0));
        let kind = match r.val("Type") { "Start to Start" => LinkType::SS, "Finish to Finish" => LinkType::FF, "Start to Finish" => LinkType::SF, _ => LinkType::FS };
        let lag = (r.val("Lag").parse::<f64>().unwrap_or(0.0) * 60.0).round() as i64;
        match (idx.get(&s), idx.contains_key(&q)) { (Some(&i), true) => p.tasks[i].preds.push(Link { pred: q, kind, lag, pct: false, elapsed: false }), _ => dropped += 1 }
    }
    if dropped > 0 { notes.push(format!("{dropped} relationships point to activities that are not in this project; they were left out.")) } // i18n
    for r in root.all("Resource") {
        let kind = match r.val("ResourceType") { "Material" => ResKind::Material, "Nonlabor" => ResKind::Cost, _ => ResKind::Work };
        let (id, name) = (r.val("Id"), r.val("Name"));
        p.resources.push(Resource { uid: r.val("ObjectId").parse().unwrap_or(0), name: if name.is_empty() { id.into() } else { name.into() }, code: if id == name { String::new() } else { id.into() }, kind, rate: r.val("PricePerUnit").parse().unwrap_or(0.0), ..Default::default() });
    }
    for a in pr.all("ResourceAssignment") {
        let (tu, ru): (u32, u32) = (a.val("ActivityObjectId").parse().unwrap_or(0), a.val("ResourceObjectId").parse().unwrap_or(0));
        if let Some(&i) = idx.get(&tu) { p.tasks[i].res.push(Assign { res: ru, units: a.val("PlannedUnitsPerTime").parse().unwrap_or(1.0), table: 0, ..Default::default() }) }
    }
    keep_rest(text, &root, pr, &wbs_uid, &cal_names, &mut p, file);
    p.normalize();
    Ok((p, notes))
}

/// Keeps what the file holds that the plan does not use, by object (see `carry`), with the file's
/// own IDs of the project, its calendars and WBS nodes (parts kept may refer to them).
fn other(read: &'static [&'static str]) -> impl Fn(&Node) -> bool { move |n| !read.contains(&n.name.as_str()) && !computed(&n.name) }

fn keep_rest(text: &str, root: &Node, pr: &Node, wbs_uid: &HashMap<String, u32>, cal_names: &HashMap<String, String>, p: &mut Project, file: &str) {
    let mut c = Carry { fmt: "pmxml".into(), file: file.into(), ..Default::default() };
    let start = root.raw(text);
    c.head.insert("root".into(), vec![start[..start.find('>').map_or(0, |k| k + 1)].to_string()]);
    let at = root.kids.iter().position(|k| std::ptr::eq(k, pr)).unwrap_or(0);
    let top = |r: std::ops::Range<usize>| root.kids[r].iter().filter(|k| !matches!(k.name.as_str(), "Calendar" | "Resource" | "Project")).map(|k| k.raw(text).to_string()).collect::<Vec<_>>();
    c.head.insert("top".into(), top(0..at));
    c.head.insert("end".into(), top(at + 1..root.kids.len()));
    let acts: HashSet<&str> = pr.all("Activity").map(|a| a.val("ObjectId")).collect();
    // The project's own parts; those of one activity (they name it) go with it.
    let mut own = vec![];
    for k in pr.kids.iter().filter(|k| other(&PROJ_READ)(k)) {
        match k.val("ActivityObjectId") { a if acts.contains(a) => c.objs.entry(format!("n:{a}")).or_default().push(k.raw(text).to_string()), _ => own.push(k.raw(text).to_string()) }
    }
    c.put("p".into(), own);
    c.ids.insert("p".into(), pr.val("ObjectId").to_string());
    for k in root.all("Calendar").chain(pr.all("Calendar")) {
        let Some(n) = cal_names.get(k.val("ObjectId")) else { continue };
        c.put(format!("c:{n}"), k.rest(text, other(&CAL_READ)));
        c.ids.insert(format!("c:{n}"), k.val("ObjectId").to_string());
    }
    for r in root.all("Resource") { c.put(format!("r:{}", r.val("ObjectId")), r.rest(text, other(&RES_READ))) }
    let have: HashSet<u32> = p.tasks.iter().map(|t| t.uid).collect();
    for w in pr.all("WBS") {
        let Some(u) = wbs_uid.get(w.val("ObjectId")).filter(|u| have.contains(u)) else { continue };
        c.put(format!("w:{u}"), w.rest(text, other(&WBS_READ)));
        c.ids.insert(format!("w:{u}"), w.val("ObjectId").to_string());
    }
    for a in pr.all("Activity") { c.put(format!("t:{}", a.val("ObjectId")), a.rest(text, other(&ACT_READ))) }
    for r in pr.all("Relationship") { c.put(format!("l:{}:{}", r.val("SuccessorActivityObjectId"), r.val("PredecessorActivityObjectId")), r.rest(text, other(&REL_READ))) }
    for a in pr.all("ResourceAssignment") { c.put(format!("a:{}:{}", a.val("ActivityObjectId"), a.val("ResourceObjectId")), a.rest(text, other(&ASN_READ))) }
    c.head.retain(|_, v| !v.is_empty());
    c.id = [pr.val("GUID"), pr.val("Id")].into_iter().find(|s| !s.is_empty()).unwrap_or("").to_string();
    p.carry = Shared::new(c);
}
