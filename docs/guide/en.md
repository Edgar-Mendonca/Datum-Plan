# Datum Plan Guide

## Welcome

Datum Plan is a project scheduling and control program for Windows. You list the work, link it, assign people and costs, and Datum Plan works out the dates, the critical path and the workload. As the project runs, you record progress and Datum Plan shows where you stand: against the baseline, in earned value, on S-curves and in reports you can print or send as PDF.

This guide takes you through Datum Plan step by step, from installing it to a full progress report. You do not need to read it in one go: each chapter stands on its own.

How to read this guide:

- Names in **bold** are buttons, tabs and boxes exactly as they appear in Datum Plan.
- An arrow › is a path: **Progress › Set Baseline** means the **Progress** tab, then the **Set Baseline** button.
- Keys are shown like this: [[Ctrl+S]].
- The orange numbers on the pictures match the numbered lists under them.

> **Tip.** Almost every tool in Datum Plan has a small **?** beside its name. Click it for a short card that says what the tool does and how to use it.

## Install, update and start

### Install

1. Download `DatumPlan-x.y.z-setup.exe` from the Releases page: github.com/Edgar-Mendonca/Datum-Plan/releases.
2. Run it. It installs for your own Windows account, so you do not need administrator rights.
3. The first time, Windows may show **Windows protected your PC**, because the installer is not code-signed yet. Click **More info**, then **Run anyway**.

### Updates

Datum Plan checks for a new version when it starts. When one is ready, an amber **Update available** badge appears; click it, or open **File** and click **Update now**. The download is checked against its checksum before it installs, and Datum Plan restarts by itself. Your plans are not touched.

A plan saved by a newer version of Datum Plan does not open in an older one: Datum Plan says which file format it needs and asks you to update (**File › Updates**). The file is left exactly as it is.

### The Home page

![The Home page (File › Home).](img/home.png)

1. **New.** A blank project, or **Import from a file** (Project XML, XER, .mpp, PMXML, MPX, workbooks, CSV or JSON).
2. **Templates.** The chips above them filter by kind (Engineering & EPC, Construction, Software, Research). Templates come with tasks, links, people, rates and man-hours, so you can see a complete plan at once.
3. **Examples.** The guided **Tutorial** and the **Linked plans** example.
4. **Recent.** Each plan as a card with a small Gantt, its finish, its % complete and when it was saved. The plans of one project (a master and its subplans) sit together under the project's name, with **Open all**.
5. **About and updates.** The version, **Check again** for updates, links to GitHub, the release notes and **Report an issue**.

The left side of the File page also has **Open**, **Import**, **Save**, **Save As**, **Export**, **Print**, **Roadmap**, **Guide** (this guide as a PDF, in English or Chinese), **Options** and **Updates**. The arrow at the top goes back to the plan. **Options › Colour-blind safe colours** switches charts and statuses to colours told apart with every common kind of colour-blindness. **Options › Second calendar** shows dates in a second calendar beside the Gregorian ones: Hijri (Umm al-Qura or tabular), Persian, Hebrew, Chinese, Buddhist, Japanese, Indian national, Ethiopian or Coptic. It appears in the Gantt timescale, the bars' tips, each day of the Calendar view, the tips of date cells and the status date. It only changes what you see: plans, their dates and files stay Gregorian. **Options › Task sheet** sets how **% Complete** shows (a thin bar under the value, the cell filled up to the value, or the number only) and whether unfavourable variances turn red (red text, or red text on a light red cell): % Complete Variance, SV, CV and slack below zero; start, finish, duration, cost and work variances above zero (late or over); SPI and CPI under 1.

### The tutorial: learn by looking

![The tutorial example on the Gantt chart, with its note.](img/tutorial.png)

**Help › Tutorial** (or the **Tutorial (guided example)** tile on the Home page) opens a small office fit-out that uses every part of Datum Plan, five weeks into the work. It opens on **Setup**, with a note at the bottom right saying how that view was filled in and what to try.

1. **The note** changes with the view. **Next** and **Back** go through the views in the sidebar, top to bottom: Gantt, Network, Calendar, Sheets, Update, Tracking, Look-ahead, the resource views, Dashboard, Progress, S-Curves, Reports, Builder, Portfolio, Checks, Risks and Schedule Risk.
2. **Everything is filled in:**
   - links with lags, milestones on the timeline, a constraint, a deadline, elapsed days, an inactive task and a recurring meeting;
   - your own columns with formulas and conditional formatting;
   - people with rates and countries, a material, a cost and resource calendars with leave;
   - a baseline, five weeks of progress closed as periods, and a rule of credit;
   - risks, a constraint log, a sheet that reads the plan, a dashboard and a saved report.
3. **×** hides the notes; **Help › Tutorial Notes** shows them again.

The tutorial is a new plan: change anything you like, and save it if you want to keep it.

### Project Setup

When you start a new plan, **Project Setup** walks you through the basics. You can change everything later.

![Project Setup.](img/setup.png)

1. **The steps:** Project, Calendar, Scheduling, Currency, WBS, Resources, Logos and Finish. Click a step to jump to it; done steps are ticked.
2. **The settings** of the current step, as in File › Options. **Project:** name, code, description, start and status dates, client, manager, location and how Activity IDs are numbered (for example A1000, A1010…). **Calendar** (shown): the project calendar, its **working days** (click a day to switch it on or off) and **working hours** with a break, set once for every working day; **Change Working Time…** for holidays and shutdowns; the reporting week and month and how progress is weighted. **Scheduling:** new tasks auto or manual, their task type, whether unstarted work keeps its dates when the status date passes, critical tasks (float limit or longest path), out-of-sequence progress and % decimals.
3. **Next** goes to the next step; **Skip for now** closes Setup and keeps what you entered. The last step sums the project up and has **Finish setup**.
4. **Setup** in the sidebar opens it again at any time.

## The window at a glance

![The Datum Plan window with the Gantt chart.](img/window.png)

1. **File and the ribbon tabs.** **File** opens the File page. The tabs are **Home**, **Schedule**, **Progress**, **Resource**, **Report**, **Project**, **View**, **Gantt Format** and **Help**. Each command is on one tab only, and pointing at a tab says in one line what it holds.
2. **The ribbon.** The buttons of the chosen tab, in named groups. Each group has a **?**. **Home** holds the everyday scheduling commands, in large named groups: Clipboard, Tasks (New Task, Summary, Milestone, Delete), Links, Outline, Scheduling (Manually Schedule, Auto Schedule, Constraint), Properties (Information, Notes), Progress (0 % to 100 %, Mark on Track), Paths (Critical Path) and Editing (Find, Spelling, AI Link). The font and alignment of the task sheet's cells are on **Gantt Format**; on the Sheets, Home holds the sheet's own tools. **Editing › Spelling** ([[F7]]) checks the spelling of task names, notes, text custom fields and the text in every sheet, in English (UK or US, chosen at the bottom of the dialog). It shows each unknown word in its text and selects the task; **Change** or **Change All** writes the word you pick (Undo takes it back), **Ignore** and **Ignore All** pass it over, and **Add to Dictionary** keeps it as a word of yours on this computer. Acronyms (HAZOP), codes with digits (PX-200B) and web or e-mail addresses are left alone. **Schedule** holds the paths, Check Schedule, the task tools (Global Change, Split, Inactivate, Recurring, Move Up and Down, Add to Timeline), **Schedule Options** (a large button), scenarios and critical chain. **Gantt Format** (Gantt Chart Tools) and **Sheet Format** (Sheet Tools) are always on the ribbon; each opens the view it works on. A button's tooltip says in one line what it does.
3. **The sidebar.** One click to each view, in sections: **Plan** (Setup, Gantt, Network, Logic, Location, Calendar, Task Usage, Sheets), **Progress** (Update, Tracking, Board, Milestones, Look-ahead), **Resources** (Resources, Res. Usage, Workload, Manpower, Team), **Cost** (Budget), **Reports** (Dashboard, Progress, S-Curves, Reports, Builder, Portfolio), **Risk & quality** (Checks, Issues, Delay, Risks, Sched. Risk, Buffers) and **Registers** when the plan has modules. Click a section's name to fold it away or show it again; Datum Plan remembers which are folded, and a folded section still shows the view you are in.
4. **The timeline.** The whole project on one line. Drag the blue box to scroll the Gantt chart; right-click a task and choose **Add to Timeline** to show it here: tasks show their names in their bars, milestones their names under the band, and the amber TODAY flag marks today. Drag the strip's lower edge (or right-click it: Compact, Normal, Tall) to make it shorter or taller. (Gantt Format › Show/Hide › **Project Summary Task** adds a top row for the whole plan; rename it there to rename the plan.)
5. **The task sheet.** Works like a spreadsheet: type in the cells, select ranges, copy and paste with other spreadsheets, fill down.
6. **The Gantt chart.** Bars on a timescale. Blue bars are normal tasks, red bars are critical, black bars are summaries, diamonds are milestones. Drag a bar to move it (this sets a **Start No Earlier Than** constraint, as the tip says while you drag), drag its end to change its duration.
7. **The details pane.** Everything about the selected task in tabs: General, Status, Resources, Predecessors, Successors, Codes, Steps, Notebook, Expenses, WPs & Docs, Custom Fields, Risks and Notes.
8. **Tell Me** ([[Ctrl+K]]). Type what you want to do, for example "baseline" or "level", and press [[Enter]]. It finds every ribbon button, tick box and menu item, the views, the filters and the **?** cards, also by other words for them ("data date" finds Status Date, "freeze dates" Keep Dates), and shows where each one is on the ribbon. When nothing matches it says so and offers the guide.

The status bar at the bottom shows the number of tasks, the start and finish, the duration, % complete and the cost. It also says **● Unsaved** while the plan has changes not yet saved, the filter and the sort in use (click either to clear it). The window's title, as on the taskbar, names the open file. Pointing at a ribbon button shows what it does and its shortcut; [[F1]] lists every shortcut.

**Layouts and the project tree.** **View › Layouts ▾** keeps a way of looking at the tasks under a name, in the plan: the view, the table and its column widths, the filter, group, sort, outline level and Gantt zoom. **Save Layout…** names what the window shows; click a layout in the list to show it again. Five come with every plan: **3-Week Look-ahead** (unfinished work starting within three weeks of the status date), **Critical**, **Late Against Baseline** (Tracking Gantt with the Variance table), **Milestones** and **This Period** (work in the reporting week up to the status date); their dates follow the status date. A layout's commands update it with what the window shows, rename, duplicate or delete it, make it the **plan's default** (the plan opens with it) or copy it to another open plan; Undo takes each one back. **Views Library…** in the same list keeps layouts, tables, filters, groups and bar styles on this computer for every plan (see *Saved views library* below). **Tree** at the top of the sidebar (or **View › Split View › Project Tree**) opens the **project tree** beside the view: the plan, its subplans, sheets, dashboards, reports, registers and layouts. Click an item to open it, double-click it or press [[F2]] to rename it, and right-click it to duplicate or delete it. In a master, a subplan can be renamed there too (the plan itself as well when it is open) or taken out of the project (its file is kept); a register can be renamed, and **Remove Register…** switches it off with its data kept (Project › Modules brings it back). The tree stays open or closed as you leave it.

**KeyTips.** Press and release [[Alt]]: each tab shows a letter (H Home, S Schedule, P Progress, R Resource, T Report, J Project, W View, O Gantt Format, Y Help, F File). Type it to open the tab; its commands then show letters too, and typing them runs the command. [[Esc]] goes back a step; [[Alt]] again or a click closes the letters. They do not appear while you type in a cell or a box.

On a small screen, ribbon groups that do not fit fold into one button with the group's name (**EDITING ▾**): click it for the group's commands. For more room, collapse the ribbon to its tab names with [[Ctrl+F1]], a double-click on a tab or the framed arrow button at the end of the tabs: a tab you click then shows its ribbon over the view until you click a command or elsewhere, and the same keys pin it again. Datum Plan remembers your choice. The details pane and the timeline open as you last left them; **View › Split View** shows or hides them (on a short window the timeline starts closed). Dialogs can be moved by dragging their title bar.

### Saved views library

![The Views Library: your own items with their status in this plan, a field this plan lacks, and Add to new plans.](img/views-library.png)

A good layout such as "Look-ahead 3 weeks", or a filter such as "Critical by trade", is worth building once. The **views library** keeps layouts, tables, filters, groups and bar styles on this computer, outside any plan, and works for every plan. Open it from **View › Layouts ▾ › Views Library…** (or Tell Me: *views library*).

1. **Mine, Shared and This plan.** **Mine** is your own library. **Shared** shows the items in your team's shared folder (the `.dviews` files there; read-only, marked *Shared*); **Choose Folder…** picks the folder. **This plan** lists the plan's own layouts, tables, filters, groups and bar style. Filter by kind or search by name.
2. **Status.** Each library item says **In this plan** (the plan has it, the same), **Differs** (the plan's copy is not the same; the tip says whether the plan or the library changed since it was copied) or **Not in this plan**.
3. **Fields the plan lacks.** An item that names custom fields or activity codes this plan does not have says so. It still comes in: those columns, filter conditions, groups and sorts are listed and left out, never an error.
4. **Add to new plans.** Tick it and every new blank plan, and every plan made from a template, starts with the item. Opening an existing plan never changes it.
5. **Use in Plan** copies the ticked items into the plan in one Undo step. When the plan already has something different under a name, choose **Replace**, **Keep Both** (the new one comes in as "Name (2)") or **Skip**. A plan has one bar style: using one replaces it.

**Save to Library.** In **This plan**, tick views and press **Save to Library**. A layout takes the table, filter and group it uses along with it, so it works in a plan that lacks them; in a plan that has its own of the same name, the plan's own is kept. A group is saved in the plan first with **Group by › New Group By… › Save group**.

**Keeping in step.** Each copy in a plan remembers the library item it came from. Nothing updates by itself: **Update from Library** (in Mine or Shared) puts the library's version in place of the plan's copy, and **Update Library from Plan** (in This plan) puts the plan's version in place of the library item, item by item. **Rename…** and **Delete** change only your own library; plans keep their copies.

**Share.** **Export…** writes the ticked items (all of them when none is ticked), and what their layouts use, to a `.dviews` file to send to someone or to put in the shared folder. **Import…** takes one into your library: an item already there is updated, and a different item under a name you already use comes in as "Name (2)". AI assistants can list the library and use its items in the plan (`list_view_library`, `use_library_item`); they never delete library items. On the command line, `datum-cli views FILE --library PATH` lists the plan's views and whether each is in a library file.

## Build your plan

### Tasks and durations

![The task sheet: a task row, the Duration and Predecessors columns, and the Tasks group.](img/sheet.png)

1. **A task row.** Type the name in **Task Name**. Press [[Insert]] (or **Home › New Task**) to insert a new task above the selected one.
2. **Duration.** Type a number and a unit: `5d` (days), `2w` (weeks), `1mo` (months), `4h` (hours), `30m` (minutes). `0` makes a milestone. `3ed` is an elapsed duration that runs day and night, weekends included.
3. **Predecessors.** The tasks this one waits for, by their ID (the row number): `3`, or `3,4`, or with a link type and lag, `4SS+2d`.
4. **Tasks group** (on the **Home** tab). **New Task** (its arrow: summary, milestone, recurring), **Summary**, **Milestone** and **Delete**.

Datum Plan schedules automatically: when you change a duration or a link, every date that depends on it moves.

Columns with a list of values (**Task Mode**, **Type**, **Calendar**, **Resource Names**, activity codes and lookup fields) show a ▾ on the cell under the pointer: click it and click the value, two clicks. In **Resource Names** each click ticks a person on or off (units such as [50%] are kept); **Type names and units…** (or [[F2]]) opens the cell for typing. Double-click on the cell, or [[Alt+Down]], opens the list too. With several rows selected, the value goes into all of them.

**Step a value with ▲▼.** The selected (or pointed) cell of a duration or number column shows small ▲▼ arrows inside its right edge, like the ▾ of list columns. Each click moves the value one step: a duration by one of its unit (1 day, or 1 hour when it is in hours), a number by 1. In the Details pane the % Complete box has them too (to the next multiple of 5). Dates have the calendar button instead. **Mark on Track** clears a task's Expected Finish, so the task keeps its planned finish. [[Ctrl+Up]] and [[Ctrl+Down]] do the same while you edit. Click as often as you need: the value is saved when you press [[Enter]] or leave the cell, as one change (one Undo step).

### Work faster in the task sheet

- **Wrap Text.** A long task name can show in full: right-click the **Task Name** heading and choose **Wrap Text** (or **Gantt Format › Alignment › Wrap Text** with a cell of the column selected). The text breaks onto more lines, up to four, and the row grows to fit; the Gantt bar stays in the middle of its row. Make the column wider and the rows shrink again. It works for any text column and is kept with the plan, for each table. A name that does not fit shows whole when you point at it.
- **Find** ([[Ctrl+F]]): a bar over the task sheet looks for the text in every column shown and lights up the cells that have it; [[Enter]] or [[F3]] goes to the next one, [[Shift+Enter]] to the one before, [[Esc]] closes it. **Go To** ([[Ctrl+G]]) goes to a task by its ID. Both are also in **Home › Editing › Find**.
- **Best Fit** (double-click the edge of a column heading) makes the column as wide as its longest text, measured as it shows. The Document and Procurement registers do the same, and their column widths are now kept with the plan.
- Right-click a task for **Insert Task Below** (and **Paste**, which pastes what you copied).
- **Move tasks by dragging:** click a task's ID to select it (Shift or Ctrl for more), then drag the ID up or down; a blue line shows where it will go. It moves with the tasks under it and takes the outline level of its new place. This works in outline order: clear a sort or grouping first.
- **Edit a wrapped cell:** the box covers the whole cell and wraps like it, growing as you type; [[Enter]] saves, [[Esc]] cancels.
- **Undo and Redo** name the step they take back in their tooltip ("Undo: Edit Duration"); the ▾ beside each lists the last steps: click one to undo it and every step after it.
- **Replace** ([[Ctrl+H]]) opens the find bar with a Replace with box: **Replace** changes the match in the active cell and goes to the next, **Replace All** changes every match in one step. Calculated columns are left alone.
- **The bar label** (**Gantt Format › Bar Label**, or right-click the chart): Resource Names, Task Name, Task Name and Resources, Start and Finish, or % Complete. It is kept with the plan and printed.
- Dialogs remember your last choices: Set Baseline, Update Project, Split Task, the column mapping of the Import Wizard, and the last filter, grouping and sort.
- Deleting a summary task, which deletes every task under it, asks first; so does deleting a calendar. **Undo** brings back anything deleted.
- On the Gantt chart, click the chart and press [[Ctrl++]], [[Ctrl+−]] or [[Ctrl+0]] to zoom in, out or to the whole project; **View › Zoom › Today** scrolls to today. When you drag from one bar down to another to link them (at least two rows down, or hold [[Alt]], so a move that drifts a row does not turn into a link), hold [[Shift]] for a start-to-start link or [[Ctrl]] for finish-to-finish; [[Esc]] cancels a drag.

### The outline (WBS)

Indent tasks to put them under a summary task: select them and click **Indent** in **Home › Outline** (or press [[Alt+Shift+→]]). The task above becomes a summary; its dates, work and cost add up from its tasks. **Outdent** ([[Alt+Shift+←]]) moves them back. Click the small triangle beside a summary to collapse it.

### Links between tasks

![The Home tab: Tasks, Links, Outline, Scheduling, Properties, Progress and Paths.](img/schedule-tab.png)

1. **Links.** **Link Tasks** links the selected tasks in order ([[Ctrl+F2]]). **Unlink** removes their links. **View › Relationship Diagram** shows each task's links in a diagram.
2. **Outline.** **Outdent**, **Indent** and **Outline Level** (show levels 1, 2, 3…). **Move Up** and **Move Down** are in **Schedule › Task Tools**.
3. **Scheduling.** **Manually Schedule**, **Auto Schedule** and **Constraint** (As Soon As Possible, As Late As Possible, or a constraint with its date in Task Information).
4. **Properties.** **Information** opens all the fields of the selected task, and **Notes**. **View › Split View › Details** shows the pane under the chart; **Schedule › Task Tools › Add to Timeline** puts tasks on the timeline. Leveling, which resolves overallocated people, is on the **Resource** tab (see "People, man-hours and costs").
5. **Paths.** **Home › Critical Path** highlights the tasks that decide the finish date: they turn red in the task sheet and the Gantt, and every task stays listed (click it again to turn it off; **View › Filter › Critical** lists only them); **Schedule › Paths › Longest Path** follows the chain of links to the last task; **Task Path** colours the selected task's path: its driving predecessors (the chain that sets its dates) in dark orange, other predecessors in light orange, the successors it drives in dark purple and other successors in light purple, in the task sheet and the Gantt (the legend is in the status bar; click it to turn Task Path off); **Schedule › Check Schedule** checks the plan's quality.

There are four link types. Most links are Finish-to-Start.

| Type | Code | Meaning |
|---|---|---|
| Finish-to-Start | FS | B starts after A finishes. Example: pour the concrete, then strip the formwork. |
| Start-to-Start | SS | B starts after A starts. Example: start testing two days after coding starts. |
| Finish-to-Finish | FF | B finishes after A finishes. Example: documentation finishes with the build. |
| Start-to-Finish | SF | B finishes after A starts. Rare; used for hand-overs between shifts. |

A **lag** adds waiting time (`4FS+2d`: two days after task 4 finishes); a negative lag is a lead (`4FS-1d`: one day before). A lag can also be a share of the predecessor's duration (`4SS+50%`), or elapsed time that runs day and night, weekends included (`4FS+7ed`: seven calendar days, for example concrete curing).

### Constraints and deadlines

By default a task starts **As Soon As Possible**. In the details pane (**General** tab) you can give it a **Constraint Type** and **Constraint Date**: Start No Earlier Than, Finish No Later Than, Must Start On and the others. A **Deadline** does not move the task; it marks a date it should meet and shows a warning when it is late.

A constraint date on a day off counts from the next working day: **Start No Earlier Than** or **Finish No Earlier Than** a Saturday starts or finishes on Monday.

**Expected Finish** (General tab, or the column of that name) is for a task under way whose crew tells you when it will really end: it finishes at the end of that day and its remaining work stretches or shrinks to fit, never ending before it resumes after the status date. The total work stays the same. It is ignored before the task starts and once it is finished, and XER files carry it both ways.

**Typing the Finish of a task under way** (after the status date) ends its remaining work on that day: the work left runs from where it resumes after the status date to the day you type, the % complete stays, and the duration grows or shrinks to match. A finish before the work can resume is refused, and the message says the day it resumes. The typed finish replaces an Expected Finish.

> **Tip.** Use constraints sparingly. A plan driven by links shows the real effect of a delay; a plan held by constraints hides it (negative float appears instead).

### Calendars

**Project › Change Working Time** sets the working days and hours (for example Monday to Friday, 08:00–12:00 and 13:00–17:00) and the exceptions: public holidays, shutdowns, a Saturday shift. You can make several calendars and give one to a task (**Task Calendar**) or to a person (**Base Calendar** in the Resource Sheet). Working times that overlap or touch count once (08:00–12:00 and 10:00–14:00 are 08:00–14:00, six hours). Where two exceptions cover the same day, the one lower in the list holds; an exception may be as long as you need (a shutdown of several years).

### Resource calendars

![Resource Information › Working Time: the person's base calendar and their leave.](img/working-time.png)

People do not all work the same days. With resource calendars, each person's work follows their own calendar, so leave, a part-time week or a site rota moves the tasks they work on.

1. Open **Resources**, click **Info…** on the person's row and choose **Working Time**.
2. **Base calendar** is the person's working week: the project calendar, or another calendar such as a six-day site week.
3. **Leave or exception** lists the days the person does not work (or works half days): annual leave, a training course, a holiday at home.
4. **+ Leave or exception** adds a line.

Then turn it on: **Schedule › Schedule Options › Resource calendars**. From then on each person's assignment runs on their own calendar, and a task finishes when the last person on it finishes. A task with its own **Task Calendar** works only when both the task and the person work. If the two never work at the same time (a night crew on a day-shift task), the task keeps its own calendar for that person and shows the **Calendars never meet** indicator, and **Check Schedule** lists it under *Calendars that never meet*: change one of the calendars. Plans that do not use this are not changed: it is off until you switch it on.

> **Tip.** A task that must keep its own calendar whoever works on it (a cure time, a delivery) gets **Ignore Resource Calendar = Yes** in its details.

### Indicators

Add the **Indicators** column (**View › Indicators › Add the Indicators column**, or Insert Column) to see each task's state at a glance: up to four symbols, the most important first.

- **Status:** complete, late, deadline missed, behind plan (less % complete than planned at the status date), on time.
- **Constraints:** red calendar, must start or finish on a date; blue, start or finish no earlier than; amber, no later than; grey, as late as possible; a purple flag, an Expected Finish; a green arrow, a deadline it meets.
- **Logic:** critical, negative float, out of sequence, open end, driven by another plan.
- **Task and content:** manually scheduled, inactive, milestone, level of effort, split, notes, documents, steps, risks, a flag field ticked, an over-allocated person.

**View › Indicators** lists every symbol with its meaning: untick one to leave it out of the column (kept with the plan), or click **Show** to see only the tasks that have it. The ▾ on the column's heading filters by indicator too. A printout with the column lists the symbols it uses in the legend at the foot of the page. Point at a symbol to read its name. The marks beside the row numbers (**!** late, **✎** manually scheduled, **⇠** waits for a task in another plan) print beside the ID too, with their meaning in the legend (**File › Print › View › Row marks beside the ID**), and **Task Mode** can be chosen for printing under **Choose columns** (it prints as Auto or Manual). **⇢** marks a task that another plan waits for. Two more print options under **View**: **Links to other plans on the bars** prints the purple labels of the printed Gantt's links to other plans, as on screen, and **Cells as on screen** prints % complete with its bar or fill and unfavourable values in red, as File › Options sets them. Summary bars print the green line of their progress, as on screen.

### Check the schedule

**Schedule › Check Schedule** runs quality checks on the logic, float, durations and constraints (open ends, long lags, high float, negative float and more). Click a check to see the tasks behind it. *Before the project start* lists tasks held before the project's start by a start or finish no earlier than date: the task stays on that date, as other schedulers keep it, but it is usually a mistyped year.

**Critical paths.** By default float counts to the project finish, so a chain that ends early has float. **Schedule › Schedule Options › Calculate multiple critical paths** makes each chain that ends in the plan end its own critical path: a task with no successor has no float, even when it finishes before the project does (a link on its summary counts as a successor). A Project XML file whose open ends all show no float opens with this on, and the import report says so. Project XML files saved from Datum Plan carry each task's float, late dates and critical flag.

The **health score** (0 to 100: Good, Fair or Poor) is the weighted share of the checks passed; a failed check keeps part of its weight by how near its limit it is. **Weights…** sets how much each check counts (0 leaves it out); the limits and weights are saved with the plan. Each closed period keeps the score of its day, and the chart shows the trend. A plan with nothing to check yet (no tasks) is **Not assessed** and gets no score or grade; when some checks have nothing to look at (no baseline, no status date or no links) the score is shown as **Partly assessed**.

### Quality benchmark

**Schedule › Check › Quality Benchmark** puts the schedule-quality figures of several plans side by side: this plan with its subplans (in a master or a subplan), or with **A folder…** every plan in a folder. For each plan: the health score, the tasks, logic density (links per task), missing logic, high float, negative float, constraints (hard and soft), open issues by severity and the checks failing; **With every check** adds each check's share or index. A plan that cannot be read is listed as *not read* with the reason, and one whose status date lags the newest one by more than two weeks as *stale*: neither is left out. Below the table, each plan's figures over its own closed periods show the trend (periods closed before 0.14.14 kept only the health score).

![The quality benchmark: three plans side by side, one stale and one not read.](img/quality-bench.png)

`datum-cli quality plans/ --md quality.md` writes the same benchmark from the command line (`--json` for a script).

**Report › Compare Projects** opens the change record. First choose what to compare with: **the last saved version of this file**, **the plan as it was opened** (changes since opened, also in the command search), **a baseline**, **a closed period** or **another plan file** (.dplan, XML, XER or .mpp). The record opens under the Gantt with one line on top, such as "Finish 07-Jun-27 → 26-Jul-27 (+49 d, 35 days) · 14 tasks moved · 3 added · 1 deleted · 2 joined the critical path". It lists tasks added and deleted and every change of start, finish, duration, links, constraints, calendars, deadlines, actual dates, % complete, resources and cost, with the old and new value, how far the task's finish moved and **Why** it moved: its duration, its constraint or links, its actual dates, a predecessor (after which task) or the status date. Tasks that joined or left the critical path are marked; critical tasks come first, then the tasks whose finish moved most. Tasks are matched by unique ID, then by WBS and name, so a file saved by another program compares too. Click a kind of change or search to narrow the list, and click a change to select its task. **Show changes on the Gantt** marks each changed task at the left edge (green added, red later, blue earlier, amber changed in place) and draws its old dates as ghost bars. **To a sheet** puts the changes shown in a new sheet as a table (one Undo step); **Export…** saves them as a workbook; **Refresh** works the record out again after more edits. The Weekly / Monthly Progress report prints the record (or, with none open, the changes since the last closed period) as a section.

**Copy as Picture** (in the ⋯ menu at the top right of any chart) copies it drawn for a document: page-wide, with larger text, light colours and its title, sharp enough to read when pasted 16 cm wide. **Save as PNG** saves the same picture.

**Report › Milestone Trend** shows how each milestone's forecast finish moved from one closed period to the next (close a period at each update: Progress › Close Period). A flat line keeps its date; a rising line is slipping.

## People, man-hours and costs

### The Resource Sheet

![The Resource Sheet: the Group (trade) and Std. Rate columns.](img/resources.png)

Open **Resources** in the sidebar. Each row is a person, a crew, a material or a cost.

1. **Group** is the trade or role (Engineering, Civil, Electrical…). Manpower and the Resource Graph add people up by group.
2. **Std. Rate** is the cost per hour (for a material, per unit). **Max** is how much of the person is available: 100% is one full-time person, 300% a crew of three.

**Country** says where a person, crew or vendor comes from: type a code (DE) or a name (Germany) and its flag is shown. A sheet can list resources by country with **Plan Data…**.

### Assign people to tasks

Type in the **Resource Names** column of the task sheet, for example `Design Engineer` or `Design Engineer[50%], Analysis Engineer`. A new name creates the resource. The work (man-hours) and the cost follow from the duration, the units and the rates. You can also use **Resource › Assign Resources**.

### Roles: plan before you know the names

Early on you may know the work needs two mechanical engineers but not who they will be. Add a resource such as `Mechanical Engineer` on the **Resource Sheet**, set **Role** to *Yes* and **Max** to the number of people (200 % for two), and assign it to tasks as usual. Workload, histograms and costs count it like any resource.

When the people are known, click **Assign people…** on the role's row. The dialog lists the role's tasks (untick those to keep on the role) and the people who could take them: the role's trade first (people whose **Group** matches the role's group or its name), then those who have enough free hours on the role's days, with the hours each can take. **Give to** hands the ticked tasks to that person, keeping the units, rate table, work contour and typed hours; if the person is on a task already, the units are added. One Undo step.

### Work contours

By default a person's hours are spread evenly over the task. Add the **Work Contour** column (right-click a column heading › Insert Column) to shape them:

| Contour | The hours |
|---|---|
| Flat | Even from start to finish (the default). |
| Back Loaded / Front Loaded | Few at the start and most at the end, or the other way round. |
| Early Peak / Late Peak | Rising to a peak in the first or the second half. |
| Double Peak | Two peaks, a third and two thirds of the way through. |
| Bell | Low at both ends, highest in the middle. |
| Turtle | Like a bell, with a long flat top. |
| Custom | Your own curve: type `Custom: 10, 40, 100, 40, 10`, the effort in equal parts of the task (2 to 100 parts). |

The total work, the cost and the dates stay the same; only how the hours fall over the days changes. Resource Usage, the Resource Graph, Workload, Manpower and the cost and earned-value S-curves follow the curve. The column sets the contour for everyone on the task; typing the names again keeps it. Progress takes the work done from the start of the curve. Levelling still counts each person's average units. Project XML files keep the contour both ways (a custom curve is written as flat).

### Type the hours per day

In **Task Usage** or **Res. Usage**, choose **Days**: each person's cells on a task become boxes. Type the hours for a day (0 to 24) and press Enter. The person's work on that task becomes the sum of their days, and the cost follows; the task's dates do not move. The **Work Contour** column then shows *Edited*.

- A day the task does not work (a weekend, a holiday, after its finish) is refused.
- Typing the names again keeps the hours. Choosing a work contour clears them and spreads the work evenly again.
- If the task becomes longer or shorter, your pattern is stretched over its new days with the same total.
- Hours are for work resources (people and equipment); materials and costs keep their amounts.

### Workload, trades and levelling

**Res. Usage** shows each person's hours per day, week or month; red means more hours than the person has. **Resource › Resource Graph** shows the same as bars against the capacity line, per person or per trade, in hours or in people.

When someone is overallocated, **Resource › Level All** (or **Level Selection**) delays the tasks that have the most float until nobody is over. A preview first shows which tasks move and the new finish date; nothing changes until you click **Level**. **Clear Leveling** removes the delays again.

A task with priority 1000 is never levelled, and neither is started or finished work, a manual task or a task fixed on its dates (Must Start On, Must Finish On). Since 0.14.15 levelling also moves a task past work that cannot move (a started task) when that work already fills the person's day.

### Optimise resources

Levelling delays tasks in one order, so the finish it gives depends on that order. **Resource › Optimise Resources** searches for a better one: it builds the plan again in many orders of the work (least float first, latest finish, latest start, the longest path to the end, the biggest demand for people, the most successors, today's levelling order, and seeded variations of the best of them), pulls each one tight from both ends, and keeps every person and crew within their capacity on every day, as Manpower and the usage views count it. Calendars (the project's and each person's), links with their lags, constraints and progress are kept: started and finished work, manual tasks, tasks fixed on their dates and tasks of priority 1000 never move.

![Optimise Resources: the options against today's levelling, the trade-off between finish and peak, and what holds the finish.](img/optimise.png)

1. **Settings.** Choose the **Objective**: **Shortest finish**, **Lowest peak** (the fewest people at once) or **Balanced**. **Finish no later than** picks the lowest peak among the options that finish by that day. **Tasks**: all of them, or the selected ones. **Time budget** caps the search (3 s by default); **Candidates** (the number of orders tried, by the plan's size when empty) and **Seed** decide the answer, so the same plan and settings give the same options on every computer. When the budget stops the search first, the dialog says so.
2. **Search.** The table lists four options: **Shortest finish**, **Lowest peak**, **Best balance** and **Today's levelling** (what Level All gives, for reference), each with its finish, how many working days later than with no levelling, the peak (the people at once on each resource's busiest day, added up), the delay it adds and the tasks it moves; the objective's pick is marked. The chart shows every candidate tried, finish against peak; the line joins those no other beats on both, and the square is today's levelling.
3. **What holds the finish.** The chain of tasks that sets the finish, each with why it starts when it does: it waits for a person or crew busy on another task, or for its predecessor. **One more unit** says how many days sooner the finish would be with one more person on each resource of the chain.
4. **Compare** lists the tasks the chosen option moves, old and new dates. **Apply** writes the option as levelling delays, so the logic is untouched: it is one **Undo** step, and **Clear Leveling** takes the delays out.

The settings are kept in the plan, so the command line (`datum-cli optimise`) gives the same answer, and an AI assistant can propose the options (`optimise_resources`) and apply one (`apply_resource_option`). On a very big plan (more than 5,000 tasks) today's levelling is estimated by the same placement in the levelling order, and marked so.

### Costs

Costs come from the people's rates, from a task's **Fixed Cost** (and its accrual: start, end or prorated) and from expenses in the details pane. All amounts are kept to the cent. The currency is set in **Project Setup** or **Project › Project Information**.

### Budget, budget changes and funding

![The Budget view: each cost account against its baseline, forecast, actual and committed cost.](img/budget.png)

**Report › Budget** (also in the sidebar, under **Cost**) holds the plan's approved budget. Each **cost account** is a WBS item, usually a summary task: it covers the tasks under it that no deeper account covers, and the accounts add up through the WBS. **Contingency** and **Management reserve** are lines of their own. Tasks under no account show as **Unallocated**, so the totals always match the plan's cost.

1. **The key figures.** The authorised budget (accounts, contingency and reserve), the accounts' current budget, the forecast at completion (EAC), budget less forecast, the contingency left and the changes waiting for a decision.
2. **Accounts.** **Add account** lists the WBS summaries; **Add Selected** makes the tasks selected in the task sheet accounts. Type each account's **Original** budget and its own account code. Each row shows the **Current budget** (original + approved changes), changes still **Pending**, the **Baseline** cost (BAC), the **Forecast (EAC)**, the **Actual** cost to date, the **Committed** cost (orders placed in the Procurement Register, when it is switched on) and the variances: **Budget − EAC** is red when the forecast passes the budget and amber within 5 % of it.
3. **The lines and the total.** Contingency, management reserve and the total of the accounts.

**Changes.** **New Change…** raises a change as a **Draft**: an increase or decrease of one account, or a **transfer** from one account to another (draw contingency or reserve down with a transfer from it). Give it a title, a reason, a date and who raised it; it can name the tasks selected in the task sheet and a variation of the Contract Register. **Submit** it, then **Approve…** or **Reject…**: Datum Plan asks first and records who decided and when. Only approved changes move the current budget, and approving a transfer needs the money on the line it comes from. Approved and rejected changes never change again, and once a change is approved the original budgets are fixed too: a correction is a new change. The log shows each account's budget after every approved change.

**Funding.** **Add Source…** records a funding source (owner equity, a bank loan, a grant) and the amounts available from each date. The chart and the table compare, week by week or month by month, the funds available so far with the planned spend (the baseline cost) and the forecast spend; a period where the forecast passes the funds is **short** and marked in red.

**Export…** writes the accounts and the change log as a workbook (two sheets) or one of them as CSV. **Import…** reads original budgets back by Activity ID, WBS number or name (Contingency and Management reserve by name), shows what would change and what it could not find, and sets nothing until you click **Set Budgets**. A deleted WBS item keeps its budget, marked as deleted, until you move it with a transfer. In a shared plan budget changes merge change by change: a change added on both sides is kept twice, never lost. Report packs can hold **Budget summary**, **Budget changes** and **Funding vs spend**; a dashboard can show **Funding vs spend**; in Sheets, `BudgetAccounts[…]`, `BudgetChanges[…]` and `Funding[…]` hold the figures (`=SUM(BudgetAccounts[Current budget])`).

## Baseline and progress

### Save a baseline

When the plan is agreed, click **Progress › Set Baseline**. In a master or one of its subplans, **Also the project's other open plans** sets the same baseline in the master and every open subplan in one go (each plan its own Undo step). A baseline is a copy of the plan's dates, durations, work and cost; Datum Plan compares the live plan with it. There are 11 baselines (Baseline 0 to 10), so you can keep re-baselined versions too. Set Baseline lists each one with the day it was saved (or *not set*), and asks before it saves over one that is set; **Project › Project Information** says when the baseline was set. [[Ctrl+Alt+B]] opens Set Baseline.

To change the baseline, save it again (**Set Baseline** overwrites it; **For: Selected tasks** changes only those), clear it (**Progress › Clear Baseline**, which can also clear **All baselines** at once; or **Action: Clear baseline** in Set Baseline), or type new dates. A baseline is **locked**: its Baseline Start and Baseline Finish cannot be typed in. **Progress › Unlock Baseline** unlocks it; then type the new dates in those columns (the baseline duration follows the task's calendar, and Undo takes a change back). **Lock Baseline** locks it again, and a plan always opens locked. To see where each task should be by the status date, insert the **Baseline % Complete** column, with **% Complete Variance** (actual minus baseline) beside it; the project summary row shows the whole plan's figures. **Gantt Format › Columns** (.0+ and .0−) sets how many decimals every percentage shows (0 to 2, saved with the plan), so 0.01 % of progress is visible.

![The Progress tab.](img/progress-tab.png)

1. **Update.** **Update Period** (the guided update, see *Update a period, step by step* below), **Update Project**, **Update Tasks** and **From Spreadsheet**. On **Home › Progress**: % complete in steps (0%, 25%, 50%, 75%, 100%) and **Mark on Track** (progress as planned up to the status date, to 2 decimals: a task planned at 8.32 % gets 8.32 %, so it shows no variance; you can also type % Complete with decimals, e.g. 8.32). Actual dates filled in from the plan are never after the status date: 100 % on a task planned to finish later finishes it on the status date, and 0 % asks first, because it clears the actual start and finish too. **Status Date** (and a click on the status date in the status bar) moves the reporting day only: it records no progress; in a master or one of its subplans, **Also the project's other open plans** moves the status date in all of them at once. What it does to unfinished work is your choice (**Progress › Keep Dates**, or click **Dates:** in the status bar; also asked in Setup): with **Keep Dates** on, work not done stays on its planned dates when the status date passes it, started or not, and shows as late; the dates change only when you enter progress, actual dates or an Expected Finish. Off, a task due before the status date but not started moves to start after it, and the work left of a started task resumes after it, with their successors: the finish dates then forecast when the work can end. In a master or one of its subplans the switch offers every open plan of the project. **Schedule › Schedule Options** has one box for started and one for unstarted work, to set them apart. Check Schedule lists work due before the status date and not done under *Invalid dates*. **From Spreadsheet** brings in progress measured in a workbook or CSV, one row per activity: choose the file and sheet, check the row with the titles, the key column (Activity ID, unique ID, WBS or task name) and what each column brings in (actual start, % complete, physical %, remaining or actual duration, actual finish). Rows are matched by the key, never by position; a % column of shares (0.45) reads as 45 %. The preview lists every change, the IDs not in the plan and anything it could not read; **Update** applies it as one step (Ctrl+Z takes it back), as measured progress, and can set the status date at the same time.
2. **Period.** **Update Progress** (the update page), **Look-ahead**, **Status Date** and **Reporting Periods** (when your weeks and months end).
3. **Baselines.** **Set Baseline**, **Close Period** (closes the reporting period: keeps this status for the trend reports; also in the Update view), **Show Baseline** (draw baseline bars), **Clear Baseline** and **Unlock Baseline** / **Lock Baseline**. The Tracking Gantt is on **View**.
4. **Measure.** **Rules of Credit** (see below).

### The status date

The status date is the day your progress is measured to, for example the last Friday. Set it in the first step of **Progress › Update Period**, or alone with **Progress › Status Date**. Work after the status date is planned; work before it should be done. The **status bar** at the bottom always shows it in bold (**Status date: 13-Nov-26**), or "not set (today)" when there is none and progress is measured at today's date. It turns amber when it is more than a week old, as a reminder to move it to the end of the last reporting period; click it to change it. Baseline % Complete, % Complete Variance and earned value are measured at it, and their column headings say so when you point at them.

**Nothing moves without telling you.** The Status Date dialog says, before you click Set, how many tasks move and how the finish changes ("14 tasks move · finish 07-Jun-27 → 26-Jul-27"); **Show tasks** lists them. Schedule Options, Change Working Time, Project Information and Update Project do the same. After any change that moved dates (an edit, Undo or Redo), the status bar says **N tasks moved · finish +Xd** and the Start and Finish cells that changed light up for a moment; click the note to list the tasks with their old and new dates.

**Unfinished work: stays or moves (Keep Dates).** When the status date passes work that is not done, it either **stays on its planned dates** (shown late; the dates change when you enter progress) or **moves after the status date** (a forecast). The status bar shows the setting (**Unfinished work: stays / moves**); a click on it, or **Progress › Keep Dates**, shows what would move and switches only when you confirm. **Project › Schedule Options** sets it for started and unstarted work separately, and explains **Retained logic** (a task started early still waits for its predecessors to finish its remaining work) and **Progress override** (it goes on as if the links were met). **Hours in a day** (Project Information) only converts durations to days; the working hours themselves are in the calendar.

### Update a period, step by step

**Progress › Update Period** ([[Ctrl+Alt+U]]) is the main way to update the plan each week or month. It takes you through five steps on one page, and nothing changes until you click **Update** at the end:

1. **Status date.** Datum Plan proposes the next period end after the last one (the day your weeks or months end is set in **Reporting Periods**; **Weekly** or **Monthly** picks the length). Below it you see what the new date moves ("14 tasks move · finish 07-Jun-27 → 26-Jul-27") and, in plain words, what happens to unfinished work when the status date passes it (Keep Dates).
2. **What happened.** The tasks due or under way by the new date: planned to start by then, or started and not finished. For each, choose **Not started**, **Started** (with its start and % complete) or **Finished** (with its start and finish). Tick several tasks and click a state to set them all at once; the dates proposed are the planned ones, never after the status date. When the plan has timesheet hours, **Take % from the timesheet** sets each task with hours to Started from its first booked day, with hours booked ÷ planned hours as its % complete, and **Record the timesheet's hours as actual work** keeps the hours as its actual work.
3. **Checks.** Datum Plan says what needs a decision first: an actual date after the status date (**Use the status date** or **Keep them**, or **Change them**); a task set back to Not started, which loses its actual dates and progress (tick **Clear their progress** to go on); and tasks that should have started and have not. With Keep Dates on you choose to **Move to the status date** (it says how many tasks take a Start No Earlier Than and how many keep a constraint of their own, which is never replaced) or **Leave them** on their planned dates, shown late; with Keep Dates off they move after the status date by themselves and no constraint is added.
4. **Thresholds.** What checking the threshold rules at the new status date would do (see *Issues raised by thresholds*): the new issues, those the plan has cleared and those back again. **Check thresholds and update the issues register** is ticked; untick it to leave the register as it is.
5. **Result.** The new finish and its change, % complete, SPI and CPI beside the last closed period's, and the tasks that move with why (after which task, their actual dates, their constraint or the status date). **Close Period** is ticked, with a name such as *Week ending 13-Nov-26*: it stores the period's figures for the trend reports.

**Update** makes the whole update one step: one Undo ([[Ctrl+Z]]) takes it all back. Typing an **Actual Start** or **Actual Finish** after the status date in the task sheet asks the same question: **Use the status date**, **Keep it**, or Cancel. **Mark on Track** without a status date sends you to this first step.

### Closed periods and the change ledger

Closing a period (the last step of **Update Period**, or **Progress › Close Period**) keeps a record that later edits never change: the period's figures as every report shows them (finish, baseline finish, variance, % complete by duration, work and physical, progress against plan, SPI, CPI, EAC, float, costs, open issues, man-hours, the health score), the plan's source hash at the close, the report-template version, what was missing or stale at the status date (a Document or Procurement Register switched on with nothing in it, or with nothing recorded for more than two periods: said, never counted as 0) and the **change ledger**.

**Progress › Closed Periods** lists every closed period with its state (*Closed* or *Corrected*) and what it is compared with: the previous closed period, or the baseline for the first. Pick one to see its figures and its ledger: each task whose dates moved, with its start and finish before and after, how far the finish moved, the **driver** (the driving predecessor and its link, such as *After A1090 3D CAD model (FS)*, a *Tie* when two or more drive it, its constraint, its actual dates or the status date), calendar, status and remaining-work changes, tasks added or deleted, and the revision it came from (a shared plan's save or a revision brought in) with its author and acceptance. **Export…** writes the ledger and the period's figures as a workbook or CSV; a closed period in the trend report has **Ledger…**.

![Closed Periods: the second period's figures and its change ledger, with the driver of each task.](img/closed-periods.png)

**Correct…** is the only way to reopen a closed period: type the corrected figures (— for one that cannot be worked out), the reason and your name. The original figures stay; the corrected ones are kept beside them with the reason, author and date, and the period reads *Corrected*. In **Report Packs**, **Period** reports a past closed period: its key figures (corrected, or the original ones with *show original*) and the **Change ledger** item come from the record, with the period's status date, so the pack comes out the same each time. `datum-cli ledger plan.dplan --period 2` shows the same from the command line, and an AI assistant reads it with `get_period_ledger`.

### Update progress each week

![The Update Progress page.](img/update.png)

Open **Update** in the sidebar. It lists the tasks due in the period, with:

- **Actual Start** and **Actual Finish**: the real dates.
- **% Complete**: how far each task is.
- **Remaining Duration**: how long is left; change it when a task will take longer than planned.

**Set all to planned %** fills in the baseline's progress for everything, which you then correct where it differs. **Update Period…** opens the guided update. **Progress › Update Project** by default only moves the status date. Its other choices mark work complete as planned up to the date, or move unstarted work after it (with a Start No Earlier Than constraint; a task with a constraint of its own, such as a deadline, keeps it and does not move); before it changes anything it says how many tasks it will change, and recording progress asks you to confirm. Progress filled in this way (or by Mark on Track) is marked **Progress Assumed** (a column under Tracking) and listed in **Check Schedule** as *Progress not measured* until you type the real figures. When the period is updated, click **Close period**: Datum Plan stores everybody's progress at that date, so the S-curves, the dashboard and the trend reports show what really happened each period.

### Book hours in the timesheet

![The Timesheet: each person's week, a column per day, the planned hours beside the hours booked.](img/timesheet.png)

**Progress › Timesheet** (also in the sidebar, under Progress) shows one week of booked hours: a row per person and task, a column per day, then the week's **Total**, the **Planned** hours from the assignment and what is **Left** (the assignment's planned hours less every hour booked so far). Weeks start the day after your reporting week ends (**Reporting Periods**).

- **Whose week.** Choose one person or **All people** (grouped by person), and the week with **‹ ›**, the date box or **Today**.
- **Which rows.** **Assigned** lists the person's tasks in or near the week, **In progress** only those started and not finished, **All tasks** (one person) every task that can take hours; booking on a task the person is not on asks first and adds them at 0 units, so the task's planned work and dates stay.
- **Type like a spreadsheet.** Arrows, [[Enter]], [[Tab]], [[Delete]] clears the selected days, [[Ctrl+D]] fills down, and a block pasted from a spreadsheet lands on the days from the selected cell. 7.5, 7,5 and 7:30 all mean seven and a half hours. Each edit, paste or fill is one Undo step.
- **Copy Last Week** and **Fill Planned** fill only the empty days. Days over the person's working hours are tinted red (overtime is allowed); days they do not work are shaded. A finished task takes no hours after its actual finish, and an inactive task none.

**Apply to Progress…** turns the hours into progress after a preview of every change. Choose the week shown or everything up to the status date, and how % complete is set: **Hours booked ÷ planned hours** (kept below 100 until you mark the task finished) or **Keep % complete, only record hours**. Each task gets its actual start where its hours begin and its actual work becomes the hours booked. Tick **Actual cost** to cost that work as hours × the person's rate; otherwise the cost rules stay as they are. A task with a protected date is listed but left unless you tick it, and no task is ever finished by the timesheet. **Apply** is one Undo step.

**Export…** writes the weeks you choose as a workbook or CSV, one line per person, task and day (*Person, Task ID, Task name, Date, Hours*), so people without Datum Plan can fill in their hours. **Import…** reads the sheet back, lists the people and tasks it does not know and what it cannot use, and books nothing until you click **Book hours**. In a shared plan the hours merge person by person and task by task. **Manpower** shows the people booked next to those earned, and a report pack can hold a **Timesheet hours** table.

### The Tracking Gantt

![The Tracking Gantt: the plan against the baseline.](img/tracking.png)

1. Each task has two bars: the grey bar underneath is the baseline, the coloured bar is the current plan, solid where the work is done. The label is % complete. A bar that has moved right of its grey bar is late against the baseline.

### Several baselines on the Gantt

A plan keeps up to eleven baselines (Baseline, Baseline 1 to 10: **Set Baseline** asks which). **Gantt Format › Baseline** chooses the one drawn under the bars; below it, **Also show Baseline n** adds up to three more, each a thin stripe in its own colour under the main one, so you see how the plan moved from one re-baseline to the next. Tick it again to take one away. The Tracking Gantt shows them too.

### Milestones

**Milestones** (sidebar) lists every milestone of the plan in one table: its date in each baseline (a column per baseline), its forecast (✓ and the date once achieved), the variance in days against the baseline you **Compare with**, its deadline and the contract date it meets (Contract Register), the float left in working days, the days it **moved** since the last period close, and a status:

- **Late**: the forecast is after the baseline, the deadline or the contract date, or the float is negative.
- **Slipping**: it moved later since the last period close (Progress › Close Period).
- **At risk**: critical, with five days of float or less.
- **On track**, **Achieved** or **Achieved late**.

The figures at the top count them. **All**, **Open**, **Late or slipping** and **Next 6 weeks** choose which show. Below the table, a chart puts each milestone on one time axis: a small diamond per baseline (in that baseline's colour), the forecast as a larger diamond (red when late, green when achieved), a line from the baseline compared with to the forecast, the deadline or contract date as an amber mark and the status date as a blue line. **Trend chart…** shows each milestone's forecast at every period close. Double-click a milestone to show it in the Gantt chart.

### Protected dates and revisions from others

A contract date is a target; the forecast moves with the work. Never hold the forecast with a hard constraint to "protect" a date: protect the date itself.

**Protect a date.** Select the milestone and tick **Protected Date** in Task Information (General tab, beside the deadline), or tick **Protected** beside its contract date in the Contract Register. The protected date is the task's deadline and the contract dates that name it. A lock marks it on the Gantt bar and in the Milestones list. From then on an import, a revision brought in, a bulk edit (a paste or fill), the AI tools and the command line cannot change it; a direct edit asks you to confirm first (Ctrl+Z takes it back).

**When the forecast passes it,** the lock turns red and the overrun is shaded on the Gantt, and the Project Dashboard, Update Period and the change record (Compare Projects) say so in one line, for example "Contract milestone M3: forecast 12 days after the protected date 31-Mar-27, driven by Package A fabrication" (the nearest task with work on the milestone's driving path).

**Bring in a revision.** When a vendor sends a new revision of a package plan, choose **Report › Bring in a Revision** (or **Compare Projects › A revision of this plan from someone else**) and open their file in any format Datum Plan reads. It is compared three ways: the starting point (the revision you last accepted, or the plan as it was opened the first time), your plan and theirs. Every change is listed with its three values: **theirs** (ticked), **ours** (your own changes, kept), and **conflicts**, where both of you changed the same thing differently: choose **Mine** or **Theirs** for each. Changes that would touch a protected date are flagged and not ticked; ticking one asks you to confirm. **Accept the ticked changes** takes them in as one step (Ctrl+Z takes it back). The next revision starts from this one, so what you rejected is not offered again. In a subplan, the master's Update Links preview then shows what the links move. The Progress report lists each revision taken in with the changes accepted.

### Rules of credit and installed quantities

For work measured by steps or quantities, **Progress › Rules of Credit** gives tasks weighted steps, for example cable: pulled 60%, terminated 30%, tested 10%. There are built-in rules (concrete, steel, piping, cable, equipment, documents, software) and you can make your own. Tick the steps in the task's **Steps** tab and the task's physical % complete follows.

You can also type a **Quantity** and an **Installed Quantity** (insert those columns): 50 of 200 m installed is 25% physical progress.

## Reports

### The Dashboard

![The Dashboard.](img/dashboard.png)

The Project Dashboard tells one story, from the top down: where the project is, why, and what comes next. The tabs, **Cards ▾**, **Print / PDF** and **Save as HTML** share the line at the top. Under them are the plan's name and the **data date** with its age ("Data date 04-Dec-26 · 15 days old"); the date turns amber when it is older than a reporting period.

1. **Four main figures.** **Progress**: actual % with a bar against planned % and the difference in points. **Finish**: the forecast finish, its days against the baseline and the baseline date. **Schedule performance**: SPI, with **SPI(t)** and the finish at the current pace (earned schedule) under it. **Cost**: CPI with the estimate at completion (EAC) against the budget (BAC). A plan without costs shows **SPI (progress)**, % complete ÷ planned % at the status date, and no Cost card. Each figure has a chip: **On track**, **Watch** or **Behind**; point at it for its limits (by default SPI and CPI on track from 0.95, watch from 0.85; progress on track within 2 points of plan, watch within 5; the finish on track at or before the baseline, watch up to 10 working days late). **Project › Project Information › Dashboard status** sets this plan's own limits and the near-critical float; they are saved with the plan. The small line under a figure follows it over the closed periods.
2. **The counts:** tasks complete, late, critical, near-critical (total float of 10 working days or less, or the plan's own limit), milestones due in the next 30 days and open risks. Click one to see those tasks in the Gantt chart (a filter you clear with **Filter applied ✕**); open risks opens the Risks view.
3. **The project S-curve** beside **Why**: variance by phase (red is behind, green ahead) and the five unfinished tasks slipping most against the baseline (click one to select it).
4. **What comes next:** cost and earned value, manpower against capacity and the milestone trend; then a two-week look-ahead and the late and critical tasks, each with **View all** to list them all in the Gantt chart.

A card shows only when the plan has data for it: a plan without costs shows no cost cards, and one without resources no manpower. **Cards ▾** chooses the cards yourself (progress per period, progress by phase and the milestones list are there too); a card you turn on without data stays blank, also when printed. The choice is saved with the plan; **Show the cards that have data** goes back to the automatic choice.

On landscape A4 the dashboard prints on two pages: the figures, the S-curve and Why on the first, the charts and lists on the second. **Fit on one page** in Print lays it out denser, three cards a row, on a single page.

### Your own dashboards

![Your own dashboard: the tabs, Edit layout, a number that turns red or green by a rule, and a progress ring.](img/dashboards.png)

Make the dashboard your client or manager wants, as many as you like; they are saved with the plan and always show the plan as it is now.

1. **The tabs.** **Project** is the built-in dashboard. **+ New dashboard** makes a blank one or one from a template: **Client dashboard**, **Weekly progress** or **Vendors and countries**.
2. **Edit layout** shows a frame round every tile. Drag tiles to reorder them; on each tile ✎ changes it, ⤢ sets its width (a quarter to full width) and height (one to four rows), × removes it. **Dashboard ▾** renames, duplicates or deletes the dashboard.
3. **A number** comes from a formula, the same as in Sheets: `=SPI`, `=ProjectFinish`, `=COUNTIF(Tasks[Late],TRUE)` or `=Vendors!B4`. A rule can turn it green or red, for example green when SPI ≥ 1.
4. **A progress ring** shows a percentage (0–100), for example `=PercentComplete`, with a second line such as the planned %.

![Add tile: the kind of tile, its formula and the green or red rule.](img/dashboard-tile.png)

1. **Tile:** Number, Progress ring, Chart, Table, Countries or Text. A **Chart** is one of the plan's charts (S-curve, progress per period, progress by phase, cost and earned value, manpower) or a chart of a sheet range: columns, bars, line, area, doughnut or pie, with the labels in the first column and the series names in the first row. A **Table** is a plan list (milestones, late or critical tasks, starting next period, completed this period) or a sheet range or formula; a column of countries shows their flags. **Countries** counts the flags, for example of `=Resources[Country]`.
2. **Value:** the formula. Besides the task and resource tables you can use `PercentComplete`, `PlannedPercent`, `ProjectFinish`, `BaselineFinish`, `SPI`, `CPI`, `TotalCost`, `TasksLate` and the other names in the Sheets chapter.
3. **Green when:** the rule that colours a number.

**Project-controls tiles.** A **Chart** tile can also show these, worked out by the plan (the same choices are sections in the **Report Builder**):

- **SPI and CPI trend:** SPI, CPI and SPI(t) at each closed period and now, with a shaded band around 1.0 (on plan). Periods closed before this version show SPI and SPI(t) from their progress, without CPI.
- **Critical path trend:** the unfinished critical and near-critical tasks (total float of 10 days or less, or the plan's own limit) at each closed period, and the float of the driving path.
- **Milestone trend:** the forecast finish of the first six milestones at each closed period.
- **Variance by phase:** actual minus planned % for each summary task at the outline level you choose: red bars are behind, green ahead; the days late against the baseline follow the name.
- **Look-ahead strip:** a small Gantt of the next 2 to 6 weeks from the status date, critical tasks in red.
- **Progress heat map:** actual and planned % of the whole plan and each phase at the last period ends, coloured by how far behind.
- **Manpower and capacity:** hours per period by resource, with the hours your resources have as a dashed line.
- **Procurement status**, **Document status**, **Risk matrix** and **Schedule quality** (the Check Schedule score and the failing checks).
- **What changed this period:** since the last closed period, how far the finish moved, the progress made, tasks finished and started, tasks newly late or critical, and the tasks whose finish moved most.

Close a period at each update (**Progress › Close Period**) to build the trends; a tile with nothing to show yet says what to do.

> **Tip:** **Print / PDF** prints the dashboard shown. Make a sheet with the figures you report every week, then point dashboard tiles at it.

### S-curves and earned schedule

![S-Curves with earned schedule.](img/scurve.png)

1. **Earned schedule.** SPI(t) compares when the plan expected today's progress with today: 0.92 means 92% of planned speed. **Earned schedule 23 of 25 days** means the progress made in 25 working days was planned for 23, so the project is 2 days behind, and **Finish at this pace** projects the finish date.

The S-curve is drawn as in a progress report: light bars show the progress planned and achieved in each week or month (left axis; the period that holds the status date shows its actual progress up to that date, labelled "to" the date), and the curves show the cumulative planned and actual progress (right axis, 0 to 100 %). The actual curve follows the progress you stored at each **Close period**. The forecast (dashed) shows from the status date once it leaves the plan's curve. Under the centred title are the data date and the planned and actual % on that date; the legend is below. You can weight progress by duration, cost, hours or physical % complete.

**Format Chart** (in the S-curve's ⋯ menu) sets how every S-curve in the plan looks: **Bars and curves** or **Curves only**, your own title (for example "Weekly S-curve: Planned vs Actual"), the data-date line under it, which bars to show, when to draw the forecast, the legend above or below, smooth curves, the status-date line, slanted dates, and the five colours. **Reset** brings the standard look back, and **Axes and Labels…** opens the Format pane for the axes, labels and legend. The choice is saved with the plan, and pictures and print use it.

**Save as Workbook** (in the ⋯ menu) saves the S-curve as a workbook with a **Weekly** and a **Monthly** sheet. Each holds the figures (period end, planned and actual in the period, planned, actual and forecast cumulative) and a real chart of the spreadsheet program, drawn in your Format colours: bars per period on the left axis, cumulative curves on the right. Change the chart there like any other; the period columns are formulas over the cumulative ones, so a corrected value moves the bars and curves. **Put the Figures on a Sheet** puts the same figures on a sheet of the plan (**S-Curve Weekly** or **S-Curve Monthly**), to check them, use them in formulas or show them on a dashboard; press it again after an update to refresh the figures.

Point at any chart to see the values at that place; right-click it for its menu (Format, Change Chart Type, templates, Copy as Picture, Save as Picture, Datum Plot), and double-click a part (a series, an axis, the legend) to format that part. The ⋯ button at a chart's top right (shown when you point at the chart) has the same commands. **Format Chart** opens the same Format pane as a chart on a sheet: chart type and stacking, legend, text size, data labels, the gap between bars, colours, each series' colour, line width, dashes, markers, smooth lines and trend line, and the axes' bounds, steps, number formats and gridlines. The chart's look is kept with the plan (**Back to the standard look** undoes it), and a saved chart style applies here too. **Copy as Picture** puts a page-wide, sharp picture of it on the clipboard for Word, slides or a workbook. **Save as PNG** saves it as a picture. **Open in Datum Plot** opens a copy of its values in Datum Plot, where you can style the graph for a report or a paper. The copy is saved in **Documents › Datum Plan › To Datum Plot**. It is a one-way copy: what you change in Datum Plot never changes the plan. Charts over time keep their dates, as days from the first date with each row titled by its date.

### The progress report

![The weekly progress report.](img/progress-report.png)

**Progress** in the sidebar makes the weekly or monthly report: the period's figures, what was completed and started, what is late, the look-ahead, and your notes (summary, progress, issues, actions) with photos. Pick a past period from the list to see it again.

### Report Packs

![Report Packs.](img/packs.png)

A **report pack** is what you report every period, in order: key figures, the S-curve, milestones, the Gantt chart, changes, cost, risk, the registers, your own dashboards and sheets. It is saved in the plan by name, so next month it is one click again. Open it from **Report Packs** in the sidebar's Reports section or **Report › Report Packs**. A plan without packs shows the templates: **Monthly progress report**, **Weekly progress report**, **Executive summary**, **Client milestone report**, **Look-ahead pack**, **Risk review**, **Revision report** and **Procurement status**, or an **Empty pack**. Pick one and change anything.

1. **Available:** everything a pack can hold, by group (Summary, Progress, Milestones, Schedule, Changes, Cost and resources, Risk, Registers when their module is on, Your own, Text). Drag an item into the pack, or press **+**.
2. **In this pack:** the items in order. Drag them, or use **↑** and **↓**; **✕** takes one out.
3. **Options** of the item you click, where they apply: a **Slide title**, **Show as** a chart or a table, the **Periods** (weekly or monthly), the **Baseline**, a date range, a **Source** (a saved layout for the Gantt chart, a dashboard, a sheet range such as Sheet1!A1:F20, or a Report Builder report), the text of a heading or text slide, **Status-date line** (on a chart over time: the S-curve, earned value, the SPI and CPI trend, the milestone trend, cash flow, man-hours, funding, the registers' progress and HSE; a dashed line at the status date, labelled with the date, in the files and in the preview; on unless you untick it), **Keep to one slide** (a long table is cut and says how many rows were left out; otherwise it goes on as many slides as it needs), and **Share a slide with the next item** (two per slide).
4. **Preview:** the slides as the file will lay them out. Every figure comes from the same engine as the Dashboard and the printed reports.
5. **Presentation (.pptx)** writes the file (the button follows **Output**: **Presentation (.pptx)**, **Document (.docx)** or **Both**). Charts are real charts you can edit, with their data in the file; tables are real tables; the Gantt chart, the WBS map and the network are sharp pictures. The title page has the project's name, the status date and the logos from **Project › Pictures** (your company's and the client's); every slide has a footer with the page number. Choose a **Look**: Datum blue, black and white, or neutral grey.

**Save** keeps the pack in the plan; **Rename** and **Delete** do what they say, and each is one Undo step. Nothing is sent anywhere: the file is written on your computer.

#### Narrative boxes and documents (.docx)

![A narrative box and its draft through the AI Link.](img/packs-narrative.png)

1. **Narrative box** (in the Text group): your own words, placed anywhere in the pack. The templates already have them where a report has words: an executive summary, progress commentary, look-ahead notes, risks and issues, next steps. Choose its **Topic** and write a line in **What to write here** (a note for you and your assistant; it is not printed).
2. **Text for the period ending …:** type the text (plain paragraphs; a line starting with "- " is a bullet). It is kept with its reporting period (the week or month that holds the status date), and each change is one Undo step. When the next period starts, the box is empty again and last period's text stays with last period; **Copy from …** brings it over if you want to start from it. Save the pack first so the box exists in the plan.
3. **✎ Draft with AI:** Datum Plan never calls an AI service itself. With the **AI Link** on (Home › AI Link), ask your assistant with the request shown: it reads the period's figures, the period result, milestones and protected-date warnings, the change record and accepted revisions, and writes a draft into the box (one Undo step). The box and the slide say **Draft** until you read it and press **Mark as reviewed**. Without the AI Link, **Copy request** gives a ready request with the figures as text to paste into any assistant; paste its answer into the box. Nothing is written unless you ask, and the assistant never exports.
4. **Output › Document (.docx)** writes the same pack as a document: a title page with the project, the status date and the logos, a table of contents (the word processor fills in the page numbers when it updates the field), real Heading 1 and Heading 2 paragraphs, native tables (a long table stays in one piece, its heading row repeated on each page), native charts you can edit with their data in the file, the Gantt chart, WBS map and network as pictures on landscape pages, and page numbers in the footer, in the pack's look. **Both** writes the presentation and the document side by side.

On the command line, `datum-cli pack plan.dplan out.docx --template monthly` writes a document; the extension chooses.

#### Your own templates: company style, placeholders, saved and shared templates

![A pack with a company style, a placeholder and the template gallery.](img/packs-templates.png)

1. **Company style:** once the pack is saved, **Presentation template…** takes your company's own presentation (.pptx or .potx) and **Document template…** its document (.docx or .dotx). The slides go on the company's slide master and layouts: its title slide, its title placeholders, its colours, fonts, background and logo, with the pack's content in the layout's body area. The document takes its styles (Heading 1 and 2, Normal, Title and its table style), theme, page size and margins, header and footer with their logo, and its title page when it has one. The files are kept in the plan, so the pack exports the same on any computer. The preview says what was used, for example "Using your template Example Co.pptx: slide master, 2 layouts, theme fonts, theme colours; no title slide layout, the content layout used"; the **Look** fills in what the template lacks. A file that cannot be read is refused with the reason, and **✕** takes a company style off again. **Chart style** (beside the files) gives the charts the template's look, **Company template** (the default): its theme colours for the series in order, its fonts, and, when the template holds a chart of its own, that chart's series colours, line widths, gridlines and legend position (the preview then lists "chart style"). **Pack look** keeps the **Look**'s colours for the charts.
2. **Placeholders:** type `{Project}`, `{Code}`, `{Client}`, `{Company}`, `{Status date}`, `{Period}`, `{Finish}`, `{Baseline finish}`, `{Variance}`, `{SPI}`, `{CPI}`, `{% complete}`, `{Float}`, `{P80}` and others in any slide title, heading, text item or narrative box, or in the company template's own text (a text box on its master, a document's header). They are filled from the plan when the pack is written, in the plan's date and number formats. `{S-Curve}`, `{Milestones}`, `{Look-ahead}` or any other item's name on a line of its own puts that item there, in the pack's own text and in the company template's: a paragraph of the document's title page, or a text box on one of the presentation's layouts (the item goes where the box is, on the slides on that layout; the preview lists the items placed so). Inside a sentence it stays as typed and is listed. **{ } Insert placeholder** (in the item's options) lists them and puts the one you pick where you are typing. A placeholder nothing fills stays as typed and the preview lists it.
3. **Save as Template** keeps the saved pack as a template for every plan: its items in order, their options, the narrative boxes (where they are and what they are about, never their text), the outputs and the company style. Sources that belong to this plan only (its own layouts, dashboards, sheet ranges and reports, its pictures and dates) are left out. With a shared folder chosen, it asks whether to save in **My templates** or in the shared folder.
4. **Templates** shows the gallery: the built-in templates, **My templates** (✎ renames, ✕ deletes) and **Shared templates**, marked **Shared**. A click starts a new pack in this plan from it; **New ▾** lists them too. The shared folder is any folder you choose in **File › Options › Shared report templates**, such as a network or synced folder; there is no server. Its templates are read-only here (saving one there under the same name asks before it replaces it), and a folder that cannot be reached only shows a short note.

On the command line, `--template` also takes a saved template, by its .dpack file or by its name in your template folder, `--style` adds a company style file and `--charts pack` keeps the pack's look for the charts: `datum-cli pack plan.dplan out.pptx --template "Board pack" --style "Example Co.potx"`.

### Report tab, Report Builder and printing

![The Report tab.](img/report-tab.png)

1. **View Reports:** Dashboard, Progress Report, S-Curves, Manpower, **Report Builder** (your own report from ready-made sections, with templates such as weekly management, monthly client, schedule health and cost) and **Reports** (ready-made reports).
2. **Risk & Delay:** **Risks**, **Schedule Risk**, **Delay Analysis**, **Milestone Trend** and **Issues** (see *Issues raised by thresholds*).
3. **Portfolio:** **Portfolio**, **Compare Projects** and **Bring in a Revision**.
4. **Cost:** **Budget** (see *Budget, budget changes and funding*).
5. **Report Packs:** opens **Report Packs** (below); its **▾** lists the plan's packs, and one click exports a pack in its outputs: a presentation (.pptx), a document (.docx) or both.
6. **Export:** **Print / PDF**, **Export** (other file formats), **Page Setup** and **Copy Picture**.

![File › Print.](img/print.png)

1. **Save as PDF** writes exactly the pages you see to a file you name, at the paper size and orientation you chose, with nothing added by Windows (no date, window title or web address). **Print…** opens the print window to choose a printer.
2. **Settings.** What to print, page range, paper and orientation, and **Page Setup**: scaling (or **Fit to** pages wide), margins, **Header & footer**, legend and view options.
3. **Preview.** Exactly the pages that will print. It prints the view you had open: Gantt chart, Tracking Gantt, Network Diagram, Calendar, the resource views, Dashboard, reports, Schedule Risk, Look-ahead or Manpower.

**Header & footer** keeps it simple:

- **Pictures at the top, on every page:** on the left, in the centre and on the right, as many as you like side by side (**+ Logo ▾** a logo from the plan's pictures, below; **+ Picture…** any picture file; **+ Company logo** uses the one in **File › Options**). Each picture has its own size slider; ← and → move it along the row or to the next place, and × takes it out. The header grows to fit the tallest picture.
- **Title** (the plan's name unless you type another), a **Subtitle**, for example "Revision B · Issued for review", and the **Title size**. With pictures in the centre, the title and subtitle sit under them.
- **At the bottom of each page**, only what you tick: the printed date (and time), the page number, the status date, the company name, a revision and your own text, such as "Confidential".

Nothing else is printed: no program name and no web address. **Advanced** gives the three boxes with codes such as &[Page] for exact control.

The **legend** lists only what the pages show: tasks, critical tasks, progress, milestones, summaries, subplans, baselines, deadlines, links and the status date, with the project's name, start, finish and status date beside them. Bars print with their baseline and deadline, as on screen.

**Text** (Page Setup) sets the size of the table's text in points on paper and shows the size it really prints at. Rows grow with their text, and the timescale and bar labels grow with it. Columns are as wide as their text, so the chart gets the rest of the page. With **Fit to** pages wide the text keeps its size: long task names wrap onto up to three lines before the page is shrunk. Tick **Wrap long text in every column** to wrap any long cell (predecessors, resources, notes, your own text columns) onto up to three lines, and headings that are wider than their column onto two; this is the way to keep columns at their on-screen width without cutting text off. You can also give sizes by row type (top summaries, other summaries, tasks, milestones) and to rows you choose: select them in the task sheet, then type their size under **Rows you choose**.

With **Fit to** pages wide, **Chart share of the width** keeps at least a quarter, 40 %, half or 60 % of the page for the chart, and **View › Name and dates only** prints just the task names, starts and finishes beside the chart. When only one or two rows would be left for the last page, the pages shrink a little to take them.

Dashboards and reports print on real pages, and the preview shows them exactly: the header and footer on every page, page numbers, charts drawn whole at the paper's size, a block (a chart, a card, a table row) never cut across two pages and a heading never left alone at the foot of a page; a table that runs onto the next page repeats its header row, and empty note sections are left out. They always print in light colours, also in the dark theme. **Adjust to** scales the report; **Fit on** *n* page(s) (or **Fit on one page**) makes it just small enough to take that many pages. When a sheet is printed, Print names the sheet and shows only the sheet's own page setup; a sheet prints without gridlines unless you tick **Gridlines**, and a chart on it is kept whole on the page.

A master plan prints its subplans as on screen: expand a subplan in the Gantt and it prints expanded. **Subplans** (under What to print) can instead print them one row each, with all their tasks, or leave them out.

### Pictures and logos

A plan keeps its own pictures: the logos of the client, your company, the main contractor, consultants, vendors and sub-vendors, and any other image. They are saved inside the .dplan file, so a plan sent to someone else prints with the same logos.

- **Project › Pictures** (or the **Logos** step of **Project Setup**) lists them. **+ Client logo…**, **+ Our company logo…**, **+ Vendor logo…**, **+ Sub-vendor logo…** and **+ Other picture…** add one; each row has its party, a name you can change and **×** to remove it.
- **In the print header:** **+ Logo ▾** in **Header & footer** puts any of them on the left, in the centre or on the right.
- **On a dashboard:** a **Picture** tile shows one of them.
- **On a sheet:** **Picture ▾** places one at the selected cell. Drag it to move it from cell to cell, drag its corner to resize it, and press [[Delete]] to take it off. It prints with the sheet and goes into an exported .xlsx workbook.

Removing a picture from the plan also takes it off the sheets that use it.

### The Network Diagram

![The Network Diagram.](img/network.png)

**Network** shows each task as a box joined to the next by its links, with a legend, zoom, a mini-map and options for the boxes (compact, standard, detailed), summaries and WBS bands. Critical tasks are red. It prints across as many pages as needed.

### The time-scaled logic diagram

**Logic** (beside Network in the sidebar, or **View › Time-scaled Logic**) draws the network on the timescale: each task is a bar at its dates with its ID and name above it, and the links run between the bars. Tasks share a line when their dates allow, and a task stays on the line of the task that drives it, so each chain of work reads from left to right. Critical work and its links are red; links that do not drive their successor are dashed. **Bands by phase** gives each top-level phase its own band (or choose **One band**); **Months**, **Weeks** and **Days** set the scale, and the lines are packed again so names never run into each other. The green line is the status date. Double-click a bar to show the task in the Gantt chart. For a large plan: **Fit** shows the whole plan across the window, **−** and **+** (or [[Ctrl]] + mouse wheel, about the pointer) zoom in and out, dragging the background moves the view, and the date ruler stays at the top as you scroll down. Zoomed far out, names are left off so the shape of the plan fits; point at a bar for its name and dates. **File › Print** prints it at the paper width.

### The WBS map

![The WBS map.](img/wbsmap.png)

**WBS Map** (in the sidebar's Plan section, or **View › Gantt Chart ▾ › WBS Map**) draws the plan's outline as a tree of boxes: the plan at the top, its phases and work packages under it, and every box a real task, so a change on the map is a change to the plan. It is not part of the network: it shows what the work is, not the order it is done in. **Top-down** spreads the top levels across and lists the deeper ones under their summary; **Left to right** puts each level in a column. Each box shows the task's name and one line you choose: **Dates**, **% Complete**, **Cost**, **Duration** or **Man-hours**. Summary boxes add up what is under them (point at a box for its duration, % complete, cost, man-hours and status), and the bar along the bottom shows its % complete. Colour the boxes by **Status**, **Critical**, **Package** or an activity code.

- **Fold and unfold.** **1**, **2**, **3** and **All** set how many levels are open; **+** and **−** on a box fold or unfold its branch, and a folded box shows how many tasks are under it. A big plan opens at two levels, and at most a few thousand boxes are drawn at once: unfold a branch, or right-click › **Focus on This Branch**, to go deeper. **Fit**, **−** and **+** (or [[Ctrl]] + mouse wheel) zoom; drag the background to move the view. **Find a task** unfolds the branches with a match and marks it. The Gantt's filter applies here too.
- **Edit on the map.** Click a box, then [[Tab]] adds a child task, [[Enter]] the next task, [[F2]] renames, [[Delete]] removes the branch (it asks first when there are tasks under it), and the arrow keys move from box to box. Drag a box onto another: dropped on its middle, the branch goes under it; on its edges, before or after it. Each edit is one Undo step, and protected dates stay protected.
- **Coverage.** **Coverage** lists summaries with no work under them (only milestones, or only inactive tasks) and work that is not under a package at the level you choose (**Packages at level**); flagged boxes have an amber corner. Click a finding to show it on the map.
- Right-click a box for **Show in Gantt** and **Show in Network**. **File › Print** prints the map on one page as a picture of the scope.

### The time-location view

For work along a route (a pipeline, a road, a piping run), **Location** in the sidebar (or **View › Time-Location**) puts the chainage across and time down. Add the **Chainage From** and **Chainage To** columns and type where each task starts and ends along the route, as a number (12.5) or in station form (12+500 is 12.5 and 12+50 is 12.05: kilometres + metres). A crew moving along the route (clearing, stringing, welding, lowering-in) is a sloped line from where it starts at its start to where it ends at its finish; work in one place (a crossing, a station) has only Chainage From and is a vertical bar. Lines that come close show crews running into each other. Critical work is red and the green line is the status date. Type the unit (km, m, mi) beside the scale; tasks without a chainage are left out and counted below the drawing. Double-click a line to show the task in the Gantt chart; **File › Print** prints it at the paper width.

### Line of balance and takt planning

For repetitive work (the floors of a building, the units of a housing scheme, the zones of a plant), the time-location view has a second mode. **Chainage / Locations** at the top of the view switches between the route (as above) and the **line of balance**: the locations up the side, time along the bottom, and a flow line for each trade (crew) through each location's start and finish. **Schedule › Line of Balance** opens it directly.

![The line of balance: a line per trade through the levels, planned solid and forecast dashed, today's line, and the warnings beside the chart.](img/lob.png)

1. **Locations.** **Schedule › Locations** holds the location breakdown: a tree such as Site › Block A › Level 1 › Zone 1a. **Add Location** adds one at the top and **Add Under** one under the chosen row; the arrows move a location up or down, under the one above or up a level, and × deletes it with what is under it. Each location may have a quantity and unit (450 m², 12 units) for the rates, and a chainage for the route view. Choose a location and click **Put Selected Tasks Here** for the tasks selected in the task sheet; tasks under a summary with a location take it, and the **Location** column shows and sets it (type the name, or the path such as Block A › Level 2). A plan that already codes its floors or zones needs no retyping: **Use an activity code as locations** makes a location for each value of the code and puts each task with a value in it.
2. **Lines.** **Level** picks the level of the breakdown drawn (levels, or the zones under them; Automatic is the level most tasks are on), and **Lines by** groups the tasks into trades: by an activity code (a code named Trade or Crew is chosen by itself), by resource or by WBS (each summary a trade). A line goes up through the locations in the order the trade works them: from a location's start at its bottom to its finish at its top. It is solid where the work was planned (the baseline, when the tasks have one) and dashed as it is now (actual dates and the forecast). The red line is today and the green one the status date; hover a line for its location, dates and tasks, double-click it to show the task in the Gantt chart. At most 40 lines are drawn (those with the most tasks) and the legend says how many tasks have no location.
3. **Warnings.** Beside the chart, and marked on it: a trade that **catches up** with the one ahead (it starts in a location before the one ahead has left it), or **passes** it; a buffer under **Min. buffer** (working days between the two trades in a location); two trades in one location at once when **One trade per location** is ticked; and a crew that **leaves** for longer than **Max. gap** (working days between two of its locations). Each gives the location and the date, and how many locations show it. Click a warning to select its tasks; double-click to show them in the Gantt chart.
4. **Rates.** The table under the chart gives each trade's production rate: the quantity (or the number of locations) per working day as planned, as now, and as achieved to the status date. Type another rate in **What if the rate were** to see the trade's new finish, and whether it would then catch up with the trade ahead; nothing changes in the plan.

![The Takt Planner: the zones, the train of trades and the takt grid.](img/takt.png)

**Schedule › Takt Planner** plans repetitive work as a train: the same trades, one after the other, through takt zones, each taking a whole number of takts (a takt is a fixed number of working days).

1. Choose the **takt zones** (locations, in order), the **Takt time** in working days and the **Start**.
2. List the trades of **the train** in order, each with its **Takts**, **Crew** (people), **Resource** and **Buffer takts** after it. The **takt grid** shows each zone against each takt period, coloured by trade, with the buffers hatched, and the finish.
3. **Generate** writes a task for each trade and zone under a summary for the train and one for each trade, with the Trade code, the location and the crew set, and links: each trade goes through the zones in order, and the next trade starts in a zone after this one (plus its buffer takts, as a lag). It is one **Undo** step. Changing the train later and clicking **Update** changes the same tasks (matched by train, trade and zone): nothing is duplicated, tasks for removed trades or zones go, and work under way keeps its actuals (a started task the train no longer has stays under the train). **Remove Train** keeps the tasks as ordinary tasks.

The settings are kept in the plan. The sheets read the breakdown as the **Locations** table (`=Locations[Tasks]`), a report pack can hold the **Line of balance** (the chart and its warnings), an AI assistant can list the locations, read the line of balance and generate a train (`list_locations`, `line_of_balance`, `generate_takt`), and the command line gives both (`datum-cli lob`, `datum-cli takt`). XML and XER files have no place for locations: they are kept in the .dplan only, and the export says so.

### The 4D link with Datum Layout

**Schedule › 4D Link** links the tasks to the objects of a plant model made in Datum Layout (equipment, lines and the valves and fittings on them, steel, racks, decks, stairs), so the model can be played through the build sequence: on any date each object is not started, in progress, complete, there for a while (temporary) or taken away. The plan keeps the model's objects, so the links and checks work without the file.

![4D Link: the model, the objects with the task that builds each, the rules and the 4D file.](img/link4d.png)

1. **The model.** **Choose Model…** picks a Datum Layout model (`.dlayout`); its name, file and counts are shown at the top. **Re-read** reads it again after it changed and says what was added, removed or renamed. **Save Sample Model** writes the example plant (Datum Layout's *Pump suction and discharge*) to try it with.
2. **Objects.** Filter by kind, area, linked or not, or a tag or line number. Select tasks in the task sheet *before* opening 4D Link, tick objects and click **Link to Selected Tasks**, with a role: **Build** (it appears when the task finishes), **Temporary** (there from the task's start to its finish: scaffolding, a temporary pipe) or **Remove** (taken away when it finishes). **Set Role** and **Unlink** change links made by hand.
3. **Task, role and how** each object was linked: by hand, by hand but found by its tag (a fresh copy of the model has new uids; the type, kind and tag still find it), or by a rule.
4. **Rules** link many objects at once. Each rule has patterns for the **kind** (or type), **area** (or unit), **tag** and **line number**, with `*` for any text, `?` for one character and commas between alternatives (`strainer, gate, check`; `P-1*`; `*-1001-*`), a task (**Add Rule** uses the task selected in the task sheet) and a role. The rules are read from the top and the first that matches an object links it; a link made by hand wins. **Checks** lists objects linked to no task, tasks that should have objects and have none (those with an activity code such as `Trade=Piping`, or under the summaries chosen), links whose object has gone from the model, objects in two tasks at once with different roles, and rules that match nothing; **Show Its Tasks** selects them in the Gantt chart.
5. **Export 4D File** writes `<plan>.d4d.json`, the file Datum Layout reads to colour the model by date (the format is in `docs/formats/4d-link.md`). Tick **Write the 4D file on save and Update Period** to keep it up to date beside the plan.

![The preview: the date slider, counts by state, by area and kind, and the tasks in progress that day.](img/link4d-preview.png)

**Preview** shows the model without 3D: choose **Now** (actual dates and the forecast) or **Planned** (the baseline), then move the slider (each step a day on which a linked task starts or finishes), step a day (‹ ›) or a week (« »), or **Play**.

1. **Now / Planned.**
2. **The date slider.**
3. **The counts** of objects not started, in progress, complete, temporary and removed that day, and below them by area and kind.
4. **In progress** that day: each task with its objects and its %; double-click one to show it in the Gantt chart.

Every change is one **Undo** step. The sheets read the objects as the **Model4D** table (`=COUNTIF(Model4D[State],"complete")`), a report pack can hold **4D progress** (the objects by state per area on the status date, and the checks), an AI assistant can list the objects, run the checks and add a rule (`list_model_objects`, `link_4d_check`, `add_4d_rule`), and `datum-cli link4d` does it from the command line.

### Two examples to learn from

**File › New** has two example plans, each with a note on its views (as the tutorial; Help › Tutorial Notes turns them on and off):

- **Building fit-out: takt and line of balance.** A four-storey building (Building › Level 1–4 › Zones 1A to 4B) planned by the Takt Planner as a train of five trades with a buffer takt after the services, a baseline, and four weeks of progress. The partitions on zone 2A are slow and the services crew started there anyway, so **Schedule › Line of Balance** warns that *MEP first fix catches up with Partitions at Zone 2A*. Try **What if the rate were** for Partitions, then change the takt time in **Schedule › Takt Planner** and **Update**: the same tasks change and the work done keeps its dates.
- **Plant construction: 4D.** The construction of Datum Layout's example plant *Pump suction and discharge*: foundations, the tank and pumps, each line, the valves, hydrotest and commissioning, linked to the model by rules on kind and line number (and the tank by hand). **Schedule › 4D Link** shows every object linked, one task under Mechanical with no objects (as the settings ask to list), the preview on the status date, and **Export 4D File**. **Save Sample Model** writes the model beside the plan; a fresh copy of the example from Datum Layout links the same, by kind, line number and tag.

`docs/examples/4d-and-takt.md` in the project on GitHub walks through both step by step.

## Risk and the weeks ahead

### The Risk Register

![The Risk Register: the Delay (days) column.](img/risks.png)

**Risks** lists threats and opportunities with their probability and impact (1 to 5); the score is their product, coloured green, amber or red, and the matrix on the right shows where they sit. Link a risk to tasks in the task's **Risks** tab.

1. **Delay (days)** is how many working days the risk adds to each linked task if it happens (an opportunity takes them off). Schedule Risk uses it.

### Issues raised by thresholds

![The Issues view: the register, each issue against its rule's limit, and what a check would do.](img/issues.png)

**Report › Issues** (also in the sidebar, under **Risk & quality**) is the plan's **issues register**, fed by **threshold rules**. A rule watches a figure the plan already works out and raises an issue when it passes a limit you set:

| Rule | Raises an issue when | On at first |
| --- | --- | --- |
| Total float | an unfinished task's total float is below the limit (0 days: negative float; a higher limit for near-critical work) | Yes |
| Finish slip against baseline | an unfinished task finishes later than its baseline by more than the limit (working days) | No |
| Protected date at risk | a milestone's forecast passes its protected (contract) date | Yes |
| Milestone slip | an unfinished milestone is forecast later than its baseline by more than the limit (5 days) | Yes |
| SPI, CPI | the scope's schedule or cost performance index is below the limit (0.90) | SPI yes, CPI no |
| Forecast over budget | a budget account's forecast at completion passes its current budget | Yes |
| Funding shortfall | the forecast spend passes the funds available in some period | Yes |
| Document overdue | a document is not sent, or kept in review, past its date | No |
| Order late for its need date | an order is forecast to arrive after the plan needs it | No |
| HSE incident rate | the TRIR of the last 12 months is over the limit | No |
| Health score, Health check failing | the schedule's health score is below the limit, or a check fails its own limit | No |
| No progress past its start | a task with no progress was to start (its baseline start) before the status date | No |

1. **The key figures.** Open issues, those of high severity, those past their due date, the breaches the rules find now, and what a check now would do (new / cleared).
2. **The register.** Each issue with its number (IS-001…), title, the rule that raised it (or *Added by hand*) and its subject: click the subject to go to the task in the Gantt chart. **Raised / limit** is the measure when the issue was raised against the rule's limit; **Now** is the measure now while the rule still finds the breach. Filter by status (open and in progress by default), severity and owner.
3. **Cleared by the plan.** When the plan no longer breaks the rule, the issue says so with the date and is resolved; closing it stays your decision.

**Rules.** Switch each rule on or off and set its comparison (<, ≤, >, ≥), limit, scope (the whole plan, a WBS branch, and the tasks passing a filter you name), severity and owner. Each rule shows how many breaches it finds now, on or off, so you see what a limit would raise before you switch it on. **Add Rule…** makes one of your own from a metric, for example near-critical float under 10 days with Low severity.

**Check Now…** shows what a check at the status date would do first: **N new, M cleared, K back**. **Raise Issues** makes it, as one Undo step. A new breach raises an **Open** issue with its owner and a due date (7 days for High, 14 for Medium, 28 for Low); a breach the plan has cleared marks its issue **Cleared by the plan**; a breach that comes back reopens the **same** issue with a note: each breach is kept by its rule and subject, so checking again never makes a second issue. **Update Period** checks the thresholds at its **Thresholds** step. **New Issue…** adds one by hand. **Notes** holds each issue's history: add actions and decisions, and move it to **In progress**, **Resolved** or **Closed**; notes and status steps are only ever added, never rewritten.

**Export…** writes the register as a workbook or CSV. Report packs can hold **Open issues** and **Issues raised and cleared this period**; a dashboard can show **Open issues by severity**; in Sheets, `Issues[…]` holds the register (`=COUNTIFS(Issues[Severity],"High",Issues[Status],"Open")`). In a shared plan issues merge issue by issue: one added on both sides is kept twice, never lost. AI assistants can list the issues, preview a check, add an issue and add notes; closing an issue stays with you.

### Schedule Risk

![Schedule Risk.](img/risk.png)

**Sched. Risk** runs the plan many times (1,000 by default). In each run every unfinished task takes a duration between its optimistic and pessimistic duration, and each open risk happens with its probability (1 = 10%, 2 = 30%, 3 = 50%, 4 = 70%, 5 = 90%).

1. **The answer:** the chance of finishing by the planned date, the **P50** date (as likely early as late), **P80** (8 in 10 runs finish by then; a common date to commit to), **P90**, and the cost at P50 and P80.
2. **Finish dates:** how many runs finished on each day, and the cumulative curve.
3. **What drives the finish:** the tasks whose duration moves the finish most. Shorten or de-risk these first.

Give tasks their own range with the **Optimistic Duration** and **Pessimistic Duration** columns; tasks without them use the default range (−10% to +25%). The same plan and settings always give the same answer, and the last run is kept with the plan.

4. **Draw:** triangular (the planned duration is the most likely) or uniform (any value in the range is as likely).
5. **Move together:** tasks that rise and fall together (the same crew, the same weather) can be correlated, all of them or those that share a value of an activity code, with a strength from 0 to 0.99. Correlated tasks widen the range of the finish.
6. **Targets and joint confidence:** set a target date and a target cost (or leave them empty for the plan's). The answer gives the chance of meeting both in the same run, and the scatter shows each run's finish against its cost: the shaded box holds the runs that meet both.

In the **Risk Register**, link each risk to the tasks it would delay with **Link tasks…** (or from a task's details pane, Risks tab); the probability × impact matrix shows each open risk in its cell. A risk can have its own **Chance %** (instead of the 1–5 score) and a **Range** for its delay (least and most days): Schedule Risk draws the delay from that range, most likely the Delay.

**Branches.** Some risks bring work of their own: a failed weld test means repair and a re-test. Click **Branch…** on the risk and list those activities (each with its days, an optional least–most range and a cost), the task they follow, and the task they hold up (or every task that follows it). In the runs where the risk happens, Schedule Risk puts the activities in, one after another; in the others they are left out. **Risks in the analysis** then shows how often each risk happened and how many calendar days later its runs finished on average than the runs without it.

**Weather.** Outdoor work loses days to rain, wind or cold, more in some months than others. In **Project › Change Working Time**, give the calendar of that work (an *Outdoor* calendar, say) a **Weather** row: the share of its working days lost in each month, such as 20 % in January and 5 % in July. The plan's dates stay as they are; in each Schedule Risk run every working day on that calendar is lost with its month's chance, so the tasks on it slip by season. The notes under the results give the working days lost per run on average.

### Critical Chain

Critical chain plans with honest, unpadded estimates and pools the safety where it protects the finish. Use it when tasks are usually padded and the padding gets used up anyway.

1. **Two estimates per task.** Each task has a **Safe Duration** (with the usual padding: the plan as you have it) and a **Focused Duration** (no padding, about even odds). Show both from **Add New Column ▾ › Schedule**. You don't have to type focused durations: turning critical chain on sets them to a share of the safe ones (half by default), and keeps any you typed.
2. **Turn it on.** **Schedule › Critical Chain**, then **Turn On**. The plan runs on the focused durations, people are levelled, and the **critical chain** is found: the longest chain of tasks counting both the links and who waits for whom (a task waiting for a person busy on another task is on the chain even with no link). The chain shows in red.
3. **Buffers.** The safety taken out of the tasks is pooled into buffers, which are tasks of the plan with amber bars. The **Project Buffer** sits at the end of the critical chain; its end is the **finish to promise**. Every other chain that ends on its own (a phase held by a Start No Earlier Than date, say) gets a **Phase Buffer**, and a **Feeding Buffer** sits wherever another chain joins a chain, so a delay there does not reach it. A chain that ends with a milestone (a design review, the handover) gets its buffer before the milestone, so the milestone shows the date to promise.
   - **Buffer size:** half of the safety the chain gave up; the root of the sum of the squares, for long chains; a share of the chain's length; or, for the project buffer, from the risk analysis (the finish at 50, 80 or 90 % less the focused finish). **Smallest buffer** sets a floor in days.
   - **Start feeding chains as late as their buffers allow** (on by default): work off the chain starts just in time, unless that would put a person on two tasks at once.
   - **Milestone buffers:** one before each milestone on a chain, sized from the work since the one before, so each phase gate has a date that holds.
   - **Resource buffers:** an alert a few working days before a person joins a chain, so they finish other work first. The **Buffers** view lists them under **Resource alerts**.
   - Anything left unprotected (a milestone with nothing before it, a chain with no safety), and any phase buffer that runs past the start of the next phase held by a date, is listed under **Check** in the dialog and the **Buffers** view.
4. **Track the buffers.** Enter progress as usual, then **Schedule › Buffer Status** (or **Update Buffer Status** in the dialog) on the status date. Each buffer gives up what its chain has used, so the dates it protects hold until it runs out; the used part of a buffer bar turns red.
5. **The fever chart.** **Schedule › Fever Chart** (the **Buffers** view in the sidebar) plots each buffer's use against how much of its chain is done, one point per reading. **Green:** on track. **Yellow:** watch, and plan how to recover. **Red:** act now. The table lists every buffer, what it protects, its size, how much is used and its zone.
6. **Finish date odds.** With critical chain on, **Schedule Risk** runs each task between its focused and safe durations (unless it has its own range) and leaves the buffers out, so it tells you how likely the finish to promise is.

**Rebuild Buffers** in the dialog finds the chains again after the plan changes. **Turn Off** removes the buffers and gives every task its safe duration back; the focused durations are kept for next time. Columns for the task sheet (**Add New Column ▾ › Schedule**): Critical Chain, Buffer Type, Buffer Size, Buffer Used, Buffer Used (days), Chain Complete and Buffer Zone. Saved as Project XML, the plan keeps its safe and focused durations and its buffers, and opens again with critical chain on.

### Delay analysis

**Report › Delay Analysis** measures delay on the data the plan holds. The top lists what the plan has (tasks with a baseline, tasks started, closed periods) and each method with what it needs: a method runs when the data is there. The figures measure what moved; they do not say who is responsible.

1. **As-planned v as-built** compares each task's baseline dates and duration with its actual dates (marked A) or its forecast, in working days, and shows the planned finish, the finish now and the delay between them. The chart shows the critical tasks finishing late. Show only the late tasks, the critical ones or all.
2. **Windows** looks at the time between closed periods: how far the project finish moved in each window and in total, the progress made, and the tasks that slipped most, the ones critical at the window's start first. Close a period at each update (Progress › Close Period) and write what happened in its comment: it shows as the window's notes.
3. **Delay events** records what happened: each event's name, the date it arose, a description (the facts, and the letters, minutes or diary entries behind them) and what it added to the plan: extra days on a task (**+ Extension**), a task that could not start before a date (**+ Hold**), or new activities between tasks (**+ New activity**, a fragnet). Untick an event to leave it out. **Add to plan** puts its new activities into the plan.
4. **Time impact** adds the events to a copy of today's plan, one after another in the order they arose, and shows each one's effect on the finish and the total.
5. **Impacted as-planned** rebuilds the plan as agreed (baseline durations, no progress) and adds the events to it. It says how close the rebuilt plan comes to the baseline finish.
6. **Collapsed as-built** rebuilds the plan as built from the actual dates, then takes the events out, latest first: each event's effect is the finish it saves. It says how close the rebuilt plan comes to today's finish.
7. **Export…** saves the analysis as a workbook, with a sheet for each method.

Each method says which plan it ran on. Effects are measured with the earlier events already in place, so effects that overlap are not counted twice. The analyses never change the plan.

### The look-ahead and the constraint log

![The Look-ahead.](img/lookahead.png)

1. **The coming work:** the unfinished tasks in the next 2, 3, 4 or 6 weeks from the status date, with their bars. **Ready** means nothing in the log holds the task up; **open** or **overdue** means something does.
2. **The constraint log:** what each task needs before it can start: material, drawings or information, a permit, access, labour, equipment or previous work, with an owner, a need-by date and a status (Open or Cleared). Click a task in the table, then **+ Add constraint**.

Go through the look-ahead with your team every week: clear what is open, chase what is overdue.

### The Task Board

**Board** (sidebar) shows the plan's tasks as cards in four columns: **Not started**, **In progress**, **Blocked** and **Done**. Each card has the task's ID and name, a red edge when it is critical, its total float in days (green, amber at zero, red when negative), a progress bar, its steps done (☑ 2/5), the people on it, its finish (red when late) and the vendor documents and orders it waits for (red when they are late for it).

1. **Drag a card** to another column. To **In progress**: its actual start is the status date (or today). To **Done**: its actual finish, and 100 %. Back to **Not started**: its actuals are cleared. To **Blocked**: say why; the reason shows on the card until it moves on. Every move is one Undo step ([[Ctrl+Z]]).
2. A task waiting for a vendor document or an order that is late for it is **blocked by itself**, with what it waits for ("Waits for V-001 (Under review)"): link the documents and orders to the task that needs them in their registers.
3. **Columns** by status, or by any field: the people, the person responsible, priority, an activity code or a field of your own. Dropping a card in a column gives the task that value (assigns the person, sets the code).
4. **Lanes** split the board into swimlanes by a field or by **Phase** (the top-level summary).
5. **Look-ahead** keeps the work starting in the next 1 to 12 weeks, what is under way and what finished in the last two weeks: the board for the weekly meeting.
6. **WIP limits…** sets the most cards a column should hold; a column over its limit turns red with its count (15 / 12).
7. **Documents** and **Orders** (with those modules on) put the Document Register and the Procurement Register on the same board. A document dragged to **With the client** logs its next submission (the next revision, its purpose, the next transmittal number); to **Final** or **To resubmit**, its return with the register's code. An order dragged to a later column records the milestones up to it on the day.
8. **Print A3…** opens File › Print on A3 landscape with the plan's header and footer; the plan's own paper comes back when you close Print.

Double-click a card to select the task in the Gantt chart (or open the register for a document or an order).

### Workload

**Workload** (sidebar) puts the people against the weeks (or months), grouped by trade. Each cell is the hours a person is booked against the hours they can work there (their calendar and maximum units): white when free, light to darker blue as it fills, red when over capacity. A trade's row adds up its people, and **Peak** is a person's highest share of capacity in any period.

1. **Hours booked**, **% of capacity** or **Hours free**: what the cells show. **Weeks** or **Months**.
2. **Only people over capacity** keeps just those who need help; the figures at the top count them and the hours booked and free.
3. Open a person (▸) to see the tasks that make up their hours, week by week.
4. **Drag a task onto another person's row**: the task goes to them, at the same units (added to theirs when they are on it already). **Drag it to a later week of the same person**: it starts no earlier than that week. Each move is one Undo step ([[Ctrl+Z]]).

Double-click a task to show it in the Gantt chart. For the plan's own way of solving over-allocation, use **Resource › Level** with its preview.

### Manpower

![Manpower by trade.](img/manpower.png)

1. Choose **All trades** or one trade. The grey bars are the people planned per week (or month), the blue bars the people's work done (earned from progress), and the dashed line the forecast for the rest.

**By package and discipline** (at the top of the page) gives the man-hours of a whole project: in a master, each subplan is a package (open or not, read from its file) and the master itself is one too; a plan on its own is one package. A resource's **Group** is its discipline. Set a baseline first: planned hours are each task's baseline work spread over its baseline dates.

![Man-hours by package and discipline.](img/manpower-package.png)

1. **Package** and **Discipline** pick what the charts and the period table show: all of it, one package, one discipline, or one discipline in one package.
2. **Hours** or **People**. People = hours ÷ one person's hours in the period; set **A person works … h a week** to your working week (for example 48 h for six days of eight hours). Kept on this computer.
3. **Workbook** saves it all: a Summary (planned, earned and % earned per discipline and package), Monthly and Weekly sheets (totals, cumulative, people and each discipline's planned hours, with a histogram and cumulative curves), By package and a Detail sheet (one row per package, discipline and period) for pivot tables.
The first chart compares planned and earned hours per week or month, with the cumulative curves; the second is the histogram of planned hours by discipline. Under them, a table gives planned, earned and % earned per discipline and package, with totals (click a discipline to see it alone), and then the figures per period. Earned is planned hours × the progress made in each period, up to the status date: it measures progress in hours, not hours booked on timesheets.

## Sheets: your own reports and dashboards

![A sheet used as a weekly report: the formula bar, plan numbers by name, a live milestone list and vendors with their flags.](img/sheets.png)

Open **Sheets** in the sidebar. A sheet is a spreadsheet saved inside your plan file. It works like any spreadsheet and reads the plan directly, so the numbers you used to copy from the schedule into a separate workbook are always up to date. Add a tab with **+**. Double-click a tab to rename it; right-click it to insert, delete, move or copy it, give it a colour (shown as a stripe under its name), or hide and unhide it; drag a tab to move it. When the tabs don't fit, **‹ ›** scroll them and **≡** lists every sheet.

A plan with no sheets yet offers **starter sheets**, each built from the plan with live formulas: **Weekly report** (key figures at the status date, what finished this week, what starts next week, what is late), **Procurement tracker** (orders, their vendor, the date each is needed on site from its task's start, days late; with a Procurement Register it lists the register's orders), **Cost report** (budget, earned value, CPI, SPI, estimate at completion, cost by top-level task) and **3-week look-ahead** (unfinished work in the next three weeks with a mark in each week it runs). **Bring in a workbook** and **Blank sheet** are there too.

1. **Plan Data ▾.** On Home (and on Sheet Format › Insert), the button opens **Plan Data** for any live list; its arrow puts a ready-made one at the selected cell: **Project facts** (start, finish, status date, % complete, SPI, CPI and task counts), **Milestones**, **Critical**, **Late**, **Next 4 weeks**, **In progress**, **Resources**, **Task value…** (one value of one task: its finish, % complete…) or **Custom list…**. They all stay live, and a list comes out as a table with filter buttons that follow it as it grows. A list names its columns (`HSTACK(Tasks[Name],Tasks[Finish])`), so it is easy to read and edit. In Project facts a figure that is not set says why, in grey (*— not set*, *— no baseline*). Cells that read the plan have a thin blue line along their left edge, over the whole range their result fills. **AutoSum** ([[Alt+=]]; the arrow offers Average, Count, Max and Min) is on Home › Editing, **Function** on Sheet Format › Insert.
   The **formula bar** shows the cell in the **Name Box**; its **▾** lists the defined names (go to their cells) and the plan's tables (start a formula with one). **✕** and **✓** cancel or enter what you type, **ƒx** finds a function, and **⌄** makes the bar three lines tall. While you drag out a selection the Name Box shows its size (**3R × 2C**). While you type a formula, each reference has the colour of its box on the grid. The **status bar** shows the **Average**, **Count** and **Sum** of the selected cells; click them to choose Min, Max or Numerical count too.
2. **Plan numbers by name.** `=ProjectFinish`, `=BaselineFinish`, `=PercentComplete`, `=SPI` or `=COUNTIF(Tasks[Late],TRUE)`. Dates and percentages are formatted for you.
3. **A live list from Plan Data….** Choose Tasks or Resources, the columns, which rows (milestones, critical, late, not finished, in progress, starting in the next four weeks), the order and how many. One formula fills the rows and changes with the plan.
4. **Country flags.** Give cells the **Country with flag** number format and type a code (DE, cn) or a name (Germany, UK). The flag and the country's name are shown.

### Format and print a sheet: Sheet Tools

When you open **Sheets**, the ribbon opens on **Home**; **Sheet Format** is beside it. While Sheets is open, Home is a spreadsheet's own (no task commands, and Gantt Format is hidden): Clipboard, Font, Alignment, **Number**, **Styles** (Conditional Formatting, Format as Table, Cell Styles), **Cells** (Insert, Delete, Format), Editing and **Plan** (Plan Data).

The groups Home shares with the task sheet:

- **Clipboard:** Paste (with Paste Special), Cut, Copy and Format Painter. A paste brings the copied cells' formulas, look and number formats in one step; one copied cell pasted on a larger selection fills all of it.
- **Font:** font, size (up to 48), bold, italic, underline, strikethrough, font colour and fill. The colour arrows open a palette (theme colours with lighter and darker shades, standard and recent colours, **More Colors…**). In the task sheet they also format the project summary row; **Gantt Format › Styles › Text Styles** sets bold, italic, font colour and fill for every row of a kind at once (the project row, summary tasks, critical tasks or milestones), kept with the plan and printed. A row's own formatting goes on top.
- **Alignment:** top, middle and bottom; left, centre and right; indent; **Wrap Text**; **Merge & Center** (the arrow: Merge Across, Merge Cells, Unmerge Cells). Merging keeps only the upper-left value; Undo brings the others back.
- **Editing:** **Find** (Find and Replace), **Fill** (Down and Right), **Clear** (All, Formats or Contents) and **Sort** A to Z or Z to A (formulas move with their rows, empty cells go last); in Sheets also **AutoSum**, and **Sort & Filter** with the filter.

**Sheet Format** holds the tools only a sheet has. Sheet Tools is always on the ribbon; from another view it opens Sheets.

- **Lines:** **Borders**, each choice drawn beside its name, with line colour and style; **All Borders**, **Outside** and **No Border** at one click.
- **Number:** the number format list, currency, percent, comma style and decimals.
- **Look:** **Conditional** formatting and **Cell Styles**, the whole gallery: good, bad and neutral, data and checks, titles and headings, accents at 20, 40, 60 % and full, and number styles.
- **Rows & Columns:** **Insert** and **Delete** (rows, columns, sheets, or cells shifted right, left, down or up); **Size** for row height, column width, AutoFit, **Hide** and **Unhide** rows or columns, **Format Cells…** and the tab. A double line marks where rows or columns are hidden. Hidden rows and columns don't print, and stay hidden in an exported workbook.
- **Data:** **Filter**, **Drop-down List** and **Note** (below), **Names**, and **Auditing** (Trace Precedents, Trace Dependents, Remove Arrows, Show Formulas; below). **Size** also has **Group** and **Checkbox**.
- **Insert:** **Chart** (its arrow also holds **Sparklines**); **Picture** places a logo from the plan's pictures at the selected cell; **AutoSum** (the arrow: Average, Count, Max and Min), Function, Plan Data and Workbook….
- **Views:** **Normal** (the cells), **Page Layout** (the pages exactly as they will print, with the header and footer) and **Page Breaks** (each printed page over the cells, with its number). The same three are at the bottom right, by the sheet tabs. **Freeze Panes** is here too.
- **Page Setup:** size, orientation and margins (Normal, Narrow, Wide, None or your own); **Print Area** (only the selected cells print), **Titles** (the selected rows print at the top of every page, also when they are above the print area) and **Breaks** (**Insert Page Break** starts a new page above the selected cell's row and left of its column; or only at the row or the column; **Reset All Page Breaks**); fit to so many pages wide and tall, or a scale. Each sheet keeps its own setup; the plan's stays as it is.
- **Print:** **Print Options** (header and footer, gridlines, row and column labels, centre on page), **Print Preview** (File › Print, where the same choices sit at the top) and **Save as Workbook**.

**Zoom:** the slider at the bottom right, its **−** and **+**, View › Zoom or [[Ctrl]] with the mouse wheel show the sheet from 10 % to 400 %; click the percentage to go back to 100 %.

**Right-click** a cell for the commands you use most: Cut, Copy, Paste and Paste Special (Values, Formatting, Transpose); Insert… and Delete… (shift cells or whole rows and columns); Clear Contents; Sort (A to Z, Z to A, Custom Sort…); Filter; New Note; Format Cells…; Number Format, Borders, Merge & Center and Wrap Text; Rows and Columns; Freeze Panes; AutoSum, Insert Function, Plan Data and Drop-down List. Right-click a row number or a column letter for insert, delete, clear, height or width, AutoFit, hide and unhide.

- **Format Cells…** ([[Ctrl+1]]) has five tabs: **Number** (General, Number with decimals and the 1,000 separator, Currency, Percentage, Date, Time, Text, Country with flag, Custom, with the format code shown), **Alignment**, **Font**, **Border** and **Fill**. It changes only what you touched, in one step.
- **Notes:** **New Note** ([[Shift+F2]]) writes a note on the cell; a red corner marks it and pointing at the cell shows it. Notes move with sorting and inserted cells, and go into an exported workbook as notes.
- **Filter** ([[Ctrl+Shift+L]]) puts a button on each heading of the list around the cell. A button opens a drop-down under it: sort, **Filter by colour** (when the column has fills, its own or from conditional formatting), tick the values to show (with a search box and blanks; dates are grouped by year and month), or set a condition: equals, greater than, between, contains, begins or ends with, blank, top N, above or below average. A filtered column's button shows a funnel. **Clear Filter** shows every row again. Copy, Clear and formatting skip the rows the filter hides. The filter goes into an exported workbook and comes back.
- **Data Validation…:** what a cell may hold. A **list** (the values typed in or read from cells, also on another sheet, for example `Lists!A1:A9`; an arrow shows on the cell and [[Alt+Down]] opens it), a **whole number**, **decimal**, **date**, **time** or **text length** between, above or below limits (values or cells), or a **custom** formula that must be TRUE, written for the first cell (`=AND(A2>0,A2<=B2)`). Limits, list sources and conditional formats that point at cells follow them when rows, columns or cells move. An optional message shows while the cell is selected; a wrong value is refused (**Stop**) or asked about (**Warn**). **Circle Invalid Data** rings the cells that already break their rules.
- **Remove Duplicates…** (Home › Sort) removes repeated rows, comparing the columns you choose.
- **Format as Table** (Home › Styles): pick a colour and the selection, or the block of filled cells around the cursor, becomes a table: the headings in the accent colour, banded rows and filter buttons. Type in the row under it or the column at its right and the table grows. On a table the same menu turns on a **Total Row** (SUBTOTAL under each column of numbers, "Total" under the first), banded rows and filter buttons, or **Converts it to a Range**. Plan Data lists come out as tables and grow with what the plan lists.
- **Checkbox** (Sheet Format › Rows & Columns › Size): the selected cells show TRUE and FALSE as tick boxes; a click ticks or unticks. Formulas read them as TRUE and FALSE.
- **Sparklines** (Insert › Chart ▾ › Sparklines: line, column or win/loss): select the cells for them, and each shows a small chart of its row (or column) of the data range; the numbers just left of the cells are suggested.
- **Group** ([[Alt+Shift+→]], [[Alt+Shift+←]] to ungroup) outlines the selected rows, or whole columns: a band left of the row numbers (above the letters for columns) shows a bracket over each group with **−** to hide its detail and **+** to show it again, and the level buttons **1**, **2**, **3** show the outline down to that level. Up to seven levels.
- **Auditing** (Sheet Format › Data): **Trace Precedents** draws blue arrows from the cells the selected cell's formula reads (a box round a range; a sheet symbol for another sheet or a table; a defined name leads to the cells it stands for), **Trace Dependents** arrows to the formulas that read it, **Remove Arrows** clears them. **Show Formulas** ([[Ctrl+`]]) shows what was typed in each cell instead of its result.
- **Find All** lists every match to click through; **Look in** chooses the values shown or the formulas typed, and **Every sheet** searches all the tabs.
- **Totals of the selection:** select two or more cells and the bar by the sheet tabs shows their **Average**, **Count** and **Sum** (hidden and filtered rows left out).
- **Copy to a document:** copied cells paste into Word or an e-mail as a table, with their fonts, fills, widths and merges, and into a spreadsheet program as cells.
- **Go To:** [[F5]] or [[Ctrl+G]], or type an address in the box left of the formula bar (B12, A1:D20, Sheet2!A1), or a defined name.
- **Several lines in a cell:** [[Alt+Enter]] while typing starts a new line; the row grows to show them.
- **Links:** a typed web or e-mail address, or `=HYPERLINK(address, text)`, shows as a link. [[Ctrl]]+click (or right-click › **Open Link**) shows the full address and opens it in your browser. **Link…** (Insert › Link…, or right-click) adds or edits one; [[Ctrl+K]] stays Tell Me.
- **Defined names:** **Define Name…** names the selected cells or a value (`Rates`, `VAT = 0.05`) to use in any sheet formula, in dashboard tiles and in task-sheet formula columns (`=[Cost]*(1+VAT)`); the **Name Manager** lists, edits and deletes them. A name's **Scope** is the whole plan or one sheet, where it wins over a plan-wide name spelt the same. Names go into an exported workbook.
- **Move a sheet to another plan:** right-click the sheet tab › **Move to Plan**, or **Move or Copy…** › **To plan**, sends the sheet to another open plan, for example from the master to a subplan, with its pictures and its own names. Its formulas on plan data (Tasks[…], ProjectFinish…) then read that plan; the message says if some formulas read other sheets of the first plan. Save both plans to keep the change.

In **Page Breaks** view you set the pages by hand, on the cells:

- The **solid blue line** is the edge of the print area, and everything outside it is grey. Drag an edge to print more or fewer rows or columns.
- The **dashed lines** are where a page ends by itself; a **solid line** is a break you set. Drag a break to move it; a dashed one becomes a break you set. Drag a break out of the print area to remove it.
- If a page becomes bigger than the paper, the sheet's scale goes down so it fits, as **Fit** › **Scale** shows.
- Right-click a cell for **Insert Page Break**, **Remove Page Break**, **Reset All Page Breaks**, **Set Print Area** and **Reset Print Area**.

A new picture on a sheet sits inside its cell, or its merged cells, clear of the borders, and follows the cell's size. When it is selected, the small button at its top right lets it float over the cells at its own size; click again to place it back in the cell. Rows grow to fit a bigger font or wrapped text unless you set their height; drag the line under a row number to set it. Long text runs on over the empty cells to its right.

Keys: [[Ctrl+Arrow]] goes to the edge of the data, [[Ctrl+Home]] to A1, [[Ctrl+End]] to the last used cell, [[Page Up]] and [[Page Down]] by a screen, [[Ctrl+Enter]] puts what you typed in every selected cell, and [[Ctrl+D]] on one cell copies the cell above. Dates follow the plan's date format (Options), so 05/01/2026 is 5 January when the plan writes the day first; a formula on a date shows a date.

### Charts

Select the cells to chart, such as a column of dates or labels and one or more columns of numbers with their headings, then **Sheet Tools › Insert › Chart** (the arrow picks column, bar, line, area, scatter, pie or doughnut, or one of the charts below). The chart sits on the sheet beside the cells: drag it to move it, drag its edges or corner to size it, and **Delete** removes it. It reads its cells live, so it changes as the plan and the sheet do, and it follows inserted rows and renamed sheets.

Work on a chart as in a spreadsheet:
- **Point** at the chart to see the values there at once: the month (or label) and every series' value, each in its colour.
- **Click** a part to select it: the title, the legend, an axis, a series (a handle shows on each point), the plot area or the chart. **Double-click** a part to format just that part: the Format pane opens at its settings, and follows when you click another part.
- **Click the title again** to edit it where it stands; [[Enter]] keeps it, [[Esc]] leaves it as it was.
- **Right-click** for the chart's menu: Format the part, Change Chart Type, Select Data, Save as Template, Apply Template, Reset to Match Style, Copy as Picture, Save as Picture (PNG or SVG), Duplicate, Bring to Front, Send to Back and Delete. On a series it also offers Change Series Chart Type, Plot on Secondary Axis, Data Labels and a Trendline; on the legend its position; on an axis its gridlines and number format.
- **Delete** removes the selected part (a series, the title, the legend or an axis), or the chart when the whole chart is selected. [[Esc]] first clears the part, then the chart.

While a chart is selected, the ribbon shows **Chart Tools › Chart Design**:
- **Add Chart Element:** axes, axis titles, chart title, data labels (on every series or one), gridlines, legend and its place, trendlines.
- **Quick Layout:** six layouts drawn as they would look (title and legend places, labels, axis titles, gridlines).
- **Change Colours:** colour sets for the series (colourful, colour-blind safe, blues, oranges, greens, greys, blue and orange); beside it, the chart's styles drawn with its own data (▾ shows them all).
- **Switch Row/Column:** each row becomes a series and each series a category (when the series read whole columns, or whole rows, side by side).
- **Select Data:** the cells each series reads, its name and the categories (the Format pane's Series tab).
- **Change Chart Type:** every type on the left (column, bar, line, area, scatter, pie, combo), its variants drawn small with your data, and a large preview. **Combo** sets each series' type (columns, line, area) and whether it is on the secondary axis, with shortcuts for columns and a line.
- Format Chart, Reset to Match Style and Save as Picture.

Beside a selected chart are four buttons (nothing covers the chart itself):
- **+ (Chart Elements):** tick an element on or off; the arrow beside it gives its options.
- **Brush (Chart Styles):** the styles drawn with the chart's data, and a **Colour** tab.
- **⋯:** the chart's menu, as on a right-click (Format, Copy as Picture, Delete and the rest).
- **Funnel (Chart Filters):** untick a series or a category to leave it out of the chart; the cells stay as they are, and **Select all** brings everything back. A workbook export leaves hidden series out too.

**Select Data** (Chart Design, or right-click) lists the series: add, remove and reorder them, untick one to leave it out, and give each its name and cells. **Pick…** beside a box hides the dialog: select the cells on the sheet (another tab works too) and press [[Enter]]. The category labels are picked the same way. **Switch Row/Column** and how **empty cells** show (gaps, zero, or the line joined over them) are there too.

**Move Chart** (Chart Design › Location, or right-click) puts the chart on a **chart sheet** of its own, a tab that holds only the chart filling the window, as in a spreadsheet; or onto another sheet. Its ranges keep reading the same cells. A chart sheet prints the chart alone, and a workbook export writes it as a chart sheet. Moving the chart back onto a sheet removes the chart sheet.

Click a selected series again to select **one bar or point**: right-click › **Point Colour** gives it its own colour (Format shows it too, with **As the series**). Dates a month apart read as months (Jun-27) unless the axis has its own number format; **Axes › Label angle** (level, slanted, upright) and **Label every** set how the labels sit. **Data table** (Chart Elements or Format) writes each series' values under its category, with its colour key. For data labels, **Labels show** picks the value, the series name, the category or both, and **Label position** puts them outside or inside the end, in the centre or at the base (above, below or centred on a line).

Six more kinds, laid out by the engine from the cells:
- **Waterfall:** each value rises (green) or falls (red) from the running total; a **total** (blue) stands from zero at its own value. A last label such as Total or End is a total at once; right-click a bar › **Set as Total**, or list the totals in Format › Chart.
- **Pareto:** the categories largest first, with the running share of the total as a line on a 0–100 % axis.
- **Histogram:** the values counted in bins of a round width (**Bins** in Format › Chart, or automatic).
- **Box and Whisker:** a box per series from the first to the third quartile, the median line, the mean (+), whiskers to the last value within 1.5 × the box, and the values beyond as dots.
- **Funnel:** each stage as a bar centred under the one before, with its share of the first.
- **Treemap:** a rectangle per category, its area its value.

A **trendline** on a column, bar, line, area or scatter chart is **Linear**, **Exponential** or a **Moving average** over a number of points (Format › Series).

**Format Chart** (double-click, **Format**, or right-click › Format):
- **Chart:** type, stacking (side by side, stacked, 100 %), title, legend, text size, data labels, the gap between bars, the chart and plot area colours, size, and the category cells.
- **Series:** each series' name (typed, or =B1 read from a cell), its cells, how it is drawn in a combined chart (columns, line or area), the secondary axis on the right, colour, line width, dashes, markers, smooth lines, data labels and a trendline. Add, remove and reorder series.
- **Axes:** titles, minimum, maximum, the step between gridlines, the number format (0 %, #,##0, dd-mmm-yy or your own code), gridlines, and hiding an axis.
- **Style:** save a chart's look as a template under a name and give it to any chart, in any plan, in one click (for example the S-curve style your client expects).

Charts are drawn as vectors, so they are sharp on screen, in print and in PDFs; **Copy** puts one on the clipboard as a picture for a report. **Save as Workbook** writes them as real charts of the workbook, still reading their cells. **To Sheet** on an S-curve now brings its chart with it: weekly bars on the left axis, cumulative curves on the right, ready to restyle.

### Conditional formatting

Select the cells, then Sheet Format › Look › **Conditional**:

- **Highlight Cells:** greater than, less than, between, equal to, text that contains, a date occurring (before today, today, this week, in the next 7 days, this month and more), blank cells, duplicate values;
- **Top and Bottom:** top 10, bottom 10, above or below average;
- **Data Bars** in six colours, and **Colour Scales** in soft tints (green to red through white, white to green, blue to red and more);
- **Icon Sets:** arrows, traffic lights or flags; the top third of the range gets the high icon (green), the bottom third the low one (red);
- **Date Bars (Gantt)…:** name the Start and Finish columns, and each selected row draws a bar between its two dates on one time scale: a small Gantt chart beside the list. Over several columns the scale runs across them all, so each row gets one bar. Date bars, icon sets and sparklines print as they show.

**New Rule…** sets any rule by hand: the cells, the condition, the value and the look. **Manage Rules…** lists the sheet's rules in order; for each cell the first rule that matches gives its look, and data bars and colour scales show with it. The looks change as the values do, print, and go into an exported workbook as its own conditional formats.

**Find and Replace:** [[Ctrl+F]] and [[Ctrl+H]] (or Home › Editing › Find) look in the values shown and in what was typed, formulas too.

### Sheets and workbooks (.xlsx)

- **Bring a workbook in:** Sheet Format › Insert › **Workbook…** (or **Bring in a workbook…** when the plan has no sheets yet). Every sheet of an .xlsx, .xlsm, .xls, .xlsb or .ods file becomes a sheet tab, with:
  - values, formulas and number formats;
  - fonts, fills, borders and alignment;
  - merged cells, column widths and row heights;
  - frozen panes, the tab colour, the page setup and the pictures.

  Tab names already in use get " (2)". One Undo takes the whole import back.
- **Share the sheets:** Sheet Format › Print › **Save as Workbook** writes the sheets as a workbook, with:
  - real numbers and dates, formulas with their last results, and number formats;
  - styles, merged cells, sizes, pictures, frozen panes, tab colours and each sheet's page setup;
  - notes, filters and drop-down lists;
  - tables, sparklines, tick boxes, row and column groups, icon sets and trendlines as the workbook's own.

  Date bars go as a fill rule on each column of their range (each column a slice of the dates), as a workbook cannot fill part of a cell; waterfall, Pareto, histogram, box and treemap charts go as column charts of the same cells, a funnel as a bar chart (the workbook writer has no such chart types yet).

  Formulas that read the plan (Tasks[Finish], ProjectFinish) keep working: the plan's data goes on hidden sheets in the same workbook. **File › Export › Workbook (.xlsx)** writes the task table as well.
- **Country flags** show in a spreadsheet program as the country's name. A hidden "DatumPlan" sheet remembers which cells are flags (and which pictures are placed in cells), so the workbook opens in Datum Plan with its flags again.

### Write formulas

![Typing a formula: the cell editor and the suggested columns of the Tasks table.](img/sheet-formula.png)

1. Type `=` to start a formula. Click a cell, or drag over several, to add them (A1, A1:A5); [[Shift]]+click stretches the last one into a range; click another sheet's tab to read from it. The arrow keys work too: after `=`, an operator, `(` or `,` they move a dashed reference cursor, [[Shift]]+arrows stretch it, and typing the next operator keeps it. Each reference gets a coloured box. [[F4]] cycles the $ anchors. [[Enter]] saves and closes any open bracket.
2. As you type, functions, the plan's names and table columns are suggested; [[Tab]] inserts the chosen one. Inside a function, the hint shows its arguments with the current one underlined.

What a formula can read from the plan:

| Write | What it is |
| --- | --- |
| `Tasks[Finish]` | One value per task. Columns include Name, WBS (the outline number, such as 1.2.3), Activity ID, Start, Finish, Duration, % Complete (0–100), Baseline Start, Baseline Finish, Cost, Work, Total Float, Critical, Late, Milestone, Summary, Resources, Status, Planned Value, Earned Value, and your custom fields. |
| `Resources[Country]` | One value per resource: Name, Type, Group, Initials, Max Units, Rate, Work (hours), Cost, Country, Email. |
| `ProjectFinish` | Also ProjectName, ProjectStart, StatusDate, BaselineFinish, FinishVariance (working days), PercentComplete (0–100), PlannedPercent (0–100), TotalCost, PlannedValue, EarnedValue, ActualCost, SPI, CPI, TaskCount, TasksDone, TasksLate, CriticalCount, MilestoneCount. |

- The fill handle and copy and paste move references: `=A1*2` filled down becomes `=A2*2`. Ctrl+D and Ctrl+R fill down and right. Double-click the fill handle to fill down as far as the data in the column beside it. Dragging one date counts up by a day, one time by an hour; hold [[Ctrl]] to copy instead. **Home › Fill › Series…** fills by a step up to a stop value: numbers, or dates by day, **workday** (the plan's calendar: weekends and holidays are skipped), month or year.
- [[Tab]] moves right as you type a row; [[Enter]] then goes to the next row in the column you started from. With a range selected, [[Enter]] and [[Tab]] move inside it. Drag a selection by its border to move it (formulas that read it follow, as with cut and paste); hold [[Ctrl]] to copy it. A table copied from a web page pastes with its bold, italic, fill and alignment; [[Ctrl+Shift+V]] pastes values only.
- Right-click a cell to insert or delete rows and columns; every formula that points at the moved cells follows. Drag a column's edge to resize it; double-click the edge to fit the text.
- Point at an error (#N/A, #NAME?, #SPILL!…) to see what it means. A formula that takes too long to work out (seconds, not milliseconds) is stopped and shows #CALC!; the rest of the sheet keeps working. Change the formula to try it again.
- Older formulas such as `=SUM(Plan!M2:M200)` keep working.

> **Tip:** **File › Export** to a workbook (.xlsx) keeps the formulas and adds the Tasks and Resources tables and the names, so the workbook also works in other spreadsheet programs.

### Formula columns

**Formula columns** (**Format › Formula Column**) add a column to the task sheet calculated from other columns, for example `=[% Complete]-[Baseline % Complete]` or `=IF([Finish]>[Baseline Finish],"Late","On time")`.

## Several plans: tabs and links

A large job is often several plans: a main schedule and the plans of engineering, procurement and construction, each kept by its own team. Datum Plan opens each in its own tab and links tasks from one plan to another, so a delay in one plan shows in the others.

### Tabs

Every plan you open or create gets a tab, in the row between the ribbon and the timeline, even when it is the only plan open. Click a tab to show that plan; a dot means it has unsaved changes, and × closes it (it asks to save first). **＋** opens another plan in a new tab: **Blank plan** (start scheduling at once, then link it to the other tabs), a template, a saved plan, an example or the tutorial. [[Ctrl+Tab]] goes to the next tab and [[Ctrl+W]] closes the one shown. **File › Close** closes the plan shown and **File › Close All** closes every plan (also on a tab's right-click menu); New and Open add a tab and leave the others open. When you close the window, Datum Plan lists every plan with unsaved changes and can save them all.

### What-if scenarios

**Schedule › Scenarios** keeps copies of the plan to try another way of working (two shifts, another sequence, a later start) without touching the plan. Save the plan, then **New scenario…**: the copy is saved beside the plan as "Plan - Name.dplan" and opens in its own tab. Change it freely.

The list shows each scenario's finish against the plan's (in working days) and its health score. **Compare** lists every change the scenario makes against the plan and can draw the plan's bars as ghost bars. **Merge…** takes the kinds of change you tick (tasks added and deleted, durations, links, constraints, calendars, assignments, progress) into the plan; everything else stays as it is, and **Undo** takes it back.

### A project: the master and its subplans

![A project in tabs, and Project › Subplans: the plans of the project, their order and hierarchy.](img/subplans.png)

A large job is one **project** made of plans: a **master plan** (often milestones) and its **subplans**, each in its own file, kept next to the master. The master keeps the list.

1. **A project's tabs sit together**, with one thin line in the project's colour under them and the project's name at their left. The master comes first, marked **◆ M**; its subplans follow (↳ for a subplan under another). A plan outside the project keeps a plain tab after a small gap; its right-click menu offers **Add to Project “…”** to make it a subplan of an open master. Right-click a tab › **Rename Tab…** for a short name (the full name shows on hover; kept in the plan, empty goes back to the plan's name). Right-click the project's name, or a tab › **Project Colour**, to choose its colour from eight (kept in the master, so every subplan follows). Click the project's name to fold its subplans into one chip (**+4**, with a dot when one has unsaved changes); click it or the chip to unfold. Tabs shrink to fit instead of scrolling off, and **▾** at the right lists every open plan by project. When a subplan is open without its master, **Open master** appears beside the tabs.
2. **Project › Subplans** shows the project's plans.
3. Each subplan with its dates, % complete, number of tasks and whether it is open. **Show** or **Open** goes to it; × takes it out of the project (its file is kept).
4. **↑ ↓** change the order; **Indent** puts a subplan under the one above (for example two engineering plans under Engineering), **Outdent** moves it back up.
5. **New Subplan…** makes a plan: a name and its place, saved next to the master with the same calendars, and opened in its tab. **Add Existing…** takes a saved plan into the project. **Open All** opens every subplan in tabs.

To start a project from scratch: save your master plan, then **Project › Subplans › New Subplan…** for each part (Engineering, Procurement…). Then link them: in the master, select a milestone and **Project › Link to Plan** to the subplan's task it waits for. The order and hierarchy only arrange the plans; dates always come from links.

Opening a master offers to open its subplans. A tab's right-click menu has **Open All Subplans**, **Apply Setup to Subplans…**, **New Subplan…** and **Close Project** (the master and its open subplans).

**Project › Apply Setup to Subplans** gives the subplans the master's setup, so you fill it in once. Tick what to give (project details, logos and pictures, the print header, footer and page setup, calendars, currency, reporting periods, activity codes and custom fields) and the open subplans to give it to, then **Apply**. Each subplan keeps its own name, code, description, print title and logos. Save the subplans to keep the change; each can undo it on its own.

### The combined view

![The master with its subplans under its tasks: a subplan's row and bar, and its tasks, read-only.](img/combined.png)

The master shows the whole project in one Gantt: under its own tasks, each subplan has a row.

1. **◇ The subplan's row** shows its duration, start, finish and the other columns, worked out from its file (open or not), in the order and hierarchy of **Subplans**. ▷ expands it.
2. **Its bar** is purple, so the subplans stand out from the master's own tasks.
3. **Its tasks**, when expanded, are shown greyed and in italics: they are read-only here. Double-click one (or right-click › **Go to this task in its plan**) to open the subplan's tab with that task selected, and change it there.

**Format › Show/Hide › Subplans** turns the combined view on and off.

### The example

**File › Linked plans (example)** (or **＋ › Example**) asks for a folder, saves a project of four plans for a compressor station there and opens them in tabs: **Main schedule**, **Engineering**, **Procurement** and **Construction**. The main schedule's milestones wait for the subplans, construction waits for the drawings and for the compressor package to arrive, and the engineering and construction plans use resource calendars (a lead engineer's leave, a six-day site week). Every plan's calendar closes for Christmas and New Year (**Project › Change Working Time** shows the holidays). Change a duration in Procurement, then update the links and watch the main schedule move.

### Link a task to another plan

![Link to Plan: the links this task already has, the other plan, its tasks, the type and the lag.](img/link-dialog.png)

Save the other plan first, so the link knows its file. Then select the task that has to wait and choose **Project › Link to Plan** (or right-click › **Link to Plan…**). The other plan can be open in a tab, or a saved file you pick with **Browse…**.

1. The links this task already has, with the date it last knew. × removes one.
2. **Plan** is any other open plan; **Find** narrows its tasks by name or ID.
3. Click the task to wait for (double-click adds it at once).
4. **Type and lag**: FS, SS, FF or SF, and a lag in days (negative for a lead). **Add Link** adds it to the list.
5. **OK** saves the links with the plan.

The task now waits for the other plan's task like for a normal link. The **External Predecessors** column shows its links, for example `Engineering › E1180 Final documentation issued FS+5d`.

### See what is linked

![The main schedule: marks by the ID, what each milestone waits for, and which subplans wait for it.](img/linked-gantt.png)

A main schedule is usually milestones (0 days): each one is the moment a subplan reaches a point, such as "Engineering complete". You can see at a glance which tasks are linked:

1. **By the ID:** ⇠ (purple) means the task waits for a task in another plan; click it to see or change the link. ⇢ (green) means a task in another open plan waits for this one. Point at either mark to read the tasks.
2. **Before the bar (purple):** what the task waits for, with a dashed arrow into it: "Construction › A1130 Mechanical completion ⇢ ◆ 26 Nov".
3. **After the bar (green):** which other plan waits for this task: "→ Construction › A1010 Site mobilisation".

**Click a mark to go there:** the menu lists the linked tasks; **Go to** shows the other plan's tab (opening the file if it is not open) with that task selected. The same menu is on the task's right-click menu as **Linked Tasks…**.

**When the other plan moves,** the mark turns amber (⇠!), the label on the Gantt says "moved, update links", and the plan's tab shows ⟳ with the number of tasks to update. **Project › Update Links** (or the mark's menu) brings the new dates in.

**Update Links never guesses.** It first shows what would change: each date that moves and the file it comes from; nothing changes until you click **Update**. A link finds its plan in this order: the file at its place next to this plan (a project folder copied or moved keeps working), the path it was saved with, then the plan itself wherever it is (every plan has a permanent identity, kept when the file is moved, renamed or copied as a new revision). If two files could be it, for example two revisions of the same package open at once, or the file is missing, the link keeps its last dates, is marked **stale** (and the task shows the **Stale link** indicator), and the preview lists the files that could be it: click **Use** beside the right one. The order of the tabs never changes the result. **A task that mirrors another plan's task** (linked to it start-to-start and finish-to-finish, no lag, as a master's package rows usually are) also takes its **progress** with Update Links: the % complete (a summary's weighted %), the actual start, and the actual finish once it is done. Its progress is then updated in the other plan, not typed in (the **Progress from another plan** indicator marks it), and the master's summaries roll it up. Such a task **weighs as much as the work it stands for** (the sum of the durations of the tasks under the other task, not its length on the calendar) and takes that task's **planned %** too, so a master's package line shows the package's own % complete and % variance. The master's tab shows the update mark when a package's progress changes, and Update Links warns when linked plans have different status dates. **Loops between plans** (a chain of links that comes back to where it started across two plans or more, such as start-to-start links both ways) are named in the preview and after Update Links, even when the dates settle: take one of the links out.

The **External Predecessors** column lists every link in words, and **Project › Linked Plans** lists them all in both directions.

### Keep the links up to date

![Linked Plans: what each task waits for, the date it knew and the date now, and Update All Open Plans.](img/linked-plans.png)

A link keeps the date the other task had when it was last updated, so a plan never changes behind your back. **Project › Linked Plans** shows them all:

1. The tabs of the open plans.
2. **Project › Linked Plans**: **Link to Plan**, **Linked Plans** and **Update Links**.
3. **Waits for**: the plan and the task, with the type and lag, the last known finish and the finish now.
4. **Moved – update**: the other plan has moved since the last update.
5. **Update All Open Plans** brings in the new dates in every open plan, in the right order, until nothing moves (**Update This Plan** does only the one shown). Plans that are not open are read from their files.

If two plans wait for each other in a loop, the update stops and says so.

Below, **Other open plans wait for** lists the tasks of this plan that tasks in other open plans wait for; **Show plan** opens that plan's tab.

## Modules: registers when you need them

A plan can take on extra registers, called **modules**: the Contract Register, the Document Register, the Procurement Register and HSE. **Project › Modules** lists them. Tick one and **Apply**: its view joins the sidebar and the Project tab. A plan without modules stays exactly as it was. Untick a module to hide it; the dialog asks whether to keep its data in the plan (the default) or delete it.

### Contract Register

**Contract** (sidebar) keeps the contract as a workbook. It opens on its **Dashboard**; the tabs along the bottom, as in Sheets, hold one spreadsheet each: **Contract dates**, **Payments**, **Variations**, **Notices**, **Guarantees**, **Invoices** and **Obligations**. A tab shows a badge with how many of its rows need attention. Each sheet works like the other registers: type in a cell, Tab and Enter, type in the empty row at the foot to add one, paste rows from your workbook, Ctrl+D fills down; white cells are yours, grey cells the app works out. Select rows (click their numbers) for the buttons that act on many at once.

1. **Settings…**: the contract number and value, the days of float under which a contract date is at risk, the days before expiry to flag a guarantee, the days to pay an invoice, and the **kinds of notice** with the days the contract allows for each (**Add the usual ones** starts with Delay 28, Variation 28, Claim particulars 42, Force majeure 14; type your contract's own).
2. **Contract dates**: select the task that meets one in the task sheet (a delivery milestone), click **+ Contract date** (or type in the empty row and pick the task by its ID) and type the date the contract fixes. Grey columns show the task's forecast (its actual finish once done), the baseline, the days late or early and a status: **On track**, **At risk**, **Late**, **Met** or **Met late**. **Delay damages:** a % per week or part week late, after the **grace** days, up to the **cap** %, of **Of value** (the unit's price; empty means the contract value); **At risk** shows them at today's forecast.
3. **Payments**: a share (%) or an amount, the task whose finish earns it and the **terms** (days to payment); the due date follows the task's forecast, so a slipping task moves its cash. Select payments and **Raise invoice** to bill them: one invoice each, numbered, for its amount, dated today, on the Invoices tab.
4. **Variations**: the VO number, description, who raised it, its status (Draft, Submitted, Approved, Rejected), the dates, money and days claimed and approved, and the **delay event** it comes from (**From a delay event** starts one from an event in Delay analysis). Approved variations add to the contract value; the bar above the grid adds up claimed, approved and waiting, and **Waiting (d)** counts the days a submitted one has been with the client.
5. **Notices**: the event, its kind and date. **Due by** is the event date plus the days allowed (its kind's, unless you type others); a notice not yet sent counts down, amber within 30 days and red within 7 or once overdue. **Mark sent** dates the selected ones today; one sent after its date says **Sent late**.
6. **Guarantees** and insurances: the amount, issuer, number, from and expiry, and the task whose finish releases it (plus days). **Days left** counts to the expiry; a guarantee that expires before its release says **Extend or reduce**, one close to expiry **Expiring**.
7. **Invoices**: the number, the payment it bills, the amount, the date sent, certified, retention and paid. It is due its terms' days after it is sent (the contract's when empty), and **Overdue** after that. A payment milestone counts as invoiced and paid by the invoices that bill it.
8. **Obligations**: the clause, what is to be done and by whom, the first due date and whether it repeats every week, month or quarter. **Mark done** records today and moves it to its next date.

The **Dashboard** shows the contract value with the approved variations, the contract dates late or at risk with their damages, what is waiting in variations, and six short lists of what needs attention (contract dates, notices to send, guarantees to act on, invoices overdue, obligations due, payments due): click a row to open its tab. It also draws the cash-in curve and, with period closes, each contract date's forecast trend. On a master, a table adds up the contract registers of its open subplans.

In Sheets, `Variations[…]`, `Notices[…]`, `Guarantees[…]`, `Invoices[…]` and `Obligations[…]` are tables every formula can use, such as `=SUMIFS(Variations[Approved],Variations[Status],"Approved")`.

### Document Register

**Documents** (sidebar) keeps the vendor documents of a package and every submission of them, as two spreadsheets: the **Register** (one row per document) and the **Transmittal log** (one row per submission). It opens on its **Dashboard**; the tabs along the bottom, as in Sheets, switch to **Register**, **Transmittal log** and **Transmittals**, and a register or log tab uses the whole window for its grid.

1. **Settings…** first, in tabs:
   - **General**: the **P date** (purchase order or kick-off; empty means the plan's start), P + n in weeks or days, the client's **review** and our **turnaround** in working days, each on **the plan's calendar** or **a calendar of its own** (**New calendar…** makes one with its own holidays).
   - **Codes & purposes**: the **return codes** (type each code and what it means, and tick whether it accepts the document or asks for it again: one client's Code 1 is another's rejection) and the issue purposes.
   - **Classes & steps**: each class has a name and its steps; each step names the purposes it counts, whether it is the issue sent or the client's return, which codes count for it, its progress weight (each class adds up to 100 %) and, if needed, days of its own.
   - **Lists**: Vendors, Packages, Disciplines (code and name), Document types and States, each a drop-down in the register. Add, rename (every document using it follows), reorder or remove; **Paste a list…** takes a column copied from a workbook. A state that does not count (Deleted, Superseded) leaves its documents out of progress. **+ New list** makes a list of your own (Area, Unit…) and its column.
   - **Columns**: columns of your own: text, a number, a date, a list or a **formula per document** that reads the other columns by name, such as `=[Review due]-TODAY()`.
   - **Status words**: the client's own words for each status.
   - **Templates**: **Save as Template…** keeps a client's rules for the next project; **Use a template** applies them.
   - **Delete register**: every document, or the whole register (Ctrl+Z undoes it).
2. Fill the **Register** as a spreadsheet: type in a cell, Tab and Enter to move, type in the empty row at the foot to add a document, **paste rows straight from your workbook**, Ctrl+D fills down, Delete clears. List cells (vendor, package, discipline, type, class, state) drop down as you type. **P +** takes P + n or a date. White cells are what you type; grey cells are worked out (planned dates, latest submission, review due, status, earned, client delay, forecast final issue) and cannot be typed over. The **formula bar** above the grid shows the selected cell whole and edits it (Enter keeps the change). Click the row numbers to select rows (Shift for a run, Ctrl for more) and act on them; **Columns ▾** shows or hides columns; each heading's ▾ sorts and filters. Or **Import…** the register, its transmittal log, or its **settings sheet** (return codes, issue purposes, P date, review days and public holidays) from a workbook (.xlsx).
3. Log submissions either way. In the register, select documents and click **Log submission**: one transmittal number and date for all of them, a row each, with the revision and purpose their class needs next. In the **Transmittal log**, type or pick a document number in the empty row: its title, class and vendor fill in from the register, and the revision, purpose and date are proposed. When the client answers, **Log return** (date and code for every selected document) or type the return date and code in the log.
4. Double-click a document for its **card**: where it stands in its class steps, and every revision, return code and date. **Transmittals** lists each transmittal number with its documents; **Cover sheet…** makes the transmittal sheet (PDF).
5. The **Dashboard** shows the key figures, what needs attention (first issues overdue, documents with the client past the review period, documents to resubmit: click one for its card), the weighted planned and actual S-curve by week or month, the first issues per period, and progress by vendor, discipline, type and class. **Export…** writes the register and the log to a workbook.

The register is also two tables for Sheets: `Documents[Vendor]`, `Documents[Status]`, `Documents[Earned %]`, `Transmittals[Code]`, `Transmittals[Days late]`… (your own columns too), so `=COUNTIFS(Documents[Vendor],"Northwind",Documents[Status],"Resubmit")` or a `FILTER` of the overdue reviews make your own summaries.

A new register starts with three standard classes: 1 and 2 go first issue → approval issue → construction issue → final issue, 3 goes construction issue → final issue. A recurring submission, such as a monthly report, is never counted in progress.

### Procurement Register

**Procurement** (sidebar) follows each sub-order or equipment item from enquiry to delivery, as two spreadsheets like the Document Register: the **Register** (one row per order) and the **Expediting log** (one row per note). It opens on its **Dashboard**, with **Register** and **Expediting log** on the tabs along the bottom.

1. **Settings…**, in tabs: **General** (the milestone weights: balanced, more credit at the order, more credit at delivery, or your own; how orders weigh against each other: PO value, equally or a typed weight; the inspection release days before delivery; the float under which an order turns amber; and whether **orders link to the Document Register**), **Lists** (sub-vendors, countries of origin, states such as Active, Hold and Cancelled, and lists of your own), **Columns** of your own (text, number, date, list, or a formula per order such as `=[Delivery planned]-14`), the client's **Status words**, **Templates** and **Delete register**.
2. Fill the **Register** as a spreadsheet: type an item number in the empty row at the foot, Tab to the order, the sub-vendor (a drop-down that grows as you type new ones), the PO number; **paste rows straight from your workbook**. Each milestone (RFQ, PO, manufacturing start, inspection release, delivery) has a planned and an actual column: a planned date left empty comes from the task for the order's manufacture and delivery (shown grey). The **formula bar** shows the selected cell whole. Or **Import…** the register, or its **settings sheet** (the milestone weights in use, the weighting and the inspection release days), from a workbook (.xlsx).
3. Keep it up to date: select orders and **Record milestone** (one date for all of them), type the **Mfg %** and the vendor's **Promised** delivery. Grey columns are worked out: **Forecast**, **Var.** against the planned delivery, **Float** to the date the plan needs it (red when late, amber when little), **Status**, **Next** (with the days it is late) and **Earned**. A **Cancelled** order stays in the register, struck through, and is left out of progress.
4. **Note** adds an expediting note to every selected order; the **Expediting log** lists them all: type an item number in its empty row to add one there. Double-click an order for its **card**: milestones planned and actual, forecast and float, and its notes.
5. The **Dashboard**: the key figures, the orders to chase (late for the plan, milestones overdue, the next deliveries: click one for its card), the weighted planned and actual S-curve by week or month, and orders by sub-vendor and country. **Export…** writes the register and the log to a workbook.

With the link to the Document Register on, an order lists the vendor documents it waits for (**Details…**); the **Documents** column shows how many are accepted and flags orders whose drawings hold up manufacturing. With it off, orders stand on their own. In Sheets, `Orders[…]` and `Expediting[…]` are tables every formula can use, such as `=COUNTIFS(Orders[Sub-vendor],"Forge Co",Orders[RAG],"red")`.

### Portfolio and the resource pool

**Portfolio** (sidebar) shows every plan in a workspace folder (**Choose folder…**; subfolders are the EPS levels), with totals across them at the top.

- **Plans:** each plan's dates, finish against the baseline, progress, cost, SPI and CPI, late tasks, and the figures of its modules (contract dates late, documents and procurement earned against planned). Click a plan to open it.
- **Timeline:** every plan as one bar, with its progress and ◆ its baseline finish; red when it finishes after the baseline.
- **Resource Pool:** each resource's work across all the plans, matched by name, against its capacity, as a heat strip by week or month (green within capacity, amber up to 30 % over, red more). Click a resource for its hours by plan.

To share resources between plans, keep one plan whose Resource Sheet lists them with their rates, units and calendars, and choose it as the **Pool plan**. Its units and availability set the capacity. In any other plan, **Take resources from the pool** gives its resources with the same names the pool's rates, units, availability and calendars; **…and add the others** adds the rest of the pool's resources.

### Copy a picture

**Report › Copy Picture** copies the task sheet and the Gantt chart as you see them (scroll and zoom first) as a picture; paste it into a document, slides or a workbook. Every chart has **Copy as Picture** and **Save as PNG** in its ⋯ menu for the same. For whole pages with a header and footer, use **File › Print**.

### Health, Safety and Environment (HSE)

![The HSE module: the figures, the pyramid, incidents and man-hours per month, and the monthly log.](img/hse.png)

**HSE** (sidebar, once the module is on) keeps a simple monthly safety log.

1. **The figures:** man-hours worked, **LTIFR** (fatalities and lost time injuries) and **TRIR** (those plus restricted work and medical treatment cases) per 1,000,000 man-hours, days without a lost time injury, and safe man-hours since the last one. With a **target** set, a rate is green at or under it and red over it.
2. **The pyramid:** six levels from fatalities at the top to unsafe acts and conditions at the base, for the whole log or the latest month (**Whole log** / **Latest month**). Beside each level with a count, its ratio to lost time injuries (1 : 12). **Copy** and **PNG** give it as a picture, like the charts.
3. **Rates per** 1,000,000 h or 200,000 h. **Targets** for LTIFR and TRIR (empty: none). **Last LTI** is the date of the last lost time injury; left empty, it is the end of the last month that logged one. **Workbook** saves a Summary with the pyramid and the Monthly log with its chart.

**The monthly log** (further down the page): type each month's man-hours and counts, or paste rows from your workbook (month, man-hours, then the six levels from fatalities down). **+ Add month** adds the next month; × clears a month.

Months read as "Nov 2026"; the month holding the status date says how far it goes ("Dec 2026 (to 04 Dec)"), as its hours are so far. A chart shows incidents and man-hours per month (man-hours alone while no incident is logged), and another the LTIFR and TRIR over twelve rolling months with their targets. Man-hours left empty are the plan's **earned man-hours** for the month (shown in grey), the same figures as Manpower › By package and discipline. In a master, they include the master and every subplan that does not keep its own log; a subplan with the HSE module on adds its own log and hours, and **By plan** shows each plan's share. **Dashboard** can show the pyramid in a **Chart** tile (HSE pyramid).

## Files: save, import and export

- **Save** ([[Ctrl+S]]) keeps the plan as a `.dplan` file on your computer. Saving is safe: the file is replaced only when the new one is complete.
- **Save All** ([[Ctrl+Alt+S]], the double disk beside Save at the top left, or File › Save All) saves every open plan with unsaved changes, the master and its subplans included, and stays on the plan you are looking at.
- **AutoSave** (the switch at the top left): when it is on, every open plan that already has a file is saved to it about ten seconds after a change. A plan never saved still needs Save As once. The setting is kept on this computer.
- **A plan reopens as you left it.** Datum Plan remembers, for each saved plan, its table, filter, group, sort, collapsed summaries and outline level, Gantt zoom, the baseline shown, the sheet open with its zoom and view, and the dashboard shown. Each open plan keeps its own. The window layout (the Show/Hide ticks, the width of the task sheet, the details pane tab, the network box size) is the same for every plan. These are kept on your computer, not in the .dplan file, so they never mark a plan as changed; to keep a way of looking at the plan in the file, save it as a layout (**View › Layouts**).
- **Import** opens plans from other scheduling programs (Project XML, XER, PMXML and MPX files) and tables from workbook (.xlsx) or CSV files (you choose which column is which). After an import, a short **import report** says what was read (tasks, summaries, links, resources, calendars), lists anything Datum Plan changed or left out, and whether every task got the same dates as in the file. An **XER file with several projects** lists them first (name, ID, activities, WBS nodes): choose the one to import; the report names the others and any relationships between them that were left out. Nothing is ever dropped without being named. **Keep Dates travels with the file:** a Project XML file from another program opens with unfinished work kept on its planned dates (as that program schedules it), an XER file with it moved after the data date (as that program does), and the report says which; a Project XML file Datum Plan wrote comes back with the plan's own setting. The report shows Keep Dates on a highlighted row of its own, with the file's reason and a **Change…** button; when some tasks do not get the file's dates and another Keep Dates or out-of-sequence setting would give more of them, it says so ("With Moves after the status date, Retained logic, 27 of 27 would match") and **Apply** sets it. The report is kept with the plan: open it again from the File page (**Import report**) or **Project Information**. When you export and the receiving program would schedule unfinished work the other way, the export report says how many tasks will show other dates there.
- **Open .mpp files.** **File › Import** also reads .mpp files, the binary plan files of other scheduling programs (saved by their 2007 and later releases). It reads the tasks and outline, durations, links and lags, constraints and deadlines, progress, resources and assignments, calendars by name, custom text, number, date and duration fields, notes and baselines, and the import report says whether every task gets the file's dates. What is not read yet is named in the report (calendar exceptions and working times other than the standard week, task calendars, resource rates, manually scheduled and inactive tasks, the status date): if the plan uses them, save it as XML in the program that made it and import the XML. A protected file or one from an older version is refused with the same advice. Datum Plan never writes .mpp: the plan is saved as a .dplan and goes back as Project XML, XER or another format. A newer .mpp of the same plan opens **Compare**, as other files from the same source do.
- **Export** writes workbooks (.xlsx, with formulas and formatting), OpenDocument spreadsheets (.ods, values), CSV, Project XML, XER, PMXML, MPX, HTML, iCalendar and JSON. A workbook, OpenDocument, CSV, HTML or JSON export writes the columns of a table: it opens on the table in view, can take another table's columns instead, and each column can be left out. A Project XML file opens in other scheduling programs with the same dates: each assignment carries its task's dates and tasks with people are Fixed Duration; a task that waits for another plan has Start No Earlier Than its exact start; a level-of-effort task is a fixed bar without links; a started task's duration runs from its actual start to its finish (its own duration travels as Plan Duration, and comes back when Datum Plan opens the file); the week and month lengths follow the project calendar.
- **Send an XER.** **File › Export › XER** asks which version to write for: choose the version the receiving program runs, or an older one (a program cannot open a file written for a newer version). The file carries the WBS, activities, relationships, calendars, resources and assignments, activity codes, custom fields, steps and notes. A report then lists what went in and anything the format could not hold, such as baselines. Activity IDs must be unique in an XER: a repeated ID gets "-2".
- **Save back to the format it came from.** A plan imported from Project XML, XER, PMXML, MPX or a spreadsheet keeps everything in the file that Datum Plan does not use: other fields, columns and tables, activity codes and custom values, notes, settings and records (the import report says how much). **File › Export** to the same format writes them back unchanged, with your current data, so the vendor's own tools get their file back whole; workbooks and CSV count as one format, and another format leaves them out. Your own data always wins; a task you deleted drops what was kept of it, and new tasks have none. Values other programs compute (work, costs, float, early and late dates) are not kept: they recompute them. **A newer file from the same source** (the same project, or the same file name) is not opened blindly: **File › Import** asks to **Compare** it with the plan (the vendor's changes, yours and the conflicts since the file as imported, on the Bring in a Revision screen, protected dates flagged) or to **Open as a New Plan**.
- **Recovery.** Datum Plan keeps a recovery copy as you work (**File › Options** sets how often). If it ever closes before you save, it offers to recover your work the next time it starts.
- **Changed on disk.** If the plan's file changed since you opened it (someone else saved it, or it was copied over), Datum Plan asks before writing over it: **Compare** lists the changes on both sides (theirs ticked, yours kept, and where both changed the same thing you choose Mine or Theirs), **Reload** takes the version on disk (Ctrl+Z brings yours back), **Keep mine** writes yours over it. A file that can no longer be read as this plan is never overwritten: your plan is saved as a copy beside it. If someone saves the file at the very moment you save yours, theirs is kept and yours is saved beside it as *Plan (saved date time).dplan*; Datum Plan says so and asks Compare, Reload or Keep mine.

### Sharing a plan with a team

A plan on a shared drive (a network folder or a synced cloud folder) can be updated by a few planners, each on their own computer. There is no server and no account: everything stays in the plan file.

**Switch it on per plan:** **File › Info › This plan is shared by a team**. Type **Your name** there: it is kept on this computer only and shown in the plan's history (Datum Plan never takes your Windows login, e-mail or computer name). Left empty, your saves go under Planner 1, Planner 2 and so on for that plan.

**Saving is safe.** Before a shared plan is saved, Datum Plan checks the file. If someone else saved it since you opened it, their changes are merged with yours: changes to different tasks and settings come in by themselves, and a note says who saved and how many changes were taken (Ctrl+Z takes them back). Where you both changed the same thing, you are always asked: the review screen lists the change with its three values, and you choose **Mine** or **Theirs**. A change that would touch a protected date is never merged without asking. Window settings (columns, views) stay each person's own.

**The plan's history.** Each save of a shared plan adds a line to **File › Info › Saves**: who, when and what changed (click a line for the changes). **Colour the Gantt by who changed tasks since** a date marks each task's row with the colour of the person who last changed it, with a legend under the Gantt.

**Who has it open.** With **Show who has it open** ticked, Datum Plan leaves a small note file next to the plan with only your name and when you opened it, and removes it when you close the plan. File › Info lists the others who have it open now. It is a heads-up, not a lock: a note left behind after a crash is ignored after twelve hours.

**Cloud drive copies.** When two computers save at the same moment, a cloud drive may keep a second file ("Plan (Anna's conflicted copy).dplan"). Datum Plan mentions it once, and File › Info offers **Compare…** to take its changes in.

If the plan is open with no unsaved changes when someone else saves it, it reloads by itself (Ctrl+Z goes back); with unsaved changes, you are asked as above.

## AI Link: an AI assistant works on your plan

**Home › AI Link** lets an AI assistant on your computer read and change the plan you have open, while you watch, through the Model Context Protocol (MCP). It works with the Claude Desktop app (and Claude Code), with your own account; no API key is needed. You ask in plain words; the assistant does it in Datum Plan.

1. **Turn on.** Home › AI Link › **Turn on**. Only an assistant on this computer can reach the plan, with a key that changes each time; nothing listens while it is off. The status bar shows **AI Link on**. It stays on for the next start until you turn it off.
2. **Add to Claude Desktop** (once). Datum Plan saves a Claude Desktop extension, **Datum Plan.mcpb**, in your Downloads folder and shows it. Open Claude Desktop › Settings › Extensions, drag the file onto that page and click **Install**. Nothing to edit. (On some computers Claude Desktop opens the file by itself; then just click Install.) Don't ask the assistant to install Datum Plan for you: it cannot, and it may try to look at your screen instead. If Claude Desktop can also use your computer (Settings › Capabilities), turn that off to keep it to the AI Link's tools. The extension keeps working after Datum Plan updates. (Other ways, under the dialog's last section: write Claude Desktop's settings file by hand.)
3. **Ask.** In Claude Desktop, Settings › Extensions shows Datum Plan switched on. Start a new chat and ask, for example: *"What plan is open in Datum Plan, and what is its finish date?"* Claude asks before it uses each tool the first time: choose **Always allow** for the tools you are happy with.

Then ask anything about the plan shown, for example:

- *"Which tasks are late as of today, and by how much?"*
- *"Add a 3-day pump test after task 24, linked finish-to-start, and link handover to it."*
- *"Set Site survey to 100%, finished on 26 November."*
- *"Check the schedule and list the tasks without logic."*
- *"Why did the finish move since the baseline?"*, *"Write a short status summary."*

Each change Claude makes shows at once, with a note at the bottom, and is one **Undo** step ([[Ctrl+Z]]). Claude works on the plan in the tab shown (it can also list the open plans and switch tabs), keeps to the same rules as you (a locked baseline stays locked), and never saves the file unless you ask it to. Claude can read the schedule, the checks, the S-curve, the risk results, the look-ahead and the sheets, and add, change, link, delete and update tasks, set the status date and type in sheets. It can also manage resources and assignments, calendars and their holidays, activity codes, custom fields, constraints, deadlines and notes, run any filter, and indent, outdent or move tasks: *"Add a Rigger resource at 300% and assign it to the lifting tasks"*, *"Add a shutdown from 24 to 26 December to the project calendar"*, *"Code tasks 12 to 18 as Area U-100"*. And it works with the risk register, delay events and delay analysis, snapshots, the period report, the milestone trend, earned value, resource usage, the health settings, levelling, Update Project and the constraint log: *"Add a risk that the vendor drawings come 10 days late on task 6"*, *"Take a snapshot for week 47 and write the monthly report"*. It also keeps the contract, document and procurement registers, compares tasks with a baseline, builds and formats sheets and dashboards, formats the task sheet, and saves exports to your Downloads folder: *"Log revision B of V-001, returned Code 2"*, *"Add a dashboard with SPI, CPI, progress and the S-curve"*, *"Export the plan as Project XML"*. Claude also follows a task's path, sets the project's details, adds recurring tasks and works with rules of credit and task steps. It can also change what the window shows: *"Show the Tracking Gantt"*, *"Filter to late tasks and group by Area"*, *"Zoom to the whole project"*, *"Select task 24"*, *"Open the plan Documents\\Plans\\Unit 100.dplan"*; these change only the view, never the plan. And it sets the project up: *"Start the project on 1 December on the six-day calendar, 10 hours a day"*, *"Rename Text1 to Vendor"*, *"Colour negative float red"*, *"Record John's leave 20–24 December"*, *"Replace Pump with Compressor in every task name"*. In Sheets it works like you would: *"Insert 3 rows above row 5"*, *"Merge A1:D1 and freeze the top row"*, *"Sort the vendor list by value, largest first"*, *"Remove duplicate vendors"*, *"Colour values above 150 orange"*, *"Put the client's logo at E1"*. With several plans: *"Make Commissioning wait for Mechanical Completion in the Construction plan"*, *"Which linked tasks moved?"*, *"Make a scenario with the piling done in two shifts and tell me what changes"*, *"Which resources are over capacity across the portfolio?"*. And to finish: *"Make a monthly client report with the key figures, the S-curve, the milestones and a summary, and save it as a PDF"*, *"Print the Gantt on A3, two pages wide, with the client's logo on the right"*. When Datum Plan gets new tools, Claude has them in its next new chat; nothing needs installing again. Datum Plan also gives Claude three ready-made requests, Plan a project, Status report and Schedule review, shown where Claude Desktop lists an extension's prompts.

**Claude Code.** The AI Link dialog has a **Claude Code** box with two commands; copy one and run it once in a terminal:

- **The plan open here**: `claude mcp add --scope user datum-plan -- "…\Datum Plan.exe" --mcp`. With the AI Link on, Claude Code works on the plan in the window, as Claude Desktop does.
- **Plan files, without this window**: `claude mcp add --scope user datum-plan-files -- "…\Datum Plan.exe" --mcp-file`. Claude Code opens a .dplan, Project XML or XER file itself (*"Open C:\Plans\Unit 100.dplan and list the late tasks"*) or starts a new plan, and has every plan tool: tasks, resources, calendars, progress, baselines, risk, earned value, sheets and the registers. Nothing is written until you ask: it saves to the plan's own file, saves as a new .dplan (an existing file is replaced only when you agree) or exports. Add a file after `--mcp-file` to open it at the start.

## Command line

The command line runs a plan's routine work from a script or a scheduled job, with no window: the period update, the health and threshold checks, conversions, baselines, levelling, comparisons and report packs. It comes two ways, with the same commands: **datum-cli.exe** (on the Releases page, beside the installer), and the installed app itself, `"Datum Plan.exe" --cli COMMAND …`, so a computer with only the app needs no second download. Every change is one of the engine's named operations, the same ones the window sends.

| Command | What it does |
|---|---|
| `update FILE --status-date D` | Update Period without the window: progress from a sheet (`--progress`, in the columns of **Update from Spreadsheet**: Activity ID, Actual start, % complete, Actual finish, Remaining duration…), timesheet hours (`--hours`), the new status date, the reschedule and the threshold check, and the period closed with `--close`, all as one operation. It prints the finish before and after, tasks started and finished, and issues raised and cleared. `--dry-run` shows the result and saves nothing; a row that would clear progress already recorded needs `--clear-progress`. |
| `check FILE` | The health score and checks, and the threshold rules at the status date. `--fail-on high` (the default), `medium`, `low`, `any` or `none`, and `--min-health N`, decide the exit code. |
| `convert IN OUT` | Any format the engine reads (.dplan, .xml, .xer, .pmxml, .mpx, .mpp, .csv, .xlsx, .json) to any it writes (.dplan, .xml, .xer, .pmxml, .mpx, .csv, .xlsx, .json, .html, .ics), by extension. It lists what was read and what the output cannot hold, as the import report does. A task list in CSV or a workbook has its columns guessed from their headings. |
| `baseline FILE [--n N]` | Saves the current dates as baseline N (0 to 10); one the plan has already is replaced only with `--replace`. |
| `level FILE` | Levels resources and says how far the finish moved. |
| `optimise FILE` | Resource-constrained optimisation: the shortest finish, the lowest peak and the balance against today's levelling, what holds the finish and what one more unit would gain; `--objective finish\|peak\|balanced`, `--budget MS`, `--iterations N`, `--seed N`, `--finish-by DATE`; with `--save OUT` or `--in-place` the picked option is written as levelling delays. |
| `lob FILE` | The line of balance: a flow line per trade through the locations of one level, each trade's production rate, and the warnings; `--level N`, `--group resource\|wbs\|code:NAME`, `--buffer DAYS`, `--buffer-locs N`, `--one-trade`, `--gap DAYS`. |
| `takt FILE --spec SPEC.json` | Takt planning: generates (or updates, by its name) a takt train from a JSON spec (`{"name", "zones": [ids or names], "takt", "start", "wagons": [{"name", "takts", "crew", "res", "buffer"}]}`) and prints its takt grid; with `--save OUT` or `--in-place` the tasks are written. |
| `link4d FILE` | The 4D link with Datum Layout: the model's objects and how many are linked (by hand, by rules, found by tag), the rules and the checks; `--model M.dlayout` reads (or re-reads) the model and lists what changed, `--export OUT.d4d.json` writes the 4D file, `--check` exits 1 when a check finds something, `--save OUT` or `--in-place` keeps a re-read model, `--json`. |
| `compare A B` | The change record from plan A to plan B: the finish, then each change of dates, durations, links, progress and the critical path. |
| `run SCRIPT.json` | A batch of steps over one or more plans (see below). |
| `ledger FILE [--period N]` | The closed periods and the change ledger of one (the last by default): its figures as closed and corrected, what was missing or stale, and the tasks that moved with their drivers; `--export OUT` writes it as .xlsx, .ods or .csv. |
| `quality FILES\|DIR` | The quality benchmark of several plans (a folder's, or a master with its subplans) side by side, with each plan's trend; `--md OUT` writes it as Markdown. |
| `verify [DIR]` | Runs the reference corpus (see *Quality and verification*); exit 1 when a value fails. |
| `info`, `schedule`, `report`, `projects`, `apply`, `export`, `risk`, `lookahead`, `pack` (`--period N` for a closed period), `hours`, `hours-import`, `budget`, `issues`, `views`, `new`, `templates`, `ops` | As before: facts, the task list, an import report, operations, exports, the risk analysis, report packs, timesheets, the budget, the issues register and the views. |
| `mcp [FILE]` | Gives an AI assistant the same plan tools as `--mcp-file` above. |

Every command takes `--help` (its options and the JSON fields it writes, from the same table the command reads), `--quiet` (nothing but errors; the exit code tells the result) and `--project ID` (the project of an XER file that holds several; `projects FILE` lists them). With `--json`, `update`, `check`, `convert`, `baseline`, `level`, `optimise`, `lob`, `takt`, `link4d`, `compare`, `run`, `budget`, `issues`, `views`, `ledger`, `quality` and `verify` write JSON whose field names stay the same from release to release.

**Nothing is saved over unasked.** A command that changes a plan only shows the result unless `--save OUT` names a file (a .dplan, or any export format) or `--in-place` writes over the file it read. A .dplan is saved as the window saves it: written whole, then put in place, and refused when someone else saved the file in the meantime. A plan from a newer version of Datum Plan is refused with the same message as in the window.

**Exit codes.** `0` all is well; `1` a check found something at or above its level (`check`, `report --strict`, a step of a `run` script); `2` a usage, file or plan error, with a message saying which.

**Run scripts.** A script names the plans (a path, or a pattern such as `plans/*.dplan`) and the steps, taken in turn on each plan: any command that works on a plan (with its options without the `--`), `apply` with operations, `export` and `save`. `{name}` in a path is the plan's file name without its extension. Paths are read from the script's folder. The first step that fails stops the run, unless `"keep_going": true` (then the next plan goes on). Steps never save by themselves; a `save` step does (`true` for the plan's own file, or a file name). The log has a line per plan and per step.

```json
{
  "plans": ["plans/*.dplan"],
  "keep_going": true,
  "steps": [
    { "update": { "status_date": "2026-12-11", "progress": "progress/{name}.csv", "close": true } },
    { "check": { "fail_on": "high" } },
    { "pack": { "out": "out/{name} weekly.pptx", "template": "weekly" } },
    { "export": "out/{name}.xlsx" },
    { "save": true }
  ]
}
```

**A weekly job (Windows Task Scheduler).** Create a basic task, weekly on Friday evening, with the action *Start a program*: program `C:\Program Files\Datum Plan\Datum Plan.exe`, arguments `--cli run "D:\Plans\weekly.json" --quiet`, start in `D:\Plans`. The task's history shows the last run result: 0, 1 (a check found something) or 2. In a Command Prompt window, `start /wait "" "C:\Program Files\Datum Plan\Datum Plan.exe" --cli check plan.dplan` waits for the app and then `echo %ERRORLEVEL%` shows its code; datum-cli.exe needs no `start /wait`.

**A CI gate.** In a pipeline that keeps plans in a repository, fail the build when a plan breaches a High threshold or its health drops:

```yaml
- name: Check the schedule
  run: datum-cli check plans/unit-100.dplan --fail-on high --min-health 70
```

## Quality and verification

Datum Plan's numbers are checked against a **reference corpus**: small plans whose dates, floats, work, costs, earned value, man-hours and period records were worked out by hand, each value with the arithmetic that gives it. The corpus is in the source (`crates/core/tests/corpus`), one folder per case, in nine suites: critical path and date math, calendars, resources and work, baseline and earned value, several plans, exchange (XML and XER out and back), schedule risk, closed periods and the ledger, and reporting (the same figure in every output). Every build runs it.

`datum-cli verify` runs it on your computer (`--suite cpm` for one suite, `--json`, `--md RESULTS.md`): each case passes or fails value by value, with its source. Cases written by the project and cases supplied by someone else are counted apart and never added together, and a value whose reference has not been supplied is reported *not run*, never *pass*. The latest results, the benchmark times at 1,000, 10,000 and 100,000 tasks and how to submit a case of your own (an anonymised plan exported from another tool, with the values that tool gives) are published in the source under `docs/quality/`.

**One figure, the same everywhere.** The finish, baseline finish, variance, % complete, SPI, CPI, EAC, float, costs, open issues and man-hours come from one place in the engine, at a stated precision (dates as days, variance and float to 0.1 day, percentages to 0.1 %, indices to 0.01, money to the currency's decimals). The window, Sheets (`=INDEX(Figures[Text],MATCH("spi",Figures[Key],0))`, or names such as `=SPI`), the exported workbook (its *Figures* sheet), the report packs and `datum-cli info` show the same text; a figure that cannot be worked out (no baseline, no costs, an empty plan, nothing assessed) shows — in every one of them.

## Help in the app

![The Help tab.](img/help-tab.png)

1. **Learn:** **Guide** (this guide), **Getting Started** (a short tour), **Glossary** (planning terms explained), **What Is This Tool?** (every ? card in one list), **Shortcuts** and **Tell Me**.

![Help › Guide.](img/guide-dialog.png)

1. Choose **English** or **中文**. The guide downloads from GitHub, is checked, saved in your Downloads folder and opened.

## Glossary

| Term | Meaning |
|---|---|
| Activity ID | A task's short code, such as A1020. |
| Baseline | A saved copy of the agreed plan, to compare progress against. |
| Constraint | A date that holds a task, such as Start No Earlier Than. |
| Critical path | The chain of tasks that decides the finish date; if one slips, the project finishes late. |
| Duration | Working time a task takes, such as 5 days. |
| External predecessor | A task in another plan that this task waits for. |
| Earned value, SPI, CPI | Progress measured in money or hours. SPI below 1 is behind schedule, CPI below 1 is over budget. |
| Earned schedule, SPI(t) | Progress measured in time: when the plan expected the work done so far. |
| Float (slack) | How long a task can slip without delaying the finish (total float) or the next task (free float). |
| Lag, lead | Waiting time on a link (lag), or overlap (lead, a negative lag). |
| Levelling | Delaying tasks so nobody has more work than hours. |
| Look-ahead | The work of the next few weeks, checked for readiness. |
| Milestone | A task of zero duration that marks an event. |
| P50, P80 | Finish dates that 5 or 8 out of 10 risk-analysis runs meet. |
| Resource calendar | A person's own working week and leave; when switched on, it decides when their work is done. |
| Rules of credit | Weighted steps that measure physical progress. |
| Status date | The day progress is measured to. |
| Summary task | A task that groups others; its dates come from them. |
| WBS | Work breakdown structure: the outline of the work. |

## Shortcuts and troubleshooting

| Keys | Action |
|---|---|
| [[Insert]] | New task |
| [[Delete]] | Delete tasks |
| [[F2]] or [[Enter]] | Edit the cell |
| [[Ctrl+Up]] / [[Ctrl+Down]] (while editing) | Step a duration or number up or down |
| [[Alt+Shift+→]] / [[Alt+Shift+←]] | Indent / outdent |
| [[Ctrl+F2]] | Link the selected tasks |
| [[Shift+F2]] | Task information |
| [[Ctrl+C]] [[Ctrl+X]] [[Ctrl+V]] | Copy, cut, paste (also with other spreadsheets) |
| [[Ctrl+Z]] / [[Ctrl+Y]] | Undo / redo |
| [[Ctrl+S]] / [[Ctrl+O]] / [[Ctrl+P]] | Save / open / print |
| [[Ctrl+K]] | Tell me what you want to do |
| [[Ctrl+Alt+D]] / [[Ctrl+Alt+B]] / [[Ctrl+Alt+U]] | Status Date / Set Baseline / Update Period |
| [[Alt]], then letters | KeyTips: open a tab and run its commands from the keyboard |
| [[Ctrl+Tab]] / [[Ctrl+W]] | Next plan tab / close the plan shown |
| [[Ctrl]] + mouse wheel | Zoom the timescale |

**Windows protected your PC** on the first install: click **More info**, then **Run anyway**.

**A date did not move as expected.** Check the task's constraint and its links in the details pane (**Predecessors** tab), and whether it is set to **Manually Schedule**.

**Something went wrong.** Datum Plan stops that action and leaves your plan as it was. Details are written to `crash.log` in Datum Plan's data folder (`%APPDATA%\com.edgarmendonca.datumplan`). Please report it with **Help › Report an Issue**; nothing is sent automatically.

**Questions and ideas** are welcome on GitHub: github.com/Edgar-Mendonca/Datum-Plan/issues.
