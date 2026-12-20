//! Save back for every exchange format (0.14.2): what a file holds that the plan does not use is kept and
//! written back on export to the same format; edited fields take the plan's values, deleted objects drop
//! their parts, another format ignores them; a newer file from the same source is reviewed three ways.
use crate::doc::{Doc, Op};
use crate::io::{export, import, Imported};
use crate::model::*;
use std::path::{Path, PathBuf};

const F: &str = "%Y-%m-%d";
fn d(y: i32, m: u32, dd: u32) -> chrono::NaiveDate { chrono::NaiveDate::from_ymd_opt(y, m, dd).unwrap() }

fn temp(name: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("datum-carry-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}
fn read(name: &str, text: &str) -> Project {
    let f = temp(name);
    std::fs::write(&f, text).unwrap();
    back(&f)
}
fn write(p: &Project, ext: &str) -> (PathBuf, String) {
    let f = temp(&format!("Package A.{ext}"));
    export(p, &f, F, d(2026, 11, 1), &[]).unwrap();
    let text = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).into_owned();
    (f, text)
}
fn back(f: &Path) -> Project { match import(f).unwrap() { Imported::Plan(p, _) => *p, Imported::Table(t) => crate::io::table::to_project(&t, &t.guess, "Package A", d(2026, 11, 1), F).unwrap().0 } }
fn uid(p: &Project, name: &str) -> u32 { p.tasks.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("no {name}")).uid }
/// The vendor's plan edited here: Design renamed and longer, Test deleted, a new task added.
fn edit(p: Project) -> Project {
    let mut doc = Doc::new(p);
    let (de, te) = (uid(&doc.p, "Design"), uid(&doc.p, "Test"));
    doc.apply(Op::Set { uid: de, field: "name".into(), value: "Detail design".into() }, F).unwrap();
    doc.apply(Op::Set { uid: de, field: "dur".into(), value: "7d".into() }, F).unwrap();
    doc.apply(Op::Delete { uids: vec![te] }, F).unwrap();
    let n = doc.p.tasks.len();
    doc.apply(Op::Insert { at: n, name: "Inspect".into(), ms: false }, F).unwrap();
    doc.p
}
fn has(x: &str, parts: &[&str]) { for s in parts { assert!(x.contains(s), "missing {s:?} in:\n{x}") } }
fn hasnt(x: &str, parts: &[&str]) { for s in parts { assert!(!x.contains(s), "{s:?} should be gone from:\n{x}") } }
fn same_parts(a: &Project, b: &Project, keys: &[&str]) { for k in keys { assert_eq!(a.carry.of(k), b.carry.of(k), "{k}"); assert!(!a.carry.of(k).is_empty(), "{k} kept") } }
/// The same values by field name (the file written back may hold more fields of its own).
fn same_fields(a: &Project, b: &Project, head: &str, keys: &[&str]) {
    let named = |p: &Project, k: &str| -> std::collections::BTreeMap<String, String> { p.carry.top(head).iter().cloned().zip(p.carry.of(k).iter().cloned()).collect() };
    for k in keys {
        let (x, y) = (named(a, k), named(b, k));
        assert!(!x.is_empty(), "{k} kept");
        for (f, v) in &x { assert_eq!(y.get(f), Some(v), "{k} {f}: {y:?}") }
    }
}

fn mspdi() -> String {
    let week: String = (1..=7).map(|k| if (2..=6).contains(&k) { format!("<WeekDay><DayType>{k}</DayType><DayWorking>1</DayWorking><WorkingTimes><WorkingTime><FromTime>08:00:00</FromTime><ToTime>12:00:00</ToTime></WorkingTime><WorkingTime><FromTime>13:00:00</FromTime><ToTime>17:00:00</ToTime></WorkingTime></WorkingTimes></WeekDay>") } else { format!("<WeekDay><DayType>{k}</DayType><DayWorking>0</DayWorking></WeekDay>") }).collect();
    let task = |u: u32, name: &str, dur: u32, pred: Option<u32>, more: &str| format!("<Task><UID>{u}</UID><ID>{u}</ID><Name>{name}</Name><OutlineLevel>1</OutlineLevel><Duration>PT{dur}H0M0S</Duration><DurationFormat>7</DurationFormat><Start>2026-11-02T08:00:00</Start><Finish>2026-11-06T17:00:00</Finish>\
<GUID>T-{u}</GUID><Work>PT{dur}H1M0S</Work>{}{more}</Task>", pred.map_or(String::new(), |p| format!("<PredecessorLink><PredecessorUID>{p}</PredecessorUID><Type>1</Type></PredecessorLink>")));
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Project xmlns=\"http://schemas.microsoft.com/project\"><SaveVersion>14</SaveVersion><Name>Package A.xml</Name><Title>Package A</Title>\
<Author>Vendor planner</Author><Company>Vendor &amp; Co</Company><StartDate>2026-11-02T08:00:00</StartDate><CalendarUID>1</CalendarUID><MinutesPerDay>480</MinutesPerDay><CurrentDate>2026-10-30T08:00:00</CurrentDate>\
<OutlineCodes><OutlineCode><FieldID>188744096</FieldID><Alias>Area</Alias></OutlineCode></OutlineCodes>\
<ExtendedAttributes><ExtendedAttribute><FieldID>188743744</FieldID><FieldName>Text5</FieldName><Alias>Discipline</Alias></ExtendedAttribute></ExtendedAttributes>\
<Calendars><Calendar><UID>1</UID><GUID>C-1</GUID><Name>Standard</Name><IsBaseCalendar>1</IsBaseCalendar><BaseCalendarUID>-1</BaseCalendarUID><WeekDays>{week}</WeekDays><WorkWeeks><WorkWeek><Name>Shutdown</Name></WorkWeek></WorkWeeks></Calendar></Calendars>\
<Tasks><Task><UID>0</UID><ID>0</ID><Name>Package A</Name><OutlineLevel>0</OutlineLevel><Summary>1</Summary><Hyperlink>http://vendor/a</Hyperlink></Task>{}{}{}</Tasks>\
<Resources><Resource><UID>1</UID><ID>1</ID><Name>Fitter</Name><Type>1</Type><Code>R-01</Code><Notes>Day shift</Notes><Work>PT77H0M0S</Work></Resource></Resources>\
<Assignments><Assignment><UID>1</UID><TaskUID>2</TaskUID><ResourceUID>1</ResourceUID><Units>1</Units><GUID>A-1</GUID><Notes>Shop</Notes><ActualWork>PT8H0M0S</ActualWork></Assignment></Assignments></Project>\n",
        task(1, "Design", 40, None, "<Priority>700</Priority><Hyperlink>http://x/a?b=1&amp;c=2</Hyperlink><ExtendedAttribute><FieldID>188743744</FieldID><Value>Piping</Value></ExtendedAttribute><Baseline><Number>11</Number><Start>2026-11-02T08:00:00</Start></Baseline>"),
        task(2, "Fabricate", 80, Some(1), "<Priority>500</Priority>"), task(3, "Test", 24, Some(2), "<Priority>900</Priority>"))
}

#[test]
fn project_xml_writes_back_what_it_does_not_use() {
    let p = read("Package A.xml", &mspdi());
    assert_eq!((p.carry.fmt.as_str(), p.carry.file.as_str()), ("xml", "Package A.xml"));
    assert!(p.revisions.base.is_some(), "the plan as imported is the starting point of the next revision");
    let q = edit(p.clone());
    let (f, x) = write(&q, "xml");
    has(&x, &["<Author>Vendor planner</Author>", "<Company>Vendor &amp; Co</Company>", "<OutlineCodes><OutlineCode><FieldID>188744096</FieldID><Alias>Area</Alias></OutlineCode></OutlineCodes>",
        "<ExtendedAttribute><FieldID>188743744</FieldID><FieldName>Text5</FieldName><Alias>Discipline</Alias></ExtendedAttribute>", "<GUID>C-1</GUID>", "<WorkWeeks><WorkWeek><Name>Shutdown</Name></WorkWeek></WorkWeeks>",
        "<Hyperlink>http://vendor/a</Hyperlink>", "<GUID>T-1</GUID>", "<Priority>700</Priority><Hyperlink>http://x/a?b=1&amp;c=2</Hyperlink>", "<ExtendedAttribute><FieldID>188743744</FieldID><Value>Piping</Value></ExtendedAttribute>",
        "<Baseline><Number>11</Number><Start>2026-11-02T08:00:00</Start></Baseline>", "<Code>R-01</Code><Notes>Day shift</Notes>", "<GUID>A-1</GUID><Notes>Shop</Notes>", "<Name>Detail design</Name>", "<Duration>PT56H0M0S</Duration>"]);
    // Deleted: its parts go; computed values (work, the file's current date) are never written back.
    hasnt(&x, &["<GUID>T-3</GUID>", "<Priority>900</Priority>", "<CurrentDate>", "H1M0S", "PT77H0M0S", "<ActualWork>"]);
    // Our fields win: the design task's name and duration are the plan's; no second copy.
    assert_eq!(x.matches("<Name>Design</Name>").count(), 0);
    let r = back(&f);
    same_parts(&p, &r, &["t:1", "t:2", "r:1", "a:2:1", "c:Standard"]);
    assert_eq!(r.carry.top("p"), p.carry.top("p"));
    let de = r.tasks.iter().find(|t| t.uid == 1).unwrap();
    assert_eq!((de.name.as_str(), de.dur), ("Detail design", 7 * 480));
    // Another format ignores them.
    let (_, other) = write(&q, "xer");
    hasnt(&other, &["Vendor planner", "T-1", "Piping"]);
    // A .dplan keeps them; a plan without them has none in its file, and older files load.
    let saved = serde_json::to_string(&q).unwrap();
    assert_eq!(Project::from_json(&saved).unwrap().carry, q.carry);
    assert!(!serde_json::to_string(&Project::new("New", d(2026, 11, 2))).unwrap().contains("\"carry\""));
}

fn xer(rename: bool, fab: &str, loc: &str) -> String {
    let rows = |t: &str, f: &str, r: &[String]| format!("%T\t{t}\n%F\t{}\n{}", f.replace(' ', "\t"), r.iter().map(|x| format!("%R\t{}\n", x.replace('|', "\t"))).collect::<String>());
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    ["ERMHDR\t19.12\t2026-10-30\tProject\tvendor\tPlanner\tdbxDatabaseNoName\tProject Management\tUSD\n".to_string(),
        rows("OBS", "obs_id parent_obs_id obs_name", &s(&["7||Project team"])),
        rows("PROJECT", "proj_id proj_short_name plan_start_date last_recalc_date clndr_id proj_url def_duration_type", &s(&["4521|PKG-A|2026-11-02 08:00|2026-11-02 08:00|9|http://vendor/pkg-a|DT_FixedDrtn"])),
        rows("CALENDAR", "clndr_id default_flag clndr_name proj_id day_hr_cnt clndr_data clndr_color", &s(&["9|Y|Standard||8||blue"])),
        rows("PROJWBS", "wbs_id proj_id seq_num proj_node_flag wbs_short_name wbs_name parent_wbs_id obs_id status_code", &s(&["50|4521|1|Y|PKG-A|Package A||7|WS_Open", "55|4521|2|N|ENG|Engineering|50|7|WS_Planned"])),
        rows("RSRC", "rsrc_id rsrc_name rsrc_short_name rsrc_type clndr_id unit_id ot_flag", &s(&["3|Fitter|FIT|RT_Labor|9|12|Y"])),
        rows("TASK", "task_id proj_id wbs_id clndr_id task_code task_name task_type target_drtn_hr_cnt remain_drtn_hr_cnt early_start_date location_id priority_type total_float_hr_cnt", &[
            format!("101|4521|55|9|A1000|{}|TT_Task|40|40|2026-11-02 08:00|{loc}|PT_High|0", if rename { "Basic design" } else { "Design" }),
            format!("102|4521|55|9|A1010|Fabricate|TT_Task|{fab}|{fab}|2026-11-09 08:00|LOC-2|PT_Low|0"),
            "103|4521|55|9|A1020|Test|TT_Task|24|24|2026-11-23 08:00|LOC-3|PT_Normal|0".into()]),
        rows("TASKPRED", "task_pred_id task_id pred_task_id proj_id pred_proj_id pred_type lag_hr_cnt comments", &s(&["1|102|101|4521|4521|PR_FS|0|Weld after design", "2|103|102|4521|4521|PR_FS|0|"])),
        rows("TASKRSRC", "taskrsrc_id task_id proj_id rsrc_id target_qty target_qty_per_hr role_id", &s(&["1|102|4521|3|80|1|21"])),
        rows("TASKNOTE", "note_id task_id proj_id wbs_id note", &s(&["1|101|4521|55|Check vendor data", "2|103|4521|55|To go"])),
        "%E\n".into()].concat()
}

#[test]
fn xer_writes_back_fields_and_tables_it_does_not_use() {
    let p = read("Package A.xer", &xer(false, "80", "LOC-1"));
    assert_eq!((p.carry.fmt.as_str(), p.carry.id.as_str()), ("xer", "PKG-A"));
    let q = edit(p.clone());
    let (f, x) = write(&q, "xer");
    has(&x, &["%T\tOBS\n%F\tobs_id\tparent_obs_id\tobs_name\n%R\t7\t\tProject team\n", "\tlocation_id\n", "Weld after design"]);
    let fields = |t: &str| { let k = x.find(&format!("%T\t{t}\n")).unwrap_or_else(|| panic!("no table {t} in\n{x}")); x[k..].lines().nth(1).unwrap().split('\t').skip(1).map(String::from).collect::<Vec<_>>() };
    let cell = |t: &str, row: &str, f: &str| {
        let fs = fields(t);
        let k = fs.iter().position(|x| x == f).unwrap_or_else(|| panic!("no {f} in {t}"));
        let at = x.find(&format!("%T\t{t}\n")).unwrap();
        let l = x[at..].lines().skip(2).take_while(|l| l.starts_with("%R")).find(|l| l.starts_with(row)).unwrap_or_else(|| panic!("no row {row:?} in {t}"));
        l.split('\t').nth(k + 1).unwrap_or_else(|| panic!("{t} {f}\n{l:?}")).to_string()
    };
    // More fields of the activities, resources, WBS nodes, project, links and assignments; fixed values the file's.
    assert_eq!((cell("TASK", "%R\t101\t", "location_id"), cell("TASK", "%R\t101\t", "priority_type"), cell("TASK", "%R\t102\t", "priority_type")), ("LOC-1".into(), "PT_High".into(), "PT_Low".into()));
    assert_eq!(cell("TASK", "%R\t101\t", "task_name"), "Detail design", "our fields win");
    assert_eq!((cell("PROJECT", "%R\t1\t", "proj_url"), cell("PROJECT", "%R\t1\t", "def_duration_type")), ("http://vendor/pkg-a".into(), "DT_FixedDrtn".into()));
    assert_eq!((cell("RSRC", "%R\t3\t", "unit_id"), cell("RSRC", "%R\t3\t", "ot_flag")), ("12".into(), "Y".into()));
    assert_eq!(cell("TASKRSRC", "%R\t1\t102\t", "role_id"), "21");
    let eng = x.lines().find(|l| l.contains("\tEngineering\t")).unwrap();
    assert!(eng.ends_with("\t7") && eng.contains("WS_Planned"), "{eng}");
    // A table it does not use: its references are the IDs written here; the deleted activity's row is gone.
    assert!(x.contains("%R\t1\t101\t1\t100\tCheck vendor data\n"), "{x}");
    hasnt(&x, &["To go", "LOC-3"]);
    let r = back(&f);
    for (t, k) in [("TASK", "t:101"), ("TASK", "t:102"), ("RSRC", "r:3"), ("TASKRSRC", "a:102:3"), ("TASKPRED", "l:102:101"), ("PROJECT", "p")] { same_fields(&p, &r, &format!("f:{t}"), &[k]) }
    assert_eq!(r.carry.top("x:TASKNOTE").len(), 2, "the table comes back with the one row left");
    let (_, other) = write(&q, "xml");
    hasnt(&other, &["LOC-1", "Project team"]);
}

#[test]
fn a_newer_file_from_the_same_source_is_reviewed_three_ways() {
    let p = read("Package A.xer", &xer(false, "80", "LOC-1"));
    // We change Fabricate; their next file renames Design, changes Fabricate too and moves Design's location.
    let mut doc = Doc::new(p.clone());
    let fab = uid(&doc.p, "Fabricate");
    doc.apply(Op::Set { uid: fab, field: "dur".into(), value: "12d".into() }, F).unwrap();
    let theirs = read("Package A rev B.xer", &xer(true, "120", "LOC-9"));
    assert!(crate::carry::same_source(&doc.p.carry, &theirs.carry), "same project, another file name");
    let base = doc.p.revisions.base.as_deref().unwrap().clone();
    let set = crate::merge::changes(&base, &doc.p, &theirs, &doc.p.revisions.map, F);
    let name = set.changes.iter().find(|c| c.kind == "Name").unwrap_or_else(|| panic!("{:#?}", set.changes));
    let dur = set.changes.iter().find(|c| c.kind == "Duration").unwrap();
    assert!(name.by == "theirs" && name.take && dur.conflict, "{:?}", set.changes);
    let mut pick: std::collections::BTreeMap<String, bool> = set.changes.iter().map(|c| (c.key.clone(), c.take)).collect();
    pick.insert(dur.key.clone(), false);
    doc.apply(Op::Revision(Box::new(crate::merge::Take { base, theirs: theirs.clone(), map: doc.p.revisions.map.clone(), pick, source: "Package A rev B.xer".into(), date: None, keep: true, extra: false })), F).unwrap();
    let de = doc.p.tasks.iter().find(|t| t.code == "A1000").unwrap();
    assert_eq!((de.name.as_str(), doc.p.tasks.iter().find(|t| t.uid == fab).unwrap().dur), ("Basic design", 12 * 480), "theirs taken, mine kept");
    // Their file's parts come with it, on our tasks; the next export writes them.
    let (_, x) = write(&doc.p, "xer");
    has(&x, &["LOC-9"]);
    hasnt(&x, &["LOC-1\t"]);
}

fn pmxml() -> String {
    let week: String = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"].iter().enumerate().map(|(k, n)| if (1..=5).contains(&k) { format!("<StandardWorkHours><DayOfWeek>{n}</DayOfWeek><WorkTime><Start>08:00:00</Start><Finish>11:59:00</Finish></WorkTime><WorkTime><Start>13:00:00</Start><Finish>16:59:00</Finish></WorkTime></StandardWorkHours>") } else { format!("<StandardWorkHours><DayOfWeek>{n}</DayOfWeek><WorkTime/></StandardWorkHours>") }).collect();
    let act = |u: u32, id: &str, name: &str, h: u32, more: &str| format!("<Activity><ObjectId>{u}</ObjectId><Id>{id}</Id><Name>{name}</Name><Type>Task Dependent</Type><WBSObjectId>55</WBSObjectId><PlannedDuration>{h}</PlannedDuration><RemainingDuration>{h}</RemainingDuration><CalendarObjectId>9</CalendarObjectId><GUID>{{T-{u}}}</GUID><TotalFloat>0</TotalFloat>{more}</Activity>\n");
    let note = |k: u32, a: u32, t: &str| format!("<ActivityNote><ObjectId>{k}</ObjectId><ActivityObjectId>{a}</ActivityObjectId><Note>{t}</Note></ActivityNote>\n");
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<APIBusinessObjects xmlns=\"http://xmlns.oracle.com/Primavera/P6/V19.12/API/BusinessObjects\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n\
<Currency><ObjectId>1</ObjectId><Symbol>$</Symbol></Currency>\n<Calendar><ObjectId>9</ObjectId><Name>Standard</Name><Type>Global</Type><HoursPerDay>8</HoursPerDay><IsDefault>true</IsDefault><HoursPerWeek>40</HoursPerWeek><StandardWorkWeek>{week}</StandardWorkWeek></Calendar>\n\
<Resource><ObjectId>3</ObjectId><Id>FIT</Id><Name>Fitter</Name><ResourceType>Labor</ResourceType><PricePerUnit>50</PricePerUnit><EmailAddress>fit@example.com</EmailAddress></Resource>\n\
<Project><ObjectId>4521</ObjectId><Id>PKG-A</Id><Name>Package A</Name><PlannedStartDate>2026-11-02T08:00:00</PlannedStartDate><DataDate>2026-11-02T00:00:00</DataDate><WebSiteURL>http://vendor/pkg-a</WebSiteURL>\n\
<WBS><ObjectId>55</ObjectId><Code>ENG</Code><Name>Engineering</Name><ParentObjectId>4521</ParentObjectId><ProjectObjectId>4521</ProjectObjectId><SequenceNumber>1</SequenceNumber><Status>Planned</Status></WBS>\n\
{}{}{}<Relationship><ObjectId>1</ObjectId><PredecessorActivityObjectId>101</PredecessorActivityObjectId><SuccessorActivityObjectId>102</SuccessorActivityObjectId><Type>Finish to Start</Type><Lag>0</Lag><Comments>Weld</Comments></Relationship>\n\
<ResourceAssignment><ObjectId>1</ObjectId><ActivityObjectId>102</ActivityObjectId><ResourceObjectId>3</ResourceObjectId><PlannedUnitsPerTime>1</PlannedUnitsPerTime><RoleObjectId>21</RoleObjectId><PlannedCost>4000</PlannedCost></ResourceAssignment>\n\
{}{}</Project>\n<UDFType><ObjectId>900</ObjectId><Title>Discipline</Title></UDFType>\n</APIBusinessObjects>\n",
        act(101, "A1000", "Design", 40, "<UDF><TypeObjectId>900</TypeObjectId><TextValue>Piping</TextValue></UDF>"), act(102, "A1010", "Fabricate", 80, ""), act(103, "A1020", "Test", 24, ""),
        note(1, 101, "Check vendor data"), note(2, 103, "To go"))
}

#[test]
fn pmxml_reads_and_writes_back_what_it_does_not_use() {
    // A PMXML file named .xml is read as PMXML.
    let p = read("Package A.xml", &pmxml());
    assert_eq!((p.carry.fmt.as_str(), p.carry.id.as_str(), p.tasks.len()), ("pmxml", "PKG-A", 4));
    assert_eq!(p.calendars[0].week[0], vec![(480, 720), (780, 1020)], "work hours read");
    assert_eq!((p.tasks[1].dur, p.tasks[2].preds.len(), p.tasks[2].res.len()), (40 * 60, 1, 1));
    let q = edit(p.clone());
    let (f, x) = write(&q, "pmxml");
    has(&x, &["xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"", "<Currency><ObjectId>1</ObjectId><Symbol>$</Symbol></Currency>", "<HoursPerWeek>40</HoursPerWeek>", "<EmailAddress>fit@example.com</EmailAddress>",
        "<Project><ObjectId>4521</ObjectId>", "<WebSiteURL>http://vendor/pkg-a</WebSiteURL>", "<WBS><ObjectId>55</ObjectId>", "<Status>Planned</Status>", "<GUID>{T-101}</GUID>", "<UDF><TypeObjectId>900</TypeObjectId><TextValue>Piping</TextValue></UDF>",
        "<Comments>Weld</Comments>", "<RoleObjectId>21</RoleObjectId>", "<Note>Check vendor data</Note>", "<UDFType><ObjectId>900</ObjectId><Title>Discipline</Title></UDFType>", "<CalendarObjectId>9</CalendarObjectId>", "<Name>Detail design</Name>"]);
    assert!(x.find("<Currency>").unwrap() < x.find("<Calendar>").unwrap() && x.find("<UDFType>").unwrap() > x.find("</Project>").unwrap(), "in their places");
    hasnt(&x, &["{T-103}", "To go", "<TotalFloat>", "<PlannedCost>"]);
    let r = back(&f);
    same_parts(&p, &r, &["t:101", "t:102", "r:3", "a:102:3", "l:102:101", "n:101", "p", "w:55"]);
    assert_eq!(r.tasks.iter().find(|t| t.uid == 101).unwrap().dur, 7 * 480);
    let (_, other) = write(&q, "mpx");
    hasnt(&other, &["T-101", "Piping"]);
}

fn mpx() -> String {
    ["MPX,Vendor Tool,4.0,ANSI", "10,$,0,2,\",\",.", "11,2,0,1,8,40", "12,0,1,480,/,:,am,pm,20,20", "20,Standard,0,1,1,1,1,1,0", "25,2,08:00,12:00,13:00,17:00",
        "30,Package A,Vendor Co,J. Planner,Standard,11/02/2026,11/20/2026,0,11/01/2026,Project comments",
        "40,ID,Unique ID,Name,Standard Rate,Cost Per Use,Email Address", "41,40,49,1,42,44,11", "50,1,3,Fitter,$50.00/h,0,fit@example.com", "51,Resource notes text",
        "60,Unique ID,ID,Name,Outline Level,Duration,Start,Finish,% Complete,Predecessors,Text1,Text2,Priority,Cost", "61,98,90,1,3,40,50,51,44,70,4,5,95,20",
        "70,101,1,Design,1,5d,11/02/2026,11/06/2026,0,,A1000,Piping,700,1000", "71,Design note",
        "70,102,2,Fabricate,1,10d,11/09/2026,11/20/2026,0,1,A1010,Welding,500,2000", "75,1,100,80h,,,,,,,,,,3",
        "70,103,3,Test,1,3d,11/23/2026,11/25/2026,0,2FS+1d,A1020,QA,900,0"].iter().map(|l| format!("{l}\r\n")).collect()
}

#[test]
fn mpx_reads_and_writes_back_what_it_does_not_use() {
    let p = read("Package A.mpx", &mpx());
    assert_eq!((p.carry.fmt.as_str(), p.tasks.len(), p.tasks[1].dur, p.tasks[2].preds[0].lag), ("mpx", 3, 10 * 480, 480));
    assert_eq!((p.tasks[1].res[0].units, p.resources[0].rate, p.tasks[0].code.as_str()), (1.0, 50.0, "A1000"));
    let q = edit(p.clone());
    let (f, x) = write(&q, "mpx");
    has(&x, &["\r\n30,Package A,Vendor Co,J. Planner,Standard,", ",11/01/2026,Project comments\r\n", "41,40,49,1,42,44,11\r\n", ",fit@example.com\r\n51,Resource notes text\r\n", "61,98,90,1,3,40,50,51,44,70,4,56,57,5,95\r\n",
        "Detail design,1,7d,", ",A1000,,,Piping,700\r\n71,Design note\r\n", ",Welding,500\r\n"]);
    hasnt(&x, &["QA", ",900", ",1000", ",2000", "Vendor Tool"]);
    let r = back(&f);
    same_parts(&p, &r, &["t:101", "t:102", "r:3"]);
    assert_eq!(r.carry.top("30"), p.carry.top("30").iter().enumerate().map(|(k, v)| if k == 6 { r.carry.top("30")[6].clone() } else { v.clone() }).collect::<Vec<_>>(), "the header's other fields come back");
}

#[test]
fn spreadsheets_write_back_the_columns_not_mapped() {
    let p = read("Package A.csv", "ID,Name,Duration,Discipline,Supplier ref,Cost\n1,Design,5d,Piping,V-001,999\n2,Fabricate,10d,Welding,0042\n3,Test,3d,QA,V-003\n");
    assert_eq!((p.carry.fmt.as_str(), p.carry.top("cols")), ("table", &["Discipline".to_string(), "Supplier ref".into(), "Cost".into()][..]));
    let q = edit(p.clone());
    let (f, x) = write(&q, "csv");
    let lines: Vec<&str> = x.lines().collect();
    assert!(lines[0].ends_with(",Discipline,Supplier ref"), "{x}");
    assert!(lines.iter().any(|l| l.contains("Detail design") && l.ends_with(",Piping,V-001")) && lines.iter().any(|l| l.ends_with(",Welding,0042")), "{x}");
    assert!(lines.iter().any(|l| l.contains("Inspect") && l.ends_with(",,")), "a new task has none: {x}");
    hasnt(&x, &["V-003", "QA", "999"]);
    assert_eq!(lines[0].matches("Cost").count(), 1, "the plan's own column wins: {}", lines[0]);
    let r = back(&f);
    let named = |p: &Project, k: &str, f: &str| p.carry.top("cols").iter().position(|h| h == f).and_then(|j| p.carry.of(k).get(j).cloned());
    for k in ["t:1", "t:2"] { for f in ["Discipline", "Supplier ref"] { assert_eq!(named(&r, k, f), named(&p, k, f), "{k} {f}") } }
    assert_eq!(named(&r, "t:1", "Cost").as_deref(), Some("$0.00"), "ours, read back");
    // A workbook: text stays text ("0042"), numbers are numbers; the plan's own column wins over one of the same name.
    let (wf, _) = write(&q, "xlsx");
    let (_, rows) = crate::io::table::read_sheet(&wf, None).unwrap();
    let col = rows[0].iter().position(|h| h == "Supplier ref").unwrap();
    assert!(rows.iter().any(|r| r.get(col).map(String::as_str) == Some("0042")), "{rows:?}");
    let mut heads = rows[0].clone();
    heads.sort();
    heads.dedup();
    assert_eq!(heads.len(), rows[0].len(), "{:?}", rows[0]);
}
