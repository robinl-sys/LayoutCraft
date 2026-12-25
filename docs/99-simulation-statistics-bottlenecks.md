# 99. Simulation statistics, total waiting, bottleneck ranking and resource tabs (SIM-30 fourth slice)

Status: fourth and final slice of SIM-30 (Level 3 resource analysis) built 2026-12-25 in the simulation loop: population standard
deviation in every statistic, run total waiting, bottleneck ranking, activities served per resource and per-resource result tabs. Engine
core in `rust/layoutcraft-sim`, engine JSON in `layoutcraft-engine/src/simulation.rs`, the Process > Simulate window/CSV and en/de/es
labels in `layoutcraft-app`, MCP assertions in `layoutcraft-mcp`. No new MCP tool (tool count stays 135). This is LayoutCraft's own
product definition of simulation, not BPMN execution semantics or a conformance claim; results remain estimates from a seeded sample.
**SIM-30 is complete** with the limits below.

## What is built

- **Standard deviation in every statistic:** `Stats` gains `std_dev`, the **population** standard deviation over the recorded samples
  (`sqrt(sum((x - mean)^2) / count)`, computed with Welford's online algorithm), and `0` for one sample. It appears in throughput,
  activity wait/service/throughput and resource wait statistics at Levels 2 and 3. JSON statistics objects add `stdDev`; CSV statistics
  blocks add a `Std dev` column after each `Sum` column; the window's compact statistic cells show `min / mean ± std / max`.
- **Run total waiting:** `Level2Results.total_wait` is the sum of every activity's `wait.sum` in minutes. It is zero at Level 2 (no
  resource waits) and at Level 3 is the total time tokens waited for resources over all activity entries (interrupted and finished
  services alike; tokens cancelled while queued were never charged a wait). JSON adds `totalWait`; the CSV summary row adds `Total wait`
  after `Makespan`; the window shows a "Total waiting time (min)" line under the time summary.
- **Bottleneck ranking:** `ResourceResult.bottleneck_rank` is a 1-based rank among resources that were acquired at least once, sorted by
  utilisation descending, then resource waiting total (`wait.sum`) descending, then busy time descending, then resource id ascending. A
  resource that was never acquired has `None` (shown as `-`, not ranked). JSON adds `bottleneckRank` (null when unused); CSV adds a
  `Bottleneck rank` column; the resources table adds a rank column; the window adds a summary line naming rank 1 with its utilisation
  ("Bottleneck: Name (id) (utilization X%)."), or a plain line when no resource was acquired. This is a transparent product heuristic
  based on the run's measurements, not causal bottleneck detection.
- **Activities served:** `ResourceResult.activities` lists the ids of timed activities that acquired the resource, in first-acquisition
  order and without duplicates. JSON adds `activities`; CSV adds an `Activities` column (ids joined with `; `); the per-resource tab
  filters the time results to those activities.
- **Per-resource result tabs:** at Level 3 the Process > Simulate window shows a tab strip above the resources area: **Summary** plus one
  tab per resource (its name). Summary keeps the resources table with the new bottleneck rank column. A resource tab shows the resource
  title and bottleneck rank (or that it was not ranked), its capacity, busy, idle, utilisation, acquisitions, fixed/hourly/time/total
  cost, a waiting-statistics grid (count, min, max, mean, std dev, total) and the table of activities it served (the usual wait,
  service and throughput cells), or a plain line when none acquired it. Selecting a tab never changes the drawing; running again, changing
  level or changing page goes back to Summary. All new labels are in English, German and Spanish.
- **Hosts:** `Engine::simulate_page` and MCP `simulate_page` return the new fields through `SimulationResults::to_json` without new Shape
  Data rows or tools; the Process > Simulate CSV export and window pick them up.

## Tests

- `layoutcraft-sim/tests/level2.rs`: the constant-duration one-task test asserts `throughput.std_dev == 0` and `total_wait == 0`.
- `layoutcraft-sim/tests/level3.rs` (10 tests): the two-token queue test asserts wait/throughput/resource-wait population standard
  deviations of 5 (values 0 and 10, 10 and 20), service std dev 0, `total_wait == 10`, bottleneck rank 1 and `activities == ["work"]`.
  A new hand-calculated test runs two tokens through serial `task_a` (Doctor, 10 min) and `task_b` (Nurse, 5 min): token 1 occupies
  Doctor 0-10 and Nurse 10-15, token 2 waits 10 minutes for Doctor, occupies Doctor 10-20 and Nurse 20-25, makespan 25, total wait 10,
  token throughputs 15 and 25 (mean 20, std dev 5), Doctor busy 20 / idle 5 / utilisation 80% / wait 0 and 10 (mean 5, std dev 5) /
  rank 1 / activities `["task_a"]`, Nurse busy 10 / idle 15 / utilisation 40% / wait 0 / rank 2 / activities `["task_b"]`, and an unused
  Assistant has no acquisitions, no wait, no rank and no activities.
- `cargo test -p layoutcraft-sim`: 78 tests pass (12 unit, 5 event matching, 33 Level 1, 18 Level 2, 10 Level 3).
- `cargo test -p layoutcraft-engine --test simulation --test bpmn_performers`: 14 simulation + 2 performer tests pass; the resource test
  now also asserts std dev 5 for the Doctor wait and token throughput, total wait 10, bottleneck rank 1, activities `["work"]` and the
  same `stdDev`/`totalWait`/`bottleneckRank`/`activities` fields in JSON.
- `cargo test -p layoutcraft-mcp simulate_page_runs_from_shape_data_and_changes_nothing`: passes; it asserts `totalWait` 15 and wait
  std dev `sqrt(50/3)` in the three-token queue run, the Doctor rank 1 / activity `"t"` / resource wait std dev, and in the
  `Doctor | Nurse x2` run total wait 5, Doctor rank 1 and Nurse rank 2.
- The app frame test `process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape` now also defines a Doctor
  performer, sets `SIM_Resource`, switches to **3 Resources**, checks "Total waiting time (min): 30.", the bottleneck summary line,
  clicks the Doctor tab (scrolling the results area to the rank, waiting statistics and served activities), checks the selected tab state,
  "Bottleneck rank: 1.", "Waiting for the resource (min)" and "Activities served", and checks the Level 3 CSV summary
  (`Throughput std dev,Total wait`, `5.59,30`), `Wait std dev` and `Bottleneck rank,Activities` columns.
- `cargo test -p layoutcraft-app`: 444 + 1 + 5 tests pass after the simulation window, CSV and locale changes.
- `cargo check -p layoutcraft-sim --target wasm32-unknown-unknown --offline`, `cargo xtask provenance` and `cargo xtask notices --check`
  pass; locale key sets match (2539 keys each).

## Limits and next steps

- Standard deviation is the population form over the samples of one run (not the sample `n-1` form); it describes the spread within the
  run, not confidence intervals across replications (replications are SIM-40).
- Total waiting is the sum across activity entries, so a wait shared by forked tokens is counted on each branch that enters an activity;
  it is not a per-token accumulated wait statistic.
- Bottleneck ranking is a deterministic ordering from utilisation, waiting total, busy time and id; it does not trace which resource
  causally limits makespan or report a confidence.
- Per-resource tabs show one resource at a time; there is no side-by-side scenario comparison (what-if scenarios are SIM-40) and no
  calendar (SIM-31, [100](100-simulation-calendars.md)). The window still has no parameter editor, seed field or saved scenarios; time stays in simulated minutes with no
  currency unit, and resources still come from Performers metadata (`SIM_ResourceCount`/`SIM_ResourceCost` rows are not read).
- Not tried by hand in the app (no release build opened) and not compared with Bizagi Modeler; the window was driven by the app frame
  test. The first SIM-31 calendar slice is in [100](100-simulation-calendars.md); next in the simulation queue: the rest of SIM-31 (calendar editor, start date and recurrence), then SIM-40/41/42/44.
