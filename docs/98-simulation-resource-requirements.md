# 98. Simulation multiple resource requirements (SIM-30 third slice)

Status: third slice of SIM-30 (Level 3 resource analysis) built 2026-12-25 in the simulation loop: several resources per activity,
AND/OR requirement groups and resource quantities in the shared Level 3 runner and in `SIM_Resource`. Engine core in
`rust/layoutcraft-sim`, engine glue in `layoutcraft-engine/src/simulation.rs`, MCP assertions in `layoutcraft-mcp`. No new MCP tool (tool
count stays 135) and no app code or locale change (the existing Process > Simulate window and CSV already show the per-resource results
these requirements produce). This is LayoutCraft's own product definition of simulation, not BPMN execution semantics or a conformance
claim; results remain estimates from a seeded sample.

## What is built

- **Requirement model:** `ResourceNeed { resource, quantity }` names a resource id and how many capacity units of it an activity needs.
  An activity's requirement is a list of groups (`Vec<Vec<ResourceNeed>>`): **every group is required** (AND) and **one option of each group
  is chosen** (OR). `Parameters::resource_assignments` now holds these groups. `with_resource_requirement`/`set_resource_requirement` take
  a list of resource names where every name is a separate required group of one unit; `with_resource_groups`/`set_resource_groups` take
  explicit groups, alternatives and quantities.
- **Validation:** each group needs at least one option; every option's resource must be defined; a quantity must be at least 1 and no
  more than that resource's capacity; and at least one choice of one option from every group must fit together within the resources'
  capacities (otherwise the activity could never start). Errors are `InvalidParameter` findings naming the activity (the engine reports
  them with the shape); the existing checks for undefined resources, non-timed elements, capacity 0, costs and Level 2 with resources are
  unchanged.
- **Acquisition and queueing:** a ready activity asks for all groups at once. For each group the options are tried in their listed order;
  if a later group cannot fit with an earlier choice, the planner backtracks to the next alternative of the earlier group. The first
  complete combination that fits within every resource's free capacity is acquired **all-or-nothing**: the activity holds no resource
  while it waits for another. A group option that needs two units of the same resource in two groups is merged into one holding of the
  summed quantity.
- **Shared FIFO queue:** activities that cannot acquire their full requirement wait in one shared queue in arrival order. Whenever a
  service finishes or is interrupted, waiting activities are started from the front of the queue while their full requirement fits; a
  waiting activity at the front blocks later ones while any of its required resources is short (strict head-of-line FIFO, so no waiting
  activity can be starved). Service time is still sampled at arrival and timer boundary waits when service starts; an interrupting event
  sub-process cancels queued requests without recording acquisitions or waits.
- **Statistics and cost with quantities:** acquiring `quantity` units adds `quantity` to the resource's busy units and `acquisitions`
  counts one acquisition per distinct resource (not per unit). Activity wait is arrival-to-acquisition as before; resource wait
  statistics add one sample per held resource for each acquisition (the time that activity waited before it could start), not one sample
  per unit. Busy time adds `elapsed * quantity` for each held resource, including time before a boundary/event sub-process interruption.
  Utilization is still `busy_time / (horizon * capacity) * 100`, and resource time cost is `busy_time / 60 * hourly`; a quantity of two
  therefore doubles busy time and time cost while the resource capacity is shared between activities. Fixed resource cost is unchanged
  (`capacity * fixed` for every defined resource).
- **Engine `SIM_Resource` syntax:** groups are separated by `;` and mean all groups are required together; alternatives inside a group
  are separated by `|` and mean any one of them is enough; an option is a resource id or case-insensitive performer name with an optional
  quantity written `Name x2`, `Name x 2`, `Name *2` or `Name*2` (default quantity 1). Examples: `Doctor ; Room` needs both; `Doctor |
  Nurse` needs either; `Doctor | Nurse x2 ; Room` needs Room and either Doctor or two units of Nurse. An undefined name, a quantity that
  is not a whole number or is 0, or an empty option is an `invalid-parameter` finding with the activity shape. When `SIM_Resource` is
  absent or empty, the activity's `BPMN_Performers` assignment is still used: its `;` separated performer ids are required groups of one
  unit each. `SIM_Resource` in Levels 1/2 stays an unused-parameter note.
- **Results and hosts:** the Level 3 result types, JSON, Process > Simulate window, CSV and cost rules keep their shapes; quantities and
  alternatives show up through the existing per-resource rows, activity waits and cost totals. No new result fields, locale keys or MCP
  tools.

## Tests

- `layoutcraft-sim/tests/level3.rs` (9 tests): earlier queueing, capacity, staggered arrival, interrupting boundary, cost and refusal
  tests plus four new tests:
  - two resources required together (`Doctor ; Room` through `with_resource_requirement`) wait all-or-nothing: `task_b` needs Doctor and
    Room while `task_a` holds Doctor 0-10, so task_b waits 10 minutes and runs 10-15, Doctor busy 15, Room busy 5 and idle 10 (Room is not
    held while task_b waits);
  - an OR requirement (`Doctor | Nurse`) with two simultaneous tokens gives a 10-minute makespan with each resource acquired once for 10
    minutes; a single token picks the first listed alternative; and a two-group requirement whose first greedy choice would overload Doctor
    backtracks to Nurse and Doctor;
  - a quantity (two units of a three-unit Team) with two simultaneous 10-minute tokens queues the second for 10 minutes, busy time 40,
    idle 20, utilization 40/60*100, wait 0/10, unit cost 40 at hourly 60 and run total cost 40;
  - validation: two resources required together now runs, quantity above capacity, quantity 0, empty group, undefined alternative and an
    impossible combination (`Doctor` required twice with capacity 1) are refused with plain `InvalidParameter` messages.
- `cargo test -p layoutcraft-sim`: 77 tests pass (12 unit, 5 event matching, 33 Level 1, 18 Level 2, 9 Level 3).
- `cargo test -p layoutcraft-engine --test simulation --test bpmn_performers`: 14 simulation + 2 performer tests pass; the new
  `resource_requirement_syntax_supports_and_or_and_quantity` test runs `Doctor ; Nurse` (makespan 20, both busy 20, wait max 10),
  `Doctor | Nurse` (makespan 10, both acquired once), `Team x2` and `Team*2` (makespan 20, busy 40, idle 20), then checks a zero
  quantity and an undefined alternative are findings naming the activity shape.
- `cargo test -p layoutcraft-mcp simulate_page_runs_from_shape_data_and_changes_nothing` passes; it now also defines a two-unit Nurse
  pool, sets `SIM_Resource` to `Doctor | Nurse x2` with three tokens and checks makespan 10, Doctor acquisitions 2 and busy 10, Nurse
  capacity 2, acquisitions 1 and busy 10 in JSON, with the drawing revision unchanged.
- `cargo check -p layoutcraft-app`, `cargo check -p layoutcraft-sim --target wasm32-unknown-unknown --offline`, `cargo xtask provenance`
  and `cargo xtask notices --check` pass; no app source or locale changed this slice.

## Limits and what remains of SIM-30

- Standard deviation in statistics (activity and resource), total waiting, bottleneck ranking and per-resource result tabs were added in
  [99](99-simulation-statistics-bottlenecks.md), completing SIM-30. The Process > Simulate window still has no parameter editor, so
  `SIM_Resource`/`SIM_ActivityCost` are set through Shape Data or MCP rather than in the window.
- The option planner tries listed order with backtracking over groups (exact for the requirement groups written, with no preference
  beyond the first feasible combination in listed order); it does not optimize a cost or balance load across alternatives.
- Strict shared FIFO can leave a free resource idle while the waiting activity at the front still needs another busy resource; this is the
  documented fairness rule, not a work-conserving per-resource queue.
- Time units stay simulated minutes (60-minute hours) with no currency unit; calendars are SIM-31 (Level 4, [100](100-simulation-calendars.md)); resource definitions still
  come from Performers metadata (no dedicated resource shape); `SIM_ResourceCount`/`SIM_ResourceCost` Shape Data rows are not read.
- Not tried by hand in the app or compared with Bizagi Modeler; results are estimates from one seeded run.
