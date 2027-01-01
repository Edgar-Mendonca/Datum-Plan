# The 4D file (format 1)

What a schedule hands to the 3D model: which objects each task builds, puts up for a while or takes
away, with the tasks' planned and current dates, so the model can be played through the build sequence.
Datum Plan writes it (Schedule › 4D Link › Export 4D File, or beside the plan on every save when
**Write the 4D file on save and Update Period** is ticked, or `datum-cli link4d PLAN --export OUT`);
Datum Layout reads it. The format is open: anyone may read or write it.

A 4D file is one UTF-8 JSON file named `<plan>.d4d.json`, with LF line ends. A worked example:
[`docs/examples/pumps.d4d.json`](../examples/pumps.d4d.json), written by the example plan
**Plant construction: 4D** for the model [`docs/examples/pumps.dlayout`](../examples/pumps.dlayout)
(a copy of Datum Layout's example *Pump suction and discharge*).

## The file

| Key | Type | Meaning |
| --- | --- | --- |
| `app` | text | The program that wrote it, `"Datum Plan"` (for messages only). |
| `version` | text | Its version, e.g. `"0.14.17"` (for messages only). |
| `format` | number | `1`. A reader refuses a newer format. |
| `plan` | text | The plan's name. |
| `status_date` | text or null | The plan's status date (`YYYY-MM-DD`): progress is measured to the end of that day. |
| `calendar_day_minutes` | number | Working minutes in a day (480 for 8 hours), for showing durations in days. |
| `model` | object | The model the plan is linked to (below). |
| `tasks` | list | The tasks that have objects, in the plan's order (below). |
| `objects` | list | The objects linked to a task, in the model's order (below). Objects of the model that are in no task are not listed. |

Unknown keys are ignored, so a writer may add its own. Keys are written in the order of these tables;
a reader must not depend on their order. A model of more than 20,000 objects is written on one line (a third of
the size); smaller ones are indented.

## The model

| Key | Type | Meaning |
| --- | --- | --- |
| `file` | text | The model's file name (no folder), e.g. `pumps.dlayout`. |
| `name` | text | The plant's name as the model gives it. |
| `hash` | text | The model file's checksum when the plan last read it: `"fnv1a64:<16 hex digits>"`, FNV-1a 64 of the file's bytes with each CR LF read as LF. A reader that computes a different checksum for its own file knows the plan was linked to another version and says so (the links still work, by uid and tag). |
| `objects` | number | Objects in the model as the plan read it. |
| `linked` | number | Of those, how many are linked to a task (the length of `objects` below). |

## Tasks

| Key | Type | Meaning |
| --- | --- | --- |
| `uid` | number | The task's unique id in the plan (what `objects[].links[].task` names). |
| `id` | text | Its Activity ID, or its row number when it has none (for showing). |
| `name` | text | Its name. |
| `planned_start`, `planned_finish` | text | Planned dates: baseline 0 when the task has one, else the current schedule. `YYYY-MM-DDTHH:MM`, local time of the plan, no zone. |
| `start`, `finish` | text | Now: actual dates where recorded, the forecast for the rest. |
| `pct` | number | % complete (0–100) on the status date. |
| `critical` | boolean | On the critical path now. |
| `started`, `done` | boolean | Whether it has started (an actual start or any progress) and finished (an actual finish or 100 %). |

A task's finish is the instant its work ends (17:00 on an eight-hour day), not the next morning.

## Objects

| Key | Type | Meaning |
| --- | --- | --- |
| `uid` | text | The object's uid **in the model the plan last read** (Datum Layout's `uid`). |
| `tag` | text | Its tag; a line's number; an untagged valve or fitting on a line gets `"<line number>/<kind><n>"` (below). |
| `type` | text | `equipment`, `line`, `component` (a valve or fitting on a line), `member` (steel), `rack`, `deck` or `stair`. |
| `kind` | text | Equipment: the `.dlayout` kind (`pump`, `tank`, `vertical_vessel`, `exchanger`, …). A component: its kind (`gate`, `globe`, `check`, `ball`, `strainer`, `tee`, `reducer`, `flange_pair`, `support`, …). A member: its role (`column`, `beam`, `brace`). A line, rack, deck or stair: its type. |
| `area` | text | The name of the area it is in (left out when none). |
| `line` | text | A component: the number of the line it is on. |
| `links` | list | `{ "task": <uid>, "role": "build" \| "temporary" \| "remove" }`, one per task. |
| `how` | text | How its first link was found: `uid` (a link made by hand, found by the object's uid), `tag` (made by hand, the uid has changed and the object was found by type, kind and tag), `rule` (a rule matched it). |

### Finding an object in the model

The reader finds each object in its own model **by `uid` first**, then, when no object has that uid,
by **type, kind and tag** (the tag compared without case). Datum Layout makes new uids for a fresh copy
of a model (for example a copy of one of its examples), so the tag is what keeps such a copy linked. An
untagged component has no tag of its own: both apps name it `"<line number>/<kind><n>"`, where n counts
the components of that kind on that line in the line's item order from 1 (the first gate on
`4"-P-1003-CS1` is `4"-P-1003-CS1/gate1`). An object of the file found by neither is listed by the
reader as not in its model.

## States on a date

A date means the **end of that day**. Each link gives the object a state from its task's dates, planned
or now:

| Role | Before the task starts | While it runs | After it finishes |
| --- | --- | --- | --- |
| `build` | not started | in progress (with %) | complete |
| `temporary` | not started | temporary (there) | removed |
| `remove` | complete (it stands) | in progress (being taken away) | removed |

An object with several links takes its state from the link whose task **started last** by that date;
before any has started, from the first link's "before" state. So a tank built by one task and demolished
by a later one is not started, in progress, complete, in progress again and removed.

**Percent in progress.** Planned: the share of the task's working time (on the plan's calendar) gone by
the date. Now: a task under way is at its `pct` at the end of the status date; before that date it
rises evenly from its start, after it evenly from `pct` to 100 at its forecast finish. A reader that
has no calendar may use elapsed time; the states are the same either way.

**Timeline.** Every day on which a linked task starts or finishes (planned or now) is a step of the
timeline; a player may also step a day or a week at a time.

## The checks

Datum Plan checks the links and shows the results; a reader may show the same from the file and its own model:

- **Objects linked to no task**: objects of the model not in `objects`.
- **Links to objects that have gone**: objects of the file found neither by uid nor by tag.
- **Objects in two tasks at once**: an object whose links have different roles and whose tasks overlap now.
- In the plan only: tasks that should have objects and have none, and rules that match nothing.

## A worked example

From `docs/examples/pumps.d4d.json` (the plan **Plant construction: 4D**, status date 8 January 2027),
the task that lays the first suction line, the line itself, the strainer on it and the tank:

```json
{
  "app": "Datum Plan",
  "version": "0.14.17",
  "format": 1,
  "plan": "Plant construction: 4D",
  "status_date": "2027-01-08",
  "calendar_day_minutes": 480,
  "model": {
    "file": "pumps.dlayout",
    "name": "Pump suction and discharge",
    "hash": "fnv1a64:268663a1d052c9b1",
    "objects": 17,
    "linked": 17
  },
  "tasks": [
    {
      "uid": 12,
      "id": "A1110",
      "name": "Suction line 8\"-P-1001 with tee",
      "planned_start": "2027-01-07T08:00",
      "planned_finish": "2027-01-12T17:00",
      "start": "2027-01-07T08:00",
      "finish": "2027-01-13T17:00",
      "pct": 25,
      "critical": true,
      "started": true,
      "done": false
    }
  ],
  "objects": [
    {
      "uid": "e1c22dcf25765165-2",
      "tag": "T-101",
      "type": "equipment",
      "kind": "tank",
      "links": [
        {
          "task": 8,
          "role": "build"
        }
      ],
      "how": "uid"
    },
    {
      "uid": "1966f1297f34e7bc-5",
      "tag": "8\"-P-1001-CS1",
      "type": "line",
      "kind": "line",
      "links": [
        {
          "task": 12,
          "role": "build"
        }
      ],
      "how": "rule"
    },
    {
      "uid": "55869b578412f7d9-7",
      "tag": "8\"-P-1001-CS1/strainer1",
      "type": "component",
      "kind": "strainer",
      "line": "8\"-P-1001-CS1",
      "links": [
        {
          "task": 16,
          "role": "build"
        }
      ],
      "how": "rule"
    }
  ]
}
```

(Shortened: the file lists seven tasks and all 17 objects. The tank's task, uid 8, and the strainer's, uid 16, are among the six tasks left out here.)

On 8 January 2027, now, the line `8"-P-1001-CS1` and its tee are **in progress at 25 %**; as planned
they were at 50 % (two of the task's four working days). The strainer on the same line is **not
started**: a rule sends strainers, check and gate valves to *Strainers and discharge valves*. The tank
`T-101` was linked by hand (`"how": "uid"`); read against a fresh copy of the Layout example, whose uids
differ, it is found by `equipment`, `tank` and `T-101` and a reader shows it as found by tag.

Counts on that day, now: 9 not started, 5 in progress, 3 complete (the tank and both pumps), 0
temporary, 0 removed. The file's tests: `crates/core/src/link4d_cases.rs` in Datum Plan checks that the
example writes exactly this file.

## What a reader does with it

1. Reads the file, refuses a newer `format`, finds each object in its own model (uid, then type, kind and tag) and lists those it cannot find; warns when its model's checksum differs from `model.hash`.
2. Colours the model by state on the date chosen: not started, in progress, complete, temporary, removed, with a legend in those words. Datum Plan's preview uses grey, amber, green, purple and red for them.
3. Offers a timeline: a slider over the steps, Play, Pause, Step (to the next change, or a day or a week), Planned and Now, the date shown; and the objects in progress that day with their tasks and %.
4. May keep snapshots: the model as it stands on chosen dates, for reports.

Datum Layout will read format 1; Datum Plan writes it from version 0.14.17.
