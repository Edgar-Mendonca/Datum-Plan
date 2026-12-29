<div align="center">

<img src="docs/brand/datum-plan-icon.svg" width="84" alt="Datum Plan">

# Datum Plan

**Project planning and control for engineers: from one task list to a master schedule and its packages.**<br>
A small, fast desktop app for Windows. Local and private, with an AI Link.

[![Latest release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Plan?label=release&color=0B5CAD)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Edgar-Mendonca/Datum-Plan/ci.yml?label=CI&logo=githubactions&logoColor=white)](https://github.com/Edgar-Mendonca/Datum-Plan/actions/workflows/ci.yml)
[![Downloads](https://img.shields.io/github/downloads/Edgar-Mendonca/Datum-Plan/total?color=0B5CAD)](https://github.com/Edgar-Mendonca/Datum-Plan/releases)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-0B5CAD)](LICENSE)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0B5CAD)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest)
[![Languages](https://img.shields.io/badge/languages-EN%20%C2%B7%20%E4%B8%AD%E6%96%87%20%C2%B7%20%E6%97%A5%E6%9C%AC%E8%AA%9E%20%C2%B7%20FR%20%C2%B7%20ES-0B5CAD)](#five-languages)
[![AI Link: MCP](https://img.shields.io/badge/AI_Link-MCP_%C2%B7_221_tools-D97757)](#ai-link)
[![Rust](https://img.shields.io/badge/Rust-engine-B7410E?logo=rust&logoColor=white)](crates/core)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-0B5CAD?style=for-the-badge)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest)
[![Guide (PDF)](https://img.shields.io/badge/Guide_(PDF)-22B8E6?style=for-the-badge)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest/download/DatumPlan-Guide-en.pdf)
[![指南 (PDF)](https://img.shields.io/badge/%E6%8C%87%E5%8D%97_(PDF)-22B8E6?style=for-the-badge)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest/download/DatumPlan-Guide-zh.pdf)
[![What's new](https://img.shields.io/badge/What%27s_new-0C1A2B?style=for-the-badge)](CHANGELOG.md)
[![Report an issue](https://img.shields.io/badge/Report_an_issue-C0392B?style=for-the-badge)](https://github.com/Edgar-Mendonca/Datum-Plan/issues/new)

</div>

<img src="docs/images/gantt.png" alt="Datum Plan: the ribbon, the timeline, the task sheet and the Gantt chart" width="100%">

Datum Plan is a complete scheduling and project-controls tool with its own critical path engine, written from scratch in Rust. Planning, scheduling, resources and man-hours, cost, progress, earned value, risk, delay analysis, registers, spreadsheets, dashboards and reports live in one window and one file. It is built for planners and project engineers in engineering, procurement and construction, and it is just as at home on a single small plan.

About 7 MB to install. No account, no cloud, no telemetry: your plans stay on your computer.

## Highlights

<table>
<tr><td width="50%" valign="top">

**A schedule you can check**<br>
Critical path to the minute: working calendars and holidays, task and resource calendars, every link type with leads and lags, all constraints, deadlines, longest path and float paths, one critical path or one for each chain that ends. Checked against a published reference corpus of hand-worked cases (critical path, calendars, resources, earned value, several plans, exchange, risk, closed periods, reporting), each value with its arithmetic: `datum-cli verify` runs it, and the results are in [docs/quality](docs/quality/RESULTS.md). Cases from other tools can be submitted as independent cases; none are published yet, so no agreement with another tool is claimed.

</td><td width="50%" valign="top">

**Projects made of plans**<br>
A master schedule with its packages in separate files, links between plans, a combined view, man-hours by package and discipline. Links are safe: every plan has a permanent identity, Update Links shows what will move before anything changes, never guesses between two files of the same name, and names any loop of links across plans.

</td></tr>
<tr><td valign="top">

**Progress and control**<br>
Status date with **Keep Dates** (unfinished work stays on plan until you update it, or moves after the status date as a forecast), Mark on Track to two decimals, eleven baselines with a lock, earned value and earned schedule, S-curves, weekly and monthly progress reports, progress from a spreadsheet, rules of credit, a look-ahead with its constraint log.

</td><td valign="top">

**Registers in the plan**<br>
Contract dates and payment milestones, the vendor document register (review cycles, return codes, transmittals), procurement and expediting, and an HSE log (LTIFR, TRIR, the incident pyramid), each tied to the schedule and its progress. Switch on only the ones you use.

</td></tr>
<tr><td valign="top">

**Risk and quality**<br>
Monte Carlo schedule risk (P50, P80, P90, criticality, drivers), a risk register, critical chain with buffers and a fever chart, delay analysis (five methods), 25 schedule checks with a health score and its trend, and an Indicators column that shows each task's state at a glance.

</td><td valign="top">

**Reports, sheets and printing**<br>
Dashboards you lay out yourself, a report builder, spreadsheet tabs with 490 functions that read the schedule live by name, and print or PDF from every view with your logo and your client's.

</td></tr>
<tr><td valign="top">

**Files that travel**<br>
Project XML and XER both ways (an XER with several projects lets you choose one), plus PMXML, MPX, workbooks with formulas, CSV, ODS, JSON, HTML and iCalendar. Every import ends with a report: what was read, what was changed or left out, and whether each task got the same dates as in the file.

</td><td valign="top">

**AI Link and automation**<br>
An AI assistant on your computer reads and changes the open plan through the Model Context Protocol (221 tools): *"Add a 3-day pump test after task 24 and link handover to it"*, *"Which tasks are late and why?"*. Every change is one Undo step. A command line and an MCP server work on plan files without the window.

</td></tr>
</table>

## Screens

<table>
<tr><td width="50%"><img src="docs/images/progress.png" alt="Weekly progress report"><br><sub><b>Progress reports</b>, weekly or monthly, with planned against actual.</sub></td>
<td width="50%"><img src="docs/images/manpower.png" alt="Man-hours by package and discipline"><br><sub><b>Man-hours</b> by package and discipline, planned against earned.</sub></td></tr>
<tr><td><img src="docs/images/tracking.png" alt="Tracking Gantt"><br><sub><b>Tracking Gantt</b> against any of eleven baselines.</sub></td>
<td><img src="docs/images/risk.png" alt="Schedule risk"><br><sub><b>Schedule risk</b>: how likely each finish date is, and why.</sub></td></tr>
<tr><td><img src="docs/images/hse.png" alt="HSE log"><br><sub><b>HSE</b>: monthly log, rates per million hours, the incident pyramid.</sub></td>
<td><img src="docs/images/dashboards.png" alt="Dashboards"><br><sub><b>Dashboards</b> laid out tile by tile.</sub></td></tr>
<tr><td><img src="docs/images/sheets.png" alt="Sheets inside the plan"><br><sub><b>Sheets</b> that read the schedule live by name.</sub></td>
<td><img src="docs/images/scurve.png" alt="S-curves"><br><sub><b>S-curves</b>: planned, actual and forecast.</sub></td></tr>
</table>

Also: Network Diagram, time-scaled Logic diagram, time-location (linear) view, Calendar, Task and Resource Usage, Resource Graph, Workload, Team Planner, Task Board, Milestones, Look-ahead, Checks, Delay Analysis, Contract, Documents, Procurement and Portfolio.

## Five languages

The window speaks **English, 简体中文, 日本語, Français and Español**: View › Language, or File › Options › Language. English is the default, and on first start Datum Plan asks once when Windows uses one of the others. Menus, dialogs, messages and help follow your choice, while column names, scheduling terms and codes (Total Float, SNET, SPI) and your own data stay in English unless you ask for them too, so a plan reads the same to everyone on the project. Month names and the language of printed pages are separate choices.

<img src="docs/images/languages.png" alt="Datum Plan in Simplified Chinese" width="100%">

## Install

1. Download `DatumPlan-x.y.z-setup.exe` from [Releases](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest).
2. Run it. It installs for your user account, with no administrator rights. The installer is not code-signed yet, so Windows may show *"Windows protected your PC"*: choose **More info › Run anyway**.
3. Later versions install from inside the app (**File › Home › Update now**, or the **Update available** badge), checked against the release's checksums.

## Your first plan in five minutes

1. **File › New**, pick a template (engineering, EPC, construction, software, research) or a blank project, and follow **Setup**: working days and hours, scheduling, the first tasks.
2. Type task names, durations (`5d`, `2w`, `0` for a milestone) and predecessors (`3`, `4SS+2d`); indent tasks to build the outline.
3. Assign people in Resource Names (`Design Engineer[50%]`).
4. **Progress › Set Baseline**, move the status date each period and record progress; choose whether dates are kept or move with **Progress › Keep Dates**.
5. **Progress › Progress Report** or **File › Print** to share it, or ask the AI Link: *"Write a short status report."*

The **Datum Plan Guide** covers everything step by step, with pictures: [English (PDF)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest/download/DatumPlan-Guide-en.pdf) · [中文 (PDF)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest/download/DatumPlan-Guide-zh.pdf). In the app: **Help › Guide**, **Tell me** (Ctrl+K) finds any command, and a glossary explains every term.

## AI Link

**Home › AI Link** connects an AI assistant on your computer (Claude Desktop for now, with your own account, no API key) to the plan you have open, through the Model Context Protocol.

- **Local only:** the link listens on this computer (127.0.0.1) with a key that changes each time, and only while you switch it on.
- **One click to set up:** it makes an extension for the assistant; click **Install**.
- **Safe by design:** the assistant reads before it changes, keeps to the plan's rules (a locked baseline stays locked), never saves unless you ask, and each change is one Undo step with a note.

Its 221 tools cover plans and tasks, links and progress, resources and calendars, codes and fields, checks and risk, delays, baselines, registers, levelling, sheets, dashboards and exports. Other apps that run local MCP tools may work with it too.

## Command line

`datum-cli` (on the [Releases](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest) page) works with plans without the window:

```bash
datum-cli info plan.dplan                    # dates, tasks, cost, critical tasks
datum-cli schedule plan.xer --csv            # every task with its dates and float
datum-cli report plan.xml --strict           # the import report; fails if dates differ from the file
datum-cli projects programme.xer             # the projects in an XER file
datum-cli info programme.xer --project P2    # choose one of them for any command
datum-cli apply plan.dplan --op '{"Set":{"uid":2,"field":"dur","value":"4d"}}' --save new.dplan
datum-cli export plan.dplan plan.xlsx        # any export format
datum-cli risk plan.dplan --runs 2000        # P50, P80, P90 finish
datum-cli mcp plan.dplan                     # an MCP server with every plan tool, on a plan file
```

## Dates you can trust

Every release is checked against hand-worked scheduling cases, plan files that carry their own dates, thousands of random plans and edits, damaged files, round trips through every exchange format, and a window with 100,000 tasks. Each release also runs the window's own tests against the real engine. Releases are small and frequent, and every one is listed in the [changelog](CHANGELOG.md).

## What's next

- A **project register** for programmes of master, package and sub-vendor plans: one map of every plan, its owner, revision and status, and a project tree to open any of them.
- A **guided period update** that keeps contractual, baseline, previous-forecast, current-forecast and actual milestone dates apart, and closes the period with its report.
- **Why did this date move?** Pick a task and two updates to see what changed on its driving path.
- Corrections to the new translations, from planners who use them.

Datum Plan stays local and private: no multi-user server, no cloud version, no telemetry.

## Build from source

You need Rust (stable) and Node.js 20 or later. On Linux, also install `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev`.

```bash
npm ci
npm run build:ui                             # the window (Vite + SolidJS)
cargo run -p datum-plan                      # run the app
cargo test --workspace                       # the engine's tests
npm run check:ui && node tests_ui/run.cjs    # type check and window tests (Playwright)
npm run build                                # the Windows installer (on Windows)
```

| Folder | What it holds |
|---|---|
| `crates/core` | The engine: scheduling, resources, cost, progress, risk, reports, file formats and the AI tools (pure Rust, unit-tested) |
| `crates/cli` | `datum-cli` |
| `src-tauri` | The desktop shell (Tauri 2), files, the AI Link |
| `ui/src` | The window (SolidJS), with the language catalogue in `ui/src/i18n` |
| `docs` | The guide (English and Chinese), the changelog's pictures, and [MEMORY.md](docs/MEMORY.md): architecture, decisions and the log of every release |

Datum Plan is part of [Datum](https://edgar-mendonca.github.io/Datum/), a family of engineering tools ([its page](https://edgar-mendonca.github.io/Datum/apps/plan)).

## Feedback

Found a bug or have an idea? [Open an issue](https://github.com/Edgar-Mendonca/Datum-Plan/issues/new), or use **Help › Report an Issue** in the app.

## Licence

MIT © 2026 Edgar Mendonca. Third-party notices are in [NOTICE](NOTICE).

File-format names are used only to describe file compatibility; they are trademarks of their owners.
