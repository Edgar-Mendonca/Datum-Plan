//! The named operations: every change to a plan is one of these, whether it comes from the
//! window, the command line or an AI assistant. Each has a name, what it does, and an example.
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize, Debug)]
pub struct OpInfo { pub name: &'static str, pub about: &'static str, pub example: Value }

/// The operations scripts and assistants use most. `example` is the JSON to send, e.g.
/// `{"Insert": {"at": 0, "name": "Survey", "ms": false}}`; task ids are unique ids (uid).
pub fn catalog() -> Vec<OpInfo> {
    let o = |name, about, example| OpInfo { name, about, example };
    vec![
        o("Insert", "Insert a task (or a milestone with ms: true) at a row position.", json!({"Insert": {"at": 0, "name": "Site survey", "ms": false}})),
        o("QuickAdd", "Add a task from a sentence: name, duration, links and people.", json!({"QuickAdd": {"at": 0, "text": "Pour slab 5d after 3 @Crew"}})),
        o("InsertRows", "Insert several tasks from (field, value) pairs. A preds value names task IDs (row numbers) as they were before the insert; to link new tasks to each other, use LinkSet afterwards.", json!({"InsertRows": {"at": 0, "rows": [[["name", "Design"], ["dur", "5d"]], [["name", "Build"], ["dur", "10d"], ["res", "Crew"]]]}})),
        o("Set", "Set one field of a task: name, dur, start, finish, preds, res, pct, astart, afinish, ctype, cdate, deadline, protect (yes protects the deadline; a protected date cannot be changed here), cal, notes, fixedcost, qty, qtydone, dmin, dmax…", json!({"Set": {"uid": 2, "field": "dur", "value": "4d"}})),
        o("Cells", "Set many task fields at once (like a paste).", json!({"Cells": {"cells": [[2, "pct", "50"], [3, "res", "Crew[200%]"]]}})),
        o("Delete", "Delete tasks (a summary with its subtasks).", json!({"Delete": {"uids": [5]}})),
        o("Indent", "Indent tasks under the task above.", json!({"Indent": {"uids": [3]}})),
        o("Outdent", "Outdent tasks.", json!({"Outdent": {"uids": [3]}})),
        o("Move", "Move tasks up or down.", json!({"Move": {"uids": [3], "up": true}})),
        o("MoveTo", "Move tasks (each with the tasks under it) to just before another task, or to the end with before null; they take that row's outline level.", json!({"MoveTo": {"uids": [3], "before": 7}})),
        o("Link", "Link the tasks in order, finish to start.", json!({"Link": {"uids": [2, 3]}})),
        o("LinkSet", "Add or change one link (kind FS, SS, FF or SF; lag like 2d, 4h, 7ed (elapsed, round the clock) or 50%), or remove it with kind null.", json!({"LinkSet": {"pred": 2, "succ": 3, "kind": "SS", "lag": "2d"}})),
        o("ExtSet", "Set a task's links to tasks in other plans (the whole list): file, uid, kind and lag in minutes; elapsed: true counts the lag on the clock, weekends included (10080 = +7ed). Update Links fills in their dates.", json!({"ExtSet": {"uid": 2, "links": [{"file": "Engineering.dplan", "uid": 7, "kind": "FS", "lag": 10080, "elapsed": true}]}})),
        o("Unlink", "Remove all links of tasks.", json!({"Unlink": {"uids": [3]}})),
        o("Split", "Pause a task: after this many working minutes of work, a gap of this many.", json!({"Split": {"uid": 2, "after": 480, "gap": 960}})),
        o("RoleAssign", "Give a role's work (a generic resource such as Mechanical Engineer) on some tasks, or all its tasks with uids [], to a named person.", json!({"RoleAssign": {"role": 5, "person": 2, "uids": []}})),
        o("Hours", "Book timesheet hours: [person (resource uid), task uid, day, hours] cells, 0 clears a day; add: true assigns a person who is not on the task (at 0 units, dates kept).", json!({"Hours": {"cells": [[1, 2, "2026-11-03", 7.5], [1, 2, "2026-11-04", 8]], "add": true}})),
        o("HoursFill", "Fill the empty days of a timesheet week (any day of it): what \"planned\" (the planned hours) or \"last\" (last week's hours), for people res and tasks (all when empty).", json!({"HoursFill": {"what": "planned", "res": [], "tasks": [], "week": "2026-11-04"}})),
        o("HoursApply", "Apply the timesheet's hours to progress up to a date (from: only tasks with hours from that day): actual starts, actual work = hours booked, % complete by method \"ratio\" (hours ÷ planned hours, below 100) or \"keep\"; cost: actual cost = hours × rate; tasks: the uids (empty: every task with hours whose date is not protected). Never finishes a task.", json!({"HoursApply": {"from": "2026-11-02", "to": "2026-11-08", "method": "ratio", "cost": false, "tasks": []}})),
        o("BudgetSet", "Budget accounts: each WBS item's (task uid's) original budget and its own account code; contingency is the line 4294967295 and management reserve 4294967294; remove lists accounts to remove. Originals are fixed once a change is approved.", json!({"BudgetSet": {"set": [{"task": 1, "original": 250000, "code": "CA-100"}, {"task": 4294967295u32, "original": 20000}, {"task": 4294967294u32, "original": 10000}], "remove": []}})),
        o("BudgetChange", "Add a budget change (id 0, always a Draft, numbered BC-001… when no number) or edit a Draft or Submitted one: to the account it is for, from the one it comes from for a transfer (contingency or reserve to draw them down), amount + or − (positive for a transfer), date, title, reason, by, tasks, variation (a Contract Register variation id).", json!({"BudgetChange": {"id": 0, "title": "Extra factory testing", "from": 4294967295u32, "to": 1, "amount": 5000, "date": "2026-11-20", "reason": "Client asked for a second test run", "by": "Project manager"}})),
        o("BudgetStatus", "Move a budget change on: Submitted, back to Draft, Approved or Rejected (with who and when). Only Approved changes move the current budget; approved and rejected ones never change again.", json!({"BudgetStatus": {"id": 1, "status": "Submitted", "by": "Project manager", "on": "2026-11-21"}})),
        o("BudgetDelete", "Delete a Draft budget change (others stay in the log).", json!({"BudgetDelete": {"id": 1}})),
        o("Funding", "The funding sources, replaced whole: a name and the amounts available from each date.", json!({"Funding": {"funds": [{"id": 1, "name": "Owner equity", "tranches": [{"from": "2026-11-01", "amount": 150000}, {"from": "2027-01-01", "amount": 100000}]}]}})),
        o("IssueRules", "The threshold rules, the whole list: the built-in ones (ids 1–14, one per metric: float, slip, protected, milestone, spi, cpi, eac, funding, document, procurement, hse, health, check, noprogress) as changed, and your own (id 0 adds one). Each: metric, op (<, <=, >, >=), limit, wbs (a task uid: that branch only), filter (a filter's name), severity (Low, Medium, High), owner, on.", json!({"IssueRules": {"rules": [{"id": 1, "metric": "float", "op": "<", "limit": 0, "severity": "High", "owner": "Planner", "on": true}, {"id": 0, "metric": "float", "name": "Near-critical", "op": "<", "limit": 10, "severity": "Low", "on": true}]}})),
        o("IssueCheck", "Check the threshold rules at the status date (else on): a new breach raises an Open issue, a cleared one marks its issue Cleared by the plan (resolved), a returning one reopens its issue with a note.", json!({"IssueCheck": {"on": "2026-11-20"}})),
        o("IssuePut", "Add an issue by hand (id 0: Open, numbered IS-001…), or edit one's title, subject (t:<task uid>), severity, owner and due date. Its status and notes stay.", json!({"IssuePut": {"issue": {"id": 0, "title": "Crane access not agreed", "subject": "t:2", "severity": "High", "owner": "Site manager", "due": "2026-11-27", "notes": [{"text": "Raised at the site meeting"}]}, "on": "2026-11-20"}})),
        o("IssueStatus", "Move an issue to Open, In progress, Resolved or Closed, with who, when and a note (logged; nothing is ever rewritten).", json!({"IssueStatus": {"id": 1, "status": "In progress", "by": "Planner", "on": "2026-11-21", "note": "Recovery plan agreed"}})),
        o("IssueNote", "Add a note (an action, a decision) to an issue.", json!({"IssueNote": {"id": 1, "text": "Asked the vendor for a new delivery date", "by": "Buyer", "on": "2026-11-21"}})),
        o("DayWork", "Hours for one person on one working day of a task (as typed in Task or Resource Usage by day); the person's work becomes the sum of their days.", json!({"DayWork": {"uid": 2, "res": 1, "day": "2026-11-03", "hours": "6"}})),
        o("Level", "Level resources (all tasks with uids [], or some), or clear levelling.", json!({"Level": {"uids": [], "clear": false}})),
        o("Optimise", "Optimise resources: the shortest finish (or lowest peak) within capacity, written as levelling delays: option finish, peak, balanced or levelling with the settings (objective finish/peak/balanced, budget_ms, iterations, seed, finish_by), or the delays [[uid, minutes]] of an option the search returned.", json!({"Optimise": {"uids": [], "option": "finish", "settings": {"objective": "finish", "budget_ms": 3000, "iterations": 20, "seed": 1}}})),
        o("LocPut", "Add a location (id 0: the last under parent, 0 for the top) or change one's name, quantity (qty, unit) and chainage (from, to).", json!({"LocPut": {"loc": {"id": 0, "name": "Level 1", "parent": 0, "qty": 450, "unit": "m²"}}})),
        o("LocMove", "Move a location (with what is under it) under parent (0: the top), before its sibling before, or last.", json!({"LocMove": {"id": 1, "parent": 0, "before": null}})),
        o("LocDelete", "Delete locations and everything under them; their tasks lose the location.", json!({"LocDelete": {"ids": [1]}})),
        o("LocAssign", "Put tasks in a location (loc 0: none). Tasks under a summary with a location take it.", json!({"LocAssign": {"uids": [2, 3], "loc": 1}})),
        o("LocFromCode", "Use an activity code as locations: a location for each value (under parent), each task with a value placed in it.", json!({"LocFromCode": {"code": "Floor", "parent": 0}})),
        o("LocOpts", "Line of balance settings: level (0: the level most tasks are on), group (\"\" chooses, resource, wbs or code:NAME), buffer_days and buffer_locs (the smallest buffer; 0: not checked), one_trade (one trade per location at a time), gap_days (the longest a crew may leave; 0: not checked).", json!({"LocOpts": {"opts": {"level": 0, "group": "code:Trade", "buffer_days": 2, "buffer_locs": 0, "one_trade": true, "gap_days": 5}}})),
        o("Takt", "Generate or update a takt train (one undo step): zones (location ids, in order), takt (working days), start, wagons [{name, takts, crew, res, buffer}]. Its tasks are matched by train, trade and zone, so generating again updates them; started work keeps its actuals. delete: true takes the train out and leaves its tasks.", json!({"Takt": {"train": {"id": 0, "name": "Level 1 frame", "zones": [1], "takt": 5, "start": "2026-11-02", "wagons": [{"name": "Formwork", "takts": 1, "crew": 4, "res": "Carpenters", "buffer": 1}, {"name": "Rebar", "takts": 1}]}}})),
        o("Link4dModel", "The 4D link's plant model: the objects read from a Datum Layout .dlayout file (each with uid, tag, type, kind, area, unit and line); given again it is a re-read (what was added, removed or renamed is kept, and links by hand follow a renamed object). model null takes the model out (links and rules stay).", json!({"Link4dModel": {"model": {"file": "pumps.dlayout", "name": "Pumps", "hash": "", "read": "", "objects": [{"uid": "a1", "tag": "P-101A", "type": "equipment", "kind": "pump"}, {"uid": "a2", "tag": "6\"-P-1", "type": "line", "kind": "line"}]}}})),
        o("Link4dLink", "Link objects ([uid, key] each; key is type:kind:tag, either may be empty) to tasks by hand with a role (build, temporary or remove); remove: true takes those links out (no tasks: every link the objects have by hand). Links by hand win over the rules.", json!({"Link4dLink": {"objects": [["a1", ""]], "tasks": [2], "role": "build", "remove": false}})),
        o("Link4dRole", "Set the role of objects' links: build (it appears when the task finishes), temporary (there from the task's start to its finish) or remove (gone when the task finishes). An object linked only by a rule gets a link by hand to the rule's task.", json!({"Link4dRole": {"objects": [["a1", ""]], "role": "temporary"}})),
        o("Link4dRules", "The 4D rules in order: kind (or type), area (or unit), tag and line patterns (* and ? wildcards, commas between alternatives, no case; empty matches all), the task and the role. The first rule that matches an object links it.", json!({"Link4dRules": {"rules": [{"id": 0, "kind": "pump", "task": 2}, {"id": 0, "line": "*-P-1*", "task": 3}]}})),
        o("Link4dOpts", "The 4D settings: auto (write the 4D file beside the plan on save and Update Period), code (\"Name\" or \"Name=Value\": tasks that should have objects) and wbs (summary uids: the tasks under them should have objects).", json!({"Link4dOpts": {"opts": {"auto": true, "code": "Trade", "wbs": []}}})),
        o("Ccpm", "Critical chain on or off. On: tasks run on focused durations (share of the safe duration, 0.5 by default; typed focused durations kept unless reset), people are levelled, every chain end gets a chain and a buffer (project buffer for the critical chain, phase buffers for the others) and feeding buffers where chains join (unless feeding is false). Method half, ssq, pct (with pct) or risk (with conf 50/80/90); min_days; late (feeding chains as late as possible, default true); milestones (milestone buffers); resource with res_days (resource alerts). Called again while on, it rebuilds the buffers.", json!({"Ccpm": {"on": true, "share": 0.5, "method": "half", "feeding": true, "late": true, "milestones": false}})),
        o("BufferStatus", "Critical chain buffer status on a date (empty: the status date): each buffer gives up what its chain has used and the reading is kept for the fever chart.", json!({"BufferStatus": {"date": "2026-12-04"}})),
        o("Baseline", "Save baseline n (0–10) for all tasks (uids []) or some; clear: true removes it.", json!({"Baseline": {"uids": [], "clear": false, "n": 0}})),
        o("UpdateProject", "Mark work complete through a date.", json!({"UpdateProject": {"through": "2026-11-13", "reschedule": false}})),
        o("UpdatePeriod", "Update a period in one step: the status date, each task's progress (none, started, done), unstarted work that should have started moved after the date or left, and the period closed.", json!({"UpdatePeriod": {"date": "2026-11-13", "rows": [], "future": "cap", "late": "leave", "close": "Week 46"}})),
        o("Snapshot", "Close a period: store every task's progress for trends and S-curves.", json!({"Snapshot": {"label": "Week 46", "comment": ""}})),
        o("ProjectSet", "Set a plan setting from JSON: name, status, company, client, currency, periods, opts…", json!({"ProjectSet": {"field": "status", "value": "2026-11-13"}})),
        o("ResInsert", "Add a resource (a person, crew, material or cost).", json!({"ResInsert": {"name": "Electrician"}})),
        o("ResSet", "Set a resource field: name, kind, group (its trade), max, rate, ovt, per_use, country, cal…", json!({"ResSet": {"uid": 1, "field": "rate", "value": "65"}})),
        o("Risk", "Add or change a risk (id 0 = new); days is the delay it adds to its tasks if it happens.", json!({"Risk": {"id": 0, "risk": {"name": "Late permit", "prob": 3, "impact": 4, "status": "Open", "kind": "Threat", "tasks": [2], "days": 5}}})),
        o("Log", "Add or change a constraint-log entry (id 0 = new): what a task needs before it starts.", json!({"Log": {"id": 0, "item": {"uid": 3, "kind": "Material", "text": "Cable drums on site", "owner": "Site", "need": "2026-11-20", "status": "Open"}}})),
        o("Sheet", "Add a spreadsheet tab (k null), rename one (k and the sheet with its new name) or delete one (sheet null).", json!({"Sheet": {"k": null, "sheet": {"name": "Dashboard"}}})),
        o("SheetCells", "Type into cells of tab k: values or spreadsheet formulas. Formulas read the plan as tables and names: Tasks[Finish], Resources[Country], ProjectFinish, SPI. fmt (instead of values) sets a number format such as 0.0%, #,##0, dd-mmm-yy, money or flag.", json!({"SheetCells": {"k": 0, "cells": [["A1", "Late tasks"], ["B1", "=COUNTIF(Tasks[Late],TRUE)"]], "fmt": null}})),
        o("SheetInsert", "Insert (count > 0) or delete (count < 0) rows or columns (cols: true) of tab k at a 0-based position; formulas follow.", json!({"SheetInsert": {"k": 0, "cols": false, "at": 2, "count": 1}})),
        o("SheetShift", "Insert (or with del: delete) the cells of a range on tab k, moving the cells below (down: true) or to the right; formulas follow.", json!({"SheetShift": {"k": 0, "range": "B2:C3", "down": true, "del": false}})),
        o("SheetSeries", "Fill Series on tab k: the first cell of each column of the range (each row when down is false) goes on by step: kind linear (numbers), day, workday (the plan's calendar), month or year; stop ends it.", json!({"SheetSeries": {"k": 0, "range": "A2:A20", "down": true, "kind": "workday", "step": 1, "stop": null}})),
        o("SheetMoveCells", "Move (or with copy: copy) the cells of a range on tab k so they start at another cell; references to moved cells follow them.", json!({"SheetMoveCells": {"k": 0, "range": "A1:B4", "to": "D1", "copy": false}})),
        o("SheetDedupe", "Remove duplicate rows of a range on tab k, comparing the columns listed (0-based; empty: all); header keeps the first row.", json!({"SheetDedupe": {"k": 0, "range": "A1:C40", "cols": [0], "header": true}})),
        o("SheetStarter", "Add a ready-made sheet that reads the plan live: weekly (weekly report), procurement (procurement tracker), cost (cost report) or lookahead (3-week look-ahead).", json!({"SheetStarter": {"kind": "weekly"}})),
        o("SheetTable", "Format a range of tab k as a table (headings in its first row): banded rows, filter buttons, total: true adds a total row; style \"\" (blue), green, orange or grey. remove: true turns it back into cells.", json!({"SheetTable": {"k": 0, "range": "A1:C6", "total": true, "style": ""}})),
        o("SheetOutline", "Group rows (cols: true for columns) from..to of tab k (0-based) into an outline; act group, ungroup, collapse, expand, or level (show only the lines above that level).", json!({"SheetOutline": {"k": 0, "cols": false, "from": 2, "to": 6, "act": "group"}})),
        o("SheetNotes", "Put notes on cells of tab k (empty text deletes the note).", json!({"SheetNotes": {"k": 0, "cells": [["B2", "Price confirmed by the vendor"]]}})),
        o("Names", "Set the plan's defined names (the whole list): each a name and what it refers to, for any sheet formula.", json!({"Names": {"names": [{"name": "VAT", "formula": "=0.05"}, {"name": "Rates", "formula": "=S!$B$2:$B$20", "comment": "Day rates"}]}})),
        o("ApplyCredit", "Give tasks the weighted steps of a rule of credit (Concrete, Cable, Piping…).", json!({"ApplyCredit": {"uids": [3], "rule": "Cable"}})),
        o("Layout", "Save a named layout (view, table, columns, filter, group, sort, outline level, zoom), replacing one of the same name; with old, change or rename that one; with layout null, delete old.", json!({"Layout": {"old": null, "layout": {"name": "Site meeting", "view": "gantt", "table": "Entry", "filter": {"name": "Critical", "rules": [{"field": "critical", "test": "equals", "value": "Yes"}], "summaries": true}, "group": [], "sort": [["start", false]], "level": 2, "zoom": 40}}})),
        o("LibraryUse", "Copy views library items into the plan, in one Undo step: items (each: id, kind layout/table/filter/group/bars, name, body in the plan's own form) and with (the tables, filters and groups its layouts use; taken only where the plan lacks them). on_clash for a name taken by something different: replace, both (keeps both: \"Name (2)\"), skip, or ask (refuses and names them). Fields the plan lacks (custom fields, activity codes) are left out. AI assistants use use_library_item, which reads the library.", json!({"LibraryUse": {"items": [{"id": "v1", "kind": "filter", "name": "Critical, not started", "body": {"rules": [{"field": "critical", "test": "equals", "value": "Yes"}, {"field": "pct", "test": "equals", "value": "0"}], "summaries": true}}], "on_clash": "both"}})),
        o("LayoutDefault", "The layout the plan opens with: a saved or built-in one (3-Week Look-ahead, Critical, Late Against Baseline, Milestones, This Period), or empty for none.", json!({"LayoutDefault": {"name": "Critical"}})),
        o("Pack", "Save a report pack (content items in order, a look and the outputs), replacing one of the same name; with old, change or rename that one; with pack null, delete old. Item kinds are listed by the report pack catalogue (title, figures, scurve, milestones, gantt, …).", json!({"Pack": {"old": null, "pack": {"name": "Monthly report", "look": "blue", "out": ["pptx"], "items": [{"kind": "title"}, {"kind": "figures"}, {"kind": "scurve", "unit": "month"}, {"kind": "gantt", "src": "Critical"}]}}})),
        o("Narrative", "Write the text of a report pack's narrative box (by the box's key) for a reporting period (the period's last day, from narrative_context); empty text clears it. draft marks an assistant's text the user reviews.", json!({"Narrative": {"pack": "Monthly report", "key": "summary", "period": "2026-11-30", "text": "Progress is on plan.\n- Foundations complete", "draft": true}})),
    ]
}

#[cfg(test)]
mod tests {
    use crate::{doc::{Doc, Op}, templates};

    #[test]
    fn every_example_is_a_working_operation() {
        let names: Vec<&str> = super::catalog().iter().map(|o| o.name).collect();
        let mut dedup = names.clone();
        dedup.sort();
        dedup.dedup();
        assert_eq!(dedup.len(), names.len(), "names are unique");
        for info in super::catalog() {
            let op: Op = serde_json::from_value(info.example.clone()).unwrap_or_else(|e| panic!("{}: {e}", info.name));
            let mut d = Doc::new(templates::build(&templates::TEMPLATES[0], chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap_or_default()));
            if info.name.starts_with("Sheet") && info.name != "Sheet" { let _ = d.apply(Op::Sheet { k: None, sheet: Some(crate::model::SheetData { name: "S".into(), ..Default::default() }) }, "%Y-%m-%d"); }
            if info.name == "SheetSeries" { let _ = d.apply(Op::SheetCells { k: 0, cells: vec![("A2".into(), "2026-11-13".into())], fmt: None }, "%Y-%m-%d"); }
            if info.name == "BufferStatus" { let _ = d.apply(Op::Ccpm { on: true, share: None, method: None, feeding: None, level: None, reset: false, more: Default::default() }, "%Y-%m-%d"); }
            if info.name == "Narrative" { let _ = d.apply(Op::Pack { old: None, pack: Some(crate::pack::from_template("monthly", "Monthly report")) }, "%Y-%m-%d"); }
            if info.name == "HoursApply" { let _ = d.apply(serde_json::from_value(serde_json::json!({"Hours": {"cells": [[1, 2, "2026-11-03", 7.5]], "add": true}})).unwrap_or(Op::Interim { n: 1 }), "%Y-%m-%d"); }
            if info.name == "BudgetStatus" || info.name == "BudgetDelete" { let _ = d.apply(serde_json::from_value(serde_json::json!({"BudgetChange": {"id": 0, "title": "T", "to": 1, "amount": 10}})).unwrap_or(Op::Interim { n: 1 }), "%Y-%m-%d"); }
            if info.name == "IssueStatus" || info.name == "IssueNote" { let _ = d.apply(serde_json::from_value(serde_json::json!({"IssuePut": {"issue": {"id": 0, "title": "T"}}})).unwrap_or(Op::Interim { n: 1 }), "%Y-%m-%d"); }
            if info.name.starts_with("Loc") && info.name != "LocPut" || info.name == "Takt" { let _ = d.apply(Op::LocPut { loc: crate::lob::Location { name: "Zone 1".into(), ..Default::default() } }, "%Y-%m-%d"); }
            if info.name == "LocFromCode" { let _ = d.apply(Op::CodeDef { old: None, def: Some(crate::model::CodeDef { name: "Floor".into(), values: vec![crate::model::CodeValue { value: "L1".into(), ..Default::default() }], ..Default::default() }) }, "%Y-%m-%d"); }
            if matches!(info.name, "Link4dLink" | "Link4dRole") { let _ = d.apply(serde_json::from_value(super::catalog().iter().find(|o| o.name == "Link4dModel").map(|o| o.example.clone()).unwrap_or_default()).unwrap_or(Op::Interim { n: 1 }), "%Y-%m-%d"); }
            if info.name == "Link4dRole" { let _ = d.apply(Op::Link4dLink { objects: vec![("a1".into(), String::new())], tasks: vec![2], role: crate::link4d::Role::Build, remove: false }, "%Y-%m-%d"); }
            if info.name == "ResSet" { let _ = d.apply(Op::ResInsert { name: "Electrician".into() }, "%Y-%m-%d"); }
            let uid1 = d.p.resources.last().map_or(1, |r| r.uid);
            let op = if let Op::ResSet { field, value, .. } = op { Op::ResSet { uid: uid1, field, value } } else { op };
            // A role needs a resource marked as one, on a task, and a person to take it.
            let op = if let Op::RoleAssign { uids, .. } = op {
                let role = d.p.tasks.iter().find_map(|t| t.res.first()).map(|a| a.res).unwrap_or(1);
                let person = d.p.resources.iter().find(|r| r.uid != role && r.kind == crate::model::ResKind::Work).map_or(1, |r| r.uid);
                if let Some(k) = d.p.res_idx(role) { d.p.resources[k].role = true }
                Op::RoleAssign { role, person, uids }
            } else { op };
            d.apply(op, "%Y-%m-%d").unwrap_or_else(|e| panic!("{}: {e}", info.name));
        }
    }
}
