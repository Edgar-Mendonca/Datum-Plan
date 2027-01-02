# Changelog

## 0.14.18 — 2027-01-02

**Working calendars in the 4D file.** The 4D file (`<plan>.d4d.json`) now carries the working calendars of its tasks, so Datum Layout can measure planned % in working time, the same as the plan does, without guessing which days are worked.

- A new `calendars` list gives each calendar's name, its week (the working periods of each weekday, Monday first, such as `[["08:00","12:00"],["13:00","17:00"]]`, or `[]` for a day off) and its exceptions as plain dated ranges. An empty `work` is a holiday; periods replace that day's hours, for an extra working Saturday or a short day.
- Each task has a `calendar` field that points into `calendars`.
- Which calendar a task gets: the one it was scheduled on.
  - Its own calendar, else the project calendar.
  - `24 Hours` for an elapsed task.
  - Its resource's calendar for a resource-dependent task.
  - With resource calendars on, its first person's working time, their leave included.
- Only the calendars that are used are written, the project calendar first.
- The exceptions cover the tasks' dates from a year before the first to a year after the last.
- The format stays 1, and `calendar_day_minutes` is kept. A reader of a file without `calendars` assumes Monday to Friday, 08:00–12:00 and 13:00–17:00 for an eight-hour day.
- The preview in **Schedule › 4D Link** now measures % in progress on each task's own calendar rather than the project calendar. This matters only for tasks on another calendar.
- `docs/formats/4d-link.md` documents the calendars and gives a second worked check with a holiday and an extra working Saturday. The worked example `docs/examples/pumps.d4d.json` is rewritten, and its first suction line is still at 50 % planned on 8 January.

## 0.14.17 — 2027-01-01

**4D link with Datum Layout.** **Schedule › 4D Link** links the tasks to the objects of a plant model made in Datum Layout: equipment, lines and the valves and fittings on them, steel, racks, decks and stairs. **Choose Model…** reads a `.dlayout` file; the plan keeps its objects (kind, tag, area, line), so the links and checks work without the file, and **Re-read** reads it again and lists what was added, removed or renamed. Objects are found by their uid, or, when the uid has changed (a fresh copy of a model), by their type, kind and tag, and the dialog says which were **found by tag**. Link objects to the tasks selected in the task sheet by hand, with a **role**: **Build** (the object appears when the task finishes), **Temporary** (there from the task's start to its finish: scaffolding, a temporary spool) or **Remove** (taken away when it finishes); or write **rules** that link many at once by kind, area, tag or line number with `*` and `?` wildcards (`pump`; `P-1*`; `*-1001-*`), read from the top, the first that matches an object linking it and a link made by hand winning. **Checks** lists objects linked to no task, tasks that should have objects and have none (by an activity code such as `Trade=Piping`, or under chosen summaries), links whose object has gone from the model, objects in two tasks at once with different roles, and rules that match nothing, each with its tasks and objects. **Preview** shows the model without 3D: a date slider over the days anything changes, a day or a week at a time, or **Play**, planned (the baseline) or now (actual and forecast), with the objects not started, in progress (with %), complete, temporary and removed on that day, by area and kind, and the tasks under way. **Export 4D File** writes `<plan>.d4d.json`, the file Datum Layout reads to play the build sequence on the model (the format is open and documented in `docs/formats/4d-link.md`, with a worked example); tick **Write the 4D file on save and Update Period** to keep it beside the plan. Every change is one Undo step.

Also: the sheets read the objects as the **Model4D** table (`=COUNTIF(Model4D[State],"complete")`); report packs have a **4D progress** item (the objects by state per area on the status date, and the checks); an AI assistant can `list_model_objects`, run `link_4d_check` (with the states on a date) and `add_4d_rule`; the command line has `datum-cli link4d FILE [--model M.dlayout] [--export OUT.d4d.json] [--check] [--save OUT|--in-place] [--json]` (exit 1 with `--check` when a check finds something). A plan with 100,000 tasks and a model of 200,000 objects reads the model in 0.3 s and keeps an edit as quick as without it. A new `link4d` suite in the reference corpus (3 cases, 28 values).

**Two examples to learn from.** **File › New** has two example plans, each with a note on its views: **Building fit-out: takt and line of balance**, a four-storey building planned by the Takt Planner as a train of five trades with a buffer, four weeks in, where the services crew has caught up with the partitions and the line of balance says so; and **Plant construction: 4D**, the construction of Datum Layout's example plant *Pump suction and discharge*, linked to the model's objects by rules (so it also links to a fresh copy of the example), with its checks, the date preview and the 4D file. `docs/examples/4d-and-takt.md` walks through both.

## 0.14.16 — 2027-01-01

**Line of balance.** For repetitive work (the floors of a building, the units of a housing scheme, the zones of a plant) the Time-Location view has a second mode: **Chainage / Locations** switches between the route (as before; plans and files open and draw the same) and the **line of balance**, the locations up the side, time along the bottom and a flow line for each trade (crew) through each location's start and finish, solid as planned (the baseline, when the tasks have one) and dashed as now (actual dates and the forecast), with today's line and the status date. **Schedule › Line of Balance** opens it. **Level** picks the level of the breakdown drawn (Automatic: the level most tasks are on, or the deepest with at most 300 locations) and **Lines by** groups the tasks into trades by an activity code (a code named Trade or Crew is chosen by itself), by resource or by WBS. Beside the chart, and marked on it, the warnings: a trade that **catches up** with the one ahead (it starts in a location before the one ahead has left) or **passes** it, with the location and the date; a buffer under **Min. buffer** (working days, or locations ahead); two trades in one location at once when **One trade per location** is ticked; a crew that **leaves** for longer than **Max. gap**. Click a warning to select its tasks; double-click to show them in the Gantt chart. Under the chart each trade's production rate (the locations' quantity, or the number of locations, per working day) as planned, as now and as achieved, and **What if the rate were**: the trade's new finish at another rate and whether it would then catch up with the trade ahead, read only and drawn dotted on the chart.

**Locations.** **Schedule › Locations** holds the plan's location breakdown (Site › Block A › Level 1 › Zone 1a): add, rename, move and delete locations, each with an optional quantity and unit and an optional chainage (a task without its own chainage takes its location's in the route view); put the selected tasks in a location (tasks under a summary with one take it); or **use an activity code as locations** (a location for each value, each task with a value placed in it), so a plan that codes its floors needs no retyping. A **Location** column shows and sets it (by name or path). Every change is one Undo step.

**Takt planning.** **Schedule › Takt Planner**: takt zones (locations, in order), a takt time in working days, a start, and the train of trades in order, each with its takts, crew, resource and buffer takts. The takt grid shows each zone by takt period, coloured by trade, with the finish. **Generate** writes a task per trade and zone under a summary for the train and one per trade, with the location, the Trade code and the crew, linked (each trade through the zones in order; the next trade in a zone after this one plus its buffer takts as a lag), as one Undo step. **Update** on an existing train changes the same tasks, matched by train, trade and zone: nothing is duplicated, tasks for removed trades or zones go, work under way keeps its actuals (and stays, under the train, when its trade or zone is removed), and links to tasks outside the train are kept.

Also: the sheets read the breakdown as the **Locations** table (`=Locations[Tasks]`); report packs have a **Line of balance** item (the chart and its warnings); an AI assistant can `list_locations`, read the `line_of_balance` (with a what-if rate) and `generate_takt` (with a preview); the command line has `datum-cli lob FILE [--level N] [--group resource|wbs|code:NAME] [--buffer DAYS] [--buffer-locs N] [--one-trade] [--gap DAYS] [--json]` and `datum-cli takt FILE --spec SPEC.json [--save OUT|--in-place] [--json]` (it prints the takt grid). XML, XER and the other exchange formats have no place for locations: they are kept in the .dplan and the export and `convert` say so. A new `linear` suite in the reference corpus (3 cases, 19 values).

## 0.14.15 — 2026-12-30

**Optimise Resources.** Levelling delays tasks in one order, so the finish it gives depends on that order. **Resource › Optimise Resources** (beside Level All) searches for a better one: it places the work again in many orders (least float, latest finish, latest start, the longest path to the end, the biggest demand for people, the most successors, today's levelling order, then seeded variations of the best and a short search on the chain that holds the finish), pulls each placement tight from both ends (forward-backward justification), and keeps every person and crew within capacity on every day, counted as Manpower and the usage views count it. Calendars (the project's and each person's), links with their lags, constraints and progress are kept: started and finished work, manual tasks, tasks fixed on their dates and tasks of priority 1000 never move. The dialog offers four options, **Shortest finish**, **Lowest peak** (the fewest people at once), **Best balance** and **Today's levelling** for reference, each with its finish, its peak per resource, the delay it adds and the tasks it moves; a chart of every candidate's finish against its peak with the front joined up; **What holds the finish** (the chain of tasks, each waiting for a resource busy on another task or for its predecessor); and **One more unit**, how many days one more person on each resource of the chain would gain. **Finish no later than** picks the lowest peak that still meets a date. **Compare** lists the tasks an option moves; **Apply** writes it as levelling delays, so the logic is untouched, it is one Undo step and **Clear Leveling** takes it out. The settings (objective, time budget, candidates, seed, finish limit) are kept in the plan; the same plan and settings give the same answer on every computer, and the dialog says when the time budget stopped the search first. `datum-cli optimise FILE [--objective finish|peak|balanced] [--budget MS] [--iterations N] [--seed N] [--finish-by DATE] [--save OUT|--in-place] [--json]` gives the same from the command line, an AI assistant proposes the options with `optimise_resources` and applies one with `apply_resource_option`, and report packs have a **Resource optimisation** item (the options and the chain).

**Levelling fixes found on the way.** Level All left a person over capacity when work that cannot move (a started task) already filled the day: the first task in the levelling order always kept its place. It now moves past such work. A task with priority 1000 is now never levelled (it was levelled like any other).

## 0.14.14 — 2026-12-28

**A reference corpus, published.** 48 small plans whose values were worked out by hand, in nine suites: critical path and date math (every link type with leads and lags, a nested WBS, manual and elapsed work, early and late dates, total and free float), calendars (5-, 6- and 7-day weeks, a night shift across midnight, overlapping shifts counted once, holidays, a leap day, a two-week closure, task and person calendars that never meet), resources and work (one and two people, fixed units, work and duration, a contour that conserves work, costs that add up), baseline and earned value (PV, EV, AC, SPI, CPI, EAC and earned schedule, N/A where a value is undefined), several plans (a synthetic master with four equipment packages, two with the same name and one listed twice, contract against forecast delivery, 8 h and 16 h days, an inactive branch), exchange (XML and XER out and back to the minute, and what a format cannot hold), risk (no uncertainty gives the deterministic finish; a uniform task the analytical mean at a fixed seed), closed periods and the ledger (three reporting periods, a correction, missing and stale register data) and reporting (the same figure in every output). Each value carries the arithmetic that gives it; each case its source, the settings it depends on and its input's checksum. `datum-cli verify` runs it (`--suite`, `--json`, `--md`), every build runs it, and the results, the benchmark times at 1,000, 10,000 and 100,000 tasks and how to submit an independent case are in `docs/quality/`. Cases written by the project and cases supplied by others are counted apart, never added together; a value whose reference was not supplied is *not run*, never *pass*. The readme no longer claims agreement with another tool that the corpus does not show.

**One figure, the same everywhere.** The finish, baseline finish, variance, % complete (by duration, work and physical), progress against plan, SPI, CPI, EAC, the float of the critical path, budget totals, open issues, man-hours planned and earned and the health score now come from one place, at a stated precision (dates as days, variance and float to 0.1 day, percentages to 0.1 %, indices to 0.01, money to the currency's decimals). The window's report figures, Sheets (a new `Figures[…]` table and the `=SPI`-style names), the exported workbook (a new *Figures* sheet), report packs (key figures and placeholders) and `datum-cli info` (a new `figures` object) read the same values; a test compares them for plans with costs, several plans and the edge cases. A figure that cannot be worked out (an empty plan, milestones only, everything inactive, no baseline, nothing assessed) reads — in every output, never 0 in one place and blank in another.

**Closed periods keep an unchangeable record.** Closing a period now stores the period's figures as every report shows them, the plan's source hash, the report-template version, what was missing or stale at the status date (a Document or Procurement Register switched on but empty, or not updated for two periods: said, never counted as 0) and a **change ledger**: each task whose dates moved since the previous closed period (the baseline for the first), with its start and finish before and after, what drove it (the driving predecessor and link, or a tie), calendar, status and remaining-work changes, tasks added and deleted, and the shared-plan save or revision it came from with its author and acceptance. No later edit can change a closed period; **Correct…** reopens one only by a correction that keeps the original figures beside the corrected ones, with the reason, author and date, and marks it *Corrected*. **Progress › Closed Periods** shows every period, its figures and its ledger; **Export…** writes it as a workbook or CSV. A report pack can report a past period (**Period**): its key figures and the new **Change ledger** item come from the record, with the period's status date, and the files come out byte for byte the same. `datum-cli ledger FILE [--period N]` and the AI tool `get_period_ledger` read it too.

**Quality benchmark.** **Schedule › Check › Quality Benchmark** (and `datum-cli quality FILES|DIR`) compares the schedule-quality figures of several plans side by side: the health score, logic density, missing logic, high and negative float, constraints, open issues by severity, failing checks and every check's share, for a master's subplans or a folder's plans, with each plan's trend over its own closed periods. Plans that cannot be read, or whose status date lags the others by more than two weeks, are listed as such, never left out.

**Fixes found on the way.** Closed periods stored % complete with each task's % cut to a whole number (33.3 % recorded as 33 %), and so did the "Now" point of the windows analysis; both now store the figure every report shows. Report packs showed the finish variance and the float rounded to whole days while the window showed them to the minute; they now share one precision. Without a status date, period reports, the Project Dashboard and the man-hours report worked out the day progress is measured at once per task (35 s at 100,000 tasks; now 55 ms); and the change record, the period result and the ledger found each moved task's driver by searching every link (59 s to close a period at 100,000 tasks; now 1.3 s).

## 0.14.13 — 2026-12-28

**The command line, without the window.** A plan's routine work now runs from a script or a scheduled job. `update FILE --status-date D` is Update Period without the window: progress from a sheet in the columns **Update from Spreadsheet** reads (`--progress`), timesheet hours (`--hours`), the new status date, the reschedule and the threshold check, and the period closed with `--close`, all as one operation; it prints the finish before and after, tasks started and finished, and issues raised and cleared. `--dry-run` shows it and saves nothing. `check FILE` gives the health score, the failing checks and the threshold breaches, with an exit code a script or CI can act on (`--fail-on high|medium|low|any|none`, `--min-health N`). `convert IN OUT` goes from any format Datum Plan reads (.dplan, .xml, .xer, .pmxml, .mpx, .mpp, .csv, .xlsx, .json) to any it writes, by extension, and lists what the output cannot hold. `baseline`, `level` and `compare A B` (the change record) join them, and `run SCRIPT.json` runs a batch of steps (update, check, apply, export, pack, save…) over plans named by a pattern such as `plans/*.dplan`, stopping at the first failure unless `"keep_going": true`, with a short log per plan.

**One table, the same everywhere.** Every command has `--help` (its options and JSON fields, from the same table the command reads), `--quiet` and stable `--json` fields. Exit codes: 0 ok, 1 a check found something at or above its level, 2 a usage, file or plan error. A plan is saved only where `--save OUT` names a file or `--in-place` is given, through the window's own save (written whole, then put in place, and refused when someone else saved the file meanwhile); a plan from a newer version is refused with the window's message. The installed app runs the same commands with no window: `"Datum Plan.exe" --cli check plan.dplan`, so a computer with only the app needs no second download.

**Report packs: the status-date line.** Every chart over time in a pack (S-curve, earned value, SPI and CPI trend, milestone trend, cash flow, man-hours, funding, the registers' progress, HSE) draws a dashed line at the status date, labelled with the date, in the presentation, the document and the preview. The item's **Status-date line** box turns it off.

**Report packs: the company template, further.** An item's placeholder such as `{S-Curve}` on a paragraph of its own in the company template's own text (the document's title page, a text box on a presentation layout) now becomes that item there; inside a sentence it stays and is listed, as before. Charts take the template's chart look: its theme colours for the series in order, its fonts, and, when it holds a chart of its own, that chart's series colours, line widths, gridlines and legend position. **Chart style** (beside the company files) chooses **Company template** (the default) or **Pack look**.

## 0.14.12 — 2026-12-28

**Saved views library.** A good layout such as "Look-ahead 3 weeks", or a filter such as "Critical by trade", is now built once and used in every plan. **View › Layouts ▾ › Views Library…** keeps layouts, tables, filters, groups and bar styles on this computer, outside any plan. **Mine** is your own library, **Shared** shows the items in your team's shared folder (its `.dviews` files, read-only, marked Shared), and **This plan** lists the plan's own views. Filter by kind or search by name.

**Save and use.** In **This plan**, tick views and press **Save to Library**: a layout takes the table, filter and group it uses along with it, so it works in a plan that lacks them. In **Mine** or **Shared**, tick items and press **Use in Plan**: they are copied into the plan in one Undo step. When the plan already has something different under a name, you choose **Replace**, **Keep Both** ("Name (2)") or **Skip**. An item that names custom fields or activity codes the plan does not have still comes in: those columns, filter conditions, groups and sorts are listed and left out, never an error.

**Kept in step, never by itself.** Each copy in a plan remembers the library item it came from, and every item says **In this plan**, **Differs** (with whether the plan or the library changed since) or **Not in this plan**. **Update from Library** and **Update Library from Plan** go item by item. **Rename…** and **Delete** change only your own library; plans keep their copies.

**New plans and sharing.** Tick **Add to new plans** and every new blank plan, and every plan made from a template, starts with the item; opening an existing plan never changes it. **Export…** writes items (and what their layouts use) to a `.dviews` file to send or to put in the shared folder; **Import…** takes one in. Group Definition gains **Save group**, so a grouping is kept in the plan by name (and listed under Group by) like a saved filter. AI assistants can list the library and use its items in the plan (`list_view_library`, `use_library_item`); they never delete library items. `datum-cli views FILE [--library PATH] [--json]` lists the plan's views and whether each is in a library.

## 0.14.11 — 2026-12-28

**Issues raised by thresholds.** **Report › Issues** (also in the sidebar, under **Risk & quality**) is the plan's issues register, fed by threshold rules. A rule watches a figure the plan already works out and raises an issue when it passes a limit you set: total float (negative or near-critical), finish slip against the baseline, a protected date the forecast passes, milestone slip, SPI or CPI, a budget account forecast over its budget, a funding shortfall, an overdue document, an order late for its need date, the HSE incident rate, the health score or a failing schedule check, and tasks with no progress past their start. Each rule has a comparison, a limit, a scope (the whole plan, a WBS branch, the tasks of a filter), a severity and an owner. The obvious ones are on from the start (negative float, protected dates, milestone slip, SPI, forecast over budget, funding); the rest wait for you to switch them on. The Rules pane shows how many breaches each rule finds now, on or off, and **Add Rule…** makes one of your own, such as near-critical float under 10 days.

**Checking.** **Check Now…** shows what a check at the status date would do first, "N new, M cleared, K back", and **Raise Issues** makes it in one Undo step. Each breach is one issue (IS-001…), kept by its rule and what it is about, so checking again never makes a second one: a new breach raises an Open issue with its owner and a due date, a breach the plan has cleared marks its issue "Cleared by the plan" with the date, and a breach that comes back reopens the same issue with a note. Closing an issue stays your decision. **Update Period** has a new **Thresholds** step that checks the rules at the new status date in the same Undo step.

**The register.** Each issue shows its title, the rule that raised it (or that you added it by hand), what it is about (click it to go to the task), severity, owner, status (Open, In progress, Resolved, Closed), raised and due dates, and the measure when raised against the limit and now. Filter by status, severity and owner. **New Issue…** adds one by hand; **Notes** keeps each issue's history of actions, decisions and status steps, which are only ever added, never rewritten.

**Everywhere else.** Export writes the register as a workbook or CSV. Report packs gain **Open issues** and **Issues raised and cleared this period**; dashboards can show **Open issues by severity**; in Sheets, `Issues[…]` holds the register (`=COUNTIFS(Issues[Severity],"High",Issues[Status],"Open")`). In a shared plan issues merge issue by issue, and one added on both sides is kept twice, never lost. AI assistants can list the issues, preview a check, add an issue and add notes; closing an issue stays with you. `datum-cli issues FILE --check` prints the register and what a check would do.

## 0.14.10 — 2026-12-27

**Budget by cost account.** **Report › Budget** (also in the sidebar, in a new **Cost** section) holds the plan's approved budget. Each cost account is a WBS item, usually a summary task: it covers the tasks under it that no deeper account covers, and accounts add up through the WBS. Contingency and management reserve are lines of their own. For each account you see the original budget, the approved changes, the current budget, changes still pending, and against it the baseline cost, the forecast at completion (EAC), the actual cost to date and the committed cost (orders placed in the Procurement Register). Budget less forecast is red when the forecast passes the budget and amber within 5 % of it. The cost of tasks under no account shows as Unallocated, so the totals always match the plan.

**Budget changes.** **New Change…** raises a change as a Draft: an increase or decrease of one account, or a transfer from one account to another, which is how contingency and reserve are drawn down. A change has a number (BC-001…), a date, a title, a reason, who raised it, and can name tasks and a variation of the Contract Register. Submit it, then Approve or Reject: Datum Plan asks first and records who decided and when. Only approved changes move the current budget, and a transfer is approved only when the money is there. Approved and rejected changes never change again, and once a change is approved the original budgets are fixed too: a correction is a new change. The log shows each account's budget after every approved change.

**Funding.** Add each funding source (owner equity, a loan, a grant) with the amounts available from each date. A chart and a table compare, week by week or month by month, the funds available so far with the planned spend (the baseline cost) and the forecast spend, and mark the periods where the forecast passes the funds.

**Everywhere else.** Export writes the accounts and the change log as a workbook (or one of them as CSV); Import reads original budgets back by Activity ID, WBS number or name, with a preview, and sets nothing until you say so. Report packs gain **Budget summary**, **Budget changes** and **Funding vs spend**; dashboards can show **Funding vs spend**; in Sheets, `BudgetAccounts[…]`, `BudgetChanges[…]` and `Funding[…]` hold the figures (`=SUM(BudgetAccounts[Current budget])`). In a shared plan, budget changes merge change by change, and a change added on both sides is kept twice, never lost. AI assistants can read the budget and the log and add changes as Drafts; approving stays with you, in the window. `datum-cli budget FILE` prints the budget. A deleted WBS item keeps its budget, marked as deleted, until you move it with a transfer.

## 0.14.9 — 2026-12-27

**Calendars that never meet are flagged.** With resource calendars on, a task on a day-shift calendar worked by a person on a night-shift calendar used to be scheduled on the task's calendar without a word. Datum Plan now looks for the time both calendars really share, exceptions included (a Saturday both work, say), and schedules there. When they share none, the task still keeps its own calendar for that person so its dates can be worked out, but it now shows the new **Calendars never meet** indicator and **Check Schedule** lists it under *Calendars that never meet*.

**Working hours that overlap count once.** Two working periods that overlap or touch on the same day (08:00–12:00 and 10:00–14:00) now count as one period (08:00–14:00, six hours, not eight). Calendars are tidied this way when you edit them, when a plan opens and when you import XML, XER, PMXML, MPX or .mpp files.

**Long exceptions hold for their whole length.** An exception (a shutdown, a long leave) is now kept as a date range, however long; before, only its first ten years or so counted. Where two exceptions cover the same day, the one lower in the list holds, as before.

**Levelling sees split tasks' pauses.** Levelling counted a split task's pause as working time, so other work for the same person in the pause looked overbooked and was delayed. It now uses the same day-by-day work as Manpower and the usage views: the pause is free.

**Baseline man-hours stay as baselined.** Setting a baseline now also keeps who did the work and their trade at that time. Man-hours by package and discipline read that, so removing or changing people later no longer changes the baseline's hours or moves them to another trade. For plans baselined before this version, baseline work on a task with no one assigned now shows under **Unassigned** instead of disappearing.

**Packages with the same name stay apart.** In a master with subplans, two plans with the same name were added together into one package, counted twice in the totals. Packages are now told apart by each plan's permanent identity; a repeated name is shown as "Package (2)". Totals are the sum of the packages. The Manpower view, the man-hours workbook, HSE, report packs and the AI tools all follow.

**Inactive phases are left out of linked progress.** A task under an inactive summary no longer counts in the progress another plan reads through a link (it was already left out of the schedule).

**Files from a newer version are refused.** Opening a plan saved by a newer version of Datum Plan now says so, names the file format it needs and asks you to update (File › Updates); the file is never opened and saved over. The same goes for shared-folder reloads, linked plans, revisions and Compare.

**Calendar export (.ics).** Each event's ID now holds the plan's own identity and the task's, so two plans never share an event and exporting the same plan again updates its events even after renaming it. Text is escaped and long lines are folded as the iCalendar standard asks.

**Health score: Not assessed.** A plan with nothing to check (no tasks) is now **Not assessed** and gets no score or grade, instead of 100 and Good. When some checks have nothing to look at (no baseline, no status date or no links), the score is marked **Partly assessed**. This shows in Check Schedule, the dashboard's quality card, What-if Scenarios and the AI tools; a period closed on such a plan keeps no health score for the trend.

**Saving to a shared folder never overwrites someone else's save.** Each save writes its own temporary file, and the file on disk is checked again just before it is replaced. If someone saved it in that moment, theirs is kept, yours is saved beside it as "Plan (saved date time).dplan", and Datum Plan says so and asks Compare, Reload or Keep mine. Temporary files are removed when a save fails.

## 0.14.8 — 2026-12-27

**Weekly timesheet.** **Progress › Timesheet** (also in the sidebar under Progress) shows one week of booked hours: a row per person and task, a column per day, then the week's total, the planned hours of the week from the assignment and what is left (the assignment's planned hours less every hour booked so far). Choose one person or **All people** (grouped by person), the week with **‹ ›**, a date or **Today**, and the rows: **Assigned** (the person's tasks in or near the week), **In progress**, or **All tasks** (one person: book on any task that can take hours; the person is added to the task at 0 units after you confirm, so its planned work and dates stay). Weeks start the day after the plan's reporting week ends (Reporting Periods).

**Typed like a spreadsheet.** Arrows, Enter, Tab, Delete clears the selected days, Ctrl+D fills down, and a block pasted from a spreadsheet lands from the selected cell; 7.5, 7,5 and 7:30 all work. Each edit, paste and fill is one Undo step. **Copy Last Week** and **Fill Planned** fill only empty days. Days over the person's working hours (their calendar and units) are tinted red, overtime is allowed, days off are shaded; a finished task takes no hours after its actual finish and an inactive task none.

**Apply to Progress.** After a preview of every change, the hours of the week shown, or all hours up to the status date, become progress in one Undo step: each task's actual start where its hours begin, its actual work = the hours booked, and % complete either as hours booked ÷ planned hours (kept below 100 until you mark the task finished) or kept as it is. **Actual cost** (off by default) costs that work as hours × the person's rate. A task with a protected date is listed but left unless you tick it, the preview shows the new finish and any protected date passed, and the timesheet never finishes a task. **Update Period** can take the same hours: **Take % from the timesheet** fills the tasks with hours, and **Record the timesheet's hours as actual work** keeps them.

**Send it out, read it back.** **Export…** writes the weeks you choose as a workbook (.xlsx, .ods) or CSV, one line per person, task and day (Person, Task ID, Task name, Date, Hours), booked hours filled in and the rest blank, for people without Datum Plan. **Import…** reads it back, lists unknown people, unknown tasks, people not yet on a task and lines it cannot use, and books nothing until you click **Book hours**. A blank Hours cell leaves the day as it is; 0 clears it.

**Everywhere the hours count.** **Manpower** shows a **Booked** line (people from the hours booked) next to planned and earned; report packs have a **Timesheet hours** item (a table by person and week, the last eight weeks by default). In a shared plan the hours merge person by person and task by task, so two planners booking different people never conflict. The AI Link has `get_timesheet` and `book_hours` (one Undo step), and the command line `datum-cli hours FILE --week 2026-11-02 [--person NAME]` prints a week and `datum-cli hours-import FILE SHEET.csv --save OUT.dplan [--assign]` books a filled-in sheet. Tell Me finds it as timesheet, hours, book time, log hours or actual hours.

## 0.14.7 — 2026-12-27

**Open .mpp files.** File › Import now reads .mpp files, the binary plan files of other scheduling programs (as saved by their 2007 and later releases). Datum Plan reads the tasks and their outline, durations and duration units, links with their type and lag, constraints and deadlines, % complete and actual dates, resources (name, initials, maximum units, calendar) and assignments (units), calendars by name, custom text, number, date, start, finish and duration fields, notes (rich text comes in as plain text) and baselines (Baseline 0 with its dates, duration and work; Baselines 1 to 10 with their dates and durations). The import report works as for Project XML and XER: what was read, what changed on the way in, and whether every task gets the same start and finish as the file states.

**Never written, never dropped silently.** Datum Plan reads .mpp but never writes it: the plan is saved as a .dplan and goes back as Project XML, XER or another format. What is not read from .mpp files yet is named in the import report (calendar exceptions and working times other than the standard week, task calendars, resource types and rates, work contours, custom field names, flag and cost fields, manually scheduled and inactive tasks, the status date), with the advice to save the plan as XML in the program that made it when it uses them. A password-protected file is refused ("This file is protected. Open it in the program that made it and save it as XML, then import the XML."), and so is a file from a release before 2007. A file in a format version other than the one checked says so in the report.

**A newer .mpp from the same source** goes through the same Compare as other files: File › Import asks to Compare it with the plan (the changes since the file as imported, yours and the conflicts) or to open it as a new plan. Plans are known by the project's GUID in the file, else its title.

**Everywhere a plan file is read.** The Bring in a Revision and Compare Projects pickers, the AI Link `import_plan` and `compare_plans` tools and `datum-cli` (`info`, `schedule`, `report`, `export` and the others) read .mpp files too. Tell Me has "Import an .mpp file", and the import report's ? opens a new help card, Opening .mpp files.

**Fast and safe.** A 2,000-task file is read in about 15 ms (release build); damaged, truncated or hostile files give a clear error and never crash the program.

## 0.14.6 — 2026-12-22

**Your company's own style.** Once a report pack is saved, **Presentation template…** takes your company's presentation (.pptx or .potx) and **Document template…** its document (.docx or .dotx). The slides go on the company's own slide master and layouts: its title slide, its title placeholders, its theme colours and fonts, its background and logo, with the pack's content in the layout's body area and the slide number in its own place. The document takes the company's styles (Heading 1 and 2, Normal, Title and its table style), theme, page size and margins, header and footer with their logo, and its title page when it has one. The files are kept in the plan, so the pack exports the same on any computer and from the command line. The preview says what was used, for example "Using your template Example Co.potx: slide master, 2 layouts, theme fonts, theme colours, logo and artwork", and the pack's look fills in whatever the template lacks. A damaged or wrong file is refused with the reason; it never stops the export.

**Placeholders.** Type `{Project}`, `{Code}`, `{Client}`, `{Company}`, `{Status date}`, `{Period}`, `{Finish}`, `{Baseline finish}`, `{Variance}`, `{SPI}`, `{CPI}`, `{% complete}`, `{Float}`, `{P80}` and others in any slide title, heading, text or narrative box, or in the company template's own text (a text box on its master, a document's header or title page). They are filled from the plan when the pack is written, in the plan's date and number formats, even when the template split them over several runs of text. `{S-Curve}`, `{Milestones}`, `{Look-ahead}` or any other item's name on a line of its own puts that item there. **{ } Insert placeholder** lists them and puts the one you pick where you are typing; a placeholder nothing fills stays as typed and the preview lists it.

**Save as Template, for every plan.** **Save as Template** keeps a pack as a template file: its items in order, their options, the places and topics of its narrative boxes (never their text), its outputs and its company style; sources that belong to one plan only (its layouts, dashboards, sheet ranges, reports, pictures and dates) are left out. **Templates** shows the gallery: the built-in templates, **My templates** (rename or delete them there) and **Shared templates**; a click starts a new pack from any of them, and **New ▾** lists them too. Report › Report Packs ▾ still lists the plan's own packs.

**A shared template folder, no server.** **File › Options › Shared report templates** points at any folder, such as a network or synced folder. Its templates appear in the gallery marked **Shared** and stay as they are unless someone saves over one (Datum Plan asks first). A folder that cannot be reached only shows a short note.

**On the command line too.** `datum-cli pack plan.dplan out.pptx --template "Board pack"` takes a saved template by its name or its .dpack file, and `--style company.potx` adds a company style.

## 0.14.5 — 2026-12-21

**Report packs as documents (.docx).** A pack can now be written as a document as well as a presentation: choose **Output** (Presentation (.pptx), Document (.docx) or Both) in Report Packs, and the export button, **Report › Report Packs ▾** and the command line follow it. The document has a title page with the project, the status date and the logos, a table of contents (the word processor fills in the page numbers when it updates it), real Heading 1 and Heading 2 paragraphs, native tables (a long table stays in one piece with its heading row repeated on each page), native charts you can edit with their data in the file, the Gantt chart, WBS map and network as sharp pictures on landscape pages, page numbers in the footer, and the pack's look. Datum Plan writes it itself; nothing is sent anywhere.

**Narrative boxes.** A new item, **Narrative box**, holds your own words anywhere in a pack: an executive summary, progress commentary, look-ahead notes, risks and issues, next steps. Its text is kept with its reporting period, so last month's words stay with last month; a new period starts empty, or copies the last one's when you choose. Each change is one Undo step. The built-in templates now have narrative boxes where a report normally has words; packs saved with 0.14.4 open as they were.

**✎ Draft with AI, through the AI Link only.** Datum Plan never calls an AI service itself. With the AI Link on, your assistant reads the period's figures, the period result, milestones and protected-date warnings, the change record and the accepted revisions, and writes a draft into the box (one Undo step), marked **Draft** until you review it. Without the AI Link, **Copy request** gives a ready request with the figures as text to paste into any assistant. Nothing is written unless you ask, and the assistant never exports.

**Also on the command line.** `datum-cli pack plan.dplan out.docx --template monthly` writes a document; the extension chooses the format.

## 0.14.4 — 2026-12-21

**Report Packs.** A new page in the sidebar's Reports section (also **Report › Report Packs**) puts together what you report every period: key figures, the S-curve, progress by phase, earned value, the SPI and CPI trend, the period result, milestones, protected dates, the milestone trend, the Gantt chart (whole plan, critical path or a saved layout), the look-ahead, the WBS map, the network, the change record, accepted revisions, the cost report, cash flow, man-hours, workload, the finish confidence (P50, P80, P90), the tornado, the risk register, the procurement, document, contract and HSE registers when their module is on, your own dashboards, sheet ranges and Report Builder reports, and your own headings and text. Drag items into the pack, order them, and set each one's options: chart or table, weekly or monthly, the baseline, a date range, a source, one slide or as many as it needs, or two items on one slide.

**Eight templates, three looks.** Monthly progress report, Weekly progress report, Executive summary, Client milestone report, Look-ahead pack, Risk review, Revision report and Procurement status, each a starting point you change as you like, in Datum blue, black and white, or neutral grey.

**Saved in the plan, one click next period.** A pack is kept in the plan by name (each save, rename or delete is one Undo step). **Report › Report Packs ▾** lists the plan's packs and exports any of them in one click.

**Presentations (.pptx) written by Datum Plan itself.** Nothing is sent anywhere and no other program is needed. Charts are real, editable charts with their data in the file; tables are real tables; the Gantt chart, the WBS map and the network are sharp pictures. The title page carries the project's name, the status date and the logos from the plan's pictures; every slide has a footer with its page number, and slide titles show in the outline. Slide titles and headings follow the window's language. Every figure comes from the same engine as the Dashboard and the printed reports, and the preview shows the slides before you write the file.

**Also on the command line.** `datum-cli pack plan.dplan out.pptx --template monthly` (or `--pack NAME` for a pack the plan saved) writes a pack without the window.

## 0.14.3 — 2026-12-20

**The WBS map.** A new view in the sidebar's Plan section (also **View › Gantt Chart ▾ › WBS Map**) draws the plan's outline as a tree of boxes: the plan at the top, its phases and work packages under it. Every box is a real task, so a change on the map is a change to the plan. It is a view of its own, apart from the network and logic diagrams: it shows what the work is, not the order it is done in. **Top-down** spreads the top levels across and lists the deeper ones under their summary; **Left to right** puts each level in a column. Each box shows the task's name and one line you choose: dates, % complete, cost, duration or man-hours.

**Roll-ups on the summaries.** Summary boxes add up what is under them: duration, % complete, cost and man-hours (point at a box for all of them), with a progress bar along the bottom. Colour the boxes by status (not started, in progress, complete, late: a summary is late when work under it is), by critical, by package or by an activity code (in its values' own colours).

**Edit on the map.** Click a box, then Tab adds a child task, Enter the next task, F2 renames, Delete removes the branch (it asks first when there are tasks under it), and the arrow keys move from box to box. Drag a box onto another: dropped on its middle, the branch goes under it; on its edges, before or after it. Each edit is one Undo step, and protected dates stay protected. Right-click a box for Show in Gantt, Show in Network, Focus on This Branch, Fold and Unfold.

**Coverage check.** **Coverage** lists summaries with no work under them (only milestones, or only inactive tasks) and work that is not under a package at the level you choose; flagged boxes have an amber corner, and a click on a finding shows it on the map.

**Big plans.** A plan of more than 300 tasks opens at two levels; 1, 2, 3 and All set the levels open, and + and − on a box fold or unfold its branch, showing how many tasks are folded under it. At most 3,000 boxes are drawn at once (unfold a branch or focus on one to go deeper), so a 100,000-task plan opens in a moment. Fit, − and + (or Ctrl + mouse wheel) zoom, dragging the background moves the view, Find a task unfolds the branches with a match and marks it, and the Gantt's filter applies here too.

**A one-page scope picture.** File › Print prints the map on one page, without the toolbar hints and fold buttons.

**Easy to find.** Tell Me finds "WBS map", "work breakdown", "scope tree" and "coverage"; the guide has a WBS map section.

## 0.14.2 — 2026-12-20

**Save back to the format a plan came from.** A plan imported from Project XML, XER, PMXML, MPX or a spreadsheet now keeps everything in the file that Datum Plan does not use: other fields, columns and tables, activity codes and custom values, notes, settings, records and the file's own IDs. Exporting it to the same format writes all of it back, unchanged, with your current data, so the vendor's own tools get their file back whole. The import report says how much was kept, and the export report says what was written back. Your own data always wins: a field Datum Plan holds is always written from the plan. A task you deleted drops what was kept of it, and new tasks have none. Workbooks and CSV count as one format; exporting to another format leaves the kept parts out. Values other programs compute from the dates (work, costs, float, early and late dates) are not kept, because the program that reads the file works them out again.

**PMXML and MPX open too.** File › Import now reads PMXML files, also when they are named .xml, and MPX files: calendars with their work hours and holidays, resources, the WBS, activities, relationships and assignments, constraints, deadlines and actual dates. PMXML exports now carry each calendar's work week and holidays, actual dates, constraints, deadlines and how % complete is measured. MPX exports carry each calendar's hours and exceptions and the actual start and finish of each task.

**A newer file from the same source.** When File › Import gets a newer file from the source the shown plan came from (the same project, or the same file name), it asks before doing anything. **Compare** opens the Bring in a Revision screen, starting from the file as imported: the vendor's changes are ticked, yours stay, and where you both changed the same thing you choose Mine or Theirs. Protected dates are flagged and are not changed unless you confirm. **Open as a New Plan** opens the file beside the plan. Once a revision is accepted, what its file held is written back from then on.

**Easy to find.** Tell Me finds "save back", "round trip" and "newer file"; the guide's Files section describes it.

## 0.14.1 — 2026-12-20

**Share a plan with a team.** A plan on a shared drive (a network folder or a synced cloud folder) can be updated by a few planners, each on their own computer. Datum Plan stays local: no accounts, no server, nothing sent anywhere. It is off by default and switched on per plan in the new File › Info page: tick This plan is shared by a team and type your name. The name is kept on this computer only and shown in the plan's history; Datum Plan never takes the Windows login, e-mail or computer name. Left empty, your saves go under Planner 1, Planner 2 and so on for that plan.

**Saving is safe.** Before a shared plan is saved, the file is checked. When someone else saved it since you opened it, their changes are merged with yours, three ways, with the same engine as Bring in a Revision: changes to different tasks and settings come in by themselves, with a note naming who saved and how many changes were taken (Ctrl+Z takes them back); where you both changed the same thing you are always asked, Mine or Theirs, on the same review screen. A change that would touch a protected date is never merged without asking. Resources, calendars, codes, custom fields, registers and the plan's settings merge too; each person's columns and views stay their own.

**The plan's history.** Each save of a shared plan adds a line to File › Info › Saves: who, when and what changed (click a line for the changes). Colour the Gantt by who changed tasks since a date marks each task's row in the colour of the person who last changed it, with a legend under the Gantt.

**Who has it open.** With Show who has it open ticked, a small note file next to the plan holds only your name and when you opened it, and goes when you close the plan. File › Info lists who else has it open now. It is a heads-up, never a lock: a note left behind after a crash is ignored after twelve hours.

**Changed on disk, for every plan.** When a plan's file changed since you opened it, Datum Plan asks before writing over it: Compare (the changes on both sides, conflicts Mine or Theirs), Reload (the version on disk; Ctrl+Z brings yours back) or Keep mine. It also checks when the window comes back into focus: a shared plan with no unsaved changes simply reloads. A file that can no longer be read as this plan, or holds another plan, is never overwritten: your plan is saved as a copy beside it and you are told. When a cloud drive kept a second "conflicted copy" of the plan because two computers saved at once, Datum Plan says so once, and File › Info compares it.

**Easy to find.** Tell Me finds "shared plan", "who changed" and "changed on disk"; the guide has a new section, Sharing a plan with a team.

**Fix.** A dashboard formula that takes too long now always shows #CALC!, also on a slow computer; before, it could come back empty.

## 0.14.0 — 2026-12-20

**Protected dates.** A milestone's contract date can be marked Protected: tick Protected Date in Task Information (beside the deadline) or Protected beside the date in the Contract Register. The protected date is the task's deadline and the contract dates that name it; it is a target, never a pin on the forecast. Nothing changes it without you: imports, revisions brought in, bulk edits (paste, fill, several cells), scenario merges, the AI tools and the command line are refused. Changing it directly asks you to confirm, and Ctrl+Z takes it back. A lock marks it on the Gantt bar and in the Milestones list.

**A loud warning when the forecast passes a protected date.** The lock turns red and the overrun is shaded on the Gantt, and the Project Dashboard, Update Period and the change record (Compare Projects) say it in one line: "Contract milestone M3: forecast 12 days after the protected date 31-Mar-27, driven by Package A fabrication", naming the nearest task with work on the milestone's driving path.

**Bring in a Revision.** Report › Bring in a Revision (also Compare Projects › A revision of this plan from someone else) opens a vendor's new revision of a package plan in any format Datum Plan reads and compares it three ways: the starting point (the revision last accepted, or the plan as opened the first time), your plan and theirs. Each change shows its three values: theirs (ticked), yours (kept), and conflicts where both changed the same thing differently, which always ask Mine or Theirs. Changes that would touch a protected date are flagged and unticked; taking one asks you to confirm. Accepting is one Undo step. The next revision starts from the one accepted, so what you rejected is not offered again. Tasks are matched by unique ID, Activity ID, outline and name, so a file from another program with its own numbering compares too. In a subplan the master's Update Links preview then shows what the links move, and the Progress report lists each revision taken in with the changes accepted.

**Project XML keeps the flag.** A protected date travels in Project XML files (as a named flag field) and comes back protected.

**Easy to find.** A one-time tip the first time a plan with milestones is opened; Tell Me finds "protect date", "vendor revision" and "accept changes"; a new guide section, Protected dates and revisions from others.

## 0.13.15 — 2026-12-20

The last release of the 0.13 series: no new features, the rough edges left by the earlier ones.

**Sheets**
- **In-cell visuals print.** Sparklines, icon sets and date bars print as they show on screen, and the print area takes in the empty cells they draw in.
- **Date bars across several columns.** Over a range of several columns the time scale runs across them all, so each row gets one bar, a small Gantt chart over the columns.
- **Date bars in workbooks.** Save as Workbook writes date bars as a fill rule on each column of their range (each column a slice of the dates), so they show in the workbook too; a workbook cannot fill part of a cell. Waterfall, Pareto, histogram, box plot, funnel and treemap charts still go as column (funnel: bar) charts of the same cells, as the workbook writer has no such chart types yet.
- **Filter by colour sees conditional formatting.** The colours offered include the fills that conditional formatting rules give, and filtering by one keeps the rows the rule fills.
- **Plan Data lists have filter buttons.** A live list from Plan Data comes out as a table with filter buttons, and the filter reaches as far as the list spills (on a sheet that already has a filter, the list keeps none).
- **Trace through names.** Trace Precedents and Trace Dependents follow a defined name to the cells it stands for (a name kept for the sheet first, then the plan's).
- **Size while selecting.** While you drag out a selection the Name Box shows its size, for example 3R × 2C.
- **Modern dialog buttons.** Buttons in every dialog are sentence case with a soft corner; the main one is filled blue, the others are outlined, in the light and the dark theme.

**Progress**
- **An actual date after the status date asks.** Typing an Actual Start or Actual Finish after the status date in the task sheet (or picking it) asks first, as Update Period does: **Use the status date**, **Keep it**, or Cancel.
- **One name for closing a period.** Report titles, chart titles, tooltips and help say "closed periods" where they said "snapshots": Trend (Closed Periods), Complete at each closed period, the Delay Analysis windows.

**Dashboard**
- **Your own status limits.** Project › Project Information › **Dashboard status** sets when SPI and CPI, progress and the finish are On track, Watch or Behind, and the total float up to which work is near-critical. They are saved with the plan; plans saved before keep the usual limits (0.95 / 0.85, 2 / 5 points, 0 / 10 days, 10 days).

**Project tree**
- **Subplans and registers.** In a master, a subplan can be renamed in the tree (the plan itself too when it is open) or taken out of the project (its file is kept). A register can be renamed, and **Remove Register…** switches it off with its data kept; Project › Modules brings it back.

**Ribbon**
- **Fewer folded groups.** The ribbon tightens its buttons a second time before it folds a group, so at 1280 px wide no group folds on the main tabs or the Sheets' Home in English.

## 0.13.14 — 2026-12-20

- **Named layouts.** **View › Layouts ▾** keeps a way of looking at the tasks under a name, in the plan file: the view (Gantt or Tracking Gantt), the table and its column widths, the filter, group, sort, outline level and Gantt zoom. **Save Layout…** names what the window shows; click a layout in the list to show it again. A layout's commands update it with what the window shows, rename, duplicate or delete it, make it the **plan's default** (the plan opens with it) or copy it to another open plan. Each change is one Undo step, and a plan from an earlier version simply has none.
- **Five built-in layouts.** **3-Week Look-ahead** (unfinished work starting within three weeks of the status date), **Critical**, **Late Against Baseline** (the Tracking Gantt with the Variance table), **Milestones** and **This Period** (work in the reporting week up to the status date). Their dates follow the status date, or today's date when none is set, so they stay right as the project moves.
- **Filters relative to the status date.** A date in a filter can read `[Status]`, `[Status]+3w`, `[Status]-7`, `[Period]` (the first day of the reporting week holding the status date) or `[Today]`, so a saved filter keeps working week after week.
- **A project tree.** **Tree** at the top of the sidebar, or **View › Split View › Project Tree**, opens a panel beside the view listing the plan, its master and subplans, its sheets, dashboards, reports, registers and layouts. Click an item to open it; double-click it or press F2 to rename it (the plan, sheets, dashboards, reports and your layouts); right-click it for duplicate and delete where those exist. Arrow keys move through it, sections fold away, and it stays open or closed as you leave it. A long list shows its first 200 items and a Show all button, so the panel stays quick.

## 0.13.13 — 2026-12-20

- **The change record.** **Report › Compare Projects** now asks what to compare the plan with: **the last saved version of this file**, **the plan as it was opened** (changes since opened), **a baseline**, **a closed period** or **another plan file** (.dplan, XML or XER). The record opens under the Gantt, with one line on top such as "Finish 07-Jun-27 → 26-Jul-27 (+49 d, 35 days) · 14 tasks moved · 3 added · 1 deleted · 2 joined the critical path".
- **Every change, with why.** Tasks added and deleted, and every change of start, finish, duration, links, constraints, calendars, deadlines, actual dates, % complete, resources and cost, each with its old and new value and how far the task's finish moved. Date moves say why: the task's own duration, constraint or links, its actual dates, the predecessor it now follows, or the status date. Tasks that joined or left the critical path are marked, and the list is sorted by effect on the finish: critical tasks first, then the tasks whose finish moved most.
- **Plans from other programs compare too.** Tasks are matched by unique ID, then by WBS and name, then by name alone, so a file whose tasks were renumbered still lines up.
- **Find your way through it.** Filter by kind of change, search IDs, tasks and values, and click a change to select its task in the task sheet and the Gantt. **Show changes on the Gantt** marks each changed task at the left edge (green added, red later, blue earlier, amber changed in place) and draws its old dates as ghost bars. **Refresh** works the record out again after more edits.
- **Take it with you.** **To a sheet** puts the changes shown in a new sheet as a table with filter buttons (one Undo step); **Export…** saves them as a workbook with the finish move, why and whether the task is critical now. The Weekly / Monthly Progress report prints the record as a section (with none open, the changes since the last closed period), so it goes into the PDF.
- **Changes since opened** is also in the command search.
- What-if scenarios compare with the same engine, so their change list now includes resources, cost and the critical path too.

## 0.13.12 — 2026-12-20

- **Update Period, step by step.** **Progress › Update Period** (a large button, also Ctrl+Alt+U) takes you through the week's or month's update on one page, and changes nothing until you click **Update**:
  1. **Status date.** Datum Plan proposes the next period end after the last one, following Reporting Periods (Weekly or Monthly), and says what the new date moves ("14 tasks move · finish 07-Jun-27 → 26-Jul-27") and what happens to unfinished work when the status date passes it (Keep Dates), in the same words as the status bar.
  2. **What happened.** The tasks due or under way by the new date: planned to start by then, or started and not finished. Mark each Not started, Started (with its start and % complete) or Finished (with its start and finish); tick several and set them all at once. The dates proposed are the planned ones, never after the status date.
  3. **Checks.** Before anything changes, Datum Plan names an actual date after the status date (use the status date, keep it, or change it); a task set back to Not started, which would lose its actual dates and progress (you tick to confirm); and work that should have started and has not. With Keep Dates on you choose to move that work to the status date (it says how many tasks take a Start No Earlier Than and how many keep a constraint of their own, which is never replaced) or leave it on its planned dates, shown late; with Keep Dates off it moves by itself and no constraint is added.
  4. **Result.** The new finish and its change, % complete, SPI and CPI beside the last closed period's, and the tasks that move with the reason: after which task, their actual dates, their constraint or the status date. **Close Period** is ticked with a name such as "Week ending 13-Nov-26".
  The whole update is one step: one Undo takes it all back.
- **Mark on Track** without a status date now leads to the first step of Update Period; its tooltip says so.
- **One name for closing a period.** The help, the Delay Analysis and the Milestone Trend no longer mention "Progress › Snapshot": it is Close Period everywhere.
- The Update view's button opens Update Period; Update Project stays on Progress › Update for recording progress as planned or rescheduling.

## 0.13.11 — 2026-12-19

- **Each command on one tab.** The 21 commands that sat on two or three tabs now live in one place each, where planners look for them: Check Schedule on **Schedule**; Set Baseline, Update Project and Reporting Periods on **Progress**; Schedule Options on **Schedule**; Dashboard, Progress Report, S-Curves and Manpower on **Report › View Reports**; Compare Projects on **Report › Portfolio**; Resource Sheet, Resource Usage and Team Planner on **Resource**; Tracking Gantt, the Relationship Diagram, Details and Timeline on **View**; Columns… on **Gantt Format**; Custom Fields on **Project**. Tell Me (Ctrl+K) still finds every one and opens its tab.
- **A task-first Home.** The first tab holds the scheduling verbs in large named groups: Clipboard, Tasks (New Task with its menu, Summary, Milestone, Delete), Links, Outline, Scheduling (Manually Schedule, Auto Schedule and a new **Constraint** menu: As Soon As Possible, As Late As Possible, or a constraint with its date), Properties (Information, Notes), Progress (0 % to 100 %, Mark on Track), Paths (Critical Path) and Editing (Find, Spelling, AI Link). The task sheet's Font and Alignment, with Wrap Text, moved to **Gantt Format**. On the Sheets, Home keeps the sheet's own tools.
- **A tidier Schedule tab.** Paths (Longest Path, Task Path), Check (Check Schedule, Inspect), Task Tools (Global Change, Split, Inactivate, Recurring, Move Up, Move Down, Add to Timeline), **Schedule Options** as a large button, What-if (Scenarios) and Critical Chain (moved from Project).
- **Nothing important folds away.** At 1440 px no ribbon group folds, in English, French or Spanish (Set Baseline and Schedule Options always in sight); before a group folds the ribbon first tightens its buttons, and a long group name ends in … instead of widening its group. Gantt Format's colour sets are one **Chart Style** menu, and the percent decimals sit in Columns.
- **Clearer pictures.** Buttons that open a view show that view's sidebar picture; Update Project, Update Tasks, Reporting Periods, Constraint, Scenarios and Compare Projects have pictures of their own, so no picture stands for seven commands any more.
- **Tooltips on every tab**, in one line and in the chosen language, with the tab's KeyTip.
- **KeyTips.** Press and release Alt: each tab shows a letter (H Home, S Schedule, P Progress, R Resource, T Report, J Project, W View, O Gantt Format, Y Help, F File). Type it to open the tab; its commands show letters too, and typing them runs the command. Esc goes back a step; Alt again or a click closes them. They never appear while you type in a cell or a box, nor after an Alt shortcut, and work in every language. F1 lists them.
- **The sidebar in sections.** The views are grouped under Plan, Progress, Resources, Reports and Risk & quality (and Registers when the plan has modules). Click a section's name to fold it away; Datum Plan remembers it, and a folded section still shows the view you are in. Labels are 10 px and wrap, and the sidebar scrolls when the window is short.
- **New Tasks in the status bar is a menu.** Click it to choose Auto Scheduled or Manually Scheduled for new tasks; a stray click no longer switches it.

## 0.13.10 — 2026-12-19

**Six more chart kinds in Sheets.** Insert › Chart ▾ adds Waterfall (rises in green, falls in red, totals in blue from zero; a last bar called Total or End is a total at once, and right-click › Set as Total marks others), Pareto (largest first, with the running share on a 0–100 % axis), Histogram (values counted in bins of a round width; set the number of bins or leave it automatic), Box and Whisker (quartiles, median, mean, whiskers to 1.5 × the box and the outliers as dots), Funnel (each stage centred under the one before, with its share of the first) and Treemap (a rectangle per category, its area its value). The engine lays them out from the cells, so they stay live, and they follow the chart colours and the dark theme.

**Trendlines.** A series on a column, bar, line, area or scatter chart takes a linear, exponential or moving-average trendline (Format › Series, with the number of points to average). They go into a saved workbook as the workbook's own trendlines.

**Format as Table.** Home › Styles › Format as Table turns the selection, or the block of filled cells around the cursor, into a table: headings in the accent colour, banded rows and filter buttons, in blue, green, orange or grey. Type under it or at its right and it grows. The same menu adds a Total Row (SUBTOTAL under each column of numbers), switches banded rows and filter buttons, or converts the table back to cells. Plan Data lists now come out as tables and grow with what the plan lists.

**In-cell visuals.** Sparklines (line, column or win/loss) draw a small chart of each row of a range inside a cell; the numbers next to the cells are suggested. Checkbox shows TRUE and FALSE as tick boxes that a click turns over. Conditional formatting gains Icon Sets (arrows, traffic lights, flags) and Date Bars, a small Gantt chart drawn between each row's Start and Finish columns; colour scales now use soft tints of green, red and blue through white.

**Group rows and columns.** Alt+Shift+→ (or Size › Group) outlines the selected rows or whole columns: a band beside the headings shows a bracket over each group with − and +, and level buttons 1, 2, 3 show the outline down to that level, up to seven levels.

**Formula auditing.** Sheet Format › Data › Auditing traces precedents (arrows from the cells a formula reads, a box round a range, a sheet symbol for another sheet or a table) and dependents, and removes the arrows. Show Formulas (Ctrl+`) shows what was typed in each cell instead of its result.

**Saved with the plan and in workbooks.** Tables, sparklines, tick boxes, groups, icon sets and the new chart settings are kept in the plan file. Save as Workbook writes tables, sparklines, checkboxes, outline groups, icon sets and trendlines as the workbook's own, and they come back when the workbook is opened in Datum Plan. Tables and tick boxes print as they look.

## 0.13.9 — 2026-12-19

**Point at cells with the keyboard.** After `=`, an operator, `(` or `,` the arrow keys move a dashed reference cursor and put its cell in the formula; Shift+arrows stretch it into a range, and typing the next operator keeps it. Shift+click stretches the last clicked reference into a range (`=SUM(A1` then Shift+click A3 gives `=SUM(A1:A3)`). The pointed reference has the same colour on the grid as in the formula bar.

**Fill like a spreadsheet.** Double-click the fill handle to fill down as far as the data in the column beside it. Dragging one date counts up by a day and one time by an hour; hold Ctrl to copy instead. Home › Fill › Series… fills by a step up to a stop value: numbers, or dates by day, working day (the plan's calendar, so weekends and holidays are skipped), month or year.

**A filter drop-down at its column.** A heading's filter button opens a drop-down right under it instead of a dialog in the middle of the window: sort, filter by colour (when the column has fills), a condition, a search box and the values, with dates grouped by year and month. A filtered column's button shows a funnel.

**Quicker typing and moving.** Tab, Tab, Enter goes to the next row in the column you started from. With a range selected, Enter and Tab move inside it. Drag a selection by its border to move it, as a cut and paste: formulas that read the moved cells follow them; hold Ctrl to copy it. A table copied from a web page pastes with its bold, italic, fill and alignment. Ctrl+Shift+V pastes values only.

**Plan Data that reads well.** Ready-made and custom lists name their columns (`HSTACK(Tasks[Name],Tasks[Finish],Tasks[% Complete])`) instead of numbering them, so they are easy to read and stay right whatever the order of the plan's columns. In Project facts a figure that is not set says why, in grey: "— not set" for the status date, "— no baseline", "— no actual cost". Cells that read the plan have a thin blue line along their left edge, over the whole range their result fills.

## 0.13.8 — 2026-12-19

**Sheets has a new look.** Column letters and row numbers use the same plain IBM Plex Sans in sentence case, on light headers with cool-grey gridlines; numbers line up in tabular figures. A selection is one framed range with a light tint, the active cell stays clear inside it, and the rows and columns it covers are tinted with an accent bar. The fill handle is a small square with a white ring. Copy and Cut mark the cells with a moving dashed line until Escape. The frame glides when it moves, unless the computer asks for reduced motion. Dark mode follows the same design.

**A clearer formula bar.** The Name Box has a ▾ list of the defined names (go to their cells) and the plan's tables (start a formula with one). ✕ and ✓ cancel or enter what you type, ƒx finds a function, and ⌄ makes the bar three lines tall. While you type a formula, each reference in the bar has the colour of its box on the grid.

**Sheets has its own Home.** While Sheets is open, Home holds Clipboard, Font, Alignment, Number, Styles (Conditional formatting, Cell Styles), Cells (Insert, Delete, Format), Editing (AutoSum, Fill, Clear, Sort & Filter, Find) and Plan Data. The task commands and Gantt Format are hidden there, so nothing on the ribbon takes you out of Sheets; New Task (Schedule) adds the task and you stay in Sheets.

**One Plan Data button.** The separate Sheets toolbar row is gone. Plan Data on Home and on Sheet Format › Insert opens the Plan Data dialog; its arrow puts a ready-made live list at the cell: Project facts, Milestones, Critical, Late, Next 4 weeks, In progress, Resources, Task value… or Custom list….

**Selection figures on the status bar.** In Sheets the status bar shows the Average, Count and Sum of the selected cells on the right; click them to add Min, Max or Numerical count. The task count and cost are hidden while Sheets is open.

**Tidier sheet tabs.** Tabs are in sentence case; the tab shown is white with an accent on top, and a tab colour is a stripe under its name. When the tabs don't fit, ‹ › scroll them and ≡ lists every sheet. A tip no longer covers the tabs: in Sheets it shows at the right, above them.

**Starter sheets.** A plan without sheets offers ready-made ones, built from the plan with live formulas: Weekly report (key figures at the status date, what finished this week, what starts next week, what is late), Procurement tracker (orders, vendor, the date each is needed on site from its task's start, days late; the register's orders when the plan has a Procurement Register), Cost report (budget, earned value, CPI, SPI, estimate at completion, cost by top-level task) and 3-week look-ahead (unfinished work in the next three weeks with a mark in each week it runs). Bring in a workbook and Blank sheet are there too.

## 0.13.7 — 2026-12-19

**Sheets work out only what changed.** The plan keeps its workbook between views. A cell edit now recalculates only that cell and the formulas that read it. A paste recalculates only the pasted cells and their dependents. A plan edit recalculates only the cells that read the plan (`Tasks[…]`, `Resources[…]`, the Plan sheet and names such as `ProjectFinish`). Results are the same as a full recalculation. On a 5,000-row sheet with five formula columns and a report of `Tasks[…]` lists, a cell edit with its refreshed view now takes about 115 ms (it took about 250 ms). A paste of 1,000 cells takes about 130 ms (was about 260 ms). A plan edit with the report open takes about 70 ms (was about 200 ms).

**A runaway formula no longer freezes the window.** Each recalculation has a time budget. If a formula takes too long (a huge array, a deep LAMBDA, an endless-looking iteration), it is stopped and shows #CALC!. Point at the cell to see "Stopped: this formula took too long to work out". The same formula filled down is stopped in one go, and the rest of the sheet keeps working at once. A stopped formula is tried again when you change it. A dashboard formula that runs away also shows #CALC!, and the other tiles still show their values. Sheet and dashboard commands now run off the window's thread.

**No lost keystrokes when typing fast.** A Tab or Enter typed right after a character no longer merges two entries into one cell (`a`, `bc` instead of `a`, `b`, `c`). Keys typed while the engine checks a value against its data validation wait their turn and then go where the cursor lands.

## 0.13.6 — 2026-12-19

**A new Project Dashboard: where the project is, why, and what comes next.**
- **Four main figures.** Progress (actual % with a bar against planned % and the difference in points), Finish (the forecast finish with its days against the baseline), Schedule performance (SPI with SPI(t) and the finish at this pace) and Cost (CPI with the estimate at completion against the budget). A plan without costs shows SPI from progress and no Cost card.
- **A status for each figure.** Each one carries an On track, Watch or Behind chip, and its tooltip gives the limits. SPI and CPI are on track from 0.95 and to watch from 0.85. Progress is on track within 2 points of plan and to watch within 5. The finish is on track at or before the baseline and to watch up to 10 working days late. A small line under each figure follows it over the closed periods.
- **The data date at the top**, with how old it is ("Data date 04-Dec-26 · 15 days old"). It turns amber when it is older than a reporting period.
- **A strip of counts**: tasks complete, late, critical, near-critical, milestones due in the next 30 days, and open risks. Click a count to see those tasks in the Gantt chart, or the Risks view for open risks.
- **The S-curve beside "Why"**: variance by phase and the five unfinished tasks slipping most against the baseline.
- **Then the charts and lists**: cost and earned value, manpower against capacity, the milestone trend, a two-week look-ahead, and the late and critical tasks with **View all**.
- The dashboard tabs, Cards ▾, Print / PDF and Save as HTML now share one line.
- **Cards ▾** lists the new cards. Progress per period, progress by phase and the milestones list are still there but off by default. Choices saved before this release still apply: hiding all of the old progress cards hides Progress, and hiding the old manpower chart hides Manpower and capacity.

**The Project Dashboard prints on two pages.** On landscape A4, page 1 holds the figures, the S-curve and Why. Page 2 holds the charts, the look-ahead and the lists. Before, it took up to seven mostly empty pages. **Fit on one page** lays it out more densely, three cards a row, on one readable page. Print stays light in the dark theme.

**Variance by phase** names its value axis under the bars. It used to sit beside the phase names, where it was cut off.

## 0.13.5 — 2026-12-19

**Project-controls visuals for dashboards and reports.** A Chart tile on your own dashboards, and a section in the Report Builder, can now show twelve new visuals. All of them are worked out by the plan:
- **SPI and CPI trend.** SPI, CPI and SPI(t) at each closed period and now, with a shaded band around 1.0.
- **Critical path trend.** The unfinished critical and near-critical tasks (total float of 10 days or less) per period, and the float of the driving path.
- **Milestone trend.** The forecast finish of the first six milestones per period. Until now it was only in a dialog.
- **Variance by phase.** Actual minus planned % for each summary task at the outline level you choose. Red bars are behind and green bars are ahead, and each phase shows its days late against the baseline.
- **Look-ahead strip.** A small Gantt chart of the next 2 to 6 weeks, with critical tasks in red.
- **Progress heat map.** Actual and planned % of the plan and each phase at the last period ends, coloured by how far behind.
- **Manpower and capacity.** Hours per period by resource, with the hours your resources have as a line.
- **Status cards.** Procurement status, document status, a 5 × 5 risk matrix, schedule quality (the Check Schedule score and the failing checks), and **What changed this period**: the finish move, progress made, tasks finished and started, tasks newly late or critical, and the tasks whose finish moved most since the last closed period.

A visual with nothing to show yet says what to do. The visuals follow the dark theme and print with the dashboard.

**Close Period now also stores SPI, CPI and SPI(t).** The trends use these stored values. Periods closed before this release show SPI and SPI(t) worked out from their recorded progress, and no CPI.

AI Link can add the new visuals to a dashboard.

## 0.13.4 — 2026-12-19

- **One look for every chart, card and dashboard.** Dashboards, reports, S-curves, Manpower, Schedule Risk and the charts on sheets now share one calm style: square cards with a fine line and even spacing, titles in plain words instead of spaced capitals, KPI values large with aligned figures, and labels you can read at a glance.
- **One set of chart colours, starting with the window's blue.** Series take blue, green, orange, purple, teal, gold and grey in turn; planned is blue, actual and earned green, forecast orange and dashed, actual cost purple. Red, amber and green are kept for status only (a trade on the manpower chart is never red any more). Colour-blind safe colours (Options) still swap the whole set. Colours you chose yourself for a chart are kept.
- **Charts follow the dark theme.** Every chart, the charts on sheets included, draws its text, gridlines and series a step lighter on the dark theme, so the planned S-curve no longer disappears. Printed pages, the print preview and copied pictures stay light. A sheet chart with its own fill keeps text that reads on it.
- **Cleaner charts.** Light dashed gridlines across only, at most six value ticks, dates under a chart named by month ("Nov 26", "Dec", "Jan 27") and thinned instead of slanted, the legend at the top left, 2 px lines with a dot at the end of the actual line, and one data-date marker ("Data date 04-Dec-26") on every chart.
- **One ⋯ menu per chart.** The row of buttons on each chart (Format, Workbook, To Sheet, Format chart, Copy, PNG, Datum Plot) is now one ⋯ button that appears when you point at the chart: Format Chart, Save as Workbook and Put the Figures on a Sheet (S-curves), Copy as Picture, Save as PNG and Open in Datum Plot. Titles no longer wrap at 1280 px. On an S-curve, Format Chart opens its S-curve Format, whose Axes and Labels… opens the Format pane; the right-click menu is unchanged.
- **One date format.** Dates on dashboards and in KPI cards (finish at this pace, risk P50/P80/P90, the data date) use your date format from Options, the same as the task sheet.
- **KPI cards ready for status.** A card can carry an On track, Watch or Behind chip and a sparkline; red and green figures also show ▼ or ▲, so their meaning does not rest on colour alone.
- **Schedule Risk.** The finish-and-cost scatter is drawn as a chart like the others, with the target date and cost as dashed lines, and long task names in "What drives the finish" end in "…" (the full name is in the tooltip).
- **Sheets look.** Black (automatic) borders and text show in the theme's ink on the dark theme, colour scales use soft tints, data bars use the window's colours, and the Sheet Format tab is blue like the rest of the ribbon.

## 0.13.3 — 2026-12-19

- **Tell Me finds everything.** Ctrl+K now searches every ribbon button, tick box and menu item (read from the ribbon itself, so nothing is left out), the views in the sidebar, the filters and the **?** help cards, and shows where each one is ("Schedule › Paths"). It also knows other words for them: "data date" finds Status Date, "freeze dates" and "keep" find Keep Dates, "retained" finds Schedule Options, "critical" finds Critical Path and the Critical filter, "snapshot" finds Close Period. A ribbon hit opens its tab and clicks the button for you, briefly outlined. When nothing matches it says so and offers the guide.
- **Set Baseline shows what is already saved.** Each baseline in the list carries the day it was saved ("Baseline (saved on 4 Nov 2026)", "Baseline 1 (not set)"), and saving over one that is set asks first (Undo still brings the old one back). **Project Information** says when the baseline was set. Plans saved before this version load as before; their baselines show as set with the date not known.
- **Critical Path highlights instead of filtering.** **Schedule › Critical Path** is now a switch: critical tasks turn red in the task sheet (a red edge and name) and the Gantt, and every task stays listed. Click it again to turn it off. To list only the critical tasks, **View › Filter › Critical** is still there.
- **% Complete and Total Float in the Entry table** of a new plan. Plans that already have their own columns keep them.
- **Clearer names.** The two contextual tabs are **Gantt Format** and **Sheet Format** (both were called Format). Compare Projects on the Project tab sits in a group called **Compare** (it was "Proofing"). **Progress › Update Tasks** opens Task Information at its Status tab and **Resource › Assign Resources** at its Resources tab. **Resource Pool** opens the Portfolio's Resource Pool (each resource's load across the plans against its capacity) instead of the Resource Sheet, and **Leveling Options** shows only the leveling settings. The buttons of the Schedule, Progress, Resource, Report and Project tabs have one-line tooltips that say what they do, instead of repeating their name.
- **One name for closing a period: Close Period.** The ribbon button (it was "Store Snapshot"), its dialog (it was "Store Period Performance"), the Update view, Tell Me and the help cards all say Close Period, and the help no longer points to a place that did not exist.
- **Readable Undo steps.** The Undo and Redo lists name every step in words ("Schedule options", "Gantt style", "Percent decimals", "Close period", "Add resource"), never an internal name, and in the chosen language.
- **Shortcuts for progress:** **Ctrl+Alt+D** Status Date, **Ctrl+Alt+B** Set Baseline, **Ctrl+Alt+U** Update Project. They are listed under F1 and in the button tooltips.
- **Export says which columns it writes.** Exporting to a workbook, OpenDocument spreadsheet, CSV, HTML or JSON opens a short dialog: the columns of the table in view (or of another table), each with a tick box, and how many will be written.
- **Easier to read and to use from the keyboard.** A 2 px blue focus ring shows where the keyboard is; small captions (ribbon group names, table headings, KPI labels) are at least 10.5 px; sidebar labels are 10 px and wrap instead of being cut off, with a wider sidebar in French and Spanish ("CONFIGURATION" shows whole).
- **More of the window in the chosen language:** the project duration in the status bar ("79.6 jours"), START and FINISH on the timeline, and the day letters of the Gantt timescale.

## 0.13.2 — 2026-12-19

- **See what moves before you click OK.** The dialogs that change dates now say, before anything changes, how many tasks would move and how the project finish changes ("14 tasks move · finish 07-Jun-27 → 26-Jul-27 (+49d)"); **Show tasks** lists them with their old and new start and finish. This is in Status Date, Keep Dates, Schedule Options, Change Working Time, Project Information and Update Project. The engine schedules the plan with and without the change, so the numbers are exact.
- **Keep Dates asks first.** Switching Keep Dates (Progress › Keep Dates or the status bar) now opens a short confirmation with what would move; nothing changes until you click Switch. Before, one click changed the dates at once.
- **What moved, after every change.** After any change that moves dates (an edit, Undo or Redo), the status bar says **N tasks moved · finish +Xd** and the Start and Finish cells that changed light up for a moment. Click the note to list the tasks with their old and new dates; ✕ hides it. Undo of several steps at once says what moved in all.
- **One wording for Keep Dates.** Everywhere it now reads as what happens to unfinished work when the status date passes it: it **stays on its planned dates** or **moves after the status date**. The status bar says **Unfinished work: stays / moves / mixed** (it used to say "Dates: move on", which read like an instruction). Schedule Options has two clear choices, for unstarted and for started work, instead of ticked boxes that meant the opposite. Project Information shows the setting with a Change button.
- **Retained logic and progress override explained.** Schedule Options and Project Setup say in one line what each does: with retained logic a task started early still waits for its predecessors to finish its remaining work (later dates); with progress override it goes on as if the links were met (earlier dates).
- **Hours in a day.** Project Information's "Hours per day" is now **Hours in a day (for durations)**, with a note that it only converts durations to days and that the working hours themselves are in the calendar.
- **The import report keeps Keep Dates in sight.** After importing a Project XML or XER file, the report shows Keep Dates on a highlighted row of its own, with the file's reason and a **Change…** button. When some tasks do not get the file's dates, Datum Plan tries the other Keep Dates and out-of-sequence settings and, when one gives more tasks the file's dates, says so ("With Moves after the status date, Retained logic, 27 of 27 would match") with an **Apply** button.
- **Reopen the import report.** The report is kept with the plan: open it again from the File page (**Import report**) or Project Information. Older plans open as before.
- **Dragging a bar says what it does.** The tip while dragging a bar says it sets **Start No Earlier Than** that date. A drag turns into a link only when the pointer goes clearly down or up (two rows, more than it went sideways) or with Alt held, so a move that drifts by one row no longer links two tasks by mistake.

## 0.13.1 — 2026-12-19

- **Actual cost and earned value stop at the status date.** On the dashboard's cost chart, the Earned Value and Cost reports and the Report Builder, the actual cost and earned value lines ran on flat to the end of the plan, as if nothing more would be spent. They now end at the status date; planned value and the forecast still run to the end.
- **One status date on every chart.** The cost, earned value, cash-flow and manpower charts put their status line at the start of the period that holds the status date and named it by that day ("Status · 30 Nov") while the S-curve said "Status · 4 Dec". Every chart now draws it at the status day itself and names that day.
- **Charts tell the truth about zeros.** A series of zeros (no slip at any snapshot, nothing late) is drawn instead of "No data yet"; money and hours charts with nothing in them, and pies, still say there is nothing to show. A doughnut or pie's legend now takes the colours of its slices, and the last value label under a bar chart (100.0 %) is no longer cut off. The planned line of the S-curve is a lighter blue on the dark theme, where the navy was hard to see. The Trend report shows its dates in the plan's date format.
- **% complete never writes a future actual date.** Typing 100 % (or dragging to 100 %) on a task planned to finish after the status date finished it on that later date; it now finishes it on the status date, and a start filled in for it is never after the status date either. Setting 0 % on a task with progress now asks first, because it also clears the actual start and finish.
- **Reschedule keeps the constraints you set.** Update Project › Reschedule replaced every constraint of the tasks it moved, so a Finish No Later Than became a Start No Earlier Than. It now adds a Start No Earlier Than only to tasks without a constraint of their own (or with an earlier Start No Earlier Than), leaves the others alone, and says so before it runs: "Adds a Start No Earlier Than constraint to 4 unstarted tasks… 1 with a constraint of their own keep it and are not moved."
- **Update Project says what really moves.** Its "Only move the status date" choice said nothing else changes; with Keep Dates off, unfinished work due before the new date does move after it. The text now says so, and points to Progress › Keep Dates.
- **Mark on Track** without a status date now says where to set one (Progress › Status Date) and opens it; its tooltip says it also clears the tasks' Expected Finish.
- **Recovery: Discard deletes the copy.** After a crash, Discard in "Recover unsaved work?" now deletes the recovery copy; closing the box with × keeps it for the next start.
- **Durations without long decimals.** Calculated durations (summaries, remaining and actual duration, variances) show one decimal ("13.1 days", not "13.11 days"); a task's own duration still shows as typed, and hours keep two decimals.
- **Update view:** summary rows are read-only (their progress rolls up from their tasks).
- **Sheets:** a new chart is placed beside the data, clear of any filled cells and other charts (below the data when that is far to the right), instead of over the cells next to the selection; a second text column in the selection (a vendor next to the package) is left out instead of becoming an empty series; a new chart is titled with its series' headings. The Name Box and Go To reach cells past the end of the grid (A5000 went to A200). The formula suggestions open above the cell when there is no room below, and scroll instead of running past the window.

## 0.13.0 — 2026-12-19

**Dashboards and reports print on real pages, and the preview shows exactly what prints.** The Project Dashboard, your own dashboards, the S-curves, the progress report and every other report are laid out once at the paper's width and cut into pages; the preview and the printed pages or PDF are the same. Each page has your header and footer and "Page n of N". A block (a chart, a card, a table row, a dashboard tile) is never cut across two pages, a heading is never left alone at the foot of a page, and a table that runs onto the next page repeats its header row.

**Charts print whole.** Charts on printed dashboards and reports were cut off (axes, legends, labels) or drawn at half size; they are now measured and printed with the same layout, at fixed paper sizes, and scale instead of being cut. The chart buttons (Format chart, Copy, PNG, Datum Plot) never print.

**Fewer, fuller pages.** On landscape A4 the Project Dashboard prints on three pages instead of five: the cards and the S-curve on page 1, the four charts on page 2, the tables after. Cards are smaller on paper, so more fit on a row.

**Always light on paper.** A dashboard printed or saved as PDF in the dark theme came out with black margins, dark cards and unreadable text; printing now always uses the light colours, and the colours print exactly as shown (card fills, bars).

**Adjust to % and Fit on pages work for reports.** Adjust to % scales a dashboard or report (60 % takes fewer pages); **Fit on** *n* page(s) makes it just small enough to take that many pages, and **Fit on one page** puts the whole dashboard on one sheet.

**Custom dashboards print in full.** Table tiles grow with their rows instead of losing them, and doughnuts and S-curve tiles are no longer cut at the bottom.

**Tidier printed reports.** The report title and the plan's name are not printed twice, the printed date is printed once (in the footer), and empty note sections of the progress report are left out. "Printed …" no longer shows on screen.

**The Print page says what prints and shows only what applies.** It names what is printed (the view, the dashboard's tab, the sheet), "What to print" appears only for the Gantt chart and the calendar, and the Legend and View tabs only where they apply.

**Gantt printing: more room for the chart.** **Chart share of the width** (with Fit to pages wide) keeps at least a quarter, 40 %, half or 60 % of the page for the chart, and **Name and dates only** prints just the task names, starts and finishes. When only one or two rows would be left for the last page, the pages shrink slightly to take them.

**Sheets print cleanly.** A small sheet with a chart no longer prints a blank second page: pictures and charts reach only as far as they cover (by the real column widths and row heights), a chart is kept whole on its page, and when only a chart is wider than the paper the page shrinks to take it. Sheets print without gridlines unless you tick **Gridlines** (as workbooks do). Printing a sheet shows "Printing: *sheet name*" and only the sheet's own page setup (scale, fit, margins, header and footer, gridlines).

## 0.12.7 — 2026-12-16

- **The month under way shows its actual progress.** On the S-curve's bars (dashboard, S-Curves view, Progress per period), the period that holds the status date had a planned bar but no actual one, because its actual is only known at the period's end. Its actual bar now shows the progress made up to the status date, and its label says so ("Dec 2026 (to 11 Dec)"). The planned bar stays the whole period's plan.

- **The dashboard adds up as the table does.** With linked plans (0.12.2) a master row that mirrors a package weighs the work that package holds and shows its planned %, but the dashboard, the S-curves and the period report still weighed it by its own length, spread its plan evenly and read each row's % rounded to whole numbers, so their actual and planned % could differ from the project row (for example 5.17 % against 6.03 %). They now use the same weights, planned % and exact % complete as the table.
- **SPI without costs.** SPI came only from earned value, which needs costs, so a plan with no costs showed an empty SPI card. Such a plan now shows **SPI (progress)**: % complete ÷ planned % at the status date (6.03 % against 5.39 % planned is 1.12, ahead). Plans with costs keep the earned-value SPI. Portfolio cards weigh their plans the same way.

## 0.12.6 — 2026-12-16

- **Summary bars print their progress:** the thin green line under a summary (and the project and subplan bars) that shows how much is complete now prints as on screen, with "Summary progress" in the legend.

## 0.12.5 — 2026-12-15

- **Prints show what the screen shows**, each with its own switch under **File › Print › View**:
  - **Links to other plans on the bars:** the purple labels of the Gantt's links to other plans ("Plan › ID task", "+N" for more) print beside the bars, with the dashed lead-in, after the bar when there is no room before it, and "→ …" for the plans that wait for a task.
  - **Cells as on screen:** % complete prints with its bar or fill and unfavourable values (negative variance, late, SPI/CPI under 1) in red, text or cell, as File › Options sets them.
  - **Row marks beside the ID** now include **⇢** (another plan waits for this task), next to ⇠, ! and ✎.
- **Task Mode prints as Auto or Manual** on one line (it wrapped as "Auto Schedu…").
- The legend's columns are as wide as their labels, so long ones no longer run into the next.

## 0.12.4 — 2026-12-15

- **The marks beside the row numbers print.** Late (**!**), manually scheduled (**✎**) and waits for a task in another plan (**⇠**) now print beside each row's ID, as the window shows them, and the legend at the foot of the page explains each one used. **File › Print › Row marks beside the ID** turns them off.
- **Task Mode can be printed:** it is offered under **Print › Choose columns** and prints as Auto or Manual (the table's own columns still print as before when all columns are chosen).
- For each task's full state on paper, add the **Indicators** column (View › Indicators › Add the Indicators column): its symbols print with their legend.

## 0.12.3 — 2026-12-14

- **Update Links now brings the packages' progress into an open master.** In 0.12.1 and 0.12.2 the window worked the progress out but applied only the links' dates to the open plans, so a master kept its old % complete and Update Links said "All links are up to date" while the tab still showed the update mark. The % complete, actual start and finish, the work each row stands for and its planned % now come across, and the message counts them.

## 0.12.2 — 2026-12-14

- **A master and its packages add up the same way.** A master row that mirrors a package heading now weighs as much as the work inside that heading (the sum of the durations of its tasks), not its length on the calendar: a procurement heading of 60 parallel items weighs what those 60 items hold. The master's package line therefore shows exactly the package's own % complete.
- **Baseline % Complete and % Variance match too:** a mirrored row takes the package's planned % at its status date, instead of spreading the work evenly along one long bar.
- **The master knows when a package has moved on:** its tab and Linked Plans show the update mark when a package's progress changes, not only its dates, and Update Links lists the % complete that will change.
- **Different status dates are named:** Update Links warns when a master and a package are on different status dates, since progress measured on different days cannot be compared.

## 0.12.1 — 2026-12-14

- **A master takes its packages' progress.** A task that mirrors a task in another plan (linked to it start-to-start and finish-to-finish with no lag, as a master's package rows usually are) now takes that task's progress with Update Links, not only its dates: the % complete (for a summary, its weighted % as the package shows it), the actual start, and the actual finish once everything under it is done. The master's summaries and its overall % complete roll it up, so the master and the packages agree.
- The mirrored row keeps the other task's finish, its progress is updated in the other plan (typing it in the master is refused with where to update it), Mark on Track and Update Project leave it alone, and the **Progress from another plan** indicator marks it.

## 0.12.0 — 2026-12-14

- **The window in five languages:** English, 简体中文 (Simplified Chinese), 日本語, Français and Español. English stays the default.
- **Choose it** in File › Options › Language, or with the quick switch on the View tab; the window changes at once, without restarting, and remembers the choice. On first start, when Windows uses one of these languages, Datum Plan asks once whether to use it and never switches by itself.
- **Mixed by default:** the ribbon, sidebar, menus, dialogs, messages and Help follow the language; column names, scheduling terms and codes (Total Float, Baseline Start, SNET, FS, SPI…) and your own data stay in English, and a column heading's tip gives its meaning in your language. **Terms too** translates them as well.
- **Month and day names** in the chosen language are a separate switch (off by default); date formats never change.
- **Prints and PDFs** stay in English unless Print › Language of the pages chooses another.
- The translations are new: corrections are welcome and will come in the next releases (0.12.x).

## 0.11.37 — 2026-12-13

- **Selecting rows in the registers** (procurement, documents and the other register sheets): a Shift-click on a row number could select one row too few, and a Ctrl-click one too many. Selecting rows adds buttons to the register's toolbar; in a narrower window, or with wider fonts, the toolbar then wrapped onto a second line and moved the rows under the mouse while the button was still down, which counted as dragging into the next row. A drag now starts only once the mouse really moves.

## 0.11.36 — 2026-12-13

- **Keep Dates travels through Project XML and XER.** A Project XML file written by Datum Plan carries the plan's two Keep Dates switches (and the receiving program's own setting for started work), so it reopens with the same dates. A Project XML file from another program opens with unfinished work kept on its planned dates, as that program schedules; an XER file with it moved after the data date, as that program does; the import report says which. When you export and the receiving program would schedule unfinished work the other way, the export report says how many tasks will show other dates there.
- **Loops between plans are named.** Start-to-start links both ways between two plans settle on the same dates, so nothing seemed wrong; Update Links now finds every chain of links that comes back to where it started across plans, names its tasks in the preview and after the update, and asks you to take one link out.
- **Command line CSV:** a task name with a line break, comma or quotes stays one field of one row (`datum-cli schedule FILE --csv`).
- **Procurement register:** more tests for selecting orders by their row numbers (Shift-click both ways, Shift+Down, Ctrl-click), and the window's live tests against the real engine now run on every change.

## 0.11.35 — 2026-12-13

- **XER files with several projects.** Import lists every project in the file (name, ID, activities, WBS nodes) and you choose the one to bring in. Nothing is dropped silently any more: the import report names the projects not imported and counts the relationships between them that were left out (and no longer counts the other projects' own links).
- **A fuller import report** for XML and XER: what was read (tasks, summaries, links, resources, calendars), then what was changed or left out, then whether the dates match the file.
- **Command line:** `datum-cli projects FILE` lists an XER file's projects; `--project ID` (or short name) chooses one for any command; without it, a file with several projects is refused with their names instead of reading the first. `datum-cli report FILE` prints the import report as JSON, and `--strict` fails when the dates differ from the file.

## 0.11.34 — 2026-12-13

- **Safe links between plans.** A link no longer takes the first open file with the right name. It finds its plan in a fixed order: the file at its place next to the linking plan (a copied or moved project folder keeps working), the path it was saved with, then the plan's own identity wherever it is. When two files could be it (for example two revisions of a package open at once) or none is found, it **never guesses**: the link keeps its last accepted dates, marked **stale**, until you choose. The order of the tabs never changes the result.
- **Every plan has a permanent identity**, given when it is first saved and kept when the file is moved, renamed or copied as a new revision; links learn it the first time they are updated.
- **Update Links shows what would change first:** each date that moves and the file it comes from, and each link it cannot follow with the files that could be it (**Use** to choose). Nothing changes until you click **Update**.
- **Stale link** indicator on tasks whose link is waiting for a choice; Linked Plans marks those links. Going to a linked task opens that very file.

## 0.11.33 — 2026-12-13

- **Keep Dates:** when the status date passes unfinished work, you choose what happens:
  - **kept on its planned dates** (new for started tasks): nothing moves when you change the status date. A task behind plan keeps its dates and shows as **late** (red indicator, Check Schedule › Invalid dates); dates change when you enter % complete, actual dates or an Expected Finish;
  - **moved after the status date**, as before: the finish dates forecast when the work left can end.
- **Switch it any time:** **Progress › Keep Dates**, or click **Dates:** in the status bar. In a master or one of its subplans it offers the project's other open plans at once.
- **Setup** asks it when the project starts (*Unfinished work and the status date*), and **Schedule Options** has a box for started and one for unstarted work, for those who want them set apart.

## 0.11.32 — 2026-12-13

- **Checked against a desktop scheduler** on a real plan of over 800 tasks: start, finish, total float, late dates and critical now match on every task, to the minute.
- **Calculate multiple critical paths** (Project › Schedule Options, and Setup › Critical paths): each chain that ends in the plan ends its own critical path, so a task with no successor has no float even when it finishes before the project does. A Project XML file whose open ends all show no float opens with it on, and the import report says so.
- **A start or finish no earlier than a date before the project start** now holds the task on that date, as other schedulers do. Check Schedule lists such tasks under **Before the project start**, since it is usually a mistyped year.
- **Project XML export** now writes each task's float, free float, early and late dates, and the critical flag as your options define it.

## 0.11.31 — 2026-12-11

- **The Indicators column** now shows each task's state as symbols, up to four per task, the most important first:
  - **status:** complete, late, deadline missed, behind plan, on time;
  - **constraints:** must start or finish on (red), no earlier than (blue), no later than (amber), as late as possible, an Expected Finish, a deadline it meets;
  - **logic:** critical, negative float, out of sequence, open end, driven by another plan;
  - **task and content:** manually scheduled, inactive, milestone, level of effort, split, notes, documents, steps, risks, a flag ticked, an over-allocated person.
- **View › Indicators:** the legend (every symbol and its meaning), tick boxes to choose which ones the column shows (kept with the plan), and **Show** to see only the tasks that have one. It can add the column to the table.
- The ▾ on the column's heading **filters by indicator** (by whole name: "Late" is not "As Late As Possible").
- **Printing:** the symbols print in the column, and the legend at the foot of the page lists the ones used.

## 0.11.30 — 2026-12-11

- **Tidier ▲▼ arrows:** on duration and number cells they now sit flush inside the cell's right edge, full height, like the ▾ of list cells (Task Mode, Resource Names), and show on the selected or pointed cell, which makes room for them. **None on % Complete cells** any more; the Details pane keeps them.
- **Mark on Track clears an Expected Finish** on the tasks it marks: on track means ending when planned, so an old expected date no longer pulls the finish away.
- **% Complete to 2 decimals.** Type 8.32 and it stays 8.32. **Mark on Track claims exactly the planned %** at the status date (8.32 %, not 8 %), so tasks on track no longer show a small negative variance that adds up on the summary rows. What you see follows the % decimals (Format › Percent). Older plans open as before; Project XML, which only takes whole numbers, gets the nearest whole % (never 100 % before the task is complete).

## 0.11.29 — 2026-12-11

- **The File page's side bar:** its icons are white again on the blue (the two-tone colours looked faded there), and every button (Home to Updates) fits the window's height, on a large screen or a small laptop, without scrolling: the buttons, icons and labels scale with the window.

## 0.11.28 — 2026-12-10

- **Project Setup, reworked** in the look of File › Options, with more settings and a proper end:
  - eight steps as square tabs (done steps ticked): Project, Calendar, **Scheduling** (new), Currency, WBS, Resources, Logos and **Finish**;
  - **Calendar:** click the **working days** (Mon to Sun) and set the **working hours** and break here, once for every working day, instead of choosing a ready-made calendar; holidays through Change Working Time…;
  - **Scheduling:** new tasks auto or manual, their task type, whether unstarted work keeps its dates when the status date passes, critical tasks (float limit or longest path), out-of-sequence progress, % decimals;
  - **Project** adds the description and the status date;
  - the last step sums the project up and has **Finish setup**; the other steps have **Skip for now** and **Next**.
- **Progress › Clear Baseline:** a button of its own, next to Unlock Baseline. It can clear one baseline or **All baselines** at once, for the project, the selected tasks or every open plan of a project.
- Fixed: **Align left** did nothing on number and date columns (they are right-aligned by default; the button cleared the alignment instead of setting left). Also in Sheets.
- The ▲▼ arrows sit **inside the cell, at its left**, where a number column has room, and the value is never under them. **No arrows on dates:** the calendar button is enough.

## 0.11.27 — 2026-12-10

- Fixed: **typing the Finish of a task under way did not hold.** With a status date, the work left on a started task runs from the status date, but a typed finish was measured from the task's start, so the task ended days earlier than typed (e.g. 18-Dec typed, 14-Dec shown). Now the work left ends on the day you type, the % complete stays and the duration follows. A finish before the work can resume is refused, with the day it resumes. The ▲▼ on the Finish cell follow the same rule.

## 0.11.26 — 2026-12-10

- **▲▼ to step a value** one step at a time: the selected cell of a duration, date, percentage or number column shows small arrows at its right edge, and so do those boxes in the Details pane. A duration moves by one of its unit, a date to the next or previous working day of the task's calendar (a Friday goes to Monday), a percentage to the next multiple of 5, a number by 1. Ctrl+Up and Ctrl+Down do the same while editing. The value is saved on Enter or when you leave the cell, as one change and one Undo step.
- Fixed: **% Complete as a filled cell** (0.11.23) drew a small square in the corner instead of filling the cell (its style shared a name with the fill handle).
- Fixed: in the Details pane's **General** tab, the rows under Expected Finish were shifted one place, so Priority's box sat beside "Responsible" and the WBS beside "Total Slack".

## 0.11.25 — 2026-12-10

- **The rest of the icons in two tones**, as 0.11.24 began: Home, pictures, Scroll to Task, % Complete, zoom, Merge, Wrap Text, Sheets, Fill, custom fields, manual and auto scheduling, Filter, Group, Sort, Insert, Split, Rename, Hide, Clear, Replace, notes, Lock and Unlock, calendars, Setup and the modules' buttons. Border, line and alignment buttons keep their plain drawings, which read best small.

## 0.11.24 — 2026-12-10

- **New icons, in two tones** like the family's other apps: a dark outline with a coloured fill that means something (blue for plans and sheets, green for done and money, amber for milestones and warnings, red for critical and over-allocation).
  - **Every view in the side bar has its own icon**: Logic, Location, Task Usage, Workload, Manpower, Look-ahead, Progress, S-Curves, Delay, Schedule Risk, Buffers and Portfolio no longer borrow another view's.
  - **The ribbon's main buttons** (New, Open, Save, Copy, Paste, Information, New Task, Link, Print, Import, Export, Reports, Dashboard, Resources, Calendar, Baseline, Level and more) are redrawn the same way.
  - In the dark theme the fills turn darker, so the outline still reads.

## 0.11.23 — 2026-12-10

- **A new Home page** (File › Home), in sections like the family's other apps:
  - **New:** a blank project, or Import from a file;
  - **Templates** with filter chips (All, Engineering & EPC, Construction, Software, Research), each with its small Gantt;
  - **Examples:** the guided Tutorial and the Linked plans example;
  - **Recent** plans as cards: a small Gantt, the finish, % complete and when it was saved. A project's plans (the master and its subplans) sit together under its name, with **Open all**.
  - Guide moves to the File page's side bar, beside Roadmap; **What's new** reads as headings and nested bullets.
- **% Complete as a filled cell** (File › Options › Task sheet): a thin bar under the value (as before), the cell filled up to the value, or the number only. Also for Physical % Complete and % Work Complete.
- **Unfavourable variances in red** (same place; off unless you switch it on): red text, or red text on a light red cell, for % Complete Variance, SV, CV and slack below zero; start, finish, duration, cost and work variances above zero; SPI and CPI under 1.
- **The project summary row can be formatted** (fill, font colour, bold and the rest of the Font group). It refused before, as it is not a task; its formatting is kept with the plan and printed.
- **Text Styles** (Gantt Chart Tools › Format › Styles, beside Bar Styles): bold, italic, font colour and fill for every row of a kind at once: the project row, summary tasks, critical tasks or milestones. A row's own formatting goes on top.

## 0.11.22 — 2026-12-10

- **A second calendar** (File › Options › Second calendar; asked for in issue #12): dates are also shown in Hijri (Umm al-Qura or tabular), Persian, Hebrew, Chinese, Buddhist, Japanese, Indian national, Ethiopian or Coptic, beside the Gregorian ones: in the Gantt timescale, the bars' tips, each day of the Calendar view, the tips of date cells and the status date. Display only: plans, dates and files stay Gregorian. Kept on this computer.
- **Project XML that opens in other scheduling programs with the same dates.** Fixed:
  - assignments had no dates, so other programs put every task with people on it at the project start; each assignment now carries its task's dates, and tasks with people are Fixed Duration (their durations no longer come out as 20.99 days);
  - a task held by a link to another plan now has Start No Earlier Than its exact start (it was the day's start);
  - level-of-effort tasks went out as one-day tasks; they are fixed bars from start to finish, without links;
  - a started task's duration now runs from its actual start to its finish, so its finish stays; its own duration travels as a Plan Duration field and comes back when Datum Plan opens the file;
  - the file gave a 5-day week and 20-day months whatever the calendar; it now follows the project calendar (a 7-day calendar: 3,360 minutes a week, 30-day months).

## 0.11.21 — 2026-12-09

- **Health, Safety and Environment (HSE)**, written out on the module's page, in Project › Modules, the dashboard tile, the workbook and help.
- **Copy and PNG for the pyramid**, like the charts: a sharp, page-wide picture with its title.
- **Targets** for LTIFR and TRIR: a rate turns green at or under its target and red over it (no colour without a target).
- **Rolling rates:** a chart of LTIFR and TRIR over twelve rolling months, with the targets; also in the workbook.
- **The pyramid's ratios:** each level against lost time injuries (1 : 12).
- **In a master, By plan:** each plan's man-hours and counts (also a workbook sheet).
- Months read as "Nov 2026"; the month holding the status date says how far it goes ("Dec 2026 (to 04 Dec)"), so its lower hours do not read as a drop.
- With no incident logged, the chart shows the man-hours per month and says so, instead of an empty count axis.

## 0.11.20 — 2026-12-09

- **HSE module** (Project › Modules › HSE): a simple monthly safety log, off until you switch it on.
  - **The pyramid:** six levels, from fatalities at the top to unsafe acts and conditions at the base, for the whole log or the latest month.
  - **The figures:** man-hours worked, LTIFR and TRIR per 1,000,000 man-hours (or 200,000), days without a lost time injury and safe man-hours since the last one.
  - **The monthly log:** type each month's man-hours and counts, or paste rows from a workbook. Man-hours left empty are the plan's earned man-hours; in a master, they include every subplan that keeps no log of its own, and a subplan with the module on adds its own.
  - A chart of incidents and man-hours per month, **Workbook** (a Summary with the pyramid, and the Monthly log with its chart), and an **HSE pyramid** chart tile for dashboards.

## 0.11.19 — 2026-12-09

- **Fold a project:** click the project's name on the tab strip to fold its subplans into one chip (**+4**, with a dot when one has unsaved changes); click it or the chip to unfold. Kept on this computer.
- **Many tabs:** tabs shrink evenly to fit instead of scrolling off, and a square **▾** at the right lists every open plan by project.
- A little more space between the tab strip and the timeline.

## 0.11.18 — 2026-12-08

- **Calmer, square plan tabs.** A project's tabs now sit together over one thin line in the project's colour, with the project's name at their left. The frame, the tinted backgrounds and the MASTER/SUB badges are gone; the master is marked **◆ M**. Every tab is square, like the rest of the app.
- **Short tab names:** right-click a tab › **Rename Tab…**. The full name shows on hover; the short name is kept in the plan (empty goes back to the plan's name).
- **Project colour:** right-click the project's name (or a tab › **Project Colour**) and choose one of eight colours. It is kept in the master, so every subplan follows it.
- **Add to Project:** a plan outside the project sits after a small gap; its right-click menu offers **Add to Project “…”**, which makes it a subplan of the open master.
- The ribbon's fold arrow (top right) is now a framed button you can see. The status bar's items are parted by light lines. The Manpower page's **Workbook** looks like a button.

## 0.11.17 — 2026-12-08

- **Man-hours by package and discipline** (Manpower › **By package and discipline**). In a master, each subplan is a package (open or not), and so is the master; a plan on its own is one package. A resource's Group is its discipline.
  - **Planned** hours are each task's baseline work spread over its baseline dates, so they stay as baselined when crews change. **Earned** hours are planned hours × the progress made in each period, up to the status date.
  - Pick a package, a discipline or both. Show **Hours** or **People** (hours ÷ one person's hours; set **A person works … h a week**, for example 48).
  - A chart of planned against earned per week or month with the cumulative curves, a histogram of planned hours by discipline, a table of planned, earned and % earned per discipline and package with totals, and the figures per period.
  - **Workbook**: Summary, Monthly, Weekly (each with a histogram and cumulative curves), By package and Detail (one row per package, discipline and period, for pivot tables).

## 0.11.16 — 2026-12-08

- **Fixed:** Format Chart › **Data table under the chart** did nothing on the S-curve with period bars (Report look), or on any chart with a date axis. The table now shows under it: one column per week or month, the period's bars and the cumulative curves at the period's end, with the series names and colours on the left. It is also in Copy and PNG.
- serde_json 1.0.157 (RUSTSEC-2026-0649).

## 0.11.15 — 2026-12-06

- **Save All** ([Ctrl+Alt+S], the double disk beside Save in the quick access toolbar, or File › Save All): saves every open plan with unsaved changes, master and subplans included, and stays on the plan you are looking at.
- **AutoSave switch** in the quick access toolbar: when on, every open plan that already has a file is saved to it about ten seconds after a change. Kept on this computer. A plan never saved still needs Save As once.
- **One status date and one baseline for the whole project.** In a master or one of its subplans, Status Date, Update Project ("Only move the status date") and Set Baseline offer **Also the project's other open plans**: the master and every open subplan take the change at once, each as its own Undo step. If one plan refuses it, none is changed.
- **Fixed:** in Schedule Options, the note under "Move unstarted work after the status date" pushed the rows below it out of line, so labels sat beside the wrong settings.

## 0.11.14 — 2026-12-06

- **A choice for what the status date does to unstarted work** (Project › Schedule Options › **Move unstarted work after the status date**).
  - **On** (as before): when the status date passes a task that has not started, the task moves to start after the status date, and its successors follow.
  - **Off**: the task stays on its planned dates and shows as late. The dates then change only when you enter actuals or progress or edit the plan, as some schedulers do by default.
  - Kept with the plan.
- **Late now also means "should have started":** an unstarted task due to start before the status date is marked late. Check Schedule's *Invalid dates* lists unstarted work due to start before the status date, not only work due to finish before it.
- For assistants: set_schedule_options takes keep_unstarted.

## 0.11.13 — 2026-12-05

- **Update from Spreadsheet** (Progress › Update › From Spreadsheet): bring in progress measured in a workbook or CSV, one row per activity.
  - Choose the file and sheet. The row with the titles, the key column and what each column brings in are found by their titles; check or change them.
  - Columns it can bring in: actual start, % complete, physical %, remaining duration, actual duration, actual finish.
  - Rows are matched to tasks by **Activity ID** (or unique ID, WBS or task name), never by row position, so the workbook can be in any order and hold rows the plan does not have.
  - A % column of shares (0.45) reads as 45 %. Empty cells leave the plan as it is.
  - Before anything changes, the preview lists every change (was → now), the IDs not in the plan, summary rows left out (they roll up) and any value it could not read.
  - **Update** applies it as one step (Ctrl+Z takes it back), as measured progress, and can set the status date at the same time.
- **Fixed:** a CSV with a title line above the table (no commas in it) was read as one column; the separator now comes from the first lines together. This also helps the Import Wizard.
- For assistants: update_progress_from_file previews (and with apply, makes) the same update.

## 0.11.12 — 2026-12-05

Progress is recorded only when you mean it.

- **Update Project no longer records progress by default.** Its first choice is now **Only move the status date**. Recording progress as planned (every task due by the date gets % complete and actual dates) and rescheduling unfinished work are choices of their own. Before anything changes, the dialog says what it will do ("Records progress as planned on 23 tasks, fills 23 actual starts and 9 actual finishes"), and recording progress asks you to confirm. Until now the dialog recorded progress whenever it was used to move the status date.
- **Status Date** (Progress › Period, or a click on the status date in the status bar) opens a small dialog that moves the reporting day and nothing else.
- **Assumed progress is marked.** Progress filled in as planned by Update Project or Mark on Track is marked **Progress Assumed** (a new column), and Check Schedule lists it as **Progress not measured** until you type the real figures; typing any progress field clears the mark.
- **Fixed:** Update Project "as planned" through the status date found nothing to update once the status date had been moved there (unstarted work is held after the status date); it now works from the planned dates, as Mark on Track does.
- For assistants: set_status_date moves only the date; update_project and mark_on_track say that they record progress and to ask first.

## 0.11.11 — 2026-12-05

- **Fixed: the dashboard's progress figures were rounded to one decimal**, so a small variance read "-0.0%" while the task sheet showed -0.05%. The Actual progress, Planned progress and Variance cards (and their change since last period) now use the plan's percent decimals (Format › Percent, at least one), the variance carries its sign (+0.05%, -0.05%), and "-0.0" never shows.
- **The timeline strip's height is adjustable:** drag its lower edge, or right-click it and choose Compact, Normal or Tall; the height is kept on this computer. On a short window it starts compact. A compact strip shows one lane of bars (summaries as a thin line above their tasks) and leaves out the milestone names under the band.

## 0.11.10 — 2026-12-03

- **Safer spreadsheet import.** The library that reads spreadsheets for import was updated to a version that fixes a published fault: a deliberately broken .xls, .xlsb or .ods file could crash the app or make it use up memory. Importing such a file now gives an error message instead.

## 0.11.9 — 2026-12-03

- **A cleaner timeline strip above the Gantt chart.** The dates sit on a scale above the band (months, or quarters and years on long plans), with the year on the first label and on each January, so labels no longer run into each other. The band is framed, with faint lines at each period; tasks show their names inside their own bars; milestone names sit under the band and are left out where they would overlap. Today is an amber line with a TODAY flag. Start and Finish have their own columns, set off by a line. The placeholder no longer has lines drawn through it.
- **The sections are set apart:** a firmer line under the timeline and under the formula bar, and the formula bar on its own shade, so the timeline, the formula bar and the task sheet read as three parts.
- **Fixed: the project summary row could not be renamed.** Its name is the plan's name: edit it in the cell (F2 or double-click) or in the formula bar, as in Project Information.

## 0.11.8 — 2026-12-03

**Critical chain, part two.** Every chain is protected, phases and gates can have their own buffers, and buffers can be sized four ways.

- **Every chain end gets a buffer.** Until now only the chain that ended last was protected. Now each chain that ends on its own (a phase held by a Start No Earlier Than date, or work nothing else waits for) gets a **Phase Buffer**, and feeding buffers protect every chain, not only the critical one. A chain that ends with a milestone gets its buffer before the milestone, so the milestone shows the date to promise.
- **Milestone buffers** (option): one before each milestone on a chain, sized from the work since the last one, so each phase gate has a date that holds.
- **Feeding chains start as late as their buffers allow** (option, on by default), unless that would put a person on two tasks at once. Turning critical chain off puts them back to as soon as possible.
- **Resource buffers** (option): an alert milestone a few working days (5 by default) before a person joins a chain, listed under **Resource alerts** in the Buffers view.
- **Buffer sizing:** half of the safety removed, the root of the sum of squares, **a share of the chain's length**, or **from the risk analysis** (the project buffer is the finish at 50, 80 or 90 % less the focused finish). And a **smallest buffer** in days.
- **Check.** The dialog and the Buffers view list anything left unprotected (a milestone with nothing before it, a chain with no safety) and any buffer that runs past the start of a later phase held by a date.
- **New columns:** Buffer Size, Buffer Used (days), Chain Complete and Buffer Zone. The Critical Chain column marks every buffered chain. The Buffers view lists each chain.
- **Project XML keeps critical chain:** safe and focused durations, buffer size, type and chain travel as named extended attributes, and a file saved with buffers opens with critical chain on.
- For assistants: critical_chain takes the new options and returns the chains and the warnings.

## 0.11.7 — 2026-12-03

**Critical chain.** Plan with honest, unpadded estimates and protect the finish with buffers.

- **Safe and focused durations.** Each task can have a Safe Duration (with the usual padding) and a Focused Duration (no padding, about even odds), as columns under Schedule. Turning critical chain on sets focused durations to a share of the safe ones (half by default) and keeps any you typed.
- **Project › Critical Chain › Turn On.** The plan runs on the focused durations, people are levelled, and the critical chain is found: the longest chain of tasks counting both the links and who waits for whom. It shows in red.
- **Buffers.** The safety taken out is pooled into buffers, shown as amber bars: a Project Buffer at the end of the chain (its end is the finish to promise) and a Feeding Buffer wherever another chain joins it. Sized at half of the safety removed, or the root of the sum of squares for long chains.
- **Buffer status and the fever chart.** Project › Buffer Status takes a reading on the status date: each buffer gives up what its chain has used, so the dates it protects hold until it runs out. The Buffers view plots every reading on a fever chart (green, yellow, red) with a table of the buffers.
- **Finish date odds.** With critical chain on, Schedule Risk runs each task between its focused and safe durations and leaves the buffers out: the chance of meeting the finish to promise.
- **Rebuild Buffers** after the plan changes; **Turn Off** puts every task back on its safe duration.
- For assistants: three AI Link tools (critical_chain, critical_chain_status, update_buffer_status), and the Ccpm and BufferStatus operations on the command line.

## 0.11.6 — 2026-11-28

- **Fixed: editing a wrapped cell.** The edit box was one line high at the top of a tall row: the text scrolled sideways and the cell's own text showed through under it. It now covers the whole cell, wraps the text the same way and grows as you type; Enter saves, Esc cancels.
- **Drag rows to move them.** Select a task by its ID, then drag the ID up or down: a blue line shows where it goes. It moves with the tasks under it and takes the outline level of its new place; one Undo takes it back. (In outline order: clear a sort or grouping first.)
- **Undo and Redo name the step** ("Undo: Edit Duration"), and the ▾ beside each lists the last steps: click one to take back it and every step after it.
- **Replace in the task sheet** (Ctrl+H, or Home › Editing › Find › Replace): Replace changes the match in the active cell and goes to the next; Replace All changes every match in one step. Calculated columns are left alone.
- **Choose the bar label** (Gantt Chart Tools › Format › Bar Label, or right-click the chart): Resource Names, Task Name, Task Name and Resources, Start and Finish, or % Complete. Kept with the plan, and printed.
- **Dialogs remember your last choices:** Set Baseline (which baseline, entire project or selected tasks), Update Project (reschedule), Split Task, the column mapping of the Import Wizard (a heading mapped once is mapped the same way next time), and the last filter, grouping and sort you applied.

## 0.11.5 — 2026-11-28

Everyday comforts in the task sheet and the Gantt chart.

- **Wrap Text on the task sheet.** Right-click the **Task Name** heading (or any text column) and choose **Wrap Text**, or use **Home › Alignment › Wrap Text**: long names break onto up to four lines and the row grows to fit, with the Gantt bar kept in the middle of its row. Widen the column and the rows shrink again. Kept with the plan, for each table. A name that does not fit shows whole when you point at it.
- **Find in the task sheet** (Ctrl+F): a find bar that looks in every column shown and lights up the matches; Enter or F3 goes to the next, Shift+Enter to the one before. **Go To** (Ctrl+G) goes to a task ID. Both are also in **Home › Editing › Find**.
- **Ribbon tooltips name the shortcut** (Cut (Ctrl+X), Link (Ctrl+F2)…), and **F1** lists every shortcut by area: task sheet, Gantt chart, everywhere.
- **The window's title names the open file**, with • while there are unsaved changes, as the taskbar shows it; the status bar says **● Unsaved** and shows the sort in use (click it to go back to ID order).
- The task menu (right-click) has **Insert Task Below**, and **Paste** pastes what you copied.
- **Best Fit** (double-click a column edge) measures the text as it shows, so bold or wide text is no longer cut. The Document and Procurement registers fit a column on a double-click too, and their column widths are kept with the plan instead of on one computer.
- Deleting a **summary task** (and every task under it) or a **calendar** asks first.
- **Gantt chart:** click the chart, then Ctrl++, Ctrl+− and Ctrl+0 zoom in, out and to the whole project; **View › Zoom › Today** scrolls to today. When you drag from a bar to another to link them, Shift makes a start-to-start link and Ctrl a finish-to-finish one; Esc cancels a drag. Pointing anywhere on a bar shows its dates.

## 0.11.4 — 2026-11-26

Room to see large plans on a laptop screen, and the S-curve page scrolls again.

- **Fixed: the S-Curves page did not scroll**, so the charts and the data table below the first screen could not be reached. (Issue #8)
- **Collapse the ribbon** to its tab names for more room in every view: Ctrl+F1, a double-click on a tab, or **⌃** at the end of the tabs. A tab you click then shows its ribbon over the view until you click a command or elsewhere; the same keys pin it again, and the choice is remembered. (Issue #7)
- **Logic view for large plans:** **Fit** shows the whole plan across the window, **−**/**+** and Ctrl + mouse wheel zoom about the pointer, dragging the background moves the view, and the date ruler stays at the top as you scroll down. Zoomed far out, names are left off so the plan's shape fits (point at a bar for its name), and month labels thin out so they never overlap. (Issue #7)
- A library the app's window uses for cookies is updated (cookie 0.18.3) for a newly published security advisory.

## 0.11.3 — 2026-11-23

- **The Logic and Location views show their legend at the top**, in a box like the Network Diagram's, instead of under the diagram where it scrolled out of sight. (Issue #5)

## 0.11.2 — 2026-11-23

- **Fixed: the Logic view (time-scaled logic diagram) did not open** in the app ("invalid args"). The window sent two of its settings under names the app did not accept. A new test checks every command's settings so this cannot happen again. (Issue #3)
- A library the app uses to read web addresses is updated (url 2.5.9) for a newly published security advisory.

## 0.11.1 — 2026-11-21

The time-location view, and an audit of the calculations added since 0.9.37.

- **Location** (sidebar; also View › Time-Location): chainage across, time down. Each task with a **Chainage From** / **Chainage To** is a line from where it starts at its start to where it ends at its finish: a crew moving along a pipeline or road is a sloped line, work in one place a vertical bar. Critical work in red, the status date, your unit, Months/Weeks/Days, double-click to the Gantt chart, and it prints.
- Chainages read as numbers or in station form: 12+500 is 12.5 and 12+50 is 12.05 (kilometres + metres).

**Audit.** Every calculation added since 0.9.37 was checked against hand figures (16 new tests). What was wrong, and is now right:
- A task that started after the status date put all its work done on its first day (it showed a person as overloaded); the work done now takes its own days.
- Typing Work for a task with hours typed per day was ignored; it now replaces them.
- Giving a role's work to someone already on the task, where either had typed hours, added units and lost the typed days; the days are now added together, so the work stays the same.
- Project XML wrote the planned work instead of the typed hours.
- Weather: days made working by an exception (a worked Saturday) and short days were never lost, and days before the status date were counted as lost.
- An Expected Finish stretched a milestone; milestones now ignore it.
- 12+50 was read as 12.5.

## 0.11.0 — 2026-11-21

The time-scaled logic diagram.

- **Logic** (sidebar, beside Network; also View › Time-scaled Logic): the network on the timescale. Each task is a bar at its dates with its ID and name; links run between the bars.
- Tasks share a line when their dates allow, and a task stays on the line of the task that drives it, so each chain reads left to right. Names are measured, so they never run into each other at any scale.
- Critical work and its links in red, links that do not drive their successor dashed, the status date in green; a band per top-level phase or one band; Months, Weeks or Days.
- Double-click a bar to show the task in the Gantt chart. **File › Print** prints it at the paper width.

## 0.10.1 — 2026-11-21

Weather in schedule risk.

- **Weather** row in Change Working Time: the share of a calendar's working days lost in each month (for example 20 % in January, 5 % in July).
- The plan's dates do not change. In each Schedule Risk run, every working day on that calendar is lost with its month's chance, so tasks on it slip by season; the notes give the working days lost per run on average.

## 0.10.0 — 2026-11-21

Risk branching.

- **Branch…** on a risk in the Risk Register: activities that happen only when the risk does (a failed test means repair, then a re-test), each with its days, an optional least–most range and a cost, after a chosen task and before the task they hold up (or every task that follows it).
- **Schedule Risk** puts the branch in, one activity after another, in the runs where the risk happens and leaves it out in the others; its cost counts in those runs.
- **Risks in the analysis** shows, for each risk, how many calendar days later its runs finish on average than the runs without it.

## 0.9.41 — 2026-11-21

Expected Finish, and constraints on days off.

- **Expected Finish** (task form and column): a task under way finishes at the end of that day; its remaining work stretches or shrinks to fit (never ending before it resumes after the status date). Successors follow; the total work stays. Ignored before the task starts and once it is finished. XER files read and write it.
- **Finish No Earlier Than a day off** now finishes at the end of the next working day, as Start No Earlier Than a day off starts on the next one (it used to finish on the working day before).

## 0.9.40 — 2026-11-21

Roles.

- **Roles** (generic resources): set **Role** to Yes on the Resource Sheet for a resource such as Mechanical Engineer, with Max as how many; plan with it before the names are known.
- **Assign people…** on a role: its tasks, and the people who could take them, the role's trade first, with the free hours each has on the role's days. **Give to** hands the ticked tasks to a person, keeping units, rate table, contour and typed hours (added to their units when they are on the task already). One Undo step.
- **AI tools:** `role_candidates` and `assign_role`.

## 0.9.39 — 2026-11-21

Type the hours per day.

- **Task Usage** and **Res. Usage** by **Days**: each person's cells on a task take typing. Type a day's hours (0 to 24); the person's work on the task becomes the sum of their days and the cost follows, while the dates stay.
- Days the task does not work (weekends, holidays, after its finish) are refused.
- The Work Contour column shows **Edited**; choosing a contour clears the typed hours. Typing the names again keeps them; a longer or shorter task stretches the pattern with the same total.
- Progress, the S-curves, Workload and Manpower use the typed hours.
- **AI tools:** the operation `DayWork` (task, person, day, hours) through `apply_operation`.

## 0.9.38 — 2026-11-21

Work contours.

- **Work Contour** column: how the people's hours spread over a task. Flat (as before), Back Loaded, Front Loaded, Double Peak, Early Peak, Late Peak, Bell, Turtle, or your own curve (`Custom: 10, 40, 100, 40, 10`, the effort in equal parts of the task).
- The total work, cost and dates stay the same; Resource Usage, the Resource Graph, Workload, Manpower and the cost and earned-value S-curves follow the curve.
- Progress takes the work done from the start of the curve, and the rest follows it from there.
- Typing a task's people again keeps each person's contour and cost rate table (the rate table used to fall back to A).
- Project XML files read and write the contour (a custom curve is written as flat).

## 0.9.37 — 2026-11-20

Hardening: a full audit of the calculations, with a test for every fault found (118 new tests). What was wrong, and is now right:

**Scheduling**
- A completed milestone took time; free float could exceed total float; finish-to-finish from the end lost float on the forward dates.
- A summary's deadline did not limit its subtasks; a task with an actual start after the status date lost its work done.
- A percentage lag from a summary used the wrong span; a critical milestone's late finish fell one working day late.
- Changing the duration of a Fixed Work task, or the people on an effort-driven Fixed Duration task, did not rescale the work.

**Progress and cost**
- Rate tables: a rate change did not reach the cost; the latest dated rate now applies.
- Split tasks booked work into their pause; level-of-effort work now spreads over its span.
- Planned value left out fixed costs charged at the start; Resource Usage left out per-use and material costs; the actual cost curve now adds up to the actual cost.
- An on-plan progress update finished a task a day late: % complete from dates, typed actual or remaining durations now rounds to the nearest (2 of 3 days is 67 %).
- Summary planned % is weighted by duration; flag columns roll up as yes/no.

**Analysis**
- Check Schedule counted every open end as missing logic but one start and one finish; links to other plans now count as logic; leads and lags are shares of links.
- Time-impact and risk delays on a task under way now add to the work left; risk cost moves only with work-resource hours.
- A collapsed as-built schedule keeps a hold as a hold; Milestones: at risk means float at or under the warning.

**Registers**
- Own formula columns showed counts of days as dates; recurring obligations from a month end drifted; new rows could reuse a deleted row's number; an invoice kept a removed payment.
- Procurement: a delivered order earned no manufacturing; Document Register: revisions Z → AA, 01 → 02, codes match ignoring case, negative offsets, submissions read in the order sent.

**Files and Sheets**
- XER: resource limits, group, initials and e-mail; must-start/finish-on constraints; finish constraints at the day end; text in Windows code pages (also CSV).
- XML: finish constraints at the end of the day; initials, e-mail and overtime rate written. MPX and project XML percentages.
- Sheets: `^` is left-associative; dates with times; elapsed durations; `Tasks[WBS]` is the outline number and `Tasks[Activity ID]` the activity code.

**Many plans**
- Scenarios: tasks added on both sides no longer share numbers; a merge keeps tasks the plan deleted deleted; resources matched by name; snapshots left out; built from the open tab with unsaved edits.
- Links to a plan that cannot be scheduled keep their dates and are reported; pasting tasks into another plan keeps the people by name.
- Subplans: % complete as the plan shows it; a copied project folder opens its own subplans; a subplan cannot take subplans or a second master; portfolio averages are weighted by work.

**Window**
- Print date ranges, today lines, register dates and fill series follow the computer's own day (not UTC); typed register dates follow Options › Date format.

## 0.9.36 — 2026-11-20

The Workload view.

- **Workload** (sidebar): people against weeks or months, grouped by trade. Each cell is the hours booked against the hours the person can work (their calendar and maximum units), coloured from free to full, red when over; a trade adds up its people; Peak is a person's busiest period.
- Show **hours booked**, **% of capacity** or **hours free**; **only people over capacity**.
- Open a person to the tasks that make up their hours, week by week.
- **Drag a task to another person** to hand it over (same units), or **to a later week** to start it then. One Undo step each.
- **AI tools:** `workload` and `move_work`.

## 0.9.35 — 2026-11-20

Milestones, and several baselines on the Gantt.

- **Milestones** (sidebar): every milestone with its date in each baseline, its forecast or actual, the variance against the baseline you compare with, its deadline and contract date, the float left, how far it moved since the last period close, and a status: Late, Slipping, At risk, On track, Achieved or Achieved late. Filters for open, late or slipping, and the next six weeks; the trend chart one click away.
- **A chart of baselines and forecast:** each milestone on one time axis, a diamond per baseline in its own colour, the forecast in red when late, a line from baseline to forecast, deadlines and the status date.
- **Several baselines on the Gantt:** Format › Baseline › **Also show Baseline n** draws up to three more baselines under the bars, each a stripe in its own colour.
- **AI tool:** `milestones`.

## 0.9.34 — 2026-11-20

The Task Board.

- **Board** (sidebar): the plan's tasks as cards in Not started, In progress, Blocked and Done. A card shows the critical edge, total float in days, progress, steps done, the people on it, its finish (red when late) and the vendor documents and orders it waits for.
- **Drag a card** to start it (actual start on the status date), finish it (actual finish, 100 %), take it back, or block it with a reason. One Undo step each.
- **Blocked by what it waits for:** a task waiting for a document or an order that is late for it shows as blocked, with what it waits for.
- **Columns by any field** (people, responsible, priority, activity codes, your own fields): dropping a card gives the task that value. **Swimlanes** by a field or by phase.
- **Look-ahead** of 1 to 12 weeks, **WIP limits** per column (red when over), **Print A3**.
- **Documents and orders on the same board:** drag a document to With the client to log its next submission, to Final or To resubmit to log the return; drag an order on to record its milestones.
- **AI tools:** `task_board`, `move_card` and `set_board`.

## 0.9.33 — 2026-11-20

The Contract Register: the whole contract as a workbook.

- **Contract Dates & Payments becomes the Contract Register**, with eight tabs along the bottom: Dashboard, Contract dates, Payments, **Variations**, **Notices**, **Guarantees**, **Invoices** and **Obligations**. Each is a spreadsheet grid (type, paste from a workbook, fill down, sort, filter, the formula bar), and a tab's badge counts its rows that need attention.
- **Variations:** claimed and approved money and days, waiting days, the delay event it comes from (**From a delay event**); approved ones make the revised contract value.
- **Notices and time bars:** due the days the contract allows after the event, per kind of notice (Settings); counted down in amber and red; **Mark sent**.
- **Guarantees and insurances:** days to expiry, the task whose finish releases them, and **Extend or reduce** when one expires before it is released.
- **Invoices:** **Raise invoice** from the selected payments; due by their terms, overdue after; certified, retention and paid. A payment is invoiced and paid by the invoices that bill it.
- **Obligations:** once or every week, month or quarter, the next due date worked out; **Mark done**.
- **Dashboard:** the revised value, damages at risk, what is waiting in variations, and six lists of what needs attention.
- **Sheets:** `Variations[…]`, `Notices[…]`, `Guarantees[…]`, `Invoices[…]` and `Obligations[…]` in every formula.
- **AI tools:** the contract's variations, notices, guarantees, invoices and obligations; and for the registers, many at once: log the next submission of several documents (`log_submissions`, the same revisions, purposes and transmittal numbers as the window), log their returns, record a milestone for several orders, a document's or order's card, and the registers' lists, own columns and status words.

## 0.9.32 — 2026-11-20

The registers work like workbooks: a Dashboard first, then their sheets on tabs along the bottom.

- **Document, Procurement and Contract registers** open on a **Dashboard**, with tabs along the bottom as in Sheets: Dashboard, Register, Transmittal log, Transmittals; Dashboard, Register, Expediting log; Dashboard, Contract dates, Payments.
- **The whole window for the grid:** on a register or log tab the spreadsheet fills the window down to the tabs; the key figures stay on the Dashboard.
- **Dashboards** show the key figures, **what needs attention** (first issues overdue, reviews past their period, documents to resubmit; orders late for the plan, milestones overdue, next deliveries; contract dates late or at risk, payments due), the S-curves and the breakdowns. Click a row to open its card.
- Each register remembers the tab it was on.

## 0.9.31 — 2026-11-20

The AI Link reaches Claude Code, and plan files without the window.

- **Claude Code:** Home › AI Link shows two commands to copy and run once in a terminal: one for the plan open here (with the AI Link on, you see each change at once), one for plan files without the window.
- **Plan files without the window:** `Datum Plan.exe --mcp-file [FILE]` and `datum-cli mcp [FILE]` now give an assistant every plan tool (tasks, resources, calendars, codes, progress, baselines, risk, delay analysis, earned value, sheets, dashboards, the contract, document and procurement registers), not only a few. It opens a .dplan, Project XML or XER file, or starts a new plan, and writes only when asked: save_plan, save_plan_as (an existing file is replaced only when the user agrees) or export_plan.
- **Registers:** the formula bar says "Row 4" or "3 rows" when whole rows are selected.

## 0.9.30 — 2026-11-19

The Procurement Register works like a spreadsheet too.

- **Register and expediting log as spreadsheets**, as in the Document Register: type in cells, Tab and Enter, paste rows straight from a workbook, fill down, sort and filter, show or hide columns, the formula bar. Every milestone (RFQ, PO, manufacturing start, inspection release, delivery) has a planned and an actual column; a planned date left empty comes from the order's task and shows grey.
- **Record milestone** for every selected order at once (one date), and **Note** (one expediting note for all of them). The expediting log is its own grid: type an item number in its empty row to add a note there.
- **The order card:** double-click an order for its milestones planned and actual, forecast, float and notes.
- **Settings in tabs:** General (weights, weighting, inspection days, amber float, link to the Document Register), **Lists** (sub-vendors, countries of origin, states, your own), **Columns** of your own (formulas per order such as `=[Delivery planned]-14`), **Status words**, **Templates**, **Delete register**.
- **States:** Active, Hold, Cancelled (or your own); a cancelled order stays in the register, struck through, and is left out of progress.
- **Import** also reads a workbook's settings sheet: the milestone weights in use, the weighting and the inspection release days.
- **Sheets:** `Orders[…]` and `Expediting[…]` are tables every formula can use, your own columns included.

## 0.9.29 — 2026-11-19

A formula bar for the registers.

- **Above the Document Register and the transmittal log:** the selected cell's column and row, and its whole content, as in a spreadsheet's formula bar. Click in it to change the value (Enter keeps it, Esc leaves it); a long title or document number can be read and edited in full there. On a worked-out (grey) cell it shows the value, read-only.
- Settings › Lists: the name box beside a discipline hints “name” (its grey hint read like a value).

## 0.9.28 — 2026-11-19

The Document Register works like a spreadsheet.

- **Register and transmittal log as spreadsheets:** type in cells, Tab and Enter, paste rows straight from a workbook, Ctrl+D fills down, Delete clears, Ctrl+Z undoes. Type in the empty row at the foot to add a document. Vendor, package, discipline, type, class and state drop down as you type. White cells are typed; grey cells are worked out by the app. Sort and filter by any column; show or hide columns.
- **The log is linked to the register:** type or pick a document number in the transmittal log and its title, class and vendor fill in; the revision, purpose and date are proposed. Or select documents in the register and **Log submission** (one transmittal number for all of them) or **Log return** (one date and code for all of them).
- **The document card:** double-click a document to see where it stands in its steps and every revision, code and date.
- **Transmittals:** each transmittal number with its documents, and its cover sheet as a PDF.
- **Settings in tabs**, with new **Lists** (vendors, packages, disciplines with names, document types, states, and lists of your own: rename a value and every document follows), **Columns** of your own (text, number, date, list, or a formula per document such as `=[Review due]-TODAY()`), the client's **Status words**, and **Delete register**.
- **States:** Active, Hold, Deleted, Superseded (or your own); a document in a state that does not count stays in the register, struck through, and is left out of progress.
- **Import** also reads a workbook's settings sheet: return codes, issue purposes, the P date, review days and public holidays (as a calendar for the reviews).
- **Sheets:** `Documents[…]` and `Transmittals[…]` are tables every formula can use, your own columns included.

## 0.9.27 — 2026-11-18

Fixes to the registers.

- **Document Register › Settings:** the classes and their steps now take the dialog's full width, so every column shows (weight, days, and the ↑ ↓ × buttons). The return codes and issue purposes sit beside the planned dates.
- **Progress tabs** of the Document, Procurement and Contract registers: the S-curve and the per-period chart showed as thin empty bars on a long page; they now draw at full height.
- **Transmittal log:** the purpose and the return code of each submission show in full (a returned code could look empty).

## 0.9.26 — 2026-11-18

The Document Register follows each client's own rules.

- **Return codes are yours:** type each code and its meaning and tick whether it accepts the document or asks for it again. One client's Code 1 can be a rejection and Code 3 an approval.
- **Classes and their steps:** name the classes (any number) and give each its own steps. A step says which issue purposes it counts, whether it is the issue we send or the client's return, which codes count for it (empty: any code that accepts), its progress weight and, if needed, its own days instead of the review and turnaround. The register, the S-curve, the forecast and the workbook export follow the steps.
- **Templates:** Save as Template… keeps a client's whole set-up (codes, purposes, classes, steps, days) for the next project; Use a template applies it.
- **Import** skips deleted, void and cancelled rows, reads the "counts for progress" column, takes a planned first-issue date where the sheet has one, and matches classes by name.
- Plans from earlier versions keep the three standard classes and give the same figures.

## 0.9.25 — 2026-11-18

Every list in the task sheet in two clicks.

- **Resource Names** shows its ▾ on the cell under the pointer: one click lists the people, one click on a name assigns it (or takes it off again). Units typed before, such as [50%], are kept. **Type names and units…** (or F2) still opens the cell for typing, and **No resources** clears it.
- **Custom fields with a lookup table** (even those that also take typed values) show the ▾ too: one click to the list, one click on the value, with **Type a value…** for anything else.
- Double-click, Alt+Down or F4 open these lists straight away, as for Task Mode. With several rows selected, the choice goes into all of them.

## 0.9.24 — 2026-11-17

Small pictures for every command, as in a spreadsheet.

- **The chart's menu** (right-click, or ⋯ beside the chart): each command has its own icon: Format (the part's own picture), Change Chart Type, Select Data, Move Chart, Save as Template, Reset to Match Style, Copy and Save as Picture, Duplicate, Bring to Front, Send to Back, Delete; on a series its chart type, secondary axis, data labels and trendline; on a bar its colour; on an axis its gridlines and number format; on the legend its position.
- **Chart Tools › Chart Design** on the ribbon: each command has its own picture (Add Chart Element, Quick Layout, Switch Row/Column, Select Data, Change Chart Type, Move Chart, Format Chart, Reset to Match Style, Save as Picture).
- **Add Chart Element** and the **+** beside the chart: an icon for each element (axes, axis titles, chart title, data labels, data table, gridlines, legend, trendline).
- **The Format pane:** its tabs and its title show the part being formatted.
- **A cell's menu in Sheets:** every command has its icon now (Insert, Delete, Clear Contents, sort, filter, notes, links, Format Cells, Number Format, rows and columns, Freeze Panes, AutoSum, Insert Function, Plan Data, Define Name, Data Validation, page breaks and print area).
- On a series or an axis, the menu now says what a click will do (Plot on Primary Axis / Plot on Secondary Axis, Add or Remove Major Gridlines).

## 0.9.23 — 2026-11-17

Fixes found in use: the charts, and choosing Task Mode.

- **Dragging a chart** no longer jumps ahead of the pointer: it follows the mouse smoothly and stays exactly where you drop it (in its cell, at the place inside it). The workbook export keeps that place.
- **File** closes the Format pane: it no longer stays on top of Home, Open and the rest.
- **Style previews** (the brush, and Chart Styles on the ribbon) show the look only: shapes, colours, gridlines and background, without the tiny legend and axis text that made them unreadable.
- **The Format pane no longer covers the chart:** the sheet scrolls so the chart stays beside it.
- **Task Mode and other list columns in two clicks:** a ▾ shows on the cell under the pointer; click it, then the value. Double-click or Alt+Down opens the list straight away (no more double-click, click, click). With several rows selected, the value goes into all of them.
- **Nothing sits over the chart:** the Format, Copy and × buttons over its corner are gone; the ⋯ menu button joins the +, brush and funnel beside the chart (Format, Copy and Delete are in that menu and on a right-click).

## 0.9.22 — 2026-11-17

Chart data, chart sheets and the finer details.

- **Select Data:** each series' name and cells, added, removed, reordered or left out; the category labels; Switch Row/Column; how empty cells show. **Pick…** hides the dialog so you can select the cells on the sheet (or another tab) and press Enter.
- **Chart sheets and Move Chart:** move a chart to a tab of its own, where it fills the window, or onto another sheet; its ranges keep reading the same cells. A chart sheet prints the chart alone and goes into a workbook as a chart sheet.
- **Data table** under the chart: each series' values under its category, with its colour key (also in the workbook).
- **One bar or point in its own colour:** click a selected series again to select one bar, then right-click › Point Colour.
- **Date axes by month:** dates a month apart read as Jun-27 (a year apart as 2027) unless the axis has its own format; **Label angle** (level, slanted, upright) and **Label every** set how the labels sit.
- **Data labels** show the value, the series name, the category or both, outside or inside the end, centred or at the base (above, below or centred on a line).
- **Empty cells** show as gaps, as zero, or with the line joined over them.

## 0.9.21 — 2026-11-17

Chart Tools: the ribbon tab and the buttons beside a chart.

- **Chart Tools › Chart Design** appears on the ribbon while a chart on a sheet is selected (and opens when you insert one): Add Chart Element, Quick Layout, Change Colours, the chart styles drawn with your data, Switch Row/Column, Select Data, Change Chart Type, Format Chart, Reset to Match Style and Save as Picture.
- **Three buttons beside a selected chart:** **+** ticks chart elements on and off (axes, axis titles, title, data labels, gridlines, legend, trendline, each with its options); the **brush** gives styles and colour sets; the **funnel** leaves series or categories out of the chart without touching the cells.
- **Change Chart Type** is a dialog: every type, its variants drawn small with the chart's own data, a large preview, and a **Combo** tab to set each series' type and axis (columns with a line on the secondary axis in one click).
- **Switch Row/Column** turns rows into series and series into categories.
- Saving a chart template asks for its name in the app's own box.
- A workbook export leaves out the series hidden by a chart's filter.

## 0.9.20 — 2026-11-17

Charts you work on directly, as in a spreadsheet.

- **Values under the pointer**, at once: point at any chart (on a sheet, in a view or on a dashboard) to see the month or label and every series' value there, each in its colour, with a guide line and the points marked.
- **Click a part to select it**: the title, the legend, an axis, a series (a handle on each point), the plot area or the whole chart. **Double-click a part** to format just that part; the Format pane opens at its settings and follows the part you click.
- **Right-click a chart** for its own menu (not the cells' menu): Format the part, Change Chart Type, Select Data, Save as Template, Apply Template, Reset to Match Style, Copy as Picture, Save as Picture (PNG or SVG), Duplicate, Bring to Front, Send to Back, Delete. On a series: its chart type, the secondary axis, data labels and a trendline; on the legend: its position; on an axis: gridlines and number format. View and dashboard charts have the same menu, with Datum Plot.
- **The title is edited where it stands**: click it, click again, type, Enter.
- **Delete removes the selected part** (a series, the title, the legend, an axis), or the chart when the chart itself is selected.
- Fixed: chart text could be selected by a drag, showing a blue box over the axis labels.
- Chart styles are now called templates.

## 0.9.19 — 2026-11-17

One chart engine for the whole app.

- **Every chart in the views and dashboards** (S-curves, progress per period, cost and earned value, manpower, risk, delay analysis, registers, portfolio, milestone trend…) is now drawn by the same vector engine as the charts on sheets: sharp on screen, in print and in PDFs, with clean axes, gridlines and labels, the status date's line and each line's last value at its end.
- **Format chart** on every chart opens the Format pane: type, stacking, legend, text size, data labels, bar gap, colours, series colours, lines, dashes, markers, smooth lines, trend lines, axis bounds, steps, number formats and gridlines. The look is kept with the plan, per chart; **Back to the standard look** undoes it; saved chart styles apply too.
- Copy and PNG give the same page-wide picture as before, now from the vector chart. Datum Plot copies are unchanged.
- In the dark theme, charts take the theme's colours; pictures and print stay light.
- The old chart library is gone: the app is smaller.

## 0.9.18 — 2026-11-17

Charts in Sheets, with full control of how they look (193 AI Link tools).

- **Insert › Chart** in Sheet Tools makes a chart of the selected cells: column, bar, line, area, scatter, pie or doughnut. It sits on the sheet beside its cells, moves and resizes like a picture, reads its cells live and follows inserted rows and renamed sheets.
- **Format Chart** (double-click a chart): chart type and stacking; title, legend, text size, data labels, bar gap, chart and plot area colours; per series its name and cells, columns, line or area in a combined chart, the secondary axis, colour, line width, dashes, markers, smooth lines, labels and a linear trend line; axis titles, minimum, maximum, step, number format, gridlines.
- **Chart styles:** save a chart's look under a name and give it to any chart in any plan in one click.
- Drawn as vectors: sharp on screen, in print and in PDFs. **Copy** puts a chart on the clipboard as a picture. **Save as Workbook** writes native workbook charts that still read their cells.
- **S-curve › To Sheet** now brings the S-curve's chart with it (period bars on the left axis, cumulative curves on the right).
- AI Link: list_charts, set_chart, delete_chart.
- The status bar keeps every item on one line.

## 0.9.17 — 2026-11-16

- **The status date in the status bar.** The bar at the bottom always shows **Status date: 13-Nov-26** in bold, or "not set (today)" when progress is measured at today's date. It turns amber when it is more than a week old ("· 11 days old"); a click opens Project Information to change it.
- **Columns measured at the status date say so.** Pointing at the Baseline % Complete or % Complete Variance heading shows the date they are measured at.

## 0.9.16 — 2026-11-16

- **Print: wrap long text in every column.** File › Print › Text › **Wrap long text in every column** now wraps any long cell (predecessors, resources, notes, your own text columns) onto up to three lines, not only task names, and the row grows to fit. Column headings wider than their column (such as "% Complete" in a narrow column) take two lines instead of being cut off. With columns as wide as their text, wrapped text columns are kept to a sensible width so the chart keeps its room.

## 0.9.15 — 2026-11-16

- **Fix: links in a printed or PDF Gantt chart are drawn whole.** When a successor starts close to (or before) its predecessor's finish, the link line turns back along the edge between two rows. The faint row lines were drawn on top of the links and hid that part, so arrows looked broken. Row lines now lie under the links and bars in the chart, and the table's row lines stop at the chart.

## 0.9.14 — 2026-11-14

AI Link, batch 5 of 5: print and reports (190 tools). Every command in the window now has a tool.

- **Page setup**: get_page_setup, set_page_setup (paper, orientation, margins, pages wide, font, date range, timescale, title, subtitle, legend, footer, and pictures at the top from the plan's library).
- **PDF**: save_view_pdf lays a view (or a Report Builder report) out with the page setup and saves it as a PDF in Downloads, as File › Print › Save as PDF does (Windows).
- **Report Builder**: list_reports, set_report (sections: key figures, S-curve, progress per period, by phase, cost and earned value, manpower, task tables with your columns and filter, completed, look-ahead, milestones, behind baseline, notes, text, page breaks), delete_report, show_report.
- **Progress report notes**: get_period_notes reads the notes of each week or month (set_period_notes writes them).

## 0.9.13 — 2026-11-14

AI Link, batch 4 of 5: many plans (182 tools).

- **Links between plans**: list_plan_links (which task waits for which, and whether the other plan moved; also who waits for this plan), list_link_targets, link_to_plan (type and lag, elapsed too; dates brought in at once), update_links (this plan or every open plan).
- **Projects**: list_subplans, new_subplan, add_subplan, remove_subplan (the file is kept), open_subplans, apply_setup_to_subplans.
- **What-if**: list_scenarios, new_scenario, compare_scenario, merge_scenario (by kind of change, one Undo step).
- **Across plans**: compare_plans (with a .dplan, .xml or .xer file), portfolio (every plan of the workspace folder with its figures), resource_pool (hours by plan and the periods over capacity), set_pool_plan, take_from_pool.
- **Import**: import_plan opens a plan from another scheduling program's file in a new tab, with the import notes.

## 0.9.12 — 2026-11-14

AI Link, batch 3 of 5: Sheets in full (162 tools).

- **Rows, columns and cells**: insert_rows_columns, delete_rows_columns (formulas on every sheet follow), shift_cells (insert or delete cells, moving the rest down or right), move_sheet.
- **Looks**: merge_cells, freeze_panes, set_sheet_conditional_formatting (values, text, blanks, duplicates, top and bottom, above average, dates, data bars, colour scales), set_cell_notes, hide_rows_columns, set_sheet_tab (colour, hidden), set_row_heights.
- **Data**: sort_range (by several columns; formulas, formats and notes move with their rows), remove_duplicates.
- **Pictures**: list_pictures (the plan's library and where each is placed), place_picture (at a cell, sized or fitted; or removed).

## 0.9.11 — 2026-11-14

AI Link, batch 2 of 5: project setup and details (147 tools).

- **Project and scheduling**: get_project_settings, set_project_settings (name, start, status date, project calendar, hours per day, new-task mode, currency), set_schedule_options (out-of-sequence logic, critical float, longest path, float paths, levelling options, task type, scheduling from the finish, resource calendars, lag calendar), set_reporting_periods, set_baseline_lock, set_percent_decimals, set_modules (contract, documents, procurement).
- **Looks**: rename_column (a column's own title), set_bar_colours, set_conditional_formatting.
- **Details**: set_period_notes (the narrative of a weekly or monthly report), set_task_expenses, set_task_documents, set_task_notebook, set_resource_rates (rate tables A–E over time), set_resource_availability, set_resource_leave, define_credit_rule.
- **Text**: check_spelling (UK or US English, with suggestions), find_replace (in task names or notes, one Undo step).

## 0.9.10 — 2026-11-14

AI Link, batch 1 of 5: the assistant drives the window (127 tools).

- **What the window shows**: get_view (the view, table, filter, grouping, sort, outline level and selected tasks), show_view (any view), use_table, filter_view (any filter or rules, or highlight), group_view, sort_view, outline_view (a level, or expand or collapse all), select_task (selects and scrolls to it, showing it when a filter or a collapsed summary hides it), zoom_view (in, out, entire project), gantt_options (critical, slack, late, labels, baseline bars and which baseline), task_path_view, show_panes (details and its tab, timeline). These change only what you see, never the plan.
- **Plans and files**: list_templates, new_plan (blank or from a template), open_plan, save_plan_as (an existing file only with overwrite) and close_plan (a plan with unsaved changes only with discard).
- **Tools added later reach the assistant** without installing the extension again: the extension now says it gets its tool list from Datum Plan. Install it once more after this update (AI Link › Add to Claude Desktop, drag the file into Claude Desktop › Settings › Extensions).
- docs/AI-TOOLS.md lists every command of the window with its tool, and the four batches still to come.

## 0.9.9 — 2026-11-14

The AI Link stays connected, and the assistant can change the task sheet's columns (110 tools).

- **Columns** (get_columns, set_columns): *"Add Baseline Start and Baseline Finish after Finish"* shows them in the task sheet at once, by field name or key; columns can be hidden again. Before, the assistant had no tool for this and fell back to working on the screen.
- **The link no longer drops when a second copy of Datum Plan opens.** A second copy (started by hand, or by an assistant using the screen) took over the link and removed it when it closed; the first window then said "AI Link on" while the assistant could not reach it. Now a window removes only its own link details, and puts them back within two seconds if another copy removed them.
- **The assistant is told** to work on Datum Plan only through its tools: not to control the window through the screen, not to start another copy, and to ask you to turn the AI Link off and on if it cannot reach it.
- The guide: turn off Claude Desktop's ability to use your computer if you want it to work only through the AI Link.

## 0.9.8 — 2026-11-14

- **AI Link › Add to Claude Desktop** says what really happens: Datum Plan saves Datum Plan.mcpb in Downloads and shows it; drag it onto Claude Desktop › Settings › Extensions and click Install. (Claude Desktop opens it by itself only on some computers.) The guide says the same, and not to ask the assistant to do the install.
- The two export tools are marked as tools that write (files in Downloads), not as read-only, so Claude Desktop lists them with the tools that change things: 38 read-only, 70 that change the plan or write a file.

## 0.9.7 — 2026-11-14

The AI Link's own labels in general words.

- The ribbon group is **AI** (was Claude), the status bar says **AI Link on** (was Claude linked), the dialog is **AI Link**, and the button says **Add to Claude Desktop**. The app names Claude Desktop and Claude Code only where it means those apps, as the apps the AI Link works with.
- Notes after a change say what the assistant did.

## 0.9.6 — 2026-11-13

Task Path, and 7 more tools for Claude (108 in all).

- **Task Path** (Schedule › Paths › Task Path): select a task and Datum Plan colours its path in the task sheet and the Gantt: driving predecessors (the chain that sets its dates, dark orange), other predecessors (light orange), the successors it drives (dark purple) and other successors (light purple). The legend is in the status bar; click it to turn Task Path off. A driving link is one that sets its successor's dates.
- **Claude** can follow a task's path too (task_path), set the project's details (name, code, client, manager…), add recurring tasks (a weekly meeting), list and apply rules of credit, and set or tick a task's steps (its physical % follows).

## 0.9.5 — 2026-11-13

AI Link: the last 25 tools of the plan, 101 in all.

- **Registers**: the contract (number, value, contract dates with delay damages, payment milestones), the vendor document register (documents and their submissions) and the procurement register (orders and expediting notes): read their status, add, change and remove entries.
- **Baselines**: which baselines are set, every task's start and finish variance against one (slipped most first), clear a baseline.
- **Sheets**: add, rename and delete sheets; format cells (bold, colours, size, alignment, borders), column widths and number formats; defined names.
- **Formatting and dashboards**: format rows or columns of the task sheet; read, add and delete the plan's own dashboards (number, ring, chart, table and text tiles).
- **Exports**: save a copy of the plan (workbook, CSV, Project XML, XER, PMXML, MPX, JSON, web page, iCalendar) or a register as a workbook to the Downloads folder.
- New tools appear in Claude without installing anything again: update Datum Plan and start a new chat.

## 0.9.4 — 2026-11-13

AI Link: 25 more tools for Claude (76 in all), fewer questions, and ready-made requests.

- **Risks and delays**: read and change the risk register; add, change and remove delay events, put an event's new activities into the plan, and run the delay analyses (as-planned against as-built, windows, time impact, impacted as-planned, collapsed as-built).
- **Reporting**: snapshots (read, take one at the status date), the weekly or monthly progress report, the milestone trend, earned value with earned schedule, hours, cost or people per period (by resource, task or trade).
- **Health, levelling and updating**: read and change the health score's limits and weights; preview, level and clear levelling; Update Project through a date, mark tasks on track, split a task, save an interim plan; the look-ahead's constraint log.
- **Each tool says whether it only reads or changes the plan** (and which ones delete), so Claude can tell safe reads from changes when it asks you.
- **Ready-made requests** for Claude (MCP prompts): Plan a project (from a goal, start date and team), Status report, Schedule review.
- **Add to Claude** now opens Downloads with the extension selected (a user name with a space opened Documents instead).
- **Writing Claude's settings file** finds Claude Desktop's own folder when it is installed as a packaged Windows app (it wrote to a file that Claude Desktop never read).
- The AI Link dialog shows the command for other AI apps that can use local tools (made and tested for Claude).

## 0.9.3 — 2026-11-13

AI Link: add Datum Plan to Claude with one click.

- **Home › AI Link › Add to Claude** makes a Claude extension (Datum Plan.mcpb, in Downloads) and opens it: Claude Desktop asks to install Datum Plan and you click Install. No settings file to edit. If Claude Desktop does not open it, the file is shown in its folder to drag onto Claude Desktop › Settings › Extensions.
- The extension keeps working after Datum Plan updates: it asks the open Datum Plan for the current tools.
- Writing Claude Desktop's settings file is still there, under the dialog's other ways, and now says to close Claude Desktop first (a running Claude Desktop can write over it).

## 0.9.2 — 2026-11-13

AI Link: 26 more tools for Claude (51 in all).

- **Resources and assignments**: list, add, change and delete resources (kind, max units, rate, calendar…); assign a resource to tasks with its units, remove it, and see a task's or a resource's assignments.
- **Calendars and exceptions**: list calendars and read one in full; add a calendar (a copy, or a standard week) with its working hours per weekday; add or remove holidays, shutdowns and extra working days; rename; delete one nothing uses.
- **Activity codes and custom fields**: define codes and their values (rename keeps the tasks' values), code tasks; name custom fields, give them a formula or a value list, remove them.
- **Constraints, deadlines and notes** on many tasks at once; a dated constraint needs its date.
- **Filters**: the built-in and saved filters, and any filter by rules on any field (codes and custom fields too).
- **Outline**: indent, outdent and move tasks with their subtasks.
- Every change is still one Undo step, shown at once with a note saying what Claude did.
- Fix: a filter, group or formula on an activity code with capitals in its name (code:Area) found no values.

## 0.9.0 — 2026-11-13

AI Link: Claude works on the plan you have open.

- **Home › AI Link** lets Claude, in the Claude Desktop app with your own Claude account (no API key), read and change the plan open in Datum Plan while you watch: "Which tasks are late?", "Add a 3-day pump test after task 24 and link handover to it", "Set Site survey to 100%, finished on 26 November".
- **25 tools**: the plan's facts, tasks (filtered, any fields), one task in full, the schedule checks and health score, the S-curve, schedule risk, the look-ahead and the sheets; add, change, link, unlink, delete and update tasks, set the status date and a baseline, type in sheets, undo and redo, list and switch the open plans, and save when asked.
- **Every change shows at once** with a note, and is one Undo step. Claude keeps to the plan's rules (a locked baseline stays locked) and never saves unless asked.
- **Safe by design**: off until you turn it on; only Claude on this computer can reach it (127.0.0.1), with a key that changes each time; it stops when Datum Plan closes.
- **Set up Claude** (once) adds Datum Plan to Claude Desktop's settings, with a backup of the old file; the dialog also shows the text to add by hand and the command for Claude Code. Claude starts Datum Plan's own program as the link (`--mcp`), so nothing else is installed.

## 0.8.16 — 2026-11-13

- **Spelling** (Home › Proofing, F7) checks the spelling of task names, notes, text custom fields and the text in every sheet, in English (UK or US). Each unknown word shows in its text with suggestions, and the task is selected: Change, Change All (Undo takes them back), Ignore, Ignore All, and Add to Dictionary (your own words, kept on this computer). Acronyms (HAZOP), codes with digits (PX-200B) and web or e-mail addresses are left alone. The dictionaries come from the SCOWL word lists (licences in `crates/core/dict`).

## 0.8.15 — 2026-11-13

- **The project summary row shows Baseline % Complete and % Complete Variance** for the whole plan (the same duration-weighted figures as the dashboard). Its % Complete is now weighted the same way.
- **Percentages with decimals.** Gantt Chart Tools › Format › Percent: Increase or Decrease Decimal shows every percentage in the task sheet with 0, 1 or 2 decimals (saved with the plan), so 0.01 % of progress shows instead of 0%. Summary rows keep their exact weighted figure instead of a whole number; the status bar follows the same setting.

## 0.8.14 — 2026-11-13

Baseline dates that can be changed on purpose.

- **Unlock Baseline / Lock Baseline** (Progress › Baselines). A baseline is locked: Baseline Start and Baseline Finish (of any of the 11 baselines) cannot be typed in. Unlock it to type new dates in those columns; the baseline duration follows the task's calendar, the time of day stays, and Undo takes a change back. Lock it again when done; a plan always opens with its baseline locked. Locking is not an edit of the plan: no Undo step and nothing to save.
- The guide explains how to change a baseline (set it again, clear it, or unlock and type) and how to show where each task should be by the status date (Baseline % Complete and % Complete Variance columns).

## 0.8.13 — 2026-11-12

S-curves in a spreadsheet, to edit there.

- **Workbook** (top right of an S-curve) saves a workbook with a Weekly and a Monthly sheet: the figures and a real chart of the spreadsheet program, in your Format colours and title, with the bars per period on the left axis and the cumulative planned, actual and forecast curves on the right. Edit the chart there like any other. The period columns are formulas over the cumulative ones, so a corrected value moves the bars and the curves.
- **To Sheet** puts the same figures on a sheet of the plan (S-Curve Weekly or S-Curve Monthly), to check them, use them in formulas or chart them on a dashboard. Press it again after an update to refresh them.
- Phase S-curves (Progress page) export their own phase.

## 0.8.12 — 2026-11-11

S-curves drawn as in a progress report, and a Format dialog to change them.

- **Bars and curves.** Each S-curve now shows the progress planned and achieved in each week or month as light bars (left axis) and the cumulative planned and actual curves (right axis, 0 to 100 %), on a true time axis.
- **A report title.** The title is centred, with the data date and the planned and actual % on that date under it; the legend sits below the chart.
- **The forecast shows only when it says something:** from the status date, once it leaves the plan's curve. Before, it was drawn on top of the planned curve and made it look broken.
- **Format** (top right of an S-curve) changes every S-curve in the plan: bars and curves or curves only, your own title, the data-date line, which bars, the forecast, legend above or below, smooth curves, the status line, slanted dates and the colours. Saved with the plan; Copy, PNG and print use it.
- **Datum Plot** gets the bars and the curves on the same dates.
- Progress per period uses the S-curve's bar colours.

## 0.8.11 — 2026-11-11

Plans reopen the way you left them.

- **Each saved plan remembers its view:** the table, filter, group and sort, collapsed summaries and outline level, Gantt zoom, the baseline shown in the Tracking Gantt, the sheet open with its zoom and view (Normal, Page Layout, Page Breaks), and the dashboard shown. Close Datum Plan, open the plan again, and it looks as it did.
- **Each open plan keeps its own view.** Switching plan tabs no longer carries one plan's filter or collapsed summaries over to another.
- **The window layout is kept** for every plan: the width of the task sheet beside the Gantt, the details pane tab, and the network diagram's box size, summaries and WBS layout.
- These are kept on your computer, not in the plan file: changing them never marks a plan as changed or adds an Undo step.

## 0.8.10 — 2026-11-11

- **Project Summary Task stays ticked.** The Gantt's Show/Hide ticks (Project Summary Task, Summary Tasks, Subplans) and its bar ticks (Critical Tasks, Slack, Late Tasks, Baseline, Bar Labels) are now kept as you leave them, so they are the same the next time you open Datum Plan. Before, they went back to their defaults at every start.

## 0.8.9 — 2026-11-10

Sheets: a check of the everyday spreadsheet work, and what it found.

- **Sum, Average and Count of the selection** show by the sheet tabs when you select two or more cells, as in a spreadsheet. Hidden and filtered rows are left out.
- **Copy to Word or an e-mail as a table.** Copied cells now also carry a formatted table (fonts, fills, borders, widths, merged cells, numbers to the right), so they paste into a document as a table. A spreadsheet program still gets the cells.
- **Percent Style** shows 0.28 as 28%, as in a spreadsheet. Before, it added a % sign to the number as it was, so 0.28 showed 0%.
- **Merge & Center** keeps only the upper-left value and clears the others, with a note; Undo brings them back. Before, the other values stayed hidden under the merge and could still be read by formulas.
- **A live test of Sheets** runs the built window against the real engine: typing, formulas and plan data, undo, keys, fill, copy and paste with other programs, rows and columns, merges, number formats and dates, sort, filter, freeze, hide, status colours, Format Painter, tabs, and the speed of a 2,000-row sheet (63 checks).

## 0.8.8 — 2026-11-10

Sheets: dragging tabs, and editing merged cells.

- **Drag a sheet tab** to move the sheet, as in a spreadsheet. Dragging did not work in the installed app: the window took every drag for dropping files. It now leaves drags to the page, which also brings back dragging columns in the task sheet and tiles on a dashboard.
- **Editing a merged cell** shows its text once: the editor covers the whole merged range, centred, and the cell's own text hides while you type. Before, the editor sat over the first cell only and the text showed twice.

## 0.8.7 — 2026-11-10

Risk register fixes.

- **The probability × impact matrix follows the register:** a risk shows in its cell (by its ID) as soon as it is scored, and moves when its probability or impact changes. Before, the matrix only counted the risks there were when the page opened. Closed risks are left out.
- **Link tasks… in the register:** each risk's Tasks button lists every task of the plan (searchable by ID or name, collapsed or not) to tick the ones it would delay. Before, risks could only be linked from a task's details pane (Risks tab), which was easy to miss.
- The register uses the page's full width, scrolls sideways when the window is narrow, and the Type and Range boxes have room.

## 0.8.6 — 2026-11-10

S-curves measured on the status date, and charts that copy sharp into documents.

- **S-curves at the status date.** A monthly (or weekly) S-curve now has a point at the status date itself. Before, the status marker sat on the period's end, where the planned line showed the plan at the end of the month while the actual line showed progress at the status date, so the lines looked apart when they were not. Now planned, actual and forecast are read on the same day, and they match the dashboard's progress and variance figures. Per-period bars leave the extra point out, and the S-Curves data table marks it.
- The project's planned progress no longer rounds each task to a whole percent before adding them up, so it agrees with the S-curve to the decimal.
- **Copy and PNG of a chart** now draw it for a document: page-wide proportions, larger text, light colours whatever the theme, the chart's title on top, at three times the sharpness. The picture carries its print size, so a word processor places it 16 cm wide, sharp and readable. Copy Picture of the Gantt pastes at its screen size.
- The status label stays inside the plot when the status date is near the start or the end.

## 0.8.5 — 2026-11-09

Deeper schedule risk: tasks that move together, joint confidence of finish and cost, risks with their own chance and range.

- **Move together:** tasks whose durations rise and fall together (the same crew, the same weather) can be correlated: all tasks, or the tasks that share a value of an activity code, with a strength from 0 to 0.99. Correlated tasks widen the range of the finish, as they do on site; the notes say how many tasks and groups were correlated.
- **Draw:** triangular (the planned duration most likely, as before) or uniform (any value in the range as likely).
- **Joint confidence:** the chance of finishing by a target date and within a target cost in the same run (the plan's finish and cost unless you set others), with the chance of each alone, and a scatter of every run's finish against its cost.
- **Risk register:** a risk can have its own chance in percent (instead of the 1–5 score) and a range for its delay (least and most days); Schedule Risk draws the delay from that range, most likely the Delay.
- The same plan and settings still give the same answer, and plans without the new settings give the same results as before.

## 0.8.4 — 2026-11-09

What-if scenarios.

- **Project › Scenarios** lists the plan's scenarios: copies of it saved beside it ("Plan - Name.dplan"), each with its finish against the plan's, in working days, and its health score.
- **New scenario…** copies the plan under a name and opens it in its own tab, to try another way of working (two shifts, another sequence, a later start) without touching the plan. A scenario knows which plan it came from.
- **Compare** shows every change the scenario makes against the plan (the change log of Compare Projects), with the plan's bars as ghost bars and an export.
- **Merge…** takes the kinds of change you tick from the scenario into the plan, by task: tasks added and deleted, names, durations, links, constraints and deadlines, task calendars, resource assignments, progress. Everything else in the plan stays as it is, and Undo takes the merge back.

## 0.8.3 — 2026-11-09

Delay analysis, part two: delay events, time impact, impacted as-planned and collapsed as-built.

- **Delay events** (a tab of Delay Analysis): each event has a name, the date it arose, a description of the facts and the records behind them, and what it added to the plan: extra working days on tasks, a task that could not start before a date, or new activities between tasks (a fragnet). Switch an event off to leave it out. **Add to plan** puts its new activities into the plan itself.
- **Time impact:** the events added to a copy of today's plan at its status date, one after another in the order they arose; each event's effect on the finish and the total.
- **Impacted as-planned:** the plan as agreed is rebuilt (baseline durations, no progress, today's logic, tasks added after the baseline left out), with how close it comes to the baseline finish; then the events are added one after another.
- **Collapsed as-built:** the plan as built is rebuilt (actual durations, the gaps that happened kept on the driving links), with how close it comes to today's finish; then the events are taken out, latest first, and each one's effect is the finish it saves.
- Each method says which plan it ran on and what it assumes. Effects are measured with the events before already in place, so overlapping effects are not counted twice. Nothing in the plan changes.
- **Export…** adds a sheet for each method that ran.

## 0.8.2 — 2026-11-09

Delay analysis, part one: as-planned against as-built, and windows.

- **Delay Analysis** (Report › Health, or the sidebar) measures delay on the data the plan holds. The top shows what the plan has (tasks with a baseline, tasks started, snapshots) and each method with what it needs and whether it can run. It measures what moved; it does not say who is responsible.
- **As-planned against as-built:** each task's baseline start, finish and duration against its actual (A) or forecast dates, with the variances in working days; the planned and current finish and the delay between them; a chart of the critical tasks finishing late. Show the late tasks, the critical ones, or all; click one to find it in the Gantt.
- **Windows:** between each pair of snapshots (and from the last one to today's plan), how far the project finish moved and in total, % complete before and after, the tasks that slipped most (those critical at the window's start first) and the snapshot's notes.
- Snapshots now also keep which tasks were critical and their float, for the windows. Older snapshots work too, without that.
- **Export…** saves the analysis as a workbook (.xlsx) or OpenDocument spreadsheet: a summary, the tasks and the windows.
- Time impact, impacted as-planned and collapsed as-built come in 0.8.3.

## 0.8.1 — 2026-11-09

Schedule quality: a health score, a log of logic changes, ghost bars and a milestone trend.

- **Health score.** Check Schedule gives the plan a score from 0 to 100 (Good, Fair or Poor): the weighted share of the checks passed. A failed check keeps part of its weight by how near its limit it is, and a check with nothing to look at (missed tasks without a baseline) is left out. **Weights…** sets how much each check counts (0 leaves it out). The limits and weights are now kept with the plan.
- **The score's trend.** Every snapshot keeps the score of its day; Check Schedule draws the score at each snapshot and now.
- **Compare Projects** now lists every change against another version: tasks added and deleted, names, durations, links added, deleted or changed (type and lag), constraints, calendars, deadlines, actual dates, % complete, and start and finish moves, with the project finish before and after. Filter by kind of change, and **Export…** the log as a workbook (.xlsx) or OpenDocument spreadsheet.
- **Ghost bars.** From Compare Projects, **Show ghost bars** draws the other version's bars faintly behind the Gantt's, so what moved stands out.
- **Milestone Trend** (Report › Health) draws each milestone's forecast finish at every snapshot and now, with how far it moved and its baseline. A flat line keeps its date; a rising line is slipping.

## 0.8.0 — 2026-11-09

XER files you can send.

- **File › Export › XER** now asks which version to write for (8.4 to 22.12) and remembers it. A planning program opens files of its own version and older, so choose the receiving program's version, or an older one.
- The file carries much more of the plan: activity codes with their values and colours, custom fields (text, numbers, dates, costs, durations in days), steps with their weights and what is done, notes and notebook topics, the currency, total and free float, late dates, the longest path, float paths, and work on each activity.
- The tables are written in the order planning programs read them, with the fields they expect. WBS codes are written relative to their parent, so the full code reads as in Datum Plan.
- Activity IDs must be unique in the file: a repeated ID gets "-2" (and so on), and the report says how many. Texts longer than the format allows are cut, and the report says so.
- After the export, a **report** lists what went in (activities, WBS nodes, relationships, calendars, resources, assignments, codes, custom fields, steps and notes) and anything the format could not hold, such as baselines (kept as separate projects by the receiving program) and elapsed lags.
- Activity codes are written as project codes, so they never change the receiving program's own lists.
- **Import** of XER files now brings in activity codes, custom fields, notes and steps too, and takes the project's name from its top WBS node (its ID becomes the plan's code).

## 0.7.5 — 2026-11-09

The details pane is back.

- The details pane (below the task sheet) starts shown again on every screen. In 0.7.2 it started closed on shorter windows, which with Windows display scaling meant most laptops. It still takes at most about a third of the window.
- The details pane and the timeline open as you last left them: hide one (View › Split View) and it stays hidden at the next start.

## 0.7.4 — 2026-11-09

Copy Picture, and OpenDocument spreadsheets.

- **Report › Copy Picture** copies the task sheet and the Gantt chart as shown (the rows and dates in view) as a picture. Paste it into a document, slides or a workbook. Scroll and zoom first to choose what it shows; File › Print still makes whole pages.
- **Every chart has Copy** beside PNG: S-curves, dashboards, reports, manpower, the resource pool's hours by plan.
- The picture goes on the clipboard twice, as a bitmap every program pastes and as PNG for the programs that prefer it (Windows).
- **OpenDocument spreadsheets (.ods):** File › Export › **OpenDocument spreadsheet** writes the task table with real dates, durations in days and numbers. The Document and Procurement Registers' **Export…** writes .xlsx or .ods: choose the type in the Save window. Formulas and formatting stay with the workbook (.xlsx).

## 0.7.3 — 2026-11-09

File types by name, and colours for colour-blind readers.

- **File types are named by what they are**, not by another company's product: **Workbook (.xlsx)** in File › Export, **Export to Workbook** in the registers, **Save as Workbook** and Insert › **Workbook…** in Sheet Tools, in the help, the guide and this changelog. A test keeps product names out of the window and the documents.
- **Colour-blind safe colours** (File › Options): charts use a set of colours told apart with every common kind of colour-blindness, and statuses (On track, At risk, Late, Under review…) turn blue, yellow and vermillion instead of green and red. Every status keeps its word, so colour is never the only sign.
- **Resource Pool:** each period over capacity carries a dot as well as its colour.

## 0.7.2 — 2026-11-09

Fixes found by testing Datum Plot, the family's graphing app, that apply here too.

- **Pressing Enter in a dialog keeps what you just typed.** Before, a value typed into a box and confirmed with Enter (instead of clicking OK) could be lost, because OK ran before the box had passed its value on.
- **Dialogs move:** drag a dialog by its title bar to see what it covers.
- **Small screens** (a laptop at 125 %, about 1090 × 590):
  - Ribbon groups that do not fit fold, from the right, into one button with the group's name, such as **EDITING ▾**. Click it and the group's commands open below it, with their names. No more rows of icons without names.
  - On a short window the details pane and the timeline start closed, so the task rows have room (turn them on in View › Split View); the details pane never takes more than about a third of the window.
  - The File page's commands are compact, so more of them fit without scrolling.

## 0.7.1 — 2026-11-07

Hardening: very large plans, measured at 100,000 tasks.

- **Undo stays within memory on very large plans.** Each undo step keeps a copy of the plan (about 33 MB at 100,000 tasks). Small plans still keep 200 steps; very large plans keep fewer (20 at 50,000 tasks, 10 at 100,000), so undo holds about 330 MB at most instead of several gigabytes.
- **Less work per edit:** the plan sent to the window after each edit no longer copies all its tasks to JSON first only to drop them (a tenth of a second per edit at 100,000 tasks), and the task rows sent to the grid are about a quarter smaller (no false flags, dates rounded to under a second).
- **Smoother Gantt scrolling:** the row of each task is worked out once per change of the rows, not on every scroll frame.
- **Measured** (in the repository: `npm run bench` and `npm run perf:ui`): at 100,000 tasks the engine schedules in about 0.12 s, an edit takes about 0.2 s, saving 0.1 s and opening 0.4 s; the window paints the first rows in under 0.1 s and scrolls at full frame rate.

## 0.7.0 — 2026-11-07

The portfolio and a shared resource pool.

- **Portfolio** (sidebar) now has three tabs, with totals for the whole workspace at the top: plans and tasks, plans finishing after their baseline, late tasks, average complete, and (for plans that use the modules) contract dates late or at risk and orders late for their plans.
- **Plans:** every plan of the workspace folder, grouped by subfolder (EPS), with its finish against the baseline and, where a plan uses them, its contract, document and procurement figures. Plans open in a tab show their unsaved changes.
- **Timeline:** every plan as one bar from start to finish with its progress and baseline finish, red when it finishes after the baseline, and today's line.
- **Resource Pool:** every resource's work across all the plans (matched by name) against its capacity, as a heat strip by week or month, over-allocated resources first. Click a resource for its hours by plan against the capacity line.
- **The pool plan:** choose a plan of the workspace whose resources are the pool. Its units, availability and calendars set the capacity, and **Take resources from the pool** gives the plan in the tab the pool's rates, units, availability and calendars for resources with the same names (**…and add the others** brings the rest of the pool too). Without a pool plan, a resource's capacity is the most any plan gives it.

## 0.6.2 — 2026-11-07

The Procurement Register: a module for sub-orders from enquiry to delivery.

- **Project › Modules › Procurement Register** adds it to a plan (sidebar › Procurement).
- **Orders:** item number, order or equipment, sub-vendor, country of origin, PO number and value, long-lead flag, remarks.
- **Five milestones**, planned against actual: RFQ issued, PO placed, manufacturing start, inspection release (IRN) and delivered. Planned dates can be typed, or come from **the task for the order's manufacture and delivery** (its start and finish), with the inspection release a set number of days before delivery.
- **The vendor's promised delivery** against **the date the plan needs the item** (the start of the task that needs it, or a date typed). The float shows red when the order is late for the plan and amber under the days set in Settings.
- **Status, next milestone and days late** for every order; **Done on** marks the next milestone in the register itself, and the manufacturing % is typed in the row.
- **Weighted progress:** milestone weights from a preset (balanced, more credit at the order, more credit at delivery) or your own; manufacturing counted pro rata to its %; orders weighed by PO value, equally or by a typed weight. Weekly and monthly S-curves, and orders by sub-vendor and country.
- **Expediting log:** dated notes per order.
- **Linking to the Document Register is your choice** (Settings): linked, each order lists the vendor documents it waits for, shows how many are accepted and is flagged when its drawings hold up manufacturing; unlinked, orders stand on their own.
- **Import** a procurement status register from a workbook (.xlsx) or CSV (the heading row and the planned and actual columns are found by themselves; check and change any of them). **Export to Workbook** writes the register and the expediting log.
- On a master, a table adds up the registers of its open subplans; **Apply Setup to Subplans › Modules** gives the subplans the register's settings.

## 0.6.1 — 2026-11-07

The Document Register: a module for vendor documents and their review cycle.

- **Project › Modules › Document Register** adds the register to a plan (sidebar › Documents).
- **Documents:** number, title, vendor, package, discipline, type, class (1, 2 or 3), key document, MRB, VDB, IOM, PIM, native, engineering and QA review, weight, counted in progress, recurring, the task that needs it, remarks.
- **Planned dates** from the **P date** (purchase order or kick-off; the plan's start when empty): the first issue at P + n weeks or days (or on its own date), then the client's review and our turnaround in **working days**.
- **Calendars:** the client's review and our turnaround each count on **the plan's calendar or a calendar of their own**, for a client's working week or an engineering office in another country. **New calendar…** creates one from the plan's calendar and opens its working time.
- **The cycle:** classes 1 and 2 go first issue → approval issue → construction issue → final issue; class 3 goes construction issue → final issue. The issue purposes (ICR, IFA, IFC1, IFC2 by default), the return codes (which accept, which ask again) and the progress weights of the six steps per class are all settings.
- **Transmittal log:** one row per submission with revision, purpose, transmittal, date sent, review due date, return transmittal, date returned, code and comments reference. **+ Sub** logs a document's next submission: next revision, the purpose its cycle needs.
- **Worked out for every document:** submissions and resubmission cycles, latest revision and purpose, review due, status (Not submitted, Not submitted – overdue, Under review, Review overdue, Resubmit, Accepted – next issue, Final issued), first-issue delay, **days the client kept it past the review period**, earned and planned progress, the forecast of every step, and whether it is late for the task that needs it.
- **Progress:** weighted planned and actual S-curves by week (ending on the plan's week-end day) or by month, first issues per period, and progress by vendor, discipline, type and class. Recurring submissions are never counted.
- **Import** a document register or a transmittal log from a workbook (.xlsx) or CSV: choose the sheet, the heading row (found by itself) and what each column holds (guessed from the headings). Running it again updates documents with the same number. **Export to Workbook** writes the register and the transmittal log.
- On a master, a table adds up the registers of its open subplans. **Apply Setup to Subplans › Modules** gives the subplans the register's settings and the calendars they count on.

## 0.6.0 — 2026-11-07

Modules: registers a plan takes on only when it needs them. The first is Contract Dates & Payments.

- **Project › Modules** ticks the modules a plan uses. A plan without modules looks and saves exactly as before. Switching one off hides it and asks whether to keep its data (kept by default) or delete it.
- **Contract Dates & Payments** (sidebar › Contract, or Project › Contract):
  - **Contract dates**, each met by a task: the task's forecast (or actual) finish against the contract date, days late or early, the baseline, and a status (On track, At risk, Late, Met, Met late). "At risk" is less float than the days set at the top (14 by default).
  - **Trend:** the forecast at every period close, so a slipping date shows as a rising line.
  - **Delay damages:** a % of the value (the unit's price, or the contract value) per week or part week late, after grace days, up to a cap. The page adds up the damages at today's forecast and their cap.
  - **Payment milestones:** a share of the contract value or an amount, due some days after a task finishes, with invoiced and paid dates. A chart shows planned, forecast and received cash.
  - **On a master,** a table adds up the contract dates, damages and payments of its open subplans.
- **Apply Setup to Subplans** can give the subplans the master's modules (each keeps its own registers).

## 0.5.29 — 2026-11-05

Bigger, clearer text on printed Gantt charts.

- **Print › Page Setup › Text** (Gantt, Tracking Gantt, Timeline): the text size in **points on paper**, and the size it really prints at.
- **Fit to pages wide keeps the text size:** long task names wrap onto up to three lines and the chart can narrow to a quarter of the page before the page is shrunk. When it still has to shrink, Print says so and what to change.
- **Columns as wide as their text** (on by default), so the table takes only the room it needs and the chart gets the rest. Turn it off to print columns as wide as on screen.
- **Rows grow with their text**; the timescale, milestone dates and resource labels on the bars grow with it.
- **Sizes by row type:** top summaries, other summaries, tasks and milestones, each in points (empty = the text size).
- **Rows you choose:** select rows in the task sheet, then give them a size in Print › Text. **Clear chosen sizes** takes them back. Rows formatted with Home › Font keep their size relative to the text size.
- Text size and row height moved from Page Setup › View to Text. A master's Apply Setup to Subplans never gives its chosen rows' sizes (they name its own tasks).

## 0.5.28 — 2026-11-05

A master's setup goes to its subplans in one step.

- **Project › Apply Setup to Subplans** (also on the master's tab menu and in **Subplans**): tick what to give and the subplans to give it to, then **Apply**. The parts are project details (client, manager, company, location, logo), logos and pictures, the print header, footer and page setup, calendars and working time, currency, reporting periods, and activity codes and custom fields.
- Each subplan keeps its own **name, code and description**, its print title and subtitle, and its own logos; the master's pictures are added beside them once, and the header points at the subplan's copy.
- The subplans change in their open tabs: save them to keep it, or undo it in any one of them. A note offers **Open All** when some subplans are closed. The ticked parts are remembered.

## 0.5.27 — 2026-11-05

The last open items closed, and Ctrl+K back to Tell Me everywhere.

- **Ctrl+K** opens Tell Me in Sheets too. Add a link with Insert › Link… or right-click › Link….
- **Rules follow their cells:** validation limits, list sources and conditional formats that point at cells move with inserted, deleted and shifted cells and renamed sheets, and show #REF! when their cells go. Conditional formats can compare with a cell (`=$E$1`).
- **Validation by a custom formula** (`=AND(A2>0,A2<=B2)`), checked for each cell, with Stop or Warn and Circle Invalid Data.
- **Names for one sheet:** a defined name's scope is the plan or a single sheet. Sheet names go to and from workbooks (.xlsx) as local names, and move with their sheet to another plan.
- **Defined names in task-sheet formula columns:** `=[Cost]*(1+VAT)`, lookups into named sheet ranges and the plan's own figures, worked out per task.
- **Elapsed lags on links to other plans** (FS +7ed) in the Link to Plan dialog, scheduled in calendar time. Links to other plans now show their lags as the task sheet does (FS+5d, +4h).

## 0.5.26 — 2026-11-05

Sheets move between plans, a clearer project tab group, and the open items from 0.5.25 closed.

- **Move a sheet to another plan:** right-click a sheet tab › **Move to Plan**, or **Move or Copy…** › **To plan**. The sheet goes, with its pictures and frozen panes, to another open plan, for example from the master to one of its subplans. Its formulas on plan data then read that plan. The message counts formulas that read other sheets of the first plan.
- **Project tabs:** a project's open plans sit in one framed group with the project's name. The master comes first with a **Master** badge, and its subplans follow with **Sub** badges.
- **Sheets:**
  - **Alt+Enter** for several lines in a cell.
  - **Links:** web and e-mail addresses and `=HYPERLINK()` show as links. Ctrl+click opens them after showing the full address. **Link…** (Ctrl+K in a sheet) adds or edits one.
  - **Defined names** with a **Name Manager**: use them in any sheet formula and in dashboard tiles.
  - **Data Validation:** whole numbers, decimals, dates, times and text length within limits. Each rule has an input message and a stop or warn error, and **Circle Invalid Data** marks cells that break their rules.
  - Inserting or deleting cells, and Remove Duplicates, now also move conditional formatting, filters and validation.
  - All of these go into an exported workbook and come back from one.
- **Scheduling:**
  - **Elapsed lags** such as `4FS+7ed`: calendar time, weekends included, as for curing. They go to and from Project XML.
  - **Usage hours split at the status date:** a started task's work done sits between its actual start and the status date, and the remaining work runs from there to the finish. This applies in Task and Resource Usage, the resource graph, period hours and the cost curve.

## 0.5.25 — 2026-11-05

Sheets that work like a full spreadsheet, a simpler ribbon, and a night of bug fixing across the app (more than 70 fixes, each with a test).

- **Ribbon:**
  - **Home** also has the everyday task commands (New Task, Indent, Outdent, Information, Link, Unlink, Scroll to Task); they are on Schedule too. From Sheets, a task command opens the Gantt.
  - **Sheet Tools** is always on the ribbon, with one tab, **Format**: cells, data, views, page setup and printing. From another view it opens Sheets; Gantt Chart Tools › Format opens the Gantt.
- **Sheets:**
  - A full **right-click menu** on cells, row numbers and column letters: Cut, Copy, Paste, Paste Special, Insert… and Delete… (shift cells or whole rows and columns), Clear, Sort, Filter, Notes, Format Cells…, number format, borders, merge, wrap, rows and columns, freeze panes, AutoSum, functions, plan data and drop-down lists.
  - **Format Cells…** (Ctrl+1): number, alignment, font, border and fill.
  - **Notes** on cells (Shift+F2): a red corner; they show when you point at the cell.
  - **Filter** (Ctrl+Shift+L): values, conditions, top N, above or below average; sort from the heading.
  - **Drop-down lists** in cells, from typed values or from cells.
  - **Remove Duplicates**, **Find All**, Find and Replace on every sheet, **Go To** (F5) and a Name Box you can type in.
  - Keys: Ctrl+; today, Ctrl+Shift+; the time, Ctrl+Space and Shift+Space, Ctrl++ and Ctrl+-.
  - Notes, filters and drop-down lists go into an exported workbook and come back from one.
- **Fixed, in the sheets' calculations** (14):
  - plan dates in sheets no longer carry a hidden time of day, so COUNTIFS on Tasks[Finish], ProjectFinish lookups and date differences give the right answers;
  - dates typed as 05/01/2026 follow the plan's day order, also inside formulas; two-digit years work;
  - a date plus days shows as a date, and a date minus a date shows as days;
  - amounts typed with €, £ or the plan's currency are numbers;
  - money rounds halves up;
  - very deeply nested formulas show #VALUE! instead of closing the app;
  - Save as Workbook keeps the same results and formats when the workbook is recalculated;
  - imported formulas follow renamed tabs;
  - the fill handle keeps thousands separators and continues day and month names.
- **Fixed, in dashboards and reports** (18):
  - the S-curve's actual line runs to the status date, and planned and actual are measured on the same day, so a plan on time no longer shows behind;
  - long plans' S-curves reach 100 %, and phase curves run forward;
  - earned schedule after completion, plans of milestones only, and plans with no status date give the right figures;
  - dashboard tiles: large ranges stop at the data, rings show errors and text, pies refuse negative values, tiles on a deleted sheet say so, and dashboards with more than 200 formulas fill completely;
  - the Report Builder prints the report and period on screen, without blank pages;
  - the status marker on cost and earned value charts sits in the right period.
- **Fixed, in the task sheet, Gantt and file exchange** (19):
  - Move Up/Down of a block, remaining and actual durations longer than planned, Fill Down copies instead of counting;
  - progress and scheduling-mode buttons work when a summary is selected; Insert Summary Task and Paste undo in one step;
  - percent lags in the task details; Calendar and Team Planner show collapsed tasks; renaming a calendar keeps people on it;
  - typing a start or finish on a task under way sets its actual dates; a finish typed on a milestone keeps it a milestone; daily recurring tasks skip non-working days;
  - XER: elapsed durations, row order, task calendars and % complete; Project XML: elapsed lags; CSV/spreadsheet import: progress set after the links.

## 0.5.24 — 2026-11-04

A cleaner ribbon, zoom for sheets, and fixes to Page Breaks view.

- **Home tab:** the first tab now holds what the task sheet and the Sheets share: Clipboard, Font, Alignment and Editing (Find, Fill, Clear, Sort). Each tool acts on what is in view, so nothing is repeated.
  - Building the schedule (Insert, Links, Outline, Properties, Tasks, Paths) is on the **Schedule** tab.
  - Sheet Tools › **Cells** keeps only what a sheet has: Lines, Number, Look, Rows & Columns, Insert and Formulas.
  - Sheets opens on Home.
- **Zoom for sheets:** from 10 % to 400 %. Use the status bar slider and its − and +, View › Zoom, or Ctrl with the mouse wheel. Click the percentage to go back to 100 %. Page Layout view follows the zoom.
- **Fixed:**
  - in Page Breaks view, dragging a dashed (automatic) page break onto the print area's edge, or past it, now joins the two pages into one by lowering the sheet's scale. Before, nothing happened;
  - a picture placed in its cell no longer shows a dotted blue outline; the outline shows only while the picture is selected.

## 0.5.23 — 2026-11-04

Set the printed pages of a sheet by hand, in Page Breaks view.

- **Page Breaks view:**
  - the print area has a solid blue edge, and everything outside it is grey;
  - drag the edge to change the print area;
  - drag a page break to move it; dashed lines are automatic breaks, solid lines are breaks you set;
  - drag a break out of the print area to remove it;
  - a page made bigger than the paper lowers the sheet's scale so it fits;
  - right-click a cell for Insert Page Break, Remove Page Break, Reset All Page Breaks, Set Print Area and Reset Print Area.
- **Column page breaks:** Insert Page Break starts a new page above the cell's row and left of its column. Page › Breaks also has a new page at only the row or only the column. Column breaks go into an exported workbook and come back from one.
- **Fixed:**
  - a new picture on a sheet sits inside its cell instead of over the cell's borders;
  - title rows above the print area now print at the top of every page;
  - merges, pictures or formatting far from the cells no longer stretch the print over thousands of empty rows or columns;
  - page breaks stay in the right place when rows or columns are hidden;
  - a very large .xlsb workbook is refused with a message, as .xlsx files already were.

## 0.5.22 — 2026-11-03

The open Sheets items closed, and a hardening pass.

- **Conditional formatting by date:** Highlight Cells › **A Date Occurring…**: before today (overdue), today, yesterday, tomorrow, last or next 7 days, last, this or next week or month, after today. It goes into exported workbooks as a date rule.
- **Hide and unhide rows and columns:** right-click, or Rows & Columns › Size.
  - A double line marks where something is hidden.
  - Arrow keys step over hidden rows and columns.
  - Hidden rows and columns don't print, and stay hidden in a spreadsheet program, both ways.
- **Fixed, from a hardening pass over Sheets and workbooks** (28 new tests):
  - **Bringing in a workbook:**
    - a workbook with cells far apart (A1 and the last cell) could stop the app; it is now refused with a message;
    - text starting with "=" or that looks like a number, date or percentage stays text;
    - formulas from .ods files work;
    - pictures saved by spreadsheet programs come in at their real size.
  - **Sheet names and Save as Workbook:**
    - Save as Workbook no longer fails on sheet names that are too long, end in an apostrophe, or are called Tasks or DatumPlan;
    - names are fitted for the workbook, and formulas that point to them follow;
    - copies of long sheet names stay within 31 characters.
  - **Conditional formatting:**
    - a rule left without a value, or Top/Bottom with 0 or a huge count, no longer breaks the workbook;
    - text rules with quotes are written correctly;
    - data bars over very large ranges no longer stop the Sheets view, and now print.
  - **Inserting or deleting rows** moves the print area, title rows and pictures as well.
  - **Fill:** filling dates follows the plan's date format (day first or month first) and keeps the cells' look.
  - **Editing:**
    - Ctrl+D on one row copies the row above;
    - Cut and Paste moves merged cells;
    - Replace treats $ in the new text literally.
  - **A round trip** keeps the plan's own page setup for sheets that have none of their own.

## 0.5.21 — 2026-11-03

Conditional formatting, Find and Replace, and more Sheets fixes.

- **Conditional formatting on sheets:** Cells › Look › **Conditional**.
  - **Highlight Cells:** greater than, less than, between, equal to, text that contains, blanks, duplicates.
  - **Top and Bottom:** top 10, bottom 10, above or below average.
  - **Data Bars** and **Colour Scales.**
  - **New Rule…** and **Manage Rules…**: edit, reorder and delete rules; the first matching rule gives a cell its look.
  - Rules print, go into exported workbooks as real conditional formats, and come back when the workbook is brought in again.
- **Find and Replace:** [[Ctrl+F]] and [[Ctrl+H]], or Data › Find: match case, match the whole cell, Replace All.
- **Fill handle:** fills up and to the left as well as down and right; series run backwards.
- **Copy and paste:** a copied range takes its merged cells along.
- **Format Painter:** also brings the number format.
- **Fixed: Sort compared every number as equal;** it now sorts by the numbers themselves.
- The guide covers conditional formatting and Find, in English and Chinese.

## 0.5.20 — 2026-11-03

Sheets and workbooks, both ways.

- **Bring a workbook (.xlsx) into Sheets:** Sheet Tools › Cells › **Workbook…** opens .xlsx, .xlsm, .xls, .xlsb and .ods files. Every sheet becomes a tab with:
  - values, formulas and number formats;
  - fonts, fills, borders and alignment;
  - merged cells, column widths and row heights;
  - frozen panes, tab colour, page setup and pictures.

  One Undo takes the whole import back.
- **Save the sheets as a workbook (.xlsx) to share:** Sheet Tools › Page › **Save as Workbook**. The workbook carries:
  - real numbers and dates, formulas with their results, and number formats;
  - styles, merged cells, sizes, pictures, frozen panes, tab colours and page setup.

  Formulas that read the plan keep working, from the plan's data on hidden sheets.
- **Workbook export, improved** (also File › Export › Workbook (.xlsx)):
  - number formats (currency, dates, percentages, Text) are kept;
  - typed dates are real dates;
  - formulas carry their last results, so the values show at once;
  - frozen panes, tab colours and hidden tabs are kept.
- **Country flags survive a round trip:** a spreadsheet program shows the country's name, and a hidden sheet lets Datum Plan bring the flags back.
- **The ribbon shows Gantt Chart Tools first, then Sheet Tools** (Cells, Page).
- **Sheets:**
  - Backspace on a cell clears it and starts typing there;
  - a leading + or − before a cell or function starts a formula;
  - Increase and Decrease Decimal work on Currency.
- The guide describes sheets and workbooks (.xlsx), in English and Chinese.

## 0.5.19 — 2026-11-03

Sheets that format, print and behave like a spreadsheet.

- **Sheet Tools has two tabs, Cells and Page,** laid out our own way.
  - **Cells** is grouped as Clipboard, Font, Align, Lines, Number, Look, Rows & Columns, Insert and Data.
  - **Look** has a full **cell style gallery**: good, bad and neutral, data and checks, titles and headings, accents at 20, 40, 60 % and full, and number styles.
- **Page: each sheet prints its own way.**
  - **Paper:** size, orientation and margins.
  - **What Prints:** a **print area**, **title rows** on every page, and **page breaks**.
  - **Fit:** to so many pages wide and tall, or a scale.
  - **On the Paper:** **Header & footer on or off** (the cells only, without the plan's logos and title), gridlines, row and column labels, and centre on page.
  - The same choices are at the top of File › Print. The plan's own page setup is unchanged. They also go into an exported .xlsx workbook.
- **Three ways to look at a sheet:** Normal; **Page Layout**, the pages exactly as they will print; and **Page Breaks**, each printed page outlined over the cells with its number. Switch from Sheet Tools › Page or the buttons by the sheet tabs.
- **Place in cell:** a picture on a sheet fits inside its cell, or merged cells, and follows the cell's size. A small button by the selected picture switches it on and off.
- **Fixed in Sheets, from a full review:**
  - **Paste:** it now brings formats and number formats and is one undo step. Cut clears the source only when you paste, and one cell pasted on a larger selection fills it.
  - **Fill and sort:** filling keeps styles and number formats. Sort moves formulas with their rows and keeps formats, with empty cells last.
  - **Dates:**
    - dates follow the plan's date format (05/01/2026 is 5 January when the plan writes the day first);
    - the fill handle continues dates;
    - a formula on a date shows a date;
    - the Text format keeps what was typed (001).
  - **Merged cells:** deleting the first row of a merge shrinks it instead of removing it, and Enter and Tab step past a merge.
  - **Layout changes:** a width, height, merge or page change no longer undoes an edit made a moment before.
  - **Frozen panes:** the cell editor and merged titles show in frozen rows; pictures no longer cover the column letters; the cursor stays in view under frozen panes; renaming a sheet keeps its frozen panes.
  - **Sheet size:** the sheet goes on past row 200 and column Z.
  - **Rows and text:** rows grow to fit a bigger font or wrapped text, and long text runs on over empty cells.
  - **Printing:**
    - printed sheets show country flags;
    - cells that only have borders or fills print too;
    - a sheet prints without row numbers and column letters unless you ask.
  - **Sum** in the status bar counts numbers only.
  - **Sheet names** are checked for characters a workbook cannot use.
- **New keys:**
  - [[Ctrl+Arrow]] to the edge of the data;
  - [[Ctrl+Home]], [[Home]], [[End]] and [[Ctrl+End]];
  - [[Page Up]] and [[Page Down]];
  - [[Ctrl+Enter]] puts what you typed in every selected cell;
  - [[Ctrl+D]] on one cell copies the cell above.
- The guide describes Sheet Tools › Cells and Page, in English and Chinese.

## 0.5.18 — 2026-11-03

Sheets: clearer tools, a proper colour chooser, and plan data in one click.

- **Dropdown arrows are part of their button,** as in a spreadsheet. Before, they were drawn like pane dividers: a grey bar with a resize cursor.
- **Pictures in the menus:** every border choice shows the lines it draws, line styles show their line, and the merge choices have their own icons.
- **Colour palette:** font colour, fill, border line colour and tab colour open a palette under the button, with:
  - theme colours with lighter and darker shades;
  - standard colours;
  - your recent colours;
  - **More Colors…**, a small Colors window with a colour field, a hue bar and hex and RGB boxes.

  The system colour box that opened at the top of the screen is gone.
- **Merged cells keep the sheet's white background** (they turned grey).
- **From the plan,** on the Sheets toolbar: one click puts a live block at the selected cell.
  - **Project facts:** start, finish, status date, baseline finish, % complete, planned %, SPI, CPI and the task counts.
  - **Milestones, Critical, Late, Next 4 weeks, In progress and Resources:** live lists.
  - **Task value…:** one value of one task, such as its finish or % complete.
- The guide describes them, in English and Chinese.

## 0.5.17 — 2026-11-03

Sheets with the tools of a spreadsheet.

- **Sheet Tools › Home:** a ribbon tab that opens by itself in Sheets and goes back to Task when you leave.
  - **Clipboard:** Paste (and Paste Special), Cut, Copy and Format Painter.
  - **Font:** font, size up to 48, bold, italic, underline, strikethrough, colours.
  - **Alignment:** top, middle and bottom; left, centre and right; indent; **Wrap Text**; **Merge & Center**, Merge Across, Merge Cells and Unmerge.
  - **Borders:** bottom, top, left, right, all, outside, thick outside, top and bottom, double and thick lines, no border, with a line colour and style.
  - **Number:** formats, currency, percent, comma style and decimals.
  - **Cell styles:** Good, Bad, Neutral, Calculation, Check Cell, Input, Output, Note, Title, Headings, Total and Accent.
  - **Cells:** insert and delete rows, columns and sheets; row height, column width and AutoFit.
  - **Insert:** Picture (a logo from the plan's pictures at a cell), Function, Plan Data and Freeze Panes.
  - **Editing:** AutoSum, Fill, Clear, and Sort A to Z or Z to A.
- **Row heights:** drag the line under a row number, or use Format › Row Height.
- **Sheet tabs work like a spreadsheet's:**
  - double-click to rename in place;
  - right-click for Insert, Delete, Rename, Move or Copy, Tab Color, Hide and Unhide;
  - drag a tab to move it.
- **No more browser boxes:** renaming, deleting and naming things (sheets, dashboards, reports, calendars, codes, pictures) now use Datum Plan's own dialogs.
- **Merged cells, borders, wrapped text, row heights and tab colours** are saved in the plan, print as shown, and go into exported .xlsx workbooks.
- **Selected cells keep their fill colour** under a light tint, so formatting stays visible while you work.
- **Security:** the spreadsheet reader used for imports is updated; a malformed .xls or .xlsb file could crash the app.
- The guide describes Sheet Tools, in English and Chinese.

## 0.5.16 — 2026-11-02

Logos and pictures in the plan, a fix for Save as PDF, and a full hardening pass.

- **Pictures and logos are saved in the plan.** **Project › Pictures** (or the **Logos** step of Project Setup) keeps the logos of the client, your company, the main contractor, consultants, vendors and sub-vendors, and any other picture, inside the .dplan file.
  - **Print header:** **+ Logo ▾** puts any of them on the left, in the centre or on the right.
  - **Dashboards:** a new **Picture** tile.
  - **Sheets:** **Picture ▾** places one at a cell; drag to move, drag the corner to resize, Delete to remove. It prints with the sheet and goes into an exported .xlsx workbook.
- **Fixed: Save as PDF could give a blank first page** (header and footer only) on prints of two or more pages shrunk to fit the paper. Each printed page is now kept whole, and printing waits for fonts and pictures.
- **Printing, also fixed:**
  - a long table in a report no longer leaves page 1 nearly empty;
  - charts in printed reports (Progress, Dashboard, S-Curves) are drawn;
  - printed reports are on white paper, and side-by-side tables fit the page;
  - "Legend on the last page only" never pushes the footer off the page, and on portrait paper the legend's text stays in its box;
  - the Reports view prints the open report, and the look-ahead prints the weeks you chose.
- **Fixed in the window:** Escape closes a dialog after a click on its title; the tutorial notes no longer cover a dialog's buttons.
- **Fixed in the engine** (each with a test):
  - XER export keeps finish milestones on their day and keeps deadlines;
  - XML and XER export of a master plan keep the dates held by other plans;
  - odd numbers in resource rates and limits can no longer make a file that will not open;
  - two-digit years ("5 Nov 26") read as 2026, and dates stay between 1800 and 2600;
  - recurring tasks and dates at the end of the calendar stay in order;
  - numbers are saved exactly;
  - milestones constrained to their own day no longer show −1 day float;
  - Mark on Track marks unstarted work; Actual Duration can be typed; % Complete above 100 is refused;
  - remaining duration on elapsed-day tasks gives the right %, and split pieces are drawn in order;
  - Activity ID numbering never overflows;
  - sheet formulas accept the task sheet's column names (`Tasks[Task Name]`, `Tasks[Total Slack]`).
- **Faster on big plans:** Update Project, Mark on Track, filling % Complete down, levelling and XER, XML, PMXML and MPX exchange.
- **Public text:** the changelog, docs and code comments describe Datum Plan's own design and name no other products. Product and file-format names are trademarks of their owners and are used only to describe file compatibility.
- The guide has a new section, "Pictures and logos", in English and Chinese.

## 0.5.15 — 2026-11-01

Sharper charts, and any chart in Datum Plot.

- **Charts look sharper on screen and in print.** They are drawn at twice the screen's resolution, and at three times when printing or saving a PDF, so lines and text stay crisp.
- **Easier to read:**
  - each line ends with its latest value (for example 27.6 % actual against 100 % planned);
  - the status line names its date;
  - the bottom axis has a baseline, and the gridlines are lighter.
- **Datum Plot** button on every chart: it opens a copy of the chart's values in Datum Plot, to style the graph for a report or a paper.
  - Charts over time keep their dates; other charts become a grouped table drawn as bars.
  - The copy is saved in Documents › Datum Plan › To Datum Plot.
  - It is a one-way copy: what you change in Datum Plot never changes the plan.
  - If Datum Plot is not installed, the message says where the file is.
- The guide explains the chart buttons, in English and Chinese.

## 0.5.14 — 2026-11-01

Plan tabs where you work.

- **The plan tabs moved below the ribbon,** just above the timeline and the plan, so they sit with the plans they switch between.
- **A tab even for a single plan.** **＋** beside it opens another plan in a new tab: **Blank plan** starts one at once, ready to schedule and link to the other tabs; templates, saved plans, the examples and the tutorial are there too.
- **Fixed: the ribbon's group names (View, Clipboard, Font…) were cut off** on some screens; the ribbon now grows to fit them.
- The guide describes the tabs' new place, in English and Chinese.

## 0.5.13 — 2026-11-01

A guided tutorial, and the last open items from the full check.

- **The tutorial (Help › Tutorial, or the tile on the Home page):** a small office fit-out, five weeks into the work, that uses every part of Datum Plan. A note at the bottom right of each view says how it was filled in and what to try; **Next** and **Back** go through the views in the sidebar. **×** hides the notes and **Help › Tutorial Notes** shows them again. The plan uses:
  - links with lags, a constraint, a deadline, elapsed days, an inactive task and a recurring meeting;
  - activity codes, your own columns with formulas, and conditional formatting;
  - people, a material and a cost, resource calendars with leave, and a six-day week for one task;
  - a baseline, five closed weeks of progress, and a rule of credit with quantities;
  - risks with duration ranges, a constraint log and the week's notes;
  - a sheet that reads the plan, a dashboard of your own, a saved report and a saved filter.
- **Fixed: a cost or material amount above 1,000 was cut to 1,000 when a plan was opened** (a 1,500 fee became 1,000).
- **File exchange:**
  - PMXML keeps links to and from summaries, and percent lags.
  - MPX writes link lags, and names each assignment's resource by ID and unique ID.
  - MPX writes units as 1 = 100 % and the rates in their right fields.
  - XER keeps physical % complete both ways.
  - Very large .xls and .ods sheets are refused with a message instead of exhausting memory.
- **Formulas:**
  - Resource custom fields with a classic formula (`IIf`, `[Field]`) now work out their value for each resource.
  - In a formula column, `Tasks[Cost]` and `Resources[...]` read the whole column.
  - Dates in text show in the plan's date format.
  - `Max()` and `Min()` with nothing in them show an error.
- **Sheets and dashboards:**
  - Dashboard tiles follow a sheet that is renamed, or whose rows or columns are inserted or deleted.
  - An insert that would push cells off the sheet is refused.
- **Scheduling:** a task shared by people on different calendars counts finish-to-finish links and finish constraints back on the right calendar.
- **Schedule risk:** the hit rate of a risk counts only the runs kept.
- The guide explains the tutorial, in English and Chinese.

## 0.5.12 — 2026-10-31

A dashboard that leads with the S-curve, and a full check of every engine: formulas, scheduling, links between plans, progress, file exchange and security.

- **The project dashboard:** the S-curve across the whole page, then the other charts side by side, filling each row with no empty space. A card shows only when the plan has data for it (no costs: no cost cards; no resources: no manpower). **Cards ▾** lets you choose the cards yourself; a card you turn on without data stays blank, also in print. The choice is saved with the plan.
- **Formulas:**
  - A field that reads itself, or two fields that read each other, shows an error instead of closing the app.
  - Fields that read other fields are worked out once, not again and again: a chain of 16 fields over 200 rows went from over a minute to a fraction of a second.
  - Very long or deeply nested formulas are refused instead of crashing.
  - `""` (empty text) works in formulas, as in `IIf([Text1] = "", …)`.
  - Classic formula functions give the standard results:
    - `DateDiff` in weeks and hours, and the quarter ("q") interval;
    - `Sgn(0)` is 0, and `Round` uses banker's rounding;
    - `Mod` and `\` round their operands first;
    - `InStr` counts characters, with a start position;
    - numbers in text keep their digits.
  - A finish field rolled up to a summary shows the right day.
  - A formula column that reads a classic-formula field gets the current value.
  - Sheets show numbers, not dates, for columns G to K of sheets other than Plan.
- **Scheduling:**
  - A phase with a finished task no longer shows zero float and turns critical.
  - Links to other plans use the lag calendar you chose (Schedule Options).
  - Remaining work after a split counts only the pauses still ahead.
  - A started task waits for its unfinished predecessor in another plan (retained logic), as it does for one in the same plan.
  - With several people on a task, it starts when the first of them can.
  - Links to dates before 1970 work.
- **Speed:** scheduling, the network diagram and the checks take linear time (10,000 tasks: a tenth of a second instead of one second, and 20,000 in under 0.2 s). Levelling puts 120 one-day tasks for one person on 120 days in a quarter of a second; before, it gave up after 5 s with the person still over-allocated.
- **Update Links:**
  - It names the links it cannot follow (a deleted task, a file not found) instead of saying all is up to date.
  - It tells apart plans of the same name in different folders.
- **Progress and reports:**
  - Baseline work is kept when the baseline is set, so work variance shows.
  - The planned S-curve reaches 100 % when the baseline ends after the current plan.
  - Without a status date, earned value, the cost curve and planned % are measured on the same day as the progress shown beside them.
  - A summary's % complete is rounded like the project's (67 %, not 66 %).
  - Schedule risk counts risks on milestones and on phases.
- **File exchange:**
  - XER keeps links to and from summaries, percent lags, resource rates and cost resources, and reads calendar hours in either order.
  - Project XML keeps fixed costs, elapsed durations and physical % complete.
  - A damaged XER calendar no longer stops the import.
- **Security and safety:**
  - A plan from someone else can no longer make Windows connect to a network server it names (subplans and links are looked for on your own server or next to the plan).
  - A tiny crafted .xlsx file or a deeply nested XML file can no longer crash the app on import.
  - Report names are escaped in Save as HTML, and updates are downloaded only from this app's own releases.
  - Recovery copies are written before the old ones are removed.

## 0.5.11 — 2026-10-31

Pictures and a full legend in print, subplans that print as you see them, and a checked engine.

- **Pictures in the header, as many as you like:** on the left, in the centre and on the right, side by side, on every page. Each picture has its own size; ← and → move it along the row or to the next place; × takes it out. The header grows to fit them.
- **Fixed: a picture in the centre covered the title and subtitle.** They now sit under the centre pictures. **Title size** sets how large the title prints.
- **A complete legend.** It lists only what the pages show (task, critical task, progress, milestone, critical milestone, summary, subplan, baseline, deadline, link, status date) beside the project's name, start, finish and status date. Print bars show the baseline and the deadline, as on screen.
- **Fixed: expanded subplans printed collapsed.** The **Subplans** choice now sits under What to print; "As shown on screen" prints the subplans you expanded with their tasks.
- **Engine fixes from a full check of formulas, links and progress:**
  - `DateDiff` and `DateAdd` count months and years by the calendar: 30 Nov to 1 Dec is one month, and adding a month keeps the time.
  - A finish date from a formula shows its own day, not the day before.
  - A plan of milestones only reports its % complete.
  - The cost curve's earned line adds up to the earned value, and follows physical % complete when the task uses it.
  - Earned schedule counts working time within a day.
  - A level-of-effort task ends the working day before its successor starts.
  - A start-to-start link from a summary follows the summary's start.
  - Actual dates on a day off stand as recorded.
  - A link to another plan on a summary holds back every task under it.
  - A row that mirrors a task in another plan (start-to-start and finish-to-finish to the same task) takes its length.
  - Update Links settles long hand-back chains between plans.
- The guide explains the header pictures, the legend and printing subplans, in English and Chinese.

## 0.5.10 — 2026-10-31

Printing you can rely on, with a simple header and footer.

- **Save as PDF** writes exactly the pages in the preview to a file you name, at the paper size and orientation you chose, with nothing added by Windows: no date, window title, web address or page count. **Print…** opens the print window for a printer.
- **Fixed: blank or split pages and the browser's own header and footer.** The print window read the page setup after the app had already removed it, so a landscape page came out on portrait sheets, split in two (half blank), with the browser's date, title and address. The page setup now stays in place until the print window has finished.
- **Fixed: the print settings panel was squashed into one line with a sideways scroll bar** (Header, View and every other tab). A style name of the plan tabs clashed with the panel's.
- **Header & footer, simply:** up to three pictures at the top (left, centre, right; your company logo or any picture) with one height for all, a title (the plan's name unless you type another) and a subtitle, and at the bottom only what you tick: printed date (and time), page number, status date, company name, revision and your own text. Nothing else is printed. **Advanced** keeps the code boxes for exact control; plans that used their own header or footer keep it.
- **Master plans print their subplans as on screen** (purple rows, their tasks in grey), or one row each, with all their tasks, or not at all (View › Subplans).
- Page Setup tabs fit on one line; margins read Top, Right, Bottom, Left.
- The guide explains Save as PDF and the header and footer, in English and Chinese.

## 0.5.9 — 2026-10-31

The whole project in the master's Gantt.

- **The combined view.** Under the master's own tasks, each subplan has a row (◇) with its duration, dates and the columns shown, in the order and hierarchy of Subplans, and a purple bar on the Gantt. Subplans are read from their files, open or not.
- **Expand a subplan** (▷) to see its tasks in the master, greyed and read-only.
- **Double-click a subplan's task** (or right-click › Go to this task in its plan) to open the subplan's tab with that task selected, and change it there.
- **Format › Show/Hide › Subplans** turns the combined view on and off.
- The guide explains the combined view, in English and Chinese.

## 0.5.8 — 2026-10-31

A project made of plans: a master plan and its subplans, kept together.

- **The master keeps the project's list** of subplans, in order, with a hierarchy: a subplan can sit under another (two engineering plans under Engineering). Dates still come from the links between the plans; the list arranges them.
- **Project › Subplans:** each subplan with its dates, % complete, number of tasks and whether it is open; ↑ ↓ to reorder, Indent and Outdent for the hierarchy, Show or Open, and × to take a plan out of the project (its file is kept).
- **New Subplan…** makes a plan of the project: a name and its place, saved next to the master with the same calendars and currency, and opened in its tab. **Add Existing…** takes a saved plan into the project. The master is saved straight away when it had no other changes, so the list is not lost.
- **The project's tabs sit together, in one colour:** ◆ marks the master and › its subplans, in the master's order; other plans keep plain tabs. A subplan open without its master shows **Open master** beside the tabs.
- **Opening a master offers to open its subplans.** A tab's right-click menu has Open All Subplans, New Subplan… and **Close Project** (the master and its open subplans, asking to save changes first).
- The linked-plans example is now one project: the main schedule is the master of engineering, procurement and construction.
- The browser's own right-click menu (Back, Reload…) no longer appears in the window, outside text fields.
- The guide explains projects, the master and subplans, in English and Chinese.

## 0.5.7 — 2026-10-31

Clearer links between plans, and fixes.

- **Go to the linked task.** Click the ⇠ or ⇢ mark by a task's ID (or right-click › **Linked Tasks…**): the menu lists the tasks it is linked to, and **Go to** shows the other plan's tab with that task selected, opening the plan from its file when it is not open.
- **See when a link needs updating.** When the other plan has moved, the mark turns amber (⇠!), the label on the Gantt says so, and the plan's tab shows ⟳ with how many tasks wait for new dates. **Update Links** is on the mark's menu and the tab's right-click menu.
- **File › Close and Close All**, and Close / Close All Plans on a tab's right-click menu. New and Open add a tab and leave the others open; now they are easy to close.
- **Link to a plan that is not open:** **Browse…** in Link to Plan picks a saved plan file.
- Fixed: saving one plan deleted the recovery copies of the other open plans with unsaved changes. Each unsaved plan now keeps its copy until it is saved or closed.
- Fixed: Escape did not close menus.
- The guide explains Go to, the update warnings and closing plans, in English and Chinese.

## 0.5.6 — 2026-10-31

See at a glance what is linked to what between plans.

- **Marks by the ID:** ⇠ (purple) on a task that waits for a task in another plan (click it to see or change the link), ⇢ (green) on a task that a task in another open plan waits for. Point at a mark to read the tasks.
- **On the Gantt:** what a task waits for is written before its bar in purple, with a dashed arrow into it ("Construction › A1130 Mechanical completion ⇢ ◆"); which other plan waits for it is written after the bar in green ("→ Construction › A1010 Site mobilisation").
- **Linked Plans** now shows both directions: what this plan waits for, and which tasks of this plan other open plans wait for, with **Show plan** to open that tab.
- The **External Predecessors** column reads like the Gantt: "Engineering › A1180 Final documentation issued (FS)".
- The linked-plans example shows the External Predecessors column beside Finish, and every plan's calendar closes for Christmas and New Year.
- The guide explains how to see what is linked, in English and Chinese.

## 0.5.5 — 2026-10-31

Several plans at once, in tabs, with links between them: a main schedule and its subplans, each in its own file, moving together.

- **Plan tabs.** Every plan you open or create gets a tab above the ribbon; a dot marks unsaved changes, × closes it (asking to save first), **＋** makes a new plan, opens one or opens the example. Ctrl+Tab goes to the next tab, Ctrl+W closes one. Opening a plan that is already open shows its tab. When you close the window, every plan with unsaved changes is listed and can be saved at once, and recovery covers every open plan.
- **Links between plans.** Select a task and choose **Project › Link to Plan** (or right-click › **Link to Plan…**): pick another open plan, find its task, and set the type (FS, SS, FF, SF) and lag. The task waits for it like for a normal link. The **External Predecessors** column shows the links.
- **Linked Plans** (Project tab) lists every link of the plan with the date it last knew and the date now, and marks the ones that have **Moved**. **Update All Open Plans** brings the new dates into every open plan, in the right order, until nothing moves; **Update This Plan** does one. Plans that are not open are read from their files, and links still find each other when the folder is moved. A loop between plans is refused with a message.
- **A detailed example: File › Linked plans (example).** A compressor station in four plans saved to a folder you choose and opened in tabs: a main schedule with its milestones, engineering, procurement (with long-lead equipment and costs) and construction, joined by thirteen links. Engineering and construction use resource calendars (a lead engineer's leave, a six-day site week with a holiday break). Change the manufacture time in procurement and update the links to see the main schedule move.
- The guide has a new chapter on tabs and links between plans, in English and Chinese.

## 0.5.4 — 2026-10-31

Resource calendars that drive task dates: each person's own working week and leave decide when their work gets done.

- **Working Time for each person.** **Resources › Info… › Working Time**: the person's base calendar (the project calendar, or another such as a six-day site week) and their leave or exceptions: annual leave, training, a holiday at home, or mornings or afternoons only.
- **Turn it on in Project › Schedule Options › Resource calendars.** Each assignment then runs on the person's own calendar, and a task finishes when the last person on it finishes. A task with its own calendar works only when both the task and the person work. It is off until you switch it on, so existing plans keep their dates.
- **Ignore Resource Calendar** (a task field, in the details and as a column) keeps a task on its own calendar whoever works on it: a cure time, a delivery.
- Workload, the Resource Graph and levelling count each person's own available hours, so leave shows as less capacity.
- Exchange files keep it: Project XML writes and reads a calendar per person with their leave (and Ignore Resource Calendar); XER writes resource calendars and resource-dependent activities, and reads them back.
- The guide has a new section on resource calendars, in English and Chinese.

## 0.5.3 — 2026-10-30

Your own dashboards: build the board your client or manager wants, inside the plan, always up to date.

- **Several dashboards per plan**, as tabs on the Dashboard page next to the built-in **Project** dashboard. **+ New dashboard** makes a blank one or starts from a template: **Client dashboard**, **Weekly progress** or **Vendors and countries**. Rename, duplicate or delete them from **Dashboard ▾**.
- **Tiles you lay out yourself.** **Edit layout**, then **+ Add tile**; drag tiles to reorder them, and set each one's width (a quarter to full width) and height (one to four rows).
  - **Number:** any formula, as in Sheets (`=SPI`, `=ProjectFinish`, `=COUNTIF(Tasks[Late],TRUE)`, `=Vendors!B4`), with a format, a second line and an optional rule that turns it green or red.
  - **Progress ring:** a percentage as a ring.
  - **Chart:** one of the plan's charts (S-curve, progress per period, progress by phase, cost and earned value, manpower), or a chart of a sheet range or formula: columns, stacked columns, bars, line, area, doughnut or pie.
  - **Table:** a plan list (milestones, late or critical tasks, starting next period, completed this period), or a sheet range or formula; a column of countries shows their flags.
  - **Countries:** flags with how many resources or vendors come from each country.
  - **Text:** a heading or a note.
- Dashboards are saved with the plan, follow every change and print with **Print / PDF**.
- A new name for formulas: `PlannedPercent`, where the baseline says the plan should be at the status date (0–100).
- The guide has a new section on dashboards, in English and Chinese.

## 0.5.2 — 2026-10-30

Better-looking charts that are never cut off.

- **A new look for every chart** (Dashboard, S-Curves, Manpower, Schedule Risk, reports, Report Builder): smooth lines with a soft fill under the actual progress, rounded bars, light horizontal gridlines instead of heavy black axes, round legend markers, a dark rounded tooltip and a status-date label, in a clearer set of colours.
- **No more cropped charts.** Charts follow their box when the window, the sidebar or the panes change size, and they are laid out again for printing, so a printed or PDF dashboard shows every chart whole (two per row).
- Charts in the same row are the same height, with no empty band under the shorter one.
- A chart with nothing to show says so ("No costs in this plan yet", "No hours assigned yet") instead of drawing empty axes.
- Manpower's forecast joins its weeks with straight lines (a smooth curve suggested values between the weeks).
- The guide's pictures show the new charts.

## 0.5.1 — 2026-10-30

Two fixes.

- **Scrolling the schedule no longer sticks.** The task sheet and the Gantt chart scroll together; each one used to echo the other's position back a moment late, so smooth scrolling fought itself and seemed to get stuck (worst near the end of the plan). Now a pane that was moved by the other does not echo it back.
- **Tell Me (Ctrl+K) no longer hides the window.** The search box now opens over the plan with the window dimmed behind it, instead of a blank page.

## 0.5.0 — 2026-10-30

Sheets that work like a spreadsheet and read the plan live: your own reports and vendor lists inside the plan file, with nothing copied by hand.

**Spreadsheet formulas**
- **Click cells into a formula.** Type `=`, then click a cell or drag over several to add them (A1, A1:A5), or click another sheet's tab; each reference gets a coloured box. F4 cycles the `$` anchors, and Enter closes any bracket left open.
- **Suggestions as you type:** all 490 functions, the plan's names and table columns, with Tab to insert. Inside a function, a hint shows its arguments with the current one underlined.
- **Σ AutoSum** (Alt+=; also Average, Count, Max, Min) and **fx Insert Function**, which finds a function by name or by what it does.
- **Fill and paste carry formulas:** the fill handle, Ctrl+D, Ctrl+R and copy and paste move references (`=A1*2` becomes `=A2*2`); Cut moves cells.
- **Insert and delete rows and columns** (right-click, the toolbar, Ctrl+Shift++ and Ctrl+−); formulas on every sheet follow, and references to deleted cells show `#REF!`. Renaming a sheet updates the formulas that name it.
- **Number formats:** spreadsheet format codes (`#,##0.00`, `0.0%`, `dd-mmm-yy`, custom codes), more or fewer decimals, currency and the plan's date format. Results of TODAY, DATE or a lookup of plan dates show as dates by themselves, and plan percentages get a % sign.
- Results that spill into several cells (FILTER, SORT, UNIQUE, SEQUENCE…) are shown. Column widths can be dragged or fitted with a double-click. Pointing at an error explains it.
- Fixed: typing quickly into a cell no longer loses the second key.

**The plan, live, by name**
- `Tasks[column]` has one row per task (Name, Start, Finish, % Complete, baseline dates and cost, float, Critical, Late, Milestone, Resources, earned value, custom fields…); `Resources[column]` has Name, Group, Country, Rate, Work, Cost….
- Names for the plan's numbers: `ProjectFinish`, `BaselineFinish`, `FinishVariance`, `PercentComplete`, `SPI`, `CPI`, `TotalCost`, `TasksLate`, `CriticalCount` and more.
- **Plan Data…** puts a live list at the selected cell: milestones, critical, late, unfinished or in-progress tasks, or those starting in the next four weeks, with the columns, order and number of rows you choose. One formula fills the rows and follows the plan.
- Older formulas such as `=SUM(Plan!M2:M200)` keep working. Workbook export adds the Tasks and Resources tables and the names, so the workbook works in other spreadsheet programs too.

**Country flags**
- A **Country with flag** number format shows a country's flag and name: type a code (DE, cn) or a name (Germany, UK).
- Resources have a **Country** (person, crew or vendor), shown with its flag in the Resource Sheet and readable as `Resources[Country]`.

**Also**
- Help › Guide works on computers without a Downloads folder set up (it saves in the home folder's Downloads, Documents or the temporary folder instead).
- The guide's chapter on Sheets is rewritten with two new pictures, in English and Chinese.

## 0.4.4 — 2026-10-29

The Datum Plan Guide: a step-by-step guide with pictures, in English and Simplified Chinese.

**The guide**
- **Help › Guide** (and a **Guide** tile on the File page, with a PDF icon) offers the guide in **English** or **中文**. One click downloads it from GitHub, checks it against the release's checksums, saves it in your Downloads folder and opens it. The app itself stays small.
- About 30 pages with numbered screenshots: installing and updating, the window, building a plan (tasks, durations, links, constraints, calendars), people, man-hours and costs, baseline and progress, reports and printing, risk, the look-ahead and manpower, sheets and formulas, files, the command line, a glossary of planning terms and the keyboard shortcuts.
- The Chinese guide keeps the English names of buttons and menus (the app is in English) with their Chinese meaning beside them, and has an English–Chinese glossary.
- The first time Datum Plan starts, a short hint points to the guide. Tell Me (Ctrl+K) finds it too.

## 0.4.3 — 2026-10-29

- Windows now lists the publisher as Datum.
- An update keeps a custom install folder chosen at the first install (the installer used to remember it under the old publisher name).

## 0.4.2 — 2026-10-29

Stronger and safer, with a command line for scripts and AI assistants, and every report view printable.

**Robustness and security**
- **An internal error no longer closes the app.** The action that failed is stopped with a message, the plan stays as it was, and the details go to `crash.log` in the app's data folder (nothing is sent anywhere).
- **Saving can no longer corrupt a plan.** Plans, autosave copies, exports and settings are written to a temporary file first and then replace the old file in one step, so a crash or a full disk never leaves a half-written file.
- **Damaged or hand-made plan files can no longer crash or freeze the app.** Values far out of range (a duration of a million years, huge lags or delays, a zero-length working day, impossible numbers) are clamped when the plan opens, and the calendar arithmetic has a safe horizon (years 1800 to 2600). Files over 300 MB are refused.
- **Long plans stay quick.** Working time over long spans is counted a week at a time, and daily S-curves of plans longer than ten years use weeks.
- **Updates are stricter.** An update installs only if the release has a checksum file and the download matches it exactly; it downloads into its own new folder, with a size limit, and only installer files with the expected name are accepted.
- **CSV exports cannot run formulas** when opened in a spreadsheet: text starting with `=`, `+`, `-` or `@` gets a leading apostrophe. Calendar (.ics) exports escape line breaks fully.
- A tighter security policy for the window (no frames, objects, form posts or remote scripts), and links open only to this project's pages.
- New checks on every change: every engine function run on deliberately hostile plans and edits, hostile spreadsheet formulas, a security audit of the window's libraries (`npm audit`) next to the existing licence and advisory check.

**Command line and AI assistants**
- **`datum-cli`** (on the Releases page): show a plan's facts or its schedule (also as CSV), change it with named operations, export it to any format, run the schedule risk analysis or the look-ahead, and start plans from templates.
- **Named operations:** every change to a plan is one of the operations the window sends; `datum-cli ops` lists them with an example each.
- **`datum-cli mcp`**: a Model Context Protocol server, so an AI assistant can open or start a plan, read the schedule, change it with the same operations, run the risk analysis and save it. A failed change leaves the plan as it was; nothing is saved unless asked.

**Money**
- **Costs are exact to the cent:** each task's cost and actual cost are kept in whole cents, so totals are the exact sum of what you see. Typed fixed costs are kept to the cent.

**Print and polish**
- **Schedule Risk, Look-ahead and Manpower print as themselves.** Before, printing one of them printed the Dashboard. On paper, Schedule Risk's charts take the full width.
- **The last Schedule Risk run is kept with the plan**, so it is still there after reopening (with the date it was run).

**Fixes**
- Photos in progress reports could not be added: the window's security policy blocked the picture while it was being resized. They work again.
- An empty plan's work showed as "-0 hrs".

## 0.4.1 — 2026-10-28

Progress history: the actual S-curve follows what really happened at each period close, and new tools for the weeks ahead.

**Progress over time**
- **Actual S-curves follow the stored periods.** Each time you close a period (or store a snapshot), the progress of every task is kept. The actual line now runs through those points instead of a straight line from the start to today, and so do the progress report and the dashboard.
- **Earned schedule** on the S-Curves page and the Dashboard: when the plan expected the progress made so far, SPI(t) (schedule performance in time, which stays meaningful near the end of a project), and the finish date at the current pace.
- **Manpower** (Progress › Manpower, or the sidebar): people per week or month for all trades or one trade (a resource's Group), planned against the work done so far and the forecast for the rest.

**Measuring progress**
- **Rules of Credit** (Progress › Rules of Credit): split a kind of work into weighted steps (for example cable: pulled 60 %, terminated 30 %, tested 10 %). There are built-in rules for concrete, steel, piping, cable, equipment, documents and software, and you can make your own. Applying a rule gives the selected tasks those steps; ticking them off sets the task's physical % complete.
- **Installed quantities:** new task columns Quantity, Installed Quantity and Quantity Unit. Installed ÷ planned quantity becomes the task's physical % complete.
- Physical % complete now counts in the S-curves for every task that uses it, not only when progress is weighted by physical.

**Look-ahead** (Progress › Look-ahead, or the sidebar)
- The unfinished work in the next 2, 3, 4 or 6 weeks from the status date, with a bar for each task and whether it is ready to start.
- A **constraint log**: what each task needs before it can start (material, drawings, permits, access, people, equipment), who owns it, the need-by date and whether it is cleared. A task is ready when all its constraints are cleared; overdue ones are flagged.

**Fixes**
- Drop-down lists whose choices load a moment later (the Resource Graph's person or trade, the progress report's period, the constraint log's task) now show the right choice.

## 0.4.0 — 2026-10-28

Risk and resources: see how likely your finish date is, see the workload of each trade, preview levelling, and get a report on every import.

**Schedule Risk** (Report › Schedule Risk, or the sidebar)
- Runs the plan 500 to 5,000 times. In each run every unfinished task takes a duration between its optimistic and pessimistic duration (most often the planned one), and each open risk in the register happens with its probability.
- Shows the chance of finishing by the planned date, the P50, P80 and P90 finish dates, the cost at P50 and P80, a chart of finish dates with the cumulative curve, how often each task was critical, and which tasks drive the finish.
- New task columns **Optimistic Duration** and **Pessimistic Duration**. Tasks without them use a default range (−10 % to +25 %, which you can change).
- The Risk Register has a new **Delay (days)** column: working days a risk adds to its linked tasks when it happens (an opportunity takes them off). Probabilities 1–5 count as 10 %, 30 %, 50 %, 70 % and 90 %.
- The same plan and settings always give the same answer, so you can compare before and after a change.

**Resources**
- Resource Graph › **Trades** adds up everyone in the same Group (their trade or role) against the trade's capacity. **People** shows the load as people instead of hours.
- **Level All** and **Level Selection** first show a preview: which tasks move, the new finish date, and how many overallocated days remain. Nothing changes until you click Level.

**Import report**
- Opening an XML or XER file ends with a short report: anything Datum Plan changed or left out (links to tasks that are not in the file, secondary constraints, elapsed lags), and whether every task gets the same start and finish as in the file, with the first differences listed.
- XER files keep their activity types: level of effort, WBS summary, resource dependent and milestones.

**Fixes**
- Resource Graph bars and labels stay in place when you switch between people, trades and periods.
- A horizontal bar chart now names every bar.

## 0.3.12 — 2026-10-28

Trust in the dates: the scheduling engine is now checked against worked examples, plan files that carry their own dates, and thousands of random plans. The checks found two scheduling mistakes, now fixed.

**Fixes**
- **As Late As Possible** tasks with successors now move only as far as their free float allows, so they never delay the tasks that follow them. Before, they used all their total float and could push past a successor's link.
- **Float before work already under way** is right again. A task's late dates were measured against the whole duration of a successor that had already started, rather than its remaining work, so with retained logic the predecessor could show negative float it did not have.
- Finished tasks no longer limit the float of the tasks before them, and with progress override neither does work already under way.

**Under the hood**
- 47 hand-worked scheduling cases (over 90 task dates checked to the minute): every link type with leads and lags in days, hours and percent, every constraint, deadlines, holidays, part days, task calendars, elapsed durations, splits, summaries, progress with retained logic and override, scheduling from the finish, levelling, critical tasks and man-hours.
- Plan files that carry their own dates (Project XML and XER, in `crates/core/tests/parity`) are opened, rescheduled and compared task by task. Exports from other scheduling tools can be dropped into the same folder.
- Random-plan checks now include constraints, calendars, splits and elapsed tasks: every link must hold, no task may start later than its links need, and the dates must not depend on the row order. Random sequences of edits must never break a plan, and damaged CSV and workbook (.xlsx) files must never crash the app.

## 0.3.11 — 2026-10-27

Sturdier: new automatic checks found and fixed two ways a damaged file could stop the app, and two small bugs are gone.

**Fixes**
- Dashboard: without a status date, actual progress is measured at today or at the latest progress you recorded, whichever is later, so a plan updated ahead of time no longer shows 0 %. The Dashboard says which date it used.
- Date picker: it closes as soon as you pick a date.
- Opening a damaged XER file no longer stops the app: a WBS that loops back on itself, or a cut-off calendar, is read as far as it makes sense.
- If anything inside the app ever fails, the rest of the app keeps working (before, one failure could lock every later command).

**Under the hood**
- New automatic checks on every change: a failed edit must leave the plan exactly as it was; 1,000 random plans must schedule without errors and with sensible dates; thousands of damaged XML, XER and plan files must never crash the app; 2,000 tasks must reschedule quickly (about 3 ms in the app).
- Checks on Windows and macOS as well as Linux, and a licence and security check of every library the app uses.
- SECURITY.md and CONTRIBUTING.md.

## 0.3.10 — 2026-10-25

**New**
- **Roadmap** on the File page (a Home tile and a sidebar item): everything Datum Plan will do next and when, with links to suggest a feature or report an issue.

**Fixes**
- Print: "Fit timescale to 1 page wide" no longer adds a nearly empty second page when the table is wide (e.g. with the Man-hours and Cost columns).
- Network Diagram: the cross on completed tasks is lighter, so the text stays readable.
- The Roadmap list is kept in `docs/site.json`, which the Datum family website will read too.

## 0.3.9 — 2026-10-25

A small "?" beside the tools: click it to see what the tool is for and how to use it.

**Help beside every tool**
- Every ribbon group has a small **?** next to its name. A click opens a short card: what the tool does, how to use it, and a tip where one helps.
- The views (Network Diagram, Check Schedule, Risk Register, resources, Portfolio, Update Progress, reports), the details pane, Project Setup and the main dialogs (Task Information, Change Working Time, Schedule Options, Set Baseline, Formula Column, Reporting Periods, Columns, Bar Styles, Conditional Formatting) have one too.
- Help › **What Is This Tool?** lists every card, so you can read about a tool before you look for it.

**Fixes**
- Dialogs with only a Close button (such as these help cards) now close with Escape or Enter straight away.

## 0.3.8 — 2026-10-24

**Fixes**
- Printed Gantt charts now show the links between tasks (Finish-to-Start and the other types), as on screen. Critical links are drawn in red.
- Date picker: every date can now be picked from a calendar.
  - In the task sheet, the selected date cell (Start, Finish, Deadline, Constraint Date, baseline dates…) shows a calendar button.
  - In the details pane, every date field has one.
  - Typing a date still works.

## 0.3.7 — 2026-10-24

A real Tracking Gantt, templates with a team and man-hours, a whiteboard-style Network Diagram, one grid engine and a consistent icon set.

**Tracking Gantt (now different from the Gantt chart)**
- Grey bars show the baseline under each task. Coloured bars show the current dates, solid where the work is done and light where it remains. Each bar shows its % complete.
- Opens with the Tracking table: actual start, actual finish, % complete, physical %, actual and remaining duration, actual cost and work. Going back to the Gantt chart brings the Entry table back.
- A banner explains what you see. When there is no baseline yet, it says so and offers Set Baseline.

**Templates with people, man-hours and costs**
- Every template has its team, on 8-hour days on the Standard calendar, with groups, hourly rates and available units: project managers, engineers, crews, technicians…
- Tasks are assigned to people (e.g. "Design Engineer[200%]"), so man-hours, costs, resource usage, the histogram and overallocation work from the first click.
- Purchases and contracts have fixed costs.
- New Man-hours (Work) and Cost columns in the task sheet.

**Network Diagram**
- A dotted whiteboard canvas on screen; printing stays on white paper.
- Cards: white with a coloured edge (red for critical, blue otherwise) and a soft shadow. Milestones are amber hexagons; summaries are slanted boxes.
- Summary tasks: show the phases as boxes over their first task.
- By WBS: each top-level phase in its own band, with its name.

**One grid engine for the task sheet and Sheets**
- Both views now share one engine for selection, keyboard, clipboard, fill and formatting.
- Sheets gains several ranges with Ctrl+click, whole columns from the column letters, whole rows from the row numbers, Shift to extend, and Sum, Average and Count in the formula bar.
- Clear, number formats and text formatting act on every selected range.

**Icons**
- Redrawn in one line style: the progress, scroll, track, baseline, split, manual, auto, inactive and style icons, and a new Custom Fields icon.

## 0.3.6 — 2026-10-24

Every view prints properly, a complete Network Diagram, a zoom box on the timeline, and the finishing touches from your 0.3.5 review.

**Task tab, fonts and formatting**
- Font list (Aptos, Calibri, Arial, Segoe UI, Tahoma, Verdana, Times New Roman, Cambria, Georgia, Garamond, Consolas, IBM Plex Sans), each shown in its own font. Used in the sheet, Sheets tabs and printouts.
- Fill colour has a proper paint-bucket icon.
- The Task tab now also holds the everyday commands: % complete, Mark on Track, Link, Unlink, Indent, Outdent, Find, Scroll to Task, Fill Down.
- Paste is a split button: Paste, Paste Special… (Ctrl+Alt+V), Paste Values, Paste Formatting, Transpose.

**Fill and paste (task sheet and Sheets)**
- The fill handle continues series:
  - numbers 1, 2, 3 (or any step);
  - "Phase 1" → "Phase 2";
  - dates continue their step.
- Hold Ctrl to copy instead. Durations, links and resources are copied.
- Paste Special: all, values only or formats only, and transpose.
- Sheets tabs: a fill handle (down or right), Ctrl+D, Ctrl+R and Freeze Panes.

**Timeline zoom box**
- The timeline shows the part of the plan in view as a box: drag it to scroll, drag its edges to zoom, double-click for the whole project. It follows the Gantt chart. The status date is marked.

**Network Diagram**
- Box styles with a legend:
  - critical (red), not critical (blue);
  - milestone (hexagon), summary (dashed);
  - completed (crossed), in progress (slashed), late (amber corner).
- Compact, Standard and Detailed boxes. Detailed adds total float, % complete and resources.
- Driving links in bold. Link labels for SS, FF, SF and lags, with a tooltip on every link.
- Zoom, Fit, 100%, Ctrl+wheel, drag to pan, and a mini-map for large networks.
- Highlight path: select a task to light up its whole chain of predecessors and successors.

**Printing for every view (File › Print)**
- Network Diagram: across pages, with its legend. It stays readable and continues on more pages.
- Calendar: a month per page with task bars.
- Resource Sheet, Task Usage, Resource Usage, Team Planner and Sheets tabs: as tables, split down and across with the first column repeated. Sheets print with their cell formatting.
- Dashboard, Progress, S-curves, Report Builder, reports and other pages: as shown, with your header and footer on every page and page numbers.
- All views use the same paper, margins, scaling, headers, footers and logos.

**Workbook export keeps formatting**
- Bold, italic, underline, strikethrough, font, size, colours, fill and alignment are kept for tasks and sheet cells, along with sheet column widths.

**Help and links**
- File › Home: "Check again" shows a spinner, then the time it checked. GitHub, Releases and Report an Issue buttons open the project's pages.
- Help tab: Getting Started (for people coming from other scheduling programs or spreadsheets), a Glossary (FS, SS, FF, SF, lag, float, critical and longest path, baseline, status date, SPI/CPI…), GitHub links.
- The link type in the details pane reads "FS · Finish-to-Start", with a ? button that opens the Glossary.

## 0.3.5 — 2026-10-24

A cleaner ribbon, Setup in the sidebar, full control of columns, and printing that includes every column.

**Ribbon**
- The Task tab is split into three: **Task** (clipboard, font, alignment, insert, properties), **Schedule** (links, outline, manual/auto, split, leveling, critical and longest path, find, global change), and **Progress** (% complete, Mark on Track, Update Progress, status date, reporting periods, baselines, snapshots, progress reports).
- No more sideways scrollbar. On a narrow window the ribbon tightens, then shows icons only, so every command stays in view and group names are no longer cut off.
- New icons for Setup and Notes.

**Project Setup**
- Setup is now the first icon in the left sidebar and opens as a page, not a panel over the plan. New plans open on it. Skip or Done takes you to your chosen view.

**Columns**
- Fixed: the Insert Column categories (General, Schedule, Progress…) now open their list of fields. Menus can have any number of levels. "Search all fields…" is at the top.
- Right-click a column heading:
  - Hide Column (the column stays in the table, hidden);
  - Unhide Columns ▸ (lists the hidden ones, or Unhide All);
  - Delete Column (with undo). For a custom or formula column it asks whether to remove it from the table or delete the field and all its values.
- New Columns… dialog (heading menu, View › Data, Format › Columns): all fields on the left; the table's columns on the right with Show, width, order and remove.

**Printing**
- Every column of the table prints by default (Task Name, Duration, Start, Finish, Predecessors, Resources, % Complete…), not just the first three.
- Fixed: the chart no longer overlaps the last table columns.
- A table wider than the page continues on the next page without cutting a column in half. ID and Task Name repeat on every page.
- "Fit timescale to N pages wide" now really fits: it shrinks the page when the table is wide.
- Page Setup › View:
  - choose and order the columns to print;
  - text size and row height;
  - shrink columns to fit;
  - wrap long task names;
  - print task notes on the last pages.

## 0.3.4 — 2026-10-24

Printing and PDF done properly, text formatting (bold, colours, fonts), and a clearer Options page.

**Print and PDF (File › Print, Ctrl+P, or Report › Page Setup)**
- A new Print page: settings on the left, a live preview of every page on the right.
- Print the entire project or specific dates (from and to), and all pages or only some (e.g. 1-3, 5).
- Paper A4, A3, A2, A1, Letter, Legal or Tabloid, landscape or portrait.
- Scaling: adjust to a percentage, or fit the timescale to a number of pages wide.
- Margins in millimetres.
- Header and footer with left, centre and right parts. Codes for page number, total pages, date, project, company, client, manager, status date, project start and finish. The company logo and a client logo can go on either side.
- Legend on every page, the last page or none, with your own text.
- Columns: all of them or the first few, repeated on every page or only on the first. Gridlines, ID column and timescale units are adjustable.
- Pages are drawn as vector graphics, so the Gantt chart and text stay sharp in PDFs. Choose "Save as PDF" in the print window.
- The page setup is saved with the plan.

**Text formatting (Task tab › Font and Alignment)**
- Bold, italic, underline, strikethrough, font size, font colour, fill colour, and left, centre or right alignment for selected cells. Select whole rows to format the row.
- Ctrl+B, Ctrl+I and Ctrl+U, Clear Formatting, and Format Painter (Clipboard group).
- Works the same in the task sheet and in Sheets tabs. The formatting is saved with the plan and printed.

**Options**
- Fixed the Options page, where the labels and boxes had swapped places.
- Grouped into sections, each with an explanation.
- New options: reopen the last plan at start; the view plans open in; manual or auto scheduling for new tasks; the week-end and month-close day for reports; default paper and orientation; choose the workspace folder directly.

## 0.3.3 — 2026-10-24

**Fix (critical):** in 0.3.2, after the first click the task sheet kept the same row selected. Clicking another cell only changed the column, so you could not select, edit or work on other tasks. Clicking now selects the cell you click. An automated test clicks cell after cell and edits one, so this can't come back unnoticed.

## 0.3.2 — 2026-10-24

Progress updating, a report builder and power tools, plus the fixes from your 0.3.1 screenshots.

**Fixes**
- The big Gantt Chart and Task buttons are now split buttons: click the top half to run, the arrow below for the menu.
- Icons on every right-click menu item (column headings and tasks).
- The Format tab sits under its own "Gantt Chart Tools" label, no longer squeezed together.
- The Gantt Chart Style gallery is back on the Format tab (10 styles), with Bar Styles and Gridlines.
- The File page sidebar is blue again (it had turned black).
- The Sheets view no longer fails on plans without sheets.

**New**
- Update Progress (Report › Update Progress or the sidebar): every task due in the period with planned vs actual; enter actual start and finish, % complete, remaining and a note; "Set all to planned %"; Close Period stores a snapshot.
- Report Builder: build your own report from sections (key figures, S-curve, period bars, tables with chosen columns and filters, notes, behind-schedule list). Templates: Weekly management, Monthly client, Schedule health, Cost report. Print to PDF or save as HTML.
- Relationship Diagram (View tab): the selected task with its predecessors and successors; driving links in bold; click a box to follow the chain.
- Recurring tasks (Task › Recurring Task): every n days, weeks or months, for a number of occurrences.
- Global Change (Task tab or a heading's menu): set one field to a value for every selected task or every task in the view, as one undo step.
- Conditional formatting per column: colour cells by rules (font colour, fill and bold), e.g. negative float in red.
- Portfolio shows plans in subfolders as an EPS tree.
- Workbook export keeps formulas: formula columns stay live formulas in the workbook, dates and durations are typed, sheet tabs and a Plan sheet are included.
- Automated UI tests run on every build.

## 0.3.1 — 2026-10-24

A rebuilt foundation: a real spreadsheet grid, spreadsheet formulas, period reporting and a cleaner look.

**A task sheet that works like a spreadsheet**
- The task sheet is rebuilt. Header and rows share one scroll area, so columns always line up (fixes the misaligned headings).
- Select cells as in a spreadsheet: click and drag, Shift+click, Ctrl+click for several ranges, click a column heading for the whole column or the ID column for whole rows, Ctrl+A for everything.
- Delete clears the selected cells (Delete on whole rows, or Ctrl+−, deletes tasks). Type and press Ctrl+Enter to fill every selected cell. Ctrl+D fills down, and the fill handle at the corner of a selection drags values down.
- Copy and paste blocks of cells to and from other spreadsheets. Pasting below the last task adds new tasks.
- Formula bar above the sheet shows the active cell, and Sum, Average and Count of the selected numbers.
- Double-click any column heading to rename it. Right-click a task and choose Rename Task, or press F2.
- Filter buttons on every heading: sort, tick the values to show, custom filter.
- The task name and ID columns stay in view when you scroll sideways.

**Formula columns (spreadsheet formulas, one per column)**
- New Formula Column (right-click a heading, the fx button or Format › Formula Column): name it, choose Number, Text, Date, Duration, Cost or Yes/No, and write a formula that refers to other columns by name, e.g. `=[% Complete]-[Baseline % Complete]` or `=IF([Finish]>[Baseline Finish],"Late","On time")`. It is calculated for every task.
- Powered by the GridCraft engine: about 400 spreadsheet functions (IF, IFS, SUMIFS, XLOOKUP, WORKDAY, NETWORKDAYS, TEXT, ROUND, LET…). Formula columns can use each other.
- New fields: Baseline % Complete (where the baseline says a task should be at the status date) and % Complete Variance.

**Sheets: spreadsheets inside your plan**
- Add sheet tabs for quantities, estimates or progress measurement, with spreadsheet formulas, number formats, copy and paste.
- Sheets read your tasks through the Plan sheet, e.g. `=SUMIF(Plan!I:I,100,Plan!M:M)`.

**Progress reporting by period**
- Reporting periods are yours to set per plan: the weekday a week ends on, the day a month closes, and how progress is weighted (duration, cost, hours or physical %). Set them in Project Setup or Project › Reporting Periods.
- Weekly and monthly Progress report for any period: actual and planned progress with the change since last period, progress this period vs planned, variance, forecast finish, SPI and CPI; charts; progress by phase last period vs this period; completed, started, in progress, behind baseline, look-ahead and milestones.
- Notes for each period: executive summary, progress, issues, actions, look-ahead and photos, saved inside the plan and printed with the report.

**S-curves and charts**
- Interactive charts in a clean, scientific style: hover anywhere to read every value, a status-date line, colour-blind-safe colours, and a PNG button on every chart.
- S-curves page: project progress, progress per period, cost and hours S-curves, one S-curve per phase, and the data table; weekly or monthly, weighted as you choose.
- The Dashboard now shows KPIs with the change since last period, the project S-curve, progress per period, progress by phase, cost and earned value, and a manpower histogram.
- Reports saved as HTML keep their charts as pictures.

**Look and feel**
- A calmer design on the familiar ribbon layout: IBM Plex fonts, a calmer palette and square, clean controls.
- Light, Dark and Auto themes (Auto follows Windows). Switch from the title bar or File › Options.

**Fixes**
- Right-click menu commands did nothing in 0.3.0; they work now.
- Selecting a cell sometimes highlighted the wrong column.

## 0.3.0 — 2026-10-24

The biggest release so far: a familiar ribbon layout with advanced scheduling, rebuilt from the engine up. Everything planned for 0.2.1 to 0.5.2 is in this one release, including the network diagram.

**A new window (SolidJS)**
- The ribbon: Task, Resource, Report, Project, View and the Gantt Chart Tools Format tab, with dropdown and split buttons (Gantt Chart, Filter, Group by, Sort, Tables, Outline, Timescale, Baseline, Export).
- Tell Me (Ctrl+K or Alt+Q) searches every command. Quick access toolbar with Save, Undo, Redo and Print.
- A compact task sheet (20 px rows): drag columns to reorder, resize, double-click a heading for Field Settings, right-click a heading to insert, hide, sort, group or filter, and an "Add New Column" picker over about 450 fields.
- Inline editing with choice lists, Tab/Enter navigation, type-to-edit, a blank row for new tasks, indicators for late and manual tasks, and a task mode column.
- Status bar with filter state, task count, project figures, view shortcuts and a zoom slider.

**Fields, custom fields and formulas**
- About 450 task fields: general, schedule, progress, work and cost, 11 baselines (start, finish, duration, cost, work), variances, earned value, and custom Text1–30, Number1–20, Flag1–20, Date, Cost, Duration, Start, Finish and Outline Code fields.
- Custom Fields dialog: rename (alias), lookup tables with restricted values and defaults, classic formulas (`IIf`, `Switch`, `ProjDateDiff`, `DateAdd`, 34 functions, `[Field]` references), summary rollups and graphical indicators.
- Activity codes with values and colours: show as columns, group and filter by them.
- Inspect shows every field of a task.

**Views**
- Gantt Chart and Tracking Gantt with critical path, slack, late bars, baseline 0–10, splits, deadlines, today and status lines, bar labels, and drag to move, resize, link or set progress.
- A timeline across the top.
- Network Diagram (boxes, critical links, progress crosses, milestones).
- Calendar, Task Usage, Resource Usage (days, weeks, months, quarters; work or cost; overallocation in red), Resource Sheet, Resource Graph and Team Planner.
- Tables: Entry, Schedule, Tracking, Cost, Work, Variance, Earned Value, Summary, Baseline and Activities, plus your own.
- Filters (20 built-in plus your own, with and/or conditions, related summaries and highlight mode), groups (several levels, with rolled-up dates and costs) and sorts that keep the outline. Outline levels, expand and collapse, project summary task.

**Advanced scheduling**
- Details pane with tabs: General, Status, Resources, Predecessors, Successors (with driving links and float), Codes, Steps (weighted physical %), Notebook, Expenses, WPs & Docs, Custom Fields, Risks and Notes.
- Activity types (task dependent, resource dependent, level of effort, start/finish milestone, WBS summary) and % complete types (duration, units, physical).
- Schedule options: retained logic or progress override, critical by float or longest path, lag calendar, float paths, schedule from finish, open ends.
- Elapsed durations (`3ed`), percentage lags (`2SS+50%`), task splits, priorities and leveling delay.
- Resource leveling (standard, priority or ID order, within slack) and clearing it.
- Task types: fixed duration, fixed units and fixed work, effort driven.

**Costs, progress and earned value**
- Cost rate tables A–E with dated rate changes, overtime rates, availability periods and resource calendars.
- Fixed costs and expenses with start, prorated or end accrual.
- 11 baselines, Update Project, Store Period Performance (snapshots) and trend reports.
- Earned value per task and project: PV, EV, AC, SV, CV, SPI, CPI, BAC, EAC, VAC, TCPI.
- Currencies: any ISO 4217 code, chosen per plan, with symbol and decimals.

**Reports and dashboards**
- Dashboard: complete, finish, cost, SPI, CPI, late and critical counts, cost S-curve (planned, forecast, earned, actual), progress and cost by phase, milestones and late tasks.
- Report gallery: Project Overview, Weekly/Monthly Progress, Earned Value, Cost Overview with cash flow, Work Overview, Critical Tasks, Late & Slipping, Milestones, Upcoming Tasks and Trend.
- Your logo and company name on every report. Print or save as PDF, save as HTML, save the Gantt chart as a PNG picture.
- Check Schedule: the DCMA 14-point assessment plus further checks (long lags, SF links, soft constraints, manual tasks, summary links, out of sequence, missed deadlines), with your thresholds; click a check to filter its tasks.
- Risk register with probability × impact scoring, a heat map and links to tasks.
- Compare Projects: added, removed and changed tasks against another .dplan, XML or XER file.
- Portfolio: every plan in a folder with its dates, progress, cost, SPI, CPI and late tasks.

**New projects**
- Project Setup panel on the right (skippable): project details, Activity ID numbering (A1000, step 10), calendar, currency, WBS typed as an indented list, resources, and branding.
- Change Working Time, Project Information (with statistics), Resource Information (costs, availability, notes) and Task Information dialogs.

**Files**
- New export formats: PMXML (.xml), MPX, iCalendar (.ics), HTML and JSON. Workbooks (.xlsx) and CSV export the current table's columns.
- JSON import. Plans from 0.2 open as before; a copy is kept as `name.backup.dplan` before they are upgraded.

**Updates**
- Opt in to beta versions in Options.

**Under the hood**
- The engine computes every field, filter, group and sort, so the window stays fast with large plans (20,000 tasks schedule and display in about 0.15 seconds).
- 18 engine tests, including earned value, formulas, leveling, splits, schedule from finish and the schedule checks.

**Coming in 0.3.1:** report designer, Page Setup, bar and text style editors, recurring tasks, Relationship diagram, global change, an EPS tree, and custom fields and codes in XER and project XML files.

## 0.2.0 — 2026-10-24

A big step for the scheduling engine: real calendars, constraints, resources, progress tracking, baselines, file exchange, and a lot more control in the grid and the Gantt chart.

**Scheduling engine (to the minute)**
- Durations in minutes, hours, days, weeks or months (`4h`, `2.5d`, `2w`, `1mo`). Lags take units too (`3SS+4h`).
- Calendars with working hours per day (for example 08:00–12:00 and 13:00–17:00), holidays and special working days. A plan can have several calendars, and each task can use its own.
- All constraints: As Soon/Late As Possible, Start/Finish No Earlier/Later Than, Must Start/Finish On. Deadlines, with negative float when they are missed.
- Manually scheduled tasks, inactive tasks, and links to and from summary tasks.
- A status (data) date: completed work keeps its actual dates and remaining work moves after the status date.
- Actual start and finish, remaining duration, and Mark on Track. Setting % complete fills in the actual dates.
- Milestones sit at their predecessor's finish.

**Resources and costs**
- Resource Sheet: work, material and cost resources, groups, max units, standard rate, cost per use and material labels.
- Assign resources in the Resource Names column (`Engineer[50%], Concrete[12]`) or in the details pane. New names are added to the sheet.
- Work, cost and overallocation are calculated. The Workload view shows hours per week or per day, with over-capacity in red.

**Baselines and tracking**
- Set or clear a baseline for the whole project or for selected tasks.
- Baseline bars in the Gantt chart, baseline columns, start and finish variance, and a baseline curve on the dashboard.

**Grid**
- Show any of about 30 fields: right-click a header or use "Add New Column". You can also hide, move, resize and reset columns, and the layout is saved with the plan.
- Cut, copy and paste tasks (Ctrl+X/C/V). Paste rows straight from a spreadsheet.
- Fill down (Ctrl+D), move rows up and down (Alt+Shift+↑/↓), and Find, Find Next and Replace (Ctrl+F, F3, Ctrl+H).
- Right-click menu for tasks. Indicators for manual scheduling, notes and constraints. Inactive tasks are struck through.

**Gantt chart**
- A timeline strip above the Gantt: add tasks with right-click › Add to Timeline, and click it to jump to a date.
- Drag the progress line inside a bar to set % complete. Dragging one bar onto another creates a link.
- Deadline markers, a status date line, manual task bars, and resource names next to the bars.
- A details pane below the Gantt, with tabs for General, Relationships (edit link type and lag, add or remove predecessors and successors), Resources and Notes.

**Everyday use**
- Ctrl+K searches every command, view and task.
- Ctrl+J quick-adds a task in one line: `Pour slab 5d after 4 @Crew[50%] by 20-Nov-26`.
- Options: date format, and a recovery copy of unsaved work every few minutes. If the app closes unexpectedly, it offers to recover your work.
- The status bar switches new tasks between auto and manual scheduling.
- Ribbon tabs: Task, Resource, Project, View and Help.

**Import and export**
- Import project XML and XER files, including calendars, WBS, relationships, resources, actual dates and baselines.
- Import workbooks (.xlsx, .xls) or CSV task lists, with a step to match columns. Predecessors can refer to your own IDs, such as A10.
- Export to Workbook (.xlsx), CSV, project XML and XER.

**Fixed**
- Project Information now shows the start date, and dialogs keep what you typed when you press OK.

**Known limits in 0.2**
- No resource leveling yet (0.4.2). Overallocation is shown so you can fix it by hand.
- XER export follows the published file format but has not yet been tested in other scheduling programs. Please try it and report any problem.
- Printing prints the current view. Page setup for the Gantt chart comes later.

## 0.1.1 — 2026-10-24

A lighter look, a view sidebar, templates, a Gantt chart you can drag, and progress reporting.

**New look**
- A light theme with white panels and blue accents in place of the dark navy chrome.
- A new, lighter logo.
- A view sidebar on the left: Gantt, Task List, Calendar, Dashboard and Reports. Network, Resources and Workload show the version they arrive in.

**Templates instead of the sample plan**
- File › Home offers Engineering design, EPC project, Software development, Building construction and Research project, each with a miniature Gantt preview. Templates start next Monday.

**Gantt you can touch**
- Drag a bar to move it. This sets a "start no earlier than" date.
- Drag the end of a bar to change its duration.
- Drag a bar down onto another task to link them (finish-to-start).
- Hover over a bar to see its dates, duration, % complete and float.
- The Finish column can now be edited. Typing a finish date sets the duration.
- The weekly timescale shows day numbers when zoomed out.

**Views and reports**
- Task List: the full-width task sheet.
- Calendar: a month view of starts, finishes and milestones. Click a task to jump to it in the Gantt.
- Dashboard: % complete against planned, finish date, task counts, late and critical tasks, a progress S-curve, phase progress and upcoming milestones.
- Reports: a weekly or monthly progress report. It lists what finished, what is due, what starts, milestones, work in progress, late tasks and a look-ahead to the next period. Print it or save it as PDF.
- Late tasks are shown in red in the task sheet.

## 0.1.0 — 2026-10-24

The first version: the application shell, the scheduling engine and automatic updates.

**Install and update**
- Windows installer for your user account, with no administrator rights needed.
- The Home screen shows your version and checks GitHub for new releases. **Update now** downloads the new version, checks its SHA-256 checksum, installs it and restarts. You never need to uninstall.
- An **Update available** badge appears in the title bar when a new version is out.

**Plan**
- A task sheet: ID, Task Name, Duration, Start, Finish, Predecessors, % Complete and Total Float.
- Type straight into the grid. Typing a name in an empty row adds a task.
- Durations: `5`, `5d`, `2w`, `1mo`. Predecessors: `3`, `3SS+2d`, `5FF-1d`.
- Summary tasks: indent and outdent (Alt+Shift+→/←), with collapse and expand.
- Link and unlink tasks (Ctrl+F2 / Ctrl+Shift+F2) with finish-to-start, start-to-start, finish-to-finish and start-to-finish links and lags.
- Typing a Start date sets a "start no earlier than" constraint.
- Task Information (Shift+F2) and Project Information (name, start date, working days).
- Undo and redo (Ctrl+Z / Ctrl+Y), up to 200 steps.

**Schedule**
- A Rust critical path engine with forward and backward passes, total and free float, a working-day calendar and summary rollups.
- Circular links are refused with a clear message.

**Gantt chart**
- Bars, summary bars, milestones, progress, link arrows, critical path in red, weekends and a today line.
- Two-tier timescale. Zoom with the status bar slider, Ctrl+wheel or View › Entire Project.

**Files**
- Save and open `.dplan` files (Ctrl+S / Ctrl+O). Double-clicking a `.dplan` file opens it.
- Recent plans on the Home screen. If you close with unsaved changes, Datum Plan asks before closing.
- A sample plan: a centrifugal compressor package from kick-off to shipment.

**Known limits in 0.1**
- Durations are whole working days on a single Monday–Friday calendar; hours and holidays arrive in 0.2.
- Summary tasks cannot be linked. Indenting a task under a linked task removes that task's links.
- Workbooks (.xlsx), CSV, Project XML and XER import and export are planned for 0.3.
