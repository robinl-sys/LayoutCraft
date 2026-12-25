# 97. Simulation resource counts and cost (SIM-30 second slice)

Status: second slice of SIM-30 (Level 3 resource analysis) built 2026-12-25 in the simulation loop: configurable resource capacity
(`resourceCount`), resource fixed and hourly costs (`resourceFixedCost`, `resourceHourlyCost`), activity fixed cost (`SIM_ActivityCost`),
per-resource cost rows and run cost totals. Engine core in `rust/layoutcraft-sim`, engine glue in `layoutcraft-engine/src/simulation.rs`,
the Process > Simulate window, the Performers window and MCP. No new MCP tool (tool count stays 135). This is LayoutCraft's own product
definition, not BPMN execution semantics or a conformance claim; results remain estimates from a seeded sample.

## What is built

- **Resource settings live on the performer definition:** `PerformerDef` (metadata part `layoutcraft/bpmn-metadata.json`) gains optional
  `resourceCount` (whole number at least 1; default 1), `resourceFixedCost` and `resourceHourlyCost` (finite numbers 0 or more; default
  0). They are kept through model JSON and `.vsdx` save/reopen like the rest of the metadata. The Performers window form has three
  resource fields; MCP `define_bpmn_performer` accepts the same three keys (numbers or numeric text; empty/null clears them) and the
  definition JSON shows them when set. Old definitions without them behave as count 1 and zero cost.
- **Activity fixed cost:** `SIM_ActivityCost` on a timed activity (task, call activity or empty embedded sub-process, including a
  standard loop on one) is a finite number 0 or more. It is charged once each time the activity starts service for a token (after any
  resource wait; a standard loop is still one start per token entry), including activities later interrupted by a boundary timer or
  event sub-process; an activity cancelled while still queued for a resource is not charged. `SIM_ActivityCost` in Level 1/2 is an
  unused-parameter note; a negative/non-finite value, a value on a start event/gateway/event or Level 2 with costs are refused.
- **Resource cost rules:**
  - Fixed cost: `capacity * resourceFixedCost`, charged for every defined resource in the run (even if it is never acquired);
  - Hourly/time cost: `busy_time / 60 * resourceHourlyCost` (busy time is in simulated minutes; an hour is 60 simulated minutes, summed
    over busy capacity units);
  - Resource total: fixed cost plus time cost.
- **Cost totals (`Level3Results.costs` / JSON `cost`):** `activityFixed`, `resourceFixed`, `resourceUnit` (time-based), `totalFixed`
  (`activityFixed + resourceFixed`), `totalUnit` and `total`. Each `ResourceResult` / `resources[]` row adds `fixedCost`, `hourlyCost`
  (the configured rate), `unitCost` (time-based) and `totalCost`.
- **Hosts:** Process > Simulate shows the cost summary line and Fixed/Time/Total cost columns in the resource table and writes cost
  columns, a Costs section and a Resource settings row format in CSV; the Performers window shows/edits the three resource fields (en/de/es
  labels); MCP `define_bpmn_performer` accepts the resource settings and `simulate_page` `level: "resources"` returns the cost fields.
- **Validation summary:** capacity 0, negative/non-finite fixed or hourly cost, negative/non-finite activity fixed cost and activity
  fixed cost on a non-timed element are refused with findings naming the element; Level 2 refuses resource/cost parameters.

## Tests

- `layoutcraft-sim/tests/level3.rs` (6 tests): earlier queueing/capacity/interruption tests plus a cost test — capacity 2 at fixed 100
  and hourly 60 with two simultaneous 10-minute tokens and activity fixed cost 5 gives busy 20, resource fixed 200, time cost 20,
  resource total 220, activity fixed 10, total fixed 210, total unit 20 and total cost 230; a single-server queue at fixed 50 and hourly
  120 with two 10-minute tokens gives busy 20 and resource total 90 (50 + 40). Negative/non-finite resource costs, activity fixed cost on
  a start event and negative activity fixed cost are refused.
- `cargo test -p layoutcraft-sim`: 74 tests pass (12 unit, 5 event matching, 33 Level 1, 18 Level 2, 6 Level 3).
- `cargo test -p layoutcraft-engine --test simulation`: 13 tests pass; the resource test now also updates a performer with
  `resourceCount: 2`, fixed 100 and hourly 60, sets `SIM_ActivityCost: 5`, gets the 10-minute two-server makespan and the 230 total cost
  in typed results and JSON.
- The existing MCP `simulate_page_runs_from_shape_data_and_changes_nothing` test defines Doctor with count 1, fixed 10 and hourly 60,
  sets `SIM_Resource` and `SIM_ActivityCost: 2`, and checks resource fixed 10, unit 15, total 25 and run cost total 31 in the JSON.
- `cargo test -p layoutcraft-app` passes after the Performers window field and resource cost UI/CSV changes (444 + 1 + 5 tests).

## Limits and what remains of SIM-30

- Multiple resources per activity (AND/OR selection and quantities) were added in [98](98-simulation-resource-requirements.md) and standard
  deviation, total waiting, bottleneck ranking and per-resource result tabs in [99](99-simulation-statistics-bottlenecks.md), completing
  SIM-30.
- Resource cost assumes one run and simulated minutes (60-minute hours) with no currency unit (calendars are SIM-31, [100](100-simulation-calendars.md)); fixed resource cost is
  charged for capacity even when idle; these are explicit product rules, not Bizagi's exact cost presentation.
- Resource definitions still come from Performers metadata (no dedicated resource shape); `SIM_ResourceCount`/`SIM_ResourceCost` Shape
  Data rows are not read (resource settings live on the performer definition instead).
- Not tried by hand in the app or compared with Bizagi Modeler; results are estimates from one seeded run.
