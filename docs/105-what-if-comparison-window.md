# 105. Simulation scenario selector and what-if comparison window (SIM-40 second slice, SIM-40 complete)

Status: second and final SIM-40 slice built 2026-12-25 in the simulation loop: scenario tabs, scenario creation/duplication/deletion,
an override editor in Process > Simulate, and the **What-If Comparison** window with differing cells marked, backed by
`Engine::compare_scenarios`. App UI in `rust/layoutcraft-app/src/simulation_ui.rs` and `whatif_ui.rs`; engine comparison in
`rust/layoutcraft-engine/src/simulation.rs`; en/de/es labels. No new MCP tool (tool count stays **143**). This is LayoutCraft's own
product definition, not BPMN execution semantics or a conformance claim; results remain estimates from a seeded run.
**SIM-40 is complete** with the documented limits below.

## What is built

- **Engine comparison (`Engine::compare_scenarios`):** compares two sides, each either a named scenario (by id or name, run with its
  overrides, level, seed and replications through `simulate_scenario`) or the base drawing (`None`, run with the requested options; one
  run unless an explicit replication count is passed). An explicit `replications` argument overrides both sides' counts. An error
  finding on either side is returned as an `Err` prefixed `The left scenario:` / `The right scenario:` with its rule, message and shape.
  `ScenarioComparison { left: ComparisonSide, right: ComparisonSide, cells: Vec<ComparisonCell> }`:
  - `ComparisonSide { scenario (name or None for base), level, seed, replications }`;
  - `ComparisonCell { section, element (activity/resource id), name, metric, left, right, changed }`, where the compared values are the
    aggregate means across replications (a single run's value when one run): **Summary** `finishedTokens`, `unfinishedTokens`,
    `makespanMean`, `throughputMean`, `totalWaitMean`, `totalCostMean`; **Activity** per activity `waitMean`, `serviceMean`,
    `throughputMean`; **Resource** per resource `availableTimeMean`, `busyTimeMean`, `utilizationMean`, `totalCostMean`.
    A cell is included when either side has it; `changed` is true when the two values differ (`None` versus a value counts as
    changed); cells are ordered summary first, then activity ids, then resource ids.
- **Scenario tabs and overrides in Process > Simulate:** below the Scenario name field the window shows a **Scenarios** strip with
  **Drawing (base)** and one tab per named scenario from the metadata; selecting a scenario runs it (with its overrides, its level when
  set, its seed and its own level strip value when set) and puts its name in the Scenario/CSV column; selecting the base runs the
  drawing as before. **New scenario** creates a scenario named from the Scenario field (engine name checks report in the status line),
  **Duplicate** copies the selected scenario (engine default copy name, numbered when taken) and selects the copy, and **Delete scenario**
  removes it and returns to the base drawing. When a scenario is selected, the window shows its **Scenario parameter overrides** list
  (`element · row = value`, each with **Remove**) and an **Add override** form (Element, Row with `SIM_Duration` example hint, Value);
  adding or removing validates through `define_bpmn_scenario` (known `SIM_*` rows, text values) and saves in one undo step. A selected
  scenario with a replication count above one shows a note that this view shows one run while What-If comparison and MCP report the
  aggregate. Scenario status messages clear when another scenario is chosen; the window reloads scenarios when the engine revision
  changes.
- **What-If Comparison window:** the **What-If...** button in Process > Simulate opens a separate window (it never changes the drawing):
  - level strip (1 Validation, 2 Time, 3 Resources, 4 Calendars), **Left scenario** and **Right scenario** choices (**Base drawing** or
    any named scenario), a **Seed** field (used by the base drawing and scenarios without their own seed; invalid text is reported in the
    window) and **Compare**; changing a choice or the level clears the previous comparison; the window reloads the scenario list when the
    revision or page changes;
  - a sides line naming both sides with scenario name/base, level, seed and run count; a changed-cell count (`Changed cells: N`) or a
    no-differences line;
  - a table with Element, Metric, Left, Right and Changed columns. Differing rows and their `changed` marker are drawn in the theme's
    error colour (red); equal rows carry `same`. Metric, section and control labels are in English, German and Spanish; all rows and
    controls are plain text labels, so the comparison is keyboard readable.
- **Locales:** 54 new labels in English, German and Spanish for the scenario strip, override editor and What-If window (2626 keys each).

## Tests

- `cargo test -p layoutcraft-engine --test simulation`: 18 tests pass. Scenario comparisons are covered in
  `scenarios_override_rows_duplicate_and_replications_aggregate`: Fast (5 min) versus Slow (7 min) at Level 3 gives side names
  Fast/Slow, makespan cell 5/7 changed, finished tokens 1/1 unchanged, activity `work` service 5/7 changed, resource busy time 5/7
  changed, utilisation 100/100 unchanged and 8 changed cells in all; the base drawing (10 min) versus Fast gives makespan 10/5 changed and
  unchanged finished tokens; an unknown left scenario is an `Err` starting `The left scenario:`.
- `cargo test -p layoutcraft-app`: the full suite passes **447 + 1 + 5** tests, including the new
  `process_simulate_scenarios_and_what_if_comparison_mark_changed_cells`: loads the minimal fixture, sets trigger 1 and duration 10 min,
  opens Process > Simulate, names and creates scenario `Fast` (selected), adds override `t` / `SIM_Duration` = `5 min`, switches to
  2 Time and checks the 5-minute summary and CSV row `Page-1,Fast,time,...`; duplicates to `Fast copy`, changes its override to `8 min`,
  clicks the `Fast` tab; opens **What-If...**, sets Fast versus Fast copy at 2 Time seed 1, clicks Compare, and checks the sides line
  `Left: Fast (2 Time, seed 1, 1 run(s)) — Right: Fast copy (2 Time, seed 1, 1 run(s))`, `Changed cells: 4`, four `changed` markers,
  the `Makespan (mean)` metric label and an unchanged undo depth.
- `cargo test -p layoutcraft-sim`: unchanged 89 tests pass.
- `cargo test -p layoutcraft-mcp`: 53 tests pass (tool list still 143, no tool change).
- `cargo check -p layoutcraft-sim --target wasm32-unknown-unknown --offline`, `cargo xtask provenance` (1270 files) and
  `cargo xtask notices --check` pass; locale key sets match (2626 keys each).
- Workspace CI (`cargo test --workspace`) failed on the earlier typed-attribute tests because `layoutcraft-mcp` enables `serde_json`'s
  `preserve_order` feature for the whole workspace build, so table override JSON kept column order and did not match the sorted expected
  text; `validate_attribute_value` now builds table rows from a `BTreeMap` (sorted keys) in every build. `cargo test -p layoutcraft-engine
  -p layoutcraft-mcp --lib bpmn_docs` and `cargo test -p layoutcraft-engine --test bpmn_docs` pass.

## Limits and what remains

- The What-If Comparison window compares the key aggregate means per side (summary cells, activity wait/service/throughput means and
  resource available/busy/utilisation/cost means), not every row of the full result tables; two sides at a time; a scenario uses its own
  configured replications (explicit replication override is available through the engine API/MCP, not a field in this window).
- Process > Simulate's scenario strip creates from the Scenario name, duplicates and deletes, and edits Shape Data overrides; description,
  level, seed and replication count are edited through MCP `define_bpmn_scenario` or the engine for now. Running a replicated scenario in
  the Simulate window shows one run and says so; the What-If window and MCP report the aggregate.
- Scenario properties remain a product subset (no author, version, duration termination or base time/currency units); comparisons are
  descriptive, not statistical significance tests; no BPSim scenario storage (SIM-42).
- The windows were driven by app frame tests, not clicked by hand in a release build, and nothing was compared with Bizagi Modeler.
  SIM-40 is complete; next in the simulation queue: SIM-41 live/read-only simulation view, SIM-42 BPSim, SIM-44 Excel export and pre-run
  check.
