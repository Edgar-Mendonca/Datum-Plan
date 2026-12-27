//! Project XML (MSPDI): the XML exchange format many scheduling programs save.
use super::xml::{esc, parse, Node};
use crate::cal::{at, date_of, DAY};
use crate::model::*;
use crate::sched::Sched;
use std::collections::HashMap;
use std::fmt::Write;

fn dt(t: i64) -> String {
    format!("{}T{:02}:{:02}:00", date_of(t), t.rem_euclid(DAY) / 60, t.rem_euclid(60))
}

fn dur(m: i64) -> String {
    format!("PT{}H{}M0S", m / 60, m % 60)
}

/// "PT40H0M0S", "P2DT4H0M0S" → minutes (days count 24 hours, as MSPDI writes elapsed time).
fn read_dur(s: &str) -> i64 {
    let (mut v, mut n, mut time) = (0.0, String::new(), false);
    for ch in s.chars() {
        match ch {
            '0'..='9' | '.' => n.push(ch),
            'T' => time = true,
            'D' => { v += n.parse::<f64>().unwrap_or(0.0) * 1440.0; n.clear() }
            'H' => { v += n.parse::<f64>().unwrap_or(0.0) * 60.0; n.clear() }
            'M' if time => { v += n.parse::<f64>().unwrap_or(0.0); n.clear() }
            'S' => { v += n.parse::<f64>().unwrap_or(0.0) / 60.0; n.clear() }
            _ => n.clear(),
        }
    }
    v.round() as i64
}

fn date(s: &str) -> Option<chrono::NaiveDate> {
    s.get(..10).and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
}

pub(crate) const CONS: [Constraint; 8] = [Constraint::ASAP, Constraint::ALAP, Constraint::MSO, Constraint::MFO, Constraint::SNET, Constraint::SNLT, Constraint::FNET, Constraint::FNLT];
pub(crate) const LINKS: [LinkType; 4] = [LinkType::FF, LinkType::FS, LinkType::SF, LinkType::SS];

fn unit_code(u: Unit) -> u8 {
    match u { Unit::M => 3, Unit::H => 5, Unit::D => 7, Unit::W => 9, Unit::Mo => 11 }
}

fn hours_xml(out: &mut String, h: &Hours) {
    out.push_str("<WorkingTimes>");
    for (s, e) in h {
        let e = if *e >= 1440 { "00:00:00".to_string() } else { format!("{:02}:{:02}:00", e / 60, e % 60) };
        let _ = write!(out, "<WorkingTime><FromTime>{:02}:{:02}:00</FromTime><ToTime>{e}</ToTime></WorkingTime>", s / 60, s % 60);
    }
    out.push_str("</WorkingTimes>");
}

/// Critical chain fields in Project XML: Duration1–3 and Text2–3, named so they are found again.
const CCPM_ATTRS: [(u32, &str); 5] = [(188743783, "Safe Duration"), (188743784, "Focused Duration"), (188743785, "Buffer Size"), (188743734, "Buffer Type"), (188743737, "Buffer Chain")];
/** A started task's own duration (Duration4): the file's duration runs to its finish for other programs. */
const PLAN_DUR: (u32, &str) = (188743955, "Plan Duration");
/// A protected contract date (the task's deadline) as Flag20, named so it is found again.
const PROTECT: (u32, &str) = (188743965, "Protected Date");
/// Keep Dates travels in the alias of an otherwise unused text field: "Datum Plan Keep Dates: started on, unstarted off".
const KEEP: &str = "Datum Plan Keep Dates:";
const KEEP_FIELD: u32 = 188743740;
/// Elements read or written (by object), and values other programs compute from the dates, durations and
/// progress: neither is kept for saving back (the plan's own fields win; computed values would contradict them).
const ROOT_READ: [&str; 18] = ["SaveVersion", "Name", "Title", "ScheduleFromStart", "StartDate", "FinishDate", "CalendarUID", "MinutesPerDay", "MinutesPerWeek", "DaysPerMonth", "NewTasksAreManual", "StatusDate", "MoveRemainingStartsForward", "ExtendedAttributes", "Calendars", "Tasks", "Resources", "Assignments"];
const CAL_READ: [&str; 6] = ["UID", "Name", "IsBaseCalendar", "BaseCalendarUID", "WeekDays", "Exceptions"];
const TASK_READ: [&str; 40] = ["UID", "ID", "Name", "Active", "Manual", "Type", "IsNull", "WBS", "OutlineNumber", "OutlineLevel", "Start", "Finish", "Duration", "DurationFormat", "Milestone", "Summary",
    "Critical", "EarlyStart", "EarlyFinish", "LateStart", "LateFinish", "FreeSlack", "TotalSlack", "PercentComplete", "PhysicalPercentComplete", "EarnedValueMethod", "FixedCost", "FixedCostAccrual", "ConstraintType",
    "CalendarUID", "Cost", "ConstraintDate", "IgnoreResourceCalendar", "Deadline", "ActualStart", "ActualFinish", "Notes", "Text1", "PredecessorLink", "Baseline"];
const RES_READ: [&str; 18] = ["UID", "ID", "Name", "Type", "IsNull", "Initials", "Group", "MaterialLabel", "EmailAddress", "MaxUnits", "StandardRate", "StandardRateFormat", "OvertimeRate", "OvertimeRateFormat", "CostPerUse", "CalendarUID", "Rates", "AvailabilityPeriods"];
const ASN_READ: [&str; 9] = ["UID", "TaskUID", "ResourceUID", "ActualStart", "Finish", "Start", "Units", "Work", "WorkContour"];
fn computed(n: &str) -> bool {
    n.starts_with("Actual") || n.starts_with("Remaining") || n.ends_with("Variance") || n.starts_with("Overtime") || n.ends_with("Slack")
        || matches!(n, "Work" | "Cost" | "BCWS" | "BCWP" | "ACWP" | "CV" | "SV" | "PercentWorkComplete" | "TimephasedData" | "Resume" | "Stop" | "ResumeValid" | "CurrentDate" | "LastSaved" | "ManualStart" | "ManualFinish" | "ManualDuration" | "PeakUnits")
}
/// Elements that come last in their object (after its links and own values): saved back after ours.
fn tail(raw: &str) -> bool { matches!(crate::carry::tag(raw), "ExtendedAttribute" | "Baseline" | "OutlineCode" | "TimephasedData") }

/** Whether a started task goes out with its duration running from its actual start to its finish. */
fn spans(t: &Task) -> bool { t.act_start.is_some() && t.act_finish.is_none() && t.pct > 0.0 && t.pct < 100.0 }

pub fn write(p: &Project, s: &Sched, cost: &[f64]) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Project xmlns=\"http://schemas.microsoft.com/project\">\n");
    let cal_uid = |name: &str| p.calendars.iter().position(|c| c.name == name).map_or(1, |k| k + 1);
    // The project calendar's working days a week (a 7-day calendar is 7 x the day, months of 30 days).
    let week_days = p.calendars.iter().find(|c| c.name == p.calendar).map_or(5, |c| c.week.iter().filter(|d| !d.is_empty()).count()).max(1);
    // Level-of-effort tasks have no equal in the format: they go out as fixed bars, and links into or out of them are left out.
    let loe: std::collections::HashSet<u32> = p.tasks.iter().filter(|t| t.act_type == ActType::Loe).map(|t| t.uid).collect();
    // What the file the plan came from held that Datum Plan does not use, written back with it.
    let none = crate::carry::Carry::default();
    let cy: &crate::carry::Carry = if p.carry.fmt == "xml" { &p.carry } else { &none };
    let put = |o: &mut String, v: &[String], f: &dyn Fn(&String) -> bool| v.iter().filter(|x| f(x)).for_each(|x| o.push_str(x));
    let _ = write!(o, "<SaveVersion>14</SaveVersion><Name>{0}.xml</Name><Title>{0}</Title><ScheduleFromStart>1</ScheduleFromStart><StartDate>{1}</StartDate><FinishDate>{2}</FinishDate>\
<CalendarUID>{3}</CalendarUID><MinutesPerDay>{4}</MinutesPerDay><MinutesPerWeek>{5}</MinutesPerWeek><DaysPerMonth>{7}</DaysPerMonth><NewTasksAreManual>{6}</NewTasksAreManual>",
        esc(&p.name), dt(s.start), dt(s.finish), cal_uid(&p.calendar), p.day_min, p.day_min as usize * week_days, p.manual_default as u8, match week_days { 7.. => 30, 6 => 26, _ => 20 });
    if let Some(st) = p.status {
        let _ = write!(o, "<StatusDate>{}</StatusDate>", dt(at(st) + 17 * 60));
    }
    // Keep Dates: the other program's own setting for started work, and the plan's two switches for the way back.
    let _ = write!(o, "<MoveRemainingStartsForward>{}</MoveRemainingStartsForward>", !p.opts.keep_started as u8);
    put(&mut o, cy.top("p"), &|_| true);
    o.push_str("\n<ExtendedAttributes>");
    let on = |b: bool| if b { "on" } else { "off" };
    let _ = write!(o, "<ExtendedAttribute><FieldID>{}</FieldID><FieldName>Text4</FieldName><Alias>{KEEP} started {}, unstarted {}</Alias></ExtendedAttribute>", KEEP_FIELD, on(p.opts.keep_started), on(p.opts.keep_unstarted));
    // Critical chain fields (and started tasks' own durations) as extended attributes, so the file comes back with them.
    if p.tasks.iter().any(|t| t.safe > 0 || t.focused > 0 || t.buffer.is_some() || spans(t)) {
        let _ = write!(o, "<ExtendedAttribute><FieldID>{}</FieldID><FieldName>Duration4</FieldName><Alias>{}</Alias></ExtendedAttribute>", PLAN_DUR.0, PLAN_DUR.1);
        for (id, name) in CCPM_ATTRS {
            let _ = write!(o, "<ExtendedAttribute><FieldID>{id}</FieldID><FieldName>{}</FieldName><Alias>{name}</Alias></ExtendedAttribute>", if id > 188743780 { format!("Duration{}", id - 188743782) } else { format!("Text{}", (id - 188743731) / 3 + 1) });
        }
    }
    if p.tasks.iter().any(|t| t.protect) {
        let _ = write!(o, "<ExtendedAttribute><FieldID>{}</FieldID><FieldName>Flag20</FieldName><Alias>{}</Alias></ExtendedAttribute>", PROTECT.0, PROTECT.1);
    }
    put(&mut o, cy.top("ea"), &|_| true);
    o.push_str("</ExtendedAttributes>");
    o.push_str("\n<Calendars>");
    for (k, c) in p.calendars.iter().enumerate() {
        let _ = write!(o, "<Calendar><UID>{}</UID><Name>{}</Name><IsBaseCalendar>1</IsBaseCalendar><BaseCalendarUID>-1</BaseCalendarUID><WeekDays>", k + 1, esc(&c.name));
        for (i, h) in c.week.iter().enumerate() {
            let _ = write!(o, "<WeekDay><DayType>{}</DayType><DayWorking>{}</DayWorking>", (i + 1) % 7 + 1, !h.is_empty() as u8);
            if !h.is_empty() {
                hours_xml(&mut o, h);
            }
            o.push_str("</WeekDay>");
        }
        o.push_str("</WeekDays><Exceptions>");
        for e in &c.exceptions {
            let _ = write!(o, "<Exception><EnteredByOccurrences>0</EnteredByOccurrences><TimePeriod><FromDate>{}T00:00:00</FromDate><ToDate>{}T23:59:00</ToDate></TimePeriod>\
<Occurrences>1</Occurrences><Name>{}</Name><Type>1</Type><DayWorking>{}</DayWorking>", e.from, e.to, esc(&e.name), !e.hours.is_empty() as u8);
            if !e.hours.is_empty() {
                hours_xml(&mut o, &e.hours);
            }
            o.push_str("</Exception>");
        }
        o.push_str("</Exceptions>");
        put(&mut o, cy.of(&format!("c:{}", c.name)), &|_| true);
        o.push_str("</Calendar>");
    }
    // Each person with their own working time: a resource calendar on their base calendar, with their leave.
    let base_uid = |r: &Resource| p.calendars.iter().position(|c| Some(&c.name) == r.cal.as_ref()).or_else(|| p.calendars.iter().position(|c| c.name == p.calendar)).unwrap_or(0) + 1;
    for (k, r) in p.resources.iter().enumerate().filter(|(_, r)| r.kind == ResKind::Work) {
        let _ = write!(o, "<Calendar><UID>{}</UID><Name>{}</Name><IsBaseCalendar>0</IsBaseCalendar><BaseCalendarUID>{}</BaseCalendarUID><Exceptions>", 1000 + k, esc(&r.name), base_uid(r));
        for e in &r.exceptions {
            let _ = write!(o, "<Exception><EnteredByOccurrences>0</EnteredByOccurrences><TimePeriod><FromDate>{}T00:00:00</FromDate><ToDate>{}T23:59:00</ToDate></TimePeriod>\
<Occurrences>1</Occurrences><Name>{}</Name><Type>1</Type><DayWorking>{}</DayWorking>", e.from, e.to, esc(&e.name), !e.hours.is_empty() as u8);
            if !e.hours.is_empty() {
                hours_xml(&mut o, &e.hours);
            }
            o.push_str("</Exception>");
        }
        o.push_str("</Exceptions>");
        put(&mut o, cy.of(&format!("k:{}", r.uid)), &|_| true);
        o.push_str("</Calendar>");
    }
    o.push_str("</Calendars>\n<Tasks>");
    put(&mut o, cy.top("task0"), &|_| true);
    let (mut wbs, held): (Vec<u32>, _) = (vec![], super::ext_held(p));
    for (i, t) in p.tasks.iter().enumerate() {
        let lv = t.level as usize;
        wbs.truncate(lv + 1);
        wbs.resize(lv + 1, 0);
        wbs[lv] += 1;
        let num = wbs.iter().map(u32::to_string).collect::<Vec<_>>().join(".");
        let (dn, cons, cdate) = super::held(p, s, i, held[i]);
        let is_loe = loe.contains(&t.uid);
        // A started task's duration runs from its actual start to its finish (the work left after the
        // status date included): other programs keep a started task's duration, so its finish stays.
        let started = spans(t) && !s.summary[i];
        let (cons, cdate_at) = if is_loe && !s.summary[i] { (Constraint::SNET, Some(dt(s.es[i]))) }
            else if held[i] && t.act_start.is_none() && !s.summary[i] && matches!(t.constraint, Constraint::ASAP | Constraint::SNET) {
                // held by a link to another plan: its exact start (a milestone at a day's end: its finish)
                (cons, Some(dt(if cons == Constraint::FNET { s.ef[i] } else { s.es[i] })))
            } else { (cons, None) };
        let (sum, d) = (s.summary[i], if s.summary[i] || ((is_loe || started) && !s.summary[i]) { s.cals[s.ci[i]].between(s.es[i], s.ef[i]) } else { dn });
        let _ = write!(o, "<Task><UID>{}</UID><ID>{}</ID><Name>{}</Name><Active>{}</Active><Manual>{}</Manual><Type>{}</Type><IsNull>0</IsNull><WBS>{num}</WBS><OutlineNumber>{num}</OutlineNumber>\
<OutlineLevel>{}</OutlineLevel><Start>{}</Start><Finish>{}</Finish><Duration>{}</Duration><DurationFormat>{}</DurationFormat><Milestone>{}</Milestone><Summary>{}</Summary>\
<Critical>{}</Critical><EarlyStart>{}</EarlyStart><EarlyFinish>{}</EarlyFinish><LateStart>{}</LateStart><LateFinish>{}</LateFinish><FreeSlack>{}</FreeSlack><TotalSlack>{}</TotalSlack><PercentComplete>{}</PercentComplete><PhysicalPercentComplete>{}</PhysicalPercentComplete><EarnedValueMethod>{}</EarnedValueMethod>\
<FixedCost>{}</FixedCost><FixedCostAccrual>{}</FixedCostAccrual><ConstraintType>{}</ConstraintType><CalendarUID>{}</CalendarUID><Cost>{:.2}</Cost>",
            // with people on it, Fixed Duration: the duration stays and the work is spread over it
            t.uid, i + 1, esc(&t.name), !t.inactive as u8, t.manual as u8, if t.res.is_empty() { 0 } else { 1 }, lv + 1, dt(s.es[i]), dt(s.ef[i]), dur(d), unit_code(t.unit) + t.elapsed as u8, (!sum && d == 0) as u8, sum as u8,
            // float in tenths of a minute, as the format counts it
            s.critical(p, i) as u8, dt(s.es[i]), dt(s.ef[i]), dt(s.ls[i]), dt(s.lf[i]), s.ff[i] * 10, s.tf[i] * 10, pct_whole(t.pct), t.phys, (t.pct_type == PctType::Physical) as u8, t.fixed_cost, match t.accrual { Accrual::Start => 1, Accrual::Prorated => 2, Accrual::End => 3 }, CONS.iter().position(|c| *c == cons).unwrap_or(0), t.cal.as_deref().map_or(-1, |c| cal_uid(c) as i64), cost[i]);
        if let Some(c) = cdate_at {
            let _ = write!(o, "<ConstraintDate>{c}</ConstraintDate>");
        } else if let Some(c) = cdate {
            // A finish constraint holds the end of the day, as the deadline does.
            let h = if matches!(cons, Constraint::MFO | Constraint::FNET | Constraint::FNLT) { 17 } else { 8 };
            let _ = write!(o, "<ConstraintDate>{c}T{h:02}:00:00</ConstraintDate>");
        }
        if t.ignore_rc {
            o.push_str("<IgnoreResourceCalendar>1</IgnoreResourceCalendar>");
        }
        if let Some(c) = t.deadline {
            let _ = write!(o, "<Deadline>{}T17:00:00</Deadline>", c);
        }
        if let Some(a) = t.act_start {
            let _ = write!(o, "<ActualStart>{}</ActualStart>", dt(at(a) + 8 * 60));
        }
        if let Some(a) = t.act_finish {
            let _ = write!(o, "<ActualFinish>{}</ActualFinish>", dt(at(a) + 17 * 60));
        }
        if !t.notes.is_empty() {
            let _ = write!(o, "<Notes>{}</Notes>", esc(&t.notes));
        }
        if !t.code.is_empty() {
            let _ = write!(o, "<Text1>{}</Text1>", esc(&t.code));
        }
        let kept = cy.of(&format!("t:{}", t.uid));
        put(&mut o, kept, &|x| !tail(x));
        for l in t.preds.iter().filter(|l| !is_loe && !loe.contains(&l.pred)) {
            let _ = write!(o, "<PredecessorLink><PredecessorUID>{}</PredecessorUID><Type>{}</Type><CrossProject>0</CrossProject><LinkLag>{}</LinkLag><LagFormat>{}</LagFormat></PredecessorLink>",
                l.pred, LINKS.iter().position(|k| *k == l.kind).unwrap(), l.lag * 10, if l.pct { 19 } else if l.elapsed { 8 } else { 7 });
        }
        let attr = |o: &mut String, id: u32, v: &str| { let _ = write!(o, "<ExtendedAttribute><FieldID>{id}</FieldID><Value>{v}</Value></ExtendedAttribute>"); };
        if started { attr(&mut o, PLAN_DUR.0, &dur(dn)) }
        if t.protect { attr(&mut o, PROTECT.0, "1") }
        if t.safe > 0 { attr(&mut o, CCPM_ATTRS[0].0, &dur(t.safe)) }
        if t.focused > 0 { attr(&mut o, CCPM_ATTRS[1].0, &dur(t.focused)) }
        if let Some(b) = &t.buffer {
            attr(&mut o, CCPM_ATTRS[2].0, &dur(b.size));
            attr(&mut o, CCPM_ATTRS[3].0, b.kind.label());
            attr(&mut o, CCPM_ATTRS[4].0, &b.chain.iter().map(u32::to_string).collect::<Vec<_>>().join(" "));
        }
        put(&mut o, kept, &|x| crate::carry::tag(x) == "ExtendedAttribute");
        for (n, b) in &t.bls {
            let _ = write!(o, "<Baseline><Number>{n}</Number><Start>{}</Start><Finish>{}</Finish><Duration>{}</Duration><Cost>{:.2}</Cost>{}</Baseline>", dt(b.start), dt(b.finish), dur(b.dur), b.cost, b.work.map_or(String::new(), |w| format!("<Work>{}</Work>", dur(w.round() as i64))));
        }
        put(&mut o, kept, &|x| tail(x) && crate::carry::tag(x) != "ExtendedAttribute");
        o.push_str("</Task>\n");
    }
    o.push_str("</Tasks>\n<Resources>");
    for (k, r) in p.resources.iter().enumerate() {
        let ty = match r.kind { ResKind::Work => 1, ResKind::Material => 0, ResKind::Cost => 2 };
        let _ = write!(o, "<Resource><UID>{}</UID><ID>{}</ID><Name>{}</Name><Type>{ty}</Type><IsNull>0</IsNull><Initials>{}</Initials><Group>{}</Group><MaterialLabel>{}</MaterialLabel>\
<EmailAddress>{}</EmailAddress><MaxUnits>{:.2}</MaxUnits><StandardRate>{}</StandardRate><StandardRateFormat>2</StandardRateFormat><OvertimeRate>{}</OvertimeRate><OvertimeRateFormat>2</OvertimeRateFormat><CostPerUse>{}</CostPerUse>{}",
            r.uid, k + 1, esc(&r.name), esc(&r.initials), esc(&r.group), esc(&r.label), esc(&r.email), r.max, r.rate, r.ovt, r.per_use, if r.kind == ResKind::Work { format!("<CalendarUID>{}</CalendarUID>", 1000 + k) } else { String::new() });
        put(&mut o, cy.of(&format!("r:{}", r.uid)), &|_| true);
        o.push_str("</Resource>");
    }
    o.push_str("</Resources>\n<Assignments>");
    let mut n = 1;
    for (i, t) in p.tasks.iter().enumerate() {
        for a in &t.res {
            // A custom curve has no code of its own in the format: it goes out as flat.
            let wc = Contour::ALL[..8].iter().position(|c| *c == a.contour).unwrap_or(0);
            // An assignment carries its task's dates: without them other programs put it, and its task, at the project start.
            let _ = write!(o, "<Assignment><UID>{n}</UID><TaskUID>{}</TaskUID><ResourceUID>{}</ResourceUID>{}<Finish>{}</Finish><Start>{}</Start><Units>{}</Units><Work>{}</Work><WorkContour>{wc}</WorkContour>",
                t.uid, a.res, t.act_start.map_or(String::new(), |d| format!("<ActualStart>{}</ActualStart>", dt(at(d) + 8 * 60))), dt(s.ef[i]), dt(s.es[i]), a.units, dur(if a.daily.is_empty() { (t.dur as f64 * a.units) as i64 } else { a.daily.iter().sum::<f64>().round() as i64 }));
            put(&mut o, cy.of(&format!("a:{}:{}", t.uid, a.res)), &|_| true);
            o.push_str("</Assignment>");
            n += 1;
        }
    }
    o.push_str("</Assignments>\n</Project>\n");
    o
}

fn read_hours(n: &Node) -> Hours {
    n.get("WorkingTimes").map_or(vec![], |w| w.all("WorkingTime").filter_map(|t| {
        let m = |s: &str| -> Option<u16> { Some(s.get(..2)?.parse::<u16>().ok()? * 60 + s.get(3..5)?.parse::<u16>().ok()?) };
        let (a, b) = (m(t.val("FromTime"))?, m(t.val("ToTime"))?);
        Some((a, if b == 0 { 1440 } else { b }))
    }).collect())
}

pub fn read(text: &str) -> Result<Project, String> { read_notes(text).map(|x| x.0) }

/// Reads a Project XML file and notes what was changed or left out on the way in.
pub fn read_notes(text: &str) -> Result<(Project, Vec<String>), String> {
    let (mut notes, mut elapsed, mut late_bl) = (vec![], 0, 0);
    let root = parse(text)?;
    if root.name != "Project" {
        return Err("This XML file is not a project XML file.".into());
    }
    let start = date(root.val("StartDate")).unwrap_or_else(|| chrono::Local::now().date_naive());
    let name = [root.val("Title"), root.val("Name").trim_end_matches(".xml")].into_iter().find(|s| !s.is_empty()).unwrap_or("Imported project");
    let mut p = Project::new(name, start);
    p.status = date(root.val("StatusDate"));
    // Keep Dates: as the plan was written by Datum Plan; else as the program that writes Project XML
    // schedules (unfinished work stays where planned; started work moves only with its own setting on).
    let keep = root.get("ExtendedAttributes").into_iter().flat_map(|x| x.all("ExtendedAttribute")).map(|a| a.val("Alias")).find(|a| a.starts_with(KEEP)).map(|a| (a.contains(" started on"), a.contains("unstarted on")));
    (p.opts.keep_started, p.opts.keep_unstarted) = keep.unwrap_or((root.val("MoveRemainingStartsForward") != "1", true));
    if p.status.is_some() && keep.is_none() {
        notes.push(format!("Keep Dates: unfinished work stays on its planned dates when the status date passes it{}, as in the program that wrote the file (Progress › Keep Dates to change it).", if p.opts.keep_started { "" } else { " (started work moves after it)" }));
    }
    p.day_min = root.val("MinutesPerDay").parse().unwrap_or(480);
    p.manual_default = root.val("NewTasksAreManual") == "1";
    let mut cal_names: HashMap<String, String> = HashMap::new();
    let mut res_cals: HashMap<String, (Option<String>, Vec<Exception>)> = HashMap::new();
    if let Some(cs) = root.get("Calendars") {
        let mut cals = vec![];
        for c in cs.all("Calendar").filter(|c| c.val("IsBaseCalendar") != "0") {
            let mut cal = Calendar::standard(c.val("Name"));
            if cal.name.is_empty() || cals.iter().any(|x: &Calendar| x.name == cal.name) {
                cal.name = format!("Calendar {}", c.val("UID"));
            }
            for wd in c.get("WeekDays").into_iter().flat_map(|w| w.all("WeekDay")) {
                let ty: usize = wd.val("DayType").parse().unwrap_or(0);
                let h = if wd.val("DayWorking") == "1" { read_hours(wd) } else { vec![] };
                if (1..=7).contains(&ty) {
                    cal.week[(ty + 5) % 7] = if h.is_empty() && wd.val("DayWorking") == "1" { STD_HOURS.to_vec() } else { h };
                } else if ty == 0 {
                    if let Some(tp) = wd.get("TimePeriod") {
                        if let (Some(f), Some(t)) = (date(tp.val("FromDate")), date(tp.val("ToDate"))) {
                            cal.exceptions.push(Exception { name: "Exception".into(), from: f, to: t, hours: read_hours(wd) });
                        }
                    }
                }
            }
            for e in c.get("Exceptions").into_iter().flat_map(|x| x.all("Exception")) {
                if let Some(tp) = e.get("TimePeriod") {
                    if let (Some(f), Some(t)) = (date(tp.val("FromDate")), date(tp.val("ToDate"))) {
                        let h = if e.val("DayWorking") == "1" { read_hours(e) } else { vec![] };
                        cal.exceptions.push(Exception { name: e.val("Name").to_string(), from: f, to: t, hours: h });
                    }
                }
            }
            cal_names.insert(c.val("UID").to_string(), cal.name.clone());
            cals.push(cal);
        }
        // Resource calendars: a base calendar and the person's own exceptions (leave). One with
        // its own working week becomes a calendar of its own.
        for c in cs.all("Calendar").filter(|c| c.val("IsBaseCalendar") == "0") {
            let exc: Vec<Exception> = c.get("Exceptions").into_iter().flat_map(|x| x.all("Exception")).filter_map(|e| {
                let tp = e.get("TimePeriod")?;
                Some(Exception { name: e.val("Name").to_string(), from: date(tp.val("FromDate"))?, to: date(tp.val("ToDate"))?, hours: if e.val("DayWorking") == "1" { read_hours(e) } else { vec![] } })
            }).collect();
            let base = cal_names.get(c.val("BaseCalendarUID")).cloned();
            let week: Vec<_> = c.get("WeekDays").into_iter().flat_map(|w| w.all("WeekDay")).filter(|wd| (1..=7).contains(&wd.val("DayType").parse::<usize>().unwrap_or(0))).collect();
            if week.is_empty() {
                res_cals.insert(c.val("UID").to_string(), (base, exc));
            } else {
                let mut cal = base.and_then(|b| cals.iter().find(|x: &&Calendar| x.name == b).cloned()).unwrap_or_else(|| Calendar::standard(""));
                cal.name = format!("{} (own)", c.val("Name"));
                for wd in week {
                    let ty: usize = wd.val("DayType").parse().unwrap_or(1);
                    cal.week[(ty + 5) % 7] = if wd.val("DayWorking") == "1" { let h = read_hours(wd); if h.is_empty() { STD_HOURS.to_vec() } else { h } } else { vec![] };
                }
                cal_names.insert(c.val("UID").to_string(), cal.name.clone());
                res_cals.insert(c.val("UID").to_string(), (Some(cal.name.clone()), exc));
                cals.push(cal);
            }
        }
        if !cals.is_empty() {
            p.calendars = cals;
            if let Some(n) = cal_names.get(root.val("CalendarUID")) {
                p.calendar = n.clone();
            }
        }
    }
    // Extended attributes this file names as critical chain fields.
    let ccpm_id = |name: &str| root.get("ExtendedAttributes").into_iter().flat_map(|x| x.all("ExtendedAttribute")).find(|a| a.val("Alias").eq_ignore_ascii_case(name)).map(|a| a.val("FieldID").to_string());
    let ids: Vec<Option<String>> = CCPM_ATTRS.iter().map(|(_, n)| ccpm_id(n)).collect();
    let plan_dur = ccpm_id(PLAN_DUR.1);
    let protect = ccpm_id(PROTECT.1);
    let mut chains: Vec<(u32, String)> = vec![];
    let unit = |c: &str| match c { "3" | "4" => Unit::M, "5" | "6" => Unit::H, "9" | "10" => Unit::W, "11" | "12" => Unit::Mo, _ => Unit::D };
    let mut tasks: Vec<(i64, Task)> = vec![];
    for t in root.get("Tasks").into_iter().flat_map(|x| x.all("Task")) {
        let uid: u32 = t.val("UID").parse().unwrap_or(0);
        if uid == 0 || t.val("IsNull") == "1" || t.val("OutlineLevel") == "0" {
            continue;
        }
        let mut k = Task {
            uid, name: t.val("Name").to_string(), ignore_rc: t.val("IgnoreResourceCalendar") == "1",
            level: t.val("OutlineLevel").parse::<u8>().unwrap_or(1).saturating_sub(1),
            dur: read_dur(t.val("Duration")), unit: unit(t.val("DurationFormat")), elapsed: matches!(t.val("DurationFormat"), "4" | "6" | "8" | "10" | "12"),
            phys: t.val("PhysicalPercentComplete").parse().unwrap_or(0), pct_type: if t.val("EarnedValueMethod") == "1" { PctType::Physical } else { PctType::Duration },
            fixed_cost: t.val("FixedCost").parse().unwrap_or(0.0), accrual: match t.val("FixedCostAccrual") { "1" => Accrual::Start, "3" => Accrual::End, _ => Accrual::Prorated },
            pct: t.val("PercentComplete").parse().unwrap_or(0.0),
            constraint: t.val("ConstraintType").parse::<usize>().ok().and_then(|i| CONS.get(i).copied()).unwrap_or_default(),
            cdate: date(t.val("ConstraintDate")), deadline: date(t.val("Deadline")),
            manual: t.val("Manual") == "1", inactive: t.val("Active") == "0",
            cal: cal_names.get(t.val("CalendarUID")).cloned(),
            act_start: date(t.val("ActualStart")), act_finish: date(t.val("ActualFinish")),
            code: t.val("Text1").to_string(), notes: t.get("Notes").map_or(String::new(), |n| n.text.clone()),
            ..Default::default()
        };
        if k.manual {
            k.mstart = date(t.val("Start"));
        }
        let mut buf = (None, None, String::new());
        for a in t.all("ExtendedAttribute") {
            if plan_dur.as_deref() == Some(a.val("FieldID")) { k.dur = read_dur(a.val("Value")); continue }
            if protect.as_deref() == Some(a.val("FieldID")) { k.protect = matches!(a.val("Value"), "1" | "true" | "Yes" | "yes"); continue }
            let Some(w) = ids.iter().position(|x| x.as_deref() == Some(a.val("FieldID"))) else { continue };
            let v = a.val("Value");
            match w { 0 => k.safe = read_dur(v), 1 => k.focused = read_dur(v), 2 => buf.0 = Some(read_dur(v)), 3 => buf.1 = Some(v.to_string()), _ => buf.2 = v.to_string() }
        }
        if let Some(kind) = buf.1 {
            use crate::ccpm::BufKind as K;
            let kind = match kind.as_str() { "Feeding" => K::Feeding, "Milestone" => K::Milestone, "Phase" => K::Phase, "Resource" => K::Resource, _ => K::Project };
            k.buffer = Some(crate::ccpm::Buffer { kind, size: buf.0.unwrap_or(k.dur), chain: buf.2.split_whitespace().filter_map(|x| x.parse().ok()).collect(), ..Default::default() });
            chains.push((uid, buf.2));
        }
        // A finish constraint at 00:00 is the end of the day before.
        if matches!(k.constraint, Constraint::MFO | Constraint::FNET | Constraint::FNLT) && t.val("ConstraintDate").get(11..16) == Some("00:00") {
            k.cdate = k.cdate.and_then(|d| d.pred_opt());
        }
        if matches!(k.constraint, Constraint::ASAP | Constraint::ALAP) {
            k.cdate = None;
        }
        for l in t.all("PredecessorLink") {
            if let Ok(pred) = l.val("PredecessorUID").parse() {
                let lag = l.val("LinkLag").parse::<i64>().unwrap_or(0) / 10;
                let pct = matches!(l.val("LagFormat"), "19" | "20");
                // An elapsed lag stays clock time; an elapsed percent lag is kept as a percent of the working duration.
                elapsed += (l.val("LagFormat") == "20") as usize;
                k.preds.push(Link { pred, kind: l.val("Type").parse::<usize>().ok().and_then(|i| LINKS.get(i).copied()).unwrap_or(LinkType::FS), lag, pct, elapsed: matches!(l.val("LagFormat"), "4" | "6" | "8" | "10" | "12") });
            }
        }
        for b in t.all("Baseline") {
            let Ok(n) = b.val("Number").parse::<u8>() else { continue };
            if n > 10 { late_bl += 1 }
            if let (Some(bs), Some(bf), true) = (date(b.val("Start")), date(b.val("Finish")), n <= 10) {
                let tm = |s: &str| s.get(11..16).and_then(|x| Some(x.get(..2)?.parse::<i64>().ok()? * 60 + x.get(3..)?.parse::<i64>().ok()?)).unwrap_or(0);
                k.bls.insert(n, Baseline { start: at(bs) + tm(b.val("Start")), finish: at(bf) + tm(b.val("Finish")), dur: read_dur(b.val("Duration")), cost: b.val("Cost").parse().unwrap_or(0.0), work: (!b.val("Work").is_empty()).then(|| read_dur(b.val("Work")) as f64), res: vec![] });
            }
        }
        tasks.push((t.val("ID").parse().unwrap_or(i64::MAX), k));
    }
    tasks.sort_by_key(|(id, _)| *id);
    p.tasks = tasks.into_iter().map(|(_, t)| t).collect();
    for r in root.get("Resources").into_iter().flat_map(|x| x.all("Resource")) {
        let uid: u32 = r.val("UID").parse().unwrap_or(0);
        if uid == 0 || r.val("IsNull") == "1" || r.val("Name").is_empty() {
            continue;
        }
        p.resources.push(Resource {
            uid, name: r.val("Name").into(), group: r.val("Group").into(), label: r.val("MaterialLabel").into(),
            kind: match r.val("Type") { "0" => ResKind::Material, "2" => ResKind::Cost, _ => ResKind::Work },
            max: r.val("MaxUnits").parse().unwrap_or(1.0), rate: r.val("StandardRate").parse().unwrap_or(0.0), per_use: r.val("CostPerUse").parse().unwrap_or(0.0),
            initials: r.val("Initials").into(), email: r.val("EmailAddress").into(), ovt: r.val("OvertimeRate").parse().unwrap_or(0.0),
            cal: res_cals.get(r.val("CalendarUID")).and_then(|x| x.0.clone()).or_else(|| cal_names.get(r.val("CalendarUID")).cloned()).filter(|c| *c != p.calendar),
            exceptions: res_cals.get(r.val("CalendarUID")).map(|x| x.1.clone()).unwrap_or_default(),
            ..Default::default()
        });
    }
    // Project XML files always schedule on resource calendars: keep that when people have their own.
    if p.resources.iter().any(|r| r.cal.is_some() || !r.exceptions.is_empty()) {
        p.opts.res_cals = true;
    }
    // Multiple critical paths (a setting the file does not carry): every task with no successor that
    // ends before the project's finish shows no float in the file. Then each chain ends its own path.
    {
        let all: Vec<&Node> = root.get("Tasks").into_iter().flat_map(|t| t.all("Task")).collect();
        let preds: std::collections::HashSet<&str> = all.iter().flat_map(|t| t.all("PredecessorLink")).map(|l| l.val("PredecessorUID")).collect();
        // A task has a successor when it, or a summary above it, has one.
        let linked: std::collections::HashSet<&str> = all.iter().filter(|t| preds.contains(t.val("UID"))).map(|t| t.val("OutlineNumber")).collect();
        let has_succ = |t: &Node| { let n = t.val("OutlineNumber"); linked.contains(n) || n.match_indices('.').any(|(k, _)| linked.contains(&n[..k])) };
        let tasks: Vec<&Node> = all.iter().copied().filter(|t| t.val("Summary") != "1" && t.val("Finish").len() >= 10).collect();
        let last = tasks.iter().map(|t| &t.val("Finish")[..10]).max().unwrap_or("");
        let ends: Vec<&&Node> = tasks.iter().filter(|t| !has_succ(t) && !t.val("TotalSlack").is_empty()).collect();
        let early = ends.iter().filter(|t| &t.val("Finish")[..10] < last).count();
        if early >= 1 && ends.iter().all(|t| t.val("TotalSlack").parse::<f64>().is_ok_and(|x| x <= 0.0)) {
            p.opts.multi_critical = true;
            notes.push(format!("Multiple critical paths is on: the file shows no float on {early} task(s) with no successor that end before the project finish, so each of them ends its own critical path (Schedule Options)."));
        }
    }
    let idx: std::collections::HashMap<u32, usize> = p.tasks.iter().enumerate().rev().map(|(i, t)| (t.uid, i)).collect();
    for a in root.get("Assignments").into_iter().flat_map(|x| x.all("Assignment")) {
        let (tu, ru): (u32, u32) = (a.val("TaskUID").parse().unwrap_or(0), a.val("ResourceUID").parse().unwrap_or(0));
        if let Some(t) = idx.get(&tu).map(|&i| &mut p.tasks[i]) {
            let contour = a.val("WorkContour").parse::<usize>().ok().filter(|&k| k < 8).map_or(Contour::Flat, |k| Contour::ALL[k]);
            t.res.push(Assign { res: ru, units: a.val("Units").parse().unwrap_or(1.0), table: 0, contour, ..Default::default() });
        }
    }
    let uids: std::collections::HashSet<u32> = p.tasks.iter().map(|t| t.uid).collect();
    let missing: usize = p.tasks.iter_mut().map(|t| { let n = t.preds.len(); t.preds.retain(|l| uids.contains(&l.pred)); n - t.preds.len() }).sum();
    if missing > 0 { notes.push(format!("{missing} links point to tasks that are not in the file; they were left out.")) }
    if elapsed > 0 { notes.push(format!("{elapsed} links have an elapsed percent lag; Datum Plan counts each as that percent of the predecessor's working duration, on the lag calendar.")) }
    if late_bl > 0 { notes.push(format!("{late_bl} baseline values beyond Baseline 10 were left out.")) }
    keep_rest(text, &root, &mut p, &ids.into_iter().flatten().chain(plan_dur).chain(protect).collect::<Vec<String>>());
    p.normalize();
    if !chains.is_empty() { ccpm_back(&mut p, &mut notes) }
    Ok((p, notes))
}

/// A file with critical chain buffers comes back with critical chain on: the chains, what each
/// buffer protects, where its chain ended (less what the buffer has given up) and the late feeding chains.
fn ccpm_back(p: &mut Project, notes: &mut Vec<String>) {
    use crate::ccpm::BufKind as K;
    let Ok(s) = crate::sched::schedule(p) else { return };
    let mut c = crate::ccpm::Ccpm { on: true, level: false, ..Default::default() };
    for i in 0..p.tasks.len() {
        let Some(b) = p.tasks[i].buffer.clone() else { continue };
        let uid = p.tasks[i].uid;
        // What it protects: the task it holds back, or (a resource buffer) the task it comes before.
        let feeds = if b.kind == K::Resource { p.tasks[i].preds.first().map_or(0, |l| l.pred) } else { p.tasks.iter().find(|t| t.preds.iter().any(|l| l.pred == uid)).map_or(0, |t| t.uid) };
        let end = p.tasks[i].preds.first().and_then(|l| p.idx(l.pred)).map_or(s.es[i], |j| s.ef[j]);
        let used = if b.kind == K::Resource { 0 } else { (b.size - p.tasks[i].dur).max(0) };
        let planned = s.cals[s.ci[i]].sub(end, used);
        match b.kind {
            K::Project => { c.chain = b.chain.clone(); c.committed = Some(crate::cal::date_of(s.ef[i] - 1)); c.focused_finish = Some(crate::cal::date_of(end - 1)) }
            K::Phase => c.others.push(b.chain.clone()),
            K::Feeding => c.alap.extend(b.chain.iter().copied().filter(|u| p.idx(*u).is_some_and(|j| p.tasks[j].constraint == Constraint::ALAP))),
            _ => {}
        }
        let bb = p.tasks[i].buffer.as_mut().unwrap();
        (bb.feeds, bb.planned, bb.used) = (feeds, planned, used);
    }
    p.ccpm = Some(c);
    notes.push("Critical chain is on: the buffers came back from the file (their fever chart readings start again).".into());
}

/// Keeps what the file holds that the plan does not use, by object, for saving back (see `carry`):
/// `fields` are the extended attributes the file names as ours (read, so written by us).
fn keep_rest(text: &str, root: &Node, p: &mut Project, fields: &[String]) {
    let mut c = crate::carry::Carry::default();
    let ours: Vec<String> = [KEEP_FIELD, PLAN_DUR.0, PROTECT.0].into_iter().chain(CCPM_ATTRS.map(|x| x.0)).map(|x| x.to_string()).chain(fields.iter().cloned()).collect();
    let mine = |a: &Node| ours.iter().any(|x| x == a.val("FieldID"));
    let ea = |n: &Node| n.name == "ExtendedAttribute" && !mine(n);
    // Baselines past the tenth (the plan keeps ten), and every other element not read nor computed.
    let other = |n: &Node, read: &[&str]| (!read.contains(&n.name.as_str()) && !computed(&n.name) && n.name != "ExtendedAttribute") || ea(n) || (n.name == "Baseline" && n.val("Number").parse::<u8>().is_ok_and(|k| k > 10));
    c.head.insert("p".into(), root.rest(text, |n| other(n, &ROOT_READ)));
    let names = [CCPM_ATTRS.map(|x| x.1).to_vec(), vec![PLAN_DUR.1, PROTECT.1]].concat();
    c.head.insert("ea".into(), root.get("ExtendedAttributes").map_or(vec![], |x| x.rest(text, |a| ea(a) && !a.val("Alias").starts_with(KEEP) && !names.iter().any(|n| a.val("Alias").eq_ignore_ascii_case(n)))));
    let tasks: Vec<&Node> = root.get("Tasks").into_iter().flat_map(|x| x.all("Task")).collect();
    c.head.insert("task0".into(), tasks.iter().filter(|t| t.val("UID") == "0" || t.val("OutlineLevel") == "0").take(1).map(|t| t.raw(text).to_string()).collect());
    let have: std::collections::HashSet<u32> = p.tasks.iter().map(|t| t.uid).collect();
    for t in tasks { if t.val("UID").parse().is_ok_and(|u| have.contains(&u)) { c.put(format!("t:{}", t.val("UID")), t.rest(text, |n| other(n, &TASK_READ))) } }
    let cal_of: HashMap<&str, &Node> = root.get("Calendars").into_iter().flat_map(|x| x.all("Calendar")).map(|k| (k.val("UID"), k)).collect();
    for r in root.get("Resources").into_iter().flat_map(|x| x.all("Resource")) {
        let Some(res) = p.resources.iter().find(|x| x.uid.to_string() == r.val("UID")) else { continue };
        c.put(format!("r:{}", res.uid), r.rest(text, |n| other(n, &RES_READ)));
        if let Some(k) = cal_of.get(r.val("CalendarUID")).filter(|k| k.val("IsBaseCalendar") == "0") { c.put(format!("k:{}", res.uid), k.rest(text, |n| other(n, &CAL_READ))) }
    }
    // Base calendars by the name the plan gave them (in the file's order, as they were read).
    let base: Vec<&Node> = root.get("Calendars").into_iter().flat_map(|x| x.all("Calendar")).filter(|k| k.val("IsBaseCalendar") != "0").collect();
    for (k, cal) in base.iter().zip(&p.calendars) { c.put(format!("c:{}", cal.name), k.rest(text, |n| other(n, &CAL_READ))) }
    for a in root.get("Assignments").into_iter().flat_map(|x| x.all("Assignment")) {
        if a.val("TaskUID").parse().is_ok_and(|u| have.contains(&u)) { c.put(format!("a:{}:{}", a.val("TaskUID"), a.val("ResourceUID")), a.rest(text, |n| other(n, &ASN_READ))) }
    }
    c.head.retain(|_, v| !v.is_empty());
    c.fmt = "xml".into();
    c.id = [root.val("GUID"), root.val("Title"), root.val("Name").trim_end_matches(".xml")].into_iter().find(|s| !s.is_empty()).unwrap_or("").to_string();
    p.carry = crate::carry::Shared::new(c);
}
