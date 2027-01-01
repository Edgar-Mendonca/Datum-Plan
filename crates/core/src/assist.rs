//! The tools an AI assistant uses on an open plan (the window's AI Link, Model Context Protocol):
//! read the schedule, its checks, curves and sheets, and change it only through the engine's named
//! operations, so every change is one Undo step and is checked like the user's own. The window adds
//! the tools about its tabs (list, switch, save); this module works on one plan.
use crate::{check, doc::{Doc, Op}, fields::{res_text, task_fields, Calc}, model::*, ops, parse, progress, query::{builtin_filters, Filter, Rule}, report, risk, sheet};
use chrono::NaiveDate;
use serde_json::{json, Value};

/// The tool list (name, description, input schema), the window's own tools included.
pub fn tools() -> Value {
    let obj = |props: Value, req: &[&str]| json!({ "type": "object", "properties": props, "required": req });
    let none = || obj(json!({}), &[]);
    let uid = || json!({ "type": "integer", "description": "The task's unique id (uid), from get_tasks" });
    let uids = || json!({ "type": "array", "items": { "type": "integer" }, "description": "Task uids, from get_tasks" });
    let ruid = || json!({ "type": "integer", "description": "The resource's uid, from list_resources" });
    let week = || json!({ "type": "object", "description": "Hours per weekday (mon … sun), like \"08:00-12:00, 13:00-17:00\"; empty for a day off" });
    let base = json!([
        { "name": "list_plans", "description": "The plans open in Datum Plan (one per tab) and which one is shown. The tools below work on the plan shown.", "inputSchema": none() },
        { "name": "switch_plan", "description": "Show another open plan (by its tab number from list_plans, or its name), so the tools work on it.", "inputSchema": obj(json!({ "tab": { "type": "integer" }, "name": { "type": "string" } }), &[]) },
        { "name": "plan_summary", "description": "Facts about the plan shown: name, start, finish, status date, % complete and planned %, baseline finish and variance, SPI and CPI, tasks done, late and critical, cost.", "inputSchema": none() },
        { "name": "get_tasks", "description": "Tasks of the plan shown, in order, with uid, ID, WBS, name and the fields asked for (default: duration, start, finish, % complete, total float, predecessors, resources). Filter: all, critical, late, milestones, in_progress, not_started, complete, summaries; or search by name; or uids.", "inputSchema": obj(json!({ "filter": { "type": "string" }, "search": { "type": "string" }, "uids": { "type": "array", "items": { "type": "integer" } }, "fields": { "type": "array", "items": { "type": "string" }, "description": "Field keys from list_fields" }, "offset": { "type": "integer" }, "limit": { "type": "integer", "description": "At most 500 (default 200)" } }), &[]) },
        { "name": "get_task", "description": "One task in full: dates, baseline, progress, links in and out, resources, constraint, notes.", "inputSchema": obj(json!({ "uid": uid() }), &["uid"]) },
        { "name": "list_fields", "description": "The task fields (key, name, group, whether it can be typed in), for get_tasks and set_task_fields.", "inputSchema": none() },
        { "name": "check_schedule", "description": "The schedule quality checks (missing logic, leads, lags, constraints, high float, negative float, critical path test, CPLI, BEI…) with the failing tasks, and the health score.", "inputSchema": none() },
        { "name": "progress_curve", "description": "The S-curve: planned, actual and forecast cumulative % at each week or month end.", "inputSchema": obj(json!({ "unit": { "type": "string", "enum": ["week", "month"] }, "weight": { "type": "string", "enum": ["duration", "cost", "work", "physical"] } }), &[]) },
        { "name": "schedule_risk", "description": "Monte Carlo schedule risk: P50, P80 and P90 finish and the tasks that drive it (uses the tasks' optimistic/pessimistic ranges and the risk register).", "inputSchema": obj(json!({ "runs": { "type": "integer" } }), &[]) },
        { "name": "lookahead", "description": "The work in the next weeks from the status date, with open constraints.", "inputSchema": obj(json!({ "weeks": { "type": "integer" } }), &[]) },
        { "name": "get_sheet", "description": "A sheet of the plan (by name): every cell's address, what was typed and what it shows. Without a name, the list of sheets.", "inputSchema": obj(json!({ "name": { "type": "string" } }), &[]) },
        { "name": "add_tasks", "description": "Add tasks after a task (or at the end). Each task: name, and any fields by key, e.g. {\"name\":\"FAT\",\"dur\":\"3d\",\"preds\":\"12FS+2d\"}. preds uses task IDs (row numbers) as in the task sheet. Returns the new uids.", "inputSchema": obj(json!({ "after_uid": uid(), "tasks": { "type": "array", "items": { "type": "object" } } }), &["tasks"]) },
        { "name": "set_task_fields", "description": "Change fields of a task by key (see list_fields), e.g. {\"dur\":\"5d\",\"name\":\"…\",\"pct\":\"50\",\"astart\":\"2026-11-20\"}. All or nothing.", "inputSchema": obj(json!({ "uid": uid(), "fields": { "type": "object" } }), &["uid", "fields"]) },
        { "name": "link_tasks", "description": "Link two tasks: type FS, SS, FF or SF, lag like 2d or -1d (empty for none).", "inputSchema": obj(json!({ "pred_uid": uid(), "succ_uid": uid(), "type": { "type": "string", "enum": ["FS", "SS", "FF", "SF"] }, "lag": { "type": "string" } }), &["pred_uid", "succ_uid"]) },
        { "name": "unlink_tasks", "description": "Remove the link between two tasks.", "inputSchema": obj(json!({ "pred_uid": uid(), "succ_uid": uid() }), &["pred_uid", "succ_uid"]) },
        { "name": "delete_tasks", "description": "Delete tasks (and their subtasks).", "inputSchema": obj(json!({ "uids": { "type": "array", "items": { "type": "integer" } } }), &["uids"]) },
        { "name": "update_progress", "description": "Record progress on a task: % complete, and optionally actual start and finish (YYYY-MM-DD).", "inputSchema": obj(json!({ "uid": uid(), "pct": { "type": "integer" }, "actual_start": { "type": "string" }, "actual_finish": { "type": "string" } }), &["uid"]) },
        { "name": "set_status_date", "description": "Set the plan's status (data) date, YYYY-MM-DD. Only the date moves: no progress is recorded (use this, not update_project, to move the status date).", "inputSchema": obj(json!({ "date": { "type": "string" } }), &["date"]) },
        { "name": "set_baseline", "description": "Save the current dates as a baseline (0 to 10), for the whole plan or some tasks. Ask the user first: it replaces that baseline.", "inputSchema": obj(json!({ "n": { "type": "integer" }, "uids": { "type": "array", "items": { "type": "integer" } } }), &[]) },
        { "name": "set_sheet_cells", "description": "Type into cells of a sheet (by name): {\"A1\":\"Vendor\",\"B2\":\"=SUM(C2:C9)\"}; an empty value clears a cell.", "inputSchema": obj(json!({ "name": { "type": "string" }, "cells": { "type": "object" } }), &["name", "cells"]) },
    ]);
    // Resources, calendars, codes, custom fields, constraints, filters, outline and notes (0.9.2).
    let more = json!([
        { "name": "list_resources", "description": "The plan's resources: uid, name, kind (Work, Material, Cost), group, max units, rate, calendar, work, cost and whether over-allocated.", "inputSchema": none() },
        { "name": "add_resources", "description": "Add resources, each with a name and any of: kind (work, material, cost), group, max (e.g. 200% or 2), rate (per hour, or per unit for material), per_use, ovt, label (material unit), initials, email, code, country, notes, calendar. Returns the new uids.", "inputSchema": obj(json!({ "resources": { "type": "array", "items": { "type": "object" } } }), &["resources"]) },
        { "name": "set_resource_fields", "description": "Change fields of a resource (same keys as add_resources), e.g. {\"rate\":\"85\",\"max\":\"300%\",\"calendar\":\"Night shift\"}. All or nothing.", "inputSchema": obj(json!({ "resource_uid": ruid(), "fields": { "type": "object" } }), &["resource_uid", "fields"]) },
        { "name": "delete_resources", "description": "Delete resources (their assignments go with them). Ask the user first.", "inputSchema": obj(json!({ "resource_uids": { "type": "array", "items": { "type": "integer" } } }), &["resource_uids"]) },
        { "name": "assign_resource", "description": "Assign a resource (by name) to tasks, or change its units: units like 50% or 2 for work (people), a quantity for material, an amount for cost. Other assignments stay.", "inputSchema": obj(json!({ "uids": uids(), "resource": { "type": "string" }, "units": { "type": "string" } }), &["uids", "resource"]) },
        { "name": "unassign_resource", "description": "Remove a resource (by name) from tasks.", "inputSchema": obj(json!({ "uids": uids(), "resource": { "type": "string" } }), &["uids", "resource"]) },
        { "name": "get_assignments", "description": "Assignments of a task (uid) or of a resource (resource name): resource or task, units, dates.", "inputSchema": obj(json!({ "uid": uid(), "resource": { "type": "string" } }), &[]) },
        { "name": "list_calendars", "description": "The plan's calendars: working hours per weekday, number of exceptions, which is the project calendar, and how many tasks and resources use each.", "inputSchema": none() },
        { "name": "get_calendar", "description": "One calendar in full (the project calendar when no name): working hours per weekday and every exception (holiday, shutdown, extra working day).", "inputSchema": obj(json!({ "name": { "type": "string" } }), &[]) },
        { "name": "add_calendar", "description": "Add a calendar: a copy of another (copy_from) or a standard Monday–Friday 8-hour week, then week hours per day, e.g. {\"sat\":\"08:00-12:00\",\"sun\":\"\"} (empty = not working).", "inputSchema": obj(json!({ "name": { "type": "string" }, "copy_from": { "type": "string" }, "week": week() }), &["name"]) },
        { "name": "set_calendar", "description": "Change a calendar: week hours per day, add exceptions [{\"name\":\"Eid holiday\",\"from\":\"2026-03-20\",\"to\":\"2026-03-22\"}] (with hours for a working exception, e.g. \"08:00-12:00\"), remove exceptions by name, or rename it.", "inputSchema": obj(json!({ "name": { "type": "string" }, "week": week(), "add_exceptions": { "type": "array", "items": { "type": "object" } }, "remove_exceptions": { "type": "array", "items": { "type": "string" } }, "rename": { "type": "string" } }), &["name"]) },
        { "name": "delete_calendar", "description": "Delete a calendar no task or resource uses (not the project calendar).", "inputSchema": obj(json!({ "name": { "type": "string" } }), &["name"]) },
        { "name": "list_codes", "description": "The activity codes (e.g. Area, Discipline, Phase) with their values and how many tasks have each value.", "inputSchema": none() },
        { "name": "define_code", "description": "Add or change an activity code and its values: [{\"value\":\"CIV\",\"desc\":\"Civil\"}] or [\"CIV\",\"MECH\"]. rename_from renames a code (tasks keep their values); remove deletes it.", "inputSchema": obj(json!({ "name": { "type": "string" }, "values": { "type": "array" }, "rename_from": { "type": "string" }, "remove": { "type": "boolean" } }), &["name"]) },
        { "name": "set_task_codes", "description": "Give tasks a value of an activity code (empty value clears it).", "inputSchema": obj(json!({ "uids": uids(), "code": { "type": "string" }, "value": { "type": "string" } }), &["uids", "code", "value"]) },
        { "name": "list_custom_fields", "description": "The custom fields in use (key like text1, number2, flag1, date1, cost1, duration1, outline1): alias, formula, value list, and how many tasks have a value. Values are set with set_task_fields and the key c:text1.", "inputSchema": none() },
        { "name": "define_custom_field", "description": "Name a custom field (alias), give it a formula (e.g. =[Duration]*2 or a sheet formula) or a value list (lookup, restrict to the list).", "inputSchema": obj(json!({ "key": { "type": "string", "description": "text1–30, number1–20, flag1–20, date1–10, cost1–10, duration1–10, start1–10, finish1–10, outline1–10" }, "alias": { "type": "string" }, "formula": { "type": "string" }, "lookup": { "type": "array", "items": { "type": "string" } }, "restrict": { "type": "boolean" } }), &["key"]) },
        { "name": "delete_custom_field", "description": "Remove a custom field's definition and its values on every task. Ask the user first.", "inputSchema": obj(json!({ "key": { "type": "string" } }), &["key"]) },
        { "name": "set_constraint", "description": "Set a date constraint on tasks: ASAP, ALAP, SNET, SNLT, FNET, FNLT, MSO or MFO, with a date (YYYY-MM-DD) for the dated ones.", "inputSchema": obj(json!({ "uids": uids(), "type": { "type": "string", "enum": ["ASAP", "ALAP", "SNET", "SNLT", "FNET", "FNLT", "MSO", "MFO"] }, "date": { "type": "string" } }), &["uids", "type"]) },
        { "name": "set_deadline", "description": "Set a deadline on tasks (YYYY-MM-DD; empty clears it). A deadline does not move the task; a finish after it shows as late.", "inputSchema": obj(json!({ "uids": uids(), "date": { "type": "string" } }), &["uids"]) },
        { "name": "list_filters", "description": "The built-in filters and the filters saved with the plan, with their rules.", "inputSchema": none() },
        { "name": "filter_tasks", "description": "Tasks that pass a filter: a name from list_filters, or rules [{\"field\":\"tf\",\"test\":\"is less than\",\"value\":\"5d\"},{\"field\":\"code:Area\",\"test\":\"equals\",\"value\":\"U-100\",\"or\":false}]. Tests: equals, does not equal, is greater than, is less than (or equal to), is within, is not within (value and value2), contains, does not contain.", "inputSchema": obj(json!({ "name": { "type": "string" }, "rules": { "type": "array", "items": { "type": "object" } }, "fields": { "type": "array", "items": { "type": "string" } }, "offset": { "type": "integer" }, "limit": { "type": "integer" } }), &[]) },
        { "name": "indent_tasks", "description": "Indent tasks one level: they become subtasks of the task above.", "inputSchema": obj(json!({ "uids": uids() }), &["uids"]) },
        { "name": "outdent_tasks", "description": "Outdent tasks one level.", "inputSchema": obj(json!({ "uids": uids() }), &["uids"]) },
        { "name": "move_tasks", "description": "Move tasks (with their subtasks) up or down by some rows.", "inputSchema": obj(json!({ "uids": uids(), "direction": { "type": "string", "enum": ["up", "down"] }, "rows": { "type": "integer" } }), &["uids", "direction"]) },
        { "name": "get_columns", "description": "The columns of the task sheet (Entry table), in order, with their width; hidden ones say so.", "inputSchema": none() },
        { "name": "set_columns", "description": "Show columns in the task sheet (Entry table), by field key or name from list_fields, e.g. [\"Baseline Start\",\"b0finish\"], placed after a column (after) or at the end; or hide columns. The window shows the change at once.", "inputSchema": obj(json!({ "show": { "type": "array", "items": { "type": "string" } }, "after": { "type": "string" }, "hide": { "type": "array", "items": { "type": "string" } } }), &[]) },
        { "name": "set_task_notes", "description": "Write a task's notes, or add a line to them (append).", "inputSchema": obj(json!({ "uid": uid(), "notes": { "type": "string" }, "append": { "type": "boolean" } }), &["uid", "notes"]) },
        { "name": "list_operations", "description": "Every named operation the engine has (with an example), for apply_operation.", "inputSchema": none() },
        { "name": "apply_operation", "description": "Any other change, as one named operation (see list_operations). A failed operation changes nothing.", "inputSchema": obj(json!({ "operation": { "type": "object" } }), &["operation"]) },
        { "name": "undo", "description": "Undo the last change in the plan shown (the user's or the assistant's).", "inputSchema": none() },
        { "name": "redo", "description": "Redo the change undone last.", "inputSchema": none() },
        { "name": "save_plan", "description": "Save the plan shown to its file. Only when the user asks for it.", "inputSchema": none() },
    ]);
    // Risks, delays, snapshots and reports, health settings, levelling, updating (0.9.4).
    let ids = |what: &str| json!({ "type": "array", "items": { "type": "integer" }, "description": format!("{what} uids, from get_tasks") });
    let third = json!([
        { "name": "list_risks", "description": "The risk register: id, name, cause, probability and impact (1–5), score, owner, response, status, kind, linked tasks, and the schedule delay in working days (with its range and own chance) used by schedule_risk.", "inputSchema": none() },
        { "name": "set_risk", "description": "Add a risk (no id) or change one (id). Fields: name, cause, prob and impact (1–5), owner, response, status (Open, Closed…), kind (Threat, Opportunity), task_uids, days (delay on each linked task when it occurs), pct (own chance %), days_min, days_max.", "inputSchema": obj(json!({ "id": { "type": "integer" }, "name": { "type": "string" }, "cause": { "type": "string" }, "prob": { "type": "integer" }, "impact": { "type": "integer" }, "owner": { "type": "string" }, "response": { "type": "string" }, "status": { "type": "string" }, "kind": { "type": "string" }, "task_uids": ids("Task"), "days": { "type": "number" }, "pct": { "type": "number" }, "days_min": { "type": "number" }, "days_max": { "type": "number" } }), &[]) },
        { "name": "delete_risk", "description": "Remove a risk from the register. Ask the user first.", "inputSchema": obj(json!({ "id": { "type": "integer" } }), &["id"]) },
        { "name": "list_delay_events", "description": "The delay events for delay analysis: what happened, when, and what it added (extra working days on tasks, tasks held to a date, new activities).", "inputSchema": none() },
        { "name": "set_delay_event", "description": "Add a delay event (no id) or change one: name, date, description, on (counted in the analyses), extend [{\"uid\":12,\"days\":5}], hold [{\"uid\":14,\"date\":\"2027-01-10\"}], frag [{\"name\":\"Redesign\",\"days\":10,\"after\":[12],\"before\":[14]}].", "inputSchema": obj(json!({ "id": { "type": "integer" }, "name": { "type": "string" }, "date": { "type": "string" }, "description": { "type": "string" }, "on": { "type": "boolean" }, "extend": { "type": "array" }, "hold": { "type": "array" }, "frag": { "type": "array" } }), &[]) },
        { "name": "delete_delay_event", "description": "Remove a delay event. Ask the user first.", "inputSchema": obj(json!({ "id": { "type": "integer" } }), &["id"]) },
        { "name": "add_fragnet", "description": "Put a delay event's new activities into the plan, linked as the event says.", "inputSchema": obj(json!({ "id": { "type": "integer" } }), &["id"]) },
        { "name": "delay_analysis", "description": "Delay analysis on the plan's data: available (what the plan holds and which methods can run), apab (as-planned against as-built), windows (between snapshots), tia (time impact), iap (impacted as-planned), cab (collapsed as-built). It measures; it does not say who is responsible.", "inputSchema": obj(json!({ "method": { "type": "string", "enum": ["available", "apab", "windows", "tia", "iap", "cab"] } }), &["method"]) },
        { "name": "list_snapshots", "description": "The snapshots (period records): date, label, comment, finish, % complete, cost and health score.", "inputSchema": none() },
        { "name": "get_period_ledger", "description": "Read only: the closed periods (label, date, Closed or Corrected, source hash, report-template version) and the change ledger of one: its figures as closed and as corrected, what was missing or stale at its status date, and each task whose dates moved, with its start and finish before and after, what drove it (the driving predecessor and link, or a tie), its calendar, status and remaining-work changes, scope (added or deleted) and the revision, author and acceptance. period: 1 the first (default: the last).", "inputSchema": obj(json!({ "period": { "type": "integer" }, "max": { "type": "integer" } }), &[]) },
        { "name": "take_snapshot", "description": "Record the plan as it stands at the status date (closes a reporting period), with a label and comment.", "inputSchema": obj(json!({ "label": { "type": "string" }, "comment": { "type": "string" } }), &[]) },
        { "name": "period_report", "description": "The progress report for a week or month (the latest at the status date, or the one ending on a date): planned and actual %, finish and its variance, SPI, CPI, tasks completed, started, slipped and coming up, milestones, progress by WBS.", "inputSchema": obj(json!({ "period": { "type": "string", "enum": ["week", "month"] }, "end": { "type": "string" } }), &[]) },
        { "name": "milestone_trend", "description": "Each milestone's forecast over the snapshots and today, against its baseline: which milestones keep slipping.", "inputSchema": none() },
        { "name": "earned_value", "description": "Earned value at the status date: PV, EV, AC, BAC, SV, CV, SPI, CPI, and earned schedule (SPI(t), SV(t) in working days, forecast finish).", "inputSchema": none() },
        { "name": "get_health_settings", "description": "The schedule check limits (percent allowed, high float, long duration, long lag, minimum index) and each check's weight in the health score, with the current score.", "inputSchema": none() },
        { "name": "set_health_settings", "description": "Change check limits ({\"high_float\":44,\"pct\":5}) and weights ({\"logic\":3,\"resources\":0}) of the health score.", "inputSchema": obj(json!({ "limits": { "type": "object" }, "weights": { "type": "object" } }), &[]) },
        { "name": "level_preview", "description": "What resource levelling would do (all tasks, or some), without changing anything: tasks that move, the finish before and after, over-allocated days before and after.", "inputSchema": obj(json!({ "uids": ids("Task") }), &[]) },
        { "name": "critical_chain", "description": "Critical chain (CCPM) on, off, or rebuilt. On: tasks run on focused durations (share of the safe duration, 0.5 by default; focused durations already typed are kept unless reset), people are levelled, and every chain end gets a chain: the one ending last is the critical chain (project buffer), each other one that ends on its own (a phase held by a date) gets a phase buffer. Sizing (method): half (50 % of the safety removed), ssq (root of the sum of squares), pct (pct × the chain's focused length) or risk (project buffer = finish at the confidence 50/80/90 less the focused finish); min_days is the smallest buffer. Feeding buffers where chains join (unless feeding is false), feeding chains as late as possible (unless feeding_late is false); milestone_buffers adds one before each milestone on a chain; resource_buffers adds an alert milestone resource_days before a person joins a chain. Called again while on, it rebuilds the buffers. Returns the chains, the buffers, warnings (chain ends left unprotected, buffers past a later phase's start) and the focused and committed finish. Ask the user first: it changes every task's duration.", "inputSchema": obj(json!({ "on": { "type": "boolean" }, "share": { "type": "number" }, "method": { "type": "string", "enum": ["half", "ssq", "pct", "risk"] }, "pct": { "type": "number" }, "min_days": { "type": "number" }, "confidence": { "type": "integer", "enum": [50, 80, 90] }, "feeding": { "type": "boolean" }, "feeding_late": { "type": "boolean" }, "milestone_buffers": { "type": "boolean" }, "resource_buffers": { "type": "boolean" }, "resource_days": { "type": "number" }, "reset": { "type": "boolean" } }), &["on"]) },
        { "name": "critical_chain_status", "description": "Critical chain: whether it is on, the chain, each buffer (size, used, share used, zone green/yellow/red, the chain it protects) and its fever chart readings, and the focused and committed finish. Read-only.", "inputSchema": obj(json!({}), &[]) },
        { "name": "update_buffer_status", "description": "Critical chain buffer status on a date (YYYY-MM-DD; empty: the status date): each buffer gives up what its chain has used, so the dates it protects hold until it runs out, and the reading goes on the fever chart.", "inputSchema": obj(json!({ "date": { "type": "string" } }), &[]) },
        { "name": "level_resources", "description": "Level resources (all tasks, or some): delays tasks so no one is booked over capacity. Run level_preview first and ask the user.", "inputSchema": obj(json!({ "uids": ids("Task") }), &[]) },
        { "name": "clear_levelling", "description": "Remove the levelling delays (all tasks, or some).", "inputSchema": obj(json!({ "uids": ids("Task") }), &[]) },
        { "name": "optimise_resources", "description": "Read only: resource-constrained optimisation, a proposal. Searches for the shortest finish that keeps every person and crew within capacity (all tasks, or some) and returns the options finish (shortest), peak (lowest peak resource use), balanced and levelling (today's Level All, the reference): each with its finish, days later than with no levelling, peak per resource, delay added and tasks moved; the option the objective picks; what holds the finish (the chain of tasks waiting for a resource or a link); and the days one more unit of each resource on the chain would gain. Settings: objective (finish, peak, balanced), finish_by (YYYY-MM-DD: the lowest peak within it), budget_ms, iterations, seed; missing ones come from the plan. Show the user, then apply_resource_option.", "inputSchema": obj(json!({ "uids": ids("Task"), "objective": { "type": "string", "enum": ["finish", "peak", "balanced"] }, "finish_by": { "type": "string" }, "budget_ms": { "type": "integer" }, "iterations": { "type": "integer" }, "seed": { "type": "integer" } }), &[]) },
        { "name": "apply_resource_option", "description": "Write an option of optimise_resources as levelling delays (one undo step; clear_levelling takes them out): option finish, peak, balanced or levelling, with the same settings (kept in the plan).", "inputSchema": obj(json!({ "option": { "type": "string", "enum": ["finish", "peak", "balanced", "levelling"] }, "uids": ids("Task"), "objective": { "type": "string" }, "finish_by": { "type": "string" }, "budget_ms": { "type": "integer" }, "iterations": { "type": "integer" }, "seed": { "type": "integer" } }), &["option"]) },
        { "name": "update_project", "description": "Update Project: RECORDS PROGRESS as scheduled through a date on every task due by then (% complete and actual dates, marked as assumed), or (reschedule) moves unfinished work to start after it. Ask the user first; to move only the status date use set_status_date.", "inputSchema": obj(json!({ "through": { "type": "string" }, "reschedule": { "type": "boolean" } }), &["through"]) },
        { "name": "update_progress_from_file", "description": "Update from Spreadsheet: read progress from a workbook or CSV (one row per activity: actual start, % complete, actual finish, remaining duration), matched to tasks by Activity ID (key_by: code, uid, wbs or name), never by row position. Without apply it only previews: the changes, IDs not in the plan, summaries left out and values it could not read. apply true makes the changes as one Undo step (measured progress); show the preview to the user and ask first.", "inputSchema": obj(json!({ "path": { "type": "string" }, "sheet": { "type": "string" }, "key_by": { "type": "string", "enum": ["code", "uid", "wbs", "name"] }, "apply": { "type": "boolean" } }), &["path"]) },
        { "name": "mark_on_track", "description": "Mark tasks on track: records progress as scheduled up to the status date (marked as assumed). Ask the user first.", "inputSchema": obj(json!({ "uids": uids() }), &["uids"]) },
        { "name": "split_task", "description": "Split a task: a pause (gap, like 3d) after some of its work (after, like 2d).", "inputSchema": obj(json!({ "uid": uid(), "after": { "type": "string" }, "gap": { "type": "string" } }), &["uid", "after", "gap"]) },
        { "name": "save_interim", "description": "Save the current start and finish of every task as interim plan 1–10 (Start1/Finish1 …), a lighter record than a baseline.", "inputSchema": obj(json!({ "n": { "type": "integer" } }), &["n"]) },
        { "name": "list_constraint_log", "description": "The constraint log of the look-ahead: what must be in place before a task can start (drawings, materials, permits…), its owner, need date and status.", "inputSchema": none() },
        { "name": "set_constraint_log_item", "description": "Add (no id) or change an entry of the constraint log: uid (the task held up), kind, text, owner, need (date), status (Open, Closed); remove deletes it.", "inputSchema": obj(json!({ "id": { "type": "integer" }, "uid": uid(), "kind": { "type": "string" }, "text": { "type": "string" }, "owner": { "type": "string" }, "need": { "type": "string" }, "status": { "type": "string" }, "remove": { "type": "boolean" } }), &[]) },
        { "name": "resource_usage", "description": "Hours or cost per week or month, by resource or by task (over-allocated periods marked), or people per period by trade (by: trade).", "inputSchema": obj(json!({ "by": { "type": "string", "enum": ["resource", "task", "trade"] }, "what": { "type": "string", "enum": ["work", "cost"] }, "unit": { "type": "string", "enum": ["week", "month"] } }), &[]) },
    ]);
    // Registers, baselines, exports, sheets and dashboards (0.9.5).
    let rid = |what: &str| json!({ "type": "integer", "description": format!("The {what}'s id (0 or none adds one)") });
    let item = |what: &str, fields: &str| json!({ "type": "object", "description": format!("{what} fields to set: {fields}. Dates YYYY-MM-DD.") });
    let style = || json!({ "type": "object", "description": "bold, italic, underline, strike (true/false), color and fill (#RRGGBB), size (px), font, align (left, center, right), border (\"thin #000000\": thin, med, thick, dbl, dash, dot); an empty value removes it" });
    let fourth = json!([
        { "name": "contract_status", "description": "The Contract Register: value and revised value, contract dates (forecast against the date, float, delay damages), payment milestones (due, invoiced, paid), variations, notices and their time bars, guarantees and their expiry, invoices and obligations, each with the status the app works out.", "inputSchema": none() },
        { "name": "set_contract", "description": "The contract's number, value, warning days (a contract date with less float is at risk), the kinds of notice with the days each allows, the days before a guarantee's expiry to flag it, and the days to pay an invoice.", "inputSchema": obj(json!({ "number": { "type": "string" }, "value": { "type": "number" }, "warn_days": { "type": "integer" }, "notice_kinds": { "type": "array", "items": { "type": "object" }, "description": "[{name, days}]" }, "expiry_warn": { "type": "integer" }, "invoice_terms": { "type": "integer" } }), &[]) },
        { "name": "set_contract_date", "description": "Add or change a contract date (met by a task's finish), or remove it.", "inputSchema": obj(json!({ "id": rid("contract date"), "fields": item("Contract date", "name, task (uid), date, value, ld_rate (% per week), ld_cap (%), grace (days), note"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "set_payment", "description": "Add or change a payment milestone (a share or amount, due some days after its task finishes), or remove it.", "inputSchema": obj(json!({ "id": rid("payment"), "fields": item("Payment", "name, pct, amount, task (uid), terms (days), invoiced, paid"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "document_register", "description": "The vendor document register: each document's planned, actual and forecast dates of the steps its class sets (the register's own classes, steps and return codes), revisions and resubmissions, and the progress earned against planned.", "inputSchema": none() },
        { "name": "set_vendor_document", "description": "Add or change a vendor document, or remove it.", "inputSchema": obj(json!({ "id": rid("document"), "fields": item("Document", "number, title, vendor, package, disc, kind, class (1 = the register's first class, 2 the second …), key, state (Active, Hold, Deleted… from the States list), offset (P + n), first (date), weight, task (uid that needs it), remarks, own ({column name: value} for the register's own columns)"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "log_submission", "description": "Record a submission of a vendor document and the client's return (or change one by id).", "inputSchema": obj(json!({ "id": rid("submission"), "fields": item("Submission", "doc (document id), rev, purpose (ICR, IFA, IFC1…), transmittal, sent, ret_transmittal, returned, code (Code 1…), crs") }), &[]) },
        { "name": "procurement_status", "description": "The procurement register: each order's planned and actual RFQ, PO, manufacturing, inspection release and delivery, promised date, float to need, and progress.", "inputSchema": none() },
        { "name": "set_order", "description": "Add or change an order (equipment item or sub-order), or remove it.", "inputSchema": obj(json!({ "id": rid("order"), "fields": item("Order", "tag, name, vendor, origin, po_no, value, long_lead, task (uid), need (uid), required, planned and actual ([RFQ, PO, manufacturing, IRN, delivery] dates or null), mfg_pct, promised, remarks"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "set_variation", "description": "Add or change a variation (change order) in the Contract Register, or remove it. Approved variations add their approved amount to the contract value.", "inputSchema": obj(json!({ "id": rid("variation"), "fields": item("Variation", "no, desc, raised_by (Client or Us), status (Draft, Submitted, Approved, Rejected), submitted, decided, claimed, approved, days_claimed, days_granted, delay_event, remarks"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "set_notice", "description": "Add or change a contract notice (its time bar: due the days allowed after the event; 0 days takes its kind's days from set_contract notice_kinds), or remove it.", "inputSchema": obj(json!({ "id": rid("notice"), "fields": item("Notice", "no, event, kind, event_date, days, sent, our_ref, linked (a variation number)"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "set_guarantee", "description": "Add or change a bond, guarantee or insurance (expiry against the task that releases it), or remove it.", "inputSchema": obj(json!({ "id": rid("guarantee"), "fields": item("Guarantee", "name, basis, amount, issuer, number, from, expires, task (uid that releases it), after (days after that task), released"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "set_invoice", "description": "Add or change an invoice (optionally billing a payment milestone by its id), or remove it.", "inputSchema": obj(json!({ "id": rid("invoice"), "fields": item("Invoice", "no, payment (payment milestone id), amount, invoiced, terms (days; 0 = the contract's), certified, retention, paid, remarks"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "set_obligation", "description": "Add or change a contract obligation (once, or every week, month or quarter from its first due date), or remove it.", "inputSchema": obj(json!({ "id": rid("obligation"), "fields": item("Obligation", "clause, what, party (Us or Client), owner, due, every ('', week, month, quarter), done (last done), remarks"), "remove": { "type": "boolean" } }), &[]) },
        { "name": "log_submissions", "description": "Log the next submission of several vendor documents at once, as the window's Log submission does: one transmittal (default the next number) and date (default today), each document's next revision and the purpose its class needs next unless given.", "inputSchema": obj(json!({ "docs": { "type": "array", "items": {}, "description": "Document ids or numbers" }, "transmittal": { "type": "string" }, "sent": { "type": "string" }, "rev": { "type": "string" }, "purpose": { "type": "string" } }), &["docs"]) },
        { "name": "log_returns", "description": "Log the client's return of several documents at once: each one's latest submission not yet returned gets the code, the date (default today) and the return transmittal.", "inputSchema": obj(json!({ "docs": { "type": "array", "items": {}, "description": "Document ids or numbers" }, "code": { "type": "string" }, "returned": { "type": "string" }, "ret_transmittal": { "type": "string" }, "crs": { "type": "string" } }), &["docs", "code"]) },
        { "name": "record_milestone", "description": "Record a procurement milestone for several orders at once: milestone 0 RFQ, 1 PO, 2 manufacturing start, 3 inspection release, 4 delivery (default each order's next one), on a date (default today).", "inputSchema": obj(json!({ "orders": { "type": "array", "items": {}, "description": "Order ids or item numbers" }, "milestone": { "type": "integer" }, "date": { "type": "string" } }), &["orders"]) },
        { "name": "register_card", "description": "One document's or order's card: its fields, where it stands and its whole history (submissions, or expediting notes).", "inputSchema": obj(json!({ "register": { "type": "string", "enum": ["documents", "procurement"] }, "key": { "description": "Its id, document number or item number" } }), &["register", "key"]) },
        { "name": "set_register_settings", "description": "A register's lists (vendors, disciplines, states, your own…), own columns (text, number, date, list, or a formula per row such as =[Review due]-TODAY()) and status words (the client's word for each status key). Only the keys given change; renames do not reach the rows (use set_vendor_document or set_order for that).", "inputSchema": obj(json!({ "register": { "type": "string", "enum": ["documents", "procurement"] }, "lists": { "type": "array", "items": { "type": "object" }, "description": "[{key, name, items:[{value, label, off}]}]" }, "columns": { "type": "array", "items": { "type": "object" }, "description": "[{name, kind, formula}]" }, "words": { "type": "object", "description": "{status key: word}" } }), &["register"]) },
        { "name": "workload", "description": "People against weeks (or months), by trade: hours booked and capacity per period, where each person is over capacity, their highest share of capacity, and the tasks that make up their hours.", "inputSchema": obj(json!({ "unit": { "type": "string", "enum": ["week", "month"] } }), &[]) },
        { "name": "role_candidates", "description": "A role's (generic resource's) tasks and hours, and the people who could take them: free hours on the role's days, their trade first.", "inputSchema": obj(json!({ "role": ruid(), "uids": uids() }), &["role"]) },
        { "name": "assign_role", "description": "Give a role's work on some tasks (uids; all its tasks when empty) to a named person, keeping units, rate table, contour and typed hours. One Undo step.", "inputSchema": obj(json!({ "role": ruid(), "person": ruid(), "uids": uids() }), &["role", "person"]) },
        { "name": "move_work", "description": "Move a task's work from one person to another (to: resource uid, keeping the units), and/or make it start no earlier than a date (start). One Undo step.", "inputSchema": obj(json!({ "uid": uid(), "from": { "type": "integer", "description": "Resource uid on the task" }, "to": { "type": "integer" }, "start": { "type": "string" } }), &["uid"]) },
        { "name": "milestones", "description": "Every milestone: forecast (or actual) against a baseline (default 0) and every saved baseline, the deadline and contract date it meets, float in working days, days moved since the last period close, the forecast at each period close, and a status (Achieved, Achieved late, Late, Slipping, At risk, On track, No baseline).", "inputSchema": obj(json!({ "baseline": { "type": "integer" } }), &[]) },
        { "name": "task_board", "description": "The Task Board: cards in columns with their lane, the critical edge, float in days, progress, steps, people, dates, late, blocked (and why) and what each task waits for (vendor documents, orders). kind: tasks (default), documents or orders; by: status (default) or a field key (res, responsible, a code…); lanes: a field key or phase; weeks: a look-ahead (0 = all). Only the keys given change what is shown, not the plan.", "inputSchema": obj(json!({ "kind": { "type": "string", "enum": ["tasks", "documents", "orders"] }, "by": { "type": "string" }, "lanes": { "type": "string" }, "weeks": { "type": "integer" } }), &[]) },
        { "name": "move_card", "description": "Move a card on the Task Board, as dragging it does. Tasks by status: todo (clears the actuals), doing (actual start on the date), done (actual finish), blocked (needs reason). Tasks by a field: the column's value. Documents: review (logs the next submission), resubmit or done (logs the return with the register's code), blocked. Orders: m1–m5 records the milestones up to that column on the date, blocked. One Undo step.", "inputSchema": obj(json!({ "kind": { "type": "string", "enum": ["tasks", "documents", "orders"] }, "id": { "type": "integer", "description": "Task uid, document id or order id (see task_board)" }, "to": { "type": "string", "description": "Column key" }, "date": { "type": "string" }, "reason": { "type": "string" } }), &["id", "to"]) },
        { "name": "set_board", "description": "The Task Board's settings saved with the plan: kind, by, lanes, weeks, and WIP limits per column key ({\"doing\": 5}).", "inputSchema": obj(json!({ "kind": { "type": "string" }, "by": { "type": "string" }, "lanes": { "type": "string" }, "weeks": { "type": "integer" }, "wip": { "type": "object" } }), &[]) },
        { "name": "log_expediting", "description": "Add a note to an order's expediting log.", "inputSchema": obj(json!({ "id": { "type": "integer" }, "note": { "type": "string" }, "date": { "type": "string" }, "by": { "type": "string" } }), &["id", "note"]) },
        { "name": "list_baselines", "description": "Which baselines (0–10) are set: how many tasks, and the project finish in each.", "inputSchema": none() },
        { "name": "baseline_variance", "description": "Tasks against a baseline (default 0): start and finish variance in days, slipped most first.", "inputSchema": obj(json!({ "n": { "type": "integer" }, "limit": { "type": "integer" } }), &[]) },
        { "name": "clear_baseline", "description": "Clear a baseline (0–10) for the whole plan or some tasks. Ask the user first.", "inputSchema": obj(json!({ "n": { "type": "integer" }, "uids": uids() }), &["n"]) },
        { "name": "export_plan", "description": "Save a copy of the plan in another format to the Downloads folder: xlsx, ods, csv, xml (Project XML), xer, pmxml, mpx, json, html, ics.", "inputSchema": obj(json!({ "format": { "type": "string", "enum": ["xlsx", "ods", "csv", "xml", "xer", "pmxml", "mpx", "json", "html", "ics"] } }), &["format"]) },
        { "name": "export_register", "description": "Save a register as a workbook to the Downloads folder: documents, procurement or delays (the delay analysis).", "inputSchema": obj(json!({ "register": { "type": "string", "enum": ["documents", "procurement", "delays"] } }), &["register"]) },
        { "name": "add_sheet", "description": "Add a sheet (spreadsheet tab), optionally with cells: {\"A1\":\"Vendor\",\"B1\":\"=SUM(B2:B9)\"}.", "inputSchema": obj(json!({ "name": { "type": "string" }, "cells": { "type": "object" } }), &["name"]) },
        { "name": "rename_sheet", "description": "Rename a sheet (formulas that refer to it follow).", "inputSchema": obj(json!({ "name": { "type": "string" }, "to": { "type": "string" } }), &["name", "to"]) },
        { "name": "delete_sheet", "description": "Delete a sheet. Ask the user first.", "inputSchema": obj(json!({ "name": { "type": "string" } }), &["name"]) },
        { "name": "format_sheet_cells", "description": "Format cells of a sheet (a range like A1:D1): bold, colours, size, alignment, borders; and column widths in px ({\"A\":180}).", "inputSchema": obj(json!({ "name": { "type": "string" }, "range": { "type": "string" }, "style": style(), "widths": { "type": "object" } }), &["name"]) },
        { "name": "set_number_format", "description": "Number format of sheet cells (a range): #,##0.00, 0.0%, dd-mmm-yy, \"$\"#,##0 …; empty for General.", "inputSchema": obj(json!({ "name": { "type": "string" }, "range": { "type": "string" }, "format": { "type": "string" } }), &["name", "range", "format"]) },
        { "name": "define_name", "description": "Add, change or (empty formula) remove a defined name for the sheets' formulas, e.g. Rate =Inputs!$B$2.", "inputSchema": obj(json!({ "name": { "type": "string" }, "formula": { "type": "string" }, "comment": { "type": "string" } }), &["name"]) },
        { "name": "format_tasks", "description": "Format rows of the task sheet (or one column of them): bold, italic, colours, size…", "inputSchema": obj(json!({ "uids": uids(), "column": { "type": "string", "description": "A field key (name, start…); none for the whole row" }, "style": style() }), &["uids", "style"]) },
        { "name": "list_dashboards", "description": "The plan's own dashboards and their tiles.", "inputSchema": none() },
        { "name": "add_dashboard", "description": "Add a dashboard (or replace one of the same name) with tiles: [{\"kind\":\"number\",\"title\":\"SPI\",\"formula\":\"=SPI\",\"size\":3}, {\"kind\":\"ring\",\"title\":\"Progress\",\"formula\":\"=PercentComplete\"}, {\"kind\":\"chart\",\"title\":\"S-curve\",\"plan\":\"scurve\",\"size\":12}, {\"kind\":\"table\",\"title\":\"Late\",\"plan\":\"late\"}, {\"kind\":\"text\",\"text\":\"Notes\"}]. Plan charts: scurve, periodbars, phases, costev, manpower, hse; project-controls visuals (kind chart): perf (SPI, CPI and SPI(t) over the closed periods), crittrend (critical and near-critical counts and the driving path float per period), mstrend (milestone trend), variance (actual − planned % by phase; opt = outline level), lookstrip (mini Gantt of the coming weeks; opt = weeks 2–6), heat (progress by phase and period; opt = outline level), capacity (manpower against capacity), procstatus, riskmatrix, quality (schedule check score), docstatus, changes (what changed since the last closed period); lists: milestones, late, critical, upcoming, completed. Size 3, 4, 6, 8 or 12 (of 12).", "inputSchema": obj(json!({ "name": { "type": "string" }, "tiles": { "type": "array", "items": { "type": "object" } } }), &["name", "tiles"]) },
        { "name": "delete_dashboard", "description": "Delete one of the plan's dashboards.", "inputSchema": obj(json!({ "name": { "type": "string" } }), &["name"]) },
    ]);
    // Task Path, project details, recurring tasks, rules of credit and steps (0.9.6).
    let fifth = json!([
        { "name": "task_path", "description": "A task's path: its driving predecessors (the chain that sets its dates), other predecessors, the successors it drives, and other successors.", "inputSchema": obj(json!({ "uid": uid() }), &["uid"]) },
        { "name": "set_project_info", "description": "The project's details: name, code, description, client, manager, location, company.", "inputSchema": obj(json!({ "name": { "type": "string" }, "code": { "type": "string" }, "description": { "type": "string" }, "client": { "type": "string" }, "manager": { "type": "string" }, "location": { "type": "string" }, "company": { "type": "string" } }), &[]) },
        { "name": "add_recurring_task", "description": "Add a recurring task (a summary with one occurrence every day, week or month, e.g. a weekly progress meeting) after a task or at the end.", "inputSchema": obj(json!({ "name": { "type": "string" }, "duration": { "type": "string" }, "every": { "type": "string", "enum": ["day", "week", "month"] }, "interval": { "type": "integer" }, "count": { "type": "integer" }, "start": { "type": "string" }, "after_uid": uid() }), &["name", "every", "count", "start"]) },
        { "name": "list_credit_rules", "description": "The rules of credit (steps of a kind of work and the share of progress each earns): the plan's own and the built-in ones.", "inputSchema": none() },
        { "name": "apply_credit_rule", "description": "Give tasks the steps of a rule of credit; their progress is then measured by the steps done (physical %).", "inputSchema": obj(json!({ "uids": uids(), "rule": { "type": "string" } }), &["uids", "rule"]) },
        { "name": "set_task_steps", "description": "A task's steps (name, weight, done), replacing its list; with weights, the steps done set its physical %.", "inputSchema": obj(json!({ "uid": uid(), "steps": { "type": "array", "items": { "type": "object" } } }), &["uid", "steps"]) },
        { "name": "mark_step_done", "description": "Tick (or untick) one step of a task by its name; the task's physical % follows.", "inputSchema": obj(json!({ "uid": uid(), "step": { "type": "string" }, "done": { "type": "boolean" } }), &["uid", "step"]) },
    ]);
    // The weekly timesheet (0.14.8).
    let hours = json!([
        { "name": "get_timesheet", "description": "A person's timesheet week (or everyone's without person): each task's hours booked per day, the week's planned hours from the assignment, hours booked to date and what is left, the person's working hours per day and the days they are over. week: any day of the week (YYYY-MM-DD; default the status date or today); show: assigned, progress or all.", "inputSchema": obj(json!({ "person": { "type": "string", "description": "Resource name or uid" }, "week": { "type": "string" }, "show": { "type": "string", "enum": ["assigned", "progress", "all"] } }), &[]) },
        { "name": "book_hours", "description": "Book a person's timesheet hours: entries [{\"uid\": task uid, \"date\": \"YYYY-MM-DD\", \"hours\": 7.5}] (0 clears a day). The person must be on the task unless add_assignment (added at 0 units, dates kept). One Undo step. Apply to Progress is done by the user in the window.", "inputSchema": obj(json!({ "person": { "type": "string", "description": "Resource name or uid" }, "entries": { "type": "array", "items": { "type": "object" } }, "add_assignment": { "type": "boolean" } }), &["person", "entries"]) },
    ]);
    // The budget, its change log and the funding (0.14.10).
    let budget = json!([
        { "name": "get_budget", "description": "The project budget by cost account (WBS items, rolled up through the WBS): original, approved changes, current budget, pending changes, baseline cost (BAC), forecast (EAC), actual cost, committed (orders placed), budget less EAC and less baseline; contingency, management reserve, the unallocated cost and the totals; and the funding check per period (funds available against planned and forecast spend, the short periods). unit: week or month for the funding.", "inputSchema": obj(json!({ "unit": { "type": "string", "enum": ["week", "month"] } }), &[]) },
        { "name": "list_budget_changes", "description": "The budget-change log: number, date, title, reason, from and to account, amount, status (Draft, Submitted, Approved, Rejected), who raised and decided it, and each account's budget after it. status filters.", "inputSchema": obj(json!({ "status": { "type": "string" } }), &[]) },
        { "name": "add_budget_change", "description": "Add a budget change as a Draft (the user submits and approves it in the window). to: the account it is for, and from: the account it comes from for a transfer (contingency or reserve to draw them down); each an Activity ID, a WBS number, a WBS item's name, a task uid, \"contingency\" or \"reserve\". amount: + or − for an increase or decrease (positive for a transfer). Optional number (default BC-001…), date (YYYY-MM-DD), reason, by, tasks (uids), variation (a Contract Register variation id). One Undo step.", "inputSchema": obj(json!({ "title": { "type": "string" }, "amount": { "type": "number" }, "to": { "type": "string" }, "from": { "type": "string" }, "reason": { "type": "string" }, "number": { "type": "string" }, "date": { "type": "string" }, "by": { "type": "string" }, "tasks": uids(), "variation": { "type": "integer" } }), &["title", "amount", "to"]) },
    ]);
    // The issues register and its threshold rules (0.14.11).
    let issues = json!([
        { "name": "list_issues", "description": "The issues register: number (IS-001…), title, subject (task, budget account, document, order, check or the plan), the rule that raised it (or added by hand), severity, owner, status (Open, In progress, Resolved, Closed), raised and due dates, the value against the limit when raised and now, whether the plan has cleared it, and its notes; with the threshold rules and how many breaches each finds now. status, severity and owner filter.", "inputSchema": obj(json!({ "status": { "type": "string" }, "severity": { "type": "string", "enum": ["Low", "Medium", "High"] }, "owner": { "type": "string" } }), &[]) },
        { "name": "check_thresholds", "description": "What checking the threshold rules at the status date would do, without doing it: the new breaches it would raise as issues, the issues the plan has cleared, those that come back, and how many stay breached. The user checks in the window (Issues › Check Now, or Update Period).", "inputSchema": none() },
        { "name": "add_issue", "description": "Add an issue by hand (Open, numbered IS-001… unless number is given). Optional uid (the task it is about), severity (Low, Medium, High; default Medium), owner, due (YYYY-MM-DD), note (a first note). One Undo step.", "inputSchema": obj(json!({ "title": { "type": "string" }, "uid": { "type": "integer" }, "severity": { "type": "string", "enum": ["Low", "Medium", "High"] }, "owner": { "type": "string" }, "due": { "type": "string" }, "number": { "type": "string" }, "note": { "type": "string" } }), &["title"]) },
        { "name": "add_issue_note", "description": "Add a note (an action, a decision, what was done) to an issue, by its id or number. One Undo step.", "inputSchema": obj(json!({ "issue": { "type": "string", "description": "Issue id or number (IS-001)" }, "text": { "type": "string" }, "by": { "type": "string" } }), &["issue", "text"]) },
    ]);
    // The views library on this computer (0.14.12): the window reads the library file.
    let views = json!([
        { "name": "list_view_library", "description": "The views library on this computer (outside any plan, for every plan): saved layouts, tables, filters, groups and bar styles, the user's own and the shared team folder's (read-only), each with its id, kind, name, what it holds, the custom fields and activity codes it names, whether new plans get it, and its status in this plan: in (the plan has it, the same), differs (the plan's copy is not the same) or not (not in this plan). Also the plan's own views and whether each is in the library. kind and search filter.", "inputSchema": obj(json!({ "kind": { "type": "string", "enum": crate::viewlib::KINDS }, "search": { "type": "string" } }), &[]) },
        { "name": "use_library_item", "description": "Copy library items (ids from list_view_library) into this plan, in one Undo step. A layout brings the table, filter and group it uses where the plan lacks them. on_clash, for a name the plan already uses for something different: replace, both (keeps both: \"Name (2)\") or skip; without it a clash is refused and named, so ask the user. Fields the plan lacks (custom fields, activity codes) are left out and listed. Library items are never changed or deleted here.", "inputSchema": obj(json!({ "ids": { "type": "array", "items": { "type": "string" } }, "on_clash": { "type": "string", "enum": ["replace", "both", "skip"] } }), &["ids"]) },
    ]);
    // The window: what it shows, and its plans (0.9.10). The window runs these (src-tauri/src/ai.rs).
    let window = json!([
        { "name": "get_view", "description": "What the user is looking at in Datum Plan: the view, table, filter, grouping, sort, outline level and the selected tasks.", "inputSchema": none() },
        { "name": "show_view", "description": "Show a view: gantt, tracking, network, calendar, timeline, taskusage, relations, sheets, ressheet, resusage, resgraph, team, dashboard, progress, scurve, reports, builder, checks, risks, simrisk, delay, lookahead, manpower, portfolio, contract, documents, procurement, budget, issues, update, setup.", "inputSchema": obj(json!({ "view": { "type": "string" } }), &["view"]) },
        { "name": "use_table", "description": "Show a table (set of columns) in the task sheet: Entry, Schedule, Tracking, Cost, Work, Variance, Earned Value, Summary, Baseline, or one saved with the plan.", "inputSchema": obj(json!({ "table": { "type": "string" } }), &["table"]) },
        { "name": "filter_view", "description": "Filter the task sheet and Gantt in the window: a filter name from list_filters, or rules like filter_tasks; highlight shows matches without hiding the rest; clear shows all tasks.", "inputSchema": obj(json!({ "name": { "type": "string" }, "rules": { "type": "array", "items": { "type": "object" } }, "highlight": { "type": "boolean" }, "clear": { "type": "boolean" } }), &[]) },
        { "name": "group_view", "description": "Group the task sheet by fields (outermost first), e.g. [\"code:Area\",\"res\"]; an empty list removes the grouping.", "inputSchema": obj(json!({ "fields": { "type": "array", "items": { "type": "string" } } }), &["fields"]) },
        { "name": "sort_view", "description": "Sort the task sheet by fields, e.g. [{\"field\":\"finish\",\"desc\":false}]; an empty list goes back to plan order.", "inputSchema": obj(json!({ "fields": { "type": "array", "items": { "type": "object" } } }), &["fields"]) },
        { "name": "outline_view", "description": "Show outline levels up to a level (1 = top summaries only; 0 = all), or expand or collapse every summary.", "inputSchema": obj(json!({ "level": { "type": "integer" }, "all": { "type": "string", "enum": ["expand", "collapse"] } }), &[]) },
        { "name": "select_task", "description": "Select a task in the window and scroll the sheet and the Gantt to it (shows it if a filter or a collapsed summary hides it).", "inputSchema": obj(json!({ "uid": uid() }), &["uid"]) },
        { "name": "zoom_view", "description": "Zoom the Gantt or a sheet: in, out, or entire (the whole project on screen).", "inputSchema": obj(json!({ "to": { "type": "string", "enum": ["in", "out", "entire"] } }), &["to"]) },
        { "name": "gantt_options", "description": "What the Gantt shows: critical (red critical bars), slack, late (late bars), labels, baseline_bars, and which baseline (0–10) the bars compare with. Only the ones given change.", "inputSchema": obj(json!({ "critical": { "type": "boolean" }, "slack": { "type": "boolean" }, "late": { "type": "boolean" }, "labels": { "type": "boolean" }, "baseline_bars": { "type": "boolean" }, "baseline": { "type": "integer" } }), &[]) },
        { "name": "task_path_view", "description": "Turn Task Path on or off in the window (colours the selected task's driving predecessors, predecessors, driven successors and successors); with a uid it selects that task.", "inputSchema": obj(json!({ "on": { "type": "boolean" }, "uid": uid() }), &["on"]) },
        { "name": "show_panes", "description": "Show or hide the details pane (with its tab: general, status, resources, predecessors, successors, codes, steps, notebook, expenses, docs, custom, risks, notes) and the timeline.", "inputSchema": obj(json!({ "details": { "type": "boolean" }, "tab": { "type": "string" }, "timeline": { "type": "boolean" } }), &[]) },
        { "name": "list_templates", "description": "The templates a new plan can start from (id, name, what it holds).", "inputSchema": none() },
        { "name": "new_plan", "description": "Open a new plan in a new tab: blank, or from a template id (list_templates).", "inputSchema": obj(json!({ "template": { "type": "string" } }), &[]) },
        { "name": "open_plan", "description": "Open a .dplan file in a new tab (or show it when it is open already). Only when the user asks, with the path they give.", "inputSchema": obj(json!({ "path": { "type": "string" } }), &["path"]) },
        { "name": "save_plan_as", "description": "Save the plan shown to a new .dplan file. Only when the user asks; an existing file is replaced only with overwrite true.", "inputSchema": obj(json!({ "path": { "type": "string" }, "overwrite": { "type": "boolean" } }), &["path"]) },
        { "name": "close_plan", "description": "Close a plan's tab (by tab number from list_plans; default the one shown). A plan with unsaved changes closes only with discard true; ask the user first.", "inputSchema": obj(json!({ "tab": { "type": "integer" }, "discard": { "type": "boolean" } }), &[]) },
    ]);
    // Project setup and details (0.9.11).
    let rid2 = || json!({ "type": "integer", "description": "The resource's uid, from list_resources" });
    let setup = json!([
        { "name": "get_project_settings", "description": "The project's settings: name, start, status date, project calendar, hours per day, new-task mode, currency, scheduling options, reporting periods, modules, percent decimals, baseline lock.", "inputSchema": none() },
        { "name": "set_project_settings", "description": "Change the project's name, start (YYYY-MM-DD), status date, project calendar (a name from list_calendars), hours per day, new tasks manual (true/false), or currency ({\"code\":\"EUR\",\"symbol\":\"€\",\"decimals\":2,\"after\":true}).", "inputSchema": obj(json!({ "name": { "type": "string" }, "start": { "type": "string" }, "status": { "type": "string" }, "calendar": { "type": "string" }, "hours_per_day": { "type": "number" }, "manual": { "type": "boolean" }, "currency": { "type": "object" } }), &[]) },
        { "name": "set_schedule_options", "description": "Scheduling options: keep_unstarted (true: unstarted work stays on its planned dates when the status date passes it, shown late; false, the default: it moves after the status date), retained (logic for out-of-sequence progress; false = progress override), critical_float_days (critical when total float ≤ this), longest_path (critical = longest path), float_paths (0–20), multi_critical (true: each chain that ends in the plan ends its own critical path, so a task with no successor has no float), open_ends_critical, level_within_slack, level_split, level_order (Standard, IdOnly, Priority), effort_default, task_type_default (FixedUnits, FixedDuration, FixedWork), from_finish with finish_date, res_cals (resource calendars drive task dates), lag_cal (Successor, Predecessor, Project, Elapsed).", "inputSchema": obj(json!({ "options": { "type": "object" } }), &["options"]) },
        { "name": "set_reporting_periods", "description": "Reporting periods: week_end (0 Monday … 6 Sunday), month_end (0 = the month's last day, or a day 1–31), weight of progress (duration, cost, work, physical).", "inputSchema": obj(json!({ "week_end": { "type": "integer" }, "month_end": { "type": "integer" }, "weight": { "type": "string" } }), &[]) },
        { "name": "set_baseline_lock", "description": "Lock or unlock the baseline dates for typing (they open locked). Ask the user before unlocking.", "inputSchema": obj(json!({ "locked": { "type": "boolean" } }), &["locked"]) },
        { "name": "rename_column", "description": "Give a column (field key or name) its own title in the task sheet, e.g. text1 → Vendor; an empty title gives back the field's name.", "inputSchema": obj(json!({ "column": { "type": "string" }, "title": { "type": "string" } }), &["column", "title"]) },
        { "name": "set_percent_decimals", "description": "Decimals shown for percentages in the task sheet (0, 1 or 2).", "inputSchema": obj(json!({ "decimals": { "type": "integer" } }), &["decimals"]) },
        { "name": "set_modules", "description": "Switch the plan's registers on or off: contract (dates, delay damages, payments), documents (vendor document register), procurement (orders and expediting). Only the ones given change.", "inputSchema": obj(json!({ "contract": { "type": "boolean" }, "documents": { "type": "boolean" }, "procurement": { "type": "boolean" } }), &[]) },
        { "name": "set_bar_colours", "description": "Gantt bar colours (#RRGGBB): fill (task bar), edge (outline and progress), cfill (critical bar), crit (critical outline), sum (summaries and milestones). Only the ones given change.", "inputSchema": obj(json!({ "fill": { "type": "string" }, "edge": { "type": "string" }, "cfill": { "type": "string" }, "crit": { "type": "string" }, "sum": { "type": "string" } }), &[]) },
        { "name": "set_conditional_formatting", "description": "Colour task-sheet cells by their value: rules [{\"column\":\"tf\",\"test\":\"<\",\"value\":\"0\",\"color\":\"#C0392B\",\"fill\":\"\",\"bold\":true}]; tests <, >, =, !=, contains, empty, any. Replaces the rules (append adds them).", "inputSchema": obj(json!({ "rules": { "type": "array", "items": { "type": "object" } }, "append": { "type": "boolean" } }), &["rules"]) },
        { "name": "set_period_notes", "description": "The narrative of a progress report: period (week or month) ending on a date, with summary, progress, issues, actions and look_ahead texts.", "inputSchema": obj(json!({ "period": { "type": "string", "enum": ["week", "month"] }, "end": { "type": "string" }, "summary": { "type": "string" }, "progress": { "type": "string" }, "issues": { "type": "string" }, "actions": { "type": "string" }, "look_ahead": { "type": "string" } }), &["period", "end"]) },
        { "name": "set_task_expenses", "description": "A task's expenses (replaces them): [{\"name\":\"Crane hire\",\"category\":\"Equipment\",\"vendor\":\"…\",\"planned\":12000,\"actual\":0,\"accrual\":\"Prorated\"}] (accrual Start, Prorated, End).", "inputSchema": obj(json!({ "uid": uid(), "expenses": { "type": "array", "items": { "type": "object" } } }), &["uid", "expenses"]) },
        { "name": "set_task_documents", "description": "A task's documents (replaces them): [{\"title\":\"GA drawing\",\"path\":\"…\",\"status\":\"Approved\",\"deliverable\":true}].", "inputSchema": obj(json!({ "uid": uid(), "docs": { "type": "array", "items": { "type": "object" } } }), &["uid", "docs"]) },
        { "name": "set_task_notebook", "description": "A task's notebook pages (replaces them): [{\"topic\":\"Method\",\"text\":\"…\"}].", "inputSchema": obj(json!({ "uid": uid(), "topics": { "type": "array", "items": { "type": "object" } } }), &["uid", "topics"]) },
        { "name": "set_resource_rates", "description": "A resource's cost rates over time in a rate table (A–E; A by default): [{\"from\":\"2027-01-01\",\"std\":85,\"ovt\":120,\"per_use\":0}] (from empty = from the start).", "inputSchema": obj(json!({ "resource_uid": rid2(), "table": { "type": "string" }, "rates": { "type": "array", "items": { "type": "object" } } }), &["resource_uid", "rates"]) },
        { "name": "set_resource_availability", "description": "A resource's maximum units over time: [{\"from\":\"2027-01-01\",\"to\":\"2027-03-31\",\"max\":3}] (3 = three people); replaces the list.", "inputSchema": obj(json!({ "resource_uid": rid2(), "periods": { "type": "array", "items": { "type": "object" } } }), &["resource_uid", "periods"]) },
        { "name": "set_resource_leave", "description": "A resource's own leave and holidays: add [{\"name\":\"Leave\",\"from\":\"2026-12-20\",\"to\":\"2026-12-24\"}], remove by name.", "inputSchema": obj(json!({ "resource_uid": rid2(), "add": { "type": "array", "items": { "type": "object" } }, "remove": { "type": "array", "items": { "type": "string" } } }), &["resource_uid"]) },
        { "name": "define_credit_rule", "description": "Add or change a rule of credit (weighted steps that measure physical progress): steps [{\"name\":\"Pulled\",\"weight\":50},…]; rename_from renames; remove deletes it.", "inputSchema": obj(json!({ "name": { "type": "string" }, "steps": { "type": "array", "items": { "type": "object" } }, "rename_from": { "type": "string" }, "remove": { "type": "boolean" } }), &["name"]) },
        { "name": "check_spelling", "description": "Unknown words in task names, notes, text fields and sheets, with suggestions (en-GB or en-US). Fix them with set_task_fields or set_sheet_cells.", "inputSchema": obj(json!({ "lang": { "type": "string", "enum": ["en-GB", "en-US"] } }), &[]) },
        { "name": "find_replace", "description": "Replace text in task names (or notes) across the plan, like Global Change: find, replace, in (name or notes), match_case. One Undo step; returns how many tasks changed.", "inputSchema": obj(json!({ "find": { "type": "string" }, "replace": { "type": "string" }, "in": { "type": "string", "enum": ["name", "notes"] }, "match_case": { "type": "boolean" } }), &["find", "replace"]) },
    ]);
    // Sheets in full (0.9.12).
    let sheet = || json!({ "type": "string", "description": "The sheet's name (get_sheet lists them)" });
    let sheets = json!([
        { "name": "insert_rows_columns", "description": "Insert whole rows (at a row number) or columns (at a letter) on a sheet; formulas on every sheet follow.", "inputSchema": obj(json!({ "name": sheet(), "what": { "type": "string", "enum": ["rows", "columns"] }, "at": { "type": "string", "description": "Row number like 5, or column letter like C" }, "count": { "type": "integer" } }), &["name", "what", "at"]) },
        { "name": "delete_rows_columns", "description": "Delete whole rows or columns of a sheet; formulas follow (references to deleted cells become #REF!). Ask the user first.", "inputSchema": obj(json!({ "name": sheet(), "what": { "type": "string", "enum": ["rows", "columns"] }, "at": { "type": "string" }, "count": { "type": "integer" } }), &["name", "what", "at"]) },
        { "name": "shift_cells", "description": "Insert or delete the cells of a range, moving the cells below (down) or to the right (right) to make room or close the gap.", "inputSchema": obj(json!({ "name": sheet(), "range": { "type": "string" }, "action": { "type": "string", "enum": ["insert", "delete"] }, "direction": { "type": "string", "enum": ["down", "right"] } }), &["name", "range", "action"]) },
        { "name": "move_sheet", "description": "Move a sheet tab to a position (1 = first).", "inputSchema": obj(json!({ "name": sheet(), "to": { "type": "integer" } }), &["name", "to"]) },
        { "name": "merge_cells", "description": "Merge a range into one cell (the top-left value shows across it), or unmerge it.", "inputSchema": obj(json!({ "name": sheet(), "range": { "type": "string" }, "unmerge": { "type": "boolean" } }), &["name", "range"]) },
        { "name": "freeze_panes", "description": "Keep rows at the top and columns at the left in view while scrolling (0 and 0 unfreezes).", "inputSchema": obj(json!({ "name": sheet(), "rows": { "type": "integer" }, "columns": { "type": "integer" } }), &["name"]) },
        { "name": "set_sheet_conditional_formatting", "description": "Colour sheet cells by their values: rules [{\"range\":\"C2:C50\",\"op\":\"lt\",\"a\":\"0\",\"style\":{\"color\":\"#C0392B\",\"bold\":true}}]. op: gt, ge, lt, le, eq, ne, between, notbetween (a, b); contains, notcontains, begins, ends (a); blank, notblank, dup, unique; top, bottom (a items); above, below (average); date (a: today, thisweek, nextweek, thismonth, past, future…); bar (data bars, style.fill colour); scale (colours a to b). Replaces the sheet's rules (append adds).", "inputSchema": obj(json!({ "name": sheet(), "rules": { "type": "array", "items": { "type": "object" } }, "append": { "type": "boolean" } }), &["name", "rules"]) },
        { "name": "set_cell_notes", "description": "Notes on sheet cells: {\"B4\":\"Price from the vendor's quote\"}; empty text removes a note.", "inputSchema": obj(json!({ "name": sheet(), "notes": { "type": "object" } }), &["name", "notes"]) },
        { "name": "hide_rows_columns", "description": "Hide (or with show, show again) rows by number and columns by letter.", "inputSchema": obj(json!({ "name": sheet(), "rows": { "type": "array", "items": { "type": "integer" } }, "columns": { "type": "array", "items": { "type": "string" } }, "show": { "type": "boolean" } }), &["name"]) },
        { "name": "set_sheet_tab", "description": "A sheet tab's colour (#RRGGBB, empty for none) and whether the tab is hidden.", "inputSchema": obj(json!({ "name": sheet(), "color": { "type": "string" }, "hidden": { "type": "boolean" } }), &["name"]) },
        { "name": "set_row_heights", "description": "Row heights in pixels: {\"1\":32,\"2\":24}; 0 gives back the normal height.", "inputSchema": obj(json!({ "name": sheet(), "heights": { "type": "object" } }), &["name", "heights"]) },
        { "name": "sort_range", "description": "Sort the rows of a range by columns: by [{\"column\":\"C\",\"desc\":true},{\"column\":\"A\"}]; header keeps the first row in place. Formulas, formats and notes move with their rows.", "inputSchema": obj(json!({ "name": sheet(), "range": { "type": "string" }, "by": { "type": "array", "items": { "type": "object" } }, "header": { "type": "boolean" } }), &["name", "range", "by"]) },
        { "name": "remove_duplicates", "description": "Remove rows of a range whose values in the given columns (letters; none = all) repeat an earlier row; header keeps the first row.", "inputSchema": obj(json!({ "name": sheet(), "range": { "type": "string" }, "columns": { "type": "array", "items": { "type": "string" } }, "header": { "type": "boolean" } }), &["name", "range"]) },
        { "name": "list_pictures", "description": "The plan's picture library (logos and images): id, name, role (client, us, vendor…), and where each is placed on sheets.", "inputSchema": none() },
        { "name": "place_picture", "description": "Place a library picture on a sheet at a cell (width and height in px, or fit inside the cell or merged range), or remove the picture at a cell.", "inputSchema": obj(json!({ "name": sheet(), "picture": { "type": "integer" }, "cell": { "type": "string" }, "width": { "type": "integer" }, "height": { "type": "integer" }, "fit": { "type": "boolean" }, "remove": { "type": "boolean" } }), &["name", "cell"]) },
    ]);
    // Many plans (0.9.13): the window runs these too, as they read and write other plan files.
    let path = |what: &str| json!({ "type": "string", "description": what });
    let plan_ref = || json!({ "description": "A tab number (list_plans), an open plan's name, or a .dplan file" });
    let many = json!([
        { "name": "list_plan_links", "description": "The shown plan's links to tasks in other plans: which task waits for which, the type and lag, and whether the other plan moved since the last update (state changed); also the tasks in other open plans that wait for this plan.", "inputSchema": none() },
        { "name": "list_link_targets", "description": "Without plan: the other open plans to link to. With plan: that plan's tasks (uid, code, name, dates) to pick a task_uid for link_to_plan.", "inputSchema": obj(json!({ "plan": plan_ref() }), &[]) },
        { "name": "link_to_plan", "description": "Make a task of the shown plan wait for tasks in other plans (Link to Plan): links [{\"plan\":1,\"task_uid\":7,\"type\":\"FS\",\"lag\":\"2d\"}] (lag +7ed is elapsed days). Replaces the task's links to other plans (append adds); an empty list removes them. Both plans must be saved. Their dates are brought in at once.", "inputSchema": obj(json!({ "uid": uid(), "links": { "type": "array", "items": { "type": "object" } }, "append": { "type": "boolean" } }), &["uid", "links"]) },
        { "name": "update_links", "description": "Bring links to other plans up to date (Update Links): the shown plan, or with all every open plan. Plans that are not open are read from their files and left as they are.", "inputSchema": obj(json!({ "all": { "type": "boolean" } }), &[]) },
        { "name": "list_subplans", "description": "Whether the shown plan is a master, a subplan or a plan on its own, and a master's subplans: file, level, found, tab if open, start, finish, % complete, tasks.", "inputSchema": none() },
        { "name": "new_subplan", "description": "A new subplan of the shown master: saved next to it with its calendars and currency, added to its list (at a position, level 0 = top) and opened in a tab. The master must be saved.", "inputSchema": obj(json!({ "name": { "type": "string" }, "level": { "type": "integer" }, "at": { "type": "integer" } }), &["name"]) },
        { "name": "add_subplan", "description": "Make a saved plan (a .dplan path) a subplan of the shown master. Only when the user asks.", "inputSchema": obj(json!({ "path": path("The .dplan file") }), &["path"]) },
        { "name": "remove_subplan", "description": "Take a subplan (its name or file) out of the shown master's project; its file is kept as it is. Ask the user first.", "inputSchema": obj(json!({ "file": { "type": "string" } }), &["file"]) },
        { "name": "open_subplans", "description": "Open every subplan of the shown master in tabs (the master stays shown); says which files were not found.", "inputSchema": none() },
        { "name": "apply_setup_to_subplans", "description": "Give the shown master's setup to its open subplans (Apply Setup to Subplans): parts from details, logos, print, calendars, currency, periods, codes, modules; tabs (default every open subplan). Each subplan can undo it.", "inputSchema": obj(json!({ "parts": { "type": "array", "items": { "type": "string" } }, "tabs": { "type": "array", "items": { "type": "integer" } } }), &["parts"]) },
        { "name": "list_scenarios", "description": "The what-if scenarios of the shown plan (copies saved next to it): name, file, finish, variance in days against the plan, health, tasks, open.", "inputSchema": none() },
        { "name": "new_scenario", "description": "A new what-if scenario: a copy of the shown (saved) plan saved next to it as \"Plan - Name.dplan\" and opened in a tab, to change freely.", "inputSchema": obj(json!({ "name": { "type": "string" } }), &["name"]) },
        { "name": "compare_scenario", "description": "What a scenario (name or file) changes against its plan: each change (added, deleted, name, duration, links, constraints, progress, dates) and the finish before and after.", "inputSchema": obj(json!({ "scenario": { "type": "string" } }), &["scenario"]) },
        { "name": "merge_scenario", "description": "Take chosen kinds of change from a scenario into its plan (the plan must be shown): kinds from tasks, names, dur, links, constraints, calendars, resources, progress. One Undo step. Ask the user first.", "inputSchema": obj(json!({ "scenario": { "type": "string" }, "kinds": { "type": "array", "items": { "type": "string" } } }), &["scenario", "kinds"]) },
        { "name": "compare_plans", "description": "Compare the shown plan (Now) with another plan file (Was: .dplan, .xml or .xer), task by unique ID: added, deleted, names, durations, links, constraints, progress, dates, and the finish variance.", "inputSchema": obj(json!({ "path": path("The other plan's file") }), &["path"]) },
        { "name": "portfolio", "description": "Every plan in the workspace folder (or the folder given) with its headline figures: start, finish, finish variance, % complete, cost, SPI, CPI, late and critical tasks, and register status.", "inputSchema": obj(json!({ "folder": { "type": "string" } }), &[]) },
        { "name": "resource_pool", "description": "The shared resource pool across the workspace's plans: each resource's hours by plan, the periods (day, week or month) it is over capacity, and its peak load (1 = full).", "inputSchema": obj(json!({ "unit": { "type": "string", "enum": ["day", "week", "month"] } }), &[]) },
        { "name": "set_pool_plan", "description": "Choose the plan (a .dplan path) whose resources are the shared pool; empty for none.", "inputSchema": obj(json!({ "path": path("The pool plan's file") }), &["path"]) },
        { "name": "take_from_pool", "description": "The shown plan's resources take the pool plan's rates, units and calendars (matched by name); add also brings the pool's other resources.", "inputSchema": obj(json!({ "add": { "type": "boolean" } }), &[]) },
        { "name": "import_plan", "description": "Open a plan from another scheduling program's file (.xml, .xer, .mpp, .json) in a new tab, with the import notes. Only when the user asks, with the path they give.", "inputSchema": obj(json!({ "path": path("The file to import") }), &["path"]) },
    ]);
    // Print and reports (0.9.14).
    let sheet_name = || json!({ "type": "string", "description": "The sheet's name (get_sheet lists them)" });
    let print = json!([
        { "name": "get_page_setup", "description": "The plan's page setup for printing and PDFs (paper, orientation, margins, pages wide, font, date range, header and footer), and the paper sizes.", "inputSchema": none() },
        { "name": "set_page_setup", "description": "Change the page setup (only the keys given): paper (A4, A3, A5, A2, A1, Letter, Legal, Tabloid), landscape, margins [top,right,bottom,left] mm, fit (pages wide), scale (%), font (pt), range (all or dates) with from and to (YYYY-MM-DD), unit (auto, day, week, month, quarter), wrap, notes, grid, idCol, repeat (headings on every page), legend (every, last, none), legendText, titleOn, title, titleSize, subtitle, footer: fPrinted, fTime, fPage, fStatus, fCompany, fRev, fText; subs (shown, collapsed, expanded, none). header_pictures {\"left\":[\"company\"],\"right\":[3]} places pictures (list_pictures ids) at the top.", "inputSchema": obj(json!({ "setup": { "type": "object" }, "header_pictures": { "type": "object" } }), &[]) },
        { "name": "list_charts", "description": "The charts on a sheet: id, kind, place (cell, size), ranges (cats, each series' vals and name), titles, axes and looks, with the series names read and the number of points.", "inputSchema": obj(json!({ "name": sheet_name() }), &["name"]) },
        { "name": "set_chart", "description": "Add a chart to a sheet, or change one (by id; only the fields given). chart: {kind: column|bar|line|area|scatter|pie|doughnut, stack: ''|stacked|percent, cell: 'H2', w, h (px), cats: 'A2:A20', series: [{name: 'Planned' or '=B1', vals: 'B2:B20' or 'Data!B2:B20', kind (column|line|area, for a combined chart), y2 (secondary axis), color '#RRGGBB', width (pt), dash (dash|dot), marker (none|circle|square|diamond|triangle), smooth, labels, trend (linear), hide (left out by the chart filter), pts: [{i (position in the series, from 0), color}] (one bar or point's own colour), lpos (''|outside|inside|center|base|above|below), lwhat (''=value|name|cat|catval)}], title, legend (bottom|top|right|left|none), labels, font (pt), x/y/y2: {title, min, max, major, fmt (number format like 0%, #,##0, dd-mmm-yy, mmm-yy), grid, hide, angle (labels: 0, -45, -90; null automatic), every (a label every n categories)}, table (a data table under the chart), empty (''=gaps|zero|span), bg, plot (colours), gap (% bar gap), skip: [category positions left out by the chart filter, from 0]}. series replaces the whole list.", "inputSchema": obj(json!({ "name": sheet_name(), "id": { "type": "integer" }, "chart": { "type": "object" } }), &["name", "chart"]) },
        { "name": "delete_chart", "description": "Remove a chart (by id, from list_charts) from a sheet.", "inputSchema": obj(json!({ "name": sheet_name(), "id": { "type": "integer" } }), &["name", "id"]) },
        { "name": "list_reports", "description": "The plan's own reports (Report Builder): each report's name and sections, and the kinds of section.", "inputSchema": none() },
        { "name": "set_report", "description": "Add or replace a Report Builder report: name and sections [{\"kind\":\"kpis\"},{\"kind\":\"scurve\",\"unit\":\"month\"},{\"kind\":\"table\",\"title\":\"Critical tasks\",\"cols\":[\"code\",\"name\",\"finish\",\"tf\"],\"filter\":\"Critical\"},{\"kind\":\"text\",\"title\":\"Summary\",\"text\":\"…\"}]. Kinds: kpis, scurve, periodbars, phases, costev, manpower, table, completed, lookahead, milestones, behind, notes, text, break. rename_from renames.", "inputSchema": obj(json!({ "name": { "type": "string" }, "sections": { "type": "array", "items": { "type": "object" } }, "rename_from": { "type": "string" } }), &["name", "sections"]) },
        { "name": "delete_report", "description": "Delete a Report Builder report by name. Ask the user first.", "inputSchema": obj(json!({ "name": { "type": "string" } }), &["name"]) },
        { "name": "get_period_notes", "description": "The progress report notes written for each week or month: summary, progress, issues, actions, look-ahead (set_period_notes writes them).", "inputSchema": obj(json!({ "period": { "type": "string", "enum": ["week", "month"] } }), &[]) },
        { "name": "narrative_context", "description": "Report pack narrative boxes (the user's commentary in a report pack, kept per reporting period). Without pack: every box of every pack, with its period and whether text is written. With pack and box (key or title): what to draft it from: the box and what to write, its period, the text now and last period's, key figures, the period result, milestones, protected-date warnings, the change record, accepted revisions, open risks and the look-ahead.", "inputSchema": obj(json!({ "pack": { "type": "string" }, "box": { "type": "string" } }), &[]) },
        { "name": "draft_narrative", "description": "Write your draft into a report pack's narrative box for the current period (read narrative_context first). It is kept as a draft the user reviews; one Undo step. Plain paragraphs; a line starting with \"- \" is a bullet. Only when the user asks; never export.", "inputSchema": obj(json!({ "pack": { "type": "string" }, "box": { "type": "string", "description": "The box's key or title, from narrative_context" }, "text": { "type": "string" } }), &["pack", "box", "text"]) },
        { "name": "show_report", "description": "Show a Report Builder report (by name) in the window.", "inputSchema": obj(json!({ "name": { "type": "string" } }), &["name"]) },
        { "name": "save_view_pdf", "description": "Save a view as a PDF in the user's Downloads folder, laid out with the plan's page setup, exactly as File › Print › Save as PDF: the view shown, or view (gantt, tracking, network, calendar, sheets, dashboard, progress, scurve, reports, …), or report (a Report Builder report's name). Windows only. Returns the file's path.", "inputSchema": obj(json!({ "view": { "type": "string" }, "report": { "type": "string" } }), &[]) },
    ]);
    // Locations, the line of balance and takt planning (0.14.16).
    let lob = json!([
        { "name": "list_locations", "description": "Read only: the location breakdown (Site › Building › Level › Zone): each location's id, name, path, depth (1 at the top), parent, quantity and unit, chainage, and the tasks in it (and under it) with their dates and % complete; the activity codes that could become locations; the takt trains; the line of balance settings.", "inputSchema": obj(json!({}), &[]) },
        { "name": "line_of_balance", "description": "Read only: the line of balance for one level of the locations: a flow line per trade (group: resource, wbs or code:NAME; empty chooses a Trade or Crew code, else resources, else WBS) through each location's start and finish, planned (baseline) and now (actual and forecast), each trade's production rate (planned, now, achieved; quantity or locations per working day), and warnings: converge (a following trade catches up with the one ahead), cross, buffer (under buffer_days or buffer_locs), shared (two trades in a location at once, when one_trade), gap (a crew away more than gap_days), each with the location, date and tasks. Missing settings come from the plan. With whatif_line and whatif_rate it also estimates that trade's finish at the new rate.", "inputSchema": obj(json!({ "level": { "type": "integer" }, "group": { "type": "string" }, "buffer_days": { "type": "number" }, "buffer_locs": { "type": "integer" }, "one_trade": { "type": "boolean" }, "gap_days": { "type": "number" }, "whatif_line": { "type": "string" }, "whatif_rate": { "type": "number" } }), &[]) },
        { "name": "generate_takt", "description": "Takt planning: generate (or update, with id) a takt train as one undo step: zones (location ids or names, in order; the takt zones), takt (working days), start (YYYY-MM-DD, optional), wagons [{name, takts (duration in takts, default 1), crew (people, default 1), res (resource name), buffer (buffer takts after it)}]. Writes a task per trade and zone under a summary for the train and one per trade, linked (each trade through the zones in order; the next trade in a zone after this one plus its buffer), with locations, the Trade code and the crew. Generating again updates the same tasks (matched by train, trade and zone), adds and removes what changed and keeps the actuals of work under way. preview true only returns the takt grid. Ask the user first.", "inputSchema": obj(json!({ "id": { "type": "integer" }, "name": { "type": "string" }, "zones": { "type": "array" }, "takt": { "type": "number" }, "start": { "type": "string" }, "wagons": { "type": "array" }, "preview": { "type": "boolean" } }), &["zones", "wagons"]) },
    ]);
    // The 4D link with Datum Layout (0.14.17).
    let four_d = json!([
        { "name": "list_model_objects", "description": "Read only: the 4D link's plant model (a Datum Layout .dlayout file: equipment, lines and their valves and fittings, steel, racks, decks, stairs) and its objects, each with uid, tag, type, kind, area, line and the tasks it is linked to (task uid, name, role build/temporary/remove) and how (uid, tag when its uid changed, rule); the kinds and areas; the rules with the objects each links; the totals. Filter by kind (or type), area, linked (yes/no) and text in the tag or line; limit (default 200).", "inputSchema": obj(json!({ "kind": { "type": "string" }, "area": { "type": "string" }, "linked": { "type": "string" }, "text": { "type": "string" }, "limit": { "type": "integer" } }), &[]) },
        { "name": "link_4d_check", "description": "Read only: the 4D checks (objects linked to no task, tasks that should have objects and have none, links to objects that have gone, objects in two tasks at once with different roles, rules that match nothing), each with its tasks and objects; and with date (YYYY-MM-DD, default the status date) the objects' states that day (not_started, in_progress, complete, temporary, removed) by area and kind, planned (baseline, with planned true) or now, and the tasks in progress.", "inputSchema": obj(json!({ "date": { "type": "string" }, "planned": { "type": "boolean" } }), &[]) },
        { "name": "add_4d_rule", "description": "4D link: add a rule (one undo step) linking the model's objects to a task: kind (or type: equipment, line, component, member, rack, deck, stair; kinds such as pump, tank, gate, check, tee), area (or unit), tag and line (the line number, for a line and the components on it) as patterns (* and ? wildcards, commas between alternatives, no case; empty matches all), task (uid), role (build, temporary or remove), at (its place in the list, 0 first; default last: the first rule that matches an object links it). Returns how many objects it links. Ask the user first.", "inputSchema": obj(json!({ "kind": { "type": "string" }, "area": { "type": "string" }, "tag": { "type": "string" }, "line": { "type": "string" }, "task": { "type": "integer" }, "role": { "type": "string" }, "at": { "type": "integer" } }), &["task"]) },
    ]);
    let mut all: Vec<Value> = [base, more, third, fourth, fifth, lob, four_d, hours, budget, issues, views, window, setup, sheets, many, print].into_iter().flat_map(|v| match v { Value::Array(v) => v, _ => vec![] }).collect();
    // How Claude may treat each tool: reading only, or changing something it cannot easily get back.
    for t in &mut all {
        let n = t["name"].as_str().unwrap_or("").to_string();
        t["annotations"] = json!({ "readOnlyHint": !changes(&n) && !matches!(n.as_str(), "save_plan" | "export_plan" | "export_register" | "new_plan" | "open_plan" | "save_plan_as" | "close_plan" | "save_view_pdf") && !MANY_PLANS_CHANGE.contains(&n.as_str()),
            "destructiveHint": n.starts_with("delete_") || n == "remove_duplicates" || matches!(n.as_str(), "set_baseline" | "clear_baseline" | "save_plan" | "save_plan_as" | "close_plan" | "apply_operation" | "merge_scenario" | "remove_subplan"), "openWorldHint": false });
    }
    Value::Array(all)
}

/// The tools the window runs itself (its tabs, files and what it shows); `call` does not know them.
pub const WINDOW_TOOLS: [&str; 26] = ["list_view_library", "use_library_item", "show_report", "save_view_pdf", "list_plans", "switch_plan", "save_plan", "export_plan", "export_register", "get_view", "show_view", "use_table", "filter_view", "group_view", "sort_view",
    "outline_view", "select_task", "zoom_view", "gantt_options", "task_path_view", "show_panes", "list_templates", "new_plan", "open_plan", "save_plan_as", "close_plan"];

/// Many plans: the window runs these (they read and write other plan files), and those that change something.
pub const MANY_PLANS: [&str; 20] = ["list_plan_links", "list_link_targets", "link_to_plan", "update_links", "list_subplans", "new_subplan", "add_subplan", "remove_subplan", "open_subplans",
    "apply_setup_to_subplans", "list_scenarios", "new_scenario", "compare_scenario", "merge_scenario", "compare_plans", "portfolio", "resource_pool", "set_pool_plan", "take_from_pool", "import_plan"];
pub const MANY_PLANS_CHANGE: [&str; 12] = ["link_to_plan", "update_links", "new_subplan", "add_subplan", "remove_subplan", "open_subplans", "apply_setup_to_subplans", "new_scenario", "merge_scenario",
    "set_pool_plan", "take_from_pool", "import_plan"];

/// Paper sizes the window prints on.
pub const PAPERS: [&str; 8] = ["A4", "A3", "A5", "A2", "A1", "Letter", "Legal", "Tabloid"];
/// The Report Builder's sections: kind and default title (as `ui/src/tools.tsx` KINDS).
pub const REPORT_KINDS: [(&str, &str); 14] = [("kpis", "Key figures"), ("scurve", "S-curve"), ("periodbars", "Progress per period"), ("phases", "Progress by phase"), ("costev", "Cost and earned value"),
    ("manpower", "Manpower histogram"), ("table", "Task table"), ("completed", "Completed this period"), ("lookahead", "Look-ahead"), ("milestones", "Milestones"),
    ("behind", "Behind baseline"), ("notes", "Period notes"), ("text", "Text"), ("break", "Page break")];

/// What the assistant is told when it connects.
pub const INSTRUCTIONS: &str = "You are connected to the Datum Plan window the user has open: a project schedule (CPM) with tasks, links, resources, baselines, progress and sheets. \
Read before you change: plan_summary, get_tasks (uids identify tasks), get_task. Change only with the tools; each change is one Undo step the user sees at once. \
Dates are YYYY-MM-DD. Durations like 5d, 3w, 4h. Ask before deleting tasks, setting a baseline or saving; never save unless asked. \
Work on Datum Plan only through these tools: do not control its window through the screen, and do not start or install another copy of Datum Plan (a second copy takes over the link). \
With several plans open, list_plans and switch_plan choose the plan; links between plans, subplans, scenarios, compare, the portfolio and the resource pool have their own tools. \
If a tool says the link is off, ask the user to turn the AI Link off and on in Datum Plan (Home › AI Link), then try again.";

/// Ready-made requests the assistant can offer (MCP prompts): name, description, arguments.
pub fn prompts() -> Value {
    let arg = |n: &str, d: &str, req: bool| json!({ "name": n, "description": d, "required": req });
    json!([
        { "name": "plan_project", "description": "Build a plan from a goal: phases, tasks, durations, links and resources.", "arguments": [arg("goal", "What the project must deliver", true), arg("start", "Start date (YYYY-MM-DD)", false), arg("team", "People or crews available, e.g. 'Ana (design), 2 welders'", false)] },
        { "name": "status_report", "description": "A short status report of the plan shown: progress, finish against baseline, late and critical work, risks.", "arguments": [arg("period", "week or month", false)] },
        { "name": "schedule_review", "description": "Review the schedule's quality and propose fixes (missing logic, constraints, float, lags), without changing it.", "arguments": [] },
        { "name": "draft_narrative", "description": "Draft a report pack's narrative box (executive summary, progress commentary…) for this period, from the plan's figures; the user reviews it.", "arguments": [arg("pack", "The report pack's name", true), arg("box", "The box's title or key (default: the pack's only box)", false)] },
    ])
}

/// The text of a prompt with its arguments filled in.
pub fn prompt(name: &str, a: &Value) -> Result<String, String> {
    let g = |k: &str| a[k].as_str().map(str::trim).filter(|x| !x.is_empty());
    Ok(match name {
        "plan_project" => format!("Build a plan in Datum Plan for: {}.{}{} Read plan_summary first. Add phases as summary tasks and their tasks with realistic durations (add_tasks, indent_tasks), link them (link_tasks), add milestones, add and assign resources (add_resources, assign_resource). Then run check_schedule, fix what fails, and tell me the finish date and the critical path.",
            g("goal").ok_or("goal is needed.")?, g("start").map(|s| format!(" Start on {s}.")).unwrap_or_default(), g("team").map(|s| format!(" Team: {s}.")).unwrap_or_default()),
        "status_report" => format!("Write a short status report of the plan open in Datum Plan for this {}: use plan_summary, period_report, earned_value, get_tasks (late, critical) and list_risks. Progress against plan, the finish against the baseline, what slipped and why, what comes next, and the top risks. Change nothing.", g("period").unwrap_or("month")),
        "schedule_review" => "Review the schedule open in Datum Plan: run check_schedule and get_tasks, then list each problem (missing logic, hard constraints, high or negative float, long lags, out-of-sequence progress) with the tasks involved and the fix you propose. Change nothing until I agree.".into(),
        "draft_narrative" => format!("Draft the narrative box {} of the report pack “{}” in Datum Plan for the current period: read narrative_context with that pack and box, write the text from its facts only (plain paragraphs, \"- \" bullets, 80 to 200 words), and save it with draft_narrative. Do not export anything.",
            g("box").map(|b| format!("“{b}”")).unwrap_or_default(), g("pack").ok_or("pack is needed.")?),
        x => return Err(format!("No prompt called {x}.")),
    })
}

/// Turns day numbers (days since 1970-01-01) under the given keys into dates, anywhere in `v`.
fn dates(v: &mut Value, keys: &[&str]) {
    match v {
        Value::Object(m) => for (k, x) in m.iter_mut() {
            if keys.contains(&k.as_str()) {
                if let Some(d) = x.as_i64() { *x = json!(crate::delay::date(d)); continue }
                if let Some(a) = x.as_array_mut() { for y in a.iter_mut() { if let Some(d) = y.as_i64() { *y = json!(crate::delay::date(d)) } } continue }
            }
            dates(x, keys)
        },
        Value::Array(a) => for x in a { dates(x, keys) },
        _ => {}
    }
}
/// `old` with the given fields set (by their names in the plan file); unknown fields are refused.
fn patch<T: serde::Serialize + serde::de::DeserializeOwned>(old: &T, f: &Value, fixed: &[&str]) -> Result<T, String> {
    let mut v = serde_json::to_value(old).map_err(|e| e.to_string())?;
    for (k, x) in f.as_object().into_iter().flatten() {
        if fixed.contains(&k.as_str()) || v.get(k).is_none() { return Err(format!("{k} cannot be set here.")) }
        v[k] = x.clone();
    }
    serde_json::from_value(v).map_err(|e| format!("A value has the wrong kind ({e}). Dates are YYYY-MM-DD."))
}
/// The cells of a range like A1:C3 (or one cell), at most 10,000.
fn cells_of(r: &str) -> Result<Vec<String>, String> {
    let one = |x: &str| -> Option<(u32, u32)> {
        let x = x.trim().trim_matches('$').replace('$', "").to_uppercase();
        let cut = x.find(|c: char| c.is_ascii_digit())?;
        let col = x[..cut].chars().try_fold(0u32, |n, c| c.is_ascii_uppercase().then(|| n * 26 + (c as u32 - 64)))?;
        Some((col.checked_sub(1)?, x[cut..].parse::<u32>().ok()?.checked_sub(1)?))
    };
    let bad = || format!("\"{r}\" is not a range like A1:C3.");
    let (a, b) = r.split_once(':').unwrap_or((r, r));
    let ((c0, r0), (c1, r1)) = (one(a).ok_or_else(bad)?, one(b).ok_or_else(bad)?);
    let (c0, c1, r0, r1) = (c0.min(c1), c0.max(c1), r0.min(r1), r0.max(r1));
    if (c1 - c0 + 1) as u64 * (r1 - r0 + 1) as u64 > 10_000 { return Err("Format at most 10,000 cells at a time.".into()) }
    Ok((r0..=r1).flat_map(|r| (c0..=c1).map(move |c| format!("{}{}", sheet::col_name(c), r + 1))).collect())
}
/// A cell style ("b;c:#C0392B;z:12") with the given changes.
fn restyle(old: &str, st: &Value) -> Result<String, String> {
    let mut m: Vec<(String, String)> = old.split(';').filter(|t| !t.is_empty()).map(|t| { let (k, v) = t.split_once(':').unwrap_or((t, "")); (k.to_string(), v.to_string()) }).collect();
    for (k, v) in st.as_object().ok_or("style is needed, like {\"bold\":true,\"fill\":\"#FFF2CC\"}.")? {
        let flag = |c: &str| (c.to_string(), String::new());
        let on = v.as_bool().unwrap_or(!txt(v).trim().is_empty() && txt(v) != "false");
        let val = txt(v).trim().to_string();
        let (key, set) = match k.as_str() {
            "bold" => ("b", on.then(|| flag("b"))), "italic" => ("i", on.then(|| flag("i"))), "underline" => ("u", on.then(|| flag("u"))), "strike" => ("s", on.then(|| flag("s"))), "wrap" => ("w", on.then(|| flag("w"))),
            "color" | "fill" => {
                if !val.is_empty() && !(val.len() == 7 && val.starts_with('#') && val[1..].chars().all(|c| c.is_ascii_hexdigit())) { return Err(format!("{k} is a colour like #C0392B.")) }
                (if k == "color" { "c" } else { "f" }, (!val.is_empty()).then(|| (if k == "color" { "c" } else { "f" }.to_string(), val.clone())))
            }
            "size" => ("z", match v.as_f64() { Some(z) if (6.0..=72.0).contains(&z) => Some(("z".into(), z.to_string())), None if val.is_empty() => None, _ => return Err("size is from 6 to 72.".into()) }),
            "font" => ("n", (!val.is_empty()).then(|| ("n".into(), val.replace([';', ':'], "")))),
            "align" => ("a", match val.as_str() { "" => None, "left" | "l" => Some(("a".into(), "l".into())), "center" | "c" => Some(("a".into(), "c".into())), "right" | "r" => Some(("a".into(), "r".into())), _ => return Err("align is left, center or right.".into()) }),
            "border" => ("", { for b in ["bt", "bb", "bl", "br"] { m.retain(|x| x.0 != b); if !val.is_empty() { m.push((b.into(), val.replace([';', ':'], ""))) } } None }),
            x => return Err(format!("No style {x}: bold, italic, underline, strike, wrap, color, fill, size, font, align, border.")),
        };
        if key.is_empty() { continue }
        m.retain(|x| x.0 != key);
        if let Some(x) = set { m.push(x) }
    }
    Ok(m.iter().map(|(k, v)| if v.is_empty() { k.clone() } else { format!("{k}:{v}") }).collect::<Vec<_>>().join(";"))
}
fn sheet_k(p: &Project, a: &Value) -> Result<usize, String> {
    let n = s(a, "name").ok_or("name is needed (the sheet; see get_sheet).")?;
    p.sheets.iter().position(|x| x.name.eq_ignore_ascii_case(n.trim())).ok_or_else(|| format!("No sheet called {n}."))
}
/// The task sheet's columns (the Entry table): the plan's own, or the window's first layout.
fn entry_columns(p: &Project) -> Vec<(String, i32)> {
    if !p.columns.is_empty() { return p.columns.clone() }
    [("mode", 34), ("name", 260), ("dur", 74), ("start", 92), ("finish", 92), ("preds", 90), ("res", 140)].iter().map(|(k, w)| (k.to_string(), *w)).collect()
}
/// A column's index (0-based) from its letter, or a row's (0-based) from its number.
fn col_at(x: &str) -> Option<u32> { gridcraft_core::CellRef::parse(&format!("{}1", x.trim().to_uppercase())).map(|r| r.col) }
fn row_at(x: &Value) -> Option<u32> { x.as_u64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok())).filter(|r| *r >= 1).map(|r| r as u32 - 1) }
/// A colour like #C0392B, or nothing.
fn colour(v: &Value, k: &str) -> Result<Option<String>, String> {
    let Some(t) = v.get(k).filter(|x| !x.is_null()).map(txt) else { return Ok(None) };
    let t = t.trim().to_string();
    if t.is_empty() || (t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit())) { Ok(Some(t)) } else { Err(format!("{k} is a colour like #C0392B.")) }
}
/// A JSON list of `T` from the given objects (unknown keys refused), dates read as YYYY-MM-DD.
fn list_of<T: serde::Serialize + serde::de::DeserializeOwned + Default>(v: &Value, what: &str) -> Result<Vec<T>, String> {
    v.as_array().ok_or_else(|| format!("{what} is a list."))?.iter().map(|x| patch(&T::default(), x, &[])).collect()
}
/// A date from an instant (minutes; a finish is the end of its last minute).
fn inst(t: i64) -> String { crate::cal::date_of((t - 1).max(0)).to_string() }

/// Critical chain as the assistant sees it.
pub fn ccpm_info(p: &Project) -> Value {
    let Some(c) = p.ccpm.as_ref().filter(|c| c.on) else { return json!({ "on": false }) };
    let name = |u: &u32| p.idx(*u).map(|i| p.tasks[i].name.clone()).unwrap_or_default();
    let sc = crate::sched::schedule(p).ok();
    let when = |i: usize| sc.as_ref().map(|s| (crate::cal::date_of(s.es[i]).to_string(), inst(s.ef[i])));
    let bufs: Vec<Value> = p.tasks.iter().enumerate().filter_map(|(i, t)| t.buffer.as_ref().map(|b| (i, t, b))).map(|(i, t, b)| {
        let used = if b.size > 0 { b.used as f64 / b.size as f64 } else { 0.0 };
        let last = b.history.last();
        json!({ "uid": t.uid, "name": t.name, "kind": b.kind.label(), "start": when(i).map(|x| x.0), "finish": when(i).map(|x| x.1), "size_days": b.size as f64 / p.day_min as f64, "used_days": b.used as f64 / p.day_min as f64, "used_share": used,
            "zone": last.map(|x| crate::ccpm::zone(x.complete, x.used)), "protects": b.chain.iter().map(name).collect::<Vec<_>>(), "feeds": if b.feeds > 0 { Some(name(&b.feeds)) } else { None },
            "readings": b.history.iter().map(|x| json!({ "date": x.date.to_string(), "chain_complete": x.complete, "buffer_used": x.used })).collect::<Vec<_>>() })
    }).collect();
    json!({ "on": true, "share": c.share, "method": format!("{:?}", c.method), "feeding": c.feeding, "pct": c.pct, "min_days": c.min_days, "conf": c.conf, "milestones": c.milestones, "late": c.late, "resource": c.resource, "res_days": c.res_days,
        "chain": c.chain.iter().map(|u| json!({ "uid": u, "name": name(u) })).collect::<Vec<_>>(),
        "others": c.others.iter().map(|ch| ch.iter().map(|u| json!({ "uid": u, "name": name(u) })).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "warnings": c.warnings, "focused_finish": c.focused_finish.map(|d| d.to_string()), "committed_finish": c.committed.map(|d| d.to_string()), "buffers": bufs })
}

/// list_view_library: the library (own items and `shared`) against the plan, filtered by kind and search.
pub fn view_library(p: &Project, lib: &crate::viewlib::Library, shared: &[crate::viewlib::Item], a: &Value) -> Value {
    let v = crate::viewlib::view(p, lib, shared);
    let (kind, find) = (s(a, "kind"), s(a, "search").map(str::to_lowercase));
    let rows: Vec<Value> = v.mine.iter().chain(&v.shared).filter(|r| kind.is_none_or(|k| r.item.kind == k) && find.as_ref().is_none_or(|f| r.item.name.to_lowercase().contains(f))).map(|r| json!({
        "id": r.item.id, "kind": r.item.kind, "name": r.item.name, "about": r.item.about, "holds": crate::viewlib::summary(&r.item.kind, &r.item.body), "shared": r.item.shared, "new_plans": r.default,
        "status": r.status, "in_plan_as": r.in_plan, "changed_on": r.side, "names_fields": r.item.needs, "plan_lacks": r.lacks, "uses": r.item.uses })).collect();
    json!({ "items": rows, "plan_views": v.plan })
}

/// use_library_item: copies items `ids` (with what their layouts use) into the plan as one operation.
pub fn use_library(doc: &mut Doc, fmt: &str, lib: &crate::viewlib::Library, shared: &[crate::viewlib::Item], a: &Value) -> Result<Value, String> {
    use crate::viewlib::{pick, preview, Clash};
    let ids: Vec<String> = a["ids"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    if ids.is_empty() { return Err("ids is needed: item ids from list_view_library.".into()) }
    let all: Vec<_> = lib.items.iter().chain(shared).cloned().collect();
    if let Some(x) = ids.iter().find(|i| !all.iter().any(|t| &t.id == *i)) { return Err(format!("{x} is not in the views library (see list_view_library).")) }
    let on: Clash = serde_json::from_value(a["on_clash"].clone()).unwrap_or_default();
    let (items, with) = pick(&all, &ids);
    let pv = preview(&doc.p, &items, &with)?;
    if on == Clash::Ask && !pv.clashes.is_empty() {
        return Err(format!("The plan already has {}: ask the user whether to replace, keep both or skip, and give on_clash.", pv.clashes.iter().map(|c| format!("the {} {}", crate::viewlib::kind_name(&c.kind).to_lowercase(), c.name)).collect::<Vec<_>>().join(", ")))
    }
    let mut q = doc.p.clone();
    let done = crate::viewlib::use_items(&mut q, &items, &with, on)?;
    doc.apply(Op::LibraryUse { items, with, on_clash: on }, fmt)?;
    Ok(json!(done))
}

/// Does a tool change the plan?
pub fn changes(name: &str) -> bool {
    matches!(name, "add_tasks" | "set_task_fields" | "link_tasks" | "unlink_tasks" | "delete_tasks" | "update_progress" | "set_status_date" | "set_baseline" | "set_sheet_cells" | "apply_operation"
        | "add_resources" | "set_resource_fields" | "delete_resources" | "assign_resource" | "unassign_resource" | "add_calendar" | "set_calendar" | "delete_calendar"
        | "define_code" | "set_task_codes" | "define_custom_field" | "delete_custom_field" | "set_constraint" | "set_deadline" | "indent_tasks" | "outdent_tasks" | "move_tasks" | "set_task_notes" | "set_columns"
        | "set_risk" | "delete_risk" | "set_delay_event" | "delete_delay_event" | "add_fragnet" | "take_snapshot" | "set_health_settings" | "level_resources" | "clear_levelling" | "apply_resource_option" | "generate_takt" | "add_4d_rule" | "critical_chain" | "update_buffer_status"
        | "update_project" | "mark_on_track" | "update_progress_from_file" | "split_task" | "save_interim" | "set_constraint_log_item"
        | "set_project_settings" | "set_schedule_options" | "set_reporting_periods" | "set_baseline_lock" | "rename_column" | "set_percent_decimals" | "set_modules" | "set_bar_colours"
        | "set_conditional_formatting" | "set_period_notes" | "set_task_expenses" | "set_task_documents" | "set_task_notebook" | "set_resource_rates" | "set_resource_availability"
        | "set_resource_leave" | "define_credit_rule" | "find_replace"
        | "insert_rows_columns" | "delete_rows_columns" | "shift_cells" | "move_sheet" | "merge_cells" | "freeze_panes" | "set_sheet_conditional_formatting" | "set_cell_notes"
        | "hide_rows_columns" | "set_sheet_tab" | "set_row_heights" | "sort_range" | "remove_duplicates" | "place_picture"
        | "set_page_setup" | "set_report" | "delete_report" | "set_chart" | "delete_chart" | "draft_narrative"
        | "set_contract" | "set_contract_date" | "set_payment" | "set_vendor_document" | "log_submission" | "set_order" | "log_expediting" | "clear_baseline"
        | "move_card" | "set_board" | "move_work" | "book_hours" | "add_budget_change" | "add_issue" | "add_issue_note" | "use_library_item" | "assign_role" | "set_variation" | "set_notice" | "set_guarantee" | "set_invoice" | "set_obligation" | "log_submissions" | "log_returns" | "record_milestone" | "set_register_settings"
        | "add_sheet" | "rename_sheet" | "delete_sheet" | "format_sheet_cells" | "set_number_format" | "define_name" | "format_tasks" | "add_dashboard" | "delete_dashboard"
        | "set_project_info" | "add_recurring_task" | "apply_credit_rule" | "set_task_steps" | "mark_step_done" | "undo" | "redo")
}

fn s<'a>(a: &'a Value, k: &str) -> Option<&'a str> { a[k].as_str().filter(|x| !x.trim().is_empty()) }
/// A register row named by its id or by its number.
enum Pick { Id(u32), Text(String) }
fn pick(v: &Value, find: impl Fn(&Pick) -> Option<u32>) -> Result<Vec<u32>, String> {
    let list = v.as_array().filter(|l| !l.is_empty()).ok_or("Give a list of ids or numbers.")?;
    list.iter().map(|x| {
        let k = match x { Value::Number(n) => Pick::Id(n.as_u64().unwrap_or(0) as u32), _ => Pick::Text(txt(x).trim().to_string()) };
        find(&k).ok_or_else(|| format!("{} is not in the register.", txt(x)))
    }).collect()
}
fn txt(v: &Value) -> String { v.as_str().map(String::from).unwrap_or_else(|| v.to_string()) }
fn uid_list(a: &Value, k: &str) -> Result<Vec<u32>, String> {
    let v: Vec<u32> = match &a[k] { Value::Array(v) => v.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect(), x => x.as_u64().map(|x| vec![x as u32]).unwrap_or_default() };
    if v.is_empty() { Err(format!("{k} is needed (a list of uids).")) } else { Ok(v) }
}
const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
/// Working hours as text: "08:00-12:00, 13:00-17:00".
fn hours_text(h: &Hours) -> String { h.iter().map(|(a, b)| format!("{:02}:{:02}-{:02}:{:02}", a / 60, a % 60, b / 60, b % 60)).collect::<Vec<_>>().join(", ") }
fn hours(t: &str) -> Result<Hours, String> {
    let m = |x: &str| -> Option<u16> { let (h, mm) = x.trim().split_once(':').unwrap_or((x.trim(), "0")); Some(h.trim().parse::<u16>().ok()? * 60 + mm.trim().parse::<u16>().ok()?).filter(|v| *v <= 1440) };
    t.split([',', ';']).map(str::trim).filter(|x| !x.is_empty() && !x.eq_ignore_ascii_case("off")).map(|x| {
        x.split_once('-').and_then(|(a, b)| Some((m(a)?, m(b)?))).filter(|(a, b)| a < b).ok_or_else(|| format!("\"{x}\" is not a time range like 08:00-17:00."))
    }).collect()
}
fn week_json(c: &Calendar) -> Value { Value::Object(DAYS.iter().zip(&c.week).map(|(d, h)| (d.to_string(), json!(hours_text(h)))).collect()) }
fn set_week(c: &mut Calendar, w: &Value) -> Result<(), String> {
    for (k, v) in w.as_object().into_iter().flatten() {
        let d = DAYS.iter().position(|d| k.to_lowercase().starts_with(d)).ok_or_else(|| format!("\"{k}\" is not a weekday (mon … sun)."))?;
        c.week[d] = hours(&txt(v))?;
    }
    Ok(())
}
fn res_named(p: &Project, a: &Value) -> Result<usize, String> {
    let n = s(a, "resource").ok_or("resource is needed (a name from list_resources).")?;
    p.resources.iter().position(|r| r.name.eq_ignore_ascii_case(n.trim())).ok_or_else(|| format!("No resource called {n}; add it with add_resources."))
}
fn units_text(p: &Project, x: &Assign) -> String {
    let Some(r) = p.res_idx(x.res).map(|k| &p.resources[k]) else { return String::new() };
    if r.kind == ResKind::Work { format!("{}%", (x.units * 1000.0).round() / 10.0) } else { format!("{} {}", (x.units * 1000.0).round() / 1000.0, r.label).trim().into() }
}
/// Resource fields: the calendar goes through its own operation.
fn res_ops(p: &Project, uid: u32, f: &serde_json::Map<String, Value>) -> Result<Vec<Op>, String> {
    f.iter().map(|(k, v)| {
        let v = txt(v);
        if matches!(k.as_str(), "cal" | "calendar") {
            if !v.is_empty() && !p.calendars.iter().any(|c| c.name == v) { return Err(format!("There is no calendar called \"{v}\".")) }
            return Ok(Op::ResJson { uid, field: "cal".into(), value: json!(v) })
        }
        Ok(Op::ResSet { uid, field: k.clone(), value: v })
    }).collect()
}
/// A custom field key: text1–30, number1–20 … (r in front for resources).
fn custom_key(k: &str) -> bool {
    let k = k.strip_prefix('r').unwrap_or(k); // no task prefix starts with r
    let n = k.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let max = match &k[..k.len() - n.len()] { "text" => 30, "number" | "flag" => 20, "date" | "cost" | "duration" | "start" | "finish" | "outline" => 10, _ => 0 };
    n.parse::<u32>().is_ok_and(|n| (1..=max).contains(&n))
}
fn u(a: &Value, k: &str) -> Result<u32, String> { a[k].as_u64().map(|x| x as u32).ok_or_else(|| format!("{k} is needed (a task uid from get_tasks).")) }

/// Plan facts.
pub fn summary(c: &Calc) -> Value {
    let p = c.p;
    let sm = c.summary();
    let crit = (0..p.tasks.len()).filter(|&i| !c.s.summary[i] && !c.s.off[i] && c.s.critical(p, i)).count();
    json!({ "name": sm.name, "start": sm.start, "finish": sm.finish, "duration": sm.dur, "status_date": p.status.map(|d| d.to_string()), "measured_at": sm.measured_at,
        "complete_pct": (sm.pct * 100.0).round() / 100.0, "planned_pct": (sheet::planned_pct(c) * 100.0).round() / 100.0,
        "baseline_finish": sm.bl_finish, "finish_variance": sm.var_finish, "spi": sm.spi, "cpi": sm.cpi, "tasks": sm.tasks, "done": sm.done, "late": sm.late, "critical": crit,
        "work": sm.work, "cost": sm.cost, "baseline_locked": !p.baseline_unlocked, "error": sm.error })
}

const DEFAULT_FIELDS: [&str; 7] = ["dur", "start", "finish", "pct", "tf", "preds", "res"];

fn task_row(c: &Calc, i: usize, keys: &[String]) -> Value {
    let t = &c.p.tasks[i];
    let mut m = serde_json::Map::new();
    m.insert("uid".into(), json!(t.uid));
    m.insert("id".into(), json!(i + 1));
    m.insert("wbs".into(), json!(c.text(i, "wbs")));
    m.insert("name".into(), json!(t.name));
    m.insert("level".into(), json!(t.level));
    if c.s.summary[i] { m.insert("summary".into(), json!(true)); }
    if c.s.critical(c.p, i) && !c.s.summary[i] { m.insert("critical".into(), json!(true)); }
    for k in keys { m.insert(k.clone(), json!(c.text(i, k))); }
    Value::Object(m)
}

/// The fields asked for (or the default ones), checked.
fn field_keys(c: &Calc, a: &Value) -> Result<Vec<String>, String> {
    if let Some(e) = &c.error { return Err(e.clone()) }
    let keys: Vec<String> = a["fields"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).filter(|v: &Vec<String>| !v.is_empty()).unwrap_or_else(|| DEFAULT_FIELDS.iter().map(|k| k.to_string()).collect());
    if let Some(bad) = keys.iter().find(|k| c.key_of(k).is_none() && !task_fields().iter().any(|f| &f.key == *k)) { return Err(format!("No field \"{bad}\"; see list_fields.")) }
    Ok(keys)
}

/// One page of task rows.
fn page(c: &Calc, all: Vec<usize>, keys: &[String], a: &Value) -> Value {
    let off = a["offset"].as_u64().unwrap_or(0) as usize;
    let lim = a["limit"].as_u64().unwrap_or(200).clamp(1, 500) as usize;
    let rows: Vec<Value> = all.iter().skip(off).take(lim).map(|&i| task_row(c, i, keys)).collect();
    json!({ "total": all.len(), "offset": off, "tasks": rows, "more": all.len() > off + rows.len() })
}

/// Runs one tool on `doc`. `fmt` is the user's date format (typed dates are read in it or as YYYY-MM-DD).
pub fn call(doc: &mut Doc, fmt: &str, today: NaiveDate, name: &str, a: &Value) -> Result<Value, String> {
    // A protected date changes only by a direct edit in the window, confirmed there.
    let apply = |doc: &mut Doc, op: Op| -> Result<(), String> {
        if crate::protect::confirms(&op) { return Err(crate::protect::REFUSED.into()) }
        // A budget change is approved or rejected by the user in the window.
        let decides = |o: &Op| matches!(o, Op::BudgetStatus { status, .. } if ["approved", "rejected"].contains(&status.trim().to_lowercase().as_str()));
        if decides(&op) || matches!(&op, Op::Batch(v) if v.iter().any(decides)) { return Err("Approving or rejecting a budget change is for the user, in the window (Report › Budget › Changes).".into()) } // i18n
        // Closing an issue is a person's decision.
        let closes = |o: &Op| matches!(o, Op::IssueStatus { status, .. } if status.trim().eq_ignore_ascii_case("closed"));
        if closes(&op) || matches!(&op, Op::Batch(v) if v.iter().any(closes)) { return Err("Closing an issue is for the user, in the window (Issues).".into()) } // i18n
        doc.apply(op, fmt)
    };
    match name {
        "plan_summary" => Ok(summary(&Calc::new(&doc.p, fmt, today))),
        "list_fields" => Ok(json!(task_fields().iter().map(|f| json!({ "key": f.key, "name": f.name, "group": f.group, "editable": f.edit })).collect::<Vec<_>>())),
        "list_operations" => Ok(json!(ops::catalog())),
        "get_tasks" => {
            let c = Calc::new(&doc.p, fmt, today);
            let keys = field_keys(&c, a)?;
            let uids: Vec<u64> = a["uids"].as_array().map(|v| v.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
            let search = s(a, "search").map(str::to_lowercase);
            let filter = s(a, "filter").unwrap_or("all");
            let p = c.p;
            let keep = |i: usize| -> bool {
                if !uids.is_empty() { return uids.contains(&(p.tasks[i].uid as u64)) }
                if search.as_ref().is_some_and(|q| !p.tasks[i].name.to_lowercase().contains(q.as_str())) { return false }
                let (sm, pct) = (c.s.summary[i], c.pct[i]);
                match filter {
                    "critical" => !sm && c.s.critical(p, i),
                    "late" => !sm && c.val(i, "late").truth(),
                    "milestones" => !sm && p.tasks[i].dur == 0,
                    "in_progress" => !sm && pct > 0 && pct < 100,
                    "not_started" => !sm && pct == 0,
                    "complete" => !sm && pct == 100,
                    "summaries" => sm,
                    _ => true,
                }
            };
            Ok(page(&c, (0..p.tasks.len()).filter(|&i| keep(i)).collect(), &keys, a))
        }
        "get_task" => {
            let c = Calc::new(&doc.p, fmt, today);
            let uid = u(a, "uid")?;
            let i = doc.p.idx(uid).ok_or("No task with that uid.")?;
            let keys: Vec<String> = ["dur", "start", "finish", "b0start", "b0finish", "pct", "plannedpct", "astart", "afinish", "tf", "ff", "preds", "succs", "res", "work", "cost", "constraint", "cdate", "deadline", "cal", "notes"]
                .iter().filter(|k| task_fields().iter().any(|f| f.key == **k)).map(|k| k.to_string()).collect();
            Ok(task_row(&c, i, &keys))
        }
        "check_schedule" => {
            let c = Calc::new(&doc.p, fmt, today);
            let checks = check::run(&c, &doc.p.health.limits);
            let sc = check::score(&checks, &doc.p.health);
            let name = |uid: &u32| doc.p.idx(*uid).map(|i| json!({ "uid": uid, "id": i + 1, "name": doc.p.tasks[i].name }));
            Ok(json!({ "score": (!sc.grade.is_empty()).then_some(sc.score), "grade": sc.grade, "assessed": sc.assessed, "checks": checks.iter().map(|k| json!({ "check": k.name, "about": k.about, "pass": k.pass, "count": k.count, "of": k.total, "value": k.value, "limit": k.limit,
                "tasks": k.uids.iter().take(25).filter_map(name).collect::<Vec<_>>() })).collect::<Vec<_>>() }))
        }
        "progress_curve" => {
            let c = Calc::new(&doc.p, fmt, today);
            let unit = s(a, "unit").unwrap_or("month");
            let sc = report::scurve(&c, if unit == "week" { "week" } else { "month" }, s(a, "weight").unwrap_or(&doc.p.periods.weight), None);
            let d = |x: i64| crate::cal::date_of(x * crate::cal::DAY).to_string();
            Ok(json!({ "weighted_by": sc.weight, "status_date": d(sc.status_day), "points": (0..sc.days.len()).map(|i| json!({ "date": d(sc.days[i]), "planned": (sc.planned[i] * 10.0).round() / 10.0, "actual": sc.actual[i].map(|x| (x * 10.0).round() / 10.0), "forecast": (sc.forecast[i] * 10.0).round() / 10.0 })).collect::<Vec<_>>() }))
        }
        "schedule_risk" => {
            let r = risk::simulate(&doc.p, &risk::SimOpts { iterations: a["runs"].as_u64().unwrap_or(1000).clamp(100, 10_000) as u32, ..Default::default() })?;
            let d = |t: i64| crate::cal::date_of((t - 1).max(0)).to_string();
            Ok(json!({ "runs": r.runs, "planned_finish": d(r.planned), "chance_of_planned_pct": (r.planned_chance * 100.0).round(), "p50": d(r.p50), "p80": d(r.p80), "p90": d(r.p90),
                "drivers": r.drivers.iter().take(10).map(|x| json!({ "task": x.name, "correlation": (x.value * 100.0).round() / 100.0 })).collect::<Vec<_>>(), "notes": r.notes }))
        }
        "lookahead" => Ok(json!(progress::lookahead(&Calc::new(&doc.p, fmt, today), a["weeks"].as_u64().unwrap_or(3).clamp(1, 12) as u32))),
        "get_sheet" => {
            let Some(n) = s(a, "name") else { return Ok(json!(doc.p.sheets.iter().map(|x| x.name.clone()).collect::<Vec<_>>())) };
            let k = doc.p.sheets.iter().position(|x| x.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("No sheet called {n}."))?;
            let v = sheet::sheet_view(&Calc::new(&doc.p, fmt, today), k).ok_or("That sheet cannot be read.")?;
            Ok(json!({ "name": v.name, "cells": v.cells.iter().take(3000).map(|x| json!({ "cell": x.0, "typed": x.1, "shows": x.2 })).collect::<Vec<_>>() }))
        }
        "add_tasks" => {
            let list = a["tasks"].as_array().filter(|v| !v.is_empty()).ok_or("tasks is needed: a list like [{\"name\":\"FAT\",\"dur\":\"3d\"}].")?;
            if list.len() > 500 { return Err("Add at most 500 tasks at a time.".into()) }
            let at = match a["after_uid"].as_u64() { Some(x) => doc.p.idx(x as u32).ok_or("No task with after_uid.")? + 1, None => doc.p.tasks.len() };
            let rows: Vec<Vec<(String, String)>> = list.iter().map(|t| {
                let o = t.as_object().cloned().unwrap_or_default();
                let mut r: Vec<(String, String)> = vec![("name".into(), o.get("name").and_then(Value::as_str).unwrap_or("New task").into())];
                r.extend(o.iter().filter(|(k, _)| k.as_str() != "name").map(|(k, v)| (k.clone(), txt(v))));
                r
            }).collect();
            let first = doc.p.next_uid;
            apply(doc, Op::InsertRows { at, rows })?;
            Ok(json!({ "added": doc.p.tasks.iter().filter(|t| t.uid >= first).map(|t| json!({ "uid": t.uid, "name": t.name })).collect::<Vec<_>>() }))
        }
        "set_task_fields" => {
            let uid = u(a, "uid")?;
            let f = a["fields"].as_object().filter(|m| !m.is_empty()).ok_or("fields is needed, like {\"dur\":\"5d\"}.")?;
            let ops: Vec<Op> = f.iter().map(|(k, v)| Op::Set { uid, field: k.clone(), value: txt(v) }).collect();
            apply(doc, if ops.len() == 1 { ops.into_iter().next().ok_or("no field")? } else { Op::Batch(ops) })?;
            Ok(json!({ "changed": uid }))
        }
        "link_tasks" => {
            let kind = s(a, "type").unwrap_or("FS");
            let kind = serde_json::from_value(json!(kind)).map_err(|_| "type is FS, SS, FF or SF.".to_string())?;
            apply(doc, Op::LinkSet { pred: u(a, "pred_uid")?, succ: u(a, "succ_uid")?, kind: Some(kind), lag: s(a, "lag").unwrap_or("").into() })?;
            Ok(json!({ "linked": true }))
        }
        "unlink_tasks" => {
            apply(doc, Op::LinkSet { pred: u(a, "pred_uid")?, succ: u(a, "succ_uid")?, kind: None, lag: String::new() })?;
            Ok(json!({ "unlinked": true }))
        }
        "delete_tasks" => {
            let uids: Vec<u32> = a["uids"].as_array().map(|v| v.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect()).unwrap_or_default();
            if uids.is_empty() { return Err("uids is needed.".into()) }
            apply(doc, Op::Delete { uids: uids.clone() })?;
            Ok(json!({ "deleted": uids }))
        }
        "update_progress" => {
            let uid = u(a, "uid")?;
            let mut ops = vec![];
            if let Some(x) = s(a, "actual_start") { ops.push(Op::Set { uid, field: "astart".into(), value: x.into() }) }
            if let Some(x) = a["pct"].as_u64() { ops.push(Op::Set { uid, field: "pct".into(), value: x.min(100).to_string() }) }
            if let Some(x) = s(a, "actual_finish") { ops.push(Op::Set { uid, field: "afinish".into(), value: x.into() }) }
            if ops.is_empty() { return Err("Give pct, actual_start or actual_finish.".into()) }
            apply(doc, Op::Batch(ops))?;
            Ok(json!({ "updated": uid }))
        }
        "set_status_date" => {
            let d = crate::parse::date_in(s(a, "date").ok_or("date is needed (YYYY-MM-DD).")?, fmt)?;
            apply(doc, Op::StatusDate { date: d.to_string() })?;
            Ok(json!({ "status_date": d.to_string() }))
        }
        "set_baseline" => {
            let uids: Vec<u32> = a["uids"].as_array().map(|v| v.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect()).unwrap_or_default();
            let n = a["n"].as_u64().unwrap_or(0).min(10) as u8;
            apply(doc, Op::Baseline { uids, clear: false, n })?;
            Ok(json!({ "baseline": n }))
        }
        "set_sheet_cells" => {
            let n = s(a, "name").ok_or("name is needed (the sheet).")?;
            let k = doc.p.sheets.iter().position(|x| x.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("No sheet called {n}."))?;
            let cells: Vec<(String, String)> = a["cells"].as_object().map(|m| m.iter().map(|(c, v)| (c.to_uppercase(), txt(v))).collect()).unwrap_or_default();
            if cells.is_empty() { return Err("cells is needed, like {\"A1\":\"Vendor\"}.".into()) }
            apply(doc, Op::SheetCells { k, cells, fmt: None })?;
            Ok(json!({ "sheet": doc.p.sheets[k].name }))
        }
        "list_resources" => {
            let c = Calc::new(&doc.p, fmt, today);
            Ok(json!(doc.p.resources.iter().enumerate().map(|(k, r)| json!({ "uid": r.uid, "id": k + 1, "name": r.name, "kind": res_text(&c, k, "kind"), "group": r.group, "max": res_text(&c, k, "max"),
                "rate": res_text(&c, k, "rate"), "calendar": r.cal, "work": res_text(&c, k, "work"), "cost": res_text(&c, k, "cost"), "overallocated": c.l.over.get(k).copied().unwrap_or(false) })).collect::<Vec<_>>()))
        }
        "add_resources" => {
            let list = a["resources"].as_array().filter(|v| !v.is_empty()).ok_or("resources is needed: a list like [{\"name\":\"Welder\",\"max\":\"400%\",\"rate\":\"60\"}].")?;
            let mut next = doc.p.resources.iter().map(|r| r.uid).max().unwrap_or(0);
            let (mut ops, mut added) = (vec![], vec![]);
            for r in list {
                let o = r.as_object().cloned().unwrap_or_default();
                let name = o.get("name").map(txt).filter(|n| !n.trim().is_empty()).ok_or("Each resource needs a name.")?;
                next += 1;
                ops.push(Op::ResInsert { name: name.clone() });
                ops.extend(res_ops(&doc.p, next, &o.into_iter().filter(|(k, _)| k != "name").collect())?);
                added.push(json!({ "uid": next, "name": name.trim() }));
            }
            apply(doc, Op::Batch(ops))?;
            Ok(json!({ "added": added }))
        }
        "set_resource_fields" => {
            let uid = u(a, "resource_uid")?;
            doc.p.res_idx(uid).ok_or("No resource with that uid.")?;
            let f = a["fields"].as_object().filter(|m| !m.is_empty()).ok_or("fields is needed, like {\"rate\":\"85\"}.")?;
            apply(doc, Op::Batch(res_ops(&doc.p, uid, f)?))?;
            Ok(json!({ "changed": uid }))
        }
        "delete_resources" => {
            let uids = uid_list(a, "resource_uids")?;
            apply(doc, Op::ResDelete { uids: uids.clone() })?;
            Ok(json!({ "deleted": uids }))
        }
        "assign_resource" | "unassign_resource" => {
            let tasks = uid_list(a, "uids")?;
            let k = res_named(&doc.p, a)?;
            let (r, add) = (&doc.p.resources[k], name == "assign_resource");
            let units = a.get("units").map(txt).filter(|x| !x.trim().is_empty());
            let mut ops = vec![];
            for uid in tasks {
                let i = doc.p.idx(uid).ok_or_else(|| format!("No task with uid {uid}."))?;
                let rest: Vec<Assign> = doc.p.tasks[i].res.iter().filter(|x| x.res != r.uid).cloned().collect();
                let mut v = parse::fmt_res(&rest, &doc.p);
                if add { v = [v, units.as_ref().map_or(r.name.clone(), |x| format!("{}[{x}]", r.name))].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ") }
                ops.push(Op::Set { uid, field: "res".into(), value: v });
            }
            apply(doc, Op::Batch(ops))?;
            Ok(json!({ "resource": doc.p.resources[k].name, if add { "assigned" } else { "removed" }: true }))
        }
        "get_assignments" => {
            let (c, p) = (Calc::new(&doc.p, fmt, today), &doc.p);
            if let Ok(uid) = u(a, "uid") {
                let i = p.idx(uid).ok_or("No task with that uid.")?;
                return Ok(json!(p.tasks[i].res.iter().filter_map(|x| Some(json!({ "resource": p.resources[p.res_idx(x.res)?].name, "units": units_text(p, x) }))).collect::<Vec<_>>()))
            }
            let r = p.resources[res_named(p, a).map_err(|_| "Give a task uid, or a resource name.".to_string())?].uid;
            Ok(json!((0..p.tasks.len()).filter_map(|i| p.tasks[i].res.iter().find(|x| x.res == r).map(|x| json!({ "uid": p.tasks[i].uid, "id": i + 1, "name": p.tasks[i].name, "units": units_text(p, x), "start": c.text(i, "start"), "finish": c.text(i, "finish"), "work": c.text(i, "work") }))).collect::<Vec<_>>()))
        }
        "list_calendars" => {
            let p = &doc.p;
            Ok(json!(p.calendars.iter().map(|c| json!({ "name": c.name, "project_calendar": c.name == p.calendar, "week": week_json(c), "exceptions": c.exceptions.len(),
                "tasks": p.tasks.iter().filter(|t| t.cal.as_deref() == Some(&c.name)).count(), "resources": p.resources.iter().filter(|r| r.cal.as_deref() == Some(&c.name)).count() })).collect::<Vec<_>>()))
        }
        "get_calendar" => {
            let n = s(a, "name").unwrap_or(&doc.p.calendar);
            let c = doc.p.calendars.iter().find(|c| c.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("No calendar called {n}."))?;
            Ok(json!({ "name": c.name, "project_calendar": c.name == doc.p.calendar, "week": week_json(c),
                "exceptions": c.exceptions.iter().map(|e| json!({ "name": e.name, "from": e.from.to_string(), "to": e.to.to_string(), "hours": if e.hours.is_empty() { "not working".into() } else { hours_text(&e.hours) } })).collect::<Vec<_>>() }))
        }
        "add_calendar" => {
            let n = s(a, "name").ok_or("name is needed.")?.trim();
            if doc.p.calendars.iter().any(|c| c.name.eq_ignore_ascii_case(n)) { return Err(format!("There is already a calendar called {n}; change it with set_calendar.")) }
            let mut cal = match s(a, "copy_from") { Some(f) => doc.p.calendars.iter().find(|c| c.name.eq_ignore_ascii_case(f)).cloned().ok_or_else(|| format!("No calendar called {f}."))?, None => Calendar::standard(n) };
            cal.name = n.into();
            set_week(&mut cal, &a["week"])?;
            apply(doc, Op::CalPut { old: None, cal })?;
            Ok(json!({ "added": n }))
        }
        "set_calendar" => {
            let n = s(a, "name").ok_or("name is needed.")?;
            let mut cal = doc.p.calendars.iter().find(|c| c.name.eq_ignore_ascii_case(n)).cloned().ok_or_else(|| format!("No calendar called {n}."))?;
            let old = cal.name.clone();
            set_week(&mut cal, &a["week"])?;
            let gone: Vec<String> = a["remove_exceptions"].as_array().into_iter().flatten().map(|x| txt(x).to_lowercase()).collect();
            cal.exceptions.retain(|e| !gone.contains(&e.name.to_lowercase()));
            for e in a["add_exceptions"].as_array().into_iter().flatten() {
                let from = parse::date_in(s(e, "from").ok_or("Each exception needs from (YYYY-MM-DD).")?, fmt)?;
                let to = s(e, "to").map(|x| parse::date_in(x, fmt)).transpose()?.unwrap_or(from);
                cal.exceptions.push(Exception { name: s(e, "name").unwrap_or("Holiday").into(), from, to, hours: hours(s(e, "hours").unwrap_or(""))? });
            }
            if let Some(r) = s(a, "rename") { cal.name = r.trim().into() }
            let name = cal.name.clone();
            apply(doc, Op::CalPut { old: Some(old), cal })?;
            Ok(json!({ "calendar": name }))
        }
        "delete_calendar" => {
            let n = s(a, "name").ok_or("name is needed.")?;
            let p = &doc.p;
            let c = p.calendars.iter().find(|c| c.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("No calendar called {n}."))?.name.clone();
            let used = p.tasks.iter().filter(|t| t.cal.as_deref() == Some(&c)).count() + p.resources.iter().filter(|r| r.cal.as_deref() == Some(&c)).count();
            if used > 0 { return Err(format!("{used} tasks or resources use {c}; give them another calendar first.")) }
            apply(doc, Op::CalDelete { name: c.clone() })?;
            Ok(json!({ "deleted": c }))
        }
        "list_codes" => {
            let p = &doc.p;
            Ok(json!(p.codes.iter().map(|c| json!({ "name": c.name, "values": c.values.iter().map(|v| json!({ "value": v.value, "desc": v.desc,
                "tasks": p.tasks.iter().filter(|t| t.codes.get(&c.name) == Some(&v.value)).count() })).collect::<Vec<_>>() })).collect::<Vec<_>>()))
        }
        "define_code" => {
            let n = s(a, "name").ok_or("name is needed.")?.trim().to_string();
            if a["remove"].as_bool() == Some(true) {
                let c = doc.p.codes.iter().find(|c| c.name.eq_ignore_ascii_case(&n)).ok_or_else(|| format!("No code called {n}."))?.name.clone();
                apply(doc, Op::CodeDef { old: Some(c.clone()), def: None })?;
                return Ok(json!({ "removed": c }))
            }
            let from = s(a, "rename_from").unwrap_or(&n).to_string();
            let old = doc.p.codes.iter().find(|c| c.name.eq_ignore_ascii_case(&from)).cloned();
            if s(a, "rename_from").is_some() && old.is_none() { return Err(format!("No code called {from}.")) }
            let mut def = old.clone().unwrap_or_default();
            def.name = n.clone();
            if let Some(v) = a["values"].as_array() {
                def.values = v.iter().map(|x| {
                    let (value, desc) = if x.is_object() { (s(x, "value").unwrap_or("").trim().to_string(), s(x, "desc").unwrap_or("").to_string()) } else { (txt(x).trim().to_string(), String::new()) };
                    let color = old.as_ref().and_then(|o| o.values.iter().find(|w| w.value == value)).map(|w| w.color.clone()).unwrap_or_default();
                    CodeValue { value, desc, color }
                }).filter(|v| !v.value.is_empty()).collect();
            }
            apply(doc, Op::CodeDef { old: old.map(|o| o.name), def: Some(def) })?;
            Ok(json!({ "code": n }))
        }
        "set_task_codes" => {
            let uids = uid_list(a, "uids")?;
            let c = s(a, "code").ok_or("code is needed (from list_codes).")?;
            let c = doc.p.codes.iter().find(|x| x.name.eq_ignore_ascii_case(c)).ok_or_else(|| format!("No code called {c}; add it with define_code."))?.name.clone();
            let v = a.get("value").map(txt).unwrap_or_default();
            apply(doc, Op::Batch(uids.iter().map(|&uid| Op::Set { uid, field: format!("code:{c}"), value: v.trim().into() }).collect()))?;
            Ok(json!({ "code": c, "tasks": uids.len() }))
        }
        "list_custom_fields" => {
            let p = &doc.p;
            Ok(json!(p.fields.iter().map(|d| json!({ "key": d.key, "alias": d.alias, "formula": d.formula, "lookup": d.lookup.iter().map(|l| &l.value).collect::<Vec<_>>(), "restrict": d.restrict,
                "tasks_with_value": p.tasks.iter().filter(|t| t.custom.contains_key(&d.key)).count() })).collect::<Vec<_>>()))
        }
        "define_custom_field" => {
            let k = s(a, "key").ok_or("key is needed, like text1 or number2.")?.trim().trim_start_matches("c:").to_lowercase();
            if !custom_key(&k) { return Err(format!("\"{k}\" is not a custom field: text1–30, number1–20, flag1–20, date1–10, cost1–10, duration1–10, start1–10, finish1–10, outline1–10.")) }
            let mut def = doc.p.fields.iter().find(|d| d.key == k).cloned().unwrap_or_else(|| CustomDef { key: k.clone(), ..Default::default() });
            if let Some(x) = a.get("alias") { def.alias = txt(x).trim().into() }
            if let Some(x) = a.get("formula") { def.formula = txt(x).trim().into() }
            if let Some(v) = a["lookup"].as_array() { def.lookup = v.iter().map(|x| LookupItem { value: txt(x), desc: String::new() }).collect() }
            if let Some(x) = a["restrict"].as_bool() { def.restrict = x }
            apply(doc, Op::FieldDef { def })?;
            Ok(json!({ "field": k, "set_with": format!("c:{k}") }))
        }
        "delete_custom_field" => {
            let k = s(a, "key").ok_or("key is needed.")?.trim().trim_start_matches("c:").to_lowercase();
            if !doc.p.fields.iter().any(|d| d.key == k) && !doc.p.tasks.iter().any(|t| t.custom.contains_key(&k)) { return Err(format!("{k} is not in use.")) }
            apply(doc, Op::DeleteField { key: k.clone() })?;
            Ok(json!({ "deleted": k }))
        }
        "set_constraint" => {
            let uids = uid_list(a, "uids")?;
            let t = parse::constraint(s(a, "type").ok_or("type is needed (ASAP, SNET, MFO…).")?)?;
            let dated = !matches!(t, Constraint::ASAP | Constraint::ALAP);
            let d = s(a, "date").map(|x| parse::date_in(x, fmt)).transpose()?;
            if dated && d.is_none() { return Err("This constraint needs a date (YYYY-MM-DD).".into()) }
            let ty = format!("{t:?}");
            apply(doc, Op::Batch(uids.iter().flat_map(|&uid| [Some(Op::Set { uid, field: "ctype".into(), value: ty.clone() }), d.filter(|_| dated).map(|d| Op::Set { uid, field: "cdate".into(), value: d.to_string() })]).flatten().collect()))?;
            Ok(json!({ "constraint": ty, "tasks": uids.len() }))
        }
        "set_deadline" => {
            let uids = uid_list(a, "uids")?;
            let d = s(a, "date").map(|x| parse::date_in(x, fmt)).transpose()?.map(|d| d.to_string()).unwrap_or_default();
            apply(doc, Op::Batch(uids.iter().map(|&uid| Op::Set { uid, field: "deadline".into(), value: d.clone() }).collect()))?;
            Ok(json!({ "deadline": d, "tasks": uids.len() }))
        }
        "list_filters" => {
            let saved: Vec<Filter> = serde_json::from_value(doc.p.ui["filters"].clone()).unwrap_or_default();
            let f = |x: &Filter, kind: &str| json!({ "name": x.name, "kind": kind, "rules": x.rules.iter().map(|r| json!({ "field": r.field, "test": r.test, "value": r.value, "value2": r.value2, "or": r.or })).collect::<Vec<_>>() });
            Ok(json!(builtin_filters().iter().map(|x| f(x, "built-in")).chain(saved.iter().map(|x| f(x, "saved"))).collect::<Vec<_>>()))
        }
        "filter_tasks" => {
            let c = Calc::new(&doc.p, fmt, today);
            let keys = field_keys(&c, a)?;
            let f = match (s(a, "name"), a["rules"].as_array()) {
                (_, Some(r)) if !r.is_empty() => Filter { rules: r.iter().map(|x| serde_json::from_value::<Rule>(x.clone()).map_err(|e| format!("A rule is {{field, test, value}}: {e}"))).collect::<Result<_, _>>()?, ..Default::default() },
                (Some(n), _) => {
                    let saved: Vec<Filter> = serde_json::from_value(doc.p.ui["filters"].clone()).unwrap_or_default();
                    builtin_filters().into_iter().chain(saved).find(|x| x.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("No filter called {n}; see list_filters."))?
                }
                _ => return Err("Give a filter name (list_filters) or rules.".into()),
            };
            if let Some(r) = f.rules.iter().find(|r| c.key_of(&r.field).is_none()) { return Err(format!("No field \"{}\"; see list_fields.", r.field)) }
            Ok(page(&c, (0..doc.p.tasks.len()).filter(|&i| c.matches(i, &f)).collect(), &keys, a))
        }
        "indent_tasks" | "outdent_tasks" => {
            let uids = uid_list(a, "uids")?;
            apply(doc, if name == "indent_tasks" { Op::Indent { uids: uids.clone() } } else { Op::Outdent { uids: uids.clone() } })?;
            Ok(json!({ "tasks": uids.len() }))
        }
        "move_tasks" => {
            let uids = uid_list(a, "uids")?;
            let up = match s(a, "direction") { Some("up") => true, Some("down") => false, _ => return Err("direction is up or down.".into()) };
            let n = a["rows"].as_u64().unwrap_or(1).clamp(1, 200) as usize;
            apply(doc, Op::Batch(vec![Op::Move { uids: uids.clone(), up }; n]))?;
            Ok(json!({ "moved": uids.len(), "rows": n }))
        }
        "get_project_settings" => {
            let p = &doc.p;
            Ok(json!({ "name": p.name, "start": p.start.to_string(), "status_date": p.status.map(|d| d.to_string()), "calendar": p.calendar, "hours_per_day": p.day_min as f64 / 60.0,
                "new_tasks_manual": p.manual_default, "currency": p.currency, "schedule_options": p.opts, "critical_float_days": p.opts.critical_float as f64 / p.day_min.max(1) as f64,
                "reporting_periods": p.periods, "modules": p.modules, "percent_decimals": p.pct_decimals, "baseline_locked": !p.baseline_unlocked }))
        }
        "set_project_settings" => {
            let p = &doc.p;
            let mut ops = vec![Op::Project { name: s(a, "name").unwrap_or(&p.name).into(), start: s(a, "start").map(String::from).unwrap_or_else(|| p.start.to_string()),
                status: a.get("status").map(txt).unwrap_or_else(|| p.status.map(|d| d.to_string()).unwrap_or_default()),
                calendar: s(a, "calendar").map(|c| p.calendars.iter().find(|x| x.name.eq_ignore_ascii_case(c)).map(|x| x.name.clone()).unwrap_or_else(|| c.into())).unwrap_or_else(|| p.calendar.clone()),
                day_hours: a["hours_per_day"].as_f64().unwrap_or(p.day_min as f64 / 60.0), manual_default: a["manual"].as_bool().unwrap_or(p.manual_default) }];
            if a["currency"].is_object() { ops.push(Op::ProjectSet { field: "currency".into(), value: serde_json::to_value(patch(&p.currency, &a["currency"], &[])?).map_err(|e| e.to_string())? }) }
            apply(doc, Op::Batch(ops))?;
            Ok(summary(&Calc::new(&doc.p, fmt, today)))
        }
        "set_schedule_options" => {
            let mut o = a["options"].as_object().cloned().ok_or("options is needed, like {\"res_cals\":true}.")?;
            if let Some(d) = o.remove("critical_float_days") { o.insert("critical_float".into(), json!((d.as_f64().ok_or("critical_float_days is a number.")? * doc.p.day_min as f64).round() as i64)); }
            if let Some(f) = o.get("finish_date").and_then(Value::as_str).map(String::from) { o.insert("finish_date".into(), json!(parse::date_in(&f, fmt)?.to_string())); }
            if o.get("float_paths").and_then(Value::as_u64).is_some_and(|n| n > 20) { return Err("float_paths is 0 to 20.".into()) }
            let opts = patch(&doc.p.opts, &Value::Object(o), &[])?;
            apply(doc, Op::ProjectSet { field: "opts".into(), value: serde_json::to_value(&opts).map_err(|e| e.to_string())? })?;
            Ok(json!(doc.p.opts))
        }
        "set_reporting_periods" => {
            let mut p = doc.p.periods.clone();
            if let Some(w) = a["week_end"].as_u64() { if w > 6 { return Err("week_end is 0 (Monday) to 6 (Sunday).".into()) } p.week_end = w as u8 }
            if let Some(m) = a["month_end"].as_u64() { if m > 31 { return Err("month_end is 0 to 31.".into()) } p.month_end = m as u8 }
            if let Some(w) = s(a, "weight") { if !["duration", "cost", "work", "physical"].contains(&w) { return Err("weight is duration, cost, work or physical.".into()) } p.weight = w.into() }
            apply(doc, Op::ProjectSet { field: "periods".into(), value: serde_json::to_value(&p).map_err(|e| e.to_string())? })?;
            Ok(json!(doc.p.periods))
        }
        "set_baseline_lock" => {
            let locked = a["locked"].as_bool().ok_or("locked is true or false.")?;
            apply(doc, Op::BaselineLock { unlocked: !locked })?;
            Ok(json!({ "baseline_locked": locked }))
        }
        "rename_column" => {
            let c = Calc::new(&doc.p, fmt, today);
            let k = c.key_of(s(a, "column").ok_or("column is needed.")?).ok_or("No such field; see list_fields.")?;
            let t = a.get("title").map(txt).unwrap_or_default();
            apply(doc, Op::Title { key: k.clone(), title: t.clone() })?;
            Ok(json!({ "column": k, "title": t }))
        }
        "set_percent_decimals" => {
            let d = a["decimals"].as_u64().filter(|d| *d <= 2).ok_or("decimals is 0, 1 or 2.")?;
            apply(doc, Op::ProjectSet { field: "pct_decimals".into(), value: json!(d) })?;
            Ok(json!({ "percent_decimals": d }))
        }
        "set_modules" => {
            let mut on = doc.p.modules.clone();
            for k in ["contract", "documents", "procurement"] {
                if let Some(b) = a[k].as_bool() { on.retain(|x| x != k); if b { on.push(k.into()) } }
            }
            apply(doc, Op::Modules { on })?;
            Ok(json!({ "modules": doc.p.modules }))
        }
        "set_bar_colours" => {
            let mut g = if doc.p.ui["gantt"].is_object() { doc.p.ui["gantt"].clone() } else { json!({ "fill": "#A9CAF6", "edge": "#2F6FCF", "cfill": "#F2B0B0", "crit": "#C73B3B", "sum": "#0C1A2B", "grid": false }) };
            let mut n = 0;
            for k in ["fill", "edge", "cfill", "crit", "sum"] { if let Some(c) = colour(a, k)?.filter(|c| !c.is_empty()) { g[k] = json!(c); n += 1 } }
            if n == 0 { return Err("Give fill, edge, cfill, crit or sum.".into()) }
            g["name"] = json!("Custom");
            apply(doc, Op::Ui { key: "gantt".into(), value: g.clone() })?;
            Ok(g)
        }
        "set_conditional_formatting" => {
            let c = Calc::new(&doc.p, fmt, today);
            let mut list: Vec<Value> = if a["append"].as_bool() == Some(true) { doc.p.ui["cf"].as_array().cloned().unwrap_or_default() } else { vec![] };
            for r in a["rules"].as_array().ok_or("rules is a list (empty clears them).")? {
                let key = c.key_of(s(r, "column").ok_or("Each rule needs a column.")?).ok_or("No such field; see list_fields.")?;
                let test = s(r, "test").unwrap_or("=");
                if !["<", ">", "=", "!=", "contains", "empty", "any"].contains(&test) { return Err("test is <, >, =, !=, contains, empty or any.".into()) }
                list.push(json!({ "key": key, "test": test, "value": r.get("value").map(txt).unwrap_or_default(), "color": colour(r, "color")?.unwrap_or_default(), "bg": colour(r, "fill")?.unwrap_or_default(), "bold": r["bold"].as_bool().unwrap_or(false) }));
            }
            apply(doc, Op::Ui { key: "cf".into(), value: json!(list) })?;
            Ok(json!({ "rules": list.len() }))
        }
        "set_period_notes" => {
            let end = parse::date_in(s(a, "end").ok_or("end is needed (the period's last day).")?, fmt)?;
            let kind = match s(a, "period") { Some("week") => "week", Some("month") => "month", _ => return Err("period is week or month.".into()) };
            let old = doc.p.notes.iter().find(|n| n.kind == kind && n.end == Some(end)).cloned().unwrap_or_default();
            let g = |k: &str, o: &String| a.get(k).map(txt).unwrap_or_else(|| o.clone());
            let note = PeriodNote { kind: kind.into(), end: Some(end), summary: g("summary", &old.summary), progress: g("progress", &old.progress), issues: g("issues", &old.issues), actions: g("actions", &old.actions), look_ahead: g("look_ahead", &old.look_ahead), photos: old.photos };
            apply(doc, Op::Note { note })?;
            Ok(json!({ "period": kind, "end": end.to_string() }))
        }
        "narrative_context" => {
            let c = Calc::new(&doc.p, fmt, today);
            let Some(pk) = s(a, "pack") else { return Ok(json!({ "boxes": crate::pack::narr::list(&c) })) };
            let (k, n) = crate::pack::narr::find(&doc.p, pk, a["box"].as_str().unwrap_or(""))?;
            Ok(crate::pack::narr::context(&c, k, n))
        }
        "draft_narrative" => {
            let text = a["text"].as_str().ok_or("text is needed.")?;
            let (name, key, period) = {
                let c = Calc::new(&doc.p, fmt, today);
                let (k, n) = crate::pack::narr::find(&doc.p, s(a, "pack").ok_or("pack is needed.")?, a["box"].as_str().unwrap_or(""))?;
                (k.name.clone(), k.items[n].key.clone(), crate::pack::narr::period(&c, &k.items[n]))
            };
            apply(doc, Op::Narrative { pack: name.clone(), key: key.clone(), period, text: text.into(), draft: true })?;
            Ok(json!({ "pack": name, "box": key, "period_end": period.to_string(), "draft": true, "note": "Saved as a draft: the user reviews it in Report Packs." }))
        }
        "get_period_notes" => {
            let want = s(a, "period");
            Ok(json!(doc.p.notes.iter().filter(|n| want.is_none_or(|w| w == n.kind)).map(|n| json!({ "period": n.kind, "end": n.end.map(|d| d.to_string()), "summary": n.summary, "progress": n.progress,
                "issues": n.issues, "actions": n.actions, "look_ahead": n.look_ahead, "photos": n.photos.len() })).collect::<Vec<_>>()))
        }
        "get_page_setup" => Ok(json!({ "page": doc.p.ui.get("page").cloned().unwrap_or(json!({})), "papers": PAPERS,
            "note": "Keys not saved use the window's defaults: A4 landscape, margins [12,10,12,10] mm (top, right, bottom, left), 1 page wide, font 10, a title with the plan's name, printed date and page number at the bottom." })),
        "set_page_setup" => {
            let mut pg = doc.p.ui.get("page").cloned().filter(Value::is_object).unwrap_or(json!({}));
            let o = pg.as_object_mut().ok_or("The page setup is not readable.")?;
            for (k, v) in a["setup"].as_object().into_iter().flatten() {
                let ok = match k.as_str() {
                    "paper" => v.as_str().is_some_and(|p| PAPERS.contains(&p)),
                    "landscape" | "wrap" | "notes" | "grid" | "idCol" | "titleOn" | "fPrinted" | "fTime" | "fPage" | "fStatus" | "fCompany" | "repeat" | "fitCols" | "fitText" => v.is_boolean(),
                    "margins" => v.as_array().is_some_and(|m| m.len() == 4 && m.iter().all(|x| x.as_f64().is_some_and(|x| (0.0..=60.0).contains(&x)))),
                    "fit" => v.as_u64().is_some_and(|x| (1..=20).contains(&x)),
                    "scale" => v.as_f64().is_some_and(|x| (10.0..=400.0).contains(&x)),
                    "font" => v.as_f64().is_some_and(|x| (5.0..=24.0).contains(&x)),
                    "titleSize" => v.as_f64().is_some_and(|x| (8.0..=48.0).contains(&x)),
                    "range" => matches!(v.as_str(), Some("all" | "dates")),
                    "from" | "to" => v.as_str().is_some_and(|d| d.is_empty() || parse::date(d).is_ok()),
                    "legend" => matches!(v.as_str(), Some("every" | "last" | "none")),
                    "unit" => matches!(v.as_str(), Some("auto" | "day" | "week" | "month" | "quarter")),
                    "subs" => matches!(v.as_str(), Some("shown" | "collapsed" | "expanded" | "none")),
                    "title" | "subtitle" | "legendText" | "fRev" | "fText" => v.is_string(),
                    _ => return Err(format!("Unknown page setup key {k}; see set_page_setup.")),
                };
                if !ok { return Err(format!("{k} cannot be {v}.")) }
                o.insert(k.clone(), v.clone());
            }
            if let Some(h) = a["header_pictures"].as_object() {
                let mut pics = o.get("pics").cloned().filter(|p| p.as_array().is_some_and(|x| x.len() == 3)).unwrap_or(json!([[{ "v": "@company", "h": 40 }], [], []]));
                for (i, side) in ["left", "centre", "right"].into_iter().enumerate() {
                    let Some(list) = h.get(side).or_else(|| (side == "centre").then(|| h.get("center")).flatten()) else { continue };
                    let v = list.as_array().ok_or("Each side of header_pictures is a list.")?.iter().map(|x| {
                        if x.as_str() == Some("company") { return Ok(json!({ "v": "@company", "h": 40 })) }
                        let id = x.as_u64().ok_or("A header picture is a picture id (list_pictures) or \"company\".")?;
                        if !doc.p.pictures.iter().any(|p| p.id as u64 == id) { return Err(format!("No picture {id}; see list_pictures.")) }
                        Ok(json!({ "v": format!("@pic:{id}"), "h": 40 }))
                    }).collect::<Result<Vec<_>, String>>()?;
                    pics[i] = json!(v);
                }
                o.insert("pics".into(), pics);
                o.insert("hf".into(), json!("simple"));
            }
            if o.is_empty() { return Err("Give setup (keys to change) or header_pictures.".into()) }
            apply(doc, Op::Ui { key: "page".into(), value: pg })?;
            Ok(json!({ "page": doc.p.ui["page"] }))
        }
        "list_reports" => Ok(json!({ "reports": doc.p.ui.get("reports").cloned().unwrap_or(json!([])), "section_kinds": REPORT_KINDS.iter().map(|(k, l)| json!({ "kind": k, "title": l })).collect::<Vec<_>>() })),
        "set_report" | "delete_report" => {
            let rn = s(a, "name").map(str::trim).filter(|x| !x.is_empty()).ok_or("name is needed.")?;
            let mut list = doc.p.ui.get("reports").and_then(Value::as_array).cloned().unwrap_or_default();
            let at = |l: &[Value], n: &str| l.iter().position(|x| x["name"].as_str().is_some_and(|y| y.eq_ignore_ascii_case(n)));
            if name == "delete_report" {
                let k = at(&list, rn).ok_or("No such report; see list_reports.")?;
                list.remove(k);
            } else {
                let c = Calc::new(&doc.p, fmt, today);
                let saved: Vec<Filter> = serde_json::from_value(doc.p.ui["filters"].clone()).unwrap_or_default();
                let mut secs = vec![];
                for x in a["sections"].as_array().filter(|v| !v.is_empty()).ok_or("sections is needed (a list).")? {
                    let kind = x["kind"].as_str().and_then(|k| REPORT_KINDS.iter().find(|r| r.0 == k)).ok_or_else(|| format!("kind is one of: {}.", REPORT_KINDS.map(|r| r.0).join(", ")))?;
                    let mut o = serde_json::Map::new();
                    o.insert("kind".into(), json!(kind.0));
                    o.insert("title".into(), json!(x["title"].as_str().filter(|t| !t.trim().is_empty()).unwrap_or(kind.1)));
                    if let Some(t) = x["text"].as_str() { o.insert("text".into(), json!(t)); }
                    if let Some(cols) = x["cols"].as_array().or(x["columns"].as_array()) {
                        let keys = cols.iter().map(|f| { let f = f.as_str().unwrap_or(""); c.key_of(f).ok_or_else(|| format!("No field \"{f}\"; see list_fields.")) }).collect::<Result<Vec<_>, _>>()?;
                        o.insert("cols".into(), json!(keys));
                    }
                    if let Some(f) = x["filter"].as_str().filter(|f| !f.is_empty()) {
                        let f = builtin_filters().into_iter().chain(saved.iter().cloned()).find(|y| y.name.eq_ignore_ascii_case(f)).ok_or_else(|| format!("No filter {f}; see list_filters."))?;
                        o.insert("filter".into(), json!(f.name));
                    }
                    if let Some(u) = x["unit"].as_str() { if !matches!(u, "week" | "month") { return Err("unit is week or month.".into()) } o.insert("unit".into(), json!(u)); }
                    secs.push(Value::Object(o));
                }
                let rep = json!({ "name": rn, "sections": secs });
                match at(&list, s(a, "rename_from").unwrap_or(rn)) { Some(k) => list[k] = rep, None => list.push(rep) }
            }
            apply(doc, Op::Ui { key: "reports".into(), value: json!(list) })?;
            Ok(json!({ "reports": list.iter().map(|x| x["name"].clone()).collect::<Vec<_>>() }))
        }
        "set_task_expenses" | "set_task_documents" | "set_task_notebook" => {
            let uid = u(a, "uid")?;
            doc.p.idx(uid).ok_or("No task with that uid.")?;
            let (field, value) = match name {
                "set_task_expenses" => ("expenses", serde_json::to_value(list_of::<Expense>(&a["expenses"], "expenses")?)),
                "set_task_documents" => ("docs", serde_json::to_value(list_of::<DocRef>(&a["docs"], "docs")?)),
                _ => ("notebook", serde_json::to_value(list_of::<NoteTopic>(&a["topics"], "topics")?)),
            };
            apply(doc, Op::TaskList { uid, field: field.into(), value: value.map_err(|e| e.to_string())? })?;
            Ok(json!({ "task": uid, field: true }))
        }
        "set_resource_rates" | "set_resource_availability" | "set_resource_leave" => {
            let uid = u(a, "resource_uid")?;
            let k = doc.p.res_idx(uid).ok_or("No resource with that uid.")?;
            let r = &doc.p.resources[k];
            let date = |x: &Value, f: &str| -> Result<Option<NaiveDate>, String> { s(x, f).map(|d| parse::date_in(d, fmt)).transpose() };
            let (field, value) = match name {
                "set_resource_rates" => {
                    let t = s(a, "table").unwrap_or("A").trim().to_uppercase();
                    let n = "ABCDE".find(t.as_str()).filter(|_| t.len() == 1).ok_or("table is A, B, C, D or E.")?;
                    let rates = a["rates"].as_array().ok_or("rates is a list.")?.iter().map(|x| Ok(Rate { from: date(x, "from")?, std: x["std"].as_f64().unwrap_or(0.0), ovt: x["ovt"].as_f64().unwrap_or(0.0), per_use: x["per_use"].as_f64().unwrap_or(0.0) })).collect::<Result<Vec<_>, String>>()?;
                    if rates.iter().any(|x| x.std < 0.0 || x.ovt < 0.0 || x.per_use < 0.0) { return Err("Rates are from 0 up.".into()) }
                    let mut tables = r.tables.clone();
                    if tables.len() <= n { tables.resize(n + 1, vec![]) }
                    tables[n] = rates;
                    ("tables", serde_json::to_value(tables))
                }
                "set_resource_availability" => {
                    let av = a["periods"].as_array().ok_or("periods is a list.")?.iter().map(|x| Ok(Avail { from: date(x, "from")?, to: date(x, "to")?, max: x["max"].as_f64().filter(|m| (0.0..=1000.0).contains(m)).ok_or("max is the units available, like 3 for three people.")? })).collect::<Result<Vec<_>, String>>()?;
                    ("avail", serde_json::to_value(av))
                }
                _ => {
                    let gone: Vec<String> = a["remove"].as_array().into_iter().flatten().map(|x| txt(x).to_lowercase()).collect();
                    let mut ex: Vec<Exception> = r.exceptions.iter().filter(|e| !gone.contains(&e.name.to_lowercase())).cloned().collect();
                    for x in a["add"].as_array().into_iter().flatten() {
                        let from = date(x, "from")?.ok_or("Each leave needs from (YYYY-MM-DD).")?;
                        let to = date(x, "to")?.unwrap_or(from);
                        if to < from { return Err("Leave ends before it starts.".into()) }
                        ex.push(Exception { name: s(x, "name").unwrap_or("Leave").into(), from, to, hours: vec![] });
                    }
                    ("exceptions", serde_json::to_value(ex))
                }
            };
            apply(doc, Op::ResJson { uid, field: field.into(), value: value.map_err(|e| e.to_string())? })?;
            Ok(json!({ "resource": doc.p.resources[k].name, field: true }))
        }
        "define_credit_rule" => {
            let n = s(a, "name").ok_or("name is needed.")?.trim().to_string();
            let from = s(a, "rename_from").map(|x| x.trim().to_string()).or_else(|| doc.p.credit.iter().find(|r| r.name.eq_ignore_ascii_case(&n)).map(|r| r.name.clone()));
            if a["remove"].as_bool() == Some(true) {
                let old = from.ok_or_else(|| format!("No rule called {n}."))?;
                apply(doc, Op::Credit { old: Some(old.clone()), rule: None })?;
                return Ok(json!({ "removed": old }))
            }
            let steps: Vec<(String, f64)> = a["steps"].as_array().ok_or("steps is needed: [{\"name\":\"Pulled\",\"weight\":50}].")?.iter().map(|x| (s(x, "name").unwrap_or("").trim().to_string(), x["weight"].as_f64().unwrap_or(0.0))).filter(|x| !x.0.is_empty()).collect();
            if steps.iter().any(|x| x.1 < 0.0) { return Err("Weights are from 0 up.".into()) }
            apply(doc, Op::Credit { old: from, rule: Some(CreditRule { name: n.clone(), steps }) })?;
            Ok(json!({ "rule": n }))
        }
        "check_spelling" => {
            let lang = if s(a, "lang") == Some("en-US") { "en-US" } else { "en-GB" };
            let all = crate::spell::check(&doc.p, lang, &[]);
            Ok(json!({ "unknown_words": all.len(), "words": all.iter().take(200).map(|x| json!({ "uid": x.uid, "sheet": x.sheet.and_then(|k| doc.p.sheets.get(k)).map(|s| s.name.clone()), "where": x.place, "field": x.field, "word": x.word, "suggestions": x.suggestions })).collect::<Vec<_>>() }))
        }
        "find_replace" => {
            let f = a.get("find").map(txt).filter(|x| !x.is_empty()).ok_or("find is needed.")?;
            let r = a.get("replace").map(txt).unwrap_or_default();
            let field = if s(a, "in") == Some("notes") { "notes" } else { "name" };
            let case = a["match_case"].as_bool() == Some(true);
            let rep = |t: &str| -> Option<String> {
                if case { return t.contains(&f).then(|| t.replace(&f, &r)) }
                let lower = t.to_lowercase();
                let fl = f.to_lowercase();
                if !lower.contains(&fl) { return None }
                let (mut out, mut i) = (String::new(), 0);
                while let Some(j) = lower[i..].find(&fl) { out.push_str(&t[i..i + j]); out.push_str(&r); i += j + fl.len(); }
                out.push_str(&t[i..]);
                Some(out)
            };
            let ops: Vec<Op> = doc.p.tasks.iter().filter_map(|t| rep(if field == "name" { &t.name } else { &t.notes }).map(|v| Op::Set { uid: t.uid, field: field.into(), value: v })).collect();
            if ops.is_empty() { return Ok(json!({ "changed": 0 })) }
            let n = ops.len();
            apply(doc, Op::Batch(ops))?;
            Ok(json!({ "changed": n }))
        }
        "insert_rows_columns" | "delete_rows_columns" => {
            let k = sheet_k(&doc.p, a)?;
            let cols = match s(a, "what") { Some("columns") => true, Some("rows") => false, _ => return Err("what is rows or columns.".into()) };
            let at = if cols { s(a, "at").and_then(col_at) } else { row_at(&a["at"]) }.ok_or(if cols { "at is a column letter like C." } else { "at is a row number like 5." })?;
            let n = a["count"].as_u64().unwrap_or(1).clamp(1, 10_000) as i32;
            apply(doc, Op::SheetInsert { k, cols, at, count: if name == "insert_rows_columns" { n } else { -n } })?;
            Ok(json!({ "sheet": doc.p.sheets[k].name, "count": n }))
        }
        "shift_cells" => {
            let k = sheet_k(&doc.p, a)?;
            let range = s(a, "range").ok_or("range is needed, like B3:D5.")?.to_uppercase();
            apply(doc, Op::SheetShift { k, range: range.clone(), down: s(a, "direction") != Some("right"), del: s(a, "action") == Some("delete") })?;
            Ok(json!({ "sheet": doc.p.sheets[k].name, "range": range }))
        }
        "move_sheet" => {
            let k = sheet_k(&doc.p, a)?;
            let to = a["to"].as_u64().filter(|t| *t >= 1).ok_or("to is a position, 1 for first.")? as usize - 1;
            apply(doc, Op::SheetMove { from: k, to: to.min(doc.p.sheets.len() - 1) })?;
            Ok(json!({ "order": doc.p.sheets.iter().map(|x| x.name.clone()).collect::<Vec<_>>() }))
        }
        "merge_cells" | "hide_rows_columns" | "set_sheet_tab" | "set_row_heights" | "set_sheet_conditional_formatting" => {
            let k = sheet_k(&doc.p, a)?;
            let mut sh = doc.p.sheets[k].clone();
            match name {
                "merge_cells" => {
                    let r = s(a, "range").ok_or("range is needed, like A1:D1.")?.to_uppercase();
                    let (r0, c0, r1, c1) = sheet_range(&r).ok_or("range is like A1:D1.")?;
                    let overlaps = |m: &String| sheet_range(m).is_some_and(|(a0, b0, a1, b1)| a0 <= r1 && r0 <= a1 && b0 <= c1 && c0 <= b1);
                    sh.merges.retain(|m| !overlaps(m));
                    if a["unmerge"].as_bool() != Some(true) { if (r0, c0) == (r1, c1) { return Err("Merge two or more cells.".into()) } sh.merges.push(r) }
                }
                "hide_rows_columns" => {
                    let show = a["show"].as_bool() == Some(true);
                    let rows: Vec<u32> = a["rows"].as_array().into_iter().flatten().map(|x| row_at(x).ok_or("Rows are numbers like 5.")).collect::<Result<_, _>>()?;
                    let cols: Vec<u32> = a["columns"].as_array().into_iter().flatten().map(|x| col_at(&txt(x)).ok_or("Columns are letters like C.")).collect::<Result<_, _>>()?;
                    for (list, add) in [(&mut sh.hide_rows, rows), (&mut sh.hide_cols, cols)] {
                        list.retain(|x| !(show && add.contains(x)));
                        if !show { for x in add { if !list.contains(&x) { list.push(x) } } }
                        list.sort_unstable();
                    }
                }
                "set_sheet_tab" => {
                    if let Some(c) = colour(a, "color")? { sh.color = c }
                    if let Some(h) = a["hidden"].as_bool() { if h && doc.p.sheets.iter().filter(|x| !x.hidden).count() <= 1 && !sh.hidden { return Err("At least one sheet stays shown.".into()) } sh.hidden = h }
                }
                "set_row_heights" => for (r, h) in a["heights"].as_object().ok_or("heights is like {\"1\":32}.")? {
                    let r = row_at(&json!(r)).ok_or("Rows are numbers like 1.")?;
                    match h.as_u64() { Some(0) => { sh.heights.remove(&r); } Some(h) if h <= 1000 => { sh.heights.insert(r, h as u16); } _ => return Err("A height is 0 to 1000 px.".into()) }
                },
                _ => {
                    if a["append"].as_bool() != Some(true) { sh.cond.clear() }
                    for x in a["rules"].as_array().ok_or("rules is a list (empty clears them).")? {
                        let range = s(x, "range").ok_or("Each rule needs a range.")?.to_uppercase();
                        sheet_range(&range).ok_or("A rule's range is like C2:C50.")?;
                        let op = s(x, "op").unwrap_or("");
                        if !COND_OPS.contains(&op) { return Err(format!("op is one of: {}.", COND_OPS.join(", "))) }
                        let style = if x["style"].is_object() { restyle("", &x["style"])? } else { "f:#FCE4D6".into() };
                        sh.cond.push(CondRule { range, op: op.into(), a: x.get("a").map(txt).unwrap_or_default(), b: x.get("b").map(txt).unwrap_or_default(), style });
                    }
                }
            }
            apply(doc, Op::Sheet { k: Some(k), sheet: Some(sh) })?;
            Ok(json!({ "sheet": doc.p.sheets[k].name }))
        }
        "freeze_panes" => {
            let k = sheet_k(&doc.p, a)?;
            let n = doc.p.sheets[k].name.clone();
            let (r, c) = (a["rows"].as_u64().unwrap_or(0).min(200), a["columns"].as_u64().unwrap_or(0).min(50));
            let mut f = doc.p.ui["freeze"].as_object().cloned().unwrap_or_default();
            if r == 0 && c == 0 { f.remove(&n); } else { f.insert(n.clone(), json!([r, c])); }
            apply(doc, Op::Ui { key: "freeze".into(), value: Value::Object(f) })?;
            Ok(json!({ "sheet": n, "rows": r, "columns": c }))
        }
        "set_cell_notes" => {
            let k = sheet_k(&doc.p, a)?;
            let cells: Vec<(String, String)> = a["notes"].as_object().ok_or("notes is like {\"B4\":\"…\"}.")?.iter().map(|(c, v)| (c.to_uppercase(), txt(v))).collect();
            apply(doc, Op::SheetNotes { k, cells })?;
            Ok(json!({ "notes": doc.p.sheets[k].notes.len() }))
        }
        "remove_duplicates" => {
            let k = sheet_k(&doc.p, a)?;
            let range = s(a, "range").ok_or("range is needed.")?.to_uppercase();
            let cols: Vec<u32> = a["columns"].as_array().into_iter().flatten().map(|x| col_at(&txt(x)).ok_or("Columns are letters like C.")).collect::<Result<_, _>>()?;
            let before = doc.p.sheets[k].cells.len();
            apply(doc, Op::SheetDedupe { k, range, cols, header: a["header"].as_bool() == Some(true) })?;
            Ok(json!({ "cells_removed": before.saturating_sub(doc.p.sheets[k].cells.len()) }))
        }
        "sort_range" => {
            let k = sheet_k(&doc.p, a)?;
            let (r0, c0, r1, c1) = sheet_range(&s(a, "range").ok_or("range is needed, like A1:D20.")?.to_uppercase()).ok_or("range is like A1:D20.")?;
            let r0 = r0 + a["header"].as_bool().unwrap_or(false) as u32;
            if r1 <= r0 { return Err("Sort two or more rows.".into()) }
            let by: Vec<(u32, bool)> = a["by"].as_array().filter(|v| !v.is_empty()).ok_or("by is needed, like [{\"column\":\"C\"}].")?.iter().map(|x| Ok((col_at(s(x, "column").or(x.as_str()).unwrap_or("")).ok_or("A sort column is a letter like C.")?, x["desc"].as_bool().unwrap_or(false)))).collect::<Result<_, String>>()?;
            let view = sheet::sheet_view(&Calc::new(&doc.p, fmt, today), k).ok_or("That sheet cannot be read.")?;
            let shown: std::collections::HashMap<&str, (&str, Option<f64>)> = view.cells.iter().map(|x| (x.0.as_str(), (x.2.as_str(), x.4))).collect();
            let a1 = |r: u32, c: u32| format!("{}{}", sheet::col_name(c), r + 1);
            let mut rows: Vec<u32> = (r0..=r1).collect();
            rows.sort_by(|&x, &y| {
                for &(c, desc) in &by {
                    let (p, q) = (shown.get(a1(x, c).as_str()).copied().unwrap_or(("", None)), shown.get(a1(y, c).as_str()).copied().unwrap_or(("", None)));
                    if p.0.is_empty() != q.0.is_empty() { return if p.0.is_empty() { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Less } }
                    let o = match (p.1, q.1) { (Some(m), Some(n)) => m.total_cmp(&n), _ => p.0.to_lowercase().cmp(&q.0.to_lowercase()) };
                    if o != std::cmp::Ordering::Equal { return if desc { o.reverse() } else { o } }
                }
                x.cmp(&y)
            });
            let sh = &doc.p.sheets[k];
            let (mut cells, mut styles, mut notes, mut fmts) = (vec![], vec![], vec![], std::collections::BTreeMap::<String, Vec<(String, String)>>::new());
            for (i, &src) in rows.iter().enumerate() {
                let dst = r0 + i as u32;
                for c in c0..=c1 {
                    let (from, to) = (a1(src, c), a1(dst, c));
                    cells.push((to.clone(), sh.cells.get(&from).map(|f| sheet::shift(f, dst as i64 - src as i64, 0)).unwrap_or_default()));
                    styles.push((to.clone(), sh.style.get(&from).cloned().unwrap_or_default()));
                    notes.push((to.clone(), sh.notes.get(&from).cloned().unwrap_or_default()));
                    fmts.entry(sh.fmt.get(&from).cloned().unwrap_or_default()).or_default().push((to, String::new()));
                }
            }
            let mut ops = vec![Op::SheetCells { k, cells, fmt: None }, Op::SheetStyle { k, cells: styles }, Op::SheetNotes { k, cells: notes }];
            ops.extend(fmts.into_iter().map(|(f, cells)| Op::SheetCells { k, cells, fmt: Some(f) }));
            apply(doc, Op::Batch(ops))?;
            Ok(json!({ "sorted_rows": rows.len() }))
        }
        "list_pictures" => {
            let p = &doc.p;
            Ok(json!(p.pictures.iter().map(|x| json!({ "id": x.id, "name": x.name, "role": x.role, "kb": x.data.len() * 3 / 4 / 1024,
                "placed": p.sheets.iter().flat_map(|s| s.images.iter().filter(|i| i.pic == x.id).map(move |i| format!("{}!{}", s.name, i.cell))).collect::<Vec<_>>() })).collect::<Vec<_>>()))
        }
        "list_charts" => {
            let k = sheet_k(&doc.p, a)?;
            let c = Calc::new(&doc.p, fmt, today);
            let data = crate::sheet::chart_data(&c, k);
            Ok(json!(doc.p.sheets[k].charts.iter().zip(data).map(|(ch, d)| json!({ "chart": ch, "series_names": d.names, "points": d.cats.len().max(d.vals.iter().map(Vec::len).max().unwrap_or(0)) })).collect::<Vec<_>>()))
        }
        "set_chart" | "delete_chart" => {
            let k = sheet_k(&doc.p, a)?;
            let mut list = doc.p.sheets[k].charts.clone();
            let id = a["id"].as_u64().map(|x| x as u32);
            if name == "delete_chart" {
                let i = list.iter().position(|x| Some(x.id) == id).ok_or("id is needed (list_charts).")?;
                list.remove(i);
            } else {
                let f = a.get("chart").filter(|v| v.is_object()).ok_or("chart is needed: {\"kind\":\"column\",\"cell\":\"H2\",\"cats\":\"A2:A20\",\"series\":[{\"name\":\"=B1\",\"vals\":\"B2:B20\"}]}.")?;
                match id.and_then(|id| list.iter().position(|x| x.id == id)) {
                    Some(i) => list[i] = patch(&list[i], f, &["id"])?,
                    None => {
                        if id.is_some() { return Err("No chart with that id; see list_charts.".into()) }
                        let blank = SheetChart { cell: "H2".into(), w: 560, h: 320, kind: "column".into(), legend: "bottom".into(), gap: 150, y: ChartAxis { grid: true, ..Default::default() }, ..Default::default() };
                        list.push(patch(&blank, f, &["id"])?);
                    }
                }
            }
            apply(doc, Op::SheetCharts { k, charts: list })?;
            Ok(json!({ "sheet": doc.p.sheets[k].name, "charts": doc.p.sheets[k].charts.iter().map(|x| json!({ "id": x.id, "kind": x.kind, "cell": x.cell, "title": x.title })).collect::<Vec<_>>() }))
        }
        "place_picture" => {
            let k = sheet_k(&doc.p, a)?;
            let cell = s(a, "cell").ok_or("cell is needed, like B2.")?.to_uppercase();
            gridcraft_core::CellRef::parse(&cell).ok_or("cell is like B2.")?;
            let mut images = doc.p.sheets[k].images.clone();
            if a["remove"].as_bool() == Some(true) {
                let n = images.len();
                images.retain(|i| i.cell != cell);
                if images.len() == n { return Err(format!("No picture at {cell}.")) }
            } else {
                let pic = a["picture"].as_u64().ok_or("picture is needed (an id from list_pictures).")? as u32;
                if !doc.p.pictures.iter().any(|x| x.id == pic) { return Err("No picture with that id; see list_pictures.".into()) }
                let dim = |k: &str, d: u64| a[k].as_u64().unwrap_or(d).clamp(8, 4000) as u16;
                images.retain(|i| i.cell != cell);
                images.push(SheetImage { pic, cell: cell.clone(), w: dim("width", 160), h: dim("height", 80), fit: a["fit"].as_bool() == Some(true) });
            }
            apply(doc, Op::SheetImages { k, images })?;
            Ok(json!({ "sheet": doc.p.sheets[k].name, "pictures": doc.p.sheets[k].images.len() }))
        }
        "get_columns" => {
            let c = Calc::new(&doc.p, fmt, today);
            Ok(json!(entry_columns(&doc.p).iter().map(|(k, w)| json!({ "key": k, "name": c.name(k), "width": w.abs(), "hidden": *w < 0 })).collect::<Vec<_>>()))
        }
        "set_columns" => {
            let c = Calc::new(&doc.p, fmt, today);
            let key = |x: &Value| -> Result<String, String> { let n = txt(x); c.key_of(&n).ok_or_else(|| format!("No field \"{n}\"; see list_fields.")) };
            let mut cols = entry_columns(&doc.p);
            for k in a["hide"].as_array().into_iter().flatten().map(key).collect::<Result<Vec<_>, _>>()? {
                if k == "name" { return Err("The Task Name column stays.".into()) }
                if let Some(x) = cols.iter_mut().find(|x| x.0 == k) { x.1 = -x.1.abs() }
            }
            let show = a["show"].as_array().into_iter().flatten().map(key).collect::<Result<Vec<_>, _>>()?;
            let mut at = match s(a, "after") { Some(x) => { let k = key(&json!(x))?; cols.iter().position(|c| c.0 == k).ok_or_else(|| format!("{x} is not a column of the task sheet."))? + 1 } None => cols.len() };
            for k in show {
                match cols.iter().position(|x| x.0 == k) {
                    Some(i) if s(a, "after").is_none() => cols[i].1 = cols[i].1.abs(),
                    Some(i) => { let mut x = cols.remove(i); x.1 = x.1.abs(); if i < at { at -= 1 } cols.insert(at, x); at += 1 }
                    None => { cols.insert(at.min(cols.len()), (k, 100)); at += 1 }
                }
            }
            if a["show"].as_array().is_none_or(|v| v.is_empty()) && a["hide"].as_array().is_none_or(|v| v.is_empty()) { return Err("Give show or hide, a list of fields.".into()) }
            apply(doc, Op::Columns { cols: cols.clone() })?;
            Ok(json!(cols.iter().filter(|x| x.1 > 0).map(|x| x.0.clone()).collect::<Vec<_>>()))
        }
        "set_task_notes" => {
            let uid = u(a, "uid")?;
            let i = doc.p.idx(uid).ok_or("No task with that uid.")?;
            let n = a.get("notes").map(txt).ok_or("notes is needed.")?;
            let old = &doc.p.tasks[i].notes;
            let v = if a["append"].as_bool() == Some(true) && !old.is_empty() { format!("{old}\n{n}") } else { n };
            apply(doc, Op::Set { uid, field: "notes".into(), value: v })?;
            Ok(json!({ "notes": doc.p.tasks[i].notes }))
        }
        "list_risks" => Ok(json!(doc.p.risks.iter().map(|r| json!({ "id": r.id, "name": r.name, "cause": r.cause, "prob": r.prob, "impact": r.impact, "score": r.prob as u32 * r.impact as u32,
            "owner": r.owner, "response": r.response, "status": r.status, "kind": r.kind, "days": r.days, "pct": r.pct, "days_min": r.days_min, "days_max": r.days_max,
            "tasks": r.tasks.iter().filter_map(|u| doc.p.idx(*u).map(|i| json!({ "uid": u, "id": i + 1, "name": doc.p.tasks[i].name }))).collect::<Vec<_>>() })).collect::<Vec<_>>())),
        "set_risk" => {
            let id = a["id"].as_u64().unwrap_or(0) as u32;
            let mut r = if id == 0 { Risk { prob: 3, impact: 3, status: "Open".into(), kind: "Threat".into(), ..Default::default() } } else { doc.p.risks.iter().find(|r| r.id == id).cloned().ok_or("No risk with that id; see list_risks.")? };
            for k in ["name", "cause", "owner", "response", "status", "kind"] {
                if let Some(v) = a.get(k).filter(|v| !v.is_null()).map(txt) {
                    let v = v.trim().to_string();
                    match k { "name" => r.name = v, "cause" => r.cause = v, "owner" => r.owner = v, "response" => r.response = v, "status" => r.status = v, _ => r.kind = v }
                }
            }
            let score = |k: &str, d: u8| -> Result<u8, String> { match a[k].as_u64() { Some(x) if (1..=5).contains(&x) => Ok(x as u8), Some(_) => Err(format!("{k} is from 1 to 5.")), None => Ok(d) } };
            (r.prob, r.impact) = (score("prob", r.prob)?, score("impact", r.impact)?);
            for (k, f) in [("days", &mut r.days), ("pct", &mut r.pct), ("days_min", &mut r.days_min), ("days_max", &mut r.days_max)] {
                if let Some(x) = a[k].as_f64() { if !(0.0..=100_000.0).contains(&x) || (k == "pct" && x > 100.0) { return Err(format!("{k} is out of range.")) } *f = x }
            }
            if a.get("task_uids").is_some() { r.tasks = uid_list(a, "task_uids").unwrap_or_default(); if let Some(u) = r.tasks.iter().find(|u| doc.p.idx(**u).is_none()) { return Err(format!("No task with uid {u}.")) } }
            if r.name.trim().is_empty() { return Err("A risk needs a name.".into()) }
            apply(doc, Op::Risk { id, risk: Some(r) })?;
            Ok(json!({ "risk": if id == 0 { doc.p.risks.iter().map(|r| r.id).max().unwrap_or(0) } else { id } }))
        }
        "delete_risk" => {
            let id = a["id"].as_u64().ok_or("id is needed (from list_risks).")? as u32;
            if !doc.p.risks.iter().any(|r| r.id == id) { return Err("No risk with that id.".into()) }
            apply(doc, Op::Risk { id, risk: None })?;
            Ok(json!({ "deleted": id }))
        }
        "list_delay_events" => {
            let p = &doc.p;
            let name = |u: &u32| p.idx(*u).map(|i| p.tasks[i].name.clone()).unwrap_or_default();
            Ok(json!(p.delays.iter().map(|e| json!({ "id": e.id, "name": e.name, "date": e.date.map(|d| d.to_string()), "description": e.description, "on": e.on,
                "extend": e.extend.iter().map(|(u, m)| json!({ "uid": u, "task": name(u), "days": *m as f64 / p.day_min.max(1) as f64 })).collect::<Vec<_>>(),
                "hold": e.hold.iter().map(|(u, d)| json!({ "uid": u, "task": name(u), "date": d.to_string() })).collect::<Vec<_>>(),
                "frag": e.frag.iter().map(|f| json!({ "name": f.name, "days": f.dur as f64 / p.day_min.max(1) as f64, "after": f.after, "before": f.before })).collect::<Vec<_>>() })).collect::<Vec<_>>()))
        }
        "set_delay_event" => {
            let id = a["id"].as_u64().unwrap_or(0) as u32;
            let p = &doc.p;
            let mut e = if id == 0 { DelayEvent { on: true, ..Default::default() } } else { p.delays.iter().find(|e| e.id == id).cloned().ok_or("No delay event with that id; see list_delay_events.")? };
            if let Some(v) = s(a, "name") { e.name = v.trim().into() }
            if let Some(v) = a.get("description").map(txt) { e.description = v }
            if let Some(v) = a["on"].as_bool() { e.on = v }
            if let Some(v) = s(a, "date") { e.date = Some(parse::date_in(v, fmt)?) }
            let mins = |x: &Value| -> Result<i64, String> { x.as_f64().filter(|d| (0.0..=100_000.0).contains(d)).map(|d| (d * p.day_min as f64).round() as i64).ok_or_else(|| "days is a number from 0 up.".to_string()) };
            let task = |x: &Value| -> Result<u32, String> { x["uid"].as_u64().map(|u| u as u32).filter(|u| p.idx(*u).is_some()).ok_or_else(|| "Each entry needs the uid of a task in the plan.".to_string()) };
            if let Some(v) = a["extend"].as_array() { e.extend = v.iter().map(|x| Ok((task(x)?, mins(&x["days"])?))).collect::<Result<_, String>>()? }
            if let Some(v) = a["hold"].as_array() { e.hold = v.iter().map(|x| Ok((task(x)?, parse::date_in(s(x, "date").ok_or("Each hold needs a date.")?, fmt)?))).collect::<Result<_, String>>()? }
            if let Some(v) = a["frag"].as_array() {
                let list = |x: &Value| -> Vec<u32> { x.as_array().map(|v| v.iter().filter_map(|u| u.as_u64().map(|u| u as u32)).collect()).unwrap_or_default() };
                e.frag = v.iter().map(|x| Ok(FragTask { name: s(x, "name").ok_or("Each new activity needs a name.")?.trim().into(), dur: mins(&x["days"])?, after: list(&x["after"]), before: list(&x["before"]) })).collect::<Result<_, String>>()?;
            }
            if e.name.is_empty() { return Err("A delay event needs a name.".into()) }
            apply(doc, Op::Delay { id, ev: Some(e) })?;
            Ok(json!({ "event": if id == 0 { doc.p.delays.iter().map(|e| e.id).max().unwrap_or(0) } else { id } }))
        }
        "delete_delay_event" | "add_fragnet" => {
            let id = a["id"].as_u64().ok_or("id is needed (from list_delay_events).")? as u32;
            if !doc.p.delays.iter().any(|e| e.id == id) { return Err("No delay event with that id.".into()) }
            apply(doc, if name == "add_fragnet" { Op::DelayFrag { id } } else { Op::Delay { id, ev: None } })?;
            Ok(json!({ "event": id }))
        }
        "delay_analysis" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            let mut v = match s(a, "method").unwrap_or("available") {
                "available" => json!(crate::delay::available(&c)),
                "apab" => json!(crate::delay::apab(&c)),
                "windows" => json!(crate::delay::windows(&c)),
                "tia" => json!(crate::delay::tia(&c)?),
                "iap" => json!(crate::delay::iap(&c)?),
                "cab" => json!(crate::delay::cab(&c)?),
                m => return Err(format!("No method {m}: available, apab, windows, tia, iap or cab.")),
            };
            dates(&mut v, &["bs", "bf", "s", "f", "planned_finish", "finish", "finish_before", "finish_after", "was", "now", "start_finish", "end_finish", "before", "after"]);
            Ok(v)
        }
        "list_snapshots" => Ok(json!(doc.p.snapshots.iter().map(|x| json!({ "date": x.date.map(|d| d.to_string()), "label": x.label, "comment": x.comment, "finish": inst(x.finish),
            "complete_pct": (x.pct * 100.0).round() / 100.0, "cost": x.cost, "health": x.health })).collect::<Vec<_>>())),
        "get_period_ledger" => {
            let n = match a["period"].as_u64() { Some(n) if n >= 1 && (n as usize) <= doc.p.snapshots.len() => Some(n as usize - 1), Some(_) => return Err(format!("period is a closed period from 1 to {}.", doc.p.snapshots.len())), None => None };
            Ok(json!({ "periods": crate::ledger::view(&doc.p, n, fmt, a["max"].as_u64().unwrap_or(200).min(2000) as usize) }))
        }
        "take_snapshot" => {
            if doc.p.status.is_none() { return Err("Set the status date first (set_status_date).".into()) }
            apply(doc, Op::Snapshot { label: s(a, "label").unwrap_or("").into(), comment: s(a, "comment").unwrap_or("").into() })?;
            Ok(json!({ "snapshots": doc.p.snapshots.len() }))
        }
        "period_report" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            let end = s(a, "end").map(|x| parse::date_in(x, fmt)).transpose()?.map(|d| crate::cal::at(d).div_euclid(crate::cal::DAY));
            let mut v = json!(report::period_report(&c, if s(a, "period") == Some("week") { "week" } else { "month" }, end));
            if let Some(h) = v["hours"].as_array_mut() { for x in h { if let Some(d) = x[0].as_i64() { x[0] = json!(crate::delay::date(d)) } } }
            dates(&mut v, &["from", "to", "prev_from"]);
            Ok(v)
        }
        "milestone_trend" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            Ok(json!(report::milestone_trend(&c).iter().map(|t| json!({ "uid": t.uid, "name": t.name, "baseline": t.baseline.map(crate::delay::date),
                "forecasts": t.points.iter().map(|(at, f)| json!({ "on": crate::delay::date(*at), "finish": crate::delay::date(*f) })).collect::<Vec<_>>() })).collect::<Vec<_>>()))
        }
        "earned_value" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            let leaf = |i: &usize| !c.s.summary[*i] && !c.s.off[*i];
            let sum = |v: &[f64]| (0..v.len()).filter(leaf).map(|i| v[i]).sum::<f64>();
            let (pv, ev, ac, bac) = (sum(&c.ev.pv), sum(&c.ev.ev), sum(&c.ev.ac), sum(&c.ev.bac));
            let r2 = |x: f64| (x * 100.0).round() / 100.0;
            let es = progress::earned_schedule(&c);
            Ok(json!({ "status_date": doc.p.status.map(|d| d.to_string()), "pv": r2(pv), "ev": r2(ev), "ac": r2(ac), "bac": r2(bac), "sv": r2(ev - pv), "cv": r2(ev - ac),
                "spi": (pv > 0.0).then(|| r2(ev / pv)), "cpi": (ac > 0.0).then(|| r2(ev / ac)), "eac": (ev > 0.0 && ac > 0.0).then(|| r2(bac / (ev / ac))),
                "earned_schedule": es.map(|e| json!({ "spi_t": r2(e.spi_t), "sv_t_days": r2(e.sv_t), "planned_finish": inst(e.planned_finish), "forecast_finish": inst(e.forecast_finish) })) }))
        }
        "get_health_settings" => {
            let h = &doc.p.health;
            let sc = check::health(&Calc::new(&doc.p, fmt, today));
            Ok(json!({ "limits": h.limits, "weights": check::WEIGHTS.iter().map(|(k, _)| (k.to_string(), json!(check::weight(h, k)))).collect::<serde_json::Map<_, _>>(), "score": (!sc.grade.is_empty()).then_some(sc.score), "grade": sc.grade, "assessed": sc.assessed }))
        }
        "set_health_settings" => {
            let mut h = doc.p.health.clone();
            if let Some(m) = a["limits"].as_object() {
                let mut l = serde_json::to_value(&h.limits).map_err(|e| e.to_string())?;
                for (k, v) in m { if l.get(k).is_none() { return Err(format!("No limit {k}: pct, high_float, high_dur, long_lag, index.")) } l[k] = v.clone() }
                h.limits = serde_json::from_value(l).map_err(|e| format!("Limits are numbers: {e}"))?;
            }
            for (k, v) in a["weights"].as_object().into_iter().flatten() {
                if !check::WEIGHTS.iter().any(|w| w.0 == k) { return Err(format!("No check {k}; see get_health_settings.")) }
                h.weights.insert(k.clone(), v.as_f64().filter(|x| (0.0..=100.0).contains(x)).ok_or("A weight is a number from 0 to 100.")?);
            }
            apply(doc, Op::Health { h })?;
            let sc = check::health(&Calc::new(&doc.p, fmt, today));
            Ok(json!({ "score": (!sc.grade.is_empty()).then_some(sc.score), "grade": sc.grade, "assessed": sc.assessed }))
        }
        "level_preview" => {
            let only: Vec<u32> = uid_list(a, "uids").unwrap_or_default();
            let r = crate::level::preview(&doc.p, &only)?;
            Ok(json!({ "finish": inst(r.finish), "new_finish": inst(r.new_finish), "over_allocated_days_before": r.over_before, "over_allocated_days_after": r.over_after,
                "moved": r.moved.iter().take(200).map(|m| json!({ "uid": m.uid, "name": m.name, "start": crate::cal::date_of(m.start).to_string(), "new_start": crate::cal::date_of(m.new_start).to_string(), "finish": inst(m.finish), "new_finish": inst(m.new_finish) })).collect::<Vec<_>>(), "moved_count": r.moved.len() }))
        }
        "critical_chain" => {
            let on = a.get("on").and_then(|v| v.as_bool()).ok_or("on is needed (true or false).")?;
            apply(doc, Op::Ccpm { on, share: a.get("share").and_then(|v| v.as_f64()), method: s(a, "method").map(String::from), feeding: a.get("feeding").and_then(|v| v.as_bool()), level: None, reset: a.get("reset").and_then(|v| v.as_bool()).unwrap_or(false),
                more: crate::doc::CcpmMore { pct: a.get("pct").and_then(|v| v.as_f64()), min_days: a.get("min_days").and_then(|v| v.as_f64()), conf: a.get("confidence").and_then(|v| v.as_u64()).map(|x| x.min(255) as u8),
                    milestones: a.get("milestone_buffers").and_then(|v| v.as_bool()), late: a.get("feeding_late").and_then(|v| v.as_bool()), resource: a.get("resource_buffers").and_then(|v| v.as_bool()), res_days: a.get("resource_days").and_then(|v| v.as_f64()) } })?;
            Ok(ccpm_info(&doc.p))
        }
        "critical_chain_status" => Ok(ccpm_info(&doc.p)),
        "update_buffer_status" => {
            apply(doc, Op::BufferStatus { date: s(a, "date").unwrap_or("").into() })?;
            Ok(ccpm_info(&doc.p))
        }
        "optimise_resources" | "apply_resource_option" => {
            let only: Vec<u32> = uid_list(a, "uids").unwrap_or_default();
            let mut st = doc.p.optimise.clone().unwrap_or_default();
            if let Some(o) = s(a, "objective") { st.objective = serde_json::from_value(json!(o)).map_err(|_| format!("objective is finish, peak or balanced, not {o}."))? }
            if let Some(f) = s(a, "finish_by") { st.finish_by = Some(crate::parse::date_in(f, "%Y-%m-%d").map_err(|_| format!("finish_by is a day like 2026-11-02, not {f}."))?) }
            if let Some(x) = a.get("budget_ms").and_then(|v| v.as_u64()) { st.budget_ms = x }
            if let Some(x) = a.get("iterations").and_then(|v| v.as_u64()) { st.iterations = x.min(100_000) as u32 }
            if let Some(x) = a.get("seed").and_then(|v| v.as_u64()) { st.seed = x }
            if name == "apply_resource_option" {
                let option = s(a, "option").ok_or("option is needed: finish, peak, balanced or levelling.")?.to_string();
                apply(doc, Op::Optimise { uids: only, option, settings: Some(st), delays: vec![] })?;
                return Ok(summary(&Calc::new(&doc.p, fmt, today)));
            }
            let o = crate::optimise::optimise(&doc.p, &only, &st)?;
            Ok(json!({ "objective": o.objective, "picked": o.options[o.pick].key, "finish_now": inst(o.finish_now), "finish_without_levelling": inst(o.base_finish),
                "options": o.options.iter().map(|c| json!({ "option": c.key, "finish": inst(c.finish), "days_later": c.days, "peak": c.peak, "peaks": c.peaks, "delay_days": c.delay_days, "tasks_moved": c.moved, "over_capacity_days": c.over_days, "estimated": c.estimated })).collect::<Vec<_>>(),
                "holds_the_finish": o.holds.iter().map(|h| json!({ "uid": h.uid, "name": h.name, "start": crate::cal::date_of(h.start).to_string(), "finish": inst(h.finish), "waits_for": h.by, "resource": h.resource, "after": h.after })).collect::<Vec<_>>(),
                "one_more_unit": o.more, "nothing_to_do": o.nothing, "limit_missed": o.limit_missed, "candidates": o.candidates, "budget_hit": o.budget_hit, "notes": o.notes }))
        }
        "list_locations" => {
            let v = crate::lob::view(&Calc::new(&doc.p, fmt, today));
            Ok(json!({ "locations": v.rows.iter().map(|r| json!({ "id": r.id, "name": r.name, "path": r.path, "depth": r.depth, "parent": r.parent, "qty": r.qty, "unit": r.unit, "from": r.from, "to": r.to, "tasks": r.tasks,
                "start": r.start.map(|t| crate::cal::date_of(t).to_string()), "finish": r.finish.map(inst), "pct": r.pct })).collect::<Vec<_>>(), "codes": v.codes, "trains": v.trains, "settings": v.opts, "tasks_placed": v.placed, "tasks": v.tasks }))
        }
        "line_of_balance" => {
            let mut o = doc.p.locations.opts.clone();
            if let Some(x) = a["level"].as_u64() { o.level = x.min(255) as u8 }
            if let Some(x) = a["group"].as_str() { o.group = x.trim().to_string() }
            if let Some(x) = a["buffer_days"].as_f64() { o.buffer_days = x }
            if let Some(x) = a["buffer_locs"].as_u64() { o.buffer_locs = x.min(10_000) as u32 }
            if let Some(x) = a["one_trade"].as_bool() { o.one_trade = x }
            if let Some(x) = a["gap_days"].as_f64() { o.gap_days = x }
            o.check()?;
            let c = Calc::new(&doc.p, fmt, today);
            let l = crate::lob::lob(&c, &o);
            let day = |t: i64| crate::cal::date_of(t).to_string();
            let mut v = json!({ "level": l.level, "levels": l.levels, "group": l.group, "locations": l.rows.iter().map(|r| &r.path).collect::<Vec<_>>(), "baseline": l.baseline,
                "lines": l.lines.iter().map(|x| json!({ "key": x.key, "name": x.name, "start": day(x.start), "finish": inst(x.finish), "planned_finish": inst(x.plan_finish), "locations": x.cells.len(), "tasks": x.tasks,
                    "total": x.total, "unit": x.unit, "rate_planned": x.rate_plan, "rate_now": x.rate_now, "rate_achieved": x.rate_actual,
                    "order": x.cells.iter().map(|c| json!({ "location": l.rows[c.row].name, "start": day(c.start), "finish": inst(c.finish), "pct": c.pct })).collect::<Vec<_>>() })).collect::<Vec<_>>(),
                "warnings": l.warnings.iter().map(|w| json!({ "kind": w.kind, "text": w.text, "location": l.rows[w.row].path, "date": day(w.at), "value": w.value, "locations": w.count, "uids": w.uids })).collect::<Vec<_>>(),
                "more_warnings": l.more, "tasks_placed": l.tasks, "without_location": l.missing, "above_level": l.above, "without_group": l.ungrouped, "lines_not_shown": l.hidden });
            if let (Some(k), Some(r)) = (s(a, "whatif_line"), a["whatif_rate"].as_f64()) { let w = crate::lob::whatif(&c, &o, k, r)?; v["whatif"] = json!({ "text": w.text, "finish_now": inst(w.finish_now), "finish": inst(w.finish), "days": w.days, "catches_up": w.catches_up.map(|(r, t)| json!({ "location": l.rows[r].name, "date": day(t) })) }) }
            Ok(v)
        }
        "generate_takt" => {
            let zones = crate::takt::zone_ids(&doc.p, &a["zones"])?;
            let id = a["id"].as_u64().unwrap_or(0) as u32;
            let mut t = doc.p.locations.trains.iter().find(|x| x.id == id && id != 0).cloned().unwrap_or_default();
            t.id = id;
            if let Some(n) = s(a, "name") { t.name = n.into() }
            if let Some(x) = a["takt"].as_f64() { t.takt = x }
            if let Some(x) = s(a, "start") { t.start = Some(crate::parse::date_in(x, "%Y-%m-%d").map_err(|_| format!("start is a day like 2026-11-02, not {x}."))?) }
            let old = t.wagons.clone();
            t.wagons = list_of::<crate::takt::Wagon>(&a["wagons"], "wagons")?;
            for w in &mut t.wagons { if w.id == 0 { if let Some(o) = old.iter().find(|o| o.name.eq_ignore_ascii_case(w.name.trim())) { w.id = o.id } } }
            t.zones = zones;
            if a["preview"].as_bool() == Some(true) { return serde_json::to_value(crate::takt::grid(&doc.p, &t)?).map_err(|e| e.to_string()) }
            apply(doc, Op::Takt { train: t, delete: false })?;
            let tr = doc.p.locations.trains.last().cloned().unwrap_or_default();
            let made = doc.p.tasks.iter().filter(|x| x.takt.is_some_and(|k| k.0 == tr.id)).count();
            Ok(json!({ "train": tr.id, "name": tr.name, "tasks": made, "summary": summary(&Calc::new(&doc.p, fmt, today)) }))
        }
        "list_model_objects" => {
            let f = crate::link4d::Filter { kind: s(a, "kind").unwrap_or("").into(), area: s(a, "area").unwrap_or("").into(), linked: s(a, "linked").unwrap_or("").into(), text: s(a, "text").unwrap_or("").into(), limit: a["limit"].as_u64().unwrap_or(200).clamp(1, 5000) as usize, tasks: vec![] };
            let v = crate::link4d::view(&Calc::new(&doc.p, fmt, today), &f);
            if v.file.is_empty() { return Ok(json!({ "model": null, "note": "The plan is not linked to a model: the user chooses one in Schedule › 4D Link.", "rules": v.rules.len() })) }
            Ok(json!({ "model": { "file": v.file, "name": v.name, "hash": v.hash, "read": v.read }, "objects": v.objects, "linked": v.linked, "by_hand": v.by_hand, "by_rule": v.by_rule, "found_by_tag": v.by_tag, "matching": v.matching,
                "list": v.rows.iter().map(|r| json!({ "uid": r.uid, "tag": r.tag, "type": r.ty, "kind": r.kind, "area": r.area, "line": r.line, "tasks": r.tasks.iter().map(|t| json!({ "uid": t.0, "name": t.1, "role": t.2.name() })).collect::<Vec<_>>(), "how": r.how })).collect::<Vec<_>>(),
                "kinds": v.kinds, "areas": v.areas, "rules": v.rules.iter().map(|r| json!({ "id": r.rule.id, "rule": r.text, "task": r.rule.task, "task_name": r.task_name, "role": r.rule.role.name(), "objects": r.objects })).collect::<Vec<_>>(), "changes": v.changes }))
        }
        "link_4d_check" => {
            let c = Calc::new(&doc.p, fmt, today);
            let r = crate::link4d::resolve(&doc.p);
            let mut v = json!({ "checks": crate::link4d::checks(&c, &r) });
            let day = match s(a, "date") { Some(x) => crate::parse::date_in(x, "%Y-%m-%d").map_err(|_| format!("date is a day like 2026-11-02, not {x}."))?, None => doc.p.status.unwrap_or(today) };
            if doc.p.model4d.model.is_some() {
                let pv = crate::link4d::preview(&c, day, a["planned"].as_bool() == Some(true));
                let names = crate::link4d::STATES.map(|x| x.name());
                let counts = |k: &[usize; 5]| Value::Object(names.iter().zip(k).map(|(n, x)| (n.to_string(), json!(x))).collect());
                v["date"] = json!(pv.date); v["planned"] = json!(pv.planned); v["states"] = counts(&pv.counts); v["unlinked"] = json!(pv.unlinked);
                v["by_area_and_kind"] = json!(pv.groups.iter().map(|g| json!({ "area": g.area, "kind": g.kind, "states": counts(&g.counts) })).collect::<Vec<_>>());
                v["in_progress"] = json!(pv.active.iter().map(|x| json!({ "uid": x.uid, "id": x.id, "name": x.name, "pct": x.pct, "objects": x.objects, "critical": x.critical })).collect::<Vec<_>>());
            }
            Ok(v)
        }
        "add_4d_rule" => {
            let task = u(a, "task")?;
            let role: crate::link4d::Role = match s(a, "role") { Some(x) => serde_json::from_value(json!(x.trim().to_lowercase())).map_err(|_| format!("role is build, temporary or remove, not {x}."))?, None => Default::default() };
            let r = crate::link4d::Rule { id: 0, kind: s(a, "kind").unwrap_or("").into(), area: s(a, "area").unwrap_or("").into(), tag: s(a, "tag").unwrap_or("").into(), line: s(a, "line").unwrap_or("").into(), task, role };
            let mut rules = doc.p.model4d.rules.clone();
            let at = a["at"].as_u64().map_or(rules.len(), |k| (k as usize).min(rules.len()));
            rules.insert(at, r);
            apply(doc, Op::Link4dRules { rules })?;
            let res = crate::link4d::resolve(&doc.p);
            let rule = &doc.p.model4d.rules[at];
            Ok(json!({ "id": rule.id, "rule": crate::link4d::rule_text(rule), "at": at, "objects": res.rule_hits[at], "matches_any": res.rule_any[at], "linked": res.of.iter().filter(|x| !x.is_empty()).count(), "objects_in_model": res.of.len() }))
        }
        "level_resources" | "clear_levelling" => {
            let uids: Vec<u32> = uid_list(a, "uids").unwrap_or_default();
            apply(doc, Op::Level { uids, clear: name == "clear_levelling" })?;
            Ok(summary(&Calc::new(&doc.p, fmt, today)))
        }
        "update_progress_from_file" => {
            let path = std::path::PathBuf::from(s(a, "path").ok_or("path is needed (a .xlsx, .xls, .ods or .csv file).")?);
            let (_, rows) = crate::io::table::read_sheet(&path, s(a, "sheet"))?;
            let mut m = crate::progin::guess(&rows);
            if let Some(k) = s(a, "key_by") { m.key_by = k.into() }
            let pv = crate::progin::preview(&doc.p, fmt, today, &rows, &m);
            let apply_it = a["apply"].as_bool() == Some(true) && !pv.cells.is_empty();
            if apply_it { apply(doc, Op::Cells { cells: pv.cells.clone() })? }
            let head = rows.get(m.header).cloned().unwrap_or_default();
            let read: Vec<Value> = m.cols.iter().enumerate().filter(|(_, f)| !f.is_empty()).map(|(c, f)| json!({ "column": head.get(c), "field": f })).collect();
            Ok(json!({ "applied": apply_it, "key_column": head.get(m.key), "key_by": m.key_by, "columns_read": read, "rows": pv.rows, "matched": pv.matched,
                "tasks_to_update": pv.cells.iter().map(|c| c.0).collect::<std::collections::BTreeSet<_>>().len(), "changes": pv.changes.iter().take(200).collect::<Vec<_>>(),
                "not_in_plan": pv.missing, "summaries_left_out": pv.summaries, "problems": pv.errors }))
        }
        "update_project" => {
            let d = parse::date_in(s(a, "through").ok_or("through is needed (YYYY-MM-DD).")?, fmt)?;
            apply(doc, Op::UpdateProject { through: d.to_string(), reschedule: a["reschedule"].as_bool() == Some(true) })?;
            Ok(summary(&Calc::new(&doc.p, fmt, today)))
        }
        "mark_on_track" => {
            if doc.p.status.is_none() { return Err("Set the status date first (set_status_date).".into()) }
            let uids = uid_list(a, "uids")?;
            apply(doc, Op::MarkOnTrack { uids: uids.clone() })?;
            Ok(json!({ "tasks": uids.len() }))
        }
        "split_task" => {
            let uid = u(a, "uid")?;
            let m = |k: &str| -> Result<i64, String> { parse::dur(s(a, k).ok_or_else(|| format!("{k} is needed, like 2d."))?, doc.p.day_min).map(|x| x.0) };
            apply(doc, Op::Split { uid, after: m("after")?, gap: m("gap")? })?;
            Ok(json!({ "split": uid }))
        }
        "save_interim" => {
            let n = a["n"].as_u64().filter(|n| (1..=10).contains(n)).ok_or("n is from 1 to 10.")? as u8;
            apply(doc, Op::Interim { n })?;
            Ok(json!({ "saved_as": format!("Start{n} and Finish{n}") }))
        }
        "list_constraint_log" => Ok(json!(doc.p.log.iter().map(|x| json!({ "id": x.id, "uid": x.uid, "task": doc.p.idx(x.uid).map(|i| doc.p.tasks[i].name.clone()), "kind": x.kind, "text": x.text,
            "owner": x.owner, "need": x.need.map(|d| d.to_string()), "status": x.status })).collect::<Vec<_>>())),
        "set_constraint_log_item" => {
            let id = a["id"].as_u64().unwrap_or(0) as u32;
            let old = doc.p.log.iter().find(|x| x.id == id).cloned();
            if id != 0 && old.is_none() { return Err("No entry with that id; see list_constraint_log.".into()) }
            if a["remove"].as_bool() == Some(true) { if id == 0 { return Err("id is needed to remove an entry.".into()) } apply(doc, Op::Log { id, item: None })?; return Ok(json!({ "removed": id })) }
            let mut x = old.unwrap_or_default();
            if let Some(v) = a["uid"].as_u64() { x.uid = v as u32 }
            for k in ["kind", "text", "owner", "status"] { if let Some(v) = a.get(k).filter(|v| !v.is_null()).map(txt) { match k { "kind" => x.kind = v, "text" => x.text = v, "owner" => x.owner = v, _ => x.status = v } } }
            if let Some(v) = a.get("need").map(txt) { x.need = if v.trim().is_empty() { None } else { Some(parse::date_in(&v, fmt)?) } }
            apply(doc, Op::Log { id, item: Some(x) })?;
            Ok(json!({ "entry": if id == 0 { doc.p.log.iter().map(|x| x.id).max().unwrap_or(0) } else { id } }))
        }
        "resource_usage" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            let unit = if s(a, "unit") == Some("week") { "week" } else { "month" };
            let r1 = |x: f64| (x * 10.0).round() / 10.0;
            if s(a, "by") == Some("trade") {
                let m = progress::manpower(&c, unit);
                return Ok(json!({ "unit": "people", "periods": m.buckets.iter().map(|d| crate::delay::date(*d)).collect::<Vec<_>>(),
                    "trades": m.trades.iter().map(|t| json!({ "trade": t.name, "planned": t.planned.iter().map(|x| r1(*x)).collect::<Vec<_>>(), "forecast": t.forecast.iter().map(|x| x.map(r1)).collect::<Vec<_>>() })).collect::<Vec<_>>() }))
            }
            let g = report::usage(&c, if s(a, "by") == Some("task") { "task" } else { "resource" }, if s(a, "what") == Some("cost") { "cost" } else { "work" }, unit);
            Ok(json!({ "unit": g.unit, "periods": g.buckets.iter().map(|d| crate::delay::date(*d)).collect::<Vec<_>>(),
                "rows": g.rows.iter().take(300).map(|r| json!({ "name": r.name, "total": r1(r.total), "values": r.vals.iter().map(|x| r1(*x)).collect::<Vec<_>>(), "over": r.over.iter().any(|x| *x) })).collect::<Vec<_>>() }))
        }
        "contract_status" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            let k = &doc.p.contract;
            Ok(json!({ "number": k.number, "status": crate::contract::status(&c), "variations": k.variations, "notices": k.notices, "guarantees": k.guarantees, "invoices": k.invoices,
                "obligations": k.obligations, "notice_kinds": k.notice_kinds }))
        }
        "set_contract" => {
            let f = json!({ "number": a.get("number"), "value": a.get("value"), "warn_days": a.get("warn_days"), "notice_kinds": a.get("notice_kinds"), "expiry_warn": a.get("expiry_warn"), "invoice_terms": a.get("invoice_terms") });
            let f = Value::Object(f.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !v.is_null()).collect());
            if f.as_object().is_none_or(|m| m.is_empty()) { return Err("Give number, value, warn_days, notice_kinds, expiry_warn or invoice_terms.".into()) }
            let c = patch(&doc.p.contract, &f, &["dates", "payments", "variations", "notices", "guarantees", "invoices", "obligations"])?;
            apply(doc, Op::Contract { c: Box::new(c) })?;
            Ok(json!({ "number": doc.p.contract.number, "value": doc.p.contract.value }))
        }
        "set_contract_date" | "set_payment" | "set_vendor_document" | "log_submission" | "set_order" | "set_variation" | "set_notice" | "set_guarantee" | "set_invoice" | "set_obligation" => {
            let id = a["id"].as_u64().unwrap_or(0) as u32;
            let remove = a["remove"].as_bool() == Some(true);
            let f = &a["fields"];
            let p = &doc.p;
            let task_ok = |v: &Value, k: &str| -> Result<(), String> { match v[k].as_u64() { Some(u) if u > 0 && p.idx(u as u32).is_none() => Err(format!("No task with uid {u}.")), _ => Ok(()) } };
            for k in ["task", "need"] { task_ok(f, k)? }
            fn put<T: serde::Serialize + serde::de::DeserializeOwned + Default + Clone>(list: &mut Vec<T>, id: u32, idof: impl Fn(&T) -> u32, f: &Value, remove: bool) -> Result<(), String> {
                let k = list.iter().position(|x| idof(x) == id);
                if id != 0 && k.is_none() { return Err("No entry with that id.".into()) }
                match (k, remove) {
                    (Some(k), true) => { list.remove(k); }
                    (None, true) => return Err("id is needed to remove an entry.".into()),
                    (Some(k), false) => list[k] = patch(&list[k], f, &["id"])?,
                    (None, false) => list.push(patch(&T::default(), f, &["id"])?),
                }
                Ok(())
            }
            let op = match name {
                "set_contract_date" | "set_payment" | "set_variation" | "set_notice" | "set_guarantee" | "set_invoice" | "set_obligation" => {
                    let mut c = p.contract.clone();
                    if name == "set_invoice" && f["payment"].as_u64().is_some_and(|x| x > 0 && !c.payments.iter().any(|y| u64::from(y.id) == x)) { return Err("No payment milestone with that id (see contract_status).".into()) }
                    match name {
                        "set_payment" => put(&mut c.payments, id, |x| x.id, f, remove)?,
                        "set_variation" => put(&mut c.variations, id, |x| x.id, f, remove)?,
                        "set_notice" => put(&mut c.notices, id, |x| x.id, f, remove)?,
                        "set_guarantee" => put(&mut c.guarantees, id, |x| x.id, f, remove)?,
                        "set_invoice" => put(&mut c.invoices, id, |x| x.id, f, remove)?,
                        "set_obligation" => put(&mut c.obligations, id, |x| x.id, f, remove)?,
                        _ => put(&mut c.dates, id, |x| x.id, f, remove)?,
                    }
                    Op::Contract { c: Box::new(c) }
                }
                "set_vendor_document" | "log_submission" => {
                    let mut r = p.documents.clone();
                    if name == "log_submission" {
                        let doc_id = f["doc"].as_u64().map(|d| d as u32).or_else(|| r.log.iter().find(|x| x.id == id).map(|x| x.doc));
                        if !doc_id.is_some_and(|d| r.docs.iter().any(|x| x.id == d)) { return Err("doc is needed: a document id from document_register.".into()) }
                        put(&mut r.log, id, |x| x.id, f, remove)?
                    } else { put(&mut r.docs, id, |x| x.id, f, remove)? }
                    Op::Documents { r: Box::new(r) }
                }
                _ => { let mut r = p.procurement.clone(); put(&mut r.items, id, |x| x.id, f, remove)?; Op::Procurement { r: Box::new(r) } }
            };
            apply(doc, op)?;
            let p = &doc.p;
            let k = &p.contract;
            let last = match name { "set_contract_date" => k.dates.last().map(|x| x.id), "set_payment" => k.payments.last().map(|x| x.id),
                "set_variation" => k.variations.last().map(|x| x.id), "set_notice" => k.notices.last().map(|x| x.id), "set_guarantee" => k.guarantees.last().map(|x| x.id),
                "set_invoice" => k.invoices.last().map(|x| x.id), "set_obligation" => k.obligations.last().map(|x| x.id),
                "set_vendor_document" => p.documents.docs.last().map(|x| x.id), "log_submission" => p.documents.log.last().map(|x| x.id), _ => p.procurement.items.last().map(|x| x.id) };
            Ok(json!({ if remove { "removed" } else { "id" }: if id == 0 { last.unwrap_or(0) } else { id } }))
        }
        "log_submissions" | "log_returns" => {
            let mut r = doc.p.documents.clone();
            let ids = pick(&a["docs"], |k| r.docs.iter().find(|d| matches!(k, Pick::Id(i) if d.id == *i) || matches!(k, Pick::Text(t) if d.number.eq_ignore_ascii_case(t))).map(|d| d.id))?;
            let date = |k: &str| -> Result<NaiveDate, String> { Ok(s(a, k).map(|x| parse::date_in(x, fmt)).transpose()?.unwrap_or(today)) };
            let mut done = vec![];
            if name == "log_submissions" {
                let tr = s(a, "transmittal").map(String::from).unwrap_or_else(|| crate::docreg::next_transmittal(&r));
                let sent = date("sent")?;
                for id in ids {
                    let Some(d) = r.docs.iter().find(|d| d.id == id).cloned() else { continue };
                    let mut x = crate::docreg::next_sub(&r, &d, sent);
                    x.transmittal = tr.clone();
                    if let Some(v) = s(a, "rev") { x.rev = v.into() }
                    if let Some(v) = s(a, "purpose") { x.purpose = v.into() }
                    done.push(json!({ "document": d.number, "rev": x.rev, "purpose": x.purpose }));
                    r.log.push(x);
                }
                if done.is_empty() { return Err("No document to log.".into()) }
                apply(doc, Op::Documents { r: Box::new(r) })?;
                return Ok(json!({ "transmittal": tr, "logged": done }));
            }
            let code = s(a, "code").ok_or("code is needed (a return code of the register).")?.to_string();
            if !r.codes.is_empty() && !r.codes.iter().any(|c| c.code == code) { return Err(format!("{code} is not one of the register's return codes: {}.", r.codes.iter().map(|c| c.code.as_str()).collect::<Vec<_>>().join(", "))) }
            let ret = date("returned")?;
            for id in ids {
                let number = r.docs.iter().find(|d| d.id == id).map(|d| d.number.clone()).unwrap_or_default();
                match r.log.iter_mut().rev().find(|x| x.doc == id && x.returned.is_none() && x.sent.is_some()) {
                    Some(x) => {
                        x.returned = Some(ret); x.code = code.clone();
                        if let Some(v) = s(a, "ret_transmittal") { x.ret_transmittal = v.into() }
                        if let Some(v) = s(a, "crs") { x.crs = v.into() }
                        done.push(json!({ "document": number, "rev": x.rev, "code": code }));
                    }
                    None => done.push(json!({ "document": number, "skipped": "nothing with the client" })),
                }
            }
            if !done.iter().any(|x| x.get("code").is_some()) { return Err("None of these documents is with the client.".into()) }
            apply(doc, Op::Documents { r: Box::new(r) })?;
            Ok(json!({ "returned": done }))
        }
        "record_milestone" => {
            let mut r = doc.p.procurement.clone();
            let ids = pick(&a["orders"], |k| r.items.iter().find(|x| matches!(k, Pick::Id(i) if x.id == *i) || matches!(k, Pick::Text(t) if x.tag.eq_ignore_ascii_case(t) || x.name.eq_ignore_ascii_case(t))).map(|x| x.id))?;
            let date = Some(s(a, "date").map(|x| parse::date_in(x, fmt)).transpose()?.unwrap_or(today));
            let fixed = a["milestone"].as_u64().map(|m| m.min(4) as usize);
            let mut done = vec![];
            for it in r.items.iter_mut().filter(|x| ids.contains(&x.id)) {
                let Some(k) = fixed.or_else(|| it.actual.iter().position(|d| d.is_none())) else { continue };
                it.actual[k] = date;
                if k >= 3 { it.mfg_pct = 100.0 }
                let ms = ["RFQ", "PO", "Manufacturing start", "Inspection release", "Delivery"][k];
                done.push(json!({ "order": if it.tag.is_empty() { &it.name } else { &it.tag }, "milestone": ms }));
            }
            if done.is_empty() { return Err("These orders have every milestone recorded.".into()) }
            apply(doc, Op::Procurement { r: Box::new(r) })?;
            Ok(json!({ "recorded": done }))
        }
        "workload" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            Ok(json!(crate::workload::workload(&c, if s(a, "unit") == Some("month") { "month" } else { "week" })))
        }
        "get_timesheet" | "book_hours" => {
            let person = match &a["person"] {
                Value::Null => None,
                v => { let x = txt(v); Some(doc.p.resources.iter().find(|r| r.uid.to_string() == x.trim() || r.name.eq_ignore_ascii_case(x.trim())).ok_or_else(|| format!("No person called {x}."))?.uid) }
            };
            if name == "book_hours" {
                let res = person.ok_or("person is needed.")?;
                let cells = a["entries"].as_array().filter(|v| !v.is_empty()).ok_or("entries is needed: a list of {uid, date, hours}.")?.iter().map(|e| {
                    let date = parse::date_in(e["date"].as_str().unwrap_or(""), fmt)?;
                    Ok((res, e["uid"].as_u64().ok_or("Each entry needs a task uid.")? as u32, date, e["hours"].as_f64().or_else(|| e["hours"].as_str().and_then(|x| x.parse().ok())).ok_or("Each entry needs hours.")?))
                }).collect::<Result<Vec<_>, String>>()?;
                apply(doc, Op::Hours { cells, add: a["add_assignment"].as_bool().unwrap_or(false) })?;
            }
            let day = match s(a, "week") { Some(x) => parse::date_in(x, fmt)?, None => a["entries"][0]["date"].as_str().and_then(|x| parse::date_in(x, fmt).ok()).or(doc.p.status).unwrap_or(today) };
            let sc = crate::sched::schedule(&doc.p)?;
            Ok(json!(crate::timesheet::week(&doc.p, &sc, day, person, s(a, "show").unwrap_or("assigned"))))
        }
        "get_budget" => {
            let c = Calc::new(&doc.p, fmt, today);
            let mut o = json!(crate::budget::view(&c));
            if let Some(m) = o.as_object_mut() { m.remove("changes"); }
            let f = crate::budget::funding_view(&c, if s(a, "unit") == Some("week") { "week" } else { "month" });
            let day = |d: i64| crate::cal::date_of(d * crate::cal::DAY).to_string();
            o["funding"] = json!({ "unit": f.unit, "total_funds": f.total_funds, "total_planned": f.total_planned, "total_forecast": f.total_forecast, "first_short": f.first_short.map(day), "periods_short": f.periods_short, "max_gap": f.max_gap,
                "sources": f.sources.iter().zip(&f.source_totals).map(|(x, t)| json!({ "name": x.name, "total": t, "tranches": x.tranches })).collect::<Vec<_>>(),
                "periods": (0..f.buckets.len()).map(|j| json!({ "end": day(f.ends[j]), "funds": f.funds[j], "planned": f.planned[j], "forecast": f.forecast[j], "short": f.short[j] })).collect::<Vec<_>>() });
            o["currency"] = json!(doc.p.currency.code);
            Ok(o)
        }
        "list_budget_changes" | "add_budget_change" => {
            if name == "add_budget_change" {
                let line = |k: &str| -> Result<u32, String> {
                    match &a[k] {
                        Value::Null => Ok(0),
                        Value::Number(n) => n.as_u64().map(|x| x as u32).filter(|&u| doc.p.idx(u).is_some()).ok_or_else(|| format!("No task with uid {n}.")),
                        v => { let x = txt(v); if x.trim().is_empty() { Ok(0) } else { crate::budget::find_line(&doc.p, &x).ok_or_else(|| format!("No account called {x}: give an Activity ID, a WBS number, a name, contingency or reserve.")) } }
                    }
                };
                let c = crate::budget::Change {
                    title: s(a, "title").ok_or("title is needed.")?.into(), amount: a["amount"].as_f64().or_else(|| a["amount"].as_str().and_then(|x| x.replace(',', "").parse().ok())).ok_or("amount is needed.")?,
                    to: line("to")?, from: line("from")?, reason: s(a, "reason").unwrap_or("").into(), number: s(a, "number").unwrap_or("").into(), by: s(a, "by").unwrap_or("").into(),
                    date: Some(match s(a, "date") { Some(x) => parse::date_in(x, fmt)?, None => today }), tasks: a["tasks"].as_array().map(|v| v.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect()).unwrap_or_default(),
                    variation: a["variation"].as_u64().unwrap_or(0) as u32, ..Default::default()
                };
                apply(doc, Op::BudgetChange(c))?;
            }
            let want = s(a, "status").map(str::to_lowercase);
            let log = crate::budget::log(&doc.p);
            let v: Vec<&crate::budget::ChangeRow> = if name == "add_budget_change" { log.last().into_iter().collect() } else { log.iter().filter(|x| want.as_ref().is_none_or(|w| x.c.status.to_lowercase() == *w)).collect() };
            Ok(json!(v))
        }
        "list_issues" => {
            let v = crate::issues::view(&Calc::new(&doc.p, fmt, today));
            let f = |k: &str| s(a, k).map(str::to_lowercase);
            let (st, sv, ow) = (f("status"), f("severity"), f("owner"));
            let items: Vec<&crate::issues::IssueRow> = v.issues.iter().filter(|r| st.as_ref().is_none_or(|w| r.issue.status.to_lowercase() == *w) && sv.as_ref().is_none_or(|w| r.issue.severity.to_lowercase() == *w) && ow.as_ref().is_none_or(|w| r.issue.owner.to_lowercase() == *w)).collect();
            Ok(json!({ "day": v.day, "counts": { "open": v.counts[0], "in_progress": v.counts[1], "resolved": v.counts[2], "closed": v.counts[3] }, "open_by_severity": { "high": v.open_by[2], "medium": v.open_by[1], "low": v.open_by[0] }, "issues": items,
                "rules": v.rules.iter().map(|r| json!({ "id": r.rule.id, "name": r.title, "metric": r.rule.metric, "op": r.rule.op, "limit": r.rule.limit, "unit": r.unit, "on": r.rule.on, "severity": r.rule.severity, "owner": r.rule.owner, "wbs": r.wbs_name, "filter": r.rule.filter, "breaches": r.breaches, "problem": r.problem })).collect::<Vec<_>>() }))
        }
        "check_thresholds" => Ok(json!(crate::issues::preview(&Calc::new(&doc.p, fmt, today), Some(today)))),
        "add_issue" | "add_issue_note" => {
            if name == "add_issue" {
                let uid = a["uid"].as_u64().map(|u| u as u32);
                let x = crate::issues::Issue { title: s(a, "title").ok_or("title is needed.")?.into(), number: s(a, "number").unwrap_or("").into(), severity: s(a, "severity").unwrap_or("Medium").into(), owner: s(a, "owner").unwrap_or("").into(),
                    due: s(a, "due").map(|x| parse::date_in(x, fmt)).transpose()?, subject: uid.map_or(String::new(), |u| format!("t:{u}")),
                    notes: s(a, "note").map(|t| vec![crate::issues::Note { text: t.into(), ..Default::default() }]).unwrap_or_default(), ..Default::default() };
                apply(doc, Op::IssuePut { issue: x, on: Some(doc.p.status.unwrap_or(today)) })?;
                return Ok(json!(doc.p.issues.items.last()));
            }
            let k = s(a, "issue").or_else(|| a["issue"].as_u64().map(|_| "")).ok_or("issue is needed.")?;
            let id = a["issue"].as_u64().map(|x| x as u32).or_else(|| k.parse::<u32>().ok()).or_else(|| doc.p.issues.items.iter().find(|x| x.number.eq_ignore_ascii_case(k.trim())).map(|x| x.id)).ok_or_else(|| format!("No issue {k}."))?;
            apply(doc, Op::IssueNote { id, text: s(a, "text").ok_or("text is needed.")?.into(), by: s(a, "by").unwrap_or("AI assistant").into(), on: Some(today) })?;
            Ok(json!(doc.p.issues.get(id)))
        }
        "role_candidates" | "assign_role" => {
            let ids: Vec<u32> = a["uids"].as_array().map(|v| v.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect()).unwrap_or_default();
            let role = a["role"].as_u64().ok_or("role (a resource uid) is needed.")? as u32;
            if name == "assign_role" {
                apply(doc, Op::RoleAssign { role, person: a["person"].as_u64().ok_or("person (a resource uid) is needed.")? as u32, uids: ids.clone() })?;
            }
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            Ok(json!(crate::roles::candidates(&c, role, if name == "assign_role" { &[] } else { &ids })?))
        }
        "move_work" => {
            let uid = a["uid"].as_u64().ok_or("uid is needed.")? as u32;
            let i = doc.p.idx(uid).ok_or("No task with that uid.")?;
            let from = a["from"].as_u64().map(|x| x as u32).or_else(|| (doc.p.tasks[i].res.len() == 1).then(|| doc.p.tasks[i].res[0].res)).unwrap_or(0);
            let start = match s(a, "start") { Some(x) => parse::date_in(x, fmt)?.format("%Y-%m-%d").to_string(), None => String::new() };
            apply(doc, Op::WorkMove { uid, from, to: a["to"].as_u64().unwrap_or(0) as u32, start })?;
            Ok(json!({ "task": uid, "res": Calc::new(&doc.p, fmt, today).text(i, "res") }))
        }
        "milestones" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            Ok(json!(crate::milestones::list(&c, a["baseline"].as_u64().unwrap_or(0).min(10) as u8, 5)))
        }
        "task_board" => {
            let mut p = doc.p.clone();
            let f = json!({ "kind": a.get("kind"), "by": a.get("by"), "lanes": a.get("lanes"), "weeks": a.get("weeks") });
            let f = Value::Object(f.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !v.is_null()).collect());
            p.board = patch(&p.board, &f, &["wip", "blocked"])?;
            let c = Calc::new(&p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            Ok(json!(crate::board::board(&c)))
        }
        "set_board" => {
            let f = json!({ "kind": a.get("kind"), "by": a.get("by"), "lanes": a.get("lanes"), "weeks": a.get("weeks"), "wip": a.get("wip") });
            let f = Value::Object(f.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !v.is_null()).collect());
            if f.as_object().is_none_or(|m| m.is_empty()) { return Err("Give kind, by, lanes, weeks or wip.".into()) }
            let b = patch(&doc.p.board, &f, &["blocked"])?;
            apply(doc, Op::Board { b })?;
            Ok(json!(doc.p.board))
        }
        "move_card" => {
            let id = a["id"].as_u64().ok_or("id is needed (from task_board).")? as u32;
            let to = s(a, "to").ok_or("to is needed: a column key from task_board.")?;
            let kind = s(a, "kind").unwrap_or(if doc.p.board.kind.is_empty() { "tasks" } else { doc.p.board.kind.as_str() }).to_string();
            let date = match s(a, "date") { Some(x) => parse::date_in(x, fmt)?, None => today };
            apply(doc, Op::BoardMove { kind: kind.clone(), id, to: to.into(), date: date.format("%Y-%m-%d").to_string(), reason: s(a, "reason").unwrap_or("").into() })?;
            let mut p2 = doc.p.clone();
            p2.board.kind = kind;
            let o = crate::board::board(&Calc::new(&p2, fmt, today));
            Ok(json!({ "card": o.cards.iter().find(|k| k.id == id) }))
        }
        "register_card" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            let key = &a["key"];
            let hit = |id: u32, texts: &[&str]| key.as_u64() == Some(u64::from(id)) || key.as_str().is_some_and(|k| texts.iter().any(|t| t.eq_ignore_ascii_case(k.trim())));
            if s(a, "register") == Some("procurement") {
                let r = &doc.p.procurement;
                let k = r.items.iter().position(|x| hit(x.id, &[&x.tag, &x.name])).ok_or("No order with that id or item number.")?;
                let o = crate::procure::status(&c);
                return Ok(json!({ "order": r.items[k], "status": o.items.get(k) }));
            }
            let r = &doc.p.documents;
            let k = r.docs.iter().position(|x| hit(x.id, &[&x.number])).ok_or("No document with that id or number.")?;
            let o = crate::docreg::status(&c);
            Ok(json!({ "document": r.docs[k], "status": o.docs.get(k), "submissions": r.log.iter().filter(|x| x.doc == r.docs[k].id).collect::<Vec<_>>() }))
        }
        "set_register_settings" => {
            let f = json!({ "lists": a.get("lists"), "columns": a.get("columns"), "words": a.get("words") });
            let f = Value::Object(f.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !v.is_null()).collect());
            if f.as_object().is_none_or(|m| m.is_empty()) { return Err("Give lists, columns or words.".into()) }
            match s(a, "register") {
                Some("procurement") => { let r = patch(&doc.p.procurement, &f, &["items"])?; apply(doc, Op::Procurement { r: Box::new(r) })?; let r = &doc.p.procurement; Ok(json!({ "lists": r.lists, "columns": r.columns, "words": r.words })) }
                Some("documents") => { let r = patch(&doc.p.documents, &f, &["docs", "log"])?; apply(doc, Op::Documents { r: Box::new(r) })?; let r = &doc.p.documents; Ok(json!({ "lists": r.lists, "columns": r.columns, "words": r.words })) }
                _ => Err("register is documents or procurement.".into()),
            }
        }
        "log_expediting" => {
            let id = a["id"].as_u64().ok_or("id is needed (an order id from procurement_status).")? as u32;
            let mut r = doc.p.procurement.clone();
            let it = r.items.iter_mut().find(|x| x.id == id).ok_or("No order with that id.")?;
            let date = Some(s(a, "date").map(|x| parse::date_in(x, fmt)).transpose()?.unwrap_or(today));
            it.log.push(Expedite { date, note: s(a, "note").ok_or("note is needed.")?.into(), by: s(a, "by").unwrap_or("").into() });
            apply(doc, Op::Procurement { r: Box::new(r) })?;
            Ok(json!({ "order": id }))
        }
        "document_register" | "procurement_status" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            let mut v = if name == "document_register" { json!({ "documents": doc.p.documents.docs, "status": crate::docreg::status(&c) }) } else { json!({ "orders": doc.p.procurement.items, "status": crate::procure::status(&c) }) };
            if let Some(m) = v["status"].as_object_mut() { m.remove("weekly"); m.remove("monthly"); }
            Ok(v)
        }
        "list_baselines" => {
            let p = &doc.p;
            Ok(json!((0..=10u8).filter_map(|n| {
                let b: Vec<&Baseline> = p.tasks.iter().filter_map(|t| t.bls.get(&n)).collect();
                (!b.is_empty()).then(|| json!({ "n": n, "tasks": b.len(), "finish": inst(b.iter().map(|x| x.finish).max().unwrap_or(0)) }))
            }).collect::<Vec<_>>()))
        }
        "baseline_variance" => {
            let c = Calc::new(&doc.p, fmt, today);
            if let Some(e) = &c.error { return Err(e.clone()) }
            let n = a["n"].as_u64().unwrap_or(0).min(10) as u8;
            let day = crate::cal::DAY as f64;
            let mut rows: Vec<(f64, Value)> = (0..doc.p.tasks.len()).filter(|&i| !c.s.summary[i] && !c.s.off[i]).filter_map(|i| {
                let (t, b) = (&doc.p.tasks[i], doc.p.tasks[i].bls.get(&n)?);
                let (sv, fv) = ((c.s.es[i] - b.start) as f64 / day, (c.s.ef[i] - b.finish) as f64 / day);
                Some((fv, json!({ "uid": t.uid, "id": i + 1, "name": t.name, "baseline_start": crate::cal::date_of(b.start).to_string(), "start": crate::cal::date_of(c.s.es[i]).to_string(), "start_var_days": (sv * 10.0).round() / 10.0,
                    "baseline_finish": inst(b.finish), "finish": inst(c.s.ef[i]), "finish_var_days": (fv * 10.0).round() / 10.0 })))
            }).collect();
            if rows.is_empty() { return Err(format!("Baseline {n} is not set; see list_baselines.")) }
            rows.sort_by(|x, y| y.0.total_cmp(&x.0));
            let lim = a["limit"].as_u64().unwrap_or(50).clamp(1, 500) as usize;
            Ok(json!({ "baseline": n, "tasks": rows.len(), "late": rows.iter().filter(|r| r.0 > 0.0).count(), "rows": rows.into_iter().take(lim).map(|r| r.1).collect::<Vec<_>>() }))
        }
        "clear_baseline" => {
            let n = a["n"].as_u64().filter(|n| *n <= 10).ok_or("n is from 0 to 10.")? as u8;
            apply(doc, Op::Baseline { uids: uid_list(a, "uids").unwrap_or_default(), clear: true, n })?;
            Ok(json!({ "cleared": n }))
        }
        "add_sheet" => {
            let n = s(a, "name").ok_or("name is needed.")?.trim().to_string();
            let cells = a["cells"].as_object().map(|m| m.iter().map(|(c, v)| (c.to_uppercase(), txt(v))).filter(|x| !x.1.is_empty()).collect()).unwrap_or_default();
            apply(doc, Op::Batch(vec![Op::Sheet { k: None, sheet: Some(SheetData { name: n.clone(), ..Default::default() }) }, Op::SheetCells { k: doc.p.sheets.len(), cells, fmt: None }]))?;
            Ok(json!({ "sheet": n }))
        }
        "rename_sheet" => {
            let k = sheet_k(&doc.p, a)?;
            let mut sh = doc.p.sheets[k].clone();
            sh.name = s(a, "to").ok_or("to is needed (the new name).")?.trim().into();
            apply(doc, Op::Sheet { k: Some(k), sheet: Some(sh) })?;
            Ok(json!({ "sheet": doc.p.sheets[k].name }))
        }
        "delete_sheet" => {
            let k = sheet_k(&doc.p, a)?;
            let n = doc.p.sheets[k].name.clone();
            apply(doc, Op::Sheet { k: Some(k), sheet: None })?;
            Ok(json!({ "deleted": n }))
        }
        "format_sheet_cells" => {
            let k = sheet_k(&doc.p, a)?;
            let mut ops = vec![];
            if let Some(r) = s(a, "range") {
                let sh = &doc.p.sheets[k];
                ops.push(Op::SheetStyle { k, cells: cells_of(r)?.into_iter().map(|c| { let v = restyle(sh.style.get(&c).map_or("", |x| x.as_str()), &a["style"]); v.map(|v| (c, v)) }).collect::<Result<_, _>>()? });
            }
            if let Some(w) = a["widths"].as_object() {
                let mut sh = doc.p.sheets[k].clone();
                for (c, v) in w {
                    let col = cells_of(&format!("{c}1"))?.first().cloned().ok_or("A column is a letter like B.")?;
                    let i = col.trim_end_matches('1').chars().fold(0u32, |n, ch| n * 26 + (ch as u32 - 64)) - 1;
                    sh.widths.insert(i, v.as_u64().filter(|x| (8..=2000).contains(x)).ok_or("A width is in px, from 8 to 2000.")? as u16);
                }
                ops.push(Op::Sheet { k: Some(k), sheet: Some(sh) });
            }
            if ops.is_empty() { return Err("Give a range with a style, or widths.".into()) }
            apply(doc, Op::Batch(ops))?;
            Ok(json!({ "sheet": doc.p.sheets[k].name }))
        }
        "set_number_format" => {
            let k = sheet_k(&doc.p, a)?;
            let cells = cells_of(s(a, "range").ok_or("range is needed, like B2:B20.")?)?.into_iter().map(|c| (c, String::new())).collect();
            apply(doc, Op::SheetCells { k, cells, fmt: Some(a.get("format").map(txt).unwrap_or_default().trim().into()) })?;
            Ok(json!({ "sheet": doc.p.sheets[k].name }))
        }
        "define_name" => {
            let n = s(a, "name").ok_or("name is needed.")?.trim().to_string();
            let mut names = doc.p.names.clone();
            let f = a.get("formula").map(txt).unwrap_or_default().trim().to_string();
            let at = names.iter().position(|x| x.name.eq_ignore_ascii_case(&n));
            match (at, f.is_empty()) {
                (Some(i), true) => { names.remove(i); }
                (None, true) => return Err(format!("No name {n} to remove.")),
                (Some(i), false) => { names[i].formula = f; if let Some(c) = s(a, "comment") { names[i].comment = c.into() } }
                (None, false) => names.push(DefName { name: n.clone(), formula: f, comment: s(a, "comment").unwrap_or("").into(), sheet: String::new() }),
            }
            apply(doc, Op::Names { names })?;
            Ok(json!({ "names": doc.p.names.len() }))
        }
        "format_tasks" => {
            let key = s(a, "column").unwrap_or("*").to_string();
            let cells = uid_list(a, "uids")?.into_iter().map(|uid| {
                let i = doc.p.idx(uid).ok_or_else(|| format!("No task with uid {uid}."))?;
                let old = doc.p.tasks[i].style.get(&key).and_then(Value::as_str).unwrap_or("");
                Ok((uid, key.clone(), restyle(old, &a["style"])?))
            }).collect::<Result<Vec<_>, String>>()?;
            apply(doc, Op::Style { cells })?;
            Ok(json!({ "tasks": uid_list(a, "uids")?.len() }))
        }
        "list_dashboards" => Ok(json!(doc.p.ui["dashboards"].as_array().into_iter().flatten().map(|d| json!({ "name": d["name"],
            "tiles": d["tiles"].as_array().into_iter().flatten().map(|t| json!({ "kind": t["kind"], "title": t["title"], "formula": t["formula"], "plan": t["plan"], "src": t["src"] })).collect::<Vec<_>>() })).collect::<Vec<_>>())),
        "add_dashboard" | "delete_dashboard" => {
            let n = s(a, "name").ok_or("name is needed.")?.trim().to_string();
            let mut list: Vec<Value> = doc.p.ui["dashboards"].as_array().cloned().unwrap_or_default();
            let had = list.len();
            list.retain(|d| !d["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(&n)));
            if name == "delete_dashboard" {
                if list.len() == had { return Err(format!("No dashboard called {n}.")) }
            } else {
                const KINDS: [&str; 7] = ["number", "ring", "chart", "table", "countries", "text", "image"];
                let tiles = a["tiles"].as_array().filter(|v| !v.is_empty() && v.len() <= 60).ok_or("tiles is needed: 1 to 60 tiles.")?.iter().enumerate().map(|(k, t)| {
                    let kind = t["kind"].as_str().filter(|x| KINDS.contains(x)).ok_or("Each tile has a kind: number, ring, chart, table, countries, text or image.")?;
                    let w = t["size"].as_u64().filter(|w| [3, 4, 6, 8, 12].contains(w)).unwrap_or(if matches!(kind, "chart" | "table") { 6 } else { 3 });
                    let mut o = json!({ "id": format!("ai{}{k}", doc.p.next_uid), "kind": kind, "title": t["title"].as_str().unwrap_or(""), "w": w, "h": if matches!(kind, "chart" | "table") { 2 } else { 1 } });
                    for f in ["formula", "fmt", "sub", "plan", "src", "chart", "text"] { if let Some(x) = t[f].as_str() { o[f] = json!(x) } }
                    if let Some(x) = t["opt"].as_u64().filter(|x| (1..=12).contains(x)) { o["opt"] = json!(x) }
                    Ok(o)
                }).collect::<Result<Vec<_>, String>>()?;
                list.push(json!({ "name": n, "tiles": tiles }));
            }
            apply(doc, Op::Ui { key: "dashboards".into(), value: json!(list) })?;
            Ok(json!({ "dashboards": list.len() }))
        }
        "task_path" => {
            let i = doc.p.idx(u(a, "uid")?).ok_or("No task with that uid.")?;
            let sc = crate::sched::schedule(&doc.p)?;
            let path = crate::sched::task_path(&sc, i);
            let list = |k: u8| (0..path.len()).filter(|&j| path[j] == k).map(|j| json!({ "uid": doc.p.tasks[j].uid, "id": j + 1, "name": doc.p.tasks[j].name })).collect::<Vec<_>>();
            Ok(json!({ "task": doc.p.tasks[i].name, "driving_predecessors": list(2), "predecessors": list(3), "driven_successors": list(4), "successors": list(5) }))
        }
        "set_project_info" => {
            let mut ops = vec![];
            for k in ["name", "code", "description", "client", "manager", "location", "company"] {
                if let Some(v) = a.get(k).filter(|v| !v.is_null()) { ops.push(Op::ProjectSet { field: k.into(), value: json!(txt(v).trim()) }) }
            }
            if ops.is_empty() { return Err("Give name, code, description, client, manager, location or company.".into()) }
            if a.get("name").is_some_and(|v| txt(v).trim().is_empty()) { return Err("A project needs a name.".into()) }
            apply(doc, Op::Batch(ops))?;
            Ok(json!({ "name": doc.p.name, "client": doc.p.client, "manager": doc.p.manager }))
        }
        "add_recurring_task" => {
            let at = match a["after_uid"].as_u64() { Some(x) => doc.p.idx(x as u32).ok_or("No task with after_uid.")? + 1, None => doc.p.tasks.len() };
            let every = s(a, "every").filter(|e| ["day", "week", "month"].contains(e)).ok_or("every is day, week or month.")?.to_string();
            let start = parse::date_in(s(a, "start").ok_or("start is needed (YYYY-MM-DD).")?, fmt)?;
            let first = doc.p.next_uid;
            apply(doc, Op::Recurring { at, name: s(a, "name").ok_or("name is needed.")?.trim().into(), dur: s(a, "duration").unwrap_or("1d").into(), every,
                interval: a["interval"].as_u64().unwrap_or(1).clamp(1, 365) as u32, count: a["count"].as_u64().unwrap_or(0).min(10_000) as u32, start: start.to_string() })?;
            Ok(json!({ "summary_uid": first, "occurrences": doc.p.tasks.iter().filter(|t| t.uid > first).count() }))
        }
        "list_credit_rules" => {
            let f = |r: &CreditRule, kind: &str| json!({ "name": r.name, "kind": kind, "steps": r.steps.iter().map(|(n, w)| json!({ "step": n, "weight": w })).collect::<Vec<_>>() });
            Ok(json!(doc.p.credit.iter().map(|r| f(r, "plan")).chain(progress::credit_library().iter().map(|r| f(r, "built-in"))).collect::<Vec<_>>()))
        }
        "apply_credit_rule" => {
            let uids = uid_list(a, "uids")?;
            let r = s(a, "rule").ok_or("rule is needed (see list_credit_rules).")?;
            let name = doc.p.credit.iter().map(|x| x.name.clone()).chain(progress::credit_library().into_iter().map(|x| x.name)).find(|n| n.eq_ignore_ascii_case(r.trim())).ok_or_else(|| format!("No rule of credit called {r}."))?;
            apply(doc, Op::ApplyCredit { uids: uids.clone(), rule: name.clone() })?;
            Ok(json!({ "rule": name, "tasks": uids.len() }))
        }
        "set_task_steps" | "mark_step_done" => {
            let uid = u(a, "uid")?;
            let i = doc.p.idx(uid).ok_or("No task with that uid.")?;
            let steps: Vec<Step> = if name == "set_task_steps" {
                a["steps"].as_array().ok_or("steps is needed: [{\"name\":\"Fabricated\",\"weight\":60,\"done\":false}].")?.iter().map(|x| {
                    let n = s(x, "name").ok_or("Each step needs a name.")?.trim().to_string();
                    let w = x["weight"].as_f64().unwrap_or(0.0);
                    if !(0.0..=1e6).contains(&w) { return Err("A weight is from 0 up.".to_string()) }
                    Ok(Step { name: n, weight: w, done: x["done"].as_bool() == Some(true) })
                }).collect::<Result<_, String>>()?
            } else {
                let st = s(a, "step").ok_or("step is needed (its name).")?;
                let mut v = doc.p.tasks[i].steps.clone();
                v.iter_mut().find(|x| x.name.eq_ignore_ascii_case(st.trim())).ok_or_else(|| format!("This task has no step called {st}."))?.done = a["done"].as_bool() != Some(false);
                v
            };
            apply(doc, Op::TaskList { uid, field: "steps".into(), value: json!(steps) })?;
            let t = &doc.p.tasks[i];
            Ok(json!({ "steps": t.steps.iter().map(|x| json!({ "name": x.name, "weight": x.weight, "done": x.done })).collect::<Vec<_>>(), "physical_pct": t.phys }))
        }
        "apply_operation" => {
            let op = serde_json::from_value(a["operation"].clone()).map_err(|e| format!("Not an operation ({e}). See list_operations."))?;
            apply(doc, op)?;
            Ok(summary(&Calc::new(&doc.p, fmt, today)))
        }
        "undo" => { if !doc.can_undo() { return Err("Nothing to undo.".into()) } doc.undo(); Ok(json!({ "undone": true })) }
        "redo" => { if !doc.can_redo() { return Err("Nothing to redo.".into()) } doc.redo(); Ok(json!({ "redone": true })) }
        x => Err(format!("Unknown tool {x}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(y: i32, m: u32, dd: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, dd).unwrap() }
    fn plan() -> Doc { Doc::new(crate::templates::build(&crate::templates::TEMPLATES[0], d(2026, 11, 2))) }
    fn run(doc: &mut Doc, name: &str, a: Value) -> Result<Value, String> { call(doc, "%d-%b-%y", d(2026, 11, 13), name, &a) }

    // 0.14.17: the 4D link's objects, a rule added, the checks and the states on a date.
    #[test]
    fn the_4d_link_objects_rules_and_checks() {
        let mut doc = Doc::new(crate::samples::plant(d(2026, 11, 30)));
        let before = doc.p.clone();
        let o = run(&mut doc, "list_model_objects", json!({ "kind": "pump" })).unwrap();
        assert!(o["objects"] == 17 && o["matching"] == 2 && o["list"][0]["tasks"][0]["name"] == "Set pumps P-101A and P-101B" && o["list"][0]["how"] == "rule", "{o}");
        let k = run(&mut doc, "link_4d_check", json!({ "date": "2026-11-27" })).unwrap();
        assert!(k["checks"][0]["count"] == 0 && k["checks"][1]["count"] == 1 && k["states"]["complete"] == 3 && k["in_progress"][0]["pct"] == 25.0, "{k}");
        assert_eq!(doc.p, before, "read only");
        let hydro = doc.p.tasks.iter().find(|t| t.name == "Hydrotest").unwrap().uid;
        let r = run(&mut doc, "add_4d_rule", json!({ "kind": "compressor", "task": hydro, "role": "temporary" })).unwrap();
        assert!(r["objects"] == 0 && r["matches_any"] == false && r["id"] == 7, "{r}");
        let r = run(&mut doc, "add_4d_rule", json!({ "kind": "tee", "task": hydro, "at": 0 })).unwrap();
        assert!(r["objects"] == 3 && r["at"] == 0, "the tees go to the hydrotest now: {r}");
        assert_eq!(run(&mut doc, "link_4d_check", json!({})).unwrap()["checks"][4]["count"], 1, "the compressor rule matches nothing");
        assert!(run(&mut doc, "add_4d_rule", json!({ "task": 9999 })).is_err() && run(&mut doc, "add_4d_rule", json!({ "task": hydro, "role": "paint" })).is_err());
        doc.undo(); doc.undo();
        assert_eq!(doc.p.model4d, before.model4d);
    }

    // 0.14.16: locations, the line of balance and a takt train.
    #[test]
    fn locations_line_of_balance_and_takt() {
        let mut doc = plan();
        for n in ["Level 1", "Level 2"] { doc.apply(Op::LocPut { loc: crate::lob::Location { name: n.into(), ..Default::default() } }, "%d-%b-%y").unwrap() }
        let before = doc.p.clone();
        let g = run(&mut doc, "generate_takt", json!({ "name": "Fit-out", "zones": ["Level 1", 2], "takt": 2, "wagons": [{ "name": "Walls", "res": "Fitters" }, { "name": "Ceilings", "buffer": 1 }], "preview": true })).unwrap();
        assert!(g["periods"] == 3 && g["tasks"] == 7 && g["cells"][0] == json!([0, 1, -2]), "{g}");
        assert_eq!(doc.p, before, "a preview is read only");
        let g = run(&mut doc, "generate_takt", json!({ "name": "Fit-out", "zones": ["Level 1", 2], "takt": 2, "wagons": [{ "name": "Walls", "res": "Fitters" }, { "name": "Ceilings", "buffer": 1 }] })).unwrap();
        assert_eq!((g["train"].as_u64(), g["tasks"].as_u64()), (Some(1), Some(7)));
        assert!(run(&mut doc, "generate_takt", json!({ "zones": ["Level 9"], "wagons": [{ "name": "X" }] })).is_err());
        let l = run(&mut doc, "list_locations", json!({})).unwrap();
        assert!(l["locations"][0]["tasks"] == 2 && l["trains"][0]["name"] == "Fit-out", "{l}");
        let before = doc.p.clone();
        let b = run(&mut doc, "line_of_balance", json!({ "one_trade": true, "whatif_line": "Walls", "whatif_rate": 0.25 })).unwrap();
        assert!(b["group"] == "code:Trade" && b["lines"].as_array().unwrap().len() == 2 && b["whatif"]["days"].as_f64().unwrap() > 0.0, "{b}");
        assert_eq!(doc.p, before, "read only");
        assert!(run(&mut doc, "line_of_balance", json!({ "group": "colour" })).is_err());
        let g = run(&mut doc, "generate_takt", json!({ "id": 1, "zones": [1, 2], "takt": 2, "wagons": [{ "name": "Walls", "takts": 2 }, { "name": "Ceilings" }] })).unwrap();
        assert_eq!(g["tasks"].as_u64(), Some(7), "updated, not duplicated");
    }


    #[test]
    fn the_contract_register_and_many_at_once_register_tools() {
        let mut doc = plan();
        let a = doc.p.tasks.last().unwrap().uid;
        run(&mut doc, "set_contract", json!({ "value": 1000, "notice_kinds": [{ "name": "Delay", "days": 28 }], "invoice_terms": 45 })).unwrap();
        let pay = run(&mut doc, "set_payment", json!({ "fields": { "name": "Advance", "pct": 10, "task": a } })).unwrap()["id"].as_u64().unwrap();
        run(&mut doc, "set_variation", json!({ "fields": { "no": "VO-1", "status": "Approved", "claimed": 120, "approved": 100, "days_granted": 3 } })).unwrap();
        run(&mut doc, "set_notice", json!({ "fields": { "no": "N-1", "kind": "Delay", "event_date": "2026-11-01" } })).unwrap();
        run(&mut doc, "set_guarantee", json!({ "fields": { "name": "Performance bond", "number": "PB-1", "expires": "2027-06-30", "task": a } })).unwrap();
        run(&mut doc, "set_invoice", json!({ "fields": { "no": "INV-1", "payment": pay, "amount": 100, "invoiced": "2026-11-02" } })).unwrap();
        assert!(run(&mut doc, "set_invoice", json!({ "fields": { "payment": 99 } })).unwrap_err().contains("payment milestone"));
        run(&mut doc, "set_obligation", json!({ "fields": { "what": "Monthly report", "due": "2026-11-05", "every": "month" } })).unwrap();
        let k = run(&mut doc, "contract_status", json!({})).unwrap();
        assert_eq!(k["status"]["revised_value"], 1100.0);
        assert_eq!(k["status"]["notices"][0]["due"], "2026-11-29", "the kind's 28 days");
        assert_eq!(k["status"]["invoices"][0]["due"], "2026-12-17", "the contract's 45 days");
        assert_eq!(k["status"]["payments"][0]["status"], "Invoiced", "billed by the invoice");
        assert_eq!(k["status"]["obligations"][0]["status"], "Overdue 8 d");
        // Documents: log three at once, return two, then a card.
        for (n, t) in [("V-1", "GA"), ("V-2", "P&ID"), ("V-3", "Datasheet")] { run(&mut doc, "set_vendor_document", json!({ "fields": { "number": n, "title": t } })).unwrap(); }
        let l = run(&mut doc, "log_submissions", json!({ "docs": ["V-1", "v-2", 3] })).unwrap();
        assert_eq!(l["transmittal"], "TR-0001");
        assert_eq!((l["logged"][0]["rev"].as_str(), l["logged"][2]["purpose"].as_str()), (Some("A"), Some("ICR")));
        assert!(run(&mut doc, "log_submissions", json!({ "docs": ["V-9"] })).unwrap_err().contains("V-9"));
        assert!(run(&mut doc, "log_returns", json!({ "docs": ["V-1"], "code": "Code 9" })).unwrap_err().contains("return codes"));
        let code = doc.p.documents.codes.iter().find(|c| c.resubmit).map(|c| c.code.clone()).unwrap();
        run(&mut doc, "log_returns", json!({ "docs": ["V-1", "V-2"], "code": code })).unwrap();
        let again = run(&mut doc, "log_submissions", json!({ "docs": ["V-1"] })).unwrap();
        assert_eq!((again["transmittal"].as_str(), again["logged"][0]["rev"].as_str(), again["logged"][0]["purpose"].as_str()), (Some("TR-0002"), Some("B"), Some("ICR")), "sent back: the same purpose again, the next revision and transmittal");
        let card = run(&mut doc, "register_card", json!({ "register": "documents", "key": "V-1" })).unwrap();
        assert_eq!(card["submissions"].as_array().unwrap().len(), 2);
        run(&mut doc, "set_register_settings", json!({ "register": "documents", "words": { "resubmit": "Revise and resubmit" } })).unwrap();
        assert_eq!(doc.p.documents.words.get("resubmit").map(String::as_str), Some("Revise and resubmit"));
        // Orders: the next milestone of each, at once.
        for t in ["1.1", "1.2"] { run(&mut doc, "set_order", json!({ "fields": { "tag": t, "name": format!("Order {t}") } })).unwrap(); }
        run(&mut doc, "record_milestone", json!({ "orders": ["1.1", "1.2"] })).unwrap();
        let r = run(&mut doc, "record_milestone", json!({ "orders": ["1.1"], "milestone": 4 })).unwrap();
        assert_eq!(r["recorded"][0]["milestone"], "Delivery");
        assert_eq!(doc.p.procurement.items.iter().map(|x| x.actual.iter().filter(|d| d.is_some()).count()).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(doc.p.procurement.items[0].mfg_pct, 100.0);
        // The Task Board: read it, move a card, set a WIP limit.
        let b = run(&mut doc, "task_board", json!({ "lanes": "phase" })).unwrap();
        let card = b["cards"].as_array().unwrap().iter().find(|k| k["col"] == "todo").unwrap().clone();
        assert!(doc.p.board.lanes.is_empty(), "task_board shows, it does not change the plan's board");
        let m = run(&mut doc, "move_card", json!({ "id": card["id"], "to": "doing" })).unwrap();
        assert_eq!(m["card"]["col"], "doing");
        assert!(run(&mut doc, "move_card", json!({ "id": card["id"], "to": "blocked" })).unwrap_err().contains("why"));
        run(&mut doc, "set_board", json!({ "wip": { "doing": 3 } })).unwrap();
        assert_eq!(doc.p.board.wip.get("doing"), Some(&3));
        let oid = doc.p.procurement.items[1].id;
        let o = run(&mut doc, "move_card", json!({ "kind": "orders", "id": oid, "to": "m2" })).unwrap();
        assert_eq!(o["card"]["col"], "m2");
    }

    #[test]
    fn project_setup_details_resources_rules_and_text() {
        let mut doc = plan();
        let t: Vec<u64> = run(&mut doc, "get_tasks", json!({ "filter": "not_started" })).unwrap()["tasks"].as_array().unwrap().iter().map(|x| x["uid"].as_u64().unwrap()).collect();
        let a = t[0];
        // Project settings and options.
        run(&mut doc, "add_calendar", json!({ "name": "Six days", "week": { "sat": "08:00-12:00, 13:00-17:00" } })).unwrap();
        run(&mut doc, "set_project_settings", json!({ "start": "2026-12-01", "calendar": "six days", "hours_per_day": 10, "currency": { "code": "EUR", "symbol": "€" } })).unwrap();
        let g = run(&mut doc, "get_project_settings", json!({})).unwrap();
        assert_eq!((g["start"].as_str(), g["calendar"].as_str(), g["hours_per_day"].as_f64(), g["currency"]["code"].as_str()), (Some("2026-12-01"), Some("Six days"), Some(10.0), Some("EUR")));
        assert!(run(&mut doc, "set_project_settings", json!({ "calendar": "nosuch" })).is_err());
        run(&mut doc, "set_schedule_options", json!({ "options": { "critical_float_days": 2, "res_cals": true, "level_order": "Priority" } })).unwrap();
        assert_eq!((doc.p.opts.critical_float, doc.p.opts.res_cals), (2 * doc.p.day_min, true));
        assert!(run(&mut doc, "set_schedule_options", json!({ "options": { "nosuch": 1 } })).is_err());
        run(&mut doc, "set_reporting_periods", json!({ "week_end": 3, "weight": "cost" })).unwrap();
        assert_eq!((doc.p.periods.week_end, doc.p.periods.weight.as_str()), (3, "cost"));
        run(&mut doc, "set_baseline_lock", json!({ "locked": false })).unwrap();
        assert!(doc.p.baseline_unlocked);
        run(&mut doc, "rename_column", json!({ "column": "text1", "title": "Vendor" })).unwrap();
        assert_eq!(doc.p.titles["c:text1"], "Vendor");
        run(&mut doc, "set_percent_decimals", json!({ "decimals": 1 })).unwrap();
        run(&mut doc, "set_modules", json!({ "procurement": true })).unwrap();
        assert_eq!(doc.p.modules, ["procurement"]);
        // Looks: bar colours and conditional formatting.
        run(&mut doc, "set_bar_colours", json!({ "crit": "#AA0000" })).unwrap();
        assert_eq!(doc.p.ui["gantt"]["crit"], "#AA0000");
        assert!(run(&mut doc, "set_bar_colours", json!({ "fill": "blue" })).is_err());
        run(&mut doc, "set_conditional_formatting", json!({ "rules": [{ "column": "Total Slack", "test": "<", "value": "0", "color": "#C0392B", "bold": true }] })).unwrap();
        assert_eq!(doc.p.ui["cf"][0]["key"], "tf");
        // Report notes, task lists, resources, rules of credit.
        run(&mut doc, "set_period_notes", json!({ "period": "month", "end": "2026-12-31", "summary": "Design on track.", "issues": "Late vendor data." })).unwrap();
        assert_eq!(doc.p.notes[0].issues, "Late vendor data.");
        run(&mut doc, "set_task_expenses", json!({ "uid": a, "expenses": [{ "name": "Crane hire", "planned": 12000, "accrual": "Start" }] })).unwrap();
        run(&mut doc, "set_task_documents", json!({ "uid": a, "docs": [{ "title": "GA drawing", "deliverable": true }] })).unwrap();
        run(&mut doc, "set_task_notebook", json!({ "uid": a, "topics": [{ "topic": "Method", "text": "Lift at night." }] })).unwrap();
        let ia = doc.p.idx(a as u32).unwrap();
        assert_eq!((doc.p.tasks[ia].expenses[0].planned, doc.p.tasks[ia].docs[0].deliverable, doc.p.tasks[ia].notebook[0].topic.as_str()), (12000.0, true, "Method"));
        assert!(run(&mut doc, "set_task_expenses", json!({ "uid": a, "expenses": [{ "nosuch": 1 }] })).is_err());
        let r = run(&mut doc, "add_resources", json!({ "resources": [{ "name": "Rigger" }] })).unwrap()["added"][0]["uid"].as_u64().unwrap();
        run(&mut doc, "set_resource_rates", json!({ "resource_uid": r, "rates": [{ "std": 50 }, { "from": "2027-01-01", "std": 55, "ovt": 80 }] })).unwrap();
        run(&mut doc, "set_resource_availability", json!({ "resource_uid": r, "periods": [{ "from": "2027-01-01", "to": "2027-03-31", "max": 3 }] })).unwrap();
        run(&mut doc, "set_resource_leave", json!({ "resource_uid": r, "add": [{ "name": "Leave", "from": "2026-12-20", "to": "2026-12-24" }] })).unwrap();
        let k = doc.p.res_idx(r as u32).unwrap();
        assert_eq!((doc.p.resources[k].tables[0].len(), doc.p.resources[k].avail[0].max, doc.p.resources[k].exceptions.len()), (2, 3.0, 1));
        run(&mut doc, "set_resource_leave", json!({ "resource_uid": r, "remove": ["leave"] })).unwrap();
        assert!(doc.p.resources[k].exceptions.is_empty());
        run(&mut doc, "define_credit_rule", json!({ "name": "Cable", "steps": [{ "name": "Pulled", "weight": 50 }, { "name": "Terminated", "weight": 30 }, { "name": "Tested", "weight": 20 }] })).unwrap();
        run(&mut doc, "apply_credit_rule", json!({ "uids": [a], "rule": "Cable" })).unwrap();
        run(&mut doc, "define_credit_rule", json!({ "name": "Cable", "remove": true })).unwrap();
        assert!(doc.p.credit.is_empty());
        // Text: spelling and find and replace.
        run(&mut doc, "set_task_fields", json!({ "uid": a, "fields": { "name": "Recieve drawings" } })).unwrap();
        let sp = run(&mut doc, "check_spelling", json!({ "lang": "en-GB" })).unwrap();
        assert!(sp["words"].as_array().unwrap().iter().any(|w| w["word"] == "Recieve"), "{sp}");
        let n = run(&mut doc, "find_replace", json!({ "find": "recieve", "replace": "Receive" })).unwrap()["changed"].as_u64().unwrap();
        assert_eq!((n, doc.p.tasks[ia].name.as_str()), (1, "Receive drawings"));
    }
    #[test]
    fn sheets_rows_merges_freeze_rules_notes_sort_and_pictures() {
        let mut doc = plan();
        run(&mut doc, "add_sheet", json!({ "name": "Vendors", "cells": { "A1": "Vendor", "B1": "Value", "C1": "Twice",
            "A2": "Beta", "B2": "300", "C2": "=B2*2", "A3": "Acme", "B3": "100", "C3": "=B3*2", "A4": "Core", "B4": "200", "C4": "=B4*2", "A5": "Acme", "B5": "100", "C5": "=B5*2" } })).unwrap();
        let k = doc.p.sheets.iter().position(|x| x.name == "Vendors").unwrap();
        let cell = |d: &Doc, a: &str| d.p.sheets[k].cells.get(a).cloned().unwrap_or_default();
        // Sort by value, formulas move with their rows.
        run(&mut doc, "sort_range", json!({ "name": "Vendors", "range": "A1:C5", "header": true, "by": [{ "column": "B", "desc": true }] })).unwrap();
        assert_eq!((cell(&doc, "A2"), cell(&doc, "C2"), cell(&doc, "A5")), ("Beta".into(), "=B2*2".into(), "Acme".into()));
        // Duplicates, rows and columns.
        run(&mut doc, "remove_duplicates", json!({ "name": "Vendors", "range": "A1:C5", "header": true, "columns": ["A", "B"] })).unwrap();
        assert!(cell(&doc, "A5").is_empty(), "the second Acme row went");
        run(&mut doc, "insert_rows_columns", json!({ "name": "Vendors", "what": "rows", "at": 2, "count": 1 })).unwrap();
        assert_eq!((cell(&doc, "A2"), cell(&doc, "A3"), cell(&doc, "C3")), (String::new(), "Beta".into(), "=B3*2".into()));
        run(&mut doc, "delete_rows_columns", json!({ "name": "Vendors", "what": "rows", "at": "2" })).unwrap();
        assert_eq!(cell(&doc, "A2"), "Beta");
        run(&mut doc, "insert_rows_columns", json!({ "name": "Vendors", "what": "columns", "at": "B" })).unwrap();
        assert_eq!(cell(&doc, "C2"), "300");
        run(&mut doc, "delete_rows_columns", json!({ "name": "Vendors", "what": "columns", "at": "B" })).unwrap();
        run(&mut doc, "shift_cells", json!({ "name": "Vendors", "range": "A2:C2", "action": "insert", "direction": "down" })).unwrap();
        assert_eq!(cell(&doc, "A3"), "Beta");
        run(&mut doc, "shift_cells", json!({ "name": "Vendors", "range": "A2:C2", "action": "delete" })).unwrap();
        // Looks: merge, freeze, rules, notes, hide, tab, heights.
        run(&mut doc, "merge_cells", json!({ "name": "Vendors", "range": "A1:C1" })).unwrap();
        assert_eq!(doc.p.sheets[k].merges, ["A1:C1"]);
        run(&mut doc, "merge_cells", json!({ "name": "Vendors", "range": "A1:C1", "unmerge": true })).unwrap();
        assert!(doc.p.sheets[k].merges.is_empty());
        run(&mut doc, "freeze_panes", json!({ "name": "Vendors", "rows": 1 })).unwrap();
        assert_eq!(doc.p.ui["freeze"]["Vendors"], json!([1, 0]));
        run(&mut doc, "set_sheet_conditional_formatting", json!({ "name": "Vendors", "rules": [{ "range": "B2:B20", "op": "gt", "a": "150", "style": { "fill": "#FCE4D6", "bold": true } }] })).unwrap();
        assert_eq!(doc.p.sheets[k].cond[0].style, "b;f:#FCE4D6");
        assert!(run(&mut doc, "set_sheet_conditional_formatting", json!({ "name": "Vendors", "rules": [{ "range": "B2", "op": "nosuch" }] })).is_err());
        run(&mut doc, "set_cell_notes", json!({ "name": "Vendors", "notes": { "B2": "From the quote." } })).unwrap();
        assert_eq!(doc.p.sheets[k].notes["B2"], "From the quote.");
        run(&mut doc, "hide_rows_columns", json!({ "name": "Vendors", "rows": [4], "columns": ["C"] })).unwrap();
        assert_eq!((doc.p.sheets[k].hide_rows.clone(), doc.p.sheets[k].hide_cols.clone()), (vec![3], vec![2]));
        run(&mut doc, "hide_rows_columns", json!({ "name": "Vendors", "rows": [4], "show": true })).unwrap();
        assert!(doc.p.sheets[k].hide_rows.is_empty());
        run(&mut doc, "set_sheet_tab", json!({ "name": "Vendors", "color": "#2E9D57" })).unwrap();
        run(&mut doc, "set_row_heights", json!({ "name": "Vendors", "heights": { "1": 32 } })).unwrap();
        assert_eq!((doc.p.sheets[k].color.as_str(), doc.p.sheets[k].heights[&0]), ("#2E9D57", 32));
        run(&mut doc, "move_sheet", json!({ "name": "Vendors", "to": 1 })).unwrap();
        assert_eq!(doc.p.sheets[0].name, "Vendors");
        // Pictures from the library.
        doc.apply(Op::Picture { id: 0, pic: Some(Picture { id: 0, name: "Client logo".into(), role: "client".into(), data: "data:image/png;base64,AAAA".into() }) }, "%d-%b-%y").unwrap();
        let pid = run(&mut doc, "list_pictures", json!({})).unwrap()[0]["id"].as_u64().unwrap();
        run(&mut doc, "place_picture", json!({ "name": "Vendors", "picture": pid, "cell": "E1", "fit": true })).unwrap();
        assert_eq!(run(&mut doc, "list_pictures", json!({})).unwrap()[0]["placed"][0], "Vendors!E1");
        run(&mut doc, "place_picture", json!({ "name": "Vendors", "cell": "E1", "remove": true })).unwrap();
        assert!(doc.p.sheets[0].images.is_empty());
    }
    #[test]
    fn page_setup_reports_and_period_notes() {
        let mut doc = plan();
        run(&mut doc, "set_page_setup", json!({ "setup": { "paper": "A3", "landscape": true, "margins": [10, 8, 10, 8], "fit": 2, "subtitle": "Rev B", "fPage": true, "range": "dates", "from": "2027-01-04", "to": "2027-03-31" } })).unwrap();
        let pg = &run(&mut doc, "get_page_setup", json!({})).unwrap()["page"];
        assert_eq!((pg["paper"].as_str(), pg["fit"].as_u64(), pg["subtitle"].as_str()), (Some("A3"), Some(2), Some("Rev B")));
        for bad in [json!({ "paper": "B9" }), json!({ "margins": [1, 2] }), json!({ "colour": "red" }), json!({ "from": "someday" })] {
            assert!(run(&mut doc, "set_page_setup", json!({ "setup": bad })).is_err(), "{bad}");
        }
        doc.apply(Op::Picture { id: 0, pic: Some(Picture { id: 0, name: "Client logo".into(), role: "client".into(), data: "data:image/png;base64,AAAA".into() }) }, "%d-%b-%y").unwrap();
        let pid = doc.p.pictures[0].id;
        run(&mut doc, "set_page_setup", json!({ "header_pictures": { "left": ["company"], "right": [pid] } })).unwrap();
        assert_eq!(doc.p.ui["page"]["pics"][2][0]["v"], format!("@pic:{pid}"));
        assert_eq!(doc.p.ui["page"]["paper"], "A3", "earlier keys stay");
        assert!(run(&mut doc, "set_page_setup", json!({ "header_pictures": { "left": [999] } })).is_err());
        // Reports: added, renamed, checked and deleted.
        run(&mut doc, "set_report", json!({ "name": "Weekly", "sections": [{ "kind": "kpis" }, { "kind": "table", "title": "Late", "cols": ["Name", "finish"], "filter": "critical" }, { "kind": "text", "text": "All well." }] })).unwrap();
        let r = &doc.p.ui["reports"][0];
        assert_eq!((r["sections"][0]["title"].as_str(), r["sections"][1]["cols"][0].as_str(), r["sections"][1]["filter"].as_str()), (Some("Key figures"), Some("name"), Some("Critical")));
        run(&mut doc, "set_report", json!({ "name": "Weekly client", "rename_from": "Weekly", "sections": [{ "kind": "scurve", "unit": "month" }] })).unwrap();
        assert_eq!((doc.p.ui["reports"].as_array().unwrap().len(), doc.p.ui["reports"][0]["name"].as_str()), (1, Some("Weekly client")));
        assert!(run(&mut doc, "set_report", json!({ "name": "X", "sections": [{ "kind": "pie" }] })).is_err());
        assert!(run(&mut doc, "set_report", json!({ "name": "X", "sections": [{ "kind": "table", "filter": "No such" }] })).is_err());
        assert_eq!(run(&mut doc, "list_reports", json!({})).unwrap()["section_kinds"].as_array().unwrap().len(), 14);
        run(&mut doc, "delete_report", json!({ "name": "weekly client" })).unwrap();
        assert!(doc.p.ui["reports"].as_array().unwrap().is_empty());
        // Period notes read back.
        run(&mut doc, "set_period_notes", json!({ "period": "week", "end": "2027-01-08", "summary": "Good week." })).unwrap();
        assert_eq!(run(&mut doc, "get_period_notes", json!({ "period": "week" })).unwrap()[0]["summary"], "Good week.");
        assert!(run(&mut doc, "get_period_notes", json!({ "period": "month" })).unwrap().as_array().unwrap().is_empty());
    }
    #[test]
    fn charts_on_sheets_are_added_changed_listed_and_deleted() {
        let mut doc = plan();
        run(&mut doc, "add_sheet", json!({ "name": "Curve", "cells": { "A1": "Week", "B1": "Planned", "C1": "Actual", "A2": "W1", "B2": "0.1", "C2": "0.08", "A3": "W2", "B3": "0.3", "C3": "0.25" } })).unwrap();
        run(&mut doc, "set_chart", json!({ "name": "Curve", "chart": { "kind": "line", "cats": "A2:A3", "title": "Progress", "series": [{ "name": "=B1", "vals": "B2:B3" }, { "name": "=C1", "vals": "C2:C3", "dash": "dash" }], "y": { "fmt": "0%", "max": 1 } } })).unwrap();
        let l = run(&mut doc, "list_charts", json!({ "name": "Curve" })).unwrap();
        assert_eq!((l[0]["chart"]["id"].as_u64(), l[0]["series_names"].clone(), l[0]["points"].as_u64()), (Some(1), json!(["Planned", "Actual"]), Some(2)));
        run(&mut doc, "set_chart", json!({ "name": "Curve", "id": 1, "chart": { "legend": "top", "w": 700 } })).unwrap();
        let k = doc.p.sheets.iter().position(|s| s.name == "Curve").unwrap();
        let ch = &doc.p.sheets[k].charts[0];
        assert_eq!((ch.legend.as_str(), ch.w, ch.title.as_str(), ch.y.max), ("top", 700, "Progress", Some(1.0)), "only the fields given change");
        assert!(run(&mut doc, "set_chart", json!({ "name": "Curve", "chart": { "nosuch": 1 } })).is_err());
        assert!(run(&mut doc, "set_chart", json!({ "name": "Curve", "id": 9, "chart": { "w": 1 } })).is_err());
        run(&mut doc, "delete_chart", json!({ "name": "Curve", "id": 1 })).unwrap();
        assert!(doc.p.sheets[k].charts.is_empty());
    }
    #[test]
    fn the_window_tools_are_listed_and_marked() {
        let t = tools();
        let names: Vec<&str> = t.as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
        for w in WINDOW_TOOLS.iter().chain(&MANY_PLANS) { assert!(names.contains(w), "{w} is not listed") }
        for w in MANY_PLANS_CHANGE { assert!(MANY_PLANS.contains(&w)) }
        let ann = |n: &str| t.as_array().unwrap().iter().find(|x| x["name"] == n).unwrap()["annotations"].clone();
        assert_eq!((ann("show_view")["readOnlyHint"].as_bool(), ann("open_plan")["readOnlyHint"].as_bool(), ann("close_plan")["destructiveHint"].as_bool()), (Some(true), Some(false), Some(true)));
        assert_eq!((ann("portfolio")["readOnlyHint"].as_bool(), ann("link_to_plan")["readOnlyHint"].as_bool(), ann("merge_scenario")["destructiveHint"].as_bool()), (Some(true), Some(false), Some(true)));
    }
    #[test]
    fn every_listed_tool_answers_or_says_what_it_needs() {
        let mut doc = plan();
        for t in tools().as_array().unwrap() {
            let n = t["name"].as_str().unwrap();
            if WINDOW_TOOLS.contains(&n) || MANY_PLANS.contains(&n) { continue } // the window's own
            let r = run(&mut doc, n, json!({}));
            assert!(r.is_ok() || r.as_ref().unwrap_err().len() > 5, "{n}: {r:?}");
            assert!(!r.as_ref().is_err_and(|e| e.starts_with("Unknown tool")), "{n} is listed but neither the engine nor the window runs it");
        }
    }
    #[test]
    fn an_assistant_reads_and_changes_the_plan_with_undo() {
        let mut doc = plan();
        let s0 = run(&mut doc, "plan_summary", json!({})).unwrap();
        assert!(s0["tasks"].as_u64().unwrap() > 3);
        let t = run(&mut doc, "get_tasks", json!({ "filter": "all", "limit": 3 })).unwrap();
        assert_eq!(t["tasks"].as_array().unwrap().len(), 3);
        let first = t["tasks"][1]["uid"].as_u64().unwrap();
        // Add two linked tasks after the second row: each change is one Undo step.
        let undo0 = doc.undo_len();
        let r = run(&mut doc, "add_tasks", json!({ "after_uid": first, "tasks": [{ "name": "Pump test", "dur": "3d" }, { "name": "Ship", "dur": "2d" }] })).unwrap();
        let added: Vec<u64> = r["added"].as_array().unwrap().iter().map(|x| x["uid"].as_u64().unwrap()).collect();
        assert_eq!(added.len(), 2);
        assert_eq!(doc.undo_len(), undo0 + 1);
        run(&mut doc, "link_tasks", json!({ "pred_uid": added[0], "succ_uid": added[1], "type": "FS", "lag": "1d" })).unwrap();
        let ship = run(&mut doc, "get_task", json!({ "uid": added[1] })).unwrap();
        assert!(ship["preds"].as_str().unwrap().contains("FS+1"), "{ship}");
        run(&mut doc, "update_progress", json!({ "uid": added[0], "pct": 40, "actual_start": "2026-11-09" })).unwrap();
        assert_eq!(run(&mut doc, "get_task", json!({ "uid": added[0] })).unwrap()["pct"], "40%");
        assert!(run(&mut doc, "set_task_fields", json!({ "uid": added[0], "fields": { "dur": "not a duration" } })).is_err(), "a bad value changes nothing");
        // A locked baseline stays locked for the assistant too.
        run(&mut doc, "set_baseline", json!({})).unwrap();
        assert!(run(&mut doc, "set_task_fields", json!({ "uid": added[0], "fields": { "b0start": "2026-11-20" } })).unwrap_err().contains("locked"));
        run(&mut doc, "undo", json!({})).unwrap();
        run(&mut doc, "redo", json!({})).unwrap();
        run(&mut doc, "delete_tasks", json!({ "uids": added })).unwrap();
        assert!(run(&mut doc, "get_tasks", json!({ "search": "pump test" })).unwrap()["total"] == 0);
        let c = run(&mut doc, "check_schedule", json!({})).unwrap();
        assert!(c["score"].as_f64().is_some() && c["checks"].as_array().unwrap().len() > 5);
        assert!(run(&mut doc, "get_tasks", json!({ "fields": ["nosuchfield"] })).unwrap_err().contains("list_fields"));
        run(&mut doc, "set_status_date", json!({ "date": "2026-11-13" })).unwrap();
        assert_eq!(doc.p.status, Some(d(2026, 11, 13)));
    }
    #[test]
    fn task_path_project_details_recurring_tasks_and_steps() {
        let mut doc = plan();
        assert!(tools().as_array().unwrap().len() >= 108);
        let t: Vec<u64> = run(&mut doc, "get_tasks", json!({ "filter": "not_started" })).unwrap()["tasks"].as_array().unwrap().iter().map(|x| x["uid"].as_u64().unwrap()).collect();
        let linked = t.iter().copied().find(|&u| !run(&mut doc, "task_path", json!({ "uid": u })).unwrap()["driving_predecessors"].as_array().unwrap().is_empty()).expect("a task with a driving predecessor");
        let p = run(&mut doc, "task_path", json!({ "uid": linked })).unwrap();
        assert!(p["driving_predecessors"][0]["name"].is_string());
        run(&mut doc, "set_project_info", json!({ "client": "Acme Utilities", "manager": "A. Planner" })).unwrap();
        assert_eq!(doc.p.client, "Acme Utilities");
        assert!(run(&mut doc, "set_project_info", json!({ "name": " " })).is_err());
        let n = doc.p.tasks.len();
        let r = run(&mut doc, "add_recurring_task", json!({ "name": "Progress meeting", "duration": "2h", "every": "week", "count": 4, "start": "2026-11-16" })).unwrap();
        assert_eq!((doc.p.tasks.len(), r["occurrences"].as_u64()), (n + 5, Some(4)));
        assert!(run(&mut doc, "list_credit_rules", json!({})).unwrap().as_array().unwrap().iter().any(|r| r["name"] == "Document"));
        run(&mut doc, "apply_credit_rule", json!({ "uids": [t[0]], "rule": "document" })).unwrap();
        let s = run(&mut doc, "mark_step_done", json!({ "uid": t[0], "step": "drafted" })).unwrap();
        assert_eq!(s["physical_pct"], 50);
        let s = run(&mut doc, "set_task_steps", json!({ "uid": t[1], "steps": [{ "name": "Cut", "weight": 1, "done": true }, { "name": "Weld", "weight": 3 }] })).unwrap();
        assert_eq!(s["physical_pct"], 25);
        assert!(run(&mut doc, "mark_step_done", json!({ "uid": t[1], "step": "Paint" })).is_err());
    }
    #[test]
    fn registers_baselines_sheets_formats_and_dashboards() {
        let mut doc = plan();
        let names: Vec<String> = tools().as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert!(names.len() >= 101 && names.iter().collect::<std::collections::HashSet<_>>().len() == names.len(), "{} tools", names.len());
        let ann = |n: &str| tools().as_array().unwrap().iter().find(|t| t["name"] == n).unwrap()["annotations"]["readOnlyHint"].as_bool();
        assert_eq!((ann("export_plan"), ann("list_baselines")), (Some(false), Some(true)), "an export writes a file");
        let t: Vec<u64> = run(&mut doc, "get_tasks", json!({ "filter": "not_started" })).unwrap()["tasks"].as_array().unwrap().iter().map(|x| x["uid"].as_u64().unwrap()).collect();
        let (a, b) = (t[0], t[1]);
        // Contract, documents, procurement.
        run(&mut doc, "set_contract", json!({ "number": "C-100", "value": 2_000_000 })).unwrap();
        let cd = run(&mut doc, "set_contract_date", json!({ "fields": { "name": "Mechanical completion", "task": a, "date": "2027-01-15", "ld_rate": 0.5, "ld_cap": 10 } })).unwrap()["id"].as_u64().unwrap();
        run(&mut doc, "set_payment", json!({ "fields": { "name": "Advance", "pct": 10, "task": a, "terms": 30 } })).unwrap();
        assert!(run(&mut doc, "set_contract_date", json!({ "fields": { "nosuch": 1 } })).is_err());
        assert!(run(&mut doc, "set_contract_date", json!({ "fields": { "task": 999999 } })).unwrap_err().contains("999999"));
        let cs = run(&mut doc, "contract_status", json!({})).unwrap();
        assert_eq!(cs["number"], "C-100");
        run(&mut doc, "set_contract_date", json!({ "id": cd, "remove": true })).unwrap();
        assert!(doc.p.contract.dates.is_empty() && doc.p.contract.payments.len() == 1);
        let d = run(&mut doc, "set_vendor_document", json!({ "fields": { "number": "V-001", "title": "GA drawing", "class": 1, "task": b } })).unwrap()["id"].as_u64().unwrap();
        run(&mut doc, "log_submission", json!({ "fields": { "doc": d, "rev": "A", "purpose": "ICR", "sent": "2026-11-10", "returned": "2026-11-20", "code": "Code 2" } })).unwrap();
        assert!(run(&mut doc, "log_submission", json!({ "fields": { "doc": 999 } })).is_err());
        let dr = run(&mut doc, "document_register", json!({})).unwrap();
        assert_eq!(dr["documents"][0]["number"], "V-001");
        assert!(dr["status"].get("weekly").is_none());
        let o = run(&mut doc, "set_order", json!({ "fields": { "tag": "P-101", "name": "Feed pump", "vendor": "Acme", "value": 120000, "task": a, "need": b, "planned": ["2026-11-01", "2026-11-15", null, null, "2027-02-01"] } })).unwrap()["id"].as_u64().unwrap();
        run(&mut doc, "log_expediting", json!({ "id": o, "note": "Casting poured" })).unwrap();
        assert_eq!(doc.p.procurement.items[0].log[0].note, "Casting poured");
        assert!(run(&mut doc, "procurement_status", json!({})).unwrap()["orders"].as_array().unwrap().len() == 1);
        // Baselines.
        assert!(run(&mut doc, "baseline_variance", json!({})).unwrap_err().contains("not set"));
        run(&mut doc, "set_baseline", json!({ "n": 1 })).unwrap();
        assert_eq!(run(&mut doc, "list_baselines", json!({})).unwrap()[0]["n"], 1);
        run(&mut doc, "set_task_fields", json!({ "uid": a, "fields": { "dur": "20d" } })).unwrap();
        let v = run(&mut doc, "baseline_variance", json!({ "n": 1 })).unwrap();
        assert!(v["late"].as_u64().unwrap() >= 1 && v["rows"][0]["finish_var_days"].as_f64().unwrap() > 0.0, "{v}");
        run(&mut doc, "clear_baseline", json!({ "n": 1 })).unwrap();
        assert!(run(&mut doc, "list_baselines", json!({})).unwrap().as_array().unwrap().is_empty());
        // Sheets, names and formats.
        run(&mut doc, "add_sheet", json!({ "name": "Costs", "cells": { "A1": "Item", "B1": "Cost", "B2": "100", "B3": "=B2*2" } })).unwrap();
        assert!(run(&mut doc, "add_sheet", json!({ "name": "costs" })).is_err(), "names are unique");
        run(&mut doc, "format_sheet_cells", json!({ "name": "Costs", "range": "A1:B1", "style": { "bold": true, "fill": "#FFF2CC", "align": "center" }, "widths": { "A": 180 } })).unwrap();
        let k = doc.p.sheets.iter().position(|x| x.name == "Costs").unwrap();
        assert_eq!(doc.p.sheets[k].style["B1"], "a:c;b;f:#FFF2CC");
        assert_eq!(doc.p.sheets[k].widths[&0], 180);
        run(&mut doc, "format_sheet_cells", json!({ "name": "Costs", "range": "B1", "style": { "bold": false } })).unwrap();
        assert_eq!(doc.p.sheets[k].style["B1"], "a:c;f:#FFF2CC");
        assert!(run(&mut doc, "format_sheet_cells", json!({ "name": "Costs", "range": "A1", "style": { "fill": "yellow" } })).is_err());
        run(&mut doc, "set_number_format", json!({ "name": "Costs", "range": "B2:B3", "format": "#,##0.00" })).unwrap();
        assert_eq!(doc.p.sheets[k].fmt["B3"], "#,##0.00");
        run(&mut doc, "define_name", json!({ "name": "Rate", "formula": "=Costs!$B$2" })).unwrap();
        run(&mut doc, "rename_sheet", json!({ "name": "Costs", "to": "Cost Plan" })).unwrap();
        assert!(doc.p.names[0].formula.contains("Cost Plan"), "{}", doc.p.names[0].formula);
        run(&mut doc, "define_name", json!({ "name": "Rate", "formula": "" })).unwrap();
        run(&mut doc, "delete_sheet", json!({ "name": "Cost Plan" })).unwrap();
        assert!(!doc.p.sheets.iter().any(|x| x.name == "Cost Plan"));
        assert_eq!(cells_of("B2:C3").unwrap(), ["B2", "C2", "B3", "C3"]);
        // Task formatting and dashboards.
        run(&mut doc, "format_tasks", json!({ "uids": [a], "style": { "bold": true, "color": "#C0392B" } })).unwrap();
        let ia = doc.p.idx(a as u32).unwrap();
        assert_eq!(doc.p.tasks[ia].style["*"], "b;c:#C0392B");
        run(&mut doc, "add_dashboard", json!({ "name": "Client", "tiles": [{ "kind": "number", "title": "SPI", "formula": "=SPI" }, { "kind": "chart", "title": "S-curve", "plan": "scurve", "size": 12 }] })).unwrap();
        run(&mut doc, "add_dashboard", json!({ "name": "Controls", "tiles": [{ "kind": "chart", "title": "Look-ahead", "plan": "lookstrip", "opt": 6 }, { "kind": "chart", "title": "Trend", "plan": "perf", "opt": 99 }] })).unwrap();
        let ts = doc.p.ui["dashboards"].as_array().unwrap().iter().find(|d| d["name"] == "Controls").unwrap()["tiles"].clone();
        assert!(ts[0]["opt"] == 6 && ts[0]["plan"] == "lookstrip" && ts[1].get("opt").is_none(), "{ts}");
        run(&mut doc, "delete_dashboard", json!({ "name": "Controls" })).unwrap();
        assert!(run(&mut doc, "add_dashboard", json!({ "name": "Bad", "tiles": [{ "kind": "pie" }] })).is_err());
        assert_eq!(run(&mut doc, "list_dashboards", json!({})).unwrap()[0]["tiles"][1]["plan"], "scurve");
        run(&mut doc, "delete_dashboard", json!({ "name": "client" })).unwrap();
        assert!(run(&mut doc, "list_dashboards", json!({})).unwrap().as_array().unwrap().is_empty());
    }
    #[test]
    fn risks_delays_snapshots_health_levelling_and_updates() {
        let mut doc = plan();
        let names: Vec<String> = tools().as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert!(names.len() >= 76, "{} tools", names.len());
        assert!(tools().as_array().unwrap().iter().all(|t| t["annotations"]["readOnlyHint"].is_boolean()));
        let t: Vec<u64> = run(&mut doc, "get_tasks", json!({ "filter": "not_started" })).unwrap()["tasks"].as_array().unwrap().iter().map(|x| x["uid"].as_u64().unwrap()).collect();
        let (a, b) = (t[0], t[1]);
        // Risk register.
        let r = run(&mut doc, "set_risk", json!({ "name": "Late vendor drawings", "prob": 4, "impact": 3, "task_uids": [a], "days": 10 })).unwrap()["risk"].as_u64().unwrap();
        assert!(run(&mut doc, "set_risk", json!({ "id": r, "prob": 9 })).unwrap_err().contains("1 to 5"));
        run(&mut doc, "set_risk", json!({ "id": r, "status": "Closed" })).unwrap();
        let l = run(&mut doc, "list_risks", json!({})).unwrap();
        assert_eq!((l[0]["score"].as_u64(), l[0]["status"].as_str(), l[0]["tasks"][0]["uid"].as_u64()), (Some(12), Some("Closed"), Some(a)));
        run(&mut doc, "delete_risk", json!({ "id": r })).unwrap();
        assert!(doc.p.risks.is_empty());
        // Delay events and their fragnet.
        let e = run(&mut doc, "set_delay_event", json!({ "name": "Client change", "date": "2026-11-20", "extend": [{ "uid": a, "days": 3 }], "frag": [{ "name": "Redesign", "days": 5, "after": [a], "before": [b] }] })).unwrap()["event"].as_u64().unwrap();
        assert_eq!(run(&mut doc, "list_delay_events", json!({})).unwrap()[0]["extend"][0]["days"], 3.0);
        let n = doc.p.tasks.len();
        run(&mut doc, "add_fragnet", json!({ "id": e })).unwrap();
        assert_eq!(doc.p.tasks.len(), n + 1, "the new activity is in the plan");
        assert!(run(&mut doc, "delay_analysis", json!({ "method": "available" })).unwrap()["methods"].as_array().unwrap().len() >= 2);
        assert!(run(&mut doc, "delay_analysis", json!({ "method": "nope" })).is_err());
        run(&mut doc, "delete_delay_event", json!({ "id": e })).unwrap();
        // Status, snapshots, reports and earned value.
        assert!(run(&mut doc, "take_snapshot", json!({})).unwrap_err().contains("status date"));
        run(&mut doc, "set_baseline", json!({})).unwrap();
        run(&mut doc, "set_status_date", json!({ "date": "2026-11-20" })).unwrap();
        run(&mut doc, "mark_on_track", json!({ "uids": [a] })).unwrap();
        run(&mut doc, "take_snapshot", json!({ "label": "Week 3" })).unwrap();
        assert_eq!(run(&mut doc, "list_snapshots", json!({})).unwrap()[0]["label"], "Week 3");
        let before = doc.p.clone();
        let l = run(&mut doc, "get_period_ledger", json!({ "period": 1 })).unwrap();
        assert_eq!((l["periods"][0]["label"].as_str(), l["periods"][0]["state"].as_str(), l["periods"][0]["since"].as_str()), (Some("Week 3"), Some("Closed"), Some("Baseline")));
        assert!(run(&mut doc, "get_period_ledger", json!({ "period": 9 })).is_err());
        assert_eq!(doc.p, before, "read only");
        let pr = run(&mut doc, "period_report", json!({ "period": "week" })).unwrap();
        assert!(pr["from"].as_str().unwrap().starts_with("2026-"), "{}", pr["from"]);
        assert!(run(&mut doc, "milestone_trend", json!({})).unwrap().is_array());
        let ev = run(&mut doc, "earned_value", json!({})).unwrap();
        assert!(ev["bac"].as_f64().is_some() && ev["status_date"] == "2026-11-20", "{ev}");
        // Health settings.
        run(&mut doc, "set_health_settings", json!({ "limits": { "high_float": 30 }, "weights": { "resources": 1 } })).unwrap();
        let h = run(&mut doc, "get_health_settings", json!({})).unwrap();
        assert_eq!((h["limits"]["high_float"].as_f64(), h["weights"]["resources"].as_f64()), (Some(30.0), Some(1.0)));
        assert!(run(&mut doc, "set_health_settings", json!({ "weights": { "nosuch": 1 } })).is_err());
        // Levelling, Update Project, split, interim, the constraint log and usage.
        assert!(run(&mut doc, "level_preview", json!({})).unwrap()["finish"].is_string());
        run(&mut doc, "level_resources", json!({})).unwrap();
        run(&mut doc, "clear_levelling", json!({})).unwrap();
        let before = doc.p.clone();
        let o = run(&mut doc, "optimise_resources", json!({ "iterations": 12 })).unwrap();
        assert!(o["options"].as_array().unwrap().iter().any(|c| c["option"] == "levelling") && o["picked"].is_string(), "{o}");
        assert_eq!(doc.p, before, "read only");
        run(&mut doc, "apply_resource_option", json!({ "option": "finish", "iterations": 12 })).unwrap();
        assert!(doc.p.optimise.is_some());
        assert!(run(&mut doc, "apply_resource_option", json!({ "option": "fastest" })).is_err());
        run(&mut doc, "clear_levelling", json!({})).unwrap();
        run(&mut doc, "update_project", json!({ "through": "2026-11-20" })).unwrap();
        let long = { let c = Calc::new(&doc.p, "%d-%b-%y", d(2026, 11, 13)); (0..doc.p.tasks.len()).find(|&i| !c.s.summary[i] && doc.p.tasks[i].pct == 0.0 && doc.p.tasks[i].dur >= 3 * doc.p.day_min).unwrap() };
        let lu = doc.p.tasks[long].uid;
        run(&mut doc, "split_task", json!({ "uid": lu, "after": "1d", "gap": "2d" })).unwrap();
        assert_eq!(doc.p.tasks[long].splits.len(), 1);
        run(&mut doc, "save_interim", json!({ "n": 1 })).unwrap();
        assert!(doc.p.tasks[0].custom.contains_key("start1"));
        let li = run(&mut doc, "set_constraint_log_item", json!({ "uid": b, "kind": "Material", "text": "Pipe spools on site", "need": "2026-12-01" })).unwrap()["entry"].as_u64().unwrap();
        assert_eq!(run(&mut doc, "list_constraint_log", json!({})).unwrap()[0]["status"], "Open");
        run(&mut doc, "set_constraint_log_item", json!({ "id": li, "remove": true })).unwrap();
        assert!(doc.p.log.is_empty());
        assert!(run(&mut doc, "resource_usage", json!({ "by": "resource", "unit": "week" })).unwrap()["periods"][0].is_string());
        assert!(run(&mut doc, "resource_usage", json!({ "by": "trade" })).unwrap()["trades"].is_array());
        assert!(prompt("status_report", &json!({})).unwrap().contains("month") && prompt("nope", &json!({})).is_err());
    }
    #[test]
    fn resources_calendars_codes_fields_filters_and_outline() {
        let mut doc = plan();
        let names: Vec<String> = tools().as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert!(names.len() >= 50 && names.iter().collect::<std::collections::HashSet<_>>().len() == names.len(), "{} tools, names unique", names.len());
        let t: Vec<u64> = run(&mut doc, "get_tasks", json!({ "filter": "not_started" })).unwrap()["tasks"].as_array().unwrap().iter().map(|x| x["uid"].as_u64().unwrap()).collect();
        let (a, b) = (t[0], t[1]);
        // Resources and assignments: one Undo step each.
        let r = run(&mut doc, "add_resources", json!({ "resources": [{ "name": "Rigger", "max": "300%", "rate": 55 }, { "name": "Grout", "kind": "material", "label": "m3" }] })).unwrap();
        let rig = r["added"][0]["uid"].as_u64().unwrap();
        let k = doc.p.res_idx(rig as u32).unwrap();
        assert_eq!((doc.p.resources[k].max, doc.p.resources[k].rate), (3.0, 55.0));
        assert!(run(&mut doc, "add_resources", json!({ "resources": [{ "name": "rigger" }] })).is_err(), "names are unique");
        run(&mut doc, "assign_resource", json!({ "uids": [a, b], "resource": "Rigger", "units": "200%" })).unwrap();
        run(&mut doc, "assign_resource", json!({ "uids": [a], "resource": "Grout", "units": "4" })).unwrap();
        let on_a = run(&mut doc, "get_assignments", json!({ "uid": a })).unwrap();
        assert!(on_a.as_array().unwrap().iter().any(|x| x["resource"] == "Rigger" && x["units"] == "200%"), "{on_a}");
        assert_eq!(run(&mut doc, "get_assignments", json!({ "resource": "rigger" })).unwrap().as_array().unwrap().len(), 2);
        run(&mut doc, "unassign_resource", json!({ "uids": [b], "resource": "Rigger" })).unwrap();
        assert_eq!(run(&mut doc, "get_assignments", json!({ "resource": "Rigger" })).unwrap().as_array().unwrap().len(), 1);
        assert!(run(&mut doc, "list_resources", json!({})).unwrap().as_array().unwrap().iter().any(|x| x["name"] == "Grout"));
        // Calendars and exceptions.
        run(&mut doc, "add_calendar", json!({ "name": "Six days", "week": { "sat": "07:00-12:00" } })).unwrap();
        run(&mut doc, "set_calendar", json!({ "name": "six days", "add_exceptions": [{ "name": "Shutdown", "from": "2026-12-24", "to": "2026-12-26" }] })).unwrap();
        let cal = run(&mut doc, "get_calendar", json!({ "name": "Six days" })).unwrap();
        assert_eq!((cal["week"]["sat"].as_str().unwrap(), cal["exceptions"][0]["to"].as_str().unwrap()), ("07:00-12:00", "2026-12-26"));
        run(&mut doc, "set_resource_fields", json!({ "resource_uid": rig, "fields": { "calendar": "Six days" } })).unwrap();
        assert!(run(&mut doc, "delete_calendar", json!({ "name": "Six days" })).unwrap_err().contains("use"));
        assert!(run(&mut doc, "set_calendar", json!({ "name": "Six days", "week": { "mon": "8-5" } })).is_err(), "a bad time changes nothing");
        // Activity codes, custom fields, constraints, deadlines and notes.
        run(&mut doc, "define_code", json!({ "name": "Area", "values": [{ "value": "U-100", "desc": "Unit 100" }, "U-200"] })).unwrap();
        run(&mut doc, "set_task_codes", json!({ "uids": [a, b], "code": "area", "value": "U-100" })).unwrap();
        assert!(run(&mut doc, "set_task_codes", json!({ "uids": [a], "code": "Area", "value": "U-999" })).is_err());
        run(&mut doc, "define_code", json!({ "name": "Zone", "rename_from": "Area" })).unwrap();
        assert_eq!(run(&mut doc, "list_codes", json!({})).unwrap()[0]["values"][0]["tasks"], 2);
        assert!(run(&mut doc, "define_custom_field", json!({ "key": "text31" })).is_err());
        run(&mut doc, "define_custom_field", json!({ "key": "text1", "alias": "Vendor", "lookup": ["Acme", "Beta"], "restrict": true })).unwrap();
        run(&mut doc, "set_task_fields", json!({ "uid": a, "fields": { "c:text1": "Acme" } })).unwrap();
        assert_eq!(run(&mut doc, "list_custom_fields", json!({})).unwrap()[0]["tasks_with_value"], 1);
        run(&mut doc, "set_constraint", json!({ "uids": [b], "type": "SNET", "date": "2027-01-04" })).unwrap();
        run(&mut doc, "set_deadline", json!({ "uids": [b], "date": "2027-02-01" })).unwrap();
        let ib = doc.p.idx(b as u32).unwrap();
        assert_eq!((doc.p.tasks[ib].constraint, doc.p.tasks[ib].cdate, doc.p.tasks[ib].deadline), (Constraint::SNET, Some(d(2027, 1, 4)), Some(d(2027, 2, 1))));
        assert!(run(&mut doc, "set_constraint", json!({ "uids": [b], "type": "MFO" })).is_err(), "a dated constraint needs its date");
        run(&mut doc, "set_task_notes", json!({ "uid": a, "notes": "Vendor confirmed." })).unwrap();
        // Columns of the task sheet: by name or key, after a column, hidden again.
        let shown = run(&mut doc, "set_columns", json!({ "show": ["Baseline Start", "b0finish"], "after": "finish" })).unwrap();
        let v: Vec<&str> = shown.as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
        let f = v.iter().position(|x| *x == "finish").unwrap();
        assert_eq!(&v[f..f + 3], ["finish", "b0start", "b0finish"], "{v:?}");
        run(&mut doc, "set_columns", json!({ "hide": ["b0finish"] })).unwrap();
        assert!(run(&mut doc, "get_columns", json!({})).unwrap().as_array().unwrap().iter().any(|x| x["key"] == "b0finish" && x["hidden"] == true));
        assert!(run(&mut doc, "set_columns", json!({ "show": ["nosuch"] })).is_err() && run(&mut doc, "set_columns", json!({ "hide": ["name"] })).is_err());
        assert_eq!(run(&mut doc, "set_task_notes", json!({ "uid": a, "notes": "Crane booked.", "append": true })).unwrap()["notes"], "Vendor confirmed.\nCrane booked.");
        // Filters: by name, and by rules on any field (codes and custom fields too).
        assert!(run(&mut doc, "list_filters", json!({})).unwrap().as_array().unwrap().iter().any(|f| f["name"] == "Critical"));
        assert!(run(&mut doc, "filter_tasks", json!({ "name": "Critical" })).unwrap()["total"].as_u64().unwrap() > 0);
        let f = run(&mut doc, "filter_tasks", json!({ "rules": [{ "field": "code:Zone", "test": "equals", "value": "U-100" }], "fields": ["c:text1"] })).unwrap();
        assert_eq!(f["total"], 2, "{f}");
        assert!(run(&mut doc, "filter_tasks", json!({ "rules": [{ "field": "nosuch", "test": "equals", "value": "1" }] })).is_err());
        // Outline: indent, outdent and move, each one Undo step.
        let i = (1..doc.p.tasks.len()).find(|&i| doc.p.tasks[i - 1].level == doc.p.tasks[i].level && doc.p.tasks.get(i + 1).is_none_or(|n| n.level <= doc.p.tasks[i].level)).unwrap();
        let (x, lvl) = (doc.p.tasks[i].uid, doc.p.tasks[i].level);
        run(&mut doc, "indent_tasks", json!({ "uids": [x] })).unwrap();
        assert_eq!(doc.p.tasks[i].level, lvl + 1);
        run(&mut doc, "outdent_tasks", json!({ "uids": [x] })).unwrap();
        assert_eq!(doc.p.tasks[i].level, lvl);
        let n = doc.undo_len();
        run(&mut doc, "move_tasks", json!({ "uids": [b], "direction": "up", "rows": 1 })).unwrap();
        assert_eq!(doc.undo_len(), n + 1);
        run(&mut doc, "undo", json!({})).unwrap();
        assert_eq!(doc.p.idx(b as u32).unwrap(), ib);
        run(&mut doc, "delete_resources", json!({ "resource_uids": [rig] })).unwrap();
        assert!(doc.p.res_idx(rig as u32).is_none());
        assert!(run(&mut doc, "define_code", json!({ "name": "Zone", "remove": true })).is_ok() && doc.p.codes.is_empty());
        run(&mut doc, "delete_custom_field", json!({ "key": "text1" })).unwrap();
        assert!(doc.p.tasks.iter().all(|t| !t.custom.contains_key("text1")));
    }
    #[test]
    fn assistants_list_the_views_library_and_use_items_but_never_delete_them() {
        use crate::viewlib::{Item, Library};
        let mut doc = plan();
        let it = |id: &str, kind: &str, name: &str, body: Value| Item { id: id.into(), kind: kind.into(), name: name.into(), body, ..Default::default() };
        let mut lib = Library { items: vec![it("f1", "filter", "Critical, not started", json!({ "rules": [{ "field": "critical", "test": "equals", "value": "Yes" }] })), it("g1", "group", "By trade", json!({ "fields": ["code:Trade"] }))], ..Default::default() };
        crate::viewlib::tidy(&mut lib);
        let shared = [Item { shared: true, ..it("t1", "table", "Short", json!({ "cols": [["name", 200], ["start", 90]] })) }];
        let v = view_library(&doc.p, &lib, &shared, &json!({}));
        assert_eq!(v["items"].as_array().map(Vec::len), Some(3));
        assert_eq!((v["items"][0]["status"].as_str(), v["items"][2]["shared"].as_bool()), (Some("not"), Some(true)));
        assert_eq!(view_library(&doc.p, &lib, &shared, &json!({ "kind": "group" }))["items"][0]["holds"], "code:Trade");
        let n = doc.history_names(99).0.len();
        let r = use_library(&mut doc, "%d-%b-%y", &lib, &shared, &json!({ "ids": ["f1", "t1"] })).unwrap();
        assert_eq!((r["added"].as_array().map(Vec::len), doc.history_names(99).0.len()), (Some(2), n + 1), "one Undo step");
        assert_eq!(view_library(&doc.p, &lib, &shared, &json!({ "search": "critical" }))["items"][0]["status"], "in");
        // The same name, something different: refused without on_clash; with it, kept both.
        lib.items[0].body["rules"][0]["value"] = json!("No");
        crate::viewlib::tidy(&mut lib);
        assert!(use_library(&mut doc, "%d-%b-%y", &lib, &shared, &json!({ "ids": ["f1"] })).is_err_and(|e| e.contains("on_clash")));
        use_library(&mut doc, "%d-%b-%y", &lib, &shared, &json!({ "ids": ["f1"], "on_clash": "both" })).unwrap();
        assert_eq!(doc.p.ui["filters"][1]["name"], "Critical, not started (2)");
        assert!(use_library(&mut doc, "%d-%b-%y", &lib, &shared, &json!({ "ids": ["nope"] })).is_err());
        assert_eq!(lib.items.len(), 2, "nothing here deletes library items");
        assert!(!tools().as_array().unwrap().iter().any(|t| t["name"].as_str().is_some_and(|n| n.contains("library") && (n.starts_with("delete") || n.starts_with("remove")))));
    }
}
