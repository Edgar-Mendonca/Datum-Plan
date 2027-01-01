# Engine benchmark

Times and memory of the scheduling engine on synthetic plans of 1,000, 10,000 and 100,000 tasks: chains of 49 tasks of 1 to 5 days under a summary every 50 rows, finish-to-start links. They are measurements on one machine, not a comparison with any other program; derive targets from them only after runs on your own hardware.

## How it was run

```
cargo run -q --release -p datum-core --example bench -- 1000
cargo run -q --release -p datum-core --example bench -- 10000
cargo run -q --release -p datum-core --example bench -- 100000   # npm run bench
```

| | |
|---|---|
| Date | 2026-12-29 |
| Version | Datum Plan 0.14.14 (development build of the release branch) |
| Hardware | Intel Xeon processor at 2.10 GHz, 4 threads, 15 GB memory (a shared cloud machine: times vary by ±20 %) |
| System | Linux x86_64, Rust 1.101.0, release profile |

Wall time of one run each, as the benchmark prints it. *Peak memory* is the high-water mark of the whole benchmark process (it holds several copies of the plan, the sheets and the levelling cases at once).

## Results

| | 1,000 tasks | 10,000 tasks | 100,000 tasks |
|---|---|---|---|
| Schedule (CPM) | 0.8 ms | 10.5 ms | 151 ms |
| All fields worked out (calc) | 1.1 ms | 13.0 ms | 174 ms |
| Task sheet rows (grid) | 2.2 ms | 22.3 ms | 201 ms |
| Check Schedule (24 checks) | 1.7 ms | 20.1 ms | 237 ms |
| An edit, the first / the next | 2.3 / 1.3 ms | 30.0 / 18.7 ms | 426 / 248 ms |
| Save / open (.dplan) | 15.5 / 17.7 ms | 50.2 / 106 ms | 124 / 398 ms |
| Headline figures (all 21) | 1.2 ms | 17.3 ms | 284 ms |
| Headline figures shown with each edit | 0.03 ms | 0.4 ms | 10.4 ms |
| Close a period (no earlier period, no baseline) | 3.8 ms | 51.5 ms | 976 ms |
| Close a period with its change ledger (98 % of tasks moved; 10,000 lines kept) | 6.1 ms | 77.8 ms | 1.32 s |
| An edit after the close | 2.6 ms | 29.8 ms | 302 ms |
| Report pack for the past period (title, figures, ledger) | 3.4 ms | 39.5 ms | 233 ms |
| Change ledger to a workbook | 8.0 ms | 84.2 ms | 103 ms |
| `update --dry-run` / `update --save` (progress for up to 2,000 tasks, period closed) | 42 / 82 ms | 229 / 377 ms | 3.21 / 5.48 s |
| `check` | 7.1 ms | 81.5 ms | 989 ms |
| Peak memory of the whole run | 177 MB | 345 MB | 1,765 MB |

`datum-cli verify` on the whole reference corpus (54 cases, 195 values) takes about 0.1 s.

The ledger run keeps the first 10,000 moved tasks (critical first, then by how far they moved) and counts them all. The edit cycle at 100,000 tasks is the same as in 0.14.13 (445 / 254 / 244 ms there).

## Resource optimisation

`ONLY=optimise cargo run -q --release -p datum-core --example bench` runs the optimiser alone on chains of 50 tasks of 1 to 4 days, two chains per person (everyone overbooked), with the default settings (3 s time budget, candidates by the plan's size). A candidate is one forward placement and its forward-backward justification (up to five placements). *Memory* is the high-water mark of the run up to and including that size.

| | 1,000 tasks, 10 people | 10,000 tasks, 100 people | 100,000 tasks, 1,000 people |
|---|---|---|---|
| Whole run (search, then each option checked on the real schedule) | 1.14 s | 1.77 s | 5.79 s |
| Candidates tried (of those planned) | 150 of 150 | 30 of 30 | 4 of 12 (time budget reached) |
| Time per candidate | 7.5 ms | 53 ms | 0.92 s |
| Shortest finish found, working days after the unlevelled finish | +64 | +70 | +83 |
| Today's levelling, the same | +104 | +109 (estimated) | +105 (estimated) |
| Memory | 13 MB | 49 MB | 387 MB |

Today's levelling is run pass by pass up to 5,000 tasks; above that it is estimated by the same placement in the levelling order (Level All itself took 16 s at 10,000 tasks on this plan).

## Line of balance and takt planning

`ONLY=lob cargo run -q --release -p datum-core --example bench` generates a takt train of 20 trades (1 to 3 takts each, a buffer takt after every fourth) through n / 20 zones (ten zones a level), generates it again (every task matched, none added), then draws its line of balance with the buffer and one-trade checks on.

| | 1,000 tasks (50 zones) | 10,000 tasks (500 zones) | 100,000 tasks (5,000 zones) |
|---|---|---|---|
| Generate the train (one operation: the tasks, the links, the schedule) | 2.4 ms | 24 ms | 420 ms |
| Generate it again (all tasks updated, none added) | 1.9 ms | 21 ms | 336 ms |
| Line of balance (the window's payload) | 0.6 ms | 3.8 ms | 40 ms |
| Lines × locations drawn, payload | 20 × 50, 158 KB | 20 × 50 (the levels), 198 KB | 20 × 300 (the first 300 levels), 970 KB |

The line of balance is worked out per location and trade in the engine: the window gets at most 40 lines (those with the most tasks) and 300 locations at a level (Automatic picks the deepest level with at most 300), whatever the plan's size. At 100,000 tasks the first version took 1.1 s and sent 15 MB (a cell per zone and trade, and a search per cell for the warnings); the limit and a row index brought it to 40 ms and under 1 MB. Nothing was added to what an edit sends, so the edit cycle is as before.

## The 4D link

`ONLY=4d cargo run -q --release -p datum-core --example bench -- N` builds a plan of N tasks and a model of 2N objects (N/5 equipment, N/5 lines with eight valves and fittings each, twenty areas) written as a `.dlayout`, reads it into the plan, links it by rules (a literal line number for every hundredth line, two kinds, a wildcard on the rest) and by hand (every tenth piece of equipment, in ten edits), then times the dialog's parts, the 4D file, an edit and the plan saved and opened.

| | 10,000 tasks, 20,000 objects | 100,000 tasks, 200,000 objects |
|---|---|---|
| Read the model file | 45 ms | 287 ms |
| Into the plan (one operation, with the schedule) | 55 ms | 522 ms |
| A link by hand (one edit) | 39 ms | 360 ms |
| Resolve the links (uid, tag, rules) | 29 ms | 282 ms |
| Checks | 1.1 ms | 8.9 ms |
| The dialog's object list (gates: 500 of 20,000 sent) | 39 ms, 82 KB | 293 ms, 103 KB |
| Preview on a date (counts by area and kind) | 30 ms, 13 KB | 248 ms, 14 KB |
| The 4D file | 53 ms, 5.7 MB | 354 ms, 33 MB (one line) |
| An edit with the model in the plan (without it) | 31 ms (35 ms) | 292 ms (306 ms) |
| Save, open (the plan's size) | 34 ms, 47 ms (3.8 MB) | 185 ms, 500 ms (39 MB) |

The objects are shared between the copies each edit keeps for Undo, and the window is sent only the model's name with each edit (the dialog asks for its objects, at most 500 at a time), so an edit costs what it did without a model. The first version wrote each object as a JSON object in the plan (67 MB at 200,000 objects) and the 4D file indented (56 MB, 1.5 s): objects are now one line of text each in the plan, the 4D file is written from typed records, and on one line above 20,000 objects.

## What changed while measuring

Two searches that grew with the square of the plan were found and fixed in this release:

- The day progress is measured at was worked out again for each task when the plan has no status date: period reports, the Project Dashboard and the headline figures took 35 s at 100,000 tasks; now 55 ms for the period report.
- What drives each moved task was found by searching every link once per task (the change record, the period result, the ledger): closing a period with its ledger took 59 s at 100,000 tasks; now 1.3 s.
