# Try it: takt, the line of balance and the 4D link

Two example plans in **File › New** show Datum Plan's location-based planning and its 4D link with
Datum Layout. Each opens a few weeks into the work, with a note at the bottom right of each view that
explains what you see (hide them with ×; **Help › Tutorial Notes** brings them back). The steps below
go through both. They take ten minutes each.

Files in this folder:

| File | What it is |
| --- | --- |
| `pumps.dlayout` | A sample plant model: a copy of Datum Layout's example *Pump suction and discharge* (File › Examples in Datum Layout), as Datum Layout 0.4.14 writes it. Both apps are MIT-licensed. |
| `pumps.d4d.json` | The 4D file the example plan **Plant construction: 4D** writes for it (format: [`../formats/4d-link.md`](../formats/4d-link.md)). A test checks that the example still writes exactly this file. |

## 1. Building fit-out: takt and line of balance

A four-storey office building, two zones a level (Building › Level 1–4 › Zones 1A to 4B), planned as
a takt train: five trades (Partitions, MEP first fix, Boarding, Finishes, Fit-out) through the eight
zones, one takt of 5 working days each, with a buffer takt after the services for the inspection. A
baseline was saved, then four weeks of progress: the partitions on zone 2A took longer (8 days, 60 %
done) and the services crew started there anyway.

1. **File › New**, choose **Building fit-out: takt and line of balance** under Templates (Construction).
2. **The plan.** In the Gantt chart, each trade has a summary and a task per zone; the **Location**
   column shows each task's zone and the Trade code its trade. **Schedule › Locations** shows the
   breakdown and the tasks in each location.
3. **Tracking.** The Tracking Gantt compares now with the baseline: everything after the partitions
   in zone 2A has moved.
4. **The line of balance.** **Schedule › Line of Balance**. The zones go up the side, time along the
   bottom, one line per trade through each zone's start and finish: solid is the baseline, dashed is
   now. A steeper line is a faster trade; lines that come together are trades that will meet.
5. **The warning.** Beside the chart: *MEP first fix catches up with Partitions at Zone 2A*. The
   services started in a zone the partitions had not left. Click the warning to select the two tasks;
   double-click to see them in the Gantt chart.
6. **The rates.** Under the chart, each trade's production rate in m² per working day: planned, now and
   achieved to the status date. Type **60** in **What if the rate were** for Partitions: the dotted line
   shows its new finish and whether the trade behind would still catch it. Nothing in the plan changes.
7. **Change the takt time.** **Schedule › Takt Planner**, choose **Fit-out train**, set **Takt time** to
   4 and press **Update**. The same tasks change (nothing is duplicated), and the work already done keeps
   its actual dates. **Ctrl+Z** takes the change back in one step.

The same from the command line: `datum-cli lob fitout.dplan` (the lines, rates and warnings) and
`datum-cli takt fitout.dplan --spec train.json` (a train from a JSON spec).

## 2. Plant construction: 4D

The construction of Datum Layout's example plant *Pump suction and discharge*: a tank (T-101), a duty
and standby pump pair (P-101A, P-101B), two 8" suction lines with strainers, a 6" discharge header and
two 4" discharge lines with check and gate valves. The plan runs from mobilisation and foundations
through setting the tank and pumps, the piping line by line, the valves, hydrotest and commissioning.
Its tasks are linked to the model's 17 objects: the tank by hand, the rest by six rules on kind and line
number. A baseline was saved, then four weeks of progress; the first suction line is behind.

1. **File › New**, choose **Plant construction: 4D**. Save the plan in a folder of its own.
2. **Open the model.** **Schedule › 4D Link**. The top says *Pump suction and discharge*, `pumps.dlayout`,
   *17 objects: 17 linked (1 by hand, 16 by rules), 6 rules*. The plan keeps the objects, so this works
   without the file. **Save Sample Model** writes `pumps.dlayout` beside the plan; **Re-read** then
   reads it from there and lists what changed (nothing, the first time).
3. **The objects.** Each row is an object of the model with its type (equipment, line, component),
   kind (tank, pump, line, tee, strainer, gate, check), the line a component is on, and the task that
   builds it. An untagged valve or fitting is named after its line and kind: `4"-P-1003-CS1/gate1`.
   Filter by kind (say, pump) or Not linked.
4. **The rules.** The **Rules** tab: pumps to *Set pumps*; strainers, gate and check valves to
   *Strainers and discharge valves*; each line, with the tees on it, to its piping task, by a line
   pattern such as `*-1001-*`. The first rule that matches an object links it, so the valve rule comes
   before the line rules. Change a pattern and watch the **Objects** column.
5. **The checks.** The **Checks** tab: every object is linked; one task under Mechanical and Piping has
   no objects (*Align pumps and couplings*, work on objects that are already set), because the settings
   ask for the tasks under those two summaries to have objects. **Show Its Tasks** selects it.
6. **Scrub the date slider.** The **Preview** tab opens on the status date: 9 objects not started,
   5 in progress (the first suction line and its tee, the header and its two tees), 3 complete (the tank
   and the pumps). Move the slider, step a day or a week, or press **Play**. Switch to **Planned** to see
   the baseline: on the status date the first suction line was planned at 50 %, it is at 25 % now.
7. **Export the 4D file.** **Export 4D File…** writes `<plan>.d4d.json` beside the plan: the linked
   tasks with their planned and current dates and the working calendar each runs on (so the model
   shows the same % as the plan), and each object with its task, role and how it was linked. Tick **Write the 4D file on save and Update Period** to keep it up to date.
8. **Open it in Datum Layout** (once Datum Layout reads the 4D file): open the same plant, open the 4D
   file, and play the build sequence on the model.

**A fresh copy of the example.** Datum Layout gives a copy of its example new uids. Save the example from
Datum Layout as `pumps.dlayout` beside the plan and **Re-read**: every object is still linked, the rules
by kind and line number, and the tank (linked by hand) *found by tag*. The re-read reports 17 objects
found by tag.

**Roles.** A link has a role: **Build** (the object appears when the task finishes), **Temporary** (it is
there from the task's start to its finish, such as scaffolding or a temporary spool) or **Remove**
(it is taken away when the task finishes). Tick an object, choose a role and **Set Role**.

The same from the command line:

```text
datum-cli link4d pumps.dplan --model pumps.dlayout --export pumps.d4d.json --check
```

`--check` exits 1 here: the example keeps one task with no objects on purpose.
