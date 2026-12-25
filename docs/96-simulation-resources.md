# 96. Simulation resources and queueing (SIM-30 first slice)

Status: first slice of SIM-30 (Level 3 resource analysis) built 2026-12-25 in the simulation loop: resource pools from the model's
Performers definitions, activity resource claims, FIFO queueing, waiting statistics and busy/idle/utilisation per resource. Engine core in
`rust/layoutcraft-sim`, engine glue in `layoutcraft-engine/src/simulation.rs`, the Process > Simulate window and MCP `simulate_page`
level `resources`. No new MCP tool (tool count stays 135). This is LayoutCraft's own product definition of simulation, not BPMN execution
semantics or a conformance claim; results remain estimates from a seeded sample.

## What is built

- **Resource definitions:** every model-wide Performers definition (`BpmnMeta.performers`, BP-79) is a Level 3 resource with the
  performer's id and name and a capacity of 1 in this slice. `SIM_ResourceCount`/`SIM_ResourceCost` rows and cost are the next SIM-30
  slice; a resource without a performer definition cannot be used yet.
- **Activity claims:** a timed activity (task, call activity or empty embedded sub-process, including a standard loop on one) claims one
  resource:
  - `SIM_Resource` on the activity shape names it by resource id or (case-insensitive) performer name; this first slice parsed `;`
    separated names but refused more than one resource per activity. The syntax was extended to AND/OR groups and quantities in
    [98](98-simulation-resource-requirements.md).
  - When `SIM_Resource` is absent or empty, the activity's `BPMN_Performers` assignment (performer ids from the Performers model) is the
    resource claim.
  - An activity with no claim runs with unlimited capacity as at Level 2 and has zero wait.
  - `SIM_Resource` on a non-activity, an undefined resource name/performer, a capacity of 0, a Level 3 run with no resource definition
    at all, or a resource requirement on a non-timed element is reported as a finding naming the shape; `SIM_Resource` in Level 1/2 is a
    note that the row is used by Level 3 only.
- **FIFO queueing:** an activity that claims a resource waits in that resource's FIFO queue while all capacity units are busy. When a
  unit is released, the first waiting activity starts at that time; its service time is sampled at arrival and its timer boundary waits
  are sampled when service starts (not while it is queued). With capacity 1 and two simultaneous 10-minute tokens, the second waits 10
  minutes and finishes at minute 20.
- **Resources and interruptions:** when a timer boundary event interrupts its host activity, or an interrupting event sub-process cancels
  the run, the resource unit is released at that time and (for the boundary) the next queued activity starts immediately; elapsed busy
  time up to the interruption is counted. Non-interrupting boundary events leave the host holding its resource until the host finishes.
- **Level 3 results:** `Level3Results { time: Level2Results, resources: Vec<ResourceResult> }`. The time results are the Level 2 results
  with meaningful activity `wait` statistics (time from arrival to resource acquisition) and `service`/`throughput` starting at
  acquisition. Each `ResourceResult` has:
  - `id`, `name`, `capacity`;
  - `busy_time` (sum over capacity units of busy minutes), `idle_time` (`horizon * capacity - busy_time`, not below 0) and
    `utilization` (`busy_time / (horizon * capacity) * 100`);
  - `acquisitions` (how many activities acquired the resource) and `wait` statistics over acquisitions (count, min, max, mean, sum).
  The horizon is the latest simulated event time of the run.

## Tests

- New `layoutcraft-sim/tests/level3.rs` (5 tests): one resource with two simultaneous 10-minute tokens gives a 20-minute makespan,
  activity wait min/max/mean/sum 0/10/5/10, resource busy 20, idle 0, utilisation 100%, acquisitions 2 and resource wait 0/10/5/10;
  capacity 2 starts both at minute 0 with makespan 10 and 100% utilisation over capacity; staggered arrivals at 0 and 5 give waits 0 and
  5 and busy 20; an interrupting timer boundary at minute 3 releases the resource so the next waiting activity runs 3-13 (busy 13, wait
  max 3, the interrupted activity's outgoing flow untaken); undefined resource, requirement on a start event, multiple resources, capacity
  0 and Level 2 with resources are refused with plain messages.
- `cargo test -p layoutcraft-sim`: 73 tests pass (12 unit, 5 event matching, 33 Level 1, 18 Level 2, 5 Level 3).
- `cargo test -p layoutcraft-engine --test simulation`: 13 tests pass, including a Shape Data resource run with a Performers definition
  and `SIM_Resource` (and the `BPMN_Performers` fallback), plus an undefined-resource finding naming the activity shape.
- The existing MCP `simulate_page_runs_from_shape_data_and_changes_nothing` test now also defines a performer, sets `SIM_Resource`, runs
  Level 3 (`level: "resources"`), checks queued makespan 15, resource busy 15, utilisation 100%, acquisitions 3 and wait max 10, and that
  the drawing revision does not change.
- The app window offers **3 Resources**, draws the resource table (capacity, busy, idle, utilisation, acquisitions, wait) after the time
  results and writes a Resources section in the CSV; `cargo check -p layoutcraft-app` and the existing Process > Simulate frame test
  (`process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape`) pass after the UI changes (no dedicated Level 3
  frame test yet).

## Limits and what remains of SIM-30

- Resource cost and configurable capacity were added in [97](97-simulation-resource-costs.md); multiple resources per activity (AND/OR
  selection and quantity) in [98](98-simulation-resource-requirements.md); standard deviation, total waiting, bottleneck ranking and
  per-resource result tabs in [99](99-simulation-statistics-bottlenecks.md), completing SIM-30.
- Time units stay simulated minutes; there is no currency unit; calendars are SIM-31 ([100](100-simulation-calendars.md)).
- Resource definitions come from Performers metadata only; no dedicated resource shape or resource editor exists yet.
- Not tried by hand in the app or compared with Bizagi Modeler; results are estimates from one seeded run.
