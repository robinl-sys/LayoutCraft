# 104. Simulation named scenarios, Shape Data overrides and replications (SIM-40 first slice)

Status: first slice of SIM-40 built 2026-12-25 in the simulation loop: named model scenarios with Shape Data overrides, scenario
level/seed/replication settings, duplicate/delete and replicated runs with aggregated statistics, plus four MCP tools.
Engine model and glue in `rust/layoutcraft-engine/src/bpmn_scenarios.rs`, `bpmn_scenarios_engine.rs`, `bpmn_docs.rs` and `simulation.rs`;
MCP handlers, oracle list and tests in `layoutcraft-mcp`. No app source, window or locale change this slice (a scenario selector and
side-by-side what-if comparison window are the next SIM-40 slice). Tool count is now **143**. This is LayoutCraft's own product
definition, not BPMN execution semantics or BPSim conformance; results remain estimates from a seeded sample.

## What is built

- **Scenario model in metadata:** `ScenarioDef { id, name, description, level, seed, replications, overrides }` lives model-wide in
  `BpmnMeta.scenarios` (`layoutcraft/bpmn-metadata.json`, carried in model JSON and `.vsdx` like documentation, performers and calendars).
  A named scenario is independent of the drawing: its `overrides` map BPMN element id -> `SIM_*` row name -> value text; the drawing's
  Shape Data stays as drawn. The base drawing without a scenario is the implicit default parameter set. Validation requires a valid id,
  a non-empty unique name (without case), optional description, level `validation`/`time`/`resources`/`calendars`, seed any whole number,
  replications 1 to 10 000, non-empty element ids, known `SIM_*` row names (`SIM_TriggerCount`, `SIM_Probability`, `SIM_Duration`,
  `SIM_InterArrival`, `SIM_LoopCount`, `SIM_Resource`, `SIM_ActivityCost`, `SIM_StartDate`) and text values; old files without scenarios
  behave as before.
- **Scenario overrides at run time:** a scenario run takes each element's rows from the page and replaces (or adds) the rows in the
  scenario's override map for that BPMN element id. Overridden rows go through the same parsing, validation and findings as Shape Data;
  unknown element ids in the overrides are ignored. A scenario never edits the page, adds no undo step for running, and does not change
  performer, resource or calendar definitions (those are shared model metadata).
- **Scenario run settings:** `simulate_page_scenario(page, scenario, options)` runs one scenario once: the scenario's `level` (when set)
  overrides the requested level and its `seed` (when set) overrides the requested seed; limits come from `options`.
  `simulate_scenario(page, scenario, options, replications)` runs replications: effective count is the explicit `replications` argument
  when given, else the scenario's `replications`, else 1; run `i` (0-based) uses seed `base_seed.wrapping_add(i)` where `base_seed` is
  the scenario's seed or the requested seed. `simulate_page_replications(page, options, replications)` does the same for the base drawing
  without a scenario. `simulate_page` stays a single base run.
- **Replication result and aggregate (`SimulationReplications` / JSON):**
  ```
  { level, seed, scenario, replications,
    runs: [ SimulationRun::to_json(), ... ],
    aggregate: { runs, finishedTokens, unfinishedTokens, makespan, throughputMean, totalWait, totalCost,
                 activities: { id: { waitMean, serviceMean, throughputMean } },
                 resources: { id: { availableTime, busyTime, utilization, totalCost } } } }
  ```
  Every aggregate entry is a `Stats` object (count, min, max, mean, population standard deviation, sum) over the replications:
  `finishedTokens`/`unfinishedTokens` over all runs; `makespan` over runs that finished; `throughputMean` over each run's throughput
  mean; `totalWait` over each run's `total_wait` (Levels 2 to 4, null at Validation); `totalCost` over each run's total cost (Levels 3
  and 4, null at Levels 1 and 2); `activities` over each run's per-activity mean stats (a field is null when no run had that statistic);
  `resources` over each run's resource available/busy time, utilisation and total cost. `aggregate` is null when any run was stopped by an
  error finding; `runs` still holds every run with its findings.
- **Editing operations (`Engine::...`):** `bpmn_scenarios_page()` / `bpmn_scenarios_json()` return `{definitions}`;
  `bpmn_scenario(key)` returns one; `define_bpmn_scenario(spec)` adds (generated `scn_1`, `scn_2`, ...) or updates by `id`, with unique
  names and one undo step (a same definition adds no undo step); `duplicate_bpmn_scenario(key, name)` copies description, level, seed,
  replications and overrides under `name` or `"<name> copy"` (numbered when taken) with a new id, one undo step;
  `remove_bpmn_scenario(key)` removes by id or name and returns its name, one undo step. Refused calls change nothing.
- **MCP tools (new, 143 in all; oracle list and count test updated):** `get_bpmn_scenarios`, `define_bpmn_scenario` (id, name,
  description, level, seed, replications, overrides), `duplicate_bpmn_scenario` (scenario, optional name), `delete_bpmn_scenario`
  (scenario); all accept `expectedRevision`. `simulate_page` accepts `scenario` (id or name) and `replications` (1 to 10 000): with a
  scenario it always returns the replication envelope above (`scenario` set to the name); with `replications` > 1 and no scenario it
  returns the same envelope with `scenario: null`; a single run without a scenario/replications keeps the existing single-run JSON. An
  error finding in any replication is a tool error with its rule, message and shape like a single run.

## Tests

- `layoutcraft-engine/src/bpmn_scenarios.rs` unit test: `from_spec` fields, lowercase level, generated id, JSON shape, validation of
  level, replications, unknown override row, non-text override value and bad id/name, update keeps id.
- `cargo test -p layoutcraft-engine --test simulation`: 18 tests pass. The new
  `scenarios_override_rows_duplicate_and_replications_aggregate` test uses a one-task process with Doctor (count 1, fixed 10, hourly 60):
  base Level 3 run makespan 10 / cost 20; `Fast` (level resources, seed 5, replications 2, override duration 5 min) run once gives
  makespan 5 / cost 15 with seed 5 and level Resources, while the base page stays 10 / 20; replicated `Fast` runs seeds 5 and 6 with
  aggregate runs 2, makespan mean 5 / sum 10, throughputMean 5, totalWait 0, totalCost mean 15 / sum 30, `activities["work"].serviceMean`
  5 and `resources["perf_1"]` available/busy 5, utilisation 100, total cost 15; `Slow` (override 8 min) gives makespan 8 / cost 18;
  duplicates `Fast copy`, `Fast copy 2` and `Custom` copy overrides; duplicate/update name checks refuse; invalid override row, level and
  duplicate name are refused; updating by id keeps id and gives makespan 7; removing returns the name and a missing scenario is an error.
- `cargo test -p layoutcraft-mcp`: 53 tests pass, including the new `bpmn_scenarios_and_replications_work_over_mcp` (empty list; define
  Fast and Slow; refused duplicate names, bad level/override row, unknown scenario, zero replications with unchanged revision;
  `simulate_page` scenario Fast envelope level resources, seed 5, scenario Fast, replications 2, run seeds [5, 6], both makespan 5,
  aggregate makespan mean 5 / sum 10, throughputMean 5, totalWait 0, totalCost mean 15 / sum 30, activity serviceMean 5, Doctor
  utilisation 100; Slow makespan 8 / cost 18; base replications level time seed 3 replications 2 run seeds [3, 4], makespan mean 10,
  null cost and no resources; duplicate copy name and overrides; update by id and makespan 7; list count and delete). The tool list
  count is now 143.
- `cargo test -p layoutcraft-sim`: unchanged 89 tests pass.
- `cargo test -p layoutcraft-app`: the full suite still passes (445 + 1 + 5) with the changed engine; no app source or locale changed.
- `cargo check -p layoutcraft-sim --target wasm32-unknown-unknown --offline`, `cargo xtask provenance` and `cargo xtask notices --check`
  pass; locale key sets are unchanged (2572 keys each).

## Limits and what remains of SIM-40

- There is no scenario selector, scenario tabs or side-by-side what-if comparison window in the app yet: named scenarios are created and
  run through MCP or the engine, and the window's Scenario name field stays a local label. The next SIM-40 slice is the scenario
  list/selector and the side-by-side comparison with differing cells marked.
- Scenario properties are a product subset: name, description, level, seed, replications and Shape Data overrides. There are no author,
  version, start duration, base time/currency unit or scenario-duration termination properties; a time limit still stops a run with an
  error finding. Scenario definitions live in metadata/model JSON/`.vsdx`, not BPSim files.
- Overrides apply to page elements by BPMN id only; an override id that is not on the page is ignored silently. Replication seeds are
  `base_seed + i` (deterministic but adjacent, not independent random streams); aggregation is descriptive statistics only (no confidence
  intervals) and needs every run to have results.
- Not tried by hand in the app (no release build opened) and not compared with Bizagi Modeler. BPSim scenario storage is SIM-42.
